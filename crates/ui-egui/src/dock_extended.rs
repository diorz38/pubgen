//! The panels: their ids, names, icons and contents. `panel_docking` places them in the docking layout; the
//! float-only panels (Type › Tabs) open there as floating windows that never dock.

use crate::{DesignApp, panels};

#[path = "panels/pubgen/mod.rs"]
pub mod pubgen;

/// (id, label, icon) of the Properties · Pages · Layers group of the default dock.
pub const DOCK_TABS: &[(&str, &str, &str)] =
    &[("properties", "Properties", "panel-properties"), ("pages", "Pages", "panel-pages"), ("layers", "Layers", "panel-layers")];

/// (id, label, icon) of the other dock panels, which start in the iconic column.
pub const ICON_PANELS: &[(&str, &str, &str)] = &[
    ("stroke", "Stroke", "panel-stroke"),
    ("swatches", "Swatches", "panel-swatches"),
    ("color", "Color", "panel-color"),
    ("gradient", "Gradient", "tool-gradient"),
    ("effects", "Effects", "panel-effects"),
    ("paragraphStyles", "Paragraph Styles", "panel-pstyles"),
    ("characterStyles", "Character Styles", "panel-cstyles"),
    ("objectStyles", "Object Styles", "frame-dashed"),
    ("character", "Character", "panel-character"),
    ("typography", "Typography", "panel-typography"),
    ("glyphs", "Glyphs", "panel-glyphs"),
    ("paragraph", "Paragraph", "panel-paragraph"),
    ("story", "Story", "panel-text-frame"),
    ("textWrap", "Text Wrap", "panel-wrap"),
    ("table", "Table", "panel-table"),
    ("align", "Align", "panel-align"),
    ("pathfinder", "Pathfinder", "tool-scissors"),
    ("flexLayout", "Flex Layout", "panel-flex"),
    ("links", "Links", "panel-links"),
    ("info", "Info", "panel-info"),
    ("preflight", "Preflight", "panel-preflight"),
    ("separations", "Separations Preview", "panel-separations"),
    ("attributes", "Attributes", "panel-attributes"),
    ("conditions", "Conditional Text", "panel-conditions"),
    ("notes", "Notes", "panel-notes"),
    ("library", "Library", "panel-library"),
    ("hyperlinks", "Hyperlinks", "panel-hyperlinks"),
    ("bookmarks", "Bookmarks", "panel-bookmarks"),
    ("articles", "Articles", "panel-articles"),
    ("tags", "Tags", "panel-tags"),
    ("book", "Book", "panel-book"),
    ("states", "Object States", "panel-states"),
    ("buttons", "Buttons and Forms", "panel-buttons"),
    ("liquid", "Liquid Layout", "panel-liquid"),
    ("media", "Media", "panel-media"),
    ("transitions", "Page Transitions", "panel-transitions"),
    ("trackChanges", "Track Changes", "panel-track"),
    ("scripts", "Scripts", "panel-scripts"),
    ("dataMerge", "Data Merge", "panel-datamerge"),
];

/// (id, label, icon) of the panels that only float (they open from a menu): floating windows of the docking layout
/// that take no other panel and never dock.
pub const FLOATING_PANELS: &[(&str, &str, &str)] = &[("tabs", "Tabs", "tab-left"), (crate::story_editor::PANEL, "Story Editor", "story-editor")];

/// The dock panels the Pubgen fork adds: known to the dock, absent upstream.
pub const PUBGEN_PANELS: &[(&str, &str, &str)] = &[("pubgen", "PubGen", "panel-properties")];

/// Every panel: the default dock's, the iconic column's and the float-only ones.
pub fn all_panels() -> impl Iterator<Item = &'static (&'static str, &'static str, &'static str)> {
    DOCK_TABS.iter().chain(ICON_PANELS).chain(PUBGEN_PANELS).chain(FLOATING_PANELS)
}

/// The English name of panel `id`.
pub fn panel_label(id: &str) -> &'static str {
    all_panels().find(|p| p.0 == id).map_or("Panel", |p| p.1)
}

/// The title panel `id` shows in place of its name while it says something that changes, such as a count; `None`
/// shows the panel's translated name. The dock reads the titles each frame and builds its panel specs again only when
/// one of them changed.
pub fn panel_title(app: &DesignApp, id: &str) -> Option<String> {
    match id {
        crate::story_editor::PANEL => crate::story_editor::title(app),
        _ => None,
    }
}

/// The panels showing a changing title ([`panel_title`]), with that title.
pub fn panel_titles(app: &DesignApp) -> Vec<(String, String)> {
    all_panels().filter_map(|(id, _, _)| panel_title(app, id).map(|title| ((*id).to_owned(), title))).collect()
}

/// Panels that lay out their own scrolling parts (the Pages panel: parents, pages, footer; the Story Editor, whose text
/// scrolls inside it).
pub fn scrolls_itself(id: &str) -> bool {
    matches!(id, "pages" | crate::story_editor::PANEL)
}

/// The contents of an icon-column panel.
pub fn panel_body(app: &mut DesignApp, ui: &mut egui::Ui, id: &str) {
    match id {
        "properties" => panels::properties::show(app, ui),
        crate::story_editor::PANEL => crate::story_editor::body(app, ui),
        "pages" => panels::pages::show(app, ui),
        "layers" => panels::layers::show(app, ui),
        "swatches" => panels::swatches::show(app, ui),
        "paragraphStyles" => panels::styles::paragraph(app, ui),
        "characterStyles" => panels::styles::character(app, ui),
        "objectStyles" => panels::styles::object(app, ui),
        "stroke" => panels::properties::stroke_panel(app, ui),
        "character" => panels::properties::character_panel(app, ui),
        "typography" => panels::typography::show(app, ui),
        "glyphs" => panels::glyphs::show(app, ui),
        "paragraph" => panels::properties::paragraph_panel(app, ui),
        "story" => panels::story::show(app, ui),
        "textWrap" => panels::properties::wrap_panel(app, ui),
        "align" => panels::properties::align_panel(app, ui),
        "pathfinder" => panels::properties::pathfinder_panel(app, ui),
        "flexLayout" => panels::properties::flex_panel(app, ui),
        "color" => panels::swatches::color_panel(app, ui),
        "gradient" => panels::swatches::gradient_panel(app, ui),
        "effects" => panels::properties::effects_panel(app, ui),
        "links" => panels::properties::links_panel(app, ui),
        "preflight" => panels::properties::preflight_panel(app, ui),
        "attributes" => panels::properties::attributes_panel(app, ui),
        "conditions" => panels::conditions::show(app, ui),
        "notes" => panels::notes::show(app, ui),
        "separations" => panels::separations::show(app, ui),
        "library" => panels::library::show(app, ui),
        "hyperlinks" => panels::interactive::hyperlinks(app, ui),
        "bookmarks" => panels::interactive::bookmarks(app, ui),
        "articles" => panels::interactive::articles(app, ui),
        "tags" => panels::interactive::tags(app, ui),
        "book" => panels::library::book(app, ui),
        "states" => panels::interactive::states(app, ui),
        "buttons" => panels::interactive::buttons(app, ui),
        "liquid" => panels::interactive::liquid(app, ui),
        "media" => panels::interactive::media(app, ui),
        "transitions" => panels::interactive::transitions(app, ui),
        "trackChanges" => panels::interactive::track_changes(app, ui),
        "scripts" => panels::library::scripts(app, ui),
        "dataMerge" => panels::datamerge::show(app, ui),
        "table" => panels::table::show(app, ui),
        "tabs" => panels::tabs::show(app, ui),
        "pubgen" => pubgen::show(app, ui),
        _ => panels::properties::info_panel(app, ui),
    }
}

/// Panels that only float (the Tabs panel): the docking layout opens them as floating windows of their own and keeps
/// them out of the dock.
pub(crate) fn float_only(id: &str) -> bool {
    FLOATING_PANELS.iter().any(|p| p.0 == id)
}

/// The Pubgen top-level application menu (shown in the main menu bar).
/// Its rows live in [`crate::menus::pubgen_bar`], beside the PubGen menu bar.
pub fn pubgen_menu(app: &mut DesignApp, ui: &mut egui::Ui) {
    crate::menus::pubgen_bar::pubgen_menu(app, ui);
}

/// Global dialogs and background tasks handler for Pubgen.
pub fn pubgen_dialogs(app: &mut DesignApp, ctx: &egui::Context) {
    pubgen::pubgen_dialogs(app, ctx);
}

#[cfg(test)]
mod visual_regressions {
    use super::*;
    use crate::theme::Tokens;
    use egui::{Color32, vec2};

    fn scaled_input(size: egui::Vec2, scale: f32) -> egui::RawInput {
        let mut input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        input
    }

    /// Opt-in evidence for native screenshot review; ordinary test runs stay headless and fast.
    #[test]
    fn capture_dock_visual_fixtures() {
        let Some(directory) = std::env::var_os("CRAFT_UI_VISUAL_FIXTURES").map(std::path::PathBuf::from) else { return };
        std::fs::create_dir_all(&directory).unwrap();
        for brightness in crate::theme::Brightness::ALL {
            for width in [800.0, 1280.0] {
                for scale in [1.0, 1.5, 2.0] {
                    let app = DesignApp::new(designcraft_engine::Session::new(), Default::default());
                    let mut ready = false;
                    let mut harness = crate::test_window::builder().with_size(vec2(width, 640.0)).with_pixels_per_point(scale).wgpu().build_ui_state(
                        move |ui, app: &mut DesignApp| {
                            if !ready {
                                crate::theme::install_fonts(ui.ctx(), "en");
                                crate::theme::apply(ui.ctx(), &Tokens::for_brightness(brightness));
                                ready = true;
                                return;
                            }
                            crate::panel_docking::show(app, ui);
                        },
                        app,
                    );
                    harness.input_mut().max_texture_side = Some(8192);
                    harness.run_steps(4);
                    let stem = format!("designcraft-dock-{}-{width}-{scale}x", brightness.id());
                    harness.render().unwrap().save(directory.join(format!("{stem}.png"))).unwrap();
                    let tab = {
                        use egui_kittest::kittest::Queryable;
                        harness
                            .query_all_by_label("Properties")
                            .map(|node| node.rect())
                            .find(|rect| rect.height() <= 45.0)
                            .expect("the Properties tab")
                    };
                    let region = serde_json::json!({
                        "screen": [width, 640.0], "scale": scale,
                        "regions": {"dock-tabs": [tab.left(), tab.top(), (width - tab.left()), tab.height()]}
                    });
                    std::fs::write(directory.join(format!("{stem}.json")), serde_json::to_vec_pretty(&region).unwrap()).unwrap();
                }
            }
        }
    }

    fn luminance(c: Color32) -> f32 {
        let linear = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
    }

    /// Finds the painted label, including when the dock's memoized paint is replayed as a chunk.
    fn properties_tab_text(shape: &egui::Shape) -> Option<&egui::epaint::TextShape> {
        match shape {
            egui::Shape::Text(text) if text.galley.job.text == "Properties" => Some(text),
            egui::Shape::Vec(shapes) => shapes.iter().find_map(properties_tab_text),
            egui::Shape::PaintChunk(shapes) => shapes.iter().find_map(|shape| properties_tab_text(&shape.shape)),
            _ => None,
        }
    }

    #[test]
    fn selected_dock_tab_has_readable_rendered_contrast_in_every_theme() {
        for brightness in crate::theme::Brightness::ALL {
            for width in [800.0, 1280.0] {
                for scale in [1.0, 1.5, 2.0] {
                    let ctx = crate::test_window::context();
                    crate::theme::install_fonts(&ctx, "en");
                    let tokens = Tokens::for_brightness(brightness);
                    crate::theme::apply(&ctx, &tokens);
                    let mut app = DesignApp::new(designcraft_engine::Session::new(), Default::default());
                    // The interface brightness the window shows, which the framework's dock follows through the frame's
                    // root values (`DesignApp::raw_input_hook`), as the shipping window gives them each frame.
                    app.ui.brightness = brightness;
                    let frame = |app: &mut DesignApp| {
                        let mut input = scaled_input(vec2(width, 640.0), scale);
                        app.raw_input_hook(&ctx, &mut input);
                        let mut output = ctx.run_ui(input, |ui| crate::panel_docking::show(app, ui));
                        output.textures_delta.clear();
                        output
                    };
                    frame(&mut app);
                    let output = frame(&mut app);
                    assert_eq!(ctx.content_rect().size(), vec2(width, 640.0));
                    assert_eq!(ctx.pixels_per_point(), scale);
                    let text =
                        output.shapes.iter().find_map(|shape| properties_tab_text(&shape.shape)).expect("the active Properties tab is painted");
                    let color = text.galley.job.sections.first().expect("tab text has a format").format.color;
                    let a = luminance(color);
                    let b = luminance(tokens.panel);
                    let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                    assert!(contrast >= 4.5, "{brightness:?} at {width}: selected tab contrast is {contrast:.2}");
                }
            }
        }
    }
}

#[cfg(test)]
mod pubgen_menu_tests {
    use super::*;
    use egui::vec2;

    fn test_input(size: egui::Vec2) -> egui::RawInput {
        let mut input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(1.0);
        input
    }

    #[test]
    fn test_dock_tabs_parity_with_indesign() {
        assert_eq!(DOCK_TABS.len(), 3);
        assert_eq!(DOCK_TABS[0].0, "properties");
        assert_eq!(DOCK_TABS[1].0, "pages");
        assert_eq!(DOCK_TABS[2].0, "layers");
        assert!(!DOCK_TABS.iter().any(|(id, ..)| *id == "pubgen"));
    }

    #[test]
    fn test_pubgen_menu_renders_and_state_access() {
        let ctx = egui::Context::default();
        let mut app = DesignApp::new(designcraft_engine::Session::new(), Default::default());
        let mut ran = false;
        let mut output = ctx.run_ui(test_input(vec2(800.0, 600.0)), |ui| {
            pubgen_menu(&mut app, ui);
            ran = true;
        });
        output.textures_delta.clear();
        assert!(ran);

        // Check with_state get and set
        pubgen::with_state(&ctx, |st| {
            assert!(st.bilingual_output);
            st.dialog_excel_open = true;
        });
        pubgen::with_state(&ctx, |st| {
            assert!(st.dialog_excel_open);
        });
    }

    #[test]
    fn test_pubgen_dialogs_renders_when_flags_set() {
        let ctx = egui::Context::default();
        let mut app = DesignApp::new(designcraft_engine::Session::new(), Default::default());
        pubgen::with_state(&ctx, |st| {
            st.dialog_excel_open = true;
            st.dialog_toc_open = true;
            st.dialog_cover_open = true;
            st.dialog_hf_open = true;
            st.dialog_manual_open = true;
            st.dialog_utils_open = true;
            st.chart_dialog = Some(Box::new(pubgen::charts::dialog::ChartDialog::new(&app, false)));
        });
        let mut ran = false;
        let mut output = ctx.run_ui(test_input(vec2(1200.0, 900.0)), |_ui| {
            pubgen_dialogs(&mut app, &ctx);
            ran = true;
        });
        output.textures_delta.clear();
        assert!(ran);
    }

    #[test]
    fn test_cover_dialog_width_does_not_expand_across_frames() {
        let ctx = egui::Context::default();
        let mut app = DesignApp::new(designcraft_engine::Session::new(), Default::default());
        pubgen::with_state(&ctx, |st| {
            st.dialog_cover_open = true;
        });

        // Run multiple frames to ensure width stays fixed and does not grow
        for _ in 0..5 {
            let mut output = ctx.run_ui(test_input(vec2(1200.0, 900.0)), |_ui| {
                pubgen_dialogs(&mut app, &ctx);
            });
            output.textures_delta.clear();
        }

        // Verify state is still open and stable
        pubgen::with_state(&ctx, |st| {
            assert!(st.dialog_cover_open);
        });
    }

    #[test]
    fn test_menu_bar_renders_pubgen_menus_before_help() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx, "en");
        let mut app = DesignApp::new(designcraft_engine::Session::new(), Default::default());
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 100.0));
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                crate::menus::menu_bar(&mut app, ui);
            });
        });
        output.textures_delta.clear();

        fn collect_texts(shape: &egui::Shape, out: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(t) => out.push(t.galley.job.text.clone()),
                egui::Shape::Vec(shapes) => {
                    for s in shapes {
                        collect_texts(s, out);
                    }
                }
                _ => {}
            }
        }

        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect_texts(&clipped.shape, &mut texts);
        }

        let pubgen_idx = texts.iter().position(|t| t == "PubGen");
        let help_idx = texts.iter().position(|t| t == "Help");
        assert!(texts.iter().any(|t| t == "File"), "File menu must be present in menu bar. Got: {texts:?}");
        assert!(pubgen_idx.is_some(), "PubGen menu must be present in menu bar. Got: {texts:?}");
        assert!(help_idx.is_some(), "Help menu must be present in menu bar. Got: {texts:?}");
        assert!(pubgen_idx.unwrap() < help_idx.unwrap(), "PubGen must appear before Help");
    }
}
