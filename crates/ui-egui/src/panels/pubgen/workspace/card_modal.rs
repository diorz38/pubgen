#[allow(clippy::wildcard_imports)]
use super::*;

// ============================================================================
// MODAL EDITOR KARTU PUBLIKASI
// ============================================================================

/// Cached bytes for a workspace content path, trying every key shape the content
/// tree and the XLSX ingest produce (`csv/x.csv`, bare `x.csv`, Windows separators).
pub(super) fn cached_content_bytes<'a>(cached_content: &'a std::collections::BTreeMap<String, Vec<u8>>, path: &str) -> Option<&'a [u8]> {
    let clean = path.trim().replace('\\', "/");
    if clean.is_empty() {
        return None;
    }
    let bare = clean.strip_prefix("csv/").unwrap_or(&clean);
    let with_csv_prefix = format!("csv/{bare}");
    let with_ext = if !bare.ends_with(".csv") { format!("{bare}.csv") } else { bare.to_string() };
    let with_both = if !clean.ends_with(".csv") { format!("csv/{with_ext}") } else { with_csv_prefix.clone() };
    let backslash = clean.replace('/', "\\");

    cached_content
        .get(&clean)
        .or_else(|| cached_content.get(bare))
        .or_else(|| cached_content.get(&with_csv_prefix))
        .or_else(|| cached_content.get(&with_ext))
        .or_else(|| cached_content.get(&with_both))
        .or_else(|| cached_content.get(&backslash))
        .map(Vec::as_slice)
}

pub(super) fn load_chart_data_from_source(
    card: &mut PublicationCard,
    source_path: &str,
    cached_content: &std::collections::BTreeMap<String, Vec<u8>>,
) {
    if source_path.is_empty() || source_path == "Tanpa sumber" || source_path == "Manual" {
        return;
    }
    let loaded = cached_content_bytes(cached_content, source_path)
        .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
        .or_else(|| std::fs::read(source_path).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned()));
    if let Some(text) = loaded {
        card.chart_raw_data = text;
        auto_detect_chart_columns(card);
    }
}

/// True when the card still holds the placeholder sample data from its defaults
/// (`charts::dialog::DEFAULT_SAMPLE_CSV`) rather than real content.
pub(super) fn is_sample_chart_data(raw_data: &str) -> bool {
    raw_data.trim() == crate::dock::pubgen::charts::dialog::DEFAULT_SAMPLE_CSV.trim()
}

/// True when a CSV's grid is itself a chart sheet definition (`chart_type` plus
/// its column/row keys): such a file is a chart, never a data table. A plain data
/// table is not one, even though the chart renderer could normalize it into a chart.
#[cfg(test)]
fn csv_holds_chart_spec(text: &str) -> bool {
    let delim = crate::dock::pubgen::csv::detect_delimiter(text);
    let grid = crate::dock::pubgen::csv::parse_csv_content_with_delim(text, delim);
    let sheet = crate::dock::pubgen::excel::ExcelSheetData { name: String::new(), grid, merges: Vec::new() };
    crate::dock::pubgen::charts::spec::holds_chart_definition(&sheet)
}

/// The CSV named in the card's Source field when it is a linked data file.
///
/// Ingest writes `csv/{sheet}.csv` for a chart sheet and leaves the card's source
/// pointing at that same file unless the sheet links a table (`table=`), in which
/// case the source is `csv/{table}.csv`. Only the linked table is chart data: the
/// chart sheet's own grid stays the chart definition and must not be resampled as
/// a data table.
#[cfg(test)]
pub(super) fn chart_linked_source(
    card: &PublicationCard,
    chart_id: &str,
    cached_content: &std::collections::BTreeMap<String, Vec<u8>>,
) -> Option<String> {
    let source = card.source.trim();
    if source.is_empty() || source.eq_ignore_ascii_case("Tanpa sumber") || source.eq_ignore_ascii_case("Manual") {
        return None;
    }
    let clean = source.replace('\\', "/");
    if !clean.to_ascii_lowercase().ends_with(".csv") {
        return None;
    }
    let bare = clean.strip_prefix("csv/").unwrap_or(&clean);
    let stem = bare.get(..bare.len() - ".csv".len()).unwrap_or(bare);
    // The sheet's own grid dump is not a linked data file.
    if stem.eq_ignore_ascii_case(chart_id.trim()) {
        return None;
    }
    let text = cached_content_bytes(cached_content, &clean)
        .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
        .or_else(|| std::fs::read(&clean).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))?;
    if csv_holds_chart_spec(&text) {
        return None;
    }
    Some(clean)
}

/// The card as the chart renderer should see it when the data comes from the
/// linked CSV: the data table and the column mapping follow that CSV (the same
/// view the Opsi Grafik tab shows), while the card's chart appearance is kept.
#[cfg(test)]
pub(super) fn chart_card_rendered_from_source(
    card: &PublicationCard,
    source: &str,
    cached_content: &std::collections::BTreeMap<String, Vec<u8>>,
) -> Option<PublicationCard> {
    let mut effective = card.clone();
    if effective.chart_raw_data.trim().is_empty() || is_sample_chart_data(&effective.chart_raw_data) {
        load_chart_data_from_source(&mut effective, source, cached_content);
    }
    if effective.chart_raw_data.trim().is_empty() || is_sample_chart_data(&effective.chart_raw_data) {
        return None;
    }
    Some(effective)
}

/// Display name the card editor uses for a chart archetype, from the sheet's
/// alias (`bar`, `line`, `donut`, …) or from an already-display name.
fn chart_type_display_name(value: &str) -> Option<&'static str> {
    let v = value.trim().to_ascii_lowercase();
    if v.is_empty() {
        return None;
    }
    let display = if v.contains("pyramid") || v.contains("piramida") {
        "Population Pyramid (Piramida Penduduk)"
    } else if v.contains("gauge") || v.contains("speedometer") {
        "Gauge / Speedometer Chart"
    } else if v.contains("donut") || v.contains("ring") || v == "pie" {
        "Donut / Ring Chart"
    } else if v.contains("100") {
        "100% Stacked Bar / Column"
    } else if v.contains("combo") || v.contains("dual") {
        "Dual-Axis Combo Chart (Bar + Line)"
    } else if v.contains("spline") || v.contains("smooth") || v.contains("linespline") {
        "Smooth Line Chart (Spline)"
    } else if v.contains("stacked") {
        "Vertical Stacked Bar"
    } else if v.contains("horizontal") || v.contains("hbar") {
        "Horizontal Bar (Ranked)"
    } else if v.contains("area") {
        "Area Chart (Filled)"
    } else if v.contains("line") {
        "Line Chart (Markers)"
    } else if v.contains("bar") || v == "kolom" {
        "Vertical Clustered Bar"
    } else {
        return None;
    };
    Some(display)
}

/// Display name the card editor uses for a value format, from the sheet's alias
/// (`percent`, `idr`, `number`) or from an already-display name.
fn chart_value_format_display(value: &str) -> Option<&'static str> {
    let v = value.trim().to_ascii_lowercase();
    let display = if v.contains("percent") || v.contains("persen") {
        "Percentage (%)"
    } else if v.contains("idr") || v.contains("rupiah") || v.contains("currency") {
        "Currency IDR (Rp)"
    } else if v.contains("number") || v.contains("angka") {
        "Number (1.234,5)"
    } else {
        return None;
    };
    Some(display)
}

fn setting_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "ya" | "on" => Some(true),
        "false" | "0" | "no" | "tidak" | "off" => Some(false),
        _ => None,
    }
}

/// Applies the chart appearance a package or an XLSX chart sheet left on the card.
/// Data columns and rows are deliberately not read here: the page generator takes
/// them from the card's Source CSV.
pub(super) fn apply_chart_appearance_settings(card: &mut PublicationCard) {
    if let Some(value) = card.settings.get("chart_type") {
        if let Some(display) = chart_type_display_name(value) {
            card.chart_type = display.to_string();
        } else if !value.trim().is_empty() {
            card.chart_type = value.trim().to_string();
        }
    }
    if let Some(value) = card.settings.get("chart_value_format") {
        if let Some(display) = chart_value_format_display(value) {
            card.chart_value_format = display.to_string();
        } else if !value.trim().is_empty() {
            card.chart_value_format = value.trim().to_string();
        }
    }
    if let Some(value) = card.settings.get("chart_show_value_labels").and_then(|v| setting_bool(v)) {
        card.chart_show_value_labels = value;
    }
    if let Some(value) = card.settings.get("chart_show_legend").and_then(|v| setting_bool(v)) {
        card.chart_show_legend = value;
    }
    if let Some(value) = card.settings.get("chart_show_grid").and_then(|v| setting_bool(v)) {
        card.chart_show_grid = value;
    }
    if let Some(value) = card.settings.get("chart_max_value_override").map(|v| v.trim()).filter(|v| !v.is_empty()) {
        card.chart_max_value_override = value.to_string();
    }
}

/// Catalog-row file for a chart card. The page generator reads the chart spec and
/// its data from this one CSV.
///
/// Priority:
/// 1. The user's modified / independent chart data on the card (Opsi Grafik):
///    When `card.chart_raw_data` holds custom data (not empty, not sample, and not a spec dump),
///    compile it to a staged CSV using `build_chart_sheet_csv(card)`. The original source
///    CSV file is NEVER modified or overwritten.
/// 2. The linked CSV in the card's Source field:
///    When the card points to a linked data table (e.g. from `data: 03_01L`), load it
///    and stage it without modifying the original source CSV.
/// 3. The XLSX chart sheet's own grid, when ingest produced it AND it holds a chart definition.
/// 4. The card's own data table (Opsi Grafik), for cards without a file (even sample data).
/// 5. Anything else the card names.
#[cfg(test)]
pub(super) fn resolve_chart_catalog_file(
    card: &PublicationCard,
    chart_id: &str,
    stage: &std::path::Path,
    cached_content: &std::collections::BTreeMap<String, Vec<u8>>,
) -> String {
    let staged = |rel: &str| -> String { stage.join(rel.replace('\\', "/")).to_string_lossy().into_owned() };

    // 1. The user's modified / independent data on the card (Opsi Grafik).
    if !card.chart_raw_data.trim().is_empty() && !is_sample_chart_data(&card.chart_raw_data) && !csv_holds_chart_spec(&card.chart_raw_data) {
        let p = stage.join(format!("csv/{chart_id}_from_data.csv"));
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if std::fs::write(&p, build_chart_sheet_csv(card)).is_ok() {
            return p.to_string_lossy().into_owned();
        }
    }

    // 2. The linked CSV in the card's Source field is the chart's data source.
    if let Some(source) = chart_linked_source(card, chart_id, cached_content)
        && let Some(effective) = chart_card_rendered_from_source(card, &source, cached_content)
    {
        let p = stage.join(format!("csv/{chart_id}_from_source.csv"));
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if std::fs::write(&p, build_chart_sheet_csv(&effective)).is_ok() {
            return p.to_string_lossy().into_owned();
        }
    }

    // 3. The XLSX chart sheet's own grid, when ingest produced it AND it holds a chart definition.
    let own_csv_path = format!("csv/{chart_id}.csv");
    if let Some(bytes) = cached_content_bytes(cached_content, &own_csv_path) {
        let text = String::from_utf8_lossy(bytes);
        if csv_holds_chart_spec(&text) {
            return staged(&own_csv_path);
        }
    }
    let bare_csv_path = format!("{chart_id}.csv");
    if let Some(bytes) = cached_content_bytes(cached_content, &bare_csv_path) {
        let text = String::from_utf8_lossy(bytes);
        if csv_holds_chart_spec(&text) {
            return staged(&bare_csv_path);
        }
    }

    // 4. The card's own data table (Opsi Grafik), for cards without a file (even sample data).
    if !card.chart_raw_data.trim().is_empty() {
        let p = stage.join(format!("csv/{chart_id}.csv"));
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if std::fs::write(&p, build_chart_sheet_csv(card)).is_ok() {
            return p.to_string_lossy().into_owned();
        }
    }

    // 5. Anything else the card names.
    if cached_content_bytes(cached_content, &card.source).is_some() {
        return staged(&card.source);
    }
    chart_id.to_string()
}

pub(super) fn auto_detect_chart_columns(card: &mut PublicationCard) {
    let delim = crate::dock::pubgen::csv::detect_delimiter(&card.chart_raw_data);
    let grid = crate::dock::pubgen::csv::parse_csv_content_with_delim(&card.chart_raw_data, delim);
    let Some(header_row) = grid.first() else { return };
    let headers: Vec<String> = header_row.iter().map(|c| c.trim().to_lowercase()).collect();

    let mut cat_idx = 0;
    let mut found_cat = false;
    for (idx, h) in headers.iter().enumerate() {
        let col_letter = crate::dock::pubgen::charts::spec::index_to_col_letter(idx);
        if matches!(h.as_str(), "nmdesa" | "desa" | "village" | "kecamatan" | "wilayah" | "category" | "kategori" | "tahun" | "year") {
            card.chart_category_col = col_letter;
            cat_idx = idx;
            found_cat = true;
            break;
        }
    }
    if !found_cat {
        card.chart_category_col = "A".into();
    }

    let mut series_indices = Vec::new();
    for (idx, h) in headers.iter().enumerate() {
        if idx == cat_idx {
            continue;
        }
        if matches!(h.as_str(), "title" | "judul" | "title_en" | "judul_en" | "id" | "code") {
            continue;
        }
        series_indices.push(idx);
    }

    if let Some(&s1) = series_indices.first() {
        card.chart_series_1_col = crate::dock::pubgen::charts::spec::index_to_col_letter(s1);
        if let Some(lbl) = header_row.get(s1) {
            let trimmed = lbl.trim();
            if !trimmed.is_empty() {
                card.chart_series_1_label_id = trimmed.to_string();
            }
        }
    }

    if let Some(&s2) = series_indices.get(1) {
        card.chart_series_2_enabled = true;
        card.chart_series_2_col = crate::dock::pubgen::charts::spec::index_to_col_letter(s2);
        if let Some(lbl) = header_row.get(s2) {
            let trimmed = lbl.trim();
            if !trimmed.is_empty() {
                card.chart_series_2_label_id = trimmed.to_string();
            }
        }
    } else {
        card.chart_series_2_enabled = false;
    }

    if let Some(&s3) = series_indices.get(2) {
        card.chart_series_3_enabled = true;
        card.chart_series_3_col = crate::dock::pubgen::charts::spec::index_to_col_letter(s3);
        if let Some(lbl) = header_row.get(s3) {
            let trimmed = lbl.trim();
            if !trimmed.is_empty() {
                card.chart_series_3_label_id = trimmed.to_string();
            }
        }
    } else {
        card.chart_series_3_enabled = false;
    }

    if let Some(row1_cells) = grid.get(1) {
        if let Some(t_idx) = headers.iter().position(|h| h == "title" || h == "judul")
            && let Some(t_val) = row1_cells.get(t_idx).map(|c| c.trim())
            && !t_val.is_empty()
            && (card.title.is_empty() || card.title.starts_with("Grafik Baru") || card.title.starts_with("Objek Grafik"))
        {
            card.title = t_val.to_string();
        }
        if let Some(te_idx) = headers.iter().position(|h| h == "title_en" || h == "judul_en")
            && let Some(te_val) = row1_cells.get(te_idx).map(|c| c.trim())
            && !te_val.is_empty()
            && card.title_en.is_empty()
        {
            card.title_en = te_val.to_string();
        }
        card.chart_data_start_row = 2;
        card.chart_data_end_row = grid.len();
    }
}

#[cfg(test)]
pub(super) fn build_chart_sheet_csv(card: &PublicationCard) -> String {
    let delim = crate::dock::pubgen::csv::detect_delimiter(&card.chart_raw_data);
    let mut lines = Vec::new();
    let binding = card.chart_type.to_lowercase();
    let ct = match binding.as_str() {
        "vertical clustered bar" | "clustered bar" | "bar" => "bar_clustered",
        "vertical stacked bar" | "stacked bar" => "bar_stacked",
        "100% stacked bar / column" | "100% stacked bar" | "stacked100" => "barstacked100",
        "horizontal bar (ranked)" | "horizontal bar" | "hbar" => "horizontal_bar",
        "line chart (markers)" | "line" => "line",
        "smooth line chart (spline)" | "spline line" | "spline" => "linespline",
        "dual-axis combo (bar + line)" | "dual-axis combo chart (bar + line)" | "combo" => "combodualaxis",
        "area chart (filled)" | "area" => "area",
        "donut / ring chart" | "donut" | "pie" => "donut",
        "population pyramid (piramida penduduk)" | "population pyramid" | "pyramid" => "population_pyramid",
        "gauge / speedometer chart" | "gauge" => "gauge",
        other => other,
    };
    lines.push(format!("chart_type{delim}{ct}"));
    if !card.title.is_empty() {
        lines.push(format!("title{delim}{}", crate::dock::pubgen::excel::escape_csv_field(&card.title)));
    }
    let eff_title_en =
        if !card.title_en.is_empty() { card.title_en.as_str() } else { card.settings.get("title_en").map(String::as_str).unwrap_or("") };
    if !eff_title_en.is_empty() {
        lines.push(format!("title_en{delim}{}", crate::dock::pubgen::excel::escape_csv_field(eff_title_en)));
    }
    let cat_col = if card.chart_category_col.is_empty() { "A" } else { &card.chart_category_col };
    lines.push(format!("category_col{delim}{cat_col}"));
    let s1_col = if card.chart_series_1_col.is_empty() { "B" } else { &card.chart_series_1_col };
    lines.push(format!("series_1_col{delim}{s1_col}"));
    if !card.chart_series_1_label_id.is_empty() {
        lines.push(format!("series_1_label{delim}{}", crate::dock::pubgen::excel::escape_csv_field(&card.chart_series_1_label_id)));
    }
    if !card.chart_series_1_label_en.is_empty() {
        lines.push(format!("series_1_label_en{delim}{}", crate::dock::pubgen::excel::escape_csv_field(&card.chart_series_1_label_en)));
    }
    if card.chart_series_2_enabled && !card.chart_series_2_col.is_empty() {
        lines.push(format!("series_2_col{delim}{}", card.chart_series_2_col));
        if !card.chart_series_2_label_id.is_empty() {
            lines.push(format!("series_2_label{delim}{}", crate::dock::pubgen::excel::escape_csv_field(&card.chart_series_2_label_id)));
        }
        if !card.chart_series_2_label_en.is_empty() {
            lines.push(format!("series_2_label_en{delim}{}", crate::dock::pubgen::excel::escape_csv_field(&card.chart_series_2_label_en)));
        }
    }
    if card.chart_series_3_enabled && !card.chart_series_3_col.is_empty() {
        lines.push(format!("series_3_col{delim}{}", card.chart_series_3_col));
        if !card.chart_series_3_label_id.is_empty() {
            lines.push(format!("series_3_label{delim}{}", crate::dock::pubgen::excel::escape_csv_field(&card.chart_series_3_label_id)));
        }
        if !card.chart_series_3_label_en.is_empty() {
            lines.push(format!("series_3_label_en{delim}{}", crate::dock::pubgen::excel::escape_csv_field(&card.chart_series_3_label_en)));
        }
    }
    let fmt = match card.chart_value_format.as_str() {
        "Percentage (%)" => "percent",
        "Currency IDR (Rp)" => "idr",
        _ => "number",
    };
    lines.push(format!("value_format{delim}{fmt}"));
    lines.push(format!("show_value_labels{delim}{}", card.chart_show_value_labels));
    lines.push(format!("show_legend{delim}{}", card.chart_show_legend));
    lines.push(format!("show_grid{delim}{}", card.chart_show_grid));
    if !card.chart_max_value_override.is_empty() {
        lines.push(format!("max_value{delim}{}", card.chart_max_value_override));
    }
    let base_header_count = lines.len() + 3;
    let data_start = base_header_count + card.chart_data_start_row.saturating_sub(1);
    let data_end = base_header_count + card.chart_data_end_row.saturating_sub(1);
    lines.push(format!("data_start_row{delim}{data_start}"));
    lines.push(format!("data_end_row{delim}{data_end}"));
    lines.push(String::new());
    lines.push(card.chart_raw_data.clone());
    lines.join("\n")
}

/// Syncs a card's native `NarrativeDoc` or `FragmentDoc` into `cached_content` / `content_files`
/// as an in-memory RTF payload so compilation works with zero `.rtf` files on disk.
#[cfg(test)]
pub(crate) fn sync_native_narrative_to_cache(
    card: &mut PublicationCard,
    cached_content: &mut std::sync::Arc<std::collections::BTreeMap<String, Vec<u8>>>,
    content_files: &mut Vec<ContentItem>,
) {
    let bytes = if let Some(doc) = &card.narrative_doc {
        pubgen_core::narrative_to_rtf(doc, false)
    } else if let Some(frag) = &card.fragment_doc {
        pubgen_core::fragment_to_rtf(frag)
    } else {
        return;
    };
    let target = if !card.source.is_empty() && card.source != "Tanpa sumber" && card.source != "Manual" {
        card.source.clone()
    } else {
        let stem = if card.chapter_id.trim().is_empty() { format!("N{:02}", card.page) } else { card.chapter_id.trim().to_string() };
        let path = format!("rtf/{stem}.rtf");
        card.source = path.clone();
        path
    };
    let size = bytes.len();
    std::sync::Arc::make_mut(cached_content).insert(target.clone(), bytes);
    if let Some(item) = content_files.iter_mut().find(|f| f.path == target) {
        item.size_bytes = size;
    } else {
        content_files.push(ContentItem { path: target, size_bytes: size });
    }
}

/// Syncs a card's native `TableData` into `cached_content` / `content_files` as CSV bytes
/// so compilation and AI translation work with zero `.xlsx` files on disk.
#[cfg(test)]
pub(crate) fn sync_native_table_to_cache(
    card: &mut PublicationCard,
    cached_content: &mut std::sync::Arc<std::collections::BTreeMap<String, Vec<u8>>>,
    content_files: &mut Vec<ContentItem>,
) {
    let Some(table) = &card.table_data else {
        return;
    };
    let Ok(bytes) = table.to_csv_bytes() else {
        return;
    };
    let target = if !card.source.is_empty() && card.source != "Tanpa sumber" && card.source != "Manual" {
        card.source.clone()
    } else {
        let stem = if card.chapter_id.trim().is_empty() { format!("T{:02}", card.page) } else { card.chapter_id.trim().to_string() };
        let path = format!("csv/{stem}.csv");
        card.source = path.clone();
        path
    };
    let size = bytes.len();
    std::sync::Arc::make_mut(cached_content).insert(target.clone(), bytes);
    if let Some(item) = content_files.iter_mut().find(|f| f.path == target) {
        item.size_bytes = size;
    } else {
        content_files.push(ContentItem { path: target, size_bytes: size });
    }
}

pub(super) fn render_chart_options_form(
    app: &mut DesignApp,
    ui: &mut Ui,
    card: &mut PublicationCard,
    cached_content: &std::collections::BTreeMap<String, Vec<u8>>,
    t: &Tokens,
    lang: &str,
) {
    egui::Frame::NONE
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.field_border))
        .corner_radius(CornerRadius::same(t.radius))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            ui.label(
                RichText::new(crate::i18n::tr(lang, "Chart Visualisation Settings (Vector Engine & Data Mapping):"))
                    .font(semibold(11.0))
                    .color(t.text_strong),
            );

            // Section 1: Archetype selection
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::i18n::tr(lang, "Chart Archetype:")).font(semibold(11.0)));
                crate::widgets::ComboBox::from_id_salt("chart_archetype_select").selected_text(&card.chart_type).width(260.0).show_ui(ui, |ui| {
                    for (ct_val, ct_display) in [
                        ("Line Chart (Markers)", "Line Chart (Markers)"),
                        ("Smooth Line Chart (Spline)", "Smooth Line Chart (Spline)"),
                        ("Vertical Clustered Bar", "Vertical Clustered Bar"),
                        ("Vertical Stacked Bar", "Vertical Stacked Bar"),
                        ("100% Stacked Bar / Column", "100% Stacked Bar / Column"),
                        ("Dual-Axis Combo (Bar + Line)", "Dual-Axis Combo (Bar + Line)"),
                        ("Horizontal Bar (Ranked)", "Horizontal Bar (Ranked)"),
                        ("Area Chart (Filled)", "Area Chart (Filled)"),
                        ("Donut / Ring Chart", "Donut / Ring Chart"),
                        ("Population Pyramid (Piramida Penduduk)", "Population Pyramid (Piramida Penduduk)"),
                        ("Gauge / Speedometer Chart", "Gauge / Speedometer Chart"),
                    ] {
                        if ui.selectable_label(card.chart_type == ct_val || card.chart_type == ct_display, ct_display).clicked() {
                            card.chart_type = ct_val.into();
                        }
                    }
                });
            });

            // Section 2: Data Range & Columns
            ui.separator();
            ui.label(RichText::new(crate::i18n::tr(lang, "Data Columns & Rows:")).font(semibold(11.0)).color(t.text_strong));
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::i18n::tr(lang, "Category Col:")).font(FontId::proportional(11.0)).color(t.text));
                ui.add_sized([40.0, 20.0], egui::TextEdit::singleline(&mut card.chart_category_col));

                ui.add_space(8.0);
                ui.label(RichText::new(crate::i18n::tr(lang, "Rows:")).font(FontId::proportional(11.0)).color(t.text));
                ui.add(egui::DragValue::new(&mut card.chart_data_start_row).range(1..=1000).prefix("Start: "));
                ui.add(egui::DragValue::new(&mut card.chart_data_end_row).range(1..=1000).prefix("End: "));
            });

            // Series 1
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::i18n::tr(lang, "Series 1:")).font(semibold(11.0)).color(t.text_strong));
                ui.label(RichText::new(crate::i18n::tr(lang, "Col:")).font(FontId::proportional(11.0)).color(t.text_dim));
                ui.add_sized([30.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_1_col));
                ui.label(RichText::new(crate::i18n::tr(lang, "Label (ID):")).font(FontId::proportional(11.0)).color(t.text_dim));
                ui.add_sized([100.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_1_label_id));
                ui.label(RichText::new(crate::i18n::tr(lang, "Label (EN):")).font(FontId::proportional(11.0)).color(t.text_dim));
                ui.add_sized([100.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_1_label_en));
            });

            // Series 2 & 3 with archetype adaptations
            let is_gauge = card.chart_type.to_lowercase().contains("gauge");
            let is_donut = card.chart_type.to_lowercase().contains("donut") || card.chart_type.to_lowercase().contains("pie");
            let is_pyramid = card.chart_type.to_lowercase().contains("pyramid") || card.chart_type.to_lowercase().contains("piramida");

            if is_gauge {
                ui.label(
                    RichText::new(crate::i18n::tr(lang, "ℹ Gauge charts only fit 1 category and 1 data series."))
                        .font(FontId::proportional(11.0))
                        .color(t.text_dim),
                );
            } else if is_donut {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut card.chart_series_2_enabled, "Series 2 (second ring):");
                    if card.chart_series_2_enabled {
                        ui.label(RichText::new(crate::i18n::tr(lang, "Col:")).font(FontId::proportional(11.0)).color(t.text_dim));
                        ui.add_sized([30.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_2_col));
                        ui.label(RichText::new(crate::i18n::tr(lang, "Label (ID):")).font(FontId::proportional(11.0)).color(t.text_dim));
                        ui.add_sized([100.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_2_label_id));
                        ui.label(RichText::new(crate::i18n::tr(lang, "Label (EN):")).font(FontId::proportional(11.0)).color(t.text_dim));
                        ui.add_sized([100.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_2_label_en));
                    }
                });
                ui.label(
                    RichText::new(crate::i18n::tr(lang, "ℹ Donut charts fit up to 2 data series: one ring per series."))
                        .font(FontId::proportional(11.0))
                        .color(t.text_dim),
                );
            } else if is_pyramid {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut card.chart_series_2_enabled, "Series 2 (Female / Perempuan):");
                    if card.chart_series_2_enabled {
                        ui.label(RichText::new(crate::i18n::tr(lang, "Col:")).font(FontId::proportional(11.0)).color(t.text_dim));
                        ui.add_sized([30.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_2_col));
                        ui.label(RichText::new(crate::i18n::tr(lang, "Label (ID):")).font(FontId::proportional(11.0)).color(t.text_dim));
                        ui.add_sized([100.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_2_label_id));
                        ui.label(RichText::new(crate::i18n::tr(lang, "Label (EN):")).font(FontId::proportional(11.0)).color(t.text_dim));
                        ui.add_sized([100.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_2_label_en));
                    }
                });
                ui.label(
                    RichText::new(crate::i18n::tr(lang, "ℹ Population pyramid: Series 1 = Male (Laki-laki), Series 2 = Female (Perempuan)."))
                        .font(FontId::proportional(11.0))
                        .color(t.text_dim),
                );
            } else {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut card.chart_series_2_enabled, crate::i18n::tr(lang, "Series 2:"));
                    if card.chart_series_2_enabled {
                        ui.label(RichText::new(crate::i18n::tr(lang, "Col:")).font(FontId::proportional(11.0)).color(t.text_dim));
                        ui.add_sized([30.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_2_col));
                        ui.label(RichText::new(crate::i18n::tr(lang, "Label (ID):")).font(FontId::proportional(11.0)).color(t.text_dim));
                        ui.add_sized([100.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_2_label_id));
                        ui.label(RichText::new(crate::i18n::tr(lang, "Label (EN):")).font(FontId::proportional(11.0)).color(t.text_dim));
                        ui.add_sized([100.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_2_label_en));
                    }
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut card.chart_series_3_enabled, crate::i18n::tr(lang, "Series 3:"));
                    if card.chart_series_3_enabled {
                        ui.label(RichText::new(crate::i18n::tr(lang, "Col:")).font(FontId::proportional(11.0)).color(t.text_dim));
                        ui.add_sized([30.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_3_col));
                        ui.label(RichText::new(crate::i18n::tr(lang, "Label (ID):")).font(FontId::proportional(11.0)).color(t.text_dim));
                        ui.add_sized([100.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_3_label_id));
                        ui.label(RichText::new(crate::i18n::tr(lang, "Label (EN):")).font(FontId::proportional(11.0)).color(t.text_dim));
                        ui.add_sized([100.0, 20.0], egui::TextEdit::singleline(&mut card.chart_series_3_label_en));
                    }
                });
            }

            // Section 3: Formatting & Display Options
            ui.separator();
            ui.label(RichText::new(crate::i18n::tr(lang, "Formatting & Display Options:")).font(semibold(11.0)).color(t.text_strong));
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::i18n::tr(lang, "Value Format:")).font(FontId::proportional(11.0)).color(t.text));
                crate::widgets::ComboBox::from_id_salt("chart_val_fmt_select").selected_text(&card.chart_value_format).width(160.0).show_ui(
                    ui,
                    |ui| {
                        for fmt_label in ["Number (1.234,5)", "Percentage (%)", "Currency IDR (Rp)"] {
                            if ui.selectable_label(card.chart_value_format == fmt_label, fmt_label).clicked() {
                                card.chart_value_format = fmt_label.into();
                            }
                        }
                    },
                );

                ui.add_space(8.0);
                ui.label(RichText::new(crate::i18n::tr(lang, "Max Override:")).font(FontId::proportional(11.0)).color(t.text_dim));
                ui.add_sized([50.0, 20.0], egui::TextEdit::singleline(&mut card.chart_max_value_override).hint_text("Auto"));
            });

            ui.horizontal(|ui| {
                ui.checkbox(&mut card.chart_show_value_labels, crate::i18n::tr(lang, "Show Value Labels"));
                ui.checkbox(&mut card.chart_show_legend, crate::i18n::tr(lang, "Show Legend"));
                ui.checkbox(&mut card.chart_show_grid, crate::i18n::tr(lang, "Show Gridlines"));
            });

            // Section 4: Data Table (CSV / TSV)
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::i18n::tr(lang, "Data Table (CSV / TSV):")).font(semibold(11.0)).color(t.text_strong));
                if crate::widgets::action_button(ui, crate::i18n::tr(lang, "Reset Sample Data"), "", 0.0, 24.0, false, true).clicked() {
                    card.chart_raw_data = crate::dock::pubgen::charts::dialog::DEFAULT_SAMPLE_CSV.to_string();
                    card.chart_data_start_row = 2;
                    card.chart_data_end_row = 6;
                }
                if !card.source.is_empty()
                    && card.source != "Tanpa sumber"
                    && card.source != "Manual"
                    && crate::widgets::action_button(ui, crate::i18n::tr(lang, "Reload From Source"), "", 0.0, 24.0, false, true).clicked()
                {
                    let src = card.source.clone();
                    load_chart_data_from_source(card, &src, cached_content);
                }
                if crate::widgets::action_button(ui, crate::i18n::tr(lang, "Auto-Detect Columns"), "", 0.0, 24.0, false, true).clicked() {
                    auto_detect_chart_columns(card);
                }
            });

            ui.horizontal(|ui| {
                ui.selectable_value(&mut card.chart_csv_grid_preview, true, crate::i18n::tr(lang, "Preview"));
                ui.selectable_value(&mut card.chart_csv_grid_preview, false, crate::i18n::tr(lang, "Edit"));
            });

            if card.chart_csv_grid_preview {
                let raw_hash = {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    card.chart_raw_data.hash(&mut h);
                    h.finish()
                };
                let csv_cache_id = egui::Id::unique("pubgen_chart_card_csv_preview_cache");
                let grid: std::sync::Arc<Vec<Vec<String>>> = ui
                    .ctx()
                    .data(|d| d.get_temp::<(usize, u64, std::sync::Arc<Vec<Vec<String>>>)>(csv_cache_id))
                    .filter(|(len, h, _)| *len == card.chart_raw_data.len() && *h == raw_hash)
                    .map(|(_, _, g)| g)
                    .unwrap_or_else(|| {
                        let delim = crate::dock::pubgen::csv::detect_delimiter(&card.chart_raw_data);
                        let parsed = std::sync::Arc::new(crate::dock::pubgen::csv::parse_csv_content_with_delim(&card.chart_raw_data, delim));
                        ui.ctx().data_mut(|d| d.insert_temp(csv_cache_id, (card.chart_raw_data.len(), raw_hash, std::sync::Arc::clone(&parsed))));
                        parsed
                    });
                if !grid.is_empty() {
                    egui::ScrollArea::both().id_salt("pubgen_chart_card_csv_preview").max_height(140.0).show(ui, |ui| {
                        egui::Grid::new("pubgen_chart_card_csv_preview_grid").striped(true).spacing([12.0, 2.0]).show(ui, |ui| {
                            for (r, row) in grid.iter().take(100).enumerate() {
                                let header_rows = card.chart_data_start_row.saturating_sub(1);
                                let row_number = r.checked_sub(header_rows).map(|v| v + 1);
                                let is_data = row_number.is_some();
                                ui.label(
                                    RichText::new(row_number.map(|n| n.to_string()).unwrap_or_default()).monospace().size(11.0).color(t.text_dim),
                                );
                                for (c, cell) in row.iter().enumerate() {
                                    let text = RichText::new(cell).monospace().size(11.0);
                                    let text = if !is_data {
                                        text.strong().color(t.text_strong)
                                    } else if c == 0 {
                                        text.strong().color(t.text)
                                    } else {
                                        text.color(t.text)
                                    };
                                    ui.label(text);
                                }
                                ui.end_row();
                            }
                        });
                    });
                    if grid.len() > 100 {
                        ui.label(
                            RichText::new(crate::i18n::tr(lang, "(Showing 100 of {} data rows)").replacen("{}", &grid.len().to_string(), 1))
                                .font(FontId::proportional(11.0))
                                .color(t.text_dim),
                        );
                    }
                }
            } else {
                egui::ScrollArea::vertical().id_salt("pubgen_chart_card_csv_edit_scroll").max_height(140.0).show(ui, |ui| {
                    ui.add_sized([ui.available_width(), 130.0], egui::TextEdit::multiline(&mut card.chart_raw_data).code_editor());
                });
            }

            // Section 5: Optional Raster Image Fallback
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::i18n::tr(lang, "Raster Image Fallback (Optional):")).font(semibold(11.0)).color(t.text_dim));
                let edit = ui.add(egui::TextEdit::singleline(&mut card.chart_image).desired_width(200.0).hint_text("images/chart.png"));
                if edit.changed() && !card.chart_image.is_empty() {
                    card.source = card.chart_image.clone();
                }
                if crate::widgets::action_button(ui, crate::i18n::tr(lang, "Browse…"), "", 0.0, 24.0, false, true).clicked() {
                    let ctx = ui.ctx().clone();
                    let _ = app.ask_open("image", crate::app::file_dialogs::Bound::App, move |_app, path| {
                        let mut st = get_state(&ctx);
                        if let Some(idx) = st.editing_card_idx
                            && let Some(c) = st.cards.get_mut(idx)
                        {
                            c.chart_image = path.clone();
                            c.source = path;
                        }
                        set_state(&ctx, st);
                        ctx.request_repaint();
                        Ok(serde_json::Value::Null)
                    });
                }
            });
        });
}

pub(super) fn render_card_edit_modal(app: &mut DesignApp, ctx: &egui::Context, state: &mut OrchestratorWorkspaceState, t: &Tokens, lang: &str) {
    let Some(idx) = state.editing_card_idx else { return };
    if idx >= state.cards.len() {
        state.editing_card_idx = None;
        state.card_delete_confirm = false;
        return;
    }

    let is_bilingual = state.doc_language.to_lowercase().contains("bilingual")
        || state.doc_language.to_lowercase().contains("dwibahasa")
        || state.doc_language.eq_ignore_ascii_case("indonesian-english")
        || state.doc_language.eq_ignore_ascii_case("indo-english")
        || (state.doc_language.to_lowercase().contains("indonesia") && state.doc_language.to_lowercase().contains("english"));
    let is_english = state.doc_language.to_lowercase().contains("english") || state.doc_language.to_lowercase().contains("inggris");
    let show_title_en = is_bilingual || is_english;

    let mut close = false;
    let mut delete_card = false;
    let mut duplicate_card = false;
    let mut move_prev = false;
    let mut move_next = false;
    let mut insert_before = false;
    let mut insert_after = false;
    let mut apply_all_tables = false;
    let mut open_in_workbook_sheet: Option<(String, pubgen_core::SheetKind, String, String)> = None;

    let page_num = state.cards[idx].page;
    let is_newly_opened = state.last_editing_card_idx != Some(idx);
    state.last_editing_card_idx = Some(idx);

    if is_newly_opened {
        let card = &mut state.cards[idx];
        if card.kind == CardKind::Chart
            && !card.source.is_empty()
            && card.source != "Tanpa sumber"
            && card.source != "Manual"
            && (card.chart_raw_data.trim().is_empty() || is_sample_chart_data(&card.chart_raw_data))
        {
            let src = card.source.clone();
            load_chart_data_from_source(card, &src, &state.cached_content);
        }
        let card = &state.cards[idx];
        if card.kind != CardKind::Cover {
            crate::dock::pubgen::with_state(ctx, |pubgen_st| {
                if card.hf_enabled && !card.hf_style.is_empty() {
                    pubgen_st.hf_initialized = true;
                    pubgen_st.hf_style = card.hf_style.clone();
                    pubgen_st.hf_sided = card.hf_sided;
                    pubgen_st.hf_header_single = card.hf_header_single.clone();
                    pubgen_st.hf_header_left = card.hf_header_left.clone();
                    pubgen_st.hf_header_right = card.hf_header_right.clone();
                    pubgen_st.hf_footer_single = card.hf_footer_single.clone();
                    pubgen_st.hf_footer_left = card.hf_footer_left.clone();
                    pubgen_st.hf_footer_right = card.hf_footer_right.clone();
                    pubgen_st.hf_header_rule = card.hf_header_rule;
                    pubgen_st.hf_footer_rule = card.hf_footer_rule;
                    pubgen_st.hf_header_offset = card.hf_header_offset;
                    pubgen_st.hf_footer_offset = card.hf_footer_offset;
                }
                let doc_page = app.session.active().map(|a| super::compile_modals::resolve_card_doc_page(&a.doc, card)).unwrap_or_else(|| card.page.max(1));
                pubgen_st.hf_scope = if card.hf_scope_forward { 4 } else { 3 };
                pubgen_st.hf_scope_start = doc_page;
                pubgen_st.hf_scope_end = doc_page;
            });
        } else {
            crate::dock::pubgen::with_state(ctx, |pubgen_st| {
                sync_card_to_pubgen_state(card, state, pubgen_st);
            });
        }
    }

    let modal_w = 600.0f32;
    let available_h = (ctx.content_rect().height() - 80.0).max(200.0);
    let max_modal_h = 680.0f32.min(available_h);
    let scroll_h = max_modal_h - 90.0;
    let content_w = modal_w - 24.0;

    let mut switch_to_chart_tab = false;

    egui::Window::new(format!("{} — {} {}", crate::i18n::tr(lang, "Edit Publication Card"), crate::i18n::tr(lang, "Pg."), page_num))
        .collapsible(false)
        .resizable(false)
        .min_width(modal_w)
        .max_width(modal_w)
        .default_width(modal_w)
        .pivot(Align2::CENTER_CENTER)
        .default_pos(ctx.content_rect().center())
        .show(ctx, |ui| {
            ui.set_width(content_w);
            ui.set_max_width(content_w);
            let card = &mut state.cards[idx];
            ui.spacing_mut().item_spacing = vec2(6.0, 8.0);

            // Modal Header
            ui.horizontal(|ui| {
                ui.label(RichText::new(card.kind.icon()).size(18.0));
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(format!("{} {}", card.kind.label(lang), if card.scope_new_page {
                            crate::i18n::tr(lang, "(New Page)")
                        } else {
                            crate::i18n::tr(lang, "(New Object)")
                        }))
                            .font(semibold(12.0))
                            .color(t.text_strong),
                    );
                    ui.label(
                        RichText::new(
                            crate::i18n::tr(lang, "Page {p} · Layout: {l}")
                                .replace("{p}", &card.page.to_string())
                                .replace(
                                    "{l}",
                                    if state.page_layout_facing {
                                        crate::i18n::tr(lang, "Double-Page (Facing Spreads)")
                                    } else {
                                        crate::i18n::tr(lang, "Single-Page")
                                    },
                                ),
                        )
                        .font(FontId::proportional(11.0))
                        .color(t.text_dim),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close_btn = crate::widgets::action_button(ui, "x", "", 22.0, 22.0, false, true);
                    close_btn.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::tr(lang, "Close")));
                    if close_btn.clicked() {
                        close = true;
                    }
                });
            });

            ui.separator();

            // Unified Tab Bar (Matching InDesign-style Right Dock Tabs)
            let tab_bar_height = DOCK_TAB_H;
            let mut tabs = vec![CardEditTab::KontenSumber];
            if card.kind == CardKind::Chart {
                tabs.push(CardEditTab::OpsiGrafik);
            }
            tabs.push(CardEditTab::TataLetakSeksi);
            if card.kind != CardKind::Cover {
                tabs.push(CardEditTab::HeaderFooter);
            }
            if !tabs.contains(&state.card_edit_tab) {
                state.card_edit_tab = CardEditTab::KontenSumber;
            }

            let tab_count = tabs.len() as f32;
            let tab_w = (content_w / tab_count).floor();

            let (strip, _) = ui.allocate_exact_size(vec2(content_w, tab_bar_height), Sense::hover());
            ui.painter().rect_filled(strip, 0.0, t.tab_strip);

            for (i, &tab) in tabs.iter().enumerate() {
                let tab_x = strip.min.x + (i as f32) * tab_w;
                let this_tab_w = if i == tabs.len() - 1 {
                    (strip.max.x - tab_x).max(0.0)
                } else {
                    tab_w
                };
                let tab_rect = Rect::from_min_size(pos2(tab_x, strip.min.y), vec2(this_tab_w, tab_bar_height));
                let is_selected = state.card_edit_tab == tab;
                let label = match tab {
                    CardEditTab::KontenSumber => crate::i18n::tr(lang, "Content & Source"),
                    CardEditTab::OpsiGrafik => crate::i18n::tr(lang, "Chart Options"),
                    CardEditTab::TataLetakSeksi => crate::i18n::tr(lang, "Layout & Section"),
                    CardEditTab::HeaderFooter => crate::i18n::tr(lang, "Header & Footer"),
                };
                let resp = ui.interact(tab_rect, ui.scope_id().with(("card_tab", i)), Sense::click())
                    .on_hover_text(label);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, is_selected, label));
                if is_selected {
                    ui.painter().rect_filled(tab_rect, 0.0, t.panel);
                    ui.painter().line_segment([tab_rect.left_top(), tab_rect.left_bottom()], Stroke::new(1.0, t.border));
                    ui.painter().line_segment([tab_rect.right_top(), tab_rect.right_bottom()], Stroke::new(1.0, t.border));
                } else {
                    if resp.hovered() {
                        ui.painter().rect_filled(tab_rect, 0.0, t.hover);
                    }
                    ui.painter().line_segment([tab_rect.left_bottom(), tab_rect.right_bottom()], Stroke::new(1.0, t.border));
                }
                ui.painter().text(
                    tab_rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(DOCK_TAB_LABEL),
                    if is_selected { t.text_strong } else { t.text_dim },
                );
                if resp.clicked() {
                    state.card_edit_tab = tab;
                }
            }

            ui.add_space(2.0);

            egui::ScrollArea::vertical()
                .max_width(content_w)
                .max_height(scroll_h - tab_bar_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.set_width(content_w);
                    ui.set_max_width(content_w);

                    match state.card_edit_tab {
                        CardEditTab::KontenSumber => {
                            // Section 1: Cakupan & Jenis Konten (Scope & Content Type)
                            egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.field_border)).corner_radius(CornerRadius::same(t.radius)).inner_margin(Margin::same(8)).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(crate::i18n::tr(lang, "Scope:")).font(semibold(11.0)).color(t.text_strong));
                                    let is_np = card.scope_new_page;
                                    if ui.selectable_label(is_np, crate::i18n::tr(lang, "New Page")).clicked() {
                                        card.scope_new_page = true;
                                        card.tag2 = "New Page".into();
                                    }
                                    if ui.selectable_label(!is_np, crate::i18n::tr(lang, "New Object")).clicked() {
                                        card.scope_new_page = false;
                                        card.tag2 = "New Object".into();
                                    }
                                });

                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(crate::i18n::tr(lang, "Content Type:")).font(semibold(11.0)).color(t.text_strong));
                                    crate::widgets::ComboBox::from_id_salt("card_edit_kind_select")
                                        .selected_text(format!("{} {}", card.kind.icon(), card.kind.label(lang)))
                                        .width(180.0)
                                        .show_ui(ui, |ui| {
                                            for k in CardKind::ALL {
                                                if ui.selectable_label(card.kind == k, format!("{} {}", k.icon(), k.label(lang))).clicked() {
                                                    card.kind = k;
                                                    card.tag1 = k.default_tag().into();
                                                }
                                            }
                                        });
                                });
                            });

                            // Section 2: Identitas & Sumber Data (Identity & Binding)
                            if card.kind != CardKind::Cover {
                                egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.field_border)).corner_radius(CornerRadius::same(t.radius)).inner_margin(Margin::same(8)).show(ui, |ui| {
                                    ui.label(RichText::new(crate::i18n::tr(lang, "Publication Title")).font(semibold(11.0)).color(t.text_strong));
                                    ui.add_sized([ui.available_width(), 22.0], egui::TextEdit::singleline(&mut card.title));

                                    if show_title_en {
                                        ui.label(RichText::new(crate::i18n::tr(lang, "Title EN:")).font(semibold(11.0)).color(t.text_strong));
                                        ui.add_sized([ui.available_width(), 22.0], egui::TextEdit::singleline(&mut card.title_en));
                                        // T8: is this English an unreviewed AI draft or a human decision?
                                        if let Some(label) = crate::dock::pubgen::translate_stage::badge_label(&state.tm, &card.title) {
                                            let reviewed = label == "Reviewed";
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(label)
                                                        .font(FontId::proportional(11.0))
                                                        .color(if reviewed { t.success } else { t.accent }),
                                                );
                                                if !reviewed && crate::widgets::action_button(ui, crate::i18n::tr(lang, "Accept"), "", 0.0, 24.0, false, true).clicked()
                                                    && state.tm.promote(&card.title) {
                                                        state.is_dirty = true;
                                                    }
                                            });
                                        }
                                    }

                                    let show_chapter = matches!(card.kind, CardKind::Narrative | CardKind::Table | CardKind::Chart | CardKind::MapChart | CardKind::Divider);
                                    if show_chapter {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "Chapter / Section ID:")).font(semibold(11.0)).color(t.text_strong));
                                            ui.add(egui::TextEdit::singleline(&mut card.chapter_id).desired_width(120.0).hint_text(crate::i18n::tr(lang, "Example: Chapter 1")));
                                        });
                                    }

                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(crate::i18n::tr(lang, "Source:")).font(semibold(11.0)).color(t.text_strong));
                                        let no_source_lbl = crate::i18n::tr(lang, "No source");
                                        crate::widgets::ComboBox::from_id_salt("card_source_select_box")
                                            .selected_text(if is_unbound_source(&card.source) { no_source_lbl } else { &card.source })
                                            .width(240.0)
                                            .show_ui(ui, |ui| {
                                                if ui.selectable_label(is_unbound_source(&card.source), no_source_lbl).clicked() {
                                                    card.source = "Tanpa sumber".into();
                                                }
                                                for f in &state.content_files {
                                                    if card.kind == CardKind::Chart {
                                                        let clean = f.path.replace('\\', "/");
                                                        if !clean.starts_with("csv/") && !clean.ends_with(".csv") {
                                                            continue;
                                                        }
                                                    }
                                                    if ui.selectable_label(card.source == f.path, &f.path).clicked() {
                                                        card.source = f.path.clone();
                                                        if card.kind == CardKind::Chart {
                                                            load_chart_data_from_source(card, &f.path, &state.cached_content);
                                                        }
                                                    }
                                                }
                                            });
                                    });
                                });
                            }

                            // Section 3: Rule-Based Form Sections per CardKind
                            match card.kind {
                                CardKind::Cover => {
                                    egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.field_border)).corner_radius(CornerRadius::same(t.radius)).inner_margin(Margin::same(8)).show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "Source:")).font(semibold(11.0)).color(t.text_strong));
                                            crate::widgets::ComboBox::from_id_salt("cover_source_select_box")
                                                .selected_text(if card.source.is_empty() { "Tanpa sumber" } else { &card.source })
                                                .width(220.0)
                                                .show_ui(ui, |ui| {
                                                    if ui.selectable_label(card.source == "Tanpa sumber", "Tanpa sumber").clicked() {
                                                        card.source = "Tanpa sumber".into();
                                                    }
                                                    for f in &state.content_files {
                                                        if ui.selectable_label(card.source == f.path, &f.path).clicked() {
                                                            card.source = f.path.clone();
                                                        }
                                                    }
                                                });
                                        });
                                        ui.add_space(4.0);

                                        ui.horizontal(|ui| {
                                            ui.selectable_value(&mut card.cover_tab, 0, RichText::new(crate::i18n::tr(lang, "Cover Design")).font(semibold(11.0)));
                                            ui.selectable_value(&mut card.cover_tab, 1, RichText::new(crate::i18n::tr(lang, "Release Metadata & PIC")).font(semibold(11.0)));
                                            ui.selectable_value(&mut card.cover_tab, 2, RichText::new(crate::i18n::tr(lang, "COV Sheet Keys & Values")).font(semibold(11.0)));
                                        });
                                        ui.separator();

                                        if card.cover_tab == 0 {
                                            let ctx = ui.ctx().clone();
                                            crate::dock::pubgen::with_state(&ctx, |pubgen_st| {
                                                crate::dock::pubgen::widgets::card_cover_body_ui(app, ui, pubgen_st, t);
                                                let new_title = pubgen_st.cover_title.trim();
                                                if !new_title.is_empty() {
                                                    card.title = format!("Sampul Rilis: {new_title}");
                                                    card.settings.insert("title".into(), new_title.to_string());
                                                }
                                                use super::cover_sync::put_field;
                                                put_field(&mut card.title_en, &mut card.settings, &["title_en"], &pubgen_st.cover_title_en);
                                                put_field(&mut card.cover_title2, &mut card.settings, &["title2"], &pubgen_st.cover_title2);
                                                put_field(&mut card.cover_year, &mut card.settings, &["year"], &pubgen_st.cover_year);
                                                put_field(&mut card.cover_volume, &mut card.settings, &["volume"], &pubgen_st.cover_volume);
                                                put_field(&mut card.cover_catalogue, &mut card.settings, &["catalogue"], &pubgen_st.cover_catalogue);
                                                put_field(&mut card.cover_code_num, &mut card.settings, &["code"], &pubgen_st.cover_code_num);
                                                put_field(
                                                    &mut card.cover_pub_office,
                                                    &mut card.settings,
                                                    &["pub_office", "agency"],
                                                    &pubgen_st.cover_agency_text,
                                                );
                                                put_field(
                                                    &mut card.cover_office_address,
                                                    &mut card.settings,
                                                    &["office_address"],
                                                    &pubgen_st.cover_office_address,
                                                );
                                                super::cover_sync::sync_pubgen_cover_design_to_card(pubgen_st, card);
                                            });
                                        } else if card.cover_tab == 1 {
                                            egui::Grid::new("cover_release_pic_grid").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                                                ui.label(RichText::new(crate::i18n::tr(lang, "Release Number:")).font(semibold(11.0)).color(t.text));
                                                if ui.add_sized([ui.available_width(), crate::widgets::FIELD_H], egui::TextEdit::singleline(&mut card.cover_release_no)).changed() {
                                                    card.settings.insert("release_no".into(), card.cover_release_no.clone());
                                                    state.meta_release_no = card.cover_release_no.clone();
                                                }
                                                ui.end_row();

                                                ui.label(RichText::new(crate::i18n::tr(lang, "Release Date:")).font(semibold(11.0)).color(t.text));
                                                if ui.add_sized([ui.available_width(), crate::widgets::FIELD_H], egui::TextEdit::singleline(&mut card.cover_release_date)).changed() {
                                                    card.settings.insert("release_date".into(), card.cover_release_date.clone());
                                                    state.meta_release_date = card.cover_release_date.clone();
                                                }
                                                ui.end_row();

                                                ui.label(RichText::new(crate::i18n::tr(lang, "Release Month:")).font(semibold(11.0)).color(t.text));
                                                if ui.add_sized([ui.available_width(), crate::widgets::FIELD_H], egui::TextEdit::singleline(&mut card.cover_release_month)).changed() {
                                                    card.settings.insert("release_month".into(), card.cover_release_month.clone());
                                                    state.meta_release_month = card.cover_release_month.clone();
                                                }
                                                ui.end_row();

                                                ui.label(RichText::new(crate::i18n::tr(lang, "Publishing Agency:")).font(semibold(11.0)).color(t.text));
                                                if ui.add_sized([ui.available_width(), crate::widgets::FIELD_H], egui::TextEdit::singleline(&mut card.cover_pub_office)).changed() {
                                                    card.settings.insert("pub_office".into(), card.cover_pub_office.clone());
                                                    card.settings.insert("agency".into(), card.cover_pub_office.clone());
                                                    state.meta_agency = card.cover_pub_office.clone();
                                                }
                                                ui.end_row();

                                                ui.label(RichText::new(crate::i18n::tr(lang, "PIC Name / Contact:")).font(semibold(11.0)).color(t.text));
                                                if ui.add_sized([ui.available_width(), crate::widgets::FIELD_H], egui::TextEdit::singleline(&mut card.cover_pic_name)).changed() {
                                                    card.settings.insert("pic_name".into(), card.cover_pic_name.clone());
                                                }
                                                ui.end_row();

                                                ui.label(RichText::new(crate::i18n::tr(lang, "PIC Photo:")).font(semibold(11.0)).color(t.text));
                                                if ui.add_sized([ui.available_width(), crate::widgets::FIELD_H], egui::TextEdit::singleline(&mut card.cover_pic_photo)).changed() {
                                                    card.settings.insert("pic_photo".into(), card.cover_pic_photo.clone());
                                                }
                                                ui.end_row();

                                                ui.label(RichText::new(crate::i18n::tr(lang, "PIC Phone:")).font(semibold(11.0)).color(t.text));
                                                if ui.add_sized([ui.available_width(), crate::widgets::FIELD_H], egui::TextEdit::singleline(&mut card.cover_pic_phone)).changed() {
                                                    card.settings.insert("pic_phone".into(), card.cover_pic_phone.clone());
                                                }
                                                ui.end_row();

                                                ui.label(RichText::new(crate::i18n::tr(lang, "PIC Email:")).font(semibold(11.0)).color(t.text));
                                                if ui.add_sized([ui.available_width(), crate::widgets::FIELD_H], egui::TextEdit::singleline(&mut card.cover_pic_email)).changed() {
                                                    card.settings.insert("pic_email".into(), card.cover_pic_email.clone());
                                                }
                                                ui.end_row();
                                            });
                                        } else {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "All COV Sheet Keys & Values:")).font(semibold(11.0)).color(t.text_strong));
                                            ui.add_space(4.0);
                                            egui::ScrollArea::vertical().id_salt("cov_kv_scroll").max_height(280.0).show(ui, |ui| {
                                                egui::Grid::new("cov_kv_grid").striped(true).num_columns(2).spacing(vec2(12.0, 4.0)).show(ui, |ui| {
                                                    ui.label(RichText::new(crate::i18n::tr(lang, "Key")).font(semibold(11.0)).color(t.text_dim));
                                                    ui.label(RichText::new(crate::i18n::tr(lang, "Value")).font(semibold(11.0)).color(t.text_dim));
                                                    ui.end_row();

                                                    let mut keys_to_update: Vec<(String, String)> = Vec::new();
                                                    for (k, v) in &card.settings {
                                                        ui.label(RichText::new(k).font(FontId::monospace(10.5)).color(t.accent));
                                                        let mut val_buf = v.clone();
                                                        if ui.add_sized([ui.available_width(), crate::widgets::FIELD_H], egui::TextEdit::singleline(&mut val_buf)).changed() {
                                                            keys_to_update.push((k.clone(), val_buf));
                                                        }
                                                        ui.end_row();
                                                    }
                                                    for (k, v) in keys_to_update {
                                                        card.settings.insert(k, v);
                                                    }
                                                });
                                            });
                                        }
                                    });
                                }
                                CardKind::Table => {
                                    egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.field_border)).corner_radius(CornerRadius::same(t.radius)).inner_margin(Margin::same(8)).show(ui, |ui| {
                                        ui.label(RichText::new(crate::i18n::tr(lang, "Table Ingest & Format Rules:")).font(semibold(11.0)).color(t.text_strong));
                                        ui.checkbox(&mut card.table_first_row_header, crate::i18n::tr(lang, "First row as table header"));
                                        ui.checkbox(&mut card.table_col_numbers, crate::i18n::tr(lang, "Show column numbers (1)(2)..."));
                                        ui.checkbox(&mut card.table_footer, crate::i18n::tr(lang, "Apply table footer (last-row shading)"))
                                            .on_hover_text(crate::i18n::tr(
                                                lang,
                                                "When enabled, styles the last row of the table as a footer row with cell background shading and a separator rule.",
                                            ));
                                        ui.checkbox(&mut card.table_row_conditions, crate::i18n::tr(lang, "Zebra striping"));

                                        ui.separator();
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "Table Style:")).font(semibold(11.0)));
                                            crate::widgets::ComboBox::from_id_salt("table_style_select")
                                                .selected_text(&card.table_style)
                                                .width(180.0)
                                                .show_ui(ui, |ui| {
                                                    for s in ["Basic Grid", "Corporate Navy", "Minimalist", "Horizontal Rules", "BRS6 Standard"] {
                                                        if ui.selectable_label(card.table_style == s, s).clicked() {
                                                            card.table_style = s.into();
                                                        }
                                                    }
                                                });
                                        });

                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "Table Theme:")).font(semibold(11.0)));
                                            crate::widgets::ComboBox::from_id_salt("table_theme_select")
                                                .selected_text(&card.table_theme)
                                                .width(180.0)
                                                .show_ui(ui, |ui| {
                                                    for th in ["BPS Blue", "Corporate", "Emerald", "Crimson", "Slate"] {
                                                        if ui.selectable_label(card.table_theme == th, th).clicked() {
                                                            card.table_theme = th.into();
                                                        }
                                                    }
                                                });
                                        });

                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "Table Layout:")).font(semibold(11.0)));
                                            crate::widgets::ComboBox::from_id_salt("table_layout_select")
                                                .selected_text(&card.table_layout_preset)
                                                .width(180.0)
                                                .show_ui(ui, |ui| {
                                                    for lp in ["Standard", "Compact", "Expanded"] {
                                                        if ui.selectable_label(card.table_layout_preset == lp, lp).clicked() {
                                                            card.table_layout_preset = lp.into();
                                                        }
                                                    }
                                                });
                                        });

                                        if crate::widgets::action_button(ui, crate::i18n::tr(lang, "Apply to All Tables"), "", 0.0, 24.0, false, true).clicked() {
                                            apply_all_tables = true;
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        if crate::widgets::action_button(ui, crate::i18n::tr(lang, "Open Table in Workbook →"), "", 0.0, 24.0, false, true).clicked() {
                                            open_in_workbook_sheet = Some((
                                                if card.chapter_id.is_empty() { format!("01_{:02}", card.page) } else { card.chapter_id.clone() },
                                                pubgen_core::SheetKind::Table,
                                                card.title.clone(),
                                                card.source.clone(),
                                            ));
                                        }
                                    });
                                }
                                CardKind::Chart => {
                                    egui::Frame::NONE
                                        .fill(t.panel)
                                        .stroke(Stroke::new(1.0, t.field_border))
                                        .corner_radius(CornerRadius::same(t.radius))
                                        .inner_margin(Margin::same(8))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.vertical(|ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.label(RichText::new(crate::i18n::tr(lang, "Chart Archetype:")).font(semibold(11.0)).color(t.text_strong));
                                                        crate::widgets::ComboBox::from_id_salt(format!("card_quick_archetype_{}", card.chapter_id))
                                                            .selected_text(&card.chart_type)
                                                            .width(220.0)
                                                            .show_ui(ui, |ui| {
                                                                for (ct_val, ct_display) in [
                                                                    ("Line Chart (Markers)", "Line Chart (Markers)"),
                                                                    ("Smooth Line Chart (Spline)", "Smooth Line Chart (Spline)"),
                                                                    ("Vertical Clustered Bar", "Vertical Clustered Bar"),
                                                                    ("Vertical Stacked Bar", "Vertical Stacked Bar"),
                                                                    ("100% Stacked Bar / Column", "100% Stacked Bar / Column"),
                                                                    ("Dual-Axis Combo (Bar + Line)", "Dual-Axis Combo (Bar + Line)"),
                                                                    ("Horizontal Bar (Ranked)", "Horizontal Bar (Ranked)"),
                                                                    ("Area Chart (Filled)", "Area Chart (Filled)"),
                                                                    ("Donut / Ring Chart", "Donut / Ring Chart"),
                                                                    ("Population Pyramid (Piramida Penduduk)", "Population Pyramid (Piramida Penduduk)"),
                                                                    ("Gauge / Speedometer Chart", "Gauge / Speedometer Chart"),
                                                                ] {
                                                                    if ui.selectable_label(card.chart_type == ct_val || card.chart_type == ct_display, ct_display).clicked() {
                                                                        card.chart_type = ct_val.into();
                                                                    }
                                                                }
                                                            });
                                                    });
                                                    let row_count = card.chart_data_end_row.saturating_sub(card.chart_data_start_row).saturating_add(1);
                                                    let source = if card.source.is_empty() { crate::i18n::tr(lang, "No source") } else { &card.source };
                                                    ui.label(RichText::new(crate::i18n::tr(lang, "Source: {} · {} data rows").replacen("{}", source, 1).replacen("{}", &row_count.to_string(), 1)).font(FontId::proportional(11.0)).color(t.text_dim));
                                                });
                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                    if crate::widgets::action_button(ui, crate::i18n::tr(lang, "Configure Chart Options →"), "", 0.0, 24.0, false, true).clicked() {
                                                        switch_to_chart_tab = true;
                                                    }
                                                });
                                            });
                                        });
                                }
                                CardKind::MapChart => {
                                    egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.field_border)).corner_radius(CornerRadius::same(t.radius)).inner_margin(Margin::same(8)).show(ui, |ui| {
                                        ui.label(RichText::new(crate::i18n::tr(lang, "Thematic Map Settings (Choropleth & Spatial Map):")).font(semibold(11.0)).color(t.text_strong));

                                        // Pilihan GeoJSON (Stock vs Custom)
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "GeoJSON Source:")).font(semibold(11.0)));
                                            if ui.selectable_label(!card.map_is_custom, crate::i18n::tr(lang, "Stock / Add-on Map")).clicked() {
                                                card.map_is_custom = false;
                                                let maps = crate::dock::pubgen::addons::list_stock_map_charts_with_addons();
                                                if card.map_stock_name.is_empty()
                                                    && let Some(first) = maps.first()
                                                {
                                                    card.map_stock_name = first.id.clone();
                                                    card.source = first.path.to_string_lossy().into_owned();
                                                } else {
                                                    card.source = crate::dock::pubgen::addons::resolve_chart_map_spec(&card.map_stock_name);
                                                }
                                            }
                                            if ui.selectable_label(card.map_is_custom, crate::i18n::tr(lang, "Custom GeoJSON (File Link)")).clicked() {
                                                card.map_is_custom = true;
                                                if !card.map_custom_geojson.is_empty() {
                                                    card.source = card.map_custom_geojson.clone();
                                                }
                                            }
                                        });

                                        if !card.map_is_custom {
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(crate::i18n::tr(lang, "Region Map Picker:")).font(semibold(11.0)));
                                                let stock_maps = crate::dock::pubgen::addons::list_stock_map_charts_with_addons();
                                                let current_norm = card.map_stock_name.trim_end_matches("_DESA").trim_end_matches("_desa").to_uppercase().replace([' ', '-'], "_");
                                                let selected_display = stock_maps
                                                    .iter()
                                                    .find(|m| m.id == current_norm || m.id == card.map_stock_name.to_uppercase() || m.display_name.eq_ignore_ascii_case(&card.map_stock_name))
                                                    .map(|m| m.display_name.clone())
                                                    .unwrap_or_else(|| {
                                                        if !card.map_stock_name.is_empty() {
                                                            card.map_stock_name.clone()
                                                        } else {
                                                            crate::i18n::tr(lang, "Pick a region map…").to_string()
                                                        }
                                                    });

                                                crate::widgets::ComboBox::from_id_salt("map_stock_select")
                                                    .selected_text(&selected_display)
                                                    .width(260.0)
                                                    .show_ui(ui, |ui| {
                                                        if stock_maps.is_empty() {
                                                            ui.label(RichText::new(crate::i18n::tr(lang, "No maps installed. Install a map .pgsaddon in Add-ons & Market.")).size(11.0).color(t.text_dim));
                                                        }
                                                        for m in &stock_maps {
                                                            let is_sel = m.id == current_norm || m.display_name == selected_display;
                                                            if ui.selectable_label(is_sel, &m.display_name).clicked() {
                                                                card.map_stock_name = m.id.clone();
                                                                card.source = m.path.to_string_lossy().into_owned();
                                                            }
                                                        }
                                                    });
                                            });
                                        } else {
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(crate::i18n::tr(lang, "GeoJSON file:")).font(semibold(11.0)));
                                                let edit = ui.add(
                                                    egui::TextEdit::singleline(&mut card.map_custom_geojson)
                                                        .desired_width(220.0)
                                                        .hint_text(crate::i18n::tr(lang, "Example: maps/region.geojson")),
                                                );
                                                if edit.changed() {
                                                    card.source = card.map_custom_geojson.clone();
                                                }
                                                if crate::widgets::action_button(ui, crate::i18n::tr(lang, "Browse…"), "", 0.0, 24.0, false, true).clicked() {
                                                    let ctx = ui.ctx().clone();
                                                    let _ = app.ask_open("geojson", crate::app::file_dialogs::Bound::App, move |_app, path| {
                                                        let mut st = get_state(&ctx);
                                                        if let Some(idx) = st.editing_card_idx
                                                            && let Some(c) = st.cards.get_mut(idx) {
                                                                c.map_custom_geojson = path.clone();
                                                                c.source = path;
                                                                c.map_is_custom = true;
                                                            }
                                                        set_state(&ctx, st);
                                                        ctx.request_repaint();
                                                        Ok(serde_json::Value::Null)
                                                    });
                                                }
                                            });
                                        }

                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "Data Matrix (CSV):")).font(semibold(11.0)));
                                            ui.add(
                                                egui::TextEdit::singleline(&mut card.map_data_csv)
                                                    .desired_width(220.0)
                                                    .hint_text(crate::i18n::tr(lang, "Example: maps/example.csv")),
                                            );
                                        });

                                        ui.separator();

                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "Map Type:")).font(semibold(11.0)));
                                            crate::widgets::ComboBox::from_id_salt("map_type_select")
                                                .selected_text(&card.map_chart_type)
                                                .width(220.0)
                                                .show_ui(ui, |ui| {
                                                    for mt in ["Choropleth", "Bubble Map", "Boundary Map"] {
                                                        if ui.selectable_label(card.map_chart_type == mt, mt).clicked() {
                                                            card.map_chart_type = mt.into();
                                                        }
                                                    }
                                                });
                                        });

                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "Classification:")).font(semibold(11.0)));
                                            crate::widgets::ComboBox::from_id_salt("map_class_select")
                                                .selected_text(&card.map_classification)
                                                .width(220.0)
                                                .show_ui(ui, |ui| {
                                                    for cl in ["Quantile (4 kelas)", "Equal Interval (5 kelas)", "Jenks Natural Breaks"] {
                                                        if ui.selectable_label(card.map_classification == cl, cl).clicked() {
                                                            card.map_classification = cl.into();
                                                        }
                                                    }
                                                });
                                        });

                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "Color Palette:")).font(semibold(11.0)));
                                            crate::widgets::ComboBox::from_id_salt("map_palette_select")
                                                .selected_text(&card.map_color_palette)
                                                .width(220.0)
                                                .show_ui(ui, |ui| {
                                                    for pal in ["BPS Biru-Teal", "Oranye Statistik", "Hijau Gradasi", "Ungu-Magenta", "Merah-Kuning-Hijau"] {
                                                        if ui.selectable_label(card.map_color_palette == pal, pal).clicked() {
                                                            card.map_color_palette = pal.into();
                                                        }
                                                    }
                                                });
                                        });

                                        ui.checkbox(&mut card.map_show_labels, crate::i18n::tr(lang, "Show Region Labels"));
                                        ui.checkbox(&mut card.map_show_legend, crate::i18n::tr(lang, "Show Legend"));
                                    });
                                }
                                CardKind::Image => {
                                    egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.field_border)).corner_radius(CornerRadius::same(t.radius)).inner_margin(Margin::same(8)).show(ui, |ui| {
                                        ui.label(RichText::new(crate::i18n::tr(lang, "Image & Illustration Settings:")).font(semibold(11.0)).color(t.text_strong));
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "Placement Area:")).font(semibold(11.0)));
                                            crate::widgets::ComboBox::from_id_salt("image_area_select")
                                                .selected_text(crate::i18n::tr(lang, &card.image_area))
                                                .width(200.0)
                                                .show_ui(ui, |ui| {
                                                    for area in ["Margin Area", "Full Bleed", "Hero", "Two Columns"] {
                                                        if ui.selectable_label(card.image_area == area, crate::i18n::tr(lang, area)).clicked() {
                                                            card.image_area = area.into();
                                                        }
                                                    }
                                                });
                                        });
                                    });
                                }
                                CardKind::Toc => {
                                    egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.field_border)).corner_radius(CornerRadius::same(t.radius)).inner_margin(Margin::same(8)).show(ui, |ui| {
                                        ui.label(RichText::new(crate::i18n::tr(lang, "Table of Contents (TOC) Settings:")).font(semibold(11.0)).color(t.text_strong));
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "TOC Style:")).font(semibold(11.0)));
                                            crate::widgets::ComboBox::from_id_salt(("toc_style_select", card.page, card.chapter_id.as_str()))
                                                .selected_text(&card.toc_style)
                                                .width(200.0)
                                                .show_ui(ui, |ui| {
                                                    for (s, default_title_id, default_title_bilingual) in [
                                                        ("TOC Paragraph", "Daftar Isi", "Daftar Isi / Table of Contents"),
                                                        ("TOC Table", "Daftar Tabel", "Daftar Tabel / List of Tables"),
                                                        ("TOC Chart", "Daftar Grafik", "Daftar Grafik / List of Charts"),
                                                        ("TOC Entry", "Daftar Isi", "Daftar Isi / Table of Contents"),
                                                    ] {
                                                        if ui.selectable_value(&mut card.toc_style, s.to_string(), s).clicked() {
                                                            card.settings.insert("toc_style".into(), s.to_string());
                                                            state.is_dirty = true;
                                                            // Auto-fill Title if empty or matches standard title
                                                            let target_title = if is_bilingual { default_title_bilingual } else { default_title_id };
                                                            card.title = target_title.into();
                                                        }
                                                    }
                                                });
                                        });

                                        // Rules summary text per chosen TOC Style
                                        let rule_desc = match card.toc_style.as_str() {
                                            "TOC Paragraph" => crate::i18n::tr(
                                                lang,
                                                "Rule: Builds a nested list of narrative chapters (RXX/BXX/BAB) and level 1 & 2 sub-headings.",
                                            ),
                                            "TOC Table" => crate::i18n::tr(
                                                lang,
                                                "Rule: Lists only table pages starting with 'Tabel' or 'Table' (landscape 'L' pages excluded automatically).",
                                            ),
                                            "TOC Chart" => crate::i18n::tr(
                                                lang,
                                                "Rule: Lists only chart or figure pages starting with 'Grafik', 'Chart', or 'Gambar'.",
                                            ),
                                            _ => crate::i18n::tr(lang, "Rule: Collects all pages using the 'TOC Entry' style and narrative pages."),
                                        };
                                        ui.label(RichText::new(rule_desc).font(FontId::proportional(11.0)).color(t.text_dim));

                                        if card.toc_style == "TOC Table" || card.toc_style == "TOC Chart" {
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(crate::i18n::tr(lang, "Layout:")).font(semibold(11.0)));
                                                let layouts = ["Standard", "TablePage (BPS Catalog)"];
                                                let cur_layout = layouts.get(card.toc_layout_style).copied().unwrap_or(layouts[0]);
                                                crate::widgets::ComboBox::from_id_salt(("toc_layout_style_select", card.page, card.chapter_id.as_str()))
                                                    .selected_text(cur_layout)
                                                    .width(180.0)
                                                    .show_ui(ui, |ui| {
                                                        for (idx, l) in layouts.iter().enumerate() {
                                                            if ui.selectable_value(&mut card.toc_layout_style, idx, *l).clicked() {
                                                                card.settings.insert("toc_layout_style".into(), idx.to_string());
                                                                state.is_dirty = true;
                                                            }
                                                        }
                                                    });
                                            });
                                        }

                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "Columns:")).font(semibold(11.0)));
                                            if ui.selectable_label(card.toc_columns == "1 column", crate::i18n::tr(lang, "1 Column")).clicked() {
                                                card.toc_columns = "1 column".into();
                                                card.settings.insert("toc_columns".into(), "1 column".into());
                                                state.is_dirty = true;
                                            }
                                            if ui.selectable_label(card.toc_columns == "2 column", crate::i18n::tr(lang, "2 Columns")).clicked() {
                                                card.toc_columns = "2 column".into();
                                                card.settings.insert("toc_columns".into(), "2 column".into());
                                                state.is_dirty = true;
                                            }
                                        });
                                        if ui.checkbox(&mut card.toc_hanging_indent, crate::i18n::tr(lang, "Hanging Indent")).changed() {
                                            card.settings.insert("toc_hanging_indent".into(), card.toc_hanging_indent.to_string());
                                            state.is_dirty = true;
                                        }
                                        if ui.checkbox(&mut card.toc_include_self, crate::i18n::tr(lang, "Include Self")).changed() {
                                            card.settings.insert("toc_include_self".into(), card.toc_include_self.to_string());
                                            state.is_dirty = true;
                                        }
                                        if is_bilingual && ui.checkbox(&mut card.toc_pair_bilingual, crate::i18n::tr(lang, "Pair Bilingual")).changed() {
                                            card.settings.insert("toc_pair_bilingual".into(), card.toc_pair_bilingual.to_string());
                                            state.is_dirty = true;
                                        }
                                    });
                                }
                                CardKind::Narrative => {
                                    egui::Frame::NONE
                                        .fill(t.panel)
                                        .stroke(Stroke::new(1.0, t.field_border))
                                        .corner_radius(CornerRadius::same(t.radius))
                                        .inner_margin(Margin::same(8))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(crate::i18n::tr(lang, "Rich document content is authored in the WYSIWYG Workbook."))
                                                        .font(FontId::proportional(11.0))
                                                        .color(t.text_dim),
                                                );
                                                if crate::widgets::action_button(ui, crate::i18n::tr(lang, "Open WYSIWYG Editor in Workbook →"), "", 0.0, 24.0, false, true).clicked() {
                                                    open_in_workbook_sheet = Some((
                                                        if card.chapter_id.is_empty() { format!("R{:02}", card.page) } else { card.chapter_id.clone() },
                                                        pubgen_core::SheetKind::RichDoc,
                                                        card.title.clone(),
                                                        card.source.clone(),
                                                    ));
                                                }
                                            });
                                        });
                                }
                                CardKind::Divider => {
                                    egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.field_border)).corner_radius(CornerRadius::same(t.radius)).inner_margin(Margin::same(8)).show(ui, |ui| {
                                        ui.label(RichText::new(crate::i18n::tr(lang, "Chapter Divider Settings:")).font(semibold(11.0)).color(t.text_strong));
                                        ui.label(RichText::new(crate::i18n::tr(lang, "A4 full-bleed chapter divider with bilingual titles, batik or minimalist ornaments, and automatic chapter numbering.")).font(FontId::proportional(11.0)).color(t.text_dim));
                                    });
                                }
                            }
                        }
                        CardEditTab::OpsiGrafik => {
                            if card.kind == CardKind::Chart {
                                render_chart_options_form(app, ui, card, &state.cached_content, t, lang);
                            } else {
                                ui.label(RichText::new(crate::i18n::tr(lang, "This card kind does not use chart options.")).font(FontId::proportional(11.0)).color(t.text_dim));
                            }
                        }
                        CardEditTab::TataLetakSeksi => {
                            // Section 4: Penomoran Halaman & Seksi (Halaman Baru)
                            if card.scope_new_page {
                                egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.field_border)).corner_radius(CornerRadius::same(t.radius)).inner_margin(Margin::same(8)).show(ui, |ui| {
                                    ui.label(
                                        RichText::new(crate::i18n::tr(lang, "Page & Section Numbering Options:"))
                                            .font(semibold(11.0))
                                            .color(t.text_strong),
                                    );
                                    ui.checkbox(&mut card.section_start, crate::i18n::tr(lang, "Start Section"));
                                    if card.section_start {
                                        ui.horizontal(|ui| {
                                            if ui.selectable_label(card.automatic_numbering, crate::i18n::tr(lang, "Automatic Numbering")).clicked() {
                                                card.automatic_numbering = true;
                                            }
                                            if ui.selectable_label(!card.automatic_numbering, crate::i18n::tr(lang, "Start at Page:")).clicked() {
                                                card.automatic_numbering = false;
                                            }
                                            if !card.automatic_numbering {
                                                ui.add(egui::DragValue::new(&mut card.start_page_number).range(1..=999));
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(crate::i18n::tr(lang, "Section Prefix:")).font(semibold(11.0)));
                                            ui.add(egui::TextEdit::singleline(&mut card.section_prefix).desired_width(80.0));
                                            ui.label(RichText::new(crate::i18n::tr(lang, "Numbering Style:")).font(semibold(11.0)));
                                            crate::widgets::ComboBox::from_id_salt("num_style_select")
                                                .selected_text(crate::i18n::tr(lang, &card.numbering_style))
                                                .width(100.0)
                                                .show_ui(ui, |ui| {
                                                    for ns in ["1, 2, 3...", "i, ii, iii...", "A, B, C...", "Unnumbered"] {
                                                        if ui.selectable_label(card.numbering_style == ns, crate::i18n::tr(lang, ns)).clicked() {
                                                            card.numbering_style = ns.into();
                                                        }
                                                    }
                                                });
                                        });
                                    }
                                });
                            } else {
                                egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.field_border)).corner_radius(CornerRadius::same(t.radius)).inner_margin(Margin::same(8)).show(ui, |ui| {
                                    ui.label(RichText::new(crate::i18n::tr(lang, "Card Scope:")).font(semibold(11.0)).color(t.text_strong));
                                    ui.label(
                                        RichText::new(crate::i18n::tr(
                                            lang,
                                            "This card has 'New Object' scope (flows on the same page). Section numbering options only apply to 'New Page' cards.",
                                        ))
                                        .font(FontId::proportional(11.0))
                                        .color(t.text_dim),
                                    );
                                    ui.add_space(4.0);
                                    if crate::widgets::action_button(ui, crate::i18n::tr(lang, "Change to New Page"), "", 0.0, 24.0, false, true).clicked() {
                                        card.scope_new_page = true;
                                        card.tag2 = "New Page".into();
                                    }
                                });
                            }
                        }
                        CardEditTab::HeaderFooter => {
                            // Section 5: Pengaturan Header & Footer (Header-Footer Setup for this publication page)
                            if card.kind != CardKind::Cover {
                                let card_page = app
                                    .session
                                    .active()
                                    .map(|a| super::compile_modals::resolve_card_doc_page(&a.doc, card))
                                    .unwrap_or_else(|| card.page.max(1));
                                egui::Frame::NONE
                                    .fill(t.panel)
                                    .stroke(Stroke::new(1.0, t.field_border))
                                    .corner_radius(CornerRadius::same(t.radius))
                                    .inner_margin(Margin::same(8))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(crate::i18n::tr(lang, "Header & Footer Settings:")).font(semibold(11.0)).color(t.text_strong));
                                        ui.add_space(3.0);

                                        let ctx = ui.ctx().clone();
                                        crate::dock::pubgen::with_state(&ctx, |pubgen_st| {
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(crate::i18n::tr(lang, "Apply Option:")).font(semibold(11.0)).color(t.text_strong));
                                                let is_forward = card.hf_scope_forward;
                                                if ui.selectable_label(!is_forward, crate::i18n::tr(lang, "Apply for this page only")).clicked() {
                                                    card.hf_scope_forward = false;
                                                    pubgen_st.hf_scope = 3;
                                                    pubgen_st.hf_scope_start = card_page;
                                                    pubgen_st.hf_scope_end = card_page;
                                                }
                                                if ui.selectable_label(is_forward, crate::i18n::tr(lang, "Apply from this page forward")).clicked() {
                                                    card.hf_scope_forward = true;
                                                    pubgen_st.hf_scope = 4;
                                                    pubgen_st.hf_scope_start = card_page;
                                                }
                                            });

                                            // Keep pubgen_st scope synchronized with card's page
                                            if pubgen_st.hf_scope == 3 {
                                                pubgen_st.hf_scope_start = card_page;
                                                pubgen_st.hf_scope_end = card_page;
                                            } else if pubgen_st.hf_scope == 4 {
                                                pubgen_st.hf_scope_start = card_page;
                                            }

                                            ui.add_space(4.0);
                                            crate::dock::pubgen::header_footer::card_header_footer_body_ui(app, ui, pubgen_st, t);

                                            // Sync values back to card
                                            card.hf_enabled = true;
                                            card.hf_scope_forward = pubgen_st.hf_scope == 4;
                                            card.hf_style = pubgen_st.hf_style.clone();
                                            card.hf_sided = pubgen_st.hf_sided;
                                            card.hf_header_single = pubgen_st.hf_header_single.clone();
                                            card.hf_header_left = pubgen_st.hf_header_left.clone();
                                            card.hf_header_right = pubgen_st.hf_header_right.clone();
                                            card.hf_footer_single = pubgen_st.hf_footer_single.clone();
                                            card.hf_footer_left = pubgen_st.hf_footer_left.clone();
                                            card.hf_footer_right = pubgen_st.hf_footer_right.clone();
                                            card.hf_header_rule = pubgen_st.hf_header_rule;
                                            card.hf_footer_rule = pubgen_st.hf_footer_rule;
                                            card.hf_header_offset = pubgen_st.hf_header_offset;
                                            card.hf_footer_offset = pubgen_st.hf_footer_offset;
                                        });
                                    });
                            }
                        }
                    }
                });

            ui.separator();

            // Footer Actions
            ui.horizontal(|ui| {
                // Delete button with confirmation
                if state.card_delete_confirm {
                    ui.label(RichText::new(crate::i18n::tr(lang, "Confirm Delete?")).font(semibold(11.0)).color(t.danger));
                    if crate::widgets::action_button(ui, crate::i18n::tr(lang, "Yes, Delete"), "", 0.0, 24.0, true, true).clicked() {
                        delete_card = true;
                    }
                    if crate::widgets::action_button(ui, crate::i18n::tr(lang, "Cancel"), "", 0.0, 24.0, false, true).clicked() {
                        state.card_delete_confirm = false;
                    }
                } else if crate::widgets::action_button(ui, crate::i18n::tr(lang, "Delete Card"), "", 0.0, 24.0, false, true).clicked() {
                    state.card_delete_confirm = true;
                }

                if ui
                    .add_enabled_ui(idx > 0, |ui| crate::icons::button(ui, "chevron-left", 24.0, false, crate::i18n::tr(lang, "Move Earlier")))
                    .inner
                    .clicked()
                {
                    move_prev = true;
                }
                if ui
                    .add_enabled_ui(idx + 1 < state.cards.len(), |ui| {
                        crate::icons::button(ui, "chevron-right", 24.0, false, crate::i18n::tr(lang, "Move Later"))
                    })
                    .inner
                    .clicked()
                {
                    move_next = true;
                }
                if crate::widgets::action_button(ui, crate::i18n::tr(lang, "Duplicate"), "", 0.0, 24.0, false, true).clicked() {
                    duplicate_card = true;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if crate::widgets::action_button(ui, crate::i18n::tr(lang, "Save & Close"), "", 0.0, 24.0, true, true).clicked() {
                        close = true;
                    }

                    if crate::widgets::action_button(ui, &format!("+ {}", crate::i18n::tr(lang, "Insert After")), "", 0.0, 24.0, false, true).clicked() {
                        insert_after = true;
                    }

                    if crate::widgets::action_button(ui, &format!("+ {}", crate::i18n::tr(lang, "Insert Before")), "", 0.0, 24.0, false, true).clicked() {
                        insert_before = true;
                    }
                });
            });
        });

    if switch_to_chart_tab {
        state.card_edit_tab = CardEditTab::OpsiGrafik;
    }

    if let Some((sheet_id, kind, title, source)) = open_in_workbook_sheet {
        state.editing_card_idx = None;
        state.last_editing_card_idx = None;
        crate::dock::pubgen::workbook::open_or_create_sheet_in_state(state, &sheet_id, kind, &title, &source);
        crate::menus::pubgen_bar::set_studio_mode(ctx, crate::menus::pubgen_bar::StudioMode::Workbook);
        return;
    }

    if apply_all_tables && let Some(src_card) = state.cards.get(idx).cloned() {
        for c in &mut state.cards {
            if c.kind == CardKind::Table {
                c.table_first_row_header = src_card.table_first_row_header;
                c.table_col_numbers = src_card.table_col_numbers;
                c.table_footer = src_card.table_footer;
                c.table_row_conditions = src_card.table_row_conditions;
                c.table_style = src_card.table_style.clone();
                c.table_theme = src_card.table_theme.clone();
                c.table_layout_preset = src_card.table_layout_preset.clone();
            }
        }
    }

    if delete_card {
        state.cards.remove(idx);
        for (i, c) in state.cards.iter_mut().enumerate() {
            c.page = i + 1;
        }
        state.card_delete_confirm = false;
        state.editing_card_idx = None;
        state.last_editing_card_idx = None;
        state.is_dirty = true;
        refresh_detected_slots(state);
    } else if move_prev && idx > 0 {
        state.cards.swap(idx, idx - 1);
        for (i, c) in state.cards.iter_mut().enumerate() {
            c.page = i + 1;
        }
        state.editing_card_idx = Some(idx - 1);
        state.last_editing_card_idx = None;
        state.is_dirty = true;
        refresh_detected_slots(state);
    } else if move_next && idx + 1 < state.cards.len() {
        state.cards.swap(idx, idx + 1);
        for (i, c) in state.cards.iter_mut().enumerate() {
            c.page = i + 1;
        }
        state.editing_card_idx = Some(idx + 1);
        state.last_editing_card_idx = None;
        state.is_dirty = true;
        refresh_detected_slots(state);
    } else if duplicate_card {
        let mut cloned = state.cards[idx].clone();
        cloned.title = format!("{} (Copy)", cloned.title);
        if !cloned.chapter_id.is_empty() {
            cloned.chapter_id = format!("{}_copy", cloned.chapter_id);
        }
        state.cards.insert(idx + 1, cloned);
        for (i, c) in state.cards.iter_mut().enumerate() {
            c.page = i + 1;
        }
        state.editing_card_idx = Some(idx + 1);
        state.last_editing_card_idx = None;
        state.is_dirty = true;
        refresh_detected_slots(state);
    } else if insert_before {
        let new_card = PublicationCard::new_with(state.new_card_kind, "Item Baru", "Draf konten", "Manual", idx + 1, true);
        state.cards.insert(idx, new_card);
        for (i, c) in state.cards.iter_mut().enumerate() {
            c.page = i + 1;
        }
        state.editing_card_idx = Some(idx);
        state.last_editing_card_idx = None;
        refresh_detected_slots(state);
    } else if insert_after {
        let new_card = PublicationCard::new_with(state.new_card_kind, "Item Baru", "Draf konten", "Manual", idx + 2, true);
        state.cards.insert(idx + 1, new_card);
        for (i, c) in state.cards.iter_mut().enumerate() {
            c.page = i + 1;
        }
        state.editing_card_idx = Some(idx + 1);
        state.last_editing_card_idx = None;
        refresh_detected_slots(state);
    } else if close {
        if let Some(card) = state.cards.get_mut(idx)
            && card.kind == CardKind::Toc
        {
            card.settings.insert("toc_style".into(), card.toc_style.clone());
            card.settings.insert("toc_columns".into(), card.toc_columns.clone());
            card.settings.insert("toc_layout_style".into(), card.toc_layout_style.to_string());
            card.settings.insert("toc_hanging_indent".into(), card.toc_hanging_indent.to_string());
            card.settings.insert("toc_include_self".into(), card.toc_include_self.to_string());
            card.settings.insert("toc_pair_bilingual".into(), card.toc_pair_bilingual.to_string());
        }
        state.is_dirty = true;
        if let Some(card) = state.cards.get(idx)
            && card.kind != CardKind::Cover
            && card.hf_enabled
            && app.session.active().is_some()
        {
            let card_page = app.session.active().map(|a| super::compile_modals::resolve_card_doc_page(&a.doc, card)).unwrap_or_else(|| card.page.max(1));
            crate::dock::pubgen::with_state(ctx, |st| {
                if st.hf_scope == 3 {
                    st.hf_scope_start = card_page;
                    st.hf_scope_end = card_page;
                } else if st.hf_scope == 4 {
                    st.hf_scope_start = card_page;
                }
                let _ = crate::dock::pubgen::header_footer::execute_apply_header_footer(app, st);
            });
        }
        state.card_delete_confirm = false;
        state.editing_card_idx = None;
        state.last_editing_card_idx = None;
    }
}

/// The core draft of the current worksheet (T7): the metadata `to_metadata` writes into
/// a package, plus the staged content and the translation memory. This is what the
/// translation stage plans over (`collect_units` consumes the core draft).
pub(super) fn worksheet_draft(state: &OrchestratorWorkspaceState) -> pubgen_core::workspace_validation::WorkspaceDraft {
    let mut csv = Vec::new();
    let mut text = Vec::new();
    let mut assets = Vec::new();
    for (key, bytes) in state.cached_content.iter() {
        let clean = key.replace('\\', "/");
        if clean.starts_with("csv/") || clean.ends_with(".csv") {
            csv.push((key.clone(), bytes.clone()));
        } else if clean.starts_with("rtf/")
            || clean.starts_with("md/")
            || clean.starts_with("text/")
            || clean.ends_with(".rtf")
            || clean.ends_with(".md")
        {
            text.push((key.clone(), bytes.clone()));
        } else {
            assets.push((key.clone(), bytes.clone()));
        }
    }
    let name = state.meta_title.trim();
    let name = if name.is_empty() { "worksheet" } else { name };
    let mut draft = pubgen_core::workspace_validation::WorkspaceDraft::from_ingest(
        name.to_string(),
        pubgen_core::excel::IngestReport {
            profile_id: state.selected_profile.clone(),
            metadata: state.to_metadata(),
            csv,
            text,
            assets,
            warnings: Vec::new(),
        },
    );
    draft.tm = state.tm.clone();
    draft
}
