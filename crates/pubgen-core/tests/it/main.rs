//! Integration tests for the committed publication samples (roadmap M0, W0.2).
//!
//! One binary per crate: everything here lives under `tests/it/main.rs` and reads
//! `tests/it/fixtures/baseline.json`. The baseline is the reference M1 (the headless
//! compiler) is measured against — when `pubgen-cli build` replaces the GUI compile these
//! numbers must still hold, or the move changed what a publication means.

use designcraft_engine::Session;
use pubgen_core::open_pubgen;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The workspace root: this crate lives at `<root>/crates/pubgen-core`.
fn workspace_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .and_then(Path::parent)
        .map_or_else(|| manifest.to_path_buf(), Path::to_path_buf)
}

/// The samples the repository commits; the baseline must list every one of them.
const COMMITTED_SAMPLES: [&str; 2] = [
    "plan/pubgen/samples/brs/Perkembangan Nilai Tukar Petani.pubgen",
    "plan/pubgen/samples/DUAL_LANG/KCDA_KARTIM_2026_translated.pubgen",
];

#[derive(Deserialize)]
struct Baseline {
    samples: Vec<BaselineSample>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BaselineSample {
    id: String,
    container: String,
    format_version: u32,
    name: String,
    profile_id: String,
    layout: String,
    language: String,
    card_count: usize,
    card_kinds: BTreeMap<String, usize>,
    compiled_outputs: BTreeMap<String, usize>,
}

fn load_baseline() -> Baseline {
    let path = workspace_root().join("crates/pubgen-core/tests/it/fixtures/baseline.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Every committed sample is listed, and nothing listed is missing from disk.
#[test]
fn baseline_covers_every_committed_sample() {
    let baseline = load_baseline();
    let listed: Vec<&str> = baseline.samples.iter().map(|s| s.container.as_str()).collect();
    for expected in COMMITTED_SAMPLES {
        assert!(
            listed.contains(&expected),
            "{expected} is committed but missing from baseline.json"
        );
    }
    assert_eq!(
        listed.len(),
        COMMITTED_SAMPLES.len(),
        "baseline.json lists {} samples, the repository commits {}",
        listed.len(),
        COMMITTED_SAMPLES.len()
    );
    for sample in &baseline.samples {
        assert!(
            workspace_root().join(&sample.container).is_file(),
            "{}: {} is not on disk",
            sample.id,
            sample.container
        );
        for output in sample.compiled_outputs.keys() {
            assert!(
                workspace_root().join(output).is_file(),
                "{}: compiled output {output} is not on disk",
                sample.id
            );
        }
    }
}

/// The committed containers still open and still mean what the baseline records.
#[test]
fn committed_samples_match_the_baseline() {
    for sample in load_baseline().samples {
        let path = workspace_root().join(&sample.container);
        let opened = open_pubgen(&path)
            .unwrap_or_else(|e| panic!("{}: open {}: {e:?}", sample.id, sample.container));
        assert_eq!(opened.manifest.format_version, sample.format_version, "{}: format version", sample.id);
        assert_eq!(opened.manifest.name, sample.name, "{}: project name", sample.id);
        assert_eq!(opened.metadata.profile_id, sample.profile_id, "{}: profile", sample.id);

        let layout = serde_json::to_value(opened.metadata.layout).ok();
        assert_eq!(
            layout.as_ref().and_then(serde_json::Value::as_str),
            Some(sample.layout.as_str()),
            "{}: layout",
            sample.id
        );
        let language = serde_json::to_value(opened.metadata.language).ok();
        assert_eq!(
            language.as_ref().and_then(serde_json::Value::as_str),
            Some(sample.language.as_str()),
            "{}: language",
            sample.id
        );

        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for card in &opened.metadata.cards {
            let kind = serde_json::to_value(card.kind)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_else(|| "unknown".to_string());
            *kinds.entry(kind).or_insert(0) += 1;
        }
        assert_eq!(opened.metadata.cards.len(), sample.card_count, "{}: card count", sample.id);
        assert_eq!(kinds, sample.card_kinds, "{}: card kinds", sample.id);
    }
}

/// Each committed GUI-compiled output still reports the page count the baseline records.
#[test]
fn compiled_outputs_keep_their_page_counts() {
    for sample in load_baseline().samples {
        for (rel, expected) in sample.compiled_outputs {
            let path = workspace_root().join(&rel);
            let mut session = Session::new();
            session
                .execute("file.open", &serde_json::json!({"path": path.display().to_string()}))
                .unwrap_or_else(|e| panic!("{}: open {rel}: {e}", sample.id));
            let pages = session
                .doc()
                .map(|state| state.doc.page_count())
                .unwrap_or_else(|e| panic!("{}: {rel} opened but no document: {e}", sample.id));
            assert_eq!(pages, expected, "{}: {rel} page count", sample.id);
        }
    }
}
