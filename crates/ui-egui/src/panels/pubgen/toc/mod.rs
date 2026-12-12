//! The table-of-contents engines: entry, table-list, chart-list and paragraph TOCs.

mod engine;
#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
pub(crate) use engine::{TOC_CONT_HEADER_GAP, TOC_CONT_HEADER_H, TOC_CONTINUATION_HEADER_LABEL, add_toc_self_entry, toc_story_on_page};
pub(crate) use engine::{execute_add_toc, execute_rebuild_toc, generate_toc, rebuild_all_tocs, toc_story_page};

use super::{Locale, PubgenState, Value, estimate_text_advance, json, locale};

/// The Quick Actions "TOC style" choices: what the table of contents lists.
pub const TOC_KINDS: [&str; 4] = ["TOC Entry", "TOC Table", "TOC Chart", "TOC Paragraph"];

/// The paragraph style of a narrative page's title: the pages the `GXX` and `RXX` sheets produce.
/// The paragraph table of contents lists these pages and nothing else, so a table, chart, divider
/// or publication-note page never shows up in it.
pub const TOC_NARRATIVE_STYLE: &str = "TOC Chapter";

// The English twin title of a Dual Lang narrative page ("Chapter 01 Geography"): tagged with
// this style at generation, so the paragraph TOC pairs it with the Indonesian chapter row
// ("BAB 01 Geografi / Geography") instead of listing it as a page of its own. Only tagged when
// the pairing checkbox is on with the Dual Lang toggle.

/// The words the first text box on a page must start with for each TOC style; none lists every
/// paragraph of the tagged style (the original behaviour). A paragraph list takes chapter pages
/// only: `RXX` and `BXX` pages open with their "BAB 01" line, table and chart pages don't.
pub fn toc_kind_words(kind: usize) -> &'static [&'static str] {
    match kind {
        1 => &["Tabel", "Table"],
        2 => &["Grafik", "Chart"],
        3 => &["BAB"],
        _ => &[],
    }
}

/// The title a TOC style fills in when it is picked; `None` leaves the typed title alone.
pub fn toc_kind_title(kind: usize, bilingual: bool) -> Option<&'static str> {
    match (kind, bilingual) {
        (1, false) => Some("Daftar Tabel"),
        (1, true) => Some("Daftar Tabel / List of Tables"),
        (2, false) => Some("Daftar Grafik"),
        (2, true) => Some("Daftar Grafik / List of Charts"),
        (3, false) => Some("Daftar Isi"),
        (3, true) => Some("Daftar Isi / Table of Contents"),
        _ => None,
    }
}

/// The TOC style a stored table of contents was generated with: its entry's `pageTitle` filter.
pub fn toc_kind_of_words(words: &[String]) -> usize {
    let has = |w: &str| words.iter().any(|x| x.eq_ignore_ascii_case(w));
    if has("bab") || has("chapter") {
        3
    } else if has("grafik") || has("chart") || has("gambar") || has("figure") {
        2
    } else if has("tabel") || has("table") {
        1
    } else {
        0
    }
}

/// Strip type and number prefixes from a title for TablePage layout (which puts the type in the column header
/// and the number in column 1, leaving only the title text for column 2).
pub(crate) fn strip_tablepage_title_prefix<'a>(title: &'a str, num: &str, typ: &str) -> &'a str {
    let mut t = title.trim();
    // 1. First strip known type prefixes (e.g. "Table", "Tabel", "Grafik", "Chart")
    for prefix in &["Tabel", "Table", "Grafik", "Chart"] {
        if let Some(rest) = t.strip_prefix(prefix) {
            t = rest.trim();
            break;
        } else if let Some(rest) = t.to_lowercase().strip_prefix(&prefix.to_lowercase()) {
            t = title[title.len() - rest.len()..].trim();
            break;
        }
    }
    if !typ.is_empty() {
        if let Some(rest) = t.strip_prefix(typ) {
            t = rest.trim();
        } else if let Some(rest) = t.to_lowercase().strip_prefix(&typ.to_lowercase()) {
            t = title[title.len() - rest.len()..].trim();
        }
    }

    // 2. Strip matching number prefix if present
    let clean_num = num.trim_end_matches('.');
    if !clean_num.is_empty() {
        if let Some(rest) = t.strip_prefix(clean_num) {
            t = rest.trim();
        } else if let Some(rest) = t.strip_prefix(num) {
            t = rest.trim();
        }
    }
    // Also strip any leading digit sequence or section number (e.g. "01.01", "02.02.01", "2.1.1", "03.01")
    if let Some((first, rest)) = t.split_once(|c: char| c.is_whitespace()) {
        let f_clean = first.trim_end_matches('.');
        if f_clean.chars().any(|c| c.is_ascii_digit()) && f_clean.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-') {
            t = rest.trim();
        }
    }

    // 3. In case "Table 01.01" had two words stripped sequentially
    for prefix in &["Tabel", "Table", "Grafik", "Chart"] {
        if let Some(rest) = t.strip_prefix(prefix) {
            t = rest.trim();
            if let Some((first, rest_after)) = t.split_once(|c: char| c.is_whitespace()) {
                let f_clean = first.trim_end_matches('.');
                if f_clean.chars().any(|c| c.is_ascii_digit()) && f_clean.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-') {
                    t = rest_after.trim();
                }
            }
            break;
        }
    }

    t.trim_start_matches(['.', '-', ':', ';', ' ', '\t'])
}

/// Wrap a TOC entry title using forced line breaks (`\u{2028}`) so:
/// 1. The first line wraps early (leaving ample breathing room for leader dots and page number).
/// 2. Continuation lines fit comfortably within the remaining column width after hanging indent.
pub(crate) fn wrap_toc_title(title: &str, width: f64, hanging_indent: f64, page_str: Option<&str>) -> String {
    let clean_title = title.replace(designcraft_doc::story::FORCED_LINE_BREAK, " ");
    let clean_title = clean_title.trim();
    if clean_title.is_empty() {
        return String::new();
    }

    let page_w = page_str.map(estimate_text_advance).unwrap_or(20.0);
    // Reserve breathing room for tab leader dots before the page number: at least 48pt
    let min_leader_gap = 48.0;
    let right_reserve = page_w + min_leader_gap;

    let max_line0 = (width - right_reserve).max(80.0);
    let max_line_cont = (width - hanging_indent - right_reserve).max(60.0);

    // If the full title already fits on the first line with plenty of leader dots, keep it on one line.
    if estimate_text_advance(clean_title) <= max_line0 {
        return clean_title.to_string();
    }

    let words: Vec<&str> = clean_title.split_whitespace().collect();
    if words.len() <= 1 {
        return clean_title.to_string();
    }

    let mut lines: Vec<String> = Vec::new();
    let mut cur_line = String::new();
    let mut is_first = true;

    for word in words {
        let max_w = if is_first { max_line0 } else { max_line_cont };
        let candidate = if cur_line.is_empty() { word.to_string() } else { format!("{cur_line} {word}") };

        if estimate_text_advance(&candidate) <= max_w || cur_line.is_empty() {
            cur_line = candidate;
        } else {
            lines.push(cur_line);
            cur_line = word.to_string();
            is_first = false;
        }
    }

    if !cur_line.is_empty() {
        lines.push(cur_line);
    }

    lines.join(&designcraft_doc::story::FORCED_LINE_BREAK.to_string())
}

/// Wrap a title specifically for TablePage layout, where every line of the title starts
/// after `hanging_indent`, and the page number reserve sits at the right margin.
pub(crate) fn wrap_tablepage_title(title: &str, width: f64, hanging_indent: f64, page_str: Option<&str>) -> String {
    let clean_title = title.replace(designcraft_doc::story::FORCED_LINE_BREAK, " ");
    let clean_title = clean_title.trim();
    if clean_title.is_empty() {
        return String::new();
    }

    let page_w = page_str.map(estimate_text_advance).unwrap_or(20.0);
    let min_leader_gap = 48.0;
    let right_reserve = page_w + min_leader_gap;
    let max_line_w = (width - hanging_indent - right_reserve).max(60.0);

    if estimate_text_advance(clean_title) <= max_line_w {
        return clean_title.to_string();
    }

    let words: Vec<&str> = clean_title.split_whitespace().collect();
    if words.len() <= 1 {
        return clean_title.to_string();
    }

    let mut lines: Vec<String> = Vec::new();
    let mut cur_line = String::new();

    for word in words {
        let candidate = if cur_line.is_empty() { word.to_string() } else { format!("{cur_line} {word}") };

        if estimate_text_advance(&candidate) <= max_line_w || cur_line.is_empty() {
            cur_line = candidate;
        } else {
            lines.push(cur_line);
            cur_line = word.to_string();
        }
    }

    if !cur_line.is_empty() {
        lines.push(cur_line);
    }

    lines.join(&designcraft_doc::story::FORCED_LINE_BREAK.to_string())
}

/// The first column header a TablePage table of contents writes: the type word of its own kind
/// ("Grafik"/"Chart" for a list of charts, "Tabel"/"Table" otherwise) in the language the source
/// records use. In dual lang mode, it writes two lines (Indonesian on line 1, English on line 2).
pub(crate) fn toc_header_line(plan: &TocPlan, st: &PubgenState) -> String {
    if st.bilingual_output {
        let (id_type, en_type) = if plan.kind() == 2 { ("Grafik", "Chart") } else { ("Tabel", "Table") };
        return format!("{id_type}\tHalaman{}\u{2028}{en_type}\tPage", "");
    }
    let english = st.card1_records.iter().any(|r| {
        let t = r.get(st.card1_type_col.min(2)).map(String::as_str).unwrap_or("");
        t.eq_ignore_ascii_case("table") || t.eq_ignore_ascii_case("chart")
    });
    let w = if english { locale::words(Locale::En) } else { locale::words(st.locale) };
    let type_word = if plan.kind() == 2 { w.figure } else { w.table };
    format!("{type_word}\t{}", w.page_column)
}

/// Whether a line is the column header of a TablePage table of contents ("Tabel\thalaman",
/// "Grafik\t…": the word a list of tables or a list of charts writes).
pub(crate) fn is_toc_header_line(line: &str) -> bool {
    ["Tabel\t", "Table\t", "Grafik\t", "Chart\t"].iter().any(|p| line.starts_with(p))
}

/// Normalize a dot-separated TOC number (e.g. "02" -> "2", "02.01" -> "2.1", "02.01.01" -> "2.1.1").
pub fn normalize_toc_number(num_str: &str) -> String {
    let clean = num_str.trim().trim_end_matches('.');
    let parts: Vec<&str> = clean.split('.').collect();
    if parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())) {
        let norm_parts: Vec<String> = parts
            .iter()
            .map(|p| {
                let trimmed = p.trim_start_matches('0');
                if trimmed.is_empty() { "0".to_string() } else { trimmed.to_string() }
            })
            .collect();
        norm_parts.join(".")
    } else {
        clean.to_string()
    }
}

pub(crate) fn strip_section_keywords(s: &str) -> &str {
    let t = s.trim();
    for kw in &["tabel", "table", "bab", "chapter", "bagian", "section", "subbab", "sub-bab", "subtitle", "subjudul"] {
        if let Some(rest) = t.strip_prefix(kw)
            && (rest.is_empty() || rest.starts_with(char::is_whitespace) || rest.starts_with(':') || rest.starts_with('.'))
        {
            return rest.trim_start_matches(|c: char| c.is_whitespace() || c == ':' || c == '.');
        }
        if t.len() >= kw.len() && t[..kw.len()].eq_ignore_ascii_case(kw) {
            let rest = &t[kw.len()..];
            if rest.is_empty() || rest.starts_with(char::is_whitespace) || rest.starts_with(':') || rest.starts_with('.') {
                return rest.trim_start_matches(|c: char| c.is_whitespace() || c == ':' || c == '.');
            }
        }
    }
    t
}

/// Format Chapter and Subtitle section headers for Table of Contents, pairing bilingual text
/// (e.g. "Tabel 2 PEMERINTAHAN" + "Table 2 GOVERNMENT" -> "2\tPEMERINTAHAN/GOVERNMENT").
pub fn format_toc_section_header(id_raw: &str, en_raw_opt: Option<&str>) -> Option<String> {
    let id_trimmed = id_raw.trim();
    if id_trimmed.is_empty() {
        return None;
    }

    let id_after_kw = strip_section_keywords(id_trimmed);

    let (num, id_text) = if let Some((first, rest)) = id_after_kw.split_once(char::is_whitespace) {
        let first_clean = first.trim_end_matches(['.', ':', ',']);
        if first_clean.chars().all(|c| c.is_ascii_digit() || c == '.') && first_clean.chars().any(|c| c.is_ascii_digit()) {
            (normalize_toc_number(first_clean), rest.trim())
        } else {
            (String::new(), id_after_kw)
        }
    } else {
        let first_clean = id_after_kw.trim_end_matches(['.', ':', ',']);
        if first_clean.chars().all(|c| c.is_ascii_digit() || c == '.') && first_clean.chars().any(|c| c.is_ascii_digit()) {
            (normalize_toc_number(first_clean), "")
        } else {
            (String::new(), id_after_kw)
        }
    };

    let en_text = if let Some(en_raw) = en_raw_opt {
        let en_trimmed = en_raw.trim();
        if en_trimmed.is_empty() {
            String::new()
        } else {
            let en_after_kw = strip_section_keywords(en_trimmed);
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

    let combined_text = if !id_text.is_empty() && !en_text.is_empty() {
        format!("{id_text}/{en_text}")
    } else if !id_text.is_empty() {
        id_text.to_string()
    } else if !en_text.is_empty() {
        en_text
    } else {
        return None;
    };
    let combined_text = if !num.is_empty() && !num.contains('.') { combined_text.to_uppercase() } else { combined_text };

    if !num.is_empty() { Some(format!("{num}\t{combined_text}")) } else { Some(format!("\t{combined_text}")) }
}

/// Detect whether a record represents a Section header (e.g. "Bab 4", "4.3 Perumahan", or "Section 2")
/// which in TablePage layout does not receive a page number or dot leaders.
pub(crate) fn is_section_header(toc_kind: usize, r_type: &str, num_str: &str, title: &str) -> bool {
    if toc_kind != 0 && toc_kind != 1 {
        return false;
    }
    let t_lower = r_type.trim().to_lowercase();
    if t_lower == "bab" || t_lower == "section" || t_lower == "subbab" || t_lower == "kategori" || t_lower == "chapter" {
        return true;
    }
    let num_clean = num_str.trim().trim_end_matches('.');
    let segs: Vec<&str> = num_clean.split('.').filter(|s| !s.is_empty()).collect();
    if (t_lower.is_empty() || t_lower == "section" || t_lower == "bab") && segs.len() == 2 && !segs.iter().any(|s| s.len() > 3) {
        let title_lower = title.trim().to_lowercase();
        if !title_lower.starts_with("tabel ") && !title_lower.starts_with("table ") && !title_lower.starts_with("grafik ") {
            return true;
        }
    }
    false
}

/// What a table of contents lists and how it reads. "Add TOC" builds it from the panel's controls;
/// a rebuild builds it from the stored table so it keeps the TOC style, title and filter the user
/// chose when it was created.
#[derive(Clone, Debug)]
/// One listed paragraph style of a table of contents and the level it nests at.
pub(crate) struct TocLevel {
    pub(crate) style: String,
    pub(crate) level: u8,
    /// `pageTitle` filter: list a page only when its first text box starts with one of these.
    pub(crate) words: Vec<String>,
    /// Prefix the entry with the page's first text box (the chapter line): a narrative page's
    /// title reads "BAB 01 Geografi" instead of "Geografi".
    pub(crate) chapter_number: bool,
    /// Pair bilingual headings (ID / EN) of this style into one row on Dual Lang pages.
    pub(crate) pair: bool,
}

#[derive(Clone, Debug)]
pub struct TocPlan {
    /// The styles the table of contents lists, outermost level first.
    pub(crate) levels: Vec<TocLevel>,
    /// Title line of the table of contents.
    title: String,
    /// 0 Standard, 1 TablePage (BPS catalog layout).
    layout: usize,
    hanging: bool,
    include_self: bool,
}

impl TocPlan {
    /// The plan the panel's TOC controls describe. A paragraph list nests chapter titles over
    /// the headings the imported RTF files carry.
    pub(crate) fn from_state(st: &PubgenState) -> Self {
        // Pairing only makes sense when the Dual Lang toggle is on: without it the pages carry no
        // second language at all, so the checkbox stays inert.
        let pair = st.toc_pair_bilingual && st.bilingual_output;
        let level = |style: String, words: Vec<String>, chapter_number: bool| TocLevel { style, level: 1, words, chapter_number, pair };
        let levels = if st.toc_kind == 3 {
            // The narrative pages (the G and Ulasan sheets) and the headings they carry.
            vec![
                level(TOC_NARRATIVE_STYLE.to_string(), Vec::new(), true),
                TocLevel { style: "Heading 1".into(), level: 2, words: Vec::new(), chapter_number: false, pair },
                TocLevel { style: "Heading 2".into(), level: 3, words: Vec::new(), chapter_number: false, pair },
            ]
        } else if st.toc_kind == 0 {
            // The plain list: every tagged page title plus the narrative pages.
            vec![
                level(st.toc_style.clone(), toc_kind_words(0).iter().map(|w| (*w).to_string()).collect(), false),
                level(TOC_NARRATIVE_STYLE.to_string(), Vec::new(), false),
            ]
        } else {
            vec![level(st.toc_style.clone(), toc_kind_words(st.toc_kind).iter().map(|w| (*w).to_string()).collect(), false)]
        };
        let is_para = st.toc_kind == 3;
        Self {
            levels,
            title: st.toc_title.trim().to_string(),
            layout: st.toc_layout_style,
            hanging: st.toc_hanging_indent && !is_para,
            include_self: st.toc_include_self,
        }
    }

    /// The plan a stored table of contents rebuilds with: its own styles, levels, title and
    /// filters, with the panel's layout and indentation options.
    fn from_toc(st: &PubgenState, toc: &designcraft_doc::Toc) -> Self {
        let levels: Vec<TocLevel> = toc
            .entries
            .iter()
            .map(|e| TocLevel {
                style: e.style.clone(),
                level: e.level,
                words: e.page_title.clone(),
                chapter_number: e.chapter_number,
                pair: e.pair_columns,
            })
            .collect();
        let levels = if levels.is_empty() {
            vec![TocLevel { style: st.toc_style.clone(), level: 1, words: Vec::new(), chapter_number: false, pair: false }]
        } else {
            levels
        };
        let is_para = levels.first().is_some_and(|l| l.style == TOC_NARRATIVE_STYLE);
        Self {
            levels,
            title: toc.title.trim().to_string(),
            layout: st.toc_layout_style,
            hanging: st.toc_hanging_indent && !is_para,
            include_self: st.toc_include_self,
        }
    }

    /// The Quick Actions TOC style this plan came from (for messages).
    pub(crate) fn kind(&self) -> usize {
        if self.levels.iter().any(|l| l.level > 1) { 3 } else { toc_kind_of_words(&self.levels.first().map(|l| l.words.clone()).unwrap_or_default()) }
    }

    /// A list of chapter titles over their headings, regenerated with each entry's own level.
    /// The narrative list leads with the narrative pages; the plain list leads with the tagged
    /// page titles and adds the narrative pages as a second level of the same depth.
    pub(crate) fn is_paragraph_toc(&self) -> bool {
        self.levels.first().is_some_and(|l| l.style == TOC_NARRATIVE_STYLE)
    }

    /// The paragraph styles this list's entries take: the contents list owns `TOC Level n`, and
    /// the Tables and Charts lists get a family of their own. The styles carry each list's tab
    /// stop and indent, so sharing them would let regenerating one list restyle the pages of
    /// another (a table list's rows moved when the contents list was rebuilt).
    fn entry_prefix(&self) -> &'static str {
        match self.kind() {
            1 => "TOC Table Level",
            2 => "TOC Chart Level",
            _ => "TOC Level",
        }
    }

    /// Documents whose pages predate the narrative style keep their chapters: the card's TOC style
    /// on pages that open with "BAB" still lists them (with the chapter line, as a new page's),
    /// and a `pageTitle` filter keeps table and chart pages out. Only used while the document has
    /// no narrative-styled paragraph at all, so regenerated pages never take this path.
    fn with_legacy_chapters(&self, st: &PubgenState) -> Self {
        let mut plan = self.clone();
        plan.levels.push(TocLevel {
            style: st.toc_style.clone(),
            level: 1,
            words: toc_kind_words(3).iter().map(|w| (*w).to_string()).collect(),
            chapter_number: true,
            pair: st.toc_pair_bilingual && st.bilingual_output,
        });
        plan
    }

    /// Whether the table of contents writes a title line (an empty field writes none, which the
    /// table/page layout needs to start straight at its header).
    fn has_title(&self) -> bool {
        !self.title.trim().is_empty()
    }

    /// The title the definition carries: "Contents" when the field is empty.
    fn title_or_contents(&self) -> &str {
        if self.has_title() { self.title.trim() } else { "Contents" }
    }

    /// The `toc.generate` entries that list this plan's pages.
    pub(crate) fn entries_json(&self) -> Value {
        let prefix = self.entry_prefix();
        Value::Array(
            self.levels
                .iter()
                .map(|l| {
                    let mut e = json!({
                        "style": l.style,
                        "level": l.level,
                        "entryStyle": format!("{prefix} {}", l.level),
                        "pageNumber": "after",
                        "separator": "\t"
                    });
                    if !l.words.is_empty() {
                        e["pageTitle"] = json!(l.words);
                    }
                    if l.chapter_number {
                        e["chapterNumber"] = json!(true);
                    }
                    if l.pair {
                        e["pairColumns"] = json!(true);
                    }
                    e
                })
                .collect(),
        )
    }
}
