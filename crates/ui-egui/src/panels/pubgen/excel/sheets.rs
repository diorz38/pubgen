//! Excel sheet classification, cell/range parsing, title harmonization, and metadata parsers.

use super::super::locale;
use super::{ExcelCoverData, ExcelSheetData, matches_table_note_keyword};

pub fn parse_cell_ref(r: &str) -> Option<(usize, usize)> {
    let mut col_str = String::new();
    let mut row_str = String::new();
    for ch in r.chars() {
        if ch.is_ascii_alphabetic() {
            col_str.push(ch.to_ascii_uppercase());
        } else if ch.is_ascii_digit() {
            row_str.push(ch);
        }
    }
    if col_str.is_empty() || row_str.is_empty() {
        return None;
    }
    let row: usize = row_str.parse::<usize>().ok()?.saturating_sub(1);
    let mut col: usize = 0;
    for b in col_str.bytes() {
        col = col.saturating_mul(26).saturating_add((b - b'A' + 1) as usize);
    }
    Some((col.saturating_sub(1), row))
}

/// Parse an Excel cell range (e.g. "B2:C2" -> ((1, 1), (2, 1))).
pub fn parse_range(ref_str: &str) -> Option<((usize, usize), (usize, usize))> {
    let (s, e) = ref_str.split_once(':')?;
    let start = parse_cell_ref(s)?;
    let end = parse_cell_ref(e)?;
    let min_col = start.0.min(end.0);
    let max_col = start.0.max(end.0);
    let min_row = start.1.min(end.1);
    let max_row = start.1.max(end.1);
    Some(((min_col, min_row), (max_col, max_row)))
}

/// Sanitize sheet name for safe filename on all platforms.
pub fn sanitize_filename(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect();
    let trimmed = sanitized.trim();
    if trimmed.is_empty() { "sheet".to_string() } else { trimmed.to_string() }
}

/// Escape a string for RFC 4180 CSV output.
pub fn escape_csv_field(val: &str) -> String {
    if val.contains(',') || val.contains('"') || val.contains('\n') || val.contains('\r') || val.contains(';') {
        let escaped = val.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        val.to_string()
    }
}

/// Parse the first row of an Excel sheet into `(type, number, title, file)`.
/// Format table number into standard 4-digit dot-separated string "XX.XX" (e.g. "01.01")
/// or 6-digit dot-separated string "XX.XX.XX" (e.g. "02.01.01").
pub fn format_table_number(num_val: &str, sheet_name: &str) -> String {
    let n = num_val.trim().trim_matches(|c| c == ':' || c == ';' || c == '.');
    let split_char = if n.contains('.') {
        Some('.')
    } else if n.contains('_') {
        Some('_')
    } else if n.contains('-') {
        Some('-')
    } else {
        None
    };

    if let Some(ch) = split_char {
        let parts: Vec<&str> = n.split(ch).collect();
        if parts.len() == 2
            && let Ok(p1) = parts[0].parse::<u32>()
            && let Ok(p2) = parts[1].parse::<u32>()
        {
            return format!("{p1:02}.{p2:02}");
        } else if parts.len() == 3
            && let Ok(p1) = parts[0].parse::<u32>()
            && let Ok(p2) = parts[1].parse::<u32>()
            && let Ok(p3) = parts[2].parse::<u32>()
        {
            return format!("{p1:02}.{p2:02}.{p3:02}");
        }
    }

    let f = sheet_name.trim().strip_suffix(".csv").unwrap_or(sheet_name.trim());
    let f_clean = f.strip_suffix("_L").or_else(|| f.strip_suffix("_l")).unwrap_or(f);
    if f_clean.contains('_') {
        let parts: Vec<&str> = f_clean.split('_').collect();
        if parts.len() == 2
            && let Ok(p1) = parts[0].parse::<u32>()
            && let Ok(p2) = parts[1].parse::<u32>()
        {
            return format!("{p1:02}.{p2:02}");
        } else if parts.len() == 3
            && let Ok(p1) = parts[0].parse::<u32>()
            && let Ok(p2) = parts[1].parse::<u32>()
            && let Ok(p3) = parts[2].parse::<u32>()
        {
            return format!("{p1:02}.{p2:02}.{p3:02}");
        }
    }

    if !n.is_empty() { n.to_string() } else { sheet_name.to_string() }
}

/// Check if a core sheet name is formatted as `XX_XX` or `XX_XX_XX` with all-numeric segments.
pub fn is_table_sheet_core(s: &str) -> bool {
    let parts: Vec<&str> = s.split('_').collect();
    (parts.len() == 2 || parts.len() == 3) && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

/// Check whether an Excel sheet name represents a landscape continuation sheet (suffix "L" or "_L").
/// For example: "02_01_L", "02_01L", "02_01_01_L", "02_01_01L".
pub fn is_table_sheet_landscape(sheet_name: &str) -> bool {
    let s = sheet_name.trim().strip_suffix(".csv").unwrap_or(sheet_name.trim());
    let upper = s.to_ascii_uppercase();
    if let Some(core) = upper.strip_suffix("_L") {
        is_table_sheet_core(core)
    } else if upper.ends_with('L') && upper.len() >= 2 {
        let core = &upper[..upper.len() - 1];
        is_table_sheet_core(core)
    } else {
        false
    }
}

/// Check if a sheet is named `XX_XX` or `XX_XX_XX` (e.g. 01_01, 02_03, 02_01_01, etc.),
/// including landscape continuation sheets with suffix "L".
pub fn is_table_sheet_name(sheet_name: &str) -> bool {
    let s = sheet_name.trim().strip_suffix(".csv").unwrap_or(sheet_name.trim());
    if is_table_sheet_core(s) {
        return true;
    }
    is_table_sheet_landscape(s)
}

pub fn is_table_sheet_name_with_profile(sheet_name: &str, profile: &super::super::profiles::PubgenProfile) -> bool {
    let s = sheet_name.trim().strip_suffix(".csv").unwrap_or(sheet_name.trim());
    is_table_sheet_name(s) || profile.sheet_routing.matches_table(s)
}

/// Auto-detects the most suitable publication profile ID based on sheet names in the workbook.
pub fn detect_profile_from_sheets(sheet_names: &[impl AsRef<str>]) -> &'static str {
    for name in sheet_names {
        let s = name.as_ref().trim();
        let lower = s.to_lowercase();
        if lower.starts_with("brs")
            || lower.contains("ringkasan")
            || lower.contains("utama")
            || lower == "point"
            || (lower == "cov"
                && sheet_names.iter().any(|n| {
                    let nl = n.as_ref().trim().to_lowercase();
                    nl == "point" || nl.starts_with('u') || nl.starts_with('t')
                }))
        {
            return "bps_brs";
        }
        if lower.contains("balancesheet")
            || lower.contains("income_statement")
            || lower.contains("cashflow")
            || lower.contains("financial")
            || lower == "p&l"
        {
            return "corporate_annual";
        }
        if lower.contains("pendahuluan")
            || lower.contains("metodologi")
            || lower.contains("abstrak")
            || lower.contains("pembahasan")
            || lower.contains("kesimpulan")
        {
            return "academic_monograph";
        }
    }
    "bps_dda"
}

/// Split bilingual table title and harmonize trailing year (e.g. ", 2025") across both lines:
/// Line 1: Indonesian text, [year]
/// Line 2: English text, [year]
pub fn split_and_harmonize_table_title(title: &str, title_en_opt: Option<&str>) -> (String, Option<String>) {
    let (id_raw, en_raw_opt) = if let Some((id, en)) = locale::split_pair(title) {
        (id.to_string(), Some(en.to_string()))
    } else if let Some(en) = title_en_opt.filter(|s| !s.trim().is_empty()) {
        (title.trim().to_string(), Some(en.trim().to_string()))
    } else {
        (title.trim().to_string(), None)
    };

    let id_trimmed = id_raw.trim();
    // Strip redundant "Tabel XX.XX" prefix from the Indonesian title so it doesn't
    // duplicate the table kicker/number columns on table pages.
    let id_cleaned = super::super::toc::strip_tablepage_title_prefix(id_trimmed, "", "Tabel");

    let Some(en_raw) = en_raw_opt else {
        return (id_cleaned.to_string(), None);
    };

    let en_trimmed = en_raw.trim();

    // Strip any redundant "Table XX.XX" or "Tabel XX.XX" prefix from the English line
    // so it doesn't duplicate the table kicker/number columns in bilingual table pages.
    let en_cleaned = super::super::toc::strip_tablepage_title_prefix(en_trimmed, "", "Table");

    let id_year = extract_trailing_year(id_cleaned);
    let en_year = extract_trailing_year(en_cleaned);

    let (final_id, final_en) = match (id_year, en_year) {
        (None, Some(yr)) => {
            let id_clean = id_cleaned.trim_end_matches(',').trim_end();
            (format!("{id_clean}, {yr}"), en_cleaned.to_string())
        }
        (Some(yr), None) => {
            let en_clean = en_cleaned.trim_end_matches(',').trim_end();
            (id_cleaned.to_string(), format!("{en_clean}, {yr}"))
        }
        _ => (id_cleaned.to_string(), en_cleaned.to_string()),
    };

    (final_id, Some(final_en))
}

fn extract_trailing_year(s: &str) -> Option<&str> {
    let trimmed = s.trim();
    if trimmed.len() >= 4 {
        let last_4 = &trimmed[trimmed.len() - 4..];
        if last_4.chars().all(|c| c.is_ascii_digit()) {
            return Some(last_4);
        }
    }
    None
}

/// "Tabel 02.03 Jumlah Pegawai Negeri Sipil Pemerintah..."
/// -> type: "Tabel", number: "02.03", title: "Jumlah Pegawai...", file: sheet_name
pub fn parse_catalog_entry(first_row_cells: &[String], sheet_name: &str) -> (String, String, String, String) {
    let non_empty: Vec<&str> = first_row_cells.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if non_empty.is_empty() {
        return ("Tabel".into(), sheet_name.into(), sheet_name.into(), sheet_name.into());
    }

    if non_empty.len() >= 3 {
        // First row cells are already split: [type, number, title...]
        let t = non_empty[0].to_string();
        let n = non_empty[1].trim_matches(|c| c == ':' || c == ';').to_string();
        let title = non_empty[2..].join(" ");
        return (t, n, title, sheet_name.into());
    }

    // Title is contained in a single cell (often merged A1..D1)
    let full = non_empty.join(" ");
    let words: Vec<&str> = full.split_whitespace().collect();
    if words.len() >= 3 {
        let first_lower = words[0].to_lowercase();
        let is_type = ["tabel", "table", "grafik", "graph", "bagan", "chart", "bab", "chapter", "section", "peta", "map"]
            .iter()
            .any(|k| first_lower.starts_with(k));

        if is_type {
            let t = words[0].to_string();
            let n = words[1].trim_matches(|c| c == ':' || c == ';').to_string();
            let title = if let Some(pos) = full.find(words[1]) {
                let after = &full[pos + words[1].len()..];
                after.trim().to_string()
            } else {
                words[2..].join(" ")
            };
            return (t, n, title, sheet_name.into());
        }

        // What if word 0 is already a number/code (e.g. "02.03 Judul...")
        if words[0].chars().any(|c| c.is_ascii_digit()) {
            let n = words[0].trim_matches(|c| c == ':' || c == ';' || c == '.').to_string();
            let title = if let Some(pos) = full.find(words[0]) {
                let after = &full[pos + words[0].len()..];
                after.trim().to_string()
            } else {
                words[1..].join(" ")
            };
            return ("Tabel".into(), n, title, sheet_name.into());
        }
    }

    if words.len() == 2 {
        return ("Tabel".into(), words[0].into(), words[1].into(), sheet_name.into());
    }

    ("Tabel".into(), sheet_name.into(), full, sheet_name.into())
}

/// Check if a sheet is an RTF review sheet (named RXX where XX is 01-99, or R_01, Review, Ulasan, etc.).
pub fn is_rtf_review_sheet(sheet_name: &str) -> bool {
    let s = sheet_name.trim();
    if s.is_empty() {
        return false;
    }
    let lower = s.to_lowercase();
    if lower == "ulasan" || lower == "review" || lower == "editorial" {
        return true;
    }
    if lower.starts_with("ulasan") || lower.starts_with("review") || lower.starts_with("editorial") {
        return true;
    }
    if let Some(rest) = lower.strip_prefix('r') {
        let rest_clean = rest.trim_start_matches(['_', '-', ' ', '.']);
        if !rest_clean.is_empty() && rest_clean.chars().all(|c| c.is_ascii_digit()) {
            return true;
        }
    }
    false
}

/// Extract first two-digit number from a string, e.g. "BAB 01 Pemerintahan" -> "01".
pub fn extract_first_two_digit_number(text: &str) -> Option<String> {
    let mut num_str = String::new();
    let mut in_num = false;
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            num_str.push(ch);
            in_num = true;
        } else if in_num {
            break;
        }
    }
    if num_str.is_empty() {
        None
    } else if let Ok(val) = num_str.parse::<u32>() {
        Some(format!("{val:02}"))
    } else {
        Some(num_str)
    }
}

/// Check if a sheet carries Publication Cover values (named `COVER` or `COV` or `SAMPUL`).
pub fn is_cover_sheet(sheet_name: &str) -> bool {
    let s = sheet_name.trim();
    s.eq_ignore_ascii_case("cover") || s.eq_ignore_ascii_case("cov") || s.eq_ignore_ascii_case("sampul")
}

pub fn is_cover_sheet_with_profile(sheet_name: &str, profile: &super::super::profiles::PubgenProfile) -> bool {
    is_cover_sheet(sheet_name) || profile.sheet_routing.matches_cover(sheet_name)
}

/// Sheets that are lookup/legend lists (e.g. dropdown sources), never publication pages.
pub fn is_ignored_sheet(sheet_name: &str) -> bool {
    sheet_name.trim().eq_ignore_ascii_case("note")
}

/// Parse a sheet containing either a table of covers (rows with Title, Style, Palette headers)
/// or fall back to the single key-value `COVER` sheet format.
pub fn parse_batch_cover_sheet(sheet: &ExcelSheetData) -> Vec<ExcelCoverData> {
    if sheet.grid.is_empty() {
        return Vec::new();
    }
    let header = &sheet.grid[0];
    let norm = |s: &str| -> String { s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect() };
    let title_col = header.iter().position(|h| {
        let n = norm(h);
        n == "title" || n == "title1" || n == "judul" || n == "publication" || n == "publikasi"
    });
    let style_col = header.iter().position(|h| {
        let n = norm(h);
        n == "style" || n == "coverstyle" || n == "template" || n == "desain"
    });

    if let (Some(t_col), Some(s_col)) = (title_col, style_col) {
        let palette_col = header.iter().position(|h| {
            let n = norm(h);
            n == "palette" || n == "aipalette" || n == "colorpalette" || n == "palet"
        });
        let title2_col = header.iter().position(|h| {
            let n = norm(h);
            n == "title2" || n == "subtitle"
        });
        let year_col = header.iter().position(|h| {
            let n = norm(h);
            n == "year" || n == "tahun"
        });
        let vol_col = header.iter().position(|h| {
            let n = norm(h);
            n == "volume" || n == "vol"
        });

        let mut items = Vec::new();
        for row in sheet.grid.iter().skip(1) {
            let title = row.get(t_col).map(|s| s.trim()).unwrap_or("");
            let style = row.get(s_col).map(|s| s.trim()).unwrap_or("");
            if title.is_empty() && style.is_empty() {
                continue;
            }
            let palette = palette_col.and_then(|c| row.get(c)).map(|s| s.trim()).unwrap_or("").to_string();
            let title2 = title2_col.and_then(|c| row.get(c)).map(|s| s.trim()).unwrap_or("").to_string();
            let year = year_col.and_then(|c| row.get(c)).map(|s| s.trim()).unwrap_or("").to_string();
            let volume = vol_col.and_then(|c| row.get(c)).map(|s| s.trim()).unwrap_or("").to_string();

            items.push(ExcelCoverData { title1: title.to_string(), style: style.to_string(), palette, title2, year, volume, ..Default::default() });
        }
        if !items.is_empty() {
            return items;
        }
    }

    vec![parse_cover_sheet(sheet)]
}

/// Parse the `COVER` sheet: one `key | value` row per field (see `ExcelCoverData`).
pub fn parse_cover_sheet(sheet: &ExcelSheetData) -> ExcelCoverData {
    let mut cover = ExcelCoverData::default();
    for (row_idx, row) in sheet.grid.iter().enumerate() {
        let Some(key) = row.first().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) else {
            // Even if key column is empty, check if row 3 (0-indexed 2) has col 2
            if row_idx == 2 && row.len() > 1 && !row[1].trim().is_empty() && cover.title_en.is_empty() {
                let v = row[1..].iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
                cover.title_en = v.clone();
                if cover.title2.is_empty() {
                    cover.title2 = v;
                }
            }
            continue;
        };
        // A value may span several columns (e.g. volume = 13, year = 2026).
        let value = row[1..].iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        if value.is_empty() {
            continue;
        }
        let norm: String = key.chars().filter(|c| !matches!(c, '_' | ' ' | '-')).collect();
        let slot = match norm.as_str() {
            "style" => &mut cover.style,
            "level" => &mut cover.level,
            "titleid" | "title1" | "title" => &mut cover.title1,
            // The publication title a profile can print in its running footer. A separate row from
            // the cover headline lets a workbook title the sheet differently from the cover art.
            "titlepublication" | "titlepub" | "judulpublikasi" => &mut cover.title_publication,
            "title2" => {
                cover.title2 = value.clone();
                if cover.title_en.is_empty() {
                    cover.title_en = value;
                }
                continue;
            }
            "titleen" => &mut cover.title_en,
            "year" => &mut cover.year,
            "volume" => &mut cover.volume,
            "nocatalogue" | "catalogue" | "catalog" | "katalog" => &mut cover.catalogue,
            "issn" | "isbn" | "code" => &mut cover.code,
            "officename" | "agency" | "lembaga" => &mut cover.agency,
            "puboffice" | "kantorpublikasi" => &mut cover.pub_office,
            "image1" | "imagehero" | "image" => &mut cover.image_hero,
            "imagelanscape" | "imagelandscape" | "landscape" => &mut cover.image_landscape,
            "officelogo" | "logo" => &mut cover.logo,
            "officeaddress" | "office_address" | "address" | "alamatkantor" | "alamat" => &mut cover.office_address,
            "tabletheme" | "theme" | "tablecolor" | "color" | "colortheme" | "warna" => &mut cover.table_theme,
            "eventtheme" | "themeevent" | "imageback" | "backimage" | "backcover" => &mut cover.event_theme,
            "palette" | "aipalette" | "colorpalette" | "palet" => &mut cover.palette,
            "no" | "nomor" | "releaseno" | "no_release" | "norelease" => &mut cover.release_no,
            "date" | "tanggal" | "tgl" => &mut cover.release_date,
            "month" | "bulan" => &mut cover.release_month,
            "point" | "poin" | "highlight" => &mut cover.point,
            "qr" | "qrcode" | "qr_code" => &mut cover.qr_code,
            "picname" | "pic" | "narasumber" | "nama" => &mut cover.pic_name,
            "picphoto" | "photo" | "foto" => &mut cover.pic_photo,
            "position" | "jabatan" => &mut cover.pic_position,
            "office" | "kantor" => &mut cover.pic_office,
            "phone" | "telepon" | "telp" => &mut cover.pic_phone,
            "email" | "surel" => &mut cover.pic_email,
            "imagetheme1" | "theme1" => &mut cover.image_theme1,
            "imagetheme2" | "theme2" => &mut cover.image_theme2,
            _ => {
                // If it is row 3 (0-indexed 2) and title_en isn't set yet:
                if row_idx == 2 && cover.title_en.is_empty() {
                    cover.title_en = value.clone();
                    if cover.title2.is_empty() {
                        cover.title2 = value;
                    }
                }
                continue;
            }
        };
        *slot = value;
    }
    // Final fallback check for row 3 (0-indexed 2) if title_en is still empty
    if cover.title_en.is_empty() && sheet.grid.len() > 2 {
        let row3 = &sheet.grid[2];
        if row3.len() > 1 && !row3[1].trim().is_empty() {
            let v = row3[1..].iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
            cover.title_en = v.clone();
            if cover.title2.is_empty() {
                cover.title2 = v;
            }
        }
    }
    cover
}

/// Keys recognized for custom page template or divider selection in Excel sheets.
pub const TEMPLATE_KEYS: &[&str] =
    &["divider", "dividers", "diivider", "diividers", "diivder", "template", "templates", "tpl", "pembatas", "layout", "style"];

fn key_matches(k: &str, expected_keys: &[&str]) -> bool {
    let k_norm: String = k.chars().filter(|c| !matches!(c, '_' | ' ' | '-')).collect();
    expected_keys.iter().any(|key| {
        let key_norm: String = key.chars().filter(|c| !matches!(c, '_' | ' ' | '-')).collect();
        k_norm.eq_ignore_ascii_case(&key_norm)
    })
}

/// Extract the value for any of the given expected keys from a row of cells.
pub fn extract_field_for_keys(row: &[String], expected_keys: &[&str]) -> Option<String> {
    for cell in row {
        let t = cell.trim();
        for sep in [';', ':', '='] {
            if let Some((k, v)) = t.split_once(sep)
                && key_matches(k.trim(), expected_keys)
            {
                let val = v.trim().trim_matches('"').trim().to_string();
                if !val.is_empty() {
                    return Some(val);
                }
            }
        }
    }
    let non_empty: Vec<&str> = row.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if non_empty.len() >= 2 && key_matches(non_empty[0], expected_keys) {
        let val = non_empty[1].trim_matches('"').trim().to_string();
        if !val.is_empty() {
            return Some(val);
        }
    }
    if non_empty.len() == 1 {
        let cell = non_empty[0];
        if let Some((k, v)) = cell.split_once(|c: char| c.is_whitespace())
            && key_matches(k.trim(), expected_keys)
        {
            let val = v.trim().trim_matches('"').trim().to_string();
            if !val.is_empty() {
                return Some(val);
            }
        }
    }
    None
}

/// Search for an optional template / divider specifier across any row in the sheet grid.
pub fn extract_template_from_sheet(sheet: &ExcelSheetData) -> Option<String> {
    for row in &sheet.grid {
        if let Some(tpl) = extract_field_for_keys(row, TEMPLATE_KEYS) {
            return Some(tpl);
        }
    }
    None
}

/// Keys recognized for custom table color theme selection in Excel sheets.
pub const THEME_KEYS: &[&str] =
    &["table_theme", "tabletheme", "theme", "themes", "table_color", "tablecolor", "color", "colortheme", "color_theme", "warna"];

/// Search for an optional table color theme specifier across any row in the sheet grid.
pub fn extract_theme_from_sheet(sheet: &ExcelSheetData) -> Option<String> {
    for row in &sheet.grid {
        if let Some(th) = extract_field_for_keys(row, THEME_KEYS) {
            return Some(th);
        }
    }
    None
}

/// Keys recognized for the divider background / infographic image.
pub const IMAGE_DIV_KEYS: &[&str] = &[
    "image_div",
    "imagediv",
    "image_divider",
    "imagedivider",
    "divider_image",
    "div_image",
    "gambar_div",
    "gambar_pembatas",
    "foto_div",
    "image",
    "photo",
    "hero",
    "gambar",
    "infografik",
];

/// Extract the divider image from an RXX review sheet (taken from row #6 col #2 / `image_div`).
pub fn extract_divider_image_from_rxx(sheet: &ExcelSheetData) -> Option<String> {
    // 1. Direct check on row 6 (0-indexed 5): row #6 col #2 (image_div)
    if sheet.grid.len() >= 6 {
        let row6 = &sheet.grid[5];
        // Check if row 6 has explicit keys like "image_div" or semicolon/colon syntax
        if let Some(img) = extract_field_for_keys(row6, IMAGE_DIV_KEYS) {
            return Some(img);
        }
        // Direct col #2 (index 1) check if at least 2 columns
        if row6.len() >= 2 {
            let val = row6[1].trim().trim_matches('"').trim();
            if !val.is_empty() && !val.to_lowercase().ends_with(".rtf") {
                return Some(val.to_string());
            }
        }
        // If 3 columns (e.g. ["6", "image_div", "infografik.png"])
        if row6.len() >= 3 {
            let val = row6[2].trim().trim_matches('"').trim();
            if !val.is_empty() && !val.to_lowercase().ends_with(".rtf") {
                return Some(val.to_string());
            }
        }
        // Single cell on row 6
        let non_empty: Vec<&str> = row6.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        if non_empty.len() == 1 {
            let val = non_empty[0].trim_matches('"').trim();
            let lower = val.to_lowercase();
            if !lower.ends_with(".rtf") && !key_matches(val, IMAGE_DIV_KEYS) {
                return Some(val.to_string());
            }
        }
    }

    // 2. Scan any other row for explicit "image_div" / "image_divider" keys
    for row in &sheet.grid {
        if let Some(img) = extract_field_for_keys(
            row,
            &["image_div", "imagediv", "image_divider", "imagedivider", "divider_image", "div_image", "gambar_div", "gambar_pembatas", "foto_div"],
        ) {
            return Some(img);
        }
    }

    // 3. Scan rows for generic image keys (skip narrative file rows 0..4)
    for (idx, row) in sheet.grid.iter().enumerate() {
        if idx >= 4
            && let Some(img) = extract_field_for_keys(row, &["image", "photo", "hero", "gambar", "infografik"])
        {
            return Some(img);
        }
    }

    // 4. Fallback: check for image file extensions (.png, .jpg, etc.) in row 5 onwards
    if sheet.grid.len() >= 5 {
        for row in &sheet.grid[4..] {
            for cell in row {
                let c = cell.trim().trim_matches('"').trim();
                let lower = c.to_lowercase();
                if (lower.ends_with(".png")
                    || lower.ends_with(".jpg")
                    || lower.ends_with(".jpeg")
                    || lower.ends_with(".webp")
                    || lower.ends_with(".svg"))
                    && !lower.ends_with(".rtf")
                {
                    return Some(c.to_string());
                }
            }
        }
    }

    None
}

/// A parsed note or source item from a table sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableNoteItem {
    pub label: String,
    pub colon: String,
    pub content: String,
    pub is_italic: bool,
}

pub fn matches_table_note_keyword_with_profile(col1: &str, profile: Option<&super::super::profiles::PubgenProfile>) -> bool {
    if matches_table_note_keyword(col1) {
        return true;
    }
    if let Some(prof) = profile {
        let trimmed = col1.trim();
        return prof.nomenclature.matches_source(trimmed) || prof.nomenclature.matches_note(trimmed);
    }
    false
}

pub fn parse_table_note_row(row: &[impl AsRef<str>]) -> Option<TableNoteItem> {
    let col1 = row.first()?.as_ref().trim();
    if col1.is_empty() {
        return None;
    }

    if let Some((lbl_part, after_colon)) = col1.split_once(':') {
        let label = lbl_part.trim().to_string();
        if !matches_table_note_keyword(&label) {
            return None;
        }
        let mut parts = Vec::new();
        if !after_colon.trim().is_empty() {
            parts.push(after_colon.trim());
        }
        parts.extend(row.iter().skip(1).map(|s| s.as_ref().trim()).filter(|s| !s.is_empty()));
        let content = parts.join(" ");
        let is_italic = {
            let l = label.to_lowercase();
            l.starts_with("note") || l.starts_with("source")
        };
        return Some(TableNoteItem { label, colon: ":".to_string(), content, is_italic });
    }

    if !matches_table_note_keyword(col1) {
        return None;
    }

    let col2 = row.get(1).map(|s| s.as_ref().trim()).unwrap_or("");
    if col2.contains(':') {
        let label = col1.trim_end_matches(':').trim().to_string();
        let (_, after_colon) = col2.split_once(':').unwrap_or(("", ""));
        let mut parts = Vec::new();
        if !after_colon.trim().is_empty() {
            parts.push(after_colon.trim());
        }
        parts.extend(row.iter().skip(2).map(|s| s.as_ref().trim()).filter(|s| !s.is_empty()));
        let content = parts.join(" ");
        let is_italic = {
            let l = label.to_lowercase();
            l.starts_with("note") || l.starts_with("source")
        };
        return Some(TableNoteItem { label, colon: ":".to_string(), content, is_italic });
    }

    None
}

/// Checks whether a row is a continuation of a preceding table note/source (e.g. "2. Kementerian Agama...").
pub fn is_table_note_continuation_row(row: &[impl AsRef<str>]) -> bool {
    let non_empty: Vec<&str> = row.iter().map(|s| s.as_ref().trim()).filter(|s| !s.is_empty()).collect();
    if non_empty.is_empty() {
        return false;
    }
    let first = non_empty[0];
    let starts_with_marker =
        (first.len() >= 2 && first.chars().next().is_some_and(|c| c.is_ascii_digit()) && first.chars().nth(1).is_some_and(|c| c == '.' || c == ')'))
            || (first.starts_with('(') && first.len() >= 3 && first.chars().nth(1).is_some_and(|c| c.is_ascii_digit()))
            || first.starts_with('-')
            || first.starts_with('*');
    let rest_empty = row.len() > 1 && row.iter().skip(1).all(|s| s.as_ref().trim().is_empty());
    starts_with_marker || rest_empty
}

/// Lenient field extraction for title/file rows with fallback.
pub fn extract_field_lenient(row: &[String], expected_key: &str) -> String {
    for cell in row {
        let t = cell.trim();
        for sep in [';', ':', '='] {
            if let Some((k, v)) = t.split_once(sep)
                && k.trim().eq_ignore_ascii_case(expected_key)
            {
                return v.trim().trim_matches('"').trim().to_string();
            }
        }
    }
    let non_empty: Vec<&str> = row.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if non_empty.len() >= 2 && non_empty[0].eq_ignore_ascii_case(expected_key) {
        return non_empty[1].trim_matches('"').trim().to_string();
    }
    for &c in &non_empty {
        if !c.eq_ignore_ascii_case(expected_key) {
            return c.trim_matches('"').trim().to_string();
        }
    }
    String::new()
}

/// Parse an RXX RTF review sheet with 2 or more rows:
/// Parse an RXX RTF review sheet with support for bilingual English RTF (`file_en`):
/// Row 1: title;"BAB 01 Pemerintahan"
/// Row 2: file;[path to file RTF]
/// Optional: file_en;[path to English RTF]
/// Optional: divider;[template path or ID] (or diivider, template, etc.)
pub fn parse_rtf_review_sheet_bilingual(
    sheet: &ExcelSheetData,
) -> Option<(String, String, String, String, Option<String>, Option<String>, Option<String>)> {
    let mut title_val = String::new();
    let mut title_en = None;
    let mut file_val = String::new();
    let mut file_en = None;

    for row in &sheet.grid {
        if title_val.is_empty()
            && let Some(t) = extract_field_for_keys(row, &["title_id", "titleid", "title", "judul"])
        {
            title_val = t;
        }
        if title_en.is_none()
            && let Some(ten) = extract_field_for_keys(row, &["title_en", "titleen", "judulen", "judul_en", "title2", "title_2"])
        {
            title_en = Some(ten);
        }
        if file_val.is_empty()
            && let Some(f) =
                extract_field_for_keys(row, &["file_id", "fileid", "file", "rtf", "path", "dokumen", "doc", "naskah", "source", "berkas", "file_rtf"])
        {
            file_val = f;
        }
        if file_en.is_none()
            && let Some(fen) = extract_field_for_keys(
                row,
                &["file_en", "fileen", "rtf_en", "rtfen", "path_en", "pathen", "dokumen_en", "doc_en", "naskah_en", "source_en"],
            )
        {
            file_en = Some(fen);
        }
    }

    // Grid-wide scan for .rtf files: handles rows without explicit "file;" key
    if file_val.is_empty() || !file_val.to_lowercase().ends_with(".rtf") {
        for row in &sheet.grid {
            for cell in row {
                let c = cell.trim().trim_matches('"').trim();
                let lower = c.to_lowercase();
                if lower.ends_with(".rtf") {
                    if lower.contains("_en.") || lower.contains("en.rtf") || lower.contains("english") {
                        if file_en.is_none() {
                            file_en = Some(c.to_string());
                        }
                    } else if file_val.is_empty() || !file_val.to_lowercase().ends_with(".rtf") {
                        file_val = c.to_string();
                    } else if file_en.is_none() && c != file_val {
                        file_en = Some(c.to_string());
                    }
                }
            }
        }
    }

    if title_val.is_empty()
        && let Some(row1) = sheet.grid.first()
    {
        title_val = extract_field_lenient(row1, "title");
    }

    if title_val.eq_ignore_ascii_case("file")
        || title_val.eq_ignore_ascii_case("template")
        || title_val.eq_ignore_ascii_case("divider")
        || title_val.to_lowercase().ends_with(".rtf")
    {
        title_val = String::new();
    }
    title_val = title_val.replace("\r\n", " ").replace(['\n', '\r'], " ").split_whitespace().collect::<Vec<_>>().join(" ");

    if file_val.is_empty()
        && let Some(row2) = sheet.grid.get(1)
    {
        file_val = extract_field_lenient(row2, "file");
    }

    // Final scan for second RTF file if file_en is still missing
    if file_en.is_none() && !file_val.is_empty() {
        for row in &sheet.grid {
            for cell in row {
                let c = cell.trim().trim_matches('"').trim();
                if c.to_lowercase().ends_with(".rtf") && c != file_val {
                    file_en = Some(c.to_string());
                    break;
                }
            }
            if file_en.is_some() {
                break;
            }
        }
    }

    if title_en.is_none()
        && let Some(row2) = sheet.grid.get(1)
    {
        let non_empty: Vec<&str> = row2.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        if non_empty.len() == 1 {
            let val = non_empty[0];
            let lower = val.to_lowercase();
            if !lower.ends_with(".rtf") && !key_matches(val, &["file", "image", "photo", "template", "divider", "diivider", "table", "data"]) {
                title_en = Some(val.trim_matches('"').trim().to_string());
            }
        }
    }

    // Split combined bilingual title like "Kata Pengantar / Preface"
    if let Some((id_part, en_part)) = locale::split_pair(&title_val) {
        if title_en.is_none() {
            title_en = Some(en_part.to_string());
        }
        title_val = id_part.to_string();
    }

    let num_val = extract_first_two_digit_number(&title_val).unwrap_or_else(|| {
        let digits: String = sheet.name.chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.len() == 1 {
            format!("0{digits}")
        } else if !digits.is_empty() {
            digits
        } else {
            "01".to_string()
        }
    });

    let mut template_val = extract_template_from_sheet(sheet);
    if template_val.is_none() && sheet.grid.len() >= 5 {
        // Row 5 (index 4) col 2 check: row divider (row #5 col 2)
        let row5 = &sheet.grid[4];
        let non_empty: Vec<&str> = row5.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        if non_empty.len() >= 2 && (key_matches(non_empty[0], TEMPLATE_KEYS) || !non_empty[1].to_lowercase().ends_with(".rtf")) {
            template_val = Some(non_empty[1].trim_matches('"').trim().to_string());
        } else if non_empty.len() == 1 && !non_empty[0].to_lowercase().ends_with(".rtf") && !key_matches(non_empty[0], TEMPLATE_KEYS) {
            template_val = Some(non_empty[0].trim_matches('"').trim().to_string());
        }
    }

    Some(("Ulasan".to_string(), num_val, title_val, file_val, template_val, title_en, file_en))
}

/// Backward-compatible wrapper for `parse_rtf_review_sheet_bilingual` returning 5-tuple.
pub fn parse_rtf_review_sheet_with_template(sheet: &ExcelSheetData) -> Option<(String, String, String, String, Option<String>)> {
    let (t, n, title, file, tpl, _, _) = parse_rtf_review_sheet_bilingual(sheet)?;
    Some((t, n, title, file, tpl))
}

/// The `image1` / `image2` picture paths of a front-matter (`BXX`) sheet, read leniently from any
/// row that names them (`image1;path`, `image1 | path`, …). Empty when the sheet has neither.
pub fn parse_sheet_images(sheet: &ExcelSheetData) -> (Option<String>, Option<String>) {
    let find = |keys: &[&str]| -> Option<String> {
        for row in &sheet.grid {
            for (i, cell) in row.iter().enumerate() {
                let t = cell.trim();
                for sep in [';', ':', '='] {
                    if let Some((k, v)) = t.split_once(sep)
                        && keys.iter().any(|key| k.trim().eq_ignore_ascii_case(key))
                        && !v.trim().is_empty()
                    {
                        return Some(v.trim().trim_matches('"').trim().to_string());
                    }
                }
                if keys.iter().any(|key| t.eq_ignore_ascii_case(key))
                    && let Some(v) = row.get(i + 1).map(|s| s.trim().trim_matches('"').trim()).filter(|s| !s.is_empty())
                {
                    return Some(v.to_string());
                }
            }
        }
        None
    };
    (
        find(&["image1", "image_1", "pict1", "pict_1", "picture1", "photo", "foto", "image"]),
        find(&["image2", "image_2", "pict2", "pict_2", "picture2", "signature", "ttd", "paraf"]),
    )
}

/// Backward-compatible wrapper for `parse_rtf_review_sheet_with_template` returning 4-tuple.
pub fn parse_rtf_review_sheet(sheet: &ExcelSheetData) -> Option<(String, String, String, String)> {
    let (t, n, title, file, _) = parse_rtf_review_sheet_with_template(sheet)?;
    Some((t, n, title, file))
}

/// Check if a sheet is a chart / graphic sheet (named CXX_XX or CXX where XX is digits, e.g. C02_01).
pub fn is_chart_sheet_with_profile(sheet_name: &str, profile: &super::super::profiles::PubgenProfile) -> bool {
    is_chart_sheet(sheet_name) || profile.sheet_routing.matches_chart(sheet_name)
}

pub fn is_chart_sheet(sheet_name: &str) -> bool {
    let s = sheet_name.trim();
    if s.len() >= 2 && (s.starts_with('C') || s.starts_with('c')) {
        let rest = &s[1..];
        rest.chars().all(|c| c.is_ascii_digit() || c == '_') && rest.chars().any(|c| c.is_ascii_digit())
    } else {
        false
    }
}

/// Check if a sheet is a map chart / geospatial figure sheet (named MXX_XX, MXX, MAP_XX, PETA_XX, etc.).
pub fn is_map_sheet(sheet_name: &str) -> bool {
    let s = sheet_name.trim();
    if s.is_empty() {
        return false;
    }
    let lower = s.to_lowercase();
    if let Some(rest) = lower.strip_prefix('m') {
        if rest.chars().all(|c| c.is_ascii_digit() || c == '_') && rest.chars().any(|c| c.is_ascii_digit()) {
            return true;
        }
        if let Some(r) = rest.strip_prefix("ap_").or_else(|| rest.strip_prefix("ap"))
            && r.chars().all(|c| c.is_ascii_digit() || c == '_')
            && r.chars().any(|c| c.is_ascii_digit())
        {
            return true;
        }
    }
    if let Some(rest) = lower.strip_prefix("peta_").or_else(|| lower.strip_prefix("peta"))
        && rest.chars().all(|c| c.is_ascii_digit() || c == '_')
        && rest.chars().any(|c| c.is_ascii_digit())
    {
        return true;
    }
    false
}

/// Parsed parameters of a map chart sheet (MXX_XX).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapSheetInfo {
    pub map_name_or_path: String,
    pub data_csv_path: String,
    pub theme: Option<String>,
    pub template: Option<String>,
    pub title: Option<String>,
    pub title_en: Option<String>,
}

/// Parse an MXX_XX map chart sheet.
/// Expects at least:
/// - `map`: stock map name (e.g. `CILAMAYA WETAN`) or path to GeoJSON
/// - `data`: path to data CSV (e.g. `maps\contoh.csv`)
///
/// And optional `theme`, `template`, `title`, `title_en`.
pub fn parse_map_sheet(sheet: &ExcelSheetData) -> Option<MapSheetInfo> {
    let mut map_val = None;
    let mut data_val = None;
    let mut theme_val = None;
    let mut template_val = None;
    let mut title_val = None;
    let mut title_en_val = None;

    for row in &sheet.grid {
        if row.is_empty() {
            continue;
        }
        let k = row[0].trim().to_lowercase();
        let v = row.get(1).map(|s| s.trim()).unwrap_or("");
        if v.is_empty() {
            continue;
        }
        match k.as_str() {
            "map" | "peta" | "geojson" | "geojson_path" | "map_file" | "file_peta" => {
                map_val = Some(v.to_string());
            }
            "data" | "csv" | "file" | "file_path" | "data_file" => {
                data_val = Some(v.to_string());
            }
            "theme" | "color" | "palette" | "warna" => {
                theme_val = Some(v.to_string());
            }
            "template" | "tpl" => {
                template_val = Some(v.to_string());
            }
            "title" | "judul" => {
                title_val = Some(v.to_string());
            }
            "title_en" | "titleen" | "judul_en" | "judulen" => {
                title_en_val = Some(v.to_string());
            }
            _ => {}
        }
    }

    let map_name_or_path = map_val?;
    let data_csv_path = data_val.unwrap_or_default();

    Some(MapSheetInfo { map_name_or_path, data_csv_path, theme: theme_val, template: template_val, title: title_val, title_en: title_en_val })
}

/// Check if a sheet is a publication-note sheet (named `A02`, `A01..A99`, `A_01..A_99`, `KETERANGAN`, etc.)
/// or a narrative RTF sheet starting with `G` (e.g. `G00`, `G01`, `G02`, etc.).
pub fn is_note_sheet(sheet_name: &str) -> bool {
    let s = sheet_name.trim();
    if s.is_empty() {
        return false;
    }
    let lower = s.to_lowercase();
    if lower == "keterangan"
        || lower == "keterangan publikasi"
        || lower == "keterangan_publikasi"
        || lower == "catatan"
        || lower == "catatan publikasi"
        || lower == "pubnote"
        || lower == "publication_note"
    {
        return true;
    }
    if let Some(rest) = lower.strip_prefix('a') {
        let rest_clean = rest.trim_start_matches('_').trim();
        if !rest_clean.is_empty() && rest_clean.chars().all(|c| c.is_ascii_digit()) {
            return true;
        }
    }
    if lower.starts_with('g') {
        return true;
    }
    false
}

/// Check if a sheet is a narrative RTF sheet starting with `G` (e.g. `G00`, `G01`, `G02`, etc.).
pub fn is_g_sheet(sheet_name: &str) -> bool {
    let s = sheet_name.trim();
    if s.is_empty() {
        return false;
    }
    s.starts_with('G') || s.starts_with('g')
}

/// Check if a sheet is a narrative RTF chapter sheet named `BXX` (e.g. `B01`, `B02`): front
/// matter laid out like an `RXX` review chapter. Digits only after the `B`, so `BAB…` never matches.
pub fn is_b_sheet(sheet_name: &str) -> bool {
    let s = sheet_name.trim();
    s.len() >= 2 && (s.starts_with('B') || s.starts_with('b')) && s[1..].chars().all(|c| c.is_ascii_digit())
}

/// Parse a publication note sheet (e.g. `A02`, `A01`, `Keterangan Publikasi`) or G sheet (e.g. `G00`, `G01`, `G02`):
/// Can contain title, file/rtf, template in key-value format (or cells) in any order,
/// or a single row with `.rtf` file path.
///
/// When the sheet only has 1 row (`file`), `title` is left empty so that Page from CSV does not add a Page Header.
///
/// Catalog entry: type `Note`, number from the sheet name (A02 -> 02, G00 -> 00), title, RTF path, template.
pub fn parse_note_sheet_with_template(sheet: &ExcelSheetData) -> Option<(String, String, String, String, Option<String>)> {
    let mut title_val = String::new();
    let mut file_val = String::new();

    for row in &sheet.grid {
        if title_val.is_empty()
            && let Some(t) = extract_field_for_keys(row, &["title", "judul", "keterangan"])
        {
            title_val = t;
        }
        if file_val.is_empty()
            && let Some(f) = extract_field_for_keys(row, &["file", "rtf", "path", "document", "dokumen"])
        {
            file_val = f;
        }
    }

    if file_val.is_empty() {
        for row in &sheet.grid {
            for cell in row {
                let c = cell.trim().trim_matches('"');
                let lower = c.to_lowercase();
                if lower.ends_with(".rtf") || lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
                    file_val = c.to_string();
                    break;
                }
            }
            if !file_val.is_empty() {
                break;
            }
        }
    }

    // A note/narrative RTF sheet must have an associated RTF or document file path.
    if file_val.is_empty() {
        return None;
    }

    let non_empty_rows: Vec<&Vec<String>> = sheet.grid.iter().filter(|row| row.iter().any(|c| !c.trim().is_empty())).collect();

    // If the sheet has more than 1 non-empty row and title_val wasn't explicitly found by key,
    // look for a non-file row to serve as title.
    if title_val.is_empty() && non_empty_rows.len() > 1 {
        for row in &non_empty_rows {
            let non_empty: Vec<&str> = row.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
            if non_empty.is_empty() {
                continue;
            }
            let first = non_empty[0];
            if !first.eq_ignore_ascii_case("file")
                && !first.eq_ignore_ascii_case("template")
                && !first.eq_ignore_ascii_case("divider")
                && !first.to_lowercase().ends_with(".rtf")
            {
                if non_empty.len() >= 2 && first.eq_ignore_ascii_case("title") {
                    title_val = non_empty[1].trim_matches('"').trim().to_string();
                } else if non_empty.len() == 1 {
                    title_val = first.trim_matches('"').trim().to_string();
                } else {
                    title_val = non_empty.join(" ");
                }
                break;
            }
        }
    }

    // When the sheet only has 1 row: `file`, `title_val` remains empty so that Page from CSV
    // does not add a Page Header and simply places the RTF to the page.

    let digits: String = sheet.name.chars().filter(|c| c.is_ascii_digit()).collect();
    let num_val = match digits.len() {
        0 => {
            if sheet.name.trim().to_lowercase().starts_with('g') {
                "00".to_string()
            } else {
                "02".to_string()
            }
        }
        1 => format!("0{digits}"),
        _ => digits,
    };

    let template_val = extract_template_from_sheet(sheet);

    let entry_type =
        if file_val.to_lowercase().ends_with(".png") || file_val.to_lowercase().ends_with(".jpg") || file_val.to_lowercase().ends_with(".jpeg") {
            "Image".to_string()
        } else {
            "Note".to_string()
        };

    Some((entry_type, num_val, title_val, file_val, template_val))
}

/// Backward-compatible wrapper for `parse_note_sheet_with_template` returning 4-tuple.
pub fn parse_note_sheet(sheet: &ExcelSheetData) -> Option<(String, String, String, String)> {
    let (t, n, title, file, _) = parse_note_sheet_with_template(sheet)?;
    Some((t, n, title, file))
}

/// Extract the first dotted number from a string, e.g. "Grafik 02.01 Panjang..." -> "02.01".
pub fn extract_dotted_number(text: &str) -> Option<String> {
    for word in text.split_whitespace() {
        let clean = word.trim_matches(|c: char| c == ':' || c == ';' || c == ',');
        if clean.contains('.') && clean.chars().any(|c| c.is_ascii_digit()) {
            let num = clean.trim_matches('.');
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit() || c == '.') {
                return Some(num.to_string());
            }
        }
    }
    None
}

/// Parse a CXX_XX chart/figure sheet with 2 or more rows:
/// Row 1: title;"Grafik 02.01 Panjang Jalan..." (or col 0: title, col 1: text)
/// Row 2: file;[path of image file] (or col 0: file, col 1: path)
/// Row 3 (optional): template;[template path or ID]
pub fn parse_chart_sheet_with_template(sheet: &ExcelSheetData) -> Option<(String, String, String, String, Option<String>)> {
    let (title_val, file_val) = if let Some(spec) = super::super::charts::spec::parse_chart_spec(sheet) {
        let t =
            if !spec.title_id.is_empty() { spec.title_id } else { sheet.grid.first().map(|r| extract_field_lenient(r, "title")).unwrap_or_default() };
        let t_clean = t.replace("\r\n", " ").replace(['\n', '\r'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
        let f = sheet.grid.iter().find_map(|r| extract_field_for_keys(r, &["file", "file_path", "image", "gambar"])).unwrap_or_default();
        (t_clean, f)
    } else {
        let row1 = sheet.grid.first()?;
        let row2 = sheet.grid.get(1);
        let title = extract_field_lenient(row1, "title");
        let title_clean = title.replace("\r\n", " ").replace(['\n', '\r'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
        let file = sheet
            .grid
            .iter()
            .find_map(|r| extract_field_for_keys(r, &["file", "file_path", "image", "gambar"]))
            .or_else(|| row2.map(|r| extract_field_lenient(r, "file")))
            .unwrap_or_default();
        (title_clean, file)
    };

    if title_val.is_empty() && file_val.is_empty() {
        return None;
    }

    let first_word = title_val.split_whitespace().next().unwrap_or("Grafik");
    let type_val = if ["grafik", "graph", "chart", "bagan", "diagram", "peta", "map", "gambar"].iter().any(|k| first_word.eq_ignore_ascii_case(k)) {
        first_word.to_string()
    } else {
        "Grafik".to_string()
    };

    let num_val = extract_dotted_number(&title_val)
        .or_else(|| {
            let words: Vec<&str> = title_val.split_whitespace().collect();
            if words.len() >= 2 && words[1].chars().all(|c| c.is_ascii_digit()) { Some(words[1].to_string()) } else { None }
        })
        .unwrap_or_else(|| {
            let clean = sheet.name.trim();
            let stripped = clean.strip_prefix('C').or_else(|| clean.strip_prefix('c')).unwrap_or(clean);
            stripped.replace('_', ".")
        });

    let template_val = extract_template_from_sheet(sheet);

    Some((type_val, num_val, title_val, file_val, template_val))
}

/// Backward-compatible wrapper for `parse_chart_sheet_with_template` returning 4-tuple.
pub fn parse_chart_sheet(sheet: &ExcelSheetData) -> Option<(String, String, String, String)> {
    let (t, n, title, file, _) = parse_chart_sheet_with_template(sheet)?;
    Some((t, n, title, file))
}

/// Check if a sheet is a divider sheet: named `DIV`, `DIV1`, `DIV01`, `DIV_01`, `DIVIDER`, or `PEMBATAS` (case-insensitive).
pub fn is_divider_sheet_with_profile(sheet_name: &str, profile: &super::super::profiles::PubgenProfile) -> bool {
    is_divider_sheet(sheet_name) || profile.sheet_routing.matches_divider(sheet_name)
}

pub fn is_divider_sheet(sheet_name: &str) -> bool {
    let s = sheet_name.trim();
    if s.is_empty() {
        return false;
    }
    let lower = s.to_lowercase();
    if lower == "div" || lower == "divider" || lower == "dividers" || lower == "pembatas" {
        return true;
    }
    if lower.starts_with("divider") || lower.starts_with("pembatas") {
        return true;
    }
    if let Some(rest) = lower.strip_prefix("div") {
        let rest_clean = rest.trim_start_matches(['_', '-', ' ', '.']);
        if rest_clean.is_empty() || rest_clean.chars().all(|c| c.is_ascii_digit()) {
            return true;
        }
    }
    false
}

/// Split chapter divider title into `(first_word, digit_number, rest_of_text)`.
/// E.g. "BAB 02 PEMERINTAHAN" -> ("BAB", "02", "PEMERINTAHAN")
///      "BAB 01 Geografi"      -> ("BAB", "01", "Geografi")
pub fn split_divider_title(title: &str) -> (String, String, String) {
    let words: Vec<&str> = title.split_whitespace().collect();
    if words.is_empty() {
        return (String::new(), String::new(), String::new());
    }
    let first_word = words[0].to_string();
    if words.len() == 1 {
        return (first_word, String::new(), String::new());
    }

    // Look for the first word among words[1..] that contains digits
    let mut num_idx = None;
    for (i, &w) in words.iter().enumerate().skip(1) {
        let digits: String = w.chars().filter(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            num_idx = Some((i, digits));
            break;
        }
    }

    if let Some((idx, digits)) = num_idx {
        let num = if digits.len() == 1 { format!("0{digits}") } else { digits };
        let rest_raw = words[idx + 1..].join(" ");
        let rest = rest_raw.trim_start_matches(|c: char| c == ':' || c == '-' || c == ';' || c == '.' || c.is_whitespace()).to_string();
        (first_word, num, rest)
    } else {
        let rest = words[1..].join(" ");
        (first_word, String::new(), rest)
    }
}

/// Resolve a divider template specification (e.g. "002", "002_batik_infographic", "001_simple_chapter") to its template path.
pub fn resolve_divider_template(tpl_spec: &str) -> String {
    let raw = tpl_spec.trim().trim_matches('"').trim();
    if raw.is_empty() {
        return "assets/templates/dividers/002_batik_infographic.designcraft".to_string();
    }

    let raw_lower = raw.to_lowercase();
    if raw_lower.contains("batik")
        || raw_lower.contains("infographic")
        || raw_lower.contains("chapter_devider")
        || raw_lower == "002"
        || raw_lower == "2"
    {
        return "assets/templates/dividers/002_batik_infographic.designcraft".to_string();
    }
    if raw_lower.contains("simple") || raw_lower.contains("ulasan") || raw_lower == "001" || raw_lower == "1" {
        return "assets/templates/dividers/001_simple_chapter.designcraft".to_string();
    }

    let is_numeric = raw.chars().all(|c| c.is_ascii_digit());
    if is_numeric {
        let n: u32 = raw.parse().unwrap_or(2);
        let prefix = format!("{n:03}");
        let mut bases = vec![
            std::path::PathBuf::from("assets/templates/dividers"),
            std::path::PathBuf::from("../../assets/templates/dividers"),
            std::path::PathBuf::from("../assets/templates/dividers"),
        ];
        if let Ok(exe) = std::env::current_exe()
            && let Some(exe_dir) = exe.parent()
        {
            bases.push(exe_dir.join("assets").join("templates").join("dividers"));
        }
        for dir in &bases {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let fname = entry.file_name().to_string_lossy().to_string();
                    if fname.starts_with(&prefix) && fname.ends_with(".designcraft") {
                        return format!("assets/templates/dividers/{fname}");
                    }
                }
            }
        }
        return format!("assets/templates/dividers/{prefix}_batik_infographic.designcraft");
    }

    if raw.contains('/') || raw.contains('\\') || raw.ends_with(".designcraft") {
        return raw.to_string();
    }
    format!("assets/templates/dividers/{raw}.designcraft")
}

/// Parse a `DIV` divider sheet with support for `title_en`:
/// Row 1: title;"BAB 02 PEMERINTAHAN" (or title_id / judul)
/// Optional: title_en;"CHAPTER 02 GOVERNMENT" (or judulen)
/// Row 2: image;"E:\path\to\infografik.png" (or file / photo)
/// Row 3: template;"002" (or divider / template)
pub fn parse_divider_sheet_bilingual(sheet: &ExcelSheetData) -> Option<(String, String, String, String, Option<String>, Option<String>)> {
    let mut title_val = String::new();
    let mut title_en_val = None;
    let mut image_val = String::new();

    for row in &sheet.grid {
        if title_val.is_empty()
            && let Some(t) = extract_field_for_keys(row, &["title_id", "titleid", "title", "judul"])
        {
            title_val = t;
        }
        if title_en_val.is_none()
            && let Some(ten) = extract_field_for_keys(row, &["title_en", "titleen", "judulen", "judul_en"])
        {
            title_en_val = Some(ten);
        }
        if image_val.is_empty()
            && let Some(img) = extract_field_for_keys(row, IMAGE_DIV_KEYS)
        {
            image_val = img;
        }
    }

    if image_val.is_empty() {
        for row in &sheet.grid {
            for cell in row {
                let c = cell.trim().trim_matches('"');
                let lower = c.to_lowercase();
                if lower.ends_with(".png")
                    || lower.ends_with(".jpg")
                    || lower.ends_with(".jpeg")
                    || lower.ends_with(".webp")
                    || lower.ends_with(".svg")
                    || lower.ends_with(".pdf")
                {
                    image_val = c.to_string();
                    break;
                }
            }
            if !image_val.is_empty() {
                break;
            }
        }
    }

    if title_val.is_empty()
        && let Some(first_row) = sheet.grid.first()
    {
        let non_empty: Vec<&str> = first_row.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        if non_empty.len() == 1 {
            title_val = non_empty[0].to_string();
        } else if non_empty.len() >= 2
            && !non_empty[0].eq_ignore_ascii_case("image")
            && !non_empty[0].eq_ignore_ascii_case("template")
            && !non_empty[0].eq_ignore_ascii_case("divider")
        {
            title_val = non_empty[1].to_string();
        }
    }

    let (_, split_num, _) = split_divider_title(&title_val);
    let num_val = if !split_num.is_empty() {
        split_num
    } else {
        extract_first_two_digit_number(&title_val).unwrap_or_else(|| {
            let digits: String = sheet.name.chars().filter(|c| c.is_ascii_digit()).collect();
            if digits.len() == 1 {
                format!("0{digits}")
            } else if !digits.is_empty() {
                digits
            } else {
                "01".to_string()
            }
        })
    };

    let raw_tpl = extract_template_from_sheet(sheet);
    let template_val = Some(resolve_divider_template(raw_tpl.as_deref().unwrap_or("002")));

    Some(("Divider".to_string(), num_val, title_val, image_val, template_val, title_en_val))
}

/// Backward-compatible wrapper for `parse_divider_sheet_bilingual` returning 5-tuple.
pub fn parse_divider_sheet_with_template(sheet: &ExcelSheetData) -> Option<(String, String, String, String, Option<String>)> {
    let (t, n, title, img, tpl, _) = parse_divider_sheet_bilingual(sheet)?;
    Some((t, n, title, img, tpl))
}

/// Backward-compatible wrapper for `parse_divider_sheet_with_template` returning 4-tuple.
pub fn parse_divider_sheet(sheet: &ExcelSheetData) -> Option<(String, String, String, String)> {
    let (t, n, title, file, _) = parse_divider_sheet_with_template(sheet)?;
    Some((t, n, title, file))
}
