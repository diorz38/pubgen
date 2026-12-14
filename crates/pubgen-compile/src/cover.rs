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
    for (idx, path) in CANONICAL_TEMPLATES.iter().enumerate() {
        let stem = Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if !stem.is_empty() && (lower == stem.to_ascii_lowercase() || lower.contains(&stem.to_ascii_lowercase())) {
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
    if let Some(raw) = setting_str(card, "cover_style").or_else(|| setting_str(card, "template")) {
        if let Some(idx) = cover_style_index(raw) {
            return Ok(idx);
        }
        return Err(format!("unknown cover template '{raw}'"));
    }
    Ok(if metadata.profile_id == "bps_brs" { BRS_STYLE } else { 0 })
}

fn resolve_asset_path(stage: &StagedProject, raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    for cand in [trimmed.to_string(), format!("assets/{trimmed}")] {
        let p = stage.path(&cand);
        if p.is_file() {
            return Some(p.to_string_lossy().into_owned());
        }
    }
    if Path::new(trimmed).is_file() {
        return Some(trimmed.to_string());
    }
    resolve_template_path(trimmed).map(|p| p.to_string_lossy().into_owned())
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

    let mut text_slots = Map::new();
    text_slots.insert("title".into(), json!(title));
    if !title2.is_empty() {
        text_slots.insert("title#2".into(), json!(title2));
    }
    if metadata.language == Language::IdEn
        && let Some(title_en) = setting_str(card, "title_en").or(metadata.title_en.as_deref())
        && !title_en.trim().is_empty()
        && !title2.eq_ignore_ascii_case(title_en.trim())
    {
        text_slots.insert("title_en".into(), json!(title_en.trim()));
    }
    if !year.is_empty() {
        text_slots.insert("year".into(), json!(year));
    }
    if !volume.is_empty() {
        text_slots.insert("volume".into(), json!(volume));
    }
    if !catalogue.is_empty() {
        text_slots.insert("catalogue".into(), json!(catalogue));
    }
    if !code.is_empty() {
        text_slots.insert("code".into(), json!(code));
    }
    if !agency.is_empty() {
        text_slots.insert("agency".into(), json!(agency));
    }

    let mut image_slots = Map::new();
    if let Some(hero) = setting_str(card, "image_skyline")
        .or_else(|| setting_str(card, "hero"))
        .and_then(|s| resolve_asset_path(stage, s))
        .or_else(|| resolve_template_path("assets/templates/image_theme/image.jpg").map(|p| p.to_string_lossy().into_owned()))
    {
        image_slots.insert("hero".into(), json!(hero));
    }
    if let Some(land) = setting_str(card, "image_landscape")
        .or_else(|| setting_str(card, "landscape"))
        .and_then(|s| resolve_asset_path(stage, s))
        .or_else(|| resolve_template_path("assets/templates/image_theme/image_lanscape.jpg").map(|p| p.to_string_lossy().into_owned()))
    {
        image_slots.insert("landscape".into(), json!(land));
    }
    if let Some(logo) = setting_str(card, "image_logo")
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
