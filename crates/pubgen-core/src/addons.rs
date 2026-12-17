//! Data-driven add-on packages (`.pgsaddon`) and declarative profile extensions.
//!
//! Supports Tier 1 (profiles, templates, themes, glossaries, sample files) and Tier 2
//! (non-secret AI proxy provider presets), plus the 4 declarative extension blocks
//! (`header_footer`, `page_numbering`, `paragraph_layout`, `slots`) so built-in
//! publications such as `bps_brs` and `bps_dda` can share the exact same schema as
//! external add-ons.

use crate::profiles::PubgenProfile;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// Current supported `addon.json` schema version.
pub const ADDON_SCHEMA_VERSION: u32 = 1;

/// Hard security limits for `.pgsaddon` ZIP archives.
pub const MAX_ADDON_ENTRIES: usize = 256;
pub const MAX_ADDON_FILE_BYTES: u64 = 32 * 1024 * 1024; // 32 MiB
pub const MAX_ADDON_TOTAL_BYTES: u64 = 128 * 1024 * 1024; // 128 MiB

/// Built-in profile IDs that external add-ons may not overwrite.
pub const RESERVED_PROFILE_IDS: &[&str] = &["bps_dda", "corporate_annual", "academic_monograph"];

/// Keys forbidden inside `ai_providers.json` to keep credentials out of add-on packs.
const FORBIDDEN_SECRET_KEYS: &[&str] = &["api_key", "apikey", "token", "access_token", "secret", "password", "authorization"];

#[derive(Debug, thiserror::Error)]
pub enum AddonError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ZIP archive error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("JSON parse error in {file}: {source}")]
    Json {
        file: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("invalid add-on manifest: {0}")]
    InvalidManifest(String),
    #[error("unsafe path in add-on: {0}")]
    UnsafePath(String),
    #[error("add-on archive exceeds safety limit: {0}")]
    LimitExceeded(String),
    #[error("add-on '{0}' uses a reserved built-in ID")]
    ReservedId(String),
    #[error("forbidden secret field '{field}' found in {file}; store credentials in the OS keyring instead")]
    SecretField { file: String, field: String },
    #[error("add-on '{0}' is not installed")]
    NotFound(String),
}

/// Top-level `addon.json` manifest inside a `.pgsaddon` package or unpacked directory.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AddonManifest {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub min_pgs_version: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub provides: Vec<String>,
    #[serde(default)]
    pub description: String,
    pub note: String,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub templates_dir: Option<String>,
    #[serde(default)]
    pub themes: Option<String>,
    #[serde(default)]
    pub glossary: Option<String>,
    #[serde(default)]
    pub thumbs_dir: Option<String>,
    #[serde(default)]
    pub maps_dir: Option<String>,
    #[serde(default)]
    pub ai_providers: Option<String>,
    #[serde(default)]
    pub ai_cover_presets: Option<String>,
    #[serde(default)]
    pub samples_dir: Option<String>,
    #[serde(default)]
    pub blueprint: Option<String>,
}

fn default_schema_version() -> u32 {
    ADDON_SCHEMA_VERSION
}

impl AddonManifest {
    /// Validate schema version, identifier format, reserved IDs, and relative paths.
    pub fn validate(&self, allow_reserved_id: bool) -> Result<(), AddonError> {
        if self.schema_version != ADDON_SCHEMA_VERSION {
            return Err(AddonError::InvalidManifest(format!("unsupported schema_version {} (expected {ADDON_SCHEMA_VERSION})", self.schema_version)));
        }
        validate_addon_id(&self.id, allow_reserved_id)?;
        if self.name.trim().is_empty() {
            return Err(AddonError::InvalidManifest("name must not be empty".into()));
        }
        if self.version.trim().is_empty() {
            return Err(AddonError::InvalidManifest("version must not be empty".into()));
        }
        if self.note.trim().is_empty() {
            return Err(AddonError::InvalidManifest("note must not be empty".into()));
        }
        for rel in [
            &self.profile,
            &self.templates_dir,
            &self.themes,
            &self.glossary,
            &self.thumbs_dir,
            &self.maps_dir,
            &self.ai_providers,
            &self.ai_cover_presets,
            &self.samples_dir,
            &self.blueprint,
        ]
        .into_iter()
        .flatten()
        {
            validate_relative_path(rel)?;
        }
        Ok(())
    }
}

/// Transport kind for a declarative AI provider preset.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AiProviderKind {
    #[default]
    OpenaiCompatible,
    CloudflareWorkersAi,
}

/// Authentication scheme expected by an AI provider preset (no secret value is stored here).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AiAuthType {
    #[default]
    Bearer,
    None,
    SimentorManaged,
}

/// One non-secret AI proxy / endpoint preset declared in `ai_providers.json`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiProviderPreset {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub kind: AiProviderKind,
    pub base_url: String,
    #[serde(default)]
    pub default_model: Option<String>,
    #[serde(default)]
    pub auth_type: AiAuthType,
}

/// Wrapper struct for `ai_providers.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiProvidersFile {
    #[serde(default)]
    pub providers: Vec<AiProviderPreset>,
}

/// One colour theme preset contributed by an add-on's `themes.json`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AddonThemePreset {
    pub name: String,
    pub primary: String,
    pub accent: String,
    pub dark: String,
}

/// Picks the theme preset matching `preferred` (case-insensitive name), or falls back to the first entry.
pub fn resolve_theme_preset<'a>(themes: &'a [AddonThemePreset], preferred: &str) -> Option<&'a AddonThemePreset> {
    let pref = preferred.trim();
    if !pref.is_empty()
        && let Some(matched) = themes.iter().find(|t| t.name.trim().eq_ignore_ascii_case(pref))
    {
        return Some(matched);
    }
    themes.first()
}

/// One AI cover style preset contributed by an add-on's `ai_cover_presets.json`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AddonAiCoverPreset {
    pub name: String,
    pub style_words: String,
    #[serde(default)]
    pub description: String,
}

/// Declarative running header/footer configuration for a publication add-on.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct HeaderFooterSpec {
    pub style: String,
    #[serde(default)]
    pub double_sided: bool,
    #[serde(default)]
    pub header_single: String,
    #[serde(default)]
    pub header_left: String,
    #[serde(default)]
    pub header_right: String,
    #[serde(default)]
    pub footer_single: String,
    #[serde(default)]
    pub footer_left: String,
    #[serde(default)]
    pub footer_right: String,
    #[serde(default)]
    pub header_rule: bool,
    #[serde(default)]
    pub footer_rule: bool,
    #[serde(default)]
    pub top_accent_bar: bool,
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default)]
    pub font_size_pt: Option<f64>,
    #[serde(default)]
    pub folio_outside_inner_margin: bool,
    /// Optional section/heading markers (case-insensitive substrings). Every page before
    /// the first matching page is left without a running header/footer master.
    #[serde(default)]
    pub blank_before_markers: Vec<String>,
}

/// Declarative page numbering & section marker rules for a publication add-on.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageNumberingSpec {
    #[serde(default)]
    pub front_matter_style: Option<String>,
    #[serde(default)]
    pub front_matter_start: Option<u32>,
    #[serde(default)]
    pub body_style: Option<String>,
    #[serde(default)]
    pub body_start: Option<u32>,
    #[serde(default)]
    pub section_marker_template: Option<String>,
    #[serde(default)]
    pub exclude_back_cover: bool,
}

/// Declarative narrative/paragraph layout settings for a publication add-on.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ParagraphLayoutSpec {
    #[serde(default = "default_one")]
    pub columns: u8,
    #[serde(default)]
    pub bilingual_paired_columns: bool,
    #[serde(default)]
    pub heading_font: Option<String>,
    #[serde(default)]
    pub heading_size_pt: Option<f64>,
    #[serde(default)]
    pub body_font: Option<String>,
    #[serde(default)]
    pub body_size_pt: Option<f64>,
    #[serde(default)]
    pub table_font_size_pt: Option<f64>,
    #[serde(default)]
    pub table_gap_below_title_pt: Option<f64>,
    #[serde(default)]
    pub space_after_pt: Option<f64>,
    #[serde(default)]
    pub tight_wrap_images: bool,
    #[serde(default)]
    pub anchor_signature: bool,
}

fn default_one() -> u8 {
    1
}

/// One declared text/asset slot and its optional character budget.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SlotSpec {
    pub name: String,
    #[serde(default)]
    pub budget: Option<usize>,
    #[serde(default)]
    pub required: bool,
}

/// Combined 4-block declarative extensions enabling built-in BRS/DDA parity.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct AddonProfileExtensions {
    #[serde(default)]
    pub header_footer: Option<HeaderFooterSpec>,
    #[serde(default)]
    pub page_numbering: Option<PageNumberingSpec>,
    #[serde(default)]
    pub paragraph_layout: Option<ParagraphLayoutSpec>,
    #[serde(default)]
    pub slots: Vec<SlotSpec>,
}

/// One starter publication card declared in an add-on's `blueprint.json`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlueprintCardSpec {
    pub id: String,
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub new_page: Option<bool>,
    #[serde(default)]
    pub settings: std::collections::BTreeMap<String, String>,
}

/// Optional starter card stack (`blueprint.json`) bundled with a `"Publication"` add-on.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AddonBlueprint {
    #[serde(default)]
    pub cards: Vec<BlueprintCardSpec>,
}

/// Self-contained add-on profile/extension snapshot embedded inside a `.pubgen` container
/// so headless and cross-machine compiles reproduce the add-on's layout rules without
/// requiring the add-on to be installed globally.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AddonContainerSnapshot {
    pub addon_id: String,
    #[serde(default)]
    pub addon_version: String,
    pub profile: Option<PubgenProfile>,
    #[serde(default)]
    pub extensions: AddonProfileExtensions,
    #[serde(default)]
    pub blueprint: Option<AddonBlueprint>,
    #[serde(default)]
    pub themes: Vec<AddonThemePreset>,
}

/// A validated add-on loaded from disk (`config_dir/Addons/<id>/`).
#[derive(Clone, Debug)]
pub struct InstalledAddon {
    pub manifest: AddonManifest,
    pub root_dir: PathBuf,
    pub profile: Option<PubgenProfile>,
    pub extensions: AddonProfileExtensions,
    pub blueprint: Option<AddonBlueprint>,
    pub ai_providers: Vec<AiProviderPreset>,
    pub themes: Vec<AddonThemePreset>,
    pub ai_cover_presets: Vec<AddonAiCoverPreset>,
}

impl InstalledAddon {
    /// Resolve a relative template path inside this add-on's `templates_dir`, if it exists.
    pub fn resolve_template(&self, relative_spec: &str) -> Option<PathBuf> {
        let dir_rel = self.manifest.templates_dir.as_deref()?;
        if validate_relative_path(relative_spec).is_err() {
            return None;
        }
        let base = self.root_dir.join(dir_rel);
        let direct = base.join(relative_spec);
        if direct.is_file() {
            return Some(direct);
        }
        if !relative_spec.ends_with(".designcraft") {
            let with_ext = base.join(format!("{relative_spec}.designcraft"));
            if with_ext.is_file() {
                return Some(with_ext);
            }
        }
        None
    }

    /// List cover templates (`<templates_dir>/covers/*.designcraft`) sorted by file stem.
    pub fn list_cover_templates(&self) -> Vec<(String, PathBuf)> {
        self.list_templates_in("covers")
    }

    /// List divider templates (`<templates_dir>/dividers/*.designcraft`) sorted by file stem.
    pub fn list_divider_templates(&self) -> Vec<(String, PathBuf)> {
        self.list_templates_in("dividers")
    }

    /// List front-matter templates (`<templates_dir>/front_matter/*.designcraft`) sorted by file stem.
    pub fn list_front_matter_templates(&self) -> Vec<(String, PathBuf)> {
        self.list_templates_in("front_matter")
    }

    fn list_templates_in(&self, subdir: &str) -> Vec<(String, PathBuf)> {
        let Some(dir_rel) = self.manifest.templates_dir.as_deref() else {
            return Vec::new();
        };
        let target_dir = self.root_dir.join(dir_rel).join(subdir);
        let Ok(entries) = std::fs::read_dir(target_dir) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("designcraft"))
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            {
                out.push((stem.to_string(), path));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// Return the resolved `thumbs_dir` path if it exists on disk.
    pub fn thumbs_dir_path(&self) -> Option<PathBuf> {
        let rel = self.manifest.thumbs_dir.as_deref()?;
        let p = self.root_dir.join(rel);
        p.is_dir().then_some(p)
    }

    /// Return the resolved `maps_dir` path if it exists on disk.
    pub fn maps_dir_path(&self) -> Option<PathBuf> {
        let rel = self.manifest.maps_dir.as_deref()?;
        let p = self.root_dir.join(rel);
        p.is_dir().then_some(p)
    }

    /// Resolve a thumbnail image by stem inside this add-on's `thumbs_dir`.
    pub fn resolve_thumb(&self, stem: &str) -> Option<PathBuf> {
        let dir = self.thumbs_dir_path()?;
        if validate_relative_path(stem).is_err() {
            return None;
        }
        let direct = dir.join(stem);
        if direct.is_file() {
            return Some(direct);
        }
        for ext in ["png", "jpg", "jpeg", "webp", "gif"] {
            let candidate = dir.join(format!("{stem}.{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }

    /// Resolve a GeoJSON map file by name or ID inside this add-on's `maps_dir`.
    pub fn resolve_map(&self, name: &str) -> Option<PathBuf> {
        let dir = self.maps_dir_path()?;
        if validate_relative_path(name).is_err() {
            return None;
        }
        let direct = dir.join(name);
        if direct.is_file() {
            return Some(direct);
        }
        if !name.to_ascii_lowercase().ends_with(".geojson") {
            let with_ext = dir.join(format!("{name}.geojson"));
            if with_ext.is_file() {
                return Some(with_ext);
            }
        }
        None
    }

    /// Return the glossary file path if declared and present on disk.
    pub fn glossary_path(&self) -> Option<PathBuf> {
        let rel = self.manifest.glossary.as_deref()?;
        let p = self.root_dir.join(rel);
        p.is_file().then_some(p)
    }

    /// Return the themes file path if declared and present on disk.
    pub fn themes_path(&self) -> Option<PathBuf> {
        let rel = self.manifest.themes.as_deref()?;
        let p = self.root_dir.join(rel);
        p.is_file().then_some(p)
    }

    /// Return the AI cover presets file path if declared and present on disk.
    pub fn ai_cover_presets_path(&self) -> Option<PathBuf> {
        let rel = self.manifest.ai_cover_presets.as_deref()?;
        let p = self.root_dir.join(rel);
        p.is_file().then_some(p)
    }
}

/// Validate an add-on identifier (`a-z`, `0-9`, `-`, `_`; 1..=64 chars).
pub fn validate_addon_id(id: &str, allow_reserved_id: bool) -> Result<(), AddonError> {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(AddonError::InvalidManifest("id must be 1..=64 ASCII characters".into()));
    }
    let valid_chars = trimmed.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !valid_chars || !trimmed.chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) {
        return Err(AddonError::InvalidManifest(format!("id '{trimmed}' must start with an ASCII letter/digit and contain only [a-z0-9_-]")));
    }
    if !allow_reserved_id && RESERVED_PROFILE_IDS.contains(&trimmed) {
        return Err(AddonError::ReservedId(trimmed.to_string()));
    }
    Ok(())
}

/// Validate that `raw` is a clean relative path without `..`, root prefixes, or Windows drive letters.
pub fn validate_relative_path(raw: &str) -> Result<PathBuf, AddonError> {
    if raw.trim().is_empty() || raw.contains('\0') {
        return Err(AddonError::UnsafePath(raw.to_string()));
    }
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') {
        return Err(AddonError::UnsafePath(raw.to_string()));
    }
    let mut clean = PathBuf::new();
    for comp in Path::new(&normalized).components() {
        match comp {
            Component::Normal(seg) => {
                let s = seg.to_string_lossy();
                if s.contains(':') {
                    return Err(AddonError::UnsafePath(raw.to_string()));
                }
                clean.push(seg);
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AddonError::UnsafePath(raw.to_string()));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(AddonError::UnsafePath(raw.to_string()));
    }
    Ok(clean)
}

fn check_json_for_secret_keys(value: &serde_json::Value, file: &str) -> Result<(), AddonError> {
    match value {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let lower = k.to_ascii_lowercase();
                if FORBIDDEN_SECRET_KEYS.contains(&lower.as_str()) {
                    return Err(AddonError::SecretField { file: file.to_string(), field: k.clone() });
                }
                check_json_for_secret_keys(v, file)?;
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                check_json_for_secret_keys(item, file)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Parse and validate `ai_providers.json`, rejecting any forbidden credential keys.
pub fn parse_ai_providers_json(bytes: &[u8], file_label: &str) -> Result<Vec<AiProviderPreset>, AddonError> {
    let raw: serde_json::Value = serde_json::from_slice(bytes).map_err(|source| AddonError::Json { file: file_label.to_string(), source })?;
    check_json_for_secret_keys(&raw, file_label)?;
    let parsed: AiProvidersFile = serde_json::from_value(raw).map_err(|source| AddonError::Json { file: file_label.to_string(), source })?;
    Ok(parsed.providers)
}

/// Parse `themes.json`, accepting either `[...]` or `{"themes": [...]}`.
pub fn parse_themes_json(bytes: &[u8]) -> Vec<AddonThemePreset> {
    let Ok(raw) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return Vec::new();
    };
    let arr = match raw {
        serde_json::Value::Array(items) => items,
        serde_json::Value::Object(mut map) => match map.remove("themes") {
            Some(serde_json::Value::Array(items)) => items,
            _ => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    arr.into_iter().filter_map(|v| serde_json::from_value::<AddonThemePreset>(v).ok()).filter(|t| !t.name.trim().is_empty()).collect()
}

/// Parse `ai_cover_presets.json`, accepting either `[...]` or `{"presets": [...]}`.
pub fn parse_ai_cover_presets_json(bytes: &[u8]) -> Vec<AddonAiCoverPreset> {
    let Ok(raw) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return Vec::new();
    };
    let arr = match raw {
        serde_json::Value::Array(items) => items,
        serde_json::Value::Object(mut map) => match map.remove("presets") {
            Some(serde_json::Value::Array(items)) => items,
            _ => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    arr.into_iter()
        .filter_map(|v| serde_json::from_value::<AddonAiCoverPreset>(v).ok())
        .filter(|p| !p.name.trim().is_empty() && !p.style_words.trim().is_empty())
        .collect()
}

/// Load a single unpacked add-on directory.
pub fn load_addon_dir(root_dir: &Path, allow_reserved_id: bool) -> Result<InstalledAddon, AddonError> {
    let manifest_path = root_dir.join("addon.json");
    let manifest_bytes = std::fs::read(&manifest_path)?;
    let manifest: AddonManifest = serde_json::from_slice(&manifest_bytes).map_err(|source| AddonError::Json { file: "addon.json".into(), source })?;
    manifest.validate(allow_reserved_id)?;

    let mut profile = None;
    let mut extensions = AddonProfileExtensions::default();
    if let Some(ref prof_rel) = manifest.profile {
        let prof_path = root_dir.join(validate_relative_path(prof_rel)?);
        if prof_path.is_file() {
            let bytes = std::fs::read(&prof_path)?;
            let raw: serde_json::Value = serde_json::from_slice(&bytes).map_err(|source| AddonError::Json { file: prof_rel.clone(), source })?;
            if raw.get("geometry").is_some() {
                let mut p: PubgenProfile =
                    serde_json::from_value(raw.clone()).map_err(|source| AddonError::Json { file: prof_rel.clone(), source })?;
                p.sanitize();
                profile = Some(p);
            }
            extensions = serde_json::from_value(raw).unwrap_or_default();
        }
    }
    if extensions.header_footer.is_none()
        && extensions.page_numbering.is_none()
        && extensions.paragraph_layout.is_none()
        && extensions.slots.is_empty()
    {
        let sibling_ext = root_dir.join("extensions.json");
        if sibling_ext.is_file()
            && let Ok(bytes) = std::fs::read(&sibling_ext)
        {
            extensions = serde_json::from_slice(&bytes).unwrap_or_default();
        }
    }

    let ai_providers = if let Some(ref ai_rel) = manifest.ai_providers {
        let ai_path = root_dir.join(validate_relative_path(ai_rel)?);
        if ai_path.is_file() {
            let bytes = std::fs::read(&ai_path)?;
            parse_ai_providers_json(&bytes, ai_rel)?
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    let themes = if let Some(ref rel) = manifest.themes {
        let p = root_dir.join(validate_relative_path(rel)?);
        if p.is_file() { std::fs::read(&p).map(|b| parse_themes_json(&b)).unwrap_or_default() } else { Vec::new() }
    } else {
        Vec::new()
    };

    let ai_cover_presets = if let Some(ref rel) = manifest.ai_cover_presets {
        let p = root_dir.join(validate_relative_path(rel)?);
        if p.is_file() { std::fs::read(&p).map(|b| parse_ai_cover_presets_json(&b)).unwrap_or_default() } else { Vec::new() }
    } else {
        Vec::new()
    };

    let blueprint = if let Some(ref rel) = manifest.blueprint {
        let p = root_dir.join(validate_relative_path(rel)?);
        if p.is_file() {
            let bytes = std::fs::read(&p)?;
            Some(serde_json::from_slice::<AddonBlueprint>(&bytes).map_err(|source| AddonError::Json { file: rel.clone(), source })?)
        } else {
            None
        }
    } else {
        let sibling_bp = root_dir.join("blueprint.json");
        if sibling_bp.is_file() {
            let bytes = std::fs::read(&sibling_bp)?;
            Some(serde_json::from_slice::<AddonBlueprint>(&bytes).map_err(|source| AddonError::Json { file: "blueprint.json".into(), source })?)
        } else {
            None
        }
    };

    Ok(InstalledAddon { manifest, root_dir: root_dir.to_path_buf(), profile, extensions, blueprint, ai_providers, themes, ai_cover_presets })
}

/// Scan `addons_dir` and return all valid installed add-ons sorted by ID.
/// Invalid subdirectories are skipped with a warning log.
pub fn scan_addons_dir(addons_dir: &Path) -> Vec<InstalledAddon> {
    let Ok(entries) = std::fs::read_dir(addons_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() || !path.join("addon.json").is_file() {
            continue;
        }
        match load_addon_dir(&path, false) {
            Ok(addon) => out.push(addon),
            Err(e) => log::warn!("skipping invalid add-on in {}: {e}", path.display()),
        }
    }
    out.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    out
}

/// Safely validate and extract a `.pgsaddon` ZIP archive into `addons_dir/<id>/`.
pub fn install_addon_zip(zip_path: &Path, addons_dir: &Path) -> Result<InstalledAddon, AddonError> {
    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    if archive.len() > MAX_ADDON_ENTRIES {
        return Err(AddonError::LimitExceeded(format!("too many entries ({} > {MAX_ADDON_ENTRIES})", archive.len())));
    }

    // First pass: validate every entry path and read `addon.json`.
    let mut manifest_bytes: Option<Vec<u8>> = None;
    let mut declared_total: u64 = 0;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let raw_name = entry.name()?.into_owned();
        if entry.is_dir() {
            let _ = validate_relative_path(raw_name.trim_end_matches('/'));
            continue;
        }
        let rel = validate_relative_path(&raw_name)?;
        if entry.size() > MAX_ADDON_FILE_BYTES {
            return Err(AddonError::LimitExceeded(format!("entry '{raw_name}' exceeds {MAX_ADDON_FILE_BYTES} bytes")));
        }
        declared_total = declared_total.saturating_add(entry.size());
        if declared_total > MAX_ADDON_TOTAL_BYTES {
            return Err(AddonError::LimitExceeded(format!("archive exceeds {MAX_ADDON_TOTAL_BYTES} bytes")));
        }
        if rel == Path::new("addon.json") {
            let mut buf = Vec::new();
            entry.by_ref().take(MAX_ADDON_FILE_BYTES + 1).read_to_end(&mut buf)?;
            manifest_bytes = Some(buf);
        }
    }

    let manifest_bytes = manifest_bytes.ok_or_else(|| AddonError::InvalidManifest("missing addon.json at archive root".into()))?;
    let manifest: AddonManifest = serde_json::from_slice(&manifest_bytes).map_err(|source| AddonError::Json { file: "addon.json".into(), source })?;
    manifest.validate(false)?;

    std::fs::create_dir_all(addons_dir)?;
    let stage_dir = tempfile::tempdir_in(addons_dir)?;
    let mut written_total: u64 = 0;

    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let raw_name = entry.name()?.into_owned();
        let rel = validate_relative_path(&raw_name)?;
        let target = stage_dir.path().join(&rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = std::fs::File::create(&target)?;
        let mut limited = entry.take(MAX_ADDON_FILE_BYTES + 1);
        let copied = std::io::copy(&mut limited, &mut out)?;
        if copied > MAX_ADDON_FILE_BYTES {
            return Err(AddonError::LimitExceeded(format!("entry exceeds {MAX_ADDON_FILE_BYTES} bytes")));
        }
        written_total = written_total.saturating_add(copied);
        if written_total > MAX_ADDON_TOTAL_BYTES {
            return Err(AddonError::LimitExceeded(format!("archive exceeds {MAX_ADDON_TOTAL_BYTES} bytes")));
        }
    }

    // Validate the staged contents (including ai_providers.json secret check) before installing.
    let _ = load_addon_dir(stage_dir.path(), false)?;

    let dest_dir = addons_dir.join(&manifest.id);
    if dest_dir.exists() {
        std::fs::remove_dir_all(&dest_dir)?;
    }
    let staged_path = stage_dir.keep();
    std::fs::rename(&staged_path, &dest_dir)?;
    load_addon_dir(&dest_dir, false)
}

/// Remove an installed add-on by ID from `addons_dir`.
pub fn remove_addon(id: &str, addons_dir: &Path) -> Result<(), AddonError> {
    validate_addon_id(id, false)?;
    let dest = addons_dir.join(id);
    if !dest.is_dir() {
        return Err(AddonError::NotFound(id.to_string()));
    }
    std::fs::remove_dir_all(&dest)?;
    Ok(())
}

/// Returns the default local `Addons` directory under the app config directory.
pub fn default_addons_dir() -> Option<PathBuf> {
    designcraft_engine::profile::config_dir().map(|dir| dir.join("Addons"))
}

/// Resolves an installed add-on matching `id_or_profile` from `addons_dir`.
pub fn find_installed_addon(addons_dir: Option<&Path>, id_or_profile: &str) -> Option<InstalledAddon> {
    let dir = addons_dir?;
    let clean = id_or_profile.trim();
    scan_addons_dir(dir).into_iter().find(|a| {
        a.manifest.id.eq_ignore_ascii_case(clean)
            || a.profile.as_ref().is_some_and(|p| p.id.eq_ignore_ascii_case(clean))
    })
}

/// Resolves a GeoJSON filename or stem against installed add-ons in `addons_dir`, preferring
/// the active `profile_id` add-on's `maps/` folder before scanning other map add-ons.
pub fn resolve_addon_geojson(addons_dir: Option<&Path>, profile_id: &str, raw: &str) -> Option<PathBuf> {
    let dir = addons_dir?;
    let clean = raw.trim().replace('\\', "/");
    if clean.is_empty() || clean.contains("..") || Path::new(&clean).is_absolute() {
        return None;
    }
    let stem = clean.strip_suffix(".geojson").unwrap_or(&clean);
    let check_dir = |maps_dir: &Path| -> Option<PathBuf> {
        for cand in [clean.as_str(), &format!("{stem}.geojson")] {
            let p = maps_dir.join(cand);
            if p.is_file() {
                return Some(p);
            }
        }
        let entries = std::fs::read_dir(maps_dir).ok()?;
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file()
                && p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("geojson"))
                && p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case(stem))
            {
                return Some(p);
            }
        }
        None
    };
    let installed = scan_addons_dir(dir);
    if let Some(active) = installed.iter().find(|a| {
        a.manifest.id.eq_ignore_ascii_case(profile_id.trim())
            || a.profile.as_ref().is_some_and(|p| p.id.eq_ignore_ascii_case(profile_id.trim()))
    }) && let Some(maps_dir) = active.maps_dir_path()
        && let Some(found) = check_dir(&maps_dir)
    {
        return Some(found);
    }
    installed.iter().filter_map(InstalledAddon::maps_dir_path).find_map(|d| check_dir(&d))
}

/// Result of resolving a publication profile across installed add-ons, an embedded `.pubgen`
/// snapshot, and built-in profiles.
#[derive(Clone, Debug)]
pub struct ProfileResolution {
    pub profile: PubgenProfile,
    pub extensions: Option<AddonProfileExtensions>,
    pub themes: Vec<AddonThemePreset>,
    pub from_installed_addon: bool,
    pub from_snapshot: bool,
    pub fallback_warning: Option<String>,
}

fn non_empty_extensions(ext: &AddonProfileExtensions) -> Option<AddonProfileExtensions> {
    if ext.header_footer.is_some()
        || ext.page_numbering.is_some()
        || ext.paragraph_layout.is_some()
        || !ext.slots.is_empty()
    {
        Some(ext.clone())
    } else {
        None
    }
}

/// Captures an [`AddonContainerSnapshot`] and all `.designcraft` template bytes from an
/// [`InstalledAddon`] so a `.pubgen` container stays portable across machines.
pub fn snapshot_from_addon(addon: &InstalledAddon) -> (AddonContainerSnapshot, Vec<(String, Vec<u8>)>) {
    let snapshot = AddonContainerSnapshot {
        addon_id: addon.manifest.id.clone(),
        addon_version: addon.manifest.version.clone(),
        profile: addon.profile.clone(),
        extensions: addon.extensions.clone(),
        blueprint: addon.blueprint.clone(),
        themes: addon.themes.clone(),
    };
    let mut templates = Vec::new();
    if let Some(dir_rel) = addon.manifest.templates_dir.as_deref()
        && let Ok(safe_dir) = validate_relative_path(dir_rel)
    {
        let base = addon.root_dir.join(safe_dir);
        collect_designcraft_templates(&base, &base, &mut templates);
    }
    (snapshot, templates)
}

fn collect_designcraft_templates(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_designcraft_templates(root, &path, out);
        } else if path.is_file()
            && path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("designcraft"))
            && let Ok(rel) = path.strip_prefix(root)
            && let Ok(bytes) = std::fs::read(&path)
            && (bytes.len() as u64) <= MAX_ADDON_FILE_BYTES
        {
            let key = rel.to_string_lossy().replace('\\', "/");
            out.push((key, bytes));
        }
    }
}

/// Resolves a profile + extensions using installed add-ons first, then an embedded `.pubgen`
/// snapshot, then built-in profiles. Emits `fallback_warning` when an unknown external profile
/// ID had to fall back to `bps_dda`.
pub fn resolve_profile_with_snapshot(
    addons_dir: Option<&Path>,
    snapshot: Option<&AddonContainerSnapshot>,
    profile_id: &str,
) -> ProfileResolution {
    let clean = profile_id.trim();
    if let Some(addon) = find_installed_addon(addons_dir, clean) {
        let ext = non_empty_extensions(&addon.extensions).or_else(|| builtin_addon_extensions(clean));
        if let Some(profile) = addon.profile {
            return ProfileResolution {
                profile,
                extensions: ext,
                themes: addon.themes,
                from_installed_addon: true,
                from_snapshot: false,
                fallback_warning: None,
            };
        }
    }
    if let Some(snap) = snapshot
        && (snap.addon_id.eq_ignore_ascii_case(clean)
            || snap.profile.as_ref().is_some_and(|p| p.id.eq_ignore_ascii_case(clean)))
        && let Some(ref profile) = snap.profile
    {
        return ProfileResolution {
            profile: profile.clone(),
            extensions: non_empty_extensions(&snap.extensions).or_else(|| builtin_addon_extensions(clean)),
            themes: snap.themes.clone(),
            from_installed_addon: false,
            from_snapshot: true,
            fallback_warning: None,
        };
    }
    for p in crate::profiles::ProfileManager::builtin_profiles() {
        if p.id.eq_ignore_ascii_case(clean) {
            return ProfileResolution {
                profile: p,
                extensions: builtin_addon_extensions(clean),
                themes: Vec::new(),
                from_installed_addon: false,
                from_snapshot: false,
                fallback_warning: None,
            };
        }
    }
    if crate::profile::ProfileService::resolve(clean).is_some() {
        return ProfileResolution {
            profile: crate::profiles::ProfileManager::default_profile(),
            extensions: builtin_addon_extensions(clean),
            themes: Vec::new(),
            from_installed_addon: false,
            from_snapshot: false,
            fallback_warning: None,
        };
    }
    ProfileResolution {
        profile: crate::profiles::ProfileManager::default_profile(),
        extensions: builtin_addon_extensions("bps_dda"),
        themes: Vec::new(),
        from_installed_addon: false,
        from_snapshot: false,
        fallback_warning: Some(format!(
            "profile `{clean}` was not found in installed add-ons or project snapshot; fell back to `bps_dda`"
        )),
    }
}

/// Resolves the declarative 4-block extensions for `profile_id` from `addons_dir` first,
/// then falls back to built-in default add-ons.
pub fn resolve_addon_extensions(addons_dir: Option<&Path>, profile_id: &str) -> Option<AddonProfileExtensions> {
    if let Some(addon) = find_installed_addon(addons_dir, profile_id)
        && let Some(ext) = non_empty_extensions(&addon.extensions)
    {
        return Some(ext);
    }
    builtin_addon_extensions(profile_id)
}

/// Resolves a relative template path (`covers/brs/brs.designcraft` or `assets/templates/...`) inside
/// installed add-ons under `addons_dir`.
pub fn resolve_template_in_addons(addons_dir: Option<&Path>, rel: &str) -> Option<PathBuf> {
    let dir = addons_dir?;
    let trimmed = rel.trim().replace('\\', "/");
    let stripped = trimmed.strip_prefix("assets/templates/").unwrap_or(&trimmed);
    let safe_rel = validate_relative_path(stripped).ok()?;
    for addon in scan_addons_dir(dir) {
        let tpl_dir_name = addon.manifest.templates_dir.as_deref().unwrap_or("templates");
        if let Ok(tpl_dir_rel) = validate_relative_path(tpl_dir_name) {
            let candidate = addon.root_dir.join(tpl_dir_rel).join(&safe_rel);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Embedded declarative extensions for the built-in `bps_dda` default add-on.
pub const BUNDLED_BPS_DDA_EXTENSIONS: &str = include_str!("../../../assets/addons/bps_dda/extensions.json");

/// Load the declarative 4-block extensions for a built-in default add-on (`bps_dda`).
pub fn builtin_addon_extensions(profile_id: &str) -> Option<AddonProfileExtensions> {
    let raw = match profile_id.trim() {
        "bps_dda" => BUNDLED_BPS_DDA_EXTENSIONS,
        _ => return None,
    };
    serde_json::from_str(raw).ok()
}

/// Look up a declared slot character budget inside an [`AddonProfileExtensions`] block.
pub fn slot_budget_in_extensions(ext: &AddonProfileExtensions, slot_name: &str) -> Option<usize> {
    ext.slots
        .iter()
        .find(|s| s.name == slot_name)
        .and_then(|s| s.budget)
        .or_else(|| ext.slots.iter().find(|s| s.name == "role.default").and_then(|s| s.budget))
}

/// Look up a declared slot character budget from a built-in default add-on.
pub fn slot_budget_for_profile(profile_id: &str, slot_name: &str) -> Option<usize> {
    let ext = builtin_addon_extensions(profile_id)?;
    slot_budget_in_extensions(&ext, slot_name)
}

/// Search installed add-ons in order and return the first matching template path.
pub fn resolve_addon_template(addons: &[InstalledAddon], relative_spec: &str) -> Option<PathBuf> {
    addons.iter().find_map(|addon| addon.resolve_template(relative_spec))
}

/// Collect all cover templates across installed add-ons as `(addon_id, stem, path)`.
pub fn collect_addon_cover_templates(addons: &[InstalledAddon]) -> Vec<(String, String, PathBuf)> {
    let mut out = Vec::new();
    for addon in addons {
        for (stem, path) in addon.list_cover_templates() {
            out.push((addon.manifest.id.clone(), stem, path));
        }
    }
    out
}

/// Return all existing `thumbs_dir` paths from installed add-ons in order.
pub fn addon_thumbs_dirs(addons: &[InstalledAddon]) -> Vec<PathBuf> {
    addons.iter().filter_map(InstalledAddon::thumbs_dir_path).collect()
}

/// Return all existing `maps_dir` paths from installed add-ons in order.
pub fn addon_maps_dirs(addons: &[InstalledAddon]) -> Vec<PathBuf> {
    addons.iter().filter_map(InstalledAddon::maps_dir_path).collect()
}

/// Search installed add-ons in order and return the first matching thumbnail path.
pub fn resolve_addon_thumb(addons: &[InstalledAddon], stem: &str) -> Option<PathBuf> {
    addons.iter().find_map(|addon| addon.resolve_thumb(stem))
}

/// Search installed add-ons in order and return the first matching GeoJSON map path.
pub fn resolve_addon_map(addons: &[InstalledAddon], name: &str) -> Option<PathBuf> {
    addons.iter().find_map(|addon| addon.resolve_map(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = std::fs::File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        for (name, bytes) in entries {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn install_scan_resolve_and_remove_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let zip_path = tmp.path().join("lppd-jabar.pgsaddon");
        let addons_dir = tmp.path().join("Addons");

        let manifest = r#"{
            "schema_version": 1,
            "id": "lppd-jabar",
            "name": "Template LPPD Jawa Barat",
            "version": "1.0.0",
            "min_pgs_version": "0.10.0",
            "note": "Paket contoh untuk pengujian add-on.",
            "profile": "profile.json",
            "templates_dir": "templates",
            "themes": "themes.json",
            "glossary": "glossary.csv",
            "thumbs_dir": "thumbs",
            "maps_dir": "maps",
            "ai_providers": "ai_providers.json",
            "ai_cover_presets": "ai_cover_presets.json"
        }"#;
        let profile = r#"{
            "header_footer": {
                "style": "hf-lppd",
                "double_sided": true,
                "footer_single": "{title} - {page}"
            },
            "page_numbering": {
                "front_matter_style": "lowerRoman",
                "front_matter_start": 1,
                "body_style": "arabic",
                "body_start": 1,
                "exclude_back_cover": true
            },
            "paragraph_layout": {
                "columns": 2,
                "bilingual_paired_columns": true
            },
            "slots": [
                { "name": "cover_headline", "budget": 60, "required": true }
            ]
        }"#;
        let ai_providers = r#"{
            "providers": [
                {
                    "id": "internal-proxy",
                    "label": "Proxy Internal",
                    "kind": "openai_compatible",
                    "base_url": "https://ai.example.internal/v1",
                    "default_model": "llama-3.3-70b-versatile",
                    "auth_type": "bearer"
                }
            ]
        }"#;

        make_zip(
            &zip_path,
            &[
                ("addon.json", manifest.as_bytes()),
                ("profile.json", profile.as_bytes()),
                ("ai_providers.json", ai_providers.as_bytes()),
                ("templates/cover.designcraft", b"stub"),
                ("templates/covers/020_custom.designcraft", b"cover-stub"),
                ("thumbs/020_custom.png", b"png-stub"),
                ("maps/sample.geojson", b"{}"),
                ("glossary.csv", b"id,en\n"),
                ("themes.json", br##"{"themes":[{"name":"Emerald Slate","primary":"#0f766e","accent":"#f59e0b","dark":"#0f172a"}]}"##),
                (
                    "ai_cover_presets.json",
                    br#"[{"name":"Botanical Grid","style_words":"minimal botanical vector grid","description":"Clean botanical grid cover."}]"#,
                ),
            ],
        );

        let installed = install_addon_zip(&zip_path, &addons_dir).unwrap();
        assert_eq!(installed.manifest.id, "lppd-jabar");
        assert_eq!(installed.extensions.slots.len(), 1);
        assert_eq!(installed.extensions.header_footer.as_ref().unwrap().style, "hf-lppd");
        assert_eq!(installed.extensions.page_numbering.as_ref().unwrap().body_start, Some(1));
        assert_eq!(installed.extensions.paragraph_layout.as_ref().unwrap().columns, 2);
        assert_eq!(installed.ai_providers.len(), 1);
        assert_eq!(installed.themes.len(), 1);
        assert_eq!(installed.themes[0].name, "Emerald Slate");
        assert_eq!(installed.ai_cover_presets.len(), 1);
        assert_eq!(installed.ai_cover_presets[0].name, "Botanical Grid");
        assert_eq!(installed.list_cover_templates().len(), 1);
        assert!(installed.glossary_path().is_some());
        assert!(installed.themes_path().is_some());
        assert!(installed.ai_cover_presets_path().is_some());

        let scanned = scan_addons_dir(&addons_dir);
        assert_eq!(scanned.len(), 1);
        assert!(resolve_addon_template(&scanned, "cover").is_some());
        assert!(resolve_addon_template(&scanned, "../evil").is_none());
        assert_eq!(collect_addon_cover_templates(&scanned).len(), 1);
        assert_eq!(addon_thumbs_dirs(&scanned).len(), 1);
        assert_eq!(addon_maps_dirs(&scanned).len(), 1);
        assert!(resolve_addon_thumb(&scanned, "020_custom").is_some());
        assert!(resolve_addon_thumb(&scanned, "../evil").is_none());
        assert!(resolve_addon_map(&scanned, "sample").is_some());
        assert!(resolve_addon_map(&scanned, "../evil").is_none());

        remove_addon("lppd-jabar", &addons_dir).unwrap();
        assert!(scan_addons_dir(&addons_dir).is_empty());
    }

    #[test]
    fn rejects_zip_slip_and_reserved_ids() {
        let tmp = tempfile::tempdir().unwrap();
        let addons_dir = tmp.path().join("Addons");

        let bad_zip = tmp.path().join("slip.pgsaddon");
        make_zip(
            &bad_zip,
            &[("addon.json", br#"{"schema_version":1,"id":"ok-id","name":"X","version":"1.0.0","note":"Test"}"#), ("../escape.txt", b"nope")],
        );
        assert!(matches!(install_addon_zip(&bad_zip, &addons_dir), Err(AddonError::UnsafePath(_))));

        let reserved_zip = tmp.path().join("reserved.pgsaddon");
        make_zip(&reserved_zip, &[("addon.json", br#"{"schema_version":1,"id":"bps_dda","name":"Fake DDA","version":"1.0.0","note":"Test"}"#)]);
        assert!(matches!(install_addon_zip(&reserved_zip, &addons_dir), Err(AddonError::ReservedId(_))));

        // bps_brs is now an external market add-on and must be installable.
        assert!(validate_addon_id("bps_brs", false).is_ok());
    }

    #[test]
    fn rejects_secret_fields_in_ai_providers_json() {
        let bad = br#"{"providers":[{"id":"x","label":"X","base_url":"https://x/v1","api_key":"sk-leak"}]}"#;
        assert!(matches!(parse_ai_providers_json(bad, "ai_providers.json"), Err(AddonError::SecretField { .. })));
    }

    #[test]
    fn builtin_dda_extensions_parse_cleanly() {
        assert!(builtin_addon_extensions("bps_brs").is_none());

        let dda = builtin_addon_extensions("bps_dda").unwrap();
        assert_eq!(dda.header_footer.as_ref().unwrap().style, "hf-dda");
        assert_eq!(dda.page_numbering.as_ref().unwrap().front_matter_style.as_deref(), Some("lowerRoman"));
        assert_eq!(dda.page_numbering.as_ref().unwrap().body_style.as_deref(), Some("arabic"));
        assert_eq!(dda.paragraph_layout.as_ref().unwrap().columns, 2);
        assert!(dda.paragraph_layout.as_ref().unwrap().bilingual_paired_columns);
        assert_eq!(slot_budget_for_profile("bps_dda", "cover_agency"), Some(80));
        assert_eq!(slot_budget_for_profile("bps_dda", "role.table_title"), Some(160));
        assert!(builtin_addon_extensions("unknown").is_none());
    }

    #[test]
    fn loads_sibling_extensions_and_templates_when_profile_json_points_to_profile() {
        let tmp = tempfile::tempdir().unwrap();
        let addons_dir = tmp.path().join("Addons");
        let zip_path = tmp.path().join("bps_brs.pgsaddon");
        let manifest_json = br#"{
            "schema_version": 1,
            "id": "bps_brs",
            "name": "BPS BRS Test",
            "version": "1.0.0",
            "note": "BRS package",
            "profile": "profile.json",
            "templates_dir": "templates"
        }"#;
        let profile_json = br#"{
            "id": "bps_brs",
            "name": "BPS BRS Test",
            "description": "Test",
            "sector": "BpsOfficial",
            "geometry": { "page_size": "A4", "facing_pages": true, "margins_mm": { "top": 18.0, "bottom": 18.0, "inside": 20.0, "outside": 20.0 } },
            "structure": { "has_front_matter": false, "front_matter_numbering": "none", "restart_body_numbering": false, "require_chapter_dividers": false, "include_inside_cover": false, "include_back_cover": true, "bilingual": false, "header_footer_preset": "hf-brs" },
            "nomenclature": { "chapter_prefix": "", "table_prefix": "Tabel", "chart_prefix": "Grafik", "toc_title": "Daftar Isi", "list_tables_title": "Daftar Tabel", "list_charts_title": "Daftar Grafik", "source_labels": ["Sumber:"], "note_labels": ["Catatan:"] },
            "sheet_routing": { "cover_patterns": ["^cov$"], "divider_patterns": [], "narrative_patterns": ["^u\\d+"], "table_patterns": ["^t\\d+"], "chart_patterns": ["^c\\d+"], "graphic_patterns": ["^g\\d+"] },
            "table_styling": { "include_column_number_row": true, "include_table_footer": false, "alternating_row_fills": true, "horizontal_rules_only": false, "default_theme_palette": "BRS6" },
            "typography": { "body_font": "Lato", "heading_font": "Lato", "title_font": "Lato" }
        }"#;
        let extensions_json = br#"{
            "header_footer": { "style": "hf-brs", "double_sided": true, "footer_single": "{title}\n{nopub}" },
            "page_numbering": { "front_matter_style": "arabic", "front_matter_start": 1, "exclude_back_cover": true },
            "paragraph_layout": { "body_font": "Lato", "table_font_size_pt": 8.0 }
        }"#;
        make_zip(
            &zip_path,
            &[
                ("addon.json", manifest_json),
                ("profile.json", profile_json),
                ("extensions.json", extensions_json),
                ("templates/covers/brs/brs.designcraft", b"stub"),
            ],
        );
        install_addon_zip(&zip_path, &addons_dir).unwrap();
        let ext = resolve_addon_extensions(Some(&addons_dir), "bps_brs").expect("extensions resolved");
        assert_eq!(ext.header_footer.as_ref().unwrap().style, "hf-brs");
        assert_eq!(ext.paragraph_layout.as_ref().unwrap().table_font_size_pt, Some(8.0));
        let tpl = resolve_template_in_addons(Some(&addons_dir), "assets/templates/covers/brs/brs.designcraft");
        assert!(tpl.is_some_and(|p| p.is_file()));
    }
}
