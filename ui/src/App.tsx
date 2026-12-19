import React, { Suspense, lazy, useCallback, useEffect, useRef, useState } from "react";
import {
  Activity,
  BarChart3,
  BookOpen,
  Columns2,
  Compass,
  DollarSign,
  FilePlus2,
  FileText,
  Flame,
  FolderOpen,
  GitBranch,
  HelpCircle,
  Layers,
  LayoutGrid,
  Moon,
  PanelBottom,
  PanelLeft,
  PanelRight,
  Plus,
  Redo2,
  Save,
  SlidersHorizontal,
  Sparkles,
  Sun,
  TrendingUp,
  Undo2,
  Wrench,
  X,
  Zap,
} from "lucide-react";
import {
  analyzeWorkspace,
  applyLoopPathShift,
  autoCalculateSplitTemps,
  exportIntFile,
  getFileMtime,
  isTauriRuntime,
  listSampleIntFiles,
  newDemoWorkspace,
  newEmptyWorkspace,
  openIntFile,
  openJsonFile,
  pickExportIntFile,
  pickOpenProjectFile,
  pickSaveProjectFile,
  placeExchanger,
  placeParametricExchanger,
  removeExchanger,
  saveJsonFile,
  setRangedSplit,
  sweepDtMin,
  updateExchanger,
} from "./api/tauriBridge";
import type { PendingAiPrompt } from "./components/dock/AiAssistantPanel";
import { BottomDock, type NetworkBaseline } from "./components/dock/BottomDock";
import { InspectorPanel } from "./components/dock/InspectorPanel";
import { ProjectExplorer } from "./components/dock/ProjectExplorer";
import {
  GridDiagramCanvas,
  type GridToolMode,
  type RecentFileEntry,
  type SelectedEntity,
} from "./components/grid/GridDiagramCanvas";

// Code-split heavy chart views, AI drawer, and modals into lazy chunks for fast startup
const AiAssistantPanel = lazy(() =>
  import("./components/dock/AiAssistantPanel").then((m) => ({ default: m.AiAssistantPanel }))
);
const CompositeCurvesView = lazy(() =>
  import("./components/charts/EngineeringCharts").then((m) => ({ default: m.CompositeCurvesView }))
);
const GccView = lazy(() =>
  import("./components/charts/EngineeringCharts").then((m) => ({ default: m.GccView }))
);
const CascadeView = lazy(() =>
  import("./components/charts/EngineeringCharts").then((m) => ({ default: m.CascadeView }))
);
const DfpView = lazy(() =>
  import("./components/charts/EngineeringCharts").then((m) => ({ default: m.DfpView }))
);
const SuperTargetView = lazy(() =>
  import("./components/charts/EngineeringCharts").then((m) => ({ default: m.SuperTargetView }))
);
const ExergyView = lazy(() =>
  import("./components/charts/EngineeringCharts").then((m) => ({ default: m.ExergyView }))
);
const RetrofitView = lazy(() =>
  import("./components/charts/EngineeringCharts").then((m) => ({ default: m.RetrofitView }))
);
const SensitivityView = lazy(() =>
  import("./components/charts/EngineeringCharts").then((m) => ({ default: m.SensitivityView }))
);
const CostAndLangModal = lazy(() =>
  import("./components/modals/WorkstationModals").then((m) => ({ default: m.CostAndLangModal }))
);
const FeasibilityModal = lazy(() =>
  import("./components/modals/WorkstationModals").then((m) => ({ default: m.FeasibilityModal }))
);
const HtcWizardModal = lazy(() =>
  import("./components/modals/WorkstationModals").then((m) => ({ default: m.HtcWizardModal }))
);
const IntegrityAreasModal = lazy(() =>
  import("./components/modals/WorkstationModals").then((m) => ({ default: m.IntegrityAreasModal }))
);
const ReportModal = lazy(() =>
  import("./components/modals/WorkstationModals").then((m) => ({ default: m.ReportModal }))
);
const ThermalVerifyModal = lazy(() =>
  import("./components/modals/WorkstationModals").then((m) => ({ default: m.ThermalVerifyModal }))
);
const ExchangerSpecModal = lazy(() =>
  import("./components/modals/ExchangerSpecModal").then((m) => ({ default: m.ExchangerSpecModal }))
);
const SplitStreamModal = lazy(() =>
  import("./components/modals/SplitStreamModal").then((m) => ({ default: m.SplitStreamModal }))
);
const GridFormatModal = lazy(() =>
  import("./components/modals/GridFormatAndPlotsModals").then((m) => ({ default: m.GridFormatModal }))
);
const MorePlotsModal = lazy(() =>
  import("./components/modals/GridFormatAndPlotsModals").then((m) => ({ default: m.MorePlotsModal }))
);
const NewProjectModal = lazy(() =>
  import("./components/modals/ProjectAuthoringModals").then((m) => ({ default: m.NewProjectModal }))
);
const StreamEditorModal = lazy(() =>
  import("./components/modals/ProjectAuthoringModals").then((m) => ({ default: m.StreamEditorModal }))
);
import {
  DEFAULT_GRID_FORMAT,
  defaultPhysicalProps,
  type ExchangerSide,
  type GridFormatSettings,
  type HeatExchanger,
  type HeatLoadLoop,
  type HeatLoadPath,
  type NewEmptyWorkspaceRequest,
  type PhysicalProperties,
  type PlaceExchangerRequest,
  type PlaceParametricExchangerRequest,
  type SampleFileInfo,
  type ShiftStep,
  type Stream,
  type StreamSplit,
  type WorkspaceAnalysis,
  type WorkspaceDocument,
} from "./types/hint";

type MainTab =
  | "grid"
  | "composite"
  | "gcc"
  | "cascade"
  | "dfp"
  | "supertarget"
  | "exergy"
  | "retrofit"
  | "sensitivity";

const TABS: { id: MainTab; label: string; short: string; icon: React.ReactNode }[] = [
  { id: "grid", label: "Сетка ТО", short: "Сетка ТО", icon: <LayoutGrid size={12} /> },
  { id: "composite", label: "Составные кривые", short: "СК", icon: <TrendingUp size={12} /> },
  { id: "gcc", label: "БСК и утилиты", short: "БСК", icon: <Flame size={12} /> },
  { id: "cascade", label: "Каскад (PTA)", short: "Каскад", icon: <BarChart3 size={12} /> },
  { id: "dfp", label: "График ДС (DFP)", short: "DFP", icon: <Compass size={12} /> },
  { id: "supertarget", label: "Супертаргетинг", short: "ΔTmin", icon: <SlidersHorizontal size={12} /> },
  { id: "exergy", label: "Эксергия", short: "Эксергия", icon: <Zap size={12} /> },
  { id: "retrofit", label: "Реконструкция", short: "Retrofit", icon: <Wrench size={12} /> },
  { id: "sensitivity", label: "Чувствительность", short: "Ч/П±", icon: <Activity size={12} /> },
];

type ActiveModal =
  | { kind: "none" }
  | { kind: "htc"; streamId: number }
  | { kind: "thermal"; exchangerId: number }
  | { kind: "exchangerSpec"; exchangerId: number | null; hot?: ExchangerSide; cold?: ExchangerSide }
  | { kind: "split"; streamId: number; initialTFrom?: number | null }
  | { kind: "cost"; targetStreamId: number | null }
  | { kind: "feasibility" }
  | { kind: "areas" }
  | { kind: "report" }
  | { kind: "gridFormat" }
  | { kind: "morePlots" }
  | { kind: "newProject" }
  | { kind: "streamEditor"; streamId: number | null; initialIsHot?: boolean }
  | { kind: "about" };

const AUTOSAVE_DOC_KEY = "hitori_autosave_doc_v1";
const AUTOSAVE_CFG_KEY = "hitori_autosave_minutes_v1";
const GRID_FORMAT_KEY = "hitori_grid_format_v1";
const RECENT_FILES_KEY = "hitori_recent_files_v1";
const RIGHT_WIDTH_KEY = "hitori_right_width_v1";

interface AutosavePayload {
  savedAt: string;
  document: WorkspaceDocument;
}

type MenuId =
  | "file"
  | "edit"
  | "view"
  | "streams"
  | "hen"
  | "charts"
  | "tools"
  | "help";

const MAX_HISTORY = 40;

export function App() {
  const [analysis, setAnalysis] = useState<WorkspaceAnalysis | null>(null);
  const [samples, setSamples] = useState<SampleFileInfo[]>([]);
  const [selectedSamplePath, setSelectedSamplePath] = useState<string>("");
  const [currentFilePath, setCurrentFilePath] = useState<string | null>(null);
  const [dirty, setDirty] = useState(false);
  const [externalFileChanged, setExternalFileChanged] = useState(false);
  const lastKnownMtimeRef = useRef<number | null>(null);

  // Undo / Redo history of WorkspaceDocument snapshots
  const [undoStack, setUndoStack] = useState<WorkspaceDocument[]>([]);
  const [redoStack, setRedoStack] = useState<WorkspaceDocument[]>([]);

  // Workbench UI layout state
  const [theme, setTheme] = useState<"light" | "dark">("light");
  const [activeTab, setActiveTab] = useState<MainTab>("grid");
  const [splitView, setSplitView] = useState(false);
  const [secondaryTab, setSecondaryTab] = useState<MainTab>("composite");
  const [showLeftDock, setShowLeftDock] = useState(true);
  const [showRightDock, setShowRightDock] = useState(true);
  const [rightDockTab, setRightDockTab] = useState<"inspector" | "ai">("inspector");
  const [rightWidth, setRightWidth] = useState<number>(() => {
    try {
      const raw = Number(localStorage.getItem(RIGHT_WIDTH_KEY));
      if (Number.isFinite(raw) && raw >= 280 && raw <= 620) return raw;
    } catch {
      // ignore
    }
    return 360;
  });
  const [pendingAiPrompt, setPendingAiPrompt] = useState<PendingAiPrompt | null>(null);
  const [showBottomDock, setShowBottomDock] = useState(true);
  const [bottomHeight, setBottomHeight] = useState(225);
  const [hoveredStreamId, setHoveredStreamId] = useState<number | null>(null);
  const [baseline, setBaseline] = useState<NetworkBaseline | null>(null);
  const [recentFiles, setRecentFiles] = useState<RecentFileEntry[]>(() => {
    try {
      const raw = localStorage.getItem(RECENT_FILES_KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as RecentFileEntry[];
        if (Array.isArray(parsed)) return parsed.slice(0, 8);
      }
    } catch {
      // ignore
    }
    return [];
  });

  // Grid & selection state
  const [selected, setSelected] = useState<SelectedEntity>({ kind: "none" });
  const [toolMode, setToolMode] = useState<GridToolMode>("select");
  const [showUtilitiesOnGrid, setShowUtilitiesOnGrid] = useState(true);
  const [gridFormat, setGridFormat] = useState<GridFormatSettings>(() => {
    try {
      const raw = localStorage.getItem(GRID_FORMAT_KEY);
      if (raw) return { ...DEFAULT_GRID_FORMAT, ...JSON.parse(raw) };
    } catch {
      // ignore storage errors
    }
    return DEFAULT_GRID_FORMAT;
  });
  const [highlightedLoop, setHighlightedLoop] = useState<HeatLoadLoop | null>(null);
  const [highlightedPath, setHighlightedPath] = useState<HeatLoadPath | null>(null);

  // Autosave & crash-recovery state
  const [autosaveMinutes, setAutosaveMinutes] = useState<number>(() => {
    try {
      const raw = localStorage.getItem(AUTOSAVE_CFG_KEY);
      if (raw !== null) {
        const n = Number(raw);
        if ([0, 1, 2, 5].includes(n)) return n;
      }
    } catch {
      // ignore
    }
    return 2;
  });
  const [lastAutosaveAt, setLastAutosaveAt] = useState<string | null>(null);
  const [recoveryDraft, setRecoveryDraft] = useState<AutosavePayload | null>(() => {
    try {
      const raw = localStorage.getItem(AUTOSAVE_DOC_KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as AutosavePayload;
        if (parsed?.document?.project) return parsed;
      }
    } catch {
      // ignore
    }
    return null;
  });

  // Modals, Menus & Status
  const [modal, setModal] = useState<ActiveModal>({ kind: "none" });
  const [openMenu, setOpenMenu] = useState<MenuId | null>(null);
  const [dtInput, setDtInput] = useState("10");
  const [optimizing, setOptimizing] = useState(false);
  const [busyMsg, setBusyMsg] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [toastMsg, setToastMsg] = useState<string | null>(null);
  const toastTimerRef = useRef<number | null>(null);

  const showToast = useCallback((msg: string) => {
    setToastMsg(msg);
    if (toastTimerRef.current !== null) {
      window.clearTimeout(toastTimerRef.current);
    }
    toastTimerRef.current = window.setTimeout(() => {
      setToastMsg(null);
      toastTimerRef.current = null;
    }, 2600);
  }, []);

  const dragStartY = useRef<number | null>(null);
  const dragStartHeight = useRef<number>(225);
  const dragStartX = useRef<number | null>(null);
  const dragStartWidth = useRef<number>(360);
  const menuRef = useRef<HTMLDivElement | null>(null);

  // Sync theme attribute on <html>
  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
  }, [theme]);

  // Persist grid format & autosave interval
  useEffect(() => {
    try {
      localStorage.setItem(GRID_FORMAT_KEY, JSON.stringify(gridFormat));
    } catch {
      // ignore
    }
  }, [gridFormat]);

  useEffect(() => {
    try {
      localStorage.setItem(AUTOSAVE_CFG_KEY, String(autosaveMinutes));
    } catch {
      // ignore
    }
  }, [autosaveMinutes]);

  // Periodic Autosave timer when project has unsaved edits
  useEffect(() => {
    if (autosaveMinutes <= 0 || !dirty || !analysis) return;
    const ms = autosaveMinutes * 60 * 1000;
    const timer = window.setInterval(() => {
      try {
        const now = new Date().toLocaleTimeString("ru-RU", {
          hour: "2-digit",
          minute: "2-digit",
        });
        const payload: AutosavePayload = { savedAt: now, document: analysis.document };
        localStorage.setItem(AUTOSAVE_DOC_KEY, JSON.stringify(payload));
        setLastAutosaveAt(now);
      } catch {
        // ignore quota errors
      }
    }, ms);
    return () => window.clearInterval(timer);
  }, [autosaveMinutes, dirty, analysis]);

  // Close menus on outside click
  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setOpenMenu(null);
      }
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, []);

  // Load sample list & start cleanly with a fresh empty project ready for authoring
  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        setBusyMsg("Загрузка рабочей станции…");
        const found = isTauriRuntime() ? await listSampleIntFiles().catch(() => []) : [];
        if (cancelled) return;
        setSamples(found);

        const initial = await newEmptyWorkspace();
        if (cancelled) return;
        setAnalysis(initial);
        setDtInput(String(Number(initial.document.project.dt_min.toFixed(2))));
        setDirty(false);
        setUndoStack([]);
        setRedoStack([]);
      } catch (err) {
        if (!cancelled) setErrorMsg(`Ошибка запуска: ${String(err)}`);
      } finally {
        if (!cancelled) setBusyMsg(null);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  // Commit a new WorkspaceDocument through Rust engine with Undo snapshot
  const commitDocument = useCallback(
    async (
      nextDoc: WorkspaceDocument,
      options?: { pushUndo?: boolean; markDirty?: boolean }
    ) => {
      const pushUndo = options?.pushUndo ?? true;
      const markDirty = options?.markDirty ?? true;
      setErrorMsg(null);
      try {
        const res = await analyzeWorkspace(nextDoc);
        setAnalysis((prev) => {
          if (pushUndo && prev) {
            setUndoStack((u) => [...u.slice(-(MAX_HISTORY - 1)), prev.document]);
            setRedoStack([]);
          }
          return res;
        });
        setDtInput(String(Number(res.document.project.dt_min.toFixed(2))));
        if (markDirty) setDirty(true);
      } catch (err) {
        setErrorMsg(`Ошибка расчёта: ${String(err)}`);
      }
    },
    []
  );

  // Wrapper for functional document updates from child components
  const handleUpdateDocument = useCallback(
    (updater: (doc: WorkspaceDocument) => WorkspaceDocument) => {
      if (!analysis) return;
      const next = updater(analysis.document);
      void commitDocument(next);
    },
    [analysis, commitDocument]
  );

  const handleApplyAiDocument = useCallback(
    async (nextDoc: WorkspaceDocument, toastLabel: string) => {
      await commitDocument(nextDoc, { pushUndo: true, markDirty: true });
      showToast(toastLabel);
    },
    [commitDocument, showToast]
  );

  const toggleAiDrawer = useCallback(() => {
    setShowRightDock((open) => {
      if (open && rightDockTab === "ai") return false;
      setRightDockTab("ai");
      return true;
    });
  }, [rightDockTab]);

  const askAi = useCallback((prompt: string) => {
    setShowRightDock(true);
    setRightDockTab("ai");
    setPendingAiPrompt({ id: Date.now(), text: prompt });
  }, []);

  // Commit an already-computed WorkspaceAnalysis returned from a mutating IPC command
  const applyAnalysisMutation = useCallback(
    async (fn: (doc: WorkspaceDocument) => Promise<WorkspaceAnalysis>) => {
      if (!analysis) return;
      setErrorMsg(null);
      const snapshot = analysis.document;
      const res = await fn(snapshot);
      setUndoStack((u) => [...u.slice(-(MAX_HISTORY - 1)), snapshot]);
      setRedoStack([]);
      setAnalysis(res);
      setDtInput(String(Number(res.document.project.dt_min.toFixed(2))));
      setDirty(true);
    },
    [analysis]
  );

  const handleUndo = useCallback(async () => {
    if (!analysis || undoStack.length === 0) return;
    const prevDoc = undoStack[undoStack.length - 1];
    const currentDoc = analysis.document;
    try {
      const res = await analyzeWorkspace(prevDoc);
      setUndoStack((u) => u.slice(0, -1));
      setRedoStack((r) => [...r.slice(-(MAX_HISTORY - 1)), currentDoc]);
      setAnalysis(res);
      setDtInput(String(Number(res.document.project.dt_min.toFixed(2))));
      setHighlightedLoop(null);
      setHighlightedPath(null);
      setDirty(true);
      showToast("↩ Отменено");
    } catch (err) {
      setErrorMsg(`Ошибка отмены: ${String(err)}`);
    }
  }, [analysis, undoStack, showToast]);

  const handleRedo = useCallback(async () => {
    if (!analysis || redoStack.length === 0) return;
    const nextDoc = redoStack[redoStack.length - 1];
    const currentDoc = analysis.document;
    try {
      const res = await analyzeWorkspace(nextDoc);
      setRedoStack((r) => r.slice(0, -1));
      setUndoStack((u) => [...u.slice(-(MAX_HISTORY - 1)), currentDoc]);
      setAnalysis(res);
      setDtInput(String(Number(res.document.project.dt_min.toFixed(2))));
      setDirty(true);
      showToast("↪ Повторено");
    } catch (err) {
      setErrorMsg(`Ошибка повтора: ${String(err)}`);
    }
  }, [analysis, redoStack, showToast]);

  // File operations
  const loadFreshAnalysis = (res: WorkspaceAnalysis, filePath: string | null) => {
    setAnalysis(res);
    setCurrentFilePath(filePath);
    setDtInput(String(Number(res.document.project.dt_min.toFixed(2))));
    setUndoStack([]);
    setRedoStack([]);
    setSelected({ kind: "none" });
    setHighlightedLoop(null);
    setHighlightedPath(null);
    setDirty(false);
    setErrorMsg(null);
    setExternalFileChanged(false);
    lastKnownMtimeRef.current = null;
    if (filePath && filePath.toLowerCase().endsWith(".json") && isTauriRuntime()) {
      void getFileMtime(filePath)
        .then((mt) => {
          lastKnownMtimeRef.current = mt;
        })
        .catch(() => {});
    }
  };

  const handleCreateEmptyProject = useCallback(
    async (req: NewEmptyWorkspaceRequest, openStreamEditorAfter: boolean) => {
      try {
        setBusyMsg("Создание нового проекта…");
        const res = await newEmptyWorkspace(req);
        setSelectedSamplePath("");
        loadFreshAnalysis(res, null);
        setActiveTab("grid");
        setShowBottomDock(true);
        if (openStreamEditorAfter) {
          setModal({ kind: "streamEditor", streamId: null, initialIsHot: true });
        } else {
          setModal({ kind: "none" });
        }
      } catch (err) {
        setErrorMsg(`Ошибка создания проекта: ${String(err)}`);
      } finally {
        setBusyMsg(null);
      }
    },
    []
  );

  const handleSaveStreamFromModal = useCallback(
    (stream: Stream, isNew: boolean) => {
      handleUpdateDocument((d) => ({
        ...d,
        project: {
          ...d.project,
          streams: isNew
            ? [...d.project.streams, stream]
            : d.project.streams.map((s) => (s.id === stream.id ? stream : s)),
        },
      }));
      setSelected({ kind: "stream", id: stream.id });
    },
    [handleUpdateDocument]
  );

  const handleNewDemo = useCallback(async () => {
    try {
      setBusyMsg("Создание демо-проекта…");
      const res = await newDemoWorkspace();
      setSelectedSamplePath("");
      loadFreshAnalysis(res, null);
    } catch (err) {
      setErrorMsg(`Ошибка создания проекта: ${String(err)}`);
    } finally {
      setBusyMsg(null);
    }
  }, []);

  const recordRecentFile = useCallback((path: string, title: string) => {
    if (!path) return;
    const name = path.split(/[\\/]/).pop() ?? path;
    const openedAt = new Date().toLocaleTimeString("ru-RU", {
      hour: "2-digit",
      minute: "2-digit",
    });
    setRecentFiles((prev) => {
      const next = [
        { path, name, title: title || name, openedAt },
        ...prev.filter((x) => x.path.toLowerCase() !== path.toLowerCase()),
      ].slice(0, 8);
      try {
        localStorage.setItem(RECENT_FILES_KEY, JSON.stringify(next));
      } catch {
        // ignore
      }
      return next;
    });
  }, []);

  const handleOpenPath = useCallback(
    async (path: string) => {
      try {
        setBusyMsg("Чтение файла проекта…");
        const res = path.toLowerCase().endsWith(".int")
          ? await openIntFile(path)
          : await openJsonFile(path);
        setSelectedSamplePath("");
        loadFreshAnalysis(res, path);
        setBaseline(null);
        recordRecentFile(path, res.document.title);
      } catch (err) {
        setErrorMsg(`Не удалось открыть файл: ${String(err)}`);
      } finally {
        setBusyMsg(null);
      }
    },
    [recordRecentFile]
  );

  const handleOpenFile = useCallback(async () => {
    try {
      const path = await pickOpenProjectFile();
      if (!path) return;
      await handleOpenPath(path);
    } catch (err) {
      setErrorMsg(`Не удалось открыть файл: ${String(err)}`);
    }
  }, [handleOpenPath]);

  const handlePinBaseline = useCallback(() => {
    if (!analysis) return;
    const ev = analysis.hen_eval;
    setBaseline({
      label: analysis.document.title || "Базовая сеть",
      pinnedAt: new Date().toLocaleTimeString("ru-RU", {
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
      }),
      dtMin: analysis.document.project.dt_min,
      numExchangers: ev.exchangers.length,
      numSplits: analysis.document.splits.length,
      totalHotUtility: ev.total_hot_utility,
      totalColdUtility: ev.total_cold_utility,
      totalRecuperated: ev.total_recuperated_duty,
      totalArea: ev.total_area,
      totalCapex: ev.total_capital_cost,
      totalOpex: ev.total_operating_cost,
      totalAnnualCost: ev.total_annual_cost,
      totalPinchPenalty: ev.total_pinch_penalty,
      errorCount: ev.issues.filter((i) => i.severity === "Error").length,
      warningCount: ev.issues.filter((i) => i.severity === "Warning").length,
    });
    showToast("📌 Базовый вариант сети зафиксирован");
  }, [analysis, showToast]);

  const handleLoadSample = useCallback(async (path: string) => {
    if (!path) return;
    try {
      setBusyMsg("Загрузка примера HINT…");
      const res = await openIntFile(path);
      setSelectedSamplePath(path);
      loadFreshAnalysis(res, path);
    } catch (err) {
      setErrorMsg(`Ошибка чтения примера: ${String(err)}`);
    } finally {
      setBusyMsg(null);
    }
  }, []);

  const handleSaveProjectAs = useCallback(async () => {
    if (!analysis) return;
    try {
      const path = await pickSaveProjectFile(analysis.document.title || "project");
      if (!path) return;
      await saveJsonFile(path, analysis.document);
      setCurrentFilePath(path);
      setDirty(false);
      setExternalFileChanged(false);
      if (isTauriRuntime()) {
        lastKnownMtimeRef.current = await getFileMtime(path).catch(() => null);
      }
      setRecoveryDraft(null);
      try {
        localStorage.removeItem(AUTOSAVE_DOC_KEY);
      } catch {
        // ignore
      }
      const base = path.split(/[\\/]/).pop() ?? path;
      recordRecentFile(path, analysis.document.title);
      showToast(`✓ Сохранено: ${base}`);
    } catch (err) {
      setErrorMsg(`Ошибка сохранения: ${String(err)}`);
    }
  }, [analysis, recordRecentFile, showToast]);

  const handleSaveProject = useCallback(async () => {
    if (!analysis) return;
    if (currentFilePath && currentFilePath.toLowerCase().endsWith(".json")) {
      try {
        await saveJsonFile(currentFilePath, analysis.document);
        setDirty(false);
        setExternalFileChanged(false);
        if (isTauriRuntime()) {
          lastKnownMtimeRef.current = await getFileMtime(currentFilePath).catch(() => null);
        }
        setRecoveryDraft(null);
        try {
          localStorage.removeItem(AUTOSAVE_DOC_KEY);
        } catch {
          // ignore
        }
        const base = currentFilePath.split(/[\\/]/).pop() ?? currentFilePath;
        showToast(`✓ Сохранено: ${base}`);
      } catch (err) {
        setErrorMsg(`Ошибка сохранения: ${String(err)}`);
      }
      return;
    }
    await handleSaveProjectAs();
  }, [analysis, currentFilePath, handleSaveProjectAs, showToast]);

  const handleExportInt = useCallback(async () => {
    if (!analysis) return;
    try {
      const path = await pickExportIntFile(analysis.document.title || "project");
      if (!path) return;
      await exportIntFile(path, analysis.document);
      const base = path.split(/[\\/]/).pop() ?? path;
      showToast(`✓ Экспорт .int: ${base}`);
    } catch (err) {
      setErrorMsg(`Ошибка экспорта в .int: ${String(err)}`);
    }
  }, [analysis, showToast]);

  // Poll open .hitori.json/.hint.json mtime so edits from external MCP clients (Gemini CLI, Claude Desktop, Cursor) surface immediately
  useEffect(() => {
    if (!currentFilePath || !currentFilePath.toLowerCase().endsWith(".json") || !isTauriRuntime()) {
      return;
    }
    const timer = window.setInterval(() => {
      void getFileMtime(currentFilePath)
        .then((mt) => {
          if (mt === null) return;
          if (lastKnownMtimeRef.current === null) {
            lastKnownMtimeRef.current = mt;
          } else if (mt > lastKnownMtimeRef.current + 200) {
            setExternalFileChanged(true);
          }
        })
        .catch(() => {});
    }, 2500);
    return () => window.clearInterval(timer);
  }, [currentFilePath]);

  const handleReloadExternalFile = useCallback(async () => {
    if (!currentFilePath) return;
    try {
      const res = await openJsonFile(currentFilePath);
      await commitDocument(res.document, { pushUndo: true, markDirty: false });
      setDirty(false);
      setExternalFileChanged(false);
      if (isTauriRuntime()) {
        lastKnownMtimeRef.current = await getFileMtime(currentFilePath).catch(() => null);
      }
      showToast("✓ Обновлено с диска (Ctrl+Z для отката)");
    } catch (err) {
      setErrorMsg(`Не удалось перезагрузить обновлённый файл: ${String(err)}`);
    }
  }, [commitDocument, currentFilePath, showToast]);

  // Quick ΔTmin apply & 1-click optimizer
  const handleApplyDtMin = useCallback(() => {
    if (!analysis) return;
    const val = Number(dtInput.replace(",", "."));
    if (!Number.isFinite(val) || val <= 0) {
      setDtInput(String(Number(analysis.document.project.dt_min.toFixed(2))));
      return;
    }
    if (Math.abs(val - analysis.document.project.dt_min) < 1e-6) return;
    void commitDocument({
      ...analysis.document,
      project: { ...analysis.document.project, dt_min: val },
    });
  }, [analysis, dtInput, commitDocument]);

  const handleOptimizeDtMin = useCallback(async () => {
    if (!analysis) return;
    setOptimizing(true);
    setErrorMsg(null);
    try {
      const resp = await sweepDtMin(
        analysis.document.project.streams,
        2,
        60,
        59,
        analysis.document.cost_model,
        analysis.document.settings
      );
      if (resp.optimum) {
        await commitDocument({
          ...analysis.document,
          project: {
            ...analysis.document.project,
            dt_min: Number(resp.optimum.dt_min.toFixed(2)),
          },
        });
      }
    } catch (err) {
      setErrorMsg(`Ошибка оптимизации ΔTmin: ${String(err)}`);
    } finally {
      setOptimizing(false);
    }
  }, [analysis, commitDocument]);

  // HEN mutations
  const handlePlaceExchanger = useCallback(
    async (req: PlaceExchangerRequest) => {
      await applyAnalysisMutation((doc) => placeExchanger(doc, req));
    },
    [applyAnalysisMutation]
  );

  const handlePlaceParametricExchanger = useCallback(
    async (req: PlaceParametricExchangerRequest) => {
      await applyAnalysisMutation((doc) => placeParametricExchanger(doc, req));
    },
    [applyAnalysisMutation]
  );

  const handleUpdateExchanger = useCallback(
    async (hx: HeatExchanger) => {
      try {
        await applyAnalysisMutation((doc) => updateExchanger(doc, hx));
      } catch (err) {
        setErrorMsg(`Ошибка обновления ТО: ${String(err)}`);
      }
    },
    [applyAnalysisMutation]
  );

  const handleRemoveExchanger = useCallback(
    async (id: number) => {
      try {
        await applyAnalysisMutation((doc) => removeExchanger(doc, id));
        if (selected.kind === "exchanger" && selected.id === id) {
          setSelected({ kind: "none" });
        }
        setHighlightedLoop(null);
        setHighlightedPath(null);
      } catch (err) {
        setErrorMsg(`Ошибка удаления ТО: ${String(err)}`);
      }
    },
    [applyAnalysisMutation, selected]
  );

  const handleApplyRangedSplit = useCallback(
    async (streamId: number, split: StreamSplit | null) => {
      await applyAnalysisMutation((doc) => setRangedSplit(doc, streamId, split));
    },
    [applyAnalysisMutation]
  );

  const handleAutoCalcSplitTemps = useCallback(
    async (streamId: number) => {
      await applyAnalysisMutation((doc) => autoCalculateSplitTemps(doc, streamId));
    },
    [applyAnalysisMutation]
  );

  const handleApplyShift = useCallback(
    async (steps: ShiftStep[], deltaQ: number) => {
      try {
        await applyAnalysisMutation((doc) => applyLoopPathShift(doc, steps, deltaQ));
        setHighlightedLoop(null);
        setHighlightedPath(null);
      } catch (err) {
        setErrorMsg(`Ошибка переноса нагрузки: ${String(err)}`);
      }
    },
    [applyAnalysisMutation]
  );

  // Add stream helper for menu
  const handleAddStream = useCallback(
    (isHot: boolean) => {
      handleUpdateDocument((d) => {
        const nextId = d.project.streams.reduce((m, s) => Math.max(m, s.id), 0) + 1;
        const newStream: Stream = {
          id: nextId,
          name: isHot ? `Горячий поток H${nextId}` : `Холодный поток C${nextId}`,
          is_phase_change: false,
          h: 2.0,
          cost: d.project.default_cost_1,
          points: isHot
            ? [
                { temperature: 160, enthalpy: 0 },
                { temperature: 60, enthalpy: -200 },
              ]
            : [
                { temperature: 40, enthalpy: 0 },
                { temperature: 140, enthalpy: 200 },
              ],
          diagram_rect: { left: 0, top: 0, right: 0, bottom: 0 },
          physical_props: defaultPhysicalProps(),
        };
        return {
          ...d,
          project: { ...d.project, streams: [...d.project.streams, newStream] },
        };
      });
    },
    [handleUpdateDocument]
  );

  // Toggle integrity area filter
  const handleToggleIntegrityArea = useCallback(
    (areaId: number) => {
      handleUpdateDocument((d) => {
        const active = d.active_integrity_area_ids.includes(areaId);
        return {
          ...d,
          active_integrity_area_ids: active
            ? d.active_integrity_area_ids.filter((id) => id !== areaId)
            : [...d.active_integrity_area_ids, areaId],
        };
      });
    },
    [handleUpdateDocument]
  );

  // Modal apply callbacks
  const handleApplyHtc = useCallback(
    (streamId: number, hKw: number, props: PhysicalProperties, corrIdx: number) => {
      handleUpdateDocument((d) => ({
        ...d,
        project: {
          ...d.project,
          streams: d.project.streams.map((s) =>
            s.id === streamId
              ? { ...s, h: hKw, physical_props: props, htc_correlation_id: corrIdx }
              : s
          ),
        },
      }));
    },
    [handleUpdateDocument]
  );

  const handleApplyCost = useCallback(
    (targetStreamId: number | null, a: number, b: number, c: number) => {
      handleUpdateDocument((d) => {
        if (targetStreamId !== null) {
          return {
            ...d,
            project: {
              ...d.project,
              streams: d.project.streams.map((s) =>
                s.id === targetStreamId ? { ...s, cost: { a, b, c } } : s
              ),
            },
          };
        }
        return {
          ...d,
          cost_model: {
            ...d.cost_model,
            exchanger_cost: { a, b, c },
          },
          project: {
            ...d.project,
            default_cost_1: { a, b, c },
          },
        };
      });
    },
    [handleUpdateDocument]
  );

  const handleApplyLang = useCallback(
    (langFactor: number) => {
      handleUpdateDocument((d) => ({
        ...d,
        cost_model: { ...d.cost_model, lang_factor: langFactor },
      }));
    },
    [handleUpdateDocument]
  );

  const handleDeleteSelected = useCallback(() => {
    if (!analysis || selected.kind === "none") return;
    if (selected.kind === "exchanger") {
      void handleRemoveExchanger(selected.id);
      showToast(`Удалён ТО #${selected.id} (Ctrl+Z — отмена)`);
      return;
    }
    if (selected.kind === "stream") {
      const sid = selected.id;
      handleUpdateDocument((d) => ({
        ...d,
        project: {
          ...d.project,
          streams: d.project.streams.filter((s) => s.id !== sid),
        },
        splits: d.splits.filter((sp) => sp.stream_id !== sid),
        exchangers: d.exchangers.filter(
          (ex) =>
            !(
              ("ProcessStream" in ex.hot && ex.hot.ProcessStream.stream_id === sid) ||
              ("ProcessStream" in ex.cold && ex.cold.ProcessStream.stream_id === sid)
            )
        ),
      }));
      setSelected({ kind: "none" });
      showToast(`Удалён поток S${sid} (Ctrl+Z — отмена)`);
      return;
    }
    if (selected.kind === "utility") {
      const uid = selected.id;
      handleUpdateDocument((d) => ({
        ...d,
        utilities: d.utilities.filter((u) => u.id !== uid),
        exchangers: d.exchangers.filter(
          (ex) =>
            !(
              ("Utility" in ex.hot && ex.hot.Utility.utility_id === uid) ||
              ("Utility" in ex.cold && ex.cold.Utility.utility_id === uid)
            )
        ),
      }));
      setSelected({ kind: "none" });
      showToast(`Удалена утилита U${uid} (Ctrl+Z — отмена)`);
    }
  }, [analysis, selected, handleRemoveExchanger, handleUpdateDocument, showToast]);

  // Global keyboard shortcuts (layout-independent via `e.code` — works identically in RU and EN!)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const isEditing = Boolean(
        target &&
          (target.tagName === "INPUT" ||
            target.tagName === "TEXTAREA" ||
            target.tagName === "SELECT" ||
            target.isContentEditable)
      );

      if (e.code === "Escape" || e.key === "Escape") {
        setOpenMenu(null);
        setModal({ kind: "none" });
        setToolMode("select");
        setHighlightedLoop(null);
        setHighlightedPath(null);
        return;
      }

      const mod = e.ctrlKey || e.metaKey;
      const code = e.code;

      if (mod && !e.altKey) {
        // File operations work even while focused on an input!
        if (code === "KeyS") {
          e.preventDefault();
          if (e.shiftKey) {
            void handleSaveProjectAs();
          } else {
            void handleSaveProject();
          }
          return;
        }
        if (code === "KeyN") {
          e.preventDefault();
          setModal({ kind: "newProject" });
          return;
        }
        if (code === "KeyO") {
          e.preventDefault();
          void handleOpenFile();
          return;
        }
        if (code === "KeyP") {
          e.preventDefault();
          window.print();
          return;
        }
        if (code === "KeyI") {
          e.preventDefault();
          toggleAiDrawer();
          return;
        }
        if (code === "KeyE" && e.shiftKey) {
          e.preventDefault();
          void handleExportInt();
          return;
        }

        // Undo / Redo (when not typing inside a text field)
        if (code === "KeyZ" && !e.shiftKey) {
          if (!isEditing) {
            e.preventDefault();
            void handleUndo();
          }
          return;
        }
        if (code === "KeyY" || (code === "KeyZ" && e.shiftKey)) {
          if (!isEditing) {
            e.preventDefault();
            void handleRedo();
          }
          return;
        }

        // Authoring & View shortcuts (when not typing inside a text field)
        if (!isEditing) {
          if (code === "KeyD") {
            e.preventDefault();
            setModal({ kind: "streamEditor", streamId: null, initialIsHot: true });
            return;
          }
          if (code === "KeyH") {
            e.preventDefault();
            setModal({ kind: "exchangerSpec", exchangerId: null });
            return;
          }
          if (code === "KeyT") {
            e.preventDefault();
            setActiveTab("grid");
            return;
          }
          if (code === "KeyM") {
            e.preventDefault();
            setActiveTab("cascade");
            return;
          }
          if (code === "KeyE" && !e.shiftKey) {
            e.preventDefault();
            setActiveTab("exergy");
            return;
          }
        }
      }

      // Delete selected stream / exchanger / utility
      if (!isEditing && !mod && !e.altKey && (code === "Delete" || code === "Backspace")) {
        if (modal.kind === "none" && selected.kind !== "none") {
          e.preventDefault();
          handleDeleteSelected();
          return;
        }
      }

      // Shift-only view shortcuts (HINT parity)
      if (!isEditing && e.shiftKey && !mod && !e.altKey) {
        if (code === "KeyC") {
          e.preventDefault();
          setActiveTab("composite");
        } else if (code === "KeyG") {
          e.preventDefault();
          setActiveTab("gcc");
        } else if (code === "KeyM") {
          e.preventDefault();
          setShowUtilitiesOnGrid((v) => !v);
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    handleUndo,
    handleRedo,
    handleSaveProject,
    handleSaveProjectAs,
    handleOpenFile,
    handleExportInt,
    handleDeleteSelected,
    toggleAiDrawer,
    modal.kind,
    selected.kind,
  ]);

  // Bottom dock vertical resize drag
  const onStartBottomDrag = (e: React.MouseEvent) => {
    dragStartY.current = e.clientY;
    dragStartHeight.current = bottomHeight;
    const onMove = (ev: MouseEvent) => {
      if (dragStartY.current === null) return;
      const dy = dragStartY.current - ev.clientY;
      setBottomHeight(Math.max(120, Math.min(480, dragStartHeight.current + dy)));
    };
    const onUp = () => {
      dragStartY.current = null;
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  // Right dock horizontal resize drag
  const onStartRightDrag = (e: React.MouseEvent) => {
    dragStartX.current = e.clientX;
    dragStartWidth.current = rightWidth;
    const onMove = (ev: MouseEvent) => {
      if (dragStartX.current === null) return;
      const dx = dragStartX.current - ev.clientX;
      const next = Math.max(280, Math.min(620, dragStartWidth.current + dx));
      setRightWidth(next);
    };
    const onUp = () => {
      dragStartX.current = null;
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      try {
        localStorage.setItem(RIGHT_WIDTH_KEY, String(rightWidth));
      } catch {
        // ignore
      }
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  useEffect(() => {
    try {
      localStorage.setItem(RIGHT_WIDTH_KEY, String(rightWidth));
    } catch {
      // ignore
    }
  }, [rightWidth]);

  // Render any tab view (reused for primary pane & split-view secondary pane!)
  const renderTabContent = (tab: MainTab) => {
    if (!analysis) return null;
    if (tab === "grid") {
      return (
        <GridDiagramCanvas
          analysis={analysis}
          selected={selected}
          onSelect={setSelected}
          onHoverStream={setHoveredStreamId}
          recentFiles={recentFiles}
          onOpenRecentFile={(p) => void handleOpenPath(p)}
          toolMode={toolMode}
          onToolModeChange={setToolMode}
          showUtilities={showUtilitiesOnGrid}
          onToggleUtilities={() => setShowUtilitiesOnGrid((v) => !v)}
          format={gridFormat}
          onOpenFormatModal={() => setModal({ kind: "gridFormat" })}
          highlightedLoop={highlightedLoop}
          highlightedPath={highlightedPath}
          onClearHighlight={() => {
            setHighlightedLoop(null);
            setHighlightedPath(null);
          }}
          onOpenNewExchangerSpec={(hot, cold) =>
            setModal({ kind: "exchangerSpec", exchangerId: null, hot, cold })
          }
          onOpenEditExchangerSpec={(exchangerId) =>
            setModal({ kind: "exchangerSpec", exchangerId })
          }
          onOpenSplitModal={(streamId, initialTFrom) =>
            setModal({ kind: "split", streamId, initialTFrom })
          }
          onOpenStreamEditor={(streamId, initialIsHot) =>
            setModal({ kind: "streamEditor", streamId, initialIsHot })
          }
          onOpenNewProject={() => setModal({ kind: "newProject" })}
          onOpenProjectFile={() => void handleOpenFile()}
          onLoadDemo={() => void handleNewDemo()}
          onOpenHtcWizard={(streamId) => setModal({ kind: "htc", streamId })}
          onOpenCostWizard={(targetStreamId) => setModal({ kind: "cost", targetStreamId })}
          onOpenThermalVerify={(exchangerId) => setModal({ kind: "thermal", exchangerId })}
          onRemoveExchanger={(exchangerId) => void handleRemoveExchanger(exchangerId)}
          onMoveExchangerPos={(exchangerId, diagramXHot, diagramXCold) => {
            handleUpdateDocument((d) => ({
              ...d,
              exchangers: d.exchangers.map((ex) =>
                ex.id === exchangerId
                  ? {
                      ...ex,
                      diagram_x: diagramXHot === null && diagramXCold === null ? null : ex.diagram_x,
                      diagram_x_hot: diagramXHot,
                      diagram_x_cold: diagramXCold,
                    }
                  : ex
              ),
            }));
          }}
          onRemoveStream={(streamId) => {
            handleUpdateDocument((d) => ({
              ...d,
              project: {
                ...d.project,
                streams: d.project.streams.filter((s) => s.id !== streamId),
              },
              splits: d.splits.filter((sp) => sp.stream_id !== streamId),
              exchangers: d.exchangers.filter(
                (ex) =>
                  !(
                    ("ProcessStream" in ex.hot && ex.hot.ProcessStream.stream_id === streamId) ||
                    ("ProcessStream" in ex.cold && ex.cold.ProcessStream.stream_id === streamId)
                  )
              ),
            }));
            setSelected({ kind: "none" });
          }}
          onRemoveUtility={(utilityId) => {
            handleUpdateDocument((d) => ({
              ...d,
              utilities: d.utilities.filter((u) => u.id !== utilityId),
              exchangers: d.exchangers.filter(
                (ex) =>
                  !(
                    ("Utility" in ex.hot && ex.hot.Utility.utility_id === utilityId) ||
                    ("Utility" in ex.cold && ex.cold.Utility.utility_id === utilityId)
                  )
              ),
            }));
            setSelected({ kind: "none" });
          }}
          onApplyShift={handleApplyShift}
        />
      );
    }

    return (
      <Suspense
        fallback={
          <div className="h-full flex items-center justify-center text-[12px]" style={{ color: "var(--text-muted)" }}>
            Загрузка графика…
          </div>
        }
      >
        {tab === "composite" && (
          <CompositeCurvesView
            analysis={analysis}
            onUpdateDocument={handleUpdateDocument}
            highlightedStreamId={hoveredStreamId}
          />
        )}
        {tab === "gcc" && (
          <GccView
            analysis={analysis}
            onUpdateDocument={handleUpdateDocument}
            highlightedStreamId={hoveredStreamId}
          />
        )}
        {tab === "cascade" && <CascadeView analysis={analysis} onUpdateDocument={handleUpdateDocument} />}
        {tab === "dfp" && <DfpView analysis={analysis} onUpdateDocument={handleUpdateDocument} />}
        {tab === "supertarget" && <SuperTargetView analysis={analysis} onUpdateDocument={handleUpdateDocument} />}
        {tab === "exergy" && <ExergyView analysis={analysis} onUpdateDocument={handleUpdateDocument} />}
        {tab === "retrofit" && <RetrofitView analysis={analysis} onUpdateDocument={handleUpdateDocument} />}
        {tab === "sensitivity" && <SensitivityView analysis={analysis} onUpdateDocument={handleUpdateDocument} />}
      </Suspense>
    );
  };

  const renderMenuButton = (id: MenuId, label: string, items: React.ReactNode) => (
    <div className="relative">
      <button
        className="px-2 py-0.5 text-[11.5px] rounded-xs transition-colors"
        style={{
          background: openMenu === id ? "var(--bg-selected)" : "transparent",
          color: openMenu === id ? "var(--accent)" : "var(--text-main)",
        }}
        onClick={() => setOpenMenu((m) => (m === id ? null : id))}
        onMouseEnter={() => {
          if (openMenu !== null) setOpenMenu(id);
        }}
      >
        {label}
      </button>
      {openMenu === id && (
        <div
          className="absolute left-0 top-full mt-0.5 min-w-[235px] py-1 border rounded-xs shadow-lg z-50"
          style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
        >
          {items}
        </div>
      )}
    </div>
  );

  const MenuItem: React.FC<{
    label: string;
    shortcut?: string;
    disabled?: boolean;
    checked?: boolean;
    onClick: () => void;
  }> = ({ label, shortcut, disabled, checked, onClick }) => (
    <button
      disabled={disabled}
      onClick={() => {
        setOpenMenu(null);
        onClick();
      }}
      className="w-full px-3 py-1 text-left text-[11.5px] flex items-center justify-between gap-4 hover:bg-[var(--bg-hover)] disabled:opacity-40"
    >
      <span className="flex items-center gap-1.5">
        <span className="w-3 text-center text-[10px]" style={{ color: "var(--accent)" }}>
          {checked ? "✓" : ""}
        </span>
        {label}
      </span>
      {shortcut && (
        <span className="num text-[10px]" style={{ color: "var(--text-muted)" }}>
          {shortcut}
        </span>
      )}
    </button>
  );

  const MenuDivider = () => (
    <div className="my-1 border-t" style={{ borderColor: "var(--border-subtle)" }} />
  );

  const doc = analysis?.document;
  const pinch = analysis?.pinch;
  const targets = analysis?.targets;
  const henEval = analysis?.hen_eval;
  const rpa = analysis?.remaining_problem;
  const uT = doc?.project.temperature_scale === "Kelvin" ? "K" : "°C";
  const firstStreamId = doc?.project.streams[0]?.id ?? 1;
  const firstExchangerId = doc?.exchangers[0]?.id ?? 1;

  return (
    <div
      className="w-screen h-screen flex flex-col overflow-hidden"
      style={{ background: "var(--bg-chrome)", color: "var(--text-main)" }}
    >
      {/* ===================== 1. DESKTOP MENU BAR (26px) ===================== */}
      <div
        ref={menuRef}
        className="no-print h-[26px] shrink-0 px-2 border-b flex items-center justify-between"
        style={{ background: "var(--bg-header)", borderColor: "var(--border)" }}
      >
        <div className="flex items-center gap-0.5">
          <span className="inline-flex items-center gap-1.5 mr-2 select-none">
            <img src="/logo.svg" alt="Hitori" className="w-4 h-4 rounded-[3px]" />
            <span className="font-bold text-[12px] tracking-tight" style={{ color: "var(--text-main)" }}>
              Hitori
            </span>
          </span>

          {renderMenuButton(
            "file",
            "Файл",
            <>
              <MenuItem label="Новый пустой проект…" shortcut="Ctrl+N" onClick={() => setModal({ kind: "newProject" })} />
              <MenuItem label="Новый демо-проект (4 потока)" onClick={() => void handleNewDemo()} />
              <MenuDivider />
              <MenuItem label="Открыть (.int / .hitori.json / .hint.json)…" shortcut="Ctrl+O" onClick={() => void handleOpenFile()} />
              <MenuItem label="Сохранить проект" shortcut="Ctrl+S" disabled={!analysis} onClick={() => void handleSaveProject()} />
              <MenuItem label="Сохранить проект как…" shortcut="Ctrl+Shift+S" disabled={!analysis} onClick={() => void handleSaveProjectAs()} />
              <MenuItem label="Экспорт в HINT 2.2 (*.int)…" shortcut="Ctrl+Shift+E" disabled={!analysis} onClick={() => void handleExportInt()} />
              {recentFiles.length > 0 && (
                <>
                  <MenuDivider />
                  <div className="px-3 py-0.5 text-[10px] font-semibold uppercase" style={{ color: "var(--text-muted)" }}>
                    Недавние файлы
                  </div>
                  {recentFiles.slice(0, 6).map((rf) => (
                    <MenuItem
                      key={rf.path}
                      label={rf.name.length > 28 ? `${rf.name.slice(0, 27)}…` : rf.name}
                      shortcut={rf.openedAt}
                      onClick={() => void handleOpenPath(rf.path)}
                    />
                  ))}
                  <MenuItem
                    label="Очистить список недавних"
                    onClick={() => {
                      setRecentFiles([]);
                      try {
                        localStorage.removeItem(RECENT_FILES_KEY);
                      } catch {
                        // ignore
                      }
                    }}
                  />
                </>
              )}
              <MenuDivider />
              <MenuItem label="Инженерный отчёт (HTML / MD)…" disabled={!analysis} onClick={() => setModal({ kind: "report" })} />
              <MenuItem label="Печать текущей схемы / графика…" shortcut="Ctrl+P" disabled={!analysis} onClick={() => window.print()} />
              <MenuDivider />
              <MenuItem label="Автосохранение: Выкл" checked={autosaveMinutes === 0} onClick={() => setAutosaveMinutes(0)} />
              <MenuItem label="Автосохранение: каждые 1 мин" checked={autosaveMinutes === 1} onClick={() => setAutosaveMinutes(1)} />
              <MenuItem label="Автосохранение: каждые 2 мин" checked={autosaveMinutes === 2} onClick={() => setAutosaveMinutes(2)} />
              <MenuItem label="Автосохранение: каждые 5 мин" checked={autosaveMinutes === 5} onClick={() => setAutosaveMinutes(5)} />
            </>
          )}

          {renderMenuButton(
            "edit",
            "Правка",
            <>
              <MenuItem label="Отменить" shortcut="Ctrl+Z" disabled={undoStack.length === 0} onClick={() => void handleUndo()} />
              <MenuItem label="Повторить" shortcut="Ctrl+Y" disabled={redoStack.length === 0} onClick={() => void handleRedo()} />
              <MenuDivider />
              <MenuItem
                label={`Шкала температур: ${doc?.project.temperature_scale === "Kelvin" ? "Переключить в °C" : "Переключить в K"}`}
                disabled={!doc}
                onClick={() =>
                  handleUpdateDocument((d) => ({
                    ...d,
                    project: {
                      ...d.project,
                      temperature_scale:
                        d.project.temperature_scale === "Kelvin" ? "Celsius" : "Kelvin",
                    },
                  }))
                }
              />
              <MenuItem
                label="Очистить все теплообменники сети"
                disabled={!doc || doc.exchangers.length === 0}
                onClick={() =>
                  handleUpdateDocument((d) => ({ ...d, exchangers: [], splits: [] }))
                }
              />
            </>
          )}

          {renderMenuButton(
            "view",
            "Вид",
            <>
              <MenuItem label="Проводник проекта (слева)" checked={showLeftDock} onClick={() => setShowLeftDock((v) => !v)} />
              <MenuItem label="Инспектор свойств (справа)" checked={showRightDock && rightDockTab === "inspector"} onClick={() => { setShowRightDock(true); setRightDockTab("inspector"); }} />
              <MenuItem label="ИИ-ассистент Hitori AI" shortcut="Ctrl+I" checked={showRightDock && rightDockTab === "ai"} onClick={toggleAiDrawer} />
              <MenuItem label="Нижняя панель таблиц" checked={showBottomDock} onClick={() => setShowBottomDock((v) => !v)} />
              <MenuDivider />
              <MenuItem label="Разделение экрана (Split View)" checked={splitView} onClick={() => setSplitView((v) => !v)} />
              <MenuItem label="Показывать шины утилит на сетке" shortcut="Shift+M" checked={showUtilitiesOnGrid} onClick={() => setShowUtilitiesOnGrid((v) => !v)} />
              <MenuItem label="Формат сеточной диаграммы (Grid Format)…" onClick={() => setModal({ kind: "gridFormat" })} />
              <MenuDivider />
              <MenuItem
                label={theme === "light" ? "Тёмная тема (Graphite Dark)" : "Светлая тема (Engineering Paper)"}
                onClick={() => setTheme((t) => (t === "light" ? "dark" : "light"))}
              />
            </>
          )}

          {renderMenuButton(
            "streams",
            "Потоки",
            <>
              <MenuItem
                label="Добавить поток (мастер ввода)…"
                shortcut="Ctrl+D"
                disabled={!doc}
                onClick={() => setModal({ kind: "streamEditor", streamId: null, initialIsHot: true })}
              />
              <MenuItem label="Быстро добавить горячий поток" disabled={!doc} onClick={() => handleAddStream(true)} />
              <MenuItem label="Быстро добавить холодный поток" disabled={!doc} onClick={() => handleAddStream(false)} />
              <MenuDivider />
              <MenuItem
                label="Мастер оценки коэффициента h (10 формул)…"
                disabled={!doc || doc.project.streams.length === 0}
                onClick={() =>
                  setModal({
                    kind: "htc",
                    streamId: selected.kind === "stream" ? selected.id : firstStreamId,
                  })
                }
              />
              <MenuItem label="Зоны целостности (Integrity Areas)…" disabled={!doc} onClick={() => setModal({ kind: "areas" })} />
            </>
          )}

          {renderMenuButton(
            "hen",
            "Теплообменники",
            <>
              <MenuItem
                label="Новый теплообменник (Спецификация HINT Dialog 138)…"
                shortcut="Ctrl+H"
                disabled={!analysis}
                onClick={() => setModal({ kind: "exchangerSpec", exchangerId: null })}
              />
              <MenuItem
                label="Инструмент «Соединить ТО» на сетке"
                checked={toolMode === "connect"}
                onClick={() => {
                  setActiveTab("grid");
                  setToolMode("connect");
                }}
              />
              <MenuItem
                label="Инструмент «Разветвить поток (Сплит)»"
                checked={toolMode === "split"}
                onClick={() => {
                  setActiveTab("grid");
                  setToolMode("split");
                }}
              />
              <MenuDivider />
              <MenuItem label="Помощник реализуемости на пинче (PDM)…" disabled={!analysis} onClick={() => setModal({ kind: "feasibility" })} />
              <MenuItem
                label="Поверочный тепловой расчёт (методика НПЗ)…"
                disabled={!doc || doc.exchangers.length === 0}
                onClick={() =>
                  setModal({
                    kind: "thermal",
                    exchangerId: selected.kind === "exchanger" ? selected.id : firstExchangerId,
                  })
                }
              />
              <MenuItem
                label="Мастер стоимости (CEPCI) и Коэффициент Ланга…"
                disabled={!analysis}
                onClick={() => setModal({ kind: "cost", targetStreamId: null })}
              />
            </>
          )}

          {renderMenuButton(
            "charts",
            "Диаграммы",
            <>
              <MenuItem label="Сетка теплообменников (Grid Diagram)" shortcut="Ctrl+T" checked={activeTab === "grid"} onClick={() => setActiveTab("grid")} />
              <MenuItem label="Составные кривые (Composite Curves)" shortcut="Shift+C" checked={activeTab === "composite"} onClick={() => setActiveTab("composite")} />
              <MenuItem label="Большая составная кривая (БСК / GCC)" shortcut="Shift+G" checked={activeTab === "gcc"} onClick={() => setActiveTab("gcc")} />
              <MenuItem label="Тепловой каскад (PTA)" shortcut="Ctrl+M" checked={activeTab === "cascade"} onClick={() => setActiveTab("cascade")} />
              <MenuItem label="График движущих сил (DFP)" checked={activeTab === "dfp"} onClick={() => setActiveTab("dfp")} />
              <MenuDivider />
              <MenuItem label="Супертаргетинг (оптимум ΔTmin)" checked={activeTab === "supertarget"} onClick={() => setActiveTab("supertarget")} />
              <MenuItem label="Эксергетический анализ" shortcut="Ctrl+E" checked={activeTab === "exergy"} onClick={() => setActiveTab("exergy")} />
              <MenuItem label="Реконструкция сети (Retrofit A–E)" checked={activeTab === "retrofit"} onClick={() => setActiveTab("retrofit")} />
              <MenuItem label="Чувствительность, Plus/Minus и Возмущения" checked={activeTab === "sensitivity"} onClick={() => setActiveTab("sensitivity")} />
              <MenuDivider />
              <MenuItem label="More Plots — конструктор графиков X / Y…" disabled={!analysis} onClick={() => setModal({ kind: "morePlots" })} />
            </>
          )}

          {renderMenuButton(
            "help",
            "Справка",
            <>
              <MenuItem label="О программе Hitori v0.5.0 и горячие клавиши…" onClick={() => setModal({ kind: "about" })} />
            </>
          )}
        </div>

        <div className="flex items-center gap-2 text-[11px]" style={{ color: "var(--text-secondary)" }}>
          <span className="truncate max-w-[340px]">
            {doc ? doc.title : "Загрузка…"}
            {dirty ? " •" : ""}
          </span>
          {doc && doc.active_integrity_area_ids.length > 0 && (
            <span
              className="px-1.5 py-0.2 rounded-xs text-[10px] font-semibold"
              style={{ background: "var(--pinch-soft)", color: "var(--pinch)" }}
            >
              Фильтр зон: {doc.active_integrity_area_ids.length}
            </span>
          )}
        </div>
      </div>

      {/* ===================== 2. MAIN CAD TOOLBAR (36px) ===================== */}
      <div
        className="no-print h-[36px] shrink-0 px-2 border-b flex items-center justify-between gap-2 overflow-x-auto"
        style={{ background: "var(--bg-panel)", borderColor: "var(--border)" }}
      >
        <div className="flex items-center gap-1.5">
          <button
            className="cad-btn cad-btn-primary"
            onClick={() => setModal({ kind: "newProject" })}
            title="Создать новый проект с нуля (Ctrl+N)"
          >
            <FilePlus2 size={13} /> Новый
          </button>
          <button
            className="cad-btn"
            disabled={!analysis}
            onClick={() => setModal({ kind: "streamEditor", streamId: null, initialIsHot: true })}
            title="Добавить технологический поток вручную (мастер)"
          >
            <Plus size={13} /> Поток
          </button>
          <button className="cad-btn" onClick={() => void handleOpenFile()} title="Открыть .int или .hitori.json (Ctrl+O)">
            <FolderOpen size={13} /> Открыть
          </button>

          {samples.length > 0 && (
            <select
              className="cad-input max-w-[175px]"
              value={selectedSamplePath}
              onChange={(e) => void handleLoadSample(e.target.value)}
              title="Быстрая загрузка примеров HINT (*.int)"
            >
              <option value="">Примеры HINT…</option>
              {samples.map((s) => (
                <option key={s.path} value={s.path}>
                  {s.name}
                </option>
              ))}
            </select>
          )}

          <button className="cad-btn" onClick={() => void handleSaveProject()} disabled={!analysis} title="Сохранить проект (Ctrl+S)">
            <Save size={13} />
          </button>

          <span className="w-[1px] h-4 mx-0.5" style={{ background: "var(--border)" }} />

          <button
            className="cad-btn"
            onClick={() => void handleUndo()}
            disabled={undoStack.length === 0}
            title={`Отменить (Ctrl+Z) · шагов: ${undoStack.length}`}
          >
            <Undo2 size={13} />
          </button>
          <button
            className="cad-btn"
            onClick={() => void handleRedo()}
            disabled={redoStack.length === 0}
            title={`Повторить (Ctrl+Y) · шагов: ${redoStack.length}`}
          >
            <Redo2 size={13} />
          </button>

          <span className="w-[1px] h-4 mx-0.5" style={{ background: "var(--border)" }} />

          {/* ΔTmin Quick Control + 1-click Optimize */}
          <div className="flex items-center gap-1">
            <span className="text-[11px] font-semibold" style={{ color: "var(--text-secondary)" }}>
              ΔT<sub>min</sub>:
            </span>
            <input
              type="number"
              step="0.5"
              min="0.5"
              className="cad-input w-[60px] num text-right"
              value={dtInput}
              onChange={(e) => setDtInput(e.target.value)}
              onBlur={handleApplyDtMin}
              onKeyDown={(e) => {
                if (e.key === "Enter") handleApplyDtMin();
              }}
            />
            <span className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
              K
            </span>
            <button
              className="cad-btn cad-btn-primary"
              disabled={!analysis || optimizing}
              onClick={() => void handleOptimizeDtMin()}
              title="Найти экономический оптимум ΔTmin (Супертаргетинг 2..60 K)"
            >
              <Sparkles size={12} /> {optimizing ? "…" : "Оптимум"}
            </button>
          </div>

          <span className="w-[1px] h-4 mx-0.5" style={{ background: "var(--border)" }} />

          {/* Engineering Wizards */}
          <button
            className="cad-btn"
            disabled={!analysis}
            onClick={() => setModal({ kind: "feasibility" })}
            title="Помощник реализуемости на пинче (PDM)"
          >
            <GitBranch size={12} /> PDM
          </button>
          <button
            className="cad-btn"
            disabled={!analysis}
            onClick={() => setModal({ kind: "cost", targetStreamId: null })}
            title="Корреляции стоимости (CEPCI) и Коэффициент Ланга"
          >
            <DollarSign size={12} /> Цены / Ланг
          </button>
          <button
            className="cad-btn"
            disabled={!analysis}
            onClick={() => setModal({ kind: "areas" })}
            title="Зоны целостности (Integrity Areas)"
          >
            <Layers size={12} /> Зоны
          </button>
          <button
            className="cad-btn"
            disabled={!analysis}
            onClick={() => setModal({ kind: "report" })}
            title="Генератор инженерного отчёта HTML / Markdown"
          >
            <FileText size={12} /> Отчёт
          </button>
        </div>

        {/* Right Toolbar Controls: Split View, Docks, Theme */}
        <div className="flex items-center gap-1">
          <button
            className={`cad-btn ${showRightDock && rightDockTab === "ai" ? "cad-btn-primary" : ""}`}
            disabled={!analysis}
            onClick={toggleAiDrawer}
            title="ИИ-ассистент Hitori AI (Ctrl+I)"
          >
            <Sparkles size={13} /> ИИ
          </button>
          <button
            className={`cad-btn ${splitView ? "cad-btn-active" : ""}`}
            onClick={() => setSplitView((v) => !v)}
            title="Сравнение двух диаграмм рядом (Split View)"
          >
            <Columns2 size={13} /> Сплит
          </button>
          <button
            className={`cad-btn ${showLeftDock ? "cad-btn-active" : ""}`}
            onClick={() => setShowLeftDock((v) => !v)}
            title="Проводник проекта"
          >
            <PanelLeft size={13} />
          </button>
          <button
            className={`cad-btn ${showBottomDock ? "cad-btn-active" : ""}`}
            onClick={() => setShowBottomDock((v) => !v)}
            title="Нижняя панель таблиц и диагностики"
          >
            <PanelBottom size={13} />
          </button>
          <button
            className={`cad-btn ${showRightDock ? "cad-btn-active" : ""}`}
            onClick={() => setShowRightDock((v) => !v)}
            title="Инспектор свойств и T–Q профиль"
          >
            <PanelRight size={13} />
          </button>
          <button
            className="cad-btn"
            onClick={() => setTheme((t) => (t === "light" ? "dark" : "light"))}
            title="Переключить тему (Светлая CAD / Тёмная)"
          >
            {theme === "light" ? <Moon size={13} /> : <Sun size={13} />}
          </button>
          <button
            className="cad-btn"
            onClick={() => setModal({ kind: "about" })}
            title="О программе и горячие клавиши"
          >
            <HelpCircle size={13} />
          </button>
        </div>
      </div>

      {/* External File Change Banner (MCP / Subscription AI live sync) */}
      {externalFileChanged && currentFilePath && (
        <div
          className="no-print px-3 py-1 border-b text-[11.5px] flex items-center justify-between gap-2 shrink-0"
          style={{ background: "var(--accent-soft)", borderColor: "var(--accent)", color: "var(--text-main)" }}
        >
          <span>
            Файл <b>{currentFilePath.split(/[\\/]/).pop()}</b> обновлён на диске (например, через MCP-сервер{" "}
            <code>hitori-mcp</code>). Обновить рабочее пространство?
          </span>
          <div className="flex items-center gap-1.5">
            <button className="cad-btn cad-btn-primary" onClick={() => void handleReloadExternalFile()}>
              Обновить проект
            </button>
            <button
              className="cad-btn"
              onClick={() => {
                setExternalFileChanged(false);
                if (isTauriRuntime()) {
                  void getFileMtime(currentFilePath)
                    .then((mt) => {
                      lastKnownMtimeRef.current = mt;
                    })
                    .catch(() => {});
                }
              }}
            >
              Скрыть
            </button>
          </div>
        </div>
      )}

      {/* Autosave Crash-Recovery Banner */}
      {recoveryDraft && (
        <div
          className="no-print px-3 py-1 border-b text-[11.5px] flex items-center justify-between gap-2 shrink-0"
          style={{ background: "var(--pinch-soft)", borderColor: "var(--pinch)", color: "var(--text-main)" }}
        >
          <span>
            Найдена автосохранённая копия проекта «<b>{recoveryDraft.document.title}</b>» ({recoveryDraft.savedAt}). Восстановить?
          </span>
          <div className="flex items-center gap-1.5">
            <button
              className="cad-btn cad-btn-primary"
              onClick={() => {
                void commitDocument(recoveryDraft.document, { pushUndo: false, markDirty: true });
                setRecoveryDraft(null);
              }}
            >
              Восстановить
            </button>
            <button
              className="cad-btn"
              onClick={() => {
                try {
                  localStorage.removeItem(AUTOSAVE_DOC_KEY);
                } catch {
                  // ignore
                }
                setRecoveryDraft(null);
              }}
            >
              Отклонить
            </button>
          </div>
        </div>
      )}

      {/* Error / Busy Banner */}
      {errorMsg && (
        <div
          className="no-print px-3 py-1 border-b text-[11.5px] flex items-center justify-between shrink-0"
          style={{ background: "var(--hot-soft)", borderColor: "var(--hot)", color: "var(--danger)" }}
        >
          <span>{errorMsg}</span>
          <button className="cad-btn" onClick={() => setErrorMsg(null)}>
            <X size={11} />
          </button>
        </div>
      )}

      {/* ===================== 3. MAIN WORKSPACE AREA ===================== */}
      <div className="flex-1 flex min-h-0 overflow-hidden">
        {/* LEFT DOCK: Project Explorer */}
        {showLeftDock && analysis && (
          <div className="no-print w-[228px] shrink-0 h-full overflow-hidden">
            <ProjectExplorer
              analysis={analysis}
              selected={selected}
              onSelect={setSelected}
              onHighlightLoop={(loop) => {
                setHighlightedPath(null);
                setHighlightedLoop(loop);
                setActiveTab("grid");
              }}
              onHighlightPath={(path) => {
                setHighlightedLoop(null);
                setHighlightedPath(path);
                setActiveTab("grid");
              }}
              onToggleIntegrityArea={handleToggleIntegrityArea}
            />
          </div>
        )}

        {/* CENTER COLUMN: MDI Tabbed Canvas (+ optional Split View) + Bottom Dock */}
        <div className="flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden">
          {/* Primary Tab Strip */}
          <div
            className="no-print h-[30px] shrink-0 px-1.5 border-b flex items-center justify-between gap-1 overflow-x-auto"
            style={{ background: "var(--bg-header)", borderColor: "var(--border)" }}
          >
            <div className="flex items-center gap-0.5">
              {TABS.map((t) => {
                const isAct = activeTab === t.id;
                return (
                  <button
                    key={t.id}
                    onClick={() => setActiveTab(t.id)}
                    className="px-2.5 py-1 text-[11.5px] font-medium rounded-t-xs border-x border-t flex items-center gap-1 transition-colors whitespace-nowrap"
                    style={{
                      background: isAct ? "var(--bg-paper)" : "transparent",
                      borderColor: isAct ? "var(--border)" : "transparent",
                      color: isAct ? "var(--accent)" : "var(--text-secondary)",
                      marginBottom: isAct ? "-1px" : "0",
                    }}
                  >
                    {t.icon}
                    <span>{t.label}</span>
                  </button>
                );
              })}
            </div>

            {splitView && (
              <div className="flex items-center gap-1.5 text-[11px] shrink-0 pr-1">
                <span style={{ color: "var(--text-muted)" }}>Справа:</span>
                <select
                  className="cad-input text-[11px] py-0.5"
                  value={secondaryTab}
                  onChange={(e) => setSecondaryTab(e.target.value as MainTab)}
                >
                  {TABS.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.label}
                    </option>
                  ))}
                </select>
              </div>
            )}
          </div>

          {/* Central Canvas (Single or Synchronized Split View) */}
          <div
            className="print-canvas flex-1 min-h-0 flex overflow-hidden"
            style={{ background: "var(--bg-paper)" }}
          >
            {!analysis ? (
              <div className="flex-1 flex items-center justify-center text-[13px]" style={{ color: "var(--text-muted)" }}>
                {busyMsg ?? "Инициализация инженерного ядра hint-core…"}
              </div>
            ) : (
              <>
                <div className="flex-1 min-w-0 h-full overflow-hidden">
                  {renderTabContent(activeTab)}
                </div>
                {splitView && (
                  <div
                    className="w-[46%] min-w-[340px] h-full border-l overflow-hidden"
                    style={{ borderColor: "var(--border)" }}
                  >
                    {renderTabContent(secondaryTab)}
                  </div>
                )}
              </>
            )}
          </div>

          {/* BOTTOM DOCK: Drag Resize Handle + Engineering Tables */}
          {showBottomDock && analysis && (
            <>
              <div
                onMouseDown={onStartBottomDrag}
                className="no-print h-[4px] shrink-0 cursor-row-resize hover:bg-[var(--accent)] transition-colors"
                style={{ background: "var(--border-subtle)" }}
                title="Потяните для изменения высоты нижней панели"
              />
              <div style={{ height: `${bottomHeight}px` }} className="no-print shrink-0 overflow-hidden">
                <BottomDock
                  analysis={analysis}
                  selected={selected}
                  onSelect={setSelected}
                  onUpdateDocument={handleUpdateDocument}
                  onRemoveExchanger={handleRemoveExchanger}
                  onOpenStreamEditor={(streamId, initialIsHot) =>
                    setModal({ kind: "streamEditor", streamId, initialIsHot })
                  }
                  onHighlightLoop={(loop) => {
                    setHighlightedPath(null);
                    setHighlightedLoop(loop);
                    setActiveTab("grid");
                  }}
                  onHighlightPath={(path) => {
                    setHighlightedLoop(null);
                    setHighlightedPath(path);
                    setActiveTab("grid");
                  }}
                  onApplyShift={handleApplyShift}
                  onAskAi={askAi}
                  baseline={baseline}
                  onPinBaseline={handlePinBaseline}
                  onClearBaseline={() => setBaseline(null)}
                />
              </div>
            </>
          )}
        </div>

        {/* RIGHT DOCK: Resizable Property Inspector + Hitori AI Assistant */}
        {showRightDock && analysis && (
          <>
            <div
              onMouseDown={onStartRightDrag}
              className="no-print w-[4px] shrink-0 cursor-col-resize hover:bg-[var(--accent)] transition-colors"
              style={{ background: "var(--border)" }}
              title="Потяните, чтобы изменить ширину правой панели"
            />
            <div
              style={{ width: `${rightWidth}px`, background: "var(--bg-panel)" }}
              className="no-print shrink-0 h-full overflow-hidden flex flex-col"
            >
              {/* Right Dock Mode Tabs: Inspector vs Hitori AI */}
              <div
                className="flex items-center border-b shrink-0 text-[11px]"
                style={{ background: "var(--bg-header)", borderColor: "var(--border)" }}
              >
                <button
                  type="button"
                  className="flex-1 py-1.5 px-2 font-semibold flex items-center justify-center gap-1 border-b-2 transition-colors"
                  style={{
                    borderColor: rightDockTab === "inspector" ? "var(--accent)" : "transparent",
                    color: rightDockTab === "inspector" ? "var(--text-main)" : "var(--text-secondary)",
                    background: rightDockTab === "inspector" ? "var(--bg-panel)" : "transparent",
                  }}
                  onClick={() => setRightDockTab("inspector")}
                >
                  <SlidersHorizontal size={12} /> Инспектор
                </button>
                <button
                  type="button"
                  className="flex-1 py-1.5 px-2 font-semibold flex items-center justify-center gap-1 border-b-2 transition-colors"
                  style={{
                    borderColor: rightDockTab === "ai" ? "var(--accent)" : "transparent",
                    color: rightDockTab === "ai" ? "var(--accent)" : "var(--text-secondary)",
                    background: rightDockTab === "ai" ? "var(--bg-panel)" : "transparent",
                  }}
                  onClick={() => setRightDockTab("ai")}
                  title="Открыть ИИ-ассистент (Ctrl+I)"
                >
                  <Sparkles size={12} /> ИИ-ассистент
                </button>
              </div>

              <div className={`flex-1 min-h-0 overflow-hidden ${rightDockTab === "inspector" ? "" : "hidden"}`}>
                <InspectorPanel
                  analysis={analysis}
                  selected={selected}
                  onUpdateDocument={handleUpdateDocument}
                  onUpdateExchanger={handleUpdateExchanger}
                  onRemoveExchanger={handleRemoveExchanger}
                  onOpenHtcWizard={(streamId) => setModal({ kind: "htc", streamId })}
                  onOpenCostWizard={(targetStreamId) => setModal({ kind: "cost", targetStreamId })}
                  onOpenThermalVerify={(exchangerId) => setModal({ kind: "thermal", exchangerId })}
                  onOpenExchangerSpec={(exchangerId) => setModal({ kind: "exchangerSpec", exchangerId })}
                  onOpenSplitModal={(streamId) => setModal({ kind: "split", streamId })}
                  onOpenStreamEditor={(streamId, initialIsHot) =>
                    setModal({ kind: "streamEditor", streamId, initialIsHot })
                  }
                  onAskAi={askAi}
                />
              </div>

              <div className={`flex-1 min-h-0 overflow-hidden ${rightDockTab === "ai" ? "" : "hidden"}`}>
                <Suspense
                  fallback={
                    <div className="h-full flex items-center justify-center text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                      Загрузка Hitori AI…
                    </div>
                  }
                >
                  <AiAssistantPanel
                    document={analysis.document}
                    pendingPrompt={pendingAiPrompt}
                    onConsumePendingPrompt={() => setPendingAiPrompt(null)}
                    onApplyDocument={handleApplyAiDocument}
                  />
                </Suspense>
              </div>
            </div>
          </>
        )}
      </div>

      {/* ===================== 4. LIVE ENGINEERING STATUS BAR (24px) ===================== */}
      <div
        className="no-print h-[24px] shrink-0 px-2.5 border-t flex items-center justify-between text-[11px] num"
        style={{ background: "var(--bg-header)", borderColor: "var(--border)", color: "var(--text-secondary)" }}
      >
        <div className="flex items-center gap-3 overflow-hidden">
          <span className="font-semibold truncate max-w-[200px]" title={currentFilePath ?? ""}>
            {busyMsg ? busyMsg : doc ? `${doc.title}` : "Готов"}
          </span>
          {pinch && targets && (
            <>
              <span>
                Пинч:{" "}
                <b style={{ color: "var(--pinch)" }}>
                  {targets.t_pinch_hot !== null && targets.t_pinch_cold !== null
                    ? `${targets.t_pinch_hot.toFixed(1)} / ${targets.t_pinch_cold.toFixed(1)} ${uT}`
                    : "Пороговая задача"}
                </b>
              </span>
              <span>
                Q<sub>H</sub>:{" "}
                <b style={{ color: "var(--hot)" }}>
                  {henEval ? henEval.total_hot_utility.toFixed(1) : "0"} / {pinch.q_hot_min.toFixed(1)} кВт
                </b>
              </span>
              <span>
                Q<sub>C</sub>:{" "}
                <b style={{ color: "var(--cold)" }}>
                  {henEval ? henEval.total_cold_utility.toFixed(1) : "0"} / {pinch.q_cold_min.toFixed(1)} кВт
                </b>
              </span>
              <span>
                ТО:{" "}
                <b>
                  {henEval?.exchangers.length ?? 0} / {targets.units.n_min_mer}
                </b>
              </span>
              <span>
                A:{" "}
                <b>
                  {henEval ? henEval.total_area.toFixed(1) : "0"} / {targets.area_min.toFixed(1)} м²
                </b>
              </span>
            </>
          )}
        </div>

        <div className="flex items-center gap-3 shrink-0">
          {baseline && henEval && (
            <span
              className="px-1.5 py-0.5 rounded-xs font-semibold"
              style={{
                background: "var(--bg-panel)",
                color:
                  henEval.total_annual_cost <= baseline.totalAnnualCost + 0.5
                    ? "var(--recovery)"
                    : "var(--danger)",
              }}
              title="Разница полных годовых затрат TAC относительно зафиксированной базы"
            >
              📌 ΔTAC: {henEval.total_annual_cost - baseline.totalAnnualCost >= 0 ? "+" : ""}
              {(henEval.total_annual_cost - baseline.totalAnnualCost).toFixed(0)} $/г
            </span>
          )}
          {rpa && (
            <span
              className="font-semibold"
              style={{
                color:
                  rpa.energy_penalty_kw > 0.1 || (henEval?.total_cross_pinch_heat ?? 0) > 0.1
                    ? "var(--danger)"
                    : "var(--recovery)",
              }}
            >
              {rpa.energy_penalty_kw > 0.1 || (henEval?.total_cross_pinch_heat ?? 0) > 0.1
                ? `⚠ Штраф RPA +${Math.max(rpa.energy_penalty_kw, henEval?.total_cross_pinch_heat ?? 0).toFixed(1)} кВт`
                : "✓ Без переноса через пинч"}
            </span>
          )}
          {toastMsg && (
            <span
              className="px-2 py-0.5 rounded-xs font-semibold"
              style={{ background: "var(--recovery-soft)", color: "var(--recovery)" }}
            >
              {toastMsg}
            </span>
          )}
          {lastAutosaveAt && (
            <span style={{ color: "var(--text-muted)" }} title="Последнее автосохранение в локальный буфер">
              Автосохр. {lastAutosaveAt}
            </span>
          )}
          <span style={{ color: "var(--text-muted)" }}>Hitori v0.5.0</span>
        </div>
      </div>

      {/* ===================== 5. ENGINEERING MODALS (LAZY-LOADED) ===================== */}
      <Suspense fallback={null}>
        {analysis && modal.kind === "htc" && (
          <HtcWizardModal
            analysis={analysis}
            streamId={modal.streamId}
            onClose={() => setModal({ kind: "none" })}
            onApply={handleApplyHtc}
          />
        )}
        {analysis && modal.kind === "thermal" && (
          <ThermalVerifyModal
            analysis={analysis}
            exchangerId={modal.exchangerId}
            onClose={() => setModal({ kind: "none" })}
          />
        )}
        {analysis && modal.kind === "exchangerSpec" && (
          <ExchangerSpecModal
            analysis={analysis}
            exchangerId={modal.exchangerId}
            initialHot={modal.hot}
            initialCold={modal.cold}
            onClose={() => setModal({ kind: "none" })}
            onSubmit={handlePlaceParametricExchanger}
          />
        )}
        {analysis && modal.kind === "split" && (
          <SplitStreamModal
            analysis={analysis}
            streamId={modal.streamId}
            initialTFrom={modal.initialTFrom}
            onClose={() => setModal({ kind: "none" })}
            onApplySplit={handleApplyRangedSplit}
            onAutoCalcTemps={handleAutoCalcSplitTemps}
          />
        )}
        {analysis && modal.kind === "cost" && (
          <CostAndLangModal
            targetStreamId={modal.targetStreamId}
            onClose={() => setModal({ kind: "none" })}
            onApplyCost={handleApplyCost}
            onApplyLang={handleApplyLang}
          />
        )}
        {analysis && modal.kind === "feasibility" && (
          <FeasibilityModal
            analysis={analysis}
            onClose={() => setModal({ kind: "none" })}
            onPlaceExchanger={handlePlaceExchanger}
            onOpenSplitModal={(streamId, initialTFrom) =>
              setModal({ kind: "split", streamId, initialTFrom })
            }
          />
        )}
        {analysis && modal.kind === "areas" && (
          <IntegrityAreasModal
            analysis={analysis}
            onClose={() => setModal({ kind: "none" })}
            onUpdateDocument={handleUpdateDocument}
          />
        )}
        {analysis && modal.kind === "report" && (
          <ReportModal analysis={analysis} onClose={() => setModal({ kind: "none" })} />
        )}
        {modal.kind === "gridFormat" && (
          <GridFormatModal
            format={gridFormat}
            onChange={setGridFormat}
            onClose={() => setModal({ kind: "none" })}
          />
        )}
        {analysis && modal.kind === "morePlots" && (
          <MorePlotsModal analysis={analysis} onClose={() => setModal({ kind: "none" })} />
        )}
        {modal.kind === "newProject" && (
          <NewProjectModal
            onClose={() => setModal({ kind: "none" })}
            onCreate={handleCreateEmptyProject}
          />
        )}
        {analysis && modal.kind === "streamEditor" && (
          <StreamEditorModal
            analysis={analysis}
            streamId={modal.streamId}
            initialIsHot={modal.initialIsHot}
            onClose={() => setModal({ kind: "none" })}
            onSaveStream={handleSaveStreamFromModal}
            onDeleteStream={(streamId) =>
              handleUpdateDocument((d) => ({
                ...d,
                project: {
                  ...d.project,
                  streams: d.project.streams.filter((s) => s.id !== streamId),
                },
                splits: d.splits.filter((sp) => sp.stream_id !== streamId),
              }))
            }
          />
        )}
      </Suspense>

      {modal.kind === "about" && (
        <div
          className="no-print fixed inset-0 z-50 flex items-center justify-center bg-black/45 p-4"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) setModal({ kind: "none" });
          }}
        >
          <div
            className="w-full max-w-xl border rounded-sm shadow-2xl overflow-hidden"
            style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
          >
            <div
              className="px-3 py-2 border-b flex items-center justify-between"
              style={{ background: "var(--bg-header)", borderColor: "var(--border)" }}
            >
              <span className="font-semibold text-[12.5px] flex items-center gap-1.5">
                <BookOpen size={13} /> О программе Hitori v0.5.0 — Горячие клавиши
              </span>
              <button className="cad-btn" onClick={() => setModal({ kind: "none" })}>
                <X size={13} />
              </button>
            </div>
            <div className="p-3.5 space-y-3 text-[11.5px]">
              <p>
                <b>Hitori v0.5.0</b> — современная инженерная рабочая станция пинч-анализа и синтеза
                теплообменных сетей (HEN) со встроенным <b>ИИ-ассистентом Hitori AI</b>, полным паритетом с{" "}
                <b>HINT 2.2</b> и вычислительным ядром Rust (<code>hint-core</code> + <code>hint-ai</code>).
              </p>
              <div className="grid grid-cols-2 gap-1.5 num text-[11px]">
                {[
                  ["Ctrl + I", "ИИ-ассистент Hitori AI (правая панель)"],
                  ["Ctrl + N", "Создать новый проект с нуля"],
                  ["Ctrl + O", "Открыть .int / .hitori.json"],
                  ["Ctrl + S / Ctrl+Shift+S", "Сохранить / Сохранить как…"],
                  ["Ctrl + Shift + E", "Экспорт в HINT 2.2 (*.int)"],
                  ["Ctrl + Z / Ctrl + Y", "Отменить / Повторить"],
                  ["Ctrl + D / Ctrl + H", "Новый поток / Новый ТО"],
                  ["Del / Backspace", "Удалить выбранный поток / ТО"],
                  ["Перетаскивание узлов ТО", "Двигать гор./хол. кружки независимо (наклон)"],
                  ["Shift + Клик по ТО", "Ручной выбор петли / пути (±ΔQ)"],
                  ["Ctrl + + / − / 0", "Масштаб сетки (+ / − / 100%)"],
                  ["Ctrl + P / Esc", "Печать / закрыть окно"],
                  ["Shift + C / Shift + G", "Составные кривые / БСК (GCC)"],
                ].map(([key, desc]) => (
                  <div
                    key={key}
                    className="flex items-center justify-between px-2 py-1 border rounded-xs"
                    style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
                  >
                    <kbd className="font-bold">{key}</kbd>
                    <span className="font-sans" style={{ color: "var(--text-secondary)" }}>
                      {desc}
                    </span>
                  </div>
                ))}
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

export default App;
