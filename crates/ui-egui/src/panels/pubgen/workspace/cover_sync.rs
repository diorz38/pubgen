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

/// Writes `value` to the card's typed field and mirrors it into every given settings key.
pub(super) fn put_field(field: &mut String, settings: &mut BTreeMap<String, String>, keys: &[&str], value: &str) {
    *field = value.to_string();
    for key in keys {
        settings.insert((*key).to_string(), value.to_string());
    }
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
