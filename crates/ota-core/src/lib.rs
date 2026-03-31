use std::time::Duration;

use btleplug::api::{Peripheral as _, WriteType};
use btleplug::platform::Peripheral;
use ble_gatt_core::{connect_and_discover, find_characteristic, Device};
use uavled_protocol::{
    build_ota_data_packet, ota_batch_size, ota_commit_command, ota_fallback_status_response,
    ota_max_payload, ota_status_command, parse_ota_status_offset, scan_uavled, script_char_uuid,
};

const OTA_RETRY_DELAY_MS: u64 = 30;
const OTA_MAX_RETRIES: usize = 3;
pub const OTA_CANCELLED_ERROR: &str = "OTA cancelled";

/// OTA progress information.
pub struct OtaProgress {
    pub total: usize,
    pub sent: usize,
}

fn check_cancelled(should_cancel: &impl Fn() -> bool) -> Result<(), String> {
    if should_cancel() {
        Err(OTA_CANCELLED_ERROR.to_string())
    } else {
        Ok(())
    }
}

/// Send firmware to a connected peripheral via BLE OTA.
pub async fn transfer_firmware_with_hooks<F, C>(
    peripheral: &Peripheral,
    firmware: &[u8],
    progress_cb: F,
    should_cancel: C,
) -> Result<(), String>
where
    F: Fn(OtaProgress),
    C: Fn() -> bool,
{
    check_cancelled(&should_cancel)?;
    connect_and_discover(peripheral).await?;

    println!("BLE connected");

    let target_char = find_characteristic(peripheral, script_char_uuid())?;

    let total = firmware.len() as u32;
    let mut offset: u32 = 0;
    let mut seq: u16 = 0;
    let mut last_progress_reported: usize = 0;

    peripheral
        .write(&target_char, &ota_status_command(), WriteType::WithResponse)
        .await
        .map_err(|e| format!("OTA status query failed: {}", e))?;

    let status = peripheral
        .read(&target_char)
        .await
        .map_err(|e| format!("Read OTA status failed: {}", e))?;

    if let Some(received) = parse_ota_status_offset(&status) {
        if received > 0 && (received as usize) < firmware.len() {
            offset = received;
            println!("OTA resume from offset {}", offset);
        }
    }

    let start_offset = offset;
    let mut batch_count = 0;

    while (offset as usize) < firmware.len() {
        check_cancelled(&should_cancel)?;
        let payload_end = (offset as usize + ota_max_payload()).min(firmware.len());
        let payload = &firmware[offset as usize..payload_end];
        let payload_len = payload.len() as u8;
        let packet = build_ota_data_packet(seq, total, offset, payload);

        let write_type = if batch_count % ota_batch_size() == ota_batch_size() - 1 {
            WriteType::WithResponse
        } else {
            WriteType::WithoutResponse
        };

        let mut last_error = None;
        for attempt in 0..OTA_MAX_RETRIES {
            match peripheral.write(&target_char, &packet, write_type).await {
                Ok(_) => {
                    last_error = None;
                    break;
                }
                Err(e) => {
                    last_error = Some(format!("{}", e));
                    if write_type == WriteType::WithResponse {
                        let _ = peripheral
                            .write(&target_char, &ota_status_command(), WriteType::WithResponse)
                            .await;
                        let status = peripheral
                            .read(&target_char)
                            .await
                            .unwrap_or_else(|_| ota_fallback_status_response());
                        if let Some(received) = parse_ota_status_offset(&status) {
                            if received > 0 && (received as usize) < firmware.len() {
                                offset = received;
                                seq = 0;
                                println!("OTA resync to offset {}", offset);
                            }
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(
                        OTA_RETRY_DELAY_MS * (attempt as u64 + 1),
                    ))
                    .await;
                    check_cancelled(&should_cancel)?;
                }
            }
        }

        if let Some(err) = last_error {
            return Err(format!("OTA write failed at offset {}: {}", offset, err));
        }

        offset += payload_len as u32;
        seq = seq.wrapping_add(1);
        batch_count += 1;

        let sent = offset as usize;
        if sent == firmware.len() || sent.saturating_sub(last_progress_reported) >= 1024 {
            progress_cb(OtaProgress {
                total: firmware.len(),
                sent,
            });
            last_progress_reported = sent;
        }

        if offset % 4096 < ota_max_payload() as u32 {
            println!(
                "OTA progress: {}/{} ({:.1}%)",
                offset,
                total,
                (offset as f64 / total as f64) * 100.0
            );
        }
    }

    println!("OTA waiting for final confirmation...");
    tokio::time::sleep(Duration::from_millis(100)).await;

    let _ = peripheral
        .write(&target_char, &ota_status_command(), WriteType::WithResponse)
        .await;
    let status = peripheral
        .read(&target_char)
        .await
        .unwrap_or_else(|_| ota_fallback_status_response());
    if let Some(received) = parse_ota_status_offset(&status) {
        println!("OTA device received: {}/{} bytes", received, total);
    }

    peripheral
        .write(&target_char, &ota_commit_command(), WriteType::WithResponse)
        .await
        .map_err(|e| format!("OTA commit failed: {}", e))?;

    println!("OTA complete: {} bytes sent", offset - start_offset);

    let _ = peripheral.disconnect().await;
    Ok(())
}

/// Send firmware to a connected peripheral via BLE OTA.
pub async fn transfer_firmware(
    peripheral: &Peripheral,
    firmware: &[u8],
    progress_cb: impl Fn(OtaProgress),
) -> Result<(), String> {
    transfer_firmware_with_hooks(peripheral, firmware, progress_cb, || false).await
}

/// Send firmware to a device, scanning automatically if needed.
pub async fn transfer_firmware_to_device_with_hooks<F, C>(
    firmware: &[u8],
    device_addr: Option<&str>,
    progress_cb: F,
    should_cancel: C,
) -> Result<(), String>
where
    F: Fn(OtaProgress),
    C: Fn() -> bool,
{
    let devices = scan_uavled(None).await?;
    let device = pick_device(devices, device_addr)?;

    transfer_firmware_with_hooks(&device.peripheral, firmware, progress_cb, should_cancel).await
}

/// Send firmware to a device, scanning automatically if needed.
pub async fn transfer_firmware_to_device(
    firmware: &[u8],
    device_addr: Option<&str>,
) -> Result<(), String> {
    transfer_firmware_to_device_with_hooks(
        firmware,
        device_addr,
        |progress| {
            eprintln!(
                "OTA: {}/{} bytes ({:.0}%)",
                progress.sent,
                progress.total,
                (progress.sent as f64 / progress.total as f64) * 100.0
            );
        },
        || false,
    )
    .await
}

fn pick_device(devices: Vec<Device>, device_addr: Option<&str>) -> Result<Device, String> {
    if let Some(addr) = device_addr {
        devices
            .into_iter()
            .find(|device| device.address == addr)
            .ok_or_else(|| format!("Device {} not found", addr))
    } else {
        devices
            .into_iter()
            .next()
            .ok_or_else(|| "No UAVLED device found".to_string())
    }
}
