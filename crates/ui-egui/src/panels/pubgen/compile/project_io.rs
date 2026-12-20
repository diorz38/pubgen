//! Project manifest & `.pubgen` package open/save/compile commands and frame job polling.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::{PubgenState, rebuild_all_tocs};
use super::dialog::{NewProjectDialog, deduce_chapter_title, relative_to_proj, remember_manifest, write_manifest};
use super::{ChapterSpec, CompilePlan, GenerateSettings, MAX_CHAPTERS, MAX_PATH_CHARS, PaginationSpec, ProjectManifest, TocSpec};
use crate::DesignApp;

/// The `pubgen.compileProject` UI command: the command palette, the control channel and scripts.
/// `sync` defaults to true; `sync: false` hands the job to the Pubgen panel, which runs one step
/// per frame. Headless runs (no egui context) always run synchronously.
pub(crate) fn compile_project(app: &mut DesignApp, p: &Value) -> Result<Value, String> {
    let path = p.get("path").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).or_else(|| {
        let remembered = app.session.prefs.pubgen_project_path.trim();
        (!remembered.is_empty()).then(|| remembered.to_string())
    });
    // A `.pubgen` package is not a manifest: opening or saving one remembers it as the project
    // path, and compiling it through the manifest reader would fail on its zip bytes.
    let is_package = |p: &str| p.to_ascii_lowercase().ends_with(".pubgen");
    let path = path.filter(|p| !is_package(p));
    let Some(_path) = path else {
        // A `.pubgen` package carries its manifest inside the container, so there is no manifest
        // path to compile: an open Orchestrator workspace takes the request instead, which is the
        // keyboard route to the panel's Generate button (#776).
        if let Some(ctx) = app.egui_ctx.clone()
            && super::super::workspace::compile_open_workspace(app, &ctx, p.get("publish").and_then(Value::as_bool).unwrap_or(false))
        {
            return Ok(serde_json::json!({"started": "workspace"}));
        }
        if let Some(ctx) = app.egui_ctx.clone() {
            super::super::with_state(&ctx, |st| {
                st.dialog_excel_open = true;
            });
        }
        return Ok(serde_json::json!({"dialog": "pubgen.compileProject", "open": true}));
    };
    Err("Manifest compilation (pubgen_project.json) is retired; open a .pubgen package in the workspace or run `pubgen-cli build`.".into())
}

/// Rebuild all tables of contents in the active document.
pub(crate) fn rebuild_project_tocs(app: &mut DesignApp, _p: &Value) -> Result<Value, String> {
    let state_id = egui::Id::unique(super::super::PANEL_ID);
    let st = app.egui_ctx.as_ref().and_then(|ctx| ctx.data(|d| d.get_temp::<PubgenState>(state_id))).unwrap_or_default();
    let msg = rebuild_all_tocs(app, &st)?;
    Ok(serde_json::json!({"rebuilt": true, "message": msg}))
}

/// Create a blank new publication project workspace tab.
pub(crate) fn new_project(app: &mut DesignApp, _p: &Value) -> Result<Value, String> {
    if let Some(ctx) = app.egui_ctx.clone() {
        crate::dock::pubgen::workspace::trigger_host_tab_action(&ctx, crate::dock::pubgen::workspace::HostTabAction::New);
    }
    Ok(serde_json::json!({"action": "newProject"}))
}

/// Import an Excel publication manifest into a new workspace tab.
/// Without `path`, opens the native non-blocking `.xlsx` file picker whose answer
/// dispatches `HostTabAction::ImportPath` (never re-triggering `HostTabAction::Import`).
pub(crate) fn import_xlsx(app: &mut DesignApp, p: &Value) -> Result<Value, String> {
    let explicit_path = p.get("path").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    if let Some(path) = explicit_path {
        if path.chars().count() > MAX_PATH_CHARS {
            return Err("path: too long".into());
        }
        if let Some(ctx) = app.egui_ctx.clone() {
            crate::dock::pubgen::workspace::trigger_host_tab_action(
                &ctx,
                crate::dock::pubgen::workspace::HostTabAction::ImportPath(PathBuf::from(&path)),
            );
            ctx.request_repaint();
        }
        return Ok(serde_json::json!({"action": "importXlsx", "path": path}));
    }

    let ctx = app.egui_ctx.clone();
    let _ = app.ask_open("pubgenXlsx", crate::app::file_dialogs::Bound::App, move |_app, path| {
        if let Some(ctx) = &ctx {
            crate::dock::pubgen::workspace::trigger_host_tab_action(
                ctx,
                crate::dock::pubgen::workspace::HostTabAction::ImportPath(PathBuf::from(&path)),
            );
            ctx.request_repaint();
        }
        Ok(Value::Null)
    });
    Ok(serde_json::json!({"dialog": "pubgenXlsx", "open": true}))
}

/// Export the active publication workspace to an Excel manifest (`.xlsx`).
pub(crate) fn export_xlsx(app: &mut DesignApp, p: &Value) -> Result<Value, String> {
    let explicit_path = p.get("path").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    if let Some(path) = explicit_path {
        if path.chars().count() > MAX_PATH_CHARS {
            return Err("path: too long".into());
        }
        return export_workspace_xlsx_to(app, Path::new(&path));
    }

    let default_name = package_file_name(app).trim_end_matches(".pubgen").to_string() + ".xlsx";
    let _ = app.ask_save(&default_name, crate::app::file_dialogs::Bound::App, move |app, path| {
        export_workspace_xlsx_to(app, Path::new(&path)).map(|_| Value::Null)
    });
    Ok(serde_json::json!({"dialog": "pubgenXlsx", "open": true}))
}

fn export_workspace_xlsx_to(app: &mut DesignApp, save_path: &Path) -> Result<Value, String> {
    let Some(ctx) = app.egui_ctx.clone() else {
        return Err("No active UI workspace to export".into());
    };
    let mut orch = crate::dock::pubgen::workspace::get_state(&ctx);
    let mut metadata = orch.to_metadata();
    for (ui_card, meta_card) in orch.cards.iter().zip(metadata.cards.iter_mut()) {
        if ui_card.kind == crate::dock::pubgen::workspace::CardKind::Chart
            && !ui_card.chart_raw_data.trim().is_empty()
            && (ui_card.source.trim().is_empty() || !ui_card.chart_raw_data.contains("Pertanian,Industri,Jasa"))
        {
            meta_card.card_source = Some(pubgen_core::CardSource::EmbeddedCsv(ui_card.chart_raw_data.clone()));
        }
    }
    let mut csv = Vec::new();
    let mut text = Vec::new();
    let mut assets = Vec::new();
    for (key, bytes) in orch.cached_content.iter() {
        let clean = key.replace('\\', "/");
        if clean.starts_with("csv/") || clean.ends_with(".csv") {
            csv.push((clean, bytes.clone()));
        } else if clean.starts_with("text/") || clean.starts_with("md/") || clean.ends_with(".rtf") || clean.ends_with(".md") {
            text.push((clean, bytes.clone()));
        } else {
            assets.push((clean, bytes.clone()));
        }
    }
    let project_name = save_path.file_stem().and_then(|s| s.to_str()).unwrap_or("publication").to_string();
    let draft = pubgen_core::WorkspaceDraft {
        manifest: pubgen_core::ProjectManifest { format_version: 1, name: project_name, template: false, slots: Vec::new(), catalog: None },
        metadata,
        glossary: pubgen_core::Glossary::default(),
        tm: orch.tm.clone(),
        csv,
        text,
        assets,
        warnings: Vec::new(),
    };
    pubgen_core::excel_export::export_workbook(&draft, save_path).map_err(|e| format!("Failed to export XLSX: {e}"))?;

    let path_str = save_path.to_string_lossy().to_string();
    let fname = save_path.file_name().and_then(|s| s.to_str()).unwrap_or("publication.xlsx");
    let lang = app.ui.language.clone();
    orch.status_message = Some((crate::i18n::tr(&lang, "Manifest {name} exported").replace("{name}", fname), true));
    crate::dock::pubgen::workspace::set_state(&ctx, orch);
    ctx.request_repaint();
    Ok(serde_json::json!({"exported": path_str}))
}

/// The `pubgen.openProject` UI command: read an existing `pubgen_project.json` and load it into the
/// Publication Compiler without building. `path` defaults to the manifest last opened; without one
/// it asks for the file (the panel's Open... does the same).
pub(crate) fn open_project(app: &mut DesignApp, p: &Value) -> Result<Value, String> {
    // File ▸ Open Publication always asks for a package; only an explicit `path` skips the dialog.
    let path = p.get("path").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let Some(path) = path else {
        ask_for_manifest(app);
        return Ok(serde_json::json!({"dialog": "pubgenPackage", "open": true}));
    };
    if path.chars().count() > MAX_PATH_CHARS {
        return Err("path: too long".into());
    }

    let p_path = Path::new(&path);
    let ext = p_path.extension().and_then(std::ffi::OsStr::to_str).map(|e| e.to_ascii_lowercase());
    if ext.as_deref() == Some("pubgen") {
        let opened = pubgen_core::container::open_pubgen(p_path).map_err(|e| format!("Failed to open .pubgen package: {e}"))?;
        remember_manifest(app, &path)?;
        if let Some(ctx) = app.egui_ctx.clone() {
            crate::dock::pubgen::workspace::sync_external_workspace(
                &ctx,
                &path,
                &opened.metadata,
                &opened.tm,
                &opened.content.csv,
                &opened.content.text,
                &opened.content.assets,
            );
            crate::dock::pubgen::workspace::set_workspace_glossary(&ctx, &opened.glossary.entries);
            let mut orch = crate::dock::pubgen::workspace::get_state(&ctx);
            orch.workbook = pubgen_core::Workbook::from_project_content(&opened.metadata, &opened.content);
            orch.active_workbook_sheet = 0;
            // Rebuild UI cards from the workbook sheets so tables/charts/fragments saved in the
            // package reappear in the card grid after a .pubgen open (workbook alone was not enough).
            crate::dock::pubgen::workbook::sync_workbook_into_state(&mut orch);
            crate::dock::pubgen::workspace::set_state(&ctx, orch);
            ctx.request_repaint();
        }
        return Ok(serde_json::json!({"package": path, "cards": opened.metadata.cards.len()}));
    }

    let plan = CompilePlan::load(Path::new(&path))?;
    remember_manifest(app, &path)?;
    let summary = plan.summary_line();
    if let Some(ctx) = app.egui_ctx.clone() {
        super::super::with_state(&ctx, |st| {
            st.compile_manifest_path = path.clone();
            st.compile_checked = path.clone();
            st.compile_summary = summary.clone();
            // A version 2 manifest restores the recipe it was compiled with: the embedded profile,
            // the panel generation settings, and the manifest-owned switches on top.
            if let Some(prof) = plan.manifest.profile_data.clone() {
                st.apply_profile(prof, false);
            }
            if let Some(settings) = plan.manifest.generate_settings.as_ref() {
                settings.apply_to(st);
            }
            st.bilingual_output = plan.manifest.bilingual;
            st.cover_style = plan.manifest.cover.style;
            st.cover_theme_preset = plan.manifest.cover.theme_preset;
            st.toc_hanging_indent = plan.manifest.toc.hanging_indent;
        });
        ctx.request_repaint();
    }
    Ok(serde_json::json!({"manifest": path, "summary": summary, "chapters": plan.manifest.chapters.len()}))
}

/// Ask for a portable `.pubgen` publication package and load it.
pub(super) fn ask_for_manifest(app: &mut DesignApp) {
    let ctx = app.egui_ctx.clone();
    let _ = app.ask_open("pubgenPackage", crate::app::file_dialogs::Bound::App, move |_app, path| {
        let p_path = Path::new(&path);
        let ext = p_path.extension().and_then(std::ffi::OsStr::to_str).map(|e| e.to_ascii_lowercase());
        if ext.as_deref() == Some("pubgen")
            && let Ok(opened) = pubgen_core::container::open_pubgen(p_path)
        {
            if let Some(ctx) = &ctx {
                crate::dock::pubgen::workspace::sync_external_workspace(
                    ctx,
                    &path,
                    &opened.metadata,
                    &opened.tm,
                    &opened.content.csv,
                    &opened.content.text,
                    &opened.content.assets,
                );
                crate::dock::pubgen::workspace::set_workspace_glossary(ctx, &opened.glossary.entries);
                let mut orch = crate::dock::pubgen::workspace::get_state(ctx);
                orch.workbook = pubgen_core::Workbook::from_project_content(&opened.metadata, &opened.content);
                orch.active_workbook_sheet = 0;
                crate::dock::pubgen::workbook::sync_workbook_into_state(&mut orch);
                crate::dock::pubgen::workspace::set_state(ctx, orch);
                ctx.request_repaint();
            }
            return Ok(Value::Null);
        }
        if let Some(ctx) = &ctx {
            super::super::with_state(ctx, |st| {
                st.compile_manifest_path = path;
                st.compile_checked.clear();
                st.compile_summary.clear();
            });
            ctx.request_repaint();
        }
        Ok(Value::Null)
    });
}

/// The `pubgen.saveProject` UI command: write the current publication project to its
/// `pubgen_project.json`. `path` overrides the save target; without one it goes to the manifest
/// last opened (or the New Project dialog's target), and with none known the app asks where.
pub(crate) fn save_project(app: &mut DesignApp, p: &Value) -> Result<Value, String> {
    save_project_with(app, p, false)
}

/// The `pubgen.saveProjectAs` UI command: the same save, always naming the target file.
pub(crate) fn save_project_as(app: &mut DesignApp, p: &Value) -> Result<Value, String> {
    save_project_with(app, p, true)
}

/// The `pubgen.savePackageAs` UI command: package the current Orchestrator publication workspace
/// and all cached content into a portable `.pubgen` container file.
pub(crate) fn save_package_as(app: &mut DesignApp, p: &Value) -> Result<Value, String> {
    if let Some(path) = p.get("path").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
        if path.chars().count() > MAX_PATH_CHARS {
            return Err("path: too long".into());
        }
        return save_pubgen_package_to(app, Path::new(path));
    }
    if app.egui_ctx.is_none() {
        return Ok(Value::Null);
    }
    let default_name = package_file_name(app);

    let _ = app.ask_save(&default_name, crate::app::file_dialogs::Bound::App, move |app, path| {
        save_pubgen_package_to(app, Path::new(&path)).map(|_| Value::Null)
    });
    Ok(serde_json::json!({"dialog": "pubgenPackage", "open": true}))
}

/// Package the current publication workspace into a `.pubgen` ZIP archive.
pub(crate) fn workspace_to_opened_project(orch: &crate::dock::pubgen::workspace::OrchestratorWorkspaceState) -> pubgen_core::OpenedProject {
    let manifest = pubgen_core::workspace::ProjectManifest {
        format_version: pubgen_core::workspace::PUBGEN_FORMAT_VERSION,
        name: if !orch.meta_title.trim().is_empty() { orch.meta_title.clone() } else { "publication".into() },
        template: false,
        slots: orch
            .slots
            .iter()
            .map(|s| pubgen_core::workspace::Slot {
                id: s.name.clone(),
                word_budget: s.budget.map(|b| b as u32),
                replacement: if s.text.is_empty() { None } else { Some(s.text.clone()) },
            })
            .collect(),
        // The workspace has no explicit mapping yet (roadmap M3 W3.4 derives and writes it on open).
        catalog: None,
    };

    let mut metadata = orch.to_metadata();
    for (ui_card, meta_card) in orch.cards.iter().zip(metadata.cards.iter_mut()) {
        if ui_card.kind == crate::dock::pubgen::workspace::CardKind::Chart
            && !ui_card.chart_raw_data.trim().is_empty()
            && (ui_card.source.trim().is_empty() || !ui_card.chart_raw_data.contains("Pertanian,Industri,Jasa"))
        {
            meta_card.card_source = Some(pubgen_core::CardSource::EmbeddedCsv(ui_card.chart_raw_data.clone()));
        }
    }
    // T8: write the workspace's own glossary instead of an empty one, so its terminology
    // survives the package round-trip.
    let glossary = pubgen_core::workspace::Glossary {
        entries: orch
            .glossary_pairs
            .iter()
            .map(|(source, target)| pubgen_core::GlossaryEntry { source: source.clone(), target: target.clone() })
            .collect(),
    };

    let mut content = pubgen_core::container::ProjectContent::default();

    for (key, bytes) in orch.cached_content.iter() {
        let clean = key.replace('\\', "/");
        if let Some(name) = clean.strip_prefix("csv/") {
            content.csv.push((name.to_string(), bytes.clone()));
        } else if let Some(name) = clean.strip_prefix("text/").or_else(|| clean.strip_prefix("md/")) {
            content.text.push((name.to_string(), bytes.clone()));
        } else if clean.ends_with(".rtf") || clean.ends_with(".md") {
            // Narrative artifacts are already named with their folder (`rtf/U1.rtf`).
            content.text.push((clean.clone(), bytes.clone()));
        } else if let Some(name) = clean.strip_prefix("assets/") {
            content.assets.push((name.to_string(), bytes.clone()));
        } else if let Some(name) = clean.strip_prefix("charts/") {
            content.charts.push((name.to_string(), bytes.clone()));
        } else if let Some(name) = clean.strip_prefix("narratives/") {
            content.narratives.push((name.to_string(), bytes.clone()));
        } else if let Some(name) = clean.strip_prefix("tables/") {
            content.tables.push((name.to_string(), bytes.clone()));
        } else if let Some(name) = clean.strip_prefix("fragments/") {
            content.fragments.push((name.to_string(), bytes.clone()));
        } else {
            content.assets.push((clean, bytes.clone()));
        }
    }

    for item in &orch.content_files {
        let p_disk = Path::new(&item.path);
        if p_disk.is_file() {
            let clean = item.path.replace('\\', "/");
            if clean.ends_with(".csv") && !content.csv.iter().any(|(n, _)| clean.ends_with(n)) {
                if let Ok(bytes) = std::fs::read(p_disk) {
                    let fname = p_disk.file_name().and_then(|s| s.to_str()).unwrap_or(&item.path);
                    content.csv.push((fname.to_string(), bytes));
                }
            } else if (clean.ends_with(".rtf") || clean.ends_with(".md")) && !content.text.iter().any(|(n, _)| clean.ends_with(n)) {
                if let Ok(bytes) = std::fs::read(p_disk) {
                    let fname = p_disk.file_name().and_then(|s| s.to_str()).unwrap_or(&item.path);
                    content.text.push((fname.to_string(), bytes));
                }
            } else if !content.assets.iter().any(|(n, _)| clean.ends_with(n))
                && let Ok(bytes) = std::fs::read(p_disk)
            {
                let fname = p_disk.file_name().and_then(|s| s.to_str()).unwrap_or(&item.path);
                content.assets.push((fname.to_string(), bytes));
            }
        }
    }

    orch.workbook.apply_to_project_content(&mut content);

    // One name, one entry. Opening a package stages every file under both its folder path
    // (`assets/x.jpg`) and a bare alias (`x.jpg`), and the workbook cache can stage the same name
    // again; the container reader rejects a package that carries a duplicate name, so an opened
    // package would not save again. Keep the first copy of each name.
    for group in [
        &mut content.csv,
        &mut content.text,
        &mut content.assets,
        &mut content.charts,
        &mut content.narratives,
        &mut content.tables,
        &mut content.fragments,
    ] {
        keep_first_name(group);
    }

    pubgen_core::OpenedProject { manifest, metadata, glossary, tm: orch.tm.clone(), content }
}

/// Drop later copies of a name, so a saved package never carries the same entry twice.
fn keep_first_name(group: &mut Vec<(String, Vec<u8>)>) {
    let mut seen = std::collections::HashSet::new();
    group.retain(|(name, _)| seen.insert(name.clone()));
}

/// Card `source` files the package being saved cannot satisfy: neither the workspace's cached
/// content nor a readable `content_files` sidecar staged a file for them, so reopening the
/// package renders those cards as `input.missing` diagnostics instead of content. The executor
/// reads a card's `source` from the staged content (image and map cards also accept its
/// `assets/` alias), while a chart with an embedded CSV renders the payload, not the file.
fn unsatisfied_card_sources(opened: &pubgen_core::OpenedProject) -> Vec<String> {
    let Ok(stage) = pubgen_compile::StagedProject::stage(opened) else {
        return Vec::new();
    };
    opened
        .metadata
        .cards
        .iter()
        .filter(|card| !matches!(card.card_source.as_ref(), Some(pubgen_core::CardSource::EmbeddedCsv(_))))
        .filter_map(|card| {
            let source = card.source.as_deref().map(str::trim).filter(|s| !s.is_empty())?;
            let rel = source.replace('\\', "/");
            let mut candidates = vec![rel.clone()];
            if matches!(card.kind, pubgen_core::CardKind::Image | pubgen_core::CardKind::MapChart) {
                candidates.push(format!("assets/{rel}"));
            }
            (!candidates.iter().any(|c| stage.path(c).is_file())).then(|| source.to_string())
        })
        .collect()
}

pub(crate) fn save_pubgen_package_to(app: &mut DesignApp, save_path: &Path) -> Result<Value, String> {
    let ctx = app.egui_ctx.clone();
    let Some(ctx) = ctx else {
        return Err("cannot save publication package without UI context".into());
    };
    let mut orch = crate::dock::pubgen::workspace::get_state(&ctx);
    if !orch.has_active_workspace() && orch.cards.is_empty() {
        return Err("no active publication workspace to package".into());
    }

    let opened = workspace_to_opened_project(&orch);
    let manifest = &opened.manifest;
    let metadata = &opened.metadata;
    let glossary = &opened.glossary;
    let content = &opened.content;

    pubgen_core::container::save_pubgen(save_path, manifest, metadata, glossary, &orch.tm, content)
        .map_err(|e| format!("failed to save .pubgen package: {e}"))?;

    // Saving a demo or stale workspace would otherwise silently ship cards whose sidecars never
    // made it into the package; say so here instead of letting the first generate fail them.
    let missing = unsatisfied_card_sources(&opened);

    let path_str = save_path.to_string_lossy().to_string();
    remember_manifest(app, &path_str)?;

    orch.is_dirty = false;
    let now = crate::dock::pubgen::workspace::format_now();
    let lang = app.ui.language.clone();
    orch.execution_log.push(format!("[{now}] {}", crate::i18n::tr(&lang, "Publication package exported to {path}").replace("{path}", &path_str)));
    let fname = save_path.file_name().and_then(|s| s.to_str()).unwrap_or("publication.pubgen");
    if missing.is_empty() {
        orch.status_message = Some((crate::i18n::tr(&lang, "Package {name} saved").replace("{name}", fname), true));
    } else {
        let shown: Vec<&str> = missing.iter().take(3).map(String::as_str).collect();
        let list = if missing.len() > shown.len() {
            format!("{} (+{} more)", shown.join(", "), missing.len() - shown.len())
        } else {
            shown.join(", ")
        };
        orch.execution_log.push(format!(
            "[{now}] {}",
            crate::i18n::tr(&lang, "Package saved without {n} card source file(s): {list}. Re-open the source workbook so its content files load, then save again.")
                .replace("{n}", &missing.len().to_string())
                .replace("{list}", &list)
        ));
        orch.status_message = Some((
            crate::i18n::tr(&lang, "Package {name} saved missing {n} card source file(s)")
                .replace("{name}", fname)
                .replace("{n}", &missing.len().to_string()),
            false,
        ));
    }
    if !orch.recent_documents.contains(&path_str) {
        orch.recent_documents.insert(0, path_str.clone());
    }
    orch.source_file_path = Some(path_str.clone());
    crate::dock::pubgen::workspace::set_state(&ctx, orch);
    ctx.request_repaint();

    Ok(serde_json::json!({
        "package": path_str,
        "cards": metadata.cards.len(),
        "csv_count": content.csv.len(),
        "text_count": content.text.len(),
        "missing_card_sources": missing.len()
    }))
}

pub(super) fn save_project_with(app: &mut DesignApp, p: &Value, force_ask: bool) -> Result<Value, String> {
    if let Some(path) = p.get("path").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
        if path.chars().count() > MAX_PATH_CHARS {
            return Err("path: too long".into());
        }
        return save_project_to(app, path);
    }
    // Without a path: the manifest the panel holds, else the one last opened. A headless caller
    // (no egui context, e.g. the command smoke test) has nothing to ask, and saves nothing.
    let known = app.egui_ctx.as_ref().map(|ctx| {
        super::super::with_state(ctx, |st| {
            let from_dialog = st.compile_new_dialog.as_ref().map(|d| d.manifest_save_path.trim().to_string()).unwrap_or_default();
            if !from_dialog.is_empty() { from_dialog } else { st.compile_manifest_path.trim().to_string() }
        })
    });
    let remembered = app.session.prefs.pubgen_project_path.trim().to_string();
    let known = known.as_deref().unwrap_or("");
    let is_package = |path: &str| path.to_ascii_lowercase().ends_with(".pubgen");
    // File ▸ Save writes the portable publication package. A legacy `.json` manifest the panel
    // remembers is not overwritten: the user is asked for a `.pubgen` target instead.
    let target = if force_ask {
        String::new()
    } else if is_package(known) {
        known.to_string()
    } else if is_package(&remembered) {
        remembered
    } else {
        String::new()
    };
    if !target.is_empty() {
        if target.chars().count() > MAX_PATH_CHARS {
            return Err("path: too long".into());
        }
        return save_pubgen_package_to(app, Path::new(&target));
    }
    if app.egui_ctx.is_none() {
        return Ok(Value::Null);
    }
    let default_name = package_file_name(app);
    let _ = app.ask_save(&default_name, crate::app::file_dialogs::Bound::App, move |app, path| {
        save_pubgen_package_to(app, Path::new(&path)).map(|_| Value::Null)
    });
    Ok(serde_json::json!({"dialog": "pubgenPackage", "open": true}))
}

/// Default file name for a Save/Save As dialog: the publication title, else `publication.pubgen`.
pub(super) fn package_file_name(app: &DesignApp) -> String {
    let title = app.egui_ctx.as_ref().map(|ctx| crate::dock::pubgen::workspace::with_state_read(ctx, |st| st.meta_title.clone())).unwrap_or_default();
    if title.trim().is_empty() {
        return "publication.pubgen".into();
    }
    let sanitized = title.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
    format!("{}.pubgen", sanitized.trim())
}

/// Assemble the project from what the panel holds and write it: the manifest on disk (or the
/// open New Project dialog, or the last Master Excel workbook) as the base, with the panel's
/// current language mode, cover style and profile overlaid.
pub(super) fn save_project_to(app: &mut DesignApp, path: &str) -> Result<Value, String> {
    let save_path = PathBuf::from(path.trim());
    let ext = save_path.extension().and_then(std::ffi::OsStr::to_str).map(|e| e.to_ascii_lowercase());
    if ext.as_deref() == Some("pubgen") {
        return save_pubgen_package_to(app, &save_path);
    }
    if ext != Some("json".into()) {
        return Err(format!("{}: manifest file must have a .json or .pubgen extension", save_path.display()));
    }
    let ctx = app.egui_ctx.clone();
    let dir = save_path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new(".")).to_path_buf();

    let glossary = app.session.prefs.pubgen_glossary_path.clone();
    let (base, dialog, excel, bilingual, cover_style, profile_id, recipe) = ctx
        .as_ref()
        .map(|ctx| {
            super::super::with_state(ctx, |st| {
                (
                    std::fs::read_to_string(&save_path).ok().and_then(|text| serde_json::from_str::<ProjectManifest>(&text).ok()),
                    st.compile_new_dialog.clone(),
                    st.excel_source_path.trim().to_string(),
                    st.bilingual_output,
                    st.cover_style,
                    st.active_profile_id.clone(),
                    Some((st.active_profile(), GenerateSettings::from_state(st, &glossary))),
                )
            })
        })
        .unwrap_or_else(|| (None, None, String::new(), false, 0, String::new(), None));

    let mut manifest = match base {
        Some(manifest) => manifest,
        None => {
            let mut m = ProjectManifest::default();
            if !excel.is_empty() {
                let source = PathBuf::from(&excel);
                if source.extension().and_then(std::ffi::OsStr::to_str).map(|e| e.to_ascii_lowercase()).unwrap_or_default() != "xlsx" {
                    return Err(format!("{excel}: the Master Excel source for a new project must be a .xlsx workbook"));
                }
                let num = (1..=MAX_CHAPTERS as u32)
                    .find(|n| {
                        source
                            .file_stem()
                            .and_then(std::ffi::OsStr::to_str)
                            .is_some_and(|stem| deduce_chapter_title(stem, *n) != stem.replace(['_', '-'], " ").trim())
                    })
                    .unwrap_or(1);
                let title = source.file_stem().and_then(std::ffi::OsStr::to_str).map(|stem| deduce_chapter_title(stem, num)).unwrap_or_default();
                m.publication_title = title.clone();
                m.front_matter.workbook = relative_to_proj(&dir, &excel);
                m.cover.source = m.front_matter.workbook.clone();
                m.chapters = vec![ChapterSpec { chapter: num, path: m.front_matter.workbook.clone(), title }];
            } else if let Some(ctx) = &ctx {
                let orch = crate::dock::pubgen::workspace::get_state(ctx);
                if orch.has_active_workspace() {
                    m.publication_title = orch.meta_title.clone();
                    if let Some(doc) = orch.recent_documents.first() {
                        m.front_matter.workbook = relative_to_proj(&dir, doc);
                        m.cover.source = m.front_matter.workbook.clone();
                    }
                    if !orch.cards.is_empty() {
                        let doc_rel = m.front_matter.workbook.clone();
                        m.chapters = orch
                            .cards
                            .iter()
                            .enumerate()
                            .map(|(i, c)| ChapterSpec {
                                chapter: (i + 1) as u32,
                                path: if c.source.is_empty() || c.source == "Tanpa sumber" { doc_rel.clone() } else { c.source.clone() },
                                title: c.title.clone(),
                            })
                            .collect();
                    }
                }
            }
            m
        }
    };
    if ctx.is_some() {
        apply_project_state(&mut manifest, &profile_id, bilingual, cover_style);
    }
    if let Some(dialog) = dialog.as_ref() {
        merge_project_dialog(&mut manifest, dialog, &dir);
    }
    // The saved file is a version 2 recipe: the profile and panel settings that generated the
    // pages ride along, so reopening or recompiling reproduces the publication exactly.
    if let Some((profile, settings)) = recipe {
        manifest.version = manifest.version.max(2);
        manifest.profile_data = Some(profile);
        manifest.generate_settings = Some(settings);
    }
    if manifest.chapters.is_empty() {
        return Err("nothing to save: open a publication project, generate from Excel or fill the New Publication Project dialog first".into());
    }
    write_manifest(&save_path, &manifest)?;
    let path_str = save_path.to_string_lossy().to_string();
    remember_manifest(app, &path_str)?;
    if let Some(ctx) = &ctx {
        let summary = CompilePlan::load(&save_path).map(|plan| plan.summary_line()).unwrap_or_else(|_| path_str.clone());
        let status = format!("Saved publication project to {path_str}");
        super::super::with_state(ctx, |st| {
            st.compile_manifest_path = path_str.clone();
            st.compile_checked = path_str.clone();
            st.compile_summary = summary.clone();
            st.compile_status = Some((status, true));
            if let Some(d) = st.compile_new_dialog.as_mut() {
                d.manifest_save_path = path_str.clone();
                d.error_message = None;
            }
        });
        let mut orch = crate::dock::pubgen::workspace::get_state(ctx);
        if orch.has_active_workspace() {
            orch.is_dirty = false;
            let now = crate::dock::pubgen::workspace::format_now();
            let lang = app.ui.language.clone();
            orch.execution_log
                .push(format!("[{now}] {}", crate::i18n::tr(&lang, "Publication project saved to {path}").replace("{path}", &path_str)));
            crate::dock::pubgen::workspace::set_state(ctx, orch);
        }
        ctx.request_repaint();
        return Ok(serde_json::json!({"manifest": path_str, "chapters": manifest.chapters.len(), "summary": summary}));
    }
    Ok(serde_json::json!({"manifest": path_str, "chapters": manifest.chapters.len()}))
}

/// Overlay the panel's live settings onto a manifest: the language mode and cover style the
/// user just switched, and the active publication profile.
pub(super) fn apply_project_state(manifest: &mut ProjectManifest, profile_id: &str, bilingual: bool, cover_style: usize) {
    manifest.bilingual = bilingual;
    manifest.cover.style = cover_style;
    manifest.profile = if profile_id == "custom" { None } else { Some(profile_id.to_string()) };
}

/// Take the fields the open New Publication Project dialog holds over the manifest being saved.
pub(super) fn merge_project_dialog(manifest: &mut ProjectManifest, dialog: &NewProjectDialog, dir: &Path) {
    let rel = |raw: &str| relative_to_proj(dir, raw);
    if !dialog.publication_title.trim().is_empty() {
        manifest.publication_title = dialog.publication_title.trim().to_string();
    }
    manifest.bilingual = dialog.bilingual;
    manifest.output.document = rel(&dialog.output_document);
    manifest.output.pdf = if dialog.export_pdf { rel(&dialog.output_pdf) } else { String::new() };
    if !dialog.chapters.is_empty() {
        manifest.chapters =
            dialog.chapters.iter().map(|c| ChapterSpec { chapter: c.chapter, path: rel(&c.path), title: c.title.trim().to_string() }).collect();
    }
    manifest.cover.source = rel(&dialog.cover_source);
    manifest.cover.style = dialog.cover_style;
    manifest.cover.theme_preset = dialog.cover_theme_preset;
    manifest.cover.include_inside = dialog.cover_include_inside;
    manifest.cover.include_back = dialog.cover_include_back;
    manifest.front_matter.workbook = rel(&dialog.front_matter_workbook);
    manifest.pagination = PaginationSpec {
        front_matter_format: dialog.pagination_front_format.clone(),
        body_format: dialog.pagination_body_format.clone(),
        restart_at_body: dialog.pagination_restart_body,
    };
    let mut lists = Vec::new();
    if dialog.toc_contents {
        lists.push("contents".into());
    }
    if dialog.toc_tables {
        lists.push("tables".into());
    }
    if dialog.toc_charts {
        lists.push("charts".into());
    }
    manifest.toc = TocSpec {
        placement: dialog.toc_placement.clone(),
        lists,
        title_bilingual: dialog.toc_title_bilingual,
        hanging_indent: dialog.toc_hanging_indent,
    };
    manifest.header_footer.preset = dialog.header_footer_preset.clone();
    manifest.build.export_pdf = dialog.export_pdf;
}

#[cfg(test)]
mod tests {
    use super::{unsatisfied_card_sources, workspace_to_opened_project};
    use std::sync::Arc;

    /// The demo workspace lists relative sidecar paths no working directory holds, so a package
    /// saved from it cannot render 13 of its 14 cards — the save must say so.
    #[test]
    fn demo_workspace_reports_missing_card_sources() {
        let orch = crate::dock::pubgen::workspace::OrchestratorWorkspaceState::default();
        let opened = workspace_to_opened_project(&orch);
        let missing = unsatisfied_card_sources(&opened);
        assert!(missing.iter().any(|m| m == "csv/POINT.csv"), "missing: {missing:?}");
        assert_eq!(missing.len(), 13);
    }

    /// Caching the sidecars the demo cards name makes every source satisfiable.
    #[test]
    fn cached_sidecars_satisfy_card_sources() {
        let mut orch = crate::dock::pubgen::workspace::OrchestratorWorkspaceState::default();
        let keys = [
            "csv/POINT.csv", "csv/C1_line.csv", "csv/T1.csv", "csv/T2.csv", "csv/T3.csv", "csv/T4.csv",
            "rtf/U1.rtf", "rtf/U2.rtf", "rtf/U4.rtf", "rtf/U4_5.rtf", "rtf/U5.rtf", "rtf/U6.rtf", "G1.png",
        ];
        let cache = Arc::get_mut(&mut orch.cached_content).expect("sole owner");
        for key in keys {
            cache.insert(key.to_string(), b"demo".to_vec());
        }
        let opened = workspace_to_opened_project(&orch);
        assert_eq!(unsatisfied_card_sources(&opened), Vec::<String>::new());
    }
}
