//! Orchestrator 3-Column Studio Workspace.
//!
//! Provides the complete Publication Orchestrator workspace matching the POS specification:
//! 1. Left Panel: "Sumber & Konten" (Content Tree, Import Actions, Document Settings)
//! 2. Center Panel: "Eksekusi & Verifikasi" (Header/Footer Preview, QA Preflight, Tabs: Page Structure Cards, Live Preview, Execution Log)
//! 3. Right Panel: "Profil, Slot & Eksekusi" (Publication Profile, Margins, Generate/Publish Buttons, Slot Detection)
//!
//! Both the left and right panels follow the exact visual styling and design tokens of DesignCraft's left panel.

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use serde::{Deserialize, Serialize};

use crate::DesignApp;
use crate::theme::{Tokens, semibold};

const WORKSPACE_STATE_ID: &str = "pubgen_orchestrator_workspace_state";
const CARD_PAGE_ROWS: usize = 6;

pub fn format_now() -> String {
    let now = chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now());
    now.format("%H:%M:%S").to_string()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrchestratorTab {
    StrukturHalaman,
    VisualLivePreview,
    LogEksekusi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CardEditTab {
    #[default]
    KontenSumber,
    OpsiGrafik,
    TataLetakSeksi,
    HeaderFooter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrchestratorRightTab {
    SumberKonten,
    ProfilEksekusi,
    /// T8: the translation review pane (AI drafts awaiting a human decision).
    Terjemahan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardKind {
    Cover,
    Narrative,
    Chart,
    MapChart,
    Table,
    Image,
    Toc,
    Divider,
}

impl CardKind {
    pub const ALL: [CardKind; 8] = [
        CardKind::Cover,
        CardKind::Narrative,
        CardKind::Chart,
        CardKind::MapChart,
        CardKind::Table,
        CardKind::Image,
        CardKind::Toc,
        CardKind::Divider,
    ];

    pub fn label(self, lang: &str) -> &'static str {
        match self {
            CardKind::Cover => crate::i18n::tr(lang, "Cover"),
            CardKind::Narrative => crate::i18n::tr(lang, "Paragraph"),
            CardKind::Chart => crate::i18n::tr(lang, "Chart"),
            CardKind::MapChart => crate::i18n::tr(lang, "Map Chart"),
            CardKind::Table => crate::i18n::tr(lang, "Table"),
            CardKind::Image => crate::i18n::tr(lang, "Image"),
            CardKind::Toc => crate::i18n::tr(lang, "Table of Contents"),
            CardKind::Divider => crate::i18n::tr(lang, "Divider"),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            CardKind::Cover => "📕",
            CardKind::Narrative => "📝",
            CardKind::Chart => "📈",
            CardKind::MapChart => "🗺️",
            CardKind::Table => "📊",
            CardKind::Image => "🖼",
            CardKind::Toc => "📑",
            CardKind::Divider => "🔖",
        }
    }

    /// Canonical Indonesian tag key stored in `PublicationCard::tag1` (translated on display).
    pub fn default_tag(self) -> &'static str {
        match self {
            CardKind::Cover => "Sampul",
            CardKind::Narrative => "Paragraf",
            CardKind::Chart => "Grafik",
            CardKind::MapChart => "Peta Tematik",
            CardKind::Table => "Tabel",
            CardKind::Image => "Gambar",
            CardKind::Toc => "Daftar Isi",
            CardKind::Divider => "Pembatas",
        }
    }

    /// Whether cards of this kind normally bind to an external or workbook content source.
    pub fn expects_source(self) -> bool {
        matches!(self, CardKind::Narrative | CardKind::Chart | CardKind::MapChart | CardKind::Table | CardKind::Image)
    }
}

/// Returns `true` when a card source string represents an unbound / missing source.
fn is_unbound_source(source: &str) -> bool {
    let trimmed = source.trim();
    trimmed.is_empty() || trimmed.eq_ignore_ascii_case("Tanpa sumber") || trimmed.eq_ignore_ascii_case("No source")
}

/// Formats a card's source path for compact display on a page card: strips directory prefixes
/// (e.g. `csv/01_01.csv` → `01_01.csv`) and translates unbound sentinels.
fn format_card_source_display(source: &str, lang: &str) -> String {
    if is_unbound_source(source) {
        return crate::i18n::tr(lang, "No source").to_string();
    }
    let normalized = source.trim().replace('\\', "/");
    normalized.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or(&normalized).to_string()
}

/// Runs a real preflight QA check over the workspace's publication cards and cached content.
/// Returns a list of human-readable issue descriptions (empty means QA clean).
fn run_workspace_qa_audit(state: &OrchestratorWorkspaceState) -> Vec<String> {
    let mut issues = Vec::new();
    if state.cards.is_empty() {
        issues.push("Workspace has no publication cards.".to_string());
        return issues;
    }
    for (idx, card) in state.cards.iter().enumerate() {
        let label = format!("Card #{} (Pg. {})", idx + 1, card.page);
        if card.title.trim().is_empty() && card.kind != CardKind::Cover {
            issues.push(format!("{label}: missing title."));
        }
        if card.kind.expects_source() && is_unbound_source(&card.source) {
            issues.push(format!("{label} ({}): no bound data source.", card.title));
        } else if card.kind.expects_source()
            && !card.source.eq_ignore_ascii_case("Manual")
            && !state.cached_content.is_empty()
            && cached_content_bytes(&state.cached_content, &card.source).is_none()
            && !std::path::Path::new(&card.source).exists()
        {
            issues.push(format!("{label}: source '{}' not found in workspace cache or on disk.", card.source));
        }
    }
    issues
}

/// Opens an exported PDF in the operating system's default viewer.
#[cfg(not(target_arch = "wasm32"))]
fn open_local_pdf(path: &str) -> Result<(), String> {
    let p = std::path::Path::new(path);
    if !p.exists() {
        return Err(format!("PDF file not found: {path}"));
    }
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", "", path]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(path);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(path);
        c
    };
    cmd.spawn().map(|_| ()).map_err(|err| format!("Could not open {path}: {err}"))
}

#[cfg(target_arch = "wasm32")]
fn open_local_pdf(_path: &str) -> Result<(), String> {
    Err("Opening local PDF files is not supported in the web build.".to_string())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContentItem {
    pub path: String,
    pub size_bytes: usize,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PublicationCard {
    pub kind: CardKind,
    pub title: String,
    pub title_en: String,
    pub subtitle: String,
    pub chapter_id: String,
    pub source: String,
    pub page: usize,
    pub tag1: String,
    pub tag2: String,
    pub scope_new_page: bool,

    // Cover specific
    pub cover_tab: usize,
    pub cover_template: String,
    pub cover_map_style: u8,
    pub cover_add_map: bool,
    /// 999 = custom GeoJSON path, otherwise an index into `list_stock_cover_maps()`.
    #[serde(default)]
    pub cover_map_stock_idx: usize,
    #[serde(default)]
    pub cover_map_custom_path: String,
    pub cover_inside_back: bool,
    pub cover_theme_preset: String,
    pub cover_ai_preset: String,
    pub cover_ai_theme: String,
    pub cover_ai_palette: String,
    pub cover_release_no: String,
    pub cover_release_date: String,
    pub cover_release_month: String,
    pub cover_pub_office: String,
    pub cover_pic_name: String,
    pub cover_pic_photo: String,
    pub cover_pic_phone: String,
    pub cover_pic_email: String,
    #[serde(default)]
    pub cover_title2: String,
    #[serde(default)]
    pub cover_year: String,
    #[serde(default)]
    pub cover_volume: String,
    #[serde(default)]
    pub cover_catalogue: String,
    #[serde(default)]
    pub cover_code_num: String,
    #[serde(default)]
    pub cover_office_address: String,
    #[serde(default)]
    pub cover_style_idx: usize,
    #[serde(default)]
    pub settings: std::collections::BTreeMap<String, String>,

    // Table specific
    pub table_first_row_header: bool,
    pub table_col_numbers: bool,
    pub table_footer: bool,
    pub table_row_conditions: bool,
    pub table_style: String,
    pub table_theme: String,
    pub table_layout_preset: String,

    // Chart specific
    pub chart_type: String,
    pub chart_image: String,
    #[serde(default)]
    pub chart_category_col: String,
    #[serde(default)]
    pub chart_data_start_row: usize,
    #[serde(default)]
    pub chart_data_end_row: usize,
    #[serde(default)]
    pub chart_series_1_col: String,
    #[serde(default)]
    pub chart_series_1_label_id: String,
    #[serde(default)]
    pub chart_series_1_label_en: String,
    #[serde(default)]
    pub chart_series_2_enabled: bool,
    #[serde(default)]
    pub chart_series_2_col: String,
    #[serde(default)]
    pub chart_series_2_label_id: String,
    #[serde(default)]
    pub chart_series_2_label_en: String,
    #[serde(default)]
    pub chart_series_3_enabled: bool,
    #[serde(default)]
    pub chart_series_3_col: String,
    #[serde(default)]
    pub chart_series_3_label_id: String,
    #[serde(default)]
    pub chart_series_3_label_en: String,
    #[serde(default)]
    pub chart_value_format: String,
    #[serde(default)]
    pub chart_max_value_override: String,
    #[serde(default = "default_true")]
    pub chart_show_value_labels: bool,
    #[serde(default = "default_true")]
    pub chart_show_legend: bool,
    #[serde(default)]
    pub chart_show_grid: bool,
    #[serde(default)]
    pub chart_raw_data: String,
    #[serde(default = "default_true")]
    pub chart_csv_grid_preview: bool,

    // MapChart specific (NEW)
    pub map_chart_type: String,
    pub map_classification: String,
    pub map_color_palette: String,
    pub map_show_labels: bool,
    pub map_show_legend: bool,
    pub map_is_custom: bool,
    pub map_stock_name: String,
    pub map_custom_geojson: String,
    pub map_data_csv: String,

    // Image specific
    pub image_area: String,

    // TOC specific
    pub toc_style: String,
    pub toc_columns: String,
    pub toc_hanging_indent: bool,
    pub toc_include_self: bool,
    pub toc_pair_bilingual: bool,
    pub toc_layout_style: usize, // 0 Standard, 1 TablePage (BPS Catalog)

    // Section & Numbering specific
    pub section_start: bool,
    pub automatic_numbering: bool,
    pub start_page_number: u32,
    pub section_prefix: String,
    pub numbering_style: String,

    // Header & Footer specific
    pub hf_enabled: bool,
    pub hf_scope_forward: bool,
    pub hf_style: String,
    pub hf_sided: usize,
    pub hf_header_single: String,
    pub hf_header_left: String,
    pub hf_header_right: String,
    pub hf_footer_single: String,
    pub hf_footer_left: String,
    pub hf_footer_right: String,
    pub hf_header_rule: bool,
    pub hf_footer_rule: bool,
    pub hf_header_offset: f64,
    pub hf_footer_offset: f64,

    // Native v3 narrative / lossless front-matter fragment (eliminates mandatory .rtf files)
    #[serde(default)]
    pub narrative_doc: Option<pubgen_core::NarrativeDoc>,
    #[serde(default)]
    pub fragment_doc: Option<pubgen_core::FragmentDoc>,
    #[serde(default)]
    pub table_data: Option<pubgen_core::TableData>,
}

impl Default for PublicationCard {
    fn default() -> Self {
        Self {
            kind: CardKind::Narrative,
            title: String::new(),
            title_en: String::new(),
            subtitle: String::new(),
            chapter_id: String::new(),
            source: String::new(),
            page: 1,
            tag1: "Paragraf".into(),
            tag2: "Halaman Baru".into(),
            scope_new_page: true,
            cover_tab: 0,
            cover_template: "bps_brs_standard.designcraft".into(),
            cover_map_style: 0,
            cover_add_map: true,
            cover_map_stock_idx: 0,
            cover_map_custom_path: String::new(),
            cover_inside_back: false,
            cover_theme_preset: "Classic BPS (Blue/Gold)".into(),
            cover_ai_preset: "Geometris Abstrak Data".into(),
            cover_ai_theme: "Pertanian & Nilai Tukar Petani".into(),
            cover_ai_palette: "BPS Biru-Emas".into(),
            cover_release_no: "BRS No. 01/01/Th. XXVI, 15".into(),
            cover_release_date: "1 Oktober 2026".into(),
            cover_release_month: "Januari 2026".into(),
            cover_pub_office: "BADAN PUSAT STATISTIK PROVINSI JAWA BARAT".into(),
            cover_pic_name: String::new(),
            cover_pic_photo: String::new(),
            cover_pic_phone: String::new(),
            cover_pic_email: String::new(),
            cover_title2: String::new(),
            cover_year: String::new(),
            cover_volume: String::new(),
            cover_catalogue: String::new(),
            cover_code_num: String::new(),
            cover_office_address: String::new(),
            cover_style_idx: 0,
            settings: std::collections::BTreeMap::new(),
            table_first_row_header: true,
            table_col_numbers: true,
            table_footer: true,
            table_row_conditions: true,
            table_style: "Basic Grid".into(),
            table_theme: "BPS Blue".into(),
            table_layout_preset: "Standard".into(),
            chart_type: "Line Chart (Markers)".into(),
            chart_image: String::new(),
            chart_category_col: "A".into(),
            chart_data_start_row: 2,
            chart_data_end_row: 6,
            chart_series_1_col: "B".into(),
            chart_series_1_label_id: "Pertanian".into(),
            chart_series_1_label_en: String::new(),
            chart_series_2_enabled: true,
            chart_series_2_col: "C".into(),
            chart_series_2_label_id: "Industri".into(),
            chart_series_2_label_en: String::new(),
            chart_series_3_enabled: true,
            chart_series_3_col: "D".into(),
            chart_series_3_label_id: "Jasa".into(),
            chart_series_3_label_en: String::new(),
            chart_value_format: "Number (1.234,5)".into(),
            chart_max_value_override: String::new(),
            chart_show_value_labels: true,
            chart_show_legend: true,
            chart_show_grid: true,
            chart_raw_data: super::charts::dialog::DEFAULT_SAMPLE_CSV.into(),
            chart_csv_grid_preview: true,
            map_chart_type: "Choropleth".into(),
            map_classification: "Quantile (4 kelas)".into(),
            map_color_palette: "BPS Biru-Teal".into(),
            map_show_labels: true,
            map_show_legend: true,
            map_is_custom: false,
            map_stock_name: "CILAMAYA_WETAN".into(),
            map_custom_geojson: String::new(),
            map_data_csv: String::new(),
            image_area: "Area Margin".into(),
            toc_style: "TOC Paragraph".into(),
            toc_columns: "1 Kolom".into(),
            toc_hanging_indent: true,
            toc_include_self: false,
            toc_pair_bilingual: true,
            toc_layout_style: 0,
            section_start: false,
            automatic_numbering: true,
            start_page_number: 1,
            section_prefix: String::new(),
            numbering_style: "1, 2, 3...".into(),
            hf_enabled: false,
            hf_scope_forward: false,
            hf_style: String::new(),
            hf_sided: 0,
            hf_header_single: String::new(),
            hf_header_left: String::new(),
            hf_header_right: String::new(),
            hf_footer_single: String::new(),
            hf_footer_left: String::new(),
            hf_footer_right: String::new(),
            hf_header_rule: false,
            hf_footer_rule: false,
            hf_header_offset: 18.0,
            hf_footer_offset: 18.0,
            narrative_doc: None,
            fragment_doc: None,
            table_data: None,
        }
    }
}

impl PublicationCard {
    pub fn new_with(kind: CardKind, title: &str, subtitle: &str, source: &str, page: usize, is_new_page: bool) -> Self {
        Self {
            kind,
            title: title.into(),
            subtitle: subtitle.into(),
            source: source.into(),
            page,
            scope_new_page: is_new_page,
            tag1: kind.default_tag().into(),
            tag2: if is_new_page { "Halaman Baru".into() } else { "Objek Baru".into() },
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SlotItem {
    pub name: String,
    pub budget: Option<usize>,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OrchestratorView {
    #[default]
    Home,
    Studio,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrchestratorWorkspaceState {
    pub view: OrchestratorView,
    pub is_dirty: bool,
    pub recent_documents: Vec<String>,
    pub center_tab: OrchestratorTab,
    pub selected_profile: String,
    // Right panel dock state
    pub right_dock_tab: OrchestratorRightTab,
    pub right_dock_expanded: bool,
    /// Width of the expanded right dock in points, dragged by the divider (F14).
    #[serde(default = "default_right_dock_w")]
    pub right_dock_w: f32,
    // Publication General Settings (Profile BRS BPS - Image #1)
    pub page_layout_facing: bool,
    pub doc_language: String,
    pub paper_size: String,
    pub margin_top_mm: u32,
    pub margin_bottom_mm: u32,
    pub margin_right_mm: u32,
    pub margin_left_mm: u32,
    pub new_card_kind: CardKind,
    // Left panel / Content state
    pub tree_open: bool,
    pub csv_group_open: bool,
    pub md_group_open: bool,
    pub metadata_open: bool,
    pub content_files: Vec<ContentItem>,
    #[serde(default)]
    pub cached_content: std::sync::Arc<std::collections::BTreeMap<String, Vec<u8>>>,
    // Metadata form
    pub meta_title: String,
    pub meta_subtitle: String,
    pub meta_release_no: String,
    pub meta_release_date: String,
    pub meta_release_month: String,
    pub meta_agency: String,
    // Publication cards
    pub cards: Vec<PublicationCard>,
    /// Native Content Workbook (separate from cards: Table, Chart, CoverMeta, and WYSIWYG RichDoc sheets).
    #[serde(default)]
    pub workbook: pubgen_core::Workbook,
    /// Currently selected sheet index in `workbook`.
    #[serde(default)]
    pub active_workbook_sheet: usize,
    /// Current page in the center-panel card browser (zero-based).
    #[serde(default)]
    pub card_page: usize,
    // Slots
    pub slots: Vec<SlotItem>,
    // QA and output state
    pub last_qa_clean: bool,
    pub last_output_pdf: Option<String>,
    // Execution log
    pub execution_log: Vec<String>,
    // Card modal editor
    pub editing_card_idx: Option<usize>,
    pub last_editing_card_idx: Option<usize>,
    #[serde(default)]
    pub card_edit_tab: CardEditTab,
    pub card_delete_confirm: bool,
    pub prompt_copied_feedback: bool,
    // Status message
    pub status_message: Option<(String, bool)>,
    // Re-compilation Safety Guard Dialog state
    pub show_guard_dialog: bool,
    pub guard_is_publish: bool,
    // AI Translation Guard Dialog state (warns user if translation data already exists)
    #[serde(skip)]
    pub show_translate_guard_dialog: bool,
    // Translation memory (T7): persisted inside the .pubgen package, seeded from it on open.
    #[serde(default)]
    pub tm: pubgen_core::TranslationMemory,
    /// The document's glossary pairs `(source, target)`, persisted as `glossary.json` (T8).
    /// Kept apart from `translate_glossary_pairs`: that one is the per-run masking list and is
    /// cleared when a run ends, which must not wipe the saved glossary.
    #[serde(default)]
    pub glossary_pairs: Vec<(String, String)>,
    // The worksheet translation stage's in-flight job (T7). A job never survives a
    // restart, so none of this is serialized.
    #[serde(skip)]
    pub translate_job: Option<super::ai::TranslateJob>,
    #[serde(skip)]
    pub translate_units: Vec<pubgen_core::translation_units::TransUnit>,
    #[serde(skip)]
    pub translate_glossary_pairs: Vec<(String, String)>,
    #[serde(skip)]
    pub translate_reused: usize,
    // Generation & Thumbnail Pre-warm Progress Modal state
    #[serde(skip)]
    pub compile_progress: Option<CompileProgressState>,
}

#[derive(Clone, Debug, Default)]
pub struct CompileProgressState {
    pub is_publish: bool,
    pub total_pages: usize,
    pub current_page: usize,
    pub status_text: String,
    pub error_msg: Option<String>,
    pub completed: bool,
}

impl Default for OrchestratorWorkspaceState {
    fn default() -> Self {
        let content_files = vec![
            ContentItem { path: "csv/C1_line.csv".into(), size_bytes: 517 },
            ContentItem { path: "csv/KUV.csv".into(), size_bytes: 555 },
            ContentItem { path: "csv/G1.csv".into(), size_bytes: 12 },
            ContentItem { path: "csv/POINT.csv".into(), size_bytes: 874 },
            ContentItem { path: "csv/T1.csv".into(), size_bytes: 1430 },
            ContentItem { path: "csv/T2.csv".into(), size_bytes: 1717 },
            ContentItem { path: "csv/T3.csv".into(), size_bytes: 547 },
            ContentItem { path: "csv/T4.csv".into(), size_bytes: 477 },
            ContentItem { path: "csv/U1.csv".into(), size_bytes: 12 },
            ContentItem { path: "csv/U2.csv".into(), size_bytes: 12 },
            ContentItem { path: "csv/U3.csv".into(), size_bytes: 12 },
            ContentItem { path: "csv/U4_5.csv".into(), size_bytes: 14 },
            ContentItem { path: "csv/U5.csv".into(), size_bytes: 12 },
            ContentItem { path: "csv/U6.csv".into(), size_bytes: 12 },
            ContentItem { path: "rtf/U1.rtf".into(), size_bytes: 1222 },
            ContentItem { path: "rtf/U2.rtf".into(), size_bytes: 3828 },
            ContentItem { path: "rtf/U4.rtf".into(), size_bytes: 2875 },
            ContentItem { path: "rtf/U4_5.rtf".into(), size_bytes: 2286 },
            ContentItem { path: "rtf/U5.rtf".into(), size_bytes: 1820 },
            ContentItem { path: "rtf/U6.rtf".into(), size_bytes: 1141 },
        ];

        let cards = vec![
            PublicationCard::new_with(
                CardKind::Cover,
                "Sampul Berita Resmi Statistik (COV)",
                "Perkembangan Nilai Tukar Petani | 1 Oktober 2026 · BADAN PUSAT STATISTIK PROVINSI JAWA BARAT",
                "Tanpa sumber",
                1,
                true,
            ),
            PublicationCard::new_with(
                CardKind::Narrative,
                "Ringkasan Poin: Nilai Tukar Petani (NTP) adalah perbandingan indeks harga yang diterima...",
                "Ringkasan Poin Indikator Utama",
                "csv/POINT.csv",
                2,
                true,
            ),
            PublicationCard::new_with(
                CardKind::Narrative,
                "Ulasan Indikator Utama (U1)",
                "Narasi ulasan utama sektor pertanian Jawa Barat",
                "rtf/U1.rtf",
                3,
                true,
            ),
            PublicationCard::new_with(
                CardKind::Chart,
                "Gambar 1 Perkembangan Indeks Harga di Terima, Indeks Harga di Bayar dan Nilai Tukar Petani",
                "Bab 1 · Grafik Garis",
                "csv/C1_line.csv",
                4,
                false,
            ),
            PublicationCard::new_with(
                CardKind::Narrative,
                "Ulasan Narasi U2 (U2.rtf)",
                "Ulasan lanjutan indeks tanaman perkebunan",
                "rtf/U2.rtf",
                5,
                false,
            ),
            PublicationCard::new_with(
                CardKind::Table,
                "Tabel 1 Indeks Harga Diterima Petani, Indeks Harga Dibayar Petani per Subkelompok Pengeluaran (2018=100)",
                "Tabel rekapitulasi data gabungan",
                "csv/T1.csv",
                6,
                false,
            ),
            PublicationCard::new_with(
                CardKind::Narrative,
                "Ulasan Narasi U4 (U4.rtf)",
                "Ulasan indeks konsumsi rumah tangga perdesaan",
                "rtf/U4.rtf",
                7,
                false,
            ),
            PublicationCard::new_with(
                CardKind::Table,
                "Tabel 2 Nilai Tukar Petani (NTP) Provinsi Jawa Barat per Subsektor Pertanian serta Perubahannya (2018=100)",
                "Tabel rincian per subsektor",
                "csv/T2.csv",
                8,
                false,
            ),
            PublicationCard::new_with(
                CardKind::Narrative,
                "Ulasan Narasi U4_5 (U4_5.rtf)",
                "Ulasan penutup dan indeks biaya produksi",
                "rtf/U4_5.rtf",
                9,
                false,
            ),
            PublicationCard::new_with(
                CardKind::Table,
                "Tabel 3 Perbandingan NTP Enam Provinsi di Pulau Jawa dan Nasional (2018=100)",
                "Tabel perbandingan regional",
                "csv/T3.csv",
                10,
                false,
            ),
            PublicationCard::new_with(CardKind::Narrative, "Ulasan Narasi U5 (U5.rtf)", "Ulasan analisis inflasi perdesaan", "rtf/U5.rtf", 11, false),
            PublicationCard::new_with(
                CardKind::Table,
                "Tabel 4 Nilai Tukar Usaha Petani per Subsektor dan Persentase Perubahannya (2018=100)",
                "Tabel NTUP subsektor",
                "csv/T4.csv",
                12,
                false,
            ),
            PublicationCard::new_with(CardKind::Narrative, "Ulasan Narasi U6 (U6.rtf)", "Ulasan penutup dan rekomendasi", "rtf/U6.rtf", 13, false),
            PublicationCard::new_with(CardKind::Image, "Infografis / Gambar G1 (G1.png)", "Area Margin · Sumber: G1.png", "G1.png", 14, false),
        ];

        let execution_log = vec![
            "[10:00:01] Profil publikasi aktif: BPS Berita Resmi Statistik (BRS)".into(),
            "[10:00:02] Geometri: A4 Facing=Ya (Double Page), Margin T:18 B:18 L:20 R:20 mm".into(),
            "[10:00:03] Berhasil memuat 20 berkas sumber (14 CSV, 6 Teks).".into(),
            "[10:00:04] Struktur halaman tersusun: 14 item kartu publikasi.".into(),
            "[10:00:05] Audit QA Mutu: 0 kesalahan, 0 peringatan (Lolos Preflight 100%).".into(),
        ];

        let mut default_state = Self {
            view: OrchestratorView::Home,
            is_dirty: false,
            recent_documents: Vec::new(),
            center_tab: OrchestratorTab::StrukturHalaman,
            selected_profile: "bps_brs".into(),
            right_dock_tab: OrchestratorRightTab::SumberKonten,
            right_dock_expanded: true,
            right_dock_w: default_right_dock_w(),
            page_layout_facing: true,
            doc_language: "Indonesian-English".into(),
            paper_size: "A4 (210 x 297 mm)".into(),
            margin_top_mm: 18,
            margin_bottom_mm: 18,
            margin_right_mm: 20,
            margin_left_mm: 20,
            new_card_kind: CardKind::Narrative,
            tree_open: true,
            csv_group_open: true,
            md_group_open: true,
            metadata_open: true,
            content_files,
            cached_content: std::sync::Arc::new(std::collections::BTreeMap::new()),
            meta_title: "Perkembangan Nilai Tukar Petani".into(),
            meta_subtitle: "1 Oktober 2026 · BADAN PUSAT STATISTIK PROVINSI JAWA BARAT".into(),
            meta_release_no: "BRS No. 01/01/Th. XXVI, 15".into(),
            meta_release_date: "1 Oktober 2026".into(),
            meta_release_month: "Januari 2026".into(),
            meta_agency: "BADAN PUSAT STATISTIK PROVINSI JAWA BARAT".into(),
            cards,
            workbook: pubgen_core::Workbook::seed_for_profile("bps_brs"),
            active_workbook_sheet: 0,
            card_page: 0,
            slots: Vec::new(),
            last_qa_clean: true,
            last_output_pdf: Some("outputs/BRS_NTP_Jabar_2026.pdf".into()),
            execution_log,
            editing_card_idx: None,
            last_editing_card_idx: None,
            card_edit_tab: CardEditTab::KontenSumber,
            card_delete_confirm: false,
            prompt_copied_feedback: false,
            status_message: None,
            show_guard_dialog: false,
            guard_is_publish: false,
            show_translate_guard_dialog: false,
            tm: pubgen_core::TranslationMemory::default(),
            glossary_pairs: Vec::new(),
            translate_job: None,
            translate_units: Vec::new(),
            translate_glossary_pairs: Vec::new(),
            translate_reused: 0,
            compile_progress: None,
        };
        default_state.slots = detect_translation_rule_units(&default_state);
        default_state
    }
}

impl OrchestratorWorkspaceState {
    pub fn has_active_workspace(&self) -> bool {
        self.view == OrchestratorView::Studio || !self.cards.is_empty() || self.is_dirty
    }

    /// Converts the current UI workspace state into a normalized `PublicationMetadata`
    /// ensuring all changes to page cards and document settings are recorded.
    pub fn to_metadata(&self) -> pubgen_core::PublicationMetadata {
        let mut extra = std::collections::BTreeMap::new();
        if !self.meta_release_no.is_empty() {
            extra.insert("release_no".into(), self.meta_release_no.clone());
        }
        if !self.meta_release_date.is_empty() {
            extra.insert("release_date".into(), self.meta_release_date.clone());
        }
        if !self.meta_release_month.is_empty() {
            extra.insert("release_month".into(), self.meta_release_month.clone());
        }
        if !self.meta_agency.is_empty() {
            extra.insert("agency".into(), self.meta_agency.clone());
        }

        let cards = self
            .cards
            .iter()
            .enumerate()
            .map(|(idx, card)| {
                let mut settings = std::collections::BTreeMap::new();
                for (k, v) in &card.settings {
                    settings.insert(k.clone(), serde_json::Value::String(v.clone()));
                }
                if !card.title_en.is_empty() {
                    settings.insert("title_en".into(), serde_json::Value::String(card.title_en.clone()));
                } else if !card.subtitle.is_empty() {
                    settings.insert("title_en".into(), serde_json::Value::String(card.subtitle.clone()));
                }
                if card.kind == CardKind::Toc {
                    settings.insert("toc_style".into(), serde_json::Value::String(card.toc_style.clone()));
                    settings.insert("toc_columns".into(), serde_json::Value::String(card.toc_columns.clone()));
                    settings.insert("toc_layout_style".into(), serde_json::json!(card.toc_layout_style));
                    settings.insert("toc_hanging_indent".into(), serde_json::Value::Bool(card.toc_hanging_indent));
                    settings.insert("toc_include_self".into(), serde_json::Value::Bool(card.toc_include_self));
                    settings.insert("toc_pair_bilingual".into(), serde_json::Value::Bool(card.toc_pair_bilingual));
                }
                if card.kind == CardKind::Table {
                    if !card.table_style.is_empty() {
                        settings.insert("table_style".into(), serde_json::Value::String(card.table_style.clone()));
                    }
                    if !card.table_theme.is_empty() {
                        settings.insert("table_theme".into(), serde_json::Value::String(card.table_theme.clone()));
                    }
                    if !card.table_layout_preset.is_empty() {
                        settings.insert("table_layout_preset".into(), serde_json::Value::String(card.table_layout_preset.clone()));
                    }
                }
                if card.kind == CardKind::Chart {
                    if !card.chart_type.is_empty() {
                        settings.insert("chart_type".into(), serde_json::Value::String(card.chart_type.clone()));
                    }
                    if !card.chart_image.is_empty() {
                        settings.insert("chart_image".into(), serde_json::Value::String(card.chart_image.clone()));
                    }
                    if !card.chart_category_col.is_empty() {
                        settings.insert("chart_category_col".into(), serde_json::Value::String(card.chart_category_col.clone()));
                    }
                    if card.chart_data_start_row > 0 {
                        settings.insert("chart_data_start_row".into(), serde_json::Value::Number(card.chart_data_start_row.into()));
                    }
                    if card.chart_data_end_row > 0 {
                        settings.insert("chart_data_end_row".into(), serde_json::Value::Number(card.chart_data_end_row.into()));
                    }
                    if !card.chart_series_1_col.is_empty() {
                        settings.insert("chart_series_1_col".into(), serde_json::Value::String(card.chart_series_1_col.clone()));
                    }
                    if !card.chart_series_1_label_id.is_empty() {
                        settings.insert("chart_series_1_label_id".into(), serde_json::Value::String(card.chart_series_1_label_id.clone()));
                    }
                    if !card.chart_series_1_label_en.is_empty() {
                        settings.insert("chart_series_1_label_en".into(), serde_json::Value::String(card.chart_series_1_label_en.clone()));
                    }
                    settings.insert("chart_series_2_enabled".into(), serde_json::Value::Bool(card.chart_series_2_enabled));
                    if !card.chart_series_2_col.is_empty() {
                        settings.insert("chart_series_2_col".into(), serde_json::Value::String(card.chart_series_2_col.clone()));
                    }
                    if !card.chart_series_2_label_id.is_empty() {
                        settings.insert("chart_series_2_label_id".into(), serde_json::Value::String(card.chart_series_2_label_id.clone()));
                    }
                    if !card.chart_series_2_label_en.is_empty() {
                        settings.insert("chart_series_2_label_en".into(), serde_json::Value::String(card.chart_series_2_label_en.clone()));
                    }
                    settings.insert("chart_series_3_enabled".into(), serde_json::Value::Bool(card.chart_series_3_enabled));
                    if !card.chart_series_3_col.is_empty() {
                        settings.insert("chart_series_3_col".into(), serde_json::Value::String(card.chart_series_3_col.clone()));
                    }
                    if !card.chart_series_3_label_id.is_empty() {
                        settings.insert("chart_series_3_label_id".into(), serde_json::Value::String(card.chart_series_3_label_id.clone()));
                    }
                    if !card.chart_series_3_label_en.is_empty() {
                        settings.insert("chart_series_3_label_en".into(), serde_json::Value::String(card.chart_series_3_label_en.clone()));
                    }
                    if !card.chart_value_format.is_empty() {
                        settings.insert("chart_value_format".into(), serde_json::Value::String(card.chart_value_format.clone()));
                    }
                    if !card.chart_max_value_override.is_empty() {
                        settings.insert("chart_max_value_override".into(), serde_json::Value::String(card.chart_max_value_override.clone()));
                    }
                    settings.insert("chart_show_value_labels".into(), serde_json::Value::Bool(card.chart_show_value_labels));
                    settings.insert("chart_show_legend".into(), serde_json::Value::Bool(card.chart_show_legend));
                    settings.insert("chart_show_grid".into(), serde_json::Value::Bool(card.chart_show_grid));
                    if !card.chart_raw_data.is_empty() {
                        settings.insert("chart_raw_data".into(), serde_json::Value::String(card.chart_raw_data.clone()));
                    }
                    if !card.title_en.is_empty() {
                        settings.insert("title_en".into(), serde_json::Value::String(card.title_en.clone()));
                    }
                }
                if card.kind == CardKind::Cover {
                    if !card.title.is_empty() {
                        let t = card.title.strip_prefix("Sampul Rilis: ").unwrap_or(&card.title);
                        settings.insert("title".into(), serde_json::Value::String(t.to_string()));
                    }
                    if !card.title_en.is_empty() {
                        settings.insert("title_en".into(), serde_json::Value::String(card.title_en.clone()));
                    }
                    if !card.cover_title2.is_empty() {
                        settings.insert("title2".into(), serde_json::Value::String(card.cover_title2.clone()));
                    }
                    if !card.cover_year.is_empty() {
                        settings.insert("year".into(), serde_json::Value::String(card.cover_year.clone()));
                    }
                    if !card.cover_volume.is_empty() {
                        settings.insert("volume".into(), serde_json::Value::String(card.cover_volume.clone()));
                    }
                    if !card.cover_catalogue.is_empty() {
                        settings.insert("catalogue".into(), serde_json::Value::String(card.cover_catalogue.clone()));
                    }
                    if !card.cover_code_num.is_empty() {
                        settings.insert("code".into(), serde_json::Value::String(card.cover_code_num.clone()));
                    }
                    if !card.cover_release_no.is_empty() {
                        settings.insert("release_no".into(), serde_json::Value::String(card.cover_release_no.clone()));
                    }
                    if !card.cover_release_date.is_empty() {
                        settings.insert("release_date".into(), serde_json::Value::String(card.cover_release_date.clone()));
                    }
                    if !card.cover_release_month.is_empty() {
                        settings.insert("release_month".into(), serde_json::Value::String(card.cover_release_month.clone()));
                    }
                    if !card.cover_pub_office.is_empty() {
                        settings.insert("pub_office".into(), serde_json::Value::String(card.cover_pub_office.clone()));
                        settings.insert("agency".into(), serde_json::Value::String(card.cover_pub_office.clone()));
                    }
                    if !card.cover_office_address.is_empty() {
                        settings.insert("office_address".into(), serde_json::Value::String(card.cover_office_address.clone()));
                    }
                    if !card.cover_pic_name.is_empty() {
                        settings.insert("pic_name".into(), serde_json::Value::String(card.cover_pic_name.clone()));
                    }
                    if !card.cover_pic_photo.is_empty() {
                        settings.insert("pic_photo".into(), serde_json::Value::String(card.cover_pic_photo.clone()));
                    }
                    if !card.cover_pic_phone.is_empty() {
                        settings.insert("pic_phone".into(), serde_json::Value::String(card.cover_pic_phone.clone()));
                    }
                    if !card.cover_pic_email.is_empty() {
                        settings.insert("pic_email".into(), serde_json::Value::String(card.cover_pic_email.clone()));
                    }
                    if !card.cover_template.is_empty() {
                        settings.insert("template".into(), serde_json::Value::String(card.cover_template.clone()));
                    }
                    if !card.cover_theme_preset.is_empty() {
                        settings.insert("theme".into(), serde_json::Value::String(card.cover_theme_preset.clone()));
                    }
                    if !card.cover_ai_palette.is_empty() {
                        settings.insert("palette".into(), serde_json::Value::String(card.cover_ai_palette.clone()));
                    }
                    settings.insert("add_map".into(), serde_json::Value::Bool(card.cover_add_map));
                    settings.insert("cover_map_style".into(), serde_json::json!(card.cover_map_style));
                    settings.insert("cover_map_stock_idx".into(), serde_json::json!(card.cover_map_stock_idx));
                    if !card.cover_map_custom_path.is_empty() {
                        settings.insert("cover_map_custom_path".into(), serde_json::Value::String(card.cover_map_custom_path.clone()));
                    }
                    settings.insert("inside_back".into(), serde_json::Value::Bool(card.cover_inside_back));
                }
                if card.kind == CardKind::MapChart {
                    settings.insert("map_is_custom".into(), serde_json::Value::Bool(card.map_is_custom));
                    if !card.map_stock_name.is_empty() {
                        settings.insert("map_stock_name".into(), serde_json::Value::String(card.map_stock_name.clone()));
                    }
                    if !card.map_custom_geojson.is_empty() {
                        settings.insert("map_custom_geojson".into(), serde_json::Value::String(card.map_custom_geojson.clone()));
                    }
                    if !card.map_data_csv.is_empty() {
                        settings.insert("map_data_csv".into(), serde_json::Value::String(card.map_data_csv.clone()));
                    }
                    settings.insert("map_chart_type".into(), serde_json::Value::String(card.map_chart_type.clone()));
                    settings.insert("map_classification".into(), serde_json::Value::String(card.map_classification.clone()));
                    settings.insert("map_color_palette".into(), serde_json::Value::String(card.map_color_palette.clone()));
                    settings.insert("map_show_labels".into(), serde_json::Value::Bool(card.map_show_labels));
                    settings.insert("map_show_legend".into(), serde_json::Value::Bool(card.map_show_legend));
                }
                if card.hf_enabled {
                    settings.insert("hf_enabled".into(), serde_json::Value::Bool(true));
                    settings.insert("hf_scope_forward".into(), serde_json::Value::Bool(card.hf_scope_forward));
                    if !card.hf_style.is_empty() {
                        settings.insert("hf_style".into(), serde_json::Value::String(card.hf_style.clone()));
                    }
                    settings.insert("hf_sided".into(), serde_json::json!(card.hf_sided));
                    settings.insert("hf_header_single".into(), serde_json::Value::String(card.hf_header_single.clone()));
                    settings.insert("hf_header_left".into(), serde_json::Value::String(card.hf_header_left.clone()));
                    settings.insert("hf_header_right".into(), serde_json::Value::String(card.hf_header_right.clone()));
                    settings.insert("hf_footer_single".into(), serde_json::Value::String(card.hf_footer_single.clone()));
                    settings.insert("hf_footer_left".into(), serde_json::Value::String(card.hf_footer_left.clone()));
                    settings.insert("hf_footer_right".into(), serde_json::Value::String(card.hf_footer_right.clone()));
                    settings.insert("hf_header_rule".into(), serde_json::Value::Bool(card.hf_header_rule));
                    settings.insert("hf_footer_rule".into(), serde_json::Value::Bool(card.hf_footer_rule));
                    settings.insert("hf_header_offset".into(), serde_json::json!(card.hf_header_offset));
                    settings.insert("hf_footer_offset".into(), serde_json::json!(card.hf_footer_offset));
                }
                pubgen_core::PublicationCard {
                    id: if card.chapter_id.is_empty() { format!("card_{}", idx + 1) } else { card.chapter_id.clone() },
                    kind: match card.kind {
                        CardKind::Cover => pubgen_core::CardKind::Cover,
                        CardKind::Toc => pubgen_core::CardKind::Toc,
                        CardKind::Table => pubgen_core::CardKind::Table,
                        CardKind::Chart => pubgen_core::CardKind::Chart,
                        CardKind::MapChart => pubgen_core::CardKind::MapChart,
                        CardKind::Narrative => pubgen_core::CardKind::Narrative,
                        CardKind::Image => pubgen_core::CardKind::Image,
                        CardKind::Divider => pubgen_core::CardKind::Divider,
                    },
                    scope: if card.scope_new_page { pubgen_core::CardScope::NewPage } else { pubgen_core::CardScope::NewObject },
                    source: if card.source.is_empty() || card.source == "Tanpa sumber" { None } else { Some(card.source.clone()) },
                    card_source: None,
                    title: card.title.clone(),
                    settings,
                }
            })
            .collect();

        pubgen_core::PublicationMetadata {
            profile_id: self.selected_profile.clone(),
            layout: if self.page_layout_facing { pubgen_core::PageLayout::Double } else { pubgen_core::PageLayout::Single },
            language: match self.doc_language.as_str() {
                "English" => pubgen_core::Language::En,
                "Indonesian-English" => pubgen_core::Language::IdEn,
                _ => pubgen_core::Language::Id,
            },
            title: self.meta_title.clone(),
            title_en: if self.meta_subtitle.is_empty() { None } else { Some(self.meta_subtitle.clone()) },
            cards,
            extra,
        }
    }
}

#[allow(deprecated)]
fn workspace_state_id() -> egui::Id {
    egui::Id::new(WORKSPACE_STATE_ID)
}

pub fn get_state(ctx: &egui::Context) -> OrchestratorWorkspaceState {
    ctx.data(|d| d.get_temp(workspace_state_id())).unwrap_or_default()
}

/// Read-only inspection of Orchestrator state without cloning the entire workspace state (cards, TM, logs).
pub fn with_state_read<R>(ctx: &egui::Context, f: impl FnOnce(&OrchestratorWorkspaceState) -> R) -> R {
    ctx.data_mut(|d| {
        let state = d.get_temp_mut_or_default::<OrchestratorWorkspaceState>(workspace_state_id());
        f(state)
    })
}

pub fn set_state(ctx: &egui::Context, state: OrchestratorWorkspaceState) {
    ctx.data_mut(|d| d.insert_temp(workspace_state_id(), state));
}

mod card_modal;
mod compile_modals;
mod home;
mod ingest;
mod panels;
#[cfg(test)]
mod tests;

pub use compile_modals::count_existing_translations;
pub use home::{
    HostTabAction, HostTabs, render_orchestrator_home, seed_workspace_from_profile, set_host_tabs, set_workspace_glossary, show,
    sync_external_workspace, take_host_tab_action, trigger_host_tab_action,
};
pub use ingest::apply_ingest_report_to_state;
pub use panels::{detect_translation_rule_units, refresh_detected_slots};

pub(crate) use home::sync_card_to_pubgen_state;

use card_modal::{
    apply_chart_appearance_settings, cached_content_bytes, is_sample_chart_data, load_chart_data_from_source, render_card_edit_modal,
    resolve_chart_catalog_file, worksheet_draft,
};
#[cfg(test)]
use card_modal::{auto_detect_chart_columns, build_chart_sheet_csv, chart_linked_source, sync_native_narrative_to_cache, sync_native_table_to_cache};
#[cfg(test)]
use compile_modals::generate_from_workspace;
use compile_modals::{
    custom_styled_button, execute_compile, poll_translate_job, render_compile_progress_modal, render_guard_dialog, render_translate_guard_dialog,
    start_translate_stage,
};
#[cfg(test)]
use home::{
    DOCK_DIVIDER_W, RIGHT_DOCK_COLLAPSED_W, RIGHT_DOCK_MAX_SHARE, RIGHT_DOCK_MIN_W, bundled_sample_file, dock_tab_label, dock_tab_widths, dock_width,
    render_host_tabs, sample_file_candidates,
};
use home::{DOCK_TAB_H, DOCK_TAB_LABEL, DOCK_TAB_PAD, default_right_dock_w};
#[cfg(test)]
use panels::{card_grid_page_rows, card_grid_total_rows, measured_card_height, render_card_grid};
use panels::{render_center_panel, render_left_panel, render_right_panel};
