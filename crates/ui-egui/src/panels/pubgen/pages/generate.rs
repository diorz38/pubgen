#[allow(clippy::wildcard_imports)]
use super::*;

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
    // GXX or BXX: G or B followed immediately by digits, e.g. G01, G02, B01, B02
    if (t.starts_with('G') || t.starts_with('g') || t.starts_with('B') || t.starts_with('b'))
        && t.len() >= 2
        && t[1..].chars().all(|c| c.is_ascii_digit())
    {
        return true;
    }
    false
}

struct SectionTracker {
    cur_sec_chapter: Option<String>,
    cur_sec_start_page: usize,
    front_matter_sec_created: bool,
    body_sec_created: bool,
    chapter_titles: std::collections::HashMap<String, String>,
    is_dda: bool,
}

struct RowSectionInfo<'a> {
    row_chapter_id: Option<&'a str>,
    page_before: usize,
    title_val: &'a str,
    title_en_val: &'a str,
    type_val: &'a str,
    is_preface_row: bool,
}

fn apply_row_section_and_styles(app: &mut DesignApp, tracker: &mut SectionTracker, row: &RowSectionInfo<'_>) {
    let page_after = app.session.active().map(|s| s.doc.page_count()).unwrap_or(0);
    if page_after <= row.page_before {
        return;
    }

    let is_front_matter = row.is_preface_row || is_front_matter_type(row.type_val, row.title_val);

    if tracker.is_dda && is_front_matter {
        if !tracker.front_matter_sec_created {
            let start_page = row.page_before + 1;
            let _ = app.run(
                "layout.section",
                serde_json::json!({
                    "page": start_page,
                    "startNumber": 1,
                    "style": "lowerRoman",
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
            let mut params = serde_json::json!({
                "page": start_page,
                "marker": marker,
            });
            if tracker.is_dda {
                params["style"] = serde_json::json!("arabic");
                if !tracker.body_sec_created {
                    params["startNumber"] = serde_json::json!(1);
                    tracker.body_sec_created = true;
                }
            }
            let _ = app.run("layout.section", params);
            tracker.cur_sec_chapter = Some(ch_id.to_string());
            tracker.cur_sec_start_page = start_page;
        } else if is_ulasan_type(row.type_val) && tracker.cur_sec_start_page > 0 {
            let rxx_marker = format_chapter_marker(row.title_val, row.title_en_val);
            if !rxx_marker.is_empty() {
                let _ = app.run(
                    "layout.section",
                    serde_json::json!({
                        "page": tracker.cur_sec_start_page,
                        "marker": rxx_marker,
                    }),
                );
            }
        }
    }
}

#[allow(clippy::cognitive_complexity)]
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
    let mut generated_count = 0usize;
    let mut inserted_tables_count = 0usize;
    let mut inserted_rtfs_count = 0usize;
    let mut inserted_images_count = 0usize;
    let mut vector_charts_count = 0usize;

    // Every preset tags its title (or the combined TOC line) with the TOC paragraph style, so the
    // Quick Actions "Add TOC" lists one entry per generated page. The narrative pages (the G and
    // Ulasan sheets) carry the narrative style instead, so the paragraph list names them alone.
    ensure_para_style(app, &st.toc_style);
    ensure_para_style(app, TOC_NARRATIVE_STYLE);

    let doc_margins = {
        let active = app.session.active().ok_or("No active document")?;
        detect_document_margins(&active.doc)
    };

    if matches!(st.active_profile().id.as_str(), "bps_brs" | "bps_general_report") {
        return execute_generate_pages_brs(app, st, slice, doc_margins);
    }

    let file_col = effective_col(st.card1_file_col, &st.card1_headers, &["file", "filename"], 3);
    let template_col = effective_col(st.card1_template_col, &st.card1_headers, &["template"], 4);
    let title_en_col = effective_col(st.card1_title_en_col, &st.card1_headers, &["title_en", "titleen"], 5);
    let file_en_col = effective_col(st.card1_file_en_col, &st.card1_headers, &["file_en", "fileen"], 6);
    let theme_col = effective_col(999, &st.card1_headers, &["theme", "themes", "table_theme", "tabletheme", "color", "colortheme", "warna"], 999);
    let section_col = effective_col(999, &st.card1_headers, &["section", "subtitle", "subbab", "subjudul"], 999);
    let section_en_col =
        effective_col(999, &st.card1_headers, &["section_en", "sectionen", "subtitle_en", "subtitleen", "subbaben", "subjudulen"], 999);

    let mut chapter_titles: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for r in &st.card1_records {
        let t_val = r.get(st.card1_type_col.min(2)).map(String::as_str).unwrap_or("").trim();
        let n_val = r.get(st.card1_num_col.min(2)).map(String::as_str).unwrap_or("").trim();
        let title_v = r.get(st.card1_title_col.min(2)).map(String::as_str).unwrap_or("").trim();
        let title_en_v = r.get(title_en_col).map(String::as_str).unwrap_or("").trim();
        let en_str = if !title_en_v.is_empty() { title_en_v } else { st.translations.get(title_v).map(String::as_str).unwrap_or("") };
        let file_v = r.get(file_col).map(String::as_str).unwrap_or("").trim();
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
        let t_val = r.get(st.card1_type_col.min(2)).map(String::as_str).unwrap_or("").trim();
        let n_val = r.get(st.card1_num_col.min(2)).map(String::as_str).unwrap_or("").trim();
        let title_v = r.get(st.card1_title_col.min(2)).map(String::as_str).unwrap_or("").trim();
        let title_en_v = r.get(title_en_col).map(String::as_str).unwrap_or("").trim();
        let en_str = if !title_en_v.is_empty() { title_en_v } else { st.translations.get(title_v).map(String::as_str).unwrap_or("") };
        let file_v = r.get(file_col).map(String::as_str).unwrap_or("").trim();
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

    for row in slice {
        let type_val = row.get(st.card1_type_col.min(2)).map(String::as_str).unwrap_or("").trim();
        let num_val = row.get(st.card1_num_col.min(2)).map(String::as_str).unwrap_or("").trim();
        let title_val = row.get(st.card1_title_col.min(2)).map(String::as_str).unwrap_or("").trim();
        let title_en_val = row.get(title_en_col).map(String::as_str).unwrap_or("").trim();
        let file_en_val = row.get(file_en_col).map(String::as_str).unwrap_or("").trim();
        let theme_val = row.get(theme_col).map(String::as_str).unwrap_or("").trim();
        let file_val = row.get(file_col).map(String::as_str).unwrap_or("").trim();
        let section_val = row.get(section_col).map(String::as_str).unwrap_or("").trim();
        let section_en_val = row.get(section_en_col).map(String::as_str).unwrap_or("").trim();

        let page_before = app.session.active().map(|s| s.doc.page_count()).unwrap_or(0);

        let is_toc_row = type_val.eq_ignore_ascii_case("TOC") || type_val.eq_ignore_ascii_case("Daftar");
        if is_toc_row {
            app.run("layout.pages.insert", json!({"count": 1}))?;
            let cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
            let _ = app.session.edit(|doc, _| {
                if let Some((si, pi)) = doc.page_loc(cur_page_idx)
                    && let Some(sp) = doc.spreads.get_mut(si)
                {
                    let sp = std::sync::Arc::make_mut(sp);
                    if let Some(pg) = sp.pages.get_mut(pi) {
                        pg.margins = doc_margins;
                        pg.local_margins = true;
                    }
                    sp.relayout();
                }
                Ok(serde_json::Value::Null)
            });

            // Add placeholder frame on this TOC page so it can be identified and targeted in card order
            let (margin, spread_idx) = {
                let active = app.session.active().ok_or("No active document")?;
                let doc = &active.doc;
                let (si, pi) = doc.page_loc(cur_page_idx).ok_or("Page loc missing")?;
                let spread = doc.spreads.get(si).ok_or("Spread missing")?;
                let page = spread.pages.get(pi).ok_or("Page missing")?;
                (page.margin_rect(), si)
            };
            let r = designcraft_geom::Rect::new(margin.x0, margin.y0, margin.x1, margin.y1);
            let _ = app.session.edit(|doc, _| {
                let layer = doc.default_layer();
                let (fid, _) =
                    doc.add_text_frame(designcraft_doc::SpreadRef::Doc(spread_idx), r, layer, "", designcraft_doc::ParaFormat::default())?;
                if let Some(it) = doc.item_mut(fid) {
                    it.label = "pubgen_toc_card".to_string();
                }
                Ok(serde_json::Value::Null)
            });

            apply_row_section_and_styles(
                app,
                &mut section_tracker,
                &RowSectionInfo { row_chapter_id: None, page_before, title_val, title_en_val, type_val, is_preface_row: true },
            );

            generated_count = generated_count.saturating_add(1);
            continue;
        }

        let (clean_id_title, clean_en_title) = if let Some((id_t, en_t)) = locale::split_pair(title_val) {
            (id_t, if title_en_val.is_empty() { en_t } else { title_en_val })
        } else {
            (title_val, title_en_val)
        };
        let has_chapter_prefix = clean_id_title.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case("bab"));
        // The preface stays single-language: it is not processed in Dual Lang Mode.
        let is_preface = title_val.eq_ignore_ascii_case("preface") || clean_id_title.eq_ignore_ascii_case("preface");
        let is_preface_card = is_preface
            || title_val.to_lowercase().contains("pengantar")
            || clean_id_title.to_lowercase().contains("pengantar")
            || title_en_val.eq_ignore_ascii_case("preface")
            || clean_en_title.eq_ignore_ascii_case("preface");
        let is_div = is_divider_type(type_val);
        let is_cover_or_div = is_div || type_val.eq_ignore_ascii_case("COVER");
        // The narrative sheets: `GXX` (the front matter) and `RXX` (the chapter reviews). Their
        // pages are the ones the paragraph table of contents lists.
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

        let row_tpl_spec = row.get(template_col).map(String::as_str).unwrap_or("").trim();
        let explicit_tpl_path = if !row_tpl_spec.is_empty() { resolve_template_path_spec(&st.card1_path, row_tpl_spec) } else { None };

        // GUARD: An Ulasan narrative review chapter must NEVER use a graphic divider-only template
        // (such as 002_batik_infographic) because it has no story slot for the narrative RTF body.
        let explicit_tpl_path = if is_ulasan_type(type_val) {
            if let Some(ref ep) = explicit_tpl_path {
                let ep_lower = ep.to_lowercase();
                if ep_lower.contains("002")
                    || ep_lower.contains("batik")
                    || ep_lower.contains("infographic")
                    || ep_lower.contains("chapter_devider")
                    || ep_lower.contains("special_infographic_divider")
                {
                    if st.card1_preset == 6 { resolve_template_path_spec(&st.card1_path, "001_simple_chapter") } else { None }
                } else {
                    Some(ep.clone())
                }
            } else {
                None
            }
        } else {
            explicit_tpl_path
        };

        if (explicit_tpl_path.is_some() || st.card1_preset == 6 || is_div) && (!is_preface_card || explicit_tpl_path.is_some()) {
            // Modular Template Mode: delegate to template engine
            let raw_tpl = if let Some(ref ep) = explicit_tpl_path {
                ep.clone()
            } else if !st.card1_template_path.trim().is_empty() {
                let custom_tpl = st.card1_template_path.trim().to_string();
                if is_ulasan_type(type_val) {
                    let custom_lower = custom_tpl.to_lowercase();
                    if custom_lower.contains("002")
                        || custom_lower.contains("batik")
                        || custom_lower.contains("infographic")
                        || custom_lower.contains("chapter_devider")
                        || custom_lower.contains("special_infographic_divider")
                    {
                        "assets/templates/dividers/001_simple_chapter.designcraft".to_string()
                    } else {
                        custom_tpl
                    }
                } else {
                    custom_tpl
                }
            } else if is_divider_type(type_val) {
                "assets/templates/dividers/002_batik_infographic.designcraft".to_string()
            } else if is_ulasan_type(type_val) {
                "assets/templates/dividers/001_simple_chapter.designcraft".to_string()
            } else if type_val.eq_ignore_ascii_case("Note") || type_val.eq_ignore_ascii_case("G") || type_val.eq_ignore_ascii_case("Paragraph") {
                "assets/templates/front_matter/001_publication_note.designcraft".to_string()
            } else {
                "assets/templates/data_tables/001_single_table_standard.designcraft".to_string()
            };

            let tpl_path = resolve_template_path_spec(&st.card1_path, &raw_tpl).unwrap_or(raw_tpl);

            if std::path::Path::new(&tpl_path).exists() {
                let RowSlots { text: text_slots, story: story_slots, image: image_slots, images_resolved, rtfs_resolved } =
                    row_template_slots(type_val, num_val, title_val, title_en_val, file_val, is_preface, st);
                inserted_images_count = inserted_images_count.saturating_add(images_resolved);
                inserted_rtfs_count = inserted_rtfs_count.saturating_add(rtfs_resolved);

                let mut apply_params = json!({
                    "path": tpl_path,
                    "slots": {
                        "text": text_slots,
                        "story": story_slots,
                        "image": image_slots,
                    },
                    "image_fitting": if is_div { "fitContentToFrame" } else { "fitProportionally" },
                    "palette": {
                        "Primary": st.cover_color_primary.trim(),
                        "Accent": st.cover_color_accent.trim(),
                        "Dark": st.cover_color_dark.trim(),
                    }
                });
                if !st.doc_language.trim().is_empty() {
                    apply_params["lang"] = json!(st.doc_language.trim());
                }
                let apply_res = app.run("template.page.apply", apply_params);

                if let Ok(applied_info) = apply_res {
                    apply_row_section_and_styles(
                        app,
                        &mut section_tracker,
                        &RowSectionInfo { row_chapter_id: row_chapter_id.as_deref(), page_before, title_val, title_en_val, type_val, is_preface_row },
                    );
                    let table_placeholder_id = post_process_template_applied_page(
                        app,
                        st,
                        &applied_info,
                        super::TemplatePostProcessCtx { is_cover_or_div, doc_margins, is_narrative_row, title_val, type_val },
                    );
                    generated_count = generated_count.saturating_add(1);

                    // Auto-insert table from CSV if enabled and present
                    if st.card1_auto_insert_tables
                        && let Some(file_str) = Some(file_val).filter(|s| !s.is_empty())
                        && let Some(tbl_file) = resolve_catalog_related_file(&st.card1_path, file_str, "csv")
                        && let Ok(content) = std::fs::read_to_string(&tbl_file)
                    {
                        if let Some(tbl_slot_id) = table_placeholder_id {
                            let _ = app.run("edit.clear", json!({"ids": [tbl_slot_id]}));
                        }
                        let delim = detect_delimiter(&content);
                        let tbl_matrix = parse_csv_content_with_delim(&content, delim);
                        if !tbl_matrix.is_empty() {
                            // Dual Lang + AI: one table, two lines per cell (id\u{2028}en);
                            // skipped cells (numbers, aliases) stay single-line (plan §4.1).
                            let display_matrix = if st.bilingual_output && st.translate_with_ai {
                                ai::pair_cells(&tbl_matrix, &st.translations, &st.glossary)
                            } else {
                                tbl_matrix
                            };
                            let mut cur_page_idx = applied_info
                                .get("page")
                                .and_then(Value::as_u64)
                                .map(|p| p as usize)
                                .unwrap_or_else(|| app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0));
                            let mut table_st = st.clone();
                            if !theme_val.is_empty() {
                                table_st.card2_theme_override = Some(theme_val.to_string());
                            }
                            if let Ok(info) = execute_insert_table_matrix_info(app, &table_st, Some(&display_matrix), Some(cur_page_idx)) {
                                thread_overset_table(app, &mut cur_page_idx, info.story_id, info.frame_id, doc_margins);
                                inserted_tables_count = inserted_tables_count.saturating_add(1);
                            }
                        }
                    }

                    // Sequential EN spread for Ulasan — the preface is not processed in Dual
                    // Lang Mode. With AI translation, a missing or same-as-Indonesian
                    // file_en uses the temp RTF built from the translated paragraphs (plan §4).
                    let en_rtf_resolved = if !file_en_val.is_empty() && !file_en_same_as_file(file_val, file_en_val) {
                        resolve_catalog_related_file(&st.card1_path, file_en_val, "rtf")
                    } else {
                        let p = std::path::Path::new(file_val);
                        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                        let fallback_en = if !stem.is_empty() && !stem.ends_with("_en") {
                            if let Some(parent) = p.parent().filter(|p| !p.as_os_str().is_empty()) {
                                format!("{}/{stem}_en.rtf", parent.to_string_lossy().replace('\\', "/"))
                            } else {
                                format!("{stem}_en.rtf")
                            }
                        } else {
                            String::new()
                        };
                        resolve_catalog_related_file(&st.card1_path, &fallback_en, "rtf")
                            .or_else(|| if st.translate_with_ai && !file_val.is_empty() { ai::translated_body_rtf(st, file_val) } else { None })
                    };

                    let is_preface_card = is_preface
                        || title_val.to_lowercase().contains("pengantar")
                        || clean_id_title.to_lowercase().contains("pengantar")
                        || title_en_val.eq_ignore_ascii_case("preface");

                    if st.bilingual_output
                        && !is_preface_card
                        && is_ulasan_type(type_val)
                        && let Some(en_rtf_file) = en_rtf_resolved.as_ref()
                    {
                        let (en_ch_line, en_title_line) = if has_chapter_prefix {
                            if !clean_en_title.is_empty() {
                                (format!("CHAPTER {num_val}"), clean_en_title.to_string())
                            } else if let Ok(en_bytes) = std::fs::read(en_rtf_file)
                                && let Ok(imp) = designcraft_textimport::import("review_en.rtf", &en_bytes)
                                && let Some(first_para) = imp.story.text.lines().map(str::trim).find(|l| !l.is_empty())
                            {
                                split_chapter_title_locale(first_para, num_val, true)
                            } else {
                                (format!("CHAPTER {num_val}"), clean_id_title.to_string())
                            }
                        } else {
                            (String::new(), if !clean_en_title.is_empty() { clean_en_title.to_string() } else { clean_id_title.to_string() })
                        };

                        let mut en_text_slots = serde_json::Map::new();
                        en_text_slots.insert("chapter_num".into(), json!(en_ch_line));
                        en_text_slots.insert("chapter_title".into(), json!(en_title_line));
                        en_text_slots.insert("title".into(), json!(en_title_line));
                        en_text_slots.insert("number".into(), json!(en_ch_line));

                        let mut en_story_slots = serde_json::Map::new();
                        en_story_slots.insert("narrative_body".into(), json!(en_rtf_file.to_string_lossy()));

                        let mut en_apply_params = json!({
                            "path": tpl_path,
                            "slots": {
                                "text": en_text_slots,
                                "story": en_story_slots,
                                "image": serde_json::Map::new(),
                            },
                            "image_fitting": "fitProportionally",
                            "palette": {
                                "Primary": st.cover_color_primary.trim(),
                                "Accent": st.cover_color_accent.trim(),
                                "Dark": st.cover_color_dark.trim(),
                            }
                        });
                        if !st.doc_language.trim().is_empty() {
                            en_apply_params["lang"] = json!(st.doc_language.trim());
                        }

                        if let Ok(en_applied) = app.run("template.page.apply", en_apply_params) {
                            post_process_template_applied_page(
                                app,
                                st,
                                &en_applied,
                                super::TemplatePostProcessCtx { is_cover_or_div: false, doc_margins, is_narrative_row, title_val, type_val },
                            );
                            let en_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
                            italicize_page_stories(app, en_page_idx, en_page_idx);
                            inserted_rtfs_count = inserted_rtfs_count.saturating_add(1);
                            generated_count = generated_count.saturating_add(1);
                        }
                    } else if st.bilingual_output
                        && is_preface_card
                        && let Some(en_rtf_file) = en_rtf_resolved.as_ref()
                    {
                        let en_title = if !title_en_val.is_empty() {
                            title_en_val.to_string()
                        } else if !clean_en_title.is_empty() && !clean_en_title.eq_ignore_ascii_case(clean_id_title) {
                            clean_en_title.to_string()
                        } else {
                            "Preface".to_string()
                        };

                        let mut en_text_slots = serde_json::Map::new();
                        en_text_slots.insert("title".into(), json!(en_title));
                        en_text_slots.insert("note_title".into(), json!(en_title));

                        let mut en_story_slots = serde_json::Map::new();
                        en_story_slots.insert("note_body".into(), json!(en_rtf_file.to_string_lossy()));

                        let mut en_apply_params = json!({
                            "path": tpl_path,
                            "slots": {
                                "text": en_text_slots,
                                "story": en_story_slots,
                                "image": serde_json::Map::new(),
                            },
                            "image_fitting": "fitProportionally",
                            "palette": {
                                "Primary": st.cover_color_primary.trim(),
                                "Accent": st.cover_color_accent.trim(),
                                "Dark": st.cover_color_dark.trim(),
                            }
                        });
                        if !st.doc_language.trim().is_empty() {
                            en_apply_params["lang"] = json!(st.doc_language.trim());
                        }

                        if let Ok(en_applied) = app.run("template.page.apply", en_apply_params) {
                            post_process_template_applied_page(
                                app,
                                st,
                                &en_applied,
                                super::TemplatePostProcessCtx {
                                    is_cover_or_div: false,
                                    doc_margins,
                                    is_narrative_row,
                                    title_val: &en_title,
                                    type_val,
                                },
                            );
                            inserted_rtfs_count = inserted_rtfs_count.saturating_add(1);
                            generated_count = generated_count.saturating_add(1);
                        }
                    }

                    continue;
                }
            }

            // Procedural Divider Fallback (Option 1: like Cover template, works without assets on disk)
            if is_div {
                app.run("layout.pages.insert", json!({"count": 1}))?;
                apply_row_section_and_styles(
                    app,
                    &mut section_tracker,
                    &RowSectionInfo { row_chapter_id: row_chapter_id.as_deref(), page_before, title_val, title_en_val, type_val, is_preface_row },
                );
                let cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
                crate::canvas::go_to_page(app, cur_page_idx);
                let _ = app.session.edit(|doc, _| {
                    if let Some((si, pi)) = doc.page_loc(cur_page_idx)
                        && let Some(sp) = doc.spreads.get_mut(si)
                    {
                        let sp = std::sync::Arc::make_mut(sp);
                        if let Some(pg) = sp.pages.get_mut(pi) {
                            pg.margins = designcraft_doc::Margins::uniform(0.0);
                            pg.local_margins = true;
                        }
                        sp.relayout();
                    }
                    Ok(serde_json::Value::Null)
                });

                let (pw, ph, spread_idx, page_x) = {
                    let active = app.session.active().ok_or("No active document")?;
                    let (si, pi) = active.doc.page_loc(cur_page_idx).ok_or("Page loc missing")?;
                    let spread = active.doc.spreads.get(si).ok_or("Spread missing")?;
                    let page = spread.pages.get(pi).ok_or("Page missing")?;
                    (page.width, page.height, si, page.bounds().x0)
                };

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

                let resolved_img = if let Some(file_str) = Some(file_val).filter(|s| !s.is_empty()) {
                    resolve_image_file(&st.card1_path, file_str, &["png", "jpg", "jpeg"])
                } else {
                    None
                };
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

                let row_tpl_lower = row_tpl_spec.to_lowercase();
                let style_choice = if row_tpl_lower.contains("simple") || row_tpl_lower.contains("001") { 1 } else { 2 };

                let before_ids: std::collections::HashSet<u64> = app
                    .session
                    .active()
                    .and_then(|a| a.doc.spreads.get(spread_idx))
                    .map(|sp| sp.items.iter().map(|it| it.id.0).collect())
                    .unwrap_or_default();
                let div_res = divider_art::generate_divider(app, div_vals, style_choice);
                // The procedural art is authored page-local (x from 0): shift it onto the
                // divider page when that page is the right-hand page of a facing spread.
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
                    inserted_images_count = inserted_images_count.saturating_add(1);
                }
                generated_count = generated_count.saturating_add(1);
                continue;
            }
        }

        // 1. Insert Page
        app.run("layout.pages.insert", json!({"count": 1}))?;

        // Apply section numbering / styles immediately so repaginate() runs BEFORE placing items and querying margins
        apply_row_section_and_styles(
            app,
            &mut section_tracker,
            &RowSectionInfo { row_chapter_id: row_chapter_id.as_deref(), page_before, title_val, title_en_val, type_val, is_preface_row },
        );

        // Adjust page margins:
        // - DIV/COVER sheet: adjusts to Page Size (margins = 0)
        // - Content pages: adjust with Page Margin (margins = doc_margins)
        let cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
        let _ = app.session.edit(|doc, _| {
            if let Some((si, pi)) = doc.page_loc(cur_page_idx)
                && let Some(sp) = doc.spreads.get_mut(si)
            {
                let sp = std::sync::Arc::make_mut(sp);
                if let Some(pg) = sp.pages.get_mut(pi) {
                    pg.margins = if is_cover_or_div { designcraft_doc::Margins::uniform(0.0) } else { doc_margins };
                    pg.local_margins = true;
                }
                sp.relayout();
            }
            Ok(serde_json::Value::Null)
        });

        // 2. Query Page Bounds & Margins
        let (margin, page_bounds, spread_idx) = {
            let active = app.session.active().ok_or("No active document")?;
            let doc = &active.doc;
            let (si, pi) = doc.page_loc(cur_page_idx).ok_or("Page loc missing")?;
            let spread = doc.spreads.get(si).ok_or("Spread missing")?;
            let page = spread.pages.get(pi).ok_or("Page missing")?;
            (page.margin_rect(), page.bounds(), si)
        };

        if st.card1_preset == 5 {
            // TOC Line: one combined paragraph per record (type + number + title), so each record
            // becomes a single table-of-contents entry.
            let parts: Vec<&str> = [type_val, num_val, title_val].into_iter().filter(|s| !s.is_empty()).collect();
            let line = parts.join(" ");
            if !line.is_empty() {
                frame_with_style(app, spread_idx, [margin.x0, margin.y0, margin.x1, margin.y0 + 40.0], &line, &st.toc_style);
            }
        } else if is_ulasan_type(type_val) || is_narrative_row || is_preface_card {
            // Ulasan / Editorial Chapter layout:
            // Split title "BAB 01 Pemerintahan" into "BAB 01" and "Pemerintahan"
            let (ch_line, title_line) = split_chapter_title(clean_id_title, num_val);
            let mut resolved_en_rtf = if st.bilingual_output && !file_en_val.is_empty() && !file_en_same_as_file(file_val, file_en_val) && !is_preface
            {
                resolve_catalog_related_file(&st.card1_path, file_en_val, "rtf")
            } else {
                None
            };
            if st.bilingual_output && !is_preface {
                let id_rtf_path = resolve_catalog_related_file(&st.card1_path, file_val, "rtf").map(|p| p.to_string_lossy().to_string());
                let same_as_id = resolved_en_rtf.is_none() || resolved_en_rtf.as_ref().map(|p| p.to_string_lossy().to_string()) == id_rtf_path;
                if same_as_id {
                    let p = std::path::Path::new(file_val);
                    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                    if !stem.is_empty() && !stem.ends_with("_en") {
                        let fallback_en = if let Some(parent) = p.parent().filter(|p| !p.as_os_str().is_empty()) {
                            format!("{}/{stem}_en.rtf", parent.to_string_lossy().replace('\\', "/"))
                        } else {
                            format!("{stem}_en.rtf")
                        };
                        if let Some(en_p) = resolve_catalog_related_file(&st.card1_path, &fallback_en, "rtf") {
                            resolved_en_rtf = Some(en_p);
                        } else {
                            resolved_en_rtf = None;
                        }
                    } else {
                        resolved_en_rtf = None;
                    }
                }
                if resolved_en_rtf.is_none() && !file_val.is_empty() {
                    resolved_en_rtf = ai::translated_body_rtf(st, file_val);
                }
            }

            if st.bilingual_output && has_chapter_prefix {
                // Bilingual Review Chapter (RXX):
                // 3-Line Header on Page 1:
                // Line 1: "BAB 01" (Arial Black, 24.0)
                // Line 2: "Geografi" (Arial Black, 20.0, tagged with TOC style)
                // Line 3: "Chapter 01 Geography" (Arial Bold Italic, 15.0)
                let mut header_y = margin.y0;
                if !ch_line.is_empty() {
                    frame_with_font_full(
                        app,
                        spread_idx,
                        [margin.x0, header_y, margin.x1, header_y + 36.0],
                        &ch_line,
                        crate::dock::pubgen::helpers::FrameFontSpec { family: "Arial Black", style: None, size: 24.0, para_style: None },
                    );
                    header_y += 40.0;
                }
                // 2nd Textbox: "Pemerintahan" (font Arial Black, size 20.0) -> second row
                // Tag with the narrative style so the paragraph table of contents lists this
                // chapter (and only the narrative pages).
                if !title_line.is_empty() {
                    frame_with_font_full(
                        app,
                        spread_idx,
                        [margin.x0, header_y, margin.x1, header_y + 32.0],
                        &title_line,
                        crate::dock::pubgen::helpers::FrameFontSpec {
                            family: "Arial Black",
                            style: None,
                            size: 20.0,
                            para_style: Some(TOC_NARRATIVE_STYLE),
                        },
                    );
                    header_y += 36.0;
                }
                let en_header_text = if !clean_en_title.is_empty() {
                    let t = clean_en_title.trim();
                    if t.to_lowercase().starts_with("chapter") {
                        t.to_string()
                    } else if !num_val.is_empty() {
                        format!("Chapter {num_val} {t}")
                    } else {
                        t.to_string()
                    }
                } else if !title_en_val.is_empty() {
                    title_en_val.to_string()
                } else if let Some(en) = st.translations.get(title_val.trim()).map(String::as_str).filter(|s| !s.is_empty()) {
                    // AI: the English half of the row title ("Bab 01 Geografi" -> ...).
                    let t = en.trim();
                    if t.to_lowercase().starts_with("chapter") {
                        t.to_string()
                    } else if !num_val.is_empty() {
                        format!("Chapter {num_val} {t}")
                    } else {
                        t.to_string()
                    }
                } else {
                    format!("Chapter {num_val} {title_line}")
                };
                if !en_header_text.is_empty() {
                    let sid = frame_with_font_full(
                        app,
                        spread_idx,
                        [margin.x0, header_y, margin.x1, header_y + 28.0],
                        &en_header_text,
                        crate::dock::pubgen::helpers::FrameFontSpec { family: "Arial", style: Some("Bold Italic"), size: 15.0, para_style: None },
                    );
                    if let Some(sid) = sid {
                        let _ = app.session.edit(|doc, _| {
                            let frames = doc.story(designcraft_doc::StoryId(sid)).map(|st| st.frames.clone()).unwrap_or_default();
                            for fid in frames {
                                if let Some(it) = doc.item_mut(fid) {
                                    it.label = "pubgen_chapter_en".to_string();
                                }
                            }
                            Ok(serde_json::Value::Null)
                        });
                    }
                    header_y += 38.0;
                }

                let header_h = if header_y > margin.y0 { header_y - margin.y0 } else { 0.0 };
                let gutter = 14.17; // 5 mm
                let total_w = (margin.x1 - margin.x0).max(40.0);
                let col_w = ((total_w - gutter) / 2.0).max(10.0);
                let left_rect = [margin.x0, margin.y0 + header_h, margin.x0 + col_w, margin.y1];
                let right_rect = [margin.x0 + col_w + gutter, margin.y0 + header_h, margin.x1, margin.y1];

                let left_fid = app
                    .run(
                        "frame.create",
                        json!({
                            "spread": spread_idx,
                            "rect": left_rect,
                            "content": "text",
                            "caret": false
                        }),
                    )
                    .ok()
                    .and_then(|res| res.get("id").and_then(Value::as_u64));

                let right_fid = app
                    .run(
                        "frame.create",
                        json!({
                            "spread": spread_idx,
                            "rect": right_rect,
                            "content": "text",
                            "caret": false
                        }),
                    )
                    .ok()
                    .and_then(|res| res.get("id").and_then(Value::as_u64));

                let mut cur_left_fid = left_fid;
                let mut cur_right_fid = right_fid;
                let mut id_over = false;
                let mut en_over = false;
                let mut en_story_id = None;

                if let Some(fid) = left_fid
                    && let Some(file_str) = Some(file_val).filter(|s| !s.is_empty())
                    && let Some(rtf_file) = resolve_catalog_related_file(&st.card1_path, file_str, "rtf")
                {
                    let rtf_path_str = rtf_file.to_string_lossy().to_string();
                    let res = app.run(
                        "file.place",
                        json!({
                            "path": rtf_path_str,
                            "frame": fid,
                            "autoflow": false,
                        }),
                    );
                    if let Err(e) = &res {
                        eprintln!("pubgen ai: EN body place failed: {e}");
                    }
                    if let Ok(val) = res {
                        let sid = val.get("story").and_then(Value::as_u64).map(designcraft_doc::StoryId);
                        id_over = val.get("overset").and_then(Value::as_bool).unwrap_or(false) || sid.is_some_and(|s| story_is_overset(app, s));
                        inserted_rtfs_count = inserted_rtfs_count.saturating_add(1);
                    }
                }

                if let Some(fid) = right_fid {
                    if let Some(ref en_rtf_file) = resolved_en_rtf {
                        let en_path_str = en_rtf_file.to_string_lossy().to_string();
                        let res = app.run(
                            "file.place",
                            json!({
                                "path": en_path_str,
                                "frame": fid,
                                "autoflow": false,
                            }),
                        );
                        if let Err(e) = &res {
                            eprintln!("pubgen ai: EN body place failed: {e}");
                        }
                        if let Ok(val) = res {
                            en_story_id = val.get("story").and_then(Value::as_u64);
                            let sid = en_story_id.map(designcraft_doc::StoryId);
                            en_over = val.get("overset").and_then(Value::as_bool).unwrap_or(false) || sid.is_some_and(|s| story_is_overset(app, s));
                            inserted_rtfs_count = inserted_rtfs_count.saturating_add(1);
                        }
                    } else if let Some(file_str) = Some(file_val).filter(|s| !s.is_empty())
                        && let Some(rtf_file) = resolve_catalog_related_file(&st.card1_path, file_str, "rtf")
                    {
                        // Fallback: place source RTF into the right frame so the dual-language layout
                        // has content rather than an empty blank frame when no English RTF exists yet.
                        let rtf_path_str = rtf_file.to_string_lossy().to_string();
                        let res = app.run(
                            "file.place",
                            json!({
                                "path": rtf_path_str,
                                "frame": fid,
                                "autoflow": false,
                            }),
                        );
                        if let Ok(val) = res {
                            en_story_id = val.get("story").and_then(Value::as_u64);
                            let sid = en_story_id.map(designcraft_doc::StoryId);
                            en_over = val.get("overset").and_then(Value::as_bool).unwrap_or(false) || sid.is_some_and(|s| story_is_overset(app, s));
                            inserted_rtfs_count = inserted_rtfs_count.saturating_add(1);
                            // The English column now shows the Indonesian body, so the layout reads as
                            // bilingual while the English still owes a translation: flag it so
                            // "Translate Review" can find this page and replace the body afterwards.
                            set_en_frame_label(app, fid, PUBGEN_EN_UNTRANSLATED_LABEL);
                        }
                    } else {
                        // Symmetrical dual-language column fallback: place Indonesian RTF and replace header with REVIEW
                        let mut placed = false;
                        if let Some(id_rtf) = resolve_catalog_related_file(&st.card1_path, file_val, "rtf") {
                            let res = app.run(
                                "file.place",
                                json!({
                                    "path": id_rtf.to_string_lossy(),
                                    "frame": fid,
                                }),
                            );
                            if let Ok(val) = res {
                                en_story_id = val.get("story").and_then(Value::as_u64);
                                let sid = en_story_id.map(designcraft_doc::StoryId);
                                en_over =
                                    val.get("overset").and_then(Value::as_bool).unwrap_or(false) || sid.is_some_and(|s| story_is_overset(app, s));
                                inserted_rtfs_count = inserted_rtfs_count.saturating_add(1);
                                placed = true;
                                set_en_frame_label(app, fid, PUBGEN_EN_UNTRANSLATED_LABEL);
                                if let Some(sid) = sid {
                                    let _ = app.session.edit(|doc, _| {
                                        if let Some(story) = doc.story_mut(sid) {
                                            let ranges = story.para_ranges();
                                            if let Some(first_range) = ranges.first() {
                                                let first_p = story.slice(first_range.clone());
                                                if first_p.trim().eq_ignore_ascii_case("ulasan") {
                                                    story.replace(first_range.clone(), "REVIEW\n");
                                                }
                                            }
                                        }
                                        Ok(serde_json::Value::Null)
                                    });
                                }
                            }
                        }
                        if !placed {
                            let _ = app.session.edit(|doc, _| {
                                let story_id = doc.item(designcraft_doc::ItemId(fid)).and_then(|it| it.text_frame()).map(|tf| tf.story);
                                if let Some(sid) = story_id
                                    && let Some(st) = doc.story_mut(sid)
                                {
                                    st.replace(0..st.len(), "REVIEW\n\n");
                                    en_story_id = Some(sid.0);
                                }
                                Ok(serde_json::Value::Null)
                            });
                            set_en_frame_label(app, fid, PUBGEN_EN_UNTRANSLATED_LABEL);
                        }
                    }
                }

                if en_story_id.is_none()
                    && let Some(fid) = right_fid
                    && let Some(active) = app.session.active()
                {
                    en_story_id = active.doc.item(designcraft_doc::ItemId(fid)).and_then(|it| it.text_frame()).map(|tf| tf.story.0);
                }

                let mut page_loop_count = 0usize;
                while (id_over || en_over) && page_loop_count < 50 {
                    page_loop_count = page_loop_count.saturating_add(1);
                    let _ = app.run("layout.pages.insert", json!({"count": 1}));
                    let new_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);

                    let _ = app.session.edit(|doc, _| {
                        if let Some((si, pi)) = doc.page_loc(new_page_idx)
                            && let Some(sp) = doc.spreads.get_mut(si)
                        {
                            let sp = std::sync::Arc::make_mut(sp);
                            if let Some(pg) = sp.pages.get_mut(pi) {
                                pg.margins = doc_margins;
                                pg.local_margins = true;
                            }
                            sp.relayout();
                        }
                        Ok(serde_json::Value::Null)
                    });

                    let (new_margin, new_spread_idx) = {
                        if let Some(active) = app.session.active()
                            && let Some((si, pi)) = active.doc.page_loc(new_page_idx)
                            && let Some(spread) = active.doc.spreads.get(si)
                            && let Some(page) = spread.pages.get(pi)
                        {
                            (page.margin_rect(), si)
                        } else {
                            (margin, spread_idx)
                        }
                    };

                    let new_total_w = (new_margin.x1 - new_margin.x0).max(40.0);
                    let new_col_w = ((new_total_w - gutter) / 2.0).max(10.0);
                    let new_left_rect = [new_margin.x0, new_margin.y0, new_margin.x0 + new_col_w, new_margin.y1];
                    let new_right_rect = [new_margin.x0 + new_col_w + gutter, new_margin.y0, new_margin.x1, new_margin.y1];

                    if id_over && let Some(prev_fid) = cur_left_fid {
                        let res = app.run(
                            "text.thread",
                            json!({
                                "from": prev_fid,
                                "spread": new_spread_idx,
                                "rect": new_left_rect,
                                "autoflow": false,
                            }),
                        );
                        if let Err(e) = &res {
                            eprintln!("pubgen ai: EN body place failed: {e}");
                        }
                        if let Ok(val) = res {
                            cur_left_fid = val.get("to").and_then(Value::as_u64);
                            let sid = val.get("story").and_then(Value::as_u64).map(designcraft_doc::StoryId);
                            id_over = val.get("overset").and_then(Value::as_bool).unwrap_or(false) || sid.is_some_and(|s| story_is_overset(app, s));
                        } else {
                            id_over = false;
                        }
                    } else {
                        id_over = false;
                    }

                    if en_over && let Some(prev_fid) = cur_right_fid {
                        let res = app.run(
                            "text.thread",
                            json!({
                                "from": prev_fid,
                                "spread": new_spread_idx,
                                "rect": new_right_rect,
                                "autoflow": false,
                            }),
                        );
                        if let Err(e) = &res {
                            eprintln!("pubgen ai: EN body place failed: {e}");
                        }
                        if let Ok(val) = res {
                            cur_right_fid = val.get("to").and_then(Value::as_u64);
                            let sid = val.get("story").and_then(Value::as_u64).map(designcraft_doc::StoryId);
                            en_over = val.get("overset").and_then(Value::as_bool).unwrap_or(false) || sid.is_some_and(|s| story_is_overset(app, s));
                        } else {
                            en_over = false;
                        }
                    } else {
                        en_over = false;
                    }

                    generated_count = generated_count.saturating_add(1);
                }

                if let Some(sid) = en_story_id {
                    italicize_story(app, sid);
                }
            } else {
                let has_header = has_chapter_prefix || !clean_id_title.is_empty();
                let header_h = if has_chapter_prefix {
                    90.0
                } else if !clean_id_title.is_empty() {
                    44.0
                } else {
                    0.0
                };

                if has_chapter_prefix {
                    // 1st Textbox: "BAB 01" (font Arial Black, size 24.0) -> first row
                    if !ch_line.is_empty() {
                        frame_with_font_and_style(
                            app,
                            spread_idx,
                            [margin.x0, margin.y0, margin.x1, margin.y0 + 36.0],
                            &ch_line,
                            "Arial Black",
                            24.0,
                            None,
                        );
                    }
                    // 2nd Textbox: "Pemerintahan" (font Arial Black, size 20.0) -> second row
                    // Tag with the narrative style so the paragraph table of contents lists this
                    // chapter (and only the narrative pages).
                    if !title_line.is_empty() {
                        frame_with_font_and_style(
                            app,
                            spread_idx,
                            [margin.x0, margin.y0 + 40.0, margin.x1, margin.y0 + 80.0],
                            &title_line,
                            "Arial Black",
                            20.0,
                            Some(TOC_NARRATIVE_STYLE),
                        );
                    }
                } else if !clean_id_title.is_empty() {
                    // Front matter: the title alone, centered across the page margins.
                    let title_text = if type_val.eq_ignore_ascii_case("Note") { clean_id_title.to_string() } else { clean_id_title.to_uppercase() };
                    if let Some(sid) = frame_with_font_and_style(
                        app,
                        spread_idx,
                        [margin.x0, margin.y0, margin.x1, margin.y0 + 40.0],
                        &title_text,
                        "Arial",
                        12.0,
                        Some(TOC_NARRATIVE_STYLE),
                    ) {
                        let _ = app.run("text.select", json!({"story": sid, "anchor": 0, "focus": title_text.chars().count() as u64}));
                        let _ = app.run("type.alignCenter", json!({}));
                    }
                }

                let (mw, mh) = (margin.x1 - margin.x0, margin.y1 - margin.y0);
                // Images of a front-matter sheet: `image1` (official photo) wraps tight around the text (Word "Tight")
                // placed before RTF placement; `image2` (signature) is anchored dynamically to the signatory block.
                if !has_chapter_prefix {
                    let img1_rect = [margin.x0, margin.y0 + mh * 0.35, margin.x0 + mw * 0.35, margin.y0 + mh * 0.85];
                    if place_catalog_image(app, st, row, "image1", spread_idx, img1_rect, "boundingBox").is_some() {
                        inserted_images_count = inserted_images_count.saturating_add(1);
                    }
                }

                // Place RTF narrative body into a frame below the headers
                let mut placed_rtf_fid: Option<u64> = None;
                if let Some(file_str) = Some(file_val).filter(|s| !s.is_empty()) {
                    let resolved_rtf = resolve_catalog_related_file(&st.card1_path, file_str, "rtf");

                    if let Some(rtf_file) = resolved_rtf {
                        let cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
                        crate::canvas::go_to_page(app, cur_page_idx);
                        let rtf_y0 = margin.y0 + header_h;
                        let rtf_rect = [margin.x0, rtf_y0, margin.x1, margin.y1];
                        let created_fid = app
                            .run(
                                "frame.create",
                                json!({
                                    "spread": spread_idx,
                                    "rect": rtf_rect,
                                    "content": "text",
                                    "caret": false
                                }),
                            )
                            .ok()
                            .and_then(|res| res.get("id").and_then(Value::as_u64));

                        if let Some(fid) = created_fid {
                            let _ = app.run("selection.set", json!({"ids": [fid]}));
                            let mut st_copy = st.clone();
                            let rtf_path_str = rtf_file.to_string_lossy().to_string();
                            if execute_page_from_rtf(app, &mut st_copy, &rtf_path_str).is_ok() {
                                inserted_rtfs_count = inserted_rtfs_count.saturating_add(1);
                                placed_rtf_fid = Some(fid);
                                if !has_chapter_prefix {
                                    harmonize_signatory_block(app, fid, margin);
                                    if !has_header && let Some(sid) = story_of_frame(app, fid) {
                                        tag_page_title(app, sid, TOC_NARRATIVE_STYLE);
                                    }
                                }
                            }
                        }
                    }
                }

                // Dynamically anchor image2 (signature) around the signatory name line in the RTF
                if !has_chapter_prefix {
                    let default_img2_rect = [margin.x1 - mw * 0.35, margin.y0 + mh * 0.72, margin.x1 - mw * 0.05, margin.y0 + mh * 0.82];
                    let (target_spread, img2_rect) = placed_rtf_fid
                        .map(|fid| compute_signature_placement(app, fid, default_img2_rect, spread_idx, margin))
                        .unwrap_or((spread_idx, default_img2_rect));
                    if place_catalog_image(app, st, row, "image2", target_spread, img2_rect, "none").is_some() {
                        inserted_images_count = inserted_images_count.saturating_add(1);
                    }
                }

                // Sequential EN spread for front-matter Ulasan in procedural mode
                let mut resolved_en_spread_rtf = if !file_en_val.is_empty() && !file_en_same_as_file(file_val, file_en_val) {
                    resolve_catalog_related_file(&st.card1_path, file_en_val, "rtf")
                } else {
                    None
                };
                let id_spread_rtf = resolve_catalog_related_file(&st.card1_path, file_val, "rtf").map(|p| p.to_string_lossy().to_string());
                if resolved_en_spread_rtf.is_none() || resolved_en_spread_rtf.as_ref().map(|p| p.to_string_lossy().to_string()) == id_spread_rtf {
                    let p = std::path::Path::new(file_val);
                    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                    if !stem.is_empty() && !stem.ends_with("_en") {
                        let fallback_en = if let Some(parent) = p.parent().filter(|p| !p.as_os_str().is_empty()) {
                            format!("{}/{stem}_en.rtf", parent.to_string_lossy().replace('\\', "/"))
                        } else {
                            format!("{stem}_en.rtf")
                        };
                        resolved_en_spread_rtf = resolve_catalog_related_file(&st.card1_path, &fallback_en, "rtf");
                    } else {
                        resolved_en_spread_rtf = None;
                    }
                    if resolved_en_spread_rtf.is_none() && !file_val.is_empty() {
                        resolved_en_spread_rtf = ai::translated_body_rtf(st, file_val);
                    }
                }

                if (st.bilingual_output || is_preface_card)
                    && !has_chapter_prefix
                    && let Some(en_rtf_file) = resolved_en_spread_rtf
                {
                    let en_title_line = if !clean_en_title.is_empty() {
                        clean_en_title.to_string()
                    } else if is_preface_card {
                        "Preface".to_string()
                    } else {
                        st.translations.get(title_val.trim()).map(String::as_str).filter(|s| !s.is_empty()).unwrap_or(clean_id_title).to_string()
                    };

                    let cur_id_page = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
                    let _ = app.run("layout.pages.insert", json!({"after": cur_id_page, "count": 1}));
                    let en_page_idx = cur_id_page + 1;
                    crate::canvas::go_to_page(app, en_page_idx);
                    let _ = app.session.edit(|doc, _| {
                        if let Some((si, pi)) = doc.page_loc(en_page_idx)
                            && let Some(sp) = doc.spreads.get_mut(si)
                        {
                            let sp = std::sync::Arc::make_mut(sp);
                            if let Some(pg) = sp.pages.get_mut(pi) {
                                pg.margins = doc_margins;
                                pg.local_margins = true;
                            }
                            sp.relayout();
                        }
                        Ok(serde_json::Value::Null)
                    });

                    let (en_margin, en_spread_idx) = {
                        if let Some(active) = app.session.active()
                            && let Some((si, pi)) = active.doc.page_loc(en_page_idx)
                            && let Some(spread) = active.doc.spreads.get(si)
                            && let Some(page) = spread.pages.get(pi)
                        {
                            (page.margin_rect(), si)
                        } else {
                            (margin, spread_idx)
                        }
                    };

                    let en_header_h = 44.0;
                    if !en_title_line.is_empty()
                        && let Some(sid) = frame_with_font_and_style(
                            app,
                            en_spread_idx,
                            [en_margin.x0, en_margin.y0, en_margin.x1, en_margin.y0 + 40.0],
                            &en_title_line.to_uppercase(),
                            "Arial",
                            12.0,
                            Some(&st.toc_style),
                        )
                    {
                        let _ = app.run("text.select", json!({"story": sid, "anchor": 0, "focus": en_title_line.chars().count() as u64}));
                        let _ = app.run("type.alignCenter", json!({}));
                    }

                    let (mw, mh) = (en_margin.x1 - en_margin.x0, en_margin.y1 - en_margin.y0);
                    // Place image1 before English RTF text so textWrap: "boundingBox" wraps body text around it.
                    let img1_rect = [en_margin.x0, en_margin.y0 + mh * 0.35, en_margin.x0 + mw * 0.35, en_margin.y0 + mh * 0.85];
                    if place_catalog_image(app, st, row, "image1", en_spread_idx, img1_rect, "boundingBox").is_some() {
                        inserted_images_count = inserted_images_count.saturating_add(1);
                    }

                    crate::canvas::go_to_page(app, en_page_idx);
                    let rtf_y0 = en_margin.y0 + en_header_h;
                    let rtf_rect = [en_margin.x0, rtf_y0, en_margin.x1, en_margin.y1];
                    let created_fid = app
                        .run(
                            "frame.create",
                            json!({
                                "spread": en_spread_idx,
                                "rect": rtf_rect,
                                "content": "text",
                                "caret": false
                            }),
                        )
                        .ok()
                        .and_then(|res| res.get("id").and_then(Value::as_u64));

                    let mut placed_en_rtf_fid: Option<u64> = None;
                    if let Some(fid) = created_fid {
                        let _ = app.run("selection.set", json!({"ids": [fid]}));
                        let mut st_copy = st.clone();
                        let rtf_path_str = en_rtf_file.to_string_lossy().to_string();
                        if execute_page_from_rtf(app, &mut st_copy, &rtf_path_str).is_ok() {
                            inserted_rtfs_count = inserted_rtfs_count.saturating_add(1);
                            placed_en_rtf_fid = Some(fid);
                            harmonize_signatory_block(app, fid, en_margin);
                        }
                    }
                    let end_page = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(en_page_idx);
                    italicize_page_stories(app, en_page_idx, end_page);

                    // Dynamically anchor image2 (signature) around the signatory name line in the English Preface
                    let default_img2_rect = [en_margin.x1 - mw * 0.35, en_margin.y0 + mh * 0.72, en_margin.x1 - mw * 0.05, en_margin.y0 + mh * 0.82];
                    let (target_spread, img2_rect) = placed_en_rtf_fid
                        .map(|fid| compute_signature_placement(app, fid, default_img2_rect, en_spread_idx, en_margin))
                        .unwrap_or((en_spread_idx, default_img2_rect));
                    if place_catalog_image(app, st, row, "image2", target_spread, img2_rect, "none").is_some() {
                        inserted_images_count = inserted_images_count.saturating_add(1);
                    }

                    generated_count = generated_count.saturating_add(1);
                }
            }
        } else if is_div {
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

            // 1. DIV background / hero image adjusts to full Page Size with fitContentToFrame
            if let Some(file_str) = Some(file_val).filter(|s| !s.is_empty()) {
                let resolved_img = resolve_image_file(&st.card1_path, file_str, &["png", "jpg", "jpeg"]);

                if let Some(img_file) = resolved_img {
                    let cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
                    crate::canvas::go_to_page(app, cur_page_idx);
                    let img_rect = [page_bounds.x0, page_bounds.y0, page_bounds.x1, page_bounds.y1];
                    let created_fid = app
                        .run(
                            "frame.create",
                            json!({
                                "spread": spread_idx,
                                "rect": img_rect,
                                "content": "graphic",
                                "caret": false
                            }),
                        )
                        .ok()
                        .and_then(|res| res.get("id").and_then(Value::as_u64));

                    if let Some(fid) = created_fid {
                        let img_path_str = img_file.to_string_lossy().to_string();
                        let _ = app.run("file.place", json!({"path": img_path_str, "frame": fid}));
                        let _ = app.run("object.fit", json!({"mode": "fitContentToFrame", "ids": [fid]}));
                        let _ = app.run("object.fit", json!({"mode": "centerContent", "ids": [fid]}));
                        let _ = app.run("object.fittingOptions", json!({"ids": [fid], "fitting": "fitContentToFrame"}));
                        let _ = app.run("selection.set", json!({"ids": [fid]}));
                        inserted_images_count = inserted_images_count.saturating_add(1);
                    }
                }
            }

            // 2. Textboxes drawn on top of divider page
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
        } else if is_chart_type(type_val) {
            // Chart / Grafik / Map layout:
            let dir = std::path::Path::new(&st.card1_path).parent().unwrap_or(std::path::Path::new("."));
            let clean_num = excel::sanitize_filename(num_val);
            let mut detected_map_title = None;
            let mut detected_map_title_en = None;

            let c_candidates = [
                if file_val.ends_with(".csv") { dir.join(file_val) } else { std::path::PathBuf::new() },
                std::path::PathBuf::from(file_val),
                dir.join(format!("{file_val}.csv")),
                dir.join(format!("csv/{file_val}.csv")),
                dir.join(format!("{clean_num}.csv")),
                dir.join(format!("csv/{clean_num}.csv")),
                dir.join(format!("C{clean_num}.csv")),
                dir.join(format!("c{clean_num}.csv")),
                dir.join(format!("C{}.csv", clean_num.replace('.', "_"))),
                dir.join(format!("c{}.csv", clean_num.replace('.', "_"))),
                dir.join(format!("M{clean_num}.csv")),
                dir.join(format!("m{clean_num}.csv")),
                dir.join(format!("M{}.csv", clean_num.replace('.', "_"))),
                dir.join(format!("m{}.csv", clean_num.replace('.', "_"))),
                dir.join(format!("csv/M{}.csv", clean_num.replace('.', "_"))),
                dir.join(format!("csv/m{}.csv", clean_num.replace('.', "_"))),
                dir.join(format!("csv/M{clean_num}.csv")),
                dir.join(format!("csv/m{clean_num}.csv")),
            ];

            let is_map = type_val.eq_ignore_ascii_case("peta") || type_val.eq_ignore_ascii_case("map");

            // Peek at candidates to discover title and title_en from map CSV if needed
            if is_map {
                for candidate in &c_candidates {
                    if candidate.as_os_str().is_empty() || !candidate.is_file() {
                        continue;
                    }
                    if let Ok(content) = std::fs::read_to_string(candidate) {
                        let delim = detect_delimiter(&content);
                        let grid = parse_csv_content_with_delim(&content, delim);
                        let sheet_data = excel::ExcelSheetData { name: num_val.to_string(), grid, merges: Vec::new() };
                        if let Some(map_info) = excel::parse_map_sheet(&sheet_data) {
                            if let Some(ref t) = map_info.title
                                && !t.is_empty()
                            {
                                detected_map_title = Some(t.clone());
                            }
                            if let Some(ref te) = map_info.title_en
                                && !te.is_empty()
                            {
                                detected_map_title_en = Some(te.clone());
                            }
                            let data_rel = map_info.data_csv_path.replace('\\', "/");
                            let data_candidate = resolve_catalog_related_file(&st.card1_path, &data_rel, "csv")
                                .or_else(|| {
                                    let p = dir.join(&data_rel);
                                    if p.is_file() { Some(p) } else { None }
                                })
                                .or_else(|| {
                                    let p = std::path::PathBuf::from(&data_rel);
                                    if p.is_file() { Some(p) } else { None }
                                });
                            if let Some(csv_p) = data_candidate
                                && let Ok(csv_text) = std::fs::read_to_string(&csv_p)
                                && let Ok(parsed_data) = crate::dock::pubgen::charts::spec::parse_map_data_csv(&csv_text)
                            {
                                if !parsed_data.title.is_empty() {
                                    detected_map_title = Some(parsed_data.title);
                                }
                                if !parsed_data.title_en.is_empty() {
                                    detected_map_title_en = Some(parsed_data.title_en);
                                }
                            }
                            if detected_map_title.is_some() || detected_map_title_en.is_some() {
                                break;
                            }
                        } else if let Ok(parsed_data) = crate::dock::pubgen::charts::spec::parse_map_data_csv(&content) {
                            if !parsed_data.title.is_empty() {
                                detected_map_title = Some(parsed_data.title);
                            }
                            if !parsed_data.title_en.is_empty() {
                                detected_map_title_en = Some(parsed_data.title_en);
                            }
                            break;
                        }
                    }
                }
            }

            let eff_id_title = if !clean_id_title.is_empty() { clean_id_title } else { detected_map_title.as_deref().unwrap_or(clean_id_title) };
            let eff_title_en_val = if !title_en_val.is_empty() {
                title_en_val
            } else if let Some(ref dte) = detected_map_title_en {
                dte.as_str()
            } else if clean_en_title != clean_id_title {
                clean_en_title
            } else {
                ""
            };

            let has_dual_title_en =
                !eff_title_en_val.is_empty() && (!title_val.contains(" / ") || !title_en_val.is_empty() || detected_map_title_en.is_some());
            let title_h = if has_dual_title_en { 60.0 } else { 48.0 };

            if has_dual_title_en {
                let (ch_line, title_line) = split_chart_title(eff_id_title, num_val, type_val);
                let full_text = if title_line.is_empty() {
                    format!("{ch_line}{}{eff_title_en_val}", designcraft_doc::story::FORCED_LINE_BREAK)
                } else {
                    format!(
                        "{ch_line}{}{title_line}{}{eff_title_en_val}",
                        designcraft_doc::story::FORCED_LINE_BREAK,
                        designcraft_doc::story::FORCED_LINE_BREAK
                    )
                };

                let title_rect = [margin.x0, margin.y0, margin.x1, margin.y0 + title_h];
                if let Some(story) = frame_with_centered_bold_title(app, spread_idx, title_rect, &full_text, Some(&st.toc_style)) {
                    let b_start = full_text.len().saturating_sub(eff_title_en_val.len());
                    let b_end = full_text.len();
                    let _ = app.run(
                        "text.select",
                        json!({
                            "story": story,
                            "anchor": b_start,
                            "focus": b_end,
                        }),
                    );
                    let _ = app.run(
                        "type.char",
                        json!({
                            "fontFamily": "Arial",
                            "fontStyle": "Italic",
                            "size": 9.0,
                        }),
                    );
                }
            } else if st.bilingual_output && title_val.contains(" / ") {
                let parts = locale::split_chart_title_parts(title_val);
                let line1 = format!(
                    "{} / {}{}",
                    parts.id_kicker,
                    parts.en_kicker.as_deref().unwrap_or(""),
                    if parts.number.is_empty() { String::new() } else { format!(" {}", parts.number) }
                );
                let line2 = format!("{} / {}{}", parts.id_subtitle, parts.en_subtitle.as_deref().unwrap_or(""), parts.suffix);
                let full_text = format!("{line1}{}{line2}", designcraft_doc::story::FORCED_LINE_BREAK);
                let title_rect = [margin.x0, margin.y0, margin.x1, margin.y0 + title_h];
                if let Some(story) = frame_with_centered_bold_title(app, spread_idx, title_rect, &full_text, Some(&st.toc_style)) {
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
                let (ch_line, title_line) = split_chart_title(eff_id_title, num_val, type_val);
                let full_text =
                    if title_line.is_empty() { ch_line } else { format!("{ch_line}{}{title_line}", designcraft_doc::story::FORCED_LINE_BREAK) };

                let title_rect = [margin.x0, margin.y0, margin.x1, margin.y0 + title_h];
                frame_with_centered_bold_title(app, spread_idx, title_rect, &full_text, Some(&st.toc_style));
            }

            // 2. Vector chart / map engine first, with raster image fallback
            let mut vector_rendered = false;
            for candidate in &c_candidates {
                if candidate.as_os_str().is_empty() || !candidate.exists() || !candidate.is_file() {
                    continue;
                }
                if let Ok(content) = std::fs::read_to_string(candidate) {
                    let delim = detect_delimiter(&content);
                    let grid = parse_csv_content_with_delim(&content, delim);
                    let sheet_data = excel::ExcelSheetData { name: num_val.to_string(), grid, merges: Vec::new() };

                    // 2a. Map Chart (MXX_XX sheet with map and data)
                    if let Some(map_info) = excel::parse_map_sheet(&sheet_data) {
                        let data_rel = map_info.data_csv_path.replace('\\', "/");
                        let data_candidate = resolve_catalog_related_file(&st.card1_path, &data_rel, "csv")
                            .or_else(|| {
                                let p = dir.join(&data_rel);
                                if p.is_file() { Some(p) } else { None }
                            })
                            .or_else(|| {
                                let p = std::path::PathBuf::from(&data_rel);
                                if p.is_file() { Some(p) } else { None }
                            });
                        let parsed_data = if let Some(csv_p) = data_candidate
                            && let Ok(csv_text) = std::fs::read_to_string(&csv_p)
                            && let Ok(pd) = crate::dock::pubgen::charts::spec::parse_map_data_csv(&csv_text)
                        {
                            pd
                        } else {
                            // Synthesize data from GeoJSON features if CSV is missing or empty
                            let mut pd = crate::dock::pubgen::charts::spec::MapCsvData::default();
                            if let Ok(geo) = crate::dock::pubgen::charts::stock_maps::load_chart_geo_map(&map_info.map_name_or_path) {
                                for (i, feat) in geo.features.iter().enumerate() {
                                    let name =
                                        feat.nmdesa().or_else(|| feat.nmkec()).map(|s| s.to_string()).unwrap_or_else(|| format!("Area {}", i + 1));
                                    pd.categories.push(name);
                                    pd.values.push(((i + 1) as f64) * 10.0);
                                }
                            }
                            pd
                        };

                        if !parsed_data.categories.is_empty() {
                            let pal_idx = map_info
                                .theme
                                .as_deref()
                                .or(if !theme_val.is_empty() { Some(theme_val) } else { None })
                                .map(crate::dock::pubgen::charts::palette::find_map_palette_idx)
                                .unwrap_or(0);
                            let map_spec = crate::dock::pubgen::charts::spec::ChartSpec {
                                chart_type: crate::dock::pubgen::charts::spec::ChartType::Map,
                                title_id: if !parsed_data.title.is_empty() {
                                    parsed_data.title.clone()
                                } else if let Some(ref t) = map_info.title {
                                    t.clone()
                                } else {
                                    eff_id_title.to_string()
                                },
                                title_en: if !parsed_data.title_en.is_empty() {
                                    parsed_data.title_en.clone()
                                } else if let Some(ref t) = map_info.title_en {
                                    t.clone()
                                } else {
                                    eff_title_en_val.to_string()
                                },
                                category_col: "A".into(),
                                series: vec![crate::dock::pubgen::charts::spec::SeriesSpec {
                                    col: "B".into(),
                                    label_id: "Nilai".into(),
                                    label_en: "Value".into(),
                                }],
                                data_start_row: 1,
                                data_end_row: parsed_data.categories.len(),
                                value_format: crate::dock::pubgen::charts::spec::ValueFormat::Number,
                                show_value_labels: true,
                                show_legend: true,
                                show_grid: false,
                                max_value_override: None,
                                geojson_path: Some(map_info.map_name_or_path.clone()),
                                map_palette_idx: pal_idx,
                                include_data_table: false,
                            };
                            // `compute_layout` reserves the title band itself, so the chart
                            // margin starts at the page margin (no extra title offset).
                            let chart_margin = designcraft_geom::Rect { x0: margin.x0, y0: margin.y0, x1: margin.x1, y1: margin.y1 };
                            let layout = match crate::dock::pubgen::charts::layout::compute_layout(
                                &map_spec,
                                &parsed_data.categories,
                                &[parsed_data.values],
                                chart_margin,
                                st.bilingual_output,
                            ) {
                                Ok(layout) => layout,
                                Err(e) => {
                                    log::warn!("Vector map chart layout failed: {e}; falling back to raster");
                                    continue;
                                }
                            };
                            let palette = if let Some(th) = &map_info.theme {
                                vec![th.clone()]
                            } else if !theme_val.is_empty() {
                                vec![theme_val.to_string()]
                            } else if let Some(ref th) = st.card2_theme_override {
                                vec![th.clone()]
                            } else if !st.cover_color_primary.is_empty() {
                                vec![st.cover_color_primary.clone(), st.cover_color_accent.clone()]
                            } else {
                                Vec::new()
                            };
                            match crate::dock::pubgen::charts::emitter::emit_chart(
                                &mut app.session,
                                spread_idx,
                                &map_spec,
                                &layout,
                                &palette,
                                st.bilingual_output,
                                &st.body_font(),
                            ) {
                                Ok(_n) => {
                                    vector_charts_count = vector_charts_count.saturating_add(1);
                                    vector_rendered = true;
                                    break;
                                }
                                Err(e) => {
                                    log::warn!("Vector map chart emit failed: {e}; falling back to raster");
                                }
                            }
                        }
                    }

                    // 2b. Standard CXX_XX chart spec
                    if let Some(spec) = crate::dock::pubgen::charts::spec::parse_chart_spec(&sheet_data) {
                        match crate::dock::pubgen::charts::spec::extract_chart_data(&sheet_data, &spec) {
                            Ok((categories, series_values)) => {
                                let chart_margin = designcraft_geom::Rect { x0: margin.x0, y0: margin.y0, x1: margin.x1, y1: margin.y1 };
                                let layout = match crate::dock::pubgen::charts::layout::compute_layout(
                                    &spec,
                                    &categories,
                                    &series_values,
                                    chart_margin,
                                    st.bilingual_output,
                                ) {
                                    Ok(layout) => layout,
                                    Err(e) => {
                                        log::warn!("Vector chart layout failed: {e}; falling back to raster");
                                        continue;
                                    }
                                };
                                let palette = if !theme_val.is_empty()
                                    && (theme_val.starts_with('#') || theme_val.starts_with("rgb") || theme_val.starts_with("cmyk"))
                                {
                                    vec![theme_val.to_string()]
                                } else if let Some(ref th) = st.card2_theme_override {
                                    vec![th.clone()]
                                } else if !st.cover_color_primary.is_empty() {
                                    vec![st.cover_color_primary.clone(), st.cover_color_accent.clone()]
                                } else {
                                    Vec::new()
                                };
                                match crate::dock::pubgen::charts::emitter::emit_chart(
                                    &mut app.session,
                                    spread_idx,
                                    &spec,
                                    &layout,
                                    &palette,
                                    st.bilingual_output,
                                    &st.body_font(),
                                ) {
                                    Ok(_n) => {
                                        vector_charts_count = vector_charts_count.saturating_add(1);
                                        vector_rendered = true;
                                        break;
                                    }
                                    Err(e) => {
                                        log::warn!("Vector chart emit failed: {e}; falling back to raster");
                                    }
                                }
                            }
                            Err(e) => {
                                log::warn!("Vector chart data extraction failed: {e}; falling back to raster");
                            }
                        }
                    }
                }
            }

            if !vector_rendered
                && (type_val.eq_ignore_ascii_case("peta")
                    || type_val.eq_ignore_ascii_case("map")
                    || file_val.ends_with(".geojson")
                    || file_val.to_lowercase().contains("desa"))
            {
                let map_target = if !file_val.is_empty() && (file_val.ends_with(".geojson") || !file_val.ends_with(".csv")) {
                    file_val
                } else if !clean_num.is_empty() {
                    &clean_num
                } else {
                    "CILAMAYA_WETAN"
                };
                if let Ok(geo) = crate::dock::pubgen::charts::stock_maps::load_chart_geo_map(map_target)
                    .or_else(|_| crate::dock::pubgen::charts::stock_maps::load_chart_geo_map("CILAMAYA_WETAN"))
                {
                    let mut cats = Vec::new();
                    let mut vals = Vec::new();
                    for (i, feat) in geo.features.iter().enumerate() {
                        let name = feat.nmdesa().or_else(|| feat.nmkec()).map(|s| s.to_string()).unwrap_or_else(|| format!("Area {}", i + 1));
                        cats.push(name);
                        vals.push(((i + 1) as f64) * 10.0);
                    }
                    if !cats.is_empty() {
                        let pal_idx = if !theme_val.is_empty() { crate::dock::pubgen::charts::palette::find_map_palette_idx(theme_val) } else { 0 };
                        let map_spec = crate::dock::pubgen::charts::spec::ChartSpec {
                            chart_type: crate::dock::pubgen::charts::spec::ChartType::Map,
                            title_id: eff_id_title.to_string(),
                            title_en: eff_title_en_val.to_string(),
                            category_col: "A".into(),
                            series: vec![crate::dock::pubgen::charts::spec::SeriesSpec {
                                col: "B".into(),
                                label_id: "Nilai".into(),
                                label_en: "Value".into(),
                            }],
                            data_start_row: 1,
                            data_end_row: cats.len(),
                            value_format: crate::dock::pubgen::charts::spec::ValueFormat::Number,
                            show_value_labels: true,
                            show_legend: true,
                            show_grid: false,
                            max_value_override: None,
                            geojson_path: Some(map_target.to_string()),
                            map_palette_idx: pal_idx,
                            include_data_table: false,
                        };
                        let chart_margin = designcraft_geom::Rect { x0: margin.x0, y0: margin.y0, x1: margin.x1, y1: margin.y1 };
                        if let Ok(layout) =
                            crate::dock::pubgen::charts::layout::compute_layout(&map_spec, &cats, &[vals], chart_margin, st.bilingual_output)
                        {
                            let palette = if !theme_val.is_empty() {
                                vec![theme_val.to_string()]
                            } else if let Some(ref th) = st.card2_theme_override {
                                vec![th.clone()]
                            } else if !st.cover_color_primary.is_empty() {
                                vec![st.cover_color_primary.clone(), st.cover_color_accent.clone()]
                            } else {
                                Vec::new()
                            };
                            if let Ok(_n) = crate::dock::pubgen::charts::emitter::emit_chart(
                                &mut app.session,
                                spread_idx,
                                &map_spec,
                                &layout,
                                &palette,
                                st.bilingual_output,
                                &st.body_font(),
                            ) {
                                vector_charts_count = vector_charts_count.saturating_add(1);
                                vector_rendered = true;
                            }
                        }
                    }
                }
            }

            if !vector_rendered && let Some(file_str) = Some(file_val).filter(|s| !s.is_empty()) {
                let resolved_img = resolve_image_file(&st.card1_path, file_str, &["png", "jpg", "jpeg"]);

                if let Some(img_file) = resolved_img {
                    let cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
                    crate::canvas::go_to_page(app, cur_page_idx);
                    let img_y0 = margin.y0 + title_h + 8.0;
                    let img_rect = [margin.x0, img_y0, margin.x1, margin.y1];
                    let created_fid = app
                        .run(
                            "frame.create",
                            json!({
                                "spread": spread_idx,
                                "rect": img_rect,
                                "content": "graphic",
                                "caret": false
                            }),
                        )
                        .ok()
                        .and_then(|res| res.get("id").and_then(Value::as_u64));

                    if let Some(fid) = created_fid {
                        let img_path_str = img_file.to_string_lossy().to_string();
                        let _ = app.run("file.place", json!({"path": img_path_str, "frame": fid}));
                        let _ = app.run("object.fit", json!({"mode": "fitProportionally", "ids": [fid]}));
                        let _ = app.run("object.fit", json!({"mode": "centerContent", "ids": [fid]}));
                        let _ = app.run("object.fit", json!({"mode": "fitFrameToContent", "ids": [fid]}));
                        let _ = app.run("selection.set", json!({"ids": [fid]}));
                        inserted_images_count = inserted_images_count.saturating_add(1);
                    }
                }
            }
        } else if type_val.eq_ignore_ascii_case("Note") || type_val.eq_ignore_ascii_case("G") || type_val.eq_ignore_ascii_case("Paragraph") {
            // Publication note (A02), front-matter narrative (Paragraph), or narrative RTF sheet (G):
            // When title is provided on Note/G, add centred Arial title box header and place RTF below it.
            // When Paragraph (or sheet had no explicit header), don't add Page Header, place RTF in full margin frame so RTF styles are followed.
            let is_paragraph = type_val.eq_ignore_ascii_case("Paragraph");
            let has_header = !is_paragraph && !title_val.trim().is_empty();
            if has_header {
                let title_rect = [margin.x0, margin.y0, margin.x1, margin.y0 + 36.0];
                // Tag the title with the narrative style so the paragraph table of contents names
                // the page, as the template flow does for its title slot.
                frame_with_centered_arial(app, spread_idx, title_rect, title_val.trim(), Some(TOC_NARRATIVE_STYLE));
            }

            if let Some(file_str) = Some(file_val).filter(|s| !s.is_empty())
                && let Some(rtf_file) = resolve_catalog_related_file(&st.card1_path, file_str, "rtf")
            {
                let cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
                crate::canvas::go_to_page(app, cur_page_idx);
                let rtf_rect =
                    if has_header { [margin.x0, margin.y0 + 44.0, margin.x1, margin.y1] } else { [margin.x0, margin.y0, margin.x1, margin.y1] };
                let created_fid = app
                    .run(
                        "frame.create",
                        json!({
                            "spread": spread_idx,
                            "rect": rtf_rect,
                            "content": "text",
                            "caret": false
                        }),
                    )
                    .ok()
                    .and_then(|res| res.get("id").and_then(Value::as_u64));

                if let Some(fid) = created_fid {
                    let _ = app.run("selection.set", json!({"ids": [fid]}));
                    let mut st_copy = st.clone();
                    let rtf_path_str = rtf_file.to_string_lossy().to_string();
                    if execute_page_from_rtf(app, &mut st_copy, &rtf_path_str).is_ok() {
                        inserted_rtfs_count = inserted_rtfs_count.saturating_add(1);
                        // No title line on the page, so the page's title is the RTF's own
                        // heading: tag that paragraph for the paragraph table of contents.
                        if !has_header && let Some(sid) = story_of_frame(app, fid) {
                            tag_page_title(app, sid, TOC_NARRATIVE_STYLE);
                        }
                        substitute_a02_placeholders(app, st);
                    }
                }
            }

            let is_preface_card = is_preface
                || title_val.to_lowercase().contains("pengantar")
                || clean_id_title.to_lowercase().contains("pengantar")
                || title_en_val.eq_ignore_ascii_case("preface");

            if st.bilingual_output && is_preface_card {
                let en_rtf_resolved = if !file_en_val.is_empty() && !file_en_same_as_file(file_val, file_en_val) {
                    resolve_catalog_related_file(&st.card1_path, file_en_val, "rtf")
                } else {
                    let p = std::path::Path::new(file_val);
                    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                    let fallback_en = if !stem.is_empty() && !stem.ends_with("_en") {
                        if let Some(parent) = p.parent().filter(|p| !p.as_os_str().is_empty()) {
                            format!("{}/{stem}_en.rtf", parent.to_string_lossy().replace('\\', "/"))
                        } else {
                            format!("{stem}_en.rtf")
                        }
                    } else {
                        String::new()
                    };
                    resolve_catalog_related_file(&st.card1_path, &fallback_en, "rtf")
                        .or_else(|| if st.translate_with_ai && !file_val.is_empty() { ai::translated_body_rtf(st, file_val) } else { None })
                };

                if let Some(en_rtf_file) = en_rtf_resolved {
                    let cur_id_page = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
                    let _ = app.run("layout.pages.insert", json!({"after": cur_id_page, "count": 1}));
                    let en_page_idx = cur_id_page + 1;
                    crate::canvas::go_to_page(app, en_page_idx);
                    let _ = app.session.edit(|doc, _| {
                        if let Some((si, pi)) = doc.page_loc(en_page_idx)
                            && let Some(sp) = doc.spreads.get_mut(si)
                        {
                            let sp = std::sync::Arc::make_mut(sp);
                            if let Some(pg) = sp.pages.get_mut(pi) {
                                pg.margins = doc_margins;
                                pg.local_margins = true;
                            }
                            sp.relayout();
                        }
                        Ok(serde_json::Value::Null)
                    });

                    let (en_margin, en_spread_idx) = {
                        if let Some(active) = app.session.active()
                            && let Some((si, pi)) = active.doc.page_loc(en_page_idx)
                            && let Some(spread) = active.doc.spreads.get(si)
                            && let Some(page) = spread.pages.get(pi)
                        {
                            (page.margin_rect(), si)
                        } else {
                            (margin, spread_idx)
                        }
                    };

                    let en_title = if !title_en_val.is_empty() {
                        title_en_val
                    } else if !clean_en_title.is_empty() && !clean_en_title.eq_ignore_ascii_case(clean_id_title) {
                        clean_en_title
                    } else {
                        "Preface"
                    };

                    if has_header {
                        let title_rect = [en_margin.x0, en_margin.y0, en_margin.x1, en_margin.y0 + 36.0];
                        frame_with_centered_arial(app, en_spread_idx, title_rect, en_title.trim(), Some(TOC_NARRATIVE_STYLE));
                    }

                    let rtf_rect = if has_header {
                        [en_margin.x0, en_margin.y0 + 44.0, en_margin.x1, en_margin.y1]
                    } else {
                        [en_margin.x0, en_margin.y0, en_margin.x1, en_margin.y1]
                    };

                    let created_fid = app
                        .run(
                            "frame.create",
                            json!({
                                "spread": en_spread_idx,
                                "rect": rtf_rect,
                                "content": "text",
                                "caret": false
                            }),
                        )
                        .ok()
                        .and_then(|res| res.get("id").and_then(Value::as_u64));

                    if let Some(fid) = created_fid {
                        let _ = app.run("selection.set", json!({"ids": [fid]}));
                        let mut st_copy = st.clone();
                        let rtf_path_str = en_rtf_file.to_string_lossy().to_string();
                        if execute_page_from_rtf(app, &mut st_copy, &rtf_path_str).is_ok() {
                            inserted_rtfs_count = inserted_rtfs_count.saturating_add(1);
                            if !has_header && let Some(sid) = story_of_frame(app, fid) {
                                tag_page_title(app, sid, TOC_NARRATIVE_STYLE);
                            }
                        }
                    }
                    generated_count = generated_count.saturating_add(1);
                }
            }
        } else {
            // 3. Compute Frame Geometry per Preset
            let is_table = type_val.eq_ignore_ascii_case("tabel")
                || type_val.eq_ignore_ascii_case("table")
                || excel::is_table_sheet_name(file_val)
                || title_val.contains(" / ");

            let subtitle_info = if is_table && !section_val.is_empty() {
                format_table_page_subtitle(section_val, if section_en_val.is_empty() { None } else { Some(section_en_val) })
            } else {
                None
            };

            let subtitle_offset = if let Some((ref sub_text, slash_idx_opt)) = subtitle_info {
                let sub_rect = [margin.x0, margin.y0, margin.x1, margin.y0 + 18.0];
                if let Some(story) = frame_with_font_full(
                    app,
                    spread_idx,
                    sub_rect,
                    sub_text,
                    crate::dock::pubgen::helpers::FrameFontSpec {
                        family: &st.body_font(),
                        style: Some("Bold"),
                        size: 10.5,
                        para_style: Some(designcraft_doc::story::BASIC_PARAGRAPH),
                    },
                ) && let Some(slash_idx) = slash_idx_opt
                {
                    let total_chars = sub_text.chars().count();
                    locale::italicize_ranges_style(app, story, sub_text, &[(slash_idx, total_chars)], "Bold Italic");
                }
                26.0
            } else {
                0.0
            };

            match st.card1_preset {
                1 => {
                    // 1 Row · 3 Equal Columns (1/3 width each)
                    let gutter = 12.0;
                    let total_w = (margin.x1 - margin.x0).max(120.0);
                    let avail = (total_w - 2.0 * gutter).max(60.0);
                    let col_w = avail / 3.0;

                    let c1_x0 = margin.x0;
                    let c1_x1 = c1_x0 + col_w;

                    let c2_x0 = c1_x1 + gutter;
                    let c2_x1 = c2_x0 + col_w;

                    let c3_x0 = c2_x1 + gutter;
                    let c3_x1 = margin.x1;

                    let row_y0 = margin.y0 + subtitle_offset;
                    let row_y1 = row_y0 + 60.0;

                    let is_table = type_val.eq_ignore_ascii_case("tabel")
                        || type_val.eq_ignore_ascii_case("table")
                        || excel::is_table_sheet_name(file_val)
                        || title_val.contains(" / ");

                    let is_bilingual_table = is_table && (st.bilingual_output || title_val.contains(" / ") || !title_en_val.is_empty());

                    if !type_val.is_empty() || is_table {
                        let (formatted_type, italic_second) = if is_bilingual_table {
                            (format!("Tabel{}Table", designcraft_doc::story::FORCED_LINE_BREAK), true)
                        } else if is_table {
                            (if st.locale == locale::Locale::En { "Table".to_string() } else { "Tabel".to_string() }, false)
                        } else {
                            (type_val.to_string(), false)
                        };

                        if let Ok(res) = app.run(
                            "frame.create",
                            json!({
                                "spread": spread_idx,
                                "rect": [c1_x0, row_y0, c1_x1, row_y1],
                                "content": "text",
                                "text": formatted_type,
                                "caret": false
                            }),
                        ) {
                            if let Some(id) = res.get("id").and_then(Value::as_u64) {
                                let _ = app.session.edit(|doc, _| {
                                    if let Some(it) = doc.item_mut(designcraft_doc::ItemId(id)) {
                                        it.label = "#slot:text:table_type".to_string();
                                    }
                                    Ok(serde_json::Value::Null)
                                });
                                let _ = app.run("object.fit", json!({"mode": "fitFrameToContent", "axis": "height", "ids": [id]}));
                            }
                            if italic_second && let Some(story) = res.get("story").and_then(Value::as_u64) {
                                let (b_start_1, b_end_1) = locale::char_to_byte_range(&formatted_type, 0, 5);
                                let _ = app.run("text.select", json!({"story": story, "anchor": b_start_1, "focus": b_end_1}));
                                let _ = app.run("type.char", json!({"attrs": {"fontStyle": "Regular"}}));

                                locale::italicize_ranges_style(app, story, &formatted_type, &[(6, 11)], "Italic");
                            }
                        }
                    }

                    let formatted_num = if is_table {
                        let raw = excel::format_table_number(num_val, file_val);
                        if subtitle_info.is_some() || raw.split('.').count() >= 3 {
                            crate::dock::pubgen::toc::normalize_toc_number(&raw)
                        } else {
                            raw
                        }
                    } else {
                        num_val.to_string()
                    };

                    if !formatted_num.is_empty()
                        && let Ok(res) = app.run(
                            "frame.create",
                            json!({
                                "spread": spread_idx,
                                "rect": [c2_x0, row_y0, c2_x1, row_y1],
                                "content": "text",
                                "text": formatted_num,
                                "caret": false
                            }),
                        )
                        && let Some(id) = res.get("id").and_then(Value::as_u64)
                    {
                        let _ = app.session.edit(|doc, _| {
                            if let Some(it) = doc.item_mut(designcraft_doc::ItemId(id)) {
                                it.label = "#slot:text:table_num".to_string();
                            }
                            Ok(serde_json::Value::Null)
                        });
                        let _ = app.run("object.fit", json!({"mode": "fitFrameToContent", "axis": "height", "ids": [id]}));
                    }

                    if !title_val.is_empty() {
                        let (id_t, en_t_opt) =
                            excel::split_and_harmonize_table_title(title_val, if title_en_val.is_empty() { None } else { Some(title_en_val) });
                        let id_t = if is_table {
                            crate::dock::pubgen::toc::strip_tablepage_title_prefix(&id_t, num_val, type_val).to_string()
                        } else {
                            id_t
                        };
                        let en_t_opt = match en_t_opt {
                            Some(en) => Some(if is_table {
                                crate::dock::pubgen::toc::strip_tablepage_title_prefix(&en, num_val, "Table").to_string()
                            } else {
                                en
                            }),
                            None if st.bilingual_output => st
                                .translations
                                .get(id_t.trim())
                                .or_else(|| st.translations.get(title_val.trim()))
                                .map(String::as_str)
                                .filter(|s| !s.is_empty())
                                .map(|en| {
                                    if is_table {
                                        crate::dock::pubgen::toc::strip_tablepage_title_prefix(en, num_val, "Table").to_string()
                                    } else {
                                        en.to_string()
                                    }
                                }),
                            None => None,
                        };

                        let is_landscape = excel::is_table_sheet_landscape(file_val);
                        let toc_style_name = if is_landscape { designcraft_doc::story::BASIC_PARAGRAPH } else { &st.toc_style };
                        let init_row_y1 = row_y0 + 140.0;
                        let created_frame = if let Some(en_t) = en_t_opt {
                            let full_title = format!("{id_t}{}{en_t}", designcraft_doc::story::FORCED_LINE_BREAK);
                            if let Some((story, fid)) =
                                frame_with_style_info(app, spread_idx, [c3_x0, row_y0, c3_x1, init_row_y1], &full_title, toc_style_name)
                            {
                                let (b_start_1, b_end_1) = locale::char_to_byte_range(&full_title, 0, id_t.chars().count());
                                let _ = app.run("text.select", json!({"story": story, "anchor": b_start_1, "focus": b_end_1}));
                                let _ = app.run("type.char", json!({"attrs": {"fontStyle": "Regular"}}));

                                let en_start = id_t.chars().count() + 1;
                                let en_end = en_start + en_t.chars().count();
                                locale::italicize_ranges_style(app, story, &full_title, &[(en_start, en_end)], "Italic");
                                Some(fid)
                            } else {
                                None
                            }
                        } else {
                            frame_with_style_info(app, spread_idx, [c3_x0, row_y0, c3_x1, init_row_y1], &id_t, toc_style_name).map(|(_, fid)| fid)
                        };

                        if let Some(fid) = created_frame {
                            let _ = app.session.edit(|doc, _| {
                                if let Some(it) = doc.item_mut(fid) {
                                    it.label = "#slot:text:table_title".to_string();
                                }
                                Ok(serde_json::Value::Null)
                            });
                            let _ = app.run("object.fit", json!({"mode": "fitFrameToContent", "axis": "height", "ids": [fid.0]}));
                            let _ = app.session.edit(|doc, _| {
                                if let Some(it) = doc.item_mut(fid)
                                    && let Some(pb) = it.path.bounds()
                                {
                                    let min_y1 = row_y0 + 60.0;
                                    if pb.y1 < min_y1 {
                                        it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(pb.x0, pb.y0, pb.x1, min_y1));
                                    }
                                }
                                Ok(serde_json::Value::Null)
                            });
                            let _ =
                                app.run("object.textFrameOptions", json!({"autoSize": "heightOnly", "autoSizeReference": "topLeft", "ids": [fid.0]}));
                        }
                    }
                }
                2 => {
                    // Editorial Chapter (Stacked)
                    if !type_val.is_empty() {
                        let _ = app.run(
                            "frame.create",
                            json!({
                                "spread": spread_idx,
                                "rect": [margin.x0, margin.y0, margin.x1, margin.y0 + 22.0],
                                "content": "text",
                                "text": type_val.to_uppercase(),
                                "caret": false
                            }),
                        );
                    }
                    if !num_val.is_empty() {
                        let _ = app.run(
                            "frame.create",
                            json!({
                                "spread": spread_idx,
                                "rect": [margin.x0, margin.y0 + 26.0, margin.x1, margin.y0 + 86.0],
                                "content": "text",
                                "text": num_val,
                                "caret": false
                            }),
                        );
                    }
                    if !title_val.is_empty() {
                        frame_with_style(app, spread_idx, [margin.x0, margin.y0 + 92.0, margin.x1, margin.y0 + 200.0], title_val, &st.toc_style);
                    }
                }
                3 => {
                    // Technical Spec Card
                    // Accent banner (graphic rectangle)
                    let _ = app.run(
                        "frame.create",
                        json!({
                            "spread": spread_idx,
                            "rect": [margin.x0, margin.y0, margin.x1, margin.y0 + 6.0],
                            "content": "unassigned"
                        }),
                    );
                    // Numeral box at top right
                    if !num_val.is_empty() {
                        let _ = app.run(
                            "frame.create",
                            json!({
                                "spread": spread_idx,
                                "rect": [margin.x1 - 80.0, margin.y0 + 16.0, margin.x1, margin.y0 + 56.0],
                                "content": "text",
                                "text": num_val,
                                "caret": false
                            }),
                        );
                    }
                    // Kicker
                    if !type_val.is_empty() {
                        let _ = app.run(
                            "frame.create",
                            json!({
                                "spread": spread_idx,
                                "rect": [margin.x0, margin.y0 + 16.0, margin.x1 - 90.0, margin.y0 + 36.0],
                                "content": "text",
                                "text": type_val.to_uppercase(),
                                "caret": false
                            }),
                        );
                    }
                    // Title
                    if !title_val.is_empty() {
                        frame_with_style(
                            app,
                            spread_idx,
                            [margin.x0, margin.y0 + 40.0, margin.x1 - 90.0, margin.y0 + 110.0],
                            title_val,
                            &st.toc_style,
                        );
                    }
                }
                4 => {
                    // Minimal Zine
                    if !num_val.is_empty() {
                        let _ = app.run(
                            "frame.create",
                            json!({
                                "spread": spread_idx,
                                "rect": [margin.x0, margin.y0 + 60.0, margin.x1, margin.y0 + 110.0],
                                "content": "text",
                                "text": num_val,
                                "caret": false
                            }),
                        );
                    }
                    if !title_val.is_empty() {
                        frame_with_style(app, spread_idx, [margin.x0, margin.y0 + 120.0, margin.x1, margin.y0 + 200.0], title_val, &st.toc_style);
                    }
                }
                5 => {
                    // TOC Line: one combined paragraph per record (type + number + title), so each record
                    // becomes a single table-of-contents entry.
                    let parts: Vec<&str> = [type_val, num_val, title_val].into_iter().filter(|s| !s.is_empty()).collect();
                    let line = parts.join(" ");
                    if !line.is_empty() {
                        frame_with_style(app, spread_idx, [margin.x0, margin.y0, margin.x1, margin.y0 + 40.0], &line, &st.toc_style);
                    }
                }
                _ => {
                    // 0 or Default: 1 Row · 3 Columns (Col 1 & 2 fit tightly to content, Col 3 takes rest of width with space at end)
                    let gutter = 8.0;
                    let end_space = 20.0;
                    let row_y0 = margin.y0 + subtitle_offset;
                    let row_y1 = row_y0 + 60.0;
                    let mut cur_x = margin.x0;

                    let is_table = type_val.eq_ignore_ascii_case("tabel")
                        || type_val.eq_ignore_ascii_case("table")
                        || excel::is_table_sheet_name(file_val)
                        || title_val.contains(" / ");

                    let is_bilingual_table = is_table && (st.bilingual_output || title_val.contains(" / ") || !title_en_val.is_empty());

                    // Col 1: Type (Fit tightly to content, starting flush with margin.x0)
                    if !type_val.is_empty() || is_table {
                        let (formatted_type, italic_second) = if is_bilingual_table {
                            (format!("Tabel{}Table", designcraft_doc::story::FORCED_LINE_BREAK), true)
                        } else if is_table {
                            (if st.locale == locale::Locale::En { "Table".to_string() } else { "Tabel".to_string() }, false)
                        } else {
                            (type_val.to_string(), false)
                        };
                        let c1_w = estimate_text_width(if italic_second { "Table" } else { &formatted_type }, false);
                        let c1_x0 = cur_x;
                        let c1_x1 = (c1_x0 + c1_w).min(margin.x1 - 100.0);
                        cur_x = c1_x1 + gutter;

                        if let Ok(res) = app.run(
                            "frame.create",
                            json!({
                                "spread": spread_idx,
                                "rect": [c1_x0, row_y0, c1_x1, row_y1],
                                "content": "text",
                                "text": formatted_type,
                                "caret": false
                            }),
                        ) {
                            if let Some(id) = res.get("id").and_then(Value::as_u64) {
                                let _ = app.session.edit(|doc, _| {
                                    if let Some(it) = doc.item_mut(designcraft_doc::ItemId(id)) {
                                        it.label = "#slot:text:table_type".to_string();
                                    }
                                    Ok(serde_json::Value::Null)
                                });
                                let _ = app.run("selection.set", json!({"ids": [id]}));
                            }
                            let _ = app.run("type.alignRight", json!({}));
                            if italic_second && let Some(story) = res.get("story").and_then(Value::as_u64) {
                                let (b_start_1, b_end_1) = locale::char_to_byte_range(&formatted_type, 0, 5);
                                let _ = app.run("text.select", json!({"story": story, "anchor": b_start_1, "focus": b_end_1}));
                                let _ = app.run("type.char", json!({"attrs": {"fontStyle": "Regular"}}));

                                locale::italicize_ranges_style(app, story, &formatted_type, &[(6, 11)], "Italic");
                            }
                        }
                    }

                    // Col 2: Number (Fit tightly to content)
                    let formatted_num = if is_table {
                        let raw = excel::format_table_number(num_val, file_val);
                        if subtitle_info.is_some() || raw.split('.').count() >= 3 {
                            crate::dock::pubgen::toc::normalize_toc_number(&raw)
                        } else {
                            raw
                        }
                    } else {
                        num_val.to_string()
                    };

                    if !formatted_num.is_empty() {
                        let c2_w = estimate_text_width(&formatted_num, false);
                        let c2_x0 = cur_x;
                        let c2_x1 = (c2_x0 + c2_w).min(margin.x1 - 60.0);
                        cur_x = c2_x1 + gutter;

                        if let Ok(res) = app.run(
                            "frame.create",
                            json!({
                                "spread": spread_idx,
                                "rect": [c2_x0, row_y0, c2_x1, row_y1],
                                "content": "text",
                                "text": formatted_num,
                                "caret": false
                            }),
                        ) && let Some(id) = res.get("id").and_then(Value::as_u64)
                        {
                            let _ = app.session.edit(|doc, _| {
                                if let Some(it) = doc.item_mut(designcraft_doc::ItemId(id)) {
                                    it.label = "#slot:text:table_num".to_string();
                                }
                                Ok(serde_json::Value::Null)
                            });
                        }
                    }

                    // Col 3: Title (Takes rest of width with space in the end)
                    if !title_val.is_empty() {
                        let c3_x0 = cur_x;
                        let max_x1 = (margin.x1 - end_space).max(c3_x0 + 40.0);
                        let c3_x1 = max_x1.min(margin.x1);

                        let (id_t, en_t_opt) =
                            excel::split_and_harmonize_table_title(title_val, if title_en_val.is_empty() { None } else { Some(title_en_val) });
                        let id_t = if is_table {
                            crate::dock::pubgen::toc::strip_tablepage_title_prefix(&id_t, num_val, type_val).to_string()
                        } else {
                            id_t
                        };
                        let en_t_opt = match en_t_opt {
                            Some(en) => Some(if is_table {
                                crate::dock::pubgen::toc::strip_tablepage_title_prefix(&en, num_val, "Table").to_string()
                            } else {
                                en
                            }),
                            None if st.bilingual_output => st
                                .translations
                                .get(id_t.trim())
                                .or_else(|| st.translations.get(title_val.trim()))
                                .map(String::as_str)
                                .filter(|s| !s.is_empty())
                                .map(|en| {
                                    if is_table {
                                        crate::dock::pubgen::toc::strip_tablepage_title_prefix(en, num_val, "Table").to_string()
                                    } else {
                                        en.to_string()
                                    }
                                }),
                            None => None,
                        };

                        let is_landscape = excel::is_table_sheet_landscape(file_val);
                        let toc_style_name = if is_landscape { designcraft_doc::story::BASIC_PARAGRAPH } else { &st.toc_style };
                        let init_row_y1 = row_y0 + 140.0;
                        let created_frame = if let Some(en_t) = en_t_opt {
                            let full_title = format!("{id_t}{}{en_t}", designcraft_doc::story::FORCED_LINE_BREAK);
                            if let Some((story, fid)) =
                                frame_with_style_info(app, spread_idx, [c3_x0, row_y0, c3_x1, init_row_y1], &full_title, toc_style_name)
                            {
                                let (b_start_1, b_end_1) = locale::char_to_byte_range(&full_title, 0, id_t.chars().count());
                                let _ = app.run("text.select", json!({"story": story, "anchor": b_start_1, "focus": b_end_1}));
                                let _ = app.run("type.char", json!({"attrs": {"fontStyle": "Regular"}}));

                                let en_start = id_t.chars().count() + 1;
                                let en_end = en_start + en_t.chars().count();
                                locale::italicize_ranges_style(app, story, &full_title, &[(en_start, en_end)], "Italic");
                                Some(fid)
                            } else {
                                None
                            }
                        } else {
                            frame_with_style_info(app, spread_idx, [c3_x0, row_y0, c3_x1, init_row_y1], &id_t, toc_style_name).map(|(_, fid)| fid)
                        };

                        if let Some(fid) = created_frame {
                            let _ = app.session.edit(|doc, _| {
                                if let Some(it) = doc.item_mut(fid) {
                                    it.label = "#slot:text:table_title".to_string();
                                }
                                Ok(serde_json::Value::Null)
                            });
                            let _ = app.run("object.fit", json!({"mode": "fitFrameToContent", "axis": "height", "ids": [fid.0]}));
                            let _ = app.session.edit(|doc, _| {
                                if let Some(it) = doc.item_mut(fid)
                                    && let Some(pb) = it.path.bounds()
                                {
                                    let min_y1 = row_y0 + 60.0;
                                    if pb.y1 < min_y1 {
                                        it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(pb.x0, pb.y0, pb.x1, min_y1));
                                    }
                                }
                                Ok(serde_json::Value::Null)
                            });
                            let _ =
                                app.run("object.textFrameOptions", json!({"autoSize": "heightOnly", "autoSizeReference": "topLeft", "ids": [fid.0]}));
                        }
                    }
                }
            }
            // Auto-insert table from 'file' column if enabled
            if st.card1_auto_insert_tables
                && let Some(file_str) = Some(file_val).filter(|s| !s.is_empty())
            {
                let catalog_p = std::path::Path::new(&st.card1_path);
                let dir = catalog_p.parent().unwrap_or(std::path::Path::new("."));
                let candidate1 = dir.join(file_str);
                let candidate2 = dir.join(format!("{file_str}.csv"));
                let candidate3 = dir.join(format!("{}.csv", excel::sanitize_filename(file_str)));
                let resolved = if candidate1.exists() && candidate1.is_file() {
                    Some(candidate1)
                } else if candidate2.exists() && candidate2.is_file() {
                    Some(candidate2)
                } else if candidate3.exists() && candidate3.is_file() {
                    Some(candidate3)
                } else {
                    None
                };

                if let Some(tbl_file) = resolved
                    && let Ok(content) = std::fs::read_to_string(&tbl_file)
                {
                    let delim = detect_delimiter(&content);
                    let tbl_matrix = parse_csv_content_with_delim(&content, delim);
                    if !tbl_matrix.is_empty() {
                        let display_matrix = if st.bilingual_output && st.translate_with_ai {
                            ai::pair_cells(&tbl_matrix, &st.translations, &st.glossary)
                        } else {
                            tbl_matrix
                        };
                        let mut cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
                        let mut table_st = st.clone();
                        if !theme_val.is_empty() {
                            table_st.card2_theme_override = Some(theme_val.to_string());
                        }
                        if let Ok(info) = execute_insert_table_matrix_info(app, &table_st, Some(&display_matrix), Some(cur_page_idx)) {
                            thread_overset_table(app, &mut cur_page_idx, info.story_id, info.frame_id, doc_margins);
                            inserted_tables_count = inserted_tables_count.saturating_add(1);
                        }
                    }
                }
            }
        }
        generated_count = generated_count.saturating_add(1);
    }

    let mut details = Vec::new();
    if inserted_rtfs_count > 0 {
        details.push(format!("{inserted_rtfs_count} RTF chapter(s) placed"));
    }
    if vector_charts_count > 0 {
        details.push(format!("{vector_charts_count} vector chart(s) rendered"));
    }
    if inserted_images_count > 0 {
        details.push(format!("{inserted_images_count} chart image(s) placed"));
    }
    if inserted_tables_count > 0 {
        details.push(format!("{inserted_tables_count} tables auto-inserted"));
    }
    let tbl_msg = if !details.is_empty() { format!(" (with {})", details.join(", ")) } else { String::new() };
    // Review pages that kept the copied Indonesian body in the English column: the dual-language
    // layout is intact, but the English still owes a translation — tell the user which action fixes it.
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
        if is_dda {
            hf_st.hf_style = "hf-dda".into();
            hf_st.hf_sided = 0;
            hf_st.hf_header_single = "{section}\u{e006}{page}".into();
            hf_st.hf_header_left = "{section}\u{e006}{page}".into();
            hf_st.hf_header_right = "{page}\u{e006}{section}".into();
            let dda_footer = crate::dock::pubgen::header_footer::resolve_dda_footer_text(&hf_st);
            hf_st.hf_footer_single = dda_footer.clone();
            hf_st.hf_footer_left = dda_footer.clone();
            hf_st.hf_footer_right = dda_footer;
            hf_st.hf_header_rule = false;
            hf_st.hf_footer_rule = false;
            hf_st.hf_top_accent_bar = false;
        } else if is_brs {
            hf_st.hf_style = "hf-brs".into();
            hf_st.hf_sided = 0;
            hf_st.hf_header_single.clear();
            hf_st.hf_header_left.clear();
            hf_st.hf_header_right.clear();
            hf_st.hf_footer_single = "{title}\n{nopub}".into();
            hf_st.hf_footer_left = "{title}\n{nopub}".into();
            hf_st.hf_footer_right = "{title}\n{nopub}".into();
        }
        let _ = crate::dock::pubgen::header_footer::execute_apply_header_footer(app, &hf_st);
    }

    Ok(format!("Successfully generated {generated_count} pages{tbl_msg}!{review_msg}"))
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
