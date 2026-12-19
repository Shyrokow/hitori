//! Pinch Design Method (PDM) Feasibility checks (Above Pinch & Below Pinch).

use serde::{Deserialize, Serialize};

use crate::model::{Stream, StreamKind};
use crate::pinch::PinchResult;

const EPS: f64 = 1e-7;

/// Which side of the pinch is being evaluated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PinchSide {
    Above,
    Below,
}

/// Summary of a stream touching the pinch on a given side.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PinchStreamInfo {
    pub stream_id: usize,
    pub name: String,
    pub kind: StreamKind,
    /// `None` represents an isothermal phase-change stream (`CP = ∞`).
    pub mcp: Option<f64>,
}

/// Pairwise feasibility check between a hot stream and a cold stream at the pinch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchFeasibility {
    pub hot_stream_id: usize,
    pub cold_stream_id: usize,
    pub hot_mcp: Option<f64>,
    pub cold_mcp: Option<f64>,
    pub feasible: bool,
    pub reason: String,
}

/// Complete feasibility report for one side of the pinch (Above or Below).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SideFeasibility {
    pub side: PinchSide,
    pub hot_streams_at_pinch: Vec<PinchStreamInfo>,
    pub cold_streams_at_pinch: Vec<PinchStreamInfo>,
    /// True if the stream count criterion is satisfied (`N_H <= N_C` above, `N_H >= N_C` below).
    pub count_criterion_met: bool,
    pub split_recommendation: Option<String>,
    pub matches: Vec<MatchFeasibility>,
}

/// Combined feasibility analysis for both sides of the primary pinch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeasibilityReport {
    pub t_pinch_hot: Option<f64>,
    pub t_pinch_cold: Option<f64>,
    pub above: SideFeasibility,
    pub below: SideFeasibility,
}

fn touches_pinch_above(s: &Stream, t_hot_p: f64, t_cold_p: f64) -> bool {
    if s.duty() <= EPS {
        return false;
    }
    let t_max = s.t_supply().max(s.t_target());
    let t_min = s.t_supply().min(s.t_target());
    match s.kind() {
        StreamKind::Hot => {
            if s.is_phase_change {
                (t_max - t_hot_p).abs() < EPS
            } else {
                t_max > t_hot_p + EPS && t_min <= t_hot_p + EPS
            }
        }
        StreamKind::Cold => {
            if s.is_phase_change {
                (t_min - t_cold_p).abs() < EPS
            } else {
                t_max > t_cold_p + EPS && t_min <= t_cold_p + EPS
            }
        }
    }
}

fn touches_pinch_below(s: &Stream, t_hot_p: f64, t_cold_p: f64) -> bool {
    if s.duty() <= EPS {
        return false;
    }
    let t_max = s.t_supply().max(s.t_target());
    let t_min = s.t_supply().min(s.t_target());
    match s.kind() {
        StreamKind::Hot => {
            if s.is_phase_change {
                (t_max - t_hot_p).abs() < EPS
            } else {
                t_min < t_hot_p - EPS && t_max >= t_hot_p - EPS
            }
        }
        StreamKind::Cold => {
            if s.is_phase_change {
                (t_min - t_cold_p).abs() < EPS
            } else {
                t_min < t_cold_p - EPS && t_max >= t_cold_p - EPS
            }
        }
    }
}

fn mcp_value(opt: Option<f64>) -> f64 {
    opt.unwrap_or(f64::INFINITY)
}

fn eval_side(
    streams: &[Stream],
    side: PinchSide,
    t_hot_p: Option<f64>,
    t_cold_p: Option<f64>,
) -> SideFeasibility {
    let (Some(th), Some(tc)) = (t_hot_p, t_cold_p) else {
        return SideFeasibility {
            side,
            hot_streams_at_pinch: Vec::new(),
            cold_streams_at_pinch: Vec::new(),
            count_criterion_met: true,
            split_recommendation: None,
            matches: Vec::new(),
        };
    };

    let mut hots = Vec::new();
    let mut colds = Vec::new();

    for s in streams {
        let touches = match side {
            PinchSide::Above => touches_pinch_above(s, th, tc),
            PinchSide::Below => touches_pinch_below(s, th, tc),
        };
        if !touches {
            continue;
        }
        let info = PinchStreamInfo {
            stream_id: s.id,
            name: s.name.clone(),
            kind: s.kind(),
            mcp: s.mcp(),
        };
        match s.kind() {
            StreamKind::Hot => hots.push(info),
            StreamKind::Cold => colds.push(info),
        }
    }

    let (count_criterion_met, split_recommendation) = match side {
        PinchSide::Above => {
            if hots.len() <= colds.len() {
                (true, None)
            } else {
                (
                    false,
                    Some(format!(
                        "Выше пинча: N_H ({}) > N_C ({}) — расщепите холодный поток, чтобы выполнить N_H ≤ N_C",
                        hots.len(),
                        colds.len()
                    )),
                )
            }
        }
        PinchSide::Below => {
            if hots.len() >= colds.len() {
                (true, None)
            } else {
                (
                    false,
                    Some(format!(
                        "Ниже пинча: N_H ({}) < N_C ({}) — расщепите горячий поток, чтобы выполнить N_H ≥ N_C",
                        hots.len(),
                        colds.len()
                    )),
                )
            }
        }
    };

    let mut matches = Vec::with_capacity(hots.len() * colds.len());
    for h in &hots {
        for c in &colds {
            let cph = mcp_value(h.mcp);
            let cpc = mcp_value(c.mcp);
            let (feasible, reason) = match side {
                PinchSide::Above => {
                    if cph <= cpc + EPS {
                        (true, "Выполнено правило CP_H ≤ CP_C выше пинча".to_string())
                    } else {
                        (
                            false,
                            format!(
                                "Нарушено правило выше пинча: CP_H ({cph:.3}) > CP_C ({cpc:.3}) — расщепите горячий поток или выберите другую пару"
                            ),
                        )
                    }
                }
                PinchSide::Below => {
                    if cph + EPS >= cpc {
                        (true, "Выполнено правило CP_H ≥ CP_C ниже пинча".to_string())
                    } else {
                        (
                            false,
                            format!(
                                "Нарушено правило ниже пинча: CP_H ({cph:.3}) < CP_C ({cpc:.3}) — расщепите холодный поток или выберите другую пару"
                            ),
                        )
                    }
                }
            };
            matches.push(MatchFeasibility {
                hot_stream_id: h.stream_id,
                cold_stream_id: c.stream_id,
                hot_mcp: h.mcp,
                cold_mcp: c.mcp,
                feasible,
                reason,
            });
        }
    }

    SideFeasibility {
        side,
        hot_streams_at_pinch: hots,
        cold_streams_at_pinch: colds,
        count_criterion_met,
        split_recommendation,
        matches,
    }
}

/// Evaluates Pinch Design Method feasibility criteria above and below the primary pinch.
pub fn analyze_feasibility(streams: &[Stream], pinch: &PinchResult) -> FeasibilityReport {
    let th = pinch.t_pinch_hot();
    let tc = pinch.t_pinch_cold();
    FeasibilityReport {
        t_pinch_hot: th,
        t_pinch_cold: tc,
        above: eval_side(streams, PinchSide::Above, th, tc),
        below: eval_side(streams, PinchSide::Below, th, tc),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pinch::analyze_pinch;

    #[test]
    fn detects_stream_count_and_cp_rules_for_linnhoff_problem() {
        // Classic 4-stream problem: Pinch = 150°C (Hot) / 140°C (Cold)
        // Above pinch: H1 (180->80, CP=2.0) touches 150; H2 (150->40) starts AT 150 so it is BELOW;
        //              C1 (60->180, CP=3.0) touches 140; C2 (30->130) is strictly BELOW.
        // -> Above pinch: H1 (2.0) vs C1 (3.0) -> N_H=1 <= N_C=1, CP_H <= CP_C -> FEASIBLE!
        // Below pinch: H1 (2.0) & H2 (4.0) vs C1 (3.0) -> N_H=2 >= N_C=1;
        //              H2 (4.0) >= C1 (3.0) feasible, H1 (2.0) < C1 (3.0) infeasible!
        let streams = vec![
            Stream::linear(1, "H1", 180.0, 80.0, -200.0),
            Stream::linear(2, "H2", 150.0, 40.0, -440.0),
            Stream::linear(3, "C1", 60.0, 180.0, 360.0),
            Stream::linear(4, "C2", 30.0, 130.0, 260.0),
        ];
        let pinch = analyze_pinch(&streams, 10.0);
        let feas = analyze_feasibility(&streams, &pinch);

        assert!(feas.above.count_criterion_met);
        assert_eq!(feas.above.hot_streams_at_pinch.len(), 1);
        assert_eq!(feas.above.cold_streams_at_pinch.len(), 1);
        assert!(feas.above.matches[0].feasible);

        assert!(feas.below.count_criterion_met);
        assert_eq!(feas.below.hot_streams_at_pinch.len(), 2);
        assert_eq!(feas.below.cold_streams_at_pinch.len(), 1);
        let h1_c1 = feas
            .below
            .matches
            .iter()
            .find(|m| m.hot_stream_id == 1 && m.cold_stream_id == 3)
            .unwrap();
        let h2_c1 = feas
            .below
            .matches
            .iter()
            .find(|m| m.hot_stream_id == 2 && m.cold_stream_id == 3)
            .unwrap();
        assert!(!h1_c1.feasible);
        assert!(h2_c1.feasible);
    }
}
