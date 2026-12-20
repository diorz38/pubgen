//! Table preparation, multi-level header merging, BPS styling, bilingual cell/note pairing,
//! overset page threading, and 3-column DDA title emission for `pubgen-compile`.

use crate::executor::Fault;
use crate::host::CompileHost;
use designcraft_doc::{
    Align, CellRange, CellStroke, ItemId, Margins, RowKind, StoryId, StrokeType, TabAlign, TabStop, Table, VerticalJustification,
};
use designcraft_geom::Rect;
use pubgen_core::charts::emitter::ensure_swatch;
use pubgen_core::excel::matches_table_note_keyword;
use pubgen_core::themes::{TableColorTheme, parse_table_color_theme};
use pubgen_core::{Language, OpenedProject, PublicationCard, TableData};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::OnceLock;

static BUNDLED_GLOSSARY_JSON: &str = include_str!("../../../assets/addons/bps_dda/glossary.json");

fn bundled_glossary_map() -> &'static HashMap<String, String> {
    static MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut out = HashMap::new();
        if let Ok(v) = serde_json::from_str::<Value>(BUNDLED_GLOSSARY_JSON)
            && let Some(list) = v.get("terms").and_then(Value::as_array)
        {
            for item in list {
                let id = item.get("id").and_then(Value::as_str).map(str::trim).unwrap_or("");
                if id.is_empty() {
                    continue;
                }
                let keep = item.get("keep").and_then(Value::as_bool).unwrap_or(false);
                let official = item.get("official").and_then(Value::as_str).map(str::trim).unwrap_or("");
                if keep {
                    out.insert(id.to_lowercase(), id.to_string());
                } else if !official.is_empty() {
                    out.insert(id.to_lowercase(), official.to_string());
                }
            }
        }
        out
    })
}

fn lookup_glossary_en(project: &OpenedProject, text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(entry) = project.glossary.entries.iter().find(|e| e.source.trim().eq_ignore_ascii_case(trimmed)) {
        let target = entry.target.trim();
        if !target.is_empty() {
            return Some(target.to_string());
        }
    }
    bundled_glossary_map().get(&trimmed.to_lowercase()).cloned()
}

fn lookup_tm_en(project: &OpenedProject, text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    project.tm.lookup(trimmed).map(|e| e.target.trim().to_string()).filter(|s| !s.is_empty())
}

fn same_words(id: &str, en: &str) -> bool {
    fn norm(s: &str) -> String {
        let collapsed = s.split_whitespace().collect::<Vec<_>>().join(" ");
        collapsed.trim_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ',' | ';' | ':' | '-' | '–' | '—')).to_lowercase()
    }
    let a = norm(id);
    !a.is_empty() && a == norm(en)
}

fn translatable_cell(cell: &str, project: &OpenedProject) -> bool {
    let t = cell.trim();
    if t.is_empty() {
        return false;
    }
    if t.chars().count() <= 2 && !t.contains(' ') {
        return false;
    }
    if lookup_glossary_en(project, t).is_some() {
        return false;
    }
    let Some(first) = t.chars().next() else {
        return false;
    };
    if first.is_ascii_digit() || (matches!(first, '-' | '+' | '(' | '%' | 'R') && t.chars().any(|c| c.is_ascii_digit())) {
        return false;
    }
    if t.ends_with('%') {
        return false;
    }
    true
}

fn pair_single_cell(cell: &str, project: &OpenedProject) -> String {
    let t = cell.trim();
    if t.is_empty() || t.contains('\u{2028}') || t.contains('\n') || t.contains(" / ") {
        return cell.to_string();
    }
    if let Some(en) = lookup_glossary_en(project, t) {
        if same_words(t, &en) {
            return cell.to_string();
        }
        return format!("{t}\u{2028}{en}");
    }
    if !translatable_cell(t, project) {
        return cell.to_string();
    }
    match lookup_tm_en(project, t) {
        Some(en) if !same_words(t, &en) => format!("{t}\u{2028}{en}"),
        _ => cell.to_string(),
    }
}

fn translate_single_en(text: &str, project: &OpenedProject) -> String {
    let t = text.trim();
    if t.is_empty() {
        return String::new();
    }
    if let Some(en) = lookup_glossary_en(project, t) {
        return en;
    }
    if let Some(en) = lookup_tm_en(project, t) {
        return en;
    }
    t.to_string()
}

struct TableNoteItem {
    label: String,
    colon: String,
    content: String,
    is_italic: bool,
}

fn parse_table_note_row(row: &[String]) -> Option<TableNoteItem> {
    let first = row.first().map(String::as_str).map(str::trim).unwrap_or("");
    if first.is_empty() || !matches_table_note_keyword(first) {
        return None;
    }
    let (label, rest_in_first) = if let Some((l, r)) = first.split_once(':') {
        (l.trim().to_string(), r.trim().to_string())
    } else {
        (first.trim_end_matches(':').trim().to_string(), String::new())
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
    let lower = label.to_lowercase();
    let is_italic = lower.starts_with("note") || lower.starts_with("source");
    Some(TableNoteItem { label, colon: ":".to_string(), content: parts.join(" "), is_italic })
}

fn translate_note_item(item: &TableNoteItem, project: &OpenedProject) -> (String, String, String) {
    let lower = item.label.to_lowercase();
    let label_en = if let Some(en) = lookup_glossary_en(project, &item.label) {
        en
    } else if lower.starts_with("keterangan")
        || lower.starts_with("ket.")
        || lower.starts_with("ket ")
        || lower.starts_with("ket:")
        || lower == "ket"
        || lower.starts_with("catatan")
    {
        "Note".to_string()
    } else if lower.starts_with("sumber") {
        "Source".to_string()
    } else {
        lookup_tm_en(project, &item.label).unwrap_or_else(|| item.label.clone())
    };

    let content_trimmed = item.content.trim();
    let content_en = if content_trimmed == "-" || content_trimmed.is_empty() {
        item.content.clone()
    } else if let Some(official) = lookup_glossary_en(project, content_trimmed) {
        official
    } else if let Some(tm_tr) = lookup_tm_en(project, content_trimmed) {
        tm_tr
    } else if let Some(stripped) = content_trimmed.strip_prefix("N/A : ").or_else(|| content_trimmed.strip_prefix("N/A: ")) {
        let rest = stripped.trim();
        let rest_en = lookup_glossary_en(project, rest).or_else(|| lookup_tm_en(project, rest)).unwrap_or_else(|| rest.to_string());
        format!("N/A : {rest_en}")
    } else if let Some(stripped) = content_trimmed.strip_prefix("Badan Pusat Statistik, ") {
        let bps_en = lookup_glossary_en(project, "Badan Pusat Statistik").unwrap_or_else(|| "Statistics Indonesia".to_string());
        let rest = stripped.trim();
        let rest_en = lookup_glossary_en(project, rest).or_else(|| lookup_tm_en(project, rest)).unwrap_or_else(|| rest.to_string());
        format!("{bps_en}, {rest_en}")
    } else if let Some(stripped) = content_trimmed.strip_prefix("BPS, ") {
        let bps_en = lookup_glossary_en(project, "Badan Pusat Statistik").unwrap_or_else(|| "Statistics Indonesia".to_string());
        let rest = stripped.trim();
        let rest_en = lookup_glossary_en(project, rest).or_else(|| lookup_tm_en(project, rest)).unwrap_or_else(|| rest.to_string());
        format!("{bps_en}, {rest_en}")
    } else if content_trimmed.contains('/') {
        let parts: Vec<String> = content_trimmed
            .split('/')
            .map(|p| {
                let pt = p.trim();
                lookup_glossary_en(project, pt).or_else(|| lookup_tm_en(project, pt)).unwrap_or_else(|| pt.to_string())
            })
            .collect();
        parts.join("/")
    } else {
        item.content.clone()
    };

    (label_en, item.colon.clone(), content_en)
}

struct PreparedTable {
    grid: Vec<Vec<String>>,
    columns: usize,
    /// Number of header rows (excluding the `(1) (2) ...` column-number row).
    header_rows: usize,
    has_col_numbers: bool,
    merges: Vec<(usize, usize, usize, usize)>,
    notes: Vec<TableNoteItem>,
}

fn row_is_explicit_col_numbers(row: &[String], columns: usize) -> bool {
    columns > 0
        && (0..columns).all(|c| {
            row.get(c)
                .map(|s| {
                    let t = s.trim();
                    t == format!("({})", c + 1) || t == format!("{}", c + 1)
                })
                .unwrap_or(false)
        })
}

fn extract_table_notes(rows: &mut Vec<Vec<String>>) -> Vec<TableNoteItem> {
    while rows.last().is_some_and(|r| r.iter().all(|c| c.trim().is_empty())) {
        rows.pop();
    }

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
    notes
}

fn localize_table_cells(raw_headers: &mut [String], rows: &mut [Vec<String>], project: &OpenedProject) {
    let language = project.metadata.language;
    if language == Language::IdEn {
        for h in raw_headers.iter_mut() {
            let t = h.trim();
            *h = if t.contains("--") {
                t.splitn(3, "--").map(|part| pair_single_cell(part, project)).collect::<Vec<_>>().join("--")
            } else {
                pair_single_cell(h, project)
            };
        }
        for row in rows.iter_mut() {
            for cell in row.iter_mut() {
                *cell = pair_single_cell(cell, project);
            }
        }
    } else if language == Language::En {
        for h in raw_headers.iter_mut() {
            let t = h.trim();
            *h = if t.contains("--") {
                t.splitn(3, "--").map(|part| translate_single_en(part, project)).collect::<Vec<_>>().join("--")
            } else {
                translate_single_en(h, project)
            };
        }
        for row in rows.iter_mut() {
            for cell in row.iter_mut() {
                if translatable_cell(cell, project) || lookup_glossary_en(project, cell).is_some() {
                    *cell = translate_single_en(cell, project);
                }
            }
        }
    }
}

fn prepare_table(data: &TableData, project: &OpenedProject, include_col_numbers: bool) -> PreparedTable {
    let language = project.metadata.language;
    let mut raw_headers = if language == Language::En { data.stacked_leaf_headers_en() } else { data.stacked_leaf_headers_id() };
    let mut rows = data.rows.clone();
    let notes = extract_table_notes(&mut rows);
    localize_table_cells(&mut raw_headers, &mut rows, project);

    let columns = raw_headers.len().max(rows.iter().map(Vec::len).max().unwrap_or(0)).max(1);
    let has_header = raw_headers.iter().any(|h| !h.trim().is_empty());
    let has_stacked = has_header && raw_headers.iter().any(|h| h.contains("--"));

    let mut grid: Vec<Vec<String>> = Vec::new();
    let mut merges: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut header_rows = 0;

    if has_stacked {
        let col_levels: Vec<Vec<String>> = (0..columns)
            .map(|c| {
                let val = raw_headers.get(c).map(|s| s.trim()).unwrap_or("");
                if val.contains("--") { val.splitn(3, "--").map(|s| s.trim().to_string()).collect() } else { vec![val.to_string()] }
            })
            .collect();
        let num_levels = col_levels.iter().map(Vec::len).max().unwrap_or(2).clamp(2, 3);
        let mut header_grid = vec![vec![String::new(); columns]; num_levels];
        for c in 0..columns {
            let lvls = &col_levels[c];
            let k = lvls.len();
            for (r, hrow) in header_grid.iter_mut().enumerate().take(num_levels) {
                if r < k.saturating_sub(1) {
                    let is_start = c == 0 || (0..=r).any(|l| col_levels.get(c.saturating_sub(1)).and_then(|p| p.get(l)) != lvls.get(l));
                    if is_start && let Some(txt) = lvls.get(r) {
                        hrow[c] = txt.clone();
                    }
                } else if r == k.saturating_sub(1)
                    && let Some(txt) = lvls.get(r)
                {
                    hrow[c] = txt.clone();
                }
            }
        }
        for (c, lvls) in col_levels.iter().enumerate() {
            let k = lvls.len();
            if k < num_levels {
                merges.push((k.saturating_sub(1), num_levels - 1, c, c));
            }
        }
        for r in 0..num_levels.saturating_sub(1) {
            let mut c = 0;
            while c < columns {
                if col_levels[c].len() > r + 1 {
                    let start = c;
                    let prefix = &col_levels[c][0..=r];
                    while c + 1 < columns && col_levels[c + 1].len() > r + 1 && &col_levels[c + 1][0..=r] == prefix {
                        c += 1;
                    }
                    if c > start {
                        merges.push((r, r, start, c));
                    }
                }
                c += 1;
            }
        }
        for hrow in header_grid {
            grid.push(hrow);
        }
        header_rows = num_levels;
    } else if has_header {
        let mut row = raw_headers;
        row.resize(columns, String::new());
        grid.push(row);
        header_rows = 1;
    }

    let first_body_is_col_num = rows.first().is_some_and(|r| row_is_explicit_col_numbers(r, columns));
    let mut has_col_numbers = false;
    if include_col_numbers && header_rows > 0 && !rows.is_empty() && !first_body_is_col_num {
        let num_row: Vec<String> = (1..=columns).map(|i| format!("({i})")).collect();
        grid.push(num_row);
        has_col_numbers = true;
    } else if first_body_is_col_num {
        has_col_numbers = true;
    }

    for mut row in rows {
        row.resize(columns, String::new());
        grid.push(row);
    }
    if grid.is_empty() {
        grid.push(vec![String::new(); columns]);
    }

    PreparedTable { grid, columns, header_rows, has_col_numbers, merges, notes }
}

fn is_numeric_or_dash(text: &str) -> bool {
    let t = text.replace('\u{00A0}', " ");
    let t = t.trim().trim_matches('"').trim_matches('\'').trim();
    if t.is_empty() {
        return false;
    }
    if matches!(t, "-" | "—" | "–" | "- " | "--" | "−" | "..." | "…" | "~0" | "N/A" | "n/a" | "NA" | "na") {
        return true;
    }
    let mut clean = t.trim_matches(|c: char| c == '%' || c == '$' || c == '€' || c == '£').trim();
    if clean.is_empty() {
        return false;
    }
    if clean.starts_with('(') && clean.ends_with(')') && clean.len() > 2 {
        clean = clean[1..clean.len() - 1].trim();
    }
    let clean = clean.replace('−', "-");
    if clean.parse::<f64>().is_ok() {
        return true;
    }
    let without_commas = clean.replace(',', "");
    if without_commas.parse::<f64>().is_ok() {
        return true;
    }
    let eu_converted = clean.replace('.', "").replace(',', ".");
    eu_converted.parse::<f64>().is_ok()
}

fn matches_row_condition(text: &str) -> bool {
    let trimmed = text.trim().trim_start_matches(['*', '-', '•', '–', '—']).trim();
    let lower = trimmed.to_lowercase();
    if lower.is_empty() {
        return false;
    }
    let match_word = |prefix: &str| -> bool {
        if lower == prefix {
            return true;
        }
        if let Some(rest) = lower.strip_prefix(prefix) {
            if let Some(first_ch) = rest.chars().next() {
                first_ch.is_whitespace() || matches!(first_ch, '.' | '/' | '-' | ':' | '(' | '[' | '–' | '—')
            } else {
                true
            }
        } else {
            false
        }
    };
    match_word("jumlah") || match_word("tahun") || match_word("total") || match_word("sum") || match_word("subtotal") || match_word("year")
}

fn is_index_or_empty(text: &str) -> bool {
    let t = text.trim();
    t.is_empty() || t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ')' | '(' | '-' | '#'))
}

fn is_total_row(row_label: &str) -> bool {
    let lower = row_label.trim().to_ascii_lowercase();
    lower.starts_with("jumlah") || lower.starts_with("total") || lower.starts_with("kec.") || lower.starts_with("kabupaten")
}

fn solid_stroke(swatch: &str, weight: f64) -> CellStroke {
    CellStroke {
        weight,
        color: swatch.to_string(),
        tint: 1.0,
        kind: StrokeType::Solid,
        gap_color: String::new(),
        gap_tint: 1.0,
    }
}

fn set_row_stroke(table: &mut Table, row: usize, edge: usize, stroke: &CellStroke) {
    let nc = table.ncols();
    for c in 0..nc {
        if let Some(cell) = table.cell_mut(row, c) {
            cell.strokes[edge] = stroke.clone();
        }
    }
}

struct StyleSpec<'a> {
    header_rows: usize,
    has_col_numbers: bool,
    footer_enabled: bool,
    is_brs: bool,
    body_font: &'a str,
    header_swatch: &'a str,
    col_num_swatch: &'a str,
    header_text_swatch: Option<&'a str>,
    odd_swatch: Option<&'a str>,
    even_swatch: Option<&'a str>,
    font_size_delta: Option<i32>,
    explicit_font_size: Option<f64>,
}

fn apply_table_rules(table: &mut Table, spec: &StyleSpec<'_>, nr: usize, nc: usize, data_start: usize, footer_active: bool) {
    table.style = if spec.is_brs { "BRS6".to_string() } else { "Horizontal Rules".to_string() };
    table.options.border = CellStroke::none();
    table.options.borders = Default::default();
    table.options.row_strokes = None;
    table.options.column_strokes = None;
    table.options.alt_rows = None;
    table.options.alt_cols = None;

    for cell in &mut table.cells {
        cell.insets = [3.0, 4.0, 3.0, 4.0];
        cell.strokes = std::array::from_fn(|_| CellStroke::none());
        cell.border_overrides = [true; 4];
        cell.stroke_defined = [true; 4];
        cell.stroke_priorities = [0; 4];
    }

    let rule_thick = solid_stroke("[Black]", 1.0);
    let rule_thin = solid_stroke("[Black]", 0.5);

    set_row_stroke(table, 0, 0, &rule_thick);
    if spec.header_rows > 0 {
        for r in 0..spec.header_rows.saturating_sub(1) {
            for c in 0..nc {
                let is_merged_vert = table.cell(r, c).is_some_and(|cell| cell.row_span > 1);
                if !is_merged_vert {
                    if let Some(cell) = table.cell_mut(r, c) {
                        cell.strokes[2] = rule_thin.clone();
                    }
                    if let Some(cell) = table.cell_mut(r + 1, c) {
                        cell.strokes[0] = rule_thin.clone();
                    }
                }
            }
        }
        set_row_stroke(table, spec.header_rows - 1, 2, &rule_thin);
        if nr > spec.header_rows {
            set_row_stroke(table, spec.header_rows, 0, &rule_thin);
        }
        if spec.has_col_numbers && nr > spec.header_rows {
            set_row_stroke(table, spec.header_rows, 2, &rule_thin);
            if nr > spec.header_rows + 1 {
                set_row_stroke(table, spec.header_rows + 1, 0, &rule_thin);
            }
        }
    } else if spec.has_col_numbers {
        set_row_stroke(table, 0, 2, &rule_thin);
        if nr > 1 {
            set_row_stroke(table, 1, 0, &rule_thin);
        }
    }

    if footer_active {
        let footer_row = nr - 1;
        set_row_stroke(table, footer_row, 0, &rule_thin);
        if footer_row > 0 {
            set_row_stroke(table, footer_row - 1, 2, &rule_thin);
        }
    }

    for r in data_start..nr {
        let col0 = table.cell(r, 0).map(|c| c.text.text.as_str()).unwrap_or("");
        let col1 = table.cell(r, 1).map(|c| c.text.text.as_str()).unwrap_or("");
        if matches_row_condition(col0) || (is_index_or_empty(col0) && matches_row_condition(col1)) {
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
    set_row_stroke(table, nr - 1, 2, &rule_thick);
}

fn apply_table_alignment_and_fonts(table: &mut Table, spec: &StyleSpec<'_>, nr: usize, nc: usize, data_start: usize, footer_active: bool) {
    for r in 0..data_start.min(nr) {
        for c in 0..nc {
            if let Some(cell) = table.cell_mut(r, c) {
                cell.vj = VerticalJustification::Center;
                for p in &mut cell.text.paras {
                    p.para.align = Some(Align::Center);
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
                    cell.vj = VerticalJustification::Center;
                    for p in &mut cell.text.paras {
                        p.para.align = Some(Align::Center);
                    }
                    cell.text.rev += 1;
                }
            }
        }
    }
    if footer_active && let Some(cell) = table.cell_mut(nr - 1, 0) {
        cell.vj = VerticalJustification::Center;
    }

    let base_font_size = spec.explicit_font_size.unwrap_or(9.0);
    let table_font_size = if let Some(delta) = spec.font_size_delta {
        (9.0 + delta as f64).max(6.0)
    } else if spec.explicit_font_size.is_some() {
        base_font_size.max(6.0)
    } else if spec.is_brs {
        8.0
    } else {
        base_font_size
    };

    for cell in &mut table.cells {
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
        let len = text.len();
        cell.text.format_chars(0..len, |f| {
            f.over.font_family = Some(spec.body_font.to_string());
            f.over.size = Some(table_font_size);
        });
        if let Some(en_byte_start) = en_start
            && en_byte_start < len
        {
            cell.text.format_chars(en_byte_start..len, |f| {
                let is_bold = f.over.font_style.as_deref().is_some_and(|s| s.to_lowercase().contains("bold"));
                f.over.font_style = Some(if is_bold { "Bold Italic".to_string() } else { "Italic".to_string() });
            });
        }
    }
}

fn apply_table_fills(table: &mut Table, spec: &StyleSpec<'_>, nr: usize, nc: usize, data_start: usize, footer_active: bool) {
    if !spec.header_swatch.is_empty() && spec.header_rows > 0 {
        for r in 0..spec.header_rows.min(nr) {
            for c in 0..nc {
                if let Some(cell) = table.cell_mut(r, c) {
                    cell.fill = spec.header_swatch.to_string();
                    cell.fill_tint = 1.0;
                    if let Some(text_sw) = spec.header_text_swatch {
                        let len = cell.text.text.len();
                        cell.text.format_chars(0..len, |f| {
                            f.over.fill = Some(text_sw.to_string());
                        });
                    }
                }
            }
        }
    }
    if !spec.col_num_swatch.is_empty() && spec.has_col_numbers && spec.header_rows < nr {
        for c in 0..nc {
            if let Some(cell) = table.cell_mut(spec.header_rows, c) {
                cell.fill = spec.col_num_swatch.to_string();
                cell.fill_tint = 1.0;
            }
        }
    }
    if let (Some(odd_sw), Some(even_sw)) = (spec.odd_swatch, spec.even_swatch) {
        for r in data_start..nr {
            if footer_active && r + 1 == nr {
                continue;
            }
            let sw = if (r - data_start).is_multiple_of(2) { odd_sw } else { even_sw };
            for c in 0..nc {
                if let Some(cell) = table.cell_mut(r, c) {
                    cell.fill = sw.to_string();
                    cell.fill_tint = 1.0;
                }
            }
        }
    }
    if !spec.header_swatch.is_empty() && footer_active {
        let footer_row = nr - 1;
        for c in 0..nc {
            if let Some(cell) = table.cell_mut(footer_row, c) {
                cell.fill = spec.header_swatch.to_string();
                cell.fill_tint = 1.0;
            }
        }
    }
}

fn style_table_doc(table: &mut Table, spec: &StyleSpec<'_>) {
    let nr = table.nrows();
    let nc = table.ncols();
    if nr == 0 || nc == 0 {
        return;
    }

    let data_start = spec.header_rows + usize::from(spec.has_col_numbers);
    let last_first_cell = if nr > data_start {
        table.cell(nr - 1, 0).map_or_else(String::new, |c| c.text.text.clone())
    } else {
        String::new()
    };
    let footer_active = (spec.footer_enabled || is_total_row(&last_first_cell)) && nr > data_start + 1;
    if footer_active && let Some(last_row) = table.rows.last_mut() {
        last_row.kind = RowKind::Footer;
    }

    apply_table_rules(table, spec, nr, nc, data_start, footer_active);
    apply_table_alignment_and_fonts(table, spec, nr, nc, data_start, footer_active);
    apply_table_fills(table, spec, nr, nc, data_start, footer_active);
}

fn estimate_text_advance(text: &str) -> f64 {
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

fn estimate_text_width(text: &str) -> f64 {
    (estimate_text_advance(text) + 8.0).max(20.0)
}

fn setting_str<'a>(card: &'a PublicationCard, key: &str) -> Option<&'a str> {
    card.settings.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

pub(crate) fn format_code_number(raw: &str) -> String {
    let f = raw.trim().rsplit('/').next().unwrap_or("").strip_suffix(".csv").unwrap_or(raw.trim());
    let f = f
        .strip_suffix("_L")
        .or_else(|| f.strip_suffix("_l"))
        .unwrap_or_else(|| {
            if f.len() > 1
                && matches!(f.as_bytes().last(), Some(b'L' | b'l'))
                && f.as_bytes().get(f.len() - 2).is_some_and(u8::is_ascii_digit)
            {
                &f[..f.len() - 1]
            } else {
                f
            }
        });
    let f_clean = if f.len() > 1
        && matches!(f.as_bytes().first(), Some(b'C' | b'c' | b'G' | b'g'))
        && f.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
    {
        &f[1..]
    } else {
        f
    };
    if f_clean.contains('_') {
        let parts: Vec<&str> = f_clean.split('_').collect();
        if parts.len() == 2
            && let (Ok(p1), Ok(p2)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>())
        {
            return format!("{p1:02}.{p2:02}");
        }
        if parts.len() == 3
            && let (Ok(p1), Ok(p2), Ok(p3)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>(), parts[2].parse::<u32>())
        {
            return format!("{p1:02}.{p2:02}.{p3:02}");
        }
    }
    if f_clean.contains('.')
        && f_clean.chars().all(|c| c.is_ascii_digit() || c == '.')
        && f_clean.chars().any(|c| c.is_ascii_digit())
    {
        return f_clean.to_string();
    }
    String::new()
}

pub(crate) fn format_table_number(card: &PublicationCard) -> String {
    if let Some(src) = card.source.as_deref() {
        let n = format_code_number(src);
        if !n.is_empty() {
            return n;
        }
    }
    let n = format_code_number(&card.id);
    if !n.is_empty() {
        return n;
    }
    for tok in card.title.split_whitespace() {
        let clean = tok.trim_end_matches('.');
        if clean.contains('.') && clean.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return clean.to_string();
        }
    }
    String::new()
}

pub(crate) fn strip_table_title_prefix(title: &str) -> &str {
    let mut t = title.trim();
    for prefix in ["Tabel", "Table", "Grafik", "Chart"] {
        if let Some(rest) = t.strip_prefix(prefix) {
            t = rest.trim();
            break;
        }
        if t.len() >= prefix.len()
            && t.get(..prefix.len()).is_some_and(|head| head.eq_ignore_ascii_case(prefix))
            && let Some(rest) = t.get(prefix.len()..)
        {
            t = rest.trim();
            break;
        }
    }
    if let Some((first, rest)) = t.split_once(char::is_whitespace) {
        let f_clean = first.trim_end_matches('.');
        if f_clean.chars().any(|c| c.is_ascii_digit()) && f_clean.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-') {
            t = rest.trim();
        }
    }
    t.trim_start_matches(['.', '-', ':', ';', ' ', '\t'])
}

fn extract_trailing_year(s: &str) -> Option<&str> {
    let trimmed = s.trim();
    if trimmed.len() >= 4 {
        let idx = trimmed.len() - 4;
        if let Some(last_4) = trimmed.get(idx..)
            && last_4.chars().all(|c| c.is_ascii_digit())
        {
            return Some(last_4);
        }
    }
    None
}

pub(crate) fn harmonize_table_titles(title_id_raw: &str, title_en_raw: Option<&str>) -> (String, Option<String>) {
    let id_cleaned = strip_table_title_prefix(title_id_raw);
    let Some(en_raw) = title_en_raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return (id_cleaned.to_string(), None);
    };
    let en_cleaned = strip_table_title_prefix(en_raw);
    let id_year = extract_trailing_year(id_cleaned);
    let en_year = extract_trailing_year(en_cleaned);
    let (final_id, final_en) = match (id_year, en_year) {
        (None, Some(yr)) => (format!("{}, {yr}", id_cleaned.trim_end_matches(',').trim_end()), en_cleaned.to_string()),
        (Some(yr), None) => (id_cleaned.to_string(), format!("{}, {yr}", en_cleaned.trim_end_matches(',').trim_end())),
        _ => (id_cleaned.to_string(), en_cleaned.to_string()),
    };
    (final_id, Some(final_en))
}

fn set_item_label(host: &mut dyn CompileHost, fid_u64: u64, label: &str) -> Result<(), Fault> {
    let Some(session) = host.session_mut() else {
        return Ok(());
    };
    let lbl = label.to_string();
    session
        .edit(|doc, _| {
            if let Some(it) = doc.item_mut(ItemId(fid_u64)) {
                it.label = lbl.clone();
            }
            Ok(Value::Null)
        })
        .map(|_| ())
        .map_err(|e| Fault::from(format!("label: {e}")))
}

fn emit_dda_table_header(
    host: &mut dyn CompileHost,
    project: &OpenedProject,
    card: &PublicationCard,
    spread: usize,
    mut rect: [f64; 4],
    body_font: &str,
) -> Result<[f64; 4], Fault> {
    let bilingual = project.metadata.language == Language::IdEn;
    let sec_id = setting_str(card, "section").or_else(|| setting_str(card, "section_title")).or_else(|| setting_str(card, "subtitle"));
    let sec_en =
        setting_str(card, "section_en").or_else(|| setting_str(card, "section_title_en")).or_else(|| setting_str(card, "subtitle_en"));
    if let Some(sec_id) = sec_id {
        let (sub_text, en_start_char) = if bilingual && let Some(en) = sec_en.filter(|s| !s.eq_ignore_ascii_case(sec_id)) {
            let full = format!("{sec_id} / {en}");
            let start = sec_id.chars().count() + 1;
            (full, Some(start))
        } else {
            (sec_id.to_string(), None)
        };
        let sub_res = host
            .run(
                "frame.create",
                json!({
                    "spread": {"kind": "doc", "index": spread},
                    "rect": [rect[0], rect[1], rect[2], rect[1] + 18.0],
                    "content": "text",
                    "text": sub_text,
                    "caret": false,
                }),
            )
            .map_err(|e| format!("section_subtitle: {e}"))?;
        if let Some(sid) = sub_res.get("story").and_then(Value::as_u64)
            && let Some(session) = host.session_mut()
        {
            session
                .edit(|doc, _| {
                    if let Some(story) = doc.story_mut(StoryId(sid)) {
                        let len = story.text.len();
                        story.format_chars(0..len, |f| {
                            f.over.font_family = Some(body_font.to_string());
                            f.over.font_style = Some("Bold".to_string());
                            f.over.size = Some(10.5);
                        });
                        if let Some(c_start) = en_start_char
                            && let Some((b_start, _)) = story.text.char_indices().nth(c_start)
                        {
                            story.format_chars(b_start..len, |f| {
                                f.over.font_style = Some("Bold Italic".to_string());
                            });
                        }
                        story.rev += 1;
                    }
                    Ok(Value::Null)
                })
                .map_err(|e| format!("section_subtitle.style: {e}"))?;
        }
        rect[1] += 26.0;
    }

    let gutter = 8.0;
    let end_space = 20.0;
    let row_y0 = rect[1];
    let row_y1 = row_y0 + 60.0;
    let mut cur_x = rect[0];

    let type_text = if bilingual {
        "Tabel\u{2028}Table".to_string()
    } else if project.metadata.language == Language::En {
        "Table".to_string()
    } else {
        "Tabel".to_string()
    };
    let c1_w = estimate_text_width(if bilingual { "Table" } else { &type_text });
    let c1_x0 = cur_x;
    let c1_x1 = (c1_x0 + c1_w).min(rect[2] - 100.0);
    cur_x = c1_x1 + gutter;
    let res1 = host
        .run(
            "frame.create",
            json!({
                "spread": {"kind": "doc", "index": spread},
                "rect": [c1_x0, row_y0, c1_x1, row_y1],
                "content": "text",
                "text": type_text,
                "caret": false,
            }),
        )
        .map_err(|e| format!("table_type: {e}"))?;
    if let Some(fid) = res1.get("id").and_then(Value::as_u64) {
        set_item_label(host, fid, "#slot:text:table_type")?;
    }
    if let Some(sid) = res1.get("story").and_then(Value::as_u64)
        && let Some(session) = host.session_mut()
    {
        session
            .edit(|doc, _| {
                if let Some(story) = doc.story_mut(StoryId(sid)) {
                    let len = story.text.len();
                    story.format_paras(0..len, |p| p.para.align = Some(Align::Right));
                    story.format_chars(0..len, |f| f.over.size = Some(12.0));
                    if bilingual && let Some(br) = story.text.find('\u{2028}') {
                        let en_start = br + '\u{2028}'.len_utf8();
                        story.format_chars(0..br, |f| f.over.font_style = Some("Regular".to_string()));
                        if en_start < len {
                            story.format_chars(en_start..len, |f| f.over.font_style = Some("Italic".to_string()));
                        }
                    }
                    story.rev += 1;
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("table_type.style: {e}"))?;
    }

    let formatted_num = format_table_number(card);
    if !formatted_num.is_empty() {
        let c2_w = estimate_text_width(&formatted_num);
        let c2_x0 = cur_x;
        let c2_x1 = (c2_x0 + c2_w).min(rect[2] - 60.0);
        cur_x = c2_x1 + gutter;
        let res2 = host
            .run(
                "frame.create",
                json!({
                    "spread": {"kind": "doc", "index": spread},
                    "rect": [c2_x0, row_y0, c2_x1, row_y1],
                    "content": "text",
                    "text": formatted_num,
                    "caret": false,
                }),
            )
            .map_err(|e| format!("table_num: {e}"))?;
        if let Some(fid) = res2.get("id").and_then(Value::as_u64) {
            set_item_label(host, fid, "#slot:text:table_num")?;
        }
        if let Some(sid) = res2.get("story").and_then(Value::as_u64)
            && let Some(session) = host.session_mut()
        {
            session
                .edit(|doc, _| {
                    if let Some(story) = doc.story_mut(StoryId(sid)) {
                        let len = story.text.len();
                        story.format_chars(0..len, |f| f.over.size = Some(12.0));
                        story.rev += 1;
                    }
                    Ok(Value::Null)
                })
                .map_err(|e| format!("table_num.style: {e}"))?;
        }
    }

    let c3_x0 = cur_x;
    let c3_x1 = (rect[2] - end_space).max(c3_x0 + 40.0).min(rect[2]);
    let raw_en = setting_str(card, "title_en").map(str::to_string).or_else(|| {
        if bilingual {
            lookup_tm_en(project, &card.title)
        } else {
            None
        }
    });
    let (id_clean, en_clean_opt) = harmonize_table_titles(&card.title, if bilingual { raw_en.as_deref() } else { None });
    let title_text = match &en_clean_opt {
        Some(en) if !en.is_empty() && !same_words(&id_clean, en) => format!("{id_clean}\n{en}"),
        _ => id_clean.clone(),
    };
    let mut title_bottom = row_y0 + 60.0;
    if !title_text.is_empty() {
        let res3 = host
            .run(
                "frame.create",
                json!({
                    "spread": {"kind": "doc", "index": spread},
                    "rect": [c3_x0, row_y0, c3_x1, row_y0 + 140.0],
                    "content": "text",
                    "text": title_text,
                    "caret": false,
                }),
            )
            .map_err(|e| format!("table_title: {e}"))?;
        let fid3 = res3.get("id").and_then(Value::as_u64);
        if let Some(fid) = fid3 {
            set_item_label(host, fid, "#slot:text:table_title")?;
        }
        if let Some(sid) = res3.get("story").and_then(Value::as_u64)
            && let Some(session) = host.session_mut()
        {
            let has_both = title_text.contains('\n');
            session
                .edit(|doc, _| {
                    if let Some(story) = doc.story_mut(StoryId(sid)) {
                        let ranges = story.para_ranges();
                        if let Some(r0) = ranges.first() {
                            story.format_paras(r0.clone(), |p| {
                                p.style = "Table Title".into();
                                p.para.space_after = Some(0.0);
                            });
                            story.format_chars(r0.clone(), |f| {
                                f.over.size = Some(12.0);
                                f.over.font_style = Some("Regular".to_string());
                            });
                        }
                        if has_both && let Some(r1) = ranges.get(1) {
                            story.format_paras(r1.clone(), |p| {
                                p.style = "Table Title En".into();
                                p.para.space_before = Some(0.0);
                            });
                            story.format_chars(r1.clone(), |f| {
                                f.over.size = Some(12.0);
                                f.over.font_style = Some("Italic".to_string());
                            });
                        }
                        story.rev += 1;
                    }
                    Ok(Value::Null)
                })
                .map_err(|e| format!("table_title.style: {e}"))?;

            let measured = session.active().map(|a| {
                let cs = designcraft_compose::compose_story(&a.doc, StoryId(sid), &Default::default());
                cs.frames.first().map(|f| f.content_height).unwrap_or(60.0)
            });
            if let (Some(h), Some(fid)) = (measured, fid3) {
                let fit_y1 = (row_y0 + h + 4.0).max(row_y0 + 60.0);
                title_bottom = fit_y1;
                session
                    .edit(|doc, _| {
                        if let Some(it) = doc.item_mut(ItemId(fid)) {
                            it.path = designcraft_geom::shapes::rectangle(Rect::new(c3_x0, row_y0, c3_x1, fit_y1));
                        }
                        Ok(Value::Null)
                    })
                    .map_err(|e| format!("table_title.fit: {e}"))?;
            }
        }
    }

    rect[1] = title_bottom + 6.0;
    Ok(rect)
}

fn emit_brs_table_header(
    host: &mut dyn CompileHost,
    project: &OpenedProject,
    card: &PublicationCard,
    spread: usize,
    mut rect: [f64; 4],
) -> Result<[f64; 4], Fault> {
    let bilingual = project.metadata.language == Language::IdEn;
    let title_id = card.title.trim().to_string();
    let title_en = if bilingual {
        setting_str(card, "title_en").filter(|s| !s.eq_ignore_ascii_case(&title_id)).unwrap_or("").to_string()
    } else {
        String::new()
    };
    let width_pt = rect[2] - rect[0];
    let mut lines = 0usize;
    if !title_id.is_empty() {
        lines += crate::executor::estimate_wrapped_lines(&title_id, width_pt, 10.0);
    }
    if !title_en.is_empty() {
        lines += crate::executor::estimate_wrapped_lines(&title_en, width_pt, 9.5);
    }
    let title_h = if lines == 0 { 0.0 } else { (lines as f64 * 14.0 + 10.0).max(24.0) };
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
    Ok(rect)
}

fn story_is_overset(host: &dyn CompileHost, sid: StoryId) -> bool {
    let Some(active) = host.doc() else {
        return false;
    };
    let cs = designcraft_compose::compose_story(&active.doc, sid, &Default::default());
    cs.overset_at.is_some()
}

fn current_page_index(host: &dyn CompileHost) -> usize {
    host.doc().map(|d| d.doc.page_count().saturating_sub(1)).unwrap_or(0)
}

fn document_margins(host: &dyn CompileHost) -> Margins {
    host.doc()
        .and_then(|d| d.doc.pages().last().map(|(_, _, p)| p.margins))
        .unwrap_or_else(|| Margins::uniform(54.0))
}

fn thread_overset_table(host: &mut dyn CompileHost, sid: StoryId, first_fid: ItemId, doc_margins: Margins) -> Result<(usize, ItemId), Fault> {
    let mut last_fid = first_fid;
    let start_page = current_page_index(host);
    let mut last_spread = host.doc().and_then(|d| d.doc.page_loc(start_page).map(|(si, _)| si)).unwrap_or(0);

    for after_idx in (start_page..).take(50) {
        if !story_is_overset(host, sid) {
            break;
        }
        host.run("layout.pages.insert", json!({"after": after_idx, "count": 1}))
            .map_err(|e| format!("thread.pages.insert: {e}"))?;
        let cur_page_idx = after_idx + 1;

        if let Some(session) = host.session_mut() {
            session
                .edit(|doc, _| {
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
                    Ok(Value::Null)
                })
                .map_err(|e| format!("thread.margins: {e}"))?;
        }

        let Some((si, margin_rect)) = host.doc().and_then(|d| {
            let (si, pi) = d.doc.page_loc(cur_page_idx)?;
            let pg = d.doc.spreads.get(si)?.pages.get(pi)?;
            Some((si, pg.margin_rect()))
        }) else {
            break;
        };

        let res = host
            .run(
                "text.thread",
                json!({
                    "from": last_fid.0,
                    "spread": si,
                    "rect": [margin_rect.x0, margin_rect.y0, margin_rect.x1, margin_rect.y1],
                    "autoflow": false,
                }),
            )
            .map_err(|e| format!("text.thread: {e}"))?;
        let Some(new_fid) = res.get("id").and_then(Value::as_u64).map(ItemId) else {
            break;
        };
        last_fid = new_fid;
        last_spread = si;
    }

    Ok((last_spread, last_fid))
}

fn emit_bilingual_notes(
    host: &mut dyn CompileHost,
    project: &OpenedProject,
    notes: &[TableNoteItem],
    spread: usize,
    fn_rect: [f64; 4],
) -> Result<(), Fault> {
    if notes.is_empty() {
        return Ok(());
    }
    let bilingual = project.metadata.language == Language::IdEn;
    let max_label_len = notes.iter().map(|n| n.label.chars().count()).max().unwrap_or(6);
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

    for item in notes {
        push_note(&item.label, &item.colon, &item.content, item.is_italic);
        if bilingual && !item.is_italic {
            let (label_en, colon_en, content_en) = translate_note_item(item, project);
            push_note(&label_en, &colon_en, &content_en, true);
        }
    }

    let note_text = note_lines.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>().join("\n");
    let res = host
        .run(
            "frame.create",
            json!({
                "spread": {"kind": "doc", "index": spread},
                "rect": [fn_rect[0], fn_rect[1], fn_rect[2], fn_rect[1] + 60.0],
                "content": "text",
                "text": note_text,
                "caret": false,
            }),
        )
        .map_err(|e| format!("note.create: {e}"))?;

    let fn_sid = res.get("story").and_then(Value::as_u64);
    let fn_fid = res.get("id").and_then(Value::as_u64).map(ItemId);
    if let (Some(sid), Some(session)) = (fn_sid, host.session_mut()) {
        let tab_colon = TabStop { position: colon_pos, align: TabAlign::Left, leader: String::new(), align_on: String::new() };
        let tab_text = TabStop { position: text_pos, align: TabAlign::Left, leader: String::new(), align_on: String::new() };
        session
            .edit(|doc, _| {
                if let Some(story) = doc.story_mut(StoryId(sid)) {
                    for p in &mut story.paras {
                        p.para.left_indent = Some(text_pos);
                        p.para.first_line_indent = Some(-text_pos);
                        p.para.tabs = Some(vec![tab_colon.clone(), tab_text.clone()]);
                        p.para.space_after = Some(2.0);
                    }
                    let len = story.text.len();
                    story.format_chars(0..len, |f| f.over.size = Some(8.0));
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
                Ok(Value::Null)
            })
            .map_err(|e| format!("note.style: {e}"))?;

        let fit_note_h = session
            .active()
            .map(|a| {
                let cs = designcraft_compose::compose_story(&a.doc, StoryId(sid), &Default::default());
                (cs.frames.first().map(|f| f.content_height).unwrap_or(24.0) + 4.0).max(18.0)
            })
            .unwrap_or_else(|| (note_lines.len() as f64 * 16.0 + 8.0).max(20.0));
        if let Some(fid) = fn_fid {
            session
                .edit(|doc, _| {
                    if let Some(it) = doc.item_mut(fid) {
                        it.path = designcraft_geom::shapes::rectangle(Rect::new(fn_rect[0], fn_rect[1], fn_rect[2], fn_rect[1] + fit_note_h));
                    }
                    Ok(Value::Null)
                })
                .map_err(|e| format!("note.fit: {e}"))?;
        }
    }
    Ok(())
}

/// Renders a table card using an explicit `PubgenProfile` and optional add-on extensions.
pub(crate) fn emit_table_card_with_profile(
    host: &mut dyn CompileHost,
    project: &OpenedProject,
    card: &PublicationCard,
    bytes: &[u8],
    rich_profile: &pubgen_core::profiles::PubgenProfile,
    addon_ext: Option<&pubgen_core::addons::AddonProfileExtensions>,
) -> Result<(), Fault> {
    let profile_id = project.metadata.profile_id.as_str();
    let is_brs = profile_id == "bps_brs";
    let include_col_numbers = is_brs || profile_id == "bps_general_report" || rich_profile.table_styling.include_column_number_row;
    let footer_enabled = !is_brs && profile_id != "bps_general_report" && rich_profile.table_styling.include_table_footer;
    let raw_body_font = addon_ext
        .and_then(|e| e.paragraph_layout.as_ref())
        .and_then(|p| p.body_font.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if addon_ext.is_some() || rich_profile.id == profile_id {
                rich_profile.typography.body_font.as_str()
            } else {
                // Unmatched built-in profile fallback (for example `bps_brs` without its add-on)
                // avoids inheriting `bps_dda`'s `"Arial"` so outputs stay cross-platform deterministic.
                "Source Sans 3"
            }
        });
    let body_font = crate::executor::resolve_font_for_host(host, raw_body_font);
    let explicit_font_size = addon_ext.and_then(|e| e.paragraph_layout.as_ref()).and_then(|p| p.table_font_size_pt);
    let brs_gap_pt = addon_ext
        .and_then(|e| e.paragraph_layout.as_ref())
        .and_then(|p| p.table_gap_below_title_pt)
        .unwrap_or(4.0);

    let data = TableData::from_csv_bytes(bytes).map_err(|e| format!("card {}: {e}", card.id))?;
    let prepared = prepare_table(&data, project, include_col_numbers);
    let (spread, mut rect) = if addon_ext.is_some() {
        crate::executor::next_object_rect_pub(host, card.scope, 110.0)?
    } else {
        crate::executor::page_rect_pub(host, true)?
    };
    let page_margin_y1 = rect[3];
    let doc_margins = document_margins(host);

    if is_brs {
        rect = emit_brs_table_header(host, project, card, spread, rect)?;
        if (brs_gap_pt - 4.0).abs() > f64::EPSILON {
            rect[1] += brs_gap_pt - 4.0;
        }
    } else {
        rect = emit_dda_table_header(host, project, card, spread, rect, &body_font)?;
    }

    let bilingual = project.metadata.language == Language::IdEn;
    let note_reserve_h = if prepared.notes.is_empty() {
        0.0
    } else {
        (prepared.notes.len() as f64 * (if bilingual { 32.0 } else { 16.0 }) + 20.0).clamp(32.0, 160.0)
    };
    let max_table_h = if note_reserve_h > 0.0 && rect[3] - rect[1] > note_reserve_h + 40.0 {
        rect[3] - rect[1] - note_reserve_h
    } else {
        (rect[3] - rect[1]).max(40.0)
    };
    let table_rect = [rect[0], rect[1], rect[2], rect[1] + max_table_h];

    let created_frame = host
        .run("frame.create", json!({"spread": {"kind": "doc", "index": spread}, "rect": table_rect, "content": "text", "caret": true}))
        .map_err(|e| format!("frame.create: {e}"))?;
    let story_id_u64 = created_frame.get("story").and_then(Value::as_u64);
    let frame_id_u64 = created_frame.get("id").and_then(Value::as_u64);

    // `table.insert` takes `rows` as BODY rows and adds `headerRows` on top of it (`Table::new`).
    let total_rows = prepared.grid.len();
    let header_rows_for_insert = if total_rows > prepared.header_rows { prepared.header_rows } else { 0 };
    let body_rows_for_insert = total_rows.saturating_sub(header_rows_for_insert).max(1);
    let insert_params = json!({"rows": body_rows_for_insert, "cols": prepared.columns, "headerRows": header_rows_for_insert});
    let created = host.run("table.insert", insert_params).map_err(|e| format!("table.insert: {e}"))?;
    let table_id = created.get("table").cloned().ok_or_else(|| format!("table.insert: no table id for card {}", card.id))?;
    let table_id_u64 = table_id.as_u64();

    for (r, row) in prepared.grid.iter().enumerate() {
        for (c, text) in row.iter().enumerate() {
            if text.trim().is_empty() {
                continue;
            }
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

    if let (Some(sid), Some(tid), Some(session)) = (story_id_u64, table_id_u64, host.session_mut()) {
        // Apply merges directly on the doc table so `headerRows` and multi-level spans stay consistent.
        session
            .edit(|doc, _| {
                if let Some(story) = doc.story_mut(StoryId(sid))
                    && let Some(t_arc) = story.tables.get_mut(&tid)
                {
                    let t = std::sync::Arc::make_mut(t_arc);
                    for &(r0, r1, c0, c1) in &prepared.merges {
                        if r1 < t.nrows() && c1 < t.ncols()
                            && let Err(err) = t.merge(CellRange { r0, c0, r1, c1 })
                        {
                            return Err(designcraft_engine::EngineError::Other(format!("table.merge: {err}")));
                        }
                    }
                    story.rev += 1;
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("table.merge: {e}"))?;

        let explicit_theme = setting_str(card, "table_theme")
            .or_else(|| setting_str(card, "theme"))
            .and_then(parse_table_color_theme);
        let has_explicit_theme = explicit_theme.is_some();
        let horizontal_rules_only = !has_explicit_theme && !is_brs && rich_profile.table_styling.horizontal_rules_only;
        let theme = explicit_theme
            .or_else(|| {
                (!rich_profile.table_styling.default_theme_palette.trim().is_empty())
                    .then_some(rich_profile.table_styling.default_theme_palette.as_str())
                    .and_then(parse_table_color_theme)
            })
            .unwrap_or_else(|| if is_brs { TableColorTheme::brs6() } else { TableColorTheme::new("#FFCB56", "#FFE9A9") });

        let (hf_sw, rn_sw, hdr_txt_sw, mut odd_sw, mut even_sw) = if horizontal_rules_only {
            (String::new(), String::new(), None, None, None)
        } else {
            let hf = ensure_swatch(session, &theme.header_footer).map_err(|e| Fault::from(format!("table.style: {e}")))?;
            let rn = ensure_swatch(session, &theme.row_number).map_err(|e| Fault::from(format!("table.style: {e}")))?;
            let ht = match theme.header_text_color.as_deref() {
                Some(col) => Some(ensure_swatch(session, col).map_err(|e| Fault::from(format!("table.style: {e}")))?),
                None => None,
            };
            let odd = match theme.data_odd_fill.as_deref() {
                Some(col) => Some(ensure_swatch(session, col).map_err(|e| Fault::from(format!("table.style: {e}")))?),
                None => None,
            };
            let even = match theme.data_even_fill.as_deref() {
                Some(col) => Some(ensure_swatch(session, col).map_err(|e| Fault::from(format!("table.style: {e}")))?),
                None => None,
            };
            (hf, rn, ht, odd, even)
        };
        if !rich_profile.table_styling.alternating_row_fills && !has_explicit_theme {
            odd_sw = None;
            even_sw = None;
        }

        let style_spec = StyleSpec {
            header_rows: prepared.header_rows,
            has_col_numbers: prepared.has_col_numbers,
            footer_enabled,
            is_brs,
            body_font: &body_font,
            header_swatch: &hf_sw,
            col_num_swatch: &rn_sw,
            header_text_swatch: hdr_txt_sw.as_deref(),
            odd_swatch: odd_sw.as_deref(),
            even_swatch: even_sw.as_deref(),
            font_size_delta: theme.font_size_delta,
            explicit_font_size,
        };
        session
            .edit(|doc, _| {
                if !doc.styles.table.iter().any(|s| s.name == "Horizontal Rules") {
                    doc.styles_mut().table.push(designcraft_doc::TableStyle {
                        name: "Horizontal Rules".to_string(),
                        border: Some(CellStroke::none()),
                        ..designcraft_doc::TableStyle::default()
                    });
                }
                if let Some(story) = doc.story_mut(StoryId(sid))
                    && let Some(t) = story.tables.get_mut(&tid)
                {
                    style_table_doc(std::sync::Arc::make_mut(t), &style_spec);
                    story.rev += 1;
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("table.style: {e}"))?;

        // Measure composed table height and shrink the frame to fit, then thread any overset pages.
        let fit_h = session
            .active()
            .map(|a| {
                let cs = designcraft_compose::compose_story(&a.doc, StoryId(sid), &Default::default());
                let measured = cs.frames.first().and_then(|f| f.tables.first().map(|t| t.rect.height()).or(Some(f.content_height)));
                if let Some(th) = measured {
                    (th + 4.0).min(max_table_h).max(40.0)
                } else {
                    (total_rows as f64 * 24.0 + 24.0).min(max_table_h).max(40.0)
                }
            })
            .unwrap_or(max_table_h);

        if let Some(fid) = frame_id_u64 {
            session
                .edit(|doc, _| {
                    if let Some(it) = doc.item_mut(ItemId(fid)) {
                        it.path = designcraft_geom::shapes::rectangle(Rect::new(rect[0], rect[1], rect[2], rect[1] + fit_h));
                    }
                    Ok(Value::Null)
                })
                .map_err(|e| format!("table.fit: {e}"))?;
        }
    }

    let (mut note_spread, mut note_y0, mut note_x0, mut note_x1) = (spread, rect[1] + max_table_h + 8.0, rect[0], rect[2]);
    if let (Some(sid), Some(fid)) = (story_id_u64, frame_id_u64) {
        let (last_spread, last_fid) = thread_overset_table(host, StoryId(sid), ItemId(fid), doc_margins)?;
        note_spread = last_spread;
        if let Some(session) = host.session_mut() {
            let mut shrink_last: Option<Rect> = None;
            if let Some(active) = session.active() {
                let cs = designcraft_compose::compose_story(&active.doc, StoryId(sid), &Default::default());
                if let Some(it) = active.doc.item(last_fid) {
                    let b = it.bounds();
                    note_x0 = b.x0;
                    note_x1 = b.x1;
                    let table_bottom = cs
                        .frames
                        .last()
                        .and_then(|lf| lf.tables.last().map(|t| t.rect.y1))
                        .unwrap_or_else(|| cs.frames.last().map(|lf| b.y0 + lf.content_height).unwrap_or(b.y1));
                    note_y0 = table_bottom + 8.0;
                    if last_fid != ItemId(fid) {
                        let new_y1 = (table_bottom + 4.0).max(b.y0 + 24.0).min(b.y1);
                        shrink_last = Some(Rect::new(b.x0, b.y0, b.x1, new_y1));
                    }
                }
            }
            if let Some(new_rect) = shrink_last {
                session
                    .edit(|doc, _| {
                        if let Some(it) = doc.item_mut(last_fid) {
                            it.path = designcraft_geom::shapes::rectangle(new_rect);
                        }
                        Ok(Value::Null)
                    })
                    .map_err(|e| format!("table.fit_last: {e}"))?;
            }
        }
    }

    if !prepared.notes.is_empty() {
        let fn_y1 = (note_y0 + 60.0).min(page_margin_y1.max(note_y0 + 24.0));
        emit_bilingual_notes(host, project, &prepared.notes, note_spread, [note_x0, note_y0, note_x1, fn_y1])?;
    }

    Ok(crate::executor::clear_selection_pub(host)?)
}
