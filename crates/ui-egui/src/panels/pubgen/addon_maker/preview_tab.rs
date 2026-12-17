use super::preview::PreviewRunner;
use super::state::AddonDraft;
use crate::DesignApp;
use crate::app::file_dialogs::Bound;
use crate::theme::Tokens;
use crate::widgets::ComboBox;
use egui::{Color32, RichText, ScrollArea, TextureOptions, Ui};
use pubgen_core::addon_authoring::CheckSeverity;
use pubgen_core::workspace::Language;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub fn show_preview_export_tab(
    app: &mut DesignApp,
    ui: &mut Ui,
    shared: &Arc<Mutex<AddonDraft>>,
    draft: &mut AddonDraft,
    runner: &mut PreviewRunner,
) {
    let ctx = ui.ctx().clone();
    ui.horizontal_wrapped(|ui| {
        if ui.button("Run Validation Check").clicked() {
            draft.run_validate();
        }
        ui.separator();
        ui.label("Sample Language:");
        ComboBox::from_id_salt("pg_am_lang_combo")
            .selected_text(match draft.preview_language {
                Language::Id => "Indonesia (ID)",
                Language::En => "English (EN)",
                Language::IdEn => "Bilingual (ID / EN)",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut draft.preview_language, Language::Id, "Indonesia (ID)");
                ui.selectable_value(&mut draft.preview_language, Language::En, "English (EN)");
                ui.selectable_value(&mut draft.preview_language, Language::IdEn, "Bilingual (ID / EN)");
            });

        if ui.button("Pick .pubgen Sample...").clicked() {
            let shared_ref = Arc::clone(shared);
            let _ = app.ask_open("pubgenPackage", Bound::App, move |_app, path| {
                if let Ok(mut guard) = shared_ref.lock() {
                    guard.custom_sample_path = Some(PathBuf::from(path));
                }
                Ok(serde_json::Value::Null)
            });
        }
        if let Some(ref custom) = draft.custom_sample_path.clone() {
            let name = custom.file_name().and_then(|s| s.to_str()).unwrap_or("sample.pubgen");
            ui.label(RichText::new(format!("Sample: {name}")).small());
            if ui.button("Use Built-in").clicked() {
                draft.custom_sample_path = None;
            }
        }

        let running = runner.is_running();
        if ui.add_enabled(!running, egui::Button::new(if running { "Compiling Preview..." } else { "Test Compile Sample" })).clicked() {
            match draft.save_to_work_dir() {
                Ok(dir) => {
                    if let Err(err) = runner.start(ctx.clone(), dir, draft.preview_language, draft.custom_sample_path.clone()) {
                        draft.last_error = Some(err);
                    } else {
                        draft.status_message = "Compiling sample PDF via pubgen-compile...".into();
                    }
                }
                Err(err) => draft.last_error = Some(err),
            }
        }
    });

    ui.add_space(6.0);
    ui.columns(2, |cols| {
        show_left_column(app, &mut cols[0], shared, draft);
        show_right_column(&ctx, &mut cols[1], draft);
    });
}

fn show_left_column(app: &mut DesignApp, ui: &mut Ui, shared: &Arc<Mutex<AddonDraft>>, draft: &mut AddonDraft) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new("Validation Checklist").size(14.0).strong().color(t.text_strong));
    if let Some(ref rep) = draft.check_report {
        let banner = if rep.valid {
            RichText::new(format!("VALID — {} [{}]", rep.addon_id, rep.kind_hint)).color(Color32::from_rgb(34, 197, 94)).strong()
        } else {
            RichText::new(format!("ISSUES FOUND — {}", rep.addon_id)).color(t.danger).strong()
        };
        ui.label(banner);
        for p in &rep.checks_passed {
            ui.label(RichText::new(format!("  [PASS] {p}")).color(Color32::from_rgb(34, 197, 94)));
        }
        for issue in &rep.issues {
            let color = match issue.severity {
                CheckSeverity::Error => t.danger,
                CheckSeverity::Warning => t.accent,
            };
            let loc = issue.file.as_deref().unwrap_or("-");
            ui.label(RichText::new(format!("  [{:?}] ({loc}) {}", issue.severity, issue.message)).color(color));
        }
    } else {
        ui.label(RichText::new("Click `Run Validation Check` to verify manifest schema, paths, budgets, regexes, and templates.").italics().color(t.text_dim));
    }

    ui.add_space(10.0);
    ui.separator();
    ui.label(RichText::new("Export .pgsaddon & Market Registry").size(14.0).strong().color(t.text_strong));
    ui.horizontal(|ui| {
        ui.label("Market Base URL:");
        ui.text_edit_singleline(&mut draft.market_base_url);
    });
    if ui.button("Export .pgsaddon Archive...").clicked() {
        let shared_ref = Arc::clone(shared);
        let _ = app.ask_folder("Select Output Folder for .pgsaddon", Bound::App, move |_app, dir| {
            if let Ok(mut guard) = shared_ref.lock() {
                guard.run_pack(&PathBuf::from(dir));
            }
            Ok(serde_json::Value::Null)
        });
    }

    if let Some(ref pack) = draft.pack_report {
        ui.add_space(4.0);
        ui.label(format!("Archive: {} ({} bytes, {} files)", pack.archive_path.display(), pack.size_bytes, pack.file_count));
        ui.label(format!("SHA-256: {}", pack.sha256));
        if ui.button("Copy registry.json Snippet").clicked() {
            ui.ctx().copy_text(draft.registry_json_buf.clone());
            draft.status_message = "Copied registry.json snippet to clipboard.".into();
        }
        ScrollArea::vertical().id_salt("pg_am_reg_scroll").max_height(180.0).show(ui, |ui| {
            ui.add(egui::TextEdit::multiline(&mut draft.registry_json_buf).desired_width(f32::INFINITY).code_editor());
        });
    }
}

fn show_right_column(ctx: &egui::Context, ui: &mut Ui, draft: &mut AddonDraft) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new("Synthetic Compile & PDF Preview").size(14.0).strong().color(t.text_strong));
    let Some(ref result) = draft.preview_result else {
        ui.label(RichText::new("Click `Test Compile Sample` above to compile a sample publication with this add-on.").italics().color(t.text_dim));
        return;
    };

    ui.label(format!(
        "Status: {} | Pages: {} | Lang: {:?} | Elapsed: {} ms",
        result.report.status, result.report.pages, result.language, result.report.elapsed_ms
    ));
    if let Some(ref pdf_path) = result.pdf_path {
        ui.label(RichText::new(format!("PDF: {}", pdf_path.display())).small().color(t.text_dim));
    }
    for err in &result.report.errors {
        ui.colored_label(t.danger, format!("Error: {err}"));
    }

    if draft.page_textures.len() != result.pages.len() {
        draft.page_textures = result
            .pages
            .iter()
            .map(|frame| {
                let img = egui::ColorImage::from_rgba_unmultiplied([frame.width, frame.height], &frame.rgba);
                ctx.load_texture(format!("pg_am_preview_{}", frame.page_num), img, TextureOptions::LINEAR)
            })
            .collect();
        draft.current_page_idx = 0;
    }

    let total = draft.page_textures.len();
    if total == 0 {
        ui.label("No rasterized PDF pages available.");
        return;
    }
    if draft.current_page_idx >= total {
        draft.current_page_idx = total - 1;
    }

    ui.horizontal(|ui| {
        if ui.add_enabled(draft.current_page_idx > 0, egui::Button::new("<< Prev")).clicked() {
            draft.current_page_idx -= 1;
        }
        ui.label(format!("Page {} of {total}", draft.current_page_idx + 1));
        if ui.add_enabled(draft.current_page_idx + 1 < total, egui::Button::new("Next >>")).clicked() {
            draft.current_page_idx += 1;
        }
    });

    let tex = &draft.page_textures[draft.current_page_idx];
    let avail = ui.available_size();
    let tex_size = tex.size_vec2();
    let scale = (avail.x / tex_size.x.max(1.0)).min((avail.y - 12.0).max(240.0) / tex_size.y.max(1.0)).min(1.0);
    ScrollArea::both().id_salt("pg_am_pdf_scroll").show(ui, |ui| {
        ui.image((tex.id(), tex_size * scale));
    });
}
