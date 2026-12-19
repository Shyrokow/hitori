import React, { useEffect, useState } from "react";
import {
  AlertTriangle,
  ChevronDown,
  ClipboardPaste,
  Download,
  Flame,
  Pencil,
  Pin,
  PinOff,
  Plus,
  Scissors,
  Snowflake,
  Sparkles,
  Trash2,
} from "lucide-react";
import { saveExportedText } from "../../api/tauriBridge";
import {
  defaultPhysicalProps,
  formatIssueCode,
  streamDh,
  streamKind,
  streamMcp,
  streamTs,
  streamTt,
  type HeatLoadLoop,
  type HeatLoadPath,
  type ShiftStep,
  type Stream,
  type WorkspaceAnalysis,
  type WorkspaceDocument,
} from "../../types/hint";
import type { SelectedEntity } from "../grid/GridDiagramCanvas";

export interface NetworkBaseline {
  label: string;
  pinnedAt: string;
  dtMin: number;
  numExchangers: number;
  numSplits: number;
  totalHotUtility: number;
  totalColdUtility: number;
  totalRecuperated: number;
  totalArea: number;
  totalCapex: number;
  totalOpex: number;
  totalAnnualCost: number;
  totalPinchPenalty: number;
  errorCount: number;
  warningCount: number;
}

type BottomTab = "streams" | "exchangers" | "utilities" | "diagnostics" | "rpa" | "loops" | "compare";

interface BottomDockProps {
  analysis: WorkspaceAnalysis;
  selected: SelectedEntity;
  onSelect: (e: SelectedEntity) => void;
  onUpdateDocument: (updater: (doc: WorkspaceDocument) => WorkspaceDocument) => void;
  onRemoveExchanger: (id: number) => Promise<void>;
  onOpenStreamEditor: (streamId: number | null, initialIsHot?: boolean) => void;
  onHighlightLoop: (loop: HeatLoadLoop) => void;
  onHighlightPath: (path: HeatLoadPath) => void;
  onApplyShift: (steps: ShiftStep[], deltaQ: number) => Promise<void>;
  onAskAi?: (prompt: string) => void;
  baseline?: NetworkBaseline | null;
  onPinBaseline?: () => void;
  onClearBaseline?: () => void;
  onCollapse?: () => void;
}

const InlineTextCell: React.FC<{
  value: string;
  onCommit: (next: string) => void;
  placeholder?: string;
  className?: string;
}> = ({ value, onCommit, placeholder, className = "" }) => {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const commit = () => {
    if (draft !== value) onCommit(draft);
  };
  return (
    <input
      className={`w-full bg-transparent border border-transparent hover:border-[var(--border)] focus:border-[var(--accent)] focus:bg-[var(--bg-input)] rounded-xs px-1 py-0.5 outline-none text-[11.5px] ${className}`}
      value={draft}
      placeholder={placeholder}
      onClick={(e) => e.stopPropagation()}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          commit();
          (e.target as HTMLInputElement).blur();
        } else if (e.key === "Escape") {
          setDraft(value);
          (e.target as HTMLInputElement).blur();
        }
      }}
    />
  );
};

const InlineNumCell: React.FC<{
  value: number | null;
  digits?: number;
  disabled?: boolean;
  placeholder?: string;
  onCommit: (next: number) => void;
}> = ({ value, digits = 2, disabled = false, placeholder = "—", onCommit }) => {
  const formatted = value !== null && Number.isFinite(value) ? Number(value.toFixed(digits)).toString() : "";
  const [draft, setDraft] = useState(formatted);
  useEffect(() => setDraft(formatted), [formatted]);
  const commit = () => {
    const parsed = Number(draft.trim().replace(",", "."));
    if (Number.isFinite(parsed) && (value === null || Math.abs(parsed - value) > 1e-7)) {
      onCommit(parsed);
    } else {
      setDraft(formatted);
    }
  };
  return (
    <input
      type="text"
      inputMode="decimal"
      disabled={disabled}
      className="w-full bg-transparent border border-transparent hover:border-[var(--border)] focus:border-[var(--accent)] focus:bg-[var(--bg-input)] rounded-xs px-1 py-0.5 outline-none num text-right text-[11.5px] disabled:opacity-50"
      value={draft}
      placeholder={placeholder}
      onClick={(e) => e.stopPropagation()}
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

export const BottomDock: React.FC<BottomDockProps> = ({
  analysis,
  selected,
  onSelect,
  onUpdateDocument,
  onRemoveExchanger,
  onOpenStreamEditor,
  onHighlightLoop,
  onHighlightPath,
  onApplyShift,
  onAskAi,
  baseline = null,
  onPinBaseline,
  onClearBaseline,
  onCollapse,
}) => {
  const [tab, setTab] = useState<BottomTab>("streams");
  const [pasteFeedback, setPasteFeedback] = useState<string | null>(null);
  // Fast inline-add stream row state
  const [qName, setQName] = useState("");
  const [qTs, setQTs] = useState("");
  const [qTt, setQTt] = useState("");
  const [qVal, setQVal] = useState("");
  const [qValKind, setQValKind] = useState<"cp" | "dh">("cp");
  const [qH, setQH] = useState("2.0");

  const { document: doc, hen_eval, remaining_problem: rpa, loops, paths, nam, nam_dat, utility_placement } = analysis;
  const uT = doc.project.temperature_scale === "Kelvin" ? "K" : "°C";

  const updateStreamInline = (id: number, fn: (s: Stream) => Stream) => {
    onUpdateDocument((d) => ({
      ...d,
      project: {
        ...d.project,
        streams: d.project.streams.map((s) => (s.id === id ? fn(s) : s)),
      },
    }));
  };

  const handleQuickAddRow = () => {
    const ts = Number(qTs.trim().replace(",", "."));
    const tt = Number(qTt.trim().replace(",", "."));
    const v = Number(qVal.trim().replace(",", "."));
    const h = Number(qH.trim().replace(",", "."));
    if (!Number.isFinite(ts) || !Number.isFinite(tt) || !Number.isFinite(v) || Math.abs(v) <= 1e-9) {
      return;
    }
    const isPhase = Math.abs(ts - tt) < 1e-9;
    let dhSigned: number;
    if (isPhase) {
      dhSigned = v; // negative = condensing (Hot), positive = boiling (Cold)
    } else if (qValKind === "cp") {
      dhSigned = Math.abs(v) * (tt - ts);
    } else {
      dhSigned = ts > tt ? -Math.abs(v) : Math.abs(v);
    }
    const nextId = doc.project.streams.reduce((m, s) => Math.max(m, s.id), 0) + 1;
    const isHot = dhSigned < 0;
    const newStream: Stream = {
      id: nextId,
      name: qName.trim() || (isHot ? `Горячий поток H${nextId}` : `Холодный поток C${nextId}`),
      is_phase_change: isPhase,
      h: Number.isFinite(h) && h > 0 ? h : 2.0,
      cost: doc.project.default_cost_1,
      points: [
        { temperature: ts, enthalpy: 0 },
        { temperature: tt, enthalpy: dhSigned },
      ],
      diagram_rect: { left: 0, top: 0, right: 0, bottom: 0 },
      physical_props: defaultPhysicalProps(),
    };
    onUpdateDocument((d) => ({
      ...d,
      project: { ...d.project, streams: [...d.project.streams, newStream] },
    }));
    onSelect({ kind: "stream", id: nextId });
    setQName("");
    setQTs("");
    setQTt("");
    setQVal("");
  };

  const addStream = (isHot: boolean) => {
    onUpdateDocument((d) => {
      const nextId = d.project.streams.reduce((m, s) => Math.max(m, s.id), 0) + 1;
      const newStream: Stream = {
        id: nextId,
        name: isHot ? `Горячий поток H${nextId}` : `Холодный поток C${nextId}`,
        is_phase_change: false,
        h: 2.0,
        cost: d.project.default_cost_1,
        points: isHot
          ? [{ temperature: 160, enthalpy: 0 }, { temperature: 60, enthalpy: -200 }]
          : [{ temperature: 40, enthalpy: 0 }, { temperature: 140, enthalpy: 200 }],
        diagram_rect: { left: 0, top: 0, right: 0, bottom: 0 },
        physical_props: defaultPhysicalProps(),
      };
      return {
        ...d,
        project: { ...d.project, streams: [...d.project.streams, newStream] },
      };
    });
  };

  const handlePasteExcel = async () => {
    try {
      const text = await navigator.clipboard.readText();
      if (!text.trim()) return;
      const rows = text
        .trim()
        .split(/\r?\n/)
        .map((l) => l.split(/\t|;/).map((c) => c.trim()));
      const header = rows[0]?.join(" ").toLowerCase() ?? "";
      const isCpCol = header.includes("cp") || header.includes("mcp") || header.includes("теплоёмк");
      const parsed: Stream[] = [];
      let nextId = doc.project.streams.reduce((m, s) => Math.max(m, s.id), 0) + 1;
      for (const r of rows) {
        if (r.length < 4) continue;
        // Format: Name, T_s, T_t, ΔH (or CP), [h]
        const ts = Number(r[1].replace(",", "."));
        const tt = Number(r[2].replace(",", "."));
        const rawVal = Number(r[3].replace(",", "."));
        const h = r[4] ? Number(r[4].replace(",", ".")) || 2.0 : 2.0;
        if (!Number.isFinite(ts) || !Number.isFinite(tt) || !Number.isFinite(rawVal)) continue;
        const isPhase = Math.abs(ts - tt) < 1e-9;
        const dh = isPhase
          ? rawVal
          : isCpCol
          ? Math.abs(rawVal) * (tt - ts)
          : ts > tt
          ? -Math.abs(rawVal)
          : Math.abs(rawVal);
        parsed.push({
          id: nextId++,
          name: r[0] || `Поток ${nextId - 1}`,
          is_phase_change: isPhase,
          h,
          cost: doc.project.default_cost_1,
          points: [
            { temperature: ts, enthalpy: 0 },
            { temperature: tt, enthalpy: dh },
          ],
          diagram_rect: { left: 0, top: 0, right: 0, bottom: 0 },
          physical_props: defaultPhysicalProps(),
        });
      }
      if (parsed.length > 0) {
        onUpdateDocument((d) => ({
          ...d,
          project: { ...d.project, streams: [...d.project.streams, ...parsed] },
        }));
        setPasteFeedback(`+${parsed.length} поток(ов) вставлено`);
        window.setTimeout(() => setPasteFeedback(null), 3500);
      } else {
        setPasteFeedback("Не найдено строк формата: Имя | T_s | T_t | ΔH или CP");
        window.setTimeout(() => setPasteFeedback(null), 4000);
      }
    } catch {
      setPasteFeedback("Нет доступа к буферу обмена");
      window.setTimeout(() => setPasteFeedback(null), 3000);
    }
  };

  const addUtility = (kind: "Hot" | "Cold") => {
    onUpdateDocument((d) => {
      const nextId = d.utilities.reduce((m, u) => Math.max(m, u.id), 0) + 1;
      return {
        ...d,
        utilities: [
          ...d.utilities,
          {
            id: nextId,
            name: kind === "Hot" ? `Пар уровень ${nextId}` : `Хладагент ${nextId}`,
            kind,
            t_supply: kind === "Hot" ? 180 : 15,
            t_target: kind === "Hot" ? 180 : 25,
            h: 2.0,
            unit_cost: kind === "Hot" ? 90 : 18,
            cost: d.project.default_cost_1,
          },
        ],
      };
    });
  };

  const errCount = hen_eval.issues.filter((i) => i.severity === "Error").length;
  const warnCount = hen_eval.issues.filter((i) => i.severity === "Warning").length;

  return (
    <div
      className="flex flex-col h-full border-t overflow-hidden"
      style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
    >
      {/* Single-Row Non-Wrapping Tab Bar + Context Actions */}
      <div
        className="h-[36px] flex items-center justify-between gap-2 px-2.5 border-b shrink-0"
        style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
      >
        <div className="flex items-center gap-1 overflow-x-auto no-scrollbar min-w-0 py-1">
          {(
            [
              ["streams", `Потоки (${doc.project.streams.length})`],
              ["exchangers", `ТО (${doc.exchangers.length})`],
              ["utilities", `Утилиты (${doc.utilities.length})`],
              ["diagnostics", `Диагностика (${errCount}/${warnCount})`],
              ["rpa", "RPA"],
              ["loops", `Петли / NAM (${loops.length})`],
              ["compare", baseline ? "Сравнение · База" : "Сравнение"],
            ] as [BottomTab, string][]
          ).map(([k, lbl]) => {
            const isAct = tab === k;
            const isDiagErr = k === "diagnostics" && errCount > 0;
            const isDiagWarn = k === "diagnostics" && errCount === 0 && warnCount > 0;
            return (
              <button
                key={k}
                type="button"
                onClick={() => setTab(k)}
                className="h-[26px] px-2.5 rounded-md text-[11px] font-medium transition-all cursor-pointer whitespace-nowrap shrink-0 flex items-center gap-1.5 border"
                style={{
                  background: isAct ? "var(--bg-paper)" : "transparent",
                  borderColor: isAct ? "var(--border)" : "transparent",
                  color: isDiagErr
                    ? "var(--danger)"
                    : isAct
                    ? "var(--text-main)"
                    : "var(--text-secondary)",
                  fontWeight: isAct ? 600 : 500,
                  boxShadow: isAct ? "0 1px 2px rgba(15,23,42,0.06)" : "none",
                }}
              >
                {isDiagErr && (
                  <span className="w-1.5 h-1.5 rounded-full shrink-0" style={{ background: "var(--danger)" }} />
                )}
                {isDiagWarn && (
                  <span className="w-1.5 h-1.5 rounded-full shrink-0" style={{ background: "var(--pinch)" }} />
                )}
                <span>{lbl}</span>
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-1 shrink-0">
          {tab === "streams" && (
            <>
              {pasteFeedback && (
                <span className="text-[10.5px] font-semibold mr-1 whitespace-nowrap" style={{ color: "var(--accent)" }}>
                  {pasteFeedback}
                </span>
              )}
              <button
                type="button"
                className="cad-btn cad-btn-primary h-[25px] px-2 text-[11px]"
                onClick={() => onOpenStreamEditor(null, true)}
                title="Открыть мастер добавления потока (m·cp, Q, фазовый переход, формула H(T))"
              >
                <Plus size={11} /> Поток
              </button>
              <button
                type="button"
                className="cad-btn h-[25px] px-2 text-[11px]"
                onClick={() => addStream(true)}
                style={{ color: "var(--hot)" }}
                title="Быстро добавить горячий поток"
              >
                + Гор
              </button>
              <button
                type="button"
                className="cad-btn h-[25px] px-2 text-[11px]"
                onClick={() => addStream(false)}
                style={{ color: "var(--cold)" }}
                title="Быстро добавить холодный поток"
              >
                + Хол
              </button>
              <button
                type="button"
                className="cad-btn h-[25px] px-2 text-[11px]"
                onClick={handlePasteExcel}
                title="Вставить строки из Excel (колонки: Имя | T_s | T_t | ΔH или m·cp | h)"
              >
                <ClipboardPaste size={11} /> Из Excel
              </button>
            </>
          )}
          {tab === "utilities" && (
            <>
              <button
                type="button"
                className="cad-btn h-[25px] px-2 text-[11px]"
                onClick={() => addUtility("Hot")}
                style={{ color: "var(--hot)" }}
              >
                <Flame size={11} /> + Горячая
              </button>
              <button
                type="button"
                className="cad-btn h-[25px] px-2 text-[11px]"
                onClick={() => addUtility("Cold")}
                style={{ color: "var(--cold)" }}
              >
                <Snowflake size={11} /> + Холодная
              </button>
            </>
          )}
          {tab === "loops" && (
            <button
              type="button"
              className="cad-btn h-[25px] px-2 text-[11px]"
              onClick={() => saveExportedText("nam_matrix.dat", "NAM Matrix (.dat)", "dat", nam_dat)}
            >
              <Download size={11} /> Экспорт NAM (.dat)
            </button>
          )}
          {onCollapse && (
            <button
              type="button"
              className="cad-btn-ghost w-6 h-6 justify-center px-0 ml-0.5"
              onClick={onCollapse}
              title="Свернуть нижнюю панель таблиц"
            >
              <ChevronDown size={14} />
            </button>
          )}
        </div>
      </div>

      {/* Tab Body */}
      <div className="flex-1 overflow-auto">
        {tab === "streams" && (
          <table className="cad-table">
            <thead>
              <tr>
                <th>№</th>
                <th>Название потока</th>
                <th>Тип</th>
                <th className="text-right">T_s ({uT})</th>
                <th className="text-right">T_t ({uT})</th>
                <th className="text-right">ΔH (кВт)</th>
                <th className="text-right">m·cp</th>
                <th className="text-right">h (кВт/м²К)</th>
                <th className="text-right">Непокрыто (кВт)</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {doc.project.streams.map((s) => {
                const isHot = streamKind(s) === "Hot";
                const isSel = selected.kind === "stream" && selected.id === s.id;
                const st = hen_eval.streams.find((x) => x.stream_id === s.id);
                const ts = streamTs(s);
                const tt = streamTt(s);
                const dh = streamDh(s);
                const mcp = streamMcp(s);
                const isLinear2 = s.points.length === 2;
                return (
                  <tr
                    key={s.id}
                    className={`cursor-pointer ${isSel ? "selected" : ""}`}
                    onClick={() => onSelect({ kind: "stream", id: s.id })}
                    onDoubleClick={() => onOpenStreamEditor(s.id)}
                  >
                    <td className="num font-bold" style={{ color: isHot ? "var(--hot)" : "var(--cold)" }}>
                      {isHot ? "H" : "C"}
                      {s.id}
                    </td>
                    <td className="min-w-[150px] max-w-[240px]">
                      <InlineTextCell
                        value={s.name}
                        placeholder="Название потока"
                        onCommit={(next) => updateStreamInline(s.id, (cur) => ({ ...cur, name: next }))}
                      />
                    </td>
                    <td style={{ color: isHot ? "var(--hot)" : "var(--cold)" }}>
                      {isHot ? "Гор." : "Хол."}
                      {s.is_phase_change ? " (фаз.)" : s.points.length > 2 ? ` (${s.points.length} т.)` : ""}
                    </td>
                    <td className="w-[78px]">
                      <InlineNumCell
                        value={ts}
                        disabled={!isLinear2}
                        onCommit={(newTs) =>
                          updateStreamInline(s.id, (cur) => {
                            const phase = Math.abs(newTs - tt) < 1e-9;
                            const newDh =
                              phase || mcp === null
                                ? dh
                                : mcp * (tt - newTs);
                            return {
                              ...cur,
                              is_phase_change: phase,
                              points: [
                                { temperature: newTs, enthalpy: 0 },
                                { temperature: tt, enthalpy: newDh },
                              ],
                            };
                          })
                        }
                      />
                    </td>
                    <td className="w-[78px]">
                      <InlineNumCell
                        value={tt}
                        disabled={!isLinear2}
                        onCommit={(newTt) =>
                          updateStreamInline(s.id, (cur) => {
                            const phase = Math.abs(ts - newTt) < 1e-9;
                            const newDh =
                              phase || mcp === null
                                ? dh
                                : mcp * (newTt - ts);
                            return {
                              ...cur,
                              is_phase_change: phase,
                              points: [
                                { temperature: ts, enthalpy: 0 },
                                { temperature: newTt, enthalpy: newDh },
                              ],
                            };
                          })
                        }
                      />
                    </td>
                    <td className="w-[88px] font-semibold">
                      <InlineNumCell
                        value={dh}
                        disabled={!isLinear2}
                        onCommit={(newDh) =>
                          updateStreamInline(s.id, (cur) => ({
                            ...cur,
                            points: [
                              { temperature: ts, enthalpy: 0 },
                              { temperature: tt, enthalpy: newDh },
                            ],
                          }))
                        }
                      />
                    </td>
                    <td className="w-[78px]">
                      <InlineNumCell
                        value={mcp}
                        digits={3}
                        disabled={!isLinear2 || s.is_phase_change}
                        placeholder="∞"
                        onCommit={(newCp) =>
                          updateStreamInline(s.id, (cur) => {
                            const cpPos = Math.max(1e-6, Math.abs(newCp));
                            const newDh = cpPos * (tt - ts);
                            return {
                              ...cur,
                              points: [
                                { temperature: ts, enthalpy: 0 },
                                { temperature: tt, enthalpy: newDh },
                              ],
                            };
                          })
                        }
                      />
                    </td>
                    <td className="w-[70px]">
                      <InlineNumCell
                        value={s.h}
                        digits={2}
                        onCommit={(newH) =>
                          updateStreamInline(s.id, (cur) => ({ ...cur, h: Math.max(0.001, newH) }))
                        }
                      />
                    </td>
                    <td
                      className="num text-right font-semibold"
                      style={{ color: st?.is_complete ? "var(--recovery)" : "var(--pinch)" }}
                    >
                      {st ? (st.is_complete ? "0.0 (OK)" : st.remaining_duty.toFixed(1)) : "—"}
                    </td>
                    <td className="text-right whitespace-nowrap">
                      <button
                        className="cad-btn mr-1"
                        title="Открыть редактор потока (кривая T–H, формула, r_f)"
                        onClick={(e) => {
                          e.stopPropagation();
                          onOpenStreamEditor(s.id);
                        }}
                      >
                        <Pencil size={10} />
                      </button>
                      <button
                        className="cad-btn"
                        title="Удалить поток"
                        onClick={(e) => {
                          e.stopPropagation();
                          onUpdateDocument((d) => ({
                            ...d,
                            project: {
                              ...d.project,
                              streams: d.project.streams.filter((x) => x.id !== s.id),
                            },
                            splits: d.splits.filter((sp) => sp.stream_id !== s.id),
                            exchangers: d.exchangers.filter(
                              (ex) =>
                                !(
                                  ("ProcessStream" in ex.hot && ex.hot.ProcessStream.stream_id === s.id) ||
                                  ("ProcessStream" in ex.cold && ex.cold.ProcessStream.stream_id === s.id)
                                )
                            ),
                          }));
                        }}
                      >
                        <Trash2 size={10} />
                      </button>
                    </td>
                  </tr>
                );
              })}
              {/* Fast Inline-Add Stream Row (press Enter to add immediately) */}
              <tr style={{ background: "var(--bg-panel)" }}>
                <td className="num font-bold" style={{ color: "var(--accent)" }}>+</td>
                <td>
                  <input
                    className="cad-input w-full text-[11px]"
                    placeholder="Быстрый ввод: название потока…"
                    value={qName}
                    onChange={(e) => setQName(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") handleQuickAddRow();
                    }}
                  />
                </td>
                <td>
                  <button
                    className="cad-btn text-[10px] py-0.5 px-1.5"
                    title="Переключить ввод по m·cp или по мощности ΔH"
                    onClick={() => setQValKind((k) => (k === "cp" ? "dh" : "cp"))}
                  >
                    {qValKind === "cp" ? "ввод m·cp" : "ввод |Q|"}
                  </button>
                </td>
                <td>
                  <input
                    className="cad-input w-full num text-right text-[11px]"
                    placeholder="T_s"
                    value={qTs}
                    onChange={(e) => setQTs(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") handleQuickAddRow();
                    }}
                  />
                </td>
                <td>
                  <input
                    className="cad-input w-full num text-right text-[11px]"
                    placeholder="T_t"
                    value={qTt}
                    onChange={(e) => setQTt(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") handleQuickAddRow();
                    }}
                  />
                </td>
                <td colSpan={2}>
                  <input
                    className="cad-input w-full num text-right text-[11px]"
                    placeholder={qValKind === "cp" ? "m·cp (кВт/K)" : "|Q| (кВт)"}
                    value={qVal}
                    onChange={(e) => setQVal(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") handleQuickAddRow();
                    }}
                  />
                </td>
                <td>
                  <input
                    className="cad-input w-full num text-right text-[11px]"
                    placeholder="h"
                    value={qH}
                    onChange={(e) => setQH(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") handleQuickAddRow();
                    }}
                  />
                </td>
                <td colSpan={2} className="text-right">
                  <button
                    className="cad-btn cad-btn-primary"
                    disabled={!qTs.trim() || !qTt.trim() || !qVal.trim()}
                    onClick={handleQuickAddRow}
                  >
                    <Plus size={11} /> Добавить
                  </button>
                </td>
              </tr>
            </tbody>
          </table>
        )}

        {tab === "exchangers" && (
          <table className="cad-table">
            <thead>
              <tr>
                <th>№</th>
                <th>Аппарат</th>
                <th>Вид</th>
                <th className="text-right">Q (кВт)</th>
                <th className="text-right">Гор. T_in→T_out</th>
                <th className="text-right">Хол. T_in→T_out</th>
                <th className="text-right">ΔT_LM</th>
                <th className="text-right">F_T</th>
                <th className="text-right">Площадь (м²)</th>
                <th className="text-right">CAPEX ($)</th>
                <th className="text-right">Кросс-пинч</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {doc.exchangers.map((hx) => {
                const res = hen_eval.exchangers.find((r) => r.exchanger_id === hx.id);
                const isSel = selected.kind === "exchanger" && selected.id === hx.id;
                return (
                  <tr
                    key={hx.id}
                    className={`cursor-pointer ${isSel ? "selected" : ""}`}
                    onClick={() => onSelect({ kind: "exchanger", id: hx.id })}
                  >
                    <td className="num font-bold">E{hx.id}</td>
                    <td className="font-medium">{hx.name}</td>
                    <td>
                      {res?.kind === "Heater" ? "Нагреватель" : res?.kind === "Cooler" ? "Охладитель" : "Рекуператор"}
                    </td>
                    <td className="num text-right font-semibold">{hx.duty.toFixed(1)}</td>
                    <td className="num text-right" style={{ color: "var(--hot)" }}>
                      {hx.t_hot_in.toFixed(1)}→{hx.t_hot_out.toFixed(1)}
                    </td>
                    <td className="num text-right" style={{ color: "var(--cold)" }}>
                      {hx.t_cold_in.toFixed(1)}→{hx.t_cold_out.toFixed(1)}
                    </td>
                    <td className="num text-right">{res?.dt_lm !== null && res ? res.dt_lm.toFixed(2) : "—"}</td>
                    <td className="num text-right">{res?.ft_factor !== null && res ? res.ft_factor.toFixed(3) : "—"}</td>
                    <td className="num text-right font-semibold">{res?.area !== null && res ? res.area.toFixed(2) : "—"}</td>
                    <td className="num text-right">{res ? res.capital_cost.toFixed(0) : "—"}</td>
                    <td
                      className="num text-right font-semibold"
                      style={{ color: (res?.cross_pinch_heat ?? 0) > 1e-3 ? "var(--pinch)" : "var(--text-muted)" }}
                    >
                      {(res?.cross_pinch_heat ?? 0).toFixed(1)}
                    </td>
                    <td className="text-right">
                      <button
                        className="cad-btn"
                        onClick={(e) => {
                          e.stopPropagation();
                          void onRemoveExchanger(hx.id);
                        }}
                      >
                        <Trash2 size={10} />
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}

        {tab === "utilities" && (
          <table className="cad-table">
            <thead>
              <tr>
                <th>№</th>
                <th>Утилита</th>
                <th>Тип</th>
                <th className="text-right">T_s ({uT})</th>
                <th className="text-right">T_t ({uT})</th>
                <th className="text-right">h (кВт/м²К)</th>
                <th className="text-right">Цена ($/кВт·год)</th>
                <th className="text-right">БСК-доля (кВт)</th>
                <th className="text-right">Годовая ($/год)</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {doc.utilities.map((u) => {
                const alloc = utility_placement.allocations.find((a) => a.utility_id === u.id);
                const isSel = selected.kind === "utility" && selected.id === u.id;
                const patchUtil = (partial: Partial<typeof u>) =>
                  onUpdateDocument((d) => ({
                    ...d,
                    utilities: d.utilities.map((x) => (x.id === u.id ? { ...x, ...partial } : x)),
                  }));
                return (
                  <tr
                    key={u.id}
                    className={`cursor-pointer ${isSel ? "selected" : ""}`}
                    onClick={() => onSelect({ kind: "utility", id: u.id })}
                  >
                    <td className="num font-bold">U{u.id}</td>
                    <td className="min-w-[150px]">
                      <InlineTextCell
                        value={u.name}
                        onCommit={(name) => patchUtil({ name })}
                      />
                    </td>
                    <td>
                      <select
                        className="bg-transparent text-[11.5px] font-semibold outline-none cursor-pointer"
                        style={{ color: u.kind === "Hot" ? "var(--hot)" : "var(--cold)" }}
                        value={u.kind}
                        onClick={(e) => e.stopPropagation()}
                        onChange={(e) => patchUtil({ kind: e.target.value as "Hot" | "Cold" })}
                      >
                        <option value="Hot">Горячая</option>
                        <option value="Cold">Холодная</option>
                      </select>
                    </td>
                    <td className="w-[78px]">
                      <InlineNumCell value={u.t_supply} digits={1} onCommit={(t_supply) => patchUtil({ t_supply })} />
                    </td>
                    <td className="w-[78px]">
                      <InlineNumCell value={u.t_target} digits={1} onCommit={(t_target) => patchUtil({ t_target })} />
                    </td>
                    <td className="w-[70px]">
                      <InlineNumCell value={u.h} digits={2} onCommit={(h) => patchUtil({ h: Math.max(0.001, h) })} />
                    </td>
                    <td className="w-[82px]">
                      <InlineNumCell value={u.unit_cost} digits={1} onCommit={(unit_cost) => patchUtil({ unit_cost: Math.max(0, unit_cost) })} />
                    </td>
                    <td className="num text-right font-semibold">{alloc ? alloc.assigned_duty_kw.toFixed(1) : "0.0"}</td>
                    <td className="num text-right">{alloc ? alloc.annual_cost.toFixed(0) : "0"}</td>
                    <td className="text-right">
                      <button
                        className="cad-btn"
                        onClick={(e) => {
                          e.stopPropagation();
                          onUpdateDocument((d) => ({
                            ...d,
                            utilities: d.utilities.filter((x) => x.id !== u.id),
                          }));
                        }}
                      >
                        <Trash2 size={10} />
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}

        {tab === "diagnostics" && (
          <div className="p-2 space-y-1">
            {hen_eval.issues.length === 0 ? (
              <div className="p-2 text-[11.5px] font-semibold" style={{ color: "var(--recovery)" }}>
                ✓ Ошибок и нарушений правил пинч-анализа в сети не обнаружено.
              </div>
            ) : (
              hen_eval.issues.map((iss, i) => (
                <div
                  key={i}
                  className="w-full flex items-center justify-between gap-2 px-2 py-1 rounded-xs border text-[11.5px]"
                  style={{
                    background: iss.severity === "Error" ? "var(--hot-soft)" : "var(--pinch-soft)",
                    borderColor: iss.severity === "Error" ? "var(--danger)" : "var(--pinch)",
                    color: iss.severity === "Error" ? "var(--danger)" : "var(--pinch)",
                  }}
                >
                  <button
                    type="button"
                    onClick={() => {
                      if (iss.exchanger_id !== null) onSelect({ kind: "exchanger", id: iss.exchanger_id });
                      else if (iss.stream_id !== null) onSelect({ kind: "stream", id: iss.stream_id });
                    }}
                    className="flex-1 text-left flex items-center gap-2 min-w-0"
                  >
                    <AlertTriangle size={13} className="shrink-0" />
                    <span className="font-bold shrink-0" title={iss.code}>[{formatIssueCode(iss.code)}]</span>
                    <span className="truncate">{iss.message}</span>
                  </button>
                  {onAskAi && (
                    <button
                      type="button"
                      className="cad-btn px-1.5 py-0.5 text-[10px] shrink-0"
                      onClick={() =>
                        onAskAi(
                          `Разбери предупреждение/ошибку [${formatIssueCode(iss.code)}]: ${iss.message}. Объясни причину и предложи конкретное исправление в сети.`
                        )
                      }
                      title="Спросить Hitori AI об этой проблеме"
                    >
                      <Sparkles size={10} /> Спросить ИИ
                    </button>
                  )}
                </div>
              ))
            )}
          </div>
        )}

        {tab === "rpa" && (
          <div className="p-2.5 grid grid-cols-1 md:grid-cols-3 gap-3 text-[11.5px]">
            <table className="cad-table md:col-span-2">
              <thead>
                <tr>
                  <th>Показатель</th>
                  <th className="text-right">Минимум (цель)</th>
                  <th className="text-right">Установлено</th>
                  <th className="text-right">Остаётся</th>
                  <th className="text-right">Прогноз (Итого)</th>
                  <th className="text-right">Штраф</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td className="font-semibold">Нагрев Q_H (кВт)</td>
                  <td className="num text-right">{rpa.original_q_hot_min.toFixed(1)}</td>
                  <td className="num text-right">{hen_eval.total_hot_utility.toFixed(1)}</td>
                  <td className="num text-right">{rpa.remaining_pinch.q_hot_min.toFixed(1)}</td>
                  <td className="num text-right font-semibold">{rpa.projected_q_hot.toFixed(1)}</td>
                  <td
                    className="num text-right font-bold"
                    style={{ color: rpa.energy_penalty_kw > 0.1 ? "var(--danger)" : "var(--recovery)" }}
                  >
                    +{rpa.energy_penalty_kw.toFixed(2)}
                  </td>
                </tr>
                <tr>
                  <td className="font-semibold">Охлаждение Q_C (кВт)</td>
                  <td className="num text-right">{rpa.original_q_cold_min.toFixed(1)}</td>
                  <td className="num text-right">{hen_eval.total_cold_utility.toFixed(1)}</td>
                  <td className="num text-right">{rpa.remaining_pinch.q_cold_min.toFixed(1)}</td>
                  <td className="num text-right font-semibold">{rpa.projected_q_cold.toFixed(1)}</td>
                  <td
                    className="num text-right font-bold"
                    style={{ color: rpa.energy_penalty_kw > 0.1 ? "var(--danger)" : "var(--recovery)" }}
                  >
                    +{rpa.energy_penalty_kw.toFixed(2)}
                  </td>
                </tr>
                <tr>
                  <td className="font-semibold">Площадь A (м²)</td>
                  <td className="num text-right">{rpa.original_area_min.toFixed(1)}</td>
                  <td className="num text-right">{hen_eval.total_area.toFixed(1)}</td>
                  <td className="num text-right">{rpa.remaining_area_min.toFixed(1)}</td>
                  <td className="num text-right font-semibold">{rpa.projected_area.toFixed(1)}</td>
                  <td
                    className="num text-right font-bold"
                    style={{ color: rpa.area_penalty_m2 > rpa.original_area_min * 0.1 ? "var(--pinch)" : "var(--recovery)" }}
                  >
                    {rpa.area_penalty_m2 >= 0 ? "+" : ""}
                    {rpa.area_penalty_m2.toFixed(1)}
                  </td>
                </tr>
              </tbody>
            </table>

            <div className="border rounded-xs p-2 space-y-1 text-[11px]" style={{ borderColor: "var(--border)" }}>
              <div className="font-semibold">Оценка качества текущего синтеза</div>
              <div style={{ color: "var(--text-secondary)" }}>
                Анализ остающейся задачи (Смит § 6.3, 6.5.3) сразу показывает, ухудшили ли уже установленные ТО
                глобальный энергетический или площадной оптимум.
              </div>
              <div className="pt-1 num">
                Кросс-пинч: <b>{hen_eval.total_cross_pinch_heat.toFixed(1)} кВт</b> · Штраф утилит:{" "}
                <b>{hen_eval.total_utility_pinch_penalty.toFixed(1)} кВт</b>
              </div>
            </div>
          </div>
        )}

        {tab === "compare" && (
          <div className="p-2.5 text-[11.5px] space-y-2">
            {!baseline ? (
              <div className="flex flex-wrap items-center justify-between gap-2 p-2.5 rounded-xs border" style={{ background: "var(--bg-panel)", borderColor: "var(--border)" }}>
                <div style={{ color: "var(--text-secondary)" }}>
                  Зафиксируйте текущее состояние сети как <b>базовый вариант</b>, затем измените ТО, сплиты,
                  петли или ΔT<sub>min</sub> — здесь отобразится точное сравнение «Было → Стало» по энергии, площади и TAC.
                </div>
                {onPinBaseline && (
                  <button className="cad-btn cad-btn-primary shrink-0" onClick={onPinBaseline}>
                    <Pin size={12} /> Зафиксировать базу
                  </button>
                )}
              </div>
            ) : (
              <>
                <div className="flex items-center justify-between gap-2">
                  <div className="text-[11px]" style={{ color: "var(--text-secondary)" }}>
                    База: <b>{baseline.label}</b> (зафиксирована в {baseline.pinnedAt}, ΔT<sub>min</sub> ={" "}
                    <b className="num">{baseline.dtMin.toFixed(1)} K</b>)
                  </div>
                  <div className="flex items-center gap-1.5">
                    {onPinBaseline && (
                      <button className="cad-btn" onClick={onPinBaseline} title="Перезаписать базу текущим вариантом">
                        <Pin size={11} /> Обновить базу
                      </button>
                    )}
                    {onClearBaseline && (
                      <button className="cad-btn" onClick={onClearBaseline} title="Сбросить базу сравнения">
                        <PinOff size={11} /> Сбросить
                      </button>
                    )}
                  </div>
                </div>

                <table className="cad-table">
                  <thead>
                    <tr>
                      <th>Показатель</th>
                      <th className="text-right">База</th>
                      <th className="text-right">Текущий вариант</th>
                      <th className="text-right">Изменение (Δ)</th>
                      <th className="text-right">Δ (%)</th>
                    </tr>
                  </thead>
                  <tbody>
                    {(
                      [
                        ["Горячая утилита Q_H (кВт)", baseline.totalHotUtility, hen_eval.total_hot_utility, 1, true],
                        ["Холодная утилита Q_C (кВт)", baseline.totalColdUtility, hen_eval.total_cold_utility, 1, true],
                        ["Рекуперация (кВт)", baseline.totalRecuperated, hen_eval.total_recuperated_duty, 1, false],
                        ["Суммарная площадь A (м²)", baseline.totalArea, hen_eval.total_area, 1, true],
                        ["CAPEX ($)", baseline.totalCapex, hen_eval.total_capital_cost, 0, true],
                        ["OPEX ($/год)", baseline.totalOpex, hen_eval.total_operating_cost, 0, true],
                        ["Полные затраты TAC ($/год)", baseline.totalAnnualCost, hen_eval.total_annual_cost, 0, true],
                        ["Число ТО (шт.)", baseline.numExchangers, hen_eval.exchangers.length, 0, true],
                        ["Штраф пинча (кВт)", baseline.totalPinchPenalty, hen_eval.total_pinch_penalty, 2, true],
                      ] as [string, number, number, number, boolean][]
                    ).map(([name, baseVal, currVal, digits, lowerIsBetter]) => {
                      const diff = currVal - baseVal;
                      const pct = Math.abs(baseVal) > 1e-6 ? (diff / baseVal) * 100 : null;
                      const changed = Math.abs(diff) > Math.pow(10, -digits) * 0.5;
                      const isGood = lowerIsBetter ? diff < 0 : diff > 0;
                      const col = !changed
                        ? "var(--text-muted)"
                        : isGood
                          ? "var(--recovery)"
                          : "var(--danger)";
                      return (
                        <tr key={name}>
                          <td className="font-medium">{name}</td>
                          <td className="num text-right">{baseVal.toFixed(digits)}</td>
                          <td className="num text-right font-semibold">{currVal.toFixed(digits)}</td>
                          <td className="num text-right font-bold" style={{ color: col }}>
                            {changed ? `${diff > 0 ? "+" : ""}${diff.toFixed(digits)}` : "0"}
                          </td>
                          <td className="num text-right" style={{ color: col }}>
                            {pct !== null && changed ? `${pct > 0 ? "+" : ""}${pct.toFixed(1)}%` : "—"}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </>
            )}
          </div>
        )}

        {tab === "loops" && (
          <div className="p-2 grid grid-cols-1 lg:grid-cols-2 gap-3">
            <div className="space-y-1.5">
              <div className="font-semibold text-[11.5px]">
                Найденные петли ({loops.length}) и пути ({paths.length}) · Независимых петель (Эйлер):{" "}
                <span className="num">{nam.independent_loops_count}</span>
              </div>
              {loops.map((lp, i) => (
                <div
                  key={`l-${i}`}
                  className="flex items-center justify-between gap-2 px-2 py-1 border rounded-xs text-[11px]"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <span className="num">
                    <b>Петля #{i + 1}:</b>{" "}
                    {lp.steps.map((s) => `${s.sign > 0 ? "+" : "−"}E${s.exchanger_id}`).join(" → ")}
                  </span>
                  <div className="flex items-center gap-1">
                    <button className="cad-btn" onClick={() => onHighlightLoop(lp)}>
                      Показать на схеме
                    </button>
                    <button
                      className="cad-btn cad-btn-primary"
                      onClick={() => onApplyShift(lp.steps, lp.max_shift_positive)}
                      title={`Удалить E${lp.breaks_exchanger_positive}`}
                    >
                      <Scissors size={11} /> Разорвать
                    </button>
                  </div>
                </div>
              ))}
              {paths.map((pt, i) => (
                <div
                  key={`p-${i}`}
                  className="flex items-center justify-between gap-2 px-2 py-1 border rounded-xs text-[11px]"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <span className="num">
                    <b>Путь #{i + 1}:</b>{" "}
                    {pt.steps.map((s) => `${s.sign > 0 ? "+" : "−"}E${s.exchanger_id}`).join(" → ")}
                  </span>
                  <button className="cad-btn" onClick={() => onHighlightPath(pt)}>
                    Показать на схеме
                  </button>
                </div>
              ))}
              {loops.length === 0 && paths.length === 0 && (
                <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                  Петли и утилитные пути появятся по мере сборки сети теплообменников.
                </div>
              )}
            </div>

            {/* Compact NAM preview */}
            <div className="overflow-auto">
              <div className="font-semibold text-[11.5px] mb-1">
                Матрица смежности узлов (NAM: {nam.nodes.length}×{nam.nodes.length}, компонент: {nam.connected_components})
              </div>
              {nam.nodes.length > 0 && (
                <table className="cad-table">
                  <thead>
                    <tr>
                      <th>Узел</th>
                      {nam.labels.map((l, i) => (
                        <th key={i} className="text-center num">{l.slice(0, 6)}</th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {nam.matrix.map((row, ri) => (
                      <tr key={ri}>
                        <td className="num font-semibold">{nam.labels[ri].slice(0, 10)}</td>
                        {row.map((val, ci) => (
                          <td
                            key={ci}
                            className="text-center num"
                            style={{ fontWeight: val > 0 ? 700 : 400, color: val > 0 ? "var(--accent)" : "var(--text-muted)" }}
                          >
                            {val}
                          </td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
