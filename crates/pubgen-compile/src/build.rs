//! One-shot build: container in, saved document and PDF out.

use crate::executor::{ExecOutcome, execute_project};
use crate::host::{CompileHost, HeadlessHost};
use crate::stage::StagedProject;
use pubgen_core::{CompileReport, DiagnosticSeverity, OutputArtifacts};
use serde_json::{Value, json};
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Where a build writes and how strict it is.
#[derive(Debug, Clone)]
pub struct BuildOptions {
    pub out_dir: PathBuf,
    pub export_pdf: bool,
    pub save_document: bool,
    pub strict: bool,
    pub fixed_now: Option<i64>,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self { out_dir: PathBuf::from("dist"), export_pdf: true, save_document: true, strict: false, fixed_now: None }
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
    let outcome = execute_project(&mut host, &project, &stage).map_err(BuildError::Engine)?;

    let preflight =
        host.run("preflight.pubgen", json!({"profile": "print", "minPpi": 300})).map_err(|e| BuildError::Engine(format!("preflight.pubgen: {e}")))?;
    let errors = preflight_errors(&preflight);
    if !errors.is_empty() && opts.strict {
        return Err(BuildError::Preflight(errors.join("; ")));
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
    if opts.export_pdf {
        let path = opts.out_dir.join(format!("{stem}.pdf"));
        let path = path.to_string_lossy().into_owned();
        host.run("file.exportPdf", json!({"path": path, "standard": "x4", "title": project.metadata.title, "created": host.now_unix()}))
            .map_err(|e| BuildError::Engine(format!("file.exportPdf: {e}")))?;
        outputs.pdf = Some(path);
    }

    let ExecOutcome { pages, chapters, diagnostics, warnings } = outcome;
    // AGENTS rule 15: a build that could not draw a card is not a plain success. The status is
    // machine-readable, so a caller sees partial output without reading the diagnostics.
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
        chapters,
        outputs,
        elapsed_ms: started.elapsed().as_millis() as u64,
        warnings,
        errors,
        diagnostics,
    })
}

/// The error messages of a preflight.pubgen result.
fn preflight_errors(result: &Value) -> Vec<String> {
    let issues: Vec<String> = result
        .get("issues")
        .and_then(Value::as_array)
        .map(|issues| {
            issues
                .iter()
                .filter(|issue| issue.get("severity").and_then(Value::as_str) == Some("error"))
                .filter_map(|issue| issue.get("message").and_then(Value::as_str).map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if !issues.is_empty() {
        return issues;
    }
    let count = result.get("errors").and_then(Value::as_u64).unwrap_or(0);
    if count == 0 { Vec::new() } else { vec![format!("preflight reported {count} error(s)")] }
}

/// The report as pretty JSON.
pub fn report_to_json(report: &CompileReport) -> Result<String, BuildError> {
    serde_json::to_string_pretty(report).map_err(|e| BuildError::Io(e.to_string()))
}
