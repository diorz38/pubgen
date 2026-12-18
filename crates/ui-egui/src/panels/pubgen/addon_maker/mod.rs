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

    if draft.was_editing_in_dc {
        draft.was_editing_in_dc = false;
        if let Some(dir) = draft.work_dir.clone() {
            draft.refresh_asset_lists(&dir);
        }
    }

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
    // Keep the whole maker (toolbar, tabs, page body and status line) off the window edge,
    // like the workspace pages.
    egui::Frame::NONE.inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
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
    });
}

fn show_top_bar(app: &mut DesignApp, ui: &mut Ui, shared: &Arc<Mutex<AddonDraft>>, draft: &mut AddonDraft) {
    let t = Tokens::get(ui.ctx());
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("PGS Add-ons Maker").strong().size(15.0).color(t.text_strong));
        ui.separator();
        if ui.button("New Add-on...").clicked() {
            draft.show_new_modal = true;
        }
        if ui.button("Open Folder...").clicked() {
            let shared_ref = Arc::clone(shared);
            let _ = app.ask_folder("Open Unpacked Add-on Folder", Bound::App, move |_app, dir| {
                if let Ok(mut guard) = shared_ref.lock() {
                    guard.load_from_dir(&PathBuf::from(dir));
                }
                Ok(serde_json::Value::Null)
            });
        }
        if ui.button("Save").clicked() {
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
        if ui.button("Validate").clicked() {
            draft.run_validate();
            draft.active_tab = MakerTab::PreviewExport;
        }
        if ui.button("Preview & Export").clicked() {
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
            if ui.button("Choose Parent Folder & Scaffold").clicked() {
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
            if ui.button("Cancel").clicked() {
                draft.show_new_modal = false;
            }
        });
    });
    draft.show_new_modal = open;
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    fn package_info_harness(width: f32, height: f32) -> egui_kittest::Harness<'static, DesignApp> {
        let app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        let mut ready = false;
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(width, height)).with_accessibility_check(false).wgpu().build_ui_state(
            move |ui, app: &mut DesignApp| {
                if !ready {
                    crate::theme::install_fonts(ui.ctx(), "en");
                    crate::theme::apply(ui.ctx(), &Tokens::for_brightness(crate::theme::Brightness::MediumDark));
                    ready = true;
                    return;
                }
                show(app, ui);
            },
            app,
        );
        harness.input_mut().max_texture_side = Some(8192);
        harness.run_steps(4);
        harness
    }

    /// Opt-in evidence (`CRAFT_UI_VISUAL_FIXTURES=dir cargo test capture_addon_maker_package_info`):
    /// Package Info at a wide window and at a narrow one.
    #[test]
    fn capture_addon_maker_package_info() {
        let Some(directory) = std::env::var_os("CRAFT_UI_VISUAL_FIXTURES").map(std::path::PathBuf::from) else { return };
        std::fs::create_dir_all(&directory).unwrap();
        for (width, height) in [(1200.0_f32, 800.0_f32), (420.0, 760.0)] {
            package_info_harness(width, height).render().unwrap().save(directory.join(format!("addon-maker-package-info-{width}.png"))).unwrap();
        }
    }

    /// Package Info rows stay next to each other and inside the panel at both a wide and a
    /// narrow window. Wrapped cells used to claim the rest of the scroll height and leave
    /// ~260 px blank gaps between rows.
    #[test]
    fn package_info_rows_stay_compact_and_inside_the_panel() {
        let role = egui::accesskit::Role::CheckBox;
        for (width, height) in [(1200.0_f32, 800.0_f32), (420.0, 760.0)] {
            let harness = package_info_harness(width, height);
            let new_addon = harness
                .get_all_by_role_and_label(egui::accesskit::Role::Button, "New Add-on...")
                .next()
                .expect("the toolbar button")
                .rect();
            assert!(new_addon.left() >= 12.0, "the maker keeps a margin from the window edge at {width} px");
            let fields: Vec<egui::Rect> = harness
                .get_all_by_role(egui::accesskit::Role::TextInput)
                .chain(harness.get_all_by_role(egui::accesskit::Role::MultilineTextInput))
                .map(|n| n.rect())
                .collect();
            assert_eq!(fields.len(), 7, "six single-line fields and the Description at {width} px");
            let provides: Vec<egui::Rect> = harness.get_all_by_role(role).take(6).map(|n| n.rect()).collect();
            assert_eq!(provides.len(), 6, "six Provides toggles at {width} px");
            let combo = harness
                .get_all_by_role(egui::accesskit::Role::ComboBox)
                .next()
                .expect("the Profile Sector selector")
                .rect();
            let bundle = harness
                .get_all_by_role_and_label(role, "profile.json + extensions.json")
                .next()
                .expect("the first Bundle Components toggle")
                .rect();

            let provides_top = provides.iter().map(|r| r.top()).fold(f32::INFINITY, f32::min);
            let provides_bottom = provides.iter().map(|r| r.bottom()).fold(0.0, f32::max);
            assert!(provides_top - fields[6].bottom() < 40.0, "Description and Provides are adjacent at {width} px");
            assert!(combo.top() - provides_bottom < 40.0, "Provides and Profile Sector are adjacent at {width} px");
            assert!(bundle.top() - combo.bottom() < 80.0, "Bundle Components follows Profile Sector at {width} px");

            for rect in fields.iter().chain(&provides).chain([combo, bundle].iter()) {
                assert!(rect.left() >= 0.0 && rect.right() <= width, "{rect:?} stays inside the {width} px panel");
            }
            assert!((180.0..=500.0).contains(&fields[0].width()), "text fields keep a usable width at {width} px: {:?}", fields[0].width());
        }
    }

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
