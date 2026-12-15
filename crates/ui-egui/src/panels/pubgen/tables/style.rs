//! Table matrix preparation, cell merging, typography/alignment, horizontal rules,
//! color theme fills, and table note/footnote emission helpers.

use super::super::{
    DesignApp, PubgenState, TABLE_COLOR_THEMES, TableColorTheme, Value, ai, excel, is_index_or_empty, is_numeric_or_dash, json,
    matches_pubgen_row_condition, parse_table_color_theme,
};
use super::table_cell_text;

pub(super) struct PreparedTableInput {
    pub active_theme: TableColorTheme,
    pub table_notes: Vec<excel::TableNoteItem>,
    pub footnote_text: Option<String>,
    pub rows_count: usize,
    pub cols_count: usize,
    pub col_levels: Vec<Vec<String>>,
    pub num_header_rows: usize,
    pub has_merged_headers: bool,
    pub total_rows: usize,
    pub table_text: String,
}

fn push_tab_row(table_text: &mut String, cells: &[String]) {
    if !table_text.is_empty() {
        table_text.push('\n');
    }
    for (c_idx, cell) in cells.iter().enumerate() {
        if c_idx > 0 {
            table_text.push('\t');
        }
        table_text.push_str(&table_cell_text(cell));
    }
}

fn push_col_numbers_row(table_text: &mut String, cols_count: usize) {
    if !table_text.is_empty() {
        table_text.push('\n');
    }
    for c_idx in 0..cols_count {
        if c_idx > 0 {
            table_text.push('\t');
        }
        table_text.push_str(&format!("({})", c_idx + 1));
    }
}

pub(super) fn prepare_table_input(source_matrix: &[Vec<String>], st: &PubgenState) -> PreparedTableInput {
    let mut detected_theme = None;
    let mut matrix = source_matrix.to_vec();
    matrix.retain(|row| {
        let first = row.first().map(|s| s.trim()).unwrap_or("");
        let first_lower = first.to_lowercase();
        let is_theme_key = excel::THEME_KEYS.iter().any(|k| first_lower.starts_with(k));
        if is_theme_key {
            let val = if let Some(pos) = first.find(':') {
                first[pos + 1..].trim().to_string()
            } else {
                row.get(1).map(|s| s.trim().to_string()).unwrap_or_default()
            };
            if !val.is_empty() {
                detected_theme = parse_table_color_theme(&val);
            }
            return false;
        }
        true
    });

    let active_theme = st.card2_theme_override.as_deref().and_then(parse_table_color_theme).or(detected_theme).unwrap_or_else(|| {
        TABLE_COLOR_THEMES
            .get(st.card2_color_theme)
            .map(|(_, hf, rn)| TableColorTheme::new(*hf, *rn))
            .unwrap_or_else(|| TableColorTheme::new("#FFCB56", "#FFE9A9"))
    });

    let mut table_notes: Vec<excel::TableNoteItem> = Vec::new();
    matrix.retain(|row| {
        if let Some(item) = excel::parse_table_note_row(row) {
            table_notes.push(item);
            false
        } else if !table_notes.is_empty() && excel::is_table_note_continuation_row(row) {
            if let Some(last_note) = table_notes.last_mut() {
                let non_empty: Vec<&str> = row.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
                if !non_empty.is_empty() {
                    last_note.content.push('\n');
                    last_note.content.push_str(&non_empty.join(" "));
                }
            }
            false
        } else {
            true
        }
    });

    let mut footnotes = Vec::new();
    let cols_count = matrix.iter().map(Vec::len).max().unwrap_or(0);
    if cols_count > 1 {
        while matrix.len() > 1 {
            let Some(last) = matrix.last() else { break };
            let first = last.first().map(|s| s.trim()).unwrap_or("");
            let rest_empty = last.iter().skip(1).all(|c| c.trim().is_empty());
            if !first.is_empty() && rest_empty {
                footnotes.insert(0, first.to_string());
                matrix.pop();
            } else {
                break;
            }
        }
    }
    let footnote_text = (!footnotes.is_empty()).then(|| footnotes.join("\n"));

    let rows_count = matrix.len();
    let col_levels: Vec<Vec<String>> = if st.card2_first_row_header {
        matrix
            .first()
            .map(|row| {
                (0..cols_count)
                    .map(|c| {
                        let val = row.get(c).map(|s| s.trim()).unwrap_or("");
                        if val.contains("--") { val.splitn(3, "--").map(|s| s.trim().to_string()).collect() } else { vec![val.to_string()] }
                    })
                    .collect()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let merge_count = col_levels.iter().filter(|lvls| lvls.len() > 1).count();
    let num_header_rows = col_levels.iter().map(Vec::len).max().unwrap_or(1).clamp(1, 3);
    let has_merged_headers = st.card2_first_row_header && merge_count > 1 && num_header_rows > 1;
    let total_rows = if has_merged_headers {
        num_header_rows + rows_count.saturating_sub(1) + usize::from(st.card2_col_numbers)
    } else {
        rows_count + usize::from(st.card2_col_numbers)
    };

    let mut table_text = String::new();
    if has_merged_headers {
        let mut header_grid = vec![vec![String::new(); cols_count]; num_header_rows];
        for c in 0..cols_count {
            let lvls = col_levels.get(c).map(Vec::as_slice).unwrap_or(&[]);
            let k = lvls.len();
            for (r, header_row) in header_grid.iter_mut().enumerate().take(num_header_rows) {
                if r < k.saturating_sub(1) {
                    let is_start = c == 0 || (0..=r).any(|l| col_levels.get(c.saturating_sub(1)).and_then(|prev| prev.get(l)) != lvls.get(l));
                    if is_start && let Some(txt) = lvls.get(r) {
                        header_row[c] = txt.trim().to_string();
                    }
                } else if r == k.saturating_sub(1)
                    && let Some(txt) = lvls.get(r)
                {
                    header_row[c] = txt.trim().to_string();
                }
            }
        }
        for row in &header_grid {
            push_tab_row(&mut table_text, row);
        }
        if st.card2_col_numbers {
            push_col_numbers_row(&mut table_text, cols_count);
        }
        for row in matrix.iter().skip(1) {
            push_tab_row(&mut table_text, row);
        }
    } else {
        if st.card2_col_numbers && !st.card2_first_row_header {
            push_col_numbers_row(&mut table_text, cols_count);
        }
        for (r_idx, row) in matrix.iter().enumerate() {
            push_tab_row(&mut table_text, row);
            if st.card2_col_numbers && st.card2_first_row_header && r_idx == 0 {
                push_col_numbers_row(&mut table_text, cols_count);
            }
        }
    }

    PreparedTableInput {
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
    }
}

pub(super) fn apply_table_header_merges(table: &mut designcraft_doc::Table, num_header_rows: usize, cols_count: usize, col_levels: &[Vec<String>]) {
    for (c, lvls) in col_levels.iter().enumerate() {
        let k = lvls.len();
        if k < num_header_rows {
            let _ = table.merge(designcraft_doc::CellRange { r0: k.saturating_sub(1), c0: c, r1: num_header_rows - 1, c1: c });
        }
    }
    for r in 0..num_header_rows.saturating_sub(1) {
        let mut c = 0;
        while c < cols_count {
            if col_levels.get(c).is_some_and(|lvls| lvls.len() > r + 1) {
                let start = c;
                let prefix = &col_levels[c][0..=r];
                while c + 1 < cols_count && col_levels.get(c + 1).is_some_and(|lvls| lvls.len() > r + 1) && &col_levels[c + 1][0..=r] == prefix {
                    c += 1;
                }
                if c > start {
                    let _ = table.merge(designcraft_doc::CellRange { r0: r, c0: start, r1: r, c1: c });
                }
            }
            c += 1;
        }
    }
}

pub(super) fn apply_table_alignment_and_typography(
    table: &mut designcraft_doc::Table,
    data_start: usize,
    st: &PubgenState,
    is_brs: bool,
    active_theme: &TableColorTheme,
) {
    let nr = table.nrows();
    let nc = table.ncols();

    for r in 0..data_start.min(nr) {
        for col_idx in 0..nc {
            if let Some(cell) = table.cell_mut(r, col_idx) {
                cell.vj = designcraft_doc::VerticalJustification::Center;
                for p in &mut cell.text.paras {
                    p.para.align = Some(designcraft_doc::Align::Center);
                }
                cell.text.rev += 1;
            }
        }
    }

    for c in 1..nc {
        let mut total_non_empty = 0usize;
        let mut numeric_or_dash_count = 0usize;
        for r in data_start..nr {
            if let Some(cell) = table.cell(r, c) {
                let txt = cell.text.text.trim();
                if !txt.is_empty() {
                    total_non_empty += 1;
                    if is_numeric_or_dash(txt) {
                        numeric_or_dash_count += 1;
                    }
                }
            }
        }
        if total_non_empty > 0 && numeric_or_dash_count * 2 >= total_non_empty {
            for r in data_start..nr {
                if let Some(cell) = table.cell_mut(r, c) {
                    cell.vj = designcraft_doc::VerticalJustification::Center;
                    for p in &mut cell.text.paras {
                        p.para.align = Some(designcraft_doc::Align::Center);
                    }
                    cell.text.rev += 1;
                }
            }
        }
    }

    let fam = st.body_font();
    let base_font_size = 9.0;
    let profile_table_size =
        super::super::addons::addon_extensions_for_profile(&st.active_profile().id).and_then(|e| e.paragraph_layout).and_then(|p| p.table_font_size_pt);
    let table_font_size = if let Some(delta) = active_theme.font_size_delta {
        (base_font_size + delta as f64).max(6.0)
    } else if let Some(sz) = profile_table_size {
        sz
    } else if is_brs {
        8.0
    } else {
        base_font_size
    };

    for r in 0..nr {
        for c in 0..nc {
            if let Some(cell) = table.cell_mut(r, c) {
                let text = cell.text.text.clone();
                let en_start = if let Some(pos) = text.find(" / ") {
                    Some(pos + " / ".len())
                } else {
                    text.find(designcraft_doc::FORCED_LINE_BREAK).or_else(|| text.find('\n')).map(|pos| {
                        pos + if text[pos..].starts_with(designcraft_doc::FORCED_LINE_BREAK) {
                            designcraft_doc::FORCED_LINE_BREAK.len_utf8()
                        } else {
                            1
                        }
                    })
                };
                if let Some(en_byte_start) = en_start
                    && en_byte_start < text.len()
                {
                    cell.text.format_chars(en_byte_start..text.len(), |f| {
                        let is_bold = f.over.font_style.as_deref().is_some_and(|s| s.to_lowercase().contains("bold"));
                        f.over.font_style = Some(if is_bold { "Bold Italic".to_string() } else { "Italic".to_string() });
                    });
                }
                let len = cell.text.text.len();
                cell.text.format_chars(0..len, |f| {
                    f.over.font_family = Some(fam.clone());
                    f.over.size = Some(table_font_size);
                });
            }
        }
    }
}

fn set_row_stroke(table: &mut designcraft_doc::Table, row: usize, edge: usize, stroke: &designcraft_doc::CellStroke) {
    let nc = table.ncols();
    for c in 0..nc {
        if let Some(cell) = table.cell_mut(row, c) {
            cell.strokes[edge] = stroke.clone();
        }
    }
}

pub(super) struct HorizontalRuleSpec<'a> {
    pub card2_style: usize,
    pub card2_col_numbers: bool,
    pub card2_row_conditions: bool,
    pub header_rows: usize,
    pub has_merged_headers: bool,
    pub num_header_rows: usize,
    pub col_levels: &'a [Vec<String>],
    pub footer_enabled: bool,
}

pub(super) fn apply_table_horizontal_rules(table: &mut designcraft_doc::Table, spec: &HorizontalRuleSpec<'_>) {
    table.style = if spec.card2_style == 4 { "BRS6".to_string() } else { "Horizontal Rules".to_string() };
    table.options.border = designcraft_doc::CellStroke::none();
    table.options.borders = Default::default();
    table.options.row_strokes = None;
    table.options.column_strokes = None;
    table.options.alt_rows = None;
    table.options.alt_cols = None;

    for cell in &mut table.cells {
        cell.strokes = std::array::from_fn(|_| designcraft_doc::CellStroke::none());
        cell.border_overrides = [true; 4];
        cell.stroke_defined = [true; 4];
        cell.stroke_priorities = [0; 4];
    }

    let nr = table.nrows();
    let nc = table.ncols();
    if nr == 0 || nc == 0 {
        return;
    }

    let rule_thick = designcraft_doc::CellStroke {
        weight: 1.0,
        color: designcraft_color::swatch::BLACK.into(),
        tint: 1.0,
        kind: designcraft_doc::StrokeType::Solid,
        ..Default::default()
    };
    let rule_thin = designcraft_doc::CellStroke {
        weight: 0.5,
        color: designcraft_color::swatch::BLACK.into(),
        tint: 1.0,
        kind: designcraft_doc::StrokeType::Solid,
        ..Default::default()
    };

    set_row_stroke(table, 0, 0, &rule_thick);
    if spec.header_rows > 0 {
        if spec.has_merged_headers {
            for r in 0..spec.num_header_rows.saturating_sub(1) {
                for (c, lvls) in spec.col_levels.iter().enumerate() {
                    if lvls.len() > r + 1 {
                        if let Some(cell) = table.cell_mut(r, c) {
                            cell.strokes[2] = rule_thin.clone();
                        }
                        if let Some(cell) = table.cell_mut(r + 1, c) {
                            cell.strokes[0] = rule_thin.clone();
                        }
                    }
                }
            }
        }
        set_row_stroke(table, spec.header_rows - 1, 2, &rule_thin);
        if nr > spec.header_rows {
            set_row_stroke(table, spec.header_rows, 0, &rule_thin);
        }
        if spec.card2_col_numbers && nr > spec.header_rows {
            set_row_stroke(table, spec.header_rows, 2, &rule_thin);
            if nr > spec.header_rows + 1 {
                set_row_stroke(table, spec.header_rows + 1, 0, &rule_thin);
            }
        }
    } else if spec.card2_col_numbers {
        set_row_stroke(table, 0, 2, &rule_thin);
        if nr > 1 {
            set_row_stroke(table, 1, 0, &rule_thin);
        }
    }

    if spec.footer_enabled && nr > spec.header_rows + 1 {
        let footer_row = nr.saturating_sub(1);
        set_row_stroke(table, footer_row, 0, &rule_thin);
        if footer_row > 0 {
            set_row_stroke(table, footer_row - 1, 2, &rule_thin);
        }
    }

    if spec.card2_row_conditions {
        let data_start =
            if spec.header_rows > 0 { spec.header_rows + usize::from(spec.card2_col_numbers) } else { usize::from(spec.card2_col_numbers) };
        for r in data_start..nr {
            let col0 = table.cell(r, 0).map(|c| c.text.text.as_str()).unwrap_or("");
            let col1 = table.cell(r, 1).map(|c| c.text.text.as_str()).unwrap_or("");
            if matches_pubgen_row_condition(col0) || (is_index_or_empty(col0) && matches_pubgen_row_condition(col1)) {
                set_row_stroke(table, r, 0, &rule_thin);
                if r > 0 {
                    set_row_stroke(table, r - 1, 2, &rule_thin);
                }
                if r + 1 < nr {
                    set_row_stroke(table, r, 2, &rule_thin);
                    set_row_stroke(table, r + 1, 0, &rule_thin);
                } else {
                    set_row_stroke(table, r, 2, &rule_thick);
                }
            }
        }
    }

    set_row_stroke(table, nr.saturating_sub(1), 2, &rule_thick);
}

pub(super) struct TableThemeSwatches {
    pub hf: String,
    pub rn: String,
    pub header_text: Option<String>,
    pub odd: Option<String>,
    pub even: Option<String>,
}

pub(super) fn apply_table_theme_fills(
    table: &mut designcraft_doc::Table,
    header_rows: usize,
    data_start: usize,
    footer_enabled: bool,
    swatches: &TableThemeSwatches,
) {
    let nr = table.nrows();
    let nc = table.ncols();
    if !swatches.hf.is_empty() && header_rows > 0 {
        for r in 0..header_rows.min(nr) {
            for c in 0..nc {
                if let Some(cell) = table.cell_mut(r, c) {
                    cell.fill = swatches.hf.clone();
                    cell.fill_tint = 1.0;
                    if let Some(ref text_sw) = swatches.header_text {
                        let len = cell.text.text.len();
                        cell.text.format_chars(0..len, |f| {
                            f.over.fill = Some(text_sw.clone());
                        });
                    }
                }
            }
        }
    }
    if !swatches.rn.is_empty() && data_start > header_rows {
        for r in header_rows..data_start.min(nr) {
            for c in 0..nc {
                if let Some(cell) = table.cell_mut(r, c) {
                    cell.fill = swatches.rn.clone();
                    cell.fill_tint = 1.0;
                }
            }
        }
    }
    if let (Some(odd_sw), Some(even_sw)) = (&swatches.odd, &swatches.even) {
        for r in data_start..nr {
            if footer_enabled && r == nr - 1 {
                continue;
            }
            let swatch = if (r - data_start).is_multiple_of(2) { odd_sw } else { even_sw };
            for c in 0..nc {
                if let Some(cell) = table.cell_mut(r, c) {
                    cell.fill = swatch.clone();
                    cell.fill_tint = 1.0;
                }
            }
        }
    }
    if !swatches.hf.is_empty() && footer_enabled && nr > data_start + 1 {
        let footer_row = nr - 1;
        for c in 0..nc {
            if let Some(cell) = table.cell_mut(footer_row, c) {
                cell.fill = swatches.hf.clone();
                cell.fill_tint = 1.0;
            }
        }
    }
}

pub(super) fn emit_table_notes_or_footnote(
    app: &mut DesignApp,
    st: &PubgenState,
    table_notes: &[excel::TableNoteItem],
    footnote_text: Option<&str>,
    actual_fn_target: Option<(usize, [f64; 4])>,
) -> Option<f64> {
    if !table_notes.is_empty()
        && let Some((target_spread, fn_rect)) = actual_fn_target
    {
        let max_label_len = table_notes.iter().map(|n| n.label.chars().count()).max().unwrap_or(6);
        let colon_pos = if max_label_len > 7 { 58.0 } else { 46.0 };
        let text_pos = colon_pos + 8.0;

        let mut note_lines: Vec<(String, bool)> = Vec::new();
        let mut push_note = |label: &str, colon: &str, content: &str, is_italic: bool| {
            let sub_lines: Vec<&str> = content.lines().map(str::trim).filter(|s| !s.is_empty()).collect();
            if sub_lines.is_empty() {
                note_lines.push((format!("{label}\t{colon}"), is_italic));
            } else {
                for (li, sl) in sub_lines.iter().enumerate() {
                    let line = if li == 0 { format!("{label}\t{colon}\t{sl}") } else { format!("\t\t{sl}") };
                    note_lines.push((line, is_italic));
                }
            }
        };
        for item in table_notes {
            push_note(&item.label, &item.colon, &item.content, item.is_italic);
            if st.bilingual_output {
                let (label_en, colon_en, content_en) =
                    ai::translate_note_item(&item.label, &item.colon, &item.content, &st.translations, &st.glossary);
                push_note(&label_en, &colon_en, &content_en, true);
            }
        }

        let note_text = note_lines.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>().join("\n");
        if let Ok(res) = app.run(
            "frame.create",
            json!({
                "spread": target_spread,
                "rect": [fn_rect[0], fn_rect[1], fn_rect[2], fn_rect[1] + 60.0],
                "content": "text",
                "text": note_text,
                "caret": false
            }),
        ) {
            let fn_story_id = res.get("story").and_then(Value::as_u64);
            let fn_item_id = res.get("id").and_then(Value::as_u64).map(designcraft_doc::ItemId);
            if let Some(fn_sid) = fn_story_id {
                let tab_stop_colon = designcraft_doc::TabStop {
                    position: colon_pos,
                    align: designcraft_doc::TabAlign::Left,
                    leader: String::new(),
                    align_on: String::new(),
                };
                let tab_stop_text = designcraft_doc::TabStop {
                    position: text_pos,
                    align: designcraft_doc::TabAlign::Left,
                    leader: String::new(),
                    align_on: String::new(),
                };
                let _ = app.session.edit(|doc, _| {
                    if let Some(story) = doc.story_mut(designcraft_doc::StoryId(fn_sid)) {
                        for p in &mut story.paras {
                            p.para.left_indent = Some(text_pos);
                            p.para.first_line_indent = Some(-text_pos);
                            p.para.tabs = Some(vec![tab_stop_colon.clone(), tab_stop_text.clone()]);
                            p.para.space_after = Some(2.0);
                        }
                        story.format_chars(0..story.text.len(), |f| f.over.size = Some(8.0));
                        let ranges = story.para_ranges();
                        for (idx, (_, is_italic)) in note_lines.iter().enumerate() {
                            if let Some(r) = ranges.get(idx) {
                                let end = if idx + 1 < ranges.len() { ranges[idx + 1].start } else { r.end };
                                if r.start < end {
                                    story.format_chars(r.start..end, |f| {
                                        f.over.size = Some(8.0);
                                        f.over.font_style = Some(if *is_italic { "Italic".to_string() } else { "Regular".to_string() });
                                    });
                                }
                            }
                        }
                        story.rev += 1;
                    }
                    Ok(serde_json::Value::Null)
                });
                let fit_note_h = if let Some(active) = app.session.active() {
                    let cs = designcraft_compose::compose_story(&active.doc, designcraft_doc::StoryId(fn_sid), &Default::default());
                    (cs.frames.first().map(|f| f.content_height).unwrap_or(24.0) + 4.0).max(18.0)
                } else {
                    (note_lines.len() as f64 * 16.0 + 8.0).max(20.0)
                };
                if let Some(fid) = fn_item_id {
                    let _ = app.session.edit(|doc, _| {
                        if let Some(it) = doc.item_mut(fid) {
                            it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(
                                fn_rect[0],
                                fn_rect[1],
                                fn_rect[2],
                                fn_rect[1] + fit_note_h,
                            ));
                        }
                        Ok(serde_json::Value::Null)
                    });
                }
                return Some(fn_rect[1] + fit_note_h + 6.0);
            }
        }
    } else if let (Some(fn_str), Some((target_spread, fn_rect))) = (footnote_text, actual_fn_target) {
        if let Ok(res) = app.run("frame.create", json!({"spread": target_spread, "rect": fn_rect, "content": "text", "text": fn_str, "caret": false}))
            && let Some(fn_sid) = res.get("story").and_then(Value::as_u64)
        {
            let _ = app.session.edit(|doc, _| {
                if let Some(story) = doc.story_mut(designcraft_doc::StoryId(fn_sid)) {
                    story.format_chars(0..story.text.len(), |f| f.over.size = Some(8.0));
                    story.rev += 1;
                }
                Ok(serde_json::Value::Null)
            });
        }
        return Some(fn_rect[3] + 6.0);
    }
    None
}
