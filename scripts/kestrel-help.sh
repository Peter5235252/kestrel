#!/usr/bin/env bash
set -euo pipefail

clear

cat <<'HELP'
Kestrel - fast, local-first voice layer for Linux
=================================================

  Say "Hey Kestrel", then a skill phrase within five seconds.

Built-in skills
---------------
  "open terminal"              Open a terminal window
  "open browser"               Open the default browser
  "open files"                 Open the file manager at your home directory
  "lock screen"                Lock the desktop session
  "play music" / "pause music" Toggle media playback (playerctl)
  "next track" / "previous track"
  "volume up" / "volume down"  Change output volume
  "mute"                       Toggle mute
  "take screenshot"            Capture the screen to ~/Pictures/Screenshots
  "what is on my screen"       Capture the screen once, OCR it, copy text
  "what's on my screen"        Alias for on-demand screen context
  "dictate"                    Toggle Hex voice dictation
  "open hex"                   Open Hex
  "open opencode"              Open OpenCode
  "continue opencode"          Resume the last OpenCode session
  "stop opencode"              Interrupt active OpenCode responses
  "never mind" / "cancel"      Cancel the listening window

Custom skills
-------------
  Add [[skills]] sections to ~/.config/kestrel/config.toml:

    [[skills]]
    name = "notes"
    phrase = "my notes"
    command = "kitty -e nvim ~/notes.md"

  Set needs_screen = true to capture the screen once before the command runs.
  The command receives KESTREL_SCREENSHOT and KESTREL_SCREEN_TEXT env vars.

On-demand screen context
------------------------
  kestrel screen-context       Capture one screenshot and OCR it to stdout
  Screenshots and OCR text are stored in
  ~/.local/state/kestrel/screen-context/ (screen.png, screen.txt).

Listener control and diagnostics
--------------------------------
  kestrel status
  kestrel pause
  kestrel resume
  kestrel doctor
  kestrel calibrate
  kestrel --list-skills
  kestrel run "open terminal" --dry-run

Config and service
------------------
  ~/.config/kestrel/config.toml
  Installer detects systemd, runit, OpenRC, dinit, s6 or SysVinit, and falls
  back to an XDG desktop autostart entry. Set
  KESTREL_SERVICE_MANAGER=systemd|runit|openrc|dinit|s6|sysvinit|autostart
  overrides detection when running install.sh.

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

Audio and screen context stay local. Built-in skills use local Linux tools only;
the core daemon never sends audio or screen data over the network.
HELP

printf 'Press Enter to close...'
read -r _
