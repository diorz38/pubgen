use super::state::AddonDraft;
use crate::DesignApp;
use crate::app::file_dialogs::Bound;
use crate::theme::Tokens;
use crate::widgets::ComboBox;
use egui::{Color32, Grid, RichText, Ui};
use pubgen_core::addons::{AddonThemePreset, HeaderFooterSpec, PageNumberingSpec, ParagraphLayoutSpec, SlotSpec};
use pubgen_core::profiles::{ProfileSector, parse_page_size_mm};
use pubgen_core::workspace::GlossaryEntry;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const VALID_PAGE_SIZES: &[&str] = &["A4", "B5", "A5", "Letter"];

pub fn show_package_info_tab(ui: &mut Ui, draft: &mut AddonDraft) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new("Package Metadata (addon.json)").size(14.0).strong().color(t.text_strong));
    ui.label(RichText::new("Identitas paket, kategori Add-ons Market (`provides`), dan batas arsip (maks 25 MB, tanpa API key/secret).").color(t.text_dim));
    ui.add_space(6.0);

    // Plain rows instead of a `Grid`: wrapped layouts inside a grid cell claim the
    // remaining height of the scroll content, which left huge blank gaps here.
    let content_width = ui.available_width();
    let label_width = 168.0_f32.min((content_width * 0.42).max(96.0));
    let field_width = (content_width - label_width - ui.spacing().item_spacing.x).clamp(140.0, 460.0);

    meta_row(ui, "Add-on ID", label_width, |ui| {
        if ui.add(egui::TextEdit::singleline(&mut draft.manifest.id).desired_width(field_width)).changed() {
            draft.profile.id = draft.manifest.id.clone();
            draft.dirty = true;
        }
    });

    meta_row(ui, "Display Name", label_width, |ui| {
        if ui.add(egui::TextEdit::singleline(&mut draft.manifest.name).desired_width(field_width)).changed() {
            draft.profile.name = draft.manifest.name.clone();
            draft.dirty = true;
        }
    });

    meta_row(ui, "Version (SemVer)", label_width, |ui| {
        if ui.add(egui::TextEdit::singleline(&mut draft.manifest.version).desired_width(field_width)).changed() {
            draft.dirty = true;
        }
    });

    meta_row(ui, "Min PGS Version", label_width, |ui| {
        let mut min_ver = draft.manifest.min_pgs_version.clone().unwrap_or_default();
        if ui.add(egui::TextEdit::singleline(&mut min_ver).desired_width(field_width)).changed() {
            draft.manifest.min_pgs_version = (!min_ver.trim().is_empty()).then_some(min_ver);
            draft.dirty = true;
        }
    });

    meta_row(ui, "Author / Instansi", label_width, |ui| {
        let mut author = draft.manifest.author.clone().unwrap_or_default();
        if ui.add(egui::TextEdit::singleline(&mut author).desired_width(field_width)).changed() {
            draft.manifest.author = (!author.trim().is_empty()).then_some(author);
            draft.dirty = true;
        }
    });

    meta_row(ui, "Short Note", label_width, |ui| {
        if ui.add(egui::TextEdit::singleline(&mut draft.manifest.note).desired_width(field_width)).changed() {
            draft.dirty = true;
        }
    });

    meta_row_top(ui, "Description", label_width, |ui| {
        if ui.add(egui::TextEdit::multiline(&mut draft.manifest.description).desired_width(field_width).desired_rows(4)).changed() {
            draft.profile.description = draft.manifest.description.clone();
            draft.dirty = true;
        }
    });

    meta_row_top(ui, "Provides (Market Categories)", label_width, |ui| {
        show_provides_toggles(ui, draft);
    });

    meta_row(ui, "Profile Sector", label_width, |ui| {
        show_sector_selector(ui, draft);
    });

    ui.add_space(8.0);
    ui.separator();
    ui.label(RichText::new("Bundle Components").size(13.0).strong().color(t.text_strong));
    ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut draft.has_profile, "profile.json + extensions.json").changed() {
            draft.manifest.profile = draft.has_profile.then(|| "profile.json".into());
            draft.dirty = true;
        }
        toggle_rel(ui, &mut draft.manifest.templates_dir, "templates", "Cover Templates", &mut draft.dirty);
        toggle_rel(ui, &mut draft.manifest.themes, "themes.json", "Color Themes", &mut draft.dirty);
        toggle_rel(ui, &mut draft.manifest.glossary, "glossary.json", "Glossary", &mut draft.dirty);
        toggle_rel(ui, &mut draft.manifest.maps_dir, "maps", "GeoJSON Maps", &mut draft.dirty);
        toggle_rel(ui, &mut draft.manifest.thumbs_dir, "previews", "Preview Images", &mut draft.dirty);
        toggle_rel(ui, &mut draft.manifest.ai_providers, "ai_providers.json", "AI Providers", &mut draft.dirty);
        toggle_rel(ui, &mut draft.manifest.ai_cover_presets, "ai_cover_presets.json", "AI Cover Presets", &mut draft.dirty);
    });
}

fn meta_row(ui: &mut Ui, label: &str, label_width: f32, add_contents: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        label_cell(ui, label, label_width);
        add_contents(ui);
    });
    ui.add_space(4.0);
}

fn meta_row_top(ui: &mut Ui, label: &str, label_width: f32, add_contents: impl FnOnce(&mut Ui)) {
    ui.horizontal_top(|ui| {
        label_cell(ui, label, label_width);
        add_contents(ui);
    });
    ui.add_space(4.0);
}

fn label_cell(ui: &mut Ui, label: &str, label_width: f32) {
    ui.allocate_ui_with_layout(
        egui::vec2(label_width, ui.spacing().interact_size.y),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(label_width);
            ui.label(label);
        },
    );
}

fn show_provides_toggles(ui: &mut Ui, draft: &mut AddonDraft) {
    ui.horizontal_wrapped(|ui| {
        for cat in ["Publication", "Maps", "Covers", "Themes", "Glossary", "AI Presets"] {
            let mut active = draft.manifest.provides.iter().any(|p| p == cat);
            if ui.checkbox(&mut active, cat).changed() {
                if active {
                    if !draft.manifest.provides.iter().any(|p| p == cat) {
                        draft.manifest.provides.push(cat.to_string());
                    }
                } else {
                    draft.manifest.provides.retain(|p| p != cat);
                }
                draft.dirty = true;
            }
        }
    });
}

fn show_sector_selector(ui: &mut Ui, draft: &mut AddonDraft) {
    ComboBox::from_id_salt("pg_am_sector_combo").selected_text(draft.profile.sector.label()).show_ui(ui, |ui| {
        for sec in [
            ProfileSector::BpsOfficial,
            ProfileSector::Government,
            ProfileSector::Corporate,
            ProfileSector::Academic,
            ProfileSector::Custom,
        ] {
            if ui.selectable_value(&mut draft.profile.sector, sec, sec.label()).changed() {
                draft.dirty = true;
            }
        }
    });
}

fn toggle_rel(ui: &mut Ui, field: &mut Option<String>, default_rel: &str, label: &str, dirty: &mut bool) {
    let mut enabled = field.is_some();
    if ui.checkbox(&mut enabled, label).changed() {
        *field = enabled.then(|| default_rel.to_string());
        *dirty = true;
    }
}

pub fn show_page_structure_tab(ui: &mut Ui, draft: &mut AddonDraft) {
    let t = Tokens::get(ui.ctx());
    if !draft.has_profile {
        ui.label(RichText::new("Enable `profile.json` in Tab 1 to configure geometry and style rules.").italics().color(t.text_dim));
        return;
    }

    ui.label(RichText::new("Page Geometry & Structure (Capability-Guarded)").size(14.0).strong().color(t.text_strong));
    ui.label(RichText::new("Seluruh opsi dipetakan langsung ke `pubgen-compile` agar hasil CLI & Studio identik.").color(t.text_dim));
    ui.add_space(6.0);

    show_geometry_section(ui, draft);
    ui.separator();
    show_typography_section(ui, draft);
    ui.separator();
    show_header_footer_section(ui, draft);
    ui.separator();
    show_table_styling_section(ui, draft);
}

fn show_geometry_section(ui: &mut Ui, draft: &mut AddonDraft) {
    ui.label(RichText::new("Paper, Margins & Flow").strong());
    Grid::new("pg_am_geom_grid").num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label("Paper Size");
        let is_preset = VALID_PAGE_SIZES.iter().any(|p| p.eq_ignore_ascii_case(&draft.profile.geometry.page_size));
        let combo_lbl = if is_preset { draft.profile.geometry.page_size.clone() } else { "Custom (mm)".into() };
        ComboBox::from_id_salt("pg_am_paper_combo").selected_text(&combo_lbl).show_ui(ui, |ui| {
            for &ps in VALID_PAGE_SIZES {
                if ui.selectable_value(&mut draft.profile.geometry.page_size, ps.to_string(), ps).changed() {
                    draft.dirty = true;
                }
            }
            if ui.selectable_label(!is_preset, "Custom (mm)").clicked() && is_preset {
                draft.profile.geometry.page_size = "180x250mm".into();
                draft.dirty = true;
            }
        });
        if !is_preset {
            ui.horizontal(|ui| {
                if ui.add(egui::TextEdit::singleline(&mut draft.profile.geometry.page_size).desired_width(110.0)).changed() {
                    draft.dirty = true;
                }
                if parse_page_size_mm(&draft.profile.geometry.page_size).is_none() {
                    ui.colored_label(Tokens::get(ui.ctx()).danger, "e.g. 180x250mm");
                }
            });
        }
        if ui.checkbox(&mut draft.profile.geometry.facing_pages, "Facing Pages (Spread)").changed() {
            draft.dirty = true;
        }
        if ui.checkbox(&mut draft.profile.structure.bilingual, "Bilingual (ID / EN)").changed() {
            draft.dirty = true;
        }
        ui.end_row();

        let m = &mut draft.profile.geometry.margins_mm;
        ui.label("Margin Top (mm)");
        if ui.add(egui::DragValue::new(&mut m.top).range(5.0..=80.0).speed(0.5)).changed() {
            draft.dirty = true;
        }
        ui.label("Margin Bottom (mm)");
        if ui.add(egui::DragValue::new(&mut m.bottom).range(5.0..=80.0).speed(0.5)).changed() {
            draft.dirty = true;
        }
        ui.end_row();

        ui.label("Margin Inside / Left (mm)");
        if ui.add(egui::DragValue::new(&mut m.inside).range(5.0..=80.0).speed(0.5)).changed() {
            draft.dirty = true;
        }
        ui.label("Margin Outside / Right (mm)");
        if ui.add(egui::DragValue::new(&mut m.outside).range(5.0..=80.0).speed(0.5)).changed() {
            draft.dirty = true;
        }
        ui.end_row();
    });

    ui.horizontal_wrapped(|ui| {
        let s = &mut draft.profile.structure;
        if ui.checkbox(&mut s.has_front_matter, "Front Matter / TOC").changed() {
            draft.dirty = true;
        }
        if ui.checkbox(&mut s.require_chapter_dividers, "Chapter Divider Pages").changed() {
            draft.dirty = true;
        }
        if ui.checkbox(&mut s.include_inside_cover, "Inside Cover").changed() {
            draft.dirty = true;
        }
        if ui.checkbox(&mut s.include_back_cover, "Back Cover").changed() {
            draft.dirty = true;
        }
        if ui.checkbox(&mut s.restart_body_numbering, "Restart Arabic Page 1 on Body").changed() {
            draft.dirty = true;
        }
    });

    let pn = draft.extensions.page_numbering.get_or_insert_with(PageNumberingSpec::default);
    ui.horizontal(|ui| {
        ui.label("Front Numbering:");
        let current = pn.front_matter_style.clone().unwrap_or_else(|| "lowerRoman".into());
        ComboBox::from_id_salt("pg_am_front_num_combo").selected_text(&current).show_ui(ui, |ui| {
            for opt in ["lowerRoman", "upperRoman", "arabic", "none"] {
                if ui.selectable_label(current == opt, opt).clicked() {
                    pn.front_matter_style = Some(opt.to_string());
                    draft.profile.structure.front_matter_numbering = match opt {
                        "none" => "none",
                        "arabic" => "arabic",
                        _ => "roman_lower",
                    }
                    .to_string();
                    draft.dirty = true;
                }
            }
        });
        if ui.checkbox(&mut pn.exclude_back_cover, "Exclude Back Cover from Page Numbering").changed() {
            draft.dirty = true;
        }
    });
}

fn show_typography_section(ui: &mut Ui, draft: &mut AddonDraft) {
    ui.label(RichText::new("Typography & Paragraph Layout").strong());
    let pl = draft.extensions.paragraph_layout.get_or_insert_with(ParagraphLayoutSpec::default);
    Grid::new("pg_am_typo_grid").num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label("Heading Font");
        if ui.text_edit_singleline(&mut draft.profile.typography.heading_font).changed() {
            pl.heading_font = Some(draft.profile.typography.heading_font.clone());
            draft.dirty = true;
        }
        ui.label("Body Font");
        if ui.text_edit_singleline(&mut draft.profile.typography.body_font).changed() {
            pl.body_font = Some(draft.profile.typography.body_font.clone());
            draft.dirty = true;
        }
        ui.end_row();

        let mut cols = i32::from(pl.columns);
        ui.label("Narrative Columns (1 or 2)");
        if ui.add(egui::DragValue::new(&mut cols).range(1..=2)).changed() {
            pl.columns = cols.clamp(1, 2) as u8;
            draft.dirty = true;
        }
        if ui.checkbox(&mut pl.bilingual_paired_columns, "Paired Bilingual Columns").changed() {
            draft.dirty = true;
        }
        if ui.checkbox(&mut pl.tight_wrap_images, "Tight Wrap Images").changed() {
            draft.dirty = true;
        }
        ui.end_row();

        let mut h_size = pl.heading_size_pt.unwrap_or(16.0);
        let mut b_size = pl.body_size_pt.unwrap_or(10.0);
        ui.label("Heading Size (pt)");
        if ui.add(egui::DragValue::new(&mut h_size).range(9.0..=36.0).speed(0.5)).changed() {
            pl.heading_size_pt = Some(h_size);
            draft.dirty = true;
        }
        ui.label("Body Size (pt)");
        if ui.add(egui::DragValue::new(&mut b_size).range(7.0..=18.0).speed(0.5)).changed() {
            pl.body_size_pt = Some(b_size);
            draft.dirty = true;
        }
        ui.end_row();
    });
}

fn show_header_footer_section(ui: &mut Ui, draft: &mut AddonDraft) {
    ui.label(RichText::new("Running Header & Footer").strong());
    ui.label("Placeholders: {title}, {title_en}, {year}, {nopub}, {page}, {section}.");
    let hf = draft.extensions.header_footer.get_or_insert_with(HeaderFooterSpec::default);
    Grid::new("pg_am_hf_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label("Master Style Preset");
        let cur_style = if hf.style.trim().is_empty() { "minimal".to_string() } else { hf.style.trim().to_string() };
        ComboBox::from_id_salt("pg_am_hf_preset_combo").selected_text(&cur_style).show_ui(ui, |ui| {
            for preset in ["minimal", "book", "editorial", "hf-brs", "hf-dda", "hf-bps-general", "custom", "none"] {
                if ui.selectable_label(cur_style.eq_ignore_ascii_case(preset), preset).clicked() {
                    hf.style = preset.to_string();
                    draft.dirty = true;
                }
            }
        });
        ui.end_row();

        ui.label("Header Template (Single / Left)");
        if ui.text_edit_singleline(&mut hf.header_single).changed() {
            hf.header_left = hf.header_single.clone();
            draft.dirty = true;
        }
        ui.end_row();

        ui.label("Footer Template (Single / Left)");
        if ui.text_edit_singleline(&mut hf.footer_single).changed() {
            hf.footer_left = hf.footer_single.clone();
            draft.dirty = true;
        }
        ui.end_row();

        ui.label("Right Page Footer (Facing)");
        if ui.text_edit_singleline(&mut hf.footer_right).changed() {
            draft.dirty = true;
        }
        ui.end_row();

        ui.label("Blank Master Before Markers (CSV)");
        if ui.text_edit_singleline(&mut draft.blank_markers_csv).changed() {
            draft.dirty = true;
        }
        ui.end_row();

        ui.label("HF Font Family");
        let mut hf_font = hf.font_family.clone().unwrap_or_default();
        if ui.text_edit_singleline(&mut hf_font).changed() {
            let trimmed = hf_font.trim().to_string();
            hf.font_family = (!trimmed.is_empty()).then_some(trimmed);
            draft.dirty = true;
        }
        ui.end_row();

        ui.label("HF Font Size (pt, 0=preset)");
        let mut hf_sz = hf.font_size_pt.unwrap_or(0.0);
        if ui.add(egui::DragValue::new(&mut hf_sz).range(0.0..=18.0).speed(0.25)).changed() {
            hf.font_size_pt = (hf_sz > 0.5).then_some(hf_sz);
            draft.dirty = true;
        }
        ui.end_row();
    });

    ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut hf.double_sided, "Mirror Verso / Recto").changed() {
            draft.dirty = true;
        }
        if ui.checkbox(&mut hf.header_rule, "Header Accent Rule").changed() {
            draft.dirty = true;
        }
        if ui.checkbox(&mut hf.footer_rule, "Footer Hairline Rule").changed() {
            draft.dirty = true;
        }
        if ui.checkbox(&mut hf.top_accent_bar, "Top Accent Bar").changed() {
            draft.dirty = true;
        }
        if ui.checkbox(&mut hf.folio_outside_inner_margin, "Folio Outside Margin").changed() {
            draft.dirty = true;
        }
    });
}

fn show_table_styling_section(ui: &mut Ui, draft: &mut AddonDraft) {
    ui.label(RichText::new("Table & Chart Styling").strong());
    let ts = &mut draft.profile.table_styling;
    ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut ts.include_column_number_row, "Column Numbers (1) (2) (3)").changed() {
            draft.dirty = true;
        }
        if ui.checkbox(&mut ts.include_table_footer, "Summary Footer Row").changed() {
            draft.dirty = true;
        }
        if ui.checkbox(&mut ts.horizontal_rules_only, "Horizontal Rules Only (Academic)").changed() {
            draft.dirty = true;
        }
        if ui.checkbox(&mut ts.alternating_row_fills, "Alternating Row Fills (Zebra)").changed() {
            draft.dirty = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label("Default Table Palette:");
        ComboBox::from_id_salt("pg_am_tbl_pal_combo").selected_text(&ts.default_theme_palette).show_ui(ui, |ui| {
            for p in ["bps_teal", "corporate_navy", "monochrome", "amber_slate", "brs_orange"] {
                if ui.selectable_value(&mut ts.default_theme_palette, p.to_string(), p).changed() {
                    draft.dirty = true;
                }
            }
            for th in &draft.themes {
                if ui.selectable_value(&mut ts.default_theme_palette, th.name.clone(), &th.name).changed() {
                    draft.dirty = true;
                }
            }
        });
    });
}

pub fn show_templates_themes_tab(app: &mut DesignApp, ui: &mut Ui, shared: &Arc<Mutex<AddonDraft>>, draft: &mut AddonDraft) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new("Cover Templates (.designcraft) & Asset Mapping").size(14.0).strong().color(t.text_strong));
    ui.horizontal_wrapped(|ui| {
        if ui.button("Generate Clean Starter Cover").clicked() {
            draft.generate_starter_cover_in_dir();
        }
        if ui.button("Generate Starter Divider").clicked() {
            draft.generate_starter_divider_in_dir();
        }
        if ui.button("Generate Starter Inside Cover").clicked() {
            draft.generate_starter_inside_cover_in_dir();
        }
        if let Some(dir) = draft.work_dir.clone()
            && ui.button("Refresh Templates").clicked()
        {
            draft.refresh_asset_lists(&dir);
        }
        if ui.button("Generate Thumbnails").clicked() {
            draft.generate_cover_thumbnails_in_dir();
        }
        if ui.button("Import Cover .designcraft...").clicked() {
            let shared_ref = Arc::clone(shared);
            let _ = app.ask_open("designcraft", Bound::App, move |_app, path| {
                if let Ok(mut guard) = shared_ref.lock() {
                    guard.import_cover_template(&PathBuf::from(path));
                }
                Ok(serde_json::Value::Null)
            });
        }
        if ui.button("Import Divider .designcraft...").clicked() {
            let shared_ref = Arc::clone(shared);
            let _ = app.ask_open("designcraft", Bound::App, move |_app, path| {
                if let Ok(mut guard) = shared_ref.lock() {
                    guard.import_divider_template(&PathBuf::from(path));
                }
                Ok(serde_json::Value::Null)
            });
        }
        if ui.button("Import Inside Cover .designcraft...").clicked() {
            let shared_ref = Arc::clone(shared);
            let _ = app.ask_open("designcraft", Bound::App, move |_app, path| {
                if let Ok(mut guard) = shared_ref.lock() {
                    guard.import_front_matter_template(&PathBuf::from(path));
                }
                Ok(serde_json::Value::Null)
            });
        }
        if ui.button("Import GeoJSON Map...").clicked() {
            let shared_ref = Arc::clone(shared);
            let _ = app.ask_open("geojson", Bound::App, move |_app, path| {
                if let Ok(mut guard) = shared_ref.lock() {
                    guard.import_geojson_map(&PathBuf::from(path));
                }
                Ok(serde_json::Value::Null)
            });
        }
    });

    ui.add_space(6.0);
    let mut edit_in_dc: Option<PathBuf> = None;
    if draft.cover_templates.is_empty() {
        ui.label(RichText::new("No .designcraft cover templates found yet in templates/covers/.").italics().color(t.text_dim));
    } else {
        for (name, path) in &draft.cover_templates {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Cover: {name}")).strong());
                ui.label(RichText::new(path.display().to_string()).color(t.text_dim));
                if ui.button("Edit in DesignCraft").clicked() {
                    edit_in_dc = Some(path.clone());
                }
            });
        }
    }
    if !draft.divider_templates.is_empty() {
        ui.add_space(4.0);
        for (name, path) in &draft.divider_templates {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Divider: {name}")).strong());
                ui.label(RichText::new(path.display().to_string()).color(t.text_dim));
                if ui.button("Edit in DesignCraft").clicked() {
                    edit_in_dc = Some(path.clone());
                }
            });
        }
    }
    if !draft.front_templates.is_empty() {
        ui.add_space(4.0);
        for (name, path) in &draft.front_templates {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Front Matter: {name}")).strong());
                ui.label(RichText::new(path.display().to_string()).color(t.text_dim));
                if ui.button("Edit in DesignCraft").clicked() {
                    edit_in_dc = Some(path.clone());
                }
            });
        }
    }
    if let Some(tpl_path) = edit_in_dc {
        draft.was_editing_in_dc = true;
        let _ = app.open_file("file.open", serde_json::json!({ "path": tpl_path.to_string_lossy() }));
        crate::menus::pubgen_bar::set_studio_mode(ui.ctx(), crate::menus::pubgen_bar::StudioMode::DesignCraft);
    }

    if !draft.map_files.is_empty() {
        ui.add_space(6.0);
        ui.label(RichText::new("GeoJSON Maps").strong());
        for (name, _, features) in &draft.map_files {
            ui.label(format!("• {name} ({features} feature(s))"));
        }
    }

    ui.add_space(8.0);
    ui.separator();
    ui.label(RichText::new("Declared Slots & Character Budgets").size(13.0).strong().color(t.text_strong));
    let mut remove_slot = None;
    for (idx, slot) in draft.extensions.slots.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label("Slot:");
            if ui.add(egui::TextEdit::singleline(&mut slot.name).desired_width(140.0)).changed() {
                draft.dirty = true;
            }
            let mut budget = slot.budget.unwrap_or(0);
            ui.label("Max chars (0=unlimited):");
            if ui.add(egui::DragValue::new(&mut budget).range(0..=5000)).changed() {
                slot.budget = (budget > 0).then_some(budget);
                draft.dirty = true;
            }
            if ui.checkbox(&mut slot.required, "Required").changed() {
                draft.dirty = true;
            }
            if ui.button("Remove").clicked() {
                remove_slot = Some(idx);
            }
        });
    }
    if let Some(idx) = remove_slot {
        draft.extensions.slots.remove(idx);
        draft.dirty = true;
    }
    if ui.button("+ Add Cover Slot").clicked() {
        draft.extensions.slots.push(SlotSpec { name: "subtitle".into(), budget: Some(140), required: false });
        draft.dirty = true;
    }

    ui.add_space(8.0);
    ui.separator();
    ui.label(RichText::new("Color Theme Presets (themes.json)").size(13.0).strong().color(t.text_strong));
    let mut remove_theme = None;
    for (idx, theme) in draft.themes.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            if ui.add(egui::TextEdit::singleline(&mut theme.name).desired_width(150.0)).changed() {
                draft.dirty = true;
            }
            color_field(ui, "Primary", &mut theme.primary, &mut draft.dirty);
            color_field(ui, "Accent", &mut theme.accent, &mut draft.dirty);
            color_field(ui, "Dark", &mut theme.dark, &mut draft.dirty);
            if ui.button("Remove").clicked() {
                remove_theme = Some(idx);
            }
        });
    }
    if let Some(idx) = remove_theme {
        draft.themes.remove(idx);
        draft.dirty = true;
    }
    if ui.button("+ Add Color Theme").clicked() {
        draft.themes.push(AddonThemePreset {
            name: format!("Theme {}", draft.themes.len() + 1),
            primary: "#005596".into(),
            accent: "#F59E0B".into(),
            dark: "#0F172A".into(),
        });
        if draft.manifest.themes.is_none() {
            draft.manifest.themes = Some("themes.json".into());
        }
        draft.dirty = true;
    }
}

fn color_field(ui: &mut Ui, label: &str, hex: &mut String, dirty: &mut bool) {
    ui.label(label);
    if let Some(c) = parse_hex_color(hex) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 2.0, c);
    }
    if ui.add(egui::TextEdit::singleline(hex).desired_width(72.0)).changed() {
        *dirty = true;
    }
}

fn parse_hex_color(raw: &str) -> Option<Color32> {
    let hex = raw.trim().strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

pub fn show_content_glossary_tab(ui: &mut Ui, draft: &mut AddonDraft) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new("Sheet Routing Regexes & Nomenclature (profile.json)").size(14.0).strong().color(t.text_strong));
    Grid::new("pg_am_routing_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label("Cover Patterns");
        if ui.text_edit_singleline(&mut draft.routing_cover_csv).changed() {
            draft.dirty = true;
        }
        ui.end_row();
        ui.label("Divider Patterns");
        if ui.text_edit_singleline(&mut draft.routing_divider_csv).changed() {
            draft.dirty = true;
        }
        ui.end_row();
        ui.label("Narrative Patterns");
        if ui.text_edit_singleline(&mut draft.routing_narrative_csv).changed() {
            draft.dirty = true;
        }
        ui.end_row();
        ui.label("Table Patterns");
        if ui.text_edit_singleline(&mut draft.routing_table_csv).changed() {
            draft.dirty = true;
        }
        ui.end_row();
        ui.label("Chart Patterns");
        if ui.text_edit_singleline(&mut draft.routing_chart_csv).changed() {
            draft.dirty = true;
        }
        ui.end_row();
        ui.label("Graphic Patterns");
        if ui.text_edit_singleline(&mut draft.routing_graphic_csv).changed() {
            draft.dirty = true;
        }
        ui.end_row();
    });

    ui.horizontal(|ui| {
        ui.label(RichText::new("Live Regex Tester — Sheet Name:").strong());
        ui.add(egui::TextEdit::singleline(&mut draft.test_sheet_name).desired_width(140.0));
        match draft.test_sheet_routing() {
            Ok(matched) => ui.colored_label(Color32::from_rgb(34, 197, 94), format!("-> {matched}")),
            Err(err) => ui.colored_label(t.danger, err),
        };
    });

    ui.add_space(6.0);
    Grid::new("pg_am_nomen_grid").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
        let nom = &mut draft.profile.nomenclature;
        ui.label("Chapter Prefix");
        if ui.text_edit_singleline(&mut nom.chapter_prefix).changed() {
            draft.dirty = true;
        }
        ui.label("Table Prefix");
        if ui.text_edit_singleline(&mut nom.table_prefix).changed() {
            draft.dirty = true;
        }
        ui.end_row();
        ui.label("Chart Prefix");
        if ui.text_edit_singleline(&mut nom.chart_prefix).changed() {
            draft.dirty = true;
        }
        ui.label("TOC Title");
        if ui.text_edit_singleline(&mut nom.toc_title).changed() {
            draft.dirty = true;
        }
        ui.end_row();
        ui.label("List of Tables Title");
        if ui.text_edit_singleline(&mut nom.list_tables_title).changed() {
            draft.dirty = true;
        }
        ui.label("List of Charts Title");
        if ui.text_edit_singleline(&mut nom.list_charts_title).changed() {
            draft.dirty = true;
        }
        ui.end_row();
    });

    ui.add_space(8.0);
    ui.separator();
    ui.label(RichText::new("Glossary Terms (ID <-> EN)").size(13.0).strong().color(t.text_strong));
    let mut remove_glossary = None;
    for (idx, entry) in draft.glossary_entries.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            if ui.add(egui::TextEdit::singleline(&mut entry.source).desired_width(200.0)).changed() {
                draft.dirty = true;
            }
            ui.label("->");
            if ui.add(egui::TextEdit::singleline(&mut entry.target).desired_width(200.0)).changed() {
                draft.dirty = true;
            }
            if ui.button("Remove").clicked() {
                remove_glossary = Some(idx);
            }
        });
    }
    if let Some(idx) = remove_glossary {
        draft.glossary_entries.remove(idx);
        draft.dirty = true;
    }
    if ui.button("+ Add Glossary Term").clicked() {
        draft.glossary_entries.push(GlossaryEntry { source: String::new(), target: String::new() });
        if draft.manifest.glossary.is_none() {
            draft.manifest.glossary = Some("glossary.json".into());
        }
        draft.dirty = true;
    }

    if draft.has_profile {
        ui.add_space(8.0);
        ui.separator();
        ui.label(RichText::new("Starter Blueprint Cards (blueprint.json)").size(13.0).strong().color(t.text_strong));
        ui.label(RichText::new("Kartu awal yang otomatis dibuat saat pengguna memulai proyek baru dengan add-on ini.").color(t.text_dim));
        let mut remove_bp = None;
        for (idx, card) in draft.blueprint.cards.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label("ID:");
                if ui.add(egui::TextEdit::singleline(&mut card.id).desired_width(64.0)).changed() {
                    draft.dirty = true;
                }
                ui.label("Kind:");
                ComboBox::from_id_salt(format!("pg_am_bp_kind_{idx}")).selected_text(&card.kind).show_ui(ui, |ui| {
                    for k in ["cover", "toc", "divider", "narrative", "table", "chart", "map_chart", "image"] {
                        if ui.selectable_label(card.kind == k, k).clicked() {
                            card.kind = k.to_string();
                            draft.dirty = true;
                        }
                    }
                });
                ui.label("Title:");
                if ui.add(egui::TextEdit::singleline(&mut card.title).desired_width(200.0)).changed() {
                    draft.dirty = true;
                }
                if ui.button("Remove").clicked() {
                    remove_bp = Some(idx);
                }
            });
        }
        if let Some(idx) = remove_bp {
            draft.blueprint.cards.remove(idx);
            draft.dirty = true;
        }
        if ui.button("+ Add Starter Card").clicked() {
            draft.add_default_blueprint_card();
        }
    }

    ui.add_space(8.0);
    ui.separator();
    ui.label(RichText::new("AI Presets (Non-Secret Only — Never Embed API Keys)").size(13.0).strong().color(t.text_strong));
    ui.horizontal(|ui| {
        if ui.button("+ Add AI Endpoint Preset").clicked() {
            draft.add_default_ai_provider();
        }
        if ui.button("+ Add AI Cover Prompt Preset").clicked() {
            draft.add_default_cover_preset();
        }
    });
    for p in &mut draft.ai_providers {
        ui.horizontal(|ui| {
            ui.label("ID:");
            ui.add(egui::TextEdit::singleline(&mut p.id).desired_width(100.0));
            ui.label("Label:");
            ui.add(egui::TextEdit::singleline(&mut p.label).desired_width(150.0));
            ui.label("Base URL:");
            ui.add(egui::TextEdit::singleline(&mut p.base_url).desired_width(220.0));
        });
    }
    for preset in &mut draft.ai_cover_presets {
        ui.horizontal(|ui| {
            ui.label("Preset:");
            ui.add(egui::TextEdit::singleline(&mut preset.name).desired_width(120.0));
            ui.label("Style words:");
            ui.add(egui::TextEdit::singleline(&mut preset.style_words).desired_width(260.0));
        });
    }
}
