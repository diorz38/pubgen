//! Modular template page application and procedural divider fallback emitters.

use super::generate::{
    PageGenCounts, RowCtx, RowSectionInfo, SectionTracker, apply_page_margins, apply_row_section_and_styles, insert_table_from_csv_file,
    parse_divider_title_parts, resolve_en_rtf_file,
};
use super::{
    DesignApp, DividerArtVals, PubgenState, RowSlots, TemplatePostProcessCtx, Value, divider_art, is_divider_type, is_ulasan_type,
    italicize_page_stories, json, post_process_template_applied_page, resolve_image_file, resolve_template_path_spec, row_template_slots,
    split_chapter_title_locale,
};

fn is_divider_only_template_name(spec: &str) -> bool {
    let lower = spec.to_lowercase();
    lower.contains("002")
        || lower.contains("batik")
        || lower.contains("infographic")
        || lower.contains("chapter_devider")
        || lower.contains("special_infographic_divider")
}

pub(super) fn resolve_explicit_template_path(st: &PubgenState, row: &RowCtx<'_>) -> Option<String> {
    let explicit = if !row.row_tpl_spec.is_empty() { resolve_template_path_spec(&st.card1_path, row.row_tpl_spec) } else { None };
    if !is_ulasan_type(row.type_val) {
        return explicit;
    }
    let ep = explicit?;
    if is_divider_only_template_name(&ep) {
        if st.card1_preset == 6 { resolve_template_path_spec(&st.card1_path, "001_simple_chapter") } else { None }
    } else {
        Some(ep)
    }
}

fn pick_template_path(st: &PubgenState, row: &RowCtx<'_>, explicit_tpl_path: Option<&str>) -> String {
    let raw_tpl = if let Some(ep) = explicit_tpl_path {
        ep.to_string()
    } else if !st.card1_template_path.trim().is_empty() {
        let custom_tpl = st.card1_template_path.trim().to_string();
        if is_ulasan_type(row.type_val) && is_divider_only_template_name(&custom_tpl) {
            "assets/templates/dividers/001_simple_chapter.designcraft".to_string()
        } else {
            custom_tpl
        }
    } else if is_divider_type(row.type_val) {
        "assets/templates/dividers/002_batik_infographic.designcraft".to_string()
    } else if is_ulasan_type(row.type_val) {
        "assets/templates/dividers/001_simple_chapter.designcraft".to_string()
    } else if row.type_val.eq_ignore_ascii_case("Note") || row.type_val.eq_ignore_ascii_case("G") || row.type_val.eq_ignore_ascii_case("Paragraph") {
        "assets/templates/front_matter/001_publication_note.designcraft".to_string()
    } else {
        "assets/templates/data_tables/001_single_table_standard.designcraft".to_string()
    };
    resolve_template_path_spec(&st.card1_path, &raw_tpl).unwrap_or(raw_tpl)
}

fn build_template_apply_params(
    st: &PubgenState,
    tpl_path: &str,
    text_slots: serde_json::Map<String, Value>,
    story_slots: serde_json::Map<String, Value>,
    image_slots: serde_json::Map<String, Value>,
    image_fitting: &str,
) -> Value {
    let mut params = json!({
        "path": tpl_path,
        "slots": {
            "text": text_slots,
            "story": story_slots,
            "image": image_slots,
        },
        "image_fitting": image_fitting,
        "palette": {
            "Primary": st.cover_color_primary.trim(),
            "Accent": st.cover_color_accent.trim(),
            "Dark": st.cover_color_dark.trim(),
        }
    });
    if !st.doc_language.trim().is_empty() {
        params["lang"] = json!(st.doc_language.trim());
    }
    params
}

fn emit_template_en_spread(
    app: &mut DesignApp,
    st: &PubgenState,
    row: &RowCtx<'_>,
    tpl_path: &str,
    doc_margins: designcraft_doc::Margins,
    counts: &mut PageGenCounts,
) {
    if !st.bilingual_output {
        return;
    }
    let Some(en_rtf_file) = resolve_en_rtf_file(st, row.file_val, row.file_en_val, true) else {
        return;
    };

    if !row.is_preface_card && is_ulasan_type(row.type_val) {
        let (en_ch_line, en_title_line) = if row.has_chapter_prefix {
            if !row.clean_en_title.is_empty() {
                (format!("CHAPTER {}", row.num_val), row.clean_en_title.to_string())
            } else if let Ok(en_bytes) = std::fs::read(&en_rtf_file)
                && let Ok(imp) = designcraft_textimport::import("review_en.rtf", &en_bytes)
                && let Some(first_para) = imp.story.text.lines().map(str::trim).find(|l| !l.is_empty())
            {
                split_chapter_title_locale(first_para, row.num_val, true)
            } else {
                (format!("CHAPTER {}", row.num_val), row.clean_id_title.to_string())
            }
        } else {
            let title = if !row.clean_en_title.is_empty() { row.clean_en_title } else { row.clean_id_title };
            (String::new(), title.to_string())
        };

        let mut en_text_slots = serde_json::Map::new();
        en_text_slots.insert("chapter_num".into(), json!(en_ch_line));
        en_text_slots.insert("chapter_title".into(), json!(en_title_line));
        en_text_slots.insert("title".into(), json!(en_title_line));
        en_text_slots.insert("number".into(), json!(en_ch_line));

        let mut en_story_slots = serde_json::Map::new();
        en_story_slots.insert("narrative_body".into(), json!(en_rtf_file.to_string_lossy()));

        let params = build_template_apply_params(st, tpl_path, en_text_slots, en_story_slots, serde_json::Map::new(), "fitProportionally");
        if let Ok(en_applied) = app.run("template.page.apply", params) {
            post_process_template_applied_page(
                app,
                st,
                &en_applied,
                TemplatePostProcessCtx {
                    is_cover_or_div: false,
                    doc_margins,
                    is_narrative_row: row.is_narrative_row,
                    title_val: row.title_val,
                    type_val: row.type_val,
                },
            );
            let en_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
            italicize_page_stories(app, en_page_idx, en_page_idx);
            counts.inserted_rtfs = counts.inserted_rtfs.saturating_add(1);
            counts.generated = counts.generated.saturating_add(1);
        }
    } else if row.is_preface_card {
        let en_title = if !row.title_en_val.is_empty() {
            row.title_en_val.to_string()
        } else if !row.clean_en_title.is_empty() && !row.clean_en_title.eq_ignore_ascii_case(row.clean_id_title) {
            row.clean_en_title.to_string()
        } else {
            "Preface".to_string()
        };

        let mut en_text_slots = serde_json::Map::new();
        en_text_slots.insert("title".into(), json!(en_title));
        en_text_slots.insert("note_title".into(), json!(en_title));

        let mut en_story_slots = serde_json::Map::new();
        en_story_slots.insert("note_body".into(), json!(en_rtf_file.to_string_lossy()));

        let params = build_template_apply_params(st, tpl_path, en_text_slots, en_story_slots, serde_json::Map::new(), "fitProportionally");
        if let Ok(en_applied) = app.run("template.page.apply", params) {
            post_process_template_applied_page(
                app,
                st,
                &en_applied,
                TemplatePostProcessCtx {
                    is_cover_or_div: false,
                    doc_margins,
                    is_narrative_row: row.is_narrative_row,
                    title_val: &en_title,
                    type_val: row.type_val,
                },
            );
            counts.inserted_rtfs = counts.inserted_rtfs.saturating_add(1);
            counts.generated = counts.generated.saturating_add(1);
        }
    }
}

fn emit_procedural_divider_row(
    app: &mut DesignApp,
    st: &PubgenState,
    row: &RowCtx<'_>,
    section_tracker: &mut SectionTracker,
    counts: &mut PageGenCounts,
) -> Result<(), String> {
    app.run("layout.pages.insert", json!({"count": 1}))?;
    apply_row_section_and_styles(
        app,
        section_tracker,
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
    crate::canvas::go_to_page(app, cur_page_idx);
    apply_page_margins(app, cur_page_idx, designcraft_doc::Margins::uniform(0.0));

    let (pw, ph, spread_idx, page_x) = {
        let active = app.session.active().ok_or("No active document")?;
        let (si, pi) = active.doc.page_loc(cur_page_idx).ok_or("Page loc missing")?;
        let spread = active.doc.spreads.get(si).ok_or("Spread missing")?;
        let page = spread.pages.get(pi).ok_or("Page missing")?;
        (page.width, page.height, si, page.bounds().x0)
    };

    let (prefix, final_num, chapter_title, title_en) = parse_divider_title_parts(st, row.title_val, row.num_val, row.title_en_val);
    let resolved_img = (!row.file_val.is_empty()).then(|| resolve_image_file(&st.card1_path, row.file_val, &["png", "jpg", "jpeg"])).flatten();
    let img_str = resolved_img.as_ref().map(|p| p.to_string_lossy().to_string());

    let div_vals = DividerArtVals {
        spread_idx,
        pw,
        ph,
        primary: st.cover_color_primary.trim(),
        accent: st.cover_color_accent.trim(),
        dark: st.cover_color_dark.trim(),
        first_word: &prefix,
        chapter_num: &final_num,
        chapter_title: &chapter_title,
        title_en: &title_en,
        image_path: img_str.as_deref(),
    };

    let row_tpl_lower = row.row_tpl_spec.to_lowercase();
    let style_choice = if row_tpl_lower.contains("simple") || row_tpl_lower.contains("001") { 1 } else { 2 };

    let before_ids: std::collections::HashSet<u64> =
        app.session.active().and_then(|a| a.doc.spreads.get(spread_idx)).map(|sp| sp.items.iter().map(|it| it.id.0).collect()).unwrap_or_default();
    let div_res = divider_art::generate_divider(app, div_vals, style_choice);
    if page_x.abs() > 0.01 {
        let new_ids: Vec<u64> = app
            .session
            .active()
            .and_then(|a| a.doc.spreads.get(spread_idx))
            .map(|sp| sp.items.iter().filter(|it| !before_ids.contains(&it.id.0)).map(|it| it.id.0).collect())
            .unwrap_or_default();
        if !new_ids.is_empty() {
            let _ = app.run("transform.move", json!({"ids": new_ids, "dx": page_x, "dy": 0.0, "content": true}));
        }
    }
    div_res?;
    if img_str.is_some() {
        counts.inserted_images = counts.inserted_images.saturating_add(1);
    }
    counts.generated = counts.generated.saturating_add(1);
    Ok(())
}

/// Returns `Ok(true)` if the row was handled by Modular Template Mode or Procedural Divider Fallback.
pub(super) fn try_emit_template_or_divider_row(
    app: &mut DesignApp,
    st: &PubgenState,
    row: &RowCtx<'_>,
    doc_margins: designcraft_doc::Margins,
    section_tracker: &mut SectionTracker,
    counts: &mut PageGenCounts,
) -> Result<bool, String> {
    let explicit_tpl_path = resolve_explicit_template_path(st, row);
    if !((explicit_tpl_path.is_some() || st.card1_preset == 6 || row.is_div) && (!row.is_preface_card || explicit_tpl_path.is_some())) {
        return Ok(false);
    }

    let tpl_path = pick_template_path(st, row, explicit_tpl_path.as_deref());
    if std::path::Path::new(&tpl_path).exists() {
        let RowSlots { text: text_slots, story: story_slots, image: image_slots, images_resolved, rtfs_resolved } =
            row_template_slots(row.type_val, row.num_val, row.title_val, row.title_en_val, row.file_val, row.is_preface, st);
        counts.inserted_images = counts.inserted_images.saturating_add(images_resolved);
        counts.inserted_rtfs = counts.inserted_rtfs.saturating_add(rtfs_resolved);

        let image_fitting = if row.is_div { "fitContentToFrame" } else { "fitProportionally" };
        let apply_params = build_template_apply_params(st, &tpl_path, text_slots, story_slots, image_slots, image_fitting);
        if let Ok(applied_info) = app.run("template.page.apply", apply_params) {
            apply_row_section_and_styles(
                app,
                section_tracker,
                &RowSectionInfo {
                    row_chapter_id: row.row_chapter_id.as_deref(),
                    page_before: row.page_before,
                    title_val: row.title_val,
                    title_en_val: row.title_en_val,
                    type_val: row.type_val,
                    is_preface_row: row.is_preface_row,
                },
            );
            let table_placeholder_id = post_process_template_applied_page(
                app,
                st,
                &applied_info,
                TemplatePostProcessCtx {
                    is_cover_or_div: row.is_cover_or_div,
                    doc_margins,
                    is_narrative_row: row.is_narrative_row,
                    title_val: row.title_val,
                    type_val: row.type_val,
                },
            );
            counts.generated = counts.generated.saturating_add(1);

            if st.card1_auto_insert_tables
                && !row.file_val.is_empty()
                && let Some(tbl_file) = super::resolve_catalog_related_file(&st.card1_path, row.file_val, "csv")
            {
                if let Some(tbl_slot_id) = table_placeholder_id {
                    let _ = app.run("edit.clear", json!({"ids": [tbl_slot_id]}));
                }
                let cur_page_idx = applied_info
                    .get("page")
                    .and_then(Value::as_u64)
                    .map(|p| p as usize)
                    .unwrap_or_else(|| app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0));
                if insert_table_from_csv_file(app, st, &tbl_file, row.theme_val, row.table_footer_override, cur_page_idx, doc_margins) {
                    counts.inserted_tables = counts.inserted_tables.saturating_add(1);
                }
            }

            emit_template_en_spread(app, st, row, &tpl_path, doc_margins, counts);
            return Ok(true);
        }
    }

    if row.is_div {
        emit_procedural_divider_row(app, st, row, section_tracker, counts)?;
        return Ok(true);
    }

    Ok(false)
}
