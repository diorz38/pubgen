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
