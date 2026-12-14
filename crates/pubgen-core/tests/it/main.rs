//! Integration tests for the committed publication samples (roadmap M0, W0.2).
//!
//! One binary per crate: everything here lives under `tests/it/main.rs` and reads
//! `tests/it/fixtures/baseline.json`. The baseline is the reference M1 (the headless
//! compiler) is measured against — when `pubgen-cli build` replaces the GUI compile these
//! numbers must still hold, or the move changed what a publication means.

use designcraft_engine::Session;
use pubgen_core::{CatalogColumns, CatalogError, CatalogMapping, CatalogRole, ProjectManifest, open_pubgen};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The workspace root: this crate lives at `<root>/crates/pubgen-core`.
fn workspace_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().and_then(Path::parent).map_or_else(|| manifest.to_path_buf(), Path::to_path_buf)
}

/// The samples the repository commits; the baseline must list every one of them.
const COMMITTED_SAMPLES: [&str; 2] =
    ["plan/pubgen/samples/brs/Perkembangan Nilai Tukar Petani.pubgen", "plan/pubgen/samples/DUAL_LANG/KCDA_KARTIM_2026_translated.pubgen"];

/// The sheet the catalog-mapping tests read.
const CATALOG_SHEET: &str = "Katalog";

/// The headers a legacy catalog carried, in the legacy order.
fn catalog_headers() -> Vec<String> {
    ["kind", "number", "title", "file", "template", "title_en", "file_en", "note", "theme", "section", "section_en", "table_footer"]
        .map(str::to_owned)
        .to_vec()
}

/// The mapping a v3 migration derives from the legacy header row: every required role plus the
/// optional ones the sheet carries.
fn legacy_mapping() -> CatalogMapping {
    let mut mapping = CatalogMapping::new();
    for role in CatalogRole::REQUIRED {
        mapping.set(role, role.as_str());
    }
    for role in [CatalogRole::Theme, CatalogRole::Section, CatalogRole::SectionEn, CatalogRole::TableFooter] {
        mapping.set(role, role.as_str());
    }
    mapping
}

/// The mapping without one role, the rest unchanged.
fn mapping_without(role: CatalogRole) -> CatalogMapping {
    let mut mapping = legacy_mapping();
    mapping.clear(role);
    mapping
}

/// An unresolved role, or the code and role it was reported with.
fn missing_column(result: Result<CatalogColumns, CatalogError>) -> (String, CatalogRole) {
    match result {
        Ok(_) => panic!("a missing catalog column must not resolve"),
        Err(error) => (error.code.to_owned(), error.role),
    }
}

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
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Every committed sample is listed, and nothing listed is missing from disk.
#[test]
fn baseline_covers_every_committed_sample() {
    let baseline = load_baseline();
    let listed: Vec<&str> = baseline.samples.iter().map(|s| s.container.as_str()).collect();
    for expected in COMMITTED_SAMPLES {
        assert!(listed.contains(&expected), "{expected} is committed but missing from baseline.json");
    }
    assert_eq!(
        listed.len(),
        COMMITTED_SAMPLES.len(),
        "baseline.json lists {} samples, the repository commits {}",
        listed.len(),
        COMMITTED_SAMPLES.len()
    );
    for sample in &baseline.samples {
        assert!(workspace_root().join(&sample.container).is_file(), "{}: {} is not on disk", sample.id, sample.container);
        for output in sample.compiled_outputs.keys() {
            assert!(workspace_root().join(output).is_file(), "{}: compiled output {output} is not on disk", sample.id);
        }
    }
}

/// The committed containers still open and still mean what the baseline records.
#[test]
fn committed_samples_match_the_baseline() {
    for sample in load_baseline().samples {
        let path = workspace_root().join(&sample.container);
        let opened = open_pubgen(&path).unwrap_or_else(|e| panic!("{}: open {}: {e:?}", sample.id, sample.container));
        assert_eq!(opened.manifest.format_version, sample.format_version, "{}: format version", sample.id);
        assert_eq!(opened.manifest.name, sample.name, "{}: project name", sample.id);
        assert_eq!(opened.metadata.profile_id, sample.profile_id, "{}: profile", sample.id);

        let layout = serde_json::to_value(opened.metadata.layout).ok();
        assert_eq!(layout.as_ref().and_then(serde_json::Value::as_str), Some(sample.layout.as_str()), "{}: layout", sample.id);
        let language = serde_json::to_value(opened.metadata.language).ok();
        assert_eq!(language.as_ref().and_then(serde_json::Value::as_str), Some(sample.language.as_str()), "{}: language", sample.id);

        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for card in &opened.metadata.cards {
            let kind = serde_json::to_value(card.kind).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_else(|| "unknown".to_string());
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
            let pages =
                session.doc().map(|state| state.doc.page_count()).unwrap_or_else(|e| panic!("{}: {rel} opened but no document: {e}", sample.id));
            assert_eq!(pages, expected, "{}: {rel} page count", sample.id);
        }
    }
}

/// An explicit mapping resolves by header text, so a reordered sheet keeps the same columns.
#[test]
fn explicit_mapping_resolves_a_reordered_sheet() {
    let legacy_order = catalog_headers();
    let mapping = legacy_mapping();
    let original = mapping.resolve(CATALOG_SHEET, &legacy_order).unwrap_or_else(|e| panic!("the legacy order must resolve: {e}"));
    let mut shuffled = legacy_order.clone();
    shuffled.reverse();
    let reordered = mapping.resolve(CATALOG_SHEET, &shuffled).unwrap_or_else(|e| panic!("the reversed order must resolve: {e}"));
    for role in CatalogRole::ALL {
        let Some(header) = mapping.get(role) else {
            continue;
        };
        let original_column = original.index(role).unwrap_or_else(|| panic!("{}: mapped but unresolved", role.as_str()));
        let reordered_column = reordered.index(role).unwrap_or_else(|| panic!("{}: mapped but unresolved", role.as_str()));
        assert_eq!(&legacy_order[original_column], header, "{}: the legacy sheet puts the header at the column", role.as_str());
        assert_eq!(&shuffled[reordered_column], header, "{}: the reversed sheet puts the same header at the column", role.as_str());
    }
    let file_column = reordered.index(CatalogRole::File).unwrap_or_else(|| panic!("file must resolve"));
    assert_eq!(shuffled[file_column], "file", "the reversed sheet holds file at the column the mapping resolves");
    let note_column = reordered.index(CatalogRole::Note).unwrap_or_else(|| panic!("note must resolve"));
    assert_eq!(shuffled[note_column], "note", "the reversed sheet holds note at the column the mapping resolves");
}

/// A role the mapping leaves out cannot resolve: no index fallback, no sentinel.
#[test]
fn mapping_without_a_role_reports_missing_column() {
    let headers = catalog_headers();
    let without_title_en = mapping_without(CatalogRole::TitleEn);
    assert_eq!(without_title_en.get(CatalogRole::TitleEn), None);
    for role in CatalogRole::REQUIRED {
        if role != CatalogRole::TitleEn {
            assert!(without_title_en.get(role).is_some(), "{}: the rest of the mapping is unchanged", role.as_str());
        }
    }
    let (code, role) = missing_column(without_title_en.resolve(CATALOG_SHEET, &headers));
    assert_eq!(code, "catalog.missingColumn");
    assert_eq!(role, CatalogRole::TitleEn);
}

/// A role named with a header the sheet lacks reports the same code, naming the sheet and role.
#[test]
fn mapping_naming_an_absent_header_reports_missing_column() {
    let headers = catalog_headers();
    let mut mapping = legacy_mapping();
    mapping.set(CatalogRole::Theme, "kolom_tidak_ada");
    let (code, role) = missing_column(mapping.resolve(CATALOG_SHEET, &headers));
    assert_eq!(code, "catalog.missingColumn");
    assert_eq!(role, CatalogRole::Theme);
    let error = mapping.resolve(CATALOG_SHEET, &headers).err().unwrap_or_else(|| panic!("the theme column is absent"));
    assert_eq!(error.code, "catalog.missingColumn");
    assert_eq!(error.sheet, CATALOG_SHEET);
    assert_eq!(error.role, CatalogRole::Theme);
}

/// A normalised header match, so the sheet's own spelling of a role still resolves.
#[test]
fn mapping_matches_a_normalised_header() {
    let headers = catalog_headers();
    let original = legacy_mapping().resolve(CATALOG_SHEET, &headers).unwrap_or_else(|e| panic!("the legacy order must resolve: {e}"));
    let mut mapping = legacy_mapping();
    mapping.set(CatalogRole::TitleEn, "Title En");
    let spaced = mapping.resolve(CATALOG_SHEET, &headers).unwrap_or_else(|e| panic!("'Title En' must match 'title_en': {e}"));
    assert_eq!(original.index(CatalogRole::TitleEn), spaced.index(CatalogRole::TitleEn));
}

/// The migration derives the roles the legacy GUI guessed and warns for the ones it cannot.
#[test]
fn from_headers_derives_the_legacy_roles_and_warns() {
    let mut headers = catalog_headers();
    headers.retain(|h| h != "note");
    let (mapping, warnings) = CatalogMapping::from_headers(&headers);
    assert!(!warnings.is_empty(), "a sheet with no note column must warn");
    assert!(warnings.iter().any(|w| w.contains("note")), "the warning must name the role: {warnings:?}");
    for role in [CatalogRole::File, CatalogRole::Template, CatalogRole::TitleEn, CatalogRole::FileEn] {
        assert_eq!(mapping.get(role), Some(role.as_str()), "{}: derived from its alias", role.as_str());
    }
    assert_eq!(mapping.get(CatalogRole::Note), None, "the note role has no column here");
    for role in [CatalogRole::Kind, CatalogRole::Number, CatalogRole::Title] {
        assert_eq!(mapping.get(role), None, "{}: the legacy GUI never guessed this role", role.as_str());
    }
}

/// The mapping survives a JSON round-trip unchanged.
#[test]
fn mapping_round_trips_through_json() {
    let mapping = legacy_mapping();
    let json = serde_json::to_value(&mapping).unwrap_or_else(|e| panic!("serialize: {e}"));
    assert_eq!(json.get("file").and_then(serde_json::Value::as_str), Some("file"), "the manifest key is the role name");
    let back: CatalogMapping = serde_json::from_value(json).unwrap_or_else(|e| panic!("deserialize: {e}"));
    assert_eq!(back, mapping);
    for role in CatalogRole::ALL {
        assert_eq!(back.get(role), mapping.get(role), "{}: kept its header", role.as_str());
    }
}

/// A v1 manifest without a catalog still loads; the field is absent, not an error.
#[test]
fn v1_manifest_without_catalog_deserializes() {
    let manifest: ProjectManifest = serde_json::from_value(serde_json::json!({
        "format_version": 1,
        "name": "Pertanian",
        "template": false,
        "slots": []
    }))
    .unwrap_or_else(|e| panic!("a v1 manifest must load: {e}"));
    assert_eq!(manifest.format_version, 1);
    assert!(manifest.catalog.is_none());
}

/// M3 W3.3 / A3.4: engine preflight and Excel ingest share one note-keyword matcher.
#[test]
fn engine_preflight_and_excel_share_one_note_keyword_matcher() {
    let cases = [
        ("Keterangan: data sementara", true),
        ("Ket. : angka diperbaiki", true),
        ("Ket : angka diperbaiki", true),
        ("ket", true),
        ("Catatan: lihat lampiran", true),
        ("Note: preliminary", true),
        ("Sumber: BPS, 2026", true),
        ("Source: BPS, 2026", true),
        ("  SUMBER : BPS ", true),
        ("Ketentuan umum", false),
        ("Tabel 1.1 Penduduk", false),
        ("", false),
    ];
    for (input, expected) in cases {
        let engine_match = designcraft_engine::cmd::preflight_pubgen::matches_note_keyword(input);
        let excel_match = pubgen_core::excel::matches_table_note_keyword(input);
        assert_eq!(engine_match, expected, "engine matcher on {input:?}");
        assert_eq!(excel_match, engine_match, "excel and engine matchers disagreed on {input:?}");
    }
}
