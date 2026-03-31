use crate::{
    session,
    types::{
        AgentBleDevice, ConnectDeviceRequest, ConnectDeviceResult, ConnectionStateResult,
        DisconnectDeviceResult, ScanDevicesRequest, ScanDevicesResult, SendEffectRequest,
        SendEffectResult,
    },
};
use ts_js_effect::ts;
use uavled_protocol::{scan_uavled, send_script_to_device};

pub async fn scan_devices(_req: ScanDevicesRequest) -> ScanDevicesResult {
    match scan_uavled(None).await {
        Ok(devices) => ScanDevicesResult {
            found: !devices.is_empty(),
            devices: devices
                .iter()
                .map(|device| AgentBleDevice {
                    name: device.name.clone(),
                    address: device.address.clone(),
                })
                .collect(),
            error: None,
        },
        Err(e) => ScanDevicesResult {
            found: false,
            devices: Vec::new(),
            error: Some(e),
        },
    }
}

pub async fn send_effect(req: SendEffectRequest) -> SendEffectResult {
    let device = req.device.or_else(session::get_current_device);
    let source = ts::strip_types(&req.code);

    match send_script_to_device(&source, device.as_deref()).await {
        Ok(result) => SendEffectResult {
            success: true,
            bytes_sent: Some(result.bytes_sent as u64),
            chunks: Some(result.chunks as u64),
            device,
            error: None,
        },
        Err(e) => SendEffectResult {
            success: false,
            bytes_sent: None,
            chunks: None,
            device,
            error: Some(e),
        },
    }
}

pub async fn connect_device(req: ConnectDeviceRequest) -> ConnectDeviceResult {
    match scan_uavled(None).await {
        Ok(devices) => {
            let selected = if let Some(device_addr) = req.device {
                devices
                    .into_iter()
                    .find(|device| device.address == device_addr)
                    .ok_or_else(|| format!("Device {} not found", device_addr))
            } else if devices.is_empty() {
                Err("No BLE device found".to_string())
            } else if devices.len() == 1 {
                Ok(devices.into_iter().next().expect("single device exists"))
            } else {
                Err("Multiple BLE devices found; select one before connecting".to_string())
            };

            match selected {
                Ok(device) => {
                    session::set_current_device(Some(device.address.clone()));
                    ConnectDeviceResult {
                        success: true,
                        device: Some(AgentBleDevice {
                            name: device.name,
                            address: device.address,
                        }),
                        error: None,
                    }
                }
                Err(error) => ConnectDeviceResult {
                    success: false,
                    device: None,
                    error: Some(error),
                },
            }
        }
        Err(error) => ConnectDeviceResult {
            success: false,
            device: None,
            error: Some(error),
        },
    }
}

pub fn disconnect_device() -> DisconnectDeviceResult {
    let disconnected = session::get_current_device().is_some();
    session::set_current_device(None);
    DisconnectDeviceResult { disconnected }
}

pub fn get_connection_state() -> ConnectionStateResult {
    let device_address = session::get_current_device();
    ConnectionStateResult {
        connected: device_address.is_some(),
        device_address,
    }
}
