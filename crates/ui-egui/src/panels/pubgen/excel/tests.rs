//! Unit and flow tests for Pubgen Excel parsing and conversion.

#[allow(clippy::wildcard_imports)]
use super::super::*;
use super::*;

#[allow(clippy::wildcard_imports)]
// uses outer super::*
#[test]
fn test_clean_excel_numeric_str() {
    assert_eq!(clean_excel_numeric_str("4.0199999999999996"), "4.02");
    assert_eq!(clean_excel_numeric_str("4.0200000000000005"), "4.02");
    assert_eq!(clean_excel_numeric_str("1.65"), "1.65");
    assert_eq!(clean_excel_numeric_str("42"), "42");
    assert_eq!(clean_excel_numeric_str("hello"), "hello");
}

#[test]
fn test_is_table_sheet_landscape_and_xx_xx_xx() {
    assert!(is_table_sheet_name("01_01"));
    assert!(is_table_sheet_name("02_03"));
    assert!(is_table_sheet_name("02_01_01"));
    assert!(is_table_sheet_name("02_01_L"));
    assert!(is_table_sheet_name("02_01_01_L"));
    assert!(is_table_sheet_name("02_01L"));
    assert!(is_table_sheet_name("02_01_01L"));

    assert!(!is_table_sheet_landscape("01_01"));
    assert!(!is_table_sheet_landscape("02_01_01"));
    assert!(is_table_sheet_landscape("02_01_L"));
    assert!(is_table_sheet_landscape("02_01_01_L"));
    assert!(is_table_sheet_landscape("02_01L"));
    assert!(is_table_sheet_landscape("02_01_01L"));
    assert!(is_table_sheet_landscape("02_01_L.csv"));

    assert!(!is_table_sheet_name("COVER"));
    assert!(!is_table_sheet_name("DIV"));
    assert!(!is_table_sheet_name("R01"));
}

#[test]
fn test_extract_table_sheet_metadata_from_user_image1() {
    // Image #1 structure:
    // Row 1: title | Tabel 2 PEMERINTAHAN
    // Row 2: title_en | Table 2 GOVERNMENT
    // Row 3: subtitle | Tabel 02.01 Wilayah Administratif
    // Row 4: subtitle_en | Table 02.01 Administrative Area
    // Row 5: Tabel 02.01.01 Jumlah Rukun Warga (RW) dan Rukun Tetangga (RT)...
    // Row 6: Desa/Kelurahan | Rukun Warga (RW) | Rukun Tetangga (RT)
    let sheet = ExcelSheetData {
        name: "02_01_01".into(),
        grid: vec![
            vec!["title".into(), "Tabel 2 PEMERINTAHAN".into()],
            vec!["title_en".into(), "Table 2 GOVERNMENT".into()],
            vec!["subtitle".into(), "Tabel 02.01 Wilayah Administratif".into()],
            vec!["subtitle_en".into(), "Table 02.01 Administrative Area".into()],
            vec!["Tabel 02.01.01 Jumlah Rukun Warga (RW) dan Rukun Tetangga (RT) Menurut Desa/Kelurahan di Kecamatan Karawang Timur, 2025".into()],
            vec!["Desa/Kelurahan".into(), "Rukun Warga (RW)".into(), "Rukun Tetangga (RT)".into()],
        ],
        merges: vec![],
    };

    let meta = extract_table_sheet_metadata(&sheet);
    assert_eq!(meta.chapter_title.as_deref(), Some("Tabel 2 PEMERINTAHAN"));
    assert_eq!(meta.chapter_title_en.as_deref(), Some("Table 2 GOVERNMENT"));
    assert_eq!(meta.section_title.as_deref(), Some("Tabel 02.01 Wilayah Administratif"));
    assert_eq!(meta.section_title_en.as_deref(), Some("Table 02.01 Administrative Area"));
    assert_eq!(meta.table_title_row_idx, 4);

    let first_row = sheet.grid.get(meta.table_title_row_idx).cloned().unwrap_or_default();
    let (t, n, title, file) = parse_catalog_entry(&first_row, &sheet.name);
    assert_eq!(t, "Tabel");
    assert_eq!(n, "02.01.01");
    assert!(title.starts_with("Jumlah Rukun Warga (RW)"));
    assert_eq!(file, "02_01_01");

    // Sheet without metadata rows
    let simple_sheet = ExcelSheetData {
        name: "01_01".into(),
        grid: vec![vec!["Tabel 01.01 Jarak Antar Kecamatan".into()], vec!["Kecamatan".into(), "Jarak".into()]],
        merges: vec![],
    };
    let simple_meta = extract_table_sheet_metadata(&simple_sheet);
    assert_eq!(simple_meta.chapter_title, None);
    assert_eq!(simple_meta.section_title, None);
    assert_eq!(simple_meta.table_title_row_idx, 0);
}

#[test]
fn test_format_table_number_3_segments_and_landscape() {
    assert_eq!(format_table_number("02.01.01", "02_01_01"), "02.01.01");
    assert_eq!(format_table_number("", "02_01_01"), "02.01.01");
    assert_eq!(format_table_number("", "02_01_01_L"), "02.01.01");
    assert_eq!(format_table_number("02.01", "02_01"), "02.01");
}

#[test]
fn test_parse_cell_ref_and_range() {
    assert_eq!(parse_cell_ref("A1"), Some((0, 0)));
    assert_eq!(parse_cell_ref("B2"), Some((1, 1)));
    assert_eq!(parse_cell_ref("C2"), Some((2, 1)));
    assert_eq!(parse_cell_ref("D2"), Some((3, 1)));
    assert_eq!(parse_cell_ref("AA1"), Some((26, 0)));
    assert_eq!(parse_cell_ref("AB5"), Some((27, 4)));

    assert_eq!(parse_range("B2:C2"), Some(((1, 1), (2, 1))));
    assert_eq!(parse_range("A2:A3"), Some(((0, 1), (0, 2))));
    assert_eq!(parse_range("D2:D3"), Some(((3, 1), (3, 2))));
}

#[test]
fn test_parse_catalog_entry_from_first_row() {
    // User example from prompt:
    let row = vec![
        "Tabel 02.03 Jumlah Pegawai Negeri Sipil Pemerintah Kecamatan Karawang Timur Menurut Tingkat Pendidikan dan Jenis Kelamin, 2025".to_string(),
    ];
    let (t, n, title, file) = parse_catalog_entry(&row, "02_03");
    assert_eq!(t, "Tabel");
    assert_eq!(n, "02.03");
    assert_eq!(title, "Jumlah Pegawai Negeri Sipil Pemerintah Kecamatan Karawang Timur Menurut Tingkat Pendidikan dan Jenis Kelamin, 2025");
    assert_eq!(file, "02_03");

    // Cell split case
    let row_split = vec!["Tabel".into(), "01.01.".into(), "Jarak Antar Kecamatan Di Kabupaten Karawang (km), 2006".into()];
    let (t2, n2, title2, file2) = parse_catalog_entry(&row_split, "01_01");
    assert_eq!(t2, "Tabel");
    assert_eq!(n2, "01.01.");
    assert_eq!(title2, "Jarak Antar Kecamatan Di Kabupaten Karawang (km), 2006");
    assert_eq!(file2, "01_01");
}

#[test]
fn test_cover_sheet_feeds_cover_values_and_is_not_a_page() {
    let cover = ExcelSheetData {
        name: "COVER".into(),
        grid: vec![
            vec!["style".into(), "CHEVRON MEDALLION".into()],
            vec!["title1".into(), "PRODUK DOMESTIK REGIONAL BRUTO".into()],
            vec!["title2".into(), "KABUPATEN KARAWANG".into()],
            vec!["year".into(), "".into(), "2026".into()],
            vec!["volume".into(), "13".into(), "2026".into()],
            vec!["no_catalogue".into(), "1102001.3215113".into()],
            vec!["ISSN".into(), "2828-7436".into()],
            vec!["office_name".into(), "BADAN PUSAT STATISTIK".into()],
            vec!["image_1".into(), "F:\\samples\\images\\city_skyline.jpg".into()],
            vec!["image_lanscape".into(), "F:\\samples\\images\\city_landscape.jpg".into()],
            vec!["office_logo".into(), "F:\\samples\\images\\bps_logo.png".into()],
        ],
        merges: Vec::new(),
    };
    let table = ExcelSheetData {
        name: "02_01".into(),
        grid: vec![vec!["Tabel 02.01 Luas Wilayah".into()], vec!["Kecamatan".into(), "Luas".into()], vec!["Karawang".into(), "100".into()]],
        merges: Vec::new(),
    };

    assert!(is_cover_sheet("cover"));
    assert!(is_cover_sheet(" COVER "));
    assert!(!is_cover_sheet("Covers"));
    assert!(is_ignored_sheet("note"));
    assert!(is_ignored_sheet(" NOTE "));
    // The publication-note page sheet is A02, not `note`.
    assert!(!is_ignored_sheet("A02"));

    let res = convert_excel_to_csv_data(&[cover, table], "BAB");
    let c = res.cover.as_ref().expect("COVER sheet should yield cover values");
    assert_eq!(c.style, "CHEVRON MEDALLION");
    assert_eq!(c.title1, "PRODUK DOMESTIK REGIONAL BRUTO");
    assert_eq!(c.title2, "KABUPATEN KARAWANG");
    assert_eq!(c.year, "2026");
    assert_eq!(c.volume, "13 2026");
    assert_eq!(c.catalogue, "1102001.3215113");
    assert_eq!(c.code, "2828-7436");
    assert_eq!(c.agency, "BADAN PUSAT STATISTIK");
    assert_eq!(c.image_hero, "F:\\samples\\images\\city_skyline.jpg");
    assert_eq!(c.image_landscape, "F:\\samples\\images\\city_landscape.jpg");
    assert_eq!(c.logo, "F:\\samples\\images\\bps_logo.png");

    // COVER must not become a catalog entry or a table CSV.
    assert_eq!(res.catalog_csv_content.lines().count(), 2);
    assert!(res.catalog_csv_content.contains("Tabel,02.01,"));
    assert!(!res.catalog_csv_content.contains("COVER"));
    assert_eq!(res.table_csvs.len(), 1);
    assert_eq!(res.table_csvs[0].0, "02_01.csv");
}

/// `BXX` front-matter sheets become `Ulasan` chapters, laid out like `RXX`, and never a table.
#[test]
fn test_bxx_sheet_is_ulasan_like_rxx() {
    assert!(is_b_sheet("B01"));
    assert!(is_b_sheet("b02"));
    assert!(!is_b_sheet("BAB"));
    assert!(!is_b_sheet("B"));
    assert!(!is_b_sheet("R01"));
    assert!(!is_b_sheet("01_01"));

    let sheet = ExcelSheetData {
        name: "B01".into(),
        grid: vec![
            vec!["title".into(), "Kata Pengantar".into()],
            vec!["file".into(), "plan/pubgen/samples/B01.rtf".into()],
            vec!["image1".into(), "plan/pubgen/samples/B01_pict1.jpg".into()],
            vec!["image2".into(), "plan/pubgen/samples/B01_pict2.png".into()],
        ],
        merges: Vec::new(),
    };
    let res = convert_excel_to_csv_data(std::slice::from_ref(&sheet), "BAB_01_2025");
    assert!(res.catalog_csv_content.contains("Ulasan,01,Kata Pengantar"), "catalog: {}", res.catalog_csv_content);
    assert!(!res.catalog_csv_content.contains("Tabel,title"), "sheets are not tables: {}", res.catalog_csv_content);
    assert!(res.table_csvs.is_empty(), "a BXX sheet emits no table CSV: {:?}", res.table_csvs);
    // The page layout reads the picture paths from the catalog's `image1` / `image2` columns.
    let header = res.catalog_csv_content.lines().next().unwrap_or_default().to_string();
    assert_eq!(header, "type,number,title,file,image1,image2", "catalog: {}", res.catalog_csv_content);
    assert!(
        res.catalog_csv_content
            .contains("Ulasan,01,Kata Pengantar,plan/pubgen/samples/B01.rtf,plan/pubgen/samples/B01_pict1.jpg,plan/pubgen/samples/B01_pict2.png"),
        "catalog: {}",
        res.catalog_csv_content
    );
}

#[test]
fn test_is_rtf_review_sheet_and_parse_rxx() {
    assert!(is_rtf_review_sheet("R01"));
    assert!(is_rtf_review_sheet("R02"));
    assert!(is_rtf_review_sheet("R1"));
    assert!(is_rtf_review_sheet("R99"));
    assert!(is_rtf_review_sheet("r05"));
    assert!(is_rtf_review_sheet("R_01"));
    assert!(is_rtf_review_sheet("R-02"));
    assert!(is_rtf_review_sheet("Review"));
    assert!(is_rtf_review_sheet("Review 01"));
    assert!(is_rtf_review_sheet("Ulasan"));
    assert!(is_rtf_review_sheet("Ulasan 02"));
    assert!(!is_rtf_review_sheet("02_01"));
    assert!(!is_rtf_review_sheet("Report"));
    assert!(!is_rtf_review_sheet("Table1"));

    assert_eq!(extract_first_two_digit_number("BAB 01 Pemerintahan"), Some("01".into()));
    assert_eq!(extract_first_two_digit_number("BAB 2 Keadaan Alam"), Some("02".into()));
    assert_eq!(extract_first_two_digit_number("BAB 12"), Some("12".into()));

    // Test with semicolon syntax: title;BAB 01 Pemerintahan and file;path/to/file.rtf
    let sheet1 = ExcelSheetData {
        name: "R01".into(),
        grid: vec![vec!["title;BAB 01 Pemerintahan".into()], vec!["file;plan/pubgen/samples/ulasan_bab_1.rtf".into()]],
        merges: Vec::new(),
    };
    let (t1, n1, title1, f1) = parse_rtf_review_sheet(&sheet1).unwrap();
    assert_eq!(t1, "Ulasan");
    assert_eq!(n1, "01");
    assert_eq!(title1, "BAB 01 Pemerintahan");
    assert_eq!(f1, "plan/pubgen/samples/ulasan_bab_1.rtf");

    // Test with multi-column syntax: col 0 = "title", col 1 = "BAB 02 Keadaan Alam"
    let sheet2 = ExcelSheetData {
        name: "R02".into(),
        grid: vec![vec!["title".into(), "BAB 02 Keadaan Alam".into()], vec!["file".into(), "ulasan_bab_2.rtf".into()]],
        merges: Vec::new(),
    };
    let (t2, n2, title2, f2) = parse_rtf_review_sheet(&sheet2).unwrap();
    assert_eq!(t2, "Ulasan");
    assert_eq!(n2, "02");
    assert_eq!(title2, "BAB 02 Keadaan Alam");
    assert_eq!(f2, "ulasan_bab_2.rtf");

    // Test with 3 rows without explicit "file;" key (row 1: title, row 2: title_en, row 3: raw rtf filename)
    let sheet3 = ExcelSheetData {
        name: "R_03".into(),
        grid: vec![vec!["BAB 03 Kependudukan".into()], vec!["CHAPTER 03 POPULATION".into()], vec!["ulasan_bab_3.rtf".into()]],
        merges: Vec::new(),
    };
    let (t3, n3, title3, f3, _, ten3, _) = parse_rtf_review_sheet_bilingual(&sheet3).unwrap();
    assert_eq!(t3, "Ulasan");
    assert_eq!(n3, "03");
    assert_eq!(title3, "BAB 03 Kependudukan");
    assert_eq!(f3, "ulasan_bab_3.rtf");
    assert_eq!(ten3, Some("CHAPTER 03 POPULATION".into()));
}

#[test]
fn test_is_chart_sheet_and_parse_cxx() {
    assert!(is_chart_sheet("C02_01"));
    assert!(is_chart_sheet("C01_02"));
    assert!(is_chart_sheet("c02_01"));
    assert!(is_chart_sheet("C02"));
    assert!(!is_chart_sheet("R02"));
    assert!(!is_chart_sheet("02_01"));
    assert!(!is_chart_sheet("Chart"));

    assert_eq!(extract_dotted_number("Grafik 02.01 Panjang Jalan"), Some("02.01".into()));
    assert_eq!(extract_dotted_number("Panjang Jalan 02.01"), Some("02.01".into()));
    assert_eq!(extract_dotted_number("Grafik 1.2"), Some("1.2".into()));
    assert_eq!(extract_dotted_number("No digits here"), None);

    // Test with multi-column syntax matching user's sample C02_01:
    // Row 1: col 0 = "title", col 1 = "Grafik 02.01 Panjang Jalan Kecamatan Karawang Timur 2026"
    // Row 2: col 0 = "file", col 1 = "plan/pubgen/samples/C02_01.png"
    let sheet1 = ExcelSheetData {
        name: "C02_01".into(),
        grid: vec![
            vec!["title".into(), "Grafik 02.01 Panjang Jalan Kecamatan Karawang Timur 2026".into()],
            vec!["file".into(), "plan/pubgen/samples/C02_01.png".into()],
        ],
        merges: Vec::new(),
    };
    let (t1, n1, title1, f1) = parse_chart_sheet(&sheet1).unwrap();
    assert_eq!(t1, "Grafik");
    assert_eq!(n1, "02.01");
    assert_eq!(title1, "Grafik 02.01 Panjang Jalan Kecamatan Karawang Timur 2026");
    assert_eq!(f1, "plan/pubgen/samples/C02_01.png");

    // Test with semicolon syntax:
    let sheet2 = ExcelSheetData {
        name: "C02_02".into(),
        grid: vec![vec!["title;Grafik 02.02 Produksi Padi".into()], vec!["file;C02_02.jpg".into()]],
        merges: Vec::new(),
    };
    let (t2, n2, title2, f2) = parse_chart_sheet(&sheet2).unwrap();
    assert_eq!(t2, "Grafik");
    assert_eq!(n2, "02.02");
    assert_eq!(title2, "Grafik 02.02 Produksi Padi");
    assert_eq!(f2, "C02_02.jpg");
}

#[test]
fn test_is_map_sheet_and_parse_mxx() {
    assert!(is_map_sheet("M03_02"));
    assert!(is_map_sheet("m03_02"));
    assert!(is_map_sheet("M01_01"));
    assert!(is_map_sheet("M01"));
    assert!(is_map_sheet("MAP_01"));
    assert!(is_map_sheet("PETA_01"));
    assert!(!is_map_sheet("C03_02"));
    assert!(!is_map_sheet("03_02"));
    assert!(!is_map_sheet("R01"));

    let sheet = ExcelSheetData {
        name: "M03_02".into(),
        grid: vec![vec!["map".into(), "CILAMAYA WETAN".into()], vec!["data".into(), "maps\\contoh.csv".into()]],
        merges: Vec::new(),
    };

    let info = parse_map_sheet(&sheet).expect("should parse map sheet");
    assert_eq!(info.map_name_or_path, "CILAMAYA WETAN");
    assert_eq!(info.data_csv_path, "maps\\contoh.csv");
}

#[test]
fn test_convert_excel_with_mxx_map_sheet() {
    let dir = tempfile::tempdir().unwrap();
    let maps_dir = dir.path().join("maps");
    std::fs::create_dir_all(&maps_dir).unwrap();
    let csv_path = maps_dir.join("contoh.csv");
    let csv_content = "nmdesa;title;title_en;value\nSUKATANI;Grafik 03.02 Perbandingan Jumlah Penduduk Kecamatan Cilamaya Wetan, 2025;Figure 03.02 Comparison of Population Size in Cilamaya Wetan District, 2025;19561\nMEKARMAYA;Grafik 03.02 Perbandingan Jumlah Penduduk Kecamatan Cilamaya Wetan, 2025;Figure 03.02 Comparison of Population Size in Cilamaya Wetan District, 2025;22014\n";
    std::fs::write(&csv_path, csv_content).unwrap();

    let m_sheet = ExcelSheetData {
        name: "M03_02".into(),
        grid: vec![vec!["map".into(), "CILAMAYA WETAN".into()], vec!["data".into(), "maps/contoh.csv".into()]],
        merges: Vec::new(),
    };

    let res = convert_excel_to_csv_data_with_dir(&[m_sheet], "DUAL_LANG", Some(dir.path()));
    assert_eq!(res.table_csvs.len(), 1);
    assert_eq!(res.table_csvs[0].0, "M03_02.csv");

    let lines: Vec<&str> = res.catalog_csv_content.lines().collect();
    assert!(lines.len() >= 2);
    assert!(lines[1].contains("Grafik"), "Entry type should be Grafik: {}", lines[1]);
    assert!(lines[1].contains("03.02"), "Number should be 03.02: {}", lines[1]);
    assert!(lines[1].contains("Perbandingan Jumlah Penduduk Kecamatan Cilamaya Wetan, 2025"), "Title should be from CSV: {}", lines[1]);
    assert!(
        lines[1].contains("Figure 03.02 Comparison of Population Size in Cilamaya Wetan District, 2025"),
        "Title_en should be from CSV: {}",
        lines[1]
    );
}

#[test]
fn test_is_note_sheet_and_parse_a02() {
    assert!(is_note_sheet("A02"));
    assert!(is_note_sheet("a02"));
    assert!(is_note_sheet(" A02 "));
    assert!(is_note_sheet("A01"));
    assert!(is_note_sheet("A03"));
    assert!(is_note_sheet("A2"));
    assert!(is_note_sheet("A_02"));
    assert!(is_note_sheet("keterangan"));
    assert!(is_note_sheet("Keterangan Publikasi"));
    assert!(is_note_sheet("G00"));
    assert!(is_note_sheet("G01"));
    assert!(is_note_sheet("G02"));
    assert!(is_note_sheet("g05"));
    assert!(is_note_sheet("G"));
    assert!(is_g_sheet("G00"));
    assert!(is_g_sheet("G01"));
    assert!(is_g_sheet("g_02"));
    assert!(!is_g_sheet("A02"));
    assert!(!is_g_sheet("R01"));
    assert!(!is_note_sheet("A"));
    assert!(!is_note_sheet("AB02"));
    assert!(!is_note_sheet("R02"));
    assert!(!is_note_sheet("02_01"));

    // Row 1: title | Keterangan Publikasi, Row 2: file | RTF path
    let sheet = ExcelSheetData {
        name: "A02".into(),
        grid: vec![vec!["title".into(), "Keterangan Publikasi".into()], vec!["file".into(), "plan/pubgen/samples/notes/A02.rtf".into()]],
        merges: Vec::new(),
    };
    let (t, n, title, file) = parse_note_sheet(&sheet).unwrap();
    assert_eq!(t, "Note");
    assert_eq!(n, "02");
    assert_eq!(title, "Keterangan Publikasi");
    assert_eq!(file, "plan/pubgen/samples/notes/A02.rtf");

    // Semicolon syntax inside one cell still parses; number comes from the sheet name.
    let sheet =
        ExcelSheetData { name: "A02".into(), grid: vec![vec!["title;Catatan Penting".into()], vec!["file;A02.rtf".into()]], merges: Vec::new() };
    let (t, n, title, file) = parse_note_sheet(&sheet).unwrap();
    assert_eq!((t.as_str(), n.as_str()), ("Note", "02"));
    assert_eq!((title.as_str(), file.as_str()), ("Catatan Penting", "A02.rtf"));

    // Single row with file path only: title is empty so no Page Header is added
    let sheet_single =
        ExcelSheetData { name: "A02".into(), grid: vec![vec!["file".into(), "E:\\plan\\pubgen\\samples\\A02.rtf".into()]], merges: Vec::new() };
    let (t, n, title, file) = parse_note_sheet(&sheet_single).unwrap();
    assert_eq!(t, "Note");
    assert_eq!(n, "02");
    assert_eq!(title, "");
    assert_eq!(file, "E:\\plan\\pubgen\\samples\\A02.rtf");

    // G-sheet single row with file path: title is empty, number is 00
    let sheet_g00 = ExcelSheetData { name: "G00".into(), grid: vec![vec!["file".into(), "plan/pubgen/samples/G00.rtf".into()]], merges: Vec::new() };
    let (tg, ng, title_g, file_g) = parse_note_sheet(&sheet_g00).unwrap();
    assert_eq!(tg, "Note");
    assert_eq!(ng, "00");
    assert_eq!(title_g, "");
    assert_eq!(file_g, "plan/pubgen/samples/G00.rtf");

    // G-sheet with title and file: title is preserved
    let sheet_g01 = ExcelSheetData {
        name: "G01".into(),
        grid: vec![vec!["title".into(), "Glosarium".into()], vec!["file".into(), "plan/pubgen/samples/G01.rtf".into()]],
        merges: Vec::new(),
    };
    let (tg1, ng1, title_g1, file_g1) = parse_note_sheet(&sheet_g01).unwrap();
    assert_eq!(tg1, "Note");
    assert_eq!(ng1, "01");
    assert_eq!(title_g1, "Glosarium");
    assert_eq!(file_g1, "plan/pubgen/samples/G01.rtf");
}

#[test]
fn test_build_merged_table_headers_with_double_dash() {
    // Reconstruct user's exact spreadsheet from attached image:
    // Row 1: Tingkat Pendidikan | Jenis Kelamin (merged B2:C2) | Jumlah
    // Row 2: (merged A2:A3)     | Laki-Laki    | Perempuan     | (merged D2:D3)
    let grid = vec![
        vec!["Tabel 02.03 Title".into()],                                                      // Row 0 (Title)
        vec!["Tingkat Pendidikan".into(), "Jenis Kelamin".into(), "".into(), "Jumlah".into()], // Row 1
        vec!["".into(), "Laki-Laki".into(), "Perempuan".into(), "".into()],                    // Row 2
        vec!["Sekolah Dasar (SD)".into(), "-".into(), "-".into(), "-".into()],                 // Row 3
    ];
    let merges = vec![
        ((0, 1), (0, 2)), // A2:A3
        ((1, 1), (2, 1)), // B2:C2
        ((3, 1), (3, 2)), // D2:D3
    ];

    let headers = build_merged_table_headers(&grid, &merges, 1, 2, 4);
    assert_eq!(headers.len(), 4);
    assert_eq!(headers[0], "Tingkat Pendidikan");
    assert_eq!(headers[1], "Jenis Kelamin--Laki-Laki");
    assert_eq!(headers[2], "Jenis Kelamin--Perempuan");
    assert_eq!(headers[3], "Jumlah");
}

#[test]
fn test_convert_excel_to_csv_data_full_workflow() {
    let sheet1 = ExcelSheetData {
        name: "02_03".into(),
        grid: vec![
            vec![
                "Tabel 02.03 Jumlah Pegawai Negeri Sipil Pemerintah Kecamatan Karawang Timur Menurut Tingkat Pendidikan dan Jenis Kelamin, 2025"
                    .into(),
            ],
            vec!["Tingkat Pendidikan".into(), "Jenis Kelamin".into(), "".into(), "Jumlah".into()],
            vec!["".into(), "Laki-Laki".into(), "Perempuan".into(), "".into()],
            vec!["Sekolah Dasar (SD)".into(), "-".into(), "-".into(), "-".into()],
            vec!["SMP/Sederajat".into(), "1".into(), "-".into(), "1".into()],
            vec!["Jumlah".into(), "22".into(), "5".into(), "27".into()],
            vec!["Sumber: BPS Kabupaten Karawang / Dinas terkait".into(), "".into(), "".into(), "".into()],
        ],
        merges: vec![((0, 1), (0, 2)), ((1, 1), (2, 1)), ((3, 1), (3, 2))],
    };

    let sheet2 = ExcelSheetData {
        name: "02_04".into(),
        grid: vec![
            vec!["Tabel 02.04 Nama dan Luas Desa Per Kecamatan di Kabupaten Karawang, 2026".into()],
            vec!["Kecamatan".into(), "Desa".into(), "Luas (km2)".into()],
            vec!["Karawang Timur".into(), "Adiarsa Timur".into(), "3.45".into()],
        ],
        merges: Vec::new(),
    };

    let sheet3 = ExcelSheetData {
        name: "A02".into(),
        grid: vec![vec!["title".into(), "Keterangan Publikasi".into()], vec!["file".into(), "notes/A02.rtf".into()]],
        merges: Vec::new(),
    };

    let res = convert_excel_to_csv_data(&[sheet1, sheet2, sheet3], "KBDA_2026");
    assert_eq!(res.catalog_csv_name, "KBDA_2026_catalog.csv");

    // Verify catalog content (1 catalog row per sheet)
    let cat_lines: Vec<&str> = res.catalog_csv_content.lines().collect();
    assert_eq!(cat_lines.len(), 4); // Header + 3 sheets
    assert_eq!(cat_lines[0], "type,number,title,file");
    assert_eq!(
        cat_lines[1],
        "Tabel,02.03,\"Jumlah Pegawai Negeri Sipil Pemerintah Kecamatan Karawang Timur Menurut Tingkat Pendidikan dan Jenis Kelamin, 2025\",02_03"
    );
    assert_eq!(cat_lines[2], "Tabel,02.04,\"Nama dan Luas Desa Per Kecamatan di Kabupaten Karawang, 2026\",02_04");
    assert_eq!(cat_lines[3], "Note,02,Keterangan Publikasi,notes/A02.rtf");

    // Verify 2 table CSVs generated
    assert_eq!(res.table_csvs.len(), 2);
    assert_eq!(res.table_csvs[0].0, "02_03.csv");
    let tbl1_lines: Vec<&str> = res.table_csvs[0].1.lines().collect();
    // Header with -- delimiter
    assert_eq!(tbl1_lines[0], "Tingkat Pendidikan,Jenis Kelamin--Laki-Laki,Jenis Kelamin--Perempuan,Jumlah");
    assert_eq!(tbl1_lines[1], "Sekolah Dasar (SD),-,-,-");
    assert_eq!(tbl1_lines[2], "SMP/Sederajat,1,-,1");
    assert_eq!(tbl1_lines[3], "Jumlah,22,5,27");
    assert_eq!(tbl1_lines[4], "Sumber: BPS Kabupaten Karawang / Dinas terkait,,,");

    assert_eq!(res.table_csvs[1].0, "02_04.csv");
    let tbl2_lines: Vec<&str> = res.table_csvs[1].1.lines().collect();
    assert_eq!(tbl2_lines[0], "Kecamatan,Desa,Luas (km2)");
    assert_eq!(tbl2_lines[1], "Karawang Timur,Adiarsa Timur,3.45");
}

#[test]
fn test_parse_and_convert_synthetic_xlsx_file() {
    use std::io::Write;
    let temp_dir = std::env::temp_dir();
    let xlsx_path = temp_dir.join("test_synth.xlsx");

    // Build a valid synthetic XLSX zip archive in memory and write to temp file
    {
        let file = std::fs::File::create(&xlsx_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

        // xl/_rels/workbook.xml.rels
        zip.start_file("xl/_rels/workbook.xml.rels", options).unwrap();
        zip.write_all(
            br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
</Relationships>"#,
        )
        .unwrap();

        // xl/workbook.xml
        zip.start_file("xl/workbook.xml", options).unwrap();
        zip.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>
    <sheet name="02_03" sheetId="1" r:id="rId1"/>
  </sheets>
</workbook>"#).unwrap();

        // xl/sharedStrings.xml
        zip.start_file("xl/sharedStrings.xml", options).unwrap();
        zip.write_all(
            br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="8" uniqueCount="8">
  <si><t>Tabel 02.03 Jumlah Pegawai Negeri Sipil Pemerintah Kecamatan Karawang Timur Menurut Tingkat Pendidikan dan Jenis Kelamin, 2025</t></si>
  <si><t>Tingkat Pendidikan</t></si>
  <si><t>Jenis Kelamin</t></si>
  <si><t>Jumlah</t></si>
  <si><t>Laki-Laki</t></si>
  <si><t>Perempuan</t></si>
  <si><t>Sekolah Dasar (SD)</t></si>
  <si><t>Sumber: BPS Kabupaten Karawang / Dinas terkait</t></si>
</sst>"#,
        )
        .unwrap();

        // xl/worksheets/sheet1.xml
        zip.start_file("xl/worksheets/sheet1.xml", options).unwrap();
        zip.write_all(
            br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData>
    <row r="1">
      <c r="A1" t="s"><v>0</v></c>
    </row>
    <row r="2">
      <c r="A2" t="s"><v>1</v></c>
      <c r="B2" t="s"><v>2</v></c>
      <c r="D2" t="s"><v>3</v></c>
    </row>
    <row r="3">
      <c r="B3" t="s"><v>4</v></c>
      <c r="C3" t="s"><v>5</v></c>
    </row>
    <row r="4">
      <c r="A4" t="s"><v>6</v></c>
      <c r="B4"><v>-</v></c>
      <c r="C4"><v>-</v></c>
      <c r="D4"><v>-</v></c>
    </row>
    <row r="5">
      <c r="A5" t="s"><v>7</v></c>
    </row>
  </sheetData>
  <mergeCells count="3">
    <mergeCell ref="A2:A3"/>
    <mergeCell ref="B2:C2"/>
    <mergeCell ref="D2:D3"/>
  </mergeCells>
</worksheet>"#,
        )
        .unwrap();

        zip.finish().unwrap();
    }

    // Test execution
    let res = execute_convert_excel(xlsx_path.to_str().unwrap());
    assert!(res.is_ok(), "Conversion should succeed: {res:?}");
    let pkg = res.unwrap();
    assert_eq!(pkg.table_count, 1);
    assert_eq!(pkg.table_paths.len(), 1);
    assert!(std::path::Path::new(&pkg.zip_path).exists(), "ZIP archive should be written to disk");
    assert!(!pkg.zip_bytes.is_empty(), "ZIP bytes should be non-empty");
    assert_eq!(pkg.csv_files.len(), 2, "Catalog + 1 table CSV");

    // Verify catalog file
    let catalog_content = std::fs::read_to_string(&pkg.catalog_path).unwrap();
    assert!(catalog_content.contains("type,number,title,file"));
    assert!(catalog_content.contains("Tabel,02.03,"));
    assert!(catalog_content.contains(",02_03"));

    // Verify table CSV
    let table_path = std::path::Path::new(&pkg.parent_dir).join("02_03.csv");
    assert!(table_path.exists());
    assert_eq!(pkg.table_paths[0], table_path.to_string_lossy().to_string());
    let table_content = std::fs::read_to_string(&table_path).unwrap();
    assert!(table_content.contains("Tingkat Pendidikan,Jenis Kelamin--Laki-Laki,Jenis Kelamin--Perempuan,Jumlah"));
    assert!(table_content.contains("Sekolah Dasar (SD),-,-,-"));
    assert!(table_content.contains("Sumber: BPS Kabupaten Karawang / Dinas terkait,,,"));

    // Verify ZIP contents
    let zip_file = std::fs::File::open(&pkg.zip_path).unwrap();
    let mut zip_reader = zip::ZipArchive::new(zip_file).unwrap();
    assert_eq!(zip_reader.len(), 2);
    assert!(zip_reader.by_name("test_synth_catalog.csv").is_ok());
    assert!(zip_reader.by_name("02_03.csv").is_ok());

    // Cleanup
    let _ = std::fs::remove_file(&xlsx_path);
    let _ = std::fs::remove_file(&pkg.catalog_path);
    let _ = std::fs::remove_file(&table_path);
    let _ = std::fs::remove_file(&pkg.zip_path);
}

#[test]
fn test_parse_real_sample_bab_02_2025_if_present() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.join("plan").join("pubgen").join("samples").join("BAB_02_2025.xlsx"))
        .unwrap_or_default();
    if !path.exists() {
        return;
    }

    let sheets = parse_xlsx_sheets(path.to_str().unwrap());
    assert!(sheets.is_ok(), "Should parse sheets from BAB_02_2025.xlsx: {:?}", sheets);
    let s_list = sheets.unwrap();
    assert_eq!(s_list.len(), 7, "BAB_02_2025.xlsx has 7 sheets: DIV, R02, 02_01, 02_02, 02_03, C02_01, note");

    let converted = convert_excel_to_csv_data(&s_list, "BAB_02_2025");
    assert!(converted.cover.is_none(), "this workbook has no COVER sheet");
    // DIV (Divider), R02 (Ulasan) and C02_01 (Grafik) are not tables, and note is not a page,
    // so only the 3 tabular sheets produce table CSVs
    assert_eq!(converted.table_csvs.len(), 3);
    assert_eq!(converted.table_csvs[0].0, "02_01.csv");
    assert_eq!(converted.table_csvs[1].0, "02_02.csv");
    assert_eq!(converted.table_csvs[2].0, "02_03.csv");
    for (tbl_name, tbl_csv) in &converted.table_csvs {
        assert!(tbl_name.ends_with(".csv"));
        assert!(!tbl_csv.is_empty());
    }

    // Verify catalog content includes the Divider, Ulasan and Grafik rows
    assert!(converted.catalog_csv_content.contains("Divider,02,BAB 02 PEMERINTAHAN,"));
    assert!(converted.catalog_csv_content.contains("Ulasan,02,Bab 02  Pemerintahan,"));
    assert!(converted.catalog_csv_content.contains("Grafik,02.01,Grafik 02.01 Panjang Jalan Kecamatan Karawang Timur 2026,"));
    assert!(converted.catalog_csv_content.contains("Tabel,02.01,"));
}

#[test]
fn test_parse_rtf_with_row3_divider_and_typos() {
    // Standard syntax: divider;dividers/special_infographic_divider
    let sheet1 = ExcelSheetData {
        name: "R01".into(),
        grid: vec![
            vec!["title;BAB 01 Pemerintahan".into()],
            vec!["file;ulasan_bab_1.rtf".into()],
            vec!["divider;dividers/special_infographic_divider".into()],
        ],
        merges: Vec::new(),
    };
    let (t1, n1, title1, f1, tpl1) = parse_rtf_review_sheet_with_template(&sheet1).unwrap();
    assert_eq!(t1, "Ulasan");
    assert_eq!(n1, "01");
    assert_eq!(title1, "BAB 01 Pemerintahan");
    assert_eq!(f1, "ulasan_bab_1.rtf");
    assert_eq!(tpl1, Some("dividers/special_infographic_divider".into()));

    // Typo syntax with two i's (diivider) and multi-column layout
    let sheet2 = ExcelSheetData {
        name: "R02".into(),
        grid: vec![
            vec!["title".into(), "BAB 02 Sosial".into()],
            vec!["file".into(), "E:\\path\\to\\ulasan_2.rtf".into()],
            vec!["diivider".into(), "dividers/001_ulasan_chapter".into()],
        ],
        merges: Vec::new(),
    };
    let (t2, n2, title2, f2, tpl2) = parse_rtf_review_sheet_with_template(&sheet2).unwrap();
    assert_eq!(t2, "Ulasan");
    assert_eq!(n2, "02");
    assert_eq!(title2, "BAB 02 Sosial");
    assert_eq!(f2, "E:\\path\\to\\ulasan_2.rtf");
    assert_eq!(tpl2, Some("dividers/001_ulasan_chapter".into()));

    // Check backward compatibility wrapper parse_rtf_review_sheet
    let (bt, bn, btitle, bf) = parse_rtf_review_sheet(&sheet2).unwrap();
    assert_eq!(bt, "Ulasan");
    assert_eq!(bn, "02");
    assert_eq!(btitle, "BAB 02 Sosial");
    assert_eq!(bf, "E:\\path\\to\\ulasan_2.rtf");
}

#[test]
fn test_convert_excel_to_csv_data_with_row3_template() {
    let sheet_r01 = ExcelSheetData {
        name: "R01".into(),
        grid: vec![
            vec!["title".into(), "BAB 01 Pemerintahan".into()],
            vec!["file".into(), "ulasan_bab_1.rtf".into()],
            vec!["diivider".into(), "dividers/special_infographic_divider".into()],
        ],
        merges: Vec::new(),
    };

    let sheet_tbl = ExcelSheetData {
        name: "01_01".into(),
        grid: vec![
            vec!["Tabel 01.01 Luas Wilayah Menurut Kecamatan, 2026".into()],
            vec!["Kecamatan".into(), "Luas".into()],
            vec!["Karawang".into(), "100".into()],
        ],
        merges: Vec::new(),
    };

    let res = convert_excel_to_csv_data(&[sheet_r01, sheet_tbl], "TEST_CONVERT");
    let lines: Vec<&str> = res.catalog_csv_content.lines().collect();

    // Must output 5-column header because sheet_r01 specified a template,
    // and synthesizes Divider entry before Ulasan so DIV sheet is redundant!
    assert_eq!(lines[0], "type,number,title,file,template");
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[1], "Divider,01,BAB 01 Pemerintahan,,assets/templates/dividers/002_batik_infographic.designcraft");
    assert_eq!(lines[2], "Ulasan,01,BAB 01 Pemerintahan,ulasan_bab_1.rtf,dividers/special_infographic_divider");
    assert_eq!(lines[3], "Tabel,01.01,\"Luas Wilayah Menurut Kecamatan, 2026\",01_01,");
}

#[test]
fn test_is_divider_sheet_and_split_title() {
    assert!(is_divider_sheet("DIV"));
    assert!(is_divider_sheet("div"));
    assert!(is_divider_sheet("DIV1"));
    assert!(is_divider_sheet("DIV01"));
    assert!(is_divider_sheet("DIV 1"));
    assert!(is_divider_sheet("DIV 01"));
    assert!(is_divider_sheet("DIV-1"));
    assert!(is_divider_sheet("DIV-01"));
    assert!(is_divider_sheet("DIV02"));
    assert!(is_divider_sheet("DIV_02"));
    assert!(is_divider_sheet("DIVIDER"));
    assert!(is_divider_sheet("pembatas"));
    assert!(!is_divider_sheet("COVER"));
    assert!(!is_divider_sheet("A02"));
    assert!(!is_divider_sheet("R02"));
    assert!(!is_divider_sheet("02_01"));

    let (first, num, rest) = split_divider_title("BAB 02 PEMERINTAHAN");
    assert_eq!(first, "BAB");
    assert_eq!(num, "02");
    assert_eq!(rest, "PEMERINTAHAN");

    let (first1, num1, rest1) = split_divider_title("BAB 01 Geografi");
    assert_eq!(first1, "BAB");
    assert_eq!(num1, "01");
    assert_eq!(rest1, "Geografi");

    let (first2, num2, rest2) = split_divider_title("BAB 2: PEMERINTAHAN DAERAH");
    assert_eq!(first2, "BAB");
    assert_eq!(num2, "02");
    assert_eq!(rest2, "PEMERINTAHAN DAERAH");
}

#[test]
fn test_convert_excel_to_csv_data_with_div_sheet() {
    // As seen in user image #2:
    // Sheet DIV:
    // title | BAB 02 PEMERINTAHAN
    // image | E:\Github\designcraft\plan\pubgen\samples\infografik_01.png
    // template | 002
    let sheet_div = ExcelSheetData {
        name: "DIV".into(),
        grid: vec![
            vec!["title".into(), "BAB 02 PEMERINTAHAN".into()],
            vec!["image".into(), "E:\\Github\\designcraft\\plan\\pubgen\\samples\\infografik_01.png".into()],
            vec!["template".into(), "002".into()],
        ],
        merges: Vec::new(),
    };

    let sheet_tbl = ExcelSheetData {
        name: "02_01".into(),
        grid: vec![vec!["Tabel 02.01 Jumlah Penduduk".into()], vec!["Kecamatan".into(), "Jumlah".into()], vec!["Karawang".into(), "50000".into()]],
        merges: Vec::new(),
    };

    let res = convert_excel_to_csv_data(&[sheet_div, sheet_tbl], "BAB_02");
    let lines: Vec<&str> = res.catalog_csv_content.lines().collect();

    assert_eq!(lines[0], "type,number,title,file,template");
    assert_eq!(lines.len(), 3);
    assert_eq!(
        lines[1],
        "Divider,02,BAB 02 PEMERINTAHAN,E:\\Github\\designcraft\\plan\\pubgen\\samples\\infografik_01.png,assets/templates/dividers/002_batik_infographic.designcraft"
    );
    assert_eq!(lines[2], "Tabel,02.01,Jumlah Penduduk,02_01,");

    // The DIV sheet must NOT produce a table CSV, only 02_01 does!
    assert_eq!(res.table_csvs.len(), 1);
    assert_eq!(res.table_csvs[0].0, "02_01.csv");
}

#[test]
fn test_bilingual_excel_cover_and_catalog() {
    // Test COVER sheet with title_id, title2, and title_en
    let cover_sheet = ExcelSheetData {
        name: "COVER".into(),
        grid: vec![
            vec!["title_id".into(), "KECAMATAN KARAWANG TIMUR".into()],
            vec!["title2".into(), "DALAM ANGKA 2026".into()],
            vec!["title_en".into(), "KARAWANG TIMUR SUBDISTRICT IN FIGURES 2026".into()],
            vec!["author".into(), "BPS Kabupaten Karawang".into()],
        ],
        merges: Vec::new(),
    };
    let cover = parse_cover_sheet(&cover_sheet);
    assert_eq!(cover.title1, "KECAMATAN KARAWANG TIMUR");
    assert_eq!(cover.title2, "DALAM ANGKA 2026");
    assert_eq!(cover.title_en, "KARAWANG TIMUR SUBDISTRICT IN FIGURES 2026");

    // Test DIV with title_en and R01 with file_en
    let div_sheet = ExcelSheetData {
        name: "DIV".into(),
        grid: vec![
            vec!["title".into(), "BAB 02 PEMERINTAHAN".into()],
            vec!["title_en".into(), "CHAPTER 02 GOVERNMENT".into()],
            vec!["image".into(), "infografik_02.png".into()],
            vec!["template".into(), "002".into()],
        ],
        merges: Vec::new(),
    };
    let r01_sheet = ExcelSheetData {
        name: "R02".into(),
        grid: vec![
            vec!["title".into(), "BAB 02 PEMERINTAHAN".into()],
            vec!["file".into(), "ulasan_02_id.rtf".into()],
            vec!["file_en".into(), "ulasan_02_en.rtf".into()],
        ],
        merges: Vec::new(),
    };
    let tbl_sheet = ExcelSheetData {
        name: "02_01".into(),
        grid: vec![vec!["Tabel 02.01 Luas Wilayah / Area".into()], vec!["Kecamatan".into(), "Luas".into()]],
        merges: Vec::new(),
    };

    let res = convert_excel_to_csv_data(&[cover_sheet, div_sheet, r01_sheet, tbl_sheet], "BILINGUAL_RUN");
    assert!(res.cover.is_some());
    let lines: Vec<&str> = res.catalog_csv_content.lines().collect();
    // Since bilingual fields are present and DIV has a template, header has 7 columns:
    // type,number,title,file,template,title_en,file_en
    assert_eq!(lines[0], "type,number,title,file,template,title_en,file_en");
    assert_eq!(lines.len(), 4);
    assert!(lines[1].contains(
        "Divider,02,BAB 02 PEMERINTAHAN,infografik_02.png,assets/templates/dividers/002_batik_infographic.designcraft,CHAPTER 02 GOVERNMENT,"
    ));
    assert!(lines[2].contains("Ulasan,02,BAB 02 PEMERINTAHAN,ulasan_02_id.rtf,,,ulasan_02_en.rtf"));
    assert_eq!(lines[3], "Tabel,02.01,Luas Wilayah / Area,02_01,,,");
}

#[test]
fn test_convert_excel_div_table_theme() {
    // As seen in user image:
    // Sheet DIV:
    // A1: title | BAB 01 GEOGRAFI
    // A2: title_en | Chapter 01 GEOGRAPHY
    // A3: image | F:\GitHub\designcraft\plan\pubgen\samples\DUAL_LANG\infografik_01.png
    // A4: template | 002
    // A5: table_theme | #9E7EB5 - #C4A4DA
    let cover_sheet = ExcelSheetData {
        name: "COVER".into(),
        grid: vec![vec!["title_id".into(), "KECAMATAN KARAWANG TIMUR".into()], vec!["title2".into(), "DALAM ANGKA 2026".into()]],
        merges: Vec::new(),
    };

    let div_sheet = ExcelSheetData {
        name: "DIV".into(),
        grid: vec![
            vec!["title".into(), "BAB 01 GEOGRAFI".into()],
            vec!["title_en".into(), "Chapter 01 GEOGRAPHY".into()],
            vec!["image".into(), "F:\\GitHub\\designcraft\\plan\\pubgen\\samples\\DUAL_LANG\\infografik_01.png".into()],
            vec!["template".into(), "002".into()],
            vec!["table_theme".into(), "#9E7EB5 - #C4A4DA".into()],
        ],
        merges: Vec::new(),
    };

    let tbl_sheet = ExcelSheetData {
        name: "01_01".into(),
        grid: vec![
            vec!["Tabel 01.01 Luas Wilayah / Total Area".into()],
            vec!["Kecamatan / Subdistrict".into(), "Luas (km2) / Area".into()],
            vec!["(1)".into(), "(2)".into()],
            vec!["Karawang Timur".into(), "32.5".into()],
            vec!["Jumlah / Total".into(), "32.5".into()],
        ],
        merges: Vec::new(),
    };

    let res = convert_excel_to_csv_data(&[cover_sheet, div_sheet, tbl_sheet], "DUAL_LANG_RUN");
    assert!(res.cover.is_some());
    let cover = res.cover.unwrap();
    // Cover inherited table_theme from DIV sheet
    assert_eq!(cover.table_theme, "#9E7EB5 - #C4A4DA");

    // Catalog CSV includes theme column and propagates to table
    let lines: Vec<&str> = res.catalog_csv_content.lines().collect();
    assert_eq!(lines[0], "type,number,title,file,template,title_en,file_en,theme");
    assert!(lines[1].contains("Divider,01,BAB 01 GEOGRAFI"));
    assert!(lines[1].ends_with("#9E7EB5 - #C4A4DA"));
    assert!(lines[2].contains("Tabel,01.01,Luas Wilayah / Total Area,01_01"));
    assert!(lines[2].ends_with("#9E7EB5 - #C4A4DA"));

    // Table CSV contains theme row
    assert_eq!(res.table_csvs.len(), 1);
    let (tbl_name, tbl_content) = &res.table_csvs[0];
    assert_eq!(tbl_name, "01_01.csv");
    assert!(tbl_content.contains("theme,#9E7EB5 - #C4A4DA"));
}

#[test]
fn test_cover_row_title2_sets_title_en() {
    // Standard user scenario: row 2 is title1, row 3 is title2 with English title
    let cover_sheet = ExcelSheetData {
        name: "COVER".into(),
        grid: vec![
            vec!["style".into(), "HONEYCOMB HEXAGON".into()],
            vec!["title1".into(), "KECAMATAN KARAWANG TIMUR DALAM ANGKA".into()],
            vec!["title2".into(), "KARAWANG TIMUR DISTRICT IN FIGURES".into()],
            vec!["year".into(), "2026".into()],
        ],
        merges: Vec::new(),
    };
    let cover = parse_cover_sheet(&cover_sheet);
    assert_eq!(cover.title1, "KECAMATAN KARAWANG TIMUR DALAM ANGKA");
    assert_eq!(cover.title2, "KARAWANG TIMUR DISTRICT IN FIGURES");
    assert_eq!(cover.title_en, "KARAWANG TIMUR DISTRICT IN FIGURES", "title_en must be taken from row title2 col 2");

    // Even with empty key in col 1 on row 3:
    let cover_sheet_no_key = ExcelSheetData {
        name: "COVER".into(),
        grid: vec![
            vec!["style".into(), "HONEYCOMB HEXAGON".into()],
            vec!["title1".into(), "KECAMATAN KARAWANG TIMUR DALAM ANGKA".into()],
            vec!["".into(), "KARAWANG TIMUR DISTRICT IN FIGURES".into()],
        ],
        merges: Vec::new(),
    };
    let cover2 = parse_cover_sheet(&cover_sheet_no_key);
    assert_eq!(cover2.title_en, "KARAWANG TIMUR DISTRICT IN FIGURES");
}

#[test]
fn test_rxx_sheet_relinks_with_div_and_synthesizes_divider_when_redundant() {
    // Scenario A: Workbook with ONLY R02 (DIV is omitted as redundant)
    let r02_sheet = ExcelSheetData {
        name: "R02".into(),
        grid: vec![
            vec!["title".into(), "Bab 02 Pemerintahan".into()],
            vec!["title_en".into(), "Chapter 02 Government".into()],
            vec!["file".into(), "R02.rtf".into()],
            vec!["file_en".into(), "R02_en.rtf".into()],
            vec!["diivider".into(), "001_simple_chapter".into()],
        ],
        merges: Vec::new(),
    };
    let tbl_sheet = ExcelSheetData {
        name: "02_01".into(),
        grid: vec![vec!["Tabel 02.01 Luas Wilayah".into()], vec!["Kec".into(), "Luas".into()]],
        merges: Vec::new(),
    };
    let res_no_div = convert_excel_to_csv_data(&[r02_sheet, tbl_sheet], "NO_DIV_TEST");
    let lines_no_div: Vec<&str> = res_no_div.catalog_csv_content.lines().collect();
    // Header: type,number,title,file,template,title_en,file_en
    assert_eq!(lines_no_div.len(), 4, "Must produce Divider, Ulasan, and Tabel even without DIV sheet");
    assert!(
        lines_no_div[1].contains("Divider,02,Bab 02 Pemerintahan,,assets/templates/dividers/001_simple_chapter.designcraft,Chapter 02 Government,")
    );
    assert!(lines_no_div[2].contains("Ulasan,02,Bab 02 Pemerintahan,R02.rtf,001_simple_chapter,Chapter 02 Government,R02_en.rtf"));
    assert!(lines_no_div[3].contains("Tabel,02.01,Luas Wilayah,02_01,,,"));

    // Scenario B: Workbook with BOTH DIV and R02 (DIV present, info relinked without duplicates)
    let div_sheet = ExcelSheetData {
        name: "DIV".into(),
        grid: vec![vec!["title".into(), "BAB 02 PEMERINTAHAN".into()], vec!["image".into(), "infografik_01.png".into()]],
        merges: Vec::new(),
    };
    let r02_b = ExcelSheetData {
        name: "R02".into(),
        grid: vec![
            vec!["title".into(), "Bab 02 Pemerintahan".into()],
            vec!["title_en".into(), "Chapter 02 Government".into()],
            vec!["file".into(), "R02.rtf".into()],
            vec!["file_en".into(), "R02_en.rtf".into()],
            vec!["diivider".into(), "001_simple_chapter".into()],
        ],
        merges: Vec::new(),
    };
    let res_with_div = convert_excel_to_csv_data(&[div_sheet, r02_b], "WITH_DIV_TEST");
    let lines_with_div: Vec<&str> = res_with_div.catalog_csv_content.lines().collect();
    assert_eq!(lines_with_div.len(), 3, "Exactly 1 Divider and 1 Ulasan, no duplicate divider!");
    assert!(lines_with_div[1].contains(
        "Divider,02,BAB 02 PEMERINTAHAN,infografik_01.png,assets/templates/dividers/001_simple_chapter.designcraft,Chapter 02 Government,"
    ));
    assert!(lines_with_div[2].contains("Ulasan,02,Bab 02 Pemerintahan,R02.rtf,001_simple_chapter,Chapter 02 Government,R02_en.rtf"));
}

#[test]
fn test_cover_sheet_title2_row3_col2() {
    // Test case 1: explicit title2 row
    let sheet1 = ExcelSheetData {
        name: "COVER".into(),
        grid: vec![
            vec!["style".into(), "1".into()],
            vec!["title".into(), "KECAMATAN KARAWANG TIMUR".into()],
            vec!["title2".into(), "KARAWANG TIMUR SUBDISTRICT IN FIGURES 2026".into()],
            vec!["year".into(), "2026".into()],
        ],
        merges: Vec::new(),
    };
    let cover1 = parse_cover_sheet(&sheet1);
    assert_eq!(cover1.title1, "KECAMATAN KARAWANG TIMUR");
    assert_eq!(cover1.title2, "KARAWANG TIMUR SUBDISTRICT IN FIGURES 2026");
    assert_eq!(cover1.title_en, "KARAWANG TIMUR SUBDISTRICT IN FIGURES 2026");

    // Test case 2: unlabeled row #3 (0-indexed 2) col 2
    let sheet2 = ExcelSheetData {
        name: "COVER".into(),
        grid: vec![
            vec!["title".into(), "STATISTIK DAERAH".into()],
            vec!["year".into(), "2026".into()],
            vec!["".into(), "REGIONAL STATISTICS 2026".into()],
        ],
        merges: Vec::new(),
    };
    let cover2 = parse_cover_sheet(&sheet2);
    assert_eq!(cover2.title1, "STATISTIK DAERAH");
    assert_eq!(cover2.title_en, "REGIONAL STATISTICS 2026");
}

#[test]
fn test_rxx_divider_image_row6_col2() {
    // Sheet R02 with row #5 (divider) and row #6 (image_div)
    let r02_sheet = ExcelSheetData {
        name: "R02".into(),
        grid: vec![
            vec!["title".into(), "Bab 02 Pemerintahan".into()],                       // Row 1
            vec!["title_en".into(), "Chapter 02 Government".into()],                  // Row 2
            vec!["file".into(), "R02.rtf".into()],                                    // Row 3
            vec!["file_en".into(), "R02_en.rtf".into()],                              // Row 4
            vec!["divider".into(), "002_batik_infographic".into()],                   // Row 5
            vec!["image_div".into(), "plan/pubgen/samples/infografik_02.png".into()], // Row 6
        ],
        merges: Vec::new(),
    };

    // 1. Direct helper test
    let img = extract_divider_image_from_rxx(&r02_sheet);
    assert_eq!(img, Some("plan/pubgen/samples/infografik_02.png".to_string()));

    // 2. Conversion test when DIV is omitted
    let res = convert_excel_to_csv_data(std::slice::from_ref(&r02_sheet), "RXX_IMAGE_TEST");
    let lines: Vec<&str> = res.catalog_csv_content.lines().collect();
    assert_eq!(lines.len(), 3); // Header, Divider, Ulasan
    assert!(
            lines[1].contains("Divider,02,Bab 02 Pemerintahan,plan/pubgen/samples/infografik_02.png,assets/templates/dividers/002_batik_infographic.designcraft,Chapter 02 Government,"),
            "Divider line must contain image from row 6 col 2: {}",
            lines[1]
        );
    assert!(lines[2].contains("Ulasan,02,Bab 02 Pemerintahan,R02.rtf"));

    // 3. Relinking test: R02 row 6 col 2 image overrides/enriches DIV
    let div_sheet = ExcelSheetData {
        name: "DIV".into(),
        grid: vec![vec!["title".into(), "BAB 02 PEMERINTAHAN".into()], vec!["image".into(), "old_placeholder.png".into()]],
        merges: Vec::new(),
    };
    let res_relink = convert_excel_to_csv_data(&[div_sheet, r02_sheet], "RELINK_IMG_TEST");
    let lines_relink: Vec<&str> = res_relink.catalog_csv_content.lines().collect();
    assert!(
        lines_relink[1].contains("plan/pubgen/samples/infografik_02.png"),
        "Relinked Divider must take image from RXX row 6 col 2: {}",
        lines_relink[1]
    );
}

#[test]
fn test_table_note_and_source_row_parsing() {
    // Catatan
    let r1 = ["Catatan", ":", "Desa pada tabel ini termasuk Unit Permukiman"];
    assert!(is_table_note_or_source_row(&r1));
    let item1 = parse_table_note_row(&r1).unwrap();
    assert_eq!(item1.label, "Catatan");
    assert_eq!(item1.colon, ":");
    assert_eq!(item1.content, "Desa pada tabel ini termasuk Unit Permukiman");
    assert!(!item1.is_italic, "Catatan should not be italic");

    // Note (must be italic)
    let r2 = ["Note", ":", "Villages in this table include Transmigration"];
    assert!(is_table_note_or_source_row(&r2));
    let item2 = parse_table_note_row(&r2).unwrap();
    assert_eq!(item2.label, "Note");
    assert_eq!(item2.content, "Villages in this table include Transmigration");
    assert!(item2.is_italic, "Note must be italic");

    // Sumber
    let r3 = ["Sumber", ":", "Badan Pusat Statistik"];
    let item3 = parse_table_note_row(&r3).unwrap();
    assert_eq!(item3.label, "Sumber");
    assert!(!item3.is_italic, "Sumber should not be italic");

    // Source (must be italic)
    let r4 = ["Source", ":", "BPS-Statistics Indonesia"];
    let item4 = parse_table_note_row(&r4).unwrap();
    assert_eq!(item4.label, "Source");
    assert!(item4.is_italic, "Source must be italic");

    // Keterangan / Ket. / Ket
    let r5 = ["Keterangan", ":", "Data sementara"];
    let item5 = parse_table_note_row(&r5).unwrap();
    assert_eq!(item5.label, "Keterangan");
    assert!(!item5.is_italic);

    let r6 = ["Ket.", ":", ""];
    let item6 = parse_table_note_row(&r6).unwrap();
    assert_eq!(item6.label, "Ket.");
    assert_eq!(item6.content, "");
    assert!(!item6.is_italic);

    // Non-note row
    let r_normal = ["Kecamatan", "Luas", "12.3"];
    assert!(!is_table_note_or_source_row(&r_normal));
    assert!(parse_table_note_row(&r_normal).is_none());
}

#[test]
fn test_worksheet_to_csv_with_table_notes_dual_lang() {
    let sheet = ExcelSheetData {
        name: "01_01".into(),
        grid: vec![
            vec!["Tabel 01.01 Luas Wilayah".into()],
            vec!["Kecamatan".into(), "Luas".into()],
            vec!["Karawang Barat".into(), "32.5".into()],
            vec!["Catatan".into(), ":".into(), "Desa pada tabel ini termasuk UPT".into()],
            vec!["Note".into(), ":".into(), "Villages in this table include UPT".into()],
            vec!["Sumber".into(), ":".into(), "BPS".into()],
            vec!["Source".into(), ":".into(), "Statistics Indonesia".into()],
        ],
        merges: Vec::new(),
    };

    let csv = worksheet_to_csv(&sheet).expect("Should produce CSV");
    let lines: Vec<&str> = csv.lines().collect();
    // Line 0: Header (must have only 2 columns: Kecamatan,Luas, not expanded by note rows!)
    assert_eq!(lines[0], "Kecamatan,Luas");
    assert_eq!(lines[1], "Karawang Barat,32.5");
    // Note rows preserved in full
    assert_eq!(lines[2], "Catatan,:,Desa pada tabel ini termasuk UPT");
    assert_eq!(lines[3], "Note,:,Villages in this table include UPT");
    assert_eq!(lines[4], "Sumber,:,BPS");
    assert_eq!(lines[5], "Source,:,Statistics Indonesia");
}

#[cfg(test)]
pub(crate) mod flow_tests {
    use super::super::super::state::default_cover_title;
    #[allow(clippy::wildcard_imports)]
    use super::*;

    #[test]
    fn test_excel_cover_sheet_fills_title_and_title2() {
        let mut st = PubgenState::default();
        let cover = excel::ExcelCoverData {
            level: "KABUPATEN".to_string(),
            title1: "PRODUK DOMESTIK REGIONAL BRUTO".to_string(),
            title2: "KABUPATEN KARAWANG".to_string(),
            ..Default::default()
        };
        apply_excel_cover(&mut st, &cover, None);
        assert_eq!(st.cover_title, "PRODUK DOMESTIK REGIONAL BRUTO");
        assert_eq!(st.cover_title2, "KABUPATEN KARAWANG");
    }

    #[test]
    fn test_parse_cover_sheet_reads_title_publication() {
        let sheet = ExcelSheetData {
            name: "COV".into(),
            grid: vec![vec!["title".into(), "Judul Sampul".into()], vec!["Title publication".into(), "Laporan Umum 2026".into()]],
            merges: Vec::new(),
        };
        let cover = parse_cover_sheet(&sheet);
        assert_eq!(cover.title1, "Judul Sampul");
        assert_eq!(cover.title_publication, "Laporan Umum 2026");
    }

    /// The general report keeps the DDA-style template cover even for a BRS-shaped worksheet
    /// carrying a release number; only BRS/DDA get the hard-coded cover/table overrides.
    #[test]
    fn test_general_report_cover_stays_dda_style_with_brs_workbook() {
        let mut st = PubgenState::default();
        st.apply_profile(super::super::super::profiles::ProfileManager::get_profile("bps_general_report"), false);
        let cover = excel::ExcelCoverData {
            title1: "LAPORAN UMUM".into(),
            release_no: "61/10/32/Th. XXVIII".into(),
            points_body: vec!["Poin utama".into()],
            ..Default::default()
        };
        apply_excel_cover(&mut st, &cover, None);
        assert_eq!(st.cover_style, 3, "general report uses the DDA-style cover");
        assert!(st.cover_include_inside_back);
        assert!(!st.bilingual_output);
        assert!(!st.card2_table_footer);
    }

    #[test]
    fn test_excel_cover_ai_preset_and_palette_matching() {
        assert_eq!(cover_style_index("AI Retro Waves"), Some(100));
        assert_eq!(cover_style_index("Retro Waves"), Some(100));
        assert_eq!(cover_style_index("ai base: retro waves"), Some(100));
        assert_eq!(cover_style_index("Geometric Business"), Some(101));
        assert_eq!(cover_style_index("AI Geometric Business"), Some(101));
        assert_eq!(cover_style_index("Dark Fantasy"), Some(101)); // legacy alias
        assert_eq!(cover_style_index("AI Dark Fantasy"), Some(101)); // legacy alias
        assert_eq!(cover_style_index("Dynamic Waves Spread"), Some(102));
        assert_eq!(cover_style_index("AI Dynamic Waves Spread"), Some(102));
        assert_eq!(cover_style_index("Vibrant S-Curve Spread"), Some(103));
        assert_eq!(cover_style_index("AI Vibrant S-Curve Spread"), Some(103));
        assert_eq!(cover_style_index("Geometric Medallion"), Some(1)); // Procedural style 1

        let mut st = PubgenState::default();
        let cover = excel::ExcelCoverData {
            style: "AI Geometric Business".to_string(),
            palette: "Teal Lime".to_string(),
            title1: "STATISTIK DAERAH".to_string(),
            ..Default::default()
        };
        apply_excel_cover(&mut st, &cover, None);
        assert_eq!(st.cover_style, 101);
        assert_eq!(st.cover_ai_palette, 5); // Teal Lime is palette index 5
        assert_eq!(st.cover_title, "STATISTIK DAERAH");

        let cover_legacy = excel::ExcelCoverData {
            style: "AI Dark Fantasy".to_string(),
            palette: "Pastel Dream".to_string(),
            title1: "STATISTIK DAERAH".to_string(),
            ..Default::default()
        };
        apply_excel_cover(&mut st, &cover_legacy, None);
        assert_eq!(st.cover_style, 101);
        assert_eq!(st.cover_ai_palette, 1); // Pastel Dream is palette index 1

        let cover_corp = excel::ExcelCoverData {
            style: "Dynamic Waves Spread".to_string(),
            palette: "Corporate Blue".to_string(),
            title1: "BIFOLD SPREAD".to_string(),
            ..Default::default()
        };
        apply_excel_cover(&mut st, &cover_corp, None);
        assert_eq!(st.cover_style, 102);
        assert_eq!(st.cover_ai_palette, 4); // Corporate Blue is palette index 4
        assert_eq!(st.cover_title, "BIFOLD SPREAD");
    }

    #[test]
    fn test_load_card1_csv_restricts_to_first_three_columns() {
        let temp_dir = std::env::temp_dir();
        let csv_path = temp_dir.join("test_extra_cols.csv");
        let csv_content = "type;number;title;file;notes\n\
                           Tabel;01.01.;Jarak Antar Kecamatan;data1.csv;extra info\n\
                           Grafik;02.01.;Distribusi Penduduk;data2.csv;sample note\n";
        std::fs::write(&csv_path, csv_content).unwrap();

        let mut st = PubgenState::default();
        load_card1_csv(&mut st, csv_path.to_str().unwrap());

        // Column indexes must be strictly restricted to first 3 columns
        assert_eq!(st.card1_type_col, 0);
        assert_eq!(st.card1_num_col, 1);
        assert_eq!(st.card1_title_col, 2);

        // Headers and records keep extra columns (e.g. column 3 for 'file')
        assert_eq!(st.card1_headers.len(), 5);
        assert_eq!(st.card1_records.len(), 2);
        assert_eq!(st.card1_records[0].get(0..3).unwrap(), &["Tabel", "01.01.", "Jarak Antar Kecamatan"]);
        assert_eq!(st.card1_records[0].get(3).map(String::as_str), Some("data1.csv"));
        assert_eq!(st.card1_records[1].get(0..3).unwrap(), &["Grafik", "02.01.", "Distribusi Penduduk"]);
        assert_eq!(st.card1_records[1].get(3).map(String::as_str), Some("data2.csv"));

        let _ = std::fs::remove_file(csv_path);
    }

    #[test]
    fn test_execute_excel_to_csvs_populates_card1_and_card2() {
        let sample_xlsx = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("plan").join("pubgen").join("samples").join("BAB_02_2025.xlsx"))
            .unwrap_or_default();
        if !sample_xlsx.exists() {
            return;
        }

        // The converter writes its CSVs beside the workbook, so convert a copy in a scratch folder:
        // the sample folder holds tracked CSVs that a test run must not rewrite.
        let dir = std::env::temp_dir().join(format!("dc-pubgen-excel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let workbook = dir.join("BAB_02_2025.xlsx");
        std::fs::copy(&sample_xlsx, &workbook).unwrap();

        let mut st = PubgenState::default();
        let res = execute_excel_to_csvs(&mut st, workbook.to_str().unwrap());
        assert!(res.is_ok(), "Conversion should succeed: {res:?}");

        // Card 1 must have catalog loaded
        assert!(st.card1_path.ends_with("BAB_02_2025_catalog.csv"));
        assert_eq!(st.card1_records.len(), 6, "6 catalog rows in BAB_02_2025.xlsx: DIV, R02, 3 tables, C02_01");
        assert_eq!(st.card1_records.first().and_then(|r| r.first()), Some(&"Divider".to_string()), "the DIV sheet becomes the first catalog row");
        assert!(st.card1_headers.contains(&"file".to_string()));

        // Card 2 must have first table loaded and sheet table list populated
        assert!(st.card2_path.ends_with("02_01.csv"));
        assert_eq!(st.card2_sheet_tables.len(), 3, "Only the 3 tabular sheets produce table CSVs");
        assert_eq!(st.card2_sheet_idx, 0);
        assert!(!st.card2_matrix.is_empty());

        // ZIP metadata and bytes must be cached
        assert!(!st.generated_zip_bytes.is_empty(), "ZIP archive bytes should be cached in state");
        assert!(st.generated_zip_name.ends_with(".zip"), "ZIP archive name should end with .zip");
        assert_eq!(st.generated_csv_files.len(), 4, "Catalog + 3 tables in generated_csv_files");

        // The workbook has no COVER sheet, so the cover fields keep their defaults.
        assert!(!st.excel_had_cover, "this workbook has no COVER sheet");
        assert_eq!(st.cover_title, default_cover_title());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_execute_excel_and_generate_auto_runs_pages_and_tables() {
        let sample_xlsx = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("plan").join("pubgen").join("samples").join("BAB_02_2025.xlsx"))
            .unwrap_or_default();
        if !sample_xlsx.exists() {
            return;
        }

        let dir = std::env::temp_dir().join(format!("dc-pubgen-excel-autogen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let workbook = dir.join("BAB_02_2025.xlsx");
        std::fs::copy(&sample_xlsx, &workbook).unwrap();
        // The workbook's `file` cells carry paths from the machine that authored it; copy the
        // sidecar assets beside it so the file-name fallback resolves them here too.
        for sidecar in ["C02_01.png", "infografik_01.png", "ulasan_bab_1.rtf", "A02.rtf", "R02.rtf"] {
            let src = sample_xlsx.parent().unwrap().join(sidecar);
            if src.is_file() {
                std::fs::copy(&src, dir.join(sidecar)).unwrap();
            }
        }

        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        let mut st = PubgenState::default();
        assert!(st.excel_auto_generate, "excel_auto_generate should be true by default");

        let res = execute_excel_and_generate(&mut app, &mut st, workbook.to_str().unwrap());
        assert!(res.is_ok(), "execute_excel_and_generate should succeed: {res:?}");
        let msg = res.unwrap();
        assert!(msg.contains("auto-generated pages"), "Status should confirm auto-generated pages: {msg}");
        assert!(msg.contains("3 tables auto-inserted"), "Status should confirm 3 tables auto-inserted: {msg}");
        assert!(msg.contains("1 RTF chapter(s) placed"), "Status should confirm 1 RTF placed (R02 ulasan): {msg}");
        assert!(msg.contains("2 chart image(s) placed"), "Status should confirm 2 images placed (DIV divider + C02_01 chart): {msg}");
        assert!(!msg.contains("cover"), "This workbook has no COVER sheet, so no cover page: {msg}");

        let page_texts = |page: usize| -> Vec<String> {
            let doc = &app.session.active().unwrap().doc;
            doc.spreads[doc.page_loc(page).unwrap().0]
                .items
                .iter()
                .filter(|it| doc.page_of_item(it.id) == Some(page))
                .filter_map(|it| it.text_frame())
                .map(|tf| doc.stories.get(&tf.story).map(|s| s.text.clone()).unwrap_or_default())
                .collect()
        };

        let doc = &app.session.active().unwrap().doc;
        assert_eq!(doc.page_count(), 8, "6 sheet records + 1 RTF autoflow continuation page, no cover");

        // Page 1: the DIV divider (full-bleed, no margins).
        let divider = page_texts(1);
        assert!(divider.iter().any(|t| t.contains("BAB")), "Page 1 should contain Divider prefix: {divider:?}");
        assert!(divider.iter().any(|t| t.contains("PEMERINTAHAN")), "Page 1 should contain Divider title: {divider:?}");
        assert_eq!(doc.spreads[doc.page_loc(1).unwrap().0].pages[doc.page_loc(1).unwrap().1].margins.top, 0.0, "DIV page must have 0 margins");

        // Page 2: the R02 Ulasan chapter, then its autoflow continuation.
        let ulasan = page_texts(2);
        assert!(ulasan.iter().any(|t| t.contains("BAB 02")), "Page 2 should contain the chapter line: {ulasan:?}");
        assert!(ulasan.iter().any(|t| t.contains("Pemerintahan")), "Page 2 should contain the chapter title: {ulasan:?}");
        assert!(ulasan.iter().any(|t| t.contains("ULASAN")), "Page 2 should contain the RTF narrative: {ulasan:?}");

        // Content pages follow the document margins (BPS catalog).
        let pt_per_mm = 72.0 / 25.4;
        let expected_top = 20.20 * pt_per_mm;
        let expected_inside = 19.0 * pt_per_mm;
        let expected_outside = 15.0 * pt_per_mm;

        let (si2, pi2) = doc.page_loc(2).unwrap();
        let ulasan_pg = &doc.spreads[si2].pages[pi2];
        assert!((ulasan_pg.margins.top - expected_top).abs() < 0.1, "Ulasan page top margin must follow doc margin");
        assert!((ulasan_pg.margins.inside - expected_inside).abs() < 0.1, "Ulasan page inside margin must follow doc margin");
        assert!((ulasan_pg.margins.outside - expected_outside).abs() < 0.1, "Ulasan page outside margin must follow doc margin");

        let ulasan_margin = ulasan_pg.margin_rect();
        let ulasan_items: Vec<_> = doc.spreads[si2].items.iter().filter(|it| doc.page_of_item(it.id) == Some(2)).collect();
        assert!(ulasan_items.iter().any(|it| (it.bounds().x0 - ulasan_margin.x0).abs() < 1.0), "Ulasan item should start at left margin");
        for it in &ulasan_items {
            let ib = it.bounds();
            assert!(ib.x0 >= ulasan_margin.x0 - 1.0, "Item left {} must align within margin {}", ib.x0, ulasan_margin.x0);
            assert!(ib.x1 <= ulasan_margin.x1 + 1.0, "Item right {} must not exceed margin {}", ib.x1, ulasan_margin.x1);
        }

        // Verify Table page (Page 4: Tabel 02.01) follows page margins
        let (si6, pi6) = doc.page_loc(4).unwrap();
        let tbl_pg = &doc.spreads[si6].pages[pi6];
        assert!((tbl_pg.margins.top - expected_top).abs() < 0.1);
        let tbl_margin = tbl_pg.margin_rect();
        let tbl_items: Vec<_> = doc.spreads[si6].items.iter().filter(|it| doc.page_of_item(it.id) == Some(4)).collect();
        assert!(tbl_items.iter().any(|it| (it.bounds().x0 - tbl_margin.x0).abs() < 1.0), "Table item should start at left margin");
        for it in &tbl_items {
            let ib = it.bounds();
            assert!(ib.x0 >= tbl_margin.x0 - 1.0, "Item left {} must align within margin {}", ib.x0, tbl_margin.x0);
            assert!(ib.x1 <= tbl_margin.x1 + 1.0, "Item right {} must not exceed margin {}", ib.x1, tbl_margin.x1);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_excel_g02_page_keeps_the_rtf_abbreviation_list_hanging_indent() {
        // The `G02` sheet only links `G02.rtf`, whose entries are Word hanging indents
        // (`\li1710\fi-1710\tx1530`): "SI\t:\tStasiun …". The tab after the colon has no explicit
        // stop past it, so it must reach the hanging indent (85.5 pt), where wrapped lines start,
        // and not the next default half-inch stop — otherwise every wrapped line sits to the left
        // of the definition it belongs to.
        let sample_xlsx = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("plan").join("pubgen").join("samples").join("SINGLE_LANG").join("BAB_01_2025.xlsx"))
            .unwrap_or_default();
        if !sample_xlsx.exists() || !sample_xlsx.parent().is_some_and(|dir| dir.join("G02.rtf").is_file()) {
            return;
        }

        let dir = std::env::temp_dir().join(format!("dc-pubgen-g02-indent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let workbook = dir.join("BAB_01_2025.xlsx");
        std::fs::copy(&sample_xlsx, &workbook).unwrap();
        // The workbook's `file` cells carry the authoring machine's paths; place the sidecars
        // beside the copy so its file-name fallback finds them here.
        if let Some(samples) = sample_xlsx.parent() {
            for sidecar in ["A02.rtf", "B01.rtf", "B01_pict1.jpg", "B01_pict2.png", "G00.rtf", "G01.rtf", "G02.rtf", "R01.rtf"] {
                if samples.join(sidecar).is_file() {
                    let _ = std::fs::copy(samples.join(sidecar), dir.join(sidecar));
                }
            }
        }

        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let mut st = PubgenState::default();
        let converted = execute_excel_to_csvs(&mut st, workbook.to_str().unwrap());
        assert!(converted.is_ok(), "the workbook converts to CSV data: {converted:?}");

        // Keep only the G02 page so the test does not need every other sheet's assets.
        let g02 = st
            .card1_records
            .iter()
            .position(|row| row.get(3).is_some_and(|file| file.to_lowercase().ends_with("g02.rtf")))
            .expect("the G02 sheet becomes a catalog row");
        st.card1_records = vec![st.card1_records[g02].clone()];
        st.card1_range_all = true;
        st.card1_auto_insert_tables = false;
        let res = execute_generate_pages(&mut app, &st);
        assert!(res.is_ok(), "Page from CSV generates the G02 page: {res:?}");

        let active = app.session.active().unwrap();
        let sid = active
            .doc
            .stories
            .iter()
            .find(|(_, story)| story.text.contains("Stasiun Meterologi") && story.text.contains("SMPK"))
            .map(|(id, _)| *id)
            .expect("the G02 RTF is placed as a page");
        let (smpk, description) = {
            let story = &active.doc.stories[&sid];
            (story.text.find("SMPK").expect("SMPK"), story.text.find("Stasiun Meterologi").expect("its definition"))
        };
        let para = active.doc.stories[&sid].para_at(smpk);
        let cs = designcraft_compose::compose_story(&active.doc, sid, &Default::default());
        let lines: Vec<_> = cs.frames.iter().flat_map(|frame| frame.lines.iter().map(move |line| (frame, line))).collect();
        let (frame, first) = lines.iter().find(|(_, line)| line.para == para && line.first_in_para).copied().expect("the SMPK line");
        let col = frame.columns[first.column as usize];
        let starts_at = |line: &designcraft_compose::Line| line.glyphs.iter().find(|g| g.len > 0 && g.visible).map(|g| g.x - col.x0).expect("text");
        let description_x = first.glyphs.iter().find(|g| g.byte == description).map(|g| g.x - col.x0).expect("the definition text");
        assert!((description_x - 85.5).abs() < 0.6, "the definition starts at the hanging indent, not {description_x}");
        let continuations: Vec<_> = lines.iter().filter(|(_, line)| line.para == para && !line.first_in_para).map(|(_, line)| *line).collect();
        assert!(!continuations.is_empty(), "SMPK's definition wraps");
        for line in continuations {
            let x = starts_at(line);
            assert!((x - 85.5).abs() < 0.6, "the wrapped line starts with its definition at 85.5, not {x}");
        }
        assert!((starts_at(first)).abs() < 0.6, "the abbreviation stays at the margin");

        // The last two rows (`TDP`, `API`) carry a far `\tx4000` stop besides `\tx1530`; their
        // definitions must still start at the hanging indent, like the rows above them.
        for (abbreviation, definition) in [("TDP", "Tanda Daftar Perusahaan"), ("API", "Angka Pengenal Importir")] {
            let story = &active.doc.stories[&sid];
            let label = story.text.find(abbreviation).expect("the abbreviation");
            let para = story.para_at(label);
            let definition_byte = story.text.find(definition).expect("its definition");
            let (frame, line) =
                lines.iter().find(|(_, line)| line.para == para && line.first_in_para).copied().expect("the abbreviation's first line");
            let col = frame.columns[line.column as usize];
            let x = line.glyphs.iter().find(|g| g.byte == definition_byte && g.len > 0).map(|g| g.x - col.x0).expect("the definition text");
            assert!((x - 85.5).abs() < 0.6, "{abbreviation}'s definition starts at the hanging indent, not {x}");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_execute_excel_and_generate_when_disabled_only_converts() {
        let sample_xlsx = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("plan").join("pubgen").join("samples").join("BAB_02_2025.xlsx"))
            .unwrap_or_default();
        if !sample_xlsx.exists() {
            return;
        }

        let dir = std::env::temp_dir().join(format!("dc-pubgen-excel-noautogen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let workbook = dir.join("BAB_02_2025.xlsx");
        std::fs::copy(&sample_xlsx, &workbook).unwrap();

        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        let mut st = PubgenState { excel_auto_generate: false, ..Default::default() };

        let res = execute_excel_and_generate(&mut app, &mut st, workbook.to_str().unwrap());
        assert!(res.is_ok(), "Conversion should succeed: {res:?}");
        let msg = res.unwrap();
        assert!(msg.contains("Converted 3 sheets"), "Message should mention converted sheets: {msg}");

        // Page count should remain 1 because auto-generate was false
        let page_count = app.session.active().unwrap().doc.page_count();
        assert_eq!(page_count, 1, "Page count should remain 1 when excel_auto_generate is false");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_execute_download_csv_zip_workflow() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        let temp_dir = std::env::temp_dir().join("pubgen_zip_test_workflow");
        let _ = std::fs::create_dir_all(&temp_dir);

        let cat_path = temp_dir.join("test_catalog.csv");
        let cat_content = "type,number,title,file\nTabel,01.01,Title 1,01_01\n";
        std::fs::write(&cat_path, cat_content).unwrap();

        let tbl_path = temp_dir.join("01_01.csv");
        let tbl_content = "Col 1,Col 2\nVal 1,Val 2\n";
        std::fs::write(&tbl_path, tbl_content).unwrap();

        let mut st = PubgenState::default();
        load_card1_csv(&mut st, cat_path.to_str().unwrap());
        st.card2_sheet_tables = vec![tbl_path.to_str().unwrap().to_string()];

        // Configure mock download to save to a destination path
        let save_dest = temp_dir.join("downloaded.zip");
        let dest_clone = save_dest.clone();
        app.services.download = Some(Box::new(move |_name, bytes| std::fs::write(&dest_clone, bytes).map_err(|e| e.to_string())));

        let res = execute_download_csv_zip(&mut app, &mut st);
        assert!(res.is_ok(), "execute_download_csv_zip should succeed: {res:?}");
        assert!(save_dest.exists(), "Downloaded ZIP archive should exist at save_dest");

        // Verify ZIP entries inside downloaded.zip
        let f = std::fs::File::open(&save_dest).unwrap();
        let mut archive = zip::ZipArchive::new(f).unwrap();
        assert_eq!(archive.len(), 2);
        assert!(archive.by_name("test_catalog.csv").is_ok());
        assert!(archive.by_name("01_01.csv").is_ok());

        // Cleanup
        let _ = std::fs::remove_file(cat_path);
        let _ = std::fs::remove_file(tbl_path);
        let _ = std::fs::remove_file(save_dest);
        let _ = std::fs::remove_dir(temp_dir);
    }

    #[test]
    fn test_execute_download_csv_zip_via_download_service() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        let downloaded_data = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let d_clone = downloaded_data.clone();
        app.services.download = Some(Box::new(move |_name, bytes| {
            let mut guard = d_clone.lock().unwrap();
            *guard = bytes.to_vec();
            Ok(())
        }));

        let mut st = PubgenState {
            generated_csv_files: vec![("cat.csv".into(), "type,number,title\nT,1,Test\n".into()), ("tbl.csv".into(), "A,B\n1,2\n".into())],
            generated_zip_name: "test_export.zip".into(),
            ..Default::default()
        };

        let res = execute_download_csv_zip(&mut app, &mut st);
        assert!(res.is_ok(), "Download via service should succeed: {res:?}");

        let data = downloaded_data.lock().unwrap().clone();
        assert!(!data.is_empty(), "Downloaded bytes should be captured");

        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
        assert_eq!(archive.len(), 2);
        assert!(archive.by_name("cat.csv").is_ok());
        assert!(archive.by_name("tbl.csv").is_ok());
    }

    #[test]
    fn test_excel_with_cover_generates_table_sheet_page() {
        let cover_sheet = excel::ExcelSheetData {
            name: "COVER".into(),
            grid: vec![
                vec!["style".into(), "Wave Curves".into()],
                vec!["title1".into(), "KECAMATAN KARAWANG".into()],
                vec!["office_address".into(), "Jl. Cakradireja No.36".into()],
            ],
            merges: vec![],
        };
        let tbl_sheet = excel::ExcelSheetData {
            name: "01_01".into(),
            grid: vec![vec!["Tabel 01.01 Luas Wilayah".into()], vec!["Desa".into(), "Luas".into()], vec!["Adiarsa".into(), "10".into()]],
            merges: vec![],
        };
        let res = excel::convert_excel_to_csv_data(&[cover_sheet, tbl_sheet], "TEST_CONV");
        assert!(res.cover.is_some());
        assert_eq!(res.table_csvs.len(), 1);

        let dir = std::env::temp_dir().join(format!("dc-pubgen-cover-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let cat_path = dir.join("catalog.csv");
        std::fs::write(&cat_path, &res.catalog_csv_content).unwrap();

        let tbl_path = dir.join("01_01.csv");
        std::fs::write(&tbl_path, &res.table_csvs[0].1).unwrap();

        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        let mut st = PubgenState::default();
        apply_excel_cover(&mut st, res.cover.as_ref().unwrap(), None);
        st.card1_path = cat_path.to_str().unwrap().to_string();
        load_card1_csv(&mut st, cat_path.to_str().unwrap());
        st.card2_sheet_tables = vec![tbl_path.to_str().unwrap().to_string()];
        load_card2_csv(&mut st, tbl_path.to_str().unwrap());

        st.excel_had_cover = true;
        st.card1_auto_insert_tables = true;
        st.card1_range_all = true;

        if st.excel_had_cover {
            match execute_generate_front_cover(&mut app, &st) {
                Ok(_) => {
                    if st.cover_include_inside_back {
                        execute_generate_inside_cover(&mut app).unwrap();
                    }
                }
                Err(e) => panic!("Cover failed: {e}"),
            }
        }

        let gen_res = execute_generate_pages(&mut app, &st);
        assert!(gen_res.is_ok(), "generate pages failed: {gen_res:?}");

        // Verify that the table sheet (01_01) was generated before adding back cover
        {
            let doc = &app.session.active().unwrap().doc;
            let has_table = doc.stories.values().any(|s| s.text.contains("01.01") || s.text.contains("Luas Wilayah"));
            assert!(has_table, "Table sheet 01_01 should have been generated into the document");
        }

        if st.excel_had_cover && st.cover_include_inside_back {
            execute_generate_back_cover(&mut app, &st).unwrap();
        }
        ensure_back_cover_at_end(&mut app);

        // Verify that the table sheet (01_01) was NOT deleted or corrupted by back cover generation
        let doc = &app.session.active().unwrap().doc;
        let has_table_after = doc.stories.values().any(|s| s.text.contains("01.01") || s.text.contains("Luas Wilayah"));
        assert!(has_table_after, "Table sheet 01_01 must still be present after generating back cover");

        // Verify back cover page exists at the end
        let back_page_idx = doc.page_count() - 1;
        let (back_si, _) = doc.page_loc(back_page_idx).unwrap();
        let back_spread = &doc.spreads[back_si];
        let has_back_branding = back_spread.items.iter().any(|it| {
            if let designcraft_doc::Content::Text(tf) = &it.content {
                doc.story(tf.story).is_some_and(|s| s.text.contains("BADAN PUSAT STATISTIK"))
            } else {
                false
            }
        });
        assert!(has_back_branding, "Back cover must contain agency text branding");

        let _ = std::fs::remove_dir_all(&dir);
    }

    // -----------------------------------------------------------------------
    // Fix round 2: `doc_language` is authoritative for bilingual output.
    // `generate_publication_pages` is the entry `generate_from_workspace` runs, so these
    // exercise the shipped Orchestrator Compile path, not the inner template generator.
    // -----------------------------------------------------------------------

    /// One BRS catalogue with a single image row, the translation map the Orchestrator seeds
    /// from its translation memory, and the document language under test. `bilingual_output`
    /// starts `true` exactly as `generate_from_workspace` sets it before calling the pipeline.
    fn brs_image_pipeline_state(doc_language: &str) -> PubgenState {
        let mut translations = std::collections::HashMap::new();
        translations.insert("Gambar 1 Kantor BPS".to_string(), "Figure 1 BPS Office".to_string());
        PubgenState {
            active_profile_id: "bps_brs".into(),
            doc_language: doc_language.into(),
            bilingual_output: true,
            translations,
            card1_records: vec![vec!["Image".into(), "1".into(), "Gambar 1 Kantor BPS".into(), super::testutil::sample_image_path()]],
            card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
            card1_type_col: 0,
            card1_num_col: 1,
            card1_title_col: 2,
            card1_file_col: 3,
            card1_range_all: true,
            ..Default::default()
        }
    }

    fn pipeline_stories(app: &DesignApp) -> Vec<String> {
        app.session.active().map(|a| a.doc.stories.values().map(|s| s.text.clone()).collect()).unwrap_or_default()
    }

    /// A failing front cover must not swallow the body pages. Before the fix the cover error
    /// returned early from `generate_publication_pages`, so a DDA compile with an unsupported
    /// cover style produced only the blank seeded page and no catalogue pages at all.
    #[test]
    fn test_cover_failure_still_generates_body_pages() {
        let mut st = PubgenState {
            active_profile_id: "bps_dda".into(),
            excel_had_cover: true,
            excel_cover: Some(excel::ExcelCoverData::default()),
            cover_style: 999,
            card1_records: vec![vec!["TOC".into(), String::new(), "DAFTAR ISI".into()]],
            card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
            card1_type_col: 0,
            card1_num_col: 1,
            card1_title_col: 2,
            card1_file_col: 3,
            card1_range_all: true,
            ..Default::default()
        };
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        let res = generate_publication_pages(&mut app, &mut st);
        let msg = res.expect("cover failure must not fail the whole compile");
        assert!(msg.contains("cover failed"), "compile must report the cover failure: {msg}");
        assert!(msg.contains("Unsupported AI cover style: 999"), "compile must name the cover error: {msg}");
        assert!(matches!(st.cover_status, Some((_, false))), "cover status must be recorded as failed");

        let doc = &app.session.active().expect("active document").doc;
        let has_body = doc.spreads.iter().any(|sp| sp.items.iter().any(|it| it.label == "pubgen_toc_card"));
        assert!(has_body, "the body page must survive a failed cover");
        assert!(!super::compile::page_is_empty(doc, 0), "the seeded blank page must be dropped in front of the body");
    }

    /// A BRS document set to Indonesian-English must keep the English image caption through
    /// the whole pipeline. Before the fix the pipeline forced `bilingual_output = false` for
    /// every BRS build, so the caption always rendered Indonesian.
    #[test]
    fn test_brs_pipeline_keeps_the_bilingual_caption_from_doc_language() {
        let mut st = brs_image_pipeline_state("Indonesian-English");
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        let res = generate_publication_pages(&mut app, &mut st);
        assert!(res.is_ok(), "BRS pipeline generation failed: {res:?}");
        assert!(st.bilingual_output, "the Indonesian-English document language must keep bilingual output on BRS");

        let texts = pipeline_stories(&app);
        assert!(texts.iter().any(|t| t.trim() == "Figure 1 BPS Office"), "the pipeline must render the English image caption, found: {texts:?}");
    }

    /// The other side of the same rule: an Indonesian BRS document stays single-language, so
    /// the seeded bilingual flag is cleared and the caption keeps its catalogue title.
    #[test]
    fn test_brs_pipeline_clears_bilingual_output_for_an_indonesian_document() {
        let mut st = brs_image_pipeline_state("Indonesian");
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        let res = generate_publication_pages(&mut app, &mut st);
        assert!(res.is_ok(), "BRS pipeline generation failed: {res:?}");
        assert!(!st.bilingual_output, "an Indonesian document must not generate bilingual output on BRS");

        let texts = pipeline_stories(&app);
        assert!(texts.iter().any(|t| t.trim() == "Gambar 1 Kantor BPS"), "the Indonesian image caption must render, found: {texts:?}");
        assert!(
            !texts.iter().any(|t| t.trim() == "Figure 1 BPS Office"),
            "the English caption must not leak into a single-language document, found: {texts:?}"
        );
    }

    /// A fresh worksheet defaults to `doc_language = "Indonesian-English"` but has no
    /// translation memory yet. Without a single English caption the compile must stay
    /// single-language at both decision points, otherwise every untranslated BRS build
    /// silently changed its layout (fix round 3).
    #[test]
    fn test_brs_pipeline_stays_single_language_without_translations() {
        let mut st = brs_image_pipeline_state("Indonesian-English");
        st.translations.clear();

        // The cover-metadata decision (`apply_excel_cover`) runs before generation.
        apply_excel_cover(&mut st, &ExcelCoverData::default(), None);
        assert!(!st.bilingual_output, "cover metadata must not enable bilingual output without translations");

        // Generation re-derives the flag; keep the seeded bilingual value to prove it is cleared.
        st.bilingual_output = true;
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        let res = generate_publication_pages(&mut app, &mut st);
        assert!(res.is_ok(), "BRS pipeline generation failed: {res:?}");
        assert!(!st.bilingual_output, "an untranslated Indonesian-English worksheet must not generate bilingual output on BRS");

        let texts = pipeline_stories(&app);
        assert!(texts.iter().any(|t| t.trim() == "Gambar 1 Kantor BPS"), "the Indonesian image caption must render, found: {texts:?}");
        assert!(
            !texts.iter().any(|t| t.trim() == "Figure 1 BPS Office"),
            "the English caption must not appear without a translation, found: {texts:?}"
        );
    }
}
