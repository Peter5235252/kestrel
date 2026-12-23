#!/usr/bin/env bash
set -euo pipefail

clear

cat <<'HELP'
Kestrel - fast, local-first voice layer for Linux (X11 + Wayland)
================================================================

  Say "Hey Kestrel", then a skill phrase or natural request within five seconds.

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
  "dictate" / "open hex"         Optional Hex integration
  "open opencode" / "continue opencode" / "stop opencode"
  "never mind" / "cancel"        Cancel the listening window

Natural requests
----------------
  "focus firefox" / "switch to firefox" / "go to files"
  "type hello world"             Inject text via wtype/xdotool/ydotool

Optional planner
----------------
  Set planner_command in ~/.config/kestrel/config.toml. The command receives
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
