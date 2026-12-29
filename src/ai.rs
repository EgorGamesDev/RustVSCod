use crate::models::{AiChatMessage, AntigravityFileChange, AntigravityPlan};
use serde_json::{json, Value};
use std::time::Duration;

const DEFAULT_GEMINI_ORIGIN: &str = "https://generativelanguage.googleapis.com";
const PRIMARY_MODEL: &str = "gemini-2.5-flash";
const FALLBACK_MODEL: &str = "gemini-2.0-flash";

pub fn validate_custom_base_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Some(String::new());
    }
    if !trimmed.starts_with("https://") || trimmed.contains('?') || trimmed.contains('#') || trimmed.contains('@') {
        return None;
    }
    let cleaned = trimmed
        .trim_end_matches('/')
        .trim_end_matches("/v1beta/models")
        .trim_end_matches("/v1beta")
        .trim_end_matches('/');
    Some(cleaned.to_string())
}

fn call_gemini_rest(
    api_key: &str,
    custom_base_url: &str,
    model: &str,
    system_instruction: &str,
    contents: Value,
    temperature: Option<f32>,
    json_schema: Option<Value>,
) -> Result<String, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("кажите API-ключ Google AI Studio в настройках («API-ключ»).".to_string());
    }
    let base = if custom_base_url.trim().is_empty() {
        DEFAULT_GEMINI_ORIGIN
    } else {
        custom_base_url.trim()
    };
    let endpoint = format!("{base}/v1beta/models/{model}:generateContent");

    let mut gen_config = json!({});
    if let Some(t) = temperature {
        gen_config["temperature"] = json!(t.clamp(0.0, 2.0));
    }
    if let Some(schema) = json_schema {
        gen_config["responseMimeType"] = json!("application/json");
        gen_config["responseSchema"] = schema;
    }

    let mut body = json!({
        "contents": contents,
        "generationConfig": gen_config,
    });
    if !system_instruction.trim().is_empty() {
        body["systemInstruction"] = json!({
            "parts": [{"text": system_instruction}]
        });
    }

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(45))
        .build();

    let resp = agent
        .post(&endpoint)
        .set("x-goog-api-key", key)
        .set("Content-Type", "application/json")
        .send_json(body)
        .map_err(|e| match e {
            ureq::Error::Status(code, r) => {
                let err_body = r.into_string().unwrap_or_default();
                format!("шибка Gemini API (HTTP {code}): {err_body}")
            }
            ureq::Error::Transport(t) => format!("шибка сети при обращении к Gemini: {t}"),
        })?;

    let root: Value = resp.into_json().map_err(|e| e.to_string())?;
    let parts = root
        .get("candidates")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("content"))
        .and_then(|c| c.get("parts"))
        .and_then(|p| p.as_array())
        .ok_or_else(|| "Gemini вернул пустой ответ".to_string())?;

    let mut out = String::new();
    for part in parts {
        if part.get("thought").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        if let Some(t) = part.get("text").and_then(|v| v.as_str()) {
            out.push_str(t);
        }
    }
    Ok(out)
}

pub fn send_gemini_chat(
    api_key: &str,
    base_url: &str,
    history: &[AiChatMessage],
    user_prompt: &str,
    active_file_ctx: Option<&str>,
) -> Result<String, String> {
    let prompt = match active_file_ctx {
        Some(ctx) if !ctx.is_empty() => format!("онтекст активного файла:\n{ctx}\n\nапрос пользователя:\n{user_prompt}"),
        _ => user_prompt.to_string(),
    };

    let mut contents = Vec::new();
    for msg in history.iter().filter(|m| !m.is_error && !m.text.is_empty()).rev().take(12).collect::<Vec<_>>().into_iter().rev() {
        contents.push(json!({
            "role": if msg.is_user { "user" } else { "model" },
            "parts": [{"text": msg.text}]
        }));
    }
    contents.push(json!({
        "role": "user",
        "parts": [{"text": prompt}]
    }));

    let sys = "Ты - встроенный помощник по программированию в RustCode IDE. твечай кратко и по делу на русском языке. ля кода используй fenced blocks (```rust ... ```).";
    call_gemini_rest(api_key, base_url, PRIMARY_MODEL, sys, Value::Array(contents.clone()), None, None)
        .or_else(|_| call_gemini_rest(api_key, base_url, FALLBACK_MODEL, sys, Value::Array(contents), None, None))
}

pub fn run_ai_studio(
    api_key: &str,
    base_url: &str,
    system_prompt: &str,
    user_prompt: &str,
    temperature: f32,
    prefer_fast: bool,
) -> Result<String, String> {
    let model = if prefer_fast { FALLBACK_MODEL } else { PRIMARY_MODEL };
    let contents = json!([{"role": "user", "parts": [{"text": user_prompt}]}]);
    call_gemini_rest(api_key, base_url, model, system_prompt, contents, Some(temperature), None)
}

pub fn run_antigravity_agent(
    api_key: &str,
    base_url: &str,
    goal: &str,
    file_tree_summary: &str,
    active_file_name: Option<&str>,
    active_file_content: Option<&str>,
) -> Result<AntigravityPlan, String> {
    let mut prompt = format!("ель пользователя: {goal}\n\nерево файлов проекта:\n{}\n", &file_tree_summary.chars().take(2500).collect::<String>());
    if let (Some(name), Some(content)) = (active_file_name, active_file_content) {
        prompt.push_str(&format!("\nктивный файл ({name}):\n{}\n", &content.chars().take(6000).collect::<String>()));
    }

    let schema = json!({
        "type": "OBJECT",
        "properties": {
            "summary": { "type": "STRING" },
            "steps": { "type": "ARRAY", "items": { "type": "STRING" } },
            "changes": {
                "type": "ARRAY",
                "items": {
                    "type": "OBJECT",
                    "properties": {
                        "path": { "type": "STRING" },
                        "summary": { "type": "STRING" },
                        "content": { "type": "STRING" }
                    }
                }
            }
        }
    });

    let sys = "Ты - автономный агент программирования Antigravity внутри RustCode IDE. ерни строгий JSON со списком шагов и полным кодом изменяемых/новых файлов.";
    let contents = json!([{"role": "user", "parts": [{"text": prompt}]}]);
    let raw = call_gemini_rest(api_key, base_url, PRIMARY_MODEL, sys, contents, None, Some(schema))?;
    let json: Value = serde_json::from_str(&raw).map_err(|e| format!("екорректный JSON от агента: {e}"))?;

    let summary = json
        .get("summary")
        .and_then(|v| v.as_str())
        .unwrap_or("лан сформирован")
        .to_string();
    let steps = json
        .get("steps")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let changes = json
        .get("changes")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let path = item.get("path")?.as_str()?.trim().to_string();
                    let content = item.get("content")?.as_str()?.to_string();
                    if path.is_empty() || content.is_empty() {
                        return None;
                    }
                    Some(AntigravityFileChange {
                        path,
                        summary: item
                            .get("summary")
                            .and_then(|v| v.as_str())
                            .unwrap_or("бновление файла")
                            .to_string(),
                        content,
                        applied: false,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(AntigravityPlan {
        goal: goal.to_string(),
        summary,
        steps,
        changes,
    })
}

pub fn extract_first_code_block(markdown: &str) -> Option<String> {
    let start_fence = markdown.find("```")?;
    let after_fence = &markdown[start_fence + 3..];
    let nl = after_fence.find('\n')?;
    let code_start = &after_fence[nl + 1..];
    let end_fence = code_start.find("```")?;
    Some(code_start[..end_fence].trim_end().to_string())
}