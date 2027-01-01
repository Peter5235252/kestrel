use kestrel::bpe::{ensure_bpe_vocab, parse_bpe_model};
use kestrel::config::*;
use kestrel::control::*;
use kestrel::diagnostics::suggest_energy_gate;
use kestrel::gate::*;
use kestrel::hex::*;
use kestrel::launcher::*;
use kestrel::notify::*;
use kestrel::opencode::*;
use kestrel::planner::*;
use kestrel::providers::*;
use kestrel::skills::*;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn tmp_path(name: &str) -> String {
    let mut p = std::env::temp_dir();
    p.push(format!("kestrel-test-{}-{}", name, std::process::id()));
    p.to_string_lossy().to_string()
}

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn parse_ok(list: &[&str]) -> ParsedCommand {
    match parse_args(&args(list)) {
        Ok(c) => c,
        Err(e) => panic!("parse_args failed: {}", e),
    }
}

fn spec_ok(cfg: &Config) -> ProviderSpec {
    resolve_provider(cfg).expect("provider should resolve")
}

#[test]
fn config_defaults() {
    let cmd = parse_ok(&["--no-config"]);
    assert_eq!(cmd.kind, CommandKind::Run);
    let cfg = cmd.config;
    assert_eq!(cfg.energy_gate, 0.003);
    assert_eq!(cfg.cooldown_ns, 3_000_000_000);
    assert_eq!(cfg.device, None);
    assert_eq!(cfg.terminal, None);
    assert_eq!(cfg.wav, "");
    assert!(!cfg.dry_run);
    assert_eq!(cfg.wake_phrase, "Hey Kestrel");
    assert_eq!(cfg.run_text, "");
    assert_eq!(cfg.planner_command, "");
    assert!(!cfg.planner_screen_context);
    assert!(!cfg.planner_allow_shell);
}

#[test]
fn config_overrides() {
    let cmd = parse_ok(&[
        "--no-config",
        "--device",
        "USB Mic",
        "--terminal",
        "alacritty",
        "--energy-gate",
        "0.01",
        "--cooldown",
        "2.5",
        "--dry-run",
    ]);
    let cfg = cmd.config;
    assert_eq!(cfg.device.as_deref(), Some("USB Mic"));
    assert_eq!(cfg.terminal.as_deref(), Some("alacritty"));
    assert_eq!(cfg.energy_gate, 0.01);
    assert_eq!(cfg.cooldown_ns, 2_500_000_000);
    assert!(cfg.dry_run);
}

#[test]
fn config_terminal_auto() {
    let cmd = parse_ok(&["--no-config", "--terminal", "auto"]);
    assert_eq!(cmd.config.terminal, None);
}

#[test]
fn config_help_version_devices() {
    assert_eq!(parse_ok(&["--no-config", "-h"]).kind, CommandKind::Help);
    assert_eq!(parse_ok(&["--no-config", "--help"]).kind, CommandKind::Help);
    assert_eq!(parse_ok(&["--no-config", "-V"]).kind, CommandKind::Version);
    assert_eq!(parse_ok(&["--no-config", "--version"]).kind, CommandKind::Version);
    assert_eq!(
        parse_ok(&["--no-config", "--list-devices"]).kind,
        CommandKind::ListDevices
    );
}

#[test]
fn config_rejects_invalid() {
    for bad in [
        vec!["--no-config", "--energy-gate", "-1"],
        vec!["--no-config", "--cooldown", "-1"],
        vec!["--no-config", "--device"],
        vec!["--no-config", "--asr-model-dir"],
        vec!["--no-config", "transcribe"],
        vec!["--no-config", "--terminal"],
        vec!["--no-config", "--nope"],
        vec!["--config", "/tmp/opencode/does-not-exist-kestrel.toml"],
        vec!["--no-config", "calibrate", "--seconds", "0"],
        vec!["--no-config", "calibrate", "--seconds", "31"],
    ] {
        assert!(parse_args(&args(&bad)).is_err(), "expected error for {:?}", bad);
    }
}

#[test]
fn config_text_keys() {
    let mut cfg = default_config();
    let text = "# comment\nasr_model_dir = \"/models/asr\"\ndevice = \"USB\"\nterminal = \"auto\"\nenergy_gate = 0.0045\ncooldown = 2.5\nwake_phrase = \"Hey Kestrel\"\nwake_aliases = \"Kestrel, Castrel\"\nyield_to_hex = false\ndry_run = true\n";
    apply_config_text(&mut cfg, text).expect("config should apply");
    assert_eq!(cfg.asr_model_dir, "/models/asr");
    assert_eq!(cfg.device.as_deref(), Some("USB"));
    assert_eq!(cfg.terminal, None);
    assert_eq!(cfg.energy_gate, 0.0045);
    assert_eq!(cfg.cooldown_ns, 2_500_000_000);
    assert!(!cfg.yield_to_hex);
    assert!(cfg.dry_run);
    assert_eq!(cfg.wake_phrase, "Hey Kestrel");
    assert_eq!(cfg.wake_aliases, "Kestrel, Castrel");
}

#[test]
fn config_string_parsing() {
    assert_eq!(parse_config_string("\"/tmp/a b\" # note").unwrap(), "/tmp/a b");
    assert_eq!(parse_config_string("\"a\\\"b\\n\"").unwrap(), "a\"b\n");
    assert_eq!(parse_config_string("auto # default").unwrap(), "auto");
    assert!(parse_config_string("\"unterminated").is_err());
}

#[test]
fn config_rejects_unknown() {
    let mut cfg = default_config();
    for text in ["nope = 1", "not a key value pair", "[section]", "yield_to_hex = maybe"] {
        assert!(apply_config_text(&mut cfg, text).is_err(), "expected error for {}", text);
    }
}

#[test]
fn config_subcommands_and_flags() {
    assert_eq!(parse_ok(&["--no-config", "pause"]).kind, CommandKind::Pause);
    assert_eq!(parse_ok(&["--no-config", "resume"]).kind, CommandKind::Resume);
    assert_eq!(parse_ok(&["--no-config", "status"]).kind, CommandKind::Status);
    assert_eq!(parse_ok(&["--no-config", "doctor"]).kind, CommandKind::Doctor);
    let cal = parse_ok(&["--no-config", "calibrate", "--seconds", "5"]);
    assert_eq!(cal.kind, CommandKind::Calibrate);
    assert_eq!(cal.config.calibrate_seconds, 5);
    assert_eq!(parse_ok(&["--no-config", "--doctor"]).kind, CommandKind::Doctor);
    assert_eq!(parse_ok(&["--no-config", "status", "--status"]).kind, CommandKind::Status);
    assert_eq!(parse_ok(&["--no-config", "skills"]).kind, CommandKind::ListSkills);
    assert_eq!(parse_ok(&["--no-config", "--list-skills"]).kind, CommandKind::ListSkills);
    assert_eq!(
        parse_ok(&["--no-config", "screen-context"]).kind,
        CommandKind::ScreenContext
    );
    assert_eq!(
        parse_ok(&["--no-config", "--screen-context"]).kind,
        CommandKind::ScreenContext
    );
    let run_cmd = parse_ok(&["--no-config", "run", "open terminal", "--dry-run"]);
    assert_eq!(run_cmd.kind, CommandKind::RunText);
    assert_eq!(run_cmd.config.run_text, "open terminal");
    assert!(run_cmd.config.dry_run);
    assert!(parse_args(&args(&["--no-config", "run"])).is_err());
    let tr = parse_ok(&["--no-config", "transcribe", "sample.wav"]);
    assert_eq!(tr.kind, CommandKind::Transcribe);
    assert_eq!(tr.config.run_text, "sample.wav");
    let planned = parse_ok(&[
        "--no-config",
        "--planner-command",
        "my-planner",
        "--planner-screen-context",
        "--planner-allow-shell",
        "run",
        "do it",
    ]);
    assert_eq!(planned.config.planner_command, "my-planner");
    assert!(planned.config.planner_screen_context);
    assert!(planned.config.planner_allow_shell);
}

#[test]
fn config_file_cli_wins() {
    let path = tmp_path("config.toml");
    fs::write(&path, "cooldown = 7\ndevice = \"Config Mic\"\n").unwrap();
    let cmd = parse_ok(&["--config", &path, "doctor"]);
    assert_eq!(cmd.kind, CommandKind::Doctor);
    assert_eq!(cmd.config.device.as_deref(), Some("Config Mic"));
    assert_eq!(cmd.config.cooldown_ns, 7_000_000_000);
    assert_eq!(cmd.config.config_path, path);
    let _ = fs::remove_file(path);
}

#[test]
fn config_ignores_skills_section() {
    let mut cfg = default_config();
    let text = "energy_gate = 0.004\n\n[[skills]]\nname = \"notes\"\nphrase = \"my notes\"\ncommand = \"echo hi\"\nneeds_screen = true\n";
    apply_config_text(&mut cfg, text).unwrap();
}

#[test]
fn config_execute_flag() {
    let parsed = parse_ok(&["--no-config", "--execute", "open terminal"]);
    assert_eq!(parsed.kind, CommandKind::Execute);
    assert_eq!(parsed.config.run_text, "open terminal");
    assert!(parse_args(&args(&["--no-config", "--execute"])).is_err());
}

#[test]
fn skills_normalize_and_wake() {
    assert_eq!(normalize_words("Hey, Kestrel!"), "hey kestrel");
    assert_eq!(normalize_words("what's on my screen?"), "whats on my screen");
    assert!(text_contains_phrase("Hey Kestrel open terminal", "hey kestrel"));
    assert!(text_contains_phrase("please open terminal now", "open terminal"));
    assert!(!text_contains_phrase("block the door", "lock"));
    assert_eq!(
        strip_leading_phrase("Hey Kestrel, open terminal", "Hey Kestrel"),
        "open terminal"
    );
    assert_eq!(
        strip_leading_phrase("open terminal", "Hey Kestrel"),
        "open terminal"
    );
}

#[test]
fn skills_builtin() {
    let skills = builtin_skills().unwrap();
    assert!(skills.len() > 35);
    let terminal = find_skill_by_phrase(&skills, "open terminal").unwrap();
    assert_eq!(skills[terminal].action, SkillAction::Terminal);
    let screen = find_skill_by_phrase(&skills, "what's on my screen").unwrap();
    assert_eq!(skills[screen].action, SkillAction::ScreenContext);
    let next_window = find_skill_by_phrase(&skills, "next window").unwrap();
    assert_eq!(skills[next_window].action, SkillAction::WindowNext);
    let close_window = find_skill_by_phrase(&skills, "close window").unwrap();
    assert_eq!(skills[close_window].action, SkillAction::WindowClose);
    let cancel = find_skill_by_phrase(&skills, "never mind").unwrap();
    assert_eq!(skills[cancel].action, SkillAction::Cancel);
    assert_eq!(find_skill_by_phrase(&skills, "nonexistent skill"), None);
}

#[test]
fn skills_in_transcripts() {
    let skills = builtin_skills().unwrap();
    let terminal = find_skill_in_text(&skills, "Hey Kestrel, open terminal please").unwrap();
    assert_eq!(skills[terminal].action, SkillAction::Terminal);
    let context = find_skill_in_text(&skills, "what's on my screen").unwrap();
    assert_eq!(skills[context].action, SkillAction::ScreenContext);
    assert_eq!(find_skill_in_text(&skills, "do something completely unknown"), None);
}

#[test]
fn skills_custom_ok() {
    let base = tmp_path("skills-ok");
    let config_path = format!("{}/config.toml", base);
    fs::create_dir_all(&base).unwrap();
    let text = "threshold = 0.20\n\n[[skills]]\nname = \"notes\"\nphrase = \"my notes\"\ncommand = \"echo hi\"\n\n[[skills]]\nname = \"lookup\"\nphrase = \"lookup stuff\"\ncommand = \"read \\\"$$KESTREL_SCREEN_TEXT\\\"\"\nneeds_screen = true\n";
    fs::write(&config_path, text).unwrap();
    let skills = load_skills(&config_path).unwrap();
    let notes = find_skill_by_phrase(&skills, "my notes").unwrap();
    assert_eq!(skills[notes].action, SkillAction::Shell);
    assert_eq!(skills[notes].command, "echo hi");
    assert!(!skills[notes].needs_screen);
    let lookup = find_skill_in_text(&skills, "please lookup stuff").unwrap();
    assert_eq!(skills[lookup].action, SkillAction::Shell);
    assert!(skills[lookup].needs_screen);
    assert!(skills[lookup].command.contains("KESTREL_SCREEN_TEXT"));
    let _ = fs::remove_dir_all(base);
}

#[test]
fn skills_custom_errors() {
    let base = tmp_path("skills-bad");
    let config_path = format!("{}/config.toml", base);
    fs::create_dir_all(&base).unwrap();
    fs::write(&config_path, "[[skills]]\nphrase = \"open terminal\"\ncommand = \"echo\"\n").unwrap();
    assert!(load_skills(&config_path).is_err());
    fs::write(&config_path, "[[skills]]\nphrase = \"my notes\"\n").unwrap();
    assert!(load_custom_skill_defs(&config_path).is_err());
    fs::write(
        &config_path,
        "[[skills]]\nphrase = \"my notes\"\ncommand = \"echo\"\nother = 1\n",
    )
    .unwrap();
    assert!(load_custom_skill_defs(&config_path).is_err());
    fs::write(
        &config_path,
        "[[skills]]\nphrase = \"my notes\"\ncommand = \"echo\"\nneeds_screen = maybe\n",
    )
    .unwrap();
    assert!(load_custom_skill_defs(&config_path).is_err());
    let _ = fs::remove_dir_all(base);
}

#[test]
fn skills_wake_fuzzy() {
    assert_eq!(
        wake_remainder("Hey Kestrel open terminal", "Hey Kestrel").as_deref(),
        Some("open terminal")
    );
    assert_eq!(
        wake_remainder("hey, kestral, open terminal", "Hey Kestrel").as_deref(),
        Some("open terminal")
    );
    assert_eq!(
        wake_remainder("hey kestrels", "Hey Kestrel").as_deref(),
        Some("")
    );
    assert_eq!(wake_remainder("Hey Kestrel", "Hey Kestrel").as_deref(), Some(""));
    assert_eq!(
        wake_remainder("He castru open terminal", "Hey Kestrel").as_deref(),
        Some("open terminal")
    );
    assert_eq!(
        wake_remainder("Hey Castro open terminal", "Hey Kestrel").as_deref(),
        Some("open terminal")
    );
    assert_eq!(wake_remainder("he castrel", "Hey Kestrel").as_deref(), Some(""));
    assert_eq!(wake_remainder("hey cas", "Hey Kestrel").as_deref(), Some(""));
    assert_eq!(wake_remainder("hey cassie", "Hey Kestrel").as_deref(), Some(""));
    assert_eq!(wake_remainder("hey can you open terminal", "Hey Kestrel"), None);
    assert_eq!(wake_remainder("hello there", "Hey Kestrel"), None);
    assert_eq!(
        wake_remainder_any("Kestrel open browser", "Hey Kestrel", "Kestrel").as_deref(),
        Some("open browser")
    );
    assert_eq!(
        wake_remainder_any("hey castrel open browser", "Hey Kestrel", "Kestrel, Castrel").as_deref(),
        Some("open browser")
    );
    assert!(text_contains_wake(
        "so hey kestrel what time is it",
        "Hey Kestrel",
        "Kestrel"
    ));
    let aliases = wake_phrases("Hey Kestrel", "Kestrel, hey kestrel, , ");
    assert_eq!(aliases.len(), 2);
    assert_eq!(
        wake_hotword_text("Hey Kestrel", "Kestrel, castrel"),
        "hey kestrel\nkestrel\ncastrel\n"
    );
}

#[test]
fn skills_leading_only() {
    let skills = builtin_skills().unwrap();
    let terminal = find_leading_skill(&skills, "open terminal").unwrap();
    assert_eq!(skills[terminal].action, SkillAction::Terminal);
    let longer = find_leading_skill(&skills, "open terminal please").unwrap();
    assert_eq!(skills[longer].action, SkillAction::Terminal);
    assert_eq!(find_leading_skill(&skills, "what is my browser"), None);
    assert_eq!(find_leading_skill(&skills, "please open terminal"), None);
    assert_eq!(find_leading_skill(&skills, "how do I mute this"), None);
    let pause = find_leading_skill(&skills, "pause the music").unwrap();
    assert_eq!(skills[pause].action, SkillAction::MediaPlayPause);
}

#[test]
fn planner_parse_actions() {
    let notify = parse_plan("{\"action\":\"notify\",\"text\":\"Hello\"}").unwrap();
    assert_eq!(notify.action, PlanAction::Notify);
    assert_eq!(notify.text, "Hello");
    let skill = parse_plan("{\"action\":\"skill\",\"phrase\":\"open terminal\"}").unwrap();
    assert_eq!(skill.action, PlanAction::Skill);
    assert_eq!(skill.phrase, "open terminal");
    let focus = parse_plan("{\"action\":\"focus_window\",\"query\":\"Firefox\"}").unwrap();
    assert_eq!(focus.action, PlanAction::FocusWindow);
    assert_eq!(focus.query, "Firefox");
    assert_eq!(
        parse_plan("{\"action\":\"window\",\"operation\":\"next\"}").unwrap().action,
        PlanAction::WindowNext
    );
    assert_eq!(
        parse_plan("{\"action\":\"window\",\"operation\":\"previous\"}").unwrap().action,
        PlanAction::WindowPrevious
    );
    assert_eq!(
        parse_plan("{\"action\":\"window\",\"operation\":\"close\"}").unwrap().action,
        PlanAction::WindowClose
    );
    let typed = parse_plan("{\"action\":\"type\",\"text\":\"hello world\"}").unwrap();
    assert_eq!(typed.action, PlanAction::TypeText);
    assert_eq!(typed.text, "hello world");
    let opened = parse_plan("{\"action\":\"open\",\"target\":\"https://example.com\"}").unwrap();
    assert_eq!(opened.action, PlanAction::Open);
    assert_eq!(opened.target, "https://example.com");
    let shell = parse_plan("{\"action\":\"shell\",\"command\":\"echo hi\"}").unwrap();
    assert_eq!(shell.action, PlanAction::Shell);
    assert_eq!(shell.command, "echo hi");
    let none = parse_plan("{\"action\":\"none\",\"text\":\"nothing\"}").unwrap();
    assert_eq!(none.action, PlanAction::None);
}

#[test]
fn planner_parse_invalid() {
    for bad in [
        "not json",
        "[1,2]",
        "{\"text\":\"missing action\"}",
        "{\"action\":\"unknown\"}",
        "{\"action\":\"skill\"}",
        "{\"action\":\"focus_window\"}",
        "{\"action\":\"window\",\"operation\":\"explode\"}",
        "{\"action\":\"notify\",\"text\":42}",
    ] {
        assert!(parse_plan(bad).is_err(), "expected err for {}", bad);
    }
}

#[test]
fn planner_extract_prefix() {
    assert_eq!(extract_after_prefix("focus Firefox", "focus").as_deref(), Some("Firefox"));
    assert_eq!(
        extract_after_prefix("switch to my terminal", "switch to").as_deref(),
        Some("my terminal")
    );
    assert_eq!(extract_after_prefix("go to Files", "go to").as_deref(), Some("Files"));
    assert_eq!(
        extract_after_prefix("type hello world", "type").as_deref(),
        Some("hello world")
    );
    assert_eq!(extract_after_prefix("focus", "focus"), None);
    assert_eq!(extract_after_prefix("different words", "focus"), None);
}

#[test]
fn planner_invokes_command() {
    let mut cfg = default_config();
    cfg.planner_command = "printf '{\"action\":\"notify\",\"text\":\"ok\"}'".to_string();
    let output = invoke_planner(&cfg, "test transcript", "", "", "").unwrap();
    assert!(output.contains("ok"));
}

#[test]
fn planner_parses_folder_apps() {
    let created = parse_create_folder_request("create folder notes in documents").unwrap();
    assert_eq!(created.name, "notes");
    assert_eq!(created.place, "documents");
    let made = parse_create_folder_request("make a folder called research and development in documents").unwrap();
    assert_eq!(made.name, "research and development");
    assert_eq!(made.place, "documents");
    let simple = parse_create_folder_request("create folder scratch").unwrap();
    assert_eq!(simple.name, "scratch");
    assert_eq!(simple.place, "");
    assert!(parse_create_folder_request("open folder notes").is_none());
    assert_eq!(parse_open_folder_request("open the downloads folder").as_deref(), Some("downloads"));
    assert_eq!(parse_open_folder_request("open folder ~/Projects").as_deref(), Some("~/Projects"));
    assert_eq!(parse_open_folder_request("open the folder notes").as_deref(), Some("notes"));
    assert_eq!(parse_open_folder_request("open folder").as_deref(), Some(""));
    assert_eq!(parse_open_folder_request("open firefox"), None);
    assert_eq!(parse_app_request("open app firefox").as_deref(), Some("firefox"));
    assert_eq!(parse_app_request("launch spotify").as_deref(), Some("spotify"));
    assert_eq!(parse_app_request("open folder notes"), None);
}

#[test]
fn planner_chain_split() {
    let skills = builtin_skills().unwrap();
    let chain = split_command_chain(&skills, "open terminal and take a screenshot");
    assert_eq!(chain.len(), 2);
    assert_eq!(chain[0], "open terminal");
    assert_eq!(chain[1], "take a screenshot");
    let folder_chain = split_command_chain(
        &skills,
        "create folder notes in documents and open folder documents",
    );
    assert_eq!(folder_chain.len(), 2);
    assert_eq!(folder_chain[0], "create folder notes in documents");
    assert_eq!(folder_chain[1], "open folder documents");
    let and_folder = split_command_chain(&skills, "create folder research and development");
    assert_eq!(and_folder.len(), 1);
    assert_eq!(and_folder[0], "create folder research and development");
    let single = split_command_chain(&skills, "open terminal");
    assert_eq!(single.len(), 1);
}

#[test]
fn providers_normalize() {
    assert_eq!(normalize_provider_name("OpenAI"), "openai");
    assert_eq!(normalize_provider_name("claude"), "anthropic");
    assert_eq!(normalize_provider_name("google"), "gemini");
    assert_eq!(normalize_provider_name("openai-compatible"), "openai_compatible");
    assert_eq!(normalize_provider_name("llama.cpp"), "llamacpp");
    assert_eq!(normalize_provider_name("local"), "ollama");
    assert_eq!(normalize_provider_name("off"), "none");
}

#[test]
fn providers_defaults() {
    let mut cfg = default_config();
    let none_spec = spec_ok(&cfg);
    assert_eq!(none_spec.protocol, ProviderProtocol::None);
    cfg.model_provider = "openai".to_string();
    let openai = spec_ok(&cfg);
    assert_eq!(openai.model, "gpt-6.2-sol");
    assert_eq!(openai.base_url, "https://api.openai.com/v1");
    assert_eq!(openai.key_env, "OPENAI_API_KEY");
    assert_eq!(
        endpoint_for(&openai),
        "https://api.openai.com/v1/chat/completions"
    );
    cfg.model_provider = "anthropic".to_string();
    let anthropic = spec_ok(&cfg);
    assert_eq!(anthropic.model, "claude-sonnet-5-6");
    assert_eq!(endpoint_for(&anthropic), "https://api.anthropic.com/v1/messages");
    cfg.model_provider = "gemini".to_string();
    let gemini = spec_ok(&cfg);
    assert_eq!(gemini.model, "gemini-4-hydrogen");
    assert!(endpoint_for(&gemini).ends_with("/v1beta/models/gemini-4-hydrogen:generateContent"));
    cfg.model_provider = "deepseek".to_string();
    let deepseek = spec_ok(&cfg);
    assert_eq!(deepseek.model, "deepseek-flash");
    assert_eq!(deepseek.base_url, "https://api.deepseek.com");
    cfg.model_provider = "ollama".to_string();
    let ollama = spec_ok(&cfg);
    assert!(ollama.local);
    assert_eq!(ollama.model, "qwen3:8b");
    assert!(!ollama.requires_key);
    cfg.model_provider = "openai".to_string();
    cfg.model_name = "custom-model".to_string();
    cfg.model_base_url = "http://localhost:9999/v1".to_string();
    cfg.model_api_key_env = "MY_CUSTOM_KEY".to_string();
    let custom = spec_ok(&cfg);
    assert_eq!(custom.model, "custom-model");
    assert_eq!(custom.base_url, "http://localhost:9999/v1");
    assert_eq!(custom.key_env, "MY_CUSTOM_KEY");
}

#[test]
fn providers_json_extract() {
    assert_eq!(json_escape("a\"b\\c\nd"), "a\\\"b\\\\c\\nd");
    let text = "Here is the plan:\n```json\n{\"action\":\"notify\",\"text\":\"hi\"}\n```\n";
    let obj = extract_json_object(text);
    assert_eq!(obj, "{\"action\":\"notify\",\"text\":\"hi\"}");
    let plan = parse_plan(&obj).unwrap();
    assert_eq!(plan.action, PlanAction::Notify);
    assert_eq!(extract_json_object("no json here"), "no json here");
}

#[test]
fn providers_parse_responses() {
    let openai = "{\"choices\":[{\"message\":{\"content\":\"{\\\"action\\\":\\\"notify\\\",\\\"text\\\":\\\"openai ok\\\"}\"}}]}";
    assert_eq!(
        parse_provider_response(ProviderProtocol::OpenAiChat, openai).unwrap(),
        "{\"action\":\"notify\",\"text\":\"openai ok\"}"
    );
    let anthropic = "{\"content\":[{\"type\":\"text\",\"text\":\"{\\\"action\\\":\\\"notify\\\",\\\"text\\\":\\\"claude ok\\\"}\"}]}";
    assert_eq!(
        parse_provider_response(ProviderProtocol::Anthropic, anthropic).unwrap(),
        "{\"action\":\"notify\",\"text\":\"claude ok\"}"
    );
    let gemini = "{\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"{\\\"action\\\":\\\"notify\\\",\\\"text\\\":\\\"gemini ok\\\"}\"}]}}]}";
    assert_eq!(
        parse_provider_response(ProviderProtocol::Gemini, gemini).unwrap(),
        "{\"action\":\"notify\",\"text\":\"gemini ok\"}"
    );
    assert!(parse_provider_response(ProviderProtocol::OpenAiChat, "not json").is_err());
}

fn continue_run() -> RunCommand {
    RunCommand {
        program: "opencode".to_string(),
        args: vec!["--continue".to_string()],
    }
}

#[test]
fn launcher_commands() {
    assert_eq!(run_command_for(LaunchMode::Mini).shell_line(), "opencode mini");
    assert_eq!(
        run_command_for(LaunchMode::ChatGpt).shell_line(),
        "firefox --new-tab https://chatgpt.com"
    );
    assert_eq!(
        run_command_for(LaunchMode::Claude).shell_line(),
        "firefox --new-tab https://claude.ai"
    );
    assert_eq!(browser_url(LaunchMode::ChatGpt).as_deref(), Some("https://chatgpt.com"));
    assert_eq!(browser_url(LaunchMode::Claude).as_deref(), Some("https://claude.ai"));
    assert_eq!(browser_url(LaunchMode::New), None);
}

#[test]
fn launcher_aliases() {
    let kitty = definition_for_alias("xterm-kitty").unwrap();
    assert_eq!(kitty.command, "kitty");
    let wez = definition_for_alias("WezTerm").unwrap();
    assert_eq!(wez.command, "wezterm");
    let gnome = definition_for_alias("org.gnome.Terminal").unwrap();
    assert_eq!(gnome.command, "gnome-terminal");
    assert!(definition_for_alias("vscode").is_none());
}

fn assert_args(got: &[String], want: &[&str]) {
    assert_eq!(got.len(), want.len(), "got {:?} want {:?}", got, want);
    for (g, w) in got.iter().zip(want) {
        assert_eq!(g, w);
    }
}

#[test]
fn launcher_terminal_args() {
    assert_args(
        &terminal_args(TerminalKind::Kitty, "OpenCode", "/home/tester", continue_run()),
        &[
            "--detach",
            "--title",
            "OpenCode",
            "--directory",
            "/home/tester",
            "opencode",
            "--continue",
        ],
    );
    assert_args(
        &terminal_args(TerminalKind::Ghostty, "OpenCode", "/home/tester", continue_run()),
        &[
            "--title=OpenCode",
            "--working-directory=/home/tester",
            "-e",
            "opencode",
            "--continue",
        ],
    );
    assert_args(
        &terminal_args(TerminalKind::Alacritty, "OpenCode", "/home/tester", continue_run()),
        &[
            "--working-directory",
            "/home/tester",
            "--title",
            "OpenCode",
            "-e",
            "opencode",
            "--continue",
        ],
    );
    assert_args(
        &terminal_args(TerminalKind::Konsole, "OpenCode", "/home/tester", continue_run()),
        &[
            "--separate",
            "--workdir",
            "/home/tester",
            "--title",
            "OpenCode",
            "-e",
            "opencode",
            "--continue",
        ],
    );
    assert_args(
        &terminal_args(TerminalKind::Gnome, "OpenCode", "/home/tester", continue_run()),
        &[
            "--window",
            "--title=OpenCode",
            "--working-directory=/home/tester",
            "--",
            "opencode",
            "--continue",
        ],
    );
    assert_args(
        &terminal_args(TerminalKind::WezTerm, "OpenCode", "/home/tester", continue_run()),
        &["start", "--cwd", "/home/tester", "--", "opencode", "--continue"],
    );
}

#[test]
fn launcher_quotes_tilix() {
    let run = RunCommand {
        program: "opencode".to_string(),
        args: vec!["--title".to_string(), "two words".to_string()],
    };
    assert_eq!(run.shell_line(), "opencode --title 'two words'");
    assert_eq!(shell_quote("it's"), "'it'\\''s'");
    let tar = terminal_args(TerminalKind::Tilix, "OpenCode", "/home/tester", run);
    assert_eq!(tar[0], "--title=OpenCode");
    assert_eq!(tar[1], "--working-directory=/home/tester");
    assert_eq!(tar[2], "-e");
    assert_eq!(tar[3], "opencode --title 'two words'");
}

#[test]
fn launcher_shell_mode() {
    let run = run_command_for(LaunchMode::Shell);
    assert!(!run.program.is_empty());
    assert!(run.args.is_empty());
    assert_eq!(title(LaunchMode::Shell), "Terminal");
    assert!(launch_action(LaunchMode::Shell).contains("terminal"));
}

#[test]
fn hex_parses_idle() {
    let json = r#"{"version":6,"status":"status","listener":{"running":true,"status":"Listening"},"capture":{"state":"idle","recording":null,"pending_jobs":0},"meeting":{"state":"idle"}}"#;
    let status = parse_hex_status(json).unwrap();
    assert!(status.running);
    assert_eq!(status.listener_status, "Listening");
    assert_eq!(status.capture_state, "idle");
    assert!(status.capture_recording.is_none());
    assert!(!status.is_recording());
}

#[test]
fn hex_detects_recording() {
    let dictating = r#"{"listener":{"running":true,"status":"Listening"},"capture":{"state":"recording","recording":"dictation"}}"#;
    let status = parse_hex_status(dictating).unwrap();
    assert_eq!(status.capture_recording.as_deref(), Some("dictation"));
    assert!(status.is_recording());
    let transcribing = r#"{"listener":{"running":true,"status":"Listening"},"capture":{"state":"transcribing","recording":null}}"#;
    assert!(parse_hex_status(transcribing).unwrap().is_recording());
    let idle_recording = r#"{"capture":{"state":"idle","recording":"service"}}"#;
    assert!(parse_hex_status(idle_recording).unwrap().is_recording());
}

#[test]
fn hex_rejects_malformed() {
    assert!(parse_hex_status("not json").is_none());
    assert!(parse_hex_status("[1,2]").is_none());
    assert!(parse_hex_status(r#"{"capture":{"state":42}}"#).is_none());
}

#[test]
fn notify_listening() {
    let body = listening_body(3);
    assert!(body.contains("I'm listening... 3"));
    assert!(body.contains("dictate"));
    assert!(body.contains("open terminal"));
    assert!(body.contains("what's on my screen"));
    let args = listening_args(3, "42");
    assert!(args.contains(&"--replace-id".to_string()));
    assert!(args.contains(&"42".to_string()));
    assert!(args.contains(&"Kestrel".to_string()));
    let first = listening_args(3, "");
    assert!(!first.contains(&"--replace-id".to_string()));
}

#[test]
fn hud_transcript() {
    assert_eq!(listening_body_for(4, ""), listening_body(4));
    let body = listening_body_for(4, "open terminal");
    assert!(body.contains("Listening... 4"));
    assert!(body.contains("open terminal"));
    let args = listening_args_with_transcript(3, "42", "what is on my screen");
    assert!(args.contains(&"--replace-id".to_string()));
    assert!(args.contains(&"42".to_string()));
    assert!(args.last().unwrap().contains("what is on my screen"));
}

#[test]
fn opencode_parses_sessions() {
    let response = r#"{"data":{"ses_a":{"type":"running"},"ses_b":{"type":"running"}}}"#;
    let mut sessions = parse_active_sessions(response).unwrap();
    sessions.sort();
    assert_eq!(sessions.len(), 2);
    assert_eq!(sessions[0], "ses_a");
    assert_eq!(sessions[1], "ses_b");
    assert_eq!(parse_active_sessions(r#"{"data":{}}"#).unwrap().len(), 0);
}

#[test]
fn opencode_rejects_invalid() {
    assert!(parse_active_sessions(r#"{"oops":true}"#).is_err());
    assert!(parse_active_sessions("not json").is_err());
    assert!(parse_active_sessions(r#"{"data":null}"#).is_err());
}

#[test]
fn opencode_interrupted() {
    assert!(parse_interrupted(r#"{"interrupted":true}"#));
    assert!(!parse_interrupted(r#"{"interrupted":false}"#));
    assert!(!parse_interrupted("not json"));
    assert!(!parse_interrupted(r#"{"other":1}"#));
}

#[test]
fn control_parses() {
    assert_eq!(parse_mode("paused\n"), ControlMode::Paused);
    assert_eq!(parse_mode("running\n"), ControlMode::Running);
    assert_eq!(parse_mode("anything else"), ControlMode::Running);
    assert_eq!(parse_pid(" 12345\n"), Some(12345));
    assert_eq!(parse_pid(""), None);
    assert_eq!(parse_pid("abc"), None);
    assert_eq!(parse_pid("0"), None);
}

#[test]
fn control_status_lines() {
    assert_eq!(status_line(DaemonState::NotRunning), "kestrel is not running");
    assert_eq!(
        status_line(DaemonState::Running { pid: 42 }),
        "kestrel is running (pid 42)"
    );
    assert_eq!(
        status_line(DaemonState::Paused { pid: 7 }),
        "kestrel is paused (pid 7)"
    );
}

#[test]
fn control_files() {
    let dir = tmp_path("control");
    write_pid_in(&dir).unwrap();
    write_state_in(&dir, ControlMode::Running).unwrap();
    assert!(matches!(daemon_state_in(&dir), DaemonState::Running { .. }));
    write_state_in(&dir, ControlMode::Paused).unwrap();
    assert!(matches!(daemon_state_in(&dir), DaemonState::Paused { .. }));
    let missing = tmp_path("missing-control");
    assert_eq!(daemon_state_in(&missing), DaemonState::NotRunning);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn diagnostics_gate_suggestion() {
    assert_eq!(suggest_energy_gate(0.0), 0.001);
    assert_eq!(suggest_energy_gate(0.002), 0.005);
    assert_eq!(suggest_energy_gate(0.5), 0.05);
}

#[test]
fn gate_quiet_skip() {
    let mut gate = WakeGate::new(16000, 0.01);
    let zeros = [0.0f32; 1600];
    let (action, _) = gate.filter(&zeros);
    assert_eq!(action, GateAction::Skip);
}

#[test]
fn gate_preroll() {
    let mut gate = WakeGate::new(16000, 0.01);
    let zeros = [0.0f32; 1600];
    let (first, _) = gate.filter(&zeros);
    assert_eq!(first, GateAction::Skip);
    let loud = [0.5f32; 1600];
    let (action, audio) = gate.filter(&loud);
    assert_eq!(action, GateAction::Feed);
    assert_eq!(audio.len(), 3200);
    assert_eq!(audio[0], 0.0);
    assert_eq!(audio[3199], 0.5);
}

#[test]
fn gate_deactivates() {
    let mut gate = WakeGate::new(16000, 0.01);
    let zeros = [0.0f32; 1600];
    let loud = [0.5f32; 1600];
    assert_eq!(gate.filter(&loud).0, GateAction::Feed);
    for _ in 0..9 {
        assert_eq!(gate.filter(&zeros).0, GateAction::Feed);
    }
    assert_eq!(gate.filter(&zeros).0, GateAction::Deactivate);
    assert_eq!(gate.filter(&zeros).0, GateAction::Skip);
}

#[test]
fn gate_zero_threshold() {
    let mut gate = WakeGate::new(16000, 0.0);
    assert_eq!(gate.filter(&[0.0f32; 1600]).0, GateAction::Feed);
}

#[test]
fn gate_pending_history() {
    let mut history: Vec<f32> = Vec::new();
    push_pending_history(&mut history, &[1.0, 2.0, 3.0, 4.0], 2);
    assert_eq!(history.len(), 4);
    push_pending_history(&mut history, &[5.0, 6.0, 7.0, 8.0], 2);
    assert_eq!(history.len(), 4);
    assert_eq!(history[0], 5.0);
    assert_eq!(history[3], 8.0);
}

#[test]
fn gate_rms() {
    assert_eq!(audio_rms(&[0.0f32; 1600]), 0.0);
    let rms = audio_rms(&[0.5f32; 1600]);
    assert!(rms > 0.49 && rms < 0.51);
}

#[test]
fn gate_adaptive_noise() {
    let mut gate = WakeGate::new(16000, 0.003);
    let noise = [0.004f32; 1600];
    for _ in 0..40 {
        let _ = gate.filter(&noise);
    }
    assert!(gate.effective_threshold() > 0.004);
    assert!(gate.noise_floor > 0.001);
    assert_eq!(gate.filter(&noise).0, GateAction::Skip);
}

#[test]
fn gate_returns_to_floor() {
    let mut gate = WakeGate::new(16000, 0.01);
    let loud = [0.5f32; 1600];
    let zeros = [0.0f32; 1600];
    let _ = gate.filter(&loud);
    for _ in 0..20 {
        let _ = gate.filter(&zeros);
    }
    assert_eq!(gate.effective_threshold(), 0.01);
    assert_eq!(gate.filter(&zeros).0, GateAction::Skip);
}

fn bpe_fixture() -> Vec<u8> {
    let mut piece: Vec<u8> = Vec::new();
    piece.push(0x0a);
    piece.push(4);
    piece.extend_from_slice("▁A".as_bytes());
    piece.push(0x15);
    piece.extend_from_slice(&0.5f32.to_le_bytes());
    let mut model: Vec<u8> = Vec::new();
    model.push(0x0a);
    model.push(piece.len() as u8);
    model.extend_from_slice(&piece);
    model
}

#[test]
fn bpe_parses_model() {
    let text = parse_bpe_model(&bpe_fixture()).unwrap();
    assert_eq!(text, "▁A 0.500000\n");
    assert!(parse_bpe_model(&[]).is_err());
}

#[test]
fn bpe_exports_vocab() {
    let dir = tmp_path("bpe");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let model_path = format!("{}/bpe.model", dir);
    fs::write(&model_path, bpe_fixture()).unwrap();
    let vocab_path = ensure_bpe_vocab(&dir).expect("vocab should be exported");
    assert_eq!(vocab_path, format!("{}/bpe.vocab", dir));
    let content = fs::read_to_string(&vocab_path).unwrap();
    assert_eq!(content, "▁A 0.500000\n");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn worker_spawns_detached() {
    let path = tmp_path("worker");
    let _ = fs::remove_file(&path);
    let args = vec!["-c".to_string(), format!("echo worker-ok > {}", path)];
    spawn_worker("/bin/sh", &args, "/tmp").unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline && !std::path::Path::new(&path).exists() {
        std::thread::sleep(Duration::from_millis(10));
    }
    let content = fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(content.trim(), "worker-ok");
    let _ = fs::remove_file(path);
    let _ = PathBuf::new();
}
