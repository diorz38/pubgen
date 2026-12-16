//! Headless execution of a staged publication through the engine commands.
//!
//! Every card is driven through CompileHost::run, so the same code runs against a GUI session and
//! the headless engine. A chart card is drawn with `pubgen-core`'s UI-free emitter, which mutates
//! the session directly. A card the compiler cannot draw becomes a diagnostic rather than a silent
//! omission.

use crate::host::CompileHost;
use crate::stage::StagedProject;
use pubgen_core::csv_matrix::{detect_delimiter, parse_csv_content_with_delim};
use pubgen_core::excel::ExcelSheetData;
use pubgen_core::profiles::ProfileManager;
use pubgen_core::{
    CardKind, CardScope, CardSource, ChapterReport, ChartData, DiagnosticItem, DiagnosticSeverity, Language, OpenedProject, ProfileId,
    ProfileService, PublicationCard, PublicationMetadata, TableData,
};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;

/// Millimetres to PostScript points.
fn mm_to_pt(mm: f32) -> f32 {
    mm * 72.0 / 25.4
}

/// Why one card could not be rendered.
///
/// `code` separates a project missing its own content (`input.missing`: the output cannot be
/// trusted) from a limit in the compiler's reach (`card.failed`: the content was there and the
/// engine refused it).
pub(crate) struct Fault {
    pub(crate) code: &'static str,
    pub(crate) message: String,
}

impl Fault {
    fn input(message: String) -> Self {
        Self { code: "input.missing", message }
    }

    /// Nothing to draw and no payload in the container: the compiler's reach, not the project.
    fn engine(message: String) -> Self {
        Self { code: "engine.chart", message }
    }
}

impl From<String> for Fault {
    fn from(message: String) -> Self {
        Self { code: "card.failed", message }
    }
}

/// What one run of the engine produced.
#[derive(Debug, Clone, Default)]
pub struct ExecOutcome {
    pub pages: usize,
    pub chapters: Vec<ChapterReport>,
    pub diagnostics: Vec<DiagnosticItem>,
    pub warnings: Vec<String>,
}

/// Builds the publication described by the project into the document held by the host.
pub fn execute_project(host: &mut dyn CompileHost, project: &OpenedProject, stage: &StagedProject) -> Result<ExecOutcome, String> {
    let metadata = &project.metadata;
    let profile = ProfileService::resolve(&metadata.profile_id).unwrap_or_else(|| ProfileService::for_id(ProfileId::BpsBrs));
    let geometry = &profile.geometry;
    let margins = json!({
        "top": mm_to_pt(geometry.margin_top_mm),
        "bottom": mm_to_pt(geometry.margin_bottom_mm),
        "left": mm_to_pt(geometry.margin_left_mm),
        "right": mm_to_pt(geometry.margin_right_mm),
        "inside": mm_to_pt(geometry.margin_left_mm),
        "outside": mm_to_pt(geometry.margin_right_mm),
    });
    run(
        host,
        "file.new",
        json!({
            "width": geometry.width_pt(),
            "height": geometry.height_pt(),
            "pages": 1,
            "facingPages": geometry.facing_pages,
            "margins": margins,
            "title": metadata.title,
        }),
    )?;

    // The heading styles exist before any narrative is placed: `toc.generate` collects only styles
    // the document already has, and the EPUB channel splits the book on `Heading 1`, so a document
    // whose narratives carry no headings of their own still needs both defined.
    ensure_style(host, "Heading 1", 24.0)?;
    ensure_style(host, "Heading 2", 18.0)?;
    ensure_style(host, "Table Title", 10.0)?;
    ensure_style(host, "Table Title En", 9.5)?;
    ensure_style(host, "Figure Title", 10.0)?;
    ensure_style(host, "Figure Title En", 9.5)?;

    let rich_profile = ProfileManager::get_profile(&metadata.profile_id);
    if rich_profile.structure.header_footer_preset.is_none()
        && (!profile.running_header_template.trim().is_empty() || !profile.running_footer_template.trim().is_empty())
    {
        let mut header = serde_json::Map::new();
        if !profile.running_header_template.trim().is_empty() {
            header.insert("left".into(), json!(profile.running_header_template));
        }
        let mut footer = serde_json::Map::new();
        if !profile.running_footer_template.trim().is_empty() {
            footer.insert("left".into(), json!(profile.running_footer_template));
        }
        let mut params = json!({
            "sided": if geometry.facing_pages { "double" } else { "single" },
            "scope": "all",
        });
        if let Some(obj) = params.as_object_mut() {
            if !header.is_empty() {
                obj.insert("header".into(), Value::Object(header));
            }
            if !footer.is_empty() {
                obj.insert("footer".into(), Value::Object(footer));
            }
        }
        run(host, "layout.headerFooter.apply", params)?;
    }

    let mut outcome = ExecOutcome::default();
    validate_catalog_mapping(project, stage, &mut outcome);
    let mut placed_any = false;
    let mut chapter_starts: Vec<(String, usize)> = Vec::new();
    let mut pending_tocs: Vec<(usize, &PublicationCard)> = Vec::new();
    for card in &metadata.cards {
        let divider_uses_template = card.kind == CardKind::Divider && resolve_divider_template(metadata, card).is_some();
        let new_page = (card.scope == CardScope::NewPage && card.kind != CardKind::Divider)
            || (card.kind == CardKind::Divider && !divider_uses_template);
        if new_page && placed_any {
            run(host, "layout.pages.insert", json!({"count": 1, "parent": "A"}))?;
        }
        if card.kind == CardKind::Toc {
            pending_tocs.push((page_count(host).max(1), card));
            placed_any = true;
            continue;
        }
        // One card the engine cannot draw is a diagnostic, not the end of the publication: the
        // document still builds and the report says exactly what is missing. Whole-document
        // commands (file.new, header/footer, save, export) stay fatal, above.
        let rendered = render_card(host, project, stage, card, &mut outcome, &mut chapter_starts);
        if let Err(fault) = rendered {
            let message = format!("card {} ({}) was not rendered: {}", card.id, card.title, fault.message);
            outcome.diagnostics.push(DiagnosticItem {
                severity: DiagnosticSeverity::Warning,
                stage: stage_of(&card.kind).into(),
                message: message.clone(),
                code: fault.code.into(),
                card: Some(card.id.clone()),
            });
            outcome.warnings.push(message);
        }
        placed_any = true;
    }

    let mut pages = apply_sections_and_tocs(host, project, &rich_profile, pending_tocs, &mut chapter_starts, &mut outcome);
    for (index, (title, start)) in chapter_starts.iter().enumerate() {
        let end = chapter_starts.get(index + 1).map_or(pages + 1, |(_, next)| *next);
        outcome.chapters.push(ChapterReport { chapter: (index as u32) + 1, title: title.clone(), pages: end.saturating_sub(*start).max(1) });
    }
    let hf_targets = HeaderFooterTargets {
        rich_profile: &rich_profile,
        stage,
        facing_pages: geometry.facing_pages,
        multiple_chapters: chapter_starts.len() > 1,
    };
    pages = apply_back_cover_and_headers(host, metadata, hf_targets, pages, &mut outcome);

    outcome.pages = pages;
    Ok(outcome)
}

fn apply_sections_and_tocs(
    host: &mut dyn CompileHost,
    project: &OpenedProject,
    rich_profile: &pubgen_core::profiles::PubgenProfile,
    pending_tocs: Vec<(usize, &PublicationCard)>,
    chapter_starts: &mut [(String, usize)],
    outcome: &mut ExecOutcome,
) -> usize {
    let pages = page_count(host);
    // Set front-matter Roman numbering and chapter section markers + Arabic body numbering BEFORE
    // generating TOCs so every TOC entry receives its true section-formatted page number.
    if rich_profile.structure.has_front_matter
        && rich_profile.structure.front_matter_numbering == "roman_lower"
        && pages >= 2
        && let Err(err) = run(host, "layout.section", json!({"page": 2, "style": "lowerRoman", "startNumber": 1}))
    {
        outcome.warnings.push(format!("section front-matter: {err}"));
    }
    for (idx, (title, start)) in chapter_starts.iter().enumerate() {
        let mut sec_params = json!({"page": *start, "marker": title});
        if idx == 0 && rich_profile.structure.restart_body_numbering {
            sec_params["style"] = json!("arabic");
            sec_params["startNumber"] = json!(1);
        }
        if let Err(err) = run(host, "layout.section", sec_params) {
            outcome.warnings.push(format!("section chapter {}: {err}", idx + 1));
        }
    }

    let multi_toc = pending_tocs.len() > 1;
    let mut toc_page_shift = 0usize;
    let mut resolved_toc_pages: Vec<(usize, &PublicationCard)> = Vec::with_capacity(pending_tocs.len());
    for (toc_page, toc_card) in pending_tocs {
        let target_page = toc_page + toc_page_shift;
        resolved_toc_pages.push((target_page, toc_card));
        match toc(host, project, toc_card, target_page, !multi_toc) {
            Ok(pages_added) if pages_added > 0 => {
                toc_page_shift += pages_added;
                for (_, start) in chapter_starts.iter_mut() {
                    if *start >= target_page {
                        *start += pages_added;
                    }
                }
            }
            Ok(_) => {}
            Err(err) => {
                let message = format!("card {} ({}) was not rendered: {err}", toc_card.id, toc_card.title);
                outcome.diagnostics.push(DiagnosticItem {
                    severity: DiagnosticSeverity::Warning,
                    stage: "toc".into(),
                    message: message.clone(),
                    code: "card.failed".into(),
                    card: Some(toc_card.id.clone()),
                });
                outcome.warnings.push(message);
            }
        }
    }
    if multi_toc {
        let mut pass2_shift = 0usize;
        for (target_page, toc_card) in resolved_toc_pages {
            let shifted_page = target_page + pass2_shift;
            match toc(host, project, toc_card, shifted_page, true) {
                Ok(added2) if added2 > 0 => {
                    pass2_shift += added2;
                    for (_, start) in chapter_starts.iter_mut() {
                        if *start >= shifted_page {
                            *start += added2;
                        }
                    }
                }
                Ok(_) => {}
                Err(err) => {
                    outcome.warnings.push(format!("toc pass 2 ({}): {err}", toc_card.id));
                }
            }
        }
    }
    page_count(host)
}

struct HeaderFooterTargets<'a> {
    rich_profile: &'a pubgen_core::profiles::PubgenProfile,
    stage: &'a StagedProject,
    facing_pages: bool,
    multiple_chapters: bool,
}

fn apply_back_cover_and_headers(
    host: &mut dyn CompileHost,
    metadata: &PublicationMetadata,
    targets: HeaderFooterTargets<'_>,
    mut pages: usize,
    outcome: &mut ExecOutcome,
) -> usize {
    let HeaderFooterTargets { rich_profile, stage, facing_pages, multiple_chapters } = targets;
    let has_explicit_back_cover = metadata.cards.iter().any(|c| {
        c.id.eq_ignore_ascii_case("BCV")
            || c.settings.get("role").and_then(Value::as_str).is_some_and(|r| r.eq_ignore_ascii_case("back_cover"))
    });
    let mut has_back_cover = has_explicit_back_cover;
    if rich_profile.structure.include_back_cover && !has_explicit_back_cover && multiple_chapters {
        let cover_card = metadata.cards.iter().find(|c| c.kind == CardKind::Cover);
        if crate::cover::draw_back_cover(host, metadata, cover_card, stage, outcome).is_ok() {
            pages = page_count(host);
            has_back_cover = true;
        }
    }

    if let Some(preset) = rich_profile.structure.header_footer_preset.as_deref()
        && pages >= 2
    {
        let body_end = if has_back_cover { pages.saturating_sub(1).max(2) } else { pages };
        let is_dda_preset = preset.eq_ignore_ascii_case("hf-dda");
        let hf_start = if is_dda_preset && pages > 3 { 4 } else { 2 };
        let footer_text = resolve_dda_footer_text(metadata);
        let mut params = json!({
            "preset": preset,
            "sided": if facing_pages { "double" } else { "single" },
            "scope": { "range": [hf_start, body_end.max(hf_start)] },
            "footer": { "single": footer_text, "left": footer_text, "right": footer_text },
        });
        if is_dda_preset {
            params["header"] = json!({
                "single": "{section}\u{e006}{page}",
                "left": "{section}\u{e006}{page}",
                "right": "{page}\u{e006}{section}",
            });
            params["objects"] = json!({
                "headerRule": false,
                "footerRule": false,
                "topAccentBar": false,
            });
        }
        if let Err(err) = run(host, "layout.headerFooter.apply", params) {
            outcome.warnings.push(format!("headerFooter: {err}"));
        }
    }
    pages
}

/// Validates an explicit `manifest.catalog` mapping against any staged catalog CSV (M3 A3.1/A3.2).
fn validate_catalog_mapping(project: &OpenedProject, stage: &StagedProject, outcome: &mut ExecOutcome) {
    let Some(mapping) = project.manifest.catalog.as_ref() else { return };
    let candidate = ["csv/catalog.csv", "catalog.csv"].into_iter().find(|rel| stage.path(rel).is_file());
    let Some(rel) = candidate else { return };
    let Ok(bytes) = fs::read(stage.path(rel)) else { return };
    let Ok(text) = String::from_utf8(bytes) else { return };
    let grid = parse_csv_content_with_delim(&text, detect_delimiter(&text));
    let Some(headers) = grid.first() else { return };
    if let Err(err) = mapping.resolve(rel, headers) {
        let message = err.to_string();
        outcome.diagnostics.push(DiagnosticItem {
            severity: DiagnosticSeverity::Error,
            stage: "catalog".into(),
            message: message.clone(),
            code: err.code.into(),
            card: None,
        });
        outcome.warnings.push(message);
    }
}

/// Executes a `CommandPlan` directly against `host` (roadmap M1 W1.3).
pub fn execute_plan(host: &mut dyn CompileHost, plan: &pubgen_core::CommandPlan) -> Result<ExecOutcome, String> {
    if host.doc().is_none() {
        run(host, "file.new", json!({"pages": 1, "facingPages": true, "title": "Publication"}))?;
    }
    ensure_style(host, "Heading 1", 24.0)?;
    ensure_style(host, "Heading 2", 18.0)?;
    ensure_style(host, "Table Title", 10.0)?;
    ensure_style(host, "Table Title En", 9.5)?;
    ensure_style(host, "Figure Title", 10.0)?;
    ensure_style(host, "Figure Title En", 9.5)?;

    let mut outcome = ExecOutcome::default();
    let mut placed_any = false;
    let mut chapter_starts: Vec<(u32, String, usize)> = Vec::new();

    for op in &plan.ops {
        match op {
            pubgen_core::PublicationOp::CreateCover { title, subtitle, release_no, agency } => {
                let (spread, rect) = page_rect(host, false)?;
                let mut text = title.clone();
                for extra in [subtitle, release_no, agency] {
                    if !extra.trim().is_empty() {
                        text.push('\n');
                        text.push_str(extra.trim());
                    }
                }
                run(host, "frame.create", json!({"spread": {"kind": "doc", "index": spread}, "rect": rect, "content": "text", "text": text, "caret": false}))?;
                clear_selection(host)?;
                placed_any = true;
            }
            pubgen_core::PublicationOp::CreateDivider { chapter, title } => {
                if placed_any {
                    run(host, "layout.pages.insert", json!({"count": 1}))?;
                }
                let (spread, rect) = page_rect(host, true)?;
                run(host, "frame.create", json!({"spread": {"kind": "doc", "index": spread}, "rect": rect, "content": "text", "text": title}))?;
                run(host, "style.paragraph.apply", json!({"name": "Heading 1"}))?;
                clear_selection(host)?;
                chapter_starts.push((*chapter, title.clone(), page_count(host)));
                placed_any = true;
            }
            pubgen_core::PublicationOp::InsertStory { source, autoflow } => {
                match fs::read(source) {
                    Ok(bytes) => {
                        let name = source.file_name().and_then(|n| n.to_str()).unwrap_or("story.rtf");
                        if let Err(err) = place_bytes(host, &bytes, name, *autoflow) {
                            outcome.diagnostics.push(DiagnosticItem {
                                severity: DiagnosticSeverity::Warning,
                                stage: "narrative".into(),
                                message: err,
                                code: "card.failed".into(),
                                card: None,
                            });
                        }
                    }
                    Err(err) => {
                        outcome.diagnostics.push(DiagnosticItem {
                            severity: DiagnosticSeverity::Error,
                            stage: "narrative".into(),
                            message: format!("cannot read {}: {err}", source.display()),
                            code: "input.missing".into(),
                            card: None,
                        });
                    }
                }
                placed_any = true;
            }
            pubgen_core::PublicationOp::InsertTable { source, .. } => {
                match fs::read(source) {
                    Ok(bytes) => match TableData::from_csv_bytes(&bytes) {
                        Ok(data) => {
                            let headers = data.stacked_leaf_headers_id();
                            let columns = headers.len().max(data.rows.iter().map(Vec::len).max().unwrap_or(0)).max(1);
                            let has_header = headers.iter().any(|h| !h.trim().is_empty());
                            let mut grid: Vec<Vec<String>> = Vec::new();
                            if has_header {
                                let mut row = headers;
                                row.resize(columns, String::new());
                                grid.push(row);
                            }
                            for row in &data.rows {
                                let mut row = row.clone();
                                row.resize(columns, String::new());
                                grid.push(row);
                            }
                            if grid.is_empty() {
                                grid.push(vec![String::new(); columns]);
                            }
                            let (spread, rect) = page_rect(host, true)?;
                            run(host, "frame.create", json!({"spread": {"kind": "doc", "index": spread}, "rect": rect, "content": "text", "caret": true}))?;
                            let created = run(host, "table.insert", json!({"rows": grid.len(), "cols": columns, "headerRows": usize::from(has_header)}))?;
                            if let Some(table_id) = created.get("table") {
                                for (r, row) in grid.iter().enumerate() {
                                    for (c, cell) in row.iter().enumerate() {
                                        if !cell.trim().is_empty() {
                                            run(host, "table.setCell", json!({"table": table_id, "row": r, "col": c, "text": cell}))?;
                                        }
                                    }
                                }
                            }
                            clear_selection(host)?;
                        }
                        Err(err) => {
                            outcome.diagnostics.push(DiagnosticItem {
                                severity: DiagnosticSeverity::Warning,
                                stage: "table".into(),
                                message: format!("{}: {err}", source.display()),
                                code: "card.failed".into(),
                                card: None,
                            });
                        }
                    },
                    Err(err) => {
                        outcome.diagnostics.push(DiagnosticItem {
                            severity: DiagnosticSeverity::Error,
                            stage: "table".into(),
                            message: format!("cannot read {}: {err}", source.display()),
                            code: "input.missing".into(),
                            card: None,
                        });
                    }
                }
                placed_any = true;
            }
            pubgen_core::PublicationOp::InsertChart { spec_json } => {
                match serde_json::from_str::<ChartData>(spec_json) {
                    Ok(data) => {
                        let (spread, rect) = page_rect(host, true)?;
                        let drawn = host
                            .session_mut()
                            .ok_or_else(|| "host keeps no engine session".to_string())
                            .and_then(|session| crate::chart::draw(session, spread, rect, &data, false, "Inter"));
                        if let Err(err) = drawn {
                            outcome.diagnostics.push(DiagnosticItem {
                                severity: DiagnosticSeverity::Warning,
                                stage: "charts".into(),
                                message: err,
                                code: "card.failed".into(),
                                card: None,
                            });
                        } else {
                            clear_selection(host)?;
                        }
                    }
                    Err(err) => {
                        outcome.diagnostics.push(DiagnosticItem {
                            severity: DiagnosticSeverity::Warning,
                            stage: "charts".into(),
                            message: format!("invalid chart spec JSON: {err}"),
                            code: "card.failed".into(),
                            card: None,
                        });
                    }
                }
                placed_any = true;
            }
            pubgen_core::PublicationOp::GenerateToc { title, .. } => {
                let page = page_count(host).max(1);
                let toc_title = if title.trim().is_empty() { "Daftar Isi" } else { title.trim() };
                run(host, "toc.generate", json!({"styles": ["Heading 1", "Heading 2"], "title": toc_title, "pageNumbers": true, "page": page}))?;
                clear_selection(host)?;
                placed_any = true;
            }
            pubgen_core::PublicationOp::ApplyHeaderFooter { header_text, footer_text } => {
                let mut params = json!({"sided": "double", "scope": "all"});
                if let Some(obj) = params.as_object_mut() {
                    if !header_text.trim().is_empty() {
                        obj.insert("header".into(), json!({"left": header_text}));
                    }
                    if !footer_text.trim().is_empty() {
                        obj.insert("footer".into(), json!({"left": footer_text}));
                    }
                }
                run(host, "layout.headerFooter.apply", params)?;
            }
            pubgen_core::PublicationOp::ExportPdf { destination } => {
                run(host, "file.exportPdf", json!({"path": destination.to_string_lossy()}))?;
            }
        }
    }

    let pages = page_count(host);
    for (index, (chapter, title, start)) in chapter_starts.iter().enumerate() {
        let end = chapter_starts.get(index + 1).map_or(pages + 1, |(_, _, next)| *next);
        outcome.chapters.push(ChapterReport { chapter: *chapter, title: title.clone(), pages: end.saturating_sub(*start).max(1) });
    }
    outcome.pages = pages;
    Ok(outcome)
}

/// Renders one card. An engine command that fails becomes a `Fault` the caller reports, so one
/// unrenderable card never ends the publication; only the whole-document commands above are fatal.
fn render_card(
    host: &mut dyn CompileHost,
    project: &OpenedProject,
    stage: &StagedProject,
    card: &PublicationCard,
    outcome: &mut ExecOutcome,
    chapter_starts: &mut Vec<(String, usize)>,
) -> Result<(), Fault> {
    match card.kind {
        CardKind::Cover => {
            crate::cover::draw_cover(host, &project.metadata, card, stage, outcome)?;
            let rich_profile = ProfileManager::get_profile(&project.metadata.profile_id);
            let is_multi_chapter = project.metadata.cards.iter().filter(|c| c.kind == CardKind::Divider).count() > 1;
            if rich_profile.structure.include_inside_cover && is_multi_chapter {
                crate::cover::draw_inside_cover(host, &project.metadata, Some(card), stage).map_err(Fault::from)?;
            }
            Ok(())
        }
        CardKind::Divider => {
            divider(host, &project.metadata, stage, card)?;
            chapter_starts.push((divider_marker(&project.metadata, card), page_count(host)));
            Ok(())
        }
        CardKind::Narrative => {
            let (mut bytes, name) = narrative_bytes(project, stage, card).map_err(Fault::input)?;
            bytes = substitute_cover_placeholders(&bytes, project);
            let bytes_placed = bytes.len();
            if project.metadata.language == Language::IdEn
                && let Some((mut en_bytes, en_name)) = narrative_en_bytes(project, stage, card)
            {
                en_bytes = substitute_cover_placeholders(&en_bytes, project);
                if chapter_starts.is_empty() {
                    place_bytes(host, &bytes, &name, true).map_err(|e| format!("{name} ({bytes_placed} bytes) could not be placed: {e}"))?;
                    if card.id.eq_ignore_ascii_case("B01") {
                        place_b01_media(host, stage).map_err(Fault::from)?;
                    }
                    run(host, "layout.pages.insert", json!({"count": 1})).map_err(Fault::from)?;
                    place_bytes(host, &en_bytes, &en_name, true).map_err(|e| format!("{en_name} could not be placed: {e}"))?;
                    if card.id.eq_ignore_ascii_case("B01") {
                        place_b01_media(host, stage).map_err(Fault::from)?;
                    }
                } else {
                    let (spread, mut rect) = page_rect(host, true).map_err(Fault::from)?;
                    if !card.title.trim().is_empty() {
                        let (first_word, ch_num, ch_title) = split_chapter_title(&card.title);
                        let mut hdr_lines = Vec::new();
                        if !first_word.is_empty() && !ch_num.is_empty() {
                            hdr_lines.push(format!("{} {ch_num}", first_word.to_ascii_uppercase()));
                        }
                        if !ch_title.is_empty() {
                            hdr_lines.push(ch_title);
                        }
                        let en_line = card
                            .settings
                            .get("title_en")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string);
                        if let Some(ref en) = en_line {
                            hdr_lines.push(en.clone());
                        }
                        if !hdr_lines.is_empty() {
                            let hdr_text = hdr_lines.join("\n");
                            let hdr_h = (hdr_lines.len() as f64 * 26.0 + 16.0).min(110.0);
                            if rect[3] - rect[1] > hdr_h + 120.0 {
                                let hres = run(
                                    host,
                                    "frame.create",
                                    json!({
                                        "spread": {"kind": "doc", "index": spread},
                                        "rect": [rect[0], rect[1], rect[2], rect[1] + hdr_h],
                                        "content": "text",
                                        "text": hdr_text,
                                        "caret": false,
                                    }),
                                )
                                .map_err(Fault::from)?;
                                if let Some(sid) = hres.get("story").and_then(Value::as_u64)
                                    && let Some(session) = host.session_mut()
                                {
                                    let has_en = en_line.is_some();
                                    session
                                        .edit(|doc, _| {
                                            if let Some(story) = doc.story_mut(designcraft_doc::StoryId(sid)) {
                                                let ranges = story.para_ranges();
                                                let total_paras = ranges.len();
                                                for (pi, r) in ranges.into_iter().enumerate() {
                                                    let is_en_para = has_en && pi + 1 == total_paras;
                                                    story.format_paras(r.clone(), |p| p.para.space_after = Some(4.0));
                                                    story.format_chars(r, |f| {
                                                        f.over.font_family = Some("Arial".into());
                                                        if pi == 0 && !first_word.is_empty() {
                                                            f.over.size = Some(22.0);
                                                        } else if is_en_para {
                                                            f.over.size = Some(13.0);
                                                            f.over.font_style = Some("Bold Italic".into());
                                                        } else {
                                                            f.over.size = Some(17.0);
                                                        }
                                                    });
                                                }
                                                story.rev += 1;
                                            }
                                            Ok(Value::Null)
                                        })
                                        .map_err(|e| Fault::from(format!("narrative.heading: {e}")))?;
                                }
                                rect[1] += hdr_h + 8.0;
                            }
                        }
                    }
                    let mid = (rect[0] + rect[2]) * 0.5;
                    let left_rect = [rect[0], rect[1], (mid - 6.0).max(rect[0] + 40.0), rect[3]];
                    let right_rect = [(mid + 6.0).min(rect[2] - 40.0), rect[1], rect[2], rect[3]];
                    place_bytes_in_rect(host, &bytes, &name, left_rect, false)
                        .map_err(|e| format!("{name} ({bytes_placed} bytes) could not be placed: {e}"))?;
                    place_bytes_in_rect(host, &en_bytes, &en_name, right_rect, true)
                        .map_err(|e| format!("{en_name} could not be placed: {e}"))?;
                }
            } else {
                place_bytes(host, &bytes, &name, true).map_err(|e| format!("{name} ({bytes_placed} bytes) could not be placed: {e}"))?;
                if card.id.eq_ignore_ascii_case("B01") {
                    place_b01_media(host, stage).map_err(Fault::from)?;
                }
            }
            Ok(())
        }
        CardKind::Image => {
            let (bytes, name) = asset_bytes(stage, card).map_err(Fault::input)?;
            let bytes_placed = bytes.len();
            place_bytes(host, &bytes, &name, false).map_err(|e| format!("{name} ({bytes_placed} bytes) could not be placed: {e}"))?;
            place_image_caption(host, project, card)?;
            Ok(())
        }
        CardKind::Table => table(host, project, stage, card),
        CardKind::Toc => Ok(()),
        CardKind::Chart | CardKind::MapChart => chart(host, project, stage, card),
    }
}

/// The container key a chart card's payload is stored under: the `EmbeddedChart` reference a
/// workbook-synced card carries, else the card id.
fn chart_key(card: &PublicationCard) -> String {
    match card.card_source.as_ref() {
        Some(CardSource::EmbeddedChart(name)) if !name.trim().is_empty() => name.trim().trim_end_matches(".json").to_string(),
        _ => card.id.clone(),
    }
}

fn is_schema_leak_chart(data: &ChartData) -> bool {
    if data.categories.is_empty() {
        return false;
    }
    const META_KEYS: &[&str] = &["title", "title_id", "title_en", "file", "data", "type", "map", "geojson", "image", "subtitle_id", "subtitle_en"];
    let all_meta = data.categories.iter().all(|c| META_KEYS.contains(&c.trim().to_ascii_lowercase().as_str()));
    let all_zero = data.series.iter().all(|s| s.values.iter().all(|v| v.abs() < 1e-9));
    all_meta && all_zero
}

/// Draws a chart card with the UI-free chart emitter.
///
/// The native `charts/<id>.json` payload comes first; a legacy card whose data lives only in a
/// `csv/` sheet is parsed the same way the GUI parses it. The emitter is not an engine command, so
/// it needs the host's session. A host that keeps none, a container holding neither payload nor
/// chart sheet, and data that cannot be laid out all stay diagnostics.
fn chart(host: &mut dyn CompileHost, project: &OpenedProject, stage: &StagedProject, card: &PublicationCard) -> Result<(), Fault> {
    let key = chart_key(card);
    let data: Option<ChartData> = project.content.get_chart(&key).map_err(|e| Fault::input(format!("charts/{key}.json cannot be read: {e}")))?;
    // A project-carried map: the payload names the geojson, the emitter needs its staged path.
    let mut data = data.map(|mut data| {
        stage_geojson(&mut data, stage);
        data
    });
    let mut sheet = None;
    if let Some(ref d) = data
        && is_schema_leak_chart(d)
        && let Ok(fallback_sheet) = chart_sheet(stage, card, &key)
    {
        data = None;
        sheet = Some(fallback_sheet);
    }
    if sheet.is_none() && data.is_none() && card.kind == CardKind::Chart {
        sheet = Some(chart_sheet(stage, card, &key)?);
    }
    let (spread, rect) = page_rect(host, true).map_err(Fault::from)?;
    let bilingual = project.metadata.language == Language::IdEn;
    let font = ProfileManager::get_profile(&project.metadata.profile_id).typography.body_font;
    if data.is_none() && sheet.is_none() {
        return Err(Fault::engine(format!("the container holds no chart payload (charts/{key}.json) and the card names no csv sheet")));
    }
    let chart_rect = reserve_chart_title_rect(rect, card, bilingual);
    let frames = {
        let session = host.session_mut().ok_or_else(|| Fault::from("this host keeps no engine session, so the chart cannot be drawn".to_string()))?;
        match (&data, &sheet) {
            (Some(data), _) => crate::chart::draw(session, spread, chart_rect, data, bilingual, &font)?,
            (None, Some(sheet)) => match crate::chart::draw_sheet_for_card(session, spread, chart_rect, sheet, Some(card), bilingual, &font) {
                Ok(frames) => frames,
                Err(crate::chart::SheetError::NoDefinition) => {
                    return Err(Fault::engine(format!("the csv sheet of card {} carries no chart definition", card.id)));
                }
                Err(crate::chart::SheetError::Failed(reason)) => return Err(Fault::from(reason)),
            },
            (None, None) => {
                return Err(Fault::engine(format!("the container holds no chart payload (charts/{key}.json) and the card names no csv sheet")));
            }
        }
    };
    if frames == 0 {
        return Err(Fault::from("the chart payload produced no frames".to_string()));
    }
    place_chart_title(host, spread, rect, card, bilingual)?;
    clear_selection(host)?;
    Ok(())
}

/// Points a map payload's `map_geojson_id` at the staged copy of the map the project carries.
///
/// No GeoJSON map ships in this repository (`assets/pubgen/maps` is gitignored), so a map card
/// draws only from a file the container holds; the emitter resolves a raw path or one of its own
/// stock-map ids, so an asset name has to become the staged path or the map cannot load at all.
fn stage_geojson(data: &mut ChartData, stage: &StagedProject) {
    let Some(id) = data.map_geojson_id.as_deref().map(str::trim).filter(|id| !id.is_empty()) else { return };
    for candidate in [id.to_string(), format!("assets/{id}")] {
        let path = stage.path(&candidate);
        if path.is_file() {
            data.map_geojson_id = Some(path.to_string_lossy().into_owned());
            return;
        }
    }
}

/// The `csv/` sheet a chart card draws from, as the parser wants it.
///
/// The staged file is the card's own `source`, so a card naming no sheet, an unreadable one, and
/// one that is not UTF-8 text each get their own reason.
fn chart_sheet(stage: &StagedProject, card: &PublicationCard, key: &str) -> Result<ExcelSheetData, Fault> {
    let text = if let Some(CardSource::EmbeddedCsv(csv_text)) = card.card_source.as_ref()
        && !csv_text.trim().is_empty()
    {
        csv_text.clone()
    } else if let Some(raw_csv) = card.settings.get("chart_raw_data").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
        raw_csv.to_string()
    } else {
        let source = card.source.as_deref().filter(|s| !s.trim().is_empty());
        let Some(source) = source else {
            return Err(Fault::engine(format!("the container holds no chart payload (charts/{key}.json) and card {} names no csv sheet", card.id)));
        };
        let bytes = fs::read(stage.path(source)).map_err(|e| Fault::input(format!("card {}: cannot read {source}: {e}", card.id)))?;
        String::from_utf8(bytes).map_err(|e| Fault::input(format!("card {}: {source} is not UTF-8 text: {e}", card.id)))?
    };
    let grid = parse_csv_content_with_delim(&text, detect_delimiter(&text));
    if grid.iter().all(|row| row.iter().all(|cell| cell.trim().is_empty())) {
        return Err(Fault::input(format!("card {}: chart sheet is empty", card.id)));
    }
    Ok(ExcelSheetData { name: card.id.clone(), grid, merges: Vec::new() })
}

fn run(host: &mut dyn CompileHost, id: &str, params: Value) -> Result<Value, String> {
    host.run(id, params).map_err(|e| format!("{id}: {e}"))
}

fn page_count(host: &dyn CompileHost) -> usize {
    host.doc().map(|d| d.doc.page_count()).unwrap_or(0)
}

pub(crate) fn page_rect_pub(host: &dyn CompileHost, last: bool) -> Result<(usize, [f64; 4]), String> {
    page_rect(host, last)
}

pub(crate) fn clear_selection_pub(host: &mut dyn CompileHost) -> Result<(), String> {
    clear_selection(host)
}

/// The live area of the first or last page, with the spread index it sits on.
fn page_rect(host: &dyn CompileHost, last: bool) -> Result<(usize, [f64; 4]), String> {
    let state = host.doc().ok_or_else(|| "no document is open".to_string())?;
    let found = if last { state.doc.pages().last() } else { state.doc.pages().next() };
    let (_, spread, page) = found.ok_or_else(|| "the document has no pages".to_string())?;
    let rect = page.margin_rect();
    Ok((spread, [rect.x0, rect.y0, rect.x1, rect.y1]))
}

fn clear_selection(host: &mut dyn CompileHost) -> Result<(), String> {
    run(host, "selection.set", json!({"ids": []}))?;
    Ok(())
}

fn resolve_divider_template(metadata: &PublicationMetadata, card: &PublicationCard) -> Option<PathBuf> {
    let raw = card.settings.get("template").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let rel = match raw {
        Some(r) => {
            let lower = r.to_ascii_lowercase();
            if lower.contains("batik") || lower.contains("002") {
                "assets/templates/dividers/002_batik_infographic.designcraft"
            } else if lower.contains("simple") || lower.contains("001") {
                "assets/templates/dividers/001_simple_chapter.designcraft"
            } else if lower.ends_with(".designcraft") {
                r
            } else {
                "assets/templates/dividers/001_simple_chapter.designcraft"
            }
        }
        None if metadata.profile_id == "bps_dda" => "assets/templates/dividers/001_simple_chapter.designcraft",
        None => return None,
    };
    crate::cover::resolve_template_path(rel)
}

fn divider_marker(metadata: &PublicationMetadata, card: &PublicationCard) -> String {
    if metadata.language == Language::IdEn
        && let Some(en) = card.settings.get("title_en").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
    {
        format!("{} / {en}", card.title.trim())
    } else {
        card.title.trim().to_string()
    }
}

fn resolve_dda_footer_text(metadata: &PublicationMetadata) -> String {
    let cover = metadata.cards.iter().find(|c| c.kind == CardKind::Cover);
    let cover_str = |key: &str| {
        cover
            .and_then(|c| c.settings.get(key))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    };
    let line1 = cover_str("title").unwrap_or_else(|| metadata.title.trim());
    let en = cover_str("title_en")
        .or_else(|| metadata.title_en.as_deref().map(str::trim).filter(|s| !s.is_empty()));
    let year = cover_str("year").unwrap_or("");
    if metadata.language == Language::IdEn
        && let Some(en_text) = en
        && !en_text.eq_ignore_ascii_case(line1)
    {
        if year.is_empty() {
            format!("{line1}\n{en_text}")
        } else {
            format!("{line1}\n{en_text}\u{e006}{year}")
        }
    } else if year.is_empty() {
        line1.to_string()
    } else {
        format!("{line1}\u{e006}{year}")
    }
}

fn split_chapter_title(title: &str) -> (String, String, String) {
    let parts: Vec<&str> = title.split_whitespace().collect();
    if parts.len() >= 3 && parts[1].chars().all(|c| c.is_ascii_digit() || c == '.') {
        return (parts[0].to_string(), parts[1].to_string(), parts[2..].join(" "));
    }
    if parts.len() >= 2 && parts[0].chars().all(|c| c.is_ascii_digit() || c == '.') {
        return ("Bab".to_string(), parts[0].to_string(), parts[1..].join(" "));
    }
    (String::new(), String::new(), title.trim().to_string())
}

fn divider(host: &mut dyn CompileHost, metadata: &PublicationMetadata, stage: &StagedProject, card: &PublicationCard) -> Result<(), String> {
    ensure_style(host, "Heading 1", 24.0)?;
    let (spread, rect) = page_rect(host, true)?;
    if let Some(tpl_path) = resolve_divider_template(metadata, card) {
        let (first_word, chapter_num, chapter_title) = split_chapter_title(&card.title);
        let mut text_slots = serde_json::Map::new();
        if !first_word.is_empty() {
            text_slots.insert("first_word".into(), json!(first_word));
        }
        if !chapter_num.is_empty() {
            text_slots.insert("chapter_num".into(), json!(chapter_num));
        }
        text_slots.insert("chapter_title".into(), json!(chapter_title));
        if metadata.language == Language::IdEn
            && let Some(title_en) = card.settings.get("title_en").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
        {
            text_slots.insert("title_en".into(), json!(title_en));
        }
        let mut image_slots = serde_json::Map::new();
        if let Some(img_rel) = card
            .settings
            .get("image")
            .and_then(Value::as_str)
            .or(card.source.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            for cand in [img_rel.to_string(), format!("assets/{img_rel}")] {
                let p = stage.path(&cand);
                if p.is_file() {
                    image_slots.insert("image".into(), json!(p.to_string_lossy()));
                    break;
                }
            }
        }
        let after_idx = page_count(host).saturating_sub(1);
        let mut apply_params = json!({
            "path": tpl_path.to_string_lossy(),
            "after": after_idx,
            "image_fitting": "fitProportionally",
            "slots": {
                "text": text_slots,
                "image": image_slots,
            },
        });
        if metadata.language == Language::IdEn {
            apply_params["lang"] = json!("bilingual");
        }
        run(host, "template.page.apply", apply_params)?;
        let (div_spread, div_rect) = page_rect(host, true)?;
        let anchor_title = if metadata.language == Language::IdEn
            && let Some(en) = card.settings.get("title_en").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
        {
            format!("{} / {en}", card.title.trim())
        } else {
            card.title.clone()
        };
        // Place an invisible Heading 1 anchor wide enough not to overset so `toc.generate` indexes this chapter page.
        let anchor_res = run(
            host,
            "frame.create",
            json!({
                "spread": {"kind": "doc", "index": div_spread},
                "rect": [div_rect[0], div_rect[1], div_rect[2], div_rect[1] + 48.0],
                "content": "text",
                "text": anchor_title,
                "caret": false,
            }),
        )?;
        run(host, "style.paragraph.apply", json!({"name": "Heading 1"}))?;
        if let (Some(fid_u64), Some(sid_u64)) = (anchor_res.get("id").and_then(Value::as_u64), anchor_res.get("story").and_then(Value::as_u64))
            && let Some(session) = host.session_mut()
        {
            session
                .edit(|doc, _| {
                    if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid_u64)) {
                        it.opacity = 0.0;
                    }
                    if let Some(story) = doc.story_mut(designcraft_doc::StoryId(sid_u64)) {
                        let len = story.text.len();
                        story.format_chars(0..len, |f| f.over.fill = Some("[None]".to_string()));
                        story.rev += 1;
                    }
                    Ok(Value::Null)
                })
                .map_err(|e| format!("divider.anchor: {e}"))?;
        }
        return clear_selection(host);
    }

    run(host, "frame.create", json!({"spread": {"kind": "doc", "index": spread}, "rect": rect, "content": "text", "text": card.title}))?;
    run(host, "style.paragraph.apply", json!({"name": "Heading 1"}))?;
    clear_selection(host)
}

fn ensure_style(host: &mut dyn CompileHost, name: &str, size: f64) -> Result<(), String> {
    let exists = host.doc().is_some_and(|d| d.doc.styles.paragraph.iter().any(|s| s.name == name));
    if exists {
        return Ok(());
    }
    run(host, "style.paragraph.create", json!({"name": name, "chars": {"size": size}}))?;
    Ok(())
}

fn wrap_toc_entry(text: &str, max_chars: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for w in words {
        if !cur.is_empty() && cur.chars().count() + 1 + w.chars().count() > max_chars {
            lines.push(cur);
            cur = w.to_string();
        } else {
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(w);
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines.join("\u{2028}")
}

fn split_toc_prefix(title: &str) -> Option<(&str, &str)> {
    let trimmed = title.trim();
    for kw in ["Tabel ", "Table ", "Grafik ", "Graph ", "Chart ", "Gambar ", "Figure "] {
        if let Some(rest) = trimmed.strip_prefix(kw) {
            let rest = rest.trim_start();
            if let Some(sp) = rest.find(char::is_whitespace) {
                let num = rest[..sp].trim();
                let body = rest[sp..].trim_start();
                if num.chars().any(|c| c.is_ascii_digit()) && !body.is_empty() {
                    return Some((num, body));
                }
            }
        }
    }
    None
}

fn toc(host: &mut dyn CompileHost, project: &OpenedProject, card: &PublicationCard, page: usize, add_cont_headers: bool) -> Result<usize, String> {
    let toc_style = card.settings.get("toc_style").and_then(Value::as_str).unwrap_or("");
    let title_lower = card.title.to_ascii_lowercase();
    let is_table_toc = card.id.eq_ignore_ascii_case("TCT")
        || toc_style.eq_ignore_ascii_case("TOC Table")
        || title_lower.contains("daftar tabel")
        || title_lower.contains("list of table");
    let is_chart_toc = card.id.eq_ignore_ascii_case("TCF")
        || toc_style.eq_ignore_ascii_case("TOC Chart")
        || title_lower.contains("daftar gambar")
        || title_lower.contains("daftar grafik")
        || title_lower.contains("list of figure")
        || title_lower.contains("list of chart");
    let styles: Vec<String> = if is_table_toc {
        vec!["Table Title".to_string()]
    } else if is_chart_toc {
        vec!["Figure Title".to_string()]
    } else {
        vec!["Heading 1".to_string(), "Heading 2".to_string()]
    };
    let title = if card.title.trim().is_empty() { "Daftar Isi".to_string() } else { card.title.clone() };
    let bilingual = project.metadata.language == Language::IdEn;
    let pages_before = page_count(host);
    let res = run(host, "toc.generate", json!({"styles": styles, "title": title, "pageNumbers": true, "page": page}))?;
    let mut pages_added = res.get("pagesAdded").and_then(Value::as_u64).unwrap_or(0) as usize;
    if let Some(sid) = res.get("story").and_then(Value::as_u64) {
        let width = host
            .doc()
            .and_then(|d| d.doc.page_loc(page.saturating_sub(1)).map(|(si, pi)| d.doc.spreads[si].pages[pi].margin_rect().width()))
            .unwrap_or(498.0);
        // Build lookup map of Indonesian card title -> English title_en, plus chapter_num -> "ID/EN" for Daftar Gambar.
        let mut en_by_title: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        let mut table_meta_by_title: std::collections::HashMap<String, (Option<String>, String, Option<String>)> = std::collections::HashMap::new();
        let mut chap_by_num: std::collections::HashMap<u32, (String, Option<String>)> = std::collections::HashMap::new();
        if is_table_toc || is_chart_toc {
            for c in &project.metadata.cards {
                if c.kind == CardKind::Divider {
                    let (_, ch_num_str, ch_title) = split_chapter_title(&c.title);
                    if let Ok(n) = ch_num_str.trim_end_matches('.').parse::<u32>() {
                        let ch_en = c.settings.get("title_en").and_then(Value::as_str).map(|s| {
                            let (_, _, en_t) = split_chapter_title(s);
                            if en_t.is_empty() { s.trim().to_string() } else { en_t }
                        });
                        chap_by_num.insert(n, (ch_title, ch_en));
                    }
                }
                let tid = c.title.trim();
                let en_opt = if bilingual {
                    c.settings
                        .get("title_en")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|ten| split_toc_prefix(ten).map(|(_, b)| b.to_string()).unwrap_or_else(|| crate::table::strip_table_title_prefix(ten).to_string()))
                } else {
                    None
                };
                if let Some(ref clean_en) = en_opt
                    && !tid.is_empty()
                {
                    en_by_title.insert(tid.to_string(), clean_en.clone());
                }
                if is_table_toc && c.kind == CardKind::Table && !tid.is_empty() {
                    let (num_opt, id_body) = match split_toc_prefix(tid) {
                        Some((num, body)) => (Some(num.to_string()), body.to_string()),
                        None => (None, crate::table::strip_table_title_prefix(tid).to_string()),
                    };
                    table_meta_by_title.insert(tid.to_string(), (num_opt.clone(), id_body.clone(), en_opt.clone()));
                    table_meta_by_title.insert(id_body.clone(), (num_opt, id_body, en_opt));
                }
            }
        }
        if let Some(session) = host.session_mut() {
            session
                .edit(|doc, _| {
                    if let Some(story) = doc.story_mut(designcraft_doc::StoryId(sid)) {
                        if is_table_toc || is_chart_toc {
                            let old_ranges = story.para_ranges();
                            if let Some(first_r) = old_ranges.first() {
                                let title_line = story.text[first_r.clone()].trim().to_string();
                                let mut new_text = format!("{title_line}\n");
                                let mut meta: Vec<(bool, Option<usize>, Option<usize>)> = Vec::new();
                                meta.push((true, None, None));
                                let (col_id, col_en) = if is_table_toc { ("Tabel", "Table") } else { ("Grafik", "Chart") };
                                if bilingual {
                                    new_text.push_str(&format!("{col_id}\tHalaman\n{col_en}\tPage\n"));
                                    meta.push((false, None, Some(0)));
                                    meta.push((false, None, Some(1)));
                                } else {
                                    new_text.push_str(&format!("{col_id}\tHalaman\n"));
                                    meta.push((false, None, Some(0)));
                                }
                                let mut last_chap: Option<u32> = None;
                                for r in old_ranges.into_iter().skip(1) {
                                    let line = story.text[r].trim().to_string();
                                    if line.is_empty() {
                                        continue;
                                    }
                                    let (raw_left, raw_page) = line.rsplit_once('\t').unwrap_or((&line, ""));
                                    let raw_left = raw_left.trim();
                                    let raw_page = raw_page.trim();
                                    let (num_col_owned, id_body_owned, en_part) = if let Some((n, b, e)) = table_meta_by_title.get(raw_left) {
                                        (n.clone(), b.clone(), e.clone())
                                    } else {
                                        let en = en_by_title.get(raw_left).cloned();
                                        let (n, b) = if let Some((num, body)) = split_toc_prefix(raw_left) {
                                            (Some(num.to_string()), body.to_string())
                                        } else {
                                            (None, raw_left.to_string())
                                        };
                                        (n, b, en)
                                    };
                                    let num_col = num_col_owned.as_deref();
                                    let id_body = id_body_owned.as_str();
                                    if is_chart_toc
                                        && let Some(num) = num_col
                                        && let Some(ch_num) = num.split(['.', ',']).next().and_then(|s| s.parse::<u32>().ok())
                                        && last_chap != Some(ch_num)
                                    {
                                        last_chap = Some(ch_num);
                                        if let Some((ch_id, ch_en)) = chap_by_num.get(&ch_num) {
                                            let hdr_line_start = new_text.len();
                                            new_text.push_str(&format!("{ch_num}\t{}", ch_id.to_ascii_uppercase()));
                                            let en_s = if bilingual && let Some(en) = ch_en {
                                                new_text.push('/');
                                                let s = new_text.len() - hdr_line_start;
                                                new_text.push_str(&en.to_ascii_uppercase());
                                                Some((s, new_text.len() - hdr_line_start))
                                            } else {
                                                None
                                            };
                                            new_text.push('\n');
                                            meta.push((false, en_s.map(|x| x.0), en_s.map(|x| x.1)));
                                        }
                                    }
                                    let line_start = new_text.len();
                                    let wrapped_id = wrap_toc_entry(id_body, 72);
                                    let (wrapped, en_span_start) = if let Some(ref en) = en_part {
                                        let wrapped_en = wrap_toc_entry(en, 72);
                                        if is_chart_toc {
                                            let w = format!("{wrapped_id}\u{2028}{wrapped_en}");
                                            let s = wrapped_id.len() + "\u{2028}".len();
                                            (w, Some(s))
                                        } else {
                                            let combined = format!("{id_body} {en}");
                                            let w = wrap_toc_entry(&combined, 72);
                                            let id_chars = id_body.split_whitespace().count();
                                            let mut ws_seen = 0usize;
                                            let mut found_idx = None;
                                            for (bi, ch) in w.char_indices() {
                                                if ch == ' ' || ch == '\u{2028}' {
                                                    ws_seen += 1;
                                                    if ws_seen == id_chars {
                                                        found_idx = Some(bi + ch.len_utf8());
                                                        break;
                                                    }
                                                }
                                            }
                                            (w, found_idx)
                                        }
                                    } else {
                                        (wrapped_id, None)
                                    };
                                    if let Some(num) = num_col {
                                        new_text.push_str(num);
                                        new_text.push('\t');
                                    }
                                    let body_offset = new_text.len() - line_start;
                                    new_text.push_str(&wrapped);
                                    let en_span_start = en_span_start.map(|s| body_offset + s);
                                    let en_span_end = en_span_start.map(|_| new_text.len() - line_start);
                                    if !raw_page.is_empty() {
                                        new_text.push_str(" \t");
                                        new_text.push_str(raw_page);
                                    }
                                    new_text.push('\n');
                                    meta.push((false, en_span_start, en_span_end));
                                }
                                if new_text.ends_with('\n') {
                                    new_text.pop();
                                }
                                let old_len = story.text.len();
                                story.replace(0..old_len, &new_text);
                                let new_ranges = story.para_ranges();
                                for (pi, r) in new_ranges.into_iter().enumerate() {
                                    let (is_title, en_s, en_e) = meta.get(pi).copied().unwrap_or((false, None, None));
                                    if is_title {
                                        story.format_paras(r.clone(), |p| {
                                            p.para.align = Some(designcraft_doc::Align::Center);
                                            p.para.space_after = Some(8.0);
                                        });
                                        story.format_chars(r, |f| {
                                            f.over.size = Some(14.0);
                                            f.over.font_style = Some("Bold".into());
                                        });
                                    } else if en_s.is_none() && en_e.is_some() {
                                        // Column header ("Tabel\tHalaman" or italic "Table\tPage")
                                        let is_en_hdr = en_e == Some(1);
                                        story.format_chars(r.clone(), |f| {
                                            f.over.size = Some(9.0);
                                            if is_en_hdr {
                                                f.over.font_style = Some("Italic".into());
                                            }
                                        });
                                        story.format_paras(r, |p| {
                                            p.para.space_after = Some(if is_en_hdr { 6.0 } else { 1.0 });
                                            p.para.tabs = Some(vec![designcraft_doc::TabStop {
                                                position: (width - 2.0).max(100.0),
                                                align: designcraft_doc::TabAlign::Right,
                                                leader: String::new(),
                                                align_on: String::new(),
                                            }]);
                                        });
                                    } else {
                                        let is_chap_hdr = is_chart_toc && story.text[r.clone()].split('\t').count() == 2;
                                        story.format_chars(r.clone(), |f| {
                                            f.over.size = Some(if is_chap_hdr { 9.0 } else { 9.5 });
                                            if is_chap_hdr {
                                                f.over.font_style = Some("Bold".into());
                                            }
                                        });
                                        if let (Some(s), Some(e)) = (en_s, en_e)
                                            && r.start + e <= r.end
                                        {
                                            story.format_chars(r.start + s..r.start + e, |f| {
                                                f.over.font_style = Some(if is_chap_hdr { "Bold Italic".into() } else { "Italic".into() });
                                            });
                                        }
                                        story.format_paras(r, |p| {
                                            p.para.left_indent = Some(52.0);
                                            p.para.first_line_indent = Some(-52.0);
                                            p.para.space_after = Some(4.0);
                                            p.para.tabs = Some(vec![
                                                designcraft_doc::TabStop {
                                                    position: 52.0,
                                                    align: designcraft_doc::TabAlign::Left,
                                                    leader: String::new(),
                                                    align_on: String::new(),
                                                },
                                                designcraft_doc::TabStop {
                                                    position: (width - 2.0).max(100.0),
                                                    align: designcraft_doc::TabAlign::Right,
                                                    leader: ".".to_string(),
                                                    align_on: String::new(),
                                                },
                                            ]);
                                        });
                                    }
                                }
                            }
                        } else {
                            let ranges = story.para_ranges();
                            for (pi, r) in ranges.into_iter().enumerate() {
                                if pi == 0 {
                                    story.format_paras(r.clone(), |p| {
                                        p.para.align = Some(designcraft_doc::Align::Center);
                                        p.para.space_after = Some(8.0);
                                    });
                                    story.format_chars(r, |f| {
                                        f.over.size = Some(14.0);
                                        f.over.font_style = Some("Bold".into());
                                    });
                                } else {
                                    story.format_chars(r.clone(), |f| f.over.size = Some(10.0));
                                    story.format_paras(r, |p| {
                                        p.para.space_after = Some(3.0);
                                        p.para.tabs = Some(vec![designcraft_doc::TabStop {
                                            position: (width - 2.0).max(100.0),
                                            align: designcraft_doc::TabAlign::Right,
                                            leader: ".".to_string(),
                                            align_on: String::new(),
                                        }]);
                                    });
                                }
                            }
                        }
                        story.rev += 1;
                    }
                    Ok(Value::Null)
                })
                .map_err(|e| format!("toc.style: {e}"))?;
        }
        run(host, "text.autoflow", json!({"story": sid, "insert": true}))?;
    }
    // Add repeating column headers ("Tabel\tHalaman / Table\tPage") on continuation pages of Daftar Tabel/Gambar.
    if add_cont_headers
        && (is_table_toc || is_chart_toc)
        && let Some(sid) = res.get("story").and_then(Value::as_u64)
    {
        let (col_id, col_en) = if is_table_toc { ("Tabel", "Table") } else { ("Gambar", "Figure") };
        let hdr_text = if bilingual {
            format!("{col_id}\tHalaman\n{col_en}\tPage")
        } else {
            format!("{col_id}\tHalaman")
        };
        let hdr_h = if bilingual { 28.0 } else { 16.0 };
        let mut handled: std::collections::HashSet<designcraft_doc::ItemId> = std::collections::HashSet::new();
        for _pass in 0..5 {
            let Some(cont_frames) = host.doc().and_then(|d| {
                d.doc.story(designcraft_doc::StoryId(sid)).map(|s| {
                    s.frames
                        .iter()
                        .skip(1)
                        .filter(|fid| !handled.contains(fid))
                        .filter_map(|&fid| {
                            let loc = d.doc.find(fid)?;
                            let designcraft_doc::SpreadRef::Doc(si) = loc.spread else { return None };
                            let b = d.doc.item(fid)?.bounds();
                            Some((si, [b.x0, b.y0, b.x1, b.y1], fid))
                        })
                        .collect::<Vec<_>>()
                })
            }) else {
                break;
            };
            if cont_frames.is_empty() {
                break;
            }
            for (si, b, fid) in cont_frames {
                handled.insert(fid);
                if b[3] - b[1] <= hdr_h + 40.0 {
                    continue;
                }
                if let Some(session) = host.session_mut() {
                    session
                        .edit(|doc, _| {
                            if let Some(it) = doc.item_mut(fid) {
                                it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(b[0], b[1] + hdr_h, b[2], b[3]));
                            }
                            Ok(Value::Null)
                        })
                        .map_err(|e| format!("toc.cont_header: {e}"))?;
                }
                if let Ok(hres) = run(
                    host,
                    "frame.create",
                    json!({"spread": {"kind": "doc", "index": si}, "rect": [b[0], b[1], b[2], b[1] + hdr_h - 2.0], "content": "text", "text": hdr_text, "caret": false}),
                ) && let Some(hsid) = hres.get("story").and_then(Value::as_u64)
                    && let Some(session) = host.session_mut()
                {
                    session
                        .edit(|doc, _| {
                            if let Some(story) = doc.story_mut(designcraft_doc::StoryId(hsid)) {
                                let ranges = story.para_ranges();
                                for (pi, r) in ranges.into_iter().enumerate() {
                                    story.format_chars(r.clone(), |f| {
                                        f.over.size = Some(9.0);
                                        if pi == 1 {
                                            f.over.font_style = Some("Italic".into());
                                        }
                                    });
                                    story.format_paras(r, |p| {
                                        p.para.tabs = Some(vec![designcraft_doc::TabStop {
                                            position: (b[2] - b[0] - 2.0).max(100.0),
                                            align: designcraft_doc::TabAlign::Right,
                                            leader: String::new(),
                                            align_on: String::new(),
                                        }]);
                                    });
                                }
                                story.rev += 1;
                            }
                            Ok(Value::Null)
                        })
                        .map_err(|e| format!("toc.cont_header_style: {e}"))?;
                }
            }
            run(host, "text.autoflow", json!({"story": sid, "insert": true}))?;
        }
    }
    let pages_after = page_count(host);
    if pages_after > pages_before {
        pages_added = pages_after - pages_before;
    }
    clear_selection(host)?;
    Ok(pages_added)
}

fn narrative_bytes(project: &OpenedProject, stage: &StagedProject, card: &PublicationCard) -> Result<(Vec<u8>, String), String> {
    if let Some(source) = card.source.as_deref().filter(|s| !s.trim().is_empty()) {
        let bytes = fs::read(stage.path(source)).map_err(|e| format!("card {}: cannot read {}: {e}", card.id, source))?;
        return Ok((bytes, file_name(source)));
    }
    match card.card_source.as_ref() {
        Some(CardSource::ExternalPath(path)) if !path.trim().is_empty() => {
            let bytes = fs::read(path).map_err(|e| format!("card {}: cannot read {path}: {e}", card.id))?;
            Ok((bytes, file_name(path)))
        }
        Some(CardSource::EmbeddedText(text)) => Ok((text.clone().into_bytes(), format!("{}.rtf", card.id))),
        Some(CardSource::EmbeddedNarrative(_)) => {
            let narrative = project.content.get_narrative(&card.id).map_err(|e| format!("card {}: {e}", card.id))?;
            let narrative = narrative.ok_or_else(|| format!("card {}: no narrative payload in the container", card.id))?;
            let use_en = project.metadata.language == Language::En;
            Ok((pubgen_core::narrative_to_rtf(&narrative, use_en), format!("{}.rtf", card.id)))
        }
        Some(CardSource::EmbeddedFragment(_)) => {
            let fragment = project.content.get_fragment(&card.id).map_err(|e| format!("card {}: {e}", card.id))?;
            let fragment = fragment.ok_or_else(|| format!("card {}: no fragment payload in the container", card.id))?;
            Ok((pubgen_core::fragment_to_rtf(&fragment), format!("{}.rtf", card.id)))
        }
        _ => Err(format!("card {} is a narrative with no source", card.id)),
    }
}

fn narrative_en_bytes(project: &OpenedProject, stage: &StagedProject, card: &PublicationCard) -> Option<(Vec<u8>, String)> {
    if let Some(source) = card.source.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(source);
        let stem = p.file_stem()?.to_str()?;
        if !stem.ends_with("_en") {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("rtf");
            let en_file = format!("{stem}_en.{ext}");
            let mut candidates = Vec::new();
            if let Some(parent) = p.parent().filter(|par| !par.as_os_str().is_empty()) {
                candidates.push(parent.join(&en_file).to_string_lossy().into_owned());
            }
            candidates.push(format!("rtf/{en_file}"));
            candidates.push(format!("text/{en_file}"));
            candidates.push(format!("text/rtf/{en_file}"));
            candidates.push(en_file.clone());
            for cand in candidates {
                let staged = stage.path(&cand);
                if staged.is_file()
                    && let Ok(bytes) = fs::read(&staged)
                {
                    return Some((bytes, en_file));
                }
            }
        }
    }
    if let Some(CardSource::EmbeddedNarrative(_)) = card.card_source.as_ref()
        && let Ok(Some(narrative)) = project.content.get_narrative(&card.id)
    {
        return Some((pubgen_core::narrative_to_rtf(&narrative, true), format!("{}_en.rtf", card.id)));
    }
    None
}

fn asset_bytes(stage: &StagedProject, card: &PublicationCard) -> Result<(Vec<u8>, String), String> {
    if let Some(source) = card.source.as_deref().filter(|s| !s.trim().is_empty()) {
        for candidate in [source.to_string(), format!("assets/{source}")] {
            if let Ok(bytes) = fs::read(stage.path(&candidate)) {
                return Ok((bytes, file_name(&candidate)));
            }
        }
        let err = fs::read(stage.path(source)).err().map(|e| e.to_string()).unwrap_or_else(|| "not found".into());
        return Err(format!("card {}: cannot read {}: {err}", card.id, source));
    }
    if let Some(CardSource::ExternalPath(path)) =
        card.card_source.as_ref().filter(|s| !matches!(s, CardSource::ExternalPath(p) if p.trim().is_empty()))
    {
        let bytes = fs::read(path).map_err(|e| format!("card {}: cannot read {path}: {e}", card.id))?;
        return Ok((bytes, file_name(path)));
    }
    // A card may carry its asset in settings (keys such as "image", "image_1", "template")
    // instead of in source, so try every string setting that names a file we staged.
    for value in card.settings.values() {
        let Some(rel) = value.as_str().map(str::trim).filter(|rel| !rel.is_empty()) else { continue };
        for candidate in [rel.to_string(), format!("assets/{rel}")] {
            if let Ok(bytes) = fs::read(stage.path(&candidate)) {
                return Ok((bytes, file_name(&candidate)));
            }
        }
    }
    Err(format!("card {} is an image with no source", card.id))
}

/// The report stage name of a card kind.
fn stage_of(kind: &CardKind) -> &'static str {
    match kind {
        CardKind::Cover => "cover",
        CardKind::Divider => "divider",
        CardKind::Narrative => "narrative",
        CardKind::Table => "table",
        CardKind::Image => "image",
        CardKind::Toc => "toc",
        CardKind::Chart | CardKind::MapChart => "charts",
    }
}

fn file_name(rel: &str) -> String {
    PathBuf::from(rel).file_name().and_then(|n| n.to_str()).unwrap_or("content").to_string()
}

pub(crate) fn estimate_wrapped_lines(text: &str, width_pt: f64, font_size_pt: f64) -> usize {
    let chars_per_line = (width_pt / (font_size_pt * 0.52)).floor().max(16.0) as usize;
    text.lines()
        .map(|line| {
            let len = line.chars().count().max(1);
            len.div_ceil(chars_per_line)
        })
        .sum::<usize>()
        .max(1)
}

fn chart_title_parts(card: &PublicationCard, bilingual: bool, width_pt: f64) -> (String, String, f64) {
    let title_id = card.title.trim().to_string();
    let title_en = if bilingual {
        card.settings
            .get("title_en")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case(&title_id))
            .unwrap_or("")
            .to_string()
    } else {
        String::new()
    };
    let mut lines = 0usize;
    if !title_id.is_empty() {
        lines += estimate_wrapped_lines(&title_id, width_pt, 10.0);
    }
    if !title_en.is_empty() {
        lines += estimate_wrapped_lines(&title_en, width_pt, 9.5);
    }
    let header_h = if lines == 0 { 0.0 } else { (lines as f64 * 14.0 + 10.0).max(24.0) };
    (title_id, title_en, header_h)
}

fn reserve_chart_title_rect(mut rect: [f64; 4], card: &PublicationCard, bilingual: bool) -> [f64; 4] {
    let (title_id, title_en, header_h) = chart_title_parts(card, bilingual, rect[2] - rect[0]);
    if (!title_id.is_empty() || !title_en.is_empty()) && rect[3] - rect[1] > header_h + 40.0 {
        rect[1] += header_h + 4.0;
    }
    rect
}

fn place_chart_title(
    host: &mut dyn CompileHost,
    spread: usize,
    mut rect: [f64; 4],
    card: &PublicationCard,
    bilingual: bool,
) -> Result<[f64; 4], String> {
    let (title_id, title_en, header_h) = chart_title_parts(card, bilingual, rect[2] - rect[0]);
    if title_id.is_empty() && title_en.is_empty() {
        return Ok(rect);
    }
    let text = match (title_id.is_empty(), title_en.is_empty()) {
        (false, false) => format!("{title_id}\n{title_en}"),
        (false, true) => title_id.clone(),
        (true, false) => title_en.clone(),
        (true, true) => return Ok(rect),
    };
    if rect[3] - rect[1] > header_h + 40.0 {
        let res = run(
            host,
            "frame.create",
            json!({"spread": {"kind": "doc", "index": spread}, "rect": [rect[0], rect[1], rect[2], rect[1] + header_h], "content": "text", "text": text, "caret": false}),
        )?;
        if let Some(sid) = res.get("story").and_then(Value::as_u64)
            && let Some(session) = host.session_mut()
        {
            let has_both = !title_id.is_empty() && !title_en.is_empty();
            session.edit(|doc, _| {
                if let Some(story) = doc.story_mut(designcraft_doc::StoryId(sid)) {
                    let ranges = story.para_ranges();
                    if let Some(r0) = ranges.first() {
                        story.format_paras(r0.clone(), |p| p.style = if title_id.is_empty() { "Figure Title En".into() } else { "Figure Title".into() });
                    }
                    if has_both && let Some(r1) = ranges.get(1) {
                        story.format_paras(r1.clone(), |p| {
                            p.style = "Figure Title En".into();
                        });
                        story.format_chars(r1.clone(), |f| f.over.font_style = Some("Italic".into()));
                    }
                    story.rev += 1;
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("title.style: {e}"))?;
        }
        rect[1] += header_h + 4.0;
    }
    Ok(rect)
}

fn place_image_caption(host: &mut dyn CompileHost, project: &OpenedProject, card: &PublicationCard) -> Result<(), String> {
    let title_id = card.title.trim();
    let title_en = card
        .settings
        .get("title_en")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            if title_id.is_empty() {
                None
            } else {
                project.tm.lookup(title_id).map(|e| e.target.trim().to_string()).filter(|s| !s.is_empty())
            }
        });
    let (spread, rect) = page_rect(host, true)?;
    let y0 = (rect[3] - 36.0).max(rect[1]);
    if !title_id.is_empty() {
        run(
            host,
            "frame.create",
            json!({"spread": {"kind": "doc", "index": spread}, "rect": [rect[0], y0, rect[2], rect[3]], "content": "text", "text": title_id, "caret": false}),
        )?;
    }
    if project.metadata.language == Language::IdEn
        && let Some(en) = title_en
    {
        run(
            host,
            "frame.create",
            json!({"spread": {"kind": "doc", "index": spread}, "rect": [rect[0], (y0 - 20.0).max(rect[1]), rect[2], y0], "content": "text", "text": en, "caret": false}),
        )?;
    }
    clear_selection(host)
}

fn substitute_cover_placeholders(bytes: &[u8], project: &OpenedProject) -> Vec<u8> {
    let Ok(mut text) = String::from_utf8(bytes.to_vec()) else {
        return bytes.to_vec();
    };
    let cover = project.metadata.cards.iter().find(|c| c.kind == CardKind::Cover);
    let get = |k: &str| {
        cover
            .and_then(|c| c.settings.get(k))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("")
    };
    let replacements = [
        ("[volume]", get("volume")),
        ("[Volume]", get("volume")),
        ("[no_catalogue]", get("catalogue")),
        ("[catalogue]", get("catalogue")),
        ("[ISSN]", get("code")),
        ("[issn]", get("code")),
        ("[year]", get("year")),
        ("[tahun]", get("year")),
    ];
    for (pat, val) in replacements {
        if !val.is_empty() && text.contains(pat) {
            text = text.replace(pat, val);
        }
    }
    text.into_bytes()
}

fn place_b01_media(host: &mut dyn CompileHost, stage: &StagedProject) -> Result<(), String> {
    let Ok((spread, rect)) = page_rect(host, true) else { return Ok(()) };
    for cand in ["assets/B01_pict1.jpg", "B01_pict1.jpg"] {
        let p = stage.path(cand);
        if p.is_file() {
            run(
                host,
                "file.place",
                json!({
                    "path": p.to_string_lossy(),
                    "spread": spread,
                    "x": rect[0],
                    "y": rect[3] - 250.0,
                    "width": 140.0,
                }),
            )?;
            break;
        }
    }
    for cand in ["assets/B01_pict2.png", "B01_pict2.png"] {
        let p = stage.path(cand);
        if p.is_file() {
            run(
                host,
                "file.place",
                json!({
                    "path": p.to_string_lossy(),
                    "spread": spread,
                    "x": (rect[2] - 160.0).max(rect[0] + 180.0),
                    "y": rect[3] - 115.0,
                    "width": 100.0,
                }),
            )?;
            break;
        }
    }
    clear_selection(host)
}

fn place_bytes(host: &mut dyn CompileHost, bytes: &[u8], name: &str, autoflow: bool) -> Result<(), String> {
    clear_selection(host)?;
    let page = page_count(host).max(1);
    run(host, "file.place", json!({"base64": base64_encode(bytes), "name": name, "autoflow": autoflow, "page": page}))?;
    clear_selection(host)
}

fn place_bytes_in_rect(host: &mut dyn CompileHost, bytes: &[u8], name: &str, rect: [f64; 4], italic: bool) -> Result<(), String> {
    clear_selection(host)?;
    let page = page_count(host).max(1);
    let res = run(host, "file.place", json!({"base64": base64_encode(bytes), "name": name, "autoflow": false, "page": page, "rect": rect}))?;
    if italic
        && let Some(sid) = res.get("story").and_then(Value::as_u64)
        && let Some(session) = host.session_mut()
    {
        session
            .edit(|doc, _| {
                if let Some(story) = doc.story_mut(designcraft_doc::StoryId(sid)) {
                    let len = story.text.len();
                    story.format_chars(0..len, |f| f.over.font_style = Some("Italic".into()));
                    story.rev += 1;
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("narrative_en.italic: {e}"))?;
    }
    clear_selection(host)
}

fn table(host: &mut dyn CompileHost, project: &OpenedProject, stage: &StagedProject, card: &PublicationCard) -> Result<(), Fault> {
    let bytes = table_csv(project, stage, card).map_err(Fault::input)?;
    crate::table::emit_table_card(host, project, card, &bytes)
}

fn table_csv(project: &OpenedProject, stage: &StagedProject, card: &PublicationCard) -> Result<Vec<u8>, String> {
    if let Some(source) = card.source.as_deref().filter(|s| !s.trim().is_empty()) {
        return fs::read(stage.path(source)).map_err(|e| format!("card {}: cannot read {}: {e}", card.id, source));
    }
    match card.card_source.as_ref() {
        Some(CardSource::ExternalPath(path)) if !path.trim().is_empty() => {
            fs::read(path).map_err(|e| format!("card {}: cannot read {path}: {e}", card.id))
        }
        Some(CardSource::EmbeddedCsv(text)) => Ok(text.clone().into_bytes()),
        Some(CardSource::EmbeddedTable(_)) => {
            let table = project.content.get_table(&card.id).map_err(|e| format!("card {}: {e}", card.id))?;
            let table = table.ok_or_else(|| format!("card {}: no table payload in the container", card.id))?;
            table.to_csv_bytes()
        }
        _ => Err(format!("card {} is a table with no source", card.id)),
    }
}

fn base64_encode(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk.first().copied().unwrap_or(0) as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        // A group of n bytes carries n + 1 base64 characters, then 3 - n '=' padding: index 0..=n
        // is data, the rest is padding.
        for index in 0..4 {
            let shift = 18 - index * 6;
            if index <= chunk.len() {
                out.push(ALPHABET[((triple >> shift) & 0x3f) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}
