pub const HELP_SCRIPT: &str = r#"#!/usr/bin/env bash
set -euo pipefail

clear

cat <<'HELP'
Kestrel - fast, local-first voice layer for Linux (X11 + Wayland)
================================================================

  Say "Hey Kestrel", then a skill phrase or natural request. The listening
  window stays open for five seconds of silence after speech, and the wake
  phrase plus a command can be spoken in one breath.

Built-in skills
---------------
  "open terminal" / "terminal"   Open a terminal window
  "open browser" / "browser"     Open the default browser
  "open files" / "file manager"  Open the file manager at $HOME
  "lock screen" / "lock"         Lock the desktop session
  "play music" / "pause music"   Toggle media playback (playerctl)
  "next track" / "previous track"
  "volume up" / "volume down"    Change output volume
  "mute"                         Toggle mute
  "take screenshot"              Capture to ~/Pictures/Screenshots
  "what is on my screen"         One screenshot + OCR + AT-SPI snapshot
  "next window" / "switch window"
  "previous window" / "close window"
  "dictate" / "open hex"         Bundled Hex 3.9.1 dictation (no separate install)
  "open opencode" / "continue opencode" / "stop opencode"
  "never mind" / "cancel"        Cancel the listening window

Natural requests
----------------
  "focus firefox" / "switch to firefox" / "go to files"
  "type hello world"             Inject text via wtype/xdotool/ydotool

Folders, apps and chained commands
----------------------------------
  "open folder downloads"        Known folder (localized via xdg-user-dir)
  "open folder ~/Projects"       Any ~ or absolute folder path
  "open the downloads folder"    Also "open downloads" for common folders
  "create folder notes"          Create under home
  "create folder notes in documents"   Create under downloads/documents/desktop
  "open app firefox"             Find a desktop entry by name and launch it
  "open firefox" / "launch spotify"    Same, without saying "app"
  "open file manager"            Built-in file manager shortcut
  Chaining: "open terminal and take a screenshot"
            "create folder notes in documents and open folder documents"
  "and" inside a folder name is kept intact ("create folder research and development").
  Skills and folder/app commands wait for the end of the utterance, so a chain
  can finish arriving before anything runs.

Hex dictation (bundled)
-----------------------
  Kestrel release tarballs include Hex 3.9.1 at lib/hex; install.sh places it at
  ~/.local/lib/kestrel/hex. No separate Hex install is required.
  Override with KESTREL_HEX=/path/to/hex. On first use Hex downloads its own
  speech model and opens its normal UI/settings. Kestrel uses the bundled Hex
  for "dictate", "open hex" and yield-to-Hex while recording.

Wake detection and feedback
---------------------------
  wake_phrase = "Hey Kestrel"    primary wake phrase
  wake_aliases = "Kestrel"       comma-separated extra phrases
  Hotword biasing is applied automatically for the wake phrase and aliases
  (the model's bpe.model is exported once to bpe.vocab); matching tolerates
  small ASR spelling errors. The RMS gate adapts to room noise, with
  energy_gate as the quiet-room floor (0 disables the gate).
  Kestrel shows a notification and plays a sound cue on wake, completion,
  failure, and unmatched requests. Planner calls and desktop actions run in a
  detached worker so listening stays responsive.

Optional planner and model providers
------------------------------------
  No model is used by default (model_provider = "none").
  Built-in providers call the planner through local curl and environment keys:
    openai      gpt-6.2-sol       OPENAI_API_KEY       api.openai.com/v1
    anthropic   claude-sonnet-5-6 ANTHROPIC_API_KEY    api.anthropic.com/v1/messages
    gemini      gemini-4-hydrogen GEMINI_API_KEY       generativelanguage.googleapis.com
    deepseek    deepseek-flash    DEEPSEEK_API_KEY     api.deepseek.com
    openrouter  deepseek/deepseek-v4.1-flash  OPENROUTER_API_KEY
    groq/together/fireworks/mistral/xai/cerebras, openai_compatible
    local: ollama (qwen3:8b), lmstudio, llamacpp, vllm (no API key)
  Config keys: model_provider, model_name, model_base_url, model_api_key_env.
  Choose models with model_name; override keys with model_api_key_env.
  planner_command takes precedence over model_provider. Its command receives
  KESTREL_TRANSCRIPT (plus KESTREL_SCREENSHOT / KESTREL_SCREEN_TEXT /
  KESTREL_ACCESSIBILITY_TEXT when planner_screen_context = true) and prints
  JSON: {"action":"skill","phrase":"..."} or focus_window, window, type, open,
  notify, none, or shell (shell requires planner_allow_shell = true).

Custom skills
-------------
  [[skills]]
  name = "notes"
  phrase = "my notes"
  command = "kitty -e nvim ~/notes.md"

  needs_screen = true captures screenshot + OCR + AT-SPI only when that skill
  runs, exporting KESTREL_SCREENSHOT, KESTREL_SCREEN_TEXT and
  KESTREL_ACCESSIBILITY_TEXT.

On-demand screen context
------------------------
  kestrel screen-context           Print OCR text and save:
    ~/.local/state/kestrel/screen-context/{screen.png,screen.txt,atspi.txt}

Controls and diagnostics
------------------------
  kestrel status / pause / resume
  kestrel doctor / calibrate
  kestrel --list-skills
  kestrel transcribe file.wav
  kestrel run "open terminal" --dry-run

Config and service
------------------
  ~/.config/kestrel/config.toml
  KESTREL_SERVICE_MANAGER=systemd|runit|openrc|dinit|s6|sysvinit|autostart
  overrides installer service detection.

  systemd:   systemctl --user status kestrel
             systemctl --user restart kestrel
             journalctl --user -u kestrel -f
  runit:     sv status ~/.config/runit/service/kestrel
             sv restart ~/.config/runit/service/kestrel
  OpenRC:    rc-service --user kestrel status
             rc-service --user kestrel restart
  dinit:     dinitctl --user status kestrel
             dinitctl --user restart kestrel
  s6:        s6-svstat ~/.config/s6/service/kestrel
             s6-svc -r ~/.config/s6/service/kestrel
  fallback:  kestrel status
  logs (non-systemd): tail -f ~/.local/state/kestrel/kestrel.log

Audio is transcribed locally by the 2026 streaming sherpa-onnx model. Built-in
skills use local Linux tools only. Screen/AT-SPI context is captured on demand.
HELP

printf 'Press Enter to close...'
read -r _
"#;
