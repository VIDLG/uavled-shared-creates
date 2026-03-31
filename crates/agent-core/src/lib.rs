pub mod ble;
pub mod effect;
pub mod ota;
pub mod session;
pub mod types;

pub use ota_core::OtaProgress;
pub use types::{
    ConnectDeviceRequest, ConnectDeviceResult, ConnectionStateResult, DisconnectDeviceResult,
    OtaStartRequest, OtaStartResult, ScanDevicesRequest, ScanDevicesResult, SendEffectRequest,
    SendEffectResult, SimulateEffectRequest, SimulateEffectResult, ValidateEffectRequest,
    ValidateEffectResult,
};

pub async fn validate_effect(req: ValidateEffectRequest) -> ValidateEffectResult {
    effect::validate_effect(req).await
}

pub async fn simulate_effect(req: SimulateEffectRequest) -> SimulateEffectResult {
    effect::simulate_effect(req).await
}

pub async fn scan_devices(req: ScanDevicesRequest) -> ScanDevicesResult {
    ble::scan_devices(req).await
}

pub async fn connect_device(req: ConnectDeviceRequest) -> ConnectDeviceResult {
    ble::connect_device(req).await
}

pub fn get_connection_state() -> ConnectionStateResult {
    ble::get_connection_state()
}

pub fn disconnect_device() -> DisconnectDeviceResult {
    ble::disconnect_device()
}

pub async fn send_effect(req: SendEffectRequest) -> SendEffectResult {
    ble::send_effect(req).await
}

pub async fn ota_start(req: OtaStartRequest) -> OtaStartResult {
    ota::ota_start(req).await
}

pub async fn ota_start_with_hooks<F, C>(
    req: OtaStartRequest,
    progress_cb: F,
    should_cancel: C,
) -> OtaStartResult
where
    F: Fn(ota_core::OtaProgress),
    C: Fn() -> bool,
{
    ota::ota_start_with_hooks(req, progress_cb, should_cancel).await
}
