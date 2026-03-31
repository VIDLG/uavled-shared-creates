use crate::types::{
    SimulateEffectRequest, SimulateEffectResult, SimulatedSnapshot, ValidateEffectRequest,
    ValidateEffectResult,
};
use regex::Regex;
use serde_json::json;
use ts_js_effect::{process_source, sim};
use uavled_protocol::PRELUDE;

const ANIMATED_HINTS: &[&str] = &[
    "_frame",
    "every(",
    "wave(",
    "triangle(",
    "sawtooth(",
    "breathe(",
    "blink(",
    "effect",
    "style",
    "random(",
];

fn normalize_code(code: &str) -> String {
    let comment_re = Regex::new(r"//.*?$|/\*.*?\*/").expect("valid comment regex");
    comment_re.replace_all(code, "").to_lowercase()
}

fn missing_tick_error(code: &str) -> Option<String> {
    let normalized = normalize_code(code);
    if !normalized.contains("function update") {
        return None;
    }
    if normalized.contains("tick(") {
        return None;
    }
    if ANIMATED_HINTS.iter().any(|hint| normalized.contains(hint)) {
        return Some(
            "Animated effects must call tick() inside update(), preferably as the first statement."
                .to_string(),
        );
    }
    None
}

pub async fn validate_effect(req: ValidateEffectRequest) -> ValidateEffectResult {
    if let Some(error) = missing_tick_error(&req.code) {
        return ValidateEffectResult {
            valid: false,
            error: Some(error),
        };
    }

    tokio::task::spawn_blocking(move || {
        let source = process_source(&req.code, true, Some(PRELUDE));
        match sim::test_script(&source, 8) {
            Ok(()) => ValidateEffectResult {
                valid: true,
                error: None,
            },
            Err(e) => ValidateEffectResult {
                valid: false,
                error: Some(e),
            },
        }
    })
    .await
    .unwrap_or_else(|e| ValidateEffectResult {
        valid: false,
        error: Some(e.to_string()),
    })
}

pub async fn simulate_effect(req: SimulateEffectRequest) -> SimulateEffectResult {
    if let Some(error) = missing_tick_error(&req.code) {
        return SimulateEffectResult {
            success: false,
            frames: None,
            led_count: None,
            leds: None,
            leds_hex: None,
            snapshots: None,
            summary: None,
            error: Some(error),
        };
    }

    tokio::task::spawn_blocking(move || {
        let source = process_source(&req.code, true, Some(PRELUDE));
        match sim::run_frames(&source, req.frames, 8) {
            Ok(result) => {
                let snapshots = result
                    .snapshots
                    .iter()
                    .map(|snapshot| SimulatedSnapshot {
                        frame: snapshot.frame as u64,
                        leds: snapshot
                            .leds
                            .iter()
                            .map(|led| [led[0], led[1], led[2]])
                            .collect(),
                    })
                    .collect();

                SimulateEffectResult {
                    success: true,
                    frames: Some(result.frames as u64),
                    led_count: Some(result.led_count as u64),
                    leds: Some(sim::leds_to_json(&result.leds)),
                    leds_hex: Some(sim::leds_to_hex(&result.leds)),
                    snapshots: Some(snapshots),
                    summary: Some(json!(sim::analyze_effect(&result))),
                    error: None,
                }
            }
            Err(e) => SimulateEffectResult {
                success: false,
                frames: None,
                led_count: None,
                leds: None,
                leds_hex: None,
                snapshots: None,
                summary: None,
                error: Some(e),
            },
        }
    })
    .await
    .unwrap_or_else(|e| SimulateEffectResult {
        success: false,
        frames: None,
        led_count: None,
        leds: None,
        leds_hex: None,
        snapshots: None,
        summary: None,
        error: Some(e.to_string()),
    })
}
