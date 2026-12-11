use super::{CoverArtVals, DesignApp, PubgenState, Value, cover_art, ensure_swatch, json};
#[cfg(test)]
use super::{ai_cover, ai_cover_job};
use designcraft_imagegen as imagegen;

/// Index of the "Modern Horizon" cover style — the one traced from the reference annual-report
/// design, whose palette is navy + orange rather than the amber of the other presets.
#[cfg(test)]
pub(crate) const HORIZON_STYLE: usize = 7;

/// Index of the "Business Report" cover style — the navy/orange diagonal cover derived from the
/// business-report reference image, sharing the Horizon palette.
pub(crate) const BUSINESS_STYLE: usize = 8;

/// Index of the "Urban Angle" cover style — the diagonal-wedge cityscape cover derived from
/// `design-6.designcraft`, sharing the Report palette.
pub(crate) const URBAN_STYLE: usize = 9;

/// Index of the "Tri-Color Bands" cover style — the executive blue/green/orange template.
pub(crate) const TRICOLOR_STYLE: usize = 10;

/// Index of the "Prism Diamonds" cover style — the jewelled diamond cascade on a midnight field.
pub(crate) const PRISM_STYLE: usize = 11;

/// Index of the "Quarter Stack" cover style — the fanned cards on a warm paper field.
pub(crate) const QUARTER_STYLE: usize = 12;

pub(crate) const THEME_CORPORATE_NAVY: usize = 0;
pub(crate) const THEME_URBAN_TEAL: usize = 1;
pub(crate) const THEME_VIBRANT_TRICOLOR: usize = 2;
pub(crate) const THEME_EARTHY_CRAFT: usize = 3;
pub(crate) const THEME_BRS_WARM_ORANGE: usize = 4;
pub(crate) const THEME_CUSTOM: usize = 5;

#[cfg(test)]
#[allow(dead_code)]
pub(crate) const REPORT_THEME: usize = THEME_CORPORATE_NAVY;

pub(crate) const COVER_THEMES: &[&str] = &[
    "Corporate Navy & Orange",
    "Urban Teal & Marigold",
    "Vibrant Tri-Color (Blue–Green–Orange)",
    "Earthy Editorial Craft",
    "BRS Warm Orange & Peach",
    "Custom",
];

pub(crate) fn default_theme_for_cover_style(style: usize) -> usize {
    match style {
        0..=8 => THEME_CORPORATE_NAVY,
        URBAN_STYLE => THEME_URBAN_TEAL,
        TRICOLOR_STYLE | PRISM_STYLE => THEME_VIBRANT_TRICOLOR,
        QUARTER_STYLE => THEME_EARTHY_CRAFT,
        13 => THEME_BRS_WARM_ORANGE,
        _ => THEME_CORPORATE_NAVY,
    }
}

pub(crate) fn apply_cover_theme_preset(st: &mut PubgenState, preset_idx: usize) {
    st.cover_theme_preset = preset_idx;
    match preset_idx {
        THEME_CORPORATE_NAVY => {
            st.cover_color_primary = "#082641".into();
            st.cover_color_accent = "#f5871f".into();
            st.cover_color_dark = "#082641".into();
        }
        THEME_URBAN_TEAL => {
            st.cover_color_primary = "#034460".into();
            st.cover_color_accent = "#fcb91e".into();
            st.cover_color_dark = "#034460".into();
        }
        THEME_VIBRANT_TRICOLOR => {
            st.cover_color_primary = "#0088d2".into();
            st.cover_color_accent = "#f38b1e".into();
            st.cover_color_dark = "#0a2233".into();
        }
        THEME_EARTHY_CRAFT => {
            st.cover_color_primary = "#c75b39".into();
            st.cover_color_accent = "#e8a33d".into();
            st.cover_color_dark = "#1f2a44".into();
        }
        THEME_BRS_WARM_ORANGE => {
            st.cover_color_primary = "#f68839".into();
            st.cover_color_accent = "#febd27".into();
            st.cover_color_dark = "#f0c5b5".into();
        }
        _ => {}
    }
}

/// Select the palette the reference design uses, so a freshly picked Modern Horizon cover already
/// looks like the reference instead of the amber default.
#[cfg(test)]
pub(crate) fn apply_report_palette(st: &mut PubgenState) {
    apply_cover_theme_preset(st, THEME_CORPORATE_NAVY);
}

/// The traced design-6 palette: deep petrol navy and warm marigold.
#[cfg(test)]
#[allow(dead_code)]
pub(crate) fn apply_urban_palette(st: &mut PubgenState) {
    apply_cover_theme_preset(st, THEME_URBAN_TEAL);
}

/// Automatically applies the default color theme preset for the current cover style.
pub(crate) fn apply_cover_style_default_theme(st: &mut PubgenState) {
    let default_theme = default_theme_for_cover_style(st.cover_style);
    apply_cover_theme_preset(st, default_theme);
}

pub(crate) fn blend_hex(hex: &str, target: [f64; 3], t: f64) -> String {
    let rgb = designcraft_color::Color::from_hex(hex).map(|c| c.to_rgb()).unwrap_or([0.5, 0.5, 0.5]);
    let r = ((rgb[0] as f64 + (target[0] - rgb[0] as f64) * t).clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = ((rgb[1] as f64 + (target[1] - rgb[1] as f64) * t).clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = ((rgb[2] as f64 + (target[2] - rgb[2] as f64) * t).clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

pub(crate) fn build_template_palette_overrides(style: usize, primary: &str, accent: &str, dark: &str) -> serde_json::Map<String, serde_json::Value> {
    let mut map = serde_json::Map::new();
    map.insert("Primary".into(), serde_json::json!(primary));
    map.insert("Accent".into(), serde_json::json!(accent));
    map.insert("Dark".into(), serde_json::json!(dark));

    match style {
        // Templates 000-008: Navy-Orange-White
        0..=8 => {
            map.insert("R=8 G=38 B=65".into(), serde_json::json!(primary));
            map.insert("R=245 G=135 B=31".into(), serde_json::json!(accent));
            map.insert("R=255 G=155 B=35".into(), serde_json::json!(blend_hex(accent, [1.0, 1.0, 1.0], 0.12)));
            map.insert("R=208 G=114 B=26".into(), serde_json::json!(blend_hex(accent, [0.0, 0.0, 0.0], 0.15)));
            // Origami facet gradations (style 2)
            map.insert("R=255 G=145 B=33".into(), serde_json::json!(blend_hex(accent, [1.0, 1.0, 1.0], 0.08)));
            map.insert("R=240 G=132 B=30".into(), serde_json::json!(blend_hex(accent, [0.0, 0.0, 0.0], 0.06)));
            map.insert("R=225 G=124 B=28".into(), serde_json::json!(blend_hex(accent, [0.0, 0.0, 0.0], 0.14)));
            map.insert("R=220 G=121 B=27".into(), serde_json::json!(blend_hex(accent, [0.0, 0.0, 0.0], 0.20)));
            // Chevron medallion (style 3)
            map.insert("C=100 M=100 Y=0 K=0".into(), serde_json::json!(primary));
            // Honeycomb lines (style 4)
            map.insert("R=51 G=65 B=85".into(), serde_json::json!(blend_hex(dark, [1.0, 1.0, 1.0], 0.20)));
        }
        // Template 009: Urban Angle
        URBAN_STYLE => {
            map.insert("R=3 G=68 B=96".into(), serde_json::json!(primary));
            map.insert("R=252 G=185 B=30".into(), serde_json::json!(accent));
        }
        // Template 010: Tri-Color Bands
        TRICOLOR_STYLE => {
            map.insert("Cover Blue".into(), serde_json::json!(primary));
            map.insert("Cover Orange".into(), serde_json::json!(accent));
            map.insert("Cover Ink".into(), serde_json::json!(dark));
            let green_val = if accent.eq_ignore_ascii_case("#f38b1e") { "#74bf45".to_string() } else { blend_hex(primary, [0.45, 0.75, 0.27], 0.6) };
            map.insert("Cover Green".into(), serde_json::json!(green_val));
        }
        // Template 011: Prism Diamonds
        PRISM_STYLE => {
            map.insert("Prism Blue".into(), serde_json::json!(primary));
            map.insert("Prism Orange".into(), serde_json::json!(accent));
            map.insert("Prism Night".into(), serde_json::json!(dark));
            map.insert("Prism Deep".into(), serde_json::json!(blend_hex(dark, [0.05, 0.23, 0.31], 0.4)));
            map.insert("Prism Sky".into(), serde_json::json!(blend_hex(primary, [1.0, 1.0, 1.0], 0.45)));
            map.insert("Prism Mint".into(), serde_json::json!(blend_hex(accent, [0.75, 0.89, 0.80], 0.6)));
            map.insert("Prism Ice".into(), serde_json::json!(blend_hex(primary, [1.0, 1.0, 1.0], 0.85)));
            let green_val = if accent.eq_ignore_ascii_case("#f38b1e") { "#74bf45".to_string() } else { blend_hex(primary, [0.45, 0.75, 0.27], 0.5) };
            map.insert("Prism Green".into(), serde_json::json!(green_val));
        }
        // Template 012: Quarter Stack
        QUARTER_STYLE => {
            map.insert("Stack Clay".into(), serde_json::json!(primary));
            map.insert("Stack Marigold".into(), serde_json::json!(accent));
            map.insert("Stack Ink".into(), serde_json::json!(dark));
            let teal_val = if primary.eq_ignore_ascii_case("#c75b39") { "#2f6f6b".to_string() } else { blend_hex(primary, [0.18, 0.44, 0.42], 0.5) };
            map.insert("Stack Teal".into(), serde_json::json!(teal_val));
            let sage_val = if accent.eq_ignore_ascii_case("#e8a33d") { "#93a98c".to_string() } else { blend_hex(accent, [0.58, 0.66, 0.55], 0.5) };
            map.insert("Stack Sage".into(), serde_json::json!(sage_val));
            map.insert("Stack Blush".into(), serde_json::json!(blend_hex(accent, [1.0, 0.9, 0.85], 0.65)));
        }
        _ => {}
    }

    map
}

/// The world bounds of one item, read back through `document.inspect`.
pub(crate) fn item_bounds(app: &mut DesignApp, id: u64) -> Option<[f64; 4]> {
    fn scan(v: &Value, id: u64) -> Option<[f64; 4]> {
        let b = v.get("bounds").and_then(Value::as_array)?;
        if v.get("id").and_then(Value::as_u64) != Some(id) || b.len() != 4 {
            return None;
        }
        Some([b[0].as_f64()?, b[1].as_f64()?, b[2].as_f64()?, b[3].as_f64()?])
    }

    fn walk(v: &Value, id: u64) -> Option<[f64; 4]> {
        if let Some(b) = scan(v, id) {
            return Some(b);
        }
        match v {
            Value::Array(items) => items.iter().find_map(|it| walk(it, id)),
            Value::Object(obj) => obj.values().find_map(|it| walk(it, id)),
            _ => None,
        }
    }

    walk(&app.run("document.inspect", json!({})).ok()?, id)
}

/// The Pubgen sample-image folder, found from the working directory or the crate location
/// (tests run with the crate dir as the working directory, the app from the repo root).
fn sample_images_dir() -> Option<std::path::PathBuf> {
    let rel = std::path::Path::new("plan").join("pubgen").join("samples").join("images");
    if rel.is_dir() {
        return Some(rel);
    }
    let from_manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join(&rel);
    if from_manifest.is_dir() { Some(from_manifest) } else { None }
}

/// Resolve a cover image path: as given, relative to the repo/exe, or in the Pubgen sample images.
fn resolve_cover_image(path: &str) -> String {
    if std::path::Path::new(path).is_file() {
        return path.to_string();
    }
    if let Some(found) = resolve_template_path(path) {
        return found.to_string_lossy().to_string();
    }
    if let Some(name) = std::path::Path::new(path).file_name()
        && let Some(dir) = sample_images_dir()
    {
        let sample = dir.join(name);
        if sample.is_file() {
            return sample.to_string_lossy().to_string();
        }
    }
    path.to_string()
}

/// Resolve a user-supplied cover image link if it is non-empty, not an unbacked legacy default
/// placeholder, and resolves to an existing file on disk.
fn resolve_custom_cover_image(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if (trimmed == "outputs/city_skyline.jpg" || trimmed == "outputs/city_landscape.jpg") && !std::path::Path::new(trimmed).is_file() {
        return None;
    }
    let resolved = resolve_cover_image(trimmed);
    if std::path::Path::new(&resolved).is_file() { Some(resolved) } else { None }
}

/// Resolve `(skyline/hero, landscape)` cover images:
/// - Uses the user's custom cover card image(s) when provided (propagating a single custom image
///   to both slots so it applies across all cover templates).
/// - Falls back to `assets/templates/image_theme/` when no custom cover image is set.
fn resolve_cover_theme_images(skyline_input: &str, landscape_input: &str) -> (String, String) {
    let custom_hero = resolve_custom_cover_image(skyline_input);
    let custom_land = resolve_custom_cover_image(landscape_input);

    match (custom_hero, custom_land) {
        (Some(h), Some(l)) => (h, l),
        (Some(h), None) => (h.clone(), h),
        (None, Some(l)) => (l.clone(), l),
        (None, None) => {
            let hero_fallback = resolve_template_path("assets/templates/image_theme/image.jpg")
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| resolve_cover_image("outputs/city_skyline.jpg"));
            let land_fallback = [
                "assets/templates/image_theme/image_lanscape.jpg",
                "assets/templates/image_theme/images_lanscape.jpg",
                "assets/templates/image_theme/image_landscape.jpg",
                "assets/templates/image_theme/image.jpg",
            ]
            .into_iter()
            .find_map(resolve_template_path)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| resolve_cover_image("outputs/city_landscape.jpg"));
            (hero_fallback, land_fallback)
        }
    }
}

fn resolve_template_path(path: &str) -> Option<std::path::PathBuf> {
    let p = std::path::Path::new(path);
    if p.is_file() {
        return Some(p.to_path_buf());
    }
    let from_manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join(path);
    if from_manifest.is_file() {
        return Some(from_manifest);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        let from_exe = exe_dir.join(path);
        if from_exe.is_file() {
            return Some(from_exe);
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
        if it.label.contains("back_cover") || it.name.contains("back_cover") || it.label.contains("_back") || it.name.contains("_back") {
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
fn ensure_back_cover_slot(app: &mut DesignApp) -> Result<(), String> {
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
fn ensure_back_cover_on_left(app: &mut DesignApp) -> Result<(), String> {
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
fn keeps_on_back_cover(it: &designcraft_doc::Item) -> bool {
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
struct BackdropSample {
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
fn relative_luminance(rgb: [f64; 3]) -> f64 {
    let lin = |c: f64| {
        let c = c.clamp(0.0, 1.0);
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

/// WCAG contrast ratio between two relative luminances (1 = identical, 21 = black on white).
fn contrast_ratio(a: f64, b: f64) -> f64 {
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
fn hex_of(rgb: [f64; 3]) -> String {
    let c = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", c(rgb[0]), c(rgb[1]), c(rgb[2]))
}

/// A text colour that reads over `backdrop`: `None` when the brand colour already meets WCAG AA
/// (4.5:1) there, otherwise the brand hue blended towards white or black just far enough to reach
/// it, so the text keeps its identity instead of turning plain black or white.
fn readable_text_hex(brand: [f32; 3], backdrop: &[f64]) -> Option<String> {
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

pub(crate) fn get_cover_text_vals(st: &PubgenState) -> (&str, String, &str, &str, String, String) {
    let title_text = if st.cover_title.trim().is_empty() { "KARAWANG TIMUR" } else { st.cover_title.trim() };
    let raw_t2 = st.cover_title2.trim();
    let effective_t2 = if raw_t2 == "Title 2" && !st.cover_title_en.trim().is_empty() { "" } else { raw_t2 };
    let title2_text = if st.bilingual_output {
        let t2 = effective_t2;
        let ten = if !st.cover_title_en.trim().is_empty() {
            st.cover_title_en.trim()
        } else if st.translate_with_ai {
            st.translations.get(title_text.trim()).map(String::as_str).unwrap_or("")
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
        st.cover_title_en.trim().to_string()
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
    if super::ai_cover::preset_index(st.cover_style).is_some() {
        return super::ai_cover::execute_generate_ai_cover(app, st);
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

const INDONESIAN_MONTH_NAMES: [&str; 12] =
    ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"];

pub fn parse_flexible_date(raw: &str) -> Option<chrono::NaiveDate> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }

    // 1. Try Excel numeric serial date (e.g. "46296", "46296.0", "46266")
    if let Ok(num) = s.parse::<f64>() {
        let days = num.floor() as i64;
        // Excel 1900 date system (accounting for the 1900-02-29 leap-year bug)
        // Days 1..59: 1899-12-31 base. Days >= 60: 1899-12-30 base.
        let base = if days >= 60 {
            chrono::NaiveDate::from_ymd_opt(1899, 12, 30)
        } else if days > 0 {
            chrono::NaiveDate::from_ymd_opt(1899, 12, 31)
        } else {
            None
        };
        if let Some(base_date) = base
            && let Some(date) = base_date.checked_add_signed(chrono::Duration::days(days))
        {
            use chrono::Datelike;
            if (1900..=2100).contains(&date.year()) {
                return Some(date);
            }
        }
    }

    let date_part = s.split_whitespace().next().unwrap_or(s);

    // 2. Try ISO format: "YYYY-MM-DD"
    if let Ok(date) = chrono::NaiveDate::parse_from_str(date_part, "%Y-%m-%d") {
        return Some(date);
    }

    // 3. Try slash formats: "DD/MM/YYYY" or "D/M/YYYY"
    if let Ok(date) = chrono::NaiveDate::parse_from_str(date_part, "%d/%m/%Y") {
        return Some(date);
    }

    // 4. Try dash formats: "DD-MM-YYYY"
    if let Ok(date) = chrono::NaiveDate::parse_from_str(date_part, "%d-%m-%Y") {
        return Some(date);
    }

    None
}

pub fn format_indonesian_date(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    if let Some(date) = parse_flexible_date(s) {
        use chrono::Datelike;
        let day = date.day();
        let month_idx = (date.month().saturating_sub(1)) as usize;
        let month_name = INDONESIAN_MONTH_NAMES.get(month_idx).unwrap_or(&"");
        let year = date.year();
        return format!("{day} {month_name} {year}");
    }
    s.to_string()
}

pub fn format_indonesian_month_year(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    if let Some(date) = parse_flexible_date(s) {
        use chrono::Datelike;
        let month_idx = (date.month().saturating_sub(1)) as usize;
        let month_name = INDONESIAN_MONTH_NAMES.get(month_idx).unwrap_or(&"");
        let year = date.year();
        return format!("{month_name} {year}");
    }

    // If text already contains month name and/or year, e.g. "September 2026" or "October 2026"
    let lower = s.to_lowercase();
    let month_pairs = [
        (&["januari", "january", "jan"][..], "Januari"),
        (&["februari", "february", "feb"][..], "Februari"),
        (&["maret", "march", "mar"][..], "Maret"),
        (&["april", "apr"][..], "April"),
        (&["mei", "may"][..], "Mei"),
        (&["juni", "june", "jun"][..], "Juni"),
        (&["juli", "july", "jul"][..], "Juli"),
        (&["agustus", "august", "aug", "agt"][..], "Agustus"),
        (&["september", "sep"][..], "September"),
        (&["oktober", "october", "okt", "oct"][..], "Oktober"),
        (&["november", "nov"][..], "November"),
        (&["desember", "december", "des", "dec"][..], "Desember"),
    ];

    let mut found_month = None;
    for (aliases, id_name) in month_pairs {
        for alias in aliases {
            if lower.contains(alias) {
                found_month = Some(id_name);
                break;
            }
        }
        if found_month.is_some() {
            break;
        }
    }

    // Look for 4-digit year (1900..=2099)
    let year_re = regex::Regex::new(r"\b(19\d\d|20\d\d)\b").ok();
    let found_year = year_re.as_ref().and_then(|re| re.find(s)).map(|m| m.as_str());

    match (found_month, found_year) {
        (Some(m), Some(y)) => format!("{m} {y}"),
        (Some(m), None) => m.to_string(),
        _ => s.to_string(),
    }
}

pub fn execute_generate_brs_cover(app: &mut DesignApp, st: &PubgenState) -> Result<String, String> {
    execute_generate_brs_front_and_point(app, st)?;
    execute_generate_brs_back_cover(app, st)?;
    Ok("Cover pages generated successfully: Front Cover, Point Page, Back Cover (BPS Berita Resmi Statistik)".to_string())
}

pub fn format_agency_office(s: &str) -> String {
    let s = s.trim();
    if s.contains('\n') {
        return s.to_string();
    }
    for prefix in &["BADAN PUSAT STATISTIK ", "Badan Pusat Statistik ", "BPS "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            let p = prefix.trim();
            return format!("{p}\n{}", rest.trim());
        }
    }
    s.to_string()
}

pub fn execute_generate_brs_front_and_point(app: &mut DesignApp, st: &PubgenState) -> Result<String, String> {
    replace_existing_covers(app, st)?;
    let tpl_path = resolve_template_path("assets/templates/covers/brs/brs.designcraft")
        .ok_or("BRS cover template not found: assets/templates/covers/brs/brs.designcraft")?;
    let tpl_path_str = tpl_path.to_string_lossy().to_string();

    let cov_opt = st.excel_cover.as_ref();

    let raw_title = cov_opt.map(|c| c.title1.as_str()).filter(|s| !s.trim().is_empty()).unwrap_or(if st.cover_title.trim().is_empty() {
        "Perkembangan Nilai Tukar Petani"
    } else {
        st.cover_title.trim()
    });

    let raw_month = cov_opt
        .map(|c| c.release_month.as_str())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| cov_opt.map(|c| c.release_date.as_str()).filter(|s| !s.trim().is_empty()))
        .unwrap_or("");
    let fmt_month = format_indonesian_month_year(raw_month);

    let title_text = if !fmt_month.is_empty() && !raw_title.to_lowercase().contains(&fmt_month.to_lowercase()) {
        format!("{raw_title} {fmt_month}")
    } else {
        raw_title.to_string()
    };

    let release_no = cov_opt.map(|c| c.release_no.as_str()).unwrap_or("").trim();
    let release_date = cov_opt
        .map(|c| c.release_date.as_str())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| cov_opt.map(|c| c.release_month.as_str()).filter(|s| !s.trim().is_empty()))
        .unwrap_or("")
        .trim();
    let release_info = if !release_no.is_empty() {
        let fmt_date = format_indonesian_date(release_date);
        let prefix = if release_no.to_lowercase().starts_with("no") { "" } else { "No. " };
        if !fmt_date.is_empty() { format!("{prefix}{release_no}, {fmt_date}") } else { format!("{prefix}{release_no}") }
    } else {
        "No. 61/10/32/Th. XXVIII, 1 Oktober 2026".to_string()
    };

    let point_text = cov_opt
        .map(|c| c.point.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Nilai Tukar Petani Jawa Barat September 2026 sebesar 120,54 atau naik 0,99 persen dibandingkan Agustus 2026 (2018 = 100).");

    let raw_agency = if let Some(cov) = cov_opt
        && !cov.pub_office.trim().is_empty()
    {
        cov.pub_office.trim()
    } else if !st.cover_agency_text.trim().is_empty() && st.cover_agency_text.trim() != "BADAN PUSAT STATISTIK\nKABUPATEN KARAWANG" {
        st.cover_agency_text.trim()
    } else if let Some(cov) = cov_opt
        && !cov.agency.trim().is_empty()
    {
        cov.agency.trim()
    } else if let Some(cov) = cov_opt
        && !cov.pic_office.trim().is_empty()
    {
        cov.pic_office.trim()
    } else {
        "BADAN PUSAT STATISTIK\nPROVINSI JAWA BARAT"
    };
    let agency_text = format_agency_office(raw_agency);

    let base_dir = std::path::Path::new(&st.excel_source_path).parent();
    let resolve_img = |p: &str| -> String {
        let p = p.trim();
        if p.is_empty() {
            return String::new();
        }
        if std::path::Path::new(p).is_file() {
            return p.to_string();
        }
        if let Some(parent) = base_dir {
            let candidate = parent.join(p);
            if candidate.is_file() {
                return candidate.to_string_lossy().to_string();
            }
        }
        let sample_cand = std::path::Path::new("plan/pubgen/samples/brs").join(p);
        if sample_cand.is_file() {
            return sample_cand.to_string_lossy().to_string();
        }
        p.to_string()
    };

    let hero_path = resolve_img(cov_opt.map(|c| c.image_hero.as_str()).unwrap_or(""));
    let logo_path = resolve_img(if !st.cover_image_logo.trim().is_empty() {
        st.cover_image_logo.trim()
    } else {
        cov_opt.map(|c| c.logo.as_str()).unwrap_or("assets/862.png")
    });
    let qr_path = resolve_img(cov_opt.map(|c| c.qr_code.as_str()).unwrap_or("qr61.png"));
    let theme1_path = resolve_img(cov_opt.map(|c| c.image_theme1.as_str()).unwrap_or("theme1.png"));

    let points_text = if let Some(cov) = cov_opt
        && !cov.points_body.is_empty()
    {
        cov.points_body.join("\n")
    } else {
        String::new()
    };

    let mut front_text_slots = serde_json::Map::new();
    front_text_slots.insert("agency".into(), json!(agency_text));
    front_text_slots.insert("release_info".into(), json!(release_info));
    front_text_slots.insert("header_title".into(), json!("BERITA\u{2028}RESMI\u{2028}STATISTIK"));
    front_text_slots.insert("point".into(), json!(point_text));
    front_text_slots.insert("title".into(), json!(title_text));

    let mut front_image_slots = serde_json::Map::new();
    if !hero_path.is_empty() {
        front_image_slots.insert("hero".into(), json!(hero_path));
    }
    if !logo_path.is_empty() {
        front_image_slots.insert("logo".into(), json!(logo_path));
    }
    if !qr_path.is_empty() {
        front_image_slots.insert("qr".into(), json!(qr_path));
    }

    let had_single_blank_page = {
        let active = app.session.active();
        active.map(|s| s.doc.page_count() == 1 && s.doc.spreads.first().is_some_and(|sp| sp.items.is_empty())).unwrap_or(false)
    };

    app.run(
        "template.page.apply",
        json!({
            "path": tpl_path_str,
            "spread_index": 0,
            "before": 0,
            "slots": {
                "text": front_text_slots,
                "image": front_image_slots,
            }
        }),
    )
    .map_err(|e| format!("Failed to apply BRS front cover: {e}"))?;

    if had_single_blank_page {
        let _ = app.run("layout.pages.delete", json!({"pages": [1]}));
    }

    let mut point_text_slots = serde_json::Map::new();
    if !points_text.is_empty() {
        point_text_slots.insert("points_body".into(), json!(points_text));
    }
    let mut point_image_slots = serde_json::Map::new();
    if !theme1_path.is_empty() {
        point_image_slots.insert("theme1".into(), json!(theme1_path));
    }

    app.run(
        "template.page.apply",
        json!({
            "path": tpl_path_str,
            "spread_index": 1,
            "after": 0,
            "slots": {
                "text": point_text_slots,
                "image": point_image_slots,
            }
        }),
    )
    .map_err(|e| format!("Failed to apply BRS point page: {e}"))?;

    Ok("Front cover and point page generated (BPS Berita Resmi Statistik)".to_string())
}

pub fn execute_generate_brs_back_cover(app: &mut DesignApp, st: &PubgenState) -> Result<String, String> {
    let tpl_path = resolve_template_path("assets/templates/covers/brs/brs.designcraft")
        .ok_or("BRS cover template not found: assets/templates/covers/brs/brs.designcraft")?;
    let tpl_path_str = tpl_path.to_string_lossy().to_string();
    let cov_opt = st.excel_cover.as_ref();

    let base_dir = std::path::Path::new(&st.excel_source_path).parent();
    let resolve_img = |p: &str| -> String {
        let p = p.trim();
        if p.is_empty() {
            return String::new();
        }
        if std::path::Path::new(p).is_file() {
            return p.to_string();
        }
        if let Some(parent) = base_dir {
            let candidate = parent.join(p);
            if candidate.is_file() {
                return candidate.to_string_lossy().to_string();
            }
        }
        let sample_cand = std::path::Path::new("plan/pubgen/samples/brs").join(p);
        if sample_cand.is_file() {
            return sample_cand.to_string_lossy().to_string();
        }
        p.to_string()
    };

    let theme2_path = resolve_img(cov_opt.map(|c| c.image_theme2.as_str()).unwrap_or("theme2.png"));
    let pic_photo_path = resolve_img(cov_opt.map(|c| c.pic_photo.as_str()).unwrap_or("yana.jpg"));
    let qr_path = resolve_img(cov_opt.map(|c| c.qr_code.as_str()).unwrap_or("qr61.png"));
    let logo_path = resolve_img(if !st.cover_image_logo.trim().is_empty() {
        st.cover_image_logo.trim()
    } else {
        cov_opt.map(|c| c.logo.as_str()).unwrap_or("assets/862.png")
    });

    let pic_name = cov_opt.map(|c| c.pic_name.as_str()).filter(|s| !s.trim().is_empty()).unwrap_or("Yana Hendriana, S.ST");
    let contact_details = if let Some(cov) = cov_opt {
        let mut lines = Vec::new();
        if !cov.pic_position.trim().is_empty() {
            lines.push(cov.pic_position.trim().to_string());
        }
        if !cov.pic_office.trim().is_empty() {
            lines.push(cov.pic_office.trim().to_string());
        }
        if !cov.pic_phone.trim().is_empty() {
            lines.push(format!("Telp: {}", cov.pic_phone.trim()));
        }
        if !cov.pic_email.trim().is_empty() {
            lines.push(format!("E-mail: {}", cov.pic_email.trim()));
        }
        lines.join("\n")
    } else {
        "Ketua Tim Statistik Harga\nBPS Provinsi Jawa Barat\nTelp: (022) 7272595\nE-mail: yanah@bps.go.id".to_string()
    };
    let office_address = if !st.cover_office_address.trim().is_empty() {
        st.cover_office_address.trim()
    } else if let Some(cov) = cov_opt
        && !cov.office_address.trim().is_empty()
    {
        cov.office_address.trim()
    } else {
        "Jl. dr. Sutomo No. 6-8 Jakarta 10710\nTelp : (021) 3841195, 3842508, 3810291-4, Fax : (021) 3857046\nHomepage : http://www.bps.go.id   E-mail : bpshq@bps.go.id"
    };

    // Reserve the back cover's own page before the template's shapes are copied: with an even page
    // count the appended page would be the right page of the last body spread, and the parity
    // blank page inserted afterwards leaves a shape that bleeds past the cover's left edge behind
    // on it. Reserving first makes the shapes land on their final, lone left page.
    ensure_back_cover_slot(app)?;
    let page_count = app.session.active().map(|s| s.doc.page_count()).unwrap_or(2);
    let mut back_text_slots = serde_json::Map::new();
    back_text_slots.insert("contact_header".into(), json!("Untuk informasi lebih lanjut silakan hubungi:"));
    back_text_slots.insert("pic_name".into(), json!(pic_name));
    back_text_slots.insert("contact_details".into(), json!(contact_details));
    back_text_slots.insert("agency_back".into(), json!("BADAN PUSAT STATISTIK"));
    back_text_slots.insert("office_address".into(), json!(office_address));

    let mut back_image_slots = serde_json::Map::new();
    if !theme2_path.is_empty() {
        back_image_slots.insert("theme2".into(), json!(theme2_path));
    }
    if !pic_photo_path.is_empty() {
        back_image_slots.insert("pic_photo".into(), json!(pic_photo_path));
    }
    if !qr_path.is_empty() {
        back_image_slots.insert("qr_back".into(), json!(qr_path));
    }
    if !logo_path.is_empty() {
        back_image_slots.insert("logo_back".into(), json!(logo_path));
    }

    app.run(
        "template.page.apply",
        json!({
            "path": tpl_path_str,
            "spread_index": 2,
            "after": page_count.saturating_sub(1),
            "slots": {
                "text": back_text_slots,
                "image": back_image_slots,
            }
        }),
    )
    .map_err(|e| format!("Failed to apply BRS back cover: {e}"))?;

    ensure_back_cover_at_end(app);
    ensure_back_cover_on_left(app)?;

    Ok("Back cover generated successfully (BPS Berita Resmi Statistik)".to_string())
}

pub fn execute_generate_cover(app: &mut DesignApp, st: &PubgenState) -> Result<String, String> {
    if st.active_profile().id == "bps_brs" || st.cover_style == 13 {
        return execute_generate_brs_cover(app, st);
    }
    replace_existing_covers(app, st)?;
    let sname = execute_generate_front_cover(app, st)?;
    if st.cover_include_inside_back {
        execute_generate_inside_cover(app)?;
        execute_generate_back_cover(app, st)?;
        ensure_back_cover_at_end(app);
        Ok(format!("Cover pages generated successfully: Front Cover, Inside Cover, Back Cover ({sname})"))
    } else {
        Ok(format!("Cover page generated successfully ({sname})"))
    }
}

/// Dimensions of the first page (or standard A4 default if no document is open).
#[allow(dead_code)]
/// Overlays a stylized vector map on the front cover spread (Spread 0) based on `st.cover_add_map`.
pub fn apply_cover_map_overlay(app: &mut DesignApp, st: &PubgenState) -> Result<(), String> {
    let map = if st.cover_map_stock_idx == 999 && !st.cover_map_custom_path.trim().is_empty() {
        super::charts::stock_maps::load_cover_geo_map(&st.cover_map_custom_path)?
    } else {
        let stock_maps = super::charts::stock_maps::list_stock_cover_maps();
        if let Some(m) = stock_maps.get(st.cover_map_stock_idx) {
            super::charts::stock_maps::load_cover_geo_map(&m.path.to_string_lossy())?
        } else {
            super::charts::stock_maps::load_cover_geo_map("PANGKALAN")?
        }
    };

    let (pw, ph) = get_cover_page_dimensions(app);

    // Target rectangle for the map on the cover page.
    // Scaled larger and positioned across lower-middle to bottom right (behind textboxes).
    let target_rect = match st.cover_map_style {
        0 => {
            // Watermark / Background silhouette: large coverage
            designcraft_geom::Rect { x0: pw * 0.06, y0: ph * 0.34, x1: pw * 0.82, y1: ph * 0.90 }
        }
        1 => {
            // Accent Hero: prominent size in lower-center / right
            designcraft_geom::Rect { x0: pw * 0.06, y0: ph * 0.34, x1: pw * 0.82, y1: ph * 0.90 }
        }
        _ => {
            // Outlines:
            designcraft_geom::Rect { x0: pw * 0.06, y0: ph * 0.34, x1: pw * 0.82, y1: ph * 0.90 }
        }
    };

    let projected = map.project_features(target_rect);

    let primary = if st.cover_color_primary.trim().is_empty() { "#0072bc" } else { st.cover_color_primary.trim() };
    let accent = if st.cover_color_accent.trim().is_empty() { "#f5ab19" } else { st.cover_color_accent.trim() };
    let dark = if st.cover_color_dark.trim().is_empty() { "#122647" } else { st.cover_color_dark.trim() };

    let mut emitted_ids = Vec::new();

    for pf in &projected {
        let is_hi = map.features.get(pf.feature_idx).map(|f| f.is_highlighted()).unwrap_or(false);

        let (fill, stroke, stroke_weight) = match st.cover_map_style {
            0 => {
                // Watermark / Silhouette:
                if is_hi { (accent, primary, 1.25) } else { ("#F1F5F9", "#CBD5E1", 0.5) }
            }
            1 => {
                // Accent Hero:
                if is_hi { (accent, dark, 1.5) } else { (primary, "#FFFFFF", 0.75) }
            }
            _ => {
                // Outlines only:
                if is_hi { ("[None]", accent, 1.75) } else { ("[None]", "#94A3B8", 0.75) }
            }
        };

        for ring in &pf.polygons {
            if let Ok(id) = super::charts::emitter::emit_polygon(&mut app.session, 0, ring, fill, stroke, stroke_weight) {
                emitted_ids.push(id);
            }
        }
    }

    let group_id = if emitted_ids.len() > 1 {
        app.run("object.group", serde_json::json!({"ids": emitted_ids})).ok().and_then(|v| v.get("id").and_then(serde_json::Value::as_u64))
    } else {
        None
    };

    // Ensure the decorative map is positioned behind all textboxes and logo,
    // but in front of background shapes and hero/landscape photo frames.
    let map_item_ids: std::collections::HashSet<u64> = if let Some(gid) = group_id {
        let mut s = std::collections::HashSet::new();
        s.insert(gid);
        s
    } else {
        emitted_ids.into_iter().collect()
    };

    let _ = app.session.edit(|doc, _| {
        let non_empty_stories: std::collections::HashSet<_> =
            doc.stories.iter().filter(|(_, s)| !s.text.trim().is_empty()).map(|(&id, _)| id).collect();

        if let Some(sp) = doc.spreads.first_mut() {
            let sp = std::sync::Arc::make_mut(sp);
            let mut non_map_items = Vec::new();
            let mut map_items = Vec::new();

            for mut it in sp.items.iter().cloned() {
                if map_item_ids.contains(&it.id.0) {
                    std::sync::Arc::make_mut(&mut it).label = "cover:map".to_string();
                    map_items.push(it);
                } else {
                    non_map_items.push(it);
                }
            }

            // Find the last photo/hero/landscape item index among non_map_items.
            let last_photo_idx = non_map_items.iter().rposition(|it| {
                it.label.contains("landscape")
                    || it.label.contains("hero")
                    || it.label.contains("background")
                    || it.name.contains("landscape")
                    || it.name.contains("hero")
                    || it.name.contains("background")
                    || (it.graphic().is_some() && !it.label.contains("logo") && !it.name.contains("logo"))
            });

            // Find the insertion index: strictly after any background/photo items, and before all textboxes / logo.
            let insert_idx = if let Some(photo_idx) = last_photo_idx {
                let after_photo = non_map_items.iter().enumerate().skip(photo_idx + 1).find(|(_, it)| {
                    it.is_text_frame()
                        || it.label.contains("text")
                        || it.name.contains("text")
                        || it.label.contains("logo")
                        || it.name.contains("logo")
                });
                if let Some((idx, _)) = after_photo { idx } else { (photo_idx + 1).min(non_map_items.len()) }
            } else {
                non_map_items
                    .iter()
                    .position(|it| {
                        if it.label.contains("text") || it.name.contains("text") {
                            return true;
                        }
                        if let designcraft_doc::Content::Text(tf) = &it.content {
                            return non_empty_stories.contains(&tf.story);
                        }
                        false
                    })
                    .unwrap_or(non_map_items.len())
            };

            let mut reordered = Vec::with_capacity(non_map_items.len() + map_items.len());
            reordered.extend(non_map_items.drain(..insert_idx));
            reordered.extend(map_items);
            reordered.extend(non_map_items);
            sp.items = reordered.into();
            sp.relayout();
        }
        Ok(serde_json::Value::Null)
    });

    Ok(())
}

/// Directory holding generated cover images.
pub(crate) fn ai_cover_output_dir() -> std::path::PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    cwd.join("outputs").join("ai_covers")
}

/// Resolve generated cover output once so later placement never depends on process CWD.
pub(crate) fn ai_cover_output_path(filename: &str) -> std::path::PathBuf {
    ai_cover_output_dir().join(filename)
}

/// Aspect matching the portrait A4 `100_ai_base.designcraft` front cover.
pub(crate) fn ai_cover_aspect() -> imagegen::Aspect {
    super::ai_cover_job::aspect_for_dimensions(595.2755905511812, 841.8897637795277)
}

pub(crate) fn get_cover_page_dimensions(app: &DesignApp) -> (f64, f64) {
    let Some(s) = app.session.active() else { return (595.2755905511812, 841.8897637795277) };
    let Some(sp) = s.doc.spreads.first() else { return (595.2755905511812, 841.8897637795277) };
    let Some(p) = sp.pages.first() else { return (595.2755905511812, 841.8897637795277) };
    (p.width, p.height)
}

/// Apply the AI Base cover template (`100_ai_base.designcraft`) with the generated background image.
pub fn apply_ai_cover_result(app: &mut DesignApp, st: &PubgenState, bg_path: &str) -> Result<String, String> {
    let preset = super::ai_cover::preset(st.cover_style).ok_or_else(|| format!("Unsupported AI cover style: {}", st.cover_style))?;
    apply_ai_cover_front(app, st, bg_path)?;

    let sname = format!("AI {}", preset.name);
    if st.cover_include_inside_back {
        execute_generate_inside_cover(app)?;
        execute_generate_back_cover(app, st)?;
        ensure_back_cover_at_end(app);
        Ok(format!("Cover pages generated successfully: Front Cover, Inside Cover, Back Cover ({sname})"))
    } else {
        Ok(format!("Cover page generated successfully ({sname})"))
    }
}

/// Apply only the AI Base front cover page (no inside/back pages).
pub(crate) fn apply_ai_cover_front(app: &mut DesignApp, st: &PubgenState, bg_path: &str) -> Result<String, String> {
    let preset = super::ai_cover::preset(st.cover_style).ok_or_else(|| format!("Unsupported AI cover style: {}", st.cover_style))?;
    let palette = preset.palettes.get(st.cover_ai_palette).unwrap_or(&preset.palettes[0]);

    let tpl_path = "assets/templates/covers/100_ai_base.designcraft";
    let tpl_file = resolve_template_path(tpl_path).ok_or_else(|| format!("AI cover template not found: {tpl_path}"))?;
    let tpl_path_str = tpl_file.to_string_lossy().to_string();

    let (title_text, title2_text, year_text, volume_text, cat_text, code_text) = get_cover_text_vals(st);
    let agency_text = if st.cover_agency_text.trim().is_empty() { "BADAN PUSAT STATISTIK\nKABUPATEN KARAWANG" } else { st.cover_agency_text.trim() };
    let logo = resolve_cover_image(if st.cover_image_logo.trim().is_empty() { "outputs/bps_logo.png" } else { st.cover_image_logo.trim() });

    let primary = if st.cover_color_primary.trim().is_empty() { palette.primary } else { st.cover_color_primary.trim() };
    let accent = if st.cover_color_accent.trim().is_empty() { palette.accent } else { st.cover_color_accent.trim() };
    let dark = if st.cover_color_dark.trim().is_empty() { palette.dark } else { st.cover_color_dark.trim() };

    let mut text_slots = serde_json::Map::new();
    text_slots.insert("title".into(), json!(title_text));
    text_slots.insert("title#2".into(), json!(title2_text));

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
                "background": bg_path,
                "logo": logo,
            }
        },
        "palette": {
            "Primary": primary,
            "Accent": accent,
            "Dark": dark,
        }
    });
    if !st.doc_language.trim().is_empty() {
        apply_params["lang"] = json!(st.doc_language.trim());
    }

    // The template apply inserts a page before the seeded blank page. Remember the
    // seed so the leftover blank can be dropped after the apply.
    let had_single_blank_page =
        app.session.active().map(|s| s.doc.page_count() == 1 && s.doc.spreads.first().is_some_and(|sp| sp.items.is_empty())).unwrap_or(false);

    app.run("template.page.apply", apply_params).map_err(|e| format!("Failed to apply AI cover template: {e}"))?;

    crate::canvas::go_to_page(app, 0);

    // Clean up redundant title_en if empty or duplicate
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
            for item in &mut sp.items {
                if item.label.starts_with("#slot:image:background") || item.name.starts_with("#slot:image:background") {
                    let it = std::sync::Arc::make_mut(item);
                    it.label = format!("#slot:image:background #ai_preset:{}", preset.name);
                    let bounds = it.inner_bounds();
                    if let designcraft_doc::Content::Graphic(g) = &mut it.content {
                        g.fit_align = 5; // Center-Right: crop right half for Front Cover
                        if let Some(xf) = g.fitted(bounds, designcraft_doc::Fitting::FillProportionally) {
                            g.xf = xf;
                        }
                    }
                }
            }
            if !redundant_items.is_empty() {
                sp.items.retain(|it| !redundant_items.contains(&it.id));
            }
            sp.relayout();
        }
        doc.drop_orphan_frames();
        for sid in title_en_stories {
            if let Some(story) = doc.story_mut(sid) {
                for c in &mut story.chars {
                    c.format.over.font_style = Some("Italic".to_string());
                }
            }
        }
        Ok(())
    });

    // Drop the seeded blank page left behind by the template apply.
    if had_single_blank_page {
        let _ = app.run("layout.pages.delete", json!({ "pages": [1] }));
    }

    Ok(format!("Cover page generated successfully (AI {})", preset.name))
}

/// Trigger cover generation from the UI: style < 100 runs synchronously; style >= 100 spawns CoverJob.
pub fn trigger_generate_cover(app: &mut DesignApp, st: &mut PubgenState, ctx: egui::Context) {
    if super::ai_cover::preset_index(st.cover_style).is_none() {
        let res = execute_generate_cover(app, st);
        st.cover_status = Some(match res {
            Ok(msg) => (msg, true),
            Err(err) => (err, false),
        });
        return;
    }

    let Some(preset) = super::ai_cover::preset(st.cover_style) else {
        st.cover_status = Some((format!("Unsupported cover style: {}", st.cover_style), false));
        return;
    };

    if !st.excel_batch_covers.is_empty() && st.excel_batch_covers.len() > 1 {
        let aspect = ai_cover_aspect();
        let items: Vec<super::ai_cover_job::CoverBatchItem> = st
            .excel_batch_covers
            .iter()
            .map(|c| {
                let style = super::excel::cover_style_index(&c.style).unwrap_or(st.cover_style);
                let palette = super::ai_cover::preset(style)
                    .and_then(|p| p.palettes.iter().position(|pal| pal.name.eq_ignore_ascii_case(&c.palette)))
                    .unwrap_or(st.cover_ai_palette);
                let title = c.title1.clone();
                let seed = super::ai_cover_job::seed_from_title(&title);
                let prompt = if let Some(p) = super::ai_cover::preset(style) {
                    let pal = p.palettes.get(palette).unwrap_or(&p.palettes[0]);
                    super::ai_cover::build_prompt(p, pal)
                } else {
                    String::new()
                };
                let neg_prompt = imagegen::GenRequest::clean_cover_negative_prompt();
                let req = imagegen::GenRequest::new(prompt, neg_prompt, aspect, 18).with_seed(seed);
                let filename = format!("ai_cover_batch_{}_{}.png", style, seed);
                let output_path = ai_cover_output_path(&filename);
                super::ai_cover_job::CoverBatchItem {
                    title,
                    title2: c.title2.clone(),
                    title_en: c.title_en.clone(),
                    year: c.year.clone(),
                    volume: c.volume.clone(),
                    catalogue: c.catalogue.clone(),
                    code: c.code.clone(),
                    agency: c.agency.clone(),
                    logo: c.logo.clone(),
                    cover_style: style,
                    palette_index: palette,
                    req,
                    output_path,
                }
            })
            .collect();
        trigger_generate_cover_batch(app, st, items, ctx);
        return;
    }

    if !imagegen::compiled_in() {
        st.cover_status = Some(("AI Base covers need a build with --features ai-cover-online.".into(), false));
        return;
    }

    if !super::ai_cover::AiCoverSetupDialog::key_configured(app) {
        st.cover_status = Some(("AI Base needs a Cloudflare account: click AI Setup\u{2026} above to set up.".into(), false));
        return;
    }

    let palette = preset.palettes.get(st.cover_ai_palette).unwrap_or(&preset.palettes[0]);
    let prompt = super::ai_cover::build_prompt(preset, palette);
    let neg_prompt = imagegen::GenRequest::clean_cover_negative_prompt();
    // `100_ai_base.designcraft` is a portrait A4 front cover, not a landscape spread.
    let aspect = ai_cover_aspect();
    let (title_text, _, _, _, _, _) = get_cover_text_vals(st);
    let seed = super::ai_cover_job::seed_from_title(title_text);
    let req = imagegen::GenRequest::new(prompt, neg_prompt, aspect, 18).with_seed(seed);

    let Some(creds) = super::ai_cover::AiCoverSetupDialog::cover_credentials(&app.session.prefs) else {
        st.cover_status = Some(("The selected cover credential source is not usable — open AI Setup\u{2026} and verify again.".into(), false));
        return;
    };

    let timestamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let filename = format!("ai_cover_{}_{}_{}.png", st.cover_style, st.cover_ai_palette, timestamp);
    let output_path = ai_cover_output_path(&filename);

    let job = super::ai_cover_job::CoverJob::spawn_creds(creds, req, output_path, ctx);
    st.cover_job = Some(job);
    st.cover_status = Some(("Generating AI cover\u{2026}".into(), true));
}

/// Apply one completed cover background to a spread in the document.
pub fn apply_ai_cover_batch_item(app: &mut DesignApp, st: &PubgenState, title: &str, bg_path: &str) -> Result<String, String> {
    let preset = super::ai_cover::preset(st.cover_style).unwrap_or(&super::ai_cover::AI_PRESETS[0]);
    let palette = preset.palettes.get(st.cover_ai_palette).unwrap_or(&preset.palettes[0]);
    let tpl_path = "assets/templates/covers/100_ai_base.designcraft";
    let tpl_file = resolve_template_path(tpl_path).ok_or_else(|| format!("AI cover template not found: {tpl_path}"))?;
    let tpl_path_str = tpl_file.to_string_lossy().to_string();

    let logo = resolve_cover_image(if st.cover_image_logo.trim().is_empty() { "outputs/bps_logo.png" } else { st.cover_image_logo.trim() });
    let agency_text = if st.cover_agency_text.trim().is_empty() { "BADAN PUSAT STATISTIK\nKABUPATEN KARAWANG" } else { st.cover_agency_text.trim() };
    let primary = if st.cover_color_primary.trim().is_empty() { palette.primary } else { st.cover_color_primary.trim() };
    let accent = if st.cover_color_accent.trim().is_empty() { palette.accent } else { st.cover_color_accent.trim() };
    let dark = if st.cover_color_dark.trim().is_empty() { palette.dark } else { st.cover_color_dark.trim() };

    let mut text_slots = serde_json::Map::new();
    text_slots.insert("title".into(), json!(title));
    text_slots.insert("title#2".into(), json!(st.cover_title2));
    text_slots.insert("year".into(), json!(st.cover_year));
    text_slots.insert("volume".into(), json!(st.cover_volume));
    text_slots.insert("catalogue".into(), json!(st.cover_catalogue));
    text_slots.insert("code".into(), json!(st.cover_code_num));
    text_slots.insert("agency".into(), json!(agency_text));

    let mut apply_params = json!({
        "path": tpl_path_str,
        "slots": {
            "text": text_slots,
            "image": {
                "background": bg_path,
                "logo": logo,
            }
        },
        "palette": {
            "Primary": primary,
            "Accent": accent,
            "Dark": dark,
        }
    });
    if !st.doc_language.trim().is_empty() {
        apply_params["lang"] = json!(st.doc_language.trim());
    }

    app.run("template.page.apply", apply_params).map_err(|e| format!("Failed to apply AI cover template: {e}"))?;

    let _ = app.session.edit(|doc, _| {
        if let Some(sp) = doc.spreads.last_mut() {
            let sp = std::sync::Arc::make_mut(sp);
            if let Some(pg) = sp.pages.first_mut() {
                pg.margins = designcraft_doc::Margins::uniform(0.0);
                pg.local_margins = true;
            }
            for item in &mut sp.items {
                if item.label.starts_with("#slot:image:background") || item.name.starts_with("#slot:image:background") {
                    let it = std::sync::Arc::make_mut(item);
                    it.label = format!("#slot:image:background #ai_preset:{}", preset.name);
                    let bounds = it.inner_bounds();
                    if let designcraft_doc::Content::Graphic(g) = &mut it.content {
                        g.fit_align = 5; // Center-Right: crop right half for Front Cover
                        if let Some(xf) = g.fitted(bounds, designcraft_doc::Fitting::FillProportionally) {
                            g.xf = xf;
                        }
                    }
                }
            }
            sp.relayout();
        }
        Ok(())
    });

    Ok(format!("Cover applied for {title}"))
}

/// Trigger a batch of publication covers: checks re-run skip, pre-flight quota, and spawns worker.
pub fn trigger_generate_cover_batch(app: &mut DesignApp, st: &mut PubgenState, items: Vec<super::ai_cover_job::CoverBatchItem>, ctx: egui::Context) {
    if !imagegen::compiled_in() {
        st.cover_status = Some(("AI Base covers need a build with --features ai-cover-online.".into(), false));
        return;
    }
    if !super::ai_cover::AiCoverSetupDialog::key_configured(app) {
        st.cover_status = Some(("AI Base needs a Cloudflare account: click AI Setup\u{2026} above to set up.".into(), false));
        return;
    }

    // Filter out already generated covers
    let active_doc = app.session.active().map(|a| a.doc.clone());
    let mut pending_items = Vec::new();
    let mut already_generated = 0usize;

    for item in items {
        let preset_name = super::ai_cover::preset(item.cover_style).map(|p| p.name).unwrap_or("");
        if let Some(doc) = &active_doc
            && super::ai_cover_job::cover_page_exists(doc, &item.title, preset_name)
        {
            already_generated += 1;
            continue;
        }
        pending_items.push(item);
    }

    if pending_items.is_empty() {
        let msg = format!("All {already_generated} publication cover(s) already exist in document.");
        st.cover_status = Some((msg.clone(), true));
        st.card1_status = Some((msg.clone(), true));
        st.card3_status = Some((msg, true));
        return;
    }

    // Pre-flight quota estimate: if N > MAX_SAFE_FREE_BATCH, ask confirmation
    if let Some(warning) = super::ai_cover_job::preflight_quota_warning(pending_items.len()) {
        st.cover_batch_pending = Some(pending_items);
        st.cover_status = Some((warning.clone(), false));
        st.card1_status = Some((warning.clone(), false));
        st.card3_status = Some((warning, false));
        return;
    }

    trigger_generate_cover_batch_confirmed(app, st, pending_items, ctx);
}

/// Execute batch cover job after quota confirmation or when batch fits within safe limits.
pub fn trigger_generate_cover_batch_confirmed(
    app: &mut DesignApp,
    st: &mut PubgenState,
    items: Vec<super::ai_cover_job::CoverBatchItem>,
    ctx: egui::Context,
) {
    let Some(creds) = super::ai_cover::AiCoverSetupDialog::cover_credentials(&app.session.prefs) else {
        st.cover_status = Some(("The selected cover credential source is not usable — open AI Setup\u{2026} and verify again.".into(), false));
        return;
    };
    let job = super::ai_cover_job::CoverJob::spawn_batch_creds(creds, items, ctx);
    st.cover_job = Some(job);
    st.cover_status = Some(("Generating AI covers\u{2026}".into(), true));
}
pub(super) fn add_cover_text_frame(
    app: &mut DesignApp,
    spread: usize,
    rect: [f64; 4],
    text: &str,
    color: &str,
    font_family: &str,
    font_style: &str,
    size: f64,
    leading: Option<f64>,
    tracking: Option<f64>,
    align: &str,
) -> Result<u64, String> {
    let res = app
        .run(
            "frame.create",
            json!({
                "spread": spread,
                "rect": rect,
                "content": "text",
                "text": text,
                "caret": false,
            }),
        )
        .map_err(|e| format!("frame.create failed for '{text}': {e}"))?;

    let id = res.get("id").and_then(Value::as_u64).ok_or("Missing frame id")?;
    let story = res.get("story").and_then(Value::as_u64);

    let mut char_attrs = json!({
        "fontFamily": font_family,
        "fontStyle": font_style,
        "size": size,
    });
    if let Some(lead) = leading {
        char_attrs["leading"] = json!({"kind": "points", "value": lead});
    }
    if let Some(track) = tracking {
        char_attrs["tracking"] = json!(track);
    }

    if let Some(sid) = story {
        let _ = app.run("text.select", json!({"story": sid, "anchor": 0, "focus": text.len()}));
        let _ = app.run("object.color", json!({"color": color, "text": true}));
        let _ = app.run("type.char", json!({"attrs": char_attrs.clone()}));
        let _ = app.run("type.para", json!({"attrs": {"align": align}}));
    }

    let _ = app.run("selection.set", json!({"ids": [id]}));
    let _ = app.run("object.color", json!({"color": color, "text": true}));
    let _ = app.run("type.char", json!({"attrs": char_attrs}));
    let _ = app.run("type.para", json!({"attrs": {"align": align}}));

    Ok(id)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::state::default_cover_title;
    #[allow(clippy::wildcard_imports)]
    use super::super::*;
    use super::*;

    #[test]
    fn test_cover_card_carries_one_title_and_a_second_title_line() {
        let st = PubgenState::default();
        // The card takes a single headline and keeps the second headline line, with its dummy text.
        assert_eq!(st.cover_title, default_cover_title());
        assert_eq!(st.cover_title2, "Title 2");
    }

    #[test]
    fn test_export_design_3_sample() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
        let mut st = PubgenState {
            cover_style: 5,
            cover_color_primary: "#6c5ce7".into(),
            cover_color_accent: "#a29bfe".into(),
            cover_color_dark: "#1e293b".into(),
            ..PubgenState::default()
        };
        st.cover_image_skyline = root.join("outputs").join("city_skyline.jpg").to_string_lossy().to_string();
        st.cover_image_logo = root.join("outputs").join("bps_logo.png").to_string_lossy().to_string();
        execute_generate_cover(&mut app, &st).unwrap();
        let _ = app.run("layout.pages.delete", json!({"page": 1}));
        // A scratch file, never `design-3.designcraft`: running the tests used to overwrite that
        // tracked sample with every run (the scratch document is the default page size, not the
        // size the sample was drawn at), so the export must not touch it.
        let path = std::env::temp_dir().join(format!("designcraft-cover-style-5-{}.designcraft", std::process::id()));
        let res = app.run("file.saveAs", json!({"path": path.to_string_lossy()}));
        assert!(res.is_ok(), "Failed to save: {res:?}");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_export_design_4_sample() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
        let st = PubgenState {
            cover_style: 6,
            cover_image_skyline: root.join("outputs").join("city_skyline.jpg").to_string_lossy().to_string(),
            cover_image_logo: root.join("outputs").join("bps_logo.png").to_string_lossy().to_string(),
            ..PubgenState::default()
        };
        execute_generate_cover(&mut app, &st).unwrap();
        let _ = app.run("layout.pages.delete", json!({"page": 1}));
        // A scratch file, never `design-4.designcraft`: that one is the hand-authored reference this
        // style was derived from, so the export must not overwrite it.
        let path = std::env::temp_dir().join(format!("designcraft-cover-style-6-{}.designcraft", std::process::id()));
        let res = app.run("file.saveAs", json!({"path": path.to_string_lossy()}));
        assert!(res.is_ok(), "Failed to save: {res:?}");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_cover_style_8_text_is_options_only() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let st = PubgenState { cover_style: BUSINESS_STYLE, ..PubgenState::default() };
        execute_generate_cover(&mut app, &st).unwrap();

        let active = app.session.active().unwrap();
        let allowed = [
            "KECAMATAN",
            "KABUPATEN",
            "KARAWANG TIMUR",
            "KARAWANG\nTIMUR",
            "2026",
            "VOLUME 23",
            "KATALOG BPS",
            "ISSN",
            "ISBN",
            "BADAN PUSAT STATISTIK",
            "DALAM ANGKA",
            "TITLE 2",
            "20",
            "26",
        ];
        for story in active.doc.stories.values() {
            if story.text.is_empty() {
                continue;
            }
            for banned in ["COMPANY NAME", "YOUR HEADLINE HERE", "LOREM IPSUM", "BUSINESS REPORT 2050"] {
                assert!(!story.text.contains(banned), "template text '{banned}' must not reach the cover: {}", story.text);
            }
            let upper = story.text.to_uppercase();
            assert!(allowed.iter().any(|a| upper.contains(a)), "text must come from the cover options: {}", story.text);
        }

        // The headline title stays on one full-width line (it used to hyphenate across two).
        let title = active.doc.stories.values().find(|s| s.text.contains("KARAWANG")).expect("the title story");
        assert!(!title.text.contains('\n'), "the headline title stays on one line: {}", title.text);

        // Every object on the cover is upright: the wedges carry the angles, not the type.
        let turned =
            active.doc.spreads.iter().flat_map(|s| s.items.iter()).any(|it| designcraft_geom::decompose::decompose(it.xf).rotation.abs() > 1.0);
        assert!(!turned, "every object on the Business Report cover is upright");
    }

    #[test]
    fn test_export_design_5_sample() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        // A4: the size the cover designs are drawn for.
        app.run("file.new", json!({"width": 595.275591, "height": 841.889764})).unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
        let mut st = PubgenState {
            cover_style: HORIZON_STYLE,
            cover_image_skyline: root.join("outputs").join("city_skyline.jpg").to_string_lossy().to_string(),
            cover_image_logo: root.join("outputs").join("bps_logo.png").to_string_lossy().to_string(),
            ..PubgenState::default()
        };
        apply_report_palette(&mut st);
        execute_generate_cover(&mut app, &st).unwrap();
        let _ = app.run("layout.pages.delete", json!({"page": 1}));
        // A scratch file, never `design-5.designcraft`: that one is the traced reference this style
        // was derived from, so the export must not overwrite it.
        let path = std::env::temp_dir().join(format!("designcraft-cover-style-7-{}.designcraft", std::process::id()));
        let res = app.run("file.saveAs", json!({"path": path.to_string_lossy()}));
        assert!(res.is_ok(), "Failed to save: {res:?}");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_cover_style_9_text_is_options_only() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let st = PubgenState { cover_style: URBAN_STYLE, ..PubgenState::default() };
        execute_generate_cover(&mut app, &st).unwrap();

        let active = app.session.active().unwrap();
        let allowed = ["KECAMATAN", "KARAWANG", "2026", "20", "26", "VOLUME", "KATALOG", "ISSN", "ISBN", "BADAN PUSAT", "DALAM ANGKA", "TITLE 2"];
        for story in active.doc.stories.values() {
            if story.text.is_empty() {
                continue;
            }
            let upper = story.text.to_uppercase();
            assert!(allowed.iter().any(|a| upper.contains(a)), "text must come from the cover options: {}", story.text);
        }
    }

    #[test]
    fn test_cover_style_10_uses_the_tri_color_template() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let st = PubgenState {
            cover_style: TRICOLOR_STYLE,
            cover_title: "KECAMATAN KARAWANG TIMUR".into(),
            cover_title2: "DALAM ANGKA".into(),
            ..PubgenState::default()
        };
        let res = execute_generate_cover(&mut app, &st);
        assert!(res.is_ok(), "Tri-Color Bands must apply its template: {res:?}");

        let active = app.session.active().unwrap();
        // The template brings its own three-colour swatches.
        for name in ["Cover Blue", "Cover Green", "Cover Orange"] {
            assert!(active.doc.swatches.iter().any(|s| s.name == name), "swatch `{name}` comes with the template");
        }
        let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
        assert!(texts.iter().any(|t| t.contains("KARAWANG TIMUR")), "the headline is bound: {texts:?}");
        assert!(texts.iter().any(|t| t.contains("DALAM ANGKA")), "the second headline line is bound: {texts:?}");
    }

    #[test]
    fn test_cover_style_11_uses_the_prism_diamonds_template() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let st = PubgenState {
            cover_style: PRISM_STYLE,
            cover_title: "KESEJAHTERAAN RAKYAT".into(),
            cover_title2: "DALAM ANGKA".into(),
            ..PubgenState::default()
        };
        let res = execute_generate_cover(&mut app, &st);
        assert!(res.is_ok(), "Prism Diamonds must apply its template: {res:?}");

        let active = app.session.active().unwrap();
        // The template brings its own midnight and jewel swatches.
        for name in ["Prism Night", "Prism Deep", "Prism Blue", "Prism Green", "Prism Orange", "Prism Mint", "Prism Ice", "Prism Sky"] {
            assert!(active.doc.swatches.iter().any(|s| s.name == name), "swatch `{name}` comes with the template");
        }
        let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
        assert!(texts.iter().any(|t| t.contains("KESEJAHTERAAN RAKYAT")), "the headline is bound: {texts:?}");
        assert!(texts.iter().any(|t| t.contains("DALAM ANGKA")), "the second headline line is bound: {texts:?}");
        // The photograph is cut as a diamond, not boxed in a rectangle.
        let hero = active
            .doc
            .spreads
            .iter()
            .flat_map(|s| s.items.iter())
            .find(|it| it.label == "#slot:image:hero")
            .expect("the hero photograph frame comes with the template");
        assert_eq!(hero.path.subpaths.first().map(|p| p.anchors.len()), Some(4), "the hero frame is a diamond");
    }

    #[test]
    fn test_cover_style_12_uses_the_quarter_stack_template() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let st = PubgenState {
            cover_style: QUARTER_STYLE,
            cover_title: "KESEJAHTERAAN RAKYAT".into(),
            cover_title2: "DALAM ANGKA".into(),
            ..PubgenState::default()
        };
        let res = execute_generate_cover(&mut app, &st);
        assert!(res.is_ok(), "Quarter Stack must apply its template: {res:?}");

        let active = app.session.active().unwrap();
        // The template brings its own warm palette.
        for name in ["Stack Paper", "Stack Ink", "Stack Clay", "Stack Marigold", "Stack Sage", "Stack Blush", "Stack Teal"] {
            assert!(active.doc.swatches.iter().any(|s| s.name == name), "swatch `{name}` comes with the template");
        }
        let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
        assert!(texts.iter().any(|t| t.contains("KESEJAHTERAAN RAKYAT")), "the headline is bound: {texts:?}");
        assert!(texts.iter().any(|t| t.contains("DALAM ANGKA")), "the second headline line is bound: {texts:?}");
        // The photograph sits in a card with exactly one rounded corner.
        let hero = active
            .doc
            .spreads
            .iter()
            .flat_map(|s| s.items.iter())
            .find(|it| it.label == "#slot:image:hero")
            .expect("the hero photograph frame comes with the template");
        let rounded = hero.corners.corners.iter().filter(|c| c.shape != designcraft_geom::corners::CornerShape::None).count();
        assert_eq!(rounded, 1, "the hero card rounds one corner only: {:?}", hero.corners.corners);
    }

    #[test]
    fn test_cover_style_6_text_is_options_only() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let st = PubgenState { cover_style: 6, ..PubgenState::default() };
        execute_generate_cover(&mut app, &st).unwrap();

        let active = app.session.active().unwrap();
        let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
        // The only sources of cover text: the Publication Cover options and the fixed suffix.
        let allowed = [
            "KECAMATAN",
            "KABUPATEN",
            "KARAWANG TIMUR",
            "KARAWANG\nTIMUR",
            "2026",
            "VOLUME 23",
            "KATALOG BPS",
            "ISSN",
            "ISBN",
            "BADAN PUSAT STATISTIK",
            "DALAM ANGKA",
            "TITLE 2",
        ];
        for text in &texts {
            if text.is_empty() {
                continue;
            }
            // Nothing from the reference template survives: no brand, no lorem, no subtitle.
            for banned in ["COMPANY NAME", "YOUR HEADLINE HERE", "LOREM IPSUM", "BUSINESS REPORT"] {
                assert!(!text.contains(banned), "template text '{banned}' must not reach the cover: {text}");
            }
            let upper = text.to_uppercase();
            assert!(allowed.iter().any(|a| upper.contains(a)), "text must come from the cover options: {text}");
        }

        // The year sits upright and centred in the forward wedge, and the title runs on one line.
        let year = active.doc.stories.values().find(|s| s.text == "2026").expect("the year story");
        assert_eq!(year.paras[0].para.align, Some(designcraft_doc::Align::Center), "the year is centred in the wedge");
        let title = active.doc.stories.values().find(|s| s.text.contains("KARAWANG")).expect("the title story");
        assert!(!title.text.contains('\n'), "the headline title stays on one line: {}", title.text);

        let turned =
            active.doc.spreads.iter().flat_map(|s| s.items.iter()).any(|it| designcraft_geom::decompose::decompose(it.xf).rotation.abs() > 1.0);
        assert!(!turned, "every object on the Diagonal Arrow cover is upright");
    }

    #[test]
    fn test_cover_style_7_text_is_options_only_and_position_locked() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let st = PubgenState { cover_style: HORIZON_STYLE, ..PubgenState::default() };
        execute_generate_cover(&mut app, &st).unwrap();

        let active = app.session.active().unwrap();
        let (si, pi) = active.doc.page_loc(0).unwrap();
        let page = active.doc.spreads[si].pages[pi].bounds();

        // Nothing but the cover options and the fixed suffix reaches the page.
        let allowed = [
            "KECAMATAN",
            "KABUPATEN",
            "KARAWANG TIMUR",
            "KARAWANG\nTIMUR",
            "2026",
            "VOLUME 23",
            "KATALOG BPS",
            "ISSN",
            "ISBN",
            "BADAN PUSAT STATISTIK",
            "DALAM ANGKA",
            "TITLE 2",
        ];
        for story in active.doc.stories.values() {
            if story.text.is_empty() {
                continue;
            }
            for banned in ["COMPANY NAME", "YOUR HEADLINE HERE", "LOREM IPSUM", "BUSINESS REPORT"] {
                assert!(!story.text.contains(banned), "template text '{banned}' must not reach the cover: {}", story.text);
            }
            let upper = story.text.to_uppercase();
            assert!(allowed.iter().any(|a| upper.contains(a)), "text must come from the cover options: {}", story.text);
        }

        // Bounds of every text frame, keyed by the story it flows.
        let placed: Vec<(String, designcraft_geom::Rect)> = active.doc.spreads[si]
            .items
            .iter()
            .filter_map(|it| match &it.content {
                designcraft_doc::Content::Text(tf) => active.doc.story(tf.story).map(|s| (s.text.clone(), it.bounds())),
                _ => None,
            })
            .collect();
        let frame = |needle: &str| {
            placed.iter().find(|(text, _)| text.contains(needle)).map(|(_, r)| *r).unwrap_or_else(|| panic!("no frame holds '{needle}'"))
        };
        let frame_exact = |text_wanted: &str| {
            placed.iter().find(|(text, _)| text == text_wanted).map(|(_, r)| *r).unwrap_or_else(|| panic!("no frame holds exactly '{text_wanted}'"))
        };

        // Position lock: catalogue, then ISSN/ISBN, in the top-right corner over the photograph.
        let cat = frame("Katalog BPS");
        let code = frame("ISSN");
        assert!(cat.y1 < page.y0 + 60.0 && cat.x0 > page.center().x, "the catalogue sits in the top-right: {cat:?}");
        assert!(code.y0 >= cat.y1 - 1.0 && code.y1 < page.y0 + 70.0, "ISSN/ISBN sit under the catalogue: {code:?}");

        // Headline: the title and its second line down the left of the dark block.
        let title = frame("KARAWANG");
        let suffix = frame("Title 2");
        assert!(title.y0 < suffix.y0 && title.y1 <= suffix.y0 + 5.0, "headline order: {title:?} {suffix:?}");
        assert!(suffix.y1 < page.y0 + 740.0, "the headline sits inside the dark block: {suffix:?}");

        // Year in the accent block, with the volume directly underneath it.
        let year = frame_exact("2026");
        let volume = frame("Volume");
        assert!(year.x0 > page.center().x, "the year sits in the accent block: {year:?}");
        assert!(volume.y0 >= year.y1 - 1.0, "the volume sits directly under the year: {year:?} {volume:?}");

        // Position lock: agency logo text in the bottom-left corner.
        let agency = frame("BADAN PUSAT STATISTIK");
        assert!(agency.y0 > page.y0 + 700.0 && agency.x0 < page.center().x, "the agency sits in the bottom-left: {agency:?}");

        // Every object is upright: nothing on this cover is rotated.
        let turned =
            active.doc.spreads.iter().flat_map(|s| s.items.iter()).any(|it| designcraft_geom::decompose::decompose(it.xf).rotation.abs() > 1.0);
        assert!(!turned, "every object on the Modern Horizon cover is upright");
    }

    /// A paragraph list nests chapter titles over the heading styles the RTF imports carry.
    #[test]
    fn test_cover_bilingual() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        // 1. Single Lang mode (bilingual_output = false)
        let mut st = PubgenState {
            cover_style: 0,
            cover_title: "KARAWANG TIMUR".into(),
            cover_title2: "DALAM ANGKA".into(),
            cover_title_en: "IN FIGURES".into(),
            bilingual_output: false,
            ..Default::default()
        };

        let res = execute_generate_cover(&mut app, &st);
        assert!(res.is_ok(), "execute_generate_cover single lang should succeed: {res:?}");

        let active = app.session.active().unwrap();
        let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
        assert!(texts.iter().any(|t| t.contains("KARAWANG TIMUR")), "Should contain ID title: {texts:?}");
        assert!(texts.iter().any(|t| t.contains("DALAM ANGKA")), "Should contain ID title2: {texts:?}");
        assert!(!texts.iter().any(|t| t.contains("IN FIGURES")), "Should NOT contain title_en when bilingual_output is false: {texts:?}");

        // 2. Dual Lang mode (bilingual_output = true)
        let mut app_dual = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app_dual.run("file.new", json!({})).unwrap();
        st.bilingual_output = true;

        let res_dual = execute_generate_cover(&mut app_dual, &st);
        assert!(res_dual.is_ok(), "execute_generate_cover dual lang should succeed: {res_dual:?}");

        let active_dual = app_dual.session.active().unwrap();
        let texts_dual: Vec<String> = active_dual.doc.stories.values().map(|s| s.text.clone()).collect();
        assert!(texts_dual.iter().any(|t| t.contains("KARAWANG TIMUR")), "Should contain ID title: {texts_dual:?}");
        assert!(texts_dual.iter().any(|t| t.contains("DALAM ANGKA")), "Should contain ID title2: {texts_dual:?}");
        assert!(texts_dual.iter().any(|t| t.contains("IN FIGURES")), "Should contain title_en in bilingual mode: {texts_dual:?}");

        // 3. User scenario: title2 in template already contains the English title (test across all 13 styles)
        for style in 0..13 {
            let mut app_s = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
            app_s.run("file.new", json!({})).unwrap();
            let st_s = PubgenState {
                cover_style: style,
                cover_title: "KECAMATAN KARAWANG".into(),
                cover_title2: "EAST KARAWANG DISTRICT IN FIGURES".into(),
                cover_title_en: "EAST KARAWANG DISTRICT IN FIGURES".into(),
                bilingual_output: true,
                ..Default::default()
            };
            let res_s = execute_generate_cover(&mut app_s, &st_s);
            assert!(res_s.is_ok(), "Style {style} should succeed: {res_s:?}");
            let active_s = app_s.session.active().unwrap();
            let texts_s: Vec<String> = active_s.doc.stories.values().map(|s| s.text.clone()).collect();
            let count_en = texts_s.iter().filter(|t| t.contains("EAST KARAWANG DISTRICT IN FIGURES")).count();
            assert_eq!(count_en, 1, "Style {style}: English title must appear exactly once, got {count_en}: {texts_s:?}");
            let en_story = active_s.doc.stories.values().find(|s| s.text.contains("EAST KARAWANG DISTRICT IN FIGURES")).unwrap();
            let has_bold_italic = en_story.chars.iter().any(|r| r.format.over.font_style.as_deref() == Some("Bold Italic"));
            assert!(has_bold_italic, "Style {style}: English title runs must be Bold Italic: {:?}", en_story.chars);
        }
    }

    /// A facing document keeps the back cover on the left (verso) page of a spread of its own, as
    /// page 1 keeps the front cover on the right.
    #[test]
    fn the_back_cover_lands_on_a_left_page_of_its_own_spread() {
        for pages in 2..=6usize {
            let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
            app.run("file.new", json!({ "preset": "A4", "pages": pages, "facingPages": true })).unwrap();
            let st = PubgenState::default();
            execute_generate_back_cover(&mut app, &st).unwrap();
            let active = app.session.active().unwrap();
            let doc = &active.doc;
            let last = doc.page_count() - 1;
            assert_eq!(doc.page(last).map(|p| p.side), Some(designcraft_doc::PageSide::Left), "{pages} pages: the back cover is page {}", last + 1);
            assert_eq!(
                doc.page_loc(last).map(|(si, _)| doc.spreads[si].pages.len()),
                Some(1),
                "{pages} pages: the back cover has a spread of its own"
            );
        }
    }

    /// The back cover copies the front cover's shapes on every page count, not only the odd ones:
    /// a facing document with an even page count used to leave the copies on the last body page.
    #[test]
    fn the_back_cover_copies_the_front_cover_shapes_on_any_page_count() {
        for pages in 2..=6usize {
            let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
            app.run("file.new", json!({ "preset": "A4", "pages": pages, "facingPages": true })).unwrap();
            app.run("frame.create", json!({ "spread": 0, "rect": [36.0, 36.0, 300.0, 200.0] })).unwrap();
            execute_generate_back_cover(&mut app, &PubgenState::default()).unwrap();
            let active = app.session.active().unwrap();
            let doc = &active.doc;
            let last = doc.page_count() - 1;
            assert_eq!(doc.page(last).map(|p| p.side), Some(designcraft_doc::PageSide::Left), "{pages} pages: the back cover is page {}", last + 1);
            assert_eq!(
                doc.page_loc(last).map(|(si, _)| doc.spreads[si].pages.len()),
                Some(1),
                "{pages} pages: the back cover has a spread of its own"
            );
            let (si, pi) = doc.page_loc(last).unwrap();
            let sp = &doc.spreads[si];
            let copied = sp.items.iter().any(|it| {
                let b = it.bounds();
                sp.page_at_x(b.center().x) == Some(pi) && (b.width() - 264.0).abs() < 2.0 && (b.height() - 164.0).abs() < 2.0
            });
            assert!(copied, "{pages} pages: the back cover (page {}) has no copy of the front-cover shape", last + 1);
        }
    }

    /// The back cover removes the cover text frames it copies. Leaving their stories behind made
    /// the saved document reopen as "not a DesignCraft document: no such item".
    #[test]
    fn the_back_cover_leaves_no_story_pointing_at_a_removed_frame() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({ "preset": "A4", "pages": 2, "facingPages": true })).unwrap();
        add_cover_text_frame(&mut app, 0, [36.0, 36.0, 300.0, 120.0], "Judul", "#FFFFFF", "Arial", "Bold", 18.0, None, None, "left").unwrap();
        execute_generate_back_cover(&mut app, &PubgenState::default()).unwrap();
        let active = app.session.active().unwrap();
        active.doc.check().expect("the back cover leaves a document that opens");
    }

    /// The three back-cover text frames pick their colour from what is actually painted behind them:
    /// the brand colour where it reads, a contrast-adjusted shade of it where it does not (WCAG AA,
    /// 4.5:1), instead of the front cover's colour whatever it happens to sit on.
    #[test]
    fn the_back_cover_text_colour_adapts_to_its_backdrop() {
        for fill in ["#122647", "#FFFFFF"] {
            let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
            app.run("file.new", json!({ "preset": "A4", "pages": 2, "facingPages": true })).unwrap();
            app.run("frame.create", json!({ "spread": 0, "rect": [0.0, 0.0, 595.0, 842.0] })).unwrap();
            let _ = app.run("object.color", json!({ "color": fill, "target": "fill" }));
            execute_generate_back_cover(&mut app, &PubgenState::default()).unwrap();

            let active = app.session.active().unwrap();
            let doc = &active.doc;
            let last = doc.page_count() - 1;
            let (si, _) = doc.page_loc(last).unwrap();
            let lum_of = |swatch: &str| {
                doc.resolve_color(swatch, 1.0).map(|c| c.to_rgb()).map(|rgb| relative_luminance([rgb[0] as f64, rgb[1] as f64, rgb[2] as f64]))
            };
            let backdrop = designcraft_color::Color::from_hex(fill)
                .map(|c| c.to_rgb())
                .map(|rgb| relative_luminance([rgb[0] as f64, rgb[1] as f64, rgb[2] as f64]))
                .expect("the test backdrop colour parses");
            let mut checked = 0;
            for it in &doc.spreads[si].items {
                if !matches!(it.label.as_str(), "#slot:back_cover:agency" | "#slot:back_cover:address" | "#slot:back_cover:code") {
                    continue;
                }
                let designcraft_doc::Content::Text(tf) = &it.content else { continue };
                let Some(story) = doc.story(tf.story) else { continue };
                let Some(swatch) = story.chars.first().and_then(|c| c.format.over.fill.clone()) else { continue };
                let Some(lum) = lum_of(&swatch) else { continue };
                let ratio = contrast_ratio(lum, backdrop);
                assert!(ratio >= 4.5, "{}: {swatch} on {fill} has contrast {ratio:.2}, below WCAG AA", it.label);
                checked += 1;
            }
            assert_eq!(checked, 3, "all three back-cover text frames were checked over {fill}");
        }
    }

    #[test]
    fn test_cover_include_inside_and_back_cover_generation() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        let st = PubgenState {
            cover_style: 0,
            cover_color_primary: "#1e3a8a".into(),
            cover_color_accent: "#d97706".into(),
            cover_image_skyline: "plan/pubgen/samples/images/bps_logo.png".into(),
            cover_include_inside_back: true,
            cover_image_back: "plan/pubgen/samples/images/se2026.png".into(),
            cover_office_address: "Jl. Cakradireja No.36 Karawang 41312\nJawa Barat".into(),
            cover_code_type: 0,
            cover_code_num: "2807-6302".into(),
            ..Default::default()
        };

        let res = execute_generate_cover(&mut app, &st);
        assert!(res.is_ok(), "Cover generation with inside and back cover should succeed: {res:?}");

        let active = app.session.active().unwrap();
        // Document should now have 4 pages: Front Cover, Inside Cover, initial page, Back Cover
        assert_eq!(active.doc.page_count(), 4, "Expected 4 pages (Front, Inside, initial page, Back)");
        assert_eq!(find_back_cover_page(&active.doc), Some(3), "Back cover must be the last page (page 3)");

        // Spread 0: Front Cover
        let sp0 = &active.doc.spreads[0];
        assert_eq!(sp0.pages[0].margins, designcraft_doc::Margins::uniform(0.0));

        // Spread 1: Inside Cover
        let sp1 = &active.doc.spreads[1];
        assert_eq!(sp1.pages[0].margins, designcraft_doc::Margins::uniform(0.0));
        // All unassigned vector shapes on Inside Cover must have Fill [Paper] and Black stroke
        for it in &sp1.items {
            if matches!(it.content, designcraft_doc::Content::Unassigned) {
                assert_eq!(it.fill.swatch, "[Paper]", "Inside cover shape must have white fill: {:?}", it.id);
                assert_eq!(it.stroke.swatch, designcraft_color::swatch::BLACK, "Inside cover shape must have black stroke");
                assert_eq!(it.stroke.weight, 1.0);
            }
        }

        // Last Spread: Back Cover
        let sp_back = active.doc.spreads.last().unwrap();
        assert_eq!(sp_back.pages[0].margins, designcraft_doc::Margins::uniform(0.0));

        // All items on Back Cover must have locked = true
        for it in &sp_back.items {
            assert!(it.locked, "Item {:?} on Back Cover must be locked", it.id);
        }

        fn has_white_unassigned(it: &designcraft_doc::Item) -> bool {
            if matches!(it.content, designcraft_doc::Content::Unassigned) && it.fill.swatch == "[Paper]" {
                return true;
            }
            if let designcraft_doc::Content::Group { items } = &it.content {
                return items.iter().any(|sub| has_white_unassigned(sub));
            }
            false
        }

        // Shapes that had image background (hero frame) must be converted to white fill ([Paper])
        let has_white_shape = sp_back.items.iter().any(|it| has_white_unassigned(it));
        assert!(has_white_shape, "Back cover must have white shape converted from image background");

        // Must contain graphic frames (top-right stack, center slogan, camera placeholder, office logo)
        let graphic_frames_count = sp_back.items.iter().filter(|it| matches!(it.content, designcraft_doc::Content::Graphic(_))).count();
        assert!(graphic_frames_count >= 4, "Back cover must have at least 4 graphic frames (got {graphic_frames_count})");

        // Must contain text frames for agency name, office address, and ISSN/ISBN
        let text_frames_count = sp_back.items.iter().filter(|it| matches!(it.content, designcraft_doc::Content::Text(_))).count();
        assert!(text_frames_count >= 3, "Back cover must have at least 3 text frames (agency, address, ISSN)");

        let ph = sp_back.pages[0].height;
        let pw = sp_back.pages[0].width;

        // Verify Office Logo position at bottom left:
        let logo_item = sp_back.items.iter().find(|it| it.label == "#slot:back_cover:logo").expect("Logo item on back cover");
        assert!(logo_item.bounds().y0 >= ph - 110.0, "Logo must be at bottom left (y0: {})", logo_item.bounds().y0);
        assert!((logo_item.bounds().x0 - 36.0).abs() < 1.0, "Logo x0 must be at margin 36");

        // Verify Office Name position at bottom left beside logo:
        let agency_item = sp_back.items.iter().find(|it| it.label == "#slot:back_cover:agency").expect("Agency item on back cover");
        assert!(agency_item.bounds().y0 >= ph - 110.0, "Agency name must be at bottom left (y0: {})", agency_item.bounds().y0);
        assert!(agency_item.bounds().x0 >= 80.0, "Agency name x0 must be beside logo");

        // Verify Office Address position below logo & name on bottom left:
        let addr_item = sp_back.items.iter().find(|it| it.label == "#slot:back_cover:address").expect("Address item on back cover");
        assert!(addr_item.bounds().y0 >= ph - 65.0, "Address must be below logo and name (y0: {})", addr_item.bounds().y0);
        assert!((addr_item.bounds().x0 - 36.0).abs() < 1.0, "Address x0 must be at margin 36");
        if let designcraft_doc::Content::Text(tf) = &addr_item.content {
            let story = active.doc.story(tf.story).expect("Address story");
            for r in &story.chars {
                assert_eq!(r.format.over.font_style.as_deref(), Some("Regular"), "Address must not be bold");
                assert!(r.format.over.size.unwrap_or(0.0) <= 8.0, "Address must use standard font size");
            }
        }

        // Verify ISSN/ISBN position at bottom right side:
        let code_item = sp_back.items.iter().find(|it| it.label == "#slot:back_cover:code").expect("Code item on back cover");
        assert!(code_item.bounds().x0 >= pw - 180.0, "ISSN must be on bottom right side (x0: {})", code_item.bounds().x0);
        assert!(code_item.bounds().y0 >= ph - 65.0, "ISSN must be on bottom right side (y0: {})", code_item.bounds().y0);
        if let designcraft_doc::Content::Text(tf) = &code_item.content {
            let story = active.doc.story(tf.story).expect("ISSN story");
            for r in &story.chars {
                assert_eq!(r.format.over.font_style.as_deref(), Some("Regular"), "ISSN must not be bold");
                assert!(r.format.over.size.unwrap_or(0.0) <= 8.0, "ISSN must use standard font size");
            }
            for p in &story.paras {
                assert_eq!(p.para.align, Some(designcraft_doc::Align::Right), "ISSN must be right-aligned");
            }
        }

        // Test that adding body pages afterwards still keeps Back Cover at the very end
        app.run("layout.pages.insert", json!({"count": 2})).unwrap();
        ensure_back_cover_at_end(&mut app);
        let active2 = app.session.active().unwrap();
        assert_eq!(active2.doc.page_count(), 6, "Now 6 pages total");
        assert_eq!(find_back_cover_page(&active2.doc), Some(5), "Back cover must move to the last page (page 5)");
    }

    fn cover_replace_state(style: usize, include: bool, replace: bool) -> PubgenState {
        PubgenState {
            cover_style: style,
            cover_image_skyline: "plan/pubgen/samples/images/bps_logo.png".into(),
            cover_image_back: "plan/pubgen/samples/images/se2026.png".into(),
            cover_include_inside_back: include,
            cover_replace: replace,
            ..Default::default()
        }
    }

    #[test]
    fn test_cover_replace_swaps_the_front_cover_in_place() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let st = cover_replace_state(0, false, false);
        execute_generate_cover(&mut app, &st).unwrap();
        assert_eq!(app.session.active().unwrap().doc.page_count(), 2, "cover + the initial body page");

        // Replace checked: the cover is swapped in place, not stacked in front.
        let st = cover_replace_state(0, false, true);
        execute_generate_cover(&mut app, &st).unwrap();

        let active = app.session.active().unwrap();
        assert_eq!(active.doc.page_count(), 2, "replace keeps the page count: a third page would be a stacked cover");
        assert!(is_cover_page(&active.doc, 0), "page 0 is the regenerated cover");
        assert!(!is_cover_page(&active.doc, 1), "page 1 stays the original body page");
    }

    #[test]
    fn test_cover_replace_collapses_a_full_set_to_what_the_checkbox_asks_for() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let st = cover_replace_state(0, true, false);
        execute_generate_cover(&mut app, &st).unwrap();
        {
            let active = app.session.active().unwrap();
            assert_eq!(active.doc.page_count(), 4, "front, inside, body, back");
            assert_eq!(find_back_cover_page(&active.doc), Some(3));
        }

        // Replace with the inside/back box unchecked: the full set collapses to a front cover.
        let st = cover_replace_state(0, false, true);
        execute_generate_cover(&mut app, &st).unwrap();
        {
            let active = app.session.active().unwrap();
            assert_eq!(active.doc.page_count(), 2, "front + body only");
            assert!(is_cover_page(&active.doc, 0), "the front cover was regenerated");
            assert_eq!(find_back_cover_page(&active.doc), None, "the old back cover is gone");
        }

        // Replace with the inside/back box checked again: the full set comes back.
        let st = cover_replace_state(0, true, true);
        execute_generate_cover(&mut app, &st).unwrap();
        let active = app.session.active().unwrap();
        assert_eq!(active.doc.page_count(), 4, "front, inside, body, back");
        assert!(is_cover_page(&active.doc, 0) && is_cover_page(&active.doc, 1), "front and inside cover regenerated");
        assert_eq!(find_back_cover_page(&active.doc), Some(3), "back cover regenerated at the end");
    }

    #[test]
    fn test_cover_replace_without_an_existing_cover_just_adds() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let st = cover_replace_state(0, false, true);
        execute_generate_cover(&mut app, &st).unwrap();
        let active = app.session.active().unwrap();
        assert_eq!(active.doc.page_count(), 2, "with nothing to replace, the box behaves like unchecked");
        assert!(is_cover_page(&active.doc, 0));
        assert!(!is_cover_page(&active.doc, 1));
    }

    #[test]
    fn test_cover_detection_needs_cover_artwork_not_just_zero_margins() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let _ = app.session.edit(|doc, _| {
            if let Some(sp) = doc.spreads.first_mut() {
                let sp = std::sync::Arc::make_mut(sp);
                if let Some(pg) = sp.pages.first_mut() {
                    pg.margins = designcraft_doc::Margins::uniform(0.0);
                    pg.local_margins = true;
                }
            }
            Ok(serde_json::Value::Null)
        });
        let active = app.session.active().unwrap();
        // Zero margins alone do not make a cover page: there is no cover artwork on it.
        assert!(!is_cover_page(&active.doc, 0));
    }

    #[test]
    fn test_ai_cover_branch_dispatch() {
        // Ignore the developer's ambient `.env`/process env: this test needs a
        // known "no credentials" state.
        super::ai_cover::set_ambient_credentials_disabled(true);
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        // 1. Procedural style (< 100) generates synchronously
        let mut st_proc = PubgenState { cover_style: 0, ..Default::default() };
        let ctx = egui::Context::default();
        trigger_generate_cover(&mut app, &mut st_proc, ctx.clone());
        assert!(st_proc.cover_job.is_none(), "Procedural cover should not spawn CoverJob");
        let (msg, ok) = st_proc.cover_status.as_ref().unwrap();
        assert!(*ok, "Procedural generation should succeed: {msg}");

        // 2. AI style without credentials (or without feature) reports actionable error
        let mut st_ai = PubgenState { cover_style: super::ai_cover::AI_STYLE_BASE, ..Default::default() };
        app.session.prefs.cover_ai_cloudflare_account_id.clear();
        app.session.prefs.cover_ai_cloudflare_api_token.clear();
        trigger_generate_cover(&mut app, &mut st_ai, ctx.clone());
        assert!(st_ai.cover_job.is_none());
        let (err_msg, ok) = st_ai.cover_status.as_ref().unwrap();
        assert!(!*ok);
        if !imagegen::compiled_in() {
            assert!(err_msg.contains("ai-cover-online"), "Should report missing feature: {err_msg}");
        } else {
            assert!(err_msg.contains("AI Setup"), "Should guide user to AI Setup: {err_msg}");

            // 3. AI style with credentials configured spawns CoverJob
            app.session.prefs.cover_ai_cloudflare_account_id = "test_acct".into();
            app.session.prefs.cover_ai_cloudflare_api_token = "test_tok".into();
            trigger_generate_cover(&mut app, &mut st_ai, ctx);
            assert!(st_ai.cover_job.is_some(), "Configured AI cover must spawn CoverJob");
            let (status_msg, ok) = st_ai.cover_status.as_ref().unwrap();
            assert!(*ok);
            assert!(status_msg.contains("Generating AI cover"));
        }
        super::ai_cover::set_ambient_credentials_disabled(false);
    }

    #[test]
    fn test_ai_cover_cancel_keeps_document_unchanged() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let initial_pages = app.session.active().unwrap().doc.page_count();
        let initial_items = app.session.active().unwrap().doc.spreads[0].items.len();

        let tmp = tempfile::tempdir().unwrap();
        let out_file = tmp.path().join("cover.png");
        let fake_provider = Box::new(super::ai_cover_job::FakeImageGenProvider(|_req, _cancel| Ok(vec![1, 2, 3])));
        let req = imagegen::GenRequest::new("prompt", "", imagegen::Aspect::Iso, 18);
        let ctx = egui::Context::default();

        let job = super::ai_cover_job::CoverJob::spawn_with_provider(fake_provider, req, out_file.clone(), ctx);
        job.cancel();

        let mut st = PubgenState { cover_style: super::ai_cover::AI_STYLE_BASE, cover_job: Some(job), ..Default::default() };

        // Poll job until worker finishes processing cancel
        if let Some(mut j) = st.cover_job.take() {
            let start = std::time::Instant::now();
            while !j.finished && start.elapsed().as_secs() < 3 {
                let _ = j.poll(&mut st);
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(j.finished);
            assert!(j.completed_path.is_none());
            st.cover_job = None;
        }

        // Verify document structure remains entirely untouched
        let active = app.session.active().unwrap();
        assert_eq!(active.doc.page_count(), initial_pages, "Page count must stay unchanged after cancel");
        assert_eq!(active.doc.spreads[0].items.len(), initial_items, "Items count must stay unchanged after cancel");
        assert!(!out_file.exists(), "Cancelled job must not leave output image");
    }

    #[test]
    fn test_ai_cover_apply_result_success() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        // Write a tiny 1x1 valid PNG for placement
        let tmp = tempfile::tempdir().unwrap();
        let png_path = tmp.path().join("test_bg.png");
        // Minimal 1x1 PNG bytes
        let png_bytes = [
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
            0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01,
            0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        std::fs::write(&png_path, png_bytes).unwrap();

        let st = PubgenState {
            cover_style: super::ai_cover::AI_STYLE_BASE, // Retro Waves
            cover_ai_palette: 0,                         // Warm Terracotta
            cover_title: "AI KABUPATEN TEST".into(),
            cover_title2: "SUBTITLE LINE 2".into(),
            cover_year: "2027".into(),
            ..Default::default()
        };

        let res = apply_ai_cover_result(&mut app, &st, &png_path.to_string_lossy());
        assert!(res.is_ok(), "Applying AI cover template should succeed: {res:?}");
        assert!(res.as_ref().unwrap().contains("AI Retro Waves"));

        let active = app.session.active().unwrap();
        // Page 0 should be the front cover
        let sp0 = &active.doc.spreads[0];
        let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
        assert!(texts.iter().any(|t| t.contains("AI KABUPATEN TEST")), "Should contain title: {texts:?}");
        assert!(texts.iter().any(|t| t.contains("SUBTITLE LINE 2")), "Should contain title2: {texts:?}");
        assert!(texts.iter().any(|t| t.contains("20") || t.contains("27") || t.contains("2027")), "Should contain year: {texts:?}");

        // Background graphic frame exists on spread 0
        let has_bg_slot = sp0.items.iter().any(|it| it.label.contains("background") || it.name.contains("background"));
        assert!(has_bg_slot, "Background frame must be present on front cover spread");
    }

    #[test]
    fn test_ai_cover_bifold_double_a4_and_inside_cover() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        let tmp = tempfile::tempdir().unwrap();
        let png_path = tmp.path().join("test_bg.png");
        let dark_img = image::RgbaImage::from_pixel(10, 10, image::Rgba([10, 25, 49, 255]));
        dark_img.save(&png_path).unwrap();

        let st = PubgenState {
            cover_style: super::ai_cover::AI_STYLE_BASE, // AI Retro Waves
            cover_ai_palette: 0,                         // Corporate Blue
            cover_title: "BIFOLD SPREAD TEST".into(),
            cover_title2: "SUBTITLE".into(),
            cover_year: "2027".into(),
            cover_include_inside_back: true,
            ..Default::default()
        };

        let res = apply_ai_cover_result(&mut app, &st, &png_path.to_string_lossy());
        assert!(res.is_ok(), "{res:?}");

        let active = app.session.active().unwrap();
        // 1. Front Cover (Spread 0): fit_align must be 5 (Center-Right)
        let sp0 = &active.doc.spreads[0];
        let front_bg = sp0.items.iter().find(|it| it.label.contains("background")).expect("front bg");
        if let designcraft_doc::Content::Graphic(g) = &front_bg.content {
            assert_eq!(g.fit_align, 5, "Front Cover background must align to right edge (fit_align = 5)");
        } else {
            panic!("Front bg is not a graphic");
        }

        // 2. Inside Cover (Page 1):
        // All text stories must be black, and AI image must be light gray-scale (all pixels >= 210)
        let (inside_si, _inside_pi) = active.doc.page_loc(1).expect("inside page loc");
        let inside_sp = &active.doc.spreads[inside_si];
        let inside_bg = inside_sp.items.iter().find(|it| it.label.contains("background")).expect("inside bg");
        if let designcraft_doc::Content::Graphic(g) = &inside_bg.content {
            let asset = active.doc.assets.get(&g.asset).expect("inside bg asset");
            assert!(asset.name.contains("light_gray"), "Inside cover asset name: {}", asset.name);
            let bytes = asset.data.load().expect("load inside asset");
            let img = image::load_from_memory(&bytes).expect("load inside asset");
            for p in img.to_rgba8().pixels() {
                if p[3] > 0 {
                    assert!(p[0] >= 210, "Light gray-scale pixel value {} must be >= 210 for readability", p[0]);
                }
            }
        }
        for it in &inside_sp.items {
            if let designcraft_doc::Content::Text(tf) = &it.content
                && let Some(story) = active.doc.story(tf.story)
            {
                for c in &story.chars {
                    assert_eq!(c.format.over.fill.as_deref(), Some(designcraft_color::swatch::BLACK), "Inside text must be Black");
                }
            }
        }

        // 3. Back Cover (last page):
        // Must contain the background graphic with fit_align = 3 (Center-Left)
        let last_page = active.doc.page_count() - 1;
        let (back_si, _) = active.doc.page_loc(last_page).expect("back page loc");
        let back_sp = &active.doc.spreads[back_si];
        let back_bg = back_sp.items.iter().find(|it| it.label.contains("background")).expect("back bg");
        if let designcraft_doc::Content::Graphic(g) = &back_bg.content {
            assert_eq!(g.fit_align, 3, "Back Cover background must align to left edge (fit_align = 3)");
        } else {
            panic!("Back bg is not a graphic");
        }
    }

    #[test]
    fn test_ai_cover_front_only_keeps_single_page() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        let tmp = tempfile::tempdir().unwrap();
        let png_path = tmp.path().join("test_bg.png");
        image::RgbaImage::from_pixel(10, 10, image::Rgba([10, 25, 49, 255])).save(&png_path).unwrap();

        let st = PubgenState {
            cover_style: super::ai_cover::AI_STYLE_BASE,
            cover_ai_palette: 0,
            cover_title: "FRONT ONLY".into(),
            cover_include_inside_back: true, // must still not build inside/back here
            ..Default::default()
        };

        let res = apply_ai_cover_front(&mut app, &st, &png_path.to_string_lossy());
        assert!(res.is_ok(), "{res:?}");

        let active = app.session.active().unwrap();
        assert_eq!(active.doc.page_count(), 1, "front-only apply must leave exactly the cover page");
        let sp0 = &active.doc.spreads[0];
        assert!(sp0.items.iter().any(|it| it.label.contains("background")), "cover background must exist");
    }

    #[test]
    fn test_cover_map_overlay_uses_cover_geojson_with_highlight() {
        // GeoJSON maps are gitignored; CI builds embed nothing → skip.
        if super::super::charts::stock_maps::EMBEDDED_COVER_MAPS.is_empty() {
            eprintln!("skipping: no embedded GeoJSON maps (CI build)");
            return;
        }
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        let st = PubgenState {
            cover_add_map: true,
            cover_map_stock_idx: 0,
            cover_map_style: 1, // Accent Hero
            cover_color_primary: "#0072BC".into(),
            cover_color_accent: "#F5871F".into(),
            ..Default::default()
        };

        let res = apply_cover_map_overlay(&mut app, &st);
        assert!(res.is_ok(), "apply_cover_map_overlay failed: {res:?}");

        let active = app.session.active().unwrap();
        let sp0 = &active.doc.spreads[0];
        // Must emit polygon items on spread 0
        assert!(!sp0.items.is_empty(), "Expected map item/group to be emitted on cover spread");
    }

    #[test]
    fn test_back_cover_excludes_map_object_from_main_cover() {
        // GeoJSON maps are gitignored; CI builds embed nothing → skip.
        if super::super::charts::stock_maps::EMBEDDED_COVER_MAPS.is_empty() {
            eprintln!("skipping: no embedded GeoJSON maps (CI build)");
            return;
        }
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        let st = PubgenState {
            cover_add_map: true,
            cover_map_stock_idx: 0,
            cover_map_style: 1,
            cover_color_primary: "#0072BC".into(),
            cover_color_accent: "#F5871F".into(),
            cover_include_inside_back: true,
            ..Default::default()
        };

        let res_map = apply_cover_map_overlay(&mut app, &st);
        assert!(res_map.is_ok());

        let res_back = execute_generate_back_cover(&mut app, &st);
        assert!(res_back.is_ok(), "execute_generate_back_cover must succeed: {res_back:?}");

        let active = app.session.active().unwrap();
        let last_sp = active.doc.spreads.last().unwrap();

        let has_map = last_sp.items.iter().any(|it| {
            let lbl = it.label.to_lowercase();
            let nm = it.name.to_lowercase();
            lbl.contains("map") || nm.contains("map") || lbl.contains("peta") || nm.contains("peta")
        });
        assert!(!has_map, "Back cover must exclude map objects from front cover");
    }

    #[test]
    fn test_cover_map_overlay_z_order_behind_textboxes_and_larger_bounds() {
        // GeoJSON maps are gitignored; CI builds embed nothing → skip.
        if super::super::charts::stock_maps::EMBEDDED_COVER_MAPS.is_empty() {
            eprintln!("skipping: no embedded GeoJSON maps (CI build)");
            return;
        }
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        let (pw, ph) = get_cover_page_dimensions(&app);

        // 1. Create a background rectangle
        app.run("frame.create", json!({"spread": 0, "rect": [0.0, 0.0, pw, ph], "content": "unassigned", "shape": "rectangle"})).unwrap();

        // 2. Create a photo frame (landscape)
        let _ = app.run(
            "frame.create",
            json!({
                "spread": 0,
                "rect": [pw * 0.5, ph * 0.2, pw * 0.95, ph * 0.6],
                "content": "graphic",
                "shape": "rectangle"
            }),
        );
        let _ = app.session.edit(|doc, _| {
            if let Some(sp) = doc.spreads.first_mut() {
                let sp = std::sync::Arc::make_mut(sp);
                if let Some(it) = sp.items.last_mut() {
                    let it = std::sync::Arc::make_mut(it);
                    it.label = "#slot:image:landscape".into();
                }
            }
            Ok(serde_json::Value::Null)
        });

        // 3. Create text boxes (Title and Agency)
        add_cover_text_frame(
            &mut app,
            0,
            [pw * 0.08, ph * 0.35, pw * 0.5, ph * 0.45],
            "KECAMATAN KARAWANG TIMUR DALAM ANGKA",
            "#ffffff",
            "Arial",
            "Bold",
            18.0,
            None,
            None,
            "left",
        )
        .unwrap();

        add_cover_text_frame(
            &mut app,
            0,
            [pw * 0.08, ph * 0.85, pw * 0.4, ph * 0.92],
            "BADAN PUSAT STATISTIK",
            "#ffffff",
            "Arial",
            "Regular",
            9.0,
            None,
            None,
            "left",
        )
        .unwrap();

        let st = PubgenState {
            cover_add_map: true,
            cover_map_stock_idx: 0,
            cover_map_style: 1, // Accent Hero
            cover_color_primary: "#0072BC".into(),
            cover_color_accent: "#F5871F".into(),
            ..Default::default()
        };

        let res = apply_cover_map_overlay(&mut app, &st);
        assert!(res.is_ok(), "apply_cover_map_overlay failed: {res:?}");

        let active = app.session.active().unwrap();
        let sp0 = &active.doc.spreads[0];

        // Find the index of the map group (or polygon)
        let map_idx = sp0
            .items
            .iter()
            .position(|it| it.is_group() || it.shape == designcraft_doc::Shape::Polygon)
            .expect("Map item/group must be present on spread 0");

        // Find the indices of photo and textboxes
        let photo_idx =
            sp0.items.iter().position(|it| it.label.contains("landscape") || it.name.contains("landscape")).expect("Photo frame must be present");

        let text_indices: Vec<usize> = sp0.items.iter().enumerate().filter(|(_, it)| it.is_text_frame()).map(|(i, _)| i).collect();

        assert!(!text_indices.is_empty(), "Text frames must be present");

        // The map must be in front of the photo frame:
        assert!(map_idx > photo_idx, "Map (index {map_idx}) must be in front of photo frame (index {photo_idx})");

        // The map must be behind ALL textboxes:
        for &t_idx in &text_indices {
            assert!(map_idx < t_idx, "Map (index {map_idx}) must be behind textbox (index {t_idx})");
        }
    }

    #[test]
    fn test_bps_brs_workbook_conversion_and_cover_generation() {
        let sample_xlsx = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("plan").join("pubgen").join("samples").join("brs").join("ntp202610.xlsx"))
            .unwrap_or_default();

        if !sample_xlsx.is_file() {
            return;
        }

        let sheets = super::super::excel::parse_xlsx_sheets(&sample_xlsx.to_string_lossy()).expect("Failed to parse ntp202610.xlsx");
        assert!(sheets.iter().any(|s| s.name.eq_ignore_ascii_case("COV")));
        assert!(sheets.iter().any(|s| s.name.eq_ignore_ascii_case("POINT")));
        assert!(sheets.iter().any(|s| s.name.eq_ignore_ascii_case("C1")));
        assert!(sheets.iter().any(|s| s.name.eq_ignore_ascii_case("G1")));

        let prof = super::super::profiles::ProfileManager::get_profile("bps_brs");
        let conv = super::super::excel::convert_excel_to_csv_data_with_profile(&sheets, "ntp202610", sample_xlsx.parent(), Some(&prof));

        let cov = conv.cover.as_ref().expect("Cover data must be parsed for BRS");
        assert_eq!(cov.pub_office, "BADAN PUSAT STATISTIK PROVINSI JAWA BARAT");
        assert_eq!(cov.release_no, "61/10/32/Th. XXVIII");
        assert_eq!(cov.image_theme1, "theme1.png");
        assert_eq!(cov.image_theme2, "theme2.png");
        assert_eq!(cov.points_body.len(), 5, "POINT sheet must yield 5 bullet items");

        let c1_sheet = sheets.iter().find(|s| s.name.eq_ignore_ascii_case("C1")).expect("C1 sheet must exist");
        let chart_spec = super::super::charts::spec::parse_chart_spec(c1_sheet).expect("C1 horizontal line chart must be parsed");
        assert_eq!(chart_spec.chart_type, super::super::charts::spec::ChartType::Line);
        assert_eq!(chart_spec.series.len(), 3, "IT, IB, NTP series");
        assert!(chart_spec.include_data_table, "C1 line chart must have include_data_table enabled");
        let (cats, vals) = super::super::charts::spec::extract_chart_data(c1_sheet, &chart_spec).expect("Data extraction");
        assert_eq!(cats.len(), 13, "13 months from Sep'25 to Sep'26");
        assert_eq!(vals.len(), 3);

        let layout = super::super::charts::layout::compute_layout(
            &chart_spec,
            &cats,
            &vals,
            designcraft_geom::Rect { x0: 36.0, y0: 36.0, x1: 500.0, y1: 700.0 },
            false,
        )
        .expect("compute_layout for C1 line chart with data table");

        assert!(layout.data_table.is_some(), "C1 must compute a data table layout");
        let dt = layout.data_table.as_ref().unwrap();
        assert_eq!(dt.series_keys.len(), 3, "Must have 3 series keys: IT, IB, NTP");
        assert!(dt.cells.iter().any(|c| c.text == "141,57"), "Data table cell 141,57 must exist");
        assert!(dt.cells.iter().any(|c| c.text == "150,77"), "Data table cell 150,77 must exist");
        assert_eq!(layout.y_min, 98.0, "Y-axis minimum must be 98.0 for BRS NTP");
        assert_eq!(layout.ceiling, 155.0, "Y-axis ceiling must be 155.0 for BRS NTP");
        assert!(layout.bottom_title.is_some(), "Bottom title must be present");
        assert!(layout.value_labels.iter().any(|(_, _, t)| t == "150,77"), "Last point callout 150,77 must exist");

        let g1_csv_exists = conv.catalog_csv_content.lines().any(|l| l.contains("Image") && l.contains("G1.png"));
        assert!(g1_csv_exists, "G1 image entry must be in catalog CSV");

        // Test Cover generation with BRS template
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"width": 595.275591, "height": 841.889764, "facingPages": false})).unwrap();

        let mut st = PubgenState {
            active_profile_id: "bps_brs".into(),
            cover_style: 13,
            excel_source_path: sample_xlsx.to_string_lossy().to_string(),
            excel_cover: Some(cov.clone()),
            ..Default::default()
        };

        let res = execute_generate_cover(&mut app, &st);
        assert!(res.is_ok(), "execute_generate_cover failed: {res:?}");

        let active = app.session.active().unwrap();
        assert!(active.doc.page_count() >= 3, "BRS cover generates Spread 0, Spread 1 (Page 2 Point), and Spread 2 (Back Cover)");

        // Verify text in stories
        let all_text: Vec<&str> = active.doc.stories.values().map(|s| s.text.as_str()).collect();
        assert!(all_text.iter().any(|t| t.contains("61/10/32/Th. XXVIII")), "Must contain release number");
        assert!(
            all_text.iter().any(|t| t.contains("1 Oktober 2026")),
            "Release date must be formatted as '1 Oktober 2026'; got stories: {all_text:?}"
        );
        assert!(!all_text.iter().any(|t| t.contains("46296")), "Raw Excel date serial 46296 must not be present");
        assert!(
            all_text.iter().any(|t| t.contains("Perkembangan Nilai Tukar Petani") && (t.contains("September 2026") || t.contains("Oktober 2026"))),
            "Cover title must be concatenated with month year; got stories: {all_text:?}"
        );
        assert!(all_text.iter().any(|t| t.contains("Yana Hendriana, S.ST")), "Must contain PIC name on back cover");

        // Now test full generation of content pages:
        let dir = std::env::temp_dir().join(format!("dc-pubgen-brs-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);

        let cat_path = dir.join("catalog.csv");
        std::fs::write(&cat_path, &conv.catalog_csv_content).unwrap();

        for (fname, csv_data) in &conv.table_csvs {
            let _ = std::fs::write(dir.join(fname), csv_data);
        }

        // Copy sidecar assets (RTFs, images)
        if let Some(samples_dir) = sample_xlsx.parent() {
            for entry in std::fs::read_dir(samples_dir).into_iter().flatten().flatten() {
                let p = entry.path();
                if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
                    let ext_lower = ext.to_lowercase();
                    if matches!(ext_lower.as_str(), "rtf" | "png" | "jpg" | "jpeg" | "csv")
                        && let Some(file_name) = p.file_name()
                    {
                        let _ = std::fs::copy(&p, dir.join(file_name));
                    }
                }
            }
        }

        st.card1_path = cat_path.to_string_lossy().to_string();
        super::super::csv::load_card1_csv(&mut st, &cat_path.to_string_lossy());
        st.card1_auto_insert_tables = true;
        st.card1_range_all = true;

        let gen_pages_res = super::super::pages::execute_generate_pages(&mut app, &st);
        assert!(gen_pages_res.is_ok(), "execute_generate_pages failed: {gen_pages_res:?}");

        let u1_row = conv.catalog_csv_content.lines().find(|l| l.contains("U1.rtf")).expect("U1.rtf in catalog");
        assert!(!u1_row.contains(",file,"), "U1 title must NOT be 'file'; got: {u1_row}");

        // Back cover must remain at the very end
        super::ensure_back_cover_at_end(&mut app);

        // Verify TOC is refused for BRS
        let toc_res = super::super::toc::execute_add_toc(&mut app, &mut st);
        assert!(toc_res.is_err(), "TOC must be refused for BRS");

        let final_doc = &app.session.active().unwrap().doc;
        for story in final_doc.stories.values() {
            if story.text.contains("Nilai Tukar Petani (NTP) diperoleh") {
                let para_ranges = story.para_ranges();
                // Ensure first body paragraphs in U1 and U4.5 are basic paragraphs, NOT headings
                for (pi, p) in story.paras.iter().enumerate() {
                    let r = &para_ranges[pi];
                    let t = story.text.get(r.clone()).unwrap_or("").trim();
                    if t.starts_with("Nilai Tukar Petani (NTP) diperoleh") {
                        assert_eq!(p.style, "[Basic Paragraph]", "U1 body paragraph must not be a heading");
                    }
                    if t.starts_with("Nilai Tukar Petani Subsektor Perikanan") {
                        assert_eq!(p.style, "[Basic Paragraph]", "U4.5 body paragraph must not be a heading");
                    }
                }
            }
        }
        let has_u6 = final_doc.stories.values().any(|s| s.text.contains("Nilai Tukar Usaha") || s.text.contains("NTUP"));
        assert!(has_u6, "BRS publication must contain U6 narrative text (NTUP)");
        let final_count = final_doc.page_count();
        assert!(final_count >= 8, "BRS publication should have at least 8 pages; got {final_count}");

        // Verify Page 2 (Spread 2) shares both U1 narrative and C1 chart
        let (p2_si, _) = final_doc.page_loc(2).unwrap();
        let p2_sp = &final_doc.spreads[p2_si];
        let has_u1_text = p2_sp.items.iter().any(|it| {
            if let designcraft_doc::Content::Text(tf) = &it.content {
                final_doc.story(tf.story).is_some_and(|s| s.text.contains("Nilai Tukar Petani (NTP) diperoleh"))
            } else {
                false
            }
        });
        assert!(has_u1_text, "Page 2 must contain U1 narrative");
        // The C1 chart follows the U1 narrative: on the same page when the text leaves room
        // (smaller body sizes), else on the page the narrative ends on or the one after.
        let spread_with = |needles: &[&str]| {
            final_doc
                .spreads
                .iter()
                .position(|sp| {
                    sp.items.iter().any(|it| {
                        if let designcraft_doc::Content::Text(tf) = &it.content {
                            final_doc.story(tf.story).is_some_and(|s| needles.iter().any(|n| s.text.contains(n)))
                        } else {
                            false
                        }
                    })
                })
                .unwrap_or(usize::MAX)
        };
        let u1_si = spread_with(&["Nilai Tukar Petani (NTP) diperoleh"]);
        let c1_si = spread_with(&["Gambar 1", "150,77"]);
        assert_ne!(u1_si, usize::MAX, "U1 narrative must exist in the document");
        assert_ne!(c1_si, usize::MAX, "C1 chart must exist in the document");
        assert!(c1_si >= u1_si, "C1 chart (spread {c1_si}) must not precede the U1 narrative (spread {u1_si})");

        let (last_si, _) = final_doc.page_loc(final_count - 1).unwrap();
        let last_sp = &final_doc.spreads[last_si];
        let has_last_pic = last_sp.items.iter().any(|it| {
            if let designcraft_doc::Content::Text(tf) = &it.content {
                final_doc.story(tf.story).is_some_and(|s| s.text.contains("Yana Hendriana, S.ST"))
            } else {
                false
            }
        });
        assert!(has_last_pic, "Last page must remain the BRS back cover");

        // Test end-to-end execute_excel_and_generate
        let mut app2 = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        let mut st2 = PubgenState { active_profile_id: "bps_brs".into(), excel_auto_generate: true, ..Default::default() };
        let res_e2e = super::super::excel::execute_excel_and_generate(&mut app2, &mut st2, &sample_xlsx.to_string_lossy());
        assert!(res_e2e.is_ok(), "execute_excel_and_generate failed: {res_e2e:?}");

        // The generated publication keeps the back cover on the left page of its own spread.
        let e2e_doc = &app2.session.active().unwrap().doc;
        let back = find_back_cover_page(e2e_doc).expect("a back cover page");
        assert_eq!(e2e_doc.page(back).map(|p| p.side), Some(designcraft_doc::PageSide::Left), "the back cover is page {} and a left page", back + 1);
        assert_eq!(e2e_doc.page_loc(back).map(|(si, _)| e2e_doc.spreads[si].pages.len()), Some(1), "the back cover has a spread of its own");
        let hf = e2e_doc.header_footer.as_ref().expect("the BRS footer preset is applied");
        assert_eq!(hf.preset, "hf-brs");
        assert_eq!(st2.cover_style, 13, "Must use style 13 BRS cover");
        assert!(!st2.bilingual_output, "BRS must default to single-language mode");
        assert!(!st2.card2_table_footer, "BRS must default to no table footer");
        assert!(st2.card2_col_numbers, "BRS must include column numbers row");
        let doc2 = &app2.session.active().unwrap().doc;
        assert!(doc2.page_count() >= 8, "Doc2 must have at least 8 pages; got {}", doc2.page_count());
        let hf = doc2.header_footer.as_ref().expect("Doc2 must have header_footer applied");
        assert_eq!(hf.preset, "hf-brs");
        assert_eq!(hf.colors.primary, "#f68839");
        assert_eq!(hf.colors.text_color, "#f68839");
        // The footer text paints: each run's fill names a swatch that resolves, in the BRS orange.
        let footer = doc2
            .item(hf.footer_items.left.expect("a left footer frame"))
            .and_then(|it| it.text_frame())
            .and_then(|tf| doc2.story(tf.story))
            .expect("the footer frame has a story");
        for run in &footer.chars {
            let fill = run.format.over.fill.clone().unwrap_or_default();
            let Some(color) = doc2.resolve_color(&fill, 1.0) else { panic!("footer run fill {fill:?} names no swatch") };
            assert_eq!(color.to_hex(), "#f68839", "the footer text is BRS orange");
        }
        let hf_parent = hf.parent.expect("parent spread id");
        let parent_idx = doc2.parent_index(hf_parent).expect("parent idx");
        let parent_sp = &doc2.parents[parent_idx];
        assert!(!parent_sp.items.is_empty(), "parent_sp must have items, got {}", parent_sp.items.len());
        assert_eq!(doc2.page(2).unwrap().parent, Some(hf_parent), "Page 3 must have hf_parent");

        println!("=== DIAGNOSTIC START ===");
        println!("FACING PAGES: {}", doc2.settings.facing_pages);
        println!("TOTAL PAGES: {}", doc2.page_count());
        for p in 0..doc2.page_count() {
            let (si, pi) = doc2.page_loc(p).unwrap();
            let pg = &doc2.spreads[si].pages[pi];
            let shown = doc2.shown_parent_pages(designcraft_doc::SpreadRef::Doc(si), pi);
            println!("Page {}: spread {}, page_in_spread {}, side {:?}, parent {:?}, shown {:?}", p + 1, si, pi, pg.side, pg.parent, shown);
        }
        for (idx, it) in parent_sp.items.iter().enumerate() {
            println!("Parent item {}: bounds {:?}, page_at_x {:?}", idx, it.bounds(), parent_sp.page_at_x(it.bounds().center().x));
        }
        println!("=== DIAGNOSTIC END ===");

        // Verify Lato font in body paragraphs
        let rtf_story = doc2.stories.values().find(|s| s.text.contains("Nilai Tukar Petani (NTP) diperoleh")).expect("RTF story must exist");
        assert!(rtf_story.chars.iter().any(|r| r.format.over.font_family.as_deref() == Some("Lato")), "Body paragraph must use font Lato");

        // Verify all BRS tables have no footer rows and no RowKind::Footer
        let mut table_count = 0usize;
        for story in doc2.stories.values() {
            for table in story.tables.values() {
                table_count += 1;
                assert_eq!(table.footer_rows(), 0, "BRS table must have 0 footer rows");
                assert!(!table.rows.iter().any(|r| r.kind == designcraft_doc::RowKind::Footer), "BRS table rows must not be RowKind::Footer");
                // Verify the column numbers row exists (first cell "(1)", fill #FBBF91), however
                // deep the stacked header above it is (single-row, or with a months sub-header).
                let colnum_row = (0..table.nrows()).find(|&r| table.cell(r, 0).is_some_and(|c| c.text.text.trim().starts_with("(1)")));
                let Some(colnum_row) = colnum_row else {
                    let mut rows = Vec::new();
                    for r in 0..table.nrows() {
                        let mut cols = Vec::new();
                        for c in 0..4 {
                            cols.push(table.cell(r, c).map(|cc| cc.text.text.trim().to_string()).unwrap_or_default());
                        }
                        rows.push(cols.join(" | "));
                    }
                    panic!("BRS table must carry a column number row; table rows: {rows:?}");
                };
                assert_eq!(
                    table.cell(colnum_row, 0).map(|c| c.text.text.trim().to_string()),
                    Some("(1)".to_string()),
                    "Column number row first cell"
                );
                assert_eq!(
                    table.cell(colnum_row, 0).map(|c| c.fill.clone()),
                    Some("#FBBF91".to_string()),
                    "Column number row must be styled with #FBBF91"
                );
            }
        }
        assert!(table_count > 0, "Doc2 must contain at least 1 table");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_indonesian_date_and_month_formatting() {
        // Serial 46296 -> 1 Oktober 2026
        assert_eq!(super::format_indonesian_date("46296"), "1 Oktober 2026");
        assert_eq!(super::format_indonesian_date("46296.0"), "1 Oktober 2026");
        assert_eq!(super::format_indonesian_date("01/10/2026"), "1 Oktober 2026");
        assert_eq!(super::format_indonesian_date("2026-10-01"), "1 Oktober 2026");
        assert_eq!(super::format_indonesian_date("1 Oktober 2026"), "1 Oktober 2026");

        // Serial 46266 -> September 2026
        assert_eq!(super::format_indonesian_month_year("46266"), "September 2026");
        assert_eq!(super::format_indonesian_month_year("46296"), "Oktober 2026");
        assert_eq!(super::format_indonesian_month_year("September 2026"), "September 2026");
        assert_eq!(super::format_indonesian_month_year("October 2026"), "Oktober 2026");
        assert_eq!(super::format_indonesian_month_year("01/09/2026"), "September 2026");
    }

    #[test]
    fn brs_back_cover_shapes_stay_on_the_back_cover_when_its_page_is_reserved() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({ "facingPages": true })).unwrap();
        // An even page count: appending the back cover page would put it on the right page of the
        // last body spread, so a blank page has to be reserved before the cover is placed.
        app.run("layout.pages.insert", json!({ "count": 1 })).unwrap();
        assert_eq!(app.session.active().unwrap().doc.page_count(), 2);

        execute_generate_brs_back_cover(&mut app, &PubgenState::default()).unwrap();

        let active = app.session.active().unwrap();
        let doc = &active.doc;
        let count = doc.page_count();
        let (si, _) = doc.page_loc(count - 1).unwrap();
        let back = &doc.spreads[si];
        assert_eq!(back.pages.len(), 1, "the back cover has a spread of its own");
        assert_eq!(back.pages[0].side, designcraft_doc::PageSide::Left, "the back cover is a left page");
        assert!(back.items.iter().any(|it| it.label.contains("theme2")), "the back cover carries its artwork");

        // The blank pages reserved before the back cover stay empty: a decorative shape that bleeds
        // past the cover's left edge must not be left behind on the page before it.
        for p in 0..count - 1 {
            assert!(!doc.page_has_items(p), "page {} before the back cover must stay empty", p + 1);
        }
    }

    #[test]
    fn test_cover_theme_presets_and_style_defaults() {
        assert_eq!(COVER_THEMES.len(), 6);
        for style in 0..=8 {
            assert_eq!(default_theme_for_cover_style(style), THEME_CORPORATE_NAVY);
        }
        assert_eq!(default_theme_for_cover_style(URBAN_STYLE), THEME_URBAN_TEAL);
        assert_eq!(default_theme_for_cover_style(TRICOLOR_STYLE), THEME_VIBRANT_TRICOLOR);
        assert_eq!(default_theme_for_cover_style(PRISM_STYLE), THEME_VIBRANT_TRICOLOR);
        assert_eq!(default_theme_for_cover_style(QUARTER_STYLE), THEME_EARTHY_CRAFT);
        assert_eq!(default_theme_for_cover_style(13), THEME_BRS_WARM_ORANGE);

        let mut st = PubgenState::default();
        apply_cover_theme_preset(&mut st, THEME_CORPORATE_NAVY);
        assert_eq!(st.cover_color_primary, "#082641");
        assert_eq!(st.cover_color_accent, "#f5871f");
        assert_eq!(st.cover_color_dark, "#082641");

        apply_cover_theme_preset(&mut st, THEME_URBAN_TEAL);
        assert_eq!(st.cover_color_primary, "#034460");
        assert_eq!(st.cover_color_accent, "#fcb91e");

        apply_cover_theme_preset(&mut st, THEME_VIBRANT_TRICOLOR);
        assert_eq!(st.cover_color_primary, "#0088d2");
        assert_eq!(st.cover_color_accent, "#f38b1e");
        assert_eq!(st.cover_color_dark, "#0a2233");

        apply_cover_theme_preset(&mut st, THEME_EARTHY_CRAFT);
        assert_eq!(st.cover_color_primary, "#c75b39");
        assert_eq!(st.cover_color_accent, "#e8a33d");
        assert_eq!(st.cover_color_dark, "#1f2a44");

        apply_cover_theme_preset(&mut st, THEME_BRS_WARM_ORANGE);
        assert_eq!(st.cover_color_primary, "#f68839");
        assert_eq!(st.cover_color_accent, "#febd27");
        assert_eq!(st.cover_color_dark, "#f0c5b5");
    }

    #[test]
    fn test_build_template_palette_overrides_maps_template_swatches() {
        // Style 0 (Wave Curves): maps R=8 G=38 B=65 and R=245 G=135 B=31
        let p0 = build_template_palette_overrides(0, "#112233", "#445566", "#778899");
        assert_eq!(p0.get("R=8 G=38 B=65").unwrap(), "#112233");
        assert_eq!(p0.get("R=245 G=135 B=31").unwrap(), "#445566");

        // Style 9 (Urban Angle): maps R=3 G=68 B=96 and R=252 G=185 B=30
        let p9 = build_template_palette_overrides(URBAN_STYLE, "#112233", "#445566", "#778899");
        assert_eq!(p9.get("R=3 G=68 B=96").unwrap(), "#112233");
        assert_eq!(p9.get("R=252 G=185 B=30").unwrap(), "#445566");

        // Style 10 (Tri-Color Bands): maps Cover Blue, Cover Orange, Cover Ink
        let p10 = build_template_palette_overrides(TRICOLOR_STYLE, "#112233", "#445566", "#778899");
        assert_eq!(p10.get("Cover Blue").unwrap(), "#112233");
        assert_eq!(p10.get("Cover Orange").unwrap(), "#445566");
        assert_eq!(p10.get("Cover Ink").unwrap(), "#778899");

        // Style 11 (Prism Diamonds): maps Prism Blue, Prism Orange, Prism Night
        let p11 = build_template_palette_overrides(PRISM_STYLE, "#112233", "#445566", "#778899");
        assert_eq!(p11.get("Prism Blue").unwrap(), "#112233");
        assert_eq!(p11.get("Prism Orange").unwrap(), "#445566");
        assert_eq!(p11.get("Prism Night").unwrap(), "#778899");

        // Style 12 (Quarter Stack): maps Stack Clay, Stack Marigold, Stack Ink
        let p12 = build_template_palette_overrides(QUARTER_STYLE, "#112233", "#445566", "#778899");
        assert_eq!(p12.get("Stack Clay").unwrap(), "#112233");
        assert_eq!(p12.get("Stack Marigold").unwrap(), "#445566");
        assert_eq!(p12.get("Stack Ink").unwrap(), "#778899");
    }

    #[test]
    fn test_execute_generate_cover_adjusts_template_colors() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", serde_json::json!({})).unwrap();

        let st = PubgenState {
            cover_style: 0, // Wave Curves
            cover_color_primary: "#123456".into(),
            cover_color_accent: "#654321".into(),
            cover_color_dark: "#111111".into(),
            ..PubgenState::default()
        };

        execute_generate_cover(&mut app, &st).unwrap();

        let active = app.session.active().unwrap();
        // Check swatches in document were overridden
        let primary_swatch = active.doc.swatches.iter().find(|s| s.name == "R=8 G=38 B=65");
        assert!(primary_swatch.is_some(), "Primary swatch R=8 G=38 B=65 must exist in document");
        if let Some(s) = primary_swatch {
            if let designcraft_color::SwatchValue::Color { color, .. } = &s.value {
                let [r, g, b, _] = color.to_rgba8(1.0);
                let hex = format!("#{:02X}{:02X}{:02X}", r, g, b);
                assert_eq!(hex, "#123456", "Primary swatch color should adjust to user choice");
            } else {
                panic!("Expected SwatchValue::Color for primary swatch");
            }
        }

        let accent_swatch = active.doc.swatches.iter().find(|s| s.name == "R=245 G=135 B=31");
        assert!(accent_swatch.is_some(), "Accent swatch R=245 G=135 B=31 must exist in document");
        if let Some(s) = accent_swatch {
            if let designcraft_color::SwatchValue::Color { color, .. } = &s.value {
                let [r, g, b, _] = color.to_rgba8(1.0);
                let hex = format!("#{:02X}{:02X}{:02X}", r, g, b);
                assert_eq!(hex, "#654321", "Accent swatch color should adjust to user choice");
            } else {
                panic!("Expected SwatchValue::Color for accent swatch");
            }
        }
    }

    #[test]
    fn cover_theme_images_fallback_and_custom_propagation() {
        let (hero_empty, land_empty) = resolve_cover_theme_images("", "");
        assert!(hero_empty.ends_with("image.jpg"), "expected image_theme/image.jpg, got {hero_empty}");
        assert!(land_empty.contains("image_theme"), "expected image_theme fallback, got {land_empty}");

        let (hero_legacy, land_legacy) = resolve_cover_theme_images("outputs/city_skyline.jpg", "outputs/city_landscape.jpg");
        assert!(hero_legacy.ends_with("image.jpg"), "expected image_theme/image.jpg for legacy default, got {hero_legacy}");
        assert!(land_legacy.contains("image_theme"), "expected image_theme fallback for legacy default, got {land_legacy}");

        let tmp = tempfile::tempdir().unwrap();
        let custom_a = tmp.path().join("custom_a.jpg");
        let custom_b = tmp.path().join("custom_b.jpg");
        std::fs::write(&custom_a, b"a").unwrap();
        std::fs::write(&custom_b, b"b").unwrap();
        let a_str = custom_a.to_string_lossy().to_string();
        let b_str = custom_b.to_string_lossy().to_string();

        let (h1, l1) = resolve_cover_theme_images(&a_str, "");
        assert_eq!(h1, a_str);
        assert_eq!(l1, a_str, "single custom hero image should propagate to landscape slot");

        let (h2, l2) = resolve_cover_theme_images("", &b_str);
        assert_eq!(h2, b_str, "single custom landscape image should propagate to hero slot");
        assert_eq!(l2, b_str);

        let (h3, l3) = resolve_cover_theme_images(&a_str, &b_str);
        assert_eq!(h3, a_str);
        assert_eq!(l3, b_str);
    }
}
