#[allow(clippy::wildcard_imports)]
use super::*;

pub(super) struct PageGenCounts {
    pub generated: usize,
    pub inserted_tables: usize,
    pub inserted_rtfs: usize,
    pub inserted_images: usize,
    pub vector_charts: usize,
}

impl PageGenCounts {
    fn new() -> Self {
        Self { generated: 0, inserted_tables: 0, inserted_rtfs: 0, inserted_images: 0, vector_charts: 0 }
    }
}

pub(super) struct PageTarget {
    pub spread_idx: usize,
    pub margin: designcraft_geom::Rect,
    pub page_bounds: designcraft_geom::Rect,
}

pub(super) struct RowCtx<'a> {
    pub raw_row: &'a [String],
    pub type_val: &'a str,
    pub num_val: &'a str,
    pub title_val: &'a str,
    pub title_en_val: &'a str,
    pub file_val: &'a str,
    pub file_en_val: &'a str,
    pub theme_val: &'a str,
    pub section_val: &'a str,
    pub section_en_val: &'a str,
    pub row_tpl_spec: &'a str,
    pub clean_id_title: &'a str,
    pub clean_en_title: &'a str,
    pub has_chapter_prefix: bool,
    pub is_preface: bool,
    pub is_preface_card: bool,
    pub is_div: bool,
    pub is_cover_or_div: bool,
    pub is_narrative_row: bool,
    pub is_preface_row: bool,
    pub row_chapter_id: Option<String>,
    pub page_before: usize,
    pub table_footer_override: Option<bool>,
}

struct CatalogCols {
    file: usize,
    template: usize,
    title_en: usize,
    file_en: usize,
    theme: Option<usize>,
    section: Option<usize>,
    section_en: Option<usize>,
    table_footer: Option<usize>,
}

impl CatalogCols {
    fn resolve(st: &PubgenState) -> Self {
        Self {
            file: effective_col(st.card1_file_col, &st.card1_headers, &["file", "filename"], 3),
            template: effective_col(st.card1_template_col, &st.card1_headers, &["template"], 4),
            title_en: effective_col(st.card1_title_en_col, &st.card1_headers, &["title_en", "titleen"], 5),
            file_en: effective_col(st.card1_file_en_col, &st.card1_headers, &["file_en", "fileen"], 6),
            theme: super::super::csv::optional_col(
                &st.card1_headers,
                &["theme", "themes", "table_theme", "tabletheme", "color", "colortheme", "warna"],
            ),
            section: super::super::csv::optional_col(&st.card1_headers, &["section", "subtitle", "subbab", "subjudul"]),
            section_en: super::super::csv::optional_col(
                &st.card1_headers,
                &["section_en", "sectionen", "subtitle_en", "subtitleen", "subbaben", "subjudulen"],
            ),
            table_footer: super::super::csv::optional_col(
                &st.card1_headers,
                &["table_footer", "tablefooter", "apply_table_footer", "footer"],
            ),
        }
    }
}

pub(crate) fn format_chapter_marker(title_id: &str, title_en: &str) -> String {
    let t_id = title_id.trim();
    let t_en = title_en.trim();
    if t_id.is_empty() {
        return t_en.to_string();
    }
    if t_en.is_empty() || t_id.contains('/') {
        return t_id.to_string();
    }
    format!("{t_id} / {t_en}")
}

pub(crate) fn extract_catalog_chapter_id(num_val: &str, type_val: &str, file_val: &str, title_val: &str) -> Option<String> {
    if let Some(ch) = crate::dock::pubgen::excel::extract_first_two_digit_number(num_val) {
        return Some(ch);
    }
    if let Some(ch) = crate::dock::pubgen::excel::extract_first_two_digit_number(type_val) {
        return Some(ch);
    }
    if let Some(ch) = crate::dock::pubgen::excel::extract_first_two_digit_number(file_val) {
        return Some(ch);
    }
    crate::dock::pubgen::excel::extract_first_two_digit_number(title_val)
}

fn is_front_matter_type(type_val: &str, title_val: &str) -> bool {
    let t = type_val.trim();
    if t.eq_ignore_ascii_case("toc") || t.to_uppercase().starts_with("TOC") {
        return true;
    }
    let lower_title = title_val.to_lowercase();
    if lower_title.contains("daftar isi") || lower_title.contains("table of contents") {
        return true;
    }
    (t.starts_with('G') || t.starts_with('g') || t.starts_with('B') || t.starts_with('b'))
        && t.len() >= 2
        && t[1..].chars().all(|c| c.is_ascii_digit())
}

pub(super) struct SectionTracker {
    pub cur_sec_chapter: Option<String>,
    pub cur_sec_start_page: usize,
    pub front_matter_sec_created: bool,
    pub body_sec_created: bool,
    pub chapter_titles: std::collections::HashMap<String, String>,
    pub is_dda: bool,
}

pub(super) struct RowSectionInfo<'a> {
    pub row_chapter_id: Option<&'a str>,
    pub page_before: usize,
    pub title_val: &'a str,
    pub title_en_val: &'a str,
    pub type_val: &'a str,
    pub is_preface_row: bool,
}

pub(super) fn apply_row_section_and_styles(app: &mut DesignApp, tracker: &mut SectionTracker, row: &RowSectionInfo<'_>) {
    let page_after = app.session.active().map(|s| s.doc.page_count()).unwrap_or(0);
    if page_after <= row.page_before {
        return;
    }

    let is_front_matter = row.is_preface_row || is_front_matter_type(row.type_val, row.title_val);

    if tracker.is_dda && is_front_matter {
        if !tracker.front_matter_sec_created {
            let start_page = row.page_before + 1;
            let pn = pubgen_core::addons::builtin_addon_extensions("bps_dda").and_then(|e| e.page_numbering);
            let style = pn.as_ref().and_then(|p| p.front_matter_style.as_deref()).unwrap_or("lowerRoman");
            let start_num = pn.as_ref().and_then(|p| p.front_matter_start).unwrap_or(1);
            let _ = app.run(
                "layout.section",
                serde_json::json!({
                    "page": start_page,
                    "startNumber": start_num,
                    "style": style,
                    "marker": "",
                }),
            );
            tracker.front_matter_sec_created = true;
        }
        return;
    }

    if let Some(ch_id) = row.row_chapter_id {
        if tracker.cur_sec_chapter.as_deref() != Some(ch_id) {
            let start_page = row.page_before + 1;
            let marker = tracker.chapter_titles.get(ch_id).cloned().unwrap_or_else(|| {
                let m = format_chapter_marker(row.title_val, row.title_en_val);
                if !m.is_empty() { m } else { format!("BAB {ch_id}") }
            });
            let mut params = serde_json::json!({ "page": start_page, "marker": marker });
            if tracker.is_dda {
                let pn = pubgen_core::addons::builtin_addon_extensions("bps_dda").and_then(|e| e.page_numbering);
                let style = pn.as_ref().and_then(|p| p.body_style.as_deref()).unwrap_or("arabic");
                let start_num = pn.as_ref().and_then(|p| p.body_start).unwrap_or(1);
                params["style"] = serde_json::json!(style);
                if !tracker.body_sec_created {
                    params["startNumber"] = serde_json::json!(start_num);
                    tracker.body_sec_created = true;
                }
            }
            let _ = app.run("layout.section", params);
            tracker.cur_sec_chapter = Some(ch_id.to_string());
            tracker.cur_sec_start_page = start_page;
        } else if is_ulasan_type(row.type_val) && tracker.cur_sec_start_page > 0 {
            let rxx_marker = format_chapter_marker(row.title_val, row.title_en_val);
            if !rxx_marker.is_empty() {
                let _ = app.run("layout.section", serde_json::json!({ "page": tracker.cur_sec_start_page, "marker": rxx_marker }));
            }
        }
    }
}

pub(super) fn apply_page_margins(app: &mut DesignApp, page_idx: usize, margins: designcraft_doc::Margins) {
    let _ = app.session.edit(|doc, _| {
        if let Some((si, pi)) = doc.page_loc(page_idx)
            && let Some(sp) = doc.spreads.get_mut(si)
        {
            let sp = std::sync::Arc::make_mut(sp);
            if let Some(pg) = sp.pages.get_mut(pi) {
                pg.margins = margins;
                pg.local_margins = true;
            }
            sp.relayout();
        }
        Ok(serde_json::Value::Null)
    });
}

fn query_page_target(app: &DesignApp, page_idx: usize) -> Result<PageTarget, String> {
    let active = app.session.active().ok_or("No active document")?;
    let (si, pi) = active.doc.page_loc(page_idx).ok_or("Page loc missing")?;
    let spread = active.doc.spreads.get(si).ok_or("Spread missing")?;
    let page = spread.pages.get(pi).ok_or("Page missing")?;
    Ok(PageTarget { spread_idx: si, margin: page.margin_rect(), page_bounds: page.bounds() })
}

pub(super) fn resolve_en_rtf_file(st: &PubgenState, file_val: &str, file_en_val: &str, require_ai_flag: bool) -> Option<std::path::PathBuf> {
    let explicit = if !file_en_val.is_empty() && !file_en_same_as_file(file_val, file_en_val) {
        resolve_catalog_related_file(&st.card1_path, file_en_val, "rtf")
    } else {
        None
    };
    let id_rtf_path = resolve_catalog_related_file(&st.card1_path, file_val, "rtf").map(|p| p.to_string_lossy().to_string());
    if let Some(en) = explicit
        && Some(en.to_string_lossy().to_string()) != id_rtf_path
    {
        return Some(en);
    }

    let p = std::path::Path::new(file_val);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let suffix_match = if !stem.is_empty() && !stem.ends_with("_en") {
        let fallback_en = if let Some(parent) = p.parent().filter(|p| !p.as_os_str().is_empty()) {
            format!("{}/{stem}_en.rtf", parent.to_string_lossy().replace('\\', "/"))
        } else {
            format!("{stem}_en.rtf")
        };
        resolve_catalog_related_file(&st.card1_path, &fallback_en, "rtf")
    } else {
        None
    };
    suffix_match
        .or_else(|| if (!require_ai_flag || st.translate_with_ai) && !file_val.is_empty() { ai::translated_body_rtf(st, file_val) } else { None })
}

pub(super) fn parse_divider_title_parts(st: &PubgenState, title_val: &str, num_val: &str, title_en_val: &str) -> (String, String, String, String) {
    let (first_word, digit_num, rest_text) = excel::split_divider_title(title_val);
    let final_num = if !digit_num.is_empty() { digit_num } else { num_val.to_string() };
    let prefix = if first_word.is_empty() || first_word.chars().all(|c| c.is_ascii_digit()) {
        "BAB".to_string()
    } else if !rest_text.is_empty() {
        first_word.clone()
    } else {
        "BAB".to_string()
    };
    let mut chapter_title = if !rest_text.is_empty() {
        rest_text
    } else if !first_word.eq_ignore_ascii_case("bab") && !first_word.chars().all(|c| c.is_ascii_digit()) {
        first_word
    } else {
        title_val.to_string()
    };

    let title_en = if st.bilingual_output {
        if !title_en_val.is_empty() {
            title_en_val.to_string()
        } else if let Some((id_t, en_t)) = locale::split_pair(&chapter_title) {
            let (id_s, en_s) = (id_t.to_string(), en_t.to_string());
            chapter_title = id_s;
            en_s
        } else {
            String::new()
        }
    } else {
        if let Some((id_t, en_t)) = locale::split_pair(&chapter_title) {
            let (id_s, en_s) = (id_t.to_string(), en_t.to_string());
            chapter_title = match st.locale {
                locale::Locale::Id => id_s,
                locale::Locale::En => en_s,
            };
        }
        String::new()
    };
    (prefix, final_num, chapter_title, title_en)
}

pub(super) fn insert_table_from_csv_file(
    app: &mut DesignApp,
    st: &PubgenState,
    tbl_file: &std::path::Path,
    theme_val: &str,
    table_footer_override: Option<bool>,
    mut cur_page_idx: usize,
    doc_margins: designcraft_doc::Margins,
) -> bool {
    let Ok(content) = std::fs::read_to_string(tbl_file) else {
        return false;
    };
    let delim = detect_delimiter(&content);
    let tbl_matrix = parse_csv_content_with_delim(&content, delim);
    if tbl_matrix.is_empty() {
        return false;
    }
    let display_matrix =
        if st.bilingual_output && st.translate_with_ai { ai::pair_cells(&tbl_matrix, &st.translations, &st.glossary) } else { tbl_matrix };
    let mut table_st = st.clone();
    if let Some(tf) = table_footer_override {
        table_st.card2_table_footer = tf;
    }
    if !theme_val.is_empty() {
        table_st.card2_theme_override = Some(theme_val.to_string());
    }
    if let Ok(info) = execute_insert_table_matrix_info(app, &table_st, Some(&display_matrix), Some(cur_page_idx)) {
        thread_overset_table(app, &mut cur_page_idx, info.story_id, info.frame_id, doc_margins);
        true
    } else {
        false
    }
}

fn resolve_chapter_entry<'a>(st: &'a PubgenState, cols: &CatalogCols, r: &'a [String]) -> (&'a str, &'a str, &'a str, &'a str, &'a str) {
    let t_val = r.get(st.card1_type_col.min(2)).map(String::as_str).unwrap_or("").trim();
    let n_val = r.get(st.card1_num_col.min(2)).map(String::as_str).unwrap_or("").trim();
    let title_v = r.get(st.card1_title_col.min(2)).map(String::as_str).unwrap_or("").trim();
    let title_en_v = r.get(cols.title_en).map(String::as_str).unwrap_or("").trim();
    let en_str = if !title_en_v.is_empty() { title_en_v } else { st.translations.get(title_v).map(String::as_str).unwrap_or("") };
    let file_v = r.get(cols.file).map(String::as_str).unwrap_or("").trim();
    (t_val, n_val, title_v, en_str, file_v)
}

fn collect_chapter_titles(st: &PubgenState, cols: &CatalogCols) -> std::collections::HashMap<String, String> {
    let mut chapter_titles = std::collections::HashMap::new();
    for r in &st.card1_records {
        let (t_val, n_val, title_v, en_str, file_v) = resolve_chapter_entry(st, cols, r);
        if is_ulasan_type(t_val)
            && let Some(ch) = extract_catalog_chapter_id(n_val, t_val, file_v, title_v)
        {
            let marker = format_chapter_marker(title_v, en_str);
            if !marker.is_empty() {
                chapter_titles.insert(ch, marker);
            }
        }
    }
    for r in &st.card1_records {
        let (t_val, n_val, title_v, en_str, file_v) = resolve_chapter_entry(st, cols, r);
        if is_divider_type(t_val)
            && let Some(ch) = extract_catalog_chapter_id(n_val, t_val, file_v, title_v)
            && let std::collections::hash_map::Entry::Vacant(e) = chapter_titles.entry(ch)
        {
            let marker = format_chapter_marker(title_v, en_str);
            if !marker.is_empty() {
                e.insert(marker);
            }
        }
    }
    chapter_titles
}

fn build_row_ctx<'a>(st: &PubgenState, cols: &CatalogCols, row: &'a [String], page_before: usize) -> RowCtx<'a> {
    let type_val = row.get(st.card1_type_col.min(2)).map(String::as_str).unwrap_or("").trim();
    let num_val = row.get(st.card1_num_col.min(2)).map(String::as_str).unwrap_or("").trim();
    let title_val = row.get(st.card1_title_col.min(2)).map(String::as_str).unwrap_or("").trim();
    let title_en_val = row.get(cols.title_en).map(String::as_str).unwrap_or("").trim();
    let file_en_val = row.get(cols.file_en).map(String::as_str).unwrap_or("").trim();
    let theme_val = cols.theme.and_then(|c| row.get(c)).map(String::as_str).unwrap_or("").trim();
    let file_val = row.get(cols.file).map(String::as_str).unwrap_or("").trim();
    let section_val = cols.section.and_then(|c| row.get(c)).map(String::as_str).unwrap_or("").trim();
    let section_en_val = cols.section_en.and_then(|c| row.get(c)).map(String::as_str).unwrap_or("").trim();
    let row_tpl_spec = row.get(cols.template).map(String::as_str).unwrap_or("").trim();
    let table_footer_override = cols.table_footer.and_then(|c| row.get(c)).map(|s| s.trim()).and_then(|s| match s.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "ya" => Some(true),
        "false" | "0" | "no" | "tidak" => Some(false),
        _ => None,
    });

    let (clean_id_title, clean_en_title) = if let Some((id_t, en_t)) = locale::split_pair(title_val) {
        (id_t, if title_en_val.is_empty() { en_t } else { title_en_val })
    } else {
        (title_val, title_en_val)
    };
    let has_chapter_prefix = clean_id_title.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case("bab"));
    let is_preface = title_val.eq_ignore_ascii_case("preface") || clean_id_title.eq_ignore_ascii_case("preface");
    let is_preface_card = is_preface
        || title_val.to_lowercase().contains("pengantar")
        || clean_id_title.to_lowercase().contains("pengantar")
        || title_en_val.eq_ignore_ascii_case("preface")
        || clean_en_title.eq_ignore_ascii_case("preface");
    let is_div = is_divider_type(type_val);
    let is_cover_or_div = is_div || type_val.eq_ignore_ascii_case("COVER");
    let is_narrative_row = type_val.eq_ignore_ascii_case("Ulasan")
        || type_val.eq_ignore_ascii_case("G")
        || type_val.eq_ignore_ascii_case("Paragraph")
        || type_val.eq_ignore_ascii_case("Narrative")
        || type_val.eq_ignore_ascii_case("Note");
    let is_cover = type_val.eq_ignore_ascii_case("COVER") || type_val.eq_ignore_ascii_case("SAMPUL");
    let is_preface_row = is_preface
        || is_preface_card
        || type_val.eq_ignore_ascii_case("G")
        || type_val.eq_ignore_ascii_case("PREFACE")
        || type_val.eq_ignore_ascii_case("Paragraph");
    let row_chapter_id = if !is_cover && !is_preface_row { extract_catalog_chapter_id(num_val, type_val, file_val, title_val) } else { None };

    RowCtx {
        raw_row: row,
        type_val,
        num_val,
        title_val,
        title_en_val,
        file_val,
        file_en_val,
        theme_val,
        section_val,
        section_en_val,
        row_tpl_spec,
        clean_id_title,
        clean_en_title,
        has_chapter_prefix,
        is_preface,
        is_preface_card,
        is_div,
        is_cover_or_div,
        is_narrative_row,
        is_preface_row,
        row_chapter_id,
        page_before,
        table_footer_override,
    }
}

fn emit_toc_placeholder_row(
    app: &mut DesignApp,
    row: &RowCtx<'_>,
    doc_margins: designcraft_doc::Margins,
    section_tracker: &mut SectionTracker,
    counts: &mut PageGenCounts,
) -> Result<(), String> {
    app.run("layout.pages.insert", json!({"count": 1}))?;
    let cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
    apply_page_margins(app, cur_page_idx, doc_margins);
    let target = query_page_target(app, cur_page_idx)?;
    let r = designcraft_geom::Rect::new(target.margin.x0, target.margin.y0, target.margin.x1, target.margin.y1);
    let _ = app.session.edit(|doc, _| {
        let layer = doc.default_layer();
        let (fid, _) =
            doc.add_text_frame(designcraft_doc::SpreadRef::Doc(target.spread_idx), r, layer, "", designcraft_doc::ParaFormat::default())?;
        if let Some(it) = doc.item_mut(fid) {
            it.label = "pubgen_toc_card".to_string();
        }
        Ok(serde_json::Value::Null)
    });
    apply_row_section_and_styles(
        app,
        section_tracker,
        &RowSectionInfo {
            row_chapter_id: None,
            page_before: row.page_before,
            title_val: row.title_val,
            title_en_val: row.title_en_val,
            type_val: row.type_val,
            is_preface_row: true,
        },
    );
    counts.generated = counts.generated.saturating_add(1);
    Ok(())
}

fn emit_div_image_row(app: &mut DesignApp, st: &PubgenState, row: &RowCtx<'_>, target: &PageTarget, counts: &mut PageGenCounts) {
    let (prefix, final_num, chapter_title, title_en) = parse_divider_title_parts(st, row.title_val, row.num_val, row.title_en_val);
    let page_bounds = target.page_bounds;
    let spread_idx = target.spread_idx;

    if !row.file_val.is_empty()
        && let Some(img_file) = resolve_image_file(&st.card1_path, row.file_val, &["png", "jpg", "jpeg"])
    {
        let cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
        crate::canvas::go_to_page(app, cur_page_idx);
        let img_rect = [page_bounds.x0, page_bounds.y0, page_bounds.x1, page_bounds.y1];
        if let Some(fid) = app
            .run("frame.create", json!({"spread": spread_idx, "rect": img_rect, "content": "graphic", "caret": false}))
            .ok()
            .and_then(|res| res.get("id").and_then(Value::as_u64))
        {
            let _ = app.run("file.place", json!({"path": img_file.to_string_lossy(), "frame": fid}));
            let _ = app.run("object.fit", json!({"mode": "fitContentToFrame", "ids": [fid]}));
            let _ = app.run("object.fit", json!({"mode": "centerContent", "ids": [fid]}));
            let _ = app.run("object.fittingOptions", json!({"ids": [fid], "fitting": "fitContentToFrame"}));
            let _ = app.run("selection.set", json!({"ids": [fid]}));
            counts.inserted_images = counts.inserted_images.saturating_add(1);
        }
    }

    if !prefix.is_empty() {
        frame_with_font_and_style(
            app,
            spread_idx,
            [page_bounds.x0 + 36.0, page_bounds.y0 + 36.0, page_bounds.x1 - 100.0, page_bounds.y0 + 72.0],
            &prefix,
            "Arial Black",
            24.0,
            None,
        );
    }
    if !final_num.is_empty() {
        frame_with_font_and_style(
            app,
            spread_idx,
            [page_bounds.x1 - 90.0, page_bounds.y0 + 36.0, page_bounds.x1 - 36.0, page_bounds.y0 + 96.0],
            &final_num,
            "Arial Black",
            40.0,
            None,
        );
    }
    if !chapter_title.is_empty() {
        frame_with_font_and_style(
            app,
            spread_idx,
            [page_bounds.x0 + 36.0, page_bounds.y0 + 78.0, page_bounds.x1 - 100.0, page_bounds.y0 + 118.0],
            &chapter_title,
            "Arial Black",
            20.0,
            Some(&st.toc_style),
        );
    }
    if st.bilingual_output && !title_en.is_empty() {
        frame_with_font_and_style(
            app,
            spread_idx,
            [page_bounds.x0 + 36.0, page_bounds.y0 + 120.0, page_bounds.x1 - 100.0, page_bounds.y0 + 150.0],
            &title_en,
            "Arial",
            16.0,
            None,
        );
    }
}

fn emit_note_or_paragraph_row(
    app: &mut DesignApp,
    st: &PubgenState,
    row: &RowCtx<'_>,
    target: &PageTarget,
    doc_margins: designcraft_doc::Margins,
    counts: &mut PageGenCounts,
) {
    let margin = target.margin;
    let spread_idx = target.spread_idx;
    let is_paragraph = row.type_val.eq_ignore_ascii_case("Paragraph");
    let has_header = !is_paragraph && !row.title_val.trim().is_empty();
    if has_header {
        let title_rect = [margin.x0, margin.y0, margin.x1, margin.y0 + 36.0];
        frame_with_centered_arial(app, spread_idx, title_rect, row.title_val.trim(), Some(TOC_NARRATIVE_STYLE));
    }

    if !row.file_val.is_empty()
        && let Some(rtf_file) = resolve_catalog_related_file(&st.card1_path, row.file_val, "rtf")
    {
        let cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
        crate::canvas::go_to_page(app, cur_page_idx);
        let rtf_rect = if has_header { [margin.x0, margin.y0 + 44.0, margin.x1, margin.y1] } else { [margin.x0, margin.y0, margin.x1, margin.y1] };
        if let Some(fid) = app
            .run("frame.create", json!({"spread": spread_idx, "rect": rtf_rect, "content": "text", "caret": false}))
            .ok()
            .and_then(|res| res.get("id").and_then(Value::as_u64))
        {
            let _ = app.run("selection.set", json!({"ids": [fid]}));
            let mut st_copy = st.clone();
            if execute_page_from_rtf(app, &mut st_copy, &rtf_file.to_string_lossy()).is_ok() {
                counts.inserted_rtfs = counts.inserted_rtfs.saturating_add(1);
                if !has_header && let Some(sid) = story_of_frame(app, fid) {
                    tag_page_title(app, sid, TOC_NARRATIVE_STYLE);
                }
                substitute_a02_placeholders(app, st);
            }
        }
    }

    if st.bilingual_output
        && row.is_preface_card
        && let Some(en_rtf_file) = resolve_en_rtf_file(st, row.file_val, row.file_en_val, true)
    {
        let cur_id_page = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
        let _ = app.run("layout.pages.insert", json!({"after": cur_id_page, "count": 1}));
        let en_page_idx = cur_id_page + 1;
        crate::canvas::go_to_page(app, en_page_idx);
        apply_page_margins(app, en_page_idx, doc_margins);

        let (en_margin, en_spread_idx) = app
            .session
            .active()
            .and_then(|a| {
                let (si, pi) = a.doc.page_loc(en_page_idx)?;
                Some((a.doc.spreads.get(si)?.pages.get(pi)?.margin_rect(), si))
            })
            .unwrap_or((margin, spread_idx));

        let en_title = if !row.title_en_val.is_empty() {
            row.title_en_val
        } else if !row.clean_en_title.is_empty() && !row.clean_en_title.eq_ignore_ascii_case(row.clean_id_title) {
            row.clean_en_title
        } else {
            "Preface"
        };

        if has_header {
            frame_with_centered_arial(
                app,
                en_spread_idx,
                [en_margin.x0, en_margin.y0, en_margin.x1, en_margin.y0 + 36.0],
                en_title.trim(),
                Some(TOC_NARRATIVE_STYLE),
            );
        }

        let rtf_rect = if has_header {
            [en_margin.x0, en_margin.y0 + 44.0, en_margin.x1, en_margin.y1]
        } else {
            [en_margin.x0, en_margin.y0, en_margin.x1, en_margin.y1]
        };
        if let Some(fid) = app
            .run("frame.create", json!({"spread": en_spread_idx, "rect": rtf_rect, "content": "text", "caret": false}))
            .ok()
            .and_then(|res| res.get("id").and_then(Value::as_u64))
        {
            let _ = app.run("selection.set", json!({"ids": [fid]}));
            let mut st_copy = st.clone();
            if execute_page_from_rtf(app, &mut st_copy, &en_rtf_file.to_string_lossy()).is_ok() {
                counts.inserted_rtfs = counts.inserted_rtfs.saturating_add(1);
                if !has_header && let Some(sid) = story_of_frame(app, fid) {
                    tag_page_title(app, sid, TOC_NARRATIVE_STYLE);
                }
            }
        }
        counts.generated = counts.generated.saturating_add(1);
    }
}

fn finalize_generated_document(app: &mut DesignApp, st: &PubgenState, is_facing: bool, counts: &PageGenCounts) -> String {
    let mut details = Vec::new();
    if counts.inserted_rtfs > 0 {
        details.push(format!("{} RTF chapter(s) placed", counts.inserted_rtfs));
    }
    if counts.vector_charts > 0 {
        details.push(format!("{} vector chart(s) rendered", counts.vector_charts));
    }
    if counts.inserted_images > 0 {
        details.push(format!("{} chart image(s) placed", counts.inserted_images));
    }
    if counts.inserted_tables > 0 {
        details.push(format!("{} tables auto-inserted", counts.inserted_tables));
    }
    let tbl_msg = if !details.is_empty() { format!(" (with {})", details.join(", ")) } else { String::new() };

    let untranslated_reviews = app
        .session
        .active()
        .map(|s| s.doc.spreads.iter().flat_map(|sp| sp.items.iter()).filter(|it| it.label == PUBGEN_EN_UNTRANSLATED_LABEL).count())
        .unwrap_or(0);
    let review_msg = if untranslated_reviews > 0 {
        format!(" {untranslated_reviews} review page(s) show Indonesian in the English column — run Translate Review.")
    } else {
        String::new()
    };

    ensure_back_cover_at_end(app);
    substitute_a02_placeholders(app, st);

    let is_dda = is_facing
        && (st.hf_style.eq_ignore_ascii_case("hf-dda")
            || st.hf_style.eq_ignore_ascii_case("dda")
            || st.hf_style.eq_ignore_ascii_case("bps-dda")
            || st.excel_cover.is_some());
    let is_brs = st.hf_style.eq_ignore_ascii_case("hf-brs") || st.hf_style.eq_ignore_ascii_case("brs") || st.active_profile().id == "bps_brs";

    if is_dda || is_brs {
        let mut hf_st = st.clone();
        let addon_id = if is_dda { "bps_dda" } else { "bps_brs" };
        if let Some(hf) = pubgen_core::addons::builtin_addon_extensions(addon_id).and_then(|e| e.header_footer) {
            hf_st.hf_style = hf.style;
            hf_st.hf_sided = 0;
            hf_st.hf_header_single = hf.header_single;
            hf_st.hf_header_left = hf.header_left;
            hf_st.hf_header_right = hf.header_right;
            if is_dda {
                let dda_footer = crate::dock::pubgen::header_footer::resolve_dda_footer_text(&hf_st);
                hf_st.hf_footer_single = dda_footer.clone();
                hf_st.hf_footer_left = dda_footer.clone();
                hf_st.hf_footer_right = dda_footer;
            } else {
                hf_st.hf_footer_single = hf.footer_single;
                hf_st.hf_footer_left = hf.footer_left;
                hf_st.hf_footer_right = hf.footer_right;
            }
            hf_st.hf_header_rule = hf.header_rule;
            hf_st.hf_footer_rule = hf.footer_rule;
            hf_st.hf_top_accent_bar = hf.top_accent_bar;
        }
        let _ = crate::dock::pubgen::header_footer::execute_apply_header_footer(app, &hf_st);
    }

    format!("Successfully generated {} pages{tbl_msg}!{review_msg}", counts.generated)
}

pub(crate) fn execute_generate_pages(app: &mut DesignApp, st: &PubgenState) -> Result<String, String> {
    if st.card1_records.is_empty() {
        return Err("No records to generate".into());
    }

    let total = st.card1_records.len();
    let (start_idx, end_idx) = if st.card1_range_all {
        (0, total)
    } else {
        let from = st.card1_range_from.clamp(1, total).saturating_sub(1);
        let to = st.card1_range_to.clamp(from + 1, total);
        (from, to)
    };
    let slice = st.card1_records.get(start_idx..end_idx).ok_or("Invalid range")?;

    ensure_para_style(app, &st.toc_style);
    ensure_para_style(app, TOC_NARRATIVE_STYLE);

    let doc_margins = {
        let active = app.session.active().ok_or("No active document")?;
        detect_document_margins(&active.doc)
    };

    if matches!(st.active_profile().id.as_str(), "bps_brs" | "bps_general_report") {
        return execute_generate_pages_brs(app, st, slice, doc_margins);
    }

    let cols = CatalogCols::resolve(st);
    let chapter_titles = collect_chapter_titles(st, &cols);
    let is_facing = app.session.active().is_some_and(|s| s.doc.settings.facing_pages);
    let is_dda = is_facing
        && (st.hf_style.eq_ignore_ascii_case("hf-dda")
            || st.hf_style.eq_ignore_ascii_case("dda")
            || st.hf_style.eq_ignore_ascii_case("bps-dda")
            || st.excel_cover.is_some());
    let mut section_tracker = SectionTracker {
        cur_sec_chapter: None,
        cur_sec_start_page: 0,
        front_matter_sec_created: false,
        body_sec_created: false,
        chapter_titles,
        is_dda,
    };
    let mut counts = PageGenCounts::new();

    for raw_row in slice {
        let page_before = app.session.active().map(|s| s.doc.page_count()).unwrap_or(0);
        let row = build_row_ctx(st, &cols, raw_row, page_before);

        if row.type_val.eq_ignore_ascii_case("TOC") || row.type_val.eq_ignore_ascii_case("Daftar") {
            emit_toc_placeholder_row(app, &row, doc_margins, &mut section_tracker, &mut counts)?;
            continue;
        }

        if super::emit_template::try_emit_template_or_divider_row(app, st, &row, doc_margins, &mut section_tracker, &mut counts)? {
            continue;
        }

        app.run("layout.pages.insert", json!({"count": 1}))?;
        apply_row_section_and_styles(
            app,
            &mut section_tracker,
            &RowSectionInfo {
                row_chapter_id: row.row_chapter_id.as_deref(),
                page_before: row.page_before,
                title_val: row.title_val,
                title_en_val: row.title_en_val,
                type_val: row.type_val,
                is_preface_row: row.is_preface_row,
            },
        );

        let cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
        apply_page_margins(app, cur_page_idx, if row.is_cover_or_div { designcraft_doc::Margins::uniform(0.0) } else { doc_margins });
        let target = query_page_target(app, cur_page_idx)?;

        if st.card1_preset == 5 {
            let parts: Vec<&str> = [row.type_val, row.num_val, row.title_val].into_iter().filter(|s| !s.is_empty()).collect();
            let line = parts.join(" ");
            if !line.is_empty() {
                frame_with_style(
                    app,
                    target.spread_idx,
                    [target.margin.x0, target.margin.y0, target.margin.x1, target.margin.y0 + 40.0],
                    &line,
                    &st.toc_style,
                );
            }
        } else if is_ulasan_type(row.type_val) || row.is_narrative_row || row.is_preface_card {
            super::emit_ulasan::emit_ulasan_or_narrative_row(app, st, &row, &target, doc_margins, &mut counts);
        } else if row.is_div {
            emit_div_image_row(app, st, &row, &target, &mut counts);
        } else if is_chart_type(row.type_val) {
            super::emit_chart_map::emit_chart_or_map_row(app, st, &row, &target, &mut counts);
        } else if row.type_val.eq_ignore_ascii_case("Note")
            || row.type_val.eq_ignore_ascii_case("G")
            || row.type_val.eq_ignore_ascii_case("Paragraph")
        {
            emit_note_or_paragraph_row(app, st, &row, &target, doc_margins, &mut counts);
        } else {
            super::emit_preset_table::emit_preset_table_row(app, st, &row, &target, doc_margins, &mut counts);
        }
        counts.generated = counts.generated.saturating_add(1);
    }

    Ok(finalize_generated_document(app, st, is_facing, &counts))
}

/// Compute `(last_roman_lowercase, last_arabic)` page numbers across the document's sections,
/// excluding the back cover page if present.
pub(super) fn compute_last_roman_and_arabic_pages(doc: &designcraft_doc::Document) -> (Option<String>, Option<String>) {
    let count = doc.page_count();
    if count == 0 {
        return (None, None);
    }
    let back_cover = crate::dock::pubgen::covers::find_back_cover_page(doc);
    let nums = doc.page_numbers(count);
    let mut last_roman = None;
    let mut last_arabic = None;

    for (abs, &num) in nums.iter().enumerate() {
        if back_cover == Some(abs) {
            continue;
        }
        let style = doc.section_of(abs).map_or(designcraft_doc::NumberStyle::Arabic, |s| s.style);
        match style {
            designcraft_doc::NumberStyle::LowerRoman | designcraft_doc::NumberStyle::UpperRoman => {
                last_roman = Some(designcraft_doc::NumberStyle::LowerRoman.format(num));
            }
            designcraft_doc::NumberStyle::Arabic => {
                last_arabic = Some(designcraft_doc::NumberStyle::Arabic.format(num));
            }
            _ => {}
        }
    }
    (last_roman, last_arabic)
}

/// Replace ASCII bracket placeholders (case-insensitive) in a `Story` while preserving run formatting.
fn substitute_placeholders_in_story(story: &mut designcraft_doc::Story, replacements: &[(&str, &str)]) {
    for &(needle_lower, value) in replacements {
        if value.is_empty() {
            continue;
        }
        loop {
            let lower = story.text.to_ascii_lowercase();
            let Some(pos) = lower.find(needle_lower) else {
                break;
            };
            story.replace(pos..pos + needle_lower.len(), value);
        }
    }
}

/// Substitute `A02.rtf` metadata placeholders (`[no_catalogue]`, `[ISSN]`, `[volume]`,
/// `[last_roman]`, `[last_page]`) across all stories in the active document.
pub(crate) fn substitute_a02_placeholders(app: &mut DesignApp, st: &PubgenState) {
    let _ = app.session.edit(|doc, _| {
        let (last_roman, last_arabic) = compute_last_roman_and_arabic_pages(doc);
        let cat = st.cover_catalogue.trim();
        let issn = st.cover_code_num.trim();
        let vol = st.cover_volume.trim();
        let roman_str = last_roman.as_deref().unwrap_or("");
        let arabic_str = last_arabic.as_deref().unwrap_or("");

        let replacements = [
            ("[no_catalogue]", cat),
            ("[issn]", issn),
            ("[volume]", vol),
            ("[last_roman]", roman_str),
            ("[last roman page number]", roman_str),
            ("[last_arabic]", arabic_str),
            ("[last arabic page number]", arabic_str),
            ("[last_page]", arabic_str),
            ("[last page number]", arabic_str),
        ];

        let story_ids: Vec<_> = doc.stories.keys().copied().collect();
        for sid in story_ids {
            if let Some(story) = doc.story_mut(sid) {
                substitute_placeholders_in_story(story, &replacements);
            }
        }
        Ok(serde_json::Value::Null)
    });
}
