//! End-to-end checks of the `build` and `catalog` commands: exit codes, artifacts and the report.
//!
//! These drive the real binary, so they prove what a caller sees, not what the functions return.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A scratch directory that is not shared with another test run.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pubgen-cli-it-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch directory");
    dir
}

/// The committed BRS sample, which has two real preflight errors in it.
fn brs_sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plan/pubgen/samples/brs/Perkembangan Nilai Tukar Petani.pubgen")
}

/// Runs `pubgen-cli build <project> --out <dir> --json` and returns (exit code, parsed stdout).
fn build(project: &Path, out: &Path, extra: &[&str]) -> (i32, serde_json::Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_pgs-cli"))
        .arg("build")
        .arg(project)
        .arg("--out")
        .arg(out)
        .arg("--json")
        .args(extra)
        .output()
        .expect("run pubgen-cli");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let report = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout is not the report JSON: {e}\nstderr: {}", String::from_utf8_lossy(&output.stderr)));
    (output.status.code().unwrap_or(-1), report)
}

/// Self-contained container that deterministically triggers a real preflight error
/// (`overset` on the unthreaded cover frame, naming both `page` and `item`) on every OS.
fn preflight_error_fixture(dir: &Path, name: &str) -> PathBuf {
    let project = dir.join(format!("{name}.pubgen"));
    let content = pubgen_core::container::ProjectContent::default();
    let card = pubgen_core::workspace::PublicationCard {
        id: "COV".into(),
        kind: pubgen_core::workspace::CardKind::Cover,
        scope: pubgen_core::workspace::CardScope::NewPage,
        source: None,
        card_source: None,
        title: "Cover".into(),
        settings: Default::default(),
    };
    let metadata = pubgen_core::workspace::PublicationMetadata {
        profile_id: "bps_brs".into(),
        layout: pubgen_core::workspace::PageLayout::Single,
        language: pubgen_core::workspace::Language::Id,
        title: "Overfull ".repeat(1500),
        title_en: None,
        cards: vec![card],
        extra: Default::default(),
    };
    let manifest = pubgen_core::workspace::ProjectManifest {
        format_version: pubgen_core::workspace::PUBGEN_FORMAT_VERSION,
        name: "Preflight Error Fixture".into(),
        template: false,
        slots: Vec::new(),
        catalog: None,
    };
    pubgen_core::save_pubgen(
        &project,
        &manifest,
        &metadata,
        &pubgen_core::workspace::Glossary::default(),
        &pubgen_core::translation::TranslationMemory::default(),
        &content,
    )
    .expect("write preflight fixture");
    project
}

#[test]
fn a_build_with_preflight_errors_exits_2_and_still_names_them_in_the_report() {
    let out = scratch("errors");
    let project = preflight_error_fixture(&out, "overset-err");
    let (code, report) = build(&project, &out, &[]);
    assert_eq!(code, 2, "preflight errors are a non-zero exit: {report}");
    assert_eq!(report["status"], "failed");
    let errors = report["errors"].as_array().expect("errors");
    assert!(!errors.is_empty(), "the report names the errors: {report}");
    // W2.2/A2.4: a finding has to say where it is, not only what it is.
    let first = errors[0].as_str().unwrap_or_default();
    assert!(first.contains("page "), "the error names its page: {first}");
    assert!(first.contains("item "), "the error names the item the engine blamed: {first}");
    // The artifacts are still written: the report has to point at something to fix.
    let pdf = report["outputs"]["pdf"].as_str().expect("pdf path");
    assert!(Path::new(pdf).is_file(), "{pdf} exists");
    assert!(report["pages"].as_u64().is_some_and(|p| p > 0), "pages: {report}");
}

#[test]
fn allow_preflight_errors_makes_the_same_build_exit_0() {
    let out = scratch("allow");
    let project = preflight_error_fixture(&out, "overset-allow");
    let (code, report) = build(&project, &out, &["--allow-preflight-errors"]);
    assert_eq!(code, 0, "{report}");
    assert_eq!(report["status"], "failed", "the status still says what is wrong");
}

// W2.2/A2.4: the two defects that acceptance names — an empty `Sumber` note and a duplicated
// table number — are pubgen *warnings*, so the build passes and only `--strict` refuses it. The
// fixture is warnings-only (one chart diagnostic, no preflight error), which is exactly the case
// the non-strict gate must let through.
#[test]
fn strict_refuses_a_warnings_only_build_that_the_plain_build_accepts() {
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/pubgen-compile/tests/it/fixtures/brs-mini/brs-mini.pubgen");
    let (code, report) = build(&project, &scratch("strict-plain"), &[]);
    assert_eq!(code, 0, "warnings alone do not fail a build: {report}");
    assert_eq!(report["status"], "partial", "the report still says it is not finished: {report}");

    let output = Command::new(env!("CARGO_BIN_EXE_pgs-cli"))
        .args(["build", project.to_str().expect("utf-8 path"), "--out"])
        .arg(scratch("strict-strict"))
        .arg("--strict")
        .output()
        .expect("run pubgen-cli");
    assert_eq!(output.status.code(), Some(2), "strict refuses it: {}", String::from_utf8_lossy(&output.stderr));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("warning:") && (stderr.contains("C1") || stderr.contains("chart") || stderr.contains("preflight")),
        "stderr names the warning: {stderr}"
    );
}

#[test]
fn an_unknown_option_is_refused_before_anything_is_written() {
    let out = scratch("bad-option");
    let output = Command::new(env!("CARGO_BIN_EXE_pgs-cli"))
        .args(["build", brs_sample().to_str().expect("utf-8 path"), "--out"])
        .arg(&out)
        .arg("--not-an-option")
        .output()
        .expect("run pubgen-cli");
    assert_eq!(output.status.code(), Some(1));
    assert!(!out.join("Perkembangan Nilai Tukar Petani.pdf").exists(), "nothing is written");
}

// W4.3/A4.2: a project missing its own asset is a named finding, a non-zero exit and no PDF.
#[test]
fn a_build_missing_its_asset_exits_2_and_writes_no_pdf() {
    let dir = scratch("missing-asset");
    let project = dir.join("hilang.pubgen");
    let content = pubgen_core::container::ProjectContent::default();
    let card = pubgen_core::workspace::PublicationCard {
        id: "IMG1".into(),
        kind: pubgen_core::workspace::CardKind::Image,
        scope: pubgen_core::workspace::CardScope::NewObject,
        source: Some("assets/hilang.png".into()),
        card_source: None,
        title: "Gambar 1".into(),
        settings: Default::default(),
    };
    let metadata = pubgen_core::workspace::PublicationMetadata {
        profile_id: "bps_brs".into(),
        layout: pubgen_core::workspace::PageLayout::Double,
        language: pubgen_core::workspace::Language::Id,
        title: "Hilang".into(),
        title_en: None,
        cards: vec![card],
        extra: Default::default(),
    };
    let manifest = pubgen_core::workspace::ProjectManifest {
        format_version: pubgen_core::workspace::PUBGEN_FORMAT_VERSION,
        name: "Hilang".into(),
        template: false,
        slots: Vec::new(),
        catalog: None,
    };
    let glossary = pubgen_core::workspace::Glossary::default();
    pubgen_core::save_pubgen(&project, &manifest, &metadata, &glossary, &pubgen_core::translation::TranslationMemory::default(), &content)
        .expect("write the fault container");

    let out = dir.join("dist");
    let (code, report) = build(&project, &out, &[]);
    assert_eq!(code, 2, "an incomplete publication is a non-zero exit: {report}");
    assert_eq!(report["status"], "failed");
    assert!(report["outputs"]["pdf"].is_null(), "no PDF is written: {report}");
    let diagnostics = report["diagnostics"].as_array().expect("diagnostics");
    let fault = diagnostics.iter().find(|item| item["code"] == "input.missing").unwrap_or_else(|| panic!("no input.missing finding: {report}"));
    assert_eq!(fault["card"], "IMG1", "the finding names the card: {report}");
    let errors = report["errors"].as_array().expect("errors");
    assert!(errors.iter().any(|error| error.as_str().is_some_and(|text| text.contains("export skipped"))), "the errors say why: {report}");
}

// ---- M3 W3.4: the catalog mapping is imported once, from the CSV that names the columns ----

/// The catalog CSV fixture written into the test's scratch folder.
fn catalog_csv(dir: &Path) -> PathBuf {
    let path = dir.join("ntp202610_catalog.csv");
    std::fs::write(
        &path,
        concat!(
            "type,number,title,file\n",
            "Ulasan,01,,U1.rtf\n",
            "Gambar,1,\"Gambar 1 Perkembangan Indeks Harga di Terima, Indeks Harga di Bayar dan Nilai Tukar Petani\",C1.csv\n",
            "Ulasan,02,,U2.rtf\n",
            "Tabel,1,\"Indeks Harga Diterima Petani, Indeks Harga Dibayar Petani per Subkelompok \n",
            "Pengeluaran serta Perubahannya (2018=100)\",T1\n",
            "Ulasan,04,,U4.rtf\n",
            "Tabel,2,Nilai Tukar Petani (NTP) Provinsi Jawa Barat per Subsektor Pertanian serta Perubahannya (2018=100),T2\n",
            "Ulasan,45,,U4.5.rtf\n",
            "Tabel,3,Perbandingan NTP Enam Provinsi di Pulau Jawa dan Nasional (2018=100),T3\n",
            "Ulasan,05,,U5.rtf\n",
            "Tabel,4,Nilai Tukar Usaha Petani per Subsektor dan Persentase Perubahannya (2018=100),T4\n",
            "Ulasan,06,,U6.rtf\n",
            "Image,01,,G1.png",
        ),
    )
    .expect("write catalog csv fixture");
    path
}

/// A writable copy of the BRS container, so a test can import into it.
fn container_copy(dir: &Path) -> PathBuf {
    let dest = dir.join("brs.pubgen");
    std::fs::copy(brs_sample(), &dest).expect("copy the sample container");
    dest
}

fn entries(path: &Path) -> Vec<String> {
    let file = std::fs::File::open(path).expect("container");
    let mut archive = zip::ZipArchive::new(file).expect("zip reader");
    (0..archive.len()).map(|i| archive.by_index(i).expect("entry").name().expect("entry name").to_string()).collect()
}

#[test]
fn catalog_derives_the_mapping_writes_it_and_keeps_every_entry() {
    let dir = scratch("catalog-write");
    let project = container_copy(&dir);
    let before = entries(&project);
    let output = Command::new(env!("CARGO_BIN_EXE_pgs-cli"))
        .arg("catalog")
        .arg(&project)
        .arg("--catalog")
        .arg(catalog_csv(&dir))
        .arg("--write")
        .arg("--force")
        .arg("--json")
        .output()
        .expect("run pubgen-cli");
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let report: serde_json::Value = serde_json::from_str(String::from_utf8_lossy(&output.stdout).trim()).expect("mapping JSON");
    assert_eq!(report["written"], true, "{report}");
    // The legacy header row names its columns, so the roles must come back by name, never by index.
    assert_eq!(report["mapping"]["file"], "file", "{report}");
    assert_eq!(report["mapping"]["kind"], "type", "{report}");
    // A monoglot catalog has no bilingual or template column: the report says so instead of guessing.
    let unresolved: Vec<&str> = report["unresolved"].as_array().expect("unresolved").iter().filter_map(|v| v.as_str()).collect();
    assert!(unresolved.contains(&"title_en"), "{unresolved:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("required column(s) are not in"), "the run says which roles are missing");
    // The mapping is in the container now.
    let opened = pubgen_core::open_pubgen(&project).expect("reopen the container");
    assert_eq!(opened.manifest.catalog.as_ref().and_then(|m| m.get(pubgen_core::CatalogRole::File)), Some("file"));
    // The writer models `text/`, not the legacy `md/` mirror the old packages carried, so --force is
    // what let the rewrite happen and the report has to name what it cost.
    let dropped: Vec<&str> = report["dropped"].as_array().expect("dropped").iter().filter_map(|v| v.as_str()).collect();
    assert!(dropped.contains(&"md/POINT.md"), "the report names the entries the rewrite dropped: {dropped:?}");
    assert!(dropped.iter().all(|name| name.starts_with("md/")), "only the legacy mirrors go: {dropped:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("dropped"), "the run says it dropped something");
    let after = entries(&project);
    for name in &before {
        if dropped.contains(&name.as_str()) {
            continue;
        }
        assert!(after.contains(name), "{name} survived the rewrite: {after:?}");
    }
    assert!(after.contains(&"text/POINT.md".to_string()), "the modelled copy survives: {after:?}");
    // The write normalises the container: the `md/` mirrors become `text/`, and `save_pubgen` always
    // writes a translation memory even when the container had none. Any other new entry would mean
    // the reader and the writer disagree about what a container holds.
    let added: Vec<&String> = after.iter().filter(|name| !before.contains(name)).collect();
    assert!(
        added.iter().all(|name| name.as_str() == "translation_memory.json" || name.starts_with("text/")),
        "unexpected entries after the rewrite: {added:?}"
    );
}

#[test]
fn catalog_without_write_leaves_the_container_untouched() {
    let dir = scratch("catalog-read");
    let project = container_copy(&dir);
    let before = entries(&project);
    let before_len = std::fs::metadata(&project).expect("metadata").len();
    let output = Command::new(env!("CARGO_BIN_EXE_pgs-cli"))
        .arg("catalog")
        .arg(&project)
        .arg("--catalog")
        .arg(catalog_csv(&dir))
        .output()
        .expect("run pubgen-cli");
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("kind") && stdout.contains("file"), "the derived mapping is printed: {stdout}");
    assert!(pubgen_core::open_pubgen(&project).expect("reopen").manifest.catalog.is_none(), "reading must not write");
    assert_eq!(entries(&project), before);
    assert_eq!(std::fs::metadata(&project).expect("metadata").len(), before_len);
}

#[test]
fn catalog_without_the_flag_is_refused_before_anything_happens() {
    let dir = scratch("catalog-no-flag");
    let project = container_copy(&dir);
    let output = Command::new(env!("CARGO_BIN_EXE_pgs-cli")).arg("catalog").arg(&project).output().expect("run pubgen-cli");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--catalog"), "the refusal names the missing flag");
    assert!(pubgen_core::open_pubgen(&project).expect("reopen").manifest.catalog.is_none());
}

// W3.4: a rewrite that would drop what the writer does not model must refuse by default, so importing
// a catalog cannot quietly strip a user's project. The BRS sample carries `md/` mirrors of its `text/`
// narratives, which `save_pubgen` does not write back.
#[test]
fn catalog_write_refuses_to_drop_entries_the_writer_does_not_model() {
    let dir = scratch("catalog-refuse");
    let project = container_copy(&dir);
    let before = entries(&project);
    let output = Command::new(env!("CARGO_BIN_EXE_pgs-cli"))
        .arg("catalog")
        .arg(&project)
        .arg("--catalog")
        .arg(catalog_csv(&dir))
        .arg("--write")
        .output()
        .expect("run pubgen-cli");
    assert_eq!(output.status.code(), Some(1), "a lossy rewrite is refused");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("would drop") && stderr.contains("md/POINT.md"), "the refusal names the entries: {stderr}");
    assert_eq!(entries(&project), before, "the container is untouched");
    assert!(pubgen_core::open_pubgen(&project).expect("reopen").manifest.catalog.is_none());
    assert!(!dir.join("brs.pubgen.new").exists(), "the staged rewrite is removed");
}
