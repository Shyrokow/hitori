//! `hint-ai`: Multi-provider AI engineering assistant with tool-calling to `hint-core`.
//!
//! Architecture:
//! - **Single Source of Truth:** All calculations and edits run through [`tools::ToolRunner`]
//!   calling `hint-core` on a sandboxed clone of `WorkspaceDocument`.
//! - **Safe Approve + Optional Auto Mode:** Mutating turns always return a validated
//!   [`ProposedChangeSet`] containing Before/After KPI snapshots so the UI can either show an
//!   approval card or auto-apply with full Undo (`Ctrl+Z`).
//! - **Multi-provider BYOK:** Native Google Gemini Interactions API (`v1/interactions`) plus
//!   OpenAI-compatible Chat Completions (OpenAI, OpenRouter, DeepSeek, local Ollama, Custom).

pub mod http;
pub mod prompt;
pub mod providers;
pub mod tools;
pub mod types;

use http::{HttpTransport, NativeHttpTransport};
use prompt::build_system_prompt;
use providers::{ProviderSession, ToolExecutionOutput, test_provider_connection};
use tools::{ToolRunner, compute_kpi_snapshot, tool_definitions};

pub use types::{
    AiConfig, AiConnectionCheck, AiProviderKind, AiTurnRequest, AiTurnResponse, ChatAttachment,
    ChatMessage, KpiSnapshot, ProposedAction, ProposedChangeSet, ProviderPresetInfo, ToolCallTrace,
    provider_presets,
};

/// Executes one complete agentic assistant turn using the native OS HTTP transport.
pub fn run_agent_turn(req: &AiTurnRequest) -> Result<AiTurnResponse, String> {
    let transport = NativeHttpTransport;
    run_agent_turn_with_transport(req, &transport)
}

/// Executes one complete agentic assistant turn with a pluggable [`HttpTransport`] (used in tests).
pub fn run_agent_turn_with_transport(
    req: &AiTurnRequest,
    transport: &dyn HttpTransport,
) -> Result<AiTurnResponse, String> {
    if req.user_message.trim().is_empty() && req.attachments.is_empty() {
        return Err("Введите сообщение или прикрепите изображение для ИИ-ассистента.".to_string());
    }

    let before_kpi = compute_kpi_snapshot(&req.document);
    let system_instruction = build_system_prompt(&req.document, req.config.auto_apply);
    let defs = tool_definitions();

    let mut session = ProviderSession::new(
        &req.config,
        system_instruction,
        &defs,
        &req.history,
        &req.user_message,
        &req.attachments,
    );
    let mut runner = ToolRunner::new(req.document.clone());

    let max_steps = req.config.max_tool_steps.clamp(1, 20);
    let mut pending_results: Vec<ToolExecutionOutput> = Vec::new();
    let mut final_text = String::new();
    let mut total_tokens: Option<u64> = None;

    for step_idx in 0..=max_steps {
        let model_out = session.step(transport, &pending_results)?;
        if let Some(tok) = model_out.total_tokens {
            total_tokens = Some(total_tokens.unwrap_or(0) + tok);
        }

        if !model_out.text.is_empty() {
            final_text = model_out.text.clone();
        }

        if model_out.tool_calls.is_empty() {
            break;
        }

        if step_idx == max_steps {
            if final_text.is_empty() {
                final_text = format!(
                    "Выполнено максимальное число шагов инструментов ({max_steps}). Проверьте предложенные изменения ниже и при необходимости уточните запрос."
                );
            }
            break;
        }

        pending_results.clear();
        for call in &model_out.tool_calls {
            let res_val = runner.execute(&call.name, &call.arguments);
            pending_results.push(ToolExecutionOutput {
                call_id: call.id.clone(),
                name: call.name.clone(),
                result: res_val,
            });
        }
    }

    if final_text.is_empty() {
        final_text = if runner.mutated {
            "Изменения рассчитаны и проверены в ядре `hint-core`. Проверьте сводку «До / После» ниже.".to_string()
        } else {
            "Модель вернула пустой текстовый ответ. Попробуйте переформулировать запрос.".to_string()
        };
    }

    let proposal = if runner.mutated && runner.draft_doc != req.document {
        let after_kpi = compute_kpi_snapshot(&runner.draft_doc);
        Some(ProposedChangeSet {
            document: runner.draft_doc,
            actions: runner.actions,
            before: before_kpi,
            after: after_kpi,
        })
    } else {
        None
    };

    Ok(AiTurnResponse {
        reply: final_text,
        tool_traces: runner.traces,
        proposal,
        provider_label: req.config.provider.label_ru().to_string(),
        model_used: req.config.effective_model(),
        total_tokens,
    })
}

/// Tests connectivity and API credentials against the configured provider.
pub fn test_connection(config: &AiConfig) -> AiConnectionCheck {
    let transport = NativeHttpTransport;
    test_provider_connection(config, &transport)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use hint_core::document::{AnnualizationMode, WorkspaceDocument};
    use hint_core::model::TemperatureScale;
    use serde_json::{Value, json};

    use super::*;
    use crate::http::HttpResponse;

    struct MockTransport {
        responses: Mutex<Vec<HttpResponse>>,
        recorded_urls: Mutex<Vec<String>>,
        recorded_payloads: Mutex<Vec<Value>>,
    }

    impl MockTransport {
        fn new(responses: Vec<HttpResponse>) -> Self {
            Self {
                responses: Mutex::new(responses),
                recorded_urls: Mutex::new(Vec::new()),
                recorded_payloads: Mutex::new(Vec::new()),
            }
        }
    }

    impl HttpTransport for MockTransport {
        fn post_json(
            &self,
            url: &str,
            _headers: &[(&str, &str)],
            payload: &Value,
        ) -> Result<HttpResponse, String> {
            self.recorded_urls.lock().unwrap().push(url.to_string());
            self.recorded_payloads.lock().unwrap().push(payload.clone());
            let mut q = self.responses.lock().unwrap();
            if q.is_empty() {
                return Err("MockTransport ran out of responses".to_string());
            }
            Ok(q.remove(0))
        }

        fn get_json(&self, url: &str, _headers: &[(&str, &str)]) -> Result<HttpResponse, String> {
            self.recorded_urls.lock().unwrap().push(url.to_string());
            let mut q = self.responses.lock().unwrap();
            if q.is_empty() {
                return Err("MockTransport ran out of GET responses".to_string());
            }
            Ok(q.remove(0))
        }
    }

    fn empty_test_doc() -> WorkspaceDocument {
        WorkspaceDocument::empty(
            "Тест ИИ",
            10.0,
            TemperatureScale::Celsius,
            true,
            Some(220.0),
            Some(20.0),
            Some(30.0),
            80.0,
            15.0,
            3.4,
            0.10,
            5.0,
            AnnualizationMode::StandardCrf,
        )
    }

    #[test]
    fn gemini_interactions_multi_step_tool_loop_builds_validated_proposal() {
        // Step 1: Gemini requests `import_project_data` (classic Linnhoff 4-stream problem)
        let resp1 = HttpResponse {
            status: 200,
            body: json!({
                "id": "int_step_1",
                "status": "requires_action",
                "usage": { "total_tokens": 120 },
                "steps": [{
                    "type": "function_call",
                    "id": "fc_1",
                    "name": "import_project_data",
                    "arguments": {
                        "title": "Задача Линнхоффа",
                        "dt_min": 10.0,
                        "temperature_scale": "C",
                        "replace_existing": true,
                        "streams": [
                            { "name": "H1", "t_supply": 180.0, "t_target": 80.0, "mcp": 2.0, "h": 1.0 },
                            { "name": "H2", "t_supply": 150.0, "t_target": 40.0, "mcp": 4.0, "h": 1.0 },
                            { "name": "C1", "t_supply": 60.0, "t_target": 180.0, "mcp": 3.0, "h": 1.0 },
                            { "name": "C2", "t_supply": 30.0, "t_target": 130.0, "mcp": 2.6, "h": 1.0 }
                        ]
                    }
                }]
            })
            .to_string(),
        };

        // Step 2: Gemini places E1 above pinch (`H1` -> `C1`, TickOff = 60 kW)
        let resp2 = HttpResponse {
            status: 200,
            body: json!({
                "id": "int_step_2",
                "status": "requires_action",
                "usage": { "total_tokens": 150 },
                "steps": [{
                    "type": "function_call",
                    "id": "fc_2",
                    "name": "place_exchanger",
                    "arguments": {
                        "name": "E1",
                        "mode": "AbovePinch",
                        "hot_kind": "stream",
                        "hot_id": 1,
                        "cold_kind": "stream",
                        "cold_id": 3,
                        "spec_kind": "TickOff"
                    }
                }]
            })
            .to_string(),
        };

        // Step 3: Gemini returns final Russian explanation
        let resp3 = HttpResponse {
            status: 200,
            body: json!({
                "id": "int_step_3",
                "status": "completed",
                "usage": { "total_tokens": 90 },
                "steps": [{
                    "type": "model_output",
                    "content": [{
                        "type": "text",
                        "text": "Потоки импортированы (пинч 150 / 140 °C), аппарат E1 установлен выше пинча на 60 кВт."
                    }]
                }]
            })
            .to_string(),
        };

        let mock = MockTransport::new(vec![resp1, resp2, resp3]);
        let req = AiTurnRequest {
            config: AiConfig {
                provider: AiProviderKind::Gemini,
                api_key: "test-key".to_string(),
                model: "gemini-4-hydrogen".to_string(),
                ..Default::default()
            },
            document: empty_test_doc(),
            history: Vec::new(),
            user_message: "Импортируй задачу Линнхоффа и поставь первый ТО выше пинча".to_string(),
            attachments: Vec::new(),
        };

        let out = run_agent_turn_with_transport(&req, &mock).unwrap();
        assert_eq!(out.tool_traces.len(), 2);
        assert!(out.tool_traces.iter().all(|t| t.success));
        assert_eq!(out.total_tokens, Some(360));
        assert!(out.reply.contains("E1"));

        // Verify Gemini Interactions API protocol details (v1/interactions + previous_interaction_id)
        let urls = mock.recorded_urls.lock().unwrap();
        assert_eq!(urls.len(), 3);
        assert!(urls[0].ends_with("/v1/interactions"));
        let payloads = mock.recorded_payloads.lock().unwrap();
        assert_eq!(payloads[1]["previous_interaction_id"], "int_step_1");
        assert_eq!(payloads[1]["input"][0]["type"], "function_result");
        assert_eq!(payloads[1]["input"][0]["call_id"], "fc_1");
        assert_eq!(payloads[2]["previous_interaction_id"], "int_step_2");

        // Verify exact hint-core physics in ProposedChangeSet
        let prop = out.proposal.expect("Expected validated ProposedChangeSet");
        assert_eq!(prop.before.num_streams, 0);
        assert_eq!(prop.after.num_streams, 4);
        assert_eq!(prop.after.num_exchangers, 1);
        assert_eq!(prop.after.t_pinch_hot, Some(150.0));
        assert_eq!(prop.after.t_pinch_cold, Some(140.0));
        assert!((prop.after.total_recuperated - 60.0).abs() < 1e-3);
        assert_eq!(prop.after.error_count, 0);
    }

    #[test]
    fn openai_compatible_tool_loop_handles_optimization_and_split() {
        let mut runner = ToolRunner::new(empty_test_doc());
        let imp = runner.execute(
            "import_project_data",
            &json!({
                "title": "Тест OpenAI",
                "dt_min": 10.0,
                "replace_existing": true,
                "streams": [
                    { "name": "H1", "t_supply": 180.0, "t_target": 80.0, "mcp": 2.0 },
                    { "name": "H2", "t_supply": 150.0, "t_target": 40.0, "mcp": 4.0 },
                    { "name": "C1", "t_supply": 60.0, "t_target": 180.0, "mcp": 3.0 },
                    { "name": "C2", "t_supply": 30.0, "t_target": 130.0, "mcp": 2.6 }
                ]
            }),
        );
        assert_eq!(imp["ok"], true);
        let base_doc = runner.draft_doc;

        // OpenAI turn 1: calls `check_pinch_feasibility` and `split_stream`
        let r1 = HttpResponse {
            status: 200,
            body: json!({
                "usage": { "total_tokens": 200 },
                "choices": [{
                    "message": {
                        "role": "assistant",
                        "content": null,
                        "tool_calls": [
                            {
                                "id": "call_1",
                                "type": "function",
                                "function": {
                                    "name": "check_pinch_feasibility",
                                    "arguments": "{}"
                                }
                            },
                            {
                                "id": "call_2",
                                "type": "function",
                                "function": {
                                    "name": "split_stream",
                                    "arguments": "{\"stream_id\": 2, \"fractions\": [50, 50]}"
                                }
                            }
                        ]
                    }
                }]
            })
            .to_string(),
        };
        let r2 = HttpResponse {
            status: 200,
            body: json!({
                "usage": { "total_tokens": 110 },
                "choices": [{
                    "message": {
                        "role": "assistant",
                        "content": "Проверил реализуемость и расщепил H2 поровну (50% / 50%)."
                    }
                }]
            })
            .to_string(),
        };

        let mock = MockTransport::new(vec![r1, r2]);
        let req = AiTurnRequest {
            config: AiConfig {
                provider: AiProviderKind::Ollama,
                api_key: String::new(),
                model: "qwen2.5:14b".to_string(),
                ..Default::default()
            },
            document: base_doc,
            history: Vec::new(),
            user_message: "Проверь пинч и расщепи H2 пополам".to_string(),
            attachments: Vec::new(),
        };

        let out = run_agent_turn_with_transport(&req, &mock).unwrap();
        assert_eq!(out.tool_traces.len(), 2);
        assert!(out.tool_traces.iter().all(|t| t.success));
        let prop = out.proposal.expect("Expected split proposal");
        assert_eq!(prop.after.num_splits, 1);
        assert_eq!(prop.document.splits[0].fractions, vec![0.5, 0.5]);
    }

    #[test]
    fn analytical_tools_and_connection_check_work_cleanly() {
        let mut runner = ToolRunner::new(empty_test_doc());
        runner.execute(
            "import_project_data",
            &json!({
                "title": "Аналитика",
                "dt_min": 10.0,
                "replace_existing": true,
                "streams": [
                    { "name": "H1", "t_supply": 180.0, "t_target": 80.0, "mcp": 2.0 },
                    { "name": "C1", "t_supply": 60.0, "t_target": 180.0, "mcp": 3.0 }
                ]
            }),
        );
        let opt = runner.execute("optimize_dt_min", &json!({ "dt_min_low": 4.0, "dt_min_high": 30.0, "steps": 8 }));
        assert_eq!(opt["ok"], true);
        assert!(opt["optimum"]["dt_min"].as_f64().unwrap() >= 4.0);

        let ex = runner.execute("analyze_exergy_and_retrofit", &json!({}));
        assert_eq!(ex["ok"], true);

        let mock = MockTransport::new(vec![HttpResponse {
            status: 200,
            body: json!({
                "models": [
                    { "name": "models/gemini-4-hydrogen" },
                    { "name": "models/gemini-4-neon" }
                ]
            })
            .to_string(),
        }]);
        let check = test_provider_connection(
            &AiConfig {
                provider: AiProviderKind::Gemini,
                api_key: "key".to_string(),
                ..Default::default()
            },
            &mock,
        );
        assert!(check.ok);
        assert_eq!(check.available_models.len(), 2);
    }
}
