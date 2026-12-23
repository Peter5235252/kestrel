#!/usr/bin/env bash
# Integration test for on-demand screen context using stubbed grim + tesseract.
set -euo pipefail

BIN="${1:-./bin/kestrel}"
TMP="$(mktemp -d)"
trap 'rm -rf "${TMP}"' EXIT
mkdir -p "${TMP}/bin" "${TMP}/state"

cat > "${TMP}/bin/grim" <<'STUB'
#!/bin/sh
out="$1"
printf 'PNGDATA' > "${out}"
STUB
cat > "${TMP}/bin/tesseract" <<'STUB'
#!/bin/sh
printf 'Hello from the screen\n'
STUB
chmod +x "${TMP}/bin/grim" "${TMP}/bin/tesseract"

OUT="${TMP}/out.txt"
PATH="${TMP}/bin:/usr/bin:/bin" XDG_STATE_HOME="${TMP}/state" \
    "${BIN}" --no-config screen-context > "${OUT}"

grep -q "Hello from the screen" "${OUT}" || { echo 'OCR text missing from output' >&2; exit 1; }
[ -s "${TMP}/state/kestrel/screen-context/screen.png" ] || { echo 'screenshot file missing' >&2; exit 1; }
grep -q "Hello from the screen" "${TMP}/state/kestrel/screen-context/screen.txt" || { echo 'OCR file missing text' >&2; exit 1; }
printf 'screen-context test passed\n'
