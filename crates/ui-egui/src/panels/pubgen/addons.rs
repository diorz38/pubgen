//! UI-layer cache and helpers for installed `.pgsaddon` packages.
//!
//! Scans `config_dir/Addons/` (portable-aware: `DesignCraftData/Addons/` beside the exe)
//! once per session and invalidates on install/remove so rendering never hits the disk per frame.

use pubgen_core::addons::{self, AiProviderPreset, InstalledAddon};
use pubgen_core::profiles::PubgenProfile;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

static ADDON_CACHE: OnceLock<Mutex<Option<Vec<InstalledAddon>>>> = OnceLock::new();

fn cache() -> &'static Mutex<Option<Vec<InstalledAddon>>> {
    ADDON_CACHE.get_or_init(|| Mutex::new(None))
}

/// Directory holding installed unpacked add-ons (portable-aware).
pub fn addons_dir() -> Option<PathBuf> {
    designcraft_engine::profile::config_dir().map(|dir| dir.join("Addons"))
}

/// Return cached installed add-ons, scanning `addons_dir()` on first access.
pub fn installed_addons() -> Vec<InstalledAddon> {
    let mut guard = cache().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(ref cached) = *guard {
        return cached.clone();
    }
    let loaded = addons_dir().map(|dir| addons::scan_addons_dir(&dir)).unwrap_or_default();
    *guard = Some(loaded.clone());
    loaded
}

/// Clear the add-on cache so the next query rescans disk.
#[allow(dead_code)]
pub fn reload_addons() {
    let mut guard = cache().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    *guard = None;
}

/// Return all `PubgenProfile`s contributed by installed add-ons.
pub fn addon_profiles() -> Vec<PubgenProfile> {
    installed_addons().into_iter().filter_map(|a| a.profile).collect()
}

/// Look up a `PubgenProfile` contributed by an installed add-on by ID.
pub fn find_addon_profile(id: &str) -> Option<PubgenProfile> {
    let clean = id.trim();
    addon_profiles().into_iter().find(|p| p.id == clean)
}

/// Return all non-secret AI proxy presets contributed by installed add-ons.
pub fn addon_ai_presets() -> Vec<AiProviderPreset> {
    installed_addons().into_iter().flat_map(|a| a.ai_providers).collect()
}

/// Resolve a template path inside any installed add-on's `templates_dir`.
pub fn resolve_addon_template_path(spec: &str) -> Option<String> {
    let addons = installed_addons();
    if addons.is_empty() {
        return None;
    }
    addons::resolve_addon_template(&addons, spec).map(|p| p.to_string_lossy().into_owned())
}

/// Install a `.pgsaddon` ZIP archive into `addons_dir()` and refresh the cache.
#[allow(dead_code)]
pub fn install_addon_zip(zip_path: &Path) -> Result<InstalledAddon, String> {
    let dir = addons_dir().ok_or_else(|| "Could not determine Addons directory".to_string())?;
    let installed = addons::install_addon_zip(zip_path, &dir).map_err(|e| e.to_string())?;
    reload_addons();
    Ok(installed)
}

/// Remove an installed add-on by ID and refresh the cache.
#[allow(dead_code)]
pub fn remove_addon(id: &str) -> Result<(), String> {
    let dir = addons_dir().ok_or_else(|| "Could not determine Addons directory".to_string())?;
    addons::remove_addon(id, &dir).map_err(|e| e.to_string())?;
    reload_addons();
    Ok(())
}
