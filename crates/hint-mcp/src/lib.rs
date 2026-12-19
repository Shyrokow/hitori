//! Local Model Context Protocol (MCP) JSON-RPC 2.0 server over `hint-core` + `hint-ai`.
//!
//! Exposes **20 engineering tools** over stdio so users can drive Hitori from subscription-backed
//! AI clients (**Gemini CLI**, **Claude Desktop**, **Cursor**, **Antigravity**) at zero extra API cost:
//! - 5 project & file I/O tools (`open_project_file`, `create_new_project`, `save_project_file`,
//!   `export_int_v22_file`, `generate_engineering_report`)
//! - All 15 `hint-core` analytical & synthesis tools from `hint_ai::tools::ToolRunner`
//!
//! Protocol: JSON-RPC 2.0 line-delimited JSON on `stdin`/`stdout` (MCP `2024-11-05` / `2025-03-26`).

use std::fs;
use std::path::{Path, PathBuf};

use hint_ai::tools::{ToolRunner, compute_kpi_snapshot, tool_definitions};
use hint_core::document::{AnnualizationMode, WorkspaceDocument};
use hint_core::exergy::analyze_exergy;
use hint_core::feasibility::analyze_feasibility;
use hint_core::legacy_int::{load_int_workspace, save_int_file};
use hint_core::loops::{build_disturbances_matrix, build_nam, find_loops, find_paths};
use hint_core::model::TemperatureScale;
use hint_core::pinch::analyze_pinch;
use hint_core::report::{ReportSections, generate_html_report, generate_markdown_report};
use hint_core::targeting::evaluate_targets_with_settings;
use hint_core::utilities::fit_utilities_to_gcc;
use serde_json::{Value, json};

/// Stateful MCP session holding the active Hitori project in memory.
pub struct McpServer {
    pub document: WorkspaceDocument,
    pub current_path: Option<PathBuf>,
}

impl Default for McpServer {
    fn default() -> Self {
        Self::new()
    }
}

impl McpServer {
    pub fn new() -> Self {
        Self {
            document: WorkspaceDocument::empty(
                "Новый проект MCP",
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
            ),
            current_path: None,
        }
    }

    /// Loads an initial `.hitori.json`, `.hint.json`, or legacy `.int` file on startup.
    pub fn load_file(&mut self, path: impl AsRef<Path>) -> Result<Value, String> {
        let p = path.as_ref();
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let doc = if ext == "int" {
            load_int_workspace(p).map_err(|e| format!("Ошибка открытия .int: {e}"))?
        } else {
            WorkspaceDocument::load_json(p)
                .map_err(|e| format!("Ошибка открытия JSON-проекта: {e}"))?
        };

        self.document = doc;
        self.current_path = Some(p.to_path_buf());
        let kpi = compute_kpi_snapshot(&self.document);
        Ok(json!({
            "ok": true,
            "path": p.to_string_lossy(),
            "title": self.document.title,
            "kpi": kpi,
        }))
    }

    /// Handles one incoming JSON-RPC 2.0 line and returns an optional JSON-RPC response object.
    /// Notifications (requests without `id`) return `None`.
    pub fn handle_message(&mut self, raw: &str) -> Option<Value> {
        let msg: Value = match serde_json::from_str(raw) {
            Ok(v) => v,
            Err(e) => {
                return Some(json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": {
                        "code": -32700,
                        "message": format!("Parse error: {e}")
                    }
                }));
            }
        };

        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));

        // JSON-RPC notifications have no `id` and must not receive a response
        let id_val = id?;

        match method {
            "initialize" => {
                let requested_proto = params
                    .get("protocolVersion")
                    .and_then(Value::as_str)
                    .unwrap_or("2024-11-05");
                Some(json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "result": {
                        "protocolVersion": requested_proto,
                        "capabilities": {
                            "tools": {
                                "listChanged": false
                            }
                        },
                        "serverInfo": {
                            "name": "hitori-mcp",
                            "version": env!("CARGO_PKG_VERSION"),
                        },
                        "instructions": "Локальный инженерный MCP-сервер Hitori (пинч-анализ и синтез сетей теплообменников на базе Rust hint-core). Сначала открой файл через open_project_file или создай проект через create_new_project / import_project_data, выполняй расчёты и синтез, а в конце сохрани изменения через save_project_file (если файл открыт в Hitori Desktop, программа сразу предложит обновить вид)."
                    }
                }))
            }
            "ping" => Some(json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": {}
            })),
            "tools/list" => Some(json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": {
                    "tools": self.list_tools_json()
                }
            })),
            "resources/list" => Some(json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": {
                    "resources": []
                }
            })),
            "prompts/list" => Some(json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": {
                    "prompts": []
                }
            })),
            "tools/call" => {
                let tool_name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let tool_args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let call_result = self.call_tool(tool_name, &tool_args);
                Some(json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "result": call_result
                }))
            }
            other => Some(json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "error": {
                    "code": -32601,
                    "message": format!("Method not found: {other}")
                }
            })),
        }
    }

    fn list_tools_json(&self) -> Vec<Value> {
        let mut tools = vec![
            json!({
                "name": "open_project_file",
                "description": "Открывает проект Hitori (*.hitori.json / *.hint.json) или оригинальный файл HINT 2.2 (*.int) с диска в активную сессию MCP и возвращает сводку KPI и пинча.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Абсолютный путь к файлу .hitori.json, .hint.json или .int" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "create_new_project",
                "description": "Создаёт новый пустой проект пинч-анализа в активной сессии MCP (название, ΔT_min, шкала C/K, опциональные базовые утилиты).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "title": { "type": "string", "description": "Название проекта" },
                        "dt_min": { "type": "number", "description": "Глобальное ΔT_min (K), по умолчанию 10.0" },
                        "temperature_scale": { "type": "string", "enum": ["C", "K"], "description": "Шкала температур: C или K" },
                        "include_default_utilities": { "type": "boolean", "description": "Добавить базовые пар и охлаждающую воду (по умолчанию true)" }
                    }
                }
            }),
            json!({
                "name": "save_project_file",
                "description": "Сохраняет текущий проект из сессии MCP в формат .hitori.json. Если path не указан, перезаписывает ранее открытый .hitori.json (Hitori Desktop автоматически обнаружит обновление на диске).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Опциональный абсолютный путь сохранения (.hitori.json)" }
                    }
                }
            }),
            json!({
                "name": "export_int_v22_file",
                "description": "Экспортирует текущий проект (потоки, ТО, сплиты, утилиты, зоны) в бинарный формат HINT 2.2 (*.int, Windows-1251).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Абсолютный путь для сохранения .int файла" }
                    },
                    "required": ["path"]
                }
            }),
            json!({
                "name": "generate_engineering_report",
                "description": "Генерирует полный инженерный отчёт по пинч-анализу (Markdown и HTML). Может сохранить HTML/Markdown на диск, если передан output_path.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "format": { "type": "string", "enum": ["markdown", "html"], "description": "Формат возврата/сохранения (по умолчанию markdown)" },
                        "output_path": { "type": "string", "description": "Опциональный путь для сохранения отчёта на диск" }
                    }
                }
            }),
        ];

        for def in tool_definitions() {
            tools.push(json!({
                "name": def.name,
                "description": def.description,
                "inputSchema": def.parameters,
            }));
        }

        tools
    }

    fn call_tool(&mut self, name: &str, args: &Value) -> Value {
        let result: Result<Value, String> = match name {
            "open_project_file" => {
                let path = args
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "Укажите параметр path".to_string());
                path.and_then(|p| self.load_file(p))
            }
            "create_new_project" => {
                let title = args
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("Новый проект Hitori");
                let dt_min = args.get("dt_min").and_then(Value::as_f64).unwrap_or(10.0);
                let scale = match args.get("temperature_scale").and_then(Value::as_str) {
                    Some("K" | "k" | "Kelvin") => TemperatureScale::Kelvin,
                    _ => TemperatureScale::Celsius,
                };
                let inc_utils = args
                    .get("include_default_utilities")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                self.document = WorkspaceDocument::empty(
                    title,
                    dt_min,
                    scale,
                    inc_utils,
                    None,
                    None,
                    None,
                    80.0,
                    15.0,
                    3.4,
                    0.10,
                    5.0,
                    AnnualizationMode::StandardCrf,
                );
                self.current_path = None;
                Ok(json!({
                    "ok": true,
                    "title": self.document.title,
                    "dt_min": self.document.project.dt_min,
                    "kpi": compute_kpi_snapshot(&self.document),
                }))
            }
            "save_project_file" => {
                let target = args
                    .get("path")
                    .and_then(Value::as_str)
                    .map(PathBuf::from)
                    .or_else(|| {
                        self.current_path.as_ref().map(|p| {
                            if p.extension().and_then(|e| e.to_str()).eq_ignore_ascii_case_opt("int") {
                                p.with_extension("hitori.json")
                            } else {
                                p.clone()
                            }
                        })
                    });
                match target {
                    None => Err("Не указан путь сохранения path (и никакой файл не был открыт ранее)".to_string()),
                    Some(p) => self
                        .document
                        .save_json(&p)
                        .map(|_| {
                            self.current_path = Some(p.clone());
                            json!({
                                "ok": true,
                                "saved_path": p.to_string_lossy(),
                                "kpi": compute_kpi_snapshot(&self.document),
                            })
                        }),
                }
            }
            "export_int_v22_file" => match args.get("path").and_then(Value::as_str) {
                None => Err("Укажите параметр path для экспорта .int".to_string()),
                Some(p) => save_int_file(&self.document, p).map(|_| {
                    json!({
                        "ok": true,
                        "exported_path": p,
                    })
                }),
            },
            "generate_engineering_report" => {
                let fmt = args
                    .get("format")
                    .and_then(Value::as_str)
                    .unwrap_or("markdown");
                let active = self.document.active_streams();
                let pinch = analyze_pinch(&active, self.document.project.dt_min);
                let targets = evaluate_targets_with_settings(
                    &active,
                    self.document.project.dt_min,
                    &self.document.cost_model,
                    &self.document.settings,
                );
                let util_fit = fit_utilities_to_gcc(&pinch, &self.document.utilities);
                let util_pinches: Vec<f64> = util_fit
                    .utility_pinches
                    .iter()
                    .map(|u| u.t_shifted)
                    .collect();
                let feas = analyze_feasibility(&active, &pinch);
                let mut hen = self.document.to_hen();
                let _ = hen.solve_network(&util_pinches);
                let hen_eval = hen.evaluate_with_pinches(
                    &self.document.cost_model,
                    self.document.settings.annualization_mode,
                    &util_pinches,
                );
                let rpa = hen.remaining_problem_analysis(&self.document.cost_model);
                let nam = build_nam(&hen);
                let loops = find_loops(&hen);
                let paths = find_paths(&hen);
                let dist = build_disturbances_matrix(&hen);
                let exergy = analyze_exergy(
                    &active,
                    &pinch,
                    &self.document.cost_model,
                    &hen,
                    &hen_eval,
                    self.document.project.temperature_scale,
                    self.document.settings.t_ambient_k,
                );

                let content = if fmt.eq_ignore_ascii_case("html") {
                    generate_html_report(
                        &self.document,
                        &pinch,
                        &targets,
                        &feas,
                        &util_fit,
                        &hen_eval,
                        &rpa,
                        &nam,
                        &loops,
                        &paths,
                        &dist,
                        &exergy,
                        ReportSections::default(),
                    )
                } else {
                    generate_markdown_report(
                        &self.document,
                        &pinch,
                        &targets,
                        &hen_eval,
                        &rpa,
                        &exergy,
                    )
                };

                if let Some(out_path) = args.get("output_path").and_then(Value::as_str) {
                    fs::write(out_path, &content)
                        .map_err(|e| format!("Ошибка записи отчёта: {e}"))
                        .map(|_| {
                            json!({
                                "ok": true,
                                "format": fmt,
                                "saved_path": out_path,
                                "bytes": content.len(),
                            })
                        })
                } else {
                    Ok(json!({
                        "ok": true,
                        "format": fmt,
                        "report": content,
                    }))
                }
            }
            _ => {
                // Delegate directly to all 15 `hint-ai::tools::ToolRunner` engineering tools
                let mut runner = ToolRunner::new(self.document.clone());
                let out = runner.execute(name, args);
                let ok = out.get("ok").and_then(Value::as_bool).unwrap_or(true);
                if ok && runner.mutated {
                    self.document = runner.draft_doc;
                }
                if ok {
                    Ok(out)
                } else {
                    Err(out
                        .get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("Ошибка выполнения инструмента")
                        .to_string())
                }
            }
        };

        match result {
            Ok(val) => {
                let text = serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".to_string());
                json!({
                    "content": [{ "type": "text", "text": text }],
                    "isError": false
                })
            }
            Err(err) => json!({
                "content": [{ "type": "text", "text": err }],
                "isError": true
            }),
        }
    }
}

trait OptStrEq {
    fn eq_ignore_ascii_case_opt(self, other: &str) -> bool;
}

impl OptStrEq for Option<&str> {
    fn eq_ignore_ascii_case_opt(self, other: &str) -> bool {
        self.is_some_and(|s| s.eq_ignore_ascii_case(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_handshake_lists_all_20_tools_and_executes_synthesis_round_trip() {
        let mut srv = McpServer::new();

        // 1. initialize
        let init = srv
            .handle_message(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "initialize",
                    "params": { "protocolVersion": "2024-11-05" }
                })
                .to_string(),
            )
            .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "hitori-mcp");

        // Notification returns None
        assert!(
            srv.handle_message(
                &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string()
            )
            .is_none()
        );

        // 2. tools/list -> 5 file/report tools + 15 hint-core tools = 20 tools
        let list = srv
            .handle_message(
                &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }).to_string(),
            )
            .unwrap();
        let tools = list["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 20);

        // 3. Import Linnhoff streams + place E1 above pinch
        let imp = srv
            .handle_message(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 3,
                    "method": "tools/call",
                    "params": {
                        "name": "import_project_data",
                        "arguments": {
                            "title": "MCP Тест",
                            "dt_min": 10.0,
                            "replace_existing": true,
                            "streams": [
                                { "name": "H1", "t_supply": 180.0, "t_target": 80.0, "mcp": 2.0 },
                                { "name": "H2", "t_supply": 150.0, "t_target": 40.0, "mcp": 4.0 },
                                { "name": "C1", "t_supply": 60.0, "t_target": 180.0, "mcp": 3.0 },
                                { "name": "C2", "t_supply": 30.0, "t_target": 130.0, "mcp": 2.6 }
                            ]
                        }
                    }
                })
                .to_string(),
            )
            .unwrap();
        assert_eq!(imp["result"]["isError"], false);
        assert_eq!(srv.document.project.streams.len(), 4);

        let place = srv
            .handle_message(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 4,
                    "method": "tools/call",
                    "params": {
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
                    }
                })
                .to_string(),
            )
            .unwrap();
        assert_eq!(place["result"]["isError"], false);
        assert_eq!(srv.document.exchangers.len(), 1);
        assert!((srv.document.exchangers[0].duty - 60.0).abs() < 1e-3);

        // 4. Save to temp file and reload in a fresh MCP server instance
        let tmp_path = std::env::temp_dir().join("hitori_mcp_test_project.hitori.json");
        let save = srv
            .handle_message(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 5,
                    "method": "tools/call",
                    "params": {
                        "name": "save_project_file",
                        "arguments": { "path": tmp_path.to_string_lossy() }
                    }
                })
                .to_string(),
            )
            .unwrap();
        assert_eq!(save["result"]["isError"], false);

        let mut srv2 = McpServer::new();
        let open = srv2
            .handle_message(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 6,
                    "method": "tools/call",
                    "params": {
                        "name": "open_project_file",
                        "arguments": { "path": tmp_path.to_string_lossy() }
                    }
                })
                .to_string(),
            )
            .unwrap();
        assert_eq!(open["result"]["isError"], false);
        assert_eq!(srv2.document.exchangers.len(), 1);
        let _ = fs::remove_file(&tmp_path);
    }
}
