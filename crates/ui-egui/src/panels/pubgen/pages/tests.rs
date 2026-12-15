#[allow(clippy::wildcard_imports)]
use super::super::*;
use super::*;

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
fn test_bilingual_legend_labels_have_italic_english() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"width": 595.28, "height": 841.89})).unwrap();

    let spec = super::super::charts::spec::ChartSpec {
        chart_type: super::super::charts::spec::ChartType::BarClustered,
        title_id: "Grafik Penduduk".into(),
        title_en: "Population Chart".into(),
        category_col: "A".into(),
        series: vec![
            super::super::charts::spec::SeriesSpec { col: "B".into(), label_id: "Laki-laki".into(), label_en: "Male".into() },
            super::super::charts::spec::SeriesSpec { col: "C".into(), label_id: "Perempuan".into(), label_en: "Female".into() },
        ],
        data_start_row: 1,
        data_end_row: 2,
        value_format: super::super::charts::spec::ValueFormat::Number,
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

    let layout = super::super::charts::layout::compute_layout(&spec, &categories, &values, margin, true).unwrap();
    super::super::charts::emitter::emit_chart(&mut app.session, 0, &spec, &layout, &[], true, "Lato").unwrap();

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

    let spec = super::super::charts::spec::ChartSpec {
        chart_type: super::super::charts::spec::ChartType::BarClustered,
        title_id: "Grafik".into(),
        title_en: "".into(),
        category_col: "A".into(),
        series: vec![super::super::charts::spec::SeriesSpec { col: "B".into(), label_id: "Val".into(), label_en: "".into() }],
        data_start_row: 1,
        data_end_row: 2,
        value_format: super::super::charts::spec::ValueFormat::Number,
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

    let layout = super::super::charts::layout::compute_layout(&spec, &categories, &values, margin, false).unwrap();
    assert!(layout.x_tick_labels[0].rotated, "Label longer than 12 chars must have rotated flag");

    let _ = super::super::charts::emitter::emit_chart(&mut app.session, 0, &spec, &layout, &[], false, "Lato").unwrap();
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
