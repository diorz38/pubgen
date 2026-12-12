//! Preset table / generic page layout emitters (presets 0..=5) and CSV auto-table insertion.

use super::generate::{PageGenCounts, PageTarget, RowCtx, insert_table_from_csv_file};
use super::{
    DesignApp, PubgenState, Value, estimate_text_width, excel, format_table_page_subtitle, frame_with_font_full, frame_with_style,
    frame_with_style_info, json, locale,
};

fn format_table_type_label(st: &PubgenState, row: &RowCtx<'_>, is_table: bool, is_bilingual_table: bool) -> (String, bool) {
    if is_bilingual_table {
        (format!("Tabel{}Table", designcraft_doc::story::FORCED_LINE_BREAK), true)
    } else if is_table {
        (if st.locale == locale::Locale::En { "Table".to_string() } else { "Tabel".to_string() }, false)
    } else {
        (row.type_val.to_string(), false)
    }
}

fn format_table_num_label(row: &RowCtx<'_>, is_table: bool, has_subtitle: bool) -> String {
    if is_table {
        let raw = excel::format_table_number(row.num_val, row.file_val);
        if has_subtitle || raw.split('.').count() >= 3 { crate::dock::pubgen::toc::normalize_toc_number(&raw) } else { raw }
    } else {
        row.num_val.to_string()
    }
}

fn set_item_label(app: &mut DesignApp, fid: designcraft_doc::ItemId, label: &str) {
    let label_owned = label.to_string();
    let _ = app.session.edit(|doc, _| {
        if let Some(it) = doc.item_mut(fid) {
            it.label = label_owned.clone();
        }
        Ok(serde_json::Value::Null)
    });
}

fn emit_table_title_column(app: &mut DesignApp, st: &PubgenState, row: &RowCtx<'_>, spread_idx: usize, rect: [f64; 4], is_table: bool) {
    if row.title_val.is_empty() {
        return;
    }
    let (id_t, en_t_opt) = excel::split_and_harmonize_table_title(row.title_val, (!row.title_en_val.is_empty()).then_some(row.title_en_val));
    let id_t = if is_table { crate::dock::pubgen::toc::strip_tablepage_title_prefix(&id_t, row.num_val, row.type_val).to_string() } else { id_t };
    let en_t_opt = match en_t_opt {
        Some(en) => Some(if is_table { crate::dock::pubgen::toc::strip_tablepage_title_prefix(&en, row.num_val, "Table").to_string() } else { en }),
        None if st.bilingual_output => st
            .translations
            .get(id_t.trim())
            .or_else(|| st.translations.get(row.title_val.trim()))
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .map(|en| {
                if is_table { crate::dock::pubgen::toc::strip_tablepage_title_prefix(en, row.num_val, "Table").to_string() } else { en.to_string() }
            }),
        None => None,
    };

    let is_landscape = excel::is_table_sheet_landscape(row.file_val);
    let toc_style_name = if is_landscape { designcraft_doc::story::BASIC_PARAGRAPH } else { &st.toc_style };
    let init_rect = [rect[0], rect[1], rect[2], rect[1] + 140.0];
    let created_frame = if let Some(en_t) = en_t_opt {
        let full_title = format!("{id_t}{}{en_t}", designcraft_doc::story::FORCED_LINE_BREAK);
        if let Some((story, fid)) = frame_with_style_info(app, spread_idx, init_rect, &full_title, toc_style_name) {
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
        frame_with_style_info(app, spread_idx, init_rect, &id_t, toc_style_name).map(|(_, fid)| fid)
    };

    if let Some(fid) = created_frame {
        set_item_label(app, fid, "#slot:text:table_title");
        let _ = app.run("object.fit", json!({"mode": "fitFrameToContent", "axis": "height", "ids": [fid.0]}));
        let row_y0 = rect[1];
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
        let _ = app.run("object.textFrameOptions", json!({"autoSize": "heightOnly", "autoSizeReference": "topLeft", "ids": [fid.0]}));
    }
}

fn emit_preset_1_equal_cols(app: &mut DesignApp, st: &PubgenState, row: &RowCtx<'_>, target: &PageTarget, subtitle_offset: f64, is_table: bool) {
    let margin = target.margin;
    let spread_idx = target.spread_idx;
    let gutter = 12.0;
    let total_w = (margin.x1 - margin.x0).max(120.0);
    let col_w = (total_w - 2.0 * gutter).max(60.0) / 3.0;
    let c1_x0 = margin.x0;
    let c1_x1 = c1_x0 + col_w;
    let c2_x0 = c1_x1 + gutter;
    let c2_x1 = c2_x0 + col_w;
    let c3_x0 = c2_x1 + gutter;
    let c3_x1 = margin.x1;
    let row_y0 = margin.y0 + subtitle_offset;
    let row_y1 = row_y0 + 60.0;
    let is_bilingual_table = is_table && (st.bilingual_output || row.title_val.contains(" / ") || !row.title_en_val.is_empty());

    if !row.type_val.is_empty() || is_table {
        let (formatted_type, italic_second) = format_table_type_label(st, row, is_table, is_bilingual_table);
        if let Ok(res) = app.run(
            "frame.create",
            json!({"spread": spread_idx, "rect": [c1_x0, row_y0, c1_x1, row_y1], "content": "text", "text": formatted_type, "caret": false}),
        ) {
            if let Some(id) = res.get("id").and_then(Value::as_u64) {
                set_item_label(app, designcraft_doc::ItemId(id), "#slot:text:table_type");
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

    let formatted_num = format_table_num_label(row, is_table, subtitle_offset > 0.0);
    if !formatted_num.is_empty()
        && let Ok(res) = app.run(
            "frame.create",
            json!({"spread": spread_idx, "rect": [c2_x0, row_y0, c2_x1, row_y1], "content": "text", "text": formatted_num, "caret": false}),
        )
        && let Some(id) = res.get("id").and_then(Value::as_u64)
    {
        set_item_label(app, designcraft_doc::ItemId(id), "#slot:text:table_num");
        let _ = app.run("object.fit", json!({"mode": "fitFrameToContent", "axis": "height", "ids": [id]}));
    }

    emit_table_title_column(app, st, row, spread_idx, [c3_x0, row_y0, c3_x1, row_y1], is_table);
}

fn emit_preset_default_tight_cols(
    app: &mut DesignApp,
    st: &PubgenState,
    row: &RowCtx<'_>,
    target: &PageTarget,
    subtitle_offset: f64,
    is_table: bool,
) {
    let margin = target.margin;
    let spread_idx = target.spread_idx;
    let gutter = 8.0;
    let end_space = 20.0;
    let row_y0 = margin.y0 + subtitle_offset;
    let row_y1 = row_y0 + 60.0;
    let mut cur_x = margin.x0;
    let is_bilingual_table = is_table && (st.bilingual_output || row.title_val.contains(" / ") || !row.title_en_val.is_empty());

    if !row.type_val.is_empty() || is_table {
        let (formatted_type, italic_second) = format_table_type_label(st, row, is_table, is_bilingual_table);
        let c1_w = estimate_text_width(if italic_second { "Table" } else { &formatted_type }, false);
        let c1_x0 = cur_x;
        let c1_x1 = (c1_x0 + c1_w).min(margin.x1 - 100.0);
        cur_x = c1_x1 + gutter;

        if let Ok(res) = app.run(
            "frame.create",
            json!({"spread": spread_idx, "rect": [c1_x0, row_y0, c1_x1, row_y1], "content": "text", "text": formatted_type, "caret": false}),
        ) {
            if let Some(id) = res.get("id").and_then(Value::as_u64) {
                set_item_label(app, designcraft_doc::ItemId(id), "#slot:text:table_type");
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

    let formatted_num = format_table_num_label(row, is_table, subtitle_offset > 0.0);
    if !formatted_num.is_empty() {
        let c2_w = estimate_text_width(&formatted_num, false);
        let c2_x0 = cur_x;
        let c2_x1 = (c2_x0 + c2_w).min(margin.x1 - 60.0);
        cur_x = c2_x1 + gutter;

        if let Ok(res) = app.run(
            "frame.create",
            json!({"spread": spread_idx, "rect": [c2_x0, row_y0, c2_x1, row_y1], "content": "text", "text": formatted_num, "caret": false}),
        ) && let Some(id) = res.get("id").and_then(Value::as_u64)
        {
            set_item_label(app, designcraft_doc::ItemId(id), "#slot:text:table_num");
        }
    }

    let c3_x0 = cur_x;
    let c3_x1 = (margin.x1 - end_space).max(c3_x0 + 40.0).min(margin.x1);
    emit_table_title_column(app, st, row, spread_idx, [c3_x0, row_y0, c3_x1, row_y1], is_table);
}

fn emit_simple_preset(app: &mut DesignApp, st: &PubgenState, row: &RowCtx<'_>, target: &PageTarget) {
    let margin = target.margin;
    let spread_idx = target.spread_idx;
    match st.card1_preset {
        2 => {
            if !row.type_val.is_empty() {
                let _ = app.run(
                    "frame.create",
                    json!({"spread": spread_idx, "rect": [margin.x0, margin.y0, margin.x1, margin.y0 + 22.0], "content": "text", "text": row.type_val.to_uppercase(), "caret": false}),
                );
            }
            if !row.num_val.is_empty() {
                let _ = app.run(
                    "frame.create",
                    json!({"spread": spread_idx, "rect": [margin.x0, margin.y0 + 26.0, margin.x1, margin.y0 + 86.0], "content": "text", "text": row.num_val, "caret": false}),
                );
            }
            if !row.title_val.is_empty() {
                frame_with_style(app, spread_idx, [margin.x0, margin.y0 + 92.0, margin.x1, margin.y0 + 200.0], row.title_val, &st.toc_style);
            }
        }
        3 => {
            let _ = app.run(
                "frame.create",
                json!({"spread": spread_idx, "rect": [margin.x0, margin.y0, margin.x1, margin.y0 + 6.0], "content": "unassigned"}),
            );
            if !row.num_val.is_empty() {
                let _ = app.run(
                    "frame.create",
                    json!({"spread": spread_idx, "rect": [margin.x1 - 80.0, margin.y0 + 16.0, margin.x1, margin.y0 + 56.0], "content": "text", "text": row.num_val, "caret": false}),
                );
            }
            if !row.type_val.is_empty() {
                let _ = app.run(
                    "frame.create",
                    json!({"spread": spread_idx, "rect": [margin.x0, margin.y0 + 16.0, margin.x1 - 90.0, margin.y0 + 36.0], "content": "text", "text": row.type_val.to_uppercase(), "caret": false}),
                );
            }
            if !row.title_val.is_empty() {
                frame_with_style(app, spread_idx, [margin.x0, margin.y0 + 40.0, margin.x1 - 90.0, margin.y0 + 110.0], row.title_val, &st.toc_style);
            }
        }
        4 => {
            if !row.num_val.is_empty() {
                let _ = app.run(
                    "frame.create",
                    json!({"spread": spread_idx, "rect": [margin.x0, margin.y0 + 60.0, margin.x1, margin.y0 + 110.0], "content": "text", "text": row.num_val, "caret": false}),
                );
            }
            if !row.title_val.is_empty() {
                frame_with_style(app, spread_idx, [margin.x0, margin.y0 + 120.0, margin.x1, margin.y0 + 200.0], row.title_val, &st.toc_style);
            }
        }
        5 => {
            let parts: Vec<&str> = [row.type_val, row.num_val, row.title_val].into_iter().filter(|s| !s.is_empty()).collect();
            let line = parts.join(" ");
            if !line.is_empty() {
                frame_with_style(app, spread_idx, [margin.x0, margin.y0, margin.x1, margin.y0 + 40.0], &line, &st.toc_style);
            }
        }
        _ => {}
    }
}

pub(super) fn emit_preset_table_row(
    app: &mut DesignApp,
    st: &PubgenState,
    row: &RowCtx<'_>,
    target: &PageTarget,
    doc_margins: designcraft_doc::Margins,
    counts: &mut PageGenCounts,
) {
    let is_table = row.type_val.eq_ignore_ascii_case("tabel")
        || row.type_val.eq_ignore_ascii_case("table")
        || excel::is_table_sheet_name(row.file_val)
        || row.title_val.contains(" / ");

    let subtitle_info = if is_table && !row.section_val.is_empty() {
        format_table_page_subtitle(row.section_val, (!row.section_en_val.is_empty()).then_some(row.section_en_val))
    } else {
        None
    };

    let subtitle_offset = if let Some((ref sub_text, slash_idx_opt)) = subtitle_info {
        let sub_rect = [target.margin.x0, target.margin.y0, target.margin.x1, target.margin.y0 + 18.0];
        if let Some(story) = frame_with_font_full(
            app,
            target.spread_idx,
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
            locale::italicize_ranges_style(app, story, sub_text, &[(slash_idx, sub_text.chars().count())], "Bold Italic");
        }
        26.0
    } else {
        0.0
    };

    match st.card1_preset {
        1 => emit_preset_1_equal_cols(app, st, row, target, subtitle_offset, is_table),
        2..=5 => emit_simple_preset(app, st, row, target),
        _ => emit_preset_default_tight_cols(app, st, row, target, subtitle_offset, is_table),
    }

    if st.card1_auto_insert_tables && !row.file_val.is_empty() {
        let dir = std::path::Path::new(&st.card1_path).parent().unwrap_or(std::path::Path::new("."));
        let candidates =
            [dir.join(row.file_val), dir.join(format!("{}.csv", row.file_val)), dir.join(format!("{}.csv", excel::sanitize_filename(row.file_val)))];
        if let Some(tbl_file) = candidates.into_iter().find(|p| p.is_file()) {
            let cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
            if insert_table_from_csv_file(app, st, &tbl_file, row.theme_val, row.table_footer_override, cur_page_idx, doc_margins) {
                counts.inserted_tables = counts.inserted_tables.saturating_add(1);
            }
        }
    }
}
