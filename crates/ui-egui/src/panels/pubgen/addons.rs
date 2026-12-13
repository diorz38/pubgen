//! UI-layer cache and helpers for installed `.pgsaddon` packages.
//!
//! Scans `config_dir/Addons/` (portable-aware: `DesignCraftData/Addons/` beside the exe)
//! once per session and invalidates on install/remove so rendering never hits the disk per frame.

use crate::DesignApp;
use pubgen_core::addons::{self, AddonAiCoverPreset, AddonThemePreset, AiProviderPreset, InstalledAddon};
use pubgen_core::addons_market::{self, MarketAddonEntry, MarketRegistry, MarketStatus};
use pubgen_core::charts::stock_maps::{self, StockMapEntry};
use pubgen_core::profiles::PubgenProfile;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Mutex, OnceLock};

#[derive(Default)]
struct MarketState {
    initialized: bool,
    loading: bool,
    downloading_id: Option<String>,
    registry: Option<MarketRegistry>,
    error: Option<String>,
    rx_fetch: Option<Receiver<Result<MarketRegistry, String>>>,
    rx_install: Option<Receiver<Result<InstalledAddon, String>>>,
}

static MARKET_STATE: OnceLock<Mutex<MarketState>> = OnceLock::new();

fn market_state() -> &'static Mutex<MarketState> {
    MARKET_STATE.get_or_init(|| Mutex::new(MarketState::default()))
}

fn market_registry_url() -> String {
    std::env::var("PGS_ADDONS_REGISTRY_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| addons_market::DEFAULT_MARKET_REGISTRY_URL.to_string())
}

fn market_cache_path() -> Option<PathBuf> {
    addons_dir().map(|d| d.join(addons_market::MARKET_REGISTRY_CACHE_FILE))
}

fn trigger_market_fetch(ctx: &egui::Context) {
    let mut guard = market_state().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if guard.loading {
        return;
    }
    guard.loading = true;
    guard.error = None;
    if guard.registry.is_none()
        && let Some(cp) = market_cache_path()
    {
        guard.registry = addons_market::load_cached_registry(&cp);
    }
    let (tx, rx) = mpsc::channel();
    guard.rx_fetch = Some(rx);
    drop(guard);

    let url = market_registry_url();
    let cache = market_cache_path();
    let ctx_bg = ctx.clone();
    let _ = std::thread::Builder::new().name("pgs-market-fetch".into()).spawn(move || {
        let res = addons_market::fetch_registry(&url, cache.as_deref()).map_err(|e| e.to_string());
        let _ = tx.send(res);
        ctx_bg.request_repaint();
    });
}

fn trigger_market_install(ctx: &egui::Context, entry: MarketAddonEntry) {
    let Some(dir) = addons_dir() else {
        super::with_state(ctx, |st| {
            st.addons_status = Some(("Could not determine Addons directory".to_string(), false));
        });
        return;
    };
    let mut guard = market_state().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if guard.downloading_id.is_some() {
        return;
    }
    guard.downloading_id = Some(entry.id.clone());
    let (tx, rx) = mpsc::channel();
    guard.rx_install = Some(rx);
    drop(guard);

    let ctx_bg = ctx.clone();
    let _ = std::thread::Builder::new().name("pgs-market-install".into()).spawn(move || {
        let res = addons_market::download_and_install(&entry, &dir).map_err(|e| e.to_string());
        let _ = tx.send(res);
        ctx_bg.request_repaint();
    });
}

fn poll_market_tasks(ctx: &egui::Context, status: &mut Option<(String, bool)>) {
    let mut guard = market_state().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(rx) = guard.rx_fetch.as_ref()
        && let Ok(res) = rx.try_recv()
    {
        guard.loading = false;
        guard.rx_fetch = None;
        match res {
            Ok(reg) => {
                guard.registry = Some(reg);
                guard.error = None;
            }
            Err(err) => {
                guard.error = Some(err);
            }
        }
        ctx.request_repaint();
    }
    if let Some(rx) = guard.rx_install.as_ref()
        && let Ok(res) = rx.try_recv()
    {
        guard.downloading_id = None;
        guard.rx_install = None;
        match res {
            Ok(installed) => {
                reload_addons();
                *status = Some((format!("Installed '{}' v{} from Market", installed.manifest.name, installed.manifest.version), true));
            }
            Err(err) => {
                *status = Some((format!("Market install failed: {err}"), false));
            }
        }
        ctx.request_repaint();
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 { format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0)) } else { format!("{} KB", (bytes / 1024).max(1)) }
}

static ADDON_CACHE: OnceLock<Mutex<Option<Vec<InstalledAddon>>>> = OnceLock::new();
static MAP_CHARTS_CACHE: OnceLock<Mutex<Option<Vec<StockMapEntry>>>> = OnceLock::new();
static COVER_MAPS_CACHE: OnceLock<Mutex<Option<Vec<StockMapEntry>>>> = OnceLock::new();

fn cache() -> &'static Mutex<Option<Vec<InstalledAddon>>> {
    ADDON_CACHE.get_or_init(|| Mutex::new(None))
}

fn map_charts_cache() -> &'static Mutex<Option<Vec<StockMapEntry>>> {
    MAP_CHARTS_CACHE.get_or_init(|| Mutex::new(None))
}

fn cover_maps_cache() -> &'static Mutex<Option<Vec<StockMapEntry>>> {
    COVER_MAPS_CACHE.get_or_init(|| Mutex::new(None))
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
    *cache().lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    *map_charts_cache().lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    *cover_maps_cache().lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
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

/// Collect all cover templates across installed add-ons as `(addon_id, stem, path)`.
#[allow(dead_code)]
pub fn addon_cover_templates() -> Vec<(String, String, PathBuf)> {
    let addons = installed_addons();
    if addons.is_empty() {
        return Vec::new();
    }
    addons::collect_addon_cover_templates(&addons)
}

/// Return all existing `thumbs_dir` paths from installed add-ons.
pub fn addon_thumbs_dirs() -> Vec<PathBuf> {
    let addons = installed_addons();
    if addons.is_empty() {
        return Vec::new();
    }
    addons::addon_thumbs_dirs(&addons)
}

/// Return all existing `maps_dir` paths from installed add-ons.
#[allow(dead_code)]
pub fn addon_maps_dirs() -> Vec<PathBuf> {
    let addons = installed_addons();
    if addons.is_empty() {
        return Vec::new();
    }
    addons::addon_maps_dirs(&addons)
}

/// Resolve a thumbnail image by stem from installed add-ons.
#[allow(dead_code)]
pub fn resolve_addon_thumb(stem: &str) -> Option<PathBuf> {
    let addons = installed_addons();
    if addons.is_empty() {
        return None;
    }
    addons::resolve_addon_thumb(&addons, stem)
}

/// Resolve a chart/choropleth GeoJSON map path or ID against installed add-ons first,
/// including legacy `assets/pubgen/maps/<NAME>_DESA.geojson` strings and case-insensitive IDs.
pub fn resolve_chart_map_spec(spec: &str) -> String {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if std::path::Path::new(trimmed).is_file() {
        return trimmed.to_string();
    }
    if let Some(p) = resolve_addon_map(trimmed) {
        return p.to_string_lossy().into_owned();
    }
    let base = std::path::Path::new(trimmed).file_stem().and_then(|s| s.to_str()).unwrap_or(trimmed);
    let norm = base.trim_end_matches("_DESA").trim_end_matches("_desa").to_uppercase().replace([' ', '-'], "_");
    if let Some(entry) = list_stock_map_charts_with_addons().into_iter().find(|e| e.id == norm || e.id == base.to_uppercase()) {
        return entry.path.to_string_lossy().into_owned();
    }
    trimmed.to_string()
}

/// Resolve a GeoJSON map by name or ID from installed add-ons.
pub fn resolve_addon_map(name: &str) -> Option<PathBuf> {
    let addons = installed_addons();
    if addons.is_empty() {
        return None;
    }
    addons::resolve_addon_map(&addons, name)
}

/// Return all glossary file paths provided by installed add-ons.
pub fn addon_glossary_paths() -> Vec<PathBuf> {
    installed_addons().into_iter().filter_map(|a| a.glossary_path()).collect()
}

/// Return all themes file paths provided by installed add-ons.
#[allow(dead_code)]
pub fn addon_themes_paths() -> Vec<PathBuf> {
    installed_addons().into_iter().filter_map(|a| a.themes_path()).collect()
}

/// Return all AI cover presets file paths provided by installed add-ons.
#[allow(dead_code)]
pub fn addon_ai_cover_presets_paths() -> Vec<PathBuf> {
    installed_addons().into_iter().filter_map(|a| a.ai_cover_presets_path()).collect()
}

/// Return all parsed colour theme presets contributed by installed add-ons.
pub fn addon_themes() -> Vec<AddonThemePreset> {
    installed_addons().into_iter().flat_map(|a| a.themes).collect()
}

/// Return all parsed AI cover style presets contributed by installed add-ons.
pub fn addon_ai_cover_presets() -> Vec<AddonAiCoverPreset> {
    installed_addons().into_iter().flat_map(|a| a.ai_cover_presets).collect()
}

fn title_case_map_id(s: &str) -> String {
    s.split(['_', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + c.as_str().to_lowercase().as_str(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Built-in village-level chart maps merged with `*_desa.geojson` files from installed add-ons.
pub fn list_stock_map_charts_with_addons() -> Vec<StockMapEntry> {
    let mut guard = map_charts_cache().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(ref cached) = *guard {
        return cached.clone();
    }
    let mut out = stock_maps::list_stock_map_charts();
    for dir in addon_maps_dirs() {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let lower = fname.to_ascii_lowercase();
            if lower.ends_with("_desa.geojson") {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or(fname);
                let prefix = stem.get(..stem.len().saturating_sub(5)).unwrap_or(stem);
                let id = prefix.to_uppercase();
                if !out.iter().any(|e| e.id == id) {
                    out.push(StockMapEntry { id, display_name: title_case_map_id(prefix), path });
                }
            }
        }
    }
    out.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    *guard = Some(out.clone());
    out
}

/// Built-in cover maps merged with `*.geojson` files from installed add-ons.
/// Non-`_desa` context maps take priority; if an add-on only ships `*_desa.geojson`,
/// those are also exposed as cover maps so single-file map add-ons work seamlessly.
pub fn list_stock_cover_maps_with_addons() -> Vec<StockMapEntry> {
    let mut guard = cover_maps_cache().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(ref cached) = *guard {
        return cached.clone();
    }
    let mut out = stock_maps::list_stock_cover_maps();
    let mut desa_fallbacks = Vec::new();
    for dir in addon_maps_dirs() {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let lower = fname.to_ascii_lowercase();
            if !lower.ends_with(".geojson") {
                continue;
            }
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or(fname);
            if lower.ends_with("_desa.geojson") {
                let prefix = stem.get(..stem.len().saturating_sub(5)).unwrap_or(stem);
                desa_fallbacks.push((prefix.to_uppercase(), title_case_map_id(prefix), path));
            } else {
                let id = stem.to_uppercase();
                if !out.iter().any(|e| e.id == id) {
                    out.push(StockMapEntry { id, display_name: title_case_map_id(stem), path });
                }
            }
        }
    }
    for (id, display_name, path) in desa_fallbacks {
        if !out.iter().any(|e| e.id == id) {
            out.push(StockMapEntry { id, display_name, path });
        }
    }
    out.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    *guard = Some(out.clone());
    out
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
pub fn remove_addon(id: &str) -> Result<(), String> {
    let dir = addons_dir().ok_or_else(|| "Could not determine Addons directory".to_string())?;
    addons::remove_addon(id, &dir).map_err(|e| e.to_string())?;
    reload_addons();
    Ok(())
}

/// Open the dedicated Add-ons & Market page (`pubgen.manageAddons`).
pub fn cmd_manage_addons(app: &mut DesignApp) -> Result<serde_json::Value, String> {
    if let Some(ctx) = app.egui_ctx.clone() {
        let mut ws = super::workspace::get_state(&ctx);
        ws.view = super::workspace::OrchestratorView::Addons;
        super::workspace::set_state(&ctx, ws);
        ctx.request_repaint();
    }
    Ok(serde_json::json!({ "page": "pubgenAddons", "open": true }))
}

/// Return installed add-ons as JSON (`pubgen.listAddons`).
pub fn cmd_list_addons() -> Result<serde_json::Value, String> {
    let items: Vec<serde_json::Value> = installed_addons()
        .into_iter()
        .map(|a| {
            serde_json::json!({
                "id": a.manifest.id,
                "name": a.manifest.name,
                "version": a.manifest.version,
                "note": a.manifest.note,
                "has_profile": a.profile.is_some(),
                "has_templates": a.manifest.templates_dir.is_some(),
                "cover_templates": a.list_cover_templates().len(),
                "has_thumbs": a.thumbs_dir_path().is_some(),
                "has_maps": a.maps_dir_path().is_some(),
                "has_glossary": a.glossary_path().is_some(),
                "has_themes": a.themes_path().is_some(),
                "has_ai_cover_presets": a.ai_cover_presets_path().is_some(),
                "ai_presets": a.ai_providers.len(),
            })
        })
        .collect();
    let dir = addons_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(serde_json::json!({ "dir": dir, "addons": items }))
}

/// Install a `.pgsaddon` archive (`pubgen.installAddon`). Without `path`, opens the native picker.
pub fn cmd_install_addon(app: &mut DesignApp, p: &serde_json::Value) -> Result<serde_json::Value, String> {
    if let Some(path) = p.get("path").and_then(serde_json::Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
        let installed = install_addon_zip(Path::new(path))?;
        if let Some(ctx) = app.egui_ctx.clone() {
            super::with_state(&ctx, |st| {
                st.addons_status = Some((format!("Installed add-on '{}' v{}", installed.manifest.name, installed.manifest.version), true));
            });
            ctx.request_repaint();
        }
        return Ok(serde_json::json!({
            "installed": true,
            "id": installed.manifest.id,
            "name": installed.manifest.name,
            "version": installed.manifest.version,
        }));
    }

    let ctx = app.egui_ctx.clone();
    let _ = app.ask_open("pubgenAddon", crate::app::file_dialogs::Bound::App, move |_app, path| {
        let result = install_addon_zip(Path::new(&path));
        if let Some(ctx) = &ctx {
            super::with_state(ctx, |st| match &result {
                Ok(installed) => {
                    st.addons_status = Some((format!("Installed add-on '{}' v{}", installed.manifest.name, installed.manifest.version), true));
                }
                Err(err) => {
                    st.addons_status = Some((format!("Install failed: {err}"), false));
                }
            });
            ctx.request_repaint();
        }
        result.map(|_| serde_json::Value::Null)
    });
    Ok(serde_json::json!({ "dialog": "pubgenAddon", "open": true }))
}

/// Remove an installed add-on by `id` (`pubgen.removeAddon`).
pub fn cmd_remove_addon(app: &mut DesignApp, p: &serde_json::Value) -> Result<serde_json::Value, String> {
    let id = p.get("id").and_then(serde_json::Value::as_str).map(str::trim).filter(|s| !s.is_empty()).ok_or("missing id")?;
    remove_addon(id)?;
    if let Some(ctx) = app.egui_ctx.clone() {
        super::with_state(&ctx, |st| {
            st.addons_status = Some((format!("Removed add-on '{id}'"), true));
        });
        ctx.request_repaint();
    }
    Ok(serde_json::json!({ "removed": true, "id": id }))
}

/// Render the Add-ons Manager dialog window.
pub fn dialog_addons_ui(app: &mut DesignApp, ctx: &egui::Context, st: &mut super::PubgenState) {
    if !st.dialog_addons_open {
        return;
    }
    let t = crate::theme::Tokens::get(ctx);
    let mut open = st.dialog_addons_open;
    let mut should_install = false;
    let mut remove_id: Option<String> = None;
    let mut should_reload = false;
    let mut close = false;

    egui::Window::new("PubGen Add-ons (.pgsaddon)")
        .id(egui::Id::unique("pubgen_addons_dialog"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size([460.0, 320.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Install Add-on (.pgsaddon)…").clicked() {
                    should_install = true;
                }
                if ui.button("Refresh").clicked() {
                    should_reload = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                });
            });
            if let Some(dir) = addons_dir() {
                ui.label(egui::RichText::new(format!("Folder: {}", dir.display())).size(10.0).color(t.text_dim));
            }
            if let Some((msg, ok)) = &st.addons_status {
                let col = if *ok { t.success } else { egui::Color32::from_rgb(220, 80, 80) };
                ui.label(egui::RichText::new(msg).size(10.5).color(col));
            }
            ui.separator();

            let list = installed_addons();
            if list.is_empty() {
                ui.label(egui::RichText::new("No external add-ons installed yet.").size(11.0).color(t.text_dim));
                ui.label(
                    egui::RichText::new(
                        "Install a .pgsaddon package to add custom publication profiles, templates, glossaries, or AI proxy presets.",
                    )
                    .size(10.0)
                    .color(t.text_dim),
                );
            } else {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for addon in &list {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(format!("{} v{}", addon.manifest.name, addon.manifest.version)).strong());
                                ui.label(egui::RichText::new(format!("({})", addon.manifest.id)).size(10.0).color(t.text_dim));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("Remove").clicked() {
                                        remove_id = Some(addon.manifest.id.clone());
                                    }
                                });
                            });
                            if !addon.manifest.description.is_empty() {
                                ui.label(egui::RichText::new(&addon.manifest.description).size(10.5));
                            }
                            let mut caps = Vec::new();
                            if addon.profile.is_some() {
                                caps.push("Profile");
                            }
                            if addon.manifest.templates_dir.is_some() {
                                caps.push("Templates");
                            }
                            if !addon.list_cover_templates().is_empty() {
                                caps.push("Covers");
                            }
                            if addon.thumbs_dir_path().is_some() {
                                caps.push("Thumbs");
                            }
                            if addon.maps_dir_path().is_some() {
                                caps.push("Maps");
                            }
                            if addon.glossary_path().is_some() {
                                caps.push("Glossary");
                            }
                            if addon.themes_path().is_some() {
                                caps.push("Themes");
                            }
                            if addon.ai_cover_presets_path().is_some() {
                                caps.push("AI Cover Presets");
                            }
                            if !addon.ai_providers.is_empty() {
                                caps.push("AI Presets");
                            }
                            if !caps.is_empty() {
                                ui.label(egui::RichText::new(format!("Provides: {}", caps.join(" · "))).size(9.5).color(t.text_dim));
                            }
                        });
                    }
                });
            }
        });

    if should_reload {
        reload_addons();
        st.addons_status = Some(("Refreshed add-on list".to_string(), true));
    }
    if should_install {
        let _ = cmd_install_addon(app, &serde_json::Value::Null);
    }
    if let Some(id) = remove_id {
        match remove_addon(&id) {
            Ok(()) => st.addons_status = Some((format!("Removed add-on '{id}'"), true)),
            Err(err) => st.addons_status = Some((format!("Remove failed: {err}"), false)),
        }
    }
    st.dialog_addons_open = open && !close;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum AddonsPageTab {
    #[default]
    Installed,
    BuiltIn,
    Market,
}

fn addons_capability_labels(addon: &InstalledAddon) -> Vec<&'static str> {
    let mut caps = Vec::new();
    if addon.profile.is_some() {
        caps.push("Profile");
    }
    if addon.manifest.templates_dir.is_some() {
        caps.push("Templates");
    }
    if !addon.list_cover_templates().is_empty() {
        caps.push("Covers");
    }
    if addon.thumbs_dir_path().is_some() {
        caps.push("Thumbs");
    }
    if addon.maps_dir_path().is_some() {
        caps.push("Maps");
    }
    if addon.glossary_path().is_some() {
        caps.push("Glossary");
    }
    if addon.themes_path().is_some() {
        caps.push("Themes");
    }
    if addon.ai_cover_presets_path().is_some() {
        caps.push("AI Cover Presets");
    }
    if !addon.ai_providers.is_empty() {
        caps.push("AI Presets");
    }
    caps
}

fn builtin_addon_cards() -> &'static [(&'static str, &'static str, &'static str, &'static [&'static str])] {
    &[
        (
            "bps_brs",
            "BPS Berita Resmi Statistik (BRS)",
            "Default built-in BRS rules, profile, and cover template.",
            &["Profile", "Extensions", "Covers"],
        ),
        (
            "bps_dda",
            "BPS Daerah Dalam Angka (DDA)",
            "Default built-in DDA rules, profile, cover/page templates, thumbnails, and glossary.",
            &["Profile", "Extensions", "Templates", "Covers", "Thumbs", "Glossary"],
        ),
        ("bps_general_report", "BPS General Report", "Default general statistical report profile.", &["Profile"]),
        ("corporate_annual", "Corporate Annual Report", "Default corporate annual report profile.", &["Profile"]),
        ("academic_monograph", "Academic Monograph", "Default academic monograph profile.", &["Profile"]),
    ]
}

/// Render the full-page **Add-ons & Market** view inside the Orchestrator workspace.
pub fn show_addons_page(app: &mut DesignApp, ui: &mut egui::Ui, ws: &mut super::workspace::OrchestratorWorkspaceState) {
    let ctx = ui.ctx().clone();
    let t = crate::theme::Tokens::get(&ctx);
    let tab_id = egui::Id::unique("pubgen_addons_page_tab");
    let query_id = egui::Id::unique("pubgen_addons_page_query");

    let mut active_tab = ctx.data(|d| d.get_temp::<AddonsPageTab>(tab_id)).unwrap_or_default();
    let mut query = ctx.data(|d| d.get_temp::<String>(query_id)).unwrap_or_default();
    let mut status = super::with_state(&ctx, |st| st.addons_status.clone());
    let mut should_install = false;
    let mut should_reload = false;
    let mut remove_id: Option<String> = None;

    egui::Frame::NONE.fill(t.pasteboard).inner_margin(egui::Margin::symmetric(28, 22)).show(ui, |ui| {
        // Header bar
        ui.horizontal(|ui| {
            if ui.button("← Home").clicked() {
                ws.view = super::workspace::OrchestratorView::Home;
            }
            if !ws.cards.is_empty() && ui.button("Open Studio").clicked() {
                ws.view = super::workspace::OrchestratorView::Studio;
            }
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Add-ons & Market").size(20.0).strong().color(t.text_strong));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Refresh").clicked() {
                    should_reload = true;
                }
                if ui.button("Install Add-on (.pgsaddon)…").clicked() {
                    should_install = true;
                }
            });
        });

        ui.add_space(6.0);
        if let Some(dir) = addons_dir() {
            ui.label(egui::RichText::new(format!("Add-ons folder: {}", dir.display())).size(10.5).color(t.text_dim));
        }
        if let Some((msg, ok)) = &status {
            let col = if *ok { t.success } else { egui::Color32::from_rgb(220, 80, 80) };
            ui.label(egui::RichText::new(msg).size(11.0).color(col));
        }

        ui.add_space(12.0);

        // Tabs + search row
        ui.horizontal(|ui| {
            let installed_count = installed_addons().len();
            let builtin_count = builtin_addon_cards().len();
            ui.selectable_value(&mut active_tab, AddonsPageTab::Installed, format!("Installed ({installed_count})"));
            ui.selectable_value(&mut active_tab, AddonsPageTab::BuiltIn, format!("Built-in ({builtin_count})"));
            ui.selectable_value(&mut active_tab, AddonsPageTab::Market, "Market");

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_sized([220.0, 24.0], egui::TextEdit::singleline(&mut query).hint_text("Search add-ons…"));
            });
        });

        ui.separator();
        ui.add_space(8.0);

        let q = query.trim().to_ascii_lowercase();
        egui::ScrollArea::vertical().show(ui, |ui| match active_tab {
            AddonsPageTab::Installed => {
                let list: Vec<InstalledAddon> = installed_addons()
                    .into_iter()
                    .filter(|a| {
                        q.is_empty()
                            || a.manifest.id.to_ascii_lowercase().contains(&q)
                            || a.manifest.name.to_ascii_lowercase().contains(&q)
                            || a.manifest.description.to_ascii_lowercase().contains(&q)
                    })
                    .collect();
                if list.is_empty() {
                    ui.group(|ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(egui::RichText::new("No external add-ons installed.").size(13.0).strong().color(t.text_strong));
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(
                                "Install a .pgsaddon package to add custom publication profiles, cover templates, themes, maps, glossaries, or AI proxy presets without rebuilding PubGen Studio.",
                            )
                            .size(11.0)
                            .color(t.text_dim),
                        );
                        ui.add_space(8.0);
                        if ui.button("Install Add-on (.pgsaddon)…").clicked() {
                            should_install = true;
                        }
                    });
                } else {
                    for addon in &list {
                        ui.group(|ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(format!("{} v{}", addon.manifest.name, addon.manifest.version)).size(13.0).strong());
                                ui.label(egui::RichText::new(format!("({})", addon.manifest.id)).size(10.5).color(t.text_dim));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button("Remove").clicked() {
                                        remove_id = Some(addon.manifest.id.clone());
                                    }
                                });
                            });
                            if !addon.manifest.description.is_empty() {
                                ui.label(egui::RichText::new(&addon.manifest.description).size(11.0));
                            }
                            if !addon.manifest.note.trim().is_empty() {
                                ui.label(egui::RichText::new(format!("Note: {}", addon.manifest.note.trim())).size(9.5).color(t.text_dim));
                            }
                            let caps = addons_capability_labels(addon);
                            if !caps.is_empty() {
                                ui.label(egui::RichText::new(format!("Provides: {}", caps.join(" · "))).size(10.0).color(t.text_dim));
                            }
                        });
                        ui.add_space(6.0);
                    }
                }
            }
            AddonsPageTab::BuiltIn => {
                for (id, name, desc, caps) in builtin_addon_cards() {
                    if !q.is_empty()
                        && !id.to_ascii_lowercase().contains(&q)
                        && !name.to_ascii_lowercase().contains(&q)
                        && !desc.to_ascii_lowercase().contains(&q)
                    {
                        continue;
                    }
                    ui.group(|ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(*name).size(13.0).strong().color(t.text_strong));
                            ui.label(egui::RichText::new(format!("({id})")).size(10.5).color(t.text_dim));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new("Built-in").size(10.0).color(t.success));
                            });
                        });
                        ui.label(egui::RichText::new(*desc).size(11.0));
                        ui.label(egui::RichText::new(format!("Provides: {}", caps.join(" · "))).size(10.0).color(t.text_dim));
                    });
                    ui.add_space(6.0);
                }
            }
            AddonsPageTab::Market => {
                poll_market_tasks(&ctx, &mut status);
                let should_auto_fetch = {
                    let mut guard = market_state().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    if !guard.initialized {
                        guard.initialized = true;
                        true
                    } else {
                        false
                    }
                };
                if should_auto_fetch {
                    trigger_market_fetch(&ctx);
                }
                let filter_id = egui::Id::unique("pubgen_market_access_filter");
                let cat_filter_id = egui::Id::unique("pubgen_market_category_filter");
                let mut access_filter = ctx.data(|d| d.get_temp::<u8>(filter_id)).unwrap_or(0);
                let mut category_filter = ctx.data(|d| d.get_temp::<String>(cat_filter_id)).unwrap_or_default();
                let mut refresh_market = false;
                let mut install_entry: Option<MarketAddonEntry> = None;

                let (loading, downloading_id, reg_opt, err_opt) = {
                    let guard = market_state().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    (guard.loading, guard.downloading_id.clone(), guard.registry.clone(), guard.error.clone())
                };

                // Collect unique categories from the registry for the category filter dropdown.
                let mut categories: Vec<String> = Vec::new();
                if let Some(ref reg) = reg_opt {
                    for e in &reg.addons {
                        for p in &e.provides {
                            let trimmed = p.trim();
                            if !trimmed.is_empty() && !categories.iter().any(|c| c.eq_ignore_ascii_case(trimmed)) {
                                categories.push(trimmed.to_string());
                            }
                        }
                    }
                    categories.sort();
                }

                // Filter bar (Access + Category + Actions)
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                    ui.label(egui::RichText::new("Access:").size(12.0).color(t.text_dim));
                    ui.selectable_value(&mut access_filter, 0, egui::RichText::new("All").size(12.0));
                    ui.selectable_value(&mut access_filter, 1, egui::RichText::new("Free").size(12.0));
                    ui.selectable_value(&mut access_filter, 2, egui::RichText::new("Paid").size(12.0));

                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("Category:").size(12.0).color(t.text_dim));
                    let cat_label = if category_filter.is_empty() { "All Categories".to_string() } else { category_filter.clone() };
                    crate::widgets::ComboBox::from_id_salt("pubgen_market_category_combo")
                        .selected_text(cat_label)
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(category_filter.is_empty(), "All Categories").clicked() {
                                category_filter.clear();
                            }
                            for cat in &categories {
                                let is_sel = category_filter.eq_ignore_ascii_case(cat);
                                if ui.selectable_label(is_sel, cat).clicked() {
                                    category_filter = cat.clone();
                                }
                            }
                        });

                    ui.add_space(10.0);
                    if ui
                        .add_enabled(!loading, egui::Button::new(egui::RichText::new(if loading { "Refreshing…" } else { "Refresh Market" }).size(12.0)))
                        .clicked()
                    {
                        refresh_market = true;
                    }
                    if ui.button(egui::RichText::new("Install Local .pgsaddon…").size(12.0)).clicked() {
                        should_install = true;
                    }
                });
                ctx.data_mut(|d| {
                    d.insert_temp(filter_id, access_filter);
                    d.insert_temp(cat_filter_id, category_filter.clone());
                });

                ui.add_space(6.0);
                if let Some(ref err) = err_opt {
                    ui.label(
                        egui::RichText::new(format!("Could not refresh registry (showing cached list if available): {err}"))
                            .size(11.5)
                            .color(egui::Color32::from_rgb(220, 140, 60)),
                    );
                    ui.add_space(4.0);
                }

                if let Some(ref reg) = reg_opt {
                    if !reg.updated_at.is_empty() {
                        ui.label(
                            egui::RichText::new(format!("{} add-on(s) · Updated {} · {}", reg.addons.len(), reg.updated_at, market_registry_url()))
                                .size(11.0)
                                .color(t.text_dim),
                        );
                    }
                    ui.add_space(10.0);
                    let installed = installed_addons();
                    let cur_pgs = env!("CARGO_PKG_VERSION");
                    let items: Vec<&MarketAddonEntry> = reg
                        .addons
                        .iter()
                        .filter(|e| match access_filter {
                            1 => !e.is_paid(),
                            2 => e.is_paid(),
                            _ => true,
                        })
                        .filter(|e| category_filter.is_empty() || e.provides.iter().any(|p| p.eq_ignore_ascii_case(&category_filter)))
                        .filter(|e| {
                            q.is_empty()
                                || e.id.to_ascii_lowercase().contains(&q)
                                || e.name.to_ascii_lowercase().contains(&q)
                                || e.description.to_ascii_lowercase().contains(&q)
                                || e.note.to_ascii_lowercase().contains(&q)
                        })
                        .collect();

                    if items.is_empty() {
                        ui.label(egui::RichText::new("No matching add-ons found in the registry.").size(12.5).color(t.text_dim));
                    } else {
                        let avail_w = (ui.available_width() - 8.0).max(260.0);
                        let gap = 12.0;
                        let min_card_w = 290.0;
                        let cols = ((avail_w + gap) / (min_card_w + gap)).floor().max(1.0) as usize;
                        let card_w = ((avail_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(220.0);

                        for chunk in items.chunks(cols) {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for &entry in chunk {
                                    let is_downloading = downloading_id.as_deref() == Some(entry.id.as_str());
                                    let st_kind = addons_market::compare_status(entry, &installed, cur_pgs);
                                    ui.allocate_ui_with_layout(egui::vec2(card_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                    egui::Frame::NONE
                                        .fill(t.panel)
                                        .stroke(egui::Stroke::new(1.0, t.field_border))
                                        .corner_radius(egui::CornerRadius::same(t.radius.max(6)))
                                        .inner_margin(egui::Margin::same(14))
                                        .show(ui, |ui| {
                                            ui.set_width((card_w - 28.0).max(180.0));

                                            // Title + access badge
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(egui::RichText::new(&entry.name).size(14.5).strong().color(t.text_strong));
                                            });
                                            ui.add_space(2.0);
                                            let mut sub = format!("{} · v{}", entry.id, entry.version);
                                            if let Some(sz) = entry.size_bytes {
                                                sub.push_str(&format!(" · {}", format_bytes(sz)));
                                            }
                                            if !entry.author.is_empty() {
                                                sub.push_str(&format!(" · {}", entry.author));
                                            }
                                            ui.label(egui::RichText::new(sub).size(11.0).color(t.text_dim));

                                            ui.add_space(6.0);
                                            // Badges row (access + categories)
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                                                let (acc_text, acc_color) = if entry.is_paid() {
                                                    (entry.price_label.as_deref().unwrap_or("Paid"), t.accent)
                                                } else {
                                                    ("Free", t.success)
                                                };
                                                egui::Frame::NONE
                                                    .fill(acc_color.linear_multiply(0.18))
                                                    .corner_radius(egui::CornerRadius::same(10))
                                                    .inner_margin(egui::Margin::symmetric(8, 2))
                                                    .show(ui, |ui| {
                                                        ui.label(egui::RichText::new(acc_text).size(10.5).strong().color(acc_color));
                                                    });
                                                for cat in &entry.provides {
                                                    egui::Frame::NONE
                                                        .fill(t.accent.linear_multiply(0.15))
                                                        .corner_radius(egui::CornerRadius::same(10))
                                                        .inner_margin(egui::Margin::symmetric(8, 2))
                                                        .show(ui, |ui| {
                                                            ui.label(egui::RichText::new(cat).size(10.5).color(t.accent));
                                                        });
                                                }
                                            });

                                            if !entry.description.is_empty() {
                                                ui.add_space(8.0);
                                                ui.add(egui::Label::new(egui::RichText::new(&entry.description).size(12.0).color(t.text)).wrap());
                                            }
                                            if !entry.note.trim().is_empty() {
                                                ui.add_space(6.0);
                                                ui.add(
                                                    egui::Label::new(
                                                        egui::RichText::new(format!("Note: {}", entry.note.trim())).size(10.8).color(t.text_dim),
                                                    )
                                                    .wrap(),
                                                );
                                            }

                                            ui.add_space(10.0);
                                            ui.separator();
                                            ui.add_space(6.0);

                                            // Action row (always visible inside card)
                                            ui.horizontal(|ui| {
                                                if entry.is_paid() {
                                                    let lbl = entry.price_label.as_deref().unwrap_or("Buy");
                                                    if let Some(ref url) = entry.buy_url
                                                        && ui.add_sized([ui.available_width(), 28.0], egui::Button::new(egui::RichText::new(lbl).size(12.0).strong())).clicked()
                                                    {
                                                        ctx.open_url(egui::OpenUrl::new_tab(url.clone()));
                                                    } else if entry.buy_url.is_none() {
                                                        ui.label(egui::RichText::new(lbl).size(11.5).color(t.text_dim));
                                                    }
                                                } else {
                                                    match st_kind {
                                                        MarketStatus::Incompatible { ref min_pgs } => {
                                                            ui.label(
                                                                egui::RichText::new(format!("Requires PGS ≥ {min_pgs}"))
                                                                    .size(11.5)
                                                                    .color(t.text_dim),
                                                            );
                                                        }
                                                        MarketStatus::UpToDate => {
                                                            ui.label(egui::RichText::new("✓ Installed").size(12.0).strong().color(t.success));
                                                        }
                                                        MarketStatus::UpdateAvailable { ref installed, ref latest } => {
                                                            let lbl = if is_downloading {
                                                                "Updating…".to_string()
                                                            } else {
                                                                format!("Update ({installed} → {latest})")
                                                            };
                                                            if ui
                                                                .add_enabled(
                                                                    downloading_id.is_none(),
                                                                    egui::Button::new(egui::RichText::new(lbl).size(12.0).strong())
                                                                        .min_size(egui::vec2(ui.available_width(), 28.0)),
                                                                )
                                                                .clicked()
                                                            {
                                                                install_entry = Some(entry.clone());
                                                            }
                                                        }
                                                        MarketStatus::NotInstalled => {
                                                            let lbl = if is_downloading { "Downloading…" } else { "Install" };
                                                            if ui
                                                                .add_enabled(
                                                                    downloading_id.is_none(),
                                                                    egui::Button::new(egui::RichText::new(lbl).size(12.0).strong())
                                                                        .min_size(egui::vec2(ui.available_width(), 28.0)),
                                                                )
                                                                .clicked()
                                                            {
                                                                install_entry = Some(entry.clone());
                                                            }
                                                        }
                                                    }
                                                }
                                            });
                                        });
                                    });
                                }
                            });
                            ui.add_space(gap);
                        }
                    }
                } else if loading {
                    ui.label(egui::RichText::new("Loading add-ons catalog…").size(12.5).color(t.text_dim));
                } else {
                    ui.label(
                        egui::RichText::new("No catalog loaded yet. Click Refresh Market or install a local .pgsaddon file.")
                            .size(12.5)
                            .color(t.text_dim),
                    );
                }

                if refresh_market {
                    trigger_market_fetch(&ctx);
                }
                if let Some(entry) = install_entry {
                    trigger_market_install(&ctx, entry);
                }
            }
        });
    });

    if should_reload {
        reload_addons();
        status = Some(("Refreshed add-on list".to_string(), true));
    }
    if should_install {
        let _ = cmd_install_addon(app, &serde_json::Value::Null);
    }
    if let Some(id) = remove_id {
        match remove_addon(&id) {
            Ok(()) => status = Some((format!("Removed add-on '{id}'"), true)),
            Err(err) => status = Some((format!("Remove failed: {err}"), false)),
        }
    }
    super::with_state(&ctx, |st| {
        st.addons_status = status;
    });
    ctx.data_mut(|d| {
        d.insert_temp(tab_id, active_tab);
        d.insert_temp(query_id, query);
    });
}
