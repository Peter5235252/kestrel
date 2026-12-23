#!/usr/bin/env bash
# Integration tests for planner JSON bridge and X11/Wayland desktop adapters using stubs.
set -euo pipefail

BIN="${1:-./bin/kestrel}"
TMP="$(mktemp -d)"
trap 'rm -rf "${TMP}"' EXIT
mkdir -p "${TMP}/bin" "${TMP}/state"
: > "${TMP}/calls.log"

stub() {
    local name="$1"
    cat > "${TMP}/bin/${name}" <<STUB
#!/bin/sh
printf '%s %s\\n' "${name}" "\$*" >> "\${STUB_LOG}"
exit 0
STUB
    chmod +x "${TMP}/bin/${name}"
}
export STUB_LOG="${TMP}/calls.log"

# Planner bridge: transcript is passed via KESTREL_TRANSCRIPT and JSON is executed.
cat > "${TMP}/planner.sh" <<'PLANNER'
#!/bin/sh
printf '{"action":"notify","text":"planned: %s"}' "$KESTREL_TRANSCRIPT"
PLANNER
chmod +x "${TMP}/planner.sh"
cat > "${TMP}/config.toml" <<CONFIG
planner_command = "${TMP}/planner.sh"
CONFIG
OUT="$(PATH="${TMP}/bin:/usr/bin:/bin" XDG_STATE_HOME="${TMP}/state" "${BIN}" --config "${TMP}/config.toml" run "do something" 2>&1)"
printf '%s\n' "${OUT}" | grep -q "planned: do something" || { echo "planner transcript/notify failed: ${OUT}" >&2; exit 1; }

# Worker mode runs the planner off the audio loop and reports the planned message.
OUT="$(PATH="${TMP}/bin:/usr/bin:/bin" XDG_STATE_HOME="${TMP}/state" "${BIN}" --config "${TMP}/config.toml" --execute "do something" 2>&1)"
printf '%s\n' "${OUT}" | grep -q "planned: do something" || { echo "worker planner failed: ${OUT}" >&2; exit 1; }

# X11 window focus via wmctrl.
stub wmctrl
OUT="$(PATH="${TMP}/bin:/usr/bin:/bin" DISPLAY=:0 "${BIN}" --no-config run "focus firefox" 2>&1)"
printf '%s\n' "${OUT}" | grep -q "focused window matching" || { echo "focus_window failed: ${OUT}" >&2; exit 1; }
grep -q "wmctrl -a firefox" "${TMP}/calls.log" || { echo "wmctrl not called" >&2; exit 1; }

# Wayland window focus via swaymsg.
stub swaymsg
OUT="$(PATH="${TMP}/bin:/usr/bin:/bin" WAYLAND_DISPLAY=wayland-test "${BIN}" --no-config run "focus chromium" 2>&1)"
printf '%s\n' "${OUT}" | grep -q "focused window matching" || { echo "sway focus failed: ${OUT}" >&2; exit 1; }
grep -q 'swaymsg \[title="chromium"\] focus' "${TMP}/calls.log" || { echo "swaymsg not called" >&2; exit 1; }
rm -f "${TMP}/bin/swaymsg"

# Wayland text injection via wtype.
stub wtype
OUT="$(PATH="${TMP}/bin:/usr/bin:/bin" WAYLAND_DISPLAY=wayland-test "${BIN}" --no-config run "type hello world" 2>&1)"
printf '%s\n' "${OUT}" | grep -q "typed text" || { echo "type_text failed: ${OUT}" >&2; exit 1; }
grep -q "wtype -- hello world" "${TMP}/calls.log" || { echo "wtype not called" >&2; exit 1; }

# Window control skills via x11/wmctrl.
stub xdotool
OUT="$(PATH="${TMP}/bin:/usr/bin:/bin" DISPLAY=:0 "${BIN}" --no-config run "next window" 2>&1)"
printf '%s\n' "${OUT}" | grep -q "next window" || { echo "next window failed: ${OUT}" >&2; exit 1; }
grep -q "xdotool key alt+Tab" "${TMP}/calls.log" || { echo "xdotool cycle not called" >&2; exit 1; }
OUT="$(PATH="${TMP}/bin:/usr/bin:/bin" DISPLAY=:0 "${BIN}" --no-config run "close window" 2>&1)"
printf '%s\n' "${OUT}" | grep -q "close window" || { echo "close window failed: ${OUT}" >&2; exit 1; }
grep -q "xdotool key alt+F4" "${TMP}/calls.log" || { echo "xdotool close not called" >&2; exit 1; }

# Detached action worker mode: deterministic leading skills run without a planner.
OUT="$(PATH="${TMP}/bin:/usr/bin:/bin" XDG_STATE_HOME="${TMP}/state" "${BIN}" --no-config --dry-run --execute "open terminal" 2>&1)"
printf '%s\n' "${OUT}" | grep -q "dry run: would open a terminal" || { echo "execute skill failed: ${OUT}" >&2; exit 1; }

# A generic word buried in a sentence must not trigger a skill; with no planner
# it is reported as unmatched and exits non-zero instead of silently doing nothing.
if OUT="$(PATH="${TMP}/bin:/usr/bin:/bin" XDG_STATE_HOME="${TMP}/state" "${BIN}" --no-config --execute "what is my browser" 2>&1)"; then
    echo "unmatched execute unexpectedly succeeded: ${OUT}" >&2
    exit 1
fi
printf '%s\n' "${OUT}" | grep -q "unmatched: what is my browser" || { echo "unmatched feedback missing: ${OUT}" >&2; exit 1; }

printf 'planner/desktop tests passed\n'
