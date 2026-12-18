//! PubGen's own menu bar (fork addition).
//!
//! Orchestrator Mode displays the POS contract main menus (plus Workbook):
//! 1. File
//! 2. Publication
//! 3. Publication Tools
//! 4. Automation & Content
//! 5. Workbook
//! 6. View
//! 7. Shortcut
//! 8. Help
//!
//! When switched to DesignCraft Mode, the full host menu bar (File..Help) is restored.

use crate::DesignApp;

/// Active Studio mode: DesignCraft Layout Studio, Publication Orchestrator, Content Workbook, or Add-ons Maker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudioMode {
    DesignCraft,
    Orchestrator,
    Workbook,
    AddonMaker,
}

impl StudioMode {
    /// The mode's name in a command result and in an automation script ("designcraft",
    /// "orchestrator", "workbook", "addon_maker").
    pub fn as_str(self) -> &'static str {
        match self {
            StudioMode::DesignCraft => "designcraft",
            StudioMode::Orchestrator => "orchestrator",
            StudioMode::Workbook => "workbook",
            StudioMode::AddonMaker => "addon_maker",
        }
    }

    /// Short display label used on the active mode dropdown button.
    pub fn short_label(self) -> &'static str {
        match self {
            StudioMode::DesignCraft => "DesignCraft",
            StudioMode::Orchestrator => "Orchestrator",
            StudioMode::Workbook => "Workbook",
            StudioMode::AddonMaker => "Add-ons Maker",
        }
    }

    /// The mode a command parameter names; `None` for a name no mode has.
    pub fn parse(name: &str) -> Option<StudioMode> {
        match name {
            "designcraft" => Some(StudioMode::DesignCraft),
            "orchestrator" => Some(StudioMode::Orchestrator),
            "workbook" => Some(StudioMode::Workbook),
            "addon_maker" => Some(StudioMode::AddonMaker),
            _ => None,
        }
    }
}

/// The egui memory key holding the active Studio mode.
const STUDIO_MODE: &str = "pubgen_studio_active_mode";

/// The egui memory key holding whether the PubGen menu bar is shown (temporary: resets to on).
const ON: &str = "pubgen_menus_on";

/// Returns the active [`StudioMode`] (defaults to `DesignCraft`).
pub fn studio_mode(ctx: &egui::Context) -> StudioMode {
    ctx.data(|d| d.get_temp::<StudioMode>(egui::Id::unique(STUDIO_MODE))).unwrap_or(StudioMode::DesignCraft)
}

/// Switches the active [`StudioMode`] and keeps the PubGen menu bar in sync.
pub fn set_studio_mode(ctx: &egui::Context, mode: StudioMode) {
    let pubgen_bar = matches!(mode, StudioMode::Orchestrator | StudioMode::Workbook | StudioMode::AddonMaker);
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::unique(STUDIO_MODE), mode);
        d.insert_temp(egui::Id::unique(ON), pubgen_bar);
    });
}

/// Whether Orchestrator mode is currently active (default is false: DesignCraft mode).
pub fn is_orchestrator_mode(ctx: &egui::Context) -> bool {
    studio_mode(ctx) == StudioMode::Orchestrator
}

/// Whether Content Workbook mode is currently active.
pub fn is_workbook_mode(ctx: &egui::Context) -> bool {
    studio_mode(ctx) == StudioMode::Workbook
}

/// Whether Add-ons Maker mode is currently active.
pub fn is_addon_maker_mode(ctx: &egui::Context) -> bool {
    studio_mode(ctx) == StudioMode::AddonMaker
}

/// Set active studio mode: Orchestrator (`true`) or DesignCraft (`false`).
pub fn set_orchestrator_mode(ctx: &egui::Context, orchestrator: bool) {
    set_studio_mode(ctx, if orchestrator { StudioMode::Orchestrator } else { StudioMode::DesignCraft });
}

/// Set active studio mode to Content Workbook (`true`) or DesignCraft (`false`).
pub fn set_workbook_mode(ctx: &egui::Context, workbook: bool) {
    set_studio_mode(ctx, if workbook { StudioMode::Workbook } else { StudioMode::DesignCraft });
}

/// Whether the PubGen menu bar replaces DesignCraft's.
pub fn pubgen_menus_on(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique(ON)))
        .unwrap_or_else(|| matches!(studio_mode(ctx), StudioMode::Orchestrator | StudioMode::Workbook | StudioMode::AddonMaker))
}

/// Show the PubGen menu bar (`true`) or DesignCraft's full one (`false`).
pub fn set_pubgen_menus_on(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(ON), on));
}

/// A mode item's tooltip: its translated name and the shortcut that reaches it from the keyboard.
fn mode_tip(lang: &str, command: &str, name: &str) -> String {
    let label = crate::i18n::tr(lang, name).to_string();
    match crate::menus::state::default_shortcut(command) {
        Some(shortcut) => format!("{label}  ({shortcut})"),
        None => label,
    }
}

fn mode_dropdown_button(ui: &mut egui::Ui, label: &str, tip: &str) -> egui::Response {
    let t = crate::theme::Tokens::get(ui.ctx());
    let font = crate::theme::semibold(11.5);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, t.text_strong);
    let pill_h = 22.0;
    let row_h = ui.available_height().clamp(pill_h, 28.0);
    let chevron_w = 14.0;
    let size = egui::vec2(galley.size().x + 16.0 + chevron_w, row_h);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let pill_rect = rect.shrink2(egui::vec2(0.0, ((row_h - pill_h) * 0.5).max(0.0)));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, ui.is_enabled(), format!("Mode: {label}")));
    let p = ui.painter();

    let bg = if resp.hovered() { t.hover } else { t.row_selected };
    p.rect_filled(pill_rect, 3.0, bg);
    p.rect_stroke(pill_rect, 3.0, egui::Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
    let text_pos = egui::pos2(pill_rect.left() + 8.0, pill_rect.center().y - galley.size().y * 0.5);
    p.galley(text_pos, galley, t.text_strong);

    let cx = pill_rect.right() - 9.0;
    let cy = pill_rect.center().y;
    p.line_segment([egui::pos2(cx - 3.5, cy - 1.5), egui::pos2(cx, cy + 2.0)], egui::Stroke::new(1.2, t.text_strong));
    p.line_segment([egui::pos2(cx, cy + 2.0), egui::pos2(cx + 3.5, cy - 1.5)], egui::Stroke::new(1.2, t.text_strong));

    resp.on_hover_text(tip)
}

/// Renders the active Studio mode dropdown menu ("DesignCraft" | "Orchestrator" | "Workbook").
/// Selecting any entry runs the corresponding View command (`pg_view_*`), keeping clicks, shortcuts, and automation unified.
pub fn render_mode_switch(app: &mut DesignApp, ui: &mut egui::Ui) {
    let mode = studio_mode(ui.ctx());
    let lang = app.ui.language.clone();
    let tip = mode_tip(
        &lang,
        match mode {
            StudioMode::DesignCraft => "pg_view_dc",
            StudioMode::Orchestrator => "pg_view_orch",
            StudioMode::Workbook => "pg_view_wb",
            StudioMode::AddonMaker => "pg_view_addon_maker",
        },
        "Switch workspace mode (DesignCraft, Orchestrator, Workbook)",
    );

    let mut chosen_cmd: Option<&'static str> = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(2.0, 0.0);
        let resp = mode_dropdown_button(ui, mode.short_label(), &tip);
        if resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)) {
            egui::Popup::toggle_id(ui.ctx(), resp.id.with("mode_menu"));
        }
        egui::Popup::menu(&resp)
            .id(resp.id.with("mode_menu"))
            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
            .show(|ui| {
                ui.set_min_width(220.0);
                let items = [
                    (StudioMode::DesignCraft, "pg_view_dc", "DesignCraft Layout Studio"),
                    (StudioMode::Orchestrator, "pg_view_orch", "Publication Orchestrator"),
                    (StudioMode::Workbook, "pg_view_wb", "Content Workbook"),
                ];
                for (item_mode, cmd_id, label) in items {
                    let full_label = mode_tip(&lang, cmd_id, label);
                    if checked_item(ui, &full_label, mode == item_mode) {
                        chosen_cmd = Some(cmd_id);
                    }
                }
            });
        ui.add_space(4.0);
    });
    if let Some(cmd) = chosen_cmd {
        let _ = app.run(cmd, serde_json::json!({}));
    }
}

/// Top-level menus for Orchestrator Mode (POS contract menus plus Workbook):
/// 1. File
/// 2. Publication
/// 3. Publication Tools
/// 4. Automation & Content
/// 5. Workbook
/// 6. View
/// 7. Shortcut
/// 8. Help
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Top {
    File,
    Publication,
    PublicationTools,
    AutomationContent,
    Workbook,
    View,
    Shortcut,
    Help,
}

/// Draws the Orchestrator menu bar in place of DesignCraft's. Returns `false`
/// when DesignCraft's menu bar should be drawn instead.
pub fn menu_bar(app: &mut DesignApp, ui: &mut egui::Ui) -> bool {
    if !pubgen_menus_on(ui.ctx()) {
        return false;
    }
    let rtl = crate::i18n::is_rtl(&app.ui.language);
    let top = [Top::File, Top::Publication, Top::PublicationTools, Top::AutomationContent, Top::Workbook, Top::View, Top::Shortcut, Top::Help];

    for entry in if rtl { top.into_iter().rev().collect::<Vec<_>>() } else { top.to_vec() } {
        match entry {
            Top::File => file_menu(app, ui),
            Top::Publication => publication_menu(app, ui),
            Top::PublicationTools => content_menu(app, ui),
            Top::AutomationContent => automation_content_menu(app, ui),
            Top::Workbook => workbook_menu(app, ui),
            Top::View => view_menu(app, ui),
            Top::Shortcut => shortcut_menu(app, ui),
            Top::Help => help_menu(app, ui),
        }
    }
    true
}

/// Dedicated Workbook Menu: native XLSX & WYSIWYG RTF authoring, separate from cards.
fn workbook_menu(app: &mut DesignApp, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    let rtl = crate::i18n::is_rtl(&lang);
    crate::menus::menu_button(ui, crate::rtl::widget(ui, crate::i18n::tr(&lang, "Workbook")), |ui| {
        popup(ui, rtl, 260.0, |ui| {
            let wb_active = is_workbook_mode(ui.ctx());
            if checked_item(ui, crate::i18n::tr(&lang, "Open Content Workbook"), wb_active) {
                set_studio_mode(ui.ctx(), StudioMode::Workbook);
                ui.close();
            }
            ui.separator();
            if ui.button(crate::i18n::tr(&lang, "New Table Sheet")).clicked() {
                crate::dock::pubgen::workbook::create_sheet_and_open(ui.ctx(), pubgen_core::SheetKind::Table);
                ui.close();
            }
            if ui.button(crate::i18n::tr(&lang, "New Chart Sheet")).clicked() {
                crate::dock::pubgen::workbook::create_sheet_and_open(ui.ctx(), pubgen_core::SheetKind::Chart);
                ui.close();
            }
            if ui.button(crate::i18n::tr(&lang, "New Rich Document (WYSIWYG)")).clicked() {
                crate::dock::pubgen::workbook::create_sheet_and_open(ui.ctx(), pubgen_core::SheetKind::RichDoc);
                ui.close();
            }
            if ui.button(crate::i18n::tr(&lang, "Cover & Metadata Sheet")).clicked() {
                crate::dock::pubgen::workbook::create_sheet_and_open(ui.ctx(), pubgen_core::SheetKind::CoverMeta);
                ui.close();
            }
            ui.separator();
            if ui.button(crate::i18n::tr(&lang, "Sync Workbook to Cards")).clicked() {
                crate::dock::pubgen::workbook::sync_workbook_to_workspace_cards(ui.ctx());
                ui.close();
            }
        });
    });
}

/// 1. File Menu: project creation, open, save, template loading, and output export.
fn file_menu(app: &mut DesignApp, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    let rtl = crate::i18n::is_rtl(&lang);
    crate::menus::menu_button(ui, crate::rtl::widget(ui, crate::i18n::tr(&lang, "File")), |ui| {
        popup(ui, rtl, 240.0, |ui| file_actions(app, ui));
    });
}

/// The File menu's rows: publication package open/save, template, output and quit.
fn file_actions(app: &mut DesignApp, ui: &mut egui::Ui) {
    let items: Vec<crate::menus::Item> =
        ["pubgen.newProject", "pubgen.openProject", "pubgen.saveProject", "pubgen.saveProjectAs", "pubgen.importXlsx", "pubgen.exportXlsx"]
            .iter()
            .map(|id| super::cmd_item(id, serde_json::Value::Null))
            .collect();
    super::bar::menu_column(app, ui, &[("Publication Project", items)]);
    ui.separator();

    let tmpl: Vec<crate::menus::Item> = ["app.openDialog"].iter().map(|id| super::cmd_item(id, serde_json::Value::Null)).collect();
    super::bar::menu_column(app, ui, &[("Template", tmpl)]);
    ui.separator();

    let pdf: Vec<crate::menus::Item> = ["app.exportPdf"].iter().map(|id| super::cmd_item(id, serde_json::Value::Null)).collect();
    super::bar::menu_column(app, ui, &[("Output", pdf)]);
    ui.separator();

    let exit: Vec<crate::menus::Item> = ["app.quit"].iter().map(|id| super::cmd_item(id, serde_json::Value::Null)).collect();
    super::bar::menu_column(app, ui, &[("Application", exit)]);
}

/// 2. Publication Menu: compilation pipeline and publication profiles.
fn publication_menu(app: &mut DesignApp, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    let rtl = crate::i18n::is_rtl(&lang);
    let has_doc = app.session.active().is_some();
    crate::menus::menu_button(ui, crate::rtl::widget(ui, crate::i18n::tr(&lang, "Publication")), |ui| {
        popup(ui, rtl, 260.0, |ui| {
            pipeline(app, ui);
            ui.separator();
            submenu(ui, &lang, rtl, "Publication Profiles", 240.0, |ui| profiles_submenu(app, ui, &lang, has_doc));
        });
    });
}

/// 3. Publication Tools Menu: manual ingest, layout utilities, and language mode.
fn content_menu(app: &mut DesignApp, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    let rtl = crate::i18n::is_rtl(&lang);
    crate::menus::menu_button(ui, crate::rtl::widget(ui, crate::i18n::tr(&lang, "Publication Tools")), |ui| {
        popup(ui, rtl, 260.0, |ui| content(app, ui, &lang));
    });
}

/// 4. Automation & Content Menu: cover generator, vector chart, TOC, and AI translation.
fn automation_content_menu(app: &mut DesignApp, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    let rtl = crate::i18n::is_rtl(&lang);
    let has_doc = app.session.active().is_some();
    crate::menus::menu_button(ui, crate::rtl::widget(ui, crate::i18n::tr(&lang, "Automation & Content")), |ui| {
        popup(ui, rtl, 260.0, |ui| {
            automation_content_items(app, ui);
            ui.separator();
            submenu(ui, &lang, rtl, "AI Translation & Terminology", 260.0, |ui| ai_translate(app, ui, &lang, has_doc));
        });
    });
}

/// 5. View Menu: mode switcher, panel docks, theme and language selection.
fn view_menu(app: &mut DesignApp, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    let rtl = crate::i18n::is_rtl(&lang);
    crate::menus::menu_button(ui, crate::rtl::widget(ui, crate::i18n::tr(&lang, "View")), |ui| {
        popup(ui, rtl, 240.0, |ui| {
            let mode = studio_mode(ui.ctx());
            if checked_item(ui, crate::i18n::tr(&lang, "Publication Orchestrator"), mode == StudioMode::Orchestrator) {
                set_studio_mode(ui.ctx(), StudioMode::Orchestrator);
                ui.close();
            }
            if checked_item(ui, crate::i18n::tr(&lang, "Content Workbook"), mode == StudioMode::Workbook) {
                set_studio_mode(ui.ctx(), StudioMode::Workbook);
                ui.close();
            }
            if checked_item(ui, crate::i18n::tr(&lang, "Add-ons Maker"), mode == StudioMode::AddonMaker) {
                set_studio_mode(ui.ctx(), StudioMode::AddonMaker);
                ui.close();
            }
            if checked_item(ui, crate::i18n::tr(&lang, "DesignCraft Layout Studio"), mode == StudioMode::DesignCraft) {
                set_studio_mode(ui.ctx(), StudioMode::DesignCraft);
                ui.close();
            }
            ui.separator();

            let panels: Vec<crate::menus::Item> = ["window.pubgenPanel"].iter().map(|id| super::cmd_item(id, serde_json::Value::Null)).collect();
            super::bar::menu_column(app, ui, &[("Panels", panels)]);
            ui.separator();

            submenu(ui, &lang, rtl, "Language / Bahasa", 180.0, |ui| {
                let is_id = app.ui.language == "id";
                let is_en = app.ui.language.is_empty() || app.ui.language == "en";
                if checked_item(ui, crate::i18n::tr(&lang, "Bahasa Indonesia"), is_id) {
                    let _ = app.run("app.language", serde_json::json!({"lang": "id"}));
                    ui.close();
                }
                if checked_item(ui, crate::i18n::tr(&lang, "English"), is_en) {
                    let _ = app.run("app.language", serde_json::json!({"lang": ""}));
                    ui.close();
                }
            });

            submenu(ui, &lang, rtl, "Theme / Tema", 180.0, |ui| {
                for b in crate::theme::Brightness::ALL {
                    let is_active = app.ui.brightness == b;
                    let label = crate::i18n::tr(&lang, b.label()).to_owned();
                    if checked_item(ui, &label, is_active) {
                        let _ = app.run("window.brightness", serde_json::json!({"brightness": b.id()}));
                        ui.close();
                    }
                }
            });
        });
    });
}

/// 7. Shortcut Menu: quick access to export and project operations.
fn shortcut_menu(app: &mut DesignApp, ui: &mut egui::Ui) {
    let items: Vec<crate::menus::Item> =
        [("app.exportPdf", "{}"), ("pubgen.saveProject", "{}"), ("pubgen.openProject", "{}"), ("preflight.run", "{}"), ("app.packageDialog", "{}")]
            .iter()
            .map(|(id, params)| super::cmd_item(id, serde_json::from_str(params).unwrap_or_default()))
            .collect();
    let lang = app.ui.language.clone();
    crate::menus::menu_button(ui, crate::rtl::widget(ui, crate::i18n::tr(&lang, "Shortcut")), |ui| {
        super::bar::menu_column(app, ui, &[("Shortcut", items)]);
    });
}

/// 8. Help Menu: documentation, guidelines, and about dialog.
fn help_menu(app: &mut DesignApp, ui: &mut egui::Ui) {
    let tree = crate::menus::menu_tree();
    let Some((name, entries)) = tree.iter().find(|(n, _)| *n == "Help") else { return };
    let lang = app.ui.language.clone();
    let rtl = crate::i18n::is_rtl(&lang);
    crate::menus::menu_button(ui, crate::rtl::widget(ui, crate::i18n::tr(&lang, name)), |ui| {
        super::bar::menu_column(app, ui, &[(name, entries.to_vec())]);
        ui.separator();
        popup(ui, rtl, 240.0, |ui| about(ui, &lang));
    });
}

/// About PubGen… and the menu-bar toggle.
fn about(ui: &mut egui::Ui, lang: &str) {
    if item(ui, lang, "About PubGen…", true) {
        crate::dock::pubgen::with_state(ui.ctx(), |st| {
            st.show_about_dialog = true;
        });
        ui.close();
    }
    let pubgen_on = pubgen_menus_on(ui.ctx());
    let toggle_label = if pubgen_on { "Show DesignCraft Menus" } else { "Show PubGen Menus" };
    if item(ui, lang, toggle_label, true) {
        set_pubgen_menus_on(ui.ctx(), !pubgen_on);
        ui.close();
    }
}

/// The Popup layout every PubGen menu uses: right-to-left aware, at least `min_width` wide.
fn popup(ui: &mut egui::Ui, rtl: bool, min_width: f32, contents: impl FnOnce(&mut egui::Ui)) {
    if rtl {
        ui.set_max_width(320.0);
    }
    ui.with_layout(egui::Layout::top_down_justified(if rtl { egui::Align::Max } else { egui::Align::Min }), |ui| {
        ui.set_min_width(min_width);
        contents(ui);
    });
}

/// A menu row: label, enabled, clicked. A disabled row says why (the audit's P1-5).
fn item(ui: &mut egui::Ui, lang: &str, label: &str, enabled: bool) -> bool {
    let resp = ui.add_enabled(enabled, egui::Button::new(crate::rtl::widget(ui, crate::i18n::tr(lang, label))));
    let resp = if !enabled { resp.on_hover_text(crate::i18n::tr(lang, "Open a document first")) } else { resp };
    resp.clicked()
}

/// A toggle row drawn exactly like the host menus' `Item::Cmd` rows: `✓ label` when on, three leading
/// spaces when off, so every check column in the bar lines up and rows are buttons, not selectable
/// labels (the audit's P1-3).
fn checked_item(ui: &mut egui::Ui, label: &str, on: bool) -> bool {
    let text = if on { format!("✓ {label}") } else { format!("   {label}") };
    ui.add(egui::Button::new(crate::rtl::widget(ui, text))).clicked()
}

/// A submenu row that opens `contents`.
fn submenu(ui: &mut egui::Ui, lang: &str, rtl: bool, label: &str, min_width: f32, contents: impl FnOnce(&mut egui::Ui)) {
    crate::menus::menu_button(ui, crate::rtl::widget(ui, crate::i18n::tr(lang, label)), |ui| popup(ui, rtl, min_width, contents));
}

/// The generation pipeline: import/generate, compile, headers and the audit (one canonical home).
fn pipeline(app: &mut DesignApp, ui: &mut egui::Ui) {
    #[cfg(not(target_arch = "wasm32"))]
    let compiling = crate::dock::pubgen::with_state(ui.ctx(), |st| st.is_compiling);
    #[cfg(target_arch = "wasm32")]
    let compiling = false;
    let items: Vec<crate::menus::Item> = ["pubgen.generateFromExcel", "pubgen.compileProject", "pubgen.headerFooter", "pubgen.audit"]
        .iter()
        .map(|id| {
            let mut it = super::cmd_item(id, serde_json::Value::Null);
            if let crate::menus::Item::Cmd { label, id, .. } = &mut it {
                if id == "pubgen.compileProject" && compiling {
                    *label = format!("●  {label}");
                }
            }
            it
        })
        .collect();
    super::bar::menu_column(app, ui, &[("Publication", items)]);
}

/// Automation & Content: cover generator, vector chart, and TOC (one canonical home).
fn automation_content_items(app: &mut DesignApp, ui: &mut egui::Ui) {
    let covering = crate::dock::pubgen::with_state(ui.ctx(), |st| st.cover_job.is_some());
    let items: Vec<crate::menus::Item> = ["pubgen.publicationCover", "pubgen.vectorChart", "pubgen.tableOfContents"]
        .iter()
        .map(|id| {
            let mut it = super::cmd_item(id, serde_json::Value::Null);
            if let crate::menus::Item::Cmd { label, id, .. } = &mut it {
                if id == "pubgen.publicationCover" && covering {
                    *label = format!("●  {label}");
                }
            }
            it
        })
        .collect();
    super::bar::menu_column(app, ui, &[("Automation", items)]);
}

/// Manual content: CSV ingest, layout utilities, and the dual-language switch.
fn content(app: &mut DesignApp, ui: &mut egui::Ui, lang: &str) {
    submenu_items(app, ui, lang, "Manual Ingest & Tables", &["pubgen.pageFromCsv", "pubgen.tableFromCsv"]);
    submenu_items(app, ui, lang, "Page & Layout Utilities", &["pubgen.manageAddons", "pubgen.marginsDialog"]);
    ui.separator();
    let dual = [super::cmd_item("pubgen.dualLanguage", serde_json::Value::Null)];
    let mut pick = None;
    super::tree::menu_items(app, ui, &dual, "Publication Tools", &mut pick);
    if let Some(pick) = pick {
        pick.apply(app);
    }
}

/// Submenu for choosing built-in or custom publication profiles, customizing, and applying profile margins.
fn profiles_submenu(app: &mut DesignApp, ui: &mut egui::Ui, lang: &str, has_doc: bool) {
    let (active_id, custom) = crate::dock::pubgen::with_state(ui.ctx(), |st| (st.active_profile_id.clone(), st.profile_custom.clone()));
    for p in crate::dock::pubgen::profiles::all_profiles() {
        let is_active = active_id == p.id;
        if checked_item(ui, &p.name, is_active) {
            crate::dock::pubgen::with_state(ui.ctx(), |st| {
                st.apply_profile(p.clone(), true);
            });
            ui.close();
        }
    }
    if let Some(cust) = custom {
        let is_active = active_id == "custom";
        if checked_item(ui, &cust.name, is_active) {
            crate::dock::pubgen::with_state(ui.ctx(), |st| {
                st.apply_profile(cust.clone(), true);
            });
            ui.close();
        }
    }
    ui.separator();
    if item(ui, lang, "Customize Active Profile…", true) {
        crate::dock::pubgen::with_state(ui.ctx(), |st| {
            st.dialog_profile_customize_open = true;
        });
        ui.close();
    }
    if item(ui, lang, "Apply Profile Margins", has_doc) {
        let _ = crate::dock::pubgen::execute_set_page_margins(app);
        ui.close();
    }
}

/// A submenu whose rows are `UI_COMMANDS` ids: upstream rendering (gates, chords, checkmarks).
fn submenu_items(app: &mut DesignApp, ui: &mut egui::Ui, lang: &str, label: &str, ids: &[&str]) {
    let items: Vec<crate::menus::Item> = ids.iter().map(|id| super::cmd_item(id, serde_json::Value::Null)).collect();
    crate::menus::menu_button(ui, crate::rtl::widget(ui, crate::i18n::tr(lang, label)), |ui| {
        super::bar::menu_column(app, ui, &[(label, items)]);
    });
}

/// Submenu of AI translation actions for the current page.
fn ai_translate(app: &mut DesignApp, ui: &mut egui::Ui, lang: &str, has_doc: bool) {
    let backend_ready = crate::dock::pubgen::ai::backend_config_from_prefs(app).is_some();
    let is_bilingual = crate::dock::pubgen::with_state(ui.ctx(), |st| st.bilingual_output);
    let cur_page = app.session.active().and_then(|s| s.selection.page).or_else(|| crate::canvas::current_page(app));
    let review_target = cur_page.and_then(|p| crate::dock::pubgen::ai::detect_page_target(app, p));
    let table_target = cur_page.and_then(|p| crate::dock::pubgen::ai::detect_table_page_target(app, p));
    let is_review = review_target.is_some();
    let is_table = table_target.is_some();
    let can_page_ai = has_doc && (is_review || is_table) && backend_ready && is_bilingual;

    let page_label = if is_table {
        "Translate Table on this Page"
    } else if is_review {
        "Translate Review on this Page"
    } else {
        "Translate Selected Page"
    };
    if item(ui, lang, page_label, can_page_ai) {
        crate::dock::pubgen::with_state(ui.ctx(), |st| {
            crate::dock::pubgen::ai::execute_translate_selected_page(app, st, ui.ctx().clone());
        });
        ui.close();
    }

    let total_pages = app.session.active().map(|s| s.doc.page_count()).unwrap_or(0);
    // No bilingual gate here: the pages were already generated as dual-language columns, and the
    // scan itself decides whether any of them still owes a translation.
    let can_batch_reviews = has_doc && total_pages > 0 && backend_ready;
    if item(ui, lang, "Translate Review Pages", can_batch_reviews) {
        crate::dock::pubgen::with_state(ui.ctx(), |st| {
            crate::dock::pubgen::ai::execute_translate_untranslated_reviews(app, st, ui.ctx().clone());
        });
        ui.close();
    }

    let can_batch_tables = has_doc && total_pages > 0;
    if item(ui, lang, "Translate Table Pages…", can_batch_tables) {
        crate::dock::pubgen::with_state(ui.ctx(), |st| {
            st.show_table_range_popup = true;
        });
        ui.close();
    }

    ui.separator();
    if item(ui, lang, "Setup…", true) {
        crate::dock::pubgen::with_state(ui.ctx(), |st| {
            st.ai_dialog = Some(crate::dock::pubgen::ai::AiSetupDialog::open(app, st));
        });
        ui.close();
    }
}

/// Renders the Orchestrator menu bar using the craft UI framework (`MenuBar` / `MenuTitle` / `MenuItem`),
/// matching DesignCraft's borderless title-bar menu styling. Returns `false` when DesignCraft's menu bar should be drawn.
pub fn framework_menu_bar(app: &mut DesignApp, ui: &mut egui::Ui) -> bool {
    if !pubgen_menus_on(ui.ctx()) {
        return false;
    }
    framework::show(app, ui);
    true
}

mod framework {
    use super::{StudioMode, is_workbook_mode, pubgen_menus_on, set_pubgen_menus_on, set_studio_mode, studio_mode};
    use crate::DesignApp;
    use crate::menus::{self, Item};
    use craft_ui_widgets::contract::{Props as _, Show as _};
    use craft_ui_widgets::display::Divider;
    use craft_ui_widgets::menu::{Menu, MenuBar, MenuItem, MenuTitle};
    use std::cell::RefCell;

    enum Ask {
        Cmd(String, serde_json::Value),
        SetMode(StudioMode),
        SetPubgenMenus(bool),
        NewWorkbookSheet(pubgen_core::SheetKind),
        SyncWorkbookToCards,
        ApplyProfile(Box<crate::dock::pubgen::PubgenProfile>),
        CustomizeProfile,
        ApplyProfileMargins,
        TranslateSelectedPage,
        TranslateReviewPages,
        TranslateTablePages,
        AiSetup,
        ShowAbout,
    }

    type Asks<'a> = &'a RefCell<Vec<Ask>>;

    fn cmd_rows(app: &DesignApp, ui: &mut egui::Ui, items: &[Item], path: &str, asks: Asks<'_>) {
        let lang = &app.ui.language;
        for (i, it) in items.iter().enumerate() {
            match it {
                Item::Sep => {
                    if menus::has_shown_item(app, &items[i + 1..]) {
                        Divider::horizontal().show(ui);
                    }
                }
                Item::Sub(name, children) => {
                    let sub = format!("{path}/{name}");
                    let shown = crate::i18n::tr(lang, name).to_owned();
                    let _ = Menu::submenu_row(ui, shown, |ui, _| {
                        cmd_rows(app, ui, children, &sub, asks);
                    });
                }
                Item::Cmd { id, .. } if !menus::shown(app, id) => {}
                Item::Cmd { label, id, params, .. } => {
                    let mut row = MenuItem::new(crate::i18n::tr(lang, label).to_owned())
                        .id_salt(("pg_cmd", path.to_owned(), i))
                        .enabled(menus::menu_enabled(app, id));
                    if let Some(on) = menus::checked(app, id, params) {
                        row = row.check(on);
                    }
                    if let Some(sc) = menus::shortcut_label(app, id, params) {
                        row = row.shortcut(sc);
                    }
                    if row.show(ui).ran {
                        asks.borrow_mut().push(Ask::Cmd(id.clone(), params.clone()));
                    }
                }
            }
        }
    }

    fn cmd_ids(app: &DesignApp, ui: &mut egui::Ui, ids: &[&str], path: &str, asks: Asks<'_>) {
        let items: Vec<Item> = ids.iter().map(|id| crate::menus::cmd_item(id, serde_json::Value::Null)).collect();
        cmd_rows(app, ui, &items, path, asks);
    }

    fn cmd_submenu(app: &DesignApp, ui: &mut egui::Ui, lang: &str, label: &str, ids: &[&str], asks: Asks<'_>) {
        let shown = crate::i18n::tr(lang, label).to_owned();
        let path = format!("pubgen/{label}");
        let _ = Menu::submenu_row(ui, shown, |ui, _| {
            cmd_ids(app, ui, ids, &path, asks);
        });
    }

    fn action_item(
        ui: &mut egui::Ui,
        lang: &str,
        id_salt: impl std::hash::Hash + std::fmt::Debug,
        label: &str,
        enabled: bool,
        checked: Option<bool>,
    ) -> bool {
        let mut row = MenuItem::new(crate::i18n::tr(lang, label).to_owned()).id_salt(id_salt).enabled(enabled);
        if let Some(on) = checked {
            row = row.check(on);
        }
        row.show(ui).ran
    }

    fn profiles_submenu(ui: &mut egui::Ui, lang: &str, has_doc: bool, asks: Asks<'_>) {
        let (active_id, custom) = crate::dock::pubgen::with_state(ui.ctx(), |st| (st.active_profile_id.clone(), st.profile_custom.clone()));
        for p in crate::dock::pubgen::profiles::all_profiles() {
            let is_active = active_id == p.id;
            if MenuItem::new(p.name.clone()).id_salt(("pg_prof", p.id.clone())).check(is_active).show(ui).ran {
                asks.borrow_mut().push(Ask::ApplyProfile(Box::new(p)));
            }
        }
        if let Some(cust) = custom {
            let is_active = active_id == "custom";
            if MenuItem::new(cust.name.clone()).id_salt("pg_prof_custom").check(is_active).show(ui).ran {
                asks.borrow_mut().push(Ask::ApplyProfile(Box::new(cust)));
            }
        }
        Divider::horizontal().show(ui);
        if action_item(ui, lang, "pg_prof_customize", "Customize Active Profile…", true, None) {
            asks.borrow_mut().push(Ask::CustomizeProfile);
        }
        if action_item(ui, lang, "pg_prof_margins", "Apply Profile Margins", has_doc, None) {
            asks.borrow_mut().push(Ask::ApplyProfileMargins);
        }
    }

    fn ai_translate_submenu(app: &DesignApp, ui: &mut egui::Ui, lang: &str, has_doc: bool, asks: Asks<'_>) {
        let backend_ready = crate::dock::pubgen::ai::backend_config_from_prefs(app).is_some();
        let is_bilingual = crate::dock::pubgen::with_state(ui.ctx(), |st| st.bilingual_output);
        let cur_page = app.session.active().and_then(|s| s.selection.page).or_else(|| crate::canvas::current_page(app));
        let is_review = cur_page.and_then(|p| crate::dock::pubgen::ai::detect_page_target(app, p)).is_some();
        let is_table = cur_page.and_then(|p| crate::dock::pubgen::ai::detect_table_page_target(app, p)).is_some();
        let can_page_ai = has_doc && (is_review || is_table) && backend_ready && is_bilingual;
        let page_label = if is_table {
            "Translate Table on this Page"
        } else if is_review {
            "Translate Review on this Page"
        } else {
            "Translate Selected Page"
        };
        if action_item(ui, lang, "pg_ai_page", page_label, can_page_ai, None) {
            asks.borrow_mut().push(Ask::TranslateSelectedPage);
        }
        let total_pages = app.session.active().map(|s| s.doc.page_count()).unwrap_or(0);
        let can_batch_reviews = has_doc && total_pages > 0 && backend_ready;
        if action_item(ui, lang, "pg_ai_reviews", "Translate Review Pages", can_batch_reviews, None) {
            asks.borrow_mut().push(Ask::TranslateReviewPages);
        }
        if action_item(ui, lang, "pg_ai_tables", "Translate Table Pages…", has_doc && total_pages > 0, None) {
            asks.borrow_mut().push(Ask::TranslateTablePages);
        }
        Divider::horizontal().show(ui);
        if action_item(ui, lang, "pg_ai_setup", "Setup…", true, None) {
            asks.borrow_mut().push(Ask::AiSetup);
        }
    }

    pub(super) fn show(app: &mut DesignApp, ui: &mut egui::Ui) {
        let lang = app.ui.language.clone();
        let has_doc = app.session.active().is_some();
        let asks: RefCell<Vec<Ask>> = RefCell::new(Vec::new());
        let app_ref: &DesignApp = app;
        let tr = |s: &str| crate::i18n::tr(&lang, s).to_owned();

        let covering = crate::dock::pubgen::with_state(ui.ctx(), |st| st.cover_job.is_some());
        #[cfg(not(target_arch = "wasm32"))]
        let compiling = crate::dock::pubgen::with_state(ui.ctx(), |st| st.is_compiling);
        #[cfg(target_arch = "wasm32")]
        let compiling = false;

        let titles = vec![
            MenuTitle::new(tr("File"), |ui| {
                cmd_ids(
                    app_ref,
                    ui,
                    &[
                        "pubgen.newProject",
                        "pubgen.openProject",
                        "pubgen.saveProject",
                        "pubgen.saveProjectAs",
                        "pubgen.importXlsx",
                        "pubgen.exportXlsx",
                    ],
                    "pg/file",
                    &asks,
                );
                Divider::horizontal().show(ui);
                cmd_ids(app_ref, ui, &["app.openDialog"], "pg/file/tmpl", &asks);
                Divider::horizontal().show(ui);
                cmd_ids(app_ref, ui, &["app.exportPdf"], "pg/file/pdf", &asks);
                Divider::horizontal().show(ui);
                cmd_ids(app_ref, ui, &["app.quit"], "pg/file/quit", &asks);
            }),
            MenuTitle::new(tr("Publication"), |ui| {
                let items: Vec<Item> = ["pubgen.generateFromExcel", "pubgen.compileProject", "pubgen.headerFooter", "pubgen.audit"]
                    .iter()
                    .map(|id| {
                        let mut it = crate::menus::cmd_item(id, serde_json::Value::Null);
                        if let Item::Cmd { label, id, .. } = &mut it {
                            if id == "pubgen.compileProject" && compiling {
                                *label = format!("●  {label}");
                            }
                        }
                        it
                    })
                    .collect();
                cmd_rows(app_ref, ui, &items, "pg/publication", &asks);
                Divider::horizontal().show(ui);
                let _ = Menu::submenu_row(ui, tr("Publication Profiles"), |ui, _| {
                    profiles_submenu(ui, &lang, has_doc, &asks);
                });
            }),
            MenuTitle::new(tr("Publication Tools"), |ui| {
                cmd_submenu(app_ref, ui, &lang, "Manual Ingest & Tables", &["pubgen.pageFromCsv", "pubgen.tableFromCsv"], &asks);
                cmd_submenu(app_ref, ui, &lang, "Page & Layout Utilities", &["pubgen.manageAddons", "pubgen.marginsDialog"], &asks);
                Divider::horizontal().show(ui);
                cmd_ids(app_ref, ui, &["pubgen.dualLanguage"], "pg/tools/dual", &asks);
            }),
            MenuTitle::new(tr("Automation & Content"), |ui| {
                let auto_items: Vec<Item> = ["pubgen.publicationCover", "pubgen.vectorChart", "pubgen.tableOfContents"]
                    .iter()
                    .map(|id| {
                        let mut it = crate::menus::cmd_item(id, serde_json::Value::Null);
                        if let Item::Cmd { label, id, .. } = &mut it {
                            if id == "pubgen.publicationCover" && covering {
                                *label = format!("●  {label}");
                            }
                        }
                        it
                    })
                    .collect();
                cmd_rows(app_ref, ui, &auto_items, "pg/auto", &asks);
                Divider::horizontal().show(ui);
                let _ = Menu::submenu_row(ui, tr("AI Translation & Terminology"), |ui, _| {
                    ai_translate_submenu(app_ref, ui, &lang, has_doc, &asks);
                });
            }),
            MenuTitle::new(tr("Workbook"), |ui| {
                let wb_active = is_workbook_mode(ui.ctx());
                if action_item(ui, &lang, "pg_wb_open", "Open Content Workbook", true, Some(wb_active)) {
                    asks.borrow_mut().push(Ask::SetMode(StudioMode::Workbook));
                }
                Divider::horizontal().show(ui);
                if action_item(ui, &lang, "pg_wb_table", "New Table Sheet", true, None) {
                    asks.borrow_mut().push(Ask::NewWorkbookSheet(pubgen_core::SheetKind::Table));
                }
                if action_item(ui, &lang, "pg_wb_chart", "New Chart Sheet", true, None) {
                    asks.borrow_mut().push(Ask::NewWorkbookSheet(pubgen_core::SheetKind::Chart));
                }
                if action_item(ui, &lang, "pg_wb_rich", "New Rich Document (WYSIWYG)", true, None) {
                    asks.borrow_mut().push(Ask::NewWorkbookSheet(pubgen_core::SheetKind::RichDoc));
                }
                if action_item(ui, &lang, "pg_wb_cover", "Cover & Metadata Sheet", true, None) {
                    asks.borrow_mut().push(Ask::NewWorkbookSheet(pubgen_core::SheetKind::CoverMeta));
                }
                Divider::horizontal().show(ui);
                if action_item(ui, &lang, "pg_wb_sync", "Sync Workbook to Cards", true, None) {
                    asks.borrow_mut().push(Ask::SyncWorkbookToCards);
                }
            }),
            MenuTitle::new(tr("View"), |ui| {
                let mode = studio_mode(ui.ctx());
                if action_item(ui, &lang, "pg_view_orch", "Publication Orchestrator", true, Some(mode == StudioMode::Orchestrator)) {
                    asks.borrow_mut().push(Ask::SetMode(StudioMode::Orchestrator));
                }
                if action_item(ui, &lang, "pg_view_wb", "Content Workbook", true, Some(mode == StudioMode::Workbook)) {
                    asks.borrow_mut().push(Ask::SetMode(StudioMode::Workbook));
                }
                if action_item(ui, &lang, "pg_view_addon_maker", "Add-ons Maker", true, Some(mode == StudioMode::AddonMaker)) {
                    asks.borrow_mut().push(Ask::SetMode(StudioMode::AddonMaker));
                }
                if action_item(ui, &lang, "pg_view_dc", "DesignCraft Layout Studio", true, Some(mode == StudioMode::DesignCraft)) {
                    asks.borrow_mut().push(Ask::SetMode(StudioMode::DesignCraft));
                }
                Divider::horizontal().show(ui);
                cmd_ids(app_ref, ui, &["window.pubgenPanel"], "pg/view/panels", &asks);
                Divider::horizontal().show(ui);
                let _ = Menu::submenu_row(ui, tr("Language / Bahasa"), |ui, _| {
                    let is_id = app_ref.ui.language == "id";
                    let is_en = app_ref.ui.language.is_empty() || app_ref.ui.language == "en";
                    if action_item(ui, &lang, "pg_lang_id", "Bahasa Indonesia", true, Some(is_id)) {
                        asks.borrow_mut().push(Ask::Cmd("app.language".into(), serde_json::json!({"lang": "id"})));
                    }
                    if action_item(ui, &lang, "pg_lang_en", "English", true, Some(is_en)) {
                        asks.borrow_mut().push(Ask::Cmd("app.language".into(), serde_json::json!({"lang": ""})));
                    }
                });
                let _ = Menu::submenu_row(ui, tr("Theme / Tema"), |ui, _| {
                    for b in crate::theme::Brightness::ALL {
                        let is_active = app_ref.ui.brightness == b;
                        if action_item(ui, &lang, ("pg_theme", b.id()), b.label(), true, Some(is_active)) {
                            asks.borrow_mut().push(Ask::Cmd("window.brightness".into(), serde_json::json!({"brightness": b.id()})));
                        }
                    }
                });
            }),
            MenuTitle::new(tr("Shortcut"), |ui| {
                cmd_ids(
                    app_ref,
                    ui,
                    &["app.exportPdf", "pubgen.saveProject", "pubgen.openProject", "preflight.run", "app.packageDialog"],
                    "pg/shortcut",
                    &asks,
                );
            }),
            MenuTitle::new(tr("Help"), |ui| {
                if let Some((name, entries)) = menus::menu_tree().iter().find(|(n, _)| *n == "Help") {
                    cmd_rows(app_ref, ui, entries, name, &asks);
                    Divider::horizontal().show(ui);
                }
                if action_item(ui, &lang, "pg_about", "About PubGen…", true, None) {
                    asks.borrow_mut().push(Ask::ShowAbout);
                }
                let pubgen_on = pubgen_menus_on(ui.ctx());
                let toggle_label = if pubgen_on { "Show DesignCraft Menus" } else { "Show PubGen Menus" };
                if action_item(ui, &lang, "pg_toggle_menus", toggle_label, true, None) {
                    asks.borrow_mut().push(Ask::SetPubgenMenus(!pubgen_on));
                }
            }),
        ];

        MenuBar::new(tr("Menu"), titles).show(ui);

        for ask in asks.into_inner() {
            match ask {
                Ask::Cmd(id, params) => menus::activate(app, &id, &params),
                Ask::SetMode(mode) => set_studio_mode(ui.ctx(), mode),
                Ask::SetPubgenMenus(on) => set_pubgen_menus_on(ui.ctx(), on),
                Ask::NewWorkbookSheet(kind) => crate::dock::pubgen::workbook::create_sheet_and_open(ui.ctx(), kind),
                Ask::SyncWorkbookToCards => {
                    let _ = crate::dock::pubgen::workbook::sync_workbook_to_workspace_cards(ui.ctx());
                }
                Ask::ApplyProfile(p) => crate::dock::pubgen::with_state(ui.ctx(), |st| st.apply_profile(*p, true)),
                Ask::CustomizeProfile => crate::dock::pubgen::with_state(ui.ctx(), |st| st.dialog_profile_customize_open = true),
                Ask::ApplyProfileMargins => {
                    let _ = crate::dock::pubgen::execute_set_page_margins(app);
                }
                Ask::TranslateSelectedPage => crate::dock::pubgen::with_state(ui.ctx(), |st| {
                    crate::dock::pubgen::ai::execute_translate_selected_page(app, st, ui.ctx().clone());
                }),
                Ask::TranslateReviewPages => crate::dock::pubgen::with_state(ui.ctx(), |st| {
                    crate::dock::pubgen::ai::execute_translate_untranslated_reviews(app, st, ui.ctx().clone());
                }),
                Ask::TranslateTablePages => crate::dock::pubgen::with_state(ui.ctx(), |st| st.show_table_range_popup = true),
                Ask::AiSetup => crate::dock::pubgen::with_state(ui.ctx(), |st| {
                    st.ai_dialog = Some(crate::dock::pubgen::ai::AiSetupDialog::open(app, st));
                }),
                Ask::ShowAbout => crate::dock::pubgen::with_state(ui.ctx(), |st| st.show_about_dialog = true),
            }
        }
    }
}

/// The PubGen menu of the DesignCraft menu bar: every PubGen action in one menu.
pub fn pubgen_menu(app: &mut DesignApp, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    let rtl = crate::i18n::is_rtl(&lang);
    crate::menus::menu_button(ui, crate::rtl::widget(ui, "PubGen"), |ui| {
        popup(ui, rtl, 260.0, |ui| pubgen_menu_body(app, ui));
    });
}

/// The rows inside the PubGen menu (shared by the legacy menu button and `MenuBar`).
pub(super) fn pubgen_menu_body(app: &mut DesignApp, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    let rtl = crate::i18n::is_rtl(&lang);
    let has_doc = app.session.active().is_some();
    pipeline(app, ui);
    ui.separator();
    content(app, ui, &lang);
    ui.separator();
    automation_content_items(app, ui);
    ui.separator();
    submenu(ui, &lang, rtl, "AI Translation & Terminology", 260.0, |ui| ai_translate(app, ui, &lang, has_doc));
    ui.separator();
    about(ui, &lang);
}

#[cfg(test)]
mod tests {

    use super::*;

    fn frame(ctx: &egui::Context, app: &mut DesignApp, size: egui::Vec2, events: Vec<egui::Event>) -> Vec<String> {
        // Changing the menu set discards a pass to re-lay-out the bar; the discarded pass has no

        // shapes, so draw until a pass with shapes comes back.

        let mut texts = Vec::new();

        for _ in 0..3 {
            let time = ctx.cumulative_pass_nr() as f64 / 60.0;

            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),

                time: Some(time),

                events: if texts.is_empty() { events.clone() } else { Vec::new() },

                ..Default::default()
            };

            let mut output = ctx.run_ui(input, |ui| {
                // The real entry point: `menu_bar` here would be this module's own wrapper.

                egui::MenuBar::new().ui(ui, |ui| crate::menus::menu_bar(app, ui));
            });

            output.textures_delta.clear();

            texts = collect_texts(&output.shapes);

            if !texts.is_empty() {
                break;
            }
        }

        texts
    }

    fn collect_texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
        fn collect(shape: &egui::Shape, out: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(t) => out.push(t.galley.job.text.clone()),

                egui::Shape::Vec(shapes) => {
                    for s in shapes {
                        collect(s, out);
                    }
                }

                _ => {}
            }
        }

        let mut texts = Vec::new();

        for clipped in shapes {
            collect(&clipped.shape, &mut texts);
        }

        texts
    }

    fn app() -> DesignApp {
        DesignApp::new(designcraft_engine::Session::new(), Default::default())
    }

    #[test]

    fn pubgen_bar_keeps_the_host_menus_and_adds_the_pubgen_ones() {
        let ctx = egui::Context::default();

        set_pubgen_menus_on(&ctx, true);

        crate::theme::install_fonts(&ctx, "en");

        let mut app = app();

        let texts = frame(&ctx, &mut app, egui::vec2(1920.0, 200.0), Vec::new());

        let order = ["File", "Publication", "Publication Tools", "Automation & Content", "View", "Shortcut", "Help"];

        let positions: Vec<Option<usize>> = order.iter().map(|m| texts.iter().rposition(|t| t == m)).collect();

        assert_eq!(texts.iter().filter(|t| *t == "DesignCraft").count(), 1, "DesignCraft only appears as the mode switcher pill: {texts:?}");

        for (i, top) in order.iter().enumerate() {
            assert!(positions[i].is_some(), "missing {top} in {texts:?}");
        }

        for (i, pair) in order.windows(2).enumerate() {
            assert!(positions[i] < positions[i + 1], "{} must come before {}: {:?}", pair[0], pair[1], positions);
        }
    }

    #[test]

    fn toggling_brings_designcrafts_menus_back_and_pubgens_away() {
        let ctx = egui::Context::default();

        set_pubgen_menus_on(&ctx, true);

        crate::theme::install_fonts(&ctx, "en");

        let mut app = app();

        let texts = frame(&ctx, &mut app, egui::vec2(1600.0, 200.0), Vec::new());

        let publication = texts.iter().position(|t| t == "Publication").expect("PubGen bar");

        assert!(publication < texts.iter().position(|t| t == "Help").expect("Help"), "Publication comes before Help");

        set_pubgen_menus_on(&ctx, false);

        assert!(!pubgen_menus_on(&ctx));

        let texts = frame(&ctx, &mut app, egui::vec2(1600.0, 200.0), Vec::new());

        assert!(texts.iter().any(|t| t == "Edit"), "DesignCraft's Edit menu is back: {texts:?}");

        assert!(!texts.iter().any(|t| t == "Publication"), "PubGen's menus are gone: {texts:?}");

        let pubgen = texts.iter().position(|t| t == "PubGen").expect("the PubGen menu stays reachable");

        assert!(pubgen < texts.iter().position(|t| t == "Help").expect("Help"));

        set_pubgen_menus_on(&ctx, true);

        let texts = frame(&ctx, &mut app, egui::vec2(1920.0, 200.0), Vec::new());

        assert!(texts.iter().any(|t| t == "Publication"), "PubGen's menus are back: {texts:?}");

        assert!(!texts.iter().any(|t| t == "Edit"), "DesignCraft's Edit menu is replaced in Orchestrator mode: {texts:?}");

        assert!(!texts.iter().any(|t| t == "PubGen"), "the fallback Pubgen menu hides while its own bar shows: {texts:?}");
    }

    #[test]

    fn every_pubgen_action_renders() {
        let ctx = egui::Context::default();

        crate::theme::install_fonts(&ctx, "en");

        let mut app = app();

        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };

        let mut output = ctx.run_ui(input, |ui| {
            egui::MenuBar::new().ui(ui, |ui| pubgen_menu(&mut app, ui));
        });

        output.textures_delta.clear();

        let texts = collect_texts(&output.shapes);

        assert!(texts.iter().any(|t| t == "PubGen"), "the menu button is drawn: {texts:?}");
    }

    /// The Publication menu's rows, drawn like the popup draws them (the popup itself needs a
    /// click; the contents function is what the click opens).
    fn publication_rows(app: &mut DesignApp, ctx: &egui::Context) -> Vec<String> {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };

        let mut output = ctx.run_ui(input, |ui| {
            pipeline(app, ui);
        });

        output.textures_delta.clear();

        collect_texts(&output.shapes)
    }

    /// One action, one route: the Publication menu is the compile pipeline only — no duplicate
/// cover/chart/TOC/profile-customize rows (those live in Automation & Content / Publication Profiles).
    #[test]
    fn publication_menu_is_exactly_the_pipeline() {
        let ctx = egui::Context::default();

        crate::theme::install_fonts(&ctx, "en");

        let mut app = app();

        let rows = publication_rows(&mut app, &ctx);

        let excel = rows.iter().filter(|t| t.contains("Excel") || t.contains("XLSX")).count();

        assert_eq!(excel, 1, "one manifest import route only: {rows:?}");

        for forbidden in ["Compile Wizard", "Publication Cover", "Vector Chart", "Table of Contents", "Publication Profile", "About"] {
            assert!(!rows.iter().any(|t| t.contains(forbidden)), "{forbidden} must not appear in Publication pipeline: {rows:?}");
        }
    }

    /// Toggle rows line up in the host menus' check column: "✓ label" when on, three leading spaces
    /// when off — not the two-space "✓  " prefix the View menu used to hand-roll (the audit's P1-3).
    #[test]
    fn checked_rows_use_the_host_check_column() {
        let ctx = egui::Context::default();

        crate::theme::install_fonts(&ctx, "en");

        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };

        let mut output = ctx.run_ui(input, |ui| {
            checked_item(ui, "Publication Orchestrator", true);

            checked_item(ui, "DesignCraft Layout Studio", false);
        });

        output.textures_delta.clear();

        let rows = collect_texts(&output.shapes);

        assert!(rows.iter().any(|t| t == "✓ Publication Orchestrator"), "{rows:?}");

        assert!(rows.iter().any(|t| t == "   DesignCraft Layout Studio"), "{rows:?}");
    }

    /// The File menu's rows, drawn like the popup draws them.
    fn file_rows(app: &mut DesignApp, ctx: &egui::Context) -> Vec<String> {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };

        let mut output = ctx.run_ui(input, |ui| {
            file_actions(app, ui);
        });

        output.textures_delta.clear();

        collect_texts(&output.shapes)
    }

    /// Open/Save/Save As live in File only: the Publication menu must not repeat them.
    #[test]
    fn publication_package_file_actions_live_in_the_file_menu_only() {
        let ctx = egui::Context::default();

        crate::theme::install_fonts(&ctx, "en");

        let mut app = app();

        let publication = publication_rows(&mut app, &ctx);

        assert!(!publication.iter().any(|t| t.contains("Open Publication")), "Open is in File: {publication:?}");

        assert!(!publication.iter().any(|t| t.contains("Save Publication")), "Save is in File: {publication:?}");

        let rows = file_rows(&mut app, &ctx);

        let open = rows.iter().position(|t| t.contains("Open Publication")).expect("Open row: {rows:?}");

        let save = rows.iter().position(|t| t.contains("Save Publication (")).expect("Save row: {rows:?}");

        let save_as = rows.iter().position(|t| t.contains("Save Publication As")).expect("Save As row: {rows:?}");

        assert!(open < save && save < save_as, "Save follows Open: {rows:?}");

        assert!(rows.iter().any(|t| t.contains(".pubgen")), "file actions name the .pubgen package: {rows:?}");
    }

    /// Help carries About PubGen… and the menu-bar toggle — the one place both live.

    #[test]

    fn help_menu_ends_with_about_and_the_bar_toggle() {
        let ctx = egui::Context::default();

        crate::theme::install_fonts(&ctx, "en");

        let app = app();

        let lang = app.ui.language.clone();

        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };

        let mut output = ctx.run_ui(input, |ui| about(ui, &lang));

        output.textures_delta.clear();

        let texts = collect_texts(&output.shapes);

        assert!(texts.iter().any(|t| t.contains("About PubGen")), "{texts:?}");

        assert!(texts.iter().any(|t| t.contains("DesignCraft Menus") || t.contains("PubGen Menus")), "{texts:?}");
    }

    /// The dual-language toggle is an upstream `Item::Cmd` row: its checkmark comes from
    /// `menus::state::checked` (rendered as a `craft_ui::MenuItem` check mark), not a hand-drawn prefix.
    #[test]
    fn the_dual_language_toggle_draws_an_upstream_checkmark() {
        let ctx = egui::Context::default();

        crate::theme::install_fonts(&ctx, "en");

        let mut app = app();

        app.egui_ctx = Some(ctx.clone());

        let render_content = |app: &mut DesignApp| {
            let lang = app.ui.language.clone();

            let input =
                egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };

            let mut output = ctx.run_ui(input, |ui| content(app, ui, &lang));

            output.textures_delta.clear();

            (collect_texts(&output.shapes), output.shapes.len())
        };

        assert_eq!(crate::menus::checked(&app, "pubgen.dualLanguage", &serde_json::Value::Null), Some(true));
        let (texts_on, shapes_on) = render_content(&mut app);
        assert!(texts_on.iter().any(|t| t.contains("Dual Language Mode") && !t.contains("✓")), "upstream MenuItem row: {texts_on:?}");

        crate::dock::pubgen::with_state(&ctx, |st| {
            st.bilingual_output = false;
        });

        assert_eq!(crate::menus::checked(&app, "pubgen.dualLanguage", &serde_json::Value::Null), Some(false));
        let (texts_off, shapes_off) = render_content(&mut app);
        assert!(texts_off.iter().any(|t| t.contains("Dual Language Mode") && !t.contains("✓")), "single after the toggle: {texts_off:?}");
        assert!(shapes_on > shapes_off, "checked row draws an extra checkmark shape ({shapes_on} > {shapes_off})");
    }

    /// Picking the BPS BRS profile turns dual-language off, so the menu row loses its checkmark.

    #[test]

    fn applying_the_brs_profile_unchecks_the_dual_language_row() {
        let ctx = egui::Context::default();

        crate::theme::install_fonts(&ctx, "en");

        let mut app = app();

        app.egui_ctx = Some(ctx.clone());

        crate::dock::pubgen::with_state(&ctx, |st| st.bilingual_output = true);

        let render_content = |app: &mut DesignApp| {
            let lang = app.ui.language.clone();

            let input =
                egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };

            let mut output = ctx.run_ui(input, |ui| content(app, ui, &lang));

            output.textures_delta.clear();

            (collect_texts(&output.shapes), output.shapes.len())
        };

        assert_eq!(crate::menus::checked(&app, "pubgen.dualLanguage", &serde_json::Value::Null), Some(true), "seeded bilingual: checked");
        let (texts_on, shapes_on) = render_content(&mut app);
        assert!(texts_on.iter().any(|t| t.contains("Dual Language Mode")), "{texts_on:?}");

        let _ = crate::menus::run::run_ui(&mut app, "pubgen.selectProfile", &serde_json::json!({"id": "bps_brs"}));

        let is_bilingual = crate::dock::pubgen::with_state(&ctx, |st| st.bilingual_output);

        assert!(!is_bilingual, "BRS profile is single-language");
        assert_eq!(
            crate::menus::checked(&app, "pubgen.dualLanguage", &serde_json::Value::Null),
            Some(false),
            "dual-language row is unchecked after the BRS profile"
        );
        let (texts_off, shapes_off) = render_content(&mut app);
        assert!(texts_off.iter().any(|t| t.contains("Dual Language Mode")), "{texts_off:?}");
        assert!(shapes_on > shapes_off, "unchecked row drops the checkmark shape ({shapes_on} > {shapes_off})");
    }

    /// A row whose background job runs carries a ● marker (the audit's P1-6).

    #[test]

    fn a_running_job_marks_its_publication_row() {
        let ctx = egui::Context::default();

        crate::theme::install_fonts(&ctx, "en");

        let mut app = app();

        app.egui_ctx = Some(ctx.clone());

        assert!(!publication_rows(&mut app, &ctx).iter().any(|t| t.starts_with('●')), "idle: no dot");

        crate::dock::pubgen::with_state(&ctx, |st| {
            st.is_compiling = true;
        });

        let rows = publication_rows(&mut app, &ctx);

        let marked: Vec<_> = rows.iter().filter(|t| t.starts_with('●')).collect();

        assert_eq!(marked.len(), 1, "exactly the compiling row: {rows:?}");

        assert!(marked[0].contains("Compile Publication"), "{marked:?}");
    }

    /// Pillar 7: Publication Profile is accessible in the pipeline and via UI commands.

    #[test]

    fn publication_profile_accessible_from_publication_menu() {
        let ctx = egui::Context::default();

        crate::theme::install_fonts(&ctx, "en");

        let mut app = app();

        app.egui_ctx = Some(ctx.clone());

        // Profile customization is reached via the Publication Profiles submenu (not a duplicate pipeline row).
        let rows = publication_rows(&mut app, &ctx);
        assert!(!rows.iter().any(|t| t.contains("Publication Profile")), "profile customize is not duplicated in the pipeline: {rows:?}");

        // Test running pubgen.profileCustomize UI command

        let _ = crate::menus::run::run_ui(&mut app, "pubgen.profileCustomize", &serde_json::json!({}));

        let is_open = crate::dock::pubgen::with_state(&ctx, |st| st.dialog_profile_customize_open);

        assert!(is_open, "dialog_profile_customize_open set by UI command");

        // Test running pubgen.selectProfile UI command

        let _ = crate::menus::run::run_ui(&mut app, "pubgen.selectProfile", &serde_json::json!({"id": "bps_brs"}));

        let active_id = crate::dock::pubgen::with_state(&ctx, |st| st.active_profile_id.clone());

        assert_eq!(active_id, "bps_brs", "active profile changed to bps_brs");

        // Test profiles_submenu renders

        let lang = app.ui.language.clone();

        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };

        let mut output = ctx.run_ui(input, |ui| profiles_submenu(&mut app, ui, &lang, false));

        output.textures_delta.clear();

        let sub_texts = collect_texts(&output.shapes);

        assert!(sub_texts.iter().any(|t| t.contains("Berita Resmi Statistik")), "profiles submenu lists BRS: {sub_texts:?}");

        assert!(sub_texts.iter().any(|t| t.contains("Laporan Tahunan Korporat")), "profiles submenu lists Corporate: {sub_texts:?}");
    }
}
