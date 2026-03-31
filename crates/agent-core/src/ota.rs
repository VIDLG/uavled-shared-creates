use crate::types::{OtaStartRequest, OtaStartResult};
use ota_core::{transfer_firmware_to_device, transfer_firmware_to_device_with_hooks, OtaProgress};

pub async fn ota_start(req: OtaStartRequest) -> OtaStartResult {
    let bytes = req.firmware.len() as u64;
    let device = req.device.clone();

    match transfer_firmware_to_device(&req.firmware, req.device.as_deref()).await {
        Ok(()) => OtaStartResult {
            success: true,
            bytes: Some(bytes),
            device,
            error: None,
        },
        Err(error) => OtaStartResult {
            success: false,
            bytes: None,
            device,
            error: Some(error),
        },
    }
}

pub async fn ota_start_with_hooks<F, C>(
    req: OtaStartRequest,
    progress_cb: F,
    should_cancel: C,
) -> OtaStartResult
where
    F: Fn(OtaProgress),
    C: Fn() -> bool,
{
    let bytes = req.firmware.len() as u64;
    let device = req.device.clone();

    match transfer_firmware_to_device_with_hooks(&req.firmware, req.device.as_deref(), progress_cb, should_cancel).await {
        Ok(()) => OtaStartResult {
            success: true,
            bytes: Some(bytes),
            device,
            error: None,
        },
        Err(error) => OtaStartResult {
            success: false,
            bytes: None,
            device,
            error: Some(error),
        },
    }
}
