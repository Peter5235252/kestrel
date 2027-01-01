use std::env;

pub const VERSION: &str = "0.5.0";

pub const USAGE: &str = r#"kestrel - fast, local-first voice layer for Linux

USAGE:
    kestrel [OPTIONS]
    kestrel doctor [OPTIONS]
    kestrel calibrate [--seconds N] [OPTIONS]
    kestrel skills
    kestrel screen-context
    kestrel transcribe <wav-file>
    kestrel run "<phrase>" [--dry-run] [OPTIONS]
    kestrel status | pause | resume

TRIGGER:
    Say "Hey Kestrel", then a skill phrase or natural request within 5 seconds.
    Speech is transcribed locally by a 2026 streaming sherpa-onnx model; built-in
    skills and custom [[skills]] run locally, and an optional planner handles
    open-ended requests.

BUILT-IN SKILLS:
    open terminal, open browser, open files, lock screen
    play music / pause music, next track, previous track
    volume up, volume down, mute
    take screenshot / take a screenshot
    what is on my screen / what's on my screen / look at screen / screen context
    next window / switch window, previous window, close window
    dictate, open hex
    open opencode, continue opencode, stop opencode
    never mind / cancel

    Natural commands (no model required):
      open folder downloads | open folder ~/Projects | open the downloads folder
      create folder notes | create folder notes in documents
      open app firefox | open firefox | launch spotify | open https://example.com
      open file manager
      Chains: "open terminal and take a screenshot",
              "create folder notes in documents and open folder documents"
      Hex 3.9.1 dictation is bundled with Kestrel; dictate works without a
      separate Hex installation. KESTREL_HEX overrides the binary path.

OPTIONS:
    --config <FILE>     Use this configuration file instead of the default
    --no-config         Ignore configuration files
    --device <NAME>     Input device name (case-insensitive substring)
    --terminal <NAME>   Terminal emulator to use (default: auto-detect)
    --energy-gate <RMS> Base RMS gate for wake decoding; adapts to room noise (0 disables, default 0.003)
    --cooldown <SECS>   Ignore repeated commands for this long (default 3)
    --wav <FILE>        Test a WAV file instead of listening to the microphone
    --dry-run           Detect and log, but do not execute skills or change state
    --debug             Log partial ASR transcripts while listening
    --seconds <N>       Calibration duration in seconds (default 3)
    --list-devices      List available audio input devices and exit
    --doctor            Check model, microphone, tools and listener setup
    --calibrate         Measure room noise and suggest an --energy-gate value
    --list-skills       List built-in and configured skills and exit
    --screen-context    Capture the screen once, OCR it and print the text
    --asr-model-dir <DIR> Streaming ASR model directory
    --planner-command <CMD> Optional local/cloud planner command (JSON stdout)
    --planner-screen-context Capture screen/AT-SPI context before planner calls
    --planner-allow-shell Allow planner {"action":"shell"} requests
    --model-provider <NAME> Built-in model provider: none, openai, anthropic,
                        gemini, deepseek, openrouter, groq, together, fireworks,
                        mistral, xai, cerebras, openai_compatible, ollama,
                        lmstudio, llamacpp, or vllm
    --model-name <MODEL> Override the provider's model id
    --model-base-url <URL> Override the provider API base URL
    --model-api-key-env <VAR> Environment variable holding the API key
    --no-model          Disable model providers (deterministic skills only)
    --status            Show whether the listener is running, paused or stopped
    --pause             Pause wake/skill detection in the running listener
    --resume            Resume wake/skill detection in the running listener
    -h, --help          Print this help and exit
    -V, --version       Print the version and exit

CONFIGURATION:
    ~/.config/kestrel/config.toml (or $XDG_CONFIG_HOME/kestrel/config.toml)

    Keys: asr_model_dir, device, terminal, energy_gate, cooldown, wake_phrase,
          wake_aliases, yield_to_hex, dry_run, debug, planner_command,
          planner_screen_context, planner_allow_shell, model_provider,
          model_name, model_base_url, model_api_key_env. CLI flags override file
          values. wake_aliases is a comma-separated list of extra wake phrases
          (default "Kestrel"); fuzzy matching tolerates small ASR spelling errors.

    Model providers (optional; none by default):
      OpenAI       model_provider = "openai"       OPENAI_API_KEY
      Anthropic    model_provider = "anthropic"    ANTHROPIC_API_KEY
      Gemini       model_provider = "gemini"       GEMINI_API_KEY
      DeepSeek     model_provider = "deepseek"     DEEPSEEK_API_KEY
      OpenRouter   model_provider = "openrouter"   OPENROUTER_API_KEY
      Groq/Together/Fireworks/Mistral/xAI/Cerebras and custom
                   OpenAI-compatible endpoints also supported.
      Local models: ollama (localhost:11434), lmstudio (1234), llamacpp (8080),
                    vllm (8000); no API key required by default.
      Set model_name to choose a model; model_base_url overrides the endpoint;
      model_api_key_env overrides the env var name. A non-empty
      planner_command takes precedence over model_provider.
    `[[skills]]` sections add custom local skills (matched in the transcript):
        [[skills]]
        name = "notes"
        phrase = "my notes"
        command = "kitty -e nvim ~/notes.md"

    Set needs_screen = true to capture a screenshot, OCR and AT-SPI context on
    demand before running the command. The command receives KESTREL_SCREENSHOT,
    KESTREL_SCREEN_TEXT and KESTREL_ACCESSIBILITY_TEXT.

    Optional planner:
        planner_command = "path-or-shell-command"
        planner_screen_context = true
        planner_allow_shell = false

    The planner command receives KESTREL_TRANSCRIPT (plus the screen/AT-SPI env
    vars when planner_screen_context is enabled) and prints one JSON action:
      {"action":"skill","phrase":"open terminal"}
      {"action":"focus_window","query":"firefox"}
      {"action":"window","operation":"next|previous|close"}
      {"action":"type","text":"hello"}
      {"action":"open","target":"https://example.com"}
      {"action":"notify","text":"..."}
      {"action":"shell","command":"..."}   (requires planner_allow_shell=true)
      {"action":"none","text":"..."}

ENVIRONMENT:
    XDG_DATA_HOME       Used to find the default model directory
    XDG_CONFIG_HOME     Used to find the default configuration file
    XDG_STATE_HOME      Used for screen-context, AT-SPI files and logs
    KESTREL_CONFIG      Alternative configuration file path
    KESTREL_RUNTIME_DIR Directory for the pid/state control files
    KESTREL_TERMINAL    Preferred terminal emulator; same names as --terminal

Audio is transcribed locally by sherpa-onnx 2.0.4 with the 2026 X-ASR streaming
model. Built-in skills use local Linux tools only; the core daemon never sends
audio, screen images or transcripts over the network unless a configured planner
command does so. X11 and Wayland are both supported through native local tools.
"#;

pub const DEFAULT_ENERGY_GATE: f32 = 0.003;
pub const DEFAULT_COOLDOWN_NS: u64 = 3_000_000_000;
pub const DEFAULT_CALIBRATE_SECONDS: u64 = 3;
pub const DEFAULT_WAKE_PHRASE: &str = "Hey Kestrel";

#[derive(Clone, Debug)]
pub struct Config {
    pub device: Option<String>,
    pub terminal: Option<String>,
    pub energy_gate: f32,
    pub cooldown_ns: u64,
    pub wav: String,
    pub dry_run: bool,
    pub debug: bool,
    pub yield_to_hex: bool,
    pub calibrate_seconds: u64,
    pub wake_phrase: String,
    pub wake_aliases: String,
    pub asr_model_dir: String,
    pub planner_command: String,
    pub planner_screen_context: bool,
    pub planner_allow_shell: bool,
    pub model_provider: String,
    pub model_name: String,
    pub model_base_url: String,
    pub model_api_key_env: String,
    pub config_path: String,
    pub run_text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandKind {
    Run,
    ListDevices,
    Help,
    Version,
    Pause,
    Resume,
    Status,
    Doctor,
    Calibrate,
    ListSkills,
    ScreenContext,
    RunText,
    Execute,
    Transcribe,
}

#[derive(Clone, Debug)]
pub struct ParsedCommand {
    pub kind: CommandKind,
    pub config: Config,
}

fn config_home() -> String {
    match env::var("XDG_CONFIG_HOME") {
        Ok(v) if !v.is_empty() => v,
        _ => match env::var("HOME") {
            Ok(home) if !home.is_empty() => format!("{}/.config", home.trim_end_matches('/')),
            _ => ".".to_string(),
        },
    }
}

pub fn default_config_path() -> String {
    format!("{}/kestrel/config.toml", config_home().trim_end_matches('/'))
}

fn data_home_dir() -> String {
    match env::var("XDG_DATA_HOME") {
        Ok(v) => {
            if v.is_empty() {
                match env::var("HOME") {
                    Ok(home) if !home.is_empty() => {
                        format!("{}/.local/share", home.trim_end_matches('/'))
                    }
                    _ => ".".to_string(),
                }
            } else {
                v
            }
        }
        Err(_) => match env::var("HOME") {
            Ok(home) if !home.is_empty() => format!("{}/.local/share", home.trim_end_matches('/')),
            _ => ".".to_string(),
        },
    }
}

pub fn default_asr_model_dir() -> String {
    format!(
        "{}/kestrel/asr-models/sherpa-onnx-x-asr-480ms-streaming-zipformer-transducer-zh-en-punct-int8-2026-06-05",
        data_home_dir().trim_end_matches('/')
    )
}

pub fn default_config() -> Config {
    Config {
        asr_model_dir: default_asr_model_dir(),
        device: None,
        terminal: None,
        energy_gate: DEFAULT_ENERGY_GATE,
        cooldown_ns: DEFAULT_COOLDOWN_NS,
        wav: String::new(),
        dry_run: false,
        debug: false,
        yield_to_hex: true,
        calibrate_seconds: DEFAULT_CALIBRATE_SECONDS,
        wake_phrase: DEFAULT_WAKE_PHRASE.to_string(),
        wake_aliases: "Kestrel".to_string(),
        planner_command: String::new(),
        planner_screen_context: false,
        planner_allow_shell: false,
        model_provider: "none".to_string(),
        model_name: String::new(),
        model_base_url: String::new(),
        model_api_key_env: String::new(),
        config_path: String::new(),
        run_text: String::new(),
    }
}

fn parse_float(value: &str) -> Option<f64> {
    value.trim().parse::<f64>().ok()
}

fn parse_energy_gate(value: &str) -> Result<f32, String> {
    let parsed = match parse_float(value) {
        Some(v) => v,
        None => return Err(format!("invalid energy gate: {}", value)),
    };
    if !parsed.is_finite() || parsed < 0.0 || parsed > 1.0 {
        return Err(format!("energy gate must be between 0 and 1: {}", value));
    }
    Ok(parsed as f32)
}

fn parse_cooldown(value: &str) -> Result<u64, String> {
    let seconds = match parse_float(value) {
        Some(v) => v,
        None => return Err(format!("invalid cooldown: {}", value)),
    };
    if !seconds.is_finite() || seconds < 0.0 || seconds > 60.0 {
        return Err(format!("cooldown must be between 0 and 60 seconds: {}", value));
    }
    let ns = seconds * 1_000_000_000.0;
    if ns <= 0.0 {
        return Ok(0);
    }
    Ok(ns as u64)
}

fn parse_bool(value: &str) -> Option<bool> {
    let lower = value.to_ascii_lowercase();
    if lower == "true" || lower == "yes" || value == "1" {
        Some(true)
    } else if lower == "false" || lower == "no" || value == "0" {
        Some(false)
    } else {
        None
    }
}

/// Parses a TOML-style string value: quoted with basic escapes, or a bare word.
pub fn parse_config_string(raw: &str) -> Result<String, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Ok(String::new());
    }
    if let Some(rest) = text.strip_prefix('"') {
        let mut out: Vec<u8> = Vec::new();
        let bytes = rest.as_bytes();
        let mut i = 0usize;
        let mut closed = false;
        while i < bytes.len() {
            let c = bytes[i];
            if c == b'"' {
                closed = true;
                i += 1;
                break;
            }
            if c == b'\\' && i + 1 < bytes.len() {
                i += 1;
                let esc = bytes[i];
                match esc {
                    b'n' => out.push(b'\n'),
                    b't' => out.push(b'\t'),
                    b'r' => out.push(b'\r'),
                    b'\\' => out.push(b'\\'),
                    b'"' => out.push(b'"'),
                    _ => out.push(esc),
                }
            } else {
                out.push(c);
            }
            i += 1;
        }
        if !closed {
            return Err("unterminated string".to_string());
        }
        let tail = String::from_utf8_lossy(&bytes[i..]);
        let tail = tail.trim();
        if !tail.is_empty() && !tail.starts_with('#') {
            return Err("unexpected text after closing quote".to_string());
        }
        return String::from_utf8(out).map_err(|_| "invalid UTF-8 in string".to_string());
    }
    let end = text.find('#').unwrap_or(text.len());
    Ok(text[..end].trim().to_string())
}

fn config_error(line_no: usize, message: &str) -> String {
    format!("line {}: {}", line_no, message)
}

/// Applies top-level keys from a Kestrel config file; `[[skills]]` is parsed separately.
pub fn apply_config_text(cfg: &mut Config, text: &str) -> Result<(), String> {
    let mut in_skills = false;
    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[skills]]" {
            in_skills = true;
            continue;
        }
        if line.starts_with('[') {
            return Err(config_error(line_no, "only [[skills]] sections are supported"));
        }
        if in_skills {
            continue;
        }
        let eq = match line.find('=') {
            Some(i) => i,
            None => return Err(config_error(line_no, "expected key = value")),
        };
        let key = line[..eq].trim();
        let raw_value = line[eq + 1..].trim();
        let value = parse_config_string(raw_value).map_err(|e| config_error(line_no, &e))?;
        match key {
            "device" => cfg.device = if value.is_empty() { None } else { Some(value) },
            "terminal" => {
                cfg.terminal = if value.is_empty() || value.eq_ignore_ascii_case("auto") {
                    None
                } else {
                    Some(value)
                }
            }
            "energy_gate" => {
                cfg.energy_gate =
                    parse_energy_gate(&value).map_err(|e| config_error(line_no, &e))?
            }
            "cooldown" => {
                cfg.cooldown_ns = parse_cooldown(&value).map_err(|e| config_error(line_no, &e))?
            }
            "wake_phrase" => {
                if value.trim().is_empty() {
                    return Err(config_error(line_no, "wake_phrase cannot be empty"));
                }
                cfg.wake_phrase = value;
            }
            "wake_aliases" => cfg.wake_aliases = value,
            "asr_model_dir" => cfg.asr_model_dir = value,
            "planner_command" => cfg.planner_command = value,
            "planner_screen_context" => {
                cfg.planner_screen_context = parse_bool(&value).ok_or_else(|| {
                    config_error(line_no, "planner_screen_context must be true or false")
                })?
            }
            "planner_allow_shell" => {
                cfg.planner_allow_shell = parse_bool(&value).ok_or_else(|| {
                    config_error(line_no, "planner_allow_shell must be true or false")
                })?
            }
            "model_provider" => cfg.model_provider = value,
            "model_name" => cfg.model_name = value,
            "model_base_url" => cfg.model_base_url = value,
            "model_api_key_env" => cfg.model_api_key_env = value,
            "yield_to_hex" => {
                cfg.yield_to_hex = parse_bool(&value)
                    .ok_or_else(|| config_error(line_no, "yield_to_hex must be true or false"))?
            }
            "dry_run" => {
                cfg.dry_run = parse_bool(&value)
                    .ok_or_else(|| config_error(line_no, "dry_run must be true or false"))?
            }
            "debug" => {
                cfg.debug = parse_bool(&value)
                    .ok_or_else(|| config_error(line_no, "debug must be true or false"))?
            }
            _ => return Err(config_error(line_no, &format!("unknown key '{}'", key))),
        }
    }
    Ok(())
}

fn load_config_file(path: &str, cfg: &mut Config, required: bool) -> Result<(), String> {
    let md = std::fs::metadata(path);
    let exists = matches!(md, Ok(ref m) if m.is_file());
    if !required && !exists {
        return Ok(());
    }
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return Err(format!("could not read config file: {}", path)),
    };
    apply_config_text(cfg, &text).map_err(|e| format!("{}: {}", path, e))?;
    cfg.config_path = path.to_string();
    Ok(())
}

fn subcommand_kind(value: &str) -> Option<CommandKind> {
    match value {
        "pause" | "--pause" => Some(CommandKind::Pause),
        "resume" | "--resume" => Some(CommandKind::Resume),
        "status" | "--status" => Some(CommandKind::Status),
        "doctor" | "--doctor" => Some(CommandKind::Doctor),
        "calibrate" | "--calibrate" => Some(CommandKind::Calibrate),
        "skills" | "list-skills" | "--list-skills" => Some(CommandKind::ListSkills),
        "screen-context" | "--screen-context" => Some(CommandKind::ScreenContext),
        "run" => Some(CommandKind::RunText),
        "transcribe" => Some(CommandKind::Transcribe),
        _ => None,
    }
}

fn is_control_command(kind: CommandKind) -> bool {
    matches!(
        kind,
        CommandKind::Pause
            | CommandKind::Resume
            | CommandKind::Status
            | CommandKind::ScreenContext
            | CommandKind::Help
            | CommandKind::Version
            | CommandKind::ListDevices
    )
}

pub fn parse_args(args: &[String]) -> Result<ParsedCommand, String> {
    let mut cfg = default_config();
    let mut kind = CommandKind::Run;
    let mut i = 0usize;
    if !args.is_empty() {
        if let Some(found) = subcommand_kind(&args[0]) {
            kind = found;
            i = 1;
        }
    }

    // Configuration flags are scanned first so file values load before CLI overrides.
    let mut no_config = false;
    let mut config_explicit = false;
    let mut config_arg = String::new();
    let mut scan = 0usize;
    while scan < args.len() {
        let arg = args[scan].as_str();
        if arg == "--no-config" {
            no_config = true;
            scan += 1;
        } else if arg == "--config" {
            if scan + 1 >= args.len() {
                return Err("--config requires a value".to_string());
            }
            config_explicit = true;
            config_arg = args[scan + 1].clone();
            scan += 2;
        } else {
            scan += 1;
        }
    }
    if !no_config && !is_control_command(kind) {
        if config_explicit {
            load_config_file(&config_arg, &mut cfg, true)?;
        } else {
            match env::var("KESTREL_CONFIG") {
                Ok(path) if !path.is_empty() => load_config_file(&path, &mut cfg, true)?,
                _ => load_config_file(&default_config_path(), &mut cfg, false)?,
            }
        }
    }

    while i < args.len() {
        let flag = args[i].as_str();
        if flag == "--no-config" {
            i += 1;
        } else if flag == "--config" {
            if i + 1 >= args.len() {
                return Err("--config requires a value".to_string());
            }
            i += 2;
        } else if flag == "-h" || flag == "--help" {
            return Ok(ParsedCommand { kind: CommandKind::Help, config: cfg });
        } else if flag == "-V" || flag == "--version" {
            return Ok(ParsedCommand { kind: CommandKind::Version, config: cfg });
        } else if flag == "--list-devices" {
            return Ok(ParsedCommand { kind: CommandKind::ListDevices, config: cfg });
        } else if flag == "--execute" {
            if i + 1 >= args.len() {
                return Err("--execute requires a transcript".to_string());
            }
            kind = CommandKind::Execute;
            cfg.run_text = args[i + 1].clone();
            i += 2;
        } else if flag == "--dry-run" {
            cfg.dry_run = true;
            i += 1;
        } else if flag == "--debug" {
            cfg.debug = true;
            i += 1;
        } else if (kind == CommandKind::RunText || kind == CommandKind::Transcribe)
            && !flag.starts_with('-')
        {
            cfg.run_text = flag.to_string();
            i += 1;
        } else if flag == "--asr-model-dir" {
            if i + 1 >= args.len() {
                return Err("--asr-model-dir requires a value".to_string());
            }
            cfg.asr_model_dir = args[i + 1].clone();
            i += 2;
        } else if flag == "--planner-command" {
            if i + 1 >= args.len() {
                return Err("--planner-command requires a value".to_string());
            }
            cfg.planner_command = args[i + 1].clone();
            i += 2;
        } else if flag == "--planner-screen-context" {
            cfg.planner_screen_context = true;
            i += 1;
        } else if flag == "--planner-allow-shell" {
            cfg.planner_allow_shell = true;
            i += 1;
        } else if flag == "--no-model" {
            cfg.model_provider = "none".to_string();
            i += 1;
        } else if flag == "--model-provider" {
            if i + 1 >= args.len() {
                return Err("--model-provider requires a value".to_string());
            }
            cfg.model_provider = args[i + 1].clone();
            i += 2;
        } else if flag == "--model-name" {
            if i + 1 >= args.len() {
                return Err("--model-name requires a value".to_string());
            }
            cfg.model_name = args[i + 1].clone();
            i += 2;
        } else if flag == "--model-base-url" {
            if i + 1 >= args.len() {
                return Err("--model-base-url requires a value".to_string());
            }
            cfg.model_base_url = args[i + 1].clone();
            i += 2;
        } else if flag == "--model-api-key-env" {
            if i + 1 >= args.len() {
                return Err("--model-api-key-env requires a value".to_string());
            }
            cfg.model_api_key_env = args[i + 1].clone();
            i += 2;
        } else if flag == "--device" {
            if i + 1 >= args.len() {
                return Err("--device requires a value".to_string());
            }
            cfg.device = Some(args[i + 1].clone());
            i += 2;
        } else if flag == "--terminal" {
            if i + 1 >= args.len() {
                return Err("--terminal requires a value".to_string());
            }
            let value = &args[i + 1];
            if value.eq_ignore_ascii_case("auto") {
                cfg.terminal = None;
            } else {
                cfg.terminal = Some(value.clone());
            }
            i += 2;
        } else if flag == "--energy-gate" {
            if i + 1 >= args.len() {
                return Err("--energy-gate requires a value".to_string());
            }
            cfg.energy_gate = parse_energy_gate(&args[i + 1])?;
            i += 2;
        } else if flag == "--cooldown" {
            if i + 1 >= args.len() {
                return Err("--cooldown requires a value".to_string());
            }
            cfg.cooldown_ns = parse_cooldown(&args[i + 1])?;
            i += 2;
        } else if flag == "--wav" {
            if i + 1 >= args.len() {
                return Err("--wav requires a value".to_string());
            }
            cfg.wav = args[i + 1].clone();
            i += 2;
        } else if flag == "--seconds" {
            if i + 1 >= args.len() {
                return Err("--seconds requires a value".to_string());
            }
            let value: u64 = args[i + 1]
                .parse()
                .map_err(|_| format!("invalid seconds: {}", args[i + 1]))?;
            if !(1..=30).contains(&value) {
                return Err("--seconds must be between 1 and 30".to_string());
            }
            cfg.calibrate_seconds = value;
            i += 2;
        } else if let Some(found) = subcommand_kind(flag) {
            if kind == CommandKind::Run {
                kind = found;
            }
            i += 1;
        } else {
            return Err(format!("unknown argument: {}", flag));
        }
    }
    if kind == CommandKind::RunText && cfg.run_text.is_empty() {
        return Err("run requires a phrase, e.g. kestrel run \"open terminal\"".to_string());
    }
    if kind == CommandKind::Transcribe && cfg.run_text.is_empty() {
        return Err(
            "transcribe requires a WAV file, e.g. kestrel transcribe sample.wav".to_string(),
        );
    }
    Ok(ParsedCommand { kind, config: cfg })
}
