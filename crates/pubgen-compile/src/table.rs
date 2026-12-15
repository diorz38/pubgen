//! Table preparation, multi-level header merging, BPS styling, and note emission for `pubgen-compile`.

use crate::executor::Fault;
use crate::host::CompileHost;
use designcraft_doc::{Align, CellStroke, StoryId, StrokeType, Table};
use pubgen_core::charts::emitter::ensure_swatch;
use pubgen_core::excel::matches_table_note_keyword;
use pubgen_core::{Language, PublicationCard, TableData};
use serde_json::{Value, json};

struct TableNoteItem {
    label: String,
    colon: String,
    content: String,
}

fn parse_table_note_row(row: &[String]) -> Option<TableNoteItem> {
    let first = row.first().map(String::as_str).map(str::trim).unwrap_or("");
    if first.is_empty() || !matches_table_note_keyword(first) {
        return None;
    }
    let (label, rest_in_first) = if let Some((l, r)) = first.split_once(':') {
        (l.trim().to_string(), r.trim().to_string())
    } else {
        (first.to_string(), String::new())
    };
    let mut parts: Vec<String> = Vec::new();
    if !rest_in_first.is_empty() {
        parts.push(rest_in_first);
    }
    for cell in row.iter().skip(1) {
        let t = cell.trim();
        if !t.is_empty() && t != ":" {
            parts.push(t.trim_start_matches(':').trim().to_string());
        }
    }
    Some(TableNoteItem { label, colon: ":".to_string(), content: parts.join(" ") })
}

struct PreparedTable {
    grid: Vec<Vec<String>>,
    columns: usize,
    header_rows: usize,
    merges: Vec<(usize, usize, usize, usize)>,
    notes: Vec<TableNoteItem>,
}

fn prepare_table(data: &TableData, bilingual_en_only: bool, include_col_numbers: bool) -> PreparedTable {
    let raw_headers = if bilingual_en_only { data.stacked_leaf_headers_en() } else { data.stacked_leaf_headers_id() };
    let mut rows = data.rows.clone();

    // Strip trailing completely empty rows (common in CSV exports).
    while rows.last().is_some_and(|r| r.iter().all(|c| c.trim().is_empty())) {
        rows.pop();
    }

    // Extract trailing Catatan/Sumber note rows so they render as table notes instead of raw grid cells.
    let mut notes: Vec<TableNoteItem> = Vec::new();
    let mut split_idx = rows.len();
    for (idx, row) in rows.iter().enumerate() {
        if parse_table_note_row(row).is_some() {
            split_idx = idx;
            break;
        }
    }
    if split_idx < rows.len() {
        for row in rows.drain(split_idx..) {
            if let Some(item) = parse_table_note_row(&row) {
                notes.push(item);
            } else {
                let non_empty: Vec<&str> = row.iter().map(String::as_str).map(str::trim).filter(|s| !s.is_empty()).collect();
                if !non_empty.is_empty()
                    && let Some(last) = notes.last_mut()
                {
                    if !last.content.is_empty() {
                        last.content.push(' ');
                    }
                    last.content.push_str(&non_empty.join(" "));
                }
            }
        }
    }
    while rows.last().is_some_and(|r| r.iter().all(|c| c.trim().is_empty())) {
        rows.pop();
    }
    notes.retain(|n| {
        let c = n.content.trim();
        !c.is_empty() && !(n.label.eq_ignore_ascii_case("catatan") && matches!(c, "-" | "–" | "—"))
    });

    let columns = raw_headers.len().max(rows.iter().map(Vec::len).max().unwrap_or(0)).max(1);
    let has_header = raw_headers.iter().any(|h| !h.trim().is_empty());
    let has_stacked = has_header && raw_headers.iter().any(|h| h.contains("--"));

    let mut grid: Vec<Vec<String>> = Vec::new();
    let mut merges: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut header_rows = 0;

    if has_stacked {
        let mut top_row = vec![String::new(); columns];
        let mut bot_row = vec![String::new(); columns];
        for (c, raw) in raw_headers.iter().enumerate() {
            if let Some((parent, child)) = raw.split_once("--") {
                top_row[c] = parent.trim().to_string();
                bot_row[c] = child.trim().to_string();
            } else {
                top_row[c] = raw.trim().to_string();
            }
        }
        // Horizontal merges across consecutive equal non-empty parent headers on row 0.
        let mut c = 0;
        while c < columns {
            let label = &top_row[c];
            if !label.is_empty() {
                let mut end = c;
                while end + 1 < columns && top_row[end + 1] == *label && (!bot_row[c].is_empty() || !bot_row[end + 1].is_empty()) {
                    end += 1;
                }
                if end > c {
                    merges.push((0, 0, c, end));
                }
                if end == c && bot_row[c].is_empty() {
                    merges.push((0, 1, c, c));
                }
                c = end + 1;
            } else {
                c += 1;
            }
        }
        grid.push(top_row);
        grid.push(bot_row);
        header_rows = 2;
    } else if has_header {
        let mut row = raw_headers;
        row.resize(columns, String::new());
        grid.push(row);
        header_rows = 1;
    }

    if include_col_numbers && header_rows > 0 && !rows.is_empty() {
        let num_row: Vec<String> = (1..=columns).map(|i| format!("({i})")).collect();
        grid.push(num_row);
        header_rows += 1;
    }

    for mut row in rows {
        row.resize(columns, String::new());
        grid.push(row);
    }
    if grid.is_empty() {
        grid.push(vec![String::new(); columns]);
    }

    PreparedTable { grid, columns, header_rows, merges, notes }
}

fn table_title_parts(card: &PublicationCard, bilingual: bool, width_pt: f64) -> (String, String, f64) {
    let title_id = card.title.trim().to_string();
    let title_en = if bilingual {
        card.settings
            .get("title_en")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case(&title_id))
            .unwrap_or("")
            .to_string()
    } else {
        String::new()
    };
    let mut lines = 0usize;
    if !title_id.is_empty() {
        lines += crate::executor::estimate_wrapped_lines(&title_id, width_pt, 10.0);
    }
    if !title_en.is_empty() {
        lines += crate::executor::estimate_wrapped_lines(&title_en, width_pt, 9.5);
    }
    let h = if lines == 0 { 0.0 } else { (lines as f64 * 14.0 + 10.0).max(24.0) };
    (title_id, title_en, h)
}

fn is_numeric_or_dash(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() {
        return false;
    }
    if matches!(t, "-" | "–" | "—" | "..." | "…" | "NA" | "N/A" | "~0") {
        return true;
    }
    t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '%' | '+' | '-' | ' '))
        && t.chars().any(|c| c.is_ascii_digit())
}

fn thin_stroke(swatch: &str, weight: f64) -> CellStroke {
    CellStroke {
        weight,
        color: swatch.to_string(),
        tint: 1.0,
        kind: StrokeType::Solid,
        gap_color: String::new(),
        gap_tint: 1.0,
    }
}

fn is_total_row(row_label: &str) -> bool {
    let lower = row_label.trim().to_ascii_lowercase();
    lower.starts_with("jumlah") || lower.starts_with("total") || lower.starts_with("kec.") || lower.starts_with("kabupaten")
}

fn style_table_doc(
    table: &mut Table,
    header_rows: usize,
    has_col_numbers: bool,
    header_swatch: &str,
    col_num_swatch: &str,
    rule_swatch: &str,
) {
    let nr = table.nrows();
    let nc = table.ncols();
    let none_stroke = thin_stroke("[None]", 0.0);
    let body_rule = thin_stroke(rule_swatch, 0.4);
    let thick_rule = thin_stroke("[Black]", 1.0);
    let col_num_row = if has_col_numbers && header_rows > 0 { Some(header_rows - 1) } else { None };
    let last_first_cell = if nr > header_rows {
        table.cell(nr - 1, 0).map(|c| c.text.text.clone()).unwrap_or_default()
    } else {
        String::new()
    };
    let last_is_total = nr > header_rows && is_total_row(&last_first_cell);

    for r in 0..nr {
        let is_header = r < header_rows;
        let is_col_num = col_num_row == Some(r);
        let is_last = r + 1 == nr;
        let is_total = is_last && last_is_total;
        for c in 0..nc {
            let Some(cell) = table.cell_mut(r, c) else { continue };
            cell.insets = [3.0, 4.0, 3.0, 4.0];
            cell.strokes = [
                if r == 0 { thick_rule.clone() } else { none_stroke.clone() },
                none_stroke.clone(),
                if is_last || is_col_num || (is_header && r + 1 == header_rows) {
                    thick_rule.clone()
                } else {
                    body_rule.clone()
                },
                none_stroke.clone(),
            ];
            if is_col_num {
                cell.fill = col_num_swatch.to_string();
                cell.fill_tint = 1.0;
                let len = cell.text.text.len();
                cell.text.format_chars(0..len, |f| {
                    f.over.fill = Some("[Black]".to_string());
                    f.over.size = Some(8.0);
                });
                cell.text.format_paras(0..len, |p| p.para.align = Some(Align::Center));
            } else if is_header {
                cell.fill = header_swatch.to_string();
                cell.fill_tint = 1.0;
                let len = cell.text.text.len();
                cell.text.format_chars(0..len, |f| {
                    f.over.fill = Some("[Black]".to_string());
                    f.over.size = Some(8.5);
                    f.over.font_style = Some("Bold".to_string());
                });
                cell.text.format_paras(0..len, |p| p.para.align = Some(Align::Center));
            } else {
                if is_total {
                    cell.fill = header_swatch.to_string();
                    cell.fill_tint = 1.0;
                } else {
                    cell.fill = "[None]".to_string();
                }
                let len = cell.text.text.len();
                let align = if c > 0 && is_numeric_or_dash(&cell.text.text) { Align::Right } else { Align::Left };
                cell.text.format_chars(0..len, |f| {
                    f.over.size = Some(8.5);
                    if is_total {
                        f.over.font_style = Some("Bold".to_string());
                    }
                });
                cell.text.format_paras(0..len, |p| p.para.align = Some(align));
            }
        }
    }
}

/// Renders a table card with title (`Table Title`), merged `--` headers, BPS styling, and notes.
pub(crate) fn emit_table_card(
    host: &mut dyn CompileHost,
    profile_id: &str,
    language: Language,
    card: &PublicationCard,
    bytes: &[u8],
) -> Result<(), Fault> {
    let bilingual = language == Language::IdEn;
    let include_col_numbers = profile_id == "bps_dda";
    let data = TableData::from_csv_bytes(bytes).map_err(|e| format!("card {}: {e}", card.id))?;
    let prepared = prepare_table(&data, language == Language::En, include_col_numbers);
    let (spread, mut rect) = crate::executor::page_rect_pub(host, true)?;

    let (title_id, title_en, title_h) = table_title_parts(card, bilingual, rect[2] - rect[0]);
    if (!title_id.is_empty() || !title_en.is_empty()) && rect[3] - rect[1] > title_h + 60.0 {
        let title_text = match (title_id.is_empty(), title_en.is_empty()) {
            (false, false) => format!("{title_id}\n{title_en}"),
            (false, true) => title_id.clone(),
            (true, false) => title_en.clone(),
            (true, true) => String::new(),
        };
        let res = host
            .run(
                "frame.create",
                json!({
                    "spread": {"kind": "doc", "index": spread},
                    "rect": [rect[0], rect[1], rect[2], rect[1] + title_h],
                    "content": "text",
                    "text": title_text,
                    "caret": false,
                }),
            )
            .map_err(|e| format!("frame.create: {e}"))?;
        if let Some(sid) = res.get("story").and_then(Value::as_u64)
            && let Some(session) = host.session_mut()
        {
            let has_both = !title_id.is_empty() && !title_en.is_empty();
            session
                .edit(|doc, _| {
                    if let Some(story) = doc.story_mut(StoryId(sid)) {
                        let ranges = story.para_ranges();
                        if let Some(r0) = ranges.first() {
                            story.format_paras(r0.clone(), |p| {
                                p.style = if title_id.is_empty() { "Table Title En".into() } else { "Table Title".into() };
                            });
                        }
                        if has_both && let Some(r1) = ranges.get(1) {
                            story.format_paras(r1.clone(), |p| p.style = "Table Title En".into());
                            story.format_chars(r1.clone(), |f| f.over.font_style = Some("Italic".into()));
                        }
                        story.rev += 1;
                    }
                    Ok(Value::Null)
                })
                .map_err(|e| format!("title.style: {e}"))?;
        }
        rect[1] += title_h + 4.0;
    }

    let notes_h = if prepared.notes.is_empty() { 0.0 } else { (prepared.notes.len() as f64 * 14.0 + 10.0).min(80.0) };
    let table_rect = if notes_h > 0.0 && rect[3] - rect[1] > notes_h + 60.0 {
        [rect[0], rect[1], rect[2], rect[3] - notes_h - 4.0]
    } else {
        rect
    };

    let created_frame = host
        .run("frame.create", json!({"spread": {"kind": "doc", "index": spread}, "rect": table_rect, "content": "text", "caret": true}))
        .map_err(|e| format!("frame.create: {e}"))?;
    let story_id_u64 = created_frame.get("story").and_then(Value::as_u64);

    let explicit_style = card
        .settings
        .get("table_style")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("Basic Grid"))
        .or_else(|| (profile_id == "bps_brs").then_some("BRS6"));
    let mut insert_params = json!({"rows": prepared.grid.len(), "cols": prepared.columns, "headerRows": prepared.header_rows});
    if let Some(style) = explicit_style {
        insert_params["style"] = json!(style);
    }
    let created = host.run("table.insert", insert_params).map_err(|e| format!("table.insert: {e}"))?;
    let table_id = created.get("table").cloned().ok_or_else(|| format!("table.insert: no table id for card {}", card.id))?;
    let table_id_u64 = table_id.as_u64();

    for (r, row) in prepared.grid.iter().enumerate() {
        for (c, text) in row.iter().enumerate() {
            if text.trim().is_empty() {
                continue;
            }
            // Skip non-origin cells inside a merged region so `table.merge` does not concatenate duplicate labels.
            let covered_by_merge = prepared.merges.iter().any(|&(r0, r1, c0, c1)| {
                r >= r0 && r <= r1 && c >= c0 && c <= c1 && (r != r0 || c != c0)
            });
            if covered_by_merge {
                continue;
            }
            host.run("table.setCell", json!({"table": table_id, "row": r, "col": c, "text": text}))
                .map_err(|e| format!("table.setCell: {e}"))?;
        }
    }

    for (r0, r1, c0, c1) in prepared.merges {
        if let Some(sid) = story_id_u64 {
            host.run("table.merge", json!({"story": sid, "table": table_id, "rows": [r0, r1], "cols": [c0, c1]}))
                .map_err(|e| format!("table.merge: {e}"))?;
        }
    }

    if explicit_style.is_none()
        && let (Some(sid), Some(tid), Some(session)) = (story_id_u64, table_id_u64, host.session_mut())
    {
        let header_sw = ensure_swatch(session, "#F5B942").map_err(|e| Fault::from(format!("table.style: {e}")))?;
        let col_num_sw = ensure_swatch(session, "#FEF0C7").map_err(|e| Fault::from(format!("table.style: {e}")))?;
        let rule_sw = ensure_swatch(session, "#CBD5E1").map_err(|e| Fault::from(format!("table.style: {e}")))?;
        session
            .edit(|doc, _| {
                if let Some(story) = doc.story_mut(StoryId(sid))
                    && let Some(t) = story.tables.get_mut(&tid)
                {
                    style_table_doc(std::sync::Arc::make_mut(t), prepared.header_rows, include_col_numbers, &header_sw, &col_num_sw, &rule_sw);
                    story.rev += 1;
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("table.style: {e}"))?;
    }

    if !prepared.notes.is_empty() && notes_h > 0.0 {
        let note_lines: Vec<String> = prepared
            .notes
            .iter()
            .map(|n| format!("{} {} {}", n.label, n.colon, n.content).trim().to_string())
            .collect();
        let note_text = note_lines.join("\n");
        let est_table_h = (prepared.grid.len() as f64 * 18.0 + 10.0).min(table_rect[3] - table_rect[1]);
        let note_y0 = (table_rect[1] + est_table_h + 6.0).min(table_rect[3] + 4.0);
        let note_rect = [rect[0], note_y0, rect[2], rect[3]];
        let res = host
            .run("frame.create", json!({"spread": {"kind": "doc", "index": spread}, "rect": note_rect, "content": "text", "text": note_text, "caret": false}))
            .map_err(|e| format!("frame.create: {e}"))?;
        if let Some(note_sid) = res.get("story").and_then(Value::as_u64)
            && let Some(session) = host.session_mut()
        {
            session
                .edit(|doc, _| {
                    if let Some(story) = doc.story_mut(StoryId(note_sid)) {
                        let len = story.text.len();
                        story.format_chars(0..len, |f| f.over.size = Some(8.0));
                        story.rev += 1;
                    }
                    Ok(Value::Null)
                })
                .map_err(|e| format!("note.style: {e}"))?;
        }
    }

    Ok(crate::executor::clear_selection_pub(host)?)
}
