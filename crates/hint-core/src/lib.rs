//! `hint-core`: Pinch Analysis engine, Multiple Utilities & Utility Pinches,
//! 1-2 Shell Targeting (Ahmad & Smith), Thermal/Cost Catalogs, Heat Exchanger Network (HEN) synthesis,
//! Loops & Paths + Disturbances, Exergy Analysis, Retrofit & Network Pinch,
//! Sensitivity Analysis, Engineering Report Builder, JSON storage, and legacy HINT 2.2 (`.int`) importer.

pub mod cost_catalog;
pub mod cp1251;
pub mod document;
pub mod exergy;
pub mod expr;
pub mod feasibility;
pub mod hen;
pub mod legacy_int;
pub mod loops;
pub mod model;
pub mod pinch;
pub mod report;
pub mod retrofit;
pub mod sensitivity;
pub mod targeting;
pub mod thermal;
pub mod utilities;
