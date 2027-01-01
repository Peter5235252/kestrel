/// Local control channel for the running listener (status / pause / resume).
use std::env;
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlMode {
    Running,
    Paused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DaemonState {
    NotRunning,
    Running { pid: u64 },
    Paused { pid: u64 },
}

pub fn runtime_dir() -> String {
    if let Ok(value) = env::var("KESTREL_RUNTIME_DIR") {
        if !value.is_empty() {
            return value;
        }
    }
    if let Ok(value) = env::var("XDG_RUNTIME_DIR") {
        if !value.is_empty() {
            return format!("{}/kestrel", value.trim_end_matches('/'));
        }
    }
    if let Ok(home) = env::var("HOME") {
        if !home.is_empty() {
            return format!("{}/.local/state/kestrel", home.trim_end_matches('/'));
        }
    }
    "kestrel-runtime".to_string()
}

pub fn state_path(dir: &str) -> String {
    format!("{}/state", dir.trim_end_matches('/'))
}

pub fn pid_path(dir: &str) -> String {
    format!("{}/pid", dir.trim_end_matches('/'))
}

fn ensure_dir(path: &str) {
    if path.is_empty() || path == "/" {
        return;
    }
    let _ = fs::create_dir_all(path);
}

fn read_optional(path: &str) -> Option<String> {
    fs::read_to_string(path).ok()
}

pub fn parse_mode(text: &str) -> ControlMode {
    if text.trim() == "paused" {
        ControlMode::Paused
    } else {
        ControlMode::Running
    }
}

pub fn parse_pid(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.parse::<u64>() {
        Ok(v) if v != 0 => Some(v),
        _ => None,
    }
}

pub fn write_state_in(dir: &str, mode: ControlMode) -> Result<(), String> {
    ensure_dir(dir);
    let text = match mode {
        ControlMode::Running => "running\n",
        ControlMode::Paused => "paused\n",
    };
    fs::write(state_path(dir), text)
        .map_err(|_| format!("could not write control state in {}", dir))
}

pub fn read_state_in(dir: &str) -> ControlMode {
    match read_optional(&state_path(dir)) {
        Some(text) => parse_mode(&text),
        None => ControlMode::Running,
    }
}

pub fn write_pid_in(dir: &str) -> Result<(), String> {
    ensure_dir(dir);
    let pid = std::process::id();
    fs::write(pid_path(dir), format!("{}\n", pid))
        .map_err(|_| format!("could not write pid file in {}", dir))
}

pub fn read_pid_in(dir: &str) -> Option<u64> {
    read_optional(&pid_path(dir)).and_then(|t| parse_pid(&t))
}

pub fn pid_alive(pid: u64) -> bool {
    if pid == 0 {
        return false;
    }
    if let Ok(p) = i32::try_from(pid) {
        // Signal 0 checks existence/permissions without delivering a signal.
        let rc = unsafe { libc::kill(p, 0) };
        if rc == 0 {
            return true;
        }
        return std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
    }
    false
}

pub fn daemon_state_in(dir: &str) -> DaemonState {
    let pid = match read_pid_in(dir) {
        Some(p) => p,
        None => return DaemonState::NotRunning,
    };
    if !pid_alive(pid) {
        return DaemonState::NotRunning;
    }
    match read_state_in(dir) {
        ControlMode::Paused => DaemonState::Paused { pid },
        ControlMode::Running => DaemonState::Running { pid },
    }
}

pub fn daemon_state() -> DaemonState {
    daemon_state_in(&runtime_dir())
}

pub fn status_line(state: DaemonState) -> String {
    match state {
        DaemonState::NotRunning => "kestrel is not running".to_string(),
        DaemonState::Running { pid } => format!("kestrel is running (pid {})", pid),
        DaemonState::Paused { pid } => format!("kestrel is paused (pid {})", pid),
    }
}

pub fn pause_daemon() -> Result<String, String> {
    let dir = runtime_dir();
    match daemon_state_in(&dir) {
        DaemonState::NotRunning => Err("kestrel is not running".to_string()),
        DaemonState::Paused { pid } => Ok(format!("kestrel is already paused (pid {})", pid)),
        DaemonState::Running { pid } => {
            write_state_in(&dir, ControlMode::Paused)?;
            Ok(format!("paused kestrel (pid {})", pid))
        }
    }
}

pub fn resume_daemon() -> Result<String, String> {
    let dir = runtime_dir();
    match daemon_state_in(&dir) {
        DaemonState::NotRunning => Err("kestrel is not running".to_string()),
        DaemonState::Running { pid } => Ok(format!("kestrel is already running (pid {})", pid)),
        DaemonState::Paused { pid } => {
            write_state_in(&dir, ControlMode::Running)?;
            Ok(format!("resumed kestrel (pid {})", pid))
        }
    }
}

#[allow(dead_code)]
fn _unused(_: &Path) {}
