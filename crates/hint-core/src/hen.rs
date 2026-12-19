//! Heat Exchanger Network (HEN) synthesis, validation, and Remaining Problem Analysis.
//!
//! Mirrors HINT 2.2 rules for placing recuperative exchangers, heaters (hot utilities),
//! coolers (cold utilities), and stream splits:
//! - Second Law (`ΔT > 0`) & `ΔT_min` checks
//! - Stream duty balance & over-assignment checks
//! - Three Golden Rules of Pinch Design (cross-pinch transfer, CU above pinch, HU below pinch)
//! - Per-exchanger `U`, `ΔT_LM`, `F_T` (multi-shell 1-2), Area, CAPEX & OPEX
//! - Remaining Problem Analysis (energy & area penalty of partial networks)

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::cost_catalog::{estimate_cost_correlation_by_spec, CostCorrelationSpec};
use crate::document::AnnualizationMode;
use crate::model::{CostCorrelation, Stream, StreamKind, TempEnthalpyPoint};
use crate::pinch::{analyze_pinch, PinchResult};
use crate::targeting::{compute_area_target, lmtd, CostModel};

const EPS: f64 = 1e-6;

/// Whether a utility supplies heat (`Hot`, e.g. steam/furnace) or removes heat (`Cold`, e.g. cooling water).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UtilityKind {
    Hot,
    Cold,
}

/// External heating or cooling utility.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Utility {
    pub id: usize,
    pub name: String,
    pub kind: UtilityKind,
    pub t_supply: f64,
    pub t_target: f64,
    /// Film heat-transfer coefficient `h` (kW / (m²·K)).
    pub h: f64,
    /// Unit operating cost ($ / (kW·yr)).
    pub unit_cost: f64,
    /// Capital cost correlation for exchangers using this utility.
    pub cost: CostCorrelation,
}

impl Utility {
    pub fn hot(
        id: usize,
        name: impl Into<String>,
        t_supply: f64,
        t_target: f64,
        h: f64,
        unit_cost: f64,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            kind: UtilityKind::Hot,
            t_supply,
            t_target,
            h,
            unit_cost,
            cost: CostCorrelation::default(),
        }
    }

    pub fn cold(
        id: usize,
        name: impl Into<String>,
        t_supply: f64,
        t_target: f64,
        h: f64,
        unit_cost: f64,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            kind: UtilityKind::Cold,
            t_supply,
            t_target,
            h,
            unit_cost,
            cost: CostCorrelation::default(),
        }
    }
}

/// Ranged parallel split of a process stream matching HINT 2.2 `CCorrienteBifurcada` (`Dialogs 151/152`).
///
/// Splits a stream over `[t_from .. t_to_branches[i]]` into `fractions.len()` (>= 2) parallel branches
/// with independent branch target temperatures, enthalpy-balanced mixing temperature `t_mix`,
/// upstream `[T_supply .. t_from]` and downstream `[t_mix .. T_target]` unsplit main-line segments,
/// and optional isothermal (phase-change) enthalpy splitting (`Dialog 152`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamSplit {
    pub stream_id: usize,
    /// Split fractions for each branch (`0..fractions.len()`), each > 0 and summing to 1.0.
    pub fractions: Vec<f64>,
    /// Start temperature `T_from` where the stream bifurcates (`None` => full-stream split from `T_supply`).
    #[serde(default)]
    pub t_from: Option<f64>,
    /// Independent target temperatures `T_to,i` per branch (`empty` => full-stream split to `T_target`).
    #[serde(default)]
    pub t_to_branches: Vec<f64>,
    /// Enthalpy-balanced mixing temperature `T_mix` where branches rejoin (`FUN_0041dd50` / `FUN_0043d790`).
    #[serde(default)]
    pub t_mix: Option<f64>,
    /// `true` for isothermal phase-change enthalpy split (`HINT Dialog 152`).
    #[serde(default)]
    pub is_isothermal: bool,
    /// Optional parent branch index for nested split tracking.
    #[serde(default)]
    pub parent_branch: Option<usize>,
}

impl StreamSplit {
    /// Creates a full-stream parallel split (backward-compatible default).
    pub fn new(stream_id: usize, fractions: Vec<f64>) -> Result<Self, String> {
        if fractions.len() < 2 {
            return Err("Расщепление потока требует минимум 2 ветви".to_string());
        }
        if fractions.iter().any(|&f| f <= EPS) {
            return Err("Все доли ветвей расщепления должны быть строго положительными".to_string());
        }
        let sum: f64 = fractions.iter().sum();
        if (sum - 1.0).abs() > 1e-4 {
            return Err(format!(
                "Сумма долей ветвей расщепления должна равняться 1.0 (получено {sum:.6})"
            ));
        }
        Ok(Self {
            stream_id,
            fractions,
            t_from: None,
            t_to_branches: Vec::new(),
            t_mix: None,
            is_isothermal: false,
            parent_branch: None,
        })
    }

    /// Creates a HINT 2.2 `Dialog 151` ranged split with `t_from`, independent branch end temperatures `t_to_branches`,
    /// and exact enthalpy-balanced `t_mix`.
    pub fn ranged(
        stream: &Stream,
        fractions: Vec<f64>,
        t_from: f64,
        t_to_branches: Vec<f64>,
    ) -> Result<Self, String> {
        if stream.is_phase_change || (stream.t_supply() - stream.t_target()).abs() < 1e-3 {
            return Self::isothermal(stream, fractions);
        }
        let mut sp = Self::new(stream.id, fractions)?;
        if t_to_branches.len() != sp.fractions.len() {
            return Err(format!(
                "Ожидалось {} конечных температур ветвей, получено {}",
                sp.fractions.len(),
                t_to_branches.len()
            ));
        }
        let s_lo = stream.t_supply().min(stream.t_target());
        let s_hi = stream.t_supply().max(stream.t_target());
        if t_from < s_lo - 1e-3 || t_from > s_hi + 1e-3 {
            return Err(format!(
                "Температура начала сплита T_from={t_from:.2} вне диапазона потока [{s_lo:.2}, {s_hi:.2}]"
            ));
        }
        let is_hot = stream.kind() == StreamKind::Hot;
        for (bi, &t_to) in t_to_branches.iter().enumerate() {
            if t_to < s_lo - 1e-3 || t_to > s_hi + 1e-3 {
                return Err(format!(
                    "Конечная температура ветви {} ({t_to:.2}) вне диапазона потока [{s_lo:.2}, {s_hi:.2}]",
                    bi + 1
                ));
            }
            if is_hot && t_to > t_from + 1e-3 {
                return Err(format!(
                    "Для горячего потока T_to ветви {} ({t_to:.2}) не может превышать T_from ({t_from:.2})",
                    bi + 1
                ));
            }
            if !is_hot && t_to < t_from - 1e-3 {
                return Err(format!(
                    "Для холодного потока T_to ветви {} ({t_to:.2}) не может быть ниже T_from ({t_from:.2})",
                    bi + 1
                ));
            }
        }
        sp.t_from = Some(t_from);
        sp.t_to_branches = t_to_branches;
        sp.t_mix = Some(sp.compute_t_mix(stream));
        Ok(sp)
    }

    /// Creates a HINT 2.2 `Dialog 152` isothermal phase-change enthalpy split.
    pub fn isothermal(stream: &Stream, fractions: Vec<f64>) -> Result<Self, String> {
        let mut sp = Self::new(stream.id, fractions)?;
        let n = sp.fractions.len();
        sp.t_from = Some(stream.t_supply());
        sp.t_to_branches = vec![stream.t_target(); n];
        sp.t_mix = Some(stream.t_target());
        sp.is_isothermal = true;
        Ok(sp)
    }

    /// Whether this split defines explicit sub-interval temperatures (vs legacy full-stream split).
    pub fn is_ranged(&self) -> bool {
        self.t_from.is_some() || !self.t_to_branches.is_empty()
    }

    /// Exact HINT 2.2 enthalpy-balanced mixing temperature (`FUN_0041dd50` / `FUN_0043d790`):
    /// `H_mix = H(T_from) + Σ f_i · (H(T_to,i) - H(T_from))`, `T_mix = T(H_mix)`.
    pub fn compute_t_mix(&self, stream: &Stream) -> f64 {
        if stream.is_phase_change || self.is_isothermal {
            return stream.t_target();
        }
        let t_from = self.t_from.unwrap_or_else(|| stream.t_supply());
        let h_from = stream.enthalpy_at_temp_extrapolated(t_from);
        let total: f64 = self.fractions.iter().sum();
        if total <= EPS {
            return t_from;
        }
        let delta_h_mix: f64 = self
            .fractions
            .iter()
            .enumerate()
            .map(|(i, &f)| {
                let t_to = self
                    .t_to_branches
                    .get(i)
                    .copied()
                    .unwrap_or_else(|| stream.t_target());
                (f / total) * (stream.enthalpy_at_temp_extrapolated(t_to) - h_from)
            })
            .sum();
        stream.temp_at_enthalpy_extrapolated(h_from + delta_h_mix)
    }

    /// Returns `(t_from_eff, t_to_eff)` bounds for branch `b`.
    pub fn branch_temp_bounds(&self, stream: &Stream, branch: usize) -> (f64, f64) {
        let t_from = self.t_from.unwrap_or_else(|| stream.t_supply());
        let t_to = self
            .t_to_branches
            .get(branch)
            .copied()
            .unwrap_or_else(|| stream.t_target());
        (t_from, t_to)
    }

    /// Thermal duty allocated to branch `b` (kW).
    pub fn branch_duty(&self, stream: &Stream, branch: usize) -> f64 {
        let Some(&frac) = self.fractions.get(branch) else {
            return 0.0;
        };
        if stream.is_phase_change || self.is_isothermal {
            return stream.duty() * frac;
        }
        let (t_from, t_to) = self.branch_temp_bounds(stream, branch);
        let dh = (stream.enthalpy_at_temp_extrapolated(t_to)
            - stream.enthalpy_at_temp_extrapolated(t_from))
        .abs();
        dh * frac
    }

    /// Upstream main-line duty `[T_supply .. T_from]` (kW).
    pub fn upstream_duty(&self, stream: &Stream) -> f64 {
        if stream.is_phase_change || self.is_isothermal {
            return 0.0;
        }
        let t_from = self.t_from.unwrap_or_else(|| stream.t_supply());
        (stream.enthalpy_at_temp_extrapolated(t_from)
            - stream.enthalpy_at_temp_extrapolated(stream.t_supply()))
        .abs()
    }

    /// Downstream main-line duty `[T_mix .. T_target]` (kW).
    pub fn downstream_duty(&self, stream: &Stream) -> f64 {
        if stream.is_phase_change || self.is_isothermal {
            return 0.0;
        }
        let t_mix = self.t_mix.unwrap_or_else(|| self.compute_t_mix(stream));
        (stream.enthalpy_at_temp_extrapolated(stream.t_target())
            - stream.enthalpy_at_temp_extrapolated(t_mix))
        .abs()
    }

    /// Subdivides an existing branch `branch_idx` into two nested parallel sub-branches
    /// with fractions `f_b * sub_frac` and `f_b * (1 - sub_frac)`.
    pub fn subdivide_branch(
        &mut self,
        stream: &Stream,
        branch_idx: usize,
        sub_frac: f64,
    ) -> Result<(), String> {
        if branch_idx >= self.fractions.len() {
            return Err(format!("Ветвь {branch_idx} вне допустимого диапазона"));
        }
        if sub_frac <= 0.01 || sub_frac >= 0.99 {
            return Err("Доля подветви должна быть в диапазоне (0.01, 0.99)".into());
        }
        let orig = self.fractions[branch_idx];
        self.fractions[branch_idx] = orig * sub_frac;
        self.fractions.insert(branch_idx + 1, orig * (1.0 - sub_frac));
        if self.t_to_branches.len() == self.fractions.len() - 1 {
            let t_to = self.t_to_branches[branch_idx];
            self.t_to_branches.insert(branch_idx + 1, t_to);
        }
        self.t_mix = Some(self.compute_t_mix(stream));
        Ok(())
    }

    /// Calculates linear mixing temperature of parallel branch outlets (legacy helper).
    pub fn mix_temperature(&self, branch_outlet_temps: &[f64]) -> Result<f64, String> {
        if branch_outlet_temps.len() != self.fractions.len() {
            return Err(format!(
                "Ожидалось {} конечных температур ветвей, получено {}",
                self.fractions.len(),
                branch_outlet_temps.len()
            ));
        }
        let total: f64 = self.fractions.iter().sum();
        let weighted: f64 = self
            .fractions
            .iter()
            .zip(branch_outlet_temps.iter())
            .map(|(f, t)| f * t)
            .sum();
        Ok(weighted / total)
    }
}

/// One side (hot or cold) of a heat exchanger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExchangerSide {
    ProcessStream {
        stream_id: usize,
        /// Optional branch index if the stream is split.
        branch: Option<usize>,
    },
    Utility {
        utility_id: usize,
    },
}

/// High-level classification of a heat exchanger unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExchangerKind {
    /// Process hot stream matched with process cold stream.
    Recuperative,
    /// Hot utility heating a process cold stream.
    Heater,
    /// Cold utility cooling a process hot stream.
    Cooler,
    /// Invalid combination (e.g. utility-to-utility).
    Invalid,
}

/// Specification used when interactively placing a heat exchanger (legacy quick placement).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ExchangerSpec {
    /// Explicit heat load `Q` (kW).
    Duty(f64),
    /// Fix hot side outlet temperature; `Q` is derived from `CP_hot`.
    HotOutletTemp(f64),
    /// Fix cold side outlet temperature; `Q` is derived from `CP_cold`.
    ColdOutletTemp(f64),
    /// Tick-off rule: assign maximum duty that completes whichever side runs out first.
    TickOff,
}

/// Parametric specification mode matching HINT 2.2 `Dialog 138` (`id=1069`, `+0x48`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ExchangerSpecMode {
    /// Mode `0`: `User supplied enthalpy` — user specifies duty `Q` + 1 temperature per process stream side.
    #[default]
    UserEnthalpy,
    /// Mode `1`: `User supplied temperatures` — user specifies 3 temperatures (2 on one stream + 1 on other, or 2 for utility HX); `Q` is computed.
    UserTemperatures,
    /// Mode `2`: `Enthalpy to complete cold stream` — takes remaining duty of the cold stream after all other HXs on it.
    ExhaustCold,
    /// Mode `3`: `Enthalpy to complete hot stream` — takes remaining duty of the hot stream after all other HXs on it.
    ExhaustHot,
}

/// Endpoint temperature specification rule matching HINT 2.2 `Dialog 138` codes `0..4`.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum TempEndpointSpec {
    /// Code `0`: Computed from enthalpy balance `H(T) ± Q -> T(H)`.
    #[default]
    Calculated,
    /// Code `1`: Stream boundary (`T_supply` for inlets, `T_target` for outlets).
    StreamBoundary,
    /// Code `2`: Explicit numeric temperature entered by the user.
    UserValue(f64),
    /// Code `3`: Pinch temperature by index (`0` = primary process pinch, `1..` = additional/utility pinches).
    Pinch(usize),
    /// Code `4`: Equal to the adjacent endpoint of another heat exchanger (`exchanger_id`).
    /// (`HotIn` reads `other.t_hot_out`, `HotOut` reads `other.t_hot_in`,
    ///  `ColdIn` reads `other.t_cold_out`, `ColdOut` reads `other.t_cold_in`).
    LinkedExchanger(usize),
}

/// Full parametric specification stored on a `HeatExchanger` and solved iteratively by `solve_network()` (`FUN_00454320`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParametricExchangerSpec {
    pub mode: ExchangerSpecMode,
    /// User-supplied duty `Q` (kW) used in `ExchangerSpecMode::UserEnthalpy`.
    pub user_duty: f64,
    pub t_hot_in: TempEndpointSpec,
    pub t_hot_out: TempEndpointSpec,
    pub t_cold_in: TempEndpointSpec,
    pub t_cold_out: TempEndpointSpec,
}

fn default_true() -> bool {
    true
}

/// A placed heat exchanger unit in the network.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeatExchanger {
    pub id: usize,
    pub name: String,
    pub hot: ExchangerSide,
    pub cold: ExchangerSide,
    /// Heat duty `Q` (kW, positive).
    pub duty: f64,
    pub t_hot_in: f64,
    pub t_hot_out: f64,
    pub t_cold_in: f64,
    pub t_cold_out: f64,
    /// Number of 1-2 shells in series (`0` = pure countercurrent `F_T = 1.0`, `>= 1` = Bowman-Mueller-Nagle `F_T`).
    pub shells: u32,
    /// Optional explicit capital cost override (falls back to `cost_spec`, stream/utility, or project correlation).
    pub cost_override: Option<CostCorrelation>,
    /// Optional HINT 2.2 parametric specification solved dynamically by `solve_network()`.
    #[serde(default)]
    pub spec: Option<ParametricExchangerSpec>,
    /// Optional HINT 2.2 equipment/material/pressure/CEPCI cost indices (enables area-dependent `F_M,eff`).
    #[serde(default)]
    pub cost_spec: Option<CostCorrelationSpec>,
    /// Whether the network solver successfully resolved this exchanger (`false` => indeterminate spec).
    #[serde(default = "default_true")]
    pub is_solved: bool,
    /// Optional user-dragged horizontal position (`x` in Grid Diagram SVG coordinates, legacy unified X).
    #[serde(default)]
    pub diagram_x: Option<f64>,
    /// Optional user-dragged horizontal position of the HOT side node on the Grid Diagram.
    #[serde(default)]
    pub diagram_x_hot: Option<f64>,
    /// Optional user-dragged horizontal position of the COLD side node on the Grid Diagram.
    #[serde(default)]
    pub diagram_x_cold: Option<f64>,
}

impl HeatExchanger {
    pub fn kind(&self) -> ExchangerKind {
        match (self.hot, self.cold) {
            (ExchangerSide::ProcessStream { .. }, ExchangerSide::ProcessStream { .. }) => {
                ExchangerKind::Recuperative
            }
            (ExchangerSide::Utility { .. }, ExchangerSide::ProcessStream { .. }) => {
                ExchangerKind::Heater
            }
            (ExchangerSide::ProcessStream { .. }, ExchangerSide::Utility { .. }) => {
                ExchangerKind::Cooler
            }
            (ExchangerSide::Utility { .. }, ExchangerSide::Utility { .. }) => {
                ExchangerKind::Invalid
            }
        }
    }
}

/// Severity of a diagnostic issue in the HEN.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IssueSeverity {
    /// Physically impossible or invalid configuration (temperature crossover, wrong stream polarity, over-duty).
    Error,
    /// Thermodynamically valid but violates Pinch rules or chosen `ΔT_min`.
    Warning,
}

/// Diagnostic message for `Heat Exchangers -> Errors` and `Matches across the pinch`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HenIssue {
    pub severity: IssueSeverity,
    pub exchanger_id: Option<usize>,
    pub stream_id: Option<usize>,
    pub code: String,
    pub message: String,
}

/// Computed performance & validation report for a single heat exchanger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExchangerResult {
    pub exchanger_id: usize,
    pub name: String,
    pub kind: ExchangerKind,
    pub duty: f64,
    pub dt_hot_end: f64,
    pub dt_cold_end: f64,
    pub dt_lm: Option<f64>,
    pub ft_factor: Option<f64>,
    pub u_overall: f64,
    pub area: Option<f64>,
    pub capital_cost: f64,
    pub operating_cost: f64,
    /// Heat transferred across the pinch from above-pinch hot to below-pinch cold (kW).
    pub cross_pinch_heat: f64,
    /// Utility penalty (cold utility used above pinch, or hot utility used below pinch, kW).
    pub utility_pinch_penalty: f64,
    pub issues: Vec<HenIssue>,
}

/// Coverage / remaining balance for a single process stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamNetworkStatus {
    pub stream_id: usize,
    pub name: String,
    pub kind: StreamKind,
    pub required_duty: f64,
    pub assigned_duty: f64,
    pub remaining_duty: f64,
    pub is_complete: bool,
    pub over_assigned: bool,
    /// Unmatched temperature intervals `(t_low, t_high)` remaining on sensible streams.
    pub remaining_intervals: Vec<(f64, f64)>,
}

/// Complete network evaluation summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetworkEvaluation {
    pub dt_min: f64,
    pub pinch: PinchResult,
    pub exchangers: Vec<ExchangerResult>,
    pub streams: Vec<StreamNetworkStatus>,
    pub total_recuperated_duty: f64,
    pub total_hot_utility: f64,
    pub total_cold_utility: f64,
    pub total_area: f64,
    pub total_capital_cost: f64,
    pub total_operating_cost: f64,
    pub total_annual_cost: f64,
    pub total_cross_pinch_heat: f64,
    pub total_utility_pinch_penalty: f64,
    /// Sum of cross-pinch + utility-pinch penalties (equals excess utility over MER target for a complete network).
    pub total_pinch_penalty: f64,
    pub is_complete: bool,
    pub has_errors: bool,
    pub issues: Vec<HenIssue>,
}

/// Result of HINT's `Heat Exchangers -> Remaining Problem` analysis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemainingProblemResult {
    /// Original target minimum hot utility (kW).
    pub original_q_hot_min: f64,
    /// Original target minimum cold utility (kW).
    pub original_q_cold_min: f64,
    /// Original target minimum process area (m²).
    pub original_area_min: f64,
    /// Remaining streams' pinch analysis.
    pub remaining_pinch: PinchResult,
    /// Remaining streams' minimum area (m²).
    pub remaining_area_min: f64,
    /// Projected total hot utility (`placed_HU + remaining_QH_min`, kW).
    pub projected_q_hot: f64,
    /// Projected total cold utility (`placed_CU + remaining_QC_min`, kW).
    pub projected_q_cold: f64,
    /// Projected total area (`placed_area + remaining_area_min`, m²).
    pub projected_area: f64,
    /// Energy penalty introduced by placed exchangers so far (`projected_QH - original_QH_min`, kW).
    pub energy_penalty_kw: f64,
    /// Area penalty introduced by placed exchangers so far (`projected_area - original_area_min`, m²).
    pub area_penalty_m2: f64,
}

/// Computes the 1-2 shell-and-tube LMTD correction factor `F_T` for `n_shells` shells in series
/// (Bowman-Mueller-Nagle / Kern). Returns `Some(1.0)` when `n_shells == 0` (pure countercurrent)
/// or when either side is isothermal (`R == 0` or `P == 0`). Returns `None` if temperature cross
/// makes the chosen shell count infeasible (`F_T` undefined).
pub fn shell_and_tube_ft(
    t_h_in: f64,
    t_h_out: f64,
    t_c_in: f64,
    t_c_out: f64,
    n_shells: u32,
) -> Option<f64> {
    if n_shells == 0 {
        return Some(1.0);
    }
    let dt_max = t_h_in - t_c_in;
    if dt_max <= EPS {
        return None;
    }
    let dh = t_h_in - t_h_out;
    let dc = t_c_out - t_c_in;
    // Isothermal on either side -> countercurrent F_T = 1.0 exactly.
    if dh.abs() < EPS || dc.abs() < EPS {
        return Some(1.0);
    }

    let p = dc / dt_max;
    let r = dh / dc;
    if p <= 0.0 || p >= 1.0 {
        return None;
    }

    let n = n_shells as f64;
    // Equivalent single-shell efficiency P_1
    let p1 = if (r - 1.0).abs() < 1e-6 {
        p / (n - p * (n - 1.0))
    } else {
        let ratio = (1.0 - p * r) / (1.0 - p);
        if ratio <= 0.0 {
            return None;
        }
        let s = ratio.powf(1.0 / n);
        (s - 1.0) / (s - r)
    };

    if p1 <= 0.0 || p1 >= 1.0 {
        return None;
    }

    if (r - 1.0).abs() < 1e-6 {
        let denom_arg = (2.0 - p1 * (2.0 - 2.0_f64.sqrt())) / (2.0 - p1 * (2.0 + 2.0_f64.sqrt()));
        if denom_arg <= 0.0 {
            return None;
        }
        let ft = (2.0_f64.sqrt() * p1) / ((1.0 - p1) * denom_arg.ln());
        if ft.is_finite() && ft > 0.0 {
            Some(ft.min(1.0))
        } else {
            None
        }
    } else {
        let sq = (r * r + 1.0).sqrt();
        let num_arg = (1.0 - p1) / (1.0 - p1 * r);
        let den_arg =
            (2.0 - p1 * (r + 1.0 - sq)) / (2.0 - p1 * (r + 1.0 + sq));
        if num_arg <= 0.0 || den_arg <= 0.0 {
            return None;
        }
        let ft = (sq * num_arg.ln()) / ((r - 1.0) * den_arg.ln());
        if ft.is_finite() && ft > 0.0 {
            Some(ft.min(1.0))
        } else {
            None
        }
    }
}

/// Interactive Heat Exchanger Network builder and evaluator.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeatExchangerNetwork {
    pub streams: Vec<Stream>,
    pub dt_min: f64,
    pub utilities: Vec<Utility>,
    pub splits: Vec<StreamSplit>,
    pub exchangers: Vec<HeatExchanger>,
    next_exchanger_id: usize,
}

impl HeatExchangerNetwork {
    pub fn new(streams: Vec<Stream>, dt_min: f64) -> Self {
        Self {
            streams,
            dt_min,
            utilities: Vec::new(),
            splits: Vec::new(),
            exchangers: Vec::new(),
            next_exchanger_id: 1,
        }
    }

    pub fn add_utility(&mut self, utility: Utility) {
        self.utilities.retain(|u| u.id != utility.id);
        self.utilities.push(utility);
    }

    pub fn remove_utility(&mut self, utility_id: usize) -> bool {
        let before = self.utilities.len();
        self.utilities.retain(|u| u.id != utility_id);
        self.utilities.len() != before
    }

    pub fn set_split(&mut self, mut split: StreamSplit) -> Result<(), String> {
        let stream = self
            .find_stream(split.stream_id)
            .cloned()
            .ok_or_else(|| format!("Поток S{} не найден", split.stream_id))?;
        if stream.is_phase_change || (stream.t_supply() - stream.t_target()).abs() < 1e-3 {
            split.is_isothermal = true;
            split.t_from = Some(stream.t_supply());
            split.t_to_branches = vec![stream.t_target(); split.fractions.len()];
            split.t_mix = Some(stream.t_target());
        } else if split.is_ranged() {
            if split.t_to_branches.is_empty() {
                split.t_to_branches = vec![stream.t_target(); split.fractions.len()];
            }
            split.t_mix = Some(split.compute_t_mix(&stream));
        }
        self.splits.retain(|s| s.stream_id != split.stream_id);
        self.splits.push(split);
        Ok(())
    }

    pub fn find_split(&self, stream_id: usize) -> Option<&StreamSplit> {
        self.splits.iter().find(|s| s.stream_id == stream_id)
    }

    /// Automatically recalculates `T_from`, `T_to,i`, and enthalpy-balanced `T_mix` of a split
    /// to snap cleanly to the heat exchangers installed on the upstream segment and parallel branches
    /// (exact HINT 2.2 `WM_COMMAND 32859` → `FUN_0045f770` «Calculate temperatures»).
    pub fn auto_calculate_split_temperatures(
        &mut self,
        stream_id: usize,
        extra_pinches_shifted: &[f64],
    ) -> Result<StreamSplit, String> {
        let stream = self
            .find_stream(stream_id)
            .cloned()
            .ok_or_else(|| format!("Поток S{stream_id} не найден"))?;
        let Some(split_idx) = self.splits.iter().position(|s| s.stream_id == stream_id) else {
            return Err(format!("Поток S{stream_id} не расщеплён"));
        };
        if stream.is_phase_change || self.splits[split_idx].is_isothermal {
            return Ok(self.splits[split_idx].clone());
        }

        let is_hot = stream.kind() == StreamKind::Hot;
        let curr_t_from = self.splits[split_idx]
            .t_from
            .unwrap_or_else(|| stream.t_supply());
        let curr_t_mix = self.splits[split_idx]
            .t_mix
            .unwrap_or_else(|| self.splits[split_idx].compute_t_mix(&stream));

        // Step 1: Check upstream main-line exchangers (`branch: None`) to snap `T_from`
        let mut upstream_outlet: Option<f64> = None;
        for hx in &self.exchangers {
            if !hx.is_solved {
                continue;
            }
            let side = if is_hot { hx.hot } else { hx.cold };
            if side == (ExchangerSide::ProcessStream { stream_id, branch: None }) {
                if is_hot {
                    // Upstream of split has inlet above `curr_t_mix` (and near `t_supply`)
                    if hx.t_hot_in >= curr_t_from - 0.01 && hx.t_hot_out >= curr_t_mix - 0.01 {
                        upstream_outlet = Some(match upstream_outlet {
                            Some(prev) => prev.min(hx.t_hot_out),
                            None => hx.t_hot_out,
                        });
                    }
                } else if hx.t_cold_in <= curr_t_from + 0.01 && hx.t_cold_out <= curr_t_mix + 0.01 {
                    upstream_outlet = Some(match upstream_outlet {
                        Some(prev) => prev.max(hx.t_cold_out),
                        None => hx.t_cold_out,
                    });
                }
            }
        }
        if let Some(new_from) = upstream_outlet {
            self.splits[split_idx].t_from = Some(new_from);
        } else if self.splits[split_idx].t_from.is_none() {
            self.splits[split_idx].t_from = Some(stream.t_supply());
        }

        // Step 2: Re-solve network so branch exchangers update against new T_from
        let _ = self.solve_network(extra_pinches_shifted);

        // Step 3: Snap each branch's T_to,b to the last solved exchanger on that branch
        let n_branches = self.splits[split_idx].fractions.len();
        if self.splits[split_idx].t_to_branches.len() != n_branches {
            self.splits[split_idx].t_to_branches = vec![stream.t_target(); n_branches];
        }
        for b in 0..n_branches {
            let mut branch_end: Option<f64> = None;
            for hx in &self.exchangers {
                if !hx.is_solved {
                    continue;
                }
                let side = if is_hot { hx.hot } else { hx.cold };
                if side
                    == (ExchangerSide::ProcessStream {
                        stream_id,
                        branch: Some(b),
                    })
                {
                    if is_hot {
                        branch_end = Some(match branch_end {
                            Some(prev) => prev.min(hx.t_hot_out),
                            None => hx.t_hot_out,
                        });
                    } else {
                        branch_end = Some(match branch_end {
                            Some(prev) => prev.max(hx.t_cold_out),
                            None => hx.t_cold_out,
                        });
                    }
                }
            }
            if let Some(t_end) = branch_end {
                self.splits[split_idx].t_to_branches[b] = t_end;
            }
        }

        // Step 4: Recompute exact enthalpy-balanced T_mix and re-solve network
        let new_mix = self.splits[split_idx].compute_t_mix(&stream);
        self.splits[split_idx].t_mix = Some(new_mix);
        let updated = self.splits[split_idx].clone();
        let _ = self.solve_network(extra_pinches_shifted);
        Ok(updated)
    }

    pub fn remove_split(&mut self, stream_id: usize) -> bool {
        let before = self.splits.len();
        self.splits.retain(|s| s.stream_id != stream_id);
        self.splits.len() != before
    }

    pub fn remove_exchanger(&mut self, exchanger_id: usize) -> bool {
        let before = self.exchangers.len();
        self.exchangers.retain(|e| e.id != exchanger_id);
        self.exchangers.len() != before
    }

    pub fn find_stream(&self, stream_id: usize) -> Option<&Stream> {
        self.streams.iter().find(|s| s.id == stream_id)
    }

    pub fn find_utility(&self, utility_id: usize) -> Option<&Utility> {
        self.utilities.iter().find(|u| u.id == utility_id)
    }

    pub fn branch_fraction(&self, stream_id: usize, branch: Option<usize>) -> Result<f64, String> {
        match branch {
            None => Ok(1.0),
            Some(b_idx) => {
                let split = self
                    .splits
                    .iter()
                    .find(|s| s.stream_id == stream_id)
                    .ok_or_else(|| format!("Поток S{stream_id} не расщеплён"))?;
                split
                    .fractions
                    .get(b_idx)
                    .copied()
                    .ok_or_else(|| format!("Ветвь {b_idx} вне диапазона для потока S{stream_id}"))
            }
        }
    }

    /// Effective `m·cp` of a process stream (or one of its split branches). `None` if isothermal.
    fn effective_mcp(&self, side: ExchangerSide) -> Result<Option<f64>, String> {
        match side {
            ExchangerSide::ProcessStream { stream_id, branch } => {
                let s = self
                    .find_stream(stream_id)
                    .ok_or_else(|| format!("Поток S{stream_id} не найден"))?;
                let frac = self.branch_fraction(stream_id, branch)?;
                Ok(s.mcp().map(|cp| cp * frac))
            }
            ExchangerSide::Utility { .. } => Ok(None),
        }
    }

    /// Total thermal duty available on a process stream or ranged split branch.
    fn side_total_duty(&self, side: ExchangerSide) -> Result<f64, String> {
        match side {
            ExchangerSide::ProcessStream { stream_id, branch } => {
                let s = self
                    .find_stream(stream_id)
                    .ok_or_else(|| format!("Поток S{stream_id} не найден"))?;
                match branch {
                    Some(b) => {
                        let sp = self
                            .find_split(stream_id)
                            .ok_or_else(|| format!("Поток S{stream_id} не расщеплён"))?;
                        if b >= sp.fractions.len() {
                            return Err(format!("Ветвь {b} вне диапазона для потока S{stream_id}"));
                        }
                        Ok(sp.branch_duty(s, b))
                    }
                    None => {
                        if let Some(sp) = self.find_split(stream_id)
                            && sp.is_ranged()
                        {
                            let main_duty = sp.upstream_duty(s) + sp.downstream_duty(s);
                            if main_duty > EPS {
                                return Ok(main_duty);
                            }
                        }
                        Ok(s.duty())
                    }
                }
            }
            ExchangerSide::Utility { .. } => Ok(f64::INFINITY),
        }
    }

    /// Remaining unassigned duty on a process stream (or ranged branch).
    fn side_remaining_duty(&self, side: ExchangerSide) -> Result<f64, String> {
        match side {
            ExchangerSide::ProcessStream { .. } => {
                let total = self.side_total_duty(side)?;
                let used: f64 = self
                    .exchangers
                    .iter()
                    .filter(|e| e.hot == side || e.cold == side)
                    .map(|e| e.duty)
                    .sum();
                Ok((total - used).max(0.0))
            }
            ExchangerSide::Utility { .. } => Ok(f64::INFINITY),
        }
    }

    /// Adds a heat exchanger with fully explicit temperatures and duty.
    #[allow(clippy::too_many_arguments)]
    pub fn add_exchanger_explicit(
        &mut self,
        name: impl Into<String>,
        hot: ExchangerSide,
        cold: ExchangerSide,
        duty: f64,
        t_hot_in: f64,
        t_hot_out: f64,
        t_cold_in: f64,
        t_cold_out: f64,
        shells: u32,
    ) -> Result<usize, String> {
        if duty <= EPS {
            return Err("Тепловая нагрузка ТО должна быть строго положительной".to_string());
        }
        self.validate_side_exists(hot, true)?;
        self.validate_side_exists(cold, false)?;

        let id = self.next_exchanger_id;
        self.next_exchanger_id += 1;
        self.exchangers.push(HeatExchanger {
            id,
            name: name.into(),
            hot,
            cold,
            duty,
            t_hot_in,
            t_hot_out,
            t_cold_in,
            t_cold_out,
            shells,
            cost_override: None,
            spec: None,
            cost_spec: None,
            is_solved: true,
            diagram_x: None,
            diagram_x_hot: None,
            diagram_x_cold: None,
        });
        Ok(id)
    }

    /// Inserts an already-constructed `HeatExchanger` preserving its `id`, `spec`, `cost_spec`, and `is_solved`.
    pub fn load_exchanger_raw(&mut self, hx: HeatExchanger) {
        self.next_exchanger_id = self.next_exchanger_id.max(hx.id + 1);
        self.exchangers.push(hx);
    }

    /// Adds a parametric heat exchanger (`Dialog 138` style) and immediately runs the 500-pass network solver.
    pub fn add_parametric_exchanger(
        &mut self,
        name: impl Into<String>,
        hot: ExchangerSide,
        cold: ExchangerSide,
        spec: ParametricExchangerSpec,
        shells: u32,
        extra_pinches_shifted: &[f64],
    ) -> Result<(usize, Vec<HenIssue>), String> {
        self.validate_side_exists(hot, true)?;
        self.validate_side_exists(cold, false)?;
        if matches!(
            (hot, cold),
            (ExchangerSide::Utility { .. }, ExchangerSide::Utility { .. })
        ) {
            return Err("Нельзя соединить две утилиты напрямую".into());
        }
        if spec.mode == ExchangerSpecMode::ExhaustCold && matches!(cold, ExchangerSide::Utility { .. })
        {
            return Err(
                "Режим «Завершить холодный поток» недоступен, если холодная сторона — утилита"
                    .into(),
            );
        }
        if spec.mode == ExchangerSpecMode::ExhaustHot && matches!(hot, ExchangerSide::Utility { .. })
        {
            return Err(
                "Режим «Завершить горячий поток» недоступен, если горячая сторона — утилита".into(),
            );
        }

        let id = self.next_exchanger_id;
        self.next_exchanger_id += 1;
        self.exchangers.push(HeatExchanger {
            id,
            name: name.into(),
            hot,
            cold,
            duty: spec.user_duty.max(0.0),
            t_hot_in: self.default_inlet_temp(hot).unwrap_or(0.0),
            t_hot_out: self.default_outlet_temp(hot).unwrap_or(0.0),
            t_cold_in: self.default_inlet_temp(cold).unwrap_or(0.0),
            t_cold_out: self.default_outlet_temp(cold).unwrap_or(0.0),
            shells,
            cost_override: None,
            spec: Some(spec),
            cost_spec: None,
            is_solved: false,
            diagram_x: None,
            diagram_x_hot: None,
            diagram_x_cold: None,
        });
        let issues = self.solve_network(extra_pinches_shifted);
        Ok((id, issues))
    }

    fn default_outlet_temp(&self, side: ExchangerSide) -> Result<f64, String> {
        match side {
            ExchangerSide::ProcessStream { stream_id, branch } => {
                let s = self
                    .find_stream(stream_id)
                    .ok_or_else(|| format!("Поток S{stream_id} не найден"))?;
                if let (Some(b), Some(sp)) = (branch, self.find_split(stream_id))
                    && sp.is_ranged()
                {
                    return Ok(sp.branch_temp_bounds(s, b).1);
                }
                Ok(s.t_target())
            }
            ExchangerSide::Utility { utility_id } => self
                .find_utility(utility_id)
                .map(|u| u.t_target)
                .ok_or_else(|| format!("Утилита U{utility_id} не найдена")),
        }
    }

    fn side_pinch_temp(&self, side: ExchangerSide, pinch_shifted: f64, is_hot: bool) -> f64 {
        let shift = match side {
            ExchangerSide::ProcessStream { stream_id, .. } => self
                .find_stream(stream_id)
                .map(|s| s.effective_shift(self.dt_min))
                .unwrap_or(self.dt_min / 2.0),
            ExchangerSide::Utility { .. } => self.dt_min / 2.0,
        };
        if is_hot {
            pinch_shifted + shift
        } else {
            pinch_shifted - shift
        }
    }

    fn side_duty_from_temps(&self, side: ExchangerSide, t_in: f64, t_out: f64) -> Option<f64> {
        match side {
            ExchangerSide::Utility { .. } => None,
            ExchangerSide::ProcessStream { stream_id, branch } => {
                let s = self.find_stream(stream_id)?;
                if s.is_phase_change || (s.t_supply() - s.t_target()).abs() < 1e-3 {
                    return None;
                }
                let frac = self.branch_fraction(stream_id, branch).ok()?;
                let h_in = s.enthalpy_at_temp_extrapolated(t_in);
                let h_out = s.enthalpy_at_temp_extrapolated(t_out);
                Some((h_out - h_in).abs() * frac)
            }
        }
    }

    fn side_other_temp(
        &self,
        side: ExchangerSide,
        t_known: f64,
        duty: f64,
        know_inlet: bool,
        is_hot: bool,
    ) -> Option<f64> {
        match side {
            ExchangerSide::Utility { utility_id } => {
                let u = self.find_utility(utility_id)?;
                Some(if know_inlet { u.t_target } else { u.t_supply })
            }
            ExchangerSide::ProcessStream { stream_id, branch } => {
                let s = self.find_stream(stream_id)?;
                if s.is_phase_change || (s.t_supply() - s.t_target()).abs() < 1e-3 {
                    return Some(t_known);
                }
                let frac = self.branch_fraction(stream_id, branch).ok()?;
                if frac <= EPS {
                    return None;
                }
                let dq_full = duty / frac;
                let h_known = s.enthalpy_at_temp_extrapolated(t_known);
                let h_other = match (is_hot, know_inlet) {
                    (true, true) => h_known - dq_full,   // hot inlet -> hot outlet (H drops)
                    (true, false) => h_known + dq_full,  // hot outlet -> hot inlet (H rises)
                    (false, true) => h_known + dq_full,  // cold inlet -> cold outlet (H rises)
                    (false, false) => h_known - dq_full, // cold outlet -> cold inlet (H drops)
                };
                Some(s.temp_at_enthalpy_extrapolated(h_other))
            }
        }
    }

    /// Direct resolution of an endpoint without following links (used for HINT partial decoupling `FUN_00425870..930`).
    fn resolve_endpoint_direct(
        &self,
        side: ExchangerSide,
        spec: TempEndpointSpec,
        is_hot: bool,
        is_inlet: bool,
        pinches_shifted: &[f64],
    ) -> Option<f64> {
        if let ExchangerSide::Utility { utility_id } = side {
            let u = self.find_utility(utility_id)?;
            return Some(if is_inlet { u.t_supply } else { u.t_target });
        }
        match spec {
            TempEndpointSpec::Calculated => None,
            TempEndpointSpec::StreamBoundary => {
                if is_inlet {
                    self.default_inlet_temp(side).ok()
                } else {
                    self.default_outlet_temp(side).ok()
                }
            }
            TempEndpointSpec::UserValue(v) if v.is_finite() => Some(v),
            TempEndpointSpec::UserValue(_) => None,
            TempEndpointSpec::Pinch(idx) => {
                let p = pinches_shifted.get(idx).or_else(|| pinches_shifted.first())?;
                Some(self.side_pinch_temp(side, *p, is_hot))
            }
            TempEndpointSpec::LinkedExchanger(_) => None,
        }
    }

    /// Resolves one endpoint of exchanger `hx_idx`, including `LinkedExchanger` with HINT partial decoupling.
    #[allow(clippy::too_many_arguments)]
    fn resolve_endpoint(
        &self,
        hx_idx: usize,
        side: ExchangerSide,
        spec: TempEndpointSpec,
        is_hot: bool,
        is_inlet: bool,
        pinches_shifted: &[f64],
        solved: &[bool],
    ) -> Option<f64> {
        if let Some(direct) =
            self.resolve_endpoint_direct(side, spec, is_hot, is_inlet, pinches_shifted)
        {
            return Some(direct);
        }
        if let TempEndpointSpec::LinkedExchanger(target_id) = spec {
            let other_idx = self.exchangers.iter().position(|e| e.id == target_id)?;
            if other_idx == hx_idx {
                return None;
            }
            let other = &self.exchangers[other_idx];
            if solved[other_idx] {
                return Some(match (is_hot, is_inlet) {
                    (true, true) => other.t_hot_out,
                    (true, false) => other.t_hot_in,
                    (false, true) => other.t_cold_out,
                    (false, false) => other.t_cold_in,
                });
            }
            // Partial decoupling (HINT FUN_00425870/8b0/8f0/930):
            // even before `other` is fully solved, if its opposite endpoint is directly fixed, use it!
            if let Some(other_spec) = other.spec {
                let (other_side, opp_spec, opp_is_inlet) = match (is_hot, is_inlet) {
                    (true, true) => (other.hot, other_spec.t_hot_out, false),
                    (true, false) => (other.hot, other_spec.t_hot_in, true),
                    (false, true) => (other.cold, other_spec.t_cold_out, false),
                    (false, false) => (other.cold, other_spec.t_cold_in, true),
                };
                return self.resolve_endpoint_direct(
                    other_side,
                    opp_spec,
                    is_hot,
                    opp_is_inlet,
                    pinches_shifted,
                );
            }
        }
        None
    }

    /// Iterative topological network solver matching HINT 2.2 `CProyectoCascada::SolveNetwork` (`FUN_00454320`, up to 500 passes).
    ///
    /// Recomputes `duty`, `t_hot_in`, `t_hot_out`, `t_cold_in`, `t_cold_out` for every exchanger
    /// carrying a `ParametricExchangerSpec`. Explicit exchangers (`spec == None`) remain fixed and act as anchors.
    pub fn solve_network(&mut self, extra_pinches_shifted: &[f64]) -> Vec<HenIssue> {
        let pinch = analyze_pinch(&self.streams, self.dt_min);
        let mut pinches_shifted: Vec<f64> = pinch.pinch_temperatures_shifted.clone();
        for &up in extra_pinches_shifted {
            if !pinches_shifted.iter().any(|&p| (p - up).abs() < 1e-3) {
                pinches_shifted.push(up);
            }
        }

        let n = self.exchangers.len();
        let mut solved = vec![false; n];
        for (i, hx) in self.exchangers.iter_mut().enumerate() {
            if hx.spec.is_none() {
                solved[i] = true;
                hx.is_solved = true;
            } else {
                hx.is_solved = false;
            }
        }

        for _pass in 0..500 {
            let mut progress = false;

            for i in 0..n {
                if solved[i] {
                    continue;
                }
                let hx_snapshot = self.exchangers[i].clone();
                let Some(spec) = hx_snapshot.spec else {
                    solved[i] = true;
                    continue;
                };

                let mut th_in = self.resolve_endpoint(
                    i,
                    hx_snapshot.hot,
                    spec.t_hot_in,
                    true,
                    true,
                    &pinches_shifted,
                    &solved,
                );
                let mut th_out = self.resolve_endpoint(
                    i,
                    hx_snapshot.hot,
                    spec.t_hot_out,
                    true,
                    false,
                    &pinches_shifted,
                    &solved,
                );
                let mut tc_in = self.resolve_endpoint(
                    i,
                    hx_snapshot.cold,
                    spec.t_cold_in,
                    false,
                    true,
                    &pinches_shifted,
                    &solved,
                );
                let mut tc_out = self.resolve_endpoint(
                    i,
                    hx_snapshot.cold,
                    spec.t_cold_out,
                    false,
                    false,
                    &pinches_shifted,
                    &solved,
                );

                let hot_is_util = matches!(hx_snapshot.hot, ExchangerSide::Utility { .. });
                let cold_is_util = matches!(hx_snapshot.cold, ExchangerSide::Utility { .. });

                let solved_duty: Option<f64> = match spec.mode {
                    ExchangerSpecMode::UserEnthalpy => {
                        if spec.user_duty.is_finite() && spec.user_duty >= 0.0 {
                            Some(spec.user_duty)
                        } else {
                            None
                        }
                    }
                    ExchangerSpecMode::UserTemperatures => {
                        let q_hot = if !hot_is_util {
                            match (th_in, th_out) {
                                (Some(ti), Some(to)) => {
                                    self.side_duty_from_temps(hx_snapshot.hot, ti, to)
                                }
                                _ => None,
                            }
                        } else {
                            None
                        };
                        let q_cold = if !cold_is_util {
                            match (tc_in, tc_out) {
                                (Some(ti), Some(to)) => {
                                    self.side_duty_from_temps(hx_snapshot.cold, ti, to)
                                }
                                _ => None,
                            }
                        } else {
                            None
                        };
                        q_hot.or(q_cold)
                    }
                    ExchangerSpecMode::ExhaustCold => {
                        if matches!(hx_snapshot.cold, ExchangerSide::ProcessStream { .. }) {
                            let all_others_solved =
                                self.exchangers.iter().enumerate().all(|(j, other)| {
                                    j == i || other.cold != hx_snapshot.cold || solved[j]
                                });
                            if all_others_solved {
                                if let Ok(total_duty) = self.side_total_duty(hx_snapshot.cold) {
                                    let used: f64 = self
                                        .exchangers
                                        .iter()
                                        .enumerate()
                                        .filter(|(j, other)| {
                                            *j != i && other.cold == hx_snapshot.cold
                                        })
                                        .map(|(_, other)| other.duty)
                                        .sum();
                                    Some((total_duty - used).max(0.0))
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                    ExchangerSpecMode::ExhaustHot => {
                        if matches!(hx_snapshot.hot, ExchangerSide::ProcessStream { .. }) {
                            let all_others_solved =
                                self.exchangers.iter().enumerate().all(|(j, other)| {
                                    j == i || other.hot != hx_snapshot.hot || solved[j]
                                });
                            if all_others_solved {
                                if let Ok(total_duty) = self.side_total_duty(hx_snapshot.hot) {
                                    let used: f64 = self
                                        .exchangers
                                        .iter()
                                        .enumerate()
                                        .filter(|(j, other)| {
                                            *j != i && other.hot == hx_snapshot.hot
                                        })
                                        .map(|(_, other)| other.duty)
                                        .sum();
                                    Some((total_duty - used).max(0.0))
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                };

                let Some(q) = solved_duty else {
                    continue;
                };

                // Derive missing temperatures from `q`
                if !hot_is_util {
                    match (th_in, th_out) {
                        (Some(ti), None) => {
                            th_out = self.side_other_temp(hx_snapshot.hot, ti, q, true, true);
                        }
                        (None, Some(to)) => {
                            th_in = self.side_other_temp(hx_snapshot.hot, to, q, false, true);
                        }
                        (None, None) => continue,
                        (Some(_), Some(_)) => {}
                    }
                }
                if !cold_is_util {
                    match (tc_in, tc_out) {
                        (Some(ti), None) => {
                            tc_out = self.side_other_temp(hx_snapshot.cold, ti, q, true, false);
                        }
                        (None, Some(to)) => {
                            tc_in = self.side_other_temp(hx_snapshot.cold, to, q, false, false);
                        }
                        (None, None) => continue,
                        (Some(_), Some(_)) => {}
                    }
                }

                if let (Some(hi), Some(ho), Some(ci), Some(co)) = (th_in, th_out, tc_in, tc_out) {
                    let slot = &mut self.exchangers[i];
                    slot.duty = q;
                    slot.t_hot_in = hi;
                    slot.t_hot_out = ho;
                    slot.t_cold_in = ci;
                    slot.t_cold_out = co;
                    slot.is_solved = true;
                    solved[i] = true;
                    progress = true;
                }
            }

            if solved.iter().all(|&s| s) || !progress {
                break;
            }
        }

        let mut issues = Vec::new();
        for (i, hx) in self.exchangers.iter().enumerate() {
            if !solved[i] {
                issues.push(HenIssue {
                    severity: IssueSeverity::Error,
                    exchanger_id: Some(hx.id),
                    stream_id: None,
                    code: "INDETERMINATE_SPEC".to_string(),
                    message: format!(
                        "Неопределённая спецификация ТО #{} («{}»): проверьте циклические ссылки, двойной Tick-Off или недостающие температуры",
                        hx.id, hx.name
                    ),
                });
            }
        }
        issues
    }

    /// Places a heat exchanger specifying hot-side and cold-side **inlet** temperatures
    /// (standard forward placement, e.g. coolers/heaters or process exchangers from inlets).
    /// Outlets are computed automatically from `spec` (`Duty`, `HotOutletTemp`, `ColdOutletTemp`, or `TickOff`).
    pub fn place_from_inlets(
        &mut self,
        name: impl Into<String>,
        hot: ExchangerSide,
        cold: ExchangerSide,
        t_hot_in: Option<f64>,
        t_cold_in: Option<f64>,
        spec: ExchangerSpec,
    ) -> Result<usize, String> {
        self.validate_side_exists(hot, true)?;
        self.validate_side_exists(cold, false)?;

        let th_in = match t_hot_in {
            Some(t) => t,
            None => self.default_inlet_temp(hot)?,
        };
        let tc_in = match t_cold_in {
            Some(t) => t,
            None => self.default_inlet_temp(cold)?,
        };

        let cp_h = self.effective_mcp(hot)?;
        let cp_c = self.effective_mcp(cold)?;

        let duty = match spec {
            ExchangerSpec::Duty(q) => q,
            ExchangerSpec::HotOutletTemp(t_out) => {
                let cp = cp_h.ok_or("Невозможно рассчитать нагрузку по выходной температуре изотермического потока или утилиты (горячая сторона)")?;
                (th_in - t_out) * cp
            }
            ExchangerSpec::ColdOutletTemp(t_out) => {
                let cp = cp_c.ok_or("Невозможно рассчитать нагрузку по выходной температуре изотермического потока или утилиты (холодная сторона)")?;
                (t_out - tc_in) * cp
            }
            ExchangerSpec::TickOff => {
                let qh = self.side_remaining_duty(hot)?;
                let qc = self.side_remaining_duty(cold)?;
                let q = qh.min(qc);
                if !q.is_finite() || q <= EPS {
                    return Err("Режим Tick-Off требует хотя бы один технологический поток с нераспределённой нагрузкой".to_string());
                }
                q
            }
        };

        if duty <= EPS {
            return Err(format!("Расчётная тепловая нагрузка ТО должна быть положительной (получено {duty:.4} кВт)"));
        }

        let th_out = match hot {
            ExchangerSide::Utility { utility_id } => self.find_utility(utility_id).unwrap().t_target,
            ExchangerSide::ProcessStream { .. } => match cp_h {
                Some(cp) => th_in - duty / cp,
                None => th_in, // Isothermal condensation
            },
        };
        let tc_out = match cold {
            ExchangerSide::Utility { utility_id } => self.find_utility(utility_id).unwrap().t_target,
            ExchangerSide::ProcessStream { .. } => match cp_c {
                Some(cp) => tc_in + duty / cp,
                None => tc_in, // Isothermal evaporation
            },
        };

        self.add_exchanger_explicit(name, hot, cold, duty, th_in, th_out, tc_in, tc_out, 0)
    }

    /// Places a recuperative exchanger or heater **above the pinch** anchoring at the pinch side:
    /// hot outlet = `t_hot_pinch` (or provided `t_hot_out`), cold inlet = `t_cold_pinch` (or provided `t_cold_in`).
    /// Matches HINT's Pinch Design Method workflow moving outward from the pinch.
    pub fn place_above_pinch(
        &mut self,
        name: impl Into<String>,
        hot: ExchangerSide,
        cold: ExchangerSide,
        t_hot_out: Option<f64>,
        t_cold_in: Option<f64>,
        spec: ExchangerSpec,
    ) -> Result<usize, String> {
        self.validate_side_exists(hot, true)?;
        self.validate_side_exists(cold, false)?;

        let pinch = analyze_pinch(&self.streams, self.dt_min);
        let th_pinch = pinch
            .t_pinch_hot()
            .ok_or("Активная точка пинча не найдена (пороговая задача)")?;
        let tc_pinch = pinch
            .t_pinch_cold()
            .ok_or("Активная точка пинча не найдена (пороговая задача)")?;

        let cp_h = self.effective_mcp(hot)?;
        let cp_c = self.effective_mcp(cold)?;

        let th_out = match (hot, t_hot_out) {
            (ExchangerSide::Utility { utility_id }, _) => {
                self.find_utility(utility_id).unwrap().t_target
            }
            (_, Some(t)) => t,
            (ExchangerSide::ProcessStream { stream_id, .. }, None) => {
                let s = self.find_stream(stream_id).unwrap();
                if s.is_phase_change {
                    s.t_target()
                } else {
                    s.t_target().max(th_pinch)
                }
            }
        };
        let tc_in = match (cold, t_cold_in) {
            (ExchangerSide::Utility { utility_id }, _) => {
                self.find_utility(utility_id).unwrap().t_supply
            }
            (_, Some(t)) => t,
            (ExchangerSide::ProcessStream { stream_id, .. }, None) => {
                let s = self.find_stream(stream_id).unwrap();
                if s.is_phase_change {
                    s.t_supply()
                } else {
                    s.t_supply().max(tc_pinch)
                }
            }
        };

        let duty = match spec {
            ExchangerSpec::Duty(q) => q,
            ExchangerSpec::HotOutletTemp(_) => {
                return Err("При размещении выше пинча выход горячего потока фиксирован; задайте Q, T_вых холодного потока или Tick-Off".to_string());
            }
            ExchangerSpec::ColdOutletTemp(t_out) => {
                let cp = cp_c.ok_or("Невозможно рассчитать нагрузку по выходной температуре изотермического потока или утилиты (холодная сторона)")?;
                (t_out - tc_in) * cp
            }
            ExchangerSpec::TickOff => {
                let qh_avail = match hot {
                    ExchangerSide::Utility { .. } => f64::INFINITY,
                    ExchangerSide::ProcessStream { stream_id, branch } => {
                        let s = self.find_stream(stream_id).unwrap();
                        let frac = self.branch_fraction(stream_id, branch)?;
                        if s.is_phase_change {
                            self.side_remaining_duty(hot)?
                        } else {
                            ((s.t_supply() - th_out).max(0.0) * s.mcp().unwrap_or(0.0) * frac)
                                .min(self.side_remaining_duty(hot)?)
                        }
                    }
                };
                let qc_avail = match cold {
                    ExchangerSide::Utility { .. } => f64::INFINITY,
                    ExchangerSide::ProcessStream { stream_id, branch } => {
                        let s = self.find_stream(stream_id).unwrap();
                        let frac = self.branch_fraction(stream_id, branch)?;
                        if s.is_phase_change {
                            self.side_remaining_duty(cold)?
                        } else {
                            ((s.t_target() - tc_in).max(0.0) * s.mcp().unwrap_or(0.0) * frac)
                                .min(self.side_remaining_duty(cold)?)
                        }
                    }
                };
                let q = qh_avail.min(qc_avail);
                if !q.is_finite() || q <= EPS {
                    return Err("Выше пинча не осталось свободной нагрузки для Tick-Off".to_string());
                }
                q
            }
        };

        if duty <= EPS {
            return Err(format!("Расчётная тепловая нагрузка ТО должна быть положительной (получено {duty:.4} кВт)"));
        }

        let th_in = match hot {
            ExchangerSide::Utility { utility_id } => self.find_utility(utility_id).unwrap().t_supply,
            ExchangerSide::ProcessStream { .. } => match cp_h {
                Some(cp) => th_out + duty / cp,
                None => th_out,
            },
        };
        let tc_out = match cold {
            ExchangerSide::Utility { utility_id } => self.find_utility(utility_id).unwrap().t_target,
            ExchangerSide::ProcessStream { .. } => match cp_c {
                Some(cp) => tc_in + duty / cp,
                None => tc_in,
            },
        };

        self.add_exchanger_explicit(name, hot, cold, duty, th_in, th_out, tc_in, tc_out, 0)
    }

    /// Places a recuperative exchanger or cooler **below the pinch** anchoring at the pinch side:
    /// hot inlet = `t_hot_pinch` (or provided `t_hot_in`), cold outlet = `t_cold_pinch` (or provided `t_cold_out`).
    pub fn place_below_pinch(
        &mut self,
        name: impl Into<String>,
        hot: ExchangerSide,
        cold: ExchangerSide,
        t_hot_in: Option<f64>,
        t_cold_out: Option<f64>,
        spec: ExchangerSpec,
    ) -> Result<usize, String> {
        self.validate_side_exists(hot, true)?;
        self.validate_side_exists(cold, false)?;

        let pinch = analyze_pinch(&self.streams, self.dt_min);
        let th_pinch = pinch
            .t_pinch_hot()
            .ok_or("Активная точка пинча не найдена (пороговая задача)")?;
        let tc_pinch = pinch
            .t_pinch_cold()
            .ok_or("Активная точка пинча не найдена (пороговая задача)")?;

        let cp_h = self.effective_mcp(hot)?;
        let cp_c = self.effective_mcp(cold)?;

        let th_in = match (hot, t_hot_in) {
            (ExchangerSide::Utility { utility_id }, _) => {
                self.find_utility(utility_id).unwrap().t_supply
            }
            (_, Some(t)) => t,
            (ExchangerSide::ProcessStream { stream_id, .. }, None) => {
                let s = self.find_stream(stream_id).unwrap();
                if s.is_phase_change {
                    s.t_supply()
                } else {
                    s.t_supply().min(th_pinch)
                }
            }
        };
        let tc_out = match (cold, t_cold_out) {
            (ExchangerSide::Utility { utility_id }, _) => {
                self.find_utility(utility_id).unwrap().t_target
            }
            (_, Some(t)) => t,
            (ExchangerSide::ProcessStream { stream_id, .. }, None) => {
                let s = self.find_stream(stream_id).unwrap();
                if s.is_phase_change {
                    s.t_target()
                } else {
                    s.t_target().min(tc_pinch)
                }
            }
        };

        let duty = match spec {
            ExchangerSpec::Duty(q) => q,
            ExchangerSpec::ColdOutletTemp(_) => {
                return Err("При размещении ниже пинча выход холодного потока фиксирован; задайте Q, T_вых горячего потока или Tick-Off".to_string());
            }
            ExchangerSpec::HotOutletTemp(t_out) => {
                let cp = cp_h.ok_or("Невозможно рассчитать нагрузку по выходной температуре изотермического потока или утилиты (горячая сторона)")?;
                (th_in - t_out) * cp
            }
            ExchangerSpec::TickOff => {
                let qh_avail = match hot {
                    ExchangerSide::Utility { .. } => f64::INFINITY,
                    ExchangerSide::ProcessStream { stream_id, branch } => {
                        let s = self.find_stream(stream_id).unwrap();
                        let frac = self.branch_fraction(stream_id, branch)?;
                        if s.is_phase_change {
                            self.side_remaining_duty(hot)?
                        } else {
                            ((th_in - s.t_target()).max(0.0) * s.mcp().unwrap_or(0.0) * frac)
                                .min(self.side_remaining_duty(hot)?)
                        }
                    }
                };
                let qc_avail = match cold {
                    ExchangerSide::Utility { .. } => f64::INFINITY,
                    ExchangerSide::ProcessStream { stream_id, branch } => {
                        let s = self.find_stream(stream_id).unwrap();
                        let frac = self.branch_fraction(stream_id, branch)?;
                        if s.is_phase_change {
                            self.side_remaining_duty(cold)?
                        } else {
                            ((tc_out - s.t_supply()).max(0.0) * s.mcp().unwrap_or(0.0) * frac)
                                .min(self.side_remaining_duty(cold)?)
                        }
                    }
                };
                let q = qh_avail.min(qc_avail);
                if !q.is_finite() || q <= EPS {
                    return Err("Ниже пинча не осталось свободной нагрузки для Tick-Off".to_string());
                }
                q
            }
        };

        if duty <= EPS {
            return Err(format!("Расчётная тепловая нагрузка ТО должна быть положительной (получено {duty:.4} кВт)"));
        }

        let th_out = match hot {
            ExchangerSide::Utility { utility_id } => self.find_utility(utility_id).unwrap().t_target,
            ExchangerSide::ProcessStream { .. } => match cp_h {
                Some(cp) => th_in - duty / cp,
                None => th_in,
            },
        };
        let tc_in = match cold {
            ExchangerSide::Utility { utility_id } => self.find_utility(utility_id).unwrap().t_supply,
            ExchangerSide::ProcessStream { .. } => match cp_c {
                Some(cp) => tc_out - duty / cp,
                None => tc_out,
            },
        };

        self.add_exchanger_explicit(name, hot, cold, duty, th_in, th_out, tc_in, tc_out, 0)
    }

    fn default_inlet_temp(&self, side: ExchangerSide) -> Result<f64, String> {
        match side {
            ExchangerSide::ProcessStream { stream_id, branch } => {
                let s = self
                    .find_stream(stream_id)
                    .ok_or_else(|| format!("Поток S{stream_id} не найден"))?;
                if let (Some(b), Some(sp)) = (branch, self.find_split(stream_id))
                    && sp.is_ranged()
                {
                    return Ok(sp.branch_temp_bounds(s, b).0);
                }
                Ok(s.t_supply())
            }
            ExchangerSide::Utility { utility_id } => self
                .find_utility(utility_id)
                .map(|u| u.t_supply)
                .ok_or_else(|| format!("Утилита U{utility_id} не найдена")),
        }
    }

    fn validate_side_exists(&self, side: ExchangerSide, is_hot_side: bool) -> Result<(), String> {
        match side {
            ExchangerSide::ProcessStream { stream_id, branch } => {
                if self.find_stream(stream_id).is_none() {
                    return Err(format!("Поток S{stream_id} не найден"));
                }
                let _ = self.branch_fraction(stream_id, branch)?;
                Ok(())
            }
            ExchangerSide::Utility { utility_id } => {
                let u = self
                    .find_utility(utility_id)
                    .ok_or_else(|| format!("Утилита U{utility_id} не найдена"))?;
                if is_hot_side && u.kind != UtilityKind::Hot {
                    return Err(format!(
                        "Утилита «{}» — холодная, её нельзя подключить к горячей стороне",
                        u.name
                    ));
                }
                if !is_hot_side && u.kind != UtilityKind::Cold {
                    return Err(format!(
                        "Утилита «{}» — горячая, её нельзя подключить к холодной стороне",
                        u.name
                    ));
                }
                Ok(())
            }
        }
    }

    fn side_h_and_cost(&self, side: ExchangerSide, default_cost: CostCorrelation) -> (f64, CostCorrelation) {
        match side {
            ExchangerSide::ProcessStream { stream_id, .. } => {
                if let Some(s) = self.find_stream(stream_id) {
                    (s.h.max(EPS), s.cost)
                } else {
                    (2.0, default_cost)
                }
            }
            ExchangerSide::Utility { utility_id } => {
                if let Some(u) = self.find_utility(utility_id) {
                    (u.h.max(EPS), u.cost)
                } else {
                    (2.0, default_cost)
                }
            }
        }
    }

    /// Evaluates the entire network using standard CRF annualization.
    pub fn evaluate(&self, cost_model: &CostModel) -> NetworkEvaluation {
        self.evaluate_with_pinches(cost_model, AnnualizationMode::StandardCrf, &[])
    }

    /// Evaluates the entire network using the selected capital annualization mode (`StandardCrf` vs `HintLegacy`).
    pub fn evaluate_with_mode(
        &self,
        cost_model: &CostModel,
        annualization_mode: AnnualizationMode,
    ) -> NetworkEvaluation {
        self.evaluate_with_pinches(cost_model, annualization_mode, &[])
    }

    /// Evaluates the entire network with all 7 HINT 2.2 `Run Status` checks (`FUN_00456eb0`),
    /// including additional / utility pinches (`extra_pinches_shifted`), out-of-range temperatures,
    /// and overlapping temperature intervals on the same stream/branch.
    pub fn evaluate_with_pinches(
        &self,
        cost_model: &CostModel,
        annualization_mode: AnnualizationMode,
        extra_pinches_shifted: &[f64],
    ) -> NetworkEvaluation {
        let pinch = analyze_pinch(&self.streams, self.dt_min);
        let t_hot_p = pinch.t_pinch_hot();
        let t_cold_p = pinch.t_pinch_cold();
        let has_active_pinch = pinch.q_hot_min > EPS && pinch.q_cold_min > EPS;

        // Deduplicated list of additional / utility pinches (excluding primary pinch)
        let mut aux_pinches_shifted: Vec<f64> = pinch
            .pinch_temperatures_shifted
            .iter()
            .skip(1)
            .copied()
            .collect();
        for &up in extra_pinches_shifted {
            let is_primary = pinch
                .pinch_temperatures_shifted
                .first()
                .map(|&p| (p - up).abs() < 1e-3)
                .unwrap_or(false);
            if !is_primary && !aux_pinches_shifted.iter().any(|&p| (p - up).abs() < 1e-3) {
                aux_pinches_shifted.push(up);
            }
        }

        let mut hx_results = Vec::with_capacity(self.exchangers.len());
        let mut all_issues = Vec::new();

        let mut total_recuperated = 0.0;
        let mut total_hot_util = 0.0;
        let mut total_cold_util = 0.0;
        let mut total_area = 0.0;
        let mut total_capex = 0.0;
        let mut total_opex = 0.0;
        let mut total_cross_pinch = 0.0;
        let mut total_util_penalty = 0.0;

        for hx in &self.exchangers {
            let kind = hx.kind();
            let mut issues = Vec::new();

            if !hx.is_solved {
                issues.push(HenIssue {
                    severity: IssueSeverity::Error,
                    exchanger_id: Some(hx.id),
                    stream_id: None,
                    code: "INDETERMINATE_SPEC".to_string(),
                    message: format!(
                        "ТО #{} («{}») не рассчитан: неопределённая или циклическая спецификация",
                        hx.id, hx.name
                    ),
                });
            }

            // 1. Validate stream/utility polarity & Rule #4: temperature bounds [T_min - 0.001, T_max + 0.001]
            if let ExchangerSide::ProcessStream { stream_id, branch } = hx.hot
                && let Some(s) = self.find_stream(stream_id)
            {
                if s.kind() != StreamKind::Hot {
                    issues.push(HenIssue {
                        severity: IssueSeverity::Error,
                        exchanger_id: Some(hx.id),
                        stream_id: Some(stream_id),
                        code: "WRONG_STREAM_KIND".to_string(),
                        message: format!("Поток S{stream_id} — холодный, его нельзя подключить к горячей стороне ТО"),
                    });
                } else if hx.is_solved {
                    let (b_start, b_end) = if let (Some(b), Some(sp)) = (branch, self.find_split(stream_id))
                        && sp.is_ranged()
                    {
                        sp.branch_temp_bounds(s, b)
                    } else {
                        (s.t_supply(), s.t_target())
                    };
                    let s_lo = b_start.min(b_end);
                    let s_hi = b_start.max(b_end);
                    let out_of_bounds = hx.t_hot_in < s_lo - 1e-3
                        || hx.t_hot_in > s_hi + 1e-3
                        || hx.t_hot_out < s_lo - 1e-3
                        || hx.t_hot_out > s_hi + 1e-3
                        || (!s.is_phase_change && hx.t_hot_out > hx.t_hot_in + 1e-3);
                    if out_of_bounds {
                        issues.push(HenIssue {
                            severity: IssueSeverity::Error,
                            exchanger_id: Some(hx.id),
                            stream_id: Some(stream_id),
                            code: "TEMP_OUT_OF_RANGE".to_string(),
                            message: format!(
                                "Температуры ТО #{} на горячем потоке S{} ({:.2} → {:.2}) выходят за диапазон [{:.2}, {:.2}]",
                                hx.id, stream_id, hx.t_hot_in, hx.t_hot_out, s_lo, s_hi
                            ),
                        });
                    }
                }
            }
            if let ExchangerSide::ProcessStream { stream_id, branch } = hx.cold
                && let Some(s) = self.find_stream(stream_id)
            {
                if s.kind() != StreamKind::Cold {
                    issues.push(HenIssue {
                        severity: IssueSeverity::Error,
                        exchanger_id: Some(hx.id),
                        stream_id: Some(stream_id),
                        code: "WRONG_STREAM_KIND".to_string(),
                        message: format!("Поток S{stream_id} — горячий, его нельзя подключить к холодной стороне ТО"),
                    });
                } else if hx.is_solved {
                    let (b_start, b_end) = if let (Some(b), Some(sp)) = (branch, self.find_split(stream_id))
                        && sp.is_ranged()
                    {
                        sp.branch_temp_bounds(s, b)
                    } else {
                        (s.t_supply(), s.t_target())
                    };
                    let s_lo = b_start.min(b_end);
                    let s_hi = b_start.max(b_end);
                    let out_of_bounds = hx.t_cold_in < s_lo - 1e-3
                        || hx.t_cold_in > s_hi + 1e-3
                        || hx.t_cold_out < s_lo - 1e-3
                        || hx.t_cold_out > s_hi + 1e-3
                        || (!s.is_phase_change && hx.t_cold_out < hx.t_cold_in - 1e-3);
                    if out_of_bounds {
                        issues.push(HenIssue {
                            severity: IssueSeverity::Error,
                            exchanger_id: Some(hx.id),
                            stream_id: Some(stream_id),
                            code: "TEMP_OUT_OF_RANGE".to_string(),
                            message: format!(
                                "Температуры ТО #{} на холодном потоке S{} ({:.2} → {:.2}) выходят за диапазон [{:.2}, {:.2}]",
                                hx.id, stream_id, hx.t_cold_in, hx.t_cold_out, s_lo, s_hi
                            ),
                        });
                    }
                }
            }

            // 2. Temperature driving forces & Second Law / ΔT_min checks (Rules #7 and #1)
            let dt_hot_end = hx.t_hot_in - hx.t_cold_out;
            let dt_cold_end = hx.t_hot_out - hx.t_cold_in;

            if hx.is_solved {
                if dt_hot_end <= EPS || dt_cold_end <= EPS {
                    issues.push(HenIssue {
                        severity: IssueSeverity::Error,
                        exchanger_id: Some(hx.id),
                        stream_id: None,
                        code: "TEMP_CROSSOVER".to_string(),
                        message: format!(
                            "Температурное пересечение в «{}»: ΔT_гор = {dt_hot_end:.2} K, ΔT_хол = {dt_cold_end:.2} K",
                            hx.name
                        ),
                    });
                } else {
                    let min_dt = dt_hot_end.min(dt_cold_end);
                    if min_dt + 1e-4 < self.dt_min {
                        issues.push(HenIssue {
                            severity: IssueSeverity::Warning,
                            exchanger_id: Some(hx.id),
                            stream_id: None,
                            code: "DT_MIN_VIOLATION".to_string(),
                            message: format!(
                                "Минимальный температурный напор в «{}» равен {min_dt:.2} K — ниже заданного ΔT_min ({:.2} K)",
                                hx.name, self.dt_min
                            ),
                        });
                    }
                }
            }

            // 3. Area, F_T, CAPEX (with exact area-dependent F_M,eff when cost_spec is set), OPEX
            let (h_hot, cost_h) = self.side_h_and_cost(hx.hot, cost_model.exchanger_cost);
            let (h_cold, cost_c) = self.side_h_and_cost(hx.cold, cost_model.exchanger_cost);
            let u_overall = 1.0 / (1.0 / h_hot + 1.0 / h_cold);

            let dt_lm = if hx.is_solved {
                lmtd(dt_hot_end, dt_cold_end)
            } else {
                None
            };
            let ft_factor = if hx.is_solved {
                shell_and_tube_ft(
                    hx.t_hot_in,
                    hx.t_hot_out,
                    hx.t_cold_in,
                    hx.t_cold_out,
                    hx.shells,
                )
            } else {
                None
            };

            if hx.is_solved && hx.shells > 0 && ft_factor.is_none() {
                issues.push(HenIssue {
                    severity: IssueSeverity::Error,
                    exchanger_id: Some(hx.id),
                    stream_id: None,
                    code: "FT_INFEASIBLE".to_string(),
                    message: format!(
                        "Аппарат 1–2 «{}» нереализуем с {} корп.; увеличьте число корпусов",
                        hx.name, hx.shells
                    ),
                });
            }

            let area = match (dt_lm, ft_factor) {
                (Some(lm), Some(ft)) if lm > EPS && ft > EPS && hx.duty > EPS => {
                    Some(hx.duty / (u_overall * ft * lm))
                }
                _ => None,
            };

            let corr = if let Some(ov) = hx.cost_override {
                ov
            } else if let (Some(cs), Some(a)) = (hx.cost_spec, area) {
                estimate_cost_correlation_by_spec(cs, Some(a))
                    .map(|est| est.correlation)
                    .unwrap_or(cost_model.exchanger_cost)
            } else {
                match kind {
                    ExchangerKind::Heater => cost_h,
                    ExchangerKind::Cooler => cost_c,
                    _ => cost_model.exchanger_cost,
                }
            };
            let capital_cost = match area {
                Some(a) if a > EPS => cost_model.lang_factor * (corr.a + corr.b * a.powf(corr.c)),
                _ => 0.0,
            };

            let operating_cost = if !hx.is_solved {
                0.0
            } else {
                match kind {
                    ExchangerKind::Heater => {
                        total_hot_util += hx.duty;
                        if let ExchangerSide::Utility { utility_id } = hx.hot {
                            self.find_utility(utility_id)
                                .map(|u| hx.duty * u.unit_cost)
                                .unwrap_or(0.0)
                        } else {
                            0.0
                        }
                    }
                    ExchangerKind::Cooler => {
                        total_cold_util += hx.duty;
                        if let ExchangerSide::Utility { utility_id } = hx.cold {
                            self.find_utility(utility_id)
                                .map(|u| hx.duty * u.unit_cost)
                                .unwrap_or(0.0)
                        } else {
                            0.0
                        }
                    }
                    ExchangerKind::Recuperative => {
                        total_recuperated += hx.duty;
                        0.0
                    }
                    ExchangerKind::Invalid => 0.0,
                }
            };

            // 4. Rule #2: Three Golden Rules across primary pinch AND additional/utility pinches
            let mut cross_pinch_heat = 0.0;
            let mut utility_pinch_penalty = 0.0;

            if hx.is_solved
                && has_active_pinch
                && let (Some(thp), Some(tcp)) = (t_hot_p, t_cold_p)
            {
                let q_h_above = heat_above_temp(hx.t_hot_in, hx.t_hot_out, hx.duty, thp);
                let q_c_above = heat_above_temp(hx.t_cold_out, hx.t_cold_in, hx.duty, tcp);

                match kind {
                    ExchangerKind::Recuperative => {
                        let cross = (q_h_above - q_c_above).max(0.0);
                        if cross > 1e-4 {
                            cross_pinch_heat = cross;
                            issues.push(HenIssue {
                                severity: IssueSeverity::Warning,
                                exchanger_id: Some(hx.id),
                                stream_id: None,
                                code: "CROSS_PINCH_MATCH".to_string(),
                                message: format!(
                                    "«{}» переносит {cross:.2} кВт тепла через пинч ({thp:.1} / {tcp:.1})",
                                    hx.name
                                ),
                            });
                        }
                    }
                    ExchangerKind::Cooler => {
                        if q_h_above > 1e-4 {
                            utility_pinch_penalty = q_h_above;
                            issues.push(HenIssue {
                                severity: IssueSeverity::Warning,
                                exchanger_id: Some(hx.id),
                                stream_id: None,
                                code: "COLD_UTILITY_ABOVE_PINCH".to_string(),
                                message: format!(
                                    "Холодильник «{}» отводит {q_h_above:.2} кВт выше горячего пинча ({thp:.1})",
                                    hx.name
                                ),
                            });
                        }
                    }
                    ExchangerKind::Heater => {
                        let q_c_below = (hx.duty - q_c_above).max(0.0);
                        if q_c_below > 1e-4 {
                            utility_pinch_penalty = q_c_below;
                            issues.push(HenIssue {
                                severity: IssueSeverity::Warning,
                                exchanger_id: Some(hx.id),
                                stream_id: None,
                                code: "HOT_UTILITY_BELOW_PINCH".to_string(),
                                message: format!(
                                    "Нагреватель «{}» подводит {q_c_below:.2} кВт ниже холодного пинча ({tcp:.1})",
                                    hx.name
                                ),
                            });
                        }
                    }
                    ExchangerKind::Invalid => {}
                }
            }

            // Check additional / utility pinches (HINT FUN_00456eb0 +0x53c)
            if hx.is_solved && kind == ExchangerKind::Recuperative {
                for &up_shifted in &aux_pinches_shifted {
                    let thp = up_shifted + self.dt_min / 2.0;
                    let tcp = up_shifted - self.dt_min / 2.0;
                    let q_h_above = heat_above_temp(hx.t_hot_in, hx.t_hot_out, hx.duty, thp);
                    let q_c_above = heat_above_temp(hx.t_cold_out, hx.t_cold_in, hx.duty, tcp);
                    let cross = (q_h_above - q_c_above).max(0.0);
                    if cross > 1e-2 {
                        issues.push(HenIssue {
                            severity: IssueSeverity::Warning,
                            exchanger_id: Some(hx.id),
                            stream_id: None,
                            code: "UTILITY_PINCH_CROSS".to_string(),
                            message: format!(
                                "ТО #{} («{}») переносит {cross:.2} кВт через дополнительный/утилитный пинч ({thp:.1} / {tcp:.1})",
                                hx.id, hx.name
                            ),
                        });
                    }
                }
            }

            if let Some(a) = area {
                total_area += a;
            }
            total_capex += capital_cost;
            total_opex += operating_cost;
            total_cross_pinch += cross_pinch_heat;
            total_util_penalty += utility_pinch_penalty;
            all_issues.extend(issues.clone());

            hx_results.push(ExchangerResult {
                exchanger_id: hx.id,
                name: hx.name.clone(),
                kind,
                duty: hx.duty,
                dt_hot_end,
                dt_cold_end,
                dt_lm,
                ft_factor,
                u_overall,
                area,
                capital_cost,
                operating_cost,
                cross_pinch_heat,
                utility_pinch_penalty,
                issues,
            });
        }

        // 5. Stream balances and unmatched temperature intervals
        let mut stream_statuses = Vec::with_capacity(self.streams.len());
        let mut all_complete = true;

        for s in &self.streams {
            let required = s.duty();
            let mut assigned = 0.0;
            let mut matched_ranges: Vec<(f64, f64)> = Vec::new();

            for hx in &self.exchangers {
                if !hx.is_solved {
                    continue;
                }
                if let ExchangerSide::ProcessStream { stream_id, .. } = hx.hot
                    && stream_id == s.id
                {
                    assigned += hx.duty;
                    matched_ranges.push((hx.t_hot_out.min(hx.t_hot_in), hx.t_hot_out.max(hx.t_hot_in)));
                }
                if let ExchangerSide::ProcessStream { stream_id, .. } = hx.cold
                    && stream_id == s.id
                {
                    assigned += hx.duty;
                    matched_ranges.push((hx.t_cold_in.min(hx.t_cold_out), hx.t_cold_in.max(hx.t_cold_out)));
                }
            }

            // Rule #6 (FUN_00456eb0): Check overlapping temperature intervals on each (stream_id, branch)
            if !s.is_phase_change {
                let mut per_branch: std::collections::BTreeMap<Option<usize>, Vec<(usize, f64, f64)>> =
                    std::collections::BTreeMap::new();
                for hx in &self.exchangers {
                    if !hx.is_solved {
                        continue;
                    }
                    if s.kind() == StreamKind::Hot {
                        if let ExchangerSide::ProcessStream { stream_id, branch } = hx.hot
                            && stream_id == s.id
                        {
                            per_branch
                                .entry(branch)
                                .or_default()
                                .push((hx.id, hx.t_hot_in, hx.t_hot_out));
                        }
                    } else if let ExchangerSide::ProcessStream { stream_id, branch } = hx.cold
                        && stream_id == s.id
                    {
                        per_branch
                            .entry(branch)
                            .or_default()
                            .push((hx.id, hx.t_cold_in, hx.t_cold_out));
                    }
                }
                for (_branch, mut segs) in per_branch {
                    if segs.len() < 2 {
                        continue;
                    }
                    if s.kind() == StreamKind::Hot {
                        // Hot stream flows from high T_in to low T_out
                        segs.sort_by(|a, b| b.1.total_cmp(&a.1));
                        for w in segs.windows(2) {
                            let (id_a, _in_a, out_a) = w[0];
                            let (id_b, in_b, _out_b) = w[1];
                            if out_a < in_b - 0.01 {
                                all_issues.push(HenIssue {
                                    severity: IssueSeverity::Error,
                                    exchanger_id: Some(id_b),
                                    stream_id: Some(s.id),
                                    code: "OVERLAPPING_INTERVALS".to_string(),
                                    message: format!(
                                        "Перекрытие температурных интервалов ТО #{id_a} и ТО #{id_b} на горячем потоке S{} ({out_a:.2} < {in_b:.2})",
                                        s.id
                                    ),
                                });
                            }
                        }
                    } else {
                        // Cold stream flows from low T_in to high T_out
                        segs.sort_by(|a, b| a.1.total_cmp(&b.1));
                        for w in segs.windows(2) {
                            let (id_a, _in_a, out_a) = w[0];
                            let (id_b, in_b, _out_b) = w[1];
                            if out_a > in_b + 0.01 {
                                all_issues.push(HenIssue {
                                    severity: IssueSeverity::Error,
                                    exchanger_id: Some(id_b),
                                    stream_id: Some(s.id),
                                    code: "OVERLAPPING_INTERVALS".to_string(),
                                    message: format!(
                                        "Перекрытие температурных интервалов ТО #{id_a} и ТО #{id_b} на холодном потоке S{} ({out_a:.2} > {in_b:.2})",
                                        s.id
                                    ),
                                });
                            }
                        }
                    }
                }
            }

            let over_assigned = assigned > required + 1e-3;
            let remaining = (required - assigned).max(0.0);
            let is_complete = !over_assigned && remaining <= 1e-3;
            if !is_complete {
                all_complete = false;
            }

            if over_assigned {
                all_issues.push(HenIssue {
                    severity: IssueSeverity::Error,
                    exchanger_id: None,
                    stream_id: Some(s.id),
                    code: "OVER_ASSIGNED_DUTY".to_string(),
                    message: format!(
                        "Потоку S{} («{}») назначено {assigned:.2} кВт > требуемых {required:.2} кВт",
                        s.id, s.name
                    ),
                });
            }

            let remaining_intervals = if s.is_phase_change || is_complete {
                Vec::new()
            } else {
                let s_lo = s.t_supply().min(s.t_target());
                let s_hi = s.t_supply().max(s.t_target());
                subtract_intervals(s_lo, s_hi, &matched_ranges)
            };

            stream_statuses.push(StreamNetworkStatus {
                stream_id: s.id,
                name: s.name.clone(),
                kind: s.kind(),
                required_duty: required,
                assigned_duty: assigned,
                remaining_duty: remaining,
                is_complete,
                over_assigned,
                remaining_intervals,
            });
        }

        let has_errors = all_issues.iter().any(|i| i.severity == IssueSeverity::Error);
        let total_capex_adjusted =
            cost_model.total_capital_with_mode(total_capex, annualization_mode);
        let total_annual_cost = total_opex
            + cost_model.annualized_capital_with_mode(total_capex, annualization_mode);

        NetworkEvaluation {
            dt_min: self.dt_min,
            pinch,
            exchangers: hx_results,
            streams: stream_statuses,
            total_recuperated_duty: total_recuperated,
            total_hot_utility: total_hot_util,
            total_cold_utility: total_cold_util,
            total_area,
            total_capital_cost: total_capex_adjusted,
            total_operating_cost: total_opex,
            total_annual_cost,
            total_cross_pinch_heat: total_cross_pinch,
            total_utility_pinch_penalty: total_util_penalty,
            total_pinch_penalty: total_cross_pinch + total_util_penalty,
            is_complete: all_complete,
            has_errors,
            issues: all_issues,
        }
    }

    /// HINT's **Remaining Problem Analysis** (`Heat Exchangers -> Remaining Problem`):
    /// builds the remaining unmatched stream segments and evaluates how much energy
    /// and area penalty the already-placed exchangers have introduced.
    pub fn remaining_problem_analysis(&self, cost_model: &CostModel) -> RemainingProblemResult {
        let eval = self.evaluate(cost_model);
        let original_area = compute_area_target(
            &self.streams,
            &eval.pinch,
            cost_model.hot_utility,
            cost_model.cold_utility,
        );

        let mut remaining_streams = Vec::new();
        let mut next_id = 1usize;

        for (s, status) in self.streams.iter().zip(eval.streams.iter()) {
            if status.remaining_duty <= 1e-3 {
                continue;
            }
            if s.is_phase_change {
                let signed_dh = match s.kind() {
                    StreamKind::Hot => -status.remaining_duty,
                    StreamKind::Cold => status.remaining_duty,
                };
                let mut rem = s.clone();
                rem.id = next_id;
                next_id += 1;
                rem.points = vec![
                    TempEnthalpyPoint {
                        temperature: s.t_supply(),
                        enthalpy: 0.0,
                    },
                    TempEnthalpyPoint {
                        temperature: s.t_target(),
                        enthalpy: signed_dh,
                    },
                ];
                remaining_streams.push(rem);
            } else if !status.remaining_intervals.is_empty() {
                // Use CP scaled if stream was partially split-matched.
                let total_rem_dt: f64 = status
                    .remaining_intervals
                    .iter()
                    .map(|(lo, hi)| hi - lo)
                    .sum();
                let cp = if total_rem_dt > EPS {
                    status.remaining_duty / total_rem_dt
                } else {
                    s.mcp().unwrap_or(0.0)
                };
                for &(lo, hi) in &status.remaining_intervals {
                    let q = cp * (hi - lo);
                    if q <= 1e-4 {
                        continue;
                    }
                    let (ts, tt, dh) = match s.kind() {
                        StreamKind::Hot => (hi, lo, -q),
                        StreamKind::Cold => (lo, hi, q),
                    };
                    let mut rem = Stream::linear(next_id, s.name.clone(), ts, tt, dh);
                    rem.h = s.h;
                    rem.cost = s.cost;
                    next_id += 1;
                    remaining_streams.push(rem);
                }
            }
        }

        let remaining_pinch = analyze_pinch(&remaining_streams, self.dt_min);
        let remaining_area = compute_area_target(
            &remaining_streams,
            &remaining_pinch,
            cost_model.hot_utility,
            cost_model.cold_utility,
        );

        let projected_q_hot = eval.total_hot_utility + remaining_pinch.q_hot_min;
        let projected_q_cold = eval.total_cold_utility + remaining_pinch.q_cold_min;
        let projected_area = eval.total_area + remaining_area.total_area;

        RemainingProblemResult {
            original_q_hot_min: eval.pinch.q_hot_min,
            original_q_cold_min: eval.pinch.q_cold_min,
            original_area_min: original_area.total_area,
            remaining_pinch,
            remaining_area_min: remaining_area.total_area,
            projected_q_hot,
            projected_q_cold,
            projected_area,
            energy_penalty_kw: (projected_q_hot - eval.pinch.q_hot_min).max(0.0),
            area_penalty_m2: projected_area - original_area.total_area,
        }
    }
}

/// Fraction of exchanger duty `duty` spanning `[t_low, t_high]` that lies strictly ABOVE `t_pinch`.
fn heat_above_temp(t_high: f64, t_low: f64, duty: f64, t_pinch: f64) -> f64 {
    let hi = t_high.max(t_low);
    let lo = t_high.min(t_low);
    if (hi - lo).abs() < EPS {
        // Isothermal stream at temperature `hi`.
        if hi > t_pinch + EPS {
            duty
        } else {
            0.0
        }
    } else if hi <= t_pinch + EPS {
        0.0
    } else if lo >= t_pinch - EPS {
        duty
    } else {
        duty * ((hi - t_pinch) / (hi - lo))
    }
}

/// Subtracts a set of covered temperature ranges from `[base_lo, base_hi]`.
fn subtract_intervals(base_lo: f64, base_hi: f64, covered: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut rem = vec![(base_lo, base_hi)];
    for &(c_lo, c_hi) in covered {
        if c_hi - c_lo <= EPS {
            continue;
        }
        let mut next = Vec::new();
        for (a, b) in rem {
            if c_hi <= a + EPS || c_lo >= b - EPS {
                next.push((a, b));
            } else {
                if c_lo > a + EPS {
                    next.push((a, c_lo));
                }
                if c_hi < b - EPS {
                    next.push((c_hi, b));
                }
            }
        }
        rem = next;
    }
    rem
}

/// One point on an individual heat exchanger's `T-Q` enthalpy profile
/// (HINT Dialog 273 `Enthalpy Profiles` & Kemper 2009 slides).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExchangerProfilePoint {
    pub q_kw: f64,
    pub t_hot: f64,
    pub t_cold: f64,
    pub dt: f64,
}

/// One heat exchanger overlaid as a segment on the Driving Force Plot (`Smith 2000, § 6.5.2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DfpExchangerSegment {
    pub exchanger_id: usize,
    pub name: String,
    pub kind: ExchangerKind,
    pub duty: f64,
    pub t_cold_1: f64,
    pub dt_1: f64,
    pub t_cold_2: f64,
    pub dt_2: f64,
}

impl HeatExchangerNetwork {
    /// Builds the `T-Q` temperature-enthalpy profile along a single heat exchanger
    /// (ordered from cold end `q = 0` to hot end `q = Q`), handling piecewise non-linear streams.
    pub fn exchanger_tq_profile(
        &self,
        exchanger_id: usize,
        steps: usize,
    ) -> Vec<ExchangerProfilePoint> {
        let Some(hx) = self.exchangers.iter().find(|e| e.id == exchanger_id) else {
            return Vec::new();
        };
        let n = steps.max(2);
        let hot_stream = match hx.hot {
            ExchangerSide::ProcessStream { stream_id, .. } => {
                self.streams.iter().find(|s| s.id == stream_id)
            }
            ExchangerSide::Utility { .. } => None,
        };
        let cold_stream = match hx.cold {
            ExchangerSide::ProcessStream { stream_id, .. } => {
                self.streams.iter().find(|s| s.id == stream_id)
            }
            ExchangerSide::Utility { .. } => None,
        };

        // Check whether streams are piecewise non-linear (> 2 points)
        let hot_nl = hot_stream.filter(|s| s.points.len() > 2);
        let cold_nl = cold_stream.filter(|s| s.points.len() > 2);

        let mut pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let f = i as f64 / n as f64;
            let q = f * hx.duty;

            let t_hot = if let Some(hs) = hot_nl {
                let h_out = hs.enthalpy_at_temp(hx.t_hot_out);
                let h_in = hs.enthalpy_at_temp(hx.t_hot_in);
                hs.temp_at_enthalpy(h_out + f * (h_in - h_out))
            } else {
                hx.t_hot_out + f * (hx.t_hot_in - hx.t_hot_out)
            };

            let t_cold = if let Some(cs) = cold_nl {
                let h_in = cs.enthalpy_at_temp(hx.t_cold_in);
                let h_out = cs.enthalpy_at_temp(hx.t_cold_out);
                cs.temp_at_enthalpy(h_in + f * (h_out - h_in))
            } else {
                hx.t_cold_in + f * (hx.t_cold_out - hx.t_cold_in)
            };

            pts.push(ExchangerProfilePoint {
                q_kw: q,
                t_hot,
                t_cold,
                dt: t_hot - t_cold,
            });
        }
        pts
    }

    /// Returns all placed exchangers projected as line segments onto the Driving Force Plot (`ΔT` vs `T_cold`).
    pub fn dfp_exchanger_segments(&self) -> Vec<DfpExchangerSegment> {
        self.exchangers
            .iter()
            .map(|hx| DfpExchangerSegment {
                exchanger_id: hx.id,
                name: hx.name.clone(),
                kind: hx.kind(),
                duty: hx.duty,
                t_cold_1: hx.t_cold_in,
                dt_1: hx.t_hot_out - hx.t_cold_in,
                t_cold_2: hx.t_cold_out,
                dt_2: hx.t_hot_in - hx.t_cold_out,
            })
            .collect()
    }

    /// Checks whether any recuperative heat exchanger connects streams in different Integrity Areas
    /// (mirrors HINT 2.2 `Errors` warning #4).
    pub fn check_integrity_area_warnings(
        &self,
        areas: &[crate::model::IntegrityArea],
    ) -> Vec<HenIssue> {
        if areas.is_empty() {
            return Vec::new();
        }
        let area_of = |stream_id: usize| -> Option<&crate::model::IntegrityArea> {
            areas.iter().find(|a| a.stream_ids.contains(&stream_id))
        };
        let mut warnings = Vec::new();
        for hx in &self.exchangers {
            if let (
                ExchangerSide::ProcessStream { stream_id: h_id, .. },
                ExchangerSide::ProcessStream { stream_id: c_id, .. },
            ) = (hx.hot, hx.cold)
                && let (Some(ah), Some(ac)) = (area_of(h_id), area_of(c_id))
                && ah.id != ac.id
            {
                warnings.push(HenIssue {
                    severity: IssueSeverity::Warning,
                    exchanger_id: Some(hx.id),
                    stream_id: None,
                    code: "CROSS_INTEGRITY_AREA".to_string(),
                    message: format!(
                        "ТО #{} ({}) соединяет потоки из разных зон целостности: «{}» и «{}»",
                        hx.id, hx.name, ah.name, ac.name
                    ),
                });
            }
        }
        warnings
    }
}

/// Outcome of rating a single heat exchanger at fixed `U·A` (HINT 2.2 `FUN_004265d0`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FixedUaSingleOutcome {
    pub duty: f64,
    pub t_hot_out: f64,
    pub t_cold_out: f64,
    pub lmtd: f64,
    pub ft_factor: f64,
    pub min_approach: f64,
    pub iterations: usize,
    pub converged: bool,
}

/// Per-exchanger rating result inside a fixed-`UA` network simulation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixedUaExchangerResult {
    pub id: usize,
    pub name: String,
    pub ua_kw_per_k: f64,
    pub duty: f64,
    pub t_hot_in: f64,
    pub t_hot_out: f64,
    pub t_cold_in: f64,
    pub t_cold_out: f64,
    pub lmtd: f64,
    pub ft_factor: f64,
    pub min_approach: f64,
    pub iterations: usize,
    pub converged: bool,
}

/// Complete fixed-`UA` off-design network simulation result (`FUN_004265d0` + outer convergence).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixedUaSimulationResult {
    pub exchangers: Vec<FixedUaExchangerResult>,
    pub calc_sequence: Vec<usize>,
    pub outer_iterations: usize,
    pub converged: bool,
    pub max_temp_residual: f64,
    pub total_recuperated_duty: f64,
    pub total_hot_utility: f64,
    pub total_cold_utility: f64,
    pub min_approach_k: f64,
    pub has_crossover: bool,
    pub evaluation: NetworkEvaluation,
}

/// Solves a single heat exchanger in **rating / simulation mode** at fixed `U·A` (`kW/K`),
/// matching HINT 2.2 `FUN_004265d0` (bisection up to 2,000 iterations) while extending it
/// to piecewise non-linear streams, split branch fractions, phase-change sides, and 1–2 multi-shell `F_T`.
///
/// - Pass `hot_stream = None` when the hot side is a Hot Utility with fixed `(t_hot_in, t_hot_out_fixed)`.
/// - Pass `cold_stream = None` when the cold side is a Cold Utility with fixed `(t_cold_in, t_cold_out_fixed)`.
#[allow(clippy::too_many_arguments)]
pub fn simulate_exchanger_fixed_ua(
    hot_stream: Option<&Stream>,
    cold_stream: Option<&Stream>,
    t_hot_in: f64,
    t_hot_out_fixed: f64,
    t_cold_in: f64,
    t_cold_out_fixed: f64,
    frac_h: f64,
    frac_c: f64,
    ua_target: f64,
    shells: u32,
) -> Result<FixedUaSingleOutcome, String> {
    if !ua_target.is_finite() || ua_target < 0.0 {
        return Err(format!("Некорректное значение UA = {ua_target}"));
    }
    let fh = frac_h.max(EPS);
    let fc = frac_c.max(EPS);

    let hot_fixed_t = match hot_stream {
        None => true,
        Some(s) => s.is_phase_change,
    };
    let cold_fixed_t = match cold_stream {
        None => true,
        Some(s) => s.is_phase_change,
    };

    let th_out_zero = match hot_stream {
        None => t_hot_out_fixed,
        Some(_) => t_hot_in,
    };
    let tc_out_zero = match cold_stream {
        None => t_cold_out_fixed,
        Some(_) => t_cold_in,
    };

    if ua_target <= EPS {
        let dt1 = th_out_zero - t_cold_in;
        let dt2 = t_hot_in - tc_out_zero;
        return Ok(FixedUaSingleOutcome {
            duty: 0.0,
            t_hot_out: th_out_zero,
            t_cold_out: tc_out_zero,
            lmtd: if dt1 > EPS && dt2 > EPS {
                lmtd(dt1, dt2).unwrap_or(0.0)
            } else {
                0.0
            },
            ft_factor: 1.0,
            min_approach: dt1.min(dt2),
            iterations: 0,
            converged: true,
        });
    }

    // Both sides have fixed temperatures (e.g. isothermal condensation against isothermal boiling,
    // or utility against isothermal process stream): analytical Q = UA * F_T * LMTD.
    if hot_fixed_t && cold_fixed_t {
        let dt1 = th_out_zero - t_cold_in;
        let dt2 = t_hot_in - tc_out_zero;
        if dt1 <= EPS || dt2 <= EPS {
            return Ok(FixedUaSingleOutcome {
                duty: 0.0,
                t_hot_out: th_out_zero,
                t_cold_out: tc_out_zero,
                lmtd: 0.0,
                ft_factor: 1.0,
                min_approach: dt1.min(dt2),
                iterations: 0,
                converged: false,
            });
        }
        let dtm = lmtd(dt1, dt2).unwrap_or(0.0);
        let ft = if shells > 0 {
            shell_and_tube_ft(t_hot_in, th_out_zero, t_cold_in, tc_out_zero, shells)
                .unwrap_or(1.0)
        } else {
            1.0
        };
        return Ok(FixedUaSingleOutcome {
            duty: ua_target * dtm * ft,
            t_hot_out: th_out_zero,
            t_cold_out: tc_out_zero,
            lmtd: dtm,
            ft_factor: ft,
            min_approach: dt1.min(dt2),
            iterations: 1,
            converged: true,
        });
    }

    // Check thermodynamic feasibility at Q -> 0+
    let dt1_zero = th_out_zero - t_cold_in;
    let dt2_zero = t_hot_in - tc_out_zero;
    if dt1_zero <= 1e-5 || dt2_zero <= 1e-5 {
        return Ok(FixedUaSingleOutcome {
            duty: 0.0,
            t_hot_out: th_out_zero,
            t_cold_out: tc_out_zero,
            lmtd: 0.0,
            ft_factor: 1.0,
            min_approach: dt1_zero.min(dt2_zero),
            iterations: 0,
            converged: true,
        });
    }

    // Tight upper bound Q_hi where at least one terminal approach reaches 0 K.
    let h_hot_in = hot_stream
        .filter(|s| !s.is_phase_change)
        .map(|s| s.enthalpy_at_temp_extrapolated(t_hot_in));
    let h_cold_in = cold_stream
        .filter(|s| !s.is_phase_change)
        .map(|s| s.enthalpy_at_temp_extrapolated(t_cold_in));

    let mut q_hi = f64::INFINITY;
    if let (Some(sh), Some(hh_in)) = (hot_stream.filter(|s| !s.is_phase_change), h_hot_in) {
        let hh_lim = sh.enthalpy_at_temp_extrapolated(t_cold_in);
        let q_max_h = fh * (hh_in - hh_lim).abs();
        if q_max_h > EPS {
            q_hi = q_hi.min(q_max_h);
        }
    }
    if let (Some(sc), Some(hc_in)) = (cold_stream.filter(|s| !s.is_phase_change), h_cold_in) {
        let hc_lim = sc.enthalpy_at_temp_extrapolated(t_hot_in);
        let q_max_c = fc * (hc_lim - hc_in).abs();
        if q_max_c > EPS {
            q_hi = q_hi.min(q_max_c);
        }
    }
    if !q_hi.is_finite() || q_hi <= EPS {
        return Ok(FixedUaSingleOutcome {
            duty: 0.0,
            t_hot_out: th_out_zero,
            t_cold_out: tc_out_zero,
            lmtd: lmtd(dt1_zero, dt2_zero).unwrap_or(0.0),
            ft_factor: 1.0,
            min_approach: dt1_zero.min(dt2_zero),
            iterations: 0,
            converged: true,
        });
    }

    let eval_q = |q: f64| -> (f64, f64, f64, f64, f64) {
        let th_out = match (hot_stream, h_hot_in) {
            (Some(sh), Some(hh_in)) => sh.temp_at_enthalpy_extrapolated(hh_in - q / fh),
            _ => th_out_zero,
        };
        let tc_out = match (cold_stream, h_cold_in) {
            (Some(sc), Some(hc_in)) => sc.temp_at_enthalpy_extrapolated(hc_in + q / fc),
            _ => tc_out_zero,
        };
        let dt1 = th_out - t_cold_in;
        let dt2 = t_hot_in - tc_out;
        if dt1 <= 1e-8 || dt2 <= 1e-8 {
            return (th_out, tc_out, 0.0, 0.0, f64::INFINITY);
        }
        let dtm = match lmtd(dt1, dt2) {
            Some(v) if v > 1e-9 => v,
            _ => return (th_out, tc_out, 0.0, 0.0, f64::INFINITY),
        };
        let ft = if shells > 0 {
            match shell_and_tube_ft(t_hot_in, th_out, t_cold_in, tc_out, shells) {
                Some(v) if v > 1e-5 => v,
                _ => return (th_out, tc_out, dtm, 0.0, f64::INFINITY),
            }
        } else {
            1.0
        };
        let ua_calc = q / (dtm * ft);
        (th_out, tc_out, dtm, ft, ua_calc)
    };

    // Monotone bisection on Q ∈ [0, q_hi], capped at 2000 iterations (FUN_004265d0).
    let mut lo = 0.0_f64;
    let mut hi = q_hi;
    let mut best_q = 0.0;
    let mut best_state: (f64, f64, f64, f64, f64) = (
        th_out_zero,
        tc_out_zero,
        lmtd(dt1_zero, dt2_zero).unwrap_or(0.0),
        1.0,
        0.0,
    );
    let mut iterations = 0usize;
    let mut converged = false;

    for iter in 1..=2000 {
        iterations = iter;
        let mid = 0.5 * (lo + hi);
        let state = eval_q(mid);
        best_q = mid;
        best_state = state;
        let ua_calc = state.4;

        if ua_calc.is_finite() {
            let rel_err = (ua_calc - ua_target).abs() / ua_target.max(1e-9);
            if rel_err < 1e-7 && (hi - lo) <= 1e-6 * q_hi.max(1.0) {
                converged = true;
                break;
            }
        }
        if (hi - lo) <= 1e-11 * q_hi.max(1.0) {
            converged = ua_calc.is_finite();
            break;
        }
        if ua_calc < ua_target {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    let (th_out, tc_out, dtm, ft, _) = best_state;
    let min_approach = (th_out - t_cold_in).min(t_hot_in - tc_out);
    Ok(FixedUaSingleOutcome {
        duty: best_q,
        t_hot_out: th_out,
        t_cold_out: tc_out,
        lmtd: dtm,
        ft_factor: ft.max(0.0),
        min_approach,
        iterations,
        converged,
    })
}

#[derive(Debug, Clone, Copy)]
enum SimInletSource {
    StreamSupply(usize),
    PrevExchangerHotOut(usize),
    PrevExchangerColdOut(usize),
    SplitUpstreamHot(usize),
    SplitUpstreamCold(usize),
    SplitMix(usize),
    UtilitySupply(usize),
}

struct SimTopology {
    hot_src: HashMap<usize, SimInletSource>,
    cold_src: HashMap<usize, SimInletSource>,
    split_up: HashMap<usize, Vec<usize>>,
    split_br: HashMap<usize, Vec<Option<usize>>>,
}

#[derive(Debug, Clone, Copy)]
struct SimHxState {
    th_in: f64,
    th_out: f64,
    tc_in: f64,
    tc_out: f64,
    duty: f64,
    lmtd: f64,
    ft: f64,
    iters: usize,
    conv: bool,
}

impl HeatExchangerNetwork {
    /// Extracts the design `U·A = Q / (F_T · ΔT_LM)` (`kW/K`) for every solved exchanger in the network.
    pub fn design_ua_map(&self) -> HashMap<usize, f64> {
        let mut map = HashMap::with_capacity(self.exchangers.len());
        for hx in &self.exchangers {
            let dt1 = hx.t_hot_out - hx.t_cold_in;
            let dt2 = hx.t_hot_in - hx.t_cold_out;
            if hx.is_solved && hx.duty > EPS && dt1 > EPS && dt2 > EPS {
                let dtm = lmtd(dt1, dt2).unwrap_or(EPS).max(EPS);
                let ft = if hx.shells > 0 {
                    shell_and_tube_ft(hx.t_hot_in, hx.t_hot_out, hx.t_cold_in, hx.t_cold_out, hx.shells)
                        .unwrap_or(1.0)
                        .max(1e-4)
                } else {
                    1.0
                };
                map.insert(hx.id, hx.duty / (dtm * ft));
            } else {
                map.insert(hx.id, 0.0);
            }
        }
        map
    }

    /// Builds upstream-to-downstream inlet provenance for every exchanger based on the current
    /// network layout (stream supply → upstream main → split branches → enthalpy mix → downstream main).
    fn build_simulation_topology(&self) -> SimTopology {
        let mut hot_src: HashMap<usize, SimInletSource> = HashMap::new();
        let mut cold_src: HashMap<usize, SimInletSource> = HashMap::new();
        let mut split_upstream_last: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut split_branch_last: HashMap<usize, Vec<Option<usize>>> = HashMap::new();

        // Utilities always enter at their supply temperature
        for hx in &self.exchangers {
            if let ExchangerSide::Utility { utility_id } = hx.hot {
                hot_src.insert(hx.id, SimInletSource::UtilitySupply(utility_id));
            }
            if let ExchangerSide::Utility { utility_id } = hx.cold {
                cold_src.insert(hx.id, SimInletSource::UtilitySupply(utility_id));
            }
        }

        for s in &self.streams {
            let is_hot = s.kind() == StreamKind::Hot;
            let sp = self.find_split(s.id);

            let mut main_hxs: Vec<&HeatExchanger> = self
                .exchangers
                .iter()
                .filter(|hx| {
                    if is_hot {
                        hx.hot == ExchangerSide::ProcessStream { stream_id: s.id, branch: None }
                    } else {
                        hx.cold == ExchangerSide::ProcessStream { stream_id: s.id, branch: None }
                    }
                })
                .collect();

            // Sort along flow direction: Hot descending by t_hot_in; Cold ascending by t_cold_in
            let sort_flow = |list: &mut Vec<&HeatExchanger>| {
                list.sort_by(|a, b| {
                    let cmp = if is_hot {
                        b.t_hot_in
                            .partial_cmp(&a.t_hot_in)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    } else {
                        a.t_cold_in
                            .partial_cmp(&b.t_cold_in)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    };
                    cmp.then_with(|| a.id.cmp(&b.id))
                });
            };
            sort_flow(&mut main_hxs);

            let src_map = if is_hot { &mut hot_src } else { &mut cold_src };
            let make_prev = |id: usize| {
                if is_hot {
                    SimInletSource::PrevExchangerHotOut(id)
                } else {
                    SimInletSource::PrevExchangerColdOut(id)
                }
            };

            if let Some(split) = sp {
                let t_split_boundary = split.t_from.unwrap_or_else(|| s.t_supply());
                let mut upstream_main = Vec::new();
                let mut downstream_main = Vec::new();
                for hx in main_hxs {
                    let t_in = if is_hot { hx.t_hot_in } else { hx.t_cold_in };
                    let is_up = if split.is_ranged() {
                        if is_hot {
                            t_in > t_split_boundary + 1e-3
                        } else {
                            t_in < t_split_boundary - 1e-3
                        }
                    } else if is_hot {
                        t_in >= s.t_supply() - 1e-3
                    } else {
                        t_in <= s.t_supply() + 1e-3
                    };
                    if is_up {
                        upstream_main.push(hx);
                    } else {
                        downstream_main.push(hx);
                    }
                }

                // Chain upstream main exchangers
                for (idx, hx) in upstream_main.iter().enumerate() {
                    if idx == 0 {
                        src_map.insert(hx.id, SimInletSource::StreamSupply(s.id));
                    } else {
                        src_map.insert(hx.id, make_prev(upstream_main[idx - 1].id));
                    }
                }
                if let Some(last_up) = upstream_main.last() {
                    split_upstream_last.insert(s.id, vec![last_up.id]);
                }

                // Chain each parallel branch
                let mut branch_last = vec![None; split.fractions.len()];
                for (b, slot) in branch_last.iter_mut().enumerate() {
                    let mut br_hxs: Vec<&HeatExchanger> = self
                        .exchangers
                        .iter()
                        .filter(|hx| {
                            if is_hot {
                                hx.hot
                                    == ExchangerSide::ProcessStream {
                                        stream_id: s.id,
                                        branch: Some(b),
                                    }
                            } else {
                                hx.cold
                                    == ExchangerSide::ProcessStream {
                                        stream_id: s.id,
                                        branch: Some(b),
                                    }
                            }
                        })
                        .collect();
                    sort_flow(&mut br_hxs);
                    for (idx, hx) in br_hxs.iter().enumerate() {
                        if idx == 0 {
                            let split_in = if upstream_main.is_empty() {
                                SimInletSource::StreamSupply(s.id)
                            } else if is_hot {
                                SimInletSource::SplitUpstreamHot(s.id)
                            } else {
                                SimInletSource::SplitUpstreamCold(s.id)
                            };
                            src_map.insert(hx.id, split_in);
                        } else {
                            src_map.insert(hx.id, make_prev(br_hxs[idx - 1].id));
                        }
                    }
                    *slot = br_hxs.last().map(|h| h.id);
                }
                split_branch_last.insert(s.id, branch_last);

                // Chain downstream main exchangers starting from enthalpy mixing node
                for (idx, hx) in downstream_main.iter().enumerate() {
                    if idx == 0 {
                        src_map.insert(hx.id, SimInletSource::SplitMix(s.id));
                    } else {
                        src_map.insert(hx.id, make_prev(downstream_main[idx - 1].id));
                    }
                }
            } else {
                for (idx, hx) in main_hxs.iter().enumerate() {
                    if idx == 0 {
                        src_map.insert(hx.id, SimInletSource::StreamSupply(s.id));
                    } else {
                        src_map.insert(hx.id, make_prev(main_hxs[idx - 1].id));
                    }
                }
            }
        }

        SimTopology {
            hot_src,
            cold_src,
            split_up: split_upstream_last,
            split_br: split_branch_last,
        }
    }

    /// Computes a natural upstream-to-downstream exchanger calculation order (`Calculation Sequence`),
    /// mirroring HINT 2.2's network traversal order for fixed-`UA` simulation.
    pub fn default_calc_sequence(&self) -> Vec<usize> {
        let SimTopology {
            hot_src,
            cold_src,
            split_up,
            split_br,
        } = self.build_simulation_topology();
        let ids: Vec<usize> = self.exchangers.iter().map(|e| e.id).collect();
        let mut indeg: HashMap<usize, usize> = ids.iter().map(|&id| (id, 0)).collect();
        let mut adj: HashMap<usize, Vec<usize>> = ids.iter().map(|&id| (id, Vec::new())).collect();

        let add_edge = |u: usize,
                        v: usize,
                        indeg: &mut HashMap<usize, usize>,
                        adj: &mut HashMap<usize, Vec<usize>>| {
            if u == v {
                return;
            }
            if let Some(list) = adj.get_mut(&u)
                && !list.contains(&v)
            {
                list.push(v);
                *indeg.entry(v).or_insert(0) += 1;
            }
        };

        for &id in &ids {
            for src in [hot_src.get(&id), cold_src.get(&id)].into_iter().flatten() {
                match *src {
                    SimInletSource::PrevExchangerHotOut(p)
                    | SimInletSource::PrevExchangerColdOut(p) => {
                        add_edge(p, id, &mut indeg, &mut adj);
                    }
                    SimInletSource::SplitUpstreamHot(sid)
                    | SimInletSource::SplitUpstreamCold(sid) => {
                        if let Some(ups) = split_up.get(&sid) {
                            for &p in ups {
                                add_edge(p, id, &mut indeg, &mut adj);
                            }
                        }
                    }
                    SimInletSource::SplitMix(sid) => {
                        if let Some(brs) = split_br.get(&sid) {
                            for p in brs.iter().flatten() {
                                add_edge(*p, id, &mut indeg, &mut adj);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        let mut ready: Vec<usize> = ids
            .iter()
            .copied()
            .filter(|id| indeg.get(id).copied().unwrap_or(0) == 0)
            .collect();
        ready.sort_unstable();
        let mut queue: VecDeque<usize> = ready.into();
        let mut seq = Vec::with_capacity(ids.len());

        while let Some(u) = queue.pop_front() {
            seq.push(u);
            if let Some(neighbors) = adj.get(&u) {
                let mut newly_ready = Vec::new();
                for &v in neighbors {
                    if let Some(d) = indeg.get_mut(&v)
                        && *d > 0
                    {
                        *d -= 1;
                        if *d == 0 {
                            newly_ready.push(v);
                        }
                    }
                }
                newly_ready.sort_unstable();
                for v in newly_ready {
                    queue.push_back(v);
                }
            }
        }

        // Append any exchangers inside thermal recycle cycles in deterministic ID order
        let mut remaining: Vec<usize> = ids
            .into_iter()
            .filter(|id| !seq.contains(id))
            .collect();
        remaining.sort_unstable();
        seq.extend(remaining);
        seq
    }

    /// Simulates the heat exchanger network in **off-design / rating mode** with fixed exchanger `U·A`
    /// (`FUN_004265d0` per unit + outer fixed-point convergence up to 200 passes).
    ///
    /// - `ua_overrides`: optional map `exchanger_id -> UA (kW/K)`. Any exchanger not present uses its
    ///   design `UA = Q / (F_T · ΔT_LM)` computed from the baseline network.
    /// - `calc_sequence`: optional user-defined exchanger traversal order (`id`s). If `None` or empty,
    ///   uses `default_calc_sequence()`.
    pub fn simulate_fixed_ua(
        &self,
        cost_model: &CostModel,
        annualization_mode: AnnualizationMode,
        extra_pinches_shifted: &[f64],
        ua_overrides: &HashMap<usize, f64>,
        calc_sequence: Option<&[usize]>,
    ) -> Result<(HeatExchangerNetwork, FixedUaSimulationResult), String> {
        let design_ua = self.design_ua_map();
        let default_seq = self.default_calc_sequence();

        let sequence: Vec<usize> = match calc_sequence {
            Some(custom) if !custom.is_empty() => {
                let mut seq: Vec<usize> = custom
                    .iter()
                    .copied()
                    .filter(|id| self.exchangers.iter().any(|e| e.id == *id))
                    .collect();
                for id in &default_seq {
                    if !seq.contains(id) {
                        seq.push(*id);
                    }
                }
                seq
            }
            _ => default_seq,
        };

        let SimTopology {
            hot_src,
            cold_src,
            split_up,
            split_br,
        } = self.build_simulation_topology();
        let mut sim_hen = self.clone();

        let mut state: HashMap<usize, SimHxState> = sim_hen
            .exchangers
            .iter()
            .map(|hx| {
                (
                    hx.id,
                    SimHxState {
                        th_in: hx.t_hot_in,
                        th_out: hx.t_hot_out,
                        tc_in: hx.t_cold_in,
                        tc_out: hx.t_cold_out,
                        duty: hx.duty,
                        lmtd: 0.0,
                        ft: 1.0,
                        iters: 0,
                        conv: true,
                    },
                )
            })
            .collect();

        let resolve_inlet = |src: SimInletSource, st: &HashMap<usize, SimHxState>| -> f64 {
            match src {
                SimInletSource::StreamSupply(sid) => {
                    sim_hen.find_stream(sid).map(|s| s.t_supply()).unwrap_or(0.0)
                }
                SimInletSource::UtilitySupply(uid) => {
                    sim_hen.find_utility(uid).map(|u| u.t_supply).unwrap_or(0.0)
                }
                SimInletSource::PrevExchangerHotOut(pid) => st.get(&pid).map(|v| v.th_out).unwrap_or(0.0),
                SimInletSource::PrevExchangerColdOut(pid) => st.get(&pid).map(|v| v.tc_out).unwrap_or(0.0),
                SimInletSource::SplitUpstreamHot(sid) => split_up
                    .get(&sid)
                    .and_then(|v| v.last())
                    .and_then(|pid| st.get(pid).map(|x| x.th_out))
                    .unwrap_or_else(|| sim_hen.find_stream(sid).map(|s| s.t_supply()).unwrap_or(0.0)),
                SimInletSource::SplitUpstreamCold(sid) => split_up
                    .get(&sid)
                    .and_then(|v| v.last())
                    .and_then(|pid| st.get(pid).map(|x| x.tc_out))
                    .unwrap_or_else(|| sim_hen.find_stream(sid).map(|s| s.t_supply()).unwrap_or(0.0)),
                SimInletSource::SplitMix(sid) => {
                    let Some(s) = sim_hen.find_stream(sid) else {
                        return 0.0;
                    };
                    let Some(sp) = sim_hen.find_split(sid) else {
                        return s.t_supply();
                    };
                    let is_hot = s.kind() == StreamKind::Hot;
                    let t_split_in = split_up
                        .get(&sid)
                        .and_then(|v| v.last())
                        .and_then(|pid| st.get(pid).map(|x| if is_hot { x.th_out } else { x.tc_out }))
                        .unwrap_or_else(|| s.t_supply());
                    let br_last = split_br.get(&sid);
                    let mut h_mix = 0.0;
                    for (b, &frac) in sp.fractions.iter().enumerate() {
                        let tb_out = br_last
                            .and_then(|list| list.get(b).copied().flatten())
                            .and_then(|pid| st.get(&pid).map(|x| if is_hot { x.th_out } else { x.tc_out }))
                            .unwrap_or(t_split_in);
                        h_mix += frac * s.enthalpy_at_temp_extrapolated(tb_out);
                    }
                    s.temp_at_enthalpy_extrapolated(h_mix)
                }
            }
        };

        let mut outer_iterations = 0usize;
        let mut converged = true;
        let mut max_temp_residual = 0.0_f64;

        for pass in 1..=200 {
            outer_iterations = pass;
            max_temp_residual = 0.0;
            let damping = if pass > 40 { 0.5 } else { 1.0 };

            for &hx_id in &sequence {
                let Some(hx) = self.exchangers.iter().find(|e| e.id == hx_id) else {
                    continue;
                };
                let ua_target = ua_overrides
                    .get(&hx_id)
                    .copied()
                    .unwrap_or_else(|| design_ua.get(&hx_id).copied().unwrap_or(0.0));

                let th_in = hot_src
                    .get(&hx_id)
                    .map(|&src| resolve_inlet(src, &state))
                    .unwrap_or(hx.t_hot_in);
                let tc_in = cold_src
                    .get(&hx_id)
                    .map(|&src| resolve_inlet(src, &state))
                    .unwrap_or(hx.t_cold_in);

                let (hot_stream, frac_h, th_out_fixed) = match hx.hot {
                    ExchangerSide::ProcessStream { stream_id, branch } => (
                        self.find_stream(stream_id),
                        self.branch_fraction(stream_id, branch).unwrap_or(1.0),
                        th_in,
                    ),
                    ExchangerSide::Utility { utility_id } => (
                        None,
                        1.0,
                        self.find_utility(utility_id)
                            .map(|u| u.t_target)
                            .unwrap_or(hx.t_hot_out),
                    ),
                };
                let (cold_stream, frac_c, tc_out_fixed) = match hx.cold {
                    ExchangerSide::ProcessStream { stream_id, branch } => (
                        self.find_stream(stream_id),
                        self.branch_fraction(stream_id, branch).unwrap_or(1.0),
                        tc_in,
                    ),
                    ExchangerSide::Utility { utility_id } => (
                        None,
                        1.0,
                        self.find_utility(utility_id)
                            .map(|u| u.t_target)
                            .unwrap_or(hx.t_cold_out),
                    ),
                };

                let out = simulate_exchanger_fixed_ua(
                    hot_stream,
                    cold_stream,
                    th_in,
                    th_out_fixed,
                    tc_in,
                    tc_out_fixed,
                    frac_h,
                    frac_c,
                    ua_target,
                    hx.shells,
                )?;

                let prev = state.get(&hx_id).copied().unwrap_or(SimHxState {
                    th_in,
                    th_out: out.t_hot_out,
                    tc_in,
                    tc_out: out.t_cold_out,
                    duty: out.duty,
                    lmtd: out.lmtd,
                    ft: out.ft_factor,
                    iters: out.iterations,
                    conv: out.converged,
                });

                let new_th_out = prev.th_out + damping * (out.t_hot_out - prev.th_out);
                let new_tc_out = prev.tc_out + damping * (out.t_cold_out - prev.tc_out);
                let res = (th_in - prev.th_in)
                    .abs()
                    .max((new_th_out - prev.th_out).abs())
                    .max((tc_in - prev.tc_in).abs())
                    .max((new_tc_out - prev.tc_out).abs());
                if res > max_temp_residual {
                    max_temp_residual = res;
                }

                state.insert(
                    hx_id,
                    SimHxState {
                        th_in,
                        th_out: new_th_out,
                        tc_in,
                        tc_out: new_tc_out,
                        duty: out.duty,
                        lmtd: out.lmtd,
                        ft: out.ft_factor,
                        iters: out.iterations,
                        conv: out.converged,
                    },
                );
            }

            if max_temp_residual < 1e-4 {
                converged = true;
                break;
            }
            converged = false;
        }

        // Write simulated temperatures & duties back onto `sim_hen`
        let mut ex_results = Vec::with_capacity(sim_hen.exchangers.len());
        let mut min_approach_k = f64::INFINITY;
        let mut has_crossover = false;

        for hx in &mut sim_hen.exchangers {
            if let Some(&st) = state.get(&hx.id) {
                hx.t_hot_in = st.th_in;
                hx.t_hot_out = st.th_out;
                hx.t_cold_in = st.tc_in;
                hx.t_cold_out = st.tc_out;
                hx.duty = st.duty;
                hx.spec = None;
                hx.is_solved = st.conv;

                let ua_val = ua_overrides
                    .get(&hx.id)
                    .copied()
                    .unwrap_or_else(|| design_ua.get(&hx.id).copied().unwrap_or(0.0));
                let approach = (st.th_out - st.tc_in).min(st.th_in - st.tc_out);
                if approach < min_approach_k {
                    min_approach_k = approach;
                }
                if approach <= EPS {
                    has_crossover = true;
                }
                ex_results.push(FixedUaExchangerResult {
                    id: hx.id,
                    name: hx.name.clone(),
                    ua_kw_per_k: ua_val,
                    duty: st.duty,
                    t_hot_in: st.th_in,
                    t_hot_out: st.th_out,
                    t_cold_in: st.tc_in,
                    t_cold_out: st.tc_out,
                    lmtd: st.lmtd,
                    ft_factor: st.ft,
                    min_approach: approach,
                    iterations: st.iters,
                    converged: st.conv,
                });
            }
        }

        // Update simulated split mixing temperatures on `sim_hen`
        for sp in &mut sim_hen.splits {
            let sid = sp.stream_id;
            let Some(s) = self.find_stream(sid) else {
                continue;
            };
            let is_hot = s.kind() == StreamKind::Hot;
            let t_split_in = split_up
                .get(&sid)
                .and_then(|v| v.last())
                .and_then(|pid| state.get(pid).map(|x| if is_hot { x.th_out } else { x.tc_out }))
                .unwrap_or_else(|| s.t_supply());
            if sp.is_ranged() {
                sp.t_from = Some(t_split_in);
                let br_last = split_br.get(&sid);
                let mut t_tos = Vec::with_capacity(sp.fractions.len());
                for b in 0..sp.fractions.len() {
                    let tb = br_last
                        .and_then(|list| list.get(b).copied().flatten())
                        .and_then(|pid| state.get(&pid).map(|x| if is_hot { x.th_out } else { x.tc_out }))
                        .unwrap_or(t_split_in);
                    t_tos.push(tb);
                }
                sp.t_to_branches = t_tos;
                sp.t_mix = Some(sp.compute_t_mix(s));
            }
        }

        let evaluation = sim_hen.evaluate_with_pinches(cost_model, annualization_mode, extra_pinches_shifted);
        if !min_approach_k.is_finite() {
            min_approach_k = 0.0;
        }
        let result = FixedUaSimulationResult {
            exchangers: ex_results,
            calc_sequence: sequence,
            outer_iterations,
            converged,
            max_temp_residual,
            total_recuperated_duty: evaluation.total_recuperated_duty,
            total_hot_utility: evaluation.total_hot_utility,
            total_cold_utility: evaluation.total_cold_utility,
            min_approach_k,
            has_crossover,
            evaluation,
        };
        Ok((sim_hen, result))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::targeting::UtilitySpec;

    /// Builds a textbook MER (Maximum Energy Recovery) network with stream splitting
    /// for the classic 4-stream Linnhoff problem:
    /// H1: 180 -> 80°C (CP=2, -200 kW), H2: 150 -> 40°C (CP=4, -440 kW)
    /// C1: 60 -> 180°C (CP=3, +360 kW), C2: 30 -> 130°C (CP=2.6, +260 kW)
    /// ΔT_min = 10°C -> Pinch = 150°C / 140°C, Q_H,min = 60 kW, Q_C,min = 80 kW.
    ///
    /// Above pinch (150/140):
    ///   - E1 (Recuperative): H1 (180->150, 60 kW) x C1 (140->160, 60 kW)
    ///   - Heater-1: Steam (220°C) x C1 (160->180, 60 kW)
    ///
    /// Below pinch (150/140) — split H2 (0.35 / 0.65) and C1 (140/240, 100/240):
    ///   - E2: H2[1] (CP=2.6, 150->50, 260 kW) x C2 (30->130, 260 kW) -> ΔT = 20 K everywhere!
    ///   - E3: H1 (CP=2.0, 150->80, 140 kW) x C1[0] (CP=1.75, 60->140, 140 kW) -> ΔT = 10 / 20 K!
    ///   - E4: H2[0] (CP=1.4, 150->78.57, 100 kW) x C1[1] (CP=1.25, 60->140, 100 kW) -> ΔT = 10 / 18.57 K!
    ///   - Cooler-1: mixed H2 (60->40, 80 kW) x CW (15->25°C) -> completes H2!
    #[test]
    fn mer_network_for_classic_4_stream_problem_achieves_zero_pinch_penalty() {
        let streams = vec![
            Stream::linear(1, "H1", 180.0, 80.0, -200.0),
            Stream::linear(2, "H2", 150.0, 40.0, -440.0),
            Stream::linear(3, "C1", 60.0, 180.0, 360.0),
            Stream::linear(4, "C2", 30.0, 130.0, 260.0),
        ];

        let mut hen = HeatExchangerNetwork::new(streams, 10.0);
        hen.add_utility(Utility::hot(1, "Steam", 220.0, 220.0, 2.0, 120.0));
        hen.add_utility(Utility::cold(2, "CW", 15.0, 25.0, 2.0, 20.0));

        // Split H2 (35% / 65%) and C1 (140/240 and 100/240) below pinch to satisfy CP rules & ΔT_min!
        let h2_split = StreamSplit::new(2, vec![0.35, 0.65]).unwrap();
        let c1_split = StreamSplit::new(3, vec![140.0 / 240.0, 100.0 / 240.0]).unwrap();
        hen.set_split(h2_split.clone()).unwrap();
        hen.set_split(c1_split).unwrap();

        // Above pinch
        hen.place_above_pinch(
            "E1",
            ExchangerSide::ProcessStream { stream_id: 1, branch: None },
            ExchangerSide::ProcessStream { stream_id: 3, branch: None },
            None,
            None,
            ExchangerSpec::TickOff, // 60 kW: H1 180->150, C1 140->160
        )
        .unwrap();
        hen.place_above_pinch(
            "Heater-1",
            ExchangerSide::Utility { utility_id: 1 },
            ExchangerSide::ProcessStream { stream_id: 3, branch: None },
            None,
            Some(160.0),
            ExchangerSpec::ColdOutletTemp(180.0), // 60 kW
        )
        .unwrap();

        // Below pinch
        hen.place_below_pinch(
            "E2",
            ExchangerSide::ProcessStream { stream_id: 2, branch: Some(1) },
            ExchangerSide::ProcessStream { stream_id: 4, branch: None },
            Some(150.0),
            Some(130.0),
            ExchangerSpec::Duty(260.0), // H2[1] 150->50, C2 30->130
        )
        .unwrap();
        hen.place_below_pinch(
            "E3",
            ExchangerSide::ProcessStream { stream_id: 1, branch: None },
            ExchangerSide::ProcessStream { stream_id: 3, branch: Some(0) },
            Some(150.0),
            Some(140.0),
            ExchangerSpec::Duty(140.0), // H1 150->80, C1[0] 60->140
        )
        .unwrap();
        hen.place_below_pinch(
            "E4",
            ExchangerSide::ProcessStream { stream_id: 2, branch: Some(0) },
            ExchangerSide::ProcessStream { stream_id: 3, branch: Some(1) },
            Some(150.0),
            Some(140.0),
            ExchangerSpec::Duty(100.0), // H2[0] 150->78.571, C1[1] 60->140
        )
        .unwrap();

        // Mix H2 branches back together (78.571°C * 0.35 + 50°C * 0.65 = 60.0°C exactly!)
        let t_h2_0_out = hen.exchangers.last().unwrap().t_hot_out;
        let t_h2_mix = h2_split.mix_temperature(&[t_h2_0_out, 50.0]).unwrap();
        assert!((t_h2_mix - 60.0).abs() < 1e-6);

        hen.place_from_inlets(
            "Cooler-1",
            ExchangerSide::ProcessStream { stream_id: 2, branch: None },
            ExchangerSide::Utility { utility_id: 2 },
            Some(t_h2_mix),
            None,
            ExchangerSpec::HotOutletTemp(40.0), // 80 kW
        )
        .unwrap();

        let cost = CostModel {
            hot_utility: Some(UtilitySpec {
                t_supply: 220.0,
                t_target: 220.0,
                h: 2.0,
                unit_cost: 120.0,
            }),
            cold_utility: Some(UtilitySpec {
                t_supply: 15.0,
                t_target: 25.0,
                h: 2.0,
                unit_cost: 20.0,
            }),
            ..CostModel::default()
        };

        let eval = hen.evaluate(&cost);
        assert!(eval.is_complete, "issues: {:?}", eval.issues);
        assert!(!eval.has_errors, "errors: {:?}", eval.issues);
        assert!(eval.issues.is_empty(), "unexpected warnings: {:?}", eval.issues);
        assert!((eval.total_hot_utility - 60.0).abs() < 1e-6);
        assert!((eval.total_cold_utility - 80.0).abs() < 1e-6);
        assert!((eval.total_recuperated_duty - 560.0).abs() < 1e-6);
        assert!(eval.total_pinch_penalty.abs() < 1e-6);

        let rpa = hen.remaining_problem_analysis(&cost);
        assert!(rpa.energy_penalty_kw.abs() < 1e-6);
        assert!(rpa.projected_area >= rpa.original_area_min - 1e-4);
    }

    /// Verifies the Fundamental Pinch Energy Penalty Theorem:
    /// placing a cross-pinch match of 60 kW increases BOTH hot and cold utilities by +60 kW,
    /// and Remaining Problem Analysis predicts the exact +60 kW energy penalty immediately!
    #[test]
    fn cross_pinch_match_and_remaining_problem_analysis_detect_exact_penalty() {
        let streams = vec![
            Stream::linear(1, "H1", 180.0, 80.0, -200.0),
            Stream::linear(2, "H2", 150.0, 40.0, -440.0),
            Stream::linear(3, "C1", 60.0, 180.0, 360.0),
            Stream::linear(4, "C2", 30.0, 130.0, 260.0),
        ];
        let mut hen = HeatExchangerNetwork::new(streams, 10.0);

        // Deliberate pinch violation: match H1 (180->150, 60 kW ABOVE pinch) with C2 (30->53.08, BELOW pinch)
        hen.place_from_inlets(
            "Bad-Cross-Pinch",
            ExchangerSide::ProcessStream { stream_id: 1, branch: None },
            ExchangerSide::ProcessStream { stream_id: 4, branch: None },
            Some(180.0),
            Some(30.0),
            ExchangerSpec::Duty(60.0),
        )
        .unwrap();

        let cost = CostModel::default();
        let eval = hen.evaluate(&cost);
        assert!(!eval.has_errors);
        assert!((eval.total_cross_pinch_heat - 60.0).abs() < 1e-6);
        assert!(eval.issues.iter().any(|i| i.code == "CROSS_PINCH_MATCH"));

        let rpa = hen.remaining_problem_analysis(&cost);
        assert!(
            (rpa.energy_penalty_kw - 60.0).abs() < 1e-4,
            "Expected +60 kW penalty in RPA, got {}",
            rpa.energy_penalty_kw
        );
    }

    #[test]
    fn detects_temperature_crossover_and_utility_pinch_violations() {
        let streams = vec![
            Stream::linear(1, "H1", 180.0, 80.0, -200.0),
            Stream::linear(2, "H2", 150.0, 40.0, -440.0),
            Stream::linear(3, "C1", 60.0, 180.0, 360.0),
            Stream::linear(4, "C2", 30.0, 130.0, 260.0),
        ];
        let mut hen = HeatExchangerNetwork::new(streams, 10.0);
        hen.add_utility(Utility::hot(1, "Steam", 220.0, 220.0, 2.0, 120.0));
        hen.add_utility(Utility::cold(2, "CW", 15.0, 25.0, 2.0, 20.0));

        // 1. Cooler placed ABOVE pinch on H1 (180->150, 60 kW) -> COLD_UTILITY_ABOVE_PINCH
        hen.place_from_inlets(
            "Bad-Cooler",
            ExchangerSide::ProcessStream { stream_id: 1, branch: None },
            ExchangerSide::Utility { utility_id: 2 },
            Some(180.0),
            None,
            ExchangerSpec::HotOutletTemp(150.0),
        )
        .unwrap();

        // 2. Heater placed BELOW pinch on C2 (30->80, 130 kW) -> HOT_UTILITY_BELOW_PINCH
        hen.place_from_inlets(
            "Bad-Heater",
            ExchangerSide::Utility { utility_id: 1 },
            ExchangerSide::ProcessStream { stream_id: 4, branch: None },
            None,
            Some(30.0),
            ExchangerSpec::ColdOutletTemp(80.0),
        )
        .unwrap();

        // 3. Physically impossible temperature crossover (H2 150->90 vs C1 140->220)
        hen.add_exchanger_explicit(
            "Impossible-HX",
            ExchangerSide::ProcessStream { stream_id: 2, branch: None },
            ExchangerSide::ProcessStream { stream_id: 3, branch: None },
            240.0,
            150.0,
            90.0,
            140.0,
            220.0,
            0,
        )
        .unwrap();

        let eval = hen.evaluate(&CostModel::default());
        assert!(eval.has_errors);
        assert!(eval.issues.iter().any(|i| i.code == "COLD_UTILITY_ABOVE_PINCH"));
        assert!(eval.issues.iter().any(|i| i.code == "HOT_UTILITY_BELOW_PINCH"));
        assert!(eval.issues.iter().any(|i| i.code == "TEMP_CROSSOVER"));
        assert!((eval.total_utility_pinch_penalty - (60.0 + 130.0)).abs() < 1e-4);
    }

    #[test]
    fn stream_split_and_mixing_temperature_calculation() {
        let split = StreamSplit::new(9, vec![0.3, 0.7]).unwrap();
        let t_mix = split.mix_temperature(&[100.0, 80.0]).unwrap();
        assert!((t_mix - 86.0).abs() < 1e-6);
    }

    #[test]
    fn shell_and_tube_ft_behaves_correctly() {
        // Pure countercurrent -> 1.0
        assert_eq!(shell_and_tube_ft(180.0, 120.0, 80.0, 140.0, 0), Some(1.0));
        // Isothermal condensation -> 1.0 even for 1-2 shell
        assert_eq!(shell_and_tube_ft(100.0, 100.0, 40.0, 80.0, 1), Some(1.0));
        // Mild temperature cross (t_c_out=140 > t_h_out=120): 1 shell fails, 2 shells succeed!
        assert!(shell_and_tube_ft(180.0, 120.0, 80.0, 140.0, 1).is_none());
        let ft_2 = shell_and_tube_ft(180.0, 120.0, 80.0, 140.0, 2).unwrap();
        assert!(ft_2 > 0.75 && ft_2 < 1.0, "got ft_2={ft_2}");
    }

    #[test]
    fn parametric_solver_handles_all_4_modes_linked_exchangers_and_partial_decoupling() {
        // H1: 200 -> 60, CP=2 (Q=280); C1: 40 -> 180, CP=2 (Q=280)
        let streams = vec![
            Stream::linear(1, "H1", 200.0, 60.0, -280.0),
            Stream::linear(2, "C1", 40.0, 180.0, 280.0),
        ];
        let mut hen = HeatExchangerNetwork::new(streams, 10.0);
        hen.add_utility(Utility::hot(1, "Steam", 240.0, 240.0, 2.0, 100.0));
        hen.add_utility(Utility::cold(2, "CW", 15.0, 25.0, 2.0, 20.0));

        // E1 (Mode 1: UserTemperatures): H1 from supply 200 -> user 150 (Q=100), C1 outlet = boundary 180 -> C1_in = 130
        let (e1, issues1) = hen
            .add_parametric_exchanger(
                "E1",
                ExchangerSide::ProcessStream { stream_id: 1, branch: None },
                ExchangerSide::ProcessStream { stream_id: 2, branch: None },
                ParametricExchangerSpec {
                    mode: ExchangerSpecMode::UserTemperatures,
                    user_duty: 0.0,
                    t_hot_in: TempEndpointSpec::StreamBoundary,
                    t_hot_out: TempEndpointSpec::UserValue(150.0),
                    t_cold_in: TempEndpointSpec::Calculated,
                    t_cold_out: TempEndpointSpec::StreamBoundary,
                },
                0,
                &[],
            )
            .unwrap();
        assert!(issues1.is_empty());
        assert!((hen.exchangers[0].duty - 100.0).abs() < 1e-6);
        assert!((hen.exchangers[0].t_cold_in - 130.0).abs() < 1e-6);

        // E2 (Mode 0: UserEnthalpy Q=80): linked to E1 on both sides (H1: 150->110, C1: 90->130)
        let (e2, issues2) = hen
            .add_parametric_exchanger(
                "E2",
                ExchangerSide::ProcessStream { stream_id: 1, branch: None },
                ExchangerSide::ProcessStream { stream_id: 2, branch: None },
                ParametricExchangerSpec {
                    mode: ExchangerSpecMode::UserEnthalpy,
                    user_duty: 80.0,
                    t_hot_in: TempEndpointSpec::LinkedExchanger(e1),
                    t_hot_out: TempEndpointSpec::Calculated,
                    t_cold_in: TempEndpointSpec::Calculated,
                    t_cold_out: TempEndpointSpec::LinkedExchanger(e1),
                },
                0,
                &[],
            )
            .unwrap();
        assert!(issues2.is_empty());
        assert!((hen.exchangers[1].t_hot_in - 150.0).abs() < 1e-6);
        assert!((hen.exchangers[1].t_hot_out - 110.0).abs() < 1e-6);
        assert!((hen.exchangers[1].t_cold_in - 90.0).abs() < 1e-6);
        assert!((hen.exchangers[1].t_cold_out - 130.0).abs() < 1e-6);

        // E3 (Mode 3: ExhaustHot): automatically picks up remaining 280 - 180 = 100 kW, linked to E2 (H1: 110->60, C1: 40->90)
        let (_e3, issues3) = hen
            .add_parametric_exchanger(
                "E3",
                ExchangerSide::ProcessStream { stream_id: 1, branch: None },
                ExchangerSide::ProcessStream { stream_id: 2, branch: None },
                ParametricExchangerSpec {
                    mode: ExchangerSpecMode::ExhaustHot,
                    user_duty: 0.0,
                    t_hot_in: TempEndpointSpec::LinkedExchanger(e2),
                    t_hot_out: TempEndpointSpec::Calculated,
                    t_cold_in: TempEndpointSpec::StreamBoundary,
                    t_cold_out: TempEndpointSpec::Calculated,
                },
                0,
                &[],
            )
            .unwrap();
        assert!(issues3.is_empty());
        assert!((hen.exchangers[2].duty - 100.0).abs() < 1e-6);
        assert!((hen.exchangers[2].t_hot_out - 60.0).abs() < 1e-6);
        assert!((hen.exchangers[2].t_cold_out - 90.0).abs() < 1e-6);

        let eval = hen.evaluate(&CostModel::default());
        assert!(eval.is_complete);
        assert!(!eval.has_errors);
        assert!(eval.issues.is_empty(), "unexpected issues: {:?}", eval.issues);
    }

    #[test]
    fn parametric_solver_detects_circular_indeterminate_and_run_status_rules_4_and_6() {
        let streams = vec![
            Stream::linear(1, "H1", 200.0, 100.0, -200.0),
            Stream::linear(2, "C1", 50.0, 150.0, 200.0),
        ];
        let mut hen = HeatExchangerNetwork::new(streams, 10.0);

        // Two exchangers with overlapping intervals on H1 (200->140 and 160->110) AND out-of-range C1 (50->170 > 150)
        hen.add_exchanger_explicit(
            "E1",
            ExchangerSide::ProcessStream { stream_id: 1, branch: None },
            ExchangerSide::ProcessStream { stream_id: 2, branch: None },
            120.0,
            200.0,
            140.0,
            50.0,
            110.0,
            0,
        )
        .unwrap();
        hen.add_exchanger_explicit(
            "E2",
            ExchangerSide::ProcessStream { stream_id: 1, branch: None },
            ExchangerSide::ProcessStream { stream_id: 2, branch: None },
            100.0,
            160.0,
            110.0,
            120.0,
            170.0,
            0,
        )
        .unwrap();

        let eval = hen.evaluate(&CostModel::default());
        assert!(eval.issues.iter().any(|i| i.code == "OVERLAPPING_INTERVALS"));
        assert!(eval.issues.iter().any(|i| i.code == "TEMP_OUT_OF_RANGE"));

        // Circular ExhaustHot pair must produce INDETERMINATE_SPEC
        let mut hen2 = HeatExchangerNetwork::new(
            vec![
                Stream::linear(1, "H1", 200.0, 100.0, -200.0),
                Stream::linear(2, "C1", 50.0, 150.0, 200.0),
            ],
            10.0,
        );
        let spec_exhaust = ParametricExchangerSpec {
            mode: ExchangerSpecMode::ExhaustHot,
            user_duty: 0.0,
            t_hot_in: TempEndpointSpec::StreamBoundary,
            t_hot_out: TempEndpointSpec::Calculated,
            t_cold_in: TempEndpointSpec::StreamBoundary,
            t_cold_out: TempEndpointSpec::Calculated,
        };
        let _ = hen2.add_parametric_exchanger(
            "A",
            ExchangerSide::ProcessStream { stream_id: 1, branch: None },
            ExchangerSide::ProcessStream { stream_id: 2, branch: None },
            spec_exhaust,
            0,
            &[],
        );
        let (_, issues) = hen2
            .add_parametric_exchanger(
                "B",
                ExchangerSide::ProcessStream { stream_id: 1, branch: None },
                ExchangerSide::ProcessStream { stream_id: 2, branch: None },
                spec_exhaust,
                0,
                &[],
            )
            .unwrap();
        assert_eq!(issues.len(), 2);
        assert!(issues.iter().all(|i| i.code == "INDETERMINATE_SPEC"));
    }

    #[test]
    fn ranged_4_segment_split_enthalpy_tmix_and_auto_calculate_temperatures() {
        // Non-linear hot stream H1: 200 -> 140 (CP=2, -120 kW), 140 -> 60 (CP=4, -320 kW) => total -440 kW
        let h1 = Stream::piecewise(
            1,
            "H1-NL",
            vec![
                TempEnthalpyPoint { temperature: 200.0, enthalpy: 0.0 },
                TempEnthalpyPoint { temperature: 140.0, enthalpy: -120.0 },
                TempEnthalpyPoint { temperature: 60.0, enthalpy: -440.0 },
            ],
        );
        // Cold stream C1: 30 -> 180, CP=3 (Q=450)
        let c1 = Stream::linear(2, "C1", 30.0, 180.0, 450.0);

        // Split H1 from T_from = 160°C with branch 0 (40%) -> 120°C and branch 1 (60%) -> 80°C
        // H(160) = -80; H(120) = -120 - 20*4 = -200; H(80) = -120 - 60*4 = -360
        // H_mix = -80 + 0.4*(-200 - -80) + 0.6*(-360 - -80) = -80 - 48 - 168 = -296
        // Since -296 is in [-120, -440] with CP=4: T_mix = 140 - (-120 - -296)/4 = 140 - 44 = 96.0°C!
        let mut sp = StreamSplit::ranged(&h1, vec![0.4, 0.6], 160.0, vec![120.0, 80.0]).unwrap();
        assert!((sp.t_mix.unwrap() - 96.0).abs() < 1e-6, "got {:?}", sp.t_mix);
        assert!((sp.upstream_duty(&h1) - 80.0).abs() < 1e-6);
        assert!((sp.branch_duty(&h1, 0) - 48.0).abs() < 1e-6);
        assert!((sp.branch_duty(&h1, 1) - 168.0).abs() < 1e-6);
        assert!((sp.downstream_duty(&h1) - 144.0).abs() < 1e-6);
        // Total conservation across all 4 segments: 80 + 48 + 168 + 144 = 440 kW!
        let total = sp.upstream_duty(&h1)
            + sp.branch_duty(&h1, 0)
            + sp.branch_duty(&h1, 1)
            + sp.downstream_duty(&h1);
        assert!((total - 440.0).abs() < 1e-6);

        // Nested subdivision of branch 1 into 50%/50% (3 branches: 0.4, 0.3, 0.3) preserves T_mix
        sp.subdivide_branch(&h1, 1, 0.5).unwrap();
        assert_eq!(sp.fractions.len(), 3);
        assert!((sp.t_mix.unwrap() - 96.0).abs() < 1e-6);

        // Test auto_calculate_split_temperatures (FUN_0045f770) on a linear stream
        let h_lin = Stream::linear(1, "H1", 200.0, 60.0, -280.0); // CP=2
        let mut hen = HeatExchangerNetwork::new(vec![h_lin.clone(), c1], 10.0);
        let init_sp = StreamSplit::ranged(&h_lin, vec![0.5, 0.5], 180.0, vec![100.0, 100.0]).unwrap();
        hen.set_split(init_sp).unwrap();

        // Upstream HX cools H1 from 200 -> 170 (60 kW)
        hen.add_exchanger_explicit(
            "Up",
            ExchangerSide::ProcessStream { stream_id: 1, branch: None },
            ExchangerSide::ProcessStream { stream_id: 2, branch: None },
            60.0,
            200.0,
            170.0,
            140.0,
            160.0,
            0,
        )
        .unwrap();
        // Branch 0 (CP=1): parametric 50 kW starting from StreamBoundary (T_from) -> cools by 50K
        hen.add_parametric_exchanger(
            "Br0",
            ExchangerSide::ProcessStream { stream_id: 1, branch: Some(0) },
            ExchangerSide::ProcessStream { stream_id: 2, branch: None },
            ParametricExchangerSpec {
                mode: ExchangerSpecMode::UserEnthalpy,
                user_duty: 50.0,
                t_hot_in: TempEndpointSpec::StreamBoundary,
                t_hot_out: TempEndpointSpec::Calculated,
                t_cold_in: TempEndpointSpec::UserValue(90.0),
                t_cold_out: TempEndpointSpec::Calculated,
            },
            0,
            &[],
        )
        .unwrap();
        // Branch 1 (CP=1): parametric 70 kW starting from StreamBoundary (T_from) -> cools by 70K
        hen.add_parametric_exchanger(
            "Br1",
            ExchangerSide::ProcessStream { stream_id: 1, branch: Some(1) },
            ExchangerSide::ProcessStream { stream_id: 2, branch: None },
            ParametricExchangerSpec {
                mode: ExchangerSpecMode::UserEnthalpy,
                user_duty: 70.0,
                t_hot_in: TempEndpointSpec::StreamBoundary,
                t_hot_out: TempEndpointSpec::Calculated,
                t_cold_in: TempEndpointSpec::UserValue(60.0),
                t_cold_out: TempEndpointSpec::Calculated,
            },
            0,
            &[],
        )
        .unwrap();

        // Auto-calculate: T_from snaps to 170 -> Br0 cools 170->120, Br1 cools 170->100 -> T_mix = 110!
        let snapped = hen.auto_calculate_split_temperatures(1, &[]).unwrap();
        assert!((snapped.t_from.unwrap() - 170.0).abs() < 1e-6);
        assert!((snapped.t_to_branches[0] - 120.0).abs() < 1e-6);
        assert!((snapped.t_to_branches[1] - 100.0).abs() < 1e-6);
        assert!((snapped.t_mix.unwrap() - 110.0).abs() < 1e-6);

        // Isothermal split (Dialog 152)
        let iso = Stream::linear(3, "Cond", 100.0, 100.0, -500.0);
        let sp_iso = StreamSplit::isothermal(&iso, vec![0.3, 0.7]).unwrap();
        assert!(sp_iso.is_isothermal);
        assert!((sp_iso.branch_duty(&iso, 0) - 150.0).abs() < 1e-6);
        assert!((sp_iso.branch_duty(&iso, 1) - 350.0).abs() < 1e-6);
    }

    #[test]
    fn fixed_ua_simulation_reproduces_design_mer_network_and_off_design_perturbation() {
        // 1. Single exchanger analytical check (countercurrent & 2-shell 1-2 & isothermal steam heater)
        let h1 = Stream::linear(1, "H1", 180.0, 80.0, -200.0); // CP=2
        let c1 = Stream::linear(3, "C1", 60.0, 180.0, 360.0); // CP=3
        // Design: H1 180->150 (60 kW), C1 140->160 (60 kW) => dT1=10, dT2=20 => LMTD = 10/ln(2) = 14.42695
        let dtm_design = lmtd(10.0, 20.0).unwrap();
        let ua_design = 60.0 / dtm_design;
        let out = simulate_exchanger_fixed_ua(
            Some(&h1),
            Some(&c1),
            180.0,
            180.0,
            140.0,
            140.0,
            1.0,
            1.0,
            ua_design,
            0,
        )
        .unwrap();
        assert!(out.converged);
        assert!((out.duty - 60.0).abs() < 1e-4, "duty={}", out.duty);
        assert!((out.t_hot_out - 150.0).abs() < 1e-4, "th_out={}", out.t_hot_out);
        assert!((out.t_cold_out - 160.0).abs() < 1e-4, "tc_out={}", out.t_cold_out);

        // 2-shell 1-2 check: design with shells = 2
        let ft2 = shell_and_tube_ft(180.0, 150.0, 140.0, 160.0, 2).unwrap();
        let ua_2s = 60.0 / (dtm_design * ft2);
        let out_2s = simulate_exchanger_fixed_ua(
            Some(&h1),
            Some(&c1),
            180.0,
            180.0,
            140.0,
            140.0,
            1.0,
            1.0,
            ua_2s,
            2,
        )
        .unwrap();
        assert!(out_2s.converged);
        assert!((out_2s.duty - 60.0).abs() < 1e-3);
        assert!((out_2s.ft_factor - ft2).abs() < 1e-4);

        // Steam heater utility check: Steam 220->220 heating C1 160->180 (60 kW)
        let dtm_st = lmtd(220.0 - 160.0, 220.0 - 180.0).unwrap();
        let ua_st = 60.0 / dtm_st;
        let out_st = simulate_exchanger_fixed_ua(
            None,
            Some(&c1),
            220.0,
            220.0,
            160.0,
            160.0,
            1.0,
            1.0,
            ua_st,
            0,
        )
        .unwrap();
        assert!(out_st.converged);
        assert!((out_st.duty - 60.0).abs() < 1e-4);
        assert!((out_st.t_cold_out - 180.0).abs() < 1e-4);

        // 2. Full 6-exchanger Linnhoff MER network with splits: fixed-UA rating at design point
        let streams = vec![
            Stream::linear(1, "H1", 180.0, 80.0, -200.0),
            Stream::linear(2, "H2", 150.0, 40.0, -440.0),
            Stream::linear(3, "C1", 60.0, 180.0, 360.0),
            Stream::linear(4, "C2", 30.0, 130.0, 260.0),
        ];
        let mut hen = HeatExchangerNetwork::new(streams, 10.0);
        let steam = 1usize;
        let cw = 2usize;
        hen.add_utility(Utility::hot(steam, "Steam", 220.0, 220.0, 5.0, 100.0));
        hen.add_utility(Utility::cold(cw, "CW", 15.0, 25.0, 2.0, 10.0));
        hen.set_split(StreamSplit::new(2, vec![0.35, 0.65]).unwrap()).unwrap();
        hen.set_split(StreamSplit::new(3, vec![140.0 / 240.0, 100.0 / 240.0]).unwrap()).unwrap();

        hen.add_exchanger_explicit(
            "E1",
            ExchangerSide::ProcessStream { stream_id: 1, branch: None },
            ExchangerSide::ProcessStream { stream_id: 3, branch: None },
            60.0, 180.0, 150.0, 140.0, 160.0, 0,
        ).unwrap();
        hen.add_exchanger_explicit(
            "Heater-1",
            ExchangerSide::Utility { utility_id: steam },
            ExchangerSide::ProcessStream { stream_id: 3, branch: None },
            60.0, 220.0, 220.0, 160.0, 180.0, 0,
        ).unwrap();
        hen.add_exchanger_explicit(
            "E2",
            ExchangerSide::ProcessStream { stream_id: 2, branch: Some(1) },
            ExchangerSide::ProcessStream { stream_id: 4, branch: None },
            260.0, 150.0, 50.0, 30.0, 130.0, 0,
        ).unwrap();
        hen.add_exchanger_explicit(
            "E3",
            ExchangerSide::ProcessStream { stream_id: 1, branch: None },
            ExchangerSide::ProcessStream { stream_id: 3, branch: Some(0) },
            140.0, 150.0, 80.0, 60.0, 140.0, 0,
        ).unwrap();
        hen.add_exchanger_explicit(
            "E4",
            ExchangerSide::ProcessStream { stream_id: 2, branch: Some(0) },
            ExchangerSide::ProcessStream { stream_id: 3, branch: Some(1) },
            100.0, 150.0, 150.0 - 100.0 / 1.4, 60.0, 140.0, 0,
        ).unwrap();
        hen.add_exchanger_explicit(
            "Cooler-1",
            ExchangerSide::ProcessStream { stream_id: 2, branch: None },
            ExchangerSide::Utility { utility_id: cw },
            80.0, 60.0, 40.0, 15.0, 25.0, 0,
        ).unwrap();

        let cm = CostModel::default();
        let design_ua = hen.design_ua_map();
        let (_sim_hen, sim_design) = hen
            .simulate_fixed_ua(&cm, AnnualizationMode::StandardCrf, &[], &design_ua, None)
            .unwrap();
        assert!(sim_design.converged, "residual={}", sim_design.max_temp_residual);
        assert!(!sim_design.has_crossover);
        assert!((sim_design.total_recuperated_duty - 560.0).abs() < 1e-2);
        assert!((sim_design.total_hot_utility - 60.0).abs() < 1e-2);
        assert!((sim_design.total_cold_utility - 80.0).abs() < 1e-2);

        // 3. Off-design perturbation: H1 supply rises 180 -> 200°C with SAME fixed UA!
        let mut off_hen = hen.clone();
        off_hen.streams[0].points[0].temperature = 200.0;
        off_hen.streams[0].points[1].enthalpy = -240.0;
        let (_off_sim, sim_pert) = off_hen
            .simulate_fixed_ua(&cm, AnnualizationMode::StandardCrf, &[], &design_ua, None)
            .unwrap();
        assert!(sim_pert.converged);
        // Hotter H1 transfers MORE recuperated heat and lowers fixed-UA Heater-1 duty!
        assert!(sim_pert.total_recuperated_duty > 560.0 + 10.0);
        assert!(sim_pert.total_hot_utility < 60.0);
    }
}
