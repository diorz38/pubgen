//! The table generation engine: CSV matrix -> native styled table items.

mod style;
#[cfg(test)]
pub(crate) mod tests;

use super::{
    DesignApp, PubgenState, Value, ensure_swatch, is_index_or_empty, json, matches_pubgen_row_condition, page_utils, story_is_overset,
    target_page_index,
};

#[derive(Debug, Clone)]
pub(crate) struct TableInsertOutput {
    pub message: String,
    pub story_id: designcraft_doc::StoryId,
    pub frame_id: designcraft_doc::ItemId,
    pub page_idx: usize,
}

pub(crate) fn execute_insert_table(app: &mut DesignApp, st: &PubgenState) -> Result<String, String> {
    let doc_margins = {
        let active = app.session.active().ok_or("No active document")?;
        page_utils::detect_document_margins(&active.doc)
    };
    let info = execute_insert_table_matrix_info(app, st, None, None)?;
    let mut cur_page = info.page_idx;
    thread_overset_table(app, &mut cur_page, info.story_id, info.frame_id, doc_margins);
    Ok(info.message)
}

/// One table cell of the tab-delimited text `table.convertFromText` reads. A paragraph break would
/// split the cell into extra rows and a tab into extra columns, so an Excel line break becomes the
/// story's forced line break (U+2028), which the table cell keeps on multiple lines.
pub(crate) fn table_cell_text(cell: &str) -> String {
    let normalized = cell.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(normalized.len());
    for (i, line) in normalized.split('\n').enumerate() {
        if i > 0 {
            out.push(designcraft_doc::FORCED_LINE_BREAK);
        }
        out.push_str(line.replace('\t', " ").trim());
    }
    out
}

#[allow(dead_code)]
pub(crate) fn execute_insert_table_matrix(
    app: &mut DesignApp,
    st: &PubgenState,
    matrix_override: Option<&[Vec<String>]>,
    target_page_override: Option<usize>,
) -> Result<String, String> {
    execute_insert_table_matrix_info(app, st, matrix_override, target_page_override).map(|o| o.message)
}

struct TableTarget {
    story_id: u64,
    target_page_info: Option<usize>,
    created_frame_info: Option<(designcraft_doc::ItemId, usize, f64, f64, f64, f64, f64)>,
    fn_target: Option<(usize, [f64; 4])>,
}

fn compute_note_reserve_h(notes_len: usize, has_footnote_text: bool, bilingual_output: bool) -> f64 {
    if notes_len > 0 {
        (notes_len as f64 * (if bilingual_output { 32.0 } else { 16.0 }) + 20.0).clamp(32.0, 160.0)
    } else if has_footnote_text {
        32.0
    } else {
        0.0
    }
}

fn resolve_table_target(
    app: &mut DesignApp,
    st: &PubgenState,
    cur_page: usize,
    effective_placement: usize,
    notes_len: usize,
    has_footnote_text: bool,
) -> Result<TableTarget, String> {
    let active = app.session.active().ok_or("No active document")?;
    let has_caret = active.selection.text.is_some();
    if effective_placement == 0 && !has_caret {
        return Err("No active text insertion point. Select a text frame or choose 'New frame' / 'At page'.".into());
    }

    let has_footnote = has_footnote_text || notes_len > 0;
    let note_reserve_h = compute_note_reserve_h(notes_len, has_footnote_text, st.bilingual_output);

    match effective_placement {
        0 => {
            let story = active.selection.text.map(|t| t.story.0).ok_or("No active story")?;
            let mut fn_target = None;
            if let Some(fid) = active.selection.text.and_then(|t| t.frame)
                && let Some(loc) = active.doc.find(fid)
                && let designcraft_doc::SpreadRef::Doc(si) = loc.spread
                && let Some(spread) = active.doc.spreads.get(si)
                && let Some(item) = spread.items.iter().find(|it| it.id == fid)
            {
                let b = item.bounds();
                let fn_y0 = b.y1 + 6.0;
                fn_target = Some((si, [b.x0, fn_y0, b.x1, fn_y0 + 24.0]));
            }
            Ok(TableTarget { story_id: story, target_page_info: None, created_frame_info: None, fn_target })
        }
        2 => {
            let (spread_idx, page_in_spread) = active.doc.page_loc(cur_page).unwrap_or((0, 0));
            let spread = active.doc.spreads.get(spread_idx).ok_or("Spread missing")?;
            let page = spread.pages.get(page_in_spread).ok_or("Page missing")?;
            let margin = page.margin_rect();
            let page_r = page.bounds();

            let slot_title_bottom = spread
                .items
                .iter()
                .filter_map(|it| {
                    if it.label.starts_with("#slot:text:table_") {
                        let b = it.bounds();
                        (b.x0 < page_r.x1 && b.x1 > page_r.x0).then_some(b.y1)
                    } else {
                        None
                    }
                })
                .fold(f64::NEG_INFINITY, f64::max);

            let mut title_bottom = margin.y0;
            if slot_title_bottom.is_finite() {
                title_bottom = slot_title_bottom;
            } else {
                for it in &spread.items {
                    let b = it.bounds();
                    if b.x0 < page_r.x1
                        && b.x1 > page_r.x0
                        && (st.active_profile().id == "bps_brs" || b.y0 < margin.y0 + 260.0)
                        && !it.label.starts_with("#slot:text:source")
                        && !it.label.starts_with("#slot:text:footnote")
                    {
                        let is_table = it.text_frame().and_then(|tf| active.doc.story(tf.story)).is_some_and(|s| !s.tables.is_empty());
                        if !is_table && b.y1 > title_bottom {
                            title_bottom = b.y1;
                        }
                    }
                }
            }

            let gap_below_title = pubgen_core::addons::builtin_addon_extensions(&st.active_profile().id)
                .and_then(|e| e.paragraph_layout)
                .and_then(|p| p.table_gap_below_title_pt)
                .unwrap_or(6.0);
            let table_y0 = if title_bottom > margin.y0 { title_bottom + gap_below_title } else { margin.y0 };
            let available_h = (margin.y1 - table_y0).max(60.0);
            let max_table_h = if has_footnote { (available_h - note_reserve_h).max(40.0) } else { available_h };

            let res = app.run(
                "frame.create",
                json!({"spread": spread_idx, "rect": [margin.x0, table_y0, margin.x1, table_y0 + max_table_h], "content": "text", "caret": true}),
            )?;
            let sid = res["story"].as_u64().ok_or("Failed to get story ID")?;
            let fid = res["id"].as_u64().map(designcraft_doc::ItemId);
            let created_info = fid.map(|id| (id, spread_idx, margin.x0, margin.x1, table_y0, max_table_h, margin.y1));
            Ok(TableTarget { story_id: sid, target_page_info: Some(cur_page), created_frame_info: created_info, fn_target: None })
        }
        _ => {
            let page_idx = target_page_index(app);
            let (spread_idx, page_in_spread) = active.doc.page_loc(page_idx).unwrap_or((0, 0));
            let spread = active.doc.spreads.get(spread_idx).ok_or("Spread missing")?;
            let page = spread.pages.get(page_in_spread).ok_or("Page missing")?;
            let margin = page.margin_rect();
            let max_table_h = if has_footnote { (margin.height() - note_reserve_h).max(40.0) } else { margin.height() };

            let res = app.run(
                "frame.create",
                json!({"spread": spread_idx, "rect": [margin.x0, margin.y0, margin.x1, margin.y0 + max_table_h], "content": "text", "caret": true}),
            )?;
            let sid = res["story"].as_u64().ok_or("Failed to get story ID")?;
            let fid = res["id"].as_u64().map(designcraft_doc::ItemId);
            let created_info = fid.map(|id| (id, spread_idx, margin.x0, margin.x1, margin.y0, max_table_h, margin.y1));
            Ok(TableTarget { story_id: sid, target_page_info: Some(page_idx), created_frame_info: created_info, fn_target: None })
        }
    }
}

pub(crate) fn execute_insert_table_matrix_info(
    app: &mut DesignApp,
    st: &PubgenState,
    matrix_override: Option<&[Vec<String>]>,
    target_page_override: Option<usize>,
) -> Result<TableInsertOutput, String> {
    let source_matrix = matrix_override.unwrap_or(&st.card2_matrix);
    if source_matrix.is_empty() {
        return Err("No tabular data to insert".into());
    }

    let style::PreparedTableInput {
        active_theme,
        table_notes,
        footnote_text,
        rows_count,
        cols_count,
        col_levels,
        num_header_rows,
        has_merged_headers,
        total_rows,
        table_text,
    } = style::prepare_table_input(source_matrix, st);

    let cur_page = target_page_override.unwrap_or_else(|| target_page_index(app));
    let effective_placement = if target_page_override.is_some() { 2 } else { st.card2_placement };
    let TableTarget { story_id, target_page_info, created_frame_info, fn_target } =
        resolve_table_target(app, st, cur_page, effective_placement, table_notes.len(), footnote_text.is_some())?;

    // Step 2: Insert the tab-delimited text into story
    app.run("text.insert", json!({"text": table_text}))?;

    // Step 3: Select all paragraphs in the inserted story and convert to table
    let text_len = {
        let act = app.session.active().ok_or("No active document")?;
        let story = act.doc.story(designcraft_doc::StoryId(story_id)).ok_or("Story not found")?;
        story.text.len()
    };
    app.run("text.select", json!({"story": story_id, "anchor": 0, "focus": text_len}))?;

    // Step 4: Convert Text to Table
    let res = app.run("table.convertFromText", json!({"columnSeparator": "tab"}))?;

    let header_rows_count = if has_merged_headers {
        num_header_rows
    } else if st.card2_first_row_header && rows_count > 1 {
        1
    } else {
        0
    };
    let is_brs = st.active_profile().id == "bps_brs";
    let footer_enabled = !is_brs && st.card2_table_footer && st.active_profile().table_styling.include_table_footer;
    let footer_rows_count = if footer_enabled && rows_count > header_rows_count + 1 { 1 } else { 0 };
    if header_rows_count > 0 || footer_rows_count > 0 {
        let mut opts = json!({});
        if header_rows_count > 0 {
            opts["headerRows"] = json!(header_rows_count);
        }
        if footer_rows_count > 0 {
            opts["footerRows"] = json!(footer_rows_count);
        }
        let _ = app.run("table.options", opts);
    }

    // Step 5: Table Style (if not Horizontal Rules / BRS6, apply via command first)
    let style_names = ["Basic Grid", "Corporate Navy", "Minimalist", "Horizontal Rules", "BRS6"];
    if st.card2_style != 3
        && st.card2_style != 4
        && let Some(&style_name) = style_names.get(st.card2_style)
    {
        let border_weight = if st.card2_style == 1 { 2.0 } else { 0.5 };
        let _ = app.run(
            "style.table.create",
            json!({
                "name": style_name,
                "border": {"weight": border_weight}
            }),
        );
        let _ = app.run("style.table.apply", json!({"name": style_name}));
    }

    let table_id = res["table"]
        .as_u64()
        .or_else(|| {
            let act = app.session.active()?;
            let story = act.doc.story(designcraft_doc::StoryId(story_id))?;
            story.tables.keys().copied().next()
        })
        .ok_or("Failed to find table ID")?;

    app.session
        .edit(|doc, _| {
            let swatches = if !active_theme.is_none() {
                style::TableThemeSwatches {
                    hf: ensure_swatch(doc, &active_theme.header_footer),
                    rn: ensure_swatch(doc, &active_theme.row_number),
                    header_text: active_theme.header_text_color.as_deref().map(|col| ensure_swatch(doc, col)),
                    odd: active_theme.data_odd_fill.as_deref().map(|col| ensure_swatch(doc, col)),
                    even: active_theme.data_even_fill.as_deref().map(|col| ensure_swatch(doc, col)),
                }
            } else {
                style::TableThemeSwatches { hf: String::new(), rn: String::new(), header_text: None, odd: None, even: None }
            };

            if (st.card2_style == 3 || st.card2_style == 4) && !doc.styles.table.iter().any(|s| s.name == "Horizontal Rules") {
                let ts = designcraft_doc::TableStyle {
                    name: "Horizontal Rules".to_string(),
                    border: Some(designcraft_doc::CellStroke::none()),
                    ..designcraft_doc::TableStyle::default()
                };
                doc.styles_mut().table.push(ts);
            }

            let story = doc
                .story_mut(designcraft_doc::StoryId(story_id))
                .ok_or_else(|| designcraft_engine::EngineError::Other("Story not found".to_string()))?;
            let table = story.table_mut(table_id).ok_or_else(|| designcraft_engine::EngineError::Other("Table not found".to_string()))?;

            if has_merged_headers {
                style::apply_table_header_merges(table, num_header_rows, cols_count, &col_levels);
            }

            let nr = table.nrows();
            let nc = table.ncols();
            let header_rows = if has_merged_headers {
                num_header_rows
            } else if st.card2_first_row_header {
                1
            } else {
                0
            };

            let mut data_start = if header_rows > 0 { header_rows + usize::from(st.card2_col_numbers) } else { usize::from(st.card2_col_numbers) };

            // Also check if row at data_start is an explicit row of column numbers e.g. (1), (2)...
            if data_start < nr && !st.card2_col_numbers && nc > 0 {
                let is_explicit_col_num = (0..nc).all(|c| {
                    table
                        .cell(data_start, c)
                        .map(|cell| {
                            let t = cell.text.text.trim();
                            t == format!("({})", c + 1) || t == format!("{}", c + 1)
                        })
                        .unwrap_or(false)
                });
                if is_explicit_col_num {
                    data_start += 1;
                }
            }

            style::apply_table_alignment_and_typography(table, data_start, st, is_brs, &active_theme);

            if st.card2_style == 3 || st.card2_style == 4 {
                style::apply_table_horizontal_rules(
                    table,
                    &style::HorizontalRuleSpec {
                        card2_style: st.card2_style,
                        card2_col_numbers: st.card2_col_numbers,
                        card2_row_conditions: st.card2_row_conditions,
                        header_rows,
                        has_merged_headers,
                        num_header_rows,
                        col_levels: &col_levels,
                        footer_enabled,
                    },
                );
            }

            if footer_enabled
                && table.nrows() > header_rows_count + 1
                && let Some(r) = table.rows.last_mut()
            {
                r.kind = designcraft_doc::RowKind::Footer;
            }

            if !active_theme.is_none() {
                style::apply_table_theme_fills(table, header_rows, data_start, footer_enabled, &swatches);
            }

            Ok(())
        })
        .map_err(|e| e.to_string())?;

    let mut actual_fn_target = fn_target;
    let mut below_table_y: Option<f64> = None;
    let created_spread = created_frame_info.as_ref().map(|(_, si, ..)| *si);
    if let Some((fid, spread_idx, x0, x1, y0, max_h, margin_y1)) = created_frame_info {
        let fit_h = {
            let active = app.session.active().ok_or("No active document")?;
            let cs = designcraft_compose::compose_story(&active.doc, designcraft_doc::StoryId(story_id), &Default::default());
            let measured_h = cs.frames.first().and_then(|f| f.tables.first().map(|t| t.rect.height()).or(Some(f.content_height)));

            if let Some(th) = measured_h { (th + 4.0).min(max_h).max(40.0) } else { (total_rows as f64 * 32.0 + 40.0).min(max_h).max(60.0) }
        };

        let _ = app.session.edit(|doc, _| {
            if let Some(it) = doc.item_mut(fid) {
                it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(x0, y0, x1, y0 + fit_h));
            }
            Ok(serde_json::Value::Null)
        });

        if footnote_text.is_some() || !table_notes.is_empty() {
            let fn_y0 = y0 + fit_h + 8.0;
            let fn_y1 = (fn_y0 + 24.0).min(margin_y1);
            actual_fn_target = Some((spread_idx, [x0, fn_y0, x1, fn_y1]));
        } else {
            below_table_y = Some(y0 + fit_h + 6.0);
        }
    }

    if let Some(y) = style::emit_table_notes_or_footnote(app, st, &table_notes, footnote_text.as_deref(), actual_fn_target) {
        below_table_y = Some(y);
    }

    // A template page keeps its `#slot:text:source` frame at a fixed low y; slide it
    // below the inserted table (and any notes) so the table never runs over it.
    if let (Some(src_y), Some(spread_idx)) = (below_table_y, created_spread) {
        let src_id = app
            .session
            .active()
            .and_then(|a| a.doc.spreads.get(spread_idx).and_then(|sp| sp.items.iter().find(|it| it.label == "#slot:text:source").map(|it| it.id)));
        if let Some(src_id) = src_id {
            let _ = app.session.edit(|doc, _| {
                if let Some(it) = doc.item_mut(src_id)
                    && let Some(pb) = it.path.bounds()
                {
                    it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(pb.x0, src_y, pb.x1, src_y + pb.height()));
                }
                Ok(serde_json::Value::Null)
            });
        }
    }

    let target_msg = match target_page_info {
        Some(pi) => {
            let label = app.session.page_label(pi);
            format!(" on Page {label}")
        }
        None => String::new(),
    };

    let fn_msg = if !table_notes.is_empty() {
        " + notes"
    } else if footnote_text.is_some() {
        " + footnote"
    } else {
        ""
    };
    let fid = created_frame_info
        .map(|(fid, ..)| fid)
        .or_else(|| app.session.active().and_then(|a| a.doc.story(designcraft_doc::StoryId(story_id)).and_then(|s| s.frames.first().copied())))
        .ok_or("No frame created for table")?;

    Ok(TableInsertOutput {
        message: format!("Inserted table{target_msg} ({total_rows} rows × {cols_count} cols){fn_msg}"),
        story_id: designcraft_doc::StoryId(story_id),
        frame_id: fid,
        page_idx: target_page_info.unwrap_or(cur_page),
    })
}

/// Thread any table story that oversets its frame onto freshly inserted continuation pages
/// immediately following `cur_page_idx`. The caller's `cur_page_idx` is advanced so subsequent
/// content is placed after the table continuation, never colliding with other items or jumping
/// to the end of the document.
pub(crate) fn thread_overset_table(
    app: &mut DesignApp,
    cur_page_idx: &mut usize,
    sid: designcraft_doc::StoryId,
    first_fid: designcraft_doc::ItemId,
    doc_margins: designcraft_doc::Margins,
) -> usize {
    let mut added_pages = 0usize;
    let mut last_fid = first_fid.0;

    for _ in 0..50 {
        if !story_is_overset(app, sid) {
            break;
        }

        // 1. Insert 1 page immediately AFTER cur_page_idx
        let insert_res = app.run("layout.pages.insert", json!({"after": *cur_page_idx, "count": 1}));
        if insert_res.is_err() {
            break;
        }
        *cur_page_idx += 1;
        added_pages += 1;

        // 2. Set margins of the newly inserted page to doc_margins
        let new_page_idx = *cur_page_idx;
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

        // 3. Get margin rectangle and spread index of the new page
        let (margin_rect, spread_idx) = {
            let active = app.session.active();
            if let Some(active) = active
                && let Some((si, pi)) = active.doc.page_loc(new_page_idx)
                && let Some(spread) = active.doc.spreads.get(si)
                && let Some(page) = spread.pages.get(pi)
            {
                (page.margin_rect(), si)
            } else {
                break;
            }
        };

        // 4. Thread from last_fid to a new frame on the new page
        let thread_res = app.run(
            "text.thread",
            json!({
                "from": last_fid,
                "spread": spread_idx,
                "rect": [margin_rect.x0, margin_rect.y0, margin_rect.x1, margin_rect.y1],
                "autoflow": false,
            }),
        );

        match thread_res {
            Ok(val) => {
                if let Some(to_fid) = val.get("to").and_then(Value::as_u64) {
                    last_fid = to_fid;
                } else {
                    break;
                }
            }
            Err(_) => break,
        }
    }

    if added_pages > 0 {
        // Fit the final continuation frame to its content height
        let _ = app.run("object.fit", json!({"mode": "fitFrameToContent", "axis": "height", "ids": [last_fid]}));
    }

    added_pages
}

pub(crate) fn to_proper_case(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut chars = trimmed.chars();
    let first = match chars.next() {
        Some(c) => c.to_uppercase().to_string(),
        None => return String::new(),
    };
    let rest: String = chars.map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
    format!("{first}{rest}")
}

pub(crate) fn is_plausible_type(txt: &str) -> bool {
    let trimmed = txt.trim();
    let lower = trimmed.to_lowercase();
    // Exclude footnotes, sources, notes, captions
    if lower.starts_with("source")
        || lower.starts_with("sumber")
        || lower.starts_with("note")
        || lower.starts_with("catatan")
        || lower.starts_with("ket")
        || lower.contains(':')
    {
        return false;
    }
    // Publication kickers/types are short (e.g. "Tabel", "Grafik", "Bab", "Section")
    // Never more than 2 words or 20 characters
    if trimmed.len() > 20 || trimmed.split_whitespace().count() > 2 {
        return false;
    }
    true
}

pub(crate) fn is_plausible_number(txt: &str) -> bool {
    let trimmed = txt.trim();
    if !trimmed.chars().any(|c| c.is_ascii_digit()) {
        return false;
    }
    if trimmed.len() > 12 || trimmed.split_whitespace().count() > 1 {
        return false;
    }
    trimmed.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-' || c == '(' || c == ')')
}

pub(crate) fn find_type_and_number_on_page(doc: &designcraft_doc::Document, page_str: &str, title: &str) -> Option<(String, String)> {
    let mut target_abs = None;
    for abs in 0..doc.page_count() {
        if doc.page_name(abs) == page_str {
            target_abs = Some(abs);
            break;
        }
    }
    let abs = target_abs?;
    let (si, pi) = doc.page_loc(abs)?;
    let spread = doc.spreads.get(si)?;

    let mut type_candidate = None;
    let mut num_candidate = None;

    for item in &spread.items {
        if spread.page_at_x(item.bounds().center().x) != Some(pi) {
            continue;
        }
        let Some(tf) = item.text_frame() else { continue };
        let Some(st) = doc.story(tf.story) else { continue };

        for line in st.text.split(['\n', designcraft_doc::story::FORCED_LINE_BREAK]) {
            let txt = line.trim();
            if txt.is_empty() || txt == title {
                continue;
            }

            if is_plausible_number(txt) {
                if num_candidate.is_none() {
                    num_candidate = Some(txt.to_string());
                }
            } else if is_plausible_type(txt) {
                if type_candidate.is_none() {
                    type_candidate = Some(to_proper_case(txt));
                }
            } else {
                for prefix in &["Grafik", "Chart", "Tabel", "Table"] {
                    if let Some(rest) = txt.strip_prefix(prefix) {
                        let candidate = rest.split_whitespace().next().unwrap_or("");
                        if is_plausible_number(candidate) {
                            if type_candidate.is_none() {
                                type_candidate = Some(to_proper_case(prefix));
                            }
                            if num_candidate.is_none() {
                                num_candidate = Some(candidate.to_string());
                            }
                        }
                    } else if let Some(rest) = txt.to_lowercase().strip_prefix(&prefix.to_lowercase()) {
                        let candidate = rest.split_whitespace().next().unwrap_or("");
                        if is_plausible_number(candidate) {
                            if type_candidate.is_none() {
                                type_candidate = Some(to_proper_case(prefix));
                            }
                            if num_candidate.is_none() {
                                num_candidate = Some(candidate.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    match (type_candidate, num_candidate) {
        (Some(t), Some(n)) => Some((t, n)),
        (Some(t), None) => Some((t, String::new())),
        (None, Some(n)) => Some((String::new(), n)),
        (None, None) => None,
    }
}

/// Check if an entry line contains only a kicker type word and/or a number (e.g. "Grafik 02.01", "Tabel 01.01", "02.01")
/// with no actual descriptive title words.
pub(crate) fn is_type_and_number_only(t: &str) -> bool {
    let words: Vec<&str> = t.split_whitespace().collect();
    if words.is_empty() || words.len() > 2 {
        return false;
    }
    if words.len() == 1 {
        let w = words[0].trim_end_matches('.');
        w.chars().any(|c| c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-')
    } else {
        let w0_lower = words[0].to_lowercase();
        let is_type = ["grafik", "chart", "tabel", "table", "bab", "section"].contains(&w0_lower.as_str());
        let w1 = words[1].trim_end_matches('.');
        let is_num = w1.chars().any(|c| c.is_ascii_digit()) && w1.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-');
        is_type && is_num
    }
}
/// Detect row indices (0-based relative to matrix) matching the summary/break keyword condition.
pub fn detect_condition_rows(matrix: &[Vec<String>], first_row_header: bool) -> Vec<usize> {
    let start_idx = if first_row_header { 1 } else { 0 };
    let mut matching = Vec::new();
    for (i, row) in matrix.iter().enumerate().skip(start_idx) {
        let col0 = row.first().map(String::as_str).unwrap_or("");
        let col1 = row.get(1).map(String::as_str).unwrap_or("");
        if matches_pubgen_row_condition(col0) || (is_index_or_empty(col0) && matches_pubgen_row_condition(col1)) {
            matching.push(i);
        }
    }
    matching
}

/// Estimate raw advance width of a string in points (based on standard 12pt proportional font).
pub(crate) fn estimate_text_advance(text: &str) -> f64 {
    let mut w: f64 = 0.0;
    for c in text.chars() {
        w += match c {
            ' ' => 5.0,
            '.' | ',' | ':' | ';' | '!' | '\'' | '|' | '/' | '\\' => 3.2,
            'i' | 'l' | 'j' => 4.0,
            'I' | 'J' => 4.8,
            'f' | 't' | 'r' => 4.8,
            '-' | '–' | '—' => 5.5,
            '0'..='9' => 7.5,
            'a'..='z' => match c {
                'm' | 'w' => 10.0,
                _ => 6.8,
            },
            'A'..='Z' => match c {
                'M' | 'W' => 12.0,
                'C' | 'D' | 'G' | 'H' | 'K' | 'N' | 'O' | 'Q' | 'U' | 'V' | 'X' | 'Y' => 9.0,
                'E' | 'F' | 'L' | 'P' | 'S' | 'T' | 'Z' => 7.5,
                _ => 8.2,
            },
            _ => 7.5,
        };
    }
    w
}

/// Estimate single-line text advance width in points (based on standard 12pt proportional font).
pub(crate) fn estimate_text_width(text: &str, is_uppercase_kicker: bool) -> f64 {
    let w = estimate_text_advance(text);
    // Headroom buffer so Knuth-Plass / greedy line breaker never breaks single-line text
    let buffer = if is_uppercase_kicker { 12.0 } else { 8.0 };
    (w + buffer).max(20.0)
}
