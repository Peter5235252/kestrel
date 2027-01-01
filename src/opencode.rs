/// OpenCode integration: interrupting active OpenCode sessions via its CLI API.
use crate::util;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct StopReport {
    pub active: usize,
    pub interrupted: usize,
    pub errors: Vec<String>,
}

fn opencode_api(args: &[String]) -> Result<String, String> {
    let output = util::run_capture("opencode", args, Duration::from_secs(10))
        .map_err(|e| format!("could not run opencode: {}", e))?;
    if output.status.code() == Some(0) {
        return Ok(String::from_utf8_lossy(&output.stdout).to_string());
    }
    let invocation = args.join(" ");
    let stderr = util::trim_lossy(&output.stderr);
    if !stderr.is_empty() {
        Err(format!("opencode {} failed: {}", invocation, stderr))
    } else {
        Err(format!("opencode {} failed", invocation))
    }
}

pub fn parse_active_sessions(output: &str) -> Result<Vec<String>, String> {
    let root: serde_json::Value =
        serde_json::from_str(output).map_err(|_| "invalid response from opencode".to_string())?;
    let obj = root
        .as_object()
        .ok_or_else(|| "invalid response from opencode: expected a JSON object".to_string())?;
    let data = match obj.get("data") {
        Some(serde_json::Value::Object(map)) => map,
        Some(serde_json::Value::Null) | None => {
            return Err("opencode did not return an active-session map".to_string())
        }
        Some(_) => return Err("invalid response from opencode: data is not an object".to_string()),
    };
    Ok(data.keys().cloned().collect())
}

pub fn parse_interrupted(output: &str) -> bool {
    let Ok(root) = serde_json::from_str::<serde_json::Value>(output) else {
        return false;
    };
    root.get("interrupted")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

pub fn active_sessions() -> Result<Vec<String>, String> {
    let args = vec![
        "api".to_string(),
        "GET".to_string(),
        "/api/session/active".to_string(),
    ];
    let output = opencode_api(&args)?;
    parse_active_sessions(&output)
}

pub fn stop_active_sessions() -> Result<StopReport, String> {
    let session_ids = active_sessions()?;
    let mut report = StopReport {
        active: session_ids.len(),
        interrupted: 0,
        errors: Vec::new(),
    };
    for session_id in &session_ids {
        let path = format!("/api/session/{}/interrupt", session_id);
        let args = vec!["api".to_string(), "POST".to_string(), path];
        match opencode_api(&args) {
            Ok(interrupted) => {
                if parse_interrupted(&interrupted) {
                    report.interrupted += 1;
                }
            }
            Err(e) => report.errors.push(e),
        }
    }
    Ok(report)
}
