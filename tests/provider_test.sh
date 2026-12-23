#!/usr/bin/env bash
# Tests built-in model providers against a local mock HTTP server.
set -euo pipefail

BIN="${1:-./bin/kestrel}"
TMP="$(mktemp -d)"
SERVER_PID=""
cleanup() {
    if [ -n "${SERVER_PID}" ]; then kill "${SERVER_PID}" 2>/dev/null || true; fi
    rm -rf "${TMP}"
}
trap cleanup EXIT

cat > "${TMP}/server.py" <<'PY'
import http.server, json, sys
port_file, log_file = sys.argv[1], sys.argv[2]

class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass
    def do_POST(self):
        n = int(self.headers.get('Content-Length', '0'))
        body = self.rfile.read(n).decode('utf-8', 'replace')
        with open(log_file, 'a') as f:
            f.write(json.dumps({"path": self.path, "headers": dict(self.headers), "body": body}) + "\n")
        if '/chat/completions' in self.path:
            content = '{"action":"notify","text":"provider action"}'
            response = {"choices": [{"message": {"content": content}}]}
        elif '/messages' in self.path:
            content = '{"action":"notify","text":"anthropic action"}'
            response = {"content": [{"type": "text", "text": content}]}
        elif ':generateContent' in self.path:
            content = '{"action":"notify","text":"gemini action"}'
            response = {"candidates": [{"content": {"parts": [{"text": content}]}}]}
        else:
            response = {"error": "unknown path"}
        data = json.dumps(response).encode()
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(data)))
        self.end_headers()
        self.wfile.write(data)

server = http.server.HTTPServer(('127.0.0.1', 0), Handler)
with open(port_file, 'w') as f:
    f.write(str(server.server_port))
server.serve_forever()
PY

python3 "${TMP}/server.py" "${TMP}/port" "${TMP}/requests.log" &
SERVER_PID=$!
for _ in $(seq 1 50); do
    if [ -s "${TMP}/port" ]; then break; fi
    sleep 0.1
done
[ -s "${TMP}/port" ] || { echo "mock provider server did not start" >&2; exit 1; }
PORT="$(cat "${TMP}/port")"

run_provider_case() {
    local name="$1"
    local config="$2"
    local expected="$3"
    shift 3
    local out
    out="$("$@" "${BIN}" --config "${config}" run "please do the thing" 2>&1)"
    printf '%s\n' "${out}" | grep -q "${expected}" || {
        echo "${name} failed: ${out}" >&2
        exit 1
    }
}

# 1. OpenAI-compatible provider + bearer auth.
cat > "${TMP}/openai.toml" <<EOF
asr_model_dir = ""
model_provider = "openai"
model_name = "gpt-test"
model_base_url = "http://127.0.0.1:${PORT}/v1"
model_api_key_env = "TEST_OPENAI_KEY"
EOF
run_provider_case "openai" "${TMP}/openai.toml" "planner: provider action" env TEST_OPENAI_KEY=secret-openai
grep -q '"Authorization": "Bearer secret-openai"' "${TMP}/requests.log" || { echo "OpenAI bearer header missing" >&2; exit 1; }
grep -q 'gpt-test' "${TMP}/requests.log" || { echo "OpenAI model missing" >&2; exit 1; }
grep -q 'please do the thing' "${TMP}/requests.log" || { echo "OpenAI transcript missing" >&2; exit 1; }

# 2. Anthropic Messages API.
cat > "${TMP}/anthropic.toml" <<EOF
asr_model_dir = ""
model_provider = "anthropic"
model_name = "claude-test"
model_base_url = "http://127.0.0.1:${PORT}"
model_api_key_env = "TEST_ANTHROPIC_KEY"
EOF
run_provider_case "anthropic" "${TMP}/anthropic.toml" "planner: anthropic action" env TEST_ANTHROPIC_KEY=secret-anthropic
grep -q 'secret-anthropic' "${TMP}/requests.log" || { echo "Anthropic key header missing" >&2; exit 1; }
grep -q '2026-10-21' "${TMP}/requests.log" || { echo "Anthropic version header missing" >&2; exit 1; }
grep -q 'claude-test' "${TMP}/requests.log" || { echo "Anthropic model missing" >&2; exit 1; }

# 3. Gemini generateContent API.
cat > "${TMP}/gemini.toml" <<EOF
asr_model_dir = ""
model_provider = "gemini"
model_name = "gemini-test"
model_base_url = "http://127.0.0.1:${PORT}"
model_api_key_env = "TEST_GEMINI_KEY"
EOF
run_provider_case "gemini" "${TMP}/gemini.toml" "planner: gemini action" env TEST_GEMINI_KEY=secret-gemini
grep -q '/v1beta/models/gemini-test:generateContent' "${TMP}/requests.log" || { echo "Gemini endpoint missing" >&2; exit 1; }
grep -q 'secret-gemini' "${TMP}/requests.log" || { echo "Gemini key header missing" >&2; exit 1; }

# 4. DeepSeek default model on an OpenAI-compatible base without /v1.
cat > "${TMP}/deepseek.toml" <<EOF
asr_model_dir = ""
model_provider = "deepseek"
model_base_url = "http://127.0.0.1:${PORT}"
model_api_key_env = "TEST_DEEPSEEK_KEY"
EOF
run_provider_case "deepseek" "${TMP}/deepseek.toml" "planner: provider action" env TEST_DEEPSEEK_KEY=secret-deepseek
grep -q 'deepseek-flash' "${TMP}/requests.log" || { echo "DeepSeek default model missing" >&2; exit 1; }

# 5. Local Ollama-compatible endpoint with no API key.
cat > "${TMP}/ollama.toml" <<EOF
asr_model_dir = ""
model_provider = "ollama"
model_name = "qwen3:8b"
model_base_url = "http://127.0.0.1:${PORT}/v1"
EOF
run_provider_case "ollama" "${TMP}/ollama.toml" "planner: provider action" env -u TEST_OPENAI_KEY

# 6. None means no model/planner call at all.
cat > "${TMP}/none.toml" <<EOF
asr_model_dir = ""
model_provider = "none"
EOF
BEFORE="$(wc -l < "${TMP}/requests.log")"
if env -u TEST_OPENAI_KEY "${BIN}" --config "${TMP}/none.toml" run "please do the thing" >/dev/null 2>&1; then
    echo "none provider unexpectedly handled the request" >&2
    exit 1
fi
AFTER="$(wc -l < "${TMP}/requests.log")"
[ "${BEFORE}" = "${AFTER}" ] || { echo "none provider made a request" >&2; exit 1; }

# 7. Missing API key is reported without crashing.
cat > "${TMP}/missing-key.toml" <<EOF
asr_model_dir = ""
model_provider = "openai"
model_base_url = "http://127.0.0.1:${PORT}/v1"
EOF
OUT="$(env -u OPENAI_API_KEY "${BIN}" --config "${TMP}/missing-key.toml" run "please do the thing" 2>&1 || true)"
printf '%s\n' "${OUT}" | grep -q "API key environment variable OPENAI_API_KEY is not set" || {
    echo "missing key error not reported: ${OUT}" >&2
    exit 1
}

printf 'provider tests passed\n'
