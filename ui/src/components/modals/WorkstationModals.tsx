import React, { useEffect, useRef, useState } from "react";
import { Check, Download, GitFork, Plus, Trash2, X } from "lucide-react";
import {
  estimateCostCorrelation,
  estimateHtc,
  generateReport,
  getCostCatalog,
  saveExportedText,
  verifyExchangerThermal,
} from "../../api/tauriBridge";
import {
  defaultPhysicalProps,
  type CostCatalogResponse,
  type CostCorrelationEstimate,
  type GeneratedReport,
  type HtcEstimate,
  type PhysicalProperties,
  type PlaceExchangerRequest,
  type ReportSections,
  type ThermalVerificationInput,
  type ThermalVerificationResult,
  type WorkspaceAnalysis,
  type WorkspaceDocument,
} from "../../types/hint";

const HTC_LABELS = [
  "0. Вынужденная конвекция внутри трубы",
  "1. Вынужденная конвекция снаружи трубы",
  "2. Конденсация внутри трубы",
  "3. Кипение (Форстер–Зубер)",
  "4. Оребрённый теплообменник",
  "5. Пластинчатый теплообменник",
  "6. Труба в трубе (кольцевой канал)",
  "7. Конвекция внутри змеевика",
  "8. Конвекция снаружи змеевика",
  "9. Аппарат с рубашкой и мешалкой",
];

const ModalShell: React.FC<{
  title: string;
  widthClass?: string;
  onClose: () => void;
  children: React.ReactNode;
}> = ({ title, widthClass = "max-w-3xl", onClose, children }) => {
  const backdropDownRef = useRef(false);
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
        className={`w-full ${widthClass} max-h-[88vh] flex flex-col border rounded-xl shadow-2xl overflow-hidden`}
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
      >
        <div
          className="studio-header flex items-center justify-between px-4 py-2.5 border-b"
          style={{ borderColor: "var(--border)" }}
        >
          <span className="font-semibold text-[12.5px]">{title}</span>
          <button type="button" className="cad-btn-ghost w-7 h-7 justify-center px-0" onClick={onClose}>
            <X size={14} />
          </button>
        </div>
        <div className="flex-1 overflow-auto p-4">{children}</div>
      </div>
    </div>
  );
};

/* ============================================================================
 * 1. HTC WIZARD MODAL (ALL 10 HINT CORRELATIONS + 20 PHYSICAL PROPERTIES)
 * ========================================================================== */
export const HtcWizardModal: React.FC<{
  analysis: WorkspaceAnalysis;
  streamId: number;
  onClose: () => void;
  onApply: (streamId: number, hKw: number, props: PhysicalProperties, corrIdx: number) => void;
}> = ({ analysis, streamId, onClose, onApply }) => {
  const stream = analysis.document.project.streams.find((s) => s.id === streamId);
  const [corrIdx, setCorrIdx] = useState(stream?.htc_correlation_id ?? 0);
  const [props, setProps] = useState<PhysicalProperties>(
    stream?.physical_props ?? defaultPhysicalProps()
  );
  const [est, setEst] = useState<HtcEstimate | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    setErr(null);
    estimateHtc(corrIdx, props)
      .then(setEst)
      .catch((e) => {
        setEst(null);
        setErr(String(e));
      });
  }, [corrIdx, props]);

  const fields: [keyof PhysicalProperties, string][] = [
    ["thermal_conductivity", "Теплопроводность k (Вт/м·К)"],
    ["viscosity", "Вязкость μ (кг/м·с)"],
    ["density", "Плотность ρ (кг/м³)"],
    ["liquid_density", "Плотность жидкости ρ_L"],
    ["vapour_density", "Плотность пара ρ_V"],
    ["heat_capacity", "Теплоёмкость c_p (Дж/кг·К)"],
    ["velocity", "Скорость u (м/с)"],
    ["tube_diameter", "Диаметр трубы D (м)"],
    ["heat_of_vaporization", "Теплота испарения H_v (Дж/кг)"],
    ["surface_tension", "Поверхн. натяжение σ (Н/м)"],
    ["fin_height", "Высота ребра l_F (м)"],
    ["fin_thickness", "Толщина ребра t_F (м)"],
    ["fin_pitch", "Шаг рёбер p_F (м)"],
    ["inside_diameter", "Внутр. диаметр D_i (м)"],
    ["outside_diameter", "Наружн. диаметр D_o (м)"],
    ["vessel_diameter", "Диаметр аппарата D_v (м)"],
    ["coil_diameter", "Диаметр змеевика D_c (м)"],
    ["agitator_diameter", "Диаметр мешалки L (м)"],
    ["rotational_speed", "Обороты мешалки N (Гц)"],
    ["plate_pitch", "Шаг пластин P_P (м)"],
  ];

  return (
    <ModalShell title={`Мастер оценки коэффициента теплоотдачи h — Поток S${streamId}`} onClose={onClose}>
      <div className="space-y-3 text-[11.5px]">
        <div>
          <label className="block mb-1 font-semibold">Корреляция теплоотдачи (HINT 2.2):</label>
          <select
            className="cad-input w-full"
            value={corrIdx}
            onChange={(e) => setCorrIdx(Number(e.target.value))}
          >
            {HTC_LABELS.map((lbl, i) => (
              <option key={i} value={i}>{lbl}</option>
            ))}
          </select>
          {est && (
            <div className="mt-1 px-2 py-1 rounded-xs num text-[11px]" style={{ background: "var(--bg-chrome)" }}>
              {est.formula}
            </div>
          )}
        </div>

        <div className="grid grid-cols-2 md:grid-cols-4 gap-2">
          {fields.map(([k, lbl]) => (
            <label key={k} className="block">
              <span className="block text-[10px] truncate" style={{ color: "var(--text-muted)" }} title={lbl}>
                {lbl}
              </span>
              <input
                type="number"
                step="any"
                className="cad-input w-full num"
                value={props[k]}
                onChange={(e) => setProps((p) => ({ ...p, [k]: Number(e.target.value) }))}
              />
            </label>
          ))}
        </div>

        {err && <div style={{ color: "var(--danger)" }}>{err}</div>}
        {est && (
          <div
            className="border rounded-xs p-2.5 flex flex-wrap items-center justify-between gap-2"
            style={{ background: "var(--recovery-soft)", borderColor: "var(--recovery)" }}
          >
            <div className="flex gap-4 num">
              {est.re !== null && <span>Re = <b>{est.re.toFixed(0)}</b></span>}
              {est.pr !== null && <span>Pr = <b>{est.pr.toFixed(2)}</b></span>}
              {est.nu !== null && <span>Nu = <b>{est.nu.toFixed(1)}</b></span>}
              <span>h = <b>{est.h_w_m2k.toFixed(1)} Вт/(м²·К)</b></span>
              <span style={{ color: "var(--recovery)" }}>
                <b>{est.h_kw_m2k.toFixed(4)} кВт/(м²·К)</b>
              </span>
            </div>
            <button
              className="cad-btn cad-btn-primary"
              onClick={() => {
                onApply(streamId, Number(est.h_kw_m2k.toFixed(4)), props, corrIdx);
                onClose();
              }}
            >
              <Check size={12} /> Применить h к потоку
            </button>
          </div>
        )}
      </div>
    </ModalShell>
  );
};

/* ============================================================================
 * 2. REFINERY THERMAL VERIFICATION MODAL (WALL + FOULING + HEAT LOSS)
 * ========================================================================== */
export const ThermalVerifyModal: React.FC<{
  analysis: WorkspaceAnalysis;
  exchangerId: number;
  onClose: () => void;
}> = ({ analysis, exchangerId, onClose }) => {
  const hx = analysis.document.exchangers.find((e) => e.id === exchangerId);
  const [inp, setInp] = useState<ThermalVerificationInput>({
    duty_kw: hx?.duty ?? 1000,
    t_hot_in: hx?.t_hot_in ?? 160,
    t_hot_out: hx?.t_hot_out ?? 140,
    t_cold_in: hx?.t_cold_in ?? 132.9,
    t_cold_out: hx?.t_cold_out ?? 132.9,
    alpha_hot_w_m2k: 1200,
    alpha_cold_w_m2k: 2500,
    fouling_hot_m2k_per_w: 1 / 2900,
    fouling_cold_m2k_per_w: 1 / 1860,
    wall_thickness_m: 0.0025,
    wall_conductivity_w_mk: 46.5,
    heat_loss_fraction: 0.05,
    shells: hx?.shells ?? 1,
    installed_area_m2: null,
  });
  const [res, setRes] = useState<ThermalVerificationResult | null>(null);

  useEffect(() => {
    verifyExchangerThermal(inp).then(setRes).catch(() => setRes(null));
  }, [inp]);

  return (
    <ModalShell title={`Поверочный тепловой расчёт ТО E${exchangerId} (методика НПЗ: стенка + загрязнения)`} onClose={onClose}>
      <div className="space-y-3 text-[11.5px]">
        <div className="grid grid-cols-2 md:grid-cols-4 gap-2">
          {[
            ["alpha_hot_w_m2k", "α горяч. (Вт/м²К)"],
            ["alpha_cold_w_m2k", "α холод. (Вт/м²К)"],
            ["fouling_hot_m2k_per_w", "Загрязн. r_гор (м²К/Вт)"],
            ["fouling_cold_m2k_per_w", "Загрязн. r_хол (м²К/Вт)"],
            ["wall_thickness_m", "Толщина стенки δ (м)"],
            ["wall_conductivity_w_mk", "λ стенки (Вт/м·К, 09Г2С=46.5)"],
            ["heat_loss_fraction", "Потери тепла (0.05 = 5%)"],
            ["shells", "Число корпусов 1–2"],
          ].map(([k, lbl]) => (
            <label key={k}>
              <span className="block text-[10px]" style={{ color: "var(--text-muted)" }}>{lbl}</span>
              <input
                type="number"
                step="any"
                className="cad-input w-full num"
                value={inp[k as keyof ThermalVerificationInput] as number}
                onChange={(e) => setInp((p) => ({ ...p, [k]: Number(e.target.value) }))}
              />
            </label>
          ))}
        </div>

        {res && (
          <div className="border rounded-xs p-3 grid grid-cols-2 md:grid-cols-4 gap-2.5 num" style={{ background: "var(--bg-panel)", borderColor: "var(--border)" }}>
            <div><div className="text-[10px]" style={{ color: "var(--text-muted)" }}>Q расч. (с потерями)</div><b>{res.design_duty_kw.toFixed(1)} кВт</b></div>
            <div><div className="text-[10px]" style={{ color: "var(--text-muted)" }}>U чистый / грязный</div><b>{res.u_clean_w_m2k.toFixed(0)} / {res.u_dirty_w_m2k.toFixed(0)} Вт/м²К</b></div>
            <div><div className="text-[10px]" style={{ color: "var(--text-muted)" }}>R / P</div><b>{res.r_param.toFixed(3)} / {res.p_param.toFixed(3)}</b></div>
            <div><div className="text-[10px]" style={{ color: "var(--text-muted)" }}>ΔT_LM / F_T</div><b>{res.dt_lm?.toFixed(2) ?? "—"} K / {res.ft_factor?.toFixed(3) ?? "—"}</b></div>
            <div><div className="text-[10px]" style={{ color: "var(--text-muted)" }}>Мин. секций (X_P=0.9)</div><b>{res.min_shells_1_2} шт.</b></div>
            <div><div className="text-[10px]" style={{ color: "var(--text-muted)" }}>Требуемая площадь A</div><b style={{ color: "var(--accent)" }}>{res.required_area_m2?.toFixed(2) ?? "—"} м²</b></div>
            <div><div className="text-[10px]" style={{ color: "var(--text-muted)" }}>Сопротивление 1/U</div><b>{res.total_resistance_m2k_per_w.toFixed(5)}</b></div>
            <div><div className="text-[10px]" style={{ color: "var(--text-muted)" }}>U (HINT ед.)</div><b>{res.u_dirty_kw_m2k.toFixed(4)} кВт/м²К</b></div>
          </div>
        )}
      </div>
    </ModalShell>
  );
};

/* ============================================================================
 * 3. COST CORRELATION WIZARD & LANG FACTOR MODAL (HINT 306–308 & 267)
 * ========================================================================== */
export const CostAndLangModal: React.FC<{
  targetStreamId: number | null;
  onClose: () => void;
  onApplyCost: (targetStreamId: number | null, a: number, b: number, c: number) => void;
  onApplyLang: (langFactor: number) => void;
}> = ({ targetStreamId, onClose, onApplyCost, onApplyLang }) => {
  const [cat, setCat] = useState<CostCatalogResponse | null>(null);
  const [eqId, setEqId] = useState("default_st");
  const [matId, setMatId] = useState("cs");
  const [presId, setPresId] = useState("150");
  const [cepci, setCepci] = useState(390.6);
  const [areaText, setAreaText] = useState("");
  const [calc, setCalc] = useState<CostCorrelationEstimate | null>(null);
  const [langType, setLangType] = useState<"fluids" | "fs" | "solids">("fluids");

  useEffect(() => {
    getCostCatalog().then(setCat).catch(() => {});
  }, []);

  useEffect(() => {
    const parsedArea = areaText.trim() === "" ? null : Number(areaText);
    const validArea = parsedArea !== null && Number.isFinite(parsedArea) && parsedArea > 0 ? parsedArea : null;
    estimateCostCorrelation(eqId, matId, presId, cepci, validArea)
      .then(setCalc)
      .catch(() => setCalc(null));
  }, [eqId, matId, presId, cepci, areaText]);

  const activeLang = cat
    ? langType === "fluids"
      ? cat.lang_fluids
      : langType === "fs"
      ? cat.lang_fluids_solids
      : cat.lang_solids
    : null;

  return (
    <ModalShell
      title={targetStreamId ? `Мастер стоимости для потока S${targetStreamId}` : "Мастер корреляций стоимости (CEPCI 1999) и Коэффициент Ланга"}
      widthClass="max-w-4xl"
      onClose={onClose}
    >
      {cat && (
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4 text-[11.5px]">
          {/* Left: Cost Correlation Wizard */}
          <div className="space-y-2.5">
            <div className="font-semibold text-[12px]">Оценка корреляции C = a + b·A^c</div>
            <label className="block">
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                Тип аппарата (22 точных типа HINT 2.2 + доп.):
              </span>
              <select className="cad-input w-full" value={eqId} onChange={(e) => setEqId(e.target.value)}>
                {cat.equipment.map((e) => (
                  <option key={e.id} value={e.id}>
                    {e.hint_index !== null ? `[${e.hint_index}] ` : "[+] "}
                    {e.name_ru} (
                    {e.area_max_m2 > 0 ? `${e.area_min_m2}–${e.area_max_m2} м²` : "без ограничений"})
                  </option>
                ))}
              </select>
            </label>
            <label className="block">
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                Материал конструкции (33 материала HINT, F_M,base):
              </span>
              <select className="cad-input w-full" value={matId} onChange={(e) => setMatId(e.target.value)}>
                {cat.materials.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.name_ru} (F_M,base = {m.factor.toFixed(2)})
                  </option>
                ))}
              </select>
            </label>
            <div className="grid grid-cols-3 gap-2">
              <label>
                <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>Давление (F_P):</span>
                <select className="cad-input w-full" value={presId} onChange={(e) => setPresId(e.target.value)}>
                  {cat.pressures.map((p) => (
                    <option key={p.id} value={p.id}>{p.label} (×{p.factor.toFixed(2)})</option>
                  ))}
                </select>
              </label>
              <label>
                <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                  CEPCI (база {cat.cepci_base}):
                </span>
                <input
                  type="number"
                  step="0.1"
                  className="cad-input w-full num"
                  value={cepci}
                  onChange={(e) => setCepci(Number(e.target.value))}
                />
              </label>
              <label>
                <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                  Опорная A (м², опц.):
                </span>
                <input
                  type="number"
                  step="1"
                  min={0}
                  placeholder="поток (б/п)"
                  className="cad-input w-full num"
                  value={areaText}
                  onChange={(e) => setAreaText(e.target.value)}
                />
              </label>
            </div>
            {calc && (
              <div className="border rounded-xs p-2.5 space-y-2" style={{ background: "var(--bg-panel)", borderColor: "var(--border)" }}>
                <div className="num text-[12px]">
                  C ($) = <b>{calc.correlation.a.toFixed(2)}</b> + <b>{calc.correlation.b.toFixed(2)}</b> · A
                  <sup><b>{calc.correlation.c.toFixed(3)}</b></sup>
                </div>
                <div className="grid grid-cols-3 gap-1.5 text-[10.5px] num" style={{ color: "var(--text-muted)" }}>
                  <div>F_M,eff = <b>{calc.fm_effective.toFixed(3)}</b></div>
                  <div>F_P = <b>{calc.fp.toFixed(2)}</b></div>
                  <div>CEPCI = <b>×{calc.cepci_ratio.toFixed(3)}</b></div>
                </div>
                {calc.area_warning && (
                  <div
                    className="text-[10.5px] px-2 py-1 rounded-xs border"
                    style={{ background: "rgba(217, 119, 6, 0.12)", borderColor: "var(--pinch)", color: "var(--pinch)" }}
                  >
                    ⚠ {calc.area_warning}
                  </div>
                )}
                <button
                  className="cad-btn cad-btn-primary w-full justify-center"
                  onClick={() => {
                    onApplyCost(
                      targetStreamId,
                      Number(calc.correlation.a.toFixed(2)),
                      Number(calc.correlation.b.toFixed(2)),
                      Number(calc.correlation.c.toFixed(3))
                    );
                    onClose();
                  }}
                >
                  <Check size={12} /> Применить корреляцию
                </button>
              </div>
            )}
          </div>

          {/* Right: Lang Factor Table (HINT Dialog 267) */}
          <div className="space-y-2">
            <div className="font-semibold text-[12px]">Коэффициент Ланга (HINT Dialog 267)</div>
            <div className="grid grid-cols-3 gap-1">
              <button className={`cad-btn justify-center ${langType === "fluids" ? "cad-btn-active" : ""}`} onClick={() => setLangType("fluids")}>
                Жидкости (3.40)
              </button>
              <button className={`cad-btn justify-center ${langType === "fs" ? "cad-btn-active" : ""}`} onClick={() => setLangType("fs")}>
                Смеш. (3.15)
              </button>
              <button className={`cad-btn justify-center ${langType === "solids" ? "cad-btn-active" : ""}`} onClick={() => setLangType("solids")}>
                Твёрдые (2.80)
              </button>
            </div>
            {activeLang && (
              <>
                <table className="cad-table">
                  <thead>
                    <tr>
                      <th>Статья капитальных затрат</th>
                      <th className="text-right">Доля</th>
                    </tr>
                  </thead>
                  <tbody>
                    {activeLang.items.map((it) => (
                      <tr key={it.key}>
                        <td>{it.label_ru}</td>
                        <td className="num text-right">{it.factor.toFixed(2)}</td>
                      </tr>
                    ))}
                    <tr className="font-bold">
                      <td>ИТОГО (Lang Factor)</td>
                      <td className="num text-right">{activeLang.total.toFixed(2)}</td>
                    </tr>
                  </tbody>
                </table>
                <button
                  className="cad-btn cad-btn-primary w-full justify-center"
                  onClick={() => {
                    onApplyLang(Number(activeLang.total.toFixed(2)));
                    onClose();
                  }}
                >
                  <Check size={12} /> Установить Lang Factor = {activeLang.total.toFixed(2)}
                </button>
              </>
            )}
          </div>
        </div>
      )}
    </ModalShell>
  );
};

/* ============================================================================
 * 4. FEASIBILITY ASSISTANT MODAL (CLICK TO PLACE MATCH!)
 * ========================================================================== */
export const FeasibilityModal: React.FC<{
  analysis: WorkspaceAnalysis;
  onClose: () => void;
  onPlaceExchanger: (req: PlaceExchangerRequest) => Promise<void>;
  onOpenSplitModal: (streamId: number, initialTFrom?: number | null) => void;
}> = ({ analysis, onClose, onPlaceExchanger, onOpenSplitModal }) => {
  const { feasibility, document: doc, pinch } = analysis;
  const [msg, setMsg] = useState<string | null>(null);
  const tpHot =
    pinch.pinch_temperatures_shifted[0] !== undefined
      ? pinch.pinch_temperatures_shifted[0] + pinch.dt_min / 2
      : null;
  const tpCold =
    pinch.pinch_temperatures_shifted[0] !== undefined
      ? pinch.pinch_temperatures_shifted[0] - pinch.dt_min / 2
      : null;

  const quickMatch = async (side: "Above" | "Below", hotId: number, coldId: number) => {
    setMsg(null);
    try {
      const nextNum = doc.exchangers.reduce((m, x) => Math.max(m, x.id), 0) + 1;
      await onPlaceExchanger({
        name: `E${nextNum} (H${hotId}-C${coldId})`,
        mode: side === "Above" ? "AbovePinch" : "BelowPinch",
        hot: { ProcessStream: { stream_id: hotId, branch: null } },
        cold: { ProcessStream: { stream_id: coldId, branch: null } },
        t_hot_anchor: null,
        t_cold_anchor: null,
        spec: "TickOff",
        shells: 1,
      });
      setMsg(`✓ Установлен ТО E${nextNum}: H${hotId} ↔ C${coldId} (Tick-Off)`);
    } catch (e) {
      setMsg(`Ошибка: ${String(e)}`);
    }
  };

  return (
    <ModalShell
      title="Помощник реализуемости на пинче (PDM — клик «+ ТО» ставит матч, двойной клик по H/C открывает сплит)"
      widthClass="max-w-4xl"
      onClose={onClose}
    >
      <div className="space-y-3 text-[11.5px]">
        {msg && (
          <div className="p-2 rounded-xs border font-semibold" style={{ background: "var(--recovery-soft)", borderColor: "var(--recovery)" }}>
            {msg}
          </div>
        )}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          {[feasibility.above, feasibility.below].map((side) => (
            <div key={side.side} className="border rounded-xs p-2.5 space-y-2" style={{ borderColor: "var(--border)" }}>
              <div className="flex items-center justify-between">
                <span className="font-bold">
                  {side.side === "Above" ? "ВЫШЕ ПИНЧА (N_H ≤ N_C, CP_H ≤ CP_C)" : "НИЖЕ ПИНЧА (N_H ≥ N_C, CP_H ≥ CP_C)"}
                </span>
                <span
                  className="text-[10.5px] font-bold"
                  style={{ color: side.count_criterion_met ? "var(--recovery)" : "var(--danger)" }}
                >
                  {side.count_criterion_met ? "✓ N OK" : "⚠ Нужен сплит"}
                </span>
              </div>
              {side.split_recommendation && (
                <div className="p-1.5 rounded-xs text-[10.5px]" style={{ background: "var(--pinch-soft)", color: "var(--pinch)" }}>
                  {side.split_recommendation}
                </div>
              )}
              <table className="cad-table">
                <thead>
                  <tr>
                    <th>Гор. / Хол.</th>
                    <th className="text-right">CP_H</th>
                    <th className="text-right">CP_C</th>
                    <th>Статус</th>
                    <th />
                  </tr>
                </thead>
                <tbody>
                  {side.matches.map((m, idx) => (
                    <tr key={idx}>
                      <td className="num font-semibold">
                        <span
                          className="cursor-pointer underline decoration-dotted hover:opacity-80"
                          style={{ color: "var(--hot)" }}
                          title="Двойной клик — расщепить горячий поток от пинча"
                          onDoubleClick={() => {
                            onClose();
                            onOpenSplitModal(m.hot_stream_id, tpHot);
                          }}
                        >
                          H{m.hot_stream_id}
                        </span>
                        {" ↔ "}
                        <span
                          className="cursor-pointer underline decoration-dotted hover:opacity-80"
                          style={{ color: "var(--cold)" }}
                          title="Двойной клик — расщепить холодный поток от пинча"
                          onDoubleClick={() => {
                            onClose();
                            onOpenSplitModal(m.cold_stream_id, tpCold);
                          }}
                        >
                          C{m.cold_stream_id}
                        </span>
                      </td>
                      <td className="num text-right">{m.hot_mcp !== null ? m.hot_mcp.toFixed(2) : "∞"}</td>
                      <td className="num text-right">{m.cold_mcp !== null ? m.cold_mcp.toFixed(2) : "∞"}</td>
                      <td style={{ color: m.feasible ? "var(--recovery)" : "var(--pinch)" }}>
                        {m.feasible ? "✓ Допустимо" : "⚠ Сплит"}
                      </td>
                      <td className="text-right whitespace-nowrap space-x-1">
                        {!m.feasible && (
                          <button
                            className="cad-btn"
                            title="Расщепить поток по правилу CP"
                            onClick={() => {
                              onClose();
                              const targetId = side.side === "Above" ? m.hot_stream_id : m.cold_stream_id;
                              const tPinch = side.side === "Above" ? tpHot : tpCold;
                              onOpenSplitModal(targetId, tPinch);
                            }}
                          >
                            <GitFork size={11} />
                          </button>
                        )}
                        <button
                          className={`cad-btn ${m.feasible ? "cad-btn-primary" : ""}`}
                          onClick={() => quickMatch(side.side, m.hot_stream_id, m.cold_stream_id)}
                        >
                          + ТО
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ))}
        </div>
      </div>
    </ModalShell>
  );
};

/* ============================================================================
 * 5. INTEGRITY AREAS MODAL
 * ========================================================================== */
export const IntegrityAreasModal: React.FC<{
  analysis: WorkspaceAnalysis;
  onClose: () => void;
  onUpdateDocument: (updater: (doc: WorkspaceDocument) => WorkspaceDocument) => void;
}> = ({ analysis, onClose, onUpdateDocument }) => {
  const { document: doc } = analysis;
  const [name, setName] = useState("Цех 1");
  const [color, setColor] = useState("#2563eb");

  const createArea = () => {
    const nextId = doc.integrity_areas.reduce((m, a) => Math.max(m, a.id), 0) + 1;
    onUpdateDocument((d) => ({
      ...d,
      integrity_areas: [...d.integrity_areas, { id: nextId, name, color, stream_ids: [] }],
    }));
    setName(`Цех ${nextId + 1}`);
  };

  const toggleStreamInArea = (areaId: number, streamId: number) => {
    onUpdateDocument((d) => ({
      ...d,
      integrity_areas: d.integrity_areas.map((a) => {
        if (a.id !== areaId) return a;
        const has = a.stream_ids.includes(streamId);
        return {
          ...a,
          stream_ids: has ? a.stream_ids.filter((id) => id !== streamId) : [...a.stream_ids, streamId],
        };
      }),
    }));
  };

  return (
    <ModalShell title="Зоны целостности (Integrity Areas — HINT Dialog 227)" onClose={onClose}>
      <div className="space-y-3 text-[11.5px]">
        <div className="flex items-center gap-2">
          <input className="cad-input flex-1" value={name} onChange={(e) => setName(e.target.value)} placeholder="Название участка" />
          <input type="color" value={color} onChange={(e) => setColor(e.target.value)} className="h-7 w-9 cursor-pointer" />
          <button className="cad-btn cad-btn-primary" onClick={createArea}>
            <Plus size={12} /> Создать зону
          </button>
        </div>

        {doc.integrity_areas.map((area) => (
          <div key={area.id} className="border rounded-xs p-2.5 space-y-2" style={{ borderColor: area.color }}>
            <div className="flex items-center justify-between">
              <span className="font-bold flex items-center gap-2">
                <span className="w-3 h-3 rounded-xs" style={{ background: area.color }} />
                {area.name} ({area.stream_ids.length} потоков)
              </span>
              <button
                className="cad-btn"
                onClick={() =>
                  onUpdateDocument((d) => ({
                    ...d,
                    integrity_areas: d.integrity_areas.filter((a) => a.id !== area.id),
                    active_integrity_area_ids: d.active_integrity_area_ids.filter((id) => id !== area.id),
                  }))
                }
              >
                <Trash2 size={11} />
              </button>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {doc.project.streams.map((s) => {
                const inside = area.stream_ids.includes(s.id);
                return (
                  <button
                    key={s.id}
                    className={`cad-btn ${inside ? "cad-btn-active" : ""}`}
                    onClick={() => toggleStreamInArea(area.id, s.id)}
                  >
                    S{s.id} {s.name.slice(0, 12)}
                  </button>
                );
              })}
            </div>
          </div>
        ))}
      </div>
    </ModalShell>
  );
};

/* ============================================================================
 * 6. ENGINEERING REPORT MODAL (HTML + MARKDOWN)
 * ========================================================================== */
export const ReportModal: React.FC<{
  analysis: WorkspaceAnalysis;
  onClose: () => void;
}> = ({ analysis, onClose }) => {
  const [sections, setSections] = useState<ReportSections>({
    include_streams: true,
    include_cascade_and_targets: true,
    include_utilities: true,
    include_exchangers_and_rpa: true,
    include_loops_and_disturbances: true,
    include_exergy: true,
  });
  const [report, setReport] = useState<GeneratedReport | null>(null);

  useEffect(() => {
    generateReport(analysis.document, sections).then(setReport).catch(() => {});
  }, [analysis.document, sections]);

  return (
    <ModalShell title="Генератор инженерного отчёта (HTML / Markdown)" widthClass="max-w-5xl" onClose={onClose}>
      <div className="space-y-3 text-[11.5px]">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap gap-3">
            {(
              [
                ["include_streams", "Потоки"],
                ["include_cascade_and_targets", "Каскад и цели"],
                ["include_utilities", "Утилиты"],
                ["include_exchangers_and_rpa", "ТО и RPA"],
                ["include_loops_and_disturbances", "Петли и возмущения"],
                ["include_exergy", "Эксергия"],
              ] as [keyof ReportSections, string][]
            ).map(([k, lbl]) => (
              <label key={k} className="inline-flex items-center gap-1 cursor-pointer">
                <input
                  type="checkbox"
                  checked={sections[k]}
                  onChange={(e) => setSections((s) => ({ ...s, [k]: e.target.checked }))}
                />
                {lbl}
              </label>
            ))}
          </div>
          {report && (
            <div className="flex gap-1.5">
              <button
                className="cad-btn cad-btn-primary"
                onClick={() =>
                  saveExportedText(
                    `${analysis.document.title.replace(/\.int$/i, "")}_report.html`,
                    "HTML Отчёт",
                    "html",
                    report.html
                  )
                }
              >
                <Download size={12} /> Сохранить HTML
              </button>
              <button
                className="cad-btn"
                onClick={() =>
                  saveExportedText(
                    `${analysis.document.title.replace(/\.int$/i, "")}_report.md`,
                    "Markdown Отчёт",
                    "md",
                    report.markdown
                  )
                }
              >
                <Download size={12} /> Сохранить MD
              </button>
            </div>
          )}
        </div>

        {report && (
          <iframe
            title="Предпросмотр отчёта"
            srcDoc={report.html}
            className="w-full h-[55vh] border rounded-xs bg-white"
            style={{ borderColor: "var(--border)" }}
          />
        )}
      </div>
    </ModalShell>
  );
};
