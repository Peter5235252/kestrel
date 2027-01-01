/// Optional planner bridge: external local/cloud command + safe JSON actions,
/// plus fast natural templates for common desktop intents.
use crate::actions;
use crate::config::Config;
use crate::desktop;
use crate::executor::{self, HandleOutcome};
use crate::launcher::{home_dir, spawn_detached};
use crate::providers;
use crate::skills::{
    find_leading_skill, find_skill_by_phrase, normalize_words, Skill,
};
use crate::util;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanAction {
    Skill,
    FocusWindow,
    WindowNext,
    WindowPrevious,
    WindowClose,
    TypeText,
    Open,
    Notify,
    Shell,
    None,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub action: PlanAction,
    pub phrase: String,
    pub query: String,
    pub text: String,
    pub target: String,
    pub command: String,
}

fn plan_field(obj: &serde_json::Map<String, serde_json::Value>, key: &str) -> Result<String, String> {
    match obj.get(key) {
        None | Some(serde_json::Value::Null) => Ok(String::new()),
        Some(serde_json::Value::String(s)) => Ok(s.clone()),
        Some(_) => Err(format!("invalid planner JSON field: {}", key)),
    }
}

/// Parses a planner response object, e.g. {"action":"notify","text":"..."}.
pub fn parse_plan(output: &str) -> Result<Plan, String> {
    let root: serde_json::Value = serde_json::from_str(output)
        .map_err(|_| "invalid planner output: not JSON".to_string())?;
    let obj = root
        .as_object()
        .ok_or_else(|| "invalid planner output: expected a JSON object".to_string())?;
    let action_name = plan_field(obj, "action")?;
    let phrase = plan_field(obj, "phrase")?;
    let query = plan_field(obj, "query")?;
    let text = plan_field(obj, "text")?;
    let target = plan_field(obj, "target")?;
    let command = plan_field(obj, "command")?;
    let operation = plan_field(obj, "operation")?;

    let action = match action_name.as_str() {
        "skill" => {
            if phrase.is_empty() {
                return Err("planner action skill requires phrase".to_string());
            }
            PlanAction::Skill
        }
        "focus_window" | "focus" => {
            if query.is_empty() && phrase.is_empty() {
                return Err("planner action focus_window requires query".to_string());
            }
            PlanAction::FocusWindow
        }
        "window" => match normalize_words(&operation).as_str() {
            "next" => PlanAction::WindowNext,
            "previous" | "prev" => PlanAction::WindowPrevious,
            "close" => PlanAction::WindowClose,
            _ => return Err("planner window operation must be next, previous or close".to_string()),
        },
        "window_next" => PlanAction::WindowNext,
        "window_previous" | "window_prev" => PlanAction::WindowPrevious,
        "window_close" => PlanAction::WindowClose,
        "type" | "type_text" => {
            if text.is_empty() {
                return Err("planner action type requires text".to_string());
            }
            PlanAction::TypeText
        }
        "open" => {
            if target.is_empty() {
                return Err("planner action open requires target".to_string());
            }
            PlanAction::Open
        }
        "notify" | "reply" => {
            if text.is_empty() {
                return Err("planner action notify requires text".to_string());
            }
            PlanAction::Notify
        }
        "shell" | "command" => {
            if command.is_empty() {
                return Err("planner action shell requires command".to_string());
            }
            PlanAction::Shell
        }
        "none" => PlanAction::None,
        _ => return Err(format!("unknown planner action: {}", action_name)),
    };
    Ok(Plan {
        action,
        phrase: phrase.clone(),
        query: if query.is_empty() { phrase } else { query },
        text,
        target,
        command,
    })
}

/// Runs the configured planner command with transcript and optional context env.
pub fn invoke_planner(
    cfg: &Config,
    transcript: &str,
    screen_path: &str,
    screen_text_path: &str,
    accessibility_path: &str,
) -> Result<String, String> {
    if cfg.planner_command.trim().is_empty() {
        return Err("no planner_command configured".to_string());
    }
    let mut full_command = format!(
        "KESTREL_TRANSCRIPT={}; export KESTREL_TRANSCRIPT; ",
        util::shell_quote(transcript)
    );
    if !screen_path.is_empty() {
        full_command.push_str(&format!(
            "KESTREL_SCREENSHOT={}; export KESTREL_SCREENSHOT; ",
            util::shell_quote(screen_path)
        ));
    }
    if !screen_text_path.is_empty() {
        full_command.push_str(&format!(
            "KESTREL_SCREEN_TEXT={}; export KESTREL_SCREEN_TEXT; ",
            util::shell_quote(screen_text_path)
        ));
    }
    if !accessibility_path.is_empty() {
        full_command.push_str(&format!(
            "KESTREL_ACCESSIBILITY_TEXT={}; export KESTREL_ACCESSIBILITY_TEXT; ",
            util::shell_quote(accessibility_path)
        ));
    }
    full_command.push_str(&cfg.planner_command);

    let args = vec!["-c".to_string(), full_command];
    let output = util::run_capture("/bin/sh", &args, Duration::from_secs(30))
        .map_err(|e| format!("could not run planner: {}", e))?;
    if output.status.code() != Some(0) {
        let detail = util::trim_lossy(&output.stderr);
        if detail.is_empty() {
            let out = util::trim_lossy(&output.stdout);
            return Err(if out.is_empty() {
                "planner command failed".to_string()
            } else {
                format!("planner command failed: {}", out)
            });
        }
        return Err(format!("planner command failed: {}", detail));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub fn extract_after_prefix(text: &str, prefix: &str) -> Option<String> {
    let prefix_words: Vec<String> = normalize_words(prefix)
        .split_whitespace()
        .map(|s| s.to_string())
        .collect();
    if prefix_words.is_empty() {
        return None;
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= prefix_words.len() {
        return None;
    }
    for (i, pw) in prefix_words.iter().enumerate() {
        if i >= words.len() || normalize_words(words[i]) != *pw {
            return None;
        }
    }
    let rest = words[prefix_words.len()..].join(" ");
    if rest.is_empty() {
        None
    } else {
        Some(rest)
    }
}

fn execute_plan(
    cfg: &Config,
    skills: &[Skill],
    plan: &Plan,
) -> Result<Option<String>, String> {
    match plan.action {
        PlanAction::Skill => match find_skill_by_phrase(skills, &plan.phrase) {
            Some(index) => {
                util::logf(&format!(
                    "planner selected skill: {} ({})",
                    skills[index].name, skills[index].phrase
                ));
                executor::execute_skill(skills, index, cfg)?;
                Ok(None)
            }
            None => Err(format!("planner selected unknown skill: {}", plan.phrase)),
        },
        PlanAction::FocusWindow => match desktop::window_focus(&plan.query) {
            Ok(()) => {
                util::logf(&format!("focused window matching \"{}\"", plan.query));
                Ok(None)
            }
            Err(e) => {
                util::logf(&format!("focus window failed: {}", e));
                Err(e)
            }
        },
        PlanAction::WindowNext => match desktop::window_cycle(true) {
            Ok(()) => {
                util::logf("focused next window");
                Ok(None)
            }
            Err(e) => {
                util::logf(&format!("next window failed: {}", e));
                Err(e)
            }
        },
        PlanAction::WindowPrevious => match desktop::window_cycle(false) {
            Ok(()) => {
                util::logf("focused previous window");
                Ok(None)
            }
            Err(e) => {
                util::logf(&format!("previous window failed: {}", e));
                Err(e)
            }
        },
        PlanAction::WindowClose => match desktop::window_close_active() {
            Ok(()) => {
                util::logf("closed the active window");
                Ok(None)
            }
            Err(e) => {
                util::logf(&format!("close window failed: {}", e));
                Err(e)
            }
        },
        PlanAction::TypeText => match desktop::type_text(&plan.text) {
            Ok(()) => {
                util::logf(&format!("typed planner text ({} chars)", plan.text.len()));
                Ok(None)
            }
            Err(e) => {
                util::logf(&format!("type text failed: {}", e));
                Err(e)
            }
        },
        PlanAction::Open => match actions::launch_with_xdg(&plan.target, &plan.target) {
            Ok(by) => {
                util::logf(&format!("opened {} via {}", plan.target, by));
                Ok(None)
            }
            Err(e) => {
                util::logf(&format!("open failed: {}", e));
                Err(e)
            }
        },
        PlanAction::Notify => {
            util::logf(&format!("planner: {}", plan.text));
            Ok(Some(plan.text.clone()))
        }
        PlanAction::Shell => {
            if !cfg.planner_allow_shell {
                util::logf("planner requested a shell command but planner_allow_shell is false");
                return Err(
                    "planner requested a shell command but planner_allow_shell is false".to_string(),
                );
            }
            if cfg.dry_run {
                util::logf(&format!("dry run: planner shell command: {}", plan.command));
                return Ok(None);
            }
            let args = vec!["-c".to_string(), plan.command.clone()];
            match spawn_detached("/bin/sh", &args, &home_dir()) {
                Ok(()) => {
                    util::logf("ran planner shell command");
                    Ok(None)
                }
                Err(e) => {
                    let msg = format!("planner shell failed: {}", e);
                    util::logf(&msg);
                    Err(msg)
                }
            }
        }
        PlanAction::None => {
            if !plan.text.is_empty() {
                util::logf(&format!("planner: {}", plan.text));
                Ok(Some(plan.text.clone()))
            } else {
                Ok(Some("No action taken.".to_string()))
            }
        }
    }
}

pub fn planner_configured(cfg: &Config) -> bool {
    if !cfg.planner_command.trim().is_empty() {
        return true;
    }
    providers::normalize_provider_name(&cfg.model_provider) != "none"
}

#[derive(Clone, Debug)]
pub struct FolderRequest {
    pub name: String,
    pub place: String,
}

fn clean_place(value: &str) -> String {
    let place = value.trim();
    if place.eq_ignore_ascii_case("home") || place.eq_ignore_ascii_case("my home") {
        return String::new();
    }
    if place.eq_ignore_ascii_case("my documents") {
        return "documents".to_string();
    }
    if place.eq_ignore_ascii_case("my downloads") {
        return "downloads".to_string();
    }
    if place.eq_ignore_ascii_case("my desktop") {
        return "desktop".to_string();
    }
    if let Some(rest) = place.strip_suffix(" folder") {
        return rest.trim().to_string();
    }
    if let Some(rest) = place.strip_suffix(" directory") {
        return rest.trim().to_string();
    }
    place.to_string()
}

fn strip_name_word(value: &str) -> String {
    let trimmed = value.trim();
    let lower = trimmed.to_lowercase();
    if lower.starts_with("called ") {
        return trimmed[7..].trim().to_string();
    }
    if lower.starts_with("named ") {
        return trimmed[6..].trim().to_string();
    }
    trimmed.to_string()
}

/// Parses "create folder notes", "make a folder called notes in documents".
pub fn parse_create_folder_request(text: &str) -> Option<FolderRequest> {
    let prefixes = [
        "create a folder called",
        "create a folder named",
        "make a folder called",
        "make a folder named",
        "create folder",
        "make folder",
        "new folder",
        "create a folder",
        "make a folder",
        "create directory",
    ];
    for prefix in prefixes {
        if let Some(rest) = extract_after_prefix(text, prefix) {
            let cleaned = strip_name_word(&rest);
            if cleaned.is_empty() {
                return None;
            }
            let parts: Vec<&str> = cleaned.split(" in ").collect();
            if parts.len() >= 2 {
                let name = parts[..parts.len() - 1]
                    .iter()
                    .map(|s| s.trim())
                    .collect::<Vec<_>>()
                    .join(" in ");
                let place = clean_place(parts[parts.len() - 1]);
                return Some(FolderRequest {
                    name: name.trim().to_string(),
                    place,
                });
            }
            return Some(FolderRequest {
                name: cleaned,
                place: String::new(),
            });
        }
    }
    None
}

fn clean_open_target(value: &str) -> String {
    let target = value.trim();
    if target.eq_ignore_ascii_case("home") {
        return "home".to_string();
    }
    if let Some(rest) = target.strip_prefix("the ") {
        let rest = rest.trim();
        if let Some(r) = rest.strip_suffix(" folder") {
            return r.trim().to_string();
        }
        if let Some(r) = rest.strip_suffix(" directory") {
            return r.trim().to_string();
        }
        return rest.to_string();
    }
    if let Some(r) = target.strip_suffix(" folder") {
        return r.trim().to_string();
    }
    if let Some(r) = target.strip_suffix(" directory") {
        return r.trim().to_string();
    }
    target.to_string()
}

/// Parses "open folder downloads", "open the folder notes", "show folder ~/Projects".
pub fn parse_open_folder_request(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.eq_ignore_ascii_case("open folder") || trimmed.eq_ignore_ascii_case("open the folder") {
        return Some(String::new());
    }
    let prefixes = [
        "open the folder",
        "open folder",
        "open the directory",
        "open directory",
        "go to folder",
        "show folder",
        "show me the folder",
    ];
    for prefix in prefixes {
        if let Some(rest) = extract_after_prefix(trimmed, prefix) {
            return Some(clean_open_target(&rest));
        }
    }
    let lower = trimmed.to_lowercase();
    if lower.starts_with("open the ") && lower.ends_with(" folder") {
        if trimmed.len() >= 9 + 7 {
            let inner = trimmed[9..trimmed.len() - 7].trim();
            if !inner.is_empty() {
                return Some(inner.to_string());
            }
        }
    }
    None
}

/// Parses explicit app requests: "open app firefox", "launch spotify", "start files".
pub fn parse_app_request(text: &str) -> Option<String> {
    let prefixes = [
        "open the application",
        "open application",
        "open the app",
        "open app",
        "launch the application",
        "launch application",
        "launch the app",
        "launch app",
        "start the app",
        "start app",
        "launch",
        "start",
    ];
    for prefix in prefixes {
        if let Some(rest) = extract_after_prefix(text, prefix) {
            let query = rest.trim();
            if !query.is_empty() {
                return Some(query.to_string());
            }
        }
    }
    None
}

fn is_url_target(target: &str) -> bool {
    let lower = target.trim().to_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// Handles natural desktop templates and optional planner fallback.
pub fn handle_unmatched(
    cfg: &Config,
    skills: &[Skill],
    transcript: &str,
) -> Result<HandleOutcome, String> {
    let trimmed = transcript.trim();
    if trimmed.is_empty() {
        return Ok(HandleOutcome {
            handled: false,
            message: String::new(),
        });
    }

    for prefix in ["focus", "switch to", "go to"] {
        if let Some(query) = extract_after_prefix(trimmed, prefix) {
            if cfg.dry_run {
                util::logf(&format!(
                    "dry run: would focus window matching \"{}\"",
                    query
                ));
                return Ok(HandleOutcome {
                    handled: true,
                    message: format!("Would focus window \"{}\" (dry run)", query),
                });
            }
            match desktop::window_focus(&query) {
                Ok(()) => {
                    util::logf(&format!("focused window matching \"{}\"", query));
                    return Ok(HandleOutcome {
                        handled: true,
                        message: format!("Focused window \"{}\"", query),
                    });
                }
                Err(e) => {
                    util::logf(&format!("focus window failed: {}", e));
                    return Err(e);
                }
            }
        }
    }
    if let Some(value) = extract_after_prefix(trimmed, "type") {
        if cfg.dry_run {
            util::logf(&format!("dry run: would type {} chars", value.len()));
            return Ok(HandleOutcome {
                handled: true,
                message: format!("Would type {} characters (dry run)", value.len()),
            });
        }
        match desktop::type_text(&value) {
            Ok(()) => {
                util::logf("typed text");
                return Ok(HandleOutcome {
                    handled: true,
                    message: "Typed text".to_string(),
                });
            }
            Err(e) => {
                util::logf(&format!("type failed: {}", e));
                return Err(e);
            }
        }
    }

    if let Some(target) = parse_open_folder_request(trimmed) {
        if cfg.dry_run {
            util::logf(&format!("dry run: would open folder \"{}\"", target));
            return Ok(HandleOutcome {
                handled: true,
                message: format!("Would open folder \"{}\" (dry run)", target),
            });
        }
        match actions::open_folder(&target) {
            Ok(message) => {
                util::logf(&message);
                return Ok(HandleOutcome {
                    handled: true,
                    message,
                });
            }
            Err(e) => {
                util::logf(&format!("open folder failed: {}", e));
                return Err(e);
            }
        }
    }
    if let Some(query) = parse_app_request(trimmed) {
        if cfg.dry_run {
            util::logf(&format!("dry run: would open app \"{}\"", query));
            return Ok(HandleOutcome {
                handled: true,
                message: format!("Would open app \"{}\" (dry run)", query),
            });
        }
        match actions::launch_app(&query) {
            Ok(name) => {
                let message = format!("Opened application {}", name);
                util::logf(&message);
                return Ok(HandleOutcome {
                    handled: true,
                    message,
                });
            }
            Err(e) => {
                util::logf(&format!("open app failed: {}", e));
                return Err(e);
            }
        }
    }
    if let Some(request) = parse_create_folder_request(trimmed) {
        let place_note = if request.place.is_empty() {
            String::new()
        } else {
            format!(" in {}", request.place)
        };
        if cfg.dry_run {
            util::logf(&format!(
                "dry run: would create folder \"{}\"{}",
                request.name, place_note
            ));
            return Ok(HandleOutcome {
                handled: true,
                message: format!(
                    "Would create folder \"{}\"{} (dry run)",
                    request.name, place_note
                ),
            });
        }
        match actions::create_folder(&request.name, &request.place) {
            Ok(message) => {
                util::logf(&message);
                return Ok(HandleOutcome {
                    handled: true,
                    message,
                });
            }
            Err(e) => {
                util::logf(&format!("create folder failed: {}", e));
                return Err(e);
            }
        }
    }
    if let Some(raw_target) = extract_after_prefix(trimmed, "open") {
        let target = clean_open_target(&raw_target);
        if !target.is_empty() {
            if is_url_target(&target) {
                if cfg.dry_run {
                    util::logf(&format!("dry run: would open {}", target));
                    return Ok(HandleOutcome {
                        handled: true,
                        message: format!("Would open {} (dry run)", target),
                    });
                }
                match actions::launch_with_xdg(&target, &target) {
                    Ok(_) => {
                        let message = format!("Opened {}", target);
                        util::logf(&message);
                        return Ok(HandleOutcome {
                            handled: true,
                            message,
                        });
                    }
                    Err(e) => {
                        util::logf(&format!("open failed: {}", e));
                        return Err(e);
                    }
                }
            }
            // Try a known/relative folder first, then an installed desktop app.
            if let Ok(path) = actions::resolve_folder(&target) {
                if cfg.dry_run {
                    util::logf(&format!("dry run: would open folder {}", path));
                    return Ok(HandleOutcome {
                        handled: true,
                        message: format!("Would open folder {} (dry run)", path),
                    });
                }
                match actions::launch_with_xdg(&path, "folder") {
                    Ok(_) => {
                        let message = format!("Opened folder {}", path);
                        util::logf(&message);
                        return Ok(HandleOutcome {
                            handled: true,
                            message,
                        });
                    }
                    Err(e) => {
                        util::logf(&format!("open folder failed: {}", e));
                        return Err(e);
                    }
                }
            }
            if let Some(app) = actions::find_desktop_app(&target) {
                if cfg.dry_run {
                    util::logf(&format!(
                        "dry run: would open application {}",
                        app.name
                    ));
                    return Ok(HandleOutcome {
                        handled: true,
                        message: format!("Would open application {} (dry run)", app.name),
                    });
                }
                match actions::launch_desktop_app(&app) {
                    Ok(name) => {
                        let message = format!("Opened application {}", name);
                        util::logf(&message);
                        return Ok(HandleOutcome {
                            handled: true,
                            message,
                        });
                    }
                    Err(e) => {
                        util::logf(&format!("open app failed: {}", e));
                        return Err(e);
                    }
                }
            }
            if !planner_configured(cfg) {
                let message =
                    format!("could not find an application or folder named \"{}\"", target);
                util::logf(&message);
                return Err(message);
            }
        }
    }

    if !planner_configured(cfg) {
        return Ok(HandleOutcome {
            handled: false,
            message: String::new(),
        });
    }
    let use_planner_command = !cfg.planner_command.trim().is_empty();
    let provider_name = providers::normalize_provider_name(&cfg.model_provider);
    let mut screen_path = String::new();
    let mut screen_text_path = String::new();
    let mut a11y_path = String::new();
    let mut screen_content = String::new();
    let mut a11y_content = String::new();
    if cfg.planner_screen_context {
        match actions::take_screen_context(false) {
            Ok(context) => {
                screen_path = context.screenshot.clone();
                screen_text_path = context.text_path.clone();
                a11y_path = context.a11y_path.clone();
                screen_content = context.text.clone();
                a11y_content = context.a11y_text.clone();
                util::logf(&format!(
                    "planner screen context: {} ({} OCR chars, {} a11y chars)",
                    context.screenshot,
                    context.text.len(),
                    context.a11y_text.len()
                ));
            }
            Err(e) => util::logf(&format!("planner screen context failed: {}", e)),
        }
    }
    let output = if use_planner_command {
        match invoke_planner(
            cfg,
            trimmed,
            &screen_path,
            &screen_text_path,
            &a11y_path,
        ) {
            Ok(out) => out,
            Err(e) => {
                util::logf(&format!("planner failed: {}", e));
                return Err(e);
            }
        }
    } else {
        util::logf(&format!("planner provider: {}", provider_name));
        match providers::invoke_model_provider(
            cfg,
            skills,
            trimmed,
            &screen_content,
            &a11y_content,
        ) {
            Ok(out) => out,
            Err(e) => {
                util::logf(&format!("planner failed: {}", e));
                return Err(e);
            }
        }
    };
    let plan_json = if use_planner_command {
        output
    } else {
        providers::extract_json_object(&output)
    };
    let plan = match parse_plan(&plan_json) {
        Ok(p) => p,
        Err(e) => {
            util::logf(&format!("planner response error: {}", e));
            return Err(e);
        }
    };
    match execute_plan(cfg, skills, &plan) {
        Ok(message) => Ok(HandleOutcome {
            handled: true,
            message: message.unwrap_or_default(),
        }),
        Err(e) => Err(e),
    }
}

fn is_deterministic_segment(skills: &[Skill], text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    if find_leading_skill(skills, trimmed).is_some() {
        return true;
    }
    for prefix in ["focus", "switch to", "go to", "type", "open"] {
        if extract_after_prefix(trimmed, prefix).is_some() {
            return true;
        }
    }
    if parse_open_folder_request(trimmed).is_some() {
        return true;
    }
    if parse_app_request(trimmed).is_some() {
        return true;
    }
    if parse_create_folder_request(trimmed).is_some() {
        return true;
    }
    false
}

/// Splits a spoken chain into deterministic command segments.
pub fn split_command_chain(skills: &[Skill], text: &str) -> Vec<String> {
    let original = text.trim().to_string();
    if original.is_empty() {
        return vec![original];
    }
    let separators = [" and then ", " then ", " and ", "; ", ", "];
    let mut parts = vec![original.clone()];
    for separator in separators {
        let mut next = Vec::new();
        for part in &parts {
            for piece in part.split(separator) {
                let trimmed = piece.trim();
                if !trimmed.is_empty() {
                    next.push(trimmed.to_string());
                }
            }
        }
        parts = next;
    }
    if parts.len() <= 1 {
        return vec![original];
    }
    for part in &parts {
        if !is_deterministic_segment(skills, part) {
            return vec![original];
        }
    }
    parts
}
