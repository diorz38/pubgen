//! Pure, toolkit-free charting spec parsing, layout geometry, color palettes,
//! stock GeoJSON maps, and vector projection.

pub mod emitter;
pub mod engine;
pub mod geojson;
pub mod layout;
#[cfg(test)]
pub mod map_load_tests;
pub mod palette;
pub mod spec;
pub mod stock_maps;

pub use emitter::{TextStyle, emit_chart, emit_prims};

pub use geojson::{GeoFeature, GeoMap, ProjectedFeature};
pub use layout::{
    AXIS_LABEL_H, AXIS_LABEL_W, BAR_GROUP_GAP, BAR_SERIES_GAP, BarRect, ChartLayout, DonutSlice, GridLine, LegendItem, XTickLabel, compute_layout,
};
pub use palette::{BPS_BRS_LINE_PALETTE, BPS_CHART_PALETTE, series_color};
pub use spec::{ChartSpec, ChartType, SeriesSpec, ValueFormat, extract_chart_data, parse_chart_spec};
pub use stock_maps::{StockMapEntry, list_stock_cover_maps, list_stock_map_charts, load_chart_geo_map, load_cover_geo_map, load_geo_map};
