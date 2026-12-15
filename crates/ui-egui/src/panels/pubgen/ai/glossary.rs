//! BPS official terminology glossary, cell pairing, RTF export, and quota helpers.

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::Value;

use super::super::{PubgenState, detect_delimiter, parse_csv_content_with_delim, resolve_catalog_related_file};
use super::provider_label;
use designcraft_translate as translate;

// ---------------------------------------------------------------------------

/// Official BPS terminology: the bundled `assets/pubgen/bps_glossary.json` or the user's
/// override (`Prefs.pubgen_glossary_path`). Keys are lowercased at load so the whole-cell
/// One vocabulary entry: the Indonesian term, what the AI last translated it to, and the
/// official English the publication must use. Only `official` is ever applied
/// deterministically or put into the prompt; `ai` is review evidence, so curating a term
/// never loses what the model wrote.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct GlossaryTerm {
    /// The Indonesian term, in its first-seen casing; matched case-insensitively.
    pub id: String,
    /// The AI's draft translation, when one has been seen. Empty until a translation runs.
    #[serde(default)]
    pub ai: String,
    /// The official English. Empty means collected, awaiting curation — such terms are
    /// never applied and never enter the prompt, so a draft cannot entrench itself.
    #[serde(default)]
    pub official: String,
    /// How often the collector saw the term; the editor sorts by it.
    #[serde(default)]
    pub count: usize,
    /// Keep this term as it is: "don't translate" for names and local terms. It is masked out of
    /// the request (the model never sees it), a whole cell resolves to the term itself, and the
    /// prompt lists it under "never translate".
    #[serde(default)]
    pub keep: bool,
}

impl GlossaryTerm {
    pub(super) fn new(id: &str) -> Self {
        Self { id: id.trim().to_string(), ai: String::new(), official: String::new(), count: 0, keep: false }
    }

    /// Case-insensitive term identity: the trimmed, lowercased comparison every caller
    /// (grid edits, collector, corrections) shares.
    pub(crate) fn matches(&self, id: &str) -> bool {
        self.id.trim().to_lowercase() == id.trim().to_lowercase()
    }
}

/// The official-terminology memory: the collected BPS vocabulary and its curated English.
/// Loads from the user's file when set, else the bundled asset, else empty; a legacy
/// `{"exact_mappings": …}` file still loads — its pairs seed the `official` column.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct BpsGlossary {
    /// Bundled seed first, then collected terms in collection order.
    #[serde(default)]
    pub terms: Vec<GlossaryTerm>,
}

const BPS_GLOSSARY_FILE: &str = "bps_glossary.json";

impl BpsGlossary {
    /// The configured glossary: the user's file when it loads, else the bundled asset,
    /// else an empty map (translation still runs; only the deterministic aliases go away).
    pub fn load(user_path: &str) -> Self {
        let user_path = user_path.trim();
        if !user_path.is_empty() {
            if let Some(g) = Self::from_file(std::path::Path::new(user_path)) {
                return g;
            }
            eprintln!("pubgen ai: glossary {user_path} cannot be read — falling back to the bundled terms");
        }
        for path in super::super::addons::addon_glossary_paths() {
            if let Some(g) = Self::from_file(&path) {
                return g;
            }
        }
        for path in Self::bundled_candidates() {
            if let Some(g) = Self::from_file(&path) {
                return g;
            }
        }
        eprintln!("pubgen ai: bundled {BPS_GLOSSARY_FILE} not found — deterministic terminology is off");
        Self::default()
    }

    /// `<cwd>/assets/pubgen` then `<repo>/assets/pubgen`: tests run with the crate dir as
    /// the working directory, the app from the repo root.
    fn bundled_candidates() -> Vec<PathBuf> {
        let addon_rel = std::path::Path::new("assets").join("addons").join("bps_dda").join("glossary.json");
        let rel = std::path::Path::new("assets").join("pubgen").join(BPS_GLOSSARY_FILE);
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let mut candidates = vec![addon_rel.clone(), root.join(&addon_rel), rel.clone(), root.join(&rel)];
        if let Ok(exe) = std::env::current_exe()
            && let Some(exe_dir) = exe.parent()
        {
            candidates.push(exe_dir.join(&addon_rel));
            candidates.push(exe_dir.join(&rel));
        }
        candidates
    }

    /// Reads the three-column shape (`{"terms": …}`) or the legacy bundled shape
    /// (`{"exact_mappings": …}`, whose pairs become `official` English).
    fn from_file(path: &std::path::Path) -> Option<Self> {
        let text = std::fs::read_to_string(path).ok()?;
        let v: Value = serde_json::from_str(&text).ok()?;
        if let Some(list) = v.get("terms").and_then(Value::as_array) {
            let mut terms: Vec<GlossaryTerm> = Vec::with_capacity(list.len());
            for t in list {
                let id = t.get("id").and_then(Value::as_str).unwrap_or("").trim().to_string();
                if id.is_empty() {
                    continue;
                }
                let s = |k: &str| t.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
                terms.push(GlossaryTerm {
                    id,
                    ai: s("ai"),
                    official: s("official"),
                    count: t.get("count").and_then(Value::as_u64).unwrap_or(0) as usize,
                    keep: t.get("keep").and_then(Value::as_bool).unwrap_or(false),
                });
            }
            return Some(Self { terms });
        }
        let mut terms: Vec<GlossaryTerm> = Vec::new();
        if let Some(map) = v.get("exact_mappings").and_then(Value::as_object) {
            for (id, en) in map {
                let official = en.as_str().unwrap_or("").trim().to_string();
                if !official.is_empty() {
                    terms.push(GlossaryTerm { official, ..GlossaryTerm::new(id) });
                }
            }
        }
        terms.sort_by_key(|a| a.id.to_lowercase());
        Some(Self { terms })
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    fn find_mut(&mut self, id: &str) -> Option<&mut GlossaryTerm> {
        self.terms.iter_mut().find(|t| t.matches(id))
    }

    /// The official English for a whole cell, case-insensitively; `None` while the term
    /// has no official English yet (a collected or AI-draft-only term is never applied).
    /// A "don't translate" term resolves to the term itself.
    pub fn lookup(&self, cell: &str) -> Option<&str> {
        self.terms
            .iter()
            .find(|t| t.matches(cell))
            .and_then(|t| if t.keep { Some(t.id.as_str()) } else { (!t.official.is_empty()).then_some(t.official.as_str()) })
    }

    /// Sorted `(term, official)` pairs: a stable system-prompt addition. AI drafts and
    /// untranslated collected terms stay out — the prompt carries official terms only.
    /// A "don't translate" term is its own English, so the pair is an identity.
    pub fn prompt_pairs(&self) -> Vec<(String, String)> {
        let mut pairs: Vec<(String, String)> = self
            .terms
            .iter()
            .filter_map(|t| {
                if t.keep { Some((t.id.clone(), t.id.clone())) } else { (!t.official.is_empty()).then(|| (t.id.clone(), t.official.clone())) }
            })
            .collect();
        pairs.sort();
        pairs
    }

    /// Collect a term with a blank English: new terms append, seen ones only count up.
    /// Returns true when the term is new to the vocabulary.
    pub fn collect(&mut self, id: &str) -> bool {
        let id = id.trim();
        if id.is_empty() {
            return false;
        }
        if let Some(t) = self.find_mut(id) {
            t.count += 1;
            return false;
        }
        self.terms.push(GlossaryTerm::new(id));
        true
    }

    /// Record the AI's draft translation of a term; unknown terms are ignored (only the
    /// collector adds vocabulary). Returns true when the draft changed.
    pub fn set_ai(&mut self, id: &str, ai: &str) -> bool {
        let ai = ai.trim();
        if ai.is_empty() {
            return false;
        }
        match self.find_mut(id) {
            Some(t) if t.ai != ai => {
                t.ai = ai.to_string();
                true
            }
            Some(_) => false,
            None => false,
        }
    }

    /// Set the official English, creating the term when unseen. Returns true when the
    /// official text changed.
    pub fn set_official(&mut self, id: &str, official: &str) -> bool {
        let official = official.trim();
        if official.is_empty() {
            return false;
        }
        match self.find_mut(id) {
            Some(t) => {
                if t.official != official {
                    t.official = official.to_string();
                    true
                } else {
                    false
                }
            }
            None => {
                let mut t = GlossaryTerm::new(id);
                t.official = official.to_string();
                self.terms.push(t);
                true
            }
        }
    }

    /// Mark a term "don't translate" (or clear the mark), creating it when unseen. Returns true
    /// when the mark changed.
    pub fn set_keep(&mut self, id: &str, keep: bool) -> bool {
        match self.find_mut(id) {
            Some(t) => std::mem::replace(&mut t.keep, keep) != keep,
            None if keep => {
                let mut t = GlossaryTerm::new(id);
                t.keep = true;
                self.terms.push(t);
                true
            }
            None => false,
        }
    }

    /// The terms marked "don't translate", in editor order: what the run must not send.
    pub fn kept_terms(&self) -> Vec<String> {
        self.terms.iter().filter(|t| t.keep && !t.id.trim().is_empty()).map(|t| t.id.trim().to_string()).collect()
    }

    /// Remove a term (case-insensitive); true when it existed.
    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.terms.len();
        self.terms.retain(|t| !t.matches(id));
        self.terms.len() != before
    }

    /// Seed from `(Indonesian, official)` pairs — tests and the bundled reset path.
    pub fn from_pairs(pairs: &[(String, String)]) -> Self {
        let mut g = Self::default();
        for (id, official) in pairs {
            g.set_official(id, official);
        }
        g
    }

    /// Write the glossary JSON the loader reads back (`prefs.pubgen_glossary_path`).
    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| format!("glossary JSON: {e}"))?;
        std::fs::write(path, json).map_err(|e| format!("{}: {e}", path.display()))
    }
}

// ---------------------------------------------------------------------------
// Cell rules and table pairing
// ---------------------------------------------------------------------------

/// Cells never sent to the model (a guard, not a prompt instruction — MT invents digits):
/// numeric/decimal/thousands, currency and %, dates and bare years, one short token,
/// the summary-word aliases (mapped deterministically instead), and empty cells.
pub fn translatable_cell(cell: &str, glossary: &BpsGlossary) -> bool {
    let t = cell.trim();
    if t.is_empty() {
        return false;
    }
    if t.chars().count() <= 2 && !t.contains(' ') {
        return false;
    }
    if alias_en(t, glossary).is_some() {
        return false;
    }
    let Some(first) = t.chars().next() else { return false };
    if first.is_ascii_digit() || matches!(first, '-' | '+' | '(' | '%' | 'R') && t.chars().any(|c| c.is_ascii_digit()) {
        return false;
    }
    if t.ends_with('%') {
        return false;
    }
    true
}

/// Deterministic summary-word aliases: English directly, no MT. Backed by the BPS
/// glossary; extend the list by adding entries to the JSON.
pub fn alias_en<'a>(cell: &str, glossary: &'a BpsGlossary) -> Option<&'a str> {
    glossary.lookup(cell)
}

/// Terms from a two-column glossary sheet (`Indonesian,English`, or tab-separated — the
/// delimiter is detected). A first row naming the columns is skipped, as are rows missing
/// either half. The sheet's casing is kept: the editor shows terms as written.
pub fn terms_from_csv(content: &str) -> Vec<(String, String)> {
    let matrix = parse_csv_content_with_delim(content, detect_delimiter(content));
    let mut out: Vec<(String, String)> = Vec::new();
    for (i, row) in matrix.iter().enumerate() {
        let id = row.first().map(|c| c.trim()).unwrap_or("");
        let en = row.get(1).map(|c| c.trim()).unwrap_or("");
        if id.is_empty() || en.is_empty() {
            continue;
        }
        if i == 0 && looks_like_glossary_header(id, en) {
            continue;
        }
        out.push((id.to_string(), en.to_string()));
    }
    out
}

/// A first row like `Indonesian,English` (or `Istilah,Terjemahan`), not a term.
fn looks_like_glossary_header(id: &str, en: &str) -> bool {
    let label = |s: &str| {
        matches!(
            s.trim().to_lowercase().as_str(),
            "indonesian" | "indonesia" | "id" | "istilah" | "kata" | "english" | "inggris" | "en" | "terjemahan" | "translation"
        )
    };
    label(id) && label(en)
}

/// Merge imported sheet rows into the editor's list: the same Indonesian term (ignoring
/// case and surrounding spaces) takes the imported English as its official, new terms are
/// appended. Returns `(added, updated)`.
pub fn merge_terms(target: &mut Vec<GlossaryTerm>, imported: Vec<(String, String)>) -> (usize, usize) {
    let mut added = 0;
    let mut updated = 0;
    for (id, en) in imported {
        match target.iter_mut().find(|t| t.matches(&id)) {
            Some(slot) => {
                if slot.official != en {
                    updated += 1;
                }
                slot.official = en;
            }
            None => {
                let mut t = GlossaryTerm::new(&id);
                t.official = en;
                target.push(t);
                added += 1;
            }
        }
    }
    (added, updated)
}

/// Why the dialog's rows cannot be saved: content without an Indonesian term, or nothing
/// to write at all. A term with no English yet is valid — it is a collected word awaiting
/// translation or curation.
pub fn glossary_save_error(terms: &[GlossaryTerm]) -> Option<String> {
    for (idx, t) in terms.iter().enumerate() {
        let (id, ai, official) = (t.id.trim(), t.ai.trim(), t.official.trim());
        if id.is_empty() && ai.is_empty() && official.is_empty() {
            continue; // a spare row the user has not filled in yet
        }
        if id.is_empty() {
            return Some(format!("Row {}: add the Indonesian term, or remove the row.", idx + 1));
        }
    }
    (!terms.iter().any(|t| !t.id.trim().is_empty())).then(|| "The glossary is empty — add at least one term before saving.".to_string())
}

/// True when the English says exactly what the Indonesian says once case, spacing and surrounding
/// punctuation are set aside. Such a cell (or title) keeps one line: pairing it would print the
/// same words twice, in two languages that are not two languages.
pub fn same_words(id: &str, en: &str) -> bool {
    fn norm(s: &str) -> String {
        let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
        s.trim_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ',' | ';' | ':' | '-' | '–' | '—')).to_lowercase()
    }
    let a = norm(id);
    !a.is_empty() && a == norm(en)
}

fn pair_single_cell(cell: &str, translations: &HashMap<String, String>, glossary: &BpsGlossary) -> String {
    let t = cell.trim();
    if t.is_empty() || t.contains('\u{2028}') || t.contains('\n') || t.contains(" / ") {
        return cell.to_string();
    }
    if let Some(en) = alias_en(t, glossary) {
        if same_words(t, en) {
            return cell.to_string();
        }
        return format!("{t}\u{2028}{en}");
    }
    if !translatable_cell(t, glossary) {
        return cell.to_string();
    }
    match translations.get(t).map(String::as_str).filter(|s| !s.is_empty()) {
        Some(en) if !same_words(t, en) => format!("{t}\u{2028}{en}"),
        _ => cell.to_string(),
    }
}

/// One table, two lines per cell: `id\u{2028}en` for translatable cells with a
/// translation; every skipped cell stays single-line. Same rows × cols by construction.
/// Merged header cells in row 0 (`Group--Child`) have each level paired independently so
/// `tables.rs` can still split on `--` and merge ancestor levels.
pub fn pair_cells(matrix: &[Vec<String>], translations: &HashMap<String, String>, glossary: &BpsGlossary) -> Vec<Vec<String>> {
    matrix
        .iter()
        .enumerate()
        .map(|(row_idx, row)| {
            if super::super::excel::is_table_note_or_source_row(row) {
                return row.clone();
            }
            row.iter()
                .map(|cell| {
                    let t = cell.trim();
                    if row_idx == 0 && t.contains("--") {
                        t.splitn(3, "--").map(|part| pair_single_cell(part, translations, glossary)).collect::<Vec<_>>().join("--")
                    } else {
                        pair_single_cell(cell, translations, glossary)
                    }
                })
                .collect()
        })
        .collect()
}

// ---------------------------------------------------------------------------
// EN lookups and temp RTF bodies
// ---------------------------------------------------------------------------

/// The EN half for a source text: explicit \`existing\` always wins, else the AI map.
pub fn en_text<'a>(st: &'a PubgenState, source: &str, existing: &'a str) -> &'a str {
    if !existing.is_empty() { existing } else { st.translations.get(source.trim()).map(String::as_str).unwrap_or("") }
}

/// Does `hay` (already lowercased) contain `needle` (a lowercased glossary key) between
/// non-letters, so `kecamatan` fires in "menurut kecamatan" but not inside "kecamatanan".
fn contains_whole_word(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    for (start, _) in hay.match_indices(needle) {
        let end = start + needle.len();
        let before = hay[..start].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let after = hay[end..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        if before && after {
            return true;
        }
    }
    false
}

/// Enforce the glossary on the cached translations, so edited official terms reach the page
/// without paying for a full re-translation. A source that *is* a term gets the official
/// English outright; a longer source keeps its translation unless it contains a term whose
/// official English is absent and the Indonesian term itself was not kept — those entries
/// are dropped (and returned) so a re-translation runs exactly them through the
/// glossary-aware prompt. Terms with no official English yet are never enforced.
/// Returns (corrected, sources marked for re-translation).
pub fn apply_glossary_corrections(glossary: &BpsGlossary, translations: &mut HashMap<String, String>) -> (usize, Vec<String>) {
    let mut corrected = 0usize;
    let mut recheck: Vec<String> = Vec::new();
    for (source, en) in translations.iter_mut() {
        if let Some(official) = glossary.lookup(source) {
            if !en.eq_ignore_ascii_case(official) {
                *en = official.to_string();
                corrected += 1;
            }
            continue;
        }
        let low = source.trim().to_lowercase();
        let en_low = en.to_lowercase();
        let wrong = glossary.terms.iter().any(|t| {
            !t.official.is_empty()
                && contains_whole_word(&low, &t.id.to_lowercase())
                && !contains_whole_word(&en_low, &t.id.to_lowercase())
                && !contains_whole_word(&en_low, &t.official.to_lowercase())
        });
        if wrong {
            recheck.push(source.clone());
        }
    }
    for key in &recheck {
        translations.remove(key);
    }
    (corrected, recheck)
}

/// Temp RTF with the translated paragraphs of an Indonesian source RTF (per run temp
/// dir). The source body is rebuilt paragraph by paragraph, so the English one keeps the
/// paragraph formats and character runs (`translate_stage::translated_body_rtf_bytes`);
/// generation tolerates the empty result.
pub fn translated_body_rtf(st: &PubgenState, source_rtf: &str) -> Option<PathBuf> {
    if let Some(p) = st.translated_bodies.get(source_rtf) {
        return Some(p.clone());
    }
    let source = resolve_catalog_related_file(&st.card1_path, source_rtf, "rtf")?;
    let bytes = std::fs::read(&source).ok()?;
    let english = super::super::translate_stage::translated_body_rtf_bytes(&bytes, &|paragraph| {
        let trimmed = paragraph.trim();
        if trimmed.eq_ignore_ascii_case("ulasan") {
            return Some("REVIEW".to_string());
        }
        if let Some(target) = st.translations.get(trimmed) {
            return Some(target.clone());
        }
        let normalized = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
        if let Some(target) = st.translations.get(&normalized) {
            return Some(target.clone());
        }
        for (k, v) in &st.translations {
            if k.trim().eq_ignore_ascii_case(trimmed) {
                return Some(v.clone());
            }
        }
        let lines: Vec<&str> = trimmed.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if lines.len() > 1 {
            let mut joined = Vec::new();
            for l in &lines {
                let en = st.translations.get(*l)?;
                joined.push(en.clone());
            }
            return Some(joined.join(" "));
        }
        None
    })?;
    let dir = temp_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(format!("{}_en.rtf", super::super::excel::sanitize_filename(source_rtf.trim_end_matches(".rtf"))));
    std::fs::write(&path, english).ok()?;
    Some(path)
}

pub(crate) fn temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("designcraft-pubgen-{}", std::process::id()))
}

/// Escape one run of text for RTF: backslash, braces; non-ASCII to \`u<dd>?\`; newlines
/// become \`par\`.
pub(crate) fn escape_rtf_text(text: &str) -> String {
    let mut body = String::with_capacity(text.len() + 64);
    for c in text.chars() {
        match c {
            '\\' => body.push_str("\\\\"),
            '{' => body.push_str("\\{"),
            '}' => body.push_str("\\}"),
            '\n' => body.push_str("\\par\n"),
            c if (c as u32) > 127 => body.push_str(&format!("\\u{}?", c as u32)),
            c => body.push(c),
        }
    }
    body
}

/// Minimal RTF writer around [`escape_rtf_text`].
pub fn write_plain_rtf(text: &str, path: &std::path::Path) -> Result<(), String> {
    let body = escape_rtf_text(text);
    let rtf = format!("{{\\rtf1\\ansi\\deff0{{\\fonttbl{{\\f0 Arial;}}}}\\f0\\fs22 {body}}}");
    std::fs::write(path, rtf).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// A stable signature of what the current Generate run would translate: when it matches
/// the finished job's, a second Generate runs without touching the model again.
pub fn slice_signature(st: &PubgenState) -> String {
    let total = st.card1_records.len();
    let (start, end) = if st.card1_range_all {
        (0, total)
    } else {
        let from = st.card1_range_from.clamp(1, total).saturating_sub(1);
        let to = st.card1_range_to.clamp(from + 1, total);
        (from, to)
    };
    let slice = st.card1_records.get(start..end).unwrap_or(&[]);
    format!("ai|{start}..{end}|{slice:?}|{}|{}", st.cover_title.trim(), st.cover_title2.trim())
}

/// " · Groq: ~N requests left today" when the last Groq response reported its
/// rate-limit header this session; empty string otherwise (offline provider, or
/// a build without `ai-translate-online`). `provider` names the configured backend
/// so a custom or local run says which one it was.
pub fn groq_quota_suffix(provider: &str) -> String {
    match translate::remaining_requests() {
        Some(n) => format!(" · {}: ~{n} requests left today", provider_label(provider)),
        None => String::new(),
    }
}

/// Queue the usage popup after an AI operation completes: the provider's own
/// rate-limit header (per key, server-computed; only Groq reports one), or an explicit
/// "unavailable" line so the user always gets feedback that AI ran.
pub(crate) fn push_groq_quota_popup(st: &mut PubgenState, provider: &str) {
    let label = provider_label(provider);
    let line = match translate::remaining_requests() {
        Some(n) => format!("{label} AI: ~{n} requests left today"),
        None => format!("{label} AI: rate-limit info unavailable this session"),
    };
    st.ai_quota_popup = Some(vec![line]);
}
