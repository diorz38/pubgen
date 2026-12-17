//! Portable `.pubgen` ZIP container.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use crate::addons::{AddonContainerSnapshot, find_installed_addon, snapshot_from_addon};
use crate::native_docs::{ChartData, FragmentDoc, NarrativeDoc, TableData};
use crate::translation::TranslationMemory;
use crate::workbook::Workbook;
use crate::workspace::{Glossary, ProjectManifest, PublicationMetadata};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Component, Path};
use zip::write::SimpleFileOptions;

const MAX_ENTRIES: usize = 10_000;
const MAX_ENTRY_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ContainerError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid container: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Default)]
pub struct ProjectContent {
    pub csv: Vec<(String, Vec<u8>)>,
    /// Narrative text files: RTF (`rtf/<stem>.rtf`) in new packages, Markdown (`md/<stem>.md`) in
    /// ones written before the narrative format went back to RTF.
    pub text: Vec<(String, Vec<u8>)>,
    pub assets: Vec<(String, Vec<u8>)>,
    /// Native v3 structured narratives (`narratives/<card_id>.json`).
    pub narratives: Vec<(String, Vec<u8>)>,
    /// Native v3 structured tables (`tables/<card_id>.json`).
    pub tables: Vec<(String, Vec<u8>)>,
    /// Native v3 chart/map payloads (`charts/<card_id>.json`).
    pub charts: Vec<(String, Vec<u8>)>,
    /// Native v3 DesignCraft story fragments (`fragments/<card_id>.json`).
    pub fragments: Vec<(String, Vec<u8>)>,
    /// Native v3 project-level Content Workbook (`workbook.json`).
    pub workbook: Option<Workbook>,
    pub template: Option<Vec<u8>>,
    /// Embedded add-on profile/extension snapshot (`addon_snapshot.json`) for portable compiles.
    pub addon_snapshot: Option<AddonContainerSnapshot>,
    /// Embedded add-on `.designcraft` template files (`addon_templates/<rel>`).
    pub addon_templates: Vec<(String, Vec<u8>)>,
}

impl ProjectContent {
    pub fn put_narrative(&mut self, card_id: &str, doc: &NarrativeDoc) -> Result<(), ContainerError> {
        put_json_entry(&mut self.narratives, &format!("{card_id}.json"), doc)
    }

    pub fn get_narrative(&self, card_id: &str) -> Result<Option<NarrativeDoc>, ContainerError> {
        get_json_entry(&self.narratives, &format!("{card_id}.json"))
    }

    pub fn put_table(&mut self, card_id: &str, table: &TableData) -> Result<(), ContainerError> {
        put_json_entry(&mut self.tables, &format!("{card_id}.json"), table)
    }

    pub fn get_table(&self, card_id: &str) -> Result<Option<TableData>, ContainerError> {
        get_json_entry(&self.tables, &format!("{card_id}.json"))
    }

    pub fn put_chart(&mut self, card_id: &str, chart: &ChartData) -> Result<(), ContainerError> {
        put_json_entry(&mut self.charts, &format!("{card_id}.json"), chart)
    }

    pub fn get_chart(&self, card_id: &str) -> Result<Option<ChartData>, ContainerError> {
        get_json_entry(&self.charts, &format!("{card_id}.json"))
    }

    pub fn put_fragment(&mut self, card_id: &str, fragment: &FragmentDoc) -> Result<(), ContainerError> {
        put_json_entry(&mut self.fragments, &format!("{card_id}.json"), fragment)
    }

    pub fn get_fragment(&self, card_id: &str) -> Result<Option<FragmentDoc>, ContainerError> {
        get_json_entry(&self.fragments, &format!("{card_id}.json"))
    }

    /// Snapshots the installed add-on matching `profile_id` into this container so headless and
    /// cross-machine compiles reproduce the add-on's layout without requiring global installation.
    pub fn attach_addon_snapshot(&mut self, addons_dir: Option<&Path>, profile_id: &str) {
        if let Some(addon) = find_installed_addon(addons_dir, profile_id) {
            let (snapshot, templates) = snapshot_from_addon(&addon);
            self.addon_snapshot = Some(snapshot);
            for (rel, bytes) in templates {
                if let Some(existing) = self.addon_templates.iter_mut().find(|(k, _)| k == &rel) {
                    existing.1 = bytes;
                } else {
                    self.addon_templates.push((rel, bytes));
                }
            }
        }
    }
}

fn put_json_entry<T: serde::Serialize>(entries: &mut Vec<(String, Vec<u8>)>, key: &str, value: &T) -> Result<(), ContainerError> {
    let bytes = serde_json::to_vec_pretty(value)?;
    if let Some(existing) = entries.iter_mut().find(|(k, _)| k == key) {
        existing.1 = bytes;
    } else {
        entries.push((key.to_string(), bytes));
    }
    Ok(())
}

fn get_json_entry<T: serde::de::DeserializeOwned>(entries: &[(String, Vec<u8>)], key: &str) -> Result<Option<T>, ContainerError> {
    match entries.iter().find(|(k, _)| k == key) {
        Some((_, bytes)) => Ok(Some(serde_json::from_slice(bytes)?)),
        None => Ok(None),
    }
}

#[derive(Debug, Clone)]
pub struct OpenedProject {
    pub manifest: ProjectManifest,
    pub metadata: PublicationMetadata,
    pub glossary: Glossary,
    pub tm: TranslationMemory,
    pub content: ProjectContent,
}

pub fn save_pubgen(
    path: &Path,
    manifest: &ProjectManifest,
    metadata: &PublicationMetadata,
    glossary: &Glossary,
    tm: &TranslationMemory,
    content: &ProjectContent,
) -> Result<(), ContainerError> {
    manifest.validate().map_err(ContainerError::Invalid)?;
    metadata.validate().map_err(ContainerError::Invalid)?;
    let temp = path.with_extension("pubgen.tmp");
    let file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut names = HashSet::new();
    reserve_name(&mut names, "pubgen.json")?;
    write_json(&mut writer, "pubgen.json", manifest, options)?;
    reserve_name(&mut names, "metadata.json")?;
    write_json(&mut writer, "metadata.json", metadata, options)?;
    reserve_name(&mut names, "glossary.json")?;
    write_json(&mut writer, "glossary.json", glossary, options)?;
    reserve_name(&mut names, "translation_memory.json")?;
    write_json(&mut writer, "translation_memory.json", tm, options)?;
    for (prefix, entries) in [
        ("csv", &content.csv),
        ("text", &content.text),
        ("assets", &content.assets),
        ("narratives", &content.narratives),
        ("tables", &content.tables),
        ("charts", &content.charts),
        ("fragments", &content.fragments),
        ("addon_templates", &content.addon_templates),
    ] {
        for (name, bytes) in entries {
            let path = internal_path(prefix, name)?;
            reserve_name(&mut names, &path)?;
            if bytes.len() as u64 > MAX_ENTRY_BYTES {
                return Err(ContainerError::Invalid(format!("entry too large: {path}")));
            }
            writer.start_file(path, options)?;
            writer.write_all(bytes)?;
        }
    }
    if let Some(wb) = &content.workbook {
        reserve_name(&mut names, "workbook.json")?;
        write_json(&mut writer, "workbook.json", wb, options)?;
    }
    if let Some(snapshot) = &content.addon_snapshot {
        reserve_name(&mut names, "addon_snapshot.json")?;
        write_json(&mut writer, "addon_snapshot.json", snapshot, options)?;
    }
    if let Some(bytes) = &content.template {
        reserve_name(&mut names, "template.designcraft")?;
        if bytes.len() as u64 > MAX_ENTRY_BYTES {
            return Err(ContainerError::Invalid("template too large".into()));
        }
        writer.start_file("template.designcraft", options)?;
        writer.write_all(bytes)?;
    }
    writer.finish()?;
    replace_file(&temp, path)?;
    Ok(())
}

pub fn open_pubgen(path: &Path) -> Result<OpenedProject, ContainerError> {
    let file = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    if archive.len() > MAX_ENTRIES {
        return Err(ContainerError::Invalid("too many entries".into()));
    }
    let manifest: ProjectManifest = read_json(&mut archive, "pubgen.json")?;
    let metadata: PublicationMetadata = read_json(&mut archive, "metadata.json")?;
    let glossary: Glossary = read_json(&mut archive, "glossary.json")?;
    // Optional so packages written before the translation memory existed still open.
    let mut tm: TranslationMemory = read_json_opt(&mut archive, "translation_memory.json")?.unwrap_or_default();
    // Untrusted input: a hostile file must not make the memory (and every save) unbounded.
    tm.truncate_to_cap();
    manifest.validate().map_err(ContainerError::Invalid)?;
    metadata.validate().map_err(ContainerError::Invalid)?;
    let mut content = ProjectContent {
        workbook: read_json_opt(&mut archive, "workbook.json")?,
        addon_snapshot: read_json_opt(&mut archive, "addon_snapshot.json")?,
        ..Default::default()
    };
    let mut names = HashSet::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name()?.to_string();
        if name.ends_with('/')
            || name == "pubgen.json"
            || name == "metadata.json"
            || name == "glossary.json"
            || name == "translation_memory.json"
            || name == "workbook.json"
            || name == "addon_snapshot.json"
            || name == "template.designcraft"
        {
            continue;
        }
        validate_internal_path(&name)?;
        if !names.insert(name.clone()) {
            return Err(ContainerError::Invalid(format!("duplicate entry: {name}")));
        }
        let size = entry.size();
        if size > MAX_ENTRY_BYTES {
            return Err(ContainerError::Invalid(format!("entry too large: {name}")));
        }
        let mut bytes = Vec::with_capacity(size as usize);
        entry.read_to_end(&mut bytes)?;
        if let Some(name) = name.strip_prefix("csv/") {
            content.csv.push((name.to_string(), bytes));
        } else if let Some(name) = name.strip_prefix("text/").or_else(|| name.strip_prefix("md/")) {
            // `md/` is how packages written before the RTF change stored narrative text.
            content.text.push((name.to_string(), bytes));
        } else if let Some(name) = name.strip_prefix("assets/") {
            content.assets.push((name.to_string(), bytes));
        } else if let Some(name) = name.strip_prefix("narratives/") {
            content.narratives.push((name.to_string(), bytes));
        } else if let Some(name) = name.strip_prefix("tables/") {
            content.tables.push((name.to_string(), bytes));
        } else if let Some(name) = name.strip_prefix("charts/") {
            content.charts.push((name.to_string(), bytes));
        } else if let Some(name) = name.strip_prefix("fragments/") {
            content.fragments.push((name.to_string(), bytes));
        } else if let Some(name) = name.strip_prefix("addon_templates/") {
            content.addon_templates.push((name.to_string(), bytes));
        }
    }
    heal_stylesheetless_rtfs_from_fragments(&mut content);
    Ok(OpenedProject { manifest, metadata, glossary, tm, content })
}

/// Packages saved before `fragment_to_rtf` emitted `\stylesheet` carry styled `fragments/<id>.json`
/// alongside flat `text/<id>.rtf` copies. Re-export those RTFs on open so `Heading 1`/`Heading 2`
/// paragraphs remain visible to the Table of Contents and bilingual column pairing.
fn heal_stylesheetless_rtfs_from_fragments(content: &mut ProjectContent) {
    if content.fragments.is_empty() || content.text.is_empty() {
        return;
    }
    for (frag_name, frag_bytes) in &content.fragments {
        let Some(stem) = std::path::Path::new(frag_name).file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Ok(frag) = serde_json::from_slice::<crate::native_docs::FragmentDoc>(frag_bytes) else {
            continue;
        };
        let has_named_styles =
            frag.story.paras.iter().any(|p| !p.style.is_empty() && p.style != designcraft_doc::story::BASIC_PARAGRAPH);
        if !has_named_styles {
            continue;
        }
        let mut regenerated: Option<Vec<u8>> = None;
        for (text_name, text_bytes) in &mut content.text {
            let p = std::path::Path::new(text_name);
            let is_rtf = p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("rtf"));
            let matches_stem = p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case(stem));
            if is_rtf && matches_stem && !text_bytes.windows(11).any(|w| w == b"\\stylesheet") {
                let bytes = regenerated.get_or_insert_with(|| crate::rtf_migration::fragment_to_rtf(&frag));
                *text_bytes = bytes.clone();
            }
        }
    }
}

fn reserve_name(names: &mut HashSet<String>, name: &str) -> Result<(), ContainerError> {
    if !names.insert(name.to_owned()) {
        return Err(ContainerError::Invalid(format!("duplicate entry: {name}")));
    }
    Ok(())
}
fn write_json<T: serde::Serialize>(
    writer: &mut zip::ZipWriter<std::fs::File>,
    name: &str,
    value: &T,
    options: SimpleFileOptions,
) -> Result<(), ContainerError> {
    writer.start_file(name, options)?;
    writer.write_all(&serde_json::to_vec_pretty(value)?)?;
    Ok(())
}
fn read_json<T: serde::de::DeserializeOwned>(archive: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Result<T, ContainerError> {
    let mut file = archive.by_name(name)?;
    if file.size() > MAX_ENTRY_BYTES {
        return Err(ContainerError::Invalid(format!("entry too large: {name}")));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}
/// `Ok(None)` when the entry is absent, so packages written before the entry existed still open.
fn read_json_opt<T: serde::de::DeserializeOwned>(archive: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Result<Option<T>, ContainerError> {
    let mut file = match archive.by_name(name) {
        Ok(file) => file,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if file.size() > MAX_ENTRY_BYTES {
        return Err(ContainerError::Invalid(format!("entry too large: {name}")));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(Some(serde_json::from_slice(&bytes)?))
}
fn internal_path(prefix: &str, name: &str) -> Result<String, ContainerError> {
    validate_internal_path(name)?;
    if name.is_empty() {
        return Err(ContainerError::Invalid("empty entry name".into()));
    }
    Ok(format!("{prefix}/{name}"))
}
fn validate_internal_path(path: &str) -> Result<(), ContainerError> {
    let p = Path::new(path);
    if p.is_absolute() || path.contains('\\') || p.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
    {
        return Err(ContainerError::Invalid(format!("invalid internal path: {path}")));
    }
    Ok(())
}
fn replace_file(temp: &Path, target: &Path) -> Result<(), ContainerError> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if target.exists() {
        std::fs::remove_file(target)?;
    }
    std::fs::rename(temp, target)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{CardKind, CardScope, Language, PUBGEN_FORMAT_VERSION, PageLayout, PublicationCard};
    use std::collections::BTreeMap;

    #[test]
    fn rejects_duplicate_content_on_save() {
        let dir = tempfile::tempdir().expect("test tempdir");
        let path = dir.path().join("duplicate.pubgen");
        let manifest = ProjectManifest { format_version: 1, name: "X".into(), template: false, slots: vec![], catalog: None };
        let metadata = PublicationMetadata {
            profile_id: "bps_brs".into(),
            layout: PageLayout::Single,
            language: Language::Id,
            title: "X".into(),
            title_en: None,
            cards: vec![],
            extra: BTreeMap::new(),
        };
        let content = ProjectContent { csv: vec![("x.csv".into(), vec![1]), ("x.csv".into(), vec![2])], ..ProjectContent::default() };
        assert!(save_pubgen(&path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &content).is_err());
    }

    #[test]
    fn rejects_parent_paths() {
        let dir = tempfile::tempdir().expect("test tempdir");
        let path = dir.path().join("unsafe.pubgen");
        let manifest = ProjectManifest { format_version: 1, name: "X".into(), template: false, slots: vec![], catalog: None };
        let metadata = PublicationMetadata {
            profile_id: "bps_brs".into(),
            layout: PageLayout::Single,
            language: Language::Id,
            title: "X".into(),
            title_en: None,
            cards: vec![],
            extra: BTreeMap::new(),
        };
        let content = ProjectContent { csv: vec![("../x.csv".into(), vec![1])], ..ProjectContent::default() };
        assert!(save_pubgen(&path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &content).is_err());
    }

    #[test]
    fn round_trip_container() {
        let dir = tempfile::tempdir().expect("test tempdir");
        let path = dir.path().join("x.pubgen");
        let manifest = ProjectManifest { format_version: 1, name: "X".into(), template: false, slots: vec![], catalog: None };
        let metadata = PublicationMetadata {
            profile_id: "bps_brs".into(),
            layout: PageLayout::Single,
            language: Language::Id,
            title: "X".into(),
            title_en: None,
            cards: vec![PublicationCard {
                id: "t1".into(),
                kind: CardKind::Table,
                scope: CardScope::NewPage,
                source: Some("T1.csv".into()),
                card_source: None,
                title: "T".into(),
                settings: BTreeMap::new(),
            }],
            extra: BTreeMap::new(),
        };
        let mut content = ProjectContent::default();
        content.csv.push(("T1.csv".into(), b"a,b\n1,2\n".to_vec()));
        save_pubgen(&path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &content).expect("save");
        let opened = open_pubgen(&path).expect("open");
        assert_eq!(opened.content.csv.len(), 1);
    }

    #[test]
    fn round_trip_narrative_text() {
        let dir = tempfile::tempdir().expect("test tempdir");
        let path = dir.path().join("x.pubgen");
        let manifest = ProjectManifest { format_version: 1, name: "X".into(), template: false, slots: vec![], catalog: None };
        let metadata = PublicationMetadata {
            profile_id: "bps_brs".into(),
            layout: PageLayout::Single,
            language: Language::Id,
            title: "X".into(),
            title_en: None,
            cards: vec![],
            extra: BTreeMap::new(),
        };
        let mut content = ProjectContent::default();
        // New artifacts are RTF inside `rtf/`; a name that carries a folder must come back as it
        // went in, because a card's `source` points at exactly that name.
        content.text.push(("rtf/U1.rtf".into(), b"{\\rtf1\\qc A}".to_vec()));
        content.text.push(("POINT.rtf".into(), b"{\\rtf1 B}".to_vec()));
        save_pubgen(&path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &content).expect("save");
        let opened = open_pubgen(&path).expect("open");
        let names: Vec<&str> = opened.content.text.iter().map(|(name, _)| name.as_str()).collect();
        assert!(names.contains(&"rtf/U1.rtf"), "narrative artifacts keep their folder: {names:?}");
        assert!(names.contains(&"POINT.rtf"), "a bare narrative name stays bare: {names:?}");
        let rtf = opened.content.text.iter().find(|(name, _)| name == "rtf/U1.rtf").map(|(_, bytes)| bytes.clone());
        assert_eq!(rtf.as_deref(), Some(b"{\\rtf1\\qc A}".as_slice()), "the RTF bytes survive the round trip");
    }

    use crate::translation::{TmEntry, TmOrigin, now_stamp};

    fn meta(title: &str) -> PublicationMetadata {
        PublicationMetadata {
            profile_id: "bps_dda".into(),
            layout: PageLayout::Single,
            language: Language::Id,
            title: title.into(),
            title_en: None,
            cards: Vec::new(),
            extra: Default::default(),
        }
    }

    /// Rewrite the archive omitting one entry, simulating a package written before it existed.
    fn rewrite_zip_without(path: &Path, skip: &str) {
        let file = std::fs::File::open(path).expect("open zip");
        let mut archive = zip::ZipArchive::new(file).expect("zip");
        let tmp = path.with_extension("pubgen.rewrite");
        let out = std::fs::File::create(&tmp).expect("create");
        let mut writer = zip::ZipWriter::new(out);
        let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).expect("entry");
            let name = entry.name().expect("entry name").to_string();
            if entry.is_dir() || name == skip {
                continue;
            }
            writer.start_file(name, options).expect("start entry");
            std::io::copy(&mut entry, &mut writer).expect("copy entry");
        }
        writer.finish().expect("finish");
        drop(archive);
        std::fs::remove_file(path).expect("remove old");
        std::fs::rename(&tmp, path).expect("rename");
    }

    #[test]
    fn tm_round_trips_through_the_package() {
        let dir = std::env::temp_dir().join(format!("pubgen-tm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("tm.pubgen");
        let manifest = ProjectManifest { format_version: 1, name: "TM test".into(), template: false, slots: Vec::new(), catalog: None };
        let mut tm = TranslationMemory::default();
        tm.insert(TmEntry {
            source: "Kecamatan".into(),
            target: "Subdistrict".into(),
            origin: TmOrigin::Reviewed,
            role: "table_header".into(),
            updated: now_stamp(),
        });
        save_pubgen(&path, &manifest, &meta("TM test"), &Glossary::default(), &tm, &ProjectContent::default()).expect("save");
        let opened = open_pubgen(&path).expect("open");
        assert_eq!(opened.tm.lookup("Kecamatan").map(|e| e.target.as_str()), Some("Subdistrict"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_over_cap_memory_is_truncated_on_open() {
        // A hostile package may deserialize more entries than `insert` ever accepts, so open
        // must bound the memory it hands back (and every later save).
        let dir = std::env::temp_dir().join(format!("pubgen-tm-cap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("cap.pubgen");
        let manifest = ProjectManifest { format_version: 1, name: "TM cap".into(), template: false, slots: Vec::new(), catalog: None };
        let over = TranslationMemory {
            entries: (0..=crate::translation::MAX_ENTRIES)
                .map(|i| TmEntry {
                    source: format!("s{i}"),
                    target: "t".into(),
                    origin: TmOrigin::Ai,
                    role: "table_header".into(),
                    updated: now_stamp(),
                })
                .collect(),
        };
        save_pubgen(&path, &manifest, &meta("TM cap"), &Glossary::default(), &over, &ProjectContent::default()).expect("save");
        let opened = open_pubgen(&path).expect("open");
        assert_eq!(opened.tm.entries.len(), crate::translation::MAX_ENTRIES);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_package_without_a_tm_entry_opens_with_an_empty_tm() {
        // Backwards compatibility: packages written before this change have no
        // translation_memory.json and must still open.
        let dir = std::env::temp_dir().join(format!("pubgen-notm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("old.pubgen");
        let manifest = ProjectManifest { format_version: 1, name: "Old".into(), template: false, slots: Vec::new(), catalog: None };
        save_pubgen(&path, &manifest, &meta("Old"), &Glossary::default(), &TranslationMemory::default(), &ProjectContent::default()).expect("save");
        // Remove the entry to simulate an older package.
        rewrite_zip_without(&path, "translation_memory.json");
        let opened = open_pubgen(&path).expect("old package still opens");
        assert!(opened.tm.entries.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn container_v3_round_trip() {
        use crate::native_docs::{
            ChartData, ChartSeries, ColumnNode, FragmentDoc, NarrativeBlock, NarrativeDoc, TableData, TableNoteItem, TextAlign, TextSpan,
        };
        use crate::workspace::CardSource;

        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("v3.pubgen");
        let manifest =
            ProjectManifest { format_version: PUBGEN_FORMAT_VERSION, name: "Native V3".into(), template: false, slots: Vec::new(), catalog: None };

        let cards = vec![
            PublicationCard {
                id: "r01".into(),
                kind: CardKind::Narrative,
                scope: CardScope::NewPage,
                source: None,
                card_source: Some(CardSource::EmbeddedNarrative("r01.json".into())),
                title: "Bab 1".into(),
                settings: BTreeMap::new(),
            },
            PublicationCard {
                id: "t01".into(),
                kind: CardKind::Table,
                scope: CardScope::NewPage,
                source: None,
                card_source: Some(CardSource::EmbeddedTable("t01.json".into())),
                title: "Tabel 1".into(),
                settings: BTreeMap::new(),
            },
            PublicationCard {
                id: "c01".into(),
                kind: CardKind::Chart,
                scope: CardScope::NewPage,
                source: None,
                card_source: Some(CardSource::EmbeddedChart("c01.json".into())),
                title: "Grafik 1".into(),
                settings: BTreeMap::new(),
            },
            PublicationCard {
                id: "a02".into(),
                kind: CardKind::Narrative,
                scope: CardScope::NewPage,
                source: None,
                card_source: Some(CardSource::EmbeddedFragment("a02.json".into())),
                title: "Kata Pengantar".into(),
                settings: BTreeMap::new(),
            },
        ];
        let metadata = PublicationMetadata {
            profile_id: "bps_dda".into(),
            layout: PageLayout::Double,
            language: Language::IdEn,
            title: "Kabupaten Karawang Dalam Angka 2026".into(),
            title_en: Some("Karawang Regency in Figures 2026".into()),
            cards,
            extra: BTreeMap::new(),
        };

        let mut content = ProjectContent::default();
        let narrative = NarrativeDoc {
            title_id: "Geografi".into(),
            title_en: Some("Geography".into()),
            blocks_id: vec![
                NarrativeBlock::Heading { level: 1, spans: vec![TextSpan::plain("1.1 Luas Wilayah")] },
                NarrativeBlock::Paragraph {
                    align: TextAlign::Justify,
                    spans: vec![TextSpan { text: "Kabupaten Karawang".into(), bold: true, italic: false }],
                },
            ],
            blocks_en: vec![NarrativeBlock::Heading { level: 1, spans: vec![TextSpan::plain("1.1 Area")] }],
        };
        content.put_narrative("r01", &narrative).expect("put narrative");

        let table = TableData {
            title_id: "Penduduk".into(),
            title_en: Some("Population".into()),
            header_tree: vec![
                ColumnNode { label_id: "Kecamatan".into(), label_en: Some("Subdistrict".into()), children: vec![] },
                ColumnNode {
                    label_id: "Penduduk".into(),
                    label_en: Some("Population".into()),
                    children: vec![
                        ColumnNode { label_id: "Laki-laki".into(), label_en: Some("Male".into()), children: vec![] },
                        ColumnNode { label_id: "Perempuan".into(), label_en: Some("Female".into()), children: vec![] },
                    ],
                },
            ],
            rows: vec![vec!["Karawang".into(), "100".into(), "102".into()]],
            footer_row_count: 0,
            notes: vec![TableNoteItem { kind: "Sumber".into(), text_id: "BPS".into(), text_en: Some("BPS-Statistics".into()) }],
            theme_override: None,
        };
        assert_eq!(table.column_count(), 3);
        assert_eq!(ColumnNode::max_depth(&table.header_tree), 2);
        assert_eq!(table.stacked_leaf_headers_id(), vec!["Kecamatan", "Penduduk -- Laki-laki", "Penduduk -- Perempuan"]);
        assert_eq!(table.stacked_leaf_headers_en(), vec!["Subdistrict", "Population -- Male", "Population -- Female"]);
        content.put_table("t01", &table).expect("put table");

        let chart = ChartData {
            archetype: "bar".into(),
            title_id: "Grafik Penduduk".into(),
            title_en: Some("Population Chart".into()),
            subtitle_id: None,
            subtitle_en: None,
            categories: vec!["2024".into(), "2025".into()],
            series: vec![ChartSeries { name: "Total".into(), values: vec![10.0, 12.0] }],
            map_geojson_id: None,
        };
        content.put_chart("c01", &chart).expect("put chart");

        let fragment = FragmentDoc { story: designcraft_doc::Story::new(designcraft_doc::StoryId(1)), assets: vec!["sig_kepala.png".into()] };
        content.put_fragment("a02", &fragment).expect("put fragment");
        content.assets.push(("sig_kepala.png".into(), vec![0x89, b'P', b'N', b'G']));

        save_pubgen(&path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &content).expect("save v3");
        let opened = open_pubgen(&path).expect("open v3");

        assert_eq!(opened.manifest.format_version, PUBGEN_FORMAT_VERSION);
        assert_eq!(opened.metadata.cards.len(), 4);
        assert_eq!(opened.content.get_narrative("r01").expect("get narrative").as_ref(), Some(&narrative));
        assert_eq!(opened.content.get_table("t01").expect("get table").as_ref(), Some(&table));
        assert_eq!(opened.content.get_chart("c01").expect("get chart").as_ref(), Some(&chart));
        assert_eq!(opened.content.get_fragment("a02").expect("get fragment").as_ref(), Some(&fragment));
        assert_eq!(opened.content.assets.len(), 1);
    }

    #[test]
    fn v1_v2_backward_compat_deserializes_cards_without_card_source() {
        let legacy_json = r#"{
            "profile_id": "bps_brs",
            "layout": "single",
            "language": "id",
            "title": "Legacy BRS",
            "cards": [
                {
                    "id": "t1",
                    "kind": "table",
                    "scope": "new_page",
                    "source": "csv/T1.csv",
                    "title": "Tabel 1",
                    "settings": {}
                }
            ]
        }"#;
        let parsed: PublicationMetadata = serde_json::from_str(legacy_json).expect("legacy metadata parses");
        assert_eq!(parsed.cards.len(), 1);
        assert!(parsed.cards[0].card_source.is_none());
        assert_eq!(parsed.cards[0].source.as_deref(), Some("csv/T1.csv"));
    }
}
