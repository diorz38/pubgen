//! The page generation engine: one CSV record -> one templated document page.

use super::{
    DesignApp, DividerArtVals, PUBGEN_EN_UNTRANSLATED_LABEL, PubgenState, TOC_NARRATIVE_STYLE, Value, ai, compute_signature_placement,
    detect_delimiter, detect_document_margins, divider_art, effective_col, ensure_back_cover_at_end, ensure_para_style, ensure_swatch,
    estimate_text_width, excel, execute_insert_table_matrix_info, execute_page_from_rtf, file_en_same_as_file, frame_with_centered_arial,
    frame_with_centered_bold_title, frame_with_font_and_style, frame_with_font_full, frame_with_style, frame_with_style_info,
    harmonize_signatory_block, is_chart_type, is_divider_type, is_ulasan_type, italicize_page_stories, italicize_story, json, locale,
    parse_csv_content_with_delim, parse_table_color_theme, place_catalog_image, resolve_catalog_related_file, resolve_image_file, set_en_frame_label,
    split_chapter_title, split_chapter_title_locale, split_chart_title, story_is_overset, story_of_frame, tag_page_title, thread_overset_table,
};
#[cfg(test)]
use super::{charts, covers, toc, translate_stage};

// ---------------------------------------------------------------------------
// CSV File Ingestion (RFC 4180 parsing with quotes and delimiter sniffing)
// ---------------------------------------------------------------------------

/// Resolve a template path or template ID from a catalog specification.
///
/// Supports:
/// - Direct file path (as-is or with `.designcraft`)
/// - Path relative to the catalog file's directory
/// - Path relative to `assets/templates/` or any of its subfolders (`dividers/`, `covers/`, etc.)
/// - Template ID match from scanned template catalog (e.g. `001_ulasan_chapter` or fuzzy stem)
pub fn resolve_template_path_spec(catalog_path: &str, spec: &str) -> Option<String> {
    let clean = spec.trim().trim_matches('"').trim();
    if clean.is_empty() {
        return None;
    }

    let clean_lower = clean.to_lowercase();
    let alias_opt = match clean_lower.as_str() {
        "dividers/special_infographic_divider"
        | "special_infographic_divider"
        | "dividers/002_chapter_devider"
        | "002_chapter_devider"
        | "chapter_devider"
        | "dividers/002_batik_infographic"
        | "002_batik_infographic"
        | "batik_infographic" => Some("dividers/002_batik_infographic"),
        "dividers/001_ulasan_chapter"
        | "001_ulasan_chapter"
        | "ulasan_chapter"
        | "dividers/001_simple_chapter"
        | "001_simple_chapter"
        | "simple_chapter" => Some("dividers/001_simple_chapter"),
        _ => None,
    };

    // 1. Direct path check as-is or with .designcraft
    let direct_p = std::path::Path::new(clean);
    if direct_p.is_file() {
        return Some(clean.to_string());
    }
    let direct_ext = format!("{clean}.designcraft");
    if std::path::Path::new(&direct_ext).is_file() {
        return Some(direct_ext);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let p = dir.join(clean);
        if p.is_file() {
            return Some(p.to_string_lossy().to_string());
        }
        let p_ext = dir.join(&direct_ext);
        if p_ext.is_file() {
            return Some(p_ext.to_string_lossy().to_string());
        }
    }
    if let Some(alias) = alias_opt {
        let alias_ext = format!("{alias}.designcraft");
        if std::path::Path::new(alias).is_file() {
            return Some(alias.to_string());
        }
        if std::path::Path::new(&alias_ext).is_file() {
            return Some(alias_ext);
        }
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            let p = dir.join(alias);
            if p.is_file() {
                return Some(p.to_string_lossy().to_string());
            }
            let p_ext = dir.join(&alias_ext);
            if p_ext.is_file() {
                return Some(p_ext.to_string_lossy().to_string());
            }
        }
    }

    // 2. Relative to catalog file directory
    if !catalog_path.is_empty() {
        let cat_p = std::path::Path::new(catalog_path);
        let base_dir = if cat_p.is_file() { cat_p.parent() } else { Some(cat_p) };
        if let Some(dir) = base_dir {
            let rel = dir.join(clean);
            if rel.is_file() {
                return Some(rel.to_string_lossy().to_string());
            }
            let rel_ext = dir.join(&direct_ext);
            if rel_ext.is_file() {
                return Some(rel_ext.to_string_lossy().to_string());
            }
            let rel_tpl = dir.join("templates").join(clean);
            if rel_tpl.is_file() {
                return Some(rel_tpl.to_string_lossy().to_string());
            }
            let rel_tpl_ext = dir.join("templates").join(&direct_ext);
            if rel_tpl_ext.is_file() {
                return Some(rel_tpl_ext.to_string_lossy().to_string());
            }
        }
    }

    // 2b. Check installed add-ons' templates before falling back to bundled assets/templates
    if let Some(found) = super::addons::resolve_addon_template_path(clean) {
        return Some(found);
    }
    if let Some(alias) = alias_opt
        && let Some(found) = super::addons::resolve_addon_template_path(alias)
    {
        return Some(found);
    }

    // 3. Search in built-in add-on template roots, then standard assets/templates root
    let mut root_candidates = vec![
        std::path::PathBuf::from("assets/addons/bps_brs/templates"),
        std::path::PathBuf::from("../../assets/addons/bps_brs/templates"),
        std::path::PathBuf::from("../assets/addons/bps_brs/templates"),
        std::path::PathBuf::from("assets/addons/bps_dda/templates"),
        std::path::PathBuf::from("../../assets/addons/bps_dda/templates"),
        std::path::PathBuf::from("../assets/addons/bps_dda/templates"),
        std::path::PathBuf::from("assets/templates"),
        std::path::PathBuf::from("../../assets/templates"),
        std::path::PathBuf::from("../assets/templates"),
    ];
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        root_candidates.push(exe_dir.join("assets").join("addons").join("bps_brs").join("templates"));
        root_candidates.push(exe_dir.join("assets").join("addons").join("bps_dda").join("templates"));
        root_candidates.push(exe_dir.join("assets").join("templates"));
        root_candidates.push(exe_dir.join("templates"));
    }
    for root in root_candidates.into_iter().filter(|p| p.is_dir()) {
        // Direct under assets/templates
        let p1 = root.join(clean);
        if p1.is_file() {
            return Some(p1.to_string_lossy().to_string());
        }
        let p1_ext = root.join(&direct_ext);
        if p1_ext.is_file() {
            return Some(p1_ext.to_string_lossy().to_string());
        }

        // Try under subcategories (dividers, covers, front_matter, data_tables, infographics, articles)
        let subcats = ["dividers", "data_tables", "front_matter", "covers", "infographics", "articles"];
        for sub in subcats {
            let sub_p = root.join(sub).join(clean);
            if sub_p.is_file() {
                return Some(sub_p.to_string_lossy().to_string());
            }
            let sub_p_ext = root.join(sub).join(&direct_ext);
            if sub_p_ext.is_file() {
                return Some(sub_p_ext.to_string_lossy().to_string());
            }
        }

        // Match against template catalogue IDs (e.g. "001_ulasan_chapter" or fuzzy matching stem)
        let scanned = designcraft_engine::cmd::template::scan_template_catalog(&root);
        let clean_lower = clean.to_lowercase();
        // Exact ID match
        if let Some(found) = scanned.iter().find(|t| t.id.to_lowercase() == clean_lower) {
            return Some(found.path.to_string_lossy().to_string());
        }
        if let Some(alias) = alias_opt {
            let alias_stem = alias.strip_prefix("dividers/").unwrap_or(alias);
            if let Some(found) = scanned.iter().find(|t| t.id.to_lowercase() == alias_stem) {
                return Some(found.path.to_string_lossy().to_string());
            }
        }
        // If numeric 1-3 digits (e.g. "002" or "2"), check for divider templates with matching prefix
        if clean.len() <= 3 && clean.chars().all(|c| c.is_ascii_digit()) {
            let padded = format!("{:03}_", clean.parse::<u32>().unwrap_or(0));
            if let Some(found) = scanned.iter().find(|t| t.category == "dividers" && t.id.starts_with(&padded)) {
                return Some(found.path.to_string_lossy().to_string());
            }
            if let Some(found) = scanned.iter().find(|t| t.id.starts_with(&padded)) {
                return Some(found.path.to_string_lossy().to_string());
            }
        }
        // Substring / suffix / prefix match on ID
        if let Some(found) = scanned.iter().find(|t| {
            let id_l = t.id.to_lowercase();
            id_l.contains(&clean_lower) || clean_lower.contains(&id_l)
        }) {
            return Some(found.path.to_string_lossy().to_string());
        }
    }

    None
}

pub(super) struct TemplatePostProcessCtx<'a> {
    pub is_cover_or_div: bool,
    pub doc_margins: designcraft_doc::Margins,
    pub is_narrative_row: bool,
    pub title_val: &'a str,
    pub type_val: &'a str,
}

/// Post-process an applied template page: margins, text styles, and narrative styling.
pub(super) fn post_process_template_applied_page(
    app: &mut DesignApp,
    st: &PubgenState,
    applied_info: &Value,
    ctx: TemplatePostProcessCtx<'_>,
) -> Option<u64> {
    let TemplatePostProcessCtx { is_cover_or_div, doc_margins, is_narrative_row, title_val, type_val } = ctx;
    let mut table_placeholder_id = None;
    let mut title_slot_ids = Vec::new();
    let mut story_ids_to_tag = Vec::new();
    let mut body_story_ids = Vec::new();
    let mut image_slot_ids = Vec::new();
    // Dual Lang Mode: the divider's English title boxes (styled after the loop below).
    let mut title_en_stories: Vec<designcraft_doc::StoryId> = Vec::new();
    if let Some(items) = applied_info.get("items").and_then(Value::as_array) {
        if let Some(active) = app.session.active() {
            for it_id_val in items {
                if let Some(it_id) = it_id_val.as_u64() {
                    let item_id = designcraft_doc::ItemId(it_id);
                    if let Some(loc) = active.doc.find(item_id)
                        && let designcraft_doc::SpreadRef::Doc(si) = loc.spread
                        && let Some(spread) = active.doc.spreads.get(si)
                        && let Some(item) = spread.items.iter().find(|i| i.id == item_id)
                    {
                        if st.bilingual_output
                            && type_val.eq_ignore_ascii_case("Divider")
                            && item.label.starts_with("#slot:text:title_en")
                            && let Some(tf) = item.text_frame()
                            && !title_en_stories.contains(&tf.story)
                        {
                            title_en_stories.push(tf.story);
                        }
                        if item.label.starts_with("#slot:table")
                            || (item.label.contains("table") && !matches!(item.content, designcraft_doc::Content::Text(_)))
                        {
                            table_placeholder_id = Some(it_id);
                        } else if (item.label.contains("title") || item.label.contains("chapter_title"))
                            && let Some(tf) = item.text_frame()
                        {
                            if item.label.starts_with("#slot:text:table_title") {
                                title_slot_ids.push(it_id);
                            }
                            story_ids_to_tag.push(tf.story);
                        } else if item.label.starts_with("#slot:story:")
                            && let Some(tf) = item.text_frame()
                        {
                            body_story_ids.push(tf.story);
                        } else if item.label.contains("image") || item.label.contains("photo") || item.label.contains("hero") {
                            image_slot_ids.push(it_id);
                        }
                    }
                }
            }
        }

        // Dual Lang Mode: the divider's title_en textbox is 22 pt italic with a black
        // stroke behind the fill.
        for sid in title_en_stories {
            let len = app.session.active().and_then(|a| a.doc.story(sid)).map(|story| story.text.len()).unwrap_or(0);
            if len > 0 {
                let _ = app.run("text.select", json!({"story": sid, "anchor": 0, "focus": len}));
                let _ = app.run("type.char", json!({"size": 22.0, "fontStyle": "Italic", "stroke": "[Black]", "strokeBehindFill": true}));
            }
        }

        // A wrapped table title must grow its frame (heightOnly) instead of spilling
        // over the table slot below it.
        for id in title_slot_ids {
            let _ = app.run("object.fit", json!({"mode": "fitFrameToContent", "axis": "height", "ids": [id]}));
            let _ = app.run("object.textFrameOptions", json!({"autoSize": "heightOnly", "autoSizeReference": "topLeft", "ids": [id]}));
        }

        for img_id in image_slot_ids {
            let fit_mode = if is_cover_or_div { "fitContentToFrame" } else { "fitProportionally" };
            let _ = app.run("object.fit", json!({"mode": fit_mode, "ids": [img_id]}));
            let _ = app.run("object.fit", json!({"mode": "centerContent", "ids": [img_id]}));
            let _ = app.run("object.fittingOptions", json!({"ids": [img_id], "fitting": fit_mode}));
            let _ = app.run("object.stroke", json!({"swatch": "[None]", "ids": [img_id]}));
        }

        if !story_ids_to_tag.is_empty()
            && let Some(active) = app.session.active_mut()
        {
            // A narrative page (the G and Ulasan sheets) carries the narrative style, so the
            // paragraph table of contents lists it and nothing else.
            let title_style = if is_narrative_row { TOC_NARRATIVE_STYLE.to_string() } else { st.toc_style.clone() };
            let doc = std::sync::Arc::make_mut(&mut active.doc);
            for sid in story_ids_to_tag {
                if let Some(story) = doc.story_mut(sid) {
                    for p in &mut story.paras {
                        p.style = title_style.clone();
                    }
                }
            }
        }

        // A sheet with no title line (or Paragraph card) puts the RTF at the top of the page, so the page's title is
        // the RTF's own heading: tag that paragraph for the paragraph table of contents.
        if (title_val.trim().is_empty() || type_val.eq_ignore_ascii_case("Paragraph"))
            && (is_narrative_row || type_val.eq_ignore_ascii_case("Note") || type_val.eq_ignore_ascii_case("Paragraph"))
        {
            for sid in body_story_ids {
                tag_page_title(app, sid, TOC_NARRATIVE_STYLE);
            }
        }
    }

    // 1. Update page margins for modular template:
    // DIV/COVER: margins = 0.0 (adjust to Page Size)
    // Content page: margins = doc_margins (adjust to Page Margin)
    let page_margins_info = app.session.edit(|doc, _| {
        let cur_p = doc.page_count().saturating_sub(1);
        if let Some((si, pi)) = doc.page_loc(cur_p)
            && let Some(sp) = doc.spreads.get_mut(si)
        {
            let sp = std::sync::Arc::make_mut(sp);
            if let Some(pg) = sp.pages.get_mut(pi) {
                pg.margins = if is_cover_or_div { designcraft_doc::Margins::uniform(0.0) } else { doc_margins };
                pg.local_margins = true;
            }
            sp.relayout();
            if let Some(pg) = sp.pages.get(pi) {
                return Ok(serde_json::json!({
                    "x0": pg.margin_rect().x0,
                    "x1": pg.margin_rect().x1,
                    "page_x0": pg.bounds().x0,
                    "page_w": pg.bounds().width(),
                }));
            }
        }
        Ok(serde_json::Value::Null)
    });

    // For content pages (not COVER or DIV), adjust template items to follow page margins
    if !is_cover_or_div
        && let Ok(info_val) = page_margins_info
        && let (Some(m_x0), Some(m_x1), Some(pg_x0), Some(pg_w)) = (
            info_val.get("x0").and_then(Value::as_f64),
            info_val.get("x1").and_then(Value::as_f64),
            info_val.get("page_x0").and_then(Value::as_f64),
            info_val.get("page_w").and_then(Value::as_f64),
        )
        && let Some(items) = applied_info.get("items").and_then(Value::as_array)
    {
        let item_ids: Vec<designcraft_doc::ItemId> = items.iter().filter_map(Value::as_u64).map(designcraft_doc::ItemId).collect();

        let _ = app.session.edit(|doc, _| {
            for &it_id in &item_ids {
                if let Some(it) = doc.item_mut(it_id)
                    && let Some(pb) = it.path.bounds()
                {
                    // Calculate item coordinates relative to its parent page
                    let rel_x0 = pb.x0 - pg_x0;
                    let rel_x1 = pb.x1 - pg_x0;

                    // Template items originally placed at template's default margin (36pt)
                    let at_left_margin = (rel_x0 - 36.0).abs() < 4.0;
                    let at_right_margin = (rel_x1 - (pg_w - 36.0)).abs() < 4.0;

                    if at_left_margin && at_right_margin {
                        it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(m_x0, pb.y0, m_x1, pb.y1));
                    } else if at_left_margin {
                        let new_x1 = (m_x0 + pb.width()).min(m_x1);
                        it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(m_x0, pb.y0, new_x1, pb.y1));
                    } else if at_right_margin {
                        let new_x0 = (m_x1 - pb.width()).max(m_x0);
                        it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(new_x0, pb.y0, m_x1, pb.y1));
                    }
                }
            }
            Ok(serde_json::Value::Null)
        });
    }

    table_placeholder_id
}

/// The template text/story/image slots for one Page-from-CSV record in Modular Template
/// Mode, plus how many image/RTF files resolved (for the generation status counts).
/// Pure over `(row columns, state)` — no app, no document — so it is unit-testable.
struct RowSlots {
    text: serde_json::Map<String, Value>,
    story: serde_json::Map<String, Value>,
    image: serde_json::Map<String, Value>,
    images_resolved: usize,
    rtfs_resolved: usize,
}

fn populate_divider_text_slots(
    text: &mut serde_json::Map<String, Value>,
    num_val: &str,
    title_val: &str,
    title_en_val: &str,
    is_preface: bool,
    st: &PubgenState,
) {
    let (first_word, digit_num, rest_text) = excel::split_divider_title(title_val);
    let prefix = if first_word.is_empty() || first_word.chars().all(|c| c.is_ascii_digit()) {
        "BAB".to_string()
    } else if !rest_text.is_empty() {
        first_word.clone()
    } else {
        "BAB".to_string()
    };
    text.insert("first_word".into(), json!(prefix));
    text.insert("prefix".into(), json!(prefix));
    text.insert("chapter_prefix".into(), json!(prefix));
    text.insert("title_prefix".into(), json!(prefix));

    let final_digit = if !digit_num.is_empty() { digit_num } else { num_val.to_string() };
    text.insert("chapter_num".into(), json!(final_digit));
    text.insert("number".into(), json!(final_digit));
    text.insert("digit".into(), json!(final_digit));
    text.insert("num".into(), json!(final_digit));

    let mut final_title = if !rest_text.is_empty() {
        rest_text
    } else if !first_word.eq_ignore_ascii_case("bab") && !first_word.chars().all(|c| c.is_ascii_digit()) {
        first_word
    } else {
        title_val.to_string()
    };

    let title_en = if st.bilingual_output {
        if !title_en_val.is_empty() {
            title_en_val.to_string()
        } else if let Some(en) =
            st.translations.get(final_title.trim()).or_else(|| st.translations.get(title_val.trim())).map(String::as_str).filter(|s| !s.is_empty())
        {
            en.to_string()
        } else if let Some((id_t, en_t)) = locale::split_pair(&final_title) {
            let (id_s, en_s) = (id_t.to_string(), en_t.to_string());
            final_title = id_s;
            en_s
        } else {
            String::new()
        }
    } else {
        if let Some((id_t, en_t)) = locale::split_pair(&final_title) {
            let (id_s, en_s) = (id_t.to_string(), en_t.to_string());
            final_title = match st.locale {
                locale::Locale::Id => id_s,
                locale::Locale::En => en_s,
            };
        }
        String::new()
    };

    text.insert("chapter_title".into(), json!(final_title));
    text.insert("title".into(), json!(final_title));
    text.insert("rest".into(), json!(final_title));
    text.insert("title_rest".into(), json!(final_title));
    if !is_preface {
        text.insert("title_en".into(), json!(title_en));
        text.insert("chapter_title_en".into(), json!(title_en));
    }
}

fn row_template_slots(
    type_val: &str,
    num_val: &str,
    title_val: &str,
    title_en_val: &str,
    file_val: &str,
    is_preface: bool,
    st: &PubgenState,
) -> RowSlots {
    let mut text = serde_json::Map::new();
    let mut story = serde_json::Map::new();
    let mut image = serde_json::Map::new();
    let mut images_resolved = 0usize;
    let mut rtfs_resolved = 0usize;

    let file_opt = Some(file_val).filter(|s| !s.is_empty());

    if is_divider_type(type_val) {
        populate_divider_text_slots(&mut text, num_val, title_val, title_en_val, is_preface, st);

        // Shape with color #e5007e is placeholder for image in col image
        if let Some(file_str) = file_opt
            && let Some(img_file) = resolve_image_file(&st.card1_path, file_str, &["png", "jpg", "jpeg", "pdf"])
        {
            image.insert("image".into(), json!(img_file.to_string_lossy()));
            image.insert("photo".into(), json!(img_file.to_string_lossy()));
            image.insert("hero".into(), json!(img_file.to_string_lossy()));
            image.insert("divider_image".into(), json!(img_file.to_string_lossy()));
            images_resolved = 1;
        }
    } else if is_ulasan_type(type_val) {
        let (clean_id_title, _) = match locale::split_pair(title_val) {
            Some((id_t, en_t)) => (id_t, en_t),
            None => (title_val, ""),
        };
        let (ch_line, title_line) = split_chapter_title(clean_id_title, num_val);
        text.insert("chapter_num".into(), json!(ch_line));
        text.insert("chapter_title".into(), json!(title_line));
        text.insert("title".into(), json!(title_line));
        text.insert("number".into(), json!(ch_line));
        if let Some(file_str) = file_opt
            && let Some(rtf_file) = resolve_catalog_related_file(&st.card1_path, file_str, "rtf")
        {
            story.insert("narrative_body".into(), json!(rtf_file.to_string_lossy()));
            rtfs_resolved = 1;
        }
    } else if type_val.eq_ignore_ascii_case("Image") || type_val.eq_ignore_ascii_case("Graphic") {
        let note_title = title_val.trim();
        text.insert("title".into(), json!(note_title));
        // Translated caption (T7): the explicit title_en column wins, then the session
        // map — the same precedence the divider, chart and table branches use.
        if st.bilingual_output {
            let en = if !title_en_val.is_empty() {
                title_en_val.to_string()
            } else {
                st.translations.get(note_title).map(String::as_str).unwrap_or_default().to_string()
            };
            if !en.is_empty() {
                text.insert("title_en".into(), json!(en));
            }
        }
        if let Some(file_str) = file_opt
            && let Some(img_file) = resolve_image_file(&st.card1_path, file_str, &["png", "jpg", "jpeg"])
        {
            image.insert("image".into(), json!(img_file.to_string_lossy()));
            image.insert("photo".into(), json!(img_file.to_string_lossy()));
            images_resolved = 1;
        }
    } else if type_val.eq_ignore_ascii_case("Note") || type_val.eq_ignore_ascii_case("G") || type_val.eq_ignore_ascii_case("Paragraph") {
        let note_title = title_val.trim();
        text.insert("title".into(), json!(note_title));
        text.insert("note_title".into(), json!(note_title));
        if let Some(file_str) = file_opt
            && let Some(rtf_file) = resolve_catalog_related_file(&st.card1_path, file_str, "rtf")
        {
            story.insert("note_body".into(), json!(rtf_file.to_string_lossy()));
            rtfs_resolved = 1;
        }
    } else if is_chart_type(type_val) {
        let (ch_line, title_line) = split_chart_title(title_val, num_val, type_val);
        text.insert("chart_num".into(), json!(ch_line));
        text.insert("chart_title".into(), json!(title_line));
        text.insert("title".into(), json!(title_line));
        text.insert("number".into(), json!(ch_line));
        if st.bilingual_output && !title_en_val.is_empty() {
            text.insert("chart_title_en".into(), json!(title_en_val));
            text.insert("title_en".into(), json!(title_en_val));
        } else if st.bilingual_output
            && let Some(en) =
                st.translations.get(title_line.trim()).or_else(|| st.translations.get(title_val.trim())).map(String::as_str).filter(|s| !s.is_empty())
        {
            text.insert("chart_title_en".into(), json!(en));
            text.insert("title_en".into(), json!(en));
        }
        if let Some(file_str) = file_opt
            && let Some(img_file) = resolve_image_file(&st.card1_path, file_str, &["png", "jpg", "jpeg"])
        {
            image.insert("chart_image".into(), json!(img_file.to_string_lossy()));
            image.insert("image".into(), json!(img_file.to_string_lossy()));
            images_resolved = 1;
        }
    } else {
        let (id_title, en_title_opt) =
            excel::split_and_harmonize_table_title(title_val, if title_en_val.is_empty() { None } else { Some(title_en_val) });
        let id_title = super::toc::strip_tablepage_title_prefix(&id_title, num_val, type_val).to_string();
        let en_title_opt = en_title_opt.map(|en| super::toc::strip_tablepage_title_prefix(&en, num_val, "Table").to_string());
        // AI translation (plan §4): an explicit ` / ` pair wins, else the session map.
        let en_title_opt = match en_title_opt {
            Some(en) => Some(en),
            None if st.bilingual_output => st
                .translations
                .get(id_title.trim())
                .or_else(|| st.translations.get(title_val.trim()))
                .map(String::as_str)
                .filter(|s| !s.is_empty())
                .map(|en| super::toc::strip_tablepage_title_prefix(en, num_val, "Table").to_string()),
            None => None,
        };
        let formatted_num = excel::format_table_number(num_val, file_val);
        if st.bilingual_output || en_title_opt.is_some() {
            let kind_en = format!("{} {}", locale::words(locale::Locale::En).table, formatted_num);
            text.insert("table_num".into(), json!(format!("{} {}", locale::words(locale::Locale::Id).table, formatted_num)));
            text.insert("table_kind_en".into(), json!(kind_en));
            text.insert("table_title".into(), json!(id_title));
            text.insert("table_title_en".into(), json!(en_title_opt.unwrap_or_default()));
            text.insert("title".into(), json!(id_title));
            text.insert("number".into(), json!(formatted_num));
        } else {
            let table_title_val = match st.locale {
                locale::Locale::Id => id_title,
                locale::Locale::En => en_title_opt.unwrap_or(id_title),
            };
            let prof = st.active_profile();
            text.insert("table_num".into(), json!(format!("{} {}", locale::table_prefix(Some(&prof), st.locale), formatted_num)));
            text.insert("table_kind_en".into(), json!(""));
            text.insert("table_title".into(), json!(table_title_val));
            text.insert("table_title_en".into(), json!(""));
            text.insert("title".into(), json!(table_title_val));
            text.insert("number".into(), json!(formatted_num));
        }
    }

    RowSlots { text, story, image, images_resolved, rtfs_resolved }
}

/// Format Subtitle for a table page header in uppercase, returning (formatted_text, slash_char_offset_opt).
/// The English portion after '/' (including '/') is styled Bold Italic, while the preceding
/// number and Indonesian text are styled Bold Regular.
/// e.g. ("Tabel 02.01 Wilayah Administratif", Some("Table 02.01 Administrative Area"))
/// -> ("2.1 WILAYAH ADMINISTRATIF/ADMINISTRATIVE AREA", Some(24))
pub fn format_table_page_subtitle(id_raw: &str, en_raw_opt: Option<&str>) -> Option<(String, Option<usize>)> {
    let id_trimmed = id_raw.trim();
    if id_trimmed.is_empty() {
        return None;
    }

    // Check if id_raw has an inline slash "ID / EN"
    let (id_candidate, en_candidate) = if en_raw_opt.is_none() || en_raw_opt.unwrap_or("").trim().is_empty() {
        if let Some((left, right)) = id_trimmed.split_once('/') { (left.trim(), Some(right.trim())) } else { (id_trimmed, None) }
    } else {
        (id_trimmed, en_raw_opt)
    };

    let id_after_kw = super::toc::strip_section_keywords(id_candidate);

    let (num, id_text) = if let Some((first, rest)) = id_after_kw.split_once(char::is_whitespace) {
        let first_clean = first.trim_end_matches(['.', ':', ',']);
        if first_clean.chars().all(|c| c.is_ascii_digit() || c == '.') && first_clean.chars().any(|c| c.is_ascii_digit()) {
            (super::toc::normalize_toc_number(first_clean), rest.trim())
        } else {
            (String::new(), id_after_kw)
        }
    } else {
        let first_clean = id_after_kw.trim_end_matches(['.', ':', ',']);
        if first_clean.chars().all(|c| c.is_ascii_digit() || c == '.') && first_clean.chars().any(|c| c.is_ascii_digit()) {
            (super::toc::normalize_toc_number(first_clean), "")
        } else {
            (String::new(), id_after_kw)
        }
    };

    let en_text = if let Some(en_raw) = en_candidate {
        let en_trimmed = en_raw.trim();
        if en_trimmed.is_empty() {
            String::new()
        } else {
            let en_after_kw = super::toc::strip_section_keywords(en_trimmed);
            if let Some((first, rest)) = en_after_kw.split_once(char::is_whitespace) {
                let first_clean = first.trim_end_matches(['.', ':', ',']);
                if first_clean.chars().all(|c| c.is_ascii_digit() || c == '.') && first_clean.chars().any(|c| c.is_ascii_digit()) {
                    rest.trim().to_string()
                } else {
                    en_after_kw.to_string()
                }
            } else {
                let first_clean = en_after_kw.trim_end_matches(['.', ':', ',']);
                if first_clean.chars().all(|c| c.is_ascii_digit() || c == '.') && first_clean.chars().any(|c| c.is_ascii_digit()) {
                    String::new()
                } else {
                    en_after_kw.to_string()
                }
            }
        }
    } else {
        String::new()
    };

    let id_upper = id_text.trim().to_uppercase();
    let en_upper = en_text.trim().to_uppercase();

    let part1 = if !num.is_empty() { if !id_upper.is_empty() { format!("{num} {id_upper}") } else { num } } else { id_upper };

    if part1.is_empty() && en_upper.is_empty() {
        return None;
    }

    if !en_upper.is_empty() {
        let slash_idx = part1.chars().count();
        let full_text = format!("{part1}/{en_upper}");
        Some((full_text, Some(slash_idx)))
    } else {
        Some((part1, None))
    }
}

mod emit_chart_map;
mod emit_preset_table;
mod emit_template;
mod emit_ulasan;
mod generate;
mod narrative;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use generate::{execute_generate_pages, substitute_a02_placeholders};
use narrative::execute_generate_pages_brs;
#[cfg(test)]
use narrative::{
    bab_title_parts, ensure_brs_heading_styles, ensure_general_report_heading_styles, format_brs_narrative_story,
    format_general_report_narrative_story, get_brs_page_metrics, split_bab_title,
};
