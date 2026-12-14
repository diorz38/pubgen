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
    ProfileService, PublicationCard, TableData,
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
struct Fault {
    code: &'static str,
    message: String,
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

    let mut header = serde_json::Map::new();
    if !profile.running_header_template.trim().is_empty() {
        header.insert("left".into(), json!(profile.running_header_template));
    }
    let mut footer = serde_json::Map::new();
    if !profile.running_footer_template.trim().is_empty() {
        footer.insert("left".into(), json!(profile.running_footer_template));
    }
    if !header.is_empty() || !footer.is_empty() {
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
    for card in &metadata.cards {
        let new_page = card.scope == CardScope::NewPage || matches!(card.kind, CardKind::Divider);
        if new_page && placed_any {
            run(host, "layout.pages.insert", json!({"count": 1}))?;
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

    let pages = page_count(host);
    for (index, (title, start)) in chapter_starts.iter().enumerate() {
        let end = chapter_starts.get(index + 1).map_or(pages + 1, |(_, next)| *next);
        outcome.chapters.push(ChapterReport { chapter: (index as u32) + 1, title: title.clone(), pages: end.saturating_sub(*start).max(1) });
    }
    outcome.pages = pages;
    Ok(outcome)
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
        CardKind::Cover => Ok(crate::cover::draw_cover(host, &project.metadata, card, stage, outcome)?),
        CardKind::Divider => {
            divider(host, card)?;
            chapter_starts.push((card.title.clone(), page_count(host)));
            Ok(())
        }
        CardKind::Narrative => {
            let (bytes, name) = narrative_bytes(project, stage, card).map_err(Fault::input)?;
            let bytes_placed = bytes.len();
            place_bytes(host, &bytes, &name, true).map_err(|e| format!("{name} ({bytes_placed} bytes) could not be placed: {e}"))?;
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
        CardKind::Toc => Ok(toc(host, card)?),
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
    let data = data.map(|mut data| {
        stage_geojson(&mut data, stage);
        data
    });
    let sheet = match &data {
        Some(_) => None,
        None if card.kind == CardKind::Chart => Some(chart_sheet(stage, card, &key)?),
        None => None,
    };
    let (spread, mut rect) = page_rect(host, true).map_err(Fault::from)?;
    let bilingual = project.metadata.language == Language::IdEn;
    rect = place_chart_title(host, spread, rect, card, bilingual)?;
    let font = ProfileManager::get_profile(&project.metadata.profile_id).typography.body_font;
    let frames = {
        let session = host.session_mut().ok_or_else(|| Fault::from("this host keeps no engine session, so the chart cannot be drawn".to_string()))?;
        match (&data, &sheet) {
            (Some(data), _) => crate::chart::draw(session, spread, rect, data, bilingual, &font)?,
            (None, Some(sheet)) => match crate::chart::draw_sheet_for_card(session, spread, rect, sheet, Some(card), bilingual, &font) {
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

fn divider(host: &mut dyn CompileHost, card: &PublicationCard) -> Result<(), String> {
    ensure_style(host, "Heading 1", 24.0)?;
    let (spread, rect) = page_rect(host, true)?;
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

fn toc(host: &mut dyn CompileHost, card: &PublicationCard) -> Result<(), String> {
    let styles: Vec<String> = vec!["Heading 1".to_string(), "Heading 2".to_string()];
    let title = if card.title.trim().is_empty() { "Daftar Isi".to_string() } else { card.title.clone() };
    let page = page_count(host).max(1);
    run(host, "toc.generate", json!({"styles": styles, "title": title, "pageNumbers": true, "page": page}))?;
    clear_selection(host)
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

fn place_chart_title(
    host: &mut dyn CompileHost,
    spread: usize,
    mut rect: [f64; 4],
    card: &PublicationCard,
    bilingual: bool,
) -> Result<[f64; 4], String> {
    let title_id = card.title.trim();
    let title_en = card.settings.get("title_en").and_then(Value::as_str).map(str::trim).unwrap_or("");
    let mut text = String::new();
    if !title_id.is_empty() {
        text.push_str(title_id);
    }
    if bilingual && !title_en.is_empty() && !title_en.eq_ignore_ascii_case(title_id) {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(title_en);
    }
    if text.is_empty() {
        return Ok(rect);
    }
    let header_h = if bilingual && !title_en.is_empty() { 42.0 } else { 24.0 };
    if rect[3] - rect[1] > header_h + 40.0 {
        run(
            host,
            "frame.create",
            json!({"spread": {"kind": "doc", "index": spread}, "rect": [rect[0], rect[1], rect[2], rect[1] + header_h], "content": "text", "text": text, "caret": false}),
        )?;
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

fn place_bytes(host: &mut dyn CompileHost, bytes: &[u8], name: &str, autoflow: bool) -> Result<(), String> {
    clear_selection(host)?;
    let page = page_count(host).max(1);
    run(host, "file.place", json!({"base64": base64_encode(bytes), "name": name, "autoflow": autoflow, "page": page}))?;
    clear_selection(host)
}

fn table(host: &mut dyn CompileHost, project: &OpenedProject, stage: &StagedProject, card: &PublicationCard) -> Result<(), Fault> {
    let bytes = table_csv(project, stage, card).map_err(Fault::input)?;
    let data = TableData::from_csv_bytes(&bytes).map_err(|e| format!("card {}: {e}", card.id))?;
    // An English publication gets the English stacked headers; everything else keeps the Indonesian ones.
    let headers = if project.metadata.language == Language::En { data.stacked_leaf_headers_en() } else { data.stacked_leaf_headers_id() };
    let columns = headers.len().max(data.rows.iter().map(Vec::len).max().unwrap_or(0)).max(1);
    let mut grid: Vec<Vec<String>> = Vec::new();
    let has_header = headers.iter().any(|h| !h.trim().is_empty());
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
    let table_style = card
        .settings
        .get("table_style")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| (project.metadata.profile_id == "bps_brs").then_some("BRS6"));
    let mut insert_params = json!({"rows": grid.len(), "cols": columns, "headerRows": usize::from(has_header)});
    if let Some(style) = table_style {
        insert_params["style"] = json!(style);
    }
    let created = run(host, "table.insert", insert_params)?;
    let table_id = created.get("table").cloned().ok_or_else(|| format!("table.insert: no table id for card {}", card.id))?;
    for (r, row) in grid.iter().enumerate() {
        for (c, text) in row.iter().enumerate() {
            if text.trim().is_empty() {
                continue;
            }
            run(host, "table.setCell", json!({"table": table_id, "row": r, "col": c, "text": text}))?;
        }
    }
    Ok(clear_selection(host)?)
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
