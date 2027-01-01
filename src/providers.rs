/// Built-in model providers: OpenAI, Anthropic, Gemini, DeepSeek, OpenRouter,
/// other OpenAI-compatible APIs, and local OpenAI-compatible servers.
use crate::config::Config;
use crate::skills::Skill;
use crate::util;
use std::env;
use std::fs;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderProtocol {
    None,
    OpenAiChat,
    Anthropic,
    Gemini,
}

#[derive(Clone, Debug)]
pub struct ProviderSpec {
    pub name: String,
    pub protocol: ProviderProtocol,
    pub base_url: String,
    pub model: String,
    pub key_env: String,
    pub requires_key: bool,
    pub local: bool,
}

pub fn normalize_provider_name(value: &str) -> String {
    let lower = value.trim().to_lowercase();
    match lower.as_str() {
        "gpt" | "chatgpt" => "openai".to_string(),
        "claude" => "anthropic".to_string(),
        "google" | "google_ai" => "gemini".to_string(),
        "openai-compatible" | "openai_compat" | "compatible" => "openai_compatible".to_string(),
        "llama.cpp" | "llama_cpp" | "llama-server" => "llamacpp".to_string(),
        "lm-studio" | "lm_studio" => "lmstudio".to_string(),
        "local" => "ollama".to_string(),
        "off" | "disabled" => "none".to_string(),
        _ => lower,
    }
}

fn spec_with(
    name: &str,
    protocol: ProviderProtocol,
    base_url: &str,
    model: &str,
    key_env: &str,
    requires_key: bool,
    local: bool,
) -> ProviderSpec {
    ProviderSpec {
        name: name.to_string(),
        protocol,
        base_url: base_url.to_string(),
        model: model.to_string(),
        key_env: key_env.to_string(),
        requires_key,
        local,
    }
}

fn default_spec(provider: &str) -> Result<ProviderSpec, String> {
    use ProviderProtocol::*;
    let spec = match provider {
        "none" => spec_with("none", None, "", "", "", false, true),
        "openai" => spec_with(
            "openai",
            OpenAiChat,
            "https://api.openai.com/v1",
            "gpt-6.2-sol",
            "OPENAI_API_KEY",
            true,
            false,
        ),
        "anthropic" => spec_with(
            "anthropic",
            Anthropic,
            "https://api.anthropic.com",
            "claude-sonnet-5-6",
            "ANTHROPIC_API_KEY",
            true,
            false,
        ),
        "gemini" => spec_with(
            "gemini",
            Gemini,
            "https://generativelanguage.googleapis.com",
            "gemini-4-hydrogen",
            "GEMINI_API_KEY",
            true,
            false,
        ),
        "deepseek" => spec_with(
            "deepseek",
            OpenAiChat,
            "https://api.deepseek.com",
            "deepseek-flash",
            "DEEPSEEK_API_KEY",
            true,
            false,
        ),
        "openrouter" => spec_with(
            "openrouter",
            OpenAiChat,
            "https://openrouter.ai/api/v1",
            "deepseek/deepseek-v4.1-flash",
            "OPENROUTER_API_KEY",
            true,
            false,
        ),
        "groq" => spec_with(
            "groq",
            OpenAiChat,
            "https://api.groq.com/openai/v1",
            "",
            "GROQ_API_KEY",
            true,
            false,
        ),
        "together" => spec_with(
            "together",
            OpenAiChat,
            "https://api.together.xyz/v1",
            "",
            "TOGETHER_API_KEY",
            true,
            false,
        ),
        "fireworks" => spec_with(
            "fireworks",
            OpenAiChat,
            "https://api.fireworks.ai/inference/v1",
            "",
            "FIREWORKS_API_KEY",
            true,
            false,
        ),
        "mistral" => spec_with(
            "mistral",
            OpenAiChat,
            "https://api.mistral.ai/v1",
            "",
            "MISTRAL_API_KEY",
            true,
            false,
        ),
        "xai" => spec_with(
            "xai",
            OpenAiChat,
            "https://api.x.ai/v1",
            "",
            "XAI_API_KEY",
            true,
            false,
        ),
        "cerebras" => spec_with(
            "cerebras",
            OpenAiChat,
            "https://api.cerebras.ai/v1",
            "",
            "CEREBRAS_API_KEY",
            true,
            false,
        ),
        "openai_compatible" => {
            spec_with("openai_compatible", OpenAiChat, "", "", "", false, false)
        }
        "ollama" => spec_with(
            "ollama",
            OpenAiChat,
            "http://localhost:11434/v1",
            "qwen3:8b",
            "",
            false,
            true,
        ),
        "lmstudio" => spec_with(
            "lmstudio",
            OpenAiChat,
            "http://localhost:1234/v1",
            "",
            "",
            false,
            true,
        ),
        "llamacpp" => spec_with(
            "llamacpp",
            OpenAiChat,
            "http://localhost:8080/v1",
            "local-model",
            "",
            false,
            true,
        ),
        "vllm" => spec_with(
            "vllm",
            OpenAiChat,
            "http://localhost:8000/v1",
            "",
            "",
            false,
            true,
        ),
        _ => {
            return Err(format!(
                "unknown model_provider '{}'. Use none, openai, anthropic, gemini, deepseek, openrouter, groq, together, fireworks, mistral, xai, cerebras, openai_compatible, ollama, lmstudio, llamacpp or vllm.",
                provider
            ))
        }
    };
    Ok(spec)
}

pub fn resolve_provider(cfg: &Config) -> Result<ProviderSpec, String> {
    let provider = normalize_provider_name(&cfg.model_provider);
    let spec = default_spec(&provider)?;
    if spec.protocol == ProviderProtocol::None {
        return Ok(spec);
    }
    let base_url = if cfg.model_base_url.trim().is_empty() {
        spec.base_url.clone()
    } else {
        cfg.model_base_url.trim().to_string()
    };
    let model = if cfg.model_name.trim().is_empty() {
        spec.model.clone()
    } else {
        cfg.model_name.trim().to_string()
    };
    let key_env = if cfg.model_api_key_env.trim().is_empty() {
        spec.key_env.clone()
    } else {
        cfg.model_api_key_env.trim().to_string()
    };
    if base_url.is_empty() {
        return Err(format!("model_provider '{}' needs model_base_url", spec.name));
    }
    if model.is_empty() {
        return Err(format!(
            "model_provider '{}' needs model_name (set model_name in config or --model-name)",
            spec.name
        ));
    }
    Ok(ProviderSpec {
        name: spec.name,
        protocol: spec.protocol,
        base_url,
        model,
        key_env,
        requires_key: spec.requires_key,
        local: spec.local,
    })
}

fn provider_key(spec: &ProviderSpec) -> Result<String, String> {
    if spec.key_env.is_empty() {
        if spec.requires_key {
            return Err(format!(
                "model_provider '{}' needs an API key environment variable",
                spec.name
            ));
        }
        return Ok(String::new());
    }
    match env::var(&spec.key_env) {
        Ok(value) if !value.is_empty() => Ok(value),
        _ => Err(format!(
            "API key environment variable {} is not set (required for model_provider '{}')",
            spec.key_env, spec.name
        )),
    }
}

fn trim_slashes(base: &str) -> &str {
    base.trim().trim_end_matches('/')
}

fn join_url(base: &str, suffix: &str) -> String {
    format!("{}{}", trim_slashes(base), suffix)
}

pub fn endpoint_for(spec: &ProviderSpec) -> String {
    match spec.protocol {
        ProviderProtocol::OpenAiChat => join_url(&spec.base_url, "/chat/completions"),
        ProviderProtocol::Anthropic => {
            let base = trim_slashes(&spec.base_url);
            if base.ends_with("/v1") {
                format!("{}/messages", base)
            } else {
                format!("{}/v1/messages", base)
            }
        }
        ProviderProtocol::Gemini => {
            let base = trim_slashes(&spec.base_url);
            if base.ends_with("/v1beta") {
                format!("{}/models/{}:generateContent", base, spec.model)
            } else {
                format!("{}/v1beta/models/{}:generateContent", base, spec.model)
            }
        }
        ProviderProtocol::None => String::new(),
    }
}

pub fn json_escape(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 32 => {
                let code = c as u32;
                out.push_str(&format!("\\u{:04x}", code));
            }
            c => out.push(c),
        }
    }
    out
}

fn system_prompt(skills: &[Skill], screen_text: &str, accessibility_text: &str) -> String {
    let mut prompt = String::from(
        "You are Kestrel's planner for a Linux desktop voice layer. Convert the user's request into exactly one JSON object and nothing else. Do not include markdown fences or explanations. Allowed actions:\n",
    );
    prompt.push_str("{\"action\":\"skill\",\"phrase\":\"<known skill phrase>\"}\n");
    prompt.push_str("{\"action\":\"focus_window\",\"query\":\"<window title or app>\"}\n");
    prompt.push_str("{\"action\":\"window\",\"operation\":\"next|previous|close\"}\n");
    prompt.push_str("{\"action\":\"type\",\"text\":\"<text>\"}\n");
    prompt.push_str("{\"action\":\"open\",\"target\":\"<url or path>\"}\n");
    prompt.push_str("{\"action\":\"notify\",\"text\":\"<short message>\"}\n");
    prompt.push_str("{\"action\":\"none\",\"text\":\"<short reason>\"}\n");
    prompt.push_str("{\"action\":\"shell\",\"command\":\"<command>\"}\n");
    prompt.push_str("Prefer deterministic skills when one fits. Use shell only when clearly required. Known skill phrases: ");
    for (i, skill) in skills.iter().enumerate() {
        if i > 0 {
            prompt.push_str("; ");
        }
        prompt.push_str(&skill.phrase);
    }
    if !screen_text.trim().is_empty() {
        prompt.push_str("\n\nCurrent screen OCR text:\n");
        prompt.push_str(screen_text);
    }
    if !accessibility_text.trim().is_empty() {
        prompt.push_str("\n\nCurrent AT-SPI accessibility snapshot:\n");
        prompt.push_str(accessibility_text);
    }
    prompt
}

fn request_body(spec: &ProviderSpec, system: &str, transcript: &str) -> String {
    match spec.protocol {
        ProviderProtocol::OpenAiChat => format!(
            "{{\"model\":\"{}\",\"messages\":[{{\"role\":\"system\",\"content\":\"{}\"}},{{\"role\":\"user\",\"content\":\"{}\"}}],\"temperature\":0}}",
            json_escape(&spec.model),
            json_escape(system),
            json_escape(transcript)
        ),
        ProviderProtocol::Anthropic => format!(
            "{{\"model\":\"{}\",\"max_tokens\":1024,\"system\":\"{}\",\"messages\":[{{\"role\":\"user\",\"content\":\"{}\"}}]}}",
            json_escape(&spec.model),
            json_escape(system),
            json_escape(transcript)
        ),
        ProviderProtocol::Gemini => format!(
            "{{\"systemInstruction\":{{\"parts\":[{{\"text\":\"{}\"}}]}},\"contents\":[{{\"role\":\"user\",\"parts\":[{{\"text\":\"{}\"}}]}}],\"generationConfig\":{{\"temperature\":0}}}}",
            json_escape(system),
            json_escape(transcript)
        ),
        ProviderProtocol::None => "{}".to_string(),
    }
}

pub fn parse_provider_response(protocol: ProviderProtocol, output: &str) -> Result<String, String> {
    let root: serde_json::Value =
        serde_json::from_str(output).map_err(|_| "could not parse provider response JSON".to_string())?;
    let text = match protocol {
        ProviderProtocol::OpenAiChat => root
            .get("choices")
            .and_then(|v| v.get(0))
            .and_then(|v| v.get("message"))
            .and_then(|v| v.get("content"))
            .and_then(|v| v.as_str()),
        ProviderProtocol::Anthropic => root
            .get("content")
            .and_then(|v| v.get(0))
            .and_then(|v| v.get("text"))
            .and_then(|v| v.as_str()),
        ProviderProtocol::Gemini => root
            .get("candidates")
            .and_then(|v| v.get(0))
            .and_then(|v| v.get("content"))
            .and_then(|v| v.get("parts"))
            .and_then(|v| v.get(0))
            .and_then(|v| v.get("text"))
            .and_then(|v| v.as_str()),
        ProviderProtocol::None => Some(""),
    };
    text.map(|s| s.to_string())
        .ok_or_else(|| "could not parse provider response JSON".to_string())
}

/// Invokes the configured model provider and returns its raw text response.
pub fn invoke_model_provider(
    cfg: &Config,
    skills: &[Skill],
    transcript: &str,
    screen_text: &str,
    accessibility_text: &str,
) -> Result<String, String> {
    let spec = resolve_provider(cfg)?;
    if spec.protocol == ProviderProtocol::None {
        return Err("no model provider configured".to_string());
    }
    let api_key = provider_key(&spec)?;
    let curl_path = util::which("curl")
        .ok_or_else(|| "curl is required for built-in model providers; install curl or use planner_command/none".to_string())?;
    let endpoint = endpoint_for(&spec);
    let system = system_prompt(skills, screen_text, accessibility_text);
    let body_text = request_body(&spec, &system, transcript);
    let request_dir = format!("{}/planner", util::state_dir().trim_end_matches('/'));
    crate::screen::ensure_dir_for(&request_dir);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let request_path = format!("{}/request-{}.json", request_dir, stamp);
    fs::write(&request_path, &body_text).map_err(|_| {
        format!(
            "could not write temporary planner request under {}",
            request_dir
        )
    })?;

    let mut args = vec![
        "-sS".to_string(),
        "--fail-with-body".to_string(),
        "--max-time".to_string(),
        "60".to_string(),
        "-X".to_string(),
        "POST".to_string(),
        "-H".to_string(),
        "Content-Type: application/json".to_string(),
    ];
    if !api_key.is_empty() {
        match spec.protocol {
            ProviderProtocol::OpenAiChat => {
                args.push("-H".to_string());
                args.push(format!("Authorization: Bearer {}", api_key));
            }
            ProviderProtocol::Anthropic => {
                args.push("-H".to_string());
                args.push(format!("x-api-key: {}", api_key));
                args.push("-H".to_string());
                args.push("anthropic-version: 2026-10-21".to_string());
            }
            ProviderProtocol::Gemini => {
                args.push("-H".to_string());
                args.push(format!("x-goog-api-key: {}", api_key));
            }
            ProviderProtocol::None => {}
        }
    } else if spec.protocol == ProviderProtocol::Anthropic {
        args.push("-H".to_string());
        args.push("anthropic-version: 2026-10-21".to_string());
    }
    args.push("--data-binary".to_string());
    args.push(format!("@{}", request_path));
    args.push(endpoint);

    let run_res = util::run_capture(&curl_path, &args, Duration::from_secs(65));
    let _ = fs::remove_file(&request_path);
    let output = run_res.map_err(|e| format!("could not run curl: {}", e))?;
    if output.status.code() != Some(0) {
        let detail = util::trim_lossy(&output.stderr);
        let response_text = util::trim_lossy(&output.stdout);
        let short_response: String = if response_text.len() > 400 {
            response_text[..400].to_string()
        } else {
            response_text
        };
        if !detail.is_empty() {
            return Err(format!("provider request failed: {}", detail));
        }
        return Err(format!("provider request failed: {}", short_response));
    }
    parse_provider_response(spec.protocol, &String::from_utf8_lossy(&output.stdout))
}

pub fn extract_json_object(text: &str) -> String {
    let start = text.find('{');
    let end = text.rfind('}');
    match (start, end) {
        (Some(s), Some(e)) if e > s => text[s..=e].to_string(),
        _ => text.to_string(),
    }
}

/// Human-readable provider status for `doctor`; never includes key material.
pub fn describe_provider(cfg: &Config) -> Result<String, String> {
    let spec = resolve_provider(cfg)?;
    if spec.protocol == ProviderProtocol::None {
        return Ok("none (deterministic local skills only)".to_string());
    }
    let key_status = if spec.key_env.is_empty() {
        "no API key".to_string()
    } else if env::var(&spec.key_env).map(|v| !v.is_empty()).unwrap_or(false) {
        format!("key from {} is set", spec.key_env)
    } else {
        format!("key from {} is MISSING", spec.key_env)
    };
    let curl_status = if util::which("curl").is_some() {
        "curl available"
    } else {
        "curl MISSING"
    };
    Ok(format!(
        "{} / {} @ {} ({}; {})",
        spec.name, spec.model, spec.base_url, key_status, curl_status
    ))
}
