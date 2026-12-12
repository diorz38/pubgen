//! Compile job state machine and step-by-step publication build execution.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use designcraft_doc::{Selection, TextSel};

use super::super::{
    PubgenState, TOC_NARRATIVE_STYLE, TocPlan, apply_excel_cover, execute_convert_excel, execute_generate_back_cover, execute_generate_front_cover,
    execute_generate_inside_cover, execute_generate_pages, generate_toc, is_chart_type, is_divider_type, is_ulasan_type, load_card1_csv,
    toc_kind_title, toc_story_page,
};
#[cfg(test)]
use super::ProjectManifest;
use super::dialog::{relative_to_proj, write_manifest};
use super::{ChapterPlan, ChapterSource, CompilePlan, CompileStep, HeaderScope, MAX_PAGE_PLAN, PagePlanEntry, effective_profile};
use crate::DesignApp;

/// One compiled chapter in the report.
#[derive(Clone, Debug)]
pub(crate) struct ChapterReport {
    pub chapter: u32,
    pub workbook: String,
    pub pages: usize,
    pub tables: usize,
    pub charts: usize,
}

/// What a finished compile produced.
#[derive(Clone, Debug, Default)]
pub(crate) struct CompileReport {
    pub document: String,
    pub pdf: Option<String>,
    pub pages: usize,
    pub chapters: Vec<ChapterReport>,
    pub warnings: Vec<String>,
    pub elapsed_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum JobState {
    Running,
    Done,
    Cancelled,
    Failed(String),
}

/// One step's result: the job keeps going, or it stopped and says why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StepOutcome {
    Pending,
    Done,
    Cancelled,
    Failed(String),
}

#[derive(Clone, Debug)]
struct PreparedChapter {
    state: PubgenState,
    /// Leading `G`/`Note`/`Ulasan` rows before the first divider (front matter of a chapter that
    /// has no dedicated workbook).
    narrative_prefix: usize,
}

/// One catalog row, as the page plan records it.
#[derive(Clone, Debug)]
struct RowMeta {
    kind: String,
    number: String,
    title: String,
    file: String,
}

/// One page-generating emit: where it started in the document and which rows it consumed. The
/// finished compile turns these into the manifest's page plan.
#[derive(Clone, Debug)]
struct EmitRecord {
    chapter: u32,
    front_matter: bool,
    source: String,
    start_page: usize,
    pages: usize,
    rows: Vec<RowMeta>,
}

/// The compiler's step machine. A panel advances it one step per frame; `run_all` runs it in one
/// call for the command palette, the control channel and tests.
#[derive(Clone, Debug)]
pub(crate) struct CompileJob {
    pub(crate) plan: CompilePlan,
    steps: Vec<CompileStep>,
    next: usize,
    pub(crate) state: JobState,
    /// The document the compiler created; a switch to another tab stops the job instead of
    /// building chapters into the wrong document.
    doc_uid: Option<u64>,
    pub(super) base: PubgenState,
    prepared: Vec<Option<PreparedChapter>>,
    pub(super) front_matter_rows: usize,
    pub(super) body_start: Option<usize>,
    back_cover: Option<usize>,
    pub(super) toc_pages: Vec<(String, usize)>,
    chapter_ranges: Vec<usize>,
    chapter_stats: Vec<ChapterReport>,
    warnings: Vec<String>,
    started: Instant,
    cancelled: Arc<AtomicBool>,
    report: CompileReport,
    inside_cover_page: Option<usize>,
    emit_log: Vec<EmitRecord>,
    page_plan: Vec<PagePlanEntry>,
}

struct EmitSpec<'a> {
    from: usize,
    to: usize,
    chapter: u32,
    front_matter: bool,
    source: &'a str,
}

impl CompileJob {
    pub(crate) fn new(plan: CompilePlan) -> Self {
        let mut base = PubgenState {
            bilingual_output: plan.manifest.bilingual,
            toc_pair_bilingual: plan.manifest.bilingual,
            cover_style: plan.manifest.cover.style,
            cover_theme_preset: plan.manifest.cover.theme_preset,
            cover_include_inside_back: false,
            toc_hanging_indent: plan.manifest.toc.hanging_indent,
            translate_with_ai: false,
            ..PubgenState::default()
        };
        if !plan.manifest.publication_title.trim().is_empty() {
            base.cover_title = plan.manifest.publication_title.trim().to_string();
        }
        // A version 2 manifest that carries the recipe — the profile's styling flags and the panel
        // settings saved with the project — compiles from it. Version 1 files, and v2 files that
        // only hold a page plan, compile exactly as they always did.
        if plan.manifest.version >= 2 && (plan.manifest.profile_data.is_some() || plan.manifest.generate_settings.is_some()) {
            if let Some(prof) = effective_profile(&plan.manifest) {
                base.apply_profile(prof, false);
                base.cover_include_inside_back = false;
                base.translate_with_ai = false;
                base.bilingual_output = plan.manifest.bilingual;
                base.toc_pair_bilingual = plan.manifest.bilingual;
                base.cover_style = plan.manifest.cover.style;
                base.cover_theme_preset = plan.manifest.cover.theme_preset;
                base.toc_hanging_indent = plan.manifest.toc.hanging_indent;
            }
            if let Some(settings) = &plan.manifest.generate_settings {
                settings.apply_to(&mut base);
                base.translate_with_ai = false;
            }
        }
        let steps = plan.steps();
        let warnings = plan.warnings.clone();
        let prepared = (0..plan.chapters.len()).map(|_| None).collect();
        Self {
            plan,
            steps,
            next: 0,
            state: JobState::Running,
            doc_uid: None,
            base,
            prepared,
            front_matter_rows: 0,
            body_start: None,
            back_cover: None,
            toc_pages: Vec::new(),
            chapter_ranges: Vec::new(),
            chapter_stats: Vec::new(),
            warnings,
            started: Instant::now(),
            cancelled: Arc::new(AtomicBool::new(false)),
            report: CompileReport::default(),
            inside_cover_page: None,
            emit_log: Vec::new(),
            page_plan: Vec::new(),
        }
    }

    pub(crate) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    /// A job that merely claims to run: the menu bar's ● marker tests only need the flag.
    #[cfg(test)]
    pub(crate) fn fake_running() -> Self {
        Self::new(CompilePlan {
            manifest: ProjectManifest::default(),
            manifest_path: std::path::PathBuf::new(),
            output_document: std::path::PathBuf::new(),
            output_pdf: None,
            chapters: Vec::new(),
            warnings: Vec::new(),
        })
    }

    pub(crate) fn progress(&self) -> (usize, usize) {
        (self.next.min(self.steps.len()), self.steps.len())
    }

    /// The step about to run, for the progress line.
    pub(crate) fn current_step(&self) -> Option<String> {
        self.steps.get(self.next).map(|s| s.label(&self.plan))
    }

    pub(crate) fn report(&self) -> &CompileReport {
        &self.report
    }

    /// Run one step. Errors name the step and (for a chapter) the workbook.
    pub(crate) fn advance(&mut self, app: &mut DesignApp) -> StepOutcome {
        if self.state != JobState::Running {
            return match &self.state {
                JobState::Failed(e) => StepOutcome::Failed(e.clone()),
                JobState::Cancelled => StepOutcome::Cancelled,
                _ => StepOutcome::Done,
            };
        }
        if self.cancelled.load(Ordering::Relaxed) {
            self.state = JobState::Cancelled;
            return StepOutcome::Cancelled;
        }
        if let Some(uid) = self.doc_uid
            && app.session.active().map(|d| d.uid) != Some(uid)
        {
            let message = "the compiled document is no longer active; switch back to it and compile again".to_string();
            self.state = JobState::Failed(message.clone());
            return StepOutcome::Failed(message);
        }
        let Some(step) = self.steps.get(self.next).cloned() else {
            self.finish(app);
            return StepOutcome::Done;
        };
        match self.run_step(app, &step) {
            Ok(()) => {
                if matches!(step, CompileStep::NewDocument) {
                    self.doc_uid = app.session.active().map(|d| d.uid);
                }
                self.next = self.next.saturating_add(1);
                if self.next >= self.steps.len() {
                    self.finish(app);
                    StepOutcome::Done
                } else {
                    StepOutcome::Pending
                }
            }
            Err(e) => {
                let message = format!("{}: {e}", step.label(&self.plan));
                self.state = JobState::Failed(message.clone());
                StepOutcome::Failed(message)
            }
        }
    }

    /// Run every step, for the command palette, the control channel and tests.
    pub(crate) fn run_all(&mut self, app: &mut DesignApp) -> Result<CompileReport, String> {
        loop {
            match self.advance(app) {
                StepOutcome::Pending => {}
                StepOutcome::Done => return Ok(self.report.clone()),
                StepOutcome::Cancelled => return Err("compile cancelled".into()),
                StepOutcome::Failed(e) => return Err(e),
            }
        }
    }

    fn finish(&mut self, app: &mut DesignApp) {
        self.state = JobState::Done;
        self.report.document = self.plan.output_document.display().to_string();
        self.report.pdf = self.plan.output_pdf.as_ref().map(|p| p.display().to_string());
        self.report.pages = page_count(app).unwrap_or(0);
        self.report.chapters = std::mem::take(&mut self.chapter_stats);
        self.report.warnings = std::mem::take(&mut self.warnings);
        self.report.elapsed_ms = self.started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
        self.build_page_plan(app);
        self.update_manifest_recipe();
        if !self.warnings.is_empty() {
            self.report.warnings.append(&mut self.warnings);
        }
    }

    /// Name every page of the finished document: the covers and lists we placed, and each catalog
    /// row in order — blank pages included, because even-start padding shifts rows off their index.
    fn build_page_plan(&mut self, app: &mut DesignApp) {
        let total = match page_count(app) {
            Ok(total) if total > 0 => total,
            _ => return,
        };
        let cover_source = relative_to_proj(self.plan.dir(), self.plan.manifest.cover.source.trim());
        let mut slots: Vec<Option<PagePlanEntry>> = (0..total).map(|_| None).collect();
        slots[0] = Some(PagePlanEntry { page: 1, kind: "frontCover".into(), source: cover_source, ..Default::default() });
        if let Some(idx) = self.inside_cover_page.filter(|i| *i < total) {
            let slot = &mut slots[idx];
            if slot.is_none() {
                *slot = Some(PagePlanEntry { page: idx + 1, kind: "insideCover".into(), ..Default::default() });
            }
        }
        let toc_pages = self.toc_pages.clone();
        for (list, page) in &toc_pages {
            let pages = self.toc_story_pages(app, list);
            let pages = if pages.is_empty() { vec![*page] } else { pages };
            for idx in pages {
                if idx < total && slots[idx].is_none() {
                    slots[idx] = Some(PagePlanEntry { page: idx + 1, kind: "toc".into(), list: list.clone(), ..Default::default() });
                }
            }
        }
        let mut unplaced = 0usize;
        for record in &self.emit_log {
            let end = record.start_page.saturating_add(record.pages).min(total);
            let mut cursor = record.start_page;
            let mut rows = record.rows.iter().peekable();
            while cursor < end {
                let empty = app.session.active().is_some_and(|a| page_is_empty(&a.doc, cursor));
                let entry = if rows.peek().is_some() && !empty {
                    if let Some(row) = rows.next() {
                        PagePlanEntry {
                            page: cursor + 1,
                            kind: if record.front_matter { "frontMatter".to_string() } else { row.kind.clone() },
                            chapter: record.chapter,
                            number: row.number.clone(),
                            title: row.title.clone(),
                            source: record.source.clone(),
                            file: row.file.clone(),
                            list: String::new(),
                        }
                    } else {
                        PagePlanEntry { page: cursor + 1, kind: "blank".into(), ..Default::default() }
                    }
                } else {
                    PagePlanEntry { page: cursor + 1, kind: "blank".into(), ..Default::default() }
                };
                if slots[cursor].is_none() {
                    slots[cursor] = Some(entry);
                }
                cursor = cursor.saturating_add(1);
            }
            unplaced = unplaced.saturating_add(rows.count());
        }
        if unplaced > 0 {
            self.warnings.push(format!("the page plan could not place {unplaced} catalog row(s) on a page"));
        }
        if let Some(idx) = self.back_cover.filter(|i| *i < total) {
            let slot = &mut slots[idx];
            if slot.is_none() {
                *slot = Some(PagePlanEntry { page: idx + 1, kind: "backCover".into(), ..Default::default() });
            }
        }
        let mut plan = Vec::with_capacity(total);
        for (idx, slot) in slots.iter_mut().enumerate() {
            let entry = slot.take().unwrap_or_else(|| PagePlanEntry {
                page: idx + 1,
                kind: if app.session.active().is_some_and(|a| page_is_empty(&a.doc, idx)) { "blank" } else { "content" }.into(),
                ..Default::default()
            });
            plan.push(entry);
        }
        if plan.len() > MAX_PAGE_PLAN {
            plan.truncate(MAX_PAGE_PLAN);
            self.warnings.push(format!("the page plan was capped at {MAX_PAGE_PLAN} pages"));
        }
        self.page_plan = plan;
    }

    /// Every page the list's story occupies, so a spilling contents list names its whole run;
    /// empty when the story's pages can't be located (the recorded placeholder page is used then).
    fn toc_story_pages(&self, app: &mut DesignApp, list: &str) -> Vec<usize> {
        let Some(active) = app.session.active() else { return Vec::new() };
        let doc = &active.doc;
        let title = list_title(list, self.toc_title_bilingual());
        let Some(story) = doc.tocs.iter().find(|t| t.title.trim() == title.trim()).and_then(|t| doc.story(t.story)) else { return Vec::new() };
        let mut pages: Vec<usize> = story.frames.iter().filter_map(|f| doc.page_of_item(*f)).collect();
        pages.sort_unstable();
        pages.dedup();
        let (Some(first), Some(last)) = (pages.first().copied(), pages.last().copied()) else { return Vec::new() };
        if last.saturating_sub(first).saturating_add(1) > pages.len().saturating_mul(4).saturating_add(8) {
            return Vec::new();
        }
        (first..=last).collect()
    }

    /// Write the page plan back beside the document, so the manifest answers "what is on page N"
    /// with real page numbers. The profile and settings recipe is written by Save, which knows the
    /// panel; an auto-update of an older file adds only the plan, so recompiling it behaves as
    /// before.
    fn update_manifest_recipe(&mut self) {
        if self.plan.manifest_path.as_os_str().is_empty() || !self.plan.manifest_path.is_file() {
            return;
        }
        let mut manifest = self.plan.manifest.clone();
        manifest.version = manifest.version.max(2);
        manifest.page_plan = std::mem::take(&mut self.page_plan);
        match write_manifest(&self.plan.manifest_path, &manifest) {
            Ok(()) => self.plan.manifest = manifest,
            Err(e) => self.warnings.push(format!("the manifest's page plan was not updated: {e}")),
        }
    }

    fn run_step(&mut self, app: &mut DesignApp, step: &CompileStep) -> Result<(), String> {
        match step {
            CompileStep::NewDocument => self.new_document(app),
            CompileStep::MasterSetup => self.master_setup(app),
            CompileStep::FrontCover => self.front_cover(app),
            CompileStep::InsideCover => self.inside_cover(app),
            CompileStep::NormalizeSeedPage => self.normalize_seed_page(app),
            CompileStep::FrontMatter => self.front_matter(app),
            CompileStep::TocPlaceholders => self.toc_placeholders(app),
            CompileStep::Chapter(i) => self.chapter(app, *i),
            CompileStep::BackCover => self.back_cover(app),
            CompileStep::TocFinalize => self.toc_finalize(app),
            CompileStep::Sections => self.sections(app),
            CompileStep::RunningHeaders => self.running_headers(app),
            CompileStep::SaveDocument => {
                let path = self.plan.output_document.to_string_lossy().to_string();
                app.run("file.saveAs", serde_json::json!({ "path": path })).map_err(|e| format!("{}: {e}", self.plan.output_document.display()))?;
                Ok(())
            }
            CompileStep::ExportPdf => {
                let Some(path) = &self.plan.output_pdf else { return Ok(()) };
                let path = path.to_string_lossy().to_string();
                app.run("file.exportPdf", serde_json::json!({ "path": path })).map_err(|e| format!("{}: {e}", path))?;
                Ok(())
            }
        }
    }

    fn new_document(&mut self, app: &mut DesignApp) -> Result<(), String> {
        let doc = &self.plan.manifest.document;
        let title = if self.plan.manifest.publication_title.trim().is_empty() {
            self.plan.manifest_path.file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("Publication").to_string()
        } else {
            self.plan.manifest.publication_title.trim().to_string()
        };
        app.run(
            "file.new",
            serde_json::json!({
                "preset": doc.preset,
                "facingPages": doc.facing_pages,
                "pages": 1,
                "title": title,
            }),
        )?;
        let m = &doc.margins_mm;
        app.run(
            "layout.documentSetup",
            serde_json::json!({
                "margins": { "top": m.top, "bottom": m.bottom, "inside": m.inside, "outside": m.outside },
                "bleed": doc.bleed_mm.max(0.0),
            }),
        )?;
        Ok(())
    }

    fn master_setup(&mut self, app: &mut DesignApp) -> Result<(), String> {
        app.run("layout.parents.new", serde_json::json!({ "prefix": "A", "name": "Body" }))?;
        Ok(())
    }

    fn front_cover(&mut self, app: &mut DesignApp) -> Result<(), String> {
        if let Some(source) = self.cover_workbook()? {
            match execute_convert_excel(&source.to_string_lossy()) {
                Ok(pkg) => match pkg.cover {
                    Some(cover) => apply_excel_cover(&mut self.base, &cover, source.parent()),
                    None => self.warnings.push(format!("{}: no COVER sheet, using the cover defaults", source.display())),
                },
                Err(e) => self.warnings.push(format!("{}: cover values not read: {e}", source.display())),
            }
        } else {
            self.warnings.push("no cover workbook with a COVER sheet; using the cover defaults".into());
        }
        execute_generate_front_cover(app, &self.base)?;
        Ok(())
    }

    fn inside_cover(&mut self, app: &mut DesignApp) -> Result<(), String> {
        let before = page_count(app)?;
        execute_generate_inside_cover(app)?;
        // The page goes between the cover and the seeded page (normalize_seed_page expects the
        // seed where it was); the document is cover, inside cover, seed.
        if page_count(app)? > before {
            self.inside_cover_page = Some(before.saturating_sub(1));
        }
        Ok(())
    }

    /// The manifest's cover workbook, else the first chapter workbook carrying a COVER sheet.
    fn cover_workbook(&self) -> Result<Option<PathBuf>, String> {
        if !self.plan.manifest.cover.source.trim().is_empty() {
            let path = self.plan.resolve(&self.plan.manifest.cover.source);
            if !path.is_file() {
                return Err(format!("cover.source: {} is not a file", path.display()));
            }
            return Ok(Some(path));
        }
        for chapter in &self.plan.chapters {
            let ChapterSource::Workbook(path) = &chapter.source else { continue };
            if workbook_has_cover_sheet(path) {
                return Ok(Some(path.clone()));
            }
        }
        Ok(None)
    }

    fn normalize_seed_page(&mut self, app: &mut DesignApp) -> Result<(), String> {
        let candidate = if self.plan.manifest.cover.include_inside { 2 } else { 1 };
        let (total, empty) = {
            let active = app.session.active().ok_or("no active document")?;
            (active.doc.page_count(), page_is_empty(&active.doc, candidate))
        };
        if candidate >= total {
            return Ok(());
        }
        if empty {
            app.run("layout.pages.delete", serde_json::json!({ "pages": [candidate] }))?;
        } else {
            self.warnings.push(format!("page {} kept: the seeded page is not empty", candidate + 1));
        }
        Ok(())
    }

    fn front_matter(&mut self, app: &mut DesignApp) -> Result<(), String> {
        if self.plan.has_front_matter() {
            let path = self.plan.resolve(self.plan.manifest.front_matter.workbook.trim());
            if !path.is_file() {
                return Err(format!("front_matter.workbook: {} is not a file", path.display()));
            }
            let plan = ChapterPlan { chapter: 0, title: "Front matter".into(), source: ChapterSource::Workbook(path) };
            let prepared = self.prepare(&plan)?;
            let len = prepared.state.card1_records.len();
            if len == 0 {
                self.warnings.push("front_matter.workbook: the catalog has no rows".into());
                return Ok(());
            }
            let src = relative_to_proj(self.plan.dir(), &plan.source.workbook().to_string_lossy());
            let pages = self.emit(app, &prepared.state, EmitSpec { from: 1, to: len, chapter: 0, front_matter: true, source: &src })?;
            if pages == 0 {
                self.warnings.push("front_matter.workbook: no pages were generated".into());
            }
            return Ok(());
        }
        let Some(first) = self.plan.chapters.first().cloned() else { return Ok(()) };
        let prepared = self.prepare(&first)?;
        let rows = prepared.narrative_prefix;
        self.front_matter_rows = rows;
        if rows == 0 {
            self.warnings.push(format!("{}: no leading narrative rows, so the lists follow the inside cover", first.label()));
        } else {
            let src = relative_to_proj(self.plan.dir(), &first.source.workbook().to_string_lossy());
            self.emit(app, &prepared.state, EmitSpec { from: 1, to: rows, chapter: first.chapter, front_matter: true, source: &src })?;
        }
        if let Some(slot) = self.prepared.first_mut() {
            *slot = Some(prepared);
        }
        Ok(())
    }

    fn toc_placeholders(&mut self, app: &mut DesignApp) -> Result<(), String> {
        let lists = &self.plan.manifest.toc.lists;
        if lists.is_empty() {
            return Ok(());
        }
        let total = page_count(app)?;
        app.run("layout.pages.insert", serde_json::json!({ "after": total.saturating_sub(1), "count": lists.len() }))?;
        self.toc_pages = lists.iter().enumerate().map(|(i, list)| (list.clone(), total + i)).collect();
        Ok(())
    }

    fn chapter(&mut self, app: &mut DesignApp, index: usize) -> Result<(), String> {
        let Some(plan) = self.plan.chapters.get(index).cloned() else {
            return Err(format!("chapter {index} is not planned"));
        };
        let prepared = match self.prepared.get_mut(index).and_then(Option::take) {
            Some(prepared) => prepared,
            None => self.prepare(&plan)?,
        };
        let len = prepared.state.card1_records.len();
        let from = if index == 0 && self.front_matter_rows > 0 { self.front_matter_rows.saturating_add(1) } else { 1 };
        let start = page_count(app)?;
        let (pages, tables, charts) = if from > len {
            self.warnings.push(format!("{}: no body rows after the front matter", plan.label()));
            (0, 0, 0)
        } else {
            let (tables, charts) = count_kinds(&prepared.state, from, len);
            let src = relative_to_proj(self.plan.dir(), &plan.source.workbook().to_string_lossy());
            let pages = self.emit(app, &prepared.state, EmitSpec { from, to: len, chapter: plan.chapter, front_matter: false, source: &src })?;
            (pages, tables, charts)
        };
        if pages > 0 {
            self.chapter_ranges.push(start);
            if self.body_start.is_none() {
                self.body_start = Some(start);
            }
        }
        self.chapter_stats.push(ChapterReport {
            chapter: plan.chapter,
            workbook: plan.source.workbook().display().to_string(),
            pages,
            tables,
            charts,
        });
        Ok(())
    }

    fn back_cover(&mut self, app: &mut DesignApp) -> Result<(), String> {
        let total = page_count(app)?;
        execute_generate_back_cover(app, &self.base)?;
        if page_count(app)? > total {
            self.back_cover = Some(page_count(app)?.saturating_sub(1));
        } else {
            self.warnings.push("the back cover was not added".into());
        }
        Ok(())
    }

    fn toc_finalize(&mut self, app: &mut DesignApp) -> Result<(), String> {
        if self.toc_pages.is_empty() {
            return Ok(());
        }
        let mut added = 0usize;
        for pass in 0..2 {
            let mut pass_added = 0usize;
            for (list, page) in self.toc_pages.clone() {
                let st = self.toc_state(&list);
                let plan = TocPlan::from_state(&st);
                let (_entries, pages_added) = generate_toc(app, &st, page.saturating_add(pass_added), &plan, true)?;
                pass_added = pass_added.saturating_add(pages_added as usize);
            }
            added = added.saturating_add(pass_added);
            if pass_added == 0 {
                break;
            }
            if pass == 1 {
                self.warnings.push(format!("the lists still grew by {pass_added} page(s) on the second pass"));
            }
            self.refresh_toc_pages(app);
        }
        // Lists before the body (the default placement) move the body and the back cover; lists at
        // the end move only the back cover.
        let before_body = self.body_start.is_some_and(|b| self.toc_pages.first().is_some_and(|(_, p)| *p < b));
        if before_body && let Some(start) = self.body_start {
            self.body_start = Some(start.saturating_add(added));
            // Pages at or after the body's first page move with it; the emit log and the chapter
            // ranges keep pointing at the right pages.
            for range in &mut self.chapter_ranges {
                if *range >= start {
                    *range = range.saturating_add(added);
                }
            }
            for record in &mut self.emit_log {
                if record.start_page >= start {
                    record.start_page = record.start_page.saturating_add(added);
                }
            }
        }
        if let Some(back) = self.back_cover {
            self.back_cover = Some(back.saturating_add(added));
        }
        self.refresh_toc_pages(app);
        Ok(())
    }

    /// Look each list up by title: generating one list can move the next.
    fn refresh_toc_pages(&mut self, app: &mut DesignApp) {
        let Some(active) = app.session.active() else { return };
        let mut found = Vec::with_capacity(self.toc_pages.len());
        for (list, page) in &self.toc_pages {
            let title = list_title(list, self.toc_title_bilingual());
            let located = active.doc.tocs.iter().find(|t| t.title.trim() == title.trim()).and_then(|t| toc_story_page(app, t.story));
            found.push((list.clone(), located.unwrap_or(*page)));
        }
        self.toc_pages = found;
    }

    fn toc_title_bilingual(&self) -> bool {
        self.plan.manifest.toc.title_bilingual && self.plan.manifest.bilingual
    }

    pub(super) fn toc_state(&self, list: &str) -> PubgenState {
        let mut st = self.base.clone();
        st.toc_kind = match list {
            "tables" => 1,
            "charts" => 2,
            _ => 3,
        };
        st.toc_title = list_title(list, self.toc_title_bilingual());
        st.toc_include_self = false;
        st.toc_hanging_indent = self.plan.manifest.toc.hanging_indent;
        st.toc_pair_bilingual = self.plan.manifest.bilingual;
        st.bilingual_output = self.plan.manifest.bilingual;
        st.card1_records.clear();
        st
    }

    fn sections(&mut self, app: &mut DesignApp) -> Result<(), String> {
        let p = &self.plan.manifest.pagination;
        app.run("layout.section", serde_json::json!({ "page": 1, "startNumber": 1, "style": p.front_matter_format }))?;
        let Some(body) = self.body_start else { return Ok(()) };
        let mut params = serde_json::json!({
            "page": body.saturating_add(1),
            "style": p.body_format,
        });
        if p.restart_at_body {
            params["startNumber"] = serde_json::json!(1);
        }
        app.run("layout.section", params)?;

        for (i, &page_idx) in self.chapter_ranges.iter().enumerate() {
            if let Some(ch) = self.plan.chapters.get(i) {
                let marker = ch.title.trim();
                if !marker.is_empty() {
                    let _ = app.run(
                        "layout.section",
                        serde_json::json!({
                            "page": page_idx + 1,
                            "marker": marker,
                        }),
                    );
                }
            }
        }
        super::super::pages::substitute_a02_placeholders(app, &self.base);
        Ok(())
    }

    fn running_headers(&mut self, app: &mut DesignApp) -> Result<(), String> {
        const STYLE: &str = "Running Header";
        let has_style = app.session.active().is_some_and(|a| a.doc.styles.char_style(STYLE).is_some());
        if !has_style {
            app.run("style.character.create", serde_json::json!({ "name": STYLE }))?;
        }
        app.run(
            "variables.define",
            serde_json::json!({
                "name": STYLE,
                "type": "runningHeader",
                "style": STYLE,
                "character": true,
                "use": "lastOnPage",
            }),
        )?;
        for page in &self.chapter_ranges {
            if !tag_chapter_title(app, *page, STYLE)? {
                self.warnings.push(format!("page {}: no narrative chapter title to use as a running header", page + 1));
            }
        }
        let scope = match self.plan.header_scope() {
            HeaderScope::All => serde_json::json!("all"),
            HeaderScope::Body => {
                let Some(first) = self.body_start else { return Ok(()) };
                let last = self.back_cover.unwrap_or_else(|| page_count(app).unwrap_or(first + 1));
                serde_json::json!({ "range": [first + 1, last.max(first + 1)] })
            }
        };
        app.run("layout.headerFooter.apply", serde_json::json!({ "preset": self.plan.manifest.header_footer.preset, "scope": scope }))?;
        Ok(())
    }

    /// Convert a chapter's workbook (or use its catalog) into a scratch panel state, so a failed
    /// chapter never touches the user's Card 1/2 settings.
    fn prepare(&mut self, chapter: &ChapterPlan) -> Result<PreparedChapter, String> {
        let mut st = self.chapter_profile();
        match &chapter.source {
            ChapterSource::Workbook(path) => {
                let pkg = execute_convert_excel(&path.to_string_lossy())?;
                load_card1_csv(&mut st, &pkg.catalog_path);
                st.card2_sheet_tables = pkg.table_paths;
            }
            ChapterSource::Catalog { catalog, tables } => {
                load_card1_csv(&mut st, &catalog.to_string_lossy());
                st.card2_sheet_tables = tables.iter().map(|p| p.to_string_lossy().to_string()).collect();
            }
        }
        if st.card1_records.is_empty() {
            return Err(format!("{}: the catalog has no rows", chapter.label()));
        }
        let narrative_prefix = leading_narrative_rows(&st);
        Ok(PreparedChapter { state: st, narrative_prefix })
    }

    fn chapter_profile(&self) -> PubgenState {
        let mut st = self.base.clone();
        st.card1_path.clear();
        st.card1_records.clear();
        st.card1_headers.clear();
        st.card1_status = None;
        st.card2_path.clear();
        st.card2_matrix.clear();
        st.card2_sheet_tables.clear();
        st.card2_status = None;
        st.excel_batch_covers.clear();
        st.excel_had_cover = false;
        st.translate_with_ai = false;
        st.card1_preset = 0;
        st.card1_append = true;
        st.card1_range_all = true;
        st.card1_auto_insert_tables = true;
        st.card2_first_row_header = true;
        st.card2_col_numbers = true;
        st.card2_table_footer = true;
        st.card2_row_conditions = true;
        st
    }

    fn emit(&mut self, app: &mut DesignApp, st: &PubgenState, spec: EmitSpec<'_>) -> Result<usize, String> {
        let EmitSpec { from, to, chapter, front_matter, source } = spec;
        let mut st = st.clone();
        st.card1_range_all = from == 1 && to == st.card1_records.len();
        st.card1_range_from = from;
        st.card1_range_to = to;
        let before = page_count(app)?;
        execute_generate_pages(app, &st)?;
        let pages = page_count(app)?.saturating_sub(before);
        let file_col = super::super::csv::effective_col(st.card1_file_col, &st.card1_headers, &["file", "filename"], 3);
        let rows = st
            .card1_records
            .get(from.saturating_sub(1)..to)
            .unwrap_or_default()
            .iter()
            .map(|r| RowMeta {
                kind: row_page_kind(r.get(st.card1_type_col.min(2)).map(String::as_str).unwrap_or("").trim()).to_string(),
                number: r.get(st.card1_num_col.min(2)).map(|s| s.trim().to_string()).unwrap_or_default(),
                title: r.get(st.card1_title_col.min(2)).map(|s| s.trim().to_string()).unwrap_or_default(),
                file: r.get(file_col).map(|s| s.trim().to_string()).unwrap_or_default(),
            })
            .collect();
        self.emit_log.push(EmitRecord { chapter, front_matter, source: source.to_string(), start_page: before, pages, rows });
        Ok(pages)
    }
}

fn page_count(app: &DesignApp) -> Result<usize, String> {
    app.session.active().map(|a| a.doc.page_count()).ok_or_else(|| "no active document".to_string())
}

fn list_title(list: &str, bilingual: bool) -> String {
    let kind = match list {
        "tables" => 1,
        "charts" => 2,
        _ => 3,
    };
    toc_kind_title(kind, bilingual).unwrap_or("Contents").to_string()
}

fn workbook_has_cover_sheet(path: &Path) -> bool {
    super::super::excel::parse_xlsx_sheets(&path.to_string_lossy())
        .is_ok_and(|sheets| sheets.iter().any(|s| s.name.trim().eq_ignore_ascii_case("COVER")))
}

fn leading_narrative_rows(st: &PubgenState) -> usize {
    let mut rows = 0usize;
    for row in &st.card1_records {
        let kind = row.get(st.card1_type_col.min(2)).map(String::as_str).unwrap_or("").trim();
        if is_divider_type(kind) {
            break;
        }
        let narrative = kind.eq_ignore_ascii_case("G") || kind.eq_ignore_ascii_case("Note") || is_ulasan_type(kind);
        if !narrative {
            break;
        }
        rows = rows.saturating_add(1);
    }
    rows
}

fn count_kinds(st: &PubgenState, from: usize, to: usize) -> (usize, usize) {
    let start = from.saturating_sub(1);
    let mut tables = 0usize;
    let mut charts = 0usize;
    for row in st.card1_records.get(start..to).unwrap_or_default() {
        let kind = row.get(st.card1_type_col.min(2)).map(String::as_str).unwrap_or("").trim();
        if is_chart_type(kind) {
            charts = charts.saturating_add(1);
        } else if !is_divider_type(kind) && !is_ulasan_type(kind) && !kind.eq_ignore_ascii_case("G") && !kind.eq_ignore_ascii_case("Note") {
            tables = tables.saturating_add(1);
        }
    }
    (tables, charts)
}

/// The page plan's kind for a catalog row's type value.
fn row_page_kind(kind: &str) -> &'static str {
    if is_divider_type(kind) {
        "divider"
    } else if is_chart_type(kind) {
        "chart"
    } else if is_ulasan_type(kind) || kind.eq_ignore_ascii_case("G") || kind.eq_ignore_ascii_case("Note") {
        "narrative"
    } else {
        "table"
    }
}

pub(crate) fn page_is_empty(doc: &designcraft_doc::Document, page: usize) -> bool {
    let Some((si, pi)) = doc.page_loc(page) else { return false };
    let Some(spread) = doc.spreads.get(si) else { return false };
    if spread.pages.len() == 1 {
        return spread.items.is_empty();
    }
    !spread.items.iter().any(|it| spread.page_at_x(it.bounds().center().x) == Some(pi))
}

/// Apply the running-header character style to the divider page's chapter title. The paragraph
/// style stays whatever it was (`TOC Chapter` or `TOC Entry`), so the contents list keeps naming
/// exactly the pages it named before.
fn tag_chapter_title(app: &mut DesignApp, page: usize, style: &str) -> Result<bool, String> {
    let target = {
        let Some(active) = app.session.active() else { return Ok(false) };
        let doc = &active.doc;
        let on_page = |story: &designcraft_doc::Story| story.frames.iter().any(|f| doc.page_of_item(*f) == Some(page));
        let labelled = doc.spreads.iter().enumerate().find_map(|(si, spread)| {
            spread.items.iter().find_map(|item| {
                if !on_page_item(doc, si, spread, item, page) {
                    return None;
                }
                let label = format!("{} {}", item.label.to_lowercase(), item.name.to_lowercase());
                if !label.contains("title") || label.contains("title_en") {
                    return None;
                }
                let tf = item.text_frame()?;
                let story = doc.story(tf.story)?;
                (!story.text.trim().is_empty()).then_some((tf.story, story.len()))
            })
        });
        labelled.or_else(|| {
            doc.stories.iter().find_map(|(sid, story)| {
                let first = story.paras.iter().find(|p| !p.style.trim().is_empty())?;
                (first.style == TOC_NARRATIVE_STYLE && !story.text.trim().is_empty() && on_page(story)).then_some((*sid, story.len()))
            })
        })
    };
    let Some((sid, len)) = target else { return Ok(false) };
    if let Some(active) = app.session.active_mut() {
        active.selection = Selection::text(TextSel { story: sid, anchor: 0, focus: len, frame: None, cell: None });
    }
    app.run("style.character.apply", serde_json::json!({ "name": style }))?;
    if let Some(active) = app.session.active_mut() {
        active.selection = Selection::default();
    }
    Ok(true)
}

fn on_page_item(
    doc: &designcraft_doc::Document,
    spread_index: usize,
    spread: &designcraft_doc::Spread,
    item: &designcraft_doc::Item,
    page: usize,
) -> bool {
    let Some((si, pi)) = doc.page_loc(page) else { return false };
    si == spread_index && (spread.pages.len() == 1 || spread.page_at_x(item.bounds().center().x) == Some(pi))
}
