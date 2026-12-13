//! Drawing a chart card from the payload the container holds.
//!
//! `pubgen-core`'s chart stack is UI-free: `compute_layout` turns data into coordinates and
//! `emit_chart` creates the native vector frames, so the compiler draws a chart card the same
//! way the GUI does, from the same data, with no window and no raster fallback.
//!
//! A card this module cannot draw stays a diagnostic; it is never dropped silently.

use designcraft_engine::Session;
use designcraft_geom::Rect;
use pubgen_core::ChartData;
use pubgen_core::charts::spec::index_to_col_letter;
use pubgen_core::charts::{ChartSpec, ChartType, SeriesSpec, ValueFormat, compute_layout, emit_chart};

/// The archetype spellings `ChartType` accepts.
///
/// Duplicated from `pubgen_core::charts::spec`, whose parser is private, so a payload naming an
/// unknown archetype is reported here rather than silently drawn as something else.
fn chart_type(archetype: &str) -> Option<ChartType> {
    let key = archetype.trim().to_lowercase().replace(['-', '_', ' '], "");
    Some(match key.as_str() {
        "barclustered" | "bar" | "column" | "batang" => ChartType::BarClustered,
        "barstacked" | "stacked" | "stackedbar" | "stackedcolumn" => ChartType::BarStacked,
        "barstacked100" | "stacked100" | "100stacked" | "stacked100bar" | "100persen" => ChartType::BarStacked100,
        "horizontalbar" | "hbar" | "bar_h" | "batanghorizontal" | "ranked" => ChartType::HorizontalBar,
        "line" | "garis" | "trend" | "linentp" => ChartType::Line,
        "linespline" | "spline" | "smoothline" | "kurva" | "garishalus" => ChartType::LineSpline,
        "combodualaxis" | "combo" | "kombinasi" | "dualaxis" | "barline" => ChartType::ComboDualAxis,
        "area" | "filled" | "arealine" => ChartType::Area,
        "donut" | "doughnut" | "pie" | "donat" | "lingkaran" => ChartType::Donut,
        "populationpyramid" | "pyramid" | "piramidapenduduk" | "piramida" | "piramid" => ChartType::PopulationPyramid,
        "gauge" | "speedometer" | "dial" | "alatukur" => ChartType::Gauge,
        "map" | "choropleth" | "peta" | "geomap" | "thematicmap" => ChartType::Map,
        _ => return None,
    })
}

/// The `ChartSpec` the emitter needs, built from the container's payload.
///
/// The payload is already a value matrix, so the sheet row range only has to cover it.
fn spec(data: &ChartData) -> Result<ChartSpec, String> {
    let chart_type =
        chart_type(&data.archetype).ok_or_else(|| format!("the chart archetype '{}' is not one this compiler can draw", data.archetype))?;
    if data.categories.is_empty() {
        return Err("the chart payload has no categories".to_string());
    }
    if data.series.is_empty() {
        return Err("the chart payload has no series".to_string());
    }
    for series in &data.series {
        if series.values.len() != data.categories.len() {
            return Err(format!("series '{}' has {} values for {} categories", series.name, series.values.len(), data.categories.len()));
        }
    }
    let series = data
        .series
        .iter()
        .enumerate()
        .map(|(index, series)| SeriesSpec { col: index_to_col_letter(index + 1), label_id: series.name.clone(), label_en: String::new() })
        .collect();
    Ok(ChartSpec {
        chart_type,
        title_id: data.title_id.clone(),
        title_en: data.title_en.clone().unwrap_or_default(),
        category_col: index_to_col_letter(0),
        series,
        data_start_row: 2,
        data_end_row: data.categories.len() + 1,
        value_format: ValueFormat::Number,
        show_value_labels: false,
        show_legend: true,
        show_grid: true,
        max_value_override: None,
        geojson_path: data.map_geojson_id.clone(),
        map_palette_idx: 0,
        include_data_table: false,
    })
}

/// Draws `data` on `spread` over `rect` (page points, `[x0, y0, x1, y1]`), returning the
/// number of frames created.
///
/// The palette is empty on purpose: no theme colours reach the compiler, and `series_color` then
/// uses its standard BPS swatches, the same default the GUI falls back to.
pub(crate) fn draw(session: &mut Session, spread: usize, rect: [f64; 4], data: &ChartData, bilingual: bool, font: &str) -> Result<usize, String> {
    let spec = spec(data)?;
    let series_values: Vec<Vec<f64>> = data.series.iter().map(|series| series.values.clone()).collect();
    let margin = Rect { x0: rect[0], y0: rect[1], x1: rect[2], y1: rect[3] };
    let layout = compute_layout(&spec, &data.categories, &series_values, margin, bilingual)?;
    emit_chart(session, spread, &spec, &layout, &[], bilingual, font)
}
