//! Area Target (Bath Formula 1-1 & 1-2), Ahmad-Smith 1-2 Shell Count Targeting,
//! Minimum Number of Units (`N_min`), Cost Target (CAPEX unified & AP/BP / OPEX / TAC),
//! Mixed-specification `φ`-weighting, and `ΔT_min` Super-Targeting sweep & optimization.

use serde::{Deserialize, Serialize};

use crate::cost_catalog::mixed_spec_phi_factor;
use crate::document::{AnalysisSettings, AnnualizationMode};
use crate::model::{CostCorrelation, Stream, StreamKind};
use crate::pinch::{analyze_pinch, PinchProblemKind, PinchResult};
use crate::thermal::{ahmad_smith_shells_exact, ft_1_2_shells};

const EPS: f64 = 1e-7;

/// Utility specification used for balanced composite curves and operating cost.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UtilitySpec {
    pub t_supply: f64,
    pub t_target: f64,
    /// Film heat-transfer coefficient `h` (kW / (m²·K)).
    pub h: f64,
    /// Unit operating cost ($ / (kW·yr)).
    pub unit_cost: f64,
}

/// Economic parameters for Cost Targeting.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CostModel {
    /// Heat exchanger capital cost correlation `Cost = a + b * Area^c`.
    pub exchanger_cost: CostCorrelation,
    /// Annual interest rate (fraction, e.g. `0.10` for 10%).
    pub interest_rate: f64,
    /// Plant lifetime (years, e.g. `5.0`).
    pub lifetime_years: f64,
    /// Lang / installation factor multiplier applied to capital cost (default `1.0` or `3.4`).
    pub lang_factor: f64,
    /// Hot utility specification.
    pub hot_utility: Option<UtilitySpec>,
    /// Cold utility specification.
    pub cold_utility: Option<UtilitySpec>,
}

impl Default for CostModel {
    fn default() -> Self {
        Self {
            exchanger_cost: CostCorrelation::default(),
            interest_rate: 0.10,
            lifetime_years: 5.0,
            lang_factor: 1.0,
            hot_utility: None,
            cold_utility: None,
        }
    }
}

impl CostModel {
    /// Capital Recovery / Annualization Factor: `AF = i*(1+i)^n / ((1+i)^n - 1)` (`Smith 2000, eq. 4.52`).
    pub fn annualization_factor(&self) -> f64 {
        if self.lifetime_years <= EPS {
            return 1.0;
        }
        if self.interest_rate.abs() < EPS {
            return 1.0 / self.lifetime_years;
        }
        let f = (1.0 + self.interest_rate).powf(self.lifetime_years);
        self.interest_rate * f / (f - 1.0)
    }

    /// Exact HINT 2.2 (`FUN_0045a370`, `0x0045a84d..0x0045a8c9`) multi-year financing multiplier:
    /// `M_HINT = (1 / N) * Σ_{k=0..⌈N⌉-1} (1 + i)^k`.
    /// At `i = 0` this equals `1.0`; at `i = 10%, N = 5` this equals `1.22102`.
    pub fn hint_capital_multiplier(&self) -> f64 {
        if self.lifetime_years <= EPS {
            return 1.0;
        }
        let n = self.lifetime_years;
        let mut sum = 0.0;
        let mut k: i32 = 0;
        while (k as f64) < n {
            sum += (1.0 + self.interest_rate).powi(k) / n;
            k += 1;
        }
        sum
    }

    /// Total capital cost adjusted for the selected annualization convention.
    /// - `StandardCrf`: installed equipment CAPEX (`Lang * C_cap`).
    /// - `HintLegacy`: HINT 2.2 financed CAPEX (`FUN_0045a370` = `installed_capex * M_HINT`).
    pub fn total_capital_with_mode(&self, installed_capex: f64, mode: AnnualizationMode) -> f64 {
        match mode {
            AnnualizationMode::StandardCrf => installed_capex,
            AnnualizationMode::HintLegacy => installed_capex * self.hint_capital_multiplier(),
        }
    }

    /// Annualized capital cost (`$/yr`) for the selected annualization convention.
    pub fn annualized_capital_with_mode(&self, installed_capex: f64, mode: AnnualizationMode) -> f64 {
        match mode {
            AnnualizationMode::StandardCrf => installed_capex * self.annualization_factor(),
            AnnualizationMode::HintLegacy => {
                let total_hint = installed_capex * self.hint_capital_multiplier();
                if self.lifetime_years <= EPS {
                    total_hint
                } else {
                    total_hint / self.lifetime_years
                }
            }
        }
    }

    /// Unified network equipment capital cost (`Smith 2000, eq. 4.37`):
    /// `CAPEX = lang_factor * N * (a + b * (A / N)^c)`.
    pub fn capital_cost(&self, total_area: f64, n_units: usize) -> f64 {
        if n_units == 0 || total_area <= EPS {
            return 0.0;
        }
        let n = n_units as f64;
        let area_per_unit = total_area / n;
        let unit_cost = self.exchanger_cost.a
            + self.exchanger_cost.b * area_per_unit.powf(self.exchanger_cost.c);
        self.lang_factor * n * unit_cost
    }

    /// Separate Above/Below Pinch capital cost (`PinchTech, p. 21`):
    /// `CAPEX = CAPEX(A_AP, N_AP) + CAPEX(A_BP, N_BP)`.
    pub fn capital_cost_split(
        &self,
        area_above: f64,
        n_above: usize,
        area_below: f64,
        n_below: usize,
    ) -> f64 {
        self.capital_cost(area_above, n_above) + self.capital_cost(area_below, n_below)
    }
}

/// Minimum number of heat exchanger units (`N_min`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitTargets {
    pub hot_streams_above: usize,
    pub cold_streams_above: usize,
    pub hot_streams_below: usize,
    pub cold_streams_below: usize,
    /// `N_min` above the pinch (including hot utility if `Q_H,min > 0`).
    pub n_min_above: usize,
    /// `N_min` below the pinch (including cold utility if `Q_C,min > 0`).
    pub n_min_below: usize,
    /// Total MER minimum units (`N_min,above + N_min,below`).
    pub n_min_mer: usize,
    /// Overall minimum units without pinch decomposition (`N_streams + N_utils - 1`).
    pub n_min_overall: usize,
}

/// A single vertical enthalpy interval contribution to the Bath Formula Area & 1-2 Shell Targets.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AreaInterval {
    pub h_low: f64,
    pub h_high: f64,
    pub t_hot_low: f64,
    pub t_hot_high: f64,
    pub t_cold_low: f64,
    pub t_cold_high: f64,
    pub dt_lm: f64,
    /// Pure countercurrent (1-1) Bath area in this interval (`m²`).
    pub area: f64,
    /// 1-2 shell-and-tube `F_T` correction for this interval.
    #[serde(default = "default_one")]
    pub ft_1_2: f64,
    /// 1-2 Bath area `area / F_T` (`m²`, `Smith 2000, eq. 4.34`).
    #[serde(default)]
    pub area_1_2: f64,
    /// Number of streams active in this enthalpy interval (`S_k`).
    #[serde(default)]
    pub active_streams: usize,
    /// Fractional Ahmad-Smith shell contribution `N_k * (S_k - 1)`.
    #[serde(default)]
    pub shells_fractional: f64,
    /// True if this enthalpy interval lies above the primary pinch.
    #[serde(default)]
    pub above_pinch: bool,
}

fn default_one() -> f64 {
    1.0
}

/// Complete Area & 1-2 Shell Target result (Bath Formula + Ahmad & Smith).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AreaTargetResult {
    /// Total minimum pure-countercurrent (1-1) heat transfer area (`m²`).
    pub total_area: f64,
    /// Total minimum 1-2 shell-and-tube heat transfer area (`m²`, `Smith eq. 4.34`).
    #[serde(default)]
    pub total_area_1_2: f64,
    /// Pure-countercurrent area above the pinch (`m²`).
    #[serde(default)]
    pub area_above_pinch: f64,
    /// Pure-countercurrent area below the pinch (`m²`).
    #[serde(default)]
    pub area_below_pinch: f64,
    /// 1-2 area above the pinch (`m²`).
    #[serde(default)]
    pub area_1_2_above: f64,
    /// 1-2 area below the pinch (`m²`).
    #[serde(default)]
    pub area_1_2_below: f64,
    /// Fractional Ahmad-Smith shell count above pinch.
    #[serde(default)]
    pub shells_exact_above: f64,
    /// Fractional Ahmad-Smith shell count below pinch.
    #[serde(default)]
    pub shells_exact_below: f64,
    /// Rounded-up 1-2 shells above pinch (including `A_shell,max` cap).
    #[serde(default)]
    pub shells_above: usize,
    /// Rounded-up 1-2 shells below pinch (including `A_shell,max` cap).
    #[serde(default)]
    pub shells_below: usize,
    /// Total minimum 1-2 shells (`shells_above + shells_below`).
    #[serde(default)]
    pub shells_total: usize,
    /// Whether utilities were included in the balanced composite curves.
    pub includes_utilities: bool,
    /// Per-enthalpy-interval breakdown.
    pub intervals: Vec<AreaInterval>,
}

/// Combined Energy, Unit, Area (1-1 & 1-2), Shell, and Cost targets at a single `ΔT_min`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TargetSummary {
    pub dt_min: f64,
    pub q_hot_min: f64,
    pub q_cold_min: f64,
    pub t_pinch_hot: Option<f64>,
    pub t_pinch_cold: Option<f64>,
    pub units: UnitTargets,
    /// Minimum countercurrent (1-1) area (`m²`).
    pub area_min: f64,
    /// Minimum 1-2 shell-and-tube area (`m²`).
    #[serde(default)]
    pub area_1_2: f64,
    /// Minimum 1-2 shell count (`N_shells`, Ahmad-Smith).
    #[serde(default)]
    pub shells_total: usize,
    #[serde(default)]
    pub shells_above: usize,
    #[serde(default)]
    pub shells_below: usize,
    /// Annual operating cost (`$/yr`).
    pub operating_cost: f64,
    /// Total installed capital cost (`$`).
    pub capital_cost_total: f64,
    /// Separate Above/Below Pinch capital cost (`$`, `PinchTech p. 21`).
    #[serde(default)]
    pub capital_cost_ap_bp: f64,
    /// Annualized capital cost (`$/yr`).
    pub capital_cost_annual: f64,
    /// Total annualized cost `OPEX + AF * CAPEX` (`$/yr`).
    pub total_annual_cost: f64,
    /// Problem classification at this `ΔT_min` (Pinched vs Threshold).
    #[serde(default)]
    pub problem_kind: PinchProblemKind,
    /// Marks a topological region discontinuity (step change in `N_min` or `shells_total`) during a sweep.
    #[serde(default)]
    pub is_topological_jump: bool,
}

/// Log-mean temperature difference with exact handling of `ΔT_1 ≈ ΔT_2`.
pub fn lmtd(dt1: f64, dt2: f64) -> Option<f64> {
    if dt1 <= EPS || dt2 <= EPS {
        return None;
    }
    if (dt1 - dt2).abs() < 1e-6 * dt1.max(dt2) {
        Some(0.5 * (dt1 + dt2))
    } else {
        Some((dt1 - dt2) / (dt1 / dt2).ln())
    }
}

#[derive(Debug, Clone, Copy)]
struct ThermalPiece {
    t_low: f64,
    t_high: f64,
    duty: f64,
    h: f64,
}

impl ThermalPiece {
    fn is_isothermal(&self) -> bool {
        (self.t_high - self.t_low).abs() < EPS
    }

    fn cp(&self) -> f64 {
        let dt = self.t_high - self.t_low;
        if dt.abs() < EPS {
            0.0
        } else {
            self.duty / dt
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct CompositeSpan {
    h_low: f64,
    h_high: f64,
    t_low: f64,
    t_high: f64,
    sum_q_over_h: f64,
    active_count: usize,
}

impl CompositeSpan {
    fn temp_at(&self, h: f64) -> f64 {
        let dh = self.h_high - self.h_low;
        if dh.abs() < EPS {
            self.t_low
        } else {
            let frac = ((h - self.h_low) / dh).clamp(0.0, 1.0);
            self.t_low + frac * (self.t_high - self.t_low)
        }
    }

    fn sub_q_over_h(&self, ha: f64, hb: f64) -> f64 {
        let dh = self.h_high - self.h_low;
        if dh.abs() < EPS {
            0.0
        } else {
            self.sum_q_over_h * ((hb - ha) / dh)
        }
    }
}

fn collect_pieces(
    streams: &[Stream],
    kind: StreamKind,
    phi_base: Option<(CostCorrelation, f64)>,
) -> Vec<ThermalPiece> {
    let mut out = Vec::new();
    for s in streams {
        let mut h_coeff = s.effective_h();
        if let Some((base_corr, avg_area)) = phi_base {
            let phi = mixed_spec_phi_factor(base_corr, s.cost, avg_area);
            h_coeff *= phi;
        }
        for pair in s.points.windows(2) {
            let dh = pair[1].enthalpy - pair[0].enthalpy;
            let duty = dh.abs();
            if duty < EPS {
                continue;
            }
            let seg_kind = if dh < 0.0 {
                StreamKind::Hot
            } else {
                StreamKind::Cold
            };
            if seg_kind != kind {
                continue;
            }
            let (t_high, t_low) = if pair[0].temperature >= pair[1].temperature {
                (pair[0].temperature, pair[1].temperature)
            } else {
                (pair[1].temperature, pair[0].temperature)
            };
            out.push(ThermalPiece {
                t_low,
                t_high,
                duty,
                h: h_coeff,
            });
        }
    }
    out
}

fn build_composite_spans(pieces: &[ThermalPiece], h_start: f64) -> Vec<CompositeSpan> {
    if pieces.is_empty() {
        return Vec::new();
    }
    let mut temps = Vec::with_capacity(pieces.len() * 2);
    for p in pieces {
        temps.push(p.t_low);
        temps.push(p.t_high);
    }
    temps.sort_by(|a, b| a.total_cmp(b));
    let mut unique_t: Vec<f64> = Vec::with_capacity(temps.len());
    for t in temps {
        if unique_t.last().is_none_or(|&last| (t - last).abs() >= EPS) {
            unique_t.push(t);
        }
    }

    let mut spans = Vec::new();
    let mut h = h_start;

    for (i, &t) in unique_t.iter().enumerate() {
        let mut iso_q = 0.0;
        let mut iso_q_over_h = 0.0;
        let mut iso_cnt = 0usize;
        for p in pieces {
            if p.is_isothermal() && (p.t_low - t).abs() < EPS {
                iso_q += p.duty;
                iso_q_over_h += p.duty / p.h;
                iso_cnt += 1;
            }
        }
        if iso_q > EPS {
            spans.push(CompositeSpan {
                h_low: h,
                h_high: h + iso_q,
                t_low: t,
                t_high: t,
                sum_q_over_h: iso_q_over_h,
                active_count: iso_cnt,
            });
            h += iso_q;
        }

        if let Some(&t_next) = unique_t.get(i + 1) {
            let dt = t_next - t;
            let mut interval_q = 0.0;
            let mut interval_q_over_h = 0.0;
            let mut active_cnt = 0usize;
            for p in pieces {
                if !p.is_isothermal() && p.t_low <= t + EPS && p.t_high >= t_next - EPS {
                    let q_i = p.cp() * dt;
                    interval_q += q_i;
                    interval_q_over_h += q_i / p.h;
                    active_cnt += 1;
                }
            }
            if interval_q > EPS {
                spans.push(CompositeSpan {
                    h_low: h,
                    h_high: h + interval_q,
                    t_low: t,
                    t_high: t_next,
                    sum_q_over_h: interval_q_over_h,
                    active_count: active_cnt,
                });
                h += interval_q;
            }
        }
    }

    spans
}

fn span_at(spans: &[CompositeSpan], h_mid: f64) -> Option<&CompositeSpan> {
    spans
        .iter()
        .find(|s| h_mid >= s.h_low - EPS && h_mid <= s.h_high + EPS)
}

/// Computes minimum number of heat exchanger units (`N_min`) above pinch, below pinch, MER, and overall.
pub fn compute_unit_targets(streams: &[Stream], pinch: &PinchResult) -> UnitTargets {
    let active_streams: Vec<&Stream> = streams.iter().filter(|s| s.duty() > EPS).collect();
    let n_utils_total =
        usize::from(pinch.q_hot_min > EPS) + usize::from(pinch.q_cold_min > EPS);
    let n_min_overall = (active_streams.len() + n_utils_total).saturating_sub(1);

    let (Some(t_hot_p), Some(t_cold_p)) = (pinch.t_pinch_hot(), pinch.t_pinch_cold()) else {
        return UnitTargets {
            hot_streams_above: 0,
            cold_streams_above: 0,
            hot_streams_below: 0,
            cold_streams_below: 0,
            n_min_above: 0,
            n_min_below: 0,
            n_min_mer: n_min_overall,
            n_min_overall,
        };
    };

    let mut hot_above = 0usize;
    let mut cold_above = 0usize;
    let mut hot_below = 0usize;
    let mut cold_below = 0usize;

    for s in &active_streams {
        let t_max = s.t_supply().max(s.t_target());
        let t_min = s.t_supply().min(s.t_target());
        match s.kind() {
            StreamKind::Hot => {
                if s.is_phase_change {
                    if t_max > t_hot_p + EPS {
                        hot_above += 1;
                    } else {
                        hot_below += 1;
                    }
                } else {
                    if t_max > t_hot_p + EPS {
                        hot_above += 1;
                    }
                    if t_min < t_hot_p - EPS {
                        hot_below += 1;
                    }
                }
            }
            StreamKind::Cold => {
                if s.is_phase_change {
                    if t_max >= t_cold_p - EPS {
                        cold_above += 1;
                    } else {
                        cold_below += 1;
                    }
                } else {
                    if t_max > t_cold_p + EPS {
                        cold_above += 1;
                    }
                    if t_min < t_cold_p - EPS {
                        cold_below += 1;
                    }
                }
            }
        }
    }

    let util_above = usize::from(pinch.q_hot_min > EPS);
    let util_below = usize::from(pinch.q_cold_min > EPS);

    let count_above = hot_above + cold_above + util_above;
    let count_below = hot_below + cold_below + util_below;

    let n_min_above = count_above.saturating_sub(1);
    let n_min_below = count_below.saturating_sub(1);

    let n_min_mer = if pinch.q_hot_min <= EPS || pinch.q_cold_min <= EPS {
        n_min_overall
    } else {
        n_min_above + n_min_below
    };

    UnitTargets {
        hot_streams_above: hot_above,
        cold_streams_above: cold_above,
        hot_streams_below: hot_below,
        cold_streams_below: cold_below,
        n_min_above,
        n_min_below,
        n_min_mer,
        n_min_overall,
    }
}

/// Computes Bath Formula Area Target (1-1 & 1-2) and Ahmad-Smith 1-2 Shell Count Target
/// with configurable `X_P` and `A_shell,max` (`Smith 2000, § 4.2–4.3`).
pub fn compute_area_and_shell_target(
    streams: &[Stream],
    pinch: &PinchResult,
    hot_utility: Option<UtilitySpec>,
    cold_utility: Option<UtilitySpec>,
    x_p: f64,
    max_shell_area: f64,
    phi_base: Option<(CostCorrelation, f64)>,
) -> AreaTargetResult {
    let hot_pieces = collect_pieces(streams, StreamKind::Hot, phi_base);
    let cold_pieces = collect_pieces(streams, StreamKind::Cold, phi_base);

    let mut hot_spans = build_composite_spans(&hot_pieces, 0.0);
    let h_hot_proc_end = hot_spans.last().map(|s| s.h_high).unwrap_or(0.0);

    let mut cold_spans = Vec::new();
    let mut includes_utilities = false;

    if let Some(cu) = cold_utility
        && pinch.q_cold_min > EPS
    {
        includes_utilities = true;
        let (t_lo, t_hi) = if cu.t_supply <= cu.t_target {
            (cu.t_supply, cu.t_target)
        } else {
            (cu.t_target, cu.t_supply)
        };
        cold_spans.push(CompositeSpan {
            h_low: 0.0,
            h_high: pinch.q_cold_min,
            t_low: t_lo,
            t_high: t_hi,
            sum_q_over_h: pinch.q_cold_min / cu.h.max(EPS),
            active_count: 1,
        });
    }

    let cold_proc_spans = build_composite_spans(&cold_pieces, pinch.q_cold_min);
    cold_spans.extend(cold_proc_spans);

    if let Some(hu) = hot_utility
        && pinch.q_hot_min > EPS
    {
        includes_utilities = true;
        let (t_lo, t_hi) = if hu.t_supply <= hu.t_target {
            (hu.t_supply, hu.t_target)
        } else {
            (hu.t_target, hu.t_supply)
        };
        hot_spans.push(CompositeSpan {
            h_low: h_hot_proc_end,
            h_high: h_hot_proc_end + pinch.q_hot_min,
            t_low: t_lo,
            t_high: t_hi,
            sum_q_over_h: pinch.q_hot_min / hu.h.max(EPS),
            active_count: 1,
        });
    }

    if hot_spans.is_empty() || cold_spans.is_empty() {
        return AreaTargetResult {
            total_area: 0.0,
            total_area_1_2: 0.0,
            area_above_pinch: 0.0,
            area_below_pinch: 0.0,
            area_1_2_above: 0.0,
            area_1_2_below: 0.0,
            shells_exact_above: 0.0,
            shells_exact_below: 0.0,
            shells_above: 0,
            shells_below: 0,
            shells_total: 0,
            includes_utilities,
            intervals: Vec::new(),
        };
    }

    let h_min = hot_spans
        .first()
        .unwrap()
        .h_low
        .max(cold_spans.first().unwrap().h_low);
    let h_max = hot_spans
        .last()
        .unwrap()
        .h_high
        .min(cold_spans.last().unwrap().h_high);

    if h_max <= h_min + EPS {
        return AreaTargetResult {
            total_area: 0.0,
            total_area_1_2: 0.0,
            area_above_pinch: 0.0,
            area_below_pinch: 0.0,
            area_1_2_above: 0.0,
            area_1_2_below: 0.0,
            shells_exact_above: 0.0,
            shells_exact_below: 0.0,
            shells_above: 0,
            shells_below: 0,
            shells_total: 0,
            includes_utilities,
            intervals: Vec::new(),
        };
    }

    let t_pinch_hot = pinch.t_pinch_hot();
    let t_pinch_cold = pinch.t_pinch_cold();

    let mut h_pts = vec![h_min, h_max];
    for s in hot_spans.iter().chain(cold_spans.iter()) {
        if s.h_low > h_min + EPS && s.h_low < h_max - EPS {
            h_pts.push(s.h_low);
        }
        if s.h_high > h_min + EPS && s.h_high < h_max - EPS {
            h_pts.push(s.h_high);
        }
    }
    h_pts.sort_by(|a, b| a.total_cmp(b));
    let mut unique_h: Vec<f64> = Vec::with_capacity(h_pts.len());
    for h in h_pts {
        if unique_h.last().is_none_or(|&last| (h - last).abs() >= EPS) {
            unique_h.push(h);
        }
    }

    let mut intervals = Vec::new();
    let mut total_area = 0.0;
    let mut total_area_1_2 = 0.0;
    let mut area_above_pinch = 0.0;
    let mut area_below_pinch = 0.0;
    let mut area_1_2_above = 0.0;
    let mut area_1_2_below = 0.0;
    let mut shells_exact_above = 0.0;
    let mut shells_exact_below = 0.0;

    for pair in unique_h.windows(2) {
        let ha = pair[0];
        let hb = pair[1];
        if hb - ha <= EPS {
            continue;
        }
        let h_mid = 0.5 * (ha + hb);
        let (Some(hs), Some(cs)) = (span_at(&hot_spans, h_mid), span_at(&cold_spans, h_mid)) else {
            continue;
        };

        let th_lo = hs.temp_at(ha);
        let th_hi = hs.temp_at(hb);
        let tc_lo = cs.temp_at(ha);
        let tc_hi = cs.temp_at(hb);

        let dt1 = th_lo - tc_lo;
        let dt2 = th_hi - tc_hi;
        if let Some(dt_lm) = lmtd(dt1, dt2) {
            let q_over_h = hs.sub_q_over_h(ha, hb) + cs.sub_q_over_h(ha, hb);
            let area = q_over_h / dt_lm;
            let s_k = hs.active_count + cs.active_count;

            // Ahmad & Smith fractional shell count for interval temperatures (th_hi->th_lo, tc_lo->tc_hi)
            let n_k_exact = ahmad_smith_shells_exact(th_hi, th_lo, tc_lo, tc_hi, x_p).unwrap_or(1.0);
            let n_k_int = n_k_exact.ceil().max(1.0) as u32;
            let ft_k = ft_1_2_shells(th_hi, th_lo, tc_lo, tc_hi, n_k_int)
                .unwrap_or(0.85)
                .clamp(0.5, 1.0);
            let area_1_2 = area / ft_k;
            let shells_frac = n_k_exact * (s_k.saturating_sub(1) as f64);

            // Classify interval above vs below primary pinch using midpoint temperature
            let above_pinch = match (t_pinch_hot, t_pinch_cold) {
                (Some(tp_h), Some(tp_c)) => {
                    0.5 * (th_lo + th_hi) >= tp_h - EPS && 0.5 * (tc_lo + tc_hi) >= tp_c - EPS
                }
                _ => pinch.q_hot_min >= pinch.q_cold_min,
            };

            total_area += area;
            total_area_1_2 += area_1_2;
            if above_pinch {
                area_above_pinch += area;
                area_1_2_above += area_1_2;
                shells_exact_above += shells_frac;
            } else {
                area_below_pinch += area;
                area_1_2_below += area_1_2;
                shells_exact_below += shells_frac;
            }

            intervals.push(AreaInterval {
                h_low: ha,
                h_high: hb,
                t_hot_low: th_lo,
                t_hot_high: th_hi,
                t_cold_low: tc_lo,
                t_cold_high: tc_hi,
                dt_lm,
                area,
                ft_1_2: ft_k,
                area_1_2,
                active_streams: s_k,
                shells_fractional: shells_frac,
                above_pinch,
            });
        }
    }

    // Round up separately Above & Below Pinch (`Smith 2000, eq. 4.33`) and apply `A_shell,max` cap (`eq. 4.35`).
    let mut shells_above = if area_1_2_above > EPS {
        shells_exact_above.ceil().max(1.0) as usize
    } else {
        0
    };
    let mut shells_below = if area_1_2_below > EPS {
        shells_exact_below.ceil().max(1.0) as usize
    } else {
        0
    };

    if max_shell_area > EPS {
        if shells_above > 0 && area_1_2_above / (shells_above as f64) > max_shell_area {
            shells_above = (area_1_2_above / max_shell_area).ceil() as usize;
        }
        if shells_below > 0 && area_1_2_below / (shells_below as f64) > max_shell_area {
            shells_below = (area_1_2_below / max_shell_area).ceil() as usize;
        }
    }

    let shells_total = shells_above + shells_below;

    AreaTargetResult {
        total_area,
        total_area_1_2,
        area_above_pinch,
        area_below_pinch,
        area_1_2_above,
        area_1_2_below,
        shells_exact_above,
        shells_exact_below,
        shells_above,
        shells_below,
        shells_total,
        includes_utilities,
        intervals,
    }
}

/// Backward-compatible Bath Formula Area Target wrapper (`X_P = 0.9`, `A_shell,max = 500 m²`).
pub fn compute_area_target(
    streams: &[Stream],
    pinch: &PinchResult,
    hot_utility: Option<UtilitySpec>,
    cold_utility: Option<UtilitySpec>,
) -> AreaTargetResult {
    compute_area_and_shell_target(streams, pinch, hot_utility, cold_utility, 0.9, 500.0, None)
}

/// Computes `φ`-weighted Area Target for mixed material/pressure specifications (`Smith 2000, § 4.4`).
pub fn compute_phi_weighted_area_target(
    streams: &[Stream],
    pinch: &PinchResult,
    cost: &CostModel,
    settings: &AnalysisSettings,
) -> AreaTargetResult {
    let base = compute_area_and_shell_target(
        streams,
        pinch,
        cost.hot_utility,
        cost.cold_utility,
        settings.x_p,
        settings.max_shell_area,
        None,
    );
    let units = compute_unit_targets(streams, pinch);
    let n_ref = if settings.use_1_2_shells {
        base.shells_total.max(units.n_min_mer).max(1)
    } else {
        units.n_min_mer.max(1)
    };
    let avg_area = base.total_area / (n_ref as f64);
    compute_area_and_shell_target(
        streams,
        pinch,
        cost.hot_utility,
        cost.cold_utility,
        settings.x_p,
        settings.max_shell_area,
        Some((cost.exchanger_cost, avg_area)),
    )
}

/// Evaluates Energy, Unit, Area (1-1 & 1-2), Shell, and Cost targets at a single `ΔT_min`
/// using explicit `AnalysisSettings`.
pub fn evaluate_targets_with_settings(
    streams: &[Stream],
    dt_min: f64,
    cost: &CostModel,
    settings: &AnalysisSettings,
) -> TargetSummary {
    let pinch = analyze_pinch(streams, dt_min);
    let units = compute_unit_targets(streams, &pinch);
    let area_res = compute_area_and_shell_target(
        streams,
        &pinch,
        cost.hot_utility,
        cost.cold_utility,
        settings.x_p,
        settings.max_shell_area,
        None,
    );

    let c_hot = cost.hot_utility.map(|u| u.unit_cost).unwrap_or(0.0);
    let c_cold = cost.cold_utility.map(|u| u.unit_cost).unwrap_or(0.0);
    let operating_cost = pinch.q_hot_min * c_hot + pinch.q_cold_min * c_cold;

    let (eff_area, eff_n, area_ap, n_ap, area_bp, n_bp) = if settings.use_1_2_shells {
        let n_tot = area_res.shells_total.max(units.n_min_mer);
        let n_a = area_res.shells_above.max(units.n_min_above);
        let n_b = area_res.shells_below.max(units.n_min_below);
        (
            area_res.total_area_1_2,
            n_tot,
            area_res.area_1_2_above,
            n_a,
            area_res.area_1_2_below,
            n_b,
        )
    } else {
        (
            area_res.total_area,
            units.n_min_mer,
            area_res.area_above_pinch,
            units.n_min_above,
            area_res.area_below_pinch,
            units.n_min_below,
        )
    };

    let capex_unified = cost.capital_cost(eff_area, eff_n);
    let capex_ap_bp_raw = cost.capital_cost_split(area_ap, n_ap, area_bp, n_bp);
    let capex_raw = if settings.split_capex_above_below {
        capex_ap_bp_raw
    } else {
        capex_unified
    };
    let capital_cost_total = cost.total_capital_with_mode(capex_raw, settings.annualization_mode);
    let capital_cost_ap_bp =
        cost.total_capital_with_mode(capex_ap_bp_raw, settings.annualization_mode);
    let capital_cost_annual =
        cost.annualized_capital_with_mode(capex_raw, settings.annualization_mode);
    let total_annual_cost = operating_cost + capital_cost_annual;

    TargetSummary {
        dt_min,
        q_hot_min: pinch.q_hot_min,
        q_cold_min: pinch.q_cold_min,
        t_pinch_hot: pinch.t_pinch_hot(),
        t_pinch_cold: pinch.t_pinch_cold(),
        units,
        area_min: area_res.total_area,
        area_1_2: area_res.total_area_1_2,
        shells_total: area_res.shells_total,
        shells_above: area_res.shells_above,
        shells_below: area_res.shells_below,
        operating_cost,
        capital_cost_total,
        capital_cost_ap_bp,
        capital_cost_annual,
        total_annual_cost,
        problem_kind: pinch.problem_kind,
        is_topological_jump: false,
    }
}

/// Backward-compatible wrapper using pure 1-1 targeting defaults.
pub fn evaluate_targets(streams: &[Stream], dt_min: f64, cost: &CostModel) -> TargetSummary {
    let settings = AnalysisSettings {
        use_1_2_shells: false,
        ..AnalysisSettings::default()
    };
    evaluate_targets_with_settings(streams, dt_min, cost, &settings)
}

/// Sweeps `ΔT_min` from `dt_start` to `dt_end` in `steps` points and tags topological region jumps.
pub fn sweep_dt_min_with_settings(
    streams: &[Stream],
    dt_start: f64,
    dt_end: f64,
    steps: usize,
    cost: &CostModel,
    settings: &AnalysisSettings,
) -> Vec<TargetSummary> {
    let n = steps.max(2);
    let mut results: Vec<TargetSummary> = Vec::with_capacity(n);
    for i in 0..n {
        let frac = i as f64 / (n - 1) as f64;
        let dt = dt_start + frac * (dt_end - dt_start);
        let mut s = evaluate_targets_with_settings(streams, dt, cost, settings);
        if let Some(prev) = results.last() {
            let unit_jump = s.units.n_min_mer != prev.units.n_min_mer;
            let shell_jump = settings.use_1_2_shells && s.shells_total != prev.shells_total;
            s.is_topological_jump = unit_jump || shell_jump;
        }
        results.push(s);
    }
    results
}

pub fn sweep_dt_min(
    streams: &[Stream],
    dt_start: f64,
    dt_end: f64,
    steps: usize,
    cost: &CostModel,
) -> Vec<TargetSummary> {
    let settings = AnalysisSettings {
        use_1_2_shells: false,
        ..AnalysisSettings::default()
    };
    sweep_dt_min_with_settings(streams, dt_start, dt_end, steps, cost, &settings)
}

/// Finds the `ΔT_min` in `[dt_low, dt_high]` minimizing Total Annualized Cost
/// via coarse grid scan (avoiding topological traps!) followed by local golden-section refinement.
pub fn optimize_dt_min_with_settings(
    streams: &[Stream],
    dt_low: f64,
    dt_high: f64,
    cost: &CostModel,
    settings: &AnalysisSettings,
) -> TargetSummary {
    let coarse = sweep_dt_min_with_settings(streams, dt_low, dt_high, 41, cost, settings);
    let (best_idx, _) = coarse
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| a.total_annual_cost.total_cmp(&b.total_annual_cost))
        .unwrap();

    let mut a = if best_idx > 0 {
        coarse[best_idx - 1].dt_min
    } else {
        dt_low
    };
    let mut b = if best_idx + 1 < coarse.len() {
        coarse[best_idx + 1].dt_min
    } else {
        dt_high
    };

    let phi = 0.5 * (5.0_f64.sqrt() - 1.0);
    let mut c = b - phi * (b - a);
    let mut d = a + phi * (b - a);
    let mut fc = evaluate_targets_with_settings(streams, c, cost, settings);
    let mut fd = evaluate_targets_with_settings(streams, d, cost, settings);

    for _ in 0..30 {
        if (b - a) < 1e-4 {
            break;
        }
        if fc.total_annual_cost < fd.total_annual_cost {
            b = d;
            d = c;
            fd = fc;
            c = b - phi * (b - a);
            fc = evaluate_targets_with_settings(streams, c, cost, settings);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + phi * (b - a);
            fd = evaluate_targets_with_settings(streams, d, cost, settings);
        }
    }

    let best_local = if fc.total_annual_cost <= fd.total_annual_cost {
        fc
    } else {
        fd
    };
    let best_coarse = coarse[best_idx].clone();
    if best_local.total_annual_cost <= best_coarse.total_annual_cost {
        best_local
    } else {
        best_coarse
    }
}

pub fn optimize_dt_min(
    streams: &[Stream],
    dt_low: f64,
    dt_high: f64,
    cost: &CostModel,
) -> TargetSummary {
    let settings = AnalysisSettings {
        use_1_2_shells: false,
        ..AnalysisSettings::default()
    };
    optimize_dt_min_with_settings(streams, dt_low, dt_high, cost, &settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bath_formula_matches_exact_countercurrent_exchanger() {
        let streams = vec![
            Stream::linear(1, "H1", 100.0, 50.0, -100.0),
            Stream::linear(2, "C1", 30.0, 80.0, 100.0),
        ];
        let pinch = analyze_pinch(&streams, 20.0);
        let area = compute_area_target(&streams, &pinch, None, None);
        assert!((area.total_area - 5.0).abs() < 1e-6, "got {}", area.total_area);
    }

    #[test]
    fn dt_min_sweep_shows_classic_energy_vs_area_tradeoff() {
        let streams = vec![
            Stream::linear(1, "H1", 180.0, 80.0, -200.0),
            Stream::linear(2, "H2", 150.0, 40.0, -440.0),
            Stream::linear(3, "C1", 60.0, 180.0, 360.0),
            Stream::linear(4, "C2", 30.0, 130.0, 260.0),
        ];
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

        let at_5 = evaluate_targets(&streams, 5.0, &cost);
        let at_25 = evaluate_targets(&streams, 25.0, &cost);

        assert!(at_5.q_hot_min < at_25.q_hot_min);
        assert!(at_5.area_min > at_25.area_min);

        let opt = optimize_dt_min(&streams, 2.0, 40.0, &cost);
        assert!(opt.total_annual_cost <= at_5.total_annual_cost + 1e-6);
        assert!(opt.total_annual_cost <= at_25.total_annual_cost + 1e-6);
    }

    #[test]
    fn hint_legacy_annualization_matches_ghidra_fun_0045a370() {
        let cost = CostModel {
            interest_rate: 0.10,
            lifetime_years: 5.0,
            lang_factor: 3.4,
            ..CostModel::default()
        };
        // (1/5) * (1 + 1.1 + 1.21 + 1.331 + 1.4641) = 6.1051 / 5 = 1.22102
        let mult = cost.hint_capital_multiplier();
        assert!((mult - 1.22102).abs() < 1e-9, "got {mult}");

        let installed = 100_000.0;
        let tot_hint = cost.total_capital_with_mode(installed, AnnualizationMode::HintLegacy);
        let ann_hint = cost.annualized_capital_with_mode(installed, AnnualizationMode::HintLegacy);
        let ann_crf = cost.annualized_capital_with_mode(installed, AnnualizationMode::StandardCrf);
        assert!((tot_hint - 122_102.0).abs() < 1e-6);
        assert!((ann_hint - 24_420.4).abs() < 1e-6);
        assert!((ann_crf - 26_379.748079).abs() < 1e-3);

        // At 0% interest both modes agree identically
        let zero_i = CostModel {
            interest_rate: 0.0,
            lifetime_years: 5.0,
            ..cost
        };
        let a_crf = zero_i.annualized_capital_with_mode(installed, AnnualizationMode::StandardCrf);
        let a_hint = zero_i.annualized_capital_with_mode(installed, AnnualizationMode::HintLegacy);
        assert!((a_crf - 20_000.0).abs() < 1e-9);
        assert!((a_hint - 20_000.0).abs() < 1e-9);
    }
}
