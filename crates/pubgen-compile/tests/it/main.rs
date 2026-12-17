//! Headless compiler integration tests: one binary, tests/it/main.rs per AGENTS rule 30.
//!
//! These guard the contract pubgen-cli build relies on: a .pubgen container compiles with no GUI,
//! unsupported cards are reported instead of dropped, and the report serializes.

use std::path::{Path, PathBuf};

use pubgen_compile::{BuildOptions, PrintOptions, build_project, report_to_json};
use pubgen_core::charts::parse_chart_spec;
use pubgen_core::container::ProjectContent;
use pubgen_core::csv_matrix::{detect_delimiter, parse_csv_content_with_delim};
use pubgen_core::excel::ExcelSheetData;
use pubgen_core::translation::TranslationMemory;
use pubgen_core::workspace::{
    CardKind, CardScope, CardSource, Glossary, Language, PUBGEN_FORMAT_VERSION, PageLayout, ProjectManifest, PublicationCard, PublicationMetadata,
};
use pubgen_core::{ChartData, ChartSeries, open_pubgen, save_pubgen};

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
    let cards = vec![
        card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"),
        card("DIV1", CardKind::Divider, CardScope::NewPage, None, "Bab Satu"),
        card("T1", CardKind::Table, CardScope::NewObject, Some("csv/T1.csv"), "Tabel 1"),
        card("C1", CardKind::Chart, CardScope::NewObject, Some("csv/T1.csv"), "Grafik 1"),
    ];
    write_publication(dir, stem, cards, vec![("T1.csv".into(), b"Wilayah;Nilai\nJawa Barat;72,4\nIndonesia;70,1\n".to_vec())])
}

// Writes a publication with the given cards and container CSV files; the fault-injection tests use
// it to leave a card's content out on purpose.
fn write_publication(dir: &Path, stem: &str, cards: Vec<PublicationCard>, csv: Vec<(String, Vec<u8>)>) -> PathBuf {
    let mut content = ProjectContent::default();
    for file in csv {
        content.csv.push(file);
    }
    write_publication_content(dir, stem, cards, content)
}

// The same publication, with a container the caller filled itself: a chart payload has no CSV to
// put in it, so the chart tests build their content directly.
fn write_publication_content(dir: &Path, stem: &str, cards: Vec<PublicationCard>, content: ProjectContent) -> PathBuf {
    let metadata = PublicationMetadata {
        profile_id: "bps_brs".into(),
        layout: PageLayout::Double,
        language: Language::Id,
        title: "Uji Kompilasi".into(),
        title_en: None,
        cards,
        extra: Default::default(),
    };
    let manifest =
        ProjectManifest { format_version: PUBGEN_FORMAT_VERSION, name: "Uji Kompilasi".into(), template: false, slots: Vec::new(), catalog: None };
    let path = dir.join(format!("{stem}.pubgen"));
    if let Err(e) = save_pubgen(&path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &content) {
        panic!("cannot write sample container: {e}");
    }
    path
}

// Builds a publication from a container the caller filled, into an export directory of its own so
// two builds of the same cards can be compared.
fn build_publication(scratch: &Scratch, name: &str, cards: Vec<PublicationCard>, content: ProjectContent) -> pubgen_core::CompileReport {
    let container = write_publication_content(scratch.path(), name, cards, content);
    let options = BuildOptions { out_dir: scratch.path().join(format!("dist-{name}")), fixed_now: Some(0), ..Default::default() };
    match build_project(&container, &options) {
        Ok(report) => report,
        Err(e) => panic!("the {name} build failed: {e}"),
    }
}

// A container holding the chart payload under C1, and a csv sheet that is not a chart: the payload
// must win, so a card naming both still draws its chart.
fn chart_content() -> ProjectContent {
    let mut content = sheet_content("Keterangan;Sumber\nData ini bukan grafik\n");
    if let Err(e) = content.put_chart("C1", &chart_data()) {
        panic!("cannot put the chart payload: {e}");
    }
    content
}

// A container whose only chart data is the csv sheet card C1 points at through its source name.
fn sheet_content(csv: &str) -> ProjectContent {
    ProjectContent { csv: vec![("C1.csv".into(), csv.as_bytes().to_vec())], ..ProjectContent::default() }
}

// The payload a chart card draws from: one line series over three categories.
fn chart_data() -> ChartData {
    ChartData {
        archetype: "line".into(),
        title_id: "Grafik 1".into(),
        categories: vec!["Jan".into(), "Feb".into(), "Mar".into()],
        series: vec![ChartSeries { name: "NTP".into(), values: vec![101.5, 102.0, 103.2] }],
        ..Default::default()
    }
}

// A publication builds with no GUI and writes both artifacts the report names.
#[test]
fn builds_a_publication_and_writes_the_artifacts_it_reports() {
    let scratch = Scratch::new("builds");
    let container = write_sample(scratch.path());
    let options = BuildOptions {
        out_dir: scratch.path().join("dist"),
        export_pdf: true,
        export_epub: false,
        export_html: false,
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
        export_epub: false,
        export_html: false,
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

// No GeoJSON map ships in this repository (`assets/pubgen/maps/` is gitignored, and the emitter's
// own map test skips without one), so a map card can only draw from a map the project carries: the
// payload names the file, and the compiler has to point the emitter at the staged copy of it.
#[test]
fn a_map_card_draws_from_the_geojson_the_project_carries() {
    let scratch = Scratch::new("map-asset");
    let mut data = chart_data();
    data.archetype = "map".into();
    data.categories = vec!["CINTAASIH".into(), "MULANGSARI".into()];
    data.series = vec![ChartSeries { name: "NTP".into(), values: vec![101.5, 102.0] }];
    data.map_geojson_id = Some("peta.geojson".into());
    let mut content = ProjectContent { assets: vec![("peta.geojson".into(), box_geojson().into_bytes())], ..ProjectContent::default() };
    if let Err(e) = content.put_chart("M1", &data) {
        panic!("cannot put the map payload: {e}");
    }
    let cards =
        vec![card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"), card("M1", CardKind::MapChart, CardScope::NewObject, None, "Peta 1")];
    let report = build_publication(&scratch, "map-asset", cards, content);
    let complained: Vec<&pubgen_core::DiagnosticItem> = report.diagnostics.iter().filter(|item| item.card.as_deref() == Some("M1")).collect();
    assert!(complained.is_empty(), "the map card draws from the geojson it carries, yet the report holds {complained:?}");
}

// Two village polygons carrying the properties the map reader matches chart categories against.
fn box_geojson() -> String {
    let feature = |name: &str, x: f64| {
        format!(
            r#"{{"type":"Feature","properties":{{"nmdesa":"{name}"}},"geometry":{{"type":"Polygon","coordinates":[[[{x},0.0],[{},0.0],[{},1.0],[{x},1.0],[{x},0.0]]]}}}}"#,
            x + 1.0,
            x + 1.0
        )
    };
    format!(r#"{{"type":"FeatureCollection","name":"Peta Uji","features":[{},{}]}}"#, feature("CINTAASIH", 0.0), feature("MULANGSARI", 2.0))
}

// The report the CLI prints is JSON that parses and carries the page count.
#[test]
fn report_serializes_with_the_fields_the_cli_reads() {
    let scratch = Scratch::new("json");
    let container = write_sample(scratch.path());
    let options = BuildOptions {
        out_dir: scratch.path().join("dist"),
        export_pdf: false,
        export_epub: false,
        export_html: false,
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

// Every chart or map card is either drawn from the payload in the container or reported: none may
// be dropped silently. A card whose payload the container holds is drawn, so it carries no finding;
// the payload key here is the one the compiler uses (an EmbeddedChart reference, else the card id).
fn assert_every_chart_card_is_drawn_or_reported(container: &Path, report: &pubgen_core::CompileReport) {
    let opened = match open_pubgen(container) {
        Ok(opened) => opened,
        Err(e) => panic!("cannot reopen the sample: {e}"),
    };
    let charts: Vec<&PublicationCard> = opened.metadata.cards.iter().filter(|c| matches!(c.kind, CardKind::Chart | CardKind::MapChart)).collect();
    let drawn = charts
        .iter()
        .filter(|card| {
            let key = match card.card_source.as_ref() {
                Some(CardSource::EmbeddedChart(name)) if !name.trim().is_empty() => name.trim().trim_end_matches(".json").to_string(),
                _ => card.id.clone(),
            };
            opened.content.get_chart(&key).ok().flatten().is_some() || sheet_holds_a_chart(&opened.content, card)
        })
        .count();
    let reported = report.diagnostics.iter().filter(|d| d.stage.contains("chart")).count();
    assert_eq!(drawn + reported, charts.len(), "every chart card must be drawn or reported, {drawn} drawn + {reported} reported of {}", charts.len());
}

// True when the card's own csv entry is a chart the parser can draw (a chart_type row, or a table
// it normalises into one): a legacy sheet is a drawable chart exactly like a native payload.
fn sheet_holds_a_chart(content: &ProjectContent, card: &PublicationCard) -> bool {
    if card.kind != CardKind::Chart {
        return false;
    }
    let Some(source) = card.source.as_deref().filter(|s| !s.trim().is_empty()) else {
        return false;
    };
    let name = source.strip_prefix("csv/").unwrap_or(source);
    let Some((_, bytes)) = content.csv.iter().find(|(entry, _)| entry == name) else {
        return false;
    };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let grid = parse_csv_content_with_delim(text, detect_delimiter(text));
    parse_chart_spec(&ExcelSheetData { name: card.id.clone(), grid, merges: Vec::new() }).is_some()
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
        export_epub: false,
        export_html: false,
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
    assert_every_chart_card_is_drawn_or_reported(container, &report);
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
        export_epub: false,
        export_html: false,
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
    assert_every_chart_card_is_drawn_or_reported(container, &report);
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
    let options = BuildOptions {
        out_dir: scratch.path().join(name),
        export_pdf: true,
        export_epub: false,
        export_html: false,
        save_document: true,
        strict: false,
        fixed_now: Some(0),
        print,
        addons_dir: None,
    };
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

    let actual_hash = report.text_hash.as_deref().unwrap_or_else(|| panic!("report must carry textHash"));
    if std::env::var_os("PUBGEN_UPDATE_GOLDEN").is_some() {
        let updated = serde_json::json!({
            "pages": report.pages,
            "chapters": report.chapters.len(),
            "diagnostics": report.diagnostics.len(),
            "textHash": actual_hash,
        });
        let _ = std::fs::write(dir.join("expected.json"), format!("{}\n", serde_json::to_string_pretty(&updated).unwrap_or_default()));
    } else {
        let expected_hash = expected
            .get("textHash")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_else(|| panic!("expected.json has no textHash: {expected_text}"));
        assert_eq!(actual_hash, expected_hash, "the golden textHash drifted");
    }

    // A2.5: the saved .designcraft document reloads cleanly in a fresh engine session with the same page count.
    let doc_path = report.outputs.document.as_deref().unwrap_or_else(|| panic!("fixture build wrote no .designcraft document"));
    let mut reload_host = pubgen_compile::HeadlessHost::new();
    use pubgen_compile::CompileHost as _;
    if let Err(e) = reload_host.run("file.open", serde_json::json!({"path": doc_path})) {
        panic!("reloading saved document {doc_path} failed: {e}");
    }
    let reloaded_pages = reload_host.doc().map(|d| d.doc.page_count()).unwrap_or(0);
    assert_eq!(reloaded_pages, report.pages, "reloaded .designcraft page count drifted");

    let produced = read_artifact(report.outputs.pdf.as_deref());
    if std::env::var_os("PUBGEN_UPDATE_GOLDEN").is_some() {
        let _ = std::fs::write(dir.join("expected.pdf"), &produced);
    }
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

// ---- M2: the print resolution floor bites, the digital profile lets the same image through ----

// A greyscale PNG `side` pixels square declaring `dpi` in its pHYs chunk. The engine sizes a placed
// raster from that declared density, so the file's pixel count is what sets the effective ppi.
fn png_at_dpi(side: u32, dpi: u32) -> Vec<u8> {
    let pixels_per_metre = (dpi as f64 / 0.0254).round() as u32;
    // One filter byte per scanline, then one 8-bit grey sample per pixel.
    let mut raw = Vec::new();
    for _ in 0..side {
        raw.push(0);
        raw.resize(raw.len() + side as usize, 0x80);
    }
    // A zlib stream holding the raw data in one stored (uncompressed) deflate block: the image
    // codecs decode it, and the test needs no encoder dependency this crate does not have.
    let mut zlib = vec![0x78, 0x01, 0x01]; // zlib header, then a final (0x01) stored deflate block
    let len = raw.len() as u16;
    zlib.extend_from_slice(&len.to_le_bytes());
    zlib.extend_from_slice(&(!len).to_le_bytes());
    zlib.extend_from_slice(&raw);
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut ihdr = side.to_be_bytes().to_vec();
    ihdr.extend_from_slice(&side.to_be_bytes());
    ihdr.extend_from_slice(&[8, 0, 0, 0, 0]); // 8-bit greyscale, deflate, no interlace
    png.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    let mut phys = pixels_per_metre.to_be_bytes().to_vec();
    phys.extend_from_slice(&pixels_per_metre.to_be_bytes());
    phys.push(1); // the pHYs unit is the metre
    png.extend_from_slice(&png_chunk(b"pHYs", &phys));
    png.extend_from_slice(&png_chunk(b"IDAT", &zlib));
    png.extend_from_slice(&png_chunk(b"IEND", &[]));
    png
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    // The CRC covers the chunk type and its data, never the length prefix.
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    let mut chunk = (data.len() as u32).to_be_bytes().to_vec();
    chunk.extend_from_slice(&body);
    chunk.extend_from_slice(&crc32(&body).to_be_bytes());
    chunk
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut low, mut high) = (1u32, 0u32);
    for &byte in bytes {
        low = (low + u32::from(byte)) % 65_521;
        high = (high + low) % 65_521;
    }
    (high << 16) | low
}

// The ppi the engine measured, read out of the preflight message it prints.
fn effective_ppi(warning: &str) -> Option<f64> {
    warning.split("effective ").nth(1)?.split_whitespace().next()?.parse().ok()
}

// M2: the resolution floor is the profile's. One image under the print floor must be reported by a
// default build and accepted by a digital one, and both must still write their PDF: a preflight
// resolution finding is not fatal while strict is off.
//
// The engine files it as `severity: "warning", kind: "lowResolution"` (crates/engine/src/cmd/preflight.rs),
// so the report carries it in `warnings` and `errors` stays empty; the report's own channel is what
// this test reads.
#[test]
fn the_print_floor_reports_a_low_resolution_image_the_digital_profile_accepts() {
    let scratch = Scratch::new("resolution-floor");
    // 200 dpi sits inside the window the two floors leave open, so one image separates the profiles.
    const DPI: u32 = 200;
    let cards = || vec![card("IMG1", CardKind::Image, CardScope::NewObject, Some("assets/rendah.png"), "Gambar 1")];
    let content = || ProjectContent { assets: vec![("rendah.png".into(), png_at_dpi(32, DPI))], ..ProjectContent::default() };
    let build = |name: &str, print: PrintOptions| {
        let container = write_publication_content(scratch.path(), name, cards(), content());
        let options = BuildOptions { out_dir: scratch.path().join(format!("dist-{name}")), fixed_now: Some(0), print, ..Default::default() };
        match build_project(&container, &options) {
            Ok(report) => report,
            Err(e) => panic!("the {name} build failed: {e}"),
        }
    };

    let print = PrintOptions::default();
    let digital = PrintOptions { digital: true, ..Default::default() };
    let print_report = build("floor-print", print.clone());
    let digital_report = build("floor-digital", digital.clone());

    let reported: Vec<&String> = print_report.warnings.iter().filter(|warning| warning.contains("lowResolution")).collect();
    assert_eq!(
        reported.len(),
        1,
        "the print build must report the one under-floor image once: {reported:?} (all warnings: {:?})",
        print_report.warnings
    );
    let ppi = effective_ppi(reported[0]).unwrap_or_else(|| panic!("the finding names no ppi: {}", reported[0]));
    assert!((150.0..300.0).contains(&ppi), "the placed image must sit below 300 ppi while the digital floor lets it through, measured {ppi}");
    assert!(ppi < f64::from(print.min_ppi()), "the print floor {} must bite above the measured {ppi} ppi", print.min_ppi());

    assert!(
        ppi >= f64::from(digital.min_ppi()),
        "the measured {ppi} ppi must clear the digital floor {} or no window would separate the profiles",
        digital.min_ppi()
    );
    let accepted: Vec<&String> = digital_report.warnings.iter().filter(|warning| warning.contains("lowResolution")).collect();
    assert!(accepted.is_empty(), "the digital profile (floor {} ppi) must accept {ppi:.0} ppi: {accepted:?}", digital.min_ppi());

    for (name, report) in [("print", &print_report), ("digital", &digital_report)] {
        let pdf = report.outputs.pdf.as_deref().unwrap_or_else(|| panic!("the {name} build must still write its PDF: {:?}", report.errors));
        assert!(Path::new(pdf).is_file(), "the {name} build reported the PDF {pdf}, which is not on disk");
    }
    assert!(print_report.errors.is_empty(), "a low-resolution image is a warning, not a preflight error: {:?}", print_report.errors);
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

// ---- W4.3 fault injection ----
//
// Every finding carries a stable code and, when it is about one card, that card's id, so a caller
// can act on the report without reading prose. A code starting `input.` means the project could
// not supply its own content: the report is written, the document is saved, and no PDF that looks
// finished is handed out (A4.3). `card.*` and `engine.*` are limits of the compiler instead: the
// build continues and the PDF still appears.

// Builds a publication that contains a deliberate fault. A fault build still returns a report:
// a missing asset is not an argument error, it is a finding.
fn fault_build(scratch: &Scratch, name: &str, cards: Vec<PublicationCard>, csv: Vec<(String, Vec<u8>)>) -> pubgen_core::CompileReport {
    let container = write_publication(scratch.path(), name, cards, csv);
    let options = BuildOptions {
        out_dir: scratch.path().join("dist"),
        export_pdf: true,
        export_epub: false,
        export_html: false,
        save_document: true,
        strict: false,
        fixed_now: Some(0),
        ..Default::default()
    };
    match build_project(&container, &options) {
        Ok(report) => report,
        Err(e) => panic!("a fault build must report the fault, not fail outright: {e}"),
    }
}

// The one finding with this code about this card, or a panic naming what the report held instead.
fn finding<'a>(report: &'a pubgen_core::CompileReport, code: &str, card: &str) -> &'a pubgen_core::DiagnosticItem {
    report
        .diagnostics
        .iter()
        .find(|item| item.code == code && item.card.as_deref() == Some(card))
        .unwrap_or_else(|| panic!("the report has no {code} finding for card {card}: {:?}", report.diagnostics))
}

fn pdf_count(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .map(|entries| entries.filter_map(Result::ok).filter(|entry| entry.path().extension().is_some_and(|extension| extension == "pdf")).count())
        .unwrap_or(0)
}

// A missing asset is the project's own fault: named, and no PDF is written for it.
#[test]
fn a_missing_asset_is_named_and_writes_no_pdf() {
    let scratch = Scratch::new("fault-asset");
    let report = fault_build(
        &scratch,
        "asset",
        vec![
            card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"),
            card("IMG1", CardKind::Image, CardScope::NewObject, Some("assets/hilang.png"), "Gambar 1"),
        ],
        Vec::new(),
    );

    let item = finding(&report, "input.missing", "IMG1");
    assert!(item.message.contains("hilang.png"), "the finding must name the missing file: {}", item.message);
    assert_eq!(report.status, "failed", "an incomplete publication is not a success");
    assert!(report.outputs.pdf.is_none(), "no PDF may be written for an incomplete publication");
    let out = scratch.path().join("dist");
    assert_eq!(pdf_count(&out), 0, "the export directory must hold no PDF");
    let document = report.outputs.document.as_deref().unwrap_or_else(|| panic!("the document is still saved so the fault can be inspected"));
    assert!(Path::new(document).is_file(), "the saved document {document} should exist");
    assert!(report.errors.iter().any(|error| error.contains("export skipped")), "the errors must say the PDF was skipped: {:?}", report.errors);
}

// A narrative whose text is not in the container is the same kind of fault.
#[test]
fn a_missing_narrative_is_named_and_writes_no_pdf() {
    let scratch = Scratch::new("fault-narrative");
    let report = fault_build(
        &scratch,
        "narrative",
        vec![
            card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"),
            card("N1", CardKind::Narrative, CardScope::NewObject, Some("text/hilang.rtf"), "Uraian"),
        ],
        Vec::new(),
    );

    let item = finding(&report, "input.missing", "N1");
    assert!(item.message.contains("hilang.rtf"), "the finding must name the missing file: {}", item.message);
    assert!(report.outputs.pdf.is_none(), "no PDF may be written for an incomplete publication");
}

// A table the container holds but that will not parse is a compiler finding: the build continues
// and says which card and why.
#[test]
fn an_empty_table_csv_is_reported_and_the_build_continues() {
    let scratch = Scratch::new("fault-table");
    let report = fault_build(
        &scratch,
        "table",
        vec![
            card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"),
            card("TB1", CardKind::Table, CardScope::NewObject, Some("csv/KOSONG.csv"), "Tabel 1"),
        ],
        vec![("KOSONG.csv".into(), Vec::new())],
    );

    let item = finding(&report, "card.failed", "TB1");
    assert!(item.message.contains("CSV is empty"), "the finding must carry the parse error: {}", item.message);
    assert!(!item.blocks_export(), "a table that will not parse is reported, not fatal");
    assert_ne!(report.status, "success", "a build with a finding is not a plain success");
    assert!(report.outputs.pdf.is_some(), "the rest of the publication still exports");
}

// The engine has no chart command: that is a limitation, reported by code and card, not a fault.
#[test]
fn an_unsupported_chart_is_reported_by_code_and_card() {
    let scratch = Scratch::new("fault-chart");
    let container = write_sample(scratch.path());
    let options = BuildOptions { out_dir: scratch.path().join("dist"), fixed_now: Some(0), ..Default::default() };
    let report = match build_project(&container, &options) {
        Ok(report) => report,
        Err(e) => panic!("the chart build failed: {e}"),
    };

    let item = finding(&report, "engine.chart", "C1");
    assert!(!item.blocks_export(), "a missing chart payload is reported, not fatal");
    assert!(report.outputs.pdf.is_some(), "the publication exports with a chart finding");
}

// ---- W4.4: chart cards are drawn by the UI-free emitter ----

// A chart card whose container holds its payload is drawn, so it reports nothing. The drawn frames
// are the relation that matters: the same publication without the payload exports a smaller PDF.
#[test]
fn a_chart_with_its_payload_is_drawn_and_reports_nothing() {
    let scratch = Scratch::new("chart-drawn");
    let cards = || {
        vec![
            card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"),
            card("C1", CardKind::Chart, CardScope::NewObject, Some("csv/C1.csv"), "Grafik 1"),
        ]
    };
    // The blank build names no payload and no sheet, so nothing is drawn: its page is the control.
    let blank_cards = || {
        vec![card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"), card("C1", CardKind::Chart, CardScope::NewObject, None, "Grafik 1")]
    };
    let drawn = build_publication(&scratch, "drawn", cards(), chart_content());
    let again = build_publication(&scratch, "drawn-again", cards(), chart_content());
    let blank = build_publication(&scratch, "blank", blank_cards(), ProjectContent::default());

    assert!(drawn.diagnostics.is_empty(), "a drawn chart card is not a finding: {:?}", drawn.diagnostics);
    let drawn_pdf = read_artifact(drawn.outputs.pdf.as_deref());
    let blank_pdf = read_artifact(blank.outputs.pdf.as_deref());
    assert!(
        drawn_pdf.len() > blank_pdf.len(),
        "the drawn chart must put content on the page: {} bytes drawn, {} blank",
        drawn_pdf.len(),
        blank_pdf.len()
    );
    assert_eq!(drawn_pdf, read_artifact(again.outputs.pdf.as_deref()), "two builds of the same chart card must be byte identical");
}

// A chart card whose data lives only in a legacy csv sheet is drawn by the same parser the GUI uses,
// so it reports nothing either: the same publication without the sheet exports a smaller PDF.
#[test]
fn a_chart_backed_only_by_a_csv_sheet_is_drawn_and_reports_nothing() {
    let scratch = Scratch::new("chart-sheet");
    let with_sheet = || {
        vec![
            card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"),
            card("C1", CardKind::Chart, CardScope::NewObject, Some("csv/C1.csv"), "Grafik 1"),
        ]
    };
    let without_sheet = || {
        vec![card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"), card("C1", CardKind::Chart, CardScope::NewObject, None, "Grafik 1")]
    };
    let drawn = build_publication(&scratch, "sheet", with_sheet(), sheet_content("type,line\nindeks,Jan,Feb,Mar\nNTP,101.5,102.0,103.2\n"));
    let blank = build_publication(&scratch, "blank", without_sheet(), ProjectContent::default());

    assert!(drawn.diagnostics.is_empty(), "a sheet-backed chart card is not a finding: {:?}", drawn.diagnostics);
    let drawn_pdf = read_artifact(drawn.outputs.pdf.as_deref());
    let blank_pdf = read_artifact(blank.outputs.pdf.as_deref());
    assert!(
        drawn_pdf.len() > blank_pdf.len(),
        "the chart drawn from the sheet must put content on the page: {} bytes drawn, {} blank",
        drawn_pdf.len(),
        blank_pdf.len()
    );
}

// A chart drawn into a print document colours itself with CMYK swatches, so the publication keeps a
// clean CMYK output intent instead of gaining an RGB swatch from its chart.
#[test]
fn a_chart_in_a_print_document_adds_no_rgb_swatch() {
    let scratch = Scratch::new("chart-cmyk");
    let cards = || {
        vec![
            card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"),
            card("C1", CardKind::Chart, CardScope::NewObject, Some("csv/C1.csv"), "Grafik 1"),
        ]
    };
    let blank_cards = || vec![card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul")];
    let drawn = build_publication(&scratch, "cmyk", cards(), sheet_content("type,line\nindeks,Jan,Feb,Mar\nNTP,101.5,102.0,103.2\n"));
    let blank = build_publication(&scratch, "cmyk-blank", blank_cards(), ProjectContent::default());
    assert!(drawn.diagnostics.is_empty(), "the chart is drawn: {:?}", drawn.diagnostics);
    let rgb_warnings = |warnings: &[String]| warnings.iter().filter(|w| w.contains("rgbColor")).count();
    assert_eq!(
        rgb_warnings(&drawn.warnings),
        rgb_warnings(&blank.warnings),
        "drawing the chart must not add an RGB swatch to a print document: {:?}",
        drawn.warnings
    );
}

// A csv that is not a chart - its own chart_type row or a table the parser can normalise - stays a
// finding for its card: the compiler says what is missing instead of drawing an empty chart.
#[test]
fn a_chart_whose_csv_is_not_a_chart_definition_is_reported() {
    let scratch = Scratch::new("chart-sheet-plain");
    let cards = || {
        vec![
            card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"),
            card("C1", CardKind::Chart, CardScope::NewObject, Some("csv/C1.csv"), "Grafik 1"),
        ]
    };
    let report = build_publication(&scratch, "plain", cards(), sheet_content("Keterangan;Sumber\nData ini bukan grafik\n"));
    let item = finding(&report, "engine.chart", "C1");
    assert!(item.message.contains("chart definition"), "the finding says the sheet is not a chart: {}", item.message);
    assert!(report.outputs.pdf.is_some(), "a chart card with no chart stays a finding, not a fatal error");
}

// Nothing to draw stays a finding for the card, and a payload the project cannot supply is its own
// fault: neither chart disappears silently (AGENTS rule 15).
#[test]
fn a_chart_without_a_readable_payload_is_reported_for_its_card() {
    let scratch = Scratch::new("chart-missing");
    let cards = || {
        vec![card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"), card("C1", CardKind::Chart, CardScope::NewObject, None, "Grafik 1")]
    };
    let absent = build_publication(&scratch, "absent", cards(), ProjectContent::default());
    let item = finding(&absent, "engine.chart", "C1");
    assert!(item.message.contains("charts/C1.json"), "the finding names the payload the container should hold: {}", item.message);
    assert!(absent.outputs.pdf.is_some(), "the rest of the publication still exports");

    let mut content = ProjectContent::default();
    content.charts.push(("C1.json".into(), b"{ not a chart".to_vec()));
    let unreadable = build_publication(&scratch, "unreadable", cards(), content);
    let item = finding(&unreadable, "input.missing", "C1");
    assert!(item.blocks_export(), "a payload the project cannot supply stops the finished PDF");

    let mut broken = chart_data();
    broken.series[0].values.pop();
    let mut content = ProjectContent::default();
    if let Err(e) = content.put_chart("C1", &broken) {
        panic!("cannot put the chart payload: {e}");
    }
    let failed = build_publication(&scratch, "failed", cards(), content);
    let item = finding(&failed, "card.failed", "C1");
    assert!(item.message.contains("categories"), "the finding carries the real reason: {}", item.message);
    assert!(failed.outputs.pdf.is_some(), "a chart that cannot be laid out does not stop the publication");
}

// ---- W5.3/W5.4: the same chapters in the channels a reader opens ----

fn channel_options(scratch: &Scratch, name: &str) -> BuildOptions {
    BuildOptions {
        out_dir: scratch.path().join(name),
        export_pdf: true,
        export_epub: true,
        export_html: true,
        save_document: true,
        strict: false,
        fixed_now: Some(0),
        print: PrintOptions::default(),
        addons_dir: None,
    }
}

// `--epub` and `--html` write beside the PDF, and the report names every file it wrote.
#[test]
fn channels_are_written_beside_the_pdf() {
    let scratch = Scratch::new("channels");
    let options = channel_options(&scratch, "dist");
    let report = match build_project(&fixture_container(), &options) {
        Ok(report) => report,
        Err(e) => panic!("the fixture failed to build: {e}"),
    };

    // An EPUB is a zip whose first member is the media type; checking the stored bytes keeps the
    // test free of an unzip dependency.
    let epub = read_artifact(report.outputs.epub.as_deref());
    let epub = epub.as_slice();
    let contains = |haystack: &[u8], needle: &[u8]| haystack.windows(needle.len()).any(|window| window == needle);
    assert!(contains(epub, b"application/epub+zip"), "the EPUB does not declare its media type");
    assert!(contains(epub, b"META-INF/container.xml"), "the EPUB has no container.xml");

    let html = read_artifact(report.outputs.html.as_deref());
    assert!(contains(&html, b"<html"), "the HTML export is not an HTML page");

    assert_ne!(report.status, "failed", "a channel build is not a failure: {:?}", report.errors);
}

// A channel follows the PDF's rule: a publication that cannot supply its own content gets no EPUB
// and no HTML either, and the report says which channel was skipped instead of staying silent.
#[test]
fn channels_are_not_written_for_an_incomplete_publication() {
    let scratch = Scratch::new("channels-incomplete");
    let container = write_publication(
        scratch.path(),
        "channels",
        vec![
            card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"),
            card("IMG1", CardKind::Image, CardScope::NewObject, Some("assets/hilang.png"), "Gambar 1"),
        ],
        Vec::new(),
    );
    let options = channel_options(&scratch, "dist");
    let report = match build_project(&container, &options) {
        Ok(report) => report,
        Err(e) => panic!("a fault build must report the fault, not fail outright: {e}"),
    };

    assert!(report.outputs.epub.is_none(), "no EPUB may be written for an incomplete publication");
    assert!(report.outputs.html.is_none(), "no HTML may be written for an incomplete publication");
    assert!(report.errors.iter().any(|error| error.contains("the EPUB was not written")), "the EPUB skip must be named: {:?}", report.errors);
}

// M1 W1.3: `execute_plan` executes a `CommandPlan` directly against a `CompileHost`.
#[test]
fn execute_plan_builds_cover_divider_and_toc() {
    let mut plan = pubgen_core::CommandPlan::new();
    plan.push(pubgen_core::PublicationOp::CreateCover {
        title: "Publikasi Rencana".into(),
        subtitle: "2026".into(),
        release_no: "01/2026".into(),
        agency: "BPS".into(),
    });
    plan.push(pubgen_core::PublicationOp::CreateDivider { chapter: 1, title: "Bab 01 Pendahuluan".into() });
    plan.push(pubgen_core::PublicationOp::GenerateToc { title: "Daftar Isi".into(), style: "TOC Paragraph".into() });

    let mut host = pubgen_compile::HeadlessHost::new().with_fixed_now(0);
    let outcome = pubgen_compile::execute_plan(&mut host, &plan).unwrap_or_else(|e| panic!("execute_plan failed: {e}"));
    assert!(outcome.pages >= 2, "cover + divider must produce at least 2 pages, got {}", outcome.pages);
    assert_eq!(outcome.chapters.len(), 1);
    assert_eq!(outcome.chapters[0].title, "Bab 01 Pendahuluan");
}

// M3 W3.2: an unknown cover template id surfaces `template.unknown` instead of silently picking style 0.
#[test]
fn unknown_cover_template_reports_template_unknown_diagnostic() {
    let scratch = Scratch::new("unknown-template");
    let mut cov = card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul");
    cov.settings.insert("template".into(), serde_json::json!("nonexistent_template_xyz"));
    let report = build_publication(&scratch, "unknown-tpl", vec![cov], ProjectContent::default());
    assert!(
        report.diagnostics.iter().any(|d| d.code == "template.unknown" && d.card.as_deref() == Some("COV")),
        "expected template.unknown diagnostic for COV, got: {:?}",
        report.diagnostics
    );
}

// M3 A3.1: two builds with reordered catalog columns and matching explicit CatalogMapping produce
// identical page counts and identical textHash.
#[test]
fn reordered_catalog_with_explicit_mapping_yields_identical_pages_and_text_hash() {
    let scratch = Scratch::new("reordered-catalog");
    let mut mapping = pubgen_core::catalog::CatalogMapping::default();
    for (role, col) in [
        (pubgen_core::catalog::CatalogRole::Kind, "type"),
        (pubgen_core::catalog::CatalogRole::Number, "number"),
        (pubgen_core::catalog::CatalogRole::Title, "title"),
        (pubgen_core::catalog::CatalogRole::File, "file"),
        (pubgen_core::catalog::CatalogRole::Template, "template"),
        (pubgen_core::catalog::CatalogRole::TitleEn, "title_en"),
        (pubgen_core::catalog::CatalogRole::FileEn, "file_en"),
        (pubgen_core::catalog::CatalogRole::Note, "note"),
    ] {
        mapping.set(role, col);
    }

    let build_with_catalog = |name: &str, catalog_csv: &[u8]| -> pubgen_core::CompileReport {
        let mut content = ProjectContent::default();
        content.csv.push(("catalog.csv".into(), catalog_csv.to_vec()));
        content.csv.push(("T1.csv".into(), b"Wilayah;Nilai\nJawa Barat;72,4\n".to_vec()));
        let metadata = PublicationMetadata {
            profile_id: "bps_brs".into(),
            layout: PageLayout::Double,
            language: Language::Id,
            title: "Uji Katalog".into(),
            title_en: None,
            cards: vec![
                card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul"),
                card("T1", CardKind::Table, CardScope::NewPage, Some("csv/T1.csv"), "Tabel 1"),
            ],
            extra: Default::default(),
        };
        let manifest = ProjectManifest {
            format_version: PUBGEN_FORMAT_VERSION,
            name: "Uji Katalog".into(),
            template: false,
            slots: Vec::new(),
            catalog: Some(mapping.clone()),
        };
        let path = scratch.path().join(format!("{name}.pubgen"));
        if let Err(e) = save_pubgen(&path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &content) {
            panic!("save_pubgen failed: {e}");
        }
        let options = BuildOptions { out_dir: scratch.path().join(format!("dist-{name}")), fixed_now: Some(0), ..Default::default() };
        build_project(&path, &options).unwrap_or_else(|e| panic!("build {name} failed: {e}"))
    };

    let normal = build_with_catalog("normal", b"type,number,title,file,template,title_en,file_en,note\ntable,1,Tabel 1,csv/T1.csv,,,,\n");
    let shuffled = build_with_catalog("shuffled", b"note,file_en,title_en,template,file,title,number,type\n,,,,csv/T1.csv,Tabel 1,1,table\n");

    assert_eq!(normal.pages, shuffled.pages, "page count must match for reordered catalog");
    assert_eq!(normal.text_hash, shuffled.text_hash, "textHash must match for reordered catalog");
    assert!(normal.diagnostics.is_empty(), "valid mapping must emit no diagnostics: {:?}", normal.diagnostics);
    assert!(shuffled.diagnostics.is_empty(), "shuffled valid mapping must emit no diagnostics: {:?}", shuffled.diagnostics);
}

// M3 A3.2: removing a required role from manifest.catalog surfaces `catalog.missingColumn` in
// CompileReport.diagnostics and blocks PDF export.
#[test]
fn missing_catalog_role_surfaces_catalog_missing_column_in_compile_report() {
    let scratch = Scratch::new("missing-catalog-role");
    let mut mapping = pubgen_core::catalog::CatalogMapping::default();
    mapping.set(pubgen_core::catalog::CatalogRole::Kind, "type");
    // Deliberately omit required roles (file, number, title, etc.).

    let mut content = ProjectContent::default();
    content.csv.push(("catalog.csv".into(), b"type,title\ntable,Tabel 1\n".to_vec()));
    let metadata = PublicationMetadata {
        profile_id: "bps_brs".into(),
        layout: PageLayout::Double,
        language: Language::Id,
        title: "Uji Katalog Hilang".into(),
        title_en: None,
        cards: vec![card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul")],
        extra: Default::default(),
    };
    let manifest = ProjectManifest {
        format_version: PUBGEN_FORMAT_VERSION,
        name: "Uji Katalog Hilang".into(),
        template: false,
        slots: Vec::new(),
        catalog: Some(mapping),
    };
    let path = scratch.path().join("missing-role.pubgen");
    if let Err(e) = save_pubgen(&path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &content) {
        panic!("save_pubgen failed: {e}");
    }
    let options = BuildOptions { out_dir: scratch.path().join("dist"), fixed_now: Some(0), ..Default::default() };
    let report = build_project(&path, &options).unwrap_or_else(|e| panic!("build failed: {e}"));

    assert!(
        report.diagnostics.iter().any(|d| d.code == pubgen_core::catalog::CATALOG_MISSING_COLUMN),
        "expected catalog.missingColumn in CompileReport.diagnostics, got: {:?}",
        report.diagnostics
    );
    assert!(report.outputs.pdf.is_none(), "no PDF should be written when catalog mapping is invalid");
    assert_eq!(report.status, "failed");
}

#[test]
fn numeric_cover_style_overrides_stale_template_in_headless_build() {
    let scratch = Scratch::new("numeric-cover-style");
    let make_build = |cover_style: usize| {
        let mut cov = card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul Uji");
        cov.settings.insert("title".into(), serde_json::json!("Kabupaten Uji Dalam Angka"));
        cov.settings.insert("template".into(), serde_json::json!("003_chevron_medallion.designcraft"));
        cov.settings.insert("cover_style".into(), serde_json::json!(cover_style));

        let cards = vec![
            cov,
            card("DIV1", CardKind::Divider, CardScope::NewPage, None, "Bab Satu"),
            card("T1", CardKind::Table, CardScope::NewObject, Some("csv/T1.csv"), "Tabel 1"),
            card("DIV2", CardKind::Divider, CardScope::NewPage, None, "Bab Dua"),
            card("T2", CardKind::Table, CardScope::NewObject, Some("csv/T1.csv"), "Tabel 2"),
        ];
        let mut content = ProjectContent::default();
        content.csv.push(("T1.csv".into(), b"Wilayah;Nilai\nUji;42\n".to_vec()));
        let metadata = PublicationMetadata {
            profile_id: "bps_dda".into(),
            layout: PageLayout::Double,
            language: Language::Id,
            title: "Kabupaten Uji Dalam Angka".into(),
            title_en: None,
            cards,
            extra: Default::default(),
        };
        let manifest =
            ProjectManifest { format_version: PUBGEN_FORMAT_VERSION, name: format!("style-{cover_style}"), template: false, slots: Vec::new(), catalog: None };
        let path = scratch.path().join(format!("style-{cover_style}.pubgen"));
        save_pubgen(&path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &content)
            .unwrap_or_else(|e| panic!("save_pubgen failed: {e}"));
        let options = BuildOptions { out_dir: scratch.path().join(format!("dist-{cover_style}")), fixed_now: Some(0), ..Default::default() };
        build_project(&path, &options).unwrap_or_else(|e| panic!("build failed: {e}"))
    };

    let rep_3 = make_build(3);
    let rep_11 = make_build(11);
    assert!(!rep_11.diagnostics.iter().any(|d| d.code == "cover.plain" || d.code == "template.unknown"));
    assert_eq!(rep_3.pages, rep_11.pages);
}

#[test]
fn embedded_addon_snapshot_compiles_without_addons_dir_and_honors_two_columns() {
    let scratch = tempfile::tempdir().expect("tempdir");
    let addons_dir = scratch.path().join("Addons");
    let addon_dir = pubgen_core::addon_authoring::scaffold_addon(&pubgen_core::addon_authoring::ScaffoldOptions {
        id: "corp_two_col".into(),
        name: "Corporate Two-Column Report".into(),
        author: "QA".into(),
        note: "Test snapshot portability".into(),
        description: "Two-column corporate report".into(),
        kind: pubgen_core::addon_authoring::AddonKind::Publication,
        out_dir: addons_dir.clone(),
    })
    .expect("scaffold add-on");

    // Flip paragraph_layout.columns to 2 in extensions.json and reload.
    let ext_path = addon_dir.join("extensions.json");
    let mut ext: pubgen_core::addons::AddonProfileExtensions =
        serde_json::from_slice(&std::fs::read(&ext_path).expect("read ext")).expect("parse ext");
    ext.paragraph_layout.as_mut().expect("paragraph_layout").columns = 2;
    std::fs::write(&ext_path, serde_json::to_string_pretty(&ext).expect("serialize ext")).expect("write ext");

    let mut cov = card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul Laporan");
    cov.settings.insert("title".into(), serde_json::json!("Laporan Uji Dua Kolom"));
    let mut r1 = card("R01", CardKind::Narrative, CardScope::NewPage, Some("text/R01.rtf"), "Pendahuluan");
    r1.settings.insert("chapter_id".into(), serde_json::json!("01"));

    let mut content = ProjectContent::default();
    content.text.push((
        "R01.rtf".into(),
        br"{\rtf1\ansi\deff0{\fonttbl{\f0 Lato;}} \f0\fs20 Paragraf pertama pada narasi dua kolom yang cukup panjang untuk menguji pembagian frame.}".to_vec(),
    ));
    content.attach_addon_snapshot(Some(&addons_dir), "corp_two_col");
    assert!(content.addon_snapshot.is_some(), "snapshot must be captured");
    assert!(!content.addon_templates.is_empty(), "cover template must be captured in snapshot");

    let metadata = PublicationMetadata {
        profile_id: "corp_two_col".into(),
        layout: PageLayout::Double,
        language: Language::Id,
        title: "Laporan Uji Dua Kolom".into(),
        title_en: None,
        cards: vec![cov, r1],
        extra: Default::default(),
    };
    let manifest =
        ProjectManifest { format_version: PUBGEN_FORMAT_VERSION, name: "snapshot-portability".into(), template: false, slots: Vec::new(), catalog: None };
    let path = scratch.path().join("portable_addon.pubgen");
    save_pubgen(&path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &content).expect("save_pubgen");

    // Compile with addons_dir = None so the compiler MUST rely on the embedded .pubgen snapshot.
    let options = BuildOptions {
        out_dir: scratch.path().join("out"),
        save_document: true,
        addons_dir: None,
        fixed_now: Some(0),
        ..Default::default()
    };
    let report = build_project(&path, &options).expect("build with snapshot");
    assert!(!report.diagnostics.iter().any(|d| d.code == "profile.missing"), "snapshot must prevent profile.missing: {:?}", report.diagnostics);
    assert!(!report.diagnostics.iter().any(|d| d.code == "cover.plain"), "staged snapshot cover template must apply: {:?}", report.diagnostics);

    let doc_path = report.outputs.document.expect("saved .designcraft");
    let mut session = designcraft_engine::Session::new();
    session.execute("file.open", &serde_json::json!({"path": doc_path})).expect("open .designcraft");
    let has_two_col_frame = session.doc().expect("opened doc").doc.spreads.iter().any(|sp| {
        sp.items.iter().any(|it| match &it.content {
            designcraft_doc::Content::Text(tf) => tf.options.columns == 2,
            _ => false,
        })
    });
    assert!(has_two_col_frame, "paragraph_layout.columns = 2 must create a 2-column text frame");
}

#[test]
fn unknown_external_profile_emits_profile_missing_diagnostic() {
    let scratch = tempfile::tempdir().expect("tempdir");
    let cov = card("COV", CardKind::Cover, CardScope::NewPage, None, "Sampul");
    let metadata = PublicationMetadata {
        profile_id: "nonexistent_external_addon".into(),
        layout: PageLayout::Single,
        language: Language::Id,
        title: "Missing Addon Test".into(),
        title_en: None,
        cards: vec![cov],
        extra: Default::default(),
    };
    let manifest =
        ProjectManifest { format_version: PUBGEN_FORMAT_VERSION, name: "missing-profile".into(), template: false, slots: Vec::new(), catalog: None };
    let path = scratch.path().join("missing_profile.pubgen");
    save_pubgen(&path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &ProjectContent::default()).expect("save_pubgen");

    let report = build_project(&path, &BuildOptions { out_dir: scratch.path().join("out"), addons_dir: None, fixed_now: Some(0), ..Default::default() })
        .expect("build should still finish with warning");
    assert!(
        report.diagnostics.iter().any(|d| d.code == "profile.missing"),
        "missing external profile must emit profile.missing diagnostic: {:?}",
        report.diagnostics
    );
}

#[test]
fn non_bps_corporate_report_addon_acceptance_test() {
    let scratch = tempfile::tempdir().expect("tempdir");
    let work_root = scratch.path().join("work");
    let addon_dir = pubgen_core::addon_authoring::scaffold_addon(&pubgen_core::addon_authoring::ScaffoldOptions {
        id: "corporate_report".into(),
        name: "Corporate Annual Report".into(),
        author: "Corp Publishing".into(),
        note: "Non-BPS acceptance fixture".into(),
        description: "Custom 180x250mm corporate report add-on".into(),
        kind: pubgen_core::addon_authoring::AddonKind::Publication,
        out_dir: work_root,
    })
    .expect("scaffold corporate_report");

    // Customize profile.json: 180x250mm custom page size, HorizontalRulesOnly tables, English nomenclature.
    let prof_path = addon_dir.join("profile.json");
    let mut prof: pubgen_core::profiles::PubgenProfile =
        serde_json::from_slice(&std::fs::read(&prof_path).expect("read prof")).expect("parse prof");
    prof.geometry.page_size = "180x250mm".into();
    prof.geometry.margins_mm = pubgen_core::profiles::MarginsMm { top: 18.0, bottom: 20.0, inside: 22.0, outside: 16.0 };
    prof.structure.front_matter_numbering = "roman_lower".into();
    prof.table_styling.horizontal_rules_only = true;
    prof.table_styling.include_column_number_row = false;
    prof.nomenclature.chapter_prefix = "Chapter".into();
    prof.nomenclature.table_prefix = "Table".into();
    prof.nomenclature.chart_prefix = "Figure".into();
    prof.nomenclature.toc_title = "Table of Contents".into();
    std::fs::write(&prof_path, serde_json::to_string_pretty(&prof).expect("ser prof")).expect("write prof");

    // Customize extensions.json: blank headers before Chapter 1.
    let ext_path = addon_dir.join("extensions.json");
    let mut ext: pubgen_core::addons::AddonProfileExtensions =
        serde_json::from_slice(&std::fs::read(&ext_path).expect("read ext")).expect("parse ext");
    let hf = ext.header_footer.as_mut().expect("hf");
    hf.style = "editorial".into();
    hf.header_single = "{title}".into();
    hf.header_left = "{page}\t{title}".into();
    hf.header_right = "{title}\t{page}".into();
    hf.footer_single = "Annual Report {year}".into();
    hf.footer_left = "Annual Report {year}".into();
    hf.footer_right = "Annual Report {year}".into();
    hf.font_size_pt = Some(7.5);
    hf.blank_before_markers = vec!["Chapter 1".into()];
    if let Some(pl) = ext.paragraph_layout.as_mut() {
        pl.body_size_pt = Some(10.5);
    }
    std::fs::write(&ext_path, serde_json::to_string_pretty(&ext).expect("ser ext")).expect("write ext");

    // Add a custom back-cover template (`templates/covers/000_back.designcraft`).
    pubgen_core::addon_authoring::write_starter_cover_template(
        &addon_dir.join("templates/covers/000_back.designcraft"),
        "Corporate Back Cover",
        "Corp Publishing",
    )
    .expect("write back cover template");

    // Pack, check, and install into an isolated addons_dir.
    let dist_dir = scratch.path().join("dist");
    let packed = pubgen_core::addon_authoring::pack_addon(&addon_dir, &dist_dir, None).expect("pack corporate_report");
    assert!(pubgen_core::addon_authoring::check_addon(&packed.archive_path).expect("check zip").valid);

    let addons_dir = scratch.path().join("Addons");
    std::fs::create_dir_all(&addons_dir).expect("mkdir addons");
    pubgen_core::addons::install_addon_zip(&packed.archive_path, &addons_dir).expect("install corporate_report");

    // Build a project seeded from blueprint.json and populate narrative + table content.
    let mut cov = card("COV", CardKind::Cover, CardScope::NewPage, None, "Annual Cover");
    cov.settings.insert("title".into(), serde_json::json!("Annual Report 2026"));
    cov.settings.insert("year".into(), serde_json::json!("2026"));
    let toc_card = card("TOC", CardKind::Toc, CardScope::NewPage, None, "");
    let mut div = card("DIV_01", CardKind::Divider, CardScope::NewPage, None, "Chapter 1 Financial Overview");
    div.settings.insert("chapter".into(), serde_json::json!("01"));
    let mut r01 = card("R01", CardKind::Narrative, CardScope::NewPage, Some("text/R01.rtf"), "Executive Summary");
    r01.settings.insert("chapter_id".into(), serde_json::json!("01"));
    let mut t01 = card("T01", CardKind::Table, CardScope::NewPage, Some("csv/T01.csv"), "Table 1.1 Key Metrics");
    t01.settings.insert("chapter_id".into(), serde_json::json!("01"));
    let mut bcv = card("BCV", CardKind::Cover, CardScope::NewPage, None, "Back Cover");
    bcv.settings.insert("role".into(), serde_json::json!("back_cover"));

    let mut content = ProjectContent::default();
    content.text.push((
        "R01.rtf".into(),
        br"{\rtf1\ansi\deff0{\fonttbl{\f0 Lato;}} \f0\fs20 Chapter 1 narrative overview for the corporate annual report.}".to_vec(),
    ));
    content.csv.push((
        "T01.csv".into(),
        b"Metric,2025,2026\nRevenue,120.5,148.2\nOperating Margin,18.2,21.4\nSource: Audited Financial Statements\n".to_vec(),
    ));
    let metadata = PublicationMetadata {
        profile_id: "corporate_report".into(),
        layout: PageLayout::Double,
        language: Language::En,
        title: "Annual Report 2026".into(),
        title_en: None,
        cards: vec![cov, toc_card, div, r01, t01, bcv],
        extra: Default::default(),
    };
    let manifest = ProjectManifest {
        format_version: PUBGEN_FORMAT_VERSION,
        name: "corporate-acceptance".into(),
        template: false,
        slots: Vec::new(),
        catalog: None,
    };
    let proj_path = scratch.path().join("corporate.pubgen");
    save_pubgen(&proj_path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &content).expect("save pubgen");

    let report = build_project(
        &proj_path,
        &BuildOptions {
            out_dir: scratch.path().join("out"),
            export_pdf: true,
            save_document: true,
            addons_dir: Some(addons_dir),
            fixed_now: Some(0),
            ..Default::default()
        },
    )
    .expect("build corporate_report");

    assert!(report.errors.is_empty(), "expected zero errors: {:?}", report.errors);
    assert!(!report.diagnostics.iter().any(|d| matches!(d.code.as_str(), "profile.missing" | "cover.plain" | "template.unknown")), "{:?}", report.diagnostics);
    assert!(Path::new(report.outputs.pdf.as_deref().expect("pdf output")).is_file());

    let doc_path = report.outputs.document.expect("saved .designcraft");
    let mut session = designcraft_engine::Session::new();
    session.execute("file.open", &serde_json::json!({"path": doc_path})).expect("open .designcraft");
    let doc = &session.doc().expect("opened doc").doc;
    let body_pg = doc.page(1).expect("TOC / body page 1");
    let expected_w = 180.0_f64 * 72.0 / 25.4;
    let expected_h = 250.0_f64 * 72.0 / 25.4;
    assert!((body_pg.bounds().width() - expected_w).abs() < 1.0, "custom 180mm width: {}", body_pg.bounds().width());
    assert!((body_pg.bounds().height() - expected_h).abs() < 1.0, "custom 250mm height: {}", body_pg.bounds().height());
    // TOC page (before Chapter 1 marker) must have parent = None due to blank_before_markers.
    assert!(doc.page(1).expect("toc page").parent.is_none(), "front page before `Chapter 1` marker must have no HF master");
    // Body chapter page (after `Chapter 1` marker, before back cover) must have a running HF master.
    let body_has_master = (2..doc.page_count().saturating_sub(1)).any(|idx| doc.page(idx).is_some_and(|pg| pg.parent.is_some()));
    assert!(body_has_master, "body pages matching `Chapter 1` must receive running header/footer master");
    // Verify themes.json colors & HF font_size_pt (7.5pt) reached the HF master.
    let hf_spec = doc.header_footer.as_ref().expect("header_footer");
    assert_eq!(hf_spec.colors.primary, "#003B73", "HF primary must come from themes.json");
    let parent_idx = doc.parent_index(hf_spec.parent.expect("hf parent")).expect("parent spread");
    let hf_has_size = doc.parents[parent_idx].items.iter().any(|it| match &it.content {
        designcraft_doc::Content::Text(tf) => doc
            .story(tf.story)
            .is_some_and(|st| st.chars.iter().any(|r| r.format.over.size.is_some_and(|sz| (sz - 7.5).abs() < 0.05))),
        _ => false,
    });
    assert!(hf_has_size, "HF master story must use hf.font_size_pt = 7.5");
    // Verify chapter narrative received paragraph_layout.body_size_pt (10.5pt) and TOC used nomenclature.toc_title.
    let narrative_has_10_5 = doc.stories.values().any(|st| {
        st.text.contains("Chapter 1 narrative overview")
            && st.chars.iter().any(|r| r.format.over.size.is_some_and(|sz| (sz - 10.5).abs() < 0.05))
    });
    assert!(narrative_has_10_5, "chapter narrative story must apply paragraph_layout.body_size_pt = 10.5");
    assert!(
        doc.stories.values().any(|st| st.text.contains("Table of Contents")),
        "blank TOC title must fall back to nomenclature.toc_title"
    );
}

#[test]
fn addon_chart_theme_and_bundled_geojson_map_compile() {
    let scratch = tempfile::tempdir().expect("tempdir");
    let work_root = scratch.path().join("work");
    let addon_dir = pubgen_core::addon_authoring::scaffold_addon(&pubgen_core::addon_authoring::ScaffoldOptions {
        id: "corp_visual".into(),
        name: "Corporate Visuals".into(),
        author: "Corp Studio".into(),
        note: "Theme swatches + GeoJSON test".into(),
        description: "Tests chart theme palette and bundled GeoJSON map".into(),
        kind: pubgen_core::addon_authoring::AddonKind::Publication,
        out_dir: work_root,
    })
    .expect("scaffold corp_visual");

    // Set distinctive chart theme colors in themes.json (emerald primary #228833 + coral accent #EE6677)
    // and bundle a regional GeoJSON map in maps/corp_zone.geojson.
    let themes = vec![pubgen_core::addons::AddonThemePreset {
        name: "Emerald Zone".into(),
        primary: "#228833".into(),
        accent: "#EE6677".into(),
        dark: "#112233".into(),
    }];
    std::fs::write(addon_dir.join("themes.json"), serde_json::to_string_pretty(&themes).unwrap()).unwrap();

    let maps_dir = addon_dir.join("maps");
    std::fs::create_dir_all(&maps_dir).unwrap();
    let sample_geo = serde_json::json!({
        "type": "FeatureCollection",
        "features": [
            {
                "type": "Feature",
                "properties": { "NAMOBJ": "Zone A" },
                "geometry": { "type": "Polygon", "coordinates": [[[106.8, -6.2], [106.9, -6.2], [106.9, -6.1], [106.8, -6.1], [106.8, -6.2]]] }
            },
            {
                "type": "Feature",
                "properties": { "NAMOBJ": "Zone B" },
                "geometry": { "type": "Polygon", "coordinates": [[[106.9, -6.2], [107.0, -6.2], [107.0, -6.1], [106.9, -6.1], [106.9, -6.2]]] }
            }
        ]
    });
    std::fs::write(maps_dir.join("corp_zone.geojson"), serde_json::to_string_pretty(&sample_geo).unwrap()).unwrap();
    let mut man: pubgen_core::addons::AddonManifest =
        serde_json::from_slice(&std::fs::read(addon_dir.join("addon.json")).unwrap()).unwrap();
    man.maps_dir = Some("maps".into());
    std::fs::write(addon_dir.join("addon.json"), serde_json::to_string_pretty(&man).unwrap()).unwrap();

    let dist_dir = scratch.path().join("dist");
    let packed = pubgen_core::addon_authoring::pack_addon(&addon_dir, &dist_dir, None).expect("pack");
    let addons_dir = scratch.path().join("Addons");
    std::fs::create_dir_all(&addons_dir).unwrap();
    pubgen_core::addons::install_addon_zip(&packed.archive_path, &addons_dir).expect("install");

    let cov = card("COV", CardKind::Cover, CardScope::NewPage, None, "Visual Report");
    let ch1 = card("G01", CardKind::Chart, CardScope::NewPage, None, "Revenue vs Cost");
    let m01 = card("M01", CardKind::MapChart, CardScope::NewPage, None, "Regional Zones");

    let mut content = ProjectContent::default();
    let chart_data = pubgen_core::ChartData {
        archetype: "bar_clustered".into(),
        title_id: "Revenue vs Cost".into(),
        categories: vec!["Q1".into(), "Q2".into()],
        series: vec![
            pubgen_core::ChartSeries { name: "Revenue".into(), values: vec![10.0, 20.0] },
            pubgen_core::ChartSeries { name: "Cost".into(), values: vec![5.0, 8.0] },
        ],
        ..Default::default()
    };
    content.charts.push(("G01.json".into(), serde_json::to_vec(&chart_data).unwrap()));

    let map_data = pubgen_core::ChartData {
        archetype: "map".into(),
        title_id: "Regional Zones".into(),
        categories: vec!["Zone A".into(), "Zone B".into()],
        series: vec![pubgen_core::ChartSeries { name: "Score".into(), values: vec![40.0, 80.0] }],
        map_geojson_id: Some("corp_zone".into()),
        ..Default::default()
    };
    content.charts.push(("M01.json".into(), serde_json::to_vec(&map_data).unwrap()));

    let metadata = PublicationMetadata {
        profile_id: "corp_visual".into(),
        layout: PageLayout::Single,
        language: Language::En,
        title: "Visual Report".into(),
        title_en: None,
        cards: vec![cov, ch1, m01],
        extra: Default::default(),
    };
    let manifest = ProjectManifest {
        format_version: PUBGEN_FORMAT_VERSION,
        name: "corp-visual".into(),
        template: false,
        slots: Vec::new(),
        catalog: None,
    };
    let proj_path = scratch.path().join("visual.pubgen");
    save_pubgen(&proj_path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &content).expect("save");

    let report = build_project(
        &proj_path,
        &BuildOptions {
            out_dir: scratch.path().join("out"),
            export_pdf: true,
            save_document: true,
            addons_dir: Some(addons_dir),
            fixed_now: Some(0),
            ..Default::default()
        },
    )
    .expect("build");

    assert!(report.errors.is_empty(), "errors: {:?}", report.errors);
    assert!(
        !report.diagnostics.iter().any(|d| d.code.starts_with("engine.") || d.code == "card.failed"),
        "chart and bundled geojson map must draw without warnings/diagnostics: {:?}",
        report.diagnostics
    );

    let doc_path = report.outputs.document.expect("saved .designcraft");
    let mut session = designcraft_engine::Session::new();
    session.execute("file.open", &serde_json::json!({"path": doc_path})).expect("open .designcraft");
    let doc = &session.doc().expect("opened doc").doc;
    let has_theme_swatch = doc.swatches.iter().any(|s| s.name.to_ascii_uppercase().contains("228833"));
    assert!(has_theme_swatch, "chart series must materialize add-on theme color #228833 swatch");
}
