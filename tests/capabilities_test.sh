#!/usr/bin/env bash
# Tests for deterministic folder/app creation, opening, chaining, and bundled Hex lookup.
set -euo pipefail

BIN="${1:-./bin/kestrel}"
TMP="$(mktemp -d)"
trap 'rm -rf "${TMP}"' EXIT
mkdir -p "${TMP}/bin" "${TMP}/home" "${TMP}/data/applications" "${TMP}/docs" "${TMP}/downloads" "${TMP}/desktop" "${TMP}/state"
: > "${TMP}/calls.log"
export STUB_LOG="${TMP}/calls.log"

stub() {
    local name="$1"
    cat > "${TMP}/bin/${name}" <<STUB
#!/bin/sh
printf '%s %s\\n' "${name}" "\$*" >> "\${STUB_LOG}"
exit 0
STUB
    chmod +x "${TMP}/bin/${name}"
}

cat > "${TMP}/bin/xdg-user-dir" <<STUB
#!/bin/sh
case "\${1:-}" in
  DOWNLOAD) printf '%s\\n' "${TMP}/downloads" ;;
  DOCUMENTS) printf '%s\\n' "${TMP}/docs" ;;
  DESKTOP) printf '%s\\n' "${TMP}/desktop" ;;
  *) printf '%s\\n' "${TMP}/home" ;;
esac
STUB
chmod +x "${TMP}/bin/xdg-user-dir"
stub xdg-open
stub gtk-launch

cat > "${TMP}/data/applications/foo.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Foo App
Exec=foo-bin --flag
DESKTOP

# Bundled Hex lookup: no hex on PATH, only ~/.local/lib/kestrel/hex.
mkdir -p "${TMP}/home/.local/lib/kestrel"
cat > "${TMP}/home/.local/lib/kestrel/hex" <<STUB
#!/bin/sh
printf 'hex %s\\n' "\$*" >> "\${STUB_LOG}"
if [ "\${1:-}" = "dictation" ] && [ "\${2:-}" = "toggle" ]; then
  printf 'dictating\\n'
  exit 0
fi
exit 0
STUB
chmod +x "${TMP}/home/.local/lib/kestrel/hex"

run_k() {
    env -u KESTREL_HEX \
        HOME="${TMP}/home" \
        XDG_DATA_HOME="${TMP}/data" \
        XDG_DATA_DIRS="/nonexistent" \
        XDG_STATE_HOME="${TMP}/state" \
        PATH="${TMP}/bin:/usr/bin:/bin" \
        "${BIN}" --no-config run "$1" 2>&1
}

# 1. Open a known folder (localized via xdg-user-dir).
OUT="$(run_k "open folder downloads")"
printf '%s\n' "${OUT}" | grep -q "Opened folder ${TMP}/downloads" || { echo "open folder failed: ${OUT}" >&2; exit 1; }
grep -q "xdg-open ${TMP}/downloads" "${TMP}/calls.log" || { echo "xdg-open folder not called" >&2; exit 1; }

# 2. Create a folder in a named place.
OUT="$(run_k "create folder test notes in documents")"
[ -d "${TMP}/docs/test notes" ] || { echo "folder not created: ${OUT}" >&2; exit 1; }
printf '%s\n' "${OUT}" | grep -q "Created folder ${TMP}/docs/test notes" || { echo "create folder output missing: ${OUT}" >&2; exit 1; }

# 2b. "and" inside a folder name must not split the command.
OUT="$(run_k "create folder research and development")"
[ -d "${TMP}/home/research and development" ] || { echo "folder with and was split: ${OUT}" >&2; exit 1; }

# 3. Open an installed desktop application.
OUT="$(run_k "open app foo app")"
printf '%s\n' "${OUT}" | grep -q "Opened application Foo App" || { echo "open app failed: ${OUT}" >&2; exit 1; }
grep -q "gtk-launch foo" "${TMP}/calls.log" || { echo "gtk-launch not called" >&2; exit 1; }

# 4. Chain two deterministic commands in one utterance.
OUT="$(run_k "create folder chain-test in documents and open folder documents")"
[ -d "${TMP}/docs/chain-test" ] || { echo "chain create folder failed: ${OUT}" >&2; exit 1; }
grep -q "xdg-open ${TMP}/docs" "${TMP}/calls.log" || { echo "chain open folder not called: ${OUT}" >&2; exit 1; }

# 5. Dictate uses the bundled Hex binary, not a separate PATH install.
OUT="$(run_k "dictate")"
printf '%s\n' "${OUT}" | grep -q "dictating" || { echo "dictate failed: ${OUT}" >&2; exit 1; }
grep -q "hex dictation toggle" "${TMP}/calls.log" || { echo "bundled hex was not invoked" >&2; exit 1; }

printf 'capabilities tests passed\n'
