#[allow(clippy::wildcard_imports)]
use super::*;

pub(crate) fn ensure_brs_heading_styles(app: &mut DesignApp, font: &str) {
    let _ = app.run("list.define", json!({"name": "BRS", "continueAcrossStories": true}));

    // BRS accent for Title / Heading 1 / Heading 2, as a document swatch (char fills name one).
    let accent = app
        .session
        .edit(|doc, _| {
            let name = ensure_swatch(doc, "#f68839");
            // Swatch lookup is case-sensitive: keep the document's exact spelling.
            let exact = doc.swatches.iter().find(|s| s.name.eq_ignore_ascii_case(&name)).map(|s| s.name.clone()).unwrap_or(name);
            Ok(serde_json::Value::String(exact))
        })
        .ok()
        .and_then(|v| v.as_str().map(str::to_string));
    let heading_chars = |size: f64| {
        let mut chars = json!({
            "fontFamily": font,
            "fontStyle": "Bold",
            "size": size
        });
        if let Some(fill) = &accent {
            chars["fill"] = json!(fill);
        }
        chars
    };

    let h1_params = json!({
        "name": "Heading 1",
        "chars": heading_chars(13.0),
        "para": {
            "listType": "numbers",
            "listName": "BRS",
            "listLevel": 1,
            "numberExpression": "^#.^t",
            "restartNumbers": true,
            "restartAfterLevel": 0,
            "spaceBefore": 12.0,
            "spaceAfter": 4.0
        }
    });
    if app.run("style.paragraph.edit", h1_params.clone()).is_err() {
        let _ = app.run("style.paragraph.create", h1_params);
    }

    let h2_params = json!({
        "name": "Heading 2",
        "chars": heading_chars(11.0),
        "para": {
            "listType": "numbers",
            "listName": "BRS",
            "listLevel": 2,
            "numberExpression": "^1.^#.^t",
            "restartNumbers": true,
            "restartAfterLevel": 0,
            "spaceBefore": 8.0,
            "spaceAfter": 3.0
        }
    });
    if app.run("style.paragraph.edit", h2_params.clone()).is_err() {
        let _ = app.run("style.paragraph.create", h2_params);
    }

    let title_params = json!({
        "name": "Title",
        "chars": heading_chars(14.5),
        "para": {
            "spaceBefore": 0.0,
            "spaceAfter": 6.0
        }
    });
    if app.run("style.paragraph.edit", title_params.clone()).is_err() {
        let _ = app.run("style.paragraph.create", title_params);
    }
}

/// General-report counterpart of [`ensure_brs_heading_styles`]: the same Title / Heading 1 /
/// Heading 2 definitions, with black text instead of the BRS orange accent.
pub(crate) fn ensure_general_report_heading_styles(app: &mut DesignApp, font: &str) {
    let _ = app.run("list.define", json!({"name": "BRS", "continueAcrossStories": true}));

    let heading_chars = |size: f64| {
        json!({
            "fontFamily": font,
            "fontStyle": "Bold",
            "size": size,
            "fill": "[Black]"
        })
    };

    let h1_params = json!({
        "name": "Heading 1",
        "chars": heading_chars(13.0),
        "para": {
            "listType": "numbers",
            "listName": "BRS",
            "listLevel": 1,
            "numberExpression": "^#.^t",
            "restartNumbers": true,
            "restartAfterLevel": 0,
            "spaceBefore": 12.0,
            "spaceAfter": 4.0
        }
    });
    if app.run("style.paragraph.edit", h1_params.clone()).is_err() {
        let _ = app.run("style.paragraph.create", h1_params);
    }

    let h2_params = json!({
        "name": "Heading 2",
        "chars": heading_chars(11.0),
        "para": {
            "listType": "numbers",
            "listName": "BRS",
            "listLevel": 2,
            "numberExpression": "^1.^#.^t",
            "restartNumbers": true,
            "restartAfterLevel": 0,
            "spaceBefore": 8.0,
            "spaceAfter": 3.0
        }
    });
    if app.run("style.paragraph.edit", h2_params.clone()).is_err() {
        let _ = app.run("style.paragraph.create", h2_params);
    }

    let title_params = json!({
        "name": "Title",
        "chars": heading_chars(14.5),
        "para": {
            "spaceBefore": 0.0,
            "spaceAfter": 6.0
        }
    });
    if app.run("style.paragraph.edit", title_params.clone()).is_err() {
        let _ = app.run("style.paragraph.create", title_params);
    }
}

/// Which narrative heading a paragraph is, for the generated BRS / general-report pages.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NarrativeHeading {
    Title,
    H1,
    H2,
}

/// Paragraph ranges of the narrative headings in `story`: an explicit heading paragraph style, or
/// the short-heading heuristics the BRS narrative sheets rely on. `bab_titles` also treats a short
/// paragraph that starts with "Bab XX" as a chapter Title, for worksheets whose narrative came from
/// a source that did not carry the paragraph style.
fn narrative_heading_targets(story: &designcraft_doc::story::Story, bab_titles: bool) -> Vec<(usize, usize, NarrativeHeading)> {
    let mut styling_targets: Vec<(usize, usize, NarrativeHeading)> = Vec::new();
    let para_ranges = story.para_ranges();
    for (i, p) in story.paras.iter().enumerate() {
        let Some(r) = para_ranges.get(i) else { continue };
        let Some(raw) = story.text.get(r.clone()) else { continue };
        let p_text = raw.trim();
        if p_text.is_empty() {
            continue;
        }

        let is_short_heading = p_text.len() <= 60 && !p_text.ends_with('.');

        let is_title = p.style.eq_ignore_ascii_case("Title")
            || (is_short_heading && (p_text.starts_with("A. ") || p_text.starts_with("B. ") || p_text.starts_with("C. ")))
            || (bab_titles && !p_text.ends_with('.') && bab_title_parts(p_text).is_some());

        let is_h1 = p.style.eq_ignore_ascii_case("Heading 1")
            || (is_short_heading
                && (p_text == "Nilai Tukar Petani (NTP)"
                    || p_text.starts_with("Indeks Harga yang Diterima")
                    || p_text.starts_with("NTP Menurut Subsektor")
                    || p_text.starts_with("Perbandingan NTP")
                    || p_text.starts_with("Nilai Tukar Usaha Petani")));

        let is_h2 = p.style.eq_ignore_ascii_case("Heading 2")
            || (is_short_heading
                && (p_text.starts_with("Indeks Harga yang Dibayar")
                    || p_text.starts_with("NTP Tanaman Pangan")
                    || p_text.starts_with("NTP Tanaman Hortikultura")
                    || p_text.starts_with("NTP Tanaman Perkebunan")
                    || p_text.starts_with("NTP Peternakan")
                    || p_text.starts_with("NTP Perikanan")));

        if is_title {
            styling_targets.push((r.start, r.end, NarrativeHeading::Title));
        } else if is_h1 {
            styling_targets.push((r.start, r.end, NarrativeHeading::H1));
        } else if is_h2 {
            styling_targets.push((r.start, r.end, NarrativeHeading::H2));
        }
    }
    styling_targets
}

/// Splits a chapter heading that starts with "Bab"/"BAB"/"bab" and a chapter token into the prefix
/// as written and whatever follows it. A chapter token is 1-3 digits or a Roman numeral, optionally
/// followed by '.', ':' or '-'. `"BAB 01 Pemerintahan"` -> `("BAB 01", "Pemerintahan")`;
/// `"BAB 01"` -> `("BAB 01", "")`; `None` when the text is not such a heading.
pub(super) fn bab_title_parts(text: &str) -> Option<(String, String)> {
    let trimmed = text.trim();
    if !trimmed.get(..3).is_some_and(|head| head.eq_ignore_ascii_case("bab")) {
        return None;
    }
    let after_bab = trimmed.get(3..)?;
    let lead_ws = after_bab.len().saturating_sub(after_bab.trim_start().len());
    if lead_ws == 0 {
        return None;
    }
    let token_start = after_bab.get(lead_ws..)?;
    let mut token_len = 0usize;
    let mut digits = 0usize;
    for (i, c) in token_start.char_indices() {
        if !c.is_ascii_digit() {
            break;
        }
        digits = digits.saturating_add(1);
        if digits > 3 {
            return None;
        }
        token_len = i.saturating_add(c.len_utf8());
    }
    if digits == 0 {
        for (i, c) in token_start.char_indices() {
            if matches!(c, 'I' | 'V' | 'X' | 'L' | 'C' | 'D' | 'M' | 'i' | 'v' | 'x' | 'l' | 'c' | 'd' | 'm') {
                token_len = i.saturating_add(c.len_utf8());
            } else {
                break;
            }
        }
    }
    if token_len == 0 {
        return None;
    }
    let after_token = token_start.get(token_len..)?;
    // The token must end the heading or sit behind a separator: "Babel 01" and "BAB 01A" are not
    // chapter headings.
    if let Some(next) = after_token.chars().next()
        && !next.is_whitespace()
        && !matches!(next, '.' | ':' | '-' | '\u{2013}' | '\u{2014}' | ',')
    {
        return None;
    }
    let prefix_end = 3usize.saturating_add(lead_ws).saturating_add(token_len);
    let prefix = trimmed.get(..prefix_end)?.trim_end().to_string();
    let rest =
        after_token.trim_start().trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ':' | '-' | '\u{2013}' | '\u{2014}' | ','));
    Some((prefix, rest.trim_end().to_string()))
}

/// `("BAB 01", "Pemerintahan")` for `"BAB 01 Pemerintahan"`; `None` when there is no title after
/// the chapter token, so the paragraph does not need a second line.
pub(super) fn split_bab_title(text: &str) -> Option<(String, String)> {
    let (prefix, rest) = bab_title_parts(text)?;
    if rest.is_empty() { None } else { Some((prefix, rest)) }
}

pub(crate) fn format_brs_narrative_story(app: &mut DesignApp, fid: u64, font: &str) {
    let Some(active) = app.session.active() else { return };
    let Some(it) = active.doc.item(designcraft_doc::ItemId(fid)) else { return };
    let Some(tf) = it.text_frame() else { return };
    let sid = tf.story;
    let Some(story) = active.doc.story(sid) else { return };

    let story_len = story.text.len();
    if story_len == 0 {
        return;
    }

    // Default font Lato, body/narrative 12pt with 15pt leading
    let _ = app.run("text.select", json!({"story": sid.0, "anchor": 0, "focus": story_len}));
    let _ = app.run("type.char", json!({"fontFamily": font, "size": 12.0, "leading": {"kind": "points", "value": 15.0}}));

    // Inspect paragraphs and determine styling without holding borrow during app.run
    let styling_targets = {
        let Some(active) = app.session.active() else { return };
        let Some(story) = active.doc.story(sid) else { return };
        narrative_heading_targets(story, false)
    };

    for (start, end, h_kind) in styling_targets {
        let _ = app.run("text.select", json!({"story": sid.0, "anchor": start, "focus": end}));
        match h_kind {
            NarrativeHeading::Title => {
                let _ = app.run("style.paragraph.apply", json!({"name": "Title"}));
                let _ = app.run("type.char", json!({"fontFamily": font, "fontStyle": "Bold", "size": 14.5}));
            }
            NarrativeHeading::H1 => {
                let _ = app.run("style.paragraph.apply", json!({"name": "Heading 1"}));
                let _ = app.run("type.char", json!({"fontFamily": font, "fontStyle": "Bold", "size": 13.0}));
            }
            NarrativeHeading::H2 => {
                let _ = app.run("style.paragraph.apply", json!({"name": "Heading 2"}));
                let _ = app.run("type.char", json!({"fontFamily": font, "fontStyle": "Bold", "size": 11.0}));
            }
        }
    }
}

/// General-report variant of [`format_brs_narrative_story`]: black heading text, and a Title that
/// begins with "Bab XX" becomes a two-line, centred page title ("BAB 01" / the rest).
pub(crate) fn format_general_report_narrative_story(app: &mut DesignApp, fid: u64, font: &str) {
    let Some(active) = app.session.active() else { return };
    let Some(it) = active.doc.item(designcraft_doc::ItemId(fid)) else { return };
    let Some(tf) = it.text_frame() else { return };
    let sid = tf.story;
    let Some(story) = active.doc.story(sid) else { return };
    if story.text.is_empty() {
        return;
    }

    // Body/narrative text: 12pt on 15pt leading, black.
    let _ = app.run("text.select", json!({"story": sid.0, "anchor": 0, "focus": story.text.len()}));
    let _ = app.run("type.char", json!({"fontFamily": font, "size": 12.0, "leading": {"kind": "points", "value": 15.0}, "fill": "[Black]"}));

    // Title paragraphs that start with "Bab XX": break each into "BAB XX" and the title after it.
    // A split inserts a paragraph, so remember where each second line ends up: it belongs to the
    // same page title and must carry the Title style even when the source paragraph was plain.
    let (title_splits, continuation_indices): (Vec<(usize, String)>, Vec<usize>) = {
        let Some(active) = app.session.active() else { return };
        let Some(story) = active.doc.story(sid) else { return };
        let para_ranges = story.para_ranges();
        let mut splits: Vec<(usize, usize, String)> = Vec::new();
        for (start, end, kind) in narrative_heading_targets(story, true) {
            if kind != NarrativeHeading::Title {
                continue;
            }
            let Some(text) = story.text.get(start..end) else { continue };
            let Some((prefix, rest)) = split_bab_title(text) else { continue };
            let Some(index) = para_ranges.iter().position(|r| r.start == start) else { continue };
            splits.push((index, start, format!("{prefix}\n{rest}")));
        }
        splits.sort_by_key(|(index, _, _)| *index);
        // Each earlier split inserts one paragraph, so the prefix of split k sits at
        // old_index + k and its second line directly after it.
        let continuations = splits.iter().enumerate().map(|(k, (index, _, _))| index.saturating_add(k).saturating_add(1)).collect();
        let splits = splits.into_iter().map(|(_, start, replacement)| (start, replacement)).collect();
        (splits, continuations)
    };

    if !title_splits.is_empty() {
        let _ = app.session.edit(|doc, _| {
            if let Some(story) = doc.story_mut(sid) {
                // The last paragraph first, so the earlier byte offsets stay valid.
                for (start, replacement) in title_splits.iter().rev() {
                    let Some(tail) = story.text.get(*start..) else { continue };
                    let end = tail.find('\n').map_or(story.text.len(), |i| start.saturating_add(i));
                    story.replace(*start..end, replacement);
                }
            }
            Ok(serde_json::Value::Null)
        });
    }

    // Style the paragraphs of the rewritten story. Centring happens afterwards: a split line that
    // inherited a plain paragraph style only becomes a Title during this pass, so its alignment can
    // only be recognised once the style is on the paragraph.
    let styling_targets = {
        let Some(active) = app.session.active() else { return };
        let Some(story) = active.doc.story(sid) else { return };
        let mut targets = narrative_heading_targets(story, true);
        let para_ranges = story.para_ranges();
        for index in continuation_indices {
            let Some(range) = para_ranges.get(index) else { continue };
            targets.retain(|(start, _, _)| *start != range.start);
            targets.push((range.start, range.end, NarrativeHeading::Title));
        }
        targets.sort_by_key(|(start, _, _)| *start);
        targets
    };

    for (start, end, h_kind) in styling_targets {
        let _ = app.run("text.select", json!({"story": sid.0, "anchor": start, "focus": end}));
        match h_kind {
            NarrativeHeading::Title => {
                let _ = app.run("style.paragraph.apply", json!({"name": "Title"}));
                let _ = app.run("type.char", json!({"fontFamily": font, "fontStyle": "Bold", "size": 14.5, "fill": "[Black]"}));
            }
            NarrativeHeading::H1 => {
                let _ = app.run("style.paragraph.apply", json!({"name": "Heading 1"}));
                let _ = app.run("type.char", json!({"fontFamily": font, "fontStyle": "Bold", "size": 13.0, "fill": "[Black]"}));
            }
            NarrativeHeading::H2 => {
                let _ = app.run("style.paragraph.apply", json!({"name": "Heading 2"}));
                let _ = app.run("type.char", json!({"fontFamily": font, "fontStyle": "Bold", "size": 11.0, "fill": "[Black]"}));
            }
        }
    }

    // Centre both lines of every chapter title that starts with "Bab XX": the "BAB XX" line and the
    // title line below it.
    let centred: Vec<(usize, usize)> = {
        let Some(active) = app.session.active() else { return };
        let Some(story) = active.doc.story(sid) else { return };
        let para_ranges = story.para_ranges();
        let mut centred: Vec<(usize, usize)> = Vec::new();
        for (i, p) in story.paras.iter().enumerate() {
            let Some(r) = para_ranges.get(i) else { continue };
            let Some(text) = story.text.get(r.clone()) else { continue };
            if !p.style.eq_ignore_ascii_case("Title") || bab_title_parts(text).is_none() {
                continue;
            }
            centred.push((r.start, r.end));
            let next_i = i.saturating_add(1);
            if let Some(next) = para_ranges.get(next_i)
                && story.paras.get(next_i).is_some_and(|p| p.style.eq_ignore_ascii_case("Title"))
            {
                centred.push((next.start, next.end));
            }
        }
        centred
    };

    for (start, end) in centred {
        let _ = app.run("text.select", json!({"story": sid.0, "anchor": start, "focus": end}));
        let _ = app.run("type.alignCenter", json!({}));
    }
}

fn set_brs_page_margins(app: &mut DesignApp, page_idx: usize, margins: designcraft_doc::Margins) {
    let _ = app.session.edit(|doc, _| {
        if let Some((si, pi)) = doc.page_loc(page_idx)
            && let Some(sp) = doc.spreads.get_mut(si)
        {
            let sp = std::sync::Arc::make_mut(sp);
            if let Some(pg) = sp.pages.get_mut(pi) {
                pg.margins = margins;
                pg.local_margins = true;
            }
            sp.relayout();
        }
        Ok(Value::Null)
    });
}

pub(super) fn get_brs_page_metrics(app: &DesignApp, page_idx: usize) -> Result<(designcraft_geom::Rect, designcraft_geom::Rect, usize), String> {
    let active = app.session.active().ok_or("No active document")?;
    let (si, pi) = active.doc.page_loc(page_idx).ok_or_else(|| format!("Page {page_idx} not found"))?;
    let sp = active.doc.spreads.get(si).ok_or("Spread not found")?;
    let pg = sp.pages.get(pi).ok_or("Page not found")?;

    let page_bounds = pg.bounds();
    let (l_margin, r_margin) = pg.left_right_margins();

    let margin = designcraft_geom::Rect {
        x0: page_bounds.x0 + l_margin.max(36.0),
        y0: page_bounds.y0 + pg.margins.top.max(36.0),
        x1: page_bounds.x1 - r_margin.max(36.0),
        y1: page_bounds.y1 - pg.margins.bottom.max(36.0),
    };

    Ok((margin, page_bounds, si))
}

fn get_page_items_bottom(app: &DesignApp, page_idx: usize) -> Option<f64> {
    let active = app.session.active()?;
    let (si, pi) = active.doc.page_loc(page_idx)?;
    let sp = active.doc.spreads.get(si)?;
    let pg = sp.pages.get(pi)?;
    let pg_bounds = pg.bounds();

    let mut max_y = pg_bounds.y0;
    let mut found = false;
    for it in &sp.items {
        let b = it.bounds();
        if b.x0 >= pg_bounds.x0 && b.x1 <= pg_bounds.x1 + 10.0 && b.y1 > max_y {
            max_y = b.y1;
            found = true;
        }
    }
    if found { Some(max_y) } else { None }
}

fn shrink_frame_height(app: &mut DesignApp, fid: u64, x0: f64, y0: f64, x1: f64, y1: f64) {
    let _ = app.session.edit(|doc, _| {
        if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid)) {
            it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect { x0, y0, x1, y1 });
        }
        Ok(Value::Null)
    });
}

fn measure_frame_content_height(app: &DesignApp, fid: u64) -> Option<f64> {
    let active = app.session.active()?;
    let it = active.doc.item(designcraft_doc::ItemId(fid))?;
    let tf = it.text_frame()?;
    let cs = designcraft_compose::compose_story(&active.doc, tf.story, &Default::default());
    let cf = cs.frames.iter().find(|f| f.frame == designcraft_doc::ItemId(fid))?;
    Some(cf.content_height)
}

/// The narrative source of a catalog row.
///
/// RTF is the narrative format: it is the only one that carries the paragraph layout (alignment,
/// indents, spacing) the generator flows into the frame. A row that names an existing file wins —
/// that is how a staged `rtf/U1.rtf` resolves — and otherwise the row's stem is looked up as
/// `.rtf`, then `.docx` (a workbook may still link Word files), then `.md` for packages written
/// before narratives went back to RTF.
fn resolve_narrative_file(catalog_path: &str, file_val: &str) -> Option<std::path::PathBuf> {
    if file_val.trim().is_empty() {
        return None;
    }
    let stem = std::path::Path::new(file_val).file_stem().and_then(|stem| stem.to_str()).unwrap_or(file_val);
    ["rtf", "txt"]
        .iter()
        .find_map(|extension| resolve_catalog_related_file(catalog_path, file_val, extension))
        .or_else(|| ["rtf", "docx"].iter().find_map(|extension| resolve_catalog_related_file(catalog_path, stem, extension)))
        .or_else(|| ["md", "markdown"].iter().find_map(|extension| resolve_catalog_related_file(catalog_path, stem, extension)))
}

/// Size a freshly inserted table's columns from their content.
///
/// `table.convertFromText` gives every column the same width, which makes a BRS table unreadable:
/// the label column ("Kode", "Provinsi") is mostly a few characters wide, while the description
/// column carries long sub-sector names. Weight every column by the widest header/data cell it
/// holds, then share the table width out, keeping a legible minimum.
fn fit_brs_table_columns(app: &mut DesignApp, story_id: designcraft_doc::StoryId, matrix: &[Vec<String>], total_width: f64) {
    if total_width <= 60.0 {
        return;
    }
    let Some(table_id) = app.session.active().and_then(|active| active.doc.story(story_id)).and_then(|story| story.tables.keys().copied().next())
    else {
        return;
    };
    let cols = matrix.iter().map(Vec::len).max().unwrap_or(0);
    if cols < 2 {
        return;
    }
    // Header row first, then a sample of body rows: the longest cell in a column decides its room.
    let mut weights = vec![4.0_f64; cols];
    for row in matrix.iter().take(14) {
        for (index, cell) in row.iter().enumerate() {
            let Some(weight) = weights.get_mut(index) else {
                continue;
            };
            let chars = cell.trim().chars().count() as f64;
            *weight = weight.max(chars.clamp(3.0, 30.0));
        }
    }
    let sum: f64 = weights.iter().sum();
    if sum <= 0.0 {
        return;
    }
    let min_width = 42.0_f64.min(total_width / cols as f64);
    let mut widths: Vec<f64> = weights.iter().map(|weight| total_width * weight / sum).collect();
    // Pull too-narrow columns up to the minimum and take the difference from the widest ones.
    for _ in 0..2 {
        let mut deficit = 0.0_f64;
        for width in widths.iter_mut() {
            if *width < min_width {
                deficit += min_width - *width;
                *width = min_width;
            }
        }
        if deficit <= 0.0 {
            break;
        }
        let excess: f64 = widths.iter().map(|width| (width - min_width).max(0.0)).sum();
        if excess <= 0.0 {
            break;
        }
        for width in widths.iter_mut() {
            let share = (*width - min_width).max(0.0) / excess;
            *width -= deficit * share;
        }
    }
    for (col, width) in widths.iter().enumerate() {
        let _ = app.run("table.setColumnWidth", json!({"story": story_id.0, "table": table_id, "cols": [col, col], "width": width}));
    }
}

fn thread_overset_narrative(
    app: &mut DesignApp,
    cur_page_idx: &mut usize,
    first_fid: u64,
    doc_margins: designcraft_doc::Margins,
) -> Result<u64, String> {
    let mut last_fid = first_fid;
    let sid = {
        let active = app.session.active().ok_or("No active document")?;
        let it = active.doc.item(designcraft_doc::ItemId(first_fid)).ok_or("Frame not found")?;
        let tf = it.text_frame().ok_or("Not a text frame")?;
        tf.story
    };

    for _ in 0..50 {
        if !story_is_overset(app, sid) {
            break;
        }

        // 1. Insert 1 page immediately after cur_page_idx
        app.run("layout.pages.insert", json!({"after": *cur_page_idx, "count": 1}))?;
        *cur_page_idx += 1;

        // 2. Set margins of the newly inserted page to doc_margins
        set_brs_page_margins(app, *cur_page_idx, doc_margins);

        // 3. Get margin rectangle and spread index of the new page
        let (new_margin, _, new_spread_idx) = get_brs_page_metrics(app, *cur_page_idx)?;

        // 4. Thread from last_fid to a new frame spanning the margin area on the new page
        let thread_res = app.run(
            "text.thread",
            json!({
                "from": last_fid,
                "spread": new_spread_idx,
                "rect": [new_margin.x0, new_margin.y0, new_margin.x1, new_margin.y1],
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

    Ok(last_fid)
}

#[allow(clippy::cognitive_complexity)]
pub(super) fn execute_generate_pages_brs(
    app: &mut DesignApp,
    st: &PubgenState,
    slice: &[Vec<String>],
    doc_margins: designcraft_doc::Margins,
) -> Result<String, String> {
    let brs_font = st.body_font();
    let is_general = st.active_profile().id == "bps_general_report";
    if is_general {
        ensure_general_report_heading_styles(app, &brs_font);
    } else {
        ensure_brs_heading_styles(app, &brs_font);
    }

    let mut generated_count = 0usize;
    let mut inserted_tables_count = 0usize;
    let mut inserted_rtfs_count = 0usize;
    let mut inserted_images_count = 0usize;
    let mut vector_charts_count = 0usize;

    let (has_back_cover, active_pc) = {
        let active = app.session.active();
        let pc = active.as_ref().map(|s| s.doc.page_count()).unwrap_or(0);
        let bc = active.as_ref().and_then(|s| crate::dock::pubgen::covers::find_back_cover_page(&s.doc));
        (bc, pc)
    };

    let mut cur_page_idx = if let Some(bc_idx) = has_back_cover {
        app.run("layout.pages.insert", json!({"before": bc_idx, "count": 1}))?;
        bc_idx
    } else if active_pc > 0 && st.excel_had_cover {
        app.run("layout.pages.insert", json!({"after": active_pc.saturating_sub(1), "count": 1}))?;
        active_pc
    } else if active_pc > 0 {
        active_pc.saturating_sub(1)
    } else {
        app.run("layout.pages.insert", json!({"count": 1}))?;
        0
    };

    set_brs_page_margins(app, cur_page_idx, doc_margins);

    let (mut margin, _, mut spread_idx) = get_brs_page_metrics(app, cur_page_idx)?;
    let mut cur_y = margin.y0;
    let avail_h = (margin.y1 - margin.y0).max(100.0);
    let half_page_h = (avail_h * 0.48).clamp(280.0, 370.0);
    let gap = 12.0;

    let file_col = effective_col(st.card1_file_col, &st.card1_headers, &["file", "filename"], 3);
    let theme_col = effective_col(999, &st.card1_headers, &["theme", "themes", "table_theme", "color", "warna"], 999);

    for row in slice {
        let type_val = row.get(st.card1_type_col.min(2)).map(String::as_str).unwrap_or("").trim();
        let num_val = row.get(st.card1_num_col.min(2)).map(String::as_str).unwrap_or("").trim();
        let title_val = row.get(st.card1_title_col.min(2)).map(String::as_str).unwrap_or("").trim();
        let file_val = row.get(file_col).map(String::as_str).unwrap_or("").trim();
        let theme_val = row.get(theme_col).map(String::as_str).unwrap_or("").trim();

        let is_g_sheet = (file_val.to_uppercase().starts_with('G') && file_val.chars().nth(1).is_some_and(|c| c.is_ascii_digit()))
            || (num_val.to_uppercase().starts_with('G') && num_val.chars().nth(1).is_some_and(|c| c.is_ascii_digit()));
        if is_g_sheet && cur_y > margin.y0 + 1.0 {
            app.run("layout.pages.insert", json!({"after": cur_page_idx, "count": 1}))?;
            cur_page_idx += 1;
            set_brs_page_margins(app, cur_page_idx, doc_margins);
            let metrics = get_brs_page_metrics(app, cur_page_idx)?;
            margin = metrics.0;
            spread_idx = metrics.2;
            cur_y = margin.y0;
        }

        // A raster illustration is an image even when its caption starts with "Gambar", while
        // the bare "Gambar" type marks a vector chart whose file is a data CSV.
        let is_raster =
            file_val.to_lowercase().ends_with(".png") || file_val.to_lowercase().ends_with(".jpg") || file_val.to_lowercase().ends_with(".jpeg");
        let is_image = type_val.eq_ignore_ascii_case("image") || is_raster;
        let is_chart =
            !is_image && (is_chart_type(type_val) || type_val.eq_ignore_ascii_case("line") || title_val.to_lowercase().starts_with("gambar"));
        let is_table = type_val.eq_ignore_ascii_case("tabel") || type_val.eq_ignore_ascii_case("table") || excel::is_table_sheet_name(file_val);
        let is_narrative = !is_chart && !is_table && !is_image;

        if is_chart {
            // Check if chart fits in remaining page height
            if cur_y + half_page_h > margin.y1 {
                // Advance to next page
                app.run("layout.pages.insert", json!({"after": cur_page_idx, "count": 1}))?;
                cur_page_idx += 1;
                set_brs_page_margins(app, cur_page_idx, doc_margins);
                let metrics = get_brs_page_metrics(app, cur_page_idx)?;
                margin = metrics.0;
                spread_idx = metrics.2;
                cur_y = margin.y0;
            }

            let chart_margin = designcraft_geom::Rect { x0: margin.x0, y0: cur_y, x1: margin.x1, y1: cur_y + half_page_h };

            let mut rendered = false;
            let candidate = resolve_catalog_related_file(&st.card1_path, file_val, "csv");
            if let Some(csv_path) = candidate
                && let Ok(content) = std::fs::read_to_string(&csv_path)
            {
                let delim = detect_delimiter(&content);
                let grid = parse_csv_content_with_delim(&content, delim);
                let sheet_data = excel::ExcelSheetData { name: num_val.to_string(), grid, merges: Vec::new() };
                if let Some(mut chart_spec) = crate::dock::pubgen::charts::spec::parse_chart_spec(&sheet_data) {
                    chart_spec.include_data_table = true;
                    if let Ok((cats, vals)) = crate::dock::pubgen::charts::spec::extract_chart_data(&sheet_data, &chart_spec)
                        && let Ok(layout) =
                            crate::dock::pubgen::charts::layout::compute_layout(&chart_spec, &cats, &vals, chart_margin, st.bilingual_output)
                    {
                        let palette = if !theme_val.is_empty() { vec![theme_val.to_string()] } else { Vec::new() };
                        let _ = crate::dock::pubgen::charts::emitter::emit_chart(
                            &mut app.session,
                            spread_idx,
                            &chart_spec,
                            &layout,
                            &palette,
                            st.bilingual_output,
                            &brs_font,
                        );
                        rendered = true;
                        vector_charts_count = vector_charts_count.saturating_add(1);
                    }
                }
            }

            if !rendered {
                let chart_h = 240.0;
                let r = [margin.x0, cur_y, margin.x1, cur_y + chart_h];
                let label = if !title_val.is_empty() { title_val } else { "Grafik" };
                frame_with_font_and_style(app, spread_idx, r, label, &brs_font, 11.0, None);
            }

            let chart_bottom = get_page_items_bottom(app, cur_page_idx).unwrap_or(cur_y + half_page_h);
            cur_y = (chart_bottom + gap).min(margin.y1);
            generated_count = generated_count.saturating_add(1);
        } else if is_table {
            let mut matrix: Vec<Vec<String>> = Vec::new();
            let table_file = resolve_catalog_related_file(&st.card1_path, file_val, "csv");
            if let Some(ref tf) = table_file
                && let Ok(content) = std::fs::read_to_string(tf)
            {
                let delim = detect_delimiter(&content);
                matrix = parse_csv_content_with_delim(&content, delim);
                // Older packages stored the workbook grid as-is, so the table's caption row
                // ("Tabel 3 …") is still the first row here — the title frame drawn above the
                // table already shows it. Drop it so the title is not duplicated inside.
                let caption_row = matrix
                    .first()
                    .map(|first| {
                        let filled: Vec<&str> = first.iter().map(|cell| cell.trim()).filter(|cell| !cell.is_empty()).collect();
                        filled.len() == 1
                            && filled
                                .first()
                                .is_some_and(|text| text.to_lowercase().starts_with("tabel ") || text.to_lowercase().starts_with("table "))
                    })
                    .unwrap_or(false);
                if caption_row {
                    matrix.remove(0);
                }
                // Older packages also ship a two-row header. The table layout draws a grouped
                // header from a single row (`Group--Child`), so fold the sub-header row into it —
                // otherwise the child labels become the first data row.
                pubgen_core::excel::merge_multirow_table_header(&mut matrix);
            }

            let est_h = (matrix.len() as f64 * 18.0 + 50.0).clamp(100.0, avail_h);
            if cur_y + est_h > margin.y1 || (margin.y1 - cur_y < 120.0) {
                // Jump to next page
                app.run("layout.pages.insert", json!({"after": cur_page_idx, "count": 1}))?;
                cur_page_idx += 1;
                set_brs_page_margins(app, cur_page_idx, doc_margins);
                let metrics = get_brs_page_metrics(app, cur_page_idx)?;
                margin = metrics.0;
                spread_idx = metrics.2;
                cur_y = margin.y0;
            }

            // Draw subtitle if present (from subtitle row in sheet)
            let section_col = effective_col(999, &st.card1_headers, &["section", "subtitle", "subbab", "subjudul"], 999);
            let section_en_col =
                effective_col(999, &st.card1_headers, &["section_en", "sectionen", "subtitle_en", "subtitleen", "subbaben", "subjudulen"], 999);
            let section_val = row.get(section_col).map(String::as_str).unwrap_or("").trim();
            let section_en_val = row.get(section_en_col).map(String::as_str).unwrap_or("").trim();
            if !section_val.is_empty()
                && let Some((sub_text, slash_idx_opt)) =
                    format_table_page_subtitle(section_val, if section_en_val.is_empty() { None } else { Some(section_en_val) })
            {
                let sub_rect = [margin.x0, cur_y, margin.x1, cur_y + 18.0];
                if let Some(story) = frame_with_font_full(
                    app,
                    spread_idx,
                    sub_rect,
                    &sub_text,
                    crate::dock::pubgen::helpers::FrameFontSpec {
                        family: &brs_font,
                        style: Some("Bold"),
                        size: 10.5,
                        para_style: Some(designcraft_doc::story::BASIC_PARAGRAPH),
                    },
                ) && let Some(slash_idx) = slash_idx_opt
                {
                    let total_chars = sub_text.chars().count();
                    locale::italicize_ranges_style(app, story, &sub_text, &[(slash_idx, total_chars)], "Bold Italic");
                }
                cur_y += 24.0;
            }

            // Draw table title if present
            if !title_val.is_empty() {
                let full_title =
                    if !num_val.is_empty() && !title_val.to_lowercase().starts_with("tabel") && !title_val.to_lowercase().starts_with("table") {
                        let pfx = locale::table_prefix(Some(&st.active_profile()), st.locale);
                        format!("{pfx} {num_val}    {title_val}")
                    } else {
                        title_val.to_string()
                    };
                let title_h = 16.0;
                let title_rect = [margin.x0, cur_y, margin.x1, cur_y + title_h];
                if let Some(sid) = frame_with_font_full(
                    app,
                    spread_idx,
                    title_rect,
                    &full_title,
                    crate::dock::pubgen::helpers::FrameFontSpec { family: &brs_font, style: Some("Bold"), size: 10.5, para_style: None },
                ) {
                    // The general report keeps its table titles black; BRS tints them with the
                    // table's color theme.
                    let theme_hex = if is_general {
                        None
                    } else if !theme_val.is_empty() {
                        parse_table_color_theme(theme_val).map(|t| t.header_footer)
                    } else if let Some(override_th) = &st.card2_theme_override {
                        parse_table_color_theme(override_th).map(|t| t.header_footer)
                    } else {
                        None
                    };
                    if let Some(hex) = theme_hex.filter(|h| !h.is_empty()) {
                        let swatch_name = app
                            .session
                            .edit(|doc, _| Ok(serde_json::Value::String(ensure_swatch(doc, &hex))))
                            .ok()
                            .and_then(|v| v.as_str().map(|s| s.to_string()));
                        if let Some(swatch) = swatch_name {
                            let text_len = full_title.len() as u64;
                            let _ = app.run("text.select", json!({"story": sid, "anchor": 0, "focus": text_len}));
                            let _ = app.run("type.char", json!({"fill": swatch}));
                        }
                    }
                    if let Some(fid) =
                        app.session.active().and_then(|a| a.doc.story(designcraft_doc::StoryId(sid)).and_then(|s| s.frames.first().copied()))
                    {
                        let _ = app.run("object.textFrameOptions", json!({"autoSize": "heightOnly", "autoSizeReference": "topLeft", "ids": [fid.0]}));
                        let _ = app.run("object.fit", json!({"mode": "fitFrameToContent", "axis": "height", "ids": [fid.0]}));
                    }
                }
            }

            // Insert table
            if !matrix.is_empty() {
                let mut table_st = st.clone();
                table_st.card2_table_footer = false;
                table_st.bilingual_output = false;
                table_st.card2_col_numbers = true;
                if !theme_val.is_empty() {
                    table_st.card2_theme_override = Some(theme_val.to_string());
                }
                if let Ok(info) = execute_insert_table_matrix_info(app, &table_st, Some(&matrix), Some(cur_page_idx)) {
                    // Equal columns make a BRS table unreadable: the label column is always narrow
                    // and the description column needs the room, so size them from their content.
                    fit_brs_table_columns(app, info.story_id, &matrix, margin.x1 - margin.x0);
                    let added = thread_overset_table(app, &mut cur_page_idx, info.story_id, info.frame_id, doc_margins);
                    if added > 0 {
                        let metrics = get_brs_page_metrics(app, cur_page_idx)?;
                        margin = metrics.0;
                        spread_idx = metrics.2;
                    }
                    inserted_tables_count = inserted_tables_count.saturating_add(1);
                }
            }

            let tbl_bottom = get_page_items_bottom(app, cur_page_idx).unwrap_or(cur_y + est_h);
            cur_y = (tbl_bottom + gap).min(margin.y1);
            generated_count = generated_count.saturating_add(1);
        } else if is_narrative {
            let story_file = resolve_narrative_file(&st.card1_path, file_val);
            if margin.y1 - cur_y < 80.0 {
                // Jump to next page
                app.run("layout.pages.insert", json!({"after": cur_page_idx, "count": 1}))?;
                cur_page_idx += 1;
                set_brs_page_margins(app, cur_page_idx, doc_margins);
                let metrics = get_brs_page_metrics(app, cur_page_idx)?;
                margin = metrics.0;
                spread_idx = metrics.2;
                cur_y = margin.y0;
            }

            let target_rect = [margin.x0, cur_y, margin.x1, margin.y1];
            if let Ok(res) = app.run(
                "frame.create",
                json!({
                    "spread": spread_idx,
                    "rect": target_rect,
                    "content": "text",
                    "caret": false
                }),
            ) && let Some(fid) = res.get("id").and_then(Value::as_u64)
            {
                if let Some(ref rf) = story_file {
                    let _ = app.run(
                        "file.place",
                        json!({
                            "path": rf.to_string_lossy().to_string(),
                            "frame": fid,
                            "autoflow": false
                        }),
                    );
                    inserted_rtfs_count = inserted_rtfs_count.saturating_add(1);
                }

                if is_general {
                    format_general_report_narrative_story(app, fid, &brs_font);
                } else {
                    format_brs_narrative_story(app, fid, &brs_font);
                }

                // Thread overset text to subsequent pages if the content overflows!
                let last_fid = if let Ok(end_fid) = thread_overset_narrative(app, &mut cur_page_idx, fid, doc_margins) { end_fid } else { fid };

                // Refresh metrics for the page cur_page_idx ended up on
                let metrics = get_brs_page_metrics(app, cur_page_idx)?;
                margin = metrics.0;
                spread_idx = metrics.2;

                let top_y = if last_fid == fid { cur_y } else { margin.y0 };

                // Fit the last frame to its content height
                let _ = app.run("object.fit", json!({"mode": "fitFrameToContent", "axis": "height", "ids": [last_fid]}));
                if let Some(fit_h) = measure_frame_content_height(app, last_fid) {
                    let clamped_h = fit_h.min(margin.y1 - top_y);
                    shrink_frame_height(app, last_fid, margin.x0, top_y, margin.x1, top_y + clamped_h);
                }

                let frame_bottom = app
                    .session
                    .active()
                    .and_then(|a| a.doc.item(designcraft_doc::ItemId(last_fid)))
                    .and_then(|it| it.path.bounds())
                    .map(|b| b.y1)
                    .unwrap_or(top_y + 100.0);

                cur_y = frame_bottom.clamp(top_y, margin.y1) + gap;
                generated_count = generated_count.saturating_add(1);
            }
        } else if is_image {
            if margin.y1 - cur_y < 160.0 {
                // Jump to next page
                app.run("layout.pages.insert", json!({"after": cur_page_idx, "count": 1}))?;
                cur_page_idx += 1;
                set_brs_page_margins(app, cur_page_idx, doc_margins);
                let metrics = get_brs_page_metrics(app, cur_page_idx)?;
                margin = metrics.0;
                spread_idx = metrics.2;
                cur_y = margin.y0;
            }

            // The caption (T7): the translation memory's English title renders when the document is
            // bilingual, otherwise the catalogue's Indonesian title stands alone. The band at the
            // foot of the frame area keeps the caption out of the placed image.
            let caption = if st.bilingual_output {
                st.translations.get(title_val.trim()).map(String::as_str).filter(|en| !en.is_empty()).unwrap_or(title_val)
            } else {
                title_val
            };
            let caption_h = if caption.trim().is_empty() { 0.0 } else { 22.0 };
            let image_y1 = (margin.y1 - caption_h).max(cur_y + 100.0);

            let mut placed = false;
            if let Some(file_str) = Some(file_val).filter(|s| !s.is_empty())
                && let Some(img_file) = resolve_image_file(&st.card1_path, file_str, &["png", "jpg", "jpeg"])
            {
                let img_rect = [margin.x0, cur_y, margin.x1, image_y1];
                if let Ok(res) = app.run(
                    "frame.create",
                    json!({
                        "spread": spread_idx,
                        "rect": img_rect,
                        "content": "graphic",
                        "caret": false
                    }),
                ) && let Some(fid) = res.get("id").and_then(Value::as_u64)
                {
                    let _ = app.run("file.place", json!({"path": img_file.to_string_lossy().to_string(), "frame": fid}));
                    let _ = app.run("object.fit", json!({"mode": "fitProportionally", "ids": [fid]}));
                    let _ = app.run("object.fit", json!({"mode": "centerContent", "ids": [fid]}));
                    inserted_images_count = inserted_images_count.saturating_add(1);
                    placed = true;
                }
            }

            if placed && !caption.trim().is_empty() {
                let caption_rect = [margin.x0, image_y1, margin.x1, image_y1 + caption_h];
                frame_with_font_and_style(app, spread_idx, caption_rect, caption, &brs_font, 9.5, None);
            }

            cur_y = margin.y1;
            generated_count = generated_count.saturating_add(1);
        }
    }

    crate::dock::pubgen::covers::ensure_back_cover_at_end(app);

    Ok(format!(
        "Generated {generated_count} BRS objects ({inserted_tables_count} tables, {vector_charts_count} charts, {inserted_rtfs_count} narratives, {inserted_images_count} images)"
    ))
}
