//! Pubgen panel: automated CSV document publishing and table insertion.
//!
//! Provides two card tools matching the InDesign-style Properties layout:
//! 1. "Page from CSV": Ingests CSV (columns `type`, `number`, `title`) and synthesizes
//!    multi-page layouts using geometric templates.
//! 2. "Table from CSV": Ingests tabular CSV matrix data and constructs native styled tables.
#![cfg_attr(test, allow(clippy::field_reassign_with_default, clippy::cognitive_complexity))]

use egui::{Color32, Response, RichText, Sense, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};

use crate::DesignApp;
use crate::theme::Tokens;
use crate::widgets::{divider, full_width, outline_button, rule, section, selection_band};

pub mod excel;

#[path = "locale.rs"]
pub mod locale;
pub use locale::Locale;

pub mod profiles;
pub use profiles::*;

pub mod dialogs;
pub use dialogs::{pubgen_dialogs, show_all_dialogs};
pub use page_utils::{execute_add_blank_page, execute_set_page_margins};

pub mod addons;
pub mod ai;
pub mod ai_cover;
pub mod ai_cover_job;
pub mod audit;
pub mod charts;
pub mod translate_stage;
pub mod workbook;
pub mod workspace;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod compile;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use compile::{
    compile_card_ui, compile_project, export_xlsx, import_xlsx, new_project, open_project, poll_compile_job, rebuild_project_tocs, save_package_as,
    save_project, save_project_as,
};
mod cover_art;
mod covers;
mod csv;
mod divider_art;
mod header_footer;
mod helpers;
mod page_utils;
mod pages;
mod state;
mod tables;
mod testutil;
pub(crate) use pubgen_core::themes;
mod thumbnails;
mod toc;
mod vocab;
mod widgets;

pub use charts::*;
pub(crate) use covers::*;
pub(crate) use csv::*;
pub(crate) use excel::*;
pub(crate) use header_footer::*;
pub(crate) use helpers::*;
pub(crate) use page_utils::*;
pub(crate) use pages::*;
pub use state::PubgenState;
pub(crate) use tables::*;
pub(crate) use themes::{TABLE_COLOR_THEMES, TableColorTheme, ensure_swatch, parse_table_color_theme};
pub(crate) use thumbnails::*;
pub(crate) use toc::*;
pub(crate) use widgets::*;

use cover_art::CoverArtVals;
use divider_art::DividerArtVals;

pub(crate) const PANEL_ID: &str = "pubgen_panel_state";

/// Switches the studio mode from the View menu, a shortcut or automation (W5.2: the mode switch is
/// keyboard-only as well as clickable). Leaving the DesignCraft canvas for the Orchestrator also
/// brings its panel forward, as the mode pill does.
pub(crate) fn set_studio_mode_cmd(app: &mut DesignApp, p: &Value) -> Result<Value, String> {
    let name = p.get("mode").and_then(Value::as_str).unwrap_or("designcraft");
    let Some(mode) = crate::menus::pubgen_bar::StudioMode::parse(name) else {
        return Err(format!("unknown studio mode `{name}` (designcraft, orchestrator or workbook)"));
    };
    if let Some(ctx) = app.egui_ctx.clone() {
        crate::menus::pubgen_bar::set_studio_mode(&ctx, mode);
        ctx.request_repaint();
    }
    if mode == crate::menus::pubgen_bar::StudioMode::Orchestrator {
        app.run("window.panel.activate", json!({"panel": "pubgen"}))?;
    }
    Ok(json!({"mode": mode.as_str()}))
}

/// Open the Vector Chart Options dialog window.
pub fn open_chart_dialog(app: &mut DesignApp, edit: bool) -> Result<(), String> {
    if let Some(ctx) = app.egui_ctx.clone() {
        let dlg = Box::new(charts::dialog::ChartDialog::new(app, edit));
        with_state(&ctx, |st| {
            st.chart_dialog = Some(dlg);
        });
        ctx.request_repaint();
    }
    Ok(())
}

/// Compiling a publication reads and writes files: the web build only explains why it can't.
#[cfg(target_arch = "wasm32")]
pub(crate) fn compile_project(_app: &mut DesignApp, _p: &Value) -> Result<Value, String> {
    Err("compiling a publication needs the desktop app".to_string())
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn rebuild_project_tocs(_app: &mut DesignApp, _p: &Value) -> Result<Value, String> {
    Err("rebuilding project TOC needs the desktop app".to_string())
}

/// Saving a publication project writes a manifest file: the web build only explains why it can't.
#[cfg(target_arch = "wasm32")]
pub(crate) fn save_project(_app: &mut DesignApp, _p: &Value) -> Result<Value, String> {
    Err("saving a publication project needs the desktop app".to_string())
}

/// As above, for Save As.
#[cfg(target_arch = "wasm32")]
pub(crate) fn save_project_as(_app: &mut DesignApp, _p: &Value) -> Result<Value, String> {
    Err("saving a publication project needs the desktop app".to_string())
}

/// Opening a publication package reads files: the web build only explains why it can't.
#[cfg(target_arch = "wasm32")]
pub(crate) fn open_project(_app: &mut DesignApp, _p: &Value) -> Result<Value, String> {
    Err("opening a publication package needs the desktop app".to_string())
}

/// As above, for Save Package As.
#[cfg(target_arch = "wasm32")]
pub(crate) fn save_package_as(_app: &mut DesignApp, _p: &Value) -> Result<Value, String> {
    Err("saving a publication package needs the desktop app".to_string())
}

/// Runs any closure with mutable access to PubgenState, persisting it to Context temp storage.
pub fn with_state<R>(ctx: &egui::Context, f: impl FnOnce(&mut PubgenState) -> R) -> R {
    let state_id = egui::Id::unique(PANEL_ID);
    let mut st: PubgenState = ctx.data(|d| d.get_temp(state_id)).unwrap_or_else(|| PubgenState {
        bilingual_output: true,
        cover_include_inside_back: true,
        ..Default::default()
    });
    let res = f(&mut st);
    ctx.data_mut(|d| d.insert_temp(state_id, st));
    res
}

/// Polls active async background tasks (AI translation, AI covers, publication compiler).
pub fn poll_active_jobs(app: &mut DesignApp, st: &mut PubgenState) {
    #[cfg(not(target_arch = "wasm32"))]
    poll_compile_job(app, st);

    if app.session.active().is_none() {
        return;
    }

    if !st.glossary_loaded {
        st.glossary = ai::BpsGlossary::load(&app.session.prefs.pubgen_glossary_path);
        st.glossary_loaded = true;
    }

    if let Some(mut job) = st.translate_job.take() {
        let ok = job.poll(st);
        if job.finished {
            st.translate_job = None;
            let provider = app.session.prefs.translation_provider.clone();
            ai::push_groq_quota_popup(st, &provider);
            #[cfg(not(target_arch = "wasm32"))]
            {
                let cred =
                    ai::backend_config_from_prefs(app).filter(|c| c.provider == "groq").map(|c| designcraft_imagegen::quota::fingerprint(&c.key));
                if let (Some(cred), Some(n)) = (cred, designcraft_translate::remaining_requests()) {
                    let _ = std::thread::Builder::new().name("pubgen-groq-quota".into()).spawn(move || {
                        designcraft_imagegen::quota::report_groq(&cred, n);
                    });
                }
            }
            if ok {
                if let Some(target) = st.ai_page_target.take() {
                    ai::apply_page_result(app, st, &target);
                    st.header_status = Some((format!("Page translated with AI.{}", ai::groq_quota_suffix(&provider)), true));
                    return;
                }
                if let Some(target) = st.ai_table_target.take() {
                    ai::apply_table_page_result(app, st, &target);
                    st.header_status = Some((format!("Table page translated with AI.{}", ai::groq_quota_suffix(&provider)), true));
                    return;
                }
                if !st.ai_page_targets_batch.is_empty() {
                    let targets = std::mem::take(&mut st.ai_page_targets_batch);
                    let count: usize = targets.iter().map(|t| ai::apply_page_result(app, st, t)).sum();
                    st.header_status = Some((
                        format!("{count} item(s) across {} review page(s) translated with AI.{}", targets.len(), ai::groq_quota_suffix(&provider)),
                        true,
                    ));
                    return;
                }
                if !st.ai_table_targets_batch.is_empty() {
                    let targets = std::mem::take(&mut st.ai_table_targets_batch);
                    let mut count = 0;
                    for target in &targets {
                        count += ai::apply_table_page_result(app, st, target);
                    }
                    st.header_status = Some((
                        format!("{} table items across {} pages translated with AI.{}", count, targets.len(), ai::groq_quota_suffix(&provider)),
                        true,
                    ));
                    return;
                }
                if job.is_drafts() {
                    return;
                }
                st.card1_status = Some(("AI translation ready — generating…".into(), true));
                let res = if st.ai_pending_excel_path.is_empty() {
                    execute_generate_pages(app, st)
                } else {
                    let path = std::mem::take(&mut st.ai_pending_excel_path);
                    execute_excel_and_generate(app, st, &path)
                };
                st.card1_status = Some(match res {
                    Ok(msg) => (format!("{msg}{}", ai::groq_quota_suffix(&provider)), true),
                    Err(err) => (err, false),
                });
                return;
            }
            st.translations_slice_key.clear();
            st.ai_pending_excel_path.clear();
            st.ai_page_target = None;
            st.ai_table_target = None;
            st.ai_page_targets_batch.clear();
            st.ai_table_targets_batch.clear();
        } else {
            st.translate_job = Some(job);
        }
    }

    if let Some(mut job) = st.cover_job.take() {
        let ok = job.poll(st);
        while let Some((title, path)) = job.unapplied.pop() {
            let path_str = path.to_string_lossy().to_string();
            let _ = covers::apply_ai_cover_batch_item(app, st, &title, &path_str);
        }
        if job.finished {
            st.cover_quota_covers = job.remaining_covers();
            st.cover_job = None;
            let error = if ok { None } else { st.cover_status.as_ref().map(|(m, _)| m.as_str()) };
            st.ai_quota_popup = Some(job.quota_popup_lines(error));
            if ok && let Some(bg_path) = job.completed_path.take() {
                let path_str = bg_path.to_string_lossy().to_string();
                let res = if st.excel_batch_covers.is_empty() {
                    covers::replace_existing_covers(app, st).and_then(|()| covers::apply_ai_cover_result(app, st, &path_str))
                } else {
                    covers::apply_ai_cover_result(app, st, &path_str)
                };
                st.cover_status = Some(match res {
                    Ok(msg) => (format!("{msg}{}", job.quota_suffix()), true),
                    Err(err) => (err, false),
                });
            }
        } else {
            st.cover_job = Some(job);
        }
    }
}

pub fn show(app: &mut DesignApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let max_w = ui.available_width();
    ui.set_max_width(max_w);
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
    ui.spacing_mut().item_spacing = vec2(6.0, 5.0);
    let state_id = egui::Id::unique(PANEL_ID);
    let mut st: PubgenState = ui.data(|d| d.get_temp(state_id)).unwrap_or_else(|| PubgenState {
        bilingual_output: true,
        cover_include_inside_back: true,
        ..Default::default()
    });

    // A compile runs whether or not a document is open: its first step creates one.
    #[cfg(not(target_arch = "wasm32"))]
    poll_compile_job(app, &mut st);

    if app.session.active().is_none() {
        selection_band(ui, "Pubgen");
        crate::rtl::label(ui, RichText::new(crate::i18n::tr(&app.ui.language, "No document open")).color(t.text_dim));
        #[cfg(not(target_arch = "wasm32"))]
        compile_card_ui(app, ui, &mut st, &t);
        ui.data_mut(|d| d.insert_temp(state_id, st));
        return;
    }

    // Resolve the BPS terminology once per panel session (and again after a glossary save).
    if !st.glossary_loaded {
        st.glossary = ai::BpsGlossary::load(&app.session.prefs.pubgen_glossary_path);
        st.glossary_loaded = true;
    }

    // AI setup modal + background job poll (progress and Done both land here).
    if let Some(mut job) = st.translate_job.take() {
        let ok = job.poll(&mut st);
        if job.finished {
            st.translate_job = None;
            let provider = app.session.prefs.translation_provider.clone();
            // Popup: report how much of the provider's quota this AI operation left.
            ai::push_groq_quota_popup(&mut st, &provider);
            // Mirror Groq's remaining-request count into the shared Supabase tracker,
            // keyed by a fingerprint of this user's key so different accounts are
            // tracked separately (best effort, off the UI thread).
            #[cfg(not(target_arch = "wasm32"))]
            {
                let cred =
                    ai::backend_config_from_prefs(app).filter(|c| c.provider == "groq").map(|c| designcraft_imagegen::quota::fingerprint(&c.key));
                if let (Some(cred), Some(n)) = (cred, designcraft_translate::remaining_requests()) {
                    let _ = std::thread::Builder::new().name("pubgen-groq-quota".into()).spawn(move || {
                        designcraft_imagegen::quota::report_groq(&cred, n);
                    });
                }
            }
            if ok {
                // Page-targeted job: write the results into the page's own textboxes.
                if let Some(target) = st.ai_page_target.take() {
                    ai::apply_page_result(app, &st, &target);
                    st.header_status = Some((format!("Page translated with AI.{}", ai::groq_quota_suffix(&provider)), true));
                    ui.data_mut(|d| d.insert_temp(state_id, st));
                    return;
                }
                if let Some(target) = st.ai_table_target.take() {
                    ai::apply_table_page_result(app, &st, &target);
                    st.header_status = Some((format!("Table page translated with AI.{}", ai::groq_quota_suffix(&provider)), true));
                    ui.data_mut(|d| d.insert_temp(state_id, st));
                    return;
                }
                if !st.ai_page_targets_batch.is_empty() {
                    let targets = std::mem::take(&mut st.ai_page_targets_batch);
                    let count: usize = targets.iter().map(|t| ai::apply_page_result(app, &st, t)).sum();
                    st.header_status = Some((
                        format!("{count} item(s) across {} review page(s) translated with AI.{}", targets.len(), ai::groq_quota_suffix(&provider)),
                        true,
                    ));
                    ui.data_mut(|d| d.insert_temp(state_id, st));
                    return;
                }
                if !st.ai_table_targets_batch.is_empty() {
                    let targets = std::mem::take(&mut st.ai_table_targets_batch);
                    let mut count = 0;
                    for target in &targets {
                        count += ai::apply_table_page_result(app, &st, target);
                    }
                    st.header_status = Some((
                        format!("{} table item(s) across {} page(s) translated with AI.{}", count, targets.len(), ai::groq_quota_suffix(&provider)),
                        true,
                    ));
                    ui.data_mut(|d| d.insert_temp(state_id, st));
                    return;
                }
                if job.is_drafts() {
                    ui.data_mut(|d| d.insert_temp(state_id, st));
                    return;
                }
                st.card1_status = Some(("AI translation ready — generating…".into(), true));
                // Excel flow: the full convert+generate runs with the translated maps.
                let res = if st.ai_pending_excel_path.is_empty() {
                    execute_generate_pages(app, &st)
                } else {
                    let path = std::mem::take(&mut st.ai_pending_excel_path);
                    execute_excel_and_generate(app, &mut st, &path)
                };
                st.card1_status = Some(match res {
                    Ok(msg) => (format!("{msg}{}", ai::groq_quota_suffix(&provider)), true),
                    Err(err) => (err, false),
                });
                ui.data_mut(|d| d.insert_temp(state_id, st));
                return;
            }
            // Stopped (cancel/error): keep the partial translations, clear the slice
            // signature so the next Generate collects and translates only the rest.
            st.translations_slice_key.clear();
            st.ai_pending_excel_path.clear();
            st.ai_page_target = None;
            st.ai_table_target = None;
            st.ai_page_targets_batch.clear();
            st.ai_table_targets_batch.clear();
        } else {
            st.translate_job = Some(job);
        }
    }

    // AI cover generation job poll
    if let Some(mut job) = st.cover_job.take() {
        let ok = job.poll(&mut st);
        while let Some((title, path)) = job.unapplied.pop() {
            let path_str = path.to_string_lossy().to_string();
            let _ = covers::apply_ai_cover_batch_item(app, &st, &title, &path_str);
        }
        if job.finished {
            st.cover_quota_covers = job.remaining_covers();
            st.cover_job = None;
            // Popup: report how much of the shared Cloudflare free quota this run
            // left (and the stop reason when the job failed, e.g. HTTP 429).
            let error = if ok { None } else { st.cover_status.as_ref().map(|(m, _)| m.as_str()) };
            st.ai_quota_popup = Some(job.quota_popup_lines(error));
            if ok && let Some(bg_path) = job.completed_path.take() {
                let path_str = bg_path.to_string_lossy().to_string();
                // Replace mode (single flow only): clear the existing cover set
                // first so the new cover takes its place instead of stacking up.
                let res = if st.excel_batch_covers.is_empty() {
                    covers::replace_existing_covers(app, &st).and_then(|()| covers::apply_ai_cover_result(app, &st, &path_str))
                } else {
                    covers::apply_ai_cover_result(app, &st, &path_str)
                };
                st.cover_status = Some(match res {
                    Ok(msg) => (format!("{msg}{}", job.quota_suffix()), true),
                    Err(err) => (err, false),
                });
                ui.data_mut(|d| d.insert_temp(state_id, st));
                return;
            }
        } else {
            st.cover_job = Some(job);
        }
    }
    let lang = app.ui.language.clone();
    ai_quota_popup_ui(&mut st, ui, &t, &lang);

    ai::dialog_ui(app, &mut st, ui);

    charts::dialog::chart_dialog_ui(app, ui.ctx(), &mut st);

    pubgen_header_band(app, ui, &mut st, &t);

    // 0. Publication compiler (one manifest → the whole document)
    #[cfg(not(target_arch = "wasm32"))]
    {
        compile_card_ui(app, ui, &mut st, &t);
        divider(ui);
        rule(ui);
    }

    // 1. Data Source & Generate (Master Excel)
    master_excel_ui(app, ui, &mut st, &t);

    divider(ui);
    rule(ui);

    // 2. Table of Contents (Dedicated Section)
    card_toc_ui(app, ui, &mut st, &t);

    divider(ui);
    rule(ui);

    // 3. Manual Import & Fine-Tuning (Collapsible Accordion)
    manual_import_accordion_ui(app, ui, &mut st, &t);

    divider(ui);
    rule(ui);

    // 4. Page Utilities
    page_utilities_ui(app, ui, &mut st, &t);

    if st.show_about_dialog {
        about_pubgen_dialog(app, ui.ctx(), &mut st.show_about_dialog, &t);
    }

    ui.data_mut(|d| d.insert_temp(state_id, st));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opt-in evidence for review (`CRAFT_UI_VISUAL_FIXTURES=dir cargo test --features pubgen`): the
    /// whole Pubgen panel body in one image, TOC style set to "TOC Table".
    #[test]
    fn capture_pubgen_panel_fixture() {
        let Some(directory) = std::env::var_os("CRAFT_UI_VISUAL_FIXTURES").map(std::path::PathBuf::from) else { return };
        std::fs::create_dir_all(&directory).unwrap();
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let mut ready = false;
        // The a11y check is off because the panel body has pre-existing unnamed inputs (the TOC
        // title field and the TOC style combo box); the Publication card's own inputs are named.
        let mut harness = egui_kittest::Harness::builder().with_size(vec2(520.0, 2400.0)).with_accessibility_check(false).wgpu().build_ui_state(
            move |ui, app: &mut DesignApp| {
                if !ready {
                    crate::theme::install_fonts(ui.ctx(), "en");
                    crate::theme::apply(ui.ctx(), &Tokens::for_brightness(crate::theme::Brightness::MediumDark));
                    let st = PubgenState { toc_kind: 1, toc_title: "Daftar Table".into(), ..Default::default() };
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique(PANEL_ID), st));
                    ready = true;
                    return;
                }
                show(app, ui);
            },
            app,
        );
        harness.input_mut().max_texture_side = Some(8192);
        harness.run_steps(4);
        harness.render().unwrap().save(directory.join("pubgen-toc-table.png")).unwrap();
    }

    /// Opt-in evidence: the AI setup dialog's Terminology tab (search + editable grid).
    /// The a11y check is off because the panel body behind the dialog has pre-existing
    /// unnamed inputs (the Excel path field and a combo box); every terminology input is named.
    #[test]
    fn capture_pubgen_terminology_fixture() {
        let Some(directory) = std::env::var_os("CRAFT_UI_VISUAL_FIXTURES").map(std::path::PathBuf::from) else { return };
        std::fs::create_dir_all(&directory).unwrap();
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let mut ready = false;
        let mut harness = egui_kittest::Harness::builder().with_size(vec2(560.0, 900.0)).with_accessibility_check(false).wgpu().build_ui_state(
            move |ui, app: &mut DesignApp| {
                if !ready {
                    crate::theme::install_fonts(ui.ctx(), "en");
                    crate::theme::apply(ui.ctx(), &Tokens::for_brightness(crate::theme::Brightness::MediumDark));
                    let st = PubgenState::default();
                    let dialog = ai::AiSetupDialog { tab: ai::DIALOG_TAB_TERMINOLOGY, ..ai::AiSetupDialog::open(app, &st) };
                    let st = PubgenState { ai_dialog: Some(dialog), ..Default::default() };
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique(PANEL_ID), st));
                    ready = true;
                    return;
                }
                show(app, ui);
            },
            app,
        );
        harness.input_mut().max_texture_side = Some(8192);
        harness.run_steps(4);
        harness.render().unwrap().save(directory.join("pubgen-terminology.png")).unwrap();
    }

    /// Opt-in evidence: the AI setup dialog's Setup tab on the Custom API pane (all
    /// four provider radios, base URL + key + model fields). The a11y check is off
    /// because the panel body behind the dialog has pre-existing unnamed inputs.
    #[test]
    fn capture_pubgen_ai_setup_fixture() {
        let Some(directory) = std::env::var_os("CRAFT_UI_VISUAL_FIXTURES").map(std::path::PathBuf::from) else { return };
        std::fs::create_dir_all(&directory).unwrap();
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let mut ready = false;
        let mut harness = egui_kittest::Harness::builder().with_size(vec2(560.0, 900.0)).with_accessibility_check(false).wgpu().build_ui_state(
            move |ui, app: &mut DesignApp| {
                if !ready {
                    crate::theme::install_fonts(ui.ctx(), "en");
                    crate::theme::apply(ui.ctx(), &Tokens::for_brightness(crate::theme::Brightness::MediumDark));
                    let st = PubgenState::default();
                    let dialog = ai::AiSetupDialog {
                        provider: ai::PROVIDER_CUSTOM,
                        custom_base_url: "https://api.example.com/v1".into(),
                        custom_model: "gpt-4o-mini".into(),
                        ..ai::AiSetupDialog::open(app, &st)
                    };
                    let st = PubgenState { ai_dialog: Some(dialog), ..Default::default() };
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique(PANEL_ID), st));
                    ready = true;
                    return;
                }
                show(app, ui);
            },
            app,
        );
        harness.input_mut().max_texture_side = Some(8192);
        harness.run_steps(4);
        harness.render().unwrap().save(directory.join("pubgen-ai-setup-custom.png")).unwrap();
    }

    /// Opt-in evidence: the Publication Cover card with an AI Base style selected
    /// (palette direction + key setup instead of the procedural image pickers).
    #[test]
    fn capture_pubgen_ai_cover_fixture() {
        let Some(directory) = std::env::var_os("CRAFT_UI_VISUAL_FIXTURES").map(std::path::PathBuf::from) else { return };
        std::fs::create_dir_all(&directory).unwrap();
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let mut ready = false;
        let mut harness = egui_kittest::Harness::builder().with_size(vec2(520.0, 1600.0)).wgpu().build_ui_state(
            move |ui, app: &mut DesignApp| {
                if !ready {
                    crate::theme::install_fonts(ui.ctx(), "en");
                    crate::theme::apply(ui.ctx(), &Tokens::for_brightness(crate::theme::Brightness::MediumDark));
                    let st = PubgenState {
                        cover_style: ai_cover::AI_STYLE_BASE,
                        cover_color_primary: "#b5543b".into(),
                        cover_color_accent: "#e8a34d".into(),
                        cover_color_dark: "#3e2c23".into(),
                        ..Default::default()
                    };
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique(PANEL_ID), st));
                    ready = true;
                    return;
                }
                // The card body alone (the panel's collapsible header hides it by default).
                let t = Tokens::for_brightness(crate::theme::Brightness::MediumDark);
                let mut st = ui.data_mut(|d| d.get_temp::<PubgenState>(egui::Id::unique(PANEL_ID)).unwrap_or_default());
                card_cover_body_ui(app, ui, &mut st, &t);
                ui.data_mut(|d| d.insert_temp(egui::Id::unique(PANEL_ID), st));
            },
            app,
        );
        harness.input_mut().max_texture_side = Some(8192);
        harness.run_steps(4);
        harness.render().unwrap().save(directory.join("pubgen-ai-cover.png")).unwrap();
    }
}
