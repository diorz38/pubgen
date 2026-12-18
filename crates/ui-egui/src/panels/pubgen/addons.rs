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
    update_queue: Vec<MarketAddonEntry>,
    registry: Option<MarketRegistry>,
    error: Option<String>,
    rx_fetch: Option<Receiver<Result<MarketRegistry, String>>>,
    rx_install: Option<Receiver<Result<InstalledAddon, String>>>,
    rx_download: Option<Receiver<Result<PathBuf, String>>>,
}

#[derive(Default)]
struct MarketImageCache {
    textures: std::collections::HashMap<String, egui::TextureHandle>,
    failed: std::collections::HashSet<String>,
    in_flight: std::collections::HashSet<String>,
    pending_decode: Vec<(String, Vec<u8>)>,
    rx: Option<Receiver<(String, Result<Vec<u8>, String>)>>,
    tx: Option<mpsc::Sender<(String, Result<Vec<u8>, String>)>>,
}

static MARKET_IMAGES: OnceLock<Mutex<MarketImageCache>> = OnceLock::new();

fn market_images() -> &'static Mutex<MarketImageCache> {
    MARKET_IMAGES.get_or_init(|| Mutex::new(MarketImageCache::default()))
}

fn poll_market_images(ctx: &egui::Context) {
    let mut cache = market_images().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut received = Vec::new();
    if let Some(rx) = cache.rx.as_ref() {
        while let Ok(item) = rx.try_recv() {
            received.push(item);
        }
    }
    for (url, res) in received {
        cache.in_flight.remove(&url);
        match res {
            Ok(bytes) => cache.pending_decode.push((url, bytes)),
            Err(_) => {
                cache.failed.insert(url);
            }
        }
    }
    let to_decode = std::mem::take(&mut cache.pending_decode);
    drop(cache);

    for (url, bytes) in to_decode {
        let decoded = designcraft_render::decode_pixmap_page(&bytes, 0).map(|pm| {
            let ci = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data_as_u8_slice());
            crate::widgets::fit_texture(ci, 640)
        });
        let mut cache = market_images().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(ci) = decoded {
            let tex = ctx.load_texture(format!("pgs_market_img_{url}"), ci, egui::TextureOptions::LINEAR);
            cache.textures.insert(url, tex);
        } else {
            cache.failed.insert(url);
        }
    }
}

enum MarketImageStatus {
    Ready(egui::TextureHandle),
    Loading,
    Unavailable,
}

fn request_market_image(ctx: &egui::Context, url: &str) -> MarketImageStatus {
    let trimmed = url.trim();
    if trimmed.is_empty() || !trimmed.starts_with("https://") {
        return MarketImageStatus::Unavailable;
    }
    let mut cache = market_images().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(tex) = cache.textures.get(trimmed) {
        return MarketImageStatus::Ready(tex.clone());
    }
    if cache.failed.contains(trimmed) {
        return MarketImageStatus::Unavailable;
    }
    if cache.in_flight.contains(trimmed) {
        return MarketImageStatus::Loading;
    }
    let tx = if let Some(ref existing) = cache.tx {
        existing.clone()
    } else {
        let (tx, rx) = mpsc::channel();
        cache.tx = Some(tx.clone());
        cache.rx = Some(rx);
        tx
    };
    let url_owned = trimmed.to_string();
    cache.in_flight.insert(url_owned.clone());
    drop(cache);

    let ctx_bg = ctx.clone();
    let _ = std::thread::Builder::new().name("pgs-market-img".into()).spawn(move || {
        let res = addons_market::fetch_image_bytes(&url_owned).map_err(|e| e.to_string());
        let _ = tx.send((url_owned, res));
        ctx_bg.request_repaint();
    });
    MarketImageStatus::Loading
}

fn category_visual(provides: &[String]) -> (&'static str, &'static str, egui::Color32) {
    let first = provides.first().map(|s| s.to_ascii_lowercase()).unwrap_or_default();
    if first.contains("publication") {
        ("Publication Pack", "Publication", egui::Color32::from_rgb(79, 70, 229))
    } else if first.contains("map") {
        ("Map Pack", "GeoJSON", egui::Color32::from_rgb(16, 185, 129))
    } else if first.contains("cover") {
        ("Cover Pack", "Covers", egui::Color32::from_rgb(234, 88, 12))
    } else if first.contains("template") {
        ("Template Pack", "Templates", egui::Color32::from_rgb(59, 130, 246))
    } else if first.contains("theme") {
        ("Theme Pack", "Themes", egui::Color32::from_rgb(147, 51, 234))
    } else if first.contains("gloss") {
        ("Glossary", "Terms", egui::Color32::from_rgb(13, 148, 136))
    } else if first.contains("ai") {
        ("AI Presets", "Presets", egui::Color32::from_rgb(217, 119, 6))
    } else {
        ("Add-on", "Package", egui::Color32::from_rgb(100, 116, 139))
    }
}

fn draw_addon_card_banner(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    entry: &MarketAddonEntry,
    width: f32,
    t: &crate::theme::Tokens,
    lang: &str,
) -> egui::Response {
    let banner_h = if entry.thumbnail_url.is_some() { 82.0 } else { 36.0 };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, banner_h), egui::Sense::click());
    // W5.2: the banner opens the add-on preview, so it says so by name.
    let banner_name = crate::i18n::tr(lang, "Add-on preview: {name}").replace("{name}", &entry.name);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, banner_name.as_str()));
    let (label, tag, color) = category_visual(&entry.provides);

    let mut drew_image = false;
    if let Some(ref thumb_url) = entry.thumbnail_url {
        match request_market_image(ctx, thumb_url) {
            MarketImageStatus::Ready(tex) => {
                ui.painter().rect_filled(rect, 4.0, t.panel_darker);
                ui.painter().image(
                    tex.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                drew_image = true;
            }
            MarketImageStatus::Loading => {
                ui.painter().rect_filled(rect, 4.0, t.panel_darker);
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    crate::i18n::tr(lang, "Loading preview…"),
                    egui::FontId::proportional(10.5),
                    t.text_dim,
                );
                drew_image = true;
            }
            MarketImageStatus::Unavailable => {}
        }
    }

    if !drew_image {
        ui.painter().rect_filled(rect, 4.0, color.linear_multiply(0.14));
        ui.painter().rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(1.0, color.linear_multiply(0.32)),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            egui::pos2(rect.min.x + 10.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            crate::i18n::tr(lang, label),
            egui::FontId::proportional(11.0),
            color,
        );
        ui.painter().text(
            egui::pos2(rect.max.x - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            if entry.preview_urls.is_empty() { tag } else { crate::i18n::tr(lang, "Preview") },
            egui::FontId::proportional(10.0),
            t.text_dim,
        );
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, egui::Color32::from_black_alpha(65));
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            crate::i18n::tr(lang, "Click to Preview"),
            egui::FontId::proportional(11.0),
            egui::Color32::WHITE,
        );
    }

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn queue_market_updates(ctx: &egui::Context, entries: Vec<MarketAddonEntry>, lang: &str) {
    if entries.is_empty() {
        return;
    }
    let first = {
        let mut guard = market_state().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.update_queue = entries;
        if guard.downloading_id.is_none() { Some(guard.update_queue.remove(0)) } else { None }
    };
    if let Some(entry) = first {
        trigger_market_install(ctx, entry, lang);
    }
}

#[derive(Default)]
struct PreviewPopupActions {
    close: bool,
    install: Option<MarketAddonEntry>,
    download: Option<MarketAddonEntry>,
    remove_id: Option<String>,
}

fn show_market_preview_popup(
    ctx: &egui::Context,
    entry: &MarketAddonEntry,
    installed: &[InstalledAddon],
    downloading_id: Option<&str>,
    cur_pgs: &str,
    t: &crate::theme::Tokens,
    lang: &str,
) -> PreviewPopupActions {
    let mut actions = PreviewPopupActions::default();
    let slide_id = egui::Id::unique(("pubgen_market_preview_slide", &entry.id));
    let mut slide_idx = ctx.data(|d| d.get_temp::<usize>(slide_id)).unwrap_or(0);
    let mut open = true;
    let is_downloading = downloading_id == Some(entry.id.as_str());
    let st_kind = addons_market::compare_status(entry, installed, cur_pgs);

    // Build gallery URLs: explicit preview_urls first, otherwise fall back to thumbnail_url.
    let mut gallery: Vec<&str> = entry.preview_urls.iter().map(String::as_str).filter(|s| !s.trim().is_empty()).collect();
    if gallery.is_empty()
        && let Some(ref thumb) = entry.thumbnail_url
        && !thumb.trim().is_empty()
    {
        gallery.push(thumb.as_str());
    }
    if !gallery.is_empty() {
        slide_idx = slide_idx.min(gallery.len() - 1);
    }

    egui::Window::new(&entry.name)
        .id(egui::Id::unique("pubgen_market_preview_popup"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(520.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            // Preview gallery area with clean fallback when no images are provided.
            let img_w = ui.available_width().max(260.0);
            let img_h = 220.0;
            if let Some(&url) = gallery.get(slide_idx) {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(img_w, img_h), egui::Sense::hover());
                ui.painter().rect_filled(rect, 6.0, t.panel_darker);
                match request_market_image(ctx, url) {
                    MarketImageStatus::Ready(tex) => {
                        let tex_size = tex.size_vec2();
                        let scale = (rect.width() / tex_size.x.max(1.0)).min(rect.height() / tex_size.y.max(1.0));
                        let fit = egui::Rect::from_center_size(rect.center(), tex_size * scale);
                        ui.painter().image(
                            tex.id(),
                            fit,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    }
                    MarketImageStatus::Loading => {
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            crate::i18n::tr(lang, "Loading preview image…"),
                            egui::FontId::proportional(12.0),
                            t.text_dim,
                        );
                    }
                    MarketImageStatus::Unavailable => {
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            crate::i18n::tr(lang, "Preview image could not be loaded."),
                            egui::FontId::proportional(12.0),
                            t.text_dim,
                        );
                    }
                }
                if gallery.len() > 1 {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.button(crate::i18n::tr(lang, "← Prev")).clicked() {
                            slide_idx = if slide_idx == 0 { gallery.len() - 1 } else { slide_idx - 1 };
                        }
                        ui.label(egui::RichText::new(format!("{} / {}", slide_idx + 1, gallery.len())).size(11.0).color(t.text_dim));
                        if ui.button(crate::i18n::tr(lang, "Next →")).clicked() {
                            slide_idx = (slide_idx + 1) % gallery.len();
                        }
                    });
                }
            } else {
                let (label, _, color) = category_visual(&entry.provides);
                let (rect, _) = ui.allocate_exact_size(egui::vec2(img_w, 72.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 6.0, color.linear_multiply(0.12));
                ui.painter().rect_stroke(rect, 6.0, egui::Stroke::new(1.0, color.linear_multiply(0.28)), egui::StrokeKind::Inside);
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    crate::i18n::tr(lang, "{label} — No preview images provided for this add-on").replace("{label}", label),
                    egui::FontId::proportional(11.5),
                    t.text_dim,
                );
            }

            ui.add_space(8.0);
            let mut meta = format!("{} · v{}", entry.id, entry.version);
            if let Some(sz) = entry.size_bytes {
                meta.push_str(&format!(" · {}", format_bytes(sz)));
            }
            if !entry.author.is_empty() {
                meta.push_str(&format!(" · {}", entry.author));
            }
            if let Some(ref min_pgs) = entry.min_pgs_version {
                meta.push_str(&crate::i18n::tr(lang, " · PGS ≥ {min_pgs}").replace("{min_pgs}", min_pgs));
            }
            if let Some(ref updated) = entry.updated_at
                && !updated.trim().is_empty()
            {
                meta.push_str(&crate::i18n::tr(lang, " · Updated {updated}").replace("{updated}", updated));
            }
            ui.label(egui::RichText::new(meta).size(11.0).color(t.text_dim));

            if !entry.provides.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(crate::i18n::tr(lang, "Provides: {caps}").replace("{caps}", &entry.provides.join(" · "))).size(11.0).color(t.accent));
            }
            if !entry.description.is_empty() {
                ui.add_space(6.0);
                ui.add(egui::Label::new(egui::RichText::new(&entry.description).size(12.0).color(t.text)).wrap());
            }
            if let Some(ref changelog) = entry.changelog
                && !changelog.trim().is_empty()
            {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(crate::i18n::tr(lang, "What's new")).size(11.0).strong().color(t.text_strong));
                ui.add(egui::Label::new(egui::RichText::new(changelog.trim()).size(11.0).color(t.text)).wrap());
            }
            if !entry.note.trim().is_empty() {
                ui.add_space(6.0);
                ui.add(egui::Label::new(egui::RichText::new(crate::i18n::tr(lang, "Note: {note}").replace("{note}", entry.note.trim())).size(10.8).color(t.text_dim)).wrap());
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if entry.is_paid() {
                    let lbl = entry.price_label.as_deref().unwrap_or(crate::i18n::tr(lang, "Buy"));
                    if let Some(ref url) = entry.buy_url
                        && ui.button(egui::RichText::new(lbl).size(12.0).strong()).clicked()
                    {
                        ctx.open_url(egui::OpenUrl::new_tab(url.clone()));
                    } else if entry.buy_url.is_none() {
                        ui.label(egui::RichText::new(lbl).size(11.5).color(t.text_dim));
                    }
                } else {
                    match st_kind {
                        MarketStatus::Incompatible { ref min_pgs } => {
                            ui.label(egui::RichText::new(crate::i18n::tr(lang, "Requires PGS ≥ {min_pgs}").replace("{min_pgs}", min_pgs)).size(11.5).color(t.text_dim));
                        }
                        MarketStatus::UpToDate => {
                            ui.label(egui::RichText::new(crate::i18n::tr(lang, "✓ Installed")).size(12.0).strong().color(t.success));
                            if ui.button(crate::i18n::tr(lang, "Remove")).clicked() {
                                actions.remove_id = Some(entry.id.clone());
                            }
                        }
                        MarketStatus::UpdateAvailable { ref installed, ref latest } => {
                            let lbl = if is_downloading {
                                crate::i18n::tr(lang, "Updating…").to_string()
                            } else {
                                crate::i18n::tr(lang, "Update ({installed} → {latest})").replace("{installed}", installed).replace("{latest}", latest)
                            };
                            if ui
                                .add_enabled(
                                    downloading_id.is_none(),
                                    egui::Button::new(egui::RichText::new(lbl).size(12.0).strong().color(egui::Color32::WHITE)).fill(t.accent),
                                )
                                .clicked()
                            {
                                actions.install = Some(entry.clone());
                            }
                            if ui.button(crate::i18n::tr(lang, "Remove")).clicked() {
                                actions.remove_id = Some(entry.id.clone());
                            }
                        }
                        MarketStatus::NotInstalled => {
                            let lbl = if is_downloading { crate::i18n::tr(lang, "Downloading…") } else { crate::i18n::tr(lang, "Install") };
                            if ui
                                .add_enabled(
                                    downloading_id.is_none(),
                                    egui::Button::new(egui::RichText::new(lbl).size(12.0).strong().color(egui::Color32::WHITE)).fill(t.accent),
                                )
                                .clicked()
                            {
                                actions.install = Some(entry.clone());
                            }
                        }
                    }
                    if ui
                        .add_enabled(downloading_id.is_none() && entry.download_url.is_some(), egui::Button::new(crate::i18n::tr(lang, "Download (.pgsaddon)")))
                        .on_hover_text(crate::i18n::tr(lang, "Save the .pgsaddon package file to disk"))
                        .clicked()
                    {
                        actions.download = Some(entry.clone());
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(crate::i18n::tr(lang, "Close")).clicked() {
                        actions.close = true;
                    }
                });
            });
        });

    ctx.data_mut(|d| d.insert_temp(slide_id, slide_idx));
    if !open {
        actions.close = true;
    }
    actions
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

fn trigger_market_install(ctx: &egui::Context, entry: MarketAddonEntry, lang: &str) {
    let Some(dir) = addons_dir() else {
        super::with_state(ctx, |st| {
            st.addons_status = Some((crate::i18n::tr(lang, "Could not determine Addons directory").to_string(), false));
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

fn trigger_market_download(ctx: &egui::Context, entry: MarketAddonEntry, dest: PathBuf) {
    let mut guard = market_state().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if guard.downloading_id.is_some() {
        return;
    }
    guard.downloading_id = Some(entry.id.clone());
    let (tx, rx) = mpsc::channel();
    guard.rx_download = Some(rx);
    drop(guard);

    let ctx_bg = ctx.clone();
    let _ = std::thread::Builder::new().name("pgs-market-download".into()).spawn(move || {
        let res = addons_market::download_to_path(&entry, &dest).map_err(|e| e.to_string());
        let _ = tx.send(res);
        ctx_bg.request_repaint();
    });
}

fn poll_market_tasks(ctx: &egui::Context, status: &mut Option<(String, bool)>, lang: &str) {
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
                *status = Some((
                    crate::i18n::tr(lang, "Installed '{name}' v{version} from Market")
                        .replace("{name}", &installed.manifest.name)
                        .replace("{version}", &installed.manifest.version),
                    true,
                ));
            }
            Err(err) => {
                *status = Some((crate::i18n::tr(lang, "Market install failed: {err}").replace("{err}", &err), false));
            }
        }
        ctx.request_repaint();
    }
    if let Some(rx) = guard.rx_download.as_ref()
        && let Ok(res) = rx.try_recv()
    {
        guard.downloading_id = None;
        guard.rx_download = None;
        match res {
            Ok(path) => {
                *status = Some((
                    crate::i18n::tr(lang, "Downloaded .pgsaddon to {path}").replace("{path}", &path.display().to_string()),
                    true,
                ));
            }
            Err(err) => {
                *status = Some((crate::i18n::tr(lang, "Download failed: {err}").replace("{err}", &err), false));
            }
        }
        ctx.request_repaint();
    }
    let next_update = if guard.downloading_id.is_none() && !guard.update_queue.is_empty() {
        Some(guard.update_queue.remove(0))
    } else {
        None
    };
    drop(guard);
    if let Some(entry) = next_update {
        trigger_market_install(ctx, entry, lang);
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
    addon_profiles().into_iter().find(|p| p.id.eq_ignore_ascii_case(clean))
}

/// Return true if an add-on with the given ID is currently installed.
#[allow(dead_code)]
pub fn is_addon_installed(id: &str) -> bool {
    let clean = id.trim();
    installed_addons().iter().any(|a| a.manifest.id.eq_ignore_ascii_case(clean))
}

/// Resolve declarative 4-block extensions for a profile ID from installed add-ons first,
/// then fall back to built-in default add-ons (`bps_dda`).
pub fn addon_extensions_for_profile(profile_id: &str) -> Option<addons::AddonProfileExtensions> {
    let clean = profile_id.trim();
    for addon in installed_addons() {
        let matches_id = addon.manifest.id.eq_ignore_ascii_case(clean) || addon.profile.as_ref().is_some_and(|p| p.id.eq_ignore_ascii_case(clean));
        if matches_id {
            let ext = &addon.extensions;
            if ext.header_footer.is_some() || ext.page_numbering.is_some() || ext.paragraph_layout.is_some() || !ext.slots.is_empty() {
                return Some(ext.clone());
            }
        }
    }
    addons::builtin_addon_extensions(clean)
}

/// Look up a declared slot character budget from installed add-ons first, then built-ins.
pub fn slot_budget_for_profile(profile_id: &str, slot_name: &str) -> Option<usize> {
    let ext = addon_extensions_for_profile(profile_id)?;
    addons::slot_budget_in_extensions(&ext, slot_name)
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
    let lang = app.ui.language.clone();
    if let Some(path) = p.get("path").and_then(serde_json::Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
        let installed = install_addon_zip(Path::new(path))?;
        if let Some(ctx) = app.egui_ctx.clone() {
            super::with_state(&ctx, |st| {
                st.addons_status = Some((
                    crate::i18n::tr(&lang, "Installed add-on '{name}' v{version}")
                        .replace("{name}", &installed.manifest.name)
                        .replace("{version}", &installed.manifest.version),
                    true,
                ));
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
                    st.addons_status = Some((
                        crate::i18n::tr(&lang, "Installed add-on '{name}' v{version}")
                            .replace("{name}", &installed.manifest.name)
                            .replace("{version}", &installed.manifest.version),
                        true,
                    ));
                }
                Err(err) => {
                    st.addons_status = Some((crate::i18n::tr(&lang, "Install failed: {err}").replace("{err}", err), false));
                }
            });
            ctx.request_repaint();
        }
        result.map(|_| serde_json::Value::Null)
    });
    Ok(serde_json::json!({ "dialog": "pubgenAddon", "open": true }))
}

/// Remove an installed add-on by `id` (`pubgen.removeAddon`). Without an `id` (Quick Apply runs
/// entries with no parameters) it opens the Add-ons page, where the installed add-ons are listed
/// and picked one at a time — removing needs a target the caller names.
pub fn cmd_remove_addon(app: &mut DesignApp, p: &serde_json::Value) -> Result<serde_json::Value, String> {
    let lang = app.ui.language.clone();
    let Some(id) = p.get("id").and_then(serde_json::Value::as_str).map(str::trim).filter(|s| !s.is_empty()) else {
        return cmd_manage_addons(app);
    };
    remove_addon(id)?;
    if let Some(ctx) = app.egui_ctx.clone() {
        super::with_state(&ctx, |st| {
            st.addons_status = Some((crate::i18n::tr(&lang, "Removed add-on '{id}'").replace("{id}", id), true));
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
    let lang = app.ui.language.clone();
    let mut open = st.dialog_addons_open;
    let mut should_install = false;
    let mut remove_id: Option<String> = None;
    let mut should_reload = false;
    let mut close = false;

    egui::Window::new(crate::i18n::tr(&lang, "PubGen Add-ons (.pgsaddon)"))
        .id(egui::Id::unique("pubgen_addons_dialog"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size([460.0, 320.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::tr(&lang, "Install Add-on (.pgsaddon)…")).clicked() {
                    should_install = true;
                }
                if ui.button(crate::i18n::tr(&lang, "Refresh")).clicked() {
                    should_reload = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(crate::i18n::tr(&lang, "Close")).clicked() {
                        close = true;
                    }
                });
            });
            if let Some(dir) = addons_dir() {
                ui.label(egui::RichText::new(crate::i18n::tr(&lang, "Folder: {folder}").replace("{folder}", &dir.display().to_string())).size(10.0).color(t.text_dim));
            }
            if let Some((msg, ok)) = &st.addons_status {
                let col = if *ok { t.success } else { egui::Color32::from_rgb(220, 80, 80) };
                ui.label(egui::RichText::new(msg).size(10.5).color(col));
            }
            ui.separator();

            let list = installed_addons();
            if list.is_empty() {
                ui.label(egui::RichText::new(crate::i18n::tr(&lang, "No external add-ons installed yet.")).size(11.0).color(t.text_dim));
                ui.label(
                    egui::RichText::new(crate::i18n::tr(
                        &lang,
                        "Install a .pgsaddon package to add custom publication profiles, templates, glossaries, or AI proxy presets.",
                    ))
                    .size(10.0)
                    .color(t.text_dim),
                );
            } else {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for addon in &list {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(crate::i18n::tr(&lang, "{name} v{version}").replace("{name}", &addon.manifest.name).replace("{version}", &addon.manifest.version)).strong());
                                ui.label(egui::RichText::new(crate::i18n::tr(&lang, "({id})").replace("{id}", &addon.manifest.id)).size(10.0).color(t.text_dim));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button(crate::i18n::tr(&lang, "Remove")).clicked() {
                                        remove_id = Some(addon.manifest.id.clone());
                                    }
                                });
                            });
                            if !addon.manifest.description.is_empty() {
                                ui.label(egui::RichText::new(&addon.manifest.description).size(10.5));
                            }
                            let mut caps = Vec::new();
                            if addon.profile.is_some() && addon.manifest.templates_dir.is_some() {
                                caps.push("Publication");
                            }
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
                                ui.label(egui::RichText::new(crate::i18n::tr(&lang, "Provides: {caps}").replace("{caps}", &caps.join(" · "))).size(9.5).color(t.text_dim));
                            }
                        });
                    }
                });
            }
        });

    if should_reload {
        reload_addons();
        st.addons_status = Some((crate::i18n::tr(&lang, "Refreshed add-on list").to_string(), true));
    }
    if should_install {
        let _ = cmd_install_addon(app, &serde_json::Value::Null);
    }
    if let Some(id) = remove_id {
        match remove_addon(&id) {
            Ok(()) => st.addons_status = Some((crate::i18n::tr(&lang, "Removed add-on '{id}'").replace("{id}", &id), true)),
            Err(err) => st.addons_status = Some((crate::i18n::tr(&lang, "Remove failed: {err}").replace("{err}", &err), false)),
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
    if addon.profile.is_some() && addon.manifest.templates_dir.is_some() {
        caps.push("Publication");
    }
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

fn show_market_skeleton_cards(ui: &mut egui::Ui, t: &crate::theme::Tokens) {
    let avail_w = (ui.available_width() - 8.0).max(260.0);
    let gap = 12.0;
    let cols = ((avail_w + gap) / 287.0).floor().max(1.0) as usize;
    let card_w = ((avail_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(220.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for _ in 0..cols.min(3) {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(card_w, 160.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 6.0, t.panel);
            ui.painter().rect_stroke(rect, 6.0, egui::Stroke::new(1.0, t.field_border), egui::StrokeKind::Inside);
            ui.painter().rect_filled(
                egui::Rect::from_min_size(rect.min + egui::vec2(12.0, 12.0), egui::vec2(card_w - 24.0, 32.0)),
                4.0,
                t.panel_darker,
            );
            ui.painter().rect_filled(
                egui::Rect::from_min_size(rect.min + egui::vec2(12.0, 56.0), egui::vec2((card_w - 24.0) * 0.7, 14.0)),
                3.0,
                t.panel_darker,
            );
            ui.painter().rect_filled(
                egui::Rect::from_min_size(rect.min + egui::vec2(12.0, 80.0), egui::vec2(card_w - 24.0, 10.0)),
                3.0,
                t.panel_darker,
            );
        }
    });
}

fn show_market_updates_banner(ui: &mut egui::Ui, count: usize, can_update: bool, t: &crate::theme::Tokens, lang: &str) -> bool {
    let mut clicked = false;
    egui::Frame::NONE
        .fill(t.accent.linear_multiply(0.14))
        .stroke(egui::Stroke::new(1.0, t.accent.linear_multiply(0.45)))
        .corner_radius(egui::CornerRadius::same(t.radius.max(5)))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(crate::i18n::tr(lang, "{count} update(s) available").replace("{count}", &count.to_string())).size(12.0).strong().color(t.text_strong));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    clicked = ui
                        .add_enabled(
                            can_update,
                            egui::Button::new(egui::RichText::new(crate::i18n::tr(lang, "Update All")).size(11.5).strong().color(egui::Color32::WHITE)).fill(t.accent),
                        )
                        .clicked();
                });
            });
        });
    ui.add_space(6.0);
    clicked
}

/// Render the full-page **Add-ons & Market** view inside the Orchestrator workspace.
pub fn show_addons_page(app: &mut DesignApp, ui: &mut egui::Ui, ws: &mut super::workspace::OrchestratorWorkspaceState) {
    let lang = app.ui.language.clone();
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
    let mut download_entry: Option<MarketAddonEntry> = None;

    egui::Frame::NONE.fill(t.pasteboard).inner_margin(egui::Margin::symmetric(28, 22)).show(ui, |ui| {
        // Header bar
        ui.horizontal(|ui| {
            if ui.button(crate::i18n::tr(&lang, "← Home")).clicked() {
                ws.view = super::workspace::OrchestratorView::Home;
            }
            if !ws.cards.is_empty() && ui.button(crate::i18n::tr(&lang, "Open Studio")).clicked() {
                ws.view = super::workspace::OrchestratorView::Studio;
            }
            ui.add_space(10.0);
            ui.label(egui::RichText::new(crate::i18n::tr(&lang, "Add-ons & Market")).size(20.0).strong().color(t.text_strong));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(crate::i18n::tr(&lang, "Refresh")).clicked() {
                    should_reload = true;
                }
                if ui.button(crate::i18n::tr(&lang, "Install Add-on (.pgsaddon)…")).clicked() {
                    should_install = true;
                }
            });
        });

        ui.add_space(6.0);
        if let Some(dir) = addons_dir() {
            ui.label(egui::RichText::new(crate::i18n::tr(&lang, "Add-ons folder: {folder}").replace("{folder}", &dir.display().to_string())).size(10.5).color(t.text_dim));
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
            ui.selectable_value(
                &mut active_tab,
                AddonsPageTab::Installed,
                crate::i18n::tr(&lang, "Installed ({installed_count})").replace("{installed_count}", &installed_count.to_string()),
            );
            ui.selectable_value(
                &mut active_tab,
                AddonsPageTab::BuiltIn,
                crate::i18n::tr(&lang, "Built-in ({builtin_count})").replace("{builtin_count}", &builtin_count.to_string()),
            );
            ui.selectable_value(&mut active_tab, AddonsPageTab::Market, crate::i18n::tr(&lang, "Market"));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_sized([220.0, 24.0], egui::TextEdit::singleline(&mut query).hint_text(crate::i18n::tr(&lang, "Search add-ons…")));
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
                        ui.label(egui::RichText::new(crate::i18n::tr(&lang, "No external add-ons installed.")).size(13.0).strong().color(t.text_strong));
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(crate::i18n::tr(
                                &lang,
                                "Install a .pgsaddon package to add custom publication profiles, cover templates, themes, maps, glossaries, or AI proxy presets without rebuilding PubGen Studio.",
                            ))
                            .size(11.0)
                            .color(t.text_dim),
                        );
                        ui.add_space(8.0);
                        if ui.button(crate::i18n::tr(&lang, "Install Add-on (.pgsaddon)…")).clicked() {
                            should_install = true;
                        }
                    });
                } else {
                    for addon in &list {
                        ui.group(|ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(crate::i18n::tr(&lang, "{name} v{version}").replace("{name}", &addon.manifest.name).replace("{version}", &addon.manifest.version)).size(13.0).strong());
                                ui.label(egui::RichText::new(crate::i18n::tr(&lang, "({id})").replace("{id}", &addon.manifest.id)).size(10.5).color(t.text_dim));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button(crate::i18n::tr(&lang, "Remove")).clicked() {
                                        remove_id = Some(addon.manifest.id.clone());
                                    }
                                });
                            });
                            if !addon.manifest.description.is_empty() {
                                ui.label(egui::RichText::new(&addon.manifest.description).size(11.0));
                            }
                            if !addon.manifest.note.trim().is_empty() {
                                ui.label(egui::RichText::new(crate::i18n::tr(&lang, "Note: {note}").replace("{note}", addon.manifest.note.trim())).size(9.5).color(t.text_dim));
                            }
                            let caps = addons_capability_labels(addon);
                            if !caps.is_empty() {
                                ui.label(egui::RichText::new(crate::i18n::tr(&lang, "Provides: {caps}").replace("{caps}", &caps.join(" · "))).size(10.0).color(t.text_dim));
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
                            ui.label(egui::RichText::new(crate::i18n::tr(&lang, "({id})").replace("{id}", id)).size(10.5).color(t.text_dim));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new(crate::i18n::tr(&lang, "Built-in")).size(10.0).color(t.success));
                            });
                        });
                        ui.label(egui::RichText::new(crate::i18n::tr(&lang, desc)).size(11.0));
                        ui.label(egui::RichText::new(crate::i18n::tr(&lang, "Provides: {caps}").replace("{caps}", &caps.join(" · "))).size(10.0).color(t.text_dim));
                    });
                    ui.add_space(6.0);
                }
            }
            AddonsPageTab::Market => {
                let mut tab_actions = MarketTabActions {
                    status: &mut status,
                    should_install: &mut should_install,
                    remove_id: &mut remove_id,
                    download_entry: &mut download_entry,
                };
                show_addons_market_tab(&ctx, ui, &q, &t, &mut tab_actions, &lang);
            }
        });
    });

    if should_reload {
        reload_addons();
        status = Some((crate::i18n::tr(&lang, "Refreshed add-on list").to_string(), true));
    }
    if should_install {
        let _ = cmd_install_addon(app, &serde_json::Value::Null);
    }
    if let Some(entry) = download_entry {
        let ctx_save = ctx.clone();
        let entry_save = entry.clone();
        let _ = app.ask_save("pubgenAddon", crate::app::file_dialogs::Bound::App, move |_app, path| {
            trigger_market_download(&ctx_save, entry_save, PathBuf::from(path));
            Ok(serde_json::Value::Null)
        });
    }
    if let Some(id) = remove_id {
        match remove_addon(&id) {
            Ok(()) => status = Some((crate::i18n::tr(&lang, "Removed add-on '{id}'").replace("{id}", &id), true)),
            Err(err) => status = Some((crate::i18n::tr(&lang, "Remove failed: {err}").replace("{err}", &err), false)),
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

struct MarketTabActions<'a> {
    status: &'a mut Option<(String, bool)>,
    should_install: &'a mut bool,
    remove_id: &'a mut Option<String>,
    download_entry: &'a mut Option<MarketAddonEntry>,
}

fn collect_market_categories(
    reg_opt: Option<&MarketRegistry>,
    installed: &[InstalledAddon],
    cur_pgs: &str,
) -> (std::collections::BTreeMap<String, usize>, Vec<(String, usize)>, Vec<MarketAddonEntry>) {
    let mut cat_counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut pending_updates: Vec<MarketAddonEntry> = Vec::new();
    if let Some(reg) = reg_opt {
        for e in &reg.addons {
            for p in &e.provides {
                let trimmed = p.trim();
                if !trimmed.is_empty() {
                    *cat_counts.entry(trimmed.to_string()).or_insert(0) += 1;
                }
            }
            if matches!(addons_market::compare_status(e, installed, cur_pgs), MarketStatus::UpdateAvailable { .. }) && !e.is_paid() {
                pending_updates.push(e.clone());
            }
        }
    }
    let mut dropdown_categories: Vec<(String, usize)> = Vec::new();
    for cat in ["Publication", "Maps", "Covers", "Templates", "Themes", "Glossary", "AI Presets", "Profiles"] {
        let count = cat_counts.iter().find(|(k, _)| k.eq_ignore_ascii_case(cat)).map_or(0, |(_, c)| *c);
        dropdown_categories.push((cat.to_string(), count));
    }
    for (cat, count) in &cat_counts {
        if !dropdown_categories.iter().any(|(c, _)| c.eq_ignore_ascii_case(cat)) {
            dropdown_categories.push((cat.clone(), *count));
        }
    }
    (cat_counts, dropdown_categories, pending_updates)
}

fn show_addons_market_tab(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    q: &str,
    t: &crate::theme::Tokens,
    tab_actions: &mut MarketTabActions<'_>,
    lang: &str,
) {
                poll_market_tasks(ctx, tab_actions.status, lang);
                poll_market_images(ctx);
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
                    trigger_market_fetch(ctx);
                }
                let filter_id = egui::Id::unique("pubgen_market_access_filter");
                let cat_filter_id = egui::Id::unique("pubgen_market_category_filter");
                let status_filter_id = egui::Id::unique("pubgen_market_status_filter");
                let sort_id = egui::Id::unique("pubgen_market_sort_mode");
                let preview_id = egui::Id::unique("pubgen_market_preview_entry_id");

                let mut access_filter = ctx.data(|d| d.get_temp::<u8>(filter_id)).unwrap_or(0);
                let mut category_filter = ctx.data(|d| d.get_temp::<String>(cat_filter_id)).unwrap_or_default();
                let mut status_filter = ctx.data(|d| d.get_temp::<u8>(status_filter_id)).unwrap_or(0);
                let mut sort_mode = ctx.data(|d| d.get_temp::<u8>(sort_id)).unwrap_or(0);
                let mut preview_entry_id = ctx.data(|d| d.get_temp::<Option<String>>(preview_id)).unwrap_or(None);

                let mut refresh_market = false;
                let mut install_entry: Option<MarketAddonEntry> = None;
                let mut queue_updates: Vec<MarketAddonEntry> = Vec::new();
                let mut close_preview = false;

                let (loading, downloading_id, reg_opt, err_opt) = {
                    let guard = market_state().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    (guard.loading, guard.downloading_id.clone(), guard.registry.clone(), guard.error.clone())
                };

                let installed = installed_addons();
                let cur_pgs = env!("CARGO_PKG_VERSION");

                // Count categories & pending updates (keep chips in sync with the Category dropdown).
                let (cat_counts, dropdown_categories, pending_updates) = collect_market_categories(reg_opt.as_ref(), &installed, cur_pgs);

                // Updates Available Banner
                if !pending_updates.is_empty() && show_market_updates_banner(ui, pending_updates.len(), downloading_id.is_none(), t, lang) {
                    queue_updates = pending_updates.clone();
                }

                // Category chips with counts
                if !cat_counts.is_empty() {
                    let total_addons = reg_opt.as_ref().map(|r| r.addons.len()).unwrap_or(0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                        if ui.selectable_label(category_filter.is_empty(), crate::i18n::tr(lang, "All ({total_addons})").replace("{total_addons}", &total_addons.to_string())).clicked() {
                            category_filter.clear();
                        }
                        for (cat, count) in &cat_counts {
                            let is_sel = category_filter.eq_ignore_ascii_case(cat);
                            if ui.selectable_label(is_sel, crate::i18n::tr(lang, "{cat} ({count})").replace("{cat}", cat).replace("{count}", &count.to_string())).clicked() {
                                category_filter = cat.clone();
                            }
                        }
                    });
                    ui.add_space(6.0);
                }

                // Filter bar (Access + Category + Status + Sort + Actions)
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                    ui.label(egui::RichText::new(crate::i18n::tr(lang, "Access:")).size(11.5).color(t.text_dim));
                    ui.selectable_value(&mut access_filter, 0, egui::RichText::new(crate::i18n::tr(lang, "All")).size(11.5));
                    ui.selectable_value(&mut access_filter, 1, egui::RichText::new(crate::i18n::tr(lang, "Free")).size(11.5));
                    ui.selectable_value(&mut access_filter, 2, egui::RichText::new(crate::i18n::tr(lang, "Paid")).size(11.5));

                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(crate::i18n::tr(lang, "Category:")).size(11.5).color(t.text_dim));
                    let cat_label = if category_filter.is_empty() { crate::i18n::tr(lang, "All Categories").to_string() } else { category_filter.clone() };
                    crate::widgets::ComboBox::from_id_salt("pubgen_market_category_combo")
                        .selected_text(cat_label)
                        .width(135.0)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(category_filter.is_empty(), crate::i18n::tr(lang, "All Categories")).clicked() {
                                category_filter.clear();
                            }
                            for (cat, count) in &dropdown_categories {
                                let is_sel = category_filter.eq_ignore_ascii_case(cat);
                                let lbl = if *count > 0 {
                                    crate::i18n::tr(lang, "{cat} ({count})").replace("{cat}", cat).replace("{count}", &count.to_string())
                                } else {
                                    cat.clone()
                                };
                                if ui.selectable_label(is_sel, lbl).clicked() {
                                    category_filter = cat.clone();
                                }
                            }
                        });

                    let status_label = match status_filter {
                        1 => crate::i18n::tr(lang, "Installed"),
                        2 => crate::i18n::tr(lang, "Not Installed"),
                        3 => crate::i18n::tr(lang, "Updates"),
                        _ => crate::i18n::tr(lang, "All Status"),
                    };
                    crate::widgets::ComboBox::from_id_salt("pubgen_market_status_combo")
                        .selected_text(status_label)
                        .width(105.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut status_filter, 0, crate::i18n::tr(lang, "All Status"));
                            ui.selectable_value(&mut status_filter, 1, crate::i18n::tr(lang, "Installed"));
                            ui.selectable_value(&mut status_filter, 2, crate::i18n::tr(lang, "Not Installed"));
                            ui.selectable_value(&mut status_filter, 3, crate::i18n::tr(lang, "Updates"));
                        });

                    let sort_label = match sort_mode {
                        1 => crate::i18n::tr(lang, "Name"),
                        2 => crate::i18n::tr(lang, "Updated"),
                        3 => crate::i18n::tr(lang, "Size"),
                        _ => crate::i18n::tr(lang, "Featured"),
                    };
                    crate::widgets::ComboBox::from_id_salt("pubgen_market_sort_combo")
                        .selected_text(crate::i18n::tr(lang, "Sort: {sort_label}").replace("{sort_label}", sort_label))
                        .width(115.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut sort_mode, 0, crate::i18n::tr(lang, "Featured"));
                            ui.selectable_value(&mut sort_mode, 1, crate::i18n::tr(lang, "Name"));
                            ui.selectable_value(&mut sort_mode, 2, crate::i18n::tr(lang, "Updated"));
                            ui.selectable_value(&mut sort_mode, 3, crate::i18n::tr(lang, "Size"));
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(egui::RichText::new(crate::i18n::tr(lang, "Local .pgsaddon…")).size(11.5)).clicked() {
                            *tab_actions.should_install = true;
                        }
                        if ui
                            .add_enabled(!loading, egui::Button::new(egui::RichText::new(if loading { crate::i18n::tr(lang, "Refreshing…") } else { crate::i18n::tr(lang, "Refresh") }).size(11.5)))
                            .clicked()
                        {
                            refresh_market = true;
                        }
                    });
                });

                ui.add_space(6.0);
                if let Some(ref err) = err_opt {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(crate::i18n::tr(lang, "Could not refresh registry (showing cached list): {err}").replace("{err}", err))
                                .size(11.5)
                                .color(egui::Color32::from_rgb(220, 140, 60)),
                        );
                        if !loading && ui.small_button(crate::i18n::tr(lang, "Retry")).clicked() {
                            refresh_market = true;
                        }
                    });
                    ui.add_space(4.0);
                }

                if let Some(ref reg) = reg_opt {
                    if !reg.updated_at.is_empty() {
                        ui.label(egui::RichText::new(crate::i18n::tr(lang, "{count} add-on(s) · Updated {date}").replace("{count}", &reg.addons.len().to_string()).replace("{date}", &reg.updated_at)).size(11.0).color(t.text_dim))
                            .on_hover_text(market_registry_url());
                    }
                    ui.add_space(8.0);
                    let mut items: Vec<&MarketAddonEntry> = reg
                        .addons
                        .iter()
                        .filter(|e| match access_filter {
                            1 => !e.is_paid(),
                            2 => e.is_paid(),
                            _ => true,
                        })
                        .filter(|e| match status_filter {
                            1 => matches!(addons_market::compare_status(e, &installed, cur_pgs), MarketStatus::UpToDate | MarketStatus::UpdateAvailable { .. }),
                            2 => matches!(addons_market::compare_status(e, &installed, cur_pgs), MarketStatus::NotInstalled),
                            3 => matches!(addons_market::compare_status(e, &installed, cur_pgs), MarketStatus::UpdateAvailable { .. }),
                            _ => true,
                        })
                        .filter(|e| category_filter.is_empty() || e.provides.iter().any(|p| p.eq_ignore_ascii_case(&category_filter)))
                        .filter(|e| {
                            q.is_empty()
                                || e.id.to_ascii_lowercase().contains(q)
                                || e.name.to_ascii_lowercase().contains(q)
                                || e.description.to_ascii_lowercase().contains(q)
                                || e.note.to_ascii_lowercase().contains(q)
                        })
                        .collect();

                    match sort_mode {
                        1 => items.sort_by_key(|a| a.name.to_ascii_lowercase()),
                        2 => items.sort_by(|a, b| b.updated_at.as_deref().unwrap_or("").cmp(a.updated_at.as_deref().unwrap_or(""))),
                        3 => items.sort_by(|a, b| a.size_bytes.unwrap_or(u64::MAX).cmp(&b.size_bytes.unwrap_or(u64::MAX))),
                        _ => items.sort_by(|a, b| b.featured.cmp(&a.featured).then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))),
                    }

                    if items.is_empty() {
                        ui.label(egui::RichText::new(crate::i18n::tr(lang, "No matching add-ons found in the registry.")).size(12.5).color(t.text_dim));
                    } else {
                        let avail_w = (ui.available_width() - 8.0).max(260.0);
                        let gap = 12.0;
                        let min_card_w = 275.0;
                        let cols = ((avail_w + gap) / (min_card_w + gap)).floor().max(1.0) as usize;
                        let card_w = ((avail_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(220.0);

                        for chunk in items.chunks(cols) {
                            let row_has_thumb = chunk.iter().any(|e| e.thumbnail_url.is_some());
                            let card_min_h = if row_has_thumb { 235.0 } else { 188.0 };
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for &entry in chunk {
                                    let is_downloading = downloading_id.as_deref() == Some(entry.id.as_str());
                                    let st_kind = addons_market::compare_status(entry, &installed, cur_pgs);
                                    ui.allocate_ui_with_layout(egui::vec2(card_w, card_min_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                                        egui::Frame::NONE
                                            .fill(t.panel)
                                            .stroke(egui::Stroke::new(1.0, t.field_border))
                                            .corner_radius(egui::CornerRadius::same(t.radius.max(6)))
                                            .inner_margin(egui::Margin::same(12))
                                            .show(ui, |ui| {
                                                let inner_w = (card_w - 24.0).max(180.0);
                                                ui.set_width(inner_w);
                                                ui.set_min_height((card_min_h - 24.0).max(140.0));

                                                if draw_addon_card_banner(ctx, ui, entry, inner_w, t, lang).clicked() {
                                                    preview_entry_id = Some(entry.id.clone());
                                                }
                                                ui.add_space(6.0);

                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label(egui::RichText::new(&entry.name).size(13.5).strong().color(t.text_strong));
                                                    if entry.featured {
                                                        ui.label(egui::RichText::new("★").size(12.0).color(t.accent));
                                                    }
                                                });
                                                let mut sub = format!("v{}", entry.version);
                                                if let Some(sz) = entry.size_bytes {
                                                    sub.push_str(&format!(" · {}", format_bytes(sz)));
                                                }
                                                if !entry.author.is_empty() {
                                                    sub.push_str(&format!(" · {}", entry.author));
                                                }
                                                ui.label(egui::RichText::new(sub).size(10.8).color(t.text_dim));

                                                if !entry.description.is_empty() {
                                                    ui.add_space(4.0);
                                                    ui.add(egui::Label::new(egui::RichText::new(&entry.description).size(11.5).color(t.text)).wrap());
                                                }

                                                ui.add_space(4.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing = egui::vec2(5.0, 3.0);
                                                    let (acc_text, acc_color) = if entry.is_paid() {
                                                        (entry.price_label.as_deref().unwrap_or(crate::i18n::tr(lang, "Paid")), t.accent)
                                                    } else {
                                                        (crate::i18n::tr(lang, "Free"), t.success)
                                                    };
                                                    egui::Frame::NONE
                                                        .fill(acc_color.linear_multiply(0.16))
                                                        .corner_radius(egui::CornerRadius::same(8))
                                                        .inner_margin(egui::Margin::symmetric(6, 1))
                                                        .show(ui, |ui| {
                                                            ui.label(egui::RichText::new(acc_text).size(10.2).strong().color(acc_color));
                                                        });
                                                    for cat in &entry.provides {
                                                        egui::Frame::NONE
                                                            .fill(t.accent.linear_multiply(0.13))
                                                            .corner_radius(egui::CornerRadius::same(8))
                                                            .inner_margin(egui::Margin::symmetric(6, 1))
                                                            .show(ui, |ui| {
                                                                ui.label(egui::RichText::new(cat).size(10.2).color(t.accent));
                                                            });
                                                    }
                                                });

                                                // Push footer to the bottom of the card for uniform row alignment.
                                                let rem = (card_min_h - 24.0 - ui.min_rect().height() - 36.0).max(4.0);
                                                ui.add_space(rem);
                                                ui.separator();
                                                ui.add_space(4.0);

                                                ui.horizontal(|ui| {
                                                    let preview_w = 54.0;
                                                    let dl_w = if !entry.is_paid() && entry.download_url.is_some() { 30.0 } else { 0.0 };
                                                    let gap_w = if dl_w > 0.0 { 10.0 } else { 5.0 };
                                                    let main_w = (ui.available_width() - preview_w - dl_w - gap_w).max(60.0);
                                                    if entry.is_paid() {
                                                        let lbl = entry.price_label.as_deref().unwrap_or(crate::i18n::tr(lang, "Buy"));
                                                        if let Some(ref url) = entry.buy_url
                                                            && ui
                                                                .add_sized(
                                                                    [main_w, 26.0],
                                                                    egui::Button::new(egui::RichText::new(lbl).size(11.5).strong().color(egui::Color32::WHITE))
                                                                        .fill(t.accent),
                                                                )
                                                                .clicked()
                                                        {
                                                            ctx.open_url(egui::OpenUrl::new_tab(url.clone()));
                                                        } else if entry.buy_url.is_none() {
                                                            ui.label(egui::RichText::new(lbl).size(11.0).color(t.text_dim));
                                                        }
                                                    } else {
                                                        match st_kind {
                                                            MarketStatus::Incompatible { ref min_pgs } => {
                                                                ui.label(
                                                                    egui::RichText::new(crate::i18n::tr(lang, "PGS ≥ {min_pgs}").replace("{min_pgs}", min_pgs))
                                                                        .size(11.0)
                                                                        .color(t.text_dim),
                                                                );
                                                            }
                                                            MarketStatus::UpToDate => {
                                                                ui.allocate_ui(egui::vec2(main_w, 26.0), |ui| {
                                                                    ui.label(egui::RichText::new(crate::i18n::tr(lang, "✓ Installed")).size(11.5).strong().color(t.success));
                                                                });
                                                            }
                                                            MarketStatus::UpdateAvailable { ref latest, .. } => {
                                                                let lbl = if is_downloading {
                                                                    crate::i18n::tr(lang, "Updating…").to_string()
                                                                } else {
                                                                    crate::i18n::tr(lang, "Update {latest}").replace("{latest}", latest)
                                                                };
                                                                if ui
                                                                    .add_enabled(
                                                                        downloading_id.is_none(),
                                                                        egui::Button::new(egui::RichText::new(lbl).size(11.5).strong().color(egui::Color32::WHITE))
                                                                            .fill(t.accent)
                                                                            .min_size(egui::vec2(main_w, 26.0)),
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    install_entry = Some(entry.clone());
                                                                }
                                                            }
                                                            MarketStatus::NotInstalled => {
                                                                let lbl = if is_downloading { crate::i18n::tr(lang, "Downloading…") } else { crate::i18n::tr(lang, "Install") };
                                                                if ui
                                                                    .add_enabled(
                                                                        downloading_id.is_none(),
                                                                        egui::Button::new(egui::RichText::new(lbl).size(11.5).strong().color(egui::Color32::WHITE))
                                                                            .fill(t.accent)
                                                                            .min_size(egui::vec2(main_w, 26.0)),
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    install_entry = Some(entry.clone());
                                                                }
                                                            }
                                                        }
                                                    }
                                                    if !entry.is_paid() && entry.download_url.is_some()
                                                        && ui
                                                            .add_enabled(
                                                                downloading_id.is_none(),
                                                                egui::Button::new(egui::RichText::new(crate::i18n::tr(lang, "⬇")).size(12.0)).min_size(egui::vec2(30.0, 26.0)),
                                                            )
                                                            .on_hover_text(crate::i18n::tr(lang, "Download .pgsaddon file"))
                                                            .clicked()
                                                    {
                                                        *tab_actions.download_entry = Some(entry.clone());
                                                    }
                                                    if ui.add_sized([preview_w, 26.0], egui::Button::new(egui::RichText::new(crate::i18n::tr(lang, "Preview")).size(11.0))).clicked() {
                                                        preview_entry_id = Some(entry.id.clone());
                                                    }
                                                });
                                            });
                                    });
                                }
                            });
                            ui.add_space(gap);
                        }
                    }

                    // Compact Preview & Details Popup Window
                    if let Some(ref pid) = preview_entry_id
                        && let Some(entry) = reg.addons.iter().find(|e| &e.id == pid)
                    {
                        let actions = show_market_preview_popup(
                            ctx,
                            entry,
                            &installed,
                            downloading_id.as_deref(),
                            cur_pgs,
                            t,
                            lang,
                        );
                        if actions.close {
                            close_preview = true;
                        }
                        if let Some(e) = actions.install {
                            install_entry = Some(e);
                        }
                        if let Some(id) = actions.remove_id {
                            *tab_actions.remove_id = Some(id);
                        }
                        if let Some(dl) = actions.download {
                            *tab_actions.download_entry = Some(dl);
                        }
                    }
                } else if loading {
                    show_market_skeleton_cards(ui, t);
                } else {
                    ui.label(
                        egui::RichText::new(crate::i18n::tr(lang, "No catalog loaded yet. Click Refresh or install a local .pgsaddon file."))
                            .size(12.5)
                            .color(t.text_dim),
                    );
                }

                if close_preview {
                    preview_entry_id = None;
                }
                ctx.data_mut(|d| {
                    d.insert_temp(filter_id, access_filter);
                    d.insert_temp(cat_filter_id, category_filter);
                    d.insert_temp(status_filter_id, status_filter);
                    d.insert_temp(sort_id, sort_mode);
                    d.insert_temp(preview_id, preview_entry_id);
                });

                if refresh_market {
                    trigger_market_fetch(ctx);
                }
                if !queue_updates.is_empty() {
                    queue_market_updates(ctx, queue_updates, lang);
                } else if let Some(entry) = install_entry {
                    trigger_market_install(ctx, entry, lang);
                }
}
