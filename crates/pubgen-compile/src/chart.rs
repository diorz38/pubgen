//! Drawing a chart card from the data the container holds.
//!
//! `pubgen-core`'s chart stack is UI-free: `compute_layout` turns data into coordinates and
//! `emit_chart` creates the native vector frames, so the compiler draws a chart card the same
//! way the GUI does, from the same data, with no window and no raster fallback.
//!
//! Two shapes of data reach this module: a native `charts/<id>.json` payload, and a legacy `csv/`
//! sheet that the same `parse_chart_spec` / `extract_chart_data` pair the GUI uses turns into a
//! spec. Both end in the one `emit` below, so layout is written once.
//!
//! A card this module cannot draw stays a diagnostic; it is never dropped silently.

use designcraft_engine::Session;
use designcraft_geom::Rect;
use pubgen_core::ChartData;
use pubgen_core::charts::spec::index_to_col_letter;
use pubgen_core::charts::{ChartSpec, ChartType, SeriesSpec, ValueFormat, compute_layout, emit_chart, extract_chart_data, parse_chart_spec};
use pubgen_core::excel::ExcelSheetData;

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
        // pubgen-lints: allow — an absent English title is the empty title, not a swallowed failure
        title_en: data.title_en.clone().unwrap_or_default(), // pubgen-lints: allow  absent English title is the empty title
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
    emit(session, spread, rect, &spec, Values { categories: &data.categories, series: &series_values }, bilingual, font)
}

/// Why a sheet-backed chart card could not be drawn.
pub(crate) enum SheetError {
    /// The sheet is not a chart: no `chart_type` and no table the parser normalises into one.
    NoDefinition,
    /// The sheet is a chart, but its data or layout could not be read.
    Failed(String),
}

/// Draws a chart card whose only data is a `csv/` sheet, returning the number of frames created.
///
/// This is the GUI's path: the same parser turns the sheet into a spec, the same extractor reads
/// the category and series columns out of it, and the same layout and emitter draw the result.
pub(crate) fn draw_sheet(
    session: &mut Session,
    spread: usize,
    rect: [f64; 4],
    sheet: &ExcelSheetData,
    bilingual: bool,
    font: &str,
) -> Result<usize, SheetError> {
    let spec = parse_chart_spec(sheet).ok_or(SheetError::NoDefinition)?;
    let (categories, series_values) = extract_chart_data(sheet, &spec).map_err(SheetError::Failed)?;
    emit(session, spread, rect, &spec, Values { categories: &categories, series: &series_values }, bilingual, font).map_err(SheetError::Failed)
}

/// The category names and per-series values a spec addresses.
struct Values<'a> {
    categories: &'a [String],
    series: &'a [Vec<f64>],
}

/// Lays `spec` out over `rect` and emits its frames, returning how many were created.
fn emit(
    session: &mut Session,
    spread: usize,
    rect: [f64; 4],
    spec: &ChartSpec,
    values: Values<'_>,
    bilingual: bool,
    font: &str,
) -> Result<usize, String> {
    let margin = Rect { x0: rect[0], y0: rect[1], x1: rect[2], y1: rect[3] };
    let layout = compute_layout(spec, values.categories, values.series, margin, bilingual)?;
    emit_chart(session, spread, spec, &layout, &[], bilingual, font)
}
