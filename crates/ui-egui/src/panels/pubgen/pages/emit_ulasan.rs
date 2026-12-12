//! Ulasan / editorial review chapter and front-matter narrative page emitters.

use super::generate::{PageGenCounts, PageTarget, RowCtx, apply_page_margins, resolve_en_rtf_file};
use super::{
    DesignApp, PUBGEN_EN_UNTRANSLATED_LABEL, PubgenState, TOC_NARRATIVE_STYLE, Value, compute_signature_placement, execute_page_from_rtf,
    frame_with_font_and_style, frame_with_font_full, harmonize_signatory_block, italicize_page_stories, italicize_story, json, place_catalog_image,
    resolve_catalog_related_file, set_en_frame_label, split_chapter_title, story_is_overset, story_of_frame, tag_page_title,
};

fn build_en_chapter_header(st: &PubgenState, row: &RowCtx<'_>, title_line: &str) -> String {
    let format_with_chapter = |raw: &str| {
        let t = raw.trim();
        if t.to_lowercase().starts_with("chapter") {
            t.to_string()
        } else if !row.num_val.is_empty() {
            format!("Chapter {} {t}", row.num_val)
        } else {
            t.to_string()
        }
    };
    if !row.clean_en_title.is_empty() {
        format_with_chapter(row.clean_en_title)
    } else if !row.title_en_val.is_empty() {
        row.title_en_val.to_string()
    } else if let Some(en) = st.translations.get(row.title_val.trim()).map(String::as_str).filter(|s| !s.is_empty()) {
        format_with_chapter(en)
    } else {
        format!("Chapter {} {title_line}", row.num_val)
    }
}

fn emit_bilingual_chapter_headers(
    app: &mut DesignApp,
    st: &PubgenState,
    row: &RowCtx<'_>,
    target: &PageTarget,
    ch_line: &str,
    title_line: &str,
) -> f64 {
    let margin = target.margin;
    let spread_idx = target.spread_idx;
    let mut header_y = margin.y0;
    if !ch_line.is_empty() {
        frame_with_font_full(
            app,
            spread_idx,
            [margin.x0, header_y, margin.x1, header_y + 36.0],
            ch_line,
            crate::dock::pubgen::helpers::FrameFontSpec { family: "Arial Black", style: None, size: 24.0, para_style: None },
        );
        header_y += 40.0;
    }
    if !title_line.is_empty() {
        frame_with_font_full(
            app,
            spread_idx,
            [margin.x0, header_y, margin.x1, header_y + 32.0],
            title_line,
            crate::dock::pubgen::helpers::FrameFontSpec { family: "Arial Black", style: None, size: 20.0, para_style: Some(TOC_NARRATIVE_STYLE) },
        );
        header_y += 36.0;
    }
    let en_header_text = build_en_chapter_header(st, row, title_line);
    if !en_header_text.is_empty() {
        if let Some(sid) = frame_with_font_full(
            app,
            spread_idx,
            [margin.x0, header_y, margin.x1, header_y + 28.0],
            &en_header_text,
            crate::dock::pubgen::helpers::FrameFontSpec { family: "Arial", style: Some("Bold Italic"), size: 15.0, para_style: None },
        ) {
            let _ = app.session.edit(|doc, _| {
                let frames = doc.story(designcraft_doc::StoryId(sid)).map(|s| s.frames.clone()).unwrap_or_default();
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
    if header_y > margin.y0 { header_y - margin.y0 } else { 0.0 }
}

fn place_rtf_into_frame(app: &mut DesignApp, fid: u64, rtf_path: &std::path::Path) -> Option<(Option<u64>, bool)> {
    let res = app.run(
        "file.place",
        json!({
            "path": rtf_path.to_string_lossy(),
            "frame": fid,
            "autoflow": false,
        }),
    );
    if let Err(e) = &res {
        eprintln!("pubgen ai: EN body place failed: {e}");
        return None;
    }
    let val = res.ok()?;
    let story_id = val.get("story").and_then(Value::as_u64);
    let sid = story_id.map(designcraft_doc::StoryId);
    let overset = val.get("overset").and_then(Value::as_bool).unwrap_or(false) || sid.is_some_and(|s| story_is_overset(app, s));
    Some((story_id, overset))
}

fn place_bilingual_right_column(
    app: &mut DesignApp,
    st: &PubgenState,
    fid: u64,
    file_val: &str,
    resolved_en_rtf: Option<&std::path::Path>,
    counts: &mut PageGenCounts,
) -> (Option<u64>, bool) {
    if let Some(en_rtf_file) = resolved_en_rtf {
        if let Some((sid, over)) = place_rtf_into_frame(app, fid, en_rtf_file) {
            counts.inserted_rtfs = counts.inserted_rtfs.saturating_add(1);
            return (sid, over);
        }
        return (None, false);
    }

    if !file_val.is_empty()
        && let Some(rtf_file) = resolve_catalog_related_file(&st.card1_path, file_val, "rtf")
        && let Some((sid, over)) = place_rtf_into_frame(app, fid, &rtf_file)
    {
        counts.inserted_rtfs = counts.inserted_rtfs.saturating_add(1);
        set_en_frame_label(app, fid, PUBGEN_EN_UNTRANSLATED_LABEL);
        return (sid, over);
    }

    let mut en_story_id = None;
    let _ = app.session.edit(|doc, _| {
        let story_id = doc.item(designcraft_doc::ItemId(fid)).and_then(|it| it.text_frame()).map(|tf| tf.story);
        if let Some(sid) = story_id
            && let Some(story) = doc.story_mut(sid)
        {
            story.replace(0..story.len(), "REVIEW\n\n");
            en_story_id = Some(sid.0);
        }
        Ok(serde_json::Value::Null)
    });
    set_en_frame_label(app, fid, PUBGEN_EN_UNTRANSLATED_LABEL);
    (en_story_id, false)
}

fn thread_column_step(app: &mut DesignApp, cur_fid: &mut Option<u64>, spread_idx: usize, rect: [f64; 4]) -> bool {
    let Some(prev_fid) = *cur_fid else {
        return false;
    };
    let res = app.run(
        "text.thread",
        json!({
            "from": prev_fid,
            "spread": spread_idx,
            "rect": rect,
            "autoflow": false,
        }),
    );
    if let Err(e) = &res {
        eprintln!("pubgen ai: EN body place failed: {e}");
        return false;
    }
    if let Ok(val) = res {
        *cur_fid = val.get("to").and_then(Value::as_u64);
        let sid = val.get("story").and_then(Value::as_u64).map(designcraft_doc::StoryId);
        val.get("overset").and_then(Value::as_bool).unwrap_or(false) || sid.is_some_and(|s| story_is_overset(app, s))
    } else {
        false
    }
}

fn emit_bilingual_two_col_review(
    app: &mut DesignApp,
    st: &PubgenState,
    row: &RowCtx<'_>,
    target: &PageTarget,
    doc_margins: designcraft_doc::Margins,
    counts: &mut PageGenCounts,
) {
    let (ch_line, title_line) = split_chapter_title(row.clean_id_title, row.num_val);
    let resolved_en_rtf = if !row.is_preface { resolve_en_rtf_file(st, row.file_val, row.file_en_val, false) } else { None };
    let header_h = emit_bilingual_chapter_headers(app, st, row, target, &ch_line, &title_line);

    let margin = target.margin;
    let spread_idx = target.spread_idx;
    let gutter = 14.17; // 5 mm
    let total_w = (margin.x1 - margin.x0).max(40.0);
    let col_w = ((total_w - gutter) / 2.0).max(10.0);
    let left_rect = [margin.x0, margin.y0 + header_h, margin.x0 + col_w, margin.y1];
    let right_rect = [margin.x0 + col_w + gutter, margin.y0 + header_h, margin.x1, margin.y1];

    let left_fid = app
        .run("frame.create", json!({"spread": spread_idx, "rect": left_rect, "content": "text", "caret": false}))
        .ok()
        .and_then(|res| res.get("id").and_then(Value::as_u64));
    let right_fid = app
        .run("frame.create", json!({"spread": spread_idx, "rect": right_rect, "content": "text", "caret": false}))
        .ok()
        .and_then(|res| res.get("id").and_then(Value::as_u64));

    let mut cur_left_fid = left_fid;
    let mut cur_right_fid = right_fid;
    let mut id_over = false;

    if let Some(fid) = left_fid
        && !row.file_val.is_empty()
        && let Some(rtf_file) = resolve_catalog_related_file(&st.card1_path, row.file_val, "rtf")
        && let Some((_, over)) = place_rtf_into_frame(app, fid, &rtf_file)
    {
        id_over = over;
        counts.inserted_rtfs = counts.inserted_rtfs.saturating_add(1);
    }

    let (mut en_story_id, mut en_over) = if let Some(fid) = right_fid {
        place_bilingual_right_column(app, st, fid, row.file_val, resolved_en_rtf.as_deref(), counts)
    } else {
        (None, false)
    };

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
        apply_page_margins(app, new_page_idx, doc_margins);

        let (new_margin, new_spread_idx) = app
            .session
            .active()
            .and_then(|a| {
                let (si, pi) = a.doc.page_loc(new_page_idx)?;
                Some((a.doc.spreads.get(si)?.pages.get(pi)?.margin_rect(), si))
            })
            .unwrap_or((margin, spread_idx));

        let new_total_w = (new_margin.x1 - new_margin.x0).max(40.0);
        let new_col_w = ((new_total_w - gutter) / 2.0).max(10.0);
        let new_left_rect = [new_margin.x0, new_margin.y0, new_margin.x0 + new_col_w, new_margin.y1];
        let new_right_rect = [new_margin.x0 + new_col_w + gutter, new_margin.y0, new_margin.x1, new_margin.y1];

        id_over = if id_over { thread_column_step(app, &mut cur_left_fid, new_spread_idx, new_left_rect) } else { false };
        en_over = if en_over { thread_column_step(app, &mut cur_right_fid, new_spread_idx, new_right_rect) } else { false };
        counts.generated = counts.generated.saturating_add(1);
    }

    if let Some(sid) = en_story_id {
        italicize_story(app, sid);
    }
}

fn emit_sequential_front_matter_en_spread(
    app: &mut DesignApp,
    st: &PubgenState,
    row: &RowCtx<'_>,
    target: &PageTarget,
    doc_margins: designcraft_doc::Margins,
    counts: &mut PageGenCounts,
) {
    if !(st.bilingual_output || row.is_preface_card) || row.has_chapter_prefix {
        return;
    }
    let Some(en_rtf_file) = resolve_en_rtf_file(st, row.file_val, row.file_en_val, false) else {
        return;
    };

    let en_title_line = if !row.clean_en_title.is_empty() {
        row.clean_en_title.to_string()
    } else if row.is_preface_card {
        "Preface".to_string()
    } else {
        st.translations.get(row.title_val.trim()).map(String::as_str).filter(|s| !s.is_empty()).unwrap_or(row.clean_id_title).to_string()
    };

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
        .unwrap_or((target.margin, target.spread_idx));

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
    let img1_rect = [en_margin.x0, en_margin.y0 + mh * 0.35, en_margin.x0 + mw * 0.35, en_margin.y0 + mh * 0.85];
    if place_catalog_image(app, st, row.raw_row, "image1", en_spread_idx, img1_rect, "boundingBox").is_some() {
        counts.inserted_images = counts.inserted_images.saturating_add(1);
    }

    crate::canvas::go_to_page(app, en_page_idx);
    let rtf_rect = [en_margin.x0, en_margin.y0 + 44.0, en_margin.x1, en_margin.y1];
    let created_fid = app
        .run("frame.create", json!({"spread": en_spread_idx, "rect": rtf_rect, "content": "text", "caret": false}))
        .ok()
        .and_then(|res| res.get("id").and_then(Value::as_u64));

    let mut placed_en_rtf_fid: Option<u64> = None;
    if let Some(fid) = created_fid {
        let _ = app.run("selection.set", json!({"ids": [fid]}));
        let mut st_copy = st.clone();
        if execute_page_from_rtf(app, &mut st_copy, &en_rtf_file.to_string_lossy()).is_ok() {
            counts.inserted_rtfs = counts.inserted_rtfs.saturating_add(1);
            placed_en_rtf_fid = Some(fid);
            harmonize_signatory_block(app, fid, en_margin);
        }
    }
    let end_page = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(en_page_idx);
    italicize_page_stories(app, en_page_idx, end_page);

    let default_img2_rect = [en_margin.x1 - mw * 0.35, en_margin.y0 + mh * 0.72, en_margin.x1 - mw * 0.05, en_margin.y0 + mh * 0.82];
    let (target_spread, img2_rect) = placed_en_rtf_fid
        .map(|fid| compute_signature_placement(app, fid, default_img2_rect, en_spread_idx, en_margin))
        .unwrap_or((en_spread_idx, default_img2_rect));
    if place_catalog_image(app, st, row.raw_row, "image2", target_spread, img2_rect, "none").is_some() {
        counts.inserted_images = counts.inserted_images.saturating_add(1);
    }

    counts.generated = counts.generated.saturating_add(1);
}

fn emit_single_lang_ulasan_or_front_matter(
    app: &mut DesignApp,
    st: &PubgenState,
    row: &RowCtx<'_>,
    target: &PageTarget,
    doc_margins: designcraft_doc::Margins,
    counts: &mut PageGenCounts,
) {
    let (ch_line, title_line) = split_chapter_title(row.clean_id_title, row.num_val);
    let margin = target.margin;
    let spread_idx = target.spread_idx;
    let has_header = row.has_chapter_prefix || !row.clean_id_title.is_empty();
    let header_h = if row.has_chapter_prefix {
        90.0
    } else if !row.clean_id_title.is_empty() {
        44.0
    } else {
        0.0
    };

    if row.has_chapter_prefix {
        if !ch_line.is_empty() {
            frame_with_font_and_style(app, spread_idx, [margin.x0, margin.y0, margin.x1, margin.y0 + 36.0], &ch_line, "Arial Black", 24.0, None);
        }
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
    } else if !row.clean_id_title.is_empty() {
        let title_text = if row.type_val.eq_ignore_ascii_case("Note") { row.clean_id_title.to_string() } else { row.clean_id_title.to_uppercase() };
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
    if !row.has_chapter_prefix {
        let img1_rect = [margin.x0, margin.y0 + mh * 0.35, margin.x0 + mw * 0.35, margin.y0 + mh * 0.85];
        if place_catalog_image(app, st, row.raw_row, "image1", spread_idx, img1_rect, "boundingBox").is_some() {
            counts.inserted_images = counts.inserted_images.saturating_add(1);
        }
    }

    let mut placed_rtf_fid: Option<u64> = None;
    if !row.file_val.is_empty()
        && let Some(rtf_file) = resolve_catalog_related_file(&st.card1_path, row.file_val, "rtf")
    {
        let cur_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
        crate::canvas::go_to_page(app, cur_page_idx);
        let rtf_rect = [margin.x0, margin.y0 + header_h, margin.x1, margin.y1];
        if let Some(fid) = app
            .run("frame.create", json!({"spread": spread_idx, "rect": rtf_rect, "content": "text", "caret": false}))
            .ok()
            .and_then(|res| res.get("id").and_then(Value::as_u64))
        {
            let _ = app.run("selection.set", json!({"ids": [fid]}));
            let mut st_copy = st.clone();
            if execute_page_from_rtf(app, &mut st_copy, &rtf_file.to_string_lossy()).is_ok() {
                counts.inserted_rtfs = counts.inserted_rtfs.saturating_add(1);
                placed_rtf_fid = Some(fid);
                if !row.has_chapter_prefix {
                    harmonize_signatory_block(app, fid, margin);
                    if !has_header && let Some(sid) = story_of_frame(app, fid) {
                        tag_page_title(app, sid, TOC_NARRATIVE_STYLE);
                    }
                }
            }
        }
    }

    if !row.has_chapter_prefix {
        let default_img2_rect = [margin.x1 - mw * 0.35, margin.y0 + mh * 0.72, margin.x1 - mw * 0.05, margin.y0 + mh * 0.82];
        let (target_spread, img2_rect) = placed_rtf_fid
            .map(|fid| compute_signature_placement(app, fid, default_img2_rect, spread_idx, margin))
            .unwrap_or((spread_idx, default_img2_rect));
        if place_catalog_image(app, st, row.raw_row, "image2", target_spread, img2_rect, "none").is_some() {
            counts.inserted_images = counts.inserted_images.saturating_add(1);
        }
    }

    emit_sequential_front_matter_en_spread(app, st, row, target, doc_margins, counts);
}

pub(super) fn emit_ulasan_or_narrative_row(
    app: &mut DesignApp,
    st: &PubgenState,
    row: &RowCtx<'_>,
    target: &PageTarget,
    doc_margins: designcraft_doc::Margins,
    counts: &mut PageGenCounts,
) {
    if st.bilingual_output && row.has_chapter_prefix {
        emit_bilingual_two_col_review(app, st, row, target, doc_margins, counts);
    } else {
        emit_single_lang_ulasan_or_front_matter(app, st, row, target, doc_margins, counts);
    }
}
