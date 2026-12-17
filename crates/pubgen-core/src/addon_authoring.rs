//! Shared add-on authoring pipeline for `pgs-cli addon` and `pgs-addon-maker`.
//!
//! Provides scaffolding (`scaffold_addon`), structural and safety validation (`check_addon`),
//! deterministic `.pgsaddon` ZIP packing (`pack_addon`), `registry.json` entry generation,
//! and synthetic sample container construction for live test compilation.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use crate::addons::{
    ADDON_SCHEMA_VERSION, AddonAiCoverPreset, AddonBlueprint, AddonManifest, AddonProfileExtensions, AddonThemePreset, BlueprintCardSpec,
    HeaderFooterSpec, InstalledAddon, MAX_ADDON_ENTRIES, MAX_ADDON_FILE_BYTES, MAX_ADDON_TOTAL_BYTES, PageNumberingSpec, ParagraphLayoutSpec,
    SlotSpec, install_addon_zip, load_addon_dir, validate_addon_id,
};
use crate::addons_market::MarketAddonEntry;
use crate::container::{OpenedProject, ProjectContent, save_pubgen};
use crate::native_docs::ChartSeries;
use crate::profiles::{ProfileGeometry, ProfileNomenclature, ProfileSector, ProfileSheetRouting, ProfileStructure, ProfileTableStyling, ProfileTypography, PubgenProfile};
use crate::translation::TranslationMemory;
use crate::workspace::{
    CardKind, CardScope, CardSource, Glossary, Language, PUBGEN_FORMAT_VERSION, PageLayout, ProjectManifest, PublicationCard, PublicationMetadata,
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;

/// Top-level kind of an authored `.pgsaddon` package.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AddonKind {
    #[default]
    Publication,
    Maps,
    Covers,
    Themes,
    Glossary,
    Ai,
}

impl AddonKind {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace(['-', ' '], "_").as_str() {
            "publication" | "pub" => Some(Self::Publication),
            "maps" | "map" => Some(Self::Maps),
            "covers" | "cover" => Some(Self::Covers),
            "themes" | "theme" => Some(Self::Themes),
            "glossary" | "terms" => Some(Self::Glossary),
            "ai" | "ai_presets" | "presets" => Some(Self::Ai),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Publication => "Publication",
            Self::Maps => "Maps",
            Self::Covers => "Covers",
            Self::Themes => "Themes",
            Self::Glossary => "Glossary",
            Self::Ai => "AI Presets",
        }
    }

    pub fn default_provides(self) -> Vec<String> {
        vec![self.label().to_string()]
    }
}

/// Parameters for scaffolding a fresh add-on workspace directory.
#[derive(Clone, Debug)]
pub struct ScaffoldOptions {
    pub id: String,
    pub name: String,
    pub author: String,
    pub note: String,
    pub description: String,
    pub kind: AddonKind,
    pub out_dir: PathBuf,
}

/// Severity level for an add-on validation issue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckSeverity {
    Error,
    Warning,
}

/// Single diagnostic reported by [`check_addon`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddonCheckIssue {
    pub severity: CheckSeverity,
    pub file: Option<String>,
    pub message: String,
}

/// Result of validating an unpacked add-on directory or `.pgsaddon` archive.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AddonCheckReport {
    pub valid: bool,
    pub addon_id: String,
    pub kind_hint: String,
    pub issues: Vec<AddonCheckIssue>,
    pub checks_passed: Vec<String>,
}

/// Output produced by [`pack_addon`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AddonPackReport {
    pub archive_path: PathBuf,
    pub sha256: String,
    pub size_bytes: u64,
    pub file_count: usize,
    pub registry_entry: MarketAddonEntry,
}

/// Creates a default [`PubgenProfile`] tailored for new `"Publication"` add-ons.
pub fn default_publication_profile(id: &str, name: &str, description: &str) -> PubgenProfile {
    PubgenProfile {
        id: id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        sector: ProfileSector::Custom,
        geometry: ProfileGeometry::default(),
        structure: ProfileStructure {
            has_front_matter: true,
            front_matter_numbering: "roman_lower".to_string(),
            restart_body_numbering: true,
            require_chapter_dividers: true,
            include_inside_cover: false,
            include_back_cover: true,
            bilingual: false,
            header_footer_preset: Some("minimal".to_string()),
        },
        nomenclature: ProfileNomenclature::default(),
        sheet_routing: ProfileSheetRouting::default(),
        table_styling: ProfileTableStyling {
            include_column_number_row: false,
            include_table_footer: true,
            alternating_row_fills: false,
            horizontal_rules_only: true,
            default_theme_palette: "HorizontalRules".to_string(),
        },
        typography: ProfileTypography {
            body_font: "Lato".to_string(),
            heading_font: "Raleway".to_string(),
            title_font: "Raleway".to_string(),
        },
    }
}

/// Creates default [`AddonProfileExtensions`] for a new `"Publication"` add-on.
pub fn default_publication_extensions() -> AddonProfileExtensions {
    AddonProfileExtensions {
        header_footer: Some(HeaderFooterSpec {
            style: "minimal".to_string(),
            double_sided: true,
            header_single: "{section}".to_string(),
            header_left: "{page}\t{section}".to_string(),
            header_right: "{section}\t{page}".to_string(),
            footer_single: "{title}\t{page}".to_string(),
            footer_left: "{title}".to_string(),
            footer_right: "{title}".to_string(),
            header_rule: true,
            footer_rule: false,
            top_accent_bar: false,
            font_family: Some("Lato".to_string()),
            font_size_pt: Some(9.0),
            folio_outside_inner_margin: false,
            blank_before_markers: Vec::new(),
        }),
        page_numbering: Some(PageNumberingSpec {
            front_matter_style: Some("lowerRoman".to_string()),
            front_matter_start: Some(1),
            body_style: Some("arabic".to_string()),
            body_start: Some(1),
            section_marker_template: None,
            exclude_back_cover: true,
        }),
        paragraph_layout: Some(ParagraphLayoutSpec {
            columns: 1,
            bilingual_paired_columns: false,
            heading_font: Some("Raleway".to_string()),
            heading_size_pt: Some(16.0),
            body_font: Some("Lato".to_string()),
            body_size_pt: Some(10.0),
            table_font_size_pt: Some(9.0),
            table_gap_below_title_pt: Some(4.0),
            space_after_pt: Some(4.0),
            tight_wrap_images: false,
            anchor_signature: false,
        }),
        slots: vec![
            SlotSpec { name: "cover_headline".into(), budget: Some(80), required: true },
            SlotSpec { name: "cover_agency".into(), budget: Some(80), required: false },
        ],
    }
}

/// Creates a default starter card stack (`blueprint.json`) for a new `"Publication"` add-on.
pub fn default_publication_blueprint() -> AddonBlueprint {
    let mut front_settings = BTreeMap::new();
    front_settings.insert("role".to_string(), "front_cover".to_string());
    let mut div_settings = BTreeMap::new();
    div_settings.insert("chapter".to_string(), "01".to_string());
    let mut back_settings = BTreeMap::new();
    back_settings.insert("role".to_string(), "back_cover".to_string());
    AddonBlueprint {
        cards: vec![
            BlueprintCardSpec { id: "COV".into(), kind: "cover".into(), title: "Sampul Publikasi".into(), new_page: Some(true), settings: front_settings },
            BlueprintCardSpec { id: "TOC".into(), kind: "toc".into(), title: "Daftar Isi".into(), new_page: Some(true), settings: BTreeMap::new() },
            BlueprintCardSpec { id: "DIV_01".into(), kind: "divider".into(), title: "Bab 1: Pendahuluan".into(), new_page: Some(true), settings: div_settings.clone() },
            BlueprintCardSpec { id: "R01".into(), kind: "narrative".into(), title: "Ulasan Bab 1".into(), new_page: Some(true), settings: div_settings.clone() },
            BlueprintCardSpec { id: "T01".into(), kind: "table".into(), title: "Tabel 1.1 Data Utama".into(), new_page: Some(true), settings: div_settings },
            BlueprintCardSpec { id: "BCV".into(), kind: "cover".into(), title: "Sampul Belakang".into(), new_page: Some(true), settings: back_settings },
        ],
    }
}

/// Creates a minimal valid `.designcraft` cover template with standard `#slot:text:*` tags.
pub fn write_starter_cover_template(dest: &Path, title: &str, agency: &str) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create template dir {}: {e}", parent.display()))?;
    }
    let mut session = designcraft_engine::Session::new();
    session
        .execute(
            "file.new",
            &serde_json::json!({
                "width": 595.28,
                "height": 841.89,
                "pages": 1,
                "facingPages": false,
                "title": title,
            }),
        )
        .map_err(|e| format!("starter cover file.new: {e}"))?;

    let sw_res = session
        .execute("swatch.create", &serde_json::json!({"name": "#003B73", "color": [0.0, 0.23, 0.45]}))
        .map_err(|e| format!("starter swatch: {e}"))?;
    let sw_name = sw_res.get("name").and_then(serde_json::Value::as_str).unwrap_or("[Black]").to_string();

    // Accent header band
    session
        .execute(
            "frame.create",
            &serde_json::json!({
                "spread": {"kind": "doc", "index": 0},
                "rect": [0.0, 0.0, 595.28, 180.0],
                "content": "unassigned",
                "fill": sw_name,
            }),
        )
        .map_err(|e| format!("starter band: {e}"))?;

    let agency_frame = session
        .execute(
            "frame.create",
            &serde_json::json!({
                "spread": {"kind": "doc", "index": 0},
                "rect": [54.0, 52.0, 540.0, 100.0],
                "content": "text",
                "text": agency,
                "caret": false,
            }),
        )
        .map_err(|e| format!("starter agency frame: {e}"))?;
    let title_frame = session
        .execute(
            "frame.create",
            &serde_json::json!({
                "spread": {"kind": "doc", "index": 0},
                "rect": [54.0, 240.0, 540.0, 440.0],
                "content": "text",
                "text": title,
                "caret": false,
            }),
        )
        .map_err(|e| format!("starter title frame: {e}"))?;
    let year_frame = session
        .execute(
            "frame.create",
            &serde_json::json!({
                "spread": {"kind": "doc", "index": 0},
                "rect": [54.0, 740.0, 540.0, 788.0],
                "content": "text",
                "text": "2026",
                "caret": false,
            }),
        )
        .map_err(|e| format!("starter year frame: {e}"))?;

    session
        .edit(|doc, _| {
            for (val, tag) in [
                (&agency_frame, "#slot:text:agency"),
                (&title_frame, "#slot:text:title"),
                (&year_frame, "#slot:text:year"),
            ] {
                if let Some(id) = val.get("id").and_then(serde_json::Value::as_u64)
                    && let Some(it) = doc.item_mut(designcraft_doc::ItemId(id))
                {
                    it.label = tag.to_string();
                }
            }
            if let Some(id) = agency_frame.get("story").and_then(serde_json::Value::as_u64)
                && let Some(st) = doc.story_mut(designcraft_doc::StoryId(id))
            {
                let len = st.text.len();
                st.format_chars(0..len, |f| {
                    f.over.font_style = Some("Bold".into());
                    f.over.size = Some(13.0);
                    f.over.fill = Some("[Paper]".into());
                });
            }
            if let Some(id) = title_frame.get("story").and_then(serde_json::Value::as_u64)
                && let Some(st) = doc.story_mut(designcraft_doc::StoryId(id))
            {
                let len = st.text.len();
                st.format_chars(0..len, |f| {
                    f.over.font_style = Some("Bold".into());
                    f.over.size = Some(26.0);
                });
            }
            if let Some(id) = year_frame.get("story").and_then(serde_json::Value::as_u64)
                && let Some(st) = doc.story_mut(designcraft_doc::StoryId(id))
            {
                let len = st.text.len();
                st.format_chars(0..len, |f| {
                    f.over.font_style = Some("Bold".into());
                    f.over.size = Some(16.0);
                });
            }
            Ok(serde_json::Value::Null)
        })
        .map_err(|e| format!("tag starter cover slots: {e}"))?;

    session
        .execute("file.saveAs", &serde_json::json!({"path": dest.to_string_lossy()}))
        .map_err(|e| format!("save starter cover {}: {e}", dest.display()))?;
    Ok(())
}

fn write_starter_slotted_page(
    dest: &Path,
    title: &str,
    frames: &[([f64; 4], &str, &str, f64)],
) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create template dir {}: {e}", parent.display()))?;
    }
    let mut session = designcraft_engine::Session::new();
    session
        .execute(
            "file.new",
            &serde_json::json!({
                "width": 595.28,
                "height": 841.89,
                "pages": 1,
                "facingPages": false,
                "margins": {"top": 54.0, "bottom": 54.0, "left": 54.0, "right": 54.0},
                "title": title,
            }),
        )
        .map_err(|e| format!("starter {title} file.new: {e}"))?;

    let mut created = Vec::with_capacity(frames.len());
    for &(rect, text, tag, size) in frames {
        let val = session
            .execute(
                "frame.create",
                &serde_json::json!({
                    "spread": {"kind": "doc", "index": 0},
                    "rect": rect,
                    "content": "text",
                    "text": text,
                    "caret": false,
                }),
            )
            .map_err(|e| format!("starter {title} slot {tag}: {e}"))?;
        created.push((val, tag, size));
    }

    session
        .edit(|doc, _| {
            for (val, tag, sz) in &created {
                if let Some(id) = val.get("id").and_then(serde_json::Value::as_u64)
                    && let Some(it) = doc.item_mut(designcraft_doc::ItemId(id))
                {
                    it.label = (*tag).to_string();
                }
                if let Some(sid) = val.get("story").and_then(serde_json::Value::as_u64)
                    && let Some(st) = doc.story_mut(designcraft_doc::StoryId(sid))
                {
                    let len = st.text.len();
                    st.format_chars(0..len, |f| {
                        f.over.font_style = Some("Bold".into());
                        f.over.size = Some(*sz);
                    });
                }
            }
            Ok(serde_json::Value::Null)
        })
        .map_err(|e| format!("tag starter {title} slots: {e}"))?;

    session
        .execute("file.saveAs", &serde_json::json!({"path": dest.to_string_lossy()}))
        .map_err(|e| format!("save starter {title} {}: {e}", dest.display()))?;
    Ok(())
}

/// Creates a minimal valid `.designcraft` chapter divider template with `#slot:text:*` tags.
pub fn write_starter_divider_template(dest: &Path, prefix: &str) -> Result<(), String> {
    let prefix_text = if prefix.trim().is_empty() { "Chapter" } else { prefix.trim() };
    write_starter_slotted_page(
        dest,
        "Starter Divider",
        &[
            ([54.0, 200.0, 280.0, 240.0], prefix_text, "#slot:text:first_word", 16.0),
            ([54.0, 244.0, 280.0, 310.0], "01", "#slot:text:chapter_num", 42.0),
            ([54.0, 320.0, 540.0, 440.0], "Chapter Title", "#slot:text:chapter_title", 24.0),
        ],
    )
}

/// Creates a minimal valid `.designcraft` inside cover template with `#slot:text:*` tags.
pub fn write_starter_inside_cover_template(dest: &Path, default_title: &str, author: &str) -> Result<(), String> {
    let title_text = if default_title.trim().is_empty() { "Publication Title" } else { default_title.trim() };
    let agency_text = if author.trim().is_empty() { "Institution" } else { author.trim() };
    write_starter_slotted_page(
        dest,
        "Starter Inside Cover",
        &[
            ([54.0, 260.0, 540.0, 370.0], title_text, "#slot:text:title", 22.0),
            ([54.0, 385.0, 540.0, 440.0], "Subtitle / English Title", "#slot:text:subtitle", 13.0),
            ([54.0, 690.0, 540.0, 725.0], agency_text, "#slot:text:agency", 12.0),
            ([54.0, 730.0, 540.0, 760.0], "2026", "#slot:text:year", 11.0),
        ],
    )
}

/// Scaffolds a fresh valid add-on directory ready for customization, checking, preview, and packing.
pub fn scaffold_addon(opts: &ScaffoldOptions) -> Result<PathBuf, String> {
    validate_addon_id(&opts.id, false).map_err(|e| e.to_string())?;
    let name = if opts.name.trim().is_empty() { opts.id.clone() } else { opts.name.trim().to_string() };
    let note = if opts.note.trim().is_empty() {
        format!("Add-on package {} authored with PubGen Add-ons Maker.", opts.id)
    } else {
        opts.note.trim().to_string()
    };
    let description = if opts.description.trim().is_empty() {
        format!("Custom {} add-on for PubGen Studio.", opts.kind.label())
    } else {
        opts.description.trim().to_string()
    };

    let target = opts.out_dir.join(&opts.id);
    if target.exists() {
        return Err(format!("destination directory already exists: {}", target.display()));
    }
    fs::create_dir_all(&target).map_err(|e| format!("create {}: {e}", target.display()))?;

    let mut manifest = AddonManifest {
        schema_version: ADDON_SCHEMA_VERSION,
        id: opts.id.clone(),
        name: name.clone(),
        version: "1.0.0".to_string(),
        min_pgs_version: Some("0.11.0".to_string()),
        author: (!opts.author.trim().is_empty()).then(|| opts.author.trim().to_string()),
        provides: opts.kind.default_provides(),
        description: description.clone(),
        note,
        profile: None,
        templates_dir: None,
        themes: None,
        glossary: None,
        thumbs_dir: None,
        maps_dir: None,
        ai_providers: None,
        ai_cover_presets: None,
        samples_dir: None,
        blueprint: None,
    };

    match opts.kind {
        AddonKind::Publication => {
            manifest.profile = Some("profile.json".into());
            manifest.templates_dir = Some("templates".into());
            manifest.themes = Some("themes.json".into());
            manifest.glossary = Some("glossary.json".into());
            manifest.blueprint = Some("blueprint.json".into());

            let profile = default_publication_profile(&opts.id, &name, &description);
            write_pretty_json(&target.join("profile.json"), &profile)?;
            write_pretty_json(&target.join("extensions.json"), &default_publication_extensions())?;
            write_pretty_json(&target.join("blueprint.json"), &default_publication_blueprint())?;
            write_pretty_json(
                &target.join("themes.json"),
                &vec![AddonThemePreset {
                    name: "Publication Primary".into(),
                    primary: "#003B73".into(),
                    accent: "#F59E0B".into(),
                    dark: "#0F172A".into(),
                }],
            )?;
            let mut glossary = BTreeMap::new();
            glossary.insert("Pendahuluan".to_string(), "Introduction".to_string());
            write_pretty_json(&target.join("glossary.json"), &glossary)?;
            write_starter_cover_template(&target.join("templates/covers/000_cover.designcraft"), &name, opts.author.trim())?;
            write_starter_divider_template(&target.join("templates/dividers/001_divider.designcraft"), &profile.nomenclature.chapter_prefix)?;
        }
        AddonKind::Maps => {
            manifest.maps_dir = Some("maps".into());
            let maps_dir = target.join("maps");
            fs::create_dir_all(&maps_dir).map_err(|e| format!("create maps dir: {e}"))?;
            let sample_geojson = serde_json::json!({
                "type": "FeatureCollection",
                "features": [{
                    "type": "Feature",
                    "properties": { "NAMOBJ": "Wilayah Contoh" },
                    "geometry": {
                        "type": "Polygon",
                        "coordinates": [[[106.8, -6.2], [106.9, -6.2], [106.9, -6.1], [106.8, -6.1], [106.8, -6.2]]]
                    }
                }]
            });
            write_pretty_json(&maps_dir.join("sample_region.geojson"), &sample_geojson)?;
        }
        AddonKind::Covers => {
            manifest.templates_dir = Some("templates".into());
            write_starter_cover_template(&target.join("templates/covers/000_cover.designcraft"), &name, opts.author.trim())?;
        }
        AddonKind::Themes => {
            manifest.themes = Some("themes.json".into());
            write_pretty_json(
                &target.join("themes.json"),
                &vec![AddonThemePreset {
                    name: name.clone(),
                    primary: "#0F4C81".into(),
                    accent: "#E67E22".into(),
                    dark: "#1B263B".into(),
                }],
            )?;
        }
        AddonKind::Glossary => {
            manifest.glossary = Some("glossary.json".into());
            let mut glossary = BTreeMap::new();
            glossary.insert("Pendahuluan".to_string(), "Introduction".to_string());
            glossary.insert("Kesimpulan".to_string(), "Conclusion".to_string());
            write_pretty_json(&target.join("glossary.json"), &glossary)?;
        }
        AddonKind::Ai => {
            manifest.ai_cover_presets = Some("ai_cover_presets.json".into());
            write_pretty_json(
                &target.join("ai_cover_presets.json"),
                &vec![AddonAiCoverPreset {
                    name: "Minimal Editorial".into(),
                    style_words: "editorial minimalist vector illustration clean typography".into(),
                    description: "Clean modern cover illustration preset.".into(),
                }],
            )?;
        }
    }

    write_pretty_json(&target.join("addon.json"), &manifest)?;
    Ok(target)
}

fn write_pretty_json<T: Serialize>(path: &Path, val: &T) -> Result<(), String> {
    let json = serde_json::to_string_pretty(val).map_err(|e| format!("serialize {}: {e}", path.display()))?;
    fs::write(path, json).map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(())
}

/// Validates an unpacked add-on directory or a `.pgsaddon` ZIP file.
pub fn check_addon(target: &Path) -> Result<AddonCheckReport, String> {
    let _temp_guard;
    let dir: PathBuf = if target.is_file() {
        let tmp = tempfile::tempdir().map_err(|e| format!("create temp dir: {e}"))?;
        let installed = install_addon_zip(target, tmp.path()).map_err(|e| e.to_string())?;
        let root = installed.root_dir.clone();
        _temp_guard = Some(tmp);
        root
    } else if target.is_dir() {
        _temp_guard = None;
        target.to_path_buf()
    } else {
        return Err(format!("add-on path does not exist: {}", target.display()));
    };

    let mut issues = Vec::new();
    let mut passed = Vec::new();

    let installed = match load_addon_dir(&dir, false) {
        Ok(addon) => {
            passed.push("addon.json manifest schema, ID, paths, and no-secret policy".into());
            addon
        }
        Err(err) => {
            return Ok(AddonCheckReport {
                valid: false,
                addon_id: dir.file_name().and_then(|s| s.to_str()).unwrap_or("unknown").to_string(),
                kind_hint: "Unknown".into(),
                issues: vec![AddonCheckIssue {
                    severity: CheckSeverity::Error,
                    file: Some("addon.json".into()),
                    message: err.to_string(),
                }],
                checks_passed: Vec::new(),
            });
        }
    };

    check_size_budget(&dir, &mut issues, &mut passed);
    validate_loaded_addon_contents(&installed, &mut issues, &mut passed);

    let has_errors = issues.iter().any(|i| i.severity == CheckSeverity::Error);
    let kind_hint = installed
        .manifest
        .provides
        .first()
        .cloned()
        .unwrap_or_else(|| if installed.profile.is_some() { "Publication".into() } else { "Add-on".into() });

    Ok(AddonCheckReport {
        valid: !has_errors,
        addon_id: installed.manifest.id,
        kind_hint,
        issues,
        checks_passed: passed,
    })
}

fn check_size_budget(dir: &Path, issues: &mut Vec<AddonCheckIssue>, passed: &mut Vec<String>) {
    let mut files = Vec::new();
    collect_files_sorted(dir, dir, &mut files);
    if files.len() > MAX_ADDON_ENTRIES {
        issues.push(AddonCheckIssue {
            severity: CheckSeverity::Error,
            file: None,
            message: format!("entry count {} exceeds limit {MAX_ADDON_ENTRIES}", files.len()),
        });
        return;
    }
    let mut total_bytes = 0u64;
    for (rel, full) in &files {
        let len = fs::metadata(full).map(|m| m.len()).unwrap_or(0);
        if len > MAX_ADDON_FILE_BYTES {
            issues.push(AddonCheckIssue {
                severity: CheckSeverity::Error,
                file: Some(rel.clone()),
                message: format!("file size {} bytes exceeds limit {MAX_ADDON_FILE_BYTES}", len),
            });
        }
        total_bytes = total_bytes.saturating_add(len);
    }
    if total_bytes > MAX_ADDON_TOTAL_BYTES {
        issues.push(AddonCheckIssue {
            severity: CheckSeverity::Error,
            file: None,
            message: format!("total uncompressed size {} exceeds limit {MAX_ADDON_TOTAL_BYTES}", total_bytes),
        });
    } else {
        passed.push(format!("archive budget ({} files, {} KB)", files.len(), total_bytes.div_ceil(1024)));
    }
}

fn validate_loaded_addon_contents(addon: &InstalledAddon, issues: &mut Vec<AddonCheckIssue>, passed: &mut Vec<String>) {
    let is_publication = addon.manifest.provides.iter().any(|p| p.eq_ignore_ascii_case("publication"));
    if is_publication && addon.profile.is_none() {
        issues.push(AddonCheckIssue {
            severity: CheckSeverity::Error,
            file: Some("profile.json".into()),
            message: "Publication add-ons must provide a valid profile.json".into(),
        });
    }
    if let Some(ref prof) = addon.profile {
        if crate::profiles::parse_page_size_mm(&prof.geometry.page_size).is_none() {
            issues.push(AddonCheckIssue {
                severity: CheckSeverity::Error,
                file: Some("profile.json".into()),
                message: format!(
                    "unsupported geometry.page_size `{}` (expected A4, B5, A5, Letter, or <W>x<H>mm)",
                    prof.geometry.page_size
                ),
            });
        }
        let routing = &prof.sheet_routing;
        let groups = [
            ("cover_patterns", &routing.cover_patterns),
            ("divider_patterns", &routing.divider_patterns),
            ("narrative_patterns", &routing.narrative_patterns),
            ("table_patterns", &routing.table_patterns),
            ("chart_patterns", &routing.chart_patterns),
            ("graphic_patterns", &routing.graphic_patterns),
        ];
        let mut regex_ok = true;
        for (field, pats) in groups {
            for pat in pats {
                if let Err(err) = Regex::new(pat) {
                    issues.push(AddonCheckIssue {
                        severity: CheckSeverity::Error,
                        file: Some("profile.json".into()),
                        message: format!("invalid regex in sheet_routing.{field} `{pat}`: {err}"),
                    });
                    regex_ok = false;
                }
            }
        }
        if regex_ok {
            passed.push("profile.json geometry & sheet_routing regexes".into());
        }
    }

    if addon.extensions.header_footer.is_some()
        || addon.extensions.page_numbering.is_some()
        || addon.extensions.paragraph_layout.is_some()
    {
        passed.push("extensions.json declarative layout specs".into());
    }
    if let Some(ref bp) = addon.blueprint {
        let mut bp_ok = true;
        let mut seen_ids = HashSet::new();
        for card in &bp.cards {
            if card.id.trim().is_empty() || !seen_ids.insert(card.id.to_ascii_lowercase()) {
                issues.push(AddonCheckIssue {
                    severity: CheckSeverity::Error,
                    file: Some("blueprint.json".into()),
                    message: format!("duplicate or empty blueprint card id `{}`", card.id),
                });
                bp_ok = false;
            }
            if !matches!(
                card.kind.trim().to_ascii_lowercase().replace('-', "_").as_str(),
                "cover" | "toc" | "divider" | "narrative" | "table" | "chart" | "map" | "map_chart" | "mapchart" | "image"
            ) {
                issues.push(AddonCheckIssue {
                    severity: CheckSeverity::Error,
                    file: Some("blueprint.json".into()),
                    message: format!("unsupported blueprint card kind `{}` on `{}`", card.kind, card.id),
                });
                bp_ok = false;
            }
        }
        if bp_ok && !bp.cards.is_empty() {
            passed.push(format!("blueprint.json ({} starter card(s))", bp.cards.len()));
        }
    }

    let templates = addon.list_cover_templates();
    let divider_templates = addon.list_divider_templates();
    let front_templates = addon.list_front_matter_templates();
    if is_publication && templates.is_empty() {
        issues.push(AddonCheckIssue {
            severity: CheckSeverity::Warning,
            file: addon.manifest.templates_dir.clone(),
            message: "Publication add-on has no cover templates under templates/covers/ (will fall back to plain cover)".into(),
        });
    }
    for (_name, tpl) in templates.iter().chain(divider_templates.iter()).chain(front_templates.iter()) {
        validate_designcraft_template(tpl, issues);
    }
    if !templates.is_empty() && !issues.iter().any(|i| i.severity == CheckSeverity::Error && i.file.as_deref().is_some_and(|f| f.ends_with(".designcraft"))) {
        passed.push(format!("{} cover template(s) validated", templates.len()));
    }
    if !divider_templates.is_empty() && !issues.iter().any(|i| i.severity == CheckSeverity::Error && i.file.as_deref().is_some_and(|f| f.ends_with(".designcraft"))) {
        passed.push(format!("{} divider template(s) validated", divider_templates.len()));
    }

    if let Some(maps_dir) = addon.maps_dir_path() {
        let mut map_count = 0usize;
        if let Ok(entries) = fs::read_dir(&maps_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("geojson") || e.eq_ignore_ascii_case("json")) {
                    map_count += 1;
                    match fs::read(&p).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) {
                        Some(v) if v.get("features").and_then(|f| f.as_array()).is_some() => {}
                        _ => issues.push(AddonCheckIssue {
                            severity: CheckSeverity::Error,
                            file: p.file_name().and_then(|n| n.to_str()).map(|n| format!("maps/{n}")),
                            message: "GeoJSON file is missing a valid `features` array".into(),
                        }),
                    }
                }
            }
        }
        if map_count > 0 {
            passed.push(format!("{map_count} GeoJSON map file(s) validated"));
        }
    }
}

fn validate_designcraft_template(path: &Path, issues: &mut Vec<AddonCheckIssue>) {
    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("template.designcraft").to_string();
    let Ok(file) = fs::File::open(path) else {
        issues.push(AddonCheckIssue {
            severity: CheckSeverity::Error,
            file: Some(fname),
            message: "cannot open .designcraft template".into(),
        });
        return;
    };
    let Ok(mut zip) = zip::ZipArchive::new(file) else {
        issues.push(AddonCheckIssue {
            severity: CheckSeverity::Error,
            file: Some(fname),
            message: "template is not a valid .designcraft ZIP archive".into(),
        });
        return;
    };
    let Ok(mut doc_entry) = zip.by_name("document.json") else {
        issues.push(AddonCheckIssue {
            severity: CheckSeverity::Error,
            file: Some(fname),
            message: "template archive is missing document.json".into(),
        });
        return;
    };
    let mut buf = String::new();
    if doc_entry.read_to_string(&mut buf).is_err() || serde_json::from_str::<serde_json::Value>(&buf).is_err() {
        issues.push(AddonCheckIssue {
            severity: CheckSeverity::Error,
            file: Some(fname),
            message: "template document.json is not valid JSON".into(),
        });
    }
}

/// Renders `previews/<id>-thumb.png` and `previews/<id>-preview.png` from the first
/// cover template in `source_dir` using `designcraft-render`, and ensures `manifest.thumbs_dir`
/// points to `"previews"`.
pub fn generate_addon_thumbnails(source_dir: &Path) -> Result<Vec<PathBuf>, String> {
    let addon = load_addon_dir(source_dir, true).map_err(|e| e.to_string())?;
    let covers = addon.list_cover_templates();
    let Some((_, tpl_path)) = covers.first() else {
        return Err("add-on has no .designcraft cover templates to render thumbnails from".into());
    };
    let mut session = designcraft_engine::Session::new();
    session
        .execute("file.open", &serde_json::json!({ "path": tpl_path.to_string_lossy() }))
        .map_err(|e| format!("open cover template {}: {e}", tpl_path.display()))?;
    let active = session.active().ok_or_else(|| "opened cover template has no active document".to_string())?;
    let page_h = active.doc.page(0).map(|pg| pg.bounds().height()).unwrap_or(841.89).max(1.0);

    let previews_rel = addon.manifest.thumbs_dir.as_deref().unwrap_or("previews");
    let previews_dir = source_dir.join(previews_rel);
    fs::create_dir_all(&previews_dir).map_err(|e| format!("create previews dir {}: {e}", previews_dir.display()))?;

    let mut renderer = designcraft_render::Renderer::new();
    let mut written = Vec::new();
    for (suffix, max_h) in [("thumb", 360.0_f64), ("preview", 800.0_f64)] {
        let scale = (max_h / page_h).clamp(0.15, 2.0);
        let rendered = renderer
            .render_page(&active.doc, &session.cache, 0, scale, false, &designcraft_render::RenderOptions::default())
            .ok_or_else(|| format!("render {suffix} image failed"))?;
        let png = rendered.to_png();
        if png.is_empty() {
            return Err(format!("PNG encoding returned empty buffer for {suffix}"));
        }
        let dest = previews_dir.join(format!("{}-{suffix}.png", addon.manifest.id));
        fs::write(&dest, png).map_err(|e| format!("write {}: {e}", dest.display()))?;
        written.push(dest);
    }

    if addon.manifest.thumbs_dir.is_none() {
        let mut updated = addon.manifest.clone();
        updated.thumbs_dir = Some(previews_rel.to_string());
        write_pretty_json(&source_dir.join("addon.json"), &updated)?;
    }
    Ok(written)
}

/// Packs an add-on directory into `<out_dir>/<id>.pgsaddon`, computing SHA-256 and generating a
/// matching `registry.json` entry.
pub fn pack_addon(source_dir: &Path, out_dir: &Path, market_base_url: Option<&str>) -> Result<AddonPackReport, String> {
    if let Ok(addon) = load_addon_dir(source_dir, false)
        && !addon.list_cover_templates().is_empty()
    {
        let previews_rel = addon.manifest.thumbs_dir.as_deref().unwrap_or("previews");
        let thumb_file = source_dir.join(previews_rel).join(format!("{}-thumb.png", addon.manifest.id));
        if !thumb_file.is_file() {
            let _ = generate_addon_thumbnails(source_dir);
        }
    }
    let check = check_addon(source_dir)?;
    if !check.valid {
        let errs: Vec<String> = check
            .issues
            .iter()
            .filter(|i| i.severity == CheckSeverity::Error)
            .map(|i| i.message.clone())
            .collect();
        return Err(format!("add-on check failed: {}", errs.join("; ")));
    }
    let addon = load_addon_dir(source_dir, false).map_err(|e| e.to_string())?;
    fs::create_dir_all(out_dir).map_err(|e| format!("create output dir {}: {e}", out_dir.display()))?;

    let mut files = Vec::new();
    collect_files_sorted(source_dir, source_dir, &mut files);
    let mut seen = HashSet::new();
    let archive_path = out_dir.join(format!("{}.pgsaddon", addon.manifest.id));
    let tmp_path = out_dir.join(format!("{}.pgsaddon.tmp", addon.manifest.id));

    {
        let file = fs::File::create(&tmp_path).map_err(|e| format!("create {}: {e}", tmp_path.display()))?;
        let mut writer = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (rel, full) in &files {
            if !seen.insert(rel.clone()) {
                continue;
            }
            let bytes = fs::read(full).map_err(|e| format!("read {}: {e}", full.display()))?;
            writer.start_file(rel, options).map_err(|e| format!("zip entry {rel}: {e}"))?;
            writer.write_all(&bytes).map_err(|e| format!("zip write {rel}: {e}"))?;
        }
        writer.finish().map_err(|e| format!("finalize zip: {e}"))?;
    }
    fs::rename(&tmp_path, &archive_path).map_err(|e| format!("move {}: {e}", archive_path.display()))?;

    let zip_bytes = fs::read(&archive_path).map_err(|e| format!("read {}: {e}", archive_path.display()))?;
    let size_bytes = zip_bytes.len() as u64;
    let mut hasher = Sha256::new();
    hasher.update(&zip_bytes);
    let sha256 = format!("{:x}", hasher.finalize());

    let base = market_base_url.unwrap_or("https://diorz38.github.io/pgs-addons-market").trim_end_matches('/');
    let id = &addon.manifest.id;
    let provides = if !addon.manifest.provides.is_empty() {
        addon.manifest.provides.clone()
    } else if addon.profile.is_some() {
        vec!["Publication".to_string()]
    } else {
        vec!["Add-on".to_string()]
    };

    let registry_entry = MarketAddonEntry {
        id: id.clone(),
        name: addon.manifest.name.clone(),
        version: addon.manifest.version.clone(),
        min_pgs_version: addon.manifest.min_pgs_version.clone().or_else(|| Some("0.11.0".into())),
        author: addon.manifest.author.clone().unwrap_or_else(|| "Community Author".into()),
        description: addon.manifest.description.clone(),
        note: addon.manifest.note.clone(),
        provides,
        access: "free".into(),
        price_label: None,
        buy_url: None,
        download_url: Some(format!("{base}/addons/{id}.pgsaddon")),
        sha256: Some(sha256.clone()),
        size_bytes: Some(size_bytes),
        thumbnail_url: Some(format!("{base}/previews/{id}-thumb.png")),
        preview_urls: vec![format!("{base}/previews/{id}-preview.png")],
        featured: false,
        updated_at: None,
        changelog: None,
    };

    Ok(AddonPackReport {
        archive_path,
        sha256,
        size_bytes,
        file_count: files.len(),
        registry_entry,
    })
}

fn collect_files_sorted(root: &Path, cur: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(cur) else { return };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with('.') || name.eq_ignore_ascii_case("Thumbs.db") || name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        if p.is_dir() {
            collect_files_sorted(root, &p, out);
        } else if p.is_file()
            && let Ok(rel) = p.strip_prefix(root)
        {
            let slash_rel = rel.to_string_lossy().replace('\\', "/");
            out.push((slash_rel, p));
        }
    }
}

/// Builds a self-contained synthetic [`OpenedProject`] exercising Cover, optional TOC, optional
/// Divider, Narrative, Table, and Chart cards against the given profile and language.
pub fn build_synthetic_sample_project(profile: &PubgenProfile, _ext: Option<&AddonProfileExtensions>, language: Language) -> OpenedProject {
    let mut cards = Vec::new();
    let mut content = ProjectContent::default();

    let mut cov_settings = BTreeMap::new();
    cov_settings.insert("title".into(), serde_json::json!(profile.name));
    cov_settings.insert("title_en".into(), serde_json::json!("Sample Publication Preview"));
    cov_settings.insert("agency".into(), serde_json::json!("PGS Add-ons Authoring"));
    cov_settings.insert("year".into(), serde_json::json!("2026"));
    cov_settings.insert("release_no".into(), serde_json::json!("01/2026"));
    cov_settings.insert("release_date".into(), serde_json::json!("1 Oktober 2026"));
    cov_settings.insert("point".into(), serde_json::json!("Synthetic sample ringkasan poin utama untuk uji kompilasi add-on."));
    cards.push(PublicationCard {
        id: "COV".into(),
        title: profile.name.clone(),
        kind: CardKind::Cover,
        scope: CardScope::NewPage,
        source: None,
        card_source: None,
        settings: cov_settings,
    });

    if profile.structure.has_front_matter {
        cards.push(PublicationCard {
            id: "T01".into(),
            title: profile.nomenclature.toc_title.clone(),
            kind: CardKind::Toc,
            scope: CardScope::NewPage,
            source: None,
            card_source: None,
            settings: BTreeMap::new(),
        });
    }

    if profile.structure.require_chapter_dividers {
        let mut div_settings = BTreeMap::new();
        div_settings.insert("title_en".into(), serde_json::json!("Chapter 1 Overview"));
        div_settings.insert("chapter_id".into(), serde_json::json!("01"));
        cards.push(PublicationCard {
            id: "D01".into(),
            title: "Bab 1 Ringkasan Umum".into(),
            kind: CardKind::Divider,
            scope: CardScope::NewPage,
            source: None,
            card_source: None,
            settings: div_settings,
        });
    }

    let rtf_id = b"{\\rtf1\\ansi\\deff0{\\fonttbl{\\f0 Lato;}}{\\pard\\fs28 Analisis Utama\\par}{\\pard\\fs20 Subbagian Ringkasan\\par}{\\pard Ini adalah paragraf contoh otomatis untuk memverifikasi font, margin, ukuran kertas, serta header/footer dari add-on.\\par}}";
    content.text.push(("U1.rtf".into(), rtf_id.to_vec()));
    let mut u1_settings = BTreeMap::new();
    u1_settings.insert("chapter_id".into(), serde_json::json!("01"));
    cards.push(PublicationCard {
        id: "U1".into(),
        title: "Analisis Utama".into(),
        kind: CardKind::Narrative,
        scope: if profile.structure.require_chapter_dividers { CardScope::NewPage } else { CardScope::NewObject },
        source: Some("U1.rtf".into()),
        card_source: Some(CardSource::ExternalPath("U1.rtf".into())),
        settings: u1_settings,
    });

    let csv_table = b"Kategori,2024,2025,2026\nTanaman Pangan,102.4,105.1,108.6\nHortikultura,99.8,101.2,104.0\nJumlah,101.1,103.2,106.3\nSumber: Data Contoh Add-on Maker\n";
    content.csv.push(("T1.csv".into(), csv_table.to_vec()));
    let mut t1_settings = BTreeMap::new();
    t1_settings.insert("chapter_id".into(), serde_json::json!("01"));
    cards.push(PublicationCard {
        id: "T1".into(),
        title: format!("{} 1 Indikator Contoh", profile.nomenclature.table_prefix),
        kind: CardKind::Table,
        scope: if profile.structure.require_chapter_dividers { CardScope::NewPage } else { CardScope::NewObject },
        source: Some("csv/T1.csv".into()),
        card_source: None,
        settings: t1_settings,
    });

    let chart_data = crate::native_docs::ChartData {
        archetype: "bar_clustered".into(),
        title_id: format!("{} 1 Tren Indikator", profile.nomenclature.chart_prefix),
        title_en: Some("Chart 1 Indicator Trend".into()),
        subtitle_id: None,
        subtitle_en: None,
        categories: vec!["2024".into(), "2025".into(), "2026".into()],
        series: vec![ChartSeries { name: "Indeks".into(), values: vec![101.1, 103.2, 106.3] }],
        map_geojson_id: None,
    };
    let _ = content.put_chart("C1", &chart_data);
    let mut c1_settings = BTreeMap::new();
    c1_settings.insert("chapter_id".into(), serde_json::json!("01"));
    cards.push(PublicationCard {
        id: "C1".into(),
        title: format!("{} 1 Tren Indikator", profile.nomenclature.chart_prefix),
        kind: CardKind::Chart,
        scope: if profile.structure.require_chapter_dividers { CardScope::NewPage } else { CardScope::NewObject },
        source: None,
        card_source: Some(CardSource::EmbeddedChart("C1.json".into())),
        settings: c1_settings,
    });

    OpenedProject {
        manifest: ProjectManifest {
            format_version: PUBGEN_FORMAT_VERSION,
            name: profile.name.clone(),
            template: false,
            slots: Vec::new(),
            catalog: None,
        },
        metadata: PublicationMetadata {
            profile_id: profile.id.clone(),
            layout: if profile.geometry.facing_pages { PageLayout::Double } else { PageLayout::Single },
            language,
            title: profile.name.clone(),
            title_en: Some("Sample Publication Preview".into()),
            cards,
            extra: BTreeMap::new(),
        },
        glossary: Glossary::default(),
        tm: TranslationMemory::default(),
        content,
    }
}

/// Writes [`build_synthetic_sample_project`] to a `.pubgen` container at `dest`.
pub fn write_synthetic_sample_pubgen(profile: &PubgenProfile, ext: Option<&AddonProfileExtensions>, language: Language, dest: &Path) -> Result<(), String> {
    let opened = build_synthetic_sample_project(profile, ext, language);
    save_pubgen(
        dest,
        &opened.manifest,
        &opened.metadata,
        &opened.glossary,
        &opened.tm,
        &opened.content,
    )
    .map_err(|e| format!("save synthetic sample: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaffold_check_and_pack_publication_addon_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let src_root = tmp.path().join("work");
        let opts = ScaffoldOptions {
            id: "test-pub".into(),
            name: "Test Publication".into(),
            author: "Tester".into(),
            note: "Sample add-on package.".into(),
            description: "Verification pack.".into(),
            kind: AddonKind::Publication,
            out_dir: src_root,
        };
        let addon_dir = scaffold_addon(&opts).unwrap();
        let check = check_addon(&addon_dir).unwrap();
        assert!(check.valid, "scaffolded publication add-on must pass check: {:?}", check.issues);

        let dist_dir = tmp.path().join("dist");
        let packed = pack_addon(&addon_dir, &dist_dir, None).unwrap();
        assert!(packed.archive_path.is_file());
        assert_eq!(packed.sha256.len(), 64);
        assert_eq!(packed.registry_entry.provides, vec!["Publication".to_string()]);
        let thumb_ok = fs::read(addon_dir.join("previews/test-pub-thumb.png")).is_ok_and(|b| b.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(thumb_ok, "thumb must be a valid PNG");
        let prev_ok = fs::read(addon_dir.join("previews/test-pub-preview.png")).is_ok_and(|b| b.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(prev_ok, "preview must be a valid PNG");

        let check_zip = check_addon(&packed.archive_path).unwrap();
        assert!(check_zip.valid, "packed .pgsaddon must pass check: {:?}", check_zip.issues);
        assert!(
            check_zip.checks_passed.iter().any(|c| c.contains("blueprint.json")),
            "blueprint.json must be validated: {:?}",
            check_zip.checks_passed
        );

        let install_root = tmp.path().join("installed");
        fs::create_dir_all(&install_root).unwrap();
        install_addon_zip(&packed.archive_path, &install_root).unwrap();
        let seeded = crate::ProfileService::seed_cards_with_addons("test-pub", Some(&install_root));
        assert_eq!(seeded.first().map(|c| c.id.as_str()), Some("COV"));
        assert_eq!(seeded.len(), default_publication_blueprint().cards.len());
    }
}
