//! Publication cover generation: themes, front/inside/back covers, BRS covers, map overlay, and AI cover integration.

mod brs_and_ai;
mod render;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use brs_and_ai::{CoverTextStyle, add_cover_text_frame, ai_cover_aspect, ai_cover_output_dir, ai_cover_output_path, apply_ai_cover_front};
pub use brs_and_ai::{
    apply_ai_cover_batch_item, apply_ai_cover_result, execute_generate_brs_back_cover, execute_generate_brs_front_and_point, format_indonesian_date,
    format_indonesian_month_year, trigger_generate_cover, trigger_generate_cover_batch_confirmed,
};
#[cfg(test)]
pub(crate) use brs_and_ai::{apply_cover_map_overlay, execute_generate_brs_cover, execute_generate_cover, get_cover_page_dimensions};
#[cfg(test)]
pub(crate) use render::is_cover_page;
pub use render::{
    ensure_back_cover_at_end, execute_generate_back_cover, execute_generate_front_cover, execute_generate_inside_cover, find_back_cover_page,
};
pub(crate) use render::{find_existing_covers, replace_existing_covers};

use super::{DesignApp, PubgenState, Value, json};
#[cfg(test)]
use super::{ai_cover, ai_cover_job};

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

/// Built-in cover theme labels followed by any themes contributed by installed add-ons.
pub(crate) fn all_cover_theme_labels() -> Vec<String> {
    let mut labels: Vec<String> = COVER_THEMES.iter().map(|s| (*s).to_string()).collect();
    for theme in super::addons::addon_themes() {
        labels.push(theme.name);
    }
    labels
}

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
        idx if idx >= COVER_THEMES.len() => {
            if let Some(theme) = super::addons::addon_themes().get(idx - COVER_THEMES.len()) {
                st.cover_color_primary = theme.primary.clone();
                st.cover_color_accent = theme.accent.clone();
                st.cover_color_dark = theme.dark.clone();
            }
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
pub(super) fn sample_images_dir() -> Option<std::path::PathBuf> {
    let rel = std::path::Path::new("plan").join("pubgen").join("samples").join("images");
    if rel.is_dir() {
        return Some(rel);
    }
    let from_manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join(&rel);
    if from_manifest.is_dir() { Some(from_manifest) } else { None }
}

/// Resolve a cover image path: as given, relative to the repo/exe, or in the Pubgen sample images.
pub(super) fn resolve_cover_image(path: &str) -> String {
    if std::path::Path::new(path).is_file() {
        return path.to_string();
    }
    if let Some(found) = render::resolve_template_path(path) {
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
pub(super) fn resolve_custom_cover_image(raw: &str) -> Option<String> {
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
pub(super) fn resolve_cover_theme_images(skyline_input: &str, landscape_input: &str) -> (String, String) {
    let custom_hero = resolve_custom_cover_image(skyline_input);
    let custom_land = resolve_custom_cover_image(landscape_input);

    match (custom_hero, custom_land) {
        (Some(h), Some(l)) => (h, l),
        (Some(h), None) => (h.clone(), h),
        (None, Some(l)) => (l.clone(), l),
        (None, None) => {
            let hero_fallback = render::resolve_template_path("assets/templates/image_theme/image.jpg")
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| resolve_cover_image("outputs/city_skyline.jpg"));
            let land_fallback = [
                "assets/templates/image_theme/image_lanscape.jpg",
                "assets/templates/image_theme/images_lanscape.jpg",
                "assets/templates/image_theme/image_landscape.jpg",
                "assets/templates/image_theme/image.jpg",
            ]
            .into_iter()
            .find_map(render::resolve_template_path)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| resolve_cover_image("outputs/city_landscape.jpg"));
            (hero_fallback, land_fallback)
        }
    }
}
