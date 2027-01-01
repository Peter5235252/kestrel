/// Local Linux skill implementations: apps, media, volume, lock, screenshot.
use crate::launcher::{self, home_dir, spawn_detached};
use crate::screen;
use crate::skills::normalize_words;
use crate::util::{self, exit_ok};
use std::env;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn tool_result(program: &str, args: &[String], timeout: Duration) -> Result<std::process::Output, String> {
    let resolved = util::which(program).ok_or_else(|| format!("{} was not found in PATH", program))?;
    util::run_capture(&resolved, args, timeout)
        .map_err(|e| format!("could not run {}: {}", program, e))
}

pub fn run_tool_checked(program: &str, args: &[String], label: &str) -> Result<(), String> {
    let output = tool_result(program, args, Duration::from_secs(5))?;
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

pub fn launch_default_browser() -> Result<String, String> {
    if let Ok(env_browser) = env::var("BROWSER") {
        if !env_browser.is_empty() {
            let fields: Vec<&str> = env_browser.split_whitespace().collect();
            if !fields.is_empty() {
                if let Some(program) = util::which(fields[0]) {
                    let args: Vec<String> = fields[1..].iter().map(|s| s.to_string()).collect();
                    spawn_detached(&program, &args, &home_dir())
                        .map_err(|e| format!("could not start {}: {}", fields[0], e))?;
                    return Ok(fields[0].to_string());
                }
            }
        }
    }
    let browsers = [
        "firefox",
        "firefox-esr",
        "chromium",
        "chromium-browser",
        "google-chrome",
        "brave-browser",
        "microsoft-edge",
        "epiphany",
    ];
    for name in browsers {
        if let Some(program) = util::which(name) {
            spawn_detached(&program, &[], &home_dir())
                .map_err(|e| format!("could not start {}: {}", name, e))?;
            return Ok(name.to_string());
        }
    }
    if let Some(program) = util::which("xdg-open") {
        let args = vec!["https://duckduckgo.com".to_string()];
        spawn_detached(&program, &args, &home_dir())
            .map_err(|e| format!("could not start xdg-open: {}", e))?;
        return Ok("xdg-open".to_string());
    }
    Err("no browser found (set BROWSER or install firefox/chromium)".to_string())
}

pub fn launch_with_xdg(target: &str, label: &str) -> Result<String, String> {
    let program = util::which("xdg-open").ok_or_else(|| "xdg-open was not found in PATH".to_string())?;
    let args = vec![target.to_string()];
    spawn_detached(&program, &args, &home_dir())
        .map_err(|e| format!("could not open {}: {}", label, e))?;
    Ok(label.to_string())
}

pub fn lock_screen() -> Result<String, String> {
    if let Some(program) = util::which("loginctl") {
        let args = vec!["lock-session".to_string()];
        if spawn_detached(&program, &args, &home_dir()).is_ok() {
            return Ok("loginctl".to_string());
        }
    }
    let lockers = [
        "swaylock",
        "hyprlock",
        "i3lock",
        "xsecurelock",
        "xfce4-screensaver-command",
        "gnome-screensaver-command",
    ];
    for name in lockers {
        if let Some(program) = util::which(name) {
            let mut args = Vec::new();
            if name == "xfce4-screensaver-command" || name == "gnome-screensaver-command" {
                args.push("-l".to_string());
            }
            spawn_detached(&program, &args, &home_dir())
                .map_err(|e| format!("could not start {}: {}", name, e))?;
            return Ok(name.to_string());
        }
    }
    Err("no screen locker found (loginctl, swaylock, hyprlock or i3lock)".to_string())
}

pub fn media_control(action: &str) -> Result<(), String> {
    let args = vec![action.to_string()];
    run_tool_checked("playerctl", &args, &format!("media {}", action))
}

fn try_volume_tool(
    program: &str,
    up_args: &[&str],
    down_args: &[&str],
    mute_args: &[&str],
    action: &str,
) -> bool {
    if util::which(program).is_none() {
        return false;
    }
    let to_vec = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    match action {
        "up" => run_tool_checked(program, &to_vec(up_args), "volume up").is_ok(),
        "down" => run_tool_checked(program, &to_vec(down_args), "volume down").is_ok(),
        "mute" => run_tool_checked(program, &to_vec(mute_args), "mute").is_ok(),
        _ => false,
    }
}

pub fn volume_control(action: &str) -> Result<(), String> {
    if try_volume_tool(
        "wpctl",
        &["set-volume", "@DEFAULT_AUDIO_SINK@", "5%+"],
        &["set-volume", "@DEFAULT_AUDIO_SINK@", "5%-"],
        &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"],
        action,
    ) {
        return Ok(());
    }
    if try_volume_tool(
        "pactl",
        &["set-sink-volume", "@DEFAULT_SINK@", "+5%"],
        &["set-sink-volume", "@DEFAULT_SINK@", "-5%"],
        &["set-sink-mute", "@DEFAULT_SINK@", "toggle"],
        action,
    ) {
        return Ok(());
    }
    if try_volume_tool(
        "amixer",
        &["set", "Master", "5%+"],
        &["set", "Master", "5%-"],
        &["set", "Master", "toggle"],
        action,
    ) {
        return Ok(());
    }
    Err("no volume tool found (install wpctl, pactl or amixer)".to_string())
}

fn unix_now_ns() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

pub fn take_screenshot() -> Result<String, String> {
    let base = if let Ok(home) = env::var("HOME") {
        if !home.is_empty() {
            format!("{}/Pictures/Screenshots", home.trim_end_matches('/'))
        } else {
            format!("{}/screenshots", util::state_dir().trim_end_matches('/'))
        }
    } else {
        format!("{}/screenshots", util::state_dir().trim_end_matches('/'))
    };
    screen::ensure_dir_for(&base);
    let path = format!("{}/kestrel-{}.png", base, unix_now_ns());
    screen::capture_screenshot(&path)?;
    Ok(path)
}

pub fn take_screen_context(copy_clipboard: bool) -> Result<screen::ScreenContext, String> {
    let context = screen::capture_screen_context()?;
    if copy_clipboard && !context.text.is_empty() {
        let _ = screen::copy_screen_text_to_clipboard(&context);
    }
    Ok(context)
}

// ---- Folders, apps and desktop-entry launching -------------------------------------

pub fn dir_exists(path: &str) -> bool {
    !path.is_empty() && Path::new(path).is_dir()
}

fn file_exists_any(path: &str) -> bool {
    !path.is_empty() && Path::new(path).is_file()
}

fn xdg_user_dir_key(kind: &str) -> String {
    let k = kind.trim().to_lowercase();
    match k.as_str() {
        "downloads" | "download" => "DOWNLOAD",
        "documents" | "document" | "docs" | "doc" => "DOCUMENTS",
        "desktop" => "DESKTOP",
        "pictures" | "photos" | "images" => "PICTURES",
        "music" | "songs" => "MUSIC",
        "videos" | "video" | "movies" => "VIDEOS",
        "public" | "public share" => "PUBLICSHARE",
        "templates" | "template" => "TEMPLATES",
        "home" | "home folder" => "HOME",
        _ => "",
    }
    .to_string()
}

fn xdg_user_dir_fallback(kind: &str) -> String {
    let key = xdg_user_dir_key(kind);
    let folder = match key.as_str() {
        "DOWNLOAD" => "Downloads",
        "DOCUMENTS" => "Documents",
        "DESKTOP" => "Desktop",
        "PICTURES" => "Pictures",
        "MUSIC" => "Music",
        "VIDEOS" => "Videos",
        "PUBLICSHARE" => "Public",
        "TEMPLATES" => "Templates",
        _ => "",
    };
    if folder.is_empty() {
        home_dir()
    } else {
        format!("{}/{}", home_dir().trim_end_matches('/'), folder)
    }
}

/// Resolves a common XDG folder name in the user's locale via xdg-user-dir.
pub fn user_dir(kind: &str) -> String {
    let key = xdg_user_dir_key(kind);
    if key.is_empty() || key == "HOME" {
        return home_dir();
    }
    if let Some(program) = util::which("xdg-user-dir") {
        let args = vec![key.clone()];
        if let Ok(output) = util::run_capture(&program, &args, Duration::from_secs(1)) {
            if exit_ok(&output) {
                let value = util::trim_lossy(&output.stdout);
                if !value.is_empty() && value != home_dir() {
                    return value;
                }
            }
        }
    }
    xdg_user_dir_fallback(kind)
}

fn generic_folder_candidates() -> Vec<String> {
    vec![
        home_dir(),
        user_dir("documents"),
        user_dir("downloads"),
        user_dir("desktop"),
    ]
}

fn list_dir_ci(base: &str, name: &str) -> Option<String> {
    let entries = fs::read_dir(base).ok()?;
    let wanted = normalize_words(name);
    if wanted.is_empty() {
        return None;
    }
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let entry_name = entry.file_name().to_string_lossy().to_string();
        if normalize_words(&entry_name) == wanted {
            return Some(format!("{}/{}", base.trim_end_matches('/'), entry_name));
        }
    }
    None
}

/// Resolves a spoken folder: known XDG folder, absolute/~ path, or a directory in common places.
pub fn resolve_folder(target: &str) -> Result<String, String> {
    let raw = target.trim();
    if raw.is_empty() {
        return Ok(home_dir());
    }
    let key = xdg_user_dir_key(raw);
    if !key.is_empty() {
        let path = if key == "HOME" {
            home_dir()
        } else {
            user_dir(raw)
        };
        if dir_exists(&path) {
            return Ok(path);
        }
        return Err(format!("folder not found: {}", path));
    }
    let expanded = if raw == "~" {
        home_dir()
    } else if let Some(rest) = raw.strip_prefix("~/") {
        format!("{}/{}", home_dir().trim_end_matches('/'), rest)
    } else {
        raw.to_string()
    };
    if expanded.starts_with('/') {
        if dir_exists(&expanded) {
            return Ok(expanded);
        }
        return Err(format!("folder not found: {}", expanded));
    }
    for base in generic_folder_candidates() {
        let candidate = format!("{}/{}", base.trim_end_matches('/'), raw);
        if dir_exists(&candidate) {
            return Ok(candidate);
        }
    }
    for base in generic_folder_candidates() {
        if let Some(found) = list_dir_ci(&base, raw) {
            return Ok(found);
        }
    }
    Err(format!(
        "folder not found: {} (try a known folder such as downloads or documents, or a path like ~/Projects)",
        raw
    ))
}

pub fn open_folder(target: &str) -> Result<String, String> {
    let path = resolve_folder(target)?;
    let _ = launch_with_xdg(&path, "folder")?;
    Ok(format!("Opened folder {}", path))
}

fn valid_folder_name(name: &str) -> bool {
    let value = name.trim();
    if value.is_empty() || value == "." || value == ".." {
        return false;
    }
    if value.len() > 200 {
        return false;
    }
    if value.contains('/') || value.contains('\\') {
        return false;
    }
    if value.chars().any(|c| (c as u32) < 32) {
        return false;
    }
    true
}

/// Creates one folder under a known place (home/documents/downloads/desktop/...).
pub fn create_folder(name: &str, place: &str) -> Result<String, String> {
    let folder = name.trim();
    if !valid_folder_name(folder) {
        return Err(format!(
            "invalid folder name: \"{}\" (use a single folder name, without slashes)",
            folder
        ));
    }
    let base = if place.trim().is_empty() {
        home_dir()
    } else {
        let key = xdg_user_dir_key(place);
        if !key.is_empty() {
            if key == "HOME" {
                home_dir()
            } else {
                user_dir(place)
            }
        } else {
            resolve_folder(place)?
        }
    };
    screen::ensure_dir_for(&base);
    let target = format!("{}/{}", base.trim_end_matches('/'), folder);
    if dir_exists(&target) {
        return Ok(format!("Folder already exists: {}", target));
    }
    if file_exists_any(&target) {
        return Err(format!("a file with that name already exists: {}", target));
    }
    match fs::create_dir_all(&target) {
        Ok(()) => Ok(format!("Created folder {}", target)),
        Err(_) => Err(format!(
            "could not create folder {} (check permissions)",
            target
        )),
    }
}

#[derive(Clone, Debug)]
pub struct DesktopApp {
    pub name: String,
    pub desktop_id: String,
    pub path: String,
    pub exec_line: String,
    pub terminal: bool,
}

#[derive(Clone, Debug)]
struct DesktopFile {
    path: String,
    desktop_id: String,
}

fn desktop_dirs() -> Vec<String> {
    let mut out = Vec::new();
    let data_home = match env::var("XDG_DATA_HOME") {
        Ok(v) if !v.is_empty() => v,
        _ => format!("{}/.local/share", home_dir().trim_end_matches('/')),
    };
    out.push(format!("{}/applications", data_home.trim_end_matches('/')));
    let data_dirs = match env::var("XDG_DATA_DIRS") {
        Ok(v) if !v.is_empty() => v,
        _ => "/usr/local/share:/usr/share".to_string(),
    };
    for part in data_dirs.split(':') {
        let trimmed = part.trim();
        if !trimmed.is_empty() {
            out.push(format!("{}/applications", trimmed.trim_end_matches('/')));
        }
    }
    out.push(format!(
        "{}/.local/share/flatpak/exports/share/applications",
        home_dir().trim_end_matches('/')
    ));
    out.push("/var/lib/flatpak/exports/share/applications".to_string());
    out
}

fn collect_desktop_files(dir: &str, prefix: &str, depth: usize, out: &mut Vec<DesktopFile>) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path().to_string_lossy().to_string();
        if entry.path().is_dir() {
            if depth < 2 {
                let next_prefix = if prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{}-{}", prefix, name)
                };
                collect_desktop_files(&path, &next_prefix, depth + 1, out);
            }
        } else if entry.path().is_file() && name.ends_with(".desktop") {
            let stem = &name[..name.len() - 8];
            let id = if prefix.is_empty() {
                stem.to_string()
            } else {
                format!("{}-{}", prefix, stem)
            };
            out.push(DesktopFile {
                path,
                desktop_id: id,
            });
        }
    }
}

fn desktop_field(line: &str) -> (String, String) {
    match line.find('=') {
        Some(eq) => (
            line[..eq].trim().to_string(),
            line[eq + 1..].trim().to_string(),
        ),
        None => (String::new(), String::new()),
    }
}

fn parse_desktop_file(file: &DesktopFile) -> Option<DesktopApp> {
    let text = fs::read_to_string(&file.path).ok()?;
    if text.len() > 200_000 {
        return None;
    }
    let mut name = String::new();
    let mut exec_line = String::new();
    let mut no_display = false;
    let mut hidden = false;
    let mut terminal = false;
    let mut in_entry = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let (key, value) = desktop_field(line);
        match key.as_str() {
            "Name" if !value.is_empty() => name = value,
            "Exec" if !value.is_empty() => exec_line = value,
            "NoDisplay" => no_display = value.eq_ignore_ascii_case("true"),
            "Hidden" => hidden = value.eq_ignore_ascii_case("true"),
            "Terminal" => terminal = value.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }
    if name.is_empty() || exec_line.is_empty() || no_display || hidden {
        return None;
    }
    Some(DesktopApp {
        name,
        desktop_id: file.desktop_id.clone(),
        path: file.path.clone(),
        exec_line,
        terminal,
    })
}

fn app_match_score(app: &DesktopApp, query_norm: &str) -> i64 {
    if query_norm.is_empty() {
        return 0;
    }
    let name_norm = normalize_words(&app.name);
    let id_norm = normalize_words(&app.desktop_id);
    if name_norm == query_norm {
        return 100;
    }
    if id_norm == query_norm {
        return 95;
    }
    if name_norm.starts_with(query_norm) {
        return 85;
    }
    if id_norm.starts_with(query_norm) {
        return 80;
    }
    if format!(" {} ", name_norm).contains(&format!(" {} ", query_norm)) {
        return 70;
    }
    if format!(" {} ", id_norm).contains(&format!(" {} ", query_norm)) {
        return 65;
    }
    if name_norm.contains(query_norm) {
        return 45;
    }
    0
}

/// Finds an installed desktop application by spoken name (Name or desktop id).
pub fn find_desktop_app(query: &str) -> Option<DesktopApp> {
    let query_norm = normalize_words(query.trim());
    if query_norm.is_empty() {
        return None;
    }
    let mut files = Vec::new();
    for dir in desktop_dirs() {
        collect_desktop_files(&dir, "", 0, &mut files);
    }
    let mut best = 0i64;
    let mut best_app: Option<DesktopApp> = None;
    let mut best_len = 999999usize;
    for file in &files {
        let Some(app) = parse_desktop_file(file) else {
            continue;
        };
        let score = app_match_score(&app, &query_norm);
        if score > best || (score == best && score > 0 && app.name.len() < best_len) {
            best = score;
            best_len = app.name.len();
            best_app = Some(app);
        }
    }
    best_app
}

fn command_tokenize(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut active = false;
    let mut quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else if c == '\\' && q == '"' && chars.peek().is_some() {
                current.push(chars.next().unwrap());
            } else {
                current.push(c);
            }
            active = true;
        } else if c == '"' || c == '\'' {
            quote = Some(c);
            active = true;
        } else if c == ' ' || c == '\t' {
            if active {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
                active = false;
            }
        } else {
            current.push(c);
            active = true;
        }
    }
    if active && !current.is_empty() {
        out.push(current);
    }
    out
}

fn is_field_code(token: &str) -> bool {
    matches!(
        token,
        "%f" | "%F" | "%u" | "%U" | "%d" | "%D" | "%n" | "%N" | "%i" | "%c" | "%k"
    )
}

fn launch_desktop_exec(app: &DesktopApp) -> Result<(), String> {
    let tokens = command_tokenize(&app.exec_line);
    if tokens.is_empty() {
        return Err(format!("desktop entry has no Exec command: {}", app.name));
    }
    let program = tokens[0].clone();
    let args: Vec<String> = tokens[1..]
        .iter()
        .filter(|t| !is_field_code(t))
        .cloned()
        .collect();
    if app.terminal {
        let term = launcher::detect_terminal(None)?;
        let run = launcher::RunCommand {
            program,
            args,
        };
        let term_args = launcher::terminal_args(term.def.kind, &app.name, &home_dir(), run);
        spawn_detached(&term.program, &term_args, &home_dir())
            .map_err(|e| format!("could not start {}: {}", app.name, e))?;
        Ok(())
    } else {
        spawn_detached(&program, &args, &home_dir())
            .map_err(|e| format!("could not start {}: {}", app.name, e))?;
        Ok(())
    }
}

/// Launches a desktop application via gtk-launch / gio launch, falling back to Exec.
pub fn launch_desktop_app(app: &DesktopApp) -> Result<String, String> {
    if let Some(program) = util::which("gtk-launch") {
        let args = vec![app.desktop_id.clone()];
        if spawn_detached(&program, &args, &home_dir()).is_ok() {
            return Ok(app.name.clone());
        }
    }
    if let Some(program) = util::which("gio") {
        let args = vec!["launch".to_string(), app.path.clone()];
        if spawn_detached(&program, &args, &home_dir()).is_ok() {
            return Ok(app.name.clone());
        }
    }
    launch_desktop_exec(app)?;
    Ok(app.name.clone())
}

pub fn launch_app(query: &str) -> Result<String, String> {
    let app = find_desktop_app(query).ok_or_else(|| format!("application not found: \"{}\"", query))?;
    launch_desktop_app(&app)
}

#[allow(dead_code)]
fn _unused_dir(_: &str) {}
