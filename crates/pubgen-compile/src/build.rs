//! One-shot build: container in, saved document and PDF out.
//!
//! The export is the print contract, not an afterthought: the PDF is written through
//! `file.exportPdf` with a declared standard, a real document bleed, printer's marks and a fixed
//! creation stamp, and every warning the engine reports is carried into the compile report.

use crate::executor::ExecOutcome;
use crate::host::{CompileHost, HeadlessHost};
use crate::stage::StagedProject;
use pubgen_core::workspace::Language;
use pubgen_core::{CompileReport, DiagnosticItem, DiagnosticSeverity, OutputArtifacts};
use serde_json::{Value, json};
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Which PDF standard the exported file declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfStandard {
    None,
    X4,
    X1a,
    A2b,
}

impl PdfStandard {
    /// The value `file.exportPdf` takes, or `None` for an unknown name.
    pub fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "none" => Some(Self::None),
            "x4" => Some(Self::X4),
            "x1a" => Some(Self::X1a),
            "a2b" => Some(Self::A2b),
            _ => None,
        }
    }

    /// The name the engine and the CLI use.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::X4 => "x4",
            Self::X1a => "x1a",
            Self::A2b => "a2b",
        }
    }
}

/// The print contract: what the PDF is for, and what has to be true when it is written.
#[derive(Debug, Clone)]
pub struct PrintOptions {
    /// The declared standard (`x4` by default; `none` writes a plain PDF).
    pub standard: PdfStandard,
    /// Document bleed in millimetres, applied before export; 0 disables it.
    pub bleed_mm: f64,
    /// Printer's marks in the PDF (needs a bleed to sit in).
    pub marks: bool,
    /// Let the engine downsample images.
    pub compress_images: bool,
    /// Write a structure tree (stories as paragraphs, figures with alt text).
    pub tagged: bool,
    /// A digital profile lowers the resolution floor from 300 to 150 ppi.
    pub digital: bool,
}

impl Default for PrintOptions {
    fn default() -> Self {
        Self { standard: PdfStandard::X4, bleed_mm: 3.0, marks: true, compress_images: false, tagged: false, digital: false }
    }
}

impl PrintOptions {
    /// The bleed in points, which is what the engine takes.
    pub fn bleed_pt(&self) -> f64 {
        self.bleed_mm * 72.0 / 25.4
    }

    /// The resolution floor the preflight enforces for this profile.
    pub fn min_ppi(&self) -> u32 {
        if self.digital { 150 } else { 300 }
    }

    /// The preflight profile name.
    pub fn profile(&self) -> &'static str {
        if self.digital { "digital" } else { "print" }
    }
}

/// Where a build writes and how strict it is.
#[derive(Debug, Clone)]
pub struct BuildOptions {
    pub out_dir: PathBuf,
    pub export_pdf: bool,
    /// Write a reflowable EPUB beside the PDF (roadmap M5 W5.3).
    pub export_epub: bool,
    /// Write the self-contained HTML page beside the PDF (roadmap M5 W5.4).
    pub export_html: bool,
    pub save_document: bool,
    pub strict: bool,
    pub fixed_now: Option<i64>,
    pub print: PrintOptions,
    /// Optional local Add-ons directory (`%APPDATA%/DesignCraft/Addons` or CLI override) for
    /// resolving external `.pgsaddon` profiles, `extensions.json`, and templates.
    pub addons_dir: Option<PathBuf>,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            out_dir: PathBuf::from("dist"),
            export_pdf: true,
            export_epub: false,
            export_html: false,
            save_document: true,
            strict: false,
            fixed_now: None,
            print: PrintOptions::default(),
            addons_dir: None,
        }
    }
}

/// Why a build stopped.
#[derive(Debug)]
pub enum BuildError {
    Container(String),
    Stage(String),
    Engine(String),
    Preflight(String),
    Io(String),
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BuildError::Container(message) => write!(f, "container error: {message}"),
            BuildError::Stage(message) => write!(f, "staging error: {message}"),
            BuildError::Engine(message) => write!(f, "engine error: {message}"),
            BuildError::Preflight(message) => write!(f, "preflight error: {message}"),
            BuildError::Io(message) => write!(f, "I/O error: {message}"),
        }
    }
}

impl std::error::Error for BuildError {}

/// Compiles the .pubgen container at the given path and writes its outputs under opts.out_dir.
pub fn build_project(container: &Path, opts: &BuildOptions) -> Result<CompileReport, BuildError> {
    let started = Instant::now();
    let project = pubgen_core::open_pubgen(container).map_err(|e| BuildError::Container(e.to_string()))?;
    project.metadata.validate().map_err(BuildError::Container)?;
    let stage = StagedProject::stage(&project).map_err(|e| BuildError::Stage(e.to_string()))?;
    let mut host = match opts.fixed_now {
        Some(now) => HeadlessHost::new().with_fixed_now(now),
        None => HeadlessHost::new(),
    };
    let outcome = crate::executor::execute_project_with_addons(&mut host, &project, &stage, opts.addons_dir.as_deref())
        .map_err(BuildError::Engine)?;

    let print = &opts.print;
    let preflight = host
        .run("preflight.pubgen", json!({"profile": print.profile(), "minPpi": print.min_ppi()}))
        .map_err(|e| BuildError::Engine(format!("preflight.pubgen: {e}")))?;
    let mut errors = preflight_issues(&preflight, "error");
    let mut warnings = preflight_issues(&preflight, "warning");
    // A build with preflight errors still writes what it built, so the report can name what is
    // wrong and the caller can exit non-zero on it (the CLI exits 2). Strict is the exception: it
    // refuses before anything is written, so a strict build leaves no half-made output behind.
    if opts.strict && (!errors.is_empty() || !warnings.is_empty()) {
        let mut all = errors;
        all.extend(warnings.into_iter().map(|warning| format!("warning: {warning}")));
        return Err(BuildError::Preflight(format!("strict: {}", all.join("; "))));
    }

    // Content the project could not supply (a missing asset, a table that will not parse) makes the
    // publication incomplete. The report is still written and the document still saves, so the fault
    // can be inspected, but no PDF that looks finished is handed out.
    let incomplete: Vec<&DiagnosticItem> = outcome.diagnostics.iter().filter(|diagnostic| diagnostic.blocks_export()).collect();
    if opts.export_pdf {
        for diagnostic in &incomplete {
            errors.push(format!("export skipped: {} — the PDF was not written because the publication is incomplete", diagnostic.message));
        }
    }

    std::fs::create_dir_all(&opts.out_dir).map_err(|e| BuildError::Io(format!("{}: {e}", opts.out_dir.display())))?;
    let stem = container.file_stem().and_then(|s| s.to_str()).unwrap_or("publication");
    let mut outputs = OutputArtifacts::default();
    if opts.save_document {
        let path = opts.out_dir.join(format!("{stem}.designcraft"));
        let path = path.to_string_lossy().into_owned();
        host.run("file.saveAs", json!({"path": path})).map_err(|e| BuildError::Engine(format!("file.saveAs: {e}")))?;
        outputs.document = Some(path);
    }
    if opts.export_pdf && incomplete.is_empty() {
        if print.bleed_mm > 0.0 {
            // The engine works in points; the operator asks in millimetres.
            host.run("layout.documentSetup", json!({"bleed": print.bleed_pt()}))
                .map_err(|e| BuildError::Engine(format!("layout.documentSetup: {e}")))?;
        }
        let path = opts.out_dir.join(format!("{stem}.pdf"));
        let path = path.to_string_lossy().into_owned();
        let result = host
            .run(
                "file.exportPdf",
                json!({
                    "path": path,
                    "standard": print.standard.as_str(),
                    "bleed": print.bleed_mm > 0.0,
                    "marks": print.marks && print.bleed_mm > 0.0,
                    "compressImages": print.compress_images,
                    "tagged": print.tagged,
                    "title": project.metadata.title,
                    "created": host.now_unix(),
                }),
            )
            .map_err(|e| BuildError::Engine(format!("file.exportPdf: {e}")))?;
        // AGENTS rule 15: what the export could not do belongs in the report, not in a dropped result.
        warnings.extend(named_issues(&result, "warnings", "file.exportPdf"));
        outputs.pdf = Some(path);
    }

    // Reach: the same chapters in the channels an EPUB or HTML reader opens (roadmap M5 W5.3/W5.4).
    // A channel the caller asked for follows the PDF's rule: it is written for a complete
    // publication, and a request that produced nothing is named in the report instead of dropped.
    if opts.export_epub && !incomplete.is_empty() {
        errors.push("export skipped: the EPUB was not written because the publication is incomplete".to_string());
    }
    if opts.export_html && !incomplete.is_empty() {
        errors.push("export skipped: the HTML was not written because the publication is incomplete".to_string());
    }
    if opts.export_epub && incomplete.is_empty() {
        let path = opts.out_dir.join(format!("{stem}.epub"));
        let path = path.to_string_lossy().into_owned();
        // One content file per Heading 1 keeps a chapter card a chapter in the reader's table of
        // contents; the identifier is derived from the project, so two builds of one project match.
        let result = host
            .run(
                "file.exportEpub",
                json!({
                    "path": path,
                    "title": project.metadata.title,
                    "language": language_tag(&project.metadata.language),
                    "identifier": format!("urn:pubgen:{stem}"),
                    "split": {"style": "Heading 1"},
                }),
            )
            .map_err(|e| BuildError::Engine(format!("file.exportEpub: {e}")))?;
        warnings.extend(named_issues(&result, "warnings", "file.exportEpub"));
        outputs.epub = Some(path);
    }
    if opts.export_html && incomplete.is_empty() {
        let path = opts.out_dir.join(format!("{stem}.html"));
        let path = path.to_string_lossy().into_owned();
        let result = host
            .run(
                "file.exportHtml",
                json!({
                    "path": path,
                    "title": project.metadata.title,
                    "language": language_tag(&project.metadata.language),
                }),
            )
            .map_err(|e| BuildError::Engine(format!("file.exportHtml: {e}")))?;
        warnings.extend(named_issues(&result, "warnings", "file.exportHtml"));
        outputs.html = Some(path);
    }

    let text_hash = host.doc().map(|d| pubgen_core::report::compute_text_hash(&d.doc));
    let ExecOutcome { pages, chapters, diagnostics, warnings: exec_warnings } = outcome;
    warnings.extend(exec_warnings);
    // A build that could not draw a card is not a plain success. The status is machine-readable, so
    // a caller sees partial output without reading the diagnostics.
    let partial = diagnostics.iter().any(|d| d.severity == DiagnosticSeverity::Warning) || !warnings.is_empty();
    let status = if !errors.is_empty() {
        "failed"
    } else if partial {
        "partial"
    } else {
        "success"
    };
    Ok(CompileReport {
        status: status.into(),
        compiler_version: env!("CARGO_PKG_VERSION").into(),
        // Both versions are this crate's own; the compiler no longer names a DesignCraft release
        // it was not built against.
        designcraft_version: env!("CARGO_PKG_VERSION").into(),
        pages,
        text_hash,
        chapters,
        outputs,
        elapsed_ms: started.elapsed().as_millis() as u64,
        warnings,
        errors,
        diagnostics,
    })
}

/// The language tag an EPUB or HTML file declares.
fn language_tag(language: &Language) -> &'static str {
    match language {
        Language::Id => "id",
        Language::En => "en",
        // A bilingual publication carries both; the document language is the Indonesian half.
        Language::IdEn => "id",
    }
}

/// The messages of a preflight result with the given severity, tagged with where they came from.
fn preflight_issues(result: &Value, severity: &str) -> Vec<String> {
    if let Some(items) = result.get("issues").and_then(Value::as_array)
        && !items.is_empty()
    {
        return items
            .iter()
            .filter(|issue| issue.get("severity").and_then(Value::as_str) == Some(severity))
            .filter_map(|issue| issue.get("message").and_then(Value::as_str).map(|m| format!("preflight: {}", located(issue, m))))
            .collect();
    }
    if severity != "error" {
        return Vec::new();
    }
    // Older preflight results only carry the two counters.
    let count = result.get("errors").and_then(Value::as_u64).unwrap_or(0);
    if count == 0 { Vec::new() } else { vec![format!("preflight reported {count} error(s)")] }
}

/// A preflight message with the rule, the page and the item the engine blamed, when it named
/// them: a report the operator can act on, not just a sentence.
fn located(issue: &Value, message: &str) -> String {
    let mut text = String::new();
    if let Some(kind) = issue.get("kind").and_then(Value::as_str) {
        text.push_str(kind);
        text.push_str(": ");
    }
    if let Some(page) = issue.get("page").and_then(Value::as_u64) {
        text.push_str(&format!("page {}: ", page + 1));
    }
    text.push_str(message);
    if let Some(item) = issue.get("item").and_then(Value::as_u64) {
        text.push_str(&format!(" (item {item})"));
    }
    text
}

/// The string entries of an array field, tagged with where they came from.
fn named_issues(result: &Value, field: &str, source: &str) -> Vec<String> {
    // An absent field means the command reported none — an empty list, not a swallowed failure.
    let Some(items) = result.get(field).and_then(Value::as_array) else {
        return Vec::new();
    };
    items.iter().filter_map(Value::as_str).map(|message| format!("{source}: {message}")).collect()
}

/// The report as pretty JSON.
pub fn report_to_json(report: &CompileReport) -> Result<String, BuildError> {
    serde_json::to_string_pretty(report).map_err(|e| BuildError::Io(e.to_string()))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("create dir {}: {e}", dst.display()))?;
    for entry in std::fs::read_dir(src).map_err(|e| format!("read dir {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &target)?;
        } else {
            std::fs::copy(&path, &target).map_err(|e| format!("copy {} -> {}: {e}", path.display(), target.display()))?;
        }
    }
    Ok(())
}

/// Compiles a synthetic sample publication (or an optional custom `.pubgen` container override)
/// using the add-on at `target` (either an unpacked add-on directory or a `.pgsaddon` archive)
/// and writes the preview `.pubgen`, `.designcraft`, and `.pdf` into `out_dir`.
pub fn preview_addon_project(target: &Path, out_dir: &Path, language: Language) -> Result<CompileReport, String> {
    preview_addon_project_with_sample(target, out_dir, language, None)
}

/// Same as [`preview_addon_project`], optionally overriding the synthetic sample with a
/// user-supplied `.pubgen` project file whose `profile_id` is pointed at the add-on.
pub fn preview_addon_project_with_sample(
    target: &Path,
    out_dir: &Path,
    language: Language,
    custom_pubgen: Option<&Path>,
) -> Result<CompileReport, String> {
    let tmp_addons = crate::stage::create_staging_temp_dir().map_err(|e| format!("create temp addons dir: {e}"))?;
    let addon = if target.is_file() {
        pubgen_core::addons::install_addon_zip(target, tmp_addons.path()).map_err(|e| format!("unpack add-on archive: {e}"))?
    } else if target.is_dir() {
        let checked = pubgen_core::addons::load_addon_dir(target, false).map_err(|e| format!("load add-on dir: {e}"))?;
        let dest = tmp_addons.path().join(&checked.manifest.id);
        copy_dir_recursive(target, &dest)?;
        pubgen_core::addons::load_addon_dir(&dest, false).map_err(|e| format!("reload staged add-on: {e}"))?
    } else {
        return Err(format!("add-on path does not exist: {}", target.display()));
    };

    let Some(profile) = addon.profile.as_ref() else {
        return Err(format!("add-on `{}` does not provide a `profile.json` to preview-compile", addon.manifest.id));
    };

    std::fs::create_dir_all(out_dir).map_err(|e| format!("create preview output dir {}: {e}", out_dir.display()))?;
    let sample_path = out_dir.join(format!("{}_preview.pubgen", addon.manifest.id));
    if let Some(custom) = custom_pubgen {
        let mut opened = pubgen_core::open_pubgen(custom).map_err(|e| format!("open sample {}: {e}", custom.display()))?;
        opened.metadata.profile_id = addon.manifest.id.clone();
        opened.metadata.language = language;
        opened.content.attach_addon_snapshot(Some(tmp_addons.path()), &addon.manifest.id);
        pubgen_core::save_pubgen(&sample_path, &opened.manifest, &opened.metadata, &opened.glossary, &opened.tm, &opened.content)
            .map_err(|e| format!("stage custom sample {}: {e}", sample_path.display()))?;
    } else {
        pubgen_core::addon_authoring::write_synthetic_sample_pubgen(profile, Some(&addon.extensions), language, &sample_path)?;
    }

    let opts = BuildOptions {
        out_dir: out_dir.to_path_buf(),
        export_pdf: true,
        export_epub: false,
        export_html: false,
        save_document: true,
        strict: false,
        fixed_now: None,
        print: PrintOptions { digital: true, marks: false, bleed_mm: 0.0, ..PrintOptions::default() },
        addons_dir: Some(tmp_addons.path().to_path_buf()),
    };
    build_project(&sample_path, &opts).map_err(|e| e.to_string())
}
