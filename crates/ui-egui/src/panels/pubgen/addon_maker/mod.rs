mod preview;
mod preview_tab;
mod state;
mod tabs;

use self::preview::PreviewRunner;
use self::state::{AddonDraft, MakerTab};
use crate::DesignApp;
use crate::app::file_dialogs::Bound;
use crate::theme::Tokens;
use crate::widgets::ComboBox;
use egui::{RichText, ScrollArea, Ui};
use pubgen_core::addon_authoring::AddonKind;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const ADDON_MAKER_ID: &str = "pgs_addon_maker_shared_state";

#[derive(Clone, Default)]
struct AddonMakerHandle {
    draft: Arc<Mutex<AddonDraft>>,
    runner: Arc<Mutex<PreviewRunner>>,
}

fn handle(ctx: &egui::Context) -> AddonMakerHandle {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<AddonMakerHandle>(egui::Id::unique(ADDON_MAKER_ID)).clone())
}

pub fn show(app: &mut DesignApp, ui: &mut Ui) {
    let h = handle(ui.ctx());
    let Ok(mut draft) = h.draft.lock() else {
        return;
    };
    let Ok(mut runner) = h.runner.lock() else {
        return;
    };

    if runner.is_running() {
        ui.ctx().request_repaint();
        if let Some(res) = runner.poll() {
            match res {
                Ok(build) => {
                    draft.status_message = format!("Preview compiled: {} page(s)", build.pages.len());
                    draft.preview_result = Some(build);
                    draft.page_textures.clear();
                }
                Err(err) => draft.last_error = Some(err),
            }
        }
    }

    let t = Tokens::get(ui.ctx());
    show_top_bar(app, ui, &h.draft, &mut draft);
    ui.separator();

    ScrollArea::vertical().id_salt("pg_am_body_scroll").show(ui, |ui| match draft.active_tab {
        MakerTab::PackageInfo => tabs::show_package_info_tab(ui, &mut draft),
        MakerTab::PageStructure => tabs::show_page_structure_tab(ui, &mut draft),
        MakerTab::TemplatesAssets => tabs::show_templates_themes_tab(app, ui, &h.draft, &mut draft),
        MakerTab::ContentGlossary => tabs::show_content_glossary_tab(ui, &mut draft),
        MakerTab::PreviewExport => preview_tab::show_preview_export_tab(app, ui, &h.draft, &mut draft, &mut runner),
    });

    ui.separator();
    ui.horizontal(|ui| {
        if let Some(ref err) = draft.last_error {
            ui.colored_label(t.danger, format!("Error: {err}"));
        } else {
            ui.label(RichText::new(&draft.status_message).color(t.text_dim));
        }
    });

    show_new_modal(app, ui.ctx(), &h.draft, &mut draft);
}

fn show_top_bar(app: &mut DesignApp, ui: &mut Ui, shared: &Arc<Mutex<AddonDraft>>, draft: &mut AddonDraft) {
    let t = Tokens::get(ui.ctx());
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("PGS Add-ons Maker").strong().size(15.0).color(t.text_strong));
        ui.separator();
        if crate::widgets::action_button(ui, "New Add-on...", "", 0.0, 24.0, false, true).clicked() {
            draft.show_new_modal = true;
        }
        if crate::widgets::action_button(ui, "Open Folder...", "", 0.0, 24.0, false, true).clicked() {
            let shared_ref = Arc::clone(shared);
            let _ = app.ask_folder("Open Unpacked Add-on Folder", Bound::App, move |_app, dir| {
                if let Ok(mut guard) = shared_ref.lock() {
                    guard.load_from_dir(&PathBuf::from(dir));
                }
                Ok(serde_json::Value::Null)
            });
        }
        if crate::widgets::action_button(ui, "Save", "", 0.0, 24.0, false, true).clicked() {
            if draft.work_dir.is_some() {
                if let Err(err) = draft.save_to_work_dir() {
                    draft.last_error = Some(err);
                }
            } else {
                let shared_ref = Arc::clone(shared);
                let _ = app.ask_folder("Choose Parent Folder to Save Add-on", Bound::App, move |_app, dir| {
                    if let Ok(mut guard) = shared_ref.lock() {
                        let target = PathBuf::from(dir).join(guard.manifest.id.trim());
                        if let Err(err) = guard.save_to_dir(&target) {
                            guard.last_error = Some(err);
                        }
                    }
                    Ok(serde_json::Value::Null)
                });
            }
        }
        if crate::widgets::action_button(ui, "Validate", "", 0.0, 24.0, false, true).clicked() {
            draft.run_validate();
            draft.active_tab = MakerTab::PreviewExport;
        }
        if crate::widgets::action_button(ui, "Preview & Export", "", 0.0, 24.0, true, true).clicked() {
            draft.active_tab = MakerTab::PreviewExport;
        }
        ui.separator();
        let dir_label = draft.work_dir.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "<Unsaved Draft>".into());
        let dirty_mark = if draft.dirty { " *" } else { "" };
        ui.label(RichText::new(format!("{dir_label}{dirty_mark}")).color(t.text_dim));
    });

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        for tab in [MakerTab::PackageInfo, MakerTab::PageStructure, MakerTab::TemplatesAssets, MakerTab::ContentGlossary, MakerTab::PreviewExport] {
            if ui.selectable_label(draft.active_tab == tab, tab.label()).clicked() {
                draft.active_tab = tab;
            }
        }
    });
}

fn show_new_modal(app: &mut DesignApp, ctx: &egui::Context, shared: &Arc<Mutex<AddonDraft>>, draft: &mut AddonDraft) {
    if !draft.show_new_modal {
        return;
    }
    let mut open = draft.show_new_modal;
    egui::Window::new("Create New Add-on Package").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.label("Kind:");
        ComboBox::from_id_salt("pg_am_new_kind_combo").selected_text(draft.new_kind.label()).show_ui(ui, |ui| {
            for k in [AddonKind::Publication, AddonKind::Maps, AddonKind::Covers, AddonKind::Themes, AddonKind::Glossary, AddonKind::Ai] {
                ui.selectable_value(&mut draft.new_kind, k, k.label());
            }
        });
        ui.horizontal(|ui| {
            ui.label("Add-on ID:");
            ui.text_edit_singleline(&mut draft.new_id);
        });
        ui.horizontal(|ui| {
            ui.label("Display Name:");
            ui.text_edit_singleline(&mut draft.new_name);
        });
        ui.horizontal(|ui| {
            ui.label("Author:");
            ui.text_edit_singleline(&mut draft.new_author);
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if crate::widgets::action_button(ui, "Choose Parent Folder & Scaffold", "", 0.0, 24.0, true, true).clicked() {
                let kind = draft.new_kind;
                let id = draft.new_id.clone();
                let name = draft.new_name.clone();
                let author = draft.new_author.clone();
                let shared_ref = Arc::clone(shared);
                let _ = app.ask_folder("Select Parent Folder for New Add-on", Bound::App, move |_app, dir| {
                    if let Ok(mut guard) = shared_ref.lock() {
                        guard.scaffold_into_dir(&PathBuf::from(dir), kind, &id, &name, &author);
                    }
                    Ok(serde_json::Value::Null)
                });
                draft.show_new_modal = false;
            }
            if crate::widgets::action_button(ui, "Cancel", "", 0.0, 24.0, false, true).clicked() {
                draft.show_new_modal = false;
            }
        });
    });
    draft.show_new_modal = open;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_addon_maker_draft_roundtrip_and_routing() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let mut draft = AddonDraft::default();
        draft.scaffold_into_dir(tmp.path(), AddonKind::Publication, "internal_test", "Internal Test", "BPS");
        assert!(draft.last_error.is_none());
        assert_eq!(draft.manifest.id, "internal_test");

        draft.routing_table_csv = "(?i)^BRS.*".into();
        draft.test_sheet_name = "BRS6".into();
        assert_eq!(draft.test_sheet_routing().ok(), Some("Table"));

        draft.run_validate();
        assert!(draft.check_report.as_ref().is_some_and(|r| r.valid));

        let out_pack = tmp.path().join("packed");
        draft.run_pack(&out_pack);
        assert!(draft.pack_report.as_ref().is_some_and(|p| p.archive_path.is_file()));
    }
}
