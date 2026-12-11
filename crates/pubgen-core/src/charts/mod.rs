//! Pure, toolkit-free charting primitives, color palettes, and GeoJSON vector projection.

pub mod engine;
pub mod geojson;
pub mod palette;

pub use geojson::{GeoFeature, GeoMap, ProjectedFeature};
pub use palette::{BPS_BRS_LINE_PALETTE, BPS_CHART_PALETTE, series_color};
