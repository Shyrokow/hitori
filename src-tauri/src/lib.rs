use std::collections::HashMap;
use std::path::{Path, PathBuf};

use hint_core::cost_catalog::{
    equipment_catalog, estimate_cost_correlation_detailed, lang_factor_breakdown,
    material_catalog, pressure_catalog, CostCorrelationEstimate, EquipmentTypeEntry,
    LangFactorBreakdown, LangProcessType, MaterialFactorEntry, PressureFactorEntry,
    CEPCI_1999_BASE,
};
use hint_core::document::{AnalysisSettings, AnnualizationMode, WorkspaceDocument};
use hint_core::exergy::{analyze_exergy, ExergyAnalysisResult};
use hint_core::expr::{sample_stream_formula, FormulaMode};
use hint_core::feasibility::{analyze_feasibility, FeasibilityReport};
use hint_core::hen::{
    DfpExchangerSegment, ExchangerProfilePoint, ExchangerSide, ExchangerSpec,
    FixedUaSimulationResult, HeatExchanger, HenIssue, NetworkEvaluation, ParametricExchangerSpec,
    RemainingProblemResult, StreamSplit, Utility,
};
use hint_core::legacy_int::{load_int_workspace, save_int_file};
use hint_core::loops::{
    analyze_shift_cost, apply_shift, build_disturbances_matrix, build_maximum_tree, build_nam,
    find_loops, find_paths, DisturbancesMatrix, HeatLoadLoop, HeatLoadPath, MaximumTree,
    NodeAdjacencyMatrix, ShiftCostPoint, ShiftStep,
};
use hint_core::model::{PhysicalProperties, Stream, StreamKind, TempEnthalpyPoint, TemperatureScale};
use hint_core::pinch::{analyze_pinch, PinchResult};
use hint_core::report::{generate_html_report, generate_markdown_report, ReportSections};
use hint_core::retrofit::{analyze_retrofit, RetrofitAnalysisResult};
use hint_core::sensitivity::{
    analyze_plus_minus, run_network_sensitivity, run_sensitivity, run_sensitivity_with_sweep,
    NetworkSensitivityParameter, NetworkSensitivityResult, PlusMinusHint, SensitivityParameter,
    SensitivityResult, SweepValues,
};
use hint_core::targeting::{
    compute_area_and_shell_target, evaluate_targets_with_settings, optimize_dt_min_with_settings,
    sweep_dt_min_with_settings, AreaTargetResult, CostModel, TargetSummary,
};
use hint_core::thermal::{
    estimate_film_h, verify_exchanger_thermal, HtcCorrelation, HtcEstimate,
    ThermalVerificationInput, ThermalVerificationResult,
};
use hint_core::utilities::{
    evaluate_furnace, fit_utilities_to_gcc, FurnaceEvaluation, UtilityPlacementResult,
};
use serde::{Deserialize, Serialize};

/// Complete computed analysis snapshot sent to the Desktop Workbench frontend in a single IPC call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceAnalysis {
    pub document: WorkspaceDocument,
    pub pinch: PinchResult,
    pub targets: TargetSummary,
    pub process_area: AreaTargetResult,
    pub utility_placement: UtilityPlacementResult,
    pub feasibility: FeasibilityReport,
    pub hen_eval: NetworkEvaluation,
    pub dfp_exchangers: Vec<DfpExchangerSegment>,
    pub exchanger_profiles: HashMap<usize, Vec<ExchangerProfilePoint>>,
    pub remaining_problem: RemainingProblemResult,
    pub nam: NodeAdjacencyMatrix,
    pub nam_dat: String,
    pub max_tree: MaximumTree,
    pub loops: Vec<HeatLoadLoop>,
    pub paths: Vec<HeatLoadPath>,
    pub disturbances: DisturbancesMatrix,
    pub exergy: ExergyAnalysisResult,
    pub plus_minus_hints: Vec<PlusMinusHint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SampleFileInfo {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DtMinSweepResponse {
    pub points: Vec<TargetSummary>,
    pub optimum: TargetSummary,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum PlacementMode {
    AbovePinch,
    BelowPinch,
    FromInlets,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaceExchangerRequest {
    pub name: String,
    pub mode: PlacementMode,
    pub hot: ExchangerSide,
    pub cold: ExchangerSide,
    pub t_hot_anchor: Option<f64>,
    pub t_cold_anchor: Option<f64>,
    pub spec: ExchangerSpec,
    pub shells: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaceParametricExchangerRequest {
    pub exchanger_id: Option<usize>,
    pub name: String,
    pub hot: ExchangerSide,
    pub cold: ExchangerSide,
    pub spec: ParametricExchangerSpec,
    pub shells: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParametricPreviewResult {
    pub is_solved: bool,
    pub duty: f64,
    pub t_hot_in: f64,
    pub t_hot_out: f64,
    pub t_cold_in: f64,
    pub t_cold_out: f64,
    pub dt_hot_end: f64,
    pub dt_cold_end: f64,
    pub dt_lm: Option<f64>,
    pub ft_factor: Option<f64>,
    pub area: Option<f64>,
    pub capital_cost: f64,
    pub operating_cost: f64,
    pub issues: Vec<HenIssue>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostCatalogResponse {
    pub cepci_base: f64,
    pub equipment: Vec<EquipmentTypeEntry>,
    pub materials: Vec<MaterialFactorEntry>,
    pub pressures: Vec<PressureFactorEntry>,
    pub lang_fluids: LangFactorBreakdown,
    pub lang_fluids_solids: LangFactorBreakdown,
    pub lang_solids: LangFactorBreakdown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedReport {
    pub html: String,
    pub markdown: String,
}

fn compute_analysis(mut document: WorkspaceDocument) -> WorkspaceAnalysis {
    let active_streams = document.active_streams();
    let pinch = analyze_pinch(&active_streams, document.project.dt_min);
    let targets = evaluate_targets_with_settings(
        &active_streams,
        document.project.dt_min,
        &document.cost_model,
        &document.settings,
    );
    let process_area = compute_area_and_shell_target(
        &active_streams,
        &pinch,
        None,
        None,
        document.settings.x_p,
        document.settings.max_shell_area,
        None,
    );
    let utility_placement = fit_utilities_to_gcc(&pinch, &document.utilities);
    let util_pinch_temps: Vec<f64> = utility_placement
        .utility_pinches
        .iter()
        .map(|u| u.t_shifted)
        .collect();
    let feasibility = analyze_feasibility(&active_streams, &pinch);

    let mut hen = document.to_hen();
    let _solver_issues = hen.solve_network(&util_pinch_temps);
    document.exchangers = hen.exchangers.clone();

    let mut hen_eval = hen.evaluate_with_pinches(
        &document.cost_model,
        document.settings.annualization_mode,
        &util_pinch_temps,
    );
    let area_warnings = hen.check_integrity_area_warnings(&document.integrity_areas);
    hen_eval.issues.extend(area_warnings);

    let dfp_exchangers = hen.dfp_exchanger_segments();
    let mut exchanger_profiles = HashMap::with_capacity(hen.exchangers.len());
    for hx in &hen.exchangers {
        exchanger_profiles.insert(hx.id, hen.exchanger_tq_profile(hx.id, 16));
    }

    let remaining_problem = hen.remaining_problem_analysis(&document.cost_model);
    let nam = build_nam(&hen);
    let nam_dat = nam.to_dat_string();
    let max_tree = build_maximum_tree(&hen);
    let loops = find_loops(&hen);
    let paths = find_paths(&hen);
    let disturbances = build_disturbances_matrix(&hen);
    let exergy = analyze_exergy(
        &active_streams,
        &pinch,
        &document.cost_model,
        &hen,
        &hen_eval,
        document.project.temperature_scale,
        document.settings.t_ambient_k,
    );
    let plus_minus_hints = analyze_plus_minus(&active_streams, &pinch);

    WorkspaceAnalysis {
        document,
        pinch,
        targets,
        process_area,
        utility_placement,
        feasibility,
        hen_eval,
        dfp_exchangers,
        exchanger_profiles,
        remaining_problem,
        nam,
        nam_dat,
        max_tree,
        loops,
        paths,
        disturbances,
        exergy,
        plus_minus_hints,
    }
}

#[tauri::command]
fn list_sample_int_files() -> Vec<SampleFileInfo> {
    let mut dirs_to_check = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        dirs_to_check.push(cwd.clone());
        if let Some(parent) = cwd.parent() {
            dirs_to_check.push(parent.to_path_buf());
        }
    }

    let mut found = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for dir in dirs_to_check {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path: PathBuf = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("int") {
                let path_str = path.to_string_lossy().to_string();
                if seen.insert(path_str.clone()) {
                    let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path_str.clone());
                    found.push(SampleFileInfo {
                        name,
                        path: path_str,
                        size_bytes,
                    });
                }
            }
        }
    }

    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

#[tauri::command]
fn open_int_file(path: String) -> Result<WorkspaceAnalysis, String> {
    let p = Path::new(&path);
    let doc = load_int_workspace(p).map_err(|e| e.to_string())?;
    Ok(compute_analysis(doc))
}

#[tauri::command]
fn export_int_file(path: String, document: WorkspaceDocument) -> Result<(), String> {
    save_int_file(&document, path)
}

#[tauri::command]
fn open_json_file(path: String) -> Result<WorkspaceAnalysis, String> {
    let doc = WorkspaceDocument::load_json(path)?;
    Ok(compute_analysis(doc))
}

#[tauri::command]
fn save_json_file(path: String, document: WorkspaceDocument) -> Result<(), String> {
    document.save_json(path)
}

#[tauri::command]
fn save_text_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(path, content).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_binary_file(path: String, bytes: Vec<u8>) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Deserialize)]
struct NewEmptyWorkspaceRequest {
    title: String,
    dt_min: f64,
    temperature_scale: TemperatureScale,
    include_default_utilities: bool,
    hot_util_temp: Option<f64>,
    cold_util_in: Option<f64>,
    cold_util_out: Option<f64>,
    hot_util_cost: Option<f64>,
    cold_util_cost: Option<f64>,
    lang_factor: Option<f64>,
    interest_rate: Option<f64>,
    lifetime_years: Option<f64>,
    annualization_mode: Option<AnnualizationMode>,
}

#[tauri::command]
fn new_empty_workspace(req: Option<NewEmptyWorkspaceRequest>) -> WorkspaceAnalysis {
    let r = req.unwrap_or(NewEmptyWorkspaceRequest {
        title: "Новый проект".to_string(),
        dt_min: 10.0,
        temperature_scale: TemperatureScale::Celsius,
        include_default_utilities: true,
        hot_util_temp: None,
        cold_util_in: None,
        cold_util_out: None,
        hot_util_cost: None,
        cold_util_cost: None,
        lang_factor: None,
        interest_rate: None,
        lifetime_years: None,
        annualization_mode: None,
    });
    let doc = WorkspaceDocument::empty(
        if r.title.trim().is_empty() {
            "Новый проект".to_string()
        } else {
            r.title.trim().to_string()
        },
        r.dt_min,
        r.temperature_scale,
        r.include_default_utilities,
        r.hot_util_temp,
        r.cold_util_in,
        r.cold_util_out,
        r.hot_util_cost.unwrap_or(80.0),
        r.cold_util_cost.unwrap_or(15.0),
        r.lang_factor.unwrap_or(3.4),
        r.interest_rate.unwrap_or(0.10),
        r.lifetime_years.unwrap_or(5.0),
        r.annualization_mode.unwrap_or(AnnualizationMode::StandardCrf),
    );
    compute_analysis(doc)
}

#[tauri::command]
fn new_demo_workspace() -> WorkspaceAnalysis {
    let mut project = hint_core::model::Project {
        dt_min: 10.0,
        ..Default::default()
    };
    project.streams = vec![
        Stream::linear(1, "Горячий поток H1 (продукт)", 180.0, 80.0, -200.0),
        Stream::linear(2, "Горячий поток H2 (кубовый)", 150.0, 40.0, -440.0),
        Stream::linear(3, "Холодный поток C1 (сырьё)", 60.0, 180.0, 360.0),
        Stream::linear(4, "Холодный поток C2 (питание)", 30.0, 130.0, 260.0),
    ];
    let mut doc = WorkspaceDocument::from_project("Демо-проект (Linnhoff 4-stream)", project);
    doc.utilities = vec![
        Utility::hot(1, "Пар СД (170°C)", 170.0, 170.0, 2.0, 65.0),
        Utility::hot(2, "Пар ВД (220°C)", 220.0, 220.0, 2.0, 110.0),
        Utility::cold(3, "Оборотная вода (15→25°C)", 15.0, 25.0, 2.0, 15.0),
    ];
    compute_analysis(doc)
}

#[tauri::command]
async fn analyze_workspace(document: WorkspaceDocument) -> Result<WorkspaceAnalysis, String> {
    tauri::async_runtime::spawn_blocking(move || compute_analysis(document))
        .await
        .map_err(|e| format!("Ошибка фонового расчёта: {e}"))
}

#[tauri::command]
async fn sweep_dt_min_cmd(
    streams: Vec<Stream>,
    dt_start: f64,
    dt_end: f64,
    steps: usize,
    cost_model: CostModel,
    settings: Option<AnalysisSettings>,
) -> Result<DtMinSweepResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let cfg = settings.unwrap_or_default();
        let points = sweep_dt_min_with_settings(&streams, dt_start, dt_end, steps, &cost_model, &cfg);
        let optimum = optimize_dt_min_with_settings(&streams, dt_start, dt_end, &cost_model, &cfg);
        DtMinSweepResponse { points, optimum }
    })
    .await
    .map_err(|e| format!("Ошибка фонового сканирования ΔT_min: {e}"))
}

#[tauri::command]
fn place_exchanger_cmd(
    mut document: WorkspaceDocument,
    req: PlaceExchangerRequest,
) -> Result<WorkspaceAnalysis, String> {
    let mut hen = document.to_hen();
    let new_id = match req.mode {
        PlacementMode::AbovePinch => hen.place_above_pinch(
            req.name,
            req.hot,
            req.cold,
            req.t_hot_anchor,
            req.t_cold_anchor,
            req.spec,
        )?,
        PlacementMode::BelowPinch => hen.place_below_pinch(
            req.name,
            req.hot,
            req.cold,
            req.t_hot_anchor,
            req.t_cold_anchor,
            req.spec,
        )?,
        PlacementMode::FromInlets => hen.place_from_inlets(
            req.name,
            req.hot,
            req.cold,
            req.t_hot_anchor,
            req.t_cold_anchor,
            req.spec,
        )?,
    };
    if let Some(hx) = hen.exchangers.iter_mut().find(|e| e.id == new_id) {
        hx.shells = req.shells;
    }
    document.sync_from_hen(&hen);
    Ok(compute_analysis(document))
}

#[tauri::command]
fn place_parametric_exchanger_cmd(
    mut document: WorkspaceDocument,
    req: PlaceParametricExchangerRequest,
) -> Result<WorkspaceAnalysis, String> {
    let active_streams = document.active_streams();
    let pinch = analyze_pinch(&active_streams, document.project.dt_min);
    let util_pinch_temps: Vec<f64> = fit_utilities_to_gcc(&pinch, &document.utilities)
        .utility_pinches
        .into_iter()
        .map(|u| u.t_shifted)
        .collect();

    let mut hen = document.to_hen();
    if let Some(target_id) = req.exchanger_id {
        if let Some(slot) = hen.exchangers.iter_mut().find(|e| e.id == target_id) {
            slot.name = req.name;
            slot.hot = req.hot;
            slot.cold = req.cold;
            slot.spec = Some(req.spec);
            slot.shells = req.shells;
            slot.is_solved = false;
        } else {
            return Err(format!("Теплообменник #{target_id} не найден"));
        }
        let _ = hen.solve_network(&util_pinch_temps);
    } else {
        let _ = hen.add_parametric_exchanger(
            req.name,
            req.hot,
            req.cold,
            req.spec,
            req.shells,
            &util_pinch_temps,
        )?;
    }
    document.sync_from_hen(&hen);
    Ok(compute_analysis(document))
}

#[tauri::command]
fn preview_parametric_exchanger_cmd(
    document: WorkspaceDocument,
    req: PlaceParametricExchangerRequest,
) -> Result<ParametricPreviewResult, String> {
    let active_streams = document.active_streams();
    let pinch = analyze_pinch(&active_streams, document.project.dt_min);
    let util_pinch_temps: Vec<f64> = fit_utilities_to_gcc(&pinch, &document.utilities)
        .utility_pinches
        .into_iter()
        .map(|u| u.t_shifted)
        .collect();

    let mut hen = document.to_hen();
    let target_id = if let Some(eid) = req.exchanger_id {
        if let Some(slot) = hen.exchangers.iter_mut().find(|e| e.id == eid) {
            slot.name = req.name;
            slot.hot = req.hot;
            slot.cold = req.cold;
            slot.spec = Some(req.spec);
            slot.shells = req.shells;
            slot.is_solved = false;
        } else {
            return Err(format!("Теплообменник #{eid} не найден"));
        }
        let _ = hen.solve_network(&util_pinch_temps);
        eid
    } else {
        let (new_id, _) = hen.add_parametric_exchanger(
            req.name,
            req.hot,
            req.cold,
            req.spec,
            req.shells,
            &util_pinch_temps,
        )?;
        new_id
    };

    let eval = hen.evaluate_with_pinches(
        &document.cost_model,
        document.settings.annualization_mode,
        &util_pinch_temps,
    );
    let hx = hen
        .exchangers
        .iter()
        .find(|e| e.id == target_id)
        .ok_or("Preview exchanger missing")?;
    let res = eval
        .exchangers
        .iter()
        .find(|r| r.exchanger_id == target_id)
        .ok_or("Preview exchanger result missing")?;

    // Include any global issues touching this exchanger (e.g. OVERLAPPING_INTERVALS)
    let mut combined_issues = res.issues.clone();
    for iss in &eval.issues {
        if iss.exchanger_id == Some(target_id)
            && !combined_issues
                .iter()
                .any(|x| x.code == iss.code && x.message == iss.message)
        {
            combined_issues.push(iss.clone());
        }
    }

    Ok(ParametricPreviewResult {
        is_solved: hx.is_solved,
        duty: hx.duty,
        t_hot_in: hx.t_hot_in,
        t_hot_out: hx.t_hot_out,
        t_cold_in: hx.t_cold_in,
        t_cold_out: hx.t_cold_out,
        dt_hot_end: res.dt_hot_end,
        dt_cold_end: res.dt_cold_end,
        dt_lm: res.dt_lm,
        ft_factor: res.ft_factor,
        area: res.area,
        capital_cost: res.capital_cost,
        operating_cost: res.operating_cost,
        issues: combined_issues,
    })
}

#[tauri::command]
fn update_exchanger_cmd(
    mut document: WorkspaceDocument,
    exchanger: HeatExchanger,
) -> Result<WorkspaceAnalysis, String> {
    if let Some(slot) = document
        .exchangers
        .iter_mut()
        .find(|e| e.id == exchanger.id)
    {
        *slot = exchanger;
        Ok(compute_analysis(document))
    } else {
        Err(format!("Теплообменник #{} не найден", exchanger.id))
    }
}

#[tauri::command]
fn remove_exchanger_cmd(
    mut document: WorkspaceDocument,
    exchanger_id: usize,
) -> WorkspaceAnalysis {
    let mut hen = document.to_hen();
    hen.remove_exchanger(exchanger_id);
    document.sync_from_hen(&hen);
    compute_analysis(document)
}

#[tauri::command]
fn set_stream_split_cmd(
    mut document: WorkspaceDocument,
    stream_id: usize,
    fractions: Vec<f64>,
) -> Result<WorkspaceAnalysis, String> {
    let mut hen = document.to_hen();
    if fractions.is_empty() {
        hen.remove_split(stream_id);
    } else {
        let split = StreamSplit::new(stream_id, fractions)?;
        hen.set_split(split)?;
    }
    document.sync_from_hen(&hen);
    Ok(compute_analysis(document))
}

#[tauri::command]
fn set_ranged_split_cmd(
    mut document: WorkspaceDocument,
    stream_id: usize,
    split: Option<StreamSplit>,
) -> Result<WorkspaceAnalysis, String> {
    let mut hen = document.to_hen();
    match split {
        None => {
            hen.remove_split(stream_id);
        }
        Some(sp) => {
            let stream = hen
                .find_stream(stream_id)
                .cloned()
                .ok_or_else(|| format!("Поток S{stream_id} не найден"))?;
            let validated = if stream.is_phase_change || sp.is_isothermal {
                StreamSplit::isothermal(&stream, sp.fractions)?
            } else if sp.is_ranged() {
                let t_from = sp.t_from.unwrap_or_else(|| stream.t_supply());
                let t_to = if sp.t_to_branches.len() == sp.fractions.len() {
                    sp.t_to_branches
                } else {
                    vec![stream.t_target(); sp.fractions.len()]
                };
                StreamSplit::ranged(&stream, sp.fractions, t_from, t_to)?
            } else {
                StreamSplit::new(stream_id, sp.fractions)?
            };
            hen.set_split(validated)?;
        }
    }
    document.sync_from_hen(&hen);
    Ok(compute_analysis(document))
}

#[tauri::command]
fn auto_calculate_split_temps_cmd(
    mut document: WorkspaceDocument,
    stream_id: usize,
) -> Result<WorkspaceAnalysis, String> {
    let active_streams = document.active_streams();
    let pinch = analyze_pinch(&active_streams, document.project.dt_min);
    let util_pinch_temps: Vec<f64> = fit_utilities_to_gcc(&pinch, &document.utilities)
        .utility_pinches
        .into_iter()
        .map(|u| u.t_shifted)
        .collect();
    let mut hen = document.to_hen();
    let _ = hen.auto_calculate_split_temperatures(stream_id, &util_pinch_temps)?;
    document.sync_from_hen(&hen);
    Ok(compute_analysis(document))
}

#[tauri::command]
fn apply_loop_path_shift_cmd(
    mut document: WorkspaceDocument,
    steps: Vec<ShiftStep>,
    delta_q: f64,
) -> Result<WorkspaceAnalysis, String> {
    let hen = document.to_hen();
    let shifted = apply_shift(&hen, &steps, delta_q)?;
    document.sync_from_hen(&shifted);
    Ok(compute_analysis(document))
}

#[tauri::command]
fn analyze_shift_cost_cmd(
    document: WorkspaceDocument,
    steps: Vec<ShiftStep>,
    dq_start: f64,
    dq_end: f64,
    num_points: usize,
) -> Vec<ShiftCostPoint> {
    let hen = document.to_hen();
    analyze_shift_cost(
        &hen,
        &steps,
        dq_start,
        dq_end,
        num_points,
        &document.cost_model,
    )
}

#[tauri::command]
fn estimate_htc_cmd(
    correlation_idx: usize,
    props: PhysicalProperties,
) -> Result<HtcEstimate, String> {
    let corr = HtcCorrelation::from_index(correlation_idx)
        .ok_or_else(|| format!("Неизвестный индекс корреляции: {correlation_idx}"))?;
    estimate_film_h(corr, &props)
}

#[tauri::command]
fn verify_exchanger_thermal_cmd(
    input: ThermalVerificationInput,
) -> Result<ThermalVerificationResult, String> {
    verify_exchanger_thermal(&input)
}

#[tauri::command]
fn get_cost_catalog_cmd() -> CostCatalogResponse {
    CostCatalogResponse {
        cepci_base: CEPCI_1999_BASE,
        equipment: equipment_catalog(),
        materials: material_catalog(),
        pressures: pressure_catalog(),
        lang_fluids: lang_factor_breakdown(LangProcessType::Fluids),
        lang_fluids_solids: lang_factor_breakdown(LangProcessType::FluidsSolids),
        lang_solids: lang_factor_breakdown(LangProcessType::Solids),
    }
}

#[tauri::command]
fn estimate_cost_correlation_cmd(
    equipment_id: String,
    material_id: String,
    pressure_id: String,
    cepci_current: f64,
    area_m2: Option<f64>,
) -> Result<CostCorrelationEstimate, String> {
    estimate_cost_correlation_detailed(
        &equipment_id,
        &material_id,
        &pressure_id,
        cepci_current,
        area_m2,
    )
}

#[tauri::command]
fn evaluate_enthalpy_formula_cmd(
    formula: String,
    mode: FormulaMode,
    t_supply: f64,
    t_target: f64,
    h_total: f64,
    num_segments: usize,
    kind: StreamKind,
) -> Result<Vec<TempEnthalpyPoint>, String> {
    sample_stream_formula(
        &formula,
        mode,
        t_supply,
        t_target,
        h_total,
        num_segments,
        kind,
    )
}

#[tauri::command]
async fn analyze_retrofit_cmd(document: WorkspaceDocument) -> Result<RetrofitAnalysisResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let active_streams = document.active_streams();
        let hen = document.to_hen();
        let hen_eval = hen.evaluate_with_mode(
            &document.cost_model,
            document.settings.annualization_mode,
        );
        analyze_retrofit(
            &active_streams,
            &document.cost_model,
            &document.settings,
            &hen,
            &hen_eval,
        )
    })
    .await
    .map_err(|e| format!("Ошибка фонового анализа реконструкции: {e}"))
}

#[tauri::command]
async fn run_sensitivity_cmd(
    document: WorkspaceDocument,
    parameter: SensitivityParameter,
    min_val: f64,
    max_val: f64,
    num_points: usize,
) -> Result<SensitivityResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let active_streams = document.active_streams();
        run_sensitivity(
            &active_streams,
            document.project.dt_min,
            &document.cost_model,
            &document.settings,
            parameter,
            min_val,
            max_val,
            num_points,
        )
    })
    .await
    .map_err(|e| format!("Ошибка фонового анализа чувствительности: {e}"))?
}

#[tauri::command]
async fn run_sensitivity_sweep_cmd(
    document: WorkspaceDocument,
    parameter: SensitivityParameter,
    sweep: SweepValues,
) -> Result<SensitivityResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let active_streams = document.active_streams();
        run_sensitivity_with_sweep(
            &active_streams,
            document.project.dt_min,
            &document.cost_model,
            &document.settings,
            parameter,
            &sweep,
        )
    })
    .await
    .map_err(|e| format!("Ошибка фонового скана чувствительности: {e}"))?
}

#[tauri::command]
async fn simulate_fixed_ua_cmd(
    document: WorkspaceDocument,
    ua_overrides: HashMap<usize, f64>,
    calc_sequence: Option<Vec<usize>>,
) -> Result<FixedUaSimulationResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let active_streams = document.active_streams();
        let pinch = analyze_pinch(&active_streams, document.project.dt_min);
        let util_placement = fit_utilities_to_gcc(&pinch, &document.utilities);
        let util_pinch_temps: Vec<f64> = util_placement
            .utility_pinches
            .iter()
            .map(|p| p.t_shifted)
            .collect();
        let mut hen = document.to_hen();
        let _ = hen.solve_network(&util_pinch_temps);
        let (_sim_hen, res) = hen.simulate_fixed_ua(
            &document.cost_model,
            document.settings.annualization_mode,
            &util_pinch_temps,
            &ua_overrides,
            calc_sequence.as_deref(),
        )?;
        Ok(res)
    })
    .await
    .map_err(|e| format!("Ошибка фоновой симуляции UA: {e}"))?
}

#[tauri::command]
async fn run_network_sensitivity_cmd(
    document: WorkspaceDocument,
    parameter: NetworkSensitivityParameter,
    sweep: SweepValues,
    ua_overrides: HashMap<usize, f64>,
    calc_sequence: Option<Vec<usize>>,
) -> Result<NetworkSensitivityResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let active_streams = document.active_streams();
        let pinch = analyze_pinch(&active_streams, document.project.dt_min);
        let util_placement = fit_utilities_to_gcc(&pinch, &document.utilities);
        let util_pinch_temps: Vec<f64> = util_placement
            .utility_pinches
            .iter()
            .map(|p| p.t_shifted)
            .collect();
        let mut hen = document.to_hen();
        let _ = hen.solve_network(&util_pinch_temps);
        run_network_sensitivity(
            &hen,
            &document.cost_model,
            &document.settings,
            &util_pinch_temps,
            parameter,
            &sweep,
            &ua_overrides,
            calc_sequence.as_deref(),
        )
    })
    .await
    .map_err(|e| format!("Ошибка фонового сетевого анализа: {e}"))?
}

#[tauri::command]
fn evaluate_furnace_cmd(
    q_hot_min: f64,
    t_adiabatic: f64,
    t_acid_dew: f64,
    t_pinch_shifted: f64,
    dt_shift_fg: f64,
    t_ambient: f64,
) -> Result<FurnaceEvaluation, String> {
    evaluate_furnace(
        q_hot_min,
        t_adiabatic,
        t_acid_dew,
        t_pinch_shifted,
        dt_shift_fg,
        t_ambient,
    )
}

#[tauri::command]
async fn generate_report_cmd(
    document: WorkspaceDocument,
    sections: ReportSections,
) -> Result<GeneratedReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let analysis = compute_analysis(document);
        let html = generate_html_report(
            &analysis.document,
            &analysis.pinch,
            &analysis.targets,
            &analysis.feasibility,
            &analysis.utility_placement,
            &analysis.hen_eval,
            &analysis.remaining_problem,
            &analysis.nam,
            &analysis.loops,
            &analysis.paths,
            &analysis.disturbances,
            &analysis.exergy,
            sections,
        );
        let markdown = generate_markdown_report(
            &analysis.document,
            &analysis.pinch,
            &analysis.targets,
            &analysis.hen_eval,
            &analysis.remaining_problem,
            &analysis.exergy,
        );
        GeneratedReport { html, markdown }
    })
    .await
    .map_err(|e| format!("Ошибка фоновой генерации отчёта: {e}"))
}

#[derive(Debug, Clone, Serialize)]
pub struct McpSetupInfo {
    pub binary_path: String,
    pub binary_exists: bool,
    pub gemini_cli_json: String,
    pub claude_desktop_json: String,
    pub cursor_antigravity_json: String,
}

#[tauri::command]
fn get_mcp_setup_info_cmd() -> McpSetupInfo {
    let bin_name = if cfg!(windows) {
        "hitori-mcp.exe"
    } else {
        "hitori-mcp"
    };

    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join(bin_name));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join(bin_name));
        if let Some(parent) = cwd.parent() {
            candidates.push(parent.join(bin_name));
        }
    }

    let resolved = candidates
        .iter()
        .find(|p| p.is_file())
        .cloned()
        .unwrap_or_else(|| {
            candidates
                .into_iter()
                .next()
                .unwrap_or_else(|| PathBuf::from(bin_name))
        });

    let binary_exists = resolved.is_file();
    let binary_path = resolved.to_string_lossy().to_string();

    let mcp_block = serde_json::json!({
        "mcpServers": {
            "hitori": {
                "command": binary_path,
                "args": []
            }
        }
    });
    let pretty = serde_json::to_string_pretty(&mcp_block).unwrap_or_else(|_| "{}".to_string());

    McpSetupInfo {
        binary_path,
        binary_exists,
        gemini_cli_json: pretty.clone(),
        claude_desktop_json: pretty.clone(),
        cursor_antigravity_json: pretty,
    }
}

#[tauri::command]
fn get_file_mtime_cmd(path: String) -> Option<u64> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let dur = modified.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(dur.as_millis() as u64)
}

#[tauri::command]
fn ai_provider_presets_cmd() -> Vec<hint_ai::ProviderPresetInfo> {
    hint_ai::provider_presets()
}

#[tauri::command]
async fn ai_test_connection_cmd(config: hint_ai::AiConfig) -> Result<hint_ai::AiConnectionCheck, String> {
    tauri::async_runtime::spawn_blocking(move || hint_ai::test_connection(&config))
        .await
        .map_err(|e| format!("Ошибка фоновой задачи проверки ИИ: {e}"))
}

#[tauri::command]
async fn ai_chat_turn_cmd(request: hint_ai::AiTurnRequest) -> Result<hint_ai::AiTurnResponse, String> {
    tauri::async_runtime::spawn_blocking(move || hint_ai::run_agent_turn(&request))
        .await
        .map_err(|e| format!("Ошибка фоновой задачи ИИ-ассистента: {e}"))?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            list_sample_int_files,
            open_int_file,
            export_int_file,
            open_json_file,
            save_json_file,
            save_text_file,
            save_binary_file,
            new_empty_workspace,
            new_demo_workspace,
            analyze_workspace,
            sweep_dt_min_cmd,
            place_exchanger_cmd,
            place_parametric_exchanger_cmd,
            preview_parametric_exchanger_cmd,
            update_exchanger_cmd,
            remove_exchanger_cmd,
            set_stream_split_cmd,
            set_ranged_split_cmd,
            auto_calculate_split_temps_cmd,
            apply_loop_path_shift_cmd,
            analyze_shift_cost_cmd,
            estimate_htc_cmd,
            verify_exchanger_thermal_cmd,
            get_cost_catalog_cmd,
            estimate_cost_correlation_cmd,
            evaluate_enthalpy_formula_cmd,
            analyze_retrofit_cmd,
            run_sensitivity_cmd,
            run_sensitivity_sweep_cmd,
            simulate_fixed_ua_cmd,
            run_network_sensitivity_cmd,
            evaluate_furnace_cmd,
            generate_report_cmd,
            get_mcp_setup_info_cmd,
            get_file_mtime_cmd,
            ai_provider_presets_cmd,
            ai_test_connection_cmd,
            ai_chat_turn_cmd,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Hitori Tauri application");
}
