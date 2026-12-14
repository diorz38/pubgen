//! Publication compiler: one `pubgen_project.json` manifest compiles a whole publication —
//! covers, front matter, chapters, global lists, running headers and back cover — into one
//! `.designcraft` document (and optionally a PDF).
//!
//! Manifest paths resolve against the manifest's own folder. Nothing here mutates a document
//! until the plan validates; saving is the second-to-last step, so a failed compile never
//! replaces a previous build.

mod dialog;
mod job;
mod project_io;
#[cfg(test)]
mod tests;

pub(crate) use dialog::{COVER_STYLES, NewProjectDialog, compile_card_ui};
pub(crate) use job::{CompileJob, page_is_empty};
pub(crate) use project_io::{
    compile_project, export_xlsx, import_xlsx, new_project, open_project, poll_compile_job, rebuild_project_tocs, save_package_as, save_project,
    save_project_as, save_pubgen_package_to, workspace_to_opened_project,
};

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::PubgenState;

/// A publication at most this big; the engine's book batch allows 4096, a publication does not.
pub(super) const MAX_CHAPTERS: usize = 64;
pub(super) const MAX_TITLE_CHARS: usize = 512;
pub(super) const MAX_PATH_CHARS: usize = 4096;
/// Upper bound on the page plan a compile writes back into the manifest.
pub(super) const MAX_PAGE_PLAN: usize = 4096;

pub(super) const DEFAULT_MARGIN_TOP_MM: f64 = 20.20;
pub(super) const DEFAULT_MARGIN_BOTTOM_MM: f64 = 20.0;
pub(super) const DEFAULT_MARGIN_INSIDE_MM: f64 = 19.0;
pub(super) const DEFAULT_MARGIN_OUTSIDE_MM: f64 = 15.0;
pub(super) const DEFAULT_BLEED_MM: f64 = 3.0;

/// Which pages a header/footer preset covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeaderScope {
    Body,
    All,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct ProjectManifest {
    pub version: u32,
    pub publication_title: String,
    pub bilingual: bool,
    #[serde(default)]
    pub profile: Option<String>,
    pub output: OutputSpec,
    pub document: DocumentSpec,
    pub cover: CoverSpec,
    pub front_matter: FrontMatterSpec,
    pub chapters: Vec<ChapterSpec>,
    pub pagination: PaginationSpec,
    pub toc: TocSpec,
    pub header_footer: HeaderFooterSpec,
    pub build: BuildSpec,
    /// Version 2: the full profile the publication was built with, including custom profiles
    /// that are not installed. Absent in version 1 files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_data: Option<super::profiles::PubgenProfile>,
    /// Version 2: the panel settings the pages were generated with. Absent in version 1 files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generate_settings: Option<GenerateSettings>,
    /// Version 2: what produced every page of the compiled document, written after a compile.
    /// Absent until the first compile.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub page_plan: Vec<PagePlanEntry>,
}

impl Default for ProjectManifest {
    fn default() -> Self {
        Self {
            version: 1,
            publication_title: String::new(),
            bilingual: false,
            profile: None,
            output: OutputSpec::default(),
            document: DocumentSpec::default(),
            cover: CoverSpec::default(),
            front_matter: FrontMatterSpec::default(),
            chapters: Vec::new(),
            pagination: PaginationSpec::default(),
            toc: TocSpec::default(),
            header_footer: HeaderFooterSpec::default(),
            build: BuildSpec::default(),
            profile_data: None,
            generate_settings: None,
            page_plan: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct OutputSpec {
    /// Compiled document path; empty = `<manifest stem>.designcraft` beside the manifest.
    pub document: String,
    /// PDF path when `build.export_pdf`; empty = the document path with `.pdf`.
    pub pdf: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct DocumentSpec {
    pub preset: String,
    pub facing_pages: bool,
    pub bleed_mm: f64,
    pub margins_mm: MarginSpec,
}

impl Default for DocumentSpec {
    fn default() -> Self {
        Self { preset: "A4".into(), facing_pages: true, bleed_mm: DEFAULT_BLEED_MM, margins_mm: MarginSpec::default() }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct MarginSpec {
    pub top: f64,
    pub bottom: f64,
    pub inside: f64,
    pub outside: f64,
}

impl Default for MarginSpec {
    fn default() -> Self {
        Self { top: DEFAULT_MARGIN_TOP_MM, bottom: DEFAULT_MARGIN_BOTTOM_MM, inside: DEFAULT_MARGIN_INSIDE_MM, outside: DEFAULT_MARGIN_OUTSIDE_MM }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct CoverSpec {
    /// Workbook carrying the `COVER` sheet; empty = the first chapter workbook with one.
    pub source: String,
    pub style: usize,
    pub theme_preset: usize,
    pub include_inside: bool,
    pub include_back: bool,
}

impl Default for CoverSpec {
    fn default() -> Self {
        Self { source: String::new(), style: 0, theme_preset: 0, include_inside: true, include_back: true }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct FrontMatterSpec {
    /// Dedicated front-matter workbook; empty = the leading narrative rows of chapter 1.
    pub workbook: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct ChapterSpec {
    pub chapter: u32,
    pub path: String,
    pub title: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct PaginationSpec {
    pub front_matter_format: String,
    pub body_format: String,
    pub restart_at_body: bool,
}

impl Default for PaginationSpec {
    fn default() -> Self {
        Self { front_matter_format: "lowerRoman".into(), body_format: "arabic".into(), restart_at_body: true }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct TocSpec {
    /// `afterFrontMatter` or `end`.
    pub placement: String,
    /// Any of `contents`, `tables`, `charts`, in generation order.
    pub lists: Vec<String>,
    pub title_bilingual: bool,
    pub hanging_indent: bool,
}

impl Default for TocSpec {
    fn default() -> Self {
        Self {
            placement: "afterFrontMatter".into(),
            lists: vec!["contents".into(), "tables".into(), "charts".into()],
            title_bilingual: true,
            hanging_indent: true,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct HeaderFooterSpec {
    pub preset: String,
    pub scope: String,
}

impl Default for HeaderFooterSpec {
    fn default() -> Self {
        Self { preset: "book".into(), scope: "body".into() }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct BuildSpec {
    pub keep_intermediate: bool,
    pub export_pdf: bool,
}

impl Default for BuildSpec {
    fn default() -> Self {
        Self { keep_intermediate: true, export_pdf: false }
    }
}

fn default_true() -> bool {
    true
}

/// The panel settings that steer page generation, embedded in a version 2 manifest so a compile
/// reproduces the publication exactly. Save captures the live panel state; when the block is
/// present it has the final word on these fields (a partial block means the panel defaults for
/// the rest). `profileData` still supplies geometry, sheet routing and structure.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct GenerateSettings {
    // Card 1: catalog columns and page-preset options.
    pub type_col: usize,
    pub num_col: usize,
    pub title_col: usize,
    pub file_col: usize,
    pub template_col: usize,
    pub title_en_col: usize,
    pub file_en_col: usize,
    pub template_path: String,
    pub preset: usize,
    pub toc_prefix: bool,
    #[serde(default = "default_true")]
    pub auto_insert_tables: bool,
    pub delim: String,
    // Card 2: table styling.
    pub table_style: usize,
    pub color_theme: usize,
    pub theme_override: Option<String>,
    pub placement: usize,
    #[serde(default = "default_true")]
    pub first_row_header: bool,
    #[serde(default = "default_true")]
    pub col_numbers: bool,
    #[serde(default = "default_true")]
    pub table_footer: bool,
    #[serde(default = "default_true")]
    pub row_conditions: bool,
    // Header and footer.
    pub hf_style: String,
    pub hf_sided: usize,
    pub hf_header_offset: f64,
    pub hf_footer_offset: f64,
    pub hf_header_single: String,
    pub hf_header_left: String,
    pub hf_header_right: String,
    pub hf_footer_single: String,
    pub hf_footer_left: String,
    pub hf_footer_right: String,
    pub hf_header_rule: bool,
    pub hf_header_rule_weight: f64,
    pub hf_footer_rule: bool,
    pub hf_footer_rule_weight: f64,
    pub hf_accent_bar: bool,
    pub hf_accent_bar_height: f64,
    pub hf_accent_bar_bleed: bool,
    pub hf_color_primary: String,
    pub hf_color_accent: String,
    pub hf_color_dark: String,
    pub hf_color_rule: String,
    pub hf_color_text: String,
    // Cover texts and colors the panel holds beyond the manifest's cover block.
    pub cover_title2: String,
    pub cover_title_en: String,
    pub cover_year: String,
    pub cover_volume: String,
    pub cover_catalogue: String,
    pub cover_code_type: usize,
    pub cover_code_num: String,
    pub cover_color_primary: String,
    pub cover_color_accent: String,
    pub cover_color_dark: String,
    pub cover_image_skyline: String,
    // Contents lists.
    pub toc_style: String,
    pub toc_layout_style: usize,
    // Language and terminology.
    pub locale: String,
    pub doc_language: String,
    pub glossary_path: String,
}

impl Default for GenerateSettings {
    fn default() -> Self {
        let st = PubgenState::default();
        Self::from_state(&st, "")
    }
}

impl GenerateSettings {
    /// Capture the panel state that a compile would use, with the glossary override from prefs.
    pub(crate) fn from_state(st: &PubgenState, glossary_path: &str) -> Self {
        Self {
            type_col: st.card1_type_col,
            num_col: st.card1_num_col,
            title_col: st.card1_title_col,
            file_col: st.card1_file_col,
            template_col: st.card1_template_col,
            title_en_col: st.card1_title_en_col,
            file_en_col: st.card1_file_en_col,
            template_path: st.card1_template_path.trim().to_string(),
            preset: st.card1_preset,
            toc_prefix: st.card1_toc_prefix,
            auto_insert_tables: st.card1_auto_insert_tables,
            delim: st.card1_delim.map(|c| c.to_string()).unwrap_or_default(),
            table_style: st.card2_style,
            color_theme: st.card2_color_theme,
            theme_override: st.card2_theme_override.clone(),
            placement: st.card2_placement,
            first_row_header: st.card2_first_row_header,
            col_numbers: st.card2_col_numbers,
            table_footer: st.card2_table_footer,
            row_conditions: st.card2_row_conditions,
            hf_style: st.hf_style.clone(),
            hf_sided: st.hf_sided,
            hf_header_offset: st.hf_header_offset,
            hf_footer_offset: st.hf_footer_offset,
            hf_header_single: st.hf_header_single.clone(),
            hf_header_left: st.hf_header_left.clone(),
            hf_header_right: st.hf_header_right.clone(),
            hf_footer_single: st.hf_footer_single.clone(),
            hf_footer_left: st.hf_footer_left.clone(),
            hf_footer_right: st.hf_footer_right.clone(),
            hf_header_rule: st.hf_header_rule,
            hf_header_rule_weight: st.hf_header_rule_weight,
            hf_footer_rule: st.hf_footer_rule,
            hf_footer_rule_weight: st.hf_footer_rule_weight,
            hf_accent_bar: st.hf_top_accent_bar,
            hf_accent_bar_height: st.hf_top_accent_bar_height,
            hf_accent_bar_bleed: st.hf_top_accent_bar_bleed,
            hf_color_primary: st.hf_color_primary.clone(),
            hf_color_accent: st.hf_color_accent.clone(),
            hf_color_dark: st.hf_color_dark.clone(),
            hf_color_rule: st.hf_color_rule.clone(),
            hf_color_text: st.hf_color_text.clone(),
            cover_title2: st.cover_title2.clone(),
            cover_title_en: st.cover_title_en.clone(),
            cover_year: st.cover_year.clone(),
            cover_volume: st.cover_volume.clone(),
            cover_catalogue: st.cover_catalogue.clone(),
            cover_code_type: st.cover_code_type,
            cover_code_num: st.cover_code_num.clone(),
            cover_color_primary: st.cover_color_primary.clone(),
            cover_color_accent: st.cover_color_accent.clone(),
            cover_color_dark: st.cover_color_dark.clone(),
            cover_image_skyline: st.cover_image_skyline.trim().to_string(),
            toc_style: st.toc_style.clone(),
            toc_layout_style: st.toc_layout_style,
            locale: st.locale.as_str().to_string(),
            doc_language: st.doc_language.clone(),
            glossary_path: glossary_path.trim().to_string(),
        }
    }

    /// Overlay these settings on the compile's base panel state.
    pub(crate) fn apply_to(&self, st: &mut PubgenState) {
        st.card1_type_col = self.type_col;
        st.card1_num_col = self.num_col;
        st.card1_title_col = self.title_col;
        st.card1_file_col = self.file_col;
        st.card1_template_col = self.template_col;
        st.card1_title_en_col = self.title_en_col;
        st.card1_file_en_col = self.file_en_col;
        st.card1_template_path = self.template_path.clone();
        st.card1_preset = self.preset;
        st.card1_toc_prefix = self.toc_prefix;
        st.card1_auto_insert_tables = self.auto_insert_tables;
        st.card1_delim = self.delim.trim().chars().next();
        st.card2_style = self.table_style;
        st.card2_color_theme = self.color_theme;
        st.card2_theme_override = self.theme_override.clone();
        st.card2_placement = self.placement;
        st.card2_first_row_header = self.first_row_header;
        st.card2_col_numbers = self.col_numbers;
        st.card2_table_footer = self.table_footer;
        st.card2_row_conditions = self.row_conditions;
        st.hf_style = self.hf_style.clone();
        st.hf_sided = self.hf_sided;
        st.hf_header_offset = self.hf_header_offset;
        st.hf_footer_offset = self.hf_footer_offset;
        st.hf_header_single = self.hf_header_single.clone();
        st.hf_header_left = self.hf_header_left.clone();
        st.hf_header_right = self.hf_header_right.clone();
        st.hf_footer_single = self.hf_footer_single.clone();
        st.hf_footer_left = self.hf_footer_left.clone();
        st.hf_footer_right = self.hf_footer_right.clone();
        st.hf_header_rule = self.hf_header_rule;
        st.hf_header_rule_weight = self.hf_header_rule_weight;
        st.hf_footer_rule = self.hf_footer_rule;
        st.hf_footer_rule_weight = self.hf_footer_rule_weight;
        st.hf_top_accent_bar = self.hf_accent_bar;
        st.hf_top_accent_bar_height = self.hf_accent_bar_height;
        st.hf_top_accent_bar_bleed = self.hf_accent_bar_bleed;
        st.hf_color_primary = self.hf_color_primary.clone();
        st.hf_color_accent = self.hf_color_accent.clone();
        st.hf_color_dark = self.hf_color_dark.clone();
        st.hf_color_rule = self.hf_color_rule.clone();
        st.hf_color_text = self.hf_color_text.clone();
        st.cover_title2 = self.cover_title2.clone();
        st.cover_title_en = self.cover_title_en.clone();
        st.cover_year = self.cover_year.clone();
        st.cover_volume = self.cover_volume.clone();
        st.cover_catalogue = self.cover_catalogue.clone();
        st.cover_code_type = self.cover_code_type;
        st.cover_code_num = self.cover_code_num.clone();
        st.cover_color_primary = self.cover_color_primary.clone();
        st.cover_color_accent = self.cover_color_accent.clone();
        st.cover_color_dark = self.cover_color_dark.clone();
        st.cover_image_skyline = self.cover_image_skyline.clone();
        st.toc_style = self.toc_style.clone();
        st.toc_layout_style = self.toc_layout_style;
        st.locale = if self.locale.eq_ignore_ascii_case("en") { super::locale::Locale::En } else { super::locale::Locale::Id };
        st.doc_language = self.doc_language.clone();
    }
}

/// One page of the compiled document: what it is and what produced it. Written by a finished
/// compile into the manifest, so the file answers "what is on page N and how was it made".
fn is_zero_u32(val: &u32) -> bool {
    *val == 0
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
#[derive(Default)]
pub(crate) struct PagePlanEntry {
    /// 1-based page number; 0 = the row produced no page.
    pub page: usize,
    /// `frontCover`, `insideCover`, `frontMatter`, `toc`, `divider`, `table`, `chart`,
    /// `narrative`, `blank`, `backCover` or `content`.
    pub kind: String,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub chapter: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub number: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// The contents list a `toc` page belongs to.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub list: String,
    /// The chapter or front-matter workbook the page comes from, relative to the manifest.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// The catalog row's data file (table CSV, image) when it has one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file: String,
}

/// The profile a manifest builds with: the embedded version 2 definition when present, else the
/// named built-in. Version 1 manifests resolve exactly as before.
pub(super) fn effective_profile(manifest: &ProjectManifest) -> Option<super::profiles::PubgenProfile> {
    manifest.profile_data.clone().or_else(|| manifest.profile.as_deref().map(super::profiles::ProfileManager::get_profile))
}

/// Where a chapter's pages come from. The manifest accepts workbooks only; catalogs exist so the
/// pipeline can be tested without binary XLSX fixtures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ChapterSource {
    Workbook(PathBuf),
    /// Pre-converted CSVs, for tests and tools; the manifest itself names workbooks only.
    #[cfg_attr(not(test), allow(dead_code))]
    Catalog {
        catalog: PathBuf,
        tables: Vec<PathBuf>,
    },
}

impl ChapterSource {
    fn workbook(&self) -> &Path {
        match self {
            Self::Workbook(path) => path,
            Self::Catalog { catalog, .. } => catalog,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ChapterPlan {
    pub chapter: u32,
    pub title: String,
    pub source: ChapterSource,
}

impl ChapterPlan {
    pub(crate) fn label(&self) -> String {
        if self.title.trim().is_empty() { self.source.workbook().display().to_string() } else { self.title.clone() }
    }
}

/// One unit of work; the job shows it and the pipeline dispatches on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CompileStep {
    NewDocument,
    MasterSetup,
    FrontCover,
    InsideCover,
    NormalizeSeedPage,
    FrontMatter,
    TocPlaceholders,
    Chapter(usize),
    BackCover,
    TocFinalize,
    Sections,
    RunningHeaders,
    SaveDocument,
    ExportPdf,
}

impl CompileStep {
    pub(crate) fn label(&self, plan: &CompilePlan) -> String {
        match self {
            Self::NewDocument => "New document".into(),
            Self::MasterSetup => "Master pages".into(),
            Self::FrontCover => "Front cover".into(),
            Self::InsideCover => "Inside cover".into(),
            Self::NormalizeSeedPage => "Normalize pages".into(),
            Self::FrontMatter => "Front matter".into(),
            Self::TocPlaceholders => "List placeholders".into(),
            Self::Chapter(i) => {
                plan.chapters.get(*i).map_or_else(|| format!("Chapter {}", i + 1), |c| format!("Chapter {} — {}", c.chapter, c.label()))
            }
            Self::BackCover => "Back cover".into(),
            Self::TocFinalize => "Contents lists".into(),
            Self::Sections => "Page numbering".into(),
            Self::RunningHeaders => "Running headers".into(),
            Self::SaveDocument => "Save".into(),
            Self::ExportPdf => "Export PDF".into(),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CompilePlan {
    pub manifest: ProjectManifest,
    pub manifest_path: PathBuf,
    pub output_document: PathBuf,
    pub output_pdf: Option<PathBuf>,
    pub chapters: Vec<ChapterPlan>,
    pub warnings: Vec<String>,
}

impl CompilePlan {
    /// Read and validate a manifest.
    pub(crate) fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let manifest: ProjectManifest = serde_json::from_str(&text).map_err(|e| format!("{}: not a publication manifest: {e}", path.display()))?;
        Self::from_manifest(path, manifest)
    }

    /// Validate a parsed manifest and resolve every path against its folder.
    pub(crate) fn from_manifest(manifest_path: &Path, manifest: ProjectManifest) -> Result<Self, String> {
        let dir = manifest_path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
        let mut warnings = Vec::new();

        let mut manifest = manifest;
        if let Some(prof) = effective_profile(&manifest)
            && (manifest.document.margins_mm.top - DEFAULT_MARGIN_TOP_MM).abs() < 1e-4
            && (manifest.document.margins_mm.bottom - DEFAULT_MARGIN_BOTTOM_MM).abs() < 1e-4
        {
            manifest.document.margins_mm = MarginSpec {
                top: prof.geometry.margins_mm.top,
                bottom: prof.geometry.margins_mm.bottom,
                inside: prof.geometry.margins_mm.inside,
                outside: prof.geometry.margins_mm.outside,
            };
            manifest.document.facing_pages = prof.geometry.facing_pages;
        }
        let chapters = plan_chapters(dir, &manifest, &mut warnings)?;
        let output_document = output_path(dir, manifest_path, &manifest, &mut warnings)?;
        let output_pdf = if manifest.build.export_pdf { Some(pdf_path(dir, &manifest, &output_document)?) } else { None };
        validate_lists(&manifest)?;
        validate_numbering(&manifest)?;

        if manifest.publication_title.chars().count() > MAX_TITLE_CHARS {
            return Err(format!("publicationTitle: at most {MAX_TITLE_CHARS} characters"));
        }
        if manifest.cover.source.chars().count() > MAX_PATH_CHARS {
            return Err("cover.source: path too long".into());
        }
        if manifest.cover.source.trim().is_empty() {
            warnings.push("cover.source is empty: the first chapter workbook with a COVER sheet supplies the cover".into());
        }

        Ok(Self { manifest, manifest_path: manifest_path.to_path_buf(), output_document, output_pdf, chapters, warnings })
    }

    /// The ordered pipeline for this plan.
    pub(crate) fn steps(&self) -> Vec<CompileStep> {
        let prof = effective_profile(&self.manifest);
        let include_inside = prof.as_ref().map(|p| p.structure.include_inside_cover).unwrap_or(true) && self.manifest.cover.include_inside;
        let include_back = prof.as_ref().map(|p| p.structure.include_back_cover).unwrap_or(true) && self.manifest.cover.include_back;

        let mut steps = vec![CompileStep::NewDocument, CompileStep::MasterSetup, CompileStep::FrontCover];
        if include_inside {
            steps.push(CompileStep::InsideCover);
        }
        steps.push(CompileStep::NormalizeSeedPage);
        // Without a dedicated workbook the first chapter supplies the leading narrative rows; the
        // step is planned anyway and discovers them at compile time.
        steps.push(CompileStep::FrontMatter);
        let is_brs = prof.as_ref().is_some_and(|p| p.id == "bps_brs");
        let toc_at_end = self.manifest.toc.placement == "end";
        if !is_brs && !toc_at_end && !self.manifest.toc.lists.is_empty() {
            steps.push(CompileStep::TocPlaceholders);
        }
        steps.extend((0..self.chapters.len()).map(CompileStep::Chapter));
        if !is_brs && toc_at_end && !self.manifest.toc.lists.is_empty() {
            steps.push(CompileStep::TocPlaceholders);
        }
        if include_back {
            steps.push(CompileStep::BackCover);
        }
        if !is_brs && !self.manifest.toc.lists.is_empty() {
            steps.push(CompileStep::TocFinalize);
        }
        steps.extend([CompileStep::Sections, CompileStep::RunningHeaders, CompileStep::SaveDocument]);
        if self.output_pdf.is_some() {
            steps.push(CompileStep::ExportPdf);
        }
        steps
    }

    /// A dedicated front-matter workbook adds pages of its own; the chapter-1 fallback is emitted
    /// by the chapter steps, which discover the leading narrative rows at compile time.
    pub(crate) fn has_front_matter(&self) -> bool {
        !self.manifest.front_matter.workbook.trim().is_empty()
    }

    pub(crate) fn dir(&self) -> &Path {
        self.manifest_path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."))
    }

    pub(crate) fn resolve(&self, relative: &str) -> PathBuf {
        resolve_against(self.dir(), relative)
    }

    pub(crate) fn header_scope(&self) -> HeaderScope {
        if self.manifest.header_footer.scope.trim().eq_ignore_ascii_case("all") { HeaderScope::All } else { HeaderScope::Body }
    }

    /// One line for the Publication card: what the manifest makes and where it goes.
    pub(crate) fn summary_line(&self) -> String {
        let title = if self.manifest.publication_title.trim().is_empty() {
            self.manifest_path.file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("Publication").to_string()
        } else {
            self.manifest.publication_title.trim().to_string()
        };
        let chapters = self.chapters.len();
        let mut line = format!("{title} — {chapters} chapter{} → {}", if chapters == 1 { "" } else { "s" }, self.output_document.display());
        if let Some(pdf) = &self.output_pdf {
            line.push_str(&format!(" + {}", pdf.display()));
        }
        if !self.warnings.is_empty() {
            line.push_str(&format!(" ({} warning{})", self.warnings.len(), if self.warnings.len() == 1 { "" } else { "s" }));
        }
        line
    }
}

pub(super) fn resolve_against(dir: &Path, path: &str) -> PathBuf {
    let p = Path::new(path);
    if p.is_absolute() { p.to_path_buf() } else { dir.join(p) }
}

pub(super) fn plan_chapters(dir: &Path, manifest: &ProjectManifest, warnings: &mut Vec<String>) -> Result<Vec<ChapterPlan>, String> {
    if manifest.chapters.is_empty() {
        return Err("chapters: at least one chapter is required".into());
    }
    if manifest.chapters.len() > MAX_CHAPTERS {
        return Err(format!("chapters: at most {MAX_CHAPTERS} chapters"));
    }
    let mut paths = HashSet::new();
    let mut numbers = HashSet::new();
    let mut plans = Vec::with_capacity(manifest.chapters.len());
    let mut previous = None;
    for (i, chapter) in manifest.chapters.iter().enumerate() {
        if chapter.path.trim().is_empty() {
            return Err(format!("chapters[{i}].path: required"));
        }
        if chapter.path.chars().count() > MAX_PATH_CHARS {
            return Err(format!("chapters[{i}].path: at most {MAX_PATH_CHARS} characters"));
        }
        if chapter.title.chars().count() > MAX_TITLE_CHARS {
            return Err(format!("chapters[{i}].title: at most {MAX_TITLE_CHARS} characters"));
        }
        if chapter.chapter == 0 {
            return Err(format!("chapters[{i}].chapter: must be at least 1"));
        }
        if !numbers.insert(chapter.chapter) {
            return Err(format!("chapters[{i}].chapter: {} appears twice", chapter.chapter));
        }
        let path = resolve_against(dir, &chapter.path);
        let key = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if !paths.insert(key.clone()) {
            return Err(format!("chapters[{i}].path: {} is used twice", path.display()));
        }
        if !path.is_file() {
            return Err(format!("chapters[{i}].path: {} is not a file", path.display()));
        }
        let extension = path.extension().and_then(std::ffi::OsStr::to_str).unwrap_or("").to_ascii_lowercase();
        if extension != "xlsx" && extension != "xlsm" {
            return Err(format!("chapters[{i}].path: {} is not an .xlsx/.xlsm workbook", path.display()));
        }
        if let Some(previous) = previous
            && chapter.chapter < previous
        {
            warnings.push(format!("chapters are out of order: {} follows {previous}", chapter.chapter));
        }
        previous = Some(chapter.chapter);
        plans.push(ChapterPlan { chapter: chapter.chapter, title: chapter.title.trim().to_string(), source: ChapterSource::Workbook(path) });
    }
    Ok(plans)
}

pub(super) fn output_path(dir: &Path, manifest_path: &Path, manifest: &ProjectManifest, _warnings: &mut Vec<String>) -> Result<PathBuf, String> {
    let document = if manifest.output.document.trim().is_empty() {
        let stem = manifest_path.file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("publication");
        dir.join(format!("{stem}.designcraft"))
    } else {
        resolve_against(dir, manifest.output.document.trim())
    };
    if document.extension().and_then(std::ffi::OsStr::to_str).is_none() {
        return Err(format!("output.document: {} needs a .designcraft extension", document.display()));
    }
    require_writable_parent(&document, "output.document")?;
    Ok(document)
}

pub(super) fn pdf_path(dir: &Path, manifest: &ProjectManifest, document: &Path) -> Result<PathBuf, String> {
    let pdf = if manifest.output.pdf.trim().is_empty() { document.with_extension("pdf") } else { resolve_against(dir, manifest.output.pdf.trim()) };
    if pdf.extension().and_then(std::ffi::OsStr::to_str).is_none() {
        return Err(format!("output.pdf: {} needs a .pdf extension", pdf.display()));
    }
    require_writable_parent(&pdf, "output.pdf")?;
    Ok(pdf)
}

pub(super) fn require_writable_parent(path: &Path, field: &str) -> Result<(), String> {
    let parent = path.parent().ok_or_else(|| format!("{field}: {} has no folder", path.display()))?;
    if !parent.is_dir() {
        return Err(format!("{field}: folder {} does not exist", parent.display()));
    }
    let probe = parent.join(format!(".pubgen-write-probe-{}", std::process::id()));
    match std::fs::OpenOptions::new().create(true).write(true).truncate(true).open(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            Ok(())
        }
        Err(e) => Err(format!("{field}: folder {} is not writable: {e}", parent.display())),
    }
}

pub(super) fn validate_lists(manifest: &ProjectManifest) -> Result<(), String> {
    let mut seen = HashSet::new();
    for (i, list) in manifest.toc.lists.iter().enumerate() {
        let list = list.trim();
        if !matches!(list, "contents" | "tables" | "charts") {
            return Err(format!("toc.lists[{i}]: `{list}` is not contents, tables or charts"));
        }
        if !seen.insert(list) {
            return Err(format!("toc.lists[{i}]: {list} appears twice"));
        }
    }
    if manifest.toc.placement != "afterFrontMatter" && manifest.toc.placement != "end" {
        return Err("toc.placement: afterFrontMatter or end".into());
    }
    Ok(())
}

pub(super) fn validate_numbering(manifest: &ProjectManifest) -> Result<(), String> {
    for (field, style) in
        [("pagination.frontMatterFormat", &manifest.pagination.front_matter_format), ("pagination.bodyFormat", &manifest.pagination.body_format)]
    {
        if !matches!(style.as_str(), "arabic" | "upperRoman" | "lowerRoman" | "upperLetters" | "lowerLetters") {
            return Err(format!("{field}: unsupported numbering style `{style}`"));
        }
    }
    Ok(())
}
