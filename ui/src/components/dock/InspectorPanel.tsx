import React, { useEffect, useState } from "react";
import {
  Calculator,
  ChevronDown,
  ChevronRight,
  DollarSign,
  GitFork,
  Pencil,
  Plus,
  Sigma,
  SlidersHorizontal,
  Sparkles,
  Trash2,
  Wrench,
} from "lucide-react";
import { evaluateEnthalpyFormula } from "../../api/tauriBridge";
import {
  formatIssueCode,
  streamDh,
  streamKind,
  streamMcp,
  streamTs,
  streamTt,
  type AnnualizationMode,
  type FormulaMode,
  type HeatExchanger,
  type Stream,
  type WorkspaceAnalysis,
  type WorkspaceDocument,
} from "../../types/hint";
import { ScientificChart } from "../charts/ScientificChart";
import type { SelectedEntity } from "../grid/GridDiagramCanvas";

interface InspectorPanelProps {
  analysis: WorkspaceAnalysis;
  selected: SelectedEntity;
  onUpdateDocument: (updater: (doc: WorkspaceDocument) => WorkspaceDocument) => void;
  onUpdateExchanger: (hx: HeatExchanger) => Promise<void>;
  onRemoveExchanger: (id: number) => Promise<void>;
  onOpenHtcWizard: (streamId: number) => void;
  onOpenCostWizard: (targetStreamId: number | null) => void;
  onOpenThermalVerify: (exchangerId: number) => void;
  onOpenExchangerSpec: (exchangerId: number) => void;
  onOpenSplitModal: (streamId: number) => void;
  onOpenStreamEditor: (streamId: number | null, initialIsHot?: boolean) => void;
  onAskAi?: (prompt: string) => void;
}

const BlurNumInput: React.FC<{
  value: number | null;
  digits?: number;
  disabled?: boolean;
  placeholder?: string;
  onCommit: (next: number) => void;
}> = ({ value, digits = 3, disabled = false, placeholder, onCommit }) => {
  const formatted = value !== null && Number.isFinite(value) ? Number(value.toFixed(digits)).toString() : "";
  const [draft, setDraft] = useState(formatted);
  useEffect(() => setDraft(formatted), [formatted]);
  const commit = () => {
    const n = Number(draft.trim().replace(",", "."));
    if (Number.isFinite(n) && (value === null || Math.abs(n - value) > 1e-7)) {
      onCommit(n);
    } else {
      setDraft(formatted);
    }
  };
  return (
    <input
      type="text"
      inputMode="decimal"
      disabled={disabled}
      placeholder={placeholder}
      className="cad-input w-full num"
      value={draft}
      onFocus={(e) => e.currentTarget.select()}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          commit();
          (e.target as HTMLInputElement).blur();
        } else if (e.key === "Escape") {
          setDraft(formatted);
          (e.target as HTMLInputElement).blur();
        }
      }}
    />
  );
};

export const InspectorPanel: React.FC<InspectorPanelProps> = ({
  analysis,
  selected,
  onUpdateDocument,
  onUpdateExchanger,
  onRemoveExchanger,
  onOpenHtcWizard,
  onOpenCostWizard,
  onOpenThermalVerify,
  onOpenExchangerSpec,
  onOpenSplitModal,
  onOpenStreamEditor,
  onAskAi,
}) => {
  const { document: doc, hen_eval, pinch, exchanger_profiles } = analysis;
  const uT = doc.project.temperature_scale === "Kelvin" ? "K" : "°C";
  const tpHot = pinch.pinch_temperatures_shifted[0] !== undefined
    ? pinch.pinch_temperatures_shifted[0] + pinch.dt_min / 2
    : null;
  const tpCold = pinch.pinch_temperatures_shifted[0] !== undefined
    ? pinch.pinch_temperatures_shifted[0] - pinch.dt_min / 2
    : null;

  const [showFormulaBox, setShowFormulaBox] = useState(false);
  const [formulaMode, setFormulaMode] = useState<FormulaMode>("EnthalpyOfTemp");
  const [formulaText, setFormulaText] = useState("");
  const [formulaSegments, setFormulaSegments] = useState(8);
  const [formulaError, setFormulaError] = useState<string | null>(null);
  const [openEcon, setOpenEcon] = useState(true);
  const [openShells, setOpenShells] = useState(false);

  const selectedStreamId = selected.kind === "stream" ? selected.id : null;
  useEffect(() => {
    setFormulaError(null);
    if (selectedStreamId !== null) {
      const st = doc.project.streams.find((x) => x.id === selectedStreamId);
      setFormulaText(st?.enthalpy_formula ?? "");
    }
  }, [selectedStreamId]);

  const updateStream = (id: number, fn: (s: Stream) => Stream) => {
    onUpdateDocument((d) => ({
      ...d,
      project: {
        ...d.project,
        streams: d.project.streams.map((s) => (s.id === id ? fn(s) : s)),
      },
    }));
  };

  /* -------------------- EXCHANGER INSPECTOR (WITH T-Q PROFILE!) -------------------- */
  if (selected.kind === "exchanger") {
    const hx = doc.exchangers.find((e) => e.id === selected.id);
    const res = hen_eval.exchangers.find((r) => r.exchanger_id === selected.id);
    const profile = exchanger_profiles[String(selected.id)] ?? [];
    if (!hx || !res) return null;

    return (
      <div
        className="flex flex-col h-full overflow-hidden"
        style={{ background: "var(--bg-panel)" }}
      >
        <div
          className="px-3 py-2 border-b font-semibold text-[11px] uppercase tracking-wider flex items-center justify-between shrink-0"
          style={{ borderColor: "var(--border-subtle)", color: "var(--text-muted)" }}
        >
          <span>Теплообменник E{hx.id}</span>
          <button
            className="cad-btn-ghost w-6 h-6 justify-center px-0"
            style={{ color: "var(--danger)" }}
            onClick={() => onRemoveExchanger(hx.id)}
            title="Удалить теплообменник"
          >
            <Trash2 size={12} />
          </button>
        </div>

        <div className="flex-1 overflow-auto p-2.5 space-y-2.5 text-[11.5px]">
          <div className="space-y-1.5">
            <label className="block">
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>Название</span>
              <input
                className="cad-input w-full"
                value={hx.name}
                onChange={(e) => onUpdateExchanger({ ...hx, name: e.target.value })}
              />
            </label>
            <div className="grid grid-cols-2 gap-1.5">
              <label>
                <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>Нагрузка Q (кВт)</span>
                <input
                  type="number"
                  className="cad-input w-full num"
                  value={Number(hx.duty.toFixed(2))}
                  onChange={(e) =>
                    onUpdateExchanger({
                      ...hx,
                      duty: Math.max(0.01, Number(e.target.value) || 1),
                      spec:
                        hx.spec?.mode === "UserEnthalpy"
                          ? { ...hx.spec, user_duty: Math.max(0.01, Number(e.target.value) || 1) }
                          : null,
                    })
                  }
                />
              </label>
              <label>
                <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>Корпуса 1–2</span>
                <input
                  type="number"
                  min={0}
                  max={12}
                  className="cad-input w-full num"
                  value={hx.shells}
                  onChange={(e) => onUpdateExchanger({ ...hx, shells: Math.max(0, Number(e.target.value) || 0) })}
                />
              </label>
            </div>
            <div className="flex items-center justify-between text-[10.5px] px-1.5 py-1 rounded-xs border" style={{ background: "var(--bg-paper)", borderColor: "var(--border-subtle)" }}>
              <span style={{ color: "var(--text-muted)" }}>Режим спецификации:</span>
              <span className="font-semibold" style={{ color: hx.spec ? "var(--accent)" : "var(--text-secondary)" }}>
                {hx.spec?.mode === "UserEnthalpy"
                  ? "Задана Q"
                  : hx.spec?.mode === "UserTemperatures"
                  ? "3 температуры"
                  : hx.spec?.mode === "ExhaustCold"
                  ? "Tick-Off Хол."
                  : hx.spec?.mode === "ExhaustHot"
                  ? "Tick-Off Гор."
                  : "Фиксированный"}
              </span>
            </div>
            <button
              className="cad-btn cad-btn-primary w-full justify-center py-1.5"
              onClick={() => onOpenExchangerSpec(hx.id)}
            >
              <SlidersHorizontal size={12} /> Спецификация ТО (режимы и температуры)…
            </button>
          </div>

          {/* Computed KPI table */}
          <div
            className="border rounded-xs p-2 space-y-1 num text-[11px]"
            style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
          >
            <div className="flex justify-between">
              <span style={{ color: "var(--text-muted)" }}>Гор. T_in → T_out:</span>
              <span style={{ color: "var(--hot)" }}>
                {hx.t_hot_in.toFixed(1)} → {hx.t_hot_out.toFixed(1)} {uT}
              </span>
            </div>
            <div className="flex justify-between">
              <span style={{ color: "var(--text-muted)" }}>Хол. T_in → T_out:</span>
              <span style={{ color: "var(--cold)" }}>
                {hx.t_cold_in.toFixed(1)} → {hx.t_cold_out.toFixed(1)} {uT}
              </span>
            </div>
            <div className="flex justify-between">
              <span style={{ color: "var(--text-muted)" }}>ΔT_гор / ΔT_хол:</span>
              <span>
                {res.dt_hot_end.toFixed(2)} / {res.dt_cold_end.toFixed(2)} K
              </span>
            </div>
            <div className="flex justify-between">
              <span style={{ color: "var(--text-muted)" }}>ΔT_LM · F_T:</span>
              <span>
                {res.dt_lm !== null ? `${res.dt_lm.toFixed(2)} K` : "—"} ·{" "}
                {res.ft_factor !== null ? res.ft_factor.toFixed(3) : "—"}
              </span>
            </div>
            <div className="flex justify-between">
              <span style={{ color: "var(--text-muted)" }}>U (кВт/м²К):</span>
              <span>{res.u_overall.toFixed(3)}</span>
            </div>
            <div className="flex justify-between font-bold">
              <span>Площадь A:</span>
              <span style={{ color: "var(--accent)" }}>
                {res.area !== null ? `${res.area.toFixed(2)} м²` : "—"}
              </span>
            </div>
            <div className="flex justify-between font-bold">
              <span>CAPEX / OPEX:</span>
              <span>
                {res.capital_cost.toFixed(0)} $ / {res.operating_cost.toFixed(0)} $/г
              </span>
            </div>
          </div>

          {/* Individual Exchanger T-Q Profile with Shaded Pinch Band (Kemper + HINT Dialog 273) */}
          {profile.length >= 2 && (
            <ScientificChart
              title={`Профиль T–Q аппарата E${hx.id}`}
              xLabel="Тепловая нагрузка Q (кВт)"
              yLabel={`T (${uT})`}
              height={185}
              compact
              exportFileName={`hx_E${hx.id}_tq_profile`}
              bands={
                tpHot !== null && tpCold !== null
                  ? [{ axis: "y", from: tpCold, to: tpHot, fill: "var(--pinch-soft)", label: "Зона пинча" }]
                  : []
              }
              series={[
                { id: "h", name: "Горячий", color: "var(--hot)", points: profile.map((p) => ({ x: p.q_kw, y: p.t_hot })) },
                { id: "c", name: "Холодный", color: "var(--cold)", points: profile.map((p) => ({ x: p.q_kw, y: p.t_cold })) },
              ]}
            />
          )}

          <button
            className="cad-btn cad-btn-primary w-full justify-center py-1.5"
            onClick={() => onOpenThermalVerify(hx.id)}
          >
            <Calculator size={12} /> Поверочный расчёт (стенка + загрязнения)
          </button>

          {/* Diagnostics for this HX */}
          {res.issues.length > 0 && (
            <div className="space-y-1">
              {res.issues.map((iss, idx) => (
                <div
                  key={idx}
                  className="p-1.5 rounded-xs border text-[10.5px] flex items-start justify-between gap-1.5"
                  style={{
                    background: iss.severity === "Error" ? "var(--hot-soft)" : "var(--pinch-soft)",
                    borderColor: iss.severity === "Error" ? "var(--danger)" : "var(--pinch)",
                    color: iss.severity === "Error" ? "var(--danger)" : "var(--pinch)",
                  }}
                >
                  <div>
                    <b title={iss.code}>{formatIssueCode(iss.code)}:</b> {iss.message}
                  </div>
                  {onAskAi && (
                    <button
                      type="button"
                      className="cad-btn px-1.5 py-0.5 text-[9.5px] shrink-0"
                      onClick={() =>
                        onAskAi(
                          `Объясни причину диагностического сообщения для ТО «${hx.name}» (${formatIssueCode(iss.code)}: ${iss.message}) и предложи оптимальный способ его устранить.`
                        )
                      }
                      title="Разобрать и исправить с Hitori AI"
                    >
                      <Sparkles size={10} /> ИИ
                    </button>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    );
  }

  /* -------------------- STREAM INSPECTOR -------------------- */
  if (selected.kind === "stream") {
    const s = doc.project.streams.find((x) => x.id === selected.id);
    if (!s) return null;
    const isHot = streamKind(s) === "Hot";
    const ts = streamTs(s);
    const tt = streamTt(s);
    const dh = streamDh(s);
    const mcp = streamMcp(s);
    const sp = doc.splits.find((x) => x.stream_id === s.id);
    const status = hen_eval.streams.find((x) => x.stream_id === s.id);

    const setLinearField = (newTs: number, newTt: number, newDh: number) => {
      updateStream(s.id, (cur) => ({
        ...cur,
        is_phase_change: Math.abs(newTs - newTt) < 1e-9,
        points: [
          { temperature: newTs, enthalpy: 0 },
          { temperature: newTt, enthalpy: newDh },
        ],
      }));
    };

    return (
      <div
        className="flex flex-col h-full overflow-hidden"
        style={{ background: "var(--bg-panel)" }}
      >
        <div
          className="px-3 py-2 border-b font-semibold text-[11px] uppercase tracking-wider flex items-center justify-between shrink-0"
          style={{ borderColor: "var(--border-subtle)", color: "var(--text-muted)" }}
        >
          <span className="flex items-center gap-1.5">
            <span
              className="w-2 h-2 rounded-full"
              style={{ background: isHot ? "var(--hot)" : "var(--cold)" }}
            />
            Поток {isHot ? "H" : "C"}
            {s.id} ({isHot ? "Горячий" : "Холодный"})
          </span>
          <span className="num text-[10.5px]" style={{ color: status?.is_complete ? "var(--recovery)" : "var(--pinch)" }}>
            ост. {(status?.remaining_duty ?? Math.abs(dh)).toFixed(1)} кВт
          </span>
        </div>

        <div className="flex-1 overflow-auto p-2.5 space-y-2.5 text-[11.5px]">
          <button
            className="cad-btn cad-btn-primary w-full justify-center py-1"
            onClick={() => onOpenStreamEditor(s.id)}
          >
            <Pencil size={12} /> Открыть мастер потока…
          </button>

          <label className="block">
            <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>Описание потока</span>
            <input
              className="cad-input w-full"
              value={s.name}
              onChange={(e) => updateStream(s.id, (cur) => ({ ...cur, name: e.target.value }))}
            />
          </label>

          {s.points.length === 2 ? (
            <div className="grid grid-cols-2 gap-1.5">
              <label>
                <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>T_нач ({uT})</span>
                <BlurNumInput
                  value={ts}
                  digits={2}
                  onCommit={(newTs) => {
                    const phase = Math.abs(newTs - tt) < 1e-9;
                    const newDh = phase || mcp === null ? dh : mcp * (tt - newTs);
                    setLinearField(newTs, tt, newDh);
                  }}
                />
              </label>
              <label>
                <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>T_кон ({uT})</span>
                <BlurNumInput
                  value={tt}
                  digits={2}
                  onCommit={(newTt) => {
                    const phase = Math.abs(ts - newTt) < 1e-9;
                    const newDh = phase || mcp === null ? dh : mcp * (newTt - ts);
                    setLinearField(ts, newTt, newDh);
                  }}
                />
              </label>
              <label>
                <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>ΔH (кВт, −гор/+хол)</span>
                <BlurNumInput
                  value={dh}
                  digits={3}
                  onCommit={(newDh) => setLinearField(ts, tt, newDh)}
                />
              </label>
              <label>
                <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>m·cp (кВт/К)</span>
                <BlurNumInput
                  value={mcp}
                  digits={4}
                  disabled={s.is_phase_change}
                  placeholder="∞ (фаз.)"
                  onCommit={(newCp) => {
                    const cpPos = Math.max(1e-6, Math.abs(newCp));
                    setLinearField(ts, tt, cpPos * (tt - ts));
                  }}
                />
              </label>
            </div>
          ) : null}

          {/* Piecewise Non-Linear (T, H) table editor */}
          <div
            className="border rounded-xs p-2 space-y-1.5"
            style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
          >
            <div className="flex items-center justify-between gap-1">
              <span className="font-semibold text-[11px]">
                Кривая T–H ({s.points.length > 2 ? "Нелинейная" : "Линейная"}, {s.points.length} т.)
              </span>
              <div className="flex items-center gap-1">
                <button
                  className={`cad-btn ${showFormulaBox ? "cad-btn-active" : ""}`}
                  title="Задать кривую формулой H = f(T) или T = f(H)"
                  onClick={() => setShowFormulaBox((v) => !v)}
                >
                  <Sigma size={11} /> f(T)
                </button>
                <button
                  className="cad-btn"
                  onClick={() =>
                    updateStream(s.id, (cur) => {
                      const last = cur.points[cur.points.length - 1];
                      const prev = cur.points[cur.points.length - 2] ?? last;
                      const mid = {
                        temperature: Number(((prev.temperature + last.temperature) / 2).toFixed(2)),
                        enthalpy: Number(((prev.enthalpy + last.enthalpy) / 2).toFixed(2)),
                      };
                      const pts = [...cur.points];
                      pts.splice(pts.length - 1, 0, mid);
                      return { ...cur, is_phase_change: false, points: pts };
                    })
                  }
                >
                  <Plus size={11} /> Излом
                </button>
              </div>
            </div>
            {showFormulaBox && (
              <div
                className="border rounded-xs p-2 space-y-1.5"
                style={{ background: "var(--bg-panel)", borderColor: "var(--border)" }}
              >
                <div className="grid grid-cols-2 gap-1">
                  <select
                    className="cad-input text-[10.5px]"
                    value={formulaMode}
                    onChange={(e) => setFormulaMode(e.target.value as FormulaMode)}
                  >
                    <option value="EnthalpyOfTemp">H = f(T)</option>
                    <option value="TempOfEnthalpy">T = f(H)</option>
                  </select>
                  <label className="flex items-center gap-1 text-[10px]" style={{ color: "var(--text-muted)" }}>
                    <span>Сегм.:</span>
                    <input
                      type="number"
                      min={1}
                      max={200}
                      className="cad-input w-full num"
                      value={formulaSegments}
                      onChange={(e) => setFormulaSegments(Math.max(1, Math.min(200, Number(e.target.value) || 8)))}
                    />
                  </label>
                </div>
                <input
                  className="cad-input w-full num text-[11px]"
                  placeholder={formulaMode === "EnthalpyOfTemp" ? "напр.: 2.5*T + 0.004*T^2" : "напр.: 150 + 0.25*H"}
                  value={formulaText}
                  onChange={(e) => setFormulaText(e.target.value)}
                />
                {formulaError && (
                  <div className="text-[10px]" style={{ color: "var(--hot)" }}>
                    {formulaError}
                  </div>
                )}
                <button
                  className="cad-btn cad-btn-primary w-full justify-center"
                  onClick={async () => {
                    try {
                      setFormulaError(null);
                      const pts = await evaluateEnthalpyFormula(
                        formulaText,
                        formulaMode,
                        ts,
                        tt,
                        Math.abs(dh),
                        formulaSegments,
                        isHot ? "Hot" : "Cold"
                      );
                      updateStream(s.id, (cur) => ({
                        ...cur,
                        is_phase_change: false,
                        points: pts,
                        enthalpy_formula: formulaText.trim(),
                      }));
                    } catch (err) {
                      setFormulaError(String(err));
                    }
                  }}
                >
                  Построить кривую по формуле
                </button>
              </div>
            )}
            {s.points.length > 2 && (
              <div className="space-y-1 max-h-36 overflow-auto">
                {s.points.map((pt, pi) => (
                  <div key={pi} className="flex items-center gap-1">
                    <input
                      type="number"
                      className="cad-input w-20 num"
                      value={pt.temperature}
                      onChange={(e) =>
                        updateStream(s.id, (cur) => ({
                          ...cur,
                          points: cur.points.map((x, xi) =>
                            xi === pi ? { ...x, temperature: Number(e.target.value) } : x
                          ),
                        }))
                      }
                    />
                    <input
                      type="number"
                      className="cad-input flex-1 num"
                      value={pt.enthalpy}
                      onChange={(e) =>
                        updateStream(s.id, (cur) => ({
                          ...cur,
                          points: cur.points.map((x, xi) =>
                            xi === pi ? { ...x, enthalpy: Number(e.target.value) } : x
                          ),
                        }))
                      }
                    />
                    {s.points.length > 2 && pi > 0 && pi < s.points.length - 1 && (
                      <button
                        className="cad-btn"
                        onClick={() =>
                          updateStream(s.id, (cur) => ({
                            ...cur,
                            points: cur.points.filter((_, xi) => xi !== pi),
                          }))
                        }
                      >
                        <Trash2 size={10} />
                      </button>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* Heat transfer & stream-specific ΔT_i & fouling */}
          <div className="grid grid-cols-2 gap-1.5">
            <label>
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>h (кВт/м²К)</span>
              <input
                type="number"
                step="0.1"
                className="cad-input w-full num"
                value={Number(s.h.toFixed(4))}
                onChange={(e) => updateStream(s.id, (cur) => ({ ...cur, h: Math.max(0.01, Number(e.target.value) || 1) }))}
              />
            </label>
            <label>
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>Загрязн. r_f (м²К/Вт)</span>
              <input
                type="number"
                step="0.0001"
                className="cad-input w-full num"
                value={s.fouling_m2k_per_w ?? 0}
                onChange={(e) =>
                  updateStream(s.id, (cur) => ({ ...cur, fouling_m2k_per_w: Math.max(0, Number(e.target.value) || 0) }))
                }
              />
            </label>
            <label className="col-span-2">
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                Индив. вклад ΔT_i (K, пусто = ΔT_min/2)
              </span>
              <input
                type="number"
                step="0.5"
                className="cad-input w-full num"
                placeholder={`${(doc.project.dt_min / 2).toFixed(1)} (глобальный)`}
                value={s.dt_shift ?? ""}
                onChange={(e) =>
                  updateStream(s.id, (cur) => ({
                    ...cur,
                    dt_shift: e.target.value === "" ? null : Number(e.target.value),
                  }))
                }
              />
            </label>
          </div>

          <div className="flex flex-col gap-1.5">
            <button className="cad-btn justify-center" onClick={() => onOpenHtcWizard(s.id)}>
              <Wrench size={12} /> Мастер оценки h (10 корреляций HINT)
            </button>
            <button className="cad-btn justify-center" onClick={() => onOpenCostWizard(s.id)}>
              <DollarSign size={12} /> Мастер стоимости (a={s.cost.a.toFixed(0)}, b={s.cost.b.toFixed(0)}, c={s.cost.c})
            </button>
            <button
              className="cad-btn justify-center"
              onClick={() => onOpenSplitModal(s.id)}
            >
              <GitFork size={12} />{" "}
              {sp
                ? `Настроить сплит (${sp.fractions.length} ветв.${sp.t_mix !== undefined && sp.t_mix !== null ? `, T_mix=${sp.t_mix.toFixed(1)}` : ""})…`
                : "Расщепить поток (HINT Dialog 151/152)…"}
            </button>
          </div>
        </div>
      </div>
    );
  }

  /* -------------------- UTILITY INSPECTOR -------------------- */
  if (selected.kind === "utility") {
    const u = doc.utilities.find((x) => x.id === selected.id);
    if (!u) return null;
    const updU = (patch: Partial<typeof u>) => {
      onUpdateDocument((d) => ({
        ...d,
        utilities: d.utilities.map((x) => (x.id === u.id ? { ...x, ...patch } : x)),
      }));
    };
    return (
      <div
        className="flex flex-col h-full overflow-hidden"
        style={{ background: "var(--bg-panel)" }}
      >
        <div
          className="px-3 py-2 border-b font-semibold text-[11px] uppercase tracking-wider shrink-0"
          style={{ borderColor: "var(--border-subtle)", color: "var(--text-muted)" }}
        >
          Утилита U{u.id} ({u.kind === "Hot" ? "Горячая" : "Холодная"})
        </div>
        <div className="p-2.5 space-y-2 text-[11.5px] overflow-auto">
          <label className="block">
            <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>Название</span>
            <input className="cad-input w-full" value={u.name} onChange={(e) => updU({ name: e.target.value })} />
          </label>
          <div className="grid grid-cols-2 gap-1.5">
            <label>
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>T_нач ({uT})</span>
              <input type="number" className="cad-input w-full num" value={u.t_supply} onChange={(e) => updU({ t_supply: Number(e.target.value) })} />
            </label>
            <label>
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>T_кон ({uT})</span>
              <input type="number" className="cad-input w-full num" value={u.t_target} onChange={(e) => updU({ t_target: Number(e.target.value) })} />
            </label>
            <label>
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>h (кВт/м²К)</span>
              <input type="number" step="0.1" className="cad-input w-full num" value={u.h} onChange={(e) => updU({ h: Math.max(0.01, Number(e.target.value) || 1) })} />
            </label>
            <label>
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>Цена ($/кВт·год)</span>
              <input type="number" className="cad-input w-full num" value={u.unit_cost} onChange={(e) => updU({ unit_cost: Number(e.target.value) })} />
            </label>
          </div>
        </div>
      </div>
    );
  }

  /* -------------------- DEFAULT: PROJECT SUMMARY & COLLAPSIBLE SETTINGS -------------------- */
  return (
    <div
      className="flex flex-col h-full overflow-hidden"
      style={{ background: "var(--bg-panel)" }}
    >
      <div
        className="px-3 py-2 border-b font-semibold text-[11px] uppercase tracking-wider shrink-0"
        style={{ borderColor: "var(--border-subtle)", color: "var(--text-muted)" }}
      >
        Сводка и параметры проекта
      </div>
      <div className="flex-1 overflow-auto p-3 space-y-2.5 text-[11.5px]">
        {/* Project Overview + AI Action Card */}
        <div
          className="border rounded-xl p-3 space-y-2"
          style={{ background: "var(--bg-paper)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between gap-2">
            <span className="font-semibold text-[12px] truncate" style={{ color: "var(--text-main)" }}>
              {doc.title || "Новый проект"}
            </span>
            <span
              className="num text-[10px] px-1.5 py-0.5 rounded-full shrink-0"
              style={{ background: "var(--accent-soft)", color: "var(--accent)" }}
            >
              ΔTmin {doc.project.dt_min} K
            </span>
          </div>
          <div className="grid grid-cols-3 gap-1.5 text-center">
            <div className="rounded-lg py-1.5 px-1" style={{ background: "var(--bg-panel)" }}>
              <div className="text-[10px]" style={{ color: "var(--text-muted)" }}>Потоки</div>
              <div className="num font-semibold text-[12px]">{doc.project.streams.length}</div>
            </div>
            <div className="rounded-lg py-1.5 px-1" style={{ background: "var(--bg-panel)" }}>
              <div className="text-[10px]" style={{ color: "var(--text-muted)" }}>Аппараты</div>
              <div className="num font-semibold text-[12px]">{doc.exchangers.length}</div>
            </div>
            <div className="rounded-lg py-1.5 px-1" style={{ background: "var(--bg-panel)" }}>
              <div className="text-[10px]" style={{ color: "var(--text-muted)" }}>Утилиты</div>
              <div className="num font-semibold text-[12px]">{doc.utilities.length}</div>
            </div>
          </div>
          {onAskAi && (
            <button
              type="button"
              className="w-full py-1.5 px-2.5 rounded-lg text-[11px] font-semibold flex items-center justify-center gap-1.5 transition-all cursor-pointer border"
              style={{
                background: "var(--bg-ai-subtle)",
                borderColor: "var(--border)",
                color: "var(--accent)",
              }}
              onClick={() =>
                onAskAi(
                  "Проанализируй текущий проект: точку пинча, цели Q_H,min / Q_C,min и предложи оптимальные шаги синтеза."
                )
              }
            >
              <Sparkles size={12} /> Разобрать проект с Hitori AI
            </button>
          )}
        </div>

        {/* Collapsible Economic Model */}
        <div
          className="border rounded-xl overflow-hidden"
          style={{ background: "var(--bg-paper)", borderColor: "var(--border-subtle)" }}
        >
          <button
            type="button"
            className="w-full px-3 py-2 flex items-center justify-between text-left hover:bg-[var(--bg-hover)] transition-colors cursor-pointer"
            onClick={() => setOpenEcon((v) => !v)}
          >
            <span className="font-semibold text-[11px] flex items-center gap-1.5">
              {openEcon ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
              Экономика (CAPEX / OPEX)
            </span>
            <span className="num text-[10px]" style={{ color: "var(--text-muted)" }}>
              Lang {doc.cost_model.lang_factor}
            </span>
          </button>
          {openEcon && (
            <div className="px-3 pb-3 pt-1 space-y-2 border-t" style={{ borderColor: "var(--border-subtle)" }}>
              <div className="grid grid-cols-3 gap-1.5">
                <label>
                  <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>a ($)</span>
                  <input
                    type="number"
                    className="cad-input w-full num"
                    value={doc.cost_model.exchanger_cost.a}
                    onChange={(e) =>
                      onUpdateDocument((d) => ({
                        ...d,
                        cost_model: {
                          ...d.cost_model,
                          exchanger_cost: { ...d.cost_model.exchanger_cost, a: Number(e.target.value) },
                        },
                      }))
                    }
                  />
                </label>
                <label>
                  <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>b</span>
                  <input
                    type="number"
                    className="cad-input w-full num"
                    value={doc.cost_model.exchanger_cost.b}
                    onChange={(e) =>
                      onUpdateDocument((d) => ({
                        ...d,
                        cost_model: {
                          ...d.cost_model,
                          exchanger_cost: { ...d.cost_model.exchanger_cost, b: Number(e.target.value) },
                        },
                      }))
                    }
                  />
                </label>
                <label>
                  <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>c</span>
                  <input
                    type="number"
                    step="0.05"
                    className="cad-input w-full num"
                    value={doc.cost_model.exchanger_cost.c}
                    onChange={(e) =>
                      onUpdateDocument((d) => ({
                        ...d,
                        cost_model: {
                          ...d.cost_model,
                          exchanger_cost: { ...d.cost_model.exchanger_cost, c: Number(e.target.value) },
                        },
                      }))
                    }
                  />
                </label>
              </div>
              <div className="grid grid-cols-3 gap-1.5">
                <label>
                  <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>Ставка %</span>
                  <input
                    type="number"
                    step="0.5"
                    className="cad-input w-full num"
                    value={Number((doc.cost_model.interest_rate * 100).toFixed(2))}
                    onChange={(e) =>
                      onUpdateDocument((d) => ({
                        ...d,
                        cost_model: { ...d.cost_model, interest_rate: Number(e.target.value) / 100 },
                      }))
                    }
                  />
                </label>
                <label>
                  <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>Срок (лет)</span>
                  <input
                    type="number"
                    step="0.5"
                    className="cad-input w-full num"
                    value={doc.cost_model.lifetime_years}
                    onChange={(e) =>
                      onUpdateDocument((d) => ({
                        ...d,
                        cost_model: { ...d.cost_model, lifetime_years: Math.max(0.5, Number(e.target.value) || 5) },
                      }))
                    }
                  />
                </label>
                <label>
                  <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>Lang F.</span>
                  <input
                    type="number"
                    step="0.05"
                    className="cad-input w-full num"
                    value={doc.cost_model.lang_factor}
                    onChange={(e) =>
                      onUpdateDocument((d) => ({
                        ...d,
                        cost_model: { ...d.cost_model, lang_factor: Math.max(0.1, Number(e.target.value) || 1) },
                      }))
                    }
                  />
                </label>
              </div>
              <div className="flex items-center justify-between pt-0.5 gap-2">
                <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>Аннуитет:</span>
                <select
                  className="cad-input text-[10.5px]"
                  value={doc.settings.annualization_mode ?? "StandardCrf"}
                  onChange={(e) =>
                    onUpdateDocument((d) => ({
                      ...d,
                      settings: {
                        ...d.settings,
                        annualization_mode: e.target.value as AnnualizationMode,
                      },
                    }))
                  }
                >
                  <option value="StandardCrf">CRF Смита (стандарт)</option>
                  <option value="HintLegacy">HINT 2.2 (совместимость)</option>
                </select>
              </div>
              <button className="cad-btn w-full justify-center" onClick={() => onOpenCostWizard(null)}>
                <DollarSign size={12} /> Мастер стоимости и таблица Ланга
              </button>
            </div>
          )}
        </div>

        {/* Collapsible Ahmad–Smith 1-2 Shells & Temperature Scale */}
        <div
          className="border rounded-xl overflow-hidden"
          style={{ background: "var(--bg-paper)", borderColor: "var(--border-subtle)" }}
        >
          <button
            type="button"
            className="w-full px-3 py-2 flex items-center justify-between text-left hover:bg-[var(--bg-hover)] transition-colors cursor-pointer"
            onClick={() => setOpenShells((v) => !v)}
          >
            <span className="font-semibold text-[11px] flex items-center gap-1.5">
              {openShells ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
              Секции 1–2 (Ahmad–Smith) и шкала
            </span>
            <span className="num text-[10px]" style={{ color: "var(--text-muted)" }}>
              {uT}
            </span>
          </button>
          {openShells && (
            <div className="px-3 pb-3 pt-1.5 space-y-2 border-t" style={{ borderColor: "var(--border-subtle)" }}>
              <label className="flex items-center gap-1.5 cursor-pointer text-[11px]">
                <input
                  type="checkbox"
                  checked={doc.settings.use_1_2_shells}
                  onChange={(e) =>
                    onUpdateDocument((d) => ({
                      ...d,
                      settings: { ...d.settings, use_1_2_shells: e.target.checked },
                    }))
                  }
                />
                Учитывать кожухотрубчатые 1–2 в CAPEX
              </label>
              <label className="flex items-center gap-1.5 cursor-pointer text-[11px]">
                <input
                  type="checkbox"
                  checked={doc.settings.split_capex_above_below}
                  onChange={(e) =>
                    onUpdateDocument((d) => ({
                      ...d,
                      settings: { ...d.settings, split_capex_above_below: e.target.checked },
                    }))
                  }
                />
                Раздельный CAPEX (Выше / Ниже пинча)
              </label>
              <div className="grid grid-cols-2 gap-1.5">
                <label>
                  <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>Критерий X_P</span>
                  <input
                    type="number"
                    step="0.02"
                    min={0.5}
                    max={0.98}
                    className="cad-input w-full num"
                    value={doc.settings.x_p}
                    onChange={(e) =>
                      onUpdateDocument((d) => ({
                        ...d,
                        settings: { ...d.settings, x_p: Number(e.target.value) || 0.9 },
                      }))
                    }
                  />
                </label>
                <label>
                  <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>A_секц,max (м²)</span>
                  <input
                    type="number"
                    step="50"
                    className="cad-input w-full num"
                    value={doc.settings.max_shell_area}
                    onChange={(e) =>
                      onUpdateDocument((d) => ({
                        ...d,
                        settings: { ...d.settings, max_shell_area: Math.max(10, Number(e.target.value) || 500) },
                      }))
                    }
                  />
                </label>
              </div>
              <div className="flex items-center justify-between pt-1">
                <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>Шкала температур:</span>
                <select
                  className="cad-input"
                  value={doc.project.temperature_scale}
                  onChange={(e) =>
                    onUpdateDocument((d) => ({
                      ...d,
                      project: {
                        ...d.project,
                        temperature_scale: e.target.value as "Celsius" | "Kelvin",
                      },
                    }))
                  }
                >
                  <option value="Celsius">°C (Цельсий)</option>
                  <option value="Kelvin">K (Кельвин)</option>
                </select>
              </div>
            </div>
          )}
        </div>

        <div className="text-[11px] px-1 leading-relaxed" style={{ color: "var(--text-muted)" }}>
          Подсказка: кликните любой <b>поток</b> или <b>теплообменник</b> на схеме, чтобы увидеть его свойства и{" "}
          <b>T–Q профиль</b>.
        </div>
      </div>
    </div>
  );
};
