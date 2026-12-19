//! Full binary reader AND writer for legacy HINT 2.2 `.int` v22 project files (MFC `CArchive`).
//!
//! 100% verified against Ghidra 12.2 decompilation of `Hint/IntEn.exe` (`FUN_0044da30` + all 7 sub-serializers):
//! 0+1. `CIntEnDoc` (12 B) + `CProyectoCascada` (200 B) = 212-byte header (`0x0000..0x00D3`)
//! 2.   `n_streams × CCorriente::Serialize` (`FUN_004378c0`)
//! 3.   `n_exchangers × CCambiador::Serialize` (`FUN_00420be0`, 328 B in v22)
//! 4.   `n_splits × CCorrienteBifurcada::Serialize` (`FUN_0043c680` + `CNodo` `FUN_0044adf0` + `CArista` `FUN_0042f5a0`)
//! 5.   `LOGFONT` (`FUN_0045e1f0`, 34 B for `"Arial"`)
//! 6.   `n_utilities × CServicios::Serialize` (`FUN_004c7cb0`)
//! 7.   `n_zones × CAreaIntegridad::Serialize` (`FUN_004156f0`)
//! 8.   `n_scenarios × CEscenario::Serialize` (`FUN_004c3bd0`, v > 21)

use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::Path;

use crate::cost_catalog::{CostCorrelationSpec, CEPCI_1999_BASE};
use crate::cp1251::{decode_cp1251, encode_cp1251};
use crate::document::{AnalysisSettings, WorkspaceDocument};
use crate::hen::{
    ExchangerSide, ExchangerSpecMode, HeatExchanger, ParametricExchangerSpec, StreamSplit,
    TempEndpointSpec, Utility, UtilityKind,
};
use crate::model::{
    CostCorrelation, IntegrityArea, PhysicalProperties, Project, ProjectEconomics, Rect, Stream,
    StreamKind, TempEnthalpyPoint, TemperatureScale,
};
use crate::targeting::{CostModel, UtilitySpec};

const TRUE_HEADER_SIZE: usize = 212;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntParseError {
    Io(String),
    UnexpectedEof {
        offset: usize,
        needed: usize,
        total: usize,
    },
    UnsupportedVersion(u32),
}

impl fmt::Display for IntParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(msg) => write!(f, "Ошибка чтения файла: {msg}"),
            Self::UnexpectedEof {
                offset,
                needed,
                total,
            } => write!(
                f,
                "Неожиданный конец файла .int по смещению 0x{offset:X}: требуется {needed} байт, всего {total}"
            ),
            Self::UnsupportedVersion(v) => write!(f, "Неподдерживаемая версия файла HINT .int: {v}"),
        }
    }
}

impl std::error::Error for IntParseError {}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], IntParseError> {
        if self.pos + n > self.data.len() {
            return Err(IntParseError::UnexpectedEof {
                offset: self.pos,
                needed: n,
                total: self.data.len(),
            });
        }
        let slice = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, IntParseError> {
        Ok(self.read_bytes(1)?[0])
    }

    fn read_u16(&mut self) -> Result<u16, IntParseError> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn read_u32(&mut self) -> Result<u32, IntParseError> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_i32(&mut self) -> Result<i32, IntParseError> {
        let b = self.read_bytes(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_f64(&mut self) -> Result<f64, IntParseError> {
        let b = self.read_bytes(8)?;
        Ok(f64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_rect(&mut self) -> Result<Rect, IntParseError> {
        Ok(Rect {
            left: self.read_i32()?,
            top: self.read_i32()?,
            right: self.read_i32()?,
            bottom: self.read_i32()?,
        })
    }

    /// Reads an MFC `CArchive` ANSI `CString` (1-byte length, or `0xFF` + `u16`).
    fn read_mfc_cstring(&mut self) -> Result<String, IntParseError> {
        let len_byte = self.read_u8()?;
        let len = if len_byte < 0xFF {
            len_byte as usize
        } else {
            self.read_u16()? as usize
        };
        let raw = self.read_bytes(len)?;
        Ok(decode_cp1251(raw))
    }
}

struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    fn new() -> Self {
        Self {
            buf: Vec::with_capacity(4096),
        }
    }

    fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    fn write_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn write_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn write_i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn write_f64(&mut self, v: f64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn write_rect(&mut self, r: Rect) {
        self.write_i32(r.left);
        self.write_i32(r.top);
        self.write_i32(r.right);
        self.write_i32(r.bottom);
    }

    fn write_mfc_cstring(&mut self, s: &str) {
        let bytes = encode_cp1251(s);
        if bytes.len() < 0xFF {
            self.write_u8(bytes.len() as u8);
        } else {
            self.write_u8(0xFF);
            self.write_u16(bytes.len().min(u16::MAX as usize) as u16);
        }
        let max_len = bytes.len().min(u16::MAX as usize);
        self.buf.extend_from_slice(&bytes[..max_len]);
    }
}

fn sanitize_positive(v: f64, fallback: f64) -> f64 {
    if v.is_finite() && v > 0.0 && v < 1e9 {
        v
    } else {
        fallback
    }
}

/// Raw decoded `CCorriente` record (exact `FUN_004378c0`).
#[derive(Debug, Clone)]
struct RawCorriente {
    stream: Stream,
    split_idx: i32,
}

/// Raw decoded `CCambiador` record (exact `FUN_00420be0`, 328 bytes in v22).
#[derive(Debug, Clone)]
struct RawCambiador {
    duty: f64,
    hot_id: i32,
    cold_id: i32,
    t_hot_in: f64,
    t_cold_in: f64,
    t_hot_out: f64,
    t_cold_out: f64,
    spec_q: f64,
    spec_val_hin: f64,
    spec_val_cin: f64,
    spec_val_hout: f64,
    spec_val_cout: f64,
    spec_hin: i32,
    spec_cin: i32,
    spec_hout: i32,
    spec_cout: i32,
    spec_mode: i32,
    is_calculated: bool,
    cost_spec: CostCorrelationSpec,
    cost_corr: CostCorrelation,
    stored_cost: f64,
    stored_area: f64,
}

/// Raw decoded `CNodo` inside `CCorrienteBifurcada` (`FUN_0044adf0`).
#[derive(Debug, Clone)]
struct RawSplitNode {
    upstream_id: i32,
    branch1_id: i32,
    branch2_id: i32,
    downstream_id: i32,
    _node_stream: RawCorriente,
}

/// Raw decoded `CCorrienteBifurcada` (`FUN_0043c680`).
#[derive(Debug, Clone)]
struct RawSplit {
    stream_ids: Vec<i32>,
    nodes: Vec<RawSplitNode>,
    original_stream: RawCorriente,
}

/// Decodes a single `CCorriente` record per `FUN_004378c0`.
fn read_corriente(r: &mut Reader<'_>, version: u32, id: usize) -> Result<RawCorriente, IntParseError> {
    let _mcp = r.read_f64()?;
    let _stream_type = r.read_i32()?; // 0 = Hot, 1 = Cold
    let is_phase_change = r.read_i32()? != 0;
    let diagram_rect = r.read_rect()?;

    let n_hx = r.read_i32()?.max(0) as usize;
    for _ in 0..n_hx {
        let _hx_idx = r.read_i32()?;
    }

    let h = r.read_f64()?;
    let cost = CostCorrelation {
        a: r.read_f64()?,
        b: r.read_f64()?,
        c: r.read_f64()?,
    };
    let name = r.read_mfc_cstring()?;

    let _status1 = r.read_i32()?;
    let split_idx = r.read_i32()?; // -1 if unsplit, >= 0 if belongs to CCorrienteBifurcada[split_idx]
    let htc_corr_raw = r.read_i32()?;
    let htc_correlation_id = if (0..10).contains(&htc_corr_raw) {
        Some(htc_corr_raw as usize)
    } else {
        None
    };

    let mut prop_vals = [0.0_f64; 20];
    for slot in &mut prop_vals {
        *slot = r.read_f64()?;
    }
    let physical_props = if prop_vals[0].is_finite() && prop_vals[0] > 0.0 {
        PhysicalProperties::from_int_array(prop_vals)
    } else {
        PhysicalProperties::default()
    };

    let _comment = r.read_mfc_cstring()?;
    let _g0 = r.read_i32()?;
    let _g1 = r.read_i32()?;
    let _g2 = r.read_i32()?;
    let _g3 = r.read_i32()?;

    let n_pts = r.read_i32()?.max(0) as usize;
    let mut points = Vec::with_capacity(n_pts.max(2));
    for _ in 0..n_pts {
        let temperature = r.read_f64()?;
        let enthalpy = r.read_f64()?;
        points.push(TempEnthalpyPoint {
            temperature,
            enthalpy,
        });
    }

    let _status2 = r.read_i32()?;
    let zone_raw = r.read_i32()?;
    let integrity_area_id = if zone_raw >= 0 {
        Some(zone_raw as usize + 1)
    } else {
        None
    };

    let cost_spec = if version > 21 {
        let hx_type = r.read_i32()?.clamp(0, 21) as u32;
        let material = r.read_i32()?.clamp(0, 32) as u32;
        let pressure = r.read_i32()?.clamp(0, 5) as u32;
        let cepci = sanitize_positive(r.read_f64()?, CEPCI_1999_BASE);
        Some(CostCorrelationSpec {
            hx_type_index: hx_type,
            material_index: material,
            pressure_index: pressure,
            cepci,
        })
    } else {
        None
    };

    Ok(RawCorriente {
        stream: Stream {
            id,
            name,
            is_phase_change,
            h: sanitize_positive(h, 2.0),
            cost,
            points,
            diagram_rect,
            dt_shift: None,
            fouling_m2k_per_w: 0.0,
            physical_props,
            htc_correlation_id,
            integrity_area_id,
            enthalpy_formula: None,
            cost_spec,
        },
        split_idx,
    })
}

/// Writes a single `CCorriente` record per `FUN_004378c0`.
fn write_corriente(w: &mut Writer, s: &Stream, hx_indices: &[i32], split_idx: i32) {
    let mcp = s.mcp().unwrap_or(0.0);
    w.write_f64(mcp);
    w.write_i32(if s.kind() == StreamKind::Hot { 0 } else { 1 });
    w.write_i32(if s.is_phase_change { 1 } else { 0 });
    w.write_rect(s.diagram_rect);

    w.write_i32(hx_indices.len() as i32);
    for &idx in hx_indices {
        w.write_i32(idx);
    }

    w.write_f64(s.h);
    w.write_f64(s.cost.a);
    w.write_f64(s.cost.b);
    w.write_f64(s.cost.c);
    w.write_mfc_cstring(&s.name);

    w.write_i32(0); // +0x194 status
    w.write_i32(split_idx); // +0x170 split_idx (-1 if not part of split)
    w.write_i32(s.htc_correlation_id.map(|i| i as i32).unwrap_or(-1)); // +0x18

    let p = s.physical_props;
    for val in [
        p.thermal_conductivity,
        p.viscosity,
        p.density,
        p.liquid_density,
        p.vapour_density,
        p.heat_capacity,
        p.velocity,
        p.tube_diameter,
        p.heat_of_vaporization,
        p.surface_tension,
        p.fin_height,
        p.fin_thickness,
        p.fin_pitch,
        p.inside_diameter,
        p.outside_diameter,
        p.vessel_diameter,
        p.coil_diameter,
        p.agitator_diameter,
        p.rotational_speed,
        p.plate_pitch,
    ] {
        w.write_f64(val);
    }

    w.write_mfc_cstring(""); // +0xdc comment
    w.write_i32(1); // +0xe0
    w.write_i32(1); // +0xe8
    w.write_i32(1); // +0xec
    w.write_i32(0); // +0xe4

    w.write_i32(s.points.len() as i32);
    for pt in &s.points {
        w.write_f64(pt.temperature);
        w.write_f64(pt.enthalpy);
    }

    w.write_i32(0); // +0x194
    w.write_i32(s.integrity_area_id.map(|z| z as i32 - 1).unwrap_or(-1)); // +0x174

    // v22 cost_spec block
    let cs = s.cost_spec.unwrap_or_default();
    w.write_i32(cs.hx_type_index as i32);
    w.write_i32(cs.material_index as i32);
    w.write_i32(cs.pressure_index as i32);
    w.write_f64(cs.cepci);
}

/// Decodes a single `CCambiador` record per `FUN_00420be0` (328 bytes in v22).
fn read_cambiador(r: &mut Reader<'_>, version: u32) -> Result<RawCambiador, IntParseError> {
    let duty = r.read_f64()?;
    let _h_hot_cache = r.read_f64()?;
    let _h_cold_cache = r.read_f64()?;
    let _mcp_hot = r.read_f64()?;
    let _mcp_cold = r.read_f64()?;

    let hot_id = r.read_i32()?;
    let cold_id = r.read_i32()?;

    let t_hot_in = r.read_f64()?;
    let t_cold_in = r.read_f64()?;
    let _t_hot_s = r.read_f64()?;
    let _t_cold_s = r.read_f64()?;
    let t_hot_out = r.read_f64()?;
    let t_cold_out = r.read_f64()?;
    let _t_hot_t = r.read_f64()?;
    let _t_cold_t = r.read_f64()?;

    let _hot_rect = r.read_rect()?;
    let _cold_rect = r.read_rect()?;

    let spec_q = r.read_f64()?;
    let spec_val_hin = r.read_f64()?;
    let spec_val_cin = r.read_f64()?;
    let spec_val_hout = r.read_f64()?;
    let spec_val_cout = r.read_f64()?;

    let _spec_q_flag = r.read_i32()?;
    let spec_hin = r.read_i32()?;
    let spec_cin = r.read_i32()?;
    let spec_hout = r.read_i32()?;
    let spec_cout = r.read_i32()?;
    let spec_mode = r.read_i32()?;

    for _ in 0..6 {
        let _draw_flag = r.read_i32()?;
    }
    let _draw_val = r.read_f64()?;
    let is_calculated = r.read_i32()? != 0;

    let (cost_spec, cost_corr, stored_cost, stored_area) = if version > 21 {
        let hx_type = r.read_i32()?.clamp(0, 21) as u32;
        let material = r.read_i32()?.clamp(0, 32) as u32;
        let pressure = r.read_i32()?.clamp(0, 5) as u32;
        let cepci = sanitize_positive(r.read_f64()?, CEPCI_1999_BASE);
        let _ua = r.read_f64()?;
        let a = r.read_f64()?;
        let b = r.read_f64()?;
        let c = r.read_f64()?;
        let _hh = r.read_f64()?;
        let _hc = r.read_f64()?;
        let cost = r.read_f64()?;
        let area = r.read_f64()?;
        (
            CostCorrelationSpec {
                hx_type_index: hx_type,
                material_index: material,
                pressure_index: pressure,
                cepci,
            },
            CostCorrelation { a, b, c },
            cost,
            area,
        )
    } else {
        (CostCorrelationSpec::default(), CostCorrelation::default(), 0.0, 0.0)
    };

    Ok(RawCambiador {
        duty,
        hot_id,
        cold_id,
        t_hot_in,
        t_cold_in,
        t_hot_out,
        t_cold_out,
        spec_q,
        spec_val_hin,
        spec_val_cin,
        spec_val_hout,
        spec_val_cout,
        spec_hin,
        spec_cin,
        spec_hout,
        spec_cout,
        spec_mode,
        is_calculated,
        cost_spec,
        cost_corr,
        stored_cost,
        stored_area,
    })
}

fn decode_endpoint(code: i32, val: f64, hx_id_by_index: &[usize]) -> TempEndpointSpec {
    match code {
        1 => TempEndpointSpec::StreamBoundary,
        2 => TempEndpointSpec::UserValue(val),
        3 => TempEndpointSpec::Pinch(val.max(0.0).round() as usize),
        4 => {
            let idx = val.max(0.0).round() as usize;
            let target_id = hx_id_by_index.get(idx).copied().unwrap_or(idx + 1);
            TempEndpointSpec::LinkedExchanger(target_id)
        }
        _ => TempEndpointSpec::Calculated,
    }
}

fn encode_endpoint(ep: TempEndpointSpec, hx_index_by_id: &HashMap<usize, usize>) -> (i32, f64) {
    match ep {
        TempEndpointSpec::Calculated => (0, 0.0),
        TempEndpointSpec::StreamBoundary => (1, 0.0),
        TempEndpointSpec::UserValue(v) => (2, v),
        TempEndpointSpec::Pinch(idx) => (3, idx as f64),
        TempEndpointSpec::LinkedExchanger(id) => {
            let idx = hx_index_by_id.get(&id).copied().unwrap_or(0);
            (4, idx as f64)
        }
    }
}

/// Writes a single `CCambiador` record in exact 328-byte v22 layout (`FUN_00420be0`).
#[allow(clippy::too_many_arguments)]
fn write_cambiador(
    w: &mut Writer,
    hx: &HeatExchanger,
    hot_id: i32,
    cold_id: i32,
    h_hot: f64,
    h_cold: f64,
    corr: CostCorrelation,
    area: f64,
    cost: f64,
    hx_index_by_id: &HashMap<usize, usize>,
) {
    let dt_h = (hx.t_hot_in - hx.t_hot_out).abs();
    let dt_c = (hx.t_cold_out - hx.t_cold_in).abs();
    let mcp_h = if dt_h > 1e-6 { hx.duty / dt_h } else { -1.0 };
    let mcp_c = if dt_c > 1e-6 { hx.duty / dt_c } else { -1.0 };

    // 1. 5 x f64
    w.write_f64(hx.duty);
    w.write_f64(-hx.duty);
    w.write_f64(hx.duty);
    w.write_f64(mcp_h);
    w.write_f64(mcp_c);
    // 2. 2 x i32
    w.write_i32(hot_id);
    w.write_i32(cold_id);
    // 3. 8 x f64
    w.write_f64(hx.t_hot_in);
    w.write_f64(hx.t_cold_in);
    w.write_f64(hx.t_hot_in);
    w.write_f64(hx.t_cold_in);
    w.write_f64(hx.t_hot_out);
    w.write_f64(hx.t_cold_out);
    w.write_f64(hx.t_hot_out);
    w.write_f64(hx.t_cold_out);
    // 4. 2 x RECT
    w.write_rect(Rect::default());
    w.write_rect(Rect::default());

    let spec = hx.spec.unwrap_or(ParametricExchangerSpec {
        mode: ExchangerSpecMode::UserEnthalpy,
        user_duty: hx.duty,
        t_hot_in: TempEndpointSpec::UserValue(hx.t_hot_in),
        t_hot_out: TempEndpointSpec::Calculated,
        t_cold_in: TempEndpointSpec::UserValue(hx.t_cold_in),
        t_cold_out: TempEndpointSpec::Calculated,
    });
    let (code_hin, val_hin) = encode_endpoint(spec.t_hot_in, hx_index_by_id);
    let (code_cin, val_cin) = encode_endpoint(spec.t_cold_in, hx_index_by_id);
    let (code_hout, val_hout) = encode_endpoint(spec.t_hot_out, hx_index_by_id);
    let (code_cout, val_cout) = encode_endpoint(spec.t_cold_out, hx_index_by_id);
    let (mode_code, q_flag) = match spec.mode {
        ExchangerSpecMode::UserEnthalpy => (0, 1),
        ExchangerSpecMode::UserTemperatures => (1, 0),
        ExchangerSpecMode::ExhaustCold => (2, 2),
        ExchangerSpecMode::ExhaustHot => (3, 3),
    };

    // 5. 5 x f64
    w.write_f64(spec.user_duty);
    w.write_f64(val_hin);
    w.write_f64(val_cin);
    w.write_f64(val_hout);
    w.write_f64(val_cout);
    // 6. 6 x i32
    w.write_i32(q_flag);
    w.write_i32(code_hin);
    w.write_i32(code_cin);
    w.write_i32(code_hout);
    w.write_i32(code_cout);
    w.write_i32(mode_code);
    // 7. 6 x i32 + f64 + i32 (defaults matching CCambiador ctor 0x00420220)
    w.write_i32(0); // +0xa0
    w.write_i32(1); // +0x9c
    w.write_i32(0); // +0x98
    w.write_i32(1); // +0x94
    w.write_i32(0); // +0xb0
    w.write_i32(1); // +0x90
    w.write_f64(6.5); // +0xa8 (0x401a0000_00000000)
    w.write_i32(if hx.is_solved { 1 } else { 0 }); // +0xa4
    // 8. v22 block: 3 x i32 + 9 x f64
    let cs = hx.cost_spec.unwrap_or_default();
    let u_val = 1.0 / (1.0 / h_hot.max(1e-6) + 1.0 / h_cold.max(1e-6));
    let ua = if area > 0.0 { u_val * area } else { 0.0 };
    w.write_i32(cs.hx_type_index as i32);
    w.write_i32(cs.material_index as i32);
    w.write_i32(cs.pressure_index as i32);
    w.write_f64(cs.cepci);
    w.write_f64(ua);
    w.write_f64(corr.a);
    w.write_f64(corr.b);
    w.write_f64(corr.c);
    w.write_f64(h_hot);
    w.write_f64(h_cold);
    w.write_f64(cost);
    w.write_f64(area);
}

fn read_split(r: &mut Reader<'_>, version: u32) -> Result<RawSplit, IntParseError> {
    let _initialized = r.read_i32()?;
    let _max_branches = r.read_i32()?;
    let _rect = r.read_rect()?;
    let n_ids = r.read_i32()?.max(0) as usize;
    let mut stream_ids = Vec::with_capacity(n_ids);
    for _ in 0..n_ids {
        stream_ids.push(r.read_i32()?);
    }
    let n_nodes = r.read_i32()?.max(0) as usize;
    let n_edges = r.read_i32()?.max(0) as usize;

    let mut nodes = Vec::with_capacity(n_nodes);
    for idx in 0..n_nodes {
        let upstream_id = r.read_i32()?;
        let branch1_id = r.read_i32()?;
        let branch2_id = r.read_i32()?;
        let downstream_id = r.read_i32()?;
        let node_stream = read_corriente(r, version, idx + 1)?;
        nodes.push(RawSplitNode {
            upstream_id,
            branch1_id,
            branch2_id,
            downstream_id,
            _node_stream: node_stream,
        });
    }
    for _ in 0..n_edges {
        let _from = r.read_i32()?;
        let _to = r.read_i32()?;
        let _etype = r.read_i32()?;
    }
    let original_stream = read_corriente(r, version, 0)?;
    Ok(RawSplit {
        stream_ids,
        nodes,
        original_stream,
    })
}

fn read_logfont(r: &mut Reader<'_>) -> Result<String, IntParseError> {
    for _ in 0..5 {
        let _ = r.read_i32()?;
    }
    let _flags = r.read_bytes(8)?;
    let font = r.read_mfc_cstring()?;
    Ok(if font.is_empty() {
        "Arial".to_string()
    } else {
        font
    })
}

fn write_logfont(w: &mut Writer, font_name: &str) {
    // Standard 34-byte HINT 2.2 LOGFONT block for "Arial"
    w.write_i32(-12); // lfHeight
    w.write_i32(0); // lfWidth
    w.write_i32(0); // lfEscapement
    w.write_i32(0); // lfOrientation
    w.write_i32(400); // lfWeight (FW_NORMAL)
    for b in [0u8, 0, 0, 204, 3, 2, 1, 34] {
        w.write_u8(b);
    }
    w.write_mfc_cstring(if font_name.is_empty() { "Arial" } else { font_name });
}

fn read_utility(r: &mut Reader<'_>, version: u32, id: usize) -> Result<Utility, IntParseError> {
    let raw = read_corriente(r, version, id)?;
    let cost_per_kw_yr = r.read_f64()?;
    let _max_duty = r.read_f64()?;
    let _assigned_duty = r.read_f64()?;

    let s = raw.stream;
    let kind = if s.kind() == StreamKind::Hot {
        UtilityKind::Hot
    } else {
        UtilityKind::Cold
    };
    let t_supply = s.t_supply();
    let t_target = s.t_target();
    let name = if s.name.is_empty() {
        format!("Utility {id}")
    } else {
        s.name
    };
    Ok(Utility {
        id,
        name,
        kind,
        t_supply,
        t_target,
        h: s.h,
        unit_cost: cost_per_kw_yr.max(0.0),
        cost: s.cost,
    })
}

fn write_utility(w: &mut Writer, u: &Utility, hx_indices: &[i32]) {
    let dh = if u.kind == UtilityKind::Hot { -100.0 } else { 100.0 };
    let mut s = Stream::linear(u.id, u.name.clone(), u.t_supply, u.t_target, dh);
    s.h = u.h;
    s.cost = u.cost;
    write_corriente(w, &s, hx_indices, -1);
    w.write_f64(u.unit_cost);
    w.write_f64(0.0); // max_duty
    w.write_f64(0.0); // assigned_duty
}

fn read_zone(r: &mut Reader<'_>, id: usize) -> Result<(IntegrityArea, bool), IntParseError> {
    let color_or_id = r.read_i32()?;
    let name = r.read_mfc_cstring()?;
    let active = r.read_i32()? != 0;
    let n_streams = r.read_i32()?.max(0) as usize;
    let mut stream_ids = Vec::with_capacity(n_streams);
    for _ in 0..n_streams {
        let raw_sid = r.read_i32()?;
        if (0..1000).contains(&raw_sid) {
            stream_ids.push(raw_sid as usize + 1);
        }
    }
    let palette = ["#2563EB", "#DC2626", "#059669", "#D97706", "#7C3AED", "#0891B2"];
    let color = if color_or_id > 0 && color_or_id <= 0x00FFFFFF {
        let red = color_or_id & 0xFF;
        let green = (color_or_id >> 8) & 0xFF;
        let blue = (color_or_id >> 16) & 0xFF;
        format!("#{red:02X}{green:02X}{blue:02X}")
    } else {
        palette[(id - 1) % palette.len()].to_string()
    };
    Ok((
        IntegrityArea {
            id,
            name: if name.is_empty() {
                format!("Зона {id}")
            } else {
                name
            },
            color,
            stream_ids,
        },
        active,
    ))
}

fn write_zone(w: &mut Writer, area: &IntegrityArea, active: bool) {
    let colorref = parse_hex_to_colorref(&area.color).unwrap_or(0x00EB6325);
    w.write_i32(colorref);
    w.write_mfc_cstring(&area.name);
    w.write_i32(if active { 1 } else { 0 });
    w.write_i32(area.stream_ids.len() as i32);
    for &sid in &area.stream_ids {
        w.write_i32(sid.saturating_sub(1) as i32);
    }
}

fn parse_hex_to_colorref(hex: &str) -> Option<i32> {
    let h = hex.trim().strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let r = i32::from_str_radix(&h[0..2], 16).ok()?;
    let g = i32::from_str_radix(&h[2..4], 16).ok()?;
    let b = i32::from_str_radix(&h[4..6], 16).ok()?;
    Some((b << 16) | (g << 8) | r)
}

fn skip_scenario(r: &mut Reader<'_>) -> Result<(), IntParseError> {
    let _name = r.read_mfc_cstring()?;
    let _mode = r.read_i32()?;
    let _min_v = r.read_f64()?;
    let _max_v = r.read_f64()?;
    let _n_steps = r.read_i32()?;
    let n_table = r.read_i32()?.max(0) as usize;
    for _ in 0..n_table {
        let _ = r.read_f64()?;
    }
    let _var_stream = r.read_i32()?;
    let _var_prop = r.read_i32()?;
    let n_out_ids = r.read_i32()?.max(0) as usize;
    for _ in 0..n_out_ids {
        let _ = r.read_i32()?;
    }
    let n_out_props = r.read_i32()?.max(0) as usize;
    for _ in 0..n_out_props {
        let _ = r.read_i32()?;
    }
    Ok(())
}

/// Full parsed contents of all 8 sections of a HINT 2.2 `.int` v22 file.
#[derive(Debug, Clone)]
pub struct ParsedIntFile {
    pub project: Project,
    pub utilities: Vec<Utility>,
    pub splits: Vec<StreamSplit>,
    pub exchangers: Vec<HeatExchanger>,
    pub integrity_areas: Vec<IntegrityArea>,
    pub active_integrity_area_ids: Vec<usize>,
}

/// Parses all 8 sections of a HINT 2.2 `.int` v22 binary stream (`FUN_0044da30`).
pub fn parse_int_full(data: &[u8]) -> Result<ParsedIntFile, IntParseError> {
    if data.len() < TRUE_HEADER_SIZE {
        return Err(IntParseError::UnexpectedEof {
            offset: 0,
            needed: TRUE_HEADER_SIZE,
            total: data.len(),
        });
    }

    let mut r = Reader::new(data);
    let format_version = r.read_u32()?;
    if format_version != 22 {
        return Err(IntParseError::UnsupportedVersion(format_version));
    }
    let _subver = r.read_u32()?;
    let _ui_param = r.read_u32()?;

    let num_streams = r.read_i32()?.max(0) as usize;
    let num_exchangers = r.read_i32()?.max(0) as usize;
    let dt_min = r.read_f64()?;
    let diagram_bounds = r.read_rect()?;

    let default_cost_1 = CostCorrelation {
        a: r.read_f64()?,
        b: r.read_f64()?,
        c: r.read_f64()?,
    };
    let default_cost_2 = CostCorrelation {
        a: r.read_f64()?,
        b: r.read_f64()?,
        c: r.read_f64()?,
    };

    let op_cost_hot = sanitize_positive(r.read_f64()?, 80.0);
    let op_cost_cold = sanitize_positive(r.read_f64()?, 15.0);
    let h_hot_util = sanitize_positive(r.read_f64()?, 2.0);
    let h_cold_util = sanitize_positive(r.read_f64()?, 2.0);
    let t_hot_util_offset = r.read_f64()?;
    let t_cold_util_offset = r.read_f64()?;
    // Exact Ghidra offsets from FUN_0044da30 + FUN_0045a370:
    // 0x8C (+0x5b8) = payback_years, 0x94 = n_splits, 0x98 (+0x5c8) = lang_factor, 0xA0 (+0x5c0) = interest_rate (%)
    let payback_years = sanitize_positive(r.read_f64()?, 5.0);
    let num_splits = r.read_i32()?.max(0) as usize;
    let lang_factor = sanitize_positive(r.read_f64()?, 3.4);
    let interest_pct = r.read_f64()?;
    let interest_rate = if interest_pct.is_finite() && (0.0..=100.0).contains(&interest_pct) {
        interest_pct / 100.0
    } else {
        0.10
    };

    // 7 Grid Diagram display flags (0xA8..0xC3)
    for _ in 0..7 {
        let _flag = r.read_i32()?;
    }
    let num_utilities = r.read_i32()?.max(0) as usize;
    let num_zones = r.read_i32()?.max(0) as usize;
    let num_scenarios = if format_version > 21 {
        r.read_i32()?.max(0) as usize
    } else {
        0
    };
    let _use_multiple_utilities = r.read_i32()?;

    let economics = ProjectEconomics {
        op_cost_hot,
        op_cost_cold,
        h_hot_util,
        h_cold_util,
        t_hot_util_offset: if t_hot_util_offset.is_finite() && t_hot_util_offset.abs() < 500.0 {
            t_hot_util_offset
        } else {
            16.0
        },
        t_cold_util_offset: if t_cold_util_offset.is_finite() && t_cold_util_offset.abs() < 500.0 {
            t_cold_util_offset
        } else {
            -5.0
        },
        interest_rate,
        lang_factor,
        payback_years,
    };

    // Section 2: n_streams × CCorriente
    let mut raw_streams = Vec::with_capacity(num_streams);
    for idx in 0..num_streams {
        raw_streams.push(read_corriente(&mut r, format_version, idx + 1)?);
    }

    // Section 3: n_exchangers × CCambiador
    let mut raw_exchangers = Vec::with_capacity(num_exchangers);
    for _ in 0..num_exchangers {
        raw_exchangers.push(read_cambiador(&mut r, format_version)?);
    }

    // Section 4: n_splits × CCorrienteBifurcada
    let mut raw_splits = Vec::with_capacity(num_splits);
    for _ in 0..num_splits {
        raw_splits.push(read_split(&mut r, format_version)?);
    }

    // Section 5: LOGFONT
    let diagram_font = if r.remaining() >= 29 {
        read_logfont(&mut r).unwrap_or_else(|_| "Arial".to_string())
    } else {
        "Arial".to_string()
    };

    // Section 6: n_utilities × CServicios
    let mut utilities = Vec::with_capacity(num_utilities);
    for idx in 0..num_utilities {
        utilities.push(read_utility(&mut r, format_version, idx + 1)?);
    }

    // Section 7: n_zones × CAreaIntegridad
    let mut integrity_areas = Vec::with_capacity(num_zones);
    let mut active_integrity_area_ids = Vec::new();
    for idx in 0..num_zones {
        let (area, active) = read_zone(&mut r, idx + 1)?;
        if active {
            active_integrity_area_ids.push(area.id);
        }
        integrity_areas.push(area);
    }

    // Section 8: n_scenarios × CEscenario (v > 21)
    if format_version > 21 {
        for _ in 0..num_scenarios {
            skip_scenario(&mut r)?;
        }
    }

    let trailing_bytes_len = r.remaining();

    // Reconstruct logical Hitori streams & ranged splits from CCorriente + CCorrienteBifurcada
    let mut streams: Vec<Stream> = Vec::new();
    let mut splits: Vec<StreamSplit> = Vec::new();
    // Map raw 0-based CCorriente index -> (logical stream_id, branch Option<usize>)
    let mut raw_idx_to_side: HashMap<usize, (usize, Option<usize>)> = HashMap::new();

    if raw_splits.is_empty() {
        for (idx, rs) in raw_streams.into_iter().enumerate() {
            raw_idx_to_side.insert(idx, (rs.stream.id, None));
            streams.push(rs.stream);
        }
    } else {
        // First collect unsplit streams (`split_idx < 0`)
        let mut next_id = 1usize;
        for (idx, rs) in raw_streams.iter().enumerate() {
            if rs.split_idx < 0 {
                let mut s = rs.stream.clone();
                s.id = next_id;
                raw_idx_to_side.insert(idx, (next_id, None));
                streams.push(s);
                next_id += 1;
            }
        }
        // Reconstruct each split's original parent stream and map sub-streams to branches
        for sp in &raw_splits {
            let mut parent = sp.original_stream.stream.clone();
            parent.id = next_id;
            let parent_id = next_id;
            next_id += 1;

            // Collect leaf branch raw indices from node DAG
            let mut branch_raw_ids: Vec<usize> = Vec::new();
            let mut main_raw_ids: Vec<usize> = Vec::new();
            for node in &sp.nodes {
                if node.upstream_id >= 0 {
                    main_raw_ids.push(node.upstream_id as usize);
                }
                if node.downstream_id >= 0 {
                    main_raw_ids.push(node.downstream_id as usize);
                }
                if node.branch1_id >= 0 {
                    branch_raw_ids.push(node.branch1_id as usize);
                }
                if node.branch2_id >= 0 {
                    branch_raw_ids.push(node.branch2_id as usize);
                }
            }
            for &mid in &main_raw_ids {
                raw_idx_to_side.insert(mid, (parent_id, None));
            }
            for &sid in &sp.stream_ids {
                if sid >= 0 && !raw_idx_to_side.contains_key(&(sid as usize)) {
                    raw_idx_to_side.insert(sid as usize, (parent_id, None));
                }
            }

            if branch_raw_ids.len() >= 2 {
                let parent_cp = parent.mcp();
                let mut fracs = Vec::with_capacity(branch_raw_ids.len());
                let mut t_tos = Vec::with_capacity(branch_raw_ids.len());
                let mut t_from_opt: Option<f64> = None;

                for (bi, &raw_b) in branch_raw_ids.iter().enumerate() {
                    raw_idx_to_side.insert(raw_b, (parent_id, Some(bi)));
                    if let Some(sub) = raw_streams.get(raw_b) {
                        if t_from_opt.is_none() {
                            t_from_opt = Some(sub.stream.t_supply());
                        }
                        t_tos.push(sub.stream.t_target());
                        let f = if parent.is_phase_change {
                            if parent.duty() > 1e-6 {
                                sub.stream.duty() / parent.duty()
                            } else {
                                1.0 / branch_raw_ids.len() as f64
                            }
                        } else if let (Some(pcp), Some(scp)) = (parent_cp, sub.stream.mcp()) {
                            (scp / pcp).clamp(0.01, 0.99)
                        } else {
                            1.0 / branch_raw_ids.len() as f64
                        };
                        fracs.push(f);
                    }
                }
                let f_sum: f64 = fracs.iter().sum();
                if f_sum > 1e-6 && fracs.len() >= 2 {
                    for f in &mut fracs {
                        *f /= f_sum;
                    }
                    let rebuilt = if parent.is_phase_change {
                        StreamSplit::isothermal(&parent, fracs).ok()
                    } else {
                        let tf = t_from_opt.unwrap_or_else(|| parent.t_supply());
                        StreamSplit::ranged(&parent, fracs.clone(), tf, t_tos)
                            .ok()
                            .or_else(|| StreamSplit::new(parent_id, fracs).ok())
                    };
                    if let Some(built) = rebuilt {
                        splits.push(built);
                    }
                }
            }

            streams.push(parent);
        }
    }

    // Build default utilities if file didn't define named CServicios (or if an HX references -1 abstract utility)
    let has_abstract_hot_util = raw_exchangers.iter().any(|hx| hx.hot_id == -1);
    let has_abstract_cold_util = raw_exchangers.iter().any(|hx| hx.cold_id == -1);
    let mut default_hot_util_id: Option<usize> = utilities
        .iter()
        .find(|u| u.kind == UtilityKind::Hot)
        .map(|u| u.id);
    let mut default_cold_util_id: Option<usize> = utilities
        .iter()
        .find(|u| u.kind == UtilityKind::Cold)
        .map(|u| u.id);

    if utilities.is_empty() || (has_abstract_hot_util && default_hot_util_id.is_none()) || (has_abstract_cold_util && default_cold_util_id.is_none()) {
        let max_t = streams
            .iter()
            .map(|s| s.t_supply().max(s.t_target()))
            .fold(100.0_f64, f64::max);
        let min_t = streams
            .iter()
            .map(|s| s.t_supply().min(s.t_target()))
            .fold(25.0_f64, f64::min);
        let hu_t = (max_t + economics.t_hot_util_offset.max(dt_min + 5.0)).ceil();
        let cu_in = (min_t - dt_min - 10.0).min(20.0).floor();
        let cu_out = (cu_in + 10.0).min(min_t - dt_min.min(5.0)).max(cu_in);

        if default_hot_util_id.is_none() {
            let uid = utilities.iter().map(|u| u.id).max().unwrap_or(0) + 1;
            let mut hu = Utility::hot(
                uid,
                "Горячая утилита (Пар ВД)",
                hu_t,
                hu_t,
                economics.h_hot_util,
                economics.op_cost_hot,
            );
            hu.cost = default_cost_1;
            utilities.push(hu);
            default_hot_util_id = Some(uid);
        }
        if default_cold_util_id.is_none() {
            let uid = utilities.iter().map(|u| u.id).max().unwrap_or(0) + 1;
            let mut cu = Utility::cold(
                uid,
                "Холодная утилита (Вода охл.)",
                cu_in,
                cu_out,
                economics.h_cold_util,
                economics.op_cost_cold,
            );
            cu.cost = default_cost_2;
            utilities.push(cu);
            default_cold_util_id = Some(uid);
        }
    }

    // Convert raw exchangers into parametric HeatExchangers
    let hx_id_by_index: Vec<usize> = (1..=raw_exchangers.len()).collect();
    let mut exchangers = Vec::with_capacity(raw_exchangers.len());
    for (idx, rx) in raw_exchangers.into_iter().enumerate() {
        let hot_side = if rx.hot_id >= 1000 {
            ExchangerSide::Utility {
                utility_id: (rx.hot_id - 1000) as usize + 1,
            }
        } else if rx.hot_id < 0 {
            ExchangerSide::Utility {
                utility_id: default_hot_util_id.unwrap_or(1),
            }
        } else if let Some(&(sid, br)) = raw_idx_to_side.get(&(rx.hot_id as usize)) {
            ExchangerSide::ProcessStream {
                stream_id: sid,
                branch: br,
            }
        } else {
            ExchangerSide::ProcessStream {
                stream_id: rx.hot_id as usize + 1,
                branch: None,
            }
        };

        let cold_side = if rx.cold_id >= 1000 {
            ExchangerSide::Utility {
                utility_id: (rx.cold_id - 1000) as usize + 1,
            }
        } else if rx.cold_id < 0 {
            ExchangerSide::Utility {
                utility_id: default_cold_util_id.unwrap_or(2),
            }
        } else if let Some(&(sid, br)) = raw_idx_to_side.get(&(rx.cold_id as usize)) {
            ExchangerSide::ProcessStream {
                stream_id: sid,
                branch: br,
            }
        } else {
            ExchangerSide::ProcessStream {
                stream_id: rx.cold_id as usize + 1,
                branch: None,
            }
        };

        let mode = match rx.spec_mode {
            0 => ExchangerSpecMode::UserEnthalpy,
            1 => ExchangerSpecMode::UserTemperatures,
            2 => ExchangerSpecMode::ExhaustCold,
            3 => ExchangerSpecMode::ExhaustHot,
            _ => ExchangerSpecMode::UserEnthalpy,
        };
        let spec = ParametricExchangerSpec {
            mode,
            user_duty: rx.spec_q.max(0.0),
            t_hot_in: decode_endpoint(rx.spec_hin, rx.spec_val_hin, &hx_id_by_index),
            t_hot_out: decode_endpoint(rx.spec_hout, rx.spec_val_hout, &hx_id_by_index),
            t_cold_in: decode_endpoint(rx.spec_cin, rx.spec_val_cin, &hx_id_by_index),
            t_cold_out: decode_endpoint(rx.spec_cout, rx.spec_val_cout, &hx_id_by_index),
        };
        let prefix = match (hot_side, cold_side) {
            (ExchangerSide::Utility { .. }, _) => "H",
            (_, ExchangerSide::Utility { .. }) => "C",
            _ => "E",
        };
        let id = idx + 1;
        let cost_override = if rx.cost_corr.a.is_finite()
            && rx.cost_corr.b.is_finite()
            && rx.cost_corr.c.is_finite()
            && rx.cost_corr.b > 0.0
        {
            Some(rx.cost_corr)
        } else {
            None
        };
        let _ = (rx.stored_cost, rx.stored_area);

        exchangers.push(HeatExchanger {
            id,
            name: format!("{prefix}{id}"),
            hot: hot_side,
            cold: cold_side,
            duty: rx.duty.max(0.0),
            t_hot_in: rx.t_hot_in,
            t_hot_out: rx.t_hot_out,
            t_cold_in: rx.t_cold_in,
            t_cold_out: rx.t_cold_out,
            shells: 0, // HINT 2.2 uses pure 1-1 countercurrent
            cost_override,
            spec: Some(spec),
            cost_spec: Some(rx.cost_spec),
            is_solved: rx.is_calculated,
            diagram_x: None,
            diagram_x_hot: None,
            diagram_x_cold: None,
        });
    }

    // Auto-detect Kelvin vs Celsius from minimum stream temperature
    let min_temp = streams
        .iter()
        .map(|s| s.t_supply().min(s.t_target()))
        .fold(f64::INFINITY, f64::min);
    let temperature_scale = if min_temp.is_finite() && min_temp > 220.0 {
        TemperatureScale::Kelvin
    } else {
        TemperatureScale::Celsius
    };

    let project = Project {
        format_version,
        dt_min,
        default_cost_1,
        default_cost_2,
        diagram_bounds,
        diagram_font,
        streams,
        trailing_bytes_len,
        economics,
        temperature_scale,
    };

    Ok(ParsedIntFile {
        project,
        utilities,
        splits,
        exchangers,
        integrity_areas,
        active_integrity_area_ids,
    })
}

/// Parses a HINT 2.2 `.int` file directly into a full `WorkspaceDocument`
/// preserving streams, named utilities, splits, parametric exchangers, and Integrity Areas.
pub fn parse_int_workspace(
    title: impl Into<String>,
    data: &[u8],
) -> Result<WorkspaceDocument, IntParseError> {
    let parsed = parse_int_full(data)?;
    let econ = parsed.project.economics;
    let first_hu = parsed.utilities.iter().find(|u| u.kind == UtilityKind::Hot);
    let first_cu = parsed.utilities.iter().find(|u| u.kind == UtilityKind::Cold);

    let cost_model = CostModel {
        exchanger_cost: parsed.project.default_cost_1,
        interest_rate: econ.interest_rate,
        lifetime_years: econ.payback_years,
        lang_factor: econ.lang_factor,
        hot_utility: first_hu.map(|u| UtilitySpec {
            t_supply: u.t_supply,
            t_target: u.t_target,
            h: u.h,
            unit_cost: u.unit_cost,
        }),
        cold_utility: first_cu.map(|u| UtilitySpec {
            t_supply: u.t_supply,
            t_target: u.t_target,
            h: u.h,
            unit_cost: u.unit_cost,
        }),
    };

    Ok(WorkspaceDocument {
        title: title.into(),
        project: parsed.project,
        utilities: parsed.utilities,
        splits: parsed.splits,
        exchangers: parsed.exchangers,
        cost_model,
        integrity_areas: parsed.integrity_areas,
        active_integrity_area_ids: parsed.active_integrity_area_ids,
        settings: AnalysisSettings::default(),
    })
}

/// Loads a HINT 2.2 `.int` file from disk into a full `WorkspaceDocument`.
pub fn load_int_workspace(path: impl AsRef<Path>) -> Result<WorkspaceDocument, IntParseError> {
    let path_ref = path.as_ref();
    let bytes = fs::read(path_ref).map_err(|e| IntParseError::Io(e.to_string()))?;
    let title = path_ref
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("project.int");
    parse_int_workspace(title, &bytes)
}

/// Parses a HINT 2.2 `.int` file from disk into a `Project` (backward-compatible API).
pub fn load_int_file(path: impl AsRef<Path>) -> Result<Project, IntParseError> {
    let bytes = fs::read(path).map_err(|e| IntParseError::Io(e.to_string()))?;
    parse_int_bytes(&bytes)
}

/// Parses a HINT 2.2 `.int` project from raw bytes into a `Project` (backward-compatible API).
pub fn parse_int_bytes(data: &[u8]) -> Result<Project, IntParseError> {
    Ok(parse_int_full(data)?.project)
}

/// Builds a scaled sub-stream `Stream` for one segment of a `CCorrienteBifurcada` split.
fn build_split_substream(parent: &Stream, t_start: f64, t_end: f64, frac: f64, suffix: &str) -> Stream {
    let mut sub = parent.clone();
    sub.name = if parent.name.is_empty() {
        suffix.to_string()
    } else {
        format!("{} ({suffix})", parent.name)
    };
    if parent.is_phase_change {
        sub.points = vec![
            TempEnthalpyPoint {
                temperature: parent.t_supply(),
                enthalpy: 0.0,
            },
            TempEnthalpyPoint {
                temperature: parent.t_target(),
                enthalpy: parent.delta_h() * frac,
            },
        ];
    } else {
        let h0 = parent.enthalpy_at_temp_extrapolated(t_start);
        let h1 = parent.enthalpy_at_temp_extrapolated(t_end);
        sub.points = vec![
            TempEnthalpyPoint {
                temperature: t_start,
                enthalpy: 0.0,
            },
            TempEnthalpyPoint {
                temperature: t_end,
                enthalpy: (h1 - h0) * frac,
            },
        ];
    }
    sub
}

/// Serializes a `WorkspaceDocument` into a complete HINT 2.2 `.int` v22 binary file (all 8 sections).
pub fn write_int_v22(doc: &WorkspaceDocument) -> Vec<u8> {
    // Prepare serialized CCorriente array (expanding split streams into HINT 4-segment sub-streams)
    let mut ser_streams: Vec<(Stream, i32)> = Vec::new(); // (stream, split_idx or -1)
    let mut side_to_raw_idx: HashMap<(usize, Option<usize>), usize> = HashMap::new();

    struct OutSplit {
        original: Stream,
        stream_ids: Vec<i32>,
        nodes: Vec<(i32, i32, i32, i32, Stream)>,
    }
    let mut out_splits: Vec<OutSplit> = Vec::new();

    for s in &doc.project.streams {
        if let Some(sp) = doc.splits.iter().find(|x| x.stream_id == s.id)
            && sp.fractions.len() >= 2
        {
            let split_idx = out_splits.len() as i32;
            let t_from = sp.t_from.unwrap_or_else(|| s.t_supply());
            let t_mix = sp.t_mix.unwrap_or_else(|| sp.compute_t_mix(s));

            // Upstream segment (index even if degenerate, matching HINT 4-segment DAG)
            let up_idx = ser_streams.len();
            let up_stream = build_split_substream(s, s.t_supply(), t_from, 1.0, "Up");
            ser_streams.push((up_stream, split_idx));
            side_to_raw_idx.insert((s.id, None), up_idx);

            let mut branch_raw_ids = Vec::with_capacity(sp.fractions.len());
            for (bi, &frac) in sp.fractions.iter().enumerate() {
                let b_idx = ser_streams.len();
                let t_to = sp
                    .t_to_branches
                    .get(bi)
                    .copied()
                    .unwrap_or_else(|| s.t_target());
                let b_stream =
                    build_split_substream(s, t_from, t_to, frac, &format!("Split {}", bi + 1));
                ser_streams.push((b_stream, split_idx));
                side_to_raw_idx.insert((s.id, Some(bi)), b_idx);
                branch_raw_ids.push(b_idx as i32);
            }

            let down_idx = ser_streams.len();
            let down_stream = build_split_substream(s, t_mix, s.t_target(), 1.0, "Down");
            ser_streams.push((down_stream, split_idx));

            let mut all_ids = vec![up_idx as i32];
            all_ids.extend_from_slice(&branch_raw_ids);
            all_ids.push(down_idx as i32);

            // Build binary tree of CNodo entries supporting 2, 3, or 4 branches
            let mut nodes = Vec::new();
            if branch_raw_ids.len() == 2 {
                nodes.push((
                    up_idx as i32,
                    branch_raw_ids[0],
                    branch_raw_ids[1],
                    down_idx as i32,
                    s.clone(),
                ));
            } else {
                // Root node connects up -> (branch0, nested node -1) -> down; nested nodes chain remaining branches
                for k in 0..(branch_raw_ids.len() - 1) {
                    let is_first = k == 0;
                    let is_last = k == branch_raw_ids.len() - 2;
                    let u_id = if is_first { up_idx as i32 } else { -1 };
                    let b1 = branch_raw_ids[k];
                    let b2 = if is_last {
                        branch_raw_ids[k + 1]
                    } else {
                        -((k + 1) as i32)
                    };
                    let d_id = if is_first { down_idx as i32 } else { -1 };
                    nodes.push((u_id, b1, b2, d_id, s.clone()));
                }
            }

            out_splits.push(OutSplit {
                original: s.clone(),
                stream_ids: all_ids,
                nodes,
            });
        } else {
            let idx = ser_streams.len();
            ser_streams.push((s.clone(), -1));
            side_to_raw_idx.insert((s.id, None), idx);
        }
    }

    // Map utility_id -> 0-based index in CServicios
    let util_idx_by_id: HashMap<usize, usize> = doc
        .utilities
        .iter()
        .enumerate()
        .map(|(i, u)| (u.id, i))
        .collect();

    // Map exchanger_id -> 0-based index
    let hx_idx_by_id: HashMap<usize, usize> = doc
        .exchangers
        .iter()
        .enumerate()
        .map(|(i, hx)| (hx.id, i))
        .collect();

    let map_side = |side: ExchangerSide| -> i32 {
        match side {
            ExchangerSide::ProcessStream { stream_id, branch } => side_to_raw_idx
                .get(&(stream_id, branch))
                .or_else(|| side_to_raw_idx.get(&(stream_id, None)))
                .map(|&idx| idx as i32)
                .unwrap_or(-1),
            ExchangerSide::Utility { utility_id } => util_idx_by_id
                .get(&utility_id)
                .map(|&idx| 1000 + idx as i32)
                .unwrap_or(-1),
        }
    };

    // Collect per-stream & per-utility exchanger index lists
    let mut stream_hx_refs: Vec<Vec<i32>> = vec![Vec::new(); ser_streams.len()];
    let mut util_hx_refs: Vec<Vec<i32>> = vec![Vec::new(); doc.utilities.len()];
    for (hx_i, hx) in doc.exchangers.iter().enumerate() {
        for side_id in [map_side(hx.hot), map_side(hx.cold)] {
            if side_id >= 1000 {
                let ui = (side_id - 1000) as usize;
                if let Some(list) = util_hx_refs.get_mut(ui) {
                    list.push(hx_i as i32);
                }
            } else if side_id >= 0 {
                let si = side_id as usize;
                if let Some(list) = stream_hx_refs.get_mut(si) {
                    list.push(hx_i as i32);
                }
            }
        }
    }

    let hen = doc.to_hen();
    let hen_eval = hen.evaluate(&doc.cost_model);

    let mut w = Writer::new();

    // ---- Section 0+1: 212-byte Header ----
    w.write_u32(22); // version = HINT 2.2
    w.write_u32(1); // subver
    w.write_u32(2); // ui_param
    w.write_i32(ser_streams.len() as i32); // 0x0C n_streams
    w.write_i32(doc.exchangers.len() as i32); // 0x10 n_exchangers
    w.write_f64(doc.project.dt_min); // 0x14 dt_min
    w.write_rect(doc.project.diagram_bounds); // 0x1C CRect

    let c1 = doc.cost_model.exchanger_cost;
    let c2 = doc.project.default_cost_2;
    w.write_f64(c1.a);
    w.write_f64(c1.b);
    w.write_f64(c1.c);
    w.write_f64(c2.a);
    w.write_f64(c2.b);
    w.write_f64(c2.c);

    let econ = doc.project.economics;
    let op_hot = doc
        .cost_model
        .hot_utility
        .map(|u| u.unit_cost)
        .unwrap_or(econ.op_cost_hot);
    let op_cold = doc
        .cost_model
        .cold_utility
        .map(|u| u.unit_cost)
        .unwrap_or(econ.op_cost_cold);
    let h_hot = doc
        .cost_model
        .hot_utility
        .map(|u| u.h)
        .unwrap_or(econ.h_hot_util);
    let h_cold = doc
        .cost_model
        .cold_utility
        .map(|u| u.h)
        .unwrap_or(econ.h_cold_util);

    w.write_f64(op_hot); // 0x5C
    w.write_f64(op_cold); // 0x64
    w.write_f64(h_hot); // 0x6C
    w.write_f64(h_cold); // 0x74
    w.write_f64(econ.t_hot_util_offset); // 0x7C
    w.write_f64(econ.t_cold_util_offset); // 0x84
    w.write_f64(doc.cost_model.lifetime_years); // 0x8C payback_years (+0x5b8)
    w.write_i32(out_splits.len() as i32); // 0x94 n_splits
    w.write_f64(doc.cost_model.lang_factor); // 0x98 lang_factor (+0x5c8)
    w.write_f64(doc.cost_model.interest_rate * 100.0); // 0xA0 interest_rate % (+0x5c0)

    // 7 display flags (0xA8..0xC3)
    for f in [1, 1, 0, 1, 1, 1, 0] {
        w.write_i32(f);
    }
    w.write_i32(doc.utilities.len() as i32); // 0xC4 n_utilities
    w.write_i32(doc.integrity_areas.len() as i32); // 0xC8 n_zones
    w.write_i32(0); // 0xCC n_scenarios
    w.write_i32(if doc.utilities.len() > 2 { 1 } else { 0 }); // 0xD0 use_multiple_utilities
    debug_assert_eq!(w.buf.len(), TRUE_HEADER_SIZE);

    // ---- Section 2: n_streams × CCorriente ----
    for (idx, (s, split_idx)) in ser_streams.iter().enumerate() {
        write_corriente(&mut w, s, &stream_hx_refs[idx], *split_idx);
    }

    // ---- Section 3: n_exchangers × CCambiador ----
    for hx in &doc.exchangers {
        let hot_id = map_side(hx.hot);
        let cold_id = map_side(hx.cold);
        let res = hen_eval.exchangers.iter().find(|r| r.exchanger_id == hx.id);
        let area = res.and_then(|r| r.area).unwrap_or(0.0);
        let cost = res
            .map(|r| r.capital_cost / doc.cost_model.lang_factor.max(1e-6))
            .unwrap_or(0.0);
        let hh = match hx.hot {
            ExchangerSide::ProcessStream { stream_id, .. } => doc
                .project
                .streams
                .iter()
                .find(|s| s.id == stream_id)
                .map(|s| s.h)
                .unwrap_or(2.0),
            ExchangerSide::Utility { utility_id } => doc
                .utilities
                .iter()
                .find(|u| u.id == utility_id)
                .map(|u| u.h)
                .unwrap_or(2.0),
        };
        let hc = match hx.cold {
            ExchangerSide::ProcessStream { stream_id, .. } => doc
                .project
                .streams
                .iter()
                .find(|s| s.id == stream_id)
                .map(|s| s.h)
                .unwrap_or(2.0),
            ExchangerSide::Utility { utility_id } => doc
                .utilities
                .iter()
                .find(|u| u.id == utility_id)
                .map(|u| u.h)
                .unwrap_or(2.0),
        };
        let corr = hx.cost_override.unwrap_or(doc.cost_model.exchanger_cost);
        write_cambiador(
            &mut w,
            hx,
            hot_id,
            cold_id,
            hh,
            hc,
            corr,
            area,
            cost,
            &hx_idx_by_id,
        );
    }

    // ---- Section 4: n_splits × CCorrienteBifurcada ----
    for sp in &out_splits {
        w.write_i32(1); // initialized
        w.write_i32(sp.original.id as i32); // max_branches / tag
        w.write_rect(sp.original.diagram_rect);
        w.write_i32(sp.stream_ids.len() as i32);
        for &sid in &sp.stream_ids {
            w.write_i32(sid);
        }
        w.write_i32(sp.nodes.len() as i32);
        w.write_i32(0); // n_edges
        for (u_id, b1, b2, d_id, node_stream) in &sp.nodes {
            w.write_i32(*u_id);
            w.write_i32(*b1);
            w.write_i32(*b2);
            w.write_i32(*d_id);
            write_corriente(&mut w, node_stream, &[], -1);
        }
        write_corriente(&mut w, &sp.original, &[], -1);
    }

    // ---- Section 5: LOGFONT ----
    write_logfont(&mut w, &doc.project.diagram_font);

    // ---- Section 6: n_utilities × CServicios ----
    for (ui, u) in doc.utilities.iter().enumerate() {
        write_utility(&mut w, u, &util_hx_refs[ui]);
    }

    // ---- Section 7: n_zones × CAreaIntegridad ----
    for area in &doc.integrity_areas {
        let active = doc.active_integrity_area_ids.contains(&area.id);
        write_zone(&mut w, area, active);
    }

    // ---- Section 8: 0 scenarios ----
    w.buf
}

/// Writes a `WorkspaceDocument` to disk in HINT 2.2 `.int` v22 binary format.
pub fn save_int_file(doc: &WorkspaceDocument, path: impl AsRef<Path>) -> Result<(), String> {
    let bytes = write_int_v22(doc);
    fs::write(path, bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_full_8_section_int_v22_with_cyrillic_splits_exchangers_utilities_and_zones() {
        let mut h1 = Stream::linear(1, "Горячий пар №1", 200.0, 60.0, -280.0);
        h1.h = 1.8;
        h1.cost_spec = Some(CostCorrelationSpec {
            hx_type_index: 16,
            material_index: 27,
            pressure_index: 2,
            cepci: 500.0,
        });
        let c1 = Stream::piecewise(
            2,
            "Сироп (нелинейный)",
            vec![
                TempEnthalpyPoint { temperature: 40.0, enthalpy: 0.0 },
                TempEnthalpyPoint { temperature: 100.0, enthalpy: 120.0 },
                TempEnthalpyPoint { temperature: 180.0, enthalpy: 320.0 },
            ],
        );

        let mut project = Project {
            dt_min: 12.5,
            streams: vec![h1.clone(), c1],
            ..Default::default()
        };
        project.economics.lang_factor = 3.15;
        project.economics.payback_years = 6.0;
        project.economics.interest_rate = 0.08;

        let mut doc = WorkspaceDocument::from_project("test_roundtrip", project);
        doc.cost_model.lang_factor = 3.15;
        doc.cost_model.lifetime_years = 6.0;
        doc.cost_model.interest_rate = 0.08;

        // Add ranged split on H1
        let sp = StreamSplit::ranged(&h1, vec![0.4, 0.6], 180.0, vec![100.0, 80.0]).unwrap();
        doc.splits.push(sp);

        // Add 2 parametric exchangers (one linked to the other!)
        let mut hen = doc.to_hen();
        let (e1, _) = hen
            .add_parametric_exchanger(
                "E1",
                ExchangerSide::ProcessStream { stream_id: 1, branch: Some(0) },
                ExchangerSide::ProcessStream { stream_id: 2, branch: None },
                ParametricExchangerSpec {
                    mode: ExchangerSpecMode::UserEnthalpy,
                    user_duty: 50.0,
                    t_hot_in: TempEndpointSpec::StreamBoundary,
                    t_hot_out: TempEndpointSpec::Calculated,
                    t_cold_in: TempEndpointSpec::UserValue(90.0),
                    t_cold_out: TempEndpointSpec::Calculated,
                },
                0,
                &[],
            )
            .unwrap();
        let _ = hen
            .add_parametric_exchanger(
                "E2",
                ExchangerSide::Utility { utility_id: 1 },
                ExchangerSide::ProcessStream { stream_id: 2, branch: None },
                ParametricExchangerSpec {
                    mode: ExchangerSpecMode::ExhaustCold,
                    user_duty: 0.0,
                    t_hot_in: TempEndpointSpec::StreamBoundary,
                    t_hot_out: TempEndpointSpec::StreamBoundary,
                    t_cold_in: TempEndpointSpec::LinkedExchanger(e1),
                    t_cold_out: TempEndpointSpec::StreamBoundary,
                },
                0,
                &[],
            )
            .unwrap();
        doc.sync_from_hen(&hen);

        doc.integrity_areas.push(IntegrityArea {
            id: 1,
            name: "Выпарной цех".to_string(),
            color: "#2563EB".to_string(),
            stream_ids: vec![1, 2],
        });
        doc.active_integrity_area_ids = vec![1];

        let bytes = write_int_v22(&doc);
        let decoded = parse_int_workspace("roundtrip.int", &bytes).unwrap();

        assert_eq!(decoded.project.format_version, 22);
        assert!((decoded.project.dt_min - 12.5).abs() < 1e-9);
        assert!((decoded.cost_model.lang_factor - 3.15).abs() < 1e-9);
        assert!((decoded.cost_model.lifetime_years - 6.0).abs() < 1e-9);
        assert!((decoded.cost_model.interest_rate - 0.08).abs() < 1e-9);

        assert_eq!(decoded.project.streams.len(), 2);
        let dec_h1 = decoded.project.streams.iter().find(|s| s.name == "Горячий пар №1").unwrap();
        assert_eq!(dec_h1.cost_spec.unwrap().material_index, 27);
        let dec_c1 = decoded.project.streams.iter().find(|s| s.name == "Сироп (нелинейный)").unwrap();
        assert_eq!(dec_c1.points.len(), 3);
        assert!((dec_c1.points[2].enthalpy - 320.0).abs() < 1e-9);

        assert_eq!(decoded.splits.len(), 1);
        assert!((decoded.splits[0].fractions[0] - 0.4).abs() < 1e-3);
        assert!((decoded.splits[0].t_from.unwrap() - 180.0).abs() < 1e-6);

        assert_eq!(decoded.exchangers.len(), 2);
        assert!((decoded.exchangers[0].duty - 50.0).abs() < 1e-6);
        assert_eq!(
            decoded.exchangers[1].spec.unwrap().mode,
            ExchangerSpecMode::ExhaustCold
        );
        assert_eq!(
            decoded.exchangers[1].spec.unwrap().t_cold_in,
            TempEndpointSpec::LinkedExchanger(1)
        );

        assert_eq!(decoded.utilities.len(), 2);
        assert_eq!(decoded.integrity_areas.len(), 1);
        assert_eq!(decoded.integrity_areas[0].name, "Выпарной цех");
        assert_eq!(decoded.active_integrity_area_ids, vec![1]);
    }
}
