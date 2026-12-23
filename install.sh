#!/usr/bin/env bash
set -euo pipefail

REPO="${KESTREL_REPO:-Peter5235252/kestrel}"
MODEL_NAME="sherpa-onnx-x-asr-480ms-streaming-zipformer-transducer-zh-en-punct-int8-2026-06-05"
MODEL_URL="https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/${MODEL_NAME}.tar.bz2"
MODEL_SHA256="fa5f63d618e5a01526e275a358bb7772e403f84808a4769fba52cffd8160bf74"

BIN_DIR="${HOME}/.local/bin"
LIB_DIR="${HOME}/.local/lib/kestrel"
DATA_HOME="${XDG_DATA_HOME:-${HOME}/.local/share}"
MODEL_ROOT="${DATA_HOME}/kestrel/asr-models"
MODEL_DIR="${MODEL_ROOT}/${MODEL_NAME}"
MAN_DIR="${DATA_HOME}/man/man1"

need() {
    command -v "$1" >/dev/null 2>&1 || {
        printf 'missing dependency: %s\n' "$1" >&2
        exit 1
    }
}

need curl
need tar
need sha256sum

verify_sha256() {
    local expected="$1"
    local file="$2"
    if ! printf '%s  %s\n' "$expected" "$file" | sha256sum -c - >/dev/null 2>&1; then
        printf 'checksum mismatch for %s (expected %s)\n' "$file" "$expected" >&2
        exit 1
    fi
}

# The binary auto-detects a supported terminal emulator at launch time.
terminal_found=0
for terminal in \
    xdg-terminal-exec kitty ghostty alacritty konsole gnome-terminal wezterm \
    ptyxis foot xfce4-terminal tilix terminator xterm x-terminal-emulator; do
    if command -v "$terminal" >/dev/null 2>&1; then
        terminal_found=1
        break
    fi
done
if [ "$terminal_found" -eq 0 ]; then
    printf 'warning: no supported terminal emulator found in PATH.\n' >&2
    printf 'Install kitty, Ghostty, Alacritty, Konsole, GNOME Terminal, WezTerm, foot, or another supported terminal.\n' >&2
    printf 'You can also set KESTREL_TERMINAL or pass --terminal to the service.\n' >&2
fi
mkdir -p "$BIN_DIR" "$LIB_DIR" "$MODEL_ROOT"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

printf 'Downloading the latest kestrel release...\n'
ASSET_URL="$(
    curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
        | grep -o 'https://[^"]*x86_64-linux\.tar\.gz' \
        | head -n 1
)"

if [ -z "$ASSET_URL" ]; then
    printf 'No x86_64 release asset found for %s.\n' "$REPO" >&2
    printf 'Run the Build workflow on GitHub first.\n' >&2
    exit 1
fi

ASSET_NAME="${ASSET_URL##*/}"
curl -fsSL "$ASSET_URL" -o "${TMP_DIR}/${ASSET_NAME}"
if curl -fsSL "${ASSET_URL}.sha256" -o "${TMP_DIR}/${ASSET_NAME}.sha256"; then
    (cd "$TMP_DIR" && sha256sum -c "${ASSET_NAME}.sha256")
else
    printf 'Release checksum missing for %s; refusing to install unverified binary.\n' "$ASSET_NAME" >&2
    exit 1
fi
tar -xzf "${TMP_DIR}/${ASSET_NAME}" -C "$TMP_DIR"
install -Dm755 "${TMP_DIR}/kestrel" "${BIN_DIR}/kestrel"
if [ -f "${TMP_DIR}/kestrel-help" ]; then
    install -Dm755 "${TMP_DIR}/kestrel-help" "${BIN_DIR}/kestrel-help"
fi
if [ -d "${TMP_DIR}/lib" ]; then
    install -Dm755 "${TMP_DIR}"/lib/*.so* "${LIB_DIR}/"
fi
if [ -f "${TMP_DIR}/lib/hex" ]; then
    install -Dm755 "${TMP_DIR}/lib/hex" "${LIB_DIR}/hex"
fi
if [ -f "${TMP_DIR}/HEX-LICENSE" ]; then
    install -Dm644 "${TMP_DIR}/HEX-LICENSE" "${LIB_DIR}/HEX-LICENSE"
fi
if [ -f "${TMP_DIR}/HEX-THIRD-PARTY-NOTICES.md" ]; then
    install -Dm644 "${TMP_DIR}/HEX-THIRD-PARTY-NOTICES.md" "${LIB_DIR}/HEX-THIRD-PARTY-NOTICES.md"
fi
if [ -f "${TMP_DIR}/kestrel.1" ]; then
    install -Dm644 "${TMP_DIR}/kestrel.1" "${MAN_DIR}/kestrel.1"
fi

if [ ! -f "${MODEL_DIR}/tokens.txt" ]; then
    printf 'Downloading the 2026 streaming ASR model...\n'
    curl -fsSL "$MODEL_URL" -o "${TMP_DIR}/model.tar.bz2"
    verify_sha256 "$MODEL_SHA256" "${TMP_DIR}/model.tar.bz2"
    tar -xjf "${TMP_DIR}/model.tar.bz2" -C "$MODEL_ROOT"
else
    printf 'Streaming ASR model already present.\n'
fi

if [ ! -f "${TMP_DIR}/service-managers.sh" ]; then
    printf 'Release is missing service-managers.sh; cannot install the service.\n' >&2
    exit 1
fi
# shellcheck source=/dev/null
. "${TMP_DIR}/service-managers.sh"

SERVICE_MANAGER="$(detect_service_manager)"
printf 'Installing service for: %s\n' "$(service_manager_label "${SERVICE_MANAGER}")"
if ! install_service_manager "${SERVICE_MANAGER}" "${BIN_DIR}/kestrel" "${MODEL_DIR}" "${REPO}"; then
    printf 'Could not install the %s service.\n' "${SERVICE_MANAGER}" >&2
    exit 1
fi
INSTALLED_MANAGER="${KESTREL_INSTALLED_MANAGER:-${SERVICE_MANAGER}}"

printf '\nInstalled.\n'
printf '  binary:  %s\n' "${BIN_DIR}/kestrel"
printf '  help:    %s\n' "${BIN_DIR}/kestrel-help"
printf '  man:     %s\n' "${MAN_DIR}/kestrel.1"
printf '  libs:    %s\n' "${LIB_DIR}"
if [ -x "${LIB_DIR}/hex" ]; then
    printf '  hex:     %s (bundled dictation)\n' "${LIB_DIR}/hex"
fi
printf '  asr:     %s\n' "${MODEL_DIR}"
printf '  service: %s\n' "$(service_manager_label "${INSTALLED_MANAGER}")"
printf '\nService control:\n'
service_control_hint "${INSTALLED_MANAGER}"
printf '\nSay "Hey, Kestrel" and then a skill phrase such as "open terminal", "what is on my screen", "take screenshot", "lock screen", or a custom skill within 5 seconds; "never mind" cancels.\n'
