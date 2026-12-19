//! Parametric Sensitivity Analysis (HINT Dialog 250 / `CEscenario` target + fixed-`UA` network modes)
//! and Process Modification Advisor (`Plus / Minus Principle`, Smith 2000 § 6.1).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::document::AnalysisSettings;
use crate::hen::HeatExchangerNetwork;
use crate::model::{Stream, StreamKind};
use crate::pinch::PinchResult;
use crate::targeting::{evaluate_targets_with_settings, CostModel};

const EPS: f64 = 1e-6;

/// Parameter varied during target-level parametric sensitivity analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SensitivityParameter {
    StreamSupplyTemp { stream_id: usize },
    StreamMcp { stream_id: usize },
    DtMin,
}

/// Sweep value generator matching HINT 2.2 `CEscenario` (`Range 2..150` or explicit value table).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SweepValues {
    Range {
        min: f64,
        max: f64,
        num_points: usize,
    },
    Table(Vec<f64>),
}

impl SweepValues {
    pub fn expand(&self) -> Result<Vec<f64>, String> {
        match self {
            SweepValues::Range {
                min,
                max,
                num_points,
            } => {
                if !min.is_finite() || !max.is_finite() || *max <= *min {
                    return Err(
                        "Верхняя граница интервала должна быть строго больше нижней".to_string()
                    );
                }
                let n = (*num_points).clamp(2, 150);
                let mut out = Vec::with_capacity(n);
                for i in 0..n {
                    let frac = i as f64 / (n - 1) as f64;
                    out.push(*min + frac * (*max - *min));
                }
                Ok(out)
            }
            SweepValues::Table(vals) => {
                let clean: Vec<f64> = vals.iter().copied().filter(|v| v.is_finite()).take(150).collect();
                if clean.is_empty() {
                    return Err("Таблица значений для анализа чувствительности пуста".to_string());
                }
                Ok(clean)
            }
        }
    }
}

/// Parameter varied during fixed-`UA` network sensitivity analysis (HINT `CEscenario`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetworkSensitivityParameter {
    StreamSupplyTemp { stream_id: usize },
    StreamMcp { stream_id: usize },
    DtMin,
    /// Paired `T/T %/%` mode: shifts both stream supply temperatures simultaneously by `pct%`.
    TempTempPct { stream_id_1: usize, stream_id_2: usize },
    /// Paired `T/mcp %/%` mode: shifts stream 1 supply temp and stream 2 `m·cp` simultaneously by `pct%`.
    TempMcpPct { temp_stream_id: usize, mcp_stream_id: usize },
}

/// Snapshot of a single heat exchanger at one network sensitivity sweep point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetworkSensitivityExchangerSnapshot {
    pub exchanger_id: usize,
    pub name: String,
    pub duty: f64,
    pub t_hot_in: f64,
    pub t_hot_out: f64,
    pub t_cold_in: f64,
    pub t_cold_out: f64,
    pub min_approach: f64,
}

/// One evaluated point of a fixed-`UA` network sensitivity sweep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetworkSensitivityPoint {
    pub param_value: f64,
    pub q_hot_target: f64,
    pub q_cold_target: f64,
    pub q_hot_network: f64,
    pub q_cold_network: f64,
    pub q_recuperated: f64,
    pub min_approach_k: f64,
    pub has_crossover: bool,
    pub converged: bool,
    pub total_annual_cost: f64,
    pub exchangers: Vec<NetworkSensitivityExchangerSnapshot>,
}

/// Complete fixed-`UA` network sensitivity sweep result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetworkSensitivityResult {
    pub parameter: NetworkSensitivityParameter,
    pub label: String,
    pub x_unit: String,
    pub base_value: f64,
    pub calc_sequence: Vec<usize>,
    pub points: Vec<NetworkSensitivityPoint>,
    pub elasticity_qh_net: f64,
    pub elasticity_qc_net: f64,
    pub elasticity_q_recup: f64,
    pub elasticity_tac: f64,
}

/// One evaluated point of a parametric sensitivity sweep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensitivityPoint {
    pub param_value: f64,
    pub q_hot_min: f64,
    pub q_cold_min: f64,
    pub t_pinch_hot: Option<f64>,
    pub area_min: f64,
    pub operating_cost: f64,
    pub capital_cost_annual: f64,
    pub total_annual_cost: f64,
}

/// Complete sensitivity sweep result with normalized local elasticities (`% / %`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensitivityResult {
    pub parameter: SensitivityParameter,
    pub label: String,
    pub base_value: f64,
    pub points: Vec<SensitivityPoint>,
    /// Relative sensitivity `(ΔQ_H / Q_H) / (Δp / p)` across the sweep.
    pub elasticity_qh: f64,
    /// Relative sensitivity `(ΔQ_C / Q_C) / (Δp / p)` across the sweep.
    pub elasticity_qc: f64,
    /// Relative sensitivity `(ΔTAC / TAC) / (Δp / p)` across the sweep.
    pub elasticity_tac: f64,
}

/// Process modification suggestion for one stream according to the Plus/Minus Principle (`Smith 2000, § 6.1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlusMinusHint {
    pub stream_id: usize,
    pub stream_name: String,
    pub kind: StreamKind,
    /// Position relative to pinch: `"Выше пинча"`, `"Ниже пинча"`, `"Пересекает пинч"`.
    pub region: String,
    /// Recommended load direction (`"+ΔH"` or `"-ΔH"`) and temperature shift (`ПГПГ`/`ПХПХ`).
    pub action: String,
    pub effect: String,
}

fn set_stream_supply_temp(s: &mut Stream, new_ts: f64) {
    if s.points.len() < 2 || s.is_phase_change {
        return;
    }
    let old_ts = s.points[0].temperature;
    let t1 = s.points[1].temperature;
    let dt0 = t1 - old_ts;
    if dt0.abs() < EPS {
        return;
    }
    let slope = (s.points[1].enthalpy - s.points[0].enthalpy) / dt0;
    s.points[0].temperature = new_ts;
    let shift_h = slope * (new_ts - old_ts);
    for pt in s.points.iter_mut().skip(1) {
        pt.enthalpy -= shift_h;
    }
}

fn scale_stream_mcp(s: &mut Stream, ratio: f64) {
    if s.points.len() < 2 || s.is_phase_change {
        return;
    }
    let r = ratio.max(1e-4);
    for pt in &mut s.points {
        pt.enthalpy *= r;
    }
}

fn mutate_stream_for_sensitivity(
    streams: &[Stream],
    param: SensitivityParameter,
    val: f64,
) -> Vec<Stream> {
    let mut cloned = streams.to_vec();
    match param {
        SensitivityParameter::DtMin => {}
        SensitivityParameter::StreamSupplyTemp { stream_id } => {
            if let Some(s) = cloned.iter_mut().find(|s| s.id == stream_id) {
                set_stream_supply_temp(s, val);
            }
        }
        SensitivityParameter::StreamMcp { stream_id } => {
            if let Some(s) = cloned.iter_mut().find(|s| s.id == stream_id)
                && !s.is_phase_change
            {
                let old_mcp = s.mcp().unwrap_or(1.0).max(EPS);
                scale_stream_mcp(s, val.max(1e-4) / old_mcp);
            }
        }
    }
    cloned
}

fn mutate_streams_for_network_sensitivity(
    streams: &[Stream],
    param: NetworkSensitivityParameter,
    val: f64,
) -> Vec<Stream> {
    let mut cloned = streams.to_vec();
    match param {
        NetworkSensitivityParameter::DtMin => {}
        NetworkSensitivityParameter::StreamSupplyTemp { stream_id } => {
            if let Some(s) = cloned.iter_mut().find(|s| s.id == stream_id) {
                set_stream_supply_temp(s, val);
            }
        }
        NetworkSensitivityParameter::StreamMcp { stream_id } => {
            if let Some(s) = cloned.iter_mut().find(|s| s.id == stream_id)
                && !s.is_phase_change
            {
                let old_mcp = s.mcp().unwrap_or(1.0).max(EPS);
                scale_stream_mcp(s, val.max(1e-4) / old_mcp);
            }
        }
        NetworkSensitivityParameter::TempTempPct {
            stream_id_1,
            stream_id_2,
        } => {
            // `val` is percentage delta (e.g. -10..+10 %): scales both supply temperatures by (1 + val/100).
            let factor = 1.0 + val / 100.0;
            for sid in [stream_id_1, stream_id_2] {
                if let Some(s) = cloned.iter_mut().find(|s| s.id == sid) {
                    let base_ts = s.t_supply();
                    let new_ts = if base_ts.abs() > 1.0 {
                        base_ts * factor
                    } else {
                        base_ts + val
                    };
                    set_stream_supply_temp(s, new_ts);
                }
            }
        }
        NetworkSensitivityParameter::TempMcpPct {
            temp_stream_id,
            mcp_stream_id,
        } => {
            // `val` is percentage delta: scales temp_stream_id's T_s and mcp_stream_id's m·cp by (1 + val/100).
            let factor = (1.0 + val / 100.0).max(1e-3);
            if let Some(s) = cloned.iter_mut().find(|s| s.id == temp_stream_id) {
                let base_ts = s.t_supply();
                let new_ts = if base_ts.abs() > 1.0 {
                    base_ts * factor
                } else {
                    base_ts + val
                };
                set_stream_supply_temp(s, new_ts);
            }
            if let Some(s) = cloned.iter_mut().find(|s| s.id == mcp_stream_id) {
                scale_stream_mcp(s, factor);
            }
        }
    }
    cloned
}

/// Runs a target-level parametric sensitivity sweep (`2..=150` uniform points, HINT Dialog 250).
#[allow(clippy::too_many_arguments)]
pub fn run_sensitivity(
    streams: &[Stream],
    dt_min: f64,
    cost: &CostModel,
    settings: &AnalysisSettings,
    parameter: SensitivityParameter,
    min_val: f64,
    max_val: f64,
    num_points: usize,
) -> Result<SensitivityResult, String> {
    run_sensitivity_with_sweep(
        streams,
        dt_min,
        cost,
        settings,
        parameter,
        &SweepValues::Range {
            min: min_val,
            max: max_val,
            num_points,
        },
    )
}

/// Runs a target-level parametric sensitivity sweep over either a uniform range (`2..=150`)
/// or an explicit user table of values (`SweepValues::Table`).
pub fn run_sensitivity_with_sweep(
    streams: &[Stream],
    dt_min: f64,
    cost: &CostModel,
    settings: &AnalysisSettings,
    parameter: SensitivityParameter,
    sweep: &SweepValues,
) -> Result<SensitivityResult, String> {
    let values = sweep.expand()?;

    let (label, base_value) = match parameter {
        SensitivityParameter::DtMin => ("ΔT_min (K)".to_string(), dt_min),
        SensitivityParameter::StreamSupplyTemp { stream_id } => {
            let s = streams
                .iter()
                .find(|s| s.id == stream_id)
                .ok_or_else(|| format!("Поток {stream_id} не найден"))?;
            (format!("Поток {} ({}) — T_s", s.id, s.name), s.t_supply())
        }
        SensitivityParameter::StreamMcp { stream_id } => {
            let s = streams
                .iter()
                .find(|s| s.id == stream_id)
                .ok_or_else(|| format!("Поток {stream_id} не найден"))?;
            let mcp = s.mcp().ok_or_else(|| {
                format!(
                    "Поток {} изотермический (CP = ∞) — варьирование m·cp недоступно",
                    s.id
                )
            })?;
            (format!("Поток {} ({}) — m·cp", s.id, s.name), mcp)
        }
    };

    let mut points = Vec::with_capacity(values.len());
    for v in values {
        let (eff_streams, eff_dt) = match parameter {
            SensitivityParameter::DtMin => (streams.to_vec(), v.max(0.5)),
            _ => (mutate_stream_for_sensitivity(streams, parameter, v), dt_min),
        };
        let t = evaluate_targets_with_settings(&eff_streams, eff_dt, cost, settings);
        points.push(SensitivityPoint {
            param_value: v,
            q_hot_min: t.q_hot_min,
            q_cold_min: t.q_cold_min,
            t_pinch_hot: t.t_pinch_hot,
            area_min: if settings.use_1_2_shells {
                t.area_1_2
            } else {
                t.area_min
            },
            operating_cost: t.operating_cost,
            capital_cost_annual: t.capital_cost_annual,
            total_annual_cost: t.total_annual_cost,
        });
    }

    let first = points.first().unwrap();
    let last = points.last().unwrap();
    let dp_rel = if base_value.abs() > EPS {
        (last.param_value - first.param_value) / base_value
    } else {
        1.0
    };
    let rel_elast = |y0: f64, y1: f64| -> f64 {
        let y_mid = 0.5 * (y0 + y1);
        if y_mid.abs() > EPS && dp_rel.abs() > EPS {
            ((y1 - y0) / y_mid) / dp_rel
        } else {
            0.0
        }
    };

    Ok(SensitivityResult {
        parameter,
        label,
        base_value,
        elasticity_qh: rel_elast(first.q_hot_min, last.q_hot_min),
        elasticity_qc: rel_elast(first.q_cold_min, last.q_cold_min),
        elasticity_tac: rel_elast(first.total_annual_cost, last.total_annual_cost),
        points,
    })
}

/// Runs a **fixed-`UA` network sensitivity sweep** (HINT 2.2 `CEscenario` + `FUN_004265d0`):
/// freezes each exchanger's design `UA` (or applies `ua_overrides`), perturbs the chosen parameter
/// over a range (`2..=150`) or explicit table (including `T/T %/%` and `T/mcp %/%`), and rates
/// the entire network at every operating point.
#[allow(clippy::too_many_arguments)]
pub fn run_network_sensitivity(
    hen: &HeatExchangerNetwork,
    cost: &CostModel,
    settings: &AnalysisSettings,
    extra_pinches_shifted: &[f64],
    parameter: NetworkSensitivityParameter,
    sweep: &SweepValues,
    ua_overrides: &HashMap<usize, f64>,
    calc_sequence: Option<&[usize]>,
) -> Result<NetworkSensitivityResult, String> {
    if hen.exchangers.is_empty() {
        return Err(
            "В сети нет установленных теплообменников для поверочной симуляции при фикс. UA"
                .to_string(),
        );
    }
    let values = sweep.expand()?;

    // Freeze baseline design UA map BEFORE perturbing stream conditions
    let mut frozen_ua = hen.design_ua_map();
    for (&k, &v) in ua_overrides {
        frozen_ua.insert(k, v);
    }

    let (label, x_unit, base_value, is_pct_mode) = match parameter {
        NetworkSensitivityParameter::DtMin => {
            ("ΔT_min (K)".to_string(), "K".to_string(), hen.dt_min, false)
        }
        NetworkSensitivityParameter::StreamSupplyTemp { stream_id } => {
            let s = hen
                .find_stream(stream_id)
                .ok_or_else(|| format!("Поток {stream_id} не найден"))?;
            (
                format!("Поток S{} ({}) — T_s", s.id, s.name),
                "°C".to_string(),
                s.t_supply(),
                false,
            )
        }
        NetworkSensitivityParameter::StreamMcp { stream_id } => {
            let s = hen
                .find_stream(stream_id)
                .ok_or_else(|| format!("Поток {stream_id} не найден"))?;
            let mcp = s.mcp().ok_or_else(|| {
                format!(
                    "Поток S{} изотермический (CP = ∞) — варьирование m·cp недоступно",
                    s.id
                )
            })?;
            (
                format!("Поток S{} ({}) — m·cp", s.id, s.name),
                "кВт/K".to_string(),
                mcp,
                false,
            )
        }
        NetworkSensitivityParameter::TempTempPct {
            stream_id_1,
            stream_id_2,
        } => {
            let s1 = hen
                .find_stream(stream_id_1)
                .ok_or_else(|| format!("Поток {stream_id_1} не найден"))?;
            let s2 = hen
                .find_stream(stream_id_2)
                .ok_or_else(|| format!("Поток {stream_id_2} не найден"))?;
            (
                format!("T/T %/%: S{} ({}) и S{} ({})", s1.id, s1.name, s2.id, s2.name),
                "%".to_string(),
                0.0,
                true,
            )
        }
        NetworkSensitivityParameter::TempMcpPct {
            temp_stream_id,
            mcp_stream_id,
        } => {
            let s1 = hen
                .find_stream(temp_stream_id)
                .ok_or_else(|| format!("Поток {temp_stream_id} не найден"))?;
            let s2 = hen
                .find_stream(mcp_stream_id)
                .ok_or_else(|| format!("Поток {mcp_stream_id} не найден"))?;
            (
                format!(
                    "T/mcp %/%: T_s(S{}) и m·cp(S{})",
                    s1.id, s2.id
                ),
                "%".to_string(),
                0.0,
                true,
            )
        }
    };

    let mut points = Vec::with_capacity(values.len());
    let mut resolved_seq = Vec::new();

    for v in values {
        let mut pert_hen = hen.clone();
        match parameter {
            NetworkSensitivityParameter::DtMin => {
                pert_hen.dt_min = v.max(0.5);
            }
            _ => {
                pert_hen.streams = mutate_streams_for_network_sensitivity(&hen.streams, parameter, v);
            }
        }
        let target = evaluate_targets_with_settings(&pert_hen.streams, pert_hen.dt_min, cost, settings);
        let (_sim_hen, sim) = pert_hen.simulate_fixed_ua(
            cost,
            settings.annualization_mode,
            extra_pinches_shifted,
            &frozen_ua,
            calc_sequence,
        )?;
        if resolved_seq.is_empty() {
            resolved_seq = sim.calc_sequence.clone();
        }
        let exchangers = sim
            .exchangers
            .iter()
            .map(|e| NetworkSensitivityExchangerSnapshot {
                exchanger_id: e.id,
                name: e.name.clone(),
                duty: e.duty,
                t_hot_in: e.t_hot_in,
                t_hot_out: e.t_hot_out,
                t_cold_in: e.t_cold_in,
                t_cold_out: e.t_cold_out,
                min_approach: e.min_approach,
            })
            .collect();

        points.push(NetworkSensitivityPoint {
            param_value: v,
            q_hot_target: target.q_hot_min,
            q_cold_target: target.q_cold_min,
            q_hot_network: sim.total_hot_utility,
            q_cold_network: sim.total_cold_utility,
            q_recuperated: sim.total_recuperated_duty,
            min_approach_k: sim.min_approach_k,
            has_crossover: sim.has_crossover,
            converged: sim.converged,
            total_annual_cost: sim.evaluation.total_annual_cost,
            exchangers,
        });
    }

    let first = points.first().unwrap();
    let last = points.last().unwrap();
    let dp_rel = if is_pct_mode {
        (last.param_value - first.param_value) / 100.0
    } else if base_value.abs() > EPS {
        (last.param_value - first.param_value) / base_value
    } else {
        1.0
    };
    let rel_elast = |y0: f64, y1: f64| -> f64 {
        let y_mid = 0.5 * (y0 + y1);
        if y_mid.abs() > EPS && dp_rel.abs() > EPS {
            ((y1 - y0) / y_mid) / dp_rel
        } else {
            0.0
        }
    };

    Ok(NetworkSensitivityResult {
        parameter,
        label,
        x_unit,
        base_value,
        calc_sequence: resolved_seq,
        elasticity_qh_net: rel_elast(first.q_hot_network, last.q_hot_network),
        elasticity_qc_net: rel_elast(first.q_cold_network, last.q_cold_network),
        elasticity_q_recup: rel_elast(first.q_recuperated, last.q_recuperated),
        elasticity_tac: rel_elast(first.total_annual_cost, last.total_annual_cost),
        points,
    })
}

/// Evaluates the Plus/Minus Process Modification Principle (`Smith 2000, § 6.1, pp. 232–236`)
/// for every process stream relative to the primary Pinch.
pub fn analyze_plus_minus(streams: &[Stream], pinch: &PinchResult) -> Vec<PlusMinusHint> {
    let (Some(tp_h), Some(tp_c)) = (pinch.t_pinch_hot(), pinch.t_pinch_cold()) else {
        return Vec::new();
    };

    let mut hints = Vec::new();
    for s in streams {
        if s.duty() <= EPS {
            continue;
        }
        let t_max = s.t_supply().max(s.t_target());
        let t_min = s.t_supply().min(s.t_target());

        let (region, action, effect) = match s.kind() {
            StreamKind::Hot => {
                if t_min >= tp_h - EPS {
                    (
                        "Выше пинча",
                        "+ΔH (увеличить нагрузку) / ПГПГ (повысить T)",
                        "Снижает Q_H,min; повышение T уменьшает площадь ТОС.",
                    )
                } else if t_max <= tp_h + EPS {
                    (
                        "Ниже пинча",
                        "-ΔH (уменьшить) или сдвинуть выше T_pinch",
                        "Снижает Q_C,min; перенос выше пинча снижает ОДНОВРЕМЕННО Q_H,min и Q_C,min!",
                    )
                } else {
                    (
                        "Пересекает пинч",
                        "ПГПГ: поднять T_s / сместить нагрузку выше пинча",
                        "Увеличивает долю тепла выше пинча → снижает обе утилиты.",
                    )
                }
            }
            StreamKind::Cold => {
                if t_min >= tp_c - EPS {
                    (
                        "Выше пинча",
                        "-ΔH (уменьшить) или сдвинуть ниже T_pinch (ПХПХ)",
                        "Снижает Q_H,min; перенос ниже пинча (напр., снижение давления испарения) снижает ОДНОВРЕМЕННО Q_H,min и Q_C,min!",
                    )
                } else if t_max <= tp_c + EPS {
                    (
                        "Ниже пинча",
                        "+ΔH (увеличить нагрузку) / ПХПХ (понизить T)",
                        "Снижает Q_C,min; понижение T увеличивает движущую силу ΔT.",
                    )
                } else {
                    (
                        "Пересекает пинч",
                        "ПХПХ: понизить T_t / сместить нагрузку ниже пинча",
                        "Увеличивает поглощение тепла ниже пинча → снижает обе утилиты.",
                    )
                }
            }
        };

        hints.push(PlusMinusHint {
            stream_id: s.id,
            stream_name: s.name.clone(),
            kind: s.kind(),
            region: region.to_string(),
            action: action.to_string(),
            effect: effect.to_string(),
        });
    }
    hints
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hen::{ExchangerSide, Utility};

    #[test]
    fn network_sensitivity_supports_range_table_paired_modes_and_custom_sequence() {
        let streams = vec![
            Stream::linear(1, "H1", 200.0, 80.0, -240.0), // CP=2
            Stream::linear(2, "C1", 60.0, 180.0, 240.0),  // CP=2
        ];
        let mut hen = HeatExchangerNetwork::new(streams, 10.0);
        let steam = 1usize;
        let cw = 2usize;
        hen.add_utility(Utility::hot(steam, "Steam", 230.0, 230.0, 5.0, 90.0));
        hen.add_utility(Utility::cold(cw, "CW", 20.0, 30.0, 2.0, 10.0));
        // E1: H1 (200->100, 200 kW) x C1 (60->160, 200 kW) -> dT = 40 K everywhere, UA = 5.0 kW/K
        let e1 = hen
            .add_exchanger_explicit(
                "E1",
                ExchangerSide::ProcessStream { stream_id: 1, branch: None },
                ExchangerSide::ProcessStream { stream_id: 2, branch: None },
                200.0, 200.0, 100.0, 60.0, 160.0, 0,
            )
            .unwrap();
        // Heater: Steam (230) x C1 (160->180, 40 kW)
        let e2 = hen
            .add_exchanger_explicit(
                "H-1",
                ExchangerSide::Utility { utility_id: steam },
                ExchangerSide::ProcessStream { stream_id: 2, branch: None },
                40.0, 230.0, 230.0, 160.0, 180.0, 0,
            )
            .unwrap();
        // Cooler: H1 (100->80, 40 kW) x CW (20->30)
        let e3 = hen
            .add_exchanger_explicit(
                "C-1",
                ExchangerSide::ProcessStream { stream_id: 1, branch: None },
                ExchangerSide::Utility { utility_id: cw },
                40.0, 100.0, 80.0, 20.0, 30.0, 0,
            )
            .unwrap();

        let cm = CostModel::default();
        let settings = AnalysisSettings::default();

        // 1. Range sweep of H1 supply temp from 180 to 220 (5 points)
        let res = run_network_sensitivity(
            &hen,
            &cm,
            &settings,
            &[],
            NetworkSensitivityParameter::StreamSupplyTemp { stream_id: 1 },
            &SweepValues::Range { min: 180.0, max: 220.0, num_points: 5 },
            &HashMap::new(),
            Some(&[e1, e2, e3]),
        )
        .unwrap();
        assert_eq!(res.points.len(), 5);
        assert_eq!(res.calc_sequence, vec![e1, e2, e3]);
        // At base point (index 2, T_s = 200), network reproduces exact design 200 / 40 / 40 kW!
        let mid = &res.points[2];
        assert!((mid.param_value - 200.0).abs() < 1e-6);
        assert!((mid.q_recuperated - 200.0).abs() < 1e-2);
        assert!((mid.q_hot_network - 40.0).abs() < 1e-2);
        assert!((mid.q_cold_network - 40.0).abs() < 1e-2);
        // Raising H1 T_s from 180 -> 220 raises recuperated duty and reduces hot utility duty!
        assert!(res.points[4].q_recuperated > res.points[0].q_recuperated);
        assert!(res.points[4].q_hot_network < res.points[0].q_hot_network);

        // 2. Custom Table + paired T/mcp %/% mode
        let res_pair = run_network_sensitivity(
            &hen,
            &cm,
            &settings,
            &[],
            NetworkSensitivityParameter::TempMcpPct {
                temp_stream_id: 1,
                mcp_stream_id: 2,
            },
            &SweepValues::Table(vec![-10.0, 0.0, 10.0]),
            &HashMap::new(),
            None,
        )
        .unwrap();
        assert_eq!(res_pair.points.len(), 3);
        assert_eq!(res_pair.x_unit, "%");
        assert!((res_pair.points[1].q_recuperated - 200.0).abs() < 1e-2);

        // 3. Paired T/T %/% mode
        let res_tt = run_network_sensitivity(
            &hen,
            &cm,
            &settings,
            &[],
            NetworkSensitivityParameter::TempTempPct {
                stream_id_1: 1,
                stream_id_2: 2,
            },
            &SweepValues::Table(vec![-5.0, 0.0, 5.0]),
            &HashMap::new(),
            None,
        )
        .unwrap();
        assert_eq!(res_tt.points.len(), 3);
        assert!(res_tt.points.iter().all(|p| p.converged));
    }
}
