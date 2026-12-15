//! Unit tests for Pubgen table-of-contents generation.

#[allow(clippy::wildcard_imports)]
use super::super::*;
#[allow(clippy::wildcard_imports)]
use super::*;

#[allow(clippy::wildcard_imports)]
#[test]
fn test_wrap_toc_title_wraps_early_before_page_number() {
    let width = 440.0;
    let hanging = 68.0;

    // 1. Short title fits comfortably on line 0
    let short = "Tabel 01.01. Short Title, 2006";
    let wrapped_short = wrap_toc_title(short, width, hanging, Some("12"));
    assert_eq!(wrapped_short, short);

    // 2. Long title (Grafik 4.6. from user request) wraps early with \u{2028}
    let long = "Grafik 4.6. Banyaknya Tenaga Medis/Dokter Menurut Keahlian di Kabupaten Karawang, 2006";
    let wrapped_long = wrap_toc_title(long, width, hanging, Some("44"));
    assert!(wrapped_long.contains(designcraft_doc::story::FORCED_LINE_BREAK), "Title should be wrapped with FORCED_LINE_BREAK");
    let parts: Vec<&str> = wrapped_long.split(designcraft_doc::story::FORCED_LINE_BREAK).collect();
    assert_eq!(parts.len(), 2);
    assert!(parts[0].starts_with("Grafik 4.6. Banyaknya"));
    // First line should wrap early (less than width - 48 - page_w)
    assert!(estimate_text_advance(parts[0]) <= width - 48.0 - 15.0);
    // Second line contains the remaining words
    assert!(parts[1].ends_with("2006"));
}

#[test]
fn test_toc_paragraph_pairs_bilingual_column_headings_on_a_dual_lang_page() {
    // A Dual Lang RXX page: the Indonesian RTF flows into the left column frame, the English
    // into the right one; both carry `Heading 1`. With the pairing checkbox on, the paragraph
    // list shows one row per heading pair.
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    ensure_para_style(&mut app, "Heading 1");
    ensure_para_style(&mut app, TOC_NARRATIVE_STYLE);
    let (si, _) = app.session.active().unwrap().doc.page_loc(0).unwrap();
    for (x0, x1, text) in [(36.0, 300.0, "Proporsi fisik daratan"), (312.0, 576.0, "Physical proportions of the landmass")] {
        let res = app
            .run("frame.create", json!({"spread": si, "rect": [x0, 120.0, x1, 240.0], "content": "text", "text": text, "caret": false}))
            .expect("frame.create");
        let sid = res["story"].as_u64().expect("story");
        app.run("text.select", json!({"story": sid, "anchor": 0, "focus": 0})).expect("text.select");
        app.run("style.paragraph.apply", json!({"name": "Heading 1"})).expect("style.paragraph.apply");
    }
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    let pages = app.session.active().unwrap().doc.page_count();
    crate::canvas::go_to_page(&mut app, pages - 1);

    let mut st =
        PubgenState { toc_kind: 3, toc_style: "TOC Entry".into(), toc_title: "Daftar Isi".into(), toc_pair_bilingual: true, ..Default::default() };
    // The checkbox alone does nothing: pairing fires only with the Dual Lang toggle on.
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "{res:?}");
    {
        let active = app.session.active().unwrap();
        let toc = active.doc.tocs.last().expect("table of contents");
        let text = active.doc.story(toc.story).expect("TOC story").text.clone();
        assert!(!text.contains(" / "), "single lang mode never pairs: {text}");
    }

    st.bilingual_output = true;
    let res = execute_rebuild_toc(&mut app, &mut st);
    assert!(res.is_ok(), "{res:?}");
    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().expect("table of contents");
    let text = active.doc.story(toc.story).expect("TOC story").text.clone();
    assert!(text.contains("Proporsi fisik daratan / Physical proportions of the landmass"), "the pair merges into one row: {text}");
    assert!(!text.lines().filter(|l| l.contains("Proporsi")).any(|l| !l.contains(" / ")), "no unpaired Indonesian row: {text}");
    // The stored definition keeps the option, so Rebuild TOC pairs again.
    assert!(toc.entries.iter().any(|e| e.pair_columns), "{:?}", toc.entries);
    let res = execute_rebuild_toc(&mut app, &mut st);
    assert!(res.is_ok(), "{res:?}");
    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().expect("table of contents");
    let text = active.doc.story(toc.story).expect("TOC story").text.clone();
    assert!(text.contains("Proporsi fisik daratan / Physical proportions of the landmass"), "the rebuild keeps the pairing: {text}");
}

#[test]
fn test_toc_paragraph_long_heading2_wraps_early_without_hanging_indent() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    ensure_para_style(&mut app, "Heading 2");
    ensure_para_style(&mut app, TOC_NARRATIVE_STYLE);

    let active = app.session.active().unwrap();
    let si = 0;
    let p = &active.doc.spreads[si].pages[0];
    let bounds = p.bounds();
    let mid = bounds.center().x;
    let (left_col, right_col) = ([bounds.x0 + 36.0, mid - 18.0], [mid + 18.0, bounds.x1 - 36.0]);

    // Place chapter title
    let _ = app.run("frame.create", json!({"spread": si, "rect": [bounds.x0 + 36.0, 36.0, bounds.x1 - 36.0, 72.0], "content": "text", "text": "BAB 02 Pemerintahan", "caret": false})).unwrap();

    // Place long heading 2 in left column (ID) and right column (EN)
    let id_heading = "Analisis Struktur Wilayah Administrasi dan Kapasitas Sumber Daya Manusia Kecamatan Karawang Timur";
    let en_heading = "Administrative Structure and Human Resource Capacity in Karawang Timur District";

    for (text, [x0, x1]) in [(id_heading, left_col), (en_heading, right_col)] {
        let res = app
            .run("frame.create", json!({"spread": si, "rect": [x0, 120.0, x1, 240.0], "content": "text", "text": text, "caret": false}))
            .expect("frame.create");
        let sid = res["story"].as_u64().expect("story");
        app.run("text.select", json!({"story": sid, "anchor": 0, "focus": 0})).expect("text.select");
        app.run("style.paragraph.apply", json!({"name": "Heading 2"})).expect("style.paragraph.apply");
    }

    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    let pages = app.session.active().unwrap().doc.page_count();
    crate::canvas::go_to_page(&mut app, pages - 1);

    let mut st = PubgenState {
        toc_kind: 3, // TOC Paragraph
        toc_style: "TOC Entry".into(),
        toc_title: "Daftar Isi".into(),
        toc_pair_bilingual: true,
        bilingual_output: true,
        toc_hanging_indent: true, // User had this checked by default
        ..Default::default()
    };

    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().expect("table of contents");
    let story = active.doc.story(toc.story).expect("TOC story");

    // Verify style indentation for TOC Level 3 (Heading 2)
    let style = active.doc.styles.para("TOC Level 3").expect("TOC Level 3 style");
    assert_eq!(style.para.left_indent, Some(24.0), "TOC Level 3 left_indent must equal base_indent (24.0) without unnecessary hanging indent");
    assert_eq!(style.para.first_line_indent, Some(0.0), "TOC Level 3 first_line_indent must be 0.0 so continuation lines align with first line");

    // Verify the long paired heading was wrapped early using FORCED_LINE_BREAK
    assert!(
        story.text.contains(designcraft_doc::story::FORCED_LINE_BREAK),
        "Long Heading 2 should be early-wrapped with soft line breaks: {}",
        story.text
    );

    // Verify English half retains TOC English (italic) styling across the wrapped lines
    let en_pos = story.text.find("Administrative Structure").expect("English text start");
    let fmt = story.char_format_of(en_pos);
    assert_eq!(fmt.style, "TOC English", "English portion must be styled with TOC English italic");

    let en_end_pos = story.text.find("District").expect("English text end");
    let fmt_end = story.char_format_of(en_end_pos);
    assert_eq!(fmt_end.style, "TOC English", "End of English portion across line breaks must remain TOC English");

    // Verify Indonesian half retains normal style
    let id_pos = story.text.find("Analisis Struktur").expect("ID text start");
    let fmt_id = story.char_format_of(id_pos);
    assert_eq!(fmt_id.style, designcraft_doc::NO_CHAR_STYLE, "ID portion must have default char style");
}

#[test]
fn test_toc_paragraph_lists_a_legacy_chapter_page_until_its_pages_are_regenerated() {
    // A page made before the narrative style existed: the chapter line in a plain box, the
    // title below it tagged with the card's TOC style.
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    ensure_para_style(&mut app, "TOC Entry");
    let (si, pi) = app.session.active().unwrap().doc.page_loc(0).unwrap();
    let b = app.session.active().unwrap().doc.spreads[si].pages[pi].bounds();
    for (text, style, dy) in [("BAB 01", None, 0.0_f64), ("Geografi", Some("TOC Entry"), 40.0_f64)] {
        let rect = [b.x0 + 36.0, b.y0 + 36.0 + dy, b.x1 - 36.0, b.y0 + 76.0 + dy];
        let res =
            app.run("frame.create", json!({"spread": si, "rect": rect, "content": "text", "text": text, "caret": false})).expect("frame.create");
        if let Some(style) = style {
            let sid = res["story"].as_u64().expect("story");
            app.run("text.select", json!({"story": sid, "anchor": 0, "focus": text.chars().count() as u64})).expect("text.select");
            app.run("style.paragraph.apply", json!({"name": style})).expect("style.paragraph.apply");
        }
    }
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();

    let mut st = PubgenState { toc_kind: 3, toc_style: "TOC Entry".into(), toc_title: "Daftar Isi".into(), ..Default::default() };
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "{res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().expect("table of contents");
    let text = active.doc.story(toc.story).expect("TOC story").text.clone();
    assert!(text.contains("BAB 01 Geografi"), "an older document still lists its chapter: {text}");
}

#[test]
fn test_format_toc_section_header_and_normalize_number() {
    assert_eq!(normalize_toc_number("02"), "2");
    assert_eq!(normalize_toc_number("02.01"), "2.1");
    assert_eq!(normalize_toc_number("02.01.01"), "2.1.1");
    assert_eq!(normalize_toc_number("2.1.1"), "2.1.1");

    let ch = format_toc_section_header("Tabel 2 PEMERINTAHAN", Some("Table 2 GOVERNMENT"));
    assert_eq!(ch.as_deref(), Some("2\tPEMERINTAHAN/GOVERNMENT"));

    let sec = format_toc_section_header("Tabel 02.01 Wilayah Administratif", Some("Table 02.01 Administrative Area"));
    assert_eq!(sec.as_deref(), Some("2.1\tWilayah Administratif/Administrative Area"));

    let empty = format_toc_section_header("", None);
    assert_eq!(empty, None);

    let id_only = format_toc_section_header("Tabel 2 PEMERINTAHAN", None);
    assert_eq!(id_only.as_deref(), Some("2\tPEMERINTAHAN"));
}

#[test]
fn test_generating_the_paragraph_toc_leaves_the_table_toc_alone() {
    // Each list keeps its own entry styles now: the Tables list hangs its rows differently
    // from the Contents list, and the styles they used to share carried the tab stop and
    // indent of whichever list was generated last — regenerating the Contents moved the
    // Tables page's rows.
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    for name in ["TOC Entry", TOC_NARRATIVE_STYLE] {
        ensure_para_style(&mut app, name);
    }
    add_page_text_at(&mut app, 0, "BAB 01 Geografi", TOC_NARRATIVE_STYLE, 0.0);
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    add_page_text_at(&mut app, 1, "Tabel 01.01 Jarak Antar Kecamatan", "TOC Entry", 0.0);
    app.run("layout.pages.insert", json!({"count": 2})).unwrap();

    let table_state =
        PubgenState { toc_kind: 1, toc_style: "TOC Entry".into(), toc_title: "Daftar Tabel".into(), toc_hanging_indent: false, ..Default::default() };
    let para_state =
        PubgenState { toc_kind: 3, toc_style: "TOC Entry".into(), toc_title: "Daftar Isi".into(), toc_hanging_indent: true, ..Default::default() };
    let table_plan = TocPlan::from_state(&table_state);
    let para_plan = TocPlan::from_state(&para_state);
    generate_toc(&mut app, &table_state, 2, &table_plan, false).expect("table toc");
    let table_text = toc_text_on_page(&app, 2).expect("the Tables list on page 2");
    assert!(table_text.contains("Tabel 01.01"), "the Tables list names the table page: {table_text:?}");

    generate_toc(&mut app, &para_state, 3, &para_plan, false).expect("paragraph toc");

    assert_eq!(toc_text_on_page(&app, 2).as_deref(), Some(table_text.as_str()), "the Tables list is untouched");
    let active = app.session.active().unwrap();
    let table_style = active.doc.styles.para("TOC Table Level 1").expect("the Tables list's own style");
    assert_eq!(table_style.para.left_indent, Some(0.0), "the Tables list keeps its (unhung) indent");
    assert_eq!(table_style.para.first_line_indent, Some(0.0));
    let contents_style = active.doc.styles.para("TOC Level 1").expect("the Contents list's style");
    assert_eq!(contents_style.para.left_indent, Some(0.0), "the Contents list keeps its unhung indent for paragraph TOC");
    assert_eq!(contents_style.para.first_line_indent, Some(0.0));
    let table_entry = active
        .doc
        .tocs
        .iter()
        .find(|t| toc_story_page(&app, t.story) == Some(2))
        .and_then(|t| active.doc.story(t.story))
        .and_then(|s| s.paras.get(1).map(|p| p.style.clone()))
        .unwrap_or_default();
    assert_eq!(table_entry, "TOC Table Level 1", "the Tables list's entry takes its own style");
}

#[test]
fn test_toc_paragraph_kind_tables_and_plan() {
    assert_eq!(toc_kind_words(3), ["BAB"]);
    assert_eq!(toc_kind_title(3, false), Some("Daftar Isi"));
    assert_eq!(toc_kind_title(3, true), Some("Daftar Isi / Table of Contents"));
    assert_eq!(toc_kind_of_words(&["BAB".into()]), 3);
    // The older kinds keep their detection.
    assert_eq!(toc_kind_of_words(&["Tabel".into(), "Table".into()]), 1);
    assert_eq!(toc_kind_of_words(&["Grafik".into(), "Chart".into()]), 2);
    assert_eq!(toc_kind_of_words(&[]), 0);

    let st = PubgenState { toc_kind: 3, toc_style: "TOC Entry".into(), ..Default::default() };
    let plan = TocPlan::from_state(&st);
    assert!(plan.is_paragraph_toc());
    let levels: Vec<(&str, u8)> = plan.levels.iter().map(|l| (l.style.as_str(), l.level)).collect();
    assert_eq!(levels, [(TOC_NARRATIVE_STYLE, 1), ("Heading 1", 2), ("Heading 2", 3)]);
    let json = plan.entries_json();
    let arr = json.as_array().expect("entries array");
    assert_eq!(arr.len(), 3);
    assert_eq!(arr[0]["chapterNumber"], json!(true), "the narrative entry carries the chapter line");
    assert!(arr[0].get("pageTitle").is_none(), "the narrative style alone picks the narrative pages");
    assert!(arr[1].get("pageTitle").is_none(), "heading levels list every paragraph of the style");

    // The plain list keeps the tagged page titles and adds the narrative pages.
    let st = PubgenState { toc_kind: 0, toc_style: "TOC Entry".into(), ..Default::default() };
    let plan = TocPlan::from_state(&st);
    assert_eq!(plan.entries_json().as_array().map(Vec::len), Some(2));

    // A single-level kind still emits one entry.
    let st = PubgenState { toc_kind: 1, toc_style: "TOC Entry".into(), ..Default::default() };
    let plan = TocPlan::from_state(&st);
    assert!(!plan.is_paragraph_toc());
    assert_eq!(plan.entries_json().as_array().map(Vec::len), Some(1));
    assert_eq!(plan.kind(), 1);
}

/// Add a text frame on absolute `page` and tag its paragraphs with `style`.
fn add_page_text(app: &mut DesignApp, page: usize, text: &str, style: &str) {
    add_page_text_at(app, page, text, style, 0.0);
}

/// The same, `dy` points below the top margin: a page with two text boxes (the chapter line
/// and the title below it).
fn add_page_text_at(app: &mut DesignApp, page: usize, text: &str, style: &str, dy: f64) {
    let (si, pi) = app.session.active().expect("document").doc.page_loc(page).expect("page");
    let b = app.session.active().expect("document").doc.spreads[si].pages[pi].bounds();
    let rect = [b.x0 + 36.0, b.y0 + 36.0 + dy, b.x1 - 36.0, b.y0 + 140.0 + dy];
    let res = app.run("frame.create", json!({"spread": si, "rect": rect, "content": "text", "text": text, "caret": false})).expect("frame.create");
    let sid = res["story"].as_u64().expect("story");
    let end = text.chars().count().max(1) as u64;
    app.run("text.select", json!({"story": sid, "anchor": 0, "focus": end})).expect("text.select");
    app.run("style.paragraph.apply", json!({"name": style})).expect("style.paragraph.apply");
}

/// The text of the table of contents whose first frame sits on `page`.
fn toc_text_on_page(app: &DesignApp, page: usize) -> Option<String> {
    let active = app.session.active()?;
    let toc = active.doc.tocs.iter().find(|t| toc_story_page(app, t.story) == Some(page))?;
    active.doc.story(toc.story).map(|s| s.text.clone())
}

/// Four content pages (chapter, two headings, a table) plus a blank page for the TOC.
fn paragraph_toc_doc(app: &mut DesignApp) {
    app.run("file.new", json!({})).unwrap();
    for name in ["TOC Entry", TOC_NARRATIVE_STYLE, "Heading 1", "Heading 2"] {
        ensure_para_style(app, name);
    }
    // A narrative page: the chapter line in its own text box, the title below it.
    add_page_text_at(app, 0, "BAB 01", "TOC Entry", 0.0);
    add_page_text_at(app, 0, "Geografi", TOC_NARRATIVE_STYLE, 40.0);
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    add_page_text(app, 1, "Pendahuluan", "Heading 1");
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    add_page_text(app, 2, "Latar Belakang", "Heading 2");
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    add_page_text(app, 3, "Tabel 01.01 Jarak Antar Kecamatan", "TOC Entry");
    // The table of contents lands on the last page (no canvas in tests).
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
}

#[test]
fn test_toc_paragraph_scan_finds_styled_paragraphs() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    paragraph_toc_doc(&mut app);

    let st = PubgenState { toc_kind: 3, toc_style: "TOC Entry".into(), ..Default::default() };
    let plan = TocPlan::from_state(&st);
    let found = app.session.execute("toc.entries", &json!({"entries": plan.entries_json()})).expect("toc.entries");
    let rows: Vec<(u8, String)> = found
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| (e["level"].as_u64().expect("level") as u8, e["text"].as_str().expect("text").to_string()))
        .collect();

    assert_eq!(
        rows.iter().map(|(l, t)| (*l, t.as_str())).collect::<Vec<_>>(),
        [(1, "BAB 01 Geografi"), (2, "Pendahuluan"), (3, "Latar Belakang")],
        "the narrative page at level 1 with its chapter line, the headings nested under it, the table page left out: {rows:?}"
    );
}

#[test]
fn test_toc_paragraph_keeps_toc_level_styles_and_daftar_isi_title() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    paragraph_toc_doc(&mut app);

    let mut st = PubgenState { toc_kind: 3, toc_style: "TOC Entry".into(), toc_title: "Daftar Isi".into(), ..Default::default() };
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "{res:?}");
    assert!(res.as_deref().unwrap_or_default().contains("TOC Paragraph"), "{}", res.unwrap_or_default());

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().expect("table of contents");
    let story = active.doc.story(toc.story).expect("TOC story");
    assert!(story.text.starts_with("Daftar Isi"), "the title line: {}", story.text);
    assert!(story.text.contains("BAB 01 Geografi"), "the narrative entry reads chapter line and title: {}", story.text);
    assert!(story.text.contains("Pendahuluan") && story.text.contains("Latar Belakang"), "{}", story.text);
    assert!(!story.text.contains("Tabel 01.01"), "table pages stay out of a paragraph list: {}", story.text);

    let styles: Vec<&str> = story.paras.iter().map(|p| p.style.as_str()).collect();
    assert_eq!(
        styles,
        ["TOC Title", "TOC Level 1", "TOC Level 2", "TOC Level 3"],
        "each entry keeps its own level style instead of being flattened: {styles:?}"
    );
}

#[test]
fn test_toc_include_self_lists_the_toc_page_in_a_paragraph_list() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    paragraph_toc_doc(&mut app);

    let mut st =
        PubgenState { toc_kind: 3, toc_style: "TOC Entry".into(), toc_title: "Daftar Isi".into(), toc_include_self: true, ..Default::default() };
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "{res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().expect("table of contents");
    let first_frame = active.doc.story(toc.story).expect("TOC story").frames.first().copied().expect("frame");
    let toc_page = active.doc.page_of_item(first_frame).expect("page");
    let label = app.session.page_label(toc_page);
    let text = active.doc.story(toc.story).expect("TOC story").text.clone();
    assert!(text.contains(&format!("Daftar Isi\t{label}")), "the list names the table of contents itself: {text}");

    // Without the option the entry is gone again.
    st.toc_include_self = false;
    assert!(execute_rebuild_toc(&mut app, &mut st).is_ok());
    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().expect("table of contents");
    let text = active.doc.story(toc.story).expect("TOC story").text.clone();
    assert!(!text.contains(&format!("Daftar Isi\t{label}")), "the entry is gone when the option is off: {text}");
}

#[test]
fn test_toc_self_entry_sits_in_page_order() {
    // The entry that lists the table of contents itself falls where its page falls among the
    // entries: first when the table opens the document, last when it closes it.
    let cases = [(0_usize, "Daftar Isi\t1\nBAB 01 Geografi\t3"), (4, "Pendahuluan\t4\nDaftar Isi\t5")];
    for (toc_page, expected) in cases {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        ensure_para_style(&mut app, "TOC Entry");
        app.run("layout.pages.insert", json!({"count": 4})).unwrap();
        let (si, pi) = app.session.active().unwrap().doc.page_loc(0).unwrap();
        let b = app.session.active().unwrap().doc.spreads[si].pages[pi].bounds();
        let rect = [b.x0 + 36.0, b.y0 + 36.0, b.x1 - 36.0, b.y0 + 200.0];
        let res = app
            .run(
                "frame.create",
                json!({"spread": si, "rect": rect, "content": "text", "caret": false, "text": "Daftar Isi\nBAB 01 Geografi\t3\nPendahuluan\t4"}),
            )
            .expect("frame.create");
        let sid = designcraft_doc::StoryId(res["story"].as_u64().expect("story"));
        let st =
            PubgenState { toc_kind: 3, toc_style: "TOC Entry".into(), toc_title: "Daftar Isi".into(), toc_include_self: true, ..Default::default() };
        let plan = TocPlan::from_state(&st);
        add_toc_self_entry(&mut app, sid, &plan, toc_page);

        let active = app.session.active().unwrap();
        let text = active.doc.story(sid).expect("story").text.clone();
        assert!(text.contains(expected), "on page {}: {text}", toc_page + 1);
        assert_eq!(text.split('\n').count(), 4, "one paragraph per entry: {text}");
    }
}

#[test]
fn test_toc_chart_tablepage_layout_with_existing_newline_paragraphs() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    // Create page 1 with 2 separate paragraphs in a single frame, both with style "TOC Entry"
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    ensure_para_style(&mut app, "TOC Entry");
    let (spread_idx, page_idx) = app.session.active().unwrap().doc.page_loc(1).unwrap();
    let margin = app.session.active().unwrap().doc.spreads[spread_idx].pages[page_idx].margin_rect();
    frame_with_centered_bold_title(
        &mut app,
        spread_idx,
        [margin.x0, margin.y0, margin.x1, margin.y0 + 48.0],
        "Grafik 02.01\nPanjang Jalan Kecamatan Karawang Timur 2026",
        Some("TOC Entry"),
    );

    let mut st = PubgenState {
        toc_kind: 2,
        toc_title: "Daftar Grafik".into(),
        toc_style: "TOC Entry".into(),
        toc_layout_style: 1, // TablePage
        ..Default::default()
    };

    crate::canvas::go_to_page(&mut app, 0);
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "{res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().unwrap();
    let text = active.doc.story(toc.story).unwrap().text.clone();
    assert!(text.contains("Grafik\thalaman"), "header must be present: {text}");
    assert!(
        text.contains("02.01\tPanjang Jalan Kecamatan Karawang Timur 2026\t2"),
        "Should coalesce the 2 paragraphs on page 2 into one TablePage entry: {text}"
    );
    assert!(!text.contains("Grafik 02.01\t"), "Should not contain raw 'Grafik 02.01' line: {text}");
}

#[test]
fn test_split_chapter_title() {
    assert_eq!(split_chapter_title("BAB 01 Pemerintahan", "01"), ("BAB 01".into(), "Pemerintahan".into()));
    assert_eq!(split_chapter_title("BAB 01. Pemerintahan Daerah", "01"), ("BAB 01".into(), "Pemerintahan Daerah".into()));
    assert_eq!(split_chapter_title("BAB 2 Keadaan Alam", "02"), ("BAB 2".into(), "Keadaan Alam".into()));
    assert_eq!(split_chapter_title("Pemerintahan", "01"), ("BAB 01".into(), "Pemerintahan".into()));
}

#[test]
fn test_split_chart_title() {
    assert_eq!(
        split_chart_title("Grafik 02.01 Panjang Jalan Kecamatan Karawang Timur 2026", "02.01", "Grafik"),
        ("Grafik 02.01".into(), "Panjang Jalan Kecamatan Karawang Timur 2026".into())
    );
    assert_eq!(split_chart_title("Grafik 02.01", "02.01", "Grafik"), ("Grafik 02.01".into(), "".into()));
    assert_eq!(split_chart_title("02.01 Panjang Jalan", "02.01", "Grafik"), ("Grafik 02.01".into(), "Panjang Jalan".into()));
    assert_eq!(split_chart_title("Panjang Jalan Kecamatan", "02.01", "Grafik"), ("Grafik 02.01".into(), "Panjang Jalan Kecamatan".into()));
}

#[test]
fn test_execute_add_toc_insert_after_selected_page() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();

    // Place a styled title on Page 2 (0-based index 1)
    let para = designcraft_doc::ParaFormat { style: "TOC Chapter".to_string(), ..Default::default() };
    let _ = app.session.edit(|doc, _| {
        doc.add_text_frame(
            designcraft_doc::SpreadRef::Doc(1),
            designcraft_geom::Rect::new(36.0, 36.0, 200.0, 100.0),
            designcraft_doc::LayerId(1),
            "Chapter 1 Overview",
            para,
        )?;
        Ok(())
    });

    let mut st = PubgenState { toc_style: "TOC Chapter".to_string(), toc_insert_after: true, ..Default::default() };

    // Select Page 1 (0-based index 0)
    app.session.active_mut().unwrap().selection.page = Some(0);

    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc should succeed: {res:?}");

    // The document should now have 3 pages:
    // Page 1: original Page 1
    // Page 2: newly inserted blank page with the TOC
    // Page 3: the chapter page (shifted from index 1 to index 2)
    let doc_pages = app.session.active().unwrap().doc.page_count();
    assert_eq!(doc_pages, 3);

    // Verify the TOC is on Page 2 (0-based index 1)
    let toc_story_id = toc_story_on_page(&app, 1).unwrap();
    assert_eq!(toc_story_page(&app, toc_story_id), Some(1));
}

#[test]
fn test_toc_style_default_titles_single_and_dual_lang() {
    // 1. TOC Table (kind 1)
    assert_eq!(toc_kind_title(1, false), Some("Daftar Tabel"));
    assert_eq!(toc_kind_title(1, true), Some("Daftar Tabel / List of Tables"));

    // 2. TOC Chart (kind 2)
    assert_eq!(toc_kind_title(2, false), Some("Daftar Grafik"));
    assert_eq!(toc_kind_title(2, true), Some("Daftar Grafik / List of Charts"));

    // 3. TOC Paragraph (kind 3)
    assert_eq!(toc_kind_title(3, false), Some("Daftar Isi"));
    assert_eq!(toc_kind_title(3, true), Some("Daftar Isi / Table of Contents"));

    // Verify switching modes updates default title
    let mut st = PubgenState {
        toc_kind: 1, // TOC Table
        toc_title: "Daftar Tabel".into(),
        bilingual_output: false,
        ..Default::default()
    };

    // Simulate toggling to Dual Lang mode
    let was_bilingual = st.bilingual_output;
    st.bilingual_output = !st.bilingual_output;
    if let Some(old_title) = toc_kind_title(st.toc_kind, was_bilingual)
        && (st.toc_title.trim().is_empty() || st.toc_title.trim() == old_title)
        && let Some(new_title) = toc_kind_title(st.toc_kind, st.bilingual_output)
    {
        st.toc_title = new_title.to_string();
    }
    assert_eq!(st.toc_title, "Daftar Tabel / List of Tables");

    // Simulate toggling back to Single Lang mode
    let was_bilingual = st.bilingual_output;
    st.bilingual_output = !st.bilingual_output;
    if let Some(old_title) = toc_kind_title(st.toc_kind, was_bilingual)
        && (st.toc_title.trim().is_empty() || st.toc_title.trim() == old_title)
        && let Some(new_title) = toc_kind_title(st.toc_kind, st.bilingual_output)
    {
        st.toc_title = new_title.to_string();
    }
    assert_eq!(st.toc_title, "Daftar Tabel");

    // Custom titles are preserved and not overwritten on mode toggle
    st.toc_title = "Custom Table List".into();
    let was_bilingual = st.bilingual_output;
    st.bilingual_output = !st.bilingual_output;
    if let Some(old_title) = toc_kind_title(st.toc_kind, was_bilingual)
        && (st.toc_title.trim().is_empty() || st.toc_title.trim() == old_title)
        && let Some(new_title) = toc_kind_title(st.toc_kind, st.bilingual_output)
    {
        st.toc_title = new_title.to_string();
    }
    assert_eq!(st.toc_title, "Custom Table List");
}

#[test]
fn test_toc_header_line_uses_locale_words() {
    let mut st =
        PubgenState { card1_records: vec![vec!["Tabel".into(), "01.01".into(), "Penduduk".into()]], locale: Locale::Id, ..Default::default() };
    let plan_table = TocPlan::from_state(&st);
    assert_eq!(toc_header_line(&plan_table, &st), "Tabel\thalaman");

    st.locale = Locale::En;
    assert_eq!(toc_header_line(&plan_table, &st), "Table\tpage");

    // Dual Lang mode produces two-line header: Tabel / Table, Halaman / Page
    st.bilingual_output = true;
    assert_eq!(toc_header_line(&plan_table, &st), format!("Tabel\tHalaman{}\u{2028}Table\tPage", ""));

    // Chart list
    st.toc_kind = 2;
    let plan_chart = TocPlan::from_state(&st);
    st.bilingual_output = false;
    st.locale = Locale::Id;
    assert_eq!(toc_header_line(&plan_chart, &st), "Grafik\thalaman");

    st.locale = Locale::En;
    assert_eq!(toc_header_line(&plan_chart, &st), "Chart\tpage");

    // Dual Lang mode produces two-line header: Grafik / Chart, Halaman / Page
    st.bilingual_output = true;
    assert_eq!(toc_header_line(&plan_chart, &st), format!("Grafik\tHalaman{}\u{2028}Chart\tPage", ""));
}

#[test]
fn test_split_chapter_title_locale() {
    let (ch1, t1) = split_chapter_title_locale("BAB 01 PEMERINTAHAN", "01", false);
    assert_eq!(ch1, "BAB 01");
    assert_eq!(t1, "PEMERINTAHAN");

    let (ch2, t2) = split_chapter_title_locale("CHAPTER 01 GEOGRAPHY AND CLIMATE", "01", true);
    assert_eq!(ch2, "CHAPTER 01");
    assert_eq!(t2, "GEOGRAPHY AND CLIMATE");

    let (ch3, t3) = split_chapter_title_locale("GEOGRAPHY AND CLIMATE", "01", true);
    assert_eq!(ch3, "CHAPTER 01");
    assert_eq!(t3, "GEOGRAPHY AND CLIMATE");

    let (ch4, t4) = split_chapter_title_locale("Kata Pengantar", "", false);
    assert_eq!(ch4, "Kata Pengantar");
    assert_eq!(t4, "");
}
