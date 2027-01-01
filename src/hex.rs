/// Hex (Anomaly's local voice dictation) integration.
use crate::launcher::home_dir;
use crate::util;
use std::env;
use std::time::Duration;

pub const HEX_INSTALL_HINT: &str = "Hex was not found. Kestrel releases bundle Hex; reinstall Kestrel or set KESTREL_HEX=/path/to/hex";

#[derive(Clone, Debug)]
pub struct HexStatus {
    pub running: bool,
    pub listener_status: String,
    pub capture_state: String,
    pub capture_recording: Option<String>,
}

impl HexStatus {
    pub fn is_recording(&self) -> bool {
        self.capture_recording.is_some()
            || self.capture_state == "recording"
            || self.capture_state == "transcribing"
    }
}

fn json_string_field(obj: &serde_json::Map<String, serde_json::Value>, key: &str, default: &str) -> Result<String, ()> {
    match obj.get(key) {
        None => Ok(default.to_string()),
        Some(serde_json::Value::String(s)) => Ok(s.clone()),
        Some(_) => Err(()),
    }
}

pub fn parse_hex_status(output: &str) -> Option<HexStatus> {
    let root: serde_json::Value = serde_json::from_str(output).ok()?;
    let obj = root.as_object()?;

    let (running, listener_status) = match obj.get("listener") {
        None => (false, String::new()),
        Some(serde_json::Value::Object(listener)) => {
            let running = match listener.get("running") {
                None => false,
                Some(serde_json::Value::Bool(b)) => *b,
                Some(_) => return None,
            };
            let status = json_string_field(listener, "status", "").ok()?;
            (running, status)
        }
        Some(_) => return None,
    };

    let (capture_state, capture_recording) = match obj.get("capture") {
        None => (String::new(), None),
        Some(serde_json::Value::Object(capture)) => {
            let state = json_string_field(capture, "state", "").ok()?;
            let recording = match capture.get("recording") {
                None | Some(serde_json::Value::Null) => None,
                Some(serde_json::Value::String(s)) => Some(s.clone()),
                Some(_) => return None,
            };
            (state, recording)
        }
        Some(_) => return None,
    };

    Some(HexStatus {
        running,
        listener_status,
        capture_state,
        capture_recording,
    })
}

fn exit_code(output: &std::process::Output) -> i32 {
    output.status.code().unwrap_or(-1)
}

/// Locates Hex: KESTREL_HEX, PATH, installed bundle, or a release-tarball sibling lib/hex.
pub fn hex_program() -> Option<String> {
    if let Ok(value) = env::var("KESTREL_HEX") {
        let configured = value.trim();
        if !configured.is_empty() && util::is_executable(configured) {
            return Some(configured.to_string());
        }
    }
    if let Some(path) = util::which("hex") {
        return Some(path);
    }
    let installed = format!("{}/.local/lib/kestrel/hex", home_dir().trim_end_matches('/'));
    if util::is_executable(&installed) {
        return Some(installed);
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(parent) = exe.parent() {
            let parent = parent.to_string_lossy().to_string();
            let sibling = format!("{}/lib/hex", parent.trim_end_matches('/'));
            if util::is_executable(&sibling) {
                return Some(sibling);
            }
            let next_to = format!("{}/hex", parent.trim_end_matches('/'));
            if util::is_executable(&next_to) {
                return Some(next_to);
            }
        }
    }
    None
}

fn hex_available() -> bool {
    hex_program().is_some()
}

fn run_hex(args: &[String]) -> Result<std::process::Output, String> {
    let program = hex_program().ok_or_else(|| HEX_INSTALL_HINT.to_string())?;
    util::run_capture(&program, args, Duration::from_secs(30))
        .map_err(|e| format!("could not run hex: {}", e))
}

fn hex_message(output: &std::process::Output) -> String {
    let out = util::trim_lossy(&output.stdout);
    if !out.is_empty() {
        return out;
    }
    let err = util::trim_lossy(&output.stderr);
    if !err.is_empty() {
        return err;
    }
    String::new()
}

fn hex_error(context: &str, output: &std::process::Output) -> String {
    let message = hex_message(output);
    if message.is_empty() {
        format!("hex {} failed", context)
    } else {
        format!("hex {} failed: {}", context, message)
    }
}

pub fn hex_status() -> Option<HexStatus> {
    if !hex_available() {
        return None;
    }
    let args = vec!["status".to_string(), "--json".to_string()];
    let output = run_hex(&args).ok()?;
    if exit_code(&output) != 0 {
        return None;
    }
    parse_hex_status(&String::from_utf8_lossy(&output.stdout))
}

pub fn hex_is_recording() -> bool {
    hex_status().map(|s| s.is_recording()).unwrap_or(false)
}

/// Toggles Hex dictation, starting Hex first when its CLI reports it isn't running.
pub fn toggle_hex_dictation() -> Result<String, String> {
    if !hex_available() {
        return Err(HEX_INSTALL_HINT.to_string());
    }
    let toggle_args = vec!["dictation".to_string(), "toggle".to_string()];
    let first = run_hex(&toggle_args)?;
    let first_code = exit_code(&first);
    if first_code == 0 {
        let message = hex_message(&first);
        return Ok(if message.is_empty() {
            "toggled Hex dictation".to_string()
        } else {
            message
        });
    }
    if first_code != 3 {
        return Err(hex_error("dictation toggle", &first));
    }
    let started = run_hex(&["start".to_string()])?;
    if exit_code(&started) != 0 {
        return Err(hex_error("start", &started));
    }
    let retry = run_hex(&toggle_args)?;
    if exit_code(&retry) != 0 {
        return Err(hex_error("dictation toggle", &retry));
    }
    let message = hex_message(&retry);
    Ok(if message.is_empty() {
        "started Hex and toggled dictation".to_string()
    } else {
        message
    })
}

/// Opens Hex, starting it hidden first when it isn't running, then shows its window.
pub fn open_hex() -> Result<String, String> {
    if !hex_available() {
        return Err(HEX_INSTALL_HINT.to_string());
    }
    let started = run_hex(&["start".to_string()])?;
    if exit_code(&started) != 0 {
        return Err(hex_error("start", &started));
    }
    let shown = run_hex(&["window".to_string(), "show".to_string()])?;
    if exit_code(&shown) != 0 {
        let _message = hex_message(&shown);
    }
    Ok("Hex".to_string())
}
