import React, { useEffect, useMemo, useRef, useState } from "react";
import { AlertTriangle, Check, CheckCircle2, SlidersHorizontal, X } from "lucide-react";
import { previewParametricExchanger } from "../../api/tauriBridge";
import {
  formatIssueCode,
  streamDh,
  streamKind,
  streamTs,
  streamTt,
  type ExchangerSide,
  type ExchangerSpecMode,
  type HeatExchanger,
  type ParametricExchangerSpec,
  type ParametricPreviewResult,
  type PlaceParametricExchangerRequest,
  type TempEndpointSpec,
  type WorkspaceAnalysis,
} from "../../types/hint";

interface ExchangerSpecModalProps {
  analysis: WorkspaceAnalysis;
  /** Non-null when editing an existing exchanger. */
  exchangerId: number | null;
  /** Optional initial hot/cold sides when launched from Grid Diagram Connect tool. */
  initialHot?: ExchangerSide;
  initialCold?: ExchangerSide;
  onClose: () => void;
  onSubmit: (req: PlaceParametricExchangerRequest) => Promise<void>;
}

type EndpointKind = "Calculated" | "StreamBoundary" | "UserValue" | "Pinch" | "LinkedExchanger";

function endpointKindOf(ep: TempEndpointSpec): EndpointKind {
  if (ep === "Calculated") return "Calculated";
  if (ep === "StreamBoundary") return "StreamBoundary";
  if ("UserValue" in ep) return "UserValue";
  if ("Pinch" in ep) return "Pinch";
  return "LinkedExchanger";
}

function sideKey(side: ExchangerSide): string {
  if ("ProcessStream" in side) {
    return `S:${side.ProcessStream.stream_id}:${side.ProcessStream.branch ?? "all"}`;
  }
  return `U:${side.Utility.utility_id}`;
}

function parseSideKey(key: string): ExchangerSide {
  const parts = key.split(":");
  if (parts[0] === "U") {
    return { Utility: { utility_id: Number(parts[1]) } };
  }
  return {
    ProcessStream: {
      stream_id: Number(parts[1]),
      branch: parts[2] === "all" ? null : Number(parts[2]),
    },
  };
}

export const ExchangerSpecModal: React.FC<ExchangerSpecModalProps> = ({
  analysis,
  exchangerId,
  initialHot,
  initialCold,
  onClose,
  onSubmit,
}) => {
  const { document: doc, pinch, utility_placement } = analysis;
  const uT = doc.project.temperature_scale === "Kelvin" ? "K" : "°C";
  const existingHx: HeatExchanger | null =
    exchangerId !== null ? doc.exchangers.find((e) => e.id === exchangerId) ?? null : null;

  // Build available hot & cold side options (process streams + split branches + utilities)
  const hotOptions = useMemo(() => {
    const opts: { key: string; side: ExchangerSide; label: string; ts: number; tt: number; isUtil: boolean }[] = [];
    for (const s of doc.project.streams) {
      if (streamKind(s) !== "Hot") continue;
      const sp = doc.splits.find((x) => x.stream_id === s.id);
      if (sp && sp.fractions.length >= 2) {
        sp.fractions.forEach((f, bi) => {
          const side: ExchangerSide = { ProcessStream: { stream_id: s.id, branch: bi } };
          opts.push({
            key: sideKey(side),
            side,
            label: `H${s.id} [ветвь ${bi + 1}: ${(f * 100).toFixed(0)}%] ${s.name}`,
            ts: streamTs(s),
            tt: streamTt(s),
            isUtil: false,
          });
        });
      } else {
        const side: ExchangerSide = { ProcessStream: { stream_id: s.id, branch: null } };
        opts.push({
          key: sideKey(side),
          side,
          label: `H${s.id} ${s.name} (${streamTs(s).toFixed(1)} → ${streamTt(s).toFixed(1)} ${uT})`,
          ts: streamTs(s),
          tt: streamTt(s),
          isUtil: false,
        });
      }
    }
    for (const u of doc.utilities) {
      if (u.kind !== "Hot") continue;
      const side: ExchangerSide = { Utility: { utility_id: u.id } };
      opts.push({
        key: sideKey(side),
        side,
        label: `Утилита U${u.id}: ${u.name} (${u.t_supply.toFixed(1)} → ${u.t_target.toFixed(1)} ${uT})`,
        ts: u.t_supply,
        tt: u.t_target,
        isUtil: true,
      });
    }
    return opts;
  }, [doc, uT]);

  const coldOptions = useMemo(() => {
    const opts: { key: string; side: ExchangerSide; label: string; ts: number; tt: number; isUtil: boolean }[] = [];
    for (const s of doc.project.streams) {
      if (streamKind(s) !== "Cold") continue;
      const sp = doc.splits.find((x) => x.stream_id === s.id);
      if (sp && sp.fractions.length >= 2) {
        sp.fractions.forEach((f, bi) => {
          const side: ExchangerSide = { ProcessStream: { stream_id: s.id, branch: bi } };
          opts.push({
            key: sideKey(side),
            side,
            label: `C${s.id} [ветвь ${bi + 1}: ${(f * 100).toFixed(0)}%] ${s.name}`,
            ts: streamTs(s),
            tt: streamTt(s),
            isUtil: false,
          });
        });
      } else {
        const side: ExchangerSide = { ProcessStream: { stream_id: s.id, branch: null } };
        opts.push({
          key: sideKey(side),
          side,
          label: `C${s.id} ${s.name} (${streamTs(s).toFixed(1)} → ${streamTt(s).toFixed(1)} ${uT})`,
          ts: streamTs(s),
          tt: streamTt(s),
          isUtil: false,
        });
      }
    }
    for (const u of doc.utilities) {
      if (u.kind !== "Cold") continue;
      const side: ExchangerSide = { Utility: { utility_id: u.id } };
      opts.push({
        key: sideKey(side),
        side,
        label: `Утилита U${u.id}: ${u.name} (${u.t_supply.toFixed(1)} → ${u.t_target.toFixed(1)} ${uT})`,
        ts: u.t_supply,
        tt: u.t_target,
        isUtil: true,
      });
    }
    return opts;
  }, [doc, uT]);

  // All pinches (primary + utility pinches)
  const pinchOptions = useMemo(() => {
    const list: { idx: number; label: string; tHot: number; tCold: number }[] = [];
    const seen: number[] = [];
    pinch.pinch_temperatures_shifted.forEach((tSh, i) => {
      seen.push(tSh);
      const tHot = tSh + pinch.dt_min / 2;
      const tCold = tSh - pinch.dt_min / 2;
      list.push({
        idx: list.length,
        label:
          i === 0
            ? `Основной пинч (${tHot.toFixed(1)} / ${tCold.toFixed(1)} ${uT})`
            : `Пинч #${i + 1} (${tHot.toFixed(1)} / ${tCold.toFixed(1)} ${uT})`,
        tHot,
        tCold,
      });
    });
    utility_placement.utility_pinches.forEach((up) => {
      if (!seen.some((p) => Math.abs(p - up.t_shifted) < 1e-3)) {
        seen.push(up.t_shifted);
        list.push({
          idx: list.length,
          label: `Утилитный пинч ${up.utility_name} (${up.t_hot_actual.toFixed(1)} / ${up.t_cold_actual.toFixed(1)} ${uT})`,
          tHot: up.t_hot_actual,
          tCold: up.t_cold_actual,
        });
      }
    });
    return list;
  }, [pinch, utility_placement, uT]);

  const defaultHotSide = existingHx?.hot ?? initialHot ?? hotOptions[0]?.side ?? { Utility: { utility_id: 1 } };
  const defaultColdSide = existingHx?.cold ?? initialCold ?? coldOptions[0]?.side ?? { Utility: { utility_id: 2 } };

  const [hotKey, setHotKey] = useState(sideKey(defaultHotSide));
  const [coldKey, setColdKey] = useState(sideKey(defaultColdSide));
  const [name, setName] = useState(
    existingHx?.name ?? `E${doc.exchangers.length + 1}`
  );
  const [shells, setShells] = useState(existingHx?.shells ?? 0);

  // Build smart initial ParametricExchangerSpec
  const [spec, setSpec] = useState<ParametricExchangerSpec>(() => {
    if (existingHx?.spec) {
      return existingHx.spec;
    }
    if (existingHx) {
      return {
        mode: "UserEnthalpy",
        user_duty: Number(existingHx.duty.toFixed(3)),
        t_hot_in: { UserValue: Number(existingHx.t_hot_in.toFixed(2)) },
        t_hot_out: "Calculated",
        t_cold_in: { UserValue: Number(existingHx.t_cold_in.toFixed(2)) },
        t_cold_out: "Calculated",
      };
    }
    const hotIsUtil = "Utility" in defaultHotSide;
    const coldIsUtil = "Utility" in defaultColdSide;
    const defaultDuty = (() => {
      if ("ProcessStream" in defaultHotSide) {
        const s = doc.project.streams.find((x) => x.id === defaultHotSide.ProcessStream.stream_id);
        if (s) return Math.max(10, Math.round(Math.abs(streamDh(s)) * 0.5));
      }
      if ("ProcessStream" in defaultColdSide) {
        const s = doc.project.streams.find((x) => x.id === defaultColdSide.ProcessStream.stream_id);
        if (s) return Math.max(10, Math.round(Math.abs(streamDh(s)) * 0.5));
      }
      return 100;
    })();
    if (hotIsUtil && !coldIsUtil) {
      return {
        mode: "ExhaustCold",
        user_duty: defaultDuty,
        t_hot_in: "StreamBoundary",
        t_hot_out: "StreamBoundary",
        t_cold_in: "Calculated",
        t_cold_out: "StreamBoundary",
      };
    }
    if (!hotIsUtil && coldIsUtil) {
      return {
        mode: "ExhaustHot",
        user_duty: defaultDuty,
        t_hot_in: "Calculated",
        t_hot_out: "StreamBoundary",
        t_cold_in: "StreamBoundary",
        t_cold_out: "StreamBoundary",
      };
    }
    return {
      mode: "UserEnthalpy",
      user_duty: defaultDuty,
      t_hot_in: "StreamBoundary",
      t_hot_out: "Calculated",
      t_cold_in: "StreamBoundary",
      t_cold_out: "Calculated",
    };
  });

  const hotSide = useMemo(() => parseSideKey(hotKey), [hotKey]);
  const coldSide = useMemo(() => parseSideKey(coldKey), [coldKey]);
  const hotMeta = hotOptions.find((o) => o.key === hotKey);
  const coldMeta = coldOptions.find((o) => o.key === coldKey);
  const hotIsUtil = "Utility" in hotSide;
  const coldIsUtil = "Utility" in coldSide;

  // Linked exchanger candidates on the same stream/branch
  const hotLinkCandidates = useMemo(
    () =>
      doc.exchangers.filter(
        (e) => e.id !== exchangerId && sideKey(e.hot) === hotKey
      ),
    [doc.exchangers, exchangerId, hotKey]
  );
  const coldLinkCandidates = useMemo(
    () =>
      doc.exchangers.filter(
        (e) => e.id !== exchangerId && sideKey(e.cold) === coldKey
      ),
    [doc.exchangers, exchangerId, coldKey]
  );

  // Live Rust preview
  const [preview, setPreview] = useState<ParametricPreviewResult | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  useEffect(() => {
    let cancelled = false;
    const req: PlaceParametricExchangerRequest = {
      exchanger_id: exchangerId,
      name: name.trim() || "E",
      hot: hotSide,
      cold: coldSide,
      spec,
      shells,
    };
    previewParametricExchanger(doc, req)
      .then((res) => {
        if (!cancelled) {
          setPreview(res);
          setPreviewError(null);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setPreview(null);
          setPreviewError(String(err));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [doc, exchangerId, name, hotSide, coldSide, spec, shells]);

  const applyPreset = (preset: "manual3T" | "dutyInlets" | "abovePinch" | "belowPinch") => {
    const hTs = hotMeta?.ts ?? 180;
    const hTt = hotMeta?.tt ?? 80;
    const cTs = coldMeta?.ts ?? 40;
    if (preset === "manual3T") {
      setSpec((cur) => ({
        ...cur,
        mode: "UserTemperatures",
        t_hot_in: hotIsUtil ? "StreamBoundary" : { UserValue: Number(hTs.toFixed(1)) },
        t_hot_out: hotIsUtil
          ? "StreamBoundary"
          : { UserValue: Number(((hTs + hTt) / 2).toFixed(1)) },
        t_cold_in: coldIsUtil ? "StreamBoundary" : { UserValue: Number(cTs.toFixed(1)) },
        t_cold_out: coldIsUtil ? "StreamBoundary" : "Calculated",
      }));
    } else if (preset === "dutyInlets") {
      setSpec((cur) => ({
        ...cur,
        mode: "UserEnthalpy",
        user_duty: cur.user_duty > 0 ? cur.user_duty : 100,
        t_hot_in: "StreamBoundary",
        t_hot_out: hotIsUtil ? "StreamBoundary" : "Calculated",
        t_cold_in: "StreamBoundary",
        t_cold_out: coldIsUtil ? "StreamBoundary" : "Calculated",
      }));
    } else if (preset === "abovePinch") {
      setSpec((cur) => ({
        ...cur,
        mode: !hotIsUtil ? "ExhaustHot" : "ExhaustCold",
        t_hot_in: hotIsUtil ? "StreamBoundary" : "Calculated",
        t_hot_out: hotIsUtil ? "StreamBoundary" : pinchOptions.length > 0 ? { Pinch: 0 } : "StreamBoundary",
        t_cold_in: coldIsUtil ? "StreamBoundary" : pinchOptions.length > 0 ? { Pinch: 0 } : "StreamBoundary",
        t_cold_out: coldIsUtil ? "StreamBoundary" : "Calculated",
      }));
    } else {
      setSpec((cur) => ({
        ...cur,
        mode: !coldIsUtil ? "ExhaustCold" : "ExhaustHot",
        t_hot_in: hotIsUtil ? "StreamBoundary" : pinchOptions.length > 0 ? { Pinch: 0 } : "StreamBoundary",
        t_hot_out: hotIsUtil ? "StreamBoundary" : "Calculated",
        t_cold_in: coldIsUtil ? "StreamBoundary" : "Calculated",
        t_cold_out: coldIsUtil ? "StreamBoundary" : pinchOptions.length > 0 ? { Pinch: 0 } : "StreamBoundary",
      }));
    }
  };

  const renderEndpointCell = (
    label: string,
    field: "t_hot_in" | "t_hot_out" | "t_cold_in" | "t_cold_out",
    isHot: boolean,
    isInlet: boolean,
    isUtil: boolean,
    boundaryTemp: number,
    computedTemp: number | null
  ) => {
    const current = spec[field];
    const kind = endpointKindOf(current);
    const linkCandidates = isHot ? hotLinkCandidates : coldLinkCandidates;

    const setKind = (nextKind: EndpointKind) => {
      let nextVal: TempEndpointSpec = "Calculated";
      if (nextKind === "StreamBoundary") {
        nextVal = "StreamBoundary";
      } else if (nextKind === "UserValue") {
        const seed =
          computedTemp !== null && Number.isFinite(computedTemp)
            ? Number(computedTemp.toFixed(2))
            : Number(boundaryTemp.toFixed(2));
        nextVal = { UserValue: seed };
      } else if (nextKind === "Pinch") {
        nextVal = { Pinch: 0 };
      } else if (nextKind === "LinkedExchanger") {
        nextVal = { LinkedExchanger: linkCandidates[0]?.id ?? 0 };
      }
      setSpec((s) => ({ ...s, [field]: nextVal }));
    };

    return (
      <div
        className="border rounded-xs p-2 space-y-1.5"
        style={{
          background: "var(--bg-panel)",
          borderColor: kind === "Calculated" ? "var(--border)" : isHot ? "var(--hot)" : "var(--cold)",
        }}
      >
        <div className="flex items-center justify-between text-[11px]">
          <span className="font-semibold" style={{ color: isHot ? "var(--hot)" : "var(--cold)" }}>
            {label}
          </span>
          <span className="num text-[10.5px] font-semibold">
            {computedTemp !== null && Number.isFinite(computedTemp)
              ? `→ ${computedTemp.toFixed(2)} ${uT}`
              : "—"}
          </span>
        </div>

        {isUtil ? (
          <div className="text-[10.5px] num py-1" style={{ color: "var(--text-muted)" }}>
            Фиксировано утилитой ({boundaryTemp.toFixed(1)} {uT})
          </div>
        ) : (
          <>
            <select
              className="cad-input w-full text-[11px]"
              value={kind}
              onChange={(e) => setKind(e.target.value as EndpointKind)}
            >
              <option value="Calculated">0. Вычисляемая (по балансу)</option>
              <option value="StreamBoundary">
                1. Граница потока ({isInlet ? `T_нач = ${boundaryTemp.toFixed(1)}` : `T_кон = ${boundaryTemp.toFixed(1)}`} {uT})
              </option>
              <option value="UserValue">2. Ввести число ({uT})</option>
              {pinchOptions.length > 0 && <option value="Pinch">3. Температура пинча</option>}
              {linkCandidates.length > 0 && <option value="LinkedExchanger">4. Как у соседнего ТО №…</option>}
            </select>

            {typeof current === "object" && "UserValue" in current && (
              <div className="flex items-center gap-1.5">
                <input
                  type="number"
                  step="0.5"
                  className="cad-input w-full num"
                  value={current.UserValue}
                  onChange={(e) =>
                    setSpec((s) => ({
                      ...s,
                      [field]: { UserValue: Number(e.target.value) },
                    }))
                  }
                />
                <span className="text-[10.5px] shrink-0" style={{ color: "var(--text-muted)" }}>
                  {uT}
                </span>
              </div>
            )}

            {typeof current === "object" && "Pinch" in current && (
              <select
                className="cad-input w-full text-[10.5px]"
                value={current.Pinch}
                onChange={(e) =>
                  setSpec((s) => ({
                    ...s,
                    [field]: { Pinch: Number(e.target.value) },
                  }))
                }
              >
                {pinchOptions.map((po) => (
                  <option key={po.idx} value={po.idx}>
                    {po.label}
                  </option>
                ))}
              </select>
            )}

            {typeof current === "object" && "LinkedExchanger" in current && (
              <select
                className="cad-input w-full text-[10.5px]"
                value={current.LinkedExchanger}
                onChange={(e) =>
                  setSpec((s) => ({
                    ...s,
                    [field]: { LinkedExchanger: Number(e.target.value) },
                  }))
                }
              >
                {linkCandidates.map((cand) => (
                  <option key={cand.id} value={cand.id}>
                    ТО E{cand.id} ({cand.name}) —{" "}
                    {isHot
                      ? isInlet
                        ? `выход ${cand.t_hot_out.toFixed(1)}`
                        : `вход ${cand.t_hot_in.toFixed(1)}`
                      : isInlet
                      ? `выход ${cand.t_cold_out.toFixed(1)}`
                      : `вход ${cand.t_cold_in.toFixed(1)}`}{" "}
                    {uT}
                  </option>
                ))}
              </select>
            )}
          </>
        )}
      </div>
    );
  };

  const handleConfirm = async () => {
    setSubmitting(true);
    setPreviewError(null);
    try {
      await onSubmit({
        exchanger_id: exchangerId,
        name: name.trim() || `E${doc.exchangers.length + 1}`,
        hot: hotSide,
        cold: coldSide,
        spec,
        shells,
      });
      onClose();
    } catch (err) {
      setPreviewError(String(err));
    } finally {
      setSubmitting(false);
    }
  };

  const hasErrors = preview?.issues.some((i) => i.severity === "Error") ?? false;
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
        className="w-full max-w-3xl max-h-[90vh] flex flex-col border rounded-xl shadow-2xl overflow-hidden"
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
      >
        {/* Header */}
        <div
          className="studio-header px-4 py-2.5 border-b flex items-center justify-between shrink-0"
          style={{ borderColor: "var(--border)" }}
        >
          <span className="font-semibold text-[12.5px] flex items-center gap-1.5">
            <SlidersHorizontal size={13} style={{ color: "var(--accent)" }} />
            {exchangerId !== null
              ? `Спецификация теплообменника E${exchangerId} (HINT Dialog 138)`
              : "Новый теплообменник — Параметрическая спецификация (HINT Dialog 138)"}
          </span>
          <button type="button" className="cad-btn-ghost w-7 h-7 justify-center px-0" onClick={onClose}>
            <X size={14} />
          </button>
        </div>

        {/* Body */}
        <div className="flex-1 overflow-auto p-3.5 space-y-3 text-[11.5px]">
          {/* Row 1: Sides, Name, Shells */}
          <div className="grid grid-cols-1 md:grid-cols-12 gap-2">
            <label className="md:col-span-5">
              <span className="text-[10.5px] font-semibold" style={{ color: "var(--hot)" }}>
                Горячая сторона (поток / утилита):
              </span>
              <select className="cad-input w-full" value={hotKey} onChange={(e) => setHotKey(e.target.value)}>
                {hotOptions.map((o) => (
                  <option key={o.key} value={o.key}>{o.label}</option>
                ))}
              </select>
            </label>
            <label className="md:col-span-5">
              <span className="text-[10.5px] font-semibold" style={{ color: "var(--cold)" }}>
                Холодная сторона (поток / утилита):
              </span>
              <select className="cad-input w-full" value={coldKey} onChange={(e) => setColdKey(e.target.value)}>
                {coldOptions.map((o) => (
                  <option key={o.key} value={o.key}>{o.label}</option>
                ))}
              </select>
            </label>
            <label className="md:col-span-2">
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>Имя / Корп.:</span>
              <div className="flex gap-1">
                <input
                  className="cad-input w-full"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                />
                <input
                  type="number"
                  min={0}
                  max={12}
                  title="Число корпусов 1-2 (0 = противоток 1-1)"
                  className="cad-input w-12 num"
                  value={shells}
                  onChange={(e) => setShells(Math.max(0, Number(e.target.value) || 0))}
                />
              </div>
            </label>
          </div>

          {/* Row 2: Quick Presets */}
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>Быстрые пресеты:</span>
            <button className="cad-btn" onClick={() => applyPreset("manual3T")}>
              Ввести 3 температуры
            </button>
            <button className="cad-btn" onClick={() => applyPreset("dutyInlets")}>
              Задать Q от входов
            </button>
            {pinchOptions.length > 0 && (
              <>
                <button className="cad-btn" onClick={() => applyPreset("abovePinch")}>
                  От пинча вверх (Tick-Off)
                </button>
                <button className="cad-btn" onClick={() => applyPreset("belowPinch")}>
                  От пинча вниз (Tick-Off)
                </button>
              </>
            )}
          </div>

          {/* Row 3: 4 HINT Specification Modes + Duty */}
          <div
            className="grid grid-cols-1 md:grid-cols-12 gap-2 p-2.5 border rounded-xs"
            style={{ background: "var(--bg-panel)", borderColor: "var(--border)" }}
          >
            <label className="md:col-span-8">
              <span className="text-[10.5px] font-semibold" style={{ color: "var(--text-secondary)" }}>
                Тип спецификации (4 режима HINT 2.2):
              </span>
              <select
                className="cad-input w-full"
                value={spec.mode}
                onChange={(e) => setSpec((s) => ({ ...s, mode: e.target.value as ExchangerSpecMode }))}
              >
                <option value="UserEnthalpy">
                  0. Задать тепловую нагрузку Q (User supplied enthalpy)
                </option>
                <option value="UserTemperatures">
                  1. Задать 3 температуры — Q вычисляется (User supplied temperatures)
                </option>
                <option value="ExhaustCold" disabled={coldIsUtil}>
                  2. Завершить холодный поток (Enthalpy to complete cold stream)
                </option>
                <option value="ExhaustHot" disabled={hotIsUtil}>
                  3. Завершить горячий поток (Enthalpy to complete hot stream)
                </option>
              </select>
            </label>
            <label className="md:col-span-4">
              <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                {spec.mode === "UserEnthalpy" ? "Нагрузка Q (кВт, ввод):" : "Нагрузка Q (кВт, расчёт):"}
              </span>
              {spec.mode === "UserEnthalpy" ? (
                <input
                  type="number"
                  step="5"
                  min={0}
                  className="cad-input w-full num font-semibold"
                  value={spec.user_duty}
                  onChange={(e) =>
                    setSpec((s) => ({ ...s, user_duty: Math.max(0, Number(e.target.value) || 0) }))
                  }
                />
              ) : (
                <div
                  className="cad-input w-full num font-semibold"
                  style={{ background: "var(--bg-paper)", color: "var(--accent)" }}
                >
                  {preview && preview.is_solved ? `${preview.duty.toFixed(2)} кВт` : "вычисляется…"}
                </div>
              )}
            </label>
          </div>

          {/* Row 4: 2x2 Endpoint Grid */}
          <div className="grid grid-cols-1 md:grid-cols-2 gap-2">
            {renderEndpointCell(
              "T_гор,вх (вход горячего)",
              "t_hot_in",
              true,
              true,
              hotIsUtil,
              hotMeta?.ts ?? 0,
              preview?.is_solved ? preview.t_hot_in : null
            )}
            {renderEndpointCell(
              "T_гор,вых (выход горячего)",
              "t_hot_out",
              true,
              false,
              hotIsUtil,
              hotMeta?.tt ?? 0,
              preview?.is_solved ? preview.t_hot_out : null
            )}
            {renderEndpointCell(
              "T_хол,вх (вход холодного)",
              "t_cold_in",
              false,
              true,
              coldIsUtil,
              coldMeta?.ts ?? 0,
              preview?.is_solved ? preview.t_cold_in : null
            )}
            {renderEndpointCell(
              "T_хол,вых (выход холодного)",
              "t_cold_out",
              false,
              false,
              coldIsUtil,
              coldMeta?.tt ?? 0,
              preview?.is_solved ? preview.t_cold_out : null
            )}
          </div>

          {/* Row 5: Live Calculation Preview & Run Status */}
          <div
            className="border rounded-xs p-2.5 space-y-2"
            style={{
              background: "var(--bg-panel)",
              borderColor:
                previewError || hasErrors
                  ? "var(--danger)"
                  : preview?.is_solved
                  ? "var(--recovery)"
                  : "var(--border)",
            }}
          >
            <div className="flex items-center justify-between text-[11px] font-semibold">
              <span className="flex items-center gap-1.5">
                {previewError || hasErrors ? (
                  <AlertTriangle size={13} style={{ color: "var(--danger)" }} />
                ) : (
                  <CheckCircle2 size={13} style={{ color: "var(--recovery)" }} />
                )}
                Мгновенный предпросмотр расчёта (Решатель сети)
              </span>
              {preview && preview.is_solved && (
                <span className="num" style={{ color: "var(--accent)" }}>
                  Q = {preview.duty.toFixed(2)} кВт · A ={" "}
                  {preview.area !== null ? `${preview.area.toFixed(2)} м²` : "—"}
                </span>
              )}
            </div>

            {preview && preview.is_solved && (
              <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 num text-[11px]">
                <div>
                  <span style={{ color: "var(--text-muted)" }}>ΔT_гор / ΔT_хол: </span>
                  <b>
                    {preview.dt_hot_end.toFixed(2)} / {preview.dt_cold_end.toFixed(2)} K
                  </b>
                </div>
                <div>
                  <span style={{ color: "var(--text-muted)" }}>ΔT_LM: </span>
                  <b>{preview.dt_lm !== null ? `${preview.dt_lm.toFixed(2)} K` : "—"}</b>
                </div>
                <div>
                  <span style={{ color: "var(--text-muted)" }}>CAPEX: </span>
                  <b>{preview.capital_cost.toFixed(0)} $</b>
                </div>
                <div>
                  <span style={{ color: "var(--text-muted)" }}>OPEX: </span>
                  <b>{preview.operating_cost.toFixed(0)} $/г</b>
                </div>
              </div>
            )}

            {previewError && (
              <div
                className="p-1.5 rounded-xs text-[11px]"
                style={{ background: "var(--hot-soft)", color: "var(--danger)" }}
              >
                {previewError}
              </div>
            )}

            {preview && preview.issues.length > 0 && (
              <div className="space-y-1">
                {preview.issues.map((iss, idx) => (
                  <div
                    key={idx}
                    className="px-2 py-1 rounded-xs border text-[10.5px]"
                    style={{
                      background: iss.severity === "Error" ? "var(--hot-soft)" : "var(--pinch-soft)",
                      borderColor: iss.severity === "Error" ? "var(--danger)" : "var(--pinch)",
                      color: iss.severity === "Error" ? "var(--danger)" : "var(--pinch)",
                    }}
                  >
                    <b title={iss.code}>{formatIssueCode(iss.code)}:</b> {iss.message}
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>

        {/* Footer */}
        <div
          className="px-3.5 py-2 border-t flex items-center justify-end gap-2 shrink-0"
          style={{ background: "var(--bg-header)", borderColor: "var(--border)" }}
        >
          <button className="cad-btn" onClick={onClose}>
            Отмена
          </button>
          <button
            className="cad-btn cad-btn-primary"
            disabled={submitting || !!previewError}
            onClick={handleConfirm}
          >
            <Check size={13} />{" "}
            {submitting
              ? "Сохранение…"
              : exchangerId !== null
              ? "Применить спецификацию"
              : "Установить теплообменник"}
          </button>
        </div>
      </div>
    </div>
  );
};
