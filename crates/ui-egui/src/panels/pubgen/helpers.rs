//! Cross-domain document/frame/story helpers shared by the Pubgen engines.

use super::{DesignApp, Value, json};

pub(crate) fn target_page_index(app: &DesignApp) -> usize {
    if let Some(cur) = crate::canvas::current_page(app) {
        return cur;
    }
    if let Some(st) = app.session.active() {
        let sel_id = st.selection.items.first().copied().or_else(|| st.selection.text.and_then(|t| t.frame));
        if let Some(id) = sel_id {
            if let Some(p) = st.doc.page_of_item(id) {
                return p;
            }
            if let Some(loc) = st.doc.find(id)
                && let designcraft_doc::SpreadRef::Doc(si) = loc.spread
            {
                return st.doc.first_page_of_spread(si);
            }
        }
        st.doc.page_count().saturating_sub(1)
    } else {
        0
    }
}

/// Create the paragraph style `name` if the document does not already have it, so `toc.generate`
/// (which requires an existing style) can collect the "TOC Line" paragraphs.
pub(crate) fn ensure_para_style(app: &mut DesignApp, name: &str) {
    let exists = app
        .session
        .execute("style.list", &json!({}))
        .ok()
        .and_then(|v| v.get("paragraph").and_then(Value::as_array).map(|a| a.iter().any(|s| s.as_str() == Some(name))))
        .unwrap_or(false);
    if !exists {
        let _ = app.run("style.paragraph.create", json!({"name": name}));
    }
}

/// Check if a story is overset.
pub(crate) fn story_is_overset(app: &DesignApp, sid: designcraft_doc::StoryId) -> bool {
    if let Some(active) = app.session.active() {
        designcraft_compose::compose_story(&active.doc, sid, &Default::default()).overset_at.is_some()
    } else {
        false
    }
}

/// Split title like "BAB 01 Pemerintahan" into ("BAB 01", "Pemerintahan")
#[cfg(test)]
pub(crate) fn split_chapter_title(title: &str, num_val: &str) -> (String, String) {
    split_chapter_title_locale(title, num_val, false)
}

#[cfg(test)]
pub(crate) fn split_chapter_title_locale(title: &str, num_val: &str, is_en: bool) -> (String, String) {
    let t = title.trim();
    let words: Vec<&str> = t.split_whitespace().collect();
    if words.len() >= 3 && (words[0].eq_ignore_ascii_case("bab") || words[0].eq_ignore_ascii_case("chapter")) {
        let ch_num = words[1].trim_matches(|c: char| c == '.' || c == ':' || c == ';');
        let chapter_line = format!("{} {}", words[0].to_uppercase(), ch_num);
        let title_line = words[2..].join(" ");
        return (chapter_line, title_line);
    }
    if words.len() >= 2 && (words[0].eq_ignore_ascii_case("bab") || words[0].eq_ignore_ascii_case("chapter")) {
        let ch_num = words[1].trim_matches(|c: char| c == '.' || c == ':' || c == ';');
        return (format!("{} {}", words[0].to_uppercase(), ch_num), String::new());
    }

    if !num_val.is_empty() {
        let prefix = if is_en { "CHAPTER" } else { "BAB" };
        let chapter_line = format!("{prefix} {num_val}");
        let clean = t
            .strip_prefix("CHAPTER")
            .or_else(|| t.strip_prefix("chapter"))
            .or_else(|| t.strip_prefix("BAB"))
            .or_else(|| t.strip_prefix("bab"))
            .unwrap_or(t)
            .trim();
        let clean2 = clean.strip_prefix(num_val).unwrap_or(clean).trim();
        let clean3 = clean2.trim_matches(|c: char| c == '.' || c == ':' || c == ';').trim();
        let final_title = if clean3.is_empty() { t.to_string() } else { clean3.to_string() };
        return (chapter_line, final_title);
    }

    (t.to_string(), String::new())
}

/// Create a centered text frame with Arial Bold and optional paragraph style.
#[cfg(test)]
pub(crate) fn frame_with_centered_bold_title(
    app: &mut DesignApp,
    spread_idx: usize,
    rect: [f64; 4],
    text: &str,
    style_opt: Option<&str>,
) -> Option<u64> {
    let res = app.run("frame.create", json!({"spread": spread_idx, "rect": rect, "content": "text", "text": text, "caret": false})).ok()?;
    let fid = res.get("id").and_then(Value::as_u64)?;
    let story = res.get("story").and_then(Value::as_u64)?;
    let end = text.len().max(1) as u64;
    let _ = app.run("text.select", json!({"story": story, "anchor": 0, "focus": end}));
    if let Some(style) = style_opt {
        let _ = app.run("style.paragraph.apply", json!({"name": style}));
    }
    let _ = app.run("text.select", json!({"story": story, "anchor": 0, "focus": end}));
    let _ = app.run("type.char", json!({"fontFamily": "Arial", "fontStyle": "Bold", "size": 11.0}));
    let _ = app.run("selection.set", json!({"ids": [fid]}));
    let _ = app.run("type.alignCenter", json!({}));
    Some(story)
}

/// The bare file name of a catalog `file` value. Both `/` and `\` separate directories here, so a
/// workbook authored on Windows still finds its sidecars when the publication is built on Linux or
/// macOS (a `C:\...\G02.rtf` cell is one opaque component to `Path::file_name` there).
fn catalog_file_name(file_str: &str) -> Option<&str> {
    file_str.rsplit(['/', '\\']).find(|name| !name.is_empty())
}

/// Resolve a catalog `file` value beside the catalog CSV: as written, relative to the CSV's
/// folder, the same name with `extension` appended, or just the file name beside the catalog
/// (so paths copied from another machine still resolve).
pub(crate) fn resolve_catalog_related_file(catalog_path: &str, file_str: &str, extension: &str) -> Option<std::path::PathBuf> {
    let dir = std::path::Path::new(catalog_path).parent().unwrap_or_else(|| std::path::Path::new("."));
    let norm = file_str.replace('\\', "/");
    let mut candidates = vec![
        dir.join(file_str),
        dir.join(&norm),
        std::path::PathBuf::from(file_str),
        std::path::PathBuf::from(&norm),
        dir.join(format!("{file_str}.{extension}")),
        dir.join(format!("{norm}.{extension}")),
        dir.join("rtf").join(file_str),
        dir.join("rtf").join(&norm),
        dir.join("rtf").join(format!("{norm}.{extension}")),
        dir.join("pages").join(file_str),
        dir.join("pages").join(&norm),
        dir.join("pages").join(format!("{norm}.{extension}")),
        dir.join("images").join(file_str),
        dir.join("images").join(&norm),
        dir.join("images").join(format!("{norm}.{extension}")),
        dir.join("assets").join(file_str),
        dir.join("assets").join(&norm),
        dir.join("assets").join(format!("{norm}.{extension}")),
    ];
    if let Some(name) = catalog_file_name(file_str) {
        candidates.push(dir.join(name));
        candidates.push(dir.join("rtf").join(name));
        candidates.push(dir.join("pages").join(name));
        candidates.push(dir.join("images").join(name));
        candidates.push(dir.join("assets").join(name));
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// True when `file_en` names no separate English RTF: empty, or the same file as
/// `file` (case or slash differences, or the same bare name with and without its
/// directory). Such rows translate the Indonesian body with AI instead of reading
/// the Indonesian file back as "English".
pub(crate) fn file_en_same_as_file(file: &str, file_en: &str) -> bool {
    let fen = file_en.trim();
    if fen.is_empty() {
        return true;
    }
    let norm = |s: &str| s.trim().to_ascii_lowercase().replace('\\', "/");
    if norm(file) == norm(fen) {
        return true;
    }
    let name_of = |s: &str| catalog_file_name(s).map(str::to_ascii_lowercase);
    let has_dir = |s: &str| std::path::Path::new(s).parent().is_some_and(|p| !p.as_os_str().is_empty());
    matches!((name_of(file), name_of(fen)), (Some(a), Some(b)) if a == b) && !(has_dir(file) && has_dir(fen))
}

/// Frame label on an English column whose body still holds the copied Indonesian text.
pub(crate) const PUBGEN_EN_UNTRANSLATED_LABEL: &str = "pubgen_en_untranslated";
/// Frame label on an English column whose body holds the AI-translated English.
pub(crate) const PUBGEN_EN_TRANSLATED_LABEL: &str = "pubgen_en_translated";

/// True when the English column still carries the Indonesian source: both sides normalize to the
/// same text (whitespace collapsed, case-folded). Copying the Indonesian body into the English
/// frame is allowed to keep the dual-language layout intact; this is how the copy is then marked
/// as owing a translation.
pub(crate) fn en_body_untranslated(id_body: &str, en_body: &str) -> bool {
    let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let id = norm(id_body);
    !id.is_empty() && id == norm(en_body)
}

/// Mark an English column frame as holding the copied Indonesian body (`PUBGEN_EN_UNTRANSLATED_LABEL`)
/// or the AI-translated English (`PUBGEN_EN_TRANSLATED_LABEL`).
pub(crate) fn set_en_frame_label(app: &mut DesignApp, fid: u64, label: &str) {
    let _ = app.session.edit(|doc, _| {
        if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid)) {
            it.label = label.to_string();
        }
        Ok(serde_json::Value::Null)
    });
}

/// Split chart title like "Grafik 02.01 Panjang Jalan..." into ("Grafik 02.01", "Panjang Jalan...")
#[cfg(test)]
pub(crate) fn split_chart_title(title: &str, num_val: &str, type_val: &str) -> (String, String) {
    let t = title.trim();
    let words: Vec<&str> = t.split_whitespace().collect();
    let eff_type = if type_val.trim().is_empty() { "Grafik" } else { type_val.trim() };

    if words.len() >= 3 && is_chart_type(words[0]) {
        let ch_num = words[1].trim_matches(|c: char| c == ':' || c == ';');
        let line1 = format!("{} {}", words[0], ch_num);
        let line2 = words[2..].join(" ");
        return (line1, line2);
    }

    if words.len() >= 2 && is_chart_type(words[0]) {
        let ch_num = words[1].trim_matches(|c: char| c == ':' || c == ';');
        return (format!("{} {}", words[0], ch_num), String::new());
    }

    if words.len() >= 2 && words[0].contains('.') && words[0].chars().any(|c| c.is_ascii_digit()) {
        let ch_num = words[0].trim_matches(|c: char| c == ':' || c == ';');
        let line1 = format!("{eff_type} {ch_num}");
        let line2 = words[1..].join(" ");
        return (line1, line2);
    }

    if !num_val.is_empty() {
        let line1 = format!("{eff_type} {num_val}");
        let clean = words
            .iter()
            .copied()
            .filter(|w| !is_chart_type(w) && !w.trim_matches(|c: char| c == ':' || c == ';' || c == '.').eq_ignore_ascii_case(num_val))
            .collect::<Vec<_>>()
            .join(" ");
        let final_title = if clean.is_empty() { t.to_string() } else { clean };
        return (line1, final_title);
    }

    (t.to_string(), String::new())
}

pub(crate) fn is_ulasan_type(type_val: &str) -> bool {
    let s = type_val.trim();
    if s.is_empty() {
        return false;
    }
    let lower = s.to_lowercase();
    if lower == "ulasan" || lower == "review" || lower == "editorial" {
        return true;
    }
    if (lower.starts_with('r') || lower.starts_with('b') || lower.starts_with('u')) && lower[1..].chars().all(|c| c.is_ascii_digit() || c == '_') {
        return true;
    }
    false
}

#[cfg(test)]
pub(crate) fn is_chart_type(type_val: &str) -> bool {
    ["grafik", "graph", "chart", "bagan", "diagram", "peta", "map", "gambar"].iter().any(|k| type_val.eq_ignore_ascii_case(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_file_name_accepts_windows_and_posix_paths() {
        assert_eq!(catalog_file_name(r"C:\Users\bp\G02.rtf"), Some("G02.rtf"));
        assert_eq!(catalog_file_name("C:/Users/bp/G02.rtf"), Some("G02.rtf"));
        assert_eq!(catalog_file_name("U1.rtf"), Some("U1.rtf"));
        assert_eq!(catalog_file_name("rtf/"), Some("rtf"));
        assert_eq!(catalog_file_name(""), None);
    }

    /// A workbook authored on Windows stores `C:\...\G02.rtf` in its catalog, but the test (and CI)
    /// place the sidecars beside the copied workbook: the bare-name fallback must find them on every
    /// platform.
    #[test]
    fn windows_workbook_paths_resolve_beside_the_catalog() {
        let dir = std::env::temp_dir().join(format!("dc-pubgen-sidecar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("G02.rtf"), b"stub").unwrap();
        let catalog = dir.join("catalog.csv").to_string_lossy().to_string();
        let resolved = resolve_catalog_related_file(&catalog, r"C:\Users\bp\G02.rtf", "rtf");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(resolved, Some(dir.join("G02.rtf")));
    }

    #[test]
    fn file_en_comparison_handles_windows_paths() {
        assert!(file_en_same_as_file(r"C:\bp\U1.rtf", "U1.rtf"));
        assert!(!file_en_same_as_file("id/U1.rtf", "en/U1.rtf"));
    }
}
