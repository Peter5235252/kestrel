/// Skill execution shared by the listener worker, `run`, and planner actions.
use crate::actions;
use crate::config::Config;
use crate::desktop;
use crate::hex;
use crate::launcher::{self, home_dir, spawn_detached};
use crate::notify;
use crate::opencode;
use crate::skills::{Skill, SkillAction};
use crate::util;
use std::fs;

pub const QUICK_COOLDOWN_NS: u64 = 1_000_000_000;

#[derive(Clone, Debug)]
pub struct HandleOutcome {
    pub handled: bool,
    pub message: String,
}

pub fn cooldown_for_action(action: SkillAction, cfg: &Config) -> u64 {
    match action {
        SkillAction::MediaPlayPause
        | SkillAction::MediaNext
        | SkillAction::MediaPrevious
        | SkillAction::VolumeUp
        | SkillAction::VolumeDown
        | SkillAction::VolumeMute
        | SkillAction::Screenshot
        | SkillAction::ScreenContext
        | SkillAction::WindowNext
        | SkillAction::WindowPrevious
        | SkillAction::WindowClose
        | SkillAction::StopOpenCode => QUICK_COOLDOWN_NS,
        SkillAction::Cancel => 0,
        _ => cfg.cooldown_ns,
    }
}

fn logged_result(label: &str, result: Result<(), String>, cooldown: u64) -> Result<u64, String> {
    match result {
        Ok(()) => {
            util::logf(label);
            Ok(cooldown)
        }
        Err(e) => {
            util::logf(&format!("{} failed: {}", label, e));
            Err(e)
        }
    }
}

fn logged_launch(label: &str, result: Result<String, String>, cooldown: u64) -> Result<u64, String> {
    match result {
        Ok(by) => {
            util::logf(&format!("launched {} via {}", label, by));
            Ok(cooldown)
        }
        Err(e) => {
            util::logf(&format!("{} failed: {}", label, e));
            Err(e)
        }
    }
}

fn launch_mode(mode: launcher::LaunchMode, cfg: &Config) -> Result<(), String> {
    let action = launcher::launch_action(mode);
    if cfg.dry_run {
        util::logf(&format!("dry run: would {}", action));
        return Ok(());
    }
    match launcher::launch(mode, cfg.terminal.as_deref()) {
        Ok(terminal) => {
            util::logf(&format!("launched {} via {}", action, terminal));
            Ok(())
        }
        Err(e) => {
            util::logf(&e);
            Err(e)
        }
    }
}

fn stop_sessions(cfg: &Config) -> Result<(), String> {
    if cfg.dry_run {
        util::logf("dry run: would interrupt active OpenCode sessions");
        return Ok(());
    }
    match opencode::stop_active_sessions() {
        Ok(report) => {
            if report.active == 0 {
                util::logf("stop: no active OpenCode response");
                return Ok(());
            }
            util::logf(&format!(
                "stop: interrupted {}/{} active session(s)",
                report.interrupted, report.active
            ));
            if !report.errors.is_empty() {
                for e in &report.errors {
                    util::logf(&format!("stop: {}", e));
                }
                return Err("some OpenCode sessions could not be interrupted".to_string());
            }
            Ok(())
        }
        Err(e) => {
            util::logf(&format!("stop failed: {}", e));
            Err(e)
        }
    }
}

fn dictate(cfg: &Config) -> Result<(), String> {
    if cfg.dry_run {
        util::logf("dry run: would toggle Hex dictation");
        return Ok(());
    }
    match hex::toggle_hex_dictation() {
        Ok(message) => {
            util::logf(&format!("dictate: {}", message));
            Ok(())
        }
        Err(e) => {
            util::logf(&format!("dictate failed: {}", e));
            Err(e)
        }
    }
}

fn open_hex_action(cfg: &Config) -> Result<(), String> {
    if cfg.dry_run {
        util::logf("dry run: would open Hex");
        return Ok(());
    }
    match hex::open_hex() {
        Ok(name) => {
            util::logf(&format!("launched open Hex via {}", name));
            Ok(())
        }
        Err(e) => {
            util::logf(&format!("open Hex failed: {}", e));
            Err(e)
        }
    }
}

fn take_screenshot_action(cfg: &Config) -> Result<(), String> {
    if cfg.dry_run {
        util::logf("dry run: would capture a screenshot");
        return Ok(());
    }
    match actions::take_screenshot() {
        Ok(path) => {
            util::logf(&format!("screenshot saved: {}", path));
            notify::send_summary("Kestrel Screenshot", &path);
            Ok(())
        }
        Err(e) => {
            util::logf(&format!("screenshot failed: {}", e));
            Err(e)
        }
    }
}

fn screen_context_action(cfg: &Config) -> Result<(), String> {
    if cfg.dry_run {
        util::logf("dry run: would capture the screen and OCR it");
        return Ok(());
    }
    match actions::take_screen_context(true) {
        Ok(context) => {
            if context.ocr_available {
                util::logf(&format!(
                    "screen context ready: {} | {} chars OCR | {} chars accessibility | {}",
                    context.screenshot,
                    context.text.len(),
                    context.a11y_text.len(),
                    context.text_path
                ));
                notify::send_summary(
                    "Kestrel Screen Context",
                    &format!("{} OCR chars copied to clipboard", context.text.len()),
                );
            } else {
                util::logf(&format!(
                    "screen captured: {} (install tesseract for OCR)",
                    context.screenshot
                ));
                notify::send_summary(
                    "Kestrel Screen Context",
                    "Screenshot saved; install tesseract for OCR",
                );
            }
            Ok(())
        }
        Err(e) => {
            util::logf(&format!("screen context failed: {}", e));
            Err(e)
        }
    }
}

fn execute_shell_skill(skill: &Skill, cfg: &Config) -> Result<(), String> {
    let phrase = skill.phrase.clone();
    let command = skill.command.clone();
    if cfg.dry_run {
        let screen_note = if skill.needs_screen {
            " (with on-demand screen context)"
        } else {
            ""
        };
        util::logf(&format!(
            "dry run: would run skill \"{}\"{}: {}",
            phrase, screen_note, command
        ));
        return Ok(());
    }
    let mut run_command = command;
    if skill.needs_screen {
        match actions::take_screen_context(false) {
            Ok(context) => {
                util::logf(&format!(
                    "screen context for \"{}\": {}",
                    phrase, context.screenshot
                ));
                let prefix = format!(
                    "KESTREL_SCREEN_TEXT={}; KESTREL_SCREENSHOT={}; export KESTREL_SCREEN_TEXT KESTREL_SCREENSHOT; ",
                    util::shell_quote(&context.text_path),
                    util::shell_quote(&context.screenshot)
                );
                run_command = format!("{}{}", prefix, run_command);
            }
            Err(e) => util::logf(&format!("screen context failed: {}", e)),
        }
    }
    let args = vec!["-c".to_string(), run_command];
    match spawn_detached("/bin/sh", &args, &home_dir()) {
        Ok(()) => {
            util::logf(&format!("ran skill \"{}\"", phrase));
            Ok(())
        }
        Err(e) => {
            let message = format!("skill \"{}\" failed: {}", phrase, e);
            util::logf(&message);
            Err(message)
        }
    }
}

pub fn execute_skill(skills: &[Skill], index: usize, cfg: &Config) -> Result<u64, String> {
    let action = skills[index].action;
    let cooldown = cooldown_for_action(action, cfg);
    match action {
        SkillAction::Terminal => {
            launch_mode(launcher::LaunchMode::Shell, cfg)?;
            Ok(cooldown)
        }
        SkillAction::Browser => {
            if cfg.dry_run {
                util::logf("dry run: would open the default browser");
                Ok(cooldown)
            } else {
                logged_launch("browser", actions::launch_default_browser(), cooldown)
            }
        }
        SkillAction::Files => {
            if cfg.dry_run {
                util::logf(&format!(
                    "dry run: would open the file manager at {}",
                    home_dir()
                ));
                Ok(cooldown)
            } else {
                logged_launch(
                    "file manager",
                    actions::launch_with_xdg(&home_dir(), "file manager"),
                    cooldown,
                )
            }
        }
        SkillAction::Lock => {
            if cfg.dry_run {
                util::logf("dry run: would lock the screen");
                Ok(cooldown)
            } else {
                logged_launch("screen lock", actions::lock_screen(), cooldown)
            }
        }
        SkillAction::MediaPlayPause => {
            if cfg.dry_run {
                util::logf("dry run: would toggle media playback");
                Ok(cooldown)
            } else {
                logged_result("media play/pause", actions::media_control("play-pause"), cooldown)
            }
        }
        SkillAction::MediaNext => {
            if cfg.dry_run {
                util::logf("dry run: would play the next track");
                Ok(cooldown)
            } else {
                logged_result("media next", actions::media_control("next"), cooldown)
            }
        }
        SkillAction::MediaPrevious => {
            if cfg.dry_run {
                util::logf("dry run: would play the previous track");
                Ok(cooldown)
            } else {
                logged_result("media previous", actions::media_control("previous"), cooldown)
            }
        }
        SkillAction::VolumeUp => {
            if cfg.dry_run {
                util::logf("dry run: would raise the volume");
                Ok(cooldown)
            } else {
                logged_result("volume up", actions::volume_control("up"), cooldown)
            }
        }
        SkillAction::VolumeDown => {
            if cfg.dry_run {
                util::logf("dry run: would lower the volume");
                Ok(cooldown)
            } else {
                logged_result("volume down", actions::volume_control("down"), cooldown)
            }
        }
        SkillAction::VolumeMute => {
            if cfg.dry_run {
                util::logf("dry run: would toggle mute");
                Ok(cooldown)
            } else {
                logged_result("mute", actions::volume_control("mute"), cooldown)
            }
        }
        SkillAction::Screenshot => {
            take_screenshot_action(cfg)?;
            Ok(cooldown)
        }
        SkillAction::ScreenContext => {
            screen_context_action(cfg)?;
            Ok(cooldown)
        }
        SkillAction::WindowNext => {
            if cfg.dry_run {
                util::logf("dry run: would focus the next window");
                Ok(cooldown)
            } else {
                logged_result("next window", desktop::window_cycle(true), cooldown)
            }
        }
        SkillAction::WindowPrevious => {
            if cfg.dry_run {
                util::logf("dry run: would focus the previous window");
                Ok(cooldown)
            } else {
                logged_result("previous window", desktop::window_cycle(false), cooldown)
            }
        }
        SkillAction::WindowClose => {
            if cfg.dry_run {
                util::logf("dry run: would close the active window");
                Ok(cooldown)
            } else {
                logged_result("close window", desktop::window_close_active(), cooldown)
            }
        }
        SkillAction::Dictate => {
            dictate(cfg)?;
            Ok(cooldown)
        }
        SkillAction::OpenHex => {
            open_hex_action(cfg)?;
            Ok(cooldown)
        }
        SkillAction::OpenCode => {
            launch_mode(launcher::LaunchMode::New, cfg)?;
            Ok(cooldown)
        }
        SkillAction::ContinueOpenCode => {
            launch_mode(launcher::LaunchMode::Continue, cfg)?;
            Ok(cooldown)
        }
        SkillAction::StopOpenCode => {
            stop_sessions(cfg)?;
            Ok(cooldown)
        }
        SkillAction::Cancel => {
            util::logf("canceled");
            Ok(0)
        }
        SkillAction::Shell => {
            execute_shell_skill(&skills[index], cfg)?;
            Ok(cooldown)
        }
    }
}

pub fn list_skills(cfg: &Config) -> Result<(), String> {
    let skills = crate::skills::load_skills(&cfg.config_path)?;
    for skill in &skills {
        let extra = if skill.action == SkillAction::Shell {
            if skill.needs_screen {
                " [custom, screen context]"
            } else {
                " [custom]"
            }
        } else {
            ""
        };
        println!("{}: {}{}", skill.name, skill.phrase, extra);
    }
    Ok(())
}

#[allow(dead_code)]
fn _unused(_: &str) {
    let _ = fs::metadata("");
}
