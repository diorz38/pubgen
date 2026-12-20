//! Headless execution of a staged publication through the engine commands.
//!
//! Every card is driven through CompileHost::run, so the same code runs against a GUI session and
//! the headless engine. A chart card is drawn with `pubgen-core`'s UI-free emitter, which mutates
//! the session directly. A card the compiler cannot draw becomes a diagnostic rather than a silent
//! omission.

use crate::host::CompileHost;
use crate::stage::StagedProject;
use pubgen_core::addons::{AddonProfileExtensions, resolve_profile_with_snapshot};
use pubgen_core::csv_matrix::{detect_delimiter, parse_csv_content_with_delim};
use pubgen_core::excel::ExcelSheetData;
use pubgen_core::profiles::PubgenProfile;
use pubgen_core::{
    CardKind, CardScope, CardSource, ChapterReport, ChartData, DiagnosticItem, DiagnosticSeverity, Language, OpenedProject, ProfileId,
    ProfileService, PublicationCard, PublicationMetadata, TableData,
};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

/// Millimetres to PostScript points, in f64 so page geometry matches the
/// f64 `Page` model instead of drifting 2e-5 pt behind authored templates.
fn mm_to_pt(mm: f64) -> f64 {
    mm * 72.0 / 25.4
}

fn page_size_pt(name: &str) -> (f64, f64) {
    if name.trim().eq_ignore_ascii_case("letter") {
        return (612.0, 792.0);
    }
    let (w_mm, h_mm) = pubgen_core::profiles::parse_page_size_mm(name).unwrap_or((210.0, 297.0));
    (mm_to_pt(w_mm), mm_to_pt(h_mm))
}

fn normalize_last_page_geometry(host: &mut dyn CompileHost, width_pt: f64, height_pt: f64, margins: designcraft_doc::Margins) {
    let Some(session) = host.session_mut() else {
        return;
    };
    let _ = session.edit(|doc, _| {
        let total = doc.page_count();
        if total > 0
            && let Some((si, pi)) = doc.page_loc(total - 1)
            && let Some(sp_arc) = doc.spreads.get_mut(si)
        {
            let sp = std::sync::Arc::make_mut(sp_arc);
            if let Some(pg) = sp.pages.get_mut(pi) {
                pg.width = width_pt;
                pg.height = height_pt;
                pg.margins = margins;
            }
            sp.relayout();
        }
        Ok(Value::Null)
    });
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
    execute_project_with_addons(host, project, stage, None)
}

/// Builds the publication described by the project, resolving profiles, extensions, and cover
/// templates from `addons_dir` before falling back to built-in assets.
pub fn execute_project_with_addons(
    host: &mut dyn CompileHost,
    project: &OpenedProject,
    stage: &StagedProject,
    addons_dir: Option<&Path>,
) -> Result<ExecOutcome, String> {
    let metadata = &project.metadata;
    let resolution = resolve_profile_with_snapshot(addons_dir, project.content.addon_snapshot.as_ref(), &metadata.profile_id);
    let rich_profile = resolution.profile;
    let addon_ext = resolution.extensions;
    let addon_themes = resolution.themes;
    let has_addon_profile = resolution.from_installed_addon || resolution.from_snapshot;

    let legacy_profile = ProfileService::resolve(&metadata.profile_id).unwrap_or_else(|| ProfileService::for_id(ProfileId::BpsBrs));
    let (width_pt, height_pt, facing_pages, margins) = if has_addon_profile {
        let (w, h) = page_size_pt(&rich_profile.geometry.page_size);
        let m = rich_profile.geometry.margins_mm;
        (
            w,
            h,
            rich_profile.geometry.facing_pages,
            json!({
                "top": mm_to_pt(m.top),
                "bottom": mm_to_pt(m.bottom),
                "left": mm_to_pt(m.inside),
                "right": mm_to_pt(m.outside),
                "inside": mm_to_pt(m.inside),
                "outside": mm_to_pt(m.outside),
            }),
        )
    } else {
        let geometry = &legacy_profile.geometry;
        (
            mm_to_pt(f64::from(geometry.width_mm)),
            mm_to_pt(f64::from(geometry.height_mm)),
            geometry.facing_pages,
            json!({
                "top": mm_to_pt(f64::from(geometry.margin_top_mm)),
                "bottom": mm_to_pt(f64::from(geometry.margin_bottom_mm)),
                "left": mm_to_pt(f64::from(geometry.margin_left_mm)),
                "right": mm_to_pt(f64::from(geometry.margin_right_mm)),
                "inside": mm_to_pt(f64::from(geometry.margin_left_mm)),
                "outside": mm_to_pt(f64::from(geometry.margin_right_mm)),
            }),
        )
    };
    run(
        host,
        "file.new",
        json!({
            "width": width_pt,
            "height": height_pt,
            "pages": 1,
            "facingPages": facing_pages,
            "margins": margins,
            "title": metadata.title,
        }),
    )?;
    let doc_margins = host
        .doc()
        .and_then(|d| d.doc.page(0).map(|p| p.margins))
        .unwrap_or_else(|| designcraft_doc::Margins::uniform(54.0));

    // The heading styles exist before any narrative is placed: `toc.generate` collects only styles
    // the document already has, and the EPUB channel splits the book on `Heading 1`, so a document
    // whose narratives carry no headings of their own still needs both defined.
    ensure_style(host, "Heading 1", 24.0)?;
    ensure_style(host, "Heading 2", 18.0)?;
    ensure_style(host, "Table Title", 10.0)?;
    ensure_style(host, "Table Title En", 9.5)?;
    ensure_style(host, "Figure Title", 10.0)?;
    ensure_style(host, "Figure Title En", 9.5)?;

    if addon_ext.as_ref().and_then(|e| e.header_footer.as_ref()).is_none()
        && rich_profile.structure.header_footer_preset.is_none()
        && (!legacy_profile.running_header_template.trim().is_empty() || !legacy_profile.running_footer_template.trim().is_empty())
    {
        let mut header = serde_json::Map::new();
        if !legacy_profile.running_header_template.trim().is_empty() {
            header.insert("left".into(), json!(legacy_profile.running_header_template));
        }
        let mut footer = serde_json::Map::new();
        if !legacy_profile.running_footer_template.trim().is_empty() {
            footer.insert("left".into(), json!(legacy_profile.running_footer_template));
        }
        let mut params = json!({
            "sided": if facing_pages { "double" } else { "single" },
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
    if let Some(msg) = resolution.fallback_warning {
        outcome.diagnostics.push(DiagnosticItem {
            severity: DiagnosticSeverity::Warning,
            stage: "profile".into(),
            message: msg.clone(),
            code: "profile.missing".into(),
            card: None,
        });
        outcome.warnings.push(msg);
    }
    validate_catalog_mapping(project, stage, &mut outcome);
    let mut placed_any = false;
    let mut brs_point_applied = false;
    let mut brs_h2_counter = 0usize;
    let mut chapter_starts: Vec<(String, usize)> = Vec::new();
    let mut pending_tocs: Vec<(usize, &PublicationCard)> = Vec::new();
    for card in &metadata.cards {
        if brs_point_applied && card.id.eq_ignore_ascii_case("POINT") {
            continue;
        }
        let divider_uses_template = card.kind == CardKind::Divider && resolve_divider_template(metadata, card, addons_dir, stage).is_some();
        let new_page = (card.scope == CardScope::NewPage && card.kind != CardKind::Divider)
            || (card.kind == CardKind::Divider && !divider_uses_template);
        if new_page && placed_any {
            run(host, "layout.pages.insert", json!({"count": 1, "parent": "A"}))?;
            normalize_last_page_geometry(host, width_pt, height_pt, doc_margins);
        }
        if card.kind == CardKind::Toc {
            pending_tocs.push((page_count(host).max(1), card));
            placed_any = true;
            continue;
        }
        // One card the engine cannot draw is a diagnostic, not the end of the publication: the
        // document still builds and the report says exactly what is missing. Whole-document
        // commands (file.new, header/footer, save, export) stay fatal, above.
        let mut ctx = RenderCtx {
            addons_dir,
            rich_profile: &rich_profile,
            addon_ext: addon_ext.as_ref(),
            themes: &addon_themes,
            brs_point_applied: &mut brs_point_applied,
            h2_counter: &mut brs_h2_counter,
        };
        let rendered = render_card(host, project, stage, card, &mut outcome, &mut chapter_starts, &mut ctx);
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

    let mut pages = apply_sections_and_tocs(
        host,
        project,
        &rich_profile,
        addon_ext.as_ref(),
        pending_tocs,
        &mut chapter_starts,
        &mut outcome,
    );
    for (index, (title, start)) in chapter_starts.iter().enumerate() {
        let end = chapter_starts.get(index + 1).map_or(pages + 1, |(_, next)| *next);
        outcome.chapters.push(ChapterReport { chapter: (index as u32) + 1, title: title.clone(), pages: end.saturating_sub(*start).max(1) });
    }
    let hf_targets = HeaderFooterTargets {
        rich_profile: &rich_profile,
        addon_ext: addon_ext.as_ref(),
        themes: &addon_themes,
        addons_dir,
        stage,
        facing_pages,
        multiple_chapters: chapter_starts.len() > 1,
        first_body_page: chapter_starts.first().map(|(_, start)| *start),
    };
    pages = apply_back_cover_and_headers(host, metadata, hf_targets, pages, &mut outcome);

    outcome.pages = pages;
    Ok(outcome)
}

struct RenderCtx<'a> {
    addons_dir: Option<&'a Path>,
    rich_profile: &'a PubgenProfile,
    addon_ext: Option<&'a AddonProfileExtensions>,
    themes: &'a [pubgen_core::addons::AddonThemePreset],
    brs_point_applied: &'a mut bool,
    h2_counter: &'a mut usize,
}

fn apply_sections_and_tocs(
    host: &mut dyn CompileHost,
    project: &OpenedProject,
    rich_profile: &PubgenProfile,
    addon_ext: Option<&AddonProfileExtensions>,
    pending_tocs: Vec<(usize, &PublicationCard)>,
    chapter_starts: &mut [(String, usize)],
    outcome: &mut ExecOutcome,
) -> usize {
    let pages = page_count(host);
    // Set front-matter Roman/Arabic numbering and chapter section markers + body numbering BEFORE
    // generating TOCs so every TOC entry receives its true section-formatted page number.
    let pn = addon_ext.and_then(|e| e.page_numbering.as_ref());
    let fm_style = pn
        .and_then(|p| p.front_matter_style.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(match rich_profile.structure.front_matter_numbering.as_str() {
            "none" => "none",
            "arabic" => "arabic",
            _ => "lowerRoman",
        });
    let fm_start = pn.and_then(|p| p.front_matter_start).unwrap_or(1);
    if rich_profile.structure.has_front_matter
        && !fm_style.eq_ignore_ascii_case("none")
        && pages >= 2
        && let Err(err) = run(host, "layout.section", json!({"page": 2, "style": fm_style, "startNumber": fm_start}))
    {
        outcome.warnings.push(format!("section front-matter: {err}"));
    }
    let body_style = pn.and_then(|p| p.body_style.as_deref()).unwrap_or("arabic");
    let body_start = pn.and_then(|p| p.body_start).unwrap_or(1);
    for (idx, (title, start)) in chapter_starts.iter().enumerate() {
        let mut sec_params = json!({"page": *start, "marker": title});
        if idx == 0 && rich_profile.structure.restart_body_numbering && !body_style.eq_ignore_ascii_case("none") {
            sec_params["style"] = json!(body_style);
            sec_params["startNumber"] = json!(body_start);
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
        match toc(host, project, &rich_profile.nomenclature, toc_card, target_page, !multi_toc) {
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
            match toc(host, project, &rich_profile.nomenclature, toc_card, shifted_page, true) {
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
    rich_profile: &'a PubgenProfile,
    addon_ext: Option<&'a AddonProfileExtensions>,
    themes: &'a [pubgen_core::addons::AddonThemePreset],
    addons_dir: Option<&'a Path>,
    stage: &'a StagedProject,
    facing_pages: bool,
    multiple_chapters: bool,
    first_body_page: Option<usize>,
}

fn first_page_matching_markers(host: &dyn CompileHost, markers: &[String]) -> Option<usize> {
    let clean: Vec<String> = markers.iter().map(|m| m.trim().to_ascii_lowercase()).filter(|m| !m.is_empty()).collect();
    if clean.is_empty() {
        return None;
    }
    let state = host.doc()?;
    let doc = &state.doc;
    let total = doc.page_count();
    // Pass 1: prefer authoritative section markers (so TOC entries referencing chapter titles
    // do not trigger a false match on the TOC page itself).
    for page_idx in 1..total {
        if let Some(sec) = doc.sections.iter().find(|s| s.start == page_idx) {
            let m_low = sec.marker.to_ascii_lowercase();
            if clean.iter().any(|pat| m_low.contains(pat)) {
                return Some(page_idx + 1);
            }
        }
    }
    // Pass 2: fallback to page story text when no section marker matched.
    for page_idx in 1..total {
        if let Some((si, pi)) = doc.page_loc(page_idx)
            && let Some(sp) = doc.spreads.get(si)
            && let Some(pg) = sp.pages.get(pi)
        {
            for it in &sp.items {
                if pg.bounds().intersect(it.bounds()).area() <= 0.0 {
                    continue;
                }
                if let designcraft_doc::Content::Text(tf) = &it.content
                    && let Some(st) = doc.story(tf.story)
                {
                    let txt_low = st.text.to_ascii_lowercase();
                    if clean.iter().any(|pat| txt_low.contains(pat)) {
                        return Some(page_idx + 1);
                    }
                }
            }
        }
    }
    None
}

fn expand_addon_hf_text(template: &str, title: &str, title_en: &str, year: &str, nopub: &str, dda_footer: &str) -> String {
    template
        .replace("{title_en}", title_en)
        .replace("{title}", title)
        .replace("{year}", year)
        .replace("{nopub}", nopub)
        .replace("{releaseNo}", nopub)
        .replace("{static_text}", dda_footer)
        .replace("{tab}", "\u{e006}")
}

fn resolve_cover_year(metadata: &PublicationMetadata) -> String {
    metadata
        .cards
        .iter()
        .find(|c| c.kind == CardKind::Cover)
        .and_then(|c| c.settings.get("year"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| metadata.extra.get("year").map(|s| s.trim()).filter(|s| !s.is_empty()).map(str::to_string))
        .unwrap_or_default()
}

fn clear_cover_and_spacer_parents(host: &mut dyn CompileHost, has_back_cover: bool, hf_start_1based: usize, outcome: &mut ExecOutcome) {
    let Some(session) = host.session_mut() else {
        return;
    };
    if let Err(err) = session.edit(|doc, _| {
        let total = doc.page_count();
        if total == 0 {
            return Ok(Value::Null);
        }
        let mut clear_pages = std::collections::BTreeSet::new();
        clear_pages.insert(0usize);
        for p in 0..hf_start_1based.saturating_sub(1).min(total) {
            clear_pages.insert(p);
        }
        for p in 0..total {
            let is_zero_empty = doc.page(p).is_some_and(|pg| pg.margins.top == 0.0 && pg.margins.bottom == 0.0) && !doc.page_has_items(p);
            if is_zero_empty {
                clear_pages.insert(p);
            }
        }
        if has_back_cover {
            clear_pages.insert(total - 1);
        }
        for p in clear_pages {
            if let Some((si, pi)) = doc.page_loc(p)
                && let Some(sp_arc) = doc.spreads.get_mut(si)
            {
                let sp = std::sync::Arc::make_mut(sp_arc);
                if let Some(pg) = sp.pages.get_mut(pi) {
                    pg.parent = None;
                }
            }
        }
        Ok(Value::Null)
    }) {
        outcome.warnings.push(format!("headerFooter cover clear: {err}"));
    }
}

fn body_end_excluding_back_cover(host: &dyn CompileHost, pages: usize, exclude_back: bool) -> usize {
    if !exclude_back || pages <= 1 {
        return pages;
    }
    let mut end = pages.saturating_sub(1);
    // Also exclude an empty zero-margin parity spacer page immediately before the back cover.
    if end >= 2
        && let Some(state) = host.doc()
        && let Some(pg) = state.doc.page(end - 1)
        && pg.margins.top == 0.0
        && pg.margins.bottom == 0.0
        && !state.doc.page_has_items(end - 1)
    {
        end -= 1;
    }
    end
}

fn apply_back_cover_and_headers(
    host: &mut dyn CompileHost,
    metadata: &PublicationMetadata,
    targets: HeaderFooterTargets<'_>,
    mut pages: usize,
    outcome: &mut ExecOutcome,
) -> usize {
    let HeaderFooterTargets { rich_profile, addon_ext, themes, addons_dir, stage, facing_pages, multiple_chapters, first_body_page } = targets;
    let has_explicit_back_cover = metadata.cards.iter().any(|c| {
        c.id.eq_ignore_ascii_case("BCV")
            || c.settings.get("role").and_then(Value::as_str).is_some_and(|r| r.eq_ignore_ascii_case("back_cover"))
    });
    let mut has_back_cover = has_explicit_back_cover;
    if rich_profile.structure.include_back_cover
        && !has_explicit_back_cover
        && (multiple_chapters || !rich_profile.structure.require_chapter_dividers)
    {
        let cover_card = metadata.cards.iter().find(|c| c.kind == CardKind::Cover);
        if crate::cover::draw_back_cover_with_addons(host, metadata, cover_card, stage, outcome, addons_dir).is_ok() {
            pages = page_count(host);
            has_back_cover = true;
        }
    }

    if let Some(hf_spec) = addon_ext.and_then(|e| e.header_footer.as_ref())
        && pages >= 2
    {
        let preset = hf_spec.style.trim();
        if preset.eq_ignore_ascii_case("none") {
            clear_cover_and_spacer_parents(host, has_back_cover, 2, outcome);
            return pages;
        }
        let exclude_back = has_back_cover && addon_ext.and_then(|e| e.page_numbering.as_ref()).is_none_or(|p| p.exclude_back_cover);
        let body_end = body_end_excluding_back_cover(host, pages, exclude_back);
        let is_brs = preset.eq_ignore_ascii_case("hf-brs") || preset.eq_ignore_ascii_case("brs");
        let is_dda = preset.eq_ignore_ascii_case("hf-dda") || preset.eq_ignore_ascii_case("dda") || preset.eq_ignore_ascii_case("bps-dda");
        let fm_none = addon_ext
            .and_then(|e| e.page_numbering.as_ref())
            .and_then(|p| p.front_matter_style.as_deref())
            .is_some_and(|s| s.eq_ignore_ascii_case("none"))
            || rich_profile.structure.front_matter_numbering.eq_ignore_ascii_case("none");
        let hf_start = first_page_matching_markers(host, &hf_spec.blank_before_markers).unwrap_or_else(|| {
            if is_dda && pages > 3 {
                4
            } else if fm_none {
                first_body_page.unwrap_or(2)
            } else {
                2
            }
        });

        let (title_line, nopub_line) = crate::cover::resolve_brs_footer_texts(metadata);
        let dda_footer = resolve_dda_footer_text(metadata);
        let year_str = resolve_cover_year(metadata);
        let title_en_str = metadata.title_en.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or_else(|| metadata.title.trim());
        if is_brs
            && let Some(session) = host.session_mut()
            && let Err(err) = session.edit(|doc, _| {
                if let Some(pos) = doc.text_variables.iter().position(|v| v.name == "Title") {
                    doc.text_variables[pos].kind = designcraft_doc::vars::VarKind::Custom { text: title_line.clone() };
                } else {
                    doc.text_variables.push(designcraft_doc::vars::TextVariable::new(
                        "Title",
                        designcraft_doc::vars::VarKind::Custom { text: title_line.clone() },
                    ));
                }
                if let Some(pos) = doc.text_variables.iter().position(|v| v.name == "Release No") {
                    doc.text_variables[pos].kind = designcraft_doc::vars::VarKind::Custom { text: nopub_line.clone() };
                } else {
                    doc.text_variables.push(designcraft_doc::vars::TextVariable::new(
                        "Release No",
                        designcraft_doc::vars::VarKind::Custom { text: nopub_line.clone() },
                    ));
                }
                Ok(Value::Null)
            })
        {
            outcome.warnings.push(format!("brs vars: {err}"));
        }

        let title_for_expand = if is_brs { title_line.as_str() } else { metadata.title.trim() };
        let footer_single = if hf_spec.footer_single.trim().is_empty() && is_brs {
            format!("{title_line}\n{nopub_line}")
        } else {
            expand_addon_hf_text(&hf_spec.footer_single, title_for_expand, title_en_str, &year_str, &nopub_line, &dda_footer)
        };
        let footer_left = if hf_spec.footer_left.trim().is_empty() && is_brs {
            footer_single.clone()
        } else {
            expand_addon_hf_text(&hf_spec.footer_left, title_for_expand, title_en_str, &year_str, &nopub_line, &dda_footer)
        };
        let footer_right = if hf_spec.footer_right.trim().is_empty() && is_brs {
            footer_single.clone()
        } else {
            expand_addon_hf_text(&hf_spec.footer_right, title_for_expand, title_en_str, &year_str, &nopub_line, &dda_footer)
        };

        if body_end >= hf_start {
            let mut params = json!({
                "preset": preset,
                "sided": if hf_spec.double_sided && facing_pages { "double" } else { "single" },
                "scope": { "range": [hf_start, body_end] },
                "objects": {
                    "headerRule": hf_spec.header_rule,
                    "footerRule": hf_spec.footer_rule,
                    "topAccentBar": hf_spec.top_accent_bar,
                },
                "footer": { "single": footer_single, "left": footer_left, "right": footer_right },
            });
            if !hf_spec.header_single.trim().is_empty() || !hf_spec.header_left.trim().is_empty() || !hf_spec.header_right.trim().is_empty() {
                params["header"] = json!({
                    "single": expand_addon_hf_text(&hf_spec.header_single, title_for_expand, title_en_str, &year_str, &nopub_line, &dda_footer),
                    "left": expand_addon_hf_text(&hf_spec.header_left, title_for_expand, title_en_str, &year_str, &nopub_line, &dda_footer),
                    "right": expand_addon_hf_text(&hf_spec.header_right, title_for_expand, title_en_str, &year_str, &nopub_line, &dda_footer),
                });
            }
            if !is_dda
                && !is_brs
                && !preset.eq_ignore_ascii_case("hf-bps-general")
            {
                attach_addon_hf_colors(&mut params, themes, &rich_profile.table_styling.default_theme_palette);
            }
            if let Err(err) = run(host, "layout.headerFooter.apply", params) {
                outcome.warnings.push(format!("headerFooter: {err}"));
            } else if !is_brs && !is_dda {
                apply_hf_typography(host, hf_spec);
            }
        }
        clear_cover_and_spacer_parents(host, has_back_cover, hf_start, outcome);
        return pages;
    }

    if let Some(preset) = rich_profile.structure.header_footer_preset.as_deref()
        && pages >= 2
    {
        let body_end = body_end_excluding_back_cover(host, pages, has_back_cover);
        let is_dda_preset = preset.eq_ignore_ascii_case("hf-dda");
        let hf_start = if is_dda_preset && pages > 3 { 4 } else { 2 };
        if body_end >= hf_start {
            let footer_text = resolve_dda_footer_text(metadata);
            let mut params = json!({
                "preset": preset,
                "sided": if facing_pages { "double" } else { "single" },
                "scope": { "range": [hf_start, body_end] },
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
            if !is_dda_preset
                && !preset.eq_ignore_ascii_case("hf-brs")
                && !preset.eq_ignore_ascii_case("hf-bps-general")
            {
                attach_addon_hf_colors(&mut params, themes, &rich_profile.table_styling.default_theme_palette);
            }
            if let Err(err) = run(host, "layout.headerFooter.apply", params) {
                outcome.warnings.push(format!("headerFooter: {err}"));
            }
        }
    }
    clear_cover_and_spacer_parents(host, has_back_cover, 2, outcome);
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
                        let opts = crate::chart::ChartRenderOpts::plain(false, "Inter");
                        let drawn = host
                            .session_mut()
                            .ok_or_else(|| "host keeps no engine session".to_string())
                            .and_then(|session| crate::chart::draw(session, spread, rect, &data, &opts));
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
    ctx: &mut RenderCtx<'_>,
) -> Result<(), Fault> {
    match card.kind {
        CardKind::Cover => {
            let is_back_card = card.id.eq_ignore_ascii_case("BCV")
                || card.settings.get("role").and_then(Value::as_str).is_some_and(|r| r.eq_ignore_ascii_case("back_cover"));
            if is_back_card {
                let front_card = project
                    .metadata
                    .cards
                    .iter()
                    .find(|c| {
                        c.kind == CardKind::Cover
                            && !c.id.eq_ignore_ascii_case("BCV")
                            && !c.settings.get("role").and_then(Value::as_str).is_some_and(|r| r.eq_ignore_ascii_case("back_cover"))
                    })
                    .or(Some(card));
                crate::cover::draw_back_cover_with_addons(host, &project.metadata, front_card, stage, outcome, ctx.addons_dir)
                    .map_err(Fault::from)?;
                return Ok(());
            }
            let fallback_theme =
                pubgen_core::addons::resolve_theme_preset(ctx.themes, &ctx.rich_profile.table_styling.default_theme_palette);
            if crate::cover::draw_cover_with_addons(
                host,
                &project.metadata,
                card,
                stage,
                outcome,
                ctx.addons_dir,
                fallback_theme,
            )? {
                *ctx.brs_point_applied = true;
            }
            let is_multi_chapter = project.metadata.cards.iter().filter(|c| c.kind == CardKind::Divider).count() > 1;
            if ctx.rich_profile.structure.include_inside_cover
                && (is_multi_chapter || !ctx.rich_profile.structure.require_chapter_dividers)
            {
                crate::cover::draw_inside_cover_with_addons(host, &project.metadata, Some(card), stage, ctx.addons_dir)
                    .map_err(Fault::from)?;
            }
            Ok(())
        }
        CardKind::Divider => {
            divider(host, &project.metadata, stage, card, ctx.addons_dir, &ctx.rich_profile.nomenclature.chapter_prefix)?;
            chapter_starts.push((divider_marker(&project.metadata, card), page_count(host)));
            Ok(())
        }
        CardKind::Narrative => {
            let (mut bytes, name) = narrative_bytes(project, stage, card).map_err(Fault::input)?;
            bytes = substitute_cover_placeholders(&bytes, project);
            let bytes_placed = bytes.len();
            if project.metadata.language == Language::IdEn
                && let Some((mut en_bytes, en_name)) = narrative_en_bytes(project, stage, card, &bytes)
            {
                en_bytes = substitute_cover_placeholders(&en_bytes, project);
                if chapter_starts.is_empty() {
                    if card.id.eq_ignore_ascii_case("B01") {
                        place_b01_page(host, stage, &bytes, &name, "KATA PENGANTAR")
                            .map_err(|e| format!("{name} ({bytes_placed} bytes) could not be placed: {e}"))?;
                        run(host, "layout.pages.insert", json!({"count": 1})).map_err(Fault::from)?;
                        place_b01_page(host, stage, &en_bytes, &en_name, "PREFACE")
                            .map_err(|e| format!("{en_name} could not be placed: {e}"))?;
                    } else {
                        let sid = place_bytes_returning_story(host, &bytes, &name, true)
                            .map_err(|e| format!("{name} ({bytes_placed} bytes) could not be placed: {e}"))?;
                        apply_fragment_para_styles(host, project, sid, &card.id, false)?;
                        apply_addon_narrative_typography(host, sid, ctx.addon_ext, ctx.h2_counter)?;
                        run(host, "layout.pages.insert", json!({"count": 1})).map_err(Fault::from)?;
                        let en_sid = place_bytes_returning_story(host, &en_bytes, &en_name, true)
                            .map_err(|e| format!("{en_name} could not be placed: {e}"))?;
                        apply_fragment_para_styles(host, project, en_sid, &card.id, true)?;
                        apply_addon_narrative_typography(host, en_sid, ctx.addon_ext, ctx.h2_counter)?;
                    }
                } else {
                    place_bilingual_chapter_narrative(host, project, card, (&bytes, &name), (&en_bytes, &en_name), ctx.addon_ext, ctx.h2_counter)
                        .map_err(|e| format!("{name}: {e}"))?;
                }
            } else if card.id.eq_ignore_ascii_case("B01") {
                place_b01_page(host, stage, &bytes, &name, "KATA PENGANTAR")
                    .map_err(|e| format!("{name} ({bytes_placed} bytes) could not be placed: {e}"))?;
            } else if !chapter_starts.is_empty() {
                place_single_chapter_narrative(host, project, card, &bytes, &name, ctx.addon_ext, ctx.h2_counter)
                    .map_err(|e| format!("{name}: {e}"))?;
            } else if *ctx.brs_point_applied || (card.scope == CardScope::NewObject && ctx.addon_ext.is_some()) {
                place_flowing_narrative(host, project, card, &bytes, &name, ctx.addon_ext, ctx.h2_counter)
                    .map_err(|e| format!("{name} ({bytes_placed} bytes) could not be placed: {e}"))?;
            } else {
                let sid = place_bytes_returning_story(host, &bytes, &name, true)
                    .map_err(|e| format!("{name} ({bytes_placed} bytes) could not be placed: {e}"))?;
                apply_fragment_para_styles(host, project, sid, &card.id, false)?;
                apply_addon_narrative_typography(host, sid, ctx.addon_ext, ctx.h2_counter)?;
                apply_story_columns(host, sid, story_columns(ctx.addon_ext))?;
            }
            Ok(())
        }
        CardKind::Image => {
            let (bytes, name) = asset_bytes(stage, card).map_err(Fault::input)?;
            let bytes_placed = bytes.len();
            let suppress_caption = card.title.trim().is_empty() || card.title.trim().starts_with("Gambar / Infografis ");
            if card.scope == CardScope::NewObject && (*ctx.brs_point_applied || ctx.addon_ext.is_some()) {
                let (spread, mut rect) = next_object_rect(host, card.scope, 320.0).map_err(Fault::from)?;
                if !suppress_caption && rect[3] - rect[1] > 60.0 {
                    rect[3] -= 28.0;
                }
                clear_selection(host).map_err(Fault::from)?;
                let created = run(
                    host,
                    "frame.create",
                    json!({"spread": {"kind": "doc", "index": spread}, "rect": rect, "content": "graphic", "caret": false}),
                )
                .map_err(Fault::from)?;
                let fid = created
                    .get("id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| Fault::from("image frame.create returned no id".to_string()))?;
                run(
                    host,
                    "file.place",
                    json!({"frame": fid, "base64": base64_encode(&bytes), "name": name}),
                )
                .map_err(|e| format!("{name} ({bytes_placed} bytes) could not be placed: {e}"))?;
                let _ = run(host, "object.fit", json!({"mode": "fitProportionally", "ids": [fid]}));
                let _ = run(host, "object.fit", json!({"mode": "centerContent", "ids": [fid]}));
                clear_selection(host).map_err(Fault::from)?;
            } else {
                place_bytes(host, &bytes, &name, false).map_err(|e| format!("{name} ({bytes_placed} bytes) could not be placed: {e}"))?;
            }
            if !suppress_caption {
                place_image_caption(host, project, card)?;
            }
            Ok(())
        }
        CardKind::Table => {
            let bytes = table_csv(project, stage, card).map_err(Fault::input)?;
            crate::table::emit_table_card_with_profile(host, project, card, &bytes, ctx.rich_profile, ctx.addon_ext, ctx.themes)
        }
        CardKind::Toc => Ok(()),
        CardKind::Chart | CardKind::MapChart => chart(host, project, stage, card, ctx),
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
fn chart(
    host: &mut dyn CompileHost,
    project: &OpenedProject,
    stage: &StagedProject,
    card: &PublicationCard,
    ctx: &RenderCtx<'_>,
) -> Result<(), Fault> {
    let rich_profile = ctx.rich_profile;
    let stack_new_object = ctx.addon_ext.is_some();
    let key = chart_key(card);
    let data: Option<ChartData> = project.content.get_chart(&key).map_err(|e| Fault::input(format!("charts/{key}.json cannot be read: {e}")))?;
    // A project-carried or add-on-carried map: stage or addons_dir resolves raw geojson ids.
    let mut data = data.map(|mut data| {
        stage_geojson(&mut data, stage, &project.metadata.profile_id, ctx.addons_dir);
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
    let (spread, mut rect) = if stack_new_object {
        next_object_rect(host, card.scope, 200.0).map_err(Fault::from)?
    } else {
        page_rect(host, true).map_err(Fault::from)?
    };
    if stack_new_object && card.scope == pubgen_core::CardScope::NewObject {
        let cap_h = (rect[3] - rect[1]).min(250.0);
        rect[3] = rect[1] + cap_h;
    }
    let bilingual = project.metadata.language == Language::IdEn;
    let font = resolve_font_for_host(host, &rich_profile.typography.body_font);
    if data.is_none() && sheet.is_none() {
        return Err(Fault::engine(format!("the container holds no chart payload (charts/{key}.json) and the card names no csv sheet")));
    }
    let is_builtin_bps = project.metadata.profile_id.eq_ignore_ascii_case("bps_brs")
        || project.metadata.profile_id.eq_ignore_ascii_case("bps_dda");
    let theme = (!is_builtin_bps)
        .then(|| pubgen_core::addons::resolve_theme_preset(ctx.themes, &rich_profile.table_styling.default_theme_palette))
        .flatten();
    let palette: Vec<String> = theme
        .map(|th| [th.primary.clone(), th.accent.clone(), th.dark.clone()].into_iter().filter(|s| !s.trim().is_empty()).collect())
        .unwrap_or_default();
    let map_palette_idx = theme.map(|th| pubgen_core::charts::palette::find_map_palette_idx(&th.name));
    let opts = crate::chart::ChartRenderOpts {
        card: Some(card),
        bilingual,
        font: &font,
        palette: &palette,
        stage: Some(stage),
        addons_dir: ctx.addons_dir,
        profile_id: &project.metadata.profile_id,
        map_palette_idx,
    };
    let chart_rect = reserve_chart_title_rect(rect, card, bilingual);
    let frames = {
        let session = host.session_mut().ok_or_else(|| Fault::from("this host keeps no engine session, so the chart cannot be drawn".to_string()))?;
        match (&data, &sheet) {
            (Some(data), _) => crate::chart::draw(session, spread, chart_rect, data, &opts)?,
            (None, Some(sheet)) => match crate::chart::draw_sheet_for_card(session, spread, chart_rect, sheet, &opts) {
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

pub(crate) fn resolve_geojson_for_project(
    raw: &str,
    stage: Option<&StagedProject>,
    profile_id: &str,
    addons_dir: Option<&Path>,
) -> Option<String> {
    let id = raw.trim();
    if id.is_empty() {
        return None;
    }
    if let Some(stage) = stage {
        for candidate in [id.to_string(), format!("assets/{id}")] {
            let path = stage.path(&candidate);
            if path.is_file() {
                return Some(path.to_string_lossy().into_owned());
            }
        }
    }
    pubgen_core::addons::resolve_addon_geojson(addons_dir, profile_id, id).map(|p| p.to_string_lossy().into_owned())
}

/// Points a map payload's `map_geojson_id` at the staged copy or installed add-on map path.
fn stage_geojson(data: &mut ChartData, stage: &StagedProject, profile_id: &str, addons_dir: Option<&Path>) {
    let Some(id) = data.map_geojson_id.as_deref().map(str::trim).filter(|id| !id.is_empty()) else { return };
    if let Some(resolved) = resolve_geojson_for_project(id, Some(stage), profile_id, addons_dir) {
        data.map_geojson_id = Some(resolved);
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
    } else if let Some(raw_csv) = card.settings.get("chart_raw_data").and_then(Value::as_str).filter(|s| !s.trim().is_empty())
        && (card.source.as_deref().map(str::trim).unwrap_or("").is_empty() || !raw_csv.contains("Pertanian,Industri,Jasa"))
    {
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

pub(crate) fn next_object_rect_pub(host: &mut dyn CompileHost, scope: CardScope, min_needed_h: f64) -> Result<(usize, [f64; 4]), String> {
    next_object_rect(host, scope, min_needed_h)
}

fn next_object_rect(host: &mut dyn CompileHost, scope: CardScope, min_needed_h: f64) -> Result<(usize, [f64; 4]), String> {
    let (spread, margin_rect) = page_rect(host, true)?;
    if scope != CardScope::NewObject {
        return Ok((spread, margin_rect));
    }
    let used_bottom = host.doc().and_then(|d| {
        let (_, _, page) = d.doc.pages().last()?;
        let sp = d.doc.spreads.get(spread)?;
        let (px0, px1) = (page.x, page.x + page.width);
        let max_y = sp
            .items
            .iter()
            .filter_map(|it| {
                let b = it.bounds();
                let cx = (b.x0 + b.x1) * 0.5;
                (cx >= px0 && cx <= px1 && b.y1 > margin_rect[1]).then_some(b.y1)
            })
            .fold(f64::NEG_INFINITY, f64::max);
        (max_y > margin_rect[1]).then_some(max_y)
    });
    let Some(used_y1) = used_bottom else {
        return Ok((spread, margin_rect));
    };
    let next_y0 = used_y1 + 12.0;
    if margin_rect[3] - next_y0 < min_needed_h.max(36.0) {
        run(host, "layout.pages.insert", json!({"count": 1, "parent": "A"}))?;
        return page_rect(host, true);
    }
    Ok((spread, [margin_rect[0], next_y0, margin_rect[2], margin_rect[3]]))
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

fn resolve_divider_template(
    metadata: &PublicationMetadata,
    card: &PublicationCard,
    addons_dir: Option<&Path>,
    stage: &StagedProject,
) -> Option<PathBuf> {
    let addon_dividers = pubgen_core::addons::find_installed_addon(addons_dir, &metadata.profile_id)
        .map(|a| a.list_divider_templates())
        .filter(|list| !list.is_empty())
        .unwrap_or_else(|| stage.list_addon_divider_templates());

    let raw = card.settings.get("template").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    if let Some(r) = raw {
        let lower = r.to_ascii_lowercase();
        if let Some((_, p)) = addon_dividers.iter().find(|(stem, path)| {
            let sl = stem.to_ascii_lowercase();
            let pl = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
            sl == lower || pl == lower
        }) {
            return Some(p.clone());
        }
        let rel = if lower.contains("batik") || lower.contains("002") {
            "assets/templates/dividers/002_batik_infographic.designcraft"
        } else if lower.contains("simple") || lower.contains("001") {
            "assets/templates/dividers/001_simple_chapter.designcraft"
        } else if lower.ends_with(".designcraft") {
            r
        } else {
            "assets/templates/dividers/001_simple_chapter.designcraft"
        };
        return crate::cover::resolve_template_path_with_stage(rel, addons_dir, Some(stage));
    }
    if let Some((_, first_div)) = addon_dividers.first() {
        return Some(first_div.clone());
    }
    if metadata.profile_id == "bps_dda" {
        return crate::cover::resolve_template_path_with_stage("assets/templates/dividers/001_simple_chapter.designcraft", addons_dir, Some(stage));
    }
    None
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
    split_chapter_title_with_prefix(title, "Bab")
}

fn split_chapter_title_with_prefix(title: &str, default_prefix: &str) -> (String, String, String) {
    let parts: Vec<&str> = title.split_whitespace().collect();
    if parts.len() >= 3 && parts[1].chars().all(|c| c.is_ascii_digit() || c == '.') {
        return (parts[0].to_string(), parts[1].to_string(), parts[2..].join(" "));
    }
    if parts.len() >= 2 && parts[0].chars().all(|c| c.is_ascii_digit() || c == '.') {
        let pref = if default_prefix.trim().is_empty() { "Bab" } else { default_prefix.trim() };
        return (pref.to_string(), parts[0].to_string(), parts[1..].join(" "));
    }
    (String::new(), String::new(), title.trim().to_string())
}

fn divider(
    host: &mut dyn CompileHost,
    metadata: &PublicationMetadata,
    stage: &StagedProject,
    card: &PublicationCard,
    addons_dir: Option<&Path>,
    chapter_prefix: &str,
) -> Result<(), String> {
    ensure_style(host, "Heading 1", 24.0)?;
    let (spread, rect) = page_rect(host, true)?;
    if let Some(tpl_path) = resolve_divider_template(metadata, card, addons_dir, stage) {
        let (first_word, chapter_num, chapter_title) = split_chapter_title_with_prefix(&card.title, chapter_prefix);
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
            let (first_word, ch_num, ch_title) = split_chapter_title(&card.title);
            let (_, _, en_body) = split_chapter_title(en);
            let left = if !first_word.is_empty() && !ch_num.is_empty() {
                format!("{} {ch_num} {ch_title}", first_word.to_ascii_uppercase())
            } else {
                card.title.trim().to_string()
            };
            let right = if en_body.is_empty() { en.to_string() } else { en_body };
            format!("{left} / {right}")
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

fn roman_to_u64(s: &str) -> Option<u64> {
    let val = |c: char| -> Option<u64> {
        match c {
            'i' | 'I' => Some(1),
            'v' | 'V' => Some(5),
            'x' | 'X' => Some(10),
            'l' | 'L' => Some(50),
            'c' | 'C' => Some(100),
            'd' | 'D' => Some(500),
            'm' | 'M' => Some(1000),
            _ => None,
        }
    };
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let vals: Vec<u64> = t.chars().map(val).collect::<Option<Vec<_>>>()?;
    let mut total = 0u64;
    for (i, &v) in vals.iter().enumerate() {
        if vals.get(i + 1).is_some_and(|&next| next > v) {
            total = total.saturating_sub(v);
        } else {
            total += v;
        }
    }
    Some(total)
}

fn toc_page_sort_key(label: &str) -> Option<(u8, u64)> {
    let t = label.trim();
    if let Ok(n) = t.parse::<u64>() {
        Some((1, n))
    } else {
        roman_to_u64(t).map(|r| (0, r))
    }
}

fn format_paragraph_toc_story(
    story: &mut designcraft_doc::Story,
    toc_page_label: &str,
    title: &str,
    width: f64,
    bilingual: bool,
    include_self: bool,
) {
    let old_ranges = story.para_ranges();
    let mut raw_entries: Vec<(usize, String, Option<String>)> = Vec::with_capacity(old_ranges.len());
    let mut header_line = String::new();
    for (pi, r) in old_ranges.into_iter().enumerate() {
        let raw_para = story.text[r].trim_end_matches('\r').to_string();
        if pi == 0 {
            header_line = raw_para;
            continue;
        }
        let st_name = story.paras.get(pi).map(|p| p.style.as_str()).unwrap_or("");
        let level = st_name.strip_prefix("TOC Level ").and_then(|s| s.parse::<usize>().ok()).unwrap_or(1);
        let (left_raw, page_part) = match raw_para.split_once('\t') {
            Some((l, p)) => (l.trim().replace('\u{2028}', " "), Some(p.trim().to_string())),
            None => (raw_para.trim().replace('\u{2028}', " "), None),
        };
        raw_entries.push((level, left_raw, page_part));
    }
    if bilingual {
        // Realign level-2 cross-page skew where EN(k) stayed at bottom of page p while ID(k) moved to page p+1
        // and wrongly paired with EN(k+1), leaving ID(k+1) unpaired.
        let mut repaired: Vec<(usize, String, Option<String>)> = Vec::with_capacity(raw_entries.len());
        let mut i = 0;
        while i < raw_entries.len() {
            if i + 2 < raw_entries.len()
                && raw_entries[i].0 > 1
                && raw_entries[i + 1].0 > 1
                && raw_entries[i + 2].0 > 1
                && !raw_entries[i].1.contains(" / ")
                && !raw_entries[i + 2].1.contains(" / ")
                && let Some((b_id, b_en)) = raw_entries[i + 1].1.split_once(" / ")
            {
                let a_en = &raw_entries[i].1;
                let c_id = &raw_entries[i + 2].1;
                repaired.push((raw_entries[i + 1].0, format!("{b_id} / {a_en}"), raw_entries[i + 1].2.clone()));
                repaired.push((raw_entries[i + 2].0, format!("{c_id} / {b_en}"), raw_entries[i + 2].2.clone()));
                i += 3;
                continue;
            }
            repaired.push(raw_entries[i].clone());
            i += 1;
        }
        raw_entries = repaired;
    }

    let mut new_lines: Vec<String> = Vec::with_capacity(raw_entries.len() + 2);
    let mut para_levels: Vec<usize> = Vec::with_capacity(raw_entries.len() + 2);
    new_lines.push(header_line);
    para_levels.push(0);
    let mut inserted_self = false;
    let self_title = title.trim();
    let self_key = toc_page_sort_key(toc_page_label);

    for (level, clean_title, page_part) in raw_entries {
        let base_indent = if level > 1 { 24.0 } else { 0.0 };
        if include_self && !inserted_self && clean_title.eq_ignore_ascii_case(self_title) {
            inserted_self = true;
        }
        if include_self && !inserted_self {
            let entry_key = page_part.as_deref().and_then(toc_page_sort_key);
            if let (Some(sk), Some(ek)) = (self_key, entry_key)
                && ek > sk
            {
                new_lines.push(format!("{self_title}\t{toc_page_label}"));
                para_levels.push(1);
                inserted_self = true;
            }
        }
        let wrapped_title = if let Some(ref p_str) = page_part {
            let page_w = p_str.chars().count() as f64 * 5.0;
            let max_w = (width - base_indent - page_w - 48.0).max(80.0);
            wrap_paragraph_toc_title(clean_title.trim(), max_w)
        } else {
            clean_title
        };
        let new_line = match page_part {
            Some(p_str) => format!("{wrapped_title}\t{p_str}"),
            None => wrapped_title,
        };
        new_lines.push(new_line);
        para_levels.push(level);
    }
    if include_self && !inserted_self {
        let pos = 1.min(new_lines.len());
        new_lines.insert(pos, format!("{self_title}\t{toc_page_label}"));
        para_levels.insert(pos, 1);
    }
    let full_text = new_lines.join("\n");
    let len = story.len();
    story.replace(0..len, &full_text);
    for (pi, r) in story.para_ranges().into_iter().enumerate() {
        if pi == 0 {
            story.format_paras(r.clone(), |p| {
                p.para.align = Some(designcraft_doc::Align::Center);
                p.para.space_after = Some(8.0);
            });
            story.format_chars(r, |f| {
                f.over.size = Some(14.0);
                f.over.font_style = Some("Bold".into());
            });
            continue;
        }
        let lvl = para_levels.get(pi).copied().unwrap_or(1);
        let indent = if lvl > 1 { 24.0 } else { 0.0 };
        story.format_chars(r.clone(), |f| {
            f.over.size = Some(10.0);
            f.over.font_style = None;
        });
        if bilingual {
            let p_str = story.text[r.clone()].to_string();
            let title_end = p_str.find('\t').unwrap_or(p_str.len());
            let title_part = &p_str[..title_end];
            let en_rel = if let Some(slash_idx) = title_part.find(" / ") {
                Some(slash_idx + 3)
            } else if let Some(slash_idx) = title_part.find(" /") {
                let mut rel = slash_idx + 2;
                for c in title_part[rel..].chars() {
                    if c.is_whitespace() || c == '\u{2028}' {
                        rel += c.len_utf8();
                    } else {
                        break;
                    }
                }
                Some(rel)
            } else {
                None
            };
            if let Some(rel) = en_rel
                && r.start + rel < r.start + title_end
            {
                story.format_chars(r.start + rel..r.start + title_end, |f| f.over.font_style = Some("Italic".into()));
            }
        }
        story.format_paras(r, |p| {
            p.para.left_indent = Some(indent);
            p.para.first_line_indent = Some(0.0);
            p.para.space_before = Some(if lvl > 1 { 1.5 } else { 2.5 });
            p.para.space_after = Some(2.0);
            p.para.keep_lines_together = Some(true);
            p.para.keep_all_lines = Some(true);
            p.para.tabs = Some(vec![designcraft_doc::TabStop {
                position: (width - 2.0).max(100.0),
                align: designcraft_doc::TabAlign::Right,
                leader: ". ".to_string(),
                align_on: String::new(),
            }]);
        });
    }
}

fn wrap_paragraph_toc_title(clean_title: &str, max_line_w: f64) -> String {
    let est = |s: &str| s.chars().count() as f64 * 5.0;
    let raw_words: Vec<&str> = clean_title.split_whitespace().collect();
    if raw_words.len() <= 1 || est(clean_title) <= max_line_w {
        return clean_title.to_string();
    }
    let mut words: Vec<String> = Vec::new();
    for w in raw_words {
        if w == "/" && !words.is_empty() {
            if let Some(prev) = words.last_mut() {
                prev.push_str(" /");
            }
        } else {
            words.push(w.to_string());
        }
    }
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in words {
        let cand = if cur.is_empty() { word.clone() } else { format!("{cur} {word}") };
        if est(&cand) <= max_line_w || cur.is_empty() {
            cur = cand;
        } else {
            lines.push(cur);
            cur = word;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines.join("\u{2028}")
}

fn toc(
    host: &mut dyn CompileHost,
    project: &OpenedProject,
    nomenclature: &pubgen_core::profiles::ProfileNomenclature,
    card: &PublicationCard,
    page: usize,
    add_cont_headers: bool,
) -> Result<usize, String> {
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
    let title = if card.title.trim().is_empty() {
        let fallback = if is_table_toc {
            &nomenclature.list_tables_title
        } else if is_chart_toc {
            &nomenclature.list_charts_title
        } else {
            &nomenclature.toc_title
        };
        if fallback.trim().is_empty() {
            "Daftar Isi".to_string()
        } else {
            fallback.trim().to_string()
        }
    } else {
        card.title.clone()
    };
    let bilingual = project.metadata.language == Language::IdEn;
    let include_self = card.settings.get("toc_include_self").and_then(Value::as_bool).unwrap_or(false);
    let toc_params = if is_table_toc {
        json!({"styles": ["Table Title"], "title": title, "pageNumbers": true, "page": page})
    } else if is_chart_toc {
        json!({"styles": ["Figure Title"], "title": title, "pageNumbers": true, "page": page})
    } else {
        json!({
            "entries": [
                {"style": "Heading 1", "level": 1, "entryStyle": "TOC Level 1", "pageNumber": "after", "separator": "\t", "pairColumns": bilingual},
                {"style": "Heading 2", "level": 2, "entryStyle": "TOC Level 2", "pageNumber": "after", "separator": "\t", "pairColumns": bilingual},
            ],
            "title": title,
            "pageNumbers": true,
            "page": page
        })
    };
    let pages_before = page_count(host);
    let res = run(host, "toc.generate", toc_params)?;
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
                    let toc_page_label = doc.page_name(page.saturating_sub(1));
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
                                        let tab_count = story.text[r.clone()].split('\t').count();
                                        let is_chap_hdr = is_chart_toc && tab_count == 2;
                                        let has_num_col = is_chap_hdr || tab_count >= 3;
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
                                            let indent = if has_num_col { 52.0 } else { 0.0 };
                                            p.para.left_indent = Some(indent);
                                            p.para.first_line_indent = Some(-indent);
                                            p.para.space_after = Some(4.0);
                                            let mut tabs = Vec::new();
                                            if has_num_col {
                                                tabs.push(designcraft_doc::TabStop {
                                                    position: 52.0,
                                                    align: designcraft_doc::TabAlign::Left,
                                                    leader: String::new(),
                                                    align_on: String::new(),
                                                });
                                            }
                                            tabs.push(designcraft_doc::TabStop {
                                                position: (width - 2.0).max(100.0),
                                                align: designcraft_doc::TabAlign::Right,
                                                leader: ".".to_string(),
                                                align_on: String::new(),
                                            });
                                            p.para.tabs = Some(tabs);
                                        });
                                    }
                                }
                            }
                        } else {
                            format_paragraph_toc_story(story, &toc_page_label, &title, width, bilingual, include_self);
                        }
                        story.rev += 1;
                    }
                    Ok(Value::Null)
                })
                .map_err(|e| format!("toc.style: {e}"))?;
        }
        run(host, "text.autoflow", json!({"story": sid, "insert": true}))?;
    }
    // Add continuation headers on overflow pages:
    // - Daftar Tabel / Daftar Gambar: repeating column header ("Tabel\tHalaman / Table\tPage")
    // - Daftar Isi: "Daftar Isi (Lanjutan)"
    if add_cont_headers && let Some(sid) = res.get("story").and_then(Value::as_u64) {
        let is_column_toc = is_table_toc || is_chart_toc;
        let (hdr_text, hdr_h) = if is_column_toc {
            let (col_id, col_en) = if is_table_toc { ("Tabel", "Table") } else { ("Gambar", "Figure") };
            let text = if bilingual {
                format!("{col_id}\tHalaman\n{col_en}\tPage")
            } else {
                format!("{col_id}\tHalaman")
            };
            (text, if bilingual { 28.0 } else { 16.0 })
        } else {
            let cont_suffix = if title.to_ascii_lowercase().contains("daftar") { "(Lanjutan)" } else { "(Continued)" };
            (format!("{title} {cont_suffix}"), 22.0)
        };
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
                                    if is_column_toc {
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
                                    } else {
                                        story.format_chars(r, |f| {
                                            f.over.size = Some(13.0);
                                            f.over.font_style = Some("Bold".into());
                                        });
                                    }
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

fn emit_chapter_heading_block(host: &mut dyn CompileHost, card: &PublicationCard) -> Result<[f64; 4], String> {
    let (spread, mut rect) = page_rect(host, true)?;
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
            let hdr_h = (hdr_lines.len() as f64 * 26.0 + 16.0).min(120.0);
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
                )?;
                if let Some(sid) = hres.get("story").and_then(Value::as_u64)
                    && let Some(session) = host.session_mut()
                {
                    let has_en = en_line.is_some();
                    session
                        .edit(|doc, _| {
                            let div_font = resolve_available_font(doc.font_scope, "Arial");
                            if let Some(story) = doc.story_mut(designcraft_doc::StoryId(sid)) {
                                let ranges = story.para_ranges();
                                let total_paras = ranges.len();
                                for (pi, r) in ranges.into_iter().enumerate() {
                                    let is_en_para = has_en && pi + 1 == total_paras;
                                    story.format_paras(r.clone(), |p| p.para.space_after = Some(4.0));
                                    story.format_chars(r, |f| {
                                        f.over.font_family = Some(div_font.clone());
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
                        .map_err(|e| format!("narrative.heading: {e}"))?;
                }
                rect[1] += hdr_h + 8.0;
            }
        }
    }
    Ok(rect)
}

fn apply_fragment_para_styles(
    host: &mut dyn CompileHost,
    project: &OpenedProject,
    sid: Option<u64>,
    card_id: &str,
    is_en: bool,
) -> Result<(), String> {
    let Some(sid) = sid else { return Ok(()) };
    if is_en && (card_id.eq_ignore_ascii_case("G01") || card_id.eq_ignore_ascii_case("G02")) {
        return Ok(());
    }
    let en_key = format!("{card_id}_en");
    let exact_en_frag = is_en.then(|| project.content.get_fragment(&en_key).ok().flatten()).flatten();
    let frag = if is_en {
        exact_en_frag.clone().or_else(|| project.content.get_fragment(card_id).ok().flatten())
    } else {
        project.content.get_fragment(card_id).ok().flatten()
    };
    let Some(frag) = frag else { return Ok(()) };
    let frag_paras: Vec<&str> = frag.story.text.split('\n').collect();
    let headings: Vec<(usize, String, String)> = frag
        .story
        .paras
        .iter()
        .enumerate()
        .filter_map(|(idx, p)| {
            let st = p.style.trim();
            if st.eq_ignore_ascii_case("Heading 1")
                || st.eq_ignore_ascii_case("Heading 2")
                || st.eq_ignore_ascii_case("Heading 3")
            {
                let target_style = if is_en && card_id.eq_ignore_ascii_case("G00") && st.eq_ignore_ascii_case("Heading 1") {
                    "Heading 2".to_string()
                } else {
                    st.to_string()
                };
                let text = frag_paras.get(idx).copied().unwrap_or("").trim().to_string();
                Some((idx, target_style, text))
            } else {
                None
            }
        })
        .collect();
    if headings.is_empty() {
        return Ok(());
    }
    for (_, style_name, _) in &headings {
        let default_size = if style_name.eq_ignore_ascii_case("Heading 1") { 24.0 } else { 18.0 };
        ensure_style(host, style_name, default_size)?;
    }
    let exact_frag = !is_en || exact_en_frag.is_some();
    if let Some(session) = host.session_mut() {
        session
            .edit(|doc, _| {
                if let Some(story) = doc.story_mut(designcraft_doc::StoryId(sid)) {
                    let ranges = story.para_ranges();
                    for (idx, style_name, frag_text) in &headings {
                        let target_pi = if exact_frag && !frag_text.is_empty() {
                            ranges
                                .iter()
                                .position(|r| story.text[r.clone()].trim() == frag_text)
                                .or_else(|| (*idx < ranges.len()).then_some(*idx))
                        } else {
                            (*idx < ranges.len()).then_some(*idx)
                        };
                        if let Some(pi) = target_pi
                            && let Some(r) = ranges.get(pi).cloned()
                        {
                            story.format_chars(r.clone(), |f| {
                                if f.over.size.is_none() {
                                    f.over.size = Some(12.0);
                                }
                            });
                            story.format_paras(r.start..r.start, |f| {
                                f.style = style_name.clone();
                                if style_name.eq_ignore_ascii_case("Heading 2") {
                                    f.para.keep_with_next = Some(2);
                                }
                            });
                        }
                    }
                    story.rev += 1;
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("apply_fragment_para_styles({card_id}): {e}"))?;
    }
    Ok(())
}

fn shrink_story_last_frame(host: &mut dyn CompileHost, sid: u64) -> Result<(), String> {
    let Some(session) = host.session_mut() else {
        return Ok(());
    };
    session
        .edit(|doc, _| {
            let cs = designcraft_compose::compose_story(doc, designcraft_doc::StoryId(sid), &Default::default());
            let Some(last_fid) = doc.story(designcraft_doc::StoryId(sid)).and_then(|s| s.frames.last().copied()) else {
                return Ok(Value::Null);
            };
            let Some(last_cs) = cs.frames.last() else {
                return Ok(Value::Null);
            };
            let content_h = last_cs.content_height;
            if let Some(it) = doc.item_mut(last_fid) {
                let b = it.bounds();
                let new_y1 = (b.y0 + content_h + 4.0).max(b.y0 + 18.0).min(b.y1);
                it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(b.x0, b.y0, b.x1, new_y1));
            }
            Ok(Value::Null)
        })
        .map_err(|e| format!("narrative.fit: {e}"))?;
    Ok(())
}

fn story_columns(addon_ext: Option<&AddonProfileExtensions>) -> u8 {
    addon_ext
        .and_then(|e| e.paragraph_layout.as_ref())
        .map(|pl| pl.columns.clamp(1, 2))
        .unwrap_or(1)
}

fn apply_story_columns(host: &mut dyn CompileHost, sid: Option<u64>, columns: u8) -> Result<(), String> {
    if columns <= 1 {
        return Ok(());
    }
    let Some(sid) = sid else { return Ok(()) };
    let frame_ids: Vec<u64> = host
        .doc()
        .and_then(|d| d.doc.story(designcraft_doc::StoryId(sid)))
        .map(|s| s.frames.iter().map(|fid| fid.0).collect())
        .unwrap_or_default();
    if frame_ids.is_empty() {
        return Ok(());
    }
    run(host, "object.textFrameOptions", json!({"ids": frame_ids, "columns": columns, "gutter": 12.0}))?;
    Ok(())
}

fn flow_story_overset(host: &mut dyn CompileHost, sid: Option<u64>, columns: u8, with_parent_a: bool) -> Result<(), String> {
    for _ in 0..16 {
        let overset = host.doc().is_some_and(|d| {
            sid.is_some_and(|id| {
                designcraft_compose::compose_story(&d.doc, designcraft_doc::StoryId(id), &Default::default())
                    .overset_at
                    .is_some()
            })
        });
        if !overset {
            break;
        }
        let insert_params = if with_parent_a { json!({"count": 1, "parent": "A"}) } else { json!({"count": 1}) };
        run(host, "layout.pages.insert", insert_params)?;
        let (ns, nr) = page_rect(host, true)?;
        if let Some(id) = sid {
            let f_res = run(host, "frame.create", json!({"spread": {"kind": "doc", "index": ns}, "rect": nr, "content": "text", "caret": false}))?;
            if let Some(new_fid) = f_res.get("id").and_then(Value::as_u64)
                && let Some(session) = host.session_mut()
            {
                let _ = session.edit(|doc, _| {
                    if let Some(last_fid) = doc.story(designcraft_doc::StoryId(id)).and_then(|s| s.frames.last().copied()) {
                        let _ = doc.thread(last_fid, designcraft_doc::ItemId(new_fid));
                    }
                    Ok(Value::Null)
                });
                if columns > 1 {
                    run(host, "object.textFrameOptions", json!({"ids": [new_fid], "columns": columns, "gutter": 12.0}))?;
                }
            }
        }
    }
    Ok(())
}

fn place_flowing_narrative(
    host: &mut dyn CompileHost,
    project: &OpenedProject,
    card: &PublicationCard,
    bytes: &[u8],
    name: &str,
    addon_ext: Option<&AddonProfileExtensions>,
    h2_counter: &mut usize,
) -> Result<(), String> {
    let (_spread, rect) = next_object_rect(host, card.scope, 48.0)?;
    let sid = place_bytes_in_rect_returning_story(host, bytes, name, rect, false)?;
    apply_fragment_para_styles(host, project, sid, &card.id, false)?;
    apply_addon_narrative_typography(host, sid, addon_ext, h2_counter)?;
    let cols = story_columns(addon_ext);
    apply_story_columns(host, sid, cols)?;
    flow_story_overset(host, sid, cols, true)?;
    if let Some(id) = sid {
        shrink_story_last_frame(host, id)?;
    }
    clear_selection(host)
}

fn place_single_chapter_narrative(
    host: &mut dyn CompileHost,
    project: &OpenedProject,
    card: &PublicationCard,
    bytes: &[u8],
    name: &str,
    addon_ext: Option<&AddonProfileExtensions>,
    h2_counter: &mut usize,
) -> Result<(), String> {
    let rect = emit_chapter_heading_block(host, card)?;
    let id_sid = place_bytes_in_rect_returning_story(host, bytes, name, rect, false)?;
    apply_fragment_para_styles(host, project, id_sid, &card.id, false)?;
    if !project.metadata.profile_id.eq_ignore_ascii_case("bps_dda") {
        apply_addon_narrative_typography(host, id_sid, addon_ext, h2_counter)?;
    }
    let cols = story_columns(addon_ext);
    apply_story_columns(host, id_sid, cols)?;
    flow_story_overset(host, id_sid, cols, false)?;
    clear_selection(host)
}

fn place_bilingual_chapter_narrative(
    host: &mut dyn CompileHost,
    project: &OpenedProject,
    card: &PublicationCard,
    id_doc: (&[u8], &str),
    en_doc: (&[u8], &str),
    addon_ext: Option<&AddonProfileExtensions>,
    h2_counter: &mut usize,
) -> Result<(), String> {
    let (id_bytes, id_name) = id_doc;
    let (en_bytes, en_name) = en_doc;
    let rect = emit_chapter_heading_block(host, card)?;
    let mid = (rect[0] + rect[2]) * 0.5;
    let left_rect = [rect[0], rect[1], (mid - 6.0).max(rect[0] + 40.0), rect[3]];
    let right_rect = [(mid + 6.0).min(rect[2] - 40.0), rect[1], rect[2], rect[3]];
    let id_sid = place_bytes_in_rect_returning_story(host, id_bytes, id_name, left_rect, false)?;
    apply_fragment_para_styles(host, project, id_sid, &card.id, false)?;
    let en_sid = place_bytes_in_rect_returning_story(host, en_bytes, en_name, right_rect, true)?;
    apply_fragment_para_styles(host, project, en_sid, &card.id, true)?;
    if !project.metadata.profile_id.eq_ignore_ascii_case("bps_dda") {
        apply_addon_narrative_typography(host, id_sid, addon_ext, h2_counter)?;
        apply_addon_narrative_typography(host, en_sid, addon_ext, h2_counter)?;
    }

    for _ in 0..16 {
        let (id_over, en_over) = host
            .doc()
            .map(|d| {
                let id_o = id_sid.is_some_and(|sid| {
                    designcraft_compose::compose_story(&d.doc, designcraft_doc::StoryId(sid), &Default::default())
                        .overset_at
                        .is_some()
                });
                let en_o = en_sid.is_some_and(|sid| {
                    designcraft_compose::compose_story(&d.doc, designcraft_doc::StoryId(sid), &Default::default())
                        .overset_at
                        .is_some()
                });
                (id_o, en_o)
            })
            .unwrap_or((false, false));
        if !id_over && !en_over {
            break;
        }
        run(host, "layout.pages.insert", json!({"count": 1}))?;
        let (ns, nr) = page_rect(host, true)?;
        let nmid = (nr[0] + nr[2]) * 0.5;
        let nl = [nr[0], nr[1], (nmid - 6.0).max(nr[0] + 40.0), nr[3]];
        let nrt = [(nmid + 6.0).min(nr[2] - 40.0), nr[1], nr[2], nr[3]];
        if id_over && let Some(sid) = id_sid {
            let f_res = run(host, "frame.create", json!({"spread": {"kind": "doc", "index": ns}, "rect": nl, "content": "text", "caret": false}))?;
            if let Some(new_fid) = f_res.get("id").and_then(Value::as_u64)
                && let Some(session) = host.session_mut()
            {
                let _ = session.edit(|doc, _| {
                    if let Some(last_fid) = doc.story(designcraft_doc::StoryId(sid)).and_then(|s| s.frames.last().copied()) {
                        let _ = doc.thread(last_fid, designcraft_doc::ItemId(new_fid));
                    }
                    Ok(Value::Null)
                });
            }
        }
        if en_over && let Some(sid) = en_sid {
            let f_res = run(host, "frame.create", json!({"spread": {"kind": "doc", "index": ns}, "rect": nrt, "content": "text", "caret": false}))?;
            if let Some(new_fid) = f_res.get("id").and_then(Value::as_u64)
                && let Some(session) = host.session_mut()
            {
                let _ = session.edit(|doc, _| {
                    if let Some(last_fid) = doc.story(designcraft_doc::StoryId(sid)).and_then(|s| s.frames.last().copied()) {
                        let _ = doc.thread(last_fid, designcraft_doc::ItemId(new_fid));
                    }
                    Ok(Value::Null)
                });
            }
        }
    }
    clear_selection(host)
}

fn narrative_en_bytes(project: &OpenedProject, stage: &StagedProject, card: &PublicationCard, id_bytes: &[u8]) -> Option<(Vec<u8>, String)> {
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
    if let Ok(Some(frag_en)) = project.content.get_fragment(&format!("{}_en", card.id)) {
        return Some((pubgen_core::fragment_to_rtf(&frag_en), format!("{}_en.rtf", card.id)));
    }
    // Synthesize English RTF from the Indonesian RTF + container TranslationMemory only for review chapters
    // (`RXX`), where EN is missing. Front-matter sheets (`AXX`, `GXX`) already carry inline bilingual text on one page.
    let is_review_chapter = card
        .id
        .trim()
        .strip_prefix(['R', 'r'])
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()));
    if !is_review_chapter {
        return None;
    }
    if let Ok(mut frag) = pubgen_core::import_rtf_to_fragment(&card.id, id_bytes) {
        let ranges = frag.story.para_ranges();
        let mut translated_any = false;
        for r in ranges.into_iter().rev() {
            let orig = frag.story.text[r.clone()].trim().to_string();
            if orig.is_empty() {
                continue;
            }
            let replacement = if orig.eq_ignore_ascii_case("ulasan") {
                translated_any = true;
                Some("OVERVIEW".to_string())
            } else if let Some(entry) = project.tm.lookup(&orig)
                && !entry.target.trim().is_empty()
                && entry.target.trim() != orig
            {
                translated_any = true;
                Some(entry.target.trim().to_string())
            } else {
                None
            };
            if let Some(rep) = replacement {
                frag.story.replace(r, &rep);
            }
        }
        if translated_any {
            return Some((pubgen_core::fragment_to_rtf(&frag), format!("{}_en.rtf", card.id)));
        }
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

fn place_b01_page(host: &mut dyn CompileHost, stage: &StagedProject, bytes: &[u8], name: &str, heading: &str) -> Result<(), String> {
    let (spread, rect) = page_rect(host, true)?;
    let w = rect[2] - rect[0];

    // 1. Centered heading ("KATA PENGANTAR" / "PREFACE") at the top.
    let hres = run(
        host,
        "frame.create",
        json!({
            "spread": {"kind": "doc", "index": spread},
            "rect": [rect[0], rect[1], rect[2], rect[1] + 28.0],
            "content": "text",
            "text": heading,
            "caret": false,
        }),
    )?;
    if let Some(sid) = hres.get("story").and_then(Value::as_u64)
        && let Some(session) = host.session_mut()
    {
        let _ = session.edit(|doc, _| {
            let hdr_font = resolve_available_font(doc.font_scope, "Arial");
            if let Some(story) = doc.story_mut(designcraft_doc::StoryId(sid)) {
                let len = story.text.len();
                if !heading.eq_ignore_ascii_case("PREFACE") {
                    story.format_paras(0..len, |p| p.style = "Heading 1".into());
                }
                story.format_paras(0..len, |p| p.para.align = Some(designcraft_doc::Align::Center));
                story.format_chars(0..len, |f| {
                    f.over.font_family = Some(hdr_font.clone());
                    f.over.size = Some(12.0);
                    if heading.eq_ignore_ascii_case("PREFACE") {
                        f.over.font_style = Some("Italic".into());
                    }
                });
                story.rev += 1;
            }
            Ok(Value::Null)
        });
    }

    // 2. Portrait on the middle-left with boundingBox text wrap so the body text wraps around it.
    let body_top = rect[1] + 36.0;
    for cand in ["assets/B01_pict1.jpg", "B01_pict1.jpg"] {
        let p = stage.path(cand);
        if p.is_file() {
            if let Ok(pres) = run(
                host,
                "file.place",
                json!({
                    "path": p.to_string_lossy(),
                    "spread": spread,
                    "x": rect[0],
                    "y": body_top + 215.0,
                    "width": 145.0,
                }),
            ) && let Some(fid) = pres.get("id").and_then(Value::as_u64)
            {
                let _ = run(host, "object.textWrap", json!({"ids": [fid], "mode": "boundingBox", "offset": 12.0}));
            }
            break;
        }
    }

    // 3. Place the body RTF below the heading (wrapping around the portrait).
    let is_en = heading.eq_ignore_ascii_case("PREFACE");
    let body_sid =
        place_bytes_in_rect_returning_story(host, bytes, name, [rect[0], body_top, rect[2], rect[3]], is_en)?;

    // 3. Center the signature block paragraphs to the right of the portrait (`left_indent = 157pt`)
    // and measure exact bounds of the preceding office line and signer name line so B01_pict2.png sits centered between them.
    let mut sig_anchor: Option<(f64, f64, f64)> = None;
    if let Some(sid) = body_sid
        && let Some(session) = host.session_mut()
    {
        let _ = session.edit(|doc, _| {
            if let Some(story) = doc.story_mut(designcraft_doc::StoryId(sid)) {
                let ranges = story.para_ranges();
                let mut in_sig = false;
                for r in ranges {
                    let line = story.text[r.clone()].trim().to_ascii_lowercase();
                    if line.starts_with("karawang,") || line.starts_with("kepala bps") || line.starts_with("head of") {
                        in_sig = true;
                    }
                    if in_sig {
                        story.format_paras(r, |p| {
                            p.para.left_indent = Some(157.0);
                            p.para.first_line_indent = Some(0.0);
                            p.para.align = Some(designcraft_doc::Align::Center);
                        });
                    }
                }
                story.rev += 1;
            }
            if let Some(story) = doc.story(designcraft_doc::StoryId(sid)) {
                let composed = designcraft_compose::compose_story(doc, designcraft_doc::StoryId(sid), &Default::default());
                if let Some(ft) = composed.frames.first() {
                    let non_empty: Vec<&designcraft_compose::Line> = ft
                        .lines
                        .iter()
                        .filter(|l| {
                            !l.glyphs.is_empty()
                                && !story.text.get(l.range.clone()).unwrap_or("").trim().is_empty()
                        })
                        .collect();
                    let name_pos = non_empty
                        .iter()
                        .rposition(|l| {
                            let t = story.text.get(l.range.clone()).unwrap_or("").to_ascii_lowercase();
                            t.contains("setiadi") || t.contains("gunawan")
                        })
                        .or_else(|| non_empty.len().checked_sub(1));
                    if let Some(idx) = name_pos
                        && let Some(item) = doc.item(ft.frame)
                    {
                        let xf = item.xf;
                        let name_line = non_empty[idx];
                        let name_x0 = name_line.glyphs.first().map(|g| g.x).unwrap_or(name_line.x0);
                        let name_center = xf * designcraft_geom::Point::new(
                            (name_x0 + name_line.end_x) * 0.5,
                            name_line.baseline - name_line.ascent,
                        );
                        let prev_bottom = non_empty[..idx]
                            .iter()
                            .rev()
                            .find(|l| l.baseline + 8.0 < name_line.baseline)
                            .map(|l| (xf * designcraft_geom::Point::new(0.0, l.baseline + l.descent)).y)
                            .unwrap_or(body_top + 320.0);
                        sig_anchor = Some((name_center.x, prev_bottom, name_center.y));
                    }
                }
            }
            Ok(Value::Null)
        });
    }

    // 4. Signature centered right between "Kabupaten Karawang" / office line and signer name on both ID and EN pages.
    let (center_x, prev_bottom, name_top) =
        sig_anchor.unwrap_or((rect[0] + 157.0 + (w - 157.0) * 0.5, body_top + 320.0, body_top + 372.0));
    for cand in ["assets/B01_pict2.png", "B01_pict2.png"] {
        let p = stage.path(cand);
        if p.is_file() {
            let aspect = image::image_dimensions(&p)
                .map(|(iw, ih)| ih as f64 / iw.max(1) as f64)
                .unwrap_or(1.0);
            let gap = (name_top - prev_bottom).max(18.0);
            let mut sig_w = 34.0_f64;
            let mut sig_h = sig_w * aspect;
            if sig_h > gap - 4.0 && gap > 18.0 {
                sig_h = gap - 4.0;
                sig_w = sig_h / aspect.max(0.1);
            }
            let sig_x = center_x - sig_w * 0.5;
            let sig_y = prev_bottom + ((gap - sig_h) * 0.5).max(0.0);
            let _ = run(
                host,
                "file.place",
                json!({
                    "path": p.to_string_lossy(),
                    "spread": spread,
                    "x": sig_x,
                    "y": sig_y,
                    "width": sig_w,
                }),
            );
            break;
        }
    }
    clear_selection(host)
}

fn place_bytes(host: &mut dyn CompileHost, bytes: &[u8], name: &str, autoflow: bool) -> Result<(), String> {
    let _ = place_bytes_returning_story(host, bytes, name, autoflow)?;
    Ok(())
}

fn place_bytes_returning_story(host: &mut dyn CompileHost, bytes: &[u8], name: &str, autoflow: bool) -> Result<Option<u64>, String> {
    clear_selection(host)?;
    let page = page_count(host).max(1);
    let res = run(host, "file.place", json!({"base64": base64_encode(bytes), "name": name, "autoflow": autoflow, "page": page}))?;
    let sid = res.get("story").and_then(Value::as_u64);
    clear_selection(host)?;
    Ok(sid)
}

fn place_bytes_in_rect_returning_story(
    host: &mut dyn CompileHost,
    bytes: &[u8],
    name: &str,
    rect: [f64; 4],
    italic: bool,
) -> Result<Option<u64>, String> {
    clear_selection(host)?;
    let page = page_count(host).max(1);
    let res = run(host, "file.place", json!({"base64": base64_encode(bytes), "name": name, "autoflow": false, "page": page, "rect": rect}))?;
    let sid = res.get("story").and_then(Value::as_u64);
    if italic
        && let Some(sid) = sid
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
    clear_selection(host)?;
    Ok(sid)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AddonParaRole {
    Heading1,
    Heading2,
    Heading3,
    Heading4,
    Body,
}

fn starts_with_numbered_heading(text: &str) -> bool {
    let trimmed = text.trim_start();
    let mut digits = 0usize;
    for ch in trimmed.chars() {
        if ch.is_ascii_digit() {
            digits += 1;
        } else {
            return digits > 0 && ch == '.';
        }
    }
    false
}

pub(crate) fn resolve_available_font(scope: u32, preferred: &str) -> String {
    let trimmed = preferred.trim();
    let db = designcraft_fonts::FontDb::global().scoped(scope);
    if !trimmed.is_empty() && db.has_family(trimmed) {
        return trimmed.to_string();
    }
    for candidate in ["Liberation Sans", "Lato", "Inter", "Source Sans 3"] {
        if db.has_family(candidate) {
            return candidate.to_string();
        }
    }
    designcraft_fonts::DEFAULT_FAMILY.to_string()
}

fn attach_addon_hf_colors(params: &mut Value, themes: &[pubgen_core::addons::AddonThemePreset], default_palette: &str) {
    if let Some(th) = pubgen_core::addons::resolve_theme_preset(themes, default_palette) {
        params["colors"] = json!({
            "primary": th.primary,
            "accent": th.accent,
            "dark": th.dark,
            "ruleColor": th.primary,
            "textColor": th.dark,
        });
    }
}

fn apply_hf_typography(host: &mut dyn CompileHost, hf_spec: &pubgen_core::addons::HeaderFooterSpec) {
    let resolved_font = hf_spec
        .font_family
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|f| resolve_font_for_host(host, f));
    let font_size = hf_spec.font_size_pt.filter(|sz| *sz > 1.0);
    if resolved_font.is_none() && font_size.is_none() {
        return;
    }
    let Some(session) = host.session_mut() else {
        return;
    };
    let _ = session.edit(|doc, _| {
        let Some(parent_idx) = doc.header_footer.as_ref().and_then(|hf| hf.parent).and_then(|pid| doc.parent_index(pid)) else {
            return Ok(Value::Null);
        };
        let story_ids: Vec<designcraft_doc::StoryId> = doc
            .parents
            .get(parent_idx)
            .map(|sp| {
                sp.items
                    .iter()
                    .filter_map(|it| match &it.content {
                        designcraft_doc::Content::Text(tf) => Some(tf.story),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        for sid in story_ids {
            if let Some(story) = doc.story_mut(sid) {
                let len = story.text.len();
                if len == 0 {
                    continue;
                }
                story.format_chars(0..len, |f| {
                    if let Some(ref fam) = resolved_font {
                        f.over.font_family = Some(fam.clone());
                    }
                    if let Some(sz) = font_size {
                        f.over.size = Some(sz);
                    }
                });
                story.rev = story.rev.wrapping_add(1);
            }
        }
        Ok(Value::Null)
    });
}

pub(crate) fn resolve_font_for_host(host: &dyn CompileHost, preferred: &str) -> String {
    let scope = host.doc().map(|s| s.doc.font_scope).unwrap_or(0);
    resolve_available_font(scope, preferred)
}

fn apply_addon_narrative_typography(
    host: &mut dyn CompileHost,
    sid: Option<u64>,
    addon_ext: Option<&AddonProfileExtensions>,
    h2_counter: &mut usize,
) -> Result<(), String> {
    let Some(sid) = sid else { return Ok(()) };
    let Some(pl) = addon_ext.and_then(|e| e.paragraph_layout.as_ref()) else {
        return Ok(());
    };
    let raw_body_font = pl.body_font.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Lato");
    let raw_heading_font = pl.heading_font.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(raw_body_font);
    let body_font = resolve_font_for_host(host, raw_body_font);
    let heading_font = resolve_font_for_host(host, raw_heading_font);
    let body_size = pl.body_size_pt.unwrap_or(9.5);
    let h1_size = pl.heading_size_pt.unwrap_or(14.0);
    let h2_size = (h1_size - 2.5).max(10.5);
    let h3_size = (h2_size - 1.0).max(10.0);
    let space_after = pl.space_after_pt.unwrap_or(4.0);

    let is_brs_hf = addon_ext
        .and_then(|e| e.header_footer.as_ref())
        .is_some_and(|hf| hf.style.eq_ignore_ascii_case("hf-brs") || hf.style.eq_ignore_ascii_case("brs"));

    let heading_swatch = if is_brs_hf {
        if let Some(session) = host.session_mut() {
            Some(pubgen_core::charts::emitter::ensure_swatch(session, "#F68839")?)
        } else {
            None
        }
    } else {
        None
    };

    if let Some(session) = host.session_mut() {
        session
            .edit(|doc, _| {
                if let Some(story) = doc.story_mut(designcraft_doc::StoryId(sid)) {
                    let ranges = story.para_ranges();
                    let mut roles: Vec<(std::ops::Range<usize>, AddonParaRole, Option<usize>)> = Vec::with_capacity(ranges.len());

                    for (pi, r) in ranges.into_iter().enumerate() {
                        let para_style = story.paras.get(pi).map(|p| p.style.trim()).unwrap_or("");
                        let mut max_sz = 0.0_f64;
                        let mut cur = 0usize;
                        for run in &story.chars {
                            let run_end = cur.saturating_add(run.len);
                            if run_end > r.start && cur < r.end
                                && let Some(sz) = run.format.over.size
                            {
                                max_sz = max_sz.max(sz);
                            }
                            cur = run_end;
                        }
                        let p_text = story.text.get(r.clone()).unwrap_or("").trim();
                        if p_text.is_empty() {
                            roles.push((r, AddonParaRole::Body, None));
                            continue;
                        }
                        let role = if para_style.eq_ignore_ascii_case("Title") || max_sz >= 24.0 {
                            AddonParaRole::Heading1
                        } else if para_style.eq_ignore_ascii_case("Heading 1") || (18.0..24.0).contains(&max_sz) {
                            AddonParaRole::Heading2
                        } else if para_style.eq_ignore_ascii_case("Heading 2") || (15.0..18.0).contains(&max_sz) {
                            AddonParaRole::Heading3
                        } else if para_style.eq_ignore_ascii_case("Heading 3") || (13.5..15.0).contains(&max_sz) {
                            AddonParaRole::Heading4
                        } else {
                            AddonParaRole::Body
                        };
                        let num = if role == AddonParaRole::Heading2 && is_brs_hf && !starts_with_numbered_heading(p_text) {
                            *h2_counter += 1;
                            Some(*h2_counter)
                        } else {
                            None
                        };
                        roles.push((r, role, num));
                    }

                    for (pi, (r, role, num_opt)) in roles.iter().enumerate() {
                        match role {
                            AddonParaRole::Heading1 => {
                                story.format_paras(r.clone(), |p| {
                                    p.style = "Heading 1".into();
                                    p.para.align = Some(designcraft_doc::Align::Left);
                                    p.para.space_before = Some(if pi == 0 { 0.0 } else { 10.0 });
                                    p.para.space_after = Some(8.0);
                                    p.para.keep_with_next = Some(2);
                                });
                                story.format_chars(r.clone(), |f| {
                                    f.over.font_family = Some(heading_font.clone());
                                    f.over.font_style = Some("Bold".into());
                                    f.over.size = Some(h1_size);
                                    if let Some(ref sw) = heading_swatch {
                                        f.over.fill = Some(sw.clone());
                                    }
                                });
                            }
                            AddonParaRole::Heading2 => {
                                story.format_paras(r.clone(), |p| {
                                    p.style = "Heading 2".into();
                                    p.para.align = Some(designcraft_doc::Align::Left);
                                    p.para.space_before = Some(if pi == 0 { 2.0 } else { 8.0 });
                                    p.para.space_after = Some(4.0);
                                    p.para.keep_with_next = Some(2);
                                    if num_opt.is_some() {
                                        p.para.left_indent = Some(18.0);
                                        p.para.first_line_indent = Some(-18.0);
                                        p.para.tabs = Some(vec![designcraft_doc::TabStop {
                                            position: 18.0,
                                            align: designcraft_doc::TabAlign::Left,
                                            leader: String::new(),
                                            align_on: String::new(),
                                        }]);
                                    }
                                });
                                story.format_chars(r.clone(), |f| {
                                    f.over.font_family = Some(heading_font.clone());
                                    f.over.font_style = Some("Bold".into());
                                    f.over.size = Some(h2_size);
                                    if let Some(ref sw) = heading_swatch {
                                        f.over.fill = Some(sw.clone());
                                    }
                                });
                            }
                            AddonParaRole::Heading3 | AddonParaRole::Heading4 => {
                                let sz = if *role == AddonParaRole::Heading3 { h3_size } else { body_size + 0.5 };
                                story.format_paras(r.clone(), |p| {
                                    p.para.align = Some(designcraft_doc::Align::Left);
                                    p.para.space_before = Some(6.0);
                                    p.para.space_after = Some(2.5);
                                    p.para.keep_with_next = Some(2);
                                });
                                story.format_chars(r.clone(), |f| {
                                    f.over.font_family = Some(body_font.clone());
                                    f.over.font_style = Some("Bold".into());
                                    f.over.size = Some(sz);
                                    f.over.fill = Some("[Black]".into());
                                });
                            }
                            AddonParaRole::Body => {
                                story.format_paras(r.clone(), |p| {
                                    if p.para.space_after.is_none() || p.para.space_after.is_some_and(|v| v > 6.0) {
                                        p.para.space_after = Some(space_after);
                                    }
                                });
                                story.format_chars(r.clone(), |f| {
                                    let is_calibri = f
                                        .over
                                        .font_family
                                        .as_deref()
                                        .is_some_and(|ff| ff.to_ascii_lowercase().starts_with("calibri"));
                                    if f.over.font_family.is_none() || is_calibri {
                                        f.over.font_family = Some(body_font.clone());
                                    }
                                    if f.over.size.is_none() || f.over.size.is_some_and(|s| (s - 12.0).abs() < 0.2) {
                                        f.over.size = Some(body_size);
                                    }
                                });
                            }
                        }
                    }

                    // Insert `N.\t` prefixes in reverse order so earlier byte offsets stay valid.
                    for (r, _, num_opt) in roles.into_iter().rev() {
                        if let Some(num) = num_opt {
                            let prefix = format!("{num}.\t");
                            let plen = prefix.len();
                            story.replace(r.start..r.start, &prefix);
                            story.format_chars(r.start..r.start + plen, |f| {
                                f.over.font_family = Some(heading_font.clone());
                                f.over.font_style = Some("Bold".into());
                                f.over.size = Some(h2_size);
                                if let Some(ref sw) = heading_swatch {
                                    f.over.fill = Some(sw.clone());
                                }
                            });
                        }
                    }
                    story.rev += 1;
                }
                Ok(Value::Null)
            })
            .map_err(|e| format!("apply_addon_narrative_typography: {e}"))?;
    }
    Ok(())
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
