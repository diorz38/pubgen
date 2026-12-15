//! Unit tests for Pubgen publication compiler.

use std::path::{Path, PathBuf};

use super::super::{TocPlan, generate_toc};
use super::dialog::new_project_dialog_for;
use super::job::{CompileJob, JobState, StepOutcome};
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
    m.profile = Some("bps_brs".into());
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

fn catalog(dir: &Path, name: &str, rows: &str) -> PathBuf {
    let path = dir.join(format!("{name}_catalog.csv"));
    std::fs::write(&path, format!("type,number,title,file\n{rows}")).unwrap();
    path
}

/// A two-chapter publication whose chapters read pre-converted catalogs, so the pipeline runs
/// without binary XLSX fixtures.
fn catalog_plan(dir: &Path, chapters: &[(&str, &str)], lists: &[&str]) -> CompilePlan {
    let mut manifest: ProjectManifest = serde_json::from_value(serde_json::json!({
        "publicationTitle": "Test Publication",
        "cover": {"style": 0, "includeInside": false, "includeBack": false},
        "toc": {"lists": lists, "titleBilingual": false},
        "build": {"exportPdf": false},
    }))
    .unwrap();
    manifest.chapters = chapters
        .iter()
        .enumerate()
        .map(|(i, (name, _))| ChapterSpec { chapter: i as u32 + 1, path: workbook(dir, &format!("{name}.xlsx")), title: String::new() })
        .collect();
    let mut plan = CompilePlan::from_manifest(&dir.join("project.json"), manifest).unwrap();
    for (i, (name, rows)) in chapters.iter().enumerate() {
        let catalog = catalog(dir, name, rows);
        plan.chapters.get_mut(i).unwrap().source = ChapterSource::Catalog { catalog, tables: Vec::new() };
    }
    plan
}

fn app() -> DesignApp {
    DesignApp::new(designcraft_engine::Session::new(), crate::Services::default())
}

#[test]
fn compiles_two_catalogs_into_one_numbered_document() {
    let dir = temp_dir("compile");
    let plan = catalog_plan(
        &dir,
        &[
            ("chapter1", "Div,01,Geografi,\nTabel,01.01,Luas Wilayah,\nGrafik,01.02,Kepadatan,\n"),
            ("chapter2", "Div,02,Iklim,\nTabel,02.01,Curah Hujan,\n"),
        ],
        &["contents", "tables"],
    );
    let output = plan.output_document.clone();
    let mut app = app();
    let mut job = CompileJob::new(plan);
    let report = job.run_all(&mut app).unwrap();

    assert!(output.is_file(), "the compiled document is written only on success");
    assert_eq!(report.chapters.len(), 2);
    assert_eq!(report.chapters[0].tables, 1);
    assert_eq!(report.chapters[0].charts, 1);
    assert_eq!(report.warnings.iter().filter(|w| w.contains("narrative")).count(), 1, "chapter 1 has no front matter");

    let active = app.session.active().unwrap();
    let doc = &active.doc;
    let body = job.body_start.unwrap();
    assert!(body > 0);
    assert_eq!(doc.page_name(body), "1", "the body restarts at arabic 1");
    assert!(doc.page_name(body - 1).chars().all(|c| "ivxlcdm".contains(c)), "front matter is roman: {}", doc.page_name(body - 1));
    assert_eq!(doc.tocs.len(), 2);

    assert!(doc.styles.char_style("Running Header").is_some());
    assert!(doc.variable("Running Header").is_some());
    let hf = doc.header_footer.as_ref().unwrap();
    assert!(matches!(hf.scope, designcraft_doc::HfScope::Range { .. }), "body-only running headers: {:?}", hf.scope);
}

#[test]
fn the_second_list_pass_adds_no_pages() {
    let dir = temp_dir("toc-fixed-point");
    let plan =
        catalog_plan(&dir, &[("chapter1", "Div,01,Geografi,\nTabel,01.01,Luas,\nGrafik,01.02,Kepadatan,\n")], &["contents", "tables", "charts"]);
    let mut app = app();
    let mut job = CompileJob::new(plan);
    job.run_all(&mut app).unwrap();

    let pages: Vec<(String, usize)> = job.toc_pages.clone();
    let lists = job.plan.manifest.toc.lists.clone();
    for ((list, page), kind) in pages.iter().zip(lists.iter()) {
        let st = job.toc_state(kind);
        let plan = TocPlan::from_state(&st);
        let (_count, added) = generate_toc(&mut app, &st, *page, &plan, true).unwrap();
        assert_eq!(added, 0, "{list} is stable on a fresh pass");
    }
}

#[test]
fn the_first_chapters_leading_narrative_rows_become_front_matter() {
    let dir = temp_dir("fallback");
    let plan = catalog_plan(&dir, &[("chapter1", "G,Preface,Sambutan,\nUlasan,01,Geografi,\nTabel,01.01,Luas,\n")], &["contents"]);
    let mut app = app();
    let mut job = CompileJob::new(plan);
    job.run_all(&mut app).unwrap();

    assert_eq!(job.front_matter_rows, 2, "the G and Ulasan rows both precede the first table");
    let active = app.session.active().unwrap();
    let text: String = active.doc.stories.values().map(|s| s.text.clone()).collect();
    assert!(text.contains("SAMBUTAN"), "the narrative page is emitted before the body");
    assert!(job.body_start.unwrap() > 2);
}

/// A BRS compile writes the footer preset onto the pages' parent; keeping the back cover on a
/// left page is covered in `covers` and the BRS end-to-end test.
#[test]
fn a_brs_compile_writes_the_footer_onto_the_pages() {
    let dir = temp_dir("brs-diag");
    let mut manifest: ProjectManifest = serde_json::from_value(serde_json::json!({
        "publicationTitle": "BRS Diag",
        "document": {"preset": "A4", "facingPages": true},
        "cover": {"style": 13, "includeInside": false, "includeBack": true},
        "toc": {"lists": []},
        "headerFooter": {"preset": "hf-brs"},
        "build": {"exportPdf": false},
    }))
    .unwrap();
    manifest.chapters = vec![ChapterSpec { chapter: 1, path: workbook(&dir, "chapter1.xlsx"), title: String::new() }];
    let mut plan = CompilePlan::from_manifest(&dir.join("project.json"), manifest).unwrap();
    plan.chapters[0].source = ChapterSource::Catalog {
        catalog: catalog(
            &dir,
            "chapter1",
            "Div,01,Geografi,
Tabel,01.01,Luas,
Grafik,01.02,Kepadatan,
",
        ),
        tables: Vec::new(),
    };
    let mut app = app();
    let mut job = CompileJob::new(plan);
    job.run_all(&mut app).unwrap();
    let active = app.session.active().unwrap();
    let doc = &active.doc;

    let hf = doc.header_footer.as_ref().ok_or("the compile applies the footer preset").unwrap();
    assert_eq!(hf.preset, "hf-brs");
    let text =
        hf.footer_items.left.and_then(|id| doc.item(id)).and_then(|it| it.text_frame()).and_then(|tf| doc.story(tf.story)).map(|s| s.text.clone());
    assert!(text.as_deref().is_some_and(|t| !t.trim().is_empty()), "the left footer carries text: {text:?}");
    let parent = hf.parent.unwrap();
    assert!((0..doc.page_count()).any(|i| doc.page(i).is_some_and(|p| p.parent == Some(parent))), "the footer parent reaches the pages");
}

#[test]
fn a_failed_compile_writes_no_document() {
    let dir = temp_dir("failed");
    let plan = catalog_plan(&dir, &[("chapter1", "")], &[]);
    let output = plan.output_document.clone();
    let mut app = app();
    let mut job = CompileJob::new(plan);
    let error = job.run_all(&mut app).unwrap_err();
    assert!(error.contains("no rows"), "{error}");
    assert!(!output.exists());
    assert!(matches!(job.state, JobState::Failed(_)));
}

#[test]
fn cancelling_before_the_first_step_writes_nothing() {
    let dir = temp_dir("cancel");
    let plan = catalog_plan(&dir, &[("chapter1", "Div,01,Geografi,\n")], &[]);
    let output = plan.output_document.clone();
    let mut app = app();
    let mut job = CompileJob::new(plan);
    job.cancel();
    assert_eq!(job.advance(&mut app), StepOutcome::Cancelled);
    assert!(!output.exists());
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
fn stepwise_and_run_all_produce_the_same_publication() {
    let dir = temp_dir("stepwise");
    let chapters = [("chapter1", "Div,01,Geografi,\nTabel,01.01,Luas,\n"), ("chapter2", "Div,02,Iklim,\nTabel,02.01,Hujan,\n")];
    let mut sync_app = app();
    let sync_report = CompileJob::new(catalog_plan(&dir, &chapters, &["contents", "tables"])).run_all(&mut sync_app).unwrap();

    let mut step_app = app();
    let mut job = CompileJob::new(catalog_plan(&dir, &chapters, &["contents", "tables"]));
    let mut last_done = 0usize;
    let mut total = None;
    loop {
        let (done, steps) = job.progress();
        assert!(done >= last_done, "progress never goes back: {done} after {last_done}");
        assert_eq!(*total.get_or_insert(steps), steps, "the step count never changes");
        last_done = done;
        match job.advance(&mut step_app) {
            StepOutcome::Pending => {}
            StepOutcome::Done => break,
            StepOutcome::Cancelled => panic!("not cancelled"),
            StepOutcome::Failed(e) => panic!("{e}"),
        }
    }

    assert_eq!(job.report().pages, sync_report.pages);
    assert_eq!(job.report().chapters.len(), sync_report.chapters.len());
    assert_eq!(step_app.session.active().unwrap().doc.page_count(), sync_app.session.active().unwrap().doc.page_count());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cancelling_midway_stops_before_the_next_step() {
    let dir = temp_dir("cancel-midway");
    let plan = catalog_plan(&dir, &[("chapter1", "Div,01,Geografi,\nTabel,01.01,Luas,\n")], &["contents"]);
    let output = plan.output_document.clone();
    let mut app = app();
    let mut job = CompileJob::new(plan);
    for _ in 0..3 {
        assert_eq!(job.advance(&mut app), StepOutcome::Pending);
    }
    let pages = app.session.active().unwrap().doc.page_count();
    job.cancel();
    assert_eq!(job.advance(&mut app), StepOutcome::Cancelled);
    assert_eq!(app.session.active().unwrap().doc.page_count(), pages, "cancelling runs no further step");
    assert_eq!(job.state, JobState::Cancelled);
    assert!(!output.exists(), "a cancelled compile saves nothing");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_failed_compile_leaves_the_previous_build_byte_identical() {
    let dir = temp_dir("previous-build");
    let plan = catalog_plan(&dir, &[("chapter1", "")], &[]);
    let output = plan.output_document.clone();
    std::fs::write(&output, b"previous build").unwrap();
    let mut app = app();
    let error = CompileJob::new(plan).run_all(&mut app).unwrap_err();
    assert!(error.contains("no rows"), "{error}");
    assert_eq!(std::fs::read(&output).unwrap(), b"previous build");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_document_open_at_the_output_path_is_refused() {
    let dir = temp_dir("output-open");
    workbook(&dir, "a.xlsx");
    let manifest_path = dir.join("p.json");
    std::fs::write(&manifest_path, r#"{"chapters":[{"chapter":1,"path":"a.xlsx"}]}"#).unwrap();
    let mut app = app();
    app.run("file.new", serde_json::json!({"pages": 1})).unwrap();
    let output = dir.join("p.designcraft");
    app.run("file.saveAs", serde_json::json!({"path": output.to_string_lossy()})).unwrap();

    let error = compile_project(&mut app, &serde_json::json!({"path": manifest_path.to_string_lossy()})).unwrap_err();
    assert!(error.contains("open in a tab"), "{error}");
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
fn the_command_names_a_missing_manifest() {
    let dir = temp_dir("command-missing");
    let mut app = app();
    let path = dir.join("missing.json");
    let error = compile_project(&mut app, &serde_json::json!({"path": path.to_string_lossy()})).unwrap_err();
    assert!(error.contains("missing.json"), "{error}");
    std::fs::remove_dir_all(&dir).ok();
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
fn compiling_a_single_language_manifest_unchecks_dual_language() {
    let dir = temp_dir("compile-bilingual");
    workbook(&dir, "a.xlsx");
    let manifest_path = dir.join("pubgen_project.json");
    std::fs::write(&manifest_path, r#"{"bilingual":false,"chapters":[{"chapter":1,"path":"a.xlsx"}]}"#).unwrap();

    let ctx = egui::Context::default();
    let mut app = app();
    app.egui_ctx = Some(ctx.clone());
    crate::dock::pubgen::with_state(&ctx, |st| st.bilingual_output = true);

    compile_project(&mut app, &serde_json::json!({"path": manifest_path.to_string_lossy(), "sync": false})).unwrap();
    assert!(!crate::dock::pubgen::with_state(&ctx, |st| st.bilingual_output), "the menu follows the manifest's single-language setting");
    std::fs::remove_dir_all(&dir).ok();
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
fn a_version_two_recipe_manifest_drives_geometry_and_generation_flags() {
    let dir = temp_dir("compile-v2-recipe");
    workbook(&dir, "a.xlsx");
    let brs = serde_json::to_value(super::super::profiles::ProfileManager::get_profile("bps_brs")).unwrap();
    let manifest: ProjectManifest = serde_json::from_value(serde_json::json!({
        "version": 2,
        "publicationTitle": "BRS Kabupaten",
        "bilingual": true,
        "chapters": [{"chapter": 1, "path": "a.xlsx", "title": "A"}],
        "profile": "bps_brs",
        "profileData": brs,
        "generateSettings": {"tableStyle": 2},
        "toc": {"lists": []},
    }))
    .unwrap();

    // The embedded profile supplies the geometry when the manifest left the margins at the default.
    let plan = CompilePlan::from_manifest(&dir.join("project.json"), manifest).unwrap();
    assert_eq!(plan.manifest.document.margins_mm.top, 18.0, "the BRS profile's margin is applied from profileData");
    assert!(plan.manifest.document.facing_pages, "BRS prints recto-verso");

    // The compile's panel state follows the profile, then the settings block, then the manifest.
    let job = CompileJob::new(plan);
    let defaults = PubgenState::default();
    assert_eq!(job.base.active_profile_id, "bps_brs", "the embedded profile is the compile's profile");
    assert_eq!(job.base.cover_style, 0, "the manifest's cover style beat the BRS profile's 13");
    assert_eq!(job.base.card2_style, 2, "generateSettings has the final word on the panel fields it names");
    assert_eq!(job.base.hf_style, defaults.hf_style, "settings the block does not name fall back to the panel default");
    assert!(job.base.bilingual_output, "the manifest's bilingual switch stays authoritative");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_version_one_manifest_compiles_exactly_as_before() {
    let dir = temp_dir("compile-v1-compat");
    workbook(&dir, "a.xlsx");
    let manifest: ProjectManifest = serde_json::from_value(serde_json::json!({
        "publicationTitle": "Old File",
        "chapters": [{"chapter": 1, "path": "a.xlsx", "title": "A"}],
        "profile": "bps_brs",
        "toc": {"lists": []},
    }))
    .unwrap();
    assert_eq!(manifest.version, 1);
    let plan = CompilePlan::from_manifest(&dir.join("project.json"), manifest).unwrap();
    let job = CompileJob::new(plan);
    let default = PubgenState::default();
    assert_eq!(job.base.active_profile_id, default.active_profile_id, "a v1 file never applies the profile to the panel state");
    assert_eq!(job.base.card2_style, default.card2_style);
    assert_eq!(job.base.card2_table_footer, default.card2_table_footer);
    assert_eq!(job.base.hf_style, default.hf_style);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_finished_compile_writes_the_page_plan_back_into_the_manifest() {
    let dir = temp_dir("compile-page-plan");
    workbook(&dir, "c1.xlsx");
    let manifest_path = dir.join("project.json");
    std::fs::write(
        &manifest_path,
        r#"{"publicationTitle":"Plan","chapters":[{"chapter":1,"path":"c1.xlsx","title":"Satu"}],
                "cover":{"style":0,"includeInside":false,"includeBack":true},"toc":{"lists":[]}}"#,
    )
    .unwrap();
    let mut plan = CompilePlan::load(&manifest_path).unwrap();
    let catalog = catalog(&dir, "c1", "Tabel,01.01,Suku Bangsa,\nTabel,01.02,Penduduk,\n");
    plan.chapters.get_mut(0).unwrap().source = ChapterSource::Catalog { catalog, tables: Vec::new() };

    let mut app = app();
    let report = CompileJob::new(plan).run_all(&mut app).unwrap();

    let saved: ProjectManifest = serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    assert_eq!(saved.version, 2, "the auto-update stamps the recipe version");
    assert_eq!(saved.page_plan.len(), report.pages, "one entry per page of the document");
    assert_eq!(saved.page_plan[0].kind, "frontCover");
    assert_eq!(saved.page_plan[0].page, 1);
    let table = saved.page_plan.iter().find(|e| e.kind == "table").expect("the catalog's table rows are planned");
    assert_eq!(table.number, "01.01");
    assert_eq!(table.title, "Suku Bangsa");
    assert_eq!(table.chapter, 1);
    assert_eq!(table.source, "c1_catalog.csv", "the plan names the file the rows were read from");
    assert!(saved.page_plan.iter().any(|e| e.kind == "backCover"), "the back cover is planned");
    assert!(saved.page_plan.windows(2).all(|w| w[0].page < w[1].page), "the plan runs page 1 to the last");
    assert_eq!(saved.page_plan.last().map(|e| e.page), Some(report.pages));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn saving_a_project_stamps_the_version_two_recipe() {
    let dir = temp_dir("save-recipe");
    workbook(&dir, "a.xlsx");
    let manifest_path = dir.join("pubgen_project.json");
    std::fs::write(&manifest_path, r#"{"publicationTitle":"Demo","chapters":[{"chapter":1,"path":"a.xlsx"}]}"#).unwrap();

    let ctx = egui::Context::default();
    let mut app = app();
    app.egui_ctx = Some(ctx.clone());
    open_project(&mut app, &serde_json::json!({"path": manifest_path.to_string_lossy()})).unwrap();
    crate::dock::pubgen::with_state(&ctx, |st| {
        st.apply_profile(super::super::profiles::ProfileManager::get_profile("corporate_annual"), true);
        st.card2_placement = 1;
    });

    save_project_to(&mut app, &manifest_path.to_string_lossy()).unwrap();
    let saved: ProjectManifest = serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    assert_eq!(saved.version, 2);
    assert_eq!(saved.profile_data.as_ref().map(|p| p.id.as_str()), Some("corporate_annual"), "the full profile rides along");
    let settings = saved.generate_settings.as_ref().expect("the panel's generation settings are saved");
    assert_eq!(settings.table_style, 3, "the corporate profile's horizontal-rules style");
    assert_eq!(settings.placement, 1);

    // Reopening restores the recipe, including a custom profile's definition.
    let job = CompileJob::new(CompilePlan::load(&manifest_path).unwrap());
    assert_eq!(job.base.card2_style, 3, "the saved recipe drives the next compile");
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
