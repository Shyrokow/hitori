import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Clock,
  Download,
  FilePlus2,
  FolderOpen,
  GitFork,
  Image,
  Layers,
  Link2,
  MousePointer,
  Plus,
  Scissors,
  Sliders,
  Sparkles,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { exportSvgToFile, exportSvgToPngFile } from "../../utils/svgExport";
import {
  DEFAULT_GRID_FORMAT,
  streamDh,
  streamKind,
  streamMcp,
  streamTs,
  streamTt,
  type ExchangerSide,
  type GridFormatSettings,
  type HeatLoadLoop,
  type HeatLoadPath,
  type ShiftStep,
  type Stream,
  type WorkspaceAnalysis,
} from "../../types/hint";

export type SelectedEntity =
  | { kind: "none" }
  | { kind: "stream"; id: number }
  | { kind: "utility"; id: number }
  | { kind: "exchanger"; id: number };

export type GridToolMode = "select" | "connect" | "split";

export interface RecentFileEntry {
  path: string;
  name: string;
  title: string;
  openedAt: string;
}

interface GridDiagramCanvasProps {
  analysis: WorkspaceAnalysis;
  selected: SelectedEntity;
  onSelect: (entity: SelectedEntity) => void;
  onHoverStream?: (streamId: number | null) => void;
  recentFiles?: RecentFileEntry[];
  onOpenRecentFile?: (path: string) => void;
  toolMode: GridToolMode;
  onToolModeChange: (m: GridToolMode) => void;
  showUtilities: boolean;
  onToggleUtilities: () => void;
  format?: GridFormatSettings;
  onOpenFormatModal: () => void;
  highlightedLoop: HeatLoadLoop | null;
  highlightedPath: HeatLoadPath | null;
  onClearHighlight: () => void;
  onOpenNewExchangerSpec: (hot: ExchangerSide, cold: ExchangerSide) => void;
  onOpenEditExchangerSpec: (exchangerId: number) => void;
  onOpenSplitModal: (streamId: number, initialTFrom?: number | null) => void;
  onOpenStreamEditor: (streamId: number | null, initialIsHot?: boolean) => void;
  onOpenNewProject: () => void;
  onOpenProjectFile: () => void;
  onLoadDemo: () => void;
  onOpenHtcWizard: (streamId: number) => void;
  onOpenCostWizard: (targetStreamId: number | null) => void;
  onOpenThermalVerify: (exchangerId: number) => void;
  onRemoveExchanger: (exchangerId: number) => void;
  onMoveExchangerPos: (
    exchangerId: number,
    diagramXHot: number | null,
    diagramXCold: number | null
  ) => void;
  onRemoveStream: (streamId: number) => void;
  onRemoveUtility: (utilityId: number) => void;
  onApplyShift: (steps: ShiftStep[], deltaQ: number) => Promise<void>;
}

type GridContextMenu =
  | { kind: "stream"; id: number; label: string; x: number; y: number }
  | { kind: "exchanger"; id: number; label: string; x: number; y: number }
  | { kind: "utility"; id: number; label: string; x: number; y: number };

function sideKey(side: ExchangerSide): string {
  if ("ProcessStream" in side) {
    return `S:${side.ProcessStream.stream_id}:${side.ProcessStream.branch ?? "all"}`;
  }
  return `U:${side.Utility.utility_id}`;
}

export const GridDiagramCanvas: React.FC<GridDiagramCanvasProps> = ({
  analysis,
  selected,
  onSelect,
  onHoverStream,
  recentFiles = [],
  onOpenRecentFile,
  toolMode,
  onToolModeChange,
  showUtilities,
  onToggleUtilities,
  format = DEFAULT_GRID_FORMAT,
  onOpenFormatModal,
  highlightedLoop,
  highlightedPath,
  onClearHighlight,
  onOpenNewExchangerSpec,
  onOpenEditExchangerSpec,
  onOpenSplitModal,
  onOpenStreamEditor,
  onOpenNewProject,
  onOpenProjectFile,
  onLoadDemo,
  onOpenHtcWizard,
  onOpenCostWizard,
  onOpenThermalVerify,
  onRemoveExchanger,
  onMoveExchangerPos,
  onRemoveStream,
  onRemoveUtility,
  onApplyShift,
}) => {
  const svgRef = useRef<SVGSVGElement | null>(null);
  const [zoom, setZoom] = useState(1);
  const [tempScaled, setTempScaled] = useState(false);

  // Direct click-to-connect state
  const [connectFirst, setConnectFirst] = useState<{
    role: "hot" | "cold";
    side: ExchangerSide;
    label: string;
  } | null>(null);

  // Manual Shift+Click loop/path selection (HINT parity)
  const [manualSteps, setManualSteps] = useState<ShiftStep[]>([]);
  const [ctxMenu, setCtxMenu] = useState<GridContextMenu | null>(null);

  // Horizontal drag-along-stream state for heat exchangers (independent hot/cold nodes + tilt!)
  const [dragHx, setDragHx] = useState<{
    id: number;
    xHot: number;
    xCold: number;
    guideX: number;
    snappedVertical: boolean;
  } | null>(null);
  const justDraggedRef = useRef(false);

  // Keyboard Zoom shortcuts (Ctrl+=, Ctrl+-, Ctrl+0) independent of keyboard layout
  useEffect(() => {
    const onZoomKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      if (e.code === "Equal" || e.code === "NumpadAdd") {
        e.preventDefault();
        setZoom((z) => Math.min(1.8, Number((z + 0.1).toFixed(2))));
      } else if (e.code === "Minus" || e.code === "NumpadSubtract") {
        e.preventDefault();
        setZoom((z) => Math.max(0.6, Number((z - 0.1).toFixed(2))));
      } else if (e.code === "Digit0" || e.code === "Numpad0") {
        e.preventDefault();
        setZoom(1);
      }
    };
    window.addEventListener("keydown", onZoomKey);
    return () => window.removeEventListener("keydown", onZoomKey);
  }, []);

  useEffect(() => {
    const closeMenu = () => setCtxMenu(null);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setCtxMenu(null);
        setManualSteps([]);
      }
    };
    window.addEventListener("click", closeMenu);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("click", closeMenu);
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  // Drop deleted exchangers from manualSteps automatically
  useEffect(() => {
    const existing = new Set(analysis.document.exchangers.map((e) => e.id));
    setManualSteps((prev) => {
      const filtered = prev.filter((st) => existing.has(st.exchanger_id));
      return filtered.length === prev.length ? prev : filtered;
    });
  }, [analysis.document.exchangers]);

  const toggleManualStep = (exchangerId: number) => {
    onClearHighlight();
    setManualSteps((prev) => {
      const idx = prev.findIndex((st) => st.exchanger_id === exchangerId);
      if (idx >= 0) {
        return prev.filter((st) => st.exchanger_id !== exchangerId);
      }
      const nextSign = prev.length % 2 === 0 ? 1 : -1;
      return [...prev, { exchanger_id: exchangerId, sign: nextSign }];
    });
  };

  // Inline loop/path shift state (manual Shift+Click takes priority when active)
  const isManualSelection = manualSteps.length > 0;
  const activeSteps: ShiftStep[] | null = isManualSelection
    ? manualSteps
    : highlightedLoop?.steps ?? highlightedPath?.steps ?? null;

  const { maxPos, maxNeg } = useMemo(() => {
    if (!isManualSelection) {
      return {
        maxPos: highlightedLoop?.max_shift_positive ?? highlightedPath?.max_shift_positive ?? 100,
        maxNeg: highlightedLoop?.max_shift_negative ?? highlightedPath?.max_shift_negative ?? 100,
      };
    }
    const duties = new Map(analysis.document.exchangers.map((e) => [e.id, e.duty]));
    let posLim = Infinity;
    let negLim = Infinity;
    for (const st of manualSteps) {
      const q = duties.get(st.exchanger_id) ?? 0;
      if (st.sign < 0) posLim = Math.min(posLim, q);
      if (st.sign > 0) negLim = Math.min(negLim, q);
    }
    return {
      maxPos: Number.isFinite(posLim) ? posLim : 200,
      maxNeg: Number.isFinite(negLim) ? negLim : 200,
    };
  }, [isManualSelection, manualSteps, highlightedLoop, highlightedPath, analysis.document.exchangers]);

  const [shiftQ, setShiftQ] = useState(10);

  const { document: doc, pinch, hen_eval, feasibility, utility_placement } = analysis;
  const uT = doc.project.temperature_scale === "Kelvin" ? "K" : "°C";
  const tpHot = pinch.pinch_temperatures_shifted[0] !== undefined
    ? pinch.pinch_temperatures_shifted[0] + pinch.dt_min / 2
    : null;
  const tpCold = pinch.pinch_temperatures_shifted[0] !== undefined
    ? pinch.pinch_temperatures_shifted[0] - pinch.dt_min / 2
    : null;

  const hotStreams = useMemo(
    () => doc.project.streams.filter((s) => streamKind(s) === "Hot"),
    [doc.project.streams]
  );
  const coldStreams = useMemo(
    () => doc.project.streams.filter((s) => streamKind(s) === "Cold"),
    [doc.project.streams]
  );
  const hotUtilities = useMemo(
    () => doc.utilities.filter((u) => u.kind === "Hot"),
    [doc.utilities]
  );
  const coldUtilities = useMemo(
    () => doc.utilities.filter((u) => u.kind === "Cold"),
    [doc.utilities]
  );

  // Layout geometry constants (driven by Grid Format dialog)
  const W = 1080;
  const X_LEFT = 175;
  const X_RIGHT = 930;
  const X_PINCH = 552;
  const ROW_STEP = format.rowStep;
  const BRANCH_GAP = format.branchGap;
  const fs = format.fontSize;

  // Map every stream (and its split branches) and utility to exact Y coordinates
  const layout = useMemo(() => {
    const yMap = new Map<string, number>();
    const streamRows: { stream: Stream; y: number; branchYs: number[] }[] = [];
    const utilRows: { id: number; name: string; kind: "Hot" | "Cold"; y: number; tStr: string }[] = [];

    let curY = 56;
    if (showUtilities && hotUtilities.length > 0) {
      for (const u of hotUtilities) {
        yMap.set(`U:${u.id}`, curY);
        utilRows.push({
          id: u.id,
          name: u.name,
          kind: "Hot",
          y: curY,
          tStr: u.t_supply === u.t_target ? `${u.t_supply.toFixed(0)}${uT}` : `${u.t_supply.toFixed(0)}→${u.t_target.toFixed(0)}${uT}`,
        });
        curY += 36;
      }
      curY += 12;
    }

    for (const s of hotStreams) {
      const sp = doc.splits.find((x) => x.stream_id === s.id);
      if (sp && sp.fractions.length >= 2) {
        const bYs = sp.fractions.map((_, bi) => curY + bi * BRANCH_GAP);
        const midY = (bYs[0] + bYs[bYs.length - 1]) / 2;
        yMap.set(`S:${s.id}:all`, midY);
        bYs.forEach((by, bi) => yMap.set(`S:${s.id}:${bi}`, by));
        streamRows.push({ stream: s, y: midY, branchYs: bYs });
        curY = bYs[bYs.length - 1] + ROW_STEP;
      } else {
        yMap.set(`S:${s.id}:all`, curY);
        streamRows.push({ stream: s, y: curY, branchYs: [] });
        curY += ROW_STEP;
      }
    }

    const dividerY = curY - 12;
    curY += 26;

    for (const s of coldStreams) {
      const sp = doc.splits.find((x) => x.stream_id === s.id);
      if (sp && sp.fractions.length >= 2) {
        const bYs = sp.fractions.map((_, bi) => curY + bi * BRANCH_GAP);
        const midY = (bYs[0] + bYs[bYs.length - 1]) / 2;
        yMap.set(`S:${s.id}:all`, midY);
        bYs.forEach((by, bi) => yMap.set(`S:${s.id}:${bi}`, by));
        streamRows.push({ stream: s, y: midY, branchYs: bYs });
        curY = bYs[bYs.length - 1] + ROW_STEP;
      } else {
        yMap.set(`S:${s.id}:all`, curY);
        streamRows.push({ stream: s, y: curY, branchYs: [] });
        curY += ROW_STEP;
      }
    }

    if (showUtilities && coldUtilities.length > 0) {
      curY += 10;
      for (const u of coldUtilities) {
        yMap.set(`U:${u.id}`, curY);
        utilRows.push({
          id: u.id,
          name: u.name,
          kind: "Cold",
          y: curY,
          tStr: u.t_supply === u.t_target ? `${u.t_supply.toFixed(0)}${uT}` : `${u.t_supply.toFixed(0)}→${u.t_target.toFixed(0)}${uT}`,
        });
        curY += 36;
      }
    }

    // Global shifted T bounds for temperature-proportional X mapping
    let tMin = Infinity;
    let tMax = -Infinity;
    for (const s of doc.project.streams) {
      tMin = Math.min(tMin, streamTs(s), streamTt(s));
      tMax = Math.max(tMax, streamTs(s), streamTt(s));
    }
    if (!Number.isFinite(tMin) || Math.abs(tMax - tMin) < 1e-6) {
      tMin = 0;
      tMax = 200;
    }

    return { yMap, streamRows, utilRows, dividerY, totalH: Math.max(360, curY + 26), tMin, tMax };
  }, [hotStreams, coldStreams, hotUtilities, coldUtilities, doc.splits, doc.project.streams, showUtilities, uT, ROW_STEP, BRANCH_GAP]);

  // Map a temperature T on a Hot or Cold stream to X coordinate (higher T on LEFT, lower T on RIGHT)
  const tempToX = (t: number, kind: "Hot" | "Cold"): number => {
    if (tempScaled || tpHot === null || tpCold === null) {
      const frac = (layout.tMax - t) / Math.max(1e-6, layout.tMax - layout.tMin);
      return X_LEFT + Math.max(0, Math.min(1, frac)) * (X_RIGHT - X_LEFT);
    }
    const tp = kind === "Hot" ? tpHot : tpCold;
    if (t >= tp) {
      const span = Math.max(1, layout.tMax - tp);
      const frac = Math.min(1, (t - tp) / span);
      return X_PINCH - frac * (X_PINCH - X_LEFT);
    }
    const span = Math.max(1, tp - layout.tMin);
    const frac = Math.min(1, (tp - t) / span);
    return X_PINCH + frac * (X_RIGHT - X_PINCH);
  };

  // Compute horizontal [minX, maxX] segment bounds of a process stream (or split branch)
  const getSideXBounds = (side: ExchangerSide): [number, number] | null => {
    if (!("ProcessStream" in side)) return null;
    const s = doc.project.streams.find((x) => x.id === side.ProcessStream.stream_id);
    if (!s) return null;
    const kind = streamKind(s);
    const isHot = kind === "Hot";
    const ts = streamTs(s);
    const tt = streamTt(s);
    const xStart = isHot ? tempToX(ts, "Hot") : tempToX(tt, "Cold");
    const xEnd = isHot ? tempToX(tt, "Hot") : tempToX(ts, "Cold");
    const x1 = Math.max(X_LEFT + 6, Math.min(xStart, xEnd));
    const x2 = Math.min(X_RIGHT - 6, Math.max(xStart, xEnd));
    const safeX1 = Math.min(x1, x2 - 40);
    const safeX2 = Math.max(x2, safeX1 + 40);

    const branch = side.ProcessStream.branch;
    if (branch !== null && branch !== undefined) {
      const sp = doc.splits.find((x) => x.stream_id === s.id);
      if (sp && sp.fractions.length >= 2) {
        const isRanged = !sp.is_isothermal && sp.t_from !== undefined && sp.t_from !== null;
        const tFromVal = sp.t_from ?? ts;
        const tMixVal = sp.t_mix ?? tt;
        const rawFromX = isRanged ? tempToX(tFromVal, kind) : isHot ? safeX1 + 24 : safeX2 - 24;
        const rawMixX = isRanged ? tempToX(tMixVal, kind) : isHot ? safeX2 - 24 : safeX1 + 24;
        let xFrom: number;
        let xMix: number;
        if (isHot) {
          xFrom = Math.max(safeX1 + 14, Math.min(safeX2 - 58, rawFromX));
          xMix = Math.max(xFrom + 46, Math.min(safeX2 - 14, rawMixX));
        } else {
          xFrom = Math.min(safeX2 - 14, Math.max(safeX1 + 58, rawFromX));
          xMix = Math.min(xFrom - 46, Math.max(safeX1 + 14, rawMixX));
        }
        const xL = Math.min(xFrom, xMix);
        const xR = Math.max(xFrom, xMix);
        const bend = Math.min(14, (xR - xL) * 0.22);
        return [xL + bend + 8, xR - bend - 8];
      }
    }
    return [safeX1 + 14, safeX2 - 14];
  };

  // Independent dragging of HOT node, COLD node, or whole HX along stream(s) — HINT 2.2 style tilt!
  const startExchangerDrag = (
    e: React.MouseEvent,
    hx: (typeof doc.exchangers)[number],
    target: "hot" | "cold" | "both",
    startXHot: number,
    startXCold: number
  ) => {
    if (e.button !== 0 || e.shiftKey || toolMode === "split") return;
    e.stopPropagation();

    const hotBounds = getSideXBounds(hx.hot) ?? [X_LEFT + 14, X_RIGHT - 14];
    const coldBounds = getSideXBounds(hx.cold) ?? [X_LEFT + 14, X_RIGHT - 14];
    const clamp = (v: number, [lo, hi]: [number, number]) => Math.max(lo, Math.min(hi, v));
    const SNAP_PX = 5;

    const startClientX = e.clientX;
    let moved = false;
    let latestHot = startXHot;
    let latestCold = startXCold;

    const onMove = (ev: MouseEvent) => {
      const dxSvg = (ev.clientX - startClientX) / Math.max(0.2, zoom);
      if (!moved && Math.abs(dxSvg) < 3) return;
      moved = true;

      let nextHot = startXHot;
      let nextCold = startXCold;
      let guideX = startXHot;
      let snappedVertical = false;

      if (target === "hot") {
        nextHot = clamp(startXHot + dxSvg, hotBounds);
        if (Math.abs(nextHot - startXCold) <= SNAP_PX && startXCold >= hotBounds[0] && startXCold <= hotBounds[1]) {
          nextHot = startXCold;
          snappedVertical = true;
        }
        nextCold = startXCold;
        guideX = nextHot;
      } else if (target === "cold") {
        nextCold = clamp(startXCold + dxSvg, coldBounds);
        if (Math.abs(nextCold - startXHot) <= SNAP_PX && startXHot >= coldBounds[0] && startXHot <= coldBounds[1]) {
          nextCold = startXHot;
          snappedVertical = true;
        }
        nextHot = startXHot;
        guideX = nextCold;
      } else {
        // Move both nodes together while keeping each node on its own stream
        const minDx = Math.max(hotBounds[0] - startXHot, coldBounds[0] - startXCold);
        const maxDx = Math.min(hotBounds[1] - startXHot, coldBounds[1] - startXCold);
        const effDx = maxDx >= minDx ? Math.max(minDx, Math.min(maxDx, dxSvg)) : dxSvg;
        nextHot = clamp(startXHot + effDx, hotBounds);
        nextCold = clamp(startXCold + effDx, coldBounds);
        guideX = 0.5 * (nextHot + nextCold);
      }

      latestHot = nextHot;
      latestCold = nextCold;
      setDragHx({ id: hx.id, xHot: nextHot, xCold: nextCold, guideX, snappedVertical });
    };

    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      if (moved) {
        justDraggedRef.current = true;
        window.setTimeout(() => {
          justDraggedRef.current = false;
        }, 60);
        setDragHx(null);
        onMoveExchangerPos(
          hx.id,
          Number(latestHot.toFixed(1)),
          Number(latestCold.toFixed(1))
        );
      }
    };

    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  // Compute independent (xHot, xCold) coordinates for all placed heat exchangers
  const exchangerCoords = useMemo(() => {
    const raw = doc.exchangers.map((hx, idx) => {
      const res = hen_eval.exchangers.find((r) => r.exchanger_id === hx.id);
      if (dragHx && dragHx.id === hx.id) {
        return { hx, res, xHot: dragHx.xHot, xCold: dragHx.xCold, idx, isManual: true };
      }
      const hasHotManual = hx.diagram_x_hot !== null && hx.diagram_x_hot !== undefined && Number.isFinite(hx.diagram_x_hot);
      const hasColdManual = hx.diagram_x_cold !== null && hx.diagram_x_cold !== undefined && Number.isFinite(hx.diagram_x_cold);
      const hasLegacyManual = hx.diagram_x !== null && hx.diagram_x !== undefined && Number.isFinite(hx.diagram_x);

      const midT = 0.5 * (hx.t_hot_in + hx.t_hot_out);
      let xAuto = tempToX(midT, "Hot");
      if (hx.hot && "Utility" in hx.hot) {
        xAuto = Math.min(X_PINCH - 42, tempToX(0.5 * (hx.t_cold_in + hx.t_cold_out), "Cold"));
      } else if (hx.cold && "Utility" in hx.cold) {
        xAuto = Math.max(X_PINCH + 42, tempToX(midT, "Hot"));
      }
      xAuto = Math.max(X_LEFT + 28, Math.min(X_RIGHT - 28, xAuto));

      if (hasHotManual || hasColdManual || hasLegacyManual) {
        const baseFallback = hasLegacyManual ? (hx.diagram_x as number) : xAuto;
        const xHot = Math.max(X_LEFT + 14, Math.min(X_RIGHT - 14, hasHotManual ? (hx.diagram_x_hot as number) : baseFallback));
        const xCold = Math.max(X_LEFT + 14, Math.min(X_RIGHT - 14, hasColdManual ? (hx.diagram_x_cold as number) : baseFallback));
        return { hx, res, xHot, xCold, idx, isManual: true };
      }

      return { hx, res, xHot: xAuto, xCold: xAuto, idx, isManual: false };
    });

    // De-overlap only auto-positioned exchangers so user-dragged nodes stay pinned
    const autoItems = raw.filter((item) => !item.isManual).sort((a, b) => a.xHot - b.xHot);
    for (let i = 1; i < autoItems.length; i++) {
      if (autoItems[i].xHot - autoItems[i - 1].xHot < 54) {
        const shifted = Math.min(X_RIGHT - 24, autoItems[i - 1].xHot + 54);
        autoItems[i].xHot = shifted;
        autoItems[i].xCold = shifted;
      }
    }
    return raw;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc.exchangers, hen_eval.exchangers, tempScaled, tpHot, tpCold, layout, dragHx]);

  // Feasibility hint when user has picked one side in Connect mode
  const getFeasibilityBadge = (streamId: number): "ok" | "warn" | null => {
    if (!connectFirst || !("ProcessStream" in connectFirst.side)) return null;
    const firstId = connectFirst.side.ProcessStream.stream_id;
    const allMatches = [...feasibility.above.matches, ...feasibility.below.matches];
    const m =
      connectFirst.role === "hot"
        ? allMatches.find((x) => x.hot_stream_id === firstId && x.cold_stream_id === streamId)
        : allMatches.find((x) => x.cold_stream_id === firstId && x.hot_stream_id === streamId);
    if (!m) return null;
    return m.feasible ? "ok" : "warn";
  };

  const handleSideClick = (
    e: React.MouseEvent,
    role: "hot" | "cold",
    side: ExchangerSide,
    label: string
  ) => {
    e.stopPropagation();
    const isConnect = toolMode === "connect" || e.ctrlKey;

    if (toolMode === "split" && "ProcessStream" in side) {
      onOpenSplitModal(side.ProcessStream.stream_id);
      onToolModeChange("select");
      return;
    }

    if (!isConnect) {
      if ("ProcessStream" in side) {
        onSelect({ kind: "stream", id: side.ProcessStream.stream_id });
      } else {
        onSelect({ kind: "utility", id: side.Utility.utility_id });
      }
      return;
    }

    if (!connectFirst) {
      setConnectFirst({ role, side, label });
      return;
    }
    if (connectFirst.role === role) {
      // Switch first selection to clicked stream of same polarity
      setConnectFirst({ role, side, label });
      return;
    }

    const hot = role === "hot" ? side : connectFirst.side;
    const cold = role === "cold" ? side : connectFirst.side;
    setConnectFirst(null);
    onOpenNewExchangerSpec(hot, cold);
  };

  const buildGridExportOptions = () => {
    const pinchStr =
      tpHot !== null && tpCold !== null
        ? `Пинч: ${tpHot.toFixed(1)} / ${tpCold.toFixed(1)} ${uT}`
        : "Пороговая задача";
    return {
      headerTitle: `Сетка теплообменников — ${doc.title || "Hitori"}`,
      headerSubtitle: `ΔT_min = ${doc.project.dt_min} K · ${pinchStr} · Q_H = ${hen_eval.total_hot_utility.toFixed(1)} / ${pinch.q_hot_min.toFixed(1)} кВт · Q_C = ${hen_eval.total_cold_utility.toFixed(1)} / ${pinch.q_cold_min.toFixed(1)} кВт · ТО: ${doc.exchangers.length} · A = ${hen_eval.total_area.toFixed(1)} м²`,
      legendItems: [
        { name: "Горячие потоки", color: "var(--hot)" },
        { name: "Холодные потоки", color: "var(--cold)" },
        { name: "Линия пинча", color: "var(--pinch)", dashed: true },
        ...(utility_placement.utility_pinches.length > 0
          ? [{ name: "Утилитный пинч (УТП)", color: "var(--util-pinch)", dashed: true }]
          : []),
      ],
    };
  };

  const handleExportSvg = async () => {
    if (!svgRef.current) return;
    await exportSvgToFile(svgRef.current, "grid_diagram.svg", buildGridExportOptions());
  };

  const handleExportPng = async () => {
    if (!svgRef.current) return;
    await exportSvgToPngFile(svgRef.current, "grid_diagram.png", buildGridExportOptions());
  };

  // Highlight lookup for loops/paths
  const stepSignMap = useMemo(() => {
    const m = new Map<number, number>();
    activeSteps?.forEach((st) => m.set(st.exchanger_id, st.sign));
    return m;
  }, [activeSteps]);

  return (
    <div className="relative flex flex-col h-full w-full overflow-hidden canvas-paper-grid">
      {/* Floating Single-Row Studio Tool Pill (Canvas-First Studio pattern) */}
      {doc.project.streams.length > 0 && (
        <div
          className="no-print floating-dock absolute top-2.5 left-1/2 -translate-x-1/2 z-20 max-w-[calc(100%-24px)] overflow-x-auto no-scrollbar rounded-xl px-1.5 py-1 flex items-center gap-1"
          onClick={(e) => e.stopPropagation()}
        >
          <button
            type="button"
            className={`cad-btn-ghost h-[26px] px-2.5 rounded-lg ${toolMode === "select" ? "cad-btn-ghost-active" : ""}`}
            onClick={() => {
              onToolModeChange("select");
              setConnectFirst(null);
            }}
            title="Режим выбора (Esc)"
          >
            <MousePointer size={12} /> <span>Выбор</span>
          </button>
          <button
            type="button"
            className={`cad-btn-ghost h-[26px] px-2.5 rounded-lg ${toolMode === "connect" ? "cad-btn-ghost-active" : ""}`}
            onClick={() => {
              onToolModeChange("connect");
              setConnectFirst(null);
            }}
            title="Соединить горячий и холодный поток (или Ctrl+клик)"
          >
            <Link2 size={12} style={{ color: toolMode === "connect" ? "var(--accent)" : "var(--recovery)" }} />{" "}
            <span>+ТО</span>
          </button>
          <button
            type="button"
            className={`cad-btn-ghost h-[26px] px-2.5 rounded-lg ${toolMode === "split" ? "cad-btn-ghost-active" : ""}`}
            onClick={() => {
              onToolModeChange("split");
              setConnectFirst(null);
            }}
            title="Кликните по потоку для расщепления на параллельные ветви"
          >
            <GitFork size={12} /> <span>Расщепить</span>
          </button>

          <span className="h-4 w-px mx-0.5 shrink-0" style={{ background: "var(--border)" }} />

          <button
            type="button"
            className={`cad-btn-ghost h-[26px] px-2 rounded-lg ${showUtilities ? "cad-btn-ghost-active" : ""}`}
            onClick={onToggleUtilities}
            title="Показать/скрыть шины утилит на сеточной диаграмме (Shift+M)"
          >
            <Layers size={12} /> <span>Утилиты</span>
          </button>
          <button
            type="button"
            className={`cad-btn-ghost h-[26px] px-2 rounded-lg ${tempScaled ? "cad-btn-ghost-active" : ""}`}
            onClick={() => setTempScaled((v) => !v)}
            title="Переключить масштаб оси X: Пинч-центрированный vs Температурный"
          >
            <span>{tempScaled ? "Масштаб: T" : "Масштаб: Пинч"}</span>
          </button>

          <span className="h-4 w-px mx-0.5 shrink-0" style={{ background: "var(--border)" }} />

          <div className="flex items-center gap-0.5 shrink-0">
            <button
              type="button"
              className="cad-btn-ghost w-[26px] h-[26px] justify-center px-0 rounded-lg"
              onClick={() => setZoom((z) => Math.max(0.6, Number((z - 0.1).toFixed(2))))}
              title="Уменьшить масштаб (Ctrl+−)"
            >
              <ZoomOut size={12} />
            </button>
            <button
              type="button"
              className="cad-btn-ghost h-[26px] px-1.5 rounded-lg num text-[11px] min-w-[40px] justify-center"
              onClick={() => setZoom(1)}
              title="Сбросить масштаб к 100% (Ctrl+0)"
            >
              {Math.round(zoom * 100)}%
            </button>
            <button
              type="button"
              className="cad-btn-ghost w-[26px] h-[26px] justify-center px-0 rounded-lg"
              onClick={() => setZoom((z) => Math.min(1.8, Number((z + 0.1).toFixed(2))))}
              title="Увеличить масштаб (Ctrl++)"
            >
              <ZoomIn size={12} />
            </button>
          </div>

          <span className="h-4 w-px mx-0.5 shrink-0" style={{ background: "var(--border)" }} />

          <button
            type="button"
            className="cad-btn-ghost h-[26px] px-2 rounded-lg"
            onClick={onOpenFormatModal}
            title="Формат диаграммы (шрифт, шаг потоков, подписи)"
          >
            <Sliders size={12} /> <span>Формат</span>
          </button>
          <button
            type="button"
            className="cad-btn-ghost h-[26px] px-2 rounded-lg num text-[11px]"
            onClick={() => void handleExportSvg()}
            title="Экспорт в автономный векторный SVG (все цвета, линии и шрифты встроены)"
          >
            <Download size={11} /> <span>SVG</span>
          </button>
          <button
            type="button"
            className="cad-btn-ghost h-[26px] px-2 rounded-lg num text-[11px]"
            onClick={() => void handleExportPng()}
            title="Экспорт в чёткий PNG высокого разрешения (3× для отчётов и Word)"
          >
            <Image size={11} /> <span>PNG</span>
          </button>
        </div>
      )}

      {/* Contextual Connect Hint Pill */}
      {connectFirst && (
        <div
          className="no-print absolute top-[48px] left-1/2 -translate-x-1/2 z-20 px-3 py-1 rounded-full text-[11px] font-semibold border shadow-sm whitespace-nowrap"
          style={{ background: "var(--bg-paper)", borderColor: "var(--pinch)", color: "var(--pinch)" }}
        >
          Выбран: {connectFirst.label} → кликните{" "}
          {connectFirst.role === "hot" ? "холодный поток / охл. утилиту" : "горячий поток / гор. утилиту"}
        </div>
      )}

      {/* Inline Loop/Path Shift Bar when a loop, path, or Shift+Click manual sequence is active */}
      {activeSteps && (
        <div
          className="no-print relative z-20 flex flex-wrap items-center justify-between gap-2 px-3 py-1.5 border-b text-[11.5px] shrink-0"
          style={{ background: "var(--recovery-soft)", borderColor: "var(--recovery)" }}
        >
          <div className="flex items-center gap-2">
            <Scissors size={13} style={{ color: "var(--recovery)" }} />
            <span className="font-semibold">
              {isManualSelection
                ? "Ручная петля/путь (Shift+клик)"
                : highlightedLoop
                ? "Выделена петля"
                : "Выделен утилитный путь"}:{" "}
              <span className="num">
                {activeSteps.map((s) => `${s.sign > 0 ? "+" : "−"}E${s.exchanger_id}`).join(" → ")}
              </span>
            </span>
          </div>
          <div className="flex items-center gap-2">
            {isManualSelection && (
              <button
                className="cad-btn"
                onClick={() =>
                  setManualSteps((prev) => prev.map((s) => ({ ...s, sign: -s.sign })))
                }
                title="Инвертировать знаки +ΔQ / −ΔQ"
              >
                ± Знаки
              </button>
            )}
            <span>Сдвиг ΔQ (кВт):</span>
            <input
              type="range"
              min={-Math.round(maxNeg)}
              max={Math.round(maxPos)}
              step={1}
              value={Math.max(-maxNeg, Math.min(maxPos, shiftQ))}
              onChange={(e) => setShiftQ(Number(e.target.value))}
              className="w-32"
            />
            <input
              type="number"
              className="cad-input w-20 num"
              value={shiftQ}
              onChange={(e) => setShiftQ(Number(e.target.value))}
            />
            <button
              className="cad-btn cad-btn-primary"
              onClick={async () => {
                await onApplyShift(activeSteps, shiftQ);
                setManualSteps([]);
              }}
            >
              Применить ΔQ
            </button>
            {highlightedLoop && !isManualSelection && (
              <button
                className="cad-btn"
                onClick={() => onApplyShift(activeSteps, highlightedLoop.max_shift_positive)}
                title={`Обнулить и удалить E${highlightedLoop.breaks_exchanger_positive}`}
              >
                Разорвать (+{highlightedLoop.max_shift_positive.toFixed(1)} кВт)
              </button>
            )}
            <button
              className="cad-btn"
              onClick={() => {
                setManualSteps([]);
                onClearHighlight();
              }}
            >
              <X size={12} />
            </button>
          </div>
        </div>
      )}

      {/* Main Scrollable/Zoomable SVG CAD Canvas (or Luminous Empty-Project Welcome Card) */}
      <div
        className={`relative flex-1 overflow-auto ${doc.project.streams.length > 0 ? "pt-14 pb-4 px-4" : "p-4"}`}
        onClick={() => onSelect({ kind: "none" })}
      >
        {doc.project.streams.length === 0 ? (
          <div className="h-full min-h-[340px] flex items-center justify-center p-4">
            <div
              className="max-w-[540px] w-full border rounded-2xl overflow-hidden"
              style={{
                background: "var(--bg-paper)",
                borderColor: "var(--border)",
                boxShadow: "var(--shadow-float)",
              }}
              onClick={(e) => e.stopPropagation()}
            >
              {/* Subtle AI-Studio Ambient Gradient Header */}
              <div
                className="px-6 pt-6 pb-5 space-y-2 border-b"
                style={{ background: "var(--bg-hero-glow)", borderColor: "var(--border-subtle)" }}
              >
                <div className="flex items-center gap-2.5">
                  <img src="/logo.svg" alt="Hitori" className="w-7 h-7 rounded-lg shadow-xs" />
                  <div>
                    <div className="text-[15px] font-semibold tracking-tight" style={{ color: "var(--text-main)" }}>
                      {doc.title || "Новый проект"}
                    </div>
                    <div className="text-[11px] flex items-center gap-2" style={{ color: "var(--text-muted)" }}>
                      <span>
                        ΔT<sub>min</sub> = <b className="num" style={{ color: "var(--text-secondary)" }}>{doc.project.dt_min} K</b>
                      </span>
                      <span>·</span>
                      <span>
                        Утилит: <b className="num" style={{ color: "var(--text-secondary)" }}>{doc.utilities.length}</b>
                      </span>
                    </div>
                  </div>
                </div>
                <p className="text-[12px] leading-relaxed pt-1" style={{ color: "var(--text-secondary)" }}>
                  Добавьте первый технологический поток или откройте готовый файл — сетка ТО, точка пинча,
                  составные кривые и целевые затраты рассчитаются мгновенно.
                </p>
              </div>

              <div className="p-6 space-y-4">
                <div className="grid grid-cols-2 gap-2.5">
                  <button
                    type="button"
                    className="cad-btn cad-btn-primary h-9 justify-center text-[12px] rounded-lg"
                    onClick={() => onOpenStreamEditor(null, true)}
                  >
                    <Plus size={14} /> Добавить поток…
                  </button>
                  <button
                    type="button"
                    className="cad-btn h-9 justify-center text-[12px] rounded-lg"
                    onClick={onOpenNewProject}
                  >
                    <FilePlus2 size={14} style={{ color: "var(--accent)" }} /> Мастер проекта…
                  </button>
                  <button
                    type="button"
                    className="cad-btn h-8 justify-center text-[11.5px] rounded-lg"
                    onClick={onOpenProjectFile}
                  >
                    <FolderOpen size={13} style={{ color: "var(--text-muted)" }} /> Открыть .hitori / .int
                  </button>
                  <button
                    type="button"
                    className="cad-btn h-8 justify-center text-[11.5px] rounded-lg"
                    onClick={onLoadDemo}
                  >
                    <Sparkles size={13} style={{ color: "var(--accent)" }} /> Демо-проект (4 потока)
                  </button>
                </div>

                {recentFiles.length > 0 && onOpenRecentFile && (
                  <div className="pt-3 border-t space-y-1.5" style={{ borderColor: "var(--border-subtle)" }}>
                    <div
                      className="text-[10.5px] font-semibold uppercase tracking-wider flex items-center gap-1.5"
                      style={{ color: "var(--text-muted)" }}
                    >
                      <Clock size={11} /> Недавние файлы
                    </div>
                    <div className="space-y-1 max-h-28 overflow-y-auto">
                      {recentFiles.slice(0, 5).map((rf) => (
                        <button
                          key={rf.path}
                          type="button"
                          className="w-full text-left px-2.5 py-1.5 rounded-lg border text-[11px] flex items-center justify-between gap-2 hover:bg-[var(--bg-hover)] transition-colors cursor-pointer"
                          style={{
                            background: "var(--bg-panel)",
                            borderColor: "var(--border-subtle)",
                            color: "var(--text-main)",
                          }}
                          onClick={() => onOpenRecentFile(rf.path)}
                          title={rf.path}
                        >
                          <span className="truncate font-medium">
                            {rf.name}{" "}
                            {rf.title && rf.title !== rf.name && (
                              <span style={{ color: "var(--text-muted)" }}>— {rf.title}</span>
                            )}
                          </span>
                          <span className="text-[10px] shrink-0 num" style={{ color: "var(--text-muted)" }}>
                            {rf.openedAt}
                          </span>
                        </button>
                      ))}
                    </div>
                  </div>
                )}

                <div
                  className="text-[11px] pt-3 border-t space-y-1 leading-relaxed"
                  style={{ borderColor: "var(--border-subtle)", color: "var(--text-muted)" }}
                >
                  <div>
                    <b style={{ color: "var(--text-secondary)" }}>Быстрый ввод:</b> строка <code>+</code> в нижней
                    таблице потоков (<kbd>Enter</kbd>) или вставка из Excel кнопкой <b>«Из Excel»</b>.
                  </div>
                </div>
              </div>
            </div>
          </div>
        ) : (
        <svg
          ref={svgRef}
          width={W * zoom}
          height={layout.totalH * zoom}
          viewBox={`0 0 ${W} ${layout.totalH}`}
          className="block mx-auto rounded-xl border"
          style={{
            background: "var(--bg-paper)",
            borderColor: "var(--border-subtle)",
            boxShadow: "0 2px 10px -4px rgba(15, 23, 42, 0.06)",
          }}
        >
          <defs>
            <marker id="arr-hot" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto">
              <path d="M 0 1.5 L 10 5 L 0 8.5 z" fill="var(--hot)" />
            </marker>
            <marker id="arr-cold" viewBox="0 0 10 10" refX="2" refY="5" markerWidth="6" markerHeight="6" orient="auto">
              <path d="M 10 1.5 L 0 5 L 10 8.5 z" fill="var(--cold)" />
            </marker>
          </defs>

          {/* Subtle blueprint background frame */}
          <rect x={X_LEFT} y={24} width={X_RIGHT - X_LEFT} height={layout.totalH - 36} fill="none" stroke="var(--grid-major)" strokeWidth={1} />

          {/* Pinch vertical line & zone captions */}
          {format.showPinchBand && tpHot !== null && tpCold !== null && (
            <g>
              <text x={(X_LEFT + X_PINCH) / 2} y={16} textAnchor="middle" fontSize={fs} fontWeight={700} fill="var(--text-muted)">
                ВЫШЕ ПИНЧА (ТЕПЛОВОЙ СТОК)
              </text>
              <text x={(X_PINCH + X_RIGHT) / 2} y={16} textAnchor="middle" fontSize={fs} fontWeight={700} fill="var(--text-muted)">
                НИЖЕ ПИНЧА (ТЕПЛОВОЙ ИСТОЧНИК)
              </text>
              <line
                x1={X_PINCH}
                y1={24}
                x2={X_PINCH}
                y2={layout.totalH - 12}
                stroke="var(--pinch)"
                strokeWidth={1.8}
                strokeDasharray="6 4"
              />
              <rect x={X_PINCH - 68} y={24} width={136} height={19} rx={3} fill="var(--pinch-soft)" stroke="var(--pinch)" strokeWidth={1} />
              <text x={X_PINCH} y={37} textAnchor="middle" fontSize={fs + 0.5} fontWeight={700} fill="var(--pinch)" className="num">
                {tpHot.toFixed(1)} | {tpCold.toFixed(1)} {uT}
              </text>
            </g>
          )}

          {/* Utility Pinch vertical violet lines */}
          {format.showPinchBand && utility_placement.utility_pinches.map((up, i) => {
            const ux = tempToX(up.t_hot_actual, "Hot");
            return (
              <g key={`up-${i}`}>
                <line
                  x1={ux}
                  y1={42}
                  x2={ux}
                  y2={layout.totalH - 12}
                  stroke="var(--util-pinch)"
                  strokeWidth={1.1}
                  strokeDasharray="4 3"
                  opacity={0.7}
                />
                <text x={ux} y={layout.totalH - 3} textAnchor="middle" fontSize={9} fill="var(--util-pinch)" className="num">
                  УТП {up.t_hot_actual.toFixed(0)}/{up.t_cold_actual.toFixed(0)}
                </text>
              </g>
            );
          })}

          {/* Separator between Hot and Cold regions */}
          <line
            x1={20}
            y1={layout.dividerY}
            x2={W - 20}
            y2={layout.dividerY}
            stroke="var(--border-subtle)"
            strokeWidth={1}
            strokeDasharray="3 3"
          />

          {/* Utility Rails */}
          {layout.utilRows.map((ur) => {
            const isSel = selected.kind === "utility" && selected.id === ur.id;
            const color = ur.kind === "Hot" ? "var(--hot)" : "var(--cold)";
            const side: ExchangerSide = { Utility: { utility_id: ur.id } };
            return (
              <g
                key={`util-${ur.id}`}
                className="cursor-pointer"
                onClick={(e) => handleSideClick(e, ur.kind === "Hot" ? "hot" : "cold", side, ur.name)}
                onContextMenu={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  onSelect({ kind: "utility", id: ur.id });
                  setCtxMenu({ kind: "utility", id: ur.id, label: `U${ur.id}: ${ur.name}`, x: e.clientX, y: e.clientY });
                }}
              >
                <rect
                  x={X_LEFT}
                  y={ur.y - 10}
                  width={X_RIGHT - X_LEFT}
                  height={20}
                  rx={3}
                  fill={isSel ? "var(--bg-selected)" : ur.kind === "Hot" ? "var(--hot-soft)" : "var(--cold-soft)"}
                  stroke={color}
                  strokeWidth={isSel ? 1.8 : 1}
                  strokeDasharray="4 2"
                />
                <text x={X_LEFT - 8} y={ur.y + 4} textAnchor="end" fontSize={10} fontWeight={600} fill={color}>
                  U{ur.id}: {ur.name.length > 22 ? `${ur.name.slice(0, 21)}…` : ur.name}
                </text>
                <text x={X_RIGHT + 8} y={ur.y + 4} fontSize={10} fill={color} className="num">
                  {ur.tStr}
                </text>
              </g>
            );
          })}

          {/* Process Streams (with Split Branches & Integrity Area tint) */}
          {layout.streamRows.map(({ stream: s, y, branchYs }) => {
            const kind = streamKind(s);
            const isHot = kind === "Hot";
            const color = isHot ? "var(--hot)" : "var(--cold)";
            const ts = streamTs(s);
            const tt = streamTt(s);
            const mcp = streamMcp(s);
            const stStatus = hen_eval.streams.find((st) => st.stream_id === s.id);
            const isSel = selected.kind === "stream" && selected.id === s.id;
            const feasBadge = getFeasibilityBadge(s.id);
            const sp = doc.splits.find((x) => x.stream_id === s.id);

            // Start/End X on grid
            const xStart = isHot ? tempToX(ts, "Hot") : tempToX(tt, "Cold");
            const xEnd = isHot ? tempToX(tt, "Hot") : tempToX(ts, "Cold");
            const x1 = Math.max(X_LEFT + 6, Math.min(xStart, xEnd));
            const x2 = Math.min(X_RIGHT - 6, Math.max(xStart, xEnd));
            const safeX1 = Math.min(x1, x2 - 40);
            const safeX2 = Math.max(x2, safeX1 + 40);

            const areaObj = doc.integrity_areas.find(
              (a) => a.stream_ids.includes(s.id) || a.id === s.integrity_area_id
            );

            return (
              <g
                key={`stream-${s.id}`}
                onMouseEnter={() => onHoverStream?.(s.id)}
                onMouseLeave={() => onHoverStream?.(null)}
                onContextMenu={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  onSelect({ kind: "stream", id: s.id });
                  setCtxMenu({
                    kind: "stream",
                    id: s.id,
                    label: `${isHot ? "H" : "C"}${s.id}: ${s.name || (isHot ? "Горячий" : "Холодный")}`,
                    x: e.clientX,
                    y: e.clientY,
                  });
                }}
              >
                {/* Integrity area tint (kept in exports) */}
                {areaObj && (
                  <rect
                    x={16}
                    y={(branchYs.length ? branchYs[0] : y) - 16}
                    width={W - 32}
                    height={(branchYs.length ? branchYs[branchYs.length - 1] - branchYs[0] : 0) + 32}
                    rx={3}
                    fill={`${areaObj.color}12`}
                    stroke={areaObj.color}
                    strokeWidth={0.6}
                    pointerEvents="none"
                  />
                )}
                {/* Interactive selection highlight (stripped from exported SVG/PNG) */}
                {isSel && (
                  <rect
                    data-export-ignore="true"
                    x={16}
                    y={(branchYs.length ? branchYs[0] : y) - 16}
                    width={W - 32}
                    height={(branchYs.length ? branchYs[branchYs.length - 1] - branchYs[0] : 0) + 32}
                    rx={3}
                    fill="var(--bg-selected)"
                    stroke="var(--accent)"
                    strokeWidth={1}
                    pointerEvents="none"
                  />
                )}

                {/* Left stream label (double-click opens Stream Editor) */}
                <g
                  className="cursor-pointer"
                  onClick={(e) =>
                    handleSideClick(
                      e,
                      isHot ? "hot" : "cold",
                      { ProcessStream: { stream_id: s.id, branch: null } },
                      `S${s.id} (${s.name || kind})`
                    )
                  }
                  onDoubleClick={(e) => {
                    e.stopPropagation();
                    onOpenStreamEditor(s.id);
                  }}
                >
                  <text x={18} y={y - 3} fontSize={fs + 1} fontWeight={700} fill={color}>
                    {isHot ? "H" : "C"}
                    {s.id}{" "}
                    <tspan fontWeight={500} fill="var(--text-main)">
                      {(s.name || (isHot ? "Горячий" : "Холодный")).slice(0, 15)}
                    </tspan>
                  </text>
                  {format.showStreamCp && (
                    <text x={18} y={y + 11} fontSize={Math.max(8, fs - 0.5)} fill="var(--text-muted)" className="num">
                      {s.is_phase_change ? "фаз. перех." : `CP=${mcp?.toFixed(2) ?? "—"}`} · {Math.abs(streamDh(s)).toFixed(0)} кВт
                    </text>
                  )}
                </g>

                {/* Main Rail OR Ranged 4-Segment Split Parallel Branches (HINT Dialog 151/152) */}
                {branchYs.length >= 2 && sp ? (
                  (() => {
                    const isRanged =
                      !sp.is_isothermal &&
                      (sp.t_from !== undefined && sp.t_from !== null);
                    const tFromVal = sp.t_from ?? ts;
                    const tMixVal = sp.t_mix ?? tt;
                    const rawFromX = isRanged ? tempToX(tFromVal, kind) : isHot ? safeX1 + 24 : safeX2 - 24;
                    const rawMixX = isRanged ? tempToX(tMixVal, kind) : isHot ? safeX2 - 24 : safeX1 + 24;

                    let xFrom: number;
                    let xMix: number;
                    if (isHot) {
                      xFrom = Math.max(safeX1 + 14, Math.min(safeX2 - 58, rawFromX));
                      xMix = Math.max(xFrom + 46, Math.min(safeX2 - 14, rawMixX));
                    } else {
                      xFrom = Math.min(safeX2 - 14, Math.max(safeX1 + 58, rawFromX));
                      xMix = Math.min(xFrom - 46, Math.max(safeX1 + 14, rawMixX));
                    }
                    const xLeftSplit = Math.min(xFrom, xMix);
                    const xRightSplit = Math.max(xFrom, xMix);
                    const mainSide: ExchangerSide = { ProcessStream: { stream_id: s.id, branch: null } };

                    return (
                      <g>
                        {/* Left unsplit main segment (Hot upstream / Cold downstream) */}
                        <g
                          className="cursor-pointer"
                          onClick={(e) =>
                            handleSideClick(e, isHot ? "hot" : "cold", mainSide, `S${s.id} (осн.)`)
                          }
                        >
                          <line x1={safeX1} y1={y} x2={xLeftSplit} y2={y} stroke="transparent" strokeWidth={14} />
                          <line
                            x1={safeX1}
                            y1={y}
                            x2={xLeftSplit}
                            y2={y}
                            stroke={color}
                            strokeWidth={2.2}
                            markerStart={!isHot ? "url(#arr-cold)" : undefined}
                          />
                        </g>
                        {/* Right unsplit main segment (Hot downstream / Cold upstream) */}
                        <g
                          className="cursor-pointer"
                          onClick={(e) =>
                            handleSideClick(e, isHot ? "hot" : "cold", mainSide, `S${s.id} (осн.)`)
                          }
                        >
                          <line x1={xRightSplit} y1={y} x2={safeX2} y2={y} stroke="transparent" strokeWidth={14} />
                          <line
                            x1={xRightSplit}
                            y1={y}
                            x2={safeX2}
                            y2={y}
                            stroke={color}
                            strokeWidth={2.2}
                            markerEnd={isHot ? "url(#arr-hot)" : undefined}
                          />
                        </g>

                        {/* Parallel Branches */}
                        {branchYs.map((by, bi) => {
                          const frac = sp.fractions[bi] ?? 0.5;
                          const tToB = sp.t_to_branches?.[bi];
                          const bSide: ExchangerSide = { ProcessStream: { stream_id: s.id, branch: bi } };
                          const bend = Math.min(14, (xRightSplit - xLeftSplit) * 0.22);
                          return (
                            <g
                              key={`br-${bi}`}
                              className="cursor-pointer"
                              onClick={(e) =>
                                handleSideClick(
                                  e,
                                  isHot ? "hot" : "cold",
                                  bSide,
                                  `S${s.id}[ветвь ${bi + 1}: ${(frac * 100).toFixed(0)}%]`
                                )
                              }
                            >
                              <path
                                d={`M ${xLeftSplit} ${y} L ${xLeftSplit + bend} ${by} L ${xRightSplit - bend} ${by} L ${xRightSplit} ${y}`}
                                fill="none"
                                stroke={color}
                                strokeWidth={1.8}
                              />
                              <line
                                x1={xLeftSplit + bend}
                                y1={by}
                                x2={xRightSplit - bend}
                                y2={by}
                                stroke="transparent"
                                strokeWidth={12}
                              />
                              <text
                                x={xLeftSplit + bend + 5}
                                y={by - 3}
                                fontSize={8.8}
                                fontWeight={600}
                                fill={color}
                                className="num"
                              >
                                в{bi + 1}: {(frac * 100).toFixed(0)}%
                                {mcp ? ` (CP=${(mcp * frac).toFixed(2)})` : ""}
                                {isRanged && tToB !== undefined ? ` →${tToB.toFixed(0)}` : ""}
                              </text>
                            </g>
                          );
                        })}

                        {/* Bifurcation & Mixing nodes (double-click opens SplitStreamModal) */}
                        <g
                          className="cursor-pointer"
                          onDoubleClick={(e) => {
                            e.stopPropagation();
                            onOpenSplitModal(s.id);
                          }}
                        >
                          <circle cx={xFrom} cy={y} r={4} fill={color} />
                          <circle cx={xMix} cy={y} r={4} fill="var(--bg-paper)" stroke={color} strokeWidth={1.8} />
                          {isRanged && Math.abs(tFromVal - ts) > 0.2 && (
                            <text x={xFrom} y={y - 8} textAnchor="middle" fontSize={8.5} fontWeight={600} fill={color} className="num">
                              {tFromVal.toFixed(0)}
                            </text>
                          )}
                          {isRanged && Math.abs(tMixVal - tt) > 0.2 && (
                            <text x={xMix} y={y - 8} textAnchor="middle" fontSize={8.5} fontWeight={600} fill={color} className="num">
                              {tMixVal.toFixed(0)}
                            </text>
                          )}
                        </g>
                      </g>
                    );
                  })()
                ) : (
                  <g
                    className="cursor-pointer"
                    onClick={(e) =>
                      handleSideClick(
                        e,
                        isHot ? "hot" : "cold",
                        { ProcessStream: { stream_id: s.id, branch: null } },
                        `S${s.id} (${s.name || kind})`
                      )
                    }
                  >
                    {/* Wide invisible hit target */}
                    <line x1={safeX1} y1={y} x2={safeX2} y2={y} stroke="transparent" strokeWidth={16} />
                    {s.is_phase_change ? (
                      <>
                        <line x1={safeX1} y1={y - 2} x2={safeX2} y2={y - 2} stroke={color} strokeWidth={1.6} />
                        <line x1={safeX1} y1={y + 2} x2={safeX2} y2={y + 2} stroke={color} strokeWidth={1.6} />
                      </>
                    ) : (
                      <line
                        x1={safeX1}
                        y1={y}
                        x2={safeX2}
                        y2={y}
                        stroke={color}
                        strokeWidth={isSel ? 3 : 2.2}
                        markerEnd={isHot ? "url(#arr-hot)" : undefined}
                        markerStart={!isHot ? "url(#arr-cold)" : undefined}
                      />
                    )}
                  </g>
                )}

                {/* Endpoint temperatures */}
                <text x={safeX1 - 4} y={y - 5} textAnchor="end" fontSize={fs} fontWeight={600} fill="var(--text-main)" className="num">
                  {(isHot ? ts : tt).toFixed(1)}
                </text>
                <text x={safeX2 + 4} y={y - 5} textAnchor="start" fontSize={fs} fontWeight={600} fill="var(--text-main)" className="num">
                  {(isHot ? tt : ts).toFixed(1)}
                </text>

                {/* Feasibility badge during connect mode (UI-only, excluded from SVG/PNG export) */}
                {feasBadge && (
                  <g data-export-ignore="true">
                    <rect
                      x={X_RIGHT + 14}
                      y={y - 10}
                      width={58}
                      height={18}
                      rx={3}
                      fill={feasBadge === "ok" ? "var(--recovery-soft)" : "var(--pinch-soft)"}
                      stroke={feasBadge === "ok" ? "var(--recovery)" : "var(--pinch)"}
                    />
                    <text
                      x={X_RIGHT + 43}
                      y={y + 3}
                      textAnchor="middle"
                      fontSize={9.5}
                      fontWeight={700}
                      fill={feasBadge === "ok" ? "var(--recovery)" : "var(--pinch)"}
                    >
                      {feasBadge === "ok" ? "✓ CP OK" : "⚠ CP"}
                    </text>
                  </g>
                )}

                {/* Right remaining duty indicator */}
                {format.showRemainingDuty && !feasBadge && stStatus && (
                  <text
                    x={X_RIGHT + 14}
                    y={y + 4}
                    fontSize={fs}
                    className="num"
                    fill={
                      stStatus.over_assigned
                        ? "var(--danger)"
                        : stStatus.is_complete
                        ? "var(--recovery)"
                        : "var(--text-muted)"
                    }
                    fontWeight={stStatus.is_complete ? 700 : 500}
                  >
                    {stStatus.is_complete
                      ? "✓ 100%"
                      : `ост. ${stStatus.remaining_duty.toFixed(0)} кВт`}
                  </text>
                )}
              </g>
            );
          })}

          {/* Live vertical drag guide when moving an exchanger node along its stream */}
          {dragHx && (
            <line
              data-export-ignore="true"
              x1={dragHx.guideX}
              y1={24}
              x2={dragHx.guideX}
              y2={layout.totalH - 12}
              stroke={dragHx.snappedVertical ? "var(--recovery)" : "var(--accent)"}
              strokeWidth={dragHx.snappedVertical ? 1.6 : 1.1}
              strokeDasharray="4 3"
              opacity={0.8}
              pointerEvents="none"
            />
          )}

          {/* Placed Heat Exchangers */}
          {exchangerCoords.map(({ hx, res, xHot, xCold }) => {
            const yHot = layout.yMap.get(sideKey(hx.hot));
            const yCold = layout.yMap.get(sideKey(hx.cold));
            const isSel = selected.kind === "exchanger" && selected.id === hx.id;
            const hasErr = res?.issues.some((i) => i.severity === "Error") ?? false;
            const hasCross = (res?.cross_pinch_heat ?? 0) > 1e-3 || (res?.utility_pinch_penalty ?? 0) > 1e-3;
            const loopSign = stepSignMap.get(hx.id);

            const strokeCol = loopSign
              ? loopSign > 0
                ? "#0284c7"
                : "#db2777"
              : hasErr
              ? "var(--danger)"
              : hasCross
              ? "var(--pinch)"
              : isSel
              ? "var(--accent)"
              : "var(--text-main)";

            const kind = res?.kind ?? "Recuperative";

            if (kind === "Recuperative" && yHot !== undefined && yCold !== undefined) {
              const xMid = 0.5 * (xHot + xCold);
              const yMid = 0.5 * (yHot + yCold);
              return (
                <g
                  key={`hx-${hx.id}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    if (justDraggedRef.current) return;
                    if (e.shiftKey) {
                      toggleManualStep(hx.id);
                    } else {
                      onSelect({ kind: "exchanger", id: hx.id });
                    }
                  }}
                  onDoubleClick={(e) => {
                    e.stopPropagation();
                    onSelect({ kind: "exchanger", id: hx.id });
                    onOpenEditExchangerSpec(hx.id);
                  }}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    onSelect({ kind: "exchanger", id: hx.id });
                    setCtxMenu({ kind: "exchanger", id: hx.id, label: `ТО #${hx.id} (${hx.name})`, x: e.clientX, y: e.clientY });
                  }}
                >
                  {/* Connecting bar (tilts smoothly between xHot and xCold; dragging bar moves whole HX) */}
                  <g
                    className="cursor-ew-resize"
                    onMouseDown={(e) => startExchangerDrag(e, hx, "both", xHot, xCold)}
                  >
                    <line
                      x1={xHot}
                      y1={yHot}
                      x2={xCold}
                      y2={yCold}
                      stroke="transparent"
                      strokeWidth={14}
                    />
                    <line
                      x1={xHot}
                      y1={yHot}
                      x2={xCold}
                      y2={yCold}
                      stroke={strokeCol}
                      strokeWidth={loopSign || isSel ? 3 : 2}
                    />
                    {/* Duty badge at midpoint */}
                    {format.showDutyBadges && (
                      <>
                        <rect
                          x={xMid - 27}
                          y={yMid - 9}
                          width={54}
                          height={17}
                          rx={3}
                          fill="var(--bg-paper)"
                          stroke={strokeCol}
                          strokeWidth={1}
                        />
                        <text x={xMid} y={yMid + 3} textAnchor="middle" fontSize={Math.max(8, fs - 0.5)} fontWeight={700} fill={strokeCol} className="num">
                          {hx.duty.toFixed(0)}
                        </text>
                      </>
                    )}
                  </g>

                  {/* Hot node (drag independently left/right along hot stream!) */}
                  <g
                    className="cursor-ew-resize"
                    onMouseDown={(e) => startExchangerDrag(e, hx, "hot", xHot, xCold)}
                  >
                    <title>Потяните влево/вправо, чтобы сдвинуть горячий узел ТО #{hx.id} по потоку</title>
                    <circle cx={xHot} cy={yHot} r={12} fill="var(--bg-paper)" stroke={strokeCol} strokeWidth={loopSign || isSel ? 2.5 : 1.8} />
                    <text x={xHot} y={yHot + 3.5} textAnchor="middle" fontSize={fs} fontWeight={700} fill={strokeCol} className="num">
                      {hx.id}
                    </text>
                  </g>

                  {/* Cold node (drag independently left/right along cold stream!) */}
                  <g
                    className="cursor-ew-resize"
                    onMouseDown={(e) => startExchangerDrag(e, hx, "cold", xHot, xCold)}
                  >
                    <title>Потяните влево/вправо, чтобы сдвинуть холодный узел ТО #{hx.id} по потоку</title>
                    <circle cx={xCold} cy={yCold} r={12} fill="var(--bg-paper)" stroke={strokeCol} strokeWidth={loopSign || isSel ? 2.5 : 1.8} />
                    <text x={xCold} y={yCold + 3.5} textAnchor="middle" fontSize={fs} fontWeight={700} fill={strokeCol} className="num">
                      {hx.id}
                    </text>
                  </g>

                  {/* Loop sign pill */}
                  {loopSign && (
                    <text x={xHot + 15} y={yHot - 10} fontSize={fs} fontWeight={800} fill={strokeCol} className="num">
                      {loopSign > 0 ? "+ΔQ" : "−ΔQ"}
                    </text>
                  )}
                  {/* Inline endpoint temperatures anchored to each independent node */}
                  {format.showInlineTemps && (
                    <>
                      <text x={xHot - 15} y={yHot - 10} textAnchor="end" fontSize={Math.max(7.5, fs - 1.5)} fill="var(--text-muted)" className="num">
                        {hx.t_hot_in.toFixed(1)}
                      </text>
                      <text x={xHot + 15} y={yHot + 17} textAnchor="start" fontSize={Math.max(7.5, fs - 1.5)} fill="var(--text-muted)" className="num">
                        {hx.t_hot_out.toFixed(1)}
                      </text>
                      <text x={xCold - 15} y={yCold - 10} textAnchor="end" fontSize={Math.max(7.5, fs - 1.5)} fill="var(--text-muted)" className="num">
                        {hx.t_cold_out.toFixed(1)}
                      </text>
                      <text x={xCold + 15} y={yCold + 17} textAnchor="start" fontSize={Math.max(7.5, fs - 1.5)} fill="var(--text-muted)" className="num">
                        {hx.t_cold_in.toFixed(1)}
                      </text>
                    </>
                  )}
                </g>
              );
            }

            // Heater or Cooler node (process circle glides along its stream; utility end can stay aligned)
            const isHeater = kind === "Heater";
            const yNode = isHeater ? yCold : yHot;
            const yUtil = isHeater ? yHot : yCold;
            const xNode = isHeater ? xCold : xHot;
            if (yNode === undefined) return null;
            const uColor = isHeater ? "var(--hot)" : "var(--cold)";

            return (
              <g
                key={`hx-${hx.id}`}
                className="cursor-ew-resize"
                onMouseDown={(e) =>
                  startExchangerDrag(e, hx, isHeater ? "cold" : "hot", xNode, xNode)
                }
                onClick={(e) => {
                  e.stopPropagation();
                  if (justDraggedRef.current) return;
                  if (e.shiftKey) {
                    toggleManualStep(hx.id);
                  } else {
                    onSelect({ kind: "exchanger", id: hx.id });
                  }
                }}
                onDoubleClick={(e) => {
                  e.stopPropagation();
                  onSelect({ kind: "exchanger", id: hx.id });
                  onOpenEditExchangerSpec(hx.id);
                }}
                onContextMenu={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  onSelect({ kind: "exchanger", id: hx.id });
                  setCtxMenu({ kind: "exchanger", id: hx.id, label: `${isHeater ? "H" : "C"}${hx.id} (${hx.name})`, x: e.clientX, y: e.clientY });
                }}
              >
                <title>Потяните влево/вправо, чтобы переместить {isHeater ? "нагреватель" : "холодильник"} по потоку</title>
                {showUtilities && yUtil !== undefined && (
                  <line x1={xNode} y1={yNode} x2={xNode} y2={yUtil} stroke={uColor} strokeWidth={1.6} strokeDasharray="3 2" />
                )}
                <circle
                  cx={xNode}
                  cy={yNode}
                  r={13}
                  fill={isHeater ? "var(--hot-soft)" : "var(--cold-soft)"}
                  stroke={loopSign ? strokeCol : hasErr || hasCross ? "var(--danger)" : uColor}
                  strokeWidth={isSel || loopSign ? 2.6 : 1.9}
                />
                <text x={xNode} y={yNode + 4} textAnchor="middle" fontSize={fs + 0.5} fontWeight={800} fill={uColor} className="num">
                  {isHeater ? `H${hx.id}` : `C${hx.id}`}
                </text>
                {loopSign && (
                  <text x={xNode + 15} y={yNode - 10} fontSize={fs} fontWeight={800} fill={strokeCol} className="num">
                    {loopSign > 0 ? "+ΔQ" : "−ΔQ"}
                  </text>
                )}
                {format.showDutyBadges && (
                  <text x={xNode} y={yNode + 24} textAnchor="middle" fontSize={Math.max(8, fs - 0.5)} fontWeight={600} fill={uColor} className="num">
                    {hx.duty.toFixed(0)} кВт
                  </text>
                )}
              </g>
            );
          })}
        </svg>
        )}

        {/* Right-Click CAD Context Menu */}
        {ctxMenu && (
          <div
            className="no-print studio-popover fixed z-50 min-w-[225px] p-1 rounded-xl text-[11.5px]"
            style={{
              left: Math.min(ctxMenu.x, window.innerWidth - 240),
              top: Math.min(ctxMenu.y, window.innerHeight - 220),
            }}
            onClick={(e) => e.stopPropagation()}
          >
            <div
              className="px-2.5 py-1.5 text-[10.5px] font-semibold border-b mb-1 truncate"
              style={{ color: "var(--text-muted)", borderColor: "var(--border-subtle)" }}
            >
              {ctxMenu.label}
            </div>
            {ctxMenu.kind === "stream" && (
              <>
                <button
                  className="w-full px-2.5 py-1 text-left hover:bg-[var(--bg-hover)]"
                  onClick={() => {
                    onOpenStreamEditor(ctxMenu.id);
                    setCtxMenu(null);
                  }}
                >
                  Редактировать поток (мастер)…
                </button>
                <button
                  className="w-full px-2.5 py-1 text-left hover:bg-[var(--bg-hover)]"
                  onClick={() => {
                    onSelect({ kind: "stream", id: ctxMenu.id });
                    setCtxMenu(null);
                  }}
                >
                  Свойства потока (Инспектор)
                </button>
                <button
                  className="w-full px-2.5 py-1 text-left hover:bg-[var(--bg-hover)]"
                  onClick={() => {
                    onOpenSplitModal(ctxMenu.id);
                    setCtxMenu(null);
                  }}
                >
                  Разветвить / сплит (Dialog 151)…
                </button>
                <button
                  className="w-full px-2.5 py-1 text-left hover:bg-[var(--bg-hover)]"
                  onClick={() => {
                    onOpenHtcWizard(ctxMenu.id);
                    setCtxMenu(null);
                  }}
                >
                  Мастер теплоотдачи h (10 формул)…
                </button>
                <button
                  className="w-full px-2.5 py-1 text-left hover:bg-[var(--bg-hover)]"
                  onClick={() => {
                    onOpenCostWizard(ctxMenu.id);
                    setCtxMenu(null);
                  }}
                >
                  Мастер стоимости (CEPCI)…
                </button>
                <div className="my-1 border-t" style={{ borderColor: "var(--border-subtle)" }} />
                <button
                  className="w-full px-2.5 py-1 text-left hover:bg-[var(--bg-hover)]"
                  style={{ color: "var(--danger)" }}
                  onClick={() => {
                    onRemoveStream(ctxMenu.id);
                    setCtxMenu(null);
                  }}
                >
                  Удалить поток
                </button>
              </>
            )}
            {ctxMenu.kind === "exchanger" && (
              <>
                <button
                  className="w-full px-2.5 py-1 text-left hover:bg-[var(--bg-hover)]"
                  onClick={() => {
                    onOpenEditExchangerSpec(ctxMenu.id);
                    setCtxMenu(null);
                  }}
                >
                  Спецификация ТО (Dialog 138)…
                </button>
                <button
                  className="w-full px-2.5 py-1 text-left hover:bg-[var(--bg-hover)]"
                  onClick={() => {
                    toggleManualStep(ctxMenu.id);
                    setCtxMenu(null);
                  }}
                >
                  {manualSteps.some((s) => s.exchanger_id === ctxMenu.id)
                    ? "Убрать из ручной петли/пути"
                    : "Добавить в ручную петлю/путь (Shift+клик)"}
                </button>
                <button
                  className="w-full px-2.5 py-1 text-left hover:bg-[var(--bg-hover)]"
                  onClick={() => {
                    onOpenThermalVerify(ctxMenu.id);
                    setCtxMenu(null);
                  }}
                >
                  Поверочный тепловой расчёт (НПЗ)…
                </button>
                {(() => {
                  const found = exchangerCoords.find((c) => c.hx.id === ctxMenu.id);
                  if (!found) return null;
                  const isTilted = Math.abs(found.xHot - found.xCold) > 1.5;
                  const hasCustom =
                    found.hx.diagram_x != null ||
                    found.hx.diagram_x_hot != null ||
                    found.hx.diagram_x_cold != null;
                  return (
                    <>
                      {isTilted && (
                        <button
                          className="w-full px-2.5 py-1 text-left hover:bg-[var(--bg-hover)]"
                          onClick={() => {
                            const mid = Number((0.5 * (found.xHot + found.xCold)).toFixed(1));
                            onMoveExchangerPos(ctxMenu.id, mid, mid);
                            setCtxMenu(null);
                          }}
                        >
                          Выровнять вертикально
                        </button>
                      )}
                      {hasCustom && (
                        <button
                          className="w-full px-2.5 py-1 text-left hover:bg-[var(--bg-hover)]"
                          onClick={() => {
                            onMoveExchangerPos(ctxMenu.id, null, null);
                            setCtxMenu(null);
                          }}
                        >
                          Сбросить позицию по потоку (авто)
                        </button>
                      )}
                    </>
                  );
                })()}
                <div className="my-1 border-t" style={{ borderColor: "var(--border-subtle)" }} />
                <button
                  className="w-full px-2.5 py-1 text-left hover:bg-[var(--bg-hover)]"
                  style={{ color: "var(--danger)" }}
                  onClick={() => {
                    onRemoveExchanger(ctxMenu.id);
                    setCtxMenu(null);
                  }}
                >
                  Удалить теплообменник
                </button>
              </>
            )}
            {ctxMenu.kind === "utility" && (
              <>
                <button
                  className="w-full px-2.5 py-1 text-left hover:bg-[var(--bg-hover)]"
                  onClick={() => {
                    onSelect({ kind: "utility", id: ctxMenu.id });
                    setCtxMenu(null);
                  }}
                >
                  Свойства утилиты (Инспектор)
                </button>
                <div className="my-1 border-t" style={{ borderColor: "var(--border-subtle)" }} />
                <button
                  className="w-full px-2.5 py-1 text-left hover:bg-[var(--bg-hover)]"
                  style={{ color: "var(--danger)" }}
                  onClick={() => {
                    onRemoveUtility(ctxMenu.id);
                    setCtxMenu(null);
                  }}
                >
                  Удалить утилиту
                </button>
              </>
            )}
          </div>
        )}
      </div>
    </div>
  );
};
