//! Headless compiler integration tests: one binary, tests/it/main.rs per AGENTS rule 30.
//!
//! These guard the contract pubgen-cli build relies on: a .pubgen container compiles with no GUI,
//! unsupported cards are reported instead of dropped, and the report serializes.

use std::path::{Path, PathBuf};

use pubgen_compile::{BuildOptions, PrintOptions, build_project, report_to_json};
use pubgen_core::container::ProjectContent;
use pubgen_core::translation::TranslationMemory;
use pubgen_core::workspace::{
    CardKind, CardScope, Glossary, Language, PUBGEN_FORMAT_VERSION, PageLayout, ProjectManifest, PublicationCard, PublicationMetadata,
};
use pubgen_core::{open_pubgen, save_pubgen};

// A scratch directory no other test shares, removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("pubgen-compile-it-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        if let Err(e) = std::fs::create_dir_all(&dir) {
            panic!("cannot create scratch dir {}: {e}", dir.display());
        }
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn card(id: &str, kind: CardKind, scope: CardScope, source: Option<&str>, title: &str) -> PublicationCard {
    PublicationCard {
        id: id.to_string(),
        kind,
        scope,
        source: source.map(str::to_string),
        card_source: None,
        title: title.to_string(),
        settings: Default::default(),
    }
}

// Writes a publication: a cover, a divider, one table from CSV and one chart.
// The chart is the point: the engine has no chart command, so the build must say so.
fn write_sample(dir: &Path) -> PathBuf {
    write_sample_named(dir, "sample")
}

// The same four-card publication under a given file stem. The golden fixture and the
// in-memory tests share it, so the fixture is exactly what the tests above build.
fn write_sample_named(dir: &Path, stem: &str) -> PathBuf {
    let mut content = ProjectContent::default();
    content.csv.push(("T1.csv".into(), b"Wilayah;Nilai\nJawa Barat;72,4\nIndonesia;70,1\n".to_vec()));
    let metadata = PublicationMetadata {
        profile_id: "bps_brs".into(),
        layout: PageLayout::Double,
        language: Language::Id,
        title: "Uji Kompilasi".into(),
        title_en: None,
        cards: vec![
            card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"),
            card("DIV1", CardKind::Divider, CardScope::NewPage, None, "Bab Satu"),
            card("T1", CardKind::Table, CardScope::NewObject, Some("csv/T1.csv"), "Tabel 1"),
            card("C1", CardKind::Chart, CardScope::NewObject, Some("csv/T1.csv"), "Grafik 1"),
        ],
        extra: Default::default(),
    };
    let manifest = ProjectManifest { format_version: PUBGEN_FORMAT_VERSION, name: "Uji Kompilasi".into(), template: false, slots: Vec::new() };
    let path = dir.join(format!("{stem}.pubgen"));
    if let Err(e) = save_pubgen(&path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &content) {
        panic!("cannot write sample container: {e}");
    }
    path
}

// A publication builds with no GUI and writes both artifacts the report names.
#[test]
fn builds_a_publication_and_writes_the_artifacts_it_reports() {
    let scratch = Scratch::new("builds");
    let container = write_sample(scratch.path());
    let options = BuildOptions {
        out_dir: scratch.path().join("dist"),
        export_pdf: true,
        save_document: true,
        strict: false,
        fixed_now: Some(1_700_000_000),
        ..Default::default()
    };

    let report = match build_project(&container, &options) {
        Ok(report) => report,
        Err(e) => panic!("build failed: {e}"),
    };

    assert!(report.pages > 0, "a built publication has pages, got {}", report.pages);
    assert!(!report.chapters.is_empty(), "each divider starts a chapter");
    for artifact in [report.outputs.document.as_deref(), report.outputs.pdf.as_deref()] {
        let Some(artifact) = artifact else { continue };
        let path = Path::new(artifact);
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        assert!(size > 0, "reported artifact {} should exist and hold data", path.display());
    }
}

// The chart card cannot be drawn headlessly; the build must report that, not skip it.
#[test]
fn reports_cards_the_engine_cannot_draw_instead_of_dropping_them() {
    let scratch = Scratch::new("charts");
    let container = write_sample(scratch.path());
    let options = BuildOptions {
        out_dir: scratch.path().join("dist"),
        export_pdf: true,
        save_document: true,
        strict: false,
        fixed_now: None,
        ..Default::default()
    };

    let report = match build_project(&container, &options) {
        Ok(report) => report,
        Err(e) => panic!("build failed: {e}"),
    };

    let mentioned = report.diagnostics.iter().any(|d| d.message.contains("C1"));
    assert!(mentioned, "the chart card C1 must appear in a diagnostic, got {:?}", report.diagnostics);
    assert_ne!(report.status, "success", "a build that could not draw a card must not report plain success");
}

// The report the CLI prints is JSON that parses and carries the page count.
#[test]
fn report_serializes_with_the_fields_the_cli_reads() {
    let scratch = Scratch::new("json");
    let container = write_sample(scratch.path());
    let options = BuildOptions {
        out_dir: scratch.path().join("dist"),
        export_pdf: false,
        save_document: true,
        strict: false,
        fixed_now: None,
        ..Default::default()
    };
    let report = match build_project(&container, &options) {
        Ok(report) => report,
        Err(e) => panic!("build failed: {e}"),
    };

    let json = match report_to_json(&report) {
        Ok(json) => json,
        Err(e) => panic!("report did not serialize: {e}"),
    };
    let value: serde_json::Value = match serde_json::from_str(&json) {
        Ok(value) => value,
        Err(e) => panic!("report is not valid JSON: {e}"),
    };
    assert_eq!(value.get("pages").and_then(|p| p.as_u64()), Some(report.pages as u64));
    assert!(value.get("status").and_then(|s| s.as_str()).is_some());
}

// Every chart or map card must appear in a diagnostic: none may be dropped silently.
fn assert_every_chart_card_is_reported(container: &Path, report: &pubgen_core::CompileReport) {
    let opened = match open_pubgen(container) {
        Ok(opened) => opened,
        Err(e) => panic!("cannot reopen the sample: {e}"),
    };
    let charts = opened.metadata.cards.iter().filter(|c| matches!(c.kind, CardKind::Chart | CardKind::MapChart)).count();
    let reported = report.diagnostics.iter().filter(|d| d.stage.contains("chart")).count();
    assert_eq!(reported, charts, "every chart card must be reported, {reported} of {charts}");
}

// The committed real sample compiles; skipped when the sample is not in the tree.
#[test]
fn builds_the_brs_sample() {
    let container = Path::new("../../plan/pubgen/samples/brs/Perkembangan Nilai Tukar Petani.pubgen");
    if !container.is_file() {
        eprintln!("skipping: {} is not in the tree", container.display());
        return;
    }
    let scratch = Scratch::new("brs");
    let options = BuildOptions {
        out_dir: scratch.path().join("dist"),
        export_pdf: true,
        save_document: true,
        strict: false,
        fixed_now: None,
        ..Default::default()
    };
    let report = match build_project(container, &options) {
        Ok(report) => report,
        Err(e) => panic!("BRS sample failed to build: {e}"),
    };
    assert!(report.pages > 0, "the BRS sample has pages, got {}", report.pages);
    assert_every_chart_card_is_reported(container, &report);
}

// A1.6: the second committed sample. The bilingual container carries dividers, so chapters are real here.
#[test]
fn builds_the_dual_lang_sample() {
    let container = Path::new("../../plan/pubgen/samples/DUAL_LANG/KCDA_KARTIM_2026_translated.pubgen");
    if !container.is_file() {
        eprintln!("skipping: {} is not in the tree", container.display());
        return;
    }
    let scratch = Scratch::new("dual-lang");
    let options = BuildOptions {
        out_dir: scratch.path().join("dist"),
        export_pdf: true,
        save_document: true,
        strict: false,
        fixed_now: None,
        ..Default::default()
    };
    let report = match build_project(container, &options) {
        Ok(report) => report,
        Err(e) => panic!("DUAL_LANG sample failed to build: {e}"),
    };
    assert!(report.pages > 0, "the DUAL_LANG sample has pages, got {}", report.pages);
    // Four divider cards, so four chapters, and each one is inside the document.
    assert!(report.chapters.len() >= 4, "the DUAL_LANG sample has four divider cards, got {} chapters", report.chapters.len());
    let covered: usize = report.chapters.iter().map(|c| c.pages).sum();
    assert!(covered <= report.pages, "chapter pages ({covered}) cannot exceed the document pages ({})", report.pages);
    assert_every_chart_card_is_reported(container, &report);
}

// ---- Golden fixture (W2.5), reproducibility (A2.3), PDF/X (W2.6), profile floor (W2.3) ----

// The committed reduced sample sits beside this test file, so the path does not depend on
// the directory cargo happens to run the test binary from.
fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/fixtures/brs-mini")
}

// A fixture path that fails with a readable message when the fixture was never committed.
fn fixture_container() -> PathBuf {
    let container = fixture_dir().join("brs-mini.pubgen");
    assert!(container.is_file(), "the committed fixture {} is missing", container.display());
    container
}

// Build the fixture with the golden stamp; the caller keeps the scratch dir alive if it needs
// the artifacts, so the reported paths stay readable.
fn build_fixture(scratch: &Scratch, name: &str, print: PrintOptions) -> pubgen_core::CompileReport {
    let options =
        BuildOptions { out_dir: scratch.path().join(name), export_pdf: true, save_document: true, strict: false, fixed_now: Some(0), print };
    match build_project(&fixture_container(), &options) {
        Ok(report) => report,
        Err(e) => panic!("the fixture failed to build: {e}"),
    }
}

// The artifact the report names, read into memory before the scratch dir is dropped.
fn read_artifact(path: Option<&str>) -> Vec<u8> {
    let path = path.unwrap_or_else(|| panic!("the build named no artifact"));
    match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) => panic!("cannot read the artifact {path}: {e}"),
    }
}

// W2.5: the committed fixture still compiles to the same report numbers and the same PDF bytes.
// A layout, chapter or diagnostic drift fails here instead of shipping silently.
#[test]
fn golden_fixture_matches_its_expected_report_and_pdf() {
    let dir = fixture_dir();
    let expected_text = match std::fs::read_to_string(dir.join("expected.json")) {
        Ok(text) => text,
        Err(e) => panic!("cannot read {}: {e}", dir.join("expected.json").display()),
    };
    let expected: serde_json::Value = match serde_json::from_str(&expected_text) {
        Ok(value) => value,
        Err(e) => panic!("expected.json is not JSON: {e}"),
    };
    let number =
        |key: &str| expected.get(key).and_then(serde_json::Value::as_u64).unwrap_or_else(|| panic!("expected.json has no {key}: {expected_text}"));

    let scratch = Scratch::new("golden");
    let report = build_fixture(&scratch, "dist", PrintOptions::default());

    assert_eq!(report.pages as u64, number("pages"), "the golden page count drifted");
    assert_eq!(report.chapters.len() as u64, number("chapters"), "the golden chapter count drifted");
    assert_eq!(report.diagnostics.len() as u64, number("diagnostics"), "the golden diagnostic count drifted");

    let produced = read_artifact(report.outputs.pdf.as_deref());
    let committed = match std::fs::read(dir.join("expected.pdf")) {
        Ok(bytes) => bytes,
        Err(e) => panic!("cannot read expected.pdf: {e}"),
    };
    assert!(produced == committed, "the exported PDF ({} bytes) drifted from the committed expected.pdf ({} bytes)", produced.len(), committed.len());
}

// A2.3: the same fixture and the same fixed stamp build to the same bytes, so a golden PDF is
// a meaningful reference rather than a snapshot of the wall clock.
#[test]
fn two_builds_of_the_fixture_are_byte_identical() {
    let build_pdf = |name: &str| -> Vec<u8> {
        let scratch = Scratch::new(name);
        let report = build_fixture(&scratch, "dist", PrintOptions::default());
        read_artifact(report.outputs.pdf.as_deref())
    };

    let first = build_pdf("repro-a");
    let second = build_pdf("repro-b");
    assert_eq!(first.len(), second.len(), "two reproducible builds differ in size");
    assert!(first == second, "two builds with the same fixed stamp differ ({} bytes each)", first.len());
}

// W2.6: the exported bytes really declare PDF/X-4 and the checker finds no error in them.
// Checker warnings are allowed: a warning is not an invalid file.
#[test]
fn exported_fixture_is_a_valid_pdfx4() {
    let scratch = Scratch::new("pdfx4");
    let report = build_fixture(&scratch, "dist", PrintOptions::default());
    let bytes = read_artifact(report.outputs.pdf.as_deref());

    match designcraft_pdf::pdfx_version(&bytes) {
        Ok(Some(version)) => assert_eq!(version, "PDF/X-4", "the export must declare PDF/X-4"),
        Ok(None) => panic!("the export declares no PDF/X standard"),
        Err(e) => panic!("the export's PDF/X declaration is unreadable: {e}"),
    }

    let issues = designcraft_pdf::check_pdfx4(&bytes);
    let errors: Vec<&String> = issues.iter().filter(|issue| !issue.starts_with("warning: ")).collect();
    assert!(errors.is_empty(), "the export is not PDF/X-4 clean: {errors:?} (all issues: {issues:?})");
}

// W2.3: the resolution floor follows the profile, not a hardcoded 300: a digital build claims
// 150 ppi and still writes its PDF.
#[test]
fn digital_profile_lowers_the_resolution_floor_and_still_builds() {
    assert_eq!(PrintOptions::default().profile(), "print");
    assert_eq!(PrintOptions::default().min_ppi(), 300);
    let digital = PrintOptions { digital: true, ..Default::default() };
    assert_eq!(digital.profile(), "digital");
    assert_eq!(digital.min_ppi(), 150);

    let scratch = Scratch::new("digital");
    let report = build_fixture(&scratch, "dist", digital);

    assert!(report.errors.is_empty(), "the digital profile build reported errors: {:?}", report.errors);
    assert_ne!(report.status, "failed", "the digital profile build must not fail");
    let pdf = read_artifact(report.outputs.pdf.as_deref());
    assert!(!pdf.is_empty(), "the digital profile build wrote an empty PDF");
}

// The first /Key[...] run in the file, as [x0 y0 x1 y1].
fn first_box(bytes: &[u8], key: &str) -> Option<[f64; 4]> {
    let needle = format!("/{key}[").into_bytes();
    let start = bytes.windows(needle.len()).position(|window| window == needle.as_slice())?;
    let rest = &bytes[start + needle.len()..];
    let end = rest.iter().position(|&byte| byte == b']')?;
    let text = std::str::from_utf8(&rest[..end]).ok()?;
    let values: Vec<f64> = text.split_whitespace().filter_map(|value| value.parse().ok()).collect();
    match values.as_slice() {
        [x0, y0, x1, y1] => Some([*x0, *y0, *x1, *y1]),
        _ => None,
    }
}

// A2.2: the boxes nest — trim inside bleed, bleed inside media — and the option's bleed is what
// separates them. PDF boxes are [x0 y0 x1 y1].
#[test]
fn exported_boxes_nest_with_the_bleed() {
    let scratch = Scratch::new("boxes");
    let report = build_fixture(&scratch, "dist", PrintOptions::default());
    let bytes = read_artifact(report.outputs.pdf.as_deref());
    let media = first_box(&bytes, "MediaBox").unwrap_or_else(|| panic!("the export has no MediaBox"));
    let bleed = first_box(&bytes, "BleedBox").unwrap_or_else(|| panic!("the export has no BleedBox"));
    let trim = first_box(&bytes, "TrimBox").unwrap_or_else(|| panic!("the export has no TrimBox"));

    let inside = |inner: [f64; 4], outer: [f64; 4]| inner[0] >= outer[0] && inner[1] >= outer[1] && inner[2] <= outer[2] && inner[3] <= outer[3];
    assert!(inside(trim, bleed), "the trim box {trim:?} is not inside the bleed box {bleed:?}");
    assert!(inside(bleed, media), "the bleed box {bleed:?} is not inside the media box {media:?}");

    // The option's bleed reaches the document once per side, converted from millimetres: the
    // engine applies the value in points, so passing the millimetre number through unchanged
    // would give 3 pt of bleed instead of 8.5 pt. This is the guard for that unit.
    let expected = 2.0 * PrintOptions::default().bleed_pt();
    let tolerance = 0.5;
    let width = (bleed[2] - bleed[0]) - (trim[2] - trim[0]);
    let height = (bleed[3] - bleed[1]) - (trim[3] - trim[1]);
    assert!((width - expected).abs() <= tolerance, "the bleed adds {width:.3} pt across, expected {expected:.3}");
    assert!((height - expected).abs() <= tolerance, "the bleed adds {height:.3} pt down, expected {expected:.3}");
}
