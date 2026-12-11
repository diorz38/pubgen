#[allow(clippy::wildcard_imports)]
use super::super::testutil::*;
#[allow(clippy::wildcard_imports)]
use super::super::*;
use super::*;
use std::collections::HashMap;

#[test]
fn test_execute_generate_pages() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let initial_pages = app.session.active().unwrap().doc.page_count();

    let st = PubgenState {
        card1_records: vec![
            vec!["Chapter".into(), "1".into(), "Getting Started".into()],
            vec!["Chapter".into(), "2".into(), "Advanced Layouts".into()],
        ],
        card1_headers: vec!["type".into(), "number".into(), "title".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        card1_range_from: 1,
        card1_range_to: 2,
        card1_preset: 0,
        card1_append: true,
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "generate_pages should succeed: {:?}", res);

    let final_pages = app.session.active().unwrap().doc.page_count();
    assert_eq!(final_pages, initial_pages + 2);

    // Verify the 1-row 3-column frames on the newly created spread
    let active = app.session.active().unwrap();
    let spread = active.doc.spreads.last().unwrap();
    assert!(spread.items.len() >= 3, "Expected at least 3 frames on generated spread");
    let items = &spread.items;
    let n = items.len();
    let f1 = &items[n - 3];
    let f2 = &items[n - 2];
    let f3 = &items[n - 1];
    // Same row: y0 and y1 are identical
    assert_eq!(f1.bounds().y0, f2.bounds().y0);
    assert_eq!(f2.bounds().y0, f3.bounds().y0);
    assert_eq!(f1.bounds().y1, f2.bounds().y1);
    // 3 columns: side-by-side from left to right (Col 1: Type < Col 2: Number < Col 3: Title)
    assert!(f1.bounds().x1 < f2.bounds().x0);
    assert!(f2.bounds().x1 < f3.bounds().x0);
    // Col 3 leaves space at the end before margin.x1
    let page_margin = spread.pages.last().unwrap().margin_rect();
    assert!(f3.bounds().x1 < page_margin.x1);

    // Col 1 is right-aligned
    let tf1 = f1.text_frame().expect("f1 should be a text frame");
    let story1 = active.doc.story(tf1.story).expect("story1 should exist");
    assert_eq!(story1.paras[0].para.align, Some(designcraft_doc::Align::Right));
}

#[test]
fn test_execute_generate_pages_separate_textboxes_title_only() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut st = PubgenState {
        card1_records: vec![vec![
            "Tabel".into(),
            "02.01".into(),
            "Jumlah Rukun Warga (RW) dan Rukun Tetangga (RT) Menurut Desa/Kelurahan di Kecamatan Karawang Timur, 2025".into(),
        ]],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_preset: 0,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };
    execute_generate_pages(&mut app, &st).unwrap();

    // Check the 3 text frames created on the generated spread
    {
        let active = app.session.active().unwrap();
        let spread = active.doc.spreads.last().unwrap();
        let items = &spread.items;
        let n = items.len();
        assert!(n >= 3);
        let f1 = items[n - 3].text_frame().unwrap();
        let f2 = items[n - 2].text_frame().unwrap();
        let f3 = items[n - 1].text_frame().unwrap();

        let s1 = active.doc.story(f1.story).unwrap();
        let s2 = active.doc.story(f2.story).unwrap();
        let s3 = active.doc.story(f3.story).unwrap();

        // 1st textbox contains the localized "Tabel"
        assert_eq!(s1.text.trim(), "Tabel");
        // 2nd textbox contains: "02.01" (correct value)
        assert_eq!(s2.text.trim(), "02.01");
        // 3rd textbox contains ONLY title, NOT including type and number!
        assert_eq!(s3.text.trim(), "Jumlah Rukun Warga (RW) dan Rukun Tetangga (RT) Menurut Desa/Kelurahan di Kecamatan Karawang Timur, 2025");
    }

    // When Add TOC is executed, verify the generated TOC entry merges type + number + title:
    app.run("layout.pages.insert", json!({"count": 1})).unwrap();
    let res = execute_add_toc(&mut app, &mut st);
    assert!(res.is_ok(), "execute_add_toc should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let toc_story = active.doc.story(active.doc.tocs.last().unwrap().story).unwrap();
    let clean_text = toc_story.text.replace(designcraft_doc::story::FORCED_LINE_BREAK, " ");
    assert!(
        clean_text.contains("Tabel 02.01 Jumlah Rukun Warga (RW) dan Rukun Tetangga (RT) Menurut Desa/Kelurahan di Kecamatan Karawang Timur, 2025"),
        "TOC should contain merged type + number + title: {}",
        toc_story.text
    );
}

#[test]
fn test_execute_generate_pages_auto_inserts_tables_from_file_col() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let temp_dir = std::env::temp_dir().join("pubgen_auto_insert_test");
    let _ = std::fs::create_dir_all(&temp_dir);

    let cat_path = temp_dir.join("test_catalog.csv");
    let cat_content = "type,number,title,file\n\
                           Tabel,01.01,First Table,tbl_1\n\
                           Tabel,01.02,Second Table,tbl_2\n";
    std::fs::write(&cat_path, cat_content).unwrap();

    let tbl1_path = temp_dir.join("tbl_1.csv");
    let tbl1_content = "Col A,Col B\n10,20\n30,40\n";
    std::fs::write(&tbl1_path, tbl1_content).unwrap();

    let tbl2_path = temp_dir.join("tbl_2.csv");
    let tbl2_content = "Header X,Header Y\nfoo,bar\nbaz,qux\n";
    std::fs::write(&tbl2_path, tbl2_content).unwrap();

    let mut st = PubgenState::default();
    load_card1_csv(&mut st, cat_path.to_str().unwrap());
    st.card1_auto_insert_tables = true;

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages should succeed: {res:?}");
    let msg = res.unwrap();
    assert!(msg.contains("2 pages"), "Message should mention 2 pages: {msg}");
    assert!(msg.contains("2 tables auto-inserted"), "Message should mention 2 tables auto-inserted: {msg}");

    // Cleanup
    let _ = std::fs::remove_file(cat_path);
    let _ = std::fs::remove_file(tbl1_path);
    let _ = std::fs::remove_file(tbl2_path);
    let _ = std::fs::remove_dir(temp_dir);
}

#[test]
fn a_seeded_memory_renders_the_paired_table_header_on_generate() {
    // The plan's English table cells must reach the page a Generate builds: the state
    // starts with the pairing gate off (`translate_with_ai: false`, the default), and
    // `seed_pubgen_state` alone has to arm it from the worksheet's memory.
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let temp_dir = tempfile::tempdir().unwrap();
    let cat_path = temp_dir.path().join("catalog.csv");
    std::fs::write(&cat_path, "type,number,title,file\nTabel,01.01,Produksi Padi,Produksi Padi\n").unwrap();
    std::fs::write(temp_dir.path().join("Produksi Padi.csv"), "Produksi Padi,Jumlah Panen\n150,20\n").unwrap();

    let mut st = PubgenState::default();
    load_card1_csv(&mut st, &cat_path.to_string_lossy());
    st.card1_auto_insert_tables = true;
    assert!(!st.translate_with_ai, "the default generation state must not pair cells");

    let mut tm = pubgen_core::translation::TranslationMemory::default();
    tm.insert(pubgen_core::translation::TmEntry {
        source: "Produksi Padi".into(),
        target: "Rice Production".into(),
        origin: pubgen_core::translation::TmOrigin::Reviewed,
        role: "table_header".into(),
        updated: pubgen_core::translation::now_stamp(),
    });
    super::translate_stage::seed_pubgen_state(&mut st, &tm);
    assert!(st.translate_with_ai, "the seed arms the pairing gate the page generator reads");

    execute_generate_pages(&mut app, &st).expect("generate pages");
    let active = app.session.active().unwrap();
    let mut header: Option<String> = None;
    for story in active.doc.stories.values() {
        for table in story.tables.values() {
            if let Some(cell) = table.cell(0, 0) {
                header = Some(cell.text.text.clone());
            }
        }
    }
    let header = header.expect("the auto-inserted table must exist");
    assert_eq!(header, "Produksi Padi\u{2028}Rice Production", "the memory's English is paired under the Indonesian header");
}

#[test]
fn test_execute_generate_pages_g_sheet_without_title_names_its_rtf_title() {
    // The `GXX` sheets carry no title row, only the RTF link, so the page opens with the
    // RTF's own title line. Word writes that line as direct formatting (bold, caps, centred),
    // not as a `Heading 1`, so the paragraph table of contents has to read the page's heading
    // off how it looks or the page is missing from the list.
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let temp_dir = tempfile::tempdir().unwrap();
    let rtf_path = temp_dir.path().join("G02.rtf");
    let rtf = concat!(
        r"{\rtf1\ansi\deff0{\fonttbl{\f0 Arial;}}{\stylesheet{\s0 Normal;}}",
        r"\pard\plain\s0\qc\b\caps\fs30 DAFTAR SINGKATAN/list of Abbreviation\par",
        r"\pard\plain\s0\fs24 SI : Stasiun Iklim/Climate Station\par}"
    );
    std::fs::write(&rtf_path, rtf.as_bytes()).unwrap();
    let catalog_path = temp_dir.path().join("G02_catalog.csv");
    let escaped = rtf_path.to_string_lossy().replace('"', "\"\"");
    std::fs::write(&catalog_path, format!("type,number,title,file\nG,02,,\"{escaped}\"\n")).unwrap();
    let mut st = PubgenState { card1_range_all: true, ..PubgenState::default() };
    st.card1_preset = 0;
    load_card1_csv(&mut st, &catalog_path.to_string_lossy());
    execute_generate_pages(&mut app, &st).expect("generate pages");

    let active = app.session.active().unwrap();
    let body = active.doc.stories.values().find(|s| s.text.contains("DAFTAR SINGKATAN")).expect("placed RTF");
    assert_eq!(body.paras[0].style, TOC_NARRATIVE_STYLE, "the RTF's title line is the page's title");
    assert_eq!(body.paras[1].style, designcraft_doc::story::BASIC_PARAGRAPH, "the body keeps its own style");
    assert_eq!(body.paras[0].para.align, Some(designcraft_doc::Align::Center), "the title keeps the RTF's centring");

    let plan = TocPlan::from_state(&PubgenState { toc_kind: 3, toc_style: "TOC Entry".into(), ..Default::default() });
    let found = app.session.execute("toc.entries", &json!({"entries": plan.entries_json()})).expect("toc.entries");
    let rows: Vec<(u8, String)> = found
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| (e["level"].as_u64().expect("level") as u8, e["text"].as_str().expect("text").to_string()))
        .collect();
    assert_eq!(rows, [(1, "DAFTAR SINGKATAN/list of Abbreviation".to_string())], "the paragraph list names the page at its own level: {rows:?}");
}

#[test]
fn test_execute_generate_pages_g_sheet_without_title_in_template_mode() {
    // The template flow fills its title slot with the sheet's title: empty for these sheets,
    // so the RTF's own first line is the page's title there too.
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let temp_dir = tempfile::tempdir().unwrap();
    let rtf_path = temp_dir.path().join("G01.rtf");
    let rtf = concat!(
        r"{\rtf1\ansi\deff0{\fonttbl{\f0 Arial;}}{\stylesheet{\s0 Normal;}}",
        r"\pard\plain\s0\qc\b\caps\fs30 Penjelasan Umum/Explanatory Notes\par",
        r"\pard\plain\s0\fs24 The publication covers the regency.\par}"
    );
    std::fs::write(&rtf_path, rtf.as_bytes()).unwrap();
    let catalog_path = temp_dir.path().join("G01_catalog.csv");
    let escaped = rtf_path.to_string_lossy().replace('"', "\"\"");
    std::fs::write(&catalog_path, format!("type,number,title,file\nG,01,,\"{escaped}\"\n")).unwrap();

    let mut st = PubgenState { card1_range_all: true, ..PubgenState::default() };
    st.card1_preset = 6;
    st.card1_template_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/templates/front_matter/001_publication_note.designcraft").into();
    load_card1_csv(&mut st, &catalog_path.to_string_lossy());
    execute_generate_pages(&mut app, &st).expect("generate pages");

    let active = app.session.active().unwrap();
    let body = active.doc.stories.values().find(|s| s.text.contains("Penjelasan Umum")).expect("placed RTF");
    assert_eq!(body.paras[0].style, TOC_NARRATIVE_STYLE, "the RTF's title line is the page's title");

    let plan = TocPlan::from_state(&PubgenState { toc_kind: 3, toc_style: "TOC Entry".into(), ..Default::default() });
    let found = app.session.execute("toc.entries", &json!({"entries": plan.entries_json()})).expect("toc.entries");
    let rows: Vec<(u8, String)> = found
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| (e["level"].as_u64().expect("level") as u8, e["text"].as_str().expect("text").to_string()))
        .collect();
    assert_eq!(rows, [(1, "Penjelasan Umum/Explanatory Notes".to_string())], "the paragraph list names the page: {rows:?}");
}

#[test]
fn test_g_sheet_title_skips_the_issn_line_and_the_book_title() {
    // The compilers' page (a `G` sheet that links only its RTF): a right-aligned ISSN line, a
    // few empty lines, then the page's own title in the largest centred type, with the
    // publication's title set smaller below it. Naming the page after its first paragraph
    // listed the ISSN line; naming it after its largest centred line lists the page.
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let temp_dir = tempfile::tempdir().unwrap();
    let rtf_path = temp_dir.path().join("G00.rtf");
    let rtf = concat!(
        r"{\rtf1\ansi\deff0{\fonttbl{\f0 Arial;}}{\stylesheet{\s0 Normal;}}",
        r"\pard\plain\s0\qr\fs24 ISSN: 2828-7346\par",
        r"\pard\plain\s0\par",
        r"\pard\plain\s0\par",
        r"\pard\plain\s0\par",
        r"\pard\plain\s0\qc\b\fs28 TIM PENYUSUN/COMPILERS\par",
        r"\pard\plain\s0\qc\b\fs22 Kecamatan Karawang Timur Dalam Angka 2025\par",
        r"\pard\plain\s0\qc\fs22 Karawang Timur District in Figures 2025\par}",
    );
    std::fs::write(&rtf_path, rtf.as_bytes()).unwrap();
    let catalog_path = temp_dir.path().join("G00_catalog.csv");
    let escaped = rtf_path.to_string_lossy().replace('"', "\"\"");
    std::fs::write(&catalog_path, format!("type,number,title,file\nG,00,,\"{escaped}\"\n")).unwrap();
    let mut st = PubgenState { card1_range_all: true, ..PubgenState::default() };
    st.card1_preset = 0;
    load_card1_csv(&mut st, &catalog_path.to_string_lossy());
    execute_generate_pages(&mut app, &st).expect("generate pages");

    let active = app.session.active().unwrap();
    let body = active.doc.stories.values().find(|s| s.text.contains("TIM PENYUSUN")).expect("placed RTF");
    let style_of = |needle: &str| {
        let i = body.para_ranges().iter().position(|r| body.text.get(r.clone()).is_some_and(|t| t.contains(needle))).expect("paragraph");
        body.paras[i].style.clone()
    };
    assert_eq!(style_of("TIM PENYUSUN"), TOC_NARRATIVE_STYLE, "the page's title names the page");
    assert_eq!(style_of("ISSN"), designcraft_doc::story::BASIC_PARAGRAPH, "the ISSN line stays out of the list");
    assert_eq!(style_of("Kecamatan Karawang"), designcraft_doc::story::BASIC_PARAGRAPH, "so does the publication's title");

    let plan = TocPlan::from_state(&PubgenState { toc_kind: 3, toc_style: "TOC Entry".into(), ..Default::default() });
    let found = app.session.execute("toc.entries", &json!({"entries": plan.entries_json()})).expect("toc.entries");
    let rows: Vec<(u8, String)> = found
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| (e["level"].as_u64().expect("level") as u8, e["text"].as_str().expect("text").to_string()))
        .collect();
    assert_eq!(rows, [(1, "TIM PENYUSUN/COMPILERS".to_string())], "the paragraph list names the page once, at its own level: {rows:?}");
}

#[test]
fn test_g_sheet_title_skips_an_empty_opening_paragraph() {
    // The explanatory-notes sheet (G01) opens with an empty paragraph and carries its title
    // next: searching for the first non-empty paragraph's look finds the title where taking
    // the very first paragraph found nothing, so the page was missing from the list.
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let temp_dir = tempfile::tempdir().unwrap();
    let rtf_path = temp_dir.path().join("G01.rtf");
    let rtf = concat!(
        r"{\rtf1\ansi\deff0{\fonttbl{\f0 Arial;}}{\stylesheet{\s0 Normal;}}",
        r"\pard\plain\s0\par",
        r"\pard\plain\s0\qc\b\fs30 Penjelasan Umum/Explanatory Notes\par",
        r"\pard\plain\s0\ql\fs24 The publication covers the regency and its subdistricts.\par}",
    );
    std::fs::write(&rtf_path, rtf.as_bytes()).unwrap();
    let catalog_path = temp_dir.path().join("G01_catalog.csv");
    let escaped = rtf_path.to_string_lossy().replace('"', "\"\"");
    std::fs::write(&catalog_path, format!("type,number,title,file\nG,01,,\"{escaped}\"\n")).unwrap();
    let mut st = PubgenState { card1_range_all: true, ..PubgenState::default() };
    st.card1_preset = 0;
    load_card1_csv(&mut st, &catalog_path.to_string_lossy());
    execute_generate_pages(&mut app, &st).expect("generate pages");

    let active = app.session.active().unwrap();
    let body = active.doc.stories.values().find(|s| s.text.contains("Penjelasan Umum")).expect("placed RTF");
    let ranges = body.para_ranges();
    let title = ranges.iter().position(|r| body.text.get(r.clone()).is_some_and(|t| t.contains("Penjelasan Umum"))).expect("title paragraph");
    assert_eq!(body.paras[title].style, TOC_NARRATIVE_STYLE, "the RTF's title line is the page's title");
    assert_eq!(body.paras[0].para.align, None, "the empty opening paragraph keeps its own look");

    let plan = TocPlan::from_state(&PubgenState { toc_kind: 3, toc_style: "TOC Entry".into(), ..Default::default() });
    let found = app.session.execute("toc.entries", &json!({"entries": plan.entries_json()})).expect("toc.entries");
    let rows: Vec<(u8, String)> = found
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| (e["level"].as_u64().expect("level") as u8, e["text"].as_str().expect("text").to_string()))
        .collect();
    assert_eq!(rows, [(1, "Penjelasan Umum/Explanatory Notes".to_string())], "the paragraph list names the page: {rows:?}");
}

#[test]
fn test_execute_generate_pages_note_sheet_title_and_rtf() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let temp_dir = tempfile::tempdir().unwrap();
    let rtf_path = temp_dir.path().join("A02.rtf");
    std::fs::write(&rtf_path, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Hello DesignCraft Note!}"#).unwrap();
    let catalog_path = temp_dir.path().join("A02_catalog.csv");
    let escaped = rtf_path.to_string_lossy().replace('"', "\"\"");
    std::fs::write(&catalog_path, format!("type,number,title,file\nNote,02,Keterangan Publikasi,\"{escaped}\"\n")).unwrap();

    let mut st = PubgenState { card1_range_all: true, ..PubgenState::default() };
    load_card1_csv(&mut st, &catalog_path.to_string_lossy());
    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "generate pages should succeed: {res:?}");

    let active = app.session.active().unwrap();
    assert!(active.doc.page_count() >= 2, "the note gets its own page");

    // The title is a centred Arial text box with a 100 % transparent background.
    let title_story =
        active.doc.stories.values().find(|s| s.text.trim() == "Keterangan Publikasi").unwrap_or_else(|| panic!("note title story should exist"));
    assert_eq!(title_story.paras[0].para.align, Some(designcraft_doc::Align::Center));
    assert!(title_story.chars.iter().all(|run| run.format.over.font_family.as_deref() == Some("Arial")), "title runs should all be Arial");
    let title_item = active
        .doc
        .spreads
        .iter()
        .flat_map(|sp| &sp.items)
        .find(|it| it.text_frame().is_some_and(|tf| tf.story == title_story.id))
        .unwrap_or_else(|| panic!("title frame should exist"));
    assert_eq!(title_item.fill.swatch, "[None]", "title box has no fill");
    assert!(title_item.stroke.is_none(), "title box has no stroke");

    // The RTF note is placed on the same page below the title.
    assert!(active.doc.stories.values().any(|s| s.text.contains("Hello DesignCraft Note!")), "RTF text should be placed on the generated page");
}

#[test]
fn test_kata_pengantar_dynamic_signature_placement() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let margin = designcraft_geom::Rect::new(36.0, 36.0, 559.0, 806.0);
    let (mw, mh) = (margin.x1 - margin.x0, margin.y1 - margin.y0);
    let default_img2_rect = [margin.x1 - mw * 0.244, margin.y0 + mh * 0.354, margin.x1 - mw * 0.044, margin.y0 + mh * 0.464];

    for sample in ["B01.rtf", "B01_en.rtf"] {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        // Place image1 with boundingBox wrap before placing RTF, matching execute_generate_pages
        let img1_rect = [margin.x0, margin.y0 + mh * 0.35, margin.x0 + mw * 0.35, margin.y0 + mh * 0.85];
        let res_img = app.run("frame.create", json!({"spread": 0, "rect": img1_rect, "content": "graphic"})).unwrap();
        let img_fid = res_img.get("id").and_then(Value::as_u64).unwrap();
        let _ = app.run("object.textWrap", json!({"mode": "boundingBox", "offset": 6.0, "ids": [img_fid]}));

        let rtf_rect = [margin.x0, margin.y0 + 50.0, margin.x1, margin.y1];
        let res = app.run("frame.create", json!({"spread": 0, "rect": rtf_rect, "content": "text", "caret": false})).unwrap();
        let fid = res.get("id").and_then(Value::as_u64).unwrap();
        let _ = app.run("selection.set", json!({"ids": [fid]}));

        let mut st = PubgenState::default();
        let rtf_path = format!("{}/../../plan/pubgen/samples/DUAL_LANG/{}", env!("CARGO_MANIFEST_DIR"), sample);
        if std::path::Path::new(&rtf_path).exists() {
            let place_res = execute_page_from_rtf(&mut app, &mut st, &rtf_path);
            assert!(place_res.is_ok(), "execute_page_from_rtf should place {sample}: {place_res:?}");

            harmonize_signatory_block(&mut app, fid, margin);

            let (target_spread, img2_rect) = compute_signature_placement(&app, fid, default_img2_rect, 0, margin);
            assert_eq!(target_spread, 0);

            // The dynamic signature rect must be anchored down near the signatory block at the bottom
            // of the text, significantly lower than the default static position (~308pt).
            assert!(
                img2_rect[1] > default_img2_rect[1] + 50.0,
                "Dynamic signature y0 ({}) should be anchored lower than default ({}) for {sample}",
                img2_rect[1],
                default_img2_rect[1]
            );
            assert!(img2_rect[1] >= margin.y0 && img2_rect[3] <= margin.y1);
            assert!(img2_rect[0] >= margin.x0 && img2_rect[2] <= margin.x1 - 20.0, "Signature must not hug right page edge for {sample}");

            // Verify composed lines: all signatory lines must be well away from the right margin
            // and must share consistent horizontal centering.
            let active = app.session.active().unwrap();
            let sid = story_of_frame(&app, fid).unwrap();
            let cs = designcraft_compose::compose_story(&active.doc, sid, &Default::default());
            let non_empty_lines: Vec<&designcraft_compose::Line> =
                cs.frames.iter().flat_map(|f| &f.lines).filter(|l| l.glyphs.iter().any(|g| g.visible && !g.rendered_char.is_whitespace())).collect();

            assert!(non_empty_lines.len() >= 4, "Too few lines for {sample}: {}", non_empty_lines.len());
            let sig_lines = &non_empty_lines[non_empty_lines.len() - 4..];
            let mut sig_centers = Vec::new();
            for l in sig_lines {
                let min_x = l.glyphs.iter().filter(|g| g.visible && !g.rendered_char.is_whitespace()).map(|g| g.x).fold(f64::INFINITY, f64::min);
                let max_x =
                    l.glyphs.iter().filter(|g| g.visible && !g.rendered_char.is_whitespace()).map(|g| g.x + g.adv).fold(f64::NEG_INFINITY, f64::max);
                assert!(max_x <= margin.x1 - 25.0, "Signatory line max_x ({max_x}) must not be too close to margin.x1 ({}) in {sample}", margin.x1);
                sig_centers.push((min_x + max_x) / 2.0);
            }
            // All signatory lines must share matching center alignment (within 3 points)
            let avg_center: f64 = sig_centers.iter().sum::<f64>() / sig_centers.len() as f64;
            for &c in &sig_centers {
                assert!((c - avg_center).abs() < 3.0, "Signatory line center ({c}) does not match average center ({avg_center}) in {sample}");
            }
        }
    }
}

#[test]
fn test_execute_generate_pages_g_sheet_tags_its_title_for_the_paragraph_toc() {
    // `GXX` sheet rows (front matter such as the compiler page, the explanatory notes or the
    // abbreviations) keep the narrative style on their title, so a paragraph table of contents
    // names them beside the chapter reviews. The template flow tagged its title slot; the
    // preset flow left it plain.
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let temp_dir = tempfile::tempdir().unwrap();
    let rtf_path = temp_dir.path().join("G00.rtf");
    std::fs::write(&rtf_path, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Hello DesignCraft G00 Narrative!}"#).unwrap();
    let catalog_path = temp_dir.path().join("G00_catalog.csv");
    let escaped = rtf_path.to_string_lossy().replace('"', "\"\"");
    std::fs::write(&catalog_path, format!("type,number,title,file\nG,00,TIM PENYUSUN/COMPILERS,\"{escaped}\"\n")).unwrap();
    let mut st = PubgenState { card1_range_all: true, ..PubgenState::default() };
    st.card1_preset = 0;
    load_card1_csv(&mut st, &catalog_path.to_string_lossy());
    execute_generate_pages(&mut app, &st).expect("generate pages");

    let active = app.session.active().unwrap();
    let title_story = active.doc.stories.values().find(|s| s.text.contains("TIM PENYUSUN/COMPILERS")).expect("title story");
    assert_eq!(title_story.paras[0].style, TOC_NARRATIVE_STYLE, "the page title carries the narrative style");

    let plan = TocPlan::from_state(&PubgenState { toc_kind: 3, toc_style: "TOC Entry".into(), ..Default::default() });
    let found = app.session.execute("toc.entries", &json!({"entries": plan.entries_json()})).expect("toc.entries");
    let rows: Vec<(u8, String)> = found
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| (e["level"].as_u64().expect("level") as u8, e["text"].as_str().expect("text").to_string()))
        .collect();
    assert_eq!(rows, [(1, "TIM PENYUSUN/COMPILERS".to_string())], "the paragraph list names the page with its title alone: {rows:?}");
}
#[test]
fn test_execute_generate_pages_note_or_g_sheet_single_row_no_header() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let temp_dir = tempfile::tempdir().unwrap();
    let rtf_path = temp_dir.path().join("G00.rtf");
    std::fs::write(&rtf_path, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Hello DesignCraft G00 Narrative!}"#).unwrap();
    let catalog_path = temp_dir.path().join("G00_catalog.csv");
    let escaped = rtf_path.to_string_lossy().replace('"', "\"\"");
    // Title column is empty (as produced when sheet only has 1 row: file)
    std::fs::write(&catalog_path, format!("type,number,title,file\nNote,00,,\"{escaped}\"\n")).unwrap();

    let mut st = PubgenState { card1_range_all: true, ..PubgenState::default() };
    load_card1_csv(&mut st, &catalog_path.to_string_lossy());
    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "generate pages should succeed: {res:?}");

    let active = app.session.active().unwrap();
    assert!(active.doc.page_count() >= 2, "narrative sheet gets its own page");

    // Verify NO page header story exists
    assert!(
        !active.doc.stories.values().any(|s| s.text.trim() == "Keterangan Publikasi" || s.text.trim() == "Note"),
        "No Page Header story should be created when sheet only had 1 row file"
    );

    // Verify the RTF narrative is placed on the page
    assert!(
        active.doc.stories.values().any(|s| s.text.contains("Hello DesignCraft G00 Narrative!")),
        "RTF text should be placed directly on the page"
    );

    // Verify the RTF frame starts at margin.y0 (not margin.y0 + 64.0)
    let (margin, _) = {
        let sp_idx = active.doc.spreads.len().saturating_sub(1);
        let spread = &active.doc.spreads[sp_idx];
        let page = spread.pages.last().unwrap();
        (page.margin_rect(), sp_idx)
    };
    let rtf_item = active
        .doc
        .spreads
        .last()
        .unwrap()
        .items
        .iter()
        .find(|it| it.text_frame().is_some_and(|tf| active.doc.stories.get(&tf.story).is_some_and(|s| s.text.contains("Hello DesignCraft G00"))))
        .expect("RTF frame should exist");
    let bounds = rtf_item.bounds();
    assert_eq!(bounds.y0, margin.y0, "RTF frame should start at top margin without header offset");
}

#[test]
fn test_execute_generate_cover_text_formatting() {
    for style in 0..=10 {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let st = PubgenState { cover_style: style, ..PubgenState::default() };
        let res = execute_generate_cover(&mut app, &st);
        assert!(res.is_ok(), "Style {style} failed: {res:?}");

        let active = app.session.active().unwrap();
        // Assert that every story on the cover page has styled character runs
        assert!(!active.doc.stories.is_empty(), "Style {style} should create stories");
        for story in active.doc.stories.values() {
            if story.text.is_empty() {
                continue;
            }
            for run in &story.chars {
                assert!(run.format.over.size.is_some(), "Story text '{}' in style {style} must have custom size", story.text);
                assert!(run.format.over.fill.is_some(), "Story text '{}' in style {style} must have custom fill", story.text);
                let fam = run.format.over.font_family.as_deref().unwrap_or_default();
                let st = run.format.over.font_style.as_deref().unwrap_or_default();
                assert!(fam == "Arial" || fam == "Arial Black", "Expected Arial family, got {fam}");
                if story.text.contains("KARAWANG TIMUR")
                    || story.text.contains("KARAWANG\nTIMUR")
                    || story.text == "2026"
                    || story.text == "20"
                    || story.text == "26"
                {
                    assert_eq!(fam, "Arial Black", "Title and Year must use Arial Black in story '{}'", story.text);
                }
                if story.text.contains("BADAN PUSAT STATISTIK") {
                    assert_eq!(fam, "Arial", "Logo text must use Arial");
                    assert_eq!(st, "Bold Italic", "Logo text must use Bold Italic");
                }
            }
        }
    }
}

#[test]
fn test_arial_and_arial_black_resolution() {
    let db = designcraft_fonts::FontDb::with_font_dirs(designcraft_fonts::system_font_dirs());
    let face_arial = db.face("Arial", "Regular");
    println!("face Arial Regular: family='{}' style='{}'", face_arial.family, face_arial.style);
    let face_ariblk = db.face("Arial Black", "Regular");
    println!("face Arial Black Regular: family='{}' style='{}'", face_ariblk.family, face_ariblk.style);
    let face_arial_blk = db.face("Arial", "Black");
    println!("face Arial Black: family='{}' style='{}'", face_arial_blk.family, face_arial_blk.style);
    let face_arial_bi = db.face("Arial", "Bold Italic");
    println!("face Arial Bold Italic: family='{}' style='{}'", face_arial_bi.family, face_arial_bi.style);
}

/// Opt-in evidence for review (`CRAFT_UI_VISUAL_FIXTURES=dir cargo test --features pubgen`): the
/// whole Pubgen panel body in one image, TOC style set to "TOC Table".
#[test]
fn test_execute_generate_pages_ulasan_rtf_layout() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let temp_dir = tempfile::tempdir().unwrap();
    let rtf_path = temp_dir.path().join("ulasan_test.rtf");
    let rtf_content = br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Bab satu ulasan pemerintahan daerah di Karawang Timur.}"#;
    std::fs::write(&rtf_path, rtf_content).unwrap();

    let st = PubgenState {
        card1_records: vec![vec!["Ulasan".into(), "01".into(), "BAB 01 Pemerintahan".into(), rtf_path.to_string_lossy().to_string()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages for Ulasan should succeed: {res:?}");
    let msg = res.unwrap();
    assert!(msg.contains("1 RTF chapter(s) placed"), "Summary should confirm RTF placed: {msg}");

    // Verify items on the generated page (page 1)
    let active = app.session.active().unwrap();
    assert_eq!(active.doc.page_count(), 2, "1 initial page + 1 generated page");

    let (spread_idx, _) = active.doc.page_loc(1).unwrap();
    let spread = &active.doc.spreads[spread_idx];
    let texts: Vec<String> =
        spread.items.iter().filter_map(|it| it.text_frame()).filter_map(|tf| active.doc.story(tf.story)).map(|st| st.text.clone()).collect();

    // Must contain "BAB 01", "Pemerintahan", and the RTF text
    assert!(texts.iter().any(|t| t.contains("BAB 01")), "Page should contain 'BAB 01', found: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("Pemerintahan")), "Page should contain 'Pemerintahan', found: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("Bab satu ulasan pemerintahan")), "Page should contain imported RTF content, found: {texts:?}");
}

#[test]
fn test_bxx_sheet_gets_rxx_page_layout() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let temp_dir = tempfile::tempdir().unwrap();
    let rtf_path = temp_dir.path().join("B01.rtf");
    std::fs::write(&rtf_path, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Kata pengantar untuk laporan ini.}"#).unwrap();

    // `B01` converts as `Ulasan` (see `is_b_sheet`), so its catalog row is the RXX shape.
    let st = PubgenState {
        card1_records: vec![vec!["Ulasan".into(), "01".into(), "Kata Pengantar".into(), rtf_path.to_string_lossy().to_string()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages for a BXX-style Ulasan row should succeed: {res:?}");
    let msg = res.unwrap();
    assert!(msg.contains("1 RTF chapter(s) placed"), "Summary should confirm RTF placed: {msg}");

    let active = app.session.active().unwrap();
    let (spread_idx, _) = active.doc.page_loc(1).unwrap();
    let spread = &active.doc.spreads[spread_idx];
    let stories: Vec<&designcraft_doc::Story> =
        spread.items.iter().filter_map(|it| it.text_frame()).filter_map(|tf| active.doc.story(tf.story)).collect();
    let texts: Vec<&str> = stories.iter().map(|s| s.text.as_str()).collect();

    assert!(!texts.iter().any(|t| t.contains("BAB 01")), "A title without a BAB prefix gets no chapter-number box, found: {texts:?}");
    assert!(texts.iter().any(|t| t.eq_ignore_ascii_case("Kata Pengantar")), "Page should contain 'Kata Pengantar', found: {texts:?}");
    let title_para = stories.iter().find(|s| s.text.contains("KATA PENGANTAR")).and_then(|s| s.paras.first()).expect("the centered title frame");
    assert_eq!(title_para.style, TOC_NARRATIVE_STYLE, "the title frame must carry the narrative style so the paragraph list names the page");
    assert_eq!(title_para.para.align, Some(designcraft_doc::Align::Center), "the front-matter title is centered on the margin");
    assert!(texts.iter().any(|t| t.contains("Kata pengantar untuk laporan ini")), "Page should contain the placed RTF body, found: {texts:?}");
}

#[test]
fn test_bxx_bilingual_dual_spread_and_italics() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let temp_dir = tempfile::tempdir().unwrap();
    let id_rtf = temp_dir.path().join("B01.rtf");
    let en_rtf = temp_dir.path().join("B01_en.rtf");
    std::fs::write(&id_rtf, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Kata pengantar bahasa Indonesia.}"#).unwrap();
    std::fs::write(&en_rtf, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Preface narrative text in English.}"#).unwrap();
    let img1 = sample_image_path();
    let img2 = sample_image_path();

    let st = PubgenState {
        card1_records: vec![vec![
            "Ulasan".into(),
            "01".into(),
            "Kata Pengantar".into(),
            id_rtf.to_string_lossy().to_string(),
            img1,
            img2,
            "Preface".into(),
            en_rtf.to_string_lossy().to_string(),
        ]],
        card1_headers: vec![
            "type".into(),
            "number".into(),
            "title".into(),
            "file".into(),
            "image1".into(),
            "image2".into(),
            "title_en".into(),
            "file_en".into(),
        ],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        bilingual_output: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages for bilingual BXX should succeed: {res:?}");

    let active = app.session.active().unwrap();
    // 1 initial + 1 ID page + 1 EN page
    assert_eq!(active.doc.page_count(), 3);

    // 1. Indonesian page (page 1)
    let (id_si, _) = active.doc.page_loc(1).unwrap();
    let id_spread = &active.doc.spreads[id_si];
    let id_stories: Vec<&designcraft_doc::Story> = id_spread
        .items
        .iter()
        .filter(|it| active.doc.page_of_item(it.id) == Some(1))
        .filter_map(|it| it.text_frame())
        .filter_map(|tf| active.doc.story(tf.story))
        .collect();
    let id_texts: Vec<&str> = id_stories.iter().map(|s| s.text.as_str()).collect();

    assert!(id_texts.iter().any(|t| t.contains("KATA PENGANTAR")), "Indonesian page must contain 'KATA PENGANTAR', found: {id_texts:?}");
    assert!(!id_texts.iter().any(|t| t.contains("PREFACE")), "Indonesian page must NOT contain 'PREFACE', found: {id_texts:?}");
    assert!(!id_texts.iter().any(|t| t.contains("BAB 01")), "Indonesian front matter gets no BAB 01 box, found: {id_texts:?}");
    let id_graphic_frames = id_spread.items.iter().filter(|it| active.doc.page_of_item(it.id) == Some(1) && it.graphic().is_some()).count();
    assert_eq!(id_graphic_frames, 2, "Indonesian page must contain image1 and image2 graphic frames");

    // 2. English page (page 2)
    let (en_si, _) = active.doc.page_loc(2).unwrap();
    let en_spread = &active.doc.spreads[en_si];
    let en_stories: Vec<&designcraft_doc::Story> = en_spread
        .items
        .iter()
        .filter(|it| active.doc.page_of_item(it.id) == Some(2))
        .filter_map(|it| it.text_frame())
        .filter_map(|tf| active.doc.story(tf.story))
        .collect();
    let en_texts: Vec<&str> = en_stories.iter().map(|s| s.text.as_str()).collect();

    assert!(en_texts.iter().any(|t| t.contains("PREFACE")), "English page must contain 'PREFACE', found: {en_texts:?}");
    assert!(!en_texts.iter().any(|t| t.contains("CHAPTER 01")), "English front matter must NOT contain 'CHAPTER 01', found: {en_texts:?}");
    assert!(!en_texts.iter().any(|t| t.contains("KATA PENGANTAR")), "English page must NOT contain 'KATA PENGANTAR', found: {en_texts:?}");
    let en_graphic_frames = en_spread.items.iter().filter(|it| active.doc.page_of_item(it.id) == Some(2) && it.graphic().is_some()).count();
    assert_eq!(en_graphic_frames, 2, "English page must contain image1 and image2 graphic frames");

    // English page text should all be in italic
    for s in &en_stories {
        for run in &s.chars {
            let style = run.format.over.font_style.as_deref().unwrap_or_default();
            assert!(
                style.eq_ignore_ascii_case("italic") || style.eq_ignore_ascii_case("bold italic"),
                "English page text run must be italicized, found style: {style}"
            );
        }
    }
}

#[test]
fn test_execute_generate_pages_grafik_image_layout() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let img_path = sample_image_path();

    let st = PubgenState {
        card1_records: vec![vec!["Grafik".into(), "02.01".into(), "Grafik 02.01 Panjang Jalan Kecamatan Karawang Timur 2026".into(), img_path]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages for Grafik should succeed: {res:?}");
    let msg = res.unwrap();
    assert!(msg.contains("1 chart image(s) placed"), "Summary should confirm chart image placed: {msg}");

    // Verify items on the generated page (page 1)
    let active = app.session.active().unwrap();
    assert_eq!(active.doc.page_count(), 2, "1 initial page + 1 generated page");

    let (spread_idx, _) = active.doc.page_loc(1).unwrap();
    let spread = &active.doc.spreads[spread_idx];

    // 1. Check title text frame
    let texts: Vec<String> =
        spread.items.iter().filter_map(|it| it.text_frame()).filter_map(|tf| active.doc.story(tf.story)).map(|st| st.text.clone()).collect();
    assert!(
        texts.iter().any(|t| t.contains("Grafik 02.01") && t.contains("Panjang Jalan Kecamatan Karawang Timur 2026")),
        "Page must contain centered 2-line title, found: {texts:?}"
    );

    // 2. Check graphic frame placed inside margins
    let graphic_frame = spread.items.iter().find(|it| matches!(it.content, designcraft_doc::Content::Graphic(_)));
    assert!(graphic_frame.is_some(), "Page must contain a placed graphic frame");
}

#[test]
fn test_generate_all_canonical_templates() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let templates_dir = root.join("assets").join("templates");
    let dividers_dir = templates_dir.join("dividers");
    let tables_dir = templates_dir.join("data_tables");
    let front_matter_dir = templates_dir.join("front_matter");

    // Covers are hand-designed in `covers/` (copied from `covers_original/`), so this test
    // only generates the interior templates and never writes over them.
    std::fs::create_dir_all(&dividers_dir).unwrap();
    std::fs::create_dir_all(&tables_dir).unwrap();
    std::fs::create_dir_all(&front_matter_dir).unwrap();

    // 1. Divider
    {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"width": 420.0, "height": 595.0, "pages": 1, "facingPages": false})).unwrap();
        app.run("frame.create", json!({"spread": 0, "rect": [0, 0, 420, 200], "content": "unassigned", "shape": "rectangle"})).unwrap();
        let _ = app.run("object.color", json!({"color": "#122647", "target": "fill"}));
        let _ = app.run("frame.create", json!({"spread": 0, "rect": [36, 60, 348, 40], "content": "text", "text": "BAB 1"}));
        let _ = app.run("frame.create", json!({"spread": 0, "rect": [36, 110, 348, 60], "content": "text", "text": "GEOGRAFI DAN IKLIM"}));
        let _ = app.run("frame.create", json!({"spread": 0, "rect": [36, 230, 348, 320], "content": "text", "text": "Deskripsi pengantar bab..."}));

        let active = app.session.active_mut().unwrap();
        let doc = std::sync::Arc::make_mut(&mut active.doc);
        for sp in &mut doc.spreads {
            let sp = std::sync::Arc::make_mut(sp);
            for it in &mut sp.items {
                let it = std::sync::Arc::make_mut(it);
                if let designcraft_doc::Content::Text(tf) = &it.content
                    && let Some(story) = doc.stories.get(&tf.story)
                {
                    if story.text.contains("BAB 1") {
                        it.label = "#slot:text:chapter_num".to_string();
                    } else if story.text.contains("GEOGRAFI") {
                        it.label = "#slot:text:chapter_title".to_string();
                    } else {
                        it.label = "#slot:story:narrative_body".to_string();
                    }
                }
            }
        }
        let target = dividers_dir.join("001_simple_chapter.designcraft");
        app.run("file.saveAs", json!({"path": target.to_string_lossy()})).unwrap();
    }

    // 2. Data Table
    {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"width": 420.0, "height": 595.0, "pages": 1, "facingPages": false})).unwrap();
        let _ = app.run("frame.create", json!({"spread": 0, "rect": [36, 36, 384, 52], "content": "text", "text": "Tabel 1.1"}));
        let _ = app.run("frame.create", json!({"spread": 0, "rect": [36, 52, 384, 68], "content": "text", "text": "Table 1.1"}));
        let _ = app
            .run("frame.create", json!({"spread": 0, "rect": [36, 70, 384, 90], "content": "text", "text": "Luas Wilayah Menurut Desa/Kelurahan"}));
        let _ = app
            .run("frame.create", json!({"spread": 0, "rect": [36, 90, 384, 110], "content": "text", "text": "Total Area by Village/Urban Village"}));
        let _ = app.run("frame.create", json!({"spread": 0, "rect": [36, 120, 384, 520], "content": "unassigned", "shape": "rectangle"}));
        let _ =
            app.run("frame.create", json!({"spread": 0, "rect": [36, 530, 384, 555], "content": "text", "text": "Sumber: BPS Kabupaten Karawang"}));

        let active = app.session.active_mut().unwrap();
        let doc = std::sync::Arc::make_mut(&mut active.doc);
        for sp in &mut doc.spreads {
            let sp = std::sync::Arc::make_mut(sp);
            for it in &mut sp.items {
                let it = std::sync::Arc::make_mut(it);
                match &it.content {
                    designcraft_doc::Content::Text(tf) => {
                        if let Some(story_arc) = doc.stories.get_mut(&tf.story) {
                            let story = std::sync::Arc::make_mut(story_arc);
                            if story.text.contains("Tabel") {
                                it.label = "#slot:text:table_num".to_string();
                            } else if story.text.contains("Table") {
                                it.label = "#slot:text:table_kind_en".to_string();
                                for r in &mut story.chars {
                                    r.format.over.font_style = Some("Italic".to_string());
                                }
                            } else if story.text.contains("Luas") {
                                it.label = "#slot:text:table_title".to_string();
                            } else if story.text.contains("Total Area") {
                                it.label = "#slot:text:table_title_en".to_string();
                                for r in &mut story.chars {
                                    r.format.over.font_style = Some("Italic".to_string());
                                }
                            } else {
                                it.label = "#slot:text:source".to_string();
                            }
                        }
                    }
                    designcraft_doc::Content::Unassigned | designcraft_doc::Content::Graphic(_) => {
                        it.label = "#slot:table:main".to_string();
                    }
                    _ => {}
                }
            }
        }
        let target = tables_dir.join("001_single_table_standard.designcraft");
        app.run("file.saveAs", json!({"path": target.to_string_lossy()})).unwrap();
    }

    // 3. Publication Note
    {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"width": 420.0, "height": 595.0, "pages": 1, "facingPages": false})).unwrap();
        let _ = app.run("frame.create", json!({"spread": 0, "rect": [36, 50, 348, 40], "content": "text", "text": "KATA PENGANTAR"}));
        let _ = app.run(
            "frame.create",
            json!({"spread": 0, "rect": [36, 110, 348, 440], "content": "text", "text": "Publikasi Kecamatan Karawang Timur Dalam Angka 2026..."}),
        );

        let active = app.session.active_mut().unwrap();
        let doc = std::sync::Arc::make_mut(&mut active.doc);
        for sp in &mut doc.spreads {
            let sp = std::sync::Arc::make_mut(sp);
            for it in &mut sp.items {
                let it = std::sync::Arc::make_mut(it);
                if let designcraft_doc::Content::Text(tf) = &it.content
                    && let Some(story) = doc.stories.get(&tf.story)
                {
                    if story.text.contains("KATA PENGANTAR") {
                        it.label = "#slot:text:title".to_string();
                    } else {
                        it.label = "#slot:story:note_body".to_string();
                    }
                }
            }
        }
        let target = front_matter_dir.join("001_publication_note.designcraft");
        app.run("file.saveAs", json!({"path": target.to_string_lossy()})).unwrap();
    }
}

#[test]
fn test_execute_generate_pages_modular_template_divider() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let temp_dir = tempfile::tempdir().unwrap();
    let rtf_path = temp_dir.path().join("ch1.rtf");
    std::fs::write(&rtf_path, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Ulasan wilayah terinci.}"#).unwrap();

    let st = PubgenState {
        card1_preset: 6,
        card1_records: vec![vec!["Ulasan".into(), "01".into(), "BAB 01 Geografi".into(), rtf_path.to_string_lossy().to_string()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages for modular template divider should succeed: {res:?}");

    let active = app.session.active().unwrap();
    assert_eq!(active.doc.page_count(), 2);
    let (si, pi) = active.doc.page_loc(1).unwrap();
    let pg = &active.doc.spreads[si].pages[pi];
    eprintln!("ULASAN PAGE 1: side={:?}, bounds={:?}, margins={:?}, margin_rect={:?}", pg.side, pg.bounds(), pg.margins, pg.margin_rect());
    for it in &active.doc.spreads[si].items {
        eprintln!("  ITEM: label='{}', bounds={:?}", it.label, it.bounds());
    }

    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("BAB 01")), "Stories should contain BAB 01: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("Geografi")), "Stories should contain Geografi: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("Ulasan wilayah terinci")), "Stories should contain RTF text: {texts:?}");
}

#[test]
fn test_reordered_csv_columns_resolve_by_header() {
    // Columns are found by header name, not fixed position.
    let headers: Vec<String> = ["type", "number", "title", "template", "file", "title_en", "file_en"].into_iter().map(String::from).collect();
    assert_eq!(effective_col(3, &headers, &["file", "filename"], 3), 4, "'file' found past the legacy slot");
    assert_eq!(effective_col(4, &headers, &["template"], 4), 3, "'template' found before the legacy slot");
    // Records set directly (no load_card1_csv): stale default positions re-resolve by name.
    let headers6: Vec<String> = ["type", "number", "title", "file", "template", "file_en"].into_iter().map(String::from).collect();
    assert_eq!(effective_col(6, &headers6, &["file_en", "fileen"], 6), 5, "stale default re-resolves");
    assert_eq!(effective_col(4, &headers6, &["template"], 4), 4, "matching stored column is kept");
    // Missing header reads as absent: MAX (row.get(MAX) is None, i.e. empty text —
    // identical behaviour to reading past the end of the row).
    let headers4: Vec<String> = ["type", "number", "title", "file"].into_iter().map(String::from).collect();
    assert_eq!(effective_col(6, &headers4, &["file_en", "fileen"], 6), usize::MAX);
}

#[test]
fn test_row_template_slots_divider_and_table() {
    let st = PubgenState { bilingual_output: true, ..Default::default() };

    // Divider in Dual Lang: chapter parts + title_en, no table slots.
    let s = row_template_slots("Divider", "02", "BAB 02 PEMERINTAHAN", "CHAPTER 02 GOVERNMENT", "", false, &st);
    assert_eq!(s.text.get("first_word"), Some(&json!("BAB")));
    assert_eq!(s.text.get("chapter_num"), Some(&json!("02")));
    assert_eq!(s.text.get("chapter_title"), Some(&json!("PEMERINTAHAN")));
    assert_eq!(s.text.get("title_en"), Some(&json!("CHAPTER 02 GOVERNMENT")));
    assert!(s.story.is_empty());
    assert_eq!(s.images_resolved + s.rtfs_resolved, 0, "no files on disk to resolve");

    // Divider preface never carries title_en.
    let s = row_template_slots("Divider", "01", "BAB 01 X", "EN X", "", true, &st);
    assert!(s.text.get("title_en").is_none());

    // Table single lang: localized title, no EN slots.
    let single = PubgenState::default();
    let s = row_template_slots("Tabel", "02.01", "Luas Wilayah", "", "", false, &single);
    assert!(s.text.contains_key("table_num"));
    assert_eq!(s.text.get("table_kind_en"), Some(&json!("")));
    assert_eq!(s.text.get("table_title_en"), Some(&json!("")));

    // Table with an EN title: bilingual slots.
    let s = row_template_slots("Tabel", "02.01", "Luas Wilayah", "Area", "", false, &st);
    assert_eq!(s.text.get("table_title"), Some(&json!("Luas Wilayah")));
    assert_eq!(s.text.get("table_title_en"), Some(&json!("Area")));
    assert!(s.text.get("table_kind_en").is_some());
}

#[test]
fn test_effective_col_skips_foreign_fallback() {
    // User's catalog: 7 columns where image1/image2 sit at the legacy
    // title_en/file_en positions. file_en must read as ABSENT, not as image2.
    let headers: Vec<String> = ["type", "number", "title", "file", "template", "image1", "image2"].into_iter().map(String::from).collect();
    assert_eq!(effective_col(6, &headers, &["file_en", "fileen"], 6), usize::MAX);
    assert_eq!(effective_col(5, &headers, &["title_en", "titleen"], 5), usize::MAX);
    // file is found by name at its real position.
    assert_eq!(effective_col(3, &headers, &["file", "filename"], 3), 3);
    // Legacy 7-column layout keeps working.
    let legacy: Vec<String> = ["type", "number", "title", "file", "template", "title_en", "file_en"].into_iter().map(String::from).collect();
    assert_eq!(effective_col(5, &legacy, &["title_en", "titleen"], 5), 5);
    assert_eq!(effective_col(6, &legacy, &["file_en", "fileen"], 6), 6);
}

#[test]
fn test_find_named_column_mapping() {
    let headers = vec!["No".into(), "Judul".into(), "Berkas".into(), "File".into(), "FILE_EN".into()];
    assert_eq!(find_named_col(&headers, &["file", "filename"], 3), 3);
    assert_eq!(find_named_col(&headers, &["file_en", "fileen"], 6), 4);
    assert_eq!(find_named_col(&headers, &["title_en", "titleen"], 5), 5, "missing header keeps legacy position");
    // 'file' must not swallow 'file_en'
    let only_en = vec!["file_en".to_string()];
    assert_eq!(find_named_col(&only_en, &["file", "filename"], 3), 3);
}

#[test]
fn test_execute_generate_pages_modular_template_note() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let temp_dir = tempfile::tempdir().unwrap();
    let rtf_path = temp_dir.path().join("note.rtf");
    std::fs::write(&rtf_path, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Penjelasan teknis publikasi.}"#).unwrap();

    let st = PubgenState {
        card1_preset: 6,
        card1_records: vec![vec!["Note".into(), "".into(), "Keterangan Publikasi".into(), rtf_path.to_string_lossy().to_string()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages for modular template note should succeed: {res:?}");

    let active = app.session.active().unwrap();
    assert_eq!(active.doc.page_count(), 2);

    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("Keterangan Publikasi")), "Stories should contain note title: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("Penjelasan teknis publikasi")), "Stories should contain RTF note body: {texts:?}");
}

#[test]
fn test_execute_generate_pages_modular_template_table() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let temp_dir = tempfile::tempdir().unwrap();
    let csv_path = temp_dir.path().join("table_1_1.csv");
    std::fs::write(&csv_path, "Kecamatan,Luas\nKarawang Barat,30.5\nKarawang Timur,25.2\nTotal,55.7\n").unwrap();

    let st = PubgenState {
        card1_preset: 6,
        card1_records: vec![vec!["Tabel".into(), "1.1".into(), "Luas Wilayah Menurut Kecamatan".into(), csv_path.to_string_lossy().to_string()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        card1_auto_insert_tables: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages for modular template table should succeed: {res:?}");

    let active = app.session.active().unwrap();
    assert_eq!(active.doc.page_count(), 2);

    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("01.01")), "Stories should contain table number: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("Luas Wilayah")), "Stories should contain table title: {texts:?}");

    let has_table = active.doc.stories.values().any(|s| !s.tables.is_empty());
    assert!(has_table, "Document should contain an inserted table");
}

#[test]
fn test_table_bilingual_generation() {
    // 1. Test split_table_title
    let (id, en) = locale::split_table_title("Banyaknya Penduduk / Number of Population");
    assert_eq!(id, "Banyaknya Penduduk");
    assert_eq!(en.as_deref(), Some("Number of Population"));

    let (id_single, en_none) = locale::split_table_title("Banyaknya Penduduk");
    assert_eq!(id_single, "Banyaknya Penduduk");
    assert_eq!(en_none, None);

    // 2. Test Preset 0 bilingual generation
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let st = PubgenState {
        card1_preset: 0,
        bilingual_output: true,
        card1_records: vec![vec!["Tabel".into(), "01.01".into(), "Luas Daerah / Total Area".into(), "".into()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "Bilingual Preset 0 table should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    // Col 1 has Tabel and Table joined by forced line break
    assert!(texts.iter().any(|t| t.contains("Tabel") && t.contains("Table")), "Col 1 should have Tabel and Table: {texts:?}");
    // Col 3 has Luas Daerah and Total Area
    assert!(texts.iter().any(|t| t.contains("Luas Daerah") && t.contains("Total Area")), "Col 3 should have Luas Daerah and Total Area: {texts:?}");

    // 3. Test Modular Template bilingual generation
    let mut app2 = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app2.run("file.new", json!({})).unwrap();

    let mut st2 = st.clone();
    st2.card1_preset = 6;
    let res2 = execute_generate_pages(&mut app2, &st2);
    assert!(res2.is_ok(), "Bilingual Modular table should succeed: {res2:?}");
    let active2 = app2.session.active().unwrap();
    let texts2: Vec<String> = active2.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts2.iter().any(|t| t.contains("Luas Daerah")), "Template should bind table_title: {texts2:?}");
    assert!(texts2.iter().any(|t| t.contains("Total Area")), "Template should bind table_title_en: {texts2:?}");
}

#[test]
fn test_table_sheet_xx_xx_bilingual_header_textboxes() {
    let first_row = vec![
            "Tabel 01.01 Luas Daerah Menurut Desa/Kelurahan di Kecamatan  Karawang Timur / Land Area by Village/Sub-district in East Karawang District, 2025".to_string()
        ];
    let (t, n, title, file) = excel::parse_catalog_entry(&first_row, "01_01");
    assert_eq!(t, "Tabel");
    assert_eq!(n, "01.01");
    assert_eq!(file, "01_01");
    assert_eq!(
        title,
        "Luas Daerah Menurut Desa/Kelurahan di Kecamatan  Karawang Timur / Land Area by Village/Sub-district in East Karawang District, 2025"
    );

    let (id_harmonized, en_harmonized_opt) = excel::split_and_harmonize_table_title(&title, None);
    assert_eq!(id_harmonized, "Luas Daerah Menurut Desa/Kelurahan di Kecamatan  Karawang Timur, 2025");
    assert_eq!(en_harmonized_opt.as_deref(), Some("Land Area by Village/Sub-district in East Karawang District, 2025"));

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let st = PubgenState {
        card1_preset: 0,
        card1_records: vec![vec![t, n, title, file]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "Page generation should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let stories: Vec<_> = active.doc.stories.values().collect();

    // 1. Textbox 1 contains 2 lines: "Tabel\nTable" with "Table" in Italic
    let box1 = stories.iter().find(|s| s.text.contains("Tabel") && s.text.contains("Table")).expect("Textbox 1 found");
    let (p_line1, p_line2) = box1.text.split_once(designcraft_doc::story::FORCED_LINE_BREAK).expect("2 lines in textbox 1");
    assert_eq!(p_line1, "Tabel");
    assert_eq!(p_line2, "Table");

    // 2. Textbox 2 contains XX.XX ("01.01")
    let box2 = stories.iter().find(|s| s.text == "01.01").expect("Textbox 2 found with 01.01");
    assert_eq!(box2.text, "01.01");

    // 3. Textbox 3 contains 2 lines:
    // Line 1: "Luas Daerah Menurut Desa/Kelurahan di Kecamatan  Karawang Timur, 2025"
    // Line 2: "Land Area by Village/Sub-district in East Karawang District, 2025"
    let box3 =
        stories.iter().find(|s| s.text.contains("Luas Daerah Menurut Desa/Kelurahan di Kecamatan  Karawang Timur, 2025")).expect("Textbox 3 found");
    let (t3_line1, t3_line2) = box3.text.split_once(designcraft_doc::story::FORCED_LINE_BREAK).expect("2 lines in textbox 3");
    assert_eq!(t3_line1, "Luas Daerah Menurut Desa/Kelurahan di Kecamatan  Karawang Timur, 2025");
    assert_eq!(t3_line2, "Land Area by Village/Sub-district in East Karawang District, 2025");
}

#[test]
fn test_table_title_translation_resolves_from_unstripped_tm_key() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let mut translations = std::collections::HashMap::new();
    // TM harvested with full prefix
    translations.insert("Tabel 04.04.01 Banyaknya Desa Bencana, 2025".to_string(), "Table 04.04.01 Number of Disaster Villages, 2025".to_string());

    let st = PubgenState {
        card1_preset: 0,
        card1_records: vec![vec!["Tabel".into(), "04.04.01".into(), "Tabel 04.04.01 Banyaknya Desa Bencana, 2025".into(), "04_04_01".into()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        bilingual_output: true,
        translations,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "Page generation should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let stories: Vec<_> = active.doc.stories.values().collect();

    let box3 = stories.iter().find(|s| s.text.contains("Banyaknya Desa Bencana, 2025")).expect("Textbox 3 found");
    let (t3_line1, t3_line2) = box3.text.split_once(designcraft_doc::story::FORCED_LINE_BREAK).expect("2 lines in textbox 3");
    assert_eq!(t3_line1, "Banyaknya Desa Bencana, 2025");
    assert_eq!(t3_line2, "Number of Disaster Villages, 2025");
}

#[test]
fn test_chart_bilingual_parts_and_italics() {
    let title = "Grafik / Chart 02.01 Panjang Jalan / Road Length, 2026";
    let parts = locale::split_chart_title_parts(title);
    assert_eq!(parts.id_kicker, "Grafik");
    assert_eq!(parts.en_kicker.as_deref(), Some("Chart"));
    assert_eq!(parts.number, "02.01");
    assert_eq!(parts.id_subtitle, "Panjang Jalan");
    assert_eq!(parts.en_subtitle.as_deref(), Some("Road Length"));
    assert_eq!(parts.suffix, ", 2026");

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let st = PubgenState {
        card1_preset: 0,
        bilingual_output: true,
        card1_records: vec![vec!["Grafik".into(), "02.01".into(), title.into(), "".into()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "Bilingual chart generation should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let chart_story = active.doc.stories.values().find(|s| s.text.contains("Grafik / Chart")).expect("Chart story must exist");
    assert!(chart_story.text.contains("Grafik / Chart 02.01"), "Line 1 should have kicker and number");
    assert!(chart_story.text.contains("Panjang Jalan / Road Length, 2026"), "Line 2 should have subtitle and suffix");

    // Verify that 'Chart' and 'Road Length' runs have Bold Italic
    let has_italic_chart = chart_story
        .chars
        .iter()
        .any(|r| r.format.over.font_style.as_deref() == Some("Bold Italic") || r.format.over.font_style.as_deref() == Some("Italic"));
    assert!(has_italic_chart, "Chart title must have italicised English parts");
}

#[test]
fn test_chart_bilingual_three_line_title_from_title_en() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let st = PubgenState {
        card1_preset: 0,
        bilingual_output: true,
        card1_records: vec![vec![
            "Grafik".into(),
            "02.01".into(),
            "Panjang Jalan Kecamatan Karawang Timur 2026".into(),
            "".into(),
            "".into(),
            "Chart 02.01 Road Length in East Karawang District, 2025".into(),
        ]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into(), "title_en".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "3-line bilingual chart generation should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let chart_story = active.doc.stories.values().find(|s| s.text.contains("Grafik 02.01")).expect("Chart story must exist");

    // Verify 3 lines separated by FORCED_LINE_BREAK
    let lines: Vec<&str> = chart_story.text.split(designcraft_doc::story::FORCED_LINE_BREAK).collect();
    assert_eq!(lines.len(), 3, "Expected 3 lines, got {:?}", lines);
    assert_eq!(lines[0], "Grafik 02.01");
    assert_eq!(lines[1], "Panjang Jalan Kecamatan Karawang Timur 2026");
    assert_eq!(lines[2], "Chart 02.01 Road Length in East Karawang District, 2025");

    // Verify font styling: Line 1 and Line 2 are Bold 11pt, Line 3 is Italic 9pt
    let en_line_text = "Chart 02.01 Road Length in East Karawang District, 2025";
    let en_start = chart_story.text.find(en_line_text).expect("EN line must be in text");

    let mut curr_offset = 0;
    for run in &chart_story.chars {
        let run_start = curr_offset;
        let run_end = curr_offset + run.len;
        curr_offset = run_end;

        if run_end <= en_start {
            assert_eq!(run.format.over.font_style.as_deref(), Some("Bold"), "Lines 1-2 must be Bold");
            assert_eq!(run.format.over.size, Some(11.0), "Lines 1-2 must be 11pt");
        } else if run_start >= en_start {
            assert_eq!(run.format.over.font_style.as_deref(), Some("Italic"), "Line 3 must be Italic");
            assert_eq!(run.format.over.size, Some(9.0), "Line 3 must be 9pt (smaller font)");
        }
    }
}

#[test]
fn test_resolve_template_path_spec() {
    // Direct template ID resolution from assets/templates/
    let r1 = resolve_template_path_spec("", "001_simple_chapter");
    assert!(r1.is_some(), "Should resolve 001_simple_chapter: {r1:?}");
    assert!(r1.unwrap().contains("001_simple_chapter.designcraft"));

    // Subcategory path resolution
    let r2 = resolve_template_path_spec("", "dividers/001_simple_chapter");
    assert!(r2.is_some(), "Should resolve dividers/001_simple_chapter: {r2:?}");

    // Batik infographic divider resolution
    let r_batik = resolve_template_path_spec("", "002_batik_infographic");
    assert!(r_batik.is_some(), "Should resolve 002_batik_infographic: {r_batik:?}");
    assert!(r_batik.unwrap().contains("002_batik_infographic.designcraft"));

    // Legacy / alias resolution
    let r_legacy1 = resolve_template_path_spec("", "dividers/001_ulasan_chapter");
    assert!(r_legacy1.is_some(), "Should resolve legacy ulasan: {r_legacy1:?}");
    assert!(r_legacy1.unwrap().contains("001_simple_chapter.designcraft"));

    let r_legacy2 = resolve_template_path_spec("", "dividers/special_infographic_divider");
    assert!(r_legacy2.is_some(), "Should resolve special infographic alias: {r_legacy2:?}");
    assert!(r_legacy2.unwrap().contains("002_batik_infographic.designcraft"));

    // Table template resolution
    let r3 = resolve_template_path_spec("", "001_single_table_standard");
    assert!(r3.is_some(), "Should resolve 001_single_table_standard: {r3:?}");

    // Non-existent template returns None
    let r_none = resolve_template_path_spec("", "completely_fake_template_9999");
    assert!(r_none.is_none());
}

#[test]
fn test_execute_generate_pages_with_explicit_template_column() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let temp_dir = tempfile::tempdir().unwrap();
    let rtf_path = temp_dir.path().join("ch2.rtf");
    std::fs::write(&rtf_path, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Ulasan sosial Bab 2.}"#).unwrap();

    // Note: card1_preset is set to 0 (procedural preset), but column 4 explicitly
    // specifies a template. It MUST use the modular template!
    let st = PubgenState {
        card1_preset: 0,
        card1_records: vec![vec![
            "Ulasan".into(),
            "02".into(),
            "BAB 02 Sosial".into(),
            rtf_path.to_string_lossy().to_string(),
            "dividers/001_ulasan_chapter".into(),
        ]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages with explicit template column should succeed: {res:?}");

    let active = app.session.active().unwrap();
    assert_eq!(active.doc.page_count(), 2);

    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("BAB 02")), "Stories should contain BAB 02: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("Sosial")), "Stories should contain Sosial: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("Ulasan sosial Bab 2")), "Stories should contain RTF text: {texts:?}");
}

#[test]
fn test_ulasan_row_with_erroneous_divider_template_places_rtf() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let temp_dir = tempfile::tempdir().unwrap();
    let rtf_path = temp_dir.path().join("ch1.rtf");
    std::fs::write(&rtf_path, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Narasi bab 1 geografi dan iklim.}"#).unwrap();

    // Row has type "Ulasan", but template explicitly says "dividers/special_infographic_divider"
    // (e.g. from an Excel sheet where the user specified a divider style).
    // It MUST NOT render as a Batik Infographic divider, and MUST place the RTF text!
    let st = PubgenState {
        card1_preset: 0,
        card1_records: vec![vec![
            "Ulasan".into(),
            "01".into(),
            "BAB 01 Geografi".into(),
            rtf_path.to_string_lossy().to_string(),
            "dividers/special_infographic_divider".into(),
        ]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("Narasi bab 1 geografi")), "Ulasan RTF must be placed into the document: {texts:?}");
}

#[test]
fn test_procedural_divider_art_fallback() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    // Simulate DIV sheet row without template on disk (e.g. portable app release)
    let st = PubgenState {
        card1_preset: 0,
        card1_records: vec![vec![
            "Divider".into(),
            "01".into(),
            "BAB 01 Geografi".into(),
            "".into(),
            "dividers/special_infographic_divider".into(),
            "Chapter 01 Geography".into(),
        ]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into(), "title_en".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_title_en_col: 5,
        card1_range_all: true,
        bilingual_output: true,
        cover_color_primary: "#0284c7".into(),
        cover_color_accent: "#f59e0b".into(),
        cover_color_dark: "#1e293b".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages should generate procedural divider: {res:?}");

    let active = app.session.active().unwrap();
    // Page 1 is initial, Page 2 is procedural divider
    assert_eq!(active.doc.page_count(), 2);

    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("01")), "Stories should contain chapter num 01: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("BAB")), "Stories should contain prefix BAB: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("Geografi")), "Stories should contain title Geografi: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("Chapter 01 Geography")), "Stories should contain title_en: {texts:?}");
}

#[test]
fn test_execute_generate_pages_divider_with_002_template() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let img_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plan/pubgen/samples/infografik_01.png");

    let st = PubgenState {
        card1_preset: 0,
        card1_records: vec![vec!["Divider".into(), "02".into(), "BAB 02 PEMERINTAHAN".into(), img_path.into(), "002".into()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages for divider should succeed: {res:?}");

    let active = app.session.active().unwrap();
    assert_eq!(active.doc.page_count(), 2);

    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    // 3 textbox values from col title:
    // first_word replacing "BAB" -> "BAB"
    assert!(texts.iter().any(|t| t.contains("BAB")), "Stories should contain BAB: {texts:?}");
    // digit number replacing "01" -> "02"
    assert!(texts.iter().any(|t| t.contains("02")), "Stories should contain 02: {texts:?}");
    // rest of text replacing "Geografi" -> "PEMERINTAHAN"
    assert!(texts.iter().any(|t| t.contains("PEMERINTAHAN")), "Stories should contain PEMERINTAHAN: {texts:?}");

    // Shape with color #e5007e has image placed into it
    let has_image = active.doc.spreads.iter().flat_map(|sp| &sp.items).any(|it| matches!(it.content, designcraft_doc::Content::Graphic(_)));
    assert!(has_image, "Divider page should contain placed image");

    // Verify page geometry is full A4 (210 x 297 mm)
    let last_sp = active.doc.spreads.last().unwrap();
    let last_p = last_sp.pages.last().unwrap();
    assert!((last_p.width - 595.27559).abs() < 0.1, "Divider page should be full A4 width 595.28: {}", last_p.width);
    assert!((last_p.height - 841.88976).abs() < 0.1, "Divider page should be full A4 height 841.89: {}", last_p.height);

    // Verify image fits frame with fitContentToFrame
    let img_item = last_sp.items.iter().find(|it| it.label.contains("image")).unwrap();
    if let designcraft_doc::Content::Graphic(g) = &img_item.content {
        let placed_rect = g.xf.transform_rect_bbox(designcraft_geom::Rect::new(0.0, 0.0, g.size.0, g.size.1));
        let placed_w = placed_rect.width();
        let placed_h = placed_rect.height();
        let frame_bounds = img_item.inner_bounds();
        assert!(
            (placed_w - frame_bounds.width()).abs() <= 1.0,
            "Placed width {} must match frame {} for fitContentToFrame",
            placed_w,
            frame_bounds.width()
        );
        assert!(
            (placed_h - frame_bounds.height()).abs() <= 1.0,
            "Placed height {} must match frame {} for fitContentToFrame",
            placed_h,
            frame_bounds.height()
        );
    }

    // Verify divider page adjusts to Page Size (margins == 0.0)
    assert_eq!(last_p.margins.top, 0.0, "Divider page margins must be 0 (Page Size)");
    assert_eq!(last_p.margins.bottom, 0.0, "Divider page margins must be 0 (Page Size)");
    assert_eq!(last_p.margins.inside, 0.0, "Divider page margins must be 0 (Page Size)");
    assert_eq!(last_p.margins.outside, 0.0, "Divider page margins must be 0 (Page Size)");

    let mut renderer = designcraft_render::Renderer::new();
    let cache = designcraft_compose::Cache::new();
    let opts = designcraft_render::RenderOptions::default();
    let rendered = renderer.render_page(&active.doc, &cache, 1, 1.0, false, &opts);
    assert!(rendered.is_some(), "Divider page should render cleanly without panic");
}

#[test]
fn test_content_pages_adjust_to_page_margins_while_cover_and_div_adjust_to_page_size() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let st = PubgenState {
        card1_preset: 0,
        card1_records: vec![
            vec!["COVER".into(), "".into(), "PUBLICATION COVER".into(), "".into(), "".into()],
            vec!["Note".into(), "".into(), "CATATAN TEKNIS".into(), "".into(), "".into()],
            vec!["DIV".into(), "01".into(), "BAB 01".into(), "".into(), "".into()],
            vec!["DIV01".into(), "01".into(), "BAB 01".into(), "".into(), "".into()],
            vec!["DIV1".into(), "02".into(), "BAB 02".into(), "".into(), "".into()],
            vec!["Tabel".into(), "1.1".into(), "Luas Wilayah".into(), "".into(), "".into()],
        ],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    // Set document margins (e.g. 54 pt ~ 19mm)
    let _ = execute_set_page_margins(&mut app);

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages should succeed: {res:?}");

    let active = app.session.active().unwrap();
    // Spreads / pages: Page 0 is initial blank, then 6 added pages -> total 7 pages
    assert_eq!(active.doc.page_count(), 7);

    const PT_PER_MM: f64 = 72.0 / 25.4;
    let expected_top = 20.20 * PT_PER_MM;

    // Page 1: COVER -> margins should be 0.0 (adjust to Page Size)
    let (sp1_idx, p1_idx) = active.doc.page_loc(1).unwrap();
    let p1 = &active.doc.spreads[sp1_idx].pages[p1_idx];
    assert_eq!(p1.margins.top, 0.0, "COVER page margins must be 0 (Page Size)");

    // Page 2: Note -> margins should be custom doc_margins (adjust to Page Margin)
    let (sp2_idx, p2_idx) = active.doc.page_loc(2).unwrap();
    let p2 = &active.doc.spreads[sp2_idx].pages[p2_idx];
    assert!(
        (p2.margins.top - expected_top).abs() < 0.01,
        "Note content page must retain custom doc margins (expected {expected_top}, got {})",
        p2.margins.top
    );
    let p2_m = p2.margin_rect();
    // Check that items on page 2 are inside margins
    let sp2 = &active.doc.spreads[sp2_idx];
    for it in &sp2.items {
        let ib = it.bounds();
        if ib.x0 >= p2.bounds().x0 && ib.x1 <= p2.bounds().x1 {
            assert!(ib.x0 >= p2_m.x0 - 1.0, "Item left {} must align with margin {}", ib.x0, p2_m.x0);
            assert!(ib.y0 >= p2_m.y0 - 1.0, "Item top {} must align with margin {}", ib.y0, p2_m.y0);
            assert!(ib.x1 <= p2_m.x1 + 1.0, "Item right {} must not exceed margin {}", ib.x1, p2_m.x1);
        }
    }

    // Page 3: DIV -> margins should be 0.0 (adjust to Page Size)
    let (sp3_idx, p3_idx) = active.doc.page_loc(3).unwrap();
    let p3 = &active.doc.spreads[sp3_idx].pages[p3_idx];
    assert_eq!(p3.margins.top, 0.0, "DIV page margins must be 0 (Page Size)");

    // Page 4: DIV01 -> margins should be 0.0 (adjust to Page Size)
    let (sp4_idx, p4_idx) = active.doc.page_loc(4).unwrap();
    let p4 = &active.doc.spreads[sp4_idx].pages[p4_idx];
    assert_eq!(p4.margins.top, 0.0, "DIV01 page margins must be 0 (Page Size)");

    // Page 5: DIV1 -> margins should be 0.0 (adjust to Page Size)
    let (sp5_idx, p5_idx) = active.doc.page_loc(5).unwrap();
    let p5 = &active.doc.spreads[sp5_idx].pages[p5_idx];
    assert_eq!(p5.margins.top, 0.0, "DIV1 page margins must be 0 (Page Size)");

    // Page 6: Tabel -> margins should be custom doc_margins (adjust to Page Margin)
    let (sp6_idx, p6_idx) = active.doc.page_loc(6).unwrap();
    let p6 = &active.doc.spreads[sp6_idx].pages[p6_idx];
    assert!(
        (p6.margins.top - expected_top).abs() < 0.01,
        "Tabel content page must retain custom doc margins (expected {expected_top}, got {})",
        p6.margins.top
    );
    let p6_m = p6.margin_rect();
    let sp6 = &active.doc.spreads[sp6_idx];
    for it in &sp6.items {
        let ib = it.bounds();
        if ib.x0 >= p6.bounds().x0 && ib.x1 <= p6.bounds().x1 {
            assert!(ib.x0 >= p6_m.x0 - 1.0, "Header/table item left {} must align with margin {}", ib.x0, p6_m.x0);
            assert!(ib.y0 >= p6_m.y0 - 1.0, "Header/table item top {} must align with margin {}", ib.y0, p6_m.y0);
            assert!(ib.x1 <= p6_m.x1 + 1.0, "Header/table item right {} must not exceed margin {}", ib.x1, p6_m.x1);
        }
    }
}

#[test]
fn test_custom_page_margins_from_margins_and_columns_applied_to_content() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    // User sets custom margins via layout.marginsAndColumns (e.g. top: 48, bottom: 50, inside: 60, outside: 40)
    app.run(
        "layout.marginsAndColumns",
        json!({
            "margins": {
                "top": 48.0,
                "bottom": 50.0,
                "inside": 60.0,
                "outside": 40.0
            }
        }),
    )
    .unwrap();

    let st = PubgenState {
        card1_preset: 0,
        card1_records: vec![vec!["Tabel".into(), "01.01".into(), "Data Penduduk".into(), "".into(), "".into()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let (si, pi) = active.doc.page_loc(1).unwrap();
    let page = &active.doc.spreads[si].pages[pi];
    assert_eq!(page.margins.top, 48.0);
    assert_eq!(page.margins.bottom, 50.0);
    assert_eq!(page.margins.inside, 60.0);
    assert_eq!(page.margins.outside, 40.0);

    let m = page.margin_rect();
    let sp = &active.doc.spreads[si];
    for it in &sp.items {
        let ib = it.bounds();
        if ib.x0 >= page.bounds().x0 && ib.x1 <= page.bounds().x1 {
            assert!(ib.x0 >= m.x0 - 1.0, "Item left {} must align with margin {}", ib.x0, m.x0);
            assert!(ib.y0 >= m.y0 - 1.0, "Item top {} must align with margin {}", ib.y0, m.y0);
            assert!(ib.x1 <= m.x1 + 1.0, "Item right {} must not exceed margin {}", ib.x1, m.x1);
        }
    }
}

#[test]
fn test_divider_bilingual_slots() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let st = PubgenState {
        card1_preset: 0,
        bilingual_output: true,
        card1_records: vec![vec!["Divider".into(), "01".into(), "BAB 01 GEOGRAFI".into(), "".into(), "002".into(), "GEOGRAPHY AND CLIMATE".into()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into(), "title_en".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages for bilingual divider should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("GEOGRAFI")), "Stories should contain Indonesian title GEOGRAFI: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("GEOGRAPHY AND CLIMATE")), "Stories should contain English title: {texts:?}");

    // Dual Lang Mode: the title_en textbox is 22 pt italic, black stroke behind the fill.
    let en_story = active.doc.stories.values().find(|s| s.text.contains("GEOGRAPHY AND CLIMATE")).expect("EN title story exists");
    assert!(!en_story.chars.is_empty(), "EN title story has runs");
    for run in &en_story.chars {
        assert_eq!(run.format.over.size, Some(22.0), "title_en run size: {run:?}");
        assert_eq!(run.format.over.font_style.as_deref(), Some("Italic"), "title_en run style: {run:?}");
        assert_eq!(run.format.over.stroke.as_deref(), Some("[Black]"), "title_en run stroke: {run:?}");
        assert_eq!(run.format.over.stroke_behind_fill, Some(true), "title_en stroke behind fill: {run:?}");
    }
}

#[test]
fn test_ulasan_dual_spread() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let dir = std::env::temp_dir().join(format!("designcraft_pubgen_dual_ulasan_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let id_rtf = dir.join("R01_id.rtf");
    let en_rtf = dir.join("R01_en.rtf");
    std::fs::write(&id_rtf, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Ulasan wilayah Indonesia.}"#).unwrap();
    std::fs::write(&en_rtf, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 CHAPTER 01 GEOGRAPHY\par Narrative review in English.}"#).unwrap();

    let st = PubgenState {
        card1_preset: 6,
        bilingual_output: true,
        card1_records: vec![vec![
            "Ulasan".into(),
            "01".into(),
            "BAB 01 Geografi".into(),
            id_rtf.to_string_lossy().to_string(),
            "".into(),
            en_rtf.to_string_lossy().to_string(),
        ]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into(), "file_en".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages for dual Ulasan should succeed: {res:?}");

    let active = app.session.active().unwrap();
    // Initial page (1) + Spread 1 (1) + Spread 2 (1) = 3 pages
    assert_eq!(active.doc.page_count(), 3, "Should generate two spreads for dual Ulasan");

    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("Ulasan wilayah Indonesia")), "Should contain ID RTF body: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("Narrative review in English")), "Should contain EN RTF body: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("GEOGRAPHY")), "Should contain derived EN chapter title: {texts:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_ai_translated_body_drives_the_en_spread_without_file_en() {
    // The user's report: reviews-only AI run reaches 100%, but the R01 page shows
    // Indonesian only — the English spread never appears. With the translations map
    // filled (as the worker leaves it) and no file_en, the spread must still come.
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let dir = std::env::temp_dir().join(format!("designcraft_pubgen_ai_ulasan_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let id_rtf = dir.join("R01_id.rtf");
    std::fs::write(&id_rtf, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Ulasan wilayah Indonesia."#).unwrap();

    let mut st = PubgenState {
        card1_preset: 6,
        bilingual_output: true,
        translate_with_ai: true,
        card1_records: vec![vec!["Ulasan".into(), "01".into(), "BAB 01 Geografi".into(), id_rtf.to_string_lossy().to_string(), "".into(), "".into()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into(), "file_en".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        translations: HashMap::from([("Ulasan wilayah Indonesia.".to_string(), "Indonesian region review.".to_string())]),
        ..Default::default()
    };

    // The temp RTF the panel writes from the translated paragraphs.
    let en_rtf = ai::translated_body_rtf(&st, id_rtf.to_string_lossy().as_ref());
    assert!(en_rtf.is_some(), "translated body RTF should be written from the map");
    let en_rtf = en_rtf.expect("checked");
    let en_text = std::fs::read_to_string(&en_rtf).expect("temp rtf readable");
    assert!(en_text.contains("Indonesian region review"), "{en_text}");

    // Point the record's file_en column at the temp RTF, exactly as the spread gate does.
    st.card1_records[0][5] = en_rtf.to_string_lossy().to_string();

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "generate should succeed: {res:?}");

    let active = app.session.active().unwrap();
    assert_eq!(active.doc.page_count(), 3, "ID spread + EN spread expected");
    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("Indonesian region review")), "EN body placed: {texts:?}");

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(&en_rtf);
}

#[test]
fn test_rxx_bilingual_dual_column_layout() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let dir = std::env::temp_dir().join(format!("pubgen_rxx_test_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let id_rtf = dir.join("R01.rtf");
    let en_rtf = dir.join("R01_en.rtf");
    std::fs::write(&id_rtf, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Kecamatan Karawang Timur merupakan bagian tak terpisahkan.}"#)
        .unwrap();
    std::fs::write(&en_rtf, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 East Karawang District is an integral part of Karawang.}"#)
        .unwrap();

    let st = PubgenState {
        card1_preset: 0,
        bilingual_output: true,
        card1_records: vec![vec![
            "Ulasan".into(),
            "01".into(),
            "Bab 01 Geografi".into(),
            id_rtf.to_string_lossy().to_string(),
            "".into(),
            "Chapter 01 Geography".into(),
            en_rtf.to_string_lossy().to_string(),
        ]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into(), "title_en".into(), "file_en".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages for RXX bilingual should succeed: {res:?}");

    let active = app.session.active().unwrap();
    // Page 1 created (plus initial page 0 = 2 pages)
    assert_eq!(active.doc.page_count(), 2);

    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("BAB 01")), "Should contain Line 1 header 'BAB 01': {texts:?}");
    assert!(texts.iter().any(|t| t.contains("Geografi")), "Should contain Line 2 header 'Geografi': {texts:?}");
    assert!(texts.iter().any(|t| t.contains("Chapter 01 Geography")), "Should contain Line 3 header 'Chapter 01 Geography': {texts:?}");
    assert!(texts.iter().any(|t| t.contains("Kecamatan Karawang Timur")), "Should contain Indonesian body text: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("East Karawang District")), "Should contain English body text: {texts:?}");

    // Verify side-by-side layout: left frame and right frame
    let (si, pi) = active.doc.page_loc(1).unwrap();
    let sp = &active.doc.spreads[si];
    let pg = &sp.pages[pi];
    let margin = pg.margin_rect();

    let mut left_found = false;
    let mut right_found = false;
    let mut en_story_id = None;
    let mut id_story_id = None;

    for it in &sp.items {
        if let Some(tf) = it.text_frame()
            && let Some(story) = active.doc.stories.get(&tf.story)
        {
            let b = it.bounds();
            if story.text.contains("Kecamatan Karawang Timur") {
                left_found = true;
                id_story_id = Some(tf.story);
                // Left column starts at margin.x0
                assert!((b.x0 - margin.x0).abs() < 2.0, "Left frame x0 ({}) should align with margin.x0 ({})", b.x0, margin.x0);
                assert!(b.x1 < margin.x1 - 50.0, "Left frame x1 ({}) should be ~half width", b.x1);
            } else if story.text.contains("East Karawang District") {
                right_found = true;
                en_story_id = Some(tf.story);
                // Right column ends at margin.x1
                assert!((b.x1 - margin.x1).abs() < 2.0, "Right frame x1 ({}) should align with margin.x1 ({})", b.x1, margin.x1);
                assert!(b.x0 > margin.x0 + 50.0, "Right frame x0 ({}) should start past center", b.x0);
            }
        }
    }

    assert!(left_found, "Should find left column Indonesian text frame");
    assert!(right_found, "Should find right column English text frame");

    // Verify font styling: English text is Italic, Indonesian text is upright
    let en_story = active.doc.stories.get(&en_story_id.unwrap()).unwrap();
    assert!(!en_story.chars.is_empty());
    for run in &en_story.chars {
        let style = run.format.over.font_style.as_deref().unwrap_or("Regular");
        assert!(
            style.eq_ignore_ascii_case("italic") || style.eq_ignore_ascii_case("bold italic"),
            "All English story runs should be italic, got: {style}"
        );
    }

    let id_story = active.doc.stories.get(&id_story_id.unwrap()).unwrap();
    assert!(!id_story.chars.is_empty());
    for run in &id_story.chars {
        let style = run.format.over.font_style.as_deref().unwrap_or("Regular");
        assert!(!style.eq_ignore_ascii_case("italic"), "Indonesian story runs should NOT be converted to italic, got: {style}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn en_body_untranslated_flags_a_copied_body() {
    assert!(en_body_untranslated("Ulasan wilayah.", " ulasan   WILAYAH. "));
    assert!(!en_body_untranslated("Ulasan wilayah.", "Region review."));
    assert!(!en_body_untranslated("", ""));
    // A `file_en` naming the same file as `file` is not a separate English RTF.
    assert!(file_en_same_as_file("dir/R03.rtf", "R03.rtf"));
    assert!(file_en_same_as_file("dir/R03.rtf", "DIR\\R03.rtf"));
    assert!(!file_en_same_as_file("dir/R03.rtf", "dir/R03_en.rtf"));
}

#[test]
fn copied_english_column_is_flagged_then_replaced_by_ai() {
    // Blank `file_en` (and no `_en.rtf` sibling): the generator copies the Indonesian body into
    // the English column to keep the dual-language layout intact. That copy must be flagged, and
    // once the translation exists the flagged column must be replaced by the English text.
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let dir = std::env::temp_dir().join(format!("pubgen_en_flag_test_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let id_rtf = dir.join("R01.rtf");
    let id_body = "Kecamatan Karawang Timur merupakan bagian tak terpisahkan.";
    std::fs::write(&id_rtf, format!(r"{{\rtf1\ansi\deff0 {{\fonttbl {{\f0 Arial;}}}}\f0\fs24 {id_body}}}")).unwrap();

    let mut st = PubgenState {
        card1_preset: 0,
        bilingual_output: true,
        card1_records: vec![vec![
            "Ulasan".into(),
            "01".into(),
            "Bab 01 Geografi".into(),
            id_rtf.to_string_lossy().to_string(),
            "".into(),
            "Chapter 01 Geography".into(),
            "".into(),
        ]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into(), "title_en".into(), "file_en".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let msg = execute_generate_pages(&mut app, &st).expect("generate should succeed");
    assert!(msg.contains("run Translate Review"), "the summary must point at the fix: {msg}");

    let found = {
        let active = app.session.active().expect("active session");
        let mut found = None;
        for sp in active.doc.spreads.iter() {
            for it in &sp.items {
                if it.label == PUBGEN_EN_UNTRANSLATED_LABEL {
                    found = active.doc.page_of_item(it.id).map(|p| (it.id.0, p));
                }
            }
        }
        found
    };
    let (en_fid, page_idx) = found.expect("the copied English column must be flagged");

    let en_text = |app: &DesignApp| -> String {
        let active = app.session.active().expect("active session");
        let sid = active.doc.item(designcraft_doc::ItemId(en_fid)).and_then(|it| it.text_frame()).map(|tf| tf.story).expect("EN body frame");
        active.doc.story(sid).map(|s| s.text.clone()).unwrap_or_default()
    };
    assert!(en_text(&app).contains("Kecamatan Karawang Timur"), "the copy keeps the layout filled");

    // The batch scan finds the page without a manual selection.
    let targets = ai::collect_untranslated_review_targets(&app);
    assert_eq!(targets.len(), 1, "the flagged review page must be found");
    assert_eq!(targets[0].page_idx, page_idx);
    assert_eq!(targets[0].en_body_fid, en_fid);

    // After the AI result lands, the English column holds English and is no longer flagged.
    st.translations.insert(id_body.to_string(), "East Karawang District is an integral part of Karawang.".to_string());
    assert!(ai::apply_page_result(&mut app, &st, &targets[0]) > 0, "the copied paragraph must be replaced");
    assert!(en_text(&app).contains("East Karawang District"), "EN body replaced: {}", en_text(&app));
    let active = app.session.active().expect("active session");
    assert_eq!(active.doc.item(designcraft_doc::ItemId(en_fid)).map(|it| it.label.clone()), Some(PUBGEN_EN_TRANSLATED_LABEL.to_string()));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_rxx_bilingual_multi_page_continuation() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let dir = std::env::temp_dir().join(format!("pubgen_rxx_multi_test_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let id_rtf = dir.join("R01.rtf");
    let en_rtf = dir.join("R01_en.rtf");

    // Generate ~40 paragraphs of text to guarantee overset on a half-page column
    let mut id_body = String::from(r#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 "#);
    for i in 0..40 {
        id_body.push_str(&format!(
            r#"Paragraf narasi bahasa Indonesia nomor {i} mendeskripsikan secara mendalam wilayah administratif dan tata ruang Karawang Timur.\par "#
        ));
    }
    id_body.push('}');
    std::fs::write(&id_rtf, id_body.as_bytes()).unwrap();

    let mut en_body = String::from(r#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 "#);
    for i in 0..40 {
        en_body.push_str(&format!(
            r#"English narrative paragraph number {i} describing in detail the spatial planning and governance of East Karawang.\par "#
        ));
    }
    en_body.push('}');
    std::fs::write(&en_rtf, en_body.as_bytes()).unwrap();

    let st = PubgenState {
        card1_preset: 0,
        bilingual_output: true,
        card1_records: vec![vec![
            "Ulasan".into(),
            "01".into(),
            "Bab 01 Geografi".into(),
            id_rtf.to_string_lossy().to_string(),
            "".into(),
            "Chapter 01 Geography".into(),
            en_rtf.to_string_lossy().to_string(),
        ]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into(), "title_en".into(), "file_en".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages for multi-page RXX should succeed: {res:?}");

    let active = app.session.active().unwrap();
    // Since 40 paragraphs exceed 1 page, total pages must be >= 3 (page 0 blank + page 1 + page 2...)
    assert!(active.doc.page_count() >= 3, "Should create continuation page(s) for overset, got: {}", active.doc.page_count());

    // Check continuation page (Page 2)
    let (si2, pi2) = active.doc.page_loc(2).unwrap();
    let sp2 = &active.doc.spreads[si2];
    let pg2 = &sp2.pages[pi2];
    let m2 = pg2.margin_rect();

    let mut left_cont_found = false;
    let mut right_cont_found = false;

    for it in &sp2.items {
        if active.doc.page_of_item(it.id) != Some(2) {
            continue;
        }
        if let Some(tf) = it.text_frame()
            && let Some(story) = active.doc.stories.get(&tf.story)
        {
            let b = it.bounds();
            if story.text.contains("Paragraf narasi bahasa Indonesia") {
                left_cont_found = true;
                // On continuation page, frame starts directly at top margin (no chapter header)
                assert!((b.y0 - m2.y0).abs() < 2.0, "Continuation left frame y0 ({}) should be at m2.y0 ({})", b.y0, m2.y0);
                assert!((b.x0 - m2.x0).abs() < 2.0, "Continuation left frame x0 ({}) should align with m2.x0 ({})", b.x0, m2.x0);
            } else if story.text.contains("English narrative paragraph") {
                right_cont_found = true;
                assert!((b.y0 - m2.y0).abs() < 2.0, "Continuation right frame y0 ({}) should be at m2.y0 ({})", b.y0, m2.y0);
                assert!((b.x1 - m2.x1).abs() < 2.0, "Continuation right frame x1 ({}) should align with m2.x1 ({})", b.x1, m2.x1);

                // Verify English story runs on continuation page remain italic
                for run in &story.chars {
                    let style = run.format.over.font_style.as_deref().unwrap_or("Regular");
                    assert!(
                        style.eq_ignore_ascii_case("italic") || style.eq_ignore_ascii_case("bold italic"),
                        "English runs on continuation page should be italic, got: {style}"
                    );
                }
            }
        }
    }

    assert!(left_cont_found, "Should find left continuation frame on Page 2");
    assert!(right_cont_found, "Should find right continuation frame on Page 2");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_table_sheet_note_and_source_rows_extracted_to_textbox() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let matrix = vec![
        vec!["Kecamatan".into(), "Luas".into()],
        vec!["Karawang Timur".into(), "35.2".into()],
        vec!["Catatan".into(), ":".into(), "Desa pada tabel ini termasuk UPT".into()],
        vec!["Note".into(), ":".into(), "Villages in this table include UPT".into()],
        vec!["Sumber".into(), ":".into(), "Badan Pusat Statistik".into()],
        vec!["Source".into(), ":".into(), "BPS-Statistics Indonesia".into()],
    ];

    let st = PubgenState { card2_placement: 1, card2_col_numbers: false, ..Default::default() };
    let res = execute_insert_table_matrix(&mut app, &st, Some(&matrix), Some(0));
    assert!(res.is_ok(), "execute_insert_table_matrix failed: {:?}", res.err());
    let msg = res.unwrap();
    assert!(msg.contains("+ notes"), "Must indicate + notes: {msg}");

    let doc = &app.session.active().unwrap().doc;
    let spread = doc.spreads.first().unwrap();
    // The spread must have the table frame AND the note textbox frame!
    assert_eq!(spread.items.len(), 2, "Must create 2 frames: table frame and note textbox frame");

    // First frame: table frame. The table must have ONLY 2 rows (header + 1 data row)! The 4 note rows are NOT in the table!
    let table_item = &spread.items[0];
    let table_tf = table_item.text_frame().unwrap();
    let table_story = doc.story(table_tf.story).unwrap();
    let table_id = *table_story.tables.keys().next().unwrap();
    let table = table_story.tables.get(&table_id).unwrap();
    assert_eq!(table.nrows(), 2, "Table must have 2 rows, notes must be excluded from table");

    // Second frame: note textbox frame below the table.
    let note_item = &spread.items[1];
    let note_tf = note_item.text_frame().unwrap();
    let note_story = doc.story(note_tf.story).unwrap();
    assert_eq!(note_story.paras.len(), 4, "Note textbox must have 4 paragraphs");

    // Check hanging indent and tab stops on paragraphs:
    for p in &note_story.paras {
        assert!(p.para.left_indent.is_some(), "Must have left_indent");
        assert!(p.para.first_line_indent.is_some(), "Must have negative first_line_indent");
        assert_eq!(p.para.first_line_indent.unwrap(), -p.para.left_indent.unwrap());
        let tabs = p.para.tabs.as_ref().unwrap();
        assert_eq!(tabs.len(), 2, "Must have 2 tab stops: colon and text");
        assert_eq!(tabs[0].position, 46.0, "Colon tab position at 46.0");
        assert_eq!(tabs[1].position, 54.0, "Text tab position at 54.0");
    }

    // Check Italic formatting:
    // Paras: 0=Catatan (Regular), 1=Note (Italic), 2=Sumber (Regular), 3=Source (Italic)
    let ranges = note_story.para_ranges();
    let get_style_at = |pos: usize| note_story.format_after(pos).over.font_style.clone();
    assert_eq!(get_style_at(ranges[0].start), Some("Regular".to_string()));
    assert_eq!(get_style_at(ranges[1].start), Some("Italic".to_string()));
    assert_eq!(get_style_at(ranges[2].start), Some("Regular".to_string()));
    assert_eq!(get_style_at(ranges[3].start), Some("Italic".to_string()));

    // Check textbox height adjusted:
    let note_bounds = note_item.bounds();
    let table_bounds = table_item.bounds();
    assert!(note_bounds.y0 >= table_bounds.y1, "Note textbox must be placed below table");
    assert!(note_bounds.height() >= 18.0 && note_bounds.height() < 120.0, "Textbox height must be fitted to content");
}

#[test]
fn test_brs_template_title_wraps_above_table_and_source_follows() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let tpl = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/templates/data_tables/001_single_table_standard.designcraft");
    let long_title = "Luas Wilayah Menurut Kabupaten dan Kota serta Kepadatan Penduduk di Provinsi Jawa Barat Tahun 2024";
    let res = app
        .run(
            "template.page.apply",
            json!({
                "path": tpl,
                "slots": {"text": {"table_num": "Tabel 1.1", "table_title": long_title, "source": "Sumber: BPS Jawa Barat"}}
            }),
        )
        .unwrap();

    let bounds_by_label = |app: &DesignApp| -> Vec<(String, designcraft_geom::Rect)> {
        let active = app.session.active().unwrap();
        let mut out = Vec::new();
        for sp in &active.doc.spreads {
            for it in &sp.items {
                if !it.label.is_empty() {
                    out.push((it.label.clone(), it.bounds()));
                }
            }
        }
        out
    };

    let title_h_before = bounds_by_label(&app).iter().find(|(l, _)| l == "#slot:text:table_title").map(|(_, b)| b.height()).unwrap();

    let st = PubgenState::default();
    let doc_margins = designcraft_doc::Margins::uniform(36.0);
    let _table_slot = post_process_template_applied_page(
        &mut app,
        &st,
        &res,
        super::TemplatePostProcessCtx { is_cover_or_div: false, doc_margins, is_narrative_row: false, title_val: long_title, type_val: "Tabel" },
    );

    let matrix = vec![
        vec!["Kecamatan".to_string(), "Luas".to_string()],
        vec!["Karawang Timur".to_string(), "35.2".to_string()],
        vec!["Sumber".to_string(), ":".to_string(), "BPS".to_string()],
    ];
    let cur = app.session.active().map(|s| s.doc.page_count().saturating_sub(1)).unwrap_or(0);
    let ins = execute_insert_table_matrix(&mut app, &st, Some(&matrix), Some(cur));
    assert!(ins.is_ok(), "execute_insert_table_matrix failed: {:?}", ins.err());

    let by_label = bounds_by_label(&app);
    let title_b = by_label.iter().find(|(l, _)| l == "#slot:text:table_title").map(|(_, b)| *b).unwrap();
    let src_b = by_label.iter().find(|(l, _)| l == "#slot:text:source").map(|(_, b)| *b).unwrap();
    let active = app.session.active().unwrap();
    let tbl_b = active
        .doc
        .spreads
        .iter()
        .flat_map(|sp| sp.items.iter())
        .find(|it| it.text_frame().is_some_and(|tf| active.doc.story(tf.story).is_some_and(|s| !s.tables.is_empty())))
        .map(|it| it.bounds())
        .unwrap();

    // The wrapped title grew its frame instead of spilling over the table.
    assert!(title_b.height() > title_h_before + 2.0, "Title frame must grow when the title wraps: {} -> {}", title_h_before, title_b.height());
    assert!(title_b.y1 < tbl_b.y0, "Wrapped title must sit above the table: title y1 {} vs table y0 {}", title_b.y1, tbl_b.y0);
    // The template's fixed source slot slid below the inserted table + footnote.
    assert!(src_b.y0 >= tbl_b.y1, "Source slot must follow the table: src y0 {} vs table y1 {}", src_b.y0, tbl_b.y1);
    assert!(src_b.y0 < 530.0, "Source slot must move up under a short table, still at {}", src_b.y0);
}

#[test]
fn test_vector_chart_sheet_renders_vector_and_skips_raster() {
    let dir = tempfile::tempdir().unwrap();
    let chart_csv_path = dir.path().join("C02_01.csv");
    let chart_content = "chart_type;bar_clustered\n\
title;Grafik 02.01 Penduduk Menurut Desa\n\
title_en;Chart 02.01 Population by Village\n\
category_col;A\n\
series_1_col;B\n\
series_1_label;Laki-laki\n\
series_1_label_en;Male\n\
data_start_row;9\n\
data_end_row;10\n\
Desa A;100\n\
Desa B;200\n";
    std::fs::write(&chart_csv_path, chart_content).unwrap();

    let catalog_path = dir.path().join("catalog.csv");
    let catalog_content = "type,number,title,file\n\
Grafik,02.01,Grafik 02.01 Penduduk Menurut Desa,C02_01.csv\n";
    std::fs::write(&catalog_path, catalog_content).unwrap();

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"width": 595.28, "height": 841.89})).unwrap();

    let st = PubgenState {
        card1_path: catalog_path.to_string_lossy().to_string(),
        card1_records: vec![vec!["Grafik".into(), "02.01".into(), "Grafik 02.01 Penduduk Menurut Desa".into(), "C02_01.csv".into()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_file_col: 3,
        card1_range_all: true,
        bilingual_output: false,
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st).unwrap();
    assert!(res.contains("1 vector chart(s) rendered"), "Summary should report vector chart: {res}");

    let active = app.session.active().unwrap();
    let spread = active.doc.spreads.last().unwrap();
    // Emitted chart is grouped
    let has_group = spread.items.iter().any(|it| matches!(it.content, designcraft_doc::Content::Group { .. }));
    assert!(has_group, "Vector chart must be emitted and grouped on the page");
}

#[test]
fn test_raster_fallback_used_when_no_chart_type_row() {
    let dir = tempfile::tempdir().unwrap();
    let img_path = dir.path().join("chart.png");
    // Minimal 1x1 png
    let png_bytes = [
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
        0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01,
        0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    std::fs::write(&img_path, png_bytes).unwrap();

    let catalog_path = dir.path().join("catalog.csv");
    let catalog_content = "type,number,title,file\n\
Grafik,02.01,Grafik 02.01 Image Only,chart.png\n";
    std::fs::write(&catalog_path, catalog_content).unwrap();

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"width": 595.28, "height": 841.89})).unwrap();

    let st = PubgenState {
        card1_path: catalog_path.to_string_lossy().to_string(),
        card1_records: vec![vec!["Grafik".into(), "02.01".into(), "Grafik 02.01 Image Only".into(), "chart.png".into()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_file_col: 3,
        card1_range_all: true,
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st).unwrap();
    assert!(res.contains("1 chart image(s) placed"), "Summary should report raster image placed: {res}");
}

#[test]
fn test_vector_chart_appears_in_list_of_charts_toc() {
    let dir = tempfile::tempdir().unwrap();
    let chart_csv_path = dir.path().join("C01_01.csv");
    let chart_content = "chart_type;bar_clustered\n\
title;Grafik 01.01 Pertumbuhan Ekonomi\n\
category_col;A\n\
series_1_col;B\n\
series_1_label;Nilai\n\
data_start_row;7\n\
data_end_row;8\n\
2024;5.2\n\
2025;5.5\n";
    std::fs::write(&chart_csv_path, chart_content).unwrap();

    let catalog_path = dir.path().join("catalog.csv");
    let catalog_content = "type,number,title,file\n\
Grafik,01.01,Grafik 01.01 Pertumbuhan Ekonomi,C01_01.csv\n";
    std::fs::write(&catalog_path, catalog_content).unwrap();

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"width": 595.28, "height": 841.89})).unwrap();

    let mut st = PubgenState {
        card1_path: catalog_path.to_string_lossy().to_string(),
        card1_records: vec![vec!["Grafik".into(), "01.01".into(), "Grafik 01.01 Pertumbuhan Ekonomi".into(), "C01_01.csv".into()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_file_col: 3,
        card1_range_all: true,
        toc_style: "TOC Entry".into(),
        toc_kind: 2, // List of Charts (Daftar Grafik)
        ..Default::default()
    };

    execute_generate_pages(&mut app, &st).unwrap();

    // Now generate TOC kind 2 (Daftar Grafik)
    let toc_res = super::toc::execute_add_toc(&mut app, &mut st);
    assert!(toc_res.is_ok(), "execute_add_toc should succeed: {toc_res:?}");

    let active = app.session.active().unwrap();
    let has_chart_entry = active.doc.stories.values().any(|s| s.text.contains("Pertumbuhan Ekonomi") || s.text.contains("01.01"));
    assert!(has_chart_entry, "List of Charts TOC should contain the vector chart entry");
}

#[test]
fn test_bilingual_legend_labels_have_italic_english() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"width": 595.28, "height": 841.89})).unwrap();

    let spec = super::charts::spec::ChartSpec {
        chart_type: super::charts::spec::ChartType::BarClustered,
        title_id: "Grafik Penduduk".into(),
        title_en: "Population Chart".into(),
        category_col: "A".into(),
        series: vec![
            super::charts::spec::SeriesSpec { col: "B".into(), label_id: "Laki-laki".into(), label_en: "Male".into() },
            super::charts::spec::SeriesSpec { col: "C".into(), label_id: "Perempuan".into(), label_en: "Female".into() },
        ],
        data_start_row: 1,
        data_end_row: 2,
        value_format: super::charts::spec::ValueFormat::Number,
        show_value_labels: false,
        show_legend: true,
        show_grid: false,
        max_value_override: None,
        geojson_path: None,
        map_palette_idx: 0,
        include_data_table: false,
    };
    let categories = vec!["Desa A".into()];
    let values = vec![vec![100.0, 80.0]];
    let margin = designcraft_geom::Rect { x0: 36.0, y0: 36.0, x1: 500.0, y1: 700.0 };

    let layout = super::charts::layout::compute_layout(&spec, &categories, &values, margin, true).unwrap();
    super::charts::emitter::emit_chart(&mut app.session, 0, &spec, &layout, &[], true, "Lato").unwrap();

    let active = app.session.active().unwrap();
    let leg_story = active.doc.stories.values().find(|s| s.text.contains("Laki-laki / Male")).expect("Legend story must exist");
    let en_pos = leg_story.text.find("Male").unwrap();
    let en_fmt = leg_story.char_format_of(en_pos);
    assert_eq!(en_fmt.over.font_style.as_deref(), Some("Italic"), "English legend part must be Italic");
}

#[test]
fn test_long_x_labels_are_rotated() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"width": 595.28, "height": 841.89})).unwrap();

    let spec = super::charts::spec::ChartSpec {
        chart_type: super::charts::spec::ChartType::BarClustered,
        title_id: "Grafik".into(),
        title_en: "".into(),
        category_col: "A".into(),
        series: vec![super::charts::spec::SeriesSpec { col: "B".into(), label_id: "Val".into(), label_en: "".into() }],
        data_start_row: 1,
        data_end_row: 2,
        value_format: super::charts::spec::ValueFormat::Number,
        show_value_labels: false,
        show_legend: false,
        show_grid: false,
        max_value_override: None,
        geojson_path: None,
        map_palette_idx: 0,
        include_data_table: false,
    };
    let categories = vec!["Desa Karanganyar Subang".into()]; // > 12 chars
    let values = vec![vec![100.0]];
    let margin = designcraft_geom::Rect { x0: 36.0, y0: 36.0, x1: 500.0, y1: 700.0 };

    let layout = super::charts::layout::compute_layout(&spec, &categories, &values, margin, false).unwrap();
    assert!(layout.x_tick_labels[0].rotated, "Label longer than 12 chars must have rotated flag");

    let _ = super::charts::emitter::emit_chart(&mut app.session, 0, &spec, &layout, &[], false, "Lato").unwrap();
    let active = app.session.active().unwrap();
    // Item should have rotation applied
    let mut all_items: Vec<std::sync::Arc<designcraft_doc::Item>> = Vec::new();
    for it in &active.doc.spreads[0].items {
        all_items.push(it.clone());
        if let designcraft_doc::Content::Group { items } = &it.content {
            all_items.extend(items.iter().cloned());
        }
    }
    let rotated_frame = all_items.iter().any(|it| designcraft_geom::decompose::decompose(it.xf).rotation.abs() > 1.0);
    assert!(rotated_frame, "Rotated X-tick frame should have non-zero rotation transform");
}

#[test]
fn test_all_error_paths_fall_back_without_panic() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"width": 595.28, "height": 841.89})).unwrap();

    // Empty data sheet
    let dir = tempfile::tempdir().unwrap();
    let bad_csv_path = dir.path().join("bad.csv");
    std::fs::write(&bad_csv_path, "chart_type;bar_clustered\ncategory_col;A\nseries_1_col;B\ndata_start_row;5\ndata_end_row;3\n").unwrap();

    let catalog_path = dir.path().join("catalog.csv");
    std::fs::write(&catalog_path, "type,number,title,file\nGrafik,01.01,Broken Chart,bad.csv\n").unwrap();

    let st = PubgenState {
        card1_path: catalog_path.to_string_lossy().to_string(),
        card1_records: vec![vec!["Grafik".into(), "01.01".into(), "Broken Chart".into(), "bad.csv".into()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_file_col: 3,
        card1_range_all: true,
        ..Default::default()
    };

    // Must succeed without panic
    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "Error in chart data must cleanly fall back: {res:?}");
}

#[test]
fn test_mxx_map_chart_generation_and_three_line_title() {
    // GeoJSON maps are gitignored; CI builds embed nothing → skip.
    if super::super::charts::stock_maps::EMBEDDED_CHART_MAPS.is_empty() {
        eprintln!("skipping: no embedded GeoJSON maps (CI build)");
        return;
    }
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"width": 595.28, "height": 841.89})).unwrap();

    let dir = tempfile::tempdir().unwrap();
    let maps_dir = dir.path().join("maps");
    std::fs::create_dir_all(&maps_dir).unwrap();
    let data_csv_path = maps_dir.join("contoh.csv");
    let data_csv = "nmdesa;title;title_en;value\nSUKATANI;Grafik 03.02 Perbandingan Jumlah Penduduk Kecamatan Cilamaya Wetan, 2025;Figure 03.02 Comparison of Population Size in Cilamaya Wetan District, 2025;19561\nMEKARMAYA;Grafik 03.02 Perbandingan Jumlah Penduduk Kecamatan Cilamaya Wetan, 2025;Figure 03.02 Comparison of Population Size in Cilamaya Wetan District, 2025;22014\nMUARABARU;Grafik 03.02 Perbandingan Jumlah Penduduk Kecamatan Cilamaya Wetan, 2025;Figure 03.02 Comparison of Population Size in Cilamaya Wetan District, 2025;18277\nSUKAKERTA;Grafik 03.02 Perbandingan Jumlah Penduduk Kecamatan Cilamaya Wetan, 2025;Figure 03.02 Comparison of Population Size in Cilamaya Wetan District, 2025;15579\nTEGALWARU;Grafik 03.02 Perbandingan Jumlah Penduduk Kecamatan Cilamaya Wetan, 2025;Figure 03.02 Comparison of Population Size in Cilamaya Wetan District, 2025;7442\nTEGALSARI;Grafik 03.02 Perbandingan Jumlah Penduduk Kecamatan Cilamaya Wetan, 2025;Figure 03.02 Comparison of Population Size in Cilamaya Wetan District, 2025;15905\n";
    std::fs::write(&data_csv_path, data_csv).unwrap();

    let m_sheet_csv = dir.path().join("M03_02.csv");
    std::fs::write(&m_sheet_csv, "map;CILAMAYA WETAN\ndata;maps\\contoh.csv\n").unwrap();

    let catalog_path = dir.path().join("catalog.csv");
    let cat_csv = "type;number;title;file;title_en\nGrafik;03.02;Grafik 03.02 Perbandingan Jumlah Penduduk Kecamatan Cilamaya Wetan, 2025;M03_02.csv;Figure 03.02 Comparison of Population Size in Cilamaya Wetan District, 2025\n";
    std::fs::write(&catalog_path, cat_csv).unwrap();

    let st = PubgenState {
        card1_path: catalog_path.to_string_lossy().to_string(),
        card1_records: vec![vec![
            "Grafik".into(),
            "03.02".into(),
            "Grafik 03.02 Perbandingan Jumlah Penduduk Kecamatan Cilamaya Wetan, 2025".into(),
            "M03_02.csv".into(),
            "".into(),                                                                            // template
            "Figure 03.02 Comparison of Population Size in Cilamaya Wetan District, 2025".into(), // title_en
        ]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into(), "title_en".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_file_col: 3,
        card1_template_col: 4,
        card1_title_en_col: 5,
        card1_range_all: true,
        bilingual_output: true,
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "Map chart generation should succeed: {res:?}");
    let summary = res.unwrap();
    assert!(summary.contains("1 vector chart(s) rendered"), "Summary should report vector map chart rendered: {summary}");

    let active = app.session.active().unwrap();
    // Check page title 3 lines
    let title_story = active.doc.stories.values().find(|s| s.text.contains("Grafik 03.02")).expect("Title story must exist");
    let lines: Vec<&str> = title_story.text.split(designcraft_doc::story::FORCED_LINE_BREAK).collect();
    assert_eq!(lines.len(), 3, "Title must have exactly 3 lines: {:?}", lines);
    assert_eq!(lines[0], "Grafik 03.02");
    assert_eq!(lines[1], "Perbandingan Jumlah Penduduk Kecamatan Cilamaya Wetan, 2025");
    assert_eq!(lines[2], "Figure 03.02 Comparison of Population Size in Cilamaya Wetan District, 2025");

    // Verify English title (line 3) is italicized
    let en_line_text = lines[2];
    let en_start = title_story.text.find(en_line_text).expect("EN line must be in text");
    let en_fmt = title_story.char_format_of(en_start + 2);
    assert_eq!(en_fmt.over.font_style.as_deref(), Some("Italic"), "English line must be formatted Italic");

    // Verify village map label (line 1 nmdesa, line 2 value)
    let sukatani_story = active.doc.stories.values().find(|s| s.text.contains("SUKATANI")).expect("Sukatani map label must exist");
    let s_text = sukatani_story.text.replace(designcraft_doc::story::FORCED_LINE_BREAK, "\n");
    let s_lines: Vec<&str> = s_text.lines().collect();
    assert_eq!(s_lines[0], "SUKATANI", "Line 1 of map label must be nmdesa: {:?}", s_lines);
    assert_eq!(s_lines[1], "19.561", "Line 2 of map label must be formatted value: {:?}", s_lines);
}

#[test]
fn test_brs_two_multipage_tables_thread_consecutively_without_jumping_or_overlapping() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"facingPages": false})).unwrap();

    let dir = tempfile::tempdir().unwrap();

    // Generate BRS front cover, point page, and back cover first
    let st_cover = PubgenState { active_profile_id: "bps_brs".into(), cover_style: 13, ..Default::default() };
    super::covers::execute_generate_brs_cover(&mut app, &st_cover).unwrap();
    let pages_with_covers = app.session.active().unwrap().doc.page_count();
    assert!(pages_with_covers >= 3);
    let back_cover_page_initial = super::covers::find_back_cover_page(&app.session.active().unwrap().doc).unwrap();
    assert_eq!(back_cover_page_initial, pages_with_covers - 1);

    // Create 2 CSV tables with 150 rows each (so each table oversets a single page)
    let t1_path = dir.path().join("t1.csv");
    let mut t1_csv = String::from("Kecamatan;Luas\n");
    for i in 0..150 {
        t1_csv.push_str(&format!("Kecamatan {i};{}\n", i * 10));
    }
    std::fs::write(&t1_path, t1_csv).unwrap();

    let t2_path = dir.path().join("t2.csv");
    let mut t2_csv = String::from("Komoditas;Produksi\n");
    for i in 0..150 {
        t2_csv.push_str(&format!("Komoditas {i};{}\n", i * 25));
    }
    std::fs::write(&t2_path, t2_csv).unwrap();

    // Catalog: Narrative 1, Table 1 (overset), Narrative 2, Table 2 (overset), Narrative 3
    let cat_path = dir.path().join("catalog.csv");
    let cat_csv = "type;number;title;file\n\
Narrative;1;Perkembangan Perekonomian;narrative1.rtf\n\
Tabel;1;Tabel 1 Luas Wilayah;t1.csv\n\
Narrative;2;Perkembangan Produksi;narrative2.rtf\n\
Tabel;2;Tabel 2 Produksi Komoditas;t2.csv\n\
Narrative;3;Catatan Akhir;narrative3.rtf\n";
    std::fs::write(&cat_path, cat_csv).unwrap();

    let n1_path = dir.path().join("narrative1.rtf");
    std::fs::write(&n1_path, r#"{\rtf1\ansi Paragraph 1}"#).unwrap();
    let n2_path = dir.path().join("narrative2.rtf");
    std::fs::write(&n2_path, r#"{\rtf1\ansi Paragraph 2}"#).unwrap();
    let n3_path = dir.path().join("narrative3.rtf");
    std::fs::write(&n3_path, r#"{\rtf1\ansi Paragraph 3}"#).unwrap();

    let st = PubgenState {
        active_profile_id: "bps_brs".into(),
        card1_path: cat_path.to_string_lossy().to_string(),
        card1_records: vec![
            vec!["Narrative".into(), "1".into(), "Perkembangan Perekonomian".into(), "narrative1.rtf".into()],
            vec!["Tabel".into(), "1".into(), "Tabel 1 Luas Wilayah".into(), "t1.csv".into()],
            vec!["Narrative".into(), "2".into(), "Perkembangan Produksi".into(), "narrative2.rtf".into()],
            vec!["Tabel".into(), "2".into(), "Tabel 2 Produksi Komoditas".into(), "t2.csv".into()],
            vec!["Narrative".into(), "3".into(), "Catatan Akhir".into(), "narrative3.rtf".into()],
        ],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_file_col: 3,
        card1_range_all: true,
        card1_auto_insert_tables: true,
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "Page generation failed: {res:?}");

    let active = app.session.active().unwrap();
    let doc = &active.doc;

    // Locate Table 1 and Table 2 stories and their frames
    let mut t1_story_id = None;
    let mut t2_story_id = None;
    for (sid, story) in &doc.stories {
        for table in story.tables.values() {
            let cell_0 = table.cell(0, 0).map(|c| c.text.text.clone());
            let cell_1 = table.cell(1, 0).map(|c| c.text.text.clone());
            if cell_0.as_deref().unwrap_or("").contains("Kecamatan") || cell_1.as_deref().unwrap_or("").contains("Kecamatan") {
                t1_story_id = Some(*sid);
            } else if cell_0.as_deref().unwrap_or("").contains("Komoditas") || cell_1.as_deref().unwrap_or("").contains("Komoditas") {
                t2_story_id = Some(*sid);
            }
        }
    }

    let sid1 = t1_story_id.expect("Table 1 story must exist");
    let sid2 = t2_story_id.expect("Table 2 story must exist");

    let frames1 = &doc.story(sid1).unwrap().frames;
    let frames2 = &doc.story(sid2).unwrap().frames;

    assert!(frames1.len() >= 2, "Table 1 must have at least 2 threaded frames, got {}", frames1.len());
    assert!(frames2.len() >= 2, "Table 2 must have at least 2 threaded frames, got {}", frames2.len());

    let page_of = |fid: designcraft_doc::ItemId| -> usize { doc.page_of_item(fid).unwrap() };

    let p1_start = page_of(frames1[0]);
    let p1_cont = page_of(frames1[1]);
    let p2_start = page_of(frames2[0]);
    let p2_cont = page_of(frames2[1]);

    // Table 1 continuation must be on the page immediately following its start!
    assert_eq!(p1_cont, p1_start + 1, "Table 1 continuation must be immediately after start page: start={}, cont={}", p1_start, p1_cont);

    // Table 2 must start AFTER Table 1 has finished!
    assert!(p2_start > p1_cont, "Table 2 must start after Table 1 continuation: t1_cont={}, t2_start={}", p1_cont, p2_start);

    // Table 2 continuation must be immediately after Table 2's start page!
    assert_eq!(p2_cont, p2_start + 1, "Table 2 continuation must be immediately after Table 2 start: start={}, cont={}", p2_start, p2_cont);

    // Table 1 and Table 2 must NOT overlap on the same continuation page!
    assert_ne!(p1_cont, p2_cont, "Table 1 continuation and Table 2 continuation must NOT be on the same page!");

    // Back cover must still be the last page!
    let total_pages = doc.page_count();
    let back_page = super::covers::find_back_cover_page(doc).expect("Back cover must exist");
    assert_eq!(back_page, total_pages - 1, "Back cover must be the very last page");
}

/// One BRS worksheet with a single image row. The caller sets `bilingual_output` and the
/// translation map that the caption must read.
fn brs_image_row_state(bilingual_output: bool, translations: HashMap<String, String>) -> PubgenState {
    PubgenState {
        active_profile_id: "bps_brs".into(),
        bilingual_output,
        translations,
        card1_records: vec![vec!["Image".into(), "1".into(), "Gambar 1 Kantor BPS".into(), sample_image_path()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_file_col: 3,
        card1_range_all: true,
        ..Default::default()
    }
}

/// Generate one BRS image row into a fresh document; return every text frame as
/// `(story text, frame top)` plus the bottom edge of the placed graphic frame.
fn brs_image_row_layout(st: &PubgenState) -> (Vec<(String, f64)>, f64) {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"facingPages": false})).unwrap();
    let res = execute_generate_pages(&mut app, st);
    assert!(res.is_ok(), "BRS image generation failed: {res:?}");

    let active = app.session.active().unwrap();
    let doc = &active.doc;
    let mut texts = Vec::new();
    let mut graphic_bottom: Option<f64> = None;
    for spread in &doc.spreads {
        for it in &spread.items {
            if it.graphic().is_some() {
                let bottom = it.bounds().y1;
                graphic_bottom = Some(graphic_bottom.map_or(bottom, |y: f64| y.max(bottom)));
            }
            if let Some(tf) = it.text_frame()
                && let Some(story) = doc.story(tf.story)
            {
                texts.push((story.text.clone(), it.bounds().y0));
            }
        }
    }
    (texts, graphic_bottom.expect("the image row must place a graphic frame"))
}

/// T7: an image row used to produce a graphic frame and nothing else, so the translated
/// caption could never render. The caption frame must exist and carry the English title.
#[test]
fn test_brs_image_row_caption_renders_the_translated_title() {
    let mut translations = HashMap::new();
    translations.insert("Gambar 1 Kantor BPS".to_string(), "Figure 1 BPS Office".to_string());
    let (texts, graphic_bottom) = brs_image_row_layout(&brs_image_row_state(true, translations));

    let caption = texts
        .iter()
        .find(|(text, _)| text.trim() == "Figure 1 BPS Office")
        .unwrap_or_else(|| panic!("the image row must render the translated caption, found: {texts:?}"));
    assert!(
        caption.1 >= graphic_bottom - 0.5,
        "the caption must sit outside the graphic area: caption y0={}, graphic bottom={graphic_bottom}",
        caption.1
    );
}

/// Without a translation the same row still captions the image, in Indonesian.
#[test]
fn test_brs_image_row_caption_falls_back_to_the_indonesian_title() {
    let (texts, _) = brs_image_row_layout(&brs_image_row_state(false, HashMap::new()));
    assert!(
        texts.iter().any(|(text, _)| text.trim() == "Gambar 1 Kantor BPS"),
        "a single-language image row must caption the image with its catalogue title, found: {texts:?}"
    );
}

#[test]
fn test_brs_page_metrics_mirror_inside_outside_on_left_page() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"facingPages": true})).unwrap();
    app.run("layout.pages.insert", json!({"count": 4})).unwrap();

    let left_idx = {
        let active = app.session.active().unwrap();
        (0..active.doc.page_count())
            .find(|&i| {
                active.doc.page_loc(i).map(|(si, pi)| active.doc.spreads[si].pages[pi].side == designcraft_doc::PageSide::Left).unwrap_or(false)
            })
            .expect("facing-pages document must contain a left page")
    };

    let margins = designcraft_doc::Margins { top: 50.0, bottom: 50.0, inside: 60.0, outside: 40.0 };
    let _ = app.session.edit(|doc, _| {
        if let Some((si, pi)) = doc.page_loc(left_idx) {
            let sp = std::sync::Arc::make_mut(&mut doc.spreads[si]);
            if let Some(pg) = sp.pages.get_mut(pi) {
                pg.margins = margins;
                pg.local_margins = true;
            }
            sp.relayout();
        }
        Ok(Value::Null)
    });

    let (margin, bounds, _) = get_brs_page_metrics(&app, left_idx).unwrap();
    assert!(
        (margin.x0 - (bounds.x0 + margins.outside)).abs() < 0.01,
        "left page x0 must use the outside margin: got {}, expected {}",
        margin.x0,
        bounds.x0 + margins.outside
    );
    assert!(
        (margin.x1 - (bounds.x1 - margins.inside)).abs() < 0.01,
        "left page x1 must use the inside margin: got {}, expected {}",
        margin.x1,
        bounds.x1 - margins.inside
    );
}

#[test]
fn test_brs_title_and_headings_use_the_accent_color() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    ensure_brs_heading_styles(&mut app, "Lato");

    let active = app.session.active().unwrap();
    for name in ["Title", "Heading 1", "Heading 2"] {
        let style = active.doc.styles.para(name).unwrap();
        assert_eq!(style.chars.fill.as_deref(), Some("#F68839"), "{name} fill");
    }
}

#[test]
fn test_general_report_title_and_headings_are_black() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    ensure_general_report_heading_styles(&mut app, "Lato");

    let active = app.session.active().unwrap();
    for name in ["Title", "Heading 1", "Heading 2"] {
        let style = active.doc.styles.para(name).unwrap();
        assert_eq!(style.chars.fill.as_deref(), Some("[Black]"), "{name} fill");
    }
}

#[test]
fn test_split_bab_title() {
    assert_eq!(split_bab_title("BAB 01 Pemerintahan"), Some(("BAB 01".to_string(), "Pemerintahan".to_string())));
    assert_eq!(split_bab_title("Bab 2 Keadaan Alam"), Some(("Bab 2".to_string(), "Keadaan Alam".to_string())));
    assert_eq!(split_bab_title("BAB 02: Pemerintahan Daerah"), Some(("BAB 02".to_string(), "Pemerintahan Daerah".to_string())));
    assert_eq!(split_bab_title("BAB II Pendahuluan"), Some(("BAB II".to_string(), "Pendahuluan".to_string())));
    assert_eq!(split_bab_title("BAB 01 - Keadaan Alam"), Some(("BAB 01".to_string(), "Keadaan Alam".to_string())));

    assert_eq!(split_bab_title("Pemerintahan"), None);
    assert_eq!(split_bab_title("Babel 01"), None);
    assert_eq!(split_bab_title("BAB 01A Pemerintahan"), None);
    assert_eq!(split_bab_title("BAB 1234 Pemerintahan"), None);
    // A heading that is only the chapter token has no second line to split off.
    assert_eq!(split_bab_title("BAB 01"), None);
    assert_eq!(bab_title_parts("BAB 01"), Some(("BAB 01".to_string(), String::new())));
}

#[test]
fn test_general_report_narrative_splits_and_centres_bab_title() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    ensure_brs_heading_styles(&mut app, "Lato");

    let story_id = frame_with_font_full(
        &mut app,
        0,
        [36.0, 36.0, 300.0, 200.0],
        "BAB 01 Pemerintahan Daerah\nIsi paragraf.",
        super::super::helpers::FrameFontSpec { family: "Lato", style: None, size: 12.0, para_style: None },
    )
    .expect("text frame");
    let fid = app
        .session
        .active()
        .and_then(|a| a.doc.story(designcraft_doc::StoryId(story_id)).and_then(|s| s.frames.first().copied()))
        .expect("frame of the story");
    // Make the first paragraph a Title, as the placed narrative would be.
    app.run("text.select", json!({"story": story_id, "anchor": 0, "focus": 19})).unwrap();
    app.run("style.paragraph.apply", json!({"name": "Title"})).unwrap();

    // The BRS formatter leaves the chapter title on one line; keep that document for comparison.
    format_brs_narrative_story(&mut app, fid.0, "Lato");
    save_output_document(&mut app, "general_report_bab_before.designcraft");

    // The general report formats the same story with black text and splits the chapter title.
    ensure_general_report_heading_styles(&mut app, "Lato");
    format_general_report_narrative_story(&mut app, fid.0, "Lato");

    {
        let active = app.session.active().unwrap();
        {
            let story = active.doc.story(designcraft_doc::StoryId(story_id)).expect("story");
            assert_eq!(story.text, "BAB 01\nPemerintahan Daerah\nIsi paragraf.");
            assert_eq!(story.paras[0].style, "Title");
            assert_eq!(story.paras[1].style, "Title");
            assert_eq!(story.paras[0].para.align, Some(designcraft_doc::Align::Center), "chapter prefix line is centred");
            assert_eq!(story.paras[1].para.align, Some(designcraft_doc::Align::Center), "chapter title line is centred");
            assert_ne!(story.paras[2].para.align, Some(designcraft_doc::Align::Center), "body text stays left aligned");
            assert_eq!(story.char_format_at(0).over.fill.as_deref(), Some("[Black]"), "chapter text is black");
        }
        assert_eq!(active.doc.styles.para("Title").unwrap().chars.fill.as_deref(), Some("[Black]"), "Title style is black");
    }

    save_output_document(&mut app, "general_report_bab_after.designcraft");
}

/// The chapter prefix alone identifies a page title: a worksheet narrative whose "BAB 02 …"
/// paragraph carries no explicit Title style still splits into two centred Title lines.
#[test]
fn test_general_report_splits_bab_title_without_an_explicit_title_style() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let story_id = frame_with_font_full(
        &mut app,
        0,
        [36.0, 36.0, 300.0, 200.0],
        "BAB 02 Keadaan Alam\nIsi paragraf.",
        super::super::helpers::FrameFontSpec { family: "Lato", style: None, size: 12.0, para_style: None },
    )
    .expect("text frame");
    let fid = app
        .session
        .active()
        .and_then(|a| a.doc.story(designcraft_doc::StoryId(story_id)).and_then(|s| s.frames.first().copied()))
        .expect("frame of the story");

    ensure_general_report_heading_styles(&mut app, "Lato");
    format_general_report_narrative_story(&mut app, fid.0, "Lato");

    let active = app.session.active().unwrap();
    let story = active.doc.story(designcraft_doc::StoryId(story_id)).expect("story");
    assert_eq!(story.text, "BAB 02\nKeadaan Alam\nIsi paragraf.");
    assert_eq!(story.paras[0].style, "Title");
    assert_eq!(story.paras[1].style, "Title");
    assert_eq!(story.paras[0].para.align, Some(designcraft_doc::Align::Center), "chapter prefix line is centred");
    assert_eq!(story.paras[1].para.align, Some(designcraft_doc::Align::Center), "chapter title line is centred");
    assert_ne!(story.paras[2].para.align, Some(designcraft_doc::Align::Center), "body text stays left aligned");
}

/// `PUBGEN_TEST_OUTPUT=<dir>` keeps a generated document for a visual check (see the workspace tests).
fn save_output_document(app: &mut DesignApp, file_name: &str) {
    let Some(dir) = std::env::var_os("PUBGEN_TEST_OUTPUT") else { return };
    let dir = std::path::PathBuf::from(dir);
    if std::fs::create_dir_all(&dir).is_ok() {
        let target = dir.join(file_name);
        let _ = app.run("file.saveAs", json!({"path": target.to_string_lossy()}));
    }
}

#[test]
fn test_procedural_divider_art_stays_on_its_right_page() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"facingPages": true, "pages": 2})).unwrap();

    // A missing template forces the procedural divider art (portable builds without assets).
    let st = PubgenState {
        card1_records: vec![vec!["Divider".into(), "01".into(), "BAB 01 GEOGRAFI".into(), "nope/missing.designcraft".into()]],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "template".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_template_col: 3,
        card1_template_path: "nope/missing.designcraft".into(),
        card1_range_all: true,
        ..Default::default()
    };
    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "{res:?}");

    let active = app.session.active().unwrap();
    let doc = &active.doc;
    let last = doc.page_count() - 1;
    let (si, pi) = doc.page_loc(last).unwrap();
    let page = doc.spreads[si].pages[pi].bounds();
    assert_eq!(doc.spreads[si].pages[pi].side, designcraft_doc::PageSide::Right, "the appended page is a right page");
    assert!(page.x0 > 1.0, "a right page of a facing spread starts after the left page: {page:?}");
    assert!(!doc.spreads[si].items.is_empty(), "the divider art must exist");
    for it in &doc.spreads[si].items {
        let b = it.bounds();
        assert!(b.x0 >= page.x0 - 0.5 && b.x1 <= page.x1 + 0.5, "divider art {:?} must stay on its right page {page:?}, got {b:?}", it.id);
    }
}

#[test]
fn test_execute_generate_pages_groups_chapters_into_sections() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"facingPages": true, "pages": 1})).unwrap();

    let st = PubgenState {
        hf_style: "hf-dda".into(),
        card1_records: vec![
            // Chapter 1: DIV01, R01, 01_01 (table), M01_01 (map), C01_01 (chart), 01_02 (table)
            vec!["Divider".into(), "01".into(), "BAB 01".into(), "".into(), "missing.designcraft".into()],
            vec!["Ulasan".into(), "01".into(), "BAB 01 Keadaan Geografi".into(), "".into(), "".into(), "Chapter 01 Geography".into()],
            vec!["Tabel".into(), "01.01.".into(), "Luas Wilayah Menurut Kecamatan".into()],
            vec!["Peta".into(), "01.01".into(), "Peta Wilayah Administrasi".into(), "M01_01.csv".into()],
            vec!["Grafik".into(), "01.01".into(), "Grafik Ketinggian Wilayah".into(), "C01_01.png".into()],
            vec!["Tabel".into(), "01.02.".into(), "Tinggi Wilayah Menurut Kecamatan".into()],
            // Chapter 2: DIV02, R02, 02_01 (table), C02_01 (chart)
            vec!["Divider".into(), "02".into(), "BAB 02".into(), "".into(), "missing.designcraft".into()],
            vec!["Ulasan".into(), "02".into(), "BAB 02 Penduduk".into(), "".into(), "".into(), "Chapter 02 Population".into()],
            vec!["Tabel".into(), "02.01.".into(), "Jumlah Penduduk Menurut Kecamatan".into()],
            vec!["Grafik".into(), "02.01".into(), "Piramida Penduduk".into(), "C02_01.png".into()],
        ],
        card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into(), "template".into(), "title_en".into()],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_file_col: 3,
        card1_template_col: 4,
        card1_title_en_col: 5,
        card1_range_all: true,
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let doc = &active.doc;

    // Sections: page 1 (initial doc), then Chapter 1 section on page 2, and Chapter 2 section on page 8.
    // DIV01, R01, 01_01, M01_01, C01_01, 01_02 are grouped into ONE section (Chapter 1).
    // DIV02, R02, 02_01, C02_01 are grouped into ONE section (Chapter 2).
    let ch1_sec = doc.sections.iter().find(|s| s.marker.contains("Keadaan Geografi"));
    assert!(ch1_sec.is_some(), "Chapter 1 section must exist: {:?}", doc.sections);
    let ch1 = ch1_sec.unwrap();
    assert_eq!(ch1.marker, "BAB 01 Keadaan Geografi / Chapter 01 Geography");

    let ch2_sec = doc.sections.iter().find(|s| s.marker.contains("Penduduk"));
    assert!(ch2_sec.is_some(), "Chapter 2 section must exist: {:?}", doc.sections);
    let ch2 = ch2_sec.unwrap();
    assert_eq!(ch2.marker, "BAB 02 Penduduk / Chapter 02 Population");

    // Exactly 3 sections in total: initial page 1 section, Chapter 1, and Chapter 2.
    assert_eq!(doc.sections.len(), 3, "Sections in doc: {:?}", doc.sections);

    // Content generation should not insert blank padding pages (1 initial + 10 content records = 11 pages)
    assert_eq!(doc.page_count(), 11, "Expected exactly 11 pages without blank padding pages");

    // Header & footer should be automatically applied for DDA
    let hf = doc.header_footer.as_ref().expect("header_footer must be applied");
    assert_eq!(hf.preset, "hf-dda");
    assert_eq!(hf.sided, designcraft_doc::Sided::Double);
}

#[test]
fn test_format_table_page_subtitle() {
    // 1. Bilingual with standard prefixes
    let (sub1, slash1) =
        format_table_page_subtitle("Tabel 02.01 Wilayah Administratif", Some("Table 02.01 Administrative Area")).expect("bilingual subtitle");
    assert_eq!(sub1, "2.1 WILAYAH ADMINISTRATIF/ADMINISTRATIVE AREA");
    assert_eq!(slash1, Some("2.1 WILAYAH ADMINISTRATIF".chars().count()));

    // 2. 3-segment number
    let (sub2, slash2) =
        format_table_page_subtitle("Tabel 02.01.01 Wilayah Administratif", Some("Table 02.01.01 Administrative Area")).expect("3-segment subtitle");
    assert_eq!(sub2, "2.1.1 WILAYAH ADMINISTRATIF/ADMINISTRATIVE AREA");
    assert_eq!(slash2, Some("2.1.1 WILAYAH ADMINISTRATIF".chars().count()));

    // 3. Inline slash
    let (sub3, slash3) = format_table_page_subtitle("02.01 Wilayah Administratif / Administrative Area", None).expect("inline slash");
    assert_eq!(sub3, "2.1 WILAYAH ADMINISTRATIF/ADMINISTRATIVE AREA");
    assert_eq!(slash3, Some("2.1 WILAYAH ADMINISTRATIF".chars().count()));

    // 4. Single-language
    let (sub4, slash4) = format_table_page_subtitle("Tabel 02.01 Wilayah Administratif", None).expect("single language");
    assert_eq!(sub4, "2.1 WILAYAH ADMINISTRATIF");
    assert_eq!(slash4, None);

    // 5. Empty
    assert!(format_table_page_subtitle("", None).is_none());
    assert!(format_table_page_subtitle("   ", Some("")).is_none());
}

#[test]
fn test_table_page_generation_with_subtitle_and_no_chapter() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"facingPages": false, "pages": 1})).unwrap();

    let st = PubgenState {
        card1_records: vec![vec![
            "Tabel".into(),
            "02.01.01".into(),
            "Jumlah Rukun Warga (RW) dan Rukun Tetangga (RT) Menurut Desa/Kelurahan di Kecamatan Karawang Timur, 2024".into(),
            "02_01_01".into(),
            "".into(),
            "Number of Rukun Warga and Rukun Tetangga by Villages/Subdistricts in Karawang Timur District, 2024".into(),
            "".into(),
            "".into(),
            "Tabel 2 PEMERINTAHAN".into(),
            "Table 2 GOVERNMENT".into(),
            "Tabel 02.01 Wilayah Administratif".into(),
            "Table 02.01 Administrative Area".into(),
        ]],
        card1_headers: vec![
            "type".into(),
            "number".into(),
            "title".into(),
            "file".into(),
            "template".into(),
            "title_en".into(),
            "file_en".into(),
            "theme".into(),
            "chapter".into(),
            "chapter_en".into(),
            "section".into(),
            "section_en".into(),
        ],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_file_col: 3,
        card1_template_col: 4,
        card1_title_en_col: 5,
        card1_preset: 0, // Default 1 Row · 3 Columns
        card1_range_all: true,
        bilingual_output: true,
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages failed: {res:?}");

    let active = app.session.active().unwrap();
    let doc = &active.doc;
    let last_page = doc.page_count().saturating_sub(1);
    let (si, pi) = doc.page_loc(last_page).unwrap();
    let spread = &doc.spreads[si];
    let margin = spread.pages[pi].margin_rect();

    // 1. Verify subtitle item exists on the page
    let subtitle_item = spread.items.iter().find(|it| {
        if let Some(tf) = it.text_frame()
            && let Some(story) = doc.story(tf.story)
        {
            story.text.contains("WILAYAH ADMINISTRATIF")
        } else {
            false
        }
    });
    assert!(subtitle_item.is_some(), "Subtitle frame must exist on the page");
    let sub_it = subtitle_item.unwrap();
    let sub_bounds = sub_it.bounds();
    assert_eq!(sub_bounds.y0, margin.y0, "Subtitle must start at top margin");

    // 2. Verify subtitle text and styling (Indonesian Bold, English Bold Italic)
    let sub_story_id = sub_it.text_frame().unwrap().story;
    let sub_story = doc.story(sub_story_id).unwrap();
    assert_eq!(sub_story.text, "2.1 WILAYAH ADMINISTRATIF/ADMINISTRATIVE AREA");

    // Subtitle must NOT carry st.toc_style (it uses Basic Paragraph)
    let para_style = sub_story.paras.first().map(|p| p.style.as_str()).unwrap_or("");
    assert_ne!(para_style, st.toc_style, "Subtitle must NOT be tagged with toc_style");

    // Check English portion (/ADMINISTRATIVE AREA) styling
    let slash_pos = sub_story.text.find('/').unwrap();
    assert_eq!(&sub_story.text[slash_pos..], "/ADMINISTRATIVE AREA");
    let en_run = sub_story.chars.iter().find(|r| {
        let style = r.format.over.font_style.as_deref().unwrap_or("");
        style == "Bold Italic"
    });
    assert!(en_run.is_some(), "English portion from slash onward must be formatted Bold Italic: {:?}", sub_story.chars);

    // 3. Verify that Chapter Title (PEMERINTAHAN / GOVERNMENT) is NEVER added to the page!
    let has_chapter = spread.items.iter().any(|it| {
        if let Some(tf) = it.text_frame()
            && let Some(story) = doc.story(tf.story)
        {
            story.text.contains("PEMERINTAHAN") || story.text.contains("GOVERNMENT")
        } else {
            false
        }
    });
    assert!(!has_chapter, "Chapter title (PEMERINTAHAN / GOVERNMENT) must NOT be added to table page");

    // 4. Verify table header items (Kicker, Number, Title) are shifted down by 26pt
    let kicker_item = spread.items.iter().find(|it| {
        if let Some(tf) = it.text_frame()
            && let Some(story) = doc.story(tf.story)
        {
            story.text.contains("Tabel") && story.text.contains("Table")
        } else {
            false
        }
    });
    assert!(kicker_item.is_some(), "Table kicker frame must exist");
    assert_eq!(kicker_item.unwrap().bounds().y0, margin.y0 + 26.0, "Kicker must be shifted down by 26pt");

    let num_item = spread.items.iter().find(|it| {
        if let Some(tf) = it.text_frame()
            && let Some(story) = doc.story(tf.story)
        {
            story.text.trim() == "2.1.1"
        } else {
            false
        }
    });
    assert!(num_item.is_some(), "Table number frame 2.1.1 must exist");
    assert_eq!(num_item.unwrap().bounds().y0, margin.y0 + 26.0, "Table number must be shifted down by 26pt");

    let title_item = spread.items.iter().find(|it| {
        if let Some(tf) = it.text_frame()
            && let Some(story) = doc.story(tf.story)
        {
            story.text.contains("Jumlah Rukun Warga")
        } else {
            false
        }
    });
    assert!(title_item.is_some(), "Table title frame must exist");
    assert_eq!(title_item.unwrap().bounds().y0, margin.y0 + 26.0, "Table title must be shifted down by 26pt");
}

#[test]
fn test_kata_pengantar_dual_lang_generates_preface_page() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let temp_dir = tempfile::tempdir().unwrap();
    let id_rtf = temp_dir.path().join("B01.rtf");
    let en_rtf = temp_dir.path().join("B01_en.rtf");
    std::fs::write(&id_rtf, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Kata Pengantar publikasi resmi.}"#).unwrap();
    std::fs::write(&en_rtf, br#"{\rtf1\ansi\deff0 {\fonttbl {\f0 Arial;}}\f0\fs24 Official publication preface note.}"#).unwrap();

    let img1 = sample_image_path();
    let img2 = sample_image_path();

    let st = PubgenState {
        bilingual_output: false,
        card1_preset: 0,
        card1_range_all: true,
        card1_headers: vec![
            "type".into(),
            "number".into(),
            "title".into(),
            "file".into(),
            "template".into(),
            "title_en".into(),
            "file_en".into(),
            "pict1".into(),
            "pict2".into(),
        ],
        card1_records: vec![vec![
            "Note".into(),
            "01".into(),
            "Kata Pengantar".into(),
            id_rtf.to_string_lossy().to_string(),
            "".into(),
            "Preface".into(),
            en_rtf.to_string_lossy().to_string(),
            img1,
            img2,
        ]],
        card1_type_col: 0,
        card1_num_col: 1,
        card1_title_col: 2,
        card1_file_col: 3,
        card1_template_col: 4,
        card1_title_en_col: 5,
        card1_file_en_col: 6,
        ..Default::default()
    };

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages failed: {res:?}");

    let active = app.session.active().unwrap();
    let doc = &active.doc;

    // Page 1: Initial empty page from file.new
    // Page 2: Indonesian "Kata Pengantar"
    // Page 3: English "Preface"
    assert!(doc.page_count() >= 3, "Both Kata Pengantar and Preface pages must be generated: total {}", doc.page_count());

    let texts: Vec<String> = doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.to_uppercase().contains("KATA PENGANTAR")), "Must contain Indonesian title 'Kata Pengantar'");
    assert!(texts.iter().any(|t| t.contains("Kata Pengantar publikasi resmi")), "Must contain Indonesian RTF content");
    assert!(texts.iter().any(|t| t.to_uppercase().contains("PREFACE")), "Must contain English title 'Preface'");
    assert!(texts.iter().any(|t| t.contains("Official publication preface note")), "Must contain English RTF content");

    // Verify Kata Pengantar has 2 graphic frames: pict1 with boundingBox and pict2 floating with wrap None
    let (id_si, _) = doc.page_loc(1).unwrap();
    let id_graphics: Vec<_> = doc.spreads[id_si].items.iter().filter(|it| doc.page_of_item(it.id) == Some(1) && it.graphic().is_some()).collect();
    assert_eq!(id_graphics.len(), 2, "Indonesian page must contain officer photo and signature graphic frames");
    assert_eq!(id_graphics[0].wrap.mode, designcraft_doc::WrapMode::BoundingBox, "officer photo must have text wrap boundingBox");
    assert_eq!(id_graphics[1].wrap.mode, designcraft_doc::WrapMode::None, "signature must float above text with wrap None");

    // Verify Preface has 2 graphic frames: pict1 with boundingBox and pict2 floating with wrap None
    let (en_si, _) = doc.page_loc(2).unwrap();
    let en_graphics: Vec<_> = doc.spreads[en_si].items.iter().filter(|it| doc.page_of_item(it.id) == Some(2) && it.graphic().is_some()).collect();
    assert_eq!(en_graphics.len(), 2, "English Preface page must contain officer photo and signature graphic frames");
    assert_eq!(en_graphics[0].wrap.mode, designcraft_doc::WrapMode::BoundingBox, "officer photo must have text wrap boundingBox");
    assert_eq!(en_graphics[1].wrap.mode, designcraft_doc::WrapMode::None, "signature must float above text with wrap None");
}

#[test]
fn test_generated_table_page_title_expands_without_overset_and_pushes_table_down() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let temp_dir = tempfile::tempdir().unwrap();
    let cat_path = temp_dir.path().join("catalog.csv");
    let tbl_path = temp_dir.path().join("03_01.csv");

    let long_title_id = "Tabel 03.01 Jumlah Penduduk, Distribusi Penduduk, Kepadatan Penduduk, Rasio Jenis Kelamin Penduduk Menurut Desa/Kelurahan di Kecamatan Karawang Timur, 2025";
    let long_title_en =
        "Total Population, Population Distribution, Population Density, Population Sex Ratio by Village in Karawang Timur Sub-district, 2025";

    let tbl_content = "Desa/Kelurahan;Laki-Laki;Perempuan;Jumlah\nWarungbambu;5178;5259;10437\nKondangjaya;11874;11429;23303\n";
    std::fs::write(&tbl_path, tbl_content).unwrap();

    let cat_content = format!(
        "type,number,title,file,template,title_en\nTabel,03.01,\"{long_title_id}\",\"{}\",,\"{long_title_en}\"\n",
        tbl_path.to_string_lossy().replace('"', "\"\"")
    );
    std::fs::write(&cat_path, cat_content).unwrap();

    let mut st =
        PubgenState { card1_preset: 0, card1_range_all: true, bilingual_output: true, card1_auto_insert_tables: true, ..PubgenState::default() };
    load_card1_csv(&mut st, &cat_path.to_string_lossy());

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages failed: {res:?}");

    let active = app.session.active().unwrap();
    let doc = &active.doc;

    // Locate title frame (#slot:text:table_title) and table frame
    let mut title_frame: Option<(&designcraft_doc::Item, designcraft_doc::StoryId)> = None;
    let mut table_frame: Option<&designcraft_doc::Item> = None;

    for sp in &doc.spreads {
        for it in &sp.items {
            if it.label == "#slot:text:table_title"
                && let Some(tf) = it.text_frame()
            {
                title_frame = Some((it, tf.story));
            }
            if let Some(tf) = it.text_frame()
                && let Some(st) = doc.story(tf.story)
                && !st.tables.is_empty()
            {
                table_frame = Some(it);
            }
        }
    }

    assert!(title_frame.is_some(), "Title frame tagged with #slot:text:table_title must exist");
    assert!(table_frame.is_some(), "Auto-inserted table frame must exist");

    let (t_item, t_story) = title_frame.unwrap();
    let tbl_item = table_frame.unwrap();

    // Check title text: redundant "Tabel 03.01" prefix must be stripped so only the descriptive title remains
    let title_text = doc.story(t_story).unwrap().text.clone();
    assert!(
        !title_text.starts_with("Tabel 03.01") && !title_text.starts_with("Tabel"),
        "Table title column must strip redundant 'Tabel 03.01' prefix, got: {title_text:?}"
    );
    assert!(title_text.starts_with("Jumlah Penduduk"), "Table title must start directly with descriptive title, got: {title_text:?}");

    // 1. Title must NOT be overset (no overflow badge)
    assert!(!story_is_overset(&app, t_story), "Table title story must NOT be overset");

    // 2. Title frame must have expanded beyond initial 60pt to accommodate multiple lines
    let title_bounds = t_item.bounds();
    assert!(title_bounds.height() >= 55.0, "Title frame height ({}) must accommodate multi-line title", title_bounds.height());

    // 3. Table frame must sit below title frame with proper spacing
    let tbl_bounds = tbl_item.bounds();
    assert!(tbl_bounds.y0 >= title_bounds.y1, "Table y0 ({}) must sit below title y1 ({})", tbl_bounds.y0, title_bounds.y1);
}

#[test]
fn test_facing_page_table_layout_binds_consistently_to_page_margins() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    app.run("layout.documentSetup", json!({"facingPages": true})).unwrap();

    let temp_dir = tempfile::tempdir().unwrap();
    let cat_path = temp_dir.path().join("facing_catalog.csv");
    let tbl1_path = temp_dir.path().join("01_01.csv");
    let tbl2_path = temp_dir.path().join("01_02.csv");

    std::fs::write(&tbl1_path, "A;B\n1;2\n").unwrap();
    std::fs::write(&tbl2_path, "C;D\n3;4\n").unwrap();

    let cat_content = format!(
        "type,number,title,file\n\
DIV,1,Geografi,\n\
Tabel,01.01,Tabel Pertama,\"{}\"\n\
Tabel,01.02,Tabel Kedua,\"{}\"\n",
        tbl1_path.to_string_lossy().replace('"', "\"\""),
        tbl2_path.to_string_lossy().replace('"', "\"\""),
    );
    std::fs::write(&cat_path, cat_content).unwrap();

    let mut st = PubgenState { card1_preset: 0, card1_range_all: true, card1_auto_insert_tables: true, ..PubgenState::default() };
    load_card1_csv(&mut st, &cat_path.to_string_lossy());

    let res = execute_generate_pages(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_pages failed: {res:?}");

    let active = app.session.active().unwrap();
    let doc = &active.doc;

    // Verify all generated table title frames bind exactly to the page's margin.x0
    for (page_idx, sp) in doc.spreads.iter().enumerate() {
        for pg in &sp.pages {
            let margin_r = pg.margin_rect();
            for it in &sp.items {
                if it.label == "#slot:text:table_type" {
                    let b = it.bounds();
                    if b.x0 >= pg.bounds().x0 && b.x1 <= pg.bounds().x1 {
                        assert!(
                            (b.x0 - margin_r.x0).abs() < 1.0,
                            "Page {page_idx} table type x0 ({}) must bind to page margin.x0 ({})",
                            b.x0,
                            margin_r.x0
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn test_substitute_a02_placeholders() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"pages": 6})).unwrap();
    // Pages 0..3: lowerRoman (i..iv), Pages 3..6: arabic (1..3)
    app.run("layout.section", json!({"page": 1, "startNumber": 1, "style": "lowerRoman"})).unwrap();
    app.run("layout.section", json!({"page": 4, "startNumber": 1, "style": "arabic"})).unwrap();

    let frame_res = app.run("frame.create", json!({"spread": 0, "rect": [36.0, 36.0, 500.0, 400.0], "content": "text"})).unwrap();
    let fid = frame_res.get("id").and_then(Value::as_u64).unwrap();
    app.run(
            "text.insert",
            json!({
                "frame": fid,
                "text": "Katalog/Catalogue: [no_catalogue]\nISSN: [ISSN]\nNomor Publikasi/Publication Number: [volume]\nJumlah Halaman/Number of Pages: [last_roman]+[last_page] halaman/pages\nTotal Pages: [last_roman]+ [last_arabic] pages"
            }),
        )
        .unwrap();

    let st = PubgenState {
        cover_catalogue: "1102001.3215113".into(),
        cover_code_num: "2828-7436".into(),
        cover_volume: "Volume 23, 2026".into(),
        ..PubgenState::default()
    };
    substitute_a02_placeholders(&mut app, &st);

    let active = app.session.active().unwrap();
    let txt = &active.doc.stories.values().next().unwrap().text;
    assert!(txt.contains("Katalog/Catalogue: 1102001.3215113"), "got: {txt}");
    assert!(txt.contains("ISSN: 2828-7436"), "got: {txt}");
    assert!(txt.contains("Nomor Publikasi/Publication Number: Volume 23, 2026"), "got: {txt}");
    assert!(txt.contains("Jumlah Halaman/Number of Pages: iii+3 halaman/pages"), "got: {txt}");
    assert!(txt.contains("Total Pages: iii+ 3 pages"), "got: {txt}");
}
