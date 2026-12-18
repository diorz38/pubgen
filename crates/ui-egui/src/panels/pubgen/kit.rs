//! Shared chrome for PubGen screens: one place for frames, tabs, badges and icon actions.

use egui::{CornerRadius, Margin, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::theme::Tokens;
use crate::widgets::{BUTTON_H, LABEL_SIZE};

/// Bordered toolbar strip used above editors and sheets.
pub fn toolbar_frame(t: &Tokens) -> egui::Frame {
    egui::Frame::NONE
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.field_border))
        .corner_radius(CornerRadius::same(t.radius.max(2)))
        .inner_margin(Margin::symmetric(8, 5))
}

/// Label in the standard UI size with a token colour.
pub fn ui_label(text: impl Into<String>, color: egui::Color32) -> RichText {
    RichText::new(text).size(LABEL_SIZE).color(color)
}

/// Small status/count badge using token fill and border.
pub fn badge(ui: &mut Ui, text: &str, color: egui::Color32) -> Response {
    let t = Tokens::get(ui.ctx());
    egui::Frame::NONE
        .fill(t.well)
        .stroke(Stroke::new(1.0, color))
        .corner_radius(CornerRadius::same(t.radius.max(2)))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| ui.label(ui_label(text, color)))
        .response
}

/// Icon-only action with translated tooltip and accessible name.
pub fn icon_button(ui: &mut Ui, icon: &str, tip: &str) -> Response {
    crate::icons::button(ui, icon, BUTTON_H, false, tip)
}

/// Close action shared by dialogs, cards and tabs.
pub fn close_button(ui: &mut Ui, tip: &str) -> Response {
    icon_button(ui, "close", tip)
}

/// Sheet/tab control: icon + label, selected state shown by fill, border and spoken role.
pub fn sheet_tab(ui: &mut Ui, label: &str, icon: Option<&str>, selected: bool, height: f32) -> Response {
    let t = Tokens::get(ui.ctx());
    let color = if selected { t.text_strong } else { t.text_dim };
    let galley = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(LABEL_SIZE), color);
    let icon_w = if icon.is_some() { 18.0 } else { 0.0 };
    let width = (galley.size().x + icon_w + 22.0).max(72.0);
    let (r, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if selected {
        ui.painter().rect_filled(r, CornerRadius::same(t.radius.max(2)), t.panel);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(t.radius.max(2)), t.hover);
    }
    let stroke = if selected { t.accent } else { t.border };
    ui.painter().rect_stroke(r, CornerRadius::same(t.radius.max(2)), Stroke::new(1.0, stroke), StrokeKind::Inside);
    let mut x = r.min.x + 8.0;
    if let Some(name) = icon {
        crate::icons::paint(ui.painter(), Rect::from_center_size(pos2(x + 7.0, r.center().y), vec2(14.0, 14.0)), name, color);
        x += icon_w;
    }
    ui.painter().with_clip_rect(r.shrink(2.0)).galley(pos2(x, r.center().y - galley.size().y / 2.0), galley, color);
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, enabled, selected, label));
    resp
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    /// Preview/rendering files whose colours describe user content, not interface chrome.
    const PREVIEW_FILES: &[&str] = &[
        "addon_maker/tabs.rs",
        "addons.rs",
        "header_footer.rs",
        "thumbnails.rs",
        "workspace/home.rs",
        "workspace/panels.rs",
        "workspace/tests.rs",
    ];

    fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect_rs(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }

    /// PubGen chrome must take colours and action buttons from the shared theme/widget layer.
    #[test]
    fn pubgen_chrome_uses_shared_colors_and_buttons() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/panels/pubgen");
        let mut files = Vec::new();
        collect_rs(&root, &mut files);
        assert!(!files.is_empty());

        let raw_colors = [concat!("Color32::", "from_"), concat!("Color32::", "WHITE"), concat!("Color32::", "BLACK")];
        let raw_button = concat!("egui::Button::", "new");
        for file in files {
            let rel = file.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
            if PREVIEW_FILES.contains(&rel.as_str()) {
                continue;
            }
            let src = std::fs::read_to_string(&file).unwrap();
            for (line_no, line) in src.lines().enumerate() {
                if raw_colors.iter().any(|pattern| line.contains(pattern)) {
                    panic!("{rel}:{}: raw colour; use Tokens::get(ui.ctx())", line_no + 1);
                }
                if line.contains(raw_button) && !line.contains(".frame(false)") {
                    panic!("{rel}:{}: raw button; use action_button / icons::button", line_no + 1);
                }
            }
        }
    }
}

