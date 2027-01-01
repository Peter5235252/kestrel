/// On-demand screen context: capture one screenshot and OCR it only when asked.
use crate::desktop;
use crate::util::{self, exit_ok};
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct ScreenContext {
    pub screenshot: String,
    pub text_path: String,
    pub text: String,
    pub ocr_available: bool,
    pub a11y_path: String,
    pub a11y_text: String,
    pub a11y_available: bool,
}

pub fn screen_context_dir() -> String {
    format!("{}/screen-context", util::state_dir().trim_end_matches('/'))
}

pub fn ensure_dir_for(path: &str) {
    util::ensure_dir_all(path);
}

fn file_ready(path: &str) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

fn remove_if_present(path: &str) {
    let _ = fs::remove_file(path);
}

fn try_capture_tool(tool: &str, args: &[String], output: &str) {
    let Some(program) = util::which(tool) else {
        return;
    };
    remove_if_present(output);
    let _ = util::run_capture(&program, args, Duration::from_secs(8));
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline && !file_ready(output) {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Captures one screenshot to `output` on demand, trying Wayland then X11 tools.
pub fn capture_screenshot(output: &str) -> Result<(), String> {
    if let Some(parent) = Path::new(output).parent() {
        if let Some(p) = parent.to_str() {
            if !p.is_empty() {
                util::ensure_dir_all(p);
            }
        }
    }
    remove_if_present(output);
    let tool_specs: [(&str, Vec<String>); 6] = [
        ("grim", vec![output.to_string()]),
        (
            "gnome-screenshot",
            vec!["-f".to_string(), output.to_string()],
        ),
        (
            "spectacle",
            vec!["-b".to_string(), "-n".to_string(), "-o".to_string(), output.to_string()],
        ),
        ("scrot", vec![output.to_string()]),
        ("maim", vec![output.to_string()]),
        (
            "import",
            vec!["-window".to_string(), "root".to_string(), output.to_string()],
        ),
    ];
    for (tool, args) in tool_specs {
        if util::which(tool).is_none() {
            continue;
        }
        try_capture_tool(tool, &args, output);
        if file_ready(output) {
            return Ok(());
        }
    }
    Err("no screenshot tool succeeded (install grim for Wayland, or gnome-screenshot/spectacle/scrot/maim for X11)".to_string())
}

fn run_ocr(image_path: &str) -> Option<String> {
    let program = util::which("tesseract")?;
    let args = vec![image_path.to_string(), "stdout".to_string()];
    let output = util::run_capture(&program, &args, Duration::from_secs(20)).ok()?;
    if exit_ok(&output) {
        Some(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        None
    }
}

/// Captures the screen and extracts text with local OCR if tesseract is installed.
pub fn capture_screen_context() -> Result<ScreenContext, String> {
    let dir = screen_context_dir();
    util::ensure_dir_all(&dir);
    let screenshot = format!("{}/screen.png", dir);
    capture_screenshot(&screenshot)?;
    let text_path = format!("{}/screen.txt", dir);
    let ocr = run_ocr(&screenshot);
    let ocr_available = ocr.is_some();
    let text = ocr.unwrap_or_default();
    let _ = fs::write(&text_path, &text);
    let a11y_path = format!("{}/atspi.txt", dir);
    let a11y_result = desktop::accessibility_snapshot();
    let a11y_available = a11y_result.is_ok();
    let a11y_text = a11y_result.unwrap_or_default();
    let _ = fs::write(&a11y_path, &a11y_text);
    Ok(ScreenContext {
        screenshot,
        text_path,
        text,
        ocr_available,
        a11y_path,
        a11y_text,
        a11y_available,
    })
}

fn copy_text_to_clipboard(path: &str, _text: &str) -> bool {
    if util::which("wl-copy").is_some() {
        let cmd = format!("wl-copy < {}", util::shell_quote(path));
        let output = util::run_capture(
            "/bin/sh",
            &["-c".to_string(), cmd],
            Duration::from_secs(5),
        );
        if matches!(output, Ok(ref o) if exit_ok(o)) {
            return true;
        }
    }
    if let Some(program) = util::which("xclip") {
        let args = vec![
            "-selection".to_string(),
            "clipboard".to_string(),
            "-i".to_string(),
            path.to_string(),
        ];
        let output = util::run_capture(&program, &args, Duration::from_secs(5));
        if matches!(output, Ok(ref o) if exit_ok(o)) {
            return true;
        }
    }
    false
}

pub fn copy_screen_text_to_clipboard(context: &ScreenContext) -> bool {
    if context.text.is_empty() {
        return false;
    }
    copy_text_to_clipboard(&context.text_path, &context.text)
}

pub fn run_screen_context() -> Result<(), String> {
    let context = capture_screen_context()?;
    print!(
        "screenshot: {}\ntext: {}\n",
        context.screenshot, context.text_path
    );
    if context.ocr_available {
        print!("{}", context.text);
        if !context.text.ends_with('\n') && !context.text.is_empty() {
            println!();
        }
    } else {
        println!("(OCR skipped: tesseract is not installed)");
    }
    if context.a11y_available {
        println!("accessibility: {}", context.a11y_path);
    }
    Ok(())
}
