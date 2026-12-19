//! Textbook & industrial benchmark tests verifying `hint-core` v2 formulas against:
//! - Smith, Klemeš, Tovazhnyanskyy, Kapustenko, Ulyev (2000) "Основы интеграции тепловых процессов"
//! - Refinery Steam Generator verification (`Парогенератор для НПЗ.doc`)
//! - HINT 2.2 extracted correlations & 212-byte `.int` economics.

use std::path::PathBuf;

use hint_core::cost_catalog::{
    estimate_cost_correlation, lang_factor_breakdown, mixed_spec_phi_factor, LangProcessType,
    CEPCI_1999_BASE,
};
use hint_core::document::{AnalysisSettings, WorkspaceDocument};
use hint_core::exergy::{analyze_exergy, log_mean_temperature_k, segment_exergy_change};
use hint_core::hen::{ExchangerSide, HeatExchangerNetwork, Utility};
use hint_core::legacy_int::load_int_file;
use hint_core::loops::build_disturbances_matrix;
use hint_core::model::{CostCorrelation, PhysicalProperties, Stream, TemperatureScale};
use hint_core::pinch::{analyze_pinch, PinchProblemKind};
use hint_core::retrofit::{analyze_retrofit, AlphaModelKind};
use hint_core::sensitivity::{analyze_plus_minus, run_sensitivity, SensitivityParameter};
use hint_core::targeting::{compute_area_and_shell_target, evaluate_targets_with_settings};
use hint_core::thermal::{
    ahmad_smith_shells_exact, estimate_film_h, ft_1_2_shells, verify_exchanger_thermal,
    HtcCorrelation, ThermalVerificationInput,
};
use hint_core::utilities::{evaluate_furnace, fit_utilities_to_gcc};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn ahmad_smith_1_2_shell_example_matches_smith_2000_page_138() {
    // Smith (2000), § 4.3, p. 138 exact worked example:
    // Hot: 410 -> 110 °C, Cold: 0 -> 360 °C, X_P = 0.9
    // Expected: R = 0.8333, P = 0.8780, N_exact ≈ 3.9 -> 4 shells!
    let n_exact = ahmad_smith_shells_exact(410.0, 110.0, 0.0, 360.0, 0.9).unwrap();
    assert!(
        (n_exact - 3.9).abs() < 0.08,
        "Expected ~3.9 shells per Smith p. 138, got {n_exact:.4}"
    );
    assert_eq!(n_exact.ceil() as u32, 4);

    // Verify F_T with 4 shells is comfortably > 0.75 while 1 shell fails
    assert!(ft_1_2_shells(410.0, 110.0, 0.0, 360.0, 1).is_none());
    let ft4 = ft_1_2_shells(410.0, 110.0, 0.0, 360.0, 4).unwrap();
    assert!(ft4 > 0.75 && ft4 < 1.0, "got ft4={ft4}");
}

#[test]
fn exergy_stream_calculation_matches_smith_2000_table_8_2() {
    // Smith (2000), § 8.1, Table 8.1–8.2 (p. 319–320):
    // H1: 245 -> 80 °C, CP = 0.1 MW/°C -> ΔH = -16.5 MW, T_0 = 298.15 K
    // T_LM = (518.15 - 353.15) / ln(518.15 / 353.15) = 430.36 K
    // ΔEx = -16.5 * (1 - 298.15 / 430.36) = -5.069 MW (Table 8.2 prints -5.07 MW!)
    let t1_k = TemperatureScale::Celsius.to_kelvin(245.0);
    let t2_k = TemperatureScale::Celsius.to_kelvin(80.0);
    let t_lm = log_mean_temperature_k(t1_k, t2_k);
    assert!((t_lm - 430.36).abs() < 0.05, "got T_LM={t_lm}");

    let dex = segment_exergy_change(-16.5, t1_k, t2_k, 298.15);
    assert!((dex - (-5.07)).abs() < 0.02, "Expected -5.07 MW per Smith Table 8.2, got {dex:.4}");
}

#[test]
fn furnace_efficiency_matches_smith_2000_section_5_6() {
    // Smith (2000), § 5.6, p. 197–198:
    // Q_H,min = 1000 kW, T_adiabatic = 1800°C, T_stack = 170°C (T*_pinch=145 + ΔT_fg=25), T_0 = 20°C
    // CP_fg = 1000 / (1800 - 170) = 0.6135 kW/K, Q_fuel = 0.6135 * 1780 = 1092 kW, η ≈ 91.57%
    let f = evaluate_furnace(1000.0, 1800.0, 150.0, 145.0, 25.0, 20.0).unwrap();
    assert!((f.t_stack - 170.0).abs() < 1e-6);
    assert!((f.cp_flue_gas - 1000.0 / 1630.0).abs() < 1e-5);
    assert!((f.thermal_efficiency_pct - (1630.0 / 1780.0 * 100.0)).abs() < 1e-4);
}

#[test]
fn threshold_problem_detection_and_multiple_utilities_fit_gcc() {
    // Threshold problem: hot stream has much larger duty than cold stream -> only cold utility needed at small ΔT_min
    let streams = vec![
        Stream::linear(1, "H1", 200.0, 60.0, -560.0), // CP = 4
        Stream::linear(2, "C1", 50.0, 150.0, 200.0),  // CP = 2
    ];
    let p_small = analyze_pinch(&streams, 10.0);
    assert_eq!(p_small.problem_kind, PinchProblemKind::ThresholdColdOnly);
    assert!(p_small.q_hot_min < 1e-6);
    assert!((p_small.q_cold_min - 360.0).abs() < 1e-6);
    // Threshold ΔT occurs at 200 - 150 = 50 K!
    let dt_th = p_small.threshold_dt.expect("should detect ΔT_threshold");
    assert!((dt_th - 50.0).abs() < 0.2, "Expected ΔT_threshold ≈ 50 K, got {dt_th:.2}");

    // Multi-level utility placement on Linnhoff 4-stream problem (Q_H=60 above 150/140, Q_C=80 below)
    let linnhoff = vec![
        Stream::linear(1, "H1", 180.0, 80.0, -200.0),
        Stream::linear(2, "H2", 150.0, 40.0, -440.0),
        Stream::linear(3, "C1", 60.0, 180.0, 360.0),
        Stream::linear(4, "C2", 30.0, 130.0, 260.0),
    ];
    let pinch = analyze_pinch(&linnhoff, 10.0);
    let utils = vec![
        Utility::hot(1, "Пар СД (170°C)", 170.0, 170.0, 2.0, 60.0),
        Utility::hot(2, "Пар ВД (220°C)", 220.0, 220.0, 2.0, 110.0),
        Utility::cold(3, "Вода охл. (20->30°C)", 20.0, 30.0, 2.0, 15.0),
    ];
    let fit = fit_utilities_to_gcc(&pinch, &utils);
    assert!(fit.fully_covered);
    assert!((fit.total_hot_covered - 60.0).abs() < 1e-3);
    assert!((fit.total_cold_covered - 80.0).abs() < 1e-3);
    // MP steam at 170°C (T*=165°C) covers part of the 60 kW above 145°C, creating a Utility Pinch!
    assert!(!fit.utility_pinches.is_empty(), "Expected MP steam utility pinch");
}

#[test]
fn refinery_steam_generator_thermal_verification_and_all_10_hint_correlations() {
    // Based on `Парогенератор для НПЗ.doc`:
    // Diesel 160 -> 140 °C vs boiling steam 132.9 °C, wall 09Г2С (δ=2.5mm, λ=46.5),
    // fouling r_in = 1/2900, r_out = 1/1860, 5% heat loss margin.
    let res = verify_exchanger_thermal(&ThermalVerificationInput {
        duty_kw: 1000.0,
        t_hot_in: 160.0,
        t_hot_out: 140.0,
        t_cold_in: 132.9,
        t_cold_out: 132.9,
        alpha_hot_w_m2k: 850.0,
        alpha_cold_w_m2k: 4500.0,
        fouling_hot_m2k_per_w: 1.0 / 2900.0,
        fouling_cold_m2k_per_w: 1.0 / 1860.0,
        wall_thickness_m: 0.0025,
        wall_conductivity_w_mk: 46.5,
        heat_loss_fraction: 0.05,
        shells: 1,
        installed_area_m2: Some(150.0),
    })
    .unwrap();

    assert!((res.design_duty_kw - 1050.0).abs() < 1e-6);
    assert_eq!(res.ft_factor, Some(1.0)); // isothermal boiling -> F_T = 1.0
    assert!(res.u_dirty_w_m2k > 350.0 && res.u_dirty_w_m2k < 550.0);
    assert!(res.u_dirty_w_m2k < res.u_clean_w_m2k);
    assert!(res.required_area_m2.unwrap() > 100.0);

    // Every single one of HINT's 10 heat transfer correlations succeeds on default water properties
    let props = PhysicalProperties::default();
    for corr in HtcCorrelation::all() {
        let est = estimate_film_h(corr, &props)
            .unwrap_or_else(|e| panic!("Correlation {corr:?} failed: {e}"));
        assert!(est.h_kw_m2k.is_finite() && est.h_kw_m2k > 0.0, "{corr:?} -> {:?}", est);
    }
}

#[test]
fn cost_catalog_lang_factor_and_phi_factor_work() {
    let fluids = lang_factor_breakdown(LangProcessType::Fluids);
    let fs = lang_factor_breakdown(LangProcessType::FluidsSolids);
    let solids = lang_factor_breakdown(LangProcessType::Solids);
    assert!((fluids.total - 3.40).abs() < 1e-6);
    assert!((fs.total - 3.15).abs() < 1e-6);
    assert!((solids.total - 2.80).abs() < 1e-6);

    let c_base = estimate_cost_correlation("default_st", "cs", "150", CEPCI_1999_BASE).unwrap();
    assert!((c_base.a - 4600.0).abs() < 1e-6);
    let c_ss = estimate_cost_correlation("default_st", "ss316", "300", CEPCI_1999_BASE).unwrap();
    // Exact HINT 2.2 formula: F_M,eff = 0.606 * 5.88^0.57, F_P(300 psi) = 1.15
    let expected_mult = 0.606 * 5.88_f64.powf(0.57) * 1.15;
    assert!((c_ss.b - c_base.b * expected_mult).abs() < 1e-6);

    let phi = mixed_spec_phi_factor(
        CostCorrelation { a: 10000.0, b: 849.0, c: 0.81 },
        CostCorrelation { a: 10000.0, b: 1860.0, c: 0.81 },
        100.0,
    );
    assert!(phi > 0.3 && phi < 0.5, "got phi={phi}");
}

#[test]
fn decodes_true_212_byte_int_economics_and_runs_exergy_retrofit_sensitivity_disturbances() {
    let path = workspace_root().join("1.int");
    if !path.exists() {
        return;
    }
    let project = load_int_file(&path).unwrap();
    // Exact economics decoded from true 212-byte header of 1.int (verified via Ghidra FUN_0044da30):
    // 0x8C (+0x5b8) = payback_years (2.4), 0x98 (+0x5c8) = lang_factor (1.0), 0xA0 (+0x5c0) = interest_rate% (4.5%)
    assert!((project.economics.op_cost_hot - 300.0).abs() < 1e-6);
    assert!((project.economics.op_cost_cold - 30.0).abs() < 1e-6);
    assert!((project.economics.payback_years - 2.4).abs() < 1e-6);
    assert!((project.economics.lang_factor - 1.0).abs() < 1e-6);
    assert!((project.economics.interest_rate - 0.045).abs() < 1e-6);
    assert!((project.streams[0].physical_props.thermal_conductivity - 0.6).abs() < 1e-6);

    let doc = WorkspaceDocument::from_project("1.int", project);
    let pinch = analyze_pinch(&doc.project.streams, doc.project.dt_min);
    let area_res = compute_area_and_shell_target(
        &doc.project.streams,
        &pinch,
        doc.cost_model.hot_utility,
        doc.cost_model.cold_utility,
        0.9,
        500.0,
        None,
    );
    assert!(area_res.total_area_1_2 >= area_res.total_area);
    assert!(area_res.shells_total >= 1);

    let targets = evaluate_targets_with_settings(
        &doc.project.streams,
        doc.project.dt_min,
        &doc.cost_model,
        &doc.settings,
    );
    assert!(targets.total_annual_cost > 0.0);

    // Exergy, Retrofit, Sensitivity, Plus/Minus, Disturbances
    let mut hen = HeatExchangerNetwork::new(doc.project.streams.clone(), doc.project.dt_min);
    hen.add_exchanger_explicit(
        "E-evap2",
        ExchangerSide::ProcessStream { stream_id: 4, branch: None },
        ExchangerSide::ProcessStream { stream_id: 11, branch: None },
        1494.79, 98.7, 98.7, 80.0, 80.0, 1,
    ).unwrap();
    let eval = hen.evaluate(&doc.cost_model);

    let exergy = analyze_exergy(
        &doc.project.streams,
        &pinch,
        &doc.cost_model,
        &hen,
        &eval,
        doc.project.temperature_scale,
        298.15,
    );
    assert!(exergy.target_irreversibility_kw > 0.0);
    assert_eq!(exergy.exchanger_rows.len(), 1);
    assert!(exergy.exchanger_rows[0].rational_efficiency_pct > 50.0);

    let retro_settings = AnalysisSettings {
        existing_area_m2: Some(area_res.total_area_1_2 * 1.5),
        existing_hot_utility_kw: Some(pinch.q_hot_min * 1.3),
        ..Default::default()
    };
    let retro = analyze_retrofit(&doc.project.streams, &doc.cost_model, &retro_settings, &hen, &eval);
    assert_eq!(retro.recommended_alpha_model, AlphaModelKind::IncrementalAlpha);
    assert!(!retro.curve.is_empty());

    let sens = run_sensitivity(
        &doc.project.streams,
        doc.project.dt_min,
        &doc.cost_model,
        &doc.settings,
        SensitivityParameter::DtMin,
        10.0,
        25.0,
        8,
    )
    .unwrap();
    assert_eq!(sens.points.len(), 8);

    let pm = analyze_plus_minus(&doc.project.streams, &pinch);
    assert_eq!(pm.len(), 12);

    let dist = build_disturbances_matrix(&hen);
    assert_eq!(dist.reachable_pairs_count, 2); // 4 <-> 11
}
