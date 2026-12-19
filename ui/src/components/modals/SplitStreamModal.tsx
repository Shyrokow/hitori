import React, { useMemo, useRef, useState } from "react";
import { Check, GitFork, Plus, RefreshCw, Trash2, X } from "lucide-react";
import {
  streamDh,
  streamKind,
  streamMcp,
  streamTs,
  streamTt,
  type Stream,
  type StreamSplit,
  type WorkspaceAnalysis,
} from "../../types/hint";

interface SplitStreamModalProps {
  analysis: WorkspaceAnalysis;
  streamId: number;
  /** Optional initial T_from hint (e.g. Pinch temperature when launched from PDM Feasibility modal). */
  initialTFrom?: number | null;
  onClose: () => void;
  onApplySplit: (streamId: number, split: StreamSplit | null) => Promise<void>;
  onAutoCalcTemps: (streamId: number) => Promise<void>;
}

/** Piecewise-linear H(T) interpolation matching hint-core Stream::enthalpy_at_temp_extrapolated. */
function evalEnthalpy(s: Stream, t: number): number {
  const pts = s.points;
  if (pts.length < 2) return 0;
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[i];
    const p1 = pts[i + 1];
    const lo = Math.min(p0.temperature, p1.temperature);
    const hi = Math.max(p0.temperature, p1.temperature);
    if (t >= lo - 1e-9 && t <= hi + 1e-9) {
      const dt = p1.temperature - p0.temperature;
      if (Math.abs(dt) < 1e-9) return p1.enthalpy;
      return p0.enthalpy + ((t - p0.temperature) / dt) * (p1.enthalpy - p0.enthalpy);
    }
  }
  const first = pts[0];
  const last = pts[pts.length - 1];
  const [p0, p1] =
    Math.abs(t - first.temperature) <= Math.abs(t - last.temperature)
      ? [pts[0], pts[1]]
      : [pts[pts.length - 2], pts[pts.length - 1]];
  const dt = p1.temperature - p0.temperature;
  return Math.abs(dt) < 1e-9 ? p1.enthalpy : p0.enthalpy + ((t - p0.temperature) / dt) * (p1.enthalpy - p0.enthalpy);
}

/** Piecewise-linear T(H) inverse interpolation matching hint-core Stream::temp_at_enthalpy_extrapolated. */
function evalTempAtH(s: Stream, h: number): number {
  const pts = s.points;
  if (pts.length < 2) return streamTs(s);
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[i];
    const p1 = pts[i + 1];
    const lo = Math.min(p0.enthalpy, p1.enthalpy);
    const hi = Math.max(p0.enthalpy, p1.enthalpy);
    if (h >= lo - 1e-9 && h <= hi + 1e-9) {
      const dh = p1.enthalpy - p0.enthalpy;
      if (Math.abs(dh) < 1e-9) return p1.temperature;
      return p0.temperature + ((h - p0.enthalpy) / dh) * (p1.temperature - p0.temperature);
    }
  }
  const first = pts[0];
  const last = pts[pts.length - 1];
  const [p0, p1] =
    Math.abs(h - first.enthalpy) <= Math.abs(h - last.enthalpy)
      ? [pts[0], pts[1]]
      : [pts[pts.length - 2], pts[pts.length - 1]];
  const dh = p1.enthalpy - p0.enthalpy;
  return Math.abs(dh) < 1e-9 ? p1.temperature : p0.temperature + ((h - p0.enthalpy) / dh) * (p1.temperature - p0.temperature);
}

export const SplitStreamModal: React.FC<SplitStreamModalProps> = ({
  analysis,
  streamId,
  initialTFrom,
  onClose,
  onApplySplit,
  onAutoCalcTemps,
}) => {
  const { document: doc, pinch } = analysis;
  const uT = doc.project.temperature_scale === "Kelvin" ? "K" : "°C";
  const stream = doc.project.streams.find((s) => s.id === streamId);
  const existing = doc.splits.find((sp) => sp.stream_id === streamId) ?? null;

  const isHot = stream ? streamKind(stream) === "Hot" : true;
  const ts = stream ? streamTs(stream) : 100;
  const tt = stream ? streamTt(stream) : 50;
  const totalDuty = stream ? Math.abs(streamDh(stream)) : 100;
  const totalMcp = stream ? streamMcp(stream) : null;
  const isIso = stream ? stream.is_phase_change || Math.abs(ts - tt) < 1e-3 : false;

  const tPinchSide =
    pinch.pinch_temperatures_shifted[0] !== undefined
      ? pinch.pinch_temperatures_shifted[0] + (isHot ? pinch.dt_min / 2 : -pinch.dt_min / 2)
      : null;
  const pinchInside =
    tPinchSide !== null &&
    tPinchSide > Math.min(ts, tt) + 0.1 &&
    tPinchSide < Math.max(ts, tt) - 0.1;

  const [tFrom, setTFrom] = useState<number>(() => {
    if (existing?.t_from !== undefined && existing.t_from !== null) return existing.t_from;
    if (initialTFrom !== undefined && initialTFrom !== null) return Number(initialTFrom.toFixed(2));
    return ts;
  });

  const [fractions, setFractions] = useState<number[]>(() =>
    existing && existing.fractions.length >= 2 ? [...existing.fractions] : [0.5, 0.5]
  );

  const [tToBranches, setTToBranches] = useState<number[]>(() => {
    if (existing && existing.t_to_branches && existing.t_to_branches.length === existing.fractions.length) {
      return [...existing.t_to_branches];
    }
    const n = existing && existing.fractions.length >= 2 ? existing.fractions.length : 2;
    return Array.from({ length: n }, () => tt);
  });

  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  // Live enthalpy-balanced calculation of all 4 segments + T_mix
  const calc = useMemo(() => {
    if (!stream) return null;
    if (isIso) {
      return {
        tMix: tt,
        upstreamDuty: 0,
        downstreamDuty: 0,
        branchDuties: fractions.map((f) => totalDuty * f),
      };
    }
    const hFrom = evalEnthalpy(stream, tFrom);
    const hSupply = evalEnthalpy(stream, ts);
    const hTarget = evalEnthalpy(stream, tt);
    const sumF = fractions.reduce((a, b) => a + b, 0) || 1;
    let deltaHMix = 0;
    const branchDuties = fractions.map((f, i) => {
      const tTo = tToBranches[i] ?? tt;
      const dh = evalEnthalpy(stream, tTo) - hFrom;
      deltaHMix += (f / sumF) * dh;
      return Math.abs(dh) * (f / sumF);
    });
    const hMix = hFrom + deltaHMix;
    const tMix = evalTempAtH(stream, hMix);
    return {
      tMix,
      upstreamDuty: Math.abs(hFrom - hSupply),
      downstreamDuty: Math.abs(hTarget - hMix),
      branchDuties,
    };
  }, [stream, isIso, tFrom, ts, tt, fractions, tToBranches, totalDuty]);

  if (!stream || !calc) return null;

  // Synchronized 2-branch or N-branch fraction editor
  const setBranchFraction = (idx: number, newFracRaw: number) => {
    const newFrac = Math.max(0.02, Math.min(0.98, newFracRaw));
    setFractions((prev) => {
      const next = [...prev];
      if (next.length === 2) {
        next[idx] = Number(newFrac.toFixed(4));
        next[1 - idx] = Number((1 - newFrac).toFixed(4));
        return next;
      }
      // Redistribute remaining share proportionally among other branches
      const restOld = prev.reduce((s, v, i) => (i === idx ? s : s + v), 0);
      const restNew = Math.max(0.02, 1 - newFrac);
      next[idx] = newFrac;
      for (let i = 0; i < next.length; i++) {
        if (i !== idx) {
          next[i] = restOld > 1e-6 ? (prev[i] / restOld) * restNew : restNew / (next.length - 1);
        }
      }
      return next;
    });
  };

  const setBranchDuty = (idx: number, targetQ: number) => {
    const fullSpanQ = isIso
      ? totalDuty
      : Math.abs(evalEnthalpy(stream, tToBranches[idx] ?? tt) - evalEnthalpy(stream, tFrom));
    if (fullSpanQ > 1e-6) {
      setBranchFraction(idx, targetQ / fullSpanQ);
    }
  };

  const setBranchMcp = (idx: number, targetCp: number) => {
    if (totalMcp && totalMcp > 1e-6) {
      setBranchFraction(idx, targetCp / totalMcp);
    }
  };

  const handleAddBranch = () => {
    if (fractions.length >= 4) return;
    // Subdivide last branch in half (equivalent to HINT nested split!)
    const lastIdx = fractions.length - 1;
    const half = fractions[lastIdx] / 2;
    const nextFracs = [...fractions];
    nextFracs[lastIdx] = half;
    nextFracs.push(half);
    setFractions(nextFracs);
    setTToBranches((prev) => [...prev, prev[lastIdx] ?? tt]);
  };

  const handleRemoveBranch = (idx: number) => {
    if (fractions.length <= 2) return;
    const removed = fractions[idx];
    const nextFracs = fractions.filter((_, i) => i !== idx);
    const sumRest = nextFracs.reduce((a, b) => a + b, 0) || 1;
    setFractions(nextFracs.map((f) => f + (removed * f) / sumRest));
    setTToBranches((prev) => prev.filter((_, i) => i !== idx));
  };

  const handleApply = async () => {
    setBusy(true);
    setError(null);
    try {
      const sum = fractions.reduce((a, b) => a + b, 0);
      const norm = fractions.map((f) => f / sum);
      const splitObj: StreamSplit = isIso
        ? {
            stream_id: streamId,
            fractions: norm,
            t_from: ts,
            t_to_branches: norm.map(() => tt),
            t_mix: tt,
            is_isothermal: true,
          }
        : {
            stream_id: streamId,
            fractions: norm,
            t_from: tFrom,
            t_to_branches: tToBranches,
            t_mix: calc.tMix,
            is_isothermal: false,
          };
      await onApplySplit(streamId, splitObj);
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleAutoCalc = async () => {
    setBusy(true);
    setError(null);
    try {
      await onAutoCalcTemps(streamId);
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRemoveSplit = async () => {
    setBusy(true);
    setError(null);
    try {
      await onApplySplit(streamId, null);
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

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
        className="w-full max-w-2xl max-h-[90vh] flex flex-col border rounded-xl shadow-2xl overflow-hidden"
        style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
      >
        {/* Header */}
        <div
          className="studio-header px-4 py-2.5 border-b flex items-center justify-between shrink-0"
          style={{ borderColor: "var(--border)" }}
        >
          <span className="font-semibold text-[12.5px] flex items-center gap-1.5">
            <GitFork size={13} style={{ color: "var(--accent)" }} />
            Расщепление потока{" "}
            <span style={{ color: isHot ? "var(--hot)" : "var(--cold)" }}>
              {isHot ? "H" : "C"}
              {stream.id} ({stream.name})
            </span>{" "}
            — {isIso ? "Изотермическое (HINT Dialog 152)" : "Интервальное (HINT Dialog 151)"}
          </span>
          <button type="button" className="cad-btn-ghost w-7 h-7 justify-center px-0" onClick={onClose}>
            <X size={14} />
          </button>
        </div>

        {/* Body */}
        <div className="flex-1 overflow-auto p-3.5 space-y-3 text-[11.5px]">
          {/* Stream Summary Strip */}
          <div
            className="grid grid-cols-3 gap-2 p-2 rounded-xs border num text-[11px]"
            style={{ background: "var(--bg-panel)", borderColor: "var(--border)" }}
          >
            <div>
              <span style={{ color: "var(--text-muted)" }}>Диапазон T: </span>
              <b>
                {ts.toFixed(1)} → {tt.toFixed(1)} {uT}
              </b>
            </div>
            <div>
              <span style={{ color: "var(--text-muted)" }}>Полная ΔH: </span>
              <b>{totalDuty.toFixed(1)} кВт</b>
            </div>
            <div>
              <span style={{ color: "var(--text-muted)" }}>m·cp: </span>
              <b>{totalMcp !== null ? `${totalMcp.toFixed(3)} кВт/К` : "∞ (фаз. перех.)"}</b>
            </div>
          </div>

          {/* T_from control (Dialog 151 only) */}
          {!isIso && (
            <div
              className="p-2.5 border rounded-xs space-y-2"
              style={{ background: "var(--bg-panel)", borderColor: "var(--border)" }}
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <label className="flex items-center gap-2">
                  <span className="font-semibold">T начала расщепления (T_from):</span>
                  <input
                    type="number"
                    step="1"
                    className="cad-input w-24 num font-semibold"
                    value={Number(tFrom.toFixed(2))}
                    onChange={(e) => setTFrom(Number(e.target.value))}
                  />
                  <span style={{ color: "var(--text-muted)" }}>{uT}</span>
                </label>
                <div className="flex items-center gap-1">
                  <button className="cad-btn" onClick={() => setTFrom(ts)}>
                    От T_нач ({ts.toFixed(1)})
                  </button>
                  {pinchInside && tPinchSide !== null && (
                    <button className="cad-btn" onClick={() => setTFrom(Number(tPinchSide.toFixed(2)))}>
                      От пинча ({tPinchSide.toFixed(1)})
                    </button>
                  )}
                </div>
              </div>
              <div className="text-[10.5px] num" style={{ color: "var(--text-muted)" }}>
                Участок до сплита (Upstream): {ts.toFixed(1)} → {tFrom.toFixed(1)} {uT} · Нагрузка:{" "}
                <b>{calc.upstreamDuty.toFixed(1)} кВт</b>
              </div>
            </div>
          )}

          {/* Primary 2-branch synchronized slider */}
          {fractions.length === 2 && (
            <div className="space-y-1 px-1">
              <div className="flex justify-between text-[11px] font-semibold num">
                <span>Ветвь 1: {(fractions[0] * 100).toFixed(1)}%</span>
                <span>Ветвь 2: {(fractions[1] * 100).toFixed(1)}%</span>
              </div>
              <input
                type="range"
                min={5}
                max={95}
                step={0.5}
                value={Number((fractions[0] * 100).toFixed(1))}
                onChange={(e) => setBranchFraction(0, Number(e.target.value) / 100)}
                className="w-full"
              />
            </div>
          )}

          {/* Branches Table (synchronized %, m·cp, H, and independent T_to,i) */}
          <div className="space-y-1.5">
            <div className="flex items-center justify-between">
              <span className="font-semibold">
                Параллельные ветви ({fractions.length}) — синхронизация % / m·cp / H и целевых температур
              </span>
              {fractions.length < 4 && (
                <button className="cad-btn" onClick={handleAddBranch}>
                  <Plus size={11} /> Добавить ветвь (влож.)
                </button>
              )}
            </div>

            <div className="space-y-1.5">
              {fractions.map((f, bi) => {
                const cpB = totalMcp !== null ? totalMcp * f : null;
                const qB = calc.branchDuties[bi] ?? 0;
                const tTo = tToBranches[bi] ?? tt;
                return (
                  <div
                    key={bi}
                    className="grid grid-cols-12 gap-1.5 items-end p-2 border rounded-xs"
                    style={{ background: "var(--bg-panel)", borderColor: "var(--border)" }}
                  >
                    <div className="col-span-2 font-semibold text-[11px] pb-1">
                      Ветвь {bi + 1}
                    </div>
                    <label className="col-span-2">
                      <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>Доля (%)</span>
                      <input
                        type="number"
                        step="1"
                        min={2}
                        max={98}
                        className="cad-input w-full num"
                        value={Number((f * 100).toFixed(1))}
                        onChange={(e) => setBranchFraction(bi, Number(e.target.value) / 100)}
                      />
                    </label>
                    <label className="col-span-2">
                      <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>m·cp (кВт/К)</span>
                      <input
                        type="number"
                        step="0.05"
                        disabled={isIso || totalMcp === null}
                        className="cad-input w-full num"
                        value={cpB !== null ? Number(cpB.toFixed(3)) : ""}
                        placeholder="∞"
                        onChange={(e) => setBranchMcp(bi, Number(e.target.value))}
                      />
                    </label>
                    <label className="col-span-2">
                      <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>ΔH ветви (кВт)</span>
                      <input
                        type="number"
                        step="5"
                        className="cad-input w-full num"
                        value={Number(qB.toFixed(1))}
                        onChange={(e) => setBranchDuty(bi, Number(e.target.value))}
                      />
                    </label>
                    <label className={fractions.length > 2 ? "col-span-3" : "col-span-4"}>
                      <div className="flex items-center justify-between text-[10px]" style={{ color: "var(--text-muted)" }}>
                        <span>T_кон ({uT})</span>
                        {!isIso && (
                          <span className="flex gap-1">
                            {pinchInside && tPinchSide !== null && (
                              <button
                                className="underline hover:opacity-80"
                                onClick={() =>
                                  setTToBranches((prev) =>
                                    prev.map((v, i) => (i === bi ? Number(tPinchSide.toFixed(2)) : v))
                                  )
                                }
                              >
                                пинч
                              </button>
                            )}
                            <button
                              className="underline hover:opacity-80"
                              onClick={() =>
                                setTToBranches((prev) => prev.map((v, i) => (i === bi ? tt : v)))
                              }
                            >
                              T_кон
                            </button>
                          </span>
                        )}
                      </div>
                      <input
                        type="number"
                        step="1"
                        disabled={isIso}
                        className="cad-input w-full num"
                        value={Number(tTo.toFixed(2))}
                        onChange={(e) =>
                          setTToBranches((prev) =>
                            prev.map((v, i) => (i === bi ? Number(e.target.value) : v))
                          )
                        }
                      />
                    </label>
                    {fractions.length > 2 && (
                      <div className="col-span-1 flex justify-end pb-0.5">
                        <button
                          className="cad-btn"
                          style={{ color: "var(--danger)" }}
                          title="Удалить ветвь"
                          onClick={() => handleRemoveBranch(bi)}
                        >
                          <Trash2 size={11} />
                        </button>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </div>

          {/* Computed Mixing Temperature & Downstream Summary */}
          {!isIso && (
            <div
              className="p-2.5 border rounded-xs flex flex-wrap items-center justify-between gap-2 num text-[11px]"
              style={{ background: "var(--recovery-soft)", borderColor: "var(--recovery)" }}
            >
              <div>
                <span style={{ color: "var(--text-secondary)" }}>Температура смешения (по балансу энтальпии) </span>
                <b className="text-[12.5px]">
                  T<sub>mix</sub> = {calc.tMix.toFixed(2)} {uT}
                </b>
              </div>
              <div>
                <span style={{ color: "var(--text-secondary)" }}>После смешения (Downstream): </span>
                <b>
                  {calc.tMix.toFixed(1)} → {tt.toFixed(1)} {uT} ({calc.downstreamDuty.toFixed(1)} кВт)
                </b>
              </div>
            </div>
          )}

          {error && (
            <div
              className="p-2 rounded-xs border text-[11px]"
              style={{ background: "var(--hot-soft)", borderColor: "var(--danger)", color: "var(--danger)" }}
            >
              {error}
            </div>
          )}
        </div>

        {/* Footer */}
        <div
          className="px-3.5 py-2 border-t flex flex-wrap items-center justify-between gap-2 shrink-0"
          style={{ background: "var(--bg-header)", borderColor: "var(--border)" }}
        >
          <div className="flex items-center gap-1.5">
            {existing && !isIso && (
              <button
                className="cad-btn"
                disabled={busy}
                title="HINT Calculate temperatures (FUN_0045f770): подогнать T_from, T_to и T_mix по установленным ТО"
                onClick={handleAutoCalc}
              >
                <RefreshCw size={12} /> Подогнать температуры по ТО
              </button>
            )}
            {existing && (
              <button
                className="cad-btn"
                style={{ color: "var(--danger)" }}
                disabled={busy}
                onClick={handleRemoveSplit}
              >
                <Trash2 size={12} /> Удалить сплит
              </button>
            )}
          </div>
          <div className="flex items-center gap-2">
            <button className="cad-btn" onClick={onClose}>
              Отмена
            </button>
            <button
              className="cad-btn cad-btn-primary"
              disabled={busy}
              onClick={handleApply}
            >
              <Check size={13} /> {busy ? "Применение…" : "Применить расщепление"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
