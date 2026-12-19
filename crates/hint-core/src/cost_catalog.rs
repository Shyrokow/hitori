//! Exact HINT 2.2 Cost Correlation Catalog (extracted from `IntEn.exe` via Ghidra 12.2:
//! `FUN_00426f50`, `FUN_0043b360`, Dialog 306 & Dialog 267), Lang Factor breakdown,
//! Equipment/Material/Pressure estimation wizard (base CEPCI 1999 = 390.6),
//! and Smith (2000) / Hall (1990) `φ`-factor weighting for mixed specifications.

use serde::{Deserialize, Serialize};

use crate::model::CostCorrelation;

/// Base Chemical Engineering Plant Cost Index (CEPCI) for year 1999 (verified from `.int` & `IntEn.exe`).
pub const CEPCI_1999_BASE: f64 = 390.6;

/// Default Carbon Steel material index in HINT 2.2 (`control 1143`).
pub const HINT_MATERIAL_CARBON_STEEL: usize = 4;

/// Default 150 psi pressure rating index in HINT 2.2 (`control 1144`).
pub const HINT_PRESSURE_150_PSI: usize = 1;

/// Persisted HINT 2.2 cost correlation specification indices (for `.int` v22 & wizard round-trip).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CostCorrelationSpec {
    /// Index into HINT's 22 equipment types (`0..21`, `0` = Default Shell & Tube).
    pub hx_type_index: u32,
    /// Index into HINT's 33 materials (`0..32`, `4` = Carbon Steel).
    pub material_index: u32,
    /// Index into HINT's 6 pressure ratings (`0..5`, `1` = 150 psi).
    pub pressure_index: u32,
    /// CEPCI index (base 1999 = `390.6`).
    pub cepci: f64,
}

impl Default for CostCorrelationSpec {
    fn default() -> Self {
        Self {
            hx_type_index: 0,
            material_index: HINT_MATERIAL_CARBON_STEEL as u32,
            pressure_index: HINT_PRESSURE_150_PSI as u32,
            cepci: CEPCI_1999_BASE,
        }
    }
}

/// Process type for Lang Factor selection (HINT Dialog 267).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LangProcessType {
    Fluids,
    FluidsSolids,
    Solids,
}

/// One cost line item inside the Lang Factor breakdown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LangItem {
    pub key: String,
    pub label_ru: String,
    pub factor: f64,
}

/// Full 9-item Lang Factor breakdown matching HINT Dialog 267.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LangFactorBreakdown {
    pub process_type: LangProcessType,
    pub total: f64,
    pub items: Vec<LangItem>,
}

/// Returns the standard HINT 2.2 Lang Factor breakdown for a given process type.
pub fn lang_factor_breakdown(process_type: LangProcessType) -> LangFactorBreakdown {
    let (erection, piping, instr, elec, bldg, storage, site, ancil) = match process_type {
        LangProcessType::Fluids => (0.45, 0.70, 0.20, 0.15, 0.20, 0.20, 0.05, 0.45),
        LangProcessType::FluidsSolids => (0.45, 0.45, 0.15, 0.15, 0.25, 0.20, 0.05, 0.45),
        LangProcessType::Solids => (0.45, 0.20, 0.10, 0.10, 0.25, 0.20, 0.05, 0.45),
    };
    let items = vec![
        LangItem {
            key: "equipment".into(),
            label_ru: "Стоимость оборудования (база)".into(),
            factor: 1.00,
        },
        LangItem {
            key: "erection".into(),
            label_ru: "Монтаж оборудования".into(),
            factor: erection,
        },
        LangItem {
            key: "piping".into(),
            label_ru: "Трубопроводы и обвязка".into(),
            factor: piping,
        },
        LangItem {
            key: "instrumentation".into(),
            label_ru: "КИПиА".into(),
            factor: instr,
        },
        LangItem {
            key: "electrical".into(),
            label_ru: "Электроснабжение".into(),
            factor: elec,
        },
        LangItem {
            key: "buildings".into(),
            label_ru: "Производственные здания".into(),
            factor: bldg,
        },
        LangItem {
            key: "storages".into(),
            label_ru: "Складское и ёмкостное хозяйство".into(),
            factor: storage,
        },
        LangItem {
            key: "site".into(),
            label_ru: "Подготовка площадки".into(),
            factor: site,
        },
        LangItem {
            key: "ancillary".into(),
            label_ru: "Вспомогательные сооружения".into(),
            factor: ancil,
        },
    ];
    let total: f64 = items.iter().map(|i| i.factor).sum();
    LangFactorBreakdown {
        process_type,
        total,
        items,
    }
}

/// Equipment type catalog entry matching HINT 2.2's 22 heat exchanger types (`FUN_00426f50` / `FUN_0043b360`),
/// plus optional Hitori extensions (`hint_index: None`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EquipmentTypeEntry {
    pub id: &'static str,
    /// Exact zero-based index in HINT 2.2 (`0..21`), or `None` for Hitori extensions.
    pub hint_index: Option<usize>,
    pub name_en: &'static str,
    pub name_ru: &'static str,
    /// Lower validity bound (`m²`), `0.0` when unrestricted (`Default - Shell and Tube`).
    pub area_min_m2: f64,
    /// Upper validity bound (`m²`), `0.0` when unrestricted (`Default - Shell and Tube`).
    pub area_max_m2: f64,
    /// Exact base correlation `C = a0 + b0 * A^c0` (Carbon Steel, 150 psi, CEPCI 1999 = 390.6).
    pub base_cost: CostCorrelation,
}

/// Construction material base factor (`F_M,base`) entry from HINT 2.2 (`control 1143`, indices `0..32`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaterialFactorEntry {
    pub id: &'static str,
    pub hint_index: Option<usize>,
    pub name_en: &'static str,
    pub name_ru: &'static str,
    /// Base factor `F_M,base` (`1.0` for Carbon Steel; non-CS enters `0.606 * A^0.13 * F_M^0.57`).
    pub factor: f64,
}

/// Pressure rating multiplier (`F_P`) entry from HINT 2.2 (`control 1144`, indices `0..5`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PressureFactorEntry {
    pub id: &'static str,
    pub hint_index: Option<usize>,
    pub label: &'static str,
    pub factor: f64,
}

/// Detailed result of the HINT 2.2 Cost Correlation Wizard, exposing exact factors and area-range checks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CostCorrelationEstimate {
    pub correlation: CostCorrelation,
    pub fm_base: f64,
    pub fm_effective: f64,
    pub fp: f64,
    pub cepci_ratio: f64,
    /// Non-`None` when an explicit `area_m2` falls outside the equipment type's `[area_min_m2, area_max_m2]`.
    pub area_warning: Option<String>,
}

/// Returns all 22 exact HINT 2.2 equipment types (verbatim IEEE-754 coefficients from `FUN_00426f50` / `FUN_0043b360`),
/// plus Hitori's Plate Heat Exchanger extension at the end (`hint_index: None`).
pub fn equipment_catalog() -> Vec<EquipmentTypeEntry> {
    vec![
        EquipmentTypeEntry {
            id: "default_st",
            hint_index: Some(0),
            name_en: "Default - Shell and Tube Heat Exchanger",
            name_ru: "По умолчанию — кожухотрубчатый ТО",
            area_min_m2: 0.0,
            area_max_m2: 0.0,
            base_cost: CostCorrelation { a: 4600.00, b: 920.00, c: 0.700 },
        },
        EquipmentTypeEntry {
            id: "air_cooled",
            hint_index: Some(1),
            name_en: "Air Cooled, Bare Tube Area",
            name_ru: "Аппарат воздушного охлаждения (АВО)",
            area_min_m2: 3.0,
            area_max_m2: 14000.0,
            base_cost: CostCorrelation { a: 0.00, b: 5240.22, c: 0.396 },
        },
        EquipmentTypeEntry {
            id: "cond_vt",
            hint_index: Some(2),
            name_en: "Condenser, Vertical Tube, Small",
            name_ru: "Конденсатор вертикальнотрубный (малый)",
            area_min_m2: 1.0,
            area_max_m2: 20.0,
            base_cost: CostCorrelation { a: 0.00, b: 4762.46, c: 0.497 },
        },
        EquipmentTypeEntry {
            id: "dp_l",
            hint_index: Some(3),
            name_en: "Double Pipe, Large",
            name_ru: "Труба в трубе (крупный)",
            area_min_m2: 9.0,
            area_max_m2: 200.0,
            base_cost: CostCorrelation { a: 0.00, b: 6636.69, c: 0.237 },
        },
        EquipmentTypeEntry {
            id: "dp_s",
            hint_index: Some(4),
            name_en: "Double Pipe, Small",
            name_ru: "Труба в трубе (малый)",
            area_min_m2: 0.25,
            area_max_m2: 11.0,
            base_cost: CostCorrelation { a: 0.00, b: 734.07, c: 0.230 },
        },
        EquipmentTypeEntry {
            id: "evap_af",
            hint_index: Some(5),
            name_en: "Evaporator, Agitated Film",
            name_ru: "Роторно-плёночный выпарной аппарат",
            area_min_m2: 2.0,
            area_max_m2: 19.0,
            base_cost: CostCorrelation { a: 0.00, b: 25573.84, c: 0.766 },
        },
        EquipmentTypeEntry {
            id: "evap_ff_l",
            hint_index: Some(6),
            name_en: "Evaporator, Falling Film, Large",
            name_ru: "Плёночный выпарной аппарат (крупный)",
            area_min_m2: 14.0,
            area_max_m2: 400.0,
            base_cost: CostCorrelation { a: 21189.00, b: 4326.98, c: 0.493 },
        },
        EquipmentTypeEntry {
            id: "evap_ff_s",
            hint_index: Some(7),
            name_en: "Evaporator, Falling Film, Small",
            name_ru: "Плёночный выпарной аппарат (малый)",
            area_min_m2: 0.35,
            area_max_m2: 15.0,
            base_cost: CostCorrelation { a: 17196.00, b: 12196.07, c: 0.832 },
        },
        EquipmentTypeEntry {
            id: "evap_fc",
            hint_index: Some(8),
            name_en: "Evaporator, Forced Circulation",
            name_ru: "Выпарной аппарат с принудительной циркуляцией",
            area_min_m2: 14.0,
            area_max_m2: 750.0,
            base_cost: CostCorrelation { a: 178106.00, b: 3908.89, c: 0.951 },
        },
        EquipmentTypeEntry {
            id: "evap_ht",
            hint_index: Some(9),
            name_en: "Evaporator, Horizontal Tube",
            name_ru: "Выпарной аппарат горизонтальнотрубный",
            area_min_m2: 9.0,
            area_max_m2: 750.0,
            base_cost: CostCorrelation { a: 0.00, b: 11270.75, c: 0.530 },
        },
        EquipmentTypeEntry {
            id: "evap_vt",
            hint_index: Some(10),
            name_en: "Evaporator, Vertical Tube",
            name_ru: "Выпарной аппарат вертикальнотрубный",
            area_min_m2: 9.0,
            area_max_m2: 750.0,
            base_cost: CostCorrelation { a: 0.00, b: 16467.71, c: 0.552 },
        },
        EquipmentTypeEntry {
            id: "kettle",
            hint_index: Some(11),
            name_en: "Kettle Reboiler",
            name_ru: "Кипятильник с паровым пространством (Kettle)",
            area_min_m2: 9.0,
            area_max_m2: 100.0,
            base_cost: CostCorrelation { a: 0.00, b: 3129.40, c: 0.550 },
        },
        EquipmentTypeEntry {
            id: "reboiler",
            hint_index: Some(12),
            name_en: "Reboiler",
            name_ru: "Кипятильник / Ребойлер",
            area_min_m2: 18.0,
            area_max_m2: 3000.0,
            base_cost: CostCorrelation { a: 9519.00, b: 190.34, c: 0.944 },
        },
        EquipmentTypeEntry {
            id: "st_fu_l",
            hint_index: Some(13),
            name_en: "Shell/Tube, Fixed/U, Large",
            name_ru: "Кожухотрубчатый, неподв. решётка / U-обр. (крупный)",
            area_min_m2: 140.0,
            area_max_m2: 550.0,
            base_cost: CostCorrelation { a: 0.00, b: 135.72, c: 1.360 },
        },
        EquipmentTypeEntry {
            id: "st_fu_m",
            hint_index: Some(14),
            name_en: "Shell/Tube, Fixed/U, Medium",
            name_ru: "Кожухотрубчатый, неподв. решётка / U-обр. (средний)",
            area_min_m2: 30.0,
            area_max_m2: 140.0,
            base_cost: CostCorrelation { a: 0.00, b: 744.82, c: 0.848 },
        },
        EquipmentTypeEntry {
            id: "st_fu_s",
            hint_index: Some(15),
            name_en: "Shell/Tube, Fixed/U, Small",
            name_ru: "Кожухотрубчатый, неподв. решётка / U-обр. (малый)",
            area_min_m2: 4.5,
            area_max_m2: 30.0,
            base_cost: CostCorrelation { a: 0.00, b: 9227.53, c: 0.337 },
        },
        EquipmentTypeEntry {
            id: "st_fh_l",
            hint_index: Some(16),
            name_en: "Shell/Tube, Floating Head, Large",
            name_ru: "Кожухотрубчатый, плавающая головка (крупный)",
            area_min_m2: 9.0,
            area_max_m2: 930.0,
            base_cost: CostCorrelation { a: 0.00, b: 1297.94, c: 0.650 },
        },
        EquipmentTypeEntry {
            id: "st_fh_m",
            hint_index: Some(17),
            name_en: "Shell/Tube, Floating Head, Medium",
            name_ru: "Кожухотрубчатый, плавающая головка (средний)",
            area_min_m2: 9.0,
            area_max_m2: 100.0,
            base_cost: CostCorrelation { a: 0.00, b: 2604.75, c: 0.550 },
        },
        EquipmentTypeEntry {
            id: "st_fh_s",
            hint_index: Some(18),
            name_en: "Shell/Tube, Floating Head, Small",
            name_ru: "Кожухотрубчатый, плавающая головка (малый)",
            area_min_m2: 0.5,
            area_max_m2: 10.0,
            base_cost: CostCorrelation { a: 0.00, b: 4138.69, c: 0.340 },
        },
        EquipmentTypeEntry {
            id: "tank_h",
            hint_index: Some(19),
            name_en: "Tank Heater",
            name_ru: "Подогреватель в резервуаре",
            area_min_m2: 18.0,
            area_max_m2: 560.0,
            base_cost: CostCorrelation { a: 5640.00, b: 112.79, c: 0.944 },
        },
        EquipmentTypeEntry {
            id: "wh_l",
            hint_index: Some(20),
            name_en: "Water Heater, Large",
            name_ru: "Водоподогреватель (крупный)",
            area_min_m2: 1.8,
            area_max_m2: 12.0,
            base_cost: CostCorrelation { a: 0.00, b: 1382.26, c: 0.378 },
        },
        EquipmentTypeEntry {
            id: "wh_s",
            hint_index: Some(21),
            name_en: "Water Heater, Small",
            name_ru: "Водоподогреватель (малый)",
            area_min_m2: 0.5,
            area_max_m2: 2.0,
            base_cost: CostCorrelation { a: 0.00, b: 801.05, c: 0.645 },
        },
        // Hitori extension (not in HINT 2.2 0..21 index space)
        EquipmentTypeEntry {
            id: "plate",
            hint_index: None,
            name_en: "Plate Heat Exchanger (Hitori)",
            name_ru: "Пластинчатый теплообменник (доп. Hitori)",
            area_min_m2: 5.0,
            area_max_m2: 1000.0,
            base_cost: CostCorrelation { a: 2500.00, b: 420.00, c: 0.720 },
        },
    ]
}

/// Returns all 33 exact HINT 2.2 construction materials & base factors `F_M,base` (`index 0..32`).
pub fn material_catalog() -> Vec<MaterialFactorEntry> {
    vec![
        MaterialFactorEntry { id: "admiralty", hint_index: Some(0), name_en: "Admiralty", name_ru: "Адмиралтейская латунь", factor: 1.91 },
        MaterialFactorEntry { id: "aluminum", hint_index: Some(1), name_en: "Aluminum", name_ru: "Алюминий", factor: 1.74 },
        MaterialFactorEntry { id: "alloy20", hint_index: Some(2), name_en: "Alloy 20", name_ru: "Сплав Alloy 20", factor: 5.21 },
        MaterialFactorEntry { id: "cu_brass", hint_index: Some(3), name_en: "Copper/Brass", name_ru: "Медь / Латунь", factor: 1.36 },
        MaterialFactorEntry { id: "cs", hint_index: Some(4), name_en: "Carbon Steel", name_ru: "Углеродистая сталь (CS, база)", factor: 1.00 },
        MaterialFactorEntry { id: "cs_adm", hint_index: Some(5), name_en: "CS Shell, Admiralty tube", name_ru: "Кожух CS, трубы адмиралтейская латунь", factor: 1.91 },
        MaterialFactorEntry { id: "cs_al", hint_index: Some(6), name_en: "CS Shell, Aluminum tube", name_ru: "Кожух CS, трубы алюминий", factor: 1.21 },
        MaterialFactorEntry { id: "cs_cu", hint_index: Some(7), name_en: "CS Shell, Brass/Copper tube", name_ru: "Кожух CS, трубы медь/латунь", factor: 1.34 },
        MaterialFactorEntry { id: "cs_9cr", hint_index: Some(8), name_en: "CS Shell, 9% Chrome Tube", name_ru: "Кожух CS, трубы 9% хром", factor: 3.42 },
        MaterialFactorEntry { id: "cs_glass", hint_index: Some(9), name_en: "CS Shell, Glass Lined tube", name_ru: "Кожух CS, трубы эмалированные (стекло)", factor: 2.29 },
        MaterialFactorEntry { id: "cs_hastelloy", hint_index: Some(10), name_en: "CS Shell, Hastelloy tube", name_ru: "Кожух CS, трубы хастеллой", factor: 21.63 },
        MaterialFactorEntry { id: "cs_incoloy825", hint_index: Some(11), name_en: "CS Shell, Incoloy 825 tube", name_ru: "Кожух CS, трубы инколой 825", factor: 5.89 },
        MaterialFactorEntry { id: "cs_inconel625", hint_index: Some(12), name_en: "CS Shell, Inconel 625 tube", name_ru: "Кожух CS, трубы инконель 625", factor: 16.50 },
        MaterialFactorEntry { id: "cs_moly", hint_index: Some(13), name_en: "CS Shell, Moly Tube", name_ru: "Кожух CS, трубы молибденовая сталь", factor: 3.15 },
        MaterialFactorEntry { id: "cs_monel", hint_index: Some(14), name_en: "CS Shell, Monel Tube", name_ru: "Кожух CS, трубы монель", factor: 4.27 },
        MaterialFactorEntry { id: "cs_9ni", hint_index: Some(15), name_en: "CS Shell, 9% Nickel tube", name_ru: "Кожух CS, трубы 9% никель", factor: 2.81 },
        MaterialFactorEntry { id: "cs_ss304", hint_index: Some(16), name_en: "CS Shell, SS 304 Tube", name_ru: "Кожух CS, трубы нерж. сталь SS 304", factor: 2.90 },
        MaterialFactorEntry { id: "cs_ss316", hint_index: Some(17), name_en: "CS Shell, SS 316 Tube", name_ru: "Кожух CS, трубы нерж. сталь SS 316", factor: 3.89 },
        MaterialFactorEntry { id: "cs_ss321", hint_index: Some(18), name_en: "CS Shell, SS 321 Tube", name_ru: "Кожух CS, трубы нерж. сталь SS 321", factor: 4.77 },
        MaterialFactorEntry { id: "cs_ss347", hint_index: Some(19), name_en: "CS Shell, SS 347 Tube", name_ru: "Кожух CS, трубы нерж. сталь SS 347", factor: 6.23 },
        MaterialFactorEntry { id: "cs_ss410", hint_index: Some(20), name_en: "CS Shell, SS 410 Tube", name_ru: "Кожух CS, трубы нерж. сталь SS 410", factor: 3.92 },
        MaterialFactorEntry { id: "cs_ti", hint_index: Some(21), name_en: "CS Shell, Titanium tube", name_ru: "Кожух CS, трубы титан", factor: 17.04 },
        MaterialFactorEntry { id: "cs_zr", hint_index: Some(22), name_en: "CS Shell, Zirconium Tube", name_ru: "Кожух CS, трубы цирконий", factor: 22.85 },
        MaterialFactorEntry { id: "moly_steel", hint_index: Some(23), name_en: "Moly Steel", name_ru: "Молибденовая сталь", factor: 3.69 },
        MaterialFactorEntry { id: "monel", hint_index: Some(24), name_en: "Monel", name_ru: "Монель", factor: 7.33 },
        MaterialFactorEntry { id: "nickel", hint_index: Some(25), name_en: "Nickel", name_ru: "Никель", factor: 4.31 },
        MaterialFactorEntry { id: "ss304", hint_index: Some(26), name_en: "Stainless Steel, 304", name_ru: "Нержавеющая сталь SS 304", factor: 4.41 },
        MaterialFactorEntry { id: "ss316", hint_index: Some(27), name_en: "Stainless Steel, 316", name_ru: "Нержавеющая сталь SS 316", factor: 5.88 },
        MaterialFactorEntry { id: "ss321", hint_index: Some(28), name_en: "Stainless Steel, 321", name_ru: "Нержавеющая сталь SS 321", factor: 4.93 },
        MaterialFactorEntry { id: "ss347", hint_index: Some(29), name_en: "Stainless Steel, 347", name_ru: "Нержавеющая сталь SS 347", factor: 8.50 },
        MaterialFactorEntry { id: "ss410", hint_index: Some(30), name_en: "Stainless Steel, 410", name_ru: "Нержавеющая сталь SS 410", factor: 4.88 },
        MaterialFactorEntry { id: "titanium", hint_index: Some(31), name_en: "Titanium", name_ru: "Титан", factor: 38.14 },
        MaterialFactorEntry { id: "zirconium", hint_index: Some(32), name_en: "Zirconium", name_ru: "Цирконий", factor: 30.73 },
    ]
}

/// Returns all 6 exact HINT 2.2 pressure ratings & multipliers `F_P` (`index 0..5`).
pub fn pressure_catalog() -> Vec<PressureFactorEntry> {
    vec![
        PressureFactorEntry { id: "full_vac", hint_index: Some(0), label: "Full Vacuum (полный вакуум)", factor: 1.05 },
        PressureFactorEntry { id: "150", hint_index: Some(1), label: "150 psi (≈ 10 бар, база)", factor: 1.00 },
        PressureFactorEntry { id: "300", hint_index: Some(2), label: "300 psi (≈ 20 бар)", factor: 1.15 },
        PressureFactorEntry { id: "450", hint_index: Some(3), label: "450 psi (≈ 31 бар)", factor: 1.25 },
        PressureFactorEntry { id: "600", hint_index: Some(4), label: "600 psi (≈ 41 бар)", factor: 1.45 },
        PressureFactorEntry { id: "900", hint_index: Some(5), label: "900 psi (≈ 62 бар)", factor: 1.75 },
    ]
}

/// Computes the exact HINT 2.2 effective material factor `F_M,eff`:
/// - Carbon Steel (`index 4`, `F_M,base == 1.0`): `1.0`
/// - Non-CS with explicit heat-transfer area `A > 0` (`FUN_00426f50`): `0.606 * A^0.13 * F_M,base^0.57`
/// - Non-CS at stream level without area (`FUN_0043b360`): `0.606 * F_M,base^0.57`
pub fn effective_material_factor(
    material_hint_index: Option<usize>,
    fm_base: f64,
    area_m2: Option<f64>,
) -> f64 {
    if material_hint_index == Some(HINT_MATERIAL_CARBON_STEEL) || (fm_base - 1.0).abs() < 1e-12 {
        return 1.0;
    }
    let mat_term = 0.606 * fm_base.max(1e-9).powf(0.57);
    match area_m2 {
        Some(a) if a > 0.0 => mat_term * a.powf(0.13),
        _ => mat_term,
    }
}

/// Detailed HINT 2.2 cost correlation estimator with exact `F_M,eff`, `F_P`, `CEPCI / 390.6`,
/// and validity-range checking against `[area_min_m2, area_max_m2]`.
pub fn estimate_cost_correlation_detailed(
    equipment_id: &str,
    material_id: &str,
    pressure_id: &str,
    cepci_current: f64,
    area_m2: Option<f64>,
) -> Result<CostCorrelationEstimate, String> {
    let eq = equipment_catalog()
        .into_iter()
        .find(|e| e.id == equipment_id)
        .ok_or_else(|| format!("Неизвестный тип оборудования «{equipment_id}»"))?;
    let mat = material_catalog()
        .into_iter()
        .find(|m| m.id == material_id)
        .ok_or_else(|| format!("Неизвестный материал «{material_id}»"))?;
    let pres = pressure_catalog()
        .into_iter()
        .find(|p| p.id == pressure_id)
        .ok_or_else(|| format!("Неизвестный класс давления «{pressure_id}»"))?;

    let fm_effective = effective_material_factor(mat.hint_index, mat.factor, area_m2);
    let cepci_ratio = cepci_current.max(1.0) / CEPCI_1999_BASE;
    let multiplier = fm_effective * pres.factor * cepci_ratio;

    let area_warning = area_m2.and_then(|a| {
        if a <= 0.0 || eq.area_max_m2 <= 0.0 {
            None
        } else if a < eq.area_min_m2 || a > eq.area_max_m2 {
            Some(format!(
                "Площадь A = {:.2} м² вне рабочего диапазона типа «{}» ({}–{} м²)",
                a, eq.name_ru, eq.area_min_m2, eq.area_max_m2
            ))
        } else {
            None
        }
    });

    Ok(CostCorrelationEstimate {
        correlation: CostCorrelation {
            a: eq.base_cost.a * multiplier,
            b: eq.base_cost.b * multiplier,
            c: eq.base_cost.c,
        },
        fm_base: mat.factor,
        fm_effective,
        fp: pres.factor,
        cepci_ratio,
        area_warning,
    })
}

/// Evaluates cost correlation directly from HINT 2.2 numeric indices (`CostCorrelationSpec`).
pub fn estimate_cost_correlation_by_spec(
    spec: CostCorrelationSpec,
    area_m2: Option<f64>,
) -> Result<CostCorrelationEstimate, String> {
    let eq = equipment_catalog()
        .into_iter()
        .find(|e| e.hint_index == Some(spec.hx_type_index as usize))
        .ok_or_else(|| format!("Неизвестный индекс типа ТО HINT: {}", spec.hx_type_index))?;
    let mat = material_catalog()
        .into_iter()
        .find(|m| m.hint_index == Some(spec.material_index as usize))
        .ok_or_else(|| format!("Неизвестный индекс материала HINT: {}", spec.material_index))?;
    let pres = pressure_catalog()
        .into_iter()
        .find(|p| p.hint_index == Some(spec.pressure_index as usize))
        .ok_or_else(|| format!("Неизвестный индекс давления HINT: {}", spec.pressure_index))?;

    estimate_cost_correlation_detailed(eq.id, mat.id, pres.id, spec.cepci, area_m2)
}

/// Backward-compatible wrapper returning only the scaled `CostCorrelation { a, b, c }` (stream level, no area).
pub fn estimate_cost_correlation(
    equipment_id: &str,
    material_id: &str,
    pressure_id: &str,
    cepci_current: f64,
) -> Result<CostCorrelation, String> {
    estimate_cost_correlation_detailed(equipment_id, material_id, pressure_id, cepci_current, None)
        .map(|est| est.correlation)
}

/// Computes Smith (2000, eq. 4.49–4.51) / Hall (1990) `φ`-factor for mixed cost specifications:
/// `φ_j = (b_1 / b_2)^(1 / c_1) * (A_avg)^(1 - c_2 / c_1)`
/// so that modified film coefficient `h*_j = φ_j * h_j` weights expensive materials/pressures in Bath Area.
pub fn mixed_spec_phi_factor(
    base: CostCorrelation,
    special: CostCorrelation,
    avg_unit_area: f64,
) -> f64 {
    if base.b <= 1e-9 || special.b <= 1e-9 || base.c <= 1e-9 {
        return 1.0;
    }
    let ratio_part = (base.b / special.b).powf(1.0 / base.c);
    let exp_diff = 1.0 - (special.c / base.c);
    if exp_diff.abs() < 1e-9 || avg_unit_area <= 1e-9 {
        ratio_part
    } else {
        ratio_part * avg_unit_area.powf(exp_diff)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_counts_match_ghidra_hint_22() {
        let eq = equipment_catalog();
        let hint_eq_count = eq.iter().filter(|e| e.hint_index.is_some()).count();
        assert_eq!(hint_eq_count, 22);
        assert_eq!(material_catalog().len(), 33);
        assert_eq!(pressure_catalog().len(), 6);
        assert_eq!(material_catalog()[HINT_MATERIAL_CARBON_STEEL].id, "cs");
        assert_eq!(pressure_catalog()[0].id, "full_vac");
        assert!((pressure_catalog()[0].factor - 1.05).abs() < 1e-9);
    }

    #[test]
    fn exact_ghidra_default_st_and_titanium_factors() {
        let cs = estimate_cost_correlation_detailed(
            "default_st",
            "cs",
            "150",
            CEPCI_1999_BASE,
            Some(50.0),
        )
        .unwrap();
        assert!((cs.correlation.a - 4600.0).abs() < 1e-9);
        assert!((cs.correlation.b - 920.0).abs() < 1e-9);
        assert!((cs.correlation.c - 0.70).abs() < 1e-9);
        assert!((cs.fm_effective - 1.0).abs() < 1e-9);
        assert!(cs.area_warning.is_none());

        // Stream-level Titanium (no area): 0.606 * 38.14^0.57
        let ti_stream = estimate_cost_correlation_detailed(
            "default_st",
            "titanium",
            "300",
            CEPCI_1999_BASE,
            None,
        )
        .unwrap();
        let expected_fm_stream = 0.606 * 38.14_f64.powf(0.57);
        assert!((ti_stream.fm_effective - expected_fm_stream).abs() < 1e-9);
        assert!((ti_stream.fp - 1.15).abs() < 1e-9);
        assert!((ti_stream.correlation.a - 4600.0 * expected_fm_stream * 1.15).abs() < 1e-6);

        // HX-level Titanium at A = 50 m²: 0.606 * 50^0.13 * 38.14^0.57
        let ti_hx = estimate_cost_correlation_detailed(
            "st_fh_s",
            "titanium",
            "full_vac",
            CEPCI_1999_BASE,
            Some(50.0),
        )
        .unwrap();
        let expected_fm_hx = 0.606 * 50.0_f64.powf(0.13) * 38.14_f64.powf(0.57);
        assert!((ti_hx.fm_effective - expected_fm_hx).abs() < 1e-9);
        // st_fh_s valid range is 0.5..10 m², so 50 m² must trigger area_warning
        assert!(ti_hx.area_warning.is_some());
    }

    #[test]
    fn spec_index_round_trip() {
        let est = estimate_cost_correlation_by_spec(
            CostCorrelationSpec {
                hx_type_index: 8, // Evaporator, Forced Circulation
                material_index: 27, // Stainless Steel, 316
                pressure_index: 5, // 900 psi (1.75)
                cepci: 781.2,      // exactly 2x 390.6
            },
            Some(100.0),
        )
        .unwrap();
        let expected_fm = 0.606 * 100.0_f64.powf(0.13) * 5.88_f64.powf(0.57);
        assert!((est.cepci_ratio - 2.0).abs() < 1e-9);
        assert!((est.correlation.a - 178106.0 * expected_fm * 1.75 * 2.0).abs() < 1e-3);
        assert!((est.correlation.b - 3908.89 * expected_fm * 1.75 * 2.0).abs() < 1e-3);
        assert!((est.correlation.c - 0.951).abs() < 1e-9);
        assert!(est.area_warning.is_none());
    }
}
