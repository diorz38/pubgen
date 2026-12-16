//! Headless DesignCraft publication compiler.
//!
//! ```text
//! pubgen-cli build <PROJECT.pubgen> [OPTIONS]
//! pubgen-cli ingest <WORKBOOK.xlsx> --out <PROJECT.pubgen>
//! pubgen-cli compile <MANIFEST> [OPTIONS]
//! pubgen-cli info <MANIFEST>
//! pubgen-cli validate <MANIFEST>
//! pubgen-cli translate <PROJECT.pubgen> [OPTIONS]
//! pubgen-cli catalog <PROJECT.pubgen> --catalog <FILE.csv> [--write] [--json]
//! pubgen-cli profiles
//! pubgen-cli addon <new|check|preview|pack> ...
//! pubgen-cli --version
//! ```
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod runtime;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use designcraft_translate::mask::{mask as mask_text, unmask_tolerant};
use designcraft_translate::{Lang, OnlineTranslator};
use pubgen_compile::{BuildError, BuildOptions, PdfStandard, PrintOptions, build_project, preview_addon_project, report_to_json};
use pubgen_core::addon_authoring::{AddonKind, CheckSeverity, ScaffoldOptions, check_addon, pack_addon, scaffold_addon};
use pubgen_core::catalog::{CatalogMapping, CatalogRole};
use pubgen_core::csv_matrix::{detect_delimiter, parse_csv_content_with_delim};
use pubgen_core::glossary_fix;
use pubgen_core::translation::{TmEntry, TmOrigin, TranslationMemory, now_stamp};
use pubgen_core::translation_units::{TransUnit, collect_units};
use pubgen_core::workspace::Glossary;
use pubgen_core::workspace_validation::WorkspaceDraft;
use pubgen_core::{ProfileId, ProfileService};
use runtime::{CliDesignCraftRuntime, DesignCraftRuntime, MockDesignCraftRuntime};
use serde::Serialize;
use serde_json::{Value, json};

const USAGE: &str = "\
usage: pubgen-cli build <PROJECT.pubgen> [OPTIONS]
       pubgen-cli ingest <WORKBOOK.xlsx> --out <PROJECT.pubgen>
       pubgen-cli compile <MANIFEST> [OPTIONS]
       pubgen-cli info <MANIFEST>
       pubgen-cli validate <MANIFEST>
       pubgen-cli translate <PROJECT.pubgen> [OPTIONS]
       pubgen-cli catalog <PROJECT.pubgen> --catalog <FILE.csv> [--write] [--json]
       pubgen-cli profiles
       pubgen-cli addon <new|check|preview|pack> [OPTIONS]
       pubgen-cli --version

Build options (headless, no designcraft binary):
  --out <DIR>                Directory for the artifacts (default: dist)
  --no-pdf                   Do not export a PDF
  --no-document              Do not save the .designcraft document
  --epub                     Also write a reflowable EPUB beside the PDF
  --html                     Also write the self-contained HTML page beside the PDF
  --standard <NAME>          PDF standard: x4 (default), x1a, a2b or none
  --bleed-mm <MM>            Document bleed in millimetres (default: 3; 0 disables bleed and marks)
  --no-marks                 Do not write printer's marks
  --compress-images          Let the engine downsample images
  --tagged                   Write a tagged (structured) PDF
  --digital                  Digital profile: 150 ppi floor instead of 300
  --strict                   Stop before writing anything when the preflight reports an error
  --allow-preflight-errors   Exit 0 even when the preflight reports an error
  --json                     Print the compile report as JSON on stdout
  --addons-dir <DIR>         Override add-ons directory (defaults to system DesignCraft/Addons)
  --no-addons                Compile using built-in profiles and assets only
  --report <PATH>            Also write the compile report JSON to this path

Compile options:
  --pdf <PATH>               Export PDF to specified path
  --output-dir <DIR>         Directory to store output artifacts
  --json                     Output structured JSON report to stdout
  --dry-run                  Simulate compilation without launching DesignCraft
  --designcraft-exe <PATH>   Explicit path to pubgen-enabled designcraft binary
  --timeout <SECONDS>        Connection/compile timeout in seconds (default: 30)
  --profile <PROFILE_ID>     Override publication profile (bps_brs, bps_dda, generic_book, generic_report)

Catalog options:
  --catalog <PATH>           The catalog CSV/TSV whose header row names the columns
  --write                    Store the derived mapping in the container's manifest
  --force                    With --write, accept losing entries the writer does not model
  --json                     Print the derived mapping as JSON on stdout

Translate options:
  --provider <NAME>          groq, custom or local (offline is not built into this CLI)
  --base-url <URL>           OpenAI-compatible endpoint (required for custom and local)
  --model <ID>               Model id (required)
  --key-env <VARIABLE>       Environment variable holding the API key (required for groq and custom)
  --dry-run                  Report the units without calling the provider or writing the package
";

const PUBGEN_DESIGNCRAFT_EXE: &str = "PUBGEN_DESIGNCRAFT_EXE";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("--version" | "-V") => {
            println!("pubgen-cli {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Some("build") => report(run_build(&args[1..])),
        Some("ingest") => report(run_ingest(&args[1..])),
        Some("compile") => report(run_compile(&args[1..])),
        Some("info") => report(run_info(&args[1..])),
        Some("validate") => report(run_validate(&args[1..])),
        Some("translate") => {
            report(parse_translate_args(&args[1..]).and_then(|translate| run_translate(&translate)).and_then(print_translate_report))
        }
        Some("catalog") => report(run_catalog(&args[1..])),
        Some("profiles") => report(run_profiles()),
        Some("addon") => report(run_addon(&args[1..])),
        _ => {
            eprintln!("{USAGE}");
            1
        }
    };
    std::process::exit(code);
}

/// Why a command stopped, and the exit code that says so.
enum CliError {
    /// Anything that is not a preflight verdict.
    Fail(String),
    /// The preflight gate: errors, or the warnings `--strict` turns into errors (exit 2).
    Preflight(String),
}

impl CliError {
    fn code(&self) -> i32 {
        match self {
            Self::Fail(_) => 1,
            Self::Preflight(_) => 2,
        }
    }
}

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Fail(message) | Self::Preflight(message) => write!(f, "{message}"),
        }
    }
}

impl From<String> for CliError {
    fn from(message: String) -> Self {
        Self::Fail(message)
    }
}

impl From<&str> for CliError {
    fn from(message: &str) -> Self {
        Self::Fail(message.to_string())
    }
}

fn report<E: Into<CliError>>(r: Result<(), E>) -> i32 {
    match r {
        Ok(()) => 0,
        Err(e) => {
            let e = e.into();
            eprintln!("pubgen-cli: {e}");
            e.code()
        }
    }
}

/// CLI options for the `compile` command.
#[derive(Default)]
struct CompileOptions {
    manifest: Option<PathBuf>,
    pdf: Option<String>,
    output_dir: Option<PathBuf>,
    json_output: bool,
    dry_run: bool,
    designcraft_exe: Option<PathBuf>,
    timeout_secs: Option<u64>,
    profile: Option<String>,
}

fn parse_compile_options(args: &[String]) -> Result<CompileOptions, String> {
    let mut opts = CompileOptions::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--pdf" => {
                i = i.saturating_add(1);
                opts.pdf = Some(args.get(i).filter(|s| !s.starts_with('-')).cloned().ok_or("--pdf needs a path")?);
            }
            "--output-dir" => {
                i = i.saturating_add(1);
                let dir_str = args.get(i).filter(|s| !s.starts_with('-')).ok_or("--output-dir needs a path")?;
                opts.output_dir = Some(PathBuf::from(dir_str));
            }
            "--json" => {
                opts.json_output = true;
            }
            "--dry-run" => {
                opts.dry_run = true;
            }
            "--designcraft-exe" => {
                i = i.saturating_add(1);
                let exe_str = args.get(i).filter(|s| !s.starts_with('-')).ok_or("--designcraft-exe needs a path")?;
                opts.designcraft_exe = Some(PathBuf::from(exe_str));
            }
            "--timeout" => {
                i = i.saturating_add(1);
                let sec_str = args.get(i).filter(|s| !s.starts_with('-')).ok_or("--timeout needs seconds")?;
                let secs = sec_str.parse::<u64>().map_err(|_| "--timeout must be a positive integer")?;
                opts.timeout_secs = Some(secs);
            }
            "--profile" => {
                i = i.saturating_add(1);
                opts.profile = Some(args.get(i).filter(|s| !s.starts_with('-')).cloned().ok_or("--profile needs a profile ID")?);
            }
            a if a.starts_with('-') => return Err(format!("unknown option {a}")),
            a if opts.manifest.is_none() => opts.manifest = Some(PathBuf::from(a)),
            a => return Err(format!("unexpected argument {a}")),
        }
        i = i.saturating_add(1);
    }
    Ok(opts)
}

/// CLI options for the `build` command.
struct BuildCliOptions {
    project: Option<PathBuf>,
    out_dir: PathBuf,
    pdf: bool,
    epub: bool,
    html: bool,
    document: bool,
    strict: bool,
    allow_preflight_errors: bool,
    json_output: bool,
    report_path: Option<PathBuf>,
    addons_dir: Option<PathBuf>,
    no_addons: bool,
    /// The print contract handed to the compiler. `PdfStandard` has no `Default`, so this struct
    /// does not derive one either.
    print: PrintOptions,
}

impl Default for BuildCliOptions {
    fn default() -> Self {
        Self {
            project: None,
            out_dir: PathBuf::from("dist"),
            pdf: true,
            epub: false,
            html: false,
            document: true,
            strict: false,
            allow_preflight_errors: false,
            json_output: false,
            report_path: None,
            addons_dir: None,
            no_addons: false,
            print: PrintOptions::default(),
        }
    }
}

/// `ingest <WORKBOOK.xlsx> [--out <PROJECT.pubgen>]`: ingest an Excel manifest workbook into a `.pubgen` container.
fn run_ingest(args: &[String]) -> Result<(), CliError> {
    let mut xlsx: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut name_override: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" | "-o" => {
                i = i.saturating_add(1);
                let p = args.get(i).filter(|s| !s.starts_with('-')).ok_or("--out needs a .pubgen path")?;
                out = Some(PathBuf::from(p));
            }
            "--name" => {
                i = i.saturating_add(1);
                let n = args.get(i).filter(|s| !s.starts_with('-')).ok_or("--name needs a project name")?;
                name_override = Some(n.clone());
            }
            a if a.starts_with('-') => return Err(CliError::Fail(format!("unknown option {a}"))),
            a if xlsx.is_none() => xlsx = Some(PathBuf::from(a)),
            a => return Err(CliError::Fail(format!("unexpected argument {a}"))),
        }
        i = i.saturating_add(1);
    }

    let xlsx_path = xlsx.ok_or("missing WORKBOOK.xlsx")?;
    if !xlsx_path.is_file() {
        return Err(CliError::Fail(format!("{}: no such file", xlsx_path.display())));
    }
    let out_path = out.unwrap_or_else(|| xlsx_path.with_extension("pubgen"));
    if let Some(parent) = out_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let project_name = name_override.unwrap_or_else(|| {
        xlsx_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("publication")
            .to_string()
    });
    let ingest = pubgen_core::excel::ingest_workbook(&xlsx_path).map_err(|e| format!("ingest {}: {e}", xlsx_path.display()))?;
    let card_count = ingest.metadata.cards.len();
    let profile_id = ingest.profile_id.clone();
    let opened = pubgen_core::opened_project_from_ingest_v3(project_name, ingest).map_err(CliError::Fail)?;
    pubgen_core::save_pubgen(
        &out_path,
        &opened.manifest,
        &opened.metadata,
        &opened.glossary,
        &opened.tm,
        &opened.content,
    )
    .map_err(|e| format!("save {}: {e}", out_path.display()))?;
    println!("ingested {} -> {} ({} cards, profile={})", xlsx_path.display(), out_path.display(), card_count, profile_id);
    Ok(())
}

/// `build <PROJECT.pubgen> [OPTIONS]`: compile a publication with no GUI binary.
fn run_build(args: &[String]) -> Result<(), CliError> {
    let mut opts = BuildCliOptions::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" | "--output-dir" => {
                i = i.saturating_add(1);
                let dir = args.get(i).filter(|s| !s.starts_with('-')).ok_or("--out needs a directory")?;
                opts.out_dir = PathBuf::from(dir);
            }
            "--no-pdf" => opts.pdf = false,
            "--epub" => opts.epub = true,
            "--html" => opts.html = true,
            "--no-document" => opts.document = false,
            "--standard" => {
                i = i.saturating_add(1);
                let name = args.get(i).filter(|s| !s.starts_with('-')).ok_or("--standard needs x4, x1a, a2b or none")?;
                opts.print.standard =
                    PdfStandard::parse(name).ok_or_else(|| CliError::Fail(format!("--standard {name}: expected x4, x1a, a2b or none")))?;
            }
            "--bleed-mm" => {
                i = i.saturating_add(1);
                let mm = args.get(i).filter(|s| !s.starts_with('-')).ok_or("--bleed-mm needs a number of millimetres")?;
                opts.print.bleed_mm = mm.parse::<f64>().map_err(|_| CliError::Fail(format!("--bleed-mm {mm}: expected a number")))?;
            }
            "--no-marks" => opts.print.marks = false,
            "--compress-images" => opts.print.compress_images = true,
            "--tagged" => opts.print.tagged = true,
            "--digital" => opts.print.digital = true,
            "--strict" => opts.strict = true,
            "--allow-preflight-errors" => opts.allow_preflight_errors = true,
            "--json" => opts.json_output = true,
            "--report" => {
                i = i.saturating_add(1);
                let path = args.get(i).filter(|s| !s.starts_with('-')).ok_or("--report needs a path")?;
                opts.report_path = Some(PathBuf::from(path));
            }
            "--addons-dir" => {
                i = i.saturating_add(1);
                let dir = args.get(i).filter(|s| !s.starts_with('-')).ok_or("--addons-dir needs a directory")?;
                opts.addons_dir = Some(PathBuf::from(dir));
            }
            "--no-addons" => opts.no_addons = true,
            a if a.starts_with('-') => return Err(CliError::Fail(format!("unknown option {a}"))),
            a if opts.project.is_none() => opts.project = Some(PathBuf::from(a)),
            a => return Err(CliError::Fail(format!("unexpected argument {a}"))),
        }
        i = i.saturating_add(1);
    }

    let project = opts.project.ok_or("missing PROJECT.pubgen")?;
    if !project.is_file() {
        return Err(CliError::Fail(format!("{}: no such file", project.display())));
    }

    let started = Instant::now();
    let addons_dir = if opts.no_addons {
        None
    } else {
        opts.addons_dir.clone().or_else(pubgen_core::addons::default_addons_dir)
    };
    let build = BuildOptions {
        out_dir: opts.out_dir.clone(),
        export_pdf: opts.pdf,
        export_epub: opts.epub,
        export_html: opts.html,
        save_document: opts.document,
        strict: opts.strict,
        fixed_now: None,
        print: opts.print.clone(),
        addons_dir,
    };
    let report = match build_project(&project, &build) {
        Ok(report) => report,
        // `strict` is the only preflight verdict that stops the compiler before it writes anything.
        Err(BuildError::Preflight(message)) => {
            if opts.allow_preflight_errors {
                eprintln!("pubgen-cli: preflight: {message} (allowed)");
                return Ok(());
            }
            return Err(CliError::Preflight(message));
        }
        Err(e) => return Err(CliError::Fail(e.to_string())),
    };

    let json = report_to_json(&report).map_err(|e| e.to_string())?;
    if let Some(path) = &opts.report_path {
        std::fs::write(path, &json).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if opts.json_output {
        println!("{json}");
    } else {
        let elapsed = if report.elapsed_ms == 0 { started.elapsed().as_millis() as u64 } else { report.elapsed_ms };
        println!("built {} in {} ms: {} pages, {} chapters [{}]", project.display(), elapsed, report.pages, report.chapters.len(), report.status);
        if let Some(doc) = &report.outputs.document {
            println!("  document: {doc}");
        }
        if let Some(pdf) = &report.outputs.pdf {
            println!("  pdf: {pdf}");
        }
        for w in &report.warnings {
            eprintln!("  warning: {w}");
        }
        for d in &report.diagnostics {
            eprintln!("  {:?}: [{}] {}", d.severity, d.stage, d.message);
        }
        for e in &report.errors {
            eprintln!("  error: {e}");
        }
    }

    if !report.errors.is_empty() && !opts.allow_preflight_errors {
        return Err(CliError::Preflight(format!("preflight reported {} error(s); see above or --allow-preflight-errors", report.errors.len())));
    }
    // A strict build also fails on warnings the executor and the export produce after the
    // compiler's own preflight gate.
    if opts.strict && !opts.allow_preflight_errors && (!report.warnings.is_empty() || report.status == "partial") {
        return Err(CliError::Preflight(format!("--strict: {} warning(s), status {}", report.warnings.len(), report.status)));
    }
    Ok(())
}

/// `compile <MANIFEST> [OPTIONS]`: the legacy manifest path. It needs a running designcraft
/// binary, so it is deprecated in favour of `build <PROJECT.pubgen>`, which compiles in-process.
fn run_compile(args: &[String]) -> Result<(), String> {
    eprintln!("pubgen-cli: compile is deprecated; use: pubgen-cli build <PROJECT.pubgen> [--out DIR]");
    let opts = parse_compile_options(args)?;
    let manifest = opts.manifest.ok_or("missing MANIFEST (pubgen_project.json)")?;
    if !manifest.is_file() {
        return Err(format!("{}: no such file", manifest.display()));
    }

    // Validate override profile if provided
    if let Some(ref prof_str) = opts.profile
        && ProfileService::resolve(prof_str).is_none()
    {
        return Err(format!("unknown publication profile `{prof_str}`. Run `pubgen-cli profiles` to list known profiles."));
    }

    let timeout = Duration::from_secs(opts.timeout_secs.unwrap_or(30));
    let started = Instant::now();

    // Prepare parameters for pubgen.compileProject
    let mut params = json!({"path": manifest.to_string_lossy()});
    if let Some(ref pdf) = opts.pdf {
        params["pdf"] = json!(pdf);
    }
    if let Some(ref out_dir) = opts.output_dir {
        params["outputDir"] = json!(out_dir.to_string_lossy());
    }
    if let Some(ref prof) = opts.profile {
        params["profile"] = json!(prof);
    }

    let report = if opts.dry_run {
        let mut mock = MockDesignCraftRuntime::default();
        mock.execute("pubgen.compileProject", params)?
    } else {
        let candidates = if let Some(ref explicit) = opts.designcraft_exe {
            if !explicit.is_file() {
                return Err(format!("specified designcraft executable not found: {}", explicit.display()));
            }
            vec![explicit.clone()]
        } else {
            resolve_candidates()
        };

        let mut tried = Vec::new();
        let mut active_runtime: Option<CliDesignCraftRuntime> = None;

        for exe in &candidates {
            match CliDesignCraftRuntime::spawn(exe, timeout) {
                Ok(mut rt) => {
                    let caps = rt.capabilities().unwrap_or_default();
                    if caps.iter().any(|c| c == "pubgen.compileProject") {
                        active_runtime = Some(rt);
                        break;
                    }
                    tried.push(format!("{} (no pubgen.compileProject)", exe.display()));
                }
                Err(e) => {
                    tried.push(format!("{} ({e})", exe.display()));
                }
            }
        }

        let Some(mut rt) = active_runtime else {
            return Err(format!(
                "no pubgen-enabled designcraft found (tried: {}); build one with `cargo build -p designcraft --features pubgen` or set {PUBGEN_DESIGNCRAFT_EXE}",
                tried.join("; ")
            ));
        };

        rt.execute("pubgen.compileProject", params)?
    };

    let pages = report.get("pages").and_then(Value::as_u64).unwrap_or(0);
    let chapter_count = report.get("chapters").and_then(Value::as_array).map_or(0, Vec::len);

    if opts.json_output {
        let json_str = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
        println!("{json_str}");
    } else {
        let elapsed = report.get("elapsedMs").and_then(Value::as_u64).unwrap_or_else(|| started.elapsed().as_millis() as u64);

        if opts.dry_run {
            println!("[DRY RUN] plan validated for {}", manifest.display());
        } else {
            println!("compiled {} in {} ms: {} pages, {} chapters", manifest.display(), elapsed, pages, chapter_count);
        }

        if let Some(doc) = report.get("document").and_then(Value::as_str) {
            println!("  document: {doc}");
        }
        if let Some(out) = report.get("pdf").and_then(Value::as_str) {
            println!("  pdf: {out}");
        }
        for w in report.get("warnings").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
            eprintln!("  warning: {}", w.as_str().unwrap_or("?"));
        }
    }

    if pages == 0 && !opts.dry_run {
        return Err("compile produced no pages".into());
    }

    Ok(())
}

/// `info <MANIFEST>`.
fn run_info(args: &[String]) -> Result<(), String> {
    let manifest = manifest_arg(args)?;
    let v = read_json(&manifest)?;
    println!("pubgen_project.json (version {})", v.get("version").and_then(Value::as_u64).unwrap_or(0));
    println!("  title: {}", v.get("publicationTitle").and_then(Value::as_str).unwrap_or("Untitled"));
    println!("  bilingual: {}", v.get("bilingual").and_then(Value::as_bool).unwrap_or(false));
    println!("  profile: {}", v.get("profile").and_then(Value::as_str).unwrap_or("(embedded or default)"));
    println!("  chapters: {}", v.get("chapters").and_then(Value::as_array).map(Vec::len).unwrap_or(0));
    println!("  pdf export: {}", v.pointer("/build/exportPdf").and_then(Value::as_bool).unwrap_or(false));
    Ok(())
}

/// `validate <MANIFEST>`: JSON parses, chapters resolve against the manifest folder.
fn run_validate(args: &[String]) -> Result<(), String> {
    let manifest = manifest_arg(args)?;
    let v = read_json(&manifest)?;
    let dir = manifest.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    let chapters = v.get("chapters").and_then(Value::as_array).ok_or("missing `chapters` array")?;
    if chapters.is_empty() {
        return Err("manifest has no chapters".into());
    }
    for (i, c) in chapters.iter().enumerate() {
        let num = c.get("chapter").and_then(Value::as_u64).unwrap_or((i + 1) as u64);
        let path = c.get("path").and_then(Value::as_str).unwrap_or_default();
        let state = if path.is_empty() {
            "no path".to_string()
        } else if dir.join(path).is_file() {
            "found".to_string()
        } else {
            "MISSING".to_string()
        };
        println!("  chapter {num}: {} — {state}", c.get("title").and_then(Value::as_str).unwrap_or(path));
        if state == "MISSING" {
            return Err(format!("chapter {num} source not found: {}", dir.join(path).display()));
        }
    }
    println!(
        "  version-2 recipe: profileData={}, generateSettings={}, pagePlan={}",
        v.get("profileData").is_some(),
        v.get("generateSettings").is_some(),
        v.get("pagePlan").is_some()
    );
    Ok(())
}

/// `profiles`: lists known canonical profiles.
fn run_profiles() -> Result<(), String> {
    println!("Available Publication Profiles:");
    let profiles = [ProfileId::BpsBrs, ProfileId::BpsDda, ProfileId::GenericBook, ProfileId::GenericReport];
    for p in &profiles {
        let prof = ProfileService::for_id(*p);
        println!(
            "  • {:<16} — {} (Paper: {}, Margins: T:{} B:{} L:{} R:{} mm, Facing: {})",
            p.id_str(),
            p.label(),
            prof.geometry.paper_size,
            prof.geometry.margin_top_mm,
            prof.geometry.margin_bottom_mm,
            prof.geometry.margin_left_mm,
            prof.geometry.margin_right_mm,
            if prof.geometry.facing_pages { "Yes" } else { "No" },
        );
    }
    Ok(())
}

/// `addon <new|check|preview|pack>`: scaffolds, validates, preview-compiles, and packs `.pgsaddon` bundles.
fn run_addon(args: &[String]) -> Result<(), String> {
    const ADDON_USAGE: &str = "\
usage: pubgen-cli addon new <ID> [--name <NAME>] [--kind <publication|maps|covers|themes|glossary|ai>] [--author <AUTHOR>] [--out <DIR>] [--json]
       pubgen-cli addon check <DIR_OR_PGSADDON> [--strict] [--json]
       pubgen-cli addon preview <DIR_OR_PGSADDON> [--out <DIR>] [--lang <id|en|id_en>] [--json]
       pubgen-cli addon pack <DIR> [--out <DIR>] [--market-base-url <URL>] [--json]";

    let Some(sub) = args.first().map(String::as_str) else {
        return Err(ADDON_USAGE.to_string());
    };
    let rest = &args[1..];
    match sub {
        "new" => run_addon_new(rest),
        "check" => run_addon_check(rest),
        "preview" => run_addon_preview(rest),
        "pack" => run_addon_pack(rest),
        "-h" | "--help" | "help" => {
            println!("{ADDON_USAGE}");
            Ok(())
        }
        other => Err(format!("unknown `addon` subcommand `{other}`\n{ADDON_USAGE}")),
    }
}

fn opt_flag_value(args: &[String], flag: &str) -> Result<Option<String>, String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == flag {
            let val = args.get(i + 1).ok_or_else(|| format!("{flag} requires a value"))?;
            return Ok(Some(val.clone()));
        }
        i += 1;
    }
    Ok(None)
}

fn positional_arg(args: &[String], value_flags: &[&str]) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if value_flags.contains(&a.as_str()) {
            i += 2;
            continue;
        }
        if a.starts_with("--") {
            i += 1;
            continue;
        }
        return Some(a.clone());
    }
    None
}

fn run_addon_new(args: &[String]) -> Result<(), String> {
    let id = positional_arg(args, &["--name", "--kind", "--author", "--out", "--note"])
        .ok_or_else(|| "addon new requires an add-on <ID> (e.g. `instansi_laporan`)".to_string())?;
    let name = opt_flag_value(args, "--name")?.unwrap_or_else(|| id.replace(['_', '-'], " "));
    let kind_raw = opt_flag_value(args, "--kind")?.unwrap_or_else(|| "publication".to_string());
    let kind = AddonKind::parse(&kind_raw).ok_or_else(|| format!("unknown --kind `{kind_raw}` (expected publication|maps|covers|themes|glossary|ai)"))?;
    let author = opt_flag_value(args, "--author")?.unwrap_or_else(|| "Author".to_string());
    let note = opt_flag_value(args, "--note")?.unwrap_or_else(|| format!("Custom {} add-on", kind.label()));
    let out_dir = PathBuf::from(opt_flag_value(args, "--out")?.unwrap_or_else(|| ".".to_string()));
    let json_out = args.iter().any(|a| a == "--json");

    let created = scaffold_addon(&ScaffoldOptions {
        id: id.clone(),
        name,
        author,
        note,
        description: String::new(),
        kind,
        out_dir,
    })?;

    if json_out {
        println!("{}", json!({ "status": "ok", "id": id, "kind": kind.label(), "path": created }));
    } else {
        println!("Scaffolded {} add-on `{id}` at {}", kind.label(), created.display());
    }
    Ok(())
}

fn run_addon_check(args: &[String]) -> Result<(), String> {
    let target = positional_arg(args, &[]).ok_or_else(|| "addon check requires <DIR_OR_PGSADDON>".to_string())?;
    let strict = args.iter().any(|a| a == "--strict");
    let json_out = args.iter().any(|a| a == "--json");

    let report = check_addon(Path::new(&target))?;
    let has_warnings = report.issues.iter().any(|i| i.severity == CheckSeverity::Warning);
    let ok = report.valid && (!strict || !has_warnings);

    if json_out {
        println!("{}", serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?);
    } else {
        println!("Add-on `{}` [{}]: {}", report.addon_id, report.kind_hint, if ok { "OK" } else { "FAILED" });
        for item in &report.checks_passed {
            println!("  [PASS] {item}");
        }
        for issue in &report.issues {
            let sev = match issue.severity {
                CheckSeverity::Error => "ERROR",
                CheckSeverity::Warning => "WARN ",
            };
            let loc = issue.file.as_deref().unwrap_or("-");
            println!("  [{sev}] ({loc}) {}", issue.message);
        }
    }

    if ok {
        Ok(())
    } else {
        Err(format!("add-on check failed for `{}`", report.addon_id))
    }
}

fn run_addon_preview(args: &[String]) -> Result<(), String> {
    use pubgen_core::workspace::Language;

    let target = positional_arg(args, &["--out", "--lang"]).ok_or_else(|| "addon preview requires <DIR_OR_PGSADDON>".to_string())?;
    let out_dir = PathBuf::from(opt_flag_value(args, "--out")?.unwrap_or_else(|| "dist/addon-preview".to_string()));
    let lang = match opt_flag_value(args, "--lang")?.as_deref() {
        Some("en") => Language::En,
        Some("id_en" | "id-en" | "bilingual") => Language::IdEn,
        _ => Language::Id,
    };
    let json_out = args.iter().any(|a| a == "--json");

    let compile_report = preview_addon_project(Path::new(&target), &out_dir, lang)?;
    if json_out {
        println!("{}", serde_json::to_string_pretty(&compile_report).map_err(|e| e.to_string())?);
    } else {
        println!(
            "Preview compiled ({}): {} page(s), status={}, pdf={}",
            compile_report.elapsed_ms,
            compile_report.pages,
            compile_report.status,
            compile_report.outputs.pdf.as_deref().unwrap_or("<none>")
        );
        for w in &compile_report.warnings {
            println!("  [WARN] {w}");
        }
        for e in &compile_report.errors {
            println!("  [ERR ] {e}");
        }
    }
    if compile_report.errors.is_empty() {
        Ok(())
    } else {
        Err(format!("preview compile reported {} error(s)", compile_report.errors.len()))
    }
}

fn run_addon_pack(args: &[String]) -> Result<(), String> {
    let source = positional_arg(args, &["--out", "--market-base-url"]).ok_or_else(|| "addon pack requires <DIR>".to_string())?;
    let out_dir = PathBuf::from(opt_flag_value(args, "--out")?.unwrap_or_else(|| "dist".to_string()));
    let base_url = opt_flag_value(args, "--market-base-url")?;
    let json_out = args.iter().any(|a| a == "--json");

    let pack = pack_addon(Path::new(&source), &out_dir, base_url.as_deref())?;
    if json_out {
        println!("{}", serde_json::to_string_pretty(&pack).map_err(|e| e.to_string())?);
    } else {
        println!("Packed {} ({} bytes, {} files)", pack.archive_path.display(), pack.size_bytes, pack.file_count);
        println!("SHA-256: {}", pack.sha256);
        println!("registry.json entry:\n{}", serde_json::to_string_pretty(&pack.registry_entry).map_err(|e| e.to_string())?);
    }
    Ok(())
}

/// Header names that name the three roles the legacy GUI read by position (its catalog columns 0/1/2).
const POSITIONAL_ROLE_ALIASES: &[(CatalogRole, &[&str])] =
    &[(CatalogRole::Kind, &["type", "kind", "jenis"]), (CatalogRole::Number, &["number", "no", "nomor"]), (CatalogRole::Title, &["title", "judul"])];

/// The member names a container holds, so a rewrite can be measured against the original.
fn container_entries(path: &Path) -> Result<Vec<String>, CliError> {
    let file = std::fs::File::open(path).map_err(|e| CliError::Fail(format!("{}: {e}", path.display())))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| CliError::Fail(format!("{}: {e}", path.display())))?;
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|e| CliError::Fail(format!("{}: {e}", path.display())))?;
        let name = entry.name().map_err(|e| CliError::Fail(format!("{}: {e}", path.display())))?;
        names.push(name.to_string());
    }
    Ok(names)
}
/// CLI options for the `catalog` command.
struct CatalogArgs {
    project: PathBuf,
    catalog: PathBuf,
    write: bool,
    force: bool,
    json: bool,
}

fn parse_catalog_args(args: &[String]) -> Result<CatalogArgs, String> {
    let mut project: Option<PathBuf> = None;
    let mut catalog: Option<PathBuf> = None;
    let mut write = false;
    let mut force = false;
    let mut json = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--catalog" => {
                i = i.saturating_add(1);
                catalog = Some(PathBuf::from(option_value(args, i, "--catalog")?));
            }
            "--write" => write = true,
            "--force" => force = true,
            "--json" => json = true,
            a if a.starts_with('-') => return Err(format!("unknown option {a}")),
            a if project.is_none() => project = Some(PathBuf::from(a)),
            a => return Err(format!("unexpected argument {a}")),
        }
        i = i.saturating_add(1);
    }
    Ok(CatalogArgs {
        project: project.ok_or("missing PROJECT (.pubgen)")?,
        catalog: catalog.ok_or("missing --catalog <FILE.csv or FILE.tsv>")?,
        write,
        force,
        json,
    })
}

/// `catalog`: derive an explicit catalog mapping from a catalog CSV's header row and, with `--write`,
/// store it in the container's manifest (roadmap M3 W3.4).
///
/// The mapping is printed either way, and the roles the headers did not name are printed as warnings:
/// a derived mapping nobody sees is the silent guessing the explicit schema exists to remove.
fn run_catalog(args: &[String]) -> Result<(), CliError> {
    let opts = parse_catalog_args(args)?;
    let bytes = std::fs::read(&opts.catalog).map_err(|e| CliError::Fail(format!("{}: {e}", opts.catalog.display())))?;
    let text = String::from_utf8(bytes).map_err(|_| CliError::Fail(format!("{}: not UTF-8 text", opts.catalog.display())))?;
    let rows = parse_csv_content_with_delim(&text, detect_delimiter(&text));
    let headers = rows.first().cloned().unwrap_or_default();
    if headers.is_empty() {
        return Err(CliError::Fail(format!("{}: no header row", opts.catalog.display())));
    }
    let (mut mapping, warnings) = CatalogMapping::from_headers(&headers);
    for (role, aliases) in POSITIONAL_ROLE_ALIASES {
        if mapping.get(*role).is_some() {
            continue;
        }
        let found = headers.iter().find(|header| {
            let header = header.trim();
            aliases.iter().any(|alias| header.eq_ignore_ascii_case(alias))
        });
        if let Some(header) = found {
            mapping.set(*role, header.clone());
        }
    }
    let unresolved: Vec<&str> = CatalogRole::REQUIRED.iter().filter(|role| mapping.get(**role).is_none()).map(|role| role.as_str()).collect();
    let missing_optional: Vec<&str> = CatalogRole::ALL
        .iter()
        .filter(|role| !CatalogRole::REQUIRED.contains(role) && mapping.get(**role).is_none())
        .map(|role| role.as_str())
        .collect();
    if !unresolved.is_empty() {
        eprintln!("pubgen-cli: {} required column(s) are not in {}: {}", unresolved.len(), opts.catalog.display(), unresolved.join(", "));
    }
    if !missing_optional.is_empty() && !opts.json {
        eprintln!("pubgen-cli: optional column(s) this catalog does not have: {}", missing_optional.join(", "));
    }
    let mut dropped: Vec<String> = Vec::new();
    if opts.write {
        let before = container_entries(&opts.project)?;
        let mut opened = pubgen_core::open_pubgen(&opts.project).map_err(|e| CliError::Fail(format!("{}: {e}", opts.project.display())))?;
        opened.manifest.catalog = Some(mapping.clone());
        // Write beside the container first: `save_pubgen` models only the parts it knows, so the
        // rewrite has to be measured against the original before it replaces it.
        let staged = opts.project.with_extension("pubgen.new");
        pubgen_core::save_pubgen(&staged, &opened.manifest, &opened.metadata, &opened.glossary, &opened.tm, &opened.content)
            .map_err(|e| CliError::Fail(format!("{}: {e}", staged.display())))?;
        let after = container_entries(&staged)?;
        dropped = before.into_iter().filter(|name| !after.contains(name)).collect();
        if !dropped.is_empty() && !opts.force {
            let _ = std::fs::remove_file(&staged);
            return Err(CliError::Fail(format!(
                "{}: this rewrite would drop {} entr{} the container holds but `save_pubgen` does not model ({}); copy the project first and pass --force to accept that, or import the catalog by hand",
                opts.project.display(),
                dropped.len(),
                if dropped.len() == 1 { "y" } else { "ies" },
                dropped.join(", ")
            )));
        }
        if !dropped.is_empty() {
            eprintln!(
                "pubgen-cli: warning: dropped {} legacy entr{} the writer does not model: {}",
                dropped.len(),
                if dropped.len() == 1 { "y" } else { "ies" },
                dropped.join(", ")
            );
        }
        std::fs::rename(&staged, &opts.project).map_err(|e| CliError::Fail(format!("{}: {e}", opts.project.display())))?;
    }
    if opts.json {
        println!(
            "{}",
            json!({
                "project": opts.project.display().to_string(),
                "catalog": opts.catalog.display().to_string(),
                "written": opts.write,
                "mapping": mapping,
                "warnings": warnings,
                "unresolved": unresolved,
                "dropped": dropped,
            })
        );
    } else {
        println!(
            "{}: {} column(s) mapped{}",
            opts.catalog.display(),
            mapping.len(),
            if opts.write { format!(", written into {}", opts.project.display()) } else { String::new() }
        );
        for role in CatalogRole::ALL {
            if let Some(header) = mapping.get(role) {
                println!("  {:<12} <- {header}", role.as_str());
            }
        }
    }
    Ok(())
}

/// CLI options for the `translate` command.
pub struct TranslateArgs {
    pub project: PathBuf,
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub key_env: Option<String>,
    pub dry_run: bool,
}

/// What one `translate` run did: the counts printed as JSON on stdout.
#[derive(Debug, Default, Serialize)]
pub struct TranslateReport {
    pub units: usize,
    pub translated: usize,
    pub reused: usize,
    pub skipped: usize,
    /// (unit key, why it was rejected).
    pub failed: Vec<(String, String)>,
}

pub fn parse_translate_args(args: &[String]) -> Result<TranslateArgs, String> {
    let mut project: Option<PathBuf> = None;
    let mut provider: Option<String> = None;
    let mut base_url: Option<String> = None;
    let mut model: Option<String> = None;
    let mut key_env: Option<String> = None;
    let mut dry_run = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--provider" => {
                i = i.saturating_add(1);
                provider = Some(option_value(args, i, "--provider")?);
            }
            "--base-url" => {
                i = i.saturating_add(1);
                base_url = Some(option_value(args, i, "--base-url")?);
            }
            "--model" => {
                i = i.saturating_add(1);
                model = Some(option_value(args, i, "--model")?);
            }
            "--key-env" => {
                i = i.saturating_add(1);
                key_env = Some(option_value(args, i, "--key-env")?);
            }
            "--dry-run" => dry_run = true,
            // A literal key argument must not exist: the key only ever comes from --key-env.
            a if a.starts_with('-') => return Err(format!("unknown option {a}")),
            a if project.is_none() => project = Some(PathBuf::from(a)),
            a => return Err(format!("unexpected argument {a}")),
        }
        i = i.saturating_add(1);
    }
    let project = project.ok_or("missing PROJECT (.pubgen)")?;
    let provider = provider.ok_or("missing --provider (groq, custom or local)")?.to_lowercase();
    let model = model.ok_or("missing --model")?;
    let base_url = base_url.unwrap_or_default();
    match provider.as_str() {
        "groq" => {}
        "custom" | "local" => {
            if base_url.trim().is_empty() {
                return Err(format!("--provider {provider} needs --base-url"));
            }
        }
        "offline" => return Err("--provider offline is not built into this CLI; use groq, custom or local".into()),
        other => return Err(format!("unknown provider `{other}` (groq, custom or local)")),
    }
    if provider != "local" && key_env.is_none() {
        return Err(format!("--provider {provider} needs --key-env <VARIABLE>"));
    }
    Ok(TranslateArgs { project, provider, base_url, model, key_env, dry_run })
}

fn option_value(args: &[String], index: usize, option: &str) -> Result<String, String> {
    args.get(index).filter(|s| !s.is_empty() && !s.starts_with('-')).cloned().ok_or_else(|| format!("{option} needs a value"))
}

/// `translate <PROJECT.pubgen> [OPTIONS]`: runs the GUI's translation stage in-process and
/// warms the package's translation memory. Card settings and package content are untouched.
pub fn run_translate(args: &TranslateArgs) -> Result<TranslateReport, String> {
    let opened = pubgen_core::open_pubgen(&args.project).map_err(|e| format!("{}: {e}", args.project.display()))?;
    let draft = WorkspaceDraft {
        manifest: opened.manifest.clone(),
        metadata: opened.metadata.clone(),
        glossary: opened.glossary.clone(),
        tm: opened.tm.clone(),
        csv: opened.content.csv.clone(),
        text: opened.content.text.clone(),
        assets: opened.content.assets.clone(),
        warnings: Vec::new(),
    };
    let pairs = glossary_pairs(&draft.glossary);
    let units = collect_units(&draft);
    let mut tm: TranslationMemory = draft.tm.clone();
    let mut report = TranslateReport { units: units.len(), ..TranslateReport::default() };
    let mut misses: Vec<TransUnit> = Vec::new();
    for unit in units {
        if tm.lookup(&unit.text).is_some_and(|entry| !entry.target.trim().is_empty()) {
            report.reused += 1;
        } else if let Some(english) = glossary_lookup(&draft.glossary, &unit.text) {
            // Deterministic English: never sent to the provider, entered into the memory below.
            let inserted = tm.insert(TmEntry {
                source: unit.text.clone(),
                target: english.to_string(),
                origin: TmOrigin::Imported,
                role: unit.role.as_str().into(),
                updated: now_stamp(),
            });
            if inserted {
                report.skipped += 1;
            } else {
                report.failed.push((unit.key.clone(), "translation memory is full".into()));
            }
        } else {
            misses.push(unit);
        }
    }
    // A dry run ends here: no translator, no environment lookup, no package write.
    if args.dry_run {
        return Ok(report);
    }

    let key = match &args.key_env {
        Some(var) => {
            std::env::var(var).ok().filter(|value| !value.trim().is_empty()).ok_or_else(|| format!("environment variable {var} is unset or empty"))?
        }
        None => String::new(),
    };
    let mut translator = if args.provider == "groq" && args.base_url.trim().is_empty() {
        OnlineTranslator::new(&key, &args.model)
    } else {
        OnlineTranslator::with_endpoint(&key, &args.model, &args.base_url)
    };

    if !misses.is_empty() {
        // Only misses go to the provider, masked with the glossary pairs the restore uses.
        let masked: Vec<_> = misses.iter().map(|unit| mask_text(&unit.text, &pairs)).collect();
        let requests: Vec<String> = masked.iter().map(|m| m.text.clone()).collect();
        let cancel = AtomicBool::new(false);
        let mut progress = |done: usize, total: usize| eprintln!("pubgen-cli: translated {done}/{total}");
        let outputs = translator
            .translate(&requests, Lang::Indonesian, Lang::English, Some(&pairs), &cancel, &mut progress)
            .map_err(|e| format!("translation failed: {e}"))?;
        if outputs.len() != misses.len() {
            return Err(format!("provider returned {} results for {} units", outputs.len(), misses.len()));
        }
        let entries = enforce_entries(&pairs);
        for ((unit, masked), output) in misses.iter().zip(masked.iter()).zip(outputs.iter()) {
            // Figures come back from the mask tokens, and a mangled placeholder is repaired
            // instead of failing the unit, so one bad answer never costs a whole paragraph.
            let restored = unmask_tolerant(output, masked);
            if restored.trim().is_empty() {
                report.failed.push((unit.key.clone(), "model returned an empty translation".into()));
                continue;
            }
            // Same order as the GUI stage: unmask, then enforce the official terms.
            let target = enforce_target(restored.trim(), &entries);
            if target.is_empty() {
                report.failed.push((unit.key.clone(), "model returned an empty translation".into()));
            } else if tm.insert(TmEntry {
                source: unit.text.clone(),
                target: target.clone(),
                origin: TmOrigin::Ai,
                role: unit.role.as_str().into(),
                updated: now_stamp(),
            }) {
                report.translated += 1;
            } else {
                // The entry was not persisted, so the report must not count it as done.
                report.failed.push((unit.key.clone(), "translation memory is full".into()));
            }
        }
    }

    // Only the memory changes; `content` (CSV, narrative text, assets, template) is saved verbatim.
    pubgen_core::save_pubgen(&args.project, &opened.manifest, &opened.metadata, &opened.glossary, &tm, &opened.content)
        .map_err(|e| format!("{}: {e}", args.project.display()))?;
    Ok(report)
}

/// The official English for a whole cell, case-insensitively (mirrors the GUI's
/// `BpsGlossary::lookup`); `None` while an entry has no target.
fn glossary_lookup<'a>(glossary: &'a Glossary, cell: &str) -> Option<&'a str> {
    let key = cell.trim().to_lowercase();
    glossary
        .entries
        .iter()
        .find(|entry| !entry.source.trim().is_empty() && !entry.target.trim().is_empty() && entry.source.trim().to_lowercase() == key)
        .map(|entry| entry.target.trim())
}

/// `(source, target)` pairs for masking and the provider prompt: every entry naming both sides.
fn glossary_pairs(glossary: &Glossary) -> Vec<(String, String)> {
    glossary
        .entries
        .iter()
        .filter(|entry| !entry.source.trim().is_empty() && !entry.target.trim().is_empty())
        .map(|entry| (entry.source.trim().to_string(), entry.target.trim().to_string()))
        .collect()
}

/// The same pairs as `glossary_fix` entries: the official English the prompt asked for, applied
/// to a target the model may have written differently (mirrors the GUI's stage).
fn enforce_entries(pairs: &[(String, String)]) -> Vec<glossary_fix::Entry> {
    pairs
        .iter()
        .map(|(term, replacement)| glossary_fix::Entry {
            term: term.clone(),
            replacement: replacement.clone(),
            do_not_translate: false,
            case_preserve: true,
        })
        .collect()
}

/// Glossary enforcement on an unmasked target, before the number census writes anything.
fn enforce_target(target: &str, entries: &[glossary_fix::Entry]) -> String {
    glossary_fix::enforce(target, entries).0
}

/// Print the JSON report and turn a non-empty `failed` list into a non-zero exit.
fn print_translate_report(report: TranslateReport) -> Result<(), String> {
    let json = serde_json::to_string_pretty(&report).map_err(|e| format!("report: {e}"))?;
    println!("{json}");
    if report.failed.is_empty() { Ok(()) } else { Err(format!("{} unit(s) failed to translate", report.failed.len())) }
}

fn manifest_arg(args: &[String]) -> Result<PathBuf, String> {
    let Some(first) = args.first().filter(|a| !a.starts_with('-')) else {
        return Err(format!("missing MANIFEST\n{USAGE}"));
    };
    Ok(PathBuf::from(first))
}

fn read_json(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: not valid JSON: {e}", path.display()))
}

/// Candidate designcraft executables.
fn resolve_candidates() -> Vec<PathBuf> {
    let ext = std::env::consts::EXE_SUFFIX;
    let mut out = Vec::new();
    if let Ok(exe) = std::env::var(PUBGEN_DESIGNCRAFT_EXE) {
        out.push(PathBuf::from(exe));
    }
    let name = format!("designcraft{ext}");
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        out.push(dir.join(&name));
        out.push(dir.join("assets/designcraft-pubgen").join(&name));
    }
    for base in ["target/debug", "target/release", "../target/debug", "../target/release", "assets/designcraft-pubgen"] {
        out.push(Path::new(base).join(&name));
    }
    if let Some(path) = std::env::var_os("PATH") {
        out.extend(std::env::split_paths(&path).map(|d| d.join(&name)));
    }
    out.into_iter().filter(|p| p.is_file()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_compile_options_flags() {
        let args = vec![
            "my_project.json".to_string(),
            "--pdf".to_string(),
            "out.pdf".to_string(),
            "--json".to_string(),
            "--dry-run".to_string(),
            "--timeout".to_string(),
            "45".to_string(),
            "--profile".to_string(),
            "bps_brs".to_string(),
            "--output-dir".to_string(),
            "dist".to_string(),
        ];
        let opts = parse_compile_options(&args).unwrap();
        assert_eq!(opts.manifest, Some(PathBuf::from("my_project.json")));
        assert_eq!(opts.pdf, Some("out.pdf".to_string()));
        assert!(opts.json_output);
        assert!(opts.dry_run);
        assert_eq!(opts.timeout_secs, Some(45));
        assert_eq!(opts.profile, Some("bps_brs".to_string()));
        assert_eq!(opts.output_dir, Some(PathBuf::from("dist")));
    }

    #[test]
    fn test_dry_run_compilation_flow() {
        // Create temporary synthetic project manifest
        let temp = std::env::temp_dir().join(format!("test_pubgen_{}.json", std::process::id()));
        std::fs::write(&temp, r#"{"version":1,"publicationTitle":"Test","chapters":[{"chapter":1,"title":"Intro"}]}"#).unwrap();

        let args = vec![temp.to_string_lossy().to_string(), "--dry-run".to_string(), "--json".to_string()];
        let res = run_compile(&args);
        let _ = std::fs::remove_file(&temp);

        assert!(res.is_ok());
    }

    #[test]
    fn test_run_profiles_succeeds() {
        assert!(run_profiles().is_ok());
    }

    /// A tiny `.pubgen` package with one Table card whose staged CSV yields translatable
    /// units (title, headers, row labels), the shape the GUI's translation stage consumes.
    fn write_fixture_package(path: &Path) {
        use pubgen_core::workspace::{CardKind, CardScope, Language, PageLayout, ProjectManifest, PublicationCard, PublicationMetadata};
        let manifest = ProjectManifest { format_version: 1, name: "CLI translate".into(), template: false, slots: Vec::new(), catalog: None };
        let metadata = PublicationMetadata {
            profile_id: "bps_dda".into(),
            layout: PageLayout::Single,
            language: Language::Id,
            title: "CLI translate".into(),
            title_en: None,
            cards: vec![PublicationCard {
                id: "t1".into(),
                kind: CardKind::Table,
                scope: CardScope::NewPage,
                source: Some("T1.csv".into()),
                card_source: None,
                title: "Luas Wilayah menurut Kecamatan".into(),
                settings: std::collections::BTreeMap::new(),
            }],
            extra: std::collections::BTreeMap::new(),
        };
        let mut content = pubgen_core::ProjectContent::default();
        content.csv.push(("T1.csv".into(), b"Kecamatan;Luas Wilayah (km2)\nKarawang;1.234,5\n".to_vec()));
        pubgen_core::save_pubgen(path, &manifest, &metadata, &Glossary::default(), &TranslationMemory::default(), &content).expect("save fixture");
    }

    #[test]
    fn translate_dry_run_reports_units_without_network() {
        let dir = std::env::temp_dir().join(format!("pgs-cli-tr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("t.pubgen");
        write_fixture_package(&path);
        let args = parse_translate_args(&[
            // The brief's snippet passes "t.pubgen"; the package lives under the temp dir, so
            // the real path is used here (a relative name would open nothing).
            path.to_string_lossy().into_owned(),
            "--provider".into(),
            "local".into(),
            "--base-url".into(),
            "http://localhost:11434/v1".into(),
            "--model".into(),
            "m".into(),
            "--dry-run".into(),
        ])
        .expect("args parse");
        let report = run_translate(&args).expect("dry run");
        assert!(report.units > 0);
        assert_eq!(report.translated, 0, "a dry run must not call the provider");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The headless path applies the official wording to an AI target before the census and the
    /// memory write (the GUI's ordering), so a model that echoed a lowercase term cannot persist
    /// it as `TmOrigin::Ai`.
    #[test]
    fn enforce_target_applies_the_official_glossary_wording() {
        use pubgen_core::workspace::GlossaryEntry;
        let glossary = Glossary {
            entries: vec![
                GlossaryEntry { source: "Kecamatan".into(), target: "Subdistrict".into() },
                GlossaryEntry { source: "Luas Wilayah".into(), target: "Area (km2)".into() },
                GlossaryEntry { source: "".into(), target: "ignored".into() },
            ],
        };
        let entries = enforce_entries(&glossary_pairs(&glossary));
        assert_eq!(entries.len(), 2, "a one-sided entry must not become an enforcement rule");
        assert_eq!(enforce_target("Area by kecamatan", &entries), "Area by Subdistrict");
        assert_eq!(enforce_target("luas wilayah and Kecamatan", &entries), "Area (km2) and Subdistrict");
        assert_eq!(enforce_target("nothing to fix", &entries), "nothing to fix");
    }

    #[test]
    fn a_key_is_read_from_the_environment_not_an_argument() {
        // --key-env names a variable; the key itself must never appear in argv,
        // shell history, or a process listing.
        let args = parse_translate_args(&[
            "t.pubgen".to_string(),
            "--provider".into(),
            "custom".into(),
            "--base-url".into(),
            "https://x/v1".into(),
            "--model".into(),
            "m".into(),
            "--key-env".into(),
            "MY_KEY".into(),
        ])
        .expect("args parse");
        assert_eq!(args.key_env.as_deref(), Some("MY_KEY"));
        let err = parse_translate_args(&["t.pubgen".into(), "--api-key".into(), "secret".into()]);
        assert!(err.is_err(), "a literal key argument must not exist");
    }
}
