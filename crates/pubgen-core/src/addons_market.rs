//! Static-registry **Add-ons Market** client for `.pgsaddon` packages.
//!
//! Reads `registry.json` over HTTPS (defaulting to GitHub Pages), caches it locally for
//! offline viewing, validates URLs and SHA-256 digests, and installs packages through the
//! existing [`crate::addons::install_addon_zip`] safety pipeline.

use crate::addons::{ADDON_SCHEMA_VERSION, AddonError, InstalledAddon, MAX_ADDON_TOTAL_BYTES, install_addon_zip, validate_addon_id};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

/// Default public Add-ons Market registry JSON hosted on GitHub Pages.
pub const DEFAULT_MARKET_REGISTRY_URL: &str = "https://diorz38.github.io/pgs-addons-market/registry.json";

/// Local offline cache file stored inside `config_dir/Addons/`.
pub const MARKET_REGISTRY_CACHE_FILE: &str = "registry_cache.json";

/// Hard limit for downloaded `registry.json` payload (4 MiB).
const MAX_REGISTRY_BYTES: u64 = 4 * 1024 * 1024;

/// Top-level `registry.json` catalog.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct MarketRegistry {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub addons: Vec<MarketAddonEntry>,
}

fn default_schema_version() -> u32 {
    ADDON_SCHEMA_VERSION
}

fn default_access() -> String {
    "free".to_string()
}

/// One entry in `registry.json`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MarketAddonEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub min_pgs_version: Option<String>,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    pub note: String,
    #[serde(default)]
    pub provides: Vec<String>,
    #[serde(default = "default_access")]
    pub access: String,
    #[serde(default)]
    pub price_label: Option<String>,
    #[serde(default)]
    pub buy_url: Option<String>,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
    #[serde(default)]
    pub thumbnail_url: Option<String>,
    #[serde(default)]
    pub preview_urls: Vec<String>,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub changelog: Option<String>,
}

impl MarketAddonEntry {
    pub fn is_paid(&self) -> bool {
        self.access.eq_ignore_ascii_case("paid")
    }
}

/// Resolved install/update state of a market entry relative to installed add-ons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarketStatus {
    NotInstalled,
    UpToDate,
    UpdateAvailable { installed: String, latest: String },
    Incompatible { min_pgs: String },
}

fn validate_https_url(raw: &str, field: &str) -> Result<(), AddonError> {
    let trimmed = raw.trim();
    if !trimmed.starts_with("https://") {
        return Err(AddonError::InvalidManifest(format!("{field} must use https://")));
    }
    Ok(())
}

fn is_valid_sha256_hex(raw: &str) -> bool {
    let s = raw.trim();
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Parse and validate a `registry.json` payload.
pub fn parse_registry_json(bytes: &[u8]) -> Result<MarketRegistry, AddonError> {
    let registry: MarketRegistry = serde_json::from_slice(bytes).map_err(|source| AddonError::Json { file: "registry.json".into(), source })?;
    if registry.schema_version != ADDON_SCHEMA_VERSION {
        return Err(AddonError::InvalidManifest(format!(
            "unsupported registry schema_version {} (expected {ADDON_SCHEMA_VERSION})",
            registry.schema_version
        )));
    }
    for entry in &registry.addons {
        validate_addon_id(&entry.id, false)?;
        if entry.name.trim().is_empty() || entry.version.trim().is_empty() {
            return Err(AddonError::InvalidManifest(format!("add-on '{}' must have non-empty name and version", entry.id)));
        }
        if entry.note.trim().is_empty() {
            return Err(AddonError::InvalidManifest(format!("add-on '{}' must have non-empty note", entry.id)));
        }
        if let Some(ref url) = entry.download_url {
            validate_https_url(url, "download_url")?;
        }
        if let Some(ref url) = entry.buy_url {
            validate_https_url(url, "buy_url")?;
        }
        if let Some(ref url) = entry.thumbnail_url {
            validate_https_url(url, "thumbnail_url")?;
        }
        for url in &entry.preview_urls {
            validate_https_url(url, "preview_urls")?;
        }
        if let Some(ref sha) = entry.sha256
            && !is_valid_sha256_hex(sha)
        {
            return Err(AddonError::InvalidManifest(format!("invalid sha256 digest for '{}'", entry.id)));
        }
        if let Some(sz) = entry.size_bytes
            && sz > MAX_ADDON_TOTAL_BYTES
        {
            return Err(AddonError::LimitExceeded(format!("add-on '{}' size {sz} exceeds {MAX_ADDON_TOTAL_BYTES}", entry.id)));
        }
    }
    Ok(registry)
}

/// Extract numeric `(major, minor, patch)` from a version string.
/// For PGS versions such as `"0.22.0-pgs.0.10.0"`, extracts the `-pgs.` suffix `(0, 10, 0)`.
fn parse_semver_tuple(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches('v');
    let core = trimmed.split_once("-pgs.").map_or(trimmed, |(_, pgs)| pgs);
    let numeric = core.split('-').next().unwrap_or(core);
    let mut parts = numeric.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

/// Compare a market entry against currently installed add-ons and the running PGS version.
pub fn compare_status(entry: &MarketAddonEntry, installed: &[InstalledAddon], current_pgs_version: &str) -> MarketStatus {
    if let Some(ref min_pgs) = entry.min_pgs_version
        && let (Some(req), Some(cur)) = (parse_semver_tuple(min_pgs), parse_semver_tuple(current_pgs_version))
        && cur < req
    {
        return MarketStatus::Incompatible { min_pgs: min_pgs.clone() };
    }
    let Some(existing) = installed.iter().find(|a| a.manifest.id == entry.id) else {
        return MarketStatus::NotInstalled;
    };
    let inst_v = &existing.manifest.version;
    let latest_v = &entry.version;
    if let (Some(a), Some(b)) = (parse_semver_tuple(inst_v), parse_semver_tuple(latest_v)) {
        if b > a {
            return MarketStatus::UpdateAvailable { installed: inst_v.clone(), latest: latest_v.clone() };
        }
        return MarketStatus::UpToDate;
    }
    if inst_v != latest_v { MarketStatus::UpdateAvailable { installed: inst_v.clone(), latest: latest_v.clone() } } else { MarketStatus::UpToDate }
}

/// Compute lowercase hex SHA-256 digest of a file on disk.
pub fn file_sha256_hex(path: &Path) -> Result<String, AddonError> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        if let Some(slice) = buf.get(..n) {
            hasher.update(slice);
        }
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

/// Verify a downloaded file matches the expected 64-character hex SHA-256 digest.
pub fn verify_sha256(path: &Path, expected_hex: &str) -> Result<(), AddonError> {
    let expected = expected_hex.trim().to_ascii_lowercase();
    if !is_valid_sha256_hex(&expected) {
        return Err(AddonError::InvalidManifest("invalid expected sha256 digest".into()));
    }
    let actual = file_sha256_hex(path)?;
    if actual != expected {
        return Err(AddonError::InvalidManifest(format!("sha256 mismatch (expected {expected}, got {actual})")));
    }
    Ok(())
}

/// Load a previously cached `registry_cache.json` from disk, if valid.
pub fn load_cached_registry(cache_path: &Path) -> Option<MarketRegistry> {
    let bytes = std::fs::read(cache_path).ok()?;
    parse_registry_json(&bytes).ok()
}

/// Persist raw `registry.json` bytes into the local cache file.
pub fn save_cached_registry(cache_path: &Path, raw_bytes: &[u8]) -> Result<(), AddonError> {
    if let Some(parent) = cache_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(cache_path, raw_bytes)?;
    Ok(())
}

fn http_agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(20)).build()
}

/// Fetch `registry.json` over HTTPS, validate it, and optionally update `cache_path`.
pub fn fetch_registry(url: &str, cache_path: Option<&Path>) -> Result<MarketRegistry, AddonError> {
    validate_https_url(url, "registry_url")?;
    let resp = http_agent().get(url.trim()).call().map_err(|e| AddonError::InvalidManifest(format!("network error fetching registry: {e}")))?;
    let mut bytes = Vec::new();
    resp.into_reader().take(MAX_REGISTRY_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_REGISTRY_BYTES {
        return Err(AddonError::LimitExceeded(format!("registry.json exceeds {MAX_REGISTRY_BYTES} bytes")));
    }
    let registry = parse_registry_json(&bytes)?;
    if let Some(cp) = cache_path {
        let _ = save_cached_registry(cp, &bytes);
    }
    Ok(registry)
}

/// Download a free market add-on over HTTPS, verify its SHA-256 digest, and install it.
pub fn download_and_install(entry: &MarketAddonEntry, addons_dir: &Path) -> Result<InstalledAddon, AddonError> {
    if entry.is_paid() {
        return Err(AddonError::InvalidManifest(format!("add-on '{}' requires purchase", entry.id)));
    }
    let url = entry.download_url.as_deref().ok_or_else(|| AddonError::InvalidManifest(format!("add-on '{}' has no download_url", entry.id)))?;
    validate_https_url(url, "download_url")?;
    let expected_sha = entry.sha256.as_deref().ok_or_else(|| AddonError::InvalidManifest(format!("add-on '{}' is missing sha256", entry.id)))?;

    std::fs::create_dir_all(addons_dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(addons_dir)?;
    let resp = http_agent().get(url.trim()).call().map_err(|e| AddonError::InvalidManifest(format!("download failed for '{}': {e}", entry.id)))?;

    let mut reader = resp.into_reader().take(MAX_ADDON_TOTAL_BYTES + 1);
    let copied = std::io::copy(&mut reader, &mut tmp)?;
    if copied > MAX_ADDON_TOTAL_BYTES {
        return Err(AddonError::LimitExceeded(format!("downloaded add-on '{}' exceeds {MAX_ADDON_TOTAL_BYTES} bytes", entry.id)));
    }
    tmp.flush()?;
    verify_sha256(tmp.path(), expected_sha)?;
    install_addon_zip(tmp.path(), addons_dir)
}

/// Download a free market add-on over HTTPS, verify its SHA-256 digest, and save it to `dest`.
pub fn download_to_path(entry: &MarketAddonEntry, dest: &Path) -> Result<std::path::PathBuf, AddonError> {
    if entry.is_paid() {
        return Err(AddonError::InvalidManifest(format!("add-on '{}' requires purchase", entry.id)));
    }
    let url = entry.download_url.as_deref().ok_or_else(|| AddonError::InvalidManifest(format!("add-on '{}' has no download_url", entry.id)))?;
    validate_https_url(url, "download_url")?;
    let expected_sha = entry.sha256.as_deref().ok_or_else(|| AddonError::InvalidManifest(format!("add-on '{}' is missing sha256", entry.id)))?;

    let parent = dest.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    let resp = http_agent().get(url.trim()).call().map_err(|e| AddonError::InvalidManifest(format!("download failed for '{}': {e}", entry.id)))?;

    let mut reader = resp.into_reader().take(MAX_ADDON_TOTAL_BYTES + 1);
    let copied = std::io::copy(&mut reader, &mut tmp)?;
    if copied > MAX_ADDON_TOTAL_BYTES {
        return Err(AddonError::LimitExceeded(format!("downloaded add-on '{}' exceeds {MAX_ADDON_TOTAL_BYTES} bytes", entry.id)));
    }
    tmp.flush()?;
    verify_sha256(tmp.path(), expected_sha)?;
    let final_path = if dest.extension().is_some_and(|e| e.eq_ignore_ascii_case("pgsaddon")) {
        dest.to_path_buf()
    } else {
        dest.with_extension("pgsaddon")
    };
    tmp.persist(&final_path).map_err(|e| AddonError::Io(e.error))?;
    Ok(final_path)
}

/// Hard limit for a single downloaded market thumbnail/preview image (2 MiB).
const MAX_IMAGE_BYTES: u64 = 2 * 1024 * 1024;

/// Download an HTTPS thumbnail or preview image for the Add-ons Market UI.
pub fn fetch_image_bytes(url: &str) -> Result<Vec<u8>, AddonError> {
    validate_https_url(url, "image_url")?;
    let resp = http_agent().get(url.trim()).call().map_err(|e| AddonError::InvalidManifest(format!("image fetch failed: {e}")))?;
    let mut buf = Vec::new();
    let mut reader = resp.into_reader().take(MAX_IMAGE_BYTES + 1);
    reader.read_to_end(&mut buf)?;
    if buf.len() as u64 > MAX_IMAGE_BYTES {
        return Err(AddonError::LimitExceeded(format!("preview image exceeds {MAX_IMAGE_BYTES} bytes")));
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::addons::{AddonManifest, AddonProfileExtensions};
    use std::path::PathBuf;

    fn sample_installed(id: &str, version: &str) -> InstalledAddon {
        InstalledAddon {
            manifest: AddonManifest {
                schema_version: 1,
                id: id.into(),
                name: id.into(),
                version: version.into(),
                min_pgs_version: None,
                description: String::new(),
                author: None,
                note: "Test note".into(),
                provides: Vec::new(),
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
            },
            root_dir: PathBuf::new(),
            profile: None,
            extensions: AddonProfileExtensions::default(),
            blueprint: None,
            ai_providers: Vec::new(),
            themes: Vec::new(),
            ai_cover_presets: Vec::new(),
        }
    }

    #[test]
    fn parses_valid_registry_and_rejects_unsafe_entries() {
        let ok = br#"{
            "schema_version": 1,
            "updated_at": "2026-12-12",
            "addons": [{
                "id": "peta-karawang",
                "name": "Peta Wilayah Kabupaten Karawang",
                "version": "1.0.0",
                "min_pgs_version": "0.10.0",
                "note": "Data geojson berasal dari data publik di web https://geoservices.big.go.id dengan tingkat akurasi yang disesuaikan menjadi 20 persen",
                "provides": ["Maps"],
                "access": "free",
                "download_url": "https://diorz38.github.io/pgs-addons-market/addons/peta-karawang.pgsaddon",
                "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
                "size_bytes": 336603
            }]
        }"#;
        let parsed = parse_registry_json(ok).unwrap();
        assert_eq!(parsed.addons.len(), 1);
        assert_eq!(parsed.addons[0].id, "peta-karawang");

        let http_bad =
            br#"{"schema_version":1,"addons":[{"id":"x","name":"X","version":"1.0.0","note":"Test","download_url":"http://insecure/x.pgsaddon"}]}"#;
        assert!(parse_registry_json(http_bad).is_err());

        let reserved_bad = br#"{"schema_version":1,"addons":[{"id":"bps_dda","name":"Fake","version":"1.0.0","note":"Test"}]}"#;
        assert!(matches!(parse_registry_json(reserved_bad), Err(AddonError::ReservedId(_))));

        let sha_bad = br#"{"schema_version":1,"addons":[{"id":"x","name":"X","version":"1.0.0","note":"Test","sha256":"short"}]}"#;
        assert!(parse_registry_json(sha_bad).is_err());

        let note_bad = br#"{"schema_version":1,"addons":[{"id":"x","name":"X","version":"1.0.0","note":"  "}]}"#;
        assert!(parse_registry_json(note_bad).is_err());
    }

    #[test]
    fn compares_install_update_and_compatibility_status() {
        let entry = MarketAddonEntry {
            id: "peta-karawang".into(),
            name: "Karawang".into(),
            version: "1.2.0".into(),
            min_pgs_version: Some("0.10.0".into()),
            author: String::new(),
            description: String::new(),
            note: "Test note".into(),
            provides: vec!["Maps".into()],
            access: "free".into(),
            price_label: None,
            buy_url: None,
            download_url: None,
            sha256: None,
            size_bytes: None,
            thumbnail_url: None,
            preview_urls: Vec::new(),
            featured: false,
            updated_at: None,
            changelog: None,
        };
        assert_eq!(compare_status(&entry, &[], "0.22.0-pgs.0.10.0"), MarketStatus::NotInstalled);
        assert_eq!(compare_status(&entry, &[sample_installed("peta-karawang", "1.2.0")], "0.22.0-pgs.0.10.0"), MarketStatus::UpToDate);
        assert_eq!(
            compare_status(&entry, &[sample_installed("peta-karawang", "1.0.0")], "0.22.0-pgs.0.10.0"),
            MarketStatus::UpdateAvailable { installed: "1.0.0".into(), latest: "1.2.0".into() }
        );
        assert_eq!(compare_status(&entry, &[], "0.22.0-pgs.0.9.12"), MarketStatus::Incompatible { min_pgs: "0.10.0".into() });
    }

    #[test]
    fn verifies_sha256_and_cache_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("sample.bin");
        std::fs::write(&file, b"hello pgsaddon").unwrap();
        let digest = file_sha256_hex(&file).unwrap();
        assert!(verify_sha256(&file, &digest.to_uppercase()).is_ok());
        assert!(verify_sha256(&file, "0000000000000000000000000000000000000000000000000000000000000000").is_err());

        let cache = tmp.path().join("registry_cache.json");
        let raw = br#"{"schema_version":1,"updated_at":"2026-12-12","addons":[]}"#;
        save_cached_registry(&cache, raw).unwrap();
        let loaded = load_cached_registry(&cache).unwrap();
        assert_eq!(loaded.updated_at, "2026-12-12");
    }
}
