//! End-to-end checks of the `build` command: exit codes and the report it prints.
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

#[test]
fn a_build_with_preflight_errors_exits_2_and_still_names_them_in_the_report() {
    let out = scratch("errors");
    let (code, report) = build(&brs_sample(), &out, &[]);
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
    let (code, report) = build(&brs_sample(), &out, &["--allow-preflight-errors"]);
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
    assert!(stderr.contains("rgbColor") || stderr.contains("preflight"), "stderr names the warning: {stderr}");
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
