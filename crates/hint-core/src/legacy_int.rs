//! Binary parser for legacy HINT 2.2 `.int` project files (MFC `CArchive`).
//!
//! Verified v0.2 layout:
//! - True header: 212 bytes (`0x0000..0x00D3`), including `dt_min`, default utility cost
//!   correlations, operating costs, `h_util`, interest rate, Lang factor, and payback time.
//! - Stream records: starting at offset 212, each starting with `mcp (f64)` + `is_cold (u32)`
//!   + `is_phase_change (i32)` + `CRect` + `h` + `CostCorrelation` + `CStringA(CP1251)`
//!   + 20 physical properties + piecewise `(T, H)` points.
//! - Diagram `LOGFONT` tail ending with `"Arial"`, plus optional utility/exchanger blocks.

use std::fmt;
use std::fs;
use std::path::Path;

use crate::cp1251::decode_cp1251;
use crate::model::{
    CostCorrelation, PhysicalProperties, Project, ProjectEconomics, Rect, Stream,
    TempEnthalpyPoint, TemperatureScale,
};

const TRUE_HEADER_SIZE: usize = 212;
const POST_NAME_FIXED_TAIL: usize = 253;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntParseError {
    Io(String),
    UnexpectedEof { offset: usize, needed: usize, total: usize },
    UnsupportedVersion(u32),
}

impl fmt::Display for IntParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(msg) => write!(f, "I/O error: {msg}"),
            Self::UnexpectedEof { offset, needed, total } => write!(
                f,
                "Unexpected EOF at 0x{offset:X}: needed {needed} bytes, total {total}"
            ),
            Self::UnsupportedVersion(v) => write!(f, "Unsupported HINT .int version: {v}"),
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

    fn read_f64_at(&self, offset: usize) -> Result<f64, IntParseError> {
        if offset + 8 > self.data.len() {
            return Err(IntParseError::UnexpectedEof {
                offset,
                needed: 8,
                total: self.data.len(),
            });
        }
        let b = &self.data[offset..offset + 8];
        Ok(f64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_i32_at(&self, offset: usize) -> Result<i32, IntParseError> {
        if offset + 4 > self.data.len() {
            return Err(IntParseError::UnexpectedEof {
                offset,
                needed: 4,
                total: self.data.len(),
            });
        }
        let b = &self.data[offset..offset + 4];
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_u32_at(&self, offset: usize) -> Result<u32, IntParseError> {
        if offset + 4 > self.data.len() {
            return Err(IntParseError::UnexpectedEof {
                offset,
                needed: 4,
                total: self.data.len(),
            });
        }
        let b = &self.data[offset..offset + 4];
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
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

fn sanitize_positive(v: f64, fallback: f64) -> f64 {
    if v.is_finite() && v > 0.0 && v < 1e9 {
        v
    } else {
        fallback
    }
}

/// Parses a HINT 2.2 `.int` file from disk.
pub fn load_int_file(path: impl AsRef<Path>) -> Result<Project, IntParseError> {
    let bytes = fs::read(path).map_err(|e| IntParseError::Io(e.to_string()))?;
    parse_int_bytes(&bytes)
}

/// Parses a HINT 2.2 `.int` project from raw bytes using the verified 212-byte header layout.
pub fn parse_int_bytes(data: &[u8]) -> Result<Project, IntParseError> {
    if data.len() < TRUE_HEADER_SIZE {
        return Err(IntParseError::UnexpectedEof {
            offset: 0,
            needed: TRUE_HEADER_SIZE,
            total: data.len(),
        });
    }

    let mut r = Reader::new(data);
    let format_version = r.read_u32_at(0x00)?;
    if format_version != 22 {
        return Err(IntParseError::UnsupportedVersion(format_version));
    }

    let num_streams = r.read_u32_at(0x0C)? as usize;
    let dt_min = r.read_f64_at(0x14)?;
    let diagram_bounds = Rect {
        left: r.read_i32_at(0x1C)?,
        top: r.read_i32_at(0x20)?,
        right: r.read_i32_at(0x24)?,
        bottom: r.read_i32_at(0x28)?,
    };
    let default_cost_1 = CostCorrelation {
        a: r.read_f64_at(0x2C)?,
        b: r.read_f64_at(0x34)?,
        c: r.read_f64_at(0x3C)?,
    };
    let default_cost_2 = CostCorrelation {
        a: r.read_f64_at(0x44)?,
        b: r.read_f64_at(0x4C)?,
        c: r.read_f64_at(0x54)?,
    };

    let op_cost_hot = sanitize_positive(r.read_f64_at(0x5C)?, 80.0);
    let op_cost_cold = sanitize_positive(r.read_f64_at(0x64)?, 15.0);
    let h_hot_util = sanitize_positive(r.read_f64_at(0x6C)?, 2.0);
    let h_cold_util = sanitize_positive(r.read_f64_at(0x74)?, 2.0);
    let t_hot_util_offset = r.read_f64_at(0x7C)?;
    let t_cold_util_offset = r.read_f64_at(0x84)?;
    let interest_pct = r.read_f64_at(0x8C)?;
    let interest_rate = if interest_pct.is_finite() && (0.0..=100.0).contains(&interest_pct) {
        interest_pct / 100.0
    } else {
        0.10
    };
    let lang_factor = sanitize_positive(r.read_f64_at(0x98)?, 3.4);
    let payback_years = sanitize_positive(r.read_f64_at(0xA0)?, 5.0);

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

    r.pos = TRUE_HEADER_SIZE;
    let mut streams = Vec::with_capacity(num_streams);

    for idx in 0..num_streams {
        let _mcp_stored = r.read_f64()?;
        let _is_cold_stored = r.read_u32()?;
        let is_phase_change = r.read_i32()? != 0;
        let diagram_rect = Rect {
            left: r.read_i32()?,
            top: r.read_i32()?,
            right: r.read_i32()?,
            bottom: r.read_i32()?,
        };
        let _reserved = r.read_i32()?;
        let h = r.read_f64()?;
        let cost = CostCorrelation {
            a: r.read_f64()?,
            b: r.read_f64()?,
            c: r.read_f64()?,
        };
        let name = r.read_mfc_cstring()?;

        let after_name = r.pos;
        if after_name + POST_NAME_FIXED_TAIL > data.len() {
            return Err(IntParseError::UnexpectedEof {
                offset: after_name,
                needed: POST_NAME_FIXED_TAIL,
                total: data.len(),
            });
        }

        // 20 physical properties begin at `after_name + 12` (160 bytes).
        let mut prop_vals = [0.0_f64; 20];
        for (i, slot) in prop_vals.iter_mut().enumerate() {
            *slot = r.read_f64_at(after_name + 12 + i * 8)?;
        }
        let physical_props = if prop_vals[0].is_finite() && prop_vals[0] > 0.0 {
            PhysicalProperties::from_int_array(prop_vals)
        } else {
            PhysicalProperties::default()
        };

        // Number of (T, H) points sits at `after_name + 189` (2 for linear/isothermal streams).
        let n_points = r.read_u32_at(after_name + 189)? as usize;
        let points_offset = after_name + 193;
        let mut points = Vec::with_capacity(n_points.max(2));
        for pt_idx in 0..n_points {
            let p_off = points_offset + pt_idx * 16;
            let temperature = r.read_f64_at(p_off)?;
            let enthalpy = r.read_f64_at(p_off + 8)?;
            points.push(TempEnthalpyPoint {
                temperature,
                enthalpy,
            });
        }

        // Extra points beyond 2 extend the stream record by 16 bytes each.
        let extra_point_bytes = n_points.saturating_sub(2) * 16;
        r.pos = after_name + POST_NAME_FIXED_TAIL + extra_point_bytes;

        streams.push(Stream {
            id: idx + 1,
            name,
            is_phase_change,
            h,
            cost,
            points,
            diagram_rect,
            dt_shift: None,
            fouling_m2k_per_w: 0.0,
            physical_props,
            htc_correlation_id: None,
            integrity_area_id: None,
            enthalpy_formula: None,
            cost_spec: None,
        });
    }

    // After the stream array, a 34-byte LOGFONT block (12-byte stream-tail/padding + 16-byte LOGFONT + CString "Arial").
    // Scan cleanly for the diagram font name within the next 40 bytes.
    let mut diagram_font = "Arial".to_string();
    if r.remaining() >= 29 {
        r.pos += 28;
        if let Ok(font_name) = r.read_mfc_cstring()
            && !font_name.is_empty()
        {
            diagram_font = font_name;
        }
    }

    let trailing_bytes_len = r.remaining();

    // Auto-detect likely Kelvin vs Celsius from minimum stream temperature (> 220 suggests K).
    let min_temp = streams
        .iter()
        .map(|s| s.t_supply().min(s.t_target()))
        .fold(f64::INFINITY, f64::min);
    let temperature_scale = if min_temp.is_finite() && min_temp > 220.0 {
        TemperatureScale::Kelvin
    } else {
        TemperatureScale::Celsius
    };

    Ok(Project {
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
    })
}
