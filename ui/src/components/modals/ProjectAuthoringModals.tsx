import React, { useEffect, useMemo, useRef, useState } from "react";
import { FilePlus2, Flame, Plus, Sigma, Snowflake, Trash2, X } from "lucide-react";
import { evaluateEnthalpyFormula } from "../../api/tauriBridge";
import {
  defaultPhysicalProps,
  streamDh,
  streamKind,
  streamMcp,
  streamTs,
  streamTt,
  type AnnualizationMode,
  type FormulaMode,
  type NewEmptyWorkspaceRequest,
  type Stream,
  type TempEnthalpyPoint,
  type TemperatureScale,
  type WorkspaceAnalysis,
} from "../../types/hint";

/* ============================================================================
 * 1. NEW PROJECT WIZARD MODAL (Ctrl+N)
 * ========================================================================== */
interface NewProjectModalProps {
  onClose: () => void;
  onCreate: (req: NewEmptyWorkspaceRequest, openStreamEditorAfter: boolean) => Promise<void>;
}

export const NewProjectModal: React.FC<NewProjectModalProps> = ({ onClose, onCreate }) => {
  const [title, setTitle] = useState("Новый проект");
  const [scale, setScale] = useState<TemperatureScale>("Celsius");
  const [dtMin, setDtMin] = useState("10");
  const [includeUtils, setIncludeUtils] = useState(true);
  const [huTemp, setHuTemp] = useState("220");
  const [huCost, setHuCost] = useState("80");
  const [cuIn, setCuIn] = useState("20");
  const [cuOut, setCuOut] = useState("30");
  const [cuCost, setCuCost] = useState("15");
  const [langFactor, setLangFactor] = useState("3.4");
  const [interestPct, setInterestPct] = useState("10");
  const [lifetime, setLifetime] = useState("5");
  const [annMode, setAnnMode] = useState<AnnualizationMode>("StandardCrf");
  const [busy, setBusy] = useState(false);
  const backdropDownRef = useRef(false);

  const uT = scale === "Kelvin" ? "K" : "°C";

  const handleScaleChange = (next: TemperatureScale) => {
    if (next === scale) return;
    const shift = next === "Kelvin" ? 273.15 : -273.15;
    const shiftStr = (s: string) => {
      const n = Number(s.replace(",", "."));
      return Number.isFinite(n) ? Number((n + shift).toFixed(2)).toString() : s;
    };
    setHuTemp(shiftStr(huTemp));
    setCuIn(shiftStr(cuIn));
    setCuOut(shiftStr(cuOut));
    setScale(next);
  };

  const numOr = (s: string, fallback: number) => {
    const n = Number(s.replace(",", "."));
    return Number.isFinite(n) ? n : fallback;
  };

  const submit = async (openStreamEditorAfter: boolean) => {
    setBusy(true);
    try {
      await onCreate(
        {
          title: title.trim() || "Новый проект",
          dt_min: Math.max(0.5, numOr(dtMin, 10)),
          temperature_scale: scale,
          include_default_utilities: includeUtils,
          hot_util_temp: numOr(huTemp, scale === "Kelvin" ? 493.15 : 220),
          cold_util_in: numOr(cuIn, scale === "Kelvin" ? 293.15 : 20),
          cold_util_out: numOr(cuOut, scale === "Kelvin" ? 303.15 : 30),
          hot_util_cost: Math.max(0, numOr(huCost, 80)),
          cold_util_cost: Math.max(0, numOr(cuCost, 15)),
          lang_factor: Math.max(0.1, numOr(langFactor, 3.4)),
          interest_rate: Math.max(0, numOr(interestPct, 10) / 100),
          lifetime_years: Math.max(0.5, numOr(lifetime, 5)),
          annualization_mode: annMode,
        },
        openStreamEditorAfter
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="no-print fixed inset-0 z-50 flex items-center justify-center bg-slate-950/40 backdrop-blur-[2px] p-4"
      onMouseDown={(e) => {
        backdropDownRef.current = e.target === e.currentTarget;
      }}
      onClick={(e) => {
        if (e.target === e.currentTarget && backdropDownRef.current) onClose();
        backdropDownRef.current = false;
      }}
    >
      <div
        className="w-full max-w-xl border rounded-xl shadow-2xl overflow-hidden"
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
      >
        <div
          className="studio-header px-4 py-2.5 border-b flex items-center justify-between"
          style={{ borderColor: "var(--border)" }}
        >
          <span className="font-semibold text-[12.5px] flex items-center gap-1.5">
            <FilePlus2 size={14} style={{ color: "var(--accent)" }} /> Новый проект пинч-анализа
          </span>
          <button type="button" className="cad-btn-ghost w-7 h-7 justify-center px-0" onClick={onClose}>
            <X size={14} />
          </button>
        </div>

        <div className="p-4 space-y-3.5 text-[11.5px]">
          <div className="grid grid-cols-12 gap-2.5">
            <label className="col-span-5 block">
              <span className="text-[10.5px] font-semibold" style={{ color: "var(--text-secondary)" }}>
                Название проекта
              </span>
              <input
                autoFocus
                className="cad-input w-full mt-0.5"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") void submit(true);
                }}
                placeholder="Напр., Рекуперация блока АТ-2"
              />
            </label>
            <label className="col-span-4 block">
              <span className="text-[10.5px] font-semibold" style={{ color: "var(--text-secondary)" }}>
                Шкала температур
              </span>
              <select
                className="cad-input w-full mt-0.5"
                value={scale}
                onChange={(e) => handleScaleChange(e.target.value as TemperatureScale)}
              >
                <option value="Celsius">°C (Цельсий)</option>
                <option value="Kelvin">K (Кельвин)</option>
              </select>
            </label>
            <label className="col-span-3 block">
              <span className="text-[10.5px] font-semibold" style={{ color: "var(--text-secondary)" }}>
                ΔT<sub>min</sub> (K)
              </span>
              <input
                type="number"
                step="0.5"
                min="0.5"
                className="cad-input w-full mt-0.5 num"
                value={dtMin}
                onChange={(e) => setDtMin(e.target.value)}
              />
            </label>
          </div>

          {/* Starting Utilities */}
          <div
            className="border rounded-xs p-2.5 space-y-2"
            style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
          >
            <label className="flex items-center gap-2 font-semibold cursor-pointer">
              <input
                type="checkbox"
                checked={includeUtils}
                onChange={(e) => setIncludeUtils(e.target.checked)}
              />
              <span>Создать базовые утилиты (Пар ВД + Оборотная вода)</span>
            </label>
            {includeUtils && (
              <div className="grid grid-cols-2 gap-2.5 pt-1">
                <div className="space-y-1">
                  <div className="text-[10.5px] font-semibold flex items-center gap-1" style={{ color: "var(--hot)" }}>
                    <Flame size={11} /> Горячая утилита (Пар)
                  </div>
                  <div className="grid grid-cols-2 gap-1.5">
                    <label>
                      <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>T ({uT})</span>
                      <input className="cad-input w-full num" value={huTemp} onChange={(e) => setHuTemp(e.target.value)} />
                    </label>
                    <label>
                      <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>$/(кВт·год)</span>
                      <input className="cad-input w-full num" value={huCost} onChange={(e) => setHuCost(e.target.value)} />
                    </label>
                  </div>
                </div>
                <div className="space-y-1">
                  <div className="text-[10.5px] font-semibold flex items-center gap-1" style={{ color: "var(--cold)" }}>
                    <Snowflake size={11} /> Холодная утилита (Вода)
                  </div>
                  <div className="grid grid-cols-3 gap-1">
                    <label>
                      <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>T_вх ({uT})</span>
                      <input className="cad-input w-full num" value={cuIn} onChange={(e) => setCuIn(e.target.value)} />
                    </label>
                    <label>
                      <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>T_вых ({uT})</span>
                      <input className="cad-input w-full num" value={cuOut} onChange={(e) => setCuOut(e.target.value)} />
                    </label>
                    <label>
                      <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>$/(кВт·г)</span>
                      <input className="cad-input w-full num" value={cuCost} onChange={(e) => setCuCost(e.target.value)} />
                    </label>
                  </div>
                </div>
              </div>
            )}
          </div>

          {/* Economics */}
          <div className="grid grid-cols-4 gap-2">
            <label>
              <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>Коэф. Ланга</span>
              <input className="cad-input w-full num" value={langFactor} onChange={(e) => setLangFactor(e.target.value)} />
            </label>
            <label>
              <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>Ставка i (%)</span>
              <input className="cad-input w-full num" value={interestPct} onChange={(e) => setInterestPct(e.target.value)} />
            </label>
            <label>
              <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>Срок N (лет)</span>
              <input className="cad-input w-full num" value={lifetime} onChange={(e) => setLifetime(e.target.value)} />
            </label>
            <label>
              <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>Аннуитет CAPEX</span>
              <select
                className="cad-input w-full"
                value={annMode}
                onChange={(e) => setAnnMode(e.target.value as AnnualizationMode)}
              >
                <option value="StandardCrf">CRF Смита</option>
                <option value="HintLegacy">HINT 2.2</option>
              </select>
            </label>
          </div>

          <div
            className="pt-2.5 border-t flex items-center justify-between gap-2"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <button className="cad-btn" onClick={onClose}>
              Отмена
            </button>
            <div className="flex items-center gap-2">
              <button className="cad-btn" disabled={busy} onClick={() => void submit(false)}>
                Создать пустой проект
              </button>
              <button
                className="cad-btn cad-btn-primary"
                disabled={busy}
                onClick={() => void submit(true)}
              >
                <Plus size={12} /> Создать и добавить потоки →
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};

/* ============================================================================
 * 2. STREAM AUTHORING / EDITOR MODAL (Linear CP, Linear Q, Phase Change, Piecewise/Formula)
 * ========================================================================== */
type StreamEntryMode = "linear_cp" | "linear_q" | "phase_change" | "piecewise";

interface StreamEditorModalProps {
  analysis: WorkspaceAnalysis;
  /** `null` = create new stream; number = edit existing stream ID */
  streamId: number | null;
  initialIsHot?: boolean;
  onClose: () => void;
  onSaveStream: (stream: Stream, isNew: boolean) => void;
  onDeleteStream?: (streamId: number) => void;
}

export const StreamEditorModal: React.FC<StreamEditorModalProps> = ({
  analysis,
  streamId,
  initialIsHot = true,
  onClose,
  onSaveStream,
  onDeleteStream,
}) => {
  const doc = analysis.document;
  const uT = doc.project.temperature_scale === "Kelvin" ? "K" : "°C";
  const existing = useMemo(
    () => (streamId !== null ? doc.project.streams.find((s) => s.id === streamId) ?? null : null),
    [doc.project.streams, streamId]
  );
  const nextStreamId = useMemo(
    () => doc.project.streams.reduce((m, s) => Math.max(m, s.id), 0) + 1,
    [doc.project.streams]
  );

  const nameRef = useRef<HTMLInputElement | null>(null);

  const [mode, setMode] = useState<StreamEntryMode>(() => {
    if (!existing) return "linear_cp";
    if (existing.is_phase_change) return "phase_change";
    if (existing.points.length > 2) return "piecewise";
    return "linear_cp";
  });
  const [name, setName] = useState(() => existing?.name ?? "");
  const [tsStr, setTsStr] = useState(() =>
    existing ? String(Number(streamTs(existing).toFixed(3))) : initialIsHot ? "180" : "40"
  );
  const [ttStr, setTtStr] = useState(() =>
    existing ? String(Number(streamTt(existing).toFixed(3))) : initialIsHot ? "60" : "150"
  );
  const [mcpStr, setMcpStr] = useState(() => {
    if (!existing) return "2.0";
    const m = streamMcp(existing);
    return m !== null ? String(Number(m.toFixed(4))) : "2.0";
  });
  const [qStr, setQStr] = useState(() =>
    existing ? String(Number(Math.abs(streamDh(existing)).toFixed(3))) : "240"
  );
  const [phaseKind, setPhaseKind] = useState<"Hot" | "Cold">(() =>
    existing ? streamKind(existing) : initialIsHot ? "Hot" : "Cold"
  );
  const [hStr, setHStr] = useState(() => (existing ? String(existing.h) : "2.0"));
  const [dtShiftStr, setDtShiftStr] = useState(() =>
    existing?.dt_shift !== null && existing?.dt_shift !== undefined ? String(existing.dt_shift) : ""
  );
  const [rfStr, setRfStr] = useState(() =>
    existing?.fouling_m2k_per_w ? String(existing.fouling_m2k_per_w) : "0"
  );
  const [pwPoints, setPwPoints] = useState<TempEnthalpyPoint[]>(() =>
    existing && existing.points.length >= 2
      ? existing.points
      : [
          { temperature: 40, enthalpy: 0 },
          { temperature: 100, enthalpy: 120 },
          { temperature: 160, enthalpy: 280 },
        ]
  );
  const [formulaMode, setFormulaMode] = useState<FormulaMode>("EnthalpyOfTemp");
  const [formulaText, setFormulaText] = useState(() => existing?.enthalpy_formula ?? "2.0*T + 0.004*T^2");
  const [formulaSegments, setFormulaSegments] = useState(8);
  const [formulaErr, setFormulaErr] = useState<string | null>(null);
  const [addedCount, setAddedCount] = useState(0);

  useEffect(() => {
    nameRef.current?.focus();
  }, [addedCount]);

  const parseNum = (s: string) => Number(s.trim().replace(",", "."));

  // Build validated Stream preview
  const preview = useMemo((): { stream: Stream | null; error: string | null; summary: string } => {
    const id = existing ? existing.id : nextStreamId;
    const hVal = parseNum(hStr);
    if (!Number.isFinite(hVal) || hVal <= 0) {
      return { stream: null, error: "Коэффициент теплоотдачи h должен быть > 0", summary: "" };
    }
    const dtShift = dtShiftStr.trim() === "" ? null : parseNum(dtShiftStr);
    if (dtShift !== null && (!Number.isFinite(dtShift) || dtShift < 0)) {
      return { stream: null, error: "Индивидуальный сдвиг ΔT_i/2 должен быть ≥ 0", summary: "" };
    }
    const rfVal = parseNum(rfStr);
    const rf = Number.isFinite(rfVal) && rfVal >= 0 ? rfVal : 0;

    let points: TempEnthalpyPoint[] = [];
    let isPhaseChange = false;
    let formula: string | null = existing?.enthalpy_formula ?? null;

    if (mode === "linear_cp" || mode === "linear_q") {
      const ts = parseNum(tsStr);
      const tt = parseNum(ttStr);
      if (!Number.isFinite(ts) || !Number.isFinite(tt)) {
        return { stream: null, error: "Введите корректные числовые температуры T_нач и T_кон", summary: "" };
      }
      const dT = tt - ts;
      if (Math.abs(dT) < 1e-6) {
        return {
          stream: null,
          error: "Для T_нач = T_кон выберите вкладку «Фазовый переход»",
          summary: "",
        };
      }
      const isHot = ts > tt;
      let dhSigned: number;
      if (mode === "linear_cp") {
        const cp = parseNum(mcpStr);
        if (!Number.isFinite(cp) || cp <= 0) {
          return { stream: null, error: "Потоковая теплоёмкость m·cp должна быть > 0", summary: "" };
        }
        dhSigned = cp * dT; // negative for Hot (tt < ts), positive for Cold (tt > ts)
      } else {
        const qMag = Math.abs(parseNum(qStr));
        if (!Number.isFinite(qMag) || qMag <= 0) {
          return { stream: null, error: "Тепловая нагрузка Q должна быть > 0", summary: "" };
        }
        dhSigned = isHot ? -qMag : qMag;
      }
      points = [
        { temperature: ts, enthalpy: 0 },
        { temperature: tt, enthalpy: dhSigned },
      ];
      formula = null;
    } else if (mode === "phase_change") {
      const t = parseNum(tsStr);
      const qMag = Math.abs(parseNum(qStr));
      if (!Number.isFinite(t)) {
        return { stream: null, error: "Введите температуру фазового перехода", summary: "" };
      }
      if (!Number.isFinite(qMag) || qMag <= 0) {
        return { stream: null, error: "Скрытая теплота Q должна быть > 0", summary: "" };
      }
      isPhaseChange = true;
      points = [
        { temperature: t, enthalpy: 0 },
        { temperature: t, enthalpy: phaseKind === "Hot" ? -qMag : qMag },
      ];
      formula = null;
    } else {
      if (pwPoints.length < 2) {
        return { stream: null, error: "Кусочная кривая должна содержать минимум 2 точки (T, H)", summary: "" };
      }
      const h0 = pwPoints[0].enthalpy;
      const norm = pwPoints.map((p) => ({
        temperature: p.temperature,
        enthalpy: p.enthalpy - h0,
      }));
      const totalDh = norm[norm.length - 1].enthalpy;
      if (Math.abs(totalDh) < 1e-6) {
        return { stream: null, error: "Полное изменение энтальпии ΔH должно быть отлично от 0", summary: "" };
      }
      const dirT = norm[norm.length - 1].temperature - norm[0].temperature;
      for (let i = 1; i < norm.length; i++) {
        const segT = norm[i].temperature - norm[i - 1].temperature;
        const segH = norm[i].enthalpy - norm[i - 1].enthalpy;
        if (dirT * segT < -1e-6 || totalDh * segH < -1e-6) {
          return {
            stream: null,
            error: `Нарушена монотонность в точке #${i + 1}: T и H должны изменяться в одном направлении`,
            summary: "",
          };
        }
      }
      points = norm;
      isPhaseChange = Math.abs(dirT) < 1e-6;
    }

    const kindIsHot = points[points.length - 1].enthalpy < 0;
    const autoName = name.trim() || (kindIsHot ? `Горячий поток H${id}` : `Холодный поток C${id}`);

    const stream: Stream = {
      id,
      name: autoName,
      is_phase_change: isPhaseChange,
      h: hVal,
      cost: existing?.cost ?? doc.project.default_cost_1,
      points,
      diagram_rect: existing?.diagram_rect ?? { left: 0, top: 0, right: 0, bottom: 0 },
      dt_shift: dtShift,
      fouling_m2k_per_w: rf,
      physical_props: existing?.physical_props ?? defaultPhysicalProps(),
      htc_correlation_id: existing?.htc_correlation_id ?? null,
      integrity_area_id: existing?.integrity_area_id ?? null,
      enthalpy_formula: formula,
      cost_spec: existing?.cost_spec ?? null,
    };

    const tsOut = streamTs(stream);
    const ttOut = streamTt(stream);
    const dhOut = streamDh(stream);
    const cpOut = streamMcp(stream);
    const summary = `${kindIsHot ? "Горячий" : "Холодный"} ${kindIsHot ? "H" : "C"}${id} · ${tsOut.toFixed(1)} → ${ttOut.toFixed(1)} ${uT} · ${
      cpOut !== null ? `m·cp = ${cpOut.toFixed(3)} кВт/K` : "фазовый переход (CP = ∞)"
    } · ΔH = ${dhOut > 0 ? "+" : ""}${dhOut.toFixed(1)} кВт`;

    return { stream, error: null, summary };
  }, [existing, nextStreamId, hStr, dtShiftStr, rfStr, mode, tsStr, ttStr, mcpStr, qStr, phaseKind, pwPoints, name, doc.project.default_cost_1, uT]);

  const handleGenerateFormula = async () => {
    setFormulaErr(null);
    const ts = parseNum(tsStr);
    const tt = parseNum(ttStr);
    if (!Number.isFinite(ts) || !Number.isFinite(tt) || Math.abs(ts - tt) < 1e-6) {
      setFormulaErr("Укажите различные T_нач и T_кон для генерации таблицы по формуле");
      return;
    }
    try {
      const hTotal = Math.abs(parseNum(qStr)) || 200;
      const pts = await evaluateEnthalpyFormula(
        formulaText,
        formulaMode,
        ts,
        tt,
        hTotal,
        formulaSegments,
        ts > tt ? "Hot" : "Cold"
      );
      setPwPoints(pts);
    } catch (e) {
      setFormulaErr(String(e));
    }
  };

  const handleCommit = (addAnother: boolean) => {
    if (!preview.stream) return;
    onSaveStream(preview.stream, existing === null);
    if (addAnother && existing === null) {
      setAddedCount((c) => c + 1);
      setName("");
      // Keep mode & convenient defaults; toggle hot/cold temps lightly or leave ready to overwrite
    } else {
      onClose();
    }
  };

  const streamBackdropDownRef = useRef(false);

  return (
    <div
      className="no-print fixed inset-0 z-50 flex items-center justify-center bg-slate-950/40 backdrop-blur-[2px] p-4"
      onMouseDown={(e) => {
        streamBackdropDownRef.current = e.target === e.currentTarget;
      }}
      onClick={(e) => {
        if (e.target === e.currentTarget && streamBackdropDownRef.current) onClose();
        streamBackdropDownRef.current = false;
      }}
    >
      <div
        className="w-full max-w-2xl border rounded-xl shadow-2xl overflow-hidden flex flex-col max-h-[90vh]"
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
      >
        <div
          className="studio-header px-4 py-2.5 border-b flex items-center justify-between"
          style={{ borderColor: "var(--border)" }}
        >
          <span className="font-semibold text-[12.5px] flex items-center gap-1.5">
            <Plus size={14} style={{ color: "var(--accent)" }} />
            {existing
              ? `Редактирование потока S${existing.id}`
              : `Добавить технологический поток (№ ${nextStreamId})`}
            {addedCount > 0 && !existing && (
              <span
                className="ml-2 px-1.5 py-0.5 rounded-full text-[10px] font-semibold"
                style={{ background: "var(--recovery-soft)", color: "var(--recovery)" }}
              >
                Добавлено: {addedCount}
              </span>
            )}
          </span>
          <button type="button" className="cad-btn-ghost w-7 h-7 justify-center px-0" onClick={onClose}>
            <X size={14} />
          </button>
        </div>

        <div className="p-4 space-y-3 text-[11.5px] overflow-auto">
          {/* Entry Mode Selector */}
          <div className="flex flex-wrap items-center gap-1">
            {(
              [
                ["linear_cp", "Линейный по m·cp"],
                ["linear_q", "Линейный по нагрузке Q"],
                ["phase_change", "Фазовый переход (T = const)"],
                ["piecewise", "Кусочно-нелинейный / Формула"],
              ] as [StreamEntryMode, string][]
            ).map(([k, lbl]) => (
              <button
                key={k}
                className={`cad-btn ${mode === k ? "cad-btn-primary" : ""}`}
                onClick={() => setMode(k)}
              >
                {lbl}
              </button>
            ))}
          </div>

          {/* Name */}
          <label className="block">
            <span className="text-[10.5px] font-semibold" style={{ color: "var(--text-secondary)" }}>
              Название / обозначение потока
            </span>
            <input
              ref={nameRef}
              className="cad-input w-full mt-0.5"
              value={name}
              onChange={(e) => setName(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && preview.stream) handleCommit(existing === null);
              }}
              placeholder="Напр., Сырьё колонны, Кубовый остаток, Дистиллят…"
            />
          </label>

          {/* Linear CP or Q */}
          {(mode === "linear_cp" || mode === "linear_q") && (
            <div className="grid grid-cols-3 gap-2.5">
              <label>
                <span className="text-[10.5px] font-semibold" style={{ color: "var(--text-secondary)" }}>
                  T<sub>нач</sub> (T<sub>s</sub>, {uT})
                </span>
                <input
                  type="number"
                  step="any"
                  className="cad-input w-full mt-0.5 num"
                  value={tsStr}
                  onChange={(e) => setTsStr(e.target.value)}
                />
              </label>
              <label>
                <span className="text-[10.5px] font-semibold" style={{ color: "var(--text-secondary)" }}>
                  T<sub>кон</sub> (T<sub>t</sub>, {uT})
                </span>
                <input
                  type="number"
                  step="any"
                  className="cad-input w-full mt-0.5 num"
                  value={ttStr}
                  onChange={(e) => setTtStr(e.target.value)}
                />
              </label>
              {mode === "linear_cp" ? (
                <label>
                  <span className="text-[10.5px] font-semibold" style={{ color: "var(--text-secondary)" }}>
                    m·cp (кВт/K)
                  </span>
                  <input
                    type="number"
                    step="any"
                    min="0"
                    className="cad-input w-full mt-0.5 num"
                    value={mcpStr}
                    onChange={(e) => setMcpStr(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" && preview.stream) handleCommit(existing === null);
                    }}
                  />
                </label>
              ) : (
                <label>
                  <span className="text-[10.5px] font-semibold" style={{ color: "var(--text-secondary)" }}>
                    Тепловая нагрузка |Q| (кВт)
                  </span>
                  <input
                    type="number"
                    step="any"
                    min="0"
                    className="cad-input w-full mt-0.5 num"
                    value={qStr}
                    onChange={(e) => setQStr(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" && preview.stream) handleCommit(existing === null);
                    }}
                  />
                </label>
              )}
            </div>
          )}

          {/* Phase Change */}
          {mode === "phase_change" && (
            <div className="grid grid-cols-3 gap-2.5">
              <label>
                <span className="text-[10.5px] font-semibold" style={{ color: "var(--text-secondary)" }}>
                  Тип перехода
                </span>
                <select
                  className="cad-input w-full mt-0.5"
                  value={phaseKind}
                  onChange={(e) => setPhaseKind(e.target.value as "Hot" | "Cold")}
                >
                  <option value="Hot">Конденсация (Горячий, −Q)</option>
                  <option value="Cold">Испарение / кипение (Холодный, +Q)</option>
                </select>
              </label>
              <label>
                <span className="text-[10.5px] font-semibold" style={{ color: "var(--text-secondary)" }}>
                  Температура T ({uT})
                </span>
                <input
                  type="number"
                  step="any"
                  className="cad-input w-full mt-0.5 num"
                  value={tsStr}
                  onChange={(e) => setTsStr(e.target.value)}
                />
              </label>
              <label>
                <span className="text-[10.5px] font-semibold" style={{ color: "var(--text-secondary)" }}>
                  Скрытая теплота Q (кВт)
                </span>
                <input
                  type="number"
                  step="any"
                  min="0"
                  className="cad-input w-full mt-0.5 num"
                  value={qStr}
                  onChange={(e) => setQStr(e.target.value)}
                />
              </label>
            </div>
          )}

          {/* Piecewise / Formula */}
          {mode === "piecewise" && (
            <div className="space-y-2">
              <div
                className="border rounded-xs p-2 space-y-1.5"
                style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
              >
                <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
                  <Sigma size={12} style={{ color: "var(--accent)" }} />
                  <span className="font-semibold">Генератор по формуле:</span>
                  <select
                    className="cad-input"
                    value={formulaMode}
                    onChange={(e) => setFormulaMode(e.target.value as FormulaMode)}
                  >
                    <option value="EnthalpyOfTemp">H = f(T)</option>
                    <option value="TempOfEnthalpy">T = f(H)</option>
                  </select>
                  <span>от T:</span>
                  <input className="cad-input w-16 num" value={tsStr} onChange={(e) => setTsStr(e.target.value)} />
                  <span>до T:</span>
                  <input className="cad-input w-16 num" value={ttStr} onChange={(e) => setTtStr(e.target.value)} />
                  <span>сегм.:</span>
                  <input
                    type="number"
                    min={2}
                    max={40}
                    className="cad-input w-14 num"
                    value={formulaSegments}
                    onChange={(e) => setFormulaSegments(Number(e.target.value) || 8)}
                  />
                </div>
                <div className="flex items-center gap-1.5">
                  <input
                    className="cad-input flex-1 num"
                    value={formulaText}
                    onChange={(e) => setFormulaText(e.target.value)}
                    placeholder="Напр.: 2.1*T + 0.005*T^2"
                  />
                  <button className="cad-btn cad-btn-primary" onClick={() => void handleGenerateFormula()}>
                    Сгенерировать точки
                  </button>
                </div>
                {formulaErr && <div className="text-[10.5px]" style={{ color: "var(--danger)" }}>{formulaErr}</div>}
              </div>

              <div className="border rounded-xs max-h-44 overflow-auto" style={{ borderColor: "var(--border)" }}>
                <table className="cad-table">
                  <thead>
                    <tr>
                      <th>Точка</th>
                      <th className="text-right">Температура ({uT})</th>
                      <th className="text-right">Энтальпия H (кВт, −гор/+хол)</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {pwPoints.map((pt, idx) => (
                      <tr key={idx}>
                        <td className="num">#{idx + 1}</td>
                        <td className="text-right">
                          <input
                            type="number"
                            step="any"
                            className="cad-input w-28 num text-right"
                            value={pt.temperature}
                            onChange={(e) => {
                              const v = Number(e.target.value);
                              setPwPoints((arr) =>
                                arr.map((p, i) => (i === idx ? { ...p, temperature: v } : p))
                              );
                            }}
                          />
                        </td>
                        <td className="text-right">
                          <input
                            type="number"
                            step="any"
                            className="cad-input w-28 num text-right"
                            value={pt.enthalpy}
                            onChange={(e) => {
                              const v = Number(e.target.value);
                              setPwPoints((arr) =>
                                arr.map((p, i) => (i === idx ? { ...p, enthalpy: v } : p))
                              );
                            }}
                          />
                        </td>
                        <td className="text-right">
                          <button
                            className="cad-btn"
                            disabled={pwPoints.length <= 2}
                            onClick={() => setPwPoints((arr) => arr.filter((_, i) => i !== idx))}
                          >
                            <Trash2 size={10} />
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <button
                className="cad-btn"
                onClick={() => {
                  const last = pwPoints[pwPoints.length - 1] ?? { temperature: 100, enthalpy: 100 };
                  setPwPoints((arr) => [
                    ...arr,
                    { temperature: last.temperature + 20, enthalpy: last.enthalpy + 40 },
                  ]);
                }}
              >
                <Plus size={11} /> Добавить точку (T, H)
              </button>
            </div>
          )}

          {/* Heat Transfer & Pinch Parameters */}
          <div
            className="grid grid-cols-3 gap-2.5 pt-2 border-t"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <label>
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                Коэф. теплоотдачи h (кВт/(м²·K))
              </span>
              <input
                type="number"
                step="0.1"
                min="0.01"
                className="cad-input w-full mt-0.5 num"
                value={hStr}
                onChange={(e) => setHStr(e.target.value)}
              />
            </label>
            <label>
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                Инд. ΔT<sub>i</sub>/2 (K, пусто = общ.)
              </span>
              <input
                type="number"
                step="0.5"
                min="0"
                className="cad-input w-full mt-0.5 num"
                placeholder={`${(doc.project.dt_min / 2).toFixed(1)}`}
                value={dtShiftStr}
                onChange={(e) => setDtShiftStr(e.target.value)}
              />
            </label>
            <label>
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                Загрязнение r<sub>f</sub> (м²·K/Вт)
              </span>
              <input
                type="number"
                step="0.0001"
                min="0"
                className="cad-input w-full mt-0.5 num"
                value={rfStr}
                onChange={(e) => setRfStr(e.target.value)}
              />
            </label>
          </div>

          {/* Live Validation & Summary Pill */}
          {preview.error ? (
            <div
              className="px-2.5 py-1.5 rounded-xs border text-[11px]"
              style={{ background: "var(--hot-soft)", borderColor: "var(--danger)", color: "var(--danger)" }}
            >
              ⚠ {preview.error}
            </div>
          ) : (
            <div
              className="px-2.5 py-1.5 rounded-xs border text-[11px] num font-semibold"
              style={{ background: "var(--recovery-soft)", borderColor: "var(--recovery)", color: "var(--recovery)" }}
            >
              ✓ {preview.summary}
            </div>
          )}

          {/* Live list of already-added streams in current project (when authoring new streams) */}
          {existing === null && doc.project.streams.length > 0 && (
            <div
              className="border rounded-xs p-2 space-y-1 max-h-32 overflow-auto"
              style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
            >
              <div className="text-[10.5px] font-semibold" style={{ color: "var(--text-secondary)" }}>
                Потоки в проекте «{doc.title}» ({doc.project.streams.length}):
              </div>
              <div className="flex flex-wrap gap-1.5">
                {doc.project.streams.map((st) => {
                  const hot = streamKind(st) === "Hot";
                  return (
                    <span
                      key={st.id}
                      className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded-xs border text-[10.5px] num"
                      style={{
                        background: hot ? "var(--hot-soft)" : "var(--cold-soft)",
                        borderColor: hot ? "var(--hot)" : "var(--cold)",
                        color: hot ? "var(--hot)" : "var(--cold)",
                      }}
                    >
                      <b>{hot ? "H" : "C"}{st.id}</b>
                      <span style={{ color: "var(--text-main)" }}>{st.name.slice(0, 18)}</span>
                      <span>
                        {streamTs(st).toFixed(0)}→{streamTt(st).toFixed(0)}{uT} ({streamDh(st) > 0 ? "+" : ""}
                        {streamDh(st).toFixed(0)} кВт)
                      </span>
                      {onDeleteStream && (
                        <button
                          className="ml-0.5 hover:opacity-70"
                          title="Удалить поток"
                          onClick={() => onDeleteStream(st.id)}
                        >
                          <X size={10} />
                        </button>
                      )}
                    </span>
                  );
                })}
              </div>
            </div>
          )}

          {/* Footer Buttons */}
          <div
            className="pt-2 border-t flex items-center justify-between gap-2"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <button className="cad-btn" onClick={onClose}>
              {existing === null && doc.project.streams.length > 0 ? "Готово — к расчёту" : "Закрыть"}
            </button>
            <div className="flex items-center gap-2">
              {existing === null && (
                <button
                  className="cad-btn cad-btn-primary"
                  disabled={!preview.stream}
                  onClick={() => handleCommit(true)}
                >
                  <Plus size={12} /> Добавить и ещё один (Enter)
                </button>
              )}
              <button
                className={existing ? "cad-btn cad-btn-primary" : "cad-btn"}
                disabled={!preview.stream}
                onClick={() => handleCommit(false)}
              >
                {existing ? "Сохранить изменения" : "Добавить и закрыть"}
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
