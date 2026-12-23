# Kestrel

**Fast, local-first voice layer for Linux.** Say **“Hey, Kestrel”**, then a
skill phrase. Kestrel runs deterministic local actions in milliseconds, never
streams your screen to a cloud model, and captures screen context only when you
explicitly ask for it.

Written in [Blood](https://blood-lang.org), Anomaly's memory-safe systems
language, with a minimal C boundary for microphone capture and sherpa-onnx.
Successor to the archived
[opencode-voice](https://github.com/Peter5235252/opencode-voice).

> Kestrel is not an always-on screen-recording agent. The fast path is local:
> wake-word spotting → skill keyword matching → local Linux action. Screen
> context is an explicit, on-demand capability.

## What works in 0.1.0

- Local wake phrase: **“Hey Kestrel”** (configurable; tokenized against the
  keyword model vocabulary).
- 5-second listening window with countdown notification, cancel/never mind, and
  Hex dictation yielding.
- **37 built-in skill phrases** for common Linux actions (terminal, browser,
  files, lock, media, volume, screenshot, OCR screen context, Hex/OpenCode).
- **Custom skills** in `~/.config/kestrel/config.toml`: bind a spoken phrase to
  a local shell command.
- **On-demand screen context**: capture one screenshot, OCR it locally with
  Tesseract when installed, save it under `~/.local/state/kestrel/screen-context/`,
  and expose paths to custom skills via `KESTREL_SCREENSHOT` and
  `KESTREL_SCREEN_TEXT`.
- **`kestrel run "<phrase>"`** for typed/scripted invocation, with `--dry-run`.
- Listener control (`status`, `pause`, `resume`), `doctor`, `calibrate`, device
  listing, and offline WAV test mode.
- Rootless install and service support for systemd, runit, OpenRC 0.60+, dinit,
  s6, SysVinit (root), and XDG autostart fallback.
- Verified release downloads: pinned SHA-256 for native deps, release assets, and
  the wake-word model.

### Not yet in 0.1.0

This first release establishes the fast deterministic path. Still on the
roadmap:

- streaming general speech recognition (so arbitrary sentences, not only
  configured skill phrases, can be understood)
- accessibility-tree (AT-SPI) and window-manager adapters for open-ended app
  control
- optional local/cloud planner with tool calling for long-tail requests
- HUD/overlay and push-to-talk hotkey

The built-in path and custom skills already cover the high-frequency commands
people use every day, fully offline.

## Requirements

- Linux desktop with PipeWire, PulseAudio, or ALSA
- A supported terminal emulator for the terminal / OpenCode skills
- `libnotify` (`notify-send`) for the countdown notification (optional)
- `sha256sum` for verified installs
- Optional per-skill tools:
  - `tesseract` — OCR for on-demand screen context
  - `grim` (Wayland), `gnome-screenshot`, `spectacle`, `scrot`, `maim`, or
    ImageMagick `import` — screenshot capture
  - `playerctl` — media play/pause/next/previous
  - `wpctl`, `pactl`, or `amixer` — volume and mute
  - `loginctl` / `swaylock` / `hyprlock` / `i3lock` — lock screen
  - `wl-copy` or `xclip` — copy OCR text to clipboard
  - `hex` — Hex dictation skills
  - `opencode` — OpenCode skills

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/Peter5235252/kestrel/main/install.sh | bash
```

Everything is installed under your home directory; **no sudo is required**.
The installer downloads the latest verified release, installs the wake-word
model, and configures a service matched to your init system.

| Path | Purpose |
| --- | --- |
| `~/.local/bin/kestrel` | Binary |
| `~/.local/bin/kestrel-help` | Help shown by the help script |
| `~/.local/share/man/man1/kestrel.1` | Man page |
| `~/.local/lib/kestrel/` | Bundled `sherpa-onnx` and `onnxruntime` libraries |
| `~/.local/share/kestrel/models/...` | Offline keyword model |
| `~/.local/share/kestrel/service/` | Helper scripts for runit/s6/autostart |
| `~/.local/state/kestrel/` | Screen context, logs, and runtime state |

Force a service manager when detection is ambiguous:

```bash
curl -fsSL .../install.sh | KESTREL_SERVICE_MANAGER=openrc bash
# systemd, runit, openrc, dinit, s6, sysvinit, autostart
```

Non-systemd service logs go to `~/.local/state/kestrel/kestrel.log`.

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
kestrel run "<phrase>" [--dry-run] [OPTIONS]
kestrel status | pause | resume

  --config <FILE>     Use this configuration file instead of the default
  --no-config         Ignore configuration files
  --model-dir <DIR>   Directory containing the sherpa-onnx KWS model
  --device <NAME>     Input device name (case-insensitive substring)
  --terminal <NAME>   Terminal emulator to use (default: auto-detect)
  --threshold <0-1>   Wake-word confidence threshold (default 0.15)
  --energy-gate <RMS> Skip wake decoding below this RMS (0 disables, default 0.003)
  --cooldown <SECS>   Ignore repeated commands for this long (default 3)
  --wav <FILE>        Test a WAV file instead of listening to the microphone
  --dry-run           Detect and log, but do not execute skills or change state
  --seconds <N>       Calibration duration in seconds (default 3)
  --list-devices      List available audio input devices and exit
  --doctor            Check model, microphone, tools and listener setup
  --calibrate         Measure room noise and suggest an --energy-gate value
  --list-skills       List built-in and configured skills and exit
  --screen-context    Capture the screen once, OCR it and print the text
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
kestrel screen-context
kestrel calibrate
kestrel doctor
kestrel --list-devices
kestrel --device "USB" --dry-run
```

## Skills

Say **“Hey, Kestrel”**, then one of these within five seconds:

| Skill phrase | Action |
| --- | --- |
| open terminal / terminal | Open a terminal window running `$SHELL` |
| open browser / browser | Open the default browser |
| open files / file manager | Open `xdg-open $HOME` |
| lock screen / lock | Lock via `loginctl` or a local locker |
| play music / pause music / pause | Toggle playback via `playerctl` |
| next track / next song | Next track via `playerctl` |
| previous track / previous song | Previous track via `playerctl` |
| volume up / louder | Raise output volume 5% via `wpctl`/`pactl`/`amixer` |
| volume down / quieter | Lower output volume 5% |
| mute / unmute | Toggle output mute |
| take screenshot / screenshot | Capture to `~/Pictures/Screenshots/kestrel-<ns>.png` |
| what is on my screen / what's on my screen / look at screen / screen context | Capture once, OCR, copy text to clipboard |
| dictate / toggle dictation | Toggle Hex voice dictation |
| open hex | Start/show Hex |
| open opencode | Open OpenCode |
| continue opencode / resume opencode | Resume last OpenCode session |
| stop opencode | Interrupt active OpenCode responses |
| never mind / cancel | Cancel the listening window |

Skills are local and deterministic: no LLM call and no network request is made
by the built-in actions.

### Custom skills

Add `[[skills]]` sections to `~/.config/kestrel/config.toml`:

```toml
model_dir = "/home/me/.local/share/kestrel/models/sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01"
device = "USB"
wake_phrase = "Hey Kestrel"

[[skills]]
name = "notes"
phrase = "my notes"
command = "kitty -e nvim ~/notes.md"

[[skills]]
name = "lookup"
phrase = "lookup screen"
command = "my-local-helper \"$KESTREL_SCREEN_TEXT\""
needs_screen = true
```

- Custom phrases are tokenized at startup with the keyword model's vocabulary
  and added to the command stream.
- The `command` string runs detached through `/bin/sh -c` only when the phrase
  is recognized. Speech is never interpolated into the command string.
- Phrases must not duplicate built-in or other custom phrases.
- With `needs_screen = true`, Kestrel captures a fresh screenshot and runs OCR
  **only when that skill is invoked**, then exports:
  - `KESTREL_SCREENSHOT` — path to the PNG
  - `KESTREL_SCREEN_TEXT` — path to the OCR text file

### On-demand screen context

```bash
kestrel screen-context
```

This captures exactly one screenshot, runs `tesseract` when available, and
prints the OCR text. Files are saved to:

```text
$XDG_STATE_HOME/kestrel/screen-context/screen.png
$XDG_STATE_HOME/kestrel/screen-context/screen.txt
```

The voice phrases above do the same and copy OCR text to the clipboard via
`wl-copy` or `xclip`. No screen frames are captured while idle or while
listening for the wake phrase.

## Configuration

Default file: `~/.config/kestrel/config.toml` (or
`$XDG_CONFIG_HOME/kestrel/config.toml`). CLI flags override config values.
`KESTREL_CONFIG` selects another config file; `--no-config` ignores files.

```toml
model_dir = "/home/me/.local/share/kestrel/models/sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01"
device = "USB"
terminal = "kitty"
threshold = 0.15
energy_gate = 0.003
cooldown = 3
wake_phrase = "Hey Kestrel"
yield_to_hex = true
```

`yield_to_hex = false` disables yielding while Hex is recording.

## Listener control and diagnostics

```bash
kestrel status   # running/paused/stopped; exit 0 only when active
kestrel pause    # temporarily disable wake-word + skill detection
kestrel resume   # re-enable detection
```

Control uses tiny files in `$XDG_RUNTIME_DIR/kestrel` (override with
`KESTREL_RUNTIME_DIR`), with no socket or D-Bus dependency.

```bash
kestrel doctor              # model, mic, skills, screenshot/OCR/tools, service checks
kestrel calibrate           # 3-second quiet measurement + suggested energy_gate
kestrel calibrate --seconds 5
```

`doctor` fails only when required pieces (model, audio, skills) are broken;
missing optional tools are warnings.

## Why Kestrel is different

- **Local-first and private:** the fast path never calls a model or the network;
  screen context is opt-in per command.
- **Fast without screen streaming:** deterministic actions avoid the latency,
  cost, battery drain, and privacy exposure of continuous video agents.
- **Linux-native:** structured local tools (terminal launchers, `xdg-open`,
  `playerctl`, `wpctl`, `loginctl`, Wayland/X11 screenshot tools), not macOS
  accessibility scripting.
- **Tiny Blood binary:** no Electron, no Python runtime, no always-on heavy
  daemon; C is used only for audio capture and sherpa-onnx.
- **Extensible by plain files:** custom skill phrases and shell commands live in
  one TOML file.
- **Works everywhere Linux desktops run:** rootless systemd/runit/OpenRC/dinit/s6
  and XDG autostart support, verified releases, and offline operation.

## How it works

1. `miniaudio` (`native/audio.c`) captures microphone audio into a ring buffer;
   Blood polls it non-blockingly.
2. An RMS gate skips quiet audio and keeps a short preroll. Speech is fed to a
   sherpa-onnx keyword stream that listens for the wake phrase.
3. After wake, the notification countdown starts and the command keyword stream
   is fed for five seconds. The stream contains tokenized phrases for every
   built-in and custom skill.
4. A recognized keyword maps to a skill and runs locally: terminal/browser/file
   launchers, media/volume/lock tools, screenshot, on-demand screen context, or a
   detached custom command.
5. Hex dictation pauses wake-word reactions while Hex is recording. The main
   loop also reaps detached children and polls pause/resume state every 200 ms.

## Blood workspace

| File | Purpose |
| --- | --- |
| `main.blood` | listener loop, skill dispatch, CLI entrypoint |
| `config.blood` | config file and CLI parsing |
| `skills.blood` | built-in skill registry, custom `[[skills]]`, tokenization |
| `actions.blood`, `screen.blood` | local Linux actions, screenshot + on-demand OCR |
| `detector.blood`, `gate.blood`, `audio.blood`, `ffi.blood` | wake/skill keyword spotting, RMS gate, audio capture |
| `control.blood`, `diagnostics.blood`, `notify.blood` | pause/status control, doctor/calibrate, countdown notifications |
| `launcher.blood`, `opencode.blood`, `hex.blood`, `help.blood`, `wav.blood` | terminal launching, optional integrations, help, WAV tests |
| `native/audio.c`, `native/sherpa_shim.c`, `native/process.c` | minimal C boundary |

## Build

Builds run on GitHub Actions (Ubuntu 24.04, Blood 0.0.19, Clang). The workflow
fetches and verifies pinned native deps, runs `blood check`, 45 Blood tests,
shell service-manager tests, builds, packages, and publishes checksummed release
tarballs.

Local development:

```sh
export PATH="$HOME/.blood/bin:$PATH"
bash scripts/fetch-deps.sh
export BLOOD_CC="$PWD/tools/clang-wrap"
blood check
blood test
bash tests/service_managers_test.sh
blood build kestrel.main -o bin/kestrel
```

Release builds set `KESTREL_DEV_RPATH=0` so only `$ORIGIN`/`lib` RUNPATHs remain.

Push a tag to publish a release:

```sh
git tag v0.1.0
git push origin v0.1.0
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

- Built-in actions use fixed local commands and never send data over the network.
- Audio is processed locally by the offline keyword model.
- Screenshots/OCR run only on explicit screen-context commands and are stored in
  the local state directory.
- Custom skills are user-owned commands, like shell aliases; review your config.
- Release tarballs and native dependencies are checksum-verified.

## License

MIT — Copyright (c) 2026 Cseman Péter.

The wake-word model is
[`sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01`](https://github.com/k2-fsa/sherpa-onnx/releases/tag/kws-models)
and is licensed separately by its authors. miniaudio is public domain/MIT-0.
