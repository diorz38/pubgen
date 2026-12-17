//! Shared helpers for moving cover fields between a `PublicationCard`, its `settings` map and
//! the `PubgenState` cover editor, so the three sync sites share one definition of the rules.

use std::collections::BTreeMap;

/// The card's typed field when it is set, else the legacy `settings[key]` entry, else empty.
#[cfg(test)]
pub(super) fn field_or_setting(primary: &str, settings: &BTreeMap<String, String>, key: &str) -> String {
    if !primary.trim().is_empty() { primary.to_string() } else { settings.get(key).cloned().unwrap_or_default() }
}

/// Copies `primary` into `target` when set, else the `settings[key]` entry when present.
/// `target` is left untouched when neither exists.
pub(super) fn adopt_field(target: &mut String, primary: &str, settings: &BTreeMap<String, String>, key: &str) {
    if !primary.trim().is_empty() {
        *target = primary.to_string();
    } else if let Some(v) = settings.get(key) {
        *target = v.clone();
    }
}

/// Resolves a cover template path, stem, display name, or numeric index string to its style index.
pub(super) fn resolve_cover_style_idx(spec: &str) -> Option<usize> {
    pubgen_compile::cover::cover_style_index(spec).or_else(|| crate::dock::pubgen::excel::cover_style_index(spec))
}

/// Canonical cover template filename (e.g. `005_corporate_headline.designcraft`) for `style_idx`.
pub(super) fn canonical_cover_template_for_style(style_idx: usize) -> Option<&'static str> {
    let rel = pubgen_compile::cover::CANONICAL_TEMPLATES.get(style_idx)?;
    Some(std::path::Path::new(rel).file_name().and_then(|s| s.to_str()).unwrap_or(rel))
}

/// Writes `value` to the card's typed field and mirrors it into every given settings key.
pub(super) fn put_field(field: &mut String, settings: &mut BTreeMap<String, String>, keys: &[&str], value: &str) {
    *field = value.to_string();
    for key in keys {
        settings.insert((*key).to_string(), value.to_string());
    }
}

/// Copies cover design options edited in `pubgen_st` back onto `card` and its `settings` map
/// so generating or saving the workspace uses the updated style, colors, map, and back-cover flags.
pub(super) fn sync_pubgen_cover_design_to_card(
    pubgen_st: &crate::dock::pubgen::state::PubgenState,
    card: &mut super::PublicationCard,
) {
    card.cover_style_idx = pubgen_st.cover_style;
    let template_name = canonical_cover_template_for_style(pubgen_st.cover_style)
        .map(str::to_string)
        .or_else(|| crate::dock::pubgen::ai_cover::style_name(pubgen_st.cover_style))
        .unwrap_or_else(|| pubgen_st.cover_style.to_string());
    card.cover_template = template_name.clone();
    card.settings.insert("cover_style".into(), pubgen_st.cover_style.to_string());
    card.settings.insert("template".into(), template_name.clone());
    card.settings.insert("style".into(), template_name);

    let theme_labels = crate::dock::pubgen::covers::all_cover_theme_labels();
    if let Some(label) = theme_labels.get(pubgen_st.cover_theme_preset) {
        card.cover_theme_preset = label.clone();
        card.settings.insert("theme".into(), label.clone());
    }
    if !pubgen_st.cover_color_primary.trim().is_empty() {
        let v = pubgen_st.cover_color_primary.trim().to_string();
        card.settings.insert("cover_color_primary".into(), v.clone());
        card.settings.insert("primary".into(), v);
    }
    if !pubgen_st.cover_color_accent.trim().is_empty() {
        let v = pubgen_st.cover_color_accent.trim().to_string();
        card.settings.insert("cover_color_accent".into(), v.clone());
        card.settings.insert("accent".into(), v);
    }
    if !pubgen_st.cover_color_dark.trim().is_empty() {
        let v = pubgen_st.cover_color_dark.trim().to_string();
        card.settings.insert("cover_color_dark".into(), v.clone());
        card.settings.insert("dark".into(), v);
    }

    card.cover_add_map = pubgen_st.cover_add_map;
    card.settings.insert("add_map".into(), card.cover_add_map.to_string());
    card.cover_map_style = pubgen_st.cover_map_style.min(u8::MAX as usize) as u8;
    card.cover_map_stock_idx = pubgen_st.cover_map_stock_idx;
    card.cover_map_custom_path = pubgen_st.cover_map_custom_path.clone();
    card.settings.insert("cover_map_style".into(), card.cover_map_style.to_string());
    card.settings.insert("cover_map_stock_idx".into(), card.cover_map_stock_idx.to_string());
    if card.cover_map_custom_path.is_empty() {
        card.settings.remove("cover_map_custom_path");
    } else {
        card.settings.insert("cover_map_custom_path".into(), card.cover_map_custom_path.clone());
    }

    card.cover_inside_back = pubgen_st.cover_include_inside_back;
    card.settings.insert("inside_back".into(), card.cover_inside_back.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_field_wins_over_settings() {
        let mut s = BTreeMap::new();
        s.insert("year".to_string(), "2020".to_string());
        assert_eq!(field_or_setting("2026", &s, "year"), "2026");
        assert_eq!(field_or_setting("  ", &s, "year"), "2020");
        assert_eq!(field_or_setting("", &s, "missing"), "");
    }

    #[test]
    fn adopt_leaves_target_when_nothing_to_adopt() {
        let s = BTreeMap::new();
        let mut t = "keep".to_string();
        adopt_field(&mut t, "", &s, "k");
        assert_eq!(t, "keep");
        adopt_field(&mut t, "new", &s, "k");
        assert_eq!(t, "new");
    }

    #[test]
    fn put_field_mirrors_to_all_keys() {
        let mut s = BTreeMap::new();
        let mut f = String::new();
        put_field(&mut f, &mut s, &["pub_office", "agency"], "BPS");
        assert_eq!(f, "BPS");
        assert_eq!(s.get("agency").map(String::as_str), Some("BPS"));
        assert_eq!(s.get("pub_office").map(String::as_str), Some("BPS"));
    }
}
