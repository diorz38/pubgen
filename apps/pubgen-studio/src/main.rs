//! PubGen Studio: Dual-Mode Publication Orchestrator & Layout Studio.
//!
//! Usage: `pubgen-studio [project.pubgen | document.designcraft]`
//!
//! - Opening a `*.pubgen` file boots into **Orchestrator Mode**.
//! - Opening a `*.designcraft` file boots into **DesignCraft Mode**.
//! - Launching without arguments defaults to **Orchestrator Mode**.
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod app;
#[allow(dead_code)] // Pure-domain helpers exercised by unit tests and reserved for future orchestrator wiring.
mod domain;
mod file_assoc;
mod mode;
mod project;
mod settings;
mod window_frame;
mod workspaces;

use app::PubgenStudioApp;
use designcraft_engine::Session;
use designcraft_ui_egui::{DesignApp, Services};
use mode::StudioMode;
use project::PubgenContainer;
use std::ffi::OsStr;
use std::path::PathBuf;

fn services() -> Services {
    Services {
        read: Some(Box::new(|p: &str| std::fs::read(p).map_err(|e| e.to_string()))),
        write: Some(Box::new(|p: &str, b: &[u8]| designcraft_engine::atomic::write_atomic(std::path::Path::new(p), b).map_err(|e| e.to_string()))),
        clipboard_text: Some(Box::new(|| arboard::Clipboard::new().and_then(|mut c| c.get_text()).ok())),
        ..Default::default()
    }
}

fn app_icon() -> Option<egui::IconData> {
    #[cfg(target_os = "macos")]
    let png: &[u8] = include_bytes!("../../../assets/app-icon/designcraft-macos-512.png");
    #[cfg(not(target_os = "macos"))]
    let png: &[u8] = include_bytes!("../../../assets/app-icon/pgs_icon_256.png");
    eframe::icon_data::from_png_bytes(png).ok()
}

fn init_dev_logger() {
    struct StderrLogger;
    impl log::Log for StderrLogger {
        fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
            let t = metadata.target();
            t.starts_with("pgs") || t.starts_with("designcraft") || t.starts_with("pubgen")
        }
        fn log(&self, record: &log::Record<'_>) {
            if self.enabled(record.metadata()) {
                eprintln!("[{} {}] {}", record.level(), record.target(), record.args());
            }
        }
        fn flush(&self) {}
    }
    static LOGGER: StderrLogger = StderrLogger;
    let level = if cfg!(debug_assertions) || std::env::var_os("PGS_LOG").is_some() || std::env::var_os("RUST_LOG").is_some() {
        log::LevelFilter::Info
    } else {
        log::LevelFilter::Warn
    };
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(level);
    }
}

fn main() -> eframe::Result<()> {
    #[cfg(all(windows, not(feature = "store")))]
    if let Some(result) = craft_update::self_update::finish(&designcraft_ui_egui::UPDATE_APP, &std::env::args_os().skip(1).collect::<Vec<_>>()) {
        std::process::exit(i32::from(result.is_err()));
    }
    init_dev_logger();
    // Automatically associate .pubgen files with PGS in Windows Registry (per-user);
    // MSIX Store builds declare file associations in AppxManifest.xml instead.
    #[cfg(not(feature = "store"))]
    file_assoc::register_pubgen_file_association();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let initial_file = args.first().map(PathBuf::from);

    let (initial_mode, project_path, container) = match &initial_file {
        Some(path) if path.extension() == Some(OsStr::new("pubgen")) => {
            let container = PubgenContainer::open(path).ok();
            (StudioMode::Orchestrator, Some(path.clone()), container)
        }
        Some(path) if path.extension() == Some(OsStr::new("designcraft")) => (StudioMode::DesignCraft, Some(path.clone()), None),
        Some(path) => (StudioMode::Orchestrator, Some(path.clone()), None),
        None => (StudioMode::Orchestrator, None, None),
    };

    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PubGen Studio")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([900.0, 560.0])
            .with_decorations(!cfg!(target_os = "windows"))
            .with_drag_and_drop(true)
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false),
        system_font_fallback: false,
        ..Default::default()
    };
    if let Some(icon) = app_icon() {
        options.viewport = options.viewport.with_icon(icon);
    }

    let file_to_open = initial_file.clone();
    let has_cached_layout = container.as_ref().and_then(|c| c.cached_layout.as_ref()).is_some();

    eframe::run_native(
        "PubGen Studio",
        options,
        Box::new(move |cc| {
            let session = Session::new();
            let mut app = DesignApp::new(session, services());
            app.integrated_titlebar = cfg!(target_os = "macos");
            app.custom_titlebar = cfg!(target_os = "windows");
            app.install_framework(&cc.egui_ctx);
            #[cfg(feature = "store")]
            app.set_updates_managed(Some("Microsoft Store"));
            #[cfg(not(feature = "store"))]
            app.set_startup_update_check(true);
            app.services.window_frame = window_frame::service(cc, app.custom_titlebar);

            // Seed the engine's provider prefs from Studio's own settings.json so the
            // AI setup dialog opens with the endpoint configured on a previous run.
            let provider_settings = settings::ProviderSettings::load();
            let _ = app.run(
                "prefs.set",
                serde_json::json!({
                    "translationProvider": provider_settings.provider,
                    "translationGroqApiKey": provider_settings.groq_key,
                    "translationGroqModel": provider_settings.groq_model,
                    "translationCustomBaseUrl": provider_settings.custom_base_url,
                    "translationCustomApiKey": provider_settings.custom_key,
                    "translationCustomModel": provider_settings.custom_model,
                    "translationLocalBaseUrl": provider_settings.local_base_url,
                    "translationLocalModel": provider_settings.local_model,
                }),
            );

            // Sync initial mode with pubgen_bar switcher
            let is_orch = initial_mode == StudioMode::Orchestrator;
            designcraft_ui_egui::menus::pubgen_bar::set_orchestrator_mode(&cc.egui_ctx, is_orch);

            // If a .designcraft file was passed, open it immediately into the engine session
            if let Some(path) = &file_to_open {
                if path.extension() == Some(OsStr::new("designcraft")) {
                    let _ = app.open_file(
                        "file.open",
                        serde_json::json!({
                            "path": path.to_string_lossy().to_string()
                        }),
                    );
                } else if path.extension() == Some(OsStr::new("pubgen")) && has_cached_layout {
                    let sidecar = path.with_extension("designcraft");
                    if sidecar.is_file() {
                        let _ = app.open_file(
                            "file.open",
                            serde_json::json!({
                                "path": sidecar.to_string_lossy().to_string()
                            }),
                        );
                    }
                }
            }

            Ok(Box::new(PubgenStudioApp::new(app, initial_mode, project_path, container, provider_settings)))
        }),
    )
}
