//! Front, inside, and back cover layout generation, branding extraction, and contrast helpers.

use super::super::{CoverArtVals, DesignApp, PubgenState, Value, cover_art, ensure_swatch, json};
use super::brs_and_ai::{apply_ai_cover_front, apply_cover_map_overlay};
use super::{build_template_palette_overrides, resolve_cover_image, resolve_cover_theme_images};

pub(super) fn resolve_template_path(path: &str) -> Option<std::path::PathBuf> {
    let mut candidates = vec![path.to_string()];
    if let Some(rel) = path.strip_prefix("assets/templates/") {
        if let Some(addon_path) = super::super::addons::resolve_addon_template_path(rel) {
            return Some(std::path::PathBuf::from(addon_path));
        }
        candidates.push(format!("assets/addons/bps_dda/templates/{rel}"));
    } else if let Some(addon_path) = super::super::addons::resolve_addon_template_path(path) {
        return Some(std::path::PathBuf::from(addon_path));
    }
    let repo_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(std::path::Path::to_path_buf));
    for cand in candidates {
        let p = std::path::Path::new(&cand);
        if p.is_file() {
            return Some(p.to_path_buf());
        }
        let from_manifest = repo_root.join(&cand);
        if from_manifest.is_file() {
            return Some(from_manifest);
        }
        if let Some(ref dir) = exe_dir {
            let from_exe = dir.join(&cand);
            if from_exe.is_file() {
                return Some(from_exe);
            }
        }
    }
    None
}

fn convert_asset_id_to_grayscale_mode(
    doc: &mut designcraft_doc::Document,
    aid: designcraft_doc::AssetId,
    is_light: bool,
) -> Option<designcraft_doc::AssetId> {
    let asset = doc.assets.get(&aid)?.clone();
    let raw_bytes: Option<Vec<u8>> = if let Ok(bytes) = asset.data.load() {
        Some((*bytes).clone())
    } else if let Some(link) = &asset.link {
        std::fs::read(link).ok()
    } else {
        None
    };
    let bytes = raw_bytes?;
    let img = image::load_from_memory(&bytes).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    let mut out_img = image::RgbaImage::new(w, h);
    for (x, y, pixel) in rgba.enumerate_pixels() {
        let [r, g, b, a] = pixel.0;
        if a == 0 {
            out_img.put_pixel(x, y, image::Rgba([255, 255, 255, 0]));
            continue;
        }
        let luma = 0.299 * (r as f32) + 0.587 * (g as f32) + 0.114 * (b as f32);
        let val = if is_light {
            // Map [0.0, 1.0] to light grayscale range [215, 250] (high-key watermark)
            // ensuring all black text on top is 100% readable while preserving artwork details.
            let norm = luma / 255.0;
            (215.0 + norm * 35.0).round().clamp(0.0, 255.0) as u8
        } else {
            luma.round().clamp(0.0, 255.0) as u8
        };
        out_img.put_pixel(x, y, image::Rgba([val, val, val, a]));
    }
    let mut out_bytes = Vec::new();
    out_img.write_to(&mut std::io::Cursor::new(&mut out_bytes), image::ImageFormat::Png).ok()?;
    let new_aid = designcraft_doc::AssetId(doc.alloc());
    let prefix = if is_light { "light_gray" } else { "gray" };
    let new_asset = designcraft_doc::Asset {
        id: new_aid,
        name: format!("{}_{}.png", asset.name.trim_end_matches(".png").trim_end_matches(".jpg"), prefix),
        mime: "image/png".into(),
        link: None,
        link_fingerprint: None,
        data: designcraft_doc::AssetData::embedded(out_bytes),
        pixels: Some((w, h)),
        page: 0,
        pdf_crop: asset.pdf_crop,
        pdf_box: asset.pdf_box,
        ..Default::default()
    };
    doc.assets.insert(new_aid, std::sync::Arc::new(new_asset));
    Some(new_aid)
}

fn transform_inside_cover_item_shapes(
    it: &mut designcraft_doc::Item,
    text_stories: &mut Vec<designcraft_doc::StoryId>,
    graphics: &mut Vec<(designcraft_doc::ItemId, designcraft_doc::AssetId, bool)>,
) {
    let lbl = it.label.to_lowercase();
    let nm = it.name.to_lowercase();
    match &mut it.content {
        designcraft_doc::Content::Text(tf) => {
            it.fill = designcraft_doc::Fill::none();
            text_stories.push(tf.story);
        }
        designcraft_doc::Content::Graphic(g) => {
            it.fill = designcraft_doc::Fill::none();
            let is_ai_bg = lbl.contains("background") || lbl.contains("ai_preset") || nm.contains("background");
            graphics.push((it.id, g.asset, is_ai_bg));
        }
        designcraft_doc::Content::Group { items } => {
            it.fill = designcraft_doc::Fill::none();
            for sub in items.iter_mut() {
                let sub_item = std::sync::Arc::make_mut(sub);
                transform_inside_cover_item_shapes(sub_item, text_stories, graphics);
            }
        }
        designcraft_doc::Content::Unassigned => {
            let is_band = lbl.contains("accent") || lbl.contains("band") || nm.contains("band");
            if is_band {
                it.fill = designcraft_doc::Fill::none();
                it.stroke = designcraft_doc::Stroke::none();
            } else {
                it.fill = designcraft_doc::Fill::swatch("[Paper]");
                it.stroke = designcraft_doc::Stroke {
                    swatch: designcraft_color::swatch::BLACK.to_string(),
                    weight: 1.0,
                    kind: designcraft_doc::StrokeType::Solid,
                    align: designcraft_doc::StrokeAlign::Center,
                    cap: designcraft_doc::Cap::Butt,
                    join: designcraft_doc::Join::Miter,
                    miter_limit: 4.0,
                    ..designcraft_doc::Stroke::default()
                };
            }
            it.effects = designcraft_doc::Effects::default();
            it.opacity = 1.0;
            it.blend = designcraft_color::BlendMode::Normal;
        }
    }
}

pub fn execute_generate_inside_cover(app: &mut DesignApp) -> Result<(), String> {
    let before_ids: std::collections::HashSet<designcraft_doc::ItemId> = {
        let active = app.session.active().ok_or("No active document")?;
        active.doc.spreads.iter().flat_map(|sp| sp.items.iter().map(|it| it.id)).collect()
    };

    app.run("layout.pages.duplicateSpread", json!({ "spread": 0 })).map_err(|e| format!("Failed to duplicate cover spread: {e}"))?;

    let (inside_si, inside_pi) = {
        let active = app.session.active().ok_or("No active document")?;
        active.doc.page_loc(1).ok_or("Inside cover page missing")?
    };

    let _ = app.session.edit(|doc, _| {
        let mut text_stories = Vec::new();
        let mut graphics = Vec::new();

        if let Some(sp) = doc.spreads.get_mut(inside_si) {
            let sp = std::sync::Arc::make_mut(sp);
            if let Some(pg) = sp.pages.get_mut(inside_pi) {
                pg.margins = designcraft_doc::Margins::uniform(0.0);
                pg.local_margins = true;
            }

            for it in &mut sp.items {
                if before_ids.contains(&it.id) {
                    continue;
                }
                let it_mut = std::sync::Arc::make_mut(it);
                transform_inside_cover_item_shapes(it_mut, &mut text_stories, &mut graphics);
            }
            sp.relayout();
        }

        // Convert graphic assets to grayscale without borrowing spreads
        for (item_id, old_aid, is_ai_bg) in graphics {
            if let Some(new_aid) = convert_asset_id_to_grayscale_mode(doc, old_aid, is_ai_bg)
                && let Some(item) = doc.item_mut(item_id)
                && let designcraft_doc::Content::Graphic(g) = &mut item.content
            {
                g.asset = new_aid;
            }
        }

        for sid in text_stories {
            if let Some(story) = doc.story_mut(sid) {
                for r in &mut story.chars {
                    r.format.over.fill = Some(designcraft_color::swatch::BLACK.to_string());
                }
            }
        }

        Ok(Value::Null)
    });

    Ok(())
}

pub fn find_back_cover_page(doc: &designcraft_doc::Document) -> Option<usize> {
    fn item_is_back_cover(it: &designcraft_doc::Item, doc: &designcraft_doc::Document) -> bool {
        if it.label.contains("back_cover")
            || it.name.contains("back_cover")
            || it.label.contains("_back")
            || it.name.contains("_back")
            || it.label.contains("contact_header")
            || it.name.contains("contact_header")
        {
            return true;
        }
        if let designcraft_doc::Content::Graphic(g) = &it.content
            && doc
                .assets
                .get(&g.asset)
                .map(|a| a.name.contains("data_cerdas") || a.link.as_deref().map(|l| l.contains("data_cerdas")).unwrap_or(false))
                .unwrap_or(false)
        {
            return true;
        }
        if let designcraft_doc::Content::Group { items } = &it.content {
            return items.iter().any(|sub| item_is_back_cover(sub, doc));
        }
        false
    }

    for (si, sp) in doc.spreads.iter().enumerate() {
        for it in &sp.items {
            if item_is_back_cover(it, doc) {
                let pi = sp.page_at_x(it.bounds().center().x).unwrap_or(0);
                let first = doc.first_page_of_spread(si);
                return Some(first + pi);
            }
        }
    }
    None
}

pub fn ensure_back_cover_at_end(app: &mut DesignApp) {
    let (back_page, total) = {
        let Some(active) = app.session.active() else { return };
        let total = active.doc.page_count();
        let back_page = find_back_cover_page(&active.doc);
        (back_page, total)
    };
    if let Some(bp) = back_page
        && total > 0
        && bp != total - 1
    {
        let _ = app.run("layout.pages.move", json!({ "from": bp, "to": total - 1 }));
    }
}

/// Does this item (or anything nested inside a group) carry an `#slot:image:` tag?
fn item_has_image_slot(it: &designcraft_doc::Item) -> bool {
    if it.label.contains("#slot:image:") || it.name.contains("#slot:image:") {
        return true;
    }
    if let designcraft_doc::Content::Group { items } = &it.content {
        return items.iter().any(|sub| item_has_image_slot(sub));
    }
    false
}

/// A page this app generated as a cover. Every cover page it makes gets zero
/// local margins, and its artwork either carries an `#slot:image:` frame (the
/// template covers) or a full-bleed background shape (the procedural covers).
/// The zero-margins requirement is what separates a cover from the batik
/// divider template, which also has an image slot but keeps its 36 pt margins;
/// body templates never drop their margins.
pub(crate) fn is_cover_page(doc: &designcraft_doc::Document, page_idx: usize) -> bool {
    let Some((si, pi)) = doc.page_loc(page_idx) else { return false };
    let Some(sp) = doc.spreads.get(si) else { return false };
    let Some(pg) = sp.pages.get(pi) else { return false };
    if !pg.local_margins || pg.margins != designcraft_doc::Margins::uniform(0.0) {
        return false;
    }
    let page = pg.bounds();
    let page_area = page.width() * page.height();
    if page_area <= 0.0 {
        return false;
    }
    sp.items.iter().any(|it| {
        if sp.page_at_x(it.bounds().center().x) != Some(pi) {
            return false;
        }
        if item_has_image_slot(it) {
            return true;
        }
        // Procedural covers draw their background as a plain shape without a
        // slot tag: a shape covering most of the page marks the cover too.
        let inter = it.bounds().intersect(page);
        inter.width() * inter.height() >= 0.85 * page_area
    })
}

/// The cover pages already in the document: front (page 0), inside (page 1)
/// and back (wherever `find_back_cover_page` finds it). `None` when absent.
pub(crate) fn find_existing_covers(doc: &designcraft_doc::Document) -> (Option<usize>, Option<usize>, Option<usize>) {
    let front = is_cover_page(doc, 0).then_some(0);
    let inside = (doc.page_count() > 1 && is_cover_page(doc, 1)).then_some(1);
    let back = find_back_cover_page(doc);
    (front, inside, back)
}

/// With "Replace existing cover" checked, delete the cover pages already in the
/// document so regeneration starts clean instead of stacking a new cover in
/// front. Detection is smart: whatever kind of cover set is there — front only
/// or front + inside + back — goes, and regeneration then builds exactly the
/// set the current options ask for. With no cover page present this changes
/// nothing, so the box only matters when there is something to replace.
pub(crate) fn replace_existing_covers(app: &mut DesignApp, st: &PubgenState) -> Result<(), String> {
    if !st.cover_replace {
        return Ok(());
    }
    let (front, inside, back, page_count) = {
        let active = app.session.active().ok_or("No active document")?;
        let (f, i, b) = find_existing_covers(&active.doc);
        (f, i, b, active.doc.page_count())
    };
    let mut doomed: Vec<usize> = [front, inside, back].into_iter().flatten().collect();
    doomed.sort_unstable();
    doomed.dedup();
    if doomed.is_empty() {
        return Ok(());
    }
    // A document needs at least one page: when every page is a cover, first
    // keep a blank page at the end so the deletion stays legal.
    if doomed.len() >= page_count {
        app.run("layout.pages.insert", json!({ "before": page_count, "count": 1 }))
            .map_err(|e| format!("Failed to keep a page while replacing covers: {e}"))?;
    }
    // Highest index first: the indices of the remaining doomed pages stay valid.
    doomed.sort_unstable_by(|a, b| b.cmp(a));
    app.run("layout.pages.delete", json!({ "pages": doomed })).map_err(|e| format!("Failed to delete existing cover pages: {e}"))?;
    Ok(())
}

pub struct MainCoverBranding {
    pub agency_text: String,
    pub agency_color: String,
    pub agency_font: String,
    pub code_text: String,
}

pub fn extract_main_cover_branding(doc: &designcraft_doc::Document, st: &PubgenState) -> MainCoverBranding {
    let mut agency_text = None;
    let mut agency_color = None;
    let mut agency_font = None;
    let mut code_text = None;

    if let Some(sp0) = doc.spreads.first() {
        fn inspect_item(
            it: &designcraft_doc::Item,
            doc: &designcraft_doc::Document,
            agency_text: &mut Option<String>,
            agency_color: &mut Option<String>,
            agency_font: &mut Option<String>,
            code_text: &mut Option<String>,
        ) {
            let lbl = it.label.to_lowercase();
            let nm = it.name.to_lowercase();
            if let designcraft_doc::Content::Text(tf) = &it.content {
                if let Some(story) = doc.story(tf.story) {
                    let txt = story.text.trim();
                    let is_agency =
                        lbl.contains("agency") || nm.contains("agency") || txt.contains("BADAN PUSAT STATISTIK") || txt.contains("STATISTICS");
                    let is_code = lbl.contains("code") || nm.contains("code") || txt.contains("ISSN") || txt.contains("ISBN");

                    if is_agency {
                        if agency_text.is_none() && !txt.is_empty() {
                            *agency_text = Some(txt.to_string());
                        }
                        for r in &story.chars {
                            if agency_color.is_none()
                                && let Some(ref f) = r.format.over.fill
                            {
                                *agency_color = Some(f.clone());
                            }
                            if agency_font.is_none()
                                && let Some(ref fnt) = r.format.over.font_family
                            {
                                *agency_font = Some(fnt.clone());
                            }
                        }
                    } else if is_code && code_text.is_none() && !txt.is_empty() {
                        *code_text = Some(txt.to_string());
                    }
                }
            } else if let designcraft_doc::Content::Group { items } = &it.content {
                for sub in items {
                    inspect_item(sub, doc, agency_text, agency_color, agency_font, code_text);
                }
            }
        }

        for it in &sp0.items {
            inspect_item(it, doc, &mut agency_text, &mut agency_color, &mut agency_font, &mut code_text);
        }
    }

    let default_agency = if !st.cover_agency_text.trim().is_empty() {
        st.cover_agency_text.trim().to_string()
    } else {
        "BADAN PUSAT STATISTIK\nKABUPATEN KARAWANG\nBPS-STATISTICS KARAWANG REGENCY".to_string()
    };

    let default_code = {
        let code_type = if st.cover_code_type == 0 { "ISSN" } else { "ISBN" };
        let code_num = st.cover_code_num.trim();
        if code_num.is_empty() { code_type.to_string() } else { format!("{code_type} {code_num}") }
    };

    MainCoverBranding {
        agency_text: agency_text.unwrap_or(default_agency),
        agency_color: agency_color.unwrap_or_else(|| "#00aeef".to_string()),
        agency_font: agency_font.unwrap_or_else(|| "BIZ UDPGothic".to_string()),
        code_text: if !st.cover_code_num.trim().is_empty() { default_code } else { code_text.unwrap_or(default_code) },
    }
}

pub fn resolve_agency_swatch(doc: &mut designcraft_doc::Document, color_spec: &str) -> String {
    let clean = color_spec.trim();
    if clean.is_empty() {
        return ensure_swatch(doc, "#00aeef");
    }
    // A run resolves its fill by exact name, so return the swatch's own casing: handing back the
    // caller's spelling of an existing swatch (`#00aeef` for `#00AEEF`) leaves the text unpainted.
    if let Some(existing) = doc.swatches.iter().find(|s| s.name.eq_ignore_ascii_case(clean)) {
        return existing.name.clone();
    }
    ensure_swatch(doc, clean)
}

/// Reserve the back cover's own page *before* the cover spread is duplicated. In a facing document
/// with an even page count the last page is a lone left page, so appending the copy would put it on
/// the right page of that spread: the copied shapes land over the last body page and stay behind
/// when the parity blank page is inserted afterwards. One blank page first makes the copy land on a
/// lone left page of its own from the start, so every copied shape stays on the back cover.
pub(super) fn ensure_back_cover_slot(app: &mut DesignApp) -> Result<(), String> {
    let needs_blank = app.session.active().is_some_and(|s| {
        s.doc.settings.facing_pages && s.doc.spreads.last().and_then(|sp| sp.pages.last()).is_some_and(|p| p.side == designcraft_doc::PageSide::Left)
    });
    if !needs_blank {
        return Ok(());
    }
    app.run("layout.pages.insert", json!({ "count": 1 })).map_err(|e| format!("Failed to add the blank page before the back cover: {e}"))?;
    Ok(())
}

/// A facing document keeps the back cover on a left (verso) page of a spread of its own, mirroring
/// the front cover on page 1. A cover that lands on a right page (sharing the spread after the last
/// body page) is shifted onto the left by one blank page inserted before it.
pub(super) fn ensure_back_cover_on_left(app: &mut DesignApp) -> Result<(), String> {
    for _ in 0..2 {
        let state = app.session.active().filter(|s| s.doc.settings.facing_pages).and_then(|s| {
            let doc = &s.doc;
            let last = doc.page_count().checked_sub(1)?;
            Some((last, doc.page(last)?.side, doc.page_loc(last).is_some_and(|(si, _)| doc.spreads[si].pages.len() == 1)))
        });
        let Some((last, side, alone)) = state else { return Ok(()) };
        if side == designcraft_doc::PageSide::Left && alone || last == 0 {
            return Ok(());
        }
        app.run("layout.pages.insert", json!({ "after": last - 1, "count": 1 }))
            .map_err(|e| format!("Failed to add the blank page before the back cover: {e}"))?;
    }
    Ok(())
}

/// Whether the back cover keeps this item: `transform_back_cover_item` drops text frames and the
/// old logo and keeps the decorative shapes (graphics, groups and plain shapes).
pub(super) fn keeps_on_back_cover(it: &designcraft_doc::Item) -> bool {
    let lbl = it.label.to_lowercase();
    let nm = it.name.to_lowercase();
    if lbl.contains("logo")
        || nm.contains("logo")
        || lbl.contains("map")
        || nm.contains("map")
        || lbl.contains("peta")
        || nm.contains("peta")
        || lbl.contains("#slot:cover:map")
    {
        return false;
    }
    match &it.content {
        designcraft_doc::Content::Text(_) => false,
        designcraft_doc::Content::Graphic(_) | designcraft_doc::Content::Unassigned => true,
        designcraft_doc::Content::Group { items } => items.iter().any(|sub| keeps_on_back_cover(sub)),
    }
}

/// A low-resolution render of the back cover page. What is painted behind a text frame decides
/// whether its text must be light or dark, and no static guess can know that once the front cover's
/// artwork (photos, gradients, colour bands) has been copied onto it.
pub(super) struct BackdropSample {
    width: u32,
    height: u32,
    origin: [f64; 2],
    scale: f64,
    pixels: Vec<u8>,
}

impl BackdropSample {
    /// Render page `abs` at a modest resolution; `None` when it cannot be rendered, in which case
    /// the brand colours are kept unchanged.
    fn capture(app: &mut DesignApp, abs: usize) -> Option<Self> {
        let st = app.session.active()?;
        let (si, pi) = st.doc.page_loc(abs)?;
        let page = st.doc.spreads.get(si)?.pages.get(pi)?;
        let bounds = page.bounds();
        let longest = bounds.width().max(bounds.height()).max(1.0);
        let scale = (700.0 / longest).clamp(0.1, 0.75);
        let mut renderer = designcraft_render::Renderer::new();
        let img = renderer.render_page(&st.doc, &app.session.cache, abs, scale, false, &designcraft_render::RenderOptions::default())?;
        Some(Self { width: img.width, height: img.height, origin: [bounds.x0, bounds.y0], scale, pixels: img.pixels })
    }

    /// WCAG relative luminance of the pixels under `rect` (page coordinates), ascending. The sample
    /// is bounded so a full-page frame stays cheap.
    fn luminances(&self, rect: [f64; 4]) -> Vec<f64> {
        let px = |v: f64, origin: f64, max: u32| -> u32 {
            let p = ((v - origin) * self.scale).floor();
            if !p.is_finite() {
                return 0;
            }
            (p.max(0.0) as u32).min(max.saturating_sub(1))
        };
        let (x0, x1) = {
            let (a, b) = (px(rect[0], self.origin[0], self.width), px(rect[2], self.origin[0], self.width));
            if a <= b { (a, b) } else { (b, a) }
        };
        let (y0, y1) = {
            let (a, b) = (px(rect[1], self.origin[1], self.height), px(rect[3], self.origin[1], self.height));
            if a <= b { (a, b) } else { (b, a) }
        };
        let area = (x1 - x0 + 1) as u64 * (y1 - y0 + 1) as u64;
        let stride = ((area / 4_000).max(1) as f64).sqrt().ceil() as u32;
        let mut lums = Vec::new();
        let mut y = y0;
        while y <= y1 {
            let mut x = x0;
            while x <= x1 {
                let i = (y as usize * self.width as usize + x as usize) * 4;
                if let Some(px) = self.pixels.get(i..i + 4) {
                    lums.push(relative_luminance([px[0] as f64 / 255.0, px[1] as f64 / 255.0, px[2] as f64 / 255.0]));
                }
                x = x.saturating_add(stride);
            }
            y = y.saturating_add(stride);
        }
        lums.sort_by(f64::total_cmp);
        lums
    }
}

/// WCAG 2.1 relative luminance (0 = black, 1 = white) of an sRGB colour.
pub(super) fn relative_luminance(rgb: [f64; 3]) -> f64 {
    let lin = |c: f64| {
        let c = c.clamp(0.0, 1.0);
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

/// WCAG contrast ratio between two relative luminances (1 = identical, 21 = black on white).
pub(super) fn contrast_ratio(a: f64, b: f64) -> f64 {
    let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

/// The 5th-percentile contrast of `rgb` against the sampled backdrop: the text stays readable over
/// at least 95% of the frame instead of one stray pixel deciding the colour.
fn worst_contrast(rgb: [f64; 3], backdrop: &[f64]) -> f64 {
    if backdrop.is_empty() {
        return 21.0;
    }
    let lum = relative_luminance(rgb);
    let mut ratios: Vec<f64> = backdrop.iter().map(|b| contrast_ratio(lum, *b)).collect();
    ratios.sort_by(f64::total_cmp);
    let idx = (ratios.len() / 20).min(ratios.len().saturating_sub(1));
    ratios.get(idx).copied().unwrap_or(1.0)
}

/// `#RRGGBB` for a display colour.
pub(super) fn hex_of(rgb: [f64; 3]) -> String {
    let c = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", c(rgb[0]), c(rgb[1]), c(rgb[2]))
}

/// A text colour that reads over `backdrop`: `None` when the brand colour already meets WCAG AA
/// (4.5:1) there, otherwise the brand hue blended towards white or black just far enough to reach
/// it, so the text keeps its identity instead of turning plain black or white.
pub(super) fn readable_text_hex(brand: [f32; 3], backdrop: &[f64]) -> Option<String> {
    const AA: f64 = 4.5;
    if backdrop.is_empty() {
        return None;
    }
    let brand = [brand[0] as f64, brand[1] as f64, brand[2] as f64];
    if worst_contrast(brand, backdrop) >= AA {
        return None;
    }
    let target = if worst_contrast([1.0; 3], backdrop) >= worst_contrast([0.0; 3], backdrop) { [1.0; 3] } else { [0.0; 3] };
    let mix = |t: f64| [brand[0] + (target[0] - brand[0]) * t, brand[1] + (target[1] - brand[1]) * t, brand[2] + (target[2] - brand[2]) * t];
    // The smallest blend that reaches AA keeps as much of the brand colour as possible.
    let mut best = target;
    for step in 1..=20 {
        let candidate = mix(step as f64 / 20.0);
        if worst_contrast(candidate, backdrop) >= AA {
            best = candidate;
            break;
        }
    }
    // A busy area (neither white nor black reaches AA) still gets the better of the two.
    if worst_contrast(best, backdrop) < worst_contrast(target, backdrop) {
        best = target;
    }
    Some(hex_of(best))
}

/// The swatch to fill back-cover text with: the brand colour when it reads well over the sampled
/// backdrop, otherwise a contrast-adjusted shade of the same hue.
fn readable_text_swatch(doc: &mut designcraft_doc::Document, brand_spec: &str, backdrop: &[f64]) -> String {
    let brand = resolve_agency_swatch(doc, brand_spec);
    if backdrop.is_empty() {
        return brand;
    }
    let Some(rgb) = doc.resolve_color(&brand, 1.0).map(|c| c.to_rgb()) else { return brand };
    match readable_text_hex(rgb, backdrop) {
        Some(hex) => ensure_swatch(doc, &hex),
        None => brand,
    }
}

pub fn execute_generate_back_cover(app: &mut DesignApp, st: &PubgenState) -> Result<(), String> {
    let branding = {
        let active = app.session.active().ok_or("No active document")?;
        extract_main_cover_branding(&active.doc, st)
    };

    // Record existing item IDs so we NEVER modify or delete items belonging to existing pages
    // if the duplicated spread shares a spread with a previous body page (e.g. facing-pages mode).
    let before_ids: std::collections::HashSet<designcraft_doc::ItemId> = {
        let active = app.session.active().ok_or("No active document")?;
        active.doc.spreads.iter().flat_map(|sp| sp.items.iter().map(|it| it.id)).collect()
    };

    // Whether the front cover carries artwork worth copying. A blank front cover legitimately
    // yields a bare back cover, but a front cover with shapes must never lose them (see step 9).
    let front_has_art = {
        let active = app.session.active().ok_or("No active document")?;
        active.doc.spreads.first().is_some_and(|sp| sp.items.iter().any(|it| keeps_on_back_cover(it)))
    };

    // 0. Reserve the back cover's own page before copying (facing documents whose last spread
    // ends on a left page would otherwise place the copy on the last body spread).
    ensure_back_cover_slot(app)?;

    // 1. Copy all shapes from main cover by duplicating spread 0 at the end of document
    app.run("layout.pages.duplicateSpread", json!({ "spread": 0, "atEnd": true }))
        .map_err(|e| format!("Failed to duplicate cover spread for back cover: {e}"))?;

    ensure_back_cover_at_end(app);
    ensure_back_cover_on_left(app)?;

    let last_page_idx = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
    let (back_si, back_pi) = {
        let active = app.session.active().ok_or("No active document")?;
        active.doc.page_loc(last_page_idx).ok_or("Back cover page location missing")?
    };

    let _ = app.session.edit(|doc, _| {
        if let Some(sp) = doc.spreads.get_mut(back_si) {
            let sp = std::sync::Arc::make_mut(sp);
            if let Some(pg) = sp.pages.get_mut(back_pi) {
                pg.margins = designcraft_doc::Margins::uniform(0.0);
                pg.local_margins = true;
                pg.parent = None;
            }
            sp.relayout();
        }
        Ok(Value::Null)
    });

    let (pw, ph, page_x) = {
        let active = app.session.active().ok_or("No active document")?;
        let pg = &active.doc.spreads[back_si].pages[back_pi];
        (pg.width, pg.height, pg.x)
    };

    // Helper closure to create and place an image frame with locked positioning
    let place_locked_image = |app: &mut DesignApp, rect: [f64; 4], path: &str, label: &str| -> Result<Option<u64>, String> {
        let res = app.run(
            "frame.create",
            json!({
                "spread": back_si,
                "rect": rect,
                "content": "graphic",
                "caret": false,
            }),
        )?;
        let Some(fid) = res.get("id").and_then(Value::as_u64) else {
            return Ok(None);
        };
        let resolved = resolve_cover_image(path);
        if std::path::Path::new(&resolved).is_file() {
            let _ = app.run("file.place", json!({ "path": resolved, "frame": fid }));
            let _ = app.run("object.fit", json!({ "mode": "fitProportionally", "ids": [fid] }));
            let _ = app.run("object.fit", json!({ "mode": "centerContent", "ids": [fid] }));
        }
        let _ = app.session.edit(|doc, _| {
            if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid)) {
                it.stroke = designcraft_doc::Stroke::none();
                it.fill = designcraft_doc::Fill::none();
                it.locked = true;
                it.label = label.to_string();
            }
            Ok(Value::Null)
        });
        Ok(Some(fid))
    };

    fn transform_back_cover_item(
        it: &mut designcraft_doc::Item,
        dx: f64,
        graphics: &mut Vec<(designcraft_doc::ItemId, designcraft_doc::AssetId, bool)>,
    ) -> bool {
        let lbl = it.label.to_lowercase();
        let nm = it.name.to_lowercase();

        if lbl.contains("map") || nm.contains("map") || lbl.contains("peta") || nm.contains("peta") || lbl.contains("#slot:cover:map") {
            return false;
        }

        if dx.abs() > 0.001 {
            it.xf = designcraft_geom::Affine::translate((dx, 0.0)) * it.xf;
        }

        let bounds = it.inner_bounds();
        match &mut it.content {
            designcraft_doc::Content::Text(_) => {
                // Remove all copied text frames; back cover elements are placed afresh at canonical positions
                false
            }
            designcraft_doc::Content::Graphic(g) => {
                let is_logo = lbl.contains("logo") || nm.contains("logo");
                if is_logo {
                    // Logo will be placed afresh at bottom left
                    false
                } else {
                    let is_ai_bg = lbl.contains("background") || lbl.contains("ai_preset") || nm.contains("background");
                    if is_ai_bg {
                        g.fit_align = 3; // Center-Left: crop left half of Double A4 spread for Back Cover
                        if let Some(xf) = g.fitted(bounds, designcraft_doc::Fitting::FillProportionally) {
                            g.xf = xf;
                        }
                    }
                    graphics.push((it.id, g.asset, is_ai_bg));
                    it.locked = true;
                    true
                }
            }
            designcraft_doc::Content::Group { items } => {
                it.locked = true;
                items.retain_mut(|sub| {
                    let sub_item = std::sync::Arc::make_mut(sub);
                    transform_back_cover_item(sub_item, dx, graphics)
                });
                true
            }
            _ => {
                let is_logo = lbl.contains("logo") || nm.contains("logo");
                let is_image_slot = lbl.contains("hero") || lbl.contains("photo") || lbl.contains("landscape") || (lbl.contains("image") && !is_logo);
                if is_logo {
                    false
                } else {
                    if is_image_slot {
                        it.content = designcraft_doc::Content::Unassigned;
                        it.fill = designcraft_doc::Fill::swatch("[Paper]");
                        it.stroke = designcraft_doc::Stroke::none();
                    }
                    it.locked = true;
                    true
                }
            }
        }
    }

    // 2. Filter copied items:
    // - Remove all text and old logo
    // - Convert shapes with image backgrounds to gray spectrum color
    // - Keep all other background decorative shapes
    let _ = app.session.edit(|doc, _| {
        let mut graphics = Vec::new();
        if let Some(sp) = doc.spreads.get_mut(back_si) {
            let sp = std::sync::Arc::make_mut(sp);
            let mut kept = Vec::with_capacity(sp.items.len());
            for mut arc_it in sp.items.iter().cloned() {
                if before_ids.contains(&arc_it.id) {
                    kept.push(arc_it);
                    continue;
                }
                let it = std::sync::Arc::make_mut(&mut arc_it);
                if transform_back_cover_item(it, page_x, &mut graphics) {
                    kept.push(arc_it);
                }
            }
            sp.items = kept.into();
            sp.relayout();
        }

        for (item_id, old_aid, is_ai_bg) in graphics {
            if let Some(new_aid) = convert_asset_id_to_grayscale_mode(doc, old_aid, is_ai_bg)
                && let Some(item) = doc.item_mut(item_id)
                && let designcraft_doc::Content::Graphic(g) = &mut item.content
            {
                g.asset = new_aid;
            }
        }

        doc.drop_orphan_frames();
        Ok(Value::Null)
    });

    // 3. Office Logo: ALWAYS set position on bottom left of page
    let logo_x = page_x + 36.0;
    let logo_y = ph - 100.0;
    let logo_w = 45.0;
    let logo_h = 40.0;
    let logo_path = if !st.cover_image_logo.trim().is_empty() { st.cover_image_logo.trim() } else { "plan/pubgen/samples/images/bps_logo.png" };
    let _ = place_locked_image(app, [logo_x, logo_y, logo_x + logo_w, logo_y + logo_h], logo_path, "#slot:back_cover:logo")?;

    // 3b. Read what is painted behind the three text frames (the copied artwork, photos and
    // gradients) so each text colour can be chosen for contrast instead of blindly inheriting the
    // front cover's brand colour, which may be invisible on the back cover's own backdrop.
    let backdrop = BackdropSample::capture(app, last_page_idx);

    // 4. Office Name: placed beside logo on bottom left, matching main cover color and font, bold
    let agency_x = logo_x + logo_w + 10.0;
    let agency_y = logo_y - 2.0;
    let agency_w = 260.0;
    let agency_h = logo_h + 4.0;
    let agency_lums = backdrop.as_ref().map(|b| b.luminances([agency_x, agency_y, agency_x + agency_w, agency_y + agency_h])).unwrap_or_default();
    let res_agency = app.run(
        "frame.create",
        json!({
            "spread": back_si,
            "rect": [agency_x, agency_y, agency_x + agency_w, agency_y + agency_h],
            "content": "text",
            "text": branding.agency_text,
            "caret": false,
        }),
    )?;
    if let Some(fid) = res_agency.get("id").and_then(Value::as_u64) {
        let _ = app.session.edit(|doc, _| {
            let agency_swatch = readable_text_swatch(doc, &branding.agency_color, &agency_lums);
            let mut story_id = None;
            if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid)) {
                it.fill = designcraft_doc::Fill::none();
                it.stroke = designcraft_doc::Stroke::none();
                it.locked = true;
                it.label = "#slot:back_cover:agency".to_string();
                if let designcraft_doc::Content::Text(tf) = &it.content {
                    story_id = Some(tf.story);
                }
            }
            if let Some(sid) = story_id
                && let Some(story) = doc.story_mut(sid)
            {
                for r in &mut story.chars {
                    r.format.over.size = Some(8.5);
                    r.format.over.font_style = Some("Bold".to_string());
                    r.format.over.fill = Some(agency_swatch.clone());
                    r.format.over.font_family = Some(branding.agency_font.clone());
                }
            }
            Ok(Value::Null)
        });
    }

    // 5. Office Address: placed after (below) logo and name on bottom left, matching main cover color and font, standard font size (no bold)
    let address_text = if !st.cover_office_address.trim().is_empty() {
        st.cover_office_address.trim().to_string()
    } else {
        "Jl. Cakradireja No.36 Karawang 41312\nJawa Barat Telp.: (0267) 402250; Fax.: (0267) 8452148; Email: kabkarawang@bps.go.id; pst3215@bps.go.id"
            .to_string()
    };
    let addr_x = logo_x;
    let addr_y = logo_y + logo_h + 4.0;
    let addr_w = 340.0;
    let addr_h = 24.0;
    let addr_lums = backdrop.as_ref().map(|b| b.luminances([addr_x, addr_y, addr_x + addr_w, addr_y + addr_h])).unwrap_or_default();
    let res_addr = app.run(
        "frame.create",
        json!({
            "spread": back_si,
            "rect": [addr_x, addr_y, addr_x + addr_w, addr_y + addr_h],
            "content": "text",
            "text": address_text,
            "caret": false,
        }),
    )?;
    if let Some(fid) = res_addr.get("id").and_then(Value::as_u64) {
        let _ = app.session.edit(|doc, _| {
            let agency_swatch = readable_text_swatch(doc, &branding.agency_color, &addr_lums);
            let mut story_id = None;
            if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid)) {
                it.fill = designcraft_doc::Fill::none();
                it.stroke = designcraft_doc::Stroke::none();
                it.locked = true;
                it.label = "#slot:back_cover:address".to_string();
                if let designcraft_doc::Content::Text(tf) = &it.content {
                    story_id = Some(tf.story);
                }
            }
            if let Some(sid) = story_id
                && let Some(story) = doc.story_mut(sid)
            {
                for r in &mut story.chars {
                    r.format.over.size = Some(7.5);
                    r.format.over.font_style = Some("Regular".to_string());
                    r.format.over.fill = Some(agency_swatch.clone());
                    r.format.over.font_family = Some(branding.agency_font.clone());
                }
            }
            Ok(Value::Null)
        });
    }

    // 6. ISSN / ISBN: position is bottom right side, font name and text color same exactly like office_name with standard font size (no bold)
    let issn_w = 140.0;
    let issn_x = page_x + pw - 36.0 - issn_w;
    let issn_y = addr_y;
    let issn_h = addr_h;
    let issn_lums = backdrop.as_ref().map(|b| b.luminances([issn_x, issn_y, page_x + pw - 36.0, issn_y + issn_h])).unwrap_or_default();
    let res_issn = app.run(
        "frame.create",
        json!({
            "spread": back_si,
            "rect": [issn_x, issn_y, page_x + pw - 36.0, issn_y + issn_h],
            "content": "text",
            "text": branding.code_text,
            "caret": false,
        }),
    )?;
    if let Some(fid) = res_issn.get("id").and_then(Value::as_u64) {
        let _ = app.session.edit(|doc, _| {
            let agency_swatch = readable_text_swatch(doc, &branding.agency_color, &issn_lums);
            let mut story_id = None;
            if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid)) {
                it.fill = designcraft_doc::Fill::none();
                it.stroke = designcraft_doc::Stroke::none();
                it.locked = true;
                it.label = "#slot:back_cover:code".to_string();
                if let designcraft_doc::Content::Text(tf) = &mut it.content {
                    story_id = Some(tf.story);
                }
            }
            if let Some(sid) = story_id
                && let Some(story) = doc.story_mut(sid)
            {
                for r in &mut story.chars {
                    r.format.over.size = Some(7.5);
                    r.format.over.font_style = Some("Regular".to_string());
                    r.format.over.fill = Some(agency_swatch.clone());
                    r.format.over.font_family = Some(branding.agency_font.clone());
                }
                for p in &mut story.paras {
                    p.para.align = Some(designcraft_doc::Align::Right);
                }
            }
            Ok(Value::Null)
        });
    }

    // 7. Add Image specifically only for back cover:
    // 7a. Top-right Stack: 3 images (event_theme, berakhlak, bangga_melayani_bangsa)
    let tr_w = 85.0;
    let tr_x = page_x + pw - 36.0 - tr_w;
    let event_theme_path = if !st.cover_image_back.trim().is_empty() { st.cover_image_back.trim() } else { "plan/pubgen/samples/images/se2026.png" };
    let _ = place_locked_image(app, [tr_x, 36.0, tr_x + tr_w, 72.0], event_theme_path, "#slot:back_cover:top_right")?;
    let _ = place_locked_image(app, [tr_x, 78.0, tr_x + tr_w, 112.0], "plan/pubgen/samples/images/berakhlak.png", "#slot:back_cover:top_right")?;
    let _ = place_locked_image(
        app,
        [tr_x, 118.0, tr_x + tr_w, 154.0],
        "plan/pubgen/samples/images/bangga_melayani_bangsa.png",
        "#slot:back_cover:top_right",
    )?;

    // 7b. Center Section: Slogan (data_cerdas.png) & Graphic Placeholder Frame
    let center_logo_w = 300.0;
    let center_logo_h = 110.0;
    let center_x = page_x + (pw - center_logo_w) / 2.0;
    let center_y = ph * 0.36;
    let _ = place_locked_image(
        app,
        [center_x, center_y, center_x + center_logo_w, center_y + center_logo_h],
        "plan/pubgen/samples/images/data_cerdas.png",
        "#slot:back_cover:center",
    )?;

    let cam_w = 140.0;
    let cam_h = 100.0;
    let cam_x = page_x + (pw - cam_w) / 2.0;
    let cam_y = ph * 0.54;
    let res_cam = app.run(
        "frame.create",
        json!({
            "spread": back_si,
            "rect": [cam_x, cam_y, cam_x + cam_w, cam_y + cam_h],
            "content": "graphic",
            "caret": false,
        }),
    )?;
    if let Some(fid) = res_cam.get("id").and_then(Value::as_u64) {
        let _ = app.session.edit(|doc, _| {
            if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid)) {
                it.stroke = designcraft_doc::Stroke::none();
                it.fill = designcraft_doc::Fill::none();
                it.locked = true;
                it.label = "#slot:back_cover:camera".to_string();
            }
            Ok(Value::Null)
        });
    }

    // 8. Ensure all items on the back cover spread are locked
    let _ = app.session.edit(|doc, _| {
        if let Some(sp) = doc.spreads.get_mut(back_si) {
            let sp = std::sync::Arc::make_mut(sp);
            for it in &mut sp.items {
                let it_mut = std::sync::Arc::make_mut(it);
                it_mut.locked = true;
            }
        }
        Ok(Value::Null)
    });

    ensure_back_cover_at_end(app);

    // 9. Verify the back cover is complete: the branding objects created here must all be on the
    // page, and a front cover with artwork must have contributed at least one copied shape. A
    // silently bare back cover is a wrong publication, so report it instead of returning Ok.
    let missing = {
        let active = app.session.active().ok_or("No active document")?;
        let doc = &active.doc;
        let last = doc.page_count().saturating_sub(1);
        let (si, pi) = doc.page_loc(last).ok_or("Back cover page location missing")?;
        let sp = &doc.spreads[si];
        let on_page: Vec<&designcraft_doc::Item> =
            sp.items.iter().map(std::sync::Arc::as_ref).filter(|it| sp.page_at_x(it.bounds().center().x) == Some(pi)).collect();
        let has_slot = |slot: &str| on_page.iter().any(|it| it.label.contains(slot) || it.name.contains(slot));
        let mut missing = Vec::new();
        for slot in [
            "#slot:back_cover:logo",
            "#slot:back_cover:agency",
            "#slot:back_cover:address",
            "#slot:back_cover:code",
            "#slot:back_cover:center",
            "#slot:back_cover:camera",
        ] {
            if !has_slot(slot) {
                missing.push(slot);
            }
        }
        if on_page.iter().filter(|it| it.label.contains("#slot:back_cover:top_right")).count() < 3 {
            missing.push("#slot:back_cover:top_right (3 images)");
        }
        let copied_art =
            on_page.iter().any(|it| !it.label.contains("#slot:back_cover:") && !it.name.contains("#slot:back_cover:") && keeps_on_back_cover(it));
        if front_has_art && !copied_art {
            missing.push("the front-cover artwork");
        }
        missing
    };
    if !missing.is_empty() {
        return Err(format!("The back cover is incomplete (missing: {}).", missing.join(", ")));
    }

    Ok(())
}

fn strip_cover_ui_prefix(raw: &str) -> &str {
    let trimmed = raw.trim();
    for prefix in [
        "Sampul Rilis:",
        "Sampul Publikasi:",
        "Sampul:",
        "Cover Release:",
        "Publication Cover:",
        "Cover:",
    ] {
        if let Some(rest) = trimmed.get(..prefix.len()).filter(|h| h.eq_ignore_ascii_case(prefix)).and_then(|_| trimmed.get(prefix.len()..)) {
            return rest.trim();
        }
    }
    trimmed
}

pub(crate) fn get_cover_text_vals(st: &PubgenState) -> (&str, String, &str, &str, String, String) {
    let clean_title = strip_cover_ui_prefix(&st.cover_title);
    let title_text = if clean_title.is_empty() { "KARAWANG TIMUR" } else { clean_title };
    let raw_t2 = strip_cover_ui_prefix(&st.cover_title2);
    let clean_en = strip_cover_ui_prefix(&st.cover_title_en);
    let effective_t2 = if raw_t2 == "Title 2" && !clean_en.is_empty() { "" } else { raw_t2 };
    let title2_text = if st.bilingual_output {
        let t2 = effective_t2;
        let ten = if !clean_en.is_empty() {
            clean_en
        } else if st.translate_with_ai {
            st.translations.get(title_text.trim()).map(|s| strip_cover_ui_prefix(s)).unwrap_or("")
        } else {
            ""
        };

        if !t2.is_empty() && !ten.is_empty() {
            if t2.eq_ignore_ascii_case(ten) || t2.to_lowercase().contains(&ten.to_lowercase()) {
                t2.to_string()
            } else if ten.to_lowercase().contains(&t2.to_lowercase()) {
                ten.to_string()
            } else {
                format!("{t2} / {ten}")
            }
        } else if !t2.is_empty() {
            t2.to_string()
        } else {
            ten.to_string()
        }
    } else if !effective_t2.is_empty() {
        effective_t2.to_string()
    } else {
        clean_en.to_string()
    };
    let year_text = if st.cover_year.trim().is_empty() { "2026" } else { st.cover_year.trim() };
    let volume_text = if st.cover_volume.trim().is_empty() { "Volume 23 2026" } else { st.cover_volume.trim() };

    let cat_raw = if st.cover_catalogue.trim().is_empty() { "1102001.3215113" } else { st.cover_catalogue.trim() };
    let cat_text = if cat_raw.to_lowercase().starts_with("katalog") { cat_raw.to_string() } else { format!("Katalog BPS: {cat_raw}") };

    let code_type = if st.cover_code_type == 0 { "ISSN" } else { "ISBN" };
    let code_num = if st.cover_code_num.trim().is_empty() { "2828-7436" } else { st.cover_code_num.trim() };
    let code_text = format!("{code_type} {code_num}");

    (title_text, title2_text, year_text, volume_text, cat_text, code_text)
}

pub fn execute_generate_front_cover(app: &mut DesignApp, st: &PubgenState) -> Result<String, String> {
    let (title_text, title2_text, year_text, volume_text, cat_text, code_text) = get_cover_text_vals(st);

    let primary = if st.cover_color_primary.trim().is_empty() { "#0072bc" } else { st.cover_color_primary.trim() };
    let accent = if st.cover_color_accent.trim().is_empty() { "#f5ab19" } else { st.cover_color_accent.trim() };
    let dark = if st.cover_color_dark.trim().is_empty() { "#122647" } else { st.cover_color_dark.trim() };

    let (skyline, landscape) = resolve_cover_theme_images(&st.cover_image_skyline, &st.cover_image_landscape);
    let logo = resolve_cover_image(if st.cover_image_logo.trim().is_empty() { "outputs/bps_logo.png" } else { st.cover_image_logo.trim() });

    // AI Base styles (100+) generate their background online; the procedural template
    // paths below never see them.
    if super::super::ai_cover::preset_index(st.cover_style).is_some() {
        return super::super::ai_cover::execute_generate_ai_cover(app, st);
    }

    let agency_text = if st.cover_agency_text.trim().is_empty() { "BADAN PUSAT STATISTIK\nKABUPATEN KARAWANG" } else { st.cover_agency_text.trim() };

    // The hand-designed covers in `covers/`: A4 artboards with the artwork's transforms intact
    // and every text/photo frame carrying a `#slot:` tag (a headline split over two frames uses
    // `title` and `title#2`). `covers_original/` keeps the untouched sources.
    let canonical_templates = [
        "assets/templates/covers/000_wave_curves.designcraft",
        "assets/templates/covers/001_geometric_medallion.designcraft",
        "assets/templates/covers/002_folded_origami.designcraft",
        "assets/templates/covers/003_chevron_medallion.designcraft",
        "assets/templates/covers/004_honeycomb_hexagon.designcraft",
        "assets/templates/covers/005_corporate_headline.designcraft",
        "assets/templates/covers/006_diagonal_arrow.designcraft",
        "assets/templates/covers/007_modern_horizon.designcraft",
        "assets/templates/covers/008_business_report.designcraft",
        "assets/templates/covers/009_urban_angle.designcraft",
        "assets/templates/covers/010_tri_color_bands.designcraft",
        "assets/templates/covers/011_prism_diamonds.designcraft",
        "assets/templates/covers/012_quarter_stack.designcraft",
        "assets/templates/covers/brs/brs.designcraft",
        "assets/templates/covers/014_azure_facets.designcraft",
        "assets/templates/covers/015_amber_slash.designcraft",
        "assets/templates/covers/016_hex_frame.designcraft",
        "assets/templates/covers/017_orbital_rings.designcraft",
        "assets/templates/covers/018_angled_mosaic.designcraft",
        "assets/templates/covers/019_navy_crown.designcraft",
    ];

    if let Some(&tpl_path) = canonical_templates.get(st.cover_style)
        && let Some(tpl_file) = resolve_template_path(tpl_path)
    {
        let tpl_path_str = tpl_file.to_string_lossy().to_string();
        let mut text_slots = serde_json::Map::new();
        text_slots.insert("title".into(), json!(title_text));
        text_slots.insert("title#2".into(), json!(title2_text));
        // If a template has an explicit separate title_en slot, only bind it if title#2 does not already incorporate it.
        let title_en_candidate = if !st.cover_title_en.trim().is_empty() {
            st.cover_title_en.trim()
        } else if st.translate_with_ai {
            st.translations.get(title_text.trim()).map(String::as_str).unwrap_or("")
        } else {
            ""
        };
        if st.bilingual_output
            && !title_en_candidate.is_empty()
            && !title2_text.eq_ignore_ascii_case(title_en_candidate)
            && !title2_text.to_lowercase().contains(&title_en_candidate.to_lowercase())
        {
            text_slots.insert("title_en".into(), json!(title_en_candidate));
        }
        text_slots.insert("year".into(), json!(year_text));
        text_slots.insert("volume".into(), json!(volume_text));
        text_slots.insert("catalogue".into(), json!(cat_text));
        text_slots.insert("code".into(), json!(code_text));
        text_slots.insert("agency".into(), json!(agency_text));

        let mut apply_params = json!({
            "path": tpl_path_str,
            "before": 0,
            "slots": {
                "text": text_slots,
                "image": {
                    "hero": skyline,
                    "landscape": landscape,
                    "logo": logo,
                }
            },
            "palette": build_template_palette_overrides(st.cover_style, primary, accent, dark)
        });
        if !st.doc_language.trim().is_empty() {
            apply_params["lang"] = json!(st.doc_language.trim());
        }

        let res = app.run("template.page.apply", apply_params);
        if res.is_ok() {
            crate::canvas::go_to_page(app, 0);
            let _ = app.session.edit(|doc, _| {
                let mut title_en_stories = Vec::new();
                let mut redundant_items = Vec::new();
                if let Some(sp) = doc.spreads.first() {
                    for item in &sp.items {
                        if item.label.starts_with("#slot:text:title_en") || item.name.starts_with("#slot:text:title_en") {
                            if let designcraft_doc::Content::Text(tf) = &item.content
                                && let Some(story) = doc.story(tf.story)
                            {
                                if story.text.trim().is_empty() || title2_text.eq_ignore_ascii_case(story.text.trim()) {
                                    redundant_items.push(item.id);
                                } else {
                                    title_en_stories.push(tf.story);
                                }
                            } else {
                                redundant_items.push(item.id);
                            }
                        }
                    }
                }
                if let Some(sp) = doc.spreads.first_mut() {
                    let sp = std::sync::Arc::make_mut(sp);
                    if let Some(pg) = sp.pages.first_mut() {
                        pg.margins = designcraft_doc::Margins::uniform(0.0);
                        pg.local_margins = true;
                    }
                    if !redundant_items.is_empty() {
                        sp.items.retain(|it| !redundant_items.contains(&it.id));
                    }
                    sp.relayout();
                }
                doc.drop_orphan_frames();
                for sid in title_en_stories {
                    if let Some(story) = doc.story_mut(sid) {
                        for r in &mut story.chars {
                            r.format.over.font_style = Some("Bold Italic".to_string());
                        }
                    }
                }
                if st.bilingual_output {
                    let mut title2_stories = Vec::new();
                    if let Some(sp) = doc.spreads.first() {
                        for item in &sp.items {
                            if (item.label.starts_with("#slot:text:title#2") || item.name.starts_with("#slot:text:title#2"))
                                && let designcraft_doc::Content::Text(tf) = &item.content
                            {
                                title2_stories.push(tf.story);
                            }
                        }
                    }
                    for sid in title2_stories {
                        if let Some(story) = doc.story_mut(sid) {
                            if let Some(slash_idx) = story.text.find(" / ") {
                                let split_char_pos = slash_idx + 3;
                                let mut offset = 0;
                                for r in &mut story.chars {
                                    let run_end = offset + r.len;
                                    offset = run_end;
                                    if run_end > split_char_pos {
                                        r.format.over.font_style = Some("Bold Italic".to_string());
                                    }
                                }
                            } else {
                                for r in &mut story.chars {
                                    r.format.over.font_style = Some("Bold Italic".to_string());
                                }
                            }
                        }
                    }
                }
                Ok(serde_json::Value::Null)
            });
            let style_names = [
                "Wave Curves",
                "Geometric Medallion",
                "Folded Origami",
                "Chevron & Medallion",
                "Honeycomb Hexagon",
                "Corporate Headline",
                "Diagonal Arrow",
                "Modern Horizon",
                "Business Report",
                "Urban Angle",
                "Tri-Color Bands",
                "Prism Diamonds",
                "Quarter Stack",
                "BPS Berita Resmi Statistik (BRS)",
                "Azure Facets",
                "Amber Slash",
                "Hex Frame",
                "Orbital Rings",
                "Angled Mosaic",
                "Navy Crown",
            ];
            let sname = style_names.get(st.cover_style).copied().unwrap_or("Template Cover");
            if st.cover_add_map {
                let _ = apply_cover_map_overlay(app, st);
            }
            return Ok(sname.to_string());
        }
    }

    if st.cover_style >= 100 {
        return apply_ai_cover_front(app, st, "");
    }

    // 1. Automatically insert a new page before the first page (Page 1)
    app.run("layout.pages.insert", json!({"before": 0, "count": 1})).map_err(|e| format!("Failed to insert cover page: {e}"))?;
    crate::canvas::go_to_page(app, 0);
    let _ = app.session.edit(|doc, _| {
        if let Some(sp) = doc.spreads.first_mut() {
            let sp = std::sync::Arc::make_mut(sp);
            if let Some(pg) = sp.pages.first_mut() {
                pg.margins = designcraft_doc::Margins::uniform(0.0);
                pg.local_margins = true;
            }
            sp.relayout();
        }
        Ok(serde_json::Value::Null)
    });

    let (pw, ph) = {
        let active = app.session.active().ok_or("No active document")?;
        let spread = active.doc.spreads.first().ok_or("Spread missing")?;
        let page = spread.pages.first().ok_or("Page missing")?;
        (page.width, page.height)
    };

    let art = CoverArtVals {
        pw,
        ph,
        primary,
        accent,
        dark,
        title_text,
        title2_text: &title2_text,
        year_text,
        volume_text,
        cat_text: cat_text.as_str(),
        code_text: code_text.as_str(),
        agency_text,
        logo: logo.as_str(),
        skyline: skyline.as_str(),
        landscape: landscape.as_str(),
    };
    let style_name = match st.cover_style {
        0 => {
            cover_art::cover_style_0(app, art)?;
            "Wave Curves"
        }
        1 => {
            cover_art::cover_style_1(app, art)?;
            "Geometric & Medallion"
        }
        2 => {
            cover_art::cover_style_2(app, art)?;
            "Folded Origami"
        }
        3 => {
            cover_art::cover_style_3(app, art)?;
            "Chevron & Medallion"
        }
        4 => {
            cover_art::cover_style_4(app, art)?;
            "Honeycomb Hexagon"
        }
        5 => {
            cover_art::cover_style_5(app, art)?;
            "Corporate Headline"
        }
        6 => {
            cover_art::cover_style_6(app, art)?;
            "Diagonal Arrow"
        }
        7 => {
            cover_art::cover_style_7(app, art)?;
            "Modern Horizon"
        }
        8 => {
            cover_art::cover_style_8(app, art)?;
            "Business Report"
        }
        9 => {
            cover_art::cover_style_9(app, art)?;
            "Urban Angle"
        }
        10 => {
            return Err("The Tri-Color Bands cover template could not be applied".into());
        }
        11 => {
            return Err("The Prism Diamonds cover template could not be applied".into());
        }
        12 => {
            return Err("The Quarter Stack cover template could not be applied".into());
        }
        _ => return Err(format!("Unsupported cover style: {}", st.cover_style)),
    };

    if st.cover_add_map {
        let _ = apply_cover_map_overlay(app, st);
    }
    Ok(style_name.to_string())
}
