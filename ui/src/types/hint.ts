export type TemperatureScale = "Celsius" | "Kelvin";
export type AnnualizationMode = "StandardCrf" | "HintLegacy";
export type FormulaMode = "EnthalpyOfTemp" | "TempOfEnthalpy";
export type StreamKind = "Hot" | "Cold";
export type UtilityKind = "Hot" | "Cold";
export type ExchangerKind = "Recuperative" | "Heater" | "Cooler" | "Invalid";
export type IssueSeverity = "Error" | "Warning";
export type PlacementMode = "AbovePinch" | "BelowPinch" | "FromInlets";
export type PinchProblemKind =
  | "Pinched"
  | "ThresholdHotOnly"
  | "ThresholdColdOnly"
  | "BalancedZeroUtilities";
export type AlphaModelKind = "ConstantAlpha" | "IncrementalAlpha";
export type StructuralModKind =
  | "Resequencing"
  | "Repiping"
  | "AddingNewMatch"
  | "StreamSplitting";

export interface Rect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export interface CostCorrelation {
  a: number;
  b: number;
  c: number;
}

export interface CostCorrelationSpec {
  hx_type_index: number;
  material_index: number;
  pressure_index: number;
  cepci: number;
}

export interface CostCorrelationEstimate {
  correlation: CostCorrelation;
  fm_base: number;
  fm_effective: number;
  fp: number;
  cepci_ratio: number;
  area_warning: string | null;
}

export interface PhysicalProperties {
  thermal_conductivity: number;
  viscosity: number;
  density: number;
  liquid_density: number;
  vapour_density: number;
  heat_capacity: number;
  velocity: number;
  tube_diameter: number;
  heat_of_vaporization: number;
  surface_tension: number;
  fin_height: number;
  fin_thickness: number;
  fin_pitch: number;
  inside_diameter: number;
  outside_diameter: number;
  vessel_diameter: number;
  coil_diameter: number;
  agitator_diameter: number;
  rotational_speed: number;
  plate_pitch: number;
}

export interface IntegrityArea {
  id: number;
  name: string;
  color: string;
  stream_ids: number[];
}

export interface ProjectEconomics {
  op_cost_hot: number;
  op_cost_cold: number;
  h_hot_util: number;
  h_cold_util: number;
  t_hot_util_offset: number;
  t_cold_util_offset: number;
  interest_rate: number;
  lang_factor: number;
  payback_years: number;
}

export interface TempEnthalpyPoint {
  temperature: number;
  enthalpy: number;
}

export interface Stream {
  id: number;
  name: string;
  is_phase_change: boolean;
  h: number;
  cost: CostCorrelation;
  points: TempEnthalpyPoint[];
  diagram_rect: Rect;
  dt_shift?: number | null;
  fouling_m2k_per_w?: number;
  physical_props?: PhysicalProperties;
  htc_correlation_id?: number | null;
  integrity_area_id?: number | null;
  enthalpy_formula?: string | null;
  cost_spec?: CostCorrelationSpec | null;
}

export interface Project {
  format_version: number;
  dt_min: number;
  default_cost_1: CostCorrelation;
  default_cost_2: CostCorrelation;
  diagram_bounds: Rect;
  diagram_font: string;
  streams: Stream[];
  trailing_bytes_len: number;
  economics: ProjectEconomics;
  temperature_scale: TemperatureScale;
}

export interface UtilitySpec {
  t_supply: number;
  t_target: number;
  h: number;
  unit_cost: number;
}

export interface CostModel {
  exchanger_cost: CostCorrelation;
  interest_rate: number;
  lifetime_years: number;
  lang_factor: number;
  hot_utility: UtilitySpec | null;
  cold_utility: UtilitySpec | null;
}

export interface Utility {
  id: number;
  name: string;
  kind: UtilityKind;
  t_supply: number;
  t_target: number;
  h: number;
  unit_cost: number;
  cost: CostCorrelation;
}

export interface StreamSplit {
  stream_id: number;
  fractions: number[];
  t_from?: number | null;
  t_to_branches?: number[];
  t_mix?: number | null;
  is_isothermal?: boolean;
  parent_branch?: number | null;
}

export type ExchangerSide =
  | { ProcessStream: { stream_id: number; branch: number | null } }
  | { Utility: { utility_id: number } };

export type ExchangerSpec =
  | { Duty: number }
  | { HotOutletTemp: number }
  | { ColdOutletTemp: number }
  | "TickOff";

export type ExchangerSpecMode =
  | "UserEnthalpy"
  | "UserTemperatures"
  | "ExhaustCold"
  | "ExhaustHot";

export type TempEndpointSpec =
  | "Calculated"
  | "StreamBoundary"
  | { UserValue: number }
  | { Pinch: number }
  | { LinkedExchanger: number };

export interface ParametricExchangerSpec {
  mode: ExchangerSpecMode;
  user_duty: number;
  t_hot_in: TempEndpointSpec;
  t_hot_out: TempEndpointSpec;
  t_cold_in: TempEndpointSpec;
  t_cold_out: TempEndpointSpec;
}

export interface PlaceParametricExchangerRequest {
  exchanger_id: number | null;
  name: string;
  hot: ExchangerSide;
  cold: ExchangerSide;
  spec: ParametricExchangerSpec;
  shells: number;
}

export interface ParametricPreviewResult {
  is_solved: boolean;
  duty: number;
  t_hot_in: number;
  t_hot_out: number;
  t_cold_in: number;
  t_cold_out: number;
  dt_hot_end: number;
  dt_cold_end: number;
  dt_lm: number | null;
  ft_factor: number | null;
  area: number | null;
  capital_cost: number;
  operating_cost: number;
  issues: HenIssue[];
}

export interface HeatExchanger {
  id: number;
  name: string;
  hot: ExchangerSide;
  cold: ExchangerSide;
  duty: number;
  t_hot_in: number;
  t_hot_out: number;
  t_cold_in: number;
  t_cold_out: number;
  shells: number;
  cost_override: CostCorrelation | null;
  spec?: ParametricExchangerSpec | null;
  cost_spec?: CostCorrelationSpec | null;
  is_solved?: boolean;
  diagram_x?: number | null;
  diagram_x_hot?: number | null;
  diagram_x_cold?: number | null;
}

export interface AnalysisSettings {
  use_1_2_shells: boolean;
  x_p: number;
  max_shell_area: number;
  split_capex_above_below: boolean;
  annualization_mode?: AnnualizationMode;
  t_ambient_k: number;
  existing_area_m2: number | null;
  existing_hot_utility_kw: number | null;
}

export interface WorkspaceDocument {
  title: string;
  project: Project;
  utilities: Utility[];
  splits: StreamSplit[];
  exchangers: HeatExchanger[];
  cost_model: CostModel;
  integrity_areas: IntegrityArea[];
  active_integrity_area_ids: number[];
  settings: AnalysisSettings;
}

export interface CascadeInterval {
  t_high_shifted: number;
  t_low_shifted: number;
  sum_cp_hot: number;
  sum_cp_cold: number;
  delta_h: number;
  heat_in: number;
  heat_out: number;
}

export interface CurvePoint {
  enthalpy: number;
  temperature: number;
}

export interface GccPocket {
  above_pinch: boolean;
  t_top_shifted: number;
  t_bottom_shifted: number;
  h_base: number;
  h_peak: number;
  polygon: CurvePoint[];
}

export interface DrivingForcePoint {
  enthalpy: number;
  t_cold: number;
  t_hot: number;
  dt: number;
}

export interface PinchResult {
  dt_min: number;
  q_hot_min: number;
  q_cold_min: number;
  total_hot_duty: number;
  total_cold_duty: number;
  max_heat_recovery: number;
  problem_kind: PinchProblemKind;
  threshold_dt: number | null;
  pinch_temperatures_shifted: number[];
  intervals: CascadeInterval[];
  grand_composite_curve: CurvePoint[];
  gcc_pockets: GccPocket[];
  hot_composite_curve: CurvePoint[];
  cold_composite_curve: CurvePoint[];
  driving_force_plot: DrivingForcePoint[];
}

export interface UnitTargets {
  hot_streams_above: number;
  cold_streams_above: number;
  hot_streams_below: number;
  cold_streams_below: number;
  n_min_above: number;
  n_min_below: number;
  n_min_mer: number;
  n_min_overall: number;
}

export interface AreaInterval {
  h_low: number;
  h_high: number;
  t_hot_low: number;
  t_hot_high: number;
  t_cold_low: number;
  t_cold_high: number;
  dt_lm: number;
  area: number;
  ft_1_2: number;
  area_1_2: number;
  active_streams: number;
  shells_fractional: number;
  above_pinch: boolean;
}

export interface AreaTargetResult {
  total_area: number;
  total_area_1_2: number;
  area_above_pinch: number;
  area_below_pinch: number;
  area_1_2_above: number;
  area_1_2_below: number;
  shells_exact_above: number;
  shells_exact_below: number;
  shells_above: number;
  shells_below: number;
  shells_total: number;
  includes_utilities: boolean;
  intervals: AreaInterval[];
}

export interface TargetSummary {
  dt_min: number;
  q_hot_min: number;
  q_cold_min: number;
  t_pinch_hot: number | null;
  t_pinch_cold: number | null;
  units: UnitTargets;
  area_min: number;
  area_1_2: number;
  shells_total: number;
  shells_above: number;
  shells_below: number;
  operating_cost: number;
  capital_cost_total: number;
  capital_cost_ap_bp: number;
  capital_cost_annual: number;
  total_annual_cost: number;
  problem_kind: PinchProblemKind;
  is_topological_jump: boolean;
}

export interface UtilityAllocation {
  utility_id: number;
  name: string;
  kind: UtilityKind;
  t_supply: number;
  t_target: number;
  t_shifted_high: number;
  t_shifted_low: number;
  assigned_duty_kw: number;
  max_feasible_duty_kw: number;
  annual_cost: number;
}

export interface UtilityPinch {
  utility_id: number;
  utility_name: string;
  kind: UtilityKind;
  t_shifted: number;
  t_hot_actual: number;
  t_cold_actual: number;
}

export interface UtilityPlacementResult {
  allocations: UtilityAllocation[];
  utility_pinches: UtilityPinch[];
  ugcc_hot_curve: CurvePoint[];
  ugcc_cold_curve: CurvePoint[];
  total_hot_covered: number;
  total_cold_covered: number;
  uncovered_hot: number;
  uncovered_cold: number;
  total_annual_utility_cost: number;
  fully_covered: boolean;
}

export interface PinchStreamInfo {
  stream_id: number;
  name: string;
  kind: StreamKind;
  mcp: number | null;
}

export interface MatchFeasibility {
  hot_stream_id: number;
  cold_stream_id: number;
  hot_mcp: number | null;
  cold_mcp: number | null;
  feasible: boolean;
  reason: string;
}

export interface SideFeasibility {
  side: "Above" | "Below";
  hot_streams_at_pinch: PinchStreamInfo[];
  cold_streams_at_pinch: PinchStreamInfo[];
  count_criterion_met: boolean;
  split_recommendation: string | null;
  matches: MatchFeasibility[];
}

export interface FeasibilityReport {
  t_pinch_hot: number | null;
  t_pinch_cold: number | null;
  above: SideFeasibility;
  below: SideFeasibility;
}

export interface HenIssue {
  severity: IssueSeverity;
  exchanger_id: number | null;
  stream_id: number | null;
  code: string;
  message: string;
}

export interface ExchangerResult {
  exchanger_id: number;
  name: string;
  kind: ExchangerKind;
  duty: number;
  dt_hot_end: number;
  dt_cold_end: number;
  dt_lm: number | null;
  ft_factor: number | null;
  u_overall: number;
  area: number | null;
  capital_cost: number;
  operating_cost: number;
  cross_pinch_heat: number;
  utility_pinch_penalty: number;
  issues: HenIssue[];
}

export interface StreamNetworkStatus {
  stream_id: number;
  name: string;
  kind: StreamKind;
  required_duty: number;
  assigned_duty: number;
  remaining_duty: number;
  is_complete: boolean;
  over_assigned: boolean;
  remaining_intervals: [number, number][];
}

export interface NetworkEvaluation {
  dt_min: number;
  pinch: PinchResult;
  exchangers: ExchangerResult[];
  streams: StreamNetworkStatus[];
  total_recuperated_duty: number;
  total_hot_utility: number;
  total_cold_utility: number;
  total_area: number;
  total_capital_cost: number;
  total_operating_cost: number;
  total_annual_cost: number;
  total_cross_pinch_heat: number;
  total_utility_pinch_penalty: number;
  total_pinch_penalty: number;
  is_complete: boolean;
  has_errors: boolean;
  issues: HenIssue[];
}

export interface ExchangerProfilePoint {
  q_kw: number;
  t_hot: number;
  t_cold: number;
  dt: number;
}

export interface DfpExchangerSegment {
  exchanger_id: number;
  name: string;
  kind: ExchangerKind;
  duty: number;
  t_cold_1: number;
  dt_1: number;
  t_cold_2: number;
  dt_2: number;
}

export interface RemainingProblemResult {
  original_q_hot_min: number;
  original_q_cold_min: number;
  original_area_min: number;
  remaining_pinch: PinchResult;
  remaining_area_min: number;
  projected_q_hot: number;
  projected_q_cold: number;
  projected_area: number;
  energy_penalty_kw: number;
  area_penalty_m2: number;
}

export type GraphNode = { ProcessStream: number } | { Utility: number };

export interface NodeAdjacencyMatrix {
  nodes: GraphNode[];
  labels: string[];
  matrix: number[][];
  num_exchangers: number;
  connected_components: number;
  independent_loops_count: number;
}

export interface MaximumTree {
  tree_exchanger_ids: number[];
  chord_exchanger_ids: number[];
}

export interface ShiftStep {
  exchanger_id: number;
  sign: number;
}

export interface HeatLoadLoop {
  steps: ShiftStep[];
  max_shift_positive: number;
  breaks_exchanger_positive: number;
  max_shift_negative: number;
  breaks_exchanger_negative: number;
}

export interface HeatLoadPath {
  hot_utility_id: number;
  cold_utility_id: number;
  steps: ShiftStep[];
  max_shift_positive: number;
  max_shift_negative: number;
}

export interface ShiftCostPoint {
  delta_q: number;
  min_approach_dt: number;
  thermodynamically_valid: boolean;
  satisfies_dt_min: boolean;
  num_exchangers: number;
  total_hot_utility: number;
  total_cold_utility: number;
  total_area: number;
  operating_cost: number;
  capital_cost_annual: number;
  total_annual_cost: number;
}

export interface DisturbancePath {
  from_stream_id: number;
  to_stream_id: number;
  exchanger_ids: number[];
}

export interface DisturbancesMatrix {
  stream_ids: number[];
  stream_labels: string[];
  matrix: boolean[][];
  paths: DisturbancePath[];
  reachable_pairs_count: number;
}

export interface ExergyCurvePoint {
  enthalpy: number;
  carnot_factor: number;
  temperature_k: number;
}

export interface ExchangerExergyRow {
  exchanger_id: number;
  name: string;
  exergy_supplied_kw: number;
  exergy_received_kw: number;
  irreversibility_kw: number;
  rational_efficiency_pct: number;
}

export interface ExergyAnalysisResult {
  t_ambient_k: number;
  target_required_exergy_kw: number;
  target_recovered_exergy_kw: number;
  target_irreversibility_kw: number;
  installed_required_exergy_kw: number;
  installed_recovered_exergy_kw: number;
  installed_irreversibility_kw: number;
  installed_rational_efficiency_pct: number;
  hot_exergy_cc: ExergyCurvePoint[];
  cold_exergy_cc: ExergyCurvePoint[];
  exergy_gcc: ExergyCurvePoint[];
  exchanger_rows: ExchangerExergyRow[];
}

export interface PlusMinusHint {
  stream_id: number;
  stream_name: string;
  kind: StreamKind;
  region: string;
  action: string;
  effect: string;
}

export interface WorkspaceAnalysis {
  document: WorkspaceDocument;
  pinch: PinchResult;
  targets: TargetSummary;
  process_area: AreaTargetResult;
  utility_placement: UtilityPlacementResult;
  feasibility: FeasibilityReport;
  hen_eval: NetworkEvaluation;
  dfp_exchangers: DfpExchangerSegment[];
  exchanger_profiles: Record<string, ExchangerProfilePoint[]>;
  remaining_problem: RemainingProblemResult;
  nam: NodeAdjacencyMatrix;
  nam_dat: string;
  max_tree: MaximumTree;
  loops: HeatLoadLoop[];
  paths: HeatLoadPath[];
  disturbances: DisturbancesMatrix;
  exergy: ExergyAnalysisResult;
  plus_minus_hints: PlusMinusHint[];
}

export interface NewEmptyWorkspaceRequest {
  title: string;
  dt_min: number;
  temperature_scale: TemperatureScale;
  include_default_utilities: boolean;
  hot_util_temp?: number | null;
  cold_util_in?: number | null;
  cold_util_out?: number | null;
  hot_util_cost?: number | null;
  cold_util_cost?: number | null;
  lang_factor?: number | null;
  interest_rate?: number | null;
  lifetime_years?: number | null;
  annualization_mode?: AnnualizationMode | null;
}

export interface SampleFileInfo {
  name: string;
  path: string;
  size_bytes: number;
}

export interface DtMinSweepResponse {
  points: TargetSummary[];
  optimum: TargetSummary;
}

export interface PlaceExchangerRequest {
  name: string;
  mode: PlacementMode;
  hot: ExchangerSide;
  cold: ExchangerSide;
  t_hot_anchor: number | null;
  t_cold_anchor: number | null;
  spec: ExchangerSpec;
  shells: number;
}

export interface HtcEstimate {
  correlation: string;
  label: string;
  formula: string;
  re: number | null;
  pr: number | null;
  nu: number | null;
  h_w_m2k: number;
  h_kw_m2k: number;
}

export interface ThermalVerificationInput {
  duty_kw: number;
  t_hot_in: number;
  t_hot_out: number;
  t_cold_in: number;
  t_cold_out: number;
  alpha_hot_w_m2k: number;
  alpha_cold_w_m2k: number;
  fouling_hot_m2k_per_w: number;
  fouling_cold_m2k_per_w: number;
  wall_thickness_m: number;
  wall_conductivity_w_mk: number;
  heat_loss_fraction: number;
  shells: number;
  installed_area_m2: number | null;
}

export interface ThermalVerificationResult {
  design_duty_kw: number;
  total_resistance_m2k_per_w: number;
  u_clean_w_m2k: number;
  u_dirty_w_m2k: number;
  u_dirty_kw_m2k: number;
  r_param: number;
  p_param: number;
  dt_lm: number | null;
  ft_factor: number | null;
  min_shells_1_2: number;
  required_area_m2: number | null;
  surface_margin_pct: number | null;
}

export interface LangItem {
  key: string;
  label_ru: string;
  factor: number;
}

export interface LangFactorBreakdown {
  process_type: string;
  total: number;
  items: LangItem[];
}

export interface CostCatalogResponse {
  cepci_base: number;
  equipment: {
    id: string;
    hint_index: number | null;
    name_en: string;
    name_ru: string;
    area_min_m2: number;
    area_max_m2: number;
    base_cost: CostCorrelation;
  }[];
  materials: { id: string; hint_index: number | null; name_en: string; name_ru: string; factor: number }[];
  pressures: { id: string; hint_index: number | null; label: string; factor: number }[];
  lang_fluids: LangFactorBreakdown;
  lang_fluids_solids: LangFactorBreakdown;
  lang_solids: LangFactorBreakdown;
}

export interface RetrofitCurvePoint {
  dt_min: number;
  energy_kw: number;
  target_area_m2: number;
  area_const_alpha_m2: number;
  area_inc_alpha_m2: number;
  energy_savings_kw: number;
  annual_savings_usd: number;
  investment_usd: number;
  payback_years: number | null;
}

export interface RetrofitAnalysisResult {
  existing_energy_kw: number;
  existing_area_m2: number;
  target_area_at_existing_e: number;
  area_efficiency_alpha: number;
  recommended_alpha_model: AlphaModelKind;
  potential_savings_kw: number;
  curve: RetrofitCurvePoint[];
  network_pinch_matches: {
    exchanger_id: number;
    name: string;
    min_approach_dt: number;
    duty_kw: number;
    t_hot_pinch_side: number;
    t_cold_pinch_side: number;
  }[];
  network_pinch_matches_process_pinch: boolean;
  recommendations: {
    kind: StructuralModKind;
    priority: number;
    title: string;
    detail: string;
  }[];
}

export type SweepValues =
  | { Range: { min: number; max: number; num_points: number } }
  | { Table: number[] };

export type SensitivityParameter =
  | { StreamSupplyTemp: { stream_id: number } }
  | { StreamMcp: { stream_id: number } }
  | "DtMin";

export type NetworkSensitivityParameter =
  | { StreamSupplyTemp: { stream_id: number } }
  | { StreamMcp: { stream_id: number } }
  | "DtMin"
  | { TempTempPct: { stream_id_1: number; stream_id_2: number } }
  | { TempMcpPct: { temp_stream_id: number; mcp_stream_id: number } };

export interface FixedUaExchangerResult {
  id: number;
  name: string;
  ua_kw_per_k: number;
  duty: number;
  t_hot_in: number;
  t_hot_out: number;
  t_cold_in: number;
  t_cold_out: number;
  lmtd: number;
  ft_factor: number;
  min_approach: number;
  iterations: number;
  converged: boolean;
}

export interface FixedUaSimulationResult {
  exchangers: FixedUaExchangerResult[];
  calc_sequence: number[];
  outer_iterations: number;
  converged: boolean;
  max_temp_residual: number;
  total_recuperated_duty: number;
  total_hot_utility: number;
  total_cold_utility: number;
  min_approach_k: number;
  has_crossover: boolean;
  evaluation: NetworkEvaluation;
}

export interface NetworkSensitivityExchangerSnapshot {
  exchanger_id: number;
  name: string;
  duty: number;
  t_hot_in: number;
  t_hot_out: number;
  t_cold_in: number;
  t_cold_out: number;
  min_approach: number;
}

export interface NetworkSensitivityPoint {
  param_value: number;
  q_hot_target: number;
  q_cold_target: number;
  q_hot_network: number;
  q_cold_network: number;
  q_recuperated: number;
  min_approach_k: number;
  has_crossover: boolean;
  converged: boolean;
  total_annual_cost: number;
  exchangers: NetworkSensitivityExchangerSnapshot[];
}

export interface NetworkSensitivityResult {
  parameter: NetworkSensitivityParameter;
  label: string;
  x_unit: string;
  base_value: number;
  calc_sequence: number[];
  points: NetworkSensitivityPoint[];
  elasticity_qh_net: number;
  elasticity_qc_net: number;
  elasticity_q_recup: number;
  elasticity_tac: number;
}

export interface SensitivityPoint {
  param_value: number;
  q_hot_min: number;
  q_cold_min: number;
  t_pinch_hot: number | null;
  area_min: number;
  operating_cost: number;
  capital_cost_annual: number;
  total_annual_cost: number;
}

export interface SensitivityResult {
  parameter: SensitivityParameter;
  label: string;
  base_value: number;
  points: SensitivityPoint[];
  elasticity_qh: number;
  elasticity_qc: number;
  elasticity_tac: number;
}

export interface FurnaceEvaluation {
  t_adiabatic: number;
  t_stack: number;
  cp_flue_gas: number;
  q_fuel_kw: number;
  q_stack_loss_kw: number;
  thermal_efficiency_pct: number;
}

export interface ReportSections {
  include_streams: boolean;
  include_cascade_and_targets: boolean;
  include_utilities: boolean;
  include_exchangers_and_rpa: boolean;
  include_loops_and_disturbances: boolean;
  include_exergy: boolean;
}

export interface GeneratedReport {
  html: string;
  markdown: string;
}

/** Utility helpers for Stream domain fields */
export function streamTs(s: Stream): number {
  return s.points[0]?.temperature ?? 0;
}
export function streamTt(s: Stream): number {
  return s.points[s.points.length - 1]?.temperature ?? 0;
}
export function streamDh(s: Stream): number {
  if (s.points.length < 2) return 0;
  return s.points[s.points.length - 1].enthalpy - s.points[0].enthalpy;
}
export function streamKind(s: Stream): StreamKind {
  const dh = streamDh(s);
  if (dh < 0) return "Hot";
  if (dh > 0) return "Cold";
  return streamTs(s) >= streamTt(s) ? "Hot" : "Cold";
}
export function streamMcp(s: Stream): number | null {
  const dt = Math.abs(streamTs(s) - streamTt(s));
  return dt < 1e-9 ? null : Math.abs(streamDh(s)) / dt;
}
export function defaultPhysicalProps(): PhysicalProperties {
  return {
    thermal_conductivity: 0.6,
    viscosity: 0.001,
    density: 1000.0,
    liquid_density: 1000.0,
    vapour_density: 1.0,
    heat_capacity: 4180.0,
    velocity: 2.0,
    tube_diameter: 0.1,
    heat_of_vaporization: 20000.0,
    surface_tension: 0.055,
    fin_height: 0.01,
    fin_thickness: 0.002,
    fin_pitch: 0.006,
    inside_diameter: 0.08,
    outside_diameter: 0.1,
    vessel_diameter: 1.0,
    coil_diameter: 0.05,
    agitator_diameter: 0.1,
    rotational_speed: 50.0,
    plate_pitch: 0.05,
  };
}

const ISSUE_CODE_LABELS_RU: Record<string, string> = {
  DT_MIN_VIOLATION: "Нарушение ΔT_min",
  TEMP_CROSSOVER: "Температурное пересечение",
  CROSS_PINCH_MATCH: "Перенос тепла через пинч",
  COLD_UTILITY_ABOVE_PINCH: "Холодная утилита выше пинча",
  HOT_UTILITY_BELOW_PINCH: "Горячая утилита ниже пинча",
  UTILITY_PINCH_CROSS: "Перенос через утилитный пинч",
  TEMP_OUT_OF_RANGE: "Выход за диапазон температур",
  OVERLAPPING_INTERVALS: "Перекрытие интервалов",
  OVER_ASSIGNED_DUTY: "Превышение нагрузки потока",
  WRONG_STREAM_KIND: "Неверный тип потока",
  INDETERMINATE_SPEC: "Неопределённая спецификация",
  FT_INFEASIBLE: "Недостаточно корпусов 1–2",
  CROSS_INTEGRITY_AREA: "Разные зоны целостности",
};

/** Maps internal Rust diagnostic codes to human-readable Russian labels. */
export function formatIssueCode(code: string): string {
  return ISSUE_CODE_LABELS_RU[code] ?? code;
}

/* ==================== AI ASSISTANT (`crates/hint-ai`) ==================== */

export type AiProviderKind =
  | "Gemini"
  | "OpenAi"
  | "OpenRouter"
  | "DeepSeek"
  | "Ollama"
  | "CustomOpenAi";

export interface ProviderPresetInfo {
  kind: AiProviderKind;
  label_ru: string;
  default_base_url: string;
  default_model: string;
  requires_api_key: boolean;
  supports_vision: boolean;
  preset_models: string[];
  free_tier_hint_ru: string;
  key_url: string;
}

export interface McpSetupInfo {
  binary_path: string;
  binary_exists: boolean;
  gemini_cli_json: string;
  claude_desktop_json: string;
  cursor_antigravity_json: string;
}

export interface AiConfig {
  provider: AiProviderKind;
  api_key: string;
  model: string;
  base_url: string | null;
  temperature: number | null;
  max_tool_steps: number;
  auto_apply: boolean;
}

export interface ChatAttachment {
  mime_type: string;
  base64_data: string;
  filename?: string | null;
}

export interface ChatMessage {
  role: "user" | "assistant";
  text: string;
  attachments: ChatAttachment[];
}

export interface ToolCallTrace {
  tool_name: string;
  label_ru: string;
  is_mutating: boolean;
  summary: string;
  success: boolean;
}

export interface KpiSnapshot {
  num_streams: number;
  num_utilities: number;
  num_exchangers: number;
  num_splits: number;
  dt_min: number;
  t_pinch_hot: number | null;
  t_pinch_cold: number | null;
  q_hot_min: number;
  q_cold_min: number;
  total_hot_utility: number;
  total_cold_utility: number;
  total_recuperated: number;
  total_area: number;
  total_capex: number;
  total_opex: number;
  total_annual_cost: number;
  total_pinch_penalty: number;
  error_count: number;
  warning_count: number;
  all_streams_complete: boolean;
}

export interface ProposedAction {
  kind: string;
  description_ru: string;
}

export interface ProposedChangeSet {
  document: WorkspaceDocument;
  actions: ProposedAction[];
  before: KpiSnapshot;
  after: KpiSnapshot;
}

export interface AiTurnRequest {
  config: AiConfig;
  document: WorkspaceDocument;
  history: ChatMessage[];
  user_message: string;
  attachments: ChatAttachment[];
}

export interface AiTurnResponse {
  reply: string;
  tool_traces: ToolCallTrace[];
  proposal: ProposedChangeSet | null;
  provider_label: string;
  model_used: string;
  total_tokens: number | null;
}

export interface AiConnectionCheck {
  ok: boolean;
  message: string;
  available_models: string[];
}

export interface GridFormatSettings {
  fontSize: number;
  rowStep: number;
  branchGap: number;
  showInlineTemps: boolean;
  showDutyBadges: boolean;
  showPinchBand: boolean;
  showStreamCp: boolean;
  showRemainingDuty: boolean;
}

export const DEFAULT_GRID_FORMAT: GridFormatSettings = {
  fontSize: 10,
  rowStep: 54,
  branchGap: 22,
  showInlineTemps: true,
  showDutyBadges: true,
  showPinchBand: true,
  showStreamCp: true,
  showRemainingDuty: true,
};
