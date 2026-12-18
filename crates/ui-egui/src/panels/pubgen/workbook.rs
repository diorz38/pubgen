//! Native Content Workbook Studio (separate from Publication Cards).
//!
//! Replaces external `.xlsx` workbooks and `.rtf` files with an integrated, sheet-centric
//! authoring workspace:
//! - **Table Sheets** (`SheetKind::Table`): multi-level header grouping, TSV paste from
//!   Excel/Calc/Sheets, CSV import, editable data grid, and `Sumber`/`Catatan` notes.
//! - **Chart Sheets** (`SheetKind::Chart`): archetype selector, categories, and multi-series grid.
//! - **Cover & Metadata Sheet** (`SheetKind::CoverMeta`): XLSX-style key-value metadata table.
//! - **WYSIWYG Rich Document Sheets** (`SheetKind::RichDoc`): true print-fidelity WYSIWYG editor
//!   powered directly by DesignCraft's own `Document` + `Story` + `compose` + `render` + `TypeTool`
//!   canvas, with a word-processor formatting bar (`Body`, `Heading 1`, `Heading 2`, `Heading 3`,
//!   Bold/Italic/Underline, font size, alignment, bullet/numbered lists, page breaks, and ID/EN toggle).

use std::sync::Arc;

use designcraft_doc::build::NewDocument;
use designcraft_doc::{Align, CharAttrs, Document, ExportTag, Margins, ParaAttrs, ParaFormat, ParagraphStyle, SpreadRef, StoryId};
use designcraft_engine::DocState;
use designcraft_geom::Rect;
use egui::{Align as EAlign, Color32, CornerRadius, FontId, Key, Layout, Margin, RichText, ScrollArea, Stroke, Ui};
use pubgen_core::workbook::sanitize_sheet_id;
use pubgen_core::{ColumnNode, FragmentDoc, SheetKind, TableData, TableNoteItem, Workbook, WorkbookSheet, fragment_to_rtf, starter_story};
use serde_json::json;

use crate::DesignApp;
use crate::dock::pubgen::workspace::{CardKind, ContentItem, OrchestratorWorkspaceState, PublicationCard, format_now, get_state, set_state};
use crate::menus::pubgen_bar::{StudioMode, set_studio_mode};
use crate::theme::{Tokens, semibold};

const SCRATCH_SESSION_ID: &str = "pubgen_workbook_wysiwyg_scratch";

/// Ephemeral session bridge tying the active `RichDoc` sheet to a live scratch `DocState` in `app.session`.
#[derive(Clone, Debug)]
struct ScratchRichSession {
    /// `DocState::uid` of the scratch WYSIWYG document inside `app.session.docs`.
    scratch_uid: u64,
    /// `StoryId` inside the scratch document being edited.
    story_id: StoryId,
    /// `DocState::uid` of whichever DesignCraft document was active before entering the RichDoc sheet.
    previous_doc_uid: Option<u64>,
    /// Sheet index and language (`false` = ID, `true` = EN) currently bound to `scratch_uid`.
    sheet_id: String,
    editing_en: bool,
    /// Last synced `DocState::revision` so we only copy `Story` back when it actually changes.
    last_revision: u64,
}

fn get_scratch(ctx: &egui::Context) -> Option<ScratchRichSession> {
    ctx.data(|d| d.get_temp::<ScratchRichSession>(egui::Id::unique(SCRATCH_SESSION_ID)))
}

fn set_scratch(ctx: &egui::Context, session: Option<ScratchRichSession>) {
    ctx.data_mut(|d| {
        if let Some(s) = session {
            d.insert_temp(egui::Id::unique(SCRATCH_SESSION_ID), s);
        } else {
            d.remove::<ScratchRichSession>(egui::Id::unique(SCRATCH_SESSION_ID));
        }
    });
}

/// Ensures the workspace workbook has at least one sheet seeded from the active profile.
fn ensure_workbook_seeded(state: &mut OrchestratorWorkspaceState) {
    if state.workbook.sheets.is_empty() {
        state.workbook = Workbook::seed_for_profile(&state.selected_profile);
        state.active_workbook_sheet = 0;
    }
    if state.active_workbook_sheet >= state.workbook.sheets.len() {
        state.active_workbook_sheet = state.workbook.sheets.len().saturating_sub(1);
    }
}

/// Menu helper: creates a new sheet of `kind` and opens the Content Workbook on it.
pub fn create_sheet_and_open(ctx: &egui::Context, kind: SheetKind) {
    let mut state = get_state(ctx);
    ensure_workbook_seeded(&mut state);
    if kind == SheetKind::CoverMeta
        && let Some(idx) = state.workbook.sheets.iter().position(|s| s.kind == SheetKind::CoverMeta)
    {
        state.active_workbook_sheet = idx;
    } else {
        let sheet = make_new_sheet(&state.workbook, kind);
        state.workbook.sheets.push(sheet);
        state.active_workbook_sheet = state.workbook.sheets.len().saturating_sub(1);
        state.is_dirty = true;
    }
    set_state(ctx, state);
    set_studio_mode(ctx, StudioMode::Workbook);
}

/// Opens an existing sheet matching `sheet_id`/`source` in `state`, or creates a new one if absent.
pub fn open_or_create_sheet_in_state(state: &mut OrchestratorWorkspaceState, sheet_id: &str, kind: SheetKind, title: &str, source: &str) {
    ensure_workbook_seeded(state);
    if let Some(idx) = state.workbook.find_by_id_or_source(source).or_else(|| state.workbook.find_by_id_or_source(sheet_id)) {
        state.active_workbook_sheet = idx;
        return;
    }
    let clean_id = if sheet_id.trim().is_empty() { state.workbook.next_unique_id(kind.default_prefix()) } else { sanitize_sheet_id(sheet_id) };
    let title_str = if title.trim().is_empty() { clean_id.clone() } else { title.trim().to_string() };
    let mut sheet = match kind {
        SheetKind::CoverMeta => WorkbookSheet::new_cover_meta(),
        SheetKind::Table => {
            let mut s = WorkbookSheet::new_table(clean_id, title_str);
            if let Some(bytes) = state.cached_content.get(source)
                && let Ok(tbl) = TableData::from_csv_bytes(bytes)
            {
                s.table = Some(tbl);
            }
            s
        }
        SheetKind::Chart => {
            let mut s = WorkbookSheet::new_chart(clean_id, title_str);
            if let Some(bytes) = state.cached_content.get(source)
                && let Ok(mut chart) = pubgen_core::ChartData::from_csv_bytes(bytes)
            {
                if chart.title_id.is_empty() {
                    chart.title_id = s.title_id.clone();
                }
                s.chart = Some(chart);
            }
            s
        }
        SheetKind::RichDoc => {
            let mut s = WorkbookSheet::new_rich_doc(clean_id, title_str);
            if let Some(bytes) = state.cached_content.get(source)
                && let Ok(frag) = pubgen_core::import_rtf_to_fragment(source, bytes)
            {
                s.doc_id = Some(frag);
            }
            s
        }
    };
    sheet.chapter_id = sheet.id.clone();
    state.workbook.sheets.push(sheet);
    state.active_workbook_sheet = state.workbook.sheets.len().saturating_sub(1);
    state.is_dirty = true;
}

/// Syncs all workbook sheets into `OrchestratorWorkspaceState` (`cached_content`, `content_files`,
/// metadata, and `cards`), creating missing cards and updating existing ones.
pub fn sync_workbook_to_workspace_cards(ctx: &egui::Context) -> pubgen_core::WorkbookSyncReport {
    let mut state = get_state(ctx);
    let report = sync_workbook_into_state(&mut state);
    set_state(ctx, state);
    report
}

pub fn sync_workbook_into_state(state: &mut OrchestratorWorkspaceState) -> pubgen_core::WorkbookSyncReport {
    ensure_workbook_seeded(state);
    let mut report = pubgen_core::WorkbookSyncReport { total_sheets: state.workbook.sheets.len(), ..Default::default() };

    let sheets = state.workbook.sheets.clone();
    for sheet in &sheets {
        // 1. Sync Cover metadata back into workspace metadata fields
        if sheet.kind == SheetKind::CoverMeta {
            if let Some(v) = sheet.meta_kv.get("title").filter(|v| !v.trim().is_empty()) {
                state.meta_title = v.clone();
            }
            if let Some(v) = sheet.meta_kv.get("subtitle") {
                state.meta_subtitle = v.clone();
            }
            if let Some(v) = sheet.meta_kv.get("release_no") {
                state.meta_release_no = v.clone();
            }
            if let Some(v) = sheet.meta_kv.get("release_date") {
                state.meta_release_date = v.clone();
            }
            if let Some(v) = sheet.meta_kv.get("agency") {
                state.meta_agency = v.clone();
            }
        }

        // 2. Sync raw compiled payload (CSV or RTF) into `cached_content` & `content_files`
        let source_path = sheet.virtual_source_path();
        sync_sheet_payload_to_cache(sheet, &mut state.cached_content, &mut state.content_files);

        // 3. Upsert matching card in `state.cards`
        let target_kind = match sheet.kind {
            SheetKind::CoverMeta => CardKind::Cover,
            SheetKind::Table => CardKind::Table,
            SheetKind::Chart => CardKind::Chart,
            SheetKind::RichDoc => CardKind::Narrative,
        };
        let existing_idx = state.cards.iter().position(|c| {
            c.chapter_id.eq_ignore_ascii_case(&sheet.id)
                || c.source.eq_ignore_ascii_case(&source_path)
                || (sheet.kind == SheetKind::CoverMeta && c.kind == CardKind::Cover)
        });

        if let Some(idx) = existing_idx {
            let card = &mut state.cards[idx];
            if !sheet.title_id.trim().is_empty() {
                card.title = sheet.title_id.clone();
            }
            if let Some(en) = &sheet.title_en {
                card.title_en = en.clone();
            }
            if sheet.kind != SheetKind::CoverMeta {
                card.source = source_path.clone();
            }
            if let Some(tbl) = &sheet.table {
                card.table_data = Some(tbl.clone());
            }
            if let Some(frag) = &sheet.doc_id {
                card.fragment_doc = Some(frag.clone());
            }
            if let Some(theme) = &sheet.theme_override {
                card.table_theme = theme.clone();
            }
            report.updated += 1;
        } else {
            let next_page = state.cards.len() + 1;
            let mut card = new_ui_card_from_sheet(sheet, target_kind, next_page, &source_path);
            if let Some(tbl) = &sheet.table {
                card.table_data = Some(tbl.clone());
            }
            if let Some(frag) = &sheet.doc_id {
                card.fragment_doc = Some(frag.clone());
            }
            state.cards.push(card);
            report.created += 1;
        }
    }

    for (i, c) in state.cards.iter_mut().enumerate() {
        c.page = i + 1;
    }
    state.is_dirty = true;
    let now = format_now();
    let msg = format!("Workbook synced ({} sheets -> {} created, {} updated)", report.total_sheets, report.created, report.updated);
    state.execution_log.push(format!("[{now}] {msg}"));
    state.status_message = Some((msg, true));
    report
}

/// Closes any live WYSIWYG scratch `DocState` when leaving Workbook mode, saving its latest `Story`
/// back into `OrchestratorWorkspaceState.workbook` and restoring the previous DesignCraft document.
pub fn detach_scratch_doc_if_needed(app: &mut DesignApp, ctx: &egui::Context) {
    let Some(scratch) = get_scratch(ctx) else {
        return;
    };
    let mut state = get_state(ctx);
    pull_story_from_scratch(app, &mut state, &scratch);
    set_state(ctx, state);
    close_scratch_doc(app, &scratch);
    set_scratch(ctx, None);
}

/// Main entry point for `StudioMode::Workbook` in `CentralPanel`.
pub fn show(app: &mut DesignApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let t = Tokens::get(&ctx);
    let lang = app.ui.language.clone();
    let mut state = get_state(&ctx);
    ensure_workbook_seeded(&mut state);

    // Track bilingual RichDoc language toggle in egui temp memory
    let lang_toggle_id = egui::Id::unique("pubgen_wb_rich_lang_en");
    let mut editing_en = ctx.data(|d| d.get_temp::<bool>(lang_toggle_id)).unwrap_or(false);

    let mut switch_to_orchestrator = false;
    let mut request_sync_cards = false;
    let mut add_kind: Option<SheetKind> = None;
    let mut delete_active_sheet = false;
    let mut duplicate_active_sheet = false;
    let mut move_sheet_delta: isize = 0;

    // 1. Top Workbook Action Bar
    egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.border)).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::i18n::tr(&lang, "Content Workbook")).font(semibold(13.0)).color(t.text_strong));
            ui.separator();

            if ui.button(format!("+ {}", crate::i18n::tr(&lang, "Table"))).clicked() {
                add_kind = Some(SheetKind::Table);
            }
            if ui.button(format!("+ {}", crate::i18n::tr(&lang, "Chart"))).clicked() {
                add_kind = Some(SheetKind::Chart);
            }
            if ui.button(format!("+ {}", crate::i18n::tr(&lang, "Rich Doc (WYSIWYG)"))).clicked() {
                add_kind = Some(SheetKind::RichDoc);
            }
            if !state.workbook.sheets.iter().any(|s| s.kind == SheetKind::CoverMeta)
                && ui.button(format!("+ {}", crate::i18n::tr(&lang, "Cover"))).clicked()
            {
                add_kind = Some(SheetKind::CoverMeta);
            }

            ui.separator();
            if ui
                .button(RichText::new(crate::i18n::tr(&lang, "Sync Workbook -> Cards")).font(semibold(11.5)).color(t.accent))
                .on_hover_text(crate::i18n::tr(&lang, "Create or update Orchestrator cards from all sheets in this workbook"))
                .clicked()
            {
                request_sync_cards = true;
            }

            ui.with_layout(Layout::right_to_left(EAlign::Center), |ui| {
                if ui.button(crate::i18n::tr(&lang, "<- Orchestrator")).clicked() {
                    switch_to_orchestrator = true;
                }
                if let Some((msg, ok)) = &state.status_message {
                    let color = if *ok { t.success } else { t.danger };
                    ui.label(RichText::new(msg).font(FontId::proportional(11.0)).color(color));
                }
            });
        });
    });

    // Apply top-bar sheet creation before rendering active sheet
    if let Some(kind) = add_kind {
        let sheet = make_new_sheet(&state.workbook, kind);
        state.workbook.sheets.push(sheet);
        state.active_workbook_sheet = state.workbook.sheets.len().saturating_sub(1);
        state.is_dirty = true;
    }

    // Reserve exact bottom strip height above the status bar so sheet tabs are never clipped
    let tab_bar_h = 34.0;
    let avail = ui.available_rect_before_wrap();
    let body_h = (avail.height() - tab_bar_h).max(160.0);
    let body_rect = egui::Rect::from_min_size(avail.min, egui::vec2(avail.width(), body_h));
    let tab_rect = egui::Rect::from_min_size(egui::pos2(avail.min.x, body_rect.max.y), egui::vec2(avail.width(), tab_bar_h));

    // 2. Active Sheet Body
    let active_idx = state.active_workbook_sheet.min(state.workbook.sheets.len().saturating_sub(1));
    let active_kind = state.workbook.sheets[active_idx].kind;

    // If active sheet is NOT RichDoc, cleanly detach any open scratch WYSIWYG doc
    if active_kind != SheetKind::RichDoc
        && let Some(scratch) = get_scratch(&ctx)
    {
        pull_story_from_scratch(app, &mut state, &scratch);
        close_scratch_doc(app, &scratch);
        set_scratch(&ctx, None);
    }

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        egui::Frame::NONE.fill(t.panel_darker).inner_margin(Margin::same(8)).show(ui, |ui| {
            ui.set_min_height((body_h - 16.0).max(140.0));
            ui.set_max_height((body_h - 16.0).max(140.0));

            // Compact sheet header strip (ID, kind badge, reorder/duplicate/delete)
            ui.horizontal(|ui| {
                let sheet = &mut state.workbook.sheets[active_idx];
                let (badge, badge_color) = sheet_badge(sheet.kind, &t);
                egui::Frame::NONE
                    .fill(badge_color.gamma_multiply(0.18))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.label(RichText::new(badge).font(semibold(10.5)).color(badge_color));
                    });

                ui.label(RichText::new(crate::i18n::tr(&lang, "Sheet ID:")).font(FontId::proportional(11.0)).color(t.text_dim));
                if ui.add(egui::TextEdit::singleline(&mut sheet.id).desired_width(110.0)).changed() {
                    state.is_dirty = true;
                }
                ui.label(RichText::new(crate::i18n::tr(&lang, "Title (ID):")).font(FontId::proportional(11.0)).color(t.text_dim));
                if ui.add(egui::TextEdit::singleline(&mut sheet.title_id).desired_width(240.0)).changed() {
                    state.is_dirty = true;
                }
                let mut title_en = sheet.title_en.clone().unwrap_or_default();
                ui.label(RichText::new(crate::i18n::tr(&lang, "Title (EN):")).font(FontId::proportional(11.0)).color(t.text_dim));
                if ui.add(egui::TextEdit::singleline(&mut title_en).desired_width(200.0)).changed() {
                    sheet.title_en = if title_en.trim().is_empty() { None } else { Some(title_en) };
                    state.is_dirty = true;
                }

                ui.with_layout(Layout::right_to_left(EAlign::Center), |ui| {
                    if state.workbook.sheets.len() > 1 && ui.button("×").on_hover_text(crate::i18n::tr(&lang, "Delete sheet")).clicked() {
                        delete_active_sheet = true;
                    }
                    if ui.button(crate::i18n::tr(&lang, "Duplicate")).clicked() {
                        duplicate_active_sheet = true;
                    }
                    if active_idx + 1 < state.workbook.sheets.len()
                        && ui.button("▶").on_hover_text(crate::i18n::tr(&lang, "Move sheet right")).clicked()
                    {
                        move_sheet_delta = 1;
                    }
                    if active_idx > 0 && ui.button("◀").on_hover_text(crate::i18n::tr(&lang, "Move sheet left")).clicked() {
                        move_sheet_delta = -1;
                    }
                });
            });

            ui.separator();

            match active_kind {
                SheetKind::Table => {
                    if render_table_sheet_editor(app, ui, &mut state, active_idx, &t, &lang) {
                        let sheet = &state.workbook.sheets[active_idx];
                        sync_sheet_payload_to_cache(sheet, &mut state.cached_content, &mut state.content_files);
                        state.is_dirty = true;
                    }
                }
                SheetKind::Chart => {
                    let sheet = &mut state.workbook.sheets[active_idx];
                    if render_chart_sheet_editor(ui, sheet, &t, &lang) {
                        sync_sheet_payload_to_cache(sheet, &mut state.cached_content, &mut state.content_files);
                        state.is_dirty = true;
                    }
                }
                SheetKind::CoverMeta => {
                    let sheet = &mut state.workbook.sheets[active_idx];
                    if render_cover_meta_sheet_editor(ui, sheet, &t, &lang) {
                        state.is_dirty = true;
                    }
                }
                SheetKind::RichDoc => {
                    render_wysiwyg_rich_doc_editor(app, ui, &mut state, active_idx, &mut editing_en, &t, &lang);
                }
            }
        });
    });

    // 3. Bottom Excel-Style Sheet Tab Strip
    ui.scope_builder(egui::UiBuilder::new().max_rect(tab_rect), |ui| {
        egui::Frame::NONE.fill(t.tab_strip).stroke(Stroke::new(1.0, t.border)).inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
            ui.set_min_height((tab_bar_h - 8.0).max(24.0));
            ScrollArea::horizontal().id_salt("pubgen_workbook_sheet_tabs").show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (idx, sheet) in state.workbook.sheets.iter().enumerate() {
                        let selected = idx == state.active_workbook_sheet;
                        let (badge_icon, badge_color) = sheet_short_icon(sheet.kind, &t);
                        let label = format!("{badge_icon} {}", sheet.id);
                        let fill = if selected { t.panel } else { Color32::TRANSPARENT };
                        let stroke = if selected { Stroke::new(1.0, t.accent) } else { Stroke::new(1.0, t.border) };
                        let resp = egui::Frame::NONE
                            .fill(fill)
                            .stroke(stroke)
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(label)
                                        .font(if selected { semibold(11.0) } else { FontId::proportional(11.0) })
                                        .color(if selected { t.text_strong } else { badge_color }),
                                )
                            })
                            .response
                            .interact(egui::Sense::click());
                        if resp.clicked() {
                            state.active_workbook_sheet = idx;
                        }
                        // W5.2: a sheet tab is a selected control with a spoken name, not a bare badge.
                        let tab_name = crate::i18n::tr(&lang, "Sheet: {name}").replace("{name}", &sheet.id);
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, tab_name.as_str()));
                    }
                    let add_sheet = ui.button("+").on_hover_text(crate::i18n::tr(&lang, "Add Table Sheet"));
                    add_sheet.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::tr(&lang, "Add Table Sheet")));
                    if add_sheet.clicked() {
                        let sheet = make_new_sheet(&state.workbook, SheetKind::Table);
                        state.workbook.sheets.push(sheet);
                        state.active_workbook_sheet = state.workbook.sheets.len().saturating_sub(1);
                        state.is_dirty = true;
                    }
                });
            });
        });
    });
    ui.allocate_rect(avail, egui::Sense::hover());

    // Apply sheet structural mutations
    if delete_active_sheet && state.workbook.sheets.len() > 1 {
        if let Some(scratch) = get_scratch(&ctx) {
            close_scratch_doc(app, &scratch);
            set_scratch(&ctx, None);
        }
        state.workbook.sheets.remove(active_idx);
        state.active_workbook_sheet = active_idx.min(state.workbook.sheets.len().saturating_sub(1));
        state.is_dirty = true;
    } else if duplicate_active_sheet {
        let mut copy = state.workbook.sheets[active_idx].clone();
        copy.id = state.workbook.next_unique_id(copy.kind.default_prefix());
        copy.title_id = format!("{} (Copy)", copy.title_id);
        state.workbook.sheets.insert(active_idx + 1, copy);
        state.active_workbook_sheet = active_idx + 1;
        state.is_dirty = true;
    } else if move_sheet_delta != 0 {
        let target = (active_idx as isize + move_sheet_delta) as usize;
        if target < state.workbook.sheets.len() {
            state.workbook.sheets.swap(active_idx, target);
            state.active_workbook_sheet = target;
            state.is_dirty = true;
        }
    }

    if request_sync_cards {
        if let Some(scratch) = get_scratch(&ctx) {
            pull_story_from_scratch(app, &mut state, &scratch);
        }
        let _ = sync_workbook_into_state(&mut state);
    }

    ctx.data_mut(|d| d.insert_temp(lang_toggle_id, editing_en));
    set_state(&ctx, state);

    if switch_to_orchestrator {
        detach_scratch_doc_if_needed(app, &ctx);
        set_studio_mode(&ctx, StudioMode::Orchestrator);
    }
}

// ============================================================================
// 1. WYSIWYG Rich Document Editor (powered by DesignCraft Story + Canvas + TypeTool)
// ============================================================================

fn render_wysiwyg_rich_doc_editor(
    app: &mut DesignApp,
    ui: &mut Ui,
    state: &mut OrchestratorWorkspaceState,
    active_idx: usize,
    editing_en: &mut bool,
    t: &Tokens,
    lang: &str,
) {
    let ctx = ui.ctx().clone();
    let sheet_id = state.workbook.sheets[active_idx].id.clone();

    // Ensure scratch DesignCraft document is bound to `(sheet_id, *editing_en)`
    ensure_scratch_doc_bound(app, &ctx, state, active_idx, *editing_en);

    // Handle quick keyboard shortcuts for Heading 1/2/3 & Body (`Ctrl+Alt+1/2/3/0`)
    let shortcut_style = ctx.input(|i| {
        if i.modifiers.command && i.modifiers.alt {
            if i.key_pressed(Key::Num1) {
                Some("Heading 1")
            } else if i.key_pressed(Key::Num2) {
                Some("Heading 2")
            } else if i.key_pressed(Key::Num3) {
                Some("Heading 3")
            } else if i.key_pressed(Key::Num0) {
                Some("Body")
            } else {
                None
            }
        } else {
            None
        }
    });
    if let Some(style_name) = shortcut_style {
        let _ = app.run("style.paragraph.apply", json!({ "name": style_name, "clearOverrides": true }));
    }

    // Detect active paragraph style & font size at caret for toolbar highlights
    let (current_style, current_size) = current_caret_format(app);

    // Word-Processor Formatting Toolbar
    egui::Frame::NONE
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.field_border))
        .corner_radius(CornerRadius::same(t.radius))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                // Language selector (ID | EN)
                if ui.selectable_label(!*editing_en, "ID").on_hover_text(crate::i18n::tr(lang, "Indonesian document")).clicked() && *editing_en {
                    if let Some(scratch) = get_scratch(&ctx) {
                        pull_story_from_scratch(app, state, &scratch);
                    }
                    *editing_en = false;
                    ensure_scratch_doc_bound(app, &ctx, state, active_idx, false);
                }
                if ui.selectable_label(*editing_en, "EN").on_hover_text(crate::i18n::tr(lang, "English document")).clicked() && !*editing_en {
                    if let Some(scratch) = get_scratch(&ctx) {
                        pull_story_from_scratch(app, state, &scratch);
                    }
                    *editing_en = true;
                    ensure_scratch_doc_bound(app, &ctx, state, active_idx, true);
                }

                ui.separator();

                // Paragraph Style Dropdown (`Body`, `Heading 1`, `Heading 2`, `Heading 3`)
                crate::widgets::ComboBox::from_id_salt("wb_para_style_combo").selected_text(&current_style).width(105.0).show_ui(ui, |ui| {
                    for style_name in ["Body", "Heading 1", "Heading 2", "Heading 3"] {
                        if ui.selectable_label(current_style == style_name, style_name).clicked() {
                            let _ = app.run("style.paragraph.apply", json!({ "name": style_name, "clearOverrides": true }));
                        }
                    }
                });

                // Quick H1 / H2 / H3 / P buttons
                for (short, style_name, tip) in [
                    ("H1", "Heading 1", "Heading 1 (Ctrl+Alt+1)"),
                    ("H2", "Heading 2", "Heading 2 (Ctrl+Alt+2)"),
                    ("H3", "Heading 3", "Heading 3 (Ctrl+Alt+3)"),
                    ("P", "Body", "Body Paragraph (Ctrl+Alt+0)"),
                ] {
                    if ui.selectable_label(current_style == style_name, RichText::new(short).font(semibold(10.5))).on_hover_text(crate::i18n::tr(lang, tip)).clicked() {
                        let _ = app.run("style.paragraph.apply", json!({ "name": style_name, "clearOverrides": true }));
                    }
                }

                ui.separator();

                // Inline Character Formatting: B / I / U
                if ui.button(RichText::new("B").font(semibold(11.0))).on_hover_text(crate::i18n::tr(lang, "Bold (Ctrl+Shift+B)")).clicked() {
                    let _ = app.run("type.bold", json!({}));
                }
                if ui.button(RichText::new("I").italics()).on_hover_text(crate::i18n::tr(lang, "Italic (Ctrl+Shift+I)")).clicked() {
                    let _ = app.run("type.italic", json!({}));
                }
                if ui.button(RichText::new("U").underline()).on_hover_text(crate::i18n::tr(lang, "Underline (Ctrl+Shift+U)")).clicked() {
                    let _ = app.run("type.underline", json!({}));
                }

                ui.separator();

                // Font Size stepper
                if ui.button("A-").on_hover_text(crate::i18n::tr(lang, "Decrease font size")).clicked() {
                    let next = (current_size - 1.0).max(6.0);
                    let _ = app.run("type.char", json!({ "attrs": { "size": next } }));
                }
                ui.label(RichText::new(format!("{:.0} pt", current_size)).font(FontId::proportional(10.5)).color(t.text_dim));
                if ui.button("A+").on_hover_text(crate::i18n::tr(lang, "Increase font size")).clicked() {
                    let next = (current_size + 1.0).min(72.0);
                    let _ = app.run("type.char", json!({ "attrs": { "size": next } }));
                }

                ui.separator();

                // Paragraph Alignment
                if ui.button("L").on_hover_text(crate::i18n::tr(lang, "Align Left")).clicked() {
                    let _ = app.run("type.alignLeft", json!({}));
                }
                if ui.button("C").on_hover_text(crate::i18n::tr(lang, "Align Center")).clicked() {
                    let _ = app.run("type.alignCenter", json!({}));
                }
                if ui.button("R").on_hover_text(crate::i18n::tr(lang, "Align Right")).clicked() {
                    let _ = app.run("type.alignRight", json!({}));
                }
                if ui.button("J").on_hover_text(crate::i18n::tr(lang, "Justify")).clicked() {
                    let _ = app.run("type.justify", json!({}));
                }

                ui.separator();

                // Lists & Page Break
                if ui.button("• List").on_hover_text(crate::i18n::tr(lang, "Toggle Bulleted List")).clicked() {
                    let _ = app.run("list.bullets", json!({}));
                }
                if ui.button("1. List").on_hover_text(crate::i18n::tr(lang, "Toggle Numbered List")).clicked() {
                    let _ = app.run("list.numbers", json!({}));
                }
                if ui.button(crate::i18n::tr(lang, "+ Page Break")).on_hover_text(crate::i18n::tr(lang, "Insert Page Break")).clicked() {
                    let _ = app.run("text.insert", json!({ "text": "\u{000C}", "raw": true }));
                }

                ui.separator();

                // Undo / Redo
                if ui.button("↶").on_hover_text(crate::i18n::tr(lang, "Undo")).clicked() {
                    let _ = app.run("edit.undo", json!({}));
                }
                if ui.button("↷").on_hover_text(crate::i18n::tr(lang, "Redo")).clicked() {
                    let _ = app.run("edit.redo", json!({}));
                }

                #[cfg(not(target_arch = "wasm32"))]
                if ui.button(crate::i18n::tr(lang, "Import .rtf…")).clicked() {
                    let cb_ctx = ctx.clone();
                    let is_en = *editing_en;
                    let _ = app.ask_open("place", crate::app::file_dialogs::Bound::App, move |app, path| {
                        let mut st = super::workspace::get_state(&cb_ctx);
                        if active_idx >= st.workbook.sheets.len() {
                            return Ok(json!({}));
                        }
                        match std::fs::read(&path) {
                            Ok(bytes) => {
                                let fname = std::path::Path::new(&path).file_name().and_then(|s| s.to_str()).unwrap_or("import.rtf");
                                match pubgen_core::import_rtf_to_fragment(fname, &bytes) {
                                    Ok(frag) => {
                                        if is_en {
                                            st.workbook.sheets[active_idx].doc_en = Some(frag);
                                        } else {
                                            st.workbook.sheets[active_idx].doc_id = Some(frag);
                                        }
                                        if let Some(scratch) = get_scratch(&cb_ctx) {
                                            close_scratch_doc(app, &scratch);
                                            set_scratch(&cb_ctx, None);
                                        }
                                        ensure_scratch_doc_bound(app, &cb_ctx, &mut st, active_idx, is_en);
                                        st.is_dirty = true;
                                        st.status_message = Some((format!("Imported {fname}"), true));
                                    }
                                    Err(err) => {
                                        st.status_message = Some((format!("Failed to parse RTF {fname}: {err}"), false));
                                    }
                                }
                            }
                            Err(err) => {
                                st.status_message = Some((format!("Failed to read {path}: {err}"), false));
                            }
                        }
                        super::workspace::set_state(&cb_ctx, st);
                        cb_ctx.request_repaint();
                        Ok(json!({}))
                    });
                }
            });
        });

    ui.add_space(4.0);

    // Live WYSIWYG DesignCraft Canvas
    let canvas_h = ui.available_height().max(200.0);
    egui::Frame::NONE.fill(t.pasteboard).stroke(Stroke::new(1.0, t.border)).show(ui, |ui| {
        ui.set_min_height(canvas_h);
        crate::canvas::show(app, ui);
    });

    // Live-sync edits from scratch `DocState` back into `state.workbook.sheets[active_idx]`
    if let Some(mut scratch) = get_scratch(&ctx)
        && scratch.sheet_id == sheet_id
        && scratch.editing_en == *editing_en
        && let Some(st) = app.session.documents().iter().find(|d| d.uid == scratch.scratch_uid)
        && st.revision != scratch.last_revision
    {
        scratch.last_revision = st.revision;
        pull_story_from_scratch(app, state, &scratch);
        set_scratch(&ctx, Some(scratch));
        state.is_dirty = true;
    }
}

fn ensure_scratch_doc_bound(app: &mut DesignApp, ctx: &egui::Context, state: &mut OrchestratorWorkspaceState, active_idx: usize, editing_en: bool) {
    let sheet_id = state.workbook.sheets[active_idx].id.clone();
    if let Some(existing) = get_scratch(ctx) {
        if existing.sheet_id == sheet_id
            && existing.editing_en == editing_en
            && let Some(doc_idx) = app.session.documents().iter().position(|d| d.uid == existing.scratch_uid)
        {
            if app.session.active_index() != Some(doc_idx) {
                app.session.set_active(doc_idx);
            }
            return;
        }
        // Switching sheets or ID/EN: save previous story and close old scratch doc
        pull_story_from_scratch(app, state, &existing);
        let prev_uid = existing.previous_doc_uid;
        close_scratch_doc(app, &existing);
        set_scratch(ctx, None);
        // Re-seed previous_doc_uid onto the new scratch session below
        let new_session = open_scratch_doc_for_sheet(app, state, active_idx, editing_en, prev_uid);
        set_scratch(ctx, Some(new_session));
        return;
    }

    let previous_doc_uid = app.session.active().map(|d| d.uid);
    let new_session = open_scratch_doc_for_sheet(app, state, active_idx, editing_en, previous_doc_uid);
    set_scratch(ctx, Some(new_session));
}

fn open_scratch_doc_for_sheet(
    app: &mut DesignApp,
    state: &mut OrchestratorWorkspaceState,
    active_idx: usize,
    editing_en: bool,
    previous_doc_uid: Option<u64>,
) -> ScratchRichSession {
    let sheet = &mut state.workbook.sheets[active_idx];
    let frag = if editing_en {
        sheet
            .doc_en
            .get_or_insert_with(|| FragmentDoc {
                story: starter_story(sheet.title_en.as_deref().unwrap_or(&sheet.title_id), "Write English content here..."),
                assets: Vec::new(),
            })
            .clone()
    } else {
        sheet
            .doc_id
            .get_or_insert_with(|| FragmentDoc { story: starter_story(&sheet.title_id, "Tulis isi dokumen di sini..."), assets: Vec::new() })
            .clone()
    };

    let (doc, story_id, frame_id) = build_wysiwyg_scratch_document(
        &sheet.id,
        &frag,
        state.margin_top_mm as f64,
        state.margin_bottom_mm as f64,
        state.margin_left_mm as f64,
        state.margin_right_mm as f64,
    );

    let mut doc_state = DocState::new(doc, None);
    doc_state.selection.text = Some(designcraft_doc::TextSel { story: story_id, frame: Some(frame_id), cell: None, anchor: 0, focus: 0 });
    let uid = doc_state.uid;
    let rev = doc_state.revision;
    let doc_idx = app.session.add_document(doc_state);
    app.session.set_active(doc_idx);
    let _ = app.run("tool.select", json!({ "tool": "type" }));

    ScratchRichSession { scratch_uid: uid, story_id, previous_doc_uid, sheet_id: sheet.id.clone(), editing_en, last_revision: rev }
}

/// Constructs a clean A4 DesignCraft `Document` pre-seeded with `Body`, `Heading 1`, `Heading 2`,
/// and `Heading 3` paragraph styles and a primary text frame holding `frag.story`.
pub(crate) fn build_wysiwyg_scratch_document(
    sheet_id: &str,
    frag: &FragmentDoc,
    margin_top_mm: f64,
    margin_bottom_mm: f64,
    margin_left_mm: f64,
    margin_right_mm: f64,
) -> (Document, StoryId, designcraft_doc::ItemId) {
    const MM_TO_PT: f64 = 72.0 / 25.4;
    let page_w = 210.0 * MM_TO_PT;
    let page_h = 297.0 * MM_TO_PT;
    let top = margin_top_mm.clamp(8.0, 60.0) * MM_TO_PT;
    let bottom = margin_bottom_mm.clamp(8.0, 60.0) * MM_TO_PT;
    let left = margin_left_mm.clamp(8.0, 60.0) * MM_TO_PT;
    let right = margin_right_mm.clamp(8.0, 60.0) * MM_TO_PT;

    let mut doc = Document::new(&NewDocument {
        title: format!("Workbook — {sheet_id}"),
        pages: 1,
        width: page_w,
        height: page_h,
        facing_pages: false,
        margins: Margins { top, bottom, inside: left, outside: right },
        ..Default::default()
    });

    seed_wysiwyg_paragraph_styles(&mut doc);

    let lid = doc.default_layer();
    let frame_rect = Rect::new(left, top, (page_w - right).max(left + 100.0), (page_h - bottom).max(top + 100.0));
    let (frame_id, story_id) = doc
        .add_text_frame(SpreadRef::Doc(0), frame_rect, lid, "", ParaFormat { style: "Body".into(), ..Default::default() })
        .unwrap_or((designcraft_doc::ItemId(1), StoryId(1)));

    if let Some(target_story) = doc.stories.get_mut(&story_id) {
        let kept_frames = target_story.frames.clone();
        let mut story = frag.story.clone();
        story.id = story_id;
        story.frames = kept_frames;
        *target_story = Arc::new(story);
    }

    // Mark as the primary story so DesignCraft's Smart Text Reflow automatically
    // adds/removes threaded pages as the user edits, and autoflow long RTFs on open.
    doc.settings.primary_story = Some(story_id);
    if let Err(err) = designcraft_engine::cmd::place_text_autoflow(&mut doc, story_id, 500, "Workbook Reflow", true) {
        log::warn!("Workbook scratch autoflow failed for {sheet_id}: {err}");
    }

    (doc, story_id, frame_id)
}

/// Seeds standard word-processor Paragraph Styles (`Body`, `Heading 1`, `Heading 2`, `Heading 3`)
/// with clean hierarchy and semantic export tags (`p`, `h1`, `h2`, `h3`).
pub(crate) fn seed_wysiwyg_paragraph_styles(doc: &mut Document) {
    let styles = [
        (
            "Body",
            "p",
            ParaAttrs { align: Some(Align::LeftJustified), space_after: Some(6.0), ..Default::default() },
            CharAttrs { size: Some(11.0), font_style: Some("Regular".into()), ..Default::default() },
        ),
        (
            "Heading 1",
            "h1",
            ParaAttrs { align: Some(Align::Left), space_before: Some(10.0), space_after: Some(6.0), keep_with_next: Some(1), ..Default::default() },
            CharAttrs { size: Some(18.0), font_style: Some("Bold".into()), ..Default::default() },
        ),
        (
            "Heading 2",
            "h2",
            ParaAttrs { align: Some(Align::Left), space_before: Some(8.0), space_after: Some(4.0), keep_with_next: Some(1), ..Default::default() },
            CharAttrs { size: Some(14.0), font_style: Some("Bold".into()), ..Default::default() },
        ),
        (
            "Heading 3",
            "h3",
            ParaAttrs { align: Some(Align::Left), space_before: Some(6.0), space_after: Some(3.0), keep_with_next: Some(1), ..Default::default() },
            CharAttrs { size: Some(12.0), font_style: Some("Bold".into()), ..Default::default() },
        ),
    ];

    let st = doc.styles_mut();
    for (name, tag, para, chars) in styles {
        if st.para(name).is_none() {
            st.paragraph.push(ParagraphStyle {
                name: name.into(),
                based_on: None,
                next_style: Some("Body".into()),
                para,
                chars,
                shortcut: String::new(),
            });
        }
        st.export_tags.insert(format!("p:{name}"), ExportTag { tag: tag.into(), class: String::new(), split: false });
    }
}

fn current_caret_format(app: &DesignApp) -> (String, f64) {
    let Some(st) = app.session.active() else {
        return ("Body".into(), 11.0);
    };
    let Some(sel) = st.selection.text else {
        return ("Body".into(), 11.0);
    };
    let Some(story) = st.doc.story(sel.story) else {
        return ("Body".into(), 11.0);
    };
    let pos = sel.focus.min(story.text.len());
    let para_idx = story.text[..pos].bytes().filter(|&b| b == b'\n').count();
    let style_name = story.paras.get(para_idx).map(|p| p.style.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Body".into());
    let size = story.char_format_at(pos).over.size.or_else(|| st.doc.styles.para(&style_name).and_then(|ps| ps.chars.size)).unwrap_or(11.0);
    (style_name, size)
}

fn pull_story_from_scratch(app: &DesignApp, state: &mut OrchestratorWorkspaceState, scratch: &ScratchRichSession) {
    let Some(doc_state) = app.session.documents().iter().find(|d| d.uid == scratch.scratch_uid) else {
        return;
    };
    let Some(story) = doc_state.doc.story(scratch.story_id) else {
        return;
    };
    let Some(sheet) = state.workbook.sheets.iter_mut().find(|s| s.id == scratch.sheet_id) else {
        return;
    };
    let updated = FragmentDoc { story: story.clone(), assets: Vec::new() };
    if scratch.editing_en {
        sheet.doc_en = Some(updated);
    } else {
        sheet.doc_id = Some(updated);
    }
    sync_sheet_payload_to_cache(sheet, &mut state.cached_content, &mut state.content_files);
}

fn close_scratch_doc(app: &mut DesignApp, scratch: &ScratchRichSession) {
    if let Some(idx) = app.session.documents().iter().position(|d| d.uid == scratch.scratch_uid) {
        app.session.close_document(idx);
    }
    if let Some(prev_uid) = scratch.previous_doc_uid
        && let Some(prev_idx) = app.session.documents().iter().position(|d| d.uid == prev_uid)
    {
        app.session.set_active(prev_idx);
    }
}

// ============================================================================
// 2. Table Sheet Editor (XLSX Replacement)
// ============================================================================

fn render_table_sheet_editor(
    app: &mut DesignApp,
    ui: &mut Ui,
    state: &mut OrchestratorWorkspaceState,
    active_idx: usize,
    t: &Tokens,
    lang: &str,
) -> bool {
    let sheet = &mut state.workbook.sheets[active_idx];
    let mut changed = false;
    let table = sheet.table.get_or_insert_with(|| TableData {
        title_id: sheet.title_id.clone(),
        title_en: sheet.title_en.clone(),
        header_tree: vec![
            ColumnNode { label_id: "Kategori".into(), label_en: Some("Category".into()), children: vec![] },
            ColumnNode { label_id: "Nilai 1".into(), label_en: Some("Value 1".into()), children: vec![] },
        ],
        rows: vec![vec!["Item 1".into(), "0".into()]],
        footer_row_count: 0,
        notes: Vec::new(),
        theme_override: None,
    });
    table.title_id = sheet.title_id.clone();
    table.title_en = sheet.title_en.clone();

    // Toolbar: rows, columns, header grouping, TSV paste, CSV import
    egui::Frame::NONE
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.field_border))
        .corner_radius(CornerRadius::same(t.radius))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button(format!("+ {}", crate::i18n::tr(lang, "Row"))).clicked() {
                    let cols = table.column_count().max(1);
                    table.rows.push(vec![String::new(); cols]);
                    changed = true;
                }
                if ui.button(format!("+ {}", crate::i18n::tr(lang, "Column"))).clicked() {
                    let next_n = table.column_count() + 1;
                    table.header_tree.push(ColumnNode { label_id: format!("Kolom {next_n}"), label_en: None, children: Vec::new() });
                    let cols = table.column_count();
                    for r in &mut table.rows {
                        r.resize(cols, String::new());
                    }
                    changed = true;
                }
                if table.header_tree.len() >= 2 && ui.button(crate::i18n::tr(lang, "Group Last 2 Headers")).clicked() {
                    let len = table.header_tree.len();
                    if table.group_columns(len - 2, len - 1, "Grup".into(), Some("Group".into())).is_ok() {
                        changed = true;
                    }
                }
                if let Some(g_idx) = table.header_tree.iter().position(|n| !n.children.is_empty())
                    && ui.button(crate::i18n::tr(lang, "Ungroup")).clicked()
                    && table.ungroup_column(g_idx).is_ok()
                {
                    changed = true;
                }

                ui.separator();
                ui.label(RichText::new(crate::i18n::tr(lang, "Footer rows:")).font(FontId::proportional(10.5)).color(t.text_dim));
                if ui.add(egui::DragValue::new(&mut table.footer_row_count).range(0..=5)).changed() {
                    changed = true;
                }

                ui.separator();
                let paste_id = egui::Id::unique(("wb_tbl_paste", &sheet.id));
                let mut paste_buf = ui.ctx().data(|d| d.get_temp::<String>(paste_id)).unwrap_or_default();
                ui.add(egui::TextEdit::singleline(&mut paste_buf).desired_width(210.0).hint_text(crate::i18n::tr(lang, "Paste TSV from Excel/Sheets...")));
                if ui.button(crate::i18n::tr(lang, "Apply Paste")).clicked() && !paste_buf.trim().is_empty() {
                    table.from_tsv_paste(&paste_buf);
                    paste_buf.clear();
                    changed = true;
                }
                ui.ctx().data_mut(|d| d.insert_temp(paste_id, paste_buf));

                #[cfg(not(target_arch = "wasm32"))]
                if ui.button(crate::i18n::tr(lang, "Import CSV…")).clicked() {
                    let cb_ctx = ui.ctx().clone();
                    let _ = app.ask_open("dataMerge", crate::app::file_dialogs::Bound::App, move |_app, path| {
                        let mut st = super::workspace::get_state(&cb_ctx);
                        if active_idx >= st.workbook.sheets.len() {
                            return Ok(json!({}));
                        }
                        match std::fs::read(&path) {
                            Ok(bytes) => match TableData::from_csv_bytes(&bytes) {
                                Ok(imported) => {
                                    st.workbook.sheets[active_idx].table = Some(imported);
                                    let sheet_clone = st.workbook.sheets[active_idx].clone();
                                    sync_sheet_payload_to_cache(&sheet_clone, &mut st.cached_content, &mut st.content_files);
                                    st.is_dirty = true;
                                    let fname = std::path::Path::new(&path).file_name().and_then(|s| s.to_str()).unwrap_or(&path);
                                    st.status_message = Some((format!("Imported {fname}"), true));
                                }
                                Err(err) => {
                                    st.status_message = Some((format!("Failed to parse CSV {path}: {err}"), false));
                                }
                            },
                            Err(err) => {
                                st.status_message = Some((format!("Failed to read {path}: {err}"), false));
                            }
                        }
                        super::workspace::set_state(&cb_ctx, st);
                        cb_ctx.request_repaint();
                        Ok(json!({}))
                    });
                }
            });
        });

    ui.add_space(4.0);

    // Spreadsheet Grid
    ScrollArea::both().id_salt(("wb_tbl_grid", &sheet.id)).show(ui, |ui| {
        // Header row (editable top-level nodes + stacked leaf preview)
        ui.horizontal(|ui| {
            ui.add_sized([34.0, 22.0], egui::Label::new(RichText::new("#").font(semibold(10.5)).color(t.text_dim)));
            for (c_idx, node) in table.header_tree.iter_mut().enumerate() {
                let width = (node.leaf_count() as f32) * 116.0 - 4.0;
                ui.push_id(("wb_hdr", c_idx), |ui| {
                    if ui.add_sized([width.max(100.0), 24.0], egui::TextEdit::singleline(&mut node.label_id)).changed() {
                        changed = true;
                    }
                });
            }
        });

        let stacked = table.stacked_leaf_headers_id();
        if stacked.iter().any(|h| h.contains(" -- ")) {
            ui.horizontal(|ui| {
                ui.add_sized([34.0, 18.0], egui::Label::new(""));
                for h in &stacked {
                    ui.add_sized([112.0, 18.0], egui::Label::new(RichText::new(h).font(FontId::proportional(9.5)).color(t.accent)));
                }
            });
        }

        ui.separator();

        // Data rows
        let mut remove_row: Option<usize> = None;
        let total_rows = table.rows.len();
        let footer_start = total_rows.saturating_sub(table.footer_row_count);
        for (r_idx, row) in table.rows.iter_mut().enumerate() {
            let is_footer = r_idx >= footer_start && table.footer_row_count > 0;
            ui.push_id(("wb_row", r_idx), |ui| {
                ui.horizontal(|ui| {
                    let row_lbl = if is_footer { format!("Σ{}", r_idx + 1) } else { format!("{}", r_idx + 1) };
                    ui.add_sized(
                        [34.0, 22.0],
                        egui::Label::new(RichText::new(row_lbl).font(FontId::proportional(10.0)).color(if is_footer {
                            t.accent
                        } else {
                            t.text_dim
                        })),
                    );
                    for (c_idx, cell) in row.iter_mut().enumerate() {
                        ui.push_id(("wb_cell", r_idx, c_idx), |ui| {
                            if ui.add_sized([112.0, 22.0], egui::TextEdit::singleline(cell)).changed() {
                                changed = true;
                            }
                        });
                    }
                    if ui.button("×").clicked() {
                        remove_row = Some(r_idx);
                    }
                });
            });
        }
        if let Some(r_idx) = remove_row {
            table.rows.remove(r_idx);
            changed = true;
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::i18n::tr(lang, "Notes & Source (Sumber / Catatan):")).font(semibold(10.5)).color(t.text_dim));
            if ui.button(crate::i18n::tr(lang, "+ Note")).clicked() {
                table.notes.push(TableNoteItem { kind: "Sumber".into(), text_id: String::new(), text_en: None });
                changed = true;
            }
        });
        let mut remove_note: Option<usize> = None;
        for (n_idx, note) in table.notes.iter_mut().enumerate() {
            ui.push_id(("wb_note", n_idx), |ui| {
                ui.horizontal(|ui| {
                    if ui.add(egui::TextEdit::singleline(&mut note.kind).desired_width(90.0)).changed() {
                        changed = true;
                    }
                    if ui.add(egui::TextEdit::singleline(&mut note.text_id).desired_width(360.0)).changed() {
                        changed = true;
                    }
                    if ui.button("×").clicked() {
                        remove_note = Some(n_idx);
                    }
                });
            });
        }
        if let Some(n_idx) = remove_note {
            table.notes.remove(n_idx);
            changed = true;
        }
    });

    changed
}

// ============================================================================
// 3. Chart Sheet Editor
// ============================================================================

fn render_chart_sheet_editor(ui: &mut Ui, sheet: &mut WorkbookSheet, t: &Tokens, lang: &str) -> bool {
    let mut changed = false;
    let chart = sheet.chart.get_or_insert_with(|| pubgen_core::ChartData {
        archetype: "bar".into(),
        title_id: sheet.title_id.clone(),
        title_en: sheet.title_en.clone(),
        subtitle_id: None,
        subtitle_en: None,
        categories: vec!["2022".into(), "2023".into(), "2024".into()],
        series: vec![pubgen_core::ChartSeries { name: "Seri 1".into(), values: vec![10.0, 20.0, 30.0] }],
        map_geojson_id: None,
    });
    chart.title_id = sheet.title_id.clone();
    chart.title_en = sheet.title_en.clone();

    egui::Frame::NONE
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.field_border))
        .corner_radius(CornerRadius::same(t.radius))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(crate::i18n::tr(lang, "Archetype:")).font(semibold(10.5)).color(t.text_dim));
                crate::widgets::ComboBox::from_id_salt(("wb_chart_arch", &sheet.id)).selected_text(&chart.archetype).width(130.0).show_ui(ui, |ui| {
                    for arch in ["bar", "line", "pie", "grouped_bar", "stacked_bar", "area", "map"] {
                        if ui.selectable_label(chart.archetype == arch, arch).clicked() {
                            chart.archetype = arch.into();
                            changed = true;
                        }
                    }
                });

                ui.separator();
                if ui.button(format!("+ {}", crate::i18n::tr(lang, "Category"))).clicked() {
                    let idx = chart.categories.len() + 1;
                    chart.categories.push(format!("Item {idx}"));
                    for s in &mut chart.series {
                        s.values.push(0.0);
                    }
                    changed = true;
                }
                if ui.button(format!("+ {}", crate::i18n::tr(lang, "Series"))).clicked() {
                    let idx = chart.series.len() + 1;
                    let len = chart.categories.len();
                    chart.series.push(pubgen_core::ChartSeries { name: format!("Seri {idx}"), values: vec![0.0; len] });
                    changed = true;
                }
            });
        });

    ui.add_space(4.0);

    ScrollArea::both().id_salt(("wb_chart_grid", &sheet.id)).show(ui, |ui| {
        // Series header row
        ui.horizontal(|ui| {
            ui.add_sized([120.0, 22.0], egui::Label::new(RichText::new("Kategori").font(semibold(10.5)).color(t.text_dim)));
            for (s_idx, s) in chart.series.iter_mut().enumerate() {
                ui.push_id(("wb_cs_hdr", s_idx), |ui| {
                    if ui.add_sized([110.0, 22.0], egui::TextEdit::singleline(&mut s.name)).changed() {
                        changed = true;
                    }
                });
            }
        });
        ui.separator();

        let mut remove_cat: Option<usize> = None;
        for c_idx in 0..chart.categories.len() {
            ui.push_id(("wb_ccat", c_idx), |ui| {
                ui.horizontal(|ui| {
                    if ui.add_sized([120.0, 22.0], egui::TextEdit::singleline(&mut chart.categories[c_idx])).changed() {
                        changed = true;
                    }
                    for (s_idx, s) in chart.series.iter_mut().enumerate() {
                        if s.values.len() <= c_idx {
                            s.values.resize(c_idx + 1, 0.0);
                        }
                        ui.push_id(("wb_cval", c_idx, s_idx), |ui| {
                            let val_id = ui.scope_id().with("buf");
                            let mut buf = ui.ctx().data(|d| d.get_temp::<String>(val_id)).unwrap_or_else(|| {
                                let v = s.values[c_idx];
                                if (v - v.round()).abs() < 1e-9 { format!("{}", v as i64) } else { format!("{v}") }
                            });
                            let resp = ui.add_sized([110.0, 22.0], egui::TextEdit::singleline(&mut buf));
                            if resp.gained_focus() {
                                ui.ctx().data_mut(|d| d.insert_temp(val_id, buf.clone()));
                            }
                            if resp.changed() {
                                if let Ok(v) = buf.trim().replace(',', ".").parse::<f64>() {
                                    s.values[c_idx] = v;
                                    changed = true;
                                }
                                ui.ctx().data_mut(|d| d.insert_temp(val_id, buf));
                            }
                            if resp.lost_focus() {
                                ui.ctx().data_mut(|d| d.remove::<String>(val_id));
                            }
                        });
                    }
                    if ui.button("×").clicked() {
                        remove_cat = Some(c_idx);
                    }
                });
            });
        }
        if let Some(c_idx) = remove_cat {
            chart.categories.remove(c_idx);
            for s in &mut chart.series {
                if c_idx < s.values.len() {
                    s.values.remove(c_idx);
                }
            }
            changed = true;
        }
    });

    changed
}

// ============================================================================
// 4. Cover & Metadata Sheet Editor (Replaces `Cover` XLSX Sheet)
// ============================================================================

fn render_cover_meta_sheet_editor(ui: &mut Ui, sheet: &mut WorkbookSheet, t: &Tokens, lang: &str) -> bool {
    let mut changed = false;
    let new_key_id = egui::Id::unique("wb_cover_new_key");
    let mut new_key = ui.ctx().data(|d| d.get_temp::<String>(new_key_id)).unwrap_or_default();

    ScrollArea::vertical().id_salt("wb_cover_kv_scroll").show(ui, |ui| {
        ui.label(
            RichText::new(crate::i18n::tr(lang, "Publication Cover & Metadata Key-Value Sheet (replaces the Cover XLSX worksheet):"))
                .font(FontId::proportional(11.0))
                .color(t.text_dim),
        );
        ui.add_space(6.0);

        let keys: Vec<String> = sheet.meta_kv.keys().cloned().collect();
        let mut remove_key: Option<String> = None;
        for k in keys {
            if let Some(val) = sheet.meta_kv.get_mut(&k) {
                ui.push_id(("wb_kv", &k), |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized([150.0, 22.0], egui::Label::new(RichText::new(&k).font(semibold(11.0)).color(t.text_strong)));
                        if ui.add_sized([360.0, 22.0], egui::TextEdit::singleline(val)).changed() {
                            changed = true;
                        }
                        if ui.button("×").clicked() {
                            remove_key = Some(k.clone());
                        }
                    });
                });
            }
        }
        if let Some(k) = remove_key {
            sheet.meta_kv.remove(&k);
            changed = true;
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut new_key).desired_width(150.0).hint_text(crate::i18n::tr(lang, "new_key (e.g. catalogue)")));
            if ui.button(format!("+ {}", crate::i18n::tr(lang, "Add Key"))).clicked() && !new_key.trim().is_empty() {
                sheet.meta_kv.entry(new_key.trim().to_string()).or_default();
                new_key.clear();
                changed = true;
            }
        });
    });

    ui.ctx().data_mut(|d| d.insert_temp(new_key_id, new_key));
    changed
}

// ============================================================================
// Helpers
// ============================================================================

fn make_new_sheet(workbook: &Workbook, kind: SheetKind) -> WorkbookSheet {
    let id = workbook.next_unique_id(kind.default_prefix());
    match kind {
        SheetKind::CoverMeta => WorkbookSheet::new_cover_meta(),
        SheetKind::Table => WorkbookSheet::new_table(id.clone(), format!("Tabel {id}")),
        SheetKind::Chart => WorkbookSheet::new_chart(id.clone(), format!("Grafik {id}")),
        SheetKind::RichDoc => WorkbookSheet::new_rich_doc(id.clone(), format!("Dokumen {id}")),
    }
}

fn sheet_badge(kind: SheetKind, t: &Tokens) -> (&'static str, Color32) {
    match kind {
        SheetKind::CoverMeta => ("COVER", t.text_strong),
        SheetKind::Table => ("TABLE", t.accent),
        SheetKind::Chart => ("CHART", t.success),
        SheetKind::RichDoc => ("WYSIWYG DOC", t.accent),
    }
}

fn sheet_short_icon(kind: SheetKind, t: &Tokens) -> (&'static str, Color32) {
    match kind {
        SheetKind::CoverMeta => ("📕", t.text_strong),
        SheetKind::Table => ("📊", t.text),
        SheetKind::Chart => ("📈", t.success),
        SheetKind::RichDoc => ("📝", t.accent),
    }
}

fn sync_sheet_payload_to_cache(
    sheet: &WorkbookSheet,
    cached_content: &mut Arc<std::collections::BTreeMap<String, Vec<u8>>>,
    content_files: &mut Vec<ContentItem>,
) {
    let target = sheet.virtual_source_path();
    let bytes = match sheet.kind {
        SheetKind::CoverMeta => return,
        SheetKind::Table => match &sheet.table {
            Some(tbl) => match tbl.to_csv_bytes() {
                Ok(b) => b,
                Err(_) => return,
            },
            None => return,
        },
        SheetKind::Chart => match sheet.chart_to_csv_bytes() {
            Ok(b) if !b.is_empty() => b,
            _ => return,
        },
        SheetKind::RichDoc => match &sheet.doc_id {
            Some(frag) => fragment_to_rtf(frag),
            None => return,
        },
    };
    let size = bytes.len();
    Arc::make_mut(cached_content).insert(target.clone(), bytes);
    if let Some(item) = content_files.iter_mut().find(|f| f.path == target) {
        item.size_bytes = size;
    } else {
        content_files.push(ContentItem { path: target, size_bytes: size });
    }
}

fn new_ui_card_from_sheet(sheet: &WorkbookSheet, kind: CardKind, page: usize, source_path: &str) -> PublicationCard {
    PublicationCard {
        kind,
        title: if sheet.title_id.trim().is_empty() { sheet.id.clone() } else { sheet.title_id.clone() },
        title_en: sheet.title_en.clone().unwrap_or_default(),
        chapter_id: sheet.id.clone(),
        source: if sheet.kind == SheetKind::CoverMeta { "Manual".into() } else { source_path.to_string() },
        page,
        ..PublicationCard::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wysiwyg_scratch_document_seeds_heading_styles_and_story() {
        let frag = FragmentDoc { story: starter_story("Kata Pengantar", "Isi dokumen."), assets: Vec::new() };
        let (doc, story_id, _frame_id) = build_wysiwyg_scratch_document("A02", &frag, 18.0, 18.0, 20.0, 20.0);
        assert!(doc.styles.para("Body").is_some());
        assert!(doc.styles.para("Heading 1").is_some());
        assert!(doc.styles.para("Heading 2").is_some());
        assert!(doc.styles.para("Heading 3").is_some());
        assert_eq!(doc.settings.primary_story, Some(story_id));
        let story = doc.story(story_id).expect("scratch story exists");
        assert!(story.text.contains("Kata Pengantar"));
        assert_eq!(story.paras[0].style, "Heading 1");
    }

    #[test]
    fn wysiwyg_scratch_document_autoflows_long_rtf_across_pages() {
        let long_body = (1..=120).map(|i| format!("Paragraf panjang ke-{i} untuk menguji aliran teks otomatis.")).collect::<Vec<_>>().join("\n");
        let frag = FragmentDoc { story: starter_story("Judul Panjang", &long_body), assets: Vec::new() };
        let (doc, story_id, _frame_id) = build_wysiwyg_scratch_document("R01", &frag, 18.0, 18.0, 20.0, 20.0);
        assert!(doc.page_count() > 1, "long RTF must autoflow across multiple pages");
        let story = doc.story(story_id).expect("scratch story exists");
        assert_eq!(story.frames.len(), doc.page_count());
        let composed = designcraft_compose::compose_story(&doc, story_id, &Default::default());
        assert!(composed.overset_at.is_none(), "autoflowed story must have no remaining overset");
    }

    #[test]
    fn sync_workbook_into_state_populates_cache_and_cards() {
        let mut state = OrchestratorWorkspaceState::default();
        state.cards.clear();
        state.workbook = Workbook::seed_for_profile("bps_dda");
        let report = sync_workbook_into_state(&mut state);
        assert_eq!(report.created, state.workbook.sheets.len());
        assert_eq!(state.cards.len(), state.workbook.sheets.len());
        assert!(state.cached_content.keys().any(|k| k.ends_with(".csv")));
        assert!(state.cached_content.keys().any(|k| k.ends_with(".rtf")));
    }

    #[test]
    fn ingest_report_automatically_populates_workbook_sheets() {
        let mut state = OrchestratorWorkspaceState::default();
        let report = pubgen_core::excel::IngestReport {
            profile_id: "bps_brs".into(),
            metadata: pubgen_core::PublicationMetadata {
                profile_id: "bps_brs".into(),
                layout: pubgen_core::PageLayout::Single,
                language: pubgen_core::Language::IdEn,
                title: "Publikasi Uji".into(),
                title_en: Some("Test Publication".into()),
                cards: vec![
                    pubgen_core::PublicationCard {
                        id: "01_01".into(),
                        kind: pubgen_core::CardKind::Table,
                        title: "Tabel 1.1 Penduduk".into(),
                        source: Some("csv/01_01.csv".into()),
                        card_source: None,
                        scope: pubgen_core::CardScope::NewPage,
                        settings: std::collections::BTreeMap::new(),
                    },
                    pubgen_core::PublicationCard {
                        id: "R01".into(),
                        kind: pubgen_core::CardKind::Narrative,
                        title: "Ulasan Singkat".into(),
                        source: Some("rtf/R01.rtf".into()),
                        card_source: None,
                        scope: pubgen_core::CardScope::NewPage,
                        settings: std::collections::BTreeMap::new(),
                    },
                ],
                extra: std::collections::BTreeMap::new(),
            },
            csv: vec![
                ("csv/01_01.csv".into(), b"Kategori,2024\nTotal,100\n".to_vec()),
                ("csv/R01.csv".into(), b"type,R01\nsource,rtf/R01.rtf\n".to_vec()),
            ],
            text: vec![("rtf/R01.rtf".into(), b"{\\rtf1\\ansi Ringkasan hasil.}".to_vec())],
            assets: Vec::new(),
            warnings: Vec::new(),
        };

        crate::dock::pubgen::workspace::apply_ingest_report_to_state(&mut state, "test.xlsx", &report, &[]);
        assert!(state.workbook.sheets.iter().any(|s| s.kind == SheetKind::CoverMeta));
        let tbl = state.workbook.sheets.iter().find(|s| s.id == "01_01").expect("table sheet hydrated");
        assert_eq!(tbl.kind, SheetKind::Table);
        assert_eq!(tbl.title_id, "Tabel 1.1 Penduduk");
        let doc = state.workbook.sheets.iter().find(|s| s.id == "R01").expect("rich doc sheet hydrated");
        assert_eq!(doc.kind, SheetKind::RichDoc);
        assert_eq!(doc.title_id, "Ulasan Singkat");
    }
}
