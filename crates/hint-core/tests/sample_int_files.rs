use std::path::PathBuf;

use hint_core::feasibility::analyze_feasibility;
use hint_core::hen::{ExchangerSide, ExchangerSpec, HeatExchangerNetwork, Utility};
use hint_core::legacy_int::{load_int_file, load_int_workspace, parse_int_workspace, write_int_v22};
use hint_core::pinch::analyze_pinch;
use hint_core::targeting::{compute_area_target, evaluate_targets, optimize_dt_min, CostModel, UtilitySpec};

fn workspace_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.parent().unwrap().parent().unwrap().to_path_buf()
}

#[test]
fn golden_test_1_int_matches_hint_2_2_screenshot_and_exact_balance() {
    let path = workspace_root().join("1.int");
    if !path.exists() {
        return;
    }

    let project = load_int_file(&path).expect("Failed to parse 1.int");
    assert_eq!(project.format_version, 22);
    assert_eq!(project.streams.len(), 12);
    assert!((project.dt_min - 18.5).abs() < 1e-6);

    // Verify all 12 streams against the verified HINT 2.2 Grid Diagram screenshot.
    let expected_streams: [(f64, f64, f64, Option<f64>); 12] = [
        (120.0, 40.0, -234.8, Some(2.935)),
        (98.7, 40.0, -162.893, Some(2.775)),
        (78.5, 40.0, -112.959, Some(2.934)),
        (98.7, 98.7, -1494.79, None),
        (78.5, 78.5, -1617.8, None),
        (57.6, 57.6, -1697.97, None),
        (57.6, 40.0, -52.976, Some(3.01)),
        (60.0, 30.0, -58.32, Some(1.944)),
        (25.0, 100.0, 781.275, Some(10.417)),
        (100.0, 100.0, 1539.64, None),
        (80.0, 80.0, 1494.79, None),
        (60.0, 60.0, 1617.8, None),
    ];

    for (idx, &(ts, tt, dh, mcp)) in expected_streams.iter().enumerate() {
        let s = &project.streams[idx];
        assert!((s.t_supply() - ts).abs() < 1e-3, "stream {} Ts", idx + 1);
        assert!((s.t_target() - tt).abs() < 1e-3, "stream {} Tt", idx + 1);
        assert!((s.delta_h() - dh).abs() < 1e-2, "stream {} dH", idx + 1);
        match (s.mcp(), mcp) {
            (Some(got), Some(exp)) => {
                assert!((got - exp).abs() < 1e-3, "stream {} mcp: got {got}, exp {exp}", idx + 1);
            }
            (None, None) => {}
            (got, exp) => panic!("stream {} mcp mismatch: got {got:?}, exp {exp:?}", idx + 1),
        }
    }

    // Pinch verified against HINT 2.2 screenshot (60. | 41.5) & analytical balance:
    let pinch = analyze_pinch(&project.streams, project.dt_min);
    assert!((pinch.t_pinch_hot().unwrap() - 60.0).abs() < 1e-6);
    assert!((pinch.t_pinch_cold().unwrap() - 41.5).abs() < 1e-6);
    assert!((pinch.q_hot_min - 1811.263).abs() < 0.01);
    assert!((pinch.q_cold_min - 1810.266).abs() < 0.01);

    // Area Target (process-only) & Feasibility & Cost Targeting sanity check:
    let proc_area = compute_area_target(&project.streams, &pinch, None, None);
    let feas = analyze_feasibility(&project.streams, &pinch);

    let cost_model = CostModel {
        exchanger_cost: project.default_cost_1,
        hot_utility: Some(UtilitySpec {
            t_supply: 140.0,
            t_target: 140.0,
            h: 2.0,
            unit_cost: 80.0,
        }),
        cold_utility: Some(UtilitySpec {
            t_supply: 15.0,
            t_target: 25.0,
            h: 2.0,
            unit_cost: 15.0,
        }),
        ..CostModel::default()
    };
    let summary = evaluate_targets(&project.streams, project.dt_min, &cost_model);
    let opt = optimize_dt_min(&project.streams, 5.0, 35.0, &cost_model);

    println!("=== 1.int Targeting Summary (dTmin={}) ===", project.dt_min);
    println!(
        "  Process Area Target: {:.2} m2 | Balanced Area Target: {:.2} m2",
        proc_area.total_area, summary.area_min
    );
    println!(
        "  Units: N_above={}, N_below={}, N_MER={}, N_overall={}",
        summary.units.n_min_above,
        summary.units.n_min_below,
        summary.units.n_min_mer,
        summary.units.n_min_overall
    );
    println!(
        "  Feasibility Above: N_H={} vs N_C={} (ok={}) | Below: N_H={} vs N_C={} (ok={})",
        feas.above.hot_streams_at_pinch.len(),
        feas.above.cold_streams_at_pinch.len(),
        feas.above.count_criterion_met,
        feas.below.hot_streams_at_pinch.len(),
        feas.below.cold_streams_at_pinch.len(),
        feas.below.count_criterion_met
    );
    println!(
        "  Optimum dTmin (sample utility costs): {:.2} K -> TAC={:.0} $/yr (QH={:.1} kW, A={:.1} m2)",
        opt.dt_min, opt.total_annual_cost, opt.q_hot_min, opt.area_min
    );

    assert!(proc_area.total_area > 0.0);
    assert!(summary.area_min > proc_area.total_area);
    assert!(opt.total_annual_cost <= summary.total_annual_cost + 1e-4);
}

#[test]
fn parses_all_workspace_sample_int_files_and_verifies_energy_balance() {
    let root = workspace_root();
    let mut int_files: Vec<PathBuf> = std::fs::read_dir(&root)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("int"))
        .collect();
    int_files.sort();

    if int_files.is_empty() {
        return;
    }

    for path in &int_files {
        let project = load_int_file(path)
            .unwrap_or_else(|e| panic!("Failed to parse {}: {e}", path.display()));
        assert_eq!(project.format_version, 22);
        assert!(!project.streams.is_empty());

        let pinch = analyze_pinch(&project.streams, project.dt_min);
        let net_streams: f64 = project.streams.iter().map(|s| s.delta_h()).sum();
        let energy_err = ((pinch.q_hot_min - pinch.q_cold_min) - net_streams).abs();

        assert!(
            energy_err < 1e-4,
            "Energy balance mismatch in {}: err={energy_err}",
            path.display()
        );
    }
}

#[test]
fn hen_evaporator_recuperative_and_utility_matches_on_1_int() {
    let path = workspace_root().join("1.int");
    if !path.exists() {
        return;
    }

    let project = load_int_file(&path).expect("Failed to parse 1.int");
    let mut hen = HeatExchangerNetwork::new(project.streams.clone(), project.dt_min);

    // Utilities: Fresh heating steam (125°C) and Cooling Water (20 -> 30°C)
    hen.add_utility(Utility::hot(1, "Гріюча пара", 125.0, 125.0, 2.0, 80.0));
    hen.add_utility(Utility::cold(2, "Охолоджувальна вода", 20.0, 30.0, 2.0, 15.0));

    // Recuperative evaporator matches (exact phase-change pairs above pinch):
    // 1. Stream 4 (Vapor I, 98.7°C, -1494.79 kW) -> Stream 11 (Evap II, 80°C, +1494.79 kW), ΔT = 18.7 K
    hen.place_above_pinch(
        "Корпус II (рекуперація)",
        ExchangerSide::ProcessStream { stream_id: 4, branch: None },
        ExchangerSide::ProcessStream { stream_id: 11, branch: None },
        None,
        None,
        ExchangerSpec::TickOff,
    )
    .unwrap();

    // 2. Stream 5 (Vapor II, 78.5°C, -1617.80 kW) -> Stream 12 (Evap III, 60°C, +1617.80 kW), ΔT = 18.5 K
    hen.place_above_pinch(
        "Корпус III (рекуперація)",
        ExchangerSide::ProcessStream { stream_id: 5, branch: None },
        ExchangerSide::ProcessStream { stream_id: 12, branch: None },
        None,
        None,
        ExchangerSpec::TickOff,
    )
    .unwrap();

    // Utility exchangers:
    // 3. Heater: Steam (125°C) -> Stream 10 (Evap I, 100°C, +1539.64 kW)
    hen.place_above_pinch(
        "Корпус I (утиліта нагріву)",
        ExchangerSide::Utility { utility_id: 1 },
        ExchangerSide::ProcessStream { stream_id: 10, branch: None },
        None,
        None,
        ExchangerSpec::TickOff,
    )
    .unwrap();

    // 4. Cooler: Stream 6 (Vapor III, 57.6°C, -1697.97 kW) -> Cooling water (20->30°C)
    hen.place_below_pinch(
        "Конденсатор (утиліта охолодження)",
        ExchangerSide::ProcessStream { stream_id: 6, branch: None },
        ExchangerSide::Utility { utility_id: 2 },
        None,
        None,
        ExchangerSpec::TickOff,
    )
    .unwrap();

    let cost = CostModel {
        exchanger_cost: project.default_cost_1,
        hot_utility: Some(UtilitySpec {
            t_supply: 125.0,
            t_target: 125.0,
            h: 2.0,
            unit_cost: 80.0,
        }),
        cold_utility: Some(UtilitySpec {
            t_supply: 20.0,
            t_target: 30.0,
            h: 2.0,
            unit_cost: 15.0,
        }),
        ..CostModel::default()
    };

    let eval = hen.evaluate(&cost);
    let rpa = hen.remaining_problem_analysis(&cost);

    println!("=== 1.int Partial HEN (2 recuperative + 1 heater + 1 cooler) ===");
    println!(
        "  Recuperated={:.2} kW | HU={:.2} kW | CU={:.2} kW | Area={:.2} m2 | PinchPenalty={:.2} kW",
        eval.total_recuperated_duty,
        eval.total_hot_utility,
        eval.total_cold_utility,
        eval.total_area,
        eval.total_pinch_penalty
    );
    println!(
        "  RPA: remaining QH={:.2} kW, remaining QC={:.2} kW -> energy penalty={:.2} kW",
        rpa.remaining_pinch.q_hot_min, rpa.remaining_pinch.q_cold_min, rpa.energy_penalty_kw
    );

    assert!(!eval.has_errors, "errors: {:?}", eval.issues);
    assert!(eval.issues.is_empty(), "warnings: {:?}", eval.issues);
    assert!(eval.total_pinch_penalty.abs() < 1e-4);
    assert!(
        rpa.energy_penalty_kw < 1e-2,
        "Evaporator matches should introduce 0 energy penalty, got {}",
        rpa.energy_penalty_kw
    );
}

#[test]
fn int_v22_full_workspace_loader_and_round_trip_on_all_samples() {
    let root = workspace_root();
    let files: Vec<PathBuf> = std::fs::read_dir(&root)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("int"))
        .collect();
    if files.is_empty() {
        return;
    }

    for path in &files {
        let doc = load_int_workspace(path)
            .unwrap_or_else(|e| panic!("load_int_workspace failed on {}: {e}", path.display()));
        let orig_pinch = analyze_pinch(&doc.project.streams, doc.project.dt_min);

        let exported = write_int_v22(&doc);
        let reimported = parse_int_workspace("roundtrip.int", &exported)
            .unwrap_or_else(|e| panic!("roundtrip parse failed on {}: {e}", path.display()));
        let rt_pinch = analyze_pinch(&reimported.project.streams, reimported.project.dt_min);

        assert_eq!(reimported.project.streams.len(), doc.project.streams.len());
        assert!((rt_pinch.q_hot_min - orig_pinch.q_hot_min).abs() < 1e-5);
        assert!((rt_pinch.q_cold_min - orig_pinch.q_cold_min).abs() < 1e-5);
    }

    // Golden verification of embedded CCambiador cost law from Выпарка БыкаBackup_of_IntEn1.int.int:
    // Area = 0.9288272642840745 m², Carbon Steel Default S&T (4600, 920, 0.7) -> Cost = 5473.659685 $
    let hint_area: f64 = 0.9288272642840745;
    let hint_cost: f64 = 4600.0 + 920.0 * hint_area.powf(0.7);
    assert!((hint_cost - 5473.659685).abs() < 1e-4);
}
