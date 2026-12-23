#!/usr/bin/env bash
# Fetch and verify the native C dependencies used by the Blood build:
#   vendor/miniaudio.h                      microphone capture (miniaudio 0.11.26)
#   vendor/sherpa-onnx/include/c-api.h      streaming ASR C API
#   vendor/sherpa-onnx/lib/*.so             sherpa-onnx + onnxruntime shared libraries
#
# Every download and extracted file is checked against a pinned SHA-256.
set -euo pipefail

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
VENDOR="${ROOT}/vendor"
MINIAUDIO_TAG="${MINIAUDIO_TAG:-0.11.26}"
SHERPA_VERSION="${SHERPA_VERSION:-2.0.4}"
SHERPA_DIR="${VENDOR}/sherpa-onnx"

if [ "${MINIAUDIO_TAG}" = "0.11.26" ]; then
    MINIAUDIO_SHA256="${MINIAUDIO_SHA256:-6b376c7fbb1352ba1e0e432ab66069b335ea9405e45cb6c30b97ef0f3c9c3e0e}"
fi
if [ "${SHERPA_VERSION}" = "2.0.4" ]; then
    SHERPA_ARCHIVE_SHA256="${SHERPA_ARCHIVE_SHA256:-aa6c181dc00285bb56ad0c9d7dcce77e536d44e265f96cb87da29cc8761ab242}"
    SHERPA_CAPI_SHA256="${SHERPA_CAPI_SHA256:-584fab7e0a2e5efc2655fcf181f5949bf2fb506fbec0994c042cdf57b3ed277b}"
    SHERPA_CAPI_LIB_SHA256="${SHERPA_CAPI_LIB_SHA256:-601cc50a4d8c53db858e150dd2377b64a2be9016ce805b8acbfc54e1d47134e7}"
    SHERPA_ONNXRUNTIME_SHA256="${SHERPA_ONNXRUNTIME_SHA256:-4b3607aebd1784b26b6f9b20e4bd974c7ab8287043e4d095cb7d2cb40b5e566e}"
fi

need_hash() {
    local name="$1"
    if [ -z "${!name:-}" ]; then
        printf 'error: %s is unknown for the overridden version; set %s explicitly\n' "${name}" "${name}" >&2
        exit 1
    fi
}

verify_sha256() {
    local expected="$1"
    local file="$2"
    if ! printf '%s  %s\n' "${expected}" "${file}" | sha256sum -c - >/dev/null 2>&1; then
        printf 'checksum mismatch for %s (expected %s)\n' "${file}" "${expected}" >&2
        exit 1
    fi
}

need_hash MINIAUDIO_SHA256
need_hash SHERPA_ARCHIVE_SHA256
need_hash SHERPA_CAPI_SHA256
need_hash SHERPA_CAPI_LIB_SHA256
need_hash SHERPA_ONNXRUNTIME_SHA256
command -v sha256sum >/dev/null 2>&1 || {
    printf 'missing dependency: sha256sum (coreutils)\n' >&2
    exit 1
}

mkdir -p "${VENDOR}" "${SHERPA_DIR}/include" "${SHERPA_DIR}/lib"

if [ ! -s "${VENDOR}/miniaudio.h" ]; then
    printf 'Fetching miniaudio %s...\n' "${MINIAUDIO_TAG}"
    curl -fsSL "https://raw.githubusercontent.com/mackron/miniaudio/${MINIAUDIO_TAG}/miniaudio.h" \
        -o "${VENDOR}/miniaudio.h"
fi
verify_sha256 "${MINIAUDIO_SHA256}" "${VENDOR}/miniaudio.h"

SHERPA_CAPI="${SHERPA_DIR}/lib/libsherpa-onnx-c-api.so"
SHERPA_ONNX="${SHERPA_DIR}/lib/libonnxruntime.so"
SHERPA_HEADER="${SHERPA_DIR}/include/c-api.h"
if [ ! -s "${SHERPA_HEADER}" ] || [ ! -s "${SHERPA_CAPI}" ] || [ ! -s "${SHERPA_ONNX}" ]; then
    printf 'Fetching sherpa-onnx %s...\n' "${SHERPA_VERSION}"
    TMP_DIR="$(mktemp -d)"
    trap 'rm -rf "${TMP_DIR}"' EXIT
    ARCHIVE_NAME="sherpa-onnx-v${SHERPA_VERSION}-linux-x64-shared-lib"
    curl -fsSL "https://github.com/k2-fsa/sherpa-onnx/releases/download/v${SHERPA_VERSION}/${ARCHIVE_NAME}.tar.bz2" \
        -o "${TMP_DIR}/sherpa.tar.bz2"
    verify_sha256 "${SHERPA_ARCHIVE_SHA256}" "${TMP_DIR}/sherpa.tar.bz2"
    tar -xjf "${TMP_DIR}/sherpa.tar.bz2" -C "${TMP_DIR}"
    install -Dm755 "${TMP_DIR}/${ARCHIVE_NAME}/lib/libsherpa-onnx-c-api.so" "${SHERPA_CAPI}"
    install -Dm755 "${TMP_DIR}/${ARCHIVE_NAME}/lib/libonnxruntime.so" "${SHERPA_ONNX}"
    curl -fsSL "https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v${SHERPA_VERSION}/sherpa-onnx/c-api/c-api.h" \
        -o "${SHERPA_HEADER}"
    rm -rf "${TMP_DIR}"
    trap - EXIT
fi
verify_sha256 "${SHERPA_CAPI_SHA256}" "${SHERPA_HEADER}"
verify_sha256 "${SHERPA_CAPI_LIB_SHA256}" "${SHERPA_CAPI}"
verify_sha256 "${SHERPA_ONNXRUNTIME_SHA256}" "${SHERPA_ONNX}"

printf 'Native dependencies ready and verified under %s\n' "${VENDOR}"
