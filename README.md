# Kestrel

**Fast, local-first voice layer for Linux — X11 and Wayland.** Say
**“Hey, Kestrel”**, then a skill or a natural request. Kestrel transcribes
speech locally with a current 2026 streaming ASR model, runs deterministic
local skills without any LLM or network call, and reaches for screen and
accessibility context only when a request needs it.

Written in [Blood](https://blood-lang.org), Anomaly's memory-safe systems
language. The streaming ASR binding, WAV reader and child reaping are pure Blood; the only C file left is the miniaudio microphone-capture bridge.
Successor to the archived
[opencode-voice](https://github.com/Peter5235252/opencode-voice).

> Kestrel is not an always-on screen-recording agent. Audio is transcribed
> locally, built-in actions run locally, and screen/AT-SPI context is captured
> on demand.

## What works in 0.5.0

- **Local streaming ASR** — sherpa-onnx **2.0.4** with the **2026 X-ASR 480 ms
  int8 streaming transducer** model (English + Chinese, punctuation). Partial
  transcripts drive wake detection and skill matching.
- **Reliable local wake phrase “Hey Kestrel”** — configurable `wake_phrase`
  plus comma-separated `wake_aliases` (default `Kestrel`). The wake phrases are
  hotword-biased in sherpa-onnx (`modified_beam_search` with `bpe.model`
  exported automatically to `bpe.vocab`) and matched with tolerance for small
  ASR spelling mistakes plus a consonant-skeleton fallback for real-world
  mishearings such as “He castru” / “Hey Castro” / “Hey Cas”. Hotwords are
  intentionally lowercase because the X-ASR `bpe.vocab` has no uppercase
  word-start pieces (`▁K` is missing; `▁k` exists). An adaptive RMS gate tracks the room-noise floor, so
  steady background noise stops triggering Chinese/English ASR hallucinations.
  Wake and command can be spoken in one breath.
- **47 built-in skill phrases** for common Linux actions: terminal, browser,
  files, lock, media, volume, screenshots, OCR screen context, window control,
  bundled Hex/OpenCode, cancel.
- **Custom skills** in `~/.config/kestrel/config.toml`: bind a phrase to a local
  shell command, optionally with on-demand screen/AT-SPI context.
- **Natural desktop templates** — `focus <window>`, `switch to <window>`,
  `go to <window>`, `type <text>`.
- **Folders, apps and chained commands** — `open folder downloads`,
  `open folder ~/Projects`, `open the downloads folder`, `create folder notes`,
  `create folder notes in documents`, `open app firefox` / `open firefox` /
  `launch spotify`. Chain deterministic commands with “and”: “open terminal and
  take a screenshot” or “create folder notes in documents and open folder
  documents”. “and” inside a folder name is kept intact, and commands wait for
  the end of the utterance so chains are not cut off.
- **Hex bundled in Kestrel** — release tarballs ship the official Hex 3.9.1
  Linux binary under `lib/hex` (installed to `~/.local/lib/kestrel/hex`), so
  `dictate` and `open hex` work without a separate Hex installation.
  `KESTREL_HEX` overrides the binary path.
- **Optional local/cloud planner** — use a built-in provider (OpenAI, Anthropic,
  Gemini, DeepSeek, OpenRouter, Groq/Together/Fireworks/Mistral/xAI/Cerebras,
  custom OpenAI-compatible, Ollama/LM Studio/llama.cpp/vLLM) or a custom
  `planner_command`; it receives the transcript (and optionally on-demand
  screenshot, OCR and AT-SPI context) and returns a safe JSON action. Planner
  shell execution is opt-in. `model_provider = "none"` remains the default.
- **On-demand screen + accessibility context** — one screenshot, local Tesseract
  OCR, and an AT-SPI accessibility snapshot only when requested. Stored under
  `~/.local/state/kestrel/screen-context/` (`screen.png`, `screen.txt`,
  `atspi.txt`).
- **X11 + Wayland desktop adapters**:
  - Windows: Sway (`swaymsg`), Hyprland (`hyprctl`), KDE (`kdotool`), X11
    (`wmctrl`/`xdotool`), XWayland fallback.
  - Text injection: `wtype` (Wayland), `xdotool` (X11), `ydotool`.
  - Screenshots: `grim` (Wayland), `gnome-screenshot`/`spectacle`, `scrot`/
    `maim`/ImageMagick `import` (X11).
  - Clipboard: `wl-copy` (Wayland), `xclip` (X11).
  - Accessibility: AT-SPI over D-Bus via `busctl` or `gdbus` (fixed-box or
    systemd distros).
- **Non-blocking listener + always-on feedback** — the audio loop only captures
  audio, runs local ASR and spawns a detached action worker (`--execute`).
  Planner HTTP calls, OCR, desktop actions and cooldowns never block wake
  detection. A non-blocking notification and optional sound cue fire on wake;
  the worker reports completion, failure, or an unmatched request. The
  listening window lasts five seconds of silence after the last speech, and
  deterministic skills only match when they lead the command.
- **Listener control** — `status`, `pause`, `resume`, `doctor`, `calibrate`,
  `--list-skills`, `--dry-run`, `kestrel run "<text>"`, `kestrel transcribe <wav>`.
- **Every Linux init** — rootless systemd, runit, OpenRC 0.60+, dinit, s6,
  SysVinit (root), and XDG autostart fallback.
- **Verified downloads** — pinned SHA-256 for native deps, release assets, and
  the 2026 ASR model.

## Requirements

- Linux desktop with PipeWire, PulseAudio, or ALSA
- A supported terminal emulator for terminal / OpenCode skills
- `libnotify` (`notify-send`) for wake/result notifications (optional)
- `canberra-gtk-play`, `paplay` or `pw-play` for sound cues (optional)
- `curl` only if using built-in cloud/local model providers
- `sha256sum` for verified installs
- Optional per-skill tools:
  - `grim` / `gnome-screenshot` / `spectacle` / `scrot` / `maim` / `import` —
    screenshots (Wayland and X11)
  - `tesseract` — OCR for screen context
  - `at-spi2-core` plus `busctl` or `gdbus` — accessibility context
  - `swaymsg`, `hyprctl`, `kdotool`, `wmctrl`, `xdotool` — window control
  - `wtype`, `xdotool`, `ydotool` — text injection
  - `playerctl` — media play/pause/next/previous
  - `wpctl`, `pactl`, or `amixer` — volume and mute
  - `loginctl` / `swaylock` / `hyprlock` / `i3lock` — lock screen
  - `wl-copy` or `xclip` — copy OCR text to clipboard
  - `opencode` — OpenCode skills
- Hex is **bundled** with Kestrel releases (no separate Hex install needed).
  Hex brings its own speech model download on first use. Set
  `KESTREL_HEX=/path/to/hex` to use an external Hex instead.

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/Peter5235252/kestrel/main/install.sh | bash
```

Everything installs under your home directory; **no sudo is required**. The
installer downloads the verified release, downloads and verifies the 2026
streaming ASR model, and configures a service matched to your init system.

| Path | Purpose |
| --- | --- |
| `~/.local/bin/kestrel` | Binary |
| `~/.local/bin/kestrel-help` | Help script |
| `~/.local/share/man/man1/kestrel.1` | Man page |
| `~/.local/lib/kestrel/` | Bundled `sherpa-onnx` 2.0.4, `onnxruntime`, `hex` 3.9.1, Hex license/notices |
| `~/.local/share/kestrel/asr-models/...` | 2026 streaming ASR model |
| `~/.local/share/kestrel/service/` | Helper scripts for runit/s6/autostart |
| `~/.local/state/kestrel/` | Screen context, accessibility context, logs |

Force a service manager when detection is ambiguous:

```bash
curl -fsSL .../install.sh | KESTREL_SERVICE_MANAGER=openrc bash
# systemd, runit, openrc, dinit, s6, sysvinit, autostart
```

Non-systemd service logs go to `~/.local/state/kestrel/kestrel.log`.

### CachyOS / Arch notes

Kestrel is tested on CachyOS (systemd + KDE Wayland). The core installer and
systemd user service work as-is. Optional desktop tools are not installed by
default; install the ones you need from the repositories/AUR, for example:

```bash
# OCR, screenshot, notifications, accessibility, media (Arch/CachyOS repos)
sudo pacman -S tesseract spectacle libnotify at-spi2-core playerctl
# X11/XWayland and Wayland window/input helpers (availability depends on repos/AUR)
sudo pacman -S wmctrl xdotool
# Wayland helpers if packaged/AUR: wtype, ydotool, kdotool
```

`kestrel doctor` lists exactly which adapters are available on the current
session and warns about missing optional tools. On KDE Wayland, `spectacle` is
used for screenshots; `kdotool` (or `ydotool`/`wtype`) enables window focus and
text injection.

### Service managers

| Manager | Install target | Control |
| --- | --- | --- |
| systemd | `~/.config/systemd/user/kestrel.service` | `systemctl --user status / restart kestrel` |
| runit | `~/.config/runit/service/kestrel/run` | `sv status ~/.config/runit/service/kestrel` |
| OpenRC | `~/.config/rc/init.d/kestrel` | `rc-service --user kestrel status / restart` |
| dinit | `~/.config/dinit.d/kestrel` | `dinitctl --user status / restart kestrel` |
| s6 | `~/.config/s6/service/kestrel/run` | `s6-svstat ~/.config/s6/service/kestrel` |
| SysVinit (root) | `/etc/init.d/kestrel` | `/etc/init.d/kestrel status / restart` |
| XDG autostart | `~/.config/autostart/kestrel.desktop` | `kestrel status` + log |

## Usage

```text
kestrel [OPTIONS]
kestrel doctor [OPTIONS]
kestrel calibrate [--seconds N] [OPTIONS]
kestrel skills
kestrel screen-context
kestrel transcribe <wav-file>
kestrel run "<text>" [OPTIONS]
kestrel status | pause | resume

  --config <FILE>     Use this configuration file instead of the default
  --no-config         Ignore configuration files
  --asr-model-dir <DIR> Streaming ASR model directory
  --planner-command <CMD> Optional local/cloud planner command (JSON stdout)
  --planner-screen-context Capture screen/AT-SPI context before planner calls
  --planner-allow-shell Allow planner {"action":"shell"} requests
  --model-provider <NAME> Built-in model provider (none, openai, anthropic, gemini,
                        deepseek, openrouter, groq, together, fireworks, mistral,
                        xai, cerebras, openai_compatible, ollama, lmstudio,
                        llamacpp, vllm)
  --model-name <MODEL> Override the provider's model id
  --model-base-url <URL> Override the provider API base URL
  --model-api-key-env <VAR> Env var holding the provider key
  --no-model          Disable built-in model providers
  --device <NAME>     Input device name (case-insensitive substring)
  --terminal <NAME>   Terminal emulator to use (default: auto-detect)
  --energy-gate <RMS> Skip ASR decoding below this RMS (0 disables, default 0.003)
  --cooldown <SECS>   Ignore repeated commands for this long (default 3)
  --wav <FILE>        Test a WAV file instead of listening to the microphone
  --dry-run           Detect and log, but do not execute skills or change state
  --seconds <N>       Calibration duration in seconds (default 3)
  --list-devices      List available audio input devices and exit
  --doctor            Check ASR model, microphone, desktop tools and setup
  --calibrate         Measure room noise and suggest an --energy-gate value
  --list-skills       List built-in and configured skills and exit
  --screen-context    Capture the screen once, OCR + AT-SPI snapshot, print text
  --status            Show whether the listener is running, paused or stopped
  --pause             Pause wake-word detection in the running listener
  --resume            Resume wake-word detection in the running listener
  -h, --help          Print help and exit
  -V, --version       Print the version and exit
```

Examples:

```bash
kestrel --list-skills
kestrel run "open terminal" --dry-run
kestrel run "focus firefox"
kestrel run "type hello world"
kestrel screen-context
kestrel transcribe sample.wav
kestrel doctor
kestrel calibrate
```

## Skills

Say **“Hey, Kestrel”**, then one of these within five seconds (or in the same
breath):

| Skill phrase | Action |
| --- | --- |
| open terminal / terminal | Open a terminal window running `$SHELL` |
| open browser / browser | Open the default browser |
| open files / open file manager / file manager | Open `xdg-open $HOME` |
| lock screen / lock | Lock via `loginctl` or a local locker |
| play music / pause music / pause | Toggle playback via `playerctl` |
| next track / next song | Next track via `playerctl` |
| previous track / previous song | Previous track via `playerctl` |
| volume up / louder | Raise output volume 5% |
| volume down / quieter | Lower output volume 5% |
| mute / unmute | Toggle output mute |
| take screenshot / take a screenshot / screenshot | Capture to `~/Pictures/Screenshots/kestrel-<ns>.png` |
| what is on my screen / what's on my screen / look at screen / screen context | Capture once, OCR + AT-SPI, copy OCR text to clipboard |
| next window / switch window | Focus next window (Sway/Hyprland/kdotool/X11) |
| previous window | Focus previous window |
| close window | Close the active window |
| dictate / toggle dictation | Toggle bundled Hex voice dictation |
| open hex | Start/show bundled Hex |
| open opencode | Open OpenCode |
| continue opencode / resume opencode | Resume last OpenCode session |
| stop opencode | Interrupt active OpenCode responses |
| never mind / cancel | Cancel the listening window |

Built-in skills are deterministic: no LLM call and no network request.

### Folders, apps, chaining and Hex

These work without a model provider:

| Request | Behavior |
| --- | --- |
| `open folder downloads` / `open downloads` | Open a known XDG folder (localized via `xdg-user-dir`) |
| `open the downloads folder` | Same, with natural phrasing |
| `open folder ~/Projects` / `open folder /tmp` | Open a `~` or absolute directory |
| `open folder <name>` | Look in home, Documents, Downloads and Desktop |
| `create folder notes` | Create `~/notes` |
| `create folder notes in documents` | Create under documents/downloads/desktop/home |
| `open app firefox` / `open firefox` | Find a `.desktop` entry by Name/desktop id and launch it |
| `launch spotify` / `start spotify` | Explicit app launch |
| `open https://example.com` | Open a URL with `xdg-open` |
| `take a screenshot` | Built-in shortcut for `take screenshot` |

**Chaining:** join deterministic commands with `and`, `then`, `and then`, `;`
or `,`: “open terminal and take a screenshot”, “create folder notes in
documents and open folder documents”, “volume up and open browser”. The phrase
is split only when every segment looks like a command, so “create folder
research and development” stays one folder. The listener waits for an ASR
endpoint (about 1.2 s of silence) or the five-second silence timeout before
dispatching, which lets the complete chain arrive first. The worker executes
segments in order and sends one summary.

**Apps** are resolved from XDG desktop entries (`$XDG_DATA_HOME/applications`,
`$XDG_DATA_DIRS`, Flatpak exports) and launched with `gtk-launch` or `gio
launch`, falling back to a parsed `Exec=` line (including `Terminal=true`
entries). No shell is involved.

**Hex dictation** is bundled: `scripts/fetch-hex.sh` verifies the official
pinned Hex 3.9.1 binary (SHA-256 and Anomaly release-service ed25519 signature)
and the release tarball includes it at `lib/hex`; `install.sh` installs it to
`~/.local/lib/kestrel/hex`. Kestrel resolves `KESTREL_HEX`, then PATH, then the
installed bundle, then a tarball-relative `lib/hex`. Hex is MIT-licensed; its
license and third-party notices ship as `HEX-LICENSE` and
`HEX-THIRD-PARTY-NOTICES.md`. Hex downloads its own speech model on first use.
`dictate` starts Hex automatically when needed, and Kestrel still yields while
Hex reports recording.

### Natural requests and optional planner

Natural templates work without a planner:

- `focus <window title or app>` — focus a window via the active desktop backend
- `switch to <window>` / `go to <window>` — aliases for focus
- `type <text>` — inject text using `wtype` / `xdotool` / `ydotool`

For open-ended requests, configure an external planner command (a local script,
Ollama wrapper, or cloud API wrapper):

```toml
planner_command = "/home/me/.config/kestrel/planner.py"
planner_screen_context = true
planner_allow_shell = false
```

The planner command receives:

- `KESTREL_TRANSCRIPT` — the command text with the wake phrase removed
- `KESTREL_SCREENSHOT`, `KESTREL_SCREEN_TEXT`, `KESTREL_ACCESSIBILITY_TEXT`
  when `planner_screen_context = true` (captured only when the planner runs)

It prints one JSON object:

| Action | JSON |
| --- | --- |
| run a known skill | `{"action":"skill","phrase":"open terminal"}` |
| focus a window | `{"action":"focus_window","query":"firefox"}` |
| window operation | `{"action":"window","operation":"next\|previous\|close"}` |
| inject text | `{"action":"type","text":"hello"}` |
| open a target with xdg-open | `{"action":"open","target":"https://example.com"}` |
| show/log a message | `{"action":"notify","text":"..."}` |
| run shell (opt-in) | `{"action":"shell","command":"..."}` |
| do nothing | `{"action":"none","text":"..."}` |

`{"action":"shell"}` is refused unless `planner_allow_shell = true`. By default
a planner can only choose known skills or structured desktop actions.

### Model providers (late-2026 APIs)

Kestrel runs **no model by default** (`model_provider = "none"`): built-in skills,
custom skills, natural desktop templates and the on-demand screen context work
locally without any API key. To enable open-ended planning, choose a provider.
Keys are read from environment variables and are never logged.

| Provider | Default model (late 2026) | Key env | Default base URL |
| --- | --- | --- | --- |
| `openai` | `gpt-6.2-sol` (latest flagship `gpt-6.3-astra`) | `OPENAI_API_KEY` | `https://api.openai.com/v1` |
| `anthropic` | `claude-sonnet-5-6` (flagship `claude-opus-5-6`; strongest `claude-fable-5-2`) | `ANTHROPIC_API_KEY` | `https://api.anthropic.com` |
| `gemini` | `gemini-4-hydrogen` (strongest `gemini-4-carbon`) | `GEMINI_API_KEY` | `https://generativelanguage.googleapis.com` |
| `deepseek` | `deepseek-flash` (pro `deepseek-v4-pro`) | `DEEPSEEK_API_KEY` | `https://api.deepseek.com` |
| `openrouter` | `deepseek/deepseek-v4.1-flash` | `OPENROUTER_API_KEY` | `https://openrouter.ai/api/v1` |
| `groq` | set `model_name` | `GROQ_API_KEY` | `https://api.groq.com/openai/v1` |
| `together` | set `model_name` | `TOGETHER_API_KEY` | `https://api.together.xyz/v1` |
| `fireworks` | set `model_name` | `FIREWORKS_API_KEY` | `https://api.fireworks.ai/inference/v1` |
| `mistral` | set `model_name` | `MISTRAL_API_KEY` | `https://api.mistral.ai/v1` |
| `xai` | set `model_name` | `XAI_API_KEY` | `https://api.x.ai/v1` |
| `cerebras` | set `model_name` | `CEREBRAS_API_KEY` | `https://api.cerebras.ai/v1` |
| `openai_compatible` | set `model_name` + `model_base_url` | optional via `model_api_key_env` | your endpoint |
| `ollama` | `qwen3:8b` | none | `http://localhost:11434/v1` |
| `lmstudio` | set `model_name` | none | `http://localhost:1234/v1` |
| `llamacpp` | `local-model` | none | `http://localhost:8080/v1` |
| `vllm` | set `model_name` | none | `http://localhost:8000/v1` |

Notes:

- **OpenAI** uses the current Chat Completions endpoint
  (`POST /v1/chat/completions`) because it is also the common local/aggregator
  protocol. Set `model_name = "gpt-6.3-astra"` for the December 2026 flagship.
- **Anthropic** uses `POST /v1/messages` with
  `anthropic-version: 2026-10-21`. The current late-2026 lineup is Claude
  Opus 5.6 (`claude-opus-5-6`), Sonnet 5.6 (`claude-sonnet-5-6`), Fable 5.2
  (`claude-fable-5-2`), and Haiku 5.5 (`claude-haiku-5-5`).
- **Gemini** uses
  `POST /v1beta/models/{model}:generateContent` with `x-goog-api-key`.
- **DeepSeek** supports the OpenAI-compatible format at
  `https://api.deepseek.com`; its late-2026 model ids are `deepseek-flash` and
  `deepseek-v4-pro`.
- **Other open-weight APIs** use their OpenAI-compatible endpoints listed
  above; set `model_name` to any model your account can access (for example an
  OpenRouter model id like `meta-llama/...`, `qwen/...`, or a Groq/Together
  open-weight model).
- **Local models** need no API key. Start Ollama, LM Studio, `llama-server`, or
  vLLM, then set the provider and model. For any other local
  OpenAI-compatible server use `model_provider = "openai_compatible"` with
  `model_base_url` and `model_name`.
- A non-empty `planner_command` still takes precedence over built-in providers;
  `model_provider = "none"` with no `planner_command` means no model at all.
- HTTP requests use the local `curl` binary. Request JSON is written to a
  temporary file under `~/.local/state/kestrel/planner/` and removed after the
  call.

Examples:

```toml
# OpenAI
model_provider = "openai"
model_name = "gpt-6.2-sol"
# export OPENAI_API_KEY=...

# Anthropic Claude
# model_provider = "anthropic"
# export ANTHROPIC_API_KEY=...

# Google Gemini
# model_provider = "gemini"
# model_name = "gemini-4-hydrogen"
# export GEMINI_API_KEY=...

# DeepSeek
# model_provider = "deepseek"
# export DEEPSEEK_API_KEY=...

# OpenRouter / other open-weight APIs
# model_provider = "openrouter"
# model_name = "deepseek/deepseek-v4.1-flash"
# export OPENROUTER_API_KEY=...

# Local Ollama
# model_provider = "ollama"
# model_name = "qwen3:8b"

# Local llama.cpp / vLLM / LM Studio
# model_provider = "llamacpp"
# model_base_url = "http://localhost:8080/v1"
# model_name = "local-model"
```

With `planner_screen_context = true`, the provider prompt includes the latest
OCR text and AT-SPI snapshot captured only for that request. Provider output is
validated through the same JSON action protocol as `planner_command`, so shell
execution remains opt-in via `planner_allow_shell = true`.

### Custom skills

Add `[[skills]]` sections to `~/.config/kestrel/config.toml`:

```toml
asr_model_dir = "/home/me/.local/share/kestrel/asr-models/sherpa-onnx-x-asr-480ms-streaming-zipformer-transducer-zh-en-punct-int8-2026-06-05"
device = "USB"
wake_phrase = "Hey Kestrel"

[[skills]]
name = "notes"
phrase = "my notes"
command = "kitty -e nvim ~/notes.md"

[[skills]]
name = "lookup"
phrase = "lookup screen"
command = "my-local-helper \"$KESTREL_SCREEN_TEXT\" \"$KESTREL_ACCESSIBILITY_TEXT\""
needs_screen = true
```

- Custom phrases are matched against the live streaming transcript (word-boundary
  containment, punctuation-insensitive).
- `command` runs detached through `/bin/sh -c` only when the phrase is matched.
  Speech is never interpolated into the command string.
- Phrases must not duplicate built-in or other custom phrases.
- With `needs_screen = true`, Kestrel captures a fresh screenshot, OCR and AT-SPI
  snapshot **only when that skill runs**, then exports `KESTREL_SCREENSHOT`,
  `KESTREL_SCREEN_TEXT` and `KESTREL_ACCESSIBILITY_TEXT`.

### On-demand screen + accessibility context

```bash
kestrel screen-context
```

Captures exactly one screenshot, runs `tesseract` when available, collects an
AT-SPI accessibility snapshot when available, and prints the OCR text. Files:

```text
$XDG_STATE_HOME/kestrel/screen-context/screen.png
$XDG_STATE_HOME/kestrel/screen-context/screen.txt
$XDG_STATE_HOME/kestrel/screen-context/atspi.txt
```

Voice phrases above do the same and copy OCR text to the clipboard via
`wl-copy` or `xclip`. No screen frames are captured while idle or listening.

## X11 and Wayland support

| Capability | Wayland | X11 |
| --- | --- | --- |
| Screenshot | `grim`, `gnome-screenshot`, `spectacle` | `scrot`, `maim`, `import`, `gnome-screenshot` |
| Clipboard | `wl-copy` | `xclip` |
| Text injection | `wtype`, `ydotool` | `xdotool`, `ydotool` |
| Window focus | Sway `swaymsg`, Hyprland `hyprctl`, KDE `kdotool` | `wmctrl`, `xdotool` |
| Window cycle/close | Sway/Hyprland/kdotool | `xdotool`, `wmctrl` |
| Accessibility | AT-SPI over D-Bus (`busctl`/`gdbus`) | AT-SPI over D-Bus (`busctl`/`gdbus`) |

`kestrel doctor` reports the detected session type, available window/input
adapters, screenshot/OCR tools, and AT-SPI availability. On Wayland with
XWayland, X11 tools may also work for XWayland windows.

## Feedback and responsiveness

Wake shows a short “Listening…” notification and plays a sound cue when a
sound theme player is available. Commands are handed to a detached `kestrel
--execute` worker, so even a 60-second cloud planner call or OCR capture does
not stall microphone processing. The worker sends a final notification (and
sound cue) with the result, the planner reply, or the error. If no skill or
planner can handle an utterance, or no command is heard during the listening
window, Kestrel reports that explicitly instead of failing silently.

The listener uses a file-based cooldown while a just-dispatched action starts:
it keeps draining the microphone but skips wake decoding, so no audio backs up
in the capture ring. Notifications are fire-and-forget from the audio loop.
No GPU overlay or compositor extension is required.

## Configuration

Default file: `~/.config/kestrel/config.toml` (or
`$XDG_CONFIG_HOME/kestrel/config.toml`). CLI flags override config values.
`KESTREL_CONFIG` selects another file; `--no-config` ignores files.

```toml
asr_model_dir = "/home/me/.local/share/kestrel/asr-models/sherpa-onnx-x-asr-480ms-streaming-zipformer-transducer-zh-en-punct-int8-2026-06-05"
device = "USB"
terminal = "kitty"
energy_gate = 0.003
cooldown = 3
wake_phrase = "Hey Kestrel"
wake_aliases = "Kestrel"  # comma-separated extra wake phrases
yield_to_hex = true
planner_command = ""
planner_screen_context = false
planner_allow_shell = false
model_provider = "none"   # or openai/anthropic/gemini/deepseek/.../ollama
model_name = ""           # provider-specific override
model_base_url = ""       # optional endpoint override
model_api_key_env = ""    # optional env-var name override
```

`asr_model_dir = ""` disables ASR (the listener requires it, so that is mainly
useful for doctor or CLI-only usage). `yield_to_hex = false` disables yielding
while Hex is recording. `energy_gate` is the base threshold; Kestrel
automatically raises the effective gate to three times the tracked room-noise
floor (capped at 0.05), so run `kestrel calibrate` in a quiet room and use the
suggested value as the floor. Set `energy_gate = 0` to disable the gate.
`wake_aliases` adds alternative wake phrases; every wake phrase is also used
for hotword biasing and fuzzy matching. The listening window is five seconds
of silence after the last transcript update, not a hard deadline from wake.

## Listener control and diagnostics

```bash
kestrel status   # running/paused/stopped; exit 0 only when active
kestrel pause    # temporarily disable wake/skill detection
kestrel resume   # re-enable detection
```

Control uses tiny files in `$XDG_RUNTIME_DIR/kestrel` (override with
`KESTREL_RUNTIME_DIR`), with no socket or D-Bus dependency.

```bash
kestrel doctor              # ASR, mic, skills, X11/Wayland tools, AT-SPI, service checks
kestrel calibrate           # 3-second quiet measurement + suggested energy_gate
kestrel calibrate --seconds 5
kestrel transcribe file.wav # test the streaming ASR model offline
```

`doctor` fails when required pieces (ASR model, audio, skills) are broken;
missing optional tools are warnings.

## Why Kestrel is different

- **Local-first and private:** streaming ASR runs locally; built-in actions
  never call a model or network; screen/AT-SPI context is opt-in per request.
- **Fast without screen streaming:** deterministic wake/skill matching avoids
  the latency, cost, battery drain and privacy exposure of continuous video
  agents.
- **Structured Linux desktop control:** window-manager and accessibility
  adapters for both Wayland and X11, not macOS-only accessibility scripting.
- **Tiny Blood binary:** no Electron, no Python runtime; C is used only for
  miniaudio microphone capture (sherpa-onnx 2.0.4 is called directly from Blood).
- **Extensible by plain files:** custom skill phrases and commands in one TOML
  file; optional planner behind a strict JSON action protocol.
- **Works on real Linux desktops:** rootless init support, checksummed releases,
  offline operation, non-blocking notifications and actionable feedback, adaptive
  noise-floor RMS gate, detached action workers.

## How it works

1. `miniaudio` (`native/audio.c`) captures microphone audio into a ring buffer;
   Blood polls it non-blockingly.
2. An adaptive RMS gate tracks the room-noise floor and skips quiet audio,
   keeping a small preroll. Speech is fed to the **2026 X-ASR streaming
   transducer** through sherpa-onnx 2.0.4, with the wake phrase and aliases as
   hotwords (`modified_beam_search`). `bpe.blood` exports `bpe.model` to
   `bpe.vocab` on first start when needed.
3. Partial transcripts are checked for the wake phrase with exact token and
   small-typo matching (including configured aliases). Wake + command can be
   spoken in one breath. The five-second window is five seconds of silence
   after the last transcript update; an endpoint is not required to dispatch.
4. Deterministic skills only fire when they lead the command. A matched skill
   is handed to a detached `kestrel --execute` worker, which runs it locally:
   terminal/browser/file launchers, media, volume, lock, window control,
   screenshot, on-demand screen + accessibility context, or a custom command.
5. Unmatched transcripts go through natural templates (`focus`, `type`) and,
   if configured, the optional planner in the same worker. Planner actions are
   restricted to known skills and structured desktop actions unless shell mode
   is enabled. The listener drains the microphone during cooldown and never
   blocks on HTTP, OCR, notifications or action execution.
6. Every interaction gets feedback: wake notification + cue, final result or
   error notification from the worker, and an explicit “didn't catch that”
   message for timeout or unmatched requests. Hex dictation pauses wake
   reactions while Hex is recording. The main loop reaps detached children and
   polls pause/resume state every 200 ms.

## Blood workspace

| File | Purpose |
| --- | --- |
| `main.blood` | listener loop, ASR wake/skill matching, dispatch, CLI entrypoint |
| `asr.blood`, `sherpa.blood`, `bpe.blood` | streaming ASR via direct Blood FFI to sherpa-onnx 2.0.4; automatic bpe.model → bpe.vocab export for hotwords |
| `wav.blood` | pure-Blood WAV reader + offline ASR test mode |
| `skills.blood` | built-in skill registry, custom `[[skills]]`, fuzzy wake and leading-skill matching |
| `planner.blood` | plan JSON parsing, planner invocation, natural templates |
| `desktop.blood`, `actions.blood`, `screen.blood` | X11/Wayland window/input adapters, AT-SPI, screenshot/OCR, folder/app launching |
| `config.blood`, `control.blood`, `diagnostics.blood`, `notify.blood` | config/CLI, control files, doctor/calibrate, async notifications and sound cues |
| `launcher.blood`, `opencode.blood`, `hex.blood`, `help.blood`, `wav.blood` | terminal launching, integrations, help, WAV test |
| `gate.blood`, `audio.blood`, `ffi.blood` | adaptive noise-floor RMS gate, audio capture, FFI boundary + Blood child reaping |
| `packaging/hex/` | bundled Hex license and third-party notices |
| `native/audio.c` | only remaining C file: miniaudio microphone-capture bridge |

## Build

Builds run on GitHub Actions (Ubuntu 24.04, Blood 0.0.19, Clang). The workflow
fetches and verifies pinned native deps (sherpa-onnx 2.0.4), runs `blood check`,
64 Blood tests, shell service-manager/screen-context/planner-desktop/capabilities/provider
tests, a real 2026-model streaming ASR transcribe test, builds, verifies and
bundles Hex 3.9.1 (`scripts/fetch-hex.sh`), packages, and publishes checksummed
release tarballs.

Local development:

```sh
export PATH="$HOME/.blood/bin:$PATH"
bash scripts/fetch-deps.sh
export BLOOD_CC="$PWD/tools/clang-wrap"
blood check
blood test
bash tests/service_managers_test.sh
bash tests/screen_context_test.sh ./bin/kestrel
bash tests/planner_desktop_test.sh ./bin/kestrel
bash tests/capabilities_test.sh ./bin/kestrel
bash scripts/fetch-hex.sh "$HOME/.local/lib/kestrel/hex"   # optional bundled Hex
blood build kestrel.main -o bin/kestrel
```

Release builds set `KESTREL_DEV_RPATH=0` so only `$ORIGIN`/`lib` RUNPATHs remain.

Push a tag to publish a release:

```sh
git tag v0.5.0
git push origin v0.5.0
```

## Uninstall

Stop and remove the service for your manager, then remove shared files:

```bash
# systemd
systemctl --user disable --now kestrel
rm -f ~/.config/systemd/user/kestrel.service
systemctl --user daemon-reload

# runit / s6 / OpenRC / dinit
rm -rf ~/.config/runit/service/kestrel ~/.config/s6/service/kestrel
rc-service --user kestrel stop 2>/dev/null || true
rc-update --user del kestrel default 2>/dev/null || true
rm -f ~/.config/rc/init.d/kestrel
dinitctl --user disable kestrel 2>/dev/null || true
dinitctl --user stop kestrel 2>/dev/null || true
rm -f ~/.config/dinit.d/kestrel

# fallback autostart
rm -f ~/.config/autostart/kestrel.desktop

# shared files
rm -f ~/.local/bin/kestrel ~/.local/bin/kestrel-help
rm -f ~/.local/share/man/man1/kestrel.1
rm -rf ~/.local/lib/kestrel
rm -rf ~/.local/share/kestrel
rm -rf ~/.local/state/kestrel
```

## Security and privacy

- Audio is transcribed locally by the offline 2026 streaming ASR model.
- Built-in actions use fixed local commands and never send data over the network.
- Screenshots, OCR and AT-SPI snapshots run only on explicit screen-context or
  screen-aware skill/planner requests and stay in the local state directory.
- Planner `shell` actions are disabled unless `planner_allow_shell = true`;
  all other planner actions are structured and limited to known skills/actions.
- Custom skills are user-owned commands, like shell aliases; review your config.
- Model API providers are opt-in, use environment variables for keys, and are
  only called from the planner fallback. The core never sends audio or context
  to a provider unless you enable a provider or custom planner.
- Release tarballs, native dependencies and the ASR model are checksum-verified.

## License

MIT — Copyright (c) 2026 Cseman Péter.

The streaming ASR model is
[`sherpa-onnx-x-asr-480ms-streaming-zipformer-transducer-zh-en-punct-int8-2026-06-05`](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models)
and is licensed separately by its authors. miniaudio is public domain/MIT-0.
