//! Chart / Grafik / Map page emitters (vector charts, choropleth maps, raster fallback).

use super::generate::{PageGenCounts, PageTarget, RowCtx};
use super::{
    DesignApp, PubgenState, Value, detect_delimiter, excel, frame_with_centered_bold_title, json, locale, parse_csv_content_with_delim,
    resolve_catalog_related_file, resolve_image_file, split_chart_title,
};

fn build_chart_csv_candidates(dir: &std::path::Path, file_val: &str, clean_num: &str) -> Vec<std::path::PathBuf> {
    let under = clean_num.replace('.', "_");
    vec![
        if file_val.ends_with(".csv") { dir.join(file_val) } else { std::path::PathBuf::new() },
        std::path::PathBuf::from(file_val),
        dir.join(format!("{file_val}.csv")),
        dir.join(format!("csv/{file_val}.csv")),
        dir.join(format!("{clean_num}.csv")),
        dir.join(format!("csv/{clean_num}.csv")),
        dir.join(format!("C{clean_num}.csv")),
        dir.join(format!("c{clean_num}.csv")),
        dir.join(format!("C{under}.csv")),
        dir.join(format!("c{under}.csv")),
        dir.join(format!("M{clean_num}.csv")),
        dir.join(format!("m{clean_num}.csv")),
        dir.join(format!("M{under}.csv")),
        dir.join(format!("m{under}.csv")),
        dir.join(format!("csv/M{under}.csv")),
        dir.join(format!("csv/m{under}.csv")),
        dir.join(format!("csv/M{clean_num}.csv")),
        dir.join(format!("csv/m{clean_num}.csv")),
    ]
}

fn resolve_map_data_csv(card1_path: &str, dir: &std::path::Path, data_csv_path: &str) -> Option<std::path::PathBuf> {
    let data_rel = data_csv_path.replace('\\', "/");
    resolve_catalog_related_file(card1_path, &data_rel, "csv")
        .or_else(|| {
            let p = dir.join(&data_rel);
            p.is_file().then_some(p)
        })
        .or_else(|| {
            let p = std::path::PathBuf::from(&data_rel);
            p.is_file().then_some(p)
        })
}

fn peek_map_titles(st: &PubgenState, dir: &std::path::Path, num_val: &str, candidates: &[std::path::PathBuf]) -> (Option<String>, Option<String>) {
    let mut detected_title = None;
    let mut detected_title_en = None;

    for candidate in candidates {
        if candidate.as_os_str().is_empty() || !candidate.is_file() {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(candidate) else {
            continue;
        };
        let delim = detect_delimiter(&content);
        let grid = parse_csv_content_with_delim(&content, delim);
        let sheet_data = excel::ExcelSheetData { name: num_val.to_string(), grid, merges: Vec::new() };
        if let Some(map_info) = excel::parse_map_sheet(&sheet_data) {
            if let Some(ref t) = map_info.title
                && !t.is_empty()
            {
                detected_title = Some(t.clone());
            }
            if let Some(ref te) = map_info.title_en
                && !te.is_empty()
            {
                detected_title_en = Some(te.clone());
            }
            if let Some(csv_p) = resolve_map_data_csv(&st.card1_path, dir, &map_info.data_csv_path)
                && let Ok(csv_text) = std::fs::read_to_string(&csv_p)
                && let Ok(parsed_data) = crate::dock::pubgen::charts::spec::parse_map_data_csv(&csv_text)
            {
                if !parsed_data.title.is_empty() {
                    detected_title = Some(parsed_data.title);
                }
                if !parsed_data.title_en.is_empty() {
                    detected_title_en = Some(parsed_data.title_en);
                }
            }
            if detected_title.is_some() || detected_title_en.is_some() {
                break;
            }
        } else if let Ok(parsed_data) = crate::dock::pubgen::charts::spec::parse_map_data_csv(&content) {
            if !parsed_data.title.is_empty() {
                detected_title = Some(parsed_data.title);
            }
            if !parsed_data.title_en.is_empty() {
                detected_title_en = Some(parsed_data.title_en);
            }
            break;
        }
    }

    (detected_title, detected_title_en)
}

fn emit_chart_title_frame(
    app: &mut DesignApp,
    st: &PubgenState,
    row: &RowCtx<'_>,
    target: &PageTarget,
    eff_id_title: &str,
    eff_title_en_val: &str,
    has_dual_title_en: bool,
) -> f64 {
    let title_h = if has_dual_title_en { 60.0 } else { 48.0 };
    let title_rect = [target.margin.x0, target.margin.y0, target.margin.x1, target.margin.y0 + title_h];
    if has_dual_title_en {
        let (ch_line, title_line) = split_chart_title(eff_id_title, row.num_val, row.type_val);
        let full_text = if title_line.is_empty() {
            format!("{ch_line}{}{eff_title_en_val}", designcraft_doc::story::FORCED_LINE_BREAK)
        } else {
            format!(
                "{ch_line}{}{title_line}{}{eff_title_en_val}",
                designcraft_doc::story::FORCED_LINE_BREAK,
                designcraft_doc::story::FORCED_LINE_BREAK
            )
        };
        if let Some(story) = frame_with_centered_bold_title(app, target.spread_idx, title_rect, &full_text, Some(&st.toc_style)) {
            let b_start = full_text.len().saturating_sub(eff_title_en_val.len());
            let _ = app.run("text.select", json!({"story": story, "anchor": b_start, "focus": full_text.len()}));
            let _ = app.run("type.char", json!({"fontFamily": "Arial", "fontStyle": "Italic", "size": 9.0}));
        }
    } else if st.bilingual_output && row.title_val.contains(" / ") {
        let parts = locale::split_chart_title_parts(row.title_val);
        let line1 = format!(
            "{} / {}{}",
            parts.id_kicker,
            parts.en_kicker.as_deref().unwrap_or(""),
            if parts.number.is_empty() { String::new() } else { format!(" {}", parts.number) }
        );
        let line2 = format!("{} / {}{}", parts.id_subtitle, parts.en_subtitle.as_deref().unwrap_or(""), parts.suffix);
        let full_text = format!("{line1}{}{line2}", designcraft_doc::story::FORCED_LINE_BREAK);
        if let Some(story) = frame_with_centered_bold_title(app, target.spread_idx, title_rect, &full_text, Some(&st.toc_style)) {
            let chart_start = parts.id_kicker.chars().count() + 3;
            let chart_end = chart_start + parts.en_kicker.as_deref().unwrap_or("").chars().count();
            let line2_start = line1.chars().count() + 1;
            let sub_start = line2_start + parts.id_subtitle.chars().count() + 3;
            let sub_end = sub_start + parts.en_subtitle.as_deref().unwrap_or("").chars().count();
            let mut ranges = Vec::new();
            if chart_start < chart_end {
                ranges.push((chart_start, chart_end));
            }
            if sub_start < sub_end {
                ranges.push((sub_start, sub_end));
            }
            locale::italicize_ranges(app, story, &full_text, &ranges);
        }
    } else {
        let (ch_line, title_line) = split_chart_title(eff_id_title, row.num_val, row.type_val);
        let full_text = if title_line.is_empty() { ch_line } else { format!("{ch_line}{}{title_line}", designcraft_doc::story::FORCED_LINE_BREAK) };
        frame_with_centered_bold_title(app, target.spread_idx, title_rect, &full_text, Some(&st.toc_style));
    }
    title_h
}

fn build_map_spec(
    title_id: String,
    title_en: String,
    data_len: usize,
    geojson_path: String,
    map_palette_idx: usize,
) -> crate::dock::pubgen::charts::spec::ChartSpec {
    crate::dock::pubgen::charts::spec::ChartSpec {
        chart_type: crate::dock::pubgen::charts::spec::ChartType::Map,
        title_id,
        title_en,
        category_col: "A".into(),
        series: vec![crate::dock::pubgen::charts::spec::SeriesSpec { col: "B".into(), label_id: "Nilai".into(), label_en: "Value".into() }],
        data_start_row: 1,
        data_end_row: data_len,
        value_format: crate::dock::pubgen::charts::spec::ValueFormat::Number,
        show_value_labels: true,
        show_legend: true,
        show_grid: false,
        max_value_override: None,
        geojson_path: Some(geojson_path),
        map_palette_idx,
        include_data_table: false,
    }
}

fn resolve_chart_palette(st: &PubgenState, override_theme: Option<&str>, theme_val: &str, require_color_prefix: bool) -> Vec<String> {
    if let Some(th) = override_theme {
        vec![th.to_string()]
    } else if !theme_val.is_empty()
        && (!require_color_prefix || theme_val.starts_with('#') || theme_val.starts_with("rgb") || theme_val.starts_with("cmyk"))
    {
        vec![theme_val.to_string()]
    } else if let Some(ref th) = st.card2_theme_override {
        vec![th.clone()]
    } else if !st.cover_color_primary.is_empty() {
        vec![st.cover_color_primary.clone(), st.cover_color_accent.clone()]
    } else {
        Vec::new()
    }
}

fn try_emit_vector_map_sheet(
    app: &mut DesignApp,
    st: &PubgenState,
    dir: &std::path::Path,
    target: &PageTarget,
    map_info: &excel::MapSheetInfo,
    titles: (&str, &str, &str),
) -> bool {
    let (eff_id_title, eff_title_en_val, theme_val) = titles;
    let resolved_map = crate::dock::pubgen::addons::resolve_chart_map_spec(&map_info.map_name_or_path);
    let parsed_data = if let Some(csv_p) = resolve_map_data_csv(&st.card1_path, dir, &map_info.data_csv_path)
        && let Ok(csv_text) = std::fs::read_to_string(&csv_p)
        && let Ok(pd) = crate::dock::pubgen::charts::spec::parse_map_data_csv(&csv_text)
    {
        pd
    } else {
        let mut pd = crate::dock::pubgen::charts::spec::MapCsvData::default();
        if let Ok(geo) = crate::dock::pubgen::charts::stock_maps::load_chart_geo_map(&resolved_map) {
            for (i, feat) in geo.features.iter().enumerate() {
                let name = feat.nmdesa().or_else(|| feat.nmkec()).map(str::to_string).unwrap_or_else(|| format!("Area {}", i + 1));
                pd.categories.push(name);
                pd.values.push(((i + 1) as f64) * 10.0);
            }
        }
        pd
    };

    if parsed_data.categories.is_empty() {
        return false;
    }

    let pal_idx = map_info
        .theme
        .as_deref()
        .or((!theme_val.is_empty()).then_some(theme_val))
        .map(crate::dock::pubgen::charts::palette::find_map_palette_idx)
        .unwrap_or(0);
    let title_id = if !parsed_data.title.is_empty() {
        parsed_data.title.clone()
    } else if let Some(ref t) = map_info.title {
        t.clone()
    } else {
        eff_id_title.to_string()
    };
    let title_en = if !parsed_data.title_en.is_empty() {
        parsed_data.title_en.clone()
    } else if let Some(ref t) = map_info.title_en {
        t.clone()
    } else {
        eff_title_en_val.to_string()
    };
    let map_spec = build_map_spec(title_id, title_en, parsed_data.categories.len(), resolved_map, pal_idx);
    let chart_margin = designcraft_geom::Rect { x0: target.margin.x0, y0: target.margin.y0, x1: target.margin.x1, y1: target.margin.y1 };
    let layout = match crate::dock::pubgen::charts::layout::compute_layout(
        &map_spec,
        &parsed_data.categories,
        &[parsed_data.values],
        chart_margin,
        st.bilingual_output,
    ) {
        Ok(l) => l,
        Err(e) => {
            log::warn!("Vector map chart layout failed: {e}; falling back to raster");
            return false;
        }
    };
    let palette = resolve_chart_palette(st, map_info.theme.as_deref(), theme_val, false);
    match crate::dock::pubgen::charts::emitter::emit_chart(
        &mut app.session,
        target.spread_idx,
        &map_spec,
        &layout,
        &palette,
        st.bilingual_output,
        &st.body_font(),
    ) {
        Ok(_) => true,
        Err(e) => {
            log::warn!("Vector map chart emit failed: {e}; falling back to raster");
            false
        }
    }
}

fn try_emit_vector_chart_candidates(
    app: &mut DesignApp,
    st: &PubgenState,
    dir: &std::path::Path,
    row: &RowCtx<'_>,
    target: &PageTarget,
    candidates: &[std::path::PathBuf],
    titles: (&str, &str),
) -> bool {
    for candidate in candidates {
        if candidate.as_os_str().is_empty() || !candidate.is_file() {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(candidate) else {
            continue;
        };
        let delim = detect_delimiter(&content);
        let grid = parse_csv_content_with_delim(&content, delim);
        let sheet_data = excel::ExcelSheetData { name: row.num_val.to_string(), grid, merges: Vec::new() };

        if let Some(map_info) = excel::parse_map_sheet(&sheet_data)
            && try_emit_vector_map_sheet(app, st, dir, target, &map_info, (titles.0, titles.1, row.theme_val))
        {
            return true;
        }

        if let Some(spec) = crate::dock::pubgen::charts::spec::parse_chart_spec(&sheet_data) {
            match crate::dock::pubgen::charts::spec::extract_chart_data(&sheet_data, &spec) {
                Ok((categories, series_values)) => {
                    let chart_margin =
                        designcraft_geom::Rect { x0: target.margin.x0, y0: target.margin.y0, x1: target.margin.x1, y1: target.margin.y1 };
                    let layout = match crate::dock::pubgen::charts::layout::compute_layout(
                        &spec,
                        &categories,
                        &series_values,
                        chart_margin,
                        st.bilingual_output,
                    ) {
                        Ok(l) => l,
                        Err(e) => {
                            log::warn!("Vector chart layout failed: {e}; falling back to raster");
                            continue;
                        }
                    };
                    let palette = resolve_chart_palette(st, None, row.theme_val, true);
                    match crate::dock::pubgen::charts::emitter::emit_chart(
                        &mut app.session,
                        target.spread_idx,
                        &spec,
                        &layout,
                        &palette,
                        st.bilingual_output,
                        &st.body_font(),
                    ) {
                        Ok(_) => return true,
                        Err(e) => log::warn!("Vector chart emit failed: {e}; falling back to raster"),
                    }
                }
                Err(e) => log::warn!("Vector chart data extraction failed: {e}; falling back to raster"),
            }
        }
    }
    false
}

fn try_emit_fallback_stock_map(
    app: &mut DesignApp,
    st: &PubgenState,
    row: &RowCtx<'_>,
    target: &PageTarget,
    clean_num: &str,
    titles: (&str, &str),
) -> bool {
    let looks_like_map = row.type_val.eq_ignore_ascii_case("peta")
        || row.type_val.eq_ignore_ascii_case("map")
        || row.file_val.ends_with(".geojson")
        || row.file_val.to_lowercase().contains("desa");
    if !looks_like_map {
        return false;
    }
    let map_target = if !row.file_val.is_empty() && (row.file_val.ends_with(".geojson") || !row.file_val.ends_with(".csv")) {
        row.file_val
    } else if !clean_num.is_empty() {
        clean_num
    } else {
        "CILAMAYA_WETAN"
    };
    let resolved_target = crate::dock::pubgen::addons::resolve_chart_map_spec(map_target);
    let resolved_fallback = crate::dock::pubgen::addons::resolve_chart_map_spec("CILAMAYA_WETAN");
    let (resolved_geo_path, geo) = match crate::dock::pubgen::charts::stock_maps::load_chart_geo_map(&resolved_target) {
        Ok(g) => (resolved_target, g),
        Err(_) => match crate::dock::pubgen::charts::stock_maps::load_chart_geo_map(&resolved_fallback) {
            Ok(g) => (resolved_fallback, g),
            Err(_) => return false,
        },
    };

    let mut cats = Vec::new();
    let mut vals = Vec::new();
    for (i, feat) in geo.features.iter().enumerate() {
        let name = feat.nmdesa().or_else(|| feat.nmkec()).map(str::to_string).unwrap_or_else(|| format!("Area {}", i + 1));
        cats.push(name);
        vals.push(((i + 1) as f64) * 10.0);
    }
    if cats.is_empty() {
        return false;
    }
    let pal_idx = if !row.theme_val.is_empty() { crate::dock::pubgen::charts::palette::find_map_palette_idx(row.theme_val) } else { 0 };
    let map_spec = build_map_spec(titles.0.to_string(), titles.1.to_string(), cats.len(), resolved_geo_path, pal_idx);
    let chart_margin = designcraft_geom::Rect { x0: target.margin.x0, y0: target.margin.y0, x1: target.margin.x1, y1: target.margin.y1 };
    let Ok(layout) = crate::dock::pubgen::charts::layout::compute_layout(&map_spec, &cats, &[vals], chart_margin, st.bilingual_output) else {
        return false;
    };
    let palette = resolve_chart_palette(st, None, row.theme_val, false);
    crate::dock::pubgen::charts::emitter::emit_chart(
        &mut app.session,
        target.spread_idx,
        &map_spec,
        &layout,
        &palette,
        st.bilingual_output,
        &st.body_font(),
    )
    .is_ok()
}

pub(super) fn emit_chart_or_map_row(app: &mut DesignApp, st: &PubgenState, row: &RowCtx<'_>, target: &PageTarget, counts: &mut PageGenCounts) {
    let dir = std::path::Path::new(&st.card1_path).parent().unwrap_or(std::path::Path::new("."));
    let clean_num = excel::sanitize_filename(row.num_val);
    let c_candidates = build_chart_csv_candidates(dir, row.file_val, &clean_num);
    let is_map = row.type_val.eq_ignore_ascii_case("peta") || row.type_val.eq_ignore_ascii_case("map");
    let (detected_map_title, detected_map_title_en) = if is_map { peek_map_titles(st, dir, row.num_val, &c_candidates) } else { (None, None) };

    let eff_id_title = if !row.clean_id_title.is_empty() { row.clean_id_title } else { detected_map_title.as_deref().unwrap_or(row.clean_id_title) };
    let eff_title_en_val = if !row.title_en_val.is_empty() {
        row.title_en_val
    } else if let Some(ref dte) = detected_map_title_en {
        dte.as_str()
    } else if row.clean_en_title != row.clean_id_title {
        row.clean_en_title
    } else {
        ""
    };
    let has_dual_title_en =
        !eff_title_en_val.is_empty() && (!row.title_val.contains(" / ") || !row.title_en_val.is_empty() || detected_map_title_en.is_some());

    let title_h = emit_chart_title_frame(app, st, row, target, eff_id_title, eff_title_en_val, has_dual_title_en);

    let mut vector_rendered = try_emit_vector_chart_candidates(app, st, dir, row, target, &c_candidates, (eff_id_title, eff_title_en_val));
    if !vector_rendered {
        vector_rendered = try_emit_fallback_stock_map(app, st, row, target, &clean_num, (eff_id_title, eff_title_en_val));
    }
    if vector_rendered {
        counts.vector_charts = counts.vector_charts.saturating_add(1);
        return;
    }

    if !row.file_val.is_empty()
        && let Some(img_file) = resolve_image_file(&st.card1_path, row.file_val, &["png", "jpg", "jpeg"])
    {
        let cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
        crate::canvas::go_to_page(app, cur_page_idx);
        let img_rect = [target.margin.x0, target.margin.y0 + title_h + 8.0, target.margin.x1, target.margin.y1];
        if let Some(fid) = app
            .run("frame.create", json!({"spread": target.spread_idx, "rect": img_rect, "content": "graphic", "caret": false}))
            .ok()
            .and_then(|res| res.get("id").and_then(Value::as_u64))
        {
            let _ = app.run("file.place", json!({"path": img_file.to_string_lossy(), "frame": fid}));
            let _ = app.run("object.fit", json!({"mode": "fitProportionally", "ids": [fid]}));
            let _ = app.run("object.fit", json!({"mode": "centerContent", "ids": [fid]}));
            let _ = app.run("object.fit", json!({"mode": "fitFrameToContent", "ids": [fid]}));
            let _ = app.run("selection.set", json!({"ids": [fid]}));
            counts.inserted_images = counts.inserted_images.saturating_add(1);
        }
    }
}
