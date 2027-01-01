/// Linux desktop adapters for X11 and Wayland: window control, text injection, AT-SPI.
use crate::config::Config;
use crate::util::{self, exit_ok};
use std::env;
use std::time::Duration;

pub fn wayland_active() -> bool {
    env::var("WAYLAND_DISPLAY").map(|v| !v.is_empty()).unwrap_or(false)
}

pub fn x11_active() -> bool {
    env::var("DISPLAY").map(|v| !v.is_empty()).unwrap_or(false)
}

pub fn session_type() -> String {
    if wayland_active() {
        if x11_active() {
            "wayland+xwayland".to_string()
        } else {
            "wayland".to_string()
        }
    } else if x11_active() {
        "x11".to_string()
    } else {
        "unknown".to_string()
    }
}

fn has_tool(name: &str) -> bool {
    util::which(name).is_some()
}

fn quote_escape(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn run_capture_tool(program: &str, args: &[String], timeout: Duration) -> Result<std::process::Output, String> {
    let resolved = util::which(program).ok_or_else(|| format!("{} was not found in PATH", program))?;
    let out = util::run_capture(&resolved, args, timeout)
        .map_err(|e| format!("could not run {}: {}", program, e))?;
    Ok(out)
}

/// Runs a tool and returns Ok only when it exits successfully.
pub fn run_tool(program: &str, args: &[String], label: &str) -> Result<(), String> {
    let output = run_capture_tool(program, args, Duration::from_secs(5))?;
    if exit_ok(&output) {
        return Ok(());
    }
    let detail = util::trim_lossy(&output.stderr);
    if detail.is_empty() {
        let out = util::trim_lossy(&output.stdout);
        if out.is_empty() {
            return Err(format!("{} failed", label));
        }
        return Err(format!("{} failed: {}", label, out));
    }
    Err(format!("{} failed: {}", label, detail))
}

pub fn window_focus(query: &str) -> Result<(), String> {
    let target = query.trim();
    if target.is_empty() {
        return Err("window focus needs a non-empty title or app name".to_string());
    }
    let escaped = quote_escape(target);
    let mut last_error = String::new();

    if has_tool("swaymsg") {
        let commands = vec![
            format!("[title=\"{}\"] focus", escaped),
            format!("[app_id=\"{}\"] focus", escaped),
        ];
        for command in commands {
            match run_tool("swaymsg", &[command], "sway focus") {
                Ok(()) => return Ok(()),
                Err(e) => last_error = e,
            }
        }
    }
    if has_tool("hyprctl") {
        for command in [format!("title:{}", escaped), format!("class:{}", escaped)] {
            let args = vec!["dispatch".to_string(), "focuswindow".to_string(), command];
            match run_tool("hyprctl", &args, "hyprland focus") {
                Ok(()) => return Ok(()),
                Err(e) => last_error = e,
            }
        }
    }
    if has_tool("kdotool") {
        let args = vec![
            "search".to_string(),
            "--name".to_string(),
            target.to_string(),
            "windowactivate".to_string(),
        ];
        match run_tool("kdotool", &args, "kdotool focus") {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if has_tool("wmctrl") {
        let args = vec!["-a".to_string(), target.to_string()];
        match run_tool("wmctrl", &args, "wmctrl focus") {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if has_tool("xdotool") {
        let args = vec![
            "search".to_string(),
            "--name".to_string(),
            target.to_string(),
            "windowactivate".to_string(),
        ];
        match run_tool("xdotool", &args, "xdotool focus") {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if last_error.is_empty() {
        Err(format!(
            "no window manager adapter found for {} (install swaymsg/hyprctl/kdotool for Wayland, or wmctrl/xdotool for X11)",
            session_type()
        ))
    } else {
        Err(format!("could not focus window \"{}\": {}", target, last_error))
    }
}

pub fn window_cycle(next: bool) -> Result<(), String> {
    let direction = if next { "next" } else { "prev" };
    let mut last_error = String::new();
    if has_tool("swaymsg") {
        let args = vec!["focus".to_string(), direction.to_string()];
        match run_tool("swaymsg", &args, "sway focus") {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if has_tool("hyprctl") {
        let result = if next {
            let args = vec!["dispatch".to_string(), "cyclenext".to_string()];
            run_tool("hyprctl", &args, "hyprland cycle")
        } else {
            let args = vec![
                "dispatch".to_string(),
                "cyclenext".to_string(),
                "prev".to_string(),
            ];
            run_tool("hyprctl", &args, "hyprland cycle")
        };
        match result {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if has_tool("kdotool") {
        let key = if next { "alt+Tab" } else { "alt+shift+Tab" };
        let args = vec!["key".to_string(), key.to_string()];
        match run_tool("kdotool", &args, "kdotool cycle") {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if has_tool("xdotool") && x11_active() {
        let key = if next { "alt+Tab" } else { "alt+shift+Tab" };
        let args = vec!["key".to_string(), key.to_string()];
        match run_tool("xdotool", &args, "xdotool cycle") {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if last_error.is_empty() {
        Err(format!(
            "no window-cycling adapter found for {} (install swaymsg/hyprctl/kdotool for Wayland, or xdotool for X11)",
            session_type()
        ))
    } else {
        Err(format!("could not cycle windows: {}", last_error))
    }
}

pub fn window_close_active() -> Result<(), String> {
    let mut last_error = String::new();
    if has_tool("swaymsg") {
        match run_tool("swaymsg", &["kill".to_string()], "sway close") {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if has_tool("hyprctl") {
        let args = vec!["dispatch".to_string(), "killactive".to_string()];
        match run_tool("hyprctl", &args, "hyprland close") {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if has_tool("kdotool") {
        let args = vec!["getactivewindow".to_string(), "windowclose".to_string()];
        match run_tool("kdotool", &args, "kdotool close") {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if has_tool("xdotool") && x11_active() {
        let args = vec!["key".to_string(), "alt+F4".to_string()];
        match run_tool("xdotool", &args, "xdotool close") {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if has_tool("wmctrl") {
        let args = vec!["-c".to_string(), ":ACTIVE:".to_string()];
        match run_tool("wmctrl", &args, "wmctrl close") {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if last_error.is_empty() {
        Err(format!("no window-close adapter found for {}", session_type()))
    } else {
        Err(format!("could not close active window: {}", last_error))
    }
}

/// Types text into the focused window (Wayland: wtype/ydotool, X11: xdotool).
pub fn type_text(text: &str) -> Result<(), String> {
    if text.is_empty() {
        return Ok(());
    }
    let mut last_error = String::new();
    if has_tool("wtype") && wayland_active() {
        let args = vec!["--".to_string(), text.to_string()];
        match run_tool("wtype", &args, "wtype") {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if has_tool("xdotool") && x11_active() {
        let args = vec!["type".to_string(), "--".to_string(), text.to_string()];
        match run_tool("xdotool", &args, "xdotool type") {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if has_tool("ydotool") {
        let args = vec!["type".to_string(), text.to_string()];
        match run_tool("ydotool", &args, "ydotool type") {
            Ok(()) => return Ok(()),
            Err(e) => last_error = e,
        }
    }
    if last_error.is_empty() {
        Err(format!(
            "no text-injection tool found for {} (install wtype for Wayland, or xdotool/ydotool)",
            session_type()
        ))
    } else {
        Err(format!("could not type text: {}", last_error))
    }
}

#[derive(Clone, Debug)]
pub struct A11yRef {
    pub service: String,
    pub path: String,
    pub depth: usize,
}

fn extract_quoted(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'"' || c == b'\'' {
            let quote = c;
            i += 1;
            let mut value: Vec<u8> = Vec::new();
            while i < bytes.len() {
                let b = bytes[i];
                if b == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    value.push(bytes[i]);
                    i += 1;
                    continue;
                }
                if b == quote {
                    i += 1;
                    break;
                }
                value.push(b);
                i += 1;
            }
            let s = String::from_utf8_lossy(&value).to_string();
            if !s.is_empty() {
                out.push(s);
            }
            continue;
        }
        i += 1;
    }
    out
}

fn a11y_backend() -> String {
    if has_tool("busctl") {
        "busctl".to_string()
    } else if has_tool("gdbus") {
        "gdbus".to_string()
    } else {
        String::new()
    }
}

fn a11y_address() -> Option<String> {
    let backend = a11y_backend();
    if backend == "busctl" {
        let args = vec![
            "--user".to_string(),
            "call".to_string(),
            "org.a11y.Bus".to_string(),
            "/org/a11y/bus".to_string(),
            "org.a11y.Bus".to_string(),
            "GetAddress".to_string(),
        ];
        let output = run_capture_tool("busctl", &args, Duration::from_secs(2)).ok()?;
        if !exit_ok(&output) {
            return None;
        }
        let values = extract_quoted(&String::from_utf8_lossy(&output.stdout));
        values.into_iter().next()
    } else if backend == "gdbus" {
        let args = vec![
            "call".to_string(),
            "--session".to_string(),
            "--dest".to_string(),
            "org.a11y.Bus".to_string(),
            "--object-path".to_string(),
            "/org/a11y/bus".to_string(),
            "--method".to_string(),
            "org.a11y.Bus.GetAddress".to_string(),
        ];
        let output = run_capture_tool("gdbus", &args, Duration::from_secs(2)).ok()?;
        if !exit_ok(&output) {
            return None;
        }
        let values = extract_quoted(&String::from_utf8_lossy(&output.stdout));
        values.into_iter().next()
    } else {
        None
    }
}

pub fn accessibility_available() -> bool {
    a11y_address().is_some()
}

fn a11y_children(addr: &str, service: &str, path: &str) -> Result<Vec<A11yRef>, String> {
    let backend = a11y_backend();
    let output = if backend == "busctl" {
        let args = vec![
            format!("--address={}", addr),
            "call".to_string(),
            service.to_string(),
            path.to_string(),
            "org.a11y.atspi.Accessible".to_string(),
            "GetChildren".to_string(),
        ];
        run_capture_tool("busctl", &args, Duration::from_secs(2))?
    } else if backend == "gdbus" {
        let args = vec![
            "call".to_string(),
            "--address".to_string(),
            addr.to_string(),
            "--dest".to_string(),
            service.to_string(),
            "--object-path".to_string(),
            path.to_string(),
            "--method".to_string(),
            "org.a11y.atspi.Accessible.GetChildren".to_string(),
        ];
        run_capture_tool("gdbus", &args, Duration::from_secs(2))?
    } else {
        return Err("neither busctl nor gdbus is installed".to_string());
    };
    if !exit_ok(&output) {
        return Err("AT-SPI GetChildren failed".to_string());
    }
    let values = extract_quoted(&String::from_utf8_lossy(&output.stdout));
    let mut refs = Vec::with_capacity(values.len() / 2);
    let mut i = 0usize;
    while i + 1 < values.len() {
        refs.push(A11yRef {
            service: values[i].clone(),
            path: values[i + 1].clone(),
            depth: 0,
        });
        i += 2;
    }
    Ok(refs)
}

fn a11y_property(addr: &str, service: &str, path: &str, name: &str) -> Option<String> {
    let backend = a11y_backend();
    let output = if backend == "busctl" {
        let args = vec![
            format!("--address={}", addr),
            "get-property".to_string(),
            service.to_string(),
            path.to_string(),
            "org.a11y.atspi.Accessible".to_string(),
            name.to_string(),
        ];
        run_capture_tool("busctl", &args, Duration::from_secs(2)).ok()?
    } else if backend == "gdbus" {
        let args = vec![
            "call".to_string(),
            "--address".to_string(),
            addr.to_string(),
            "--dest".to_string(),
            service.to_string(),
            "--object-path".to_string(),
            path.to_string(),
            "--method".to_string(),
            "org.freedesktop.DBus.Properties.Get".to_string(),
            "org.a11y.atspi.Accessible".to_string(),
            name.to_string(),
        ];
        run_capture_tool("gdbus", &args, Duration::from_secs(2)).ok()?
    } else {
        return None;
    };
    if !exit_ok(&output) {
        return None;
    }
    extract_quoted(&String::from_utf8_lossy(&output.stdout))
        .into_iter()
        .next()
}

fn a11y_role(addr: &str, service: &str, path: &str) -> Option<String> {
    let backend = a11y_backend();
    let output = if backend == "busctl" {
        let args = vec![
            format!("--address={}", addr),
            "call".to_string(),
            service.to_string(),
            path.to_string(),
            "org.a11y.atspi.Accessible".to_string(),
            "GetRoleName".to_string(),
        ];
        run_capture_tool("busctl", &args, Duration::from_secs(2)).ok()?
    } else if backend == "gdbus" {
        let args = vec![
            "call".to_string(),
            "--address".to_string(),
            addr.to_string(),
            "--dest".to_string(),
            service.to_string(),
            "--object-path".to_string(),
            path.to_string(),
            "--method".to_string(),
            "org.a11y.atspi.Accessible.GetRoleName".to_string(),
        ];
        run_capture_tool("gdbus", &args, Duration::from_secs(2)).ok()?
    } else {
        return None;
    };
    if !exit_ok(&output) {
        return None;
    }
    extract_quoted(&String::from_utf8_lossy(&output.stdout))
        .into_iter()
        .next()
}

/// Builds a compact text snapshot of accessible applications/windows (AT-SPI).
pub fn accessibility_snapshot() -> Result<String, String> {
    let addr = a11y_address()
        .ok_or_else(|| "AT-SPI bus is unavailable (install/accessibility-enable at-spi2-core)".to_string())?;
    let mut refs = a11y_children(
        &addr,
        "org.a11y.atspi.Registry",
        "/org/a11y/atspi/accessible/root",
    )?;
    let mut out = String::new();
    let mut i = 0usize;
    let mut processed = 0usize;
    while i < refs.len() && processed < 32 {
        let service = refs[i].service.clone();
        let path = refs[i].path.clone();
        let depth = refs[i].depth;
        let name = a11y_property(&addr, &service, &path, "Name").unwrap_or_default();
        let role = a11y_role(&addr, &service, &path).unwrap_or_default();
        if !name.is_empty() || !role.is_empty() {
            for _ in 0..depth {
                out.push_str("  ");
            }
            out.push_str("- ");
            if !name.is_empty() {
                out.push_str(&format!("\"{}\" ", name));
            }
            out.push_str(&format!("({})\n", role));
        }
        if depth < 2 && refs.len() < 60 {
            if let Ok(children) = a11y_children(&addr, &service, &path) {
                let limit = children.len().min(10);
                for child in children.into_iter().take(limit) {
                    refs.push(A11yRef {
                        service: child.service,
                        path: child.path,
                        depth: depth + 1,
                    });
                }
            }
        }
        i += 1;
        processed += 1;
    }
    if out.is_empty() {
        Ok("(no accessible applications reported; enable accessibility for your apps)\n".to_string())
    } else {
        Ok(out)
    }
}

#[allow(dead_code)]
fn _keep_config(_: &Config) {}
