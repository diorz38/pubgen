//! Excel workbook XML parsing, CSV conversion, and ZIP packaging.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use zip::ZipArchive;

use super::{
    ExcelConversionResult, ExcelCoverData, ExcelSheetData, detect_profile_from_sheets, escape_csv_field, extract_divider_image_from_rxx,
    extract_dotted_number, extract_template_from_sheet, extract_theme_from_sheet, is_b_sheet, is_chart_sheet, is_chart_sheet_with_profile,
    is_cover_sheet_with_profile, is_divider_sheet_with_profile, is_ignored_sheet, is_map_sheet, is_note_sheet, is_rtf_review_sheet,
    parse_batch_cover_sheet, parse_catalog_entry, parse_cell_ref, parse_chart_sheet_with_template, parse_divider_sheet_bilingual, parse_map_sheet,
    parse_note_sheet_with_template, parse_range, parse_rtf_review_sheet_bilingual, parse_sheet_images, resolve_divider_template, sanitize_filename,
};

/// Metadata detected at the top of a table worksheet (e.g. Chapter title, Subtitle, and their English translations).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableSheetMetadata {
    pub chapter_title: Option<String>,
    pub chapter_title_en: Option<String>,
    pub section_title: Option<String>,
    pub section_title_en: Option<String>,
    pub table_title_row_idx: usize,
}

/// Auto-detect metadata rows (title, title_en, subtitle, subtitle_en, template, theme)
/// at the top of an Excel table sheet, returning the metadata and the index of the actual table title row.
pub fn extract_table_sheet_metadata(sheet: &ExcelSheetData) -> TableSheetMetadata {
    let mut meta = TableSheetMetadata::default();
    let max_scan = sheet.grid.len().min(12);

    for (r, row) in sheet.grid.iter().enumerate().take(max_scan) {
        let non_empty: Vec<&str> = row.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        if non_empty.is_empty() {
            continue;
        }

        let first = non_empty[0];
        let norm: String = first.trim_end_matches(':').chars().filter(|c| c.is_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect();

        let is_meta = match norm.as_str() {
            "title" | "title1" | "chapter" | "bab" | "judul" => {
                let val = if non_empty.len() >= 2 {
                    non_empty[1].trim_matches('"').trim().to_string()
                } else if let Some((_, v)) = first.split_once(':') {
                    v.trim_matches('"').trim().to_string()
                } else {
                    String::new()
                };
                if !val.is_empty() {
                    meta.chapter_title = Some(val);
                }
                true
            }
            "titleen" | "title1en" | "chapteren" | "baben" | "judulen" => {
                let val = if non_empty.len() >= 2 {
                    non_empty[1].trim_matches('"').trim().to_string()
                } else if let Some((_, v)) = first.split_once(':') {
                    v.trim_matches('"').trim().to_string()
                } else {
                    String::new()
                };
                if !val.is_empty() {
                    meta.chapter_title_en = Some(val);
                }
                true
            }
            "subtitle" | "subtitle1" | "section" | "subbab" | "subjudul" => {
                let val = if non_empty.len() >= 2 {
                    non_empty[1].trim_matches('"').trim().to_string()
                } else if let Some((_, v)) = first.split_once(':') {
                    v.trim_matches('"').trim().to_string()
                } else {
                    String::new()
                };
                if !val.is_empty() {
                    meta.section_title = Some(val);
                }
                true
            }
            "subtitleen" | "subtitle1en" | "sectionen" | "subbaben" | "subjudulen" => {
                let val = if non_empty.len() >= 2 {
                    non_empty[1].trim_matches('"').trim().to_string()
                } else if let Some((_, v)) = first.split_once(':') {
                    v.trim_matches('"').trim().to_string()
                } else {
                    String::new()
                };
                if !val.is_empty() {
                    meta.section_title_en = Some(val);
                }
                true
            }
            "template" | "desain" | "style" | "theme" | "tabletheme" | "color" => true,
            _ => false,
        };

        if !is_meta {
            meta.table_title_row_idx = r;
            return meta;
        }
    }

    meta
}

/// Convert a single worksheet to CSV string with merged headers, optional color theme, and custom start row.
pub fn worksheet_to_csv_with_theme_and_row(sheet: &ExcelSheetData, fallback_theme: Option<&str>, start_row: usize) -> Option<String> {
    let theme = extract_theme_from_sheet(sheet).or_else(|| fallback_theme.map(str::to_string));
    if start_row == 0 {
        pubgen_core::excel::merged_table_csv(&sheet.grid, &sheet.merges, theme.as_deref())
    } else {
        if start_row >= sheet.grid.len() {
            return None;
        }
        let sliced_grid: Vec<Vec<String>> = sheet.grid[start_row..].to_vec();
        let adjusted_merges: Vec<((usize, usize), (usize, usize))> = sheet
            .merges
            .iter()
            .filter_map(
                |&((sc, sr), (ec, er))| {
                    if er < start_row { None } else { Some(((sc, sr.saturating_sub(start_row)), (ec, er.saturating_sub(start_row)))) }
                },
            )
            .collect();
        pubgen_core::excel::merged_table_csv(&sliced_grid, &adjusted_merges, theme.as_deref())
    }
}

/// Convert a single worksheet to CSV string with merged headers and optional color theme.
pub fn worksheet_to_csv_with_theme(sheet: &ExcelSheetData, fallback_theme: Option<&str>) -> Option<String> {
    worksheet_to_csv_with_theme_and_row(sheet, fallback_theme, 0)
}

/// Convert a single worksheet to CSV string with merged headers.
pub fn worksheet_to_csv(sheet: &ExcelSheetData) -> Option<String> {
    worksheet_to_csv_with_theme(sheet, None)
}

/// Convert a single worksheet to raw CSV string preserving every row and column cell as-is.
pub fn raw_sheet_to_csv(sheet: &ExcelSheetData) -> String {
    let mut out = String::new();
    for row in &sheet.grid {
        let line = row.iter().map(|c| escape_csv_field(c)).collect::<Vec<_>>().join(",");
        out.push_str(&line);
        out.push('\n');
    }
    out
}

#[derive(Default)]
struct CatalogEntryItem {
    entry_type: String,
    number: String,
    title: String,
    file: String,
    template: Option<String>,
    /// Front-matter sheets only: the two picture files of the page.
    image1: Option<String>,
    image2: Option<String>,
    title_en: Option<String>,
    file_en: Option<String>,
    theme: Option<String>,
    chapter: Option<String>,
    chapter_en: Option<String>,
    section: Option<String>,
    section_en: Option<String>,
}

/// Convert multiple Excel sheets into 1 catalog CSV and individual table CSVs.
/// If any sheet defines a template/divider (e.g. in Row 3), the catalog emits a `template` column.
/// When bilingual fields (`title_en` on DIV or `file_en` on RXX/BXX) are present, `title_en,file_en` columns are appended.
/// When a color theme is present (e.g. `table_theme` on DIV or COVER), `theme` column is appended and propagated to tables.
pub fn convert_excel_to_csv_data(sheets: &[ExcelSheetData], base_stem: &str) -> ExcelConversionResult {
    convert_excel_to_csv_data_with_dir(sheets, base_stem, None)
}

/// Convert multiple Excel sheets into 1 catalog CSV and individual table CSVs, with optional base directory for resolving relative data files.
pub fn convert_excel_to_csv_data_with_dir(sheets: &[ExcelSheetData], base_stem: &str, base_dir: Option<&std::path::Path>) -> ExcelConversionResult {
    convert_excel_to_csv_data_with_profile(sheets, base_stem, base_dir, None)
}

/// Convert multiple Excel sheets into 1 catalog CSV and individual table CSVs, parameterizing sheet routing with the given profile.
#[allow(clippy::cognitive_complexity)]
pub fn convert_excel_to_csv_data_with_profile(
    sheets: &[ExcelSheetData],
    base_stem: &str,
    base_dir: Option<&std::path::Path>,
    profile: Option<&super::super::profiles::PubgenProfile>,
) -> ExcelConversionResult {
    let default_prof = super::super::profiles::ProfileManager::default_profile();
    let detected_id = if profile.is_none() {
        let sheet_names: Vec<String> = sheets.iter().map(|s| s.name.clone()).collect();
        detect_profile_from_sheets(&sheet_names)
    } else {
        ""
    };
    let detected_prof = if !detected_id.is_empty() { super::super::profiles::ProfileManager::get_profile(detected_id) } else { default_prof };
    let active_prof = profile.unwrap_or(&detected_prof);
    let mut entries: Vec<CatalogEntryItem> = Vec::new();
    let mut table_csvs = Vec::new();
    let mut cover = None;
    let mut batch_covers = Vec::new();
    let mut current_table_theme: Option<String> = None;

    for sheet in sheets {
        let sheet_name = sheet.name.trim();
        let safe_name = sanitize_filename(sheet_name);

        // The COVER sheet supplies Publication Cover values, not a catalog page or table.
        if is_cover_sheet_with_profile(sheet_name, active_prof) {
            let parsed_items = parse_batch_cover_sheet(sheet);
            if let Some(first) = parsed_items.first() {
                let mut parsed_cover = first.clone();
                if parsed_cover.table_theme.trim().is_empty() {
                    if let Some(th) = &current_table_theme {
                        parsed_cover.table_theme = th.clone();
                    }
                } else {
                    current_table_theme = Some(parsed_cover.table_theme.trim().to_string());
                }
                cover = Some(parsed_cover);
            }
            batch_covers = parsed_items;
            continue;
        }
        if is_ignored_sheet(sheet_name) {
            continue;
        }

        // Check if sheet is the POINT highlights sheet (used for Page 2 in BRS profile)
        if sheet_name.eq_ignore_ascii_case("point") {
            let mut points = Vec::new();
            for row in &sheet.grid {
                let text = row.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
                if !text.is_empty() {
                    points.push(text);
                }
            }
            if let Some(c) = &mut cover {
                c.points_body = points.clone();
            }
            for bc in &mut batch_covers {
                bc.points_body = points.clone();
            }
            continue;
        }

        // Check if sheet is a DIV divider sheet
        if is_divider_sheet_with_profile(sheet_name, active_prof)
            && let Some((t_val, n_val, title_val, f_val, tpl_val, ten_val)) = parse_divider_sheet_bilingual(sheet)
        {
            let div_theme = extract_theme_from_sheet(sheet);
            if let Some(th) = &div_theme {
                current_table_theme = Some(th.clone());
                if let Some(c) = &mut cover
                    && c.table_theme.trim().is_empty()
                {
                    c.table_theme = th.clone();
                }
            }
            if let Some(existing_div) = entries.iter_mut().find(|e| e.entry_type.eq_ignore_ascii_case("Divider") && e.number == n_val) {
                // Enrich existing Divider already synthesized from RXX
                if existing_div.file.is_empty() && !f_val.is_empty() {
                    existing_div.file = f_val;
                }
                if existing_div.template.is_none() && tpl_val.is_some() {
                    existing_div.template = tpl_val;
                }
                if existing_div.title_en.is_none() && ten_val.is_some() {
                    existing_div.title_en = ten_val;
                }
                if existing_div.theme.is_none() && div_theme.is_some() {
                    existing_div.theme = div_theme;
                }
                continue;
            }
            entries.push(CatalogEntryItem {
                entry_type: t_val,
                number: n_val,
                title: title_val,
                file: f_val,
                template: tpl_val,
                image1: None,
                image2: None,
                title_en: ten_val,
                file_en: None,
                theme: div_theme,
                ..Default::default()
            });
            // DIV sheets are divider spreads, not tabular data
            continue;
        }

        // Check if sheet is an RXX review chapter or a BXX front-matter chapter: both are
        // narrative RTF sheets laid out the same way
        if (is_rtf_review_sheet(sheet_name) || is_b_sheet(sheet_name) || active_prof.sheet_routing.matches_narrative(sheet_name))
            && let Some((t_val, n_val, title_val, f_val, tpl_val, ten_val, fen_val)) = parse_rtf_review_sheet_bilingual(sheet)
        {
            let (image1, image2) = parse_sheet_images(sheet);
            let rtf_theme = extract_theme_from_sheet(sheet);

            if is_rtf_review_sheet(sheet_name) {
                let divider_img = extract_divider_image_from_rxx(sheet);

                // Relink DIV information with RXX:
                // Check if a Divider entry for this chapter already exists in entries (from a previous DIV sheet).
                let existing_div_idx = entries.iter().position(|e| e.entry_type.eq_ignore_ascii_case("Divider") && e.number == n_val);
                if let Some(idx) = existing_div_idx {
                    // Enrich existing Divider entry with any info provided in RXX:
                    // Image for page divider is taken from sheet RXX, row #6 col #2 (image_div).
                    if let Some(img) = divider_img {
                        entries[idx].file = img;
                    }
                    if entries[idx].title_en.is_none() && ten_val.is_some() {
                        entries[idx].title_en = ten_val.clone();
                    }
                    if let Some(tpl) = &tpl_val
                        && (entries[idx].template.is_none()
                            || entries[idx].template.as_deref() == Some("assets/templates/dividers/002_batik_infographic.designcraft"))
                    {
                        entries[idx].template = Some(resolve_divider_template(tpl));
                    }
                    if entries[idx].theme.is_none() && rtf_theme.is_some() {
                        entries[idx].theme = rtf_theme.clone();
                    }
                } else if tpl_val.is_some() || divider_img.is_some() {
                    // No DIV sheet existed for this chapter!
                    // Synthesize the Divider entry directly from RXX so the redundant DIV sheet can be completely omitted.
                    entries.push(CatalogEntryItem {
                        entry_type: "Divider".to_string(),
                        number: n_val.clone(),
                        title: title_val.clone(),
                        file: divider_img.unwrap_or_default(),
                        template: Some(resolve_divider_template(tpl_val.as_deref().unwrap_or("002"))),
                        image1: None,
                        image2: None,
                        title_en: ten_val.clone(),
                        file_en: None,
                        theme: rtf_theme.clone(),
                        ..Default::default()
                    });
                }
            }

            entries.push(CatalogEntryItem {
                entry_type: t_val,
                number: n_val,
                title: title_val,
                file: f_val,
                template: tpl_val,
                image1,
                image2,
                title_en: ten_val,
                file_en: fen_val,
                theme: rtf_theme,
                ..Default::default()
            });
            // Narrative chapters (RTF), not tabular data
            continue;
        }

        // Check if sheet is a CXX_XX chart / figure sheet
        if is_chart_sheet_with_profile(sheet_name, active_prof)
            && let Some((t_val, n_val, title_val, f_val, tpl_val)) = parse_chart_sheet_with_template(sheet)
        {
            let chart_theme = extract_theme_from_sheet(sheet);
            let is_vector = super::super::charts::spec::parse_chart_spec(sheet).is_some();
            let effective_file = if is_vector || f_val.is_empty() || !f_val.to_lowercase().ends_with(".png") {
                let filename = format!("{safe_name}.csv");
                let csv_content = raw_sheet_to_csv(sheet);
                table_csvs.push((filename.clone(), csv_content));
                if f_val.is_empty() { filename } else { f_val }
            } else {
                f_val
            };

            let title_en_val =
                super::super::charts::spec::parse_chart_spec(sheet).and_then(|s| if !s.title_en.is_empty() { Some(s.title_en) } else { None });

            entries.push(CatalogEntryItem {
                entry_type: t_val,
                number: n_val,
                title: title_val,
                file: effective_file,
                template: tpl_val,
                image1: None,
                image2: None,
                title_en: title_en_val,
                file_en: None,
                theme: chart_theme,
                ..Default::default()
            });
            // CXX sheets are graphic chart figures, not tabular data
            continue;
        }

        // Check if sheet is an MXX_XX map chart sheet
        if is_map_sheet(sheet_name)
            && let Some(map_info) = parse_map_sheet(sheet)
        {
            let map_theme = extract_theme_from_sheet(sheet).or(map_info.theme.clone());
            let filename = format!("{safe_name}.csv");
            let csv_content = raw_sheet_to_csv(sheet);
            table_csvs.push((filename.clone(), csv_content));

            let mut title_val = map_info.title.clone().unwrap_or_default();
            let mut title_en_val = map_info.title_en.clone();

            if (title_val.is_empty() || title_en_val.is_none()) && !map_info.data_csv_path.is_empty() {
                let norm_csv_path = map_info.data_csv_path.replace('\\', "/");
                let mut candidates = vec![std::path::PathBuf::from(&norm_csv_path), std::path::Path::new(".").join(&norm_csv_path)];
                if let Some(parent) = base_dir {
                    candidates.insert(0, parent.join(&norm_csv_path));
                }
                for c in &candidates {
                    if c.is_file() {
                        if let Ok(content) = std::fs::read_to_string(c)
                            && let Ok(parsed) = super::super::charts::spec::parse_map_data_csv(&content)
                        {
                            if title_val.is_empty() && !parsed.title.is_empty() {
                                title_val = parsed.title;
                            }
                            if title_en_val.is_none() && !parsed.title_en.is_empty() {
                                title_en_val = Some(parsed.title_en);
                            }
                        }
                        break;
                    }
                }
            }

            let num_val = extract_dotted_number(&title_val).unwrap_or_else(|| {
                let clean = sheet.name.trim();
                let stripped = clean.strip_prefix('M').or_else(|| clean.strip_prefix('m')).unwrap_or(clean);
                let stripped = stripped.strip_prefix("ap_").or_else(|| stripped.strip_prefix("ap")).unwrap_or(stripped);
                stripped.replace('_', ".")
            });

            let first_word = title_val.split_whitespace().next().unwrap_or("Grafik");
            let type_val = if ["grafik", "graph", "chart", "bagan", "diagram", "peta", "map"].iter().any(|k| first_word.eq_ignore_ascii_case(k)) {
                first_word.to_string()
            } else {
                "Grafik".to_string()
            };

            entries.push(CatalogEntryItem {
                entry_type: type_val,
                number: num_val.clone(),
                title: if title_val.is_empty() { format!("Grafik {num_val}") } else { title_val },
                file: filename,
                template: map_info.template,
                image1: None,
                image2: None,
                title_en: title_en_val,
                file_en: None,
                theme: map_theme,
                ..Default::default()
            });
            // MXX sheets are map chart figures, not tabular data
            continue;
        }

        // Check if sheet is the A02 publication-note sheet (title + RTF path)
        if is_note_sheet(sheet_name)
            && let Some((t_val, n_val, title_val, f_val, tpl_val)) = parse_note_sheet_with_template(sheet)
        {
            let note_theme = extract_theme_from_sheet(sheet);
            entries.push(CatalogEntryItem {
                entry_type: t_val,
                number: n_val,
                title: title_val,
                file: f_val,
                template: tpl_val,
                image1: None,
                image2: None,
                title_en: None,
                file_en: None,
                theme: note_theme,
                ..Default::default()
            });
            // The A02 sheet carries a narrative RTF note, not tabular data
            continue;
        }

        // 1. Process table metadata and table title
        let metadata = extract_table_sheet_metadata(sheet);
        let first_row = sheet.grid.get(metadata.table_title_row_idx).cloned().unwrap_or_default();
        let (t_val, n_val, title_val, f_val) = parse_catalog_entry(&first_row, &safe_name);
        let tpl_val = extract_template_from_sheet(sheet);
        let tbl_theme = extract_theme_from_sheet(sheet).or_else(|| current_table_theme.clone());
        let is_chart = is_chart_sheet(sheet_name) || t_val.eq_ignore_ascii_case("line") || title_val.to_lowercase().starts_with("gambar");

        entries.push(CatalogEntryItem {
            entry_type: t_val,
            number: n_val,
            title: title_val,
            file: f_val,
            template: tpl_val,
            image1: None,
            image2: None,
            title_en: None,
            file_en: None,
            theme: tbl_theme.clone(),
            chapter: metadata.chapter_title,
            chapter_en: metadata.chapter_title_en,
            section: metadata.section_title,
            section_en: metadata.section_title_en,
        });

        // 2. Process table or chart data for individual CSV
        if is_chart {
            let csv_content = raw_sheet_to_csv(sheet);
            table_csvs.push((format!("{safe_name}.csv"), csv_content));
        } else if let Some(table_csv) = worksheet_to_csv_with_theme_and_row(sheet, tbl_theme.as_deref(), metadata.table_title_row_idx) {
            table_csvs.push((format!("{safe_name}.csv"), table_csv));
        }
    }

    let has_any_template = entries.iter().any(|e| e.template.as_ref().map(|s| !s.trim().is_empty()).unwrap_or(false));
    let has_any_image = entries.iter().any(|e| e.image1.is_some() || e.image2.is_some());
    let has_any_bilingual = entries.iter().any(|e| {
        e.title_en.as_ref().map(|s| !s.trim().is_empty()).unwrap_or(false) || e.file_en.as_ref().map(|s| !s.trim().is_empty()).unwrap_or(false)
    });
    let has_any_theme = entries.iter().any(|e| e.theme.as_ref().map(|s| !s.trim().is_empty()).unwrap_or(false));
    let has_any_section = entries.iter().any(|e| {
        e.chapter.as_ref().is_some_and(|s| !s.trim().is_empty())
            || e.chapter_en.as_ref().is_some_and(|s| !s.trim().is_empty())
            || e.section.as_ref().is_some_and(|s| !s.trim().is_empty())
            || e.section_en.as_ref().is_some_and(|s| !s.trim().is_empty())
    });

    let mut header_cols = vec!["type", "number", "title", "file"];
    if has_any_template {
        header_cols.push("template");
    }
    if has_any_image {
        header_cols.push("image1");
        header_cols.push("image2");
    }
    if has_any_bilingual {
        header_cols.push("title_en");
        header_cols.push("file_en");
    }
    if has_any_theme {
        header_cols.push("theme");
    }
    if has_any_section {
        header_cols.push("chapter");
        header_cols.push("chapter_en");
        header_cols.push("section");
        header_cols.push("section_en");
    }

    let mut catalog_rows = Vec::with_capacity(1 + entries.len());
    catalog_rows.push(header_cols.join(","));

    for e in &entries {
        let mut row_cols = vec![escape_csv_field(&e.entry_type), escape_csv_field(&e.number), escape_csv_field(&e.title), escape_csv_field(&e.file)];
        if has_any_template {
            row_cols.push(escape_csv_field(e.template.as_deref().unwrap_or("")));
        }
        if has_any_image {
            row_cols.push(escape_csv_field(e.image1.as_deref().unwrap_or("")));
            row_cols.push(escape_csv_field(e.image2.as_deref().unwrap_or("")));
        }
        if has_any_bilingual {
            row_cols.push(escape_csv_field(e.title_en.as_deref().unwrap_or("")));
            row_cols.push(escape_csv_field(e.file_en.as_deref().unwrap_or("")));
        }
        if has_any_theme {
            row_cols.push(escape_csv_field(e.theme.as_deref().unwrap_or("")));
        }
        if has_any_section {
            row_cols.push(escape_csv_field(e.chapter.as_deref().unwrap_or("")));
            row_cols.push(escape_csv_field(e.chapter_en.as_deref().unwrap_or("")));
            row_cols.push(escape_csv_field(e.section.as_deref().unwrap_or("")));
            row_cols.push(escape_csv_field(e.section_en.as_deref().unwrap_or("")));
        }
        catalog_rows.push(row_cols.join(","));
    }

    ExcelConversionResult {
        catalog_csv_name: format!("{base_stem}_catalog.csv"),
        catalog_csv_content: catalog_rows.join("\n"),
        table_csvs,
        cover,
        batch_covers,
    }
}

/// Read `xl/_rels/workbook.xml.rels`: relationship id → zip path (normalized to `xl/…`).
fn read_xlsx_rels(archive: &mut ZipArchive<std::fs::File>) -> HashMap<String, String> {
    let mut rels: HashMap<String, String> = HashMap::new();
    // 1. Read xl/_rels/workbook.xml.rels to resolve relationship IDs
    if let Ok(mut r_file) = archive.by_name("xl/_rels/workbook.xml.rels") {
        let mut xml = String::new();
        let _ = r_file.read_to_string(&mut xml);
        let mut reader = quick_xml::Reader::from_str(&xml);
        reader.config_mut().trim_text(true);
        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(quick_xml::events::Event::Empty(ref e)) | Ok(quick_xml::events::Event::Start(ref e)) => {
                    if e.name().local_name().as_ref() == b"Relationship" {
                        let mut id = String::new();
                        let mut target = String::new();
                        for attr in e.attributes().flatten() {
                            if attr.key.local_name().as_ref() == b"Id" {
                                id = String::from_utf8_lossy(&attr.value).to_string();
                            } else if attr.key.local_name().as_ref() == b"Target" {
                                target = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                        if !id.is_empty() && !target.is_empty() {
                            let normalized = if target.starts_with('/') {
                                target.trim_start_matches('/').to_string()
                            } else if target.starts_with("xl/") {
                                target
                            } else {
                                format!("xl/{target}")
                            };
                            rels.insert(id, normalized);
                        }
                    }
                }
                Ok(quick_xml::events::Event::Eof) | Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
    }
    rels
}

/// Read `xl/workbook.xml`: sheet name → worksheet zip path (falls back to the positional name).
fn read_xlsx_sheet_list(archive: &mut ZipArchive<std::fs::File>, rels: &HashMap<String, String>) -> Vec<(String, String)> {
    let mut sheets_to_load: Vec<(String, String)> = Vec::new();
    if let Ok(mut wb_file) = archive.by_name("xl/workbook.xml") {
        let mut xml = String::new();
        let _ = wb_file.read_to_string(&mut xml);
        let mut reader = quick_xml::Reader::from_str(&xml);
        reader.config_mut().trim_text(true);
        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(quick_xml::events::Event::Empty(ref e)) | Ok(quick_xml::events::Event::Start(ref e)) => {
                    if e.name().local_name().as_ref() == b"sheet" {
                        let mut name = String::new();
                        let mut r_id = String::new();
                        for attr in e.attributes().flatten() {
                            if attr.key.local_name().as_ref() == b"name" {
                                name = String::from_utf8_lossy(&attr.value).to_string();
                            } else if attr.key.local_name().as_ref() == b"id" {
                                r_id = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                        let target = rels.get(&r_id).cloned().unwrap_or_else(|| format!("xl/worksheets/sheet{}.xml", sheets_to_load.len() + 1));
                        if !name.is_empty() {
                            sheets_to_load.push((name, target));
                        }
                    }
                }
                Ok(quick_xml::events::Event::Eof) | Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
    }

    sheets_to_load
}

/// Read `xl/sharedStrings.xml` into the shared string table.
fn read_xlsx_shared_strings(archive: &mut ZipArchive<std::fs::File>) -> Vec<String> {
    let mut shared_strings: Vec<String> = Vec::new();
    if let Ok(mut ss_file) = archive.by_name("xl/sharedStrings.xml") {
        let mut xml = String::new();
        let _ = ss_file.read_to_string(&mut xml);
        let mut reader = quick_xml::Reader::from_str(&xml);
        reader.config_mut().trim_text(false);
        let mut buf = Vec::new();
        let mut current_si = String::new();
        let mut inside_t = false;
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(quick_xml::events::Event::Start(ref e)) => {
                    if e.name().local_name().as_ref() == b"si" {
                        current_si.clear();
                    } else if e.name().local_name().as_ref() == b"t" {
                        inside_t = true;
                    }
                }
                Ok(quick_xml::events::Event::Text(ref t)) => {
                    if inside_t && let Ok(txt) = t.decode() {
                        current_si.push_str(&txt);
                    }
                }
                Ok(quick_xml::events::Event::End(ref e)) => {
                    if e.name().local_name().as_ref() == b"t" {
                        inside_t = false;
                    } else if e.name().local_name().as_ref() == b"si" {
                        shared_strings.push(std::mem::take(&mut current_si));
                    }
                }
                Ok(quick_xml::events::Event::Eof) | Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
    }
    shared_strings
}

/// Clean IEEE 754 floating point artifacts from numeric cell values (e.g. `4.0199999999999996` -> `4.02`).
pub fn clean_excel_numeric_str(s: &str) -> String {
    let trimmed = s.trim();
    if let Some((_int_part, dec_part)) = trimmed.split_once('.') {
        // If the fractional part has at least 8 digits and contains an artifact run of 00000 or 99999:
        if dec_part.len() >= 8
            && (dec_part.contains("99999") || dec_part.contains("00000"))
            && let Ok(val) = trimmed.parse::<f64>()
        {
            let rounded = (val * 1e10).round() / 1e10;
            let formatted = format!("{rounded:.10}");
            let cleaned = formatted.trim_end_matches('0').trim_end_matches('.');
            return if cleaned.is_empty() { "0".to_string() } else { cleaned.to_string() };
        }
    }
    trimmed.to_string()
}

/// Parse one worksheet XML into a named sheet (cells, merged ranges).
fn parse_worksheet_xml(sheet_name: String, xml: &str, shared_strings: &[String]) -> ExcelSheetData {
    let mut merges = Vec::new();
    let mut cell_map: HashMap<(usize, usize), String> = HashMap::new();
    let mut max_row = 0usize;
    let mut max_col = 0usize;

    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();

    let mut cur_coord: Option<(usize, usize)> = None;
    let mut cur_type = String::new();
    let mut inside_v = false;
    let mut inside_inline_t = false;
    let mut cur_v = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Empty(ref e)) => {
                if e.name().local_name().as_ref() == b"mergeCell" {
                    for attr in e.attributes().flatten() {
                        if attr.key.local_name().as_ref() == b"ref" {
                            let ref_str = String::from_utf8_lossy(&attr.value);
                            if let Some(range) = parse_range(&ref_str) {
                                merges.push(range);
                            }
                        }
                    }
                }
            }
            Ok(quick_xml::events::Event::Start(ref e)) => match e.name().local_name().as_ref() {
                b"mergeCell" => {
                    for attr in e.attributes().flatten() {
                        if attr.key.local_name().as_ref() == b"ref" {
                            let ref_str = String::from_utf8_lossy(&attr.value);
                            if let Some(range) = parse_range(&ref_str) {
                                merges.push(range);
                            }
                        }
                    }
                }
                b"c" => {
                    cur_v.clear();
                    cur_type.clear();
                    cur_coord = None;
                    for attr in e.attributes().flatten() {
                        if attr.key.local_name().as_ref() == b"r" {
                            let r_val = String::from_utf8_lossy(&attr.value);
                            cur_coord = parse_cell_ref(&r_val);
                        } else if attr.key.local_name().as_ref() == b"t" {
                            cur_type = String::from_utf8_lossy(&attr.value).to_string();
                        }
                    }
                }
                b"v" => {
                    inside_v = true;
                    cur_v.clear();
                }
                b"t" if cur_coord.is_some() => {
                    inside_inline_t = true;
                }
                _ => {}
            },
            Ok(quick_xml::events::Event::Text(ref t)) => {
                if (inside_v || inside_inline_t)
                    && let Ok(txt) = t.decode()
                {
                    cur_v.push_str(&txt);
                }
            }
            Ok(quick_xml::events::Event::End(ref e)) => match e.name().local_name().as_ref() {
                b"v" => {
                    inside_v = false;
                }
                b"t" => {
                    inside_inline_t = false;
                }
                b"c" => {
                    if let Some((c, r)) = cur_coord {
                        let val_str = if cur_type == "s" {
                            let idx = cur_v.trim().parse::<usize>().unwrap_or(usize::MAX);
                            shared_strings.get(idx).cloned().unwrap_or_default()
                        } else {
                            clean_excel_numeric_str(&cur_v)
                        };
                        if !val_str.is_empty() {
                            max_col = max_col.max(c);
                            max_row = max_row.max(r);
                            cell_map.insert((c, r), val_str);
                        }
                    }
                    cur_coord = None;
                    cur_v.clear();
                }
                _ => {}
            },
            Ok(quick_xml::events::Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    // Build 2D grid
    let num_rows = if cell_map.is_empty() { 0 } else { max_row + 1 };
    let num_cols = if cell_map.is_empty() { 0 } else { max_col + 1 };
    let mut grid = vec![vec![String::new(); num_cols]; num_rows];
    for ((c, r), val) in cell_map {
        if r < num_rows && c < num_cols {
            grid[r][c] = val;
        }
    }

    ExcelSheetData { name: sheet_name, grid, merges }
}

/// Parse all worksheets from an `.xlsx` file using `zip` and `quick-xml`.
pub fn parse_xlsx_sheets(path: &str) -> Result<Vec<ExcelSheetData>, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("Cannot open file '{path}': {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Invalid XLSX archive '{path}': {e}"))?;

    let rels = read_xlsx_rels(&mut archive);
    let sheets_to_load = read_xlsx_sheet_list(&mut archive, &rels);
    if sheets_to_load.is_empty() {
        return Err("No sheets found in workbook".into());
    }
    let shared_strings = read_xlsx_shared_strings(&mut archive);

    // 4. Read each worksheet
    let mut result_sheets = Vec::new();
    for (sheet_name, target_path) in sheets_to_load {
        let Ok(mut ws_file) = archive.by_name(&target_path) else {
            continue;
        };
        let mut xml = String::new();
        let _ = ws_file.read_to_string(&mut xml);
        result_sheets.push(parse_worksheet_xml(sheet_name, &xml, &shared_strings));
    }

    Ok(result_sheets)
}

/// Result package from converting an XLSX file.
#[derive(Debug, Clone, Default)]
pub struct ConvertedExcelPackage {
    pub parent_dir: String,
    pub table_count: usize,
    pub catalog_path: String,
    pub table_paths: Vec<String>,
    pub zip_path: String,
    pub zip_name: String,
    pub zip_bytes: Vec<u8>,
    pub csv_files: Vec<(String, String)>,
    pub cover: Option<ExcelCoverData>,
    pub batch_covers: Vec<ExcelCoverData>,
}

/// Create a ZIP archive from a slice of (filename, file_content) entries.
pub fn create_csv_zip(files: &[(&str, &str)]) -> Result<Vec<u8>, String> {
    if files.is_empty() {
        return Err("No CSV files to include in zip archive".into());
    }
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (filename, content) in files {
            z.start_file(*filename, options).map_err(|e| format!("Failed to add '{filename}' to zip archive: {e}"))?;
            z.write_all(content.as_bytes()).map_err(|e| format!("Failed to write '{filename}' content to zip archive: {e}"))?;
        }
        z.finish().map_err(|e| format!("Failed to finalize zip archive: {e}"))?;
    }
    Ok(buf.into_inner())
}

/// Execute conversion of an XLSX file into catalog CSV, table CSVs, and a combined ZIP archive saved in the same directory.
pub fn execute_convert_excel(path: &str) -> Result<ConvertedExcelPackage, String> {
    execute_convert_excel_with_profile(path, None)
}

pub fn execute_convert_excel_with_profile(
    path: &str,
    profile: Option<&super::super::profiles::PubgenProfile>,
) -> Result<ConvertedExcelPackage, String> {
    let p = Path::new(path);
    if !p.exists() {
        return Err(format!("File does not exist: {path}"));
    }

    let parent_dir = p.parent().unwrap_or(Path::new("."));
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("excel_data");

    let sheets = parse_xlsx_sheets(path)?;
    if sheets.is_empty() {
        return Err("No worksheets could be extracted from file".into());
    }

    let converted = convert_excel_to_csv_data_with_profile(&sheets, stem, Some(parent_dir), profile);

    // 1. Write catalog CSV
    let catalog_path = parent_dir.join(&converted.catalog_csv_name);
    std::fs::write(&catalog_path, &converted.catalog_csv_content)
        .map_err(|e| format!("Failed to write catalog CSV '{}': {e}", catalog_path.display()))?;

    // 2. Write individual table CSVs
    let table_count = converted.table_csvs.len();
    let mut table_paths = Vec::with_capacity(table_count);
    for (tbl_name, tbl_content) in &converted.table_csvs {
        let tbl_path = parent_dir.join(tbl_name);
        std::fs::write(&tbl_path, tbl_content).map_err(|e| format!("Failed to write table CSV '{}': {e}", tbl_path.display()))?;
        table_paths.push(tbl_path.to_string_lossy().to_string());
    }

    // 3. Assemble all generated CSVs and build ZIP archive
    let mut csv_files = Vec::with_capacity(1 + table_count);
    csv_files.push((converted.catalog_csv_name.clone(), converted.catalog_csv_content.clone()));
    for (tbl_name, tbl_content) in &converted.table_csvs {
        csv_files.push((tbl_name.clone(), tbl_content.clone()));
    }

    let files_to_zip: Vec<(&str, &str)> = csv_files.iter().map(|(n, c)| (n.as_str(), c.as_str())).collect();
    let zip_bytes = create_csv_zip(&files_to_zip)?;

    let zip_name = format!("{stem}_csvs.zip");
    let zip_path = parent_dir.join(&zip_name);
    std::fs::write(&zip_path, &zip_bytes).map_err(|e| format!("Failed to write ZIP archive '{}': {e}", zip_path.display()))?;

    Ok(ConvertedExcelPackage {
        parent_dir: parent_dir.to_string_lossy().to_string(),
        table_count,
        catalog_path: catalog_path.to_string_lossy().to_string(),
        table_paths,
        zip_path: zip_path.to_string_lossy().to_string(),
        zip_name,
        zip_bytes,
        csv_files,
        cover: converted.cover,
        batch_covers: converted.batch_covers,
    })
}
