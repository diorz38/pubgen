//! Excel (.xlsx) to CSV Data helper for Pubgen.
//!
//! Converts multi-sheet Excel workbooks into:
//! 1. One catalog CSV for `Page from CSV` (Card 1) with 4 columns: `type,number,title,file`
//!    extracted from the first row of each sheet.
//! 2. Individual table CSVs for each sheet (named from the sheet name) with auto-detected
//!    merged headers (using the `--` stacked header notation).

mod convert;
mod panel;
mod sheets;
#[cfg(test)]
pub(crate) mod tests;

pub use pubgen_core::excel::{ExcelSheetData, build_merged_table_headers, is_table_note_or_source_row, matches_table_note_keyword};

pub use convert::{
    ConvertedExcelPackage, TableSheetMetadata, clean_excel_numeric_str, convert_excel_to_csv_data, convert_excel_to_csv_data_with_dir,
    convert_excel_to_csv_data_with_profile, create_csv_zip, execute_convert_excel, execute_convert_excel_with_profile, extract_table_sheet_metadata,
    parse_xlsx_sheets, raw_sheet_to_csv, worksheet_to_csv, worksheet_to_csv_with_theme, worksheet_to_csv_with_theme_and_row,
};
pub(crate) use panel::{apply_excel_cover, master_excel_ui};
pub use panel::{cover_style_index, execute_download_csv_zip, execute_excel_and_generate, execute_excel_to_csvs, generate_publication_pages};
pub use sheets::{
    MapSheetInfo, THEME_KEYS, TableNoteItem, detect_profile_from_sheets, escape_csv_field, extract_divider_image_from_rxx, extract_dotted_number,
    extract_field_for_keys, extract_field_lenient, extract_first_two_digit_number, extract_template_from_sheet, extract_theme_from_sheet,
    format_table_number, is_b_sheet, is_chart_sheet, is_chart_sheet_with_profile, is_cover_sheet, is_cover_sheet_with_profile, is_divider_sheet,
    is_divider_sheet_with_profile, is_g_sheet, is_ignored_sheet, is_map_sheet, is_note_sheet, is_rtf_review_sheet, is_table_note_continuation_row,
    is_table_sheet_core, is_table_sheet_landscape, is_table_sheet_name, is_table_sheet_name_with_profile, matches_table_note_keyword_with_profile,
    parse_batch_cover_sheet, parse_catalog_entry, parse_cell_ref, parse_chart_sheet, parse_chart_sheet_with_template, parse_cover_sheet,
    parse_divider_sheet, parse_divider_sheet_bilingual, parse_divider_sheet_with_template, parse_map_sheet, parse_note_sheet,
    parse_note_sheet_with_template, parse_range, parse_rtf_review_sheet, parse_rtf_review_sheet_bilingual, parse_rtf_review_sheet_with_template,
    parse_sheet_images, parse_table_note_row, resolve_divider_template, sanitize_filename, split_and_harmonize_table_title, split_divider_title,
};

/// Cover values read from the `COVER` sheet (key/value rows, e.g. `title1 | PRODUK ...`).
#[derive(Debug, Clone, Default)]
pub struct ExcelCoverData {
    pub style: String,
    pub level: String,
    pub title1: String,
    pub title2: String,
    pub title_en: String,
    /// Publication title for the running footer of profiles that print it (COVER key
    /// `Title publication`); falls back to `title1` when the sheet has no such row.
    pub title_publication: String,
    pub year: String,
    pub volume: String,
    pub catalogue: String,
    pub code: String,
    pub agency: String,
    pub pub_office: String,
    pub image_hero: String,
    pub image_landscape: String,
    pub logo: String,
    pub table_theme: String,
    pub event_theme: String,
    pub office_address: String,
    pub palette: String,
    pub release_no: String,
    pub release_date: String,
    pub release_month: String,
    pub point: String,
    pub qr_code: String,
    pub pic_name: String,
    pub pic_photo: String,
    pub pic_position: String,
    pub pic_office: String,
    pub pic_phone: String,
    pub pic_email: String,
    pub image_theme1: String,
    pub image_theme2: String,
    pub points_body: Vec<String>,
}

/// Generated CSV data from conversion.
#[derive(Debug, Clone, Default)]
pub struct ExcelConversionResult {
    pub catalog_csv_name: String,
    pub catalog_csv_content: String,
    /// (filename, csv_content)
    pub table_csvs: Vec<(String, String)>,
    /// Values for the Publication Cover card, taken from the `COVER` sheet if present.
    pub cover: Option<ExcelCoverData>,
    pub batch_covers: Vec<ExcelCoverData>,
}
