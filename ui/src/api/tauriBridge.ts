import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AiConfig,
  AiConnectionCheck,
  AiTurnRequest,
  AiTurnResponse,
  AnalysisSettings,
  CostCatalogResponse,
  CostCorrelationEstimate,
  CostModel,
  DtMinSweepResponse,
  FixedUaSimulationResult,
  FormulaMode,
  FurnaceEvaluation,
  GeneratedReport,
  HeatExchanger,
  HtcEstimate,
  McpSetupInfo,
  NetworkSensitivityParameter,
  NetworkSensitivityResult,
  NewEmptyWorkspaceRequest,
  ParametricPreviewResult,
  PhysicalProperties,
  PlaceExchangerRequest,
  PlaceParametricExchangerRequest,
  ProviderPresetInfo,
  ReportSections,
  RetrofitAnalysisResult,
  SampleFileInfo,
  SensitivityParameter,
  SensitivityResult,
  ShiftCostPoint,
  ShiftStep,
  Stream,
  StreamKind,
  StreamSplit,
  SweepValues,
  TempEnthalpyPoint,
  ThermalVerificationInput,
  ThermalVerificationResult,
  WorkspaceAnalysis,
  WorkspaceDocument,
} from "../types/hint";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function listSampleIntFiles(): Promise<SampleFileInfo[]> {
  return invoke("list_sample_int_files");
}

export async function openIntFile(path: string): Promise<WorkspaceAnalysis> {
  return invoke("open_int_file", { path });
}

export async function exportIntFile(path: string, document: WorkspaceDocument): Promise<void> {
  return invoke("export_int_file", { path, document });
}

export async function openJsonFile(path: string): Promise<WorkspaceAnalysis> {
  return invoke("open_json_file", { path });
}

export async function saveJsonFile(path: string, document: WorkspaceDocument): Promise<void> {
  return invoke("save_json_file", { path, document });
}

export async function saveTextFile(path: string, content: string): Promise<void> {
  return invoke("save_text_file", { path, content });
}

export async function saveBinaryFile(path: string, bytes: Uint8Array): Promise<void> {
  return invoke("save_binary_file", { path, bytes: Array.from(bytes) });
}

export async function newEmptyWorkspace(
  req?: NewEmptyWorkspaceRequest
): Promise<WorkspaceAnalysis> {
  return invoke("new_empty_workspace", { req: req ?? null });
}

export async function newDemoWorkspace(): Promise<WorkspaceAnalysis> {
  return invoke("new_demo_workspace");
}

export async function analyzeWorkspace(document: WorkspaceDocument): Promise<WorkspaceAnalysis> {
  return invoke("analyze_workspace", { document });
}

export async function sweepDtMin(
  streams: Stream[],
  dtStart: number,
  dtEnd: number,
  steps: number,
  costModel: CostModel,
  settings: AnalysisSettings
): Promise<DtMinSweepResponse> {
  return invoke("sweep_dt_min_cmd", {
    streams,
    dtStart,
    dtEnd,
    steps,
    costModel,
    settings,
  });
}

export async function placeExchanger(
  document: WorkspaceDocument,
  req: PlaceExchangerRequest
): Promise<WorkspaceAnalysis> {
  return invoke("place_exchanger_cmd", { document, req });
}

export async function placeParametricExchanger(
  document: WorkspaceDocument,
  req: PlaceParametricExchangerRequest
): Promise<WorkspaceAnalysis> {
  return invoke("place_parametric_exchanger_cmd", { document, req });
}

export async function previewParametricExchanger(
  document: WorkspaceDocument,
  req: PlaceParametricExchangerRequest
): Promise<ParametricPreviewResult> {
  return invoke("preview_parametric_exchanger_cmd", { document, req });
}

export async function updateExchanger(
  document: WorkspaceDocument,
  exchanger: HeatExchanger
): Promise<WorkspaceAnalysis> {
  return invoke("update_exchanger_cmd", { document, exchanger });
}

export async function removeExchanger(
  document: WorkspaceDocument,
  exchangerId: number
): Promise<WorkspaceAnalysis> {
  return invoke("remove_exchanger_cmd", { document, exchangerId });
}

export async function setStreamSplit(
  document: WorkspaceDocument,
  streamId: number,
  fractions: number[]
): Promise<WorkspaceAnalysis> {
  return invoke("set_stream_split_cmd", { document, streamId, fractions });
}

export async function setRangedSplit(
  document: WorkspaceDocument,
  streamId: number,
  split: StreamSplit | null
): Promise<WorkspaceAnalysis> {
  return invoke("set_ranged_split_cmd", { document, streamId, split });
}

export async function autoCalculateSplitTemps(
  document: WorkspaceDocument,
  streamId: number
): Promise<WorkspaceAnalysis> {
  return invoke("auto_calculate_split_temps_cmd", { document, streamId });
}

export async function applyLoopPathShift(
  document: WorkspaceDocument,
  steps: ShiftStep[],
  deltaQ: number
): Promise<WorkspaceAnalysis> {
  return invoke("apply_loop_path_shift_cmd", { document, steps, deltaQ });
}

export async function analyzeShiftCost(
  document: WorkspaceDocument,
  steps: ShiftStep[],
  dqStart: number,
  dqEnd: number,
  numPoints: number
): Promise<ShiftCostPoint[]> {
  return invoke("analyze_shift_cost_cmd", {
    document,
    steps,
    dqStart,
    dqEnd,
    numPoints,
  });
}

export async function estimateHtc(
  correlationIdx: number,
  props: PhysicalProperties
): Promise<HtcEstimate> {
  return invoke("estimate_htc_cmd", { correlationIdx, props });
}

export async function verifyExchangerThermal(
  input: ThermalVerificationInput
): Promise<ThermalVerificationResult> {
  return invoke("verify_exchanger_thermal_cmd", { input });
}

export async function getCostCatalog(): Promise<CostCatalogResponse> {
  return invoke("get_cost_catalog_cmd");
}

export async function estimateCostCorrelation(
  equipmentId: string,
  materialId: string,
  pressureId: string,
  cepciCurrent: number,
  areaM2: number | null = null
): Promise<CostCorrelationEstimate> {
  return invoke("estimate_cost_correlation_cmd", {
    equipmentId,
    materialId,
    pressureId,
    cepciCurrent,
    areaM2,
  });
}

export async function evaluateEnthalpyFormula(
  formula: string,
  mode: FormulaMode,
  tSupply: number,
  tTarget: number,
  hTotal: number,
  numSegments: number,
  kind: StreamKind
): Promise<TempEnthalpyPoint[]> {
  return invoke("evaluate_enthalpy_formula_cmd", {
    formula,
    mode,
    tSupply,
    tTarget,
    hTotal,
    numSegments,
    kind,
  });
}

export async function analyzeRetrofit(
  document: WorkspaceDocument
): Promise<RetrofitAnalysisResult> {
  return invoke("analyze_retrofit_cmd", { document });
}

export async function runSensitivity(
  document: WorkspaceDocument,
  parameter: SensitivityParameter,
  minVal: number,
  maxVal: number,
  numPoints: number
): Promise<SensitivityResult> {
  return invoke("run_sensitivity_cmd", {
    document,
    parameter,
    minVal,
    maxVal,
    numPoints,
  });
}

export async function runSensitivitySweep(
  document: WorkspaceDocument,
  parameter: SensitivityParameter,
  sweep: SweepValues
): Promise<SensitivityResult> {
  return invoke("run_sensitivity_sweep_cmd", {
    document,
    parameter,
    sweep,
  });
}

export async function simulateFixedUa(
  document: WorkspaceDocument,
  uaOverrides: Record<number, number> = {},
  calcSequence: number[] | null = null
): Promise<FixedUaSimulationResult> {
  return invoke("simulate_fixed_ua_cmd", {
    document,
    uaOverrides,
    calcSequence,
  });
}

export async function runNetworkSensitivity(
  document: WorkspaceDocument,
  parameter: NetworkSensitivityParameter,
  sweep: SweepValues,
  uaOverrides: Record<number, number> = {},
  calcSequence: number[] | null = null
): Promise<NetworkSensitivityResult> {
  return invoke("run_network_sensitivity_cmd", {
    document,
    parameter,
    sweep,
    uaOverrides,
    calcSequence,
  });
}

export async function evaluateFurnace(
  qHotMin: number,
  tAdiabatic: number,
  tAcidDew: number,
  tPinchShifted: number,
  dtShiftFg: number,
  tAmbient: number
): Promise<FurnaceEvaluation> {
  return invoke("evaluate_furnace_cmd", {
    qHotMin,
    tAdiabatic,
    tAcidDew,
    tPinchShifted,
    dtShiftFg,
    tAmbient,
  });
}

export async function generateReport(
  document: WorkspaceDocument,
  sections: ReportSections
): Promise<GeneratedReport> {
  return invoke("generate_report_cmd", { document, sections });
}

/* ==================== AI ASSISTANT & MCP IPC ==================== */

export async function getMcpSetupInfo(): Promise<McpSetupInfo> {
  return invoke("get_mcp_setup_info_cmd");
}

export async function getFileMtime(path: string): Promise<number | null> {
  return invoke("get_file_mtime_cmd", { path });
}

export async function getAiProviderPresets(): Promise<ProviderPresetInfo[]> {
  return invoke("ai_provider_presets_cmd");
}

export async function testAiConnection(config: AiConfig): Promise<AiConnectionCheck> {
  return invoke("ai_test_connection_cmd", { config });
}

export async function runAiChatTurn(request: AiTurnRequest): Promise<AiTurnResponse> {
  return invoke("ai_chat_turn_cmd", { request });
}

export async function pickOpenProjectFile(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    filters: [
      { name: "Проекты Hitori / HINT", extensions: ["int", "json"] },
      { name: "Legacy HINT 2.2 (*.int)", extensions: ["int"] },
      { name: "Hitori JSON (*.hitori.json, *.hint.json)", extensions: ["json"] },
    ],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickSaveProjectFile(defaultName: string): Promise<string | null> {
  const selected = await save({
    defaultPath: defaultName.endsWith(".hitori.json") || defaultName.endsWith(".hint.json")
      ? defaultName
      : `${defaultName.replace(/\.int$/i, "")}.hitori.json`,
    filters: [{ name: "Hitori JSON (*.hitori.json)", extensions: ["json"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickExportIntFile(defaultName: string): Promise<string | null> {
  const base = defaultName.replace(/\.(hitori\.json|hint\.json|json|int)$/i, "");
  const selected = await save({
    defaultPath: `${base}.int`,
    filters: [{ name: "HINT 2.2 Project (*.int)", extensions: ["int"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function saveExportedText(
  defaultName: string,
  filterName: string,
  ext: string,
  content: string
): Promise<boolean> {
  if (isTauriRuntime()) {
    const path = await save({
      defaultPath: defaultName,
      filters: [{ name: filterName, extensions: [ext] }],
    });
    if (!path) return false;
    await saveTextFile(path, content);
    return true;
  }
  const blob = new Blob([content], { type: "text/plain;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = defaultName;
  a.click();
  URL.revokeObjectURL(url);
  return true;
}

export async function saveExportedBinary(
  defaultName: string,
  filterName: string,
  ext: string,
  mimeType: string,
  bytes: Uint8Array
): Promise<boolean> {
  if (isTauriRuntime()) {
    const path = await save({
      defaultPath: defaultName,
      filters: [{ name: filterName, extensions: [ext] }],
    });
    if (!path) return false;
    await saveBinaryFile(path, bytes);
    return true;
  }
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  const blob = new Blob([copy], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = defaultName;
  a.click();
  URL.revokeObjectURL(url);
  return true;
}
