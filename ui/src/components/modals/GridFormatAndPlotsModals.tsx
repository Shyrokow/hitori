import React, { useEffect, useMemo, useRef, useState } from "react";
import { BarChart2, RotateCcw, Sliders, X } from "lucide-react";
import { sweepDtMin } from "../../api/tauriBridge";
import {
  DEFAULT_GRID_FORMAT,
  streamDh,
  streamMcp,
  streamTs,
  streamTt,
  type DtMinSweepResponse,
  type GridFormatSettings,
  type WorkspaceAnalysis,
} from "../../types/hint";
import { ScientificChart, type ChartSeries } from "../charts/ScientificChart";

export { DEFAULT_GRID_FORMAT, type GridFormatSettings };

interface GridFormatModalProps {
  format: GridFormatSettings;
  onChange: (next: GridFormatSettings) => void;
  onClose: () => void;
}

export const GridFormatModal: React.FC<GridFormatModalProps> = ({
  format,
  onChange,
  onClose,
}) => {
  const patch = (partial: Partial<GridFormatSettings>) =>
    onChange({ ...format, ...partial });
  const backdropDownRef = useRef(false);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/40 backdrop-blur-[2px] p-4 no-print"
      onMouseDown={(e) => {
        backdropDownRef.current = e.target === e.currentTarget;
      }}
      onClick={(e) => {
        if (e.target === e.currentTarget && backdropDownRef.current) onClose();
        backdropDownRef.current = false;
      }}
    >
      <div
        className="w-full max-w-md border rounded-xl shadow-2xl overflow-hidden"
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
      >
        <div
          className="studio-header px-4 py-2.5 border-b flex items-center justify-between"
          style={{ borderColor: "var(--border)" }}
        >
          <span className="font-semibold text-[12.5px] flex items-center gap-1.5">
            <Sliders size={13} style={{ color: "var(--accent)" }} /> Формат сеточной диаграммы (Grid Format)
          </span>
          <button type="button" className="cad-btn-ghost w-7 h-7 justify-center px-0" onClick={onClose}>
            <X size={14} />
          </button>
        </div>

        <div className="p-3.5 space-y-3 text-[11.5px]">
          {/* Quick Presets */}
          <div className="flex items-center gap-1.5">
            <span className="text-[11px]" style={{ color: "var(--text-secondary)" }}>
              Пресет:
            </span>
            <button
              className="cad-btn"
              onClick={() =>
                onChange({
                  fontSize: 9,
                  rowStep: 42,
                  branchGap: 18,
                  showInlineTemps: false,
                  showDutyBadges: true,
                  showPinchBand: true,
                  showStreamCp: false,
                  showRemainingDuty: true,
                })
              }
            >
              Компактный
            </button>
            <button
              className="cad-btn"
              onClick={() => onChange(DEFAULT_GRID_FORMAT)}
            >
              Стандарт HINT
            </button>
            <button
              className="cad-btn"
              onClick={() =>
                onChange({
                  fontSize: 12,
                  rowStep: 66,
                  branchGap: 28,
                  showInlineTemps: true,
                  showDutyBadges: true,
                  showPinchBand: true,
                  showStreamCp: true,
                  showRemainingDuty: true,
                })
              }
            >
              Презентация
            </button>
          </div>

          <div className="space-y-2 border-t pt-2.5" style={{ borderColor: "var(--border-subtle)" }}>
            <label className="flex items-center justify-between gap-3">
              <span>Размер шрифта подписей: <b className="num">{format.fontSize} px</b></span>
              <input
                type="range"
                min={8}
                max={14}
                step={0.5}
                value={format.fontSize}
                onChange={(e) => patch({ fontSize: Number(e.target.value) })}
                className="w-40"
              />
            </label>
            <label className="flex items-center justify-between gap-3">
              <span>Шаг между потоками: <b className="num">{format.rowStep} px</b></span>
              <input
                type="range"
                min={38}
                max={74}
                step={2}
                value={format.rowStep}
                onChange={(e) => patch({ rowStep: Number(e.target.value) })}
                className="w-40"
              />
            </label>
            <label className="flex items-center justify-between gap-3">
              <span>Зазор ветвей сплита: <b className="num">{format.branchGap} px</b></span>
              <input
                type="range"
                min={16}
                max={34}
                step={2}
                value={format.branchGap}
                onChange={(e) => patch({ branchGap: Number(e.target.value) })}
                className="w-40"
              />
            </label>
          </div>

          <div className="grid grid-cols-1 gap-1.5 border-t pt-2.5" style={{ borderColor: "var(--border-subtle)" }}>
            {[
              ["showInlineTemps", "Показывать 4 температуры на концах теплообменников"],
              ["showDutyBadges", "Показывать таблички мощности Q (кВт) на аппаратах"],
              ["showPinchBand", "Показывать вертикальные линии пинча и УТП"],
              ["showStreamCp", "Показывать m·cp и ΔH под названиями потоков"],
              ["showRemainingDuty", "Показывать остаток нагрузки справа от потоков"],
            ].map(([key, label]) => (
              <label key={key} className="flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={Boolean(format[key as keyof GridFormatSettings])}
                  onChange={(e) =>
                    patch({ [key]: e.target.checked } as Partial<GridFormatSettings>)
                  }
                />
                <span>{label}</span>
              </label>
            ))}
          </div>

          <div className="flex items-center justify-between pt-2 border-t" style={{ borderColor: "var(--border-subtle)" }}>
            <button className="cad-btn" onClick={() => onChange(DEFAULT_GRID_FORMAT)}>
              <RotateCcw size={12} /> Сброс
            </button>
            <button className="cad-btn cad-btn-primary" onClick={onClose}>
              Готово
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};

/* ============================================================================
 * MORE PLOTS — Custom X/Y Engineering Chart Builder (HINT Dialog 172 parity)
 * ========================================================================== */
type PlotSource = "streams" | "exchangers" | "dt_sweep" | "cascade";

interface ColumnDef<T> {
  key: string;
  label: string;
  get: (row: T) => number;
}

interface MorePlotsModalProps {
  analysis: WorkspaceAnalysis;
  onClose: () => void;
}

export const MorePlotsModal: React.FC<MorePlotsModalProps> = ({ analysis, onClose }) => {
  const [source, setSource] = useState<PlotSource>(
    analysis.hen_eval.exchangers.length > 0 ? "exchangers" : "streams"
  );
  const [xKey, setXKey] = useState<string>("");
  const [y1Key, setY1Key] = useState<string>("");
  const [y2Key, setY2Key] = useState<string>("none");
  const [y3Key, setY3Key] = useState<string>("none");
  const [sortByX, setSortByX] = useState(true);
  const [sweepData, setSweepData] = useState<DtMinSweepResponse | null>(null);
  const [loadingSweep, setLoadingSweep] = useState(false);

  useEffect(() => {
    if (source !== "dt_sweep" || sweepData) return;
    let cancelled = false;
    setLoadingSweep(true);
    sweepDtMin(
      analysis.document.project.streams,
      2,
      50,
      25,
      analysis.document.cost_model,
      analysis.document.settings
    )
      .then((res) => {
        if (!cancelled) setSweepData(res);
      })
      .catch(() => {})
      .finally(() => {
        if (!cancelled) setLoadingSweep(false);
      });
    return () => {
      cancelled = true;
    };
  }, [source, sweepData, analysis.document]);

  const dataset = useMemo((): {
    title: string;
    cols: { key: string; label: string }[];
    rows: Record<string, number>[];
    defaultX: string;
    defaultY1: string;
  } => {
    const uT = analysis.document.project.temperature_scale === "Kelvin" ? "K" : "°C";
    if (source === "streams") {
      const cols: ColumnDef<(typeof analysis.document.project.streams)[number]>[] = [
        { key: "id", label: "ID потока", get: (s) => s.id },
        { key: "ts", label: `T_нач (${uT})`, get: (s) => streamTs(s) },
        { key: "tt", label: `T_кон (${uT})`, get: (s) => streamTt(s) },
        { key: "dt", label: "ΔT (K)", get: (s) => Math.abs(streamTs(s) - streamTt(s)) },
        { key: "dh", label: "|ΔH| (кВт)", get: (s) => Math.abs(streamDh(s)) },
        { key: "mcp", label: "m·cp (кВт/K)", get: (s) => streamMcp(s) ?? 0 },
        { key: "h", label: "h (кВт/м²·K)", get: (s) => s.h },
        { key: "rf", label: "r_f (м²·K/Вт)", get: (s) => s.fouling_m2k_per_w ?? 0 },
      ];
      return {
        title: "Потоки процесса",
        cols,
        rows: analysis.document.project.streams.map((row) =>
          Object.fromEntries(cols.map((c) => [c.key, c.get(row)]))
        ),
        defaultX: "ts",
        defaultY1: "dh",
      };
    }
    if (source === "exchangers") {
      const cols: ColumnDef<(typeof analysis.hen_eval.exchangers)[number]>[] = [
        { key: "id", label: "ID ТО", get: (e) => e.exchanger_id },
        { key: "duty", label: "Мощность Q (кВт)", get: (e) => e.duty },
        { key: "area", label: "Площадь A (м²)", get: (e) => e.area ?? 0 },
        { key: "lmtd", label: "LMTD (K)", get: (e) => e.dt_lm ?? 0 },
        { key: "ft", label: "F_T", get: (e) => e.ft_factor ?? 1 },
        { key: "u", label: "U (кВт/м²·K)", get: (e) => e.u_overall },
        { key: "dt_min_app", label: "min ΔT (K)", get: (e) => Math.min(e.dt_hot_end, e.dt_cold_end) },
        { key: "capex", label: "CAPEX ($)", get: (e) => e.capital_cost },
        { key: "opex", label: "OPEX ($/год)", get: (e) => e.operating_cost },
        { key: "cross", label: "Перенос через пинч (кВт)", get: (e) => e.cross_pinch_heat },
      ];
      return {
        title: "Установленные теплообменники",
        cols,
        rows: analysis.hen_eval.exchangers.map((row) =>
          Object.fromEntries(cols.map((c) => [c.key, c.get(row)]))
        ),
        defaultX: "duty",
        defaultY1: "area",
      };
    }
    if (source === "cascade") {
      const cols = [
        { key: "t_shifted", label: `T* сдвинутая (${uT})` },
        { key: "q", label: "Тепловой поток каскада (кВт)" },
      ];
      const rows: Record<string, number>[] = analysis.pinch.grand_composite_curve.map((pt) => ({
        t_shifted: pt.temperature,
        q: pt.enthalpy,
      }));
      return {
        title: "Тепловой каскад (PTA / GCC)",
        cols,
        rows,
        defaultX: "q",
        defaultY1: "t_shifted",
      };
    }
    // dt_sweep
    const pts = sweepData?.points ?? [];
    const cols: ColumnDef<(typeof pts)[number]>[] = [
      { key: "dt_min", label: "ΔT_min (K)", get: (p) => p.dt_min },
      { key: "q_hot", label: "Q_H,min (кВт)", get: (p) => p.q_hot_min },
      { key: "q_cold", label: "Q_C,min (кВт)", get: (p) => p.q_cold_min },
      { key: "area", label: "Площадь min (м²)", get: (p) => p.area_min },
      { key: "area12", label: "Площадь 1-2 (м²)", get: (p) => p.area_1_2 },
      { key: "opex", label: "OPEX ($/год)", get: (p) => p.operating_cost },
      { key: "capex", label: "CAPEX/год ($/год)", get: (p) => p.capital_cost_annual },
      { key: "tac", label: "TAC ($/год)", get: (p) => p.total_annual_cost },
      { key: "shells", label: "Число секций 1-2", get: (p) => p.shells_total },
    ];
    return {
      title: "Супертаргетинг (Свип ΔT_min)",
      cols,
      rows: pts.map((row) => Object.fromEntries(cols.map((c) => [c.key, c.get(row)]))),
      defaultX: "dt_min",
      defaultY1: "tac",
    };
  }, [source, analysis, sweepData]);

  useEffect(() => {
    setXKey(dataset.defaultX);
    setY1Key(dataset.defaultY1);
    setY2Key("none");
    setY3Key("none");
  }, [dataset.defaultX, dataset.defaultY1]);

  const activeX = xKey || dataset.defaultX;
  const activeY1 = y1Key || dataset.defaultY1;

  const series: ChartSeries[] = useMemo(() => {
    const colMap = new Map(dataset.cols.map((c) => [c.key, c.label]));
    const keys: { key: string; color: string; dashed?: boolean }[] = [
      { key: activeY1, color: "var(--accent)" },
    ];
    if (y2Key !== "none") keys.push({ key: y2Key, color: "var(--hot)" });
    if (y3Key !== "none") keys.push({ key: y3Key, color: "var(--recovery)", dashed: true });

    return keys.map(({ key, color, dashed }) => {
      const pts = dataset.rows.map((r) => ({
        x: Number(r[activeX] ?? 0),
        y: Number(r[key] ?? 0),
      }));
      if (sortByX) {
        pts.sort((a, b) => a.x - b.x);
      }
      return {
        id: key,
        name: colMap.get(key) ?? key,
        color,
        dashed,
        points: pts,
      };
    });
  }, [dataset, activeX, activeY1, y2Key, y3Key, sortByX]);

  const xLabel = dataset.cols.find((c) => c.key === activeX)?.label ?? activeX;
  const yLabel = dataset.cols.find((c) => c.key === activeY1)?.label ?? activeY1;

  const morePlotsBackdropDownRef = useRef(false);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/40 backdrop-blur-[2px] p-4 no-print"
      onMouseDown={(e) => {
        morePlotsBackdropDownRef.current = e.target === e.currentTarget;
      }}
      onClick={(e) => {
        if (e.target === e.currentTarget && morePlotsBackdropDownRef.current) onClose();
        morePlotsBackdropDownRef.current = false;
      }}
    >
      <div
        className="w-full max-w-4xl border rounded-xl shadow-2xl overflow-hidden flex flex-col max-h-[90vh]"
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
      >
        <div
          className="studio-header px-4 py-2.5 border-b flex items-center justify-between"
          style={{ borderColor: "var(--border)" }}
        >
          <span className="font-semibold text-[12.5px] flex items-center gap-1.5">
            <BarChart2 size={13} style={{ color: "var(--accent)" }} /> More Plots — Конструктор пользовательских графиков X / Y
          </span>
          <button type="button" className="cad-btn-ghost w-7 h-7 justify-center px-0" onClick={onClose}>
            <X size={14} />
          </button>
        </div>

        <div className="p-3 flex flex-col gap-3 overflow-auto">
          <div
            className="border rounded-sm p-2.5 flex flex-wrap items-center gap-2 text-[11.5px]"
            style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
          >
            <span className="font-semibold">Источник:</span>
            <select
              className="cad-input"
              value={source}
              onChange={(e) => setSource(e.target.value as PlotSource)}
            >
              <option value="streams">Потоки процесса ({analysis.document.project.streams.length})</option>
              <option value="exchangers">Установленные ТО ({analysis.hen_eval.exchangers.length})</option>
              <option value="dt_sweep">Свип ΔT_min (супертаргетинг)</option>
              <option value="cascade">Тепловой каскад (PTA / GCC)</option>
            </select>

            <span className="font-semibold">Ось X:</span>
            <select className="cad-input" value={activeX} onChange={(e) => setXKey(e.target.value)}>
              {dataset.cols.map((c) => (
                <option key={c.key} value={c.key}>{c.label}</option>
              ))}
            </select>

            <span className="font-semibold">Y1:</span>
            <select className="cad-input" value={activeY1} onChange={(e) => setY1Key(e.target.value)}>
              {dataset.cols.map((c) => (
                <option key={c.key} value={c.key}>{c.label}</option>
              ))}
            </select>

            <span>Y2:</span>
            <select className="cad-input" value={y2Key} onChange={(e) => setY2Key(e.target.value)}>
              <option value="none">— нет —</option>
              {dataset.cols.map((c) => (
                <option key={c.key} value={c.key}>{c.label}</option>
              ))}
            </select>

            <span>Y3:</span>
            <select className="cad-input" value={y3Key} onChange={(e) => setY3Key(e.target.value)}>
              <option value="none">— нет —</option>
              {dataset.cols.map((c) => (
                <option key={c.key} value={c.key}>{c.label}</option>
              ))}
            </select>

            <label className="flex items-center gap-1 cursor-pointer ml-auto">
              <input type="checkbox" checked={sortByX} onChange={(e) => setSortByX(e.target.checked)} />
              Сорт. по X
            </label>
          </div>

          {loadingSweep ? (
            <div className="p-8 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
              Расчёт свипа ΔT_min…
            </div>
          ) : dataset.rows.length === 0 ? (
            <div className="p-8 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
              Нет данных для выбранного источника (добавьте потоки или теплообменники).
            </div>
          ) : (
            <ScientificChart
              title={`${dataset.title}: ${yLabel} от ${xLabel}`}
              subtitle={`Точек: ${dataset.rows.length} · экспорт SVG и CSV доступен кнопками справа`}
              xLabel={xLabel}
              yLabel={yLabel}
              height={360}
              exportFileName={`more_plots_${source}`}
              series={series}
            />
          )}
        </div>
      </div>
    </div>
  );
};
