//! UAVLED-specific protocol assets and rules.
//!
//! This crate is the first protocol-layer anchor. It currently owns the
//! UAVLED script prelude plus BLE-facing protocol identifiers and helpers.

use std::time::Duration;

use ble_gatt_core::{
    connect_and_discover, read_characteristic, scan_devices, write_characteristic,
};
use btleplug::api::{Peripheral as _, WriteType};
use btleplug::platform::Peripheral;
use uuid::Uuid;

pub use ble_gatt_core::Device;

pub const DEVICE_NAME_HINT: &str = "UAVLED";
pub const SERVICE_UUID: &str = "a0e4f5e0-1234-4b56-9abc-def012345678";
pub const SCRIPT_CHAR_UUID: &str = "a0e4f5e1-1234-4b56-9abc-def012345678";
pub const VERSION_CHAR_UUID: &str = "a0e4f5e2-1234-4b56-9abc-def012345678";
pub const SCRIPT_CHUNK_SIZE: usize = 18;
pub const OTA_CMD_DATA: u8 = 0x02;
pub const OTA_CMD_STATUS: u8 = 0x03;
pub const OTA_CMD_COMMIT: u8 = 0x04;
pub const OTA_MAX_PAYLOAD: usize = 7;
pub const OTA_BATCH_SIZE: usize = 200;

/// UAVLED standard library prelude embedded at compile time.
pub const PRELUDE: &str = include_str!("../lib/prelude.js");

/// Prepend the UAVLED prelude to user source code.
pub fn with_prelude(source: &str) -> String {
    let mut combined = String::with_capacity(PRELUDE.len() + source.len() + 2);
    combined.push_str(PRELUDE);
    combined.push('\n');
    combined.push_str(source);
    combined
}

pub struct SendResult {
    pub bytes_sent: usize,
    pub chunks: usize,
}

pub fn service_uuid() -> Uuid {
    Uuid::parse_str(SERVICE_UUID).expect("valid UAVLED service uuid")
}

pub fn script_char_uuid() -> Uuid {
    Uuid::parse_str(SCRIPT_CHAR_UUID).expect("valid UAVLED script characteristic uuid")
}

pub fn version_char_uuid() -> Uuid {
    Uuid::parse_str(VERSION_CHAR_UUID).expect("valid UAVLED version characteristic uuid")
}

pub fn ota_status_command() -> [u8; 1] {
    [OTA_CMD_STATUS]
}

pub fn ota_commit_command() -> [u8; 1] {
    [OTA_CMD_COMMIT]
}

pub fn ota_max_payload() -> usize {
    OTA_MAX_PAYLOAD
}

pub fn ota_batch_size() -> usize {
    OTA_BATCH_SIZE
}

pub fn ota_fallback_status_response() -> Vec<u8> {
    vec![OTA_CMD_STATUS, 0, 0, 0, 0]
}

pub fn parse_ota_status_offset(status: &[u8]) -> Option<u32> {
    if status.len() >= 5 && status[0] == OTA_CMD_STATUS {
        Some(u32::from_le_bytes([status[1], status[2], status[3], status[4]]))
    } else {
        None
    }
}

pub fn build_ota_data_packet(seq: u16, total: u32, offset: u32, payload: &[u8]) -> Vec<u8> {
    let payload_len = payload.len() as u8;
    let checksum = payload.iter().fold(0u8, |acc, byte| acc ^ byte);

    let mut packet = Vec::with_capacity(13 + payload.len());
    packet.push(OTA_CMD_DATA);
    packet.extend_from_slice(&seq.to_le_bytes());
    packet.extend_from_slice(&total.to_le_bytes());
    packet.extend_from_slice(&offset.to_le_bytes());
    packet.push(payload_len);
    packet.extend_from_slice(payload);
    packet.push(checksum);
    packet
}

pub fn matches_uavled_name(name: Option<&str>) -> bool {
    name.map(|name| name.contains(DEVICE_NAME_HINT)).unwrap_or(false)
}

pub fn matches_uavled_advertisement(name: Option<&str>, services: &[Uuid]) -> bool {
    matches_uavled_name(name) || services.iter().any(|uuid| *uuid == service_uuid())
}

pub async fn scan_uavled(timeout: Option<Duration>) -> Result<Vec<Device>, String> {
    let devices = scan_devices(timeout).await?;
    let mut matched = Vec::new();
    let mut others = Vec::new();

    for device in devices {
        if matches_uavled_advertisement(Some(&device.name), &device.service_uuids) {
            matched.push(device);
        } else {
            others.push(device);
        }
    }

    matched.extend(others);
    Ok(matched)
}

pub async fn send_script(peripheral: &Peripheral, code: &str) -> Result<SendResult, String> {
    connect_and_discover(peripheral).await?;

    let mut data = code.as_bytes().to_vec();
    data.push(0x00);

    let total_bytes = data.len();
    let mut chunks = 0;
    let char_uuid = script_char_uuid();

    for chunk in data.chunks(SCRIPT_CHUNK_SIZE) {
        write_characteristic(peripheral, char_uuid, chunk, WriteType::WithResponse)
            .await
            .map_err(|e| format!("Write failed at chunk {}: {}", chunks, e))?;
        chunks += 1;
    }

    let _ = peripheral.disconnect().await;

    Ok(SendResult {
        bytes_sent: total_bytes,
        chunks,
    })
}

pub async fn send_script_to_device(
    code: &str,
    device_addr: Option<&str>,
) -> Result<SendResult, String> {
    let devices = scan_uavled(None).await?;
    let device = pick_device(devices, device_addr)?;
    send_script(&device.peripheral, code).await
}

pub async fn read_script_from_device(device_addr: Option<&str>) -> Result<String, String> {
    let devices = scan_uavled(None).await?;
    let device = pick_device(devices, device_addr)?;

    connect_and_discover(&device.peripheral).await?;
    let data = read_characteristic(&device.peripheral, script_char_uuid()).await?;
    let _ = device.peripheral.disconnect().await;

    String::from_utf8(data).map_err(|e| format!("Invalid UTF-8: {}", e))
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
