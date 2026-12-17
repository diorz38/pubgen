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
use pubgen_core::{CardKind, DiagnosticItem, DiagnosticSeverity, Language, PublicationCard, PublicationMetadata};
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

/// Resolves a cover template or cover asset path across installed add-ons (when provided),
/// CWD, workspace root, and executable dir.
pub fn resolve_template_path(path: &str) -> Option<PathBuf> {
    resolve_template_path_with_addons(path, None)
}

pub fn resolve_template_path_with_addons(path: &str, addons_dir: Option<&Path>) -> Option<PathBuf> {
    resolve_template_path_with_stage(path, addons_dir, None)
}

pub(crate) fn resolve_template_path_with_stage(path: &str, addons_dir: Option<&Path>, stage: Option<&StagedProject>) -> Option<PathBuf> {
    if let Some(addon_hit) = pubgen_core::addons::resolve_template_in_addons(addons_dir, path) {
        return Some(addon_hit);
    }
    if let Some(staged_hit) = stage.and_then(|s| s.resolve_addon_template(path)) {
        return Some(staged_hit);
    }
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
#[allow(dead_code)]
pub(crate) fn draw_cover(
    host: &mut dyn CompileHost,
    metadata: &PublicationMetadata,
    card: &PublicationCard,
    stage: &StagedProject,
    outcome: &mut ExecOutcome,
) -> Result<(), String> {
    let _ = draw_cover_with_addons(host, metadata, card, stage, outcome, None, None)?;
    Ok(())
}

/// Renders the cover card with optional add-on template resolution. Returns `true` when BRS
/// template spread 1 (`POINT` page) was also applied directly from the template.
fn resolve_profile_addon_cover_template(
    profile_id: &str,
    card: &PublicationCard,
    addons_dir: Option<&Path>,
    stage: &StagedProject,
) -> Option<PathBuf> {
    let templates = addons_dir
        .and_then(|dir| {
            let addon_dir = dir.join(profile_id);
            if !addon_dir.is_dir() {
                return None;
            }
            let list = pubgen_core::addons::load_addon_dir(&addon_dir, true).ok()?.list_cover_templates();
            (!list.is_empty()).then_some(list)
        })
        .unwrap_or_else(|| stage.list_addon_cover_templates());
    if templates.is_empty() {
        return None;
    }
    if let Some(idx) = card
        .settings
        .get("cover_style")
        .and_then(Value::as_u64)
        .map(|v| v as usize)
        .or_else(|| setting_str(card, "cover_style").and_then(cover_style_index))
        .filter(|&i| i < CANONICAL_TEMPLATES.len())
        && let Some(rel) = CANONICAL_TEMPLATES.get(idx)
    {
        let stem = Path::new(rel).file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let query = normalize_template_name(stem);
        return templates
            .iter()
            .find(|(name, path)| {
                let nl = name.to_ascii_lowercase();
                let p_stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                nl == stem || p_stem == stem || (!query.is_empty() && normalize_template_name(name) == query)
            })
            .map(|(_, p)| p.clone());
    }
    if let Some(raw) = setting_str(card, "cover_style")
        .or_else(|| setting_str(card, "template"))
        .or_else(|| setting_str(card, "style"))
    {
        let query = normalize_template_name(raw);
        let raw_lower = raw.to_ascii_lowercase();
        if let Some((_, p)) = templates.iter().find(|(name, path)| {
            let nl = name.to_ascii_lowercase();
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            nl == raw_lower || stem == raw_lower || (!query.is_empty() && normalize_template_name(name) == query)
        }) {
            return Some(p.clone());
        }
        return None;
    }
    templates
        .iter()
        .find(|(name, _)| !name.to_ascii_lowercase().contains("back"))
        .or_else(|| templates.first())
        .map(|(_, path)| path.clone())
}

pub(crate) fn draw_cover_with_addons(
    host: &mut dyn CompileHost,
    metadata: &PublicationMetadata,
    card: &PublicationCard,
    stage: &StagedProject,
    outcome: &mut ExecOutcome,
    addons_dir: Option<&Path>,
    fallback_theme: Option<&pubgen_core::addons::AddonThemePreset>,
) -> Result<bool, String> {
    if card.settings.is_empty() {
        draw_plain_cover(host, metadata)?;
        return Ok(false);
    }

    let addon_tpl = resolve_profile_addon_cover_template(&metadata.profile_id, card, addons_dir, stage);
    let style = match resolve_style(metadata, card) {
        Ok(style) => style,
        Err(reason) => {
            if addon_tpl.is_some() {
                0
            } else {
                outcome.diagnostics.push(DiagnosticItem {
                    severity: DiagnosticSeverity::Warning,
                    stage: "cover".into(),
                    code: "template.unknown".into(),
                    card: Some(card.id.clone()),
                    message: format!("card {} ({}) was rendered as a plain title page: {reason}", card.id, card.title),
                });
                draw_plain_cover(host, metadata)?;
                return Ok(false);
            }
        }
    };
    let tpl_file = addon_tpl
        .or_else(|| CANONICAL_TEMPLATES.get(style).and_then(|rel| resolve_template_path_with_addons(rel, addons_dir)))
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
        draw_plain_cover(host, metadata)?;
        return Ok(false);
    };

    if style == BRS_STYLE {
        return draw_brs_front_and_point(host, metadata, card, stage, &tpl_file, outcome);
    }

    let primary = setting_str(card, "cover_color_primary")
        .or_else(|| setting_str(card, "primary"))
        .or_else(|| fallback_theme.map(|t| t.primary.as_str()).filter(|s| !s.trim().is_empty()))
        .unwrap_or("#0072bc");
    let accent = setting_str(card, "cover_color_accent")
        .or_else(|| setting_str(card, "accent"))
        .or_else(|| fallback_theme.map(|t| t.accent.as_str()).filter(|s| !s.trim().is_empty()))
        .unwrap_or("#f5ab19");
    let dark = setting_str(card, "cover_color_dark")
        .or_else(|| setting_str(card, "dark"))
        .or_else(|| fallback_theme.map(|t| t.dark.as_str()).filter(|s| !s.trim().is_empty()))
        .unwrap_or("#122647");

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
        draw_plain_cover(host, metadata)?;
        return Ok(false);
    }

    // `template.page.apply` with `before: 0` inserts the cover ahead of the initial blank page;
    // drop the trailing blank seed page so subsequent cards start on page 1.
    if host.doc().is_some_and(|d| d.doc.page_count() > 1) {
        host.run("layout.pages.delete", json!({"pages": [1]}))?;
    }
    host.run("selection.set", json!({"ids": []}))?;
    Ok(false)
}

pub(crate) fn resolve_brs_footer_texts(metadata: &PublicationMetadata) -> (String, String) {
    let cover = metadata.cards.iter().find(|c| c.kind == CardKind::Cover);
    let raw_title = cover
        .and_then(|c| setting_str(c, "title").or_else(|| setting_str(c, "title1")))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| metadata.title.trim());
    let release_month = cover
        .and_then(|c| {
            setting_str(c, "release_month")
                .or_else(|| setting_str(c, "release_date"))
                .or_else(|| setting_str(c, "date"))
        })
        .map(|s| s.strip_suffix(" 00:00:00").unwrap_or(s).trim())
        .unwrap_or("");
    let title_line = if !release_month.is_empty() && !raw_title.to_ascii_lowercase().contains(&release_month.to_ascii_lowercase()) {
        format!("{}, {release_month}", raw_title.trim_end_matches(',').trim())
    } else {
        raw_title.to_string()
    };
    let release_info = cover.map(format_brs_release_info).unwrap_or_default();
    let nopub_line = if release_info.is_empty() {
        String::new()
    } else if release_info.to_ascii_uppercase().starts_with("BRS") {
        release_info
    } else {
        format!("BRS {release_info}")
    };
    (title_line, nopub_line)
}

fn format_brs_release_info(card: &PublicationCard) -> String {
    let raw_no = setting_str(card, "release_no").or_else(|| setting_str(card, "no")).unwrap_or("").trim();
    let raw_date = setting_str(card, "release_date")
        .or_else(|| setting_str(card, "date"))
        .or_else(|| setting_str(card, "release_month"))
        .unwrap_or("")
        .trim();
    let date_clean = raw_date.strip_suffix(" 00:00:00").unwrap_or(raw_date);
    if !raw_no.is_empty() {
        let prefix = if raw_no.to_ascii_lowercase().starts_with("no") { "" } else { "No. " };
        if !date_clean.is_empty() {
            format!("{prefix}{raw_no}, {date_clean}")
        } else {
            format!("{prefix}{raw_no}")
        }
    } else {
        String::new()
    }
}

fn extract_brs_points_body(metadata: &PublicationMetadata, card: &PublicationCard, stage: &StagedProject) -> String {
    if let Some(val) = card.settings.get("points_body") {
        if let Some(arr) = val.as_array() {
            let lines: Vec<String> = arr.iter().filter_map(Value::as_str).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            if !lines.is_empty() {
                return lines.join("\n");
            }
        } else if let Some(s) = val.as_str()
            && !s.trim().is_empty()
        {
            return s.trim().to_string();
        }
    }
    if let Some(pt_card) = metadata.cards.iter().find(|c| c.id.eq_ignore_ascii_case("POINT"))
        && let Some(src) = pt_card.source.as_deref()
        && let Ok(bytes) = std::fs::read(stage.path(src))
    {
        if src.to_ascii_lowercase().ends_with(".rtf")
            && let Ok(frag) = pubgen_core::import_rtf_to_fragment(src, &bytes)
        {
            let lines: Vec<String> = frag
                .story
                .text
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            if !lines.is_empty() {
                return lines.join("\n");
            }
        } else if let Ok(raw) = String::from_utf8(bytes) {
            if src.to_ascii_lowercase().ends_with(".csv") {
                let lines: Vec<String> = raw
                    .lines()
                    .map(|l| l.trim().trim_matches('"').trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect();
                if !lines.is_empty() {
                    return lines.join("\n");
                }
            } else if !raw.trim().is_empty() {
                return raw.trim().to_string();
            }
        }
    }
    if let Ok(raw) = std::fs::read_to_string(stage.path("csv/POINT.csv")) {
        let lines: Vec<String> = raw
            .lines()
            .map(|l| l.trim().trim_matches('"').trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        if !lines.is_empty() {
            return lines.join("\n");
        }
    }
    String::new()
}

fn extract_slot_image_key(it: &designcraft_doc::Item) -> Option<String> {
    for candidate in [&it.label, &it.name] {
        if let Some(rest) = candidate.trim().strip_prefix("#slot:image:") {
            let key = rest.split('#').next().unwrap_or("").trim();
            if !key.is_empty() {
                return Some(key.to_string());
            }
        }
    }
    None
}

fn collect_graphic_assets_in_item(it: &designcraft_doc::Item, out: &mut Vec<designcraft_doc::AssetId>) {
    match &it.content {
        designcraft_doc::Content::Graphic(g) => out.push(g.asset),
        designcraft_doc::Content::Group { items } => {
            for sub in items {
                collect_graphic_assets_in_item(sub, out);
            }
        }
        _ => {}
    }
}

fn apply_slot_images_and_sanitize_links(
    host: &mut dyn CompileHost,
    apply_res: &Value,
    image_slots: &Map<String, Value>,
) -> Result<(), String> {
    let item_ids: Vec<u64> = apply_res
        .get("items")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default();
    if item_ids.is_empty() {
        return Ok(());
    }

    let mut locked_placements: Vec<(u64, String, String)> = Vec::new();
    if let Some(session) = host.session_mut() {
        session
            .edit(|doc, _| {
                for &raw_id in &item_ids {
                    let fid = designcraft_doc::ItemId(raw_id);
                    if let Some(it) = doc.item_mut(fid)
                        && it.locked
                        && let Some(key) = extract_slot_image_key(it)
                        && let Some(img_path) = image_slots.get(&key).and_then(Value::as_str)
                        && Path::new(img_path).is_file()
                    {
                        it.locked = false;
                        locked_placements.push((raw_id, key, img_path.to_string()));
                    }
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("unlock slot image: {e}"))?;
    }

    for (raw_id, key, img_path) in &locked_placements {
        host.run("file.place", json!({"frame": raw_id, "path": img_path}))?;
        let mode = match key.as_str() {
            "logo" | "emblem" | "mark" | "logo_back" | "qr" | "qr_back" => "fitProportionally",
            _ => "fillProportionally",
        };
        let _ = host.run("object.fit", json!({"mode": mode, "ids": [raw_id]}));
        let _ = host.run("object.fit", json!({"mode": "centerContent", "ids": [raw_id]}));
    }

    if let Some(session) = host.session_mut() {
        session
            .edit(|doc, _| {
                for &(raw_id, _, _) in &locked_placements {
                    if let Some(it) = doc.item_mut(designcraft_doc::ItemId(raw_id)) {
                        it.locked = true;
                    }
                }
                let mut assets_to_check = Vec::new();
                for &raw_id in &item_ids {
                    if let Some(it) = doc.item(designcraft_doc::ItemId(raw_id)) {
                        collect_graphic_assets_in_item(it, &mut assets_to_check);
                    }
                }
                for aid in assets_to_check {
                    if let Some(asset_arc) = doc.assets.get_mut(&aid)
                        && !asset_arc.data.is_empty()
                        && asset_arc.link.as_deref().is_some_and(|l| !Path::new(l).is_file())
                    {
                        let asset = std::sync::Arc::make_mut(asset_arc);
                        asset.link = None;
                        asset.link_relative = None;
                        asset.link_fingerprint = None;
                        asset.link_hash = None;
                    }
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("sanitize template assets: {e}"))?;
    }
    Ok(())
}

fn isolate_back_cover_spread(host: &mut dyn CompileHost, apply_res: &Value) -> Result<(), String> {
    let item_ids: std::collections::HashSet<u64> = apply_res
        .get("items")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default();
    let Some(session) = host.session_mut() else {
        return Ok(());
    };
    session
        .edit(|doc, _| {
            let last_page_idx = doc.page_count().saturating_sub(1);
            let Some((sp_idx, page_in_sp)) = doc.page_loc(last_page_idx) else {
                return Ok(Value::Null);
            };
            if page_in_sp == 0 || doc.spreads.get(sp_idx).is_none_or(|sp| sp.pages.len() < 2) {
                return Ok(Value::Null);
            }
            let new_sp_id = designcraft_doc::SpreadId(doc.alloc());
            let mut moved_page: Option<designcraft_doc::Page> = None;
            let mut moved_items: Vec<std::sync::Arc<designcraft_doc::Item>> = Vec::new();
            let mut offset_x = 0.0_f64;

            if let Some(sp_arc) = doc.spreads.get_mut(sp_idx) {
                let sp = std::sync::Arc::make_mut(sp_arc);
                if let Some(mut pg) = (page_in_sp < sp.pages.len()).then(|| sp.pages.remove(page_in_sp)) {
                    offset_x = pg.x;
                    pg.side = designcraft_doc::PageSide::Left;
                    pg.x = 0.0;
                    moved_page = Some(pg);
                }
                let shift = designcraft_geom::Affine::translate((-offset_x, 0.0));
                let mut kept = designcraft_doc::ItemList::new();
                for it_arc in std::mem::take(&mut sp.items) {
                    if item_ids.contains(&it_arc.id.0) {
                        let mut arc = it_arc;
                        let it = std::sync::Arc::make_mut(&mut arc);
                        it.xf = shift * it.xf;
                        moved_items.push(arc);
                    } else {
                        kept.push(it_arc);
                    }
                }
                sp.items = kept;
                sp.allow_shuffle = false;
                sp.relayout();
            }

            if let Some(pg) = moved_page {
                let mut items = designcraft_doc::ItemList::new();
                for it in moved_items {
                    items.push(it);
                }
                let mut new_sp = designcraft_doc::Spread {
                    id: new_sp_id,
                    pages: vec![pg],
                    items,
                    parent: None,
                    allow_shuffle: false,
                };
                new_sp.relayout();
                doc.spreads.insert(sp_idx + 1, std::sync::Arc::new(new_sp));
            }
            Ok(Value::Null)
        })
        .map_err(|e| format!("isolate_back_cover_spread: {e}"))?;
    Ok(())
}

fn draw_brs_front_and_point(
    host: &mut dyn CompileHost,
    metadata: &PublicationMetadata,
    card: &PublicationCard,
    stage: &StagedProject,
    tpl_file: &Path,
    outcome: &mut ExecOutcome,
) -> Result<bool, String> {
    let tpl_str = tpl_file.to_string_lossy().into_owned();
    let title = setting_str(card, "title").unwrap_or(metadata.title.as_str()).replace('\r', "");
    let agency = setting_str(card, "agency")
        .or_else(|| setting_str(card, "pub_office"))
        .or_else(|| metadata.extra.get("agency").map(String::as_str))
        .unwrap_or("BADAN PUSAT STATISTIK")
        .replace('\r', "");
    let release_info = format_brs_release_info(card);
    let point = setting_str(card, "point").unwrap_or("").replace('\r', "");

    let mut front_text = Map::new();
    front_text.insert("header_title".into(), json!("BERITA\u{2028}RESMI\u{2028}STATISTIK"));
    front_text.insert("agency".into(), json!(agency));
    if !release_info.is_empty() {
        front_text.insert("release_info".into(), json!(release_info));
    }
    if !title.is_empty() {
        front_text.insert("title".into(), json!(title));
    }
    if !point.is_empty() {
        front_text.insert("point".into(), json!(point));
    }

    let mut front_images = Map::new();
    for (slot_key, candidates) in [
        ("hero", ["image_hero", "hero", "image_1"].as_slice()),
        ("logo", ["image_logo", "office_logo", "logo"].as_slice()),
        ("qr", ["qr", "qr_code"].as_slice()),
    ] {
        if let Some(path) = candidates.iter().find_map(|k| setting_str(card, k)).and_then(|s| resolve_asset_path(stage, s)) {
            front_images.insert(slot_key.into(), json!(path));
        }
    }

    let front_params = json!({
        "path": tpl_str,
        "spread_index": 0,
        "before": 0,
        "slots": { "text": front_text, "image": front_images }
    });
    let front_res = match host.run("template.page.apply", front_params) {
        Ok(res) => res,
        Err(err) => {
            outcome.diagnostics.push(DiagnosticItem {
                severity: DiagnosticSeverity::Warning,
                stage: "cover".into(),
                code: "cover.plain".into(),
                card: Some(card.id.clone()),
                message: format!("card {} ({}) fell back to a plain title page: BRS cover failed: {err}", card.id, card.title),
            });
            draw_plain_cover(host, metadata)?;
            return Ok(false);
        }
    };
    apply_slot_images_and_sanitize_links(host, &front_res, &front_images)?;
    if host.doc().is_some_and(|d| d.doc.page_count() > 1) {
        host.run("layout.pages.delete", json!({"pages": [1]}))?;
    }

    let points_body = extract_brs_points_body(metadata, card, stage);
    let theme1 = setting_str(card, "image_theme1")
        .or_else(|| setting_str(card, "theme1"))
        .and_then(|s| resolve_asset_path(stage, s));
    let mut point_applied = false;
    if !points_body.is_empty() || theme1.is_some() {
        let mut pt_text = Map::new();
        if !points_body.is_empty() {
            pt_text.insert("points_body".into(), json!(points_body));
        }
        let mut pt_images = Map::new();
        if let Some(t1) = theme1 {
            pt_images.insert("theme1".into(), json!(t1));
        }
        let pt_params = json!({
            "path": tpl_file.to_string_lossy(),
            "spread_index": 1,
            "after": 0,
            "slots": { "text": pt_text, "image": pt_images }
        });
        if let Ok(pt_res) = host.run("template.page.apply", pt_params) {
            apply_slot_images_and_sanitize_links(host, &pt_res, &pt_images)?;
            point_applied = true;
        }
    }
    host.run("selection.set", json!({"ids": []}))?;
    Ok(point_applied)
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

fn asset_to_grayscale_mode(doc: &mut designcraft_doc::Document, old_aid: designcraft_doc::AssetId, is_light: bool) -> Option<designcraft_doc::AssetId> {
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
        let luma = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
        let val = if is_light {
            (215.0 + (luma / 255.0) * 35.0).round().clamp(0.0, 255.0) as u8
        } else {
            luma.round().clamp(0.0, 255.0) as u8
        };
        out_img.put_pixel(x, y, image::Rgba([val, val, val, a]));
    }
    let mut out_bytes = Vec::new();
    out_img.write_to(&mut std::io::Cursor::new(&mut out_bytes), image::ImageFormat::Png).ok()?;
    let new_aid = designcraft_doc::AssetId(doc.alloc());
    let suffix = if is_light { "light_gray" } else { "gray" };
    let new_asset = designcraft_doc::Asset {
        id: new_aid,
        name: format!("{}_{suffix}.png", asset.name.trim_end_matches(".png").trim_end_matches(".jpg")),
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

fn asset_to_grayscale(doc: &mut designcraft_doc::Document, old_aid: designcraft_doc::AssetId) -> Option<designcraft_doc::AssetId> {
    asset_to_grayscale_mode(doc, old_aid, false)
}

fn keeps_on_back_cover(it: &designcraft_doc::Item) -> bool {
    let lbl = it.label.to_ascii_lowercase();
    let nm = it.name.to_ascii_lowercase();
    if lbl.contains("logo") || nm.contains("logo") || lbl.contains("map") || nm.contains("map") || lbl.contains("peta") || nm.contains("peta") {
        return false;
    }
    match &it.content {
        designcraft_doc::Content::Text(_) => false,
        designcraft_doc::Content::Graphic(_) | designcraft_doc::Content::Unassigned => true,
        designcraft_doc::Content::Group { items } => items.iter().any(|sub| keeps_on_back_cover(sub)),
    }
}

fn transform_back_cover_item(
    it: &mut designcraft_doc::Item,
    dx: f64,
    graphics: &mut Vec<(designcraft_doc::ItemId, designcraft_doc::AssetId, bool)>,
) -> bool {
    let lbl = it.label.to_ascii_lowercase();
    let nm = it.name.to_ascii_lowercase();
    if lbl.contains("map") || nm.contains("map") || lbl.contains("peta") || nm.contains("peta") || lbl.contains("#slot:cover:map") {
        return false;
    }
    if dx.abs() > 0.001 {
        it.xf = designcraft_geom::Affine::translate((dx, 0.0)) * it.xf;
    }
    let bounds = it.inner_bounds();
    match &mut it.content {
        designcraft_doc::Content::Text(_) => false,
        designcraft_doc::Content::Graphic(g) => {
            if lbl.contains("logo") || nm.contains("logo") {
                false
            } else {
                let is_ai_bg = lbl.contains("background") || lbl.contains("ai_preset") || nm.contains("background");
                if is_ai_bg {
                    g.fit_align = 3;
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
            items.retain_mut(|sub| transform_back_cover_item(std::sync::Arc::make_mut(sub), dx, graphics));
            true
        }
        designcraft_doc::Content::Unassigned => {
            let is_logo = lbl.contains("logo") || nm.contains("logo");
            if is_logo {
                false
            } else {
                let is_image_slot =
                    lbl.contains("hero") || lbl.contains("photo") || lbl.contains("landscape") || (lbl.contains("image") && !is_logo);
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

struct BackCoverBranding {
    agency_text: String,
    agency_color: String,
    agency_font: String,
    code_text: String,
}

fn extract_back_cover_branding(
    doc: &designcraft_doc::Document,
    metadata: &PublicationMetadata,
    cover_card: Option<&PublicationCard>,
) -> BackCoverBranding {
    let mut agency_text = None;
    let mut agency_color = None;
    let mut agency_font = None;
    let mut code_text = None;

    fn inspect_item(
        it: &designcraft_doc::Item,
        doc: &designcraft_doc::Document,
        agency_text: &mut Option<String>,
        agency_color: &mut Option<String>,
        agency_font: &mut Option<String>,
        code_text: &mut Option<String>,
    ) {
        let lbl = it.label.to_ascii_lowercase();
        let nm = it.name.to_ascii_lowercase();
        match &it.content {
            designcraft_doc::Content::Text(tf) => {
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
            }
            designcraft_doc::Content::Group { items } => {
                for sub in items {
                    inspect_item(sub, doc, agency_text, agency_color, agency_font, code_text);
                }
            }
            _ => {}
        }
    }

    if let Some(sp0) = doc.spreads.first() {
        for it in &sp0.items {
            inspect_item(it, doc, &mut agency_text, &mut agency_color, &mut agency_font, &mut code_text);
        }
    }

    let fallback_agency = cover_card
        .and_then(|c| setting_str(c, "agency").or_else(|| setting_str(c, "pub_office")))
        .or_else(|| metadata.extra.get("agency").map(String::as_str))
        .unwrap_or("BADAN PUSAT STATISTIK")
        .replace('\r', "");
    let fallback_code = cover_card
        .and_then(|c| setting_str(c, "code"))
        .map(|code| {
            let trimmed = code.trim();
            if trimmed.to_ascii_uppercase().starts_with("ISSN") || trimmed.to_ascii_uppercase().starts_with("ISBN") {
                trimmed.to_string()
            } else {
                format!("ISSN {trimmed}")
            }
        })
        .unwrap_or_default();

    BackCoverBranding {
        agency_text: agency_text.unwrap_or(fallback_agency),
        agency_color: agency_color.unwrap_or_else(|| "#00aeef".to_string()),
        agency_font: agency_font.unwrap_or_else(|| "BIZ UDPGothic".to_string()),
        code_text: if !fallback_code.is_empty() { fallback_code } else { code_text.unwrap_or_default() },
    }
}

struct BackdropSample {
    width: u32,
    height: u32,
    origin: [f64; 2],
    scale: f64,
    pixels: Vec<u8>,
}

impl BackdropSample {
    fn capture(host: &mut dyn CompileHost, abs_page: usize) -> Option<Self> {
        let session = host.session_mut()?;
        let active = session.active()?;
        let (si, pi) = active.doc.page_loc(abs_page)?;
        let pg = active.doc.spreads.get(si)?.pages.get(pi)?;
        let bounds = pg.bounds();
        let longest = bounds.width().max(bounds.height()).max(1.0);
        let scale = (700.0 / longest).clamp(0.1, 0.75);
        let mut renderer = designcraft_render::Renderer::new();
        let img = renderer.render_page(&active.doc, &session.cache, abs_page, scale, false, &designcraft_render::RenderOptions::default())?;
        Some(Self { width: img.width, height: img.height, origin: [bounds.x0, bounds.y0], scale, pixels: img.pixels })
    }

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
                if let Some(p) = self.pixels.get(i..i + 4) {
                    lums.push(relative_luminance([p[0] as f64 / 255.0, p[1] as f64 / 255.0, p[2] as f64 / 255.0]));
                }
                x = x.saturating_add(stride);
            }
            y = y.saturating_add(stride);
        }
        lums.sort_by(f64::total_cmp);
        lums
    }
}

fn relative_luminance(rgb: [f64; 3]) -> f64 {
    let lin = |c: f64| {
        let c = c.clamp(0.0, 1.0);
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

fn contrast_ratio(a: f64, b: f64) -> f64 {
    let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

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

fn pick_readable_text_color(doc: &designcraft_doc::Document, brand_spec: &str, backdrop: &[f64]) -> String {
    let clean = brand_spec.trim();
    let brand = if clean.is_empty() {
        "#00aeef".to_string()
    } else if let Some(existing) = doc.swatches.iter().find(|s| s.name.eq_ignore_ascii_case(clean)).map(|s| s.name.clone()) {
        existing
    } else {
        clean.to_string()
    };
    if backdrop.is_empty() {
        return brand;
    }
    let Some(rgb) = doc.resolve_color(&brand, 1.0).map(|c| c.to_rgb()) else {
        return brand;
    };
    let brand_f64 = [rgb[0] as f64, rgb[1] as f64, rgb[2] as f64];
    const AA: f64 = 4.5;
    if worst_contrast(brand_f64, backdrop) >= AA {
        return brand;
    }
    let target = if worst_contrast([1.0; 3], backdrop) >= worst_contrast([0.0; 3], backdrop) { [1.0; 3] } else { [0.0; 3] };
    let mix = |t: f64| [
        brand_f64[0] + (target[0] - brand_f64[0]) * t,
        brand_f64[1] + (target[1] - brand_f64[1]) * t,
        brand_f64[2] + (target[2] - brand_f64[2]) * t,
    ];
    let mut best = target;
    for step in 1..=20 {
        let candidate = mix(step as f64 / 20.0);
        if worst_contrast(candidate, backdrop) >= AA {
            best = candidate;
            break;
        }
    }
    if worst_contrast(best, backdrop) < worst_contrast(target, backdrop) {
        best = target;
    }
    let c = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", c(best[0]), c(best[1]), c(best[2]))
}

fn mark_page_cover_blank(host: &mut dyn CompileHost, abs_page: usize) -> Result<(), String> {
    let Some(session) = host.session_mut() else {
        return Ok(());
    };
    session
        .edit(|doc, _| {
            if let Some((si, pi)) = doc.page_loc(abs_page)
                && let Some(sp_arc) = doc.spreads.get_mut(si)
            {
                let sp = std::sync::Arc::make_mut(sp_arc);
                if let Some(pg) = sp.pages.get_mut(pi) {
                    pg.margins = designcraft_doc::Margins::uniform(0.0);
                    pg.local_margins = true;
                    pg.parent = None;
                }
                sp.relayout();
            }
            Ok(Value::Null)
        })
        .map(|_| ())
        .map_err(|e| format!("mark_page_cover_blank: {e}"))
}

fn ensure_lone_left_back_cover(host: &mut dyn CompileHost) -> Result<(), String> {
    for _ in 0..2 {
        let info = host.doc().and_then(|s| {
            let doc = &s.doc;
            if !doc.settings.facing_pages {
                return None;
            }
            let last = doc.page_count().checked_sub(1)?;
            let side = doc.page(last)?.side;
            let alone = doc.page_loc(last).is_some_and(|(si, _)| doc.spreads[si].pages.len() == 1);
            Some((last, side, alone))
        });
        let Some((last, side, alone)) = info else {
            return Ok(());
        };
        if (side == designcraft_doc::PageSide::Left && alone) || last == 0 {
            return Ok(());
        }
        host.run("layout.pages.insert", json!({ "after": last - 1, "count": 1 }))?;
        mark_page_cover_blank(host, last)?;
    }
    Ok(())
}

fn place_back_cover_locked_image(
    host: &mut dyn CompileHost,
    spread: usize,
    rect: [f64; 4],
    path: &str,
    label: &str,
) -> Result<Option<u64>, String> {
    if !Path::new(path).is_file() {
        return Ok(None);
    }
    let res = host.run(
        "frame.create",
        json!({ "spread": { "kind": "doc", "index": spread }, "rect": rect, "content": "graphic", "caret": false }),
    )?;
    let Some(fid) = res.get("id").and_then(Value::as_u64) else {
        return Ok(None);
    };
    host.run("file.place", json!({ "path": path, "frame": fid }))?;
    if let Err(err) = host.run("object.fit", json!({ "mode": "fitProportionally", "ids": [fid] })) {
        return Err(format!("back_cover.fitProportionally ({label}): {err}"));
    }
    if let Err(err) = host.run("object.fit", json!({ "mode": "centerContent", "ids": [fid] })) {
        return Err(format!("back_cover.centerContent ({label}): {err}"));
    }
    if let Some(session) = host.session_mut() {
        session
            .edit(|doc, _| {
                if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid)) {
                    it.stroke = designcraft_doc::Stroke::none();
                    it.fill = designcraft_doc::Fill::none();
                    it.locked = true;
                    it.label = label.to_string();
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("back_cover.lock_image ({label}): {e}"))?;
    }
    Ok(Some(fid))
}

#[allow(clippy::too_many_arguments)]
fn place_back_cover_text(
    host: &mut dyn CompileHost,
    spread: usize,
    rect: [f64; 4],
    text: &str,
    label: &str,
    size: f64,
    font_style: &str,
    font_family: &str,
    align: Option<designcraft_doc::Align>,
    brand_color: &str,
    backdrop_lums: &[f64],
) -> Result<(), String> {
    if text.trim().is_empty() {
        return Ok(());
    }
    let res = host.run(
        "frame.create",
        json!({ "spread": { "kind": "doc", "index": spread }, "rect": rect, "content": "text", "text": text, "caret": false }),
    )?;
    let Some(fid) = res.get("id").and_then(Value::as_u64) else {
        return Ok(());
    };
    let target_color = host
        .doc()
        .map(|s| pick_readable_text_color(&s.doc, brand_color, backdrop_lums))
        .unwrap_or_else(|| brand_color.to_string());
    let Some(session) = host.session_mut() else {
        return Ok(());
    };
    let swatch = pubgen_core::charts::emitter::ensure_swatch(session, &target_color)?;
    let font_owned = font_family.to_string();
    let style_owned = font_style.to_string();
    let label_owned = label.to_string();
    session
        .edit(|doc, _| {
            let mut story_id = None;
            if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid)) {
                it.fill = designcraft_doc::Fill::none();
                it.stroke = designcraft_doc::Stroke::none();
                it.locked = true;
                it.label = label_owned;
                if let designcraft_doc::Content::Text(tf) = &it.content {
                    story_id = Some(tf.story);
                }
            }
            if let Some(sid) = story_id
                && let Some(story) = doc.story_mut(sid)
            {
                let len = story.text.len();
                story.format_chars(0..len, |f| {
                    f.over.size = Some(size);
                    f.over.font_style = Some(style_owned.clone());
                    f.over.fill = Some(swatch.clone());
                    if !font_owned.trim().is_empty() {
                        f.over.font_family = Some(font_owned.clone());
                    }
                });
                if let Some(a) = align {
                    story.format_paras(0..len, |p| p.para.align = Some(a));
                }
                story.rev += 1;
            }
            Ok(Value::Null)
        })
        .map(|_| ())
        .map_err(|e| format!("back_cover.text ({label}): {e}"))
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

/// Draws the inside cover page right after page 1, preferring any custom add-on
/// `front_matter/inside_cover.designcraft` (or `*_inside.designcraft`) template before
/// falling back to the grayscale spread-0 copy.
pub(crate) fn draw_inside_cover_with_addons(
    host: &mut dyn CompileHost,
    metadata: &PublicationMetadata,
    card: Option<&PublicationCard>,
    stage: &StagedProject,
    addons_dir: Option<&Path>,
) -> Result<(), String> {
    let custom_tpl = card
        .and_then(|c| setting_str(c, "inside_template"))
        .and_then(|rel| resolve_template_path_with_stage(rel, addons_dir, Some(stage)))
        .or_else(|| resolve_addon_special_template(&metadata.profile_id, addons_dir, stage, true));
    if let Some(tpl_file) = custom_tpl {
        let mut text_slots = Map::new();
        text_slots.insert("title".into(), json!(metadata.title));
        if let Some(ref en) = metadata.title_en {
            text_slots.insert("title_en".into(), json!(en));
        }
        if let Some(c) = card {
            for k in ["agency", "year", "subtitle", "author"] {
                if let Some(v) = setting_str(c, k) {
                    text_slots.insert(k.into(), json!(v));
                }
            }
        }
        host.run(
            "template.page.apply",
            json!({
                "path": tpl_file.to_string_lossy(),
                "after": 0,
                "slots": { "text": text_slots, "image": {} }
            }),
        )?;
        mark_page_cover_blank(host, 1)?;
        host.run("selection.set", json!({"ids": []}))?;
        return Ok(());
    }
    draw_inside_cover(host, metadata, card, stage)
}

fn resolve_addon_special_template(profile_id: &str, addons_dir: Option<&Path>, stage: &StagedProject, is_inside: bool) -> Option<PathBuf> {
    let (front_list, cover_list) = if let Some(installed) = pubgen_core::addons::find_installed_addon(addons_dir, profile_id) {
        (installed.list_front_matter_templates(), installed.list_cover_templates())
    } else {
        (stage.list_addon_front_matter_templates(), stage.list_addon_cover_templates())
    };
    if is_inside {
        front_list
            .iter()
            .find(|(s, _)| s.to_ascii_lowercase().contains("inside"))
            .or_else(|| cover_list.iter().find(|(s, _)| s.to_ascii_lowercase().contains("inside")))
            .map(|(_, p)| p.clone())
    } else {
        cover_list
            .iter()
            .find(|(s, _)| {
                let l = s.to_ascii_lowercase();
                l == "back" || l == "back_cover" || l.ends_with("_back")
            })
            .map(|(_, p)| p.clone())
    }
}

/// Draws a clean BPS-style back cover (or the BRS add-on template back cover) on a lone spread
/// at the end of the document.
#[allow(dead_code)]
pub(crate) fn draw_back_cover(
    host: &mut dyn CompileHost,
    metadata: &PublicationMetadata,
    cover_card: Option<&PublicationCard>,
    stage: &StagedProject,
    outcome: &mut ExecOutcome,
) -> Result<(), String> {
    draw_back_cover_with_addons(host, metadata, cover_card, stage, outcome, None)
}

pub(crate) fn draw_back_cover_with_addons(
    host: &mut dyn CompileHost,
    metadata: &PublicationMetadata,
    cover_card: Option<&PublicationCard>,
    stage: &StagedProject,
    _outcome: &mut ExecOutcome,
    addons_dir: Option<&Path>,
) -> Result<(), String> {
    let custom_back = cover_card
        .and_then(|c| setting_str(c, "back_template"))
        .and_then(|rel| resolve_template_path_with_stage(rel, addons_dir, Some(stage)))
        .or_else(|| resolve_addon_special_template(&metadata.profile_id, addons_dir, stage, false));
    if let Some(tpl_file) = custom_back {
        let after_idx = host.doc().map(|d| d.doc.page_count().saturating_sub(1)).unwrap_or(0);
        let mut back_text = Map::new();
        back_text.insert("title".into(), json!(metadata.title));
        if let Some(ref en) = metadata.title_en {
            back_text.insert("title_en".into(), json!(en));
        }
        let mut back_images = Map::new();
        if let Some(card) = cover_card {
            for k in ["agency", "office_address", "year", "issn", "isbn", "code", "contact_header", "pic_name"] {
                if let Some(v) = setting_str(card, k) {
                    back_text.insert(k.into(), json!(v));
                }
            }
            for (slot_key, candidates) in [
                ("logo_back", ["image_logo", "office_logo", "logo"].as_slice()),
                ("qr_back", ["qr", "qr_code"].as_slice()),
            ] {
                if let Some(resolved) = candidates.iter().find_map(|k| setting_str(card, k)).and_then(|s| resolve_asset_path(stage, s)) {
                    back_images.insert(slot_key.into(), json!(resolved));
                }
            }
        }
        let back_res = host.run(
            "template.page.apply",
            json!({
                "path": tpl_file.to_string_lossy(),
                "after": after_idx,
                "slots": { "text": back_text, "image": back_images }
            }),
        )?;
        apply_slot_images_and_sanitize_links(host, &back_res, &back_images)?;
        isolate_back_cover_spread(host, &back_res)?;
        let last_page_idx = host.doc().map(|d| d.doc.page_count().saturating_sub(1)).unwrap_or(0);
        mark_page_cover_blank(host, last_page_idx)?;
        host.run("selection.set", json!({"ids": []}))?;
        return Ok(());
    }

    let is_brs = metadata.profile_id == "bps_brs"
        || cover_card.is_some_and(|c| resolve_style(metadata, c).is_ok_and(|s| s == BRS_STYLE));
    if is_brs
        && let Some(card) = cover_card
        && !card.settings.is_empty()
        && let Some(tpl_file) = resolve_template_path_with_addons("assets/templates/covers/brs/brs.designcraft", addons_dir)
    {
        let after_idx = host.doc().map(|d| d.doc.page_count().saturating_sub(1)).unwrap_or(0);
        let mut back_text = Map::new();
        back_text.insert("contact_header".into(), json!("Untuk informasi lebih lanjut silakan hubungi:"));
        if let Some(pic_name) = setting_str(card, "pic_name") {
            back_text.insert("pic_name".into(), json!(pic_name));
        }
        let mut details = Vec::new();
        if let Some(pos) = setting_str(card, "position").or_else(|| setting_str(card, "pic_position")) {
            details.push(pos.to_string());
        }
        if let Some(off) = setting_str(card, "office").or_else(|| setting_str(card, "pic_office")) {
            details.push(off.to_string());
        }
        if let Some(tel) = setting_str(card, "phone").or_else(|| setting_str(card, "pic_phone")) {
            details.push(format!("Telp: {tel}"));
        }
        if let Some(em) = setting_str(card, "email").or_else(|| setting_str(card, "pic_email")) {
            details.push(format!("E-mail: {em}"));
        }
        if !details.is_empty() {
            back_text.insert("contact_details".into(), json!(details.join("\n")));
        }
        back_text.insert("agency_back".into(), json!("BADAN PUSAT STATISTIK"));
        let office_addr = setting_str(card, "office_address").unwrap_or(
            "Jl. dr. Sutomo No. 6-8 Jakarta 10710\nTelp : (021) 3841195, 3842508, 3810291-4, Fax : (021) 3857046\nHomepage : http://www.bps.go.id   E-mail : bpshq@bps.go.id",
        );
        back_text.insert("office_address".into(), json!(office_addr));

        let mut back_images = Map::new();
        for (slot_key, candidates) in [
            ("theme2", ["image_theme2", "theme2"].as_slice()),
            ("pic_photo", ["pic_photo"].as_slice()),
            ("qr_back", ["qr", "qr_code"].as_slice()),
            ("logo_back", ["image_logo", "office_logo", "logo"].as_slice()),
        ] {
            if let Some(path) = candidates.iter().find_map(|k| setting_str(card, k)).and_then(|s| resolve_asset_path(stage, s)) {
                back_images.insert(slot_key.into(), json!(path));
            }
        }
        let back_res = host.run(
            "template.page.apply",
            json!({
                "path": tpl_file.to_string_lossy(),
                "spread_index": 2,
                "after": after_idx,
                "slots": { "text": back_text, "image": back_images }
            }),
        )?;
        apply_slot_images_and_sanitize_links(host, &back_res, &back_images)?;
        isolate_back_cover_spread(host, &back_res)?;
        let last_page_idx = host.doc().map(|d| d.doc.page_count().saturating_sub(1)).unwrap_or(0);
        mark_page_cover_blank(host, last_page_idx)?;
        host.run("selection.set", json!({"ids": []}))?;
        return Ok(());
    }

    let branding = host
        .doc()
        .map(|s| extract_back_cover_branding(&s.doc, metadata, cover_card))
        .unwrap_or(BackCoverBranding {
            agency_text: "BADAN PUSAT STATISTIK".to_string(),
            agency_color: "#00aeef".to_string(),
            agency_font: "BIZ UDPGothic".to_string(),
            code_text: String::new(),
        });

    let before_ids: std::collections::HashSet<designcraft_doc::ItemId> = host
        .doc()
        .map_or_else(std::collections::HashSet::new, |s| s.doc.spreads.iter().flat_map(|sp| sp.items.iter().map(|it| it.id)).collect());

    let (has_spread0, front_has_art) = host
        .doc()
        .and_then(|s| s.doc.spreads.first().map(|sp| (true, sp.items.iter().any(|it| keeps_on_back_cover(it)))))
        .unwrap_or((false, false));

    // In facing-pages documents, reserve a parity page before duplicating when the last page is
    // already on the Left so the back cover never lands on the right half of a body spread.
    let needs_parity = host.doc().is_some_and(|s| {
        s.doc.settings.facing_pages && s.doc.spreads.last().and_then(|sp| sp.pages.last()).is_some_and(|p| p.side == designcraft_doc::PageSide::Left)
    });
    if needs_parity {
        host.run("layout.pages.insert", json!({"count": 1}))?;
        let parity_idx = host.doc().map(|d| d.doc.page_count().saturating_sub(1)).unwrap_or(0);
        mark_page_cover_blank(host, parity_idx)?;
    }

    if has_spread0 && front_has_art {
        host.run("layout.pages.duplicateSpread", json!({"spread": 0, "atEnd": true}))?;
    } else {
        host.run("layout.pages.insert", json!({"count": 1}))?;
    }

    ensure_lone_left_back_cover(host)?;

    let last_page_idx = host.doc().map(|d| d.doc.page_count().saturating_sub(1)).unwrap_or(0);
    mark_page_cover_blank(host, last_page_idx)?;

    let (back_si, page_x, page_w, page_h) = host
        .doc()
        .and_then(|s| {
            let (si, pi) = s.doc.page_loc(last_page_idx)?;
            let pg = s.doc.spreads.get(si)?.pages.get(pi)?;
            Some((si, pg.x, pg.width, pg.height))
        })
        .unwrap_or((0, 0.0, 595.28, 841.89));

    if has_spread0
        && front_has_art
        && let Some(session) = host.session_mut()
    {
        session
            .edit(|doc, _| {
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
                    if let Some(new_aid) = asset_to_grayscale_mode(doc, old_aid, is_ai_bg)
                        && let Some(item) = doc.item_mut(item_id)
                        && let designcraft_doc::Content::Graphic(g) = &mut item.content
                    {
                        g.asset = new_aid;
                    }
                }
                doc.drop_orphan_frames();
                Ok(Value::Null)
            })
            .map_err(|e| format!("back_cover.transform: {e}"))?;
    }

    let logo_x = page_x + 36.0;
    let logo_y = page_h - 108.0;
    let logo_w = 45.0;
    let logo_h = 40.0;
    let logo_path = cover_card
        .and_then(|c| {
            ["image_logo", "office_logo", "logo"]
                .into_iter()
                .find_map(|k| setting_str(c, k))
                .and_then(|s| resolve_asset_path(stage, s))
        })
        .or_else(|| resolve_template_path_with_addons("plan/pubgen/samples/images/bps_logo.png", addons_dir).map(|p| p.to_string_lossy().into_owned()));
    if let Some(ref lp) = logo_path {
        let _placed = place_back_cover_locked_image(host, back_si, [logo_x, logo_y, logo_x + logo_w, logo_y + logo_h], lp, "#slot:back_cover:logo")?;
    }

    let backdrop = BackdropSample::capture(host, last_page_idx);
    let sample_lums = |rect: [f64; 4]| -> Vec<f64> { backdrop.as_ref().map_or_else(Vec::new, |b| b.luminances(rect)) };

    let agency_rect = [logo_x + logo_w + 10.0, logo_y - 2.0, logo_x + logo_w + 270.0, logo_y + logo_h + 2.0];
    let agency_lums = sample_lums(agency_rect);
    place_back_cover_text(
        host,
        back_si,
        agency_rect,
        &branding.agency_text,
        "#slot:back_cover:agency",
        8.5,
        "Bold",
        &branding.agency_font,
        None,
        &branding.agency_color,
        &agency_lums,
    )?;

    let address_text = cover_card
        .and_then(|c| setting_str(c, "office_address"))
        .unwrap_or(
            "Jl. Cakradireja No.36 Karawang 41312\nJawa Barat Telp.: (0267) 402250; Fax.: (0267) 8452148; Email: kabkarawang@bps.go.id; pst3215@bps.go.id",
        );
    let addr_y = logo_y + logo_h + 4.0;
    let addr_rect = [logo_x, addr_y, logo_x + 340.0, addr_y + 36.0];
    let addr_lums = sample_lums(addr_rect);
    place_back_cover_text(
        host,
        back_si,
        addr_rect,
        address_text,
        "#slot:back_cover:address",
        7.5,
        "Regular",
        &branding.agency_font,
        None,
        &branding.agency_color,
        &addr_lums,
    )?;

    let issn_w = 140.0;
    let issn_rect = [page_x + page_w - 36.0 - issn_w, addr_y, page_x + page_w - 36.0, addr_y + 24.0];
    let issn_lums = sample_lums(issn_rect);
    place_back_cover_text(
        host,
        back_si,
        issn_rect,
        &branding.code_text,
        "#slot:back_cover:code",
        7.5,
        "Regular",
        &branding.agency_font,
        Some(designcraft_doc::Align::Right),
        &branding.agency_color,
        &issn_lums,
    )?;

    let tr_w = 85.0;
    let tr_x = page_x + page_w - 36.0 - tr_w;
    let event_theme_path = cover_card
        .and_then(|c| {
            ["event_theme", "themeevent", "backcover"]
                .into_iter()
                .find_map(|k| setting_str(c, k))
                .and_then(|s| resolve_asset_path(stage, s))
        })
        .or_else(|| resolve_template_path_with_addons("plan/pubgen/samples/images/se2026.png", addons_dir).map(|p| p.to_string_lossy().into_owned()));
    if let Some(ref p) = event_theme_path {
        let _placed = place_back_cover_locked_image(host, back_si, [tr_x, 36.0, tr_x + tr_w, 72.0], p, "#slot:back_cover:top_right")?;
    }
    if let Some(p) = resolve_template_path_with_addons("plan/pubgen/samples/images/berakhlak.png", addons_dir) {
        let p_str = p.to_string_lossy();
        let _placed = place_back_cover_locked_image(host, back_si, [tr_x, 78.0, tr_x + tr_w, 112.0], &p_str, "#slot:back_cover:top_right")?;
    }
    if let Some(p) = resolve_template_path_with_addons("plan/pubgen/samples/images/bangga_melayani_bangsa.png", addons_dir) {
        let p_str = p.to_string_lossy();
        let _placed = place_back_cover_locked_image(host, back_si, [tr_x, 118.0, tr_x + tr_w, 154.0], &p_str, "#slot:back_cover:top_right")?;
    }

    let center_logo_w = 300.0;
    let center_logo_h = 110.0;
    let center_x = page_x + (page_w - center_logo_w) / 2.0;
    let center_y = page_h * 0.36;
    if let Some(p) = resolve_template_path_with_addons("plan/pubgen/samples/images/data_cerdas.png", addons_dir) {
        let p_str = p.to_string_lossy();
        let _placed = place_back_cover_locked_image(
            host,
            back_si,
            [center_x, center_y, center_x + center_logo_w, center_y + center_logo_h],
            &p_str,
            "#slot:back_cover:center",
        )?;
    }

    let cam_w = 140.0;
    let cam_h = 100.0;
    let cam_x = page_x + (page_w - cam_w) / 2.0;
    let cam_y = page_h * 0.54;
    let cam_res = host.run(
        "frame.create",
        json!({ "spread": { "kind": "doc", "index": back_si }, "rect": [cam_x, cam_y, cam_x + cam_w, cam_y + cam_h], "content": "graphic", "caret": false }),
    )?;
    if let Some(fid) = cam_res.get("id").and_then(Value::as_u64)
        && let Some(session) = host.session_mut()
    {
        session
            .edit(|doc, _| {
                if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid)) {
                    it.stroke = designcraft_doc::Stroke::none();
                    it.fill = designcraft_doc::Fill::none();
                    it.locked = true;
                    it.label = "#slot:back_cover:camera".to_string();
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("back_cover.camera: {e}"))?;
    }

    if let Some(session) = host.session_mut() {
        session
            .edit(|doc, _| {
                if let Some(sp) = doc.spreads.get_mut(back_si) {
                    let sp = std::sync::Arc::make_mut(sp);
                    for it in &mut sp.items {
                        let it_mut = std::sync::Arc::make_mut(it);
                        it_mut.locked = true;
                    }
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("back_cover.lock_all: {e}"))?;
    }

    host.run("selection.set", json!({"ids": []}))?;
    Ok(())
}
