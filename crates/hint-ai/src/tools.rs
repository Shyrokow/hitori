//! 15 engineering tools wired directly to `hint-core` (Single Source of Truth).
//!
//! All mutating tools operate on a sandboxed `draft_doc: WorkspaceDocument` clone so the agent
//! can plan, build, verify, and self-correct multi-step HEN modifications without ever corrupting
//! the user's active document before approval.

use std::collections::HashMap;

use hint_core::document::{AnnualizationMode, WorkspaceDocument};
use hint_core::exergy::analyze_exergy;
use hint_core::feasibility::analyze_feasibility;
use hint_core::hen::{
    ExchangerSide, ExchangerSpec, ExchangerSpecMode, HeatExchangerNetwork, IssueSeverity,
    ParametricExchangerSpec, StreamSplit, TempEndpointSpec, Utility, UtilityKind,
};
use hint_core::loops::{ShiftStep, apply_shift, build_nam, find_loops, find_paths};
use hint_core::model::{
    CostCorrelation, Project, Stream, StreamKind, TempEnthalpyPoint, TemperatureScale,
};
use hint_core::pinch::analyze_pinch;
use hint_core::retrofit::analyze_retrofit;
use hint_core::sensitivity::analyze_plus_minus;
use hint_core::targeting::{
    UtilitySpec, evaluate_targets_with_settings, optimize_dt_min_with_settings,
    sweep_dt_min_with_settings,
};
use hint_core::utilities::fit_utilities_to_gcc;
use serde_json::{Value, json};

use crate::providers::ToolDefinition;
use crate::types::{KpiSnapshot, ProposedAction, ToolCallTrace};

const EPS: f64 = 1e-6;

/// Returns JSON schemas for all 15 Hitori AI engineering tools.
pub fn tool_definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "get_workspace_summary",
            description: "Возвращает полную точную сводку текущего проекта: все потоки (ID, тип, T_s, T_t, ΔH, m·cp, h, остаток нагрузки), утилиты, сплиты, установленные ТО (температуры, Q, площадь, CAPEX, кросс-пинч), цели пинча, RPA и список всех ошибок/предупреждений.",
            parameters: json!({
                "type": "object",
                "properties": {}
            }),
        },
        ToolDefinition {
            name: "check_pinch_feasibility",
            description: "Выполняет проверку правил метода пинч-дизайна (PDM) выше и ниже пинча: критерии числа потоков (N_H <= N_C / N_H >= N_C), матрицу допустимости пар по CP (CP_H <= CP_C / CP_H >= CP_C) и рекомендации по расщеплению.",
            parameters: json!({
                "type": "object",
                "properties": {}
            }),
        },
        ToolDefinition {
            name: "preview_exchanger",
            description: "Пробный расчёт (dry-run без изменения сети) постановки теплообменника между горячей и холодной сторонами. Возвращает расчётные температуры, Q, ΔT_гор/ΔT_хол, ΔT_LM, F_T, площадь, CAPEX и диагностику.",
            parameters: exchanger_params_schema(),
        },
        ToolDefinition {
            name: "optimize_dt_min",
            description: "Выполняет супертаргетинг (сканирование по ΔT_min) и находит оптимальное ΔT_min с минимумом полных годовых затрат (TAC = OPEX + аннуитетный CAPEX).",
            parameters: json!({
                "type": "object",
                "properties": {
                    "dt_min_low": { "type": "number", "description": "Нижняя граница ΔT_min (K), по умолчанию 3.0" },
                    "dt_min_high": { "type": "number", "description": "Верхняя граница ΔT_min (K), по умолчанию 40.0" },
                    "steps": { "type": "integer", "description": "Число точек скана (5..60), по умолчанию 20" }
                }
            }),
        },
        ToolDefinition {
            name: "find_loops_and_paths",
            description: "Строит матрицу смежности узлов (NAM) и находит все тепловые петли (loops) и пути между утилитами (paths) в текущей сети ТО, включая максимально допустимые сдвиги ΔQ.",
            parameters: json!({
                "type": "object",
                "properties": {}
            }),
        },
        ToolDefinition {
            name: "simulate_fixed_ua",
            description: "Запускает поверочную симуляцию текущей сети при фиксированных проектных значениях UA теплообменников (аналог HINT 2.2 Simulation) с опциональными возмущениями температур или m·cp потоков.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "stream_perturbations": {
                        "type": "array",
                        "description": "Опциональные возмущения потоков для проверки устойчивости сети",
                        "items": {
                            "type": "object",
                            "properties": {
                                "stream_id": { "type": "integer" },
                                "new_t_supply": { "type": "number" },
                                "mcp_multiplier": { "type": "number", "description": "Множитель расхода/m·cp (например 1.1 для +10%)" }
                            },
                            "required": ["stream_id"]
                        }
                    }
                }
            }),
        },
        ToolDefinition {
            name: "analyze_exergy_and_retrofit",
            description: "Выполняет эксергетический анализ (потери эксергии σT_0, рациональный КПД), анализ реконструкции (эффективность площади α, сетевой пинч) и подсказки Plus/Minus по потокам.",
            parameters: json!({
                "type": "object",
                "properties": {}
            }),
        },
        ToolDefinition {
            name: "import_project_data",
            description: "Пакетно создаёт или обновляет проект: название, шкалу температур (C/K), ΔT_min, список технологических потоков (по m·cp, по нагрузке duty_kw, фазовый переход или кусочные точки) и утилит. Используй для импорта из текста, таблиц или скриншотов.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "Название проекта" },
                    "dt_min": { "type": "number", "description": "Глобальное ΔT_min (K)" },
                    "temperature_scale": { "type": "string", "enum": ["C", "K"], "description": "Шкала температур: C (Цельсий) или K (Кельвин)" },
                    "replace_existing": { "type": "boolean", "description": "true — заменить текущие потоки/ТО (для импорта новой задачи); false — добавить к существующим" },
                    "streams": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "name": { "type": "string" },
                                "t_supply": { "type": "number", "description": "Начальная температура T_s" },
                                "t_target": { "type": "number", "description": "Целевая температура T_t" },
                                "mcp": { "type": "number", "description": "Потоковая теплоёмкость m·cp (кВт/K, > 0). Указывай либо mcp, либо duty_kw." },
                                "duty_kw": { "type": "number", "description": "Тепловая нагрузка ΔH (кВт). Можно со знаком (- для горячего, + для холодного) или по модулю." },
                                "kind": { "type": "string", "enum": ["Hot", "Cold"], "description": "Обязательно для изотермических потоков (T_s == T_t)" },
                                "h": { "type": "number", "description": "Коэффициент теплоотдачи h (кВт/(м²·K)), по умолчанию 1.0" },
                                "dt_min_contrib": { "type": "number", "description": "Опциональный индивидуальный вклад ΔT_i/2 (K)" }
                            },
                            "required": ["name", "t_supply", "t_target"]
                        }
                    },
                    "utilities": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "name": { "type": "string" },
                                "kind": { "type": "string", "enum": ["Hot", "Cold"] },
                                "t_supply": { "type": "number" },
                                "t_target": { "type": "number" },
                                "h": { "type": "number", "description": "кВт/(м²·K), по умолчанию 2.0" },
                                "unit_cost": { "type": "number", "description": "Цена $/ (кВт·год), по умолчанию 80 для горячей и 15 для холодной" }
                            },
                            "required": ["name", "kind", "t_supply", "t_target"]
                        }
                    }
                },
                "required": ["streams"]
            }),
        },
        ToolDefinition {
            name: "update_project_settings",
            description: "Обновляет глобальные параметры проекта: ΔT_min, название, коэффициент Ланга, ставку дисконтирования, срок службы или режим аннуитета.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "title": { "type": "string" },
                    "dt_min": { "type": "number" },
                    "lang_factor": { "type": "number" },
                    "interest_rate": { "type": "number", "description": "Ставка в долях (например 0.10 для 10%)" },
                    "lifetime_years": { "type": "number" },
                    "annualization_mode": { "type": "string", "enum": ["StandardCrf", "HintLegacy"] }
                }
            }),
        },
        ToolDefinition {
            name: "add_or_update_stream",
            description: "Добавляет новый технологический поток или изменяет существующий по stream_id.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "stream_id": { "type": "integer", "description": "ID существующего потока для правки; опусти для добавления нового" },
                    "name": { "type": "string" },
                    "t_supply": { "type": "number" },
                    "t_target": { "type": "number" },
                    "mcp": { "type": "number" },
                    "duty_kw": { "type": "number" },
                    "kind": { "type": "string", "enum": ["Hot", "Cold"] },
                    "h": { "type": "number" }
                },
                "required": ["name", "t_supply", "t_target"]
            }),
        },
        ToolDefinition {
            name: "add_or_update_utility",
            description: "Добавляет новую горячую/холодную утилиту или изменяет существующую по utility_id.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "utility_id": { "type": "integer", "description": "ID существующей утилиты; опусти для создания новой" },
                    "name": { "type": "string" },
                    "kind": { "type": "string", "enum": ["Hot", "Cold"] },
                    "t_supply": { "type": "number" },
                    "t_target": { "type": "number" },
                    "h": { "type": "number" },
                    "unit_cost": { "type": "number" }
                },
                "required": ["name", "kind", "t_supply", "t_target"]
            }),
        },
        ToolDefinition {
            name: "split_stream",
            description: "Расщепляет поток на 2–4 параллельные ветви (полный или интервальный 4-сегментный сплит с T_from и T_to ветвей), пересчитывает температуры смешения или удаляет сплит.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "stream_id": { "type": "integer", "description": "ID потока для расщепления" },
                    "fractions": {
                        "type": "array",
                        "items": { "type": "number" },
                        "description": "Доли ветвей (в долях 0..1 или процентах, автоматически нормируются в сумму 1.0, например [0.5, 0.5])"
                    },
                    "t_from": { "type": "number", "description": "Опциональная температура начала расщепления (для интервального сплита Dialog 151)" },
                    "t_to_branches": {
                        "type": "array",
                        "items": { "type": "number" },
                        "description": "Опциональные конечные температуры каждой ветви перед смешением (такой же длины, как fractions)"
                    },
                    "auto_calculate_temps": { "type": "boolean", "description": "Если true — подогнать T_from, T_to и T_mix по уже установленным на ветвях ТО" },
                    "remove": { "type": "boolean", "description": "Если true — удалить расщепление потока" }
                },
                "required": ["stream_id"]
            }),
        },
        ToolDefinition {
            name: "place_exchanger",
            description: "Устанавливает новый теплообменник (рекуперативный, нагреватель или холодильник) в черновую сеть, пересчитывает всю сеть и возвращает точные температуры, площадь, CAPEX и диагностику.",
            parameters: exchanger_params_schema(),
        },
        ToolDefinition {
            name: "remove_exchanger",
            description: "Удаляет теплообменник по exchanger_id или очищает всю сеть (clear_all: true) перед свежим синтезом.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "exchanger_id": { "type": "integer", "description": "ID удаляемого ТО" },
                    "clear_all": { "type": "boolean", "description": "Если true — удалить все ТО (и опционально сплиты при clear_splits: true)" },
                    "clear_splits": { "type": "boolean", "description": "Удалить также все сплиты при clear_all: true" }
                }
            }),
        },
        ToolDefinition {
            name: "apply_loop_or_path_shift",
            description: "Выполняет сдвиг тепловой нагрузки ΔQ вдоль найденной тепловой петли (loop_index из find_loops_and_paths) или пути (path_index) для разрыва петли, уменьшения числа аппаратов или релаксации ΔT_min.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["loop", "path"], "description": "Сдвиг по петле (loop) или пути (path)" },
                    "index": { "type": "integer", "description": "Индекс петли или пути (0-based, из результата find_loops_and_paths)" },
                    "delta_q": { "type": "number", "description": "Величина сдвига ΔQ (кВт; может быть положительной или отрицательной)" }
                },
                "required": ["kind", "index", "delta_q"]
            }),
        },
    ]
}

fn exchanger_params_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": { "type": "string", "description": "Обозначение аппарата, например E1, H1, C1" },
            "mode": {
                "type": "string",
                "enum": ["AbovePinch", "BelowPinch", "FromInlets", "Explicit", "Parametric"],
                "description": "Режим постановки: AbovePinch (выше пинча, привязка к пинчу), BelowPinch (ниже пинча), FromInlets (от входов), Explicit (явные Q и 4 температуры), Parametric (режим Dialog 138)"
            },
            "hot_kind": { "type": "string", "enum": ["stream", "utility"], "description": "Тип горячей стороны: stream или utility" },
            "hot_id": { "type": "integer", "description": "ID горячего потока или горячей утилиты" },
            "hot_branch": { "type": "integer", "description": "Индекс ветви (0-based), если горячий поток расщеплён" },
            "cold_kind": { "type": "string", "enum": ["stream", "utility"], "description": "Тип холодной стороны: stream или utility" },
            "cold_id": { "type": "integer", "description": "ID холодного потока или холодной утилиты" },
            "cold_branch": { "type": "integer", "description": "Индекс ветви (0-based), если холодный поток расщеплён" },
            "spec_kind": {
                "type": "string",
                "enum": ["TickOff", "Duty", "HotOutletTemp", "ColdOutletTemp"],
                "description": "Способ задания нагрузки (для AbovePinch/BelowPinch/FromInlets). По умолчанию TickOff."
            },
            "spec_value": { "type": "number", "description": "Числовое значение для Duty (кВт), HotOutletTemp или ColdOutletTemp" },
            "t_hot_anchor": { "type": "number", "description": "Опциональная опорная температура горячей стороны (T_hot_out для AbovePinch, T_hot_in для BelowPinch/FromInlets)" },
            "t_cold_anchor": { "type": "number", "description": "Опциональная опорная температура холодной стороны (T_cold_in для AbovePinch/FromInlets, T_cold_out для BelowPinch)" },
            "duty": { "type": "number", "description": "Нагрузка Q (кВт) для режимов Explicit или Parametric (UserDuty)" },
            "t_hot_in": { "type": "number", "description": "Температура входа горячего потока (для Explicit / Parametric)" },
            "t_hot_out": { "type": "number", "description": "Температура выхода горячего потока (для Explicit / Parametric)" },
            "t_cold_in": { "type": "number", "description": "Температура входа холодного потока (для Explicit / Parametric)" },
            "t_cold_out": { "type": "number", "description": "Температура выхода холодного потока (для Explicit / Parametric)" },
            "shells": { "type": "integer", "description": "Число корпусов 1-2 (0 = идеальный противоток 1-1, 1/2/3... = 1-2 кожухотрубчатый). По умолчанию 0." }
        },
        "required": ["hot_kind", "hot_id", "cold_kind", "cold_id"]
    })
}

/// Computes a lightweight KPI snapshot of any `WorkspaceDocument` via `hint-core`.
pub fn compute_kpi_snapshot(doc: &WorkspaceDocument) -> KpiSnapshot {
    let active_streams = doc.active_streams();
    let pinch = analyze_pinch(&active_streams, doc.project.dt_min);
    let util_fit = fit_utilities_to_gcc(&pinch, &doc.utilities);
    let util_pinches: Vec<f64> = util_fit
        .utility_pinches
        .iter()
        .map(|u| u.t_shifted)
        .collect();

    let mut hen = doc.to_hen();
    let _ = hen.solve_network(&util_pinches);
    let mut eval = hen.evaluate_with_pinches(
        &doc.cost_model,
        doc.settings.annualization_mode,
        &util_pinches,
    );
    eval.issues
        .extend(hen.check_integrity_area_warnings(&doc.integrity_areas));

    let error_count = eval
        .issues
        .iter()
        .filter(|i| i.severity == IssueSeverity::Error)
        .count();
    let warning_count = eval
        .issues
        .iter()
        .filter(|i| i.severity == IssueSeverity::Warning)
        .count();

    KpiSnapshot {
        num_streams: doc.project.streams.len(),
        num_utilities: doc.utilities.len(),
        num_exchangers: eval.exchangers.len(),
        num_splits: doc.splits.len(),
        dt_min: doc.project.dt_min,
        t_pinch_hot: pinch.t_pinch_hot(),
        t_pinch_cold: pinch.t_pinch_cold(),
        q_hot_min: round2(pinch.q_hot_min),
        q_cold_min: round2(pinch.q_cold_min),
        total_hot_utility: round2(eval.total_hot_utility),
        total_cold_utility: round2(eval.total_cold_utility),
        total_recuperated: round2(eval.total_recuperated_duty),
        total_area: round2(eval.total_area),
        total_capex: round2(eval.total_capital_cost),
        total_opex: round2(eval.total_operating_cost),
        total_annual_cost: round2(eval.total_annual_cost),
        total_pinch_penalty: round2(eval.total_pinch_penalty),
        error_count,
        warning_count,
        all_streams_complete: eval.is_complete,
    }
}

/// Stateful sandboxed tool runner for one AI conversation turn.
pub struct ToolRunner {
    pub draft_doc: WorkspaceDocument,
    pub mutated: bool,
    pub actions: Vec<ProposedAction>,
    pub traces: Vec<ToolCallTrace>,
}

impl ToolRunner {
    pub fn new(initial_doc: WorkspaceDocument) -> Self {
        Self {
            draft_doc: initial_doc,
            mutated: false,
            actions: Vec::new(),
            traces: Vec::new(),
        }
    }

    pub fn execute(&mut self, name: &str, args: &Value) -> Value {
        let (label_ru, is_mutating, outcome) = match name {
            "get_workspace_summary" => (
                "Чтение сводки проекта",
                false,
                Ok(self.tool_get_workspace_summary()),
            ),
            "check_pinch_feasibility" => (
                "Проверка реализуемости PDM",
                false,
                Ok(self.tool_check_feasibility()),
            ),
            "preview_exchanger" => (
                "Пробный расчёт ТО",
                false,
                self.tool_preview_exchanger(args),
            ),
            "optimize_dt_min" => (
                "Оптимизация ΔT_min",
                false,
                Ok(self.tool_optimize_dt_min(args)),
            ),
            "find_loops_and_paths" => (
                "Поиск петель и путей (NAM)",
                false,
                Ok(self.tool_find_loops_and_paths()),
            ),
            "simulate_fixed_ua" => (
                "Поверочная симуляция (фикс. UA)",
                false,
                self.tool_simulate_fixed_ua(args),
            ),
            "analyze_exergy_and_retrofit" => (
                "Эксергия, реконструкция и Plus/Minus",
                false,
                Ok(self.tool_exergy_and_retrofit()),
            ),
            "import_project_data" => (
                "Импорт потоков и утилит",
                true,
                self.tool_import_project_data(args),
            ),
            "update_project_settings" => (
                "Обновление параметров проекта",
                true,
                self.tool_update_project_settings(args),
            ),
            "add_or_update_stream" => (
                "Добавление/правка потока",
                true,
                self.tool_add_or_update_stream(args),
            ),
            "add_or_update_utility" => (
                "Добавление/правка утилиты",
                true,
                self.tool_add_or_update_utility(args),
            ),
            "split_stream" => ("Расщепление потока", true, self.tool_split_stream(args)),
            "place_exchanger" => (
                "Постановка теплообменника",
                true,
                self.tool_place_exchanger(args),
            ),
            "remove_exchanger" => (
                "Удаление теплообменника",
                true,
                self.tool_remove_exchanger(args),
            ),
            "apply_loop_or_path_shift" => (
                "Сдвиг нагрузки по петле/пути",
                true,
                self.tool_apply_shift(args),
            ),
            other => (
                "Неизвестный инструмент",
                false,
                Err(format!("Неизвестный инструмент «{other}»")),
            ),
        };

        match outcome {
            Ok((summary, payload)) => {
                self.traces.push(ToolCallTrace {
                    tool_name: name.to_string(),
                    label_ru: label_ru.to_string(),
                    is_mutating,
                    summary,
                    success: true,
                });
                payload
            }
            Err(err) => {
                self.traces.push(ToolCallTrace {
                    tool_name: name.to_string(),
                    label_ru: label_ru.to_string(),
                    is_mutating,
                    summary: err.clone(),
                    success: false,
                });
                json!({
                    "ok": false,
                    "error": err,
                })
            }
        }
    }

    fn util_pinches(&self) -> Vec<f64> {
        let active = self.draft_doc.active_streams();
        let pinch = analyze_pinch(&active, self.draft_doc.project.dt_min);
        let fit = fit_utilities_to_gcc(&pinch, &self.draft_doc.utilities);
        fit.utility_pinches.iter().map(|u| u.t_shifted).collect()
    }

    fn solved_hen(&self) -> (HeatExchangerNetwork, Vec<f64>) {
        let up = self.util_pinches();
        let mut hen = self.draft_doc.to_hen();
        let _ = hen.solve_network(&up);
        (hen, up)
    }

    fn sync_cost_model_utilities(&mut self) {
        if let Some(hu) = self
            .draft_doc
            .utilities
            .iter()
            .find(|u| u.kind == UtilityKind::Hot)
        {
            self.draft_doc.cost_model.hot_utility = Some(UtilitySpec {
                t_supply: hu.t_supply,
                t_target: hu.t_target,
                h: hu.h,
                unit_cost: hu.unit_cost,
            });
        }
        if let Some(cu) = self
            .draft_doc
            .utilities
            .iter()
            .find(|u| u.kind == UtilityKind::Cold)
        {
            self.draft_doc.cost_model.cold_utility = Some(UtilitySpec {
                t_supply: cu.t_supply,
                t_target: cu.t_target,
                h: cu.h,
                unit_cost: cu.unit_cost,
            });
        }
    }

    /* ==================== READ-ONLY TOOLS ==================== */

    fn tool_get_workspace_summary(&self) -> (String, Value) {
        let active = self.draft_doc.active_streams();
        let pinch = analyze_pinch(&active, self.draft_doc.project.dt_min);
        let targets = evaluate_targets_with_settings(
            &active,
            self.draft_doc.project.dt_min,
            &self.draft_doc.cost_model,
            &self.draft_doc.settings,
        );
        let (hen, up) = self.solved_hen();
        let mut eval = hen.evaluate_with_pinches(
            &self.draft_doc.cost_model,
            self.draft_doc.settings.annualization_mode,
            &up,
        );
        eval.issues
            .extend(hen.check_integrity_area_warnings(&self.draft_doc.integrity_areas));
        let rpa = hen.remaining_problem_analysis(&self.draft_doc.cost_model);

        let streams_json: Vec<Value> = self
            .draft_doc
            .project
            .streams
            .iter()
            .map(|s| {
                let st = eval.streams.iter().find(|x| x.stream_id == s.id);
                json!({
                    "id": s.id,
                    "name": s.name,
                    "kind": format!("{:?}", s.kind()),
                    "t_supply": round2(s.t_supply()),
                    "t_target": round2(s.t_target()),
                    "delta_h_kw": round2(s.delta_h()),
                    "duty_kw": round2(s.duty()),
                    "mcp": s.mcp().map(round4),
                    "h": round3(s.effective_h()),
                    "is_phase_change": s.is_phase_change,
                    "assigned_duty_kw": st.map(|x| round2(x.assigned_duty)).unwrap_or(0.0),
                    "remaining_duty_kw": st.map(|x| round2(x.remaining_duty)).unwrap_or_else(|| round2(s.duty())),
                    "is_complete": st.map(|x| x.is_complete).unwrap_or(false),
                    "remaining_intervals": st.map(|x| &x.remaining_intervals),
                })
            })
            .collect();

        let utilities_json: Vec<Value> = self
            .draft_doc
            .utilities
            .iter()
            .map(|u| {
                json!({
                    "id": u.id,
                    "name": u.name,
                    "kind": format!("{:?}", u.kind),
                    "t_supply": round2(u.t_supply),
                    "t_target": round2(u.t_target),
                    "h": round3(u.h),
                    "unit_cost": round2(u.unit_cost),
                })
            })
            .collect();

        let splits_json: Vec<Value> = self
            .draft_doc
            .splits
            .iter()
            .map(|sp| {
                json!({
                    "stream_id": sp.stream_id,
                    "fractions": sp.fractions,
                    "t_from": sp.t_from.map(round2),
                    "t_to_branches": sp.t_to_branches.iter().map(|&v| round2(v)).collect::<Vec<_>>(),
                    "t_mix": sp.t_mix.map(round2),
                    "is_isothermal": sp.is_isothermal,
                })
            })
            .collect();

        let exchangers_json: Vec<Value> = hen
            .exchangers
            .iter()
            .zip(eval.exchangers.iter())
            .map(|(hx, res)| {
                json!({
                    "id": hx.id,
                    "name": hx.name,
                    "kind": format!("{:?}", res.kind),
                    "hot": format_side(hx.hot),
                    "cold": format_side(hx.cold),
                    "duty_kw": round2(hx.duty),
                    "t_hot_in": round2(hx.t_hot_in),
                    "t_hot_out": round2(hx.t_hot_out),
                    "t_cold_in": round2(hx.t_cold_in),
                    "t_cold_out": round2(hx.t_cold_out),
                    "dt_hot_end": round2(res.dt_hot_end),
                    "dt_cold_end": round2(res.dt_cold_end),
                    "dt_lm": res.dt_lm.map(round2),
                    "ft_factor": res.ft_factor.map(round3),
                    "shells": hx.shells,
                    "area_m2": res.area.map(round2),
                    "capex_usd": round2(res.capital_cost),
                    "opex_usd_yr": round2(res.operating_cost),
                    "cross_pinch_kw": round2(res.cross_pinch_heat),
                })
            })
            .collect();

        let issues_json: Vec<Value> = eval
            .issues
            .iter()
            .map(|i| {
                json!({
                    "severity": format!("{:?}", i.severity),
                    "code": i.code,
                    "exchanger_id": i.exchanger_id,
                    "stream_id": i.stream_id,
                    "message": i.message,
                })
            })
            .collect();

        let summary = format!(
            "{} пот., {} ТО, пинч {:?}/{:?}, ошибок: {}, преупр.: {}",
            streams_json.len(),
            exchangers_json.len(),
            pinch.t_pinch_hot().map(round2),
            pinch.t_pinch_cold().map(round2),
            eval.issues
                .iter()
                .filter(|i| i.severity == IssueSeverity::Error)
                .count(),
            eval.issues
                .iter()
                .filter(|i| i.severity == IssueSeverity::Warning)
                .count(),
        );

        let payload = json!({
            "ok": true,
            "title": self.draft_doc.title,
            "temperature_scale": self.draft_doc.project.temperature_scale.symbol(),
            "dt_min": round2(self.draft_doc.project.dt_min),
            "pinch": {
                "t_pinch_hot": pinch.t_pinch_hot().map(round2),
                "t_pinch_cold": pinch.t_pinch_cold().map(round2),
                "q_hot_min_kw": round2(pinch.q_hot_min),
                "q_cold_min_kw": round2(pinch.q_cold_min),
                "max_heat_recovery_kw": round2(pinch.max_heat_recovery),
                "is_threshold": pinch.t_pinch_hot().is_none(),
            },
            "targets": {
                "area_1_1_m2": round2(targets.area_min),
                "area_1_2_m2": round2(targets.area_1_2),
                "n_min_mer": targets.units.n_min_mer,
                "n_min_overall": targets.units.n_min_overall,
                "shells_total": targets.shells_total,
                "target_opex": round2(targets.operating_cost),
                "target_capex_annual": round2(targets.capital_cost_annual),
                "target_tac": round2(targets.total_annual_cost),
            },
            "network_totals": {
                "total_hot_utility_kw": round2(eval.total_hot_utility),
                "total_cold_utility_kw": round2(eval.total_cold_utility),
                "total_recuperated_kw": round2(eval.total_recuperated_duty),
                "total_area_m2": round2(eval.total_area),
                "total_capex_usd": round2(eval.total_capital_cost),
                "total_opex_usd_yr": round2(eval.total_operating_cost),
                "total_tac_usd_yr": round2(eval.total_annual_cost),
                "total_pinch_penalty_kw": round2(eval.total_pinch_penalty),
                "all_streams_complete": eval.is_complete,
            },
            "rpa": {
                "projected_q_hot_kw": round2(rpa.projected_q_hot),
                "projected_q_cold_kw": round2(rpa.projected_q_cold),
                "energy_penalty_kw": round2(rpa.energy_penalty_kw),
                "projected_area_m2": round2(rpa.projected_area),
                "area_penalty_m2": round2(rpa.area_penalty_m2),
            },
            "streams": streams_json,
            "utilities": utilities_json,
            "splits": splits_json,
            "exchangers": exchangers_json,
            "issues": issues_json,
        });

        (summary, payload)
    }

    fn tool_check_feasibility(&self) -> (String, Value) {
        let active = self.draft_doc.active_streams();
        let pinch = analyze_pinch(&active, self.draft_doc.project.dt_min);
        let feas = analyze_feasibility(&active, &pinch);

        let summary = format!(
            "Выше пинча: {}H/{}C ({}), Ниже пинча: {}H/{}C ({})",
            feas.above.hot_streams_at_pinch.len(),
            feas.above.cold_streams_at_pinch.len(),
            if feas.above.count_criterion_met {
                "OK"
            } else {
                "нужен сплит"
            },
            feas.below.hot_streams_at_pinch.len(),
            feas.below.cold_streams_at_pinch.len(),
            if feas.below.count_criterion_met {
                "OK"
            } else {
                "нужен сплит"
            },
        );
        let payload = json!({
            "ok": true,
            "feasibility": feas,
        });
        (summary, payload)
    }

    fn tool_preview_exchanger(&self, args: &Value) -> Result<(String, Value), String> {
        let (mut hen, up) = self.solved_hen();
        let new_id = place_exchanger_on_hen(&mut hen, args, &up)?;
        let eval = hen.evaluate_with_pinches(
            &self.draft_doc.cost_model,
            self.draft_doc.settings.annualization_mode,
            &up,
        );
        let hx = hen
            .exchangers
            .iter()
            .find(|e| e.id == new_id)
            .ok_or("Не удалось найти рассчитанный пробный ТО")?;
        let res = eval
            .exchangers
            .iter()
            .find(|r| r.exchanger_id == new_id)
            .ok_or("Нет результата оценки пробного ТО")?;

        let summary = format!(
            "«{}»: Q={:.1} кВт, ΔT=({:.1}/{:.1}) K, A={} м², проблем: {}",
            hx.name,
            hx.duty,
            res.dt_hot_end,
            res.dt_cold_end,
            res.area
                .map(|a| format!("{a:.1}"))
                .unwrap_or_else(|| "—".into()),
            res.issues.len()
        );
        let payload = json!({
            "ok": true,
            "dry_run": true,
            "name": hx.name,
            "duty_kw": round2(hx.duty),
            "t_hot_in": round2(hx.t_hot_in),
            "t_hot_out": round2(hx.t_hot_out),
            "t_cold_in": round2(hx.t_cold_in),
            "t_cold_out": round2(hx.t_cold_out),
            "dt_hot_end": round2(res.dt_hot_end),
            "dt_cold_end": round2(res.dt_cold_end),
            "dt_lm": res.dt_lm.map(round2),
            "ft_factor": res.ft_factor.map(round3),
            "area_m2": res.area.map(round2),
            "capex_usd": round2(res.capital_cost),
            "opex_usd_yr": round2(res.operating_cost),
            "cross_pinch_kw": round2(res.cross_pinch_heat),
            "issues": res.issues,
        });
        Ok((summary, payload))
    }

    fn tool_optimize_dt_min(&self, args: &Value) -> (String, Value) {
        let active = self.draft_doc.active_streams();
        let lo = args
            .get("dt_min_low")
            .and_then(Value::as_f64)
            .unwrap_or(3.0)
            .max(0.5);
        let hi = args
            .get("dt_min_high")
            .and_then(Value::as_f64)
            .unwrap_or(40.0)
            .max(lo + 1.0);
        let steps = args
            .get("steps")
            .and_then(Value::as_u64)
            .unwrap_or(20)
            .clamp(5, 60) as usize;

        let sweep = sweep_dt_min_with_settings(
            &active,
            lo,
            hi,
            steps,
            &self.draft_doc.cost_model,
            &self.draft_doc.settings,
        );
        let opt = optimize_dt_min_with_settings(
            &active,
            lo,
            hi,
            &self.draft_doc.cost_model,
            &self.draft_doc.settings,
        );

        let sample_points: Vec<Value> = sweep
            .iter()
            .map(|p| {
                json!({
                    "dt_min": round2(p.dt_min),
                    "q_hot_min": round2(p.q_hot_min),
                    "q_cold_min": round2(p.q_cold_min),
                    "area_min": round2(p.area_min),
                    "opex": round2(p.operating_cost),
                    "capex_annual": round2(p.capital_cost_annual),
                    "tac": round2(p.total_annual_cost),
                })
            })
            .collect();

        let summary = format!(
            "Оптимум ΔT_min = {:.2} K (TAC = {:.0} $/год, Q_H = {:.1} кВт)",
            opt.dt_min, opt.total_annual_cost, opt.q_hot_min
        );
        let payload = json!({
            "ok": true,
            "current_dt_min": round2(self.draft_doc.project.dt_min),
            "optimum": {
                "dt_min": round2(opt.dt_min),
                "q_hot_min": round2(opt.q_hot_min),
                "q_cold_min": round2(opt.q_cold_min),
                "area_1_1_m2": round2(opt.area_min),
                "area_1_2_m2": round2(opt.area_1_2),
                "opex_usd_yr": round2(opt.operating_cost),
                "capex_annual_usd_yr": round2(opt.capital_cost_annual),
                "tac_usd_yr": round2(opt.total_annual_cost),
            },
            "sweep_points": sample_points,
        });
        (summary, payload)
    }

    fn tool_find_loops_and_paths(&self) -> (String, Value) {
        let (hen, _) = self.solved_hen();
        let nam = build_nam(&hen);
        let loops = find_loops(&hen);
        let paths = find_paths(&hen);

        let loops_json: Vec<Value> = loops
            .iter()
            .enumerate()
            .map(|(i, lp)| {
                json!({
                    "index": i,
                    "steps": lp.steps,
                    "max_positive_shift_kw": round2(lp.max_shift_positive),
                    "max_negative_shift_kw": round2(lp.max_shift_negative),
                })
            })
            .collect();

        let paths_json: Vec<Value> = paths
            .iter()
            .enumerate()
            .map(|(i, p)| {
                json!({
                    "index": i,
                    "hot_utility_id": p.hot_utility_id,
                    "cold_utility_id": p.cold_utility_id,
                    "steps": p.steps,
                    "max_positive_shift_kw": round2(p.max_shift_positive),
                    "max_negative_shift_kw": round2(p.max_shift_negative),
                })
            })
            .collect();

        let summary = format!(
            "Петель: {} (Эйлер: {}), путей: {}",
            loops.len(),
            nam.independent_loops_count,
            paths.len()
        );
        let payload = json!({
            "ok": true,
            "euler_independent_loops": nam.independent_loops_count,
            "num_exchangers": nam.num_exchangers,
            "loops": loops_json,
            "paths": paths_json,
        });
        (summary, payload)
    }

    fn tool_simulate_fixed_ua(&self, args: &Value) -> Result<(String, Value), String> {
        let (mut hen, up) = self.solved_hen();
        let design_ua = hen.design_ua_map();
        if design_ua.is_empty() {
            return Err("В сети нет рассчитанных теплообменников с ненулевым UA для симуляции".into());
        }

        if let Some(perts) = args.get("stream_perturbations").and_then(Value::as_array) {
            for p in perts {
                let sid = p
                    .get("stream_id")
                    .and_then(Value::as_u64)
                    .ok_or("Не указан stream_id в stream_perturbations")?
                    as usize;
                if let Some(s) = hen.streams.iter_mut().find(|x| x.id == sid) {
                    let old_ts = s.t_supply();
                    let old_tt = s.t_target();
                    let old_mcp = s.mcp();
                    let new_ts = p
                        .get("new_t_supply")
                        .and_then(Value::as_f64)
                        .unwrap_or(old_ts);
                    let mult = p
                        .get("mcp_multiplier")
                        .and_then(Value::as_f64)
                        .unwrap_or(1.0)
                        .max(0.05);
                    if let Some(cp) = old_mcp {
                        let sign = if s.kind() == StreamKind::Hot { -1.0 } else { 1.0 };
                        let dh = sign * (new_ts - old_tt).abs() * cp * mult;
                        let mut updated = Stream::linear(s.id, s.name.clone(), new_ts, old_tt, dh);
                        updated.h = s.h;
                        updated.cost = s.cost;
                        updated.physical_props = s.physical_props;
                        *s = updated;
                    }
                }
            }
        }

        let (_sim_hen, sim) = hen.simulate_fixed_ua(
            &self.draft_doc.cost_model,
            self.draft_doc.settings.annualization_mode,
            &up,
            &design_ua,
            None,
        )?;

        let summary = format!(
            "Сходимость: {} ({} итер.), Q_H={:.1} кВт, Q_C={:.1} кВт, пересечений: {}",
            if sim.converged { "да" } else { "нет" },
            sim.outer_iterations,
            sim.total_hot_utility,
            sim.total_cold_utility,
            if sim.has_crossover { "есть" } else { "нет" }
        );
        let payload = json!({
            "ok": true,
            "simulation": sim,
        });
        Ok((summary, payload))
    }

    fn tool_exergy_and_retrofit(&self) -> (String, Value) {
        let active = self.draft_doc.active_streams();
        let pinch = analyze_pinch(&active, self.draft_doc.project.dt_min);
        let (hen, up) = self.solved_hen();
        let eval = hen.evaluate_with_pinches(
            &self.draft_doc.cost_model,
            self.draft_doc.settings.annualization_mode,
            &up,
        );
        let exergy = analyze_exergy(
            &active,
            &pinch,
            &self.draft_doc.cost_model,
            &hen,
            &eval,
            self.draft_doc.project.temperature_scale,
            self.draft_doc.settings.t_ambient_k,
        );
        let retrofit = analyze_retrofit(
            &active,
            &self.draft_doc.cost_model,
            &self.draft_doc.settings,
            &hen,
            &eval,
        );
        let plus_minus = analyze_plus_minus(&active, &pinch);

        let summary = format!(
            "Необратимость σT_0 = {:.1} кВт (цель {:.1} кВт), α = {:.2}, рекомендаций: {}",
            exergy.installed_irreversibility_kw,
            exergy.target_irreversibility_kw,
            retrofit.area_efficiency_alpha,
            retrofit.recommendations.len()
        );
        let payload = json!({
            "ok": true,
            "exergy": {
                "t_ambient_k": exergy.t_ambient_k,
                "target_irreversibility_kw": round2(exergy.target_irreversibility_kw),
                "installed_irreversibility_kw": round2(exergy.installed_irreversibility_kw),
                "installed_rational_efficiency_pct": round2(exergy.installed_rational_efficiency_pct),
            },
            "retrofit": {
                "existing_energy_kw": round2(retrofit.existing_energy_kw),
                "potential_savings_kw": round2(retrofit.potential_savings_kw),
                "area_efficiency_alpha": round3(retrofit.area_efficiency_alpha),
                "network_pinch_matches_process_pinch": retrofit.network_pinch_matches_process_pinch,
                "recommendations": retrofit.recommendations,
            },
            "plus_minus_hints": plus_minus,
        });
        (summary, payload)
    }

    /* ==================== MUTATING TOOLS (SANDBOXED ON draft_doc) ==================== */

    fn tool_import_project_data(&mut self, args: &Value) -> Result<(String, Value), String> {
        let replace = args
            .get("replace_existing")
            .and_then(Value::as_bool)
            .unwrap_or(self.draft_doc.project.streams.is_empty());

        if let Some(title) = args.get("title").and_then(Value::as_str)
            && !title.trim().is_empty()
        {
            self.draft_doc.title = title.trim().to_string();
        }
        if let Some(dt_min) = args.get("dt_min").and_then(Value::as_f64)
            && dt_min >= 0.5
        {
            self.draft_doc.project.dt_min = dt_min;
        }
        if let Some(scale) = args.get("temperature_scale").and_then(Value::as_str) {
            self.draft_doc.project.temperature_scale = match scale {
                "K" | "k" | "Kelvin" => TemperatureScale::Kelvin,
                _ => TemperatureScale::Celsius,
            };
        }

        if replace {
            self.draft_doc.project.streams.clear();
            self.draft_doc.splits.clear();
            self.draft_doc.exchangers.clear();
            if args.get("utilities").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
                self.draft_doc.utilities.clear();
            }
        }

        let raw_streams = args
            .get("streams")
            .and_then(Value::as_array)
            .ok_or("Не передан массив streams для импорта")?;
        if raw_streams.is_empty() {
            return Err("Массив streams пуст".to_string());
        }

        let first_sid = self
            .draft_doc
            .project
            .streams
            .iter()
            .map(|s| s.id)
            .max()
            .unwrap_or(0)
            + 1;

        let mut imported_count = 0usize;
        for (offset, item) in raw_streams.iter().enumerate() {
            let stream = parse_stream_from_json(first_sid + offset, item)?;
            self.draft_doc.project.streams.push(stream);
            imported_count += 1;
        }

        let mut util_count = 0usize;
        if let Some(raw_utils) = args.get("utilities").and_then(Value::as_array) {
            let first_uid = self
                .draft_doc
                .utilities
                .iter()
                .map(|u| u.id)
                .max()
                .unwrap_or(0)
                + 1;
            for (offset, item) in raw_utils.iter().enumerate() {
                let u = parse_utility_from_json(first_uid + offset, item)?;
                self.draft_doc.utilities.push(u);
                util_count += 1;
            }
        } else if self.draft_doc.utilities.is_empty() {
            // Auto-create safe default hot & cold utilities covering the stream temperature span
            let proj_tmp = Project {
                dt_min: self.draft_doc.project.dt_min,
                temperature_scale: self.draft_doc.project.temperature_scale,
                streams: self.draft_doc.project.streams.clone(),
                ..self.draft_doc.project.clone()
            };
            let template = WorkspaceDocument::from_project(self.draft_doc.title.clone(), proj_tmp);
            self.draft_doc.utilities = template.utilities;
            util_count = self.draft_doc.utilities.len();
        }

        self.sync_cost_model_utilities();
        self.mutated = true;
        let desc = if util_count > 0 {
            format!(
                "Импортировано потоков: {imported_count}, утилит: {util_count} (ΔT_min = {:.1} K)",
                self.draft_doc.project.dt_min
            )
        } else {
            format!(
                "Импортировано потоков: {imported_count} (ΔT_min = {:.1} K)",
                self.draft_doc.project.dt_min
            )
        };
        self.actions.push(ProposedAction {
            kind: "import".to_string(),
            description_ru: desc.clone(),
        });

        let (_, full_summary) = self.tool_get_workspace_summary();
        Ok((desc, full_summary))
    }

    fn tool_update_project_settings(&mut self, args: &Value) -> Result<(String, Value), String> {
        let mut changes = Vec::new();
        if let Some(t) = args.get("title").and_then(Value::as_str)
            && !t.trim().is_empty()
        {
            self.draft_doc.title = t.trim().to_string();
            changes.push(format!("название «{}»", self.draft_doc.title));
        }
        if let Some(dt) = args.get("dt_min").and_then(Value::as_f64) {
            if dt < 0.5 || dt > 250.0 {
                return Err(format!("Некорректное ΔT_min = {dt:.2} K (допустимо 0.5..250 K)"));
            }
            self.draft_doc.project.dt_min = dt;
            changes.push(format!("ΔT_min = {dt:.2} K"));
        }
        if let Some(lf) = args.get("lang_factor").and_then(Value::as_f64)
            && lf > 0.0
        {
            self.draft_doc.cost_model.lang_factor = lf;
            self.draft_doc.project.economics.lang_factor = lf;
            changes.push(format!("Lang = {lf:.2}"));
        }
        if let Some(ir) = args.get("interest_rate").and_then(Value::as_f64)
            && ir >= 0.0
        {
            let rate = if ir > 1.0 { ir / 100.0 } else { ir };
            self.draft_doc.cost_model.interest_rate = rate;
            self.draft_doc.project.economics.interest_rate = rate * 100.0;
            changes.push(format!("ставка = {:.1}%", rate * 100.0));
        }
        if let Some(n) = args.get("lifetime_years").and_then(Value::as_f64)
            && n >= 1.0
        {
            self.draft_doc.cost_model.lifetime_years = n;
            self.draft_doc.project.economics.payback_years = n;
            changes.push(format!("срок = {n:.0} лет"));
        }
        if let Some(mode) = args.get("annualization_mode").and_then(Value::as_str) {
            self.draft_doc.settings.annualization_mode = match mode {
                "HintLegacy" => AnnualizationMode::HintLegacy,
                _ => AnnualizationMode::StandardCrf,
            };
            changes.push(format!("аннуитет = {mode}"));
        }

        if changes.is_empty() {
            return Err("Не переданы параметры для обновления".to_string());
        }

        // Re-solve exchangers against the new dt_min
        let (hen, _) = self.solved_hen();
        self.draft_doc.sync_from_hen(&hen);

        self.mutated = true;
        let desc = format!("Обновлены настройки проекта: {}", changes.join(", "));
        self.actions.push(ProposedAction {
            kind: "settings".to_string(),
            description_ru: desc.clone(),
        });
        let kpi = compute_kpi_snapshot(&self.draft_doc);
        Ok((desc, json!({ "ok": true, "kpi": kpi })))
    }

    fn tool_add_or_update_stream(&mut self, args: &Value) -> Result<(String, Value), String> {
        let existing_id = args.get("stream_id").and_then(Value::as_u64).map(|v| v as usize);
        let id = existing_id.unwrap_or_else(|| {
            self.draft_doc
                .project
                .streams
                .iter()
                .map(|s| s.id)
                .max()
                .unwrap_or(0)
                + 1
        });
        let stream = parse_stream_from_json(id, args)?;
        let action_verb = if let Some(pos) = self
            .draft_doc
            .project
            .streams
            .iter()
            .position(|s| s.id == id)
        {
            self.draft_doc.project.streams[pos] = stream.clone();
            "Обновлён поток"
        } else {
            self.draft_doc.project.streams.push(stream.clone());
            "Добавлен поток"
        };

        let (hen, _) = self.solved_hen();
        self.draft_doc.sync_from_hen(&hen);
        self.mutated = true;
        let desc = format!(
            "{action_verb} S{} «{}» ({:.1} → {:.1}, ΔH = {:.1} кВт)",
            stream.id,
            stream.name,
            stream.t_supply(),
            stream.t_target(),
            stream.delta_h()
        );
        self.actions.push(ProposedAction {
            kind: "stream".to_string(),
            description_ru: desc.clone(),
        });
        let kpi = compute_kpi_snapshot(&self.draft_doc);
        Ok((desc, json!({ "ok": true, "stream_id": stream.id, "kpi": kpi })))
    }

    fn tool_add_or_update_utility(&mut self, args: &Value) -> Result<(String, Value), String> {
        let existing_id = args
            .get("utility_id")
            .and_then(Value::as_u64)
            .map(|v| v as usize);
        let id = existing_id.unwrap_or_else(|| {
            self.draft_doc
                .utilities
                .iter()
                .map(|u| u.id)
                .max()
                .unwrap_or(0)
                + 1
        });
        let util = parse_utility_from_json(id, args)?;
        let verb = if let Some(pos) = self.draft_doc.utilities.iter().position(|u| u.id == id) {
            self.draft_doc.utilities[pos] = util.clone();
            "Обновлена утилита"
        } else {
            self.draft_doc.utilities.push(util.clone());
            "Добавлена утилита"
        };
        self.sync_cost_model_utilities();
        let (hen, _) = self.solved_hen();
        self.draft_doc.sync_from_hen(&hen);
        self.mutated = true;
        let desc = format!(
            "{verb} U{} «{}» ({:.1} → {:.1}, {:.0} $/кВт·год)",
            util.id, util.name, util.t_supply, util.t_target, util.unit_cost
        );
        self.actions.push(ProposedAction {
            kind: "utility".to_string(),
            description_ru: desc.clone(),
        });
        Ok((desc, json!({ "ok": true, "utility_id": util.id })))
    }

    fn tool_split_stream(&mut self, args: &Value) -> Result<(String, Value), String> {
        let stream_id = args
            .get("stream_id")
            .and_then(Value::as_u64)
            .ok_or("Не указан stream_id")? as usize;
        let (mut hen, up) = self.solved_hen();

        if args.get("remove").and_then(Value::as_bool).unwrap_or(false) {
            hen.remove_split(stream_id);
            let _ = hen.solve_network(&up);
            self.draft_doc.sync_from_hen(&hen);
            self.mutated = true;
            let desc = format!("Удалено расщепление потока S{stream_id}");
            self.actions.push(ProposedAction {
                kind: "split".to_string(),
                description_ru: desc.clone(),
            });
            return Ok((desc, json!({ "ok": true, "stream_id": stream_id, "removed": true })));
        }

        if args
            .get("auto_calculate_temps")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            && args.get("fractions").is_none()
        {
            let sp = hen.auto_calculate_split_temperatures(stream_id, &up)?;
            self.draft_doc.sync_from_hen(&hen);
            self.mutated = true;
            let desc = format!(
                "Пересчитаны температуры сплита S{stream_id} (T_mix = {:?})",
                sp.t_mix.map(round2)
            );
            self.actions.push(ProposedAction {
                kind: "split".to_string(),
                description_ru: desc.clone(),
            });
            return Ok((desc, json!({ "ok": true, "split": sp })));
        }

        let raw_fracs = args
            .get("fractions")
            .and_then(Value::as_array)
            .ok_or("Укажите fractions (например [0.5, 0.5])")?;
        let mut fracs: Vec<f64> = raw_fracs
            .iter()
            .filter_map(Value::as_f64)
            .filter(|&v| v > EPS)
            .collect();
        if fracs.len() < 2 || fracs.len() > 4 {
            return Err("Число ветвей сплита должно быть от 2 до 4".to_string());
        }
        let sum: f64 = fracs.iter().sum();
        for f in &mut fracs {
            *f /= sum;
        }

        let stream = hen
            .find_stream(stream_id)
            .cloned()
            .ok_or_else(|| format!("Поток S{stream_id} не найден"))?;

        let split = if let Some(t_from) = args.get("t_from").and_then(Value::as_f64) {
            let t_to_branches: Vec<f64> = args
                .get("t_to_branches")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(Value::as_f64).collect())
                .filter(|v: &Vec<f64>| v.len() == fracs.len())
                .unwrap_or_else(|| vec![stream.t_target(); fracs.len()]);
            StreamSplit::ranged(&stream, fracs.clone(), t_from, t_to_branches)?
        } else {
            StreamSplit::new(stream_id, fracs.clone())?
        };

        hen.set_split(split.clone())?;
        let _ = hen.solve_network(&up);
        self.draft_doc.sync_from_hen(&hen);
        self.mutated = true;

        let pct_str: Vec<String> = fracs.iter().map(|f| format!("{:.0}%", f * 100.0)).collect();
        let desc = format!(
            "Расщеплён поток S{stream_id} «{}» ({})",
            stream.name,
            pct_str.join(" / ")
        );
        self.actions.push(ProposedAction {
            kind: "split".to_string(),
            description_ru: desc.clone(),
        });
        Ok((desc, json!({ "ok": true, "split": split })))
    }

    fn tool_place_exchanger(&mut self, args: &Value) -> Result<(String, Value), String> {
        let (mut hen, up) = self.solved_hen();
        let new_id = place_exchanger_on_hen(&mut hen, args, &up)?;
        let eval = hen.evaluate_with_pinches(
            &self.draft_doc.cost_model,
            self.draft_doc.settings.annualization_mode,
            &up,
        );
        self.draft_doc.sync_from_hen(&hen);
        self.mutated = true;

        let hx = hen
            .exchangers
            .iter()
            .find(|e| e.id == new_id)
            .ok_or("Не найден созданный ТО")?;
        let res = eval
            .exchangers
            .iter()
            .find(|r| r.exchanger_id == new_id)
            .ok_or("Нет результата оценки ТО")?;

        let desc = format!(
            "Установлен ТО «{}» ({} → {}, Q = {:.1} кВт, ΔT = {:.1}/{:.1} K)",
            hx.name,
            format_side(hx.hot),
            format_side(hx.cold),
            hx.duty,
            res.dt_hot_end,
            res.dt_cold_end
        );
        self.actions.push(ProposedAction {
            kind: "exchanger_add".to_string(),
            description_ru: desc.clone(),
        });

        let payload = json!({
            "ok": true,
            "exchanger_id": hx.id,
            "name": hx.name,
            "duty_kw": round2(hx.duty),
            "t_hot_in": round2(hx.t_hot_in),
            "t_hot_out": round2(hx.t_hot_out),
            "t_cold_in": round2(hx.t_cold_in),
            "t_cold_out": round2(hx.t_cold_out),
            "dt_hot_end": round2(res.dt_hot_end),
            "dt_cold_end": round2(res.dt_cold_end),
            "area_m2": res.area.map(round2),
            "capex_usd": round2(res.capital_cost),
            "cross_pinch_kw": round2(res.cross_pinch_heat),
            "exchanger_issues": res.issues,
            "all_network_issues_count": eval.issues.len(),
            "all_streams_complete": eval.is_complete,
        });
        Ok((desc, payload))
    }

    fn tool_remove_exchanger(&mut self, args: &Value) -> Result<(String, Value), String> {
        let (mut hen, up) = self.solved_hen();
        let clear_all = args.get("clear_all").and_then(Value::as_bool).unwrap_or(false);
        let clear_splits = args
            .get("clear_splits")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        let desc = if clear_all {
            let n = hen.exchangers.len();
            hen.exchangers.clear();
            if clear_splits {
                hen.splits.clear();
            }
            format!("Очищена сеть теплообменников (удалено {n} шт.)")
        } else {
            let eid = args
                .get("exchanger_id")
                .and_then(Value::as_u64)
                .ok_or("Укажите exchanger_id или clear_all: true")? as usize;
            let name = hen
                .exchangers
                .iter()
                .find(|e| e.id == eid)
                .map(|e| e.name.clone())
                .ok_or_else(|| format!("Теплообменник #{eid} не найден"))?;
            hen.remove_exchanger(eid);
            format!("Удалён теплообменник #{eid} «{name}»")
        };

        let _ = hen.solve_network(&up);
        self.draft_doc.sync_from_hen(&hen);
        self.mutated = true;
        self.actions.push(ProposedAction {
            kind: "exchanger_remove".to_string(),
            description_ru: desc.clone(),
        });
        Ok((desc, json!({ "ok": true, "remaining_exchangers": hen.exchangers.len() })))
    }

    fn tool_apply_shift(&mut self, args: &Value) -> Result<(String, Value), String> {
        let kind = args
            .get("kind")
            .and_then(Value::as_str)
            .ok_or("Укажите kind: loop или path")?;
        let idx = args
            .get("index")
            .and_then(Value::as_u64)
            .ok_or("Укажите index (0-based)")? as usize;
        let delta_q = args
            .get("delta_q")
            .and_then(Value::as_f64)
            .ok_or("Укажите delta_q (кВт)")?;

        let (hen, up) = self.solved_hen();
        let steps: Vec<ShiftStep> = match kind {
            "loop" => {
                let loops = find_loops(&hen);
                loops
                    .get(idx)
                    .ok_or_else(|| format!("Петля #{idx} не найдена (всего {})", loops.len()))?
                    .steps
                    .clone()
            }
            "path" => {
                let paths = find_paths(&hen);
                paths
                    .get(idx)
                    .ok_or_else(|| format!("Путь #{idx} не найден (всего {})", paths.len()))?
                    .steps
                    .clone()
            }
            _ => return Err("kind должен быть 'loop' или 'path'".into()),
        };

        let mut next_hen = apply_shift(&hen, &steps, delta_q)?;
        let _ = next_hen.solve_network(&up);
        let eval = next_hen.evaluate_with_pinches(
            &self.draft_doc.cost_model,
            self.draft_doc.settings.annualization_mode,
            &up,
        );
        self.draft_doc.sync_from_hen(&next_hen);
        self.mutated = true;

        let kind_ru = if kind == "loop" { "петле" } else { "пути" };
        let desc = format!(
            "Сдвиг по {kind_ru} #{} на ΔQ = {:+.1} кВт (осталось ТО: {})",
            idx + 1,
            delta_q,
            next_hen.exchangers.len()
        );
        self.actions.push(ProposedAction {
            kind: "shift".to_string(),
            description_ru: desc.clone(),
        });

        Ok((
            desc,
            json!({
                "ok": true,
                "remaining_exchangers": next_hen.exchangers.len(),
                "total_hot_utility_kw": round2(eval.total_hot_utility),
                "total_cold_utility_kw": round2(eval.total_cold_utility),
                "total_tac_usd_yr": round2(eval.total_annual_cost),
                "issues": eval.issues,
            }),
        ))
    }
}

/* ==================== PARSING HELPERS ==================== */

fn parse_stream_from_json(id: usize, v: &Value) -> Result<Stream, String> {
    let name = v
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Поток")
        .to_string();
    let ts = v
        .get("t_supply")
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("Для потока «{name}» не указана t_supply"))?;
    let tt = v
        .get("t_target")
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("Для потока «{name}» не указана t_target"))?;
    let h = v
        .get("h")
        .and_then(Value::as_f64)
        .filter(|&x| x > EPS)
        .unwrap_or(1.0);
    let dt_contrib = v.get("dt_min_contrib").and_then(Value::as_f64);

    let dt = (ts - tt).abs();
    let is_hot = if dt > EPS {
        ts > tt
    } else if let Some(kind) = v.get("kind").and_then(Value::as_str) {
        kind.eq_ignore_ascii_case("hot")
    } else if let Some(q) = v.get("duty_kw").and_then(Value::as_f64) {
        q < 0.0
    } else {
        return Err(format!(
            "Для изотермического потока «{name}» (T_s == T_t) укажите kind: 'Hot' или 'Cold'"
        ));
    };

    let delta_h = if let Some(q) = v.get("duty_kw").and_then(Value::as_f64) {
        if q.abs() <= EPS {
            return Err(format!("Тепловая нагрузка потока «{name}» должна быть ненулевой"));
        }
        if is_hot { -q.abs() } else { q.abs() }
    } else if let Some(mcp) = v.get("mcp").and_then(Value::as_f64) {
        if mcp <= EPS || dt <= EPS {
            return Err(format!(
                "Для потока «{name}» укажите положительное mcp (при T_s != T_t) или duty_kw"
            ));
        }
        let mag = mcp * dt;
        if is_hot { -mag } else { mag }
    } else {
        return Err(format!(
            "Для потока «{name}» укажите либо mcp (кВт/K), либо duty_kw (кВт)"
        ));
    };

    let mut s = if dt <= EPS {
        let mut iso = Stream::piecewise(
            id,
            name,
            vec![
                TempEnthalpyPoint {
                    temperature: ts,
                    enthalpy: 0.0,
                },
                TempEnthalpyPoint {
                    temperature: tt,
                    enthalpy: delta_h,
                },
            ],
        );
        iso.is_phase_change = true;
        iso
    } else {
        Stream::linear(id, name, ts, tt, delta_h)
    };
    s.h = h;
    s.dt_shift = dt_contrib;
    s.cost = CostCorrelation::default();
    Ok(s)
}

fn parse_utility_from_json(id: usize, v: &Value) -> Result<Utility, String> {
    let name = v
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Утилита")
        .to_string();
    let kind_str = v
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Для утилиты «{name}» укажите kind: 'Hot' или 'Cold'"))?;
    let ts = v
        .get("t_supply")
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("Для утилиты «{name}» не указана t_supply"))?;
    let tt = v
        .get("t_target")
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("Для утилиты «{name}» не указана t_target"))?;
    let h = v
        .get("h")
        .and_then(Value::as_f64)
        .filter(|&x| x > EPS)
        .unwrap_or(2.0);
    let is_hot = kind_str.eq_ignore_ascii_case("hot");
    let cost = v
        .get("unit_cost")
        .and_then(Value::as_f64)
        .unwrap_or(if is_hot { 80.0 } else { 15.0 });

    Ok(if is_hot {
        Utility::hot(id, name, ts, tt, h, cost)
    } else {
        Utility::cold(id, name, ts, tt, h, cost)
    })
}

fn parse_side(args: &Value, prefix: &str) -> Result<ExchangerSide, String> {
    let kind = args
        .get(format!("{prefix}_kind"))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Не указан {prefix}_kind ('stream' или 'utility')"))?;
    let id = args
        .get(format!("{prefix}_id"))
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("Не указан {prefix}_id"))? as usize;
    match kind {
        "stream" => {
            let branch = args
                .get(format!("{prefix}_branch"))
                .and_then(Value::as_u64)
                .map(|b| b as usize);
            Ok(ExchangerSide::ProcessStream {
                stream_id: id,
                branch,
            })
        }
        "utility" => Ok(ExchangerSide::Utility { utility_id: id }),
        other => Err(format!("Некорректный {prefix}_kind: «{other}»")),
    }
}

fn place_exchanger_on_hen(
    hen: &mut HeatExchangerNetwork,
    args: &Value,
    util_pinches: &[f64],
) -> Result<usize, String> {
    let hot = parse_side(args, "hot")?;
    let cold = parse_side(args, "cold")?;
    let default_name = match (hot, cold) {
        (ExchangerSide::Utility { .. }, _) => format!("H{}", hen.exchangers.len() + 1),
        (_, ExchangerSide::Utility { .. }) => format!("C{}", hen.exchangers.len() + 1),
        _ => format!("E{}", hen.exchangers.len() + 1),
    };
    let name = args
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or(default_name);
    let shells = args.get("shells").and_then(Value::as_u64).unwrap_or(0) as u32;
    let mode = args
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("FromInlets");

    let new_id = match mode {
        "Explicit" => {
            let q = args
                .get("duty")
                .or_else(|| args.get("spec_value"))
                .and_then(Value::as_f64)
                .ok_or("Для режима Explicit укажите duty (кВт)")?;
            let thi = args
                .get("t_hot_in")
                .and_then(Value::as_f64)
                .ok_or("Для Explicit укажите t_hot_in")?;
            let tho = args
                .get("t_hot_out")
                .and_then(Value::as_f64)
                .ok_or("Для Explicit укажите t_hot_out")?;
            let tci = args
                .get("t_cold_in")
                .and_then(Value::as_f64)
                .ok_or("Для Explicit укажите t_cold_in")?;
            let tco = args
                .get("t_cold_out")
                .and_then(Value::as_f64)
                .ok_or("Для Explicit укажите t_cold_out")?;
            hen.add_exchanger_explicit(name, hot, cold, q, thi, tho, tci, tco, shells)?
        }
        "Parametric" => {
            let ep = |k: &str| -> TempEndpointSpec {
                match args.get(k).and_then(Value::as_f64) {
                    Some(v) => TempEndpointSpec::UserValue(v),
                    None => TempEndpointSpec::Calculated,
                }
            };
            let duty = args.get("duty").or_else(|| args.get("spec_value")).and_then(Value::as_f64);
            let spec_mode = if duty.is_some() {
                ExchangerSpecMode::UserEnthalpy
            } else {
                ExchangerSpecMode::UserTemperatures
            };
            let spec = ParametricExchangerSpec {
                mode: spec_mode,
                user_duty: duty.unwrap_or(0.0),
                t_hot_in: ep("t_hot_in"),
                t_hot_out: ep("t_hot_out"),
                t_cold_in: ep("t_cold_in"),
                t_cold_out: ep("t_cold_out"),
            };
            let (id, _issues) = hen.add_parametric_exchanger(name, hot, cold, spec, shells, util_pinches)?;
            id
        }
        _ => {
            let spec_kind = args
                .get("spec_kind")
                .and_then(Value::as_str)
                .unwrap_or("TickOff");
            let spec = match spec_kind {
                "Duty" => {
                    let q = args
                        .get("spec_value")
                        .or_else(|| args.get("duty"))
                        .and_then(Value::as_f64)
                        .ok_or("Для spec_kind='Duty' укажите spec_value (кВт)")?;
                    ExchangerSpec::Duty(q)
                }
                "HotOutletTemp" => {
                    let t = args
                        .get("spec_value")
                        .or_else(|| args.get("t_hot_out"))
                        .and_then(Value::as_f64)
                        .ok_or("Для spec_kind='HotOutletTemp' укажите spec_value")?;
                    ExchangerSpec::HotOutletTemp(t)
                }
                "ColdOutletTemp" => {
                    let t = args
                        .get("spec_value")
                        .or_else(|| args.get("t_cold_out"))
                        .and_then(Value::as_f64)
                        .ok_or("Для spec_kind='ColdOutletTemp' укажите spec_value")?;
                    ExchangerSpec::ColdOutletTemp(t)
                }
                _ => ExchangerSpec::TickOff,
            };
            let th_anchor = args.get("t_hot_anchor").and_then(Value::as_f64);
            let tc_anchor = args.get("t_cold_anchor").and_then(Value::as_f64);

            let id = match mode {
                "AbovePinch" => {
                    hen.place_above_pinch(name, hot, cold, th_anchor, tc_anchor, spec)?
                }
                "BelowPinch" => {
                    hen.place_below_pinch(name, hot, cold, th_anchor, tc_anchor, spec)?
                }
                _ => hen.place_from_inlets(name, hot, cold, th_anchor, tc_anchor, spec)?,
            };
            if shells > 0
                && let Some(hx) = hen.exchangers.iter_mut().find(|e| e.id == id)
            {
                hx.shells = shells;
            }
            id
        }
    };

    let _ = hen.solve_network(util_pinches);
    Ok(new_id)
}

fn format_side(side: ExchangerSide) -> String {
    match side {
        ExchangerSide::ProcessStream {
            stream_id,
            branch: Some(b),
        } => format!("S{stream_id}[ветвь {}]", b + 1),
        ExchangerSide::ProcessStream {
            stream_id,
            branch: None,
        } => format!("S{stream_id}"),
        ExchangerSide::Utility { utility_id } => format!("U{utility_id}"),
    }
}

fn round2(v: f64) -> f64 {
    if v.is_finite() {
        (v * 100.0).round() / 100.0
    } else {
        0.0
    }
}

fn round3(v: f64) -> f64 {
    if v.is_finite() {
        (v * 1000.0).round() / 1000.0
    } else {
        0.0
    }
}

fn round4(v: f64) -> f64 {
    if v.is_finite() {
        (v * 10000.0).round() / 10000.0
    } else {
        0.0
    }
}

/// Ensures `HashMap` import stays used even if future refactors change `design_ua_map`.
#[allow(dead_code)]
fn _keep_hashmap_type(_: &HashMap<usize, f64>) {}
