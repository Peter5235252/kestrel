use std::env;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// stderr log line, matching the original `logf`.
pub fn logf(msg: &str) {
    eprintln!("{}", msg);
}

pub fn home_dir() -> String {
    match env::var("HOME") {
        Ok(h) if !h.is_empty() => h,
        _ => ".".to_string(),
    }
}

pub fn state_dir() -> String {
    if let Ok(value) = env::var("KESTREL_STATE_DIR") {
        if !value.is_empty() {
            return value;
        }
    }
    if let Ok(value) = env::var("XDG_STATE_HOME") {
        if !value.is_empty() {
            return format!("{}/kestrel", value.trim_end_matches('/'));
        }
    }
    if let Ok(home) = env::var("HOME") {
        if !home.is_empty() {
            return format!("{}/.local/state/kestrel", home.trim_end_matches('/'));
        }
    }
    "kestrel-state".to_string()
}

pub fn is_executable(path: &str) -> bool {
    match fs::metadata(path) {
        Ok(m) => m.is_file() && (m.permissions().mode() & 0o111) != 0,
        Err(_) => false,
    }
}

/// Finds an executable in PATH, matching `which(..., AllowScripts)`.
pub fn which(name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    if name.contains('/') {
        return if is_executable(name) {
            Some(name.to_string())
        } else {
            None
        };
    }
    let path = env::var("PATH").unwrap_or_default();
    for dir in path.split(':') {
        if dir.is_empty() {
            continue;
        }
        let candidate = format!("{}/{}", dir.trim_end_matches('/'), name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

pub fn ensure_dir_all(path: &str) {
    if path.is_empty() || path == "/" {
        return;
    }
    let _ = fs::create_dir_all(path);
}

pub fn read_text(path: &str) -> io::Result<String> {
    fs::read_to_string(path)
}

pub fn write_text(path: &str, text: &str) -> io::Result<()> {
    fs::write(path, text)
}

pub fn exit_ok(output: &Output) -> bool {
    output.status.code() == Some(0)
}

pub fn trim_lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}

/// Runs a command with piped output and a timeout. Outputs are small (tool
/// adapters, planners, providers), so a bounded poll is sufficient.
pub fn run_capture(
    program: &str,
    args: &[String],
    timeout: Duration,
) -> io::Result<Output> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    run_command_capture(cmd, timeout)
}

pub fn run_command_capture(mut cmd: Command, timeout: Duration) -> io::Result<Output> {
    let mut child = cmd.spawn()?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait()? {
            Some(_) => break,
            None => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "command timed out"));
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
    child.wait_with_output()
}

pub fn path_exists_dir(path: &str) -> bool {
    Path::new(path).is_dir()
}

pub fn file_exists(path: &str) -> bool {
    Path::new(path).is_file()
}

pub fn shell_quote(value: &str) -> String {
    let mut safe = !value.is_empty();
    if safe {
        for c in value.bytes() {
            let ok_ascii = c.is_ascii_alphanumeric();
            let ok_punct = matches!(
                c,
                b'-' | b'_' | b'.' | b'/' | b':' | b'=' | b'@' | b'%' | b'+' | b','
            );
            if !ok_ascii && !ok_punct {
                safe = false;
                break;
            }
        }
    }
    if safe {
        return value.to_string();
    }
    let mut out = String::new();
    out.push('\'');
    for c in value.chars() {
        if c == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(c);
        }
    }
    out.push('\'');
    out
}
