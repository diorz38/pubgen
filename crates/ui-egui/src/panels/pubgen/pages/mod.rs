//! Page utilities and A02 placeholder substitution.

use super::{DesignApp, PubgenState};

#[cfg(test)]
pub(crate) mod tests;

/// Format Subtitle for a table page header in uppercase, returning (formatted_text, slash_char_offset_opt).
#[cfg(test)]
pub fn format_table_page_subtitle(id_raw: &str, en_raw_opt: Option<&str>) -> Option<(String, Option<usize>)> {
    let id_trimmed = id_raw.trim();
    if id_trimmed.is_empty() {
        return None;
    }

    let (id_candidate, en_candidate) = if en_raw_opt.is_none() || en_raw_opt.unwrap_or("").trim().is_empty() {
        if let Some((left, right)) = id_trimmed.split_once('/') { (left.trim(), Some(right.trim())) } else { (id_trimmed, None) }
    } else {
        (id_trimmed, en_raw_opt)
    };

    let id_after_kw = super::toc::strip_section_keywords(id_candidate);

    let (num, id_text) = if let Some((first, rest)) = id_after_kw.split_once(char::is_whitespace) {
        let first_clean = first.trim_end_matches(['.', ':', ',']);
        if first_clean.chars().all(|c| c.is_ascii_digit() || c == '.') && first_clean.chars().any(|c| c.is_ascii_digit()) {
            (super::toc::normalize_toc_number(first_clean), rest.trim())
        } else {
            (String::new(), id_after_kw)
        }
    } else {
        let first_clean = id_after_kw.trim_end_matches(['.', ':', ',']);
        if first_clean.chars().all(|c| c.is_ascii_digit() || c == '.') && first_clean.chars().any(|c| c.is_ascii_digit()) {
            (super::toc::normalize_toc_number(first_clean), "")
        } else {
            (String::new(), id_after_kw)
        }
    };

    let en_text = if let Some(en_raw) = en_candidate {
        let en_trimmed = en_raw.trim();
        if en_trimmed.is_empty() {
            String::new()
        } else {
            let en_after_kw = super::toc::strip_section_keywords(en_trimmed);
            if let Some((first, rest)) = en_after_kw.split_once(char::is_whitespace) {
                let first_clean = first.trim_end_matches(['.', ':', ',']);
                if first_clean.chars().all(|c| c.is_ascii_digit() || c == '.') && first_clean.chars().any(|c| c.is_ascii_digit()) {
                    rest.trim().to_string()
                } else {
                    en_after_kw.to_string()
                }
            } else {
                let first_clean = en_after_kw.trim_end_matches(['.', ':', ',']);
                if first_clean.chars().all(|c| c.is_ascii_digit() || c == '.') && first_clean.chars().any(|c| c.is_ascii_digit()) {
                    String::new()
                } else {
                    en_after_kw.to_string()
                }
            }
        }
    } else {
        String::new()
    };

    let id_upper = id_text.trim().to_uppercase();
    let en_upper = en_text.trim().to_uppercase();

    let part1 = if !num.is_empty() { if !id_upper.is_empty() { format!("{num} {id_upper}") } else { num } } else { id_upper };

    if part1.is_empty() && en_upper.is_empty() {
        return None;
    }

    if !en_upper.is_empty() {
        let slash_idx = part1.chars().count();
        let full_text = format!("{part1}/{en_upper}");
        Some((full_text, Some(slash_idx)))
    } else {
        Some((part1, None))
    }
}

/// Compute `(last_roman_lowercase, last_arabic)` page numbers across the document's sections,
/// excluding the back cover page if present.
pub(super) fn compute_last_roman_and_arabic_pages(doc: &designcraft_doc::Document) -> (Option<String>, Option<String>) {
    let count = doc.page_count();
    if count == 0 {
        return (None, None);
    }
    let back_cover = crate::dock::pubgen::covers::find_back_cover_page(doc);
    let nums = doc.page_numbers(count);
    let mut last_roman = None;
    let mut last_arabic = None;

    for (abs, &num) in nums.iter().enumerate() {
        if back_cover == Some(abs) {
            continue;
        }
        let style = doc.section_of(abs).map_or(designcraft_doc::NumberStyle::Arabic, |s| s.style);
        match style {
            designcraft_doc::NumberStyle::LowerRoman | designcraft_doc::NumberStyle::UpperRoman => {
                last_roman = Some(designcraft_doc::NumberStyle::LowerRoman.format(num));
            }
            designcraft_doc::NumberStyle::Arabic => {
                last_arabic = Some(designcraft_doc::NumberStyle::Arabic.format(num));
            }
            _ => {}
        }
    }
    (last_roman, last_arabic)
}

/// Replace ASCII bracket placeholders (case-insensitive) in a `Story` while preserving run formatting.
fn substitute_placeholders_in_story(story: &mut designcraft_doc::Story, replacements: &[(&str, &str)]) {
    for &(needle_lower, value) in replacements {
        if value.is_empty() {
            continue;
        }
        loop {
            let lower = story.text.to_ascii_lowercase();
            let Some(pos) = lower.find(needle_lower) else {
                break;
            };
            story.replace(pos..pos + needle_lower.len(), value);
        }
    }
}

/// Substitute `A02.rtf` metadata placeholders (`[no_catalogue]`, `[ISSN]`, `[volume]`,
/// `[last_roman]`, `[last_page]`) across all stories in the active document.
pub(crate) fn substitute_a02_placeholders(app: &mut DesignApp, st: &PubgenState) {
    let _ = app.session.edit(|doc, _| {
        let (last_roman, last_arabic) = compute_last_roman_and_arabic_pages(doc);
        let cat = st.cover_catalogue.trim();
        let issn = st.cover_code_num.trim();
        let vol = st.cover_volume.trim();
        let roman_str = last_roman.as_deref().unwrap_or("");
        let arabic_str = last_arabic.as_deref().unwrap_or("");

        let replacements = [
            ("[no_catalogue]", cat),
            ("[issn]", issn),
            ("[volume]", vol),
            ("[last_roman]", roman_str),
            ("[last roman page number]", roman_str),
            ("[last_arabic]", arabic_str),
            ("[last arabic page number]", arabic_str),
            ("[last_page]", arabic_str),
            ("[last page number]", arabic_str),
        ];

        let story_ids: Vec<_> = doc.stories.keys().copied().collect();
        for sid in story_ids {
            if let Some(story) = doc.story_mut(sid) {
                substitute_placeholders_in_story(story, &replacements);
            }
        }
        Ok(serde_json::Value::Null)
    });
}
