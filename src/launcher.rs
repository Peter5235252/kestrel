/// Terminal/browser launching for OpenCode and the voice help window.
use crate::config::Config;
use crate::util;
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

pub use crate::util::home_dir;
pub use crate::util::shell_quote;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchMode {
    Shell,
    New,
    Mini,
    ChatGpt,
    Claude,
    Continue,
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalKind {
    Kitty,
    Ghostty,
    Alacritty,
    Konsole,
    Gnome,
    WezTerm,
    Ptyxis,
    Foot,
    Xfce,
    Tilix,
    Terminator,
    Xterm,
    GenericDashE,
    XdgExec,
}

#[derive(Clone, Debug)]
pub struct TerminalDef {
    pub command: String,
    pub aliases: Vec<String>,
    pub kind: TerminalKind,
}

#[derive(Clone, Debug)]
pub struct Terminal {
    pub program: String,
    pub def: TerminalDef,
}

#[derive(Clone, Debug)]
pub struct RunCommand {
    pub program: String,
    pub args: Vec<String>,
}

impl RunCommand {
    pub fn shell_line(&self) -> String {
        let mut out = shell_quote(&self.program);
        for arg in &self.args {
            out.push(' ');
            out.push_str(&shell_quote(arg));
        }
        out
    }
}

impl Terminal {
    pub fn name(&self) -> String {
        self.def.command.clone()
    }
}

fn make_def(command: &str, aliases: &[&str], kind: TerminalKind) -> TerminalDef {
    TerminalDef {
        command: command.to_string(),
        aliases: aliases.iter().map(|s| s.to_string()).collect(),
        kind,
    }
}

pub fn terminal_definitions() -> Vec<TerminalDef> {
    vec![
        make_def("kitty", &["kitty", "xterm-kitty"], TerminalKind::Kitty),
        make_def(
            "ghostty",
            &["ghostty", "xterm-ghostty", "com.mitchellh.ghostty"],
            TerminalKind::Ghostty,
        ),
        make_def("alacritty", &["alacritty"], TerminalKind::Alacritty),
        make_def("konsole", &["konsole"], TerminalKind::Konsole),
        make_def(
            "gnome-terminal",
            &["gnome-terminal", "gnome-terminal-server", "org.gnome.terminal"],
            TerminalKind::Gnome,
        ),
        make_def("wezterm", &["wezterm", "wezterm-gui"], TerminalKind::WezTerm),
        make_def("ptyxis", &["ptyxis"], TerminalKind::Ptyxis),
        make_def("foot", &["foot", "footclient"], TerminalKind::Foot),
        make_def("xfce4-terminal", &["xfce4-terminal"], TerminalKind::Xfce),
        make_def("tilix", &["tilix"], TerminalKind::Tilix),
        make_def("terminator", &["terminator"], TerminalKind::Terminator),
        make_def("xterm", &["xterm"], TerminalKind::Xterm),
        make_def(
            "x-terminal-emulator",
            &["x-terminal-emulator"],
            TerminalKind::GenericDashE,
        ),
        make_def(
            "xdg-terminal-exec",
            &["xdg-terminal-exec"],
            TerminalKind::XdgExec,
        ),
    ]
}

pub fn fallback_order() -> Vec<String> {
    [
        "kitty",
        "ghostty",
        "alacritty",
        "konsole",
        "gnome-terminal",
        "wezterm",
        "ptyxis",
        "foot",
        "xfce4-terminal",
        "tilix",
        "terminator",
        "xterm",
        "x-terminal-emulator",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

pub fn supported_names() -> Vec<String> {
    terminal_definitions().into_iter().map(|d| d.command).collect()
}

pub fn is_executable(path: &str) -> bool {
    match fs::metadata(path) {
        Ok(info) => info.is_file() && (info.permissions().mode() & 0o111) != 0,
        Err(_) => false,
    }
}

pub fn find_in_path(name: &str) -> Option<String> {
    util::which(name)
}

pub fn definition_by_name(name: &str) -> Option<TerminalDef> {
    terminal_definitions().into_iter().find(|d| d.command == name)
}

pub fn definition_for_alias(value: &str) -> Option<TerminalDef> {
    let name = match value.rfind('/') {
        Some(i) => &value[i + 1..],
        None => value,
    };
    let trimmed = name.trim();
    for def in terminal_definitions() {
        if def.aliases.iter().any(|a| a.eq_ignore_ascii_case(trimmed)) {
            return Some(def);
        }
    }
    None
}

fn resolve_program(value: &str, definition: &TerminalDef) -> Option<String> {
    if value.contains('/') {
        if is_executable(value) {
            return Some(value.to_string());
        }
        return None;
    }
    find_in_path(&definition.command)
}

fn find_terminal(name: &str) -> Option<Terminal> {
    let definition = definition_by_name(name)?;
    let program = find_in_path(name)?;
    Some(Terminal { program, def: definition })
}

fn resolve_explicit(value: &str) -> Result<Terminal, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("terminal name is empty".to_string());
    }
    let definition = match definition_for_alias(trimmed) {
        Some(d) => d,
        None => {
            return Err(format!(
                "unsupported terminal emulator '{}'. Supported: {}",
                trimmed,
                supported_names().join(", ")
            ))
        }
    };
    match resolve_program(trimmed, &definition) {
        Some(program) => Ok(Terminal { program, def: definition }),
        None => Err(format!(
            "terminal emulator '{}' was not found in PATH or as an executable path",
            trimmed
        )),
    }
}

fn env_any(variables: &[&str]) -> bool {
    variables
        .iter()
        .any(|v| env::var(v).map(|x| !x.is_empty()).unwrap_or(false))
}

fn terminal_from_hints() -> Option<Terminal> {
    if env_any(&["KITTY_PID", "KITTY_WINDOW_ID"]) {
        return find_terminal("kitty");
    }
    if env_any(&["GHOSTTY_RESOURCES_DIR"]) {
        return find_terminal("ghostty");
    }
    if env_any(&["ALACRITTY_SOCKET", "ALACRITTY_WINDOW_ID"]) {
        return find_terminal("alacritty");
    }
    if env_any(&["WEZTERM_PANE"]) {
        return find_terminal("wezterm");
    }
    if env_any(&["KONSOLE_VERSION"]) {
        return find_terminal("konsole");
    }
    None
}

fn terminal_from_env(variable: &str) -> Option<Terminal> {
    let value = env::var(variable).ok()?;
    if value.is_empty() {
        return None;
    }
    let first = value.split_whitespace().next()?;
    let definition = definition_for_alias(first)?;
    let program = resolve_program(first, &definition)?;
    Some(Terminal { program, def: definition })
}

fn terminal_from_environment_program() -> Option<Terminal> {
    let value = env::var("TERM_PROGRAM").ok()?;
    if value.is_empty() {
        return None;
    }
    let definition = definition_for_alias(&value)?;
    let program = resolve_program(&value, &definition)?;
    Some(Terminal { program, def: definition })
}

fn terminal_from_term() -> Option<Terminal> {
    let term = env::var("TERM").ok()?.to_lowercase();
    if term.is_empty() {
        return None;
    }
    let alias = if term.contains("kitty") {
        "kitty"
    } else if term.contains("ghostty") {
        "ghostty"
    } else if term.starts_with("foot") {
        "foot"
    } else if term.contains("alacritty") {
        "alacritty"
    } else if term.contains("wezterm") {
        "wezterm"
    } else if term.contains("konsole") {
        "konsole"
    } else if term.contains("xfce") {
        "xfce4-terminal"
    } else if term.contains("tilix") {
        "tilix"
    } else if term.contains("terminator") {
        "terminator"
    } else if term.contains("ptyxis") {
        "ptyxis"
    } else {
        return None;
    };
    find_terminal(alias)
}

fn xdg_terminal_exec() -> Option<Terminal> {
    let definition = definition_by_name("xdg-terminal-exec")?;
    let program = find_in_path("xdg-terminal-exec")?;
    let args = vec![
        "--print-cmd".to_string(),
        "--".to_string(),
        "true".to_string(),
    ];
    let output = util::run_capture(&program, &args, std::time::Duration::from_secs(2)).ok()?;
    if !util::exit_ok(&output) || output.stdout.is_empty() {
        return None;
    }
    Some(Terminal {
        program,
        def: definition,
    })
}

fn desktop_preferences() -> Vec<String> {
    let desktop = match env::var("XDG_CURRENT_DESKTOP") {
        Ok(v) => v.to_lowercase(),
        Err(_) => return Vec::new(),
    };
    if desktop.contains("kde") {
        return vec!["konsole".to_string()];
    }
    if desktop.contains("gnome")
        || desktop.contains("unity")
        || desktop.contains("budgie")
        || desktop.contains("cinnamon")
    {
        return vec!["gnome-terminal".to_string(), "ptyxis".to_string()];
    }
    if desktop.contains("xfce") {
        return vec!["xfce4-terminal".to_string()];
    }
    Vec::new()
}

pub fn detect_terminal(terminal_override: Option<&str>) -> Result<Terminal, String> {
    if let Some(value) = terminal_override {
        return resolve_explicit(value);
    }
    if let Ok(raw) = env::var("KESTREL_TERMINAL") {
        let value = raw.trim();
        if !value.is_empty() && !value.eq_ignore_ascii_case("auto") {
            return resolve_explicit(value);
        }
    }
    if let Some(term) = terminal_from_env("TERMINAL") {
        return Ok(term);
    }
    if let Some(term) = terminal_from_hints() {
        return Ok(term);
    }
    if let Some(term) = terminal_from_environment_program() {
        return Ok(term);
    }
    if let Some(term) = terminal_from_term() {
        return Ok(term);
    }
    if let Some(term) = xdg_terminal_exec() {
        return Ok(term);
    }
    for name in desktop_preferences() {
        if let Some(term) = find_terminal(&name) {
            return Ok(term);
        }
    }
    for name in fallback_order() {
        if let Some(term) = find_terminal(&name) {
            return Ok(term);
        }
    }
    Err(format!(
        "no supported terminal emulator found. Install one of: {}. Or set --terminal <NAME> / KESTREL_TERMINAL",
        supported_names().join(", ")
    ))
}

pub fn browser_url(mode: LaunchMode) -> Option<String> {
    match mode {
        LaunchMode::ChatGpt => Some("https://chatgpt.com".to_string()),
        LaunchMode::Claude => Some("https://claude.ai".to_string()),
        _ => None,
    }
}

fn user_shell() -> String {
    match env::var("SHELL") {
        Ok(value) if !value.is_empty() => value,
        _ => "/bin/sh".to_string(),
    }
}

pub fn run_command_for(mode: LaunchMode) -> RunCommand {
    match mode {
        LaunchMode::Shell => RunCommand {
            program: user_shell(),
            args: Vec::new(),
        },
        LaunchMode::Mini => RunCommand {
            program: "opencode".to_string(),
            args: vec!["mini".to_string()],
        },
        LaunchMode::ChatGpt => RunCommand {
            program: "firefox".to_string(),
            args: vec!["--new-tab".to_string(), "https://chatgpt.com".to_string()],
        },
        LaunchMode::Claude => RunCommand {
            program: "firefox".to_string(),
            args: vec!["--new-tab".to_string(), "https://claude.ai".to_string()],
        },
        LaunchMode::Continue => RunCommand {
            program: "opencode".to_string(),
            args: vec!["--continue".to_string()],
        },
        LaunchMode::Help => match help_script_path() {
            Some(script) => RunCommand {
                program: script,
                args: Vec::new(),
            },
            None => RunCommand {
                program: "bash".to_string(),
                args: vec!["-c".to_string(), crate::help::HELP_SCRIPT.to_string()],
            },
        },
        LaunchMode::New => RunCommand {
            program: "opencode".to_string(),
            args: Vec::new(),
        },
    }
}

pub fn title(mode: LaunchMode) -> &'static str {
    match mode {
        LaunchMode::Shell => "Terminal",
        LaunchMode::Help => "Kestrel Help",
        LaunchMode::Mini => "OpenCode Mini",
        LaunchMode::ChatGpt => "ChatGPT",
        LaunchMode::Claude => "Claude",
        _ => "OpenCode",
    }
}

fn with_run(mut args: Vec<String>, run: RunCommand) -> Vec<String> {
    args.push(run.program);
    args.extend(run.args);
    args
}

fn sv(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

pub fn terminal_args(
    kind: TerminalKind,
    title_text: &str,
    workdir: &str,
    run: RunCommand,
) -> Vec<String> {
    match kind {
        TerminalKind::Kitty => with_run(
            sv(&["--detach", "--title", title_text, "--directory", workdir]),
            run,
        ),
        TerminalKind::Ghostty => with_run(
            vec![
                format!("--title={}", title_text),
                format!("--working-directory={}", workdir),
                "-e".to_string(),
            ],
            run,
        ),
        TerminalKind::Alacritty => with_run(
            sv(&["--working-directory", workdir, "--title", title_text, "-e"]),
            run,
        ),
        TerminalKind::Konsole => with_run(
            sv(&["--separate", "--workdir", workdir, "--title", title_text, "-e"]),
            run,
        ),
        TerminalKind::Gnome => with_run(
            vec![
                "--window".to_string(),
                format!("--title={}", title_text),
                format!("--working-directory={}", workdir),
                "--".to_string(),
            ],
            run,
        ),
        TerminalKind::WezTerm => with_run(sv(&["start", "--cwd", workdir, "--"]), run),
        TerminalKind::Ptyxis => with_run(
            vec![
                "--new-window".to_string(),
                format!("--title={}", title_text),
                "--working-directory".to_string(),
                workdir.to_string(),
                "--".to_string(),
            ],
            run,
        ),
        TerminalKind::Foot => with_run(
            vec![
                format!("--title={}", title_text),
                format!("--working-directory={}", workdir),
            ],
            run,
        ),
        TerminalKind::Xfce => with_run(
            vec![
                format!("--title={}", title_text),
                format!("--working-directory={}", workdir),
                "-x".to_string(),
            ],
            run,
        ),
        TerminalKind::Tilix => vec![
            format!("--title={}", title_text),
            format!("--working-directory={}", workdir),
            "-e".to_string(),
            run.shell_line(),
        ],
        TerminalKind::Terminator => with_run(
            vec![
                format!("--title={}", title_text),
                format!("--working-directory={}", workdir),
                "-x".to_string(),
            ],
            run,
        ),
        TerminalKind::Xterm => with_run(sv(&["-T", title_text, "-e"]), run),
        TerminalKind::GenericDashE => with_run(sv(&["-e"]), run),
        TerminalKind::XdgExec => with_run(
            vec![
                format!("--title={}", title_text),
                format!("--dir={}", workdir),
                "--".to_string(),
            ],
            run,
        ),
    }
}

fn is_regular_file(path: &str) -> bool {
    fs::metadata(path).map(|m| m.is_file()).unwrap_or(false)
}

fn help_script_path() -> Option<String> {
    if let Ok(exe) = env::current_exe() {
        if let Some(parent) = exe.parent() {
            let script = parent.join("kestrel-help");
            if let Some(s) = script.to_str() {
                if is_regular_file(s) {
                    return Some(s.to_string());
                }
            }
        }
    }
    if let Ok(home) = env::var("HOME") {
        if !home.is_empty() {
            let script = format!("{}/.local/bin/kestrel-help", home.trim_end_matches('/'));
            if is_regular_file(&script) {
                return Some(script);
            }
        }
    }
    None
}

pub fn spawn_detached(program: &str, args: &[String], cwd: &str) -> std::io::Result<()> {
    spawn_with_stdio(program, args, cwd, false)
}

/// Spawns a detached worker that keeps inheriting stdout/stderr.
pub fn spawn_worker(program: &str, args: &[String], cwd: &str) -> std::io::Result<()> {
    spawn_with_stdio(program, args, cwd, true)
}

fn spawn_with_stdio(
    program: &str,
    args: &[String],
    cwd: &str,
    inherit: bool,
) -> std::io::Result<()> {
    let mut cmd = Command::new(program);
    cmd.args(args).stdin(Stdio::null());
    if inherit {
        cmd.stdout(Stdio::inherit()).stderr(Stdio::inherit());
    } else {
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
    }
    if !cwd.is_empty() {
        cmd.current_dir(cwd);
    }
    // Put the child in its own process group / session so it survives the listener.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let _child = cmd.spawn()?;
    // Do not wait: the listener reaps detached children periodically.
    drop(_child);
    Ok(())
}

fn launch_firefox(url: &str) -> Result<String, String> {
    let firefox = find_in_path("firefox")
        .ok_or_else(|| "Firefox was not found in PATH. Install Firefox or add it to PATH".to_string())?;
    let args = vec!["--new-tab".to_string(), url.to_string()];
    spawn_detached(&firefox, &args, &home_dir())
        .map_err(|e| format!("could not start Firefox: {}", e))?;
    Ok("Firefox".to_string())
}

pub fn launch(mode: LaunchMode, terminal_override: Option<&str>) -> Result<String, String> {
    if let Some(url) = browser_url(mode) {
        return launch_firefox(&url);
    }
    let term = detect_terminal(terminal_override)?;
    let run = run_command_for(mode);
    let args = terminal_args(term.def.kind, title(mode), &home_dir(), run);
    spawn_detached(&term.program, &args, &home_dir())
        .map_err(|e| format!("could not start {}: {}", term.name(), e))?;
    Ok(term.name())
}

pub fn launch_action(mode: LaunchMode) -> &'static str {
    match mode {
        LaunchMode::Shell => "open a terminal",
        LaunchMode::New => "open OpenCode",
        LaunchMode::Mini => "open OpenCode mini",
        LaunchMode::ChatGpt => "open ChatGPT in Firefox",
        LaunchMode::Claude => "open Claude in Firefox",
        LaunchMode::Continue => "open OpenCode with --continue",
        LaunchMode::Help => "open the voice command help",
    }
}

#[allow(dead_code)]
fn _keep_config(_: &Config) {}
