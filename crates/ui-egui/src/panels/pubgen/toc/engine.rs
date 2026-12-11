//! TOC story enrichment, paragraph styles, continuation headers, and rebuild execution.

use super::super::{
    DesignApp, PubgenState, Value, ensure_para_style, estimate_text_advance, excel, find_type_and_number_on_page, is_type_and_number_only, json,
    target_page_index,
};
use super::{
    TOC_KINDS, TOC_NARRATIVE_STYLE, TocPlan, format_toc_section_header, is_section_header, is_toc_header_line, normalize_toc_number,
    strip_tablepage_title_prefix, toc_header_line, wrap_tablepage_title, wrap_toc_title,
};

#[allow(clippy::cognitive_complexity)]
pub(crate) fn enrich_toc_story(
    app: &mut DesignApp,
    sid: designcraft_doc::StoryId,
    st: &PubgenState,
    plan: &TocPlan,
    width: f64,
    hanging_indent: f64,
    toc_page: usize,
) {
    // A paragraph list is generated straight from the document's styles: rewriting its text
    // would desynchronize the entries from the "TOC Level n" styles the engine gave them.
    if plan.is_paragraph_toc() {
        return;
    }
    let _ = app.session.edit(|doc, _| {
        let full_text = doc.story(sid).map(|s| s.text.clone()).ok_or(designcraft_doc::DocError::NoStory(sid))?;
        let toc_page_label = doc.page_name(toc_page);
        let self_title = plan.title_or_contents();

        let is_table_page = plan.layout == 1;

        // The header follows the table of contents' own kind: a list of charts reads "Grafik".
        let header_line = toc_header_line(plan, st);

        let mut new_lines = Vec::new();
        let mut changed = false;
        let mut used_records: Vec<bool> = vec![false; st.card1_records.len()];

        let lines: Vec<&str> = full_text.split('\n').collect();
        let orig_title_line = lines.first().copied().unwrap_or("");

        if is_table_page {
            if plan.has_title() {
                new_lines.push(plan.title.trim().to_string());
                new_lines.push(header_line.clone());
            } else {
                new_lines.push(header_line.clone());
            }
        } else {
            new_lines.push(orig_title_line.to_string());
        }

        // 1. Pre-process raw TOC lines: extract (title, page) and coalesce multi-line entries on the same page
        let mut raw_entries: Vec<(String, Option<String>)> = Vec::new();
        for (idx, line) in lines.into_iter().enumerate() {
            if idx == 0 || line.trim().is_empty() {
                continue;
            }

            let line_clean = line.replace(designcraft_doc::story::FORCED_LINE_BREAK, " ");
            if is_table_page && (line_clean == header_line || is_toc_header_line(&line_clean)) {
                continue;
            }

            let (raw_title, page_part) = match line_clean.split_once('\t') {
                Some((t, p)) => (t.trim().to_string(), Some(p.trim().to_string())),
                None => (line_clean.trim().to_string(), None),
            };

            if !raw_title.is_empty() {
                raw_entries.push((raw_title, page_part));
            }
        }

        // Coalesce entries from the same page where one is type+number and the other is the title
        let mut coalesced: Vec<(String, Option<String>)> = Vec::new();
        let mut c_idx = 0;
        while c_idx < raw_entries.len() {
            let (cur_t, cur_p) = &raw_entries[c_idx];
            if c_idx + 1 < raw_entries.len() {
                let (next_t, next_p) = &raw_entries[c_idx + 1];
                if cur_p.is_some() && cur_p == next_p {
                    if is_type_and_number_only(cur_t) && !is_type_and_number_only(next_t) {
                        coalesced.push((format!("{cur_t} {next_t}"), cur_p.clone()));
                        c_idx += 2;
                        changed = true;
                        continue;
                    } else if !is_type_and_number_only(cur_t) && is_type_and_number_only(next_t) {
                        coalesced.push((format!("{next_t} {cur_t}"), cur_p.clone()));
                        c_idx += 2;
                        changed = true;
                        continue;
                    }
                }
            }
            coalesced.push((cur_t.clone(), cur_p.clone()));
            c_idx += 1;
        }

        let mut last_emitted_chapter: Option<String> = None;
        let mut last_emitted_section: Option<String> = None;

        let file_col_idx = st.card1_headers.iter().position(|h| h.eq_ignore_ascii_case("file")).unwrap_or(3);
        let chapter_col_idx = st.card1_headers.iter().position(|h| h.eq_ignore_ascii_case("chapter") || h.eq_ignore_ascii_case("chapter_title"));
        let chapter_en_col_idx =
            st.card1_headers.iter().position(|h| h.eq_ignore_ascii_case("chapter_en") || h.eq_ignore_ascii_case("chapter_title_en"));
        let section_col_idx = st
            .card1_headers
            .iter()
            .position(|h| h.eq_ignore_ascii_case("section") || h.eq_ignore_ascii_case("section_title") || h.eq_ignore_ascii_case("subtitle"));
        let section_en_col_idx = st.card1_headers.iter().position(|h| {
            h.eq_ignore_ascii_case("section_en") || h.eq_ignore_ascii_case("section_title_en") || h.eq_ignore_ascii_case("subtitle_en")
        });
        let title_en_col_idx = st
            .card1_headers
            .iter()
            .position(|h| h.eq_ignore_ascii_case("title_en") || h.eq_ignore_ascii_case("titleen") || h.eq_ignore_ascii_case("judul_en"))
            .unwrap_or(st.card1_title_en_col);

        for (raw_title, page_part) in coalesced {
            // Check if this line is an existing TOC self-entry
            let is_self_entry = raw_title.eq_ignore_ascii_case("contents")
                || raw_title.eq_ignore_ascii_case("table of contents")
                || raw_title.eq_ignore_ascii_case("daftar isi")
                || raw_title.eq_ignore_ascii_case("daftar tabel")
                || raw_title.eq_ignore_ascii_case("daftar grafik")
                || raw_title.eq_ignore_ascii_case(self_title);

            if is_self_entry {
                if plan.include_self {
                    let wrapped =
                        if plan.hanging { wrap_toc_title(self_title, width, hanging_indent, Some(&toc_page_label)) } else { self_title.to_string() };
                    new_lines.push(format!("{wrapped}\t{toc_page_label}"));
                } else {
                    changed = true;
                }
                continue;
            }

            let mut matched_type = String::new();
            let mut matched_num = String::new();
            let mut clean_title = raw_title.clone();
            let mut matched_record = false;
            let mut matched_row: Option<&Vec<String>> = None;

            // 1. Try matching against records in st.card1_records
            for (r_idx, row) in st.card1_records.iter().enumerate() {
                if used_records.get(r_idx).copied().unwrap_or(false) {
                    continue;
                }
                let r_type = row.get(st.card1_type_col.min(2)).map(String::as_str).unwrap_or("").trim();
                let r_num = row.get(st.card1_num_col.min(2)).map(String::as_str).unwrap_or("").trim();
                let r_title = row.get(st.card1_title_col.min(2)).map(String::as_str).unwrap_or("").trim();

                let titles_match = !r_title.is_empty()
                    && (raw_title == r_title || raw_title.contains(r_title) || raw_title.ends_with(r_title) || r_title.ends_with(&raw_title) || {
                        let norm_r = strip_tablepage_title_prefix(r_title, r_num, r_type);
                        let norm_raw = strip_tablepage_title_prefix(&raw_title, r_num, r_type);
                        !norm_r.is_empty() && norm_r.eq_ignore_ascii_case(norm_raw)
                    });

                if titles_match {
                    matched_record = true;
                    matched_type = r_type.to_string();
                    matched_num = r_num.to_string();
                    clean_title = strip_tablepage_title_prefix(r_title, r_num, r_type).to_string();
                    if clean_title.is_empty() {
                        clean_title = strip_tablepage_title_prefix(&raw_title, r_num, r_type).to_string();
                    }
                    if let Some(used) = used_records.get_mut(r_idx) {
                        *used = true;
                    }
                    matched_row = Some(row);
                    break;
                }
            }

            // Rule for TOC Paragraph (Daftar Isi): exclude table and chart pages/titles completely!
            if plan.kind() == 3 {
                let t_lower = raw_title.trim().to_lowercase();
                if t_lower.starts_with("tabel")
                    || t_lower.starts_with("table")
                    || t_lower.starts_with("grafik")
                    || t_lower.starts_with("chart")
                    || t_lower.starts_with("gambar")
                    || t_lower.starts_with("peta")
                    || t_lower.contains("subtitle")
                {
                    changed = true;
                    continue;
                }
            }

            // Exception rule for TOC Table: if XLSX sheet name has suffix "L", exclude that page from TOC
            if is_table_page || plan.kind() == 1 {
                let r_file = matched_row.and_then(|r| r.get(file_col_idx)).map(String::as_str).unwrap_or("");
                if !r_file.is_empty() && excel::is_table_sheet_landscape(r_file) {
                    changed = true;
                    continue;
                }
            }

            // 2. Strip prefix if in raw_title (e.g. "Tabel 4.2.1 Banyaknya..." or "Grafik 02.01 Panjang Jalan...")
            if !matched_record {
                let trimmed_title = raw_title.trim();
                let (det_type, after_type) = if let Some(rest) = trimmed_title.strip_prefix("Tabel ") {
                    ("Tabel", rest.trim())
                } else if let Some(rest) = trimmed_title.strip_prefix("Table ") {
                    ("Table", rest.trim())
                } else if let Some(rest) = trimmed_title.strip_prefix("Grafik ") {
                    ("Grafik", rest.trim())
                } else if let Some(rest) = trimmed_title.strip_prefix("Chart ") {
                    ("Chart", rest.trim())
                } else {
                    let default_type = if plan.kind() == 2 {
                        "Grafik"
                    } else if plan.kind() == 1 {
                        "Tabel"
                    } else {
                        ""
                    };
                    (default_type, trimmed_title)
                };

                if let Some((first_word, rest_of_title)) = after_type.split_once(' ')
                    && first_word.chars().any(|c| c.is_ascii_digit())
                    && first_word.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-')
                {
                    matched_type = det_type.to_string();
                    matched_num = first_word.to_string();
                    clean_title = rest_of_title.trim().to_string();
                } else if after_type.chars().any(|c| c.is_ascii_digit()) && after_type.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-') {
                    matched_type = det_type.to_string();
                    matched_num = after_type.to_string();
                    clean_title = String::new();
                }
            }

            // 3. Fallback: inspect page frames ONLY if no record in st.card1_records matched!
            if matched_num.is_empty()
                && !matched_record
                && let Some(p_str) = &page_part
                && let Some((t_val, n_val)) = find_type_and_number_on_page(doc, p_str, &raw_title)
            {
                matched_type = t_val;
                matched_num = n_val;
            }

            if matched_type.is_empty() {
                if plan.kind() == 2 {
                    matched_type = "Grafik".to_string();
                } else if plan.kind() == 1 {
                    matched_type = "Tabel".to_string();
                }
            }

            if is_table_page {
                clean_title = strip_tablepage_title_prefix(&clean_title, &matched_num, &matched_type).to_string();
                let clean_num = matched_num.trim_end_matches('.');
                let is_sec = is_section_header(plan.kind(), &matched_type, clean_num, &clean_title);
                if is_sec {
                    let entry = if !clean_num.is_empty() { format!("{clean_num}\t{clean_title}") } else { clean_title };
                    new_lines.push(entry);
                } else {
                    if (plan.kind() == 1 || is_table_page)
                        && let Some(row) = matched_row
                    {
                        let ch_opt = chapter_col_idx.and_then(|idx| row.get(idx)).map(String::as_str).filter(|s| !s.trim().is_empty());
                        let ch_en_opt = chapter_en_col_idx.and_then(|idx| row.get(idx)).map(String::as_str).filter(|s| !s.trim().is_empty());
                        if let Some(ch_str) = ch_opt
                            && let Some(ch_header) = format_toc_section_header(ch_str, ch_en_opt)
                            && last_emitted_chapter.as_deref() != Some(&ch_header)
                        {
                            new_lines.push(ch_header.clone());
                            last_emitted_chapter = Some(ch_header);
                            last_emitted_section = None;
                        }

                        let sec_opt = section_col_idx.and_then(|idx| row.get(idx)).map(String::as_str).filter(|s| !s.trim().is_empty());
                        let sec_en_opt = section_en_col_idx.and_then(|idx| row.get(idx)).map(String::as_str).filter(|s| !s.trim().is_empty());
                        if let Some(sec_str) = sec_opt
                            && let Some(sec_header) = format_toc_section_header(sec_str, sec_en_opt)
                            && last_emitted_section.as_deref() != Some(&sec_header)
                        {
                            new_lines.push(sec_header.clone());
                            last_emitted_section = Some(sec_header);
                        }
                    }

                    let has_meta =
                        chapter_col_idx.and_then(|idx| matched_row.and_then(|r| r.get(idx))).map(|s| !s.trim().is_empty()).unwrap_or(false)
                            || section_col_idx.and_then(|idx| matched_row.and_then(|r| r.get(idx))).map(|s| !s.trim().is_empty()).unwrap_or(false);

                    let display_num =
                        if clean_num.split('.').count() >= 3 || has_meta { normalize_toc_number(clean_num) } else { clean_num.to_string() };

                    let en_title_candidate = if st.bilingual_output || st.toc_pair_bilingual {
                        matched_row
                            .and_then(|r| r.get(title_en_col_idx))
                            .map(String::as_str)
                            .filter(|s| !s.trim().is_empty())
                            .or_else(|| st.translations.get(clean_title.trim()).map(String::as_str).filter(|s| !s.trim().is_empty()))
                            .or_else(|| st.translations.get(raw_title.trim()).map(String::as_str).filter(|s| !s.trim().is_empty()))
                    } else {
                        None
                    };

                    let clean_en = en_title_candidate
                        .map(|en| strip_tablepage_title_prefix(en, &matched_num, &matched_type).to_string())
                        .filter(|en| !en.is_empty() && !en.eq_ignore_ascii_case(&clean_title));

                    let wrapped_id =
                        if plan.hanging { wrap_tablepage_title(&clean_title, width, hanging_indent, page_part.as_deref()) } else { clean_title };
                    let wrapped = if let Some(ref en) = clean_en {
                        let wrapped_en =
                            if plan.hanging { wrap_tablepage_title(en, width, hanging_indent, page_part.as_deref()) } else { en.clone() };
                        format!("{wrapped_id}{}{wrapped_en}", designcraft_doc::story::FORCED_LINE_BREAK)
                    } else {
                        wrapped_id
                    };
                    let entry = if let Some(p_str) = &page_part {
                        if !display_num.is_empty() { format!("{display_num}\t{wrapped}\t{p_str}") } else { format!("{wrapped}\t{p_str}") }
                    } else {
                        wrapped
                    };
                    new_lines.push(entry);
                }
                changed = true;
            } else {
                // Standard mode
                if plan.kind() == 1
                    && let Some(row) = matched_row
                {
                    let ch_opt = chapter_col_idx.and_then(|idx| row.get(idx)).map(String::as_str).filter(|s| !s.trim().is_empty());
                    let ch_en_opt = chapter_en_col_idx.and_then(|idx| row.get(idx)).map(String::as_str).filter(|s| !s.trim().is_empty());
                    if let Some(ch_str) = ch_opt
                        && let Some(ch_header) = format_toc_section_header(ch_str, ch_en_opt)
                    {
                        let std_header = ch_header.replace('\t', " ");
                        if last_emitted_chapter.as_deref() != Some(&std_header) {
                            new_lines.push(std_header.clone());
                            last_emitted_chapter = Some(std_header);
                            last_emitted_section = None;
                        }
                    }

                    let sec_opt = section_col_idx.and_then(|idx| row.get(idx)).map(String::as_str).filter(|s| !s.trim().is_empty());
                    let sec_en_opt = section_en_col_idx.and_then(|idx| row.get(idx)).map(String::as_str).filter(|s| !s.trim().is_empty());
                    if let Some(sec_str) = sec_opt
                        && let Some(sec_header) = format_toc_section_header(sec_str, sec_en_opt)
                    {
                        let std_header = sec_header.replace('\t', " ");
                        if last_emitted_section.as_deref() != Some(&std_header) {
                            new_lines.push(std_header.clone());
                            last_emitted_section = Some(std_header);
                        }
                    }
                }

                let mut prefix_opt = None;
                let expected_prefix =
                    [&matched_type, &matched_num].into_iter().filter(|s| !s.is_empty()).map(|s| s.as_str()).collect::<Vec<_>>().join(" ");

                let starts_with_type = !matched_type.is_empty() && raw_title.to_lowercase().starts_with(&matched_type.to_lowercase());
                if !expected_prefix.is_empty() && !raw_title.starts_with(&expected_prefix) && !starts_with_type {
                    prefix_opt = Some(expected_prefix);
                }

                let title_to_use = if let Some(ref prefix) = prefix_opt { format!("{prefix} {raw_title}") } else { raw_title.to_string() };

                let en_title_candidate = if st.bilingual_output || st.toc_pair_bilingual {
                    matched_row
                        .and_then(|r| r.get(title_en_col_idx))
                        .map(String::as_str)
                        .filter(|s| !s.trim().is_empty())
                        .or_else(|| st.translations.get(clean_title.trim()).map(String::as_str).filter(|s| !s.trim().is_empty()))
                        .or_else(|| st.translations.get(raw_title.trim()).map(String::as_str).filter(|s| !s.trim().is_empty()))
                } else {
                    None
                };

                let clean_en = en_title_candidate
                    .map(|en| strip_tablepage_title_prefix(en, &matched_num, &matched_type).to_string())
                    .filter(|en| !en.is_empty() && !en.eq_ignore_ascii_case(&clean_title));

                let wrapped_id = if plan.hanging { wrap_toc_title(&title_to_use, width, hanging_indent, page_part.as_deref()) } else { title_to_use };
                let wrapped_title = if let Some(ref en) = clean_en {
                    let en_with_prefix = if let Some(ref prefix) = prefix_opt { format!("{prefix} {en}") } else { en.clone() };
                    let wrapped_en =
                        if plan.hanging { wrap_toc_title(&en_with_prefix, width, hanging_indent, page_part.as_deref()) } else { en_with_prefix };
                    format!("{wrapped_id}{}{wrapped_en}", designcraft_doc::story::FORCED_LINE_BREAK)
                } else {
                    wrapped_id
                };

                if let Some(p_str) = &page_part {
                    new_lines.push(format!("{wrapped_title}\t{p_str}"));
                } else {
                    new_lines.push(wrapped_title);
                }
                changed = true;
            }
        }

        // If toc_include_self is requested and not yet added, insert right after title/header
        if plan.include_self && !new_lines.is_empty() {
            let already_has = new_lines.iter().skip(1).any(|l| {
                let t = l.split_once('\t').map(|(t, _)| t.trim()).unwrap_or(l.trim());
                t.eq_ignore_ascii_case(self_title)
                    || t.eq_ignore_ascii_case("contents")
                    || t.eq_ignore_ascii_case("table of contents")
                    || t.eq_ignore_ascii_case("daftar isi")
                    || t.eq_ignore_ascii_case("daftar tabel")
                    || t.eq_ignore_ascii_case("daftar grafik")
            });
            if !already_has {
                let wrapped =
                    if plan.hanging { wrap_toc_title(self_title, width, hanging_indent, Some(&toc_page_label)) } else { self_title.to_string() };
                let insert_pos = if is_table_page && new_lines.len() > 1 { 2 } else { 1 };
                let insert_pos = insert_pos.min(new_lines.len());
                new_lines.insert(insert_pos, format!("{wrapped}\t{toc_page_label}"));
                changed = true;
            }
        }

        if changed || is_table_page {
            let new_text = new_lines.join("\n");
            let story = doc.story_mut(sid).ok_or(designcraft_doc::DocError::NoStory(sid))?;
            let len = story.len();
            story.replace(0..len, &new_text);
        }

        Ok(serde_json::Value::Null)
    });
}

pub(crate) fn ensure_toc_entry_style(app: &mut DesignApp, width: f64, hanging: bool, hanging_indent: f64, layout_style: usize, prefix: &str) {
    let level_one = format!("{prefix} 1");
    let _ = app.session.edit(|d, _| {
        if d.styles.char_style("TOC English").is_none() {
            d.styles_mut().character.push(designcraft_doc::CharacterStyle {
                name: "TOC English".into(),
                based_on: None,
                chars: designcraft_doc::CharAttrs { font_style: Some("Italic".into()), ..Default::default() },
                shortcut: String::new(),
            });
        }

        let tab_stop = designcraft_doc::TabStop {
            position: width.max(36.0),
            align: designcraft_doc::TabAlign::Right,
            leader: ". ".into(),
            align_on: String::new(),
        };

        if layout_style == 1 {
            // TablePage layout styles
            let tab_stop_num = designcraft_doc::TabStop {
                position: hanging_indent,
                align: designcraft_doc::TabAlign::Left,
                leader: String::new(),
                align_on: String::new(),
            };
            let (li, fi) = if hanging { (Some(hanging_indent), Some(-hanging_indent)) } else { (Some(0.0), Some(0.0)) };

            let mut found_level1 = false;
            let mut found_sec = false;
            let mut found_hdr = false;

            for style in &mut d.styles_mut().paragraph {
                if style.name == level_one {
                    found_level1 = true;
                    style.para.left_indent = li;
                    style.para.first_line_indent = fi;
                    style.para.tabs = Some(vec![tab_stop_num.clone(), tab_stop.clone()]);
                    style.para.space_before = Some(3.0);
                } else if style.name == "TOC Section Header" {
                    found_sec = true;
                    style.para.left_indent = li;
                    style.para.first_line_indent = fi;
                    style.para.tabs = Some(vec![tab_stop_num.clone()]);
                    style.para.space_before = Some(8.0);
                    style.para.space_after = Some(2.0);
                } else if style.name == "TOC TablePage Header" {
                    found_hdr = true;
                    style.para.tabs = Some(vec![designcraft_doc::TabStop {
                        position: width.max(36.0),
                        align: designcraft_doc::TabAlign::Right,
                        leader: String::new(),
                        align_on: String::new(),
                    }]);
                    style.para.space_after = Some(8.0);
                    if style.chars.size.is_none() {
                        style.chars.size = Some(10.0);
                    }
                    if style.chars.fill_tint.is_none() {
                        style.chars.fill_tint = Some(0.6);
                    }
                }
            }

            let st = d.styles_mut();
            if !found_level1 {
                st.paragraph.push(designcraft_doc::ParagraphStyle {
                    name: level_one.clone(),
                    based_on: Some(designcraft_doc::story::BASIC_PARAGRAPH.into()),
                    next_style: None,
                    para: designcraft_doc::ParaAttrs {
                        left_indent: li,
                        first_line_indent: fi,
                        space_before: Some(3.0),
                        align: Some(designcraft_doc::Align::Left),
                        tabs: Some(vec![tab_stop_num.clone(), tab_stop]),
                        ..Default::default()
                    },
                    chars: designcraft_doc::CharAttrs::default(),
                    shortcut: String::new(),
                });
            }
            if !found_sec {
                st.paragraph.push(designcraft_doc::ParagraphStyle {
                    name: "TOC Section Header".to_string(),
                    based_on: Some(designcraft_doc::story::BASIC_PARAGRAPH.into()),
                    next_style: None,
                    para: designcraft_doc::ParaAttrs {
                        left_indent: li,
                        first_line_indent: fi,
                        space_before: Some(8.0),
                        space_after: Some(2.0),
                        align: Some(designcraft_doc::Align::Left),
                        tabs: Some(vec![tab_stop_num]),
                        ..Default::default()
                    },
                    chars: designcraft_doc::CharAttrs { font_style: Some("Bold".into()), size: Some(10.5), ..Default::default() },
                    shortcut: String::new(),
                });
            }
            if !found_hdr {
                st.paragraph.push(designcraft_doc::ParagraphStyle {
                    name: "TOC TablePage Header".to_string(),
                    based_on: Some(designcraft_doc::story::BASIC_PARAGRAPH.into()),
                    next_style: None,
                    para: designcraft_doc::ParaAttrs {
                        space_after: Some(8.0),
                        align: Some(designcraft_doc::Align::Left),
                        tabs: Some(vec![designcraft_doc::TabStop {
                            position: width.max(36.0),
                            align: designcraft_doc::TabAlign::Right,
                            leader: String::new(),
                            align_on: String::new(),
                        }]),
                        ..Default::default()
                    },
                    chars: designcraft_doc::CharAttrs { size: Some(10.0), fill_tint: Some(0.6), ..Default::default() },
                    shortcut: String::new(),
                });
            }
        } else {
            let mut found = false;
            for style in &mut d.styles_mut().paragraph {
                let Some(idx) = style.name.strip_prefix(prefix).and_then(|rest| rest.strip_prefix(' ')).and_then(|n| n.parse::<usize>().ok()) else {
                    continue;
                };
                found = true;
                let base_indent = (idx.saturating_sub(1) as f64) * 12.0;
                let (li, fi) = if hanging { (Some(base_indent + hanging_indent), Some(-hanging_indent)) } else { (Some(base_indent), Some(0.0)) };
                style.para.left_indent = li;
                style.para.first_line_indent = fi;
                style.para.tabs = Some(vec![tab_stop.clone()]);
            }

            if !found {
                let (left_ind, first_ind) = if hanging { (Some(hanging_indent), Some(-hanging_indent)) } else { (Some(0.0), Some(0.0)) };
                let st = d.styles_mut();
                st.paragraph.push(designcraft_doc::ParagraphStyle {
                    name: level_one.clone(),
                    based_on: Some(designcraft_doc::story::BASIC_PARAGRAPH.into()),
                    next_style: None,
                    para: designcraft_doc::ParaAttrs {
                        left_indent: left_ind,
                        first_line_indent: first_ind,
                        space_before: Some(4.0),
                        align: Some(designcraft_doc::Align::Left),
                        tabs: Some(vec![tab_stop]),
                        ..Default::default()
                    },
                    chars: designcraft_doc::CharAttrs::default(),
                    shortcut: String::new(),
                });
            }
        }
        Ok(serde_json::Value::Null)
    });
}

pub(crate) fn compute_detected_prefix_width(st: &PubgenState) -> f64 {
    if st.toc_layout_style == 1 {
        // TablePage: measure width of number column only (e.g. "4.2.1", "04.01", "4.10.12")
        let max_w = st
            .card1_records
            .iter()
            .filter_map(|row| {
                let r_num = row.get(st.card1_num_col.min(2)).map(String::as_str).unwrap_or("").trim();
                let clean_num = r_num.trim_end_matches('.');
                if clean_num.is_empty() { None } else { Some(estimate_text_advance(&format!("{clean_num}  "))) }
            })
            .max_by(|a, b| a.total_cmp(b))
            .unwrap_or(36.0);
        max_w.clamp(28.0, 54.0)
    } else {
        st.card1_records
            .iter()
            .filter_map(|row| {
                let r_type = row.get(st.card1_type_col.min(2)).map(String::as_str).unwrap_or("").trim();
                let r_num = row.get(st.card1_num_col.min(2)).map(String::as_str).unwrap_or("").trim();
                let prefix = [r_type, r_num].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
                if prefix.is_empty() { None } else { Some(estimate_text_advance(&format!("{prefix} "))) }
            })
            .max_by(|a, b| a.total_cmp(b))
            .unwrap_or(68.0)
    }
}

/// The entry that lists the table of contents itself ("Daftar Isi .... 5").
///
/// The flat lists get it from `enrich_toc_story`, which rewrites their text; a paragraph list
/// keeps the engine's own level styles, so its entry is added as a paragraph of its own.
pub(crate) fn add_toc_self_entry(app: &mut DesignApp, sid: designcraft_doc::StoryId, plan: &TocPlan, toc_page: usize) {
    if !plan.include_self {
        return;
    }
    let title = plan.title_or_contents().to_string();
    let _ = app.session.edit(|doc, _| {
        let page_label = doc.page_name(toc_page);
        let Some(story) = doc.story_mut(sid) else {
            return Ok(serde_json::Value::Null);
        };
        // Already listed (a rebuild starts from the engine's fresh story, but a second call on the
        // same story must not add the entry twice). The title line is not an entry.
        let ranges = story.para_ranges();
        let listed =
            ranges.iter().skip(1).any(|r| story.text[r.clone()].split('\t').next().unwrap_or_default().trim().eq_ignore_ascii_case(title.trim()));
        if listed {
            return Ok(serde_json::Value::Null);
        }
        // Where it belongs in page order, like the entries around it: before the first entry whose
        // page number is higher. A label that isn't plain digits (roman front matter) or a table
        // without numbered entries keeps it at the top, right after the title.
        let page_no = page_label.trim().parse::<u64>().ok();
        let mut at = ranges.last().map_or_else(|| story.len(), |r| r.end);
        for r in ranges.iter().skip(1) {
            let label = story.text[r.clone()].rsplit('\t').next().unwrap_or_default().trim().to_string();
            let higher = match (page_no, label.parse::<u64>().ok()) {
                (Some(page), Some(other)) => other > page,
                (None, Some(_)) => true,
                _ => false,
            };
            if higher {
                at = r.start;
                break;
            }
        }
        let entry = if at >= story.len() { format!("\n{title}\t{page_label}") } else { format!("{title}\t{page_label}\n") };
        let start = if at >= story.len() { at + 1 } else { at };
        story.insert(at, &entry);
        story.format_paras(start..start, |f| *f = designcraft_doc::ParaFormat { style: "TOC Level 1".to_string(), ..Default::default() });
        Ok(serde_json::Value::Null)
    });
}

/// Wrap a paragraph TOC title line so that continuation lines do not crowd the right margin
/// and page numbers, and maintain ample dot leader space before the page number.
pub(crate) fn wrap_paragraph_title(clean_title: &str, max_line_w: f64) -> String {
    let raw_words: Vec<&str> = clean_title.split_whitespace().collect();
    if raw_words.len() <= 1 {
        return clean_title.to_string();
    }

    // Attach any standalone "/" to the preceding word so that lines never begin with a slash
    let mut words: Vec<String> = Vec::new();
    for w in raw_words {
        if w == "/" && !words.is_empty() {
            if let Some(prev) = words.last_mut() {
                prev.push_str(" /");
            }
        } else {
            words.push(w.to_string());
        }
    }

    let mut lines: Vec<String> = Vec::new();
    let mut cur_line = String::new();

    for word in words {
        let candidate = if cur_line.is_empty() { word.clone() } else { format!("{cur_line} {word}") };

        if estimate_text_advance(&candidate) <= max_line_w || cur_line.is_empty() {
            cur_line = candidate;
        } else {
            lines.push(cur_line);
            cur_line = word;
        }
    }

    if !cur_line.is_empty() {
        lines.push(cur_line);
    }

    lines.join(&designcraft_doc::story::FORCED_LINE_BREAK.to_string())
}

/// Early wrapping for paragraph TOC entries so that long headings wrap cleanly before the
/// page number column, while maintaining character styling (such as italic for English halves
/// in bilingual paired headings).
pub(crate) fn enrich_paragraph_toc_story(app: &mut DesignApp, sid: designcraft_doc::StoryId, width: f64) {
    let _ = app.session.edit(|doc, _| {
        let story = doc.story_mut(sid).ok_or(designcraft_doc::DocError::NoStory(sid))?;
        let ranges = story.para_ranges();
        if ranges.is_empty() {
            return Ok(serde_json::Value::Null);
        }

        let mut new_lines = Vec::new();
        let mut para_styles = Vec::new();
        let mut en_spans: Vec<(std::ops::Range<usize>, String)> = Vec::new();
        let mut current_offset = 0;

        for (pi, r) in ranges.into_iter().enumerate() {
            let para_style = story.paras.get(pi).map(|p| p.style.clone()).unwrap_or_else(|| "TOC Level 1".into());
            let para_text = story.text[r].trim_end_matches('\r').to_string();

            if pi == 0 || !para_text.contains('\t') {
                let line_len = para_text.len();
                new_lines.push(para_text);
                para_styles.push(para_style);
                current_offset += line_len + 1;
                continue;
            }

            let (title, page_part) = match para_text.split_once('\t') {
                Some((t, p)) => (t, p),
                None => {
                    let line_len = para_text.len();
                    new_lines.push(para_text);
                    para_styles.push(para_style);
                    current_offset += line_len + 1;
                    continue;
                }
            };

            let clean_title = title.replace(designcraft_doc::story::FORCED_LINE_BREAK, " ");
            let clean_title = clean_title.trim();

            let level = para_style.strip_prefix("TOC Level ").and_then(|s| s.parse::<usize>().ok()).unwrap_or(1);
            let base_indent = (level.saturating_sub(1) as f64) * 12.0;

            let page_trim = page_part.trim();
            let page_w = estimate_text_advance(page_trim);
            let min_leader_gap = 48.0;
            let right_reserve = page_w + min_leader_gap;
            let max_line_w = (width - base_indent - right_reserve).max(80.0);

            let wrapped_title = if clean_title.is_empty() {
                String::new()
            } else if estimate_text_advance(clean_title) <= max_line_w {
                clean_title.to_string()
            } else {
                wrap_paragraph_title(clean_title, max_line_w)
            };

            let new_line = format!("{wrapped_title}\t{page_part}");
            let line_len = new_line.len();

            // Detect English half in bilingual paired heading ("Indonesian / English")
            if let Some(slash_idx) = wrapped_title.find(" / ") {
                let en_start = current_offset + slash_idx + 3;
                let en_end = current_offset + wrapped_title.len();
                if en_start < en_end {
                    en_spans.push((en_start..en_end, "TOC English".to_string()));
                }
            } else if let Some(slash_idx) = wrapped_title.find(" /") {
                let after_slash = slash_idx + 2;
                let mut en_start_rel = after_slash;
                for c in wrapped_title[after_slash..].chars() {
                    if c.is_whitespace() || c == designcraft_doc::story::FORCED_LINE_BREAK {
                        en_start_rel += c.len_utf8();
                    } else {
                        break;
                    }
                }
                let en_start = current_offset + en_start_rel;
                let en_end = current_offset + wrapped_title.len();
                if en_start < en_end {
                    en_spans.push((en_start..en_end, "TOC English".to_string()));
                }
            }

            new_lines.push(new_line);
            para_styles.push(para_style);
            current_offset += line_len + 1;
        }

        let full_text = new_lines.join("\n");
        let len = story.len();
        story.replace(0..len, &full_text);

        story.format_chars(0..story.len(), |f| f.style = designcraft_doc::NO_CHAR_STYLE.into());
        for (span, style) in en_spans {
            story.format_chars(span, |f| f.style = style.clone());
        }

        for (pi, r) in story.para_ranges().into_iter().enumerate() {
            if let Some(st_name) = para_styles.get(pi) {
                story.format_paras(r.start..r.start, |f| {
                    *f = designcraft_doc::ParaFormat { style: st_name.clone(), ..Default::default() };
                });
            }
        }

        Ok(serde_json::Value::Null)
    });
}

pub(crate) struct TocPostProcessGeom {
    pub width: f64,
    pub hanging_indent: f64,
    pub target_page: usize,
    pub pages_added: u64,
}

pub(crate) fn apply_toc_post_process(
    app: &mut DesignApp,
    st: &PubgenState,
    plan: &TocPlan,
    sid: designcraft_doc::StoryId,
    geom: TocPostProcessGeom,
) -> u64 {
    let TocPostProcessGeom { width, hanging_indent, target_page, mut pages_added } = geom;
    enrich_toc_story(app, sid, st, plan, width, hanging_indent, target_page);

    // A paragraph list keeps the engine's own level styles, so the entry that lists the table of
    // contents itself is added here: `enrich_toc_story` rewrites the flat lists and skips them.
    if plan.is_paragraph_toc() {
        add_toc_self_entry(app, sid, plan, target_page);
        enrich_paragraph_toc_story(app, sid, width);
    }

    let entry_style = format!("{} 1", plan.entry_prefix());
    let _ = app.session.edit(|doc, _| {
        if let Some(story) = doc.story_mut(sid) {
            let ranges = story.para_ranges();
            for (pi, r) in ranges.into_iter().enumerate() {
                let para_text = story.text[r.clone()].trim();
                let style_name: String = if plan.layout == 1 {
                    if pi == 0
                        && !plan.title.trim().is_empty()
                        && (para_text == plan.title.trim()
                            || para_text.eq_ignore_ascii_case("contents")
                            || para_text.eq_ignore_ascii_case("daftar isi")
                            || para_text.eq_ignore_ascii_case("daftar tabel")
                            || para_text.eq_ignore_ascii_case("daftar grafik")
                            || para_text.eq_ignore_ascii_case("daftar chart")
                            || para_text.eq_ignore_ascii_case("daftar tabel / list of tables")
                            || para_text.eq_ignore_ascii_case("daftar grafik / list of charts")
                            || para_text.eq_ignore_ascii_case("daftar isi / table of contents"))
                    {
                        "TOC Title".to_string()
                    } else if is_toc_header_line(para_text) {
                        "TOC TablePage Header".to_string()
                    } else if para_text.split('\t').count() == 2 {
                        "TOC Section Header".to_string()
                    } else {
                        entry_style.clone()
                    }
                } else if pi == 0 {
                    "TOC Title".to_string()
                } else {
                    entry_style.clone()
                };

                // A paragraph list keeps each entry's own "TOC Level n" from `toc.generate`;
                // flattening it to level 1 would lose the heading nesting.
                if plan.is_paragraph_toc() && pi > 0 {
                    continue;
                }

                // The Tables and Charts lists center their title line.
                let center = pi == 0 && style_name == "TOC Title" && plan.kind() != 0;
                story.format_paras(r.start..r.start, |f| {
                    *f = designcraft_doc::ParaFormat { style: style_name.clone(), ..Default::default() };
                    if center {
                        f.para.align = Some(designcraft_doc::Align::Center);
                    }
                });

                if style_name == "TOC TablePage Header"
                    && let Some(pos) = story.text[r.clone()].find(designcraft_doc::story::FORCED_LINE_BREAK)
                {
                    let second_line_start = r.start + pos + designcraft_doc::story::FORCED_LINE_BREAK.len_utf8();
                    let second_line_end = r.end;
                    if second_line_start < second_line_end {
                        story.format_chars(second_line_start..second_line_end, |f| {
                            f.style = "TOC English".to_string();
                            f.over.font_style = Some("Italic".to_string());
                        });
                    }
                } else if style_name == "TOC Section Header" {
                    if let Some(slash_idx) = story.text[r.clone()].find('/') {
                        let en_start = r.start + slash_idx;
                        let en_end = r.end;
                        if en_start < en_end {
                            story.format_chars(en_start..en_end, |f| {
                                f.style = "TOC English".to_string();
                                f.over.font_style = Some("Bold Italic".to_string());
                            });
                        }
                    }
                } else if style_name == entry_style
                    && let Some(pos) = story.text[r.clone()].find(designcraft_doc::story::FORCED_LINE_BREAK)
                {
                    let second_line_start = r.start + pos + designcraft_doc::story::FORCED_LINE_BREAK.len_utf8();
                    let second_line_end = r.end;
                    if second_line_start < second_line_end {
                        story.format_chars(second_line_start..second_line_end, |f| {
                            f.style = "TOC English".to_string();
                            f.over.font_style = Some("Italic".to_string());
                        });
                    }
                }
            }
        }
        Ok(serde_json::Value::Null)
    });

    ensure_toc_entry_style(app, width, plan.hanging, hanging_indent, plan.layout, plan.entry_prefix());

    if let Ok(af_res) = app.run("text.autoflow", json!({"story": sid.0, "maxPages": 50, "insert": true}))
        && let Some(extra) = af_res.get("pagesAdded").and_then(Value::as_u64)
    {
        pages_added += extra;
    }

    pages_added = sync_toc_continuation_headers(app, st, sid, plan, pages_added);

    pages_added
}

pub const TOC_CONTINUATION_HEADER_LABEL: &str = "pubgen_toc_continuation_header";
pub(crate) const TOC_CONT_HEADER_H: f64 = 18.0;
pub(crate) const TOC_CONT_HEADER_GAP: f64 = 6.0;

#[cfg(test)]
#[allow(dead_code)]
pub(crate) fn remove_toc_continuation_headers(app: &mut DesignApp) {
    let _ = app.session.edit(|doc, _| {
        let mut to_remove = Vec::new();
        for spread in &doc.spreads {
            for it in &spread.items {
                if it.label == TOC_CONTINUATION_HEADER_LABEL {
                    to_remove.push(it.id);
                }
            }
        }
        for id in to_remove {
            let _ = doc.remove_item(id);
        }
        Ok(serde_json::Value::Null)
    });
}

/// Remove the continuation-page headers of the table of contents `sid` — the ones on the pages its
/// continuation frames sit on — plus any orphan (a header on a page no table of contents occupies),
/// leaving the other tables of contents alone.
pub(crate) fn remove_toc_continuation_headers_of(app: &mut DesignApp, sid: designcraft_doc::StoryId) {
    let _ = app.session.edit(|doc, _| {
        let pages_of = |story: designcraft_doc::StoryId| -> Vec<usize> {
            doc.story(story).map(|s| s.frames.iter().skip(1).filter_map(|f| doc.page_of_item(*f)).collect()).unwrap_or_default()
        };
        let mine = pages_of(sid);
        let others: Vec<usize> = doc.tocs.iter().filter(|t| t.story != sid).flat_map(|t| pages_of(t.story)).collect();
        let mut to_remove = Vec::new();
        for spread in &doc.spreads {
            for it in &spread.items {
                if it.label != TOC_CONTINUATION_HEADER_LABEL {
                    continue;
                }
                if let Some(pg) = doc.page_of_item(it.id)
                    && (mine.contains(&pg) || !others.contains(&pg))
                {
                    to_remove.push(it.id);
                }
            }
        }
        for id in to_remove {
            let _ = doc.remove_item(id);
        }
        Ok(serde_json::Value::Null)
    });
}

pub(crate) fn sync_toc_continuation_headers(
    app: &mut DesignApp,
    st: &PubgenState,
    sid: designcraft_doc::StoryId,
    plan: &TocPlan,
    mut pages_added: u64,
) -> u64 {
    remove_toc_continuation_headers_of(app, sid);

    let (header_text, style_name) = if plan.layout == 1 {
        let detected = app
            .session
            .active()
            .and_then(|a| a.doc.story(sid).and_then(|s| s.text.lines().find(|l| is_toc_header_line(l.trim())).map(|l| l.trim().to_string())));

        let text = detected.unwrap_or_else(|| toc_header_line(plan, st));

        (text, "TOC TablePage Header")
    } else {
        let title = plan.title_or_contents();
        let is_id = title.to_lowercase().contains("daftar") || title.to_lowercase().contains("tabel") || title.to_lowercase().contains("grafik");
        let cont_suffix = if is_id { "(Lanjutan)" } else { "(Continued)" };
        (format!("{title} {cont_suffix}"), "TOC Title")
    };

    for _iter in 0..5 {
        let active = match app.session.active() {
            Some(a) => a,
            None => break,
        };

        let frames = match active.doc.story(sid) {
            Some(s) if s.frames.len() > 1 => s.frames.clone(),
            _ => break,
        };

        let first_pg = frames.first().and_then(|f| active.doc.page_of_item(*f));

        let cs = designcraft_compose::compose_story(&active.doc, sid, &Default::default());

        struct FramePlan {
            fid: designcraft_doc::ItemId,
            spread_ref: designcraft_doc::SpreadRef,
            layer: designcraft_doc::LayerId,
            header_rect: designcraft_geom::Rect,
            flow_rect: designcraft_geom::Rect,
            needs_header: bool,
            needs_resize: bool,
        }

        let mut plans = Vec::new();

        for &fid in &frames[1..] {
            let has_text = cs.frame(fid).is_some_and(|ft| !ft.lines.is_empty());
            if !has_text && cs.overset_at.is_none() {
                continue;
            }

            let Some(pg) = active.doc.page_of_item(fid) else { continue };
            if Some(pg) == first_pg {
                continue;
            }

            let Some((si, pi)) = active.doc.page_loc(pg) else { continue };
            let Some(spread) = active.doc.spreads.get(si) else { continue };
            let Some(page) = spread.pages.get(pi) else { continue };
            let m = page.margin_rect();

            let cont_h = if header_text.contains(designcraft_doc::story::FORCED_LINE_BREAK) { 28.0 } else { TOC_CONT_HEADER_H };
            let header_rect = designcraft_geom::Rect::new(m.x0, m.y0, m.x1, m.y0 + cont_h);
            let flow_top = (m.y0 + cont_h + TOC_CONT_HEADER_GAP).min(m.y1 - 10.0);
            let flow_rect = designcraft_geom::Rect::new(m.x0, flow_top, m.x1, m.y1);

            let layer = active.doc.item(fid).map(|it| it.layer).unwrap_or_else(|| active.doc.default_layer());

            let has_hdr = spread.items.iter().any(|it| it.label == TOC_CONTINUATION_HEADER_LABEL && active.doc.page_of_item(it.id) == Some(pg));

            let current_b = active.doc.item(fid).map(|it| it.bounds()).unwrap_or(designcraft_geom::Rect::ZERO);
            let needs_resize = (current_b.y0 - flow_top).abs() > 1.0;

            if !has_hdr || needs_resize {
                plans.push(FramePlan {
                    fid,
                    spread_ref: designcraft_doc::SpreadRef::Doc(si),
                    layer,
                    header_rect,
                    flow_rect,
                    needs_header: !has_hdr,
                    needs_resize,
                });
            }
        }

        if plans.is_empty() {
            break;
        }

        let mut resized_any = false;
        let _ = app.session.edit(|doc, _| {
            for p in &plans {
                if p.needs_header {
                    let para = designcraft_doc::ParaFormat { style: style_name.to_string(), ..Default::default() };
                    if let Ok((hdr_id, hdr_sid)) = doc.add_text_frame(p.spread_ref, p.header_rect, p.layer, &header_text, para) {
                        if let Some(it) = doc.item_mut(hdr_id) {
                            it.label = TOC_CONTINUATION_HEADER_LABEL.to_string();
                            it.name = "TOC Continuation Header".to_string();
                        }
                        if let Some(hdr_story) = doc.story_mut(hdr_sid)
                            && let Some(pos) = hdr_story.text.find(designcraft_doc::story::FORCED_LINE_BREAK)
                        {
                            let start = pos + designcraft_doc::story::FORCED_LINE_BREAK.len_utf8();
                            let end = hdr_story.len();
                            if start < end {
                                hdr_story.format_chars(start..end, |f| {
                                    f.style = "TOC English".to_string();
                                    f.over.font_style = Some("Italic".to_string());
                                });
                            }
                        }
                    }
                }
                if p.needs_resize
                    && let Some(it) = doc.item_mut(p.fid)
                {
                    it.path = designcraft_geom::shapes::rectangle(p.flow_rect);
                    resized_any = true;
                }
            }
            Ok(serde_json::Value::Null)
        });

        if resized_any {
            if let Ok(af_res) = app.run("text.autoflow", json!({"story": sid.0, "maxPages": 50, "insert": true}))
                && let Some(extra) = af_res.get("pagesAdded").and_then(Value::as_u64)
            {
                pages_added += extra;
            }
        } else {
            break;
        }
    }

    pages_added
}

/// The story of the table of contents whose first frame is on page `page`, if any.
pub(crate) fn toc_story_on_page(app: &DesignApp, page: usize) -> Option<designcraft_doc::StoryId> {
    app.session.active()?.doc.toc_on_page(page).map(|t| t.story)
}

/// The page a table of contents' first frame sits on.
pub(crate) fn toc_story_page(app: &DesignApp, sid: designcraft_doc::StoryId) -> Option<usize> {
    let active = app.session.active()?;
    let story = active.doc.story(sid)?;
    story.frames.first().and_then(|f| active.doc.page_of_item(*f))
}

/// Text width of a page's margins (the TOC's column).
pub(crate) fn page_margin_width(app: &DesignApp, page: usize) -> Result<f64, String> {
    let active = app.session.active().ok_or("No active document")?;
    let (si, pi) = active.doc.page_loc(page).ok_or("Page location not found")?;
    let spread = active.doc.spreads.get(si).ok_or("Spread missing")?;
    let p = spread.pages.get(pi).ok_or("Page missing")?;
    let m = p.margin_rect();
    Ok((m.x1 - m.x0).max(100.0))
}

/// Hanging indent of wrapped TOC entries for a layout.
pub(crate) fn toc_hanging_indent(st: &PubgenState, layout: usize) -> f64 {
    let detected = compute_detected_prefix_width(st);
    if layout == 1 { detected.round().clamp(28.0, 60.0) } else { detected.round().clamp(48.0, 140.0) }
}

/// Generate (or regenerate) one table of contents on `page` and run the panel's post-process
/// (type/number merging, title styles, continuation pages and headers).
/// Whether any paragraph of the document carries `style` (the panel's own marker styles are only
/// present once a page has been generated with them).
pub(crate) fn document_uses_style(app: &DesignApp, style: &str) -> bool {
    app.session.active().is_some_and(|a| a.doc.stories.values().any(|s| s.paras.iter().any(|p| p.style == style)))
}

pub(crate) fn generate_toc(app: &mut DesignApp, st: &PubgenState, page: usize, plan: &TocPlan, replace: bool) -> Result<(u64, u64), String> {
    // Ensure the TOC page carries document margins (BPS A4 facing margins), rather than
    // uninitialized or 0-pt margins inherited from an adjacent full-bleed cover/divider page.
    let doc_m = {
        let active = app.session.active().ok_or("No active document")?;
        super::super::detect_document_margins(&active.doc)
    };
    let _ = app.session.edit(|doc, _| {
        if let Some((si, pi)) = doc.page_loc(page)
            && let Some(sp) = doc.spreads.get_mut(si)
        {
            let sp = std::sync::Arc::make_mut(sp);
            if let Some(pg) = sp.pages.get_mut(pi) {
                pg.margins = doc_m;
                pg.local_margins = true;
            }
            sp.relayout();
        }
        Ok(serde_json::Value::Null)
    });

    let width = page_margin_width(app, page)?;
    let hanging_indent = toc_hanging_indent(st, plan.layout);

    let margin_rect = app.session.active().and_then(|a| {
        let (si, pi) = a.doc.page_loc(page)?;
        Some(a.doc.spreads.get(si)?.pages.get(pi)?.margin_rect())
    });

    // A document whose pages were made before the narrative style existed still lists its
    // chapters, rather than coming up empty until its pages are generated again.
    let legacy = plan.clone();
    let plan = if plan.is_paragraph_toc() && !document_uses_style(app, TOC_NARRATIVE_STYLE) { legacy.with_legacy_chapters(st) } else { legacy };
    let plan = &plan;

    for level in &plan.levels {
        ensure_para_style(app, &level.style);
    }
    ensure_toc_entry_style(app, width, plan.hanging, hanging_indent, plan.layout, plan.entry_prefix());

    let mut gen_params = json!({
        "page": page + 1,
        "title": plan.title_or_contents(),
        "entries": plan.entries_json(),
        "replace": replace,
        "autoflow": true
    });
    if let Some(m) = margin_rect {
        gen_params["rect"] = json!([m.x0, m.y0, m.x1, m.y1]);
    }

    let res = app.run("toc.generate", gen_params)?;

    let count = res.get("entries").and_then(Value::as_u64).unwrap_or(0);
    let pages_added = res.get("pagesAdded").and_then(Value::as_u64).unwrap_or(0);
    let sid_u64 = res.get("story").and_then(Value::as_u64).ok_or("TOC story missing")?;
    let sid = designcraft_doc::StoryId(sid_u64);

    let final_pages_added = apply_toc_post_process(app, st, plan, sid, TocPostProcessGeom { width, hanging_indent, target_page: page, pages_added });
    Ok((count, final_pages_added))
}

pub(crate) fn execute_add_toc(app: &mut DesignApp, st: &mut PubgenState) -> Result<String, String> {
    if st.active_profile().id == "bps_brs" || st.cover_style == 13 {
        return Err("Table of Contents is not supported for BPS BRS publications".to_string());
    }
    if app.session.active().is_none() {
        return Err("No active document".to_string());
    }
    let selected_page =
        app.session.active().and_then(|s| s.selection.page).or_else(|| crate::canvas::current_page(app)).unwrap_or_else(|| target_page_index(app));
    let selected_label = app.session.page_label(selected_page);

    let (target_page, replace) = if st.toc_insert_after {
        let _ = app.run("layout.pages.insert", json!({"after": selected_page, "count": 1}))?;
        let new_page = selected_page + 1;
        if let Some(active) = app.session.active_mut() {
            active.selection.page = Some(new_page);
        }
        crate::canvas::go_to_page(app, new_page);
        (new_page, false)
    } else {
        (selected_page, toc_story_on_page(app, selected_page).is_some())
    };

    let target_label = app.session.page_label(target_page);
    let plan = TocPlan::from_state(st);
    let (count, final_pages_added) = generate_toc(app, st, target_page, &plan, replace)?;

    let cont_msg = if final_pages_added > 0 { format!(" across {} pages", final_pages_added + 1) } else { String::new() };

    let kind = TOC_KINDS.get(plan.kind()).copied().unwrap_or(TOC_KINDS[0]);
    if st.toc_insert_after {
        Ok(format!("Inserted blank page and added {kind} on Page {target_label} after Page {selected_label} ({count} entries{cont_msg})"))
    } else {
        Ok(format!("Added {kind} on Page {target_label} ({count} entries{cont_msg})"))
    }
}

/// Rebuild the table of contents on the page in view, keeping the TOC style, title and filter it
/// was created with. With none on this page it is added, as when the document had none.
pub(crate) fn execute_rebuild_toc(app: &mut DesignApp, st: &mut PubgenState) -> Result<String, String> {
    if st.active_profile().id == "bps_brs" || st.cover_style == 13 {
        return Err("Table of Contents is not supported for BPS BRS publications".to_string());
    }
    let cur_page = target_page_index(app);
    let Some(sid) = toc_story_on_page(app, cur_page) else {
        return execute_add_toc(app, st);
    };

    let plan = {
        let active = app.session.active().ok_or("No active document")?;
        let toc = active.doc.toc_of_story(sid).ok_or("No table of contents exists")?;
        TocPlan::from_toc(st, toc)
    };

    let toc_label = app.session.page_label(cur_page);
    let (count, final_pages_added) = generate_toc(app, st, cur_page, &plan, true)?;

    let cont_msg = if final_pages_added > 0 { format!(" across {} pages", final_pages_added + 1) } else { String::new() };

    Ok(format!("Rebuilt TOC on Page {toc_label} ({count} entries{cont_msg})"))
}

/// Rebuild every table of contents in the document (after renumbering), each with its own TOC
/// style, title and filter.
pub(crate) fn rebuild_all_tocs(app: &mut DesignApp, st: &PubgenState) -> Result<String, String> {
    let story_ids: Vec<designcraft_doc::StoryId> = {
        let active = app.session.active().ok_or("No active document")?;
        active.doc.tocs.iter().map(|t| t.story).collect()
    };
    if story_ids.is_empty() {
        return Ok(String::new());
    }

    let mut rebuilt = 0usize;
    let mut entries = 0u64;
    for sid in story_ids {
        // Look the page up again each time: regenerating one table can add or remove pages.
        let Some(page) = toc_story_page(app, sid) else { continue };
        let plan = {
            let active = match app.session.active() {
                Some(a) => a,
                None => break,
            };
            match active.doc.toc_of_story(sid) {
                Some(toc) => TocPlan::from_toc(st, toc),
                None => continue,
            }
        };
        let (n, _) = generate_toc(app, st, page, &plan, true)?;
        entries += n;
        rebuilt += 1;
    }

    if rebuilt == 0 {
        return Ok(String::new());
    }
    Ok(format!("{rebuilt} table(s) of contents rebuilt ({entries} entries)"))
}
