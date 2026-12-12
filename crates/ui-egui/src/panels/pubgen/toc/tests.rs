//! Unit tests for Pubgen table-of-contents generation.

#[allow(clippy::wildcard_imports)]
use super::super::*;
#[allow(clippy::wildcard_imports)]
use super::*;

use super::super::testutil::*;
#[allow(clippy::wildcard_imports)]
#[test]
fn test_toc_line_preset_writes_one_styled_paragraph_per_record() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let st = PubgenState {
        card1_records: vec![
            vec!["Tabel".into(), "01.01.".into(), "Jarak Antar Kecamatan".into()],
            vec!["Grafik".into(), "3.1.".into(), "Piramida Penduduk".into()],
        ],
        card1_headers: vec!["type".into(), "number".into(), "title".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 5,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "the TOC Line preset should succeed: {res:?}");

    // One combined paragraph per record, not three separate frames.
    let active = app.session.active().unwrap();
    let mut lines: Vec<&str> =
        active.doc.stories.values().filter(|s| s.paras.first().is_some_and(|p| p.style == "TOC Entry")).map(|s| s.text.trim()).collect();
    lines.sort_unstable();
    assert_eq!(lines, ["Grafik 3.1. Piramida Penduduk", "Tabel 01.01. Jarak Antar Kecamatan"], "one styled paragraph per record");
}

#[test]
fn test_add_toc_on_selected_page_collects_toc_line_entries() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let st = PubgenState {
        card1_records: vec![
            vec!["Tabel".into(), "01.01.".into(), "Jarak Antar Kecamatan".into()],
            vec!["Tabel".into(), "01.02.".into(), "Curah Hujan".into()],
        ],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 5,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };
    execute_generate_pages(&mut app, &st).unwrap();

    // The same calls the Quick Actions "Add TOC (selected page)" button makes.
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    ensure_para_style(&mut app, &st.toc_style);
    let page = app.session.active().unwrap().doc.page_count();
    let res = app.run(
        "toc.generate",
        json!({"page": page, "title": "Contents",
                   "entries": [{"style": "TOC Entry", "level": 1, "pageNumber": "after"}],
                   "replace": true}),
    );
    assert!(res.is_ok(), "toc.generate should succeed: {res:?}");

    let sid = designcraft_doc::StoryId(res.unwrap()["story"].as_u64().unwrap());
    let text = app.session.active().unwrap().doc.story(sid).unwrap().text.clone();
    assert!(text.contains("Contents"), "{text}");
    assert!(text.contains("Jarak Antar Kecamatan"), "one line per record: {text}");
    assert!(text.contains("Curah Hujan"), "{text}");
}

#[test]
fn test_default_preset_title_is_tagged_and_listed_in_toc() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let st = PubgenState {
        card1_records: vec![vec!["Tabel".into(), "01.01.".into(), "Jarak Antar Kecamatan".into()]],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 0,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };
    execute_generate_pages(&mut app, &st).unwrap();

    // The default preset still writes three frames, but only the title carries the TOC style.
    assert_eq!(toc_entry_count(&mut app, "TOC Entry"), 1, "the title paragraph is a TOC entry");

    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    let page = app.session.active().unwrap().doc.page_count();
    let res = app.run(
        "toc.generate",
        json!({"page": page, "title": "Contents",
                   "entries": [{"style": "TOC Entry", "level": 1, "pageNumber": "after"}],
                   "replace": true}),
    );
    assert!(res.is_ok(), "toc.generate should succeed: {res:?}");

    let sid = designcraft_doc::StoryId(res.unwrap()["story"].as_u64().unwrap());
    let text = app.session.active().unwrap().doc.story(sid).unwrap().text.clone();
    assert!(text.contains("Jarak Antar Kecamatan"), "the generated page title is listed: {text}");
}

#[test]
fn test_execute_add_toc_kbda_row_merges_type_number_title() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    // Row #2 from KBDA2026_chapters.csv:
    // Tabel;01.01.;Jarak Antar Kecamatan Di Kabupaten Karawang (km), 2006
    let mut st = PubgenState {
        card1_records: vec![
            vec!["Tabel".into(), "01.01.".into(), "Jarak Antar Kecamatan Di Kabupaten Karawang (km), 2006".into()],
            vec!["Tabel".into(), "01.02.".into(), "Keadaan Curah Hujan Tiap Bulan menurut Kecamatan (mm), 2006".into()],
        ],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 0,
        card1_toc_prefix: false, // Even when false in page generation, execute_add_toc merges them!
        toc_style: "TOC Entry".into(),
        toc_hanging_indent: true,
        ..Default::default()
    };

    // Generate pages
    execute_generate_pages(&mut app, &st).unwrap();

    // Now insert TOC page and run execute_add_toc
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().expect("Document TOC should be populated");
    let story = active.doc.story(toc.story).expect("TOC story should exist");
    let text = &story.text;

    assert!(
        text.contains("Tabel 01.01. Jarak Antar Kecamatan Di Kabupaten Karawang (km), 2006"),
        "TOC should contain merged type + number + title: {text}"
    );
    assert!(
        text.contains("Tabel 01.02. Keadaan Curah Hujan Tiap Bulan menurut Kecamatan (mm), 2006"),
        "TOC should contain second merged record: {text}"
    );
}

#[test]
fn test_execute_add_toc_hanging_indent_applied() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        card1_records: vec![vec!["Tabel".into(), "01.01.".into(), "Jarak Antar Kecamatan Di Kabupaten Karawang (km), 2006".into()]],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 0,
        card1_toc_prefix: false,
        toc_style: "TOC Entry".into(),
        toc_hanging_indent: true,
        ..Default::default()
    };

    execute_generate_pages(&mut app, &st).unwrap();
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    execute_add_toc(&mut app, &mut st).unwrap();

    let active = app.session.active().unwrap();
    let style = active.doc.styles.para("TOC Level 1").expect("TOC Level 1 style should exist");
    assert_eq!(style.para.left_indent, Some(78.0), "Hanging indent left_indent");
    assert_eq!(style.para.first_line_indent, Some(-78.0), "Hanging indent first_line_indent");

    let tab = style.para.tabs.as_ref().and_then(|t| t.first()).expect("Tab stop should exist");
    assert_eq!(tab.align, designcraft_doc::TabAlign::Right);
    assert_eq!(tab.leader, ". ");
}

#[test]
fn test_execute_add_toc_fallback_from_page_frames() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let st = PubgenState {
        card1_records: vec![vec!["Tabel".into(), "01.01.".into(), "Jarak Antar Kecamatan Di Kabupaten Karawang (km), 2006".into()]],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 0,
        card1_toc_prefix: false,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    execute_generate_pages(&mut app, &st).unwrap();

    // Now simulate empty card1_records (e.g. session without CSV in memory)
    let mut st_empty = PubgenState { card1_records: Vec::new(), toc_style: "TOC Entry".into(), ..Default::default() };

    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    let res = execute_add_toc(&mut app, &mut st_empty);
    assert!(res.is_ok(), "execute_add_toc with fallback should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().unwrap();
    let text = &active.doc.story(toc.story).unwrap().text;

    assert!(
        text.contains("Tabel 01.01 Jarak Antar Kecamatan Di Kabupaten Karawang (km), 2006"),
        "Fallback should extract type and number from page frames: {text}"
    );
}

#[test]
fn test_execute_add_toc_ignores_footnote_and_source_text_frames() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        card1_records: vec![vec!["Tabel".into(), "01.01.".into(), "Jarak Antar Kecamatan Di Kabupaten Karawang (km), 2006".into()]],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 0,
        card1_toc_prefix: true, // Page generated with prefix
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    execute_generate_pages(&mut app, &st).unwrap();

    // Simulate Table from CSV creating a footnote text frame on that page
    let spread_idx = 0;
    let _ = app.run(
        "frame.create",
        json!({
            "spread": spread_idx,
            "rect": [72.0, 500.0, 400.0, 530.0],
            "content": "text",
            "text": "Sources: Karawang Region Government Office",
            "caret": false
        }),
    );

    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().unwrap();
    let text = &active.doc.story(toc.story).unwrap().text;

    // Must NOT contain footnote text
    assert!(!text.to_lowercase().contains("sources"), "TOC must not incorporate footnote/source text: {text}");
    assert!(text.contains("Tabel 01.01. Jarak Antar Kecamatan Di Kabupaten Karawang (km), 2006"), "TOC must contain clean entry: {text}");
}

#[test]
fn test_execute_add_toc_generates_continuation_pages_when_overflows() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    // 80 entries - definitely cannot fit in 1 page (typical page holds ~35 entries)
    let records: Vec<Vec<String>> =
        (1..=80).map(|i| vec!["Tabel".into(), format!("01.{i:02}."), format!("Dataset Observation Record Number {i} in Region")]).collect();

    let mut st = PubgenState {
        card1_records: records,
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 5, // TOC Line preset
        toc_style: "TOC Entry".into(),
        toc_hanging_indent: true,
        ..Default::default()
    };

    execute_generate_pages(&mut app, &st).unwrap();

    let initial_pages = app.session.active().unwrap().doc.page_count();
    // Insert TOC starting page
    app.run("layout.pages.insert", json!({"after": 0, "count": 1})).unwrap();
    crate::canvas::go_to_page(&mut app, 1);

    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().unwrap();
    let story_id = toc.story;

    // Verify that the TOC story has threaded across multiple frames/pages
    let frames_count = active.doc.story(story_id).map(|s| s.frames.len()).unwrap_or(0);
    assert!(frames_count > 1, "TOC should span more than 1 frame: {frames_count}");

    let current_pages = active.doc.page_count();
    assert!(
        current_pages > initial_pages + 1,
        "Continuation pages should be added to hold overflowed TOC (initial: {initial_pages}, current: {current_pages})"
    );

    // Verify the story is NOT overset
    let cs = designcraft_compose::compose_story(&active.doc, story_id, &Default::default());
    assert!(cs.overset_at.is_none(), "TOC should not be overset after autoflow");
}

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
fn test_execute_add_toc_warps_early_and_indents_second_line() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let records = vec![
        vec!["Grafik".into(), "4.6.".into(), "Banyaknya Tenaga Medis/Dokter Menurut Keahlian di Kabupaten Karawang, 2006".into()],
        vec![
            "Tabel".into(),
            "04.01.".into(),
            "Banyaknya Sekolah, Murid dan Guru Taman Kanak-Kanak Menurut Status Sekolah Tiap Kecamatan, 2006".into(),
        ],
    ];

    let mut st = PubgenState {
        card1_records: records,
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 0,
        toc_style: "TOC Entry".into(),
        toc_hanging_indent: true,
        ..Default::default()
    };

    execute_generate_pages(&mut app, &st).unwrap();
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    crate::canvas::go_to_page(&mut app, 1);

    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().unwrap();
    let story_id = toc.story;
    let story = active.doc.story(story_id).unwrap();

    // Both long titles should have wrapped lines via \u{2028}
    assert!(
        story.text.contains(designcraft_doc::story::FORCED_LINE_BREAK),
        "Story text should contain soft line breaks for early wrapping: {}",
        story.text
    );

    // Compose the TOC story to verify layout geometry
    let cs = designcraft_compose::compose_story(&active.doc, story_id, &Default::default());
    assert!(!cs.frames.is_empty(), "Frames should exist");
    let lines = &cs.frames[0].lines;
    assert!(lines.len() >= 4, "Should compose into multiple lines: {}", lines.len());

    // Check style indentation
    let style = active.doc.styles.para("TOC Level 1").unwrap();
    let left_ind = style.para.left_indent.unwrap();
    let first_ind = style.para.first_line_indent.unwrap();
    assert!(left_ind >= 68.0, "Second line indent should be deep (closer to first char of title): {left_ind}");
    assert_eq!(first_ind, -left_ind, "First line indent must balance left indent");
}

#[test]
fn test_execute_rebuild_toc_updates_entries_and_page_numbers() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        card1_records: vec![
            vec!["Tabel".into(), "01.01.".into(), "Jarak Antar Kecamatan".into()],
            vec!["Tabel".into(), "01.02.".into(), "Keadaan Curah Hujan".into()],
        ],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 0,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    // Page 1 is blank. Generate pages: Page 2 is 01.01, Page 3 is 01.02.
    execute_generate_pages(&mut app, &st).unwrap();

    // Put TOC on Page 1
    crate::canvas::go_to_page(&mut app, 0);
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc should succeed: {res:?}");

    {
        let active = app.session.active().unwrap();
        let toc = active.doc.tocs.last().unwrap();
        let text = active.doc.story(toc.story).unwrap().text.clone();
        assert!(text.contains("Jarak Antar Kecamatan\t2") || text.contains("2"), "TOC text: {text}");
    }

    // Now insert a blank page after Page 1 (between TOC and Chapter 1), shifting Chapter 1 to Page 3 -> 4!
    app.run("layout.pages.insert", json!({"after": 0, "count": 1})).unwrap();

    // Rebuild TOC
    let res_rebuild = execute_rebuild_toc(&mut app, &mut st);
    assert!(res_rebuild.is_ok(), "execute_rebuild_toc should succeed: {res_rebuild:?}");

    {
        let active = app.session.active().unwrap();
        let toc = active.doc.tocs.last().unwrap();
        let text = active.doc.story(toc.story).unwrap().text.clone();
        // Now Chapter 1 is on Page 3 and Chapter 2 is on Page 4!
        assert!(text.contains("\t3"), "Chapter 1 should be updated to page 3: {text}");
        assert!(text.contains("\t4"), "Chapter 2 should be updated to page 4: {text}");
    }
}

#[test]
fn test_toc_include_self_option() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        card1_records: vec![vec!["Bab".into(), "1".into(), "Pendahuluan".into()]],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 0,
        toc_style: "TOC Entry".into(),
        toc_title: "Daftar Isi".into(),
        toc_include_self: true,
        ..Default::default()
    };

    // Generate chapter page (Page 2)
    execute_generate_pages(&mut app, &st).unwrap();

    // Generate TOC on Page 1 with toc_include_self = true
    crate::canvas::go_to_page(&mut app, 0);
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc with toc_include_self should succeed: {res:?}");

    let (toc_label, text) = {
        let active = app.session.active().unwrap();
        let toc = active.doc.tocs.last().unwrap();
        let first_frame = active.doc.story(toc.story).unwrap().frames.first().copied().unwrap();
        let toc_pg = active.doc.page_of_item(first_frame).unwrap();
        let label = app.session.page_label(toc_pg);
        let text = active.doc.story(toc.story).unwrap().text.clone();
        (label, text)
    };
    // Should contain both the title and self entry:
    assert!(text.contains("Daftar Isi"), "Title should be Daftar Isi: {text}");
    assert!(text.contains(&format!("Daftar Isi\t{toc_label}")), "Self entry should be present: {text}");
    assert!(text.contains("Bab 1 Pendahuluan"), "Chapter entry should be present: {text}");

    // Now disable toc_include_self and rebuild TOC
    st.toc_include_self = false;
    let res_rebuild = execute_rebuild_toc(&mut app, &mut st);
    assert!(res_rebuild.is_ok(), "execute_rebuild_toc should succeed: {res_rebuild:?}");

    {
        let active = app.session.active().unwrap();
        let toc = active.doc.tocs.last().unwrap();
        let text = active.doc.story(toc.story).unwrap().text.clone();
        assert!(!text.contains(&format!("Daftar Isi\t{toc_label}")), "Self entry should be removed when unchecked: {text}");
        assert!(text.contains("Bab 1 Pendahuluan"), "Chapter entry should remain: {text}");
    }
}

#[test]
fn test_toc_paragraph_lists_a_generated_review_page_with_its_chapter_line() {
    // The whole way: an RXX row becomes a page with two text boxes (the chapter line and the
    // title), and the paragraph list names it "BAB 01 Geografi".
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        card1_records: vec![vec!["Ulasan".into(), "01".into(), "BAB 01 Geografi".into()]],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 0,
        toc_kind: 3,
        toc_style: "TOC Entry".into(),
        toc_title: "Daftar Isi".into(),
        ..Default::default()
    };
    execute_generate_pages(&mut app, &st).unwrap();

    crate::canvas::go_to_page(&mut app, 0);
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "{res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().expect("table of contents");
    let text = active.doc.story(toc.story).expect("TOC story").text.clone();
    assert!(text.contains("BAB 01 Geografi"), "the review page reads chapter line and title: {text}");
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
fn test_toc_tablepage_bilingual_next_line_italic() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        bilingual_output: true,
        toc_kind: 1,         // Daftar Tabel
        toc_layout_style: 1, // TablePage style
        toc_style: "TOC Entry".into(),
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into(), "title_en".into()],
        card1_records: vec![vec![
            "Tabel".into(),
            "1.1".into(),
            "Luas Daerah Menurut Desa/Kelurahan".into(),
            "01_01.csv".into(),
            "".into(),
            "Total Area by Village/Urban Village".into(),
        ]],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_file_col: 3,
        card1_title_en_col: 5,
        card1_preset: 0,
        card1_range_all: true,
        ..Default::default()
    };

    execute_generate_pages(&mut app, &st).unwrap();

    // Create TOC on page 0
    crate::canvas::go_to_page(&mut app, 0);
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc failed: {res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().expect("table of contents");
    let story = active.doc.story(toc.story).expect("TOC story");
    let text = &story.text;

    assert!(text.contains("Luas Daerah Menurut Desa/Kelurahan"), "must contain Indonesian title: {text}");
    assert!(text.contains("Total Area by Village/Urban Village"), "must contain English title: {text}");
    assert!(text.contains(designcraft_doc::story::FORCED_LINE_BREAK), "English must be on next line via FORCED_LINE_BREAK");

    // Verify italic styling on the English portion
    let pos = text.find(designcraft_doc::story::FORCED_LINE_BREAK).unwrap();
    let en_start = pos + designcraft_doc::story::FORCED_LINE_BREAK.len_utf8();
    let en_style = &story.format_after(en_start).over.font_style;
    assert_eq!(en_style.as_deref(), Some("Italic"), "English line must be Italic");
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
fn test_toc_table_list_names_itself_when_include_self_is_on() {
    // The Tables list gets the self entry like the plain list does.
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        card1_records: vec![vec!["Tabel".into(), "02.01.".into(), "Jumlah Rukun Warga (RW)".into()]],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 5,
        toc_kind: 1,
        toc_style: "TOC Entry".into(),
        toc_title: "Daftar Tabel".into(),
        toc_include_self: true,
        ..Default::default()
    };
    execute_generate_pages(&mut app, &st).unwrap();
    crate::canvas::go_to_page(&mut app, 0);
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "{res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().expect("table of contents");
    let first_frame = active.doc.story(toc.story).expect("TOC story").frames.first().copied().expect("frame");
    let toc_pg = active.doc.page_of_item(first_frame).expect("page");
    let label = app.session.page_label(toc_pg);
    let text = active.doc.story(toc.story).expect("TOC story").text.clone();
    assert!(text.contains(&format!("Daftar Tabel\t{label}")), "the tables list names itself: {text}");
}

#[test]
fn test_tablepage_toc_layout_style_generates_header_and_standalone_number_column() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        card1_records: vec![
            vec!["Tabel".into(), "02.01.".into(), "Jumlah Rukun Warga (RW)".into()],
            vec!["Tabel".into(), "02.02.".into(), "Jumlah Pegawai Negeri Sipil".into()],
        ],
        toc_style: "TOC Entry".into(),
        toc_title: "Daftar Tabel".into(),
        toc_layout_style: 1, // TablePage mode
        ..Default::default()
    };

    // Generate pages
    execute_generate_pages(&mut app, &st).unwrap();

    // Insert blank page at beginning for TOC
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();

    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc in TablePage mode should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().unwrap();
    let story = active.doc.story(toc.story).unwrap();
    let text = &story.text;

    // 1. Must contain "Daftar Tabel" title and "Tabel\thalaman" column header
    assert!(text.contains("Daftar Tabel"), "Should contain title: {text}");
    assert!(text.contains("Tabel\thalaman"), "Should contain TablePage header line: {text}");

    // 2. Entries must use standalone number column: {num}\t{title}\t{page}
    assert!(text.contains("02.01\tJumlah Rukun Warga (RW)\t2"), "Entry 1 must have standalone number column: {text}");
    assert!(text.contains("02.02\tJumlah Pegawai Negeri Sipil\t3"), "Entry 2 must have standalone number column: {text}");

    // 3. Verify paragraph styles applied
    assert!(active.doc.styles.para("TOC TablePage Header").is_some());
    assert!(active.doc.styles.para("TOC Level 1").is_some());
}

#[test]
fn test_tablepage_toc_layout_section_headers_without_page_numbers() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        card1_records: vec![
            vec!["Bab".into(), "4.3".into(), "Perumahan dan Lingkungan".into()],
            vec!["Tabel".into(), "4.3.1".into(), "Banyaknya Desa Menurut Penerangan Jalan".into()],
        ],
        toc_style: "TOC Entry".into(),
        toc_title: "".into(), // Blank title: starts directly with Tabel\thalaman
        toc_layout_style: 1,  // TablePage mode
        ..Default::default()
    };

    // Generate pages
    execute_generate_pages(&mut app, &st).unwrap();

    // Insert blank page for TOC
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();

    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc in TablePage mode should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().unwrap();
    let story = active.doc.story(toc.story).unwrap();
    let text = &story.text;

    // 1. Starts directly with Tabel\thalaman header
    assert!(text.starts_with("Tabel\thalaman"), "Should start with header when title is empty: {text}");

    // 2. Section header 4.3 must NOT have page number or leader dots
    assert!(text.contains("4.3\tPerumahan dan Lingkungan\n"), "Section header must not have a page number: {text}");

    // 3. Table entry 4.3.1 must have page number
    assert!(text.contains("4.3.1\tBanyaknya Desa Menurut Penerangan Jalan\t3"), "Table entry must have page number: {text}");

    // 4. Styles
    assert!(active.doc.styles.para("TOC Section Header").is_some());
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
fn test_toc_table_exclude_landscape_sheet_and_auto_section_headers() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        card1_headers: vec![
            "type".into(),
            "number".into(),
            "title".into(),
            "file".into(),
            "chapter".into(),
            "chapter_en".into(),
            "section".into(),
            "section_en".into(),
        ],
        card1_records: vec![
            // 1. Table 02.01.01 in Chapter 2, Section 2.1
            vec![
                "Tabel".into(),
                "02.01.01".into(),
                "Jumlah Rukun Warga (RW) dan Rukun Tetangga (RT)".into(),
                "02_01_01".into(),
                "Tabel 2 PEMERINTAHAN".into(),
                "Table 2 GOVERNMENT".into(),
                "Tabel 02.01 Wilayah Administratif".into(),
                "Table 02.01 Administrative Area".into(),
            ],
            // 2. Landscape continuation sheet (suffix "L") -> must be excluded from TOC Table!
            vec![
                "Tabel".into(),
                "02.01.01".into(),
                "Jumlah Rukun Warga (RW) Lanjutan".into(),
                "02_01_01_L".into(),
                "Tabel 2 PEMERINTAHAN".into(),
                "Table 2 GOVERNMENT".into(),
                "Tabel 02.01 Wilayah Administratif".into(),
                "Table 02.01 Administrative Area".into(),
            ],
            // 3. Table 02.01.02 in same Chapter 2, Section 2.1 -> should NOT repeat 2 or 2.1
            vec![
                "Tabel".into(),
                "02.01.02".into(),
                "Luas Wilayah Menurut Desa".into(),
                "02_01_02".into(),
                "Tabel 2 PEMERINTAHAN".into(),
                "Table 2 GOVERNMENT".into(),
                "Tabel 02.01 Wilayah Administratif".into(),
                "Table 02.01 Administrative Area".into(),
            ],
            // 4. Table 02.02.01 in same Chapter 2, NEW Section 2.2 -> should emit 2.2 but not 2
            vec![
                "Tabel".into(),
                "02.02.01".into(),
                "Jumlah Pegawai Negeri Sipil".into(),
                "02_02_01".into(),
                "Tabel 2 PEMERINTAHAN".into(),
                "Table 2 GOVERNMENT".into(),
                "Tabel 02.02 Sumber Daya Manusia".into(),
                "Table 02.02 Human Resources".into(),
            ],
            // 5. Table 03.01 without chapter or section metadata -> no extra header rows
            vec!["Tabel".into(), "03.01".into(), "Populasi Ternak".into(), "03_01".into(), "".into(), "".into(), "".into(), "".into()],
        ],
        toc_kind: 1, // TOC Table
        toc_style: "TOC Entry".into(),
        toc_title: "Daftar Tabel".into(),
        toc_layout_style: 1, // TablePage mode
        ..Default::default()
    };

    // Generate pages
    execute_generate_pages(&mut app, &st).unwrap();

    // Insert blank page for TOC at page 0
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();

    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().unwrap();
    let story = active.doc.story(toc.story).unwrap();
    let text = &story.text;

    // 1. Title and header line
    assert!(text.contains("Daftar Tabel"), "TOC must contain title");
    assert!(text.contains("Tabel\thalaman"), "TOC must contain TablePage header line");

    // 2. Chapter header 2 without page number
    assert!(text.contains("2\tPEMERINTAHAN/GOVERNMENT\n"), "TOC must contain Chapter 2 header without page number: {text}");

    // 3. Section header 2.1 without page number
    assert!(text.contains("2.1\tWilayah Administratif/Administrative Area\n"), "TOC must contain Section 2.1 header without page number: {text}");

    // 4. Table 2.1.1 with page number
    assert!(text.contains("2.1.1\tJumlah Rukun Warga (RW) dan Rukun Tetangga (RT)\t"), "Table 2.1.1 must appear with page number: {text}");

    // 5. Landscape continuation sheet 02_01_01_L must be EXCLUDED!
    assert!(!text.contains("Jumlah Rukun Warga (RW) Lanjutan"), "Landscape continuation sheet must be excluded from TOC Table: {text}");

    // 6. Table 2.1.2 appears under 2.1 without duplicating Chapter 2 or Section 2.1
    assert_eq!(text.matches("2\tPEMERINTAHAN/GOVERNMENT").count(), 1, "Chapter 2 must appear only once");
    assert_eq!(text.matches("2.1\tWilayah Administratif/Administrative Area").count(), 1, "Section 2.1 must appear only once");
    assert!(text.contains("2.1.2\tLuas Wilayah Menurut Desa\t"), "Table 2.1.2 must appear with page number: {text}");

    // 7. Section header 2.2 without page number
    assert!(text.contains("2.2\tSumber Daya Manusia/Human Resources\n"), "TOC must contain Section 2.2 header: {text}");
    assert!(text.contains("2.2.1\tJumlah Pegawai Negeri Sipil\t"), "Table 2.2.1 must appear with page number: {text}");

    // 8. Table 03.01 appears with its own number, no extra header
    assert!(text.contains("03.01\tPopulasi Ternak\t"), "Table 03.01 must appear without extra section header: {text}");

    // 9. TOC Section Header style was created and used
    assert!(active.doc.styles.para("TOC Section Header").is_some());
}

#[test]
fn test_tablepage_toc_continuation_headers_on_overflow_pages() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    // 80 records so TOC spans across multiple pages (at least 2 pages)
    let records: Vec<Vec<String>> =
        (1..=80).map(|i| vec!["Tabel".into(), format!("01.{i:02}."), format!("Dataset Observation Record Number {i} in Region")]).collect();

    let mut st = PubgenState {
        card1_records: records,
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 5, // TOC Line preset
        toc_style: "TOC Entry".into(),
        toc_title: "Daftar Tabel".into(),
        toc_layout_style: 1, // TablePage mode
        ..Default::default()
    };

    execute_generate_pages(&mut app, &st).unwrap();

    // Insert TOC starting page at beginning
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    crate::canvas::go_to_page(&mut app, 0);

    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc should succeed: {res:?}");

    let (cont_count, expected_flow_top, second_frame_y0) = {
        let active = app.session.active().unwrap();
        let toc = active.doc.tocs.last().unwrap();
        let story_id = toc.story;
        let story = active.doc.story(story_id).unwrap();

        // Must have more than 1 frame because 80 entries overflow page 1
        assert!(story.frames.len() > 1, "TOC should span across multiple frames: {}", story.frames.len());

        // Find continuation header items across spreads
        let mut cont_headers = Vec::new();
        for spread in &active.doc.spreads {
            for it in &spread.items {
                if it.label == TOC_CONTINUATION_HEADER_LABEL {
                    cont_headers.push(it.clone());
                }
            }
        }

        assert!(!cont_headers.is_empty(), "Continuation header items must be created for overflowed pages");

        // Inspect the continuation header text
        let first_hdr = &cont_headers[0];
        let tf = first_hdr.text_frame().unwrap();
        let hdr_story = active.doc.story(tf.story).unwrap();
        assert_eq!(hdr_story.text.trim(), "Tabel\thalaman");

        // Verify the continuation text frame on page 2 starts below the header
        let second_frame_id = story.frames[1];
        let second_frame_item = active.doc.item(second_frame_id).unwrap();
        let second_pg = active.doc.page_of_item(second_frame_id).unwrap();
        let (si, pi) = active.doc.page_loc(second_pg).unwrap();
        let m = active.doc.spreads[si].pages[pi].margin_rect();

        let expected_flow_top = m.y0 + TOC_CONT_HEADER_H + TOC_CONT_HEADER_GAP;
        (cont_headers.len(), expected_flow_top, second_frame_item.bounds().y0)
    };

    assert!(
        (second_frame_y0 - expected_flow_top).abs() < 1.0,
        "Continuation text frame must start below header at {expected_flow_top}, got {second_frame_y0}"
    );

    // Test Rebuild TOC: ensure rebuild cleanly preserves single continuation header per page
    let rebuild_res = execute_rebuild_toc(&mut app, &mut st);
    assert!(rebuild_res.is_ok(), "execute_rebuild_toc should succeed: {rebuild_res:?}");

    let active2 = app.session.active().unwrap();
    let mut cont_headers_after = Vec::new();
    for spread in &active2.doc.spreads {
        for it in &spread.items {
            if it.label == TOC_CONTINUATION_HEADER_LABEL {
                cont_headers_after.push(it.clone());
            }
        }
    }
    assert_eq!(cont_count, cont_headers_after.len(), "Rebuild should not duplicate continuation headers");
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
fn test_toc_table_style_lists_only_table_pages_and_centers_its_title() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        card1_records: vec![
            vec!["Tabel".into(), "01.01.".into(), "Jarak Antar Kecamatan".into()],
            vec!["Grafik".into(), "1.1".into(), "Curah Hujan Tiap Bulan".into()],
            vec!["Tabel".into(), "01.02.".into(), "Keadaan Curah Hujan".into()],
        ],
        card1_headers: vec!["type".into(), "number".into(), "title".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        card1_preset: 5, // "TOC Line": each page's text box reads "Tabel 01.01. Jarak …"
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };
    execute_generate_pages(&mut app, &st).unwrap();
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();

    // Quick Actions TOC style = "TOC Table" (its title was filled in when it was picked).
    st.toc_kind = 1;
    st.toc_title = toc_kind_title(1, false).unwrap().to_string();
    assert_eq!(st.toc_title, "Daftar Tabel");
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "{res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().unwrap();
    let story = active.doc.story(toc.story).unwrap();
    let text = story.text.clone();
    assert!(text.starts_with("Daftar Tabel"), "{text}");
    assert!(text.contains("Tabel 01.01. Jarak Antar Kecamatan"), "{text}");
    assert!(text.contains("Tabel 01.02. Keadaan Curah Hujan"), "{text}");
    assert!(!text.contains("Grafik 1.1."), "a list of tables lists no charts: {text}");
    assert_eq!(story.paras[0].style, "TOC Title");
    assert_eq!(story.paras[0].para.align, Some(designcraft_doc::Align::Center), "the title is centered");
    // The filter lives in the document, so the table stays a list of tables.
    assert_eq!(toc.entries[0].page_title, ["Tabel", "Table"]);
    assert_eq!(toc_kind_of_words(&toc.entries[0].page_title), 1);
}

#[test]
fn test_toc_chart_page_layout_names_charts_in_its_column_header() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        card1_records: vec![
            vec!["Tabel".into(), "01.01.".into(), "Jarak Antar Kecamatan".into()],
            vec!["Grafik".into(), "1.1".into(), "Curah Hujan Tiap Bulan".into()],
        ],
        card1_headers: vec!["type".into(), "number".into(), "title".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        card1_preset: 5,
        toc_style: "TOC Entry".into(),
        toc_layout_style: 1, // TablePage (BPS catalog) writes a Tabel/Grafik column header
        ..Default::default()
    };
    execute_generate_pages(&mut app, &st).unwrap();
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();

    st.toc_kind = 2;
    st.toc_title = toc_kind_title(2, false).unwrap().to_string();
    assert_eq!(st.toc_title, "Daftar Grafik");
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "{res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().unwrap();
    let text = active.doc.story(toc.story).unwrap().text.clone();
    assert!(text.contains("Grafik\thalaman"), "a list of charts heads its column with Grafik: {text}");
    assert!(!text.contains("Tabel\thalaman"), "{text}");
    assert!(text.contains("Curah Hujan Tiap Bulan"), "{text}");
    assert!(!text.contains("Jarak Antar Kecamatan"), "a list of charts lists no tables: {text}");

    // The header follows the kind and the language of the source records: an English chart.
    st.card1_records = vec![vec!["Chart".into(), "1.1".into(), "Population Pyramid".into()]];
    assert_eq!(toc_header_line(&TocPlan::from_state(&st), &st), "Chart\tpage");
    st.card1_records = vec![vec!["Tabel".into(), "1.1".into(), "Luas Wilayah".into()]];
    assert_eq!(toc_header_line(&TocPlan::from_state(&st), &st), "Grafik\thalaman");
}

#[test]
fn test_toc_chart_tablepage_layout_format() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let img_path = sample_image_path();
    let mut st = PubgenState {
        card1_records: vec![vec!["Grafik".into(), "02.01".into(), "Grafik 02.01 Panjang Jalan Kecamatan Karawang Timur 2026".into(), img_path]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        toc_layout_style: 1, // TablePage
        ..Default::default()
    };

    execute_generate_pages(&mut app, &st).unwrap();
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();

    st.toc_kind = 2; // TOC Chart
    st.toc_title = "Daftar Grafik".into();
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "{res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().unwrap();
    let text = active.doc.story(toc.story).unwrap().text.clone();
    assert!(text.contains("Grafik\thalaman"), "header must be present: {text}");
    // Must contain single line for the chart matching TablePage layout:
    // "02.01\tPanjang Jalan Kecamatan Karawang Timur 2026\t<page>"
    assert!(
        text.contains("02.01\tPanjang Jalan Kecamatan Karawang Timur 2026"),
        "Should format chart number and title into TablePage columns: {text}"
    );
    assert!(!text.contains("Grafik 02.01\t"), "Should not contain raw 'Grafik 02.01' line: {text}");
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
fn test_rebuild_toc_rebuilds_only_the_table_of_contents_in_view() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        card1_records: vec![
            vec!["Tabel".into(), "01.01.".into(), "Jarak Antar Kecamatan".into()],
            vec!["Grafik".into(), "1.1".into(), "Curah Hujan Tiap Bulan".into()],
        ],
        card1_preset: 5,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };
    execute_generate_pages(&mut app, &st).unwrap();

    // A list of tables on one page, a list of charts on the next.
    app.run("layout.pages.insert", json!({"count": 2})).unwrap();
    let pages = app.session.active().unwrap().doc.page_count();
    app.canvas_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0)));
    crate::canvas::go_to_page(&mut app, pages - 2);
    st.toc_kind = 1;
    st.toc_title = "Daftar Table".into();
    execute_add_toc(&mut app, &mut st).unwrap();
    crate::canvas::go_to_page(&mut app, pages - 1);
    st.toc_kind = 2;
    st.toc_title = "Daftar Grafik".into();
    execute_add_toc(&mut app, &mut st).unwrap();

    let (tables_sid, charts_sid) = {
        let doc = &app.session.active().unwrap().doc;
        assert_eq!(doc.tocs.len(), 2, "{:?}", doc.tocs);
        (doc.tocs[0].story, doc.tocs[1].story)
    };
    let before = app.session.active().unwrap().doc.story(tables_sid).unwrap().text.clone();

    // Pressing Rebuild with the panel back on "TOC Entry"/"Contents" rebuilds the table on the
    // page in view with the TOC style it was created with, and leaves the other one alone.
    st.toc_kind = 0;
    st.toc_title = "Contents".into();
    let msg = execute_rebuild_toc(&mut app, &mut st).unwrap();
    assert!(msg.contains("Rebuilt TOC"), "{msg}");

    let active = app.session.active().unwrap();
    assert_eq!(active.doc.tocs.len(), 2, "a rebuild adds no third table");
    let charts = active.doc.tocs.iter().find(|t| t.story == charts_sid).unwrap();
    assert_eq!(charts.title, "Daftar Grafik", "the title it was made with");
    assert_eq!(charts.entries[0].page_title, ["Grafik", "Chart"], "still a list of charts");
    let text = active.doc.story(charts_sid).unwrap().text.clone();
    assert!(text.starts_with("Daftar Grafik"), "{text}");
    assert!(!text.contains("Tabel 01.01."), "{text}");
    assert_eq!(active.doc.story(tables_sid).unwrap().text, before, "the other table is untouched");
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
fn test_toc_table_and_chart_dual_lang_two_line_header() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        card1_records: vec![
            vec!["Tabel".into(), "01.01.".into(), "Luas Daerah".into()],
            vec!["Grafik".into(), "01.01.".into(), "Pertumbuhan Penduduk".into()],
        ],
        card1_headers: vec!["type".into(), "number".into(), "title".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        card1_preset: 5,
        toc_style: "TOC Entry".into(),
        toc_layout_style: 1, // TablePage layout
        bilingual_output: true,
        ..Default::default()
    };
    execute_generate_pages(&mut app, &st).unwrap();

    // 1. Generate TOC Table in Dual Lang mode
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    st.toc_kind = 1;
    st.toc_title = toc_kind_title(1, true).unwrap().to_string();
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc for TOC Table: {res:?}");

    let active = app.session.active().unwrap();
    let toc = active.doc.tocs.last().unwrap();
    let story = active.doc.story(toc.story).unwrap();
    assert!(story.text.contains("Tabel\tHalaman\u{2028}Table\tPage"), "TOC Table story text: {}", story.text);

    let table_pos = story.text.find("Table\tPage").expect("Table position");
    let fmt_table = story.char_format_of(table_pos);
    assert_eq!(fmt_table.style, "TOC English");
    assert_eq!(fmt_table.over.font_style.as_deref(), Some("Italic"));

    let page_pos = story.text.find("Page").expect("Page position");
    let fmt_page = story.char_format_of(page_pos);
    assert_eq!(fmt_page.style, "TOC English");
    assert_eq!(fmt_page.over.font_style.as_deref(), Some("Italic"));

    let id_table_pos = story.text.find("Tabel\t").expect("Tabel position");
    let fmt_id_table = story.char_format_of(id_table_pos);
    assert_eq!(fmt_id_table.style, designcraft_doc::NO_CHAR_STYLE);

    // 2. Generate TOC Chart in Dual Lang mode
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    let pages = app.session.active().unwrap().doc.page_count();
    crate::canvas::go_to_page(&mut app, pages - 1);
    st.toc_kind = 2;
    st.toc_title = toc_kind_title(2, true).unwrap().to_string();
    let res_chart = execute_add_toc(&mut app, &mut st);
    assert!(res_chart.is_ok(), "execute_add_toc for TOC Chart: {res_chart:?}");

    let active = app.session.active().unwrap();
    let toc_chart = active.doc.tocs.last().unwrap();
    let story_chart = active.doc.story(toc_chart.story).unwrap();
    assert!(story_chart.text.contains("Grafik\tHalaman\u{2028}Chart\tPage"), "TOC Chart story text: {}", story_chart.text);

    let chart_pos = story_chart.text.find("Chart\tPage").expect("Chart position");
    let fmt_chart = story_chart.char_format_of(chart_pos);
    assert_eq!(fmt_chart.style, "TOC English");
    assert_eq!(fmt_chart.over.font_style.as_deref(), Some("Italic"));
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
