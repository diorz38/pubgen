//! Unit tests for Pubgen publication compiler.

use std::path::{Path, PathBuf};

use super::dialog::new_project_dialog_for;
use super::project_io::save_project_to;
#[allow(clippy::wildcard_imports)]
use super::*;
use crate::DesignApp;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dc-pubgen-compile-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn workbook(dir: &Path, name: &str) -> String {
    std::fs::write(dir.join(name), b"xlsx placeholder").unwrap();
    name.to_string()
}

fn manifest(dir: &Path, chapters: &[(&str, u32)]) -> ProjectManifest {
    let mut m: ProjectManifest = serde_json::from_str("{}").unwrap();
    m.chapters = chapters.iter().map(|(name, n)| ChapterSpec { chapter: *n, path: workbook(dir, name), title: format!("Chapter {n}") }).collect();
    m
}

#[test]
fn manifest_with_profile_overrides_margins_and_facing() {
    let dir = temp_dir("profile-manifest");
    let manifest_path = dir.join("pubgen_project.json");
    let mut m = manifest(&dir, &[("a.xlsx", 1)]);
    m.profile = Some("bps_general_report".into());
    let plan = CompilePlan::from_manifest(&manifest_path, m).unwrap();
    assert_eq!(plan.manifest.document.margins_mm.top, 18.0);
    assert_eq!(plan.manifest.document.margins_mm.inside, 20.0);
    assert_eq!(plan.manifest.document.margins_mm.outside, 20.0);
    assert!(plan.manifest.document.facing_pages);
}

#[test]
fn defaults_need_only_chapters() {
    let m: ProjectManifest = serde_json::from_str(r#"{"chapters":[{"chapter":1,"path":"a.xlsx"}]}"#).unwrap();
    assert_eq!(m.version, 1);
    assert_eq!(m.document.preset, "A4");
    assert_eq!(m.document.margins_mm.top, 20.20);
    assert_eq!(m.cover.style, 0);
    assert!(m.cover.include_inside && m.cover.include_back);
    assert_eq!(m.toc.placement, "afterFrontMatter");
    assert_eq!(m.toc.lists, ["contents", "tables", "charts"]);
    assert_eq!(m.header_footer.preset, "book");
    assert!(!m.build.export_pdf);
    assert!(!m.bilingual);
}

#[test]
fn paths_resolve_against_the_manifest_folder_not_the_cwd() {
    let dir = temp_dir("resolve");
    workbook(&dir, "BAB 01.xlsx");
    let m: ProjectManifest = serde_json::from_str(r#"{"chapters":[{"chapter":1,"path":"BAB 01.xlsx"}]}"#).unwrap();
    let plan = CompilePlan::from_manifest(&dir.join("project.json"), m).unwrap();
    assert_eq!(plan.chapters[0].source, ChapterSource::Workbook(dir.join("BAB 01.xlsx")));
    assert_eq!(plan.output_document, dir.join("project.designcraft"));
    assert_eq!(plan.resolve("workbooks/a.xlsx"), dir.join("workbooks/a.xlsx"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn invalid_manifests_are_named_errors() {
    let dir = temp_dir("invalid");
    workbook(&dir, "a.xlsx");
    workbook(&dir, "b.xlsx");
    let base: ProjectManifest = serde_json::from_str(r#"{"chapters":[{"chapter":1,"path":"a.xlsx"}]}"#).unwrap();

    let empty = ProjectManifest { chapters: Vec::new(), ..base.clone() };
    assert!(CompilePlan::from_manifest(&dir.join("p.json"), empty).unwrap_err().contains("at least one chapter"));

    let missing = ProjectManifest { chapters: vec![ChapterSpec { chapter: 1, path: "missing.xlsx".into(), title: String::new() }], ..base.clone() };
    assert!(CompilePlan::from_manifest(&dir.join("p.json"), missing).unwrap_err().contains("is not a file"));

    let csv = ProjectManifest { chapters: vec![ChapterSpec { chapter: 1, path: workbook(&dir, "c.csv"), title: String::new() }], ..base.clone() };
    assert!(CompilePlan::from_manifest(&dir.join("p.json"), csv).unwrap_err().contains("not an .xlsx"));

    let duplicate_path = ProjectManifest {
        chapters: vec![
            ChapterSpec { chapter: 1, path: "a.xlsx".into(), title: String::new() },
            ChapterSpec { chapter: 2, path: "a.xlsx".into(), title: String::new() },
        ],
        ..base.clone()
    };
    assert!(CompilePlan::from_manifest(&dir.join("p.json"), duplicate_path).unwrap_err().contains("used twice"));

    let duplicate_number = ProjectManifest {
        chapters: vec![
            ChapterSpec { chapter: 1, path: "a.xlsx".into(), title: String::new() },
            ChapterSpec { chapter: 1, path: "b.xlsx".into(), title: String::new() },
        ],
        ..base.clone()
    };
    assert!(CompilePlan::from_manifest(&dir.join("p.json"), duplicate_number).unwrap_err().contains("appears twice"));

    let zero = ProjectManifest { chapters: vec![ChapterSpec { chapter: 0, path: "a.xlsx".into(), title: String::new() }], ..base.clone() };
    assert!(CompilePlan::from_manifest(&dir.join("p.json"), zero).unwrap_err().contains("at least 1"));

    let many = ProjectManifest {
        chapters: (1..=65).map(|n| ChapterSpec { chapter: n, path: workbook(&dir, &format!("{n}.xlsx")), title: String::new() }).collect(),
        ..base.clone()
    };
    assert!(CompilePlan::from_manifest(&dir.join("p.json"), many).unwrap_err().contains("at most 64"));

    let output = ProjectManifest { output: OutputSpec { document: "missing/out.designcraft".into(), pdf: String::new() }, ..base.clone() };
    assert!(CompilePlan::from_manifest(&dir.join("p.json"), output).unwrap_err().contains("does not exist"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn chapter_order_is_preserved_and_descending_numbers_warn() {
    let dir = temp_dir("order");
    let m = manifest(&dir, &[("a.xlsx", 2), ("b.xlsx", 1)]);
    let plan = CompilePlan::from_manifest(&dir.join("p.json"), m).unwrap();
    assert_eq!(plan.chapters.iter().map(|c| c.chapter).collect::<Vec<_>>(), [2, 1]);
    assert!(plan.warnings.iter().any(|w| w.contains("out of order")));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn steps_follow_the_pipeline_for_one_two_and_ten_chapters() {
    let dir = temp_dir("steps");
    let check = |count: usize| {
        let names: Vec<String> = (1..=count).map(|n| format!("{n}.xlsx")).collect();
        let chapters: Vec<(&str, u32)> = names.iter().map(String::as_str).zip(1..).collect();
        let m = manifest(&dir, &chapters);
        let plan = CompilePlan::from_manifest(&dir.join("p.json"), m).unwrap();
        let steps = plan.steps();
        assert_eq!(steps.first(), Some(&CompileStep::NewDocument));
        assert_eq!(steps.get(1), Some(&CompileStep::MasterSetup));
        assert_eq!(steps.get(2), Some(&CompileStep::FrontCover));
        assert_eq!(steps.get(3), Some(&CompileStep::InsideCover));
        assert_eq!(steps.iter().filter(|s| matches!(s, CompileStep::Chapter(_))).count(), count);
        assert_eq!(steps.last(), Some(&CompileStep::SaveDocument), "no PDF by default");
        let chapter_positions: Vec<usize> = steps.iter().enumerate().filter(|(_, s)| matches!(s, CompileStep::Chapter(_))).map(|(i, _)| i).collect();
        assert!(chapter_positions.windows(2).all(|w| w[1] == w[0] + 1), "{steps:?}");
        let back = steps.iter().position(|s| *s == CompileStep::BackCover).unwrap();
        assert!(back > *chapter_positions.last().unwrap());
    };
    check(1);
    check(2);
    check(10);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn optional_steps_follow_the_manifest() {
    let dir = temp_dir("optional");
    let mut m = manifest(&dir, &[("a.xlsx", 1)]);
    m.cover.include_inside = false;
    m.cover.include_back = false;
    m.toc.lists.clear();
    m.build.export_pdf = true;
    let plan = CompilePlan::from_manifest(&dir.join("p.json"), m).unwrap();
    let steps = plan.steps();
    assert!(!steps.contains(&CompileStep::InsideCover));
    assert!(!steps.contains(&CompileStep::BackCover));
    assert!(steps.contains(&CompileStep::FrontMatter), "the chapter-1 fallback is discovered at compile time");
    assert!(!steps.contains(&CompileStep::TocPlaceholders));
    assert!(!steps.contains(&CompileStep::TocFinalize));
    assert_eq!(steps.last(), Some(&CompileStep::ExportPdf));
    assert_eq!(plan.output_pdf, Some(dir.join("p.pdf")), "the PDF follows the document path");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn lists_at_the_end_are_planned_after_the_chapters() {
    let dir = temp_dir("lists-end");
    let m: ProjectManifest = serde_json::from_value(serde_json::json!({
        "chapters": [
            {"chapter": 1, "path": workbook(&dir, "a.xlsx")},
            {"chapter": 2, "path": workbook(&dir, "b.xlsx")},
        ],
        "toc": {"placement": "end", "lists": ["contents"]},
    }))
    .unwrap();
    let plan = CompilePlan::from_manifest(&dir.join("p.json"), m).unwrap();
    let steps = plan.steps();
    let last_chapter = steps.iter().rposition(|s| matches!(s, CompileStep::Chapter(_))).unwrap();
    let lists = steps.iter().position(|s| *s == CompileStep::TocPlaceholders).unwrap();
    assert!(lists > last_chapter, "{steps:?}");
    assert!(steps.iter().position(|s| *s == CompileStep::BackCover).unwrap() > lists);
    std::fs::remove_dir_all(&dir).ok();
}

fn app() -> DesignApp {
    DesignApp::new(designcraft_engine::Session::new(), crate::Services::default())
}

#[test]
fn catalog_sources_keep_catalog_and_tables_unchanged() {
    let dir = temp_dir("catalog");
    workbook(&dir, "a.xlsx");
    let m = manifest(&dir, &[("a.xlsx", 1)]);
    let mut plan = CompilePlan::from_manifest(&dir.join("p.json"), m).unwrap();
    let catalog = dir.join("a_catalog.csv");
    let tables = vec![dir.join("01_01.csv")];
    plan.chapters[0].source = ChapterSource::Catalog { catalog: catalog.clone(), tables: tables.clone() };
    assert_eq!(plan.chapters[0].source, ChapterSource::Catalog { catalog, tables });
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn unknown_toc_lists_and_numbering_styles_are_refused() {
    let dir = temp_dir("lists");
    workbook(&dir, "a.xlsx");
    let mut m = manifest(&dir, &[("a.xlsx", 1)]);
    m.toc.lists = vec!["figures".into()];
    assert!(CompilePlan::from_manifest(&dir.join("p.json"), m).unwrap_err().contains("contents, tables or charts"));

    let mut m = manifest(&dir, &[("a.xlsx", 1)]);
    m.pagination.body_format = "roman_lower".into();
    assert!(CompilePlan::from_manifest(&dir.join("p.json"), m).unwrap_err().contains("unsupported numbering style"));

    let mut m = manifest(&dir, &[("a.xlsx", 1)]);
    m.toc.placement = "middle".into();
    assert!(CompilePlan::from_manifest(&dir.join("p.json"), m).unwrap_err().contains("afterFrontMatter or end"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn compile_project_rejects_retired_manifest_path() {
    let dir = temp_dir("command-retired");
    let mut app = app();
    let path = dir.join("pubgen_project.json");
    let error = compile_project(&mut app, &serde_json::json!({"path": path.to_string_lossy()})).unwrap_err();
    assert!(error.contains("retired"), "{error}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_compile_command_is_registered_with_its_parameters() {
    let entry = crate::menus::UI_COMMANDS.iter().find(|c| c.0 == "pubgen.compileProject");
    let (_, label, shortcut, params) = entry.unwrap();
    assert_eq!(*label, "Compile Publication");
    assert_eq!(*shortcut, Some("Ctrl+Shift+B"));
    for key in ["path", "sync", "pdf"] {
        assert!(params.contains(key), "params doc names `{key}`: {params}");
    }
}

#[test]
fn the_rebuild_toc_command_is_registered() {
    let entry = crate::menus::UI_COMMANDS.iter().find(|c| c.0 == "pubgen.rebuildToc");
    let (_, label, shortcut, _) = entry.expect("pubgen.rebuildToc must be a UI command");
    assert_eq!(*label, "Rebuild Table of Contents");
    assert_eq!(*shortcut, None);
}

#[test]
fn the_open_project_command_is_registered() {
    let entry = crate::menus::UI_COMMANDS.iter().find(|c| c.0 == "pubgen.openProject");
    let (_, label, _, params) = entry.expect("pubgen.openProject must be a UI command");
    assert_eq!(*label, "Open Publication (.pubgen)...");
    assert!(params.contains("path"), "params doc names `path`: {params}");
}

#[test]
fn the_new_project_command_is_registered() {
    let entry = crate::menus::UI_COMMANDS.iter().find(|c| c.0 == "pubgen.newProject");
    let (_, label, shortcut, _) = entry.expect("pubgen.newProject must be a UI command");
    assert_eq!(*label, "New Publication");
    assert_eq!(*shortcut, Some("Ctrl+N"));
}

#[test]
fn the_import_and_export_xlsx_commands_are_registered() {
    let import_entry = crate::menus::UI_COMMANDS.iter().find(|c| c.0 == "pubgen.importXlsx");
    let (_, label, _, _) = import_entry.expect("pubgen.importXlsx must be a UI command");
    assert_eq!(*label, "Import Excel Workbook (.xlsx)...");

    let export_entry = crate::menus::UI_COMMANDS.iter().find(|c| c.0 == "pubgen.exportXlsx");
    let (_, label, _, _) = export_entry.expect("pubgen.exportXlsx must be a UI command");
    assert_eq!(*label, "Export Excel Workbook (.xlsx)...");
}

#[test]
fn import_and_export_xlsx_open_dialogs_without_retriggering_host_action_loop() {
    let ctx = egui::Context::default();
    let mut app = app();
    app.egui_ctx = Some(ctx.clone());

    let res = import_xlsx(&mut app, &serde_json::Value::Null).unwrap();
    assert_eq!(res["dialog"], "pubgenXlsx");
    assert_eq!(res["open"], true);
    assert_eq!(
        crate::dock::pubgen::workspace::take_host_tab_action(&ctx),
        None,
        "import_xlsx without path must open a file dialog, not re-trigger HostTabAction::Import"
    );

    let res_path = import_xlsx(&mut app, &serde_json::json!({"path": "sample.xlsx"})).unwrap();
    assert_eq!(res_path["path"], "sample.xlsx");
    assert_eq!(
        crate::dock::pubgen::workspace::take_host_tab_action(&ctx),
        Some(crate::dock::pubgen::workspace::HostTabAction::ImportPath(PathBuf::from("sample.xlsx")))
    );

    let res_exp = export_xlsx(&mut app, &serde_json::Value::Null).unwrap();
    assert_eq!(res_exp["dialog"], "pubgenXlsx");
    assert_eq!(res_exp["open"], true);
    assert_eq!(
        crate::dock::pubgen::workspace::take_host_tab_action(&ctx),
        None,
        "export_xlsx without path must open a save dialog, not re-trigger HostTabAction::ExportXlsx"
    );
}

#[test]
fn new_project_command_triggers_host_tab_action() {
    let ctx = egui::Context::default();
    let mut app = app();
    app.egui_ctx = Some(ctx.clone());
    let res = new_project(&mut app, &serde_json::Value::Null).unwrap();
    assert_eq!(res["action"], "newProject");
    let action = crate::dock::pubgen::workspace::take_host_tab_action(&ctx);
    assert_eq!(action, Some(crate::dock::pubgen::workspace::HostTabAction::New));
}

#[test]
fn open_project_reads_a_manifest_into_the_panel() {
    let dir = temp_dir("open-project");
    workbook(&dir, "a.xlsx");
    let manifest_path = dir.join("pubgen_project.json");
    std::fs::write(&manifest_path, r#"{"publicationTitle":"Demo","chapters":[{"chapter":1,"path":"a.xlsx"}]}"#).unwrap();

    let ctx = egui::Context::default();
    let mut app = app();
    app.egui_ctx = Some(ctx.clone());
    let report = open_project(&mut app, &serde_json::json!({"path": manifest_path.to_string_lossy()})).unwrap();
    assert_eq!(report["chapters"], 1);

    let (path, summary) = crate::dock::pubgen::with_state(&ctx, |st| (st.compile_manifest_path.clone(), st.compile_summary.clone()));
    assert_eq!(path, manifest_path.to_string_lossy());
    assert!(summary.contains("Demo"), "summary names the publication: {summary}");
    assert!(app.session.prefs.pubgen_project_path.ends_with("pubgen_project.json"), "path remembered: {}", app.session.prefs.pubgen_project_path);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn new_project_dialog_inherits_the_profile_language_mode() {
    let single = PubgenState { bilingual_output: false, ..Default::default() };
    assert!(!new_project_dialog_for(&single).bilingual, "BPS BRS (single language) creates a single-language manifest");
    let dual = PubgenState { bilingual_output: true, ..Default::default() };
    assert!(new_project_dialog_for(&dual).bilingual, "a dual-language publication keeps the box checked");
}

#[test]
fn the_save_project_commands_are_registered() {
    for (id, label) in [
        ("pubgen.saveProject", "Save Publication (.pubgen)"),
        ("pubgen.saveProjectAs", "Save Publication As (.pubgen)..."),
        ("pubgen.savePackageAs", "Save Publication Package (.pubgen)..."),
    ] {
        let entry = crate::menus::UI_COMMANDS.iter().find(|c| c.0 == id);
        let (_, l, _, params) = entry.unwrap_or_else(|| panic!("{id} must be a UI command"));
        assert_eq!(*l, label);
        assert!(params.contains("path"), "params doc names `path`: {params}");
    }
}

#[test]
fn saving_and_opening_a_pubgen_package_roundtrips_workspace_state() {
    let dir = temp_dir("pubgen-package-roundtrip");
    let pkg_path = dir.join("test_output.pubgen");
    let ctx = egui::Context::default();
    let mut app = app();
    app.egui_ctx = Some(ctx.clone());

    let mut orch = crate::dock::pubgen::workspace::get_state(&ctx);
    orch.meta_title = "Kabupaten Karawang Dalam Angka 2026".into();
    orch.meta_subtitle = "BPS Karawang".into();
    orch.meta_release_no = "1234.56".into();
    orch.workbook = pubgen_core::Workbook::default();
    std::sync::Arc::make_mut(&mut orch.cached_content).insert("csv/test.csv".into(), b"col1,col2\nval1,val2\n".to_vec());
    std::sync::Arc::make_mut(&mut orch.cached_content).insert("md/test.md".into(), b"# Chapter 1\n".to_vec());
    crate::dock::pubgen::workspace::set_state(&ctx, orch);

    let res = save_package_as(&mut app, &serde_json::json!({"path": pkg_path.to_string_lossy()})).unwrap();
    assert_eq!(res["csv_count"], 1);
    assert_eq!(res["text_count"], 1);
    assert!(pkg_path.is_file());

    // Clear state and open package
    let mut fresh = crate::dock::pubgen::workspace::OrchestratorWorkspaceState::default();
    fresh.meta_title.clear();
    std::sync::Arc::make_mut(&mut fresh.cached_content).clear();
    crate::dock::pubgen::workspace::set_state(&ctx, fresh);

    let open_res = open_project(&mut app, &serde_json::json!({"path": pkg_path.to_string_lossy()})).unwrap();
    assert_eq!(open_res["package"], pkg_path.to_string_lossy().as_ref());

    let restored = crate::dock::pubgen::workspace::get_state(&ctx);
    assert_eq!(restored.meta_title, "Kabupaten Karawang Dalam Angka 2026");
    assert_eq!(restored.cached_content.get("csv/test.csv").map(Vec::as_slice), Some(&b"col1,col2\nval1,val2\n"[..]));
    assert_eq!(restored.cached_content.get("md/test.md").map(Vec::as_slice), Some(&b"# Chapter 1\n"[..]));

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn saving_a_project_overlays_the_panel_state_on_the_opened_manifest() {
    let dir = temp_dir("save-overlay");
    workbook(&dir, "a.xlsx");
    workbook(&dir, "b.xlsx");
    let manifest_path = dir.join("pubgen_project.json");
    std::fs::write(&manifest_path, r#"{"publicationTitle":"Demo","chapters":[{"chapter":1,"path":"a.xlsx"},{"chapter":2,"path":"b.xlsx"}]}"#)
        .unwrap();

    let ctx = egui::Context::default();
    let mut app = app();
    app.egui_ctx = Some(ctx.clone());
    open_project(&mut app, &serde_json::json!({"path": manifest_path.to_string_lossy()})).unwrap();
    crate::dock::pubgen::with_state(&ctx, |st| {
        st.bilingual_output = true;
        st.cover_style = 4;
        st.active_profile_id = "bps_brs".into();
    });

    let report = save_project_to(&mut app, &manifest_path.to_string_lossy()).unwrap();
    assert_eq!(report["chapters"], 2);
    assert!(app.session.prefs.pubgen_project_path.ends_with("pubgen_project.json"), "path remembered");

    let saved: ProjectManifest = serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    assert!(saved.bilingual, "the panel's dual-language switch is saved");
    assert_eq!(saved.cover.style, 4, "the panel's cover style is saved");
    assert_eq!(saved.profile.as_deref(), Some("bps_brs"), "the active profile is saved");
    assert_eq!(saved.chapters.len(), 2, "the manifest's chapters survive the save");
    assert_eq!(saved.publication_title, "Demo", "the manifest's title survives the save");
    std::fs::remove_dir_all(&dir).ok();
}

/// Opening a `.pubgen` that carries native workbook sheets (table/chart/richdoc) restores them
/// into the panel: the workbook sheets AND the UI card grid (`state.cards`) both come back, so
/// the publication is not empty after a package open. The regression was that `open_project` only
/// hydrated csv/text/assets into the ingest report and rebuilt the workbook from that — the
/// workbook sheets from the package's embedded `workbook.json` were never synced into `state.cards`.
///
/// This test fails without the fix because `state.cards` stays empty after clearing the workspace
/// and reopening a package that has native workbook sheets.
#[test]
fn opening_pubgen_restores_native_workbook_cards() {
    let dir = temp_dir("pubgen-native-cards");
    let pkg_path = dir.join("native.pubgen");
    let ctx = egui::Context::default();
    let mut app = app();
    app.egui_ctx = Some(ctx.clone());

    let mut orch = crate::dock::pubgen::workspace::OrchestratorWorkspaceState::default();
    orch.meta_title = "Native Workbook Package".into();
    let table_sheet = pubgen_core::WorkbookSheet::new_table("T1_01".into(), "Tabel 1.1".into());
    let chart_sheet = pubgen_core::WorkbookSheet::new_chart("C1_01".into(), "Grafik 1.1".into());
    let mut doc_sheet = pubgen_core::WorkbookSheet::new_rich_doc("R01".into(), "Ringkasan".into());
    doc_sheet.doc_id = Some(pubgen_core::FragmentDoc {
        story: pubgen_core::starter_story("Ringkasan", "Isi ringkasan."),
        assets: vec![],
    });
    orch.workbook.sheets = vec![pubgen_core::WorkbookSheet::new_cover_meta(), table_sheet, chart_sheet, doc_sheet];
    crate::dock::pubgen::workspace::set_state(&ctx, orch);

    let res = save_package_as(&mut app, &serde_json::json!({"path": pkg_path.to_string_lossy()})).unwrap();
    assert!(pkg_path.is_file(), "package saved: {res:?}");

    // Clear workspace state completely, then reopen the package.
    let fresh = crate::dock::pubgen::workspace::OrchestratorWorkspaceState::default();
    crate::dock::pubgen::workspace::set_state(&ctx, fresh);

    let open_res = open_project(&mut app, &serde_json::json!({"path": pkg_path.to_string_lossy()})).unwrap();
    assert_eq!(open_res["package"], pkg_path.to_string_lossy().as_ref());

    let restored = crate::dock::pubgen::workspace::get_state(&ctx);
    // Workbook sheets restored from the package's embedded workbook.json.
    assert!(
        restored.workbook.sheets.iter().any(|s| s.id == "T1_01" && s.kind == pubgen_core::SheetKind::Table),
        "table sheet restored in workbook after .pubgen open"
    );
    assert!(
        restored.workbook.sheets.iter().any(|s| s.id == "C1_01" && s.kind == pubgen_core::SheetKind::Chart),
        "chart sheet restored in workbook after .pubgen open"
    );
    assert!(
        restored.workbook.sheets.iter().any(|s| s.id == "R01" && s.kind == pubgen_core::SheetKind::RichDoc),
        "rich doc sheet restored in workbook after .pubgen open"
    );
    // UI card grid rebuilt from the workbook sheets (the actual regression).
    assert!(
        restored.cards.iter().any(|c| c.chapter_id.eq_ignore_ascii_case("T1_01") && c.kind == crate::dock::pubgen::workspace::CardKind::Table),
        "table card restored in UI card grid: {:?}",
        restored.cards.iter().map(|c| (&c.chapter_id, c.kind)).collect::<Vec<_>>()
    );
    assert!(
        restored.cards.iter().any(|c| c.chapter_id.eq_ignore_ascii_case("C1_01") && c.kind == crate::dock::pubgen::workspace::CardKind::Chart),
        "chart card restored in UI card grid"
    );
    assert!(
        restored.cards.iter().any(|c| c.chapter_id.eq_ignore_ascii_case("R01") && c.kind == crate::dock::pubgen::workspace::CardKind::Narrative),
        "rich doc card restored in UI card grid"
    );

    std::fs::remove_dir_all(&dir).ok();
}

/// An asset opened under both its folder path and its bare alias saves once, so a package that was
/// opened can be saved again (the container reader refuses duplicate names).
#[test]
fn an_asset_cached_under_its_alias_does_not_duplicate_the_package_entry() {
    let dir = temp_dir("pubgen-asset-alias");
    let pkg_path = dir.join("asset_output.pubgen");
    let ctx = egui::Context::default();
    let mut app = app();
    app.egui_ctx = Some(ctx.clone());

    // What opening a package leaves in the workspace: the asset once under its folder path and
    // once under the bare alias the lookups fall back to.
    let mut orch = crate::dock::pubgen::workspace::OrchestratorWorkspaceState::default();
    let cache = std::sync::Arc::make_mut(&mut orch.cached_content);
    cache.insert("assets/B01_pict1.jpg".into(), b"jpeg bytes".to_vec());
    cache.insert("B01_pict1.jpg".into(), b"jpeg bytes".to_vec());
    crate::dock::pubgen::workspace::set_state(&ctx, orch);

    save_project_to(&mut app, &pkg_path.to_string_lossy()).unwrap();
    let opened = pubgen_core::container::open_pubgen(&pkg_path).unwrap();
    let names: Vec<&str> = opened.content.assets.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["B01_pict1.jpg"], "the package carries the asset once, not its alias too");

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn saving_without_any_project_data_is_an_error() {
    let dir = temp_dir("save-empty");
    let ctx = egui::Context::default();
    let mut app = app();
    crate::dock::pubgen::workspace::set_state(
        &ctx,
        crate::dock::pubgen::workspace::OrchestratorWorkspaceState { cards: Vec::new(), content_files: Vec::new(), ..Default::default() },
    );
    app.egui_ctx = Some(ctx);
    let error = save_project(&mut app, &serde_json::json!({"path": dir.join("out.json").to_string_lossy()})).unwrap_err();
    assert!(error.contains("nothing to save"), "{error}");
    assert!(!dir.join("out.json").exists(), "a refused save writes nothing");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn saving_a_generated_excel_project_builds_a_manifest_from_the_workbook() {
    let dir = temp_dir("save-excel");
    let wb = workbook(&dir, "BAB_02.xlsx");
    let ctx = egui::Context::default();
    let mut app = app();
    app.egui_ctx = Some(ctx.clone());
    crate::dock::pubgen::with_state(&ctx, |st| st.excel_source_path = wb.clone());

    let target = dir.join("pubgen_project.json");
    save_project(&mut app, &serde_json::json!({"path": target.to_string_lossy()})).unwrap();

    let saved: ProjectManifest = serde_json::from_str(&std::fs::read_to_string(&target).unwrap()).unwrap();
    assert_eq!(saved.chapters.len(), 1, "the master workbook becomes chapter 1");
    assert_eq!(saved.chapters[0].path, "BAB_02.xlsx", "the workbook is stored relative to the manifest");
    assert_eq!(saved.publication_title, "Iklim", "the BPS chapter title is deduced from the workbook name");
    assert_eq!(saved.front_matter.workbook, "BAB_02.xlsx");
    assert_eq!(saved.cover.source, "BAB_02.xlsx");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn saving_merges_the_open_new_project_dialog_into_the_manifest() {
    let dir = temp_dir("save-dialog");
    workbook(&dir, "a.xlsx");
    let manifest_path = dir.join("pubgen_project.json");
    std::fs::write(&manifest_path, r#"{"publicationTitle":"Demo","chapters":[{"chapter":1,"path":"a.xlsx"}]}"#).unwrap();

    let ctx = egui::Context::default();
    let mut app = app();
    app.egui_ctx = Some(ctx.clone());
    open_project(&mut app, &serde_json::json!({"path": manifest_path.to_string_lossy()})).unwrap();
    crate::dock::pubgen::with_state(&ctx, |st| {
        let mut dialog = NewProjectDialog::default();
        dialog.publication_title = "Karawang 2026".into();
        dialog.bilingual = false;
        dialog.toc_charts = false;
        dialog.export_pdf = false;
        dialog.chapters = vec![ChapterSpec { chapter: 2, path: dir.join("b.xlsx").to_string_lossy().to_string(), title: "Iklim".into() }];
        std::fs::write(dir.join("b.xlsx"), b"xlsx placeholder").unwrap();
        st.compile_new_dialog = Some(Box::new(dialog));
    });

    save_project_to(&mut app, &manifest_path.to_string_lossy()).unwrap();

    let saved: ProjectManifest = serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    assert_eq!(saved.publication_title, "Karawang 2026", "the dialog's title wins");
    assert!(!saved.bilingual, "the dialog's language choice wins");
    assert_eq!(saved.toc.lists, ["contents", "tables"], "the dialog's list selection wins");
    assert!(!saved.build.export_pdf);
    assert_eq!(saved.chapters.len(), 1, "the dialog's chapter list replaces the manifest's");
    assert_eq!(saved.chapters[0].path, "b.xlsx", "dialog paths are stored relative to the manifest");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn new_project_dialog_defaults_and_build() {
    let dir = temp_dir("new-dialog");
    let wb1 = workbook(&dir, "BAB_01.xlsx");
    let wb2 = workbook(&dir, "BAB_02.xlsx");

    let mut dialog = NewProjectDialog::default();
    dialog.manifest_save_path = dir.join("pubgen_project.json").to_string_lossy().to_string();
    dialog.publication_title = "Kabupaten Karawang 2026".to_string();
    dialog.chapters.push(ChapterSpec { chapter: 1, path: wb1, title: "Geografi".into() });
    dialog.chapters.push(ChapterSpec { chapter: 2, path: wb2, title: "Iklim".into() });

    let (save_path, manifest) = dialog.build_manifest().unwrap();
    assert_eq!(save_path, dir.join("pubgen_project.json"));
    assert_eq!(manifest.publication_title, "Kabupaten Karawang 2026");
    assert!(manifest.bilingual);
    assert_eq!(manifest.chapters.len(), 2);
    assert_eq!(manifest.chapters[0].title, "Geografi");
    assert_eq!(manifest.cover.style, 11);
    assert_eq!(manifest.toc.lists, ["contents", "tables", "charts"]);
    assert!(manifest.build.export_pdf);

    let plan = CompilePlan::from_manifest(&save_path, manifest).unwrap();
    assert_eq!(plan.chapters.len(), 2);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn new_project_dialog_validates_path_and_chapters() {
    let mut dialog = NewProjectDialog::default();
    assert!(dialog.build_manifest().unwrap_err().contains("specify a path"));

    dialog.manifest_save_path = "project.txt".into();
    assert!(dialog.build_manifest().unwrap_err().contains(".json"));

    dialog.manifest_save_path = "project.json".into();
    assert!(dialog.build_manifest().unwrap_err().contains("at least one chapter"));

    dialog.chapters.push(ChapterSpec { chapter: 1, path: "  ".into(), title: "Title".into() });
    assert!(dialog.build_manifest().unwrap_err().contains("empty path"));
}

#[test]
fn new_project_dialog_saves_file_and_loads() {
    let dir = temp_dir("new-dialog-save");
    let wb = workbook(&dir, "BAB_01.xlsx");
    let manifest_file = dir.join("pubgen_project.json");

    let mut dialog = NewProjectDialog::default();
    dialog.manifest_save_path = manifest_file.to_string_lossy().to_string();
    dialog.publication_title = "Test Publication".into();
    dialog.chapters.push(ChapterSpec { chapter: 1, path: wb, title: "Geografi".into() });

    let saved = dialog.save_manifest().unwrap();
    assert_eq!(saved, manifest_file);
    assert!(manifest_file.is_file());

    let plan = CompilePlan::load(&manifest_file).unwrap();
    assert_eq!(plan.manifest.publication_title, "Test Publication");
    assert_eq!(plan.chapters.len(), 1);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn new_project_dialog_normalizes_relative_paths() {
    let dir = temp_dir("new-dialog-rel");
    let workbooks_dir = dir.join("workbooks");
    std::fs::create_dir_all(&workbooks_dir).unwrap();
    let wb = workbooks_dir.join("BAB_01.xlsx");
    std::fs::write(&wb, b"xlsx content").unwrap();

    let manifest_file = dir.join("pubgen_project.json");

    let mut dialog = NewProjectDialog::default();
    dialog.manifest_save_path = manifest_file.to_string_lossy().to_string();
    dialog.chapters.push(ChapterSpec { chapter: 1, path: wb.to_string_lossy().to_string(), title: "Geografi".into() });

    let (_, manifest) = dialog.build_manifest().unwrap();
    assert_eq!(manifest.chapters[0].path, "workbooks/BAB_01.xlsx");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn opening_a_version_two_manifest_restores_the_recipe_into_the_panel() {
    let dir = temp_dir("open-v2");
    workbook(&dir, "a.xlsx");
    let custom = super::super::profiles::PubgenProfile {
        id: "custom".into(),
        name: "Karawang Kustom".into(),
        description: String::new(),
        sector: super::super::profiles::ProfileSector::Government,
        geometry: super::super::profiles::ProfileGeometry {
            page_size: "A4".into(),
            facing_pages: false,
            margins_mm: super::super::profiles::MarginsMm { top: 25.0, bottom: 22.0, inside: 21.0, outside: 17.0 },
        },
        ..Default::default()
    };
    let manifest_path = dir.join("pubgen_project.json");
    std::fs::write(
        &manifest_path,
        serde_json::json!({
            "version": 2,
            "publicationTitle": "Kustom",
            "chapters": [{"chapter": 1, "path": "a.xlsx"}],
            "profileData": custom,
            "generateSettings": {"tableStyle": 5, "hfFooterSingle": "Kabupaten Karawang"},
        })
        .to_string(),
    )
    .unwrap();

    let ctx = egui::Context::default();
    let mut app = app();
    app.egui_ctx = Some(ctx.clone());
    open_project(&mut app, &serde_json::json!({"path": manifest_path.to_string_lossy()})).unwrap();
    crate::dock::pubgen::with_state(&ctx, |st| {
        assert_eq!(st.active_profile_id, "custom");
        assert_eq!(st.profile_custom.as_ref().map(|p| p.name.as_str()), Some("Karawang Kustom"), "the custom profile is restored");
        assert_eq!(st.card2_style, 5, "the saved generation settings are restored");
        assert_eq!(st.hf_footer_single, "Kabupaten Karawang");
    });
    std::fs::remove_dir_all(&dir).ok();
}
