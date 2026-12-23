#!/usr/bin/env bash
# Fetch and cryptographically verify the pinned Hex Linux binary that Kestrel
# bundles for local dictation. Hex is MIT-licensed; see packaging/hex/.
#
# Usage: scripts/fetch-hex.sh [OUTPUT_PATH]
# The verified binary is cached under build/hex-cache/ so repeat builds skip the
# 150 MB download. The Anomaly release-service signature is always verified.
set -euo pipefail

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
OUT="${1:-${ROOT}/dist/lib/hex}"
CACHE_DIR="${ROOT}/build/hex-cache"
CACHE="${CACHE_DIR}/hex"

HEX_VERSION="3.9.1"
HEX_SIZE="151335264"
HEX_SHA256="c954afdfa9cc596fe56c4b8cd4f7c48a72544ff62c453c1ab85669a2d8a5889e"
HEX_URL="https://anoma.ly/release/hex/files/${HEX_SHA256}/hex"
HEX_SIG_URL="https://anoma.ly/release/hex/files/1eff14088292f7e09c71d2d8229981f7939ad786b8ffe9299c00bd1b4008c5cb/hex.sig"
HEX_SIG_SHA256="1eff14088292f7e09c71d2d8229981f7939ad786b8ffe9299c00bd1b4008c5cb"
HEX_PUBLIC_KEY="MCowBQYDK2VwAyEAv60C5iII/xRLXJ0hx+ecfBbGkEKZpDfYVzAwB81P99g="

for tool in curl sha256sum openssl jq; do
    command -v "$tool" >/dev/null 2>&1 || {
        printf 'missing dependency: %s\n' "$tool" >&2
        exit 1
    }
done

mkdir -p "${CACHE_DIR}" "$(dirname -- "${OUT}")"
TMP="$(mktemp -d)"
trap 'rm -rf "${TMP}"' EXIT

sha_of() { sha256sum "$1" | awk '{ print $1 }'; }

if [ -s "${CACHE}" ] && [ "$(sha_of "${CACHE}")" = "${HEX_SHA256}" ]; then
    BIN="${CACHE}"
else
    printf 'Fetching Hex %s (bundled dictation)...\n' "${HEX_VERSION}"
    rm -f "${CACHE}.part"
    curl -fsSL --proto '=https' --proto-redir '=https' --max-time 600 "${HEX_URL}" -o "${CACHE}.part"
    test "$(wc -c < "${CACHE}.part" | tr -d ' ')" = "${HEX_SIZE}" || { printf 'Hex download has the wrong size\n' >&2; exit 1; }
    test "$(sha_of "${CACHE}.part")" = "${HEX_SHA256}" || { printf 'Hex checksum mismatch\n' >&2; exit 1; }
    mv "${CACHE}.part" "${CACHE}"
    BIN="${CACHE}"
fi

printf 'Verifying Hex %s release signature...\n' "${HEX_VERSION}"
curl -fsSL --proto '=https' --proto-redir '=https' --max-time 60 "${HEX_SIG_URL}" -o "${TMP}/hex.sig"
test "$(wc -c < "${TMP}/hex.sig" | tr -d ' ')" = "64" || { printf 'Hex signature has the wrong size\n' >&2; exit 1; }
test "$(sha_of "${TMP}/hex.sig")" = "${HEX_SIG_SHA256}" || { printf 'Hex signature checksum mismatch\n' >&2; exit 1; }
printf -- '-----BEGIN PUBLIC KEY-----\n%s\n-----END PUBLIC KEY-----\n' "${HEX_PUBLIC_KEY}" > "${TMP}/signing.pem"
printf 'anomaly.hex.linux-artifact.v1\n%s\n' "${HEX_SHA256}" > "${TMP}/signed"
openssl pkeyutl -verify -rawin -pubin -inkey "${TMP}/signing.pem" -in "${TMP}/signed" -sigfile "${TMP}/hex.sig" >/dev/null 2>&1 || {
    printf 'Hex release signature does not verify; refusing to bundle it\n' >&2
    exit 1
}

install -Dm755 "${BIN}" "${OUT}"
REPORTED="$("${OUT}" --version 2>/dev/null | awk 'NF { value=$NF } END { print value }')" || true
if [ -n "${REPORTED}" ] && [ "${REPORTED}" != "${HEX_VERSION}" ]; then
    printf 'Bundled Hex reported version "%s" (expected %s)\n' "${REPORTED}" "${HEX_VERSION}" >&2
    exit 1
fi
if [ -z "${REPORTED}" ]; then
    printf 'note: Hex cannot run on this build host (missing desktop libraries?); checksum and signature verified\n'
fi
printf 'Bundled Hex %s ready at %s\n' "${HEX_VERSION}" "${OUT}"
