//! Reusable generic BLE/GATT transport primitives via btleplug.

use std::collections::HashSet;
use std::time::Duration;

use btleplug::api::{Central, Characteristic, Manager as _, Peripheral as _, ScanFilter, WriteType};
use btleplug::platform::{Manager, Peripheral};
use uuid::Uuid;

const DEFAULT_SCAN_TIMEOUT: Duration = Duration::from_secs(5);

/// A discovered BLE device with its advertised services.
#[derive(Clone)]
pub struct Device {
    pub name: String,
    pub address: String,
    pub service_uuids: Vec<Uuid>,
    pub peripheral: Peripheral,
}

/// Scan for nearby BLE devices without applying product-specific filtering.
pub async fn scan_devices(timeout: Option<Duration>) -> Result<Vec<Device>, String> {
    let timeout = timeout.unwrap_or(DEFAULT_SCAN_TIMEOUT);

    let manager = Manager::new()
        .await
        .map_err(|e| format!("BLE manager init failed: {}", e))?;

    let adapters = manager
        .adapters()
        .await
        .map_err(|e| format!("No BLE adapters: {}", e))?;

    if adapters.is_empty() {
        return Err("No BLE adapter found".to_string());
    }

    for central in &adapters {
        central
            .start_scan(ScanFilter::default())
            .await
            .map_err(|e| format!("Scan failed: {}", e))?;
    }

    tokio::time::sleep(timeout).await;

    let mut peripherals = Vec::new();
    for central in &adapters {
        central
            .stop_scan()
            .await
            .map_err(|e| format!("Stop scan failed: {}", e))?;

        let adapter_peripherals = central
            .peripherals()
            .await
            .map_err(|e| format!("Failed to list peripherals: {}", e))?;
        peripherals.extend(adapter_peripherals);
    }

    let mut matched_devices = Vec::new();
    let mut seen_addresses = HashSet::new();
    for peripheral in peripherals {
        if let Ok(Some(props)) = peripheral.properties().await {
            let address = props.address.to_string();
            if !seen_addresses.insert(address.clone()) {
                continue;
            }

            let device = Device {
                name: props
                    .local_name
                    .clone()
                    .unwrap_or_else(|| format!("Unknown ({})", props.address)),
                address,
                service_uuids: props.services.clone(),
                peripheral,
            };
            matched_devices.push(device);
        }
    }

    Ok(matched_devices)
}

/// Connect to a peripheral and discover services.
pub async fn connect_and_discover(peripheral: &Peripheral) -> Result<(), String> {
    peripheral
        .connect()
        .await
        .map_err(|e| format!("Connect failed: {}", e))?;

    peripheral
        .discover_services()
        .await
        .map_err(|e| format!("Service discovery failed: {}", e))
}

/// Find a characteristic on a discovered peripheral.
pub fn find_characteristic(
    peripheral: &Peripheral,
    characteristic_uuid: Uuid,
) -> Result<Characteristic, String> {
    peripheral
        .characteristics()
        .iter()
        .find(|characteristic| characteristic.uuid == characteristic_uuid)
        .cloned()
        .ok_or_else(|| format!("Characteristic {} not found", characteristic_uuid))
}

/// Write bytes to a characteristic.
pub async fn write_characteristic(
    peripheral: &Peripheral,
    characteristic_uuid: Uuid,
    data: &[u8],
    write_type: WriteType,
) -> Result<(), String> {
    let target_char = find_characteristic(peripheral, characteristic_uuid)?;
    peripheral
        .write(&target_char, data, write_type)
        .await
        .map_err(|e| format!("Write failed: {}", e))
}

/// Read bytes from a characteristic.
pub async fn read_characteristic(
    peripheral: &Peripheral,
    characteristic_uuid: Uuid,
) -> Result<Vec<u8>, String> {
    let target_char = find_characteristic(peripheral, characteristic_uuid)?;
    peripheral
        .read(&target_char)
        .await
        .map_err(|e| format!("Read failed: {}", e))
}
