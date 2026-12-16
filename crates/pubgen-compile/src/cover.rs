//! Cover-art rendering for the headless publication compiler.
//!
//! Applies a `.designcraft` cover template via `template.page.apply` using the cover card's
//! settings (style/template, text slots, image slots, and palette overrides). When a cover card
//! carries no settings or its template cannot be resolved, it falls back to a plain title page
//! and records a `cover.plain` diagnostic so partial output is never silent.

use crate::executor::ExecOutcome;
use crate::host::CompileHost;
use crate::stage::StagedProject;
use designcraft_doc::color::Color;
use pubgen_core::{DiagnosticItem, DiagnosticSeverity, Language, PublicationCard, PublicationMetadata};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// Hand-designed cover templates in `assets/addons/bps_dda/templates/covers/` and `bps_brs/`.
pub const CANONICAL_TEMPLATES: &[&str] = &[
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

const URBAN_STYLE: usize = 9;
const TRICOLOR_STYLE: usize = 10;
const PRISM_STYLE: usize = 11;
const QUARTER_STYLE: usize = 12;
const BRS_STYLE: usize = 13;

/// Resolves a cover template or cover asset path across CWD, workspace root, and executable dir.
pub fn resolve_template_path(path: &str) -> Option<PathBuf> {
    let mut candidates = vec![path.to_string()];
    if let Some(rel) = path.strip_prefix("assets/templates/") {
        candidates.push(format!("assets/addons/bps_brs/templates/{rel}"));
        candidates.push(format!("assets/addons/bps_dda/templates/{rel}"));
    }
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    for cand in candidates {
        let p = Path::new(&cand);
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

/// Normalizes a template name or file stem for loose matching (lowercase, alphanumeric tokens).
fn normalize_template_name(raw: &str) -> String {
    let stripped = raw.trim().trim_start_matches(|c: char| c.is_ascii_digit() || c == '_');
    stripped
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Maps a cover template name or style index string to its canonical template index.
pub fn cover_style_index(raw: &str) -> Option<usize> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(idx) = trimmed.parse::<usize>()
        && idx < CANONICAL_TEMPLATES.len()
    {
        return Some(idx);
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("brs") {
        return Some(BRS_STYLE);
    }
    let norm_query = normalize_template_name(trimmed);
    for (idx, path) in CANONICAL_TEMPLATES.iter().enumerate() {
        let stem = Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if stem.is_empty() {
            continue;
        }
        let stem_lower = stem.to_ascii_lowercase();
        let norm_stem = normalize_template_name(stem);
        if lower == stem_lower
            || lower.contains(&stem_lower)
            || (!norm_stem.is_empty() && (norm_query == norm_stem || norm_query.contains(&norm_stem)))
        {
            return Some(idx);
        }
    }
    None
}

fn blend_hex(hex: &str, target: [f64; 3], t: f64) -> String {
    let rgb = Color::from_hex(hex).map(|c| c.to_rgb()).unwrap_or([0.5, 0.5, 0.5]);
    let r = ((rgb[0] as f64 + (target[0] - rgb[0] as f64) * t).clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = ((rgb[1] as f64 + (target[1] - rgb[1] as f64) * t).clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = ((rgb[2] as f64 + (target[2] - rgb[2] as f64) * t).clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Builds swatch palette overrides for `template.page.apply`.
pub fn build_template_palette_overrides(style: usize, primary: &str, accent: &str, dark: &str) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("Primary".into(), json!(primary));
    map.insert("Accent".into(), json!(accent));
    map.insert("Dark".into(), json!(dark));

    match style {
        0..=8 => {
            map.insert("R=8 G=38 B=65".into(), json!(primary));
            map.insert("R=245 G=135 B=31".into(), json!(accent));
            map.insert("R=255 G=155 B=35".into(), json!(blend_hex(accent, [1.0, 1.0, 1.0], 0.12)));
            map.insert("R=208 G=114 B=26".into(), json!(blend_hex(accent, [0.0, 0.0, 0.0], 0.15)));
            map.insert("R=255 G=145 B=33".into(), json!(blend_hex(accent, [1.0, 1.0, 1.0], 0.08)));
            map.insert("R=240 G=132 B=30".into(), json!(blend_hex(accent, [0.0, 0.0, 0.0], 0.06)));
            map.insert("R=225 G=124 B=28".into(), json!(blend_hex(accent, [0.0, 0.0, 0.0], 0.14)));
            map.insert("R=220 G=121 B=27".into(), json!(blend_hex(accent, [0.0, 0.0, 0.0], 0.20)));
            map.insert("C=100 M=100 Y=0 K=0".into(), json!(primary));
            map.insert("R=51 G=65 B=85".into(), json!(blend_hex(dark, [1.0, 1.0, 1.0], 0.20)));
        }
        URBAN_STYLE => {
            map.insert("R=3 G=68 B=96".into(), json!(primary));
            map.insert("R=252 G=185 B=30".into(), json!(accent));
        }
        TRICOLOR_STYLE => {
            map.insert("Cover Blue".into(), json!(primary));
            map.insert("Cover Orange".into(), json!(accent));
            map.insert("Cover Ink".into(), json!(dark));
            let green_val = if accent.eq_ignore_ascii_case("#f38b1e") { "#74bf45".to_string() } else { blend_hex(primary, [0.45, 0.75, 0.27], 0.6) };
            map.insert("Cover Green".into(), json!(green_val));
        }
        PRISM_STYLE => {
            map.insert("Prism Blue".into(), json!(primary));
            map.insert("Prism Orange".into(), json!(accent));
            map.insert("Prism Night".into(), json!(dark));
            map.insert("Prism Deep".into(), json!(blend_hex(dark, [0.05, 0.23, 0.31], 0.4)));
            map.insert("Prism Sky".into(), json!(blend_hex(primary, [1.0, 1.0, 1.0], 0.45)));
            map.insert("Prism Mint".into(), json!(blend_hex(accent, [0.75, 0.89, 0.80], 0.6)));
            map.insert("Prism Ice".into(), json!(blend_hex(primary, [1.0, 1.0, 1.0], 0.85)));
            let green_val = if accent.eq_ignore_ascii_case("#f38b1e") { "#74bf45".to_string() } else { blend_hex(primary, [0.45, 0.75, 0.27], 0.5) };
            map.insert("Prism Green".into(), json!(green_val));
        }
        QUARTER_STYLE => {
            map.insert("Stack Clay".into(), json!(primary));
            map.insert("Stack Marigold".into(), json!(accent));
            map.insert("Stack Ink".into(), json!(dark));
            let teal_val = if primary.eq_ignore_ascii_case("#c75b39") { "#2f6f6b".to_string() } else { blend_hex(primary, [0.18, 0.44, 0.42], 0.5) };
            map.insert("Stack Teal".into(), json!(teal_val));
            let sage_val = if accent.eq_ignore_ascii_case("#e8a33d") { "#93a98c".to_string() } else { blend_hex(accent, [0.58, 0.66, 0.55], 0.5) };
            map.insert("Stack Sage".into(), json!(sage_val));
            map.insert("Stack Blush".into(), json!(blend_hex(accent, [1.0, 0.9, 0.85], 0.65)));
        }
        _ => {}
    }

    map
}

fn setting_str<'a>(card: &'a PublicationCard, key: &str) -> Option<&'a str> {
    card.settings.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

fn resolve_style(metadata: &PublicationMetadata, card: &PublicationCard) -> Result<usize, String> {
    if let Some(idx) = card.settings.get("cover_style").and_then(Value::as_u64).map(|v| v as usize) {
        if idx < CANONICAL_TEMPLATES.len() {
            return Ok(idx);
        }
        return Err(format!("unknown cover style index {idx}"));
    }
    if let Some(raw) = setting_str(card, "cover_style")
        .or_else(|| setting_str(card, "template"))
        .or_else(|| setting_str(card, "style"))
    {
        if let Some(idx) = cover_style_index(raw) {
            return Ok(idx);
        }
        return Err(format!("unknown cover template '{raw}'"));
    }
    Ok(if metadata.profile_id == "bps_brs" { BRS_STYLE } else { 0 })
}

fn resolve_asset_path(stage: &StagedProject, raw: &str) -> Option<String> {
    let trimmed = raw.trim().replace('\\', "/");
    if trimmed.is_empty() {
        return None;
    }
    let mut candidates = vec![trimmed.clone(), format!("assets/{trimmed}")];
    if let Some(fname) = Path::new(&trimmed).file_name().and_then(|s| s.to_str()) {
        candidates.push(format!("assets/{fname}"));
        candidates.push(fname.to_string());
    }
    for cand in candidates {
        let p = stage.path(&cand);
        if p.is_file() {
            return Some(p.to_string_lossy().into_owned());
        }
    }
    if Path::new(&trimmed).is_file() {
        return Some(trimmed);
    }
    resolve_template_path(&trimmed).map(|p| p.to_string_lossy().into_owned())
}

/// Draws the cover card using `template.page.apply` when cover settings and a template exist,
/// falling back to a plain title page with a `cover.plain` diagnostic otherwise.
pub(crate) fn draw_cover(
    host: &mut dyn CompileHost,
    metadata: &PublicationMetadata,
    card: &PublicationCard,
    stage: &StagedProject,
    outcome: &mut ExecOutcome,
) -> Result<(), String> {
    if card.settings.is_empty() {
        return draw_plain_cover(host, metadata);
    }

    let style = match resolve_style(metadata, card) {
        Ok(style) => style,
        Err(reason) => {
            outcome.diagnostics.push(DiagnosticItem {
                severity: DiagnosticSeverity::Warning,
                stage: "cover".into(),
                code: "template.unknown".into(),
                card: Some(card.id.clone()),
                message: format!("card {} ({}) was rendered as a plain title page: {reason}", card.id, card.title),
            });
            return draw_plain_cover(host, metadata);
        }
    };
    let tpl_file = CANONICAL_TEMPLATES
        .get(style)
        .and_then(|rel| resolve_template_path(rel))
        .or_else(|| {
            let staged = stage.path("template.designcraft");
            staged.is_file().then_some(staged)
        });

    let Some(tpl_file) = tpl_file else {
        outcome.diagnostics.push(DiagnosticItem {
            severity: DiagnosticSeverity::Warning,
            stage: "cover".into(),
            code: "cover.plain".into(),
            card: Some(card.id.clone()),
            message: format!(
                "card {} ({}) was rendered as a plain title page: cover template for style {} was not found",
                card.id, card.title, style
            ),
        });
        return draw_plain_cover(host, metadata);
    };

    let primary = setting_str(card, "cover_color_primary").or_else(|| setting_str(card, "primary")).unwrap_or("#0072bc");
    let accent = setting_str(card, "cover_color_accent").or_else(|| setting_str(card, "accent")).unwrap_or("#f5ab19");
    let dark = setting_str(card, "cover_color_dark").or_else(|| setting_str(card, "dark")).unwrap_or("#122647");

    let title = setting_str(card, "title").unwrap_or(metadata.title.as_str());
    let title2 = setting_str(card, "title2")
        .or_else(|| setting_str(card, "title_en"))
        .or(metadata.title_en.as_deref())
        .unwrap_or("");
    let year = setting_str(card, "year").unwrap_or("");
    let volume = setting_str(card, "volume").unwrap_or("");
    let catalogue = setting_str(card, "catalogue").unwrap_or("");
    let code = setting_str(card, "code").unwrap_or("");
    let agency = setting_str(card, "agency")
        .or_else(|| setting_str(card, "pub_office"))
        .or_else(|| metadata.extra.get("agency").map(String::as_str))
        .unwrap_or("");

    let clean_slot = |s: &str| s.replace('\r', "");
    let mut text_slots = Map::new();
    text_slots.insert("title".into(), json!(clean_slot(title)));
    if !title2.is_empty() {
        text_slots.insert("title#2".into(), json!(clean_slot(title2)));
    }
    if metadata.language == Language::IdEn
        && let Some(title_en) = setting_str(card, "title_en").or(metadata.title_en.as_deref())
        && !title_en.trim().is_empty()
        && !title2.eq_ignore_ascii_case(title_en.trim())
    {
        text_slots.insert("title_en".into(), json!(clean_slot(title_en.trim())));
    }
    if !year.is_empty() {
        text_slots.insert("year".into(), json!(clean_slot(year)));
    }
    if !volume.is_empty() {
        text_slots.insert("volume".into(), json!(clean_slot(volume)));
    }
    if !catalogue.is_empty() {
        text_slots.insert("catalogue".into(), json!(clean_slot(catalogue)));
    }
    if !code.is_empty() {
        text_slots.insert("code".into(), json!(clean_slot(code)));
    }
    if !agency.is_empty() {
        text_slots.insert("agency".into(), json!(clean_slot(agency)));
    }

    let mut image_slots = Map::new();
    if let Some(hero) = setting_str(card, "image_skyline")
        .or_else(|| setting_str(card, "image_hero"))
        .or_else(|| setting_str(card, "hero"))
        .or_else(|| setting_str(card, "image_1"))
        .and_then(|s| resolve_asset_path(stage, s))
        .or_else(|| resolve_template_path("assets/templates/image_theme/image.jpg").map(|p| p.to_string_lossy().into_owned()))
    {
        image_slots.insert("hero".into(), json!(hero));
    }
    if let Some(land) = setting_str(card, "image_landscape")
        .or_else(|| setting_str(card, "image_lanscape"))
        .or_else(|| setting_str(card, "landscape"))
        .and_then(|s| resolve_asset_path(stage, s))
        .or_else(|| resolve_template_path("assets/templates/image_theme/image_lanscape.jpg").map(|p| p.to_string_lossy().into_owned()))
    {
        image_slots.insert("landscape".into(), json!(land));
    }
    if let Some(logo) = setting_str(card, "image_logo")
        .or_else(|| setting_str(card, "office_logo"))
        .or_else(|| setting_str(card, "logo"))
        .and_then(|s| resolve_asset_path(stage, s))
    {
        image_slots.insert("logo".into(), json!(logo));
    }

    let mut apply_params = json!({
        "path": tpl_file.to_string_lossy(),
        "before": 0,
        "slots": {
            "text": text_slots,
            "image": image_slots,
        },
        "palette": build_template_palette_overrides(style, primary, accent, dark),
    });
    if metadata.language == Language::IdEn {
        apply_params["lang"] = json!("bilingual");
    }

    if let Err(err) = host.run("template.page.apply", apply_params) {
        outcome.diagnostics.push(DiagnosticItem {
            severity: DiagnosticSeverity::Warning,
            stage: "cover".into(),
            code: "cover.plain".into(),
            card: Some(card.id.clone()),
            message: format!("card {} ({}) fell back to a plain title page: template.page.apply failed: {err}", card.id, card.title),
        });
        return draw_plain_cover(host, metadata);
    }

    // `template.page.apply` with `before: 0` inserts the cover ahead of the initial blank page;
    // drop the trailing blank seed page so subsequent cards start on page 1.
    if host.doc().is_some_and(|d| d.doc.page_count() > 1) {
        host.run("layout.pages.delete", json!({"pages": [1]}))?;
    }
    host.run("selection.set", json!({"ids": []}))?;
    Ok(())
}

fn draw_plain_cover(host: &mut dyn CompileHost, metadata: &PublicationMetadata) -> Result<(), String> {
    let state = host.doc().ok_or_else(|| "no document is open".to_string())?;
    let (_, spread, page) = state.doc.pages().next().ok_or_else(|| "the document has no pages".to_string())?;
    let rect = page.margin_rect();
    let mut text = metadata.title.clone();
    if let Some(title_en) = metadata.title_en.as_ref().filter(|t| !t.trim().is_empty()) {
        text.push_str("\n\n");
        text.push_str(title_en);
    }
    host.run(
        "frame.create",
        json!({"spread": {"kind": "doc", "index": spread}, "rect": [rect.x0, rect.y0, rect.x1, rect.y1], "content": "text", "text": text, "caret": false}),
    )?;
    host.run("selection.set", json!({"ids": []}))?;
    Ok(())
}

fn transform_inside_cover_item(
    it: &mut designcraft_doc::Item,
    text_stories: &mut Vec<designcraft_doc::StoryId>,
    graphics: &mut Vec<(designcraft_doc::ItemId, designcraft_doc::AssetId)>,
) {
    let lbl = it.label.to_ascii_lowercase();
    let nm = it.name.to_ascii_lowercase();
    match &mut it.content {
        designcraft_doc::Content::Text(tf) => {
            it.fill = designcraft_doc::Fill::none();
            text_stories.push(tf.story);
        }
        designcraft_doc::Content::Graphic(g) => {
            it.fill = designcraft_doc::Fill::none();
            graphics.push((it.id, g.asset));
        }
        designcraft_doc::Content::Group { items } => {
            it.fill = designcraft_doc::Fill::none();
            for sub in items.iter_mut() {
                transform_inside_cover_item(std::sync::Arc::make_mut(sub), text_stories, graphics);
            }
        }
        designcraft_doc::Content::Unassigned => {
            if lbl.contains("accent") || lbl.contains("band") || nm.contains("band") {
                it.fill = designcraft_doc::Fill::none();
                it.stroke = designcraft_doc::Stroke::none();
            } else {
                it.fill = designcraft_doc::Fill::swatch("[Paper]");
                it.stroke = designcraft_doc::Stroke {
                    swatch: "[Black]".to_string(),
                    weight: 0.75,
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
        }
    }
}

fn asset_to_grayscale(doc: &mut designcraft_doc::Document, old_aid: designcraft_doc::AssetId) -> Option<designcraft_doc::AssetId> {
    let asset = doc.assets.get(&old_aid)?.clone();
    let bytes: Vec<u8> = if let Ok(b) = asset.data.load() {
        (*b).clone()
    } else if let Some(link) = &asset.link {
        std::fs::read(link).ok()?
    } else {
        return None;
    };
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
        let lum = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32).round().clamp(0.0, 255.0) as u8;
        out_img.put_pixel(x, y, image::Rgba([lum, lum, lum, a]));
    }
    let mut out_bytes = Vec::new();
    out_img.write_to(&mut std::io::Cursor::new(&mut out_bytes), image::ImageFormat::Png).ok()?;
    let new_aid = designcraft_doc::AssetId(doc.alloc());
    let new_asset = designcraft_doc::Asset {
        id: new_aid,
        name: format!("{}_gray.png", asset.name.trim_end_matches(".png").trim_end_matches(".jpg")),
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

/// Draws the monochrome inside cover page right after page 1 by duplicating spread 0 and converting
/// shapes to `[Paper]`/`[Black]` outlines, text to `[Black]`, and embedded images to greyscale.
pub(crate) fn draw_inside_cover(
    host: &mut dyn CompileHost,
    _metadata: &PublicationMetadata,
    _card: Option<&PublicationCard>,
    _stage: &StagedProject,
) -> Result<(), String> {
    let before_ids: std::collections::HashSet<designcraft_doc::ItemId> = host
        .doc()
        .map_or_else(std::collections::HashSet::new, |d| d.doc.spreads.iter().flat_map(|sp| sp.items.iter().map(|it| it.id)).collect());

    host.run("layout.pages.duplicateSpread", json!({"spread": 0}))?;
    let Some((inside_si, _)) = host.doc().and_then(|d| d.doc.page_loc(1)) else {
        return Ok(());
    };
    if let Some(session) = host.session_mut() {
        session
            .edit(|doc, _| {
                let mut text_stories = Vec::new();
                let mut graphics = Vec::new();
                if let Some(sp) = doc.spreads.get_mut(inside_si) {
                    let sp = std::sync::Arc::make_mut(sp);
                    for it in &mut sp.items {
                        if before_ids.contains(&it.id) {
                            continue;
                        }
                        transform_inside_cover_item(std::sync::Arc::make_mut(it), &mut text_stories, &mut graphics);
                    }
                    sp.relayout();
                }
                for (item_id, old_aid) in graphics {
                    if let Some(new_aid) = asset_to_grayscale(doc, old_aid)
                        && let Some(item) = doc.item_mut(item_id)
                        && let designcraft_doc::Content::Graphic(g) = &mut item.content
                    {
                        g.asset = new_aid;
                    }
                }
                for sid in text_stories {
                    if let Some(story) = doc.story_mut(sid) {
                        let len = story.text.len();
                        story.format_chars(0..len, |f| f.over.fill = Some("[Black]".to_string()));
                        story.rev += 1;
                    }
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("inside_cover: {e}"))?;
    }
    host.run("selection.set", json!({"ids": []}))?;
    Ok(())
}

/// Draws a clean BPS-style back cover on a new lone spread at the end of the document.
pub(crate) fn draw_back_cover(
    host: &mut dyn CompileHost,
    metadata: &PublicationMetadata,
    cover_card: Option<&PublicationCard>,
    _stage: &StagedProject,
    _outcome: &mut ExecOutcome,
) -> Result<(), String> {
    host.run("layout.pages.insert", json!({"count": 1}))?;
    let (spread, rect) = crate::executor::page_rect_pub(host, true)?;
    let (page_x, page_w, page_h) = host
        .doc()
        .and_then(|d| d.doc.pages().last().map(|(_, _, p)| (p.x, p.width, p.height)))
        .unwrap_or((0.0, 595.28, 841.89));

    let primary = cover_card
        .and_then(|c| setting_str(c, "cover_color_primary").or_else(|| setting_str(c, "primary")))
        .unwrap_or("#0072bc");
    let accent = cover_card
        .and_then(|c| setting_str(c, "cover_color_accent").or_else(|| setting_str(c, "accent")))
        .unwrap_or("#f5ab19");
    let dark = cover_card
        .and_then(|c| setting_str(c, "cover_color_dark").or_else(|| setting_str(c, "dark")))
        .unwrap_or("#122647");
    let agency = cover_card
        .and_then(|c| setting_str(c, "agency").or_else(|| setting_str(c, "pub_office")))
        .or_else(|| metadata.extra.get("agency").map(String::as_str))
        .unwrap_or("BADAN PUSAT STATISTIK")
        .replace('\r', "");
    let issn = cover_card.and_then(|c| setting_str(c, "code")).unwrap_or("");
    let year = cover_card.and_then(|c| setting_str(c, "year")).unwrap_or("2026");

    // Vertical accent bands matching the front cover silhouette (in spread coords).
    let bar_x = page_x + page_w * 0.62;
    let band_y0 = page_h * 0.28;
    let band_y1 = page_h * 0.50;
    if let Some(session) = host.session_mut() {
        let dark_sw = pubgen_core::charts::emitter::ensure_swatch(session, dark)?;
        let primary_sw = pubgen_core::charts::emitter::ensure_swatch(session, primary)?;
        let accent_sw = pubgen_core::charts::emitter::ensure_swatch(session, accent)?;
        pubgen_core::charts::emitter::emit_rect(session, spread, [bar_x, 0.0, bar_x + 36.0, page_h], &accent_sw, "[None]", 0.0)?;
        pubgen_core::charts::emitter::emit_rect(session, spread, [bar_x + 44.0, 0.0, bar_x + 62.0, page_h], &primary_sw, "[None]", 0.0)?;
        pubgen_core::charts::emitter::emit_rect(session, spread, [page_x, band_y0, page_x + page_w * 0.78, band_y1], &dark_sw, "[None]", 0.0)?;
    }
    let motto = if metadata.language == Language::IdEn {
        "DATA\nMENCERDASKAN BANGSA\nEnlighten The Nation"
    } else {
        "DATA\nMENCERDASKAN BANGSA"
    };
    let res = host.run(
        "frame.create",
        json!({"spread": {"kind": "doc", "index": spread}, "rect": [rect[0], band_y0 + 36.0, page_x + page_w * 0.74, band_y1 - 24.0], "content": "text", "text": motto, "caret": false}),
    )?;
    if let Some(sid) = res.get("story").and_then(Value::as_u64)
        && let Some(session) = host.session_mut()
    {
        session
            .edit(|doc, _| {
                if let Some(story) = doc.story_mut(designcraft_doc::StoryId(sid)) {
                    let len = story.text.len();
                    story.format_chars(0..len, |f| {
                        f.over.fill = Some("[Paper]".into());
                        f.over.size = Some(18.0);
                        f.over.font_style = Some("Bold".into());
                    });
                    story.format_paras(0..len, |p| p.para.align = Some(designcraft_doc::Align::Center));
                    story.rev += 1;
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("back_cover.motto: {e}"))?;
    }

    // Bottom agency + title + ISSN/year strip.
    let mut footer_text = agency;
    if !metadata.title.trim().is_empty() {
        footer_text.push('\n');
        footer_text.push_str(metadata.title.trim());
    }
    if metadata.language == Language::IdEn
        && let Some(en) = metadata.title_en.as_deref().map(str::trim).filter(|s| !s.is_empty())
    {
        footer_text.push('\n');
        footer_text.push_str(en);
    }
    if !issn.is_empty() {
        footer_text.push_str(&format!("\nISSN {issn}  |  {year}"));
    }
    let bot_res = host.run(
        "frame.create",
        json!({"spread": {"kind": "doc", "index": spread}, "rect": [rect[0], page_h - 140.0, rect[2], page_h - 36.0], "content": "text", "text": footer_text, "caret": false}),
    )?;
    if let Some(sid) = bot_res.get("story").and_then(Value::as_u64)
        && let Some(session) = host.session_mut()
    {
        session
            .edit(|doc, _| {
                if let Some(story) = doc.story_mut(designcraft_doc::StoryId(sid)) {
                    let len = story.text.len();
                    story.format_chars(0..len, |f| f.over.size = Some(8.5));
                    story.rev += 1;
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("back_cover.footer: {e}"))?;
    }

    host.run("selection.set", json!({"ids": []}))?;
    Ok(())
}
