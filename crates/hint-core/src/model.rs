//! Core domain models for Heat Integration / Pinch Analysis.

use serde::{Deserialize, Serialize};

use crate::cost_catalog::CostCorrelationSpec;

/// 2D rectangle (used for Grid Diagram layout compatibility with legacy HINT).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Display temperature scale used for exergy conversion (`T_K = T_C + 273.15` vs `T_K`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TemperatureScale {
    #[default]
    Celsius,
    Kelvin,
}

impl TemperatureScale {
    /// Converts a project temperature value into absolute Kelvin.
    pub fn to_kelvin(self, t: f64) -> f64 {
        match self {
            Self::Celsius => t + 273.15,
            Self::Kelvin => t,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Celsius => "°C",
            Self::Kelvin => "K",
        }
    }
}

/// Capital cost correlation for a heat exchanger: `Cost = a + b * Area^c`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CostCorrelation {
    pub a: f64,
    pub b: f64,
    pub c: f64,
}

impl Default for CostCorrelation {
    fn default() -> Self {
        Self {
            a: 4600.0,
            b: 920.0,
            c: 0.7,
        }
    }
}

/// All 20 physical & geometric properties stored per stream in HINT 2.2
/// for estimating film heat transfer coefficients (`h`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PhysicalProperties {
    /// Thermal conductivity `k` (W / (m·K)).
    pub thermal_conductivity: f64,
    /// Dynamic viscosity `μ` (kg / (m·s) = Pa·s).
    pub viscosity: f64,
    /// Single-phase density `ρ` (kg / m³).
    pub density: f64,
    /// Liquid density `ρ_L` (kg / m³).
    pub liquid_density: f64,
    /// Vapour density `ρ_V` (kg / m³).
    pub vapour_density: f64,
    /// Specific heat capacity `c_p` (J / (kg·K)).
    pub heat_capacity: f64,
    /// Flow velocity `u` (m / s).
    pub velocity: f64,
    /// Characteristic tube diameter `D` (m).
    pub tube_diameter: f64,
    /// Latent heat of vaporization `H_v` (J / kg).
    pub heat_of_vaporization: f64,
    /// Surface tension `σ` (N / m).
    pub surface_tension: f64,
    /// Fin height `l_F` (m).
    pub fin_height: f64,
    /// Fin thickness `t_F` (m).
    pub fin_thickness: f64,
    /// Fin pitch `p_F` (m).
    pub fin_pitch: f64,
    /// Concentric inner pipe diameter `D_i` (m).
    pub inside_diameter: f64,
    /// Concentric outer pipe diameter `D_o` (m).
    pub outside_diameter: f64,
    /// Jacketed vessel diameter `D_v` (m).
    pub vessel_diameter: f64,
    /// Helical coil diameter `D_c` (m).
    pub coil_diameter: f64,
    /// Agitator / stirrer diameter `L` (m).
    pub agitator_diameter: f64,
    /// Agitator rotational speed `N` (Hz = rev/s).
    pub rotational_speed: f64,
    /// Plate heat exchanger pitch `P_P` (m).
    pub plate_pitch: f64,
}

impl Default for PhysicalProperties {
    /// Exact HINT 2.2 water/geometry defaults verified from binary `.int` files.
    fn default() -> Self {
        Self {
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
        }
    }
}

impl PhysicalProperties {
    /// Constructs from the 20-element `f64` array extracted directly from a HINT `.int` record.
    pub fn from_int_array(vals: [f64; 20]) -> Self {
        Self {
            thermal_conductivity: vals[0],
            viscosity: vals[1],
            density: vals[2],
            liquid_density: vals[3],
            vapour_density: vals[4],
            heat_capacity: vals[5],
            velocity: vals[6],
            tube_diameter: vals[7],
            heat_of_vaporization: vals[8],
            surface_tension: vals[9],
            fin_height: vals[10],
            fin_thickness: vals[11],
            fin_pitch: vals[12],
            inside_diameter: vals[13],
            outside_diameter: vals[14],
            vessel_diameter: vals[15],
            coil_diameter: vals[16],
            agitator_diameter: vals[17],
            rotational_speed: vals[18],
            plate_pitch: vals[19],
        }
    }
}

/// Named group of streams forming a plant section / zone (HINT `Integrity Areas`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegrityArea {
    pub id: usize,
    pub name: String,
    /// Hex color string (e.g. `"#2563EB"`).
    pub color: String,
    pub stream_ids: Vec<usize>,
}

/// Economic & utility header settings extracted from `.int` (or edited by the user).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectEconomics {
    /// Default heating utility operating cost (`$/(kW·yr)`).
    pub op_cost_hot: f64,
    /// Default cooling utility operating cost (`$/(kW·yr)`).
    pub op_cost_cold: f64,
    /// Default heating utility film coefficient (`kW/(m²·K)`).
    pub h_hot_util: f64,
    /// Default cooling utility film coefficient (`kW/(m²·K)`).
    pub h_cold_util: f64,
    /// Default hot utility temperature offset above `T_max` (K).
    pub t_hot_util_offset: f64,
    /// Default cold utility temperature offset relative to `T_min` (K, typically negative).
    pub t_cold_util_offset: f64,
    /// Annual interest rate as fraction (e.g. `0.10` = 10%).
    pub interest_rate: f64,
    /// Installed cost multiplier (Lang Factor, e.g. `3.40` for fluids).
    pub lang_factor: f64,
    /// Payback / plant lifetime in years (e.g. `5.0`).
    pub payback_years: f64,
}

impl Default for ProjectEconomics {
    fn default() -> Self {
        Self {
            op_cost_hot: 80.0,
            op_cost_cold: 15.0,
            h_hot_util: 2.0,
            h_cold_util: 2.0,
            t_hot_util_offset: 16.0,
            t_cold_util_offset: -5.0,
            interest_rate: 0.10,
            lang_factor: 3.4,
            payback_years: 5.0,
        }
    }
}

/// A single `(temperature, enthalpy)` point on a stream's T-H curve.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TempEnthalpyPoint {
    /// Temperature (in project temperature units, typically °C or K).
    pub temperature: f64,
    /// Cumulative enthalpy change (kW). Negative delta-H = hot stream, positive = cold stream.
    pub enthalpy: f64,
}

/// Thermal classification of a process stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamKind {
    /// Releases heat (`ΔH < 0` or `T_supply > T_target`).
    Hot,
    /// Absorbs heat (`ΔH > 0` or `T_supply < T_target`).
    Cold,
}

/// A process stream (linear, isothermal phase-change, or piecewise non-linear).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stream {
    pub id: usize,
    pub name: String,
    pub is_phase_change: bool,
    /// Film heat transfer coefficient `h` (`kW / (m²·K)`).
    pub h: f64,
    pub cost: CostCorrelation,
    pub points: Vec<TempEnthalpyPoint>,
    pub diagram_rect: Rect,
    /// Optional stream-specific `ΔT_min/2` contribution (K) per Smith (2000, p. 197).
    /// When `None`, global `dt_min / 2.0` is used.
    #[serde(default)]
    pub dt_shift: Option<f64>,
    /// Optional fouling thermal resistance `r_f` in SI units (`m²·K/W`, e.g. `0.00035`).
    #[serde(default)]
    pub fouling_m2k_per_w: f64,
    /// Physical and geometric properties for HINT's 10 `Nu/h` correlations.
    #[serde(default)]
    pub physical_props: PhysicalProperties,
    /// Optional selected correlation index (`0..10`) from `thermal::HtcCorrelation`.
    #[serde(default)]
    pub htc_correlation_id: Option<usize>,
    /// Optional Integrity Area assignment.
    #[serde(default)]
    pub integrity_area_id: Option<usize>,
    /// Optional symbolic `H = f(T)` or `T = f(H)` formula used to generate piecewise points.
    #[serde(default)]
    pub enthalpy_formula: Option<String>,
    /// Optional HINT 2.2 cost correlation wizard indices (type, material, pressure, CEPCI).
    #[serde(default)]
    pub cost_spec: Option<CostCorrelationSpec>,
}

impl Stream {
    /// Creates a simple linear (or isothermal phase-change) stream from supply/target T and heat duty `delta_h`.
    /// Convention: `delta_h < 0` for hot streams (cooling/condensing), `delta_h > 0` for cold streams (heating/evaporating).
    pub fn linear(id: usize, name: impl Into<String>, t_supply: f64, t_target: f64, delta_h: f64) -> Self {
        let is_phase_change = (t_supply - t_target).abs() < 1e-9;
        Self {
            id,
            name: name.into(),
            is_phase_change,
            h: 2.0,
            cost: CostCorrelation::default(),
            points: vec![
                TempEnthalpyPoint {
                    temperature: t_supply,
                    enthalpy: 0.0,
                },
                TempEnthalpyPoint {
                    temperature: t_target,
                    enthalpy: delta_h,
                },
            ],
            diagram_rect: Rect::default(),
            dt_shift: None,
            fouling_m2k_per_w: 0.0,
            physical_props: PhysicalProperties::default(),
            htc_correlation_id: None,
            integrity_area_id: None,
            enthalpy_formula: None,
            cost_spec: None,
        }
    }

    /// Creates a piecewise non-linear stream from monotonic `(T, H)` points (`H_0` normalized to `0`).
    pub fn piecewise(id: usize, name: impl Into<String>, mut points: Vec<TempEnthalpyPoint>) -> Self {
        if let Some(first_h) = points.first().map(|p| p.enthalpy)
            && first_h.abs() > 1e-12
        {
            for p in &mut points {
                p.enthalpy -= first_h;
            }
        }
        let is_phase_change = points.len() == 2
            && (points[0].temperature - points[1].temperature).abs() < 1e-9;
        Self {
            id,
            name: name.into(),
            is_phase_change,
            h: 2.0,
            cost: CostCorrelation::default(),
            points,
            diagram_rect: Rect::default(),
            dt_shift: None,
            fouling_m2k_per_w: 0.0,
            physical_props: PhysicalProperties::default(),
            htc_correlation_id: None,
            integrity_area_id: None,
            enthalpy_formula: None,
            cost_spec: None,
        }
    }

    pub fn t_supply(&self) -> f64 {
        self.points.first().map(|p| p.temperature).unwrap_or(0.0)
    }

    pub fn t_target(&self) -> f64 {
        self.points.last().map(|p| p.temperature).unwrap_or(0.0)
    }

    /// Total enthalpy change `H_target - H_supply` (negative for hot, positive for cold).
    pub fn delta_h(&self) -> f64 {
        match (self.points.first(), self.points.last()) {
            (Some(first), Some(last)) => last.enthalpy - first.enthalpy,
            _ => 0.0,
        }
    }

    /// Absolute heat duty `|ΔH|` (kW).
    pub fn duty(&self) -> f64 {
        self.delta_h().abs()
    }

    /// Stream kind inferred from `ΔH` (falling back to temperatures when `ΔH == 0`).
    pub fn kind(&self) -> StreamKind {
        let dh = self.delta_h();
        if dh < 0.0 {
            StreamKind::Hot
        } else if dh > 0.0 {
            StreamKind::Cold
        } else if self.t_supply() >= self.t_target() {
            StreamKind::Hot
        } else {
            StreamKind::Cold
        }
    }

    /// Average heat capacity flowrate `m·cp = |ΔH| / |T_supply - T_target|` (`None` for isothermal streams).
    pub fn mcp(&self) -> Option<f64> {
        let dt = (self.t_supply() - self.t_target()).abs();
        if dt < 1e-9 {
            None
        } else {
            Some(self.duty() / dt)
        }
    }

    /// Effective film heat-transfer coefficient `h_eff` (`kW/(m²·K)`) incorporating stream fouling resistance.
    /// `1 / h_eff = 1 / h + r_f * 1000` (since `h` is in `kW/(m²·K)` and `r_f` is in `m²·K/W`).
    pub fn effective_h(&self) -> f64 {
        let h_clean = if self.h > 1e-9 { self.h } else { 1.0 };
        if self.fouling_m2k_per_w <= 1e-12 {
            h_clean
        } else {
            1.0 / (1.0 / h_clean + self.fouling_m2k_per_w * 1000.0)
        }
    }

    /// Effective half-ΔT shift for this stream (falls back to `global_dt_min / 2.0`).
    pub fn effective_shift(&self, global_dt_min: f64) -> f64 {
        self.dt_shift.unwrap_or(global_dt_min / 2.0)
    }

    /// Evaluates cumulative enthalpy `H(T)` (relative to `T_supply`) by piecewise-linear interpolation.
    pub fn enthalpy_at_temp(&self, t: f64) -> f64 {
        if self.points.len() < 2 {
            return 0.0;
        }
        for pair in self.points.windows(2) {
            let (t0, h0) = (pair[0].temperature, pair[0].enthalpy);
            let (t1, h1) = (pair[1].temperature, pair[1].enthalpy);
            let lo = t0.min(t1);
            let hi = t0.max(t1);
            if t >= lo - 1e-9 && t <= hi + 1e-9 {
                let dt = t1 - t0;
                if dt.abs() < 1e-9 {
                    return h1;
                }
                let frac = ((t - t0) / dt).clamp(0.0, 1.0);
                return h0 + frac * (h1 - h0);
            }
        }
        let first = self.points.first().unwrap();
        let last = self.points.last().unwrap();
        if (t - first.temperature).abs() <= (t - last.temperature).abs() {
            first.enthalpy
        } else {
            last.enthalpy
        }
    }

    /// Evaluates temperature `T(H)` for cumulative enthalpy `h_val` (with same sign as `delta_h`)
    /// by piecewise-linear interpolation.
    pub fn temp_at_enthalpy(&self, h_val: f64) -> f64 {
        if self.points.len() < 2 {
            return self.t_supply();
        }
        for pair in self.points.windows(2) {
            let (t0, h0) = (pair[0].temperature, pair[0].enthalpy);
            let (t1, h1) = (pair[1].temperature, pair[1].enthalpy);
            let lo = h0.min(h1);
            let hi = h0.max(h1);
            if h_val >= lo - 1e-9 && h_val <= hi + 1e-9 {
                let dh = h1 - h0;
                if dh.abs() < 1e-9 {
                    return t1;
                }
                let frac = ((h_val - h0) / dh).clamp(0.0, 1.0);
                return t0 + frac * (t1 - t0);
            }
        }
        let first = self.points.first().unwrap();
        let last = self.points.last().unwrap();
        if (h_val - first.enthalpy).abs() <= (h_val - last.enthalpy).abs() {
            first.temperature
        } else {
            last.temperature
        }
    }

    /// Evaluates cumulative enthalpy `H(T)` with linear extrapolation beyond `[T_supply, T_target]`,
    /// mirroring HINT 2.2 (`FUN_0043a690`) so out-of-range exchanger specs are caught by `Run Status` Rule #4.
    pub fn enthalpy_at_temp_extrapolated(&self, t: f64) -> f64 {
        if self.points.len() < 2 {
            return 0.0;
        }
        for pair in self.points.windows(2) {
            let (t0, h0) = (pair[0].temperature, pair[0].enthalpy);
            let (t1, h1) = (pair[1].temperature, pair[1].enthalpy);
            let lo = t0.min(t1);
            let hi = t0.max(t1);
            if t >= lo - 1e-9 && t <= hi + 1e-9 {
                let dt = t1 - t0;
                if dt.abs() < 1e-9 {
                    return h1;
                }
                let frac = (t - t0) / dt;
                return h0 + frac * (h1 - h0);
            }
        }
        let first = self.points.first().unwrap();
        let last = self.points.last().unwrap();
        let (p0, p1) = if (t - first.temperature).abs() <= (t - last.temperature).abs() {
            (&self.points[0], &self.points[1])
        } else {
            (
                &self.points[self.points.len() - 2],
                &self.points[self.points.len() - 1],
            )
        };
        let dt = p1.temperature - p0.temperature;
        if dt.abs() < 1e-9 {
            p1.enthalpy
        } else {
            p0.enthalpy + (t - p0.temperature) * (p1.enthalpy - p0.enthalpy) / dt
        }
    }

    /// Evaluates temperature `T(H)` with linear extrapolation beyond `[0, ΔH]`,
    /// mirroring HINT 2.2 (`FUN_0043aba0`).
    pub fn temp_at_enthalpy_extrapolated(&self, h_val: f64) -> f64 {
        if self.points.len() < 2 {
            return self.t_supply();
        }
        for pair in self.points.windows(2) {
            let (t0, h0) = (pair[0].temperature, pair[0].enthalpy);
            let (t1, h1) = (pair[1].temperature, pair[1].enthalpy);
            let lo = h0.min(h1);
            let hi = h0.max(h1);
            if h_val >= lo - 1e-9 && h_val <= hi + 1e-9 {
                let dh = h1 - h0;
                if dh.abs() < 1e-9 {
                    return t1;
                }
                let frac = (h_val - h0) / dh;
                return t0 + frac * (t1 - t0);
            }
        }
        let first = self.points.first().unwrap();
        let last = self.points.last().unwrap();
        let (p0, p1) = if (h_val - first.enthalpy).abs() <= (h_val - last.enthalpy).abs() {
            (&self.points[0], &self.points[1])
        } else {
            (
                &self.points[self.points.len() - 2],
                &self.points[self.points.len() - 1],
            )
        };
        let dh = p1.enthalpy - p0.enthalpy;
        if dh.abs() < 1e-9 {
            p1.temperature
        } else {
            p0.temperature + (h_val - p0.enthalpy) * (p1.temperature - p0.temperature) / dh
        }
    }
}

/// Top-level Heat Integration project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub format_version: u32,
    pub dt_min: f64,
    pub default_cost_1: CostCorrelation,
    pub default_cost_2: CostCorrelation,
    pub diagram_bounds: Rect,
    pub diagram_font: String,
    pub streams: Vec<Stream>,
    /// Unparsed trailing bytes (e.g. legacy utility/exchanger blocks to be decoded next).
    pub trailing_bytes_len: usize,
    /// Project economics decoded from the true 212-byte `.int` header (or configured in UI).
    #[serde(default)]
    pub economics: ProjectEconomics,
    /// Temperature scale of stream values (`Celsius` or `Kelvin`, default `Celsius`).
    #[serde(default)]
    pub temperature_scale: TemperatureScale,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            format_version: 22,
            dt_min: 10.0,
            default_cost_1: CostCorrelation::default(),
            default_cost_2: CostCorrelation::default(),
            diagram_bounds: Rect {
                left: 1500,
                top: -1500,
                right: 19500,
                bottom: -12500,
            },
            diagram_font: "Arial".to_string(),
            streams: Vec::new(),
            trailing_bytes_len: 0,
            economics: ProjectEconomics::default(),
            temperature_scale: TemperatureScale::Celsius,
        }
    }
}
