use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    future::Future,
    io::{self, BufRead, Write},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
};
use tokio::runtime::{Handle, Runtime};
use agent_core::{
    connect_device, disconnect_device, get_connection_state, ota_start_with_hooks, scan_devices,
    send_effect, simulate_effect, validate_effect, ConnectDeviceRequest, OtaProgress,
    OtaStartRequest, ScanDevicesRequest, SendEffectRequest, SimulateEffectRequest,
    ValidateEffectRequest,
};
use uuid::Uuid;

const PROTOCOL_VERSION: &str = "2025-03-26";
const OTA_CANCELLED_ERROR: &str = "OTA cancelled";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum OtaJobState {
    Running,
    Succeeded,
    Failed,
    CancelRequested,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OtaJobRecord {
    job_id: String,
    state: OtaJobState,
    #[serde(skip_serializing_if = "Option::is_none")]
    device_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sent_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

struct OtaJobEntry {
    record: OtaJobRecord,
    cancel_flag: Arc<AtomicBool>,
}

#[derive(Clone)]
struct HttpState {
    handle: Handle,
}

struct StartedOtaJob {
    job_id: String,
    device_id: Option<String>,
    bytes: u64,
}

fn ota_jobs() -> &'static Mutex<HashMap<String, OtaJobEntry>> {
    static JOBS: OnceLock<Mutex<HashMap<String, OtaJobEntry>>> = OnceLock::new();
    JOBS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn ota_job_snapshot(job_id: &str) -> Option<OtaJobRecord> {
    ota_jobs()
        .lock()
        .unwrap()
        .get(job_id)
        .map(|entry| entry.record.clone())
}

#[cfg(test)]
fn clear_ota_jobs() {
    ota_jobs().lock().unwrap().clear();
}

fn update_ota_job_progress(job_id: &str, progress: OtaProgress) {
    let mut jobs = ota_jobs().lock().unwrap();
    if let Some(job) = jobs.get_mut(job_id) {
        job.record.sent_bytes = Some(progress.sent as u64);
        job.record.bytes = Some(progress.total as u64);
    }
}

fn finish_ota_job(job_id: &str, result: agent_core::OtaStartResult) {
    let mut jobs = ota_jobs().lock().unwrap();
    if let Some(job) = jobs.get_mut(job_id) {
        job.record.bytes = result.bytes.or(job.record.bytes);
        if result.success {
            job.record.state = OtaJobState::Succeeded;
            job.record.sent_bytes = job.record.bytes;
            job.record.error = None;
        } else if matches!(result.error.as_deref(), Some(OTA_CANCELLED_ERROR)) {
            job.record.state = OtaJobState::Cancelled;
            job.record.error = Some(OTA_CANCELLED_ERROR.to_string());
        } else {
            job.record.state = OtaJobState::Failed;
            job.record.error = result.error.clone();
        }
    }
}

fn request_ota_cancel(job_id: &str) -> (Value, bool) {
    let mut jobs = ota_jobs().lock().unwrap();
    match jobs.get_mut(job_id) {
        Some(job) => match job.record.state {
            OtaJobState::Running => {
                job.cancel_flag.store(true, Ordering::SeqCst);
                job.record.state = OtaJobState::CancelRequested;
                job.record.error = Some("Cancellation requested".to_string());
                (
                    json!({
                        "job_id": job_id,
                        "cancelled": true,
                        "state": "cancel_requested",
                        "error": job.record.error,
                    }),
                    false,
                )
            }
            OtaJobState::CancelRequested => (
                json!({
                    "job_id": job_id,
                    "cancelled": true,
                    "state": "cancel_requested",
                    "error": job.record.error,
                }),
                false,
            ),
            _ => (
                json!({
                    "job_id": job_id,
                    "cancelled": false,
                    "state": "not_running",
                    "error": "Job is not running"
                }),
                true,
            ),
        },
        None => (
            json!({
                "job_id": job_id,
                "cancelled": false,
                "error": "Unknown job_id"
            }),
            true,
        ),
    }
}

fn start_ota_job_with_runner<R, Fut>(
    handle: &Handle,
    firmware: Vec<u8>,
    device: Option<String>,
    runner: R,
) -> StartedOtaJob
where
    R: FnOnce(
            OtaStartRequest,
            Arc<dyn Fn(OtaProgress) + Send + Sync>,
            Arc<AtomicBool>,
        ) -> Fut
        + Send
        + 'static,
    Fut: Future<Output = agent_core::OtaStartResult> + Send + 'static,
{
    let job_id = Uuid::new_v4().to_string();
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let total_bytes = firmware.len() as u64;

    {
        let mut jobs = ota_jobs().lock().unwrap();
        jobs.insert(
            job_id.clone(),
            OtaJobEntry {
                record: OtaJobRecord {
                    job_id: job_id.clone(),
                    state: OtaJobState::Running,
                    device_id: device.clone(),
                    bytes: Some(total_bytes),
                    sent_bytes: Some(0),
                    error: None,
                },
                cancel_flag: cancel_flag.clone(),
            },
        );
    }

    let spawned_job_id = job_id.clone();
    let progress_job_id = job_id.clone();
    let spawned_device = device.clone();
    let progress_cb: Arc<dyn Fn(OtaProgress) + Send + Sync> =
        Arc::new(move |progress| update_ota_job_progress(&progress_job_id, progress));

    handle.spawn(async move {
        let result = runner(
            OtaStartRequest {
                firmware,
                device: spawned_device,
            },
            progress_cb,
            cancel_flag,
        )
        .await;
        finish_ota_job(&spawned_job_id, result);
    });

    StartedOtaJob {
        job_id,
        device_id: device,
        bytes: total_bytes,
    }
}

fn write_json_line(value: &Value) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer(&mut stdout, value)?;
    stdout.write_all(b"\n")?;
    stdout.flush()
}

fn success_response(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn error_response(id: Option<Value>, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut error = json!({
        "code": code,
        "message": message,
    });
    if let Some(data) = data {
        error["data"] = data;
    }
    match id {
        Some(id) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": error,
        }),
        None => json!({
            "jsonrpc": "2.0",
            "error": error,
        }),
    }
}

fn text_and_structured(result: Value, is_error: bool) -> Value {
    json!({
        "content": [
            {
                "type": "text",
                "text": serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_string())
            }
        ],
        "structuredContent": result,
        "isError": is_error
    })
}

fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "get_connection_state",
            "title": "Get Connection State",
            "description": "Get the current BLE connection/session state.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            },
            "outputSchema": {
                "type": "object",
                "properties": {
                    "connected": {"type": "boolean"},
                    "device_address": {"type": "string"}
                },
                "required": ["connected"]
            }
        }),
        json!({
            "name": "scan_devices",
            "title": "Scan Devices",
            "description": "Scan nearby UAVLED BLE devices.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        }),
        json!({
            "name": "connect_device",
            "title": "Connect Device",
            "description": "Select a BLE device for the current session. Prefer explicit device_id.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "device_id": {"type": "string", "description": "BLE device address"}
                }
            }
        }),
        json!({
            "name": "disconnect_device",
            "title": "Disconnect Device",
            "description": "Clear the current BLE session.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        }),
        json!({
            "name": "validate_effect",
            "title": "Validate Effect",
            "description": "Validate a JS/TS LED effect script.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "code": {"type": "string"}
                },
                "required": ["code"]
            }
        }),
        json!({
            "name": "simulate_effect",
            "title": "Simulate Effect",
            "description": "Simulate a JS/TS LED effect script.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "code": {"type": "string"},
                    "frames": {"type": "integer"}
                },
                "required": ["code"]
            }
        }),
        json!({
            "name": "send_effect",
            "title": "Send Effect",
            "description": "Send a JS/TS LED effect to a device. Prefer explicit device_id.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "code": {"type": "string"},
                    "device_id": {"type": "string"}
                },
                "required": ["code"]
            }
        }),
        json!({
            "name": "ota_start",
            "title": "Start OTA",
            "description": "Start OTA for a firmware payload in the background and return a job_id immediately.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "firmware_base64": {"type": "string"},
                    "device_id": {"type": "string"}
                },
                "required": ["firmware_base64"]
            }
        }),
        json!({
            "name": "ota_status",
            "title": "OTA Status",
            "description": "Query OTA job status by job_id.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "job_id": {"type": "string"}
                },
                "required": ["job_id"]
            }
        }),
        json!({
            "name": "ota_cancel",
            "title": "OTA Cancel",
            "description": "Request cancellation for an OTA job by job_id.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "job_id": {"type": "string"}
                },
                "required": ["job_id"]
            }
        }),
    ]
}

fn handle_initialize(id: Value) -> Value {
    success_response(
        id,
        json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {
                "tools": {
                    "listChanged": false
                }
            },
            "serverInfo": {
                "name": "uavled-mcp",
                "version": "0.1.0"
            },
            "instructions": "Use explicit device_id and job_id where possible. Re-check state before writes."
        }),
    )
}

fn handle_tools_list(id: Value) -> Value {
    success_response(id, json!({ "tools": tool_definitions() }))
}

fn parse_required_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Missing required string argument: {}", key))
}

fn parse_optional_str(args: &Value, key: &str) -> Option<String> {
    args.get(key).and_then(Value::as_str).map(ToString::to_string)
}

fn decode_firmware_base64(encoded: &str) -> Result<Vec<u8>, String> {
    const TABLE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = Vec::new();
    let mut chunk = Vec::new();

    for ch in encoded.chars().filter(|c| !c.is_whitespace()) {
        if ch == '=' {
            chunk.push(64u8);
        } else if let Some(idx) = TABLE.find(ch) {
            chunk.push(idx as u8);
        } else {
            return Err("Invalid base64 input".to_string());
        }

        if chunk.len() == 4 {
            let a = chunk[0];
            let b = chunk[1];
            let c = chunk[2];
            let d = chunk[3];

            output.push((a << 2) | (b >> 4));
            if c != 64 {
                output.push(((b & 0x0f) << 4) | (c >> 2));
            }
            if d != 64 && c != 64 {
                output.push(((c & 0x03) << 6) | d);
            }
            chunk.clear();
        }
    }

    if !chunk.is_empty() {
        return Err("Invalid base64 padding".to_string());
    }

    Ok(output)
}

async fn handle_tools_call(handle: &Handle, id: Value, params: &Value) -> Value {
    let tool_name = match params.get("name").and_then(Value::as_str) {
        Some(name) => name,
        None => {
            return error_response(Some(id), -32602, "Missing tool name", None);
        }
    };
    let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

    let result = match tool_name {
        "get_connection_state" => {
            let result = get_connection_state();
            text_and_structured(serde_json::to_value(result).unwrap_or_else(|_| json!({})), false)
        }
        "scan_devices" => {
            let result = scan_devices(ScanDevicesRequest).await;
            let is_error = result.error.is_some();
            text_and_structured(serde_json::to_value(result).unwrap_or_else(|_| json!({})), is_error)
        }
        "connect_device" => {
            let result = connect_device(ConnectDeviceRequest {
                device: parse_optional_str(&args, "device_id"),
            })
            .await;
            let is_error = !result.success;
            text_and_structured(serde_json::to_value(result).unwrap_or_else(|_| json!({})), is_error)
        }
        "disconnect_device" => {
            let result = disconnect_device();
            text_and_structured(serde_json::to_value(result).unwrap_or_else(|_| json!({})), false)
        }
        "validate_effect" => {
            let code = match parse_required_str(&args, "code") {
                Ok(code) => code.to_string(),
                Err(msg) => return error_response(Some(id), -32602, &msg, None),
            };
            let result = validate_effect(ValidateEffectRequest { code }).await;
            let is_error = !result.valid;
            text_and_structured(serde_json::to_value(result).unwrap_or_else(|_| json!({})), is_error)
        }
        "simulate_effect" => {
            let code = match parse_required_str(&args, "code") {
                Ok(code) => code.to_string(),
                Err(msg) => return error_response(Some(id), -32602, &msg, None),
            };
            let frames = args.get("frames").and_then(Value::as_u64).unwrap_or(30) as usize;
            let result = simulate_effect(SimulateEffectRequest { code, frames }).await;
            let is_error = !result.success;
            text_and_structured(serde_json::to_value(result).unwrap_or_else(|_| json!({})), is_error)
        }
        "send_effect" => {
            let code = match parse_required_str(&args, "code") {
                Ok(code) => code.to_string(),
                Err(msg) => return error_response(Some(id), -32602, &msg, None),
            };
            let result = send_effect(SendEffectRequest {
                code,
                device: parse_optional_str(&args, "device_id"),
            })
            .await;
            let is_error = !result.success;
            text_and_structured(serde_json::to_value(result).unwrap_or_else(|_| json!({})), is_error)
        }
        "ota_start" => {
            let firmware_base64 = match parse_required_str(&args, "firmware_base64") {
                Ok(value) => value,
                Err(msg) => return error_response(Some(id), -32602, &msg, None),
            };
            let firmware = match decode_firmware_base64(firmware_base64) {
                Ok(bytes) => bytes,
                Err(msg) => return error_response(Some(id), -32602, &msg, None),
            };
            let device = parse_optional_str(&args, "device_id");
            let started = start_ota_job_with_runner(handle, firmware, device.clone(), |req, progress_cb, cancel_flag| async move {
                ota_start_with_hooks(
                    req,
                    move |progress| progress_cb(progress),
                    move || cancel_flag.load(Ordering::SeqCst),
                )
                .await
            });

            let output = json!({
                "job_id": started.job_id,
                "started": true,
                "state": "running",
                "device_id": started.device_id,
                "bytes": started.bytes,
                "sent_bytes": 0,
            });
            text_and_structured(output, false)
        }
        "ota_status" => {
            let job_id = match parse_required_str(&args, "job_id") {
                Ok(value) => value,
                Err(msg) => return error_response(Some(id), -32602, &msg, None),
            };
            match ota_job_snapshot(job_id) {
                Some(job) => {
                    text_and_structured(serde_json::to_value(job).unwrap_or_else(|_| json!({})), false)
                }
                None => {
                    let output = json!({
                        "job_id": job_id,
                        "error": "Unknown job_id"
                    });
                    text_and_structured(output, true)
                }
            }
        }
        "ota_cancel" => {
            let job_id = match parse_required_str(&args, "job_id") {
                Ok(value) => value.to_string(),
                Err(msg) => return error_response(Some(id), -32602, &msg, None),
            };
            let (output, is_error) = request_ota_cancel(&job_id);
            text_and_structured(output, is_error)
        }
        _ => return error_response(Some(id), -32601, "Unknown tool", None),
    };

    success_response(id, result)
}

async fn handle_message(handle: &Handle, message: Value) -> Option<Value> {
    let method = message.get("method").and_then(Value::as_str)?;
    let id = message.get("id").cloned();
    match method {
        "initialize" => id.map(handle_initialize),
        "notifications/initialized" => None,
        "ping" => id.map(|id| success_response(id, json!({}))),
        "tools/list" => id.map(handle_tools_list),
        "tools/call" => match id {
            Some(id) => Some(
                handle_tools_call(handle, id, message.get("params").unwrap_or(&json!({}))).await,
            ),
            None => None,
        },
        _ => id.map(|id| error_response(Some(id), -32601, "Method not found", None)),
    }
}

async fn handle_payload(handle: &Handle, value: Value) -> Option<Value> {
    match value {
        Value::Array(items) => {
            let mut responses = Vec::new();
            for item in items {
                if let Some(response) = handle_message(handle, item).await {
                    responses.push(response);
                }
            }
            if responses.is_empty() {
                None
            } else {
                Some(Value::Array(responses))
            }
        }
        other => handle_message(handle, other).await,
    }
}

async fn http_health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "server": "uavled-mcp",
        "transport": "http"
    }))
}

async fn http_tools() -> Json<Value> {
    Json(json!({ "tools": tool_definitions() }))
}

async fn http_rpc(State(state): State<HttpState>, Json(payload): Json<Value>) -> Response {
    match handle_payload(&state.handle, payload).await {
        Some(response) => Json(response).into_response(),
        None => StatusCode::NO_CONTENT.into_response(),
    }
}

pub async fn serve_http(addr: &str) -> Result<(), String> {
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("Failed to bind HTTP MCP listener on {}: {}", addr, e))?;
    let app = Router::new()
        .route("/health", get(http_health))
        .route("/tools", get(http_tools))
        .route("/rpc", post(http_rpc))
        .with_state(HttpState {
            handle: Handle::current(),
        });

    axum::serve(listener, app)
        .await
        .map_err(|e| format!("HTTP MCP server failed: {}", e))
}

pub fn serve_http_sync(addr: &str) -> Result<(), String> {
    let rt = Runtime::new().map_err(|e| e.to_string())?;
    rt.block_on(serve_http(addr))
}

pub fn serve_stdio_sync() -> Result<(), String> {
    let rt = Runtime::new().map_err(|e| e.to_string())?;
    let handle = rt.handle().clone();
    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }

        let value: Value = serde_json::from_str(&line)
            .map_err(|e| format!("Invalid JSON-RPC message: {}", e))?;

        if let Some(response) = rt.block_on(handle_payload(&handle, value)) {
            write_json_line(&response).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        clear_ota_jobs, decode_firmware_base64, ota_job_snapshot, request_ota_cancel,
        start_ota_job_with_runner, tool_definitions, OtaJobState, OTA_CANCELLED_ERROR,
    };
    use agent_core::{OtaProgress, OtaStartResult};
    use serde_json::json;
    use std::{
        sync::{Mutex, OnceLock},
        sync::atomic::Ordering,
        time::Duration,
    };
    use tokio::runtime::Runtime;

    fn test_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    #[test]
    fn tool_list_contains_core_tools() {
        let tools = tool_definitions();
        let names: Vec<_> = tools
            .iter()
            .filter_map(|tool| tool.get("name").and_then(|v| v.as_str()))
            .collect();
        assert!(names.contains(&"get_connection_state"));
        assert!(names.contains(&"scan_devices"));
        assert!(names.contains(&"ota_start"));
    }

    #[test]
    fn decodes_base64_payload() {
        let bytes = decode_firmware_base64("AQIDBA==").expect("base64 should decode");
        assert_eq!(bytes, vec![1, 2, 3, 4]);
    }

    #[test]
    fn ota_job_lifecycle_reaches_succeeded() {
        let _guard = test_lock().lock().unwrap();
        clear_ota_jobs();
        let rt = Runtime::new().expect("runtime");
        let started = start_ota_job_with_runner(
            rt.handle(),
            vec![1, 2, 3, 4],
            Some("AA:BB".to_string()),
            |req, progress_cb, _cancel_flag| async move {
                progress_cb(OtaProgress {
                    total: req.firmware.len(),
                    sent: 2,
                });
                progress_cb(OtaProgress {
                    total: req.firmware.len(),
                    sent: req.firmware.len(),
                });
                OtaStartResult {
                    success: true,
                    bytes: Some(req.firmware.len() as u64),
                    device: req.device,
                    error: None,
                }
            },
        );

        rt.block_on(async {
            tokio::time::sleep(Duration::from_millis(25)).await;
        });

        let snapshot = ota_job_snapshot(&started.job_id).expect("job should exist");
        assert_eq!(snapshot.state, OtaJobState::Succeeded);
        assert_eq!(snapshot.bytes, Some(4));
        assert_eq!(snapshot.sent_bytes, Some(4));
        assert_eq!(snapshot.device_id.as_deref(), Some("AA:BB"));
        clear_ota_jobs();
    }

    #[test]
    fn ota_job_lifecycle_can_be_cancelled() {
        let _guard = test_lock().lock().unwrap();
        clear_ota_jobs();
        let rt = Runtime::new().expect("runtime");
        let started = start_ota_job_with_runner(
            rt.handle(),
            vec![9, 8, 7, 6],
            Some("CC:DD".to_string()),
            |req, progress_cb, cancel_flag| async move {
                progress_cb(OtaProgress {
                    total: req.firmware.len(),
                    sent: 1,
                });
                loop {
                    if cancel_flag.load(Ordering::SeqCst) {
                        return OtaStartResult {
                            success: false,
                            bytes: None,
                            device: req.device,
                            error: Some(OTA_CANCELLED_ERROR.to_string()),
                        };
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            },
        );

        let (response, is_error) = request_ota_cancel(&started.job_id);
        assert!(!is_error);
        assert_eq!(response["cancelled"], json!(true));

        rt.block_on(async {
            tokio::time::sleep(Duration::from_millis(40)).await;
        });

        let snapshot = ota_job_snapshot(&started.job_id).expect("job should exist");
        assert_eq!(snapshot.state, OtaJobState::Cancelled);
        assert_eq!(snapshot.sent_bytes, Some(1));
        assert_eq!(snapshot.error.as_deref(), Some(OTA_CANCELLED_ERROR));
        clear_ota_jobs();
    }
}
