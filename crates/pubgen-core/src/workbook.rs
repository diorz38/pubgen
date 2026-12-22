//! Native Content Workbook model replacing external `.xlsx` workbooks and `.rtf` files.
//!
//! A [`Workbook`] holds project-level sheets (`CoverMeta`, `Table`, `Chart`, `RichDoc`) decoupled
//! from [`PublicationCard`] layout cards. Authors work in a familiar XLSX-like sheet workflow
//! (with true WYSIWYG `designcraft_doc::Story` editing for `RichDoc` sheets) and sync sheets
//! into publication cards when ready.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::container::ProjectContent;
use crate::native_docs::{ChartData, ChartSeries, ColumnNode, FragmentDoc, TableData, TableNoteItem};
use crate::rtf_migration::{fragment_to_rtf, import_rtf_to_fragment};
use crate::workspace::{CardKind, CardScope, CardSource, PublicationCard, PublicationMetadata};

/// Kind of worksheet inside a native [`Workbook`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SheetKind {
    /// Publication cover & global metadata key-value sheet (replaces `Cover` worksheet).
    CoverMeta,
    /// Structured multi-level statistical table (replaces `XX_YY` table worksheets).
    Table,
    /// Vector chart or map data sheet (replaces `CXX_YY` chart worksheets).
    Chart,
    /// True WYSIWYG rich-text document backed by `designcraft_doc::Story` (replaces `.rtf` files).
    RichDoc,
}

impl SheetKind {
    pub const ALL: [SheetKind; 4] = [SheetKind::CoverMeta, SheetKind::Table, SheetKind::Chart, SheetKind::RichDoc];

    pub fn default_prefix(self) -> &'static str {
        match self {
            SheetKind::CoverMeta => "Cover",
            SheetKind::Table => "01_",
            SheetKind::Chart => "C01_",
            SheetKind::RichDoc => "R",
        }
    }
}

/// One sheet inside a [`Workbook`], independent of card layout order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkbookSheet {
    /// Unique sheet identifier (e.g. `"Cover"`, `"A02"`, `"01_01"`, `"C01_01"`, `"R01"`).
    pub id: String,
    pub kind: SheetKind,
    #[serde(default)]
    pub title_id: String,
    #[serde(default)]
    pub title_en: Option<String>,
    #[serde(default)]
    pub chapter_id: String,
    #[serde(default)]
    pub theme_override: Option<String>,
    #[serde(default)]
    pub table: Option<TableData>,
    #[serde(default)]
    pub chart: Option<ChartData>,
    /// Primary (Indonesian / default) WYSIWYG rich document (`designcraft_doc::Story` + assets).
    #[serde(default)]
    pub doc_id: Option<FragmentDoc>,
    /// Optional English WYSIWYG rich document for bilingual publications.
    #[serde(default)]
    pub doc_en: Option<FragmentDoc>,
    /// Key-value metadata pairs (used by `CoverMeta` or extra sheet settings).
    #[serde(default)]
    pub meta_kv: BTreeMap<String, String>,
}

impl WorkbookSheet {
    /// Creates a starter `CoverMeta` sheet with standard publication metadata keys.
    pub fn new_cover_meta() -> Self {
        let mut meta_kv = BTreeMap::new();
        meta_kv.insert("title".into(), "Publikasi Baru".into());
        meta_kv.insert("title_en".into(), "New Publication".into());
        meta_kv.insert("subtitle".into(), String::new());
        meta_kv.insert("release_no".into(), String::new());
        meta_kv.insert("release_date".into(), String::new());
        meta_kv.insert("agency".into(), "Badan Pusat Statistik".into());
        Self {
            id: "Cover".into(),
            kind: SheetKind::CoverMeta,
            title_id: "Sampul & Metadata".into(),
            title_en: Some("Cover & Metadata".into()),
            chapter_id: "A01".into(),
            theme_override: None,
            table: None,
            chart: None,
            doc_id: None,
            doc_en: None,
            meta_kv,
        }
    }

    /// Creates a starter `Table` sheet with 3 sample columns and 2 rows.
    pub fn new_table(id: String, title_id: String) -> Self {
        let table = TableData {
            title_id: title_id.clone(),
            title_en: None,
            header_tree: vec![
                ColumnNode { label_id: "Kategori".into(), label_en: Some("Category".into()), children: vec![] },
                ColumnNode { label_id: "Nilai 1".into(), label_en: Some("Value 1".into()), children: vec![] },
                ColumnNode { label_id: "Nilai 2".into(), label_en: Some("Value 2".into()), children: vec![] },
            ],
            rows: vec![vec!["Item A".into(), "100".into(), "120".into()], vec!["Item B".into(), "85".into(), "95".into()]],
            footer_row_count: 0,
            notes: vec![TableNoteItem { kind: "Sumber".into(), text_id: "BPS".into(), text_en: Some("BPS-Statistics Indonesia".into()) }],
            theme_override: None,
        };
        Self {
            chapter_id: id.clone(),
            id,
            kind: SheetKind::Table,
            title_id,
            title_en: None,
            theme_override: None,
            table: Some(table),
            chart: None,
            doc_id: None,
            doc_en: None,
            meta_kv: BTreeMap::new(),
        }
    }

    /// Creates a starter `Chart` sheet with sample categories and 2 series.
    pub fn new_chart(id: String, title_id: String) -> Self {
        let chart = ChartData {
            archetype: "bar".into(),
            title_id: title_id.clone(),
            title_en: None,
            subtitle_id: None,
            subtitle_en: None,
            categories: vec!["2022".into(), "2023".into(), "2024".into()],
            series: vec![
                ChartSeries { name: "Seri 1".into(), values: vec![42.0, 58.0, 71.0] },
                ChartSeries { name: "Seri 2".into(), values: vec![35.0, 49.0, 64.0] },
            ],
            map_geojson_id: None,
        };
        Self {
            chapter_id: id.clone(),
            id,
            kind: SheetKind::Chart,
            title_id,
            title_en: None,
            theme_override: None,
            table: None,
            chart: Some(chart),
            doc_id: None,
            doc_en: None,
            meta_kv: BTreeMap::new(),
        }
    }

    /// Creates a starter WYSIWYG `RichDoc` sheet backed by a `designcraft_doc::Story`.
    pub fn new_rich_doc(id: String, title_id: String) -> Self {
        let story = starter_story(&title_id, "Tulis isi dokumen di sini...");
        Self {
            chapter_id: id.clone(),
            id,
            kind: SheetKind::RichDoc,
            title_id,
            title_en: None,
            theme_override: None,
            table: None,
            chart: None,
            doc_id: Some(FragmentDoc { story, assets: Vec::new() }),
            doc_en: None,
            meta_kv: BTreeMap::new(),
        }
    }

    /// Canonical virtual source path used when syncing this sheet into `ProjectContent` / cards.
    pub fn virtual_source_path(&self) -> String {
        let stem = sanitize_sheet_id(&self.id);
        match self.kind {
            SheetKind::CoverMeta => "workbook/Cover".into(),
            SheetKind::Table => format!("csv/{stem}.csv"),
            SheetKind::Chart => format!("csv/{stem}.csv"),
            SheetKind::RichDoc => format!("rtf/{stem}.rtf"),
        }
    }

    /// Target [`CardKind`] when synced into publication cards.
    pub fn card_kind(&self) -> CardKind {
        match self.kind {
            SheetKind::CoverMeta => CardKind::Cover,
            SheetKind::Table => CardKind::Table,
            SheetKind::Chart => CardKind::Chart,
            SheetKind::RichDoc => CardKind::Narrative,
        }
    }

    /// Compiles `ChartData` to UTF-8 CSV bytes so legacy chart pipelines and card previews can read it.
    pub fn chart_to_csv_bytes(&self) -> Result<Vec<u8>, String> {
        let Some(chart) = &self.chart else {
            return Ok(Vec::new());
        };
        let mut wtr = csv::Writer::from_writer(Vec::new());
        let mut header = vec!["Kategori".to_string()];
        for s in &chart.series {
            header.push(s.name.clone());
        }
        wtr.write_record(&header).map_err(|e| e.to_string())?;
        for (idx, cat) in chart.categories.iter().enumerate() {
            let mut row = vec![cat.clone()];
            for s in &chart.series {
                let val = s.values.get(idx).copied().unwrap_or(0.0);
                row.push(format_chart_number(val));
            }
            wtr.write_record(&row).map_err(|e| e.to_string())?;
        }
        wtr.into_inner().map_err(|e| e.to_string())
    }
}

/// Summary returned by [`Workbook::sync_cards`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkbookSyncReport {
    pub created: usize,
    pub updated: usize,
    pub total_sheets: usize,
}

/// Project-level workbook containing all native data sheets and WYSIWYG rich documents.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Workbook {
    #[serde(default)]
    pub sheets: Vec<WorkbookSheet>,
}

impl Workbook {
    /// Seeds a sensible starter workbook for a publication profile with zero external `.xlsx`/`.rtf` files.
    pub fn seed_for_profile(profile_id: &str) -> Self {
        let mut sheets = Vec::new();
        let mut cover = WorkbookSheet::new_cover_meta();
        match profile_id {
            "bps_brs" => {
                cover.meta_kv.insert("title".into(), "Berita Resmi Statistik".into());
                cover.meta_kv.insert("title_en".into(), "Official Statistics News".into());
                sheets.push(cover);
                sheets.push(WorkbookSheet::new_rich_doc("R01".into(), "Ringkasan Eksekutif".into()));
                sheets.push(WorkbookSheet::new_table("01_01".into(), "Tabel 1. Indikator Utama".into()));
                sheets.push(WorkbookSheet::new_chart("C01_01".into(), "Grafik 1. Perkembangan Indikator".into()));
            }
            "bps_dda" => {
                cover.meta_kv.insert("title".into(), "Daerah Dalam Angka".into());
                cover.meta_kv.insert("title_en".into(), "Region in Figures".into());
                sheets.push(cover);
                sheets.push(WorkbookSheet::new_rich_doc("A02".into(), "Kata Pengantar".into()));
                sheets.push(WorkbookSheet::new_rich_doc("R01".into(), "Ulasan Bab 1".into()));
                sheets.push(WorkbookSheet::new_table("01_01".into(), "Tabel 1.1 Luas Wilayah".into()));
                sheets.push(WorkbookSheet::new_chart("C01_01".into(), "Grafik 1.1 Distribusi Wilayah".into()));
            }
            _ => {
                sheets.push(cover);
                sheets.push(WorkbookSheet::new_rich_doc("A02".into(), "Kata Pengantar".into()));
                sheets.push(WorkbookSheet::new_table("01_01".into(), "Tabel 1. Data Utama".into()));
                sheets.push(WorkbookSheet::new_chart("C01_01".into(), "Grafik 1. Ringkasan".into()));
            }
        }
        Self { sheets }
    }

    /// Generates a unique sheet ID starting with `prefix` (e.g. `"01_01"`, `"01_02"`, `"R01"`, `"R02"`).
    pub fn next_unique_id(&self, prefix: &str) -> String {
        if prefix == "Cover" && !self.sheets.iter().any(|s| s.id.eq_ignore_ascii_case("Cover")) {
            return "Cover".into();
        }
        for idx in 1..=999 {
            let candidate = format!("{prefix}{idx:02}");
            if !self.sheets.iter().any(|s| s.id.eq_ignore_ascii_case(&candidate)) {
                return candidate;
            }
        }
        format!("{prefix}{}", self.sheets.len() + 1)
    }

    /// Finds a sheet by ID (case-insensitive) or by matching virtual source path.
    pub fn find_by_id_or_source(&self, key: &str) -> Option<usize> {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return None;
        }
        let stem = trimmed.rsplit('/').next().unwrap_or(trimmed).trim_end_matches(".csv").trim_end_matches(".rtf").trim_end_matches(".json");
        self.sheets.iter().position(|s| {
            s.id.eq_ignore_ascii_case(trimmed) || s.id.eq_ignore_ascii_case(stem) || s.virtual_source_path().eq_ignore_ascii_case(trimmed)
        })
    }

    /// Hydrates a [`Workbook`] from an opened `.pubgen` project's metadata & content.
    pub fn from_project_content(metadata: &PublicationMetadata, content: &ProjectContent) -> Self {
        if let Some(wb) = &content.workbook
            && !wb.sheets.is_empty()
        {
            let mut wb = wb.clone();
            fold_en_companions(&mut wb.sheets);
            return wb;
        }

        let mut sheets = Vec::new();
        let mut cover = WorkbookSheet::new_cover_meta();
        if !metadata.title.trim().is_empty() {
            cover.meta_kv.insert("title".into(), metadata.title.clone());
        }
        if let Some(en) = &metadata.title_en {
            cover.meta_kv.insert("title_en".into(), en.clone());
        }
        for (k, v) in &metadata.extra {
            cover.meta_kv.insert(k.clone(), v.clone());
        }
        sheets.push(cover);

        let mut seen_ids = std::collections::HashSet::new();
        seen_ids.insert("cover".to_string());

        // 1. Native v3 tables
        for (name, bytes) in &content.tables {
            let id = name.trim_end_matches(".json").to_string();
            if let Ok(tbl) = serde_json::from_slice::<TableData>(bytes)
                && seen_ids.insert(id.to_ascii_lowercase())
            {
                sheets.push(WorkbookSheet {
                    title_id: if tbl.title_id.is_empty() { id.clone() } else { tbl.title_id.clone() },
                    title_en: tbl.title_en.clone(),
                    chapter_id: id.clone(),
                    theme_override: tbl.theme_override.clone(),
                    id,
                    kind: SheetKind::Table,
                    table: Some(tbl),
                    chart: None,
                    doc_id: None,
                    doc_en: None,
                    meta_kv: BTreeMap::new(),
                });
            }
        }

        // 2. Native v3 charts
        for (name, bytes) in &content.charts {
            let id = name.trim_end_matches(".json").to_string();
            if let Ok(chart) = serde_json::from_slice::<ChartData>(bytes)
                && seen_ids.insert(id.to_ascii_lowercase())
            {
                sheets.push(WorkbookSheet {
                    title_id: if chart.title_id.is_empty() { id.clone() } else { chart.title_id.clone() },
                    title_en: chart.title_en.clone(),
                    chapter_id: id.clone(),
                    theme_override: None,
                    id,
                    kind: SheetKind::Chart,
                    table: None,
                    chart: Some(chart),
                    doc_id: None,
                    doc_en: None,
                    meta_kv: BTreeMap::new(),
                });
            }
        }

        // 3. Native v3 fragments (WYSIWYG Story docs)
        for (name, bytes) in &content.fragments {
            let id = name.trim_end_matches(".json").to_string();
            if let Ok(frag) = serde_json::from_slice::<FragmentDoc>(bytes)
                && seen_ids.insert(id.to_ascii_lowercase())
            {
                sheets.push(WorkbookSheet {
                    title_id: id.clone(),
                    title_en: None,
                    chapter_id: id.clone(),
                    theme_override: None,
                    id,
                    kind: SheetKind::RichDoc,
                    table: None,
                    chart: None,
                    doc_id: Some(frag),
                    doc_en: None,
                    meta_kv: BTreeMap::new(),
                });
            }
        }

        // 4. Legacy RTF/text entries not already represented (checked BEFORE raw CSV dumps so
        // narrative/front-matter sheets like `A02` or `R01` become WYSIWYG RichDocs, not Tables).
        for (name, bytes) in &content.text {
            let id = clean_entry_stem(name, &[".rtf", ".md"]);
            if seen_ids.contains(&id.to_ascii_lowercase()) {
                continue;
            }
            if let Ok(frag) = import_rtf_to_fragment(name, bytes)
                && seen_ids.insert(id.to_ascii_lowercase())
            {
                sheets.push(WorkbookSheet {
                    title_id: id.clone(),
                    title_en: None,
                    chapter_id: id.clone(),
                    theme_override: None,
                    id,
                    kind: SheetKind::RichDoc,
                    table: None,
                    chart: None,
                    doc_id: Some(frag),
                    doc_en: None,
                    meta_kv: BTreeMap::new(),
                });
            }
        }

        // 5. Legacy CSV entries not already represented
        for (name, bytes) in &content.csv {
            let id = clean_entry_stem(name, &[".csv"]);
            if seen_ids.contains(&id.to_ascii_lowercase()) {
                continue;
            }
            if is_chart_sheet_id(&id)
                && let Ok(mut chart) = chart_from_csv_bytes_with_linked(&id, bytes, &content.csv)
                && seen_ids.insert(id.to_ascii_lowercase())
            {
                if chart.title_id.is_empty() {
                    chart.title_id = id.clone();
                }
                sheets.push(WorkbookSheet {
                    title_id: id.clone(),
                    title_en: None,
                    chapter_id: id.clone(),
                    theme_override: None,
                    id,
                    kind: SheetKind::Chart,
                    table: None,
                    chart: Some(chart),
                    doc_id: None,
                    doc_en: None,
                    meta_kv: BTreeMap::new(),
                });
            } else if let Ok(tbl) = TableData::from_csv_bytes(bytes)
                && seen_ids.insert(id.to_ascii_lowercase())
            {
                sheets.push(WorkbookSheet {
                    title_id: id.clone(),
                    title_en: None,
                    chapter_id: id.clone(),
                    theme_override: None,
                    id,
                    kind: SheetKind::Table,
                    table: Some(tbl),
                    chart: None,
                    doc_id: None,
                    doc_en: None,
                    meta_kv: BTreeMap::new(),
                });
            }
        }

        fold_en_companions(&mut sheets);
        Self { sheets }
    }

    /// Writes all workbook sheets into `content` (`tables/`, `charts/`, `fragments/`, `csv/`, `text/`, and `workbook`)
    /// so both v3 native pipelines and legacy CSV/RTF compilers stay completely in sync.
    pub fn apply_to_project_content(&self, content: &mut ProjectContent) {
        content.workbook = Some(self.clone());
        for sheet in &self.sheets {
            let stem = sanitize_sheet_id(&sheet.id);
            match sheet.kind {
                SheetKind::CoverMeta => {}
                SheetKind::Table => {
                    if let Some(table) = &sheet.table {
                        let _ = content.put_table(&stem, table);
                        if let Ok(csv_bytes) = table.to_csv_bytes() {
                            upsert_raw(&mut content.csv, &format!("{stem}.csv"), csv_bytes);
                        }
                    }
                }
                SheetKind::Chart => {
                    if let Some(chart) = &sheet.chart {
                        let _ = content.put_chart(&stem, chart);
                        if let Ok(csv_bytes) = sheet.chart_to_csv_bytes() {
                            upsert_raw(&mut content.csv, &format!("{stem}.csv"), csv_bytes);
                        }
                    }
                }
                SheetKind::RichDoc => {
                    if let Some(frag) = &sheet.doc_id {
                        let _ = content.put_fragment(&stem, frag);
                        let rtf_bytes = fragment_to_rtf(frag);
                        upsert_raw(&mut content.text, &format!("{stem}.rtf"), rtf_bytes);
                    }
                    if let Some(frag_en) = &sheet.doc_en {
                        let _ = content.put_fragment(&format!("{stem}_en"), frag_en);
                        let rtf_bytes = fragment_to_rtf(frag_en);
                        upsert_raw(&mut content.text, &format!("{stem}_en.rtf"), rtf_bytes);
                    }
                }
            }
        }
    }

    /// Syncs workbook sheets into `PublicationMetadata.cards`, updating matching cards in-place
    /// and appending new cards for sheets that don't yet have a card.
    pub fn sync_cards(&self, cards: &mut Vec<PublicationCard>) -> WorkbookSyncReport {
        let mut report = WorkbookSyncReport { total_sheets: self.sheets.len(), ..Default::default() };
        for sheet in &self.sheets {
            let source_path = sheet.virtual_source_path();
            let card_kind = sheet.card_kind();
            let stem = sanitize_sheet_id(&sheet.id);
            let card_source = match sheet.kind {
                SheetKind::CoverMeta => None,
                SheetKind::Table => Some(CardSource::EmbeddedTable(stem.clone())),
                SheetKind::Chart => Some(CardSource::EmbeddedChart(stem.clone())),
                SheetKind::RichDoc => Some(CardSource::EmbeddedFragment(stem.clone())),
            };

            let existing = cards.iter_mut().find(|c| {
                c.id.eq_ignore_ascii_case(&sheet.id)
                    || c.source.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(&source_path))
                    || (sheet.kind == SheetKind::CoverMeta && c.kind == CardKind::Cover)
            });

            if let Some(card) = existing {
                if !sheet.title_id.trim().is_empty() {
                    card.title = sheet.title_id.clone();
                }
                if let Some(en) = &sheet.title_en {
                    card.settings.insert("title_en".into(), serde_json::Value::String(en.clone()));
                }
                card.kind = card_kind;
                if sheet.kind != SheetKind::CoverMeta {
                    card.source = Some(source_path);
                    card.card_source = card_source;
                }
                if let Some(theme) = &sheet.theme_override {
                    card.settings.insert("theme".into(), serde_json::Value::String(theme.clone()));
                }
                report.updated += 1;
            } else {
                let mut settings: BTreeMap<String, serde_json::Value> = BTreeMap::new();
                if let Some(en) = &sheet.title_en {
                    settings.insert("title_en".into(), serde_json::Value::String(en.clone()));
                }
                if let Some(theme) = &sheet.theme_override {
                    settings.insert("theme".into(), serde_json::Value::String(theme.clone()));
                }
                if sheet.kind == SheetKind::Chart
                    && let Some(chart) = &sheet.chart
                {
                    settings.insert("chart_type".into(), serde_json::Value::String(chart.archetype.clone()));
                }
                cards.push(PublicationCard {
                    id: sheet.id.clone(),
                    kind: card_kind,
                    title: if sheet.title_id.trim().is_empty() { sheet.id.clone() } else { sheet.title_id.clone() },
                    source: if sheet.kind == SheetKind::CoverMeta { None } else { Some(source_path) },
                    card_source,
                    scope: CardScope::NewPage,
                    settings,
                });
                report.created += 1;
            }
        }
        report
    }
}

/// Builds a starter `designcraft_doc::Story` with a `Heading 1` title paragraph and a `Body` paragraph.
pub fn starter_story(heading: &str, body: &str) -> designcraft_doc::Story {
    let h = heading.trim();
    let b = body.trim();
    let text = if h.is_empty() { b.to_string() } else { format!("{h}\n{b}") };
    let mut story = designcraft_doc::Story::with_text(
        designcraft_doc::StoryId(1),
        &text,
        designcraft_doc::ParaFormat { style: "Body".into(), ..Default::default() },
    );
    if !h.is_empty() && !story.paras.is_empty() {
        story.paras[0].style = "Heading 1".into();
        if story.paras.len() > 1 {
            story.paras[1].style = "Body".into();
        }
    } else if !story.paras.is_empty() {
        story.paras[0].style = "Body".into();
    }
    story
}

pub fn sanitize_sheet_id(raw: &str) -> String {
    let cleaned: String = raw.trim().chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    if cleaned.is_empty() { "sheet".into() } else { cleaned }
}


fn chart_from_csv_bytes_with_linked(id: &str, bytes: &[u8], csv_entries: &[(String, Vec<u8>)]) -> Result<ChartData, String> {
    let sheet = parse_csv_sheet(bytes);
    let kv = collect_sheet_kv(&sheet);
    // CXX definition sheet may point to a data sheet (data/table/...). Prefer linked data values.
    if let Some(linked) = find_chart_linked_csv(&kv, csv_entries)
        && let Ok(linked_table) = TableData::from_csv_bytes(&linked)
        && let Some((categories, series)) = chart_matrix_from_linked_table(&linked_table)
    {
        let mut chart = ChartData { archetype: "bar".into(), categories, series, ..ChartData::default() };
        if let Some(t) = kv.get("title").or_else(|| kv.get("judul")).filter(|s| !s.trim().is_empty()) {
            chart.title_id = t.trim().to_string();
        }
        if let Some(te) = kv.get("title_en").or_else(|| kv.get("judul_en")).filter(|s| !s.trim().is_empty()) {
            chart.title_en = Some(te.trim().to_string());
        }
        if let Some(tp) = kv.get("type").or_else(|| kv.get("chart_type")).or_else(|| kv.get("tipe_grafik")).filter(|s| !s.trim().is_empty()) {
            chart.archetype = tp.trim().to_string();
        }
        if chart.title_id.is_empty() { chart.title_id = id.to_string(); }
        return Ok(chart);
    }

    // Fallback: regular CSV chart matrix.
    let mut chart = ChartData::from_csv_bytes(bytes)?;
    if chart.title_id.is_empty()
        && let Some(t) = kv.get("title").or_else(|| kv.get("judul")).filter(|s| !s.trim().is_empty())
    {
        chart.title_id = t.trim().to_string();
    }
    if chart.title_en.as_deref().unwrap_or("").trim().is_empty()
        && let Some(te) = kv.get("title_en").or_else(|| kv.get("judul_en")).filter(|s| !s.trim().is_empty())
    {
        chart.title_en = Some(te.trim().to_string());
    }
    if (chart.archetype.trim().is_empty() || chart.archetype == "bar")
        && let Some(tp) = kv.get("type").or_else(|| kv.get("chart_type")).or_else(|| kv.get("tipe_grafik")).filter(|s| !s.trim().is_empty())
    {
        chart.archetype = tp.trim().to_string();
    }
    if chart.title_id.is_empty() { chart.title_id = id.to_string(); }
    Ok(chart)
}

/// The category column and numeric series of a linked data sheet, or `None` when it holds none.
///
/// A DDA data sheet starts with a caption row (`Tabel 03.01`) and may hold blank or section
/// rows (`Desa`, `Kelurahan`): none is a chart row, and a non-number must not become a fake `0`.
fn chart_matrix_from_linked_table(table: &TableData) -> Option<(Vec<String>, Vec<ChartSeries>)> {
    let headers = table.stacked_leaf_headers_id();
    let mut series: Vec<ChartSeries> = headers.iter().skip(1).map(|name| ChartSeries { name: name.clone(), values: Vec::new() }).collect();
    if series.is_empty() {
        return None;
    }
    let mut rows = table.rows.iter();
    if let Some(first) = rows.clone().next()
        && first.iter().skip(1).all(|c| parse_number(c).is_none())
        && (first.first().is_none_or(|c| c.trim().is_empty()) || first.first().is_some_and(|c| c.trim().to_ascii_lowercase().starts_with("tabel")))
    {
        rows.next();
    }
    let mut categories = Vec::new();
    for row in rows {
        let Some(cat) = row.first().map(|c| c.trim()).filter(|c| !c.is_empty()) else { continue };
        let values: Vec<Option<f64>> = (0..series.len()).map(|i| row.get(i + 1).and_then(|v| parse_number(v))).collect();
        if values.iter().all(Option::is_none) {
            continue;
        }
        categories.push(cat.to_string());
        for (s, v) in series.iter_mut().zip(values) {
            if let Some(v) = v {
                s.values.push(v);
            }
        }
    }
    (!categories.is_empty() && series.iter().all(|s| s.values.len() == categories.len())).then_some((categories, series))
}

fn parse_number(raw: &str) -> Option<f64> {
    raw.trim().replace(',', ".").parse::<f64>().ok()
}

fn parse_csv_sheet(bytes: &[u8]) -> Vec<Vec<String>> {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.lines().peekable();
    let delim = if let Some(first) = lines.peek() {
        if first.contains(';') && !first.contains(',') { ';' } else { ',' }
    } else { ',' };
    text.lines().map(|line| line.split(delim).map(|s| s.trim().trim_matches('"').to_string()).collect()).collect()
}

fn collect_sheet_kv(rows: &[Vec<String>]) -> BTreeMap<String, String> {
    let mut kv = BTreeMap::new();
    for row in rows {
        if row.is_empty() { continue; }
        let key = row[0].trim().to_ascii_lowercase();
        if key.is_empty() { continue; }
        let val = row.iter().skip(1).find(|s| !s.trim().is_empty()).cloned().unwrap_or_default();
        if !val.trim().is_empty() {
            kv.entry(key).or_insert(val);
        }
    }
    kv
}

fn find_chart_linked_csv(kv: &BTreeMap<String, String>, csv_entries: &[(String, Vec<u8>)]) -> Option<Vec<u8>> {
    let keys = ["data", "table", "tabel", "data_source", "data_sheet", "sheet", "sheet_data", "sumber_data", "source_data"];
    for k in keys {
        if let Some(v) = kv.get(k) {
            let target = v.trim();
            if target.is_empty() { continue; }
            let target_norm = target.to_ascii_lowercase();
            let target_stem = clean_entry_stem(target, &[".csv"]);
            for (name, bytes) in csv_entries {
                let name_norm = name.to_ascii_lowercase();
                let stem = clean_entry_stem(name, &[".csv"]);
                if name_norm == target_norm || stem == target_norm || name_norm == target_stem.to_ascii_lowercase() || stem == target_stem {
                    return Some(bytes.clone());
                }
            }
        }
    }
    None
}
fn clean_entry_stem(raw: &str, exts: &[&str]) -> String {
    let norm = raw.replace('\\', "/");
    let mut s = norm.rsplit('/').next().unwrap_or(&norm);
    for ext in exts {
        if let Some(stripped) = s.strip_suffix(ext) {
            s = stripped;
        }
    }
    s.to_string()
}

/// An `<id>_en` rich document is the English half of the `<id>` sheet, not a sheet of its own: as a
/// sheet it mints a second narrative card whose pages land before the back cover.
fn fold_en_companions(sheets: &mut Vec<WorkbookSheet>) {
    let is_rich = |s: &WorkbookSheet| s.kind == SheetKind::RichDoc;
    let companions: Vec<(String, String)> = sheets
        .iter()
        .filter_map(|s| {
            let base = s.id.strip_suffix("_en").filter(|b| !b.is_empty())?;
            (is_rich(s) && sheets.iter().any(|b| is_rich(b) && b.id.eq_ignore_ascii_case(base))).then(|| (s.id.clone(), base.to_string()))
        })
        .collect();
    for (id, base) in companions {
        let Some(at) = sheets.iter().rposition(|s| s.id == id) else { continue };
        let Some(frag) = sheets.remove(at).doc_id else { continue };
        if let Some(b) = sheets.iter_mut().find(|b| is_rich(b) && b.id.eq_ignore_ascii_case(&base)) {
            b.doc_en.get_or_insert(frag);
        }
    }
}

fn is_chart_sheet_id(id: &str) -> bool {
    let mut chars = id.chars();
    matches!(chars.next(), Some('C' | 'c')) && chars.next().is_some_and(|c| c.is_ascii_digit())
}

fn upsert_raw(entries: &mut Vec<(String, Vec<u8>)>, key: &str, bytes: Vec<u8>) {
    if let Some(existing) = entries.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
        existing.1 = bytes;
    } else {
        entries.push((key.to_string(), bytes));
    }
}

fn format_chart_number(v: f64) -> String {
    if (v.fract()).abs() < 1e-9 { format!("{:.0}", v) } else { format!("{v:.2}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{Language, PageLayout};

    #[test]
    fn seed_for_profile_produces_unique_sheets_and_applies_to_content() {
        let wb = Workbook::seed_for_profile("bps_dda");
        assert!(wb.sheets.len() >= 4);
        assert!(wb.sheets.iter().any(|s| s.kind == SheetKind::CoverMeta));
        assert!(wb.sheets.iter().any(|s| s.kind == SheetKind::Table));
        assert!(wb.sheets.iter().any(|s| s.kind == SheetKind::Chart));
        assert!(wb.sheets.iter().any(|s| s.kind == SheetKind::RichDoc));

        let mut content = ProjectContent::default();
        wb.apply_to_project_content(&mut content);
        assert!(content.workbook.is_some());
        assert!(!content.tables.is_empty());
        assert!(!content.charts.is_empty());
        assert!(!content.fragments.is_empty());
        assert!(!content.csv.is_empty());
        assert!(!content.text.is_empty());
    }

    #[test]
    fn sync_cards_creates_and_updates_without_losing_custom_settings() {
        let mut wb = Workbook::seed_for_profile("bps_brs");
        let mut cards = Vec::new();
        let first = wb.sync_cards(&mut cards);
        assert_eq!(first.created, wb.sheets.len());
        assert_eq!(first.updated, 0);

        // Customize a card setting, update the sheet title, and re-sync.
        cards[2].settings.insert("custom_flag".into(), serde_json::Value::String("keep_me".into()));
        wb.sheets[2].title_id = "Tabel Diperbarui".into();
        let second = wb.sync_cards(&mut cards);
        assert_eq!(second.created, 0);
        assert_eq!(second.updated, wb.sheets.len());
        assert_eq!(cards[2].title, "Tabel Diperbarui");
        assert_eq!(cards[2].settings.get("custom_flag").and_then(|v| v.as_str()), Some("keep_me"));
    }

    #[test]
    fn from_project_content_hydrates_legacy_and_native_content() {
        let wb = Workbook::seed_for_profile("bps_dda");
        let mut content = ProjectContent::default();
        wb.apply_to_project_content(&mut content);
        content.workbook = None; // Force hydration from tables/charts/fragments
        let meta = PublicationMetadata {
            profile_id: "bps_dda".into(),
            layout: PageLayout::Double,
            language: Language::IdEn,
            title: "Kota Contoh Dalam Angka".into(),
            title_en: Some("Sample City in Figures".into()),
            cards: Vec::new(),
            extra: BTreeMap::new(),
        };
        let hydrated = Workbook::from_project_content(&meta, &content);
        assert!(hydrated.sheets.iter().any(|s| s.kind == SheetKind::Table));
        assert!(hydrated.sheets.iter().any(|s| s.kind == SheetKind::Chart));
        assert!(hydrated.sheets.iter().any(|s| s.kind == SheetKind::RichDoc));
    }

    /// A `CXX` chart sheet names its data in a `data` row. Read as a chart matrix instead, the
    /// definition rows (`title_en`, `file`, `data`, `type`) became categories with value 0.
    #[test]
    fn a_chart_sheet_reads_its_linked_data_sheet_not_its_definition_rows() {
        let content = ProjectContent {
            csv: vec![
                ("csv/C03_01.csv".into(), b"title,Grafik 03.01 Rasio Jenis Kelamin\ntitle_en,\nfile,\ndata,03_01L\ntype,horizontal_bar\n".to_vec()),
                ("csv/03_01L.csv".into(), b"Tabel 03.01 Lanjutan\nDesa/Kelurahan,Distribusi,Rasio\nDesa,,\nWarungbambu,8.55,133.2\nKondangjaya,17.89,105.68\nKelurahan,,\nAdiarsa Timur,9.23,95.26\n".to_vec()),
            ],
            ..Default::default()
        };
        let meta = PublicationMetadata {
            profile_id: "bps_dda".into(),
            layout: PageLayout::Double,
            language: Language::IdEn,
            title: String::new(),
            title_en: None,
            cards: Vec::new(),
            extra: BTreeMap::new(),
        };
        let wb = Workbook::from_project_content(&meta, &content);
        let chart = wb.sheets.iter().find(|s| s.id == "C03_01").and_then(|s| s.chart.as_ref()).expect("C03_01 chart sheet");
        assert_eq!(chart.categories, vec!["Warungbambu", "Kondangjaya", "Adiarsa Timur"], "categories are data rows of the linked sheet, not its caption or section rows");
        assert_eq!(chart.series.len(), 2, "one series per data column");
        assert_eq!(chart.series[1].values, vec![133.2, 105.68, 95.26]);
        assert_eq!(chart.archetype, "horizontal_bar");
        assert_eq!(chart.title_id, "Grafik 03.01 Rasio Jenis Kelamin");
    }

    /// An `<id>_en.rtf` is the English half of the `<id>` narrative. Hydrated as a sheet of its own
    /// it minted a second narrative card whose pages landed before the back cover.
    #[test]
    fn an_english_companion_folds_into_its_base_sheet_instead_of_becoming_a_sheet() {
        let rtf = |text: &str| designcraft_textimport::to_rtf("n.txt", text.as_bytes()).unwrap_or_default();
        let mut content = ProjectContent {
            text: vec![
                ("rtf/R01.rtf".into(), rtf("Kecamatan Karawang Timur")),
                ("rtf/R01_en.rtf".into(), rtf("East Karawang District")),
                ("rtf/Solo_en.rtf".into(), rtf("Standalone English")),
            ],
            ..Default::default()
        };
        let meta = PublicationMetadata {
            profile_id: "bps_dda".into(),
            layout: PageLayout::Double,
            language: Language::IdEn,
            title: String::new(),
            title_en: None,
            cards: Vec::new(),
            extra: BTreeMap::new(),
        };
        let english_of = |wb: &Workbook| wb.sheets.iter().find(|s| s.id == "R01").and_then(|s| s.doc_en.as_ref()).map(|d| d.story.text.clone());

        content.workbook = None;
        let hydrated = Workbook::from_project_content(&meta, &content);
        assert!(hydrated.sheets.iter().all(|s| s.id != "R01_en"), "R01_en must not be a sheet");
        assert!(english_of(&hydrated).is_some_and(|t| t.contains("East Karawang District")), "R01 lacks its English half");
        assert!(hydrated.sheets.iter().any(|s| s.id == "Solo_en"), "an English document with no base keeps its own sheet");

        // A package that already stored the English half as a sheet opens folded too.
        let poisoned = Workbook {
            sheets: vec![WorkbookSheet::new_rich_doc("R01".into(), "Ulasan".into()), WorkbookSheet::new_rich_doc("R01_en".into(), "Ulasan".into())],
        };
        content.workbook = Some(poisoned);
        let stored = Workbook::from_project_content(&meta, &content);
        assert!(stored.sheets.iter().all(|s| s.id != "R01_en"), "a stored R01_en sheet folds away");
        assert!(english_of(&stored).is_some(), "the stored English half moves onto R01");
    }

    #[test]
    fn starter_story_sets_heading_1_and_body_styles() {
        let story = starter_story("Kata Pengantar", "Paragraf pembuka.");
        assert_eq!(story.paras.len(), 2);
        assert_eq!(story.paras[0].style, "Heading 1");
        assert_eq!(story.paras[1].style, "Body");
    }
}
