//! Native `.pubgen` v3 document models (`NarrativeDoc`, `TableData`, `ChartData`, `FragmentDoc`).
//!
//! These replace mandatory external `.rtf` and `.xlsx` files while preserving layout fidelity
//! and keeping v1/v2 `.pubgen` containers backward-compatible.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use serde::{Deserialize, Serialize};

/// Paragraph alignment for structured narrative blocks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

/// Inline styled text run inside a [`NarrativeBlock`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextSpan {
    pub text: String,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
}

impl TextSpan {
    pub fn plain(text: impl Into<String>) -> Self {
        Self { text: text.into(), bold: false, italic: false }
    }
}

/// Block-level element in a [`NarrativeDoc`] (used for uniform `RXX` review chapters).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NarrativeBlock {
    Heading {
        level: u8,
        spans: Vec<TextSpan>,
    },
    Paragraph {
        #[serde(default)]
        align: TextAlign,
        spans: Vec<TextSpan>,
    },
    BulletList {
        items: Vec<Vec<TextSpan>>,
    },
    PageBreak,
}

/// Structured bilingual narrative document stored at `narratives/<card_id>.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NarrativeDoc {
    #[serde(default)]
    pub title_id: String,
    #[serde(default)]
    pub title_en: Option<String>,
    #[serde(default)]
    pub blocks_id: Vec<NarrativeBlock>,
    #[serde(default)]
    pub blocks_en: Vec<NarrativeBlock>,
}

/// Hierarchical column header node (up to 3 levels deep) in [`TableData`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnNode {
    pub label_id: String,
    #[serde(default)]
    pub label_en: Option<String>,
    #[serde(default)]
    pub children: Vec<ColumnNode>,
}

impl ColumnNode {
    /// Number of leaf data columns spanned by this node.
    pub fn leaf_count(&self) -> usize {
        if self.children.is_empty() {
            1
        } else {
            self.children.iter().map(ColumnNode::leaf_count).sum()
        }
    }

    /// Maximum depth of a slice of column nodes (0 when empty, 1 for flat headers).
    pub fn max_depth(nodes: &[ColumnNode]) -> usize {
        nodes.iter().map(|n| if n.children.is_empty() { 1 } else { 1 + Self::max_depth(&n.children) }).max().unwrap_or(0)
    }
}

/// Footnote, source, or note item attached to a [`TableData`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableNoteItem {
    /// E.g. `"Sumber"`, `"Catatan"`, `"Keterangan"`.
    pub kind: String,
    pub text_id: String,
    #[serde(default)]
    pub text_en: Option<String>,
}

/// Native table payload stored at `tables/<card_id>.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableData {
    #[serde(default)]
    pub title_id: String,
    #[serde(default)]
    pub title_en: Option<String>,
    #[serde(default)]
    pub header_tree: Vec<ColumnNode>,
    #[serde(default)]
    pub rows: Vec<Vec<String>>,
    #[serde(default)]
    pub footer_row_count: usize,
    #[serde(default)]
    pub notes: Vec<TableNoteItem>,
    #[serde(default)]
    pub theme_override: Option<String>,
}

impl TableData {
    /// Total number of leaf columns defined by `header_tree`.
    pub fn column_count(&self) -> usize {
        self.header_tree.iter().map(ColumnNode::leaf_count).sum()
    }

    /// Flattens each leaf column's ancestry path into `"Parent -- Child"` stacks
    /// compatible with `split_header_stacks` and legacy table builders.
    pub fn stacked_leaf_headers_id(&self) -> Vec<String> {
        let mut out = Vec::new();
        for node in &self.header_tree {
            collect_stacked_headers(node, &[], false, &mut out);
        }
        out
    }

    /// Same as [`Self::stacked_leaf_headers_id`], preferring `label_en` when present.
    pub fn stacked_leaf_headers_en(&self) -> Vec<String> {
        let mut out = Vec::new();
        for node in &self.header_tree {
            collect_stacked_headers(node, &[], true, &mut out);
        }
        out
    }

    /// Compiles this [`TableData`] into UTF-8 CSV bytes compatible with `tables.rs` and
    /// `translation_units::collect_units` (including `"Parent -- Child"` multi-level headers
    /// and trailing `Sumber`/`Catatan` note rows).
    pub fn to_csv_bytes(&self) -> Result<Vec<u8>, String> {
        let headers = self.stacked_leaf_headers_id();
        let col_count = headers.len().max(self.rows.iter().map(Vec::len).max().unwrap_or(0));
        let mut wtr = csv::Writer::from_writer(Vec::new());
        if !headers.is_empty() {
            let mut row = headers;
            row.resize(col_count, String::new());
            wtr.write_record(&row).map_err(|e| e.to_string())?;
        }
        for r in &self.rows {
            let mut padded = r.clone();
            padded.resize(col_count, String::new());
            wtr.write_record(&padded).map_err(|e| e.to_string())?;
        }
        for note in &self.notes {
            let text = note.text_id.trim();
            if text.is_empty() {
                continue;
            }
            let kind = if note.kind.trim().is_empty() { "Catatan" } else { note.kind.trim() };
            let mut note_row = vec![format!("{kind}: {text}")];
            note_row.resize(col_count.max(1), String::new());
            wtr.write_record(&note_row).map_err(|e| e.to_string())?;
        }
        wtr.into_inner().map_err(|e| e.to_string())
    }

    /// Groups contiguous top-level columns `start_idx..=end_idx` under a new parent header node.
    /// Rejects invalid ranges or groupings that would exceed 3 header levels.
    pub fn group_columns(
        &mut self,
        start_idx: usize,
        end_idx: usize,
        parent_label_id: String,
        parent_label_en: Option<String>,
    ) -> Result<(), String> {
        if start_idx >= end_idx || end_idx >= self.header_tree.len() {
            return Err("select at least two contiguous columns to group".into());
        }
        let slice = &self.header_tree[start_idx..=end_idx];
        let new_depth = 1 + ColumnNode::max_depth(slice);
        if new_depth > 3 {
            return Err("header grouping cannot exceed 3 levels".into());
        }
        let children: Vec<ColumnNode> = self.header_tree.drain(start_idx..=end_idx).collect();
        let parent = ColumnNode { label_id: parent_label_id, label_en: parent_label_en, children };
        self.header_tree.insert(start_idx, parent);
        Ok(())
    }

    /// Ungroups a top-level grouped column at `idx`, promoting its children up one level.
    pub fn ungroup_column(&mut self, idx: usize) -> Result<(), String> {
        let Some(node) = self.header_tree.get(idx) else {
            return Err("column index out of range".into());
        };
        if node.children.is_empty() {
            return Err("column is not grouped".into());
        }
        let removed = self.header_tree.remove(idx);
        for (offset, child) in removed.children.into_iter().enumerate() {
            self.header_tree.insert(idx + offset, child);
        }
        Ok(())
    }

    /// Parses tab-separated (`\t`) clipboard data (from Excel, Calc, or Google Sheets)
    /// into `TableData`, normalizing ragged rows and expanding columns as needed.
    /// When `header_tree` is empty, the first pasted row seeds the column headers.
    pub fn from_tsv_paste(&mut self, tsv: &str) {
        let parsed = parse_tsv_grid(tsv);
        if parsed.is_empty() {
            return;
        }
        let max_cols = parsed.iter().map(Vec::len).max().unwrap_or(0);
        if max_cols == 0 {
            return;
        }
        let mut iter = parsed.into_iter();
        if self.header_tree.is_empty()
            && let Some(first) = iter.next()
        {
            for idx in 0..max_cols {
                let label = first.get(idx).cloned().unwrap_or_default();
                self.header_tree.push(ColumnNode { label_id: label, label_en: None, children: Vec::new() });
            }
        } else {
            while self.column_count() < max_cols {
                let next_idx = self.column_count() + 1;
                self.header_tree.push(ColumnNode { label_id: format!("Kolom {next_idx}"), label_en: None, children: Vec::new() });
            }
        }
        let target_cols = self.column_count().max(max_cols);
        for mut row in iter {
            row.resize(target_cols, String::new());
            self.rows.push(row);
        }
        for row in &mut self.rows {
            row.resize(target_cols, String::new());
        }
    }
}

/// Parses tab-separated clipboard text into rows of trimmed cell strings.
pub fn parse_tsv_grid(tsv: &str) -> Vec<Vec<String>> {
    tsv.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.split('\t').map(|cell| cell.trim().to_string()).collect())
        .collect()
}

impl TableData {
    /// Imports CSV bytes (comma- or semicolon-delimited) into a [`TableData`], splitting
    /// `"Parent -- Child"` stacked headers back into a [`ColumnNode`] tree.
    pub fn from_csv_bytes(bytes: &[u8]) -> Result<Self, String> {
        let text = String::from_utf8_lossy(bytes);
        let first_line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
        let delim = if first_line.matches(';').count() > first_line.matches(',').count() { b';' } else { b',' };
        let mut rdr = csv::ReaderBuilder::new().delimiter(delim).flexible(true).has_headers(false).from_reader(bytes);
        let mut raw_rows: Vec<Vec<String>> = Vec::new();
        for rec in rdr.records() {
            let rec = rec.map_err(|e| e.to_string())?;
            raw_rows.push(rec.iter().map(|s| s.trim().to_string()).collect());
        }
        if raw_rows.is_empty() {
            return Err("CSV is empty".into());
        }
        let max_cols = raw_rows.iter().map(Vec::len).max().unwrap_or(0);
        let mut iter = raw_rows.into_iter();
        let headers = iter.next().unwrap_or_default();
        let mut table = Self::default();
        for idx in 0..max_cols {
            let h = headers.get(idx).cloned().unwrap_or_default();
            table.header_tree.push(ColumnNode { label_id: h, label_en: None, children: Vec::new() });
        }
        for mut row in iter {
            row.resize(max_cols, String::new());
            table.rows.push(row);
        }
        Ok(table)
    }

    /// Parses a BPS WebAPI-style JSON table payload (`vervar`, `turvar`/`tahun`, `datacontent`)
    /// into a [`TableData`], returning an explicit error if the payload lacks table fields.
    pub fn from_bps_webapi_json(json_str: &str) -> Result<Self, String> {
        let val: serde_json::Value = serde_json::from_str(json_str).map_err(|e| format!("invalid JSON: {e}"))?;
        let vervar = val.get("vervar").and_then(|v| v.as_array()).ok_or_else(|| "missing 'vervar' array in BPS WebAPI JSON".to_string())?;
        let tahun = val.get("tahun").and_then(|v| v.as_array()).ok_or_else(|| "missing 'tahun' array in BPS WebAPI JSON".to_string())?;
        let datacontent = val.get("datacontent").and_then(|v| v.as_object()).ok_or_else(|| "missing 'datacontent' object".to_string())?;
        let var_label = val
            .get("var")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            .and_then(|o| o.get("label"))
            .and_then(|s| s.as_str())
            .unwrap_or("Indikator")
            .to_string();

        let mut header_tree = vec![ColumnNode { label_id: "Kategori".into(), label_en: Some("Category".into()), children: vec![] }];
        let mut year_codes: Vec<String> = Vec::new();
        for y in tahun {
            let code = y.get("val").map(|v| v.to_string().trim_matches('"').to_string()).unwrap_or_default();
            let label = y.get("label").and_then(|s| s.as_str()).unwrap_or(&code).to_string();
            year_codes.push(code);
            header_tree.push(ColumnNode { label_id: label, label_en: None, children: vec![] });
        }

        let mut rows = Vec::new();
        for row_item in vervar {
            let v_code = row_item.get("val").map(|v| v.to_string().trim_matches('"').to_string()).unwrap_or_default();
            let v_label = row_item.get("label").and_then(|s| s.as_str()).unwrap_or(&v_code).to_string();
            let mut row = vec![v_label];
            for y_code in &year_codes {
                let cell = datacontent
                    .iter()
                    .find(|(k, _)| k.starts_with(&v_code) && k.ends_with(y_code))
                    .map(|(_, v)| v.to_string().trim_matches('"').to_string())
                    .unwrap_or_else(|| "-".into());
                row.push(cell);
            }
            rows.push(row);
        }

        Ok(Self {
            title_id: var_label,
            title_en: None,
            header_tree,
            rows,
            footer_row_count: 0,
            notes: vec![TableNoteItem { kind: "Sumber".into(), text_id: "BPS WebAPI".into(), text_en: None }],
            theme_override: None,
        })
    }
}

impl ChartData {
    /// Imports CSV bytes (first column = categories, remaining columns = numeric series).
    pub fn from_csv_bytes(bytes: &[u8]) -> Result<Self, String> {
        let table = TableData::from_csv_bytes(bytes)?;
        if table.column_count() < 2 {
            return Err("chart CSV needs at least 2 columns (category + 1 series)".into());
        }
        let headers = table.stacked_leaf_headers_id();
        let mut categories = Vec::new();
        let mut series: Vec<ChartSeries> = headers.iter().skip(1).map(|name| ChartSeries { name: name.clone(), values: Vec::new() }).collect();
        for row in &table.rows {
            categories.push(row.first().cloned().unwrap_or_default());
            for (idx, s) in series.iter_mut().enumerate() {
                let raw = row.get(idx + 1).map(|v| v.replace(',', ".")).unwrap_or_default();
                s.values.push(raw.parse::<f64>().unwrap_or(0.0));
            }
        }
        Ok(Self { archetype: "bar".into(), categories, series, ..Self::default() })
    }
}

fn collect_stacked_headers(node: &ColumnNode, prefix: &[&str], use_en: bool, out: &mut Vec<String>) {
    let label = if use_en { node.label_en.as_deref().unwrap_or(&node.label_id) } else { node.label_id.as_str() };
    let mut path = prefix.to_vec();
    path.push(label);
    if node.children.is_empty() {
        out.push(path.join(" -- "));
    } else {
        for child in &node.children {
            collect_stacked_headers(child, &path, use_en, out);
        }
    }
}

/// Named numeric series inside [`ChartData`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChartSeries {
    pub name: String,
    #[serde(default)]
    pub values: Vec<f64>,
}

/// Native chart / map payload stored at `charts/<card_id>.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChartData {
    #[serde(default)]
    pub archetype: String,
    #[serde(default)]
    pub title_id: String,
    #[serde(default)]
    pub title_en: Option<String>,
    #[serde(default)]
    pub subtitle_id: Option<String>,
    #[serde(default)]
    pub subtitle_en: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub series: Vec<ChartSeries>,
    #[serde(default)]
    pub map_geojson_id: Option<String>,
}

/// Native DesignCraft story fragment stored at `fragments/<card_id>.json`.
///
/// Preserves mixed alignments, explicit page breaks, character formatting, and embedded
/// image asset references for custom front-matter (`AXX`, `BXX`, `GXX`) pages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FragmentDoc {
    pub story: designcraft_doc::Story,
    /// Relative keys under `assets/` inside the `.pubgen` archive.
    #[serde(default)]
    pub assets: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translation::TranslationMemory;
    use crate::translation_units::{UnitRole, collect_units};
    use crate::workspace::{CardKind, CardScope, Glossary, Language, PUBGEN_FORMAT_VERSION, PageLayout, ProjectManifest, PublicationCard, PublicationMetadata};
    use crate::workspace_validation::WorkspaceDraft;
    use std::collections::BTreeMap;

    #[test]
    fn table_data_group_headers_translate_bilingually() {
        let mut table = TableData {
            title_id: "Penduduk".into(),
            title_en: Some("Population".into()),
            header_tree: vec![
                ColumnNode { label_id: "Kecamatan".into(), label_en: Some("Subdistrict".into()), children: vec![] },
                ColumnNode { label_id: "Laki-laki".into(), label_en: Some("Male".into()), children: vec![] },
                ColumnNode { label_id: "Perempuan".into(), label_en: Some("Female".into()), children: vec![] },
            ],
            rows: vec![vec!["Karawang".into(), "100".into(), "102".into()]],
            footer_row_count: 0,
            notes: vec![TableNoteItem { kind: "Sumber".into(), text_id: "BPS Karawang".into(), text_en: None }],
            theme_override: None,
        };
        table.group_columns(1, 2, "Penduduk".into(), Some("Population".into())).expect("group columns");
        assert_eq!(ColumnNode::max_depth(&table.header_tree), 2);
        assert_eq!(table.stacked_leaf_headers_id(), vec!["Kecamatan", "Penduduk -- Laki-laki", "Penduduk -- Perempuan"]);

        let csv_bytes = table.to_csv_bytes().expect("to_csv_bytes");
        let draft = WorkspaceDraft {
            manifest: ProjectManifest { format_version: PUBGEN_FORMAT_VERSION, name: "T".into(), template: false, slots: vec![] },
            metadata: PublicationMetadata {
                profile_id: "bps_dda".into(),
                layout: PageLayout::Double,
                language: Language::IdEn,
                title: "T".into(),
                title_en: None,
                cards: vec![PublicationCard {
                    id: "t01".into(),
                    kind: CardKind::Table,
                    scope: CardScope::NewPage,
                    source: Some("csv/t01.csv".into()),
                    card_source: None,
                    title: "Jumlah Penduduk".into(),
                    settings: BTreeMap::new(),
                }],
                extra: BTreeMap::new(),
            },
            glossary: Glossary::default(),
            tm: TranslationMemory::default(),
            csv: vec![("csv/t01.csv".into(), csv_bytes)],
            text: Vec::new(),
            assets: Vec::new(),
            warnings: Vec::new(),
        };
        let units = collect_units(&draft);
        let headers: Vec<&str> = units.iter().filter(|u| u.role == UnitRole::TableHeader).map(|u| u.text.as_str()).collect();
        assert!(headers.contains(&"Penduduk"), "parent header collected: {headers:?}");
        assert!(headers.contains(&"Laki-laki"), "child header collected: {headers:?}");
        assert!(headers.contains(&"Perempuan"), "child header collected: {headers:?}");

        table.ungroup_column(1).expect("ungroup");
        assert_eq!(ColumnNode::max_depth(&table.header_tree), 1);
        assert_eq!(table.header_tree.len(), 3);
    }

    #[test]
    fn table_data_from_tsv_paste_handles_ragged_rows() {
        let mut table = TableData::default();
        table.from_tsv_paste("Kecamatan\tLaki-laki\tPerempuan\nKarawang\t100\nKlari\t200\t210\t999");
        assert_eq!(table.column_count(), 4);
        assert_eq!(table.rows.len(), 2);
        assert_eq!(table.rows[0], vec!["Karawang", "100", "", ""]);
        assert_eq!(table.rows[1], vec!["Klari", "200", "210", "999"]);
    }

    #[test]
    fn table_and_chart_import_from_csv_and_bps_webapi_json() {
        let csv = b"Tahun;Pria;Wanita\n2024;100;105\n2025;110;115\n";
        let tbl = TableData::from_csv_bytes(csv).expect("csv table");
        assert_eq!(tbl.column_count(), 3);
        assert_eq!(tbl.rows.len(), 2);

        let chart = ChartData::from_csv_bytes(csv).expect("csv chart");
        assert_eq!(chart.categories, vec!["2024", "2025"]);
        assert_eq!(chart.series.len(), 2);
        assert_eq!(chart.series[0].values, vec![100.0, 110.0]);

        let api_json = r#"{
            "var": [{"val": 1, "label": "Jumlah Penduduk"}],
            "vervar": [{"val": 3215, "label": "Karawang"}],
            "tahun": [{"val": 124, "label": "2024"}],
            "datacontent": {"321510124": 2500000}
        }"#;
        let api_tbl = TableData::from_bps_webapi_json(api_json).expect("webapi table");
        assert_eq!(api_tbl.title_id, "Jumlah Penduduk");
        assert_eq!(api_tbl.rows, vec![vec!["Karawang", "2500000"]]);
    }
}
