//! Unit tests for Pubgen cover generation.

use super::super::state::default_cover_title;
#[allow(clippy::wildcard_imports)]
use super::super::*;
use designcraft_imagegen as imagegen;

use super::brs_and_ai::add_cover_text_frame;
use super::render::{contrast_ratio, relative_luminance};
#[allow(clippy::wildcard_imports)]
use super::*;

#[test]
fn test_cover_card_carries_one_title_and_a_second_title_line() {
    let st = PubgenState::default();
    // The card takes a single headline and keeps the second headline line, with its dummy text.
    assert_eq!(st.cover_title, default_cover_title());
    assert_eq!(st.cover_title2, "Title 2");
}

#[test]
fn test_export_design_3_sample() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let mut st = PubgenState {
        cover_style: 5,
        cover_color_primary: "#6c5ce7".into(),
        cover_color_accent: "#a29bfe".into(),
        cover_color_dark: "#1e293b".into(),
        ..PubgenState::default()
    };
    st.cover_image_skyline = root.join("outputs").join("city_skyline.jpg").to_string_lossy().to_string();
    st.cover_image_logo = root.join("outputs").join("bps_logo.png").to_string_lossy().to_string();
    execute_generate_cover(&mut app, &st).unwrap();
    let _ = app.run("layout.pages.delete", json!({"page": 1}));
    // A scratch file, never `design-3.designcraft`: running the tests used to overwrite that
    // tracked sample with every run (the scratch document is the default page size, not the
    // size the sample was drawn at), so the export must not touch it.
    let path = std::env::temp_dir().join(format!("designcraft-cover-style-5-{}.designcraft", std::process::id()));
    let res = app.run("file.saveAs", json!({"path": path.to_string_lossy()}));
    assert!(res.is_ok(), "Failed to save: {res:?}");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn test_export_design_4_sample() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let st = PubgenState {
        cover_style: 6,
        cover_image_skyline: root.join("outputs").join("city_skyline.jpg").to_string_lossy().to_string(),
        cover_image_logo: root.join("outputs").join("bps_logo.png").to_string_lossy().to_string(),
        ..PubgenState::default()
    };
    execute_generate_cover(&mut app, &st).unwrap();
    let _ = app.run("layout.pages.delete", json!({"page": 1}));
    // A scratch file, never `design-4.designcraft`: that one is the hand-authored reference this
    // style was derived from, so the export must not overwrite it.
    let path = std::env::temp_dir().join(format!("designcraft-cover-style-6-{}.designcraft", std::process::id()));
    let res = app.run("file.saveAs", json!({"path": path.to_string_lossy()}));
    assert!(res.is_ok(), "Failed to save: {res:?}");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn test_cover_style_8_text_is_options_only() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let st = PubgenState { cover_style: BUSINESS_STYLE, ..PubgenState::default() };
    execute_generate_cover(&mut app, &st).unwrap();

    let active = app.session.active().unwrap();
    let allowed = [
        "KECAMATAN",
        "KABUPATEN",
        "KARAWANG TIMUR",
        "KARAWANG\nTIMUR",
        "2026",
        "VOLUME 23",
        "KATALOG BPS",
        "ISSN",
        "ISBN",
        "BADAN PUSAT STATISTIK",
        "DALAM ANGKA",
        "TITLE 2",
        "20",
        "26",
    ];
    for story in active.doc.stories.values() {
        if story.text.is_empty() {
            continue;
        }
        for banned in ["COMPANY NAME", "YOUR HEADLINE HERE", "LOREM IPSUM", "BUSINESS REPORT 2050"] {
            assert!(!story.text.contains(banned), "template text '{banned}' must not reach the cover: {}", story.text);
        }
        let upper = story.text.to_uppercase();
        assert!(allowed.iter().any(|a| upper.contains(a)), "text must come from the cover options: {}", story.text);
    }

    // The headline title stays on one full-width line (it used to hyphenate across two).
    let title = active.doc.stories.values().find(|s| s.text.contains("KARAWANG")).expect("the title story");
    assert!(!title.text.contains('\n'), "the headline title stays on one line: {}", title.text);

    // Every object on the cover is upright: the wedges carry the angles, not the type.
    let turned = active.doc.spreads.iter().flat_map(|s| s.items.iter()).any(|it| designcraft_geom::decompose::decompose(it.xf).rotation.abs() > 1.0);
    assert!(!turned, "every object on the Business Report cover is upright");
}

#[test]
fn test_export_design_5_sample() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    // A4: the size the cover designs are drawn for.
    app.run("file.new", json!({"width": 595.275591, "height": 841.889764})).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let mut st = PubgenState {
        cover_style: HORIZON_STYLE,
        cover_image_skyline: root.join("outputs").join("city_skyline.jpg").to_string_lossy().to_string(),
        cover_image_logo: root.join("outputs").join("bps_logo.png").to_string_lossy().to_string(),
        ..PubgenState::default()
    };
    apply_report_palette(&mut st);
    execute_generate_cover(&mut app, &st).unwrap();
    let _ = app.run("layout.pages.delete", json!({"page": 1}));
    // A scratch file, never `design-5.designcraft`: that one is the traced reference this style
    // was derived from, so the export must not overwrite it.
    let path = std::env::temp_dir().join(format!("designcraft-cover-style-7-{}.designcraft", std::process::id()));
    let res = app.run("file.saveAs", json!({"path": path.to_string_lossy()}));
    assert!(res.is_ok(), "Failed to save: {res:?}");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn test_cover_style_9_text_is_options_only() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let st = PubgenState { cover_style: URBAN_STYLE, ..PubgenState::default() };
    execute_generate_cover(&mut app, &st).unwrap();

    let active = app.session.active().unwrap();
    let allowed = ["KECAMATAN", "KARAWANG", "2026", "20", "26", "VOLUME", "KATALOG", "ISSN", "ISBN", "BADAN PUSAT", "DALAM ANGKA", "TITLE 2"];
    for story in active.doc.stories.values() {
        if story.text.is_empty() {
            continue;
        }
        let upper = story.text.to_uppercase();
        assert!(allowed.iter().any(|a| upper.contains(a)), "text must come from the cover options: {}", story.text);
    }
}

#[test]
fn test_cover_style_10_uses_the_tri_color_template() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let st = PubgenState {
        cover_style: TRICOLOR_STYLE,
        cover_title: "KECAMATAN KARAWANG TIMUR".into(),
        cover_title2: "DALAM ANGKA".into(),
        ..PubgenState::default()
    };
    let res = execute_generate_cover(&mut app, &st);
    assert!(res.is_ok(), "Tri-Color Bands must apply its template: {res:?}");

    let active = app.session.active().unwrap();
    // The template brings its own three-colour swatches.
    for name in ["Cover Blue", "Cover Green", "Cover Orange"] {
        assert!(active.doc.swatches.iter().any(|s| s.name == name), "swatch `{name}` comes with the template");
    }
    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("KARAWANG TIMUR")), "the headline is bound: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("DALAM ANGKA")), "the second headline line is bound: {texts:?}");
}

#[test]
fn test_cover_style_11_uses_the_prism_diamonds_template() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let st = PubgenState {
        cover_style: PRISM_STYLE,
        cover_title: "KESEJAHTERAAN RAKYAT".into(),
        cover_title2: "DALAM ANGKA".into(),
        ..PubgenState::default()
    };
    let res = execute_generate_cover(&mut app, &st);
    assert!(res.is_ok(), "Prism Diamonds must apply its template: {res:?}");

    let active = app.session.active().unwrap();
    // The template brings its own midnight and jewel swatches.
    for name in ["Prism Night", "Prism Deep", "Prism Blue", "Prism Green", "Prism Orange", "Prism Mint", "Prism Ice", "Prism Sky"] {
        assert!(active.doc.swatches.iter().any(|s| s.name == name), "swatch `{name}` comes with the template");
    }
    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("KESEJAHTERAAN RAKYAT")), "the headline is bound: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("DALAM ANGKA")), "the second headline line is bound: {texts:?}");
    // The photograph is cut as a diamond, not boxed in a rectangle.
    let hero = active
        .doc
        .spreads
        .iter()
        .flat_map(|s| s.items.iter())
        .find(|it| it.label == "#slot:image:hero")
        .expect("the hero photograph frame comes with the template");
    assert_eq!(hero.path.subpaths.first().map(|p| p.anchors.len()), Some(4), "the hero frame is a diamond");
}

#[test]
fn test_cover_style_12_uses_the_quarter_stack_template() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let st = PubgenState {
        cover_style: QUARTER_STYLE,
        cover_title: "KESEJAHTERAAN RAKYAT".into(),
        cover_title2: "DALAM ANGKA".into(),
        ..PubgenState::default()
    };
    let res = execute_generate_cover(&mut app, &st);
    assert!(res.is_ok(), "Quarter Stack must apply its template: {res:?}");

    let active = app.session.active().unwrap();
    // The template brings its own warm palette.
    for name in ["Stack Paper", "Stack Ink", "Stack Clay", "Stack Marigold", "Stack Sage", "Stack Blush", "Stack Teal"] {
        assert!(active.doc.swatches.iter().any(|s| s.name == name), "swatch `{name}` comes with the template");
    }
    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("KESEJAHTERAAN RAKYAT")), "the headline is bound: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("DALAM ANGKA")), "the second headline line is bound: {texts:?}");
    // The photograph sits in a card with exactly one rounded corner.
    let hero = active
        .doc
        .spreads
        .iter()
        .flat_map(|s| s.items.iter())
        .find(|it| it.label == "#slot:image:hero")
        .expect("the hero photograph frame comes with the template");
    let rounded = hero.corners.corners.iter().filter(|c| c.shape != designcraft_geom::corners::CornerShape::None).count();
    assert_eq!(rounded, 1, "the hero card rounds one corner only: {:?}", hero.corners.corners);
}

#[test]
fn test_cover_style_6_text_is_options_only() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let st = PubgenState { cover_style: 6, ..PubgenState::default() };
    execute_generate_cover(&mut app, &st).unwrap();

    let active = app.session.active().unwrap();
    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    // The only sources of cover text: the Publication Cover options and the fixed suffix.
    let allowed = [
        "KECAMATAN",
        "KABUPATEN",
        "KARAWANG TIMUR",
        "KARAWANG\nTIMUR",
        "2026",
        "VOLUME 23",
        "KATALOG BPS",
        "ISSN",
        "ISBN",
        "BADAN PUSAT STATISTIK",
        "DALAM ANGKA",
        "TITLE 2",
    ];
    for text in &texts {
        if text.is_empty() {
            continue;
        }
        // Nothing from the reference template survives: no brand, no lorem, no subtitle.
        for banned in ["COMPANY NAME", "YOUR HEADLINE HERE", "LOREM IPSUM", "BUSINESS REPORT"] {
            assert!(!text.contains(banned), "template text '{banned}' must not reach the cover: {text}");
        }
        let upper = text.to_uppercase();
        assert!(allowed.iter().any(|a| upper.contains(a)), "text must come from the cover options: {text}");
    }

    // The year sits upright and centred in the forward wedge, and the title runs on one line.
    let year = active.doc.stories.values().find(|s| s.text == "2026").expect("the year story");
    assert_eq!(year.paras[0].para.align, Some(designcraft_doc::Align::Center), "the year is centred in the wedge");
    let title = active.doc.stories.values().find(|s| s.text.contains("KARAWANG")).expect("the title story");
    assert!(!title.text.contains('\n'), "the headline title stays on one line: {}", title.text);

    let turned = active.doc.spreads.iter().flat_map(|s| s.items.iter()).any(|it| designcraft_geom::decompose::decompose(it.xf).rotation.abs() > 1.0);
    assert!(!turned, "every object on the Diagonal Arrow cover is upright");
}

#[test]
fn test_cover_style_7_text_is_options_only_and_position_locked() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let st = PubgenState { cover_style: HORIZON_STYLE, ..PubgenState::default() };
    execute_generate_cover(&mut app, &st).unwrap();

    let active = app.session.active().unwrap();
    let (si, pi) = active.doc.page_loc(0).unwrap();
    let page = active.doc.spreads[si].pages[pi].bounds();

    // Nothing but the cover options and the fixed suffix reaches the page.
    let allowed = [
        "KECAMATAN",
        "KABUPATEN",
        "KARAWANG TIMUR",
        "KARAWANG\nTIMUR",
        "2026",
        "VOLUME 23",
        "KATALOG BPS",
        "ISSN",
        "ISBN",
        "BADAN PUSAT STATISTIK",
        "DALAM ANGKA",
        "TITLE 2",
    ];
    for story in active.doc.stories.values() {
        if story.text.is_empty() {
            continue;
        }
        for banned in ["COMPANY NAME", "YOUR HEADLINE HERE", "LOREM IPSUM", "BUSINESS REPORT"] {
            assert!(!story.text.contains(banned), "template text '{banned}' must not reach the cover: {}", story.text);
        }
        let upper = story.text.to_uppercase();
        assert!(allowed.iter().any(|a| upper.contains(a)), "text must come from the cover options: {}", story.text);
    }

    // Bounds of every text frame, keyed by the story it flows.
    let placed: Vec<(String, designcraft_geom::Rect)> = active.doc.spreads[si]
        .items
        .iter()
        .filter_map(|it| match &it.content {
            designcraft_doc::Content::Text(tf) => active.doc.story(tf.story).map(|s| (s.text.clone(), it.bounds())),
            _ => None,
        })
        .collect();
    let frame =
        |needle: &str| placed.iter().find(|(text, _)| text.contains(needle)).map(|(_, r)| *r).unwrap_or_else(|| panic!("no frame holds '{needle}'"));
    let frame_exact = |text_wanted: &str| {
        placed.iter().find(|(text, _)| text == text_wanted).map(|(_, r)| *r).unwrap_or_else(|| panic!("no frame holds exactly '{text_wanted}'"))
    };

    // Position lock: catalogue, then ISSN/ISBN, in the top-right corner over the photograph.
    let cat = frame("Katalog BPS");
    let code = frame("ISSN");
    assert!(cat.y1 < page.y0 + 60.0 && cat.x0 > page.center().x, "the catalogue sits in the top-right: {cat:?}");
    assert!(code.y0 >= cat.y1 - 1.0 && code.y1 < page.y0 + 70.0, "ISSN/ISBN sit under the catalogue: {code:?}");

    // Headline: the title and its second line down the left of the dark block.
    let title = placed
        .iter()
        .find(|(text, _)| text.to_uppercase().contains("KARAWANG") && !text.to_uppercase().contains("BADAN PUSAT"))
        .map(|(_, r)| *r)
        .unwrap_or_else(|| panic!("no headline frame holds 'KARAWANG': {placed:?}"));
    let suffix = frame("Title 2");
    assert!(title.y0 < suffix.y0 && title.y1 <= suffix.y0 + 5.0, "headline order: {title:?} {suffix:?}");
    assert!(suffix.y1 < page.y0 + 740.0, "the headline sits inside the dark block: {suffix:?}");

    // Year in the accent block, with the volume directly underneath it.
    let year = frame_exact("2026");
    let volume = frame("Volume");
    assert!(year.x0 > page.center().x, "the year sits in the accent block: {year:?}");
    assert!(volume.y0 > year.y0 && volume.y1 > year.y1 && volume.y0 < year.y1 + 20.0, "the volume sits directly under the year: {year:?} {volume:?}");

    // Position lock: agency logo text in the bottom-left corner.
    let agency = frame("BADAN PUSAT STATISTIK");
    assert!(agency.y0 > page.y0 + 700.0 && agency.x0 < page.center().x, "the agency sits in the bottom-left: {agency:?}");

    // Every object is upright: nothing on this cover is rotated.
    let turned = active.doc.spreads.iter().flat_map(|s| s.items.iter()).any(|it| designcraft_geom::decompose::decompose(it.xf).rotation.abs() > 1.0);
    assert!(!turned, "every object on the Modern Horizon cover is upright");
}

/// A paragraph list nests chapter titles over the heading styles the RTF imports carry.
#[test]
fn test_cover_bilingual() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    // 1. Single Lang mode (bilingual_output = false)
    let mut st = PubgenState {
        cover_style: 0,
        cover_title: "KARAWANG TIMUR".into(),
        cover_title2: "DALAM ANGKA".into(),
        cover_title_en: "IN FIGURES".into(),
        bilingual_output: false,
        ..Default::default()
    };

    let res = execute_generate_cover(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_cover single lang should succeed: {res:?}");

    let active = app.session.active().unwrap();
    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("KARAWANG TIMUR")), "Should contain ID title: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("DALAM ANGKA")), "Should contain ID title2: {texts:?}");
    assert!(!texts.iter().any(|t| t.contains("IN FIGURES")), "Should NOT contain title_en when bilingual_output is false: {texts:?}");

    // 2. Dual Lang mode (bilingual_output = true)
    let mut app_dual = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app_dual.run("file.new", json!({})).unwrap();
    st.bilingual_output = true;

    let res_dual = execute_generate_cover(&mut app_dual, &st);
    assert!(res_dual.is_ok(), "execute_generate_cover dual lang should succeed: {res_dual:?}");

    let active_dual = app_dual.session.active().unwrap();
    let texts_dual: Vec<String> = active_dual.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts_dual.iter().any(|t| t.contains("KARAWANG TIMUR")), "Should contain ID title: {texts_dual:?}");
    assert!(texts_dual.iter().any(|t| t.contains("DALAM ANGKA")), "Should contain ID title2: {texts_dual:?}");
    assert!(texts_dual.iter().any(|t| t.contains("IN FIGURES")), "Should contain title_en in bilingual mode: {texts_dual:?}");

    // 3. User scenario: title2 in template already contains the English title (test across all 13 styles)
    for style in 0..13 {
        let mut app_s = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app_s.run("file.new", json!({})).unwrap();
        let st_s = PubgenState {
            cover_style: style,
            cover_title: "KECAMATAN KARAWANG".into(),
            cover_title2: "EAST KARAWANG DISTRICT IN FIGURES".into(),
            cover_title_en: "EAST KARAWANG DISTRICT IN FIGURES".into(),
            bilingual_output: true,
            ..Default::default()
        };
        let res_s = execute_generate_cover(&mut app_s, &st_s);
        assert!(res_s.is_ok(), "Style {style} should succeed: {res_s:?}");
        let active_s = app_s.session.active().unwrap();
        let texts_s: Vec<String> = active_s.doc.stories.values().map(|s| s.text.clone()).collect();
        let count_en = texts_s.iter().filter(|t| t.contains("EAST KARAWANG DISTRICT IN FIGURES")).count();
        assert_eq!(count_en, 1, "Style {style}: English title must appear exactly once, got {count_en}: {texts_s:?}");
        let en_story = active_s.doc.stories.values().find(|s| s.text.contains("EAST KARAWANG DISTRICT IN FIGURES")).unwrap();
        let has_bold_italic = en_story.chars.iter().any(|r| r.format.over.font_style.as_deref() == Some("Bold Italic"));
        assert!(has_bold_italic, "Style {style}: English title runs must be Bold Italic: {:?}", en_story.chars);
    }
}

/// A facing document keeps the back cover on the left (verso) page of a spread of its own, as
/// page 1 keeps the front cover on the right.
#[test]
fn the_back_cover_lands_on_a_left_page_of_its_own_spread() {
    for pages in 2..=6usize {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({ "preset": "A4", "pages": pages, "facingPages": true })).unwrap();
        let st = PubgenState::default();
        execute_generate_back_cover(&mut app, &st).unwrap();
        let active = app.session.active().unwrap();
        let doc = &active.doc;
        let last = doc.page_count() - 1;
        assert_eq!(doc.page(last).map(|p| p.side), Some(designcraft_doc::PageSide::Left), "{pages} pages: the back cover is page {}", last + 1);
        assert_eq!(doc.page_loc(last).map(|(si, _)| doc.spreads[si].pages.len()), Some(1), "{pages} pages: the back cover has a spread of its own");
    }
}

/// The back cover copies the front cover's shapes on every page count, not only the odd ones:
/// a facing document with an even page count used to leave the copies on the last body page.
#[test]
fn the_back_cover_copies_the_front_cover_shapes_on_any_page_count() {
    for pages in 2..=6usize {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({ "preset": "A4", "pages": pages, "facingPages": true })).unwrap();
        app.run("frame.create", json!({ "spread": 0, "rect": [36.0, 36.0, 300.0, 200.0] })).unwrap();
        execute_generate_back_cover(&mut app, &PubgenState::default()).unwrap();
        let active = app.session.active().unwrap();
        let doc = &active.doc;
        let last = doc.page_count() - 1;
        assert_eq!(doc.page(last).map(|p| p.side), Some(designcraft_doc::PageSide::Left), "{pages} pages: the back cover is page {}", last + 1);
        assert_eq!(doc.page_loc(last).map(|(si, _)| doc.spreads[si].pages.len()), Some(1), "{pages} pages: the back cover has a spread of its own");
        let (si, pi) = doc.page_loc(last).unwrap();
        let sp = &doc.spreads[si];
        let copied = sp.items.iter().any(|it| {
            let b = it.bounds();
            sp.page_at_x(b.center().x) == Some(pi) && (b.width() - 264.0).abs() < 2.0 && (b.height() - 164.0).abs() < 2.0
        });
        assert!(copied, "{pages} pages: the back cover (page {}) has no copy of the front-cover shape", last + 1);
    }
}

/// The back cover removes the cover text frames it copies. Leaving their stories behind made
/// the saved document reopen as "not a DesignCraft document: no such item".
#[test]
fn the_back_cover_leaves_no_story_pointing_at_a_removed_frame() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({ "preset": "A4", "pages": 2, "facingPages": true })).unwrap();
    add_cover_text_frame(
        &mut app,
        0,
        [36.0, 36.0, 300.0, 120.0],
        "Judul",
        CoverTextStyle { color: "#FFFFFF", font_family: "Arial", font_style: "Bold", size: 18.0, leading: None, tracking: None, align: "left" },
    )
    .unwrap();
    execute_generate_back_cover(&mut app, &PubgenState::default()).unwrap();
    let active = app.session.active().unwrap();
    active.doc.check().expect("the back cover leaves a document that opens");
}

/// The three back-cover text frames pick their colour from what is actually painted behind them:
/// the brand colour where it reads, a contrast-adjusted shade of it where it does not (WCAG AA,
/// 4.5:1), instead of the front cover's colour whatever it happens to sit on.
#[test]
fn the_back_cover_text_colour_adapts_to_its_backdrop() {
    for fill in ["#122647", "#FFFFFF"] {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({ "preset": "A4", "pages": 2, "facingPages": true })).unwrap();
        app.run("frame.create", json!({ "spread": 0, "rect": [0.0, 0.0, 595.0, 842.0] })).unwrap();
        let _ = app.run("object.color", json!({ "color": fill, "target": "fill" }));
        execute_generate_back_cover(&mut app, &PubgenState::default()).unwrap();

        let active = app.session.active().unwrap();
        let doc = &active.doc;
        let last = doc.page_count() - 1;
        let (si, _) = doc.page_loc(last).unwrap();
        let lum_of = |swatch: &str| {
            doc.resolve_color(swatch, 1.0).map(|c| c.to_rgb()).map(|rgb| relative_luminance([rgb[0] as f64, rgb[1] as f64, rgb[2] as f64]))
        };
        let backdrop = designcraft_color::Color::from_hex(fill)
            .map(|c| c.to_rgb())
            .map(|rgb| relative_luminance([rgb[0] as f64, rgb[1] as f64, rgb[2] as f64]))
            .expect("the test backdrop colour parses");
        let mut checked = 0;
        for it in &doc.spreads[si].items {
            if !matches!(it.label.as_str(), "#slot:back_cover:agency" | "#slot:back_cover:address" | "#slot:back_cover:code") {
                continue;
            }
            let designcraft_doc::Content::Text(tf) = &it.content else { continue };
            let Some(story) = doc.story(tf.story) else { continue };
            let Some(swatch) = story.chars.first().and_then(|c| c.format.over.fill.clone()) else { continue };
            let Some(lum) = lum_of(&swatch) else { continue };
            let ratio = contrast_ratio(lum, backdrop);
            assert!(ratio >= 4.5, "{}: {swatch} on {fill} has contrast {ratio:.2}, below WCAG AA", it.label);
            checked += 1;
        }
        assert_eq!(checked, 3, "all three back-cover text frames were checked over {fill}");
    }
}

#[test]
fn test_cover_include_inside_and_back_cover_generation() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let st = PubgenState {
        cover_style: 0,
        cover_color_primary: "#1e3a8a".into(),
        cover_color_accent: "#d97706".into(),
        cover_image_skyline: "plan/pubgen/samples/images/bps_logo.png".into(),
        cover_include_inside_back: true,
        cover_image_back: "plan/pubgen/samples/images/se2026.png".into(),
        cover_office_address: "Jl. Cakradireja No.36 Karawang 41312\nJawa Barat".into(),
        cover_code_type: 0,
        cover_code_num: "2807-6302".into(),
        ..Default::default()
    };

    let res = execute_generate_cover(&mut app, &st);
    assert!(res.is_ok(), "Cover generation with inside and back cover should succeed: {res:?}");

    let active = app.session.active().unwrap();
    // Document should now have 4 pages: Front Cover, Inside Cover, initial page, Back Cover
    assert_eq!(active.doc.page_count(), 4, "Expected 4 pages (Front, Inside, initial page, Back)");
    assert_eq!(find_back_cover_page(&active.doc), Some(3), "Back cover must be the last page (page 3)");

    // Spread 0: Front Cover
    let sp0 = &active.doc.spreads[0];
    assert_eq!(sp0.pages[0].margins, designcraft_doc::Margins::uniform(0.0));

    // Spread 1: Inside Cover
    let sp1 = &active.doc.spreads[1];
    assert_eq!(sp1.pages[0].margins, designcraft_doc::Margins::uniform(0.0));
    // All unassigned vector shapes on Inside Cover must have Fill [Paper] and Black stroke
    for it in &sp1.items {
        if matches!(it.content, designcraft_doc::Content::Unassigned) {
            assert_eq!(it.fill.swatch, "[Paper]", "Inside cover shape must have white fill: {:?}", it.id);
            assert_eq!(it.stroke.swatch, designcraft_color::swatch::BLACK, "Inside cover shape must have black stroke");
            assert_eq!(it.stroke.weight, 1.0);
        }
    }

    // Last Spread: Back Cover
    let sp_back = active.doc.spreads.last().unwrap();
    assert_eq!(sp_back.pages[0].margins, designcraft_doc::Margins::uniform(0.0));

    // All items on Back Cover must have locked = true
    for it in &sp_back.items {
        assert!(it.locked, "Item {:?} on Back Cover must be locked", it.id);
    }

    fn has_white_unassigned(it: &designcraft_doc::Item) -> bool {
        if matches!(it.content, designcraft_doc::Content::Unassigned) && it.fill.swatch == "[Paper]" {
            return true;
        }
        if let designcraft_doc::Content::Group { items } = &it.content {
            return items.iter().any(|sub| has_white_unassigned(sub));
        }
        false
    }

    // Shapes that had image background (hero frame) must be converted to white fill ([Paper])
    let has_white_shape = sp_back.items.iter().any(|it| has_white_unassigned(it));
    assert!(has_white_shape, "Back cover must have white shape converted from image background");

    // Must contain graphic frames (top-right stack, center slogan, camera placeholder, office logo)
    let graphic_frames_count = sp_back.items.iter().filter(|it| matches!(it.content, designcraft_doc::Content::Graphic(_))).count();
    assert!(graphic_frames_count >= 4, "Back cover must have at least 4 graphic frames (got {graphic_frames_count})");

    // Must contain text frames for agency name, office address, and ISSN/ISBN
    let text_frames_count = sp_back.items.iter().filter(|it| matches!(it.content, designcraft_doc::Content::Text(_))).count();
    assert!(text_frames_count >= 3, "Back cover must have at least 3 text frames (agency, address, ISSN)");

    let ph = sp_back.pages[0].height;
    let pw = sp_back.pages[0].width;

    // Verify Office Logo position at bottom left:
    let logo_item = sp_back.items.iter().find(|it| it.label == "#slot:back_cover:logo").expect("Logo item on back cover");
    assert!(logo_item.bounds().y0 >= ph - 110.0, "Logo must be at bottom left (y0: {})", logo_item.bounds().y0);
    assert!((logo_item.bounds().x0 - 36.0).abs() < 1.0, "Logo x0 must be at margin 36");

    // Verify Office Name position at bottom left beside logo:
    let agency_item = sp_back.items.iter().find(|it| it.label == "#slot:back_cover:agency").expect("Agency item on back cover");
    assert!(agency_item.bounds().y0 >= ph - 110.0, "Agency name must be at bottom left (y0: {})", agency_item.bounds().y0);
    assert!(agency_item.bounds().x0 >= 80.0, "Agency name x0 must be beside logo");

    // Verify Office Address position below logo & name on bottom left:
    let addr_item = sp_back.items.iter().find(|it| it.label == "#slot:back_cover:address").expect("Address item on back cover");
    assert!(addr_item.bounds().y0 >= ph - 65.0, "Address must be below logo and name (y0: {})", addr_item.bounds().y0);
    assert!((addr_item.bounds().x0 - 36.0).abs() < 1.0, "Address x0 must be at margin 36");
    if let designcraft_doc::Content::Text(tf) = &addr_item.content {
        let story = active.doc.story(tf.story).expect("Address story");
        for r in &story.chars {
            assert_eq!(r.format.over.font_style.as_deref(), Some("Regular"), "Address must not be bold");
            assert!(r.format.over.size.unwrap_or(0.0) <= 8.0, "Address must use standard font size");
        }
    }

    // Verify ISSN/ISBN position at bottom right side:
    let code_item = sp_back.items.iter().find(|it| it.label == "#slot:back_cover:code").expect("Code item on back cover");
    assert!(code_item.bounds().x0 >= pw - 180.0, "ISSN must be on bottom right side (x0: {})", code_item.bounds().x0);
    assert!(code_item.bounds().y0 >= ph - 65.0, "ISSN must be on bottom right side (y0: {})", code_item.bounds().y0);
    if let designcraft_doc::Content::Text(tf) = &code_item.content {
        let story = active.doc.story(tf.story).expect("ISSN story");
        for r in &story.chars {
            assert_eq!(r.format.over.font_style.as_deref(), Some("Regular"), "ISSN must not be bold");
            assert!(r.format.over.size.unwrap_or(0.0) <= 8.0, "ISSN must use standard font size");
        }
        for p in &story.paras {
            assert_eq!(p.para.align, Some(designcraft_doc::Align::Right), "ISSN must be right-aligned");
        }
    }

    // Test that adding body pages afterwards still keeps Back Cover at the very end
    app.run("layout.pages.insert", json!({"count": 2})).unwrap();
    ensure_back_cover_at_end(&mut app);
    let active2 = app.session.active().unwrap();
    assert_eq!(active2.doc.page_count(), 6, "Now 6 pages total");
    assert_eq!(find_back_cover_page(&active2.doc), Some(5), "Back cover must move to the last page (page 5)");
}

fn cover_replace_state(style: usize, include: bool, replace: bool) -> PubgenState {
    PubgenState {
        cover_style: style,
        cover_image_skyline: "plan/pubgen/samples/images/bps_logo.png".into(),
        cover_image_back: "plan/pubgen/samples/images/se2026.png".into(),
        cover_include_inside_back: include,
        cover_replace: replace,
        ..Default::default()
    }
}

#[test]
fn test_cover_replace_swaps_the_front_cover_in_place() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let st = cover_replace_state(0, false, false);
    execute_generate_cover(&mut app, &st).unwrap();
    assert_eq!(app.session.active().unwrap().doc.page_count(), 2, "cover + the initial body page");

    // Replace checked: the cover is swapped in place, not stacked in front.
    let st = cover_replace_state(0, false, true);
    execute_generate_cover(&mut app, &st).unwrap();

    let active = app.session.active().unwrap();
    assert_eq!(active.doc.page_count(), 2, "replace keeps the page count: a third page would be a stacked cover");
    assert!(is_cover_page(&active.doc, 0), "page 0 is the regenerated cover");
    assert!(!is_cover_page(&active.doc, 1), "page 1 stays the original body page");
}

#[test]
fn test_cover_replace_collapses_a_full_set_to_what_the_checkbox_asks_for() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let st = cover_replace_state(0, true, false);
    execute_generate_cover(&mut app, &st).unwrap();
    {
        let active = app.session.active().unwrap();
        assert_eq!(active.doc.page_count(), 4, "front, inside, body, back");
        assert_eq!(find_back_cover_page(&active.doc), Some(3));
    }

    // Replace with the inside/back box unchecked: the full set collapses to a front cover.
    let st = cover_replace_state(0, false, true);
    execute_generate_cover(&mut app, &st).unwrap();
    {
        let active = app.session.active().unwrap();
        assert_eq!(active.doc.page_count(), 2, "front + body only");
        assert!(is_cover_page(&active.doc, 0), "the front cover was regenerated");
        assert_eq!(find_back_cover_page(&active.doc), None, "the old back cover is gone");
    }

    // Replace with the inside/back box checked again: the full set comes back.
    let st = cover_replace_state(0, true, true);
    execute_generate_cover(&mut app, &st).unwrap();
    let active = app.session.active().unwrap();
    assert_eq!(active.doc.page_count(), 4, "front, inside, body, back");
    assert!(is_cover_page(&active.doc, 0) && is_cover_page(&active.doc, 1), "front and inside cover regenerated");
    assert_eq!(find_back_cover_page(&active.doc), Some(3), "back cover regenerated at the end");
}

#[test]
fn test_cover_replace_without_an_existing_cover_just_adds() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let st = cover_replace_state(0, false, true);
    execute_generate_cover(&mut app, &st).unwrap();
    let active = app.session.active().unwrap();
    assert_eq!(active.doc.page_count(), 2, "with nothing to replace, the box behaves like unchecked");
    assert!(is_cover_page(&active.doc, 0));
    assert!(!is_cover_page(&active.doc, 1));
}

#[test]
fn test_cover_detection_needs_cover_artwork_not_just_zero_margins() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let _ = app.session.edit(|doc, _| {
        if let Some(sp) = doc.spreads.first_mut() {
            let sp = std::sync::Arc::make_mut(sp);
            if let Some(pg) = sp.pages.first_mut() {
                pg.margins = designcraft_doc::Margins::uniform(0.0);
                pg.local_margins = true;
            }
        }
        Ok(serde_json::Value::Null)
    });
    let active = app.session.active().unwrap();
    // Zero margins alone do not make a cover page: there is no cover artwork on it.
    assert!(!is_cover_page(&active.doc, 0));
}

#[test]
fn test_ai_cover_branch_dispatch() {
    // Ignore the developer's ambient `.env`/process env: this test needs a
    // known "no credentials" state.
    super::ai_cover::set_ambient_credentials_disabled(true);
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    // 1. Procedural style (< 100) generates synchronously
    let mut st_proc = PubgenState { cover_style: 0, ..Default::default() };
    let ctx = egui::Context::default();
    trigger_generate_cover(&mut app, &mut st_proc, ctx.clone());
    assert!(st_proc.cover_job.is_none(), "Procedural cover should not spawn CoverJob");
    let (msg, ok) = st_proc.cover_status.as_ref().unwrap();
    assert!(*ok, "Procedural generation should succeed: {msg}");

    // 2. AI style without credentials (or without feature) reports actionable error
    let mut st_ai = PubgenState { cover_style: super::ai_cover::AI_STYLE_BASE, ..Default::default() };
    app.session.prefs.cover_ai_cloudflare_account_id.clear();
    app.session.prefs.cover_ai_cloudflare_api_token.clear();
    trigger_generate_cover(&mut app, &mut st_ai, ctx.clone());
    assert!(st_ai.cover_job.is_none());
    let (err_msg, ok) = st_ai.cover_status.as_ref().unwrap();
    assert!(!*ok);
    if !imagegen::compiled_in() {
        assert!(err_msg.contains("ai-cover-online"), "Should report missing feature: {err_msg}");
    } else {
        assert!(err_msg.contains("AI Setup"), "Should guide user to AI Setup: {err_msg}");

        // 3. AI style with credentials configured spawns CoverJob
        app.session.prefs.cover_ai_cloudflare_account_id = "test_acct".into();
        app.session.prefs.cover_ai_cloudflare_api_token = "test_tok".into();
        trigger_generate_cover(&mut app, &mut st_ai, ctx);
        assert!(st_ai.cover_job.is_some(), "Configured AI cover must spawn CoverJob");
        let (status_msg, ok) = st_ai.cover_status.as_ref().unwrap();
        assert!(*ok);
        assert!(status_msg.contains("Generating AI cover"));
    }
    super::ai_cover::set_ambient_credentials_disabled(false);
}

#[test]
fn test_ai_cover_cancel_keeps_document_unchanged() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let initial_pages = app.session.active().unwrap().doc.page_count();
    let initial_items = app.session.active().unwrap().doc.spreads[0].items.len();

    let tmp = tempfile::tempdir().unwrap();
    let out_file = tmp.path().join("cover.png");
    let fake_provider = Box::new(super::ai_cover_job::FakeImageGenProvider(|_req, _cancel| Ok(vec![1, 2, 3])));
    let req = imagegen::GenRequest::new("prompt", "", imagegen::Aspect::Iso, 18);
    let ctx = egui::Context::default();

    let job = super::ai_cover_job::CoverJob::spawn_with_provider(fake_provider, req, out_file.clone(), ctx);
    job.cancel();

    let mut st = PubgenState { cover_style: super::ai_cover::AI_STYLE_BASE, cover_job: Some(job), ..Default::default() };

    // Poll job until worker finishes processing cancel
    if let Some(mut j) = st.cover_job.take() {
        let start = std::time::Instant::now();
        while !j.finished && start.elapsed().as_secs() < 3 {
            let _ = j.poll(&mut st);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(j.finished);
        assert!(j.completed_path.is_none());
        st.cover_job = None;
    }

    // Verify document structure remains entirely untouched
    let active = app.session.active().unwrap();
    assert_eq!(active.doc.page_count(), initial_pages, "Page count must stay unchanged after cancel");
    assert_eq!(active.doc.spreads[0].items.len(), initial_items, "Items count must stay unchanged after cancel");
    assert!(!out_file.exists(), "Cancelled job must not leave output image");
}

#[test]
fn test_ai_cover_apply_result_success() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    // Write a tiny 1x1 valid PNG for placement
    let tmp = tempfile::tempdir().unwrap();
    let png_path = tmp.path().join("test_bg.png");
    // Minimal 1x1 PNG bytes
    let png_bytes = [
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
        0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01,
        0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    std::fs::write(&png_path, png_bytes).unwrap();

    let st = PubgenState {
        cover_style: super::ai_cover::AI_STYLE_BASE, // Retro Waves
        cover_ai_palette: 0,                         // Warm Terracotta
        cover_title: "AI KABUPATEN TEST".into(),
        cover_title2: "SUBTITLE LINE 2".into(),
        cover_year: "2027".into(),
        ..Default::default()
    };

    let res = apply_ai_cover_result(&mut app, &st, &png_path.to_string_lossy());
    assert!(res.is_ok(), "Applying AI cover template should succeed: {res:?}");
    assert!(res.as_ref().unwrap().contains("AI Retro Waves"));

    let active = app.session.active().unwrap();
    // Page 0 should be the front cover
    let sp0 = &active.doc.spreads[0];
    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(texts.iter().any(|t| t.contains("AI KABUPATEN TEST")), "Should contain title: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("SUBTITLE LINE 2")), "Should contain title2: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("20") || t.contains("27") || t.contains("2027")), "Should contain year: {texts:?}");

    // Background graphic frame exists on spread 0
    let has_bg_slot = sp0.items.iter().any(|it| it.label.contains("background") || it.name.contains("background"));
    assert!(has_bg_slot, "Background frame must be present on front cover spread");
}

#[test]
fn test_ai_cover_bifold_double_a4_and_inside_cover() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let tmp = tempfile::tempdir().unwrap();
    let png_path = tmp.path().join("test_bg.png");
    let dark_img = image::RgbaImage::from_pixel(10, 10, image::Rgba([10, 25, 49, 255]));
    dark_img.save(&png_path).unwrap();

    let st = PubgenState {
        cover_style: super::ai_cover::AI_STYLE_BASE, // AI Retro Waves
        cover_ai_palette: 0,                         // Corporate Blue
        cover_title: "BIFOLD SPREAD TEST".into(),
        cover_title2: "SUBTITLE".into(),
        cover_year: "2027".into(),
        cover_include_inside_back: true,
        ..Default::default()
    };

    let res = apply_ai_cover_result(&mut app, &st, &png_path.to_string_lossy());
    assert!(res.is_ok(), "{res:?}");

    let active = app.session.active().unwrap();
    // 1. Front Cover (Spread 0): fit_align must be 5 (Center-Right)
    let sp0 = &active.doc.spreads[0];
    let front_bg = sp0.items.iter().find(|it| it.label.contains("background")).expect("front bg");
    if let designcraft_doc::Content::Graphic(g) = &front_bg.content {
        assert_eq!(g.fit_align, 5, "Front Cover background must align to right edge (fit_align = 5)");
    } else {
        panic!("Front bg is not a graphic");
    }

    // 2. Inside Cover (Page 1):
    // All text stories must be black, and AI image must be light gray-scale (all pixels >= 210)
    let (inside_si, _inside_pi) = active.doc.page_loc(1).expect("inside page loc");
    let inside_sp = &active.doc.spreads[inside_si];
    let inside_bg = inside_sp.items.iter().find(|it| it.label.contains("background")).expect("inside bg");
    if let designcraft_doc::Content::Graphic(g) = &inside_bg.content {
        let asset = active.doc.assets.get(&g.asset).expect("inside bg asset");
        assert!(asset.name.contains("light_gray"), "Inside cover asset name: {}", asset.name);
        let bytes = asset.data.load().expect("load inside asset");
        let img = image::load_from_memory(&bytes).expect("load inside asset");
        for p in img.to_rgba8().pixels() {
            if p[3] > 0 {
                assert!(p[0] >= 210, "Light gray-scale pixel value {} must be >= 210 for readability", p[0]);
            }
        }
    }
    for it in &inside_sp.items {
        if let designcraft_doc::Content::Text(tf) = &it.content
            && let Some(story) = active.doc.story(tf.story)
        {
            for c in &story.chars {
                assert_eq!(c.format.over.fill.as_deref(), Some(designcraft_color::swatch::BLACK), "Inside text must be Black");
            }
        }
    }

    // 3. Back Cover (last page):
    // Must contain the background graphic with fit_align = 3 (Center-Left)
    let last_page = active.doc.page_count() - 1;
    let (back_si, _) = active.doc.page_loc(last_page).expect("back page loc");
    let back_sp = &active.doc.spreads[back_si];
    let back_bg = back_sp.items.iter().find(|it| it.label.contains("background")).expect("back bg");
    if let designcraft_doc::Content::Graphic(g) = &back_bg.content {
        assert_eq!(g.fit_align, 3, "Back Cover background must align to left edge (fit_align = 3)");
    } else {
        panic!("Back bg is not a graphic");
    }
}

#[test]
fn test_ai_cover_front_only_keeps_single_page() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let tmp = tempfile::tempdir().unwrap();
    let png_path = tmp.path().join("test_bg.png");
    image::RgbaImage::from_pixel(10, 10, image::Rgba([10, 25, 49, 255])).save(&png_path).unwrap();

    let st = PubgenState {
        cover_style: super::ai_cover::AI_STYLE_BASE,
        cover_ai_palette: 0,
        cover_title: "FRONT ONLY".into(),
        cover_include_inside_back: true, // must still not build inside/back here
        ..Default::default()
    };

    let res = apply_ai_cover_front(&mut app, &st, &png_path.to_string_lossy());
    assert!(res.is_ok(), "{res:?}");

    let active = app.session.active().unwrap();
    assert_eq!(active.doc.page_count(), 1, "front-only apply must leave exactly the cover page");
    let sp0 = &active.doc.spreads[0];
    assert!(sp0.items.iter().any(|it| it.label.contains("background")), "cover background must exist");
}

#[test]
fn test_cover_map_overlay_uses_cover_geojson_with_highlight() {
    // GeoJSON maps are gitignored; CI builds embed nothing → skip.
    if super::super::charts::stock_maps::EMBEDDED_COVER_MAPS.is_empty() {
        eprintln!("skipping: no embedded GeoJSON maps (CI build)");
        return;
    }
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let st = PubgenState {
        cover_add_map: true,
        cover_map_stock_idx: 0,
        cover_map_style: 1, // Accent Hero
        cover_color_primary: "#0072BC".into(),
        cover_color_accent: "#F5871F".into(),
        ..Default::default()
    };

    let res = apply_cover_map_overlay(&mut app, &st);
    assert!(res.is_ok(), "apply_cover_map_overlay failed: {res:?}");

    let active = app.session.active().unwrap();
    let sp0 = &active.doc.spreads[0];
    // Must emit polygon items on spread 0
    assert!(!sp0.items.is_empty(), "Expected map item/group to be emitted on cover spread");
}

#[test]
fn test_back_cover_excludes_map_object_from_main_cover() {
    // GeoJSON maps are gitignored; CI builds embed nothing → skip.
    if super::super::charts::stock_maps::EMBEDDED_COVER_MAPS.is_empty() {
        eprintln!("skipping: no embedded GeoJSON maps (CI build)");
        return;
    }
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let st = PubgenState {
        cover_add_map: true,
        cover_map_stock_idx: 0,
        cover_map_style: 1,
        cover_color_primary: "#0072BC".into(),
        cover_color_accent: "#F5871F".into(),
        cover_include_inside_back: true,
        ..Default::default()
    };

    let res_map = apply_cover_map_overlay(&mut app, &st);
    assert!(res_map.is_ok());

    let res_back = execute_generate_back_cover(&mut app, &st);
    assert!(res_back.is_ok(), "execute_generate_back_cover must succeed: {res_back:?}");

    let active = app.session.active().unwrap();
    let last_sp = active.doc.spreads.last().unwrap();

    let has_map = last_sp.items.iter().any(|it| {
        let lbl = it.label.to_lowercase();
        let nm = it.name.to_lowercase();
        lbl.contains("map") || nm.contains("map") || lbl.contains("peta") || nm.contains("peta")
    });
    assert!(!has_map, "Back cover must exclude map objects from front cover");
}

#[test]
fn test_cover_map_overlay_z_order_behind_textboxes_and_larger_bounds() {
    // GeoJSON maps are gitignored; CI builds embed nothing → skip.
    if super::super::charts::stock_maps::EMBEDDED_COVER_MAPS.is_empty() {
        eprintln!("skipping: no embedded GeoJSON maps (CI build)");
        return;
    }
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();

    let (pw, ph) = get_cover_page_dimensions(&app);

    // 1. Create a background rectangle
    app.run("frame.create", json!({"spread": 0, "rect": [0.0, 0.0, pw, ph], "content": "unassigned", "shape": "rectangle"})).unwrap();

    // 2. Create a photo frame (landscape)
    let _ = app.run(
        "frame.create",
        json!({
            "spread": 0,
            "rect": [pw * 0.5, ph * 0.2, pw * 0.95, ph * 0.6],
            "content": "graphic",
            "shape": "rectangle"
        }),
    );
    let _ = app.session.edit(|doc, _| {
        if let Some(sp) = doc.spreads.first_mut() {
            let sp = std::sync::Arc::make_mut(sp);
            if let Some(it) = sp.items.last_mut() {
                let it = std::sync::Arc::make_mut(it);
                it.label = "#slot:image:landscape".into();
            }
        }
        Ok(serde_json::Value::Null)
    });

    // 3. Create text boxes (Title and Agency)
    add_cover_text_frame(
        &mut app,
        0,
        [pw * 0.08, ph * 0.35, pw * 0.5, ph * 0.45],
        "KECAMATAN KARAWANG TIMUR DALAM ANGKA",
        CoverTextStyle { color: "#ffffff", font_family: "Arial", font_style: "Bold", size: 18.0, leading: None, tracking: None, align: "left" },
    )
    .unwrap();

    add_cover_text_frame(
        &mut app,
        0,
        [pw * 0.08, ph * 0.85, pw * 0.4, ph * 0.92],
        "BADAN PUSAT STATISTIK",
        CoverTextStyle { color: "#ffffff", font_family: "Arial", font_style: "Regular", size: 9.0, leading: None, tracking: None, align: "left" },
    )
    .unwrap();

    let st = PubgenState {
        cover_add_map: true,
        cover_map_stock_idx: 0,
        cover_map_style: 1, // Accent Hero
        cover_color_primary: "#0072BC".into(),
        cover_color_accent: "#F5871F".into(),
        ..Default::default()
    };

    let res = apply_cover_map_overlay(&mut app, &st);
    assert!(res.is_ok(), "apply_cover_map_overlay failed: {res:?}");

    let active = app.session.active().unwrap();
    let sp0 = &active.doc.spreads[0];

    // Find the index of the map group (or polygon)
    let map_idx = sp0
        .items
        .iter()
        .position(|it| it.is_group() || it.shape == designcraft_doc::Shape::Polygon)
        .expect("Map item/group must be present on spread 0");

    // Find the indices of photo and textboxes
    let photo_idx =
        sp0.items.iter().position(|it| it.label.contains("landscape") || it.name.contains("landscape")).expect("Photo frame must be present");

    let text_indices: Vec<usize> = sp0.items.iter().enumerate().filter(|(_, it)| it.is_text_frame()).map(|(i, _)| i).collect();

    assert!(!text_indices.is_empty(), "Text frames must be present");

    // The map must be in front of the photo frame:
    assert!(map_idx > photo_idx, "Map (index {map_idx}) must be in front of photo frame (index {photo_idx})");

    // The map must be behind ALL textboxes:
    for &t_idx in &text_indices {
        assert!(map_idx < t_idx, "Map (index {map_idx}) must be behind textbox (index {t_idx})");
    }
}

#[test]
fn test_bps_brs_workbook_conversion_and_cover_generation() {
    let sample_xlsx = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.join("plan").join("pubgen").join("samples").join("brs").join("ntp202610.xlsx"))
        .unwrap_or_default();

    if !sample_xlsx.is_file() {
        return;
    }

    let sheets = super::super::excel::parse_xlsx_sheets(&sample_xlsx.to_string_lossy()).expect("Failed to parse ntp202610.xlsx");
    assert!(sheets.iter().any(|s| s.name.eq_ignore_ascii_case("COV")));
    assert!(sheets.iter().any(|s| s.name.eq_ignore_ascii_case("POINT")));
    assert!(sheets.iter().any(|s| s.name.eq_ignore_ascii_case("C1")));
    assert!(sheets.iter().any(|s| s.name.eq_ignore_ascii_case("G1")));

    let prof = super::super::profiles::ProfileManager::get_profile("bps_brs");
    let conv = super::super::excel::convert_excel_to_csv_data_with_profile(&sheets, "ntp202610", sample_xlsx.parent(), Some(&prof));

    let cov = conv.cover.as_ref().expect("Cover data must be parsed for BRS");
    assert_eq!(cov.pub_office, "BADAN PUSAT STATISTIK PROVINSI JAWA BARAT");
    assert_eq!(cov.release_no, "61/10/32/Th. XXVIII");
    assert_eq!(cov.image_theme1, "theme1.png");
    assert_eq!(cov.image_theme2, "theme2.png");
    assert_eq!(cov.points_body.len(), 5, "POINT sheet must yield 5 bullet items");

    let c1_sheet = sheets.iter().find(|s| s.name.eq_ignore_ascii_case("C1")).expect("C1 sheet must exist");
    let chart_spec = super::super::charts::spec::parse_chart_spec(c1_sheet).expect("C1 horizontal line chart must be parsed");
    assert_eq!(chart_spec.chart_type, super::super::charts::spec::ChartType::Line);
    assert_eq!(chart_spec.series.len(), 3, "IT, IB, NTP series");
    assert!(chart_spec.include_data_table, "C1 line chart must have include_data_table enabled");
    let (cats, vals) = super::super::charts::spec::extract_chart_data(c1_sheet, &chart_spec).expect("Data extraction");
    assert_eq!(cats.len(), 13, "13 months from Sep'25 to Sep'26");
    assert_eq!(vals.len(), 3);

    let layout = super::super::charts::layout::compute_layout(
        &chart_spec,
        &cats,
        &vals,
        designcraft_geom::Rect { x0: 36.0, y0: 36.0, x1: 500.0, y1: 700.0 },
        false,
    )
    .expect("compute_layout for C1 line chart with data table");

    assert!(layout.data_table.is_some(), "C1 must compute a data table layout");
    let dt = layout.data_table.as_ref().unwrap();
    assert_eq!(dt.series_keys.len(), 3, "Must have 3 series keys: IT, IB, NTP");
    assert!(dt.cells.iter().any(|c| c.text == "141,57"), "Data table cell 141,57 must exist");
    assert!(dt.cells.iter().any(|c| c.text == "150,77"), "Data table cell 150,77 must exist");
    assert_eq!(layout.y_min, 98.0, "Y-axis minimum must be 98.0 for BRS NTP");
    assert_eq!(layout.ceiling, 155.0, "Y-axis ceiling must be 155.0 for BRS NTP");
    assert!(layout.bottom_title.is_some(), "Bottom title must be present");
    assert!(layout.value_labels.iter().any(|(_, _, t)| t == "150,77"), "Last point callout 150,77 must exist");

    let g1_csv_exists = conv.catalog_csv_content.lines().any(|l| l.contains("Image") && l.contains("G1.png"));
    assert!(g1_csv_exists, "G1 image entry must be in catalog CSV");

    // Test Cover generation with BRS template
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"width": 595.275591, "height": 841.889764, "facingPages": false})).unwrap();

    let mut st = PubgenState {
        active_profile_id: "bps_brs".into(),
        cover_style: 13,
        excel_source_path: sample_xlsx.to_string_lossy().to_string(),
        excel_cover: Some(cov.clone()),
        ..Default::default()
    };

    let res = execute_generate_cover(&mut app, &st);
    assert!(res.is_ok(), "execute_generate_cover failed: {res:?}");

    let active = app.session.active().unwrap();
    assert!(active.doc.page_count() >= 3, "BRS cover generates Spread 0, Spread 1 (Page 2 Point), and Spread 2 (Back Cover)");

    // Verify text in stories
    let all_text: Vec<&str> = active.doc.stories.values().map(|s| s.text.as_str()).collect();
    assert!(all_text.iter().any(|t| t.contains("61/10/32/Th. XXVIII")), "Must contain release number");
    assert!(all_text.iter().any(|t| t.contains("1 Oktober 2026")), "Release date must be formatted as '1 Oktober 2026'; got stories: {all_text:?}");
    assert!(!all_text.iter().any(|t| t.contains("46296")), "Raw Excel date serial 46296 must not be present");
    assert!(
        all_text.iter().any(|t| t.contains("Perkembangan Nilai Tukar Petani") && (t.contains("September 2026") || t.contains("Oktober 2026"))),
        "Cover title must be concatenated with month year; got stories: {all_text:?}"
    );
    assert!(all_text.iter().any(|t| t.contains("Yana Hendriana, S.ST")), "Must contain PIC name on back cover");

    // Now test full generation of content pages:
    let dir = std::env::temp_dir().join(format!("dc-pubgen-brs-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);

    let cat_path = dir.join("catalog.csv");
    std::fs::write(&cat_path, &conv.catalog_csv_content).unwrap();

    for (fname, csv_data) in &conv.table_csvs {
        let _ = std::fs::write(dir.join(fname), csv_data);
    }

    // Copy sidecar assets (RTFs, images)
    if let Some(samples_dir) = sample_xlsx.parent() {
        for entry in std::fs::read_dir(samples_dir).into_iter().flatten().flatten() {
            let p = entry.path();
            if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
                let ext_lower = ext.to_lowercase();
                if matches!(ext_lower.as_str(), "rtf" | "png" | "jpg" | "jpeg" | "csv")
                    && let Some(file_name) = p.file_name()
                {
                    let _ = std::fs::copy(&p, dir.join(file_name));
                }
            }
        }
    }

    st.card1_path = cat_path.to_string_lossy().to_string();
    super::super::csv::load_card1_csv(&mut st, &cat_path.to_string_lossy());
    st.card1_auto_insert_tables = true;
    st.card1_range_all = true;

    let gen_pages_res = super::super::pages::execute_generate_pages(&mut app, &st);
    assert!(gen_pages_res.is_ok(), "execute_generate_pages failed: {gen_pages_res:?}");

    let u1_row = conv.catalog_csv_content.lines().find(|l| l.contains("U1.rtf")).expect("U1.rtf in catalog");
    assert!(!u1_row.contains(",file,"), "U1 title must NOT be 'file'; got: {u1_row}");

    // Back cover must remain at the very end
    super::ensure_back_cover_at_end(&mut app);

    // Verify TOC is refused for BRS
    let toc_res = super::super::toc::execute_add_toc(&mut app, &mut st);
    assert!(toc_res.is_err(), "TOC must be refused for BRS");

    let final_doc = &app.session.active().unwrap().doc;
    for story in final_doc.stories.values() {
        if story.text.contains("Nilai Tukar Petani (NTP) diperoleh") {
            let para_ranges = story.para_ranges();
            // Ensure first body paragraphs in U1 and U4.5 are basic paragraphs, NOT headings
            for (pi, p) in story.paras.iter().enumerate() {
                let r = &para_ranges[pi];
                let t = story.text.get(r.clone()).unwrap_or("").trim();
                if t.starts_with("Nilai Tukar Petani (NTP) diperoleh") {
                    assert_eq!(p.style, "[Basic Paragraph]", "U1 body paragraph must not be a heading");
                }
                if t.starts_with("Nilai Tukar Petani Subsektor Perikanan") {
                    assert_eq!(p.style, "[Basic Paragraph]", "U4.5 body paragraph must not be a heading");
                }
            }
        }
    }
    let has_u6 = final_doc.stories.values().any(|s| s.text.contains("Nilai Tukar Usaha") || s.text.contains("NTUP"));
    assert!(has_u6, "BRS publication must contain U6 narrative text (NTUP)");
    let final_count = final_doc.page_count();
    assert!(final_count >= 8, "BRS publication should have at least 8 pages; got {final_count}");

    // Verify Page 2 (Spread 2) shares both U1 narrative and C1 chart
    let (p2_si, _) = final_doc.page_loc(2).unwrap();
    let p2_sp = &final_doc.spreads[p2_si];
    let has_u1_text = p2_sp.items.iter().any(|it| {
        if let designcraft_doc::Content::Text(tf) = &it.content {
            final_doc.story(tf.story).is_some_and(|s| s.text.contains("Nilai Tukar Petani (NTP) diperoleh"))
        } else {
            false
        }
    });
    assert!(has_u1_text, "Page 2 must contain U1 narrative");
    // The C1 chart follows the U1 narrative: on the same page when the text leaves room
    // (smaller body sizes), else on the page the narrative ends on or the one after.
    let spread_with = |needles: &[&str]| {
        final_doc
            .spreads
            .iter()
            .position(|sp| {
                sp.items.iter().any(|it| {
                    if let designcraft_doc::Content::Text(tf) = &it.content {
                        final_doc.story(tf.story).is_some_and(|s| needles.iter().any(|n| s.text.contains(n)))
                    } else {
                        false
                    }
                })
            })
            .unwrap_or(usize::MAX)
    };
    let u1_si = spread_with(&["Nilai Tukar Petani (NTP) diperoleh"]);
    let c1_si = spread_with(&["Gambar 1", "150,77"]);
    assert_ne!(u1_si, usize::MAX, "U1 narrative must exist in the document");
    assert_ne!(c1_si, usize::MAX, "C1 chart must exist in the document");
    assert!(c1_si >= u1_si, "C1 chart (spread {c1_si}) must not precede the U1 narrative (spread {u1_si})");

    let (last_si, _) = final_doc.page_loc(final_count - 1).unwrap();
    let last_sp = &final_doc.spreads[last_si];
    let has_last_pic = last_sp.items.iter().any(|it| {
        if let designcraft_doc::Content::Text(tf) = &it.content {
            final_doc.story(tf.story).is_some_and(|s| s.text.contains("Yana Hendriana, S.ST"))
        } else {
            false
        }
    });
    assert!(has_last_pic, "Last page must remain the BRS back cover");

    // Test end-to-end execute_excel_and_generate
    let mut app2 = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let mut st2 = PubgenState { active_profile_id: "bps_brs".into(), excel_auto_generate: true, ..Default::default() };
    let res_e2e = super::super::excel::execute_excel_and_generate(&mut app2, &mut st2, &sample_xlsx.to_string_lossy());
    assert!(res_e2e.is_ok(), "execute_excel_and_generate failed: {res_e2e:?}");

    // The generated publication keeps the back cover on the left page of its own spread.
    let e2e_doc = &app2.session.active().unwrap().doc;
    let back = find_back_cover_page(e2e_doc).expect("a back cover page");
    assert_eq!(e2e_doc.page(back).map(|p| p.side), Some(designcraft_doc::PageSide::Left), "the back cover is page {} and a left page", back + 1);
    assert_eq!(e2e_doc.page_loc(back).map(|(si, _)| e2e_doc.spreads[si].pages.len()), Some(1), "the back cover has a spread of its own");
    let hf = e2e_doc.header_footer.as_ref().expect("the BRS footer preset is applied");
    assert_eq!(hf.preset, "hf-brs");
    assert_eq!(st2.cover_style, 13, "Must use style 13 BRS cover");
    assert!(!st2.bilingual_output, "BRS must default to single-language mode");
    assert!(!st2.card2_table_footer, "BRS must default to no table footer");
    assert!(st2.card2_col_numbers, "BRS must include column numbers row");
    let doc2 = &app2.session.active().unwrap().doc;
    assert!(doc2.page_count() >= 8, "Doc2 must have at least 8 pages; got {}", doc2.page_count());
    let hf = doc2.header_footer.as_ref().expect("Doc2 must have header_footer applied");
    assert_eq!(hf.preset, "hf-brs");
    assert_eq!(hf.colors.primary, "#f68839");
    assert_eq!(hf.colors.text_color, "#f68839");
    // The footer text paints: each run's fill names a swatch that resolves, in the BRS orange.
    let footer = doc2
        .item(hf.footer_items.left.expect("a left footer frame"))
        .and_then(|it| it.text_frame())
        .and_then(|tf| doc2.story(tf.story))
        .expect("the footer frame has a story");
    for run in &footer.chars {
        let fill = run.format.over.fill.clone().unwrap_or_default();
        let Some(color) = doc2.resolve_color(&fill, 1.0) else { panic!("footer run fill {fill:?} names no swatch") };
        assert_eq!(color.to_hex(), "#f68839", "the footer text is BRS orange");
    }
    let hf_parent = hf.parent.expect("parent spread id");
    let parent_idx = doc2.parent_index(hf_parent).expect("parent idx");
    let parent_sp = &doc2.parents[parent_idx];
    assert!(!parent_sp.items.is_empty(), "parent_sp must have items, got {}", parent_sp.items.len());
    assert_eq!(doc2.page(2).unwrap().parent, Some(hf_parent), "Page 3 must have hf_parent");

    println!("=== DIAGNOSTIC START ===");
    println!("FACING PAGES: {}", doc2.settings.facing_pages);
    println!("TOTAL PAGES: {}", doc2.page_count());
    for p in 0..doc2.page_count() {
        let (si, pi) = doc2.page_loc(p).unwrap();
        let pg = &doc2.spreads[si].pages[pi];
        let shown = doc2.shown_parent_pages(designcraft_doc::SpreadRef::Doc(si), pi);
        println!("Page {}: spread {}, page_in_spread {}, side {:?}, parent {:?}, shown {:?}", p + 1, si, pi, pg.side, pg.parent, shown);
    }
    for (idx, it) in parent_sp.items.iter().enumerate() {
        println!("Parent item {}: bounds {:?}, page_at_x {:?}", idx, it.bounds(), parent_sp.page_at_x(it.bounds().center().x));
    }
    println!("=== DIAGNOSTIC END ===");

    // Verify Lato font in body paragraphs
    let rtf_story = doc2.stories.values().find(|s| s.text.contains("Nilai Tukar Petani (NTP) diperoleh")).expect("RTF story must exist");
    assert!(rtf_story.chars.iter().any(|r| r.format.over.font_family.as_deref() == Some("Lato")), "Body paragraph must use font Lato");

    // Verify all BRS tables have no footer rows and no RowKind::Footer
    let mut table_count = 0usize;
    for story in doc2.stories.values() {
        for table in story.tables.values() {
            table_count += 1;
            assert_eq!(table.footer_rows(), 0, "BRS table must have 0 footer rows");
            assert!(!table.rows.iter().any(|r| r.kind == designcraft_doc::RowKind::Footer), "BRS table rows must not be RowKind::Footer");
            // Verify the column numbers row exists (first cell "(1)", fill #FBBF91), however
            // deep the stacked header above it is (single-row, or with a months sub-header).
            let colnum_row = (0..table.nrows()).find(|&r| table.cell(r, 0).is_some_and(|c| c.text.text.trim().starts_with("(1)")));
            let Some(colnum_row) = colnum_row else {
                let mut rows = Vec::new();
                for r in 0..table.nrows() {
                    let mut cols = Vec::new();
                    for c in 0..4 {
                        cols.push(table.cell(r, c).map(|cc| cc.text.text.trim().to_string()).unwrap_or_default());
                    }
                    rows.push(cols.join(" | "));
                }
                panic!("BRS table must carry a column number row; table rows: {rows:?}");
            };
            assert_eq!(table.cell(colnum_row, 0).map(|c| c.text.text.trim().to_string()), Some("(1)".to_string()), "Column number row first cell");
            assert_eq!(
                table.cell(colnum_row, 0).map(|c| c.fill.clone()),
                Some("#FBBF91".to_string()),
                "Column number row must be styled with #FBBF91"
            );
        }
    }
    assert!(table_count > 0, "Doc2 must contain at least 1 table");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_indonesian_date_and_month_formatting() {
    // Serial 46296 -> 1 Oktober 2026
    assert_eq!(super::format_indonesian_date("46296"), "1 Oktober 2026");
    assert_eq!(super::format_indonesian_date("46296.0"), "1 Oktober 2026");
    assert_eq!(super::format_indonesian_date("01/10/2026"), "1 Oktober 2026");
    assert_eq!(super::format_indonesian_date("2026-10-01"), "1 Oktober 2026");
    assert_eq!(super::format_indonesian_date("1 Oktober 2026"), "1 Oktober 2026");

    // Serial 46266 -> September 2026
    assert_eq!(super::format_indonesian_month_year("46266"), "September 2026");
    assert_eq!(super::format_indonesian_month_year("46296"), "Oktober 2026");
    assert_eq!(super::format_indonesian_month_year("September 2026"), "September 2026");
    assert_eq!(super::format_indonesian_month_year("October 2026"), "Oktober 2026");
    assert_eq!(super::format_indonesian_month_year("01/09/2026"), "September 2026");
}

#[test]
fn brs_back_cover_shapes_stay_on_the_back_cover_when_its_page_is_reserved() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({ "facingPages": true })).unwrap();
    // An even page count: appending the back cover page would put it on the right page of the
    // last body spread, so a blank page has to be reserved before the cover is placed.
    app.run("layout.pages.insert", json!({ "count": 1 })).unwrap();
    assert_eq!(app.session.active().unwrap().doc.page_count(), 2);

    execute_generate_brs_back_cover(&mut app, &PubgenState::default()).unwrap();

    let active = app.session.active().unwrap();
    let doc = &active.doc;
    let count = doc.page_count();
    let (si, _) = doc.page_loc(count - 1).unwrap();
    let back = &doc.spreads[si];
    assert_eq!(back.pages.len(), 1, "the back cover has a spread of its own");
    assert_eq!(back.pages[0].side, designcraft_doc::PageSide::Left, "the back cover is a left page");
    assert!(back.items.iter().any(|it| it.label.contains("theme2")), "the back cover carries its artwork");

    // The blank pages reserved before the back cover stay empty: a decorative shape that bleeds
    // past the cover's left edge must not be left behind on the page before it.
    for p in 0..count - 1 {
        assert!(!doc.page_has_items(p), "page {} before the back cover must stay empty", p + 1);
    }
}

#[test]
fn test_cover_theme_presets_and_style_defaults() {
    assert_eq!(COVER_THEMES.len(), 6);
    for style in 0..=8 {
        assert_eq!(default_theme_for_cover_style(style), THEME_CORPORATE_NAVY);
    }
    assert_eq!(default_theme_for_cover_style(URBAN_STYLE), THEME_URBAN_TEAL);
    assert_eq!(default_theme_for_cover_style(TRICOLOR_STYLE), THEME_VIBRANT_TRICOLOR);
    assert_eq!(default_theme_for_cover_style(PRISM_STYLE), THEME_VIBRANT_TRICOLOR);
    assert_eq!(default_theme_for_cover_style(QUARTER_STYLE), THEME_EARTHY_CRAFT);
    assert_eq!(default_theme_for_cover_style(13), THEME_BRS_WARM_ORANGE);

    let mut st = PubgenState::default();
    apply_cover_theme_preset(&mut st, THEME_CORPORATE_NAVY);
    assert_eq!(st.cover_color_primary, "#082641");
    assert_eq!(st.cover_color_accent, "#f5871f");
    assert_eq!(st.cover_color_dark, "#082641");

    apply_cover_theme_preset(&mut st, THEME_URBAN_TEAL);
    assert_eq!(st.cover_color_primary, "#034460");
    assert_eq!(st.cover_color_accent, "#fcb91e");

    apply_cover_theme_preset(&mut st, THEME_VIBRANT_TRICOLOR);
    assert_eq!(st.cover_color_primary, "#0088d2");
    assert_eq!(st.cover_color_accent, "#f38b1e");
    assert_eq!(st.cover_color_dark, "#0a2233");

    apply_cover_theme_preset(&mut st, THEME_EARTHY_CRAFT);
    assert_eq!(st.cover_color_primary, "#c75b39");
    assert_eq!(st.cover_color_accent, "#e8a33d");
    assert_eq!(st.cover_color_dark, "#1f2a44");

    apply_cover_theme_preset(&mut st, THEME_BRS_WARM_ORANGE);
    assert_eq!(st.cover_color_primary, "#f68839");
    assert_eq!(st.cover_color_accent, "#febd27");
    assert_eq!(st.cover_color_dark, "#f0c5b5");
}

#[test]
fn test_build_template_palette_overrides_maps_template_swatches() {
    // Style 0 (Wave Curves): maps R=8 G=38 B=65 and R=245 G=135 B=31
    let p0 = build_template_palette_overrides(0, "#112233", "#445566", "#778899");
    assert_eq!(p0.get("R=8 G=38 B=65").unwrap(), "#112233");
    assert_eq!(p0.get("R=245 G=135 B=31").unwrap(), "#445566");

    // Style 9 (Urban Angle): maps R=3 G=68 B=96 and R=252 G=185 B=30
    let p9 = build_template_palette_overrides(URBAN_STYLE, "#112233", "#445566", "#778899");
    assert_eq!(p9.get("R=3 G=68 B=96").unwrap(), "#112233");
    assert_eq!(p9.get("R=252 G=185 B=30").unwrap(), "#445566");

    // Style 10 (Tri-Color Bands): maps Cover Blue, Cover Orange, Cover Ink
    let p10 = build_template_palette_overrides(TRICOLOR_STYLE, "#112233", "#445566", "#778899");
    assert_eq!(p10.get("Cover Blue").unwrap(), "#112233");
    assert_eq!(p10.get("Cover Orange").unwrap(), "#445566");
    assert_eq!(p10.get("Cover Ink").unwrap(), "#778899");

    // Style 11 (Prism Diamonds): maps Prism Blue, Prism Orange, Prism Night
    let p11 = build_template_palette_overrides(PRISM_STYLE, "#112233", "#445566", "#778899");
    assert_eq!(p11.get("Prism Blue").unwrap(), "#112233");
    assert_eq!(p11.get("Prism Orange").unwrap(), "#445566");
    assert_eq!(p11.get("Prism Night").unwrap(), "#778899");

    // Style 12 (Quarter Stack): maps Stack Clay, Stack Marigold, Stack Ink
    let p12 = build_template_palette_overrides(QUARTER_STYLE, "#112233", "#445566", "#778899");
    assert_eq!(p12.get("Stack Clay").unwrap(), "#112233");
    assert_eq!(p12.get("Stack Marigold").unwrap(), "#445566");
    assert_eq!(p12.get("Stack Ink").unwrap(), "#778899");
}

#[test]
fn test_execute_generate_cover_adjusts_template_colors() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", serde_json::json!({})).unwrap();

    let st = PubgenState {
        cover_style: 0, // Wave Curves
        cover_color_primary: "#123456".into(),
        cover_color_accent: "#654321".into(),
        cover_color_dark: "#111111".into(),
        ..PubgenState::default()
    };

    execute_generate_cover(&mut app, &st).unwrap();

    let active = app.session.active().unwrap();
    // Check swatches in document were overridden
    let primary_swatch = active.doc.swatches.iter().find(|s| s.name == "R=8 G=38 B=65");
    assert!(primary_swatch.is_some(), "Primary swatch R=8 G=38 B=65 must exist in document");
    if let Some(s) = primary_swatch {
        if let designcraft_color::SwatchValue::Color { color, .. } = &s.value {
            let [r, g, b, _] = color.to_rgba8(1.0);
            let hex = format!("#{:02X}{:02X}{:02X}", r, g, b);
            assert_eq!(hex, "#123456", "Primary swatch color should adjust to user choice");
        } else {
            panic!("Expected SwatchValue::Color for primary swatch");
        }
    }

    let accent_swatch = active.doc.swatches.iter().find(|s| s.name == "R=245 G=135 B=31");
    assert!(accent_swatch.is_some(), "Accent swatch R=245 G=135 B=31 must exist in document");
    if let Some(s) = accent_swatch {
        if let designcraft_color::SwatchValue::Color { color, .. } = &s.value {
            let [r, g, b, _] = color.to_rgba8(1.0);
            let hex = format!("#{:02X}{:02X}{:02X}", r, g, b);
            assert_eq!(hex, "#654321", "Accent swatch color should adjust to user choice");
        } else {
            panic!("Expected SwatchValue::Color for accent swatch");
        }
    }
}

#[test]
fn cover_theme_images_fallback_and_custom_propagation() {
    let (hero_empty, land_empty) = resolve_cover_theme_images("", "");
    assert!(hero_empty.ends_with("image.jpg"), "expected image_theme/image.jpg, got {hero_empty}");
    assert!(land_empty.contains("image_theme"), "expected image_theme fallback, got {land_empty}");

    let (hero_legacy, land_legacy) = resolve_cover_theme_images("outputs/city_skyline.jpg", "outputs/city_landscape.jpg");
    assert!(hero_legacy.ends_with("image.jpg"), "expected image_theme/image.jpg for legacy default, got {hero_legacy}");
    assert!(land_legacy.contains("image_theme"), "expected image_theme fallback for legacy default, got {land_legacy}");

    let tmp = tempfile::tempdir().unwrap();
    let custom_a = tmp.path().join("custom_a.jpg");
    let custom_b = tmp.path().join("custom_b.jpg");
    std::fs::write(&custom_a, b"a").unwrap();
    std::fs::write(&custom_b, b"b").unwrap();
    let a_str = custom_a.to_string_lossy().to_string();
    let b_str = custom_b.to_string_lossy().to_string();

    let (h1, l1) = resolve_cover_theme_images(&a_str, "");
    assert_eq!(h1, a_str);
    assert_eq!(l1, a_str, "single custom hero image should propagate to landscape slot");

    let (h2, l2) = resolve_cover_theme_images("", &b_str);
    assert_eq!(h2, b_str, "single custom landscape image should propagate to hero slot");
    assert_eq!(l2, b_str);

    let (h3, l3) = resolve_cover_theme_images(&a_str, &b_str);
    assert_eq!(h3, a_str);
    assert_eq!(l3, b_str);
}
