use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct ValidateEffectRequest {
    pub code: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ValidateEffectResult {
    pub valid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SimulateEffectRequest {
    pub code: String,
    pub frames: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SimulatedSnapshot {
    pub frame: u64,
    pub leds: Vec<[u8; 3]>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SimulateEffectResult {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frames: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub led_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leds: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leds_hex: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshots: Option<Vec<SimulatedSnapshot>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ScanDevicesRequest;

#[derive(Debug, Clone, Serialize)]
pub struct AgentBleDevice {
    pub name: String,
    pub address: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanDevicesResult {
    pub found: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<AgentBleDevice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SendEffectRequest {
    pub code: String,
    pub device: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendEffectResult {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes_sent: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chunks: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ConnectDeviceRequest {
    pub device: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConnectDeviceResult {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<AgentBleDevice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConnectionStateResult {
    pub connected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_address: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DisconnectDeviceResult {
    pub disconnected: bool,
}

#[derive(Debug, Clone)]
pub struct OtaStartRequest {
    pub firmware: Vec<u8>,
    pub device: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OtaStartResult {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
