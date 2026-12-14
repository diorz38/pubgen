//! Master Excel Card UI and publication generation flow glue.

use std::path::Path;

#[allow(clippy::wildcard_imports)]
use super::super::*;
use super::{ExcelCoverData, create_csv_zip, detect_profile_from_sheets, execute_convert_excel_with_profile, parse_xlsx_sheets};

// The Card 1 glue: map COVER sheet style names, apply cover values and drive the CSV
// conversion / generation / download flows from the panel.

pub fn cover_style_index(spec: &str) -> Option<usize> {
    let norm = |s: &str| -> String { s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect() };
    const NAMES: [(usize, &str); 19] = [
        (0, "Wave Curves"),
        (1, "Geometric Medallion"),
        (2, "Folded Origami"),
        (3, "Chevron Medallion"),
        (4, "Honeycomb Hexagon"),
        (5, "Corporate Headline"),
        (6, "Diagonal Arrow"),
        (7, "Modern Horizon"),
        (8, "Business Report"),
        (9, "Urban Angle"),
        (10, "Tri Color Bands"),
        (11, "Prism Diamonds"),
        (12, "Quarter Stack"),
        (14, "Azure Facets"),
        (15, "Amber Slash"),
        (16, "Hex Frame"),
        (17, "Orbital Rings"),
        (18, "Angled Mosaic"),
        (19, "Navy Crown"),
    ];
    let want = norm(spec);
    if want.is_empty() {
        return None;
    }
    if let Some(&(idx, _)) = NAMES.iter().find(|(_, n)| {
        let n = norm(n);
        n.contains(&want) || want.contains(&n)
    }) {
        return Some(idx);
    }
    // BRS cover template mapping
    if want == "brs" || want == "bpsbrs" || want == "beritaresmistatistik" {
        return Some(13);
    }
    // AI Base styles (100+): the sheet may say "AI Base: Retro Waves", "AI Retro Waves", or "Retro Waves".
    if let Some(i) = super::super::ai_cover::AI_PRESETS.iter().position(|p| {
        let n1 = norm(&format!("AI {}", p.name));
        let n2 = norm(p.name);
        n1.contains(&want) || want.contains(&n1) || n2.contains(&want) || want.contains(&n2)
    }) {
        return Some(super::super::ai_cover::AI_STYLE_BASE + i);
    }
    // Backward compatibility for legacy "Dark Fantasy" / "AI Dark Fantasy" mapping to index 1 (Geometric Business)
    if want == "darkfantasy" || want == "aidarkfantasy" {
        return Some(super::super::ai_cover::AI_STYLE_BASE + 1);
    }
    None
}

/// Copy the `COVER` sheet values into the Publication Cover card.
pub(crate) fn apply_excel_cover(st: &mut PubgenState, cover: &ExcelCoverData, base_dir: Option<&Path>) {
    let norm = |s: &str| -> String { s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect() };
    if let Some(idx) = cover_style_index(&cover.style) {
        st.cover_style = idx;
    }

    if !cover.palette.trim().is_empty() {
        let p_norm = norm(&cover.palette);
        if let Some(pos) = super::super::ai_cover::AI_PALETTES.iter().position(|p| {
            let n = norm(p.name);
            n.contains(&p_norm) || p_norm.contains(&n)
        }) {
            st.cover_ai_palette = pos;
        }
    }

    // The sheet's `title` (or legacy `title1`) is the card's "Title" (the headline), and
    // `title_en` (or legacy `title2`) is the second headline line (`#slot:text:title#2`).
    if !cover.title1.trim().is_empty() {
        st.cover_title = cover.title1.trim().to_string();
    }
    if !cover.title2.trim().is_empty() {
        st.cover_title2 = cover.title2.trim().to_string();
    } else if !cover.title_en.trim().is_empty() {
        // Clear any leftover default ("Title 2") when the sheet supplies `title_en` without `title2`.
        st.cover_title2.clear();
    }
    if !cover.title_en.trim().is_empty() {
        st.cover_title_en = cover.title_en.trim().to_string();
    }
    if !cover.year.trim().is_empty() {
        st.cover_year = cover.year.trim().to_string();
    }
    if !cover.volume.trim().is_empty() {
        let vol = cover.volume.trim();
        st.cover_volume = if vol.to_lowercase().starts_with("vol") { vol.to_string() } else { format!("Volume {vol}") };
    }
    if !cover.catalogue.trim().is_empty() {
        st.cover_catalogue = cover.catalogue.trim().to_string();
    }
    if !cover.code.trim().is_empty() {
        st.cover_code_num = cover.code.trim().to_string();
    }
    if !cover.pub_office.trim().is_empty() {
        st.cover_agency_text = cover.pub_office.trim().to_string();
    } else if !cover.agency.trim().is_empty() {
        st.cover_agency_text = cover.agency.trim().to_string();
    }

    // Relative image paths in the sheet are relative to the workbook.
    let resolve = |p: &str| -> String {
        let p = p.trim();
        if p.is_empty() || Path::new(p).is_file() {
            return p.to_string();
        }
        base_dir.map(|d| d.join(p)).filter(|j| j.is_file()).map(|j| j.to_string_lossy().to_string()).unwrap_or_else(|| p.to_string())
    };
    if !cover.image_hero.trim().is_empty() {
        st.cover_image_skyline = resolve(&cover.image_hero);
    }
    if !cover.image_landscape.trim().is_empty() {
        st.cover_image_landscape = resolve(&cover.image_landscape);
    }
    if !cover.logo.trim().is_empty() {
        st.cover_image_logo = resolve(&cover.logo);
    }
    if !cover.event_theme.trim().is_empty() {
        st.cover_image_back = resolve(&cover.event_theme);
    }
    if !cover.office_address.trim().is_empty() {
        st.cover_office_address = cover.office_address.trim().to_string();
    }
    if !cover.office_address.trim().is_empty() || !cover.event_theme.trim().is_empty() {
        st.cover_include_inside_back = true;
    }
    let is_brs_profile = st.active_profile().id == "bps_brs";
    let is_dda_profile = st.active_profile().id == "bps_dda";
    let is_general_profile = st.active_profile().id == "bps_general_report";

    if is_brs_profile || (!is_dda_profile && !is_general_profile && (!cover.release_no.is_empty() || !cover.points_body.is_empty())) {
        st.cover_style = 13;
        st.cover_include_inside_back = false;
        // BRS is single-language by default, but the document language stays authoritative:
        // a bilingual choice must survive the profile defaults (fix round 2). It also needs
        // actual English content: a worksheet with no translations stays single-language
        // (fix round 3), so the default language alone cannot change the output.
        st.bilingual_output = doc_language_is_bilingual(&st.doc_language) && !st.translations.is_empty();
        st.card2_table_footer = false;
    } else if is_dda_profile || is_general_profile {
        st.cover_include_inside_back = true;
        st.card2_table_footer = !is_general_profile;
        st.bilingual_output = !is_general_profile;
    }
    // The general report prints the DDA-style (generic template) cover; a workbook style row that
    // resolves to the dedicated BRS cover must not reroute it.
    if is_general_profile && st.cover_style == 13 {
        st.cover_style = 3;
    }
    if !cover.table_theme.trim().is_empty()
        && let Some(th) = parse_table_color_theme(&cover.table_theme)
    {
        if th == TableColorTheme::new("#FFCB56", "#FFE9A9") {
            st.card2_color_theme = 0;
        } else if th == TableColorTheme::new("#F3D2AF", "#F8EADC") {
            st.card2_color_theme = 1;
        } else if th == TableColorTheme::new("#9E7EB5", "#C4A4DA") {
            st.card2_color_theme = 2;
        } else if th.is_none() {
            st.card2_color_theme = 3;
        } else if th == TableColorTheme::brs6() {
            st.card2_color_theme = 4;
            st.card2_style = 4;
        }
        st.card2_theme_override = Some(cover.table_theme.trim().to_string());
    }
}

pub fn execute_excel_to_csvs(st: &mut PubgenState, path: &str) -> Result<String, String> {
    if let Ok(sheets) = parse_xlsx_sheets(path) {
        let names: Vec<String> = sheets.iter().map(|s| s.name.clone()).collect();
        let detected = detect_profile_from_sheets(&names);
        st.profile_detected_id = Some(detected.to_string());
        if !st.profile_user_locked {
            st.apply_profile(super::super::profiles::ProfileManager::get_profile(detected), false);
        }
    }
    let pkg = execute_convert_excel_with_profile(path, Some(&st.active_profile()))?;
    st.excel_source_path = path.to_string();
    st.excel_had_cover = pkg.cover.is_some();
    st.excel_batch_covers = pkg.batch_covers.clone();
    st.excel_cover = pkg.cover.clone();
    if let Some(cover) = &pkg.cover {
        apply_excel_cover(st, cover, Path::new(path).parent());
    }
    // 1. Auto-load generated catalog into Card 1 (Page from CSV)
    st.card1_path = pkg.catalog_path.clone();
    load_card1_csv(st, &pkg.catalog_path);

    // 2. Auto-load table CSVs into Card 2 (Table from CSV)
    st.card2_sheet_tables = pkg.table_paths.clone();
    st.card2_sheet_idx = 0;
    if let Some(first_table) = pkg.table_paths.first() {
        st.card2_path = first_table.clone();
        load_card2_csv(st, first_table);
    }

    // 3. Cache ZIP archive metadata and bytes for user download
    st.generated_csv_files = pkg.csv_files;
    st.generated_zip_name = pkg.zip_name.clone();
    st.generated_zip_bytes = pkg.zip_bytes;

    let folder_name = std::path::Path::new(&pkg.parent_dir).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(pkg.parent_dir);
    let count = pkg.table_count;
    let zip_name = pkg.zip_name;
    Ok(format!("Converted {count} sheets → catalog CSV + {count} table CSVs + {zip_name} in {folder_name} (loaded in Page & Table from CSV)"))
}

/// Convert multi-sheet Excel workbook and, if `st.excel_auto_generate` is enabled,
/// automatically run "Page from CSV" with default options and auto-insert each sheet's table.
pub fn execute_excel_and_generate(app: &mut DesignApp, st: &mut PubgenState, path: &str) -> Result<String, String> {
    let conv_msg = execute_excel_to_csvs(st, path)?;
    if !st.excel_auto_generate || st.card1_records.is_empty() {
        return Ok(conv_msg);
    }
    match generate_publication_pages(app, st) {
        Ok(gen_msg) => Ok(format!("{conv_msg}, {gen_msg}")),
        Err(e) => Err(format!("{conv_msg}, but page generation failed: {e}")),
    }
}

/// Whether a document language asks for bilingual (Indonesian–English) output.
///
/// Mirrors the checks the Orchestrator uses when it seeds `bilingual_output` from the
/// worksheet (`workspace.rs::generate_from_workspace`), so the page pipeline never
/// overrides an explicit bilingual choice with the BRS single-language default.
fn doc_language_is_bilingual(lang: &str) -> bool {
    let lower = lang.to_lowercase();
    lower.contains("bilingual")
        || lower.contains("dwibahasa")
        || lang.eq_ignore_ascii_case("indonesian-english")
        || lang.eq_ignore_ascii_case("indo-english")
        || (lower.contains("indonesia") && lower.contains("english"))
}

/// Run the automatic page-generation stages over the catalog already loaded in `st`:
/// document setup, cover pages, "Page from CSV" body pages, back cover and the
/// profile header/footer. Shared by the Excel import pipeline and the Orchestrator
/// workspace generator so both produce identical DesignCraft pages.
pub fn generate_publication_pages(app: &mut DesignApp, st: &mut PubgenState) -> Result<String, String> {
    let is_general = st.active_profile().id == "bps_general_report";
    // The general report prints a DDA-style cover, so a stray cover style 13 must not reroute it
    // into the dedicated BRS cover pipeline.
    let is_brs = st.active_profile().id == "bps_brs" || (!is_general && st.active_profile().id != "bps_dda" && st.cover_style == 13);
    let is_dda = st.active_profile().id == "bps_dda" || st.hf_style.eq_ignore_ascii_case("hf-dda") || st.hf_style.eq_ignore_ascii_case("dda");

    // Ensure an active document exists. BPS profiles print A4: creating the document on the
    // Letter default would leave `settings` (and every spread created with it) on Letter while the
    // template pages are A4, which puts the header/footer parent tens of points off.
    const BPS_PAGE: (f64, f64) = (595.2755905511812, 841.8897637795277);
    let m = &st.active_profile().geometry.margins_mm;
    let top_pt = m.top * 72.0 / 25.4;
    let bottom_pt = m.bottom * 72.0 / 25.4;
    let inside_pt = m.inside * 72.0 / 25.4;
    let outside_pt = m.outside * 72.0 / 25.4;

    if app.session.active().is_none() {
        if is_brs || is_dda || is_general {
            let _ = app.run(
                "file.new",
                json!({
                    "width": BPS_PAGE.0,
                    "height": BPS_PAGE.1,
                    "facingPages": true,
                    "margins": {
                        "top": top_pt,
                        "bottom": bottom_pt,
                        "inside": inside_pt,
                        "outside": outside_pt
                    }
                }),
            );
        } else {
            let _ = app.run("file.new", json!({}));
        }
    } else if is_dda || is_brs || is_general {
        let _ = app.run(
            "layout.documentSetup",
            json!({
                "width": BPS_PAGE.0,
                "height": BPS_PAGE.1,
                "facingPages": true,
                "margins": {
                    "top": top_pt,
                    "bottom": bottom_pt,
                    "inside": inside_pt,
                    "outside": outside_pt
                }
            }),
        );
    }

    // Apply default options for automatic page and table generation
    st.card1_auto_insert_tables = true;
    st.card1_range_all = true;
    st.card2_first_row_header = true;
    st.card2_col_numbers = if is_brs || is_general { true } else { st.active_profile().table_styling.include_column_number_row };
    st.card2_table_footer = if is_general { false } else { !is_brs && st.active_profile().table_styling.include_table_footer };
    // The document language is authoritative for bilingual output (plan acceptance): BRS
    // defaults to single-language ("Indonesian") when no language selects English, but a
    // bilingual document keeps the EN titles/captions the translation stage produced. A
    // profile or margin override earlier in the compile may have reset the flag, so it is
    // re-derived from the language here, not merely preserved. Bilingual output also needs
    // real English content: with an empty translation map the pages stay single-language
    // (fix round 3), so a fresh worksheet's default language cannot change the output.
    if is_brs {
        st.bilingual_output = doc_language_is_bilingual(&st.doc_language) && !st.translations.is_empty();
    }
    st.card2_row_conditions = true;

    let mut cover_res_msg = None;
    let mut cover_error: Option<String> = None;
    if st.excel_had_cover {
        if is_brs {
            match execute_generate_brs_front_and_point(app, st) {
                Ok(msg) => {
                    st.cover_status = Some((msg.clone(), true));
                    cover_res_msg = Some(msg);
                }
                Err(e) => {
                    st.cover_status = Some((e.clone(), false));
                    return Ok(format!("but BRS cover failed: {e}"));
                }
            }
        } else {
            // The cover pages (front cover and inside cover) go before Page 1. Generating them before the body pages ensures
            // that all subsequent body pages land on their permanent spreads and page sides (Left vs Right),
            // preventing spread repagination from flipping inside and outside margins.
            match execute_generate_front_cover(app, st) {
                Ok(sname) => {
                    if st.cover_include_inside_back
                        && let Err(e) = execute_generate_inside_cover(app)
                    {
                        st.cover_status = Some((format!("inside cover failed: {e}"), false));
                        cover_error = Some(format!("inside cover failed: {e}"));
                    } else {
                        let cover_msg =
                            if st.cover_include_inside_back { format!("Front Cover & Inside Cover ({sname})") } else { format!("Cover ({sname})") };
                        st.cover_status = Some((cover_msg.clone(), true));
                        cover_res_msg = Some(cover_msg);
                    }
                }
                Err(e) => {
                    // A failed cover must not drop the body pages; report it and keep going.
                    st.cover_status = Some((e.clone(), false));
                    cover_error = Some(e);
                }
            }
        }
    }

    // Run Page from CSV (which auto-inserts the table for each sheet on its corresponding page)
    let gen_res = execute_generate_pages(app, st);
    match gen_res {
        Ok(gen_msg) => {
            st.card1_status = Some((gen_msg.clone(), true));
            // The empty document starts with one seeded page. When the cover failed, that page
            // stays blank in front of the body; drop it once body pages exist (deleting the last
            // page is rejected by the engine).
            if cover_error.is_some() {
                let drop_seeded = app.session.active().is_some_and(|s| s.doc.page_count() > 1 && super::super::compile::page_is_empty(&s.doc, 0));
                if drop_seeded {
                    let _ = app.run("layout.pages.delete", json!({ "pages": [0] }));
                }
            }
            if st.excel_had_cover && cover_error.is_none() {
                if is_brs {
                    execute_generate_brs_back_cover(app, st)?;
                } else if st.cover_include_inside_back {
                    execute_generate_back_cover(app, st)?;
                }
            }
            ensure_back_cover_at_end(app);
            if is_brs || is_general {
                st.hf_style = if is_brs { "hf-brs" } else { "hf-bps-general" }.into();
                st.hf_sided = 0;
                st.hf_scope = 0;
                st.hf_header_single.clear();
                st.hf_header_left.clear();
                st.hf_header_right.clear();
                let footer = if is_brs { "{title}\n{nopub}" } else { "{title_publication}" };
                st.hf_footer_single = footer.into();
                st.hf_footer_left = footer.into();
                st.hf_footer_right = footer.into();
                if is_general {
                    // Requirement: every header/footer glyph is black, not the BRS orange.
                    st.hf_color_primary = "#000000".into();
                    st.hf_color_text = "#000000".into();
                }
                super::super::header_footer::execute_apply_header_footer(app, st)?;
            }
            if let Some(err) = cover_error {
                return Ok(format!("auto-generated pages ({gen_msg}) but cover failed: {err}"));
            }
            if let Some(cover_msg) = cover_res_msg {
                return Ok(format!("auto-generated pages + cover ({gen_msg}; {cover_msg})!"));
            }
            Ok(format!("auto-generated pages ({gen_msg})!"))
        }
        Err(e) => {
            st.card1_status = Some((e.clone(), false));
            Err(format!("page generation failed: {e}"))
        }
    }
}

pub fn execute_download_csv_zip(app: &mut DesignApp, st: &mut PubgenState) -> Result<String, String> {
    // Ensure we have zip bytes in memory
    if st.generated_zip_bytes.is_empty() {
        let mut files: Vec<(String, String)> = Vec::new();

        if !st.generated_csv_files.is_empty() {
            files = st.generated_csv_files.clone();
        } else {
            // Check if card1_path exists and can be read
            if !st.card1_path.is_empty() {
                let p = std::path::Path::new(&st.card1_path);
                if p.is_file() {
                    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "catalog.csv".into());
                    if let Ok(content) = std::fs::read_to_string(p) {
                        files.push((name, content));
                    }
                }
            }

            // Check card2_sheet_tables
            for tbl_p_str in &st.card2_sheet_tables {
                let p = std::path::Path::new(tbl_p_str);
                if p.is_file() {
                    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "table.csv".into());
                    if let Ok(content) = std::fs::read_to_string(p)
                        && !files.iter().any(|(n, _)| n == &name)
                    {
                        files.push((name, content));
                    }
                }
            }

            // If card2_path exists and not already included
            if !st.card2_path.is_empty() {
                let p = std::path::Path::new(&st.card2_path);
                if p.is_file() {
                    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "table.csv".into());
                    if !files.iter().any(|(n, _)| n == &name)
                        && let Ok(content) = std::fs::read_to_string(p)
                    {
                        files.push((name, content));
                    }
                }
            }
        }

        if files.is_empty() {
            return Err("No CSV files available to download. Please convert an Excel file or load CSVs first.".into());
        } else {
            let files_ref: Vec<(&str, &str)> = files.iter().map(|(n, c)| (n.as_str(), c.as_str())).collect();
            let bytes = create_csv_zip(&files_ref)?;
            st.generated_zip_bytes = bytes;
            if st.generated_zip_name.is_empty() {
                let stem = if !st.card1_path.is_empty() {
                    std::path::Path::new(&st.card1_path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "pubgen".into())
                } else {
                    "pubgen_data".into()
                };
                st.generated_zip_name = format!("{stem}_csvs.zip");
            }
        }
    }

    if st.generated_zip_bytes.is_empty() {
        return Err("No CSV zip data generated".into());
    }

    let zip_name = if st.generated_zip_name.is_empty() { "pubgen_csvs.zip".to_string() } else { st.generated_zip_name.clone() };

    // Deliver bytes via Web download or Desktop save dialog
    if let Some(download) = app.services.download.as_mut() {
        download(&zip_name, &st.generated_zip_bytes).map_err(|e| format!("Could not download {zip_name}: {e}"))?;
        Ok(format!("Downloaded {zip_name}"))
    } else {
        let zip_bytes = st.generated_zip_bytes.clone();
        let name = zip_name.clone();
        let _ = app.ask_save(&name, crate::app::file_dialogs::Bound::App, move |_app, save_path| {
            let _ = std::fs::write(&save_path, &zip_bytes);
            Ok(serde_json::Value::Null)
        });
        Ok(format!("Requested save for {zip_name}"))
    }
}

pub(crate) fn master_excel_ui(app: &mut DesignApp, ui: &mut Ui, st: &mut PubgenState, t: &Tokens) {
    let lang = app.ui.language.clone();
    section(ui, crate::i18n::tr(&lang, "1. Data Source & Generate (Master Excel)"), true);

    let tip_excel = "Convert a multi-sheet Excel file (.xlsx) into 1 catalog CSV for Page from CSV + individual table CSVs (with auto-merged headers). \
        A sheet named COVER supplies the Publication Cover values (style, title1, title2, year, volume, no_catalogue, ISSN, office_name, image_1, image_lanscape, office_logo)";
    ui.checkbox(&mut st.excel_auto_generate, crate::i18n::tr(&lang, "Auto-generate pages, tables & cover from sheets"))
        .on_hover_text(crate::i18n::tr(&lang, "When checked, picking an Excel file automatically runs 'Page from CSV', inserts each sheet's table with default options, and generates the cover page before Page 1 from the COVER sheet"));

    let resp_excel = primary_outline_button(ui, t, crate::i18n::tr(&lang, "Excel to CSV Data (.xlsx)…"), full_width(ui)).on_hover_text(tip_excel);
    if resp_excel.clicked() {
        let ctx = ui.ctx().clone();
        let _ = app.ask_open("dataMerge", crate::app::file_dialogs::Bound::Document, move |app, path| {
            super::super::with_state(&ctx, |st| {
                st.excel_source_path = path.clone();
                let res = execute_excel_and_generate(app, st, &path);
                let collected = super::super::vocab::collect_document(app, st);
                if st.auto_fill_ai_drafts {
                    super::super::ai::fill_blank_drafts(app, st, ctx.clone());
                }
                let (mut msg, ok) = match res {
                    Ok(msg) => (msg, true),
                    Err(e) => (e, false),
                };
                if ok && collected > 0 {
                    msg.push_str(&format!(" Vocabulary: {collected} new term(s) collected."));
                }
                st.excel_status = Some((msg.clone(), ok));
                st.card3_status = Some((msg, ok));
            });
            Ok(serde_json::Value::Null)
        });
    }

    // Active catalog / excel indicator
    let (active_label, active_color) = if !st.excel_source_path.is_empty() {
        let name = std::path::Path::new(&st.excel_source_path)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| st.excel_source_path.clone());
        (format!("Active: {name} ({} records)", st.card1_records.len()), t.text)
    } else if !st.card1_path.is_empty() {
        let name = std::path::Path::new(&st.card1_path).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| st.card1_path.clone());
        (format!("Active: {name} ({} records)", st.card1_records.len()), t.text)
    } else {
        (crate::i18n::tr(&lang, "No Excel file loaded").to_string(), t.text_dim)
    };
    ui.add(egui::Label::new(RichText::new(active_label).size(11.0).color(active_color)).truncate());

    let tip_zip = "Download all generated catalog and table CSVs packaged in a single .zip archive";
    let zip_label = if !st.generated_zip_name.is_empty() {
        format!("Download {}…", st.generated_zip_name)
    } else {
        crate::i18n::tr(&lang, "Download Generated CSVs as ZIP…").to_string()
    };
    if outline_button(ui, &zip_label, full_width(ui)).on_hover_text(tip_zip).clicked() {
        let res = execute_download_csv_zip(app, st);
        let (msg, ok) = match res {
            Ok(msg) => (msg, true),
            Err(e) => (e, false),
        };
        st.excel_status = Some((msg.clone(), ok));
        st.card3_status = Some((msg, ok));
    }

    if let Some((msg, ok)) = &st.excel_status {
        let color = if *ok { Color32::from_rgb(80, 200, 120) } else { Color32::from_rgb(220, 80, 80) };
        ui.add(egui::Label::new(RichText::new(msg).size(11.0).color(color)).wrap());
    }
}
