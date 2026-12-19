import React, { useEffect, useMemo, useState } from "react";
import { Flame, Play, Sparkles } from "lucide-react";
import {
  analyzeRetrofit,
  evaluateFurnace,
  runNetworkSensitivity,
  runSensitivitySweep,
  simulateFixedUa,
  sweepDtMin,
} from "../../api/tauriBridge";
import {
  streamKind,
  streamTs,
  streamTt,
  type DtMinSweepResponse,
  type FixedUaSimulationResult,
  type FurnaceEvaluation,
  type NetworkSensitivityParameter,
  type NetworkSensitivityResult,
  type RetrofitAnalysisResult,
  type SensitivityParameter,
  type SensitivityResult,
  type SweepValues,
  type WorkspaceAnalysis,
  type WorkspaceDocument,
} from "../../types/hint";
import { ScientificChart, type ChartPolygon, type ChartRefLine, type ChartSeries } from "./ScientificChart";

interface CommonViewProps {
  analysis: WorkspaceAnalysis;
  onUpdateDocument: (updater: (doc: WorkspaceDocument) => WorkspaceDocument) => void;
  highlightedStreamId?: number | null;
}

function tSym(a: WorkspaceAnalysis): string {
  return a.document.project.temperature_scale === "Kelvin" ? "K" : "°C";
}

/* ============================================================================
 * 1. COMPOSITE CURVES + KEMPER HEAT COMPARISON BAR CHART
 * ========================================================================== */
export const CompositeCurvesView: React.FC<CommonViewProps> = ({ analysis, highlightedStreamId }) => {
  const [showUtilities, setShowUtilities] = useState(false);
  const { pinch, hen_eval } = analysis;
  const uT = tSym(analysis);

  const { series, polygons, refLines } = useMemo(() => {
    const hotPts = pinch.hot_composite_curve.map((p) => ({ x: p.enthalpy, y: p.temperature }));
    const coldPts = pinch.cold_composite_curve.map((p) => ({ x: p.enthalpy, y: p.temperature }));

    const s: ChartSeries[] = [
      { id: "hot", name: "Горячая составная кривая (ГСК)", color: "var(--hot)", points: hotPts, strokeWidth: 2.3, showPoints: true },
      { id: "cold", name: "Холодная составная кривая (ХСК)", color: "var(--cold)", points: coldPts, strokeWidth: 2.3, showPoints: true },
    ];

    if (showUtilities && analysis.document.cost_model.hot_utility && pinch.q_hot_min > 1e-4 && hotPts.length > 0) {
      const hu = analysis.document.cost_model.hot_utility;
      const last = hotPts[hotPts.length - 1];
      s.push({
        id: "hu",
        name: "Горячая утилита (балансная)",
        color: "#ea580c",
        dashed: true,
        strokeWidth: 2.2,
        points: [
          { x: last.x, y: Math.min(hu.t_supply, hu.t_target) },
          { x: last.x + pinch.q_hot_min, y: Math.max(hu.t_supply, hu.t_target) },
        ],
      });
    }
    if (showUtilities && analysis.document.cost_model.cold_utility && pinch.q_cold_min > 1e-4) {
      const cu = analysis.document.cost_model.cold_utility;
      s.push({
        id: "cu",
        name: "Холодная утилита (балансная)",
        color: "#0284c7",
        dashed: true,
        strokeWidth: 2.2,
        points: [
          { x: 0, y: Math.min(cu.t_supply, cu.t_target) },
          { x: pinch.q_cold_min, y: Math.max(cu.t_supply, cu.t_target) },
        ],
      });
    }

    const polys: ChartPolygon[] = [];
    // Overlap shaded area (heat recovery zone)
    if (hotPts.length >= 2 && coldPts.length >= 2 && pinch.max_heat_recovery > 1e-3) {
      const hStart = pinch.q_cold_min;
      const hEnd = hotPts[hotPts.length - 1].x;
      const hotOverlap = hotPts.filter((p) => p.x >= hStart - 1e-3 && p.x <= hEnd + 1e-3);
      const coldOverlap = coldPts.filter((p) => p.x >= hStart - 1e-3 && p.x <= hEnd + 1e-3);
      if (hotOverlap.length >= 2 && coldOverlap.length >= 2) {
        polys.push({
          id: "rec",
          fill: "rgba(5, 150, 105, 0.11)",
          points: [...hotOverlap, ...[...coldOverlap].reverse()],
        });
      }
    }

    const refs: ChartRefLine[] = [];
    if (pinch.pinch_temperatures_shifted.length > 0) {
      const tpH = pinch.pinch_temperatures_shifted[0] + pinch.dt_min / 2;
      const tpC = pinch.pinch_temperatures_shifted[0] - pinch.dt_min / 2;
      refs.push({ axis: "y", value: tpH, color: "var(--pinch)", label: `T_пинч,гор = ${tpH.toFixed(1)} ${uT}` });
      refs.push({ axis: "y", value: tpC, color: "var(--pinch)", label: `T_пинч,хол = ${tpC.toFixed(1)} ${uT}` });
    }

    // Split-View synchronized stream band highlight
    if (highlightedStreamId != null) {
      const hs = analysis.document.project.streams.find((x) => x.id === highlightedStreamId);
      if (hs) {
        const ts = streamTs(hs);
        const tt = streamTt(hs);
        const tLo = Math.min(ts, tt);
        const tHi = Math.max(ts, tt);
        const isHot = streamKind(hs) === "Hot";
        const col = isHot ? "var(--hot)" : "var(--cold)";
        const allX = [...hotPts, ...coldPts].map((p) => p.x);
        const xMin = allX.length ? Math.min(...allX) : 0;
        const xMax = allX.length ? Math.max(...allX) : 100;
        if (tHi > tLo + 1e-4) {
          polys.push({
            id: `hl-stream-${hs.id}`,
            fill: isHot ? "rgba(220, 38, 38, 0.14)" : "rgba(37, 99, 235, 0.14)",
            stroke: isHot ? "#dc2626" : "#2563eb",
            points: [
              { x: xMin, y: tLo },
              { x: xMax, y: tLo },
              { x: xMax, y: tHi },
              { x: xMin, y: tHi },
            ],
          });
        }
        refs.push({
          axis: "y",
          value: tHi,
          color: col,
          label: `${isHot ? "H" : "C"}${hs.id} ${hs.name}: ${ts.toFixed(0)}→${tt.toFixed(0)} ${uT}`,
        });
      }
    }
    return { series: s, polygons: polys, refLines: refs };
  }, [pinch, showUtilities, analysis.document.cost_model, analysis.document.project.streams, highlightedStreamId, uT]);

  // Kemper Heat Comparison Bar Chart numbers
  const maxHeat = Math.max(1, pinch.total_cold_duty);
  const currentHeat =
    hen_eval.total_hot_utility > 0 ? hen_eval.total_hot_utility : pinch.total_cold_duty;
  const minHeat = pinch.q_hot_min;
  const savingPct = maxHeat > 0 ? ((maxHeat - minHeat) / maxHeat) * 100 : 0;

  return (
    <div className="p-3 h-full overflow-auto flex flex-col gap-3">
      <div className="grid grid-cols-1 xl:grid-cols-3 gap-3">
        <div className="xl:col-span-2">
          <ScientificChart
            title="Составные кривые технологических потоков (Composite Curves)"
            subtitle={`ΔT_min = ${pinch.dt_min.toFixed(2)} K · Макс. рекуперация = ${pinch.max_heat_recovery.toFixed(1)} кВт · Q_H,min = ${pinch.q_hot_min.toFixed(1)} кВт · Q_C,min = ${pinch.q_cold_min.toFixed(1)} кВт`}
            xLabel="Энтальпия H (кВт)"
            yLabel={`Температура T (${uT})`}
            series={series}
            polygons={polygons}
            refLines={refLines}
            height={400}
            exportFileName="composite_curves"
            extraHeader={
              <label className="inline-flex items-center gap-1.5 text-[11px] cursor-pointer pr-1">
                <input
                  type="checkbox"
                  checked={showUtilities}
                  onChange={(e) => setShowUtilities(e.target.checked)}
                />
                С утилитами (балансные)
              </label>
            }
          />
        </div>

        {/* Kemper-style Heat Comparison Card */}
        <div
          className="border rounded-sm p-3 flex flex-col justify-between gap-3"
          style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
        >
          <div>
            <div className="font-semibold text-[12px] mb-1">Сравнение энергопотребления (нагрев)</div>
            <div className="text-[11px] mb-3" style={{ color: "var(--text-muted)" }}>
              Потенциал энергосбережения по методике пинч-анализа (Kemper / Смит)
            </div>

            <div className="space-y-3">
              {[
                { label: "Без рекуперации (Максимум)", val: maxHeat, color: "#94a3b8" },
                {
                  label: hen_eval.exchangers.length > 0 ? "Текущая сеть (установлено HU)" : "Текущий базис",
                  val: currentHeat,
                  color: "var(--hot)",
                },
                { label: "Минимум (Пинч-цель Q_H,min)", val: minHeat, color: "var(--recovery)" },
              ].map((bar) => (
                <div key={bar.label}>
                  <div className="flex justify-between text-[11px] mb-1">
                    <span style={{ color: "var(--text-secondary)" }}>{bar.label}</span>
                    <span className="num font-semibold">{bar.val.toFixed(1)} кВт</span>
                  </div>
                  <div className="w-full h-4 rounded-xs overflow-hidden" style={{ background: "var(--bg-chrome)" }}>
                    <div
                      className="h-full transition-all"
                      style={{
                        width: `${Math.min(100, (bar.val / maxHeat) * 100)}%`,
                        background: bar.color,
                      }}
                    />
                  </div>
                </div>
              ))}
            </div>
          </div>

          <div
            className="border-t pt-2.5 grid grid-cols-2 gap-2 text-[11px]"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <div>
              <div style={{ color: "var(--text-muted)" }}>Потенциал экономии</div>
              <div className="num text-[15px] font-bold" style={{ color: "var(--recovery)" }}>
                −{savingPct.toFixed(1)}%
              </div>
            </div>
            <div>
              <div style={{ color: "var(--text-muted)" }}>Рекуперация (кВт)</div>
              <div className="num text-[15px] font-bold" style={{ color: "var(--accent)" }}>
                {pinch.max_heat_recovery.toFixed(1)}
              </div>
            </div>
            <div>
              <div style={{ color: "var(--text-muted)" }}>Тип задачи</div>
              <div className="font-semibold">
                {pinch.problem_kind === "Pinched"
                  ? "Пинчевая"
                  : pinch.problem_kind === "ThresholdHotOnly"
                  ? "Пороговая (только HU)"
                  : pinch.problem_kind === "ThresholdColdOnly"
                  ? "Пороговая (только CU)"
                  : "Сбалансированная"}
              </div>
            </div>
            <div>
              <div style={{ color: "var(--text-muted)" }}>Порог ΔT_порог</div>
              <div className="num font-semibold">
                {pinch.threshold_dt !== null ? `${pinch.threshold_dt.toFixed(1)} K` : "—"}
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};

/* ============================================================================
 * 2. GRAND COMPOSITE CURVE (GCC) + POCKETS + MULTI-UTILITIES + FURNACE
 * ========================================================================== */
export const GccView: React.FC<CommonViewProps> = ({ analysis, highlightedStreamId }) => {
  const { pinch, utility_placement } = analysis;
  const uT = tSym(analysis);

  // Furnace quick calculator (Smith § 5.6)
  const [tAdiab, setTAdiab] = useState(1800);
  const [tAcid, setTAcid] = useState(150);
  const [dtFg, setDtFg] = useState(25);
  const [furnace, setFurnace] = useState<FurnaceEvaluation | null>(null);

  useEffect(() => {
    const tp = pinch.pinch_temperatures_shifted[0] ?? 100;
    if (pinch.q_hot_min > 0) {
      evaluateFurnace(pinch.q_hot_min, tAdiab, tAcid, tp, dtFg, 20)
        .then(setFurnace)
        .catch(() => setFurnace(null));
    } else {
      setFurnace(null);
    }
  }, [pinch.q_hot_min, pinch.pinch_temperatures_shifted, tAdiab, tAcid, dtFg]);

  const series: ChartSeries[] = [
    {
      id: "gcc",
      name: "БСК процесса (Grand Composite Curve)",
      color: "var(--accent)",
      points: pinch.grand_composite_curve.map((p) => ({ x: p.enthalpy, y: p.temperature })),
      strokeWidth: 2.3,
      showPoints: true,
    },
  ];
  if (utility_placement.ugcc_hot_curve.length > 0) {
    series.push({
      id: "ugcc-hot",
      name: "Горячие утилиты (UGCC)",
      color: "var(--hot)",
      dashed: true,
      strokeWidth: 2.2,
      points: utility_placement.ugcc_hot_curve.map((p) => ({ x: p.enthalpy, y: p.temperature })),
    });
  }
  if (utility_placement.ugcc_cold_curve.length > 0) {
    series.push({
      id: "ugcc-cold",
      name: "Холодные утилиты (UGCC)",
      color: "var(--cold)",
      dashed: true,
      strokeWidth: 2.2,
      points: utility_placement.ugcc_cold_curve.map((p) => ({ x: p.enthalpy, y: p.temperature })),
    });
  }

  const polygons: ChartPolygon[] = pinch.gcc_pockets.map((pk, idx) => ({
    id: `pocket-${idx}`,
    fill: "rgba(5, 150, 105, 0.22)",
    stroke: "#059669",
    points: pk.polygon.map((p) => ({ x: p.enthalpy, y: p.temperature })),
  }));

  const refLines: ChartRefLine[] = [];
  if (pinch.pinch_temperatures_shifted[0] !== undefined) {
    refLines.push({
      axis: "y",
      value: pinch.pinch_temperatures_shifted[0],
      color: "var(--pinch)",
      label: `Процессный пинч T* = ${pinch.pinch_temperatures_shifted[0].toFixed(1)} ${uT}`,
    });
  }
  utility_placement.utility_pinches.forEach((up) => {
    refLines.push({
      axis: "y",
      value: up.t_shifted,
      color: "var(--util-pinch)",
      label: `УТП (${up.utility_name}) T*=${up.t_shifted.toFixed(1)}`,
    });
  });

  // Split-View synchronized stream shifted-temperature band on GCC
  if (highlightedStreamId != null) {
    const hs = analysis.document.project.streams.find((x) => x.id === highlightedStreamId);
    if (hs) {
      const isHot = streamKind(hs) === "Hot";
      const halfShift = hs.dt_shift ?? pinch.dt_min / 2;
      const shift = isHot ? -halfShift : halfShift;
      const tLoS = Math.min(streamTs(hs), streamTt(hs)) + shift;
      const tHiS = Math.max(streamTs(hs), streamTt(hs)) + shift;
      const xMax = Math.max(10, ...pinch.grand_composite_curve.map((p) => p.enthalpy));
      if (tHiS > tLoS + 1e-4) {
        polygons.push({
          id: `hl-gcc-${hs.id}`,
          fill: isHot ? "rgba(220, 38, 38, 0.12)" : "rgba(37, 99, 235, 0.12)",
          stroke: isHot ? "#dc2626" : "#2563eb",
          points: [
            { x: 0, y: tLoS },
            { x: xMax, y: tLoS },
            { x: xMax, y: tHiS },
            { x: 0, y: tHiS },
          ],
        });
      }
      refLines.push({
        axis: "y",
        value: tHiS,
        color: isHot ? "var(--hot)" : "var(--cold)",
        label: `${isHot ? "H" : "C"}${hs.id} ${hs.name} (T* ${tLoS.toFixed(0)}..${tHiS.toFixed(0)})`,
      });
    }
  }

  return (
    <div className="p-3 h-full overflow-auto grid grid-cols-1 xl:grid-cols-3 gap-3">
      <div className="xl:col-span-2">
        <ScientificChart
          title="Большая составная кривая (БСК / Grand Composite Curve)"
          subtitle={`Карманов рекуперации: ${pinch.gcc_pockets.length} · Утилитных пинчей: ${utility_placement.utility_pinches.length} · Покрытие: ${utility_placement.fully_covered ? "100%" : "неполное"}`}
          xLabel="Нетто-поток теплоты H (кВт)"
          yLabel={`Сдвинутая температура T* (${uT})`}
          series={series}
          polygons={polygons}
          refLines={refLines}
          height={420}
          exportFileName="grand_composite_curve"
        />
      </div>

      <div className="flex flex-col gap-3">
        {/* Multi-utility allocation card */}
        <div
          className="border rounded-sm p-2.5"
          style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
        >
          <div className="font-semibold text-[12px] mb-2">
            Распределение утилит по БСК (Combine Utilities)
          </div>
          <table className="cad-table">
            <thead>
              <tr>
                <th>Утилита</th>
                <th className="text-right">T ({uT})</th>
                <th className="text-right">Q (кВт)</th>
                <th className="text-right">$/год</th>
              </tr>
            </thead>
            <tbody>
              {utility_placement.allocations.map((a) => (
                <tr key={a.utility_id}>
                  <td
                    className="font-medium truncate max-w-[130px]"
                    style={{ color: a.kind === "Hot" ? "var(--hot)" : "var(--cold)" }}
                  >
                    {a.name}
                  </td>
                  <td className="num text-right">
                    {a.t_supply === a.t_target ? a.t_supply.toFixed(0) : `${a.t_supply.toFixed(0)}→${a.t_target.toFixed(0)}`}
                  </td>
                  <td className="num text-right font-semibold">{a.assigned_duty_kw.toFixed(1)}</td>
                  <td className="num text-right">{a.annual_cost.toFixed(0)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <div className="mt-2 flex justify-between text-[11px]">
            <span style={{ color: "var(--text-muted)" }}>
              Непокрыто HU / CU:{" "}
              <span className="num font-semibold">
                {utility_placement.uncovered_hot.toFixed(1)} / {utility_placement.uncovered_cold.toFixed(1)} кВт
              </span>
            </span>
            <span className="num font-bold">
              {utility_placement.total_annual_utility_cost.toFixed(0)} $/год
            </span>
          </div>
        </div>

        {/* Furnace calculator card (Smith § 5.6) */}
        <div
          className="border rounded-sm p-2.5"
          style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
        >
          <div className="flex items-center gap-1.5 font-semibold text-[12px] mb-2">
            <Flame size={14} style={{ color: "var(--hot)" }} />
            Оценка КПД огневой печи (Смит § 5.6)
          </div>
          <div className="grid grid-cols-3 gap-1.5 mb-2 text-[11px]">
            <label>
              <span className="block" style={{ color: "var(--text-muted)" }}>T_теор ({uT})</span>
              <input type="number" className="cad-input w-full num" value={tAdiab} onChange={(e) => setTAdiab(Number(e.target.value))} />
            </label>
            <label>
              <span className="block" style={{ color: "var(--text-muted)" }}>T_росы ({uT})</span>
              <input type="number" className="cad-input w-full num" value={tAcid} onChange={(e) => setTAcid(Number(e.target.value))} />
            </label>
            <label>
              <span className="block" style={{ color: "var(--text-muted)" }}>ΔT_ТГ (K)</span>
              <input type="number" className="cad-input w-full num" value={dtFg} onChange={(e) => setDtFg(Number(e.target.value))} />
            </label>
          </div>
          {furnace ? (
            <div className="grid grid-cols-2 gap-1.5 text-[11px] num">
              <div>T_дым: <b>{furnace.t_stack.toFixed(1)} {uT}</b></div>
              <div>КПД η: <b style={{ color: "var(--recovery)" }}>{furnace.thermal_efficiency_pct.toFixed(1)}%</b></div>
              <div>Топливо: <b>{furnace.q_fuel_kw.toFixed(1)} кВт</b></div>
              <div>Потери: <b>{furnace.q_stack_loss_kw.toFixed(1)} кВт</b></div>
            </div>
          ) : (
            <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
              Нет потребности в горячей утилите (Q_H,min = 0).
            </div>
          )}
        </div>
      </div>
    </div>
  );
};

/* ============================================================================
 * 3. HEAT CASCADE (MODERN REPLACEMENT FOR Cascada.ocx + PTA TABLE)
 * ========================================================================== */
export const CascadeView: React.FC<CommonViewProps> = ({ analysis }) => {
  const { pinch } = analysis;
  const uT = tSym(analysis);
  const intervals = pinch.intervals;

  return (
    <div className="p-3 h-full overflow-auto grid grid-cols-1 lg:grid-cols-5 gap-3">
      {/* Visual Vertical Heat Cascade */}
      <div
        className="lg:col-span-2 border rounded-sm p-3 flex flex-col"
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
      >
        <div className="font-semibold text-[12px] mb-2">
          Визуальный тепловой каскад (замена Cascada.ocx)
        </div>
        <div className="flex flex-col items-center gap-0.5 py-1 overflow-auto">
          <div
            className="px-3 py-1 rounded-xs border text-[11px] num font-bold"
            style={{ background: "var(--hot-soft)", borderColor: "var(--hot)", color: "var(--hot)" }}
          >
            Q_H,min = {pinch.q_hot_min.toFixed(2)} кВт ↓
          </div>

          {intervals.map((iv, idx) => {
            const isPinchBottom = Math.abs(iv.heat_out) < 1e-4 && idx + 1 < intervals.length;
            return (
              <React.Fragment key={idx}>
                <div
                  className="w-full max-w-[300px] border rounded-xs px-2.5 py-1 flex items-center justify-between text-[11px]"
                  style={{ background: "var(--bg-panel)", borderColor: "var(--border)" }}
                >
                  <span className="num font-semibold">
                    {iv.t_high_shifted.toFixed(1)} → {iv.t_low_shifted.toFixed(1)} {uT}
                  </span>
                  <span
                    className="num font-semibold"
                    style={{ color: iv.delta_h >= 0 ? "var(--hot)" : "var(--cold)" }}
                  >
                    {iv.delta_h >= 0 ? "+" : ""}
                    {iv.delta_h.toFixed(1)} кВт
                  </span>
                </div>
                {isPinchBottom ? (
                  <div
                    className="w-full max-w-[300px] text-center py-0.5 my-0.5 border-y-2 border-dashed text-[10.5px] font-bold num"
                    style={{ borderColor: "var(--pinch)", color: "var(--pinch)", background: "var(--pinch-soft)" }}
                  >
                    ═══ ПИНЧ: 0.00 кВт (T* = {iv.t_low_shifted.toFixed(2)} {uT}) ═══
                  </div>
                ) : (
                  <div className="text-[10.5px] num" style={{ color: "var(--text-muted)" }}>
                    ↓ {iv.heat_out.toFixed(1)} кВт
                  </div>
                )}
              </React.Fragment>
            );
          })}

          <div
            className="px-3 py-1 rounded-xs border text-[11px] num font-bold"
            style={{ background: "var(--cold-soft)", borderColor: "var(--cold)", color: "var(--cold)" }}
          >
            ↓ Q_C,min = {pinch.q_cold_min.toFixed(2)} кВт
          </div>
        </div>
      </div>

      {/* Exact Problem Table Algorithm table */}
      <div
        className="lg:col-span-3 border rounded-sm overflow-auto"
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
      >
        <div
          className="px-2.5 py-1.5 border-b font-semibold text-[12px]"
          style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
        >
          Алгоритм табличной задачи (Problem Table Algorithm)
        </div>
        <table className="cad-table">
          <thead>
            <tr>
              <th>#</th>
              <th className="text-right">T*_верх ({uT})</th>
              <th className="text-right">T*_низ ({uT})</th>
              <th className="text-right">ΣCP_гор</th>
              <th className="text-right">ΣCP_хол</th>
              <th className="text-right">ΔH инт. (кВт)</th>
              <th className="text-right">Вход (кВт)</th>
              <th className="text-right">Выход (кВт)</th>
            </tr>
          </thead>
          <tbody>
            {intervals.map((iv, idx) => {
              const pinchRow = Math.abs(iv.heat_out) < 1e-4;
              return (
                <tr key={idx} style={pinchRow ? { background: "var(--pinch-soft)" } : undefined}>
                  <td className="num">{idx + 1}</td>
                  <td className="num text-right">{iv.t_high_shifted.toFixed(2)}</td>
                  <td className="num text-right">{iv.t_low_shifted.toFixed(2)}</td>
                  <td className="num text-right" style={{ color: "var(--hot)" }}>
                    {iv.sum_cp_hot.toFixed(3)}
                  </td>
                  <td className="num text-right" style={{ color: "var(--cold)" }}>
                    {iv.sum_cp_cold.toFixed(3)}
                  </td>
                  <td className="num text-right font-semibold">{iv.delta_h.toFixed(2)}</td>
                  <td className="num text-right">{iv.heat_in.toFixed(2)}</td>
                  <td className="num text-right font-bold" style={pinchRow ? { color: "var(--pinch)" } : undefined}>
                    {iv.heat_out.toFixed(2)}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
};

/* ============================================================================
 * 4. DRIVING FORCE PLOT (DFP) WITH OVERLAID HEAT EXCHANGERS
 * ========================================================================== */
export const DfpView: React.FC<CommonViewProps> = ({ analysis }) => {
  const { pinch, dfp_exchangers, targets } = analysis;
  const uT = tSym(analysis);

  const series: ChartSeries[] = [
    {
      id: "dfp-curve",
      name: "Идеальный график движущей силы ΔT(T_хол)",
      color: "var(--accent)",
      strokeWidth: 2.4,
      showPoints: true,
      points: pinch.driving_force_plot.map((p) => ({ x: p.t_cold, y: p.dt })),
    },
  ];

  const recupSegs = dfp_exchangers.filter((s) => s.kind === "Recuperative");
  if (recupSegs.length > 0) {
    series.push({
      id: "dfp-hx",
      name: "Установленные рекуперативные ТО (отрезки)",
      color: "var(--recovery)",
      strokeWidth: 2.4,
      segmentsOnly: true,
      points: recupSegs.flatMap((s) => [
        { x: s.t_cold_1, y: s.dt_1, label: `E${s.exchanger_id}` },
        { x: s.t_cold_2, y: s.dt_2 },
      ]),
    });
  }

  const refLines: ChartRefLine[] = [
    { axis: "y", value: pinch.dt_min, color: "var(--pinch)", label: `ΔT_min = ${pinch.dt_min.toFixed(1)} K` },
  ];
  if (targets.t_pinch_cold !== null) {
    refLines.push({
      axis: "x",
      value: targets.t_pinch_cold,
      color: "var(--pinch)",
      label: `T_пинч,хол = ${targets.t_pinch_cold.toFixed(1)}`,
    });
  }

  return (
    <div className="p-3 h-full overflow-auto flex flex-col gap-3">
      <ScientificChart
        title="График движущей силы (Driving Force Plot — Смит § 6.5.2)"
        subtitle="Совпадение отрезка ТО с синей кривой означает вертикальный теплообмен (минимум площади); отрезок ниже кривой сигнализирует о перерасходе поверхности"
        xLabel={`Температура холодной составной кривой T_хол (${uT})`}
        yLabel="Движущая сила ΔT = T_гор − T_хол (K)"
        series={series}
        refLines={refLines}
        height={400}
        exportFileName="driving_force_plot"
      />
      <div
        className="border rounded-sm p-2.5 text-[11.5px]"
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)", color: "var(--text-secondary)" }}
      >
        <b>Инженерная интерпретация:</b> если суммарная площадь установленной сети превышает целевую (
        <span className="num font-semibold">{targets.area_min.toFixed(1)} м²</span> 1–1 /{" "}
        <span className="num font-semibold">{targets.area_1_2.toFixed(1)} м²</span> 1–2) более чем на 10%, найдите
        отрезки <span className="font-semibold" style={{ color: "var(--recovery)" }}>E#</span>, проседающие ниже кривой
        DFP — пересмотрите правило «галочки» (Tick-Off) для этих аппаратов.
      </div>
    </div>
  );
};

/* ============================================================================
 * 5. SUPER-TARGETING (4-PANEL SYNCHRONIZED ΔT_min OPTIMIZATION SUITE)
 * ========================================================================== */
export const SuperTargetView: React.FC<CommonViewProps> = ({ analysis, onUpdateDocument }) => {
  const [dtStart, setDtStart] = useState(3);
  const [dtEnd, setDtEnd] = useState(40);
  const [steps, setSteps] = useState(25);
  const [data, setData] = useState<DtMinSweepResponse | null>(null);
  const [busy, setBusy] = useState(false);

  const runSweep = async () => {
    setBusy(true);
    try {
      const res = await sweepDtMin(
        analysis.document.project.streams,
        dtStart,
        dtEnd,
        steps,
        analysis.document.cost_model,
        analysis.document.settings
      );
      setData(res);
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    void runSweep();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [analysis.document.project.streams, analysis.document.cost_model, analysis.document.settings]);

  const opt = data?.optimum;
  const pts = data?.points ?? [];
  const jumpLines: ChartRefLine[] = pts
    .filter((p) => p.is_topological_jump)
    .map((p) => ({ axis: "x", value: p.dt_min, color: "#94a3b8", dashed: true }));
  if (opt) {
    jumpLines.push({
      axis: "x",
      value: opt.dt_min,
      color: "var(--recovery)",
      label: `Опт ${opt.dt_min.toFixed(1)} K`,
    });
  }

  return (
    <div className="p-3 h-full overflow-auto flex flex-col gap-3">
      <div
        className="border rounded-sm px-3 py-2 flex flex-wrap items-center justify-between gap-2"
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
      >
        <div className="flex items-center gap-2 text-[11.5px]">
          <span className="font-semibold">Диапазон ΔT_min:</span>
          <input type="number" className="cad-input w-16 num" value={dtStart} onChange={(e) => setDtStart(Number(e.target.value))} />
          <span>до</span>
          <input type="number" className="cad-input w-16 num" value={dtEnd} onChange={(e) => setDtEnd(Number(e.target.value))} />
          <span>K · точек:</span>
          <input type="number" className="cad-input w-14 num" value={steps} onChange={(e) => setSteps(Number(e.target.value))} />
          <button className="cad-btn cad-btn-primary" onClick={runSweep} disabled={busy}>
            <Play size={12} /> {busy ? "Расчёт..." : "Пересчитать"}
          </button>
        </div>

        {opt && (
          <div className="flex items-center gap-3 text-[11.5px]">
            <span>
              Оптимум: <b className="num" style={{ color: "var(--recovery)" }}>{opt.dt_min.toFixed(2)} K</b> → TAC{" "}
              <b className="num">{opt.total_annual_cost.toFixed(0)} $/год</b>
            </span>
            <button
              className="cad-btn cad-btn-primary"
              onClick={() =>
                onUpdateDocument((d) => ({
                  ...d,
                  project: { ...d.project, dt_min: Number(opt.dt_min.toFixed(2)) },
                }))
              }
            >
              <Sparkles size={12} /> Применить оптимум
            </button>
          </div>
        )}
      </div>

      <div className="grid grid-cols-1 xl:grid-cols-2 gap-3">
        <ScientificChart
          title="1. Приведённые затраты (TAC / OPEX / CAPEX) vs ΔT_min"
          subtitle="Серые пунктиры — границы топологических регионов (скачки N_min / секций)"
          xLabel="ΔT_min (K)"
          yLabel="Затраты ($/год)"
          height={260}
          exportFileName="supertarget_costs"
          refLines={jumpLines}
          series={[
            { id: "tac", name: "Полные затраты (TAC)", color: "var(--text-main)", strokeWidth: 2.5, points: pts.map((p) => ({ x: p.dt_min, y: p.total_annual_cost })) },
            { id: "opex", name: "Энергия (OPEX)", color: "var(--hot)", dashed: true, points: pts.map((p) => ({ x: p.dt_min, y: p.operating_cost })) },
            { id: "capex", name: "Капитальные (CAPEX год.)", color: "var(--cold)", dashed: true, points: pts.map((p) => ({ x: p.dt_min, y: p.capital_cost_annual })) },
          ]}
        />
        <ScientificChart
          title="2. Энергетические цели (Q_H,min и Q_C,min) vs ΔT_min"
          xLabel="ΔT_min (K)"
          yLabel="Нагрузка утилит (кВт)"
          height={260}
          exportFileName="supertarget_energy"
          refLines={
            analysis.pinch.threshold_dt !== null
              ? [{ axis: "x", value: analysis.pinch.threshold_dt, color: "var(--pinch)", label: `ΔT_порог = ${analysis.pinch.threshold_dt.toFixed(1)} K` }]
              : []
          }
          series={[
            { id: "qh", name: "Q_H,min (нагрев)", color: "var(--hot)", points: pts.map((p) => ({ x: p.dt_min, y: p.q_hot_min })) },
            { id: "qc", name: "Q_C,min (охлаждение)", color: "var(--cold)", points: pts.map((p) => ({ x: p.dt_min, y: p.q_cold_min })) },
          ]}
        />
        <ScientificChart
          title="3. Целевая площадь поверхности (1–1 и 1–2) vs ΔT_min"
          xLabel="ΔT_min (K)"
          yLabel="Площадь (м²)"
          height={250}
          exportFileName="supertarget_area"
          series={[
            { id: "a12", name: "Площадь 1–2 (кожухотрубчатые)", color: "var(--accent)", points: pts.map((p) => ({ x: p.dt_min, y: p.area_1_2 })) },
            { id: "a11", name: "Площадь 1–1 (противоток)", color: "var(--recovery)", dashed: true, points: pts.map((p) => ({ x: p.dt_min, y: p.area_min })) },
          ]}
        />
        <ScientificChart
          title="4. Число аппаратов (N_min) и секций 1–2 (Ahmad–Smith)"
          xLabel="ΔT_min (K)"
          yLabel="Количество (шт.)"
          height={250}
          exportFileName="supertarget_units"
          series={[
            { id: "shells", name: "Секций 1–2 (N_секц)", color: "var(--util-pinch)", showPoints: true, points: pts.map((p) => ({ x: p.dt_min, y: p.shells_total })) },
            { id: "nmin", name: "Аппаратов N_min (MER)", color: "var(--pinch)", dashed: true, showPoints: true, points: pts.map((p) => ({ x: p.dt_min, y: p.units.n_min_mer })) },
          ]}
        />
      </div>
    </div>
  );
};

/* ============================================================================
 * 6. EXERGY ANALYSIS VIEW (SMITH § 8.1 + HINT DIALOG 317)
 * ========================================================================== */
export const ExergyView: React.FC<CommonViewProps> = ({ analysis, onUpdateDocument }) => {
  const { exergy } = analysis;

  return (
    <div className="p-3 h-full overflow-auto flex flex-col gap-3">
      <div
        className="border rounded-sm px-3 py-2 flex flex-wrap items-center justify-between gap-3"
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
      >
        <div className="flex items-center gap-2 text-[11.5px]">
          <span className="font-semibold">Температура окр. среды T₀ (K):</span>
          <input
            type="number"
            step="1"
            className="cad-input w-20 num"
            value={analysis.document.settings.t_ambient_k}
            onChange={(e) =>
              onUpdateDocument((d) => ({
                ...d,
                settings: { ...d.settings, t_ambient_k: Math.max(100, Number(e.target.value) || 298.15) },
              }))
            }
          />
        </div>
        <div className="flex flex-wrap gap-4 text-[11.5px] num">
          <span>
            Цель (подведено / рекуперировано / σT₀):{" "}
            <b>{exergy.target_required_exergy_kw.toFixed(1)}</b> /{" "}
            <b style={{ color: "var(--recovery)" }}>{exergy.target_recovered_exergy_kw.toFixed(1)}</b> /{" "}
            <b style={{ color: "var(--hot)" }}>{exergy.target_irreversibility_kw.toFixed(1)} кВт</b>
          </span>
          <span>
            Сеть (σT₀ / рац. КПД): <b>{exergy.installed_irreversibility_kw.toFixed(1)} кВт</b> /{" "}
            <b style={{ color: "var(--accent)" }}>{exergy.installed_rational_efficiency_pct.toFixed(1)}%</b>
          </span>
        </div>
      </div>

      <div className="grid grid-cols-1 xl:grid-cols-2 gap-3">
        <ScientificChart
          title="Эксергетические составные кривые (ЭСК: η_c = 1 − T₀/T)"
          subtitle="Площадь между кривыми численно равна потерям эксергии σT₀"
          xLabel="Энтальпия H (кВт)"
          yLabel="Фактор Карно η_c"
          height={310}
          exportFileName="exergy_composite_curves"
          series={[
            { id: "eh", name: "Горячая ЭСК", color: "var(--hot)", points: exergy.hot_exergy_cc.map((p) => ({ x: p.enthalpy, y: p.carnot_factor })) },
            { id: "ec", name: "Холодная ЭСК", color: "var(--cold)", points: exergy.cold_exergy_cc.map((p) => ({ x: p.enthalpy, y: p.carnot_factor })) },
          ]}
        />
        <ScientificChart
          title="Большая эксергетическая составная кривая (БЭСК / Exergy GCC)"
          xLabel="Нетто-энтальпия H (кВт)"
          yLabel="Фактор Карно η_c"
          height={310}
          exportFileName="exergy_gcc"
          series={[
            { id: "egcc", name: "БЭСК", color: "var(--util-pinch)", points: exergy.exergy_gcc.map((p) => ({ x: p.enthalpy, y: p.carnot_factor })) },
          ]}
        />
      </div>

      <div
        className="border rounded-sm overflow-auto"
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
      >
        <div
          className="px-2.5 py-1.5 border-b font-semibold text-[12px]"
          style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
        >
          Эксергетический баланс по теплообменникам сети (HINT Dialog 317)
        </div>
        {exergy.exchanger_rows.length === 0 ? (
          <div className="p-3 text-[11.5px]" style={{ color: "var(--text-muted)" }}>
            Разместите теплообменники на Grid Diagram, чтобы оценить их необратимость и рациональный КПД.
          </div>
        ) : (
          <table className="cad-table">
            <thead>
              <tr>
                <th>№</th>
                <th>Теплообменник</th>
                <th className="text-right">Подведено эксергии (кВт)</th>
                <th className="text-right">Получено эксергии (кВт)</th>
                <th className="text-right">Необратимость σT₀ (кВт)</th>
                <th className="text-right">Рац. КПД (%)</th>
              </tr>
            </thead>
            <tbody>
              {exergy.exchanger_rows.map((r) => (
                <tr key={r.exchanger_id}>
                  <td className="num">{r.exchanger_id}</td>
                  <td className="font-medium">{r.name}</td>
                  <td className="num text-right">{r.exergy_supplied_kw.toFixed(2)}</td>
                  <td className="num text-right">{r.exergy_received_kw.toFixed(2)}</td>
                  <td className="num text-right" style={{ color: "var(--hot)" }}>
                    {r.irreversibility_kw.toFixed(2)}
                  </td>
                  <td className="num text-right font-semibold" style={{ color: "var(--recovery)" }}>
                    {r.rational_efficiency_pct.toFixed(1)}%
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
};

/* ============================================================================
 * 7. RETROFIT TARGETING & NETWORK PINCH VIEW (SMITH CH. 7)
 * ========================================================================== */
export const RetrofitView: React.FC<CommonViewProps> = ({ analysis, onUpdateDocument }) => {
  const [retro, setRetro] = useState<RetrofitAnalysisResult | null>(null);

  useEffect(() => {
    analyzeRetrofit(analysis.document).then(setRetro).catch(() => setRetro(null));
  }, [analysis.document]);

  return (
    <div className="p-3 h-full overflow-auto flex flex-col gap-3">
      <div
        className="border rounded-sm px-3 py-2 flex flex-wrap items-center justify-between gap-3"
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
      >
        <div className="flex flex-wrap items-center gap-3 text-[11.5px]">
          <label className="inline-flex items-center gap-1.5">
            <span>Сущ. нагрев E_сущ (кВт):</span>
            <input
              type="number"
              className="cad-input w-24 num"
              placeholder={retro?.existing_energy_kw.toFixed(0) ?? ""}
              value={analysis.document.settings.existing_hot_utility_kw ?? ""}
              onChange={(e) => {
                const v = e.target.value === "" ? null : Number(e.target.value);
                onUpdateDocument((d) => ({
                  ...d,
                  settings: { ...d.settings, existing_hot_utility_kw: v },
                }));
              }}
            />
          </label>
          <label className="inline-flex items-center gap-1.5">
            <span>Сущ. площадь A_сущ (м²):</span>
            <input
              type="number"
              className="cad-input w-24 num"
              placeholder={retro?.existing_area_m2.toFixed(0) ?? ""}
              value={analysis.document.settings.existing_area_m2 ?? ""}
              onChange={(e) => {
                const v = e.target.value === "" ? null : Number(e.target.value);
                onUpdateDocument((d) => ({
                  ...d,
                  settings: { ...d.settings, existing_area_m2: v },
                }));
              }}
            />
          </label>
        </div>

        {retro && (
          <div className="flex flex-wrap items-center gap-4 text-[11.5px] num">
            <span>
              Эффективность α:{" "}
              <b style={{ color: retro.area_efficiency_alpha < 0.85 ? "var(--pinch)" : "var(--recovery)" }}>
                {retro.area_efficiency_alpha.toFixed(3)}
              </b>
            </span>
            <span>
              Модель:{" "}
              <b>
                {retro.recommended_alpha_model === "IncrementalAlpha"
                  ? "Инкрементальная (α < 0.85)"
                  : "Постоянная α"}
              </b>
            </span>
            <span>
              Потенциал экономии: <b style={{ color: "var(--recovery)" }}>{retro.potential_savings_kw.toFixed(1)} кВт</b>
            </span>
          </div>
        )}
      </div>

      {retro && (
        <>
          <div className="grid grid-cols-1 xl:grid-cols-2 gap-3">
            <ScientificChart
              title="Кривая реконструкции «Площадь — Энергия» A(E)"
              subtitle="Область между идеальной кривой A_цель и кривой α = const — зона хороших проектов реконструкции"
              xLabel="Потребление горячих утилит E (кВт)"
              yLabel="Площадь теплообмена A (м²)"
              height={320}
              exportFileName="retrofit_area_energy"
              series={[
                { id: "target", name: "Идеальная цель A_цель(E)", color: "var(--accent)", points: retro.curve.map((p) => ({ x: p.energy_kw, y: p.target_area_m2 })) },
                { id: "const-a", name: "Прогноз α = const", color: "var(--hot)", dashed: true, points: retro.curve.map((p) => ({ x: p.energy_kw, y: p.area_const_alpha_m2 })) },
                { id: "inc-a", name: "Инкрементальная α (Δα=1)", color: "var(--recovery)", dashed: true, points: retro.curve.map((p) => ({ x: p.energy_kw, y: p.area_inc_alpha_m2 })) },
                { id: "existing", name: "Действующая установка", color: "#0f172a", showPoints: true, points: [{ x: retro.existing_energy_kw, y: retro.existing_area_m2 }] },
              ]}
            />
            <ScientificChart
              title="Инвестиции vs Годовая экономия энергии"
              xLabel="Инвестиции в доп. площадь ($)"
              yLabel="Годовая экономия энергии ($/год)"
              height={320}
              exportFileName="retrofit_payback"
              series={[
                {
                  id: "sav",
                  name: "Кривая окупаемости",
                  color: "var(--recovery)",
                  showPoints: true,
                  points: retro.curve
                    .filter((p) => p.investment_usd > 0 && p.annual_savings_usd > 0)
                    .map((p) => ({ x: p.investment_usd, y: p.annual_savings_usd })),
                },
              ]}
            />
          </div>

          <div className="grid grid-cols-1 xl:grid-cols-2 gap-3">
            <div
              className="border rounded-sm p-2.5"
              style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
            >
              <div className="font-semibold text-[12px] mb-1.5">
                Диагностика Сетевого пинча (Network Pinch — Zhu & Asante)
              </div>
              {retro.network_pinch_matches.length === 0 ? (
                <div className="text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                  В текущей сети нет рекуперативных ТО для локализации сетевого пинча.
                </div>
              ) : (
                <table className="cad-table">
                  <thead>
                    <tr>
                      <th>ТО</th>
                      <th className="text-right">Мин. ΔT (K)</th>
                      <th className="text-right">Q (кВт)</th>
                      <th className="text-right">T_гор / T_хол</th>
                    </tr>
                  </thead>
                  <tbody>
                    {retro.network_pinch_matches.map((m) => (
                      <tr key={m.exchanger_id}>
                        <td className="font-semibold">E{m.exchanger_id}: {m.name}</td>
                        <td className="num text-right" style={{ color: "var(--pinch)" }}>{m.min_approach_dt.toFixed(2)}</td>
                        <td className="num text-right">{m.duty_kw.toFixed(1)}</td>
                        <td className="num text-right">{m.t_hot_pinch_side.toFixed(1)} / {m.t_cold_pinch_side.toFixed(1)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>

            <div
              className="border rounded-sm p-2.5"
              style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
            >
              <div className="font-semibold text-[12px] mb-1.5">
                Чек-лист 4 структурных модификаций (Смит § 7.4.5)
              </div>
              <div className="space-y-1.5">
                {retro.recommendations.map((rec, i) => (
                  <div
                    key={i}
                    className="p-2 border rounded-xs text-[11.5px]"
                    style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
                  >
                    <div className="font-semibold">
                      P{rec.priority} · {rec.title}
                    </div>
                    <div style={{ color: "var(--text-secondary)" }}>{rec.detail}</div>
                  </div>
                ))}
              </div>
            </div>
          </div>
        </>
      )}
    </div>
  );
};

/* ============================================================================
 * 8. SENSITIVITY (TARGET + FIXED-UA NETWORK), DISTURBANCES & PLUS/MINUS ADVISOR
 * ========================================================================== */
function parseNumericTable(raw: string): number[] {
  return raw
    .split(/[\s,;]+/)
    .map((s) => Number(s.trim().replace(",", ".")))
    .filter((v) => Number.isFinite(v));
}

function parseSequenceIds(raw: string): number[] | null {
  const nums = raw
    .split(/[\s,;]+/)
    .map((s) => Number(s.trim()))
    .filter((v) => Number.isInteger(v) && v > 0);
  return nums.length > 0 ? nums : null;
}

export const SensitivityView: React.FC<CommonViewProps> = ({ analysis }) => {
  const streams = analysis.document.project.streams;
  const exchangers = analysis.document.exchangers;
  const uT = tSym(analysis);

  const [mode, setMode] = useState<"target" | "network">("target");
  const [inputMode, setInputMode] = useState<"range" | "table">("range");
  const [paramKey, setParamKey] = useState("dt_min");
  const [pairStream1, setPairStream1] = useState<number>(streams[0]?.id ?? 1);
  const [pairStream2, setPairStream2] = useState<number>(streams[1]?.id ?? streams[0]?.id ?? 1);
  const [minVal, setMinVal] = useState(5);
  const [maxVal, setMaxVal] = useState(30);
  const [numPts, setNumPts] = useState(15);
  const [tableText, setTableText] = useState("5, 10, 15, 20, 25, 30");
  const [seqText, setSeqText] = useState("");
  const [trackedHxId, setTrackedHxId] = useState<number>(exchangers[0]?.id ?? 0);

  const [targetRes, setTargetRes] = useState<SensitivityResult | null>(null);
  const [netRes, setNetRes] = useState<NetworkSensitivityResult | null>(null);
  const [uaSnapshot, setUaSnapshot] = useState<FixedUaSimulationResult | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [running, setRunning] = useState(false);

  useEffect(() => {
    if (streams.length > 0 && !streams.some((s) => s.id === pairStream1)) {
      setPairStream1(streams[0].id);
    }
    if (streams.length > 1 && !streams.some((s) => s.id === pairStream2)) {
      setPairStream2(streams[1].id);
    } else if (streams.length === 1) {
      setPairStream2(streams[0].id);
    }
  }, [streams, pairStream1, pairStream2]);

  useEffect(() => {
    if (exchangers.length > 0 && !exchangers.some((e) => e.id === trackedHxId)) {
      setTrackedHxId(exchangers[0].id);
    }
  }, [exchangers, trackedHxId]);

  const applyParamDefaults = (k: string) => {
    setParamKey(k);
    if (k === "dt_min") {
      const lo = Math.max(2, Number((analysis.document.project.dt_min * 0.5).toFixed(1)));
      const hi = Number((analysis.document.project.dt_min * 1.8).toFixed(1));
      setMinVal(lo);
      setMaxVal(hi);
      setTableText(`${lo}, ${analysis.document.project.dt_min}, ${hi}`);
    } else if (k === "pair_tt" || k === "pair_tmcp") {
      setMinVal(-15);
      setMaxVal(15);
      setNumPts(13);
      setTableText("-15, -10, -5, 0, 5, 10, 15");
    } else if (k.startsWith("ts:")) {
      const s = streams.find((x) => x.id === Number(k.slice(3)));
      if (s) {
        const ts = s.points[0]?.temperature ?? 100;
        const lo = Number((ts - 15).toFixed(1));
        const hi = Number((ts + 15).toFixed(1));
        setMinVal(lo);
        setMaxVal(hi);
        setTableText(`${lo}, ${ts.toFixed(1)}, ${hi}`);
      }
    } else if (k.startsWith("cp:")) {
      const s = streams.find((x) => x.id === Number(k.slice(3)));
      if (s && s.points.length >= 2) {
        const dt = Math.abs(s.points[0].temperature - s.points[s.points.length - 1].temperature);
        const cp = dt > 1e-6 ? Math.abs(s.points[s.points.length - 1].enthalpy) / dt : 1;
        const lo = Number((cp * 0.7).toFixed(3));
        const hi = Number((cp * 1.3).toFixed(3));
        setMinVal(lo);
        setMaxVal(hi);
        setTableText(`${lo}, ${cp.toFixed(3)}, ${hi}`);
      }
    }
  };

  const buildSweep = (): SweepValues => {
    if (inputMode === "table") {
      return { Table: parseNumericTable(tableText) };
    }
    return { Range: { min: minVal, max: maxVal, num_points: Math.max(2, Math.min(150, numPts)) } };
  };

  const handleRun = async () => {
    setErr(null);
    setRunning(true);
    try {
      const sweep = buildSweep();
      if (mode === "target") {
        let param: SensitivityParameter = "DtMin";
        if (paramKey.startsWith("ts:")) {
          param = { StreamSupplyTemp: { stream_id: Number(paramKey.slice(3)) } };
        } else if (paramKey.startsWith("cp:")) {
          param = { StreamMcp: { stream_id: Number(paramKey.slice(3)) } };
        }
        const r = await runSensitivitySweep(analysis.document, param, sweep);
        setTargetRes(r);
      } else {
        let param: NetworkSensitivityParameter = "DtMin";
        if (paramKey.startsWith("ts:")) {
          param = { StreamSupplyTemp: { stream_id: Number(paramKey.slice(3)) } };
        } else if (paramKey.startsWith("cp:")) {
          param = { StreamMcp: { stream_id: Number(paramKey.slice(3)) } };
        } else if (paramKey === "pair_tt") {
          param = { TempTempPct: { stream_id_1: pairStream1, stream_id_2: pairStream2 } };
        } else if (paramKey === "pair_tmcp") {
          param = { TempMcpPct: { temp_stream_id: pairStream1, mcp_stream_id: pairStream2 } };
        }
        const seq = parseSequenceIds(seqText);
        const r = await runNetworkSensitivity(analysis.document, param, sweep, {}, seq);
        setNetRes(r);
        if (r.points[0]?.exchangers.length && !r.points[0].exchangers.some((e) => e.exchanger_id === trackedHxId)) {
          setTrackedHxId(r.points[0].exchangers[0].exchanger_id);
        }
      }
    } catch (e) {
      setErr(String(e));
    } finally {
      setRunning(false);
    }
  };

  const handleSingleUaRating = async () => {
    setErr(null);
    setRunning(true);
    try {
      const seq = parseSequenceIds(seqText);
      const snap = await simulateFixedUa(analysis.document, {}, seq);
      setUaSnapshot(snap);
    } catch (e) {
      setErr(String(e));
    } finally {
      setRunning(false);
    }
  };

  const trackedHxSeries = useMemo(() => {
    if (!netRes || netRes.points.length === 0) return null;
    const sample = netRes.points[0].exchangers.find((e) => e.exchanger_id === trackedHxId)
      ?? netRes.points[0].exchangers[0];
    if (!sample) return null;
    return {
      name: `#${sample.exchanger_id} ${sample.name}`,
      tHotOut: netRes.points.map((p) => {
        const ex = p.exchangers.find((e) => e.exchanger_id === sample.exchanger_id);
        return { x: p.param_value, y: ex?.t_hot_out ?? 0 };
      }),
      tColdOut: netRes.points.map((p) => {
        const ex = p.exchangers.find((e) => e.exchanger_id === sample.exchanger_id);
        return { x: p.param_value, y: ex?.t_cold_out ?? 0 };
      }),
      minApproach: netRes.points.map((p) => ({ x: p.param_value, y: p.min_approach_k })),
      crossovers: netRes.points.filter((p) => p.has_crossover).length,
    };
  }, [netRes, trackedHxId]);

  return (
    <div className="p-3 h-full overflow-auto flex flex-col gap-3">
      {/* Mode Switcher & Parametric Sensitivity Controls */}
      <div
        className="border rounded-sm p-2.5 flex flex-col gap-2 text-[11.5px]"
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
      >
        <div className="flex flex-wrap items-center justify-between gap-2 pb-1.5 border-b" style={{ borderColor: "var(--border-subtle)" }}>
          <div className="flex items-center gap-1">
            <button
              className={`cad-btn ${mode === "target" ? "cad-btn-primary" : ""}`}
              onClick={() => {
                setMode("target");
                if (paramKey === "pair_tt" || paramKey === "pair_tmcp") applyParamDefaults("dt_min");
              }}
            >
              Целевые показатели (Pinch Targets)
            </button>
            <button
              className={`cad-btn ${mode === "network" ? "cad-btn-primary" : ""}`}
              onClick={() => setMode("network")}
            >
              Поверочная симуляция сети (Фикс. UA)
            </button>
          </div>
          <div className="flex items-center gap-2 text-[11px]" style={{ color: "var(--text-secondary)" }}>
            <label className="flex items-center gap-1 cursor-pointer">
              <input type="radio" checked={inputMode === "range"} onChange={() => setInputMode("range")} />
              Диапазон (2..150)
            </label>
            <label className="flex items-center gap-1 cursor-pointer">
              <input type="radio" checked={inputMode === "table"} onChange={() => setInputMode("table")} />
              Таблица значений
            </label>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <span className="font-semibold">Параметр:</span>
          <select
            className="cad-input"
            value={paramKey}
            onChange={(e) => applyParamDefaults(e.target.value)}
          >
            <option value="dt_min">ΔT_min (глобальная)</option>
            {mode === "network" && streams.length >= 2 && (
              <>
                <option value="pair_tt">Парный T/T (% / %) — два потока T_s</option>
                <option value="pair_tmcp">Парный T/m·cp (% / %) — T_s и m·cp</option>
              </>
            )}
            {streams.map((s) => (
              <React.Fragment key={s.id}>
                <option value={`ts:${s.id}`}>Поток S{s.id} ({s.name || "без имени"}) — T_s</option>
                {!s.is_phase_change && (
                  <option value={`cp:${s.id}`}>Поток S{s.id} ({s.name || "без имени"}) — m·cp</option>
                )}
              </React.Fragment>
            ))}
          </select>

          {mode === "network" && (paramKey === "pair_tt" || paramKey === "pair_tmcp") && (
            <>
              <span className="text-[11px]" style={{ color: "var(--text-secondary)" }}>
                {paramKey === "pair_tt" ? "Поток 1 (T_s):" : "T_s потока:"}
              </span>
              <select
                className="cad-input"
                value={pairStream1}
                onChange={(e) => setPairStream1(Number(e.target.value))}
              >
                {streams.map((s) => (
                  <option key={s.id} value={s.id}>S{s.id} ({s.name || "без имени"})</option>
                ))}
              </select>
              <span className="text-[11px]" style={{ color: "var(--text-secondary)" }}>
                {paramKey === "pair_tt" ? "Поток 2 (T_s):" : "m·cp потока:"}
              </span>
              <select
                className="cad-input"
                value={pairStream2}
                onChange={(e) => setPairStream2(Number(e.target.value))}
              >
                {streams.map((s) => (
                  <option key={s.id} value={s.id}>S{s.id} ({s.name || "без имени"})</option>
                ))}
              </select>
            </>
          )}

          {inputMode === "range" ? (
            <>
              <span>От</span>
              <input type="number" className="cad-input w-20 num" value={minVal} onChange={(e) => setMinVal(Number(e.target.value))} />
              <span>до</span>
              <input type="number" className="cad-input w-20 num" value={maxVal} onChange={(e) => setMaxVal(Number(e.target.value))} />
              {(paramKey === "pair_tt" || paramKey === "pair_tmcp") && <span>%</span>}
              <span>Точек</span>
              <input type="number" min={2} max={150} className="cad-input w-14 num" value={numPts} onChange={(e) => setNumPts(Number(e.target.value))} />
            </>
          ) : (
            <>
              <span>Значения:</span>
              <input
                type="text"
                className="cad-input w-56 num"
                placeholder="напр. 5, 10, 15, 25"
                value={tableText}
                onChange={(e) => setTableText(e.target.value)}
              />
            </>
          )}

          {mode === "network" && (
            <>
              <span title="Необязательный порядок расчёта ТО по ID через запятую (пусто = авто топология)">
                Порядок ТО:
              </span>
              <input
                type="text"
                className="cad-input w-28 num"
                placeholder="авто"
                value={seqText}
                onChange={(e) => setSeqText(e.target.value)}
              />
            </>
          )}

          <button className="cad-btn cad-btn-primary" disabled={running} onClick={handleRun}>
            <Play size={12} /> {mode === "target" ? "Запустить анализ" : "Запустить скан (Фикс. UA)"}
          </button>

          {mode === "network" && (
            <button
              className="cad-btn"
              disabled={running || exchangers.length === 0}
              onClick={handleSingleUaRating}
              title="Рассчитать текущую сеть в поверочном режиме (FUN_004265d0) при фиксированном UA"
            >
              Поверочный снимок (Фикс. UA)
            </button>
          )}

          {err && <span style={{ color: "var(--danger)" }}>{err}</span>}
        </div>
      </div>

      {/* Target Sensitivity Charts */}
      {mode === "target" && targetRes && (
        <div className="grid grid-cols-1 xl:grid-cols-2 gap-3">
          <ScientificChart
            title={`Чувствительность энергетики: ${targetRes.label}`}
            subtitle={`Эластичность Q_H: ${targetRes.elasticity_qh.toFixed(2)} %/% · Q_C: ${targetRes.elasticity_qc.toFixed(2)} %/%`}
            xLabel={targetRes.label}
            yLabel="Утилиты (кВт)"
            height={250}
            exportFileName="sensitivity_energy"
            series={[
              { id: "qh", name: "Q_H,min", color: "var(--hot)", points: targetRes.points.map((p) => ({ x: p.param_value, y: p.q_hot_min })) },
              { id: "qc", name: "Q_C,min", color: "var(--cold)", points: targetRes.points.map((p) => ({ x: p.param_value, y: p.q_cold_min })) },
            ]}
          />
          <ScientificChart
            title={`Чувствительность полных затрат TAC: ${targetRes.label}`}
            subtitle={`Эластичность TAC: ${targetRes.elasticity_tac.toFixed(2)} %/%`}
            xLabel={targetRes.label}
            yLabel="TAC ($/год)"
            height={250}
            exportFileName="sensitivity_tac"
            series={[
              { id: "tac", name: "TAC", color: "var(--accent)", points: targetRes.points.map((p) => ({ x: p.param_value, y: p.total_annual_cost })) },
            ]}
          />
        </div>
      )}

      {/* Fixed-UA Network Sensitivity Charts */}
      {mode === "network" && netRes && (
        <div className="flex flex-col gap-3">
          <div className="grid grid-cols-1 xl:grid-cols-2 gap-3">
            <ScientificChart
              title={`Сеть (Фикс. UA): Утилиты и рекуперация — ${netRes.label}`}
              subtitle={`Порядок: [${netRes.calc_sequence.map((id) => `#${id}`).join(" → ")}] · Эласт. Q_рек: ${netRes.elasticity_q_recup.toFixed(2)} %/% · Q_H: ${netRes.elasticity_qh_net.toFixed(2)} %/%`}
              xLabel={`${netRes.label} (${netRes.x_unit})`}
              yLabel="Мощность (кВт)"
              height={260}
              exportFileName="network_sensitivity_duties"
              series={[
                { id: "qrec", name: "Q_рек (сеть)", color: "var(--pinch)", points: netRes.points.map((p) => ({ x: p.param_value, y: p.q_recuperated })) },
                { id: "qh_net", name: "Q_H (сеть)", color: "var(--hot)", points: netRes.points.map((p) => ({ x: p.param_value, y: p.q_hot_network })) },
                { id: "qc_net", name: "Q_C (сеть)", color: "var(--cold)", points: netRes.points.map((p) => ({ x: p.param_value, y: p.q_cold_network })) },
                { id: "qh_tgt", name: "Q_H,min (таргет)", color: "var(--hot)", dashed: true, points: netRes.points.map((p) => ({ x: p.param_value, y: p.q_hot_target })) },
              ]}
            />
            {trackedHxSeries && (
              <div className="flex flex-col gap-1.5">
                <div className="flex items-center justify-between text-[11px] px-1">
                  <div className="flex items-center gap-2">
                    <span className="font-semibold">Отслеживаемый ТО:</span>
                    <select
                      className="cad-input"
                      value={trackedHxId}
                      onChange={(e) => setTrackedHxId(Number(e.target.value))}
                    >
                      {netRes.points[0]?.exchangers.map((e) => (
                        <option key={e.exchanger_id} value={e.exchanger_id}>
                          ТО #{e.exchanger_id} ({e.name})
                        </option>
                      ))}
                    </select>
                  </div>
                  {trackedHxSeries.crossovers > 0 && (
                    <span className="font-semibold" style={{ color: "var(--danger)" }}>
                      ⚠ Темп. пересечение в {trackedHxSeries.crossovers} точк.
                    </span>
                  )}
                </div>
                <ScientificChart
                  title={`Выходные температуры ${trackedHxSeries.name} и min ΔT сети`}
                  subtitle={`Фиксированный UA · Эластичность TAC: ${netRes.elasticity_tac.toFixed(2)} %/%`}
                  xLabel={`${netRes.label} (${netRes.x_unit})`}
                  yLabel={`Температура / ΔT (${uT})`}
                  height={232}
                  exportFileName="network_sensitivity_temps"
                  series={[
                    { id: "tho", name: "T_h,out", color: "var(--hot)", points: trackedHxSeries.tHotOut },
                    { id: "tco", name: "T_c,out", color: "var(--cold)", points: trackedHxSeries.tColdOut },
                    { id: "mindt", name: "min ΔT сети", color: "var(--accent)", dashed: true, points: trackedHxSeries.minApproach },
                  ]}
                />
              </div>
            )}
          </div>
        </div>
      )}

      {/* Single-Point Fixed-UA Rating Snapshot Table */}
      {mode === "network" && uaSnapshot && (
        <div
          className="border rounded-sm overflow-auto"
          style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
        >
          <div
            className="px-2.5 py-1.5 border-b flex flex-wrap items-center justify-between gap-2 text-[11.5px]"
            style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
          >
            <span className="font-semibold">
              Поверочный расчёт сети (Фикс. UA — FUN_004265d0) · Порядок: [{uaSnapshot.calc_sequence.map((id) => `#${id}`).join(" → ")}]
            </span>
            <span className="num text-[11px]" style={{ color: uaSnapshot.converged ? "var(--ok)" : "var(--danger)" }}>
              {uaSnapshot.converged ? "Сходимость OK" : "Не сошлось"} · проходов: {uaSnapshot.outer_iterations} · невязка: {uaSnapshot.max_temp_residual.toExponential(2)} K · min ΔT = {uaSnapshot.min_approach_k.toFixed(2)} K
            </span>
          </div>
          <table className="cad-table">
            <thead>
              <tr>
                <th>ТО</th>
                <th className="text-right">UA (кВт/K)</th>
                <th className="text-right">Q (кВт)</th>
                <th className="text-right">T_h,in → T_h,out ({uT})</th>
                <th className="text-right">T_c,in → T_c,out ({uT})</th>
                <th className="text-right">LMTD (K)</th>
                <th className="text-right">F_T</th>
                <th className="text-right">min ΔT (K)</th>
                <th className="text-right">Итер.</th>
              </tr>
            </thead>
            <tbody>
              {uaSnapshot.exchangers.map((e) => (
                <tr key={e.id}>
                  <td className="font-semibold">#{e.id} {e.name}</td>
                  <td className="text-right num">{e.ua_kw_per_k.toFixed(3)}</td>
                  <td className="text-right num">{e.duty.toFixed(2)}</td>
                  <td className="text-right num">{e.t_hot_in.toFixed(2)} → {e.t_hot_out.toFixed(2)}</td>
                  <td className="text-right num">{e.t_cold_in.toFixed(2)} → {e.t_cold_out.toFixed(2)}</td>
                  <td className="text-right num">{e.lmtd.toFixed(2)}</td>
                  <td className="text-right num">{e.ft_factor.toFixed(3)}</td>
                  <td className="text-right num" style={{ color: e.min_approach <= 0 ? "var(--danger)" : undefined }}>
                    {e.min_approach.toFixed(2)}
                  </td>
                  <td className="text-right num">{e.iterations}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <div className="grid grid-cols-1 xl:grid-cols-2 gap-3">
        {/* Plus/Minus Process Modification Advisor */}
        <div
          className="border rounded-sm overflow-auto max-h-[320px]"
          style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
        >
          <div
            className="px-2.5 py-1.5 border-b font-semibold text-[12px]"
            style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
          >
            Принцип «Плюс / Минус» (модификации процесса — Смит § 6.1)
          </div>
          <table className="cad-table">
            <thead>
              <tr>
                <th>Поток</th>
                <th>Область</th>
                <th>Рекомендуемое действие</th>
                <th>Эффект</th>
              </tr>
            </thead>
            <tbody>
              {analysis.plus_minus_hints.map((h) => (
                <tr key={h.stream_id}>
                  <td
                    className="font-semibold"
                    style={{ color: h.kind === "Hot" ? "var(--hot)" : "var(--cold)" }}
                  >
                    S{h.stream_id}
                  </td>
                  <td>{h.region}</td>
                  <td className="whitespace-normal">{h.action}</td>
                  <td className="whitespace-normal" style={{ color: "var(--text-secondary)" }}>
                    {h.effect}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        {/* Disturbances Transmission Matrix (HINT Dialog 195) */}
        <div
          className="border rounded-sm overflow-auto max-h-[320px]"
          style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
        >
          <div
            className="px-2.5 py-1.5 border-b font-semibold text-[12px]"
            style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
          >
            Матрица передачи возмущений (Disturbances — пар: {analysis.disturbances.reachable_pairs_count})
          </div>
          {analysis.disturbances.stream_ids.length === 0 ? (
            <div className="p-3 text-[11.5px]" style={{ color: "var(--text-muted)" }}>Нет потоков.</div>
          ) : (
            <table className="cad-table">
              <thead>
                <tr>
                  <th>От \ К</th>
                  {analysis.disturbances.stream_ids.map((id) => (
                    <th key={id} className="text-center num">S{id}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {analysis.disturbances.stream_ids.map((rowId, rIdx) => (
                  <tr key={rowId}>
                    <td className="num font-semibold">S{rowId}</td>
                    {analysis.disturbances.matrix[rIdx].map((reach, cIdx) => (
                      <td
                        key={cIdx}
                        className="text-center num font-bold"
                        style={{
                          background: rIdx === cIdx ? "var(--bg-chrome)" : reach ? "var(--pinch-soft)" : undefined,
                          color: reach ? "var(--pinch)" : "var(--text-muted)",
                        }}
                      >
                        {rIdx === cIdx ? "·" : reach ? "★" : "—"}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </div>
    </div>
  );
};
