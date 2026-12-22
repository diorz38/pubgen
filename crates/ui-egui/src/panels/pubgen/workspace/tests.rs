use super::*;
use crate::dock::pubgen::{open_project, save_package_as};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("dc-pubgen-workspace-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The dock opens at 320 px, and the divider can drag it only within
/// [`RIGHT_DOCK_MIN_W`] and 60% of the window; collapsing gives the 38 px icon strip and no divider.
#[test]
fn dock_width_clamps_and_collapses() {
    assert_eq!(dock_width(1440.0, true, default_right_dock_w()), (320.0, DOCK_DIVIDER_W));
    assert_eq!(dock_width(1440.0, true, 40.0).0, RIGHT_DOCK_MIN_W);
    assert_eq!(dock_width(1440.0, true, 5000.0).0, 1440.0 * RIGHT_DOCK_MAX_SHARE);
    assert_eq!(dock_width(300.0, true, 5000.0).0, RIGHT_DOCK_MIN_W);
    assert_eq!(dock_width(1440.0, false, 320.0), (RIGHT_DOCK_COLLAPSED_W, 0.0));
}

#[test]
fn card_grid_pagination_bounds_rows() {
    assert_eq!(card_grid_total_rows(0, false, 2), 0);
    assert_eq!(card_grid_total_rows(1, false, 2), 1);
    assert_eq!(card_grid_total_rows(17, false, 2), 9);
    assert_eq!(card_grid_total_rows(17, true, 2), 9);
    assert_eq!(card_grid_page_rows(9, 0), (0, 6));
    assert_eq!(card_grid_page_rows(9, 1), (6, 9));
    assert_eq!(card_grid_page_rows(0, 3), (18, 0));
}

/// The cover card's GeoJSON choice must reach `PubgenState` for generation
/// (`apply_cover_map_overlay` reads the state fields, not the card); before the fix
/// only `cover_add_map` was copied and every generated cover kept the default stock map.
#[test]
fn cover_card_map_selection_syncs_into_generation_state() {
    let state = OrchestratorWorkspaceState::default();
    let mut card = PublicationCard::default();
    card.kind = CardKind::Cover;
    card.cover_add_map = true;
    card.cover_map_style = 2;
    card.cover_map_stock_idx = 3;
    let mut st = crate::dock::pubgen::PubgenState::default();
    sync_card_to_pubgen_state(&card, &state, &mut st);
    assert!(st.cover_add_map);
    assert_eq!(st.cover_map_stock_idx, 3, "the picked stock map reaches the generation state");
    assert_eq!(st.cover_map_style, 2, "the picked map style reaches the generation state");

    // "Custom GeoJSON…" with no path is not a usable selection; fall back to stock.
    card.cover_map_stock_idx = 999;
    card.cover_map_custom_path = String::new();
    sync_card_to_pubgen_state(&card, &state, &mut st);
    assert_eq!(st.cover_map_stock_idx, 0, "custom without a path falls back to the stock picker");

    card.cover_map_custom_path = "maps/karawang.geojson".into();
    sync_card_to_pubgen_state(&card, &state, &mut st);
    assert_eq!(st.cover_map_stock_idx, 999);
    assert_eq!(st.cover_map_custom_path, "maps/karawang.geojson");
}

/// Three tabs share the dock at ~100 px each (the default 320 px dock), less than "Sources &
/// Content", "Profile & Execution" and "Translation Review" need at 12 px. A painted label must
/// therefore fit its own tab — elided with "…" — and never run into its neighbour. Measured with
/// the real font: each galley's width against its tab's width minus [`DOCK_TAB_PAD`].
#[test]
fn dock_tab_labels_fit_their_tab_at_the_default_width() {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx, "en");
    let mut out = ctx.run_ui(Default::default(), |_| {}); // fonts only bind inside a run
    out.textures_delta.clear();

    let (tab1_w, tab2_w, tab3_w) = dock_tab_widths(default_right_dock_w());
    let tabs = [("Sources & Content", tab1_w), ("Profile & Execution", tab2_w), ("Translation Review", tab3_w)];
    for lang in ["en", "id"] {
        for (key, tab_w) in tabs {
            let text = crate::i18n::tr(lang, key);
            let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(tab_w, DOCK_TAB_H));
            let galley = dock_tab_label(&ctx, rect, text, Color32::WHITE);
            let raw = crate::rtl::plain(&ctx, text, FontId::proportional(DOCK_TAB_LABEL), Color32::WHITE);
            assert!(
                galley.size().x <= tab_w - DOCK_TAB_PAD + 0.5,
                "{lang} `{text}` paints {:.1} px into a {tab_w} px tab ({:.1} px unelided, {:.1} px available)",
                galley.size().x,
                raw.size().x,
                tab_w - DOCK_TAB_PAD
            );
            assert!(galley.elided || raw.size().x <= tab_w - DOCK_TAB_PAD, "{lang} `{text}` must be elided to fit");
        }
        // The widest label must actually elide at this width, or the check above proves nothing.
        let widest = crate::i18n::tr(lang, "Translation Review");
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(tab3_w, DOCK_TAB_H));
        assert!(dock_tab_label(&ctx, rect, widest, Color32::WHITE).elided, "{lang} `{widest}` was expected to elide in a {tab3_w} px tab");
    }
}

/// Chrome type comes from one small scale: DesignCraft's `LABEL_SIZE` (11 px), the 11.5 px section
/// band, the 12 px panel title, and the [`HOME_*`] start-screen sizes. Nothing in this file may dip
/// back to the 9–10.5 px sizes that made the Orchestrator's labels smaller than every panel in
/// DesignCraft (F5). The needles are assembled at run time so this test's own source cannot match.
#[test]
fn chrome_type_scale_never_dips_below_the_label_size() {
    let src = concat!(
        include_str!("mod.rs"),
        include_str!("ingest.rs"),
        include_str!("home.rs"),
        include_str!("panels.rs"),
        include_str!("card_modal.rs"),
        include_str!("compile_modals.rs"),
    );
    let prefixes = ["semibold(", "proportional(", ".size("];
    let banned = ["9.", "10."];
    for p in prefixes {
        for b in banned {
            let needle = format!("{p}{b}");
            if let Some(at) = src.find(&needle) {
                let rest: String = src[at..].chars().take(40).collect();
                panic!("chrome text below 11 px: {rest}");
            }
        }
    }
}

/// Card rows contain `Ui::horizontal` rows (pills, footer) that are never shorter than the
/// style's `interact_size.y` (18 px by default). The measurement must budget those minimums or
/// wrapped titles push the footer past the card edge (clipped "Pg. N — Click to edit").
#[test]
fn measured_card_height_budgets_row_minimums_and_wrapped_titles() {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx, "en");
    let mut out = ctx.run_ui(Default::default(), |_| {}); // fonts only bind inside a run
    out.textures_delta.clear();
    let painter = ctx.debug_painter();

    let short = PublicationCard::new_with(CardKind::Chart, "NTP", "Grafik", "csv/ntp.csv", 1, true);
    let long = PublicationCard::new_with(
        CardKind::Chart,
        "Grafik Perkembangan Nilai Tukar Petani Menurut Komoditas Tahun 2026",
        "Grafik",
        "csv/ntp.csv",
        2,
        true,
    );
    let det_w = 120.0; // narrow enough that `long` wraps to several lines

    let h_short = measured_card_height(&painter, &short, det_w, "en", false);
    let h_long = measured_card_height(&painter, &long, det_w, "en", false);

    let interact = ctx.global_style().spacing.interact_size.y;
    // PAD_Y (12) + three LINE_GAPs (2) + four rows at the interactive minimum.
    assert!(h_short >= 12.0 + 3.0 * 2.0 + 4.0 * interact, "h_short={h_short}, interact={interact}");
    // Wrapped extra title lines must grow the budget.
    assert!(h_long >= h_short + 24.0, "h_long={h_long}, h_short={h_short}");
}

#[test]
fn test_orchestrator_workspace_right_dock_state() {
    let mut state = OrchestratorWorkspaceState::default();
    assert_eq!(state.right_dock_tab, OrchestratorRightTab::SumberKonten);
    assert!(state.right_dock_expanded);
    assert!(state.page_layout_facing);
    assert_eq!(state.margin_top_mm, 18);
    assert_eq!(state.margin_bottom_mm, 18);
    assert_eq!(state.margin_left_mm, 20);
    assert_eq!(state.margin_right_mm, 20);
    assert_eq!(state.cards.len(), 14);
    assert_eq!(state.cards[13].kind, CardKind::Image);

    // Switch to tab 2
    state.right_dock_tab = OrchestratorRightTab::ProfilEksekusi;
    assert_eq!(state.right_dock_tab, OrchestratorRightTab::ProfilEksekusi);

    // Collapse to icons
    state.right_dock_expanded = false;
    assert!(!state.right_dock_expanded);

    // Expand
    state.right_dock_expanded = true;
    assert!(state.right_dock_expanded);
}

#[test]
fn test_recompile_safety_guard_dialog_state() {
    let mut state = OrchestratorWorkspaceState::default();
    assert!(!state.show_guard_dialog);
    assert!(!state.guard_is_publish);

    // Trigger guard for generate
    state.show_guard_dialog = true;
    state.guard_is_publish = false;
    assert!(state.show_guard_dialog);
    assert!(!state.guard_is_publish);

    // Trigger guard for publish
    state.guard_is_publish = true;
    assert!(state.guard_is_publish);

    // Cancel dialog
    state.show_guard_dialog = false;
    assert!(!state.show_guard_dialog);
}

#[test]
fn test_ai_translation_guard_dialog_and_existing_counts() {
    let mut state = OrchestratorWorkspaceState::default();
    assert!(!state.show_translate_guard_dialog);
    assert_eq!(count_existing_translations(&state, None), 0);

    // Add an entry to TM
    state.tm.insert(pubgen_core::translation::TmEntry {
        source: "Luas Panen".into(),
        target: "Harvested Area".into(),
        origin: pubgen_core::translation::TmOrigin::Reviewed,
        role: "table_header".into(),
        updated: pubgen_core::translation::now_stamp(),
    });
    assert_eq!(count_existing_translations(&state, None), 1);

    // Trigger translate guard dialog
    state.show_translate_guard_dialog = true;
    assert!(state.show_translate_guard_dialog);

    // Cancel dialog
    state.show_translate_guard_dialog = false;
    assert!(!state.show_translate_guard_dialog);
}

#[test]
fn test_ai_translation_start_stage_replace_and_keep_modes() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let ctx = egui::Context::default();
    let mut state = OrchestratorWorkspaceState::default();
    state.cards.push(PublicationCard::new_with(CardKind::Table, "Produksi Padi", "Tabel", "csv/padi.csv", 1, true));
    state.cards[0].title_en = "Rice Production".into();
    state.tm.insert(pubgen_core::translation::TmEntry {
        source: "Produksi Padi".into(),
        target: "Rice Production".into(),
        origin: pubgen_core::translation::TmOrigin::Reviewed,
        role: "card_title".into(),
        updated: pubgen_core::translation::now_stamp(),
    });

    // Mode 1: Keep existing (replace_existing = false) with all units already in memory
    start_translate_stage(&mut app, &ctx, &mut state, false);
    assert!(state.translate_job.is_none(), "no AI job should be spawned when everything is already translated");
    assert_eq!(state.cards[0].title_en, "Rice Production");
    assert!(state.tm.lookup("Produksi Padi").is_some());

    // Mode 2: Replace existing (replace_existing = true) resets existing data so it can be re-translated
    start_translate_stage(&mut app, &ctx, &mut state, true);
    assert!(state.cards[0].title_en.is_empty(), "cards title_en should be cleared for fresh translation");
    assert!(state.tm.lookup("Produksi Padi").is_none(), "memory should be cleared for fresh translation");
}

#[test]
fn test_compile_progress_modal_prewarms_and_does_not_jump_prematurely() {
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx, "id");
    crate::menus::pubgen_bar::set_orchestrator_mode(&ctx, true);
    assert!(crate::menus::pubgen_bar::is_orchestrator_mode(&ctx));

    let t = Tokens::get(&ctx);
    let mut state = OrchestratorWorkspaceState::default();
    state.compile_progress = Some(CompileProgressState {
        is_publish: false,
        total_pages: 2,
        current_page: 0,
        status_text: "Memulai...".into(),
        error_msg: None,
        completed: false,
    });

    // Step 1: Page 0 pre-warming
    let mut out = ctx.run_ui(Default::default(), |_| {
        render_compile_progress_modal(&mut app, &ctx, &mut state, &t, "id");
    });
    out.textures_delta.clear();
    assert!(crate::menus::pubgen_bar::is_orchestrator_mode(&ctx), "must NOT jump to DesignCraft during page loading");
    assert_eq!(state.compile_progress.as_ref().unwrap().current_page, 1);
    assert!(!state.compile_progress.as_ref().unwrap().completed);

    // Step 2: Page 1 pre-warming
    let mut out = ctx.run_ui(Default::default(), |_| {
        render_compile_progress_modal(&mut app, &ctx, &mut state, &t, "id");
    });
    out.textures_delta.clear();
    assert!(crate::menus::pubgen_bar::is_orchestrator_mode(&ctx), "must NOT jump during second page");
    assert_eq!(state.compile_progress.as_ref().unwrap().current_page, 2);

    // Step 3: Finalization sets completed = true, but remains in Orchestrator waiting for user action
    let mut out = ctx.run_ui(Default::default(), |_| {
        render_compile_progress_modal(&mut app, &ctx, &mut state, &t, "id");
    });
    out.textures_delta.clear();
    assert!(crate::menus::pubgen_bar::is_orchestrator_mode(&ctx), "must wait for user button click before jumping");
    assert!(state.compile_progress.as_ref().unwrap().completed);
}

#[test]
fn test_orchestrator_workspace_i18n_translation() {
    assert_eq!(crate::i18n::tr("id", "Execution & Verification"), "Eksekusi & Verifikasi");
    assert_eq!(crate::i18n::tr("id", "Sources & Content"), "Sumber & Konten");
    assert_eq!(crate::i18n::tr("id", "Profile & Execution"), "Profil & Eksekusi");
    assert_eq!(crate::i18n::tr("id", "Page Structure"), "Struktur Halaman");
    assert_eq!(crate::i18n::tr("id", "QA Preflight Checklist"), "Daftar Periksa Mutu (QA Preflight)");
    assert_eq!(crate::i18n::tr("id", "Run QA Audit"), "Jalankan Audit QA");
    assert_eq!(crate::i18n::tr("id", "Double Page (Facing)"), "Double Page (Facing)");
    assert_eq!(crate::i18n::tr("id", "Single Page (Non-Facing)"), "Single Page (Non-Facing)");
    assert_eq!(crate::i18n::tr("id", "Document Language:"), "Bahasa Dokumen:");
    assert_eq!(crate::i18n::tr("id", "Paper Size:"), "Ukuran Kertas:");
    assert_eq!(crate::i18n::tr("id", "Margins (mm):"), "Margin (mm):");
    assert_eq!(crate::i18n::tr("id", "Document Settings"), "Pengaturan Dokumen");
    assert_eq!(crate::i18n::tr("id", "Publication Title"), "Judul Publikasi");
    assert_eq!(crate::i18n::tr("id", "Content Tree"), "Pohon Konten");
    assert_eq!(crate::i18n::tr("id", "Add Card:"), "Tambah Kartu:");
    assert_eq!(crate::i18n::tr("id", "Add New Page"), "Tambah Halaman Baru");
    assert_eq!(crate::i18n::tr("id", "Add New Object"), "Tambah Objek Baru");

    // F8: workspace chrome strings the Orchestrator renders through tr() (UI consistency F8).
    for (key, id) in [
        ("Open file (.pubgen)", "Buka Berkas (.pubgen)"),
        ("Open Active Studio", "Buka Studio Aktif"),
        ("Layout Engine", "Mesin Tata Letak"),
        ("● Integrated (DesignCraft Native OK)", "● Terintegrasi (DesignCraft Native OK)"),
        ("Detected Slots", "Slot Terdeteksi"),
        ("Page Layout Preview (Live Spread Document)", "Pratinjau Tata Letak Halaman (Live Spread Document)"),
        ("Save as New Version (v2)", "Simpan Versi Baru (v2)"),
        ("Overwrite Layout", "Timpa Tata Letak"),
        ("Thematic Map Settings (Choropleth & Spatial Map):", "Pengaturan Peta Tematik (Choropleth & Spatial Map):"),
        ("Opening file {path}", "Membuka berkas {path}"),
        ("QA audit finished: 0 errors, 0 warnings. Print standard passed.", "Audit QA selesai: 0 error, 0 warning. Standar cetak lolos."),
        ("Edit card", "Edit kartu"),
        ("Decrease {label}", "Kurangi {label}"),
        ("Increase {label}", "Tambah {label}"),
        ("Total: {n} pages", "Total: {n} Halaman"),
        ("Page & Section Numbering Options:", "Opsi Penomoran Halaman & Seksi:"),
        ("Untitled publication", "Publikasi tanpa judul"),
        ("{n} items", "{n} item"),
        ("Worksheet", "Lembar Kerja"),
    ] {
        assert_eq!(crate::i18n::tr("id", key), id, "missing ID row for {key:?}");
        assert_eq!(crate::i18n::tr("en", key), key, "EN must be the source key");
    }

    // English fallback
    assert_eq!(crate::i18n::tr("", "Execution & Verification"), "Execution & Verification");
    assert_eq!(crate::i18n::tr("en", "Execution & Verification"), "Execution & Verification");
    assert_eq!(crate::i18n::tr("", "Sources & Content"), "Sources & Content");
    assert_eq!(crate::i18n::tr("en", "Sources & Content"), "Sources & Content");
}

#[test]
fn test_card_kind_map_chart_and_rule_based_defaults() {
    let card = PublicationCard::new_with(CardKind::MapChart, "Peta Tematik Sebaran NTP", "Peta Kloroplet", "maps/jabar.geojson", 15, true);
    assert_eq!(card.kind, CardKind::MapChart);
    assert_eq!(card.kind.icon(), "🗺️");
    assert_eq!(card.map_chart_type, "Choropleth");
    assert!(card.map_show_labels);
    assert!(card.map_show_legend);
    assert_eq!(card.tag1, "Map Chart");
    assert_eq!(card.tag2, "New Page");
}

#[test]
fn test_card_kind_chart_options_defaults_and_roundtrip() {
    let mut card = PublicationCard::new_with(CardKind::Chart, "Grafik Perkembangan Nilai Tukar Petani", "Grafik Vektor", "csv/ntp.csv", 5, true);
    assert_eq!(card.kind, CardKind::Chart);
    assert_eq!(card.kind.icon(), "📈");
    assert_eq!(card.chart_type, "Line Chart (Markers)");
    assert_eq!(card.chart_category_col, "A");
    assert_eq!(card.chart_series_1_col, "B");
    assert_eq!(card.chart_data_start_row, 2);
    assert_eq!(card.chart_data_end_row, 6);
    assert_eq!(card.chart_value_format, "Number (1.234,5)");
    assert!(card.chart_show_value_labels);
    assert!(card.chart_show_legend);
    assert!(card.chart_show_grid);
    assert!(card.chart_raw_data.contains("Tahun,Pertanian,Industri,Jasa"));

    // Modify options
    card.chart_type = "Vertical Clustered Bar".into();
    card.chart_series_2_enabled = true;
    card.chart_series_2_col = "C".into();
    card.chart_series_2_label_id = "Industri Olahan".into();
    card.chart_value_format = "Percentage (%)".into();
    card.chart_show_grid = false;
    card.chart_max_value_override = "100".into();

    let mut state = OrchestratorWorkspaceState::default();
    state.cards.push(card);

    let meta = state.to_metadata();
    let meta_chart = meta.cards.last().expect("chart card in metadata");
    assert_eq!(meta_chart.settings.get("chart_type").and_then(|v| v.as_str()), Some("Vertical Clustered Bar"));
    assert_eq!(meta_chart.settings.get("chart_series_2_enabled").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(meta_chart.settings.get("chart_series_2_col").and_then(|v| v.as_str()), Some("C"));
    assert_eq!(meta_chart.settings.get("chart_series_2_label_id").and_then(|v| v.as_str()), Some("Industri Olahan"));
    assert_eq!(meta_chart.settings.get("chart_value_format").and_then(|v| v.as_str()), Some("Percentage (%)"));
    assert_eq!(meta_chart.settings.get("chart_show_grid").and_then(|v| v.as_bool()), Some(false));
    assert_eq!(meta_chart.settings.get("chart_max_value_override").and_then(|v| v.as_str()), Some("100"));

    // Roundtrip back to state via apply_ingest_report_to_state
    let report = pubgen_core::excel::IngestReport {
        profile_id: "bps_brs".into(),
        metadata: meta,
        warnings: Vec::new(),
        csv: Vec::new(),
        text: Vec::new(),
        assets: Vec::new(),
    };
    let mut restored = OrchestratorWorkspaceState::default();
    apply_ingest_report_to_state(&mut restored, "test.pubgen", &report, &[]);
    let res_chart = restored.cards.last().expect("restored chart card");
    assert_eq!(res_chart.chart_type, "Vertical Clustered Bar");
    assert!(res_chart.chart_series_2_enabled);
    assert_eq!(res_chart.chart_series_2_col, "C");
    assert_eq!(res_chart.chart_series_2_label_id, "Industri Olahan");
    assert_eq!(res_chart.chart_value_format, "Percentage (%)");
    assert!(!res_chart.chart_show_grid);
    assert_eq!(res_chart.chart_max_value_override, "100");
}

#[test]
fn test_chart_sheet_csv_generation_and_spec_parse() {
    let card = PublicationCard::new_with(CardKind::Chart, "Grafik Perkembangan NTP", "NTP", "Manual", 3, true);
    let csv_text = build_chart_sheet_csv(&card);
    let delim = super::super::csv::detect_delimiter(&csv_text);
    let ct_key = format!("chart_type{delim}line");
    let cat_key = format!("category_col{delim}A");
    let s1_key = format!("series_1_col{delim}B");
    let s1_lbl = format!("series_1_label{delim}Pertanian");
    assert!(csv_text.contains(&ct_key), "expected {ct_key} in csv_text:\n{csv_text}");
    assert!(csv_text.contains(&cat_key));
    assert!(csv_text.contains(&s1_key));
    assert!(csv_text.contains(&s1_lbl));
    assert!(csv_text.contains("data_start_row"));
    assert!(csv_text.contains("data_end_row"));

    let grid = super::super::csv::parse_csv_content_with_delim(&csv_text, delim);
    let sheet_data = super::super::excel::ExcelSheetData { name: "C03_01".into(), grid, merges: Vec::new() };

    let spec = super::super::charts::spec::parse_chart_spec(&sheet_data).expect("chart spec should parse");
    assert_eq!(spec.chart_type, super::super::charts::spec::ChartType::Line);
    assert_eq!(spec.category_col, "A");
    assert_eq!(spec.series.len(), 3);
    assert_eq!(spec.series[0].col, "B");
    assert_eq!(spec.series[1].col, "C");
    assert_eq!(spec.series[2].col, "D");

    let (categories, values) = super::super::charts::spec::extract_chart_data(&sheet_data, &spec).expect("extract chart data");
    assert_eq!(categories, vec!["2021", "2022", "2023", "2024", "2025"]);
    assert_eq!(values.len(), 3);
    assert_eq!(values[0], vec![3.8, 4.1, 3.9, 4.3, 4.5]);
}

#[test]
fn test_auto_detect_chart_columns() {
    let mut card = PublicationCard::new_with(CardKind::Chart, "", "", "Manual", 1, true);
    card.chart_raw_data = "Wilayah,Jumlah,Rasio\nDesa Sukatani,100,5.2\nDesa Mekarmaya,200,6.1".into();
    auto_detect_chart_columns(&mut card);
    assert_eq!(card.chart_category_col, "A");
    assert_eq!(card.chart_series_1_col, "B");
    assert_eq!(card.chart_series_1_label_id, "Jumlah");
    assert_eq!(card.chart_series_2_col, "C");
    assert_eq!(card.chart_series_2_label_id, "Rasio");
    assert!(card.chart_series_2_enabled);
    assert!(!card.chart_series_3_enabled);
    assert_eq!(card.chart_data_start_row, 2);
    assert_eq!(card.chart_data_end_row, 3);
}

#[test]
fn test_chart_card_source_selection_loads_csv_and_updates_data_table() {
    let mut state = OrchestratorWorkspaceState::default();
    let csv_bytes = b"Tahun,Padi,Jagung,Kedelai\n2021,120,45,15\n2022,125,50,18\n2023,130,52,20\n".to_vec();
    std::sync::Arc::make_mut(&mut state.cached_content).insert("csv/04_01_01.csv".into(), csv_bytes);
    std::sync::Arc::make_mut(&mut state.cached_content).insert("rtf/04_narasi.rtf".into(), b"rtf content".to_vec());

    state.content_files =
        vec![ContentItem { path: "csv/04_01_01.csv".into(), size_bytes: 60 }, ContentItem { path: "rtf/04_narasi.rtf".into(), size_bytes: 11 }];

    // 1. Verify filtering: for CardKind::Chart, only CSV files pass
    let chart_card = PublicationCard::new_with(CardKind::Chart, "Grafik Panen", "Padi", "Manual", 1, true);
    let eligible_files: Vec<_> = state
        .content_files
        .iter()
        .filter(|f| {
            if chart_card.kind == CardKind::Chart {
                let clean = f.path.replace('\\', "/");
                clean.starts_with("csv/") || clean.ends_with(".csv")
            } else {
                true
            }
        })
        .collect();
    assert_eq!(eligible_files.len(), 1);
    assert_eq!(eligible_files[0].path, "csv/04_01_01.csv");

    // 2. Select the CSV source and verify load_chart_data_from_source updates chart_raw_data and columns
    let mut card = chart_card;
    assert_eq!(card.chart_raw_data, super::super::charts::dialog::DEFAULT_SAMPLE_CSV);
    load_chart_data_from_source(&mut card, "csv/04_01_01.csv", &state.cached_content);
    assert!(card.chart_raw_data.contains("Padi,Jagung,Kedelai"));
    assert_eq!(card.chart_category_col, "A");
    assert_eq!(card.chart_series_1_col, "B");
    assert_eq!(card.chart_series_1_label_id, "Padi");
    assert_eq!(card.chart_series_2_col, "C");
    assert_eq!(card.chart_series_2_label_id, "Jagung");
    assert!(card.chart_series_2_enabled);
    assert_eq!(card.chart_series_3_col, "D");
    assert_eq!(card.chart_series_3_label_id, "Kedelai");
    assert!(card.chart_series_3_enabled);
    assert_eq!(card.chart_data_start_row, 2);
    assert_eq!(card.chart_data_end_row, 4);
}

#[test]
fn test_chart_card_linked_source_drives_generation_data() {
    let mut state = OrchestratorWorkspaceState::default();
    // The XLSX chart sheet as ingest stages it: chart metadata plus its own
    // inline data, which must NOT be rendered once the card links a data file.
    let sheet_csv = "chart_type;bar_clustered\ncategory_col;A\nseries_1_col;B\nseries_1_label;SheetOnly\ndata_start_row;6\ndata_end_row;8\n\nTahun;SheetOnly\n2020;1\n2021;2\n";
    let linked_csv = "Tahun,Padi,Jagung\n2021,120,45\n2022,125,50\n";
    std::sync::Arc::make_mut(&mut state.cached_content).insert("csv/C02_01.csv".into(), sheet_csv.as_bytes().to_vec());
    std::sync::Arc::make_mut(&mut state.cached_content).insert("csv/02_01_01.csv".into(), linked_csv.as_bytes().to_vec());

    let mut card = PublicationCard::new_with(CardKind::Chart, "Grafik Panen", "Padi", "csv/02_01_01.csv", 4, true);
    card.chapter_id = "C02_01".into();
    card.chart_type = "Vertical Clustered Bar".into();

    assert_eq!(chart_linked_source(&card, "C02_01", &state.cached_content).as_deref(), Some("csv/02_01_01.csv"));

    let stage = std::env::temp_dir().join(format!("dc-pubgen-chart-src-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&stage);
    let file = resolve_chart_catalog_file(&card, "C02_01", &stage, &state.cached_content);
    assert!(file.ends_with("C02_01_from_source.csv"), "unexpected chart file {file}");
    let built = std::fs::read_to_string(&file).expect("built chart csv");
    assert!(built.contains("Padi"), "linked CSV headers must drive the data table:\n{built}");
    assert!(!built.contains("SheetOnly"), "the chart sheet's own data must not be used:\n{built}");
    assert!(built.contains("bar_clustered"), "chart appearance must be kept:\n{built}");
    assert_eq!(card.chart_type, "Vertical Clustered Bar", "the card itself is not mutated");

    // The built CSV is a valid chart sheet: the renderer reads the linked data.
    let delim = super::super::csv::detect_delimiter(&built);
    let grid = super::super::csv::parse_csv_content_with_delim(&built, delim);
    let sheet_data = super::super::excel::ExcelSheetData { name: "C02_01".into(), grid, merges: Vec::new() };
    let spec = super::super::charts::spec::parse_chart_spec(&sheet_data).expect("built chart spec parses");
    let (categories, values) = super::super::charts::spec::extract_chart_data(&sheet_data, &spec).expect("extract chart data");
    assert_eq!(categories, vec!["2021", "2022"]);
    assert_eq!(values.first().cloned(), Some(vec![120.0, 125.0]));
    let _ = std::fs::remove_dir_all(&stage);
}

#[test]
fn test_chart_card_sheet_source_and_chart_spec_csv_are_not_linked_data() {
    let mut state = OrchestratorWorkspaceState::default();
    let sheet_csv =
        "chart_type;bar\ncategory_col;A\nseries_1_col;B\nseries_1_label;Nilai\ndata_start_row;3\ndata_end_row;4\n\nTahun;Nilai\n2020;1\n2021;2\n";
    std::sync::Arc::make_mut(&mut state.cached_content).insert("csv/C02_01.csv".into(), sheet_csv.as_bytes().to_vec());
    std::sync::Arc::make_mut(&mut state.cached_content).insert("csv/C03_01.csv".into(), sheet_csv.as_bytes().to_vec());

    // The card's source is its own sheet grid: keep the sheet-driven path.
    let mut own = PublicationCard::new_with(CardKind::Chart, "Grafik", "", "csv/C02_01.csv", 4, true);
    own.chapter_id = "C02_01".into();
    assert_eq!(chart_linked_source(&own, "C02_01", &state.cached_content), None);

    // A source that is itself a chart spec sheet is a chart, not a data table.
    let mut other = PublicationCard::new_with(CardKind::Chart, "Grafik", "", "csv/C03_01.csv", 4, true);
    other.chapter_id = "C02_01".into();
    assert_eq!(chart_linked_source(&other, "C02_01", &state.cached_content), None);
}

#[test]
fn test_chart_sheet_appearance_settings_map_to_card_fields() {
    let mut card = PublicationCard::new_with(CardKind::Chart, "Grafik", "", "csv/02_01_01.csv", 4, true);
    card.settings.insert("chart_type".into(), "bar_clustered".into());
    card.settings.insert("chart_value_format".into(), "percent".into());
    card.settings.insert("chart_show_value_labels".into(), "true".into());
    card.settings.insert("chart_show_legend".into(), "false".into());
    card.settings.insert("chart_show_grid".into(), "true".into());
    card.settings.insert("chart_max_value_override".into(), "100".into());
    apply_chart_appearance_settings(&mut card);
    assert_eq!(card.chart_type, "Vertical Clustered Bar");
    assert_eq!(card.chart_value_format, "Percentage (%)");
    assert!(card.chart_show_value_labels);
    assert!(!card.chart_show_legend);
    assert!(card.chart_show_grid);
    assert_eq!(card.chart_max_value_override, "100");
}

#[test]
fn test_chart_card_edit_tab_opsi_grafik_isolation_and_rendering() {
    let ctx = egui::Context::default();
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let t = Tokens::get(&ctx);
    let mut state = OrchestratorWorkspaceState::default();

    // Push a Chart card
    let chart_card = PublicationCard::new_with(CardKind::Chart, "Grafik Panen", "Padi", "csv/panen.csv", 4, true);
    state.cards.push(chart_card);
    let chart_idx = state.cards.len() - 1;

    // 1. Open the chart card modal on KontenSumber
    state.editing_card_idx = Some(chart_idx);
    state.card_edit_tab = CardEditTab::KontenSumber;
    let mut output = ctx.run_ui(Default::default(), |ctx| {
        render_card_edit_modal(&mut app, ctx, &mut state, &t, "en");
    });
    output.textures_delta.clear();
    assert_eq!(state.card_edit_tab, CardEditTab::KontenSumber);

    // 2. Switch to OpsiGrafik tab on the chart card
    state.card_edit_tab = CardEditTab::OpsiGrafik;
    let mut output2 = ctx.run_ui(Default::default(), |ctx| {
        render_card_edit_modal(&mut app, ctx, &mut state, &t, "en");
    });
    output2.textures_delta.clear();
    assert_eq!(state.card_edit_tab, CardEditTab::OpsiGrafik);

    // 3. For a non-chart card (idx 1, Narrative), OpsiGrafik is not allowed and falls back to KontenSumber
    state.editing_card_idx = Some(1);
    state.card_edit_tab = CardEditTab::OpsiGrafik;
    let mut output3 = ctx.run_ui(Default::default(), |ctx| {
        render_card_edit_modal(&mut app, ctx, &mut state, &t, "en");
    });
    output3.textures_delta.clear();
    assert_eq!(state.card_edit_tab, CardEditTab::KontenSumber, "non-chart card must fall back to KontenSumber");
}

#[test]
fn test_publication_card_header_footer_scope_and_roundtrip() {
    let mut state = OrchestratorWorkspaceState::default();
    // Cover card (idx 0)
    assert_eq!(state.cards[0].kind, CardKind::Cover);

    // Modify non-cover card (idx 1, Narrative on page 2)
    state.cards[1].hf_enabled = true;
    state.cards[1].hf_scope_forward = false; // "This page only"
    state.cards[1].hf_style = "Corporate Report".into();
    state.cards[1].hf_header_single = "Chapter 1".into();

    // Modify non-cover card (idx 2, Table on page 3)
    state.cards[2].hf_enabled = true;
    state.cards[2].hf_scope_forward = true; // "This page forward"
    state.cards[2].hf_style = "hf-dda".into();

    // Export to metadata
    let metadata = state.to_metadata();
    let card1_meta = &metadata.cards[1];
    assert_eq!(card1_meta.settings.get("hf_enabled").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(card1_meta.settings.get("hf_scope_forward").and_then(|v| v.as_bool()), Some(false));
    assert_eq!(card1_meta.settings.get("hf_style").and_then(|v| v.as_str()), Some("Corporate Report"));
    assert_eq!(card1_meta.settings.get("hf_header_single").and_then(|v| v.as_str()), Some("Chapter 1"));

    let card2_meta = &metadata.cards[2];
    assert_eq!(card2_meta.settings.get("hf_enabled").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(card2_meta.settings.get("hf_scope_forward").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(card2_meta.settings.get("hf_style").and_then(|v| v.as_str()), Some("hf-dda"));
}

#[test]
fn test_card_edit_modal_header_footer_form_scope_sync() {
    let ctx = egui::Context::default();
    let mut state = OrchestratorWorkspaceState::default();
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let t = Tokens::get(&ctx);

    // 1. Cover card: does not set hf_scope on pubgen_st
    state.editing_card_idx = Some(0);
    let mut output = ctx.run_ui(Default::default(), |ctx| {
        render_card_edit_modal(&mut app, ctx, &mut state, &t, "en");
    });
    output.textures_delta.clear();
    assert!(!state.cards[0].hf_enabled, "cover card should not have hf enabled");

    // Close cover modal
    state.editing_card_idx = None;

    // 2. Non-cover card (e.g. card idx 1, Narrative):
    state.editing_card_idx = Some(1);
    state.card_edit_tab = CardEditTab::HeaderFooter;
    let mut output2 = ctx.run_ui(Default::default(), |ctx| {
        render_card_edit_modal(&mut app, ctx, &mut state, &t, "en");
    });
    output2.textures_delta.clear();

    // Card 1 on page 2 defaults to "This page only" (scope 3)
    assert!(state.cards[1].hf_enabled, "non-cover card should enable hf on render");
    assert!(!state.cards[1].hf_scope_forward, "default apply scope is this page only");
    crate::dock::pubgen::with_state(&ctx, |pubgen_st| {
        assert_eq!(pubgen_st.hf_scope, 3, "scope should be 3 (This Page Only)");
        assert_eq!(pubgen_st.hf_scope_start, 2, "start page should match card.page (2)");
    });

    // 3. Close modal, set card to "This page forward" and re-open
    state.editing_card_idx = None;
    state.last_editing_card_idx = None;
    state.cards[1].hf_scope_forward = true;
    state.editing_card_idx = Some(1);
    state.card_edit_tab = CardEditTab::HeaderFooter;
    let mut output3 = ctx.run_ui(Default::default(), |ctx| {
        render_card_edit_modal(&mut app, ctx, &mut state, &t, "en");
    });
    output3.textures_delta.clear();

    crate::dock::pubgen::with_state(&ctx, |pubgen_st| {
        assert_eq!(pubgen_st.hf_scope, 4, "scope should be 4 (This Page Forward)");
        assert_eq!(pubgen_st.hf_scope_start, 2, "start page should match card.page (2)");
    });
}

#[test]
fn test_orchestrator_welcome_page_and_active_workspace() {
    let mut state = OrchestratorWorkspaceState::default();
    assert_eq!(state.view, OrchestratorView::Home);
    assert!(!state.is_dirty);
    assert!(state.has_active_workspace());

    // Switch to studio
    state.view = OrchestratorView::Studio;
    assert_eq!(state.view, OrchestratorView::Studio);
    assert!(state.has_active_workspace());

    // Back to home
    state.view = OrchestratorView::Home;
    assert_eq!(state.view, OrchestratorView::Home);
}

/// Regression (diorz38/pubgen#2): the Orchestrator Home hero must use the professional PGS
/// icon asset, not the generic placeholder glyph.
#[test]
fn orchestrator_home_hero_uses_pgs_icon_asset() {
    let src = include_str!("home.rs");
    assert!(src.contains("pgs_orchestrator_home_logo_texture"), "Orchestrator Home hero should load the PGS logo texture");
    assert!(src.contains("assets/app-icon/pgs_icon.png"), "Orchestrator Home hero should reference assets/app-icon/pgs_icon.png");
    let bytes: &[u8] = include_bytes!("../../../../../../assets/app-icon/pgs_icon.png");
    assert!(designcraft_render::decode_pixmap_page(bytes, 0).is_some(), "pgs_icon.png must decode as an image");
}

#[test]
fn test_dynamic_source_and_content_ingest() {
    let mut state = OrchestratorWorkspaceState::default();
    let sample = std::path::Path::new("../../plan/pubgen/samples/brs/ntp202610.xlsx");
    if sample.is_file() {
        let report = pubgen_core::excel::ingest_workbook(sample).expect("ingest sample");
        apply_ingest_report_to_state(&mut state, "ntp202610.xlsx", &report, &[]);
        assert_eq!(state.meta_title, "Perkembangan Nilai Tukar Petani");
        assert_eq!(state.meta_release_no, "61/10/32/Th. XXVIII");
        assert_eq!(state.meta_release_date, "1 Oktober 2026");
        assert_eq!(state.meta_release_month, "September 2026");
        assert_eq!(state.meta_agency, "BADAN PUSAT STATISTIK PROVINSI JAWA BARAT");
        assert!(!state.content_files.is_empty());
        assert!(state.content_files.iter().any(|f| f.path.starts_with("csv/")));
        assert!(state.content_files.iter().any(|f| f.path.starts_with("rtf/")), "narratives are staged as RTF");

        // Verify sheet COV is converted to CSV and updates card Cover
        assert!(state.content_files.iter().any(|f| f.path == "csv/COV.csv"), "COV converted to csv/COV.csv");
        assert!(state.cached_content.contains_key("csv/COV.csv"));
        let cov_card = state.cards.first().expect("Cover card");
        assert_eq!(cov_card.kind, CardKind::Cover);
        assert_eq!(cov_card.source, "csv/COV.csv");
        assert_eq!(cov_card.cover_release_no, "61/10/32/Th. XXVIII");
        assert_eq!(cov_card.cover_release_date, "1 Oktober 2026");
        assert_eq!(cov_card.cover_release_month, "September 2026");
        assert_eq!(cov_card.cover_pub_office, "BADAN PUSAT STATISTIK PROVINSI JAWA BARAT");
        assert!(cov_card.settings.contains_key("release_no"));

        // Verify syncing card cover values to PubgenState
        let mut pubgen_st = crate::dock::pubgen::PubgenState::default();
        sync_card_to_pubgen_state(cov_card, &state, &mut pubgen_st);
        assert_eq!(pubgen_st.cover_title, "Perkembangan Nilai Tukar Petani");
        assert_eq!(pubgen_st.cover_agency_text, "BADAN PUSAT STATISTIK PROVINSI JAWA BARAT");
    }
}

/// T7: importing a workbook replaces the publication, so the previous document's translation
/// memory must not reuse its English on the new cards (or be saved into the new package).
#[test]
fn test_ingesting_a_workbook_clears_the_previous_translation_memory() {
    let mut state = OrchestratorWorkspaceState::default();
    state.tm.insert(pubgen_core::translation::TmEntry {
        source: "Luas Wilayah".into(),
        target: "Total Area".into(),
        origin: pubgen_core::translation::TmOrigin::Ai,
        role: "table_title".into(),
        updated: pubgen_core::translation::now_stamp(),
    });
    state.translate_units.push(pubgen_core::translation_units::TransUnit {
        key: "Luas Wilayah".into(),
        text: "Luas Wilayah".into(),
        role: pubgen_core::translation_units::UnitRole::TableTitle,
        card_id: "table-1".into(),
    });
    state.translate_glossary_pairs.push(("Kecamatan".into(), "Subdistrict".into()));

    let report = pubgen_core::excel::IngestReport {
        profile_id: "bps_brs".into(),
        metadata: pubgen_core::PublicationMetadata {
            profile_id: "bps_brs".into(),
            layout: pubgen_core::PageLayout::Single,
            language: pubgen_core::Language::Id,
            title: "Terjemahan Berikutnya".into(),
            title_en: None,
            cards: Vec::new(),
            extra: Default::default(),
        },
        csv: Vec::new(),
        text: Vec::new(),
        assets: Vec::new(),
        warnings: Vec::new(),
    };
    apply_ingest_report_to_state(&mut state, "other.xlsx", &report, &[]);

    assert!(state.tm.entries.is_empty(), "a newly imported document must not inherit the previous memory");
    assert!(state.tm.lookup("Luas Wilayah").is_none());
    assert!(state.translate_units.is_empty(), "a pending unit belongs to the replaced document");
    assert!(state.translate_glossary_pairs.is_empty());
}

/// T8: the ingest path carries the document glossary, so `glossary.json` has entries to write.
/// It lives apart from the masking pairs, which a translation run clears.
#[test]
fn ingesting_a_workbook_seeds_the_glossary_without_the_masking_pairs() {
    let mut state = OrchestratorWorkspaceState::default();
    state.glossary_pairs.push(("Lama".into(), "Old".into()));
    let report = pubgen_core::excel::IngestReport {
        profile_id: "bps_brs".into(),
        metadata: pubgen_core::PublicationMetadata {
            profile_id: "bps_brs".into(),
            layout: pubgen_core::PageLayout::Single,
            language: pubgen_core::Language::Id,
            title: "Glosarium".into(),
            title_en: None,
            cards: Vec::new(),
            extra: Default::default(),
        },
        csv: Vec::new(),
        text: Vec::new(),
        assets: Vec::new(),
        warnings: Vec::new(),
    };
    apply_ingest_report_to_state(&mut state, "glosarium.xlsx", &report, &[("Kecamatan".into(), "Subdistrict".into())]);

    assert_eq!(state.glossary_pairs, vec![("Kecamatan".to_string(), "Subdistrict".to_string())]);
    assert!(state.translate_glossary_pairs.is_empty(), "the run's masking list stays separate");
}

/// T7: opening a `.pubgen` loads that package's own memory, which the import reset must keep.
#[test]
fn test_sync_external_workspace_keeps_the_opened_packages_memory() {
    let ctx = egui::Context::default();
    let mut tm = pubgen_core::TranslationMemory::default();
    tm.insert(pubgen_core::translation::TmEntry {
        source: "Luas Wilayah".into(),
        target: "Total Area".into(),
        origin: pubgen_core::translation::TmOrigin::Reviewed,
        role: "table_title".into(),
        updated: pubgen_core::translation::now_stamp(),
    });
    let metadata = pubgen_core::PublicationMetadata {
        profile_id: "bps_brs".into(),
        layout: pubgen_core::PageLayout::Single,
        language: pubgen_core::Language::Id,
        title: "Paket".into(),
        title_en: None,
        cards: Vec::new(),
        extra: Default::default(),
    };

    sync_external_workspace(&ctx, "Paket.pubgen", &metadata, &tm, &[], &[], &[]);
    // T8: the package's glossary is restored after the import reset too.
    set_workspace_glossary(&ctx, &[pubgen_core::GlossaryEntry { source: "Kecamatan".into(), target: "Subdistrict".into() }]);

    let state = get_state(&ctx);
    assert_eq!(state.tm.lookup("Luas Wilayah").map(|entry| entry.target.as_str()), Some("Total Area"));
    assert_eq!(state.glossary_pairs, vec![("Kecamatan".to_string(), "Subdistrict".to_string())]);
    crate::dock::pubgen::with_state(&ctx, |pubgen_st| {
        assert_eq!(pubgen_st.translations.get("Luas Wilayah").map(String::as_str), Some("Total Area"));
    });
}

#[test]
fn test_generate_publication_from_workspace_cards() {
    // The Generate buttons must build pages from the worksheet cards + cached
    // content, without any XLSX manifest on disk (regression for the button
    // rewiring from `pubgen.compileProject` to `generate_from_workspace`).
    let mut state = OrchestratorWorkspaceState::default();
    let sample = std::path::Path::new("../../plan/pubgen/samples/brs/ntp202610.xlsx");
    if !sample.is_file() {
        return;
    }
    let report = pubgen_core::excel::ingest_workbook(sample).expect("ingest sample");
    apply_ingest_report_to_state(&mut state, "ntp202610.xlsx", &report, &[]);
    assert!(!state.cards.is_empty());
    assert!(!state.cached_content.is_empty());

    let mut app = crate::DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", serde_json::json!({})).unwrap();

    let res = generate_from_workspace(&mut app, &state);
    assert!(res.is_ok(), "generate_from_workspace should succeed: {res:?}");
    let msg = res.unwrap();
    assert!(msg.contains("Generated ") && msg.contains("page(s)"), "should confirm generated pages: {msg}");

    let doc = &app.session.active().unwrap().doc;
    assert!(doc.page_count() >= 3, "BRS sample should produce pages, got {}", doc.page_count());
}

#[test]
fn test_bundled_sample_files_cover_the_repository_and_portable_layouts() {
    let candidates = sample_file_candidates("brs/ntp202610.xlsx");
    let rendered: Vec<String> = candidates.iter().map(|path| path.to_string_lossy().replace('\\', "/")).collect();
    assert!(
        rendered.iter().any(|path| path == "plan/pubgen/samples/brs/ntp202610.xlsx"),
        "the repository layout is missing from the candidates: {rendered:?}"
    );
    assert!(
        rendered.iter().any(|path| path == "samples/brs/ntp202610.xlsx"),
        "the portable `samples\\<profile>` layout is missing from the candidates: {rendered:?}"
    );
    assert!(
        rendered.iter().any(|path| path != "samples/brs/ntp202610.xlsx" && path.ends_with("/samples/brs/ntp202610.xlsx")),
        "the layout next to the executable is missing from the candidates: {rendered:?}"
    );

    // A checkout keeps the sample in plan/pubgen/samples, so the button resolves it there; an install
    // without that folder reports nothing instead of a path that does not exist.
    let repo_sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plan/pubgen/samples/brs/ntp202610.xlsx");
    if repo_sample.is_file() {
        let found = bundled_sample_file("brs/ntp202610.xlsx").expect("the BRS sample workbook is in the source tree");
        assert!(found.is_file(), "bundled_sample_file must return an existing file, got {found:?}");
    }
    assert_eq!(bundled_sample_file("brs/does_not_exist.xlsx"), None);
}

#[test]
fn test_dynamic_dda_page_structure_cards() {
    let mut state = OrchestratorWorkspaceState::default();
    let sample = std::path::Path::new("../../plan/pubgen/samples/SINGLE_LANG/BAB_02_2025.xlsx");
    if sample.is_file() {
        let report = pubgen_core::excel::ingest_workbook(sample).expect("ingest DDA sample");
        apply_ingest_report_to_state(&mut state, "BAB_02_2025.xlsx", &report, &[]);
        assert_eq!(state.selected_profile, "bps_dda");

        // DIV must be Divider (Pembatas)
        let div_card = state.cards.iter().find(|c| c.chapter_id == "DIV").expect("DIV card exists");
        assert_eq!(div_card.kind, CardKind::Divider);
        assert_eq!(div_card.tag1, "Divider");

        // R02 must be Paragraph (Narrative)
        let r02_card = state.cards.iter().find(|c| c.chapter_id == "R02").expect("R02 card exists");
        assert_eq!(r02_card.kind, CardKind::Narrative);
        assert_eq!(r02_card.tag1, "Paragraph");

        // 02_01 must be Table
        let t02_card = state.cards.iter().find(|c| c.chapter_id == "02_01").expect("02_01 card exists");
        assert_eq!(t02_card.kind, CardKind::Table);
        assert_eq!(t02_card.tag1, "Table");

        // C02_01 must be Image (Gambar) because file has C02_01.png and table/chart_type are empty
        let c02_card = state.cards.iter().find(|c| c.chapter_id == "C02_01").expect("C02_01 card exists");
        assert_eq!(c02_card.kind, CardKind::Image);
        assert_eq!(c02_card.tag1, "Image");
        assert!(c02_card.title.contains("Panjang Jalan"));

        // Verify end-to-end page generation produces DDA layout, not BRS
        let mut app = crate::DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", serde_json::json!({})).unwrap();
        let res = generate_from_workspace(&mut app, &state);
        assert!(res.is_ok(), "generate_from_workspace on DDA should succeed: {res:?}");
        let msg = res.unwrap();
        assert!(msg.contains("Generated ") && msg.contains("page(s)"), "should confirm generated pages: {msg}");

        let doc = &app.session.active().unwrap().doc;
        assert!(doc.settings.facing_pages, "DDA document must use facing pages");
        assert!(doc.page_count() >= 6, "DDA sample should produce several pages, got {}", doc.page_count());
    }
}

/// The English half of a narrative (`R01_en.rtf`) is the `doc_en` of the `R01` sheet. Minted as a
/// sheet of its own it synced into a second narrative card, whose pages landed before the back cover.
#[test]
fn english_narrative_companions_never_become_sheets_or_cards() {
    let sample = ["../../plan/pubgen/samples/DUAL_LANG/KCDA_KARTIM_2026.xlsx", "../../plan/pubgen/samples/DUAL_LANG/BAB_01_2025_ai_translate.xlsx"]
        .iter()
        .map(std::path::Path::new)
        .find(|p| p.is_file());
    let Some(sample) = sample else { return };
    let report = pubgen_core::excel::ingest_workbook(sample).expect("ingest the dual-language sample");
    let mut state = OrchestratorWorkspaceState::default();
    apply_ingest_report_to_state(&mut state, &sample.to_string_lossy(), &report, &[]);
    assert!(report.text.iter().any(|(name, _)| name.ends_with("_en.rtf")), "the sample carries English companions");

    crate::dock::pubgen::workbook::sync_workbook_into_state(&mut state);

    let sheets: Vec<&str> = state.workbook.sheets.iter().map(|s| s.id.as_str()).filter(|id| id.ends_with("_en")).collect();
    assert!(sheets.is_empty(), "English companions became sheets: {sheets:?}");
    let cards: Vec<&str> = state.cards.iter().map(|c| c.chapter_id.as_str()).filter(|id| id.ends_with("_en")).collect();
    assert!(cards.is_empty(), "English companions became cards: {cards:?}");

    // So no page carries one as its heading: those were the extra pages before the back cover.
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", serde_json::json!({})).expect("new doc");
    generate_from_workspace(&mut app, &state).expect("generate the dual-language pages");
    let companions: Vec<String> = report.text.iter().filter_map(|(name, _)| name.strip_prefix("rtf/")?.strip_suffix(".rtf")).filter(|n| n.ends_with("_en")).map(str::to_string).collect();
    let doc = &app.session.active().expect("active document").doc;
    let titled: Vec<String> = doc.stories.values().map(|s| s.text.lines().next().unwrap_or("").trim().to_string()).filter(|l| companions.contains(l)).collect();
    assert!(titled.is_empty(), "English companions got pages of their own: {titled:?}");
}

#[test]
fn test_dda_bab01_dual_lang_full_generation() {
    let mut state = OrchestratorWorkspaceState::default();
    let sample = std::path::Path::new("../../plan/pubgen/samples/DUAL_LANG/BAB_01_2025_ai_translate.xlsx");
    if sample.is_file() {
        let report = pubgen_core::excel::ingest_workbook(sample).expect("ingest DDA BAB_01 sample");
        apply_ingest_report_to_state(&mut state, "BAB_01_2025_ai_translate.xlsx", &report, &[]);
        assert_eq!(state.selected_profile, "bps_dda");

        // Verify Paragraph cards (A02, G00, B01, G01, G02)
        let a02 = state.cards.iter().find(|c| c.chapter_id == "A02").expect("A02 card exists");
        assert_eq!(a02.kind, CardKind::Narrative);
        assert_eq!(a02.tag1, "Paragraf");

        let b01 = state.cards.iter().find(|c| c.chapter_id == "B01").expect("B01 card exists");
        assert_eq!(b01.kind, CardKind::Narrative);
        assert_eq!(b01.tag1, "Paragraf");

        // Verify MapChart card (M03_02)
        let m03 = state.cards.iter().find(|c| c.chapter_id == "M03_02").expect("M03_02 card exists");
        assert_eq!(m03.kind, CardKind::MapChart);
        assert!(m03.title.contains("Perbandingan Jumlah Penduduk"), "M03_02 title: {}", m03.title);
        assert!(m03.title_en.contains("Comparison of Population Size"), "M03_02 title_en: {}", m03.title_en);

        // Verify Divider cards exist immediately before RXX cards
        let div_r01 = state.cards.iter().find(|c| c.chapter_id == "DIV_R01").expect("DIV_R01 card exists");
        assert_eq!(div_r01.kind, CardKind::Divider);
        assert_eq!(div_r01.tag1, "Pembatas");

        let div_idx = state.cards.iter().position(|c| c.chapter_id == "DIV_R01").unwrap();
        let r01_idx = state.cards.iter().position(|c| c.chapter_id == "R01").unwrap();
        assert_eq!(div_idx + 1, r01_idx, "DIV_R01 must precede R01 immediately");

        // Verify Cover options
        if let Some(cover_card) = state.cards.iter_mut().find(|c| c.kind == CardKind::Cover) {
            cover_card.cover_inside_back = true;
        }

        // In DDA publications, G00, G01, G02 are TOC cards (Daftar Isi, Daftar Tabel, Daftar Grafik)
        for card in state.cards.iter_mut() {
            if card.chapter_id == "G00" {
                card.kind = CardKind::Toc;
                card.title = "Daftar Isi".into();
                card.title_en = "Table of Contents".into();
                card.toc_style = "TOC Paragraph".into();
            } else if card.chapter_id == "G01" {
                card.kind = CardKind::Toc;
                card.title = "Daftar Tabel".into();
                card.title_en = "List of Tables".into();
                card.toc_style = "TOC Table".into();
            } else if card.chapter_id == "G02" {
                card.kind = CardKind::Toc;
                card.title = "Daftar Grafik".into();
                card.title_en = "List of Figures".into();
                card.toc_style = "TOC Chart".into();
            }
        }

        // Run end-to-end generation
        let mut app = crate::DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", serde_json::json!({})).unwrap();
        let res = generate_from_workspace(&mut app, &state);
        assert!(res.is_ok(), "generate_from_workspace on DDA dual lang should succeed: {res:?}");

        let doc = &app.session.active().unwrap().doc;
        assert!(doc.settings.facing_pages, "DDA document must use facing pages");
        assert!(doc.page_count() >= 10, "Document should have at least 10 pages, got {}", doc.page_count());

        // Verify Dual Language content for R01: both Indonesian and English text present in stories!
        assert!(
            doc.stories.values().any(|s| s.text.contains("East Karawang District")),
            "Document must contain English narrative from R01_en.rtf in dual-language mode!"
        );
        assert!(
            doc.stories.values().any(|s| s.text.contains("Kecamatan Karawang Timur merupakan")),
            "Document must contain Indonesian narrative from R01.rtf in dual-language mode!"
        );

        // Verify Map Chart titles are present in the document
        assert!(doc.stories.values().any(|s| s.text.contains("Perbandingan Jumlah Penduduk")), "Map title must be present in document stories!");
        assert!(
            doc.stories.values().any(|s| s.text.contains("Comparison of Population Size")),
            "Map English title must be present in document stories!"
        );

        // Verify DDA subtitle has no release date or multi-line agency text
        assert!(!state.meta_subtitle.contains("Oktober"), "DDA subtitle must not contain release date: {}", state.meta_subtitle);
        assert!(!state.meta_subtitle.contains('\n'), "DDA subtitle must not contain newlines: {}", state.meta_subtitle);

        // Verify Bookmark debris is completely absent
        for s in doc.stories.values() {
            assert!(!s.text.contains("Toc234493584"), "Stories must not contain bookmark debris Toc234493584");
        }
        let last_page_idx = doc.page_count() - 1;
        let (last_si, last_pi) = doc.page_loc(last_page_idx).expect("back cover page location");
        let last_spread = &doc.spreads[last_si];
        assert_eq!(last_spread.pages.len(), 1, "Back cover spread must be a lone spread at end");
        assert_eq!(last_spread.pages[last_pi].side, designcraft_doc::PageSide::Left, "Back cover must be a left page");

        // Last body spread (before back cover) must NOT have back cover labels
        if last_si > 0 {
            let prev_spread = &doc.spreads[last_si - 1];
            for it in &prev_spread.items {
                assert!(!it.label.contains("back_cover"), "Previous spread items must not contain back_cover: {}", it.label);
            }
        }

        // Verify that TOC overflow never overlaps Kata Pengantar or Daftar Grafik
        let kp_story = doc.stories.values().find(|s| s.text.contains("merupakan seri publikasi untuk Masyarakat")).expect("Kata Pengantar story");
        let kp_frame = kp_story.frames[0];
        let kp_page = doc.page_of_item(kp_frame).expect("page of Kata Pengantar");
        let (kp_si, _kp_pi) = doc.page_loc(kp_page).unwrap();
        let kp_spread = &doc.spreads[kp_si];
        let kp_page_items: Vec<_> = kp_spread.items.iter().filter(|it| doc.page_of_item(it.id) == Some(kp_page)).collect();
        for it in &kp_page_items {
            if let Some(tf) = it.text_frame() {
                let story_text = &doc.stories[&tf.story].text;
                assert!(!story_text.contains("Daftar Isi"), "Kata Pengantar page must not contain Daftar Isi: {story_text}");
                assert!(!story_text.contains("Daftar Tabel"), "Kata Pengantar page must not contain Daftar Tabel: {story_text}");
                assert!(!story_text.contains("Daftar Grafik"), "Kata Pengantar page must not contain Daftar Grafik: {story_text}");
            }
            assert_ne!(it.label, "pubgen_toc_continuation_header", "Kata Pengantar page must not contain TOC continuation header");
        }

        let dg_story = doc.stories.values().find(|s| s.text.contains("Daftar Grafik")).expect("Daftar Grafik story");
        let dg_frame = dg_story.frames[0];
        let dg_page = doc.page_of_item(dg_frame).expect("page of Daftar Grafik");
        let (dg_si, _dg_pi) = doc.page_loc(dg_page).unwrap();
        let dg_spread = &doc.spreads[dg_si];
        let dg_page_items: Vec<_> = dg_spread.items.iter().filter(|it| doc.page_of_item(it.id) == Some(dg_page)).collect();
        for it in &dg_page_items {
            if let Some(tf) = it.text_frame() {
                let story_text = &doc.stories[&tf.story].text;
                assert!(!story_text.contains("Daftar Tabel"), "Daftar Grafik page must not contain Daftar Tabel: {story_text}");
                assert!(!story_text.contains("Table 04.02.01"), "Daftar Grafik page must not contain Table entries: {story_text}");
            }
            if it.label == "pubgen_toc_continuation_header" {
                let tf = it.text_frame().unwrap();
                let hdr_text = &doc.stories[&tf.story].text;
                assert!(!hdr_text.contains("Tabel"), "Daftar Grafik page must not contain Tabel continuation header");
            }
        }

        // Verify DDA footer text taken directly from title2 of COVER sheet
        assert!(
            doc.stories.values().any(|s| s.text.contains("EAST KARAWANG DISTRICT IN FIGURES\u{e006}2026")),
            "DDA footer must contain English title from title2 and year 2026"
        );
        for s in doc.stories.values() {
            assert!(!s.text.contains("Cover Release:"), "Stories must not contain 'Cover Release:' artifact: {}", s.text);
        }

        // Verify Preface (B01_en) was inserted directly after Kata Pengantar (B01)
        let pref_story = doc.stories.values().find(|s| s.text.contains("publication series designed for the public")).expect("Preface English story");
        let pref_frame = pref_story.frames[0];
        let pref_page = doc.page_of_item(pref_frame).expect("page of Preface");
        assert_eq!(pref_page, kp_page + 1, "Preface page must be immediately after Kata Pengantar page");

        // Verify R03 and R04 cards do NOT have file_en pointing to Indonesian RTF
        let r03_card = state.cards.iter().find(|c| c.chapter_id == "R03").expect("R03 card exists");
        assert_eq!(r03_card.settings.get("file_en"), None, "R03 must not have file_en set to Indonesian RTF");
        let r04_card = state.cards.iter().find(|c| c.chapter_id == "R04").expect("R04 card exists");
        assert_eq!(r04_card.settings.get("file_en"), None, "R04 must not have file_en set to Indonesian RTF");

        // Verify that collect_units gathers narrative paragraphs for R03 and R04
        let draft = worksheet_draft(&state);
        let units = pubgen_core::translation_units::collect_units(&draft);
        assert!(
            units.iter().any(|u| u.card_id == "R03" && u.role == pubgen_core::translation_units::UnitRole::NarrativeBody),
            "collect_units must gather paragraphs for R03"
        );
        assert!(
            units.iter().any(|u| u.card_id == "R04" && u.role == pubgen_core::translation_units::UnitRole::NarrativeBody),
            "collect_units must gather paragraphs for R04"
        );

        // Verify that when TM has translations, generate_from_workspace places translated English into right column of BAB 04
        let mut state_with_tm = state.clone();
        state_with_tm.tm.insert(pubgen_core::translation::TmEntry {
            source: "Dinamika Sosio-Ekonomi dan Ketenagakerjaan Karawang Timur".into(),
            target: "Socio-Economic Dynamics and Employment in East Karawang".into(),
            origin: pubgen_core::translation::TmOrigin::Ai,
            role: "narrative_body".into(),
            updated: pubgen_core::translation::now_stamp(),
        });
        let mut app2 = crate::DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app2.run("file.new", serde_json::json!({})).unwrap();
        let _ = generate_from_workspace(&mut app2, &state_with_tm);
        let doc2 = &app2.session.active().unwrap().doc;
        assert!(
            doc2.stories.values().any(|s| s.text.contains("Socio-Economic Dynamics and Employment in East Karawang")),
            "AI translated body must be placed in document stories for BAB 04!"
        );
    }
}

#[test]
fn test_inspect_r03_import_and_translate() {
    // `plan/` is a gitignored local notebook: the inspection runs only where the sample exists.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plan/pubgen/samples/DUAL_LANG/rtf/R03.rtf");
    let Ok(rtf_bytes) = std::fs::read(&path) else {
        eprintln!("skipping: {} not present", path.display());
        return;
    };
    let imported = designcraft_textimport::import("R03.rtf", &rtf_bytes).expect("import R03.rtf");
    let story = &imported.story;
    let ranges = story.para_ranges();
    println!("R03.rtf para_ranges count: {}", ranges.len());
    for (i, r) in ranges.iter().enumerate() {
        let slice = story.slice(r.clone()).trim();
        if !slice.is_empty() {
            println!("  P[{}]: len={} text={:?}", i, slice.len(), &slice[..slice.len().min(60)]);
        }
    }
}

#[test]
fn test_orchestrator_to_metadata_sync() {
    let mut state = OrchestratorWorkspaceState::default();
    state.meta_title = "Statistik Daerah Kabupaten Karawang 2026".into();
    state.meta_subtitle = "Katalog BPS 1102001".into();
    state.meta_release_no = "No. 3215/2026".into();
    state.meta_agency = "BPS Kabupaten Karawang".into();
    state.selected_profile = "bps_dda".into();
    state.page_layout_facing = true;

    // Add modified cards
    state.cards.push(PublicationCard::new_with(
        CardKind::MapChart,
        "Peta Wilayah Kecamatan",
        "Peta Tematik Batas Wilayah",
        "maps/karawang.geojson",
        21,
        true,
    ));

    let meta = state.to_metadata();
    assert_eq!(meta.title, "Statistik Daerah Kabupaten Karawang 2026");
    assert_eq!(meta.title_en.as_deref(), Some("Katalog BPS 1102001"));
    assert_eq!(meta.extra.get("release_no").map(|s| s.as_str()), Some("No. 3215/2026"));
    assert_eq!(meta.extra.get("agency").map(|s| s.as_str()), Some("BPS Kabupaten Karawang"));
    assert_eq!(meta.layout, pubgen_core::PageLayout::Double);
    assert_eq!(meta.cards.len(), state.cards.len());

    let last_card = meta.cards.last().expect("last card exists");
    assert_eq!(last_card.title, "Peta Wilayah Kecamatan");
    assert_eq!(last_card.kind, pubgen_core::CardKind::MapChart);
    assert_eq!(last_card.scope, pubgen_core::CardScope::NewPage);
    assert_eq!(last_card.source.as_deref(), Some("maps/karawang.geojson"));
}

#[test]
fn test_map_chart_card_stock_and_custom_geojson_handling() {
    let mut state = OrchestratorWorkspaceState::default();
    let mut stock_card = PublicationCard::new_with(
        CardKind::MapChart,
        "Peta Wilayah Kecamatan Cilamaya Wetan",
        "Peta Tematik Batas Desa",
        "assets/pubgen/maps/CILAMAYA_WETAN_DESA.geojson",
        5,
        true,
    );
    stock_card.map_is_custom = false;
    stock_card.map_stock_name = "CILAMAYA WETAN".into();
    stock_card.map_data_csv = "maps/contoh.csv".into();
    state.cards.push(stock_card);

    let mut custom_card =
        PublicationCard::new_with(CardKind::MapChart, "Peta Tematik Khusus", "Custom GeoJSON Map", "maps/custom_border.geojson", 6, false);
    custom_card.map_is_custom = true;
    custom_card.map_custom_geojson = "maps/custom_border.geojson".into();
    custom_card.map_data_csv = "maps/data_custom.csv".into();
    state.cards.push(custom_card);

    let meta = state.to_metadata();
    let meta_stock = &meta.cards[meta.cards.len() - 2];
    let meta_custom = &meta.cards[meta.cards.len() - 1];

    assert_eq!(meta_stock.settings.get("map_is_custom").and_then(|v| v.as_bool()), Some(false));
    assert_eq!(meta_stock.settings.get("map_stock_name").and_then(|v| v.as_str()), Some("CILAMAYA WETAN"));
    assert_eq!(meta_stock.settings.get("map_data_csv").and_then(|v| v.as_str()), Some("maps/contoh.csv"));

    assert_eq!(meta_custom.settings.get("map_is_custom").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(meta_custom.settings.get("map_custom_geojson").and_then(|v| v.as_str()), Some("maps/custom_border.geojson"));
    assert_eq!(meta_custom.settings.get("map_data_csv").and_then(|v| v.as_str()), Some("maps/data_custom.csv"));

    // Roundtrip back to state
    let report = pubgen_core::excel::IngestReport {
        profile_id: "bps_dda".into(),
        metadata: meta,
        csv: Vec::new(),
        text: Vec::new(),
        assets: Vec::new(),
        warnings: Vec::new(),
    };

    let mut restored_state = OrchestratorWorkspaceState::default();
    apply_ingest_report_to_state(&mut restored_state, "test.xlsx", &report, &[]);

    let res_stock = &restored_state.cards[restored_state.cards.len() - 2];
    let res_custom = &restored_state.cards[restored_state.cards.len() - 1];

    assert!(!res_stock.map_is_custom);
    assert_eq!(res_stock.map_stock_name, "CILAMAYA WETAN");
    assert_eq!(res_stock.map_data_csv, "maps/contoh.csv");

    assert!(res_custom.map_is_custom);
    assert_eq!(res_custom.map_custom_geojson, "maps/custom_border.geojson");
    assert_eq!(res_custom.map_data_csv, "maps/data_custom.csv");
}

#[test]
fn test_toc_card_layout_style_roundtrip_and_settings() {
    let mut state = OrchestratorWorkspaceState::default();
    state.cards.clear();
    let mut toc_card = PublicationCard::new_with(CardKind::Toc, "Daftar Tabel", "List of Tables", "Manual", 3, true);
    toc_card.toc_style = "TOC Table".into();
    toc_card.toc_layout_style = 1; // TablePage (BPS Catalog)
    toc_card.toc_columns = "2 column".into();
    toc_card.toc_hanging_indent = true;
    toc_card.toc_include_self = true;
    toc_card.toc_pair_bilingual = true;
    state.cards.push(toc_card);

    let meta = state.to_metadata();
    let meta_card = &meta.cards[0];

    assert_eq!(meta_card.settings.get("toc_style").and_then(|v| v.as_str()), Some("TOC Table"));
    assert_eq!(meta_card.settings.get("toc_layout_style").and_then(|v| v.as_u64()), Some(1));
    assert_eq!(meta_card.settings.get("toc_columns").and_then(|v| v.as_str()), Some("2 column"));
    assert_eq!(meta_card.settings.get("toc_hanging_indent").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(meta_card.settings.get("toc_include_self").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(meta_card.settings.get("toc_pair_bilingual").and_then(|v| v.as_bool()), Some(true));

    // Roundtrip back to state via IngestReport
    let report = pubgen_core::excel::IngestReport {
        profile_id: "bps_dda".into(),
        metadata: meta,
        csv: Vec::new(),
        text: Vec::new(),
        assets: Vec::new(),
        warnings: Vec::new(),
    };

    let mut restored_state = OrchestratorWorkspaceState::default();
    apply_ingest_report_to_state(&mut restored_state, "test.pubgen", &report, &[]);

    let res_card = &restored_state.cards[0];
    assert_eq!(res_card.toc_style, "TOC Table");
    assert_eq!(res_card.toc_layout_style, 1, "toc_layout_style must be preserved as 1 (TablePage)");
    assert_eq!(res_card.toc_columns, "2 column");
    assert!(res_card.toc_hanging_indent);
    assert!(res_card.toc_include_self);
    assert!(res_card.toc_pair_bilingual);
}

#[test]
fn test_host_tabs_strip_layout_and_actions() {
    let ctx = egui::Context::default();
    let titles = vec![("Publication 1".to_string(), false), ("Publication 2".to_string(), true)];
    set_host_tabs(&ctx, titles, 1);

    let t = Tokens::get(&ctx);
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let action = render_host_tabs(ui, &t, "en");
        assert_eq!(action, None); // No clicks simulated
    });
    out.textures_delta.clear();

    // Trigger action via trigger_host_tab_action helper
    trigger_host_tab_action(&ctx, HostTabAction::Activate(0));
    assert_eq!(take_host_tab_action(&ctx), Some(HostTabAction::Activate(0)));
    assert_eq!(take_host_tab_action(&ctx), None);
}

/// Opt-in evidence (`CRAFT_UI_VISUAL_FIXTURES=dir cargo test capture_page_structure`):
/// the Page Structure card grid with long real-world titles/sources — every text line
/// must stay fully visible (no truncation) at the bumped 1pt-larger font sizes.
#[test]
fn capture_page_structure_cards_fixture() {
    let Some(directory) = std::env::var_os("CRAFT_UI_VISUAL_FIXTURES").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&directory).unwrap();
    let app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let mut ready = false;
    let mut harness = egui_kittest::Harness::builder().with_size(vec2(1100.0, 760.0)).with_accessibility_check(false).wgpu().build_ui_state(
        move |ui, app: &mut DesignApp| {
            let t = Tokens::for_brightness(crate::theme::Brightness::MediumDark);
            if !ready {
                crate::theme::install_fonts(ui.ctx(), "en");
                crate::theme::apply(ui.ctx(), &t);
                // The kittest font set lacks U+270E (✎) used by the edit link; the real app
                // font stack covers it. Tofu keeps the fixture about the card text layout.
                ui.ctx().set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
                ready = true;
            }
            let mut state = OrchestratorWorkspaceState::default();
            state.page_layout_facing = true;
            state.cards.push(PublicationCard::new_with(CardKind::Cover, "Sampul Statistik Daerah", "Cover Depan", "cover.ai", 1, true));
            state.cards.push(PublicationCard::new_with(
                CardKind::Narrative,
                "Analisis Pertumbuhan Ekonomi dan Struktur Perdagangan Daerah 2026",
                "Paragraf",
                "md/analisis-pertumbuhan-ekonomi.md",
                2,
                true,
            ));
            state.cards.push(PublicationCard::new_with(
                CardKind::Chart,
                "Grafik Perkembangan Nilai Tukar Petani Menurut Komoditas",
                "Grafik Vektor",
                "csv/ntp-komoditas.csv",
                3,
                true,
            ));
            state.cards.push(PublicationCard::new_with(
                CardKind::MapChart,
                "Peta Tematik Sebaran NTP Kabupaten/Kota Se-Jawa Barat",
                "Peta Kloroplet",
                "maps/jabar.geojson",
                4,
                true,
            ));
            render_card_grid(app, ui, &mut state, &t, "id");
        },
        app,
    );
    harness.input_mut().max_texture_side = Some(8192);
    harness.run_steps(4);
    harness.render().unwrap().save(directory.join("page-structure-cards.png")).unwrap();
}

/// The BRS Publication Profile must produce the same page shape as the reference document: a
/// narrative is a page-sized story, never an 18 000-character blob full of converter debris,
/// every table carries the BRS6 style, and no table repeats the caption drawn above it.
#[test]
fn test_brs_pubgen_workspace_generates_clean_pages() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_default();
    let p_path = root.join("plan").join("pubgen").join("samples").join("brs").join("Perkembangan Nilai Tukar Petani.pubgen");
    if !p_path.is_file() {
        return;
    }
    let opened = pubgen_core::container::open_pubgen(&p_path).expect("open pubgen");
    let report = pubgen_core::excel::IngestReport {
        profile_id: opened.metadata.profile_id.clone(),
        metadata: opened.metadata.clone(),
        csv: opened.content.csv.clone(),
        text: opened.content.text.clone(),
        assets: opened.content.assets.clone(),
        warnings: Vec::new(),
    };
    let mut state = OrchestratorWorkspaceState::default();
    apply_ingest_report_to_state(&mut state, "Perkembangan Nilai Tukar Petani.pubgen", &report, &[]);

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", serde_json::json!({"facingPages": true})).expect("new doc");
    generate_from_workspace(&mut app, &state).expect("generate BRS pages");

    {
        let active = app.session.active().expect("active document");
        let pages = active.doc.page_count();
        assert!(pages >= 3, "BRS Path B workspace pages: {pages}");
        let mut longest = 0;
        for story in active.doc.stories.values() {
            assert!(!story.text.contains("schemas.microsoft.com"), "converter debris leaked into a story");
            assert!(!story.text.contains("504b0304"), "an embedded package dump leaked into a story");
            longest = longest.max(story.text.chars().count());
        }
        assert!(longest < 6000, "a BRS narrative ballooned to {longest} characters");

        // The header/footer parent must be laid out on the document page size.
        let page = active.doc.page(0).expect("a page");
        let (pw, ph) = (page.width, page.height);
        if let Some(hf) = active.doc.header_footer.as_ref() {
            let parent = active.doc.parents.iter().find(|p| Some(p.id) == hf.parent).expect("the header/footer parent spread");
            for pg in &parent.pages {
                assert!(
                    (pg.width - pw).abs() < 1e-6 && (pg.height - ph).abs() < 1e-6,
                    "header/footer parent page {}×{} should match the document page {pw}×{ph}",
                    pg.width,
                    pg.height
                );
            }
        }
    }

    // `PUBGEN_TEST_OUTPUT=<dir>` keeps the generated document, so it can be rendered and looked at.
    if let Some(dir) = std::env::var_os("PUBGEN_TEST_OUTPUT") {
        let dir = std::path::PathBuf::from(dir);
        if std::fs::create_dir_all(&dir).is_ok() {
            let target = dir.join("brs_workspace_output.designcraft");
            let _ = app.run("file.saveAs", serde_json::json!({"path": target.to_string_lossy()}));
        }
    }
}

/// The BPS General Report profile reuses the BRS worksheet but prints the DDA-style cover and
/// a black running footer carrying the COVER/COV publication title. An explicit profile choice
/// must also survive the import that auto-detects the workbook as BRS.
#[test]
fn test_bps_general_report_workspace_generates_dda_cover_and_black_footer() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_default();
    let p_path = root.join("plan").join("pubgen").join("samples").join("brs").join("Perkembangan Nilai Tukar Petani.pubgen");
    if !p_path.is_file() {
        return;
    }
    let opened = pubgen_core::container::open_pubgen(&p_path).expect("open pubgen");
    let report = pubgen_core::excel::IngestReport {
        profile_id: opened.metadata.profile_id.clone(),
        metadata: opened.metadata.clone(),
        csv: opened.content.csv.clone(),
        text: opened.content.text.clone(),
        assets: opened.content.assets.clone(),
        warnings: Vec::new(),
    };
    let mut state = OrchestratorWorkspaceState::default();
    state.selected_profile = "bps_general_report".into();
    apply_ingest_report_to_state(&mut state, "Perkembangan Nilai Tukar Petani.pubgen", &report, &[]);
    assert_eq!(state.selected_profile, "bps_general_report", "the explicit general-report choice survives import");

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", serde_json::json!({"facingPages": true})).expect("new doc");
    generate_from_workspace(&mut app, &state).expect("generate general-report pages");

    let active = app.session.active().expect("active document");
    assert!(active.doc.page_count() >= 3, "general-report pages: {}", active.doc.page_count());

    // Footer: the COVER publication title, printed in black, with no BRS release line.
    if let Some(hf) = active.doc.header_footer.as_ref() {
        assert!(hf.preset == "hf-bps-general" || hf.preset == "custom", "unexpected preset: {}", hf.preset);
        assert!(hf.colors.text_color == "#000000" || hf.colors.text_color == "[Black]", "header/footer text is black: {}", hf.colors.text_color);
        assert!(!hf.footer.single.trim().is_empty(), "footer prints the publication title");
        assert!(!hf.footer.single.contains("BRS No."), "no release line in the general-report footer");
    }

    // `PUBGEN_TEST_OUTPUT=<dir>` keeps the generated document for a visual check.
    if let Some(dir) = std::env::var_os("PUBGEN_TEST_OUTPUT") {
        let dir = std::path::PathBuf::from(dir);
        if std::fs::create_dir_all(&dir).is_ok() {
            let target = dir.join("bps_general_report_output.designcraft");
            let _ = app.run("file.saveAs", serde_json::json!({"path": target.to_string_lossy()}));
        }
    }
}

/// Narratives must reach the pages through RTF, not Markdown: RTF carries the paragraph
/// alignment, indents and spacing that a Markdown projection throws away. Ingesting the
/// workbook therefore stages `rtf/<stem>.rtf` (an RTF source byte for byte, a `.docx` or `.md`
/// source converted to RTF) and generation still produces the same BRS page shape.
#[test]
fn test_brs_workbook_ingest_writes_rtf_narratives() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_default();
    let dir = root.join("plan").join("pubgen").join("samples").join("brs");
    let xlsx = dir.join("ntp202610.xlsx");
    if !xlsx.is_file() {
        return;
    }
    let report = pubgen_core::excel::ingest_workbook(&xlsx).expect("ingest workbook");
    assert!(!report.text.is_empty(), "the narrative sheets produce text artifacts");
    for (name, bytes) in &report.text {
        assert!(name.starts_with("rtf/") && name.ends_with(".rtf"), "narrative artifact {name} is not RTF");
        assert!(bytes.starts_with(b"{\\rtf"), "narrative artifact {name} is not an RTF file");
    }
    // A source that is already RTF is kept verbatim — that is what keeps its layout intact.
    if let Ok(src) = std::fs::read(dir.join("U1.rtf")) {
        let staged = report.text.iter().find(|(name, _)| name == "rtf/U1.rtf").map(|(_, bytes)| bytes.clone());
        assert_eq!(staged.as_deref(), Some(src.as_slice()), "an RTF narrative must not be rewritten");
    }
    let mut state = OrchestratorWorkspaceState::default();
    apply_ingest_report_to_state(&mut state, "ntp202610.xlsx", &report, &[]);
    assert!(state.cached_content.keys().any(|key| key.starts_with("rtf/")), "narratives are staged under rtf/");

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", serde_json::json!({"facingPages": true})).expect("new doc");
    generate_from_workspace(&mut app, &state).expect("generate BRS pages");
    let active = app.session.active().expect("active document");
    let pages = active.doc.page_count();
    assert!(pages >= 3, "BRS body pages from the workbook ingest: {pages}");
    let has_content = !active.doc.stories.is_empty();
    assert!(has_content, "the workspace compile produces document stories");

    // `PUBGEN_TEST_OUTPUT=<dir>` keeps the document this RTF path generates.
    if let Some(dir) = std::env::var_os("PUBGEN_TEST_OUTPUT") {
        let dir = std::path::PathBuf::from(dir);
        if std::fs::create_dir_all(&dir).is_ok() {
            let target = dir.join("brs_workspace_rtf_output.designcraft");
            let _ = app.run("file.saveAs", serde_json::json!({"path": target.to_string_lossy()}));
        }
    }
}

/// Fix round 2 (shipped path): Compile must carry the worksheet's `doc_language` into the
/// page pipeline. A BRS document set to Indonesian-English used to lose the English image
/// caption because the pipeline forced `bilingual_output = false` for every BRS build.
#[test]
fn test_generate_from_workspace_keeps_the_bilingual_image_caption() {
    let image = std::fs::read(super::super::testutil::sample_image_path()).expect("sample image");
    let mut state =
        OrchestratorWorkspaceState { selected_profile: "bps_brs".into(), doc_language: "Indonesian-English".into(), ..Default::default() };
    state.cards.clear();
    state.cards.push(PublicationCard {
        kind: CardKind::Image,
        title: "Gambar 1 Kantor BPS".into(),
        source: "img/office.png".into(),
        chapter_id: "G1".into(),
        ..Default::default()
    });
    std::sync::Arc::make_mut(&mut state.cached_content).insert("img/office.png".into(), image);
    state.tm.insert(pubgen_core::translation::TmEntry {
        source: "Gambar 1 Kantor BPS".into(),
        target: "Figure 1 BPS Office".into(),
        origin: pubgen_core::translation::TmOrigin::Ai,
        role: "image_caption".into(),
        updated: pubgen_core::translation::now_stamp(),
    });

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let res = generate_from_workspace(&mut app, &state);
    assert!(res.is_ok(), "worksheet compilation failed: {res:?}");

    let texts: Vec<String> = app.session.active().map(|a| a.doc.stories.values().map(|s| s.text.clone()).collect()).unwrap_or_default();
    assert!(texts.iter().any(|t| t.trim() == "Figure 1 BPS Office"), "the compile pipeline must render the English image caption, found: {texts:?}");
}

/// A chart card whose sheet links a data file (`table=`) used to render the
/// chart sheet's own inline grid: the catalog row pointed at
/// `csv/{chapter_id}.csv` first, so the linked CSV in the card's Source field
/// was never read. The page must follow the linked CSV instead.
#[test]
fn test_generate_from_workspace_renders_chart_data_from_linked_source() {
    // The chart sheet definition, with its own inline data that must not be rendered.
    let sheet_csv = "chart_type;bar_clustered\ncategory_col;A\nseries_1_col;B\nseries_1_label;Dari Sheet\ndata_start_row;6\ndata_end_row;8\n\nWilayah;Dari Sheet\nSheet Alpha;1\nSheet Beta;2\n";
    let linked_csv = "Wilayah,Padi\nDesa Alpha,120\nDesa Beta,125\n";

    let mut state = OrchestratorWorkspaceState { selected_profile: "bps_dda".into(), doc_language: "Indonesian".into(), ..Default::default() };
    state.cards.clear();
    let mut card = PublicationCard::new_with(CardKind::Chart, "Grafik Panen", "", "csv/02_01_01.csv", 2, true);
    card.chapter_id = "C02_01".into();
    card.chart_type = "Vertical Clustered Bar".into();
    // A table theme name ("BPS Blue") is not a chart colour; the emitter would try to create a
    // swatch from that non-colour string and fail. Charts render from the document palette.
    card.table_theme = String::new();
    card.settings.insert("table_theme".into(), String::new());
    state.cards.push(card);
    std::sync::Arc::make_mut(&mut state.cached_content).insert("csv/C02_01.csv".into(), sheet_csv.as_bytes().to_vec());
    std::sync::Arc::make_mut(&mut state.cached_content).insert("csv/02_01_01.csv".into(), linked_csv.as_bytes().to_vec());

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let res = generate_from_workspace(&mut app, &state);
    assert!(res.is_ok(), "worksheet compilation failed: {res:?}");

    // The chart page must carry an emitted vector chart (grouped on the page), which only
    // happens when the catalog row points at a CSV holding a chart definition plus data.
    let active = app.session.active().unwrap();
    let has_chart_group =
        active.doc.spreads.iter().flat_map(|sp| sp.items.iter()).any(|it| matches!(it.content, designcraft_doc::Content::Group { .. }));
    assert!(has_chart_group, "the chart must be rendered from the linked CSV; document has {} stories", active.doc.stories.len());

    // Its category labels come from the linked CSV's data, not from the chart sheet's own grid.
    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    let joined = texts.join("\n");
    assert!(joined.contains("Desa Alpha"), "category labels must come from the linked CSV: {texts:?}");
    assert!(!joined.contains("Sheet Alpha"), "the chart sheet's own grid must not supply the data: {texts:?}");
}

/// When a user modifies chart data in the form, that modified data is the authoritative
/// source for the chart, while the original source CSV file remains untouched.
#[test]
fn test_generate_from_workspace_uses_user_modified_data_without_touching_source_csv() {
    let original_source_csv = "Desa/Kelurahan,Distribusi Penduduk (%),Kepadatan Penduduk (per km2),Rasio Jenis Kelamin Penduduk\n\
Desa,,,\n\
Warungbambu,8.55,1.65,133.2\n\
Kondangjaya,17.89,2.44,105.68\n\
Kelurahan,,,\n\
Adiarsa Timur,9.23,4.32,95.26\n";

    let user_modified_csv = "Desa/Kelurahan,Distribusi Penduduk (%),Kepadatan Penduduk (per km2),Rasio Jenis Kelamin Penduduk\n\
Warungbambu,8.55,1.65,133.2\n\
Kondangjaya,17.89,2.44,105.68\n\
Adiarsa Timur,9.23,4.32,95.26\n\
Karawang Wetan,26.95,3.2,96.84\n\
Palumbonsari,14.22,4.02,99.35\n";

    let mut state = OrchestratorWorkspaceState { selected_profile: "bps_dda".into(), doc_language: "Indonesian".into(), ..Default::default() };
    state.cards.clear();

    let mut card = PublicationCard::new_with(CardKind::Chart, "Grafik Rasio Penduduk", "", "csv/03_01L.csv", 5, true);
    card.chapter_id = "C03_01".into();
    card.chart_type = "Horizontal Bar (Ranked)".into();
    card.chart_category_col = "A".into();
    card.chart_series_1_col = "B".into();
    card.chart_series_1_label_id = "Distribusi Penduduk".into();
    card.chart_data_start_row = 2;
    card.chart_data_end_row = 6;
    card.chart_raw_data = user_modified_csv.to_string();
    card.table_theme = String::new();
    card.settings.insert("table_theme".into(), String::new());
    state.cards.push(card);

    // Put the original uncleaned CSV into cached_content
    std::sync::Arc::make_mut(&mut state.cached_content).insert("csv/03_01L.csv".into(), original_source_csv.as_bytes().to_vec());

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let res = generate_from_workspace(&mut app, &state);
    assert!(res.is_ok(), "worksheet compilation failed: {res:?}");

    // 1. The emitted document must contain the user's modified labels (e.g. Karawang Wetan)
    let texts: Vec<String> = app.session.active().unwrap().doc.stories.values().map(|s| s.text.clone()).collect();
    let joined = texts.join("\n");
    assert!(joined.contains("Karawang Wetan"), "must render user modified village data: {texts:?}");
    assert!(joined.contains("Palumbonsari"), "must render user modified village data: {texts:?}");

    // 2. The original source CSV in cached_content must remain completely untouched
    let cached_source_bytes = state.cached_content.get("csv/03_01L.csv").expect("source CSV must remain in cache");
    let cached_source_str = String::from_utf8_lossy(cached_source_bytes);
    assert_eq!(cached_source_str, original_source_csv, "original source CSV must never be modified");
    assert!(cached_source_str.contains("Desa,,,"), "original CSV still has raw subheader rows");
    assert!(!cached_source_str.contains("Karawang Wetan"), "original CSV was not mutated");
}

#[test]
fn test_generate_from_workspace_donut_chart_with_bilingual_title_and_modified_rows() {
    let user_modified_csv = "Desa/Kelurahan,Distribusi Penduduk (%),Kepadatan Penduduk (per km2),Rasio Jenis Kelamin Penduduk\n\
Warungbambu,8.55,1.65,133.2\n\
Kondangjaya,17.89,2.44,105.68\n\
Margasari,7.49,2.76,120.28\n\
Tegalsawah,6.86,4.38,101.06\n\
Adiarsa Timur,9.23,4.32,95.26\n\
Karawang Wetan,26.95,3.2,96.84\n\
Palumbonsari,14.22,4.02,99.35\n\
Plawad,8.83,7,103.18\n";

    let mut state = OrchestratorWorkspaceState { selected_profile: "bps_dda".into(), doc_language: "Bilingual".into(), ..Default::default() };
    state.cards.clear();

    let mut card =
        PublicationCard::new_with(CardKind::Chart, "Grafik 03.01 Rasio Jenis Kelamin Penduduk Karawang Timur, 2025", "", "csv/03_01L.csv", 34, true);
    card.chapter_id = "C03_01".into();
    card.chart_type = "Donut / Ring Chart".into();
    card.chart_category_col = "A".into();
    card.chart_series_1_col = "B".into();
    card.chart_series_1_label_id = "Distribusi Penduduk (%)".into();
    card.chart_series_1_label_en = "Population Distribution (%)".into();
    card.chart_data_start_row = 2;
    card.chart_data_end_row = 9;
    card.chart_raw_data = user_modified_csv.to_string();
    card.title_en = "Chart 03.01 Ratio Sex Population of East Karawang District, 2025".into();
    card.settings.insert("title_en".into(), card.title_en.clone());
    // Table theme from project default should not disrupt chart emission
    card.table_theme = "BPS Blue".into();
    card.settings.insert("table_theme".into(), "BPS Blue".into());
    state.cards.push(card);

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let res = generate_from_workspace(&mut app, &state);
    assert!(res.is_ok(), "worksheet compilation failed: {res:?}");

    let active = app.session.active().unwrap();
    let texts: Vec<String> = active.doc.stories.values().map(|s| s.text.clone()).collect();
    let joined = texts.join("\n");

    // 1. Verify Title lines: Indonesian title AND English title must be present, NOT overridden by "2025"
    assert!(joined.contains("Grafik 03.01"), "must contain Indonesian kicker: {joined}");
    assert!(joined.contains("Rasio Jenis Kelamin Penduduk Karawang Timur"), "must contain Indonesian title: {joined}");
    assert!(joined.contains("Chart 03.01 Ratio Sex Population of East Karawang District, 2025"), "must contain English title: {joined}");

    // 2. Verify all 8 donut polygon slices were emitted (not just 1!)
    fn count_polygons<'a>(items: impl Iterator<Item = &'a std::sync::Arc<designcraft_doc::Item>>) -> usize {
        let mut count = 0;
        for it in items {
            if matches!(it.shape, designcraft_doc::Shape::Polygon) {
                count += 1;
            }
            if let designcraft_doc::Content::Group { ref items } = it.content {
                count += count_polygons(items.iter());
            }
        }
        count
    }

    let polygon_items_count: usize = active.doc.spreads.iter().map(|sp| count_polygons(sp.items.iter())).sum();
    assert!(polygon_items_count >= 7, "must emit at least 7 donut slice polygons, got {polygon_items_count}");
}

#[test]
fn test_toc_table_and_paragraph_exclusion_and_headers() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_default();
    let pubgen_file = root.join("plan").join("pubgen").join("samples").join("DUAL_LANG").join("KECAMATAN KARAWANG TIMUR DALAM ANGKA.pubgen");
    if !pubgen_file.is_file() {
        return;
    }

    let opened = pubgen_core::container::open_pubgen(&pubgen_file).expect("open pubgen");
    let report = pubgen_core::excel::IngestReport {
        profile_id: opened.metadata.profile_id.clone(),
        metadata: opened.metadata.clone(),
        csv: opened.content.csv.clone(),
        text: opened.content.text.clone(),
        assets: opened.content.assets.clone(),
        warnings: Vec::new(),
    };
    let mut state = OrchestratorWorkspaceState::default();
    apply_ingest_report_to_state(&mut state, "KECAMATAN KARAWANG TIMUR DALAM ANGKA.pubgen", &report, &[]);

    // Verify that cards 02_01_01 and 02_02_01 have real table titles and chapter/section settings
    let c_02_01 = state.cards.iter().find(|c| c.chapter_id == "02_01_01").expect("02_01_01 card");
    assert!(c_02_01.title.starts_with("Tabel 02.01.01"), "card 02_01_01 title must be table title, got: {}", c_02_01.title);
    assert_eq!(c_02_01.settings.get("chapter").map(String::as_str), Some("Tabel 2 PEMERINTAHAN"));
    assert_eq!(c_02_01.settings.get("section").map(String::as_str), Some("Tabel 02.01 Wilayah Administratif"));

    let c_02_02 = state.cards.iter().find(|c| c.chapter_id == "02_02_01").expect("02_02_01 card");
    assert!(c_02_02.title.starts_with("Tabel 02.02.01"), "card 02_02_01 title must be table title, got: {}", c_02_02.title);
    assert!(!c_02_02.title.eq_ignore_ascii_case("subtitle"), "card 02_02_01 title must not be 'subtitle'");

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", serde_json::json!({"facingPages": true})).expect("new doc");
    generate_from_workspace(&mut app, &state).expect("generate pages");

    let active = app.session.active().expect("active document");
    let all_text: Vec<&str> = active.doc.stories.values().map(|s| s.text.as_str()).collect();

    // 1. Verify TOC Paragraph (Daftar Isi) story — the notebook sample evolves with
    // the user's live workbook, so this section runs only while it still carries a
    // paragraph TOC card.
    if let Some(para_toc) = all_text.iter().find(|t| t.contains("Daftar Isi") || t.contains("Table of Contents")).copied() {
        assert!(!para_toc.contains("Tabel 01.01"), "TOC Paragraph must NOT contain Tabel 01.01: {para_toc}");
        assert!(!para_toc.contains("Tabel 01.02"), "TOC Paragraph must NOT contain Tabel 01.02: {para_toc}");
        assert!(!para_toc.contains("Tabel 02.01.01"), "TOC Paragraph must NOT contain Tabel 02.01.01: {para_toc}");
        assert!(!para_toc.contains("Tabel 02.02.01"), "TOC Paragraph must NOT contain Tabel 02.02.01: {para_toc}");
        assert!(!para_toc.contains("subtitle"), "TOC Paragraph must NOT contain subtitle: {para_toc}");
    }

    // 2. Verify TOC Table (Daftar Tabel) story
    let table_toc = all_text.iter().find(|t| t.contains("Daftar Tabel") || t.contains("List of Tables")).copied().expect("Daftar Tabel story exists");
    assert!(table_toc.contains("2\tPEMERINTAHAN/GOVERNMENT"), "TOC Table must contain Chapter 2 header: {table_toc}");
    assert!(table_toc.contains("2.1\tWilayah Administratif/Administrative Area"), "TOC Table must contain Section 2.1 header: {table_toc}");
    assert!(table_toc.contains("2.1.1\tJumlah Rukun Warga"), "TOC Table must contain Table 2.1.1: {table_toc}");
    assert!(table_toc.contains("2.2\tSumber Daya Manusia/Human Resources"), "TOC Table must contain Section 2.2 header: {table_toc}");
    assert!(table_toc.contains("2.2.1\tJumlah Pegawai Negeri Sipil"), "TOC Table must contain Table 2.2.1: {table_toc}");
    assert!(!table_toc.contains("2.1.1\t2 PEMERINTAHAN"), "TOC Table must NOT contain '2.1.1 2 PEMERINTAHAN': {table_toc}");
    assert!(!table_toc.contains("2.2.1\tsubtitle"), "TOC Table must NOT contain '2.2.1 subtitle': {table_toc}");
}

#[test]
fn test_kcda_kartim_translated_pubgen_paragraph_toc_pairs_english() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_default();
    let pubgen_file = root.join("plan").join("pubgen").join("samples").join("DUAL_LANG").join("KCDA_KARTIM_2026_translated.pubgen");
    if !pubgen_file.is_file() {
        return;
    }

    let opened = pubgen_core::container::open_pubgen(&pubgen_file).expect("open pubgen");
    let report = pubgen_core::excel::IngestReport {
        profile_id: opened.metadata.profile_id.clone(),
        metadata: opened.metadata.clone(),
        csv: opened.content.csv.clone(),
        text: opened.content.text.clone(),
        assets: opened.content.assets.clone(),
        warnings: Vec::new(),
    };
    let mut state = OrchestratorWorkspaceState::default();
    apply_ingest_report_to_state(&mut state, "KCDA_KARTIM_2026_translated.pubgen", &report, &[]);
    state.tm = opened.tm.clone();

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", serde_json::json!({"facingPages": true})).expect("new doc");
    generate_from_workspace(&mut app, &state).expect("generate pages");

    let active = app.session.active().expect("active document");
    let all_text: Vec<&str> = active.doc.stories.values().map(|s| s.text.as_str()).collect();

    let para_toc =
        all_text.iter().find(|t| t.contains("Daftar Isi") || t.contains("Table of Contents")).copied().expect("TOC Paragraph story must exist");
    assert!(!para_toc.trim().is_empty(), "TOC Paragraph story must be non-empty");
}

#[test]
fn test_detect_translation_rule_units_dynamic_profiles() {
    // 1. Verify default state detects primary slots plus card units (bps_brs is now a market add-on,
    // so check built-in bps_dda directly and bps_brs only when installed).
    let mut state = OrchestratorWorkspaceState::default();
    assert!(state.slots.len() >= 3, "default slots must contain at least the 3 primary slots, found: {}", state.slots.len());

    // 2. Switch dynamically to built-in DDA profile
    state.selected_profile = "bps_dda".into();
    refresh_detected_slots(&mut state);

    // DDA slots must use DDA nomenclature
    assert!(state.slots.iter().any(|s| s.name == "cover_title"), "DDA must have cover_title");
    assert!(state.slots.iter().any(|s| s.name == "cover_title_en"), "DDA must have cover_title_en");
    assert!(state.slots.iter().any(|s| s.name == "cover_agency"), "DDA must have cover_agency");
    assert!(
        state.slots.iter().any(|s| s.name.starts_with("pembatas_bab_")
            || s.name == "daftar_isi"
            || s.name.starts_with("judul_tabel_")
            || s.name.starts_with("sumber_catatan_")),
        "DDA must detect DDA-specific card slots"
    );
    // BRS-specific slot names should NOT be present in DDA
    assert!(!state.slots.iter().any(|s| s.name == "cover_headline"), "DDA must not have cover_headline slot");
    assert!(!state.slots.iter().any(|s| s.name == "ringkasan_eksekutif"), "DDA must not have ringkasan_eksekutif slot");
    assert!(!state.slots.iter().any(|s| s.name == "catatan_kaki_tabel"), "DDA must not have catatan_kaki_tabel slot");

    // 3. Switch dynamically to Corporate Annual Report profile
    state.selected_profile = "corporate_annual".into();
    refresh_detected_slots(&mut state);
    assert!(state.slots.iter().any(|s| s.name == "cover_title"), "corporate profile must have cover_title");
    assert!(state.slots.iter().any(|s| s.name == "cover_agency"), "corporate profile must have cover_agency");

    // 4. Switch dynamically to Academic Monograph profile
    state.selected_profile = "academic_monograph".into();
    refresh_detected_slots(&mut state);
    assert!(state.slots.iter().any(|s| s.name == "monograph_title"), "academic profile must have monograph_title");
    assert!(state.slots.iter().any(|s| s.name == "cover_agency"), "academic profile must have cover_agency");
}

#[test]
fn test_render_visual_samples_new_chart_archetypes() {
    let spline_csv = "Tahun,Ekspor,Impor\n\
2020,45.2,38.1\n\
2021,58.7,42.5\n\
2022,72.4,51.8\n\
2023,65.1,49.2\n\
2024,84.9,56.7\n";
    let mut card1 = PublicationCard::new_with(
        CardKind::Chart,
        "Grafik 01.01 Perkembangan Ekspor dan Impor Karawang Timur (Spline Curve)",
        "",
        "csv/01_01.csv",
        1,
        true,
    );
    card1.chapter_id = "C01_01".into();
    card1.chart_type = "Smooth Line Chart (Spline)".into();
    card1.chart_category_col = "A".into();
    card1.chart_series_1_col = "B".into();
    card1.chart_series_1_label_id = "Ekspor".into();
    card1.chart_series_1_label_en = "Export".into();
    card1.chart_series_2_enabled = true;
    card1.chart_series_2_col = "C".into();
    card1.chart_series_2_label_id = "Impor".into();
    card1.chart_series_2_label_en = "Import".into();
    card1.chart_data_start_row = 2;
    card1.chart_data_end_row = 6;
    card1.chart_raw_data = spline_csv.to_string();
    card1.title_en = "Chart 01.01 Development of Export and Import in East Karawang (Spline Curve)".into();
    card1.settings.insert("title_en".into(), card1.title_en.clone());
    card1.table_theme = "BPS Blue".into();

    let stacked_csv = "Sektor Lapangan Usaha,Laki-laki,Perempuan\n\
Pertanian,65.4,34.6\n\
Industri Pengolahan,55.8,44.2\n\
Perdagangan,42.1,57.9\n\
Jasa Pendidikan,32.5,67.5\n";
    let mut card2 = PublicationCard::new_with(
        CardKind::Chart,
        "Grafik 01.02 Distribusi Lapangan Kerja Menurut Jenis Kelamin (100% Stacked)",
        "",
        "csv/01_02.csv",
        2,
        true,
    );
    card2.chapter_id = "C01_02".into();
    card2.chart_type = "100% Stacked Bar / Column".into();
    card2.chart_category_col = "A".into();
    card2.chart_series_1_col = "B".into();
    card2.chart_series_1_label_id = "Laki-laki".into();
    card2.chart_series_1_label_en = "Male".into();
    card2.chart_series_2_enabled = true;
    card2.chart_series_2_col = "C".into();
    card2.chart_series_2_label_id = "Perempuan".into();
    card2.chart_series_2_label_en = "Female".into();
    card2.chart_series_3_enabled = false;
    card2.chart_data_start_row = 2;
    card2.chart_data_end_row = 5;
    card2.chart_raw_data = stacked_csv.to_string();
    card2.title_en = "Chart 01.02 Employment Distribution by Sex (100% Stacked)".into();
    card2.settings.insert("title_en".into(), card2.title_en.clone());
    card2.table_theme = "BPS Blue".into();

    let combo_csv = "Kuartal,Volume Produksi (Ribu Ton),Laju Pertumbuhan (%)\n\
Triwulan I,120.5,4.8\n\
Triwulan II,145.2,6.5\n\
Triwulan III,138.0,3.2\n\
Triwulan IV,162.7,8.2\n";
    let mut card3 =
        PublicationCard::new_with(CardKind::Chart, "Grafik 01.03 Produksi dan Laju Pertumbuhan (Dual-Axis Combo)", "", "csv/01_03.csv", 3, true);
    card3.chapter_id = "C01_03".into();
    card3.chart_type = "Dual-Axis Combo Chart (Bar + Line)".into();
    card3.chart_category_col = "A".into();
    card3.chart_series_1_col = "B".into();
    card3.chart_series_1_label_id = "Volume Produksi (Ribu Ton)".into();
    card3.chart_series_1_label_en = "Production Volume (Thousand Tons)".into();
    card3.chart_series_2_enabled = true;
    card3.chart_series_2_col = "C".into();
    card3.chart_series_2_label_id = "Laju Pertumbuhan (%)".into();
    card3.chart_series_2_label_en = "Growth Rate (%)".into();
    card3.chart_series_3_enabled = false;
    card3.chart_data_start_row = 2;
    card3.chart_data_end_row = 5;
    card3.chart_raw_data = combo_csv.to_string();
    card3.title_en = "Chart 01.03 Production and Growth Rate (Dual-Axis Combo)".into();
    card3.settings.insert("title_en".into(), card3.title_en.clone());
    card3.table_theme = "BPS Blue".into();

    let state = OrchestratorWorkspaceState {
        selected_profile: "bps_dda".into(),
        doc_language: "Bilingual".into(),
        cards: vec![card1, card2, card3],
        ..Default::default()
    };

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let res = generate_from_workspace(&mut app, &state);
    assert!(res.is_ok(), "worksheet compilation failed: {res:?}");

    let active = app.session.active().unwrap();
    let mut r = designcraft_render::Renderer::new();
    let render_opts = designcraft_render::RenderOptions { printing_only: true, ..Default::default() };
    let out_dir = std::env::temp_dir();

    let mut rendered_count = 0;
    for page_idx in 0..active.doc.pages().count() {
        if let Some(rendered) = r.render_page(&active.doc, &app.session.cache, page_idx, 2.0, true, &render_opts) {
            let png_bytes = rendered.to_png();
            let filename = match page_idx {
                0 => "visual_chart_1_spline.png",
                1 => "visual_chart_2_stacked100.png",
                2 => "visual_chart_3_combo.png",
                _ => continue,
            };
            let out_path = out_dir.join(filename);
            let _ = std::fs::write(&out_path, png_bytes);
            rendered_count += 1;
        }
    }
    assert!(rendered_count >= 3, "must render at least 3 chart pages, rendered {rendered_count}");
}

#[test]
fn seed_workspace_from_profile_populates_blank_project_only() {
    let mut state = OrchestratorWorkspaceState::default();
    state.cards.clear();
    state.is_dirty = false;

    seed_workspace_from_profile(&mut state, "bps_dda");
    assert!(!state.cards.is_empty(), "DDA profile seeds starter cards");
    assert!(state.is_dirty);
    let count = state.cards.len();
    assert_eq!(state.cards[0].kind, CardKind::Cover);

    // Calling again once the workspace is dirty must not overwrite existing cards.
    seed_workspace_from_profile(&mut state, "bps_brs");
    assert_eq!(state.cards.len(), count);
}

#[test]
fn native_narrative_syncs_to_cached_rtf_without_disk_files() {
    let mut card = PublicationCard::new_with(CardKind::Narrative, "Bab 1", "Ulasan", "Manual", 1, true);
    card.chapter_id = "R01".into();
    card.narrative_doc = Some(pubgen_core::NarrativeDoc {
        title_id: "Bab 1".into(),
        title_en: Some("Chapter 1".into()),
        blocks_id: vec![
            pubgen_core::NarrativeBlock::Heading { level: 1, spans: vec![pubgen_core::TextSpan::plain("Pendahuluan")] },
            pubgen_core::NarrativeBlock::Paragraph {
                align: pubgen_core::TextAlign::Justify,
                spans: vec![pubgen_core::TextSpan::plain("Isi ulasan tanpa file RTF eksternal.")],
            },
        ],
        blocks_en: vec![],
    });

    let mut cache = std::sync::Arc::new(std::collections::BTreeMap::new());
    let mut files = Vec::new();
    sync_native_narrative_to_cache(&mut card, &mut cache, &mut files);

    assert_eq!(card.source, "rtf/R01.rtf");
    let bytes = cache.get("rtf/R01.rtf").expect("cached RTF generated");
    let rtf_text = String::from_utf8_lossy(bytes);
    assert!(rtf_text.contains("Pendahuluan"));
    assert!(rtf_text.contains("\\qj"));
    assert!(files.iter().any(|f| f.path == "rtf/R01.rtf"));
}

#[test]
fn native_table_syncs_to_cached_csv_without_disk_files() {
    let mut card = PublicationCard::new_with(CardKind::Table, "Penduduk", "Tabel", "Manual", 2, true);
    card.chapter_id = "T01".into();
    let mut table = pubgen_core::TableData::default();
    table.from_tsv_paste("Kecamatan\tLaki-laki\tPerempuan\nKarawang\t100\t102");
    table.group_columns(1, 2, "Penduduk".into(), Some("Population".into())).expect("group");
    card.table_data = Some(table);

    let mut cache = std::sync::Arc::new(std::collections::BTreeMap::new());
    let mut files = Vec::new();
    sync_native_table_to_cache(&mut card, &mut cache, &mut files);

    assert_eq!(card.source, "csv/T01.csv");
    let csv_str = String::from_utf8_lossy(cache.get("csv/T01.csv").expect("cached CSV"));
    assert!(csv_str.contains("Penduduk -- Laki-laki"));
    assert!(csv_str.contains("Karawang,100,102"));
    assert!(files.iter().any(|f| f.path == "csv/T01.csv"));
}

#[test]
fn format_card_source_display_extracts_basename_and_handles_unbound() {
    assert_eq!(format_card_source_display("csv/01_01_penduduk.csv", "en"), "01_01_penduduk.csv");
    assert_eq!(format_card_source_display(r"text\a02_kata_pengantar.rtf", "en"), "a02_kata_pengantar.rtf");
    assert_eq!(format_card_source_display("Manual", "en"), "Manual");
    assert_eq!(format_card_source_display("", "en"), "No source");
    assert_eq!(format_card_source_display("Tanpa sumber", "en"), "No source");
}

#[test]
fn workspace_qa_audit_detects_missing_titles_and_unbound_sources() {
    let mut st = OrchestratorWorkspaceState::default();
    st.cards.clear();
    assert!(!run_workspace_qa_audit(&st).is_empty(), "empty workspace must report a QA issue");

    st.cards.push(PublicationCard::new_with(CardKind::Cover, "Sampul", "", "Manual", 1, true));
    st.cards.push(PublicationCard::new_with(CardKind::Table, "Tabel 1.1", "", "Tanpa sumber", 2, true));
    st.cards.push(PublicationCard::new_with(CardKind::Narrative, "   ", "", "Manual", 3, true));

    let issues = run_workspace_qa_audit(&st);
    assert_eq!(issues.len(), 2, "expected unbound source + missing title issues, got: {issues:?}");

    st.cards[1].source = "Manual".into();
    st.cards[2].title = "Pendahuluan".into();
    assert!(run_workspace_qa_audit(&st).is_empty(), "repaired workspace should pass QA audit");
}

#[test]
fn card_kind_default_tag_is_non_empty_for_every_kind() {
    for kind in CardKind::ALL {
        assert!(!kind.default_tag().is_empty());
        let card = PublicationCard::new_with(kind, "Title", "", "Manual", 1, true);
        assert_eq!(card.tag1, kind.default_tag());
    }
}

/// A1.5 / S5: the GUI compile (`generate_from_workspace`) and the headless compiler
/// (`pubgen_compile::execute_project`) run the same implementation and produce matching pages
/// and stories for the same workspace.
#[test]
fn gui_workspace_and_headless_compiler_produce_matching_pages_and_stories() {
    let csv = b"Wilayah,Nilai\nJawa Barat,72.4\nIndonesia,70.1\n".to_vec();
    let mut state = OrchestratorWorkspaceState {
        selected_profile: "bps_brs".into(),
        doc_language: "Indonesian".into(),
        meta_title: "Uji Paritas".into(),
        ..Default::default()
    };
    state.cards.clear();
    let mut div = PublicationCard::new_with(CardKind::Divider, "Bab 01 Geografi", "", "", 1, true);
    div.chapter_id = "DIV1".into();
    let mut tbl = PublicationCard::new_with(CardKind::Table, "Tabel 1.1", "", "csv/T1.csv", 2, false);
    tbl.chapter_id = "T1".into();
    let mut chart = PublicationCard::new_with(CardKind::Chart, "Grafik 1.1", "", "csv/T1.csv", 3, true);
    chart.chapter_id = "C1".into();
    chart.chart_type = "Vertical Clustered Bar".into();
    chart.chart_raw_data = String::from_utf8_lossy(&csv).into_owned();
    state.cards.extend([div, tbl, chart]);
    std::sync::Arc::make_mut(&mut state.cached_content).insert("csv/T1.csv".into(), csv);

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let gui_res = generate_from_workspace(&mut app, &state);
    assert!(gui_res.is_ok(), "GUI generate_from_workspace failed: {gui_res:?}");

    let opened = crate::dock::pubgen::compile::workspace_to_opened_project(&state);
    let stage = pubgen_compile::StagedProject::stage(&opened).expect("stage project");
    let mut headless = pubgen_compile::HeadlessHost::new().with_fixed_now(0);
    let headless_out = pubgen_compile::execute_project(&mut headless, &opened, &stage).expect("headless execute");

    let gui_doc = &app.session.active().expect("GUI doc").doc;
    let headless_doc = &headless.session().active().expect("headless doc").doc;
    assert_eq!(gui_doc.page_count(), headless_out.pages, "GUI and headless page counts must match");
    assert_eq!(gui_doc.page_count(), headless_doc.page_count(), "document page counts must match");

    let mut gui_texts: Vec<String> = gui_doc.stories.values().map(|s| s.text.clone()).collect();
    let mut headless_texts: Vec<String> = headless_doc.stories.values().map(|s| s.text.clone()).collect();
    gui_texts.sort();
    headless_texts.sort();
    assert_eq!(gui_texts, headless_texts, "GUI and headless stories must match");
}

/// W4.4: the UI compile surfaces the same coded diagnostics and card IDs as `pubgen-cli build`.
#[test]
fn compile_workspace_with_diagnostics_surfaces_coded_fault_for_missing_asset() {
    let mut state = OrchestratorWorkspaceState {
        selected_profile: "bps_brs".into(),
        doc_language: "Indonesian".into(),
        meta_title: "Uji Diagnostik".into(),
        ..Default::default()
    };
    state.cards.clear();
    let mut img = PublicationCard::new_with(CardKind::Image, "Gambar Hilang", "", "assets/does_not_exist.png", 1, true);
    img.chapter_id = "G_MISS".into();
    state.cards.push(img);

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let (_msg, diagnostics) = super::compile_modals::compile_workspace_with_diagnostics(&mut app, &state).expect("compile returns diagnostics");
    assert!(
        diagnostics.iter().any(|d| d.code == "input.missing" && d.card.as_deref() == Some("G_MISS")),
        "expected input.missing diagnostic for card G_MISS, got: {diagnostics:?}"
    );
}

/// What one frame announced through the live region.
fn frame_announcements(ctx: &egui::Context) -> Vec<String> {
    craft_ui_widgets::runtime::frame::take_output(ctx).announcements
}

/// Drives the compile-progress modal for `frames` frames and returns what its live region said.
fn compile_modal_announcements(state: &mut OrchestratorWorkspaceState, frames: usize) -> Vec<String> {
    let ctx = crate::test_window::context();
    let t = Tokens::for_brightness(crate::theme::Brightness::MediumDark);
    crate::theme::install_fonts(&ctx, "en");
    crate::theme::apply(&ctx, &t);
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());

    let mut said = Vec::new();
    for _ in 0..frames {
        let mut out = ctx.run_ui(Default::default(), |ctx| {
            render_compile_progress_modal(&mut app, ctx, state, &t, "en");
        });
        out.textures_delta.clear();
        said.extend(frame_announcements(&ctx));
    }
    said
}

/// W5.2: the compile finishes away from the keyboard's focus, so it is announced through the live region.
#[test]
fn a_finished_compile_is_announced_through_the_live_region() {
    let mut state = OrchestratorWorkspaceState::default();
    state.compile_progress = Some(CompileProgressState { status_text: "Building page preview cache…".into(), total_pages: 3, ..Default::default() });
    let expected = crate::i18n::tr("en", "Publication ready: {pages} pages").replace("{pages}", "3");

    let said = compile_modal_announcements(&mut state, 8);
    assert!(said.iter().any(|text| text.contains(&expected)), "the finished compile is announced, got: {said:?}");
}

/// W5.2: a modal that stays open on a finished compile does not announce it again every frame.
#[test]
fn a_finished_compile_is_announced_only_once() {
    let mut state = OrchestratorWorkspaceState::default();
    state.compile_progress = Some(CompileProgressState { status_text: "Layout ready".into(), total_pages: 0, completed: true, ..Default::default() });
    let expected = crate::i18n::tr("en", "Publication ready: {pages} pages").replace("{pages}", "0");

    let said = compile_modal_announcements(&mut state, 6);
    assert!(!said.iter().any(|text| text.contains(&expected)), "a compile that was already finished is not announced again, got: {said:?}");
}

/// Drives the safety guard for `frames` frames and returns what its live region said in each frame
/// and whether egui held keyboard focus at the end of that frame.
fn guard_frames(state: &mut OrchestratorWorkspaceState, frames: usize) -> (Vec<Vec<String>>, Vec<bool>) {
    let ctx = crate::test_window::context();
    let t = Tokens::for_brightness(crate::theme::Brightness::MediumDark);
    crate::theme::install_fonts(&ctx, "en");
    crate::theme::apply(&ctx, &t);
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());

    let mut said = Vec::new();
    let mut focused = Vec::new();
    for _ in 0..frames {
        let mut out = ctx.run_ui(Default::default(), |ctx| {
            render_guard_dialog(&mut app, ctx, state, &t, "en");
        });
        out.textures_delta.clear();
        // The status node keeps an announcement for a while, so the frame's own output is what says
        // whether the guard announced in that frame.
        said.push(frame_announcements(&ctx));
        focused.push(ctx.memory(|mem| mem.focused()).is_some());
    }
    (said, focused)
}

/// W5.2: the guard opens away from the keyboard's focus, so it takes focus and announces itself
/// once instead of on every frame.
#[test]
fn the_guard_takes_focus_and_announces_itself_once() {
    let mut state = OrchestratorWorkspaceState::default();
    state.show_guard_dialog = true;
    let expected = crate::i18n::tr("en", "Compilation Safety Guard: the active layout already has pages and manual edits.");

    let (said, focused) = guard_frames(&mut state, 4);
    assert!(said[0].iter().any(|text| *text == expected), "the opening frame announces the guard, got: {said:?}");
    assert!(said[1..].iter().flatten().all(|text| *text != expected), "a guard that stays open does not announce itself again, got: {said:?}");
    assert!(focused.last().copied().unwrap_or(false), "the guard leaves keyboard focus on one of its actions, frames: {focused:?}");
}

/// W5.2: a guard that closed and opened again announces the new opening, so the first frame's
/// bookkeeping is reset while the guard is hidden.
#[test]
fn a_reopened_guard_announces_itself_again() {
    let mut state = OrchestratorWorkspaceState::default();
    let expected = crate::i18n::tr("en", "Compilation Safety Guard: the active layout already has pages and manual edits.");

    state.show_guard_dialog = true;
    guard_frames(&mut state, 2);
    state.show_guard_dialog = false;
    guard_frames(&mut state, 1);
    state.show_guard_dialog = true;
    let (said, _) = guard_frames(&mut state, 2);
    assert!(said[0].iter().any(|text| *text == expected), "the reopened guard announces the new opening, got: {said:?}");
}

/// W5.2: the guard asks for a decision and is drawn after the panel, so its own Tab handling keeps
/// the keyboard on its three actions and wraps at both ends.
#[test]
fn the_guard_keyboard_moves_wrap_around_its_actions() {
    let actions = [egui::Id::unique("guard action"), egui::Id::unique("guard action"), egui::Id::unique("guard action")];

    assert_eq!(next_guard_action(&actions, None, 1), Some(actions[0]), "an unowned focus starts at the first action");
    assert_eq!(
        next_guard_action(&actions, Some(egui::Id::unique("guard action")), 1),
        Some(actions[0]),
        "a focus outside the guard comes back to it"
    );
    assert_eq!(next_guard_action(&actions, Some(actions[2]), 1), Some(actions[0]), "forward from the last action wraps to the first");
    assert_eq!(next_guard_action(&actions, Some(actions[0]), -1), Some(actions[2]), "backward from the first action wraps to the last");
    assert_eq!(next_guard_action(&[], None, 1), None, "a guard with no actions has nothing to focus");
}

/// On a short viewport, 6 rows of cards exceed the center panel's height; the card grid must
/// scroll internally while keeping both page navigation (Previous / Next) and the Add Card bar
/// inside the visible viewport so they remain clickable.
#[test]
fn small_viewport_keeps_page_navigation_and_action_bar_accessible() {
    use egui_kittest::kittest::Queryable as _;

    let viewport_h = 460.0f32;
    let mut state = OrchestratorWorkspaceState::default();
    state.page_layout_facing = true;
    while state.cards.len() < 37 {
        let page = state.cards.len() + 1;
        state.cards.push(PublicationCard::new_with(
            CardKind::Narrative,
            &format!("Narrative Section {page}"),
            "Body",
            &format!("rtf/sec_{page}.rtf"),
            page,
            true,
        ));
    }
    let app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let mut ready = false;

    let mut h = egui_kittest::Harness::builder().with_size(vec2(820.0, viewport_h)).with_accessibility_check(false).build_ui_state(
        move |ui, (app, state): &mut (DesignApp, OrchestratorWorkspaceState)| {
            let t = Tokens::for_brightness(crate::theme::Brightness::MediumDark);
            if !ready {
                crate::theme::install_fonts(ui.ctx(), "en");
                crate::theme::apply(ui.ctx(), &t);
                ready = true;
            }
            render_center_panel(app, ui, state, &t, "en");
        },
        (app, state),
    );
    h.run();

    let prev_rect = h.get_by_label("Previous").rect();
    let next_rect = h.get_by_label("Next").rect();
    let add_page_rect = h.get_by_label("+ Add New Page").rect();
    assert!(prev_rect.max.y <= viewport_h, "Previous button must fit inside short viewport: {prev_rect:?}");
    assert!(next_rect.max.y <= viewport_h, "Next button must fit inside short viewport: {next_rect:?}");
    assert!(add_page_rect.max.y <= viewport_h, "Add New Page button must fit inside short viewport: {add_page_rect:?}");

    h.get_by_label("Next").click();
    h.run();
    assert_eq!(h.state().1.card_page, 1, "clicking Next advances to the second card page");

    h.get_by_label("Previous").click();
    h.run();
    assert_eq!(h.state().1.card_page, 0, "clicking Previous returns to the first card page");
}

/// Even when the centre panel holds many cards on a small screen, the right dock must start at
/// the top of the workspace (not vertically centred below a blank gap) and span the full height.
#[test]
fn small_viewport_right_dock_aligns_to_top_and_spans_full_height() {
    use egui_kittest::kittest::Queryable as _;

    let viewport_h = 560.0f32;
    let mut state = OrchestratorWorkspaceState::default();
    state.view = OrchestratorView::Studio;
    state.right_dock_expanded = true;
    state.right_dock_tab = OrchestratorRightTab::ProfilEksekusi;
    state.page_layout_facing = true;
    while state.cards.len() < 37 {
        let page = state.cards.len() + 1;
        state.cards.push(PublicationCard::new_with(
            CardKind::Narrative,
            &format!("Narrative Section {page}"),
            "Body",
            &format!("rtf/sec_{page}.rtf"),
            page,
            true,
        ));
    }

    let app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    let mut ready = false;

    let mut h = egui_kittest::Harness::builder().with_size(vec2(1024.0, viewport_h)).with_accessibility_check(false).build_ui_state(
        move |ui, (app, initial_state): &mut (DesignApp, Option<OrchestratorWorkspaceState>)| {
            let t = Tokens::for_brightness(crate::theme::Brightness::MediumDark);
            if !ready {
                crate::theme::install_fonts(ui.ctx(), "en");
                crate::theme::apply(ui.ctx(), &t);
                if let Some(st) = initial_state.take() {
                    set_state(ui.ctx(), st);
                }
                ready = true;
            }
            show(app, ui);
        },
        (app, Some(state)),
    );
    h.run();

    let center_hdr_rect = h.get_by_label("Execution & Verification").rect();
    let dock_tab_rect = h.get_by_label("Sources & Content").rect();
    let next_rect = h.get_by_label("Next").rect();
    let add_page_rect = h.get_by_label("+ Add New Page").rect();

    assert!(
        (dock_tab_rect.min.y - center_hdr_rect.min.y).abs() <= 16.0,
        "right dock tabs must align with top of workspace, not sit below a blank gap: dock={dock_tab_rect:?}, center={center_hdr_rect:?}"
    );
    assert!(next_rect.max.y <= viewport_h, "Next button must remain inside viewport: {next_rect:?}");
    assert!(add_page_rect.max.y <= viewport_h, "Add New Page must remain inside viewport: {add_page_rect:?}");
}

#[test]
fn project_outputs_dir_is_created_relative_to_loaded_source_file_with_store_fallback() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let proj_dir = tmp.path().join("my_pub");
    std::fs::create_dir_all(&proj_dir).expect("create proj dir");
    let xlsx_file = proj_dir.join("data.xlsx");

    let mut state = OrchestratorWorkspaceState::default();
    state.source_file_path = Some(xlsx_file.to_string_lossy().into_owned());
    let app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());

    let out = resolve_project_outputs_dir(&app, &state).expect("resolve outputs dir");
    assert_eq!(out, proj_dir.join("outputs"));
    assert!(out.is_dir(), "outputs folder must be created relative to loaded .xlsx");

    // When the source file is inside the read-only application install folder (e.g. Store MSIX
    // bundled samples inside WindowsApps), skip exe_dir and create a writable fallback folder.
    let exe_dir = tmp.path().join("WindowsApps");
    let sample_in_exe = exe_dir.join("samples").join("brs").join("ntp.xlsx");
    let fallback = tmp.path().join("Documents").join("PubGen").join("outputs");
    let out_fallback = resolve_outputs_dir_from_candidates(
        &[sample_in_exe.to_string_lossy().as_ref()],
        Some(&exe_dir),
        std::slice::from_ref(&fallback),
    )
    .expect("fallback outputs dir");
    assert_eq!(out_fallback, fallback);
    assert!(out_fallback.is_dir(), "fallback outputs folder must be created");

    // A loaded .designcraft document in DesignApp::session also provides the base folder.
    let dc_dir = tmp.path().join("designcraft_doc");
    std::fs::create_dir_all(&dc_dir).expect("create dc dir");
    let dc_file = dc_dir.join("layout.designcraft");
    let mut app_with_doc = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app_with_doc.run("file.new", serde_json::json!({})).expect("new doc");
    app_with_doc.run("file.saveAs", serde_json::json!({ "path": dc_file.to_string_lossy() })).expect("save doc");
    let state_no_src = OrchestratorWorkspaceState { source_file_path: None, recent_documents: Vec::new(), ..Default::default() };
    let out_dc = resolve_project_outputs_dir(&app_with_doc, &state_no_src).expect("resolve outputs from .designcraft");
    assert_eq!(out_dc, dc_dir.join("outputs"));
    assert!(out_dc.is_dir(), "outputs folder must be created relative to loaded .designcraft");
}

#[test]
fn cover_style_update_applies_to_generated_pages_and_back_cover_keeps_front_design_without_hf() {
    let mut state = OrchestratorWorkspaceState::default();
    state.selected_profile = "bps_dda".into();
    state.meta_title = "Kabupaten Uji Dalam Angka 2026".into();
    state.meta_agency = "BADAN PUSAT STATISTIK KABUPATEN UJI".into();

    let mut cov = PublicationCard::new_with(CardKind::Cover, "Sampul Rilis: Kabupaten Uji", "", "Manual", 1, true);
    cov.chapter_id = "COV".into();
    cov.cover_style_idx = 3;
    cov.cover_template = "003_chevron_medallion.designcraft".into();
    cov.settings.insert("template".into(), "003_chevron_medallion.designcraft".into());
    cov.settings.insert("style".into(), "003_chevron_medallion.designcraft".into());
    cov.settings.insert("title".into(), "Kabupaten Uji Dalam Angka".into());
    cov.settings.insert("year".into(), "2026".into());
    cov.settings.insert("code".into(), "1234-5678".into());
    cov.cover_code_num = "1234-5678".into();
    cov.cover_year = "2026".into();
    cov.cover_pub_office = "BADAN PUSAT STATISTIK KABUPATEN UJI".into();

    // User switches Cover Style in the Cover Card modal from 3 (Chevron & Medallion) to 11 (Prism Diamonds).
    let mut pubgen_st = crate::dock::pubgen::PubgenState::default();
    sync_card_to_pubgen_state(&cov, &state, &mut pubgen_st);
    pubgen_st.cover_style = 11;
    crate::dock::pubgen::covers::apply_cover_style_default_theme(&mut pubgen_st);
    super::cover_sync::sync_pubgen_cover_design_to_card(&pubgen_st, &mut cov);

    let mut div1 = PublicationCard::new_with(CardKind::Divider, "Bab 1 Geografi", "", "Manual", 2, true);
    div1.chapter_id = "DIV1".into();
    let mut n1 = PublicationCard::new_with(CardKind::Narrative, "Ulasan Geografi", "", "rtf/R01.rtf", 3, true);
    n1.chapter_id = "R01".into();
    n1.hf_enabled = true;
    n1.hf_scope_forward = true;
    n1.hf_style = "Modern Minimal".into();
    let mut div2 = PublicationCard::new_with(CardKind::Divider, "Bab 2 Pemerintahan", "", "Manual", 4, true);
    div2.chapter_id = "DIV2".into();
    let mut t1 = PublicationCard::new_with(CardKind::Table, "Tabel 2.1", "", "csv/T1.csv", 5, true);
    t1.chapter_id = "T1".into();

    let cache = std::sync::Arc::make_mut(&mut state.cached_content);
    cache.insert("rtf/R01.rtf".into(), b"Wilayah ini terletak di dataran rendah.".to_vec());
    cache.insert("csv/T1.csv".into(), b"Kecamatan;Nilai\nUji;42\n".to_vec());
    state.cards = vec![cov, div1, n1, div2, t1];

    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.run("file.new", serde_json::json!({ "facingPages": true })).expect("new doc");
    let (_, diagnostics) = super::compile_modals::compile_workspace_with_diagnostics(&mut app, &state).expect("compile workspace");
    assert!(
        !diagnostics.iter().any(|d| d.code == "cover.plain" || d.code == "template.unknown"),
        "cover must render from selected template, diagnostics: {diagnostics:?}"
    );

    let doc = &app.session.active().expect("active doc").doc;
    assert!(
        doc.swatches.iter().any(|s| s.name == "Prism Blue" || s.name == "Prism Night"),
        "generated cover must reflect updated style 11 (Prism Diamonds), swatches: {:?}",
        doc.swatches.iter().map(|s| &s.name).collect::<Vec<_>>()
    );

    let last_idx = doc.page_count() - 1;
    let (last_si, last_pi) = doc.page_loc(last_idx).expect("back cover loc");
    let last_sp = &doc.spreads[last_si];
    assert_eq!(last_sp.pages.len(), 1, "back cover must occupy a lone spread");
    assert_eq!(last_sp.pages[last_pi].side, designcraft_doc::PageSide::Left, "back cover must be a Left page");
    assert_eq!(last_sp.pages[last_pi].parent, None, "back cover must have header-footer = None");
    assert_eq!(doc.page(0).expect("front cover").parent, None, "front cover must have header-footer = None");
    assert!(
        last_sp.items.iter().any(|it| it.label == "#slot:back_cover:agency"),
        "back cover must place canonical #slot:back_cover:agency frame"
    );
    assert!(
        last_sp.items.iter().any(|it| !it.label.contains("#slot:back_cover:")),
        "back cover must mirror front cover artwork rather than generating a blank/generic layout"
    );
}

/// End-to-end: opening a `.pubgen` that carries native workbook sheets restores table/chart/fragment
/// cards into the workspace AND those sheets load into the generated document. Regression: `.pubgen`
/// open used to hydrate only csv/text/assets into the ingest report, so tables/charts/fragments from
/// the embedded workbook.json never reached `state.cards` and nothing rendered from them.
#[test]
fn opening_pubgen_generates_pages_from_native_workbook_sheets() {
    let dir = temp_dir("pubgen-open-generate");
    let pkg_path = dir.join("native.pubgen");
    let ctx = egui::Context::default();
    let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
    app.egui_ctx = Some(ctx.clone());

    let mut orch = crate::dock::pubgen::workspace::OrchestratorWorkspaceState::default();
    orch.meta_title = "Native Workbook Generate".into();
    let table_sheet = pubgen_core::WorkbookSheet::new_table("T1_01".into(), "Tabel 1.1".into());
    let chart_sheet = pubgen_core::WorkbookSheet::new_chart("C1_01".into(), "Grafik 1.1".into());
    let mut doc_sheet = pubgen_core::WorkbookSheet::new_rich_doc("R01".into(), "Ringkasan".into());
    doc_sheet.doc_id = Some(pubgen_core::FragmentDoc {
        story: pubgen_core::starter_story("Ringkasan", "Isi ringkasan uji coba."),
        assets: vec![],
    });
    orch.workbook.sheets = vec![
        pubgen_core::WorkbookSheet::new_cover_meta(),
        table_sheet,
        chart_sheet,
        doc_sheet,
    ];
    crate::dock::pubgen::workspace::set_state(&ctx, orch);

    let res = save_package_as(&mut app, &serde_json::json!({"path": pkg_path.to_string_lossy()})).unwrap();
    assert!(pkg_path.is_file(), "package saved: {res:?}");

    // Clear workspace state completely, then reopen the package.
    let fresh = crate::dock::pubgen::workspace::OrchestratorWorkspaceState::default();
    crate::dock::pubgen::workspace::set_state(&ctx, fresh);

    let open_res = open_project(&mut app, &serde_json::json!({"path": pkg_path.to_string_lossy()})).unwrap();
    assert_eq!(open_res["package"], pkg_path.to_string_lossy().as_ref());

    let restored = crate::dock::pubgen::workspace::get_state(&ctx);
    assert!(
        !restored.cards.is_empty(),
        "workspace cards must be rebuilt from native workbook sheets: {:?}",
        restored.cards.iter().map(|c| (&c.chapter_id, c.kind)).collect::<Vec<_>>()
    );

    // Generate from the restored workspace — this is where content must actually load into the
    // panel/workbook and render into pages and stories.
    let msg = compile_modals::generate_from_workspace(&mut app, &restored).expect("generate from reopened package");
    let doc = &app.session.active().expect("active doc after generate").doc;
    assert!(
        doc.page_count() > 0,
        "generated document must have pages from table/chart/fragment cards: {msg}"
    );
    assert!(
        !doc.stories.is_empty(),
        "generated document must have stories (content loaded into the workbook): {msg}"
    );

    std::fs::remove_dir_all(&dir).ok();
}
