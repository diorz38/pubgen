//! Structured compile and diagnostic report contracts.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompileReport {
    pub status: String,
    #[serde(rename = "compilerVersion")]
    pub compiler_version: String,
    #[serde(rename = "designcraftVersion")]
    pub designcraft_version: String,
    pub pages: usize,
    #[serde(default)]
    pub chapters: Vec<ChapterReport>,
    pub outputs: OutputArtifacts,
    #[serde(rename = "elapsedMs")]
    pub elapsed_ms: u64,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub errors: Vec<String>,
    #[serde(default)]
    pub diagnostics: Vec<DiagnosticItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChapterReport {
    pub chapter: u32,
    pub title: String,
    pub pages: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OutputArtifacts {
    #[serde(default)]
    pub document: Option<String>,
    #[serde(default)]
    pub pdf: Option<String>,
    /// The reflowable EPUB, when the build was asked for one (roadmap M5 W5.3).
    #[serde(default)]
    pub epub: Option<String>,
    /// The self-contained HTML page, when the build was asked for one (roadmap M5 W5.4).
    #[serde(default)]
    pub html: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticItem {
    pub severity: DiagnosticSeverity,
    pub stage: String,
    pub message: String,
    /// Stable machine-readable id (`input.missing`, `engine.chart`, `preflight.error`, …): the
    /// report's contract, so a script can tell a fault from a limitation without reading prose.
    #[serde(default)]
    pub code: String,
    /// The card this finding is about, when it is about one card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
}

impl DiagnosticItem {
    /// True for content the project could not supply: the publication is incomplete, so no PDF that
    /// looks finished may be handed out.
    pub fn blocks_export(&self) -> bool {
        self.code.starts_with("input.")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}
