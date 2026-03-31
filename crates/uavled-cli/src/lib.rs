use serde_json::json;
use std::{fs, process};
use agent_core::{
    connect_device, disconnect_device, get_connection_state, ota_start, scan_devices,
    send_effect, simulate_effect, validate_effect, ConnectDeviceRequest, OtaStartRequest,
    ScanDevicesRequest, SendEffectRequest, SimulateEffectRequest, ValidateEffectRequest,
};

fn print_help() {
    println!("uavled CLI");
    println!();
    println!("Usage:");
    println!("  uavled effect validate <file|-e EXPR>");
    println!("  uavled effect simulate <file|-e EXPR> [--frames N]");
    println!("  uavled ble scan");
    println!("  uavled ble connect [--device ADDR]");
    println!("  uavled ble status");
    println!("  uavled ble disconnect");
    println!("  uavled ble send <file|-e EXPR> [--device ADDR]");
    println!("  uavled ota start <firmware.bin> [--device ADDR]");
    println!("  uavled mcp serve");
    println!("  uavled mcp serve-http [--bind ADDR]");
}

fn exit_json_error(message: impl Into<String>) -> ! {
    eprintln!("{}", json!({ "error": message.into() }));
    process::exit(1);
}

fn read_source(args: &[String]) -> String {
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-e" | "--eval" => {
                i += 1;
                if i >= args.len() {
                    exit_json_error("-e requires an expression");
                }
                return args[i].clone();
            }
            s if !s.starts_with('-') => {
                return fs::read_to_string(s)
                    .unwrap_or_else(|e| exit_json_error(format!("Error reading {}: {}", s, e)));
            }
            _ => i += 1,
        }
    }

    exit_json_error("No source provided. Use -e EXPR or specify a file.")
}

fn parse_device_arg(args: &[String]) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--device" {
            i += 1;
            if i >= args.len() {
                exit_json_error("--device requires an address");
            }
            return Some(args[i].clone());
        }
        i += 1;
    }
    None
}

fn parse_frames_arg(args: &[String], default: usize) -> usize {
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--frames" {
            i += 1;
            if i >= args.len() {
                exit_json_error("--frames requires a number");
            }
            return args[i]
                .parse::<usize>()
                .unwrap_or_else(|_| exit_json_error("--frames must be a valid integer"));
        }
        i += 1;
    }
    default
}

fn parse_firmware_path(args: &[String]) -> String {
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--device" => i += 2,
            s if !s.starts_with('-') => return s.to_string(),
            _ => i += 1,
        }
    }

    exit_json_error("firmware.bin path required");
}

async fn cmd_effect_validate(args: &[String]) {
    let code = read_source(args);
    let result = validate_effect(ValidateEffectRequest { code }).await;
    println!(
        "{}",
        serde_json::to_string(&result)
            .unwrap_or_else(|e| json!({"valid": false, "error": e.to_string()}).to_string())
    );
    if !result.valid {
        process::exit(1);
    }
}

async fn cmd_effect_simulate(args: &[String]) {
    let code = read_source(args);
    let frames = parse_frames_arg(args, 30);
    let result = simulate_effect(SimulateEffectRequest { code, frames }).await;
    println!(
        "{}",
        serde_json::to_string(&result)
            .unwrap_or_else(|e| json!({"success": false, "error": e.to_string()}).to_string())
    );
    if !result.success {
        process::exit(1);
    }
}

async fn cmd_ble_scan() {
    let result = scan_devices(ScanDevicesRequest).await;
    println!(
        "{}",
        serde_json::to_string(&result)
            .unwrap_or_else(|e| json!({"found": false, "error": e.to_string()}).to_string())
    );
    if !result.found && result.error.is_some() {
        process::exit(1);
    }
}

async fn cmd_ble_connect(args: &[String]) {
    let device = parse_device_arg(args);
    let result = connect_device(ConnectDeviceRequest { device }).await;
    println!(
        "{}",
        serde_json::to_string(&result)
            .unwrap_or_else(|e| json!({"success": false, "error": e.to_string()}).to_string())
    );
    if !result.success {
        process::exit(1);
    }
}

fn cmd_ble_status() {
    let result = get_connection_state();
    println!(
        "{}",
        serde_json::to_string(&result)
            .unwrap_or_else(|e| json!({"connected": false, "error": e.to_string()}).to_string())
    );
}

fn cmd_ble_disconnect() {
    let result = disconnect_device();
    println!(
        "{}",
        serde_json::to_string(&result)
            .unwrap_or_else(|e| json!({"disconnected": false, "error": e.to_string()}).to_string())
    );
}

async fn cmd_ble_send(args: &[String]) {
    let code = read_source(args);
    let device = parse_device_arg(args);
    let result = send_effect(SendEffectRequest { code, device }).await;
    println!(
        "{}",
        serde_json::to_string(&result)
            .unwrap_or_else(|e| json!({"success": false, "error": e.to_string()}).to_string())
    );
    if !result.success {
        process::exit(1);
    }
}

async fn cmd_ota_start(args: &[String]) {
    let firmware_path = parse_firmware_path(args);
    let firmware = fs::read(&firmware_path).unwrap_or_else(|e| {
        exit_json_error(format!("Failed to read firmware {}: {}", firmware_path, e))
    });
    let device = parse_device_arg(args);

    let result = ota_start(OtaStartRequest { firmware, device }).await;
    println!(
        "{}",
        serde_json::to_string(&result)
            .unwrap_or_else(|e| json!({"success": false, "error": e.to_string()}).to_string())
    );
    if !result.success {
        process::exit(1);
    }
}

async fn run_with_args(args: Vec<String>) {
    if args.is_empty() {
        print_help();
        return;
    }

    match args[0].as_str() {
        "-h" | "--help" | "help" => print_help(),
        "effect" => {
            if args.len() < 2 {
                exit_json_error("Missing effect subcommand");
            }
            match args[1].as_str() {
                "validate" => cmd_effect_validate(&args[2..]).await,
                "simulate" => cmd_effect_simulate(&args[2..]).await,
                _ => exit_json_error(format!("Unknown effect subcommand: {}", args[1])),
            }
        }
        "ble" => {
            if args.len() < 2 {
                exit_json_error("Missing ble subcommand");
            }
            match args[1].as_str() {
                "scan" => cmd_ble_scan().await,
                "connect" => cmd_ble_connect(&args[2..]).await,
                "status" => cmd_ble_status(),
                "disconnect" => cmd_ble_disconnect(),
                "send" => cmd_ble_send(&args[2..]).await,
                _ => exit_json_error(format!("Unknown ble subcommand: {}", args[1])),
            }
        }
        "ota" => {
            if args.len() < 2 {
                exit_json_error("Missing ota subcommand");
            }
            match args[1].as_str() {
                "start" => cmd_ota_start(&args[2..]).await,
                _ => exit_json_error(format!("Unknown ota subcommand: {}", args[1])),
            }
        }
        "mcp" => {
            if args.len() < 2 {
                exit_json_error("Missing mcp subcommand");
            }
            match args[1].as_str() {
                "serve" => exit_json_error("mcp serve should be handled before async dispatch"),
                _ => exit_json_error(format!("Unknown mcp subcommand: {}", args[1])),
            }
        }
        _ => exit_json_error(format!("Unknown command: {}", args[0])),
    }
}

pub fn main_sync_with_args(args: Vec<String>) {
    let rt = tokio::runtime::Runtime::new()
        .unwrap_or_else(|e| panic!("Failed to create tokio runtime: {}", e));
    rt.block_on(run_with_args(args));
}

pub fn main_sync() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    main_sync_with_args(args);
}

#[cfg(test)]
mod tests {
    use super::{parse_device_arg, parse_firmware_path, parse_frames_arg};

    #[test]
    fn parse_device_arg_returns_value() {
        let args = vec!["--device".to_string(), "AA:BB".to_string()];
        assert_eq!(parse_device_arg(&args), Some("AA:BB".to_string()));
    }

    #[test]
    fn parse_frames_arg_returns_default_when_absent() {
        let args = vec!["-e".to_string(), "code".to_string()];
        assert_eq!(parse_frames_arg(&args, 30), 30);
    }

    #[test]
    fn parse_frames_arg_reads_explicit_value() {
        let args = vec!["--frames".to_string(), "120".to_string()];
        assert_eq!(parse_frames_arg(&args, 30), 120);
    }

    #[test]
    fn parse_firmware_path_reads_positional_arg() {
        let args = vec![
            "firmware.bin".to_string(),
            "--device".to_string(),
            "AA:BB".to_string(),
        ];
        assert_eq!(parse_firmware_path(&args), "firmware.bin".to_string());
    }
}
