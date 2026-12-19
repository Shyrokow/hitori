//! Modern JSON project document (`.hint.json` v2) combining streams, utilities, splits,
//! heat exchangers, Integrity Areas, shell/exergy/retrofit settings, and economic settings.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::hen::{HeatExchanger, HeatExchangerNetwork, StreamSplit, Utility};
use crate::model::{IntegrityArea, Project};
use crate::targeting::CostModel;

/// Capital cost annualization formula mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AnnualizationMode {
    /// Standard textbook Capital Recovery Factor (Smith 2000, eq. 4.52):
    /// `AF = i·(1+i)^N / ((1+i)^N - 1)`.
    #[default]
    StandardCrf,
    /// Exact HINT 2.2 `FUN_0045a370` compatibility mode:
    /// financed capital `C_tot = Lang · Σ_{k=0..⌈N⌉-1} (C_cap / N) · (1+i)^k`, annualized `C_tot / N`.
    HintLegacy,
}

/// Configuration for 1-2 shell-and-tube targeting, exergy ambient temperature, annualization, and retrofit analysis.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnalysisSettings {
    /// Whether to include 1-2 shell-and-tube `F_T` & Ahmad-Smith shell count targeting.
    pub use_1_2_shells: bool,
    /// `X_P` safety factor for 1-2 shell targeting (Smith 2000: `0.9` corresponds to `F_T > 0.75`).
    pub x_p: f64,
    /// Maximum single shell area `A_shell,max` (`m²`) before splitting into extra shells.
    pub max_shell_area: f64,
    /// Evaluate capital cost target separately Above and Below Pinch (`PinchTech p. 21`) vs unified (`Smith 4.37`).
    pub split_capex_above_below: bool,
    /// Capital annualization formula (`StandardCrf` default vs exact `HintLegacy`).
    pub annualization_mode: AnnualizationMode,
    /// Ambient temperature `T_0` in Kelvin for Exergy analysis (default `298.15 K` = 25°C).
    pub t_ambient_k: f64,
    /// Optional existing plant heat transfer area (`m²`) for Retrofit targeting (α efficiency).
    pub existing_area_m2: Option<f64>,
    /// Optional existing plant hot utility consumption (`kW`) for Retrofit targeting.
    pub existing_hot_utility_kw: Option<f64>,
}

impl Default for AnalysisSettings {
    fn default() -> Self {
        Self {
            use_1_2_shells: true,
            x_p: 0.9,
            max_shell_area: 500.0,
            split_capex_above_below: false,
            annualization_mode: AnnualizationMode::StandardCrf,
            t_ambient_k: 298.15,
            existing_area_m2: None,
            existing_hot_utility_kw: None,
        }
    }
}

/// Serializable full workspace state saved in `.hint.json` and exchanged with Tauri UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceDocument {
    pub title: String,
    pub project: Project,
    pub utilities: Vec<Utility>,
    pub splits: Vec<StreamSplit>,
    pub exchangers: Vec<HeatExchanger>,
    pub cost_model: CostModel,
    /// Optional plant zones (`Integrity Areas`) grouping streams.
    #[serde(default)]
    pub integrity_areas: Vec<IntegrityArea>,
    /// If non-empty, restricts pinch/targeting calculations to streams in these Integrity Areas.
    #[serde(default)]
    pub active_integrity_area_ids: Vec<usize>,
    /// Shell targeting, Exergy, and Retrofit parameters.
    #[serde(default)]
    pub settings: AnalysisSettings,
}

impl WorkspaceDocument {
    /// Creates a new document from an imported legacy `.int` `Project`,
    /// preserving decoded HINT economics (utility prices, Lang factor, interest rate, payback time).
    pub fn from_project(title: impl Into<String>, project: Project) -> Self {
        let max_t = project
            .streams
            .iter()
            .map(|s| s.t_supply().max(s.t_target()))
            .fold(100.0_f64, f64::max);
        let min_t = project
            .streams
            .iter()
            .map(|s| s.t_supply().min(s.t_target()))
            .fold(25.0_f64, f64::min);

        let econ = project.economics;
        let hu_offset = econ.t_hot_util_offset.max(project.dt_min + 5.0);
        let hu_t = (max_t + hu_offset).ceil();
        let cu_in = (min_t - project.dt_min - 10.0).min(20.0).floor();
        let cu_out = (cu_in + 10.0)
            .min(min_t - project.dt_min.min(5.0))
            .max(cu_in);

        let mut hot_util = Utility::hot(
            1,
            "Горячая утилита (Пар ВД)",
            hu_t,
            hu_t,
            econ.h_hot_util,
            econ.op_cost_hot,
        );
        hot_util.cost = project.default_cost_1;

        let mut cold_util = Utility::cold(
            2,
            "Холодная утилита (Вода охл.)",
            cu_in,
            cu_out,
            econ.h_cold_util,
            econ.op_cost_cold,
        );
        cold_util.cost = project.default_cost_2;

        let utilities = vec![hot_util, cold_util];

        let cost_model = CostModel {
            exchanger_cost: project.default_cost_1,
            interest_rate: econ.interest_rate,
            lifetime_years: econ.payback_years,
            lang_factor: econ.lang_factor,
            hot_utility: Some(crate::targeting::UtilitySpec {
                t_supply: hu_t,
                t_target: hu_t,
                h: econ.h_hot_util,
                unit_cost: econ.op_cost_hot,
            }),
            cold_utility: Some(crate::targeting::UtilitySpec {
                t_supply: cu_in,
                t_target: cu_out,
                h: econ.h_cold_util,
                unit_cost: econ.op_cost_cold,
            }),
        };

        Self {
            title: title.into(),
            project,
            utilities,
            splits: Vec::new(),
            exchangers: Vec::new(),
            cost_model,
            integrity_areas: Vec::new(),
            active_integrity_area_ids: Vec::new(),
            settings: AnalysisSettings::default(),
        }
    }

    /// Returns the slice/filtered vector of streams active under the selected Integrity Areas.
    pub fn active_streams(&self) -> Vec<crate::model::Stream> {
        if self.active_integrity_area_ids.is_empty() {
            return self.project.streams.clone();
        }
        let mut allowed = std::collections::HashSet::new();
        for area in &self.integrity_areas {
            if self.active_integrity_area_ids.contains(&area.id) {
                for &sid in &area.stream_ids {
                    allowed.insert(sid);
                }
            }
        }
        for s in &self.project.streams {
            if let Some(aid) = s.integrity_area_id
                && self.active_integrity_area_ids.contains(&aid)
            {
                allowed.insert(s.id);
            }
        }
        self.project
            .streams
            .iter()
            .filter(|s| allowed.contains(&s.id))
            .cloned()
            .collect()
    }

    /// Reconstructs a `HeatExchangerNetwork` engine instance from this document.
    pub fn to_hen(&self) -> HeatExchangerNetwork {
        let mut hen = HeatExchangerNetwork::new(self.project.streams.clone(), self.project.dt_min);
        for u in &self.utilities {
            hen.add_utility(u.clone());
        }
        for sp in &self.splits {
            let _ = hen.set_split(sp.clone());
        }
        for hx in &self.exchangers {
            hen.load_exchanger_raw(hx.clone());
        }
        hen
    }

    /// Updates this document's HEN state (utilities, splits, exchangers) from a modified `HeatExchangerNetwork`.
    pub fn sync_from_hen(&mut self, hen: &HeatExchangerNetwork) {
        self.project.dt_min = hen.dt_min;
        self.project.streams = hen.streams.clone();
        self.utilities = hen.utilities.clone();
        self.splits = hen.splits.clone();
        self.exchangers = hen.exchangers.clone();
    }

    pub fn save_json(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| e.to_string())
    }

    pub fn load_json(path: impl AsRef<Path>) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())
    }

    /// Creates a clean empty workspace ready for manual stream authoring.
    #[allow(clippy::too_many_arguments)]
    pub fn empty(
        title: impl Into<String>,
        dt_min: f64,
        temperature_scale: crate::model::TemperatureScale,
        include_default_utilities: bool,
        hot_util_temp: Option<f64>,
        cold_util_in: Option<f64>,
        cold_util_out: Option<f64>,
        hot_util_cost: f64,
        cold_util_cost: f64,
        lang_factor: f64,
        interest_rate: f64,
        lifetime_years: f64,
        annualization_mode: AnnualizationMode,
    ) -> Self {
        let is_kelvin = temperature_scale == crate::model::TemperatureScale::Kelvin;
        let offset = if is_kelvin { 273.15 } else { 0.0 };
        let hu_t = hot_util_temp.unwrap_or(220.0 + offset);
        let cu_in = cold_util_in.unwrap_or(20.0 + offset);
        let cu_out = cold_util_out.unwrap_or(30.0 + offset).max(cu_in);

        let mut project = Project {
            dt_min: dt_min.max(0.5),
            temperature_scale,
            ..Default::default()
        };
        project.economics.op_cost_hot = hot_util_cost.max(0.0);
        project.economics.op_cost_cold = cold_util_cost.max(0.0);
        project.economics.lang_factor = lang_factor.max(0.1);
        project.economics.interest_rate = interest_rate.max(0.0);
        project.economics.payback_years = lifetime_years.max(0.5);

        let mut utilities = Vec::new();
        if include_default_utilities {
            let mut hu = Utility::hot(
                1,
                if is_kelvin {
                    format!("Пар ВД ({hu_t:.0} K)")
                } else {
                    format!("Пар ВД ({hu_t:.0}°C)")
                },
                hu_t,
                hu_t,
                2.0,
                project.economics.op_cost_hot,
            );
            hu.cost = project.default_cost_1;
            let mut cu = Utility::cold(
                2,
                if is_kelvin {
                    format!("Оборотная вода ({cu_in:.0}→{cu_out:.0} K)")
                } else {
                    format!("Оборотная вода ({cu_in:.0}→{cu_out:.0}°C)")
                },
                cu_in,
                cu_out,
                2.0,
                project.economics.op_cost_cold,
            );
            cu.cost = project.default_cost_2;
            utilities.push(hu);
            utilities.push(cu);
        }

        let cost_model = CostModel {
            exchanger_cost: project.default_cost_1,
            interest_rate: project.economics.interest_rate,
            lifetime_years: project.economics.payback_years,
            lang_factor: project.economics.lang_factor,
            hot_utility: Some(crate::targeting::UtilitySpec {
                t_supply: hu_t,
                t_target: hu_t,
                h: 2.0,
                unit_cost: project.economics.op_cost_hot,
            }),
            cold_utility: Some(crate::targeting::UtilitySpec {
                t_supply: cu_in,
                t_target: cu_out,
                h: 2.0,
                unit_cost: project.economics.op_cost_cold,
            }),
        };

        let settings = AnalysisSettings {
            annualization_mode,
            ..Default::default()
        };

        Self {
            title: title.into(),
            project,
            utilities,
            splits: Vec::new(),
            exchangers: Vec::new(),
            cost_model,
            integrity_areas: Vec::new(),
            active_integrity_area_ids: Vec::new(),
            settings,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exergy::analyze_exergy;
    use crate::feasibility::analyze_feasibility;
    use crate::loops::{build_disturbances_matrix, build_maximum_tree, build_nam, find_loops, find_paths};
    use crate::model::TemperatureScale;
    use crate::pinch::analyze_pinch;
    use crate::sensitivity::analyze_plus_minus;
    use crate::targeting::evaluate_targets_with_settings;
    use crate::utilities::fit_utilities_to_gcc;

    #[test]
    fn empty_workspace_analyzes_cleanly_without_panics_or_nans() {
        let doc = WorkspaceDocument::empty(
            "Новый проект",
            10.0,
            TemperatureScale::Celsius,
            true,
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
        assert!(doc.project.streams.is_empty());
        assert_eq!(doc.utilities.len(), 2);

        let streams = doc.active_streams();
        let pinch = analyze_pinch(&streams, doc.project.dt_min);
        assert_eq!(pinch.q_hot_min, 0.0);
        assert_eq!(pinch.q_cold_min, 0.0);
        let targets =
            evaluate_targets_with_settings(&streams, doc.project.dt_min, &doc.cost_model, &doc.settings);
        assert!(targets.total_annual_cost.is_finite());
        let util_fit = fit_utilities_to_gcc(&pinch, &doc.utilities);
        assert!(util_fit.utility_pinches.is_empty());
        let _feas = analyze_feasibility(&streams, &pinch);
        let hen = doc.to_hen();
        let eval = hen.evaluate(&doc.cost_model);
        assert!(!eval.has_errors);
        let _rpa = hen.remaining_problem_analysis(&doc.cost_model);
        let _nam = build_nam(&hen);
        let _mt = build_maximum_tree(&hen);
        assert!(find_loops(&hen).is_empty());
        assert!(find_paths(&hen).is_empty());
        let _dist = build_disturbances_matrix(&hen);
        let ex = analyze_exergy(
            &streams,
            &pinch,
            &doc.cost_model,
            &hen,
            &eval,
            doc.project.temperature_scale,
            doc.settings.t_ambient_k,
        );
        assert!(ex.target_required_exergy_kw.is_finite());
        assert!(analyze_plus_minus(&streams, &pinch).is_empty());
    }
}
