#[allow(clippy::wildcard_imports)]
use super::*;

const HOST_TABS_ID: &str = "pubgen_orchestrator_host_tabs";
const HOST_TAB_ACTION_ID: &str = "pubgen_orchestrator_host_tab_action";

#[derive(Clone, Debug, Default)]
pub struct HostTabs {
    pub titles: Vec<(String, bool)>,
    pub active: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum HostTabAction {
    Activate(usize),
    Close(usize),
    #[default]
    New,
    Open,
    OpenPath(std::path::PathBuf),
    Import,
    ImportPath(std::path::PathBuf),
    Save,
    ExportXlsx,
}

#[allow(deprecated)]
pub(crate) fn host_tabs_id() -> egui::Id {
    egui::Id::new(HOST_TABS_ID)
}

#[allow(deprecated)]
pub(crate) fn host_tab_action_id() -> egui::Id {
    egui::Id::new(HOST_TAB_ACTION_ID)
}

/// The Studio host declares the Orchestrator workspace tabs before the panel is drawn.
pub fn set_host_tabs(ctx: &egui::Context, titles: Vec<(String, bool)>, active: usize) {
    ctx.data_mut(|d| d.insert_temp(host_tabs_id(), HostTabs { titles, active }));
}

/// The tab bar's click, handled by the host after the frame (it owns the workspaces).
pub fn take_host_tab_action(ctx: &egui::Context) -> Option<HostTabAction> {
    ctx.data_mut(|d| d.remove_temp(host_tab_action_id()))
}

/// Trigger an action for the host tab controller (e.g. from File menu commands).
pub fn trigger_host_tab_action(ctx: &egui::Context, action: HostTabAction) {
    ctx.data_mut(|d| d.insert_temp(host_tab_action_id(), action));
    ctx.request_repaint();
}

/// Tab max width and close button padding around tab title, exactly matching Designcraft document tabs.
const ORCH_TAB_MAX_W: f32 = 260.0;
const ORCH_TAB_PAD: f32 = 44.0;

/// One dock tab: the metrics of DesignCraft's docked panel tabs (`panel_docking::dock_style`):
/// 27 px strip, proportional 12 px label inset 10 px, 1 px borders and no accent line.
pub(super) const DOCK_TAB_H: f32 = 27.0;
pub(super) const DOCK_TAB_LABEL: f32 = 12.0;
pub(super) const DOCK_TAB_PAD: f32 = 10.0;
/// Width of the collapse-to-icons button at the left of the dock's tab strip.
const DOCK_COLLAPSE_W: f32 = 18.0;

/// Lay out one dock tab label inside its tab: [`DOCK_TAB_PAD`] on the left, the rest for text.
/// At the default 320 px dock the three tabs are ~100 px wide, narrower than "Sources & Content",
/// "Profile & Execution" and "Translation Review" at [`DOCK_TAB_LABEL`], so the string is cut with
/// an ellipsis rather than painted over the neighbouring tab (the full label stays in the tooltip).
pub(super) fn dock_tab_label(ctx: &egui::Context, rect: Rect, text: &str, color: Color32) -> std::sync::Arc<egui::Galley> {
    let max_w = (rect.width() - DOCK_TAB_PAD).max(DOCK_TAB_LABEL);
    crate::rtl::truncated(ctx, text, FontId::proportional(DOCK_TAB_LABEL), color, max_w)
}

/// Paint a [`dock_tab_label`] galley with its left edge [`DOCK_TAB_PAD`] inside the tab.
fn paint_dock_tab_label(ui: &Ui, rect: Rect, galley: std::sync::Arc<egui::Galley>) {
    let pos = pos2(rect.min.x + DOCK_TAB_PAD, rect.center().y - galley.size().y / 2.0);
    // PLACEHOLDER keeps the colours the galley was laid out with (same as the host tab strip).
    ui.painter().galley(pos, galley, Color32::PLACEHOLDER);
}

/// Home screen scale — the same sizes `chrome::start_screen` uses for DesignCraft's own welcome
/// page, so both entry screens read as one product. (F5)
const HOME_TITLE: f32 = 24.0;
const HOME_SECTION: f32 = 15.0;
const HOME_BODY: f32 = 15.0;
const HOME_BUTTON: f32 = 14.0;
const HOME_TILE_RADIUS: f32 = 10.0;
const HOME_PILL_RADIUS: f32 = 16.0;

/// The width the expanded right dock opens at, and the range the divider may drag it to.
pub(super) fn default_right_dock_w() -> f32 {
    320.0
}
pub(super) const RIGHT_DOCK_MIN_W: f32 = 240.0;
pub(super) const RIGHT_DOCK_MAX_SHARE: f32 = 0.6;
/// Grab width of the divider between the centre column and the right dock.
pub(super) const DOCK_DIVIDER_W: f32 = 5.0;
/// Width of the collapsed right dock's icon strip.
pub(super) const RIGHT_DOCK_COLLAPSED_W: f32 = 38.0;

/// The dock width and divider width for the current screen: the stored width clamped to a share of the
/// window, or the icon strip when the dock is collapsed.
pub(super) fn dock_width(total_width: f32, dock_expanded: bool, stored_w: f32) -> (f32, f32) {
    if !dock_expanded {
        return (RIGHT_DOCK_COLLAPSED_W, 0.0);
    }
    let dock_max = (total_width * RIGHT_DOCK_MAX_SHARE).max(RIGHT_DOCK_MIN_W);
    (stored_w.clamp(RIGHT_DOCK_MIN_W, dock_max), DOCK_DIVIDER_W)
}

/// The three tab widths of the expanded dock's tab strip at `width`: two equal floors after the
/// collapse button, and the remainder for the last tab.
pub(super) fn dock_tab_widths(width: f32) -> (f32, f32, f32) {
    let remaining_w = (width - DOCK_COLLAPSE_W).max(100.0);
    let tab_w = (remaining_w / 3.0).floor();
    (tab_w, tab_w, (width - (DOCK_COLLAPSE_W + 2.0 * tab_w)).max(0.0))
}

/// Draws the workspace tab strip at the top of the Orchestrator panel, following Designcraft document tabs design.
pub(super) fn render_host_tabs(ui: &mut Ui, t: &Tokens, lang: &str) -> Option<HostTabAction> {
    let tabs: HostTabs = ui.ctx().data(|d| d.get_temp(host_tabs_id())).unwrap_or_default();
    if tabs.titles.is_empty() {
        return None;
    }

    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    let max_w = ORCH_TAB_MAX_W.min(bar.width());
    let close_label = crate::i18n::tr(lang, "Close");
    ui.painter().rect_filled(bar, 0.0, t.tab_strip);
    ui.painter().line_segment([bar.left_bottom(), bar.right_bottom()], Stroke::new(1.0, t.border));

    let mut x = bar.min.x;
    let mut action = None;

    for (index, (title, dirty)) in tabs.titles.iter().enumerate() {
        let is_active = index == tabs.active;
        let color = if is_active { t.text_strong } else { t.text_dim };
        let name = format!("{}{}", if *dirty { "*" } else { "" }, crate::rtl::isolate(title));
        let name_max = (max_w - ORCH_TAB_PAD).max(20.0);
        let galley = crate::rtl::truncated(ui.ctx(), &name, semibold(11.5), color, name_max);
        let elided = galley.elided;
        let w = (galley.size().x + ORCH_TAB_PAD).max(if is_active { 210.0 } else { 150.0 }).min(max_w);
        let r = Rect::from_min_size(pos2(x, bar.min.y), vec2(w, 28.0));

        let resp = ui.interact(r, ui.scope_id().with(("orchtab", index)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
        let resp = if elided {
            resp.on_hover_ui(|ui| {
                let _ = crate::rtl::label(ui, title);
            })
        } else {
            resp
        };

        ui.painter().rect_filled(r, 0.0, if is_active { t.panel } else { t.tab_strip });

        let cr = Rect::from_center_size(pos2(r.min.x + 18.0, r.center().y), vec2(14.0, 14.0));
        let cresp = ui.interact(cr, ui.scope_id().with(("orchclose", index)), Sense::click());
        cresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{close_label} {title}")));
        ui.painter().text(
            cr.center(),
            Align2::CENTER_CENTER,
            "×",
            FontId::proportional(14.0),
            if cresp.hovered() { t.text_strong } else { t.text_dim },
        );

        let text = ui.painter().with_clip_rect(r);
        // PLACEHOLDER keeps the token colour the galley was laid out with; WHITE here made the tab
        // label unreadable in the light themes.
        text.galley(pos2(r.min.x + 32.0, r.center().y - galley.size().y / 2.0), galley, Color32::PLACEHOLDER);
        ui.painter().line_segment([r.right_top(), r.right_bottom()], Stroke::new(1.0, t.border));

        if cresp.clicked() {
            action = Some(HostTabAction::Close(index));
        } else if resp.clicked() {
            action = Some(HostTabAction::Activate(index));
        }
        x += w;
    }

    action
}

use super::cover_sync::adopt_field;

pub(crate) fn sync_card_to_pubgen_state(
    card: &PublicationCard,
    state: &OrchestratorWorkspaceState,
    pubgen_st: &mut crate::dock::pubgen::state::PubgenState,
) {
    let clean_cover_label = |raw: &str| -> String {
        let trimmed = raw.trim();
        for prefix in [
            "Sampul Rilis:",
            "Sampul Publikasi:",
            "Sampul:",
            "Cover Release:",
            "Publication Cover:",
            "Cover:",
        ] {
            if let Some(rest) = trimmed.get(..prefix.len()).filter(|h| h.eq_ignore_ascii_case(prefix)).and_then(|_| trimmed.get(prefix.len()..)) {
                return rest.trim().to_string();
            }
        }
        trimmed.to_string()
    };
    let headline = card
        .settings
        .get("title")
        .or_else(|| card.settings.get("title1"))
        .map(|s| clean_cover_label(s))
        .unwrap_or_else(|| clean_cover_label(&card.title));
    if !headline.is_empty() {
        pubgen_st.cover_title = headline;
    } else if !state.meta_title.trim().is_empty() {
        pubgen_st.cover_title = clean_cover_label(&state.meta_title);
    }

    if !card.title_en.trim().is_empty() {
        pubgen_st.cover_title_en = clean_cover_label(&card.title_en);
    } else if let Some(ten) = card.settings.get("title_en") {
        pubgen_st.cover_title_en = clean_cover_label(ten);
    }

    if !card.cover_title2.trim().is_empty() {
        pubgen_st.cover_title2 = clean_cover_label(&card.cover_title2);
    } else if let Some(t2) = card.settings.get("title2").filter(|s| !s.trim().is_empty()) {
        pubgen_st.cover_title2 = clean_cover_label(t2);
    } else if !pubgen_st.cover_title_en.trim().is_empty() {
        pubgen_st.cover_title2.clear();
    }

    adopt_field(&mut pubgen_st.cover_year, &card.cover_year, &card.settings, "year");
    adopt_field(&mut pubgen_st.cover_volume, &card.cover_volume, &card.settings, "volume");
    adopt_field(&mut pubgen_st.cover_catalogue, &card.cover_catalogue, &card.settings, "catalogue");
    adopt_field(&mut pubgen_st.cover_code_num, &card.cover_code_num, &card.settings, "code");

    if !card.cover_pub_office.trim().is_empty() {
        pubgen_st.cover_agency_text = card.cover_pub_office.clone();
    } else if let Some(po) = card.settings.get("pub_office").or_else(|| card.settings.get("agency")) {
        pubgen_st.cover_agency_text = po.clone();
    } else if !state.meta_agency.trim().is_empty() {
        pubgen_st.cover_agency_text = state.meta_agency.clone();
    }

    adopt_field(&mut pubgen_st.cover_office_address, &card.cover_office_address, &card.settings, "office_address");

    pubgen_st.cover_style = card.cover_style_idx;
    let theme_labels = crate::dock::pubgen::covers::all_cover_theme_labels();
    let theme_label = card.settings.get("theme").map(String::as_str).unwrap_or(card.cover_theme_preset.as_str());
    if let Some(preset_idx) = theme_labels.iter().position(|l| l.eq_ignore_ascii_case(theme_label.trim())) {
        crate::dock::pubgen::covers::apply_cover_theme_preset(pubgen_st, preset_idx);
    } else {
        crate::dock::pubgen::covers::apply_cover_style_default_theme(pubgen_st);
    }
    if let Some(c) = card.settings.get("cover_color_primary").or_else(|| card.settings.get("primary")).filter(|s| !s.trim().is_empty()) {
        pubgen_st.cover_color_primary = c.clone();
    }
    if let Some(c) = card.settings.get("cover_color_accent").or_else(|| card.settings.get("accent")).filter(|s| !s.trim().is_empty()) {
        pubgen_st.cover_color_accent = c.clone();
    }
    if let Some(c) = card.settings.get("cover_color_dark").or_else(|| card.settings.get("dark")).filter(|s| !s.trim().is_empty()) {
        pubgen_st.cover_color_dark = c.clone();
    }
    pubgen_st.cover_add_map = card.cover_add_map;
    // The cover card's GeoJSON choice drives `apply_cover_map_overlay` at generation time;
    // without this copy every generated cover keeps the panel-default stock map.
    pubgen_st.cover_map_style = card.cover_map_style as usize;
    if card.cover_map_stock_idx == 999 && card.cover_map_custom_path.trim().is_empty() {
        // "Custom GeoJSON…" with no path is not a usable selection; fall back to stock.
        pubgen_st.cover_map_stock_idx = 0;
    } else {
        pubgen_st.cover_map_stock_idx = card.cover_map_stock_idx;
    }
    pubgen_st.cover_map_custom_path = card.cover_map_custom_path.clone();
    pubgen_st.cover_include_inside_back = card.cover_inside_back;

    if let Some(h) = card.settings.get("image_hero").or_else(|| card.settings.get("imagehero")).or_else(|| card.settings.get("image"))
        && !h.trim().is_empty()
    {
        pubgen_st.cover_image_skyline = h.clone();
    }
    if let Some(l) = card.settings.get("image_landscape").or_else(|| card.settings.get("imagelandscape")).or_else(|| card.settings.get("landscape"))
        && !l.trim().is_empty()
    {
        pubgen_st.cover_image_landscape = l.clone();
    }
    if let Some(lg) = card.settings.get("logo").or_else(|| card.settings.get("officelogo"))
        && !lg.trim().is_empty()
    {
        pubgen_st.cover_image_logo = lg.clone();
    }
    if let Some(ev) = card.settings.get("event_theme").or_else(|| card.settings.get("themeevent")).or_else(|| card.settings.get("backcover"))
        && !ev.trim().is_empty()
    {
        pubgen_st.cover_image_back = ev.clone();
    }
}

pub fn sync_external_workspace(
    ctx: &egui::Context,
    source_name: &str,
    metadata: &pubgen_core::PublicationMetadata,
    tm: &pubgen_core::TranslationMemory,
    csv: &[(String, Vec<u8>)],
    text: &[(String, Vec<u8>)],
    assets: &[(String, Vec<u8>)],
) {
    let mut state = get_state(ctx);
    state.view = OrchestratorView::Studio;
    let report = pubgen_core::excel::IngestReport {
        profile_id: metadata.profile_id.clone(),
        metadata: metadata.clone(),
        csv: csv.to_vec(),
        text: text.to_vec(),
        assets: assets.to_vec(),
        warnings: Vec::new(),
    };
    apply_ingest_report_to_state(&mut state, source_name, &report, &[]);
    // The package's own memory is loaded after the import reset, so opening a `.pubgen` keeps it.
    state.tm = tm.clone();
    crate::dock::pubgen::with_state(ctx, |pubgen_st| {
        crate::dock::pubgen::translate_stage::seed_pubgen_state(pubgen_st, &state.tm);
        if let Some(cov_card) = state.cards.iter().find(|c| c.kind == CardKind::Cover) {
            sync_card_to_pubgen_state(cov_card, &state, pubgen_st);
        }
    });
    set_state(ctx, state);
}

/// Restore an opened package's glossary after `sync_external_workspace` (T8): `open_pubgen`
/// reads `glossary.json`, so saving the package again keeps its terminology instead of
/// writing an empty glossary over it.
pub fn set_workspace_glossary(ctx: &egui::Context, entries: &[pubgen_core::GlossaryEntry]) {
    let mut state = get_state(ctx);
    state.glossary_pairs = entries.iter().map(|e| (e.source.clone(), e.target.clone())).collect();
    set_state(ctx, state);
}

#[derive(Clone, Copy)]
enum ProfileCardKind {
    Dda,
    Brs,
    General,
    GeneralReport,
}

fn render_profile_card(ui: &mut Ui, t: &Tokens, kind: ProfileCardKind, title: &str, subtitle: &str, spec: &str, accent: Color32) -> bool {
    let card_w = 230.0f32;
    let card_h = 165.0f32;
    let (rect, resp) = ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{title} — {subtitle}")));
    let hov = resp.hovered();

    let bg = if hov { t.hover } else { t.panel };
    let border_color = if hov { t.accent_strong } else { t.divider };
    ui.painter().rect(rect, 8.0, bg, Stroke::new(if hov { 1.5 } else { 1.0 }, border_color), egui::StrokeKind::Inside);

    // Mini preview canvas
    let prev_rect = Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(card_w - 20.0, 68.0));
    ui.painter().rect_filled(prev_rect, 4.0, if hov { Color32::from_black_alpha(40) } else { Color32::from_black_alpha(20) });

    let cx = prev_rect.center().x;
    let cy = prev_rect.center().y;

    match kind {
        ProfileCardKind::Dda => {
            // Two white facing pages
            let pw = 24.0f32;
            let ph = 40.0f32;
            let p_left = Rect::from_min_size(pos2(cx - pw - 2.0, cy - ph / 2.0), vec2(pw, ph));
            let p_right = Rect::from_min_size(pos2(cx + 2.0, cy - ph / 2.0), vec2(pw, ph));
            ui.painter().rect(p_left, 1.0, Color32::WHITE, Stroke::new(0.8, Color32::from_rgb(180, 180, 180)), egui::StrokeKind::Inside);
            ui.painter().rect(p_right, 1.0, Color32::WHITE, Stroke::new(0.8, Color32::from_rgb(180, 180, 180)), egui::StrokeKind::Inside);
            // Blue guide lines
            ui.painter()
                .line_segment([pos2(p_left.min.x + 4.0, p_left.max.y - 6.0), pos2(p_left.max.x - 4.0, p_left.max.y - 6.0)], Stroke::new(1.0, accent));
            ui.painter().line_segment(
                [pos2(p_right.min.x + 4.0, p_right.min.y + 6.0), pos2(p_right.max.x - 4.0, p_right.min.y + 6.0)],
                Stroke::new(1.0, accent),
            );
        }
        ProfileCardKind::Brs => {
            // Single page with blue header and orange accent
            let pw = 30.0f32;
            let ph = 42.0f32;
            let p = Rect::from_center_size(pos2(cx, cy), vec2(pw, ph));
            ui.painter().rect(p, 1.0, Color32::WHITE, Stroke::new(0.8, Color32::from_rgb(180, 180, 180)), egui::StrokeKind::Inside);
            let banner = Rect::from_min_size(p.min, vec2(pw, 10.0));
            ui.painter().rect_filled(banner, 1.0, Color32::from_rgb(0, 114, 188));
            ui.painter()
                .line_segment([pos2(p.min.x, p.min.y + 10.0), pos2(p.max.x, p.min.y + 10.0)], Stroke::new(1.0, Color32::from_rgb(245, 135, 31)));
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(p.min.x + 3.0, p.min.y + 14.0), vec2(pw - 6.0, 3.0)),
                0.0,
                Color32::from_rgb(190, 190, 190),
            );
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(p.min.x + 3.0, p.min.y + 20.0), vec2(pw - 6.0, 14.0)),
                0.0,
                Color32::from_rgb(230, 235, 245),
            );
        }
        ProfileCardKind::General => {
            // Single page with ruled lines
            let pw = 30.0f32;
            let ph = 42.0f32;
            let p = Rect::from_center_size(pos2(cx, cy), vec2(pw, ph));
            ui.painter().rect(p, 1.0, Color32::WHITE, Stroke::new(0.8, Color32::from_rgb(180, 180, 180)), egui::StrokeKind::Inside);
            for i in 0..4 {
                let ly = p.min.y + 9.0 + (i as f32 * 7.0);
                ui.painter().line_segment([pos2(p.min.x + 4.0, ly), pos2(p.max.x - 4.0, ly)], Stroke::new(0.8, Color32::from_rgb(210, 210, 210)));
            }
        }
        ProfileCardKind::GeneralReport => {
            // Cover-art page, a two-line centred chapter title and a black running footer.
            let pw = 30.0f32;
            let ph = 42.0f32;
            let p = Rect::from_center_size(pos2(cx, cy), vec2(pw, ph));
            ui.painter().rect(p, 1.0, Color32::WHITE, Stroke::new(0.8, Color32::from_rgb(180, 180, 180)), egui::StrokeKind::Inside);
            let band = Rect::from_min_size(p.min, vec2(pw, 9.0));
            ui.painter().rect_filled(band, 1.0, Color32::from_rgb(24, 24, 24));
            ui.painter().text(pos2(cx, p.min.y + 18.0), Align2::CENTER_CENTER, "BAB 01", semibold(5.0), Color32::BLACK);
            ui.painter().text(pos2(cx, p.min.y + 25.0), Align2::CENTER_CENTER, "Pendahuluan", semibold(4.0), Color32::BLACK);
            ui.painter().line_segment([pos2(p.min.x + 4.0, p.max.y - 5.0), pos2(p.max.x - 4.0, p.max.y - 5.0)], Stroke::new(1.0, Color32::BLACK));
        }
    }

    // Texts
    ui.painter().text(pos2(rect.center().x, rect.min.y + 90.0), Align2::CENTER_CENTER, title, semibold(12.0), t.text_strong);
    ui.painter().text(pos2(rect.center().x, rect.min.y + 112.0), Align2::CENTER_CENTER, subtitle, FontId::proportional(11.5), t.text_dim);
    ui.painter().text(pos2(rect.center().x, rect.min.y + 134.0), Align2::CENTER_CENTER, spec, semibold(11.0), accent);

    resp.clicked()
}

fn render_recent_documents(ui: &mut Ui, state: &mut OrchestratorWorkspaceState, t: &Tokens, lang: &str) {
    if state.recent_documents.is_empty() {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().min(720.0), 54.0), Sense::hover());
        ui.painter().rect(rect, 8.0, t.panel, Stroke::new(1.0, t.divider), egui::StrokeKind::Inside);
        let msg = crate::i18n::tr(lang, "No recent .pubgen files yet. Open a project file or import an XLSX to begin.");
        ui.painter().text(pos2(rect.min.x + 16.0, rect.center().y), Align2::LEFT_CENTER, msg, FontId::proportional(12.0), t.text_dim);
    } else {
        let mut clicked_doc: Option<String> = None;
        for path in &state.recent_documents {
            let filename = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.clone());
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(720.0), 44.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, filename.clone()));
            let hov = resp.hovered();
            ui.painter().rect(
                rect,
                6.0,
                if hov { t.hover } else { t.panel },
                Stroke::new(1.0, if hov { t.accent_strong } else { t.divider }),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(pos2(rect.min.x + 14.0, rect.min.y + 14.0), Align2::LEFT_CENTER, &filename, semibold(12.0), t.text_strong);
            ui.painter().text(pos2(rect.min.x + 14.0, rect.min.y + 30.0), Align2::LEFT_CENTER, path, FontId::proportional(11.0), t.text_dim);
            if resp.clicked() {
                clicked_doc = Some(path.clone());
            }
            ui.add_space(4.0);
        }
        if let Some(doc) = clicked_doc {
            let p = std::path::Path::new(&doc);
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            if ext == "pubgen" && p.is_file() {
                trigger_host_tab_action(ui.ctx(), HostTabAction::OpenPath(p.to_path_buf()));
            } else if (ext == "xlsx" || ext == "xlsm") && p.is_file() {
                trigger_host_tab_action(ui.ctx(), HostTabAction::ImportPath(p.to_path_buf()));
            } else {
                state.execution_log.push(format!("[{}] {}", format_now(), crate::i18n::tr(lang, "Opening file {path}").replace("{path}", &doc)));
                state.view = OrchestratorView::Studio;
            }
        }
    }
}

fn pgs_orchestrator_home_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let key = egui::Id::unique("pgs_orchestrator_home_logo");
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        return Some(tex);
    }
    let bytes: &[u8] = include_bytes!("../../../../../../assets/app-icon/pgs_icon.png");
    let pm = designcraft_render::decode_pixmap_page(bytes, 0)?;
    let ci = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data_as_u8_slice());
    let fitted = crate::widgets::fit_texture(ci, 128);
    let tex = ctx.load_texture("pgs_orchestrator_home_logo", fitted, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(key, tex.clone()));
    Some(tex)
}

/// Where a bundled sample workbook can live: the repository layout a checkout has, and the flat layout the
/// Windows package ships at `samples\<profile>`, so the sample buttons work in a portable app too.
pub(super) fn sample_file_candidates(relative: &str) -> Vec<std::path::PathBuf> {
    let mut candidates = vec![std::path::Path::new("plan/pubgen/samples").join(relative), std::path::Path::new("samples").join(relative)];
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("samples").join(relative));
    }
    candidates.push(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plan/pubgen/samples").join(relative));
    candidates
}

/// First candidate of [`sample_file_candidates`] that exists, repository layout first.
pub(super) fn bundled_sample_file(relative: &str) -> Option<std::path::PathBuf> {
    sample_file_candidates(relative).into_iter().find(|path| path.is_file())
}

/// Seeds `state.cards` from `pubgen_core::ProfileService::seed_cards` when the workspace
/// has no cards yet or has not been modified (`!state.is_dirty`), allowing blank projects
/// to start without an `.xlsx` workbook.
pub fn seed_workspace_from_profile(state: &mut OrchestratorWorkspaceState, profile_id: &str) {
    if !state.cards.is_empty() && state.is_dirty {
        return;
    }
    state.cards.clear();
    let seeded = pubgen_core::ProfileService::seed_cards_with_addons(profile_id, pubgen_core::addons::default_addons_dir().as_deref());
    for (idx, core_card) in seeded.into_iter().enumerate() {
        let kind = match core_card.kind {
            pubgen_core::CardKind::Cover => CardKind::Cover,
            pubgen_core::CardKind::Toc => CardKind::Toc,
            pubgen_core::CardKind::Table => CardKind::Table,
            pubgen_core::CardKind::Chart => CardKind::Chart,
            pubgen_core::CardKind::MapChart => CardKind::MapChart,
            pubgen_core::CardKind::Narrative => CardKind::Narrative,
            pubgen_core::CardKind::Image => CardKind::Image,
            pubgen_core::CardKind::Divider => CardKind::Divider,
        };
        let is_new_page = matches!(core_card.scope, pubgen_core::CardScope::NewPage);
        let mut card = PublicationCard::new_with(kind, &core_card.title, "Starter template", "Manual", idx + 1, is_new_page);
        card.chapter_id = core_card.id;
        for (k, v) in core_card.settings {
            if let Some(s) = v.as_str() {
                card.settings.insert(k, s.to_string());
            } else {
                card.settings.insert(k, v.to_string());
            }
        }
        state.cards.push(card);
    }
    state.is_dirty = true;
    refresh_detected_slots(state);
}

pub fn render_orchestrator_home(_app: &mut DesignApp, ui: &mut Ui, state: &mut OrchestratorWorkspaceState, t: &Tokens, lang: &str) {
    let r = ui.available_rect_before_wrap();
    ui.painter().rect_filled(r, 0.0, t.panel_darker);

    ScrollArea::vertical().id_salt("pubgen_home_scroll").auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(32.0);
        let max_w = 980.0f32.min(ui.available_width() - 64.0);
        ui.horizontal(|ui| {
            ui.add_space(32.0);
            ui.allocate_ui_with_layout(vec2(max_w, 0.0), Layout::top_down(Align::Min), |ui| {
                // HERO
                ui.horizontal(|ui| {
                    let (icon_r, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
                    if let Some(tex) = pgs_orchestrator_home_logo_texture(ui.ctx()) {
                        ui.painter().image(tex.id(), icon_r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                    } else {
                        ui.painter().rect_filled(icon_r, HOME_TILE_RADIUS, t.accent_strong);
                        crate::icons::paint(ui.painter(), icon_r.shrink(11.0), "panel-pages", Color32::WHITE);
                    }
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(crate::i18n::tr(lang, "Welcome to Publication Orchestrator"))
                                .font(semibold(HOME_TITLE))
                                .color(t.text_strong),
                        );
                        let subtitle = crate::i18n::tr(lang, "Page layout for print and screen — fast, open and scriptable.");
                        ui.label(RichText::new(subtitle).size(HOME_BODY).color(t.text_dim));
                    });
                });

                ui.add_space(24.0);

                // ACTIONS ROW
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let open_label = crate::i18n::tr(lang, "Open file (.pubgen)");
                    if ui
                        .add(
                            egui::Button::new(RichText::new(open_label).size(HOME_BUTTON).color(Color32::WHITE))
                                .fill(t.accent_strong)
                                .corner_radius(HOME_PILL_RADIUS)
                                .min_size(vec2(0.0, 32.0)),
                        )
                        .clicked()
                    {
                        trigger_host_tab_action(ui.ctx(), HostTabAction::Open);
                    }

                    let import_label = crate::i18n::tr(lang, "Import Manifest (XLSX)");
                    if ui
                        .add(
                            egui::Button::new(RichText::new(import_label).size(HOME_BUTTON))
                                .corner_radius(HOME_PILL_RADIUS)
                                .min_size(vec2(0.0, 32.0)),
                        )
                        .clicked()
                    {
                        trigger_host_tab_action(ui.ctx(), HostTabAction::Import);
                    }

                    let brs_label = crate::i18n::tr(lang, "Sample BRS");
                    if ui
                        .add(egui::Button::new(RichText::new(brs_label).size(HOME_BUTTON)).corner_radius(HOME_PILL_RADIUS).min_size(vec2(0.0, 32.0)))
                        .clicked()
                    {
                        let sample = bundled_sample_file("brs/ntp202610.xlsx");
                        if let Some(sample) = sample {
                            trigger_host_tab_action(ui.ctx(), HostTabAction::ImportPath(sample));
                        } else {
                            state.selected_profile = "bps_brs".into();
                            state.page_layout_facing = true;
                            state.view = OrchestratorView::Studio;
                        }
                    }

                    let dda_label = crate::i18n::tr(lang, "Sample DDA");
                    if ui
                        .add(egui::Button::new(RichText::new(dda_label).size(HOME_BUTTON)).corner_radius(HOME_PILL_RADIUS).min_size(vec2(0.0, 32.0)))
                        .clicked()
                    {
                        let sample = bundled_sample_file("SINGLE_LANG/BAB_02_2025.xlsx");
                        if let Some(sample) = sample {
                            trigger_host_tab_action(ui.ctx(), HostTabAction::ImportPath(sample));
                        } else {
                            state.selected_profile = "bps_dda".into();
                            state.page_layout_facing = true;
                            state.view = OrchestratorView::Studio;
                        }
                    }
                    if !state.cards.is_empty() {
                        let studio_label = crate::i18n::tr(lang, "Open Active Studio");
                        if ui
                            .add(
                                egui::Button::new(RichText::new(studio_label).size(HOME_BUTTON).color(t.success))
                                    .corner_radius(HOME_PILL_RADIUS)
                                    .min_size(vec2(0.0, 32.0)),
                            )
                            .clicked()
                        {
                            state.view = OrchestratorView::Studio;
                        }
                    }

                    let addons_label = "Add-ons & Market";
                    if ui
                        .add(
                            egui::Button::new(RichText::new(addons_label).size(HOME_BUTTON))
                                .corner_radius(HOME_PILL_RADIUS)
                                .min_size(vec2(0.0, 32.0)),
                        )
                        .clicked()
                    {
                        state.view = OrchestratorView::Addons;
                    }
                });

                ui.add_space(28.0);

                // SECTION: PUBLICATION PROFILES
                let sec_prof = crate::i18n::tr(lang, "Publication Profiles");
                ui.label(RichText::new(sec_prof).font(semibold(HOME_SECTION)).color(t.text_strong));
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;

                    // 1. DDA BPS
                    if render_profile_card(ui, t, ProfileCardKind::Dda, "DDA BPS", "Daerah Dalam Angka", "A4 (210 × 297 mm) • Facing Pages", t.accent)
                    {
                        state.selected_profile = "bps_dda".into();
                        state.page_layout_facing = true;
                        state.paper_size = "A4 (210 x 297 mm)".into();
                        seed_workspace_from_profile(state, "bps_dda");
                        state.view = OrchestratorView::Studio;
                    }

                    // 2. BRS BPS
                    if render_profile_card(
                        ui,
                        t,
                        ProfileCardKind::Brs,
                        "BRS BPS",
                        "Berita Resmi Statistik",
                        "A4 (210 × 297 mm) • Single Page",
                        t.live_corner,
                    ) {
                        state.selected_profile = "bps_brs".into();
                        state.page_layout_facing = false;
                        state.paper_size = "A4 (210 x 297 mm)".into();
                        seed_workspace_from_profile(state, "bps_brs");
                        state.view = OrchestratorView::Studio;
                    }

                    // 3. General
                    let gen_sub = crate::i18n::tr(lang, "Generic Publication Report");
                    if render_profile_card(ui, t, ProfileCardKind::General, "General", gen_sub, "A4 (210 × 297 mm) • Single Page", t.text_dim) {
                        state.selected_profile = "generic_report".into();
                        state.page_layout_facing = false;
                        state.paper_size = "A4 (210 x 297 mm)".into();
                        seed_workspace_from_profile(state, "generic_report");
                        state.view = OrchestratorView::Studio;
                    }

                    // 4. BPS General Report
                    let gr_sub = crate::i18n::tr(lang, "BPS General Publication Report");
                    if render_profile_card(
                        ui,
                        t,
                        ProfileCardKind::GeneralReport,
                        "BPS General Report",
                        gr_sub,
                        "A4 (210 × 297 mm) • Facing Pages",
                        t.text_strong,
                    ) {
                        state.selected_profile = "bps_general_report".into();
                        state.page_layout_facing = true;
                        state.paper_size = "A4 (210 x 297 mm)".into();
                        seed_workspace_from_profile(state, "bps_general_report");
                        state.view = OrchestratorView::Studio;
                    }
                });

                ui.add_space(28.0);

                // SECTION: RECENT OPENED DOCUMENTS
                let sec_rec = crate::i18n::tr(lang, "Recent Opened Documents (*.pubgen)");
                ui.label(RichText::new(sec_rec).font(semibold(HOME_SECTION)).color(t.text_strong));
                ui.add_space(10.0);

                render_recent_documents(ui, state, t, lang);
                ui.add_space(32.0);
            });
        });
    });
}

/// Main entry point for rendering the Orchestrator workspace inside CentralPanel.
pub fn show(app: &mut DesignApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let lang = app.ui.language.clone();
    if let Some(action) = render_host_tabs(ui, &t, &lang) {
        ui.ctx().data_mut(|d| d.insert_temp(host_tab_action_id(), action));
    }
    let mut state = ui.ctx().data_mut(|d| d.remove_temp::<OrchestratorWorkspaceState>(workspace_state_id())).unwrap_or_default();

    // Poll the in-flight worksheet translation job every frame (T7). The button lives in
    // the Studio view, so a job can only exist there.
    if state.view == OrchestratorView::Studio {
        poll_translate_job(&mut state, app, ui.ctx());
    }

    // Query Cloudflare AI cover quota on initial workspace mount if credentials exist in .env / prefs.
    let checked_cover_quota = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::unique("pubgen_cf_quota_initial_queried"))).unwrap_or(false);
    if !checked_cover_quota {
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("pubgen_cf_quota_initial_queried"), true));
        let acct = crate::dock::pubgen::ai_cover::AiCoverSetupDialog::cover_credentials(&app.session.prefs).and_then(|c| c.cloudflare_account_id());
        if let Some(acct) = acct {
            let ctx = ui.ctx().clone();
            let _ = std::thread::Builder::new().name("pubgen-cf-quota-init".into()).spawn(move || {
                if let Some(neurons) = designcraft_imagegen::quota::check_remaining(&acct) {
                    let covers = (neurons / designcraft_imagegen::quota::NEURONS_PER_COVER).max(0.0) as u64;
                    crate::dock::pubgen::with_state(&ctx, |st| {
                        st.cover_quota_covers = Some(covers);
                    });
                    ctx.request_repaint();
                }
            });
        }
    }

    if state.view == OrchestratorView::Home {
        render_orchestrator_home(app, ui, &mut state, &t, &lang);
        set_state(ui.ctx(), state);
        return;
    }

    if state.view == OrchestratorView::Addons {
        crate::dock::pubgen::addons::show_addons_page(app, ui, &mut state);
        set_state(ui.ctx(), state);
        return;
    }

    let avail_rect = ui.available_rect_before_wrap();
    let total_width = avail_rect.width();
    let total_height = avail_rect.height();

    // 2-Section Layout: the centre takes what is left; the right dock is either expanded to a
    // draggable width or collapsed to an icon strip.
    let (right_w, divider_w) = dock_width(total_width, state.right_dock_expanded, state.right_dock_w);
    let center_w = (total_width - right_w - divider_w).max(100.0);

    let (full_rect, _) = ui.allocate_exact_size(vec2(total_width, total_height), Sense::hover());
    let center_rect = Rect::from_min_size(full_rect.min, vec2(center_w, total_height));
    let divider_rect = Rect::from_min_size(pos2(center_rect.max.x, full_rect.min.y), vec2(divider_w, total_height));
    let right_rect = Rect::from_min_size(pos2(divider_rect.max.x, full_rect.min.y), vec2(right_w, total_height));

    // 1. CENTER PANEL: "Eksekusi & Verifikasi" (occupies the main canvas area)
    ui.scope_builder(egui::UiBuilder::new().max_rect(center_rect).layout(Layout::top_down(Align::Min)), |ui| {
        ui.set_clip_rect(center_rect.intersect(ui.clip_rect()));
        egui::Frame::NONE.fill(t.pasteboard).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
            let inner_w = (center_w - 28.0).max(100.0);
            let inner_h = (total_height - 20.0).max(100.0);
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            ui.set_height(inner_h);
            ui.set_max_height(inner_h);
            ui.vertical(|ui| {
                render_center_panel(app, ui, &mut state, &t, &lang);
            });
        });
    });

    // 2. Divider: drag to resize the dock, like DesignCraft's panel splitter.
    if state.right_dock_expanded && divider_w > 0.0 {
        let divider_resp = ui.interact(divider_rect, ui.scope_id().with("orch_right_dock_divider"), Sense::drag());
        divider_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::tr(&lang, "Resize panels")));
        let active = divider_resp.hovered() || divider_resp.dragged();
        ui.painter().rect_filled(divider_rect, CornerRadius::ZERO, if active { t.accent } else { t.border });
        if divider_resp.dragged() {
            state.right_dock_w = dock_width(total_width, true, state.right_dock_w - divider_resp.drag_delta().x).0;
        }
        divider_resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    }

    // 3. RIGHT DOCK PANEL: Tab 1 (Sumber & Konten) + Tab 2 (Profil, Slot & Eksekusi)
    ui.scope_builder(egui::UiBuilder::new().max_rect(right_rect).layout(Layout::top_down(Align::Min)), |ui| {
        ui.set_clip_rect(right_rect.intersect(ui.clip_rect()));
        egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.border)).show(ui, |ui| {
            ui.set_width(right_w);
            ui.set_max_width(right_w);
            ui.set_height(total_height);
            ui.set_max_height(total_height);
            if !state.right_dock_expanded {
                render_collapsed_dock(app, ui, &mut state, &t, right_w, total_height, &lang);
            } else {
                render_expanded_dock(app, ui, &mut state, &t, right_w, total_height, &lang);
            }
        });
    });

    // Render Card Edit modal if open
    if state.editing_card_idx.is_some() {
        render_card_edit_modal(app, ui.ctx(), &mut state, &t, &lang);
    }

    // Render Re-compilation Safety Guard Dialog if triggered
    if state.show_guard_dialog {
        render_guard_dialog(app, ui.ctx(), &mut state, &t, &lang);
    }

    // Render AI Translation Guard Dialog if triggered
    if state.show_translate_guard_dialog {
        render_translate_guard_dialog(app, ui.ctx(), &mut state, &t, &lang);
    }

    // Render Compile & Thumbnail Pre-warm Progress Modal if active
    if state.compile_progress.is_some() {
        render_compile_progress_modal(app, ui.ctx(), &mut state, &t, &lang);
    }

    // Render AI Quota Popup modal if triggered (0.8.4 parity)
    let quota_popup = crate::dock::pubgen::with_state(ui.ctx(), |st| st.ai_quota_popup.take());
    if quota_popup.is_some() {
        let mut temp_st = crate::dock::pubgen::PubgenState { ai_quota_popup: quota_popup, ..Default::default() };
        crate::dock::pubgen::widgets::ai_quota_popup_ui(&mut temp_st, ui, &t, &lang);
        if temp_st.ai_quota_popup.is_some() {
            crate::dock::pubgen::with_state(ui.ctx(), |st| st.ai_quota_popup = temp_st.ai_quota_popup);
        }
    }

    set_state(ui.ctx(), state);
}

/// Collapsed iconic right dock (InDesign parity: icon strip with expand toggle)
fn render_collapsed_dock(
    _app: &mut DesignApp,
    ui: &mut Ui,
    state: &mut OrchestratorWorkspaceState,
    t: &Tokens,
    width: f32,
    total_height: f32,
    lang: &str,
) {
    ui.set_width(width);
    ui.set_height(total_height);

    let tab_bar_height = DOCK_TAB_H;

    // Header strip with visible expand button
    let expand_btn = ui
        .add_sized(
            [width, tab_bar_height],
            egui::Button::new(RichText::new("«").font(semibold(12.0)).color(t.text_strong)).fill(t.tab_strip).frame(false),
        )
        .on_hover_text(format!("{} (Expand Panels)", crate::i18n::tr(lang, "Expand Panels")));
    expand_btn.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::tr(lang, "Expand Panels")));
    if expand_btn.clicked() {
        state.right_dock_expanded = true;
    }

    // Border line below the header
    let strip_rect = expand_btn.rect;
    ui.painter().line_segment([strip_rect.left_bottom(), strip_rect.right_bottom()], Stroke::new(1.0, t.border));

    ui.add_space(4.0);

    // Icon 1: Sumber & Konten
    let is_tab1 = state.right_dock_tab == OrchestratorRightTab::SumberKonten;
    let (r1, resp1) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
    let resp1 = resp1.on_hover_text(crate::i18n::tr(lang, "Sources & Content"));
    resp1.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, is_tab1, crate::i18n::tr(lang, "Sources & Content")));
    let btn1 = Rect::from_center_size(r1.center(), vec2(30.0, 30.0));
    if resp1.hovered() || is_tab1 {
        ui.painter().rect_filled(btn1, 3.0, if is_tab1 { t.panel_darker } else { t.hover });
    }
    if is_tab1 {
        ui.painter().rect_stroke(btn1, 3.0, Stroke::new(1.5, t.accent), StrokeKind::Inside);
    }
    let icon_box1 = Rect::from_center_size(btn1.center(), vec2(18.0, 18.0));
    crate::icons::paint(ui.painter(), icon_box1, "panel-articles", if is_tab1 { t.accent } else { t.icon });
    if resp1.clicked() {
        state.right_dock_tab = OrchestratorRightTab::SumberKonten;
        state.right_dock_expanded = true;
    }

    ui.add_space(2.0);

    // Icon 2: Profil & Eksekusi
    let is_tab2 = state.right_dock_tab == OrchestratorRightTab::ProfilEksekusi;
    let (r2, resp2) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
    let resp2 = resp2.on_hover_text(crate::i18n::tr(lang, "Profile & Execution"));
    resp2.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, is_tab2, crate::i18n::tr(lang, "Profile & Execution")));
    let btn2 = Rect::from_center_size(r2.center(), vec2(30.0, 30.0));
    if resp2.hovered() || is_tab2 {
        ui.painter().rect_filled(btn2, 3.0, if is_tab2 { t.panel_darker } else { t.hover });
    }
    if is_tab2 {
        ui.painter().rect_stroke(btn2, 3.0, Stroke::new(1.5, t.accent), StrokeKind::Inside);
    }
    let icon_box2 = Rect::from_center_size(btn2.center(), vec2(18.0, 18.0));
    crate::icons::paint(ui.painter(), icon_box2, "panel-properties", if is_tab2 { t.accent } else { t.icon });
    if resp2.clicked() {
        state.right_dock_tab = OrchestratorRightTab::ProfilEksekusi;
        state.right_dock_expanded = true;
    }

    ui.add_space(2.0);

    // Icon 3: Ulasan Terjemahan (T8 review pane)
    let is_tab3 = state.right_dock_tab == OrchestratorRightTab::Terjemahan;
    let (r3, resp3) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
    let resp3 = resp3.on_hover_text(crate::i18n::tr(lang, "Translation Review"));
    resp3.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, is_tab3, crate::i18n::tr(lang, "Translation Review")));
    let btn3 = Rect::from_center_size(r3.center(), vec2(30.0, 30.0));
    if resp3.hovered() || is_tab3 {
        ui.painter().rect_filled(btn3, 3.0, if is_tab3 { t.panel_darker } else { t.hover });
    }
    if is_tab3 {
        ui.painter().rect_stroke(btn3, 3.0, Stroke::new(1.5, t.accent), StrokeKind::Inside);
    }
    let icon_box3 = Rect::from_center_size(btn3.center(), vec2(18.0, 18.0));
    crate::icons::paint(ui.painter(), icon_box3, "panel-preflight", if is_tab3 { t.accent } else { t.icon });
    if resp3.clicked() {
        state.right_dock_tab = OrchestratorRightTab::Terjemahan;
        state.right_dock_expanded = true;
    }
}

/// Expanded right dock with tabs (InDesign parity: tab strip + collapse button)
fn render_expanded_dock(
    app: &mut DesignApp,
    ui: &mut Ui,
    state: &mut OrchestratorWorkspaceState,
    t: &Tokens,
    width: f32,
    total_height: f32,
    lang: &str,
) {
    ui.set_width(width);
    ui.set_height(total_height);

    let tab_bar_height = DOCK_TAB_H;
    let collapse_btn_w = DOCK_COLLAPSE_W;
    let (tab_w, tab2_w, tab3_w) = dock_tab_widths(width);

    // 1. Tab Bar strip
    let (strip, _) = ui.allocate_exact_size(vec2(width, tab_bar_height), Sense::hover());
    ui.painter().rect_filled(strip, 0.0, t.tab_strip);

    // Collapse to icons button on the left of the tab strip
    let collapse_rect = Rect::from_min_size(pos2(strip.min.x + 2.0, strip.min.y + 2.0), vec2(collapse_btn_w - 4.0, tab_bar_height - 4.0));
    let collapse_resp = ui
        .interact(collapse_rect, ui.scope_id().with("dock_collapse_btn"), Sense::click())
        .on_hover_text(format!("{} (Collapse to Icons)", crate::i18n::tr(lang, "Collapse to Icons")));
    collapse_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::tr(lang, "Collapse to Icons")));
    if collapse_resp.hovered() {
        ui.painter().rect_filled(collapse_rect, 3.0, t.hover);
    }
    let collapse_icon_rect = Rect::from_center_size(collapse_rect.center(), vec2(14.0, 14.0));
    crate::icons::paint(ui.painter(), collapse_icon_rect, "double-chevron-right", t.icon);
    if collapse_resp.clicked() {
        state.right_dock_expanded = false;
    }

    // Tab 1: Sumber & Konten
    let tab1_rect = Rect::from_min_size(pos2(strip.min.x + collapse_btn_w, strip.min.y), vec2(tab_w, tab_bar_height));
    let is_tab1 = state.right_dock_tab == OrchestratorRightTab::SumberKonten;
    let tab1_resp =
        ui.interact(tab1_rect, ui.scope_id().with("dock_tab_1"), Sense::click()).on_hover_text(crate::i18n::tr(lang, "Sources & Content"));
    tab1_resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, is_tab1, crate::i18n::tr(lang, "Sources & Content")));
    if is_tab1 {
        ui.painter().rect_filled(tab1_rect, 0.0, t.panel);
        ui.painter().line_segment([tab1_rect.left_top(), tab1_rect.left_bottom()], Stroke::new(1.0, t.border));
        ui.painter().line_segment([tab1_rect.right_top(), tab1_rect.right_bottom()], Stroke::new(1.0, t.border));
    } else {
        if tab1_resp.hovered() {
            ui.painter().rect_filled(tab1_rect, 0.0, t.hover);
        }
        ui.painter().line_segment([tab1_rect.left_bottom(), tab1_rect.right_bottom()], Stroke::new(1.0, t.border));
    }
    paint_dock_tab_label(
        ui,
        tab1_rect,
        dock_tab_label(ui.ctx(), tab1_rect, crate::i18n::tr(lang, "Sources & Content"), if is_tab1 { t.text_strong } else { t.text_dim }),
    );
    if tab1_resp.clicked() {
        state.right_dock_tab = OrchestratorRightTab::SumberKonten;
    }

    // Tab 2: Profil & Eksekusi
    let tab2_rect = Rect::from_min_size(pos2(strip.min.x + collapse_btn_w + tab_w, strip.min.y), vec2(tab2_w, tab_bar_height));
    let is_tab2 = state.right_dock_tab == OrchestratorRightTab::ProfilEksekusi;
    let tab2_resp =
        ui.interact(tab2_rect, ui.scope_id().with("dock_tab_2"), Sense::click()).on_hover_text(crate::i18n::tr(lang, "Profile & Execution"));
    tab2_resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, is_tab2, crate::i18n::tr(lang, "Profile & Execution")));
    if is_tab2 {
        ui.painter().rect_filled(tab2_rect, 0.0, t.panel);
        ui.painter().line_segment([tab2_rect.left_top(), tab2_rect.left_bottom()], Stroke::new(1.0, t.border));
        ui.painter().line_segment([tab2_rect.right_top(), tab2_rect.right_bottom()], Stroke::new(1.0, t.border));
    } else {
        if tab2_resp.hovered() {
            ui.painter().rect_filled(tab2_rect, 0.0, t.hover);
        }
        ui.painter().line_segment([tab2_rect.left_bottom(), tab2_rect.right_bottom()], Stroke::new(1.0, t.border));
    }
    paint_dock_tab_label(
        ui,
        tab2_rect,
        dock_tab_label(ui.ctx(), tab2_rect, crate::i18n::tr(lang, "Profile & Execution"), if is_tab2 { t.text_strong } else { t.text_dim }),
    );
    if tab2_resp.clicked() {
        state.right_dock_tab = OrchestratorRightTab::ProfilEksekusi;
    }

    // Tab 3: Ulasan Terjemahan (T8)
    let tab3_rect = Rect::from_min_size(pos2(strip.min.x + collapse_btn_w + 2.0 * tab_w, strip.min.y), vec2(tab3_w, tab_bar_height));
    let is_tab3 = state.right_dock_tab == OrchestratorRightTab::Terjemahan;
    let tab3_resp =
        ui.interact(tab3_rect, ui.scope_id().with("dock_tab_3"), Sense::click()).on_hover_text(crate::i18n::tr(lang, "Translation Review"));
    tab3_resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, is_tab3, crate::i18n::tr(lang, "Translation Review")));
    if is_tab3 {
        ui.painter().rect_filled(tab3_rect, 0.0, t.panel);
        ui.painter().line_segment([tab3_rect.left_top(), tab3_rect.left_bottom()], Stroke::new(1.0, t.border));
        ui.painter().line_segment([tab3_rect.right_top(), tab3_rect.right_bottom()], Stroke::new(1.0, t.border));
    } else {
        if tab3_resp.hovered() {
            ui.painter().rect_filled(tab3_rect, 0.0, t.hover);
        }
        ui.painter().line_segment([tab3_rect.left_bottom(), tab3_rect.right_bottom()], Stroke::new(1.0, t.border));
    }
    paint_dock_tab_label(
        ui,
        tab3_rect,
        dock_tab_label(ui.ctx(), tab3_rect, crate::i18n::tr(lang, "Translation Review"), if is_tab3 { t.text_strong } else { t.text_dim }),
    );
    if tab3_resp.clicked() {
        state.right_dock_tab = OrchestratorRightTab::Terjemahan;
    }

    // Line under the collapse button
    ui.painter().line_segment([strip.left_bottom(), pos2(strip.min.x + collapse_btn_w, strip.max.y)], Stroke::new(1.0, t.border));

    // 2. Tab Content Body
    egui::Frame::NONE.inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
        let body_w = (width - 20.0).max(60.0);
        let body_h = (total_height - tab_bar_height - 16.0).max(60.0);
        ui.set_width(body_w);
        ui.set_max_width(body_w);
        ui.set_height(body_h);
        ui.set_max_height(body_h);
        match state.right_dock_tab {
            OrchestratorRightTab::SumberKonten => {
                render_left_panel(app, ui, state, t, lang);
            }
            OrchestratorRightTab::ProfilEksekusi => {
                render_right_panel(app, ui, state, t, lang);
            }
            OrchestratorRightTab::Terjemahan => {
                // T8: review the AI drafts before a compile; the pane owns the memory so Accept
                // and Reject persist with the package.
                let mut dirty = state.is_dirty;
                crate::dock::pubgen::translate_stage::review_pane(ui, &mut state.tm, &mut dirty, lang);
                if dirty && !state.is_dirty {
                    for card in &mut state.cards {
                        if let Some(entry) = state.tm.lookup(&card.title)
                            && !entry.target.is_empty()
                        {
                            card.title_en = entry.target.clone();
                            card.settings.insert("title_en".into(), entry.target.clone());
                        }
                    }
                }
                state.is_dirty = dirty;
            }
        }
    });
}
