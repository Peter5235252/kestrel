/// Local diagnostics: `doctor` setup checks and `calibrate` energy-gate measurement.
use crate::actions;
use crate::asr;
use crate::audio;
use crate::bpe;
use crate::config::Config;
use crate::control::{self, DaemonState};
use crate::desktop;
use crate::gate;
use crate::hex;
use crate::launcher;
use crate::providers;
use crate::skills::{self, normalize_words};
use crate::util;
use std::env;
use std::time::{Duration, Instant};

fn out_line(line: &str) {
    println!("{}", line);
}
fn ok_line(name: &str, detail: &str) {
    out_line(&format!("ok    {}: {}", name, detail));
}
fn fail_line(name: &str, detail: &str) {
    out_line(&format!("FAIL  {}: {}", name, detail));
}
fn warn_line(name: &str, detail: &str) {
    out_line(&format!("warn  {}: {}", name, detail));
}
fn info_line(name: &str, detail: &str) {
    out_line(&format!("info  {}: {}", name, detail));
}

/// Runs local setup checks. Returns 0 when every required check passes, 1 otherwise.
pub fn run_doctor(cfg: &Config) -> u8 {
    let mut failures = 0u64;

    if cfg.config_path.is_empty() {
        info_line("config", "no config file (defaults + CLI flags)");
    } else {
        ok_line("config", &cfg.config_path);
    }

    if cfg.asr_model_dir.is_empty() {
        fail_line("asr", "asr_model_dir is empty");
        failures += 1;
    } else if asr::asr_model_available(&cfg.asr_model_dir) {
        ok_line(
            "asr",
            &format!("{} (streaming 2026 model)", cfg.asr_model_dir),
        );
        match bpe::ensure_bpe_vocab(&cfg.asr_model_dir) {
            Some(_) => info_line(
                "hotwords",
                "wake phrases will be hotword-biased (bpe.vocab ready)",
            ),
            None => warn_line(
                "hotwords",
                "bpe.model/bpe.vocab missing; wake detection uses greedy ASR without hotwords",
            ),
        }
    } else {
        fail_line(
            "asr",
            &format!(
                "streaming ASR model not found in {}; run install.sh",
                cfg.asr_model_dir
            ),
        );
        failures += 1;
    }

    match audio::list_devices() {
        Ok(names) => {
            if names.is_empty() {
                fail_line("audio", "no audio input devices found");
                failures += 1;
            } else {
                match audio::open_capture(cfg.device.as_deref()) {
                    Ok(capture) => {
                        let name = capture.device_name.clone();
                        let rate = capture.sample_rate;
                        drop(capture);
                        ok_line(
                            "audio",
                            &format!("{} ({} Hz, {} input device(s))", name, rate, names.len()),
                        );
                    }
                    Err(e) => {
                        fail_line("audio", &e);
                        failures += 1;
                    }
                }
            }
        }
        Err(e) => {
            fail_line("audio", &e);
            failures += 1;
        }
    }

    let wayland_display = env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "-".to_string());
    let x_display = env::var("DISPLAY").unwrap_or_else(|_| "-".to_string());
    info_line(
        "session",
        &format!(
            "{} (WAYLAND_DISPLAY={} DISPLAY={})",
            desktop::session_type(),
            wayland_display,
            x_display
        ),
    );

    let window_tools = ["swaymsg", "hyprctl", "kdotool", "wmctrl", "xdotool"]
        .iter()
        .any(|t| util::which(t).is_some());
    if window_tools {
        info_line("windows", "window manager adapter available");
    } else {
        warn_line(
            "windows",
            "no window adapter found (swaymsg/hyprctl/kdotool or wmctrl/xdotool)",
        );
    }

    if ["wtype", "xdotool", "ydotool"]
        .iter()
        .any(|t| util::which(t).is_some())
    {
        info_line("input", "text injection adapter available");
    } else {
        warn_line(
            "input",
            "no text injection tool found (wtype for Wayland, xdotool/ydotool)",
        );
    }

    if desktop::accessibility_available() {
        info_line("accessibility", "AT-SPI bus available");
    } else {
        warn_line(
            "accessibility",
            "AT-SPI bus unavailable (install/enable at-spi2-core for accessibility context)",
        );
    }

    if !cfg.planner_command.trim().is_empty() {
        if cfg.planner_screen_context {
            info_line(
                "planner",
                "custom planner command + on-demand screen/AT-SPI context",
            );
        } else {
            info_line("planner", "custom planner command");
        }
    } else {
        match providers::describe_provider(cfg) {
            Ok(text) => info_line("model", &text),
            Err(e) => warn_line("model", &e),
        }
    }

    match skills::load_skills(&cfg.config_path) {
        Ok(skills) => ok_line(
            "skills",
            &format!(
                "{} phrase(s) ready (wake phrase: \"{}\"; aliases: \"{}\")",
                skills.len(),
                cfg.wake_phrase,
                cfg.wake_aliases
            ),
        ),
        Err(e) => {
            fail_line("skills", &e);
            failures += 1;
        }
    }

    match launcher::detect_terminal(cfg.terminal.as_deref()) {
        Ok(term) => ok_line("terminal", &format!("{} ({})", term.name(), term.program)),
        Err(e) => warn_line("terminal", &e),
    }

    match util::which("opencode") {
        Some(path) => info_line("opencode", &path),
        None => info_line("opencode", "not found (optional OpenCode skill pack)"),
    }

    match hex::hex_program() {
        Some(path) => info_line("hex", &format!("{} (dictation ready; bundled or external)", path)),
        None => warn_line(
            "hex",
            "Hex not found; run install.sh or set KESTREL_HEX for dictation",
        ),
    }

    match util::which("notify-send") {
        Some(path) => ok_line("notify", &path),
        None => warn_line(
            "notify",
            "notify-send not found; skills and actions still work, but feedback is limited to logs",
        ),
    }

    match util::which("tesseract") {
        Some(path) => info_line("ocr", &path),
        None => info_line(
            "ocr",
            "tesseract not found; screen context captures screenshots without OCR",
        ),
    }

    let has_screenshot = ["grim", "gnome-screenshot", "spectacle", "scrot", "maim", "import"]
        .iter()
        .any(|t| util::which(t).is_some());
    if has_screenshot {
        info_line("screenshot", "available");
    } else {
        warn_line(
            "screenshot",
            "no screenshot tool found (install grim for Wayland or scrot/gnome-screenshot)",
        );
    }

    if util::which("playerctl").is_some() {
        info_line("media", "playerctl available");
    } else {
        warn_line(
            "media",
            "playerctl not found; play/pause/next/previous skills are unavailable",
        );
    }

    let has_audio_ctl = ["wpctl", "pactl", "amixer"]
        .iter()
        .any(|t| util::which(t).is_some());
    if has_audio_ctl {
        info_line("volume", "wpctl/pactl/amixer available");
    } else {
        warn_line(
            "volume",
            "wpctl, pactl and amixer not found; volume skills are unavailable",
        );
    }

    if util::which("xdg-open").is_some() {
        info_line("xdg-open", "available");
    } else {
        warn_line("xdg-open", "not found; browser/files skills may be unavailable");
    }

    let dstate = control::daemon_state();
    match dstate {
        DaemonState::NotRunning => info_line("listener", &control::status_line(dstate)),
        _ => ok_line("listener", &control::status_line(dstate)),
    }

    if failures > 0 {
        out_line(&format!("doctor: {} required check(s) failed", failures));
        1
    } else {
        out_line("doctor: all required checks passed");
        0
    }
}

/// Clamps and rounds a suggested energy gate from the measured noise RMS.
pub fn suggest_energy_gate(average_rms: f32) -> f32 {
    let mut gate = average_rms * 2.5;
    if gate < 0.001 {
        gate = 0.001;
    }
    if gate > 0.05 {
        gate = 0.05;
    }
    ((gate * 1000.0 + 0.5) as u32) as f32 / 1000.0
}

/// Records a few seconds from the microphone and suggests an energy gate for quiet rooms.
pub fn run_calibrate(cfg: &Config) -> Result<(), String> {
    let seconds = if cfg.calibrate_seconds < 1 {
        crate::config::DEFAULT_CALIBRATE_SECONDS
    } else {
        cfg.calibrate_seconds
    };
    let mut capture = audio::open_capture(cfg.device.as_deref())?;
    out_line(&format!(
        "calibrating {}s on \"{}\" — stay quiet...",
        seconds, capture.device_name
    ));
    let mut buffer = vec![0.0f32; asr::AUDIO_CHUNK as usize];
    let end = Instant::now() + Duration::from_secs(seconds);
    let mut values: Vec<f32> = Vec::with_capacity((seconds * 20) as usize);
    let mut total_samples = 0u64;
    while Instant::now() < end {
        let count = capture.read(&mut buffer);
        if count > 0 {
            let chunk = &buffer[..count];
            values.push(gate::audio_rms(chunk));
            total_samples += count as u64;
        } else {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let sample_rate = capture.sample_rate;
    drop(capture);
    if values.is_empty() || total_samples == 0 {
        return Err("no audio samples were captured; check the microphone".to_string());
    }

    let sum: f32 = values.iter().sum();
    let peak = values.iter().cloned().fold(0.0f32, f32::max);
    let average = sum / values.len() as f32;
    let gate = suggest_energy_gate(average);
    let duration = total_samples as f32 / sample_rate as f32;
    let duration_text = format!("{:.1}", duration);
    let average_text = format!("{:.4}", average);
    let peak_text = format!("{:.4}", peak);
    let gate_text = format!("{:.3}", gate);
    out_line(&format!("captured {}s ({} chunks)", duration_text, values.len()));
    out_line(&format!("average noise RMS: {}", average_text));
    out_line(&format!("peak RMS:          {}", peak_text));
    out_line(&format!("suggested energy gate: {}", gate_text));
    out_line(&format!("Use --energy-gate {} or add to config.toml:", gate_text));
    out_line(&format!("energy_gate = {}", gate_text));
    if peak > 0.05 {
        out_line("note: the room was loud; rerun calibration in a quieter moment for a better gate");
    }
    Ok(())
}

#[allow(dead_code)]
fn _unused(_: &str) {
    let _ = actions::dir_exists("");
    let _ = normalize_words("");
}
