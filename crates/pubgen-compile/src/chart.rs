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

use crate::stage::StagedProject;
use designcraft_engine::Session;
use designcraft_geom::Rect;
use pubgen_core::ChartData;
use pubgen_core::charts::spec::{col_letter_to_index, index_to_col_letter};
use pubgen_core::charts::{ChartSpec, ChartType, SeriesSpec, ValueFormat, compute_layout, emit_chart, extract_chart_data, parse_chart_spec};
use pubgen_core::excel::ExcelSheetData;
use std::path::Path;

/// Theme and GeoJSON resolution context passed into the chart/map compiler.
pub(crate) struct ChartRenderOpts<'a> {
    pub card: Option<&'a pubgen_core::PublicationCard>,
    pub bilingual: bool,
    pub font: &'a str,
    pub palette: &'a [String],
    pub stage: Option<&'a StagedProject>,
    pub addons_dir: Option<&'a Path>,
    pub profile_id: &'a str,
    pub map_palette_idx: Option<usize>,
}

impl<'a> ChartRenderOpts<'a> {
    pub(crate) fn plain(bilingual: bool, font: &'a str) -> Self {
        Self {
            card: None,
            bilingual,
            font,
            palette: &[],
            stage: None,
            addons_dir: None,
            profile_id: "",
            map_palette_idx: None,
        }
    }
}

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
pub(crate) fn draw(session: &mut Session, spread: usize, rect: [f64; 4], data: &ChartData, opts: &ChartRenderOpts<'_>) -> Result<usize, String> {
    let mut spec = spec(data)?;
    resolve_spec_map_options(&mut spec, opts);
    let series_values: Vec<Vec<f64>> = data.series.iter().map(|series| series.values.clone()).collect();
    emit(session, spread, rect, &spec, Values { categories: &data.categories, series: &series_values }, opts)
}

/// Why a sheet-backed chart card could not be drawn.
pub(crate) enum SheetError {
    /// The sheet is not a chart: no `chart_type` and no table the parser normalises into one.
    NoDefinition,
    /// The sheet is a chart, but its data or layout could not be read.
    Failed(String),
}

/// Draws a sheet-backed chart card, falling back to `card.settings` when the CSV is a plain
/// data table without inline `chart_type;` metadata rows.
pub(crate) fn draw_sheet_for_card(
    session: &mut Session,
    spread: usize,
    rect: [f64; 4],
    sheet: &ExcelSheetData,
    opts: &ChartRenderOpts<'_>,
) -> Result<usize, SheetError> {
    let has_explicit_meta = sheet.grid.iter().any(|row| {
        row.first()
            .is_some_and(|cell| cell.trim().eq_ignore_ascii_case("chart_type") || cell.trim().eq_ignore_ascii_case("type"))
    });
    let (mut spec, categories, series_values) = if has_explicit_meta {
        let spec = parse_chart_spec(sheet).ok_or(SheetError::NoDefinition)?;
        let (cats, vals) = extract_chart_data(sheet, &spec).map_err(SheetError::Failed)?;
        (spec, cats, vals)
    } else if let Some(spec) = opts.card.and_then(|c| spec_from_card_and_sheet(c, sheet)) {
        let (cats, vals) = extract_direct_data(sheet, &spec).map_err(SheetError::Failed)?;
        (spec, cats, vals)
    } else {
        let spec = parse_chart_spec(sheet).ok_or(SheetError::NoDefinition)?;
        let (cats, vals) = extract_chart_data(sheet, &spec).map_err(SheetError::Failed)?;
        (spec, cats, vals)
    };
    resolve_spec_map_options(&mut spec, opts);
    emit(session, spread, rect, &spec, Values { categories: &categories, series: &series_values }, opts).map_err(SheetError::Failed)
}

fn resolve_spec_map_options(spec: &mut ChartSpec, opts: &ChartRenderOpts<'_>) {
    if spec.geojson_path.as_deref().map(str::trim).unwrap_or("").is_empty()
        && let Some(card) = opts.card
        && let Some(from_card) = ["geojson", "geojson_path", "map", "map_file"]
            .iter()
            .find_map(|k| card.settings.get(*k).and_then(serde_json::Value::as_str))
            .map(str::trim)
            .filter(|s| !s.is_empty())
    {
        spec.geojson_path = Some(from_card.to_string());
    }
    if let Some(raw) = spec.geojson_path.clone()
        && let Some(resolved) = crate::executor::resolve_geojson_for_project(&raw, opts.stage, opts.profile_id, opts.addons_dir)
    {
        spec.geojson_path = Some(resolved);
    }
    if let Some(idx) = opts.map_palette_idx {
        spec.map_palette_idx = idx;
    }
}

fn extract_direct_data(sheet: &ExcelSheetData, spec: &ChartSpec) -> Result<(Vec<String>, Vec<Vec<f64>>), String> {
    let cat_col = col_letter_to_index(&spec.category_col).ok_or_else(|| format!("invalid category_col '{}'", spec.category_col))?;
    let series_cols: Vec<usize> = spec
        .series
        .iter()
        .map(|s| col_letter_to_index(&s.col).ok_or_else(|| format!("invalid series col '{}'", s.col)))
        .collect::<Result<Vec<_>, _>>()?;
    let start_idx = spec.data_start_row.saturating_sub(1);
    let end_idx = spec.data_end_row.saturating_sub(1).min(sheet.grid.len().saturating_sub(1));
    if start_idx >= sheet.grid.len() {
        return Err(format!("data_start_row {} exceeds sheet row count {}", spec.data_start_row, sheet.grid.len()));
    }
    let mut categories = Vec::new();
    let mut series_values = vec![Vec::new(); series_cols.len()];
    for row in &sheet.grid[start_idx..=end_idx] {
        let cat = row.get(cat_col).map(|s| s.trim().trim_matches('"').trim()).unwrap_or("").to_string();
        if cat.is_empty() {
            continue;
        }
        let parsed: Vec<Option<f64>> = series_cols
            .iter()
            .map(|&col_idx| {
                let raw = row.get(col_idx).map(|s| s.trim().trim_matches('"').trim()).unwrap_or("");
                if raw.is_empty() {
                    return None;
                }
                let cleaned = raw.replace([' ', '%'], "").replace(',', ".");
                cleaned.parse::<f64>().ok()
            })
            .collect();
        // Skip section sub-header rows (e.g. "Desa,,,", "Kelurahan,,,") that have no numeric values.
        if parsed.iter().all(Option::is_none) {
            continue;
        }
        categories.push(cat);
        for (idx, val) in parsed.into_iter().enumerate() {
            series_values[idx].push(val.unwrap_or(0.0));
        }
    }
    if categories.is_empty() {
        return Err("no chart data rows found".to_string());
    }
    Ok((categories, series_values))
}

fn spec_from_card_and_sheet(card: &pubgen_core::PublicationCard, sheet: &ExcelSheetData) -> Option<ChartSpec> {
    let raw_type = card.settings.get("chart_type").and_then(serde_json::Value::as_str).map(str::trim).filter(|s| !s.is_empty())?;
    let ct = chart_type_from_label(raw_type)?;
    if sheet.grid.len() < 2 || sheet.grid[0].len() < 2 {
        return None;
    }
    let cat_col = card
        .settings
        .get("chart_category_col")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("A")
        .to_string();
    let s1_col = card
        .settings
        .get("chart_series_1_col")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("B")
        .to_string();
    let s1_label = card
        .settings
        .get("chart_series_1_label_id")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| sheet.grid[0].get(1).map(String::as_str))
        .unwrap_or("Series 1")
        .to_string();
    let s1_label_en = card
        .settings
        .get("chart_series_1_label_en")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let mut series = vec![SeriesSpec { col: s1_col, label_id: s1_label, label_en: s1_label_en }];
    for (idx, default_col) in [(2usize, "C"), (3usize, "D")] {
        let enabled = card.settings.get(&format!("chart_series_{idx}_enabled")).and_then(serde_json::Value::as_bool).unwrap_or(false);
        if !enabled {
            continue;
        }
        let col = card
            .settings
            .get(&format!("chart_series_{idx}_col"))
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(default_col)
            .to_string();
        let label_id = card
            .settings
            .get(&format!("chart_series_{idx}_label_id"))
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Series {idx}"));
        let label_en = card
            .settings
            .get(&format!("chart_series_{idx}_label_en"))
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        series.push(SeriesSpec { col, label_id, label_en });
    }
    let start_row = card.settings.get("chart_data_start_row").and_then(serde_json::Value::as_u64).map(|v| v as usize).unwrap_or(2).max(2);
    let end_row = card
        .settings
        .get("chart_data_end_row")
        .and_then(serde_json::Value::as_u64)
        .map(|v| v as usize)
        .unwrap_or(sheet.grid.len())
        .max(start_row);
    let title_en = card.settings.get("title_en").and_then(serde_json::Value::as_str).map(str::trim).unwrap_or("").to_string();
    let show_value_labels = card.settings.get("chart_show_value_labels").and_then(serde_json::Value::as_bool).unwrap_or(false);
    let show_legend = card.settings.get("chart_show_legend").and_then(serde_json::Value::as_bool).unwrap_or(true);
    let show_grid = card.settings.get("chart_show_grid").and_then(serde_json::Value::as_bool).unwrap_or(true);
    let value_format = match card.settings.get("chart_value_format").and_then(serde_json::Value::as_str).unwrap_or("") {
        s if s.to_ascii_lowercase().contains("percent") || s.contains('%') => ValueFormat::Percent,
        _ => ValueFormat::Number,
    };
    Some(ChartSpec {
        chart_type: ct,
        title_id: card.title.clone(),
        title_en,
        category_col: cat_col,
        series,
        data_start_row: start_row,
        data_end_row: end_row,
        value_format,
        show_value_labels,
        show_legend,
        show_grid,
        max_value_override: None,
        geojson_path: None,
        map_palette_idx: 0,
        include_data_table: false,
    })
}

fn chart_type_from_label(raw: &str) -> Option<ChartType> {
    if let Some(ct) = chart_type(raw) {
        return Some(ct);
    }
    let lower = raw.to_ascii_lowercase();
    if lower.contains("horizontal") {
        Some(ChartType::HorizontalBar)
    } else if lower.contains("stacked") && lower.contains("100") {
        Some(ChartType::BarStacked100)
    } else if lower.contains("stacked") {
        Some(ChartType::BarStacked)
    } else if lower.contains("bar") || lower.contains("column") {
        Some(ChartType::BarClustered)
    } else if lower.contains("spline") || lower.contains("smooth") {
        Some(ChartType::LineSpline)
    } else if lower.contains("line") {
        Some(ChartType::Line)
    } else if lower.contains("combo") || lower.contains("dual") {
        Some(ChartType::ComboDualAxis)
    } else if lower.contains("area") {
        Some(ChartType::Area)
    } else if lower.contains("donut") || lower.contains("pie") {
        Some(ChartType::Donut)
    } else if lower.contains("pyramid") {
        Some(ChartType::PopulationPyramid)
    } else if lower.contains("gauge") {
        Some(ChartType::Gauge)
    } else if lower.contains("map") || lower.contains("choropleth") {
        Some(ChartType::Map)
    } else {
        None
    }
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
    opts: &ChartRenderOpts<'_>,
) -> Result<usize, String> {
    let margin = Rect { x0: rect[0], y0: rect[1], x1: rect[2], y1: rect[3] };
    let layout = compute_layout(spec, values.categories, values.series, margin, opts.bilingual)?;
    emit_chart(session, spread, spec, &layout, opts.palette, opts.bilingual, opts.font)
}
