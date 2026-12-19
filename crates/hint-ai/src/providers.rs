//! Dual-protocol LLM provider adapter:
//! 1. Native **Google Gemini Interactions API** (`POST /v1/interactions`, May 2026+ `steps` schema)
//! 2. **OpenAI-compatible Chat Completions API** (`POST /chat/completions`) covering OpenAI, OpenRouter,
//!    DeepSeek, Ollama, LM Studio, and custom endpoints.

use serde_json::{Value, json};

use crate::http::{HttpResponse, HttpTransport};
use crate::types::{AiConfig, AiConnectionCheck, AiProviderKind, ChatAttachment, ChatMessage};

/// Declarative tool schema shared across Gemini and OpenAI providers.
#[derive(Debug, Clone)]
pub struct ToolDefinition {
    pub name: &'static str,
    pub description: &'static str,
    pub parameters: Value,
}

/// One tool call requested by the LLM.
#[derive(Debug, Clone)]
pub struct PendingToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

/// Tool execution outcome sent back to the LLM.
#[derive(Debug, Clone)]
pub struct ToolExecutionOutput {
    pub call_id: String,
    pub name: String,
    pub result: Value,
}

/// Normalized output of one LLM inference call.
#[derive(Debug, Clone)]
pub struct ModelTurnOutput {
    pub text: String,
    pub tool_calls: Vec<PendingToolCall>,
    pub total_tokens: Option<u64>,
}

/// Stateful per-turn LLM conversation session across tool-calling iterations.
pub enum ProviderSession<'a> {
    Gemini {
        config: &'a AiConfig,
        system_instruction: String,
        tools_json: Vec<Value>,
        initial_input_steps: Vec<Value>,
        previous_interaction_id: Option<String>,
        sent_initial: bool,
    },
    OpenAiCompat {
        config: &'a AiConfig,
        tools_json: Vec<Value>,
        messages: Vec<Value>,
    },
}

impl<'a> ProviderSession<'a> {
    pub fn new(
        config: &'a AiConfig,
        system_instruction: String,
        tool_defs: &[ToolDefinition],
        history: &[ChatMessage],
        user_message: &str,
        attachments: &[ChatAttachment],
    ) -> Self {
        match config.provider {
            AiProviderKind::Gemini => {
                let tools_json = tool_defs
                    .iter()
                    .map(|t| {
                        json!({
                            "type": "function",
                            "name": t.name,
                            "description": t.description,
                            "parameters": t.parameters,
                        })
                    })
                    .collect();

                let mut steps = Vec::new();
                for msg in history {
                    if msg.role == "assistant" {
                        if !msg.text.trim().is_empty() {
                            steps.push(json!({
                                "type": "model_output",
                                "content": [{ "type": "text", "text": msg.text }],
                            }));
                        }
                    } else {
                        let content = build_gemini_user_content(&msg.text, &msg.attachments);
                        if !content.is_empty() {
                            steps.push(json!({
                                "type": "user_input",
                                "content": content,
                            }));
                        }
                    }
                }
                let current_content = build_gemini_user_content(user_message, attachments);
                steps.push(json!({
                    "type": "user_input",
                    "content": current_content,
                }));

                Self::Gemini {
                    config,
                    system_instruction,
                    tools_json,
                    initial_input_steps: steps,
                    previous_interaction_id: None,
                    sent_initial: false,
                }
            }
            _ => {
                let tools_json = tool_defs
                    .iter()
                    .map(|t| {
                        json!({
                            "type": "function",
                            "function": {
                                "name": t.name,
                                "description": t.description,
                                "parameters": t.parameters,
                            }
                        })
                    })
                    .collect();

                let mut messages = vec![json!({
                    "role": "system",
                    "content": system_instruction,
                })];
                for msg in history {
                    if msg.role == "assistant" {
                        messages.push(json!({
                            "role": "assistant",
                            "content": msg.text,
                        }));
                    } else {
                        messages.push(build_openai_user_message(&msg.text, &msg.attachments));
                    }
                }
                messages.push(build_openai_user_message(user_message, attachments));

                Self::OpenAiCompat {
                    config,
                    tools_json,
                    messages,
                }
            }
        }
    }

    /// Executes one LLM step (either initial user prompt or continuation with tool results).
    pub fn step(
        &mut self,
        transport: &dyn HttpTransport,
        tool_results: &[ToolExecutionOutput],
    ) -> Result<ModelTurnOutput, String> {
        match self {
            Self::Gemini {
                config,
                system_instruction,
                tools_json,
                initial_input_steps,
                previous_interaction_id,
                sent_initial,
            } => {
                let url = format!("{}/interactions", config.effective_base_url());
                let key = config.api_key.trim();
                if key.is_empty() {
                    return Err("Не указан API-ключ Google Gemini. Откройте настройки (⚙) в панели ИИ и вставьте ключ.".to_string());
                }

                let input = if !*sent_initial {
                    *sent_initial = true;
                    Value::Array(initial_input_steps.clone())
                } else {
                    let result_steps: Vec<Value> = tool_results
                        .iter()
                        .map(|tr| {
                            json!({
                                "type": "function_result",
                                "name": tr.name,
                                "call_id": tr.call_id,
                                "result": tr.result,
                            })
                        })
                        .collect();
                    Value::Array(result_steps)
                };

                let mut body = json!({
                    "model": config.effective_model(),
                    "system_instruction": system_instruction,
                    "tools": tools_json,
                    "input": input,
                });
                if let Some(prev_id) = previous_interaction_id.as_deref() {
                    body["previous_interaction_id"] = Value::String(prev_id.to_string());
                }
                if let Some(temp) = config.temperature {
                    body["generation_config"] = json!({ "temperature": temp });
                }

                let headers = [("x-goog-api-key", key)];
                let resp = transport.post_json(&url, &headers, &body)?;
                let parsed = parse_http_json(resp, "Google Gemini")?;

                if let Some(id) = parsed.get("id").and_then(Value::as_str) {
                    *previous_interaction_id = Some(id.to_string());
                }

                Ok(parse_gemini_interaction_response(&parsed))
            }

            Self::OpenAiCompat {
                config,
                tools_json,
                messages,
            } => {
                for tr in tool_results {
                    let content = serde_json::to_string(&tr.result)
                        .unwrap_or_else(|_| "{}".to_string());
                    messages.push(json!({
                        "role": "tool",
                        "tool_call_id": tr.call_id,
                        "content": content,
                    }));
                }

                let url = format!("{}/chat/completions", config.effective_base_url());
                let key = config.api_key.trim();
                if config.provider.requires_api_key() && key.is_empty() {
                    return Err(format!(
                        "Не указан API-ключ для {}. Откройте настройки (⚙) в панели ИИ и введите ключ.",
                        config.provider.label_ru()
                    ));
                }

                let model = config.effective_model();
                let mut body = json!({
                    "model": model,
                    "messages": messages,
                    "tools": tools_json,
                    "tool_choice": "auto",
                });

                // Reasoning models (o1/o3/o4, deepseek-reasoner) reject custom temperature.
                let is_reasoning_model = model.starts_with("o1")
                    || model.starts_with("o3")
                    || model.starts_with("o4")
                    || model.contains("reasoner");
                if !is_reasoning_model
                    && let Some(temp) = config.temperature
                {
                    body["temperature"] = json!(temp);
                }

                let auth_header = if !key.is_empty() {
                    Some(format!("Bearer {key}"))
                } else {
                    None
                };
                let mut headers: Vec<(&str, &str)> = Vec::new();
                if let Some(ref auth) = auth_header {
                    headers.push(("Authorization", auth.as_str()));
                }
                if config.provider == AiProviderKind::OpenRouter {
                    headers.push(("HTTP-Referer", "https://github.com/Shyrokow/hitori"));
                    headers.push(("X-Title", "Hitori Pinch Workbench"));
                }

                let resp = transport.post_json(&url, &headers, &body)?;
                let parsed = parse_http_json(resp, config.provider.label_ru())?;

                let (out, raw_assistant_msg) = parse_openai_chat_response(&parsed)?;
                messages.push(raw_assistant_msg);
                Ok(out)
            }
        }
    }
}

/// Checks API key / local server connectivity by querying the provider's `/models` endpoint.
pub fn test_provider_connection(
    config: &AiConfig,
    transport: &dyn HttpTransport,
) -> AiConnectionCheck {
    let base = config.effective_base_url();
    let key = config.api_key.trim();
    if config.provider.requires_api_key() && key.is_empty() {
        return AiConnectionCheck {
            ok: false,
            message: format!(
                "Введите API-ключ для {} перед проверкой подключения.",
                config.provider.label_ru()
            ),
            available_models: Vec::new(),
        };
    }

    let url = format!("{base}/models");
    let auth_header = if !key.is_empty() {
        Some(format!("Bearer {key}"))
    } else {
        None
    };

    let mut headers: Vec<(&str, &str)> = Vec::new();
    if config.provider == AiProviderKind::Gemini {
        headers.push(("x-goog-api-key", key));
    } else if let Some(ref auth) = auth_header {
        headers.push(("Authorization", auth.as_str()));
    }

    match transport.get_json(&url, &headers) {
        Err(err) => AiConnectionCheck {
            ok: false,
            message: err,
            available_models: Vec::new(),
        },
        Ok(resp) => match parse_http_json(resp, config.provider.label_ru()) {
            Err(err) => AiConnectionCheck {
                ok: false,
                message: err,
                available_models: Vec::new(),
            },
            Ok(json) => {
                let mut models = Vec::new();
                // OpenAI / OpenRouter / DeepSeek / Ollama `/v1/models` -> { "data": [{ "id": ... }] }
                if let Some(arr) = json.get("data").and_then(Value::as_array) {
                    for item in arr {
                        if let Some(id) = item.get("id").and_then(Value::as_str) {
                            models.push(id.to_string());
                        }
                    }
                }
                // Gemini `/v1/models` -> { "models": [{ "name": "models/..." }] }
                if let Some(arr) = json.get("models").and_then(Value::as_array) {
                    for item in arr {
                        if let Some(name) = item.get("name").and_then(Value::as_str) {
                            let clean = name.strip_prefix("models/").unwrap_or(name);
                            models.push(clean.to_string());
                        }
                    }
                }
                models.sort();
                models.dedup();

                let count = models.len();
                AiConnectionCheck {
                    ok: true,
                    message: format!(
                        "Подключение к {} успешно! Найдено моделей: {count}.",
                        config.provider.label_ru()
                    ),
                    available_models: models.into_iter().take(60).collect(),
                }
            }
        },
    }
}

fn build_gemini_user_content(text: &str, attachments: &[ChatAttachment]) -> Vec<Value> {
    let mut parts = Vec::new();
    for att in attachments {
        if !att.base64_data.trim().is_empty() {
            parts.push(json!({
                "type": "image",
                "mime_type": att.mime_type,
                "data": att.base64_data,
            }));
        }
    }
    if !text.trim().is_empty() || parts.is_empty() {
        parts.push(json!({
            "type": "text",
            "text": text,
        }));
    }
    parts
}

fn build_openai_user_message(text: &str, attachments: &[ChatAttachment]) -> Value {
    if attachments.is_empty() {
        json!({
            "role": "user",
            "content": text,
        })
    } else {
        let mut content = Vec::new();
        if !text.trim().is_empty() {
            content.push(json!({
                "type": "text",
                "text": text,
            }));
        }
        for att in attachments {
            if !att.base64_data.trim().is_empty() {
                content.push(json!({
                    "type": "image_url",
                    "image_url": {
                        "url": format!("data:{};base64,{}", att.mime_type, att.base64_data),
                    }
                }));
            }
        }
        json!({
            "role": "user",
            "content": content,
        })
    }
}

fn parse_http_json(resp: HttpResponse, provider_name: &str) -> Result<Value, String> {
    let parsed: Option<Value> = serde_json::from_str(&resp.body).ok();
    if resp.status < 200 || resp.status >= 300 {
        let api_msg = parsed
            .as_ref()
            .and_then(|v| {
                v.get("error")
                    .and_then(|e| e.get("message").and_then(Value::as_str).or_else(|| e.as_str()))
                    .or_else(|| v.get("message").and_then(Value::as_str))
            })
            .map(ToString::to_string)
            .unwrap_or_else(|| {
                let snippet: String = resp.body.chars().take(240).collect();
                snippet
            });

        let hint = match resp.status {
            401 | 403 => " (проверьте API-ключ и права доступа)",
            404 => " (проверьте название модели или Base URL)",
            429 => " (превышен лимит запросов / квота провайдера)",
            _ => "",
        };
        return Err(format!(
            "Ошибка {provider_name} (HTTP {}){hint}: {api_msg}",
            resp.status
        ));
    }

    parsed.ok_or_else(|| {
        let snippet: String = resp.body.chars().take(240).collect();
        format!("Некорректный JSON в ответе {provider_name}: {snippet}")
    })
}

fn parse_gemini_interaction_response(parsed: &Value) -> ModelTurnOutput {
    let mut text_parts = Vec::new();
    let mut executed_ids = std::collections::HashSet::new();
    let mut tool_calls = Vec::new();

    if let Some(steps) = parsed.get("steps").and_then(Value::as_array) {
        for step in steps {
            if step.get("type").and_then(Value::as_str) == Some("function_result")
                && let Some(cid) = step.get("call_id").and_then(Value::as_str)
            {
                executed_ids.insert(cid.to_string());
            }
        }

        for (idx, step) in steps.iter().enumerate() {
            match step.get("type").and_then(Value::as_str) {
                Some("function_call") => {
                    let id = step
                        .get("id")
                        .and_then(Value::as_str)
                        .map(ToString::to_string)
                        .unwrap_or_else(|| format!("fc_{idx}"));
                    if executed_ids.contains(&id) {
                        continue;
                    }
                    let name = step
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let arguments = step
                        .get("arguments")
                        .cloned()
                        .unwrap_or_else(|| json!({}));
                    if !name.is_empty() {
                        tool_calls.push(PendingToolCall {
                            id,
                            name,
                            arguments,
                        });
                    }
                }
                Some("model_output") => {
                    if let Some(items) = step.get("content").and_then(Value::as_array) {
                        for item in items {
                            if item.get("type").and_then(Value::as_str) == Some("text")
                                && let Some(t) = item.get("text").and_then(Value::as_str)
                            {
                                text_parts.push(t.to_string());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    let total_tokens = parsed
        .get("usage")
        .and_then(|u| u.get("total_tokens"))
        .and_then(Value::as_u64);

    ModelTurnOutput {
        text: text_parts.join("\n").trim().to_string(),
        tool_calls,
        total_tokens,
    }
}

fn parse_openai_chat_response(parsed: &Value) -> Result<(ModelTurnOutput, Value), String> {
    let message = parsed
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|c| c.get("message"))
        .ok_or_else(|| "Ответ OpenAI-совместимого API не содержит choices[0].message".to_string())?;

    let text = match message.get("content") {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string(),
        _ => String::new(),
    };

    let mut tool_calls = Vec::new();
    let mut normalized_tc_array = Vec::new();

    if let Some(tcs) = message.get("tool_calls").and_then(Value::as_array) {
        for (idx, tc) in tcs.iter().enumerate() {
            let id = tc
                .get("id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(|| format!("call_{idx}"));
            let func = tc.get("function").unwrap_or(&Value::Null);
            let name = func
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let raw_args = func.get("arguments");
            let arguments = match raw_args {
                Some(Value::String(s)) => {
                    serde_json::from_str(s).unwrap_or_else(|_| json!({}))
                }
                Some(Value::Object(map)) => Value::Object(map.clone()),
                _ => json!({}),
            };
            let args_str = match raw_args {
                Some(Value::String(s)) => s.clone(),
                _ => serde_json::to_string(&arguments).unwrap_or_else(|_| "{}".to_string()),
            };

            if !name.is_empty() {
                normalized_tc_array.push(json!({
                    "id": id,
                    "type": "function",
                    "function": {
                        "name": name,
                        "arguments": args_str,
                    }
                }));
                tool_calls.push(PendingToolCall {
                    id,
                    name,
                    arguments,
                });
            }
        }
    }

    let raw_assistant_msg = if normalized_tc_array.is_empty() {
        json!({
            "role": "assistant",
            "content": text,
        })
    } else {
        json!({
            "role": "assistant",
            "content": if text.is_empty() { Value::Null } else { Value::String(text.clone()) },
            "tool_calls": normalized_tc_array,
        })
    };

    let total_tokens = parsed
        .get("usage")
        .and_then(|u| u.get("total_tokens"))
        .and_then(Value::as_u64);

    Ok((
        ModelTurnOutput {
            text,
            tool_calls,
            total_tokens,
        },
        raw_assistant_msg,
    ))
}
