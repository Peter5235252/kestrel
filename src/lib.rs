//! Kestrel: fast, local-first voice layer for Linux (safe Rust implementation).

pub mod actions;
pub mod asr;
pub mod audio;
pub mod bpe;
pub mod config;
pub mod control;
pub mod desktop;
pub mod diagnostics;
pub mod executor;
pub mod gate;
pub mod help;
pub mod hex;
pub mod launcher;
pub mod notify;
pub mod opencode;
pub mod planner;
pub mod providers;
pub mod screen;
pub mod skills;
pub mod util;
pub mod wav;

use crate::asr::{Asr, AsrUpdate, AUDIO_CHUNK};
use crate::config::{parse_args, CommandKind, Config, ParsedCommand, USAGE, VERSION};
use crate::executor::{execute_skill, list_skills, HandleOutcome, QUICK_COOLDOWN_NS as _QUICK};
use crate::gate::{GateAction, WakeGate};
use crate::notify::ListeningNotice;
use crate::skills::{
    find_leading_skill, load_skills, wake_hotword_text, wake_remainder_any, Skill, SkillAction,
};
use crate::util::logf;

pub use crate::executor::QUICK_COOLDOWN_NS;
pub const LISTEN_WINDOW_NS: u64 = 5_000_000_000;
pub const AUDIO_CHUNK_SIZE: u64 = AUDIO_CHUNK;

pub struct ListenerState {
    pub active: bool,
    pub until_ns: u64,
    pub notice: ListeningNotice,
}

impl ListenerState {
    pub fn new() -> Self {
        ListenerState {
            active: false,
            until_ns: 0,
            notice: ListeningNotice::new(),
        }
    }

    pub fn finish(&mut self) {
        self.notice.cancel();
        self.active = false;
        self.until_ns = 0;
    }
}

fn command_from_transcript(cfg: &Config, transcript: &str) -> String {
    match wake_remainder_any(transcript, &cfg.wake_phrase, &cfg.wake_aliases) {
        Some(remainder) => remainder,
        None => transcript.trim().to_string(),
    }
}

fn spawn_action_worker(transcript: &str) -> Result<(), String> {
    let program = std::env::current_exe()
        .map_err(|_| "could not locate the kestrel executable".to_string())?;
    let program_str = program.to_string_lossy().to_string();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    args.push("--execute".to_string());
    args.push(transcript.to_string());
    launcher::spawn_worker(&program_str, &args, &launcher::home_dir())
        .map_err(|e| format!("could not start action worker: {}", e))
}

fn dispatch_async(transcript: &str) -> bool {
    match spawn_action_worker(transcript) {
        Ok(()) => {
            logf(&format!("dispatched: {}", transcript));
            true
        }
        Err(e) => {
            logf(&format!("dispatch failed: {}", e));
            notify::send_summary_async("Kestrel", &e, 5000);
            notify::play_cue("error");
            false
        }
    }
}

fn feedback_no_command() {
    notify::send_summary_async(
        "Kestrel",
        "I didn't catch a command. Say the wake phrase and try again.",
        3000,
    );
    notify::play_cue("error");
}

struct Monotonic {
    start: std::time::Instant,
}

impl Monotonic {
    fn new() -> Self {
        Monotonic {
            start: std::time::Instant::now(),
        }
    }
    fn now_ns(&self) -> u64 {
        self.start.elapsed().as_nanos() as u64
    }
}

pub fn run(cfg: &Config) -> Result<(), String> {
    if !cfg.wav.is_empty() {
        return wav::run_wav(cfg);
    }
    if !asr::asr_model_available(&cfg.asr_model_dir) {
        return Err(format!(
            "streaming ASR model not found in {}\nRun install.sh to download the 2026 streaming ASR model.",
            cfg.asr_model_dir
        ));
    }
    let skills = load_skills(&cfg.config_path)?;

    logf(&format!(
        "loading streaming ASR model from {}",
        cfg.asr_model_dir
    ));
    let mut capture = audio::open_capture(cfg.device.as_deref())?;
    let hotwords = wake_hotword_text(&cfg.wake_phrase, &cfg.wake_aliases);
    let mut asr = match Asr::new(&cfg.asr_model_dir, &hotwords) {
        Ok(a) => a,
        Err(e) => {
            drop(capture);
            return Err(e);
        }
    };
    let sample_rate = capture.sample_rate;
    let mut gate = WakeGate::new(sample_rate, cfg.energy_gate);
    let gate_status = if cfg.energy_gate > 0.0 {
        format!("{:.3}", cfg.energy_gate)
    } else {
        "off".to_string()
    };
    logf(&format!(
        "ready | device: {} | input: {} Hz | base gate: {} (adaptive) | {} skill(s) | wake phrase: \"{}\"",
        capture.device_name,
        sample_rate,
        gate_status,
        skills.len(),
        cfg.wake_phrase
    ));

    let runtime = control::runtime_dir();
    if let Err(e) = control::write_pid_in(&runtime) {
        logf(&format!("warning: {}", e));
    }
    if let Err(e) = control::write_state_in(&runtime, control::ControlMode::Running) {
        logf(&format!("warning: {}", e));
    }

    let mut buffer = vec![0.0f32; AUDIO_CHUNK as usize];
    let mut state = ListenerState::new();
    let mut paused = false;
    let mut next_control_ns: u64 = 0;
    let mut transcript = String::new();
    let mut debug_transcript = String::new();
    let mut cooldown_until_ns: u64 = 0;
    let clock = Monotonic::new();

    loop {
        let now = clock.now_ns();
        if now >= next_control_ns {
            next_control_ns = now + 200_000_000;
            reap_detached_children();
            match control::read_state_in(&runtime) {
                control::ControlMode::Paused => {
                    if !paused {
                        paused = true;
                        state.finish();
                        asr.reset();
                        gate.reset();
                        capture.drain();
                        transcript.clear();
                        debug_transcript.clear();
                        cooldown_until_ns = 0;
                        logf("paused; wake-word detection is off");
                    }
                }
                control::ControlMode::Running => {
                    if paused {
                        paused = false;
                        asr.reset();
                        gate.reset();
                        capture.drain();
                        transcript.clear();
                        debug_transcript.clear();
                        logf("resumed; listening again");
                    }
                }
            }
        }
        if paused {
            reap_detached_children();
            std::thread::sleep(std::time::Duration::from_millis(50));
            continue;
        }

        if cooldown_until_ns > 0 {
            if now < cooldown_until_ns {
                let discarded = capture.read(&mut buffer);
                reap_detached_children();
                if discarded == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                continue;
            }
            cooldown_until_ns = 0;
            state.finish();
            asr.reset();
            gate.reset();
            capture.drain();
            transcript.clear();
            debug_transcript.clear();
        }

        let count = capture.read(&mut buffer);
        if count > 0 {
            let chunk = &buffer[..count];
            if state.active {
                let update: AsrUpdate = asr.accept(sample_rate, chunk);
                let changed = !update.text.is_empty() && update.text != transcript;
                if !update.text.is_empty() {
                    transcript = update.text.clone();
                }
                if changed {
                    state.until_ns = now + LISTEN_WINDOW_NS;
                    if cfg.debug && transcript != debug_transcript {
                        debug_transcript = transcript.clone();
                        logf(&format!(
                            "debug: command partial \"{}\"",
                            debug_transcript
                        ));
                    }
                }
                state.notice.update_transcript(&transcript, now);
                let command = command_from_transcript(cfg, &transcript);

                if update.endpoint {
                    if command.is_empty() {
                        logf("wake only; still listening for a command");
                        asr.reset();
                        gate.reset();
                        transcript.clear();
                        debug_transcript.clear();
                        state.until_ns = now + LISTEN_WINDOW_NS;
                        continue;
                    }
                    logf(&format!("transcript: {}", command));
                    let _ = dispatch_async(&command);
                    state.finish();
                    asr.reset();
                    gate.reset();
                    capture.drain();
                    transcript.clear();
                    debug_transcript.clear();
                    cooldown_until_ns = now + cfg.cooldown_ns;
                    continue;
                }
            } else {
                let (action, samples) = gate.filter(chunk);
                match action {
                    GateAction::Skip => {
                        if !transcript.is_empty() {
                            asr.reset();
                            transcript.clear();
                            debug_transcript.clear();
                        }
                    }
                    GateAction::Deactivate => {
                        asr.reset();
                        transcript.clear();
                        debug_transcript.clear();
                    }
                    GateAction::Feed => {
                        let update = asr.accept(sample_rate, &samples);
                        if !update.text.is_empty() {
                            transcript = update.text.clone();
                        }
                        if cfg.debug
                            && !update.text.is_empty()
                            && update.text != debug_transcript
                        {
                            debug_transcript = update.text.clone();
                            logf(&format!("debug: idle partial \"{}\"", debug_transcript));
                        }
                        match wake_remainder_any(&transcript, &cfg.wake_phrase, &cfg.wake_aliases)
                        {
                            Some(remainder) => {
                                if cfg.yield_to_hex && hex::hex_is_recording() {
                                    logf("Hex is recording; ignoring wake phrase");
                                    gate.reset();
                                    asr.reset();
                                    transcript.clear();
                                    debug_transcript.clear();
                                } else {
                                    logf(&format!(
                                        "wake phrase detected | transcript: {}",
                                        transcript
                                    ));
                                    notify::play_cue("wake");
                                    let command = remainder.trim().to_string();
                                    if update.endpoint {
                                        if !command.is_empty() {
                                            logf(&format!("transcript: {}", command));
                                            let _ = dispatch_async(&command);
                                            asr.reset();
                                            gate.reset();
                                            capture.drain();
                                            transcript.clear();
                                            debug_transcript.clear();
                                            cooldown_until_ns = now + cfg.cooldown_ns;
                                            continue;
                                        }
                                        logf("wake only; still listening for a command");
                                        state.active = true;
                                        state.until_ns = now + LISTEN_WINDOW_NS;
                                        state.notice = ListeningNotice::start(5);
                                        asr.reset();
                                        gate.reset();
                                        transcript.clear();
                                        debug_transcript.clear();
                                        continue;
                                    }
                                    state.active = true;
                                    state.until_ns = now + LISTEN_WINDOW_NS;
                                    state.notice = ListeningNotice::start(5);
                                    if !command.is_empty() {
                                        state.notice.update_transcript(&transcript, now);
                                    }
                                    gate.reset();
                                }
                            }
                            None => {
                                if update.endpoint {
                                    asr.reset();
                                    transcript.clear();
                                    debug_transcript.clear();
                                    gate.reset();
                                }
                            }
                        }
                    }
                }
            }
        }

        state.notice.tick(now);

        if state.active && now >= state.until_ns {
            let command = command_from_transcript(cfg, &transcript);
            if !command.is_empty() {
                logf(&format!("transcript: {}", command));
                let _ = dispatch_async(&command);
                cooldown_until_ns = now + cfg.cooldown_ns;
                logf("silence timeout reached; dispatched the captured command");
            } else {
                logf("no command within 5 seconds; canceled");
                feedback_no_command();
            }
            state.finish();
            asr.reset();
            gate.reset();
            capture.drain();
            transcript.clear();
            debug_transcript.clear();
            continue;
        }

        if count == 0 {
            reap_detached_children();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

fn reap_detached_children() {
    let mut status: libc::c_int = 0;
    loop {
        // SAFETY: waitpid(-1, ..., WNOHANG) reaps any exited child.
        let rc = unsafe { libc::waitpid(-1, &mut status, libc::WNOHANG) };
        if rc <= 0 {
            break;
        }
    }
}

fn execute_single(
    cfg: &Config,
    skills: &[Skill],
    transcript: &str,
) -> Result<HandleOutcome, String> {
    let text = transcript.trim();
    if text.is_empty() {
        return Ok(HandleOutcome {
            handled: false,
            message: String::new(),
        });
    }
    match find_leading_skill(skills, text) {
        Some(index) => {
            logf(&format!(
                "skill: {} ({})",
                skills[index].name, skills[index].phrase
            ));
            execute_skill(skills, index, cfg)?;
            let action = skills[index].action;
            let message = if action == SkillAction::Screenshot
                || action == SkillAction::ScreenContext
            {
                String::new()
            } else {
                format!("Done: {}", skills[index].phrase)
            };
            Ok(HandleOutcome {
                handled: true,
                message,
            })
        }
        None => planner::handle_unmatched(cfg, skills, text),
    }
}

fn join_messages(messages: &[String]) -> String {
    let mut out = String::new();
    for message in messages {
        if message.trim().is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push_str("; ");
        }
        out.push_str(message.trim());
    }
    out
}

pub fn run_text(cfg: &Config) -> Result<(), String> {
    let skills = load_skills(&cfg.config_path)?;
    let parts = planner::split_command_chain(&skills, &cfg.run_text);
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        match execute_single(cfg, &skills, part) {
            Ok(outcome) => {
                if !outcome.handled {
                    if parts.len() > 1 {
                        return Err(format!(
                            "unknown command in chain: \"{}\". Try `kestrel --list-skills`.",
                            part
                        ));
                    }
                    return Err(format!(
                        "unknown skill phrase: \"{}\". Try `kestrel --list-skills`.",
                        part
                    ));
                }
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Runs one transcript or a deterministic command chain in the detached action worker.
pub fn run_execute(cfg: &Config) -> Result<(), String> {
    let skills = load_skills(&cfg.config_path)?;
    let transcript = cfg.run_text.trim().to_string();
    if transcript.is_empty() {
        return Err("empty transcript".to_string());
    }
    let parts = planner::split_command_chain(&skills, &transcript);
    if parts.len() > 1 {
        let count = parts.len();
        notify::send_summary(
            "Kestrel",
            &format!("Working on {} commands: {}", count, transcript),
        );
        let mut messages: Vec<String> = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            logf(&format!("worker chain {}/{}: {}", i + 1, count, part));
            match execute_single(cfg, &skills, part) {
                Ok(outcome) => {
                    if outcome.handled {
                        if !outcome.message.trim().is_empty() {
                            messages.push(outcome.message.clone());
                        }
                    } else {
                        let message = format!(
                            "I heard \"{}\" but I don't have a skill for that. Configure a model provider or add a [[skills]] entry.",
                            part
                        );
                        logf(&format!("unmatched chain segment: {}", part));
                        notify::send_summary("Kestrel", &message);
                        notify::play_cue("error");
                        return Err(format!("no skill or planner handled: {}", part));
                    }
                }
                Err(e) => {
                    logf(&format!("chain stopped at \"{}\": {}", part, e));
                    notify::send_summary("Kestrel", &format!("Stopped at \"{}\": {}", part, e));
                    notify::play_cue("error");
                    return Err(format!("{}: {}", part, e));
                }
            }
        }
        let summary = join_messages(&messages);
        if summary.is_empty() {
            notify::send_summary("Kestrel", &format!("Done: {}", transcript));
        } else {
            notify::send_summary("Kestrel", &summary);
        }
        notify::play_cue("done");
        return Ok(());
    }

    match find_leading_skill(&skills, &transcript) {
        Some(index) => {
            let action = skills[index].action;
            logf(&format!(
                "worker skill: {} ({})",
                skills[index].name, skills[index].phrase
            ));
            match execute_skill(&skills, index, cfg) {
                Ok(_) => {
                    if cfg.dry_run {
                        notify::send_summary("Kestrel", &format!("Dry run: {}", transcript));
                    } else if action == SkillAction::Screenshot
                        || action == SkillAction::ScreenContext
                    {
                        // Those actions already send their detailed summary.
                    } else {
                        notify::send_summary(
                            "Kestrel",
                            &format!("Done: {}", skills[index].phrase),
                        );
                        notify::play_cue("done");
                    }
                    Ok(())
                }
                Err(e) => {
                    notify::send_summary("Kestrel", &format!("Kestrel couldn't do that: {}", e));
                    notify::play_cue("error");
                    Err(e)
                }
            }
        }
        None => {
            let has_planner = planner::planner_configured(cfg);
            if has_planner {
                notify::send_summary("Kestrel", &format!("Working on: {}", transcript));
            }
            match planner::handle_unmatched(cfg, &skills, &transcript) {
                Ok(outcome) => {
                    if outcome.handled {
                        let message = if outcome.message.trim().is_empty() {
                            format!("Done: {}", transcript)
                        } else {
                            outcome.message.clone()
                        };
                        notify::send_summary("Kestrel", &message);
                        notify::play_cue("done");
                        Ok(())
                    } else {
                        logf(&format!("unmatched: {}", transcript));
                        notify::send_summary(
                            "Kestrel",
                            &format!(
                                "I heard \"{}\" but I don't have a skill for that. Configure a model provider or add a [[skills]] entry.",
                                transcript
                            ),
                        );
                        notify::play_cue("error");
                        Err(format!("no skill or planner handled: {}", transcript))
                    }
                }
                Err(e) => {
                    logf(&format!("action failed: {}", e));
                    notify::send_summary("Kestrel", &format!("Kestrel couldn't do that: {}", e));
                    notify::play_cue("error");
                    Err(e)
                }
            }
        }
    }
}

pub fn run_main() -> i32 {
    // Restore default SIGPIPE behavior so piped output terminates cleanly.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let parsed: ParsedCommand = match parse_args(&args) {
        Ok(c) => c,
        Err(error) => {
            eprintln!("error: {}\n\n{}", error, USAGE);
            return 2;
        }
    };
    match parsed.kind {
        CommandKind::Help => {
            print!("{}", USAGE);
            0
        }
        CommandKind::Version => {
            println!("kestrel {}", VERSION);
            0
        }
        CommandKind::ListDevices => match audio::list_devices() {
            Ok(names) => {
                if names.is_empty() {
                    println!("(no audio input devices found)");
                } else {
                    for name in names {
                        println!("{}", name);
                    }
                }
                0
            }
            Err(error) => {
                eprintln!("error: {}", error);
                1
            }
        },
        CommandKind::Pause => match control::pause_daemon() {
            Ok(message) => {
                println!("{}", message);
                0
            }
            Err(error) => {
                eprintln!("error: {}", error);
                1
            }
        },
        CommandKind::Resume => match control::resume_daemon() {
            Ok(message) => {
                println!("{}", message);
                0
            }
            Err(error) => {
                eprintln!("error: {}", error);
                1
            }
        },
        CommandKind::Status => {
            let state = control::daemon_state();
            println!("{}", control::status_line(state));
            match state {
                control::DaemonState::NotRunning => 1,
                _ => 0,
            }
        }
        CommandKind::Doctor => diagnostics::run_doctor(&parsed.config) as i32,
        CommandKind::Calibrate => match diagnostics::run_calibrate(&parsed.config) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("error: {}", error);
                1
            }
        },
        CommandKind::ListSkills => match list_skills(&parsed.config) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("error: {}", error);
                1
            }
        },
        CommandKind::ScreenContext => match screen::run_screen_context() {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("error: {}", error);
                1
            }
        },
        CommandKind::RunText => match run_text(&parsed.config) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("error: {}", error);
                1
            }
        },
        CommandKind::Execute => match run_execute(&parsed.config) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("error: {}", error);
                1
            }
        },
        CommandKind::Transcribe => match asr::run_transcribe(
            &parsed.config.asr_model_dir,
            &parsed.config.run_text,
        ) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("error: {}", error);
                1
            }
        },
        CommandKind::Run => match run(&parsed.config) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("error: {}", error);
                1
            }
        },
    }
}

#[allow(dead_code)]
fn _keep_imports() {
    let _ = _QUICK;
    let _ = util::logf;
}
