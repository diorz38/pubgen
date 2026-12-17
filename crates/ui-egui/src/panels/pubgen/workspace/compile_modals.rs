#[allow(clippy::wildcard_imports)]
use super::*;

/// Count existing translated entries across the workspace Translation Memory, card settings, and state.
pub fn count_existing_translations(state: &OrchestratorWorkspaceState, pubgen_st: Option<&crate::dock::pubgen::PubgenState>) -> usize {
    let mut count = state.tm.entries.iter().filter(|e| !e.target.trim().is_empty()).count();
    for card in &state.cards {
        if !card.title_en.trim().is_empty() && state.tm.lookup(&card.title).is_none() {
            count += 1;
        }
    }
    if count == 0
        && let Some(st) = pubgen_st
    {
        count = st.translations.len();
    }
    count
}

/// "Translate with AI" (T7): resolve the TM and whole-string glossary hits locally,
/// then send only the misses to the provider as one background job.
/// When `replace_existing` is true, previous translation memory and card English titles
/// are reset so all units are re-translated from scratch.
pub(super) fn start_translate_stage(app: &mut DesignApp, ctx: &egui::Context, state: &mut OrchestratorWorkspaceState, replace_existing: bool) {
    if state.translate_job.is_some() || state.cards.is_empty() {
        return;
    }
    if replace_existing {
        let now = format_now();
        let lang = app.ui.language.clone();
        state.execution_log.push(format!("[{now}] {}", crate::i18n::tr(&lang, "Overwriting existing translation data to re-translate with AI.")));
        state.tm.entries.clear();
        for card in &mut state.cards {
            card.title_en.clear();
            card.settings.remove("title_en");
        }
        crate::dock::pubgen::with_state(ctx, |pubgen_st| {
            pubgen_st.translations.clear();
        });
    } else {
        // Ensure any existing card.title_en is represented in state.tm so plan_units reuses it
        for card in &state.cards {
            if !card.title_en.trim().is_empty() && state.tm.lookup(&card.title).is_none() {
                state.tm.insert(pubgen_core::translation::TmEntry {
                    source: card.title.clone(),
                    target: card.title_en.trim().to_string(),
                    origin: pubgen_core::translation::TmOrigin::Reviewed,
                    role: "card_title".into(),
                    updated: pubgen_core::translation::now_stamp(),
                });
            }
        }
        if state.tm.entries.is_empty() {
            crate::dock::pubgen::with_state(ctx, |pubgen_st| {
                for (src, tgt) in &pubgen_st.translations {
                    if !tgt.trim().is_empty() && state.tm.lookup(src).is_none() {
                        state.tm.insert(pubgen_core::translation::TmEntry {
                            source: src.clone(),
                            target: tgt.clone(),
                            origin: pubgen_core::translation::TmOrigin::Reviewed,
                            role: "auto".into(),
                            updated: pubgen_core::translation::now_stamp(),
                        });
                    }
                }
            });
        }
    }

    let glossary = crate::dock::pubgen::ai::BpsGlossary::load(&app.session.prefs.pubgen_glossary_path);
    let draft = worksheet_draft(state);
    let mut tm = state.tm.clone();
    let (misses, plan) = crate::dock::pubgen::translate_stage::plan_units(&draft, &tm, &glossary);
    crate::dock::pubgen::translate_stage::store_glossary_hits(&draft, &mut tm, &glossary, &misses);
    state.tm = tm;
    state.translate_reused = plan.reused;
    let lang = app.ui.language.clone();
    if misses.is_empty() {
        // Everything resolved locally: no request leaves the machine.
        let now = format_now();
        state.execution_log.push(format!("[{now}] Translated 0 unit(s), reused {}, skipped 0, failed 0.", plan.reused));
        state.status_message = Some((
            crate::i18n::tr(&lang, "All translations are already complete ({n} items from memory) — no AI quota was used.")
                .replace("{n}", &plan.reused.to_string()),
            true,
        ));
        state.is_dirty = true;
        crate::dock::pubgen::with_state(ctx, |pubgen_st| {
            crate::dock::pubgen::translate_stage::seed_pubgen_state(pubgen_st, &state.tm);
        });
        return;
    }
    let Some(cfg) = crate::dock::pubgen::ai::backend_config_from_prefs(app) else {
        state.status_message = Some((crate::i18n::tr(&lang, "No AI provider configured (AI Settings).").to_string(), false));
        return;
    };
    let pairs = glossary.prompt_pairs();
    let requests = crate::dock::pubgen::translate_stage::masked_requests(&misses, &pairs);
    state.translate_units = misses;
    state.translate_glossary_pairs = pairs.clone();
    state.translate_job = Some(crate::dock::pubgen::ai::TranslateJob::spawn(&cfg, requests, pairs, ctx.clone()));
    state.status_message =
        Some((crate::i18n::tr(&lang, "Translating {n} units with AI…").replace("{n}", &state.translate_units.len().to_string()), true));
}

/// Poll the worksheet translation job (T7): restore the masked outputs, reject any
/// unit whose numbers did not survive, write the accepted English onto the cards and
/// into the memory, and report one line in LogEksekusi.
pub(super) fn poll_translate_job(state: &mut OrchestratorWorkspaceState, app: &DesignApp, ctx: &egui::Context) {
    let Some(mut job) = state.translate_job.take() else { return };
    let mut scratch = crate::dock::pubgen::PubgenState::default();
    let _ok = job.poll(&mut scratch);
    if !job.finished {
        let lang = app.ui.language.clone();
        state.status_message = Some((format!("{} {}/{}", crate::i18n::tr(&lang, "Translating with AI…"), job.done, job.total), true));
        state.translate_job = Some(job);
        return;
    }
    let mut draft = worksheet_draft(state);
    let mut tm = std::mem::take(&mut state.tm);
    let outputs: Vec<(String, String)> = scratch.translations.into_iter().collect();
    let (results, restore_failed) =
        crate::dock::pubgen::translate_stage::restore_outputs(&state.translate_units, &outputs, &state.translate_glossary_pairs);
    // T8: deterministic glossary enforcement reuses the run's masking pairs — the same official
    // English the prompt asked for, applied to output the model may have written differently.
    let entries: Vec<pubgen_core::glossary_fix::Entry> = state
        .translate_glossary_pairs
        .iter()
        .map(|(term, replacement)| pubgen_core::glossary_fix::Entry {
            term: term.clone(),
            replacement: replacement.clone(),
            do_not_translate: false,
            case_preserve: true,
        })
        .collect();
    let mut res = crate::dock::pubgen::translate_stage::apply_results(&mut draft, &mut tm, &state.translate_units, &results, &entries);
    state.tm = tm;
    res.failed.extend(restore_failed);
    // Refresh the UI cards from the core draft: `to_metadata` maps `state.cards` 1:1.
    for (core_card, ui_card) in draft.metadata.cards.iter().zip(&mut state.cards) {
        if let Some(ten) = core_card.settings.get("title_en").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
            ui_card.title_en = ten.to_string();
        }
    }

    // Best-effort mirror of Groq rate-limit to Supabase in background (0.8.4 parity)
    #[cfg(not(target_arch = "wasm32"))]
    {
        let cred = crate::dock::pubgen::ai::backend_config_from_prefs(app)
            .filter(|cfg| cfg.provider == "groq")
            .map(|cfg| designcraft_imagegen::quota::fingerprint(&cfg.key));
        if let (Some(cred), Some(n)) = (cred, designcraft_translate::remaining_requests()) {
            let _ = std::thread::Builder::new().name("pubgen-groq-quota".into()).spawn(move || {
                designcraft_imagegen::quota::report_groq(&cred, n);
            });
        }
    }

    let provider = app.session.prefs.translation_provider.as_str();
    let quota_suffix = crate::dock::pubgen::ai::groq_quota_suffix(provider);
    let now = format_now();
    state.execution_log.push(format!(
        "[{now}] Translated {} unit(s), reused {}, skipped {}, failed {}.{quota_suffix}",
        res.translated,
        state.translate_reused,
        res.skipped,
        res.failed.len()
    ));
    if let Some((msg, good)) = scratch.header_status
        && !good
    {
        state.execution_log.push(format!("[{now}] {msg}"));
    }
    if res.glossary_fixes > 0 {
        state.execution_log.push(format!("[{now}] Glossary enforced {} replacement(s) on AI output.", res.glossary_fixes));
    }
    let lang = app.ui.language.clone();
    state.status_message = Some((
        format!("{} {}{quota_suffix}", crate::i18n::tr(&lang, "Translation finished:"), crate::i18n::tr(&lang, "{n} unit(s) translated, {reused} reused, {failed} failed.").replace("{n}", &res.translated.to_string()).replace("{reused}", &state.translate_reused.to_string()).replace("{failed}", &res.failed.len().to_string())),
        res.failed.is_empty(),
    ));
    state.is_dirty = true;
    state.show_translate_guard_dialog = false;
    state.translate_units.clear();
    state.translate_glossary_pairs.clear();

    crate::dock::pubgen::with_state(ctx, |pubgen_st| {
        crate::dock::pubgen::translate_stage::seed_pubgen_state(pubgen_st, &state.tm);
    });

    // Trigger AI Quota Update modal popup (0.8.4 parity)
    crate::dock::pubgen::with_state(ctx, |pubgen_st| {
        crate::dock::pubgen::ai::push_groq_quota_popup(pubgen_st, provider);
    });
}

/// Executes compilation and automatically transitions workspace to DesignCraft Layout mode.
/// Build a `PubgenState` from the active worksheet (cards + cached csv/text/assets),
/// stage the cached content into a temp folder, and run the shared page-generation
/// pipeline (`excel::generate_publication_pages`) on it. This is the same generation
/// process as XLSX import, with the worksheet as the data source instead of a
/// workbook file on disk.
fn strip_cover_prefix(title: &str) -> String {
    let trimmed = title.trim();
    for prefix in ["Sampul Rilis:", "Sampul Publikasi:", "Sampul:", "Cover Release:", "Publication Cover:", "Cover:"] {
        if let Some(rest) = trimmed.get(..prefix.len()).filter(|head| head.eq_ignore_ascii_case(prefix)).and_then(|_| trimmed.get(prefix.len()..)) {
            return rest.trim().to_string();
        }
    }
    trimmed.to_string()
}

impl pubgen_compile::CompileHost for DesignApp {
    fn run(&mut self, id: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
        DesignApp::run(self, id, params)
    }

    fn doc(&self) -> Option<&designcraft_engine::DocState> {
        self.session.active()
    }

    fn now_unix(&self) -> i64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
    }

    fn session_mut(&mut self) -> Option<&mut designcraft_engine::Session> {
        Some(&mut self.session)
    }
}

pub(super) fn compile_workspace_with_diagnostics(
    app: &mut DesignApp,
    state: &OrchestratorWorkspaceState,
) -> Result<(String, Vec<pubgen_core::DiagnosticItem>), String> {
    if state.cards.is_empty() {
        return Err("the worksheet has no publication cards to generate from".into());
    }

    let opened = crate::dock::pubgen::compile::workspace_to_opened_project(state);
    let stage = pubgen_compile::StagedProject::stage(&opened).map_err(|e| format!("worksheet staging dir: {e}"))?;
    #[cfg(test)]
    let addons_dir: Option<std::path::PathBuf> = None;
    #[cfg(not(test))]
    let addons_dir = pubgen_core::addons::default_addons_dir();
    let outcome = pubgen_compile::execute_project_with_addons(app, &opened, &stage, addons_dir.as_deref())?;

    let mut base_st = crate::dock::pubgen::PubgenState::default();
    base_st.apply_profile(crate::dock::pubgen::profiles::ProfileManager::get_profile(&state.selected_profile), false);
    base_st.doc_language = state.doc_language.clone();
    apply_per_card_header_footer_overrides(app, state, &base_st);

    let mut summary = format!("Generated {} page(s) across {} chapter(s)", outcome.pages, outcome.chapters.len());
    if !outcome.diagnostics.is_empty() {
        summary.push_str(&format!(" ({} diagnostic(s))", outcome.diagnostics.len()));
    } else if !outcome.warnings.is_empty() {
        summary.push_str(&format!(" ({} warning(s))", outcome.warnings.len()));
    }

    // A translation job still in flight has not written any memory entry yet, so the pages above
    // rendered the previous memory and the English column keeps the Indonesian body — which looks
    // exactly like the bug being fixed. Say so instead of letting the user re-report it.
    let msg = if state.translate_job.is_some() {
        format!(
            "{summary} AI translation is still running — the English columns use the memory as it was before this run; generate again when it finishes."
        )
    } else {
        summary
    };
    Ok((msg, outcome.diagnostics))
}

#[cfg(test)]
pub(super) fn generate_from_workspace(app: &mut DesignApp, state: &OrchestratorWorkspaceState) -> Result<String, String> {
    compile_workspace_with_diagnostics(app, state).map(|(msg, _)| msg)
}

/// Resolves the actual 1-based page number of `card` inside a generated `Document`.
///
/// `card.page` is the 1-based card index in the workspace list, which diverges from the actual
/// document page whenever covers span 2 pages (front + inside) or narratives/tables/TOCs flow
/// across multiple pages. Falls back to `card.page.max(1)` when no generated match exists.
pub(super) fn resolve_card_doc_page(doc: &designcraft_doc::Document, card: &PublicationCard) -> usize {
    let fallback = card.page.max(1);
    let total = doc.page_count();
    if total == 0 {
        return fallback;
    }

    let needle = strip_cover_prefix(&card.title);
    let needle_lower = needle.trim().to_ascii_lowercase();
    let chapter_lower = card.chapter_id.trim().to_ascii_lowercase();

    // 1. TOC cards: match by generated TOC story title / first line.
    if card.kind == CardKind::Toc {
        for toc in &doc.tocs {
            let title_match = !needle_lower.is_empty() && toc.title.trim().to_ascii_lowercase() == needle_lower;
            let first_line_match = doc
                .story(toc.story)
                .and_then(|s| s.text.lines().next())
                .is_some_and(|l| !needle_lower.is_empty() && l.trim().to_ascii_lowercase().contains(&needle_lower));
            if (title_match || first_line_match)
                && let Some(fid) = doc.story(toc.story).and_then(|s| s.frames.first().copied())
                && let Some(pg) = doc.page_of_item(fid)
            {
                return pg + 1;
            }
        }
    }

    // 2. Non-TOC cards: scan non-TOC stories in page order for a line/text match.
    let toc_stories: std::collections::HashSet<designcraft_doc::StoryId> = doc.tocs.iter().map(|t| t.story).collect();
    if !needle_lower.is_empty() {
        for p in 0..total {
            let Some((si, pi)) = doc.page_loc(p) else { continue };
            let sp = &doc.spreads[si];
            let pg = &sp.pages[pi];
            let (pg_x0, pg_x1) = (pg.x, pg.x + pg.width);
            for it in &sp.items {
                let b = it.bounds();
                let cx = (b.x0 + b.x1) * 0.5;
                if cx < pg_x0 || cx > pg_x1 {
                    continue;
                }
                let Some(tf) = it.text_frame() else { continue };
                if toc_stories.contains(&tf.story) {
                    continue;
                }
                let Some(story) = doc.story(tf.story) else { continue };
                let text_lower = story.text.to_ascii_lowercase();
                if text_lower.lines().any(|l| {
                    let lt = l.trim();
                    !lt.is_empty() && (lt == needle_lower || lt.contains(&needle_lower))
                }) {
                    return p + 1;
                }
            }
        }
    }

    // 3. Fallback: match by section marker / chapter_id if present.
    if !chapter_lower.is_empty()
        && let Some(sec) = doc.sections.iter().find(|s| s.marker.to_ascii_lowercase().contains(&chapter_lower))
    {
        return sec.start + 1;
    }

    fallback
}

/// Applies per-card Header & Footer overrides saved from the card edit modal to their actual
/// generated document pages.
fn apply_per_card_header_footer_overrides(app: &mut DesignApp, state: &OrchestratorWorkspaceState, base_st: &crate::dock::pubgen::PubgenState) {
    let is_dda = state.selected_profile == "bps_dda";
    for card in state.cards.iter().filter(|c| c.hf_enabled && c.kind != CardKind::Cover) {
        let doc_page = app.session.active().map(|a| resolve_card_doc_page(&a.doc, card)).unwrap_or_else(|| card.page.max(1));
        if is_dda && doc_page <= 3 && !card.hf_scope_forward {
            continue;
        }
        if is_dda && card.hf_style.eq_ignore_ascii_case("Modern Minimal") && !card.hf_scope_forward {
            continue;
        }
        let mut hf_st = base_st.clone();
        hf_st.hf_scope = if card.hf_scope_forward { 4 } else { 3 };
        hf_st.hf_scope_start = doc_page;
        hf_st.hf_scope_end = doc_page;
        if !card.hf_style.trim().is_empty() {
            hf_st.hf_style = card.hf_style.clone();
        }
        hf_st.hf_sided = card.hf_sided;
        hf_st.hf_header_single = card.hf_header_single.clone();
        hf_st.hf_header_left = card.hf_header_left.clone();
        hf_st.hf_header_right = card.hf_header_right.clone();
        hf_st.hf_footer_single = card.hf_footer_single.clone();
        hf_st.hf_footer_left = card.hf_footer_left.clone();
        hf_st.hf_footer_right = card.hf_footer_right.clone();
        hf_st.hf_header_rule = card.hf_header_rule;
        hf_st.hf_footer_rule = card.hf_footer_rule;
        if card.hf_header_offset > 0.0 {
            hf_st.hf_header_offset = card.hf_header_offset;
        }
        if card.hf_footer_offset > 0.0 {
            hf_st.hf_footer_offset = card.hf_footer_offset;
        }
        let _ = crate::dock::pubgen::header_footer::execute_apply_header_footer(app, &hf_st);
    }
    if let Err(err) = app.session.edit(|doc, _| {
        if let Some(b) = crate::dock::pubgen::covers::find_back_cover_page(doc)
            && let Some((si, pi)) = doc.page_loc(b)
        {
            let sp = std::sync::Arc::make_mut(&mut doc.spreads[si]);
            sp.pages[pi].parent = None;
        }
        Ok(serde_json::Value::Null)
    }) {
        eprintln!("failed to clear back cover header/footer: {err}");
    }
}

fn start_compile_job(app: &mut DesignApp, ctx: &egui::Context, state: &mut OrchestratorWorkspaceState, publish: bool, lang: &str) {
    let now = format_now();
    let pages_count = state.cards.len();
    // Ensure the project-relative outputs folder exists up front (or a writable fallback on read-only Store installs).
    if let Err(err) = resolve_project_outputs_dir(app, state) {
        state.execution_log.push(format!("[{now}] Warning: {err}"));
    }
    state.execution_log.push(format!(
        "[{now}] {}",
        crate::i18n::tr(lang, "Generating {n} publication page structures from the active worksheet…").replace("{n}", &pages_count.to_string())
    ));
    // W5.2: the compile runs away from the keyboard's focus, so its start is announced too.
    craft_ui_widgets::runtime::access::announce(ctx, crate::i18n::tr(lang, "Generating publication pages"), craft_ui_widgets::runtime::access::Politeness::Polite);

    match compile_workspace_with_diagnostics(app, state) {
        Ok((msg, diagnostics)) => {
            state.execution_log.push(format!("[{now}] {msg}"));
            // W4.4: surface the same coded diagnostics and card IDs that `pubgen-cli build` prints.
            for diag in &diagnostics {
                let card_tag = diag.card.as_deref().map(|c| format!(" [{c}]")).unwrap_or_default();
                state.execution_log.push(format!("[{now}] [{}]{card_tag} ({}) {}", diag.code, diag.stage, diag.message));
            }
            let total_doc_pages = app.session.doc().map(|d| d.doc.pages().count()).unwrap_or(0);
            let first_alert = diagnostics
                .iter()
                .find(|d| {
                    matches!(d.severity, pubgen_core::DiagnosticSeverity::Error)
                        || matches!(d.code.as_str(), "input.missing" | "cover.plain" | "card.failed")
                })
                .map(|d| {
                    let card_tag = d.card.as_deref().map(|c| format!(" [{c}]")).unwrap_or_default();
                    format!("[{}]{card_tag} {}", d.code, d.message)
                });
            state.compile_progress = Some(CompileProgressState {
                is_publish: publish,
                total_pages: total_doc_pages,
                current_page: 0,
                status_text: crate::i18n::tr(lang, "Preparing layout page previews…").to_string(),
                error_msg: first_alert.clone(),
                completed: total_doc_pages == 0,
            });
            if let Some(alert) = first_alert {
                state.status_message = Some((alert, false));
            }
            ctx.request_repaint();
        }
        Err(e) => {
            state.execution_log.push(format!("[{now}] Error: {e}"));
            state.status_message = Some((crate::i18n::tr(lang, "Generate failed: {error}").replace("{error}", &e), false));
        }
    }
}

/// Renders progress notification modal and performs thumbnail pre-warming step-by-step
pub(super) fn render_compile_progress_modal(
    app: &mut DesignApp,
    ctx: &egui::Context,
    state: &mut OrchestratorWorkspaceState,
    t: &Tokens,
    lang: &str,
) {
    let Some(mut prog) = state.compile_progress.clone() else {
        return;
    };
    // W5.2: the compile finishes away from the keyboard's focus, so the change is announced once
    // (the clone tracks the previous frame, so a modal that stays open does not repeat itself).
    let was_completed = prog.completed;
    let had_error = prog.error_msg.is_some();

    let title = if prog.is_publish {
        crate::i18n::tr(lang, "Compiling & Publishing Publication")
    } else {
        crate::i18n::tr(lang, "Building Publication Pages")
    };

    let mut finish_and_switch = false;
    let mut close = false;

    egui::Window::new(title).collapsible(false).resizable(false).fixed_size([460.0, 180.0]).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(
        ctx,
        |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);

            if let Some(ref err) = prog.error_msg {
                ui.label(RichText::new(err).font(semibold(12.0)).color(Color32::from_rgb(220, 50, 50)));
                ui.add_space(8.0);
                if ui.button(crate::i18n::tr(lang, "Close")).clicked() {
                    close = true;
                }
            } else if prog.completed {
                ui.label(
                    RichText::new(format!("✓ {}", crate::i18n::tr(lang, "Layout ready! All pages and preview cache processed.")))
                        .font(semibold(12.0))
                        .color(t.text_strong),
                );
                let count_text = format!("{}/{} {}", prog.total_pages, prog.total_pages, crate::i18n::tr(lang, "pages"));
                ui.add(egui::ProgressBar::new(1.0).show_percentage().desired_width(ui.available_width()).text(count_text));
                ui.label(
                    RichText::new(crate::i18n::tr(
                        lang,
                        "All document pages and visual previews are loaded. Panel and canvas navigation in DesignCraft is ready.",
                    ))
                    .font(FontId::proportional(11.0))
                    .color(t.text_dim),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("🎨 {}", crate::i18n::tr(lang, "Open DesignCraft Workspace")))
                                    .font(semibold(12.0))
                                    .color(Color32::WHITE),
                            )
                            .fill(t.accent_strong)
                            .corner_radius(CornerRadius::same(t.radius)),
                        )
                        .clicked()
                    {
                        finish_and_switch = true;
                    }

                    if ui.button(crate::i18n::tr(lang, "Stay in Orchestrator")).clicked() {
                        close = true;
                    }
                });
            } else {
                ui.label(RichText::new(&prog.status_text).font(semibold(12.0)).color(t.text_strong));

                let fraction = if prog.total_pages > 0 { (prog.current_page as f32 / prog.total_pages as f32).clamp(0.0, 0.99) } else { 0.5 };

                let progress_bar = egui::ProgressBar::new(fraction)
                    .show_percentage()
                    .desired_width(ui.available_width())
                    .text(format!("{}/{} {}", prog.current_page, prog.total_pages, crate::i18n::tr(lang, "pages")));
                ui.add(progress_bar);

                ui.label(
                    RichText::new(crate::i18n::tr(lang, "Building visual cache and page composition for smooth navigation..."))
                        .font(FontId::proportional(11.0))
                        .color(t.text_dim),
                );

                if prog.current_page < prog.total_pages {
                    let page_idx = prog.current_page;
                    let _ = crate::panels::pages::prewarm_page_thumbnail(app, ctx, page_idx);
                    prog.current_page += 1;
                    prog.status_text =
                        format!("{} ({}/{})", crate::i18n::tr(lang, "Building page preview cache…"), prog.current_page, prog.total_pages);
                    ctx.request_repaint();
                } else {
                    // All pages pre-warmed!
                    if prog.is_publish {
                        let export_res = resolve_project_outputs_dir(app, state).and_then(|dir| {
                            let pdf_path = dir.join(format!("{}.pdf", sanitize_file_stem(&state.meta_title)));
                            let pdf_str = pdf_path.to_string_lossy().into_owned();
                            app.run("file.exportPdf", serde_json::json!({ "path": pdf_str })).map(|_| pdf_str)
                        });
                        match export_res {
                            Ok(pdf_path) => {
                                let now = format_now();
                                state
                                    .execution_log
                                    .push(format!("[{now}] {}", crate::i18n::tr(lang, "Exported release PDF: {path}").replace("{path}", &pdf_path)));
                                state.last_output_pdf = Some(pdf_path);
                                state.status_message = Some((crate::i18n::tr(lang, "PDF compilation & publish succeeded").to_string(), true));
                                prog.completed = true;
                            }
                            Err(e) => {
                                prog.error_msg = Some(crate::i18n::tr(lang, "PDF export failed: {error}").replace("{error}", &e));
                            }
                        }
                    } else {
                        state.status_message = Some((crate::i18n::tr(lang, "Document generated and visual cache ready").to_string(), true));
                        prog.completed = true;
                    }
                    ctx.request_repaint();
                }
            }
        },
    );

    // W5.2: a state change away from the keyboard's focus is announced through egui's live region.
    if !had_error && let Some(err) = prog.error_msg.clone() {
        craft_ui_widgets::runtime::access::announce(ctx, err, craft_ui_widgets::runtime::access::Politeness::Assertive);
    } else if !was_completed && prog.completed {
        let msg = crate::i18n::tr(lang, "Publication ready: {pages} pages").replace("{pages}", &prog.total_pages.to_string());
        craft_ui_widgets::runtime::access::announce(ctx, msg, craft_ui_widgets::runtime::access::Politeness::Polite);
    }

    if close {
        state.compile_progress = None;
    } else if finish_and_switch {
        state.compile_progress = None;
        crate::menus::pubgen_bar::set_orchestrator_mode(ctx, false);
    } else {
        state.compile_progress = Some(prog);
    }
}

pub(super) fn execute_compile(app: &mut DesignApp, ctx: &egui::Context, state: &mut OrchestratorWorkspaceState, publish: bool, lang: &str) {
    start_compile_job(app, ctx, state, publish, lang);
}

/// Writable fallback `outputs` directories used when no writable project folder is open
/// (for example, a blank workspace or a bundled sample inside a read-only Store install folder).
pub(crate) fn user_pubgen_outputs_fallback_dirs() -> Vec<std::path::PathBuf> {
    let mut fallbacks = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        fallbacks.push(std::path::PathBuf::from(home).join("Documents").join("PubGen").join("outputs"));
    }
    if let Some(data) = designcraft_engine::profile::config_dir() {
        fallbacks.push(data.join("outputs"));
    }
    fallbacks.push(std::env::temp_dir().join("pgs-outputs"));
    fallbacks
}

/// Resolves and creates the `outputs` folder relative to the first writable candidate file path,
/// skipping paths located inside the read-only application binary directory (`exe_dir`) and
/// falling back to `fallback_dirs` when no project folder is available or writable.
pub(super) fn resolve_outputs_dir_from_candidates(
    candidates: &[&str],
    exe_dir: Option<&std::path::Path>,
    fallback_dirs: &[std::path::PathBuf],
) -> Result<std::path::PathBuf, String> {
    for raw in candidates {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some(parent) = std::path::Path::new(trimmed).parent().filter(|p| !p.as_os_str().is_empty()) else {
            continue;
        };
        if exe_dir.is_some_and(|ed| parent.starts_with(ed)) {
            continue;
        }
        let out = parent.join("outputs");
        if std::fs::create_dir_all(&out).is_ok() {
            return Ok(out);
        }
    }
    for dir in fallback_dirs {
        if std::fs::create_dir_all(dir).is_ok() {
            return Ok(dir.clone());
        }
    }
    Err("Could not create a writable outputs directory".to_string())
}

/// Resolves and ensures the `outputs` directory relative to where the user opened their initial
/// `.xlsx`, `.pubgen`, or `.designcraft` file, with a writable user-folder fallback for Store builds.
pub(crate) fn resolve_project_outputs_dir(app: &DesignApp, state: &OrchestratorWorkspaceState) -> Result<std::path::PathBuf, String> {
    let mut candidates: Vec<&str> = Vec::new();
    if let Some(src) = state.source_file_path.as_deref() {
        candidates.push(src);
    }
    if let Some(recent) = state.recent_documents.first() {
        candidates.push(recent.as_str());
    }
    let remembered = app.session.prefs.pubgen_project_path.trim();
    if !remembered.is_empty() {
        candidates.push(remembered);
    }
    if let Some(doc_path) = app.session.active().and_then(|d| d.path.as_deref()) {
        candidates.push(doc_path);
    }
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(std::path::Path::to_path_buf));
    let fallbacks = user_pubgen_outputs_fallback_dirs();
    resolve_outputs_dir_from_candidates(&candidates, exe_dir.as_deref(), &fallbacks)
}

/// File-stem-safe version of a title for the output PDF name.
fn sanitize_file_stem(title: &str) -> String {
    let stem: String = title.trim().chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ' ' { c } else { ' ' }).collect();
    let stem = stem.split_whitespace().collect::<Vec<_>>().join("_");
    if stem.is_empty() { "publikasi".into() } else { stem }
}

/// Renders the Re-compilation Safety Guard Dialog (3-way modal: Overwrite / Save v2 / Cancel).
pub(super) fn render_guard_dialog(app: &mut DesignApp, ctx: &egui::Context, state: &mut OrchestratorWorkspaceState, t: &Tokens, lang: &str) {
    if !state.show_guard_dialog {
        state.guard_shown_last_frame = false;
        return;
    }

    let mut close = false;
    let mut chosen_action = None;

    // W5.2: the guard opens away from the keyboard's focus, so on its first frame it says so
    // through the live region and puts focus on its first action; later frames leave focus alone.
    let opening = !state.guard_shown_last_frame;
    state.guard_shown_last_frame = true;
    if opening {
        craft_ui_widgets::runtime::access::announce(
            ctx,
            crate::i18n::tr(lang, "Compilation Safety Guard: the active layout already has pages and manual edits."),
            craft_ui_widgets::runtime::access::Politeness::Polite,
        );
    }
    let mut actions: [Option<egui::Id>; 3] = [None; 3];

    let guard_title = crate::i18n::tr(lang, "Compilation Safety Guard");
    egui::Window::new(guard_title).collapsible(false).resizable(false).fixed_size([460.0, 240.0]).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(
        ctx,
        |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);

            ui.label(
                RichText::new(crate::i18n::tr(lang, "The active layout already has pages and manual edits."))
                    .font(semibold(12.0))
                    .color(t.text_strong),
            );

            ui.label(
                RichText::new(crate::i18n::tr(
                    lang,
                    "Recompiling rebuilds every page from the active worksheet data. \
                     Typography adjustments, frame positions, or manual styles made in DesignCraft mode \
                     may be overwritten.",
                ))
                .font(FontId::proportional(11.0))
                .color(t.text_dim),
            );

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                let resp = ui
                    .add_sized(
                        [175.0, 26.0],
                        egui::Button::new(
                            RichText::new(crate::i18n::tr(lang, "Save as New Version (v2)")).font(semibold(11.0)).color(Color32::WHITE),
                        )
                        .fill(t.accent_strong),
                    );
                guard_focus_ring(ui, &resp, t);
                actions[0] = Some(resp.id);
                if resp.on_hover_text(crate::i18n::tr(lang, "Keep the old layout and compile into a new (_v2) file")).clicked() {
                    chosen_action = Some(1); // New version
                    close = true;
                }

                let resp = ui.add_sized(
                    [165.0, 26.0],
                    egui::Button::new(RichText::new(crate::i18n::tr(lang, "Overwrite Layout")).font(semibold(11.0)).color(t.caption_close_text))
                        .fill(t.caption_close),
                );
                guard_focus_ring(ui, &resp, t);
                actions[1] = Some(resp.id);
                if resp.on_hover_text(crate::i18n::tr(lang, "Replace the active document with a fresh compile from the source data")).clicked() {
                    chosen_action = Some(2); // Overwrite
                    close = true;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let resp = ui.button(crate::i18n::tr(lang, "Cancel"));
                    guard_focus_ring(ui, &resp, t);
                    actions[2] = Some(resp.id);
                    if resp.clicked() {
                        close = true;
                    }
                });
            });
        },
    );

    let action_ids: Vec<egui::Id> = actions.iter().flatten().copied().collect();
    if opening {
        if let Some(id) = action_ids.first() {
            ctx.memory_mut(|mem| mem.request_focus(*id));
        }
    } else if !action_ids.is_empty() {
        // W5.2: the guard asks for a decision, and it is drawn after the panel, so egui's own Tab
        // order wraps back into that panel behind it. Tab, Shift+Tab and the arrow keys cycle between
        // its three actions here instead, so every answer stays keyboard-reachable (#776).
        let step = ctx.input(|i| {
            let back = (i.key_pressed(egui::Key::Tab) && i.modifiers.shift_only())
                || i.key_pressed(egui::Key::ArrowLeft)
                || i.key_pressed(egui::Key::ArrowUp);
            let forward =
                (i.key_pressed(egui::Key::Tab) && !i.modifiers.any()) || i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowDown);
            if back {
                -1
            } else if forward {
                1
            } else {
                0
            }
        });
        if step != 0 {
            // Consume the key as well: egui's own Tab order runs at the end of the pass and would
            // otherwise move focus out of the guard, back into the panel behind it.
            ctx.input_mut(|i| {
                if step < 0 {
                    i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab);
                    i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft);
                    i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
                } else {
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Tab);
                    i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight);
                    i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
                }
            });
            if let Some(id) = next_guard_action(&action_ids, ctx.memory(|mem| mem.focused()), step) {
                ctx.memory_mut(|mem| mem.request_focus(id));
            }
        }
    }

    if close {
        state.show_guard_dialog = false;
        state.guard_shown_last_frame = false;
    }

    if let Some(act) = chosen_action {
        let is_publish = state.guard_is_publish;
        let now = format_now();
        let stem = sanitize_file_stem(&state.meta_title);
        if act == 1 {
            // Save the current manual layout as v2, then regenerate fresh pages in a new document.
            let v2 = match resolve_project_outputs_dir(app, state) {
                Ok(dir) => dir.join(format!("{stem}_v2.designcraft")).to_string_lossy().into_owned(),
                Err(err) => {
                    state.execution_log.push(format!("[{now}] Error: {err}"));
                    state.status_message = Some((err, false));
                    return;
                }
            };
            state.execution_log.push(format!("[{now}] {}", crate::i18n::tr(lang, "Saving old layout to: {path}").replace("{path}", &v2)));
            if let Err(err) = app.run("file.saveAs", serde_json::json!({ "path": v2 })) {
                state.execution_log.push(format!("[{now}] Error: {err}"));
                state.status_message = Some((err, false));
                return;
            }
            if let Err(err) = app.run("file.new", serde_json::json!({})) {
                state.execution_log.push(format!("[{now}] Error: {err}"));
                state.status_message = Some((err, false));
                return;
            }
            start_compile_job(app, ctx, state, is_publish, lang);
        } else if act == 2 {
            state
                .execution_log
                .push(format!("[{now}] {}", crate::i18n::tr(lang, "Overwriting the active layout with a fresh generate from the worksheet…")));
            if let Err(err) = app.run("file.new", serde_json::json!({})) {
                state.execution_log.push(format!("[{now}] Error: {err}"));
                state.status_message = Some((err, false));
                return;
            }
            start_compile_job(app, ctx, state, is_publish, lang);
        }
    }
}

/// The guard action the keyboard moves to: `step` 1 goes forward, -1 backward, and the ends wrap. A
/// focus that is not one of the actions (the modal was just opened, or the panel behind took it)
/// starts again at the first action.
pub(super) fn next_guard_action(actions: &[egui::Id], focused: Option<egui::Id>, step: i32) -> Option<egui::Id> {
    if actions.is_empty() {
        return None;
    }
    let pos = focused.and_then(|cur| actions.iter().position(|id| *id == cur));
    match pos {
        Some(pos) => Some(actions[(pos as i32 + step).rem_euclid(actions.len() as i32) as usize]),
        None => actions.first().copied(),
    }
}

/// W5.2: a guard button that holds keyboard focus draws the accent rim the mode pills use, so the
/// keyboard's place is visible without the pointer.
fn guard_focus_ring(ui: &Ui, resp: &Response, t: &Tokens) {
    if resp.has_focus() {
        ui.painter().rect_stroke(resp.rect, CornerRadius::same(t.radius), egui::Stroke::new(1.5, t.accent), egui::StrokeKind::Inside);
    }
}

fn lighten_color(c: Color32, amount: u8) -> Color32 {
    Color32::from_rgba_premultiplied(c.r().saturating_add(amount), c.g().saturating_add(amount), c.b().saturating_add(amount), c.a())
}

fn darken_color(c: Color32, amount: u8) -> Color32 {
    Color32::from_rgba_premultiplied(c.r().saturating_sub(amount), c.g().saturating_sub(amount), c.b().saturating_sub(amount), c.a())
}

pub(super) struct StyledButtonStyle {
    pub size: [f32; 2],
    pub font_size: f32,
    pub base_color: Color32,
    pub text_color: Color32,
    pub enabled: bool,
}

pub(super) fn custom_styled_button(ui: &mut Ui, label: &str, style: StyledButtonStyle, t: &Tokens) -> Response {
    let StyledButtonStyle { size, font_size, base_color, text_color, enabled } = style;
    let (rect, resp) = ui.allocate_exact_size(vec2(size[0], size[1]), if enabled { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(rect) {
        let is_pressed = enabled && resp.is_pointer_button_down_on();
        let is_hovered = enabled && resp.hovered();
        let (bg, fg, stroke) = if !enabled {
            (t.panel_darker, t.text_dim, Stroke::new(1.0, t.field_border))
        } else if is_pressed {
            (darken_color(base_color, 40), text_color, Stroke::new(1.5, darken_color(base_color, 65)))
        } else if is_hovered {
            (lighten_color(base_color, 25), text_color, Stroke::new(1.2, Color32::from_rgba_premultiplied(255, 255, 255, 180)))
        } else {
            (base_color, text_color, Stroke::NONE)
        };
        ui.painter().rect(rect, CornerRadius::same(t.radius), bg, stroke, StrokeKind::Inside);
        let text_center = if is_pressed { pos2(rect.center().x, rect.center().y + 1.0) } else { rect.center() };
        crate::rtl::paint(ui.painter(), text_center, Align2::CENTER_CENTER, label, semibold(font_size), fg);
    }
    let resp = if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp.on_hover_cursor(egui::CursorIcon::NotAllowed) };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    resp
}

/// Renders the AI Translation Guard Dialog when the project already has translated data:
/// Allows the user to either translate only untranslated items (efficient, saves quota)
/// or replace/overwrite all existing translation data with fresh AI translations.
pub(super) fn render_translate_guard_dialog(
    app: &mut DesignApp,
    ctx: &egui::Context,
    state: &mut OrchestratorWorkspaceState,
    t: &Tokens,
    lang: &str,
) {
    if !state.show_translate_guard_dialog {
        return;
    }

    let is_translating = state.translate_job.is_some();
    let mut close = false;
    let mut chosen_replace = None;
    let existing_count = crate::dock::pubgen::with_state(ctx, |pubgen_st| count_existing_translations(state, Some(pubgen_st)));

    let guard_title = crate::i18n::tr(lang, "Existing Translations Found");
    egui::Window::new(guard_title)
        .collapsible(false)
        .resizable(false)
        .fixed_size([500.0, if is_translating { 255.0 } else { 230.0 }])
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);

            ui.label(
                RichText::new(
                    crate::i18n::tr(lang, "This project already contains existing translation data ({count} items).")
                        .replace("{count}", &existing_count.to_string()),
                )
                .font(semibold(12.0))
                .color(t.text_strong),
            );

            ui.label(
                RichText::new(crate::i18n::tr(
                    lang,
                    "To save AI quota and processing time, you can translate only untranslated items, or replace existing data with fresh AI translations.",
                ))
                .font(FontId::proportional(11.0))
                .color(t.text_dim),
            );

            if is_translating {
                ui.add_space(4.0);
                let (done, total) = state.translate_job.as_ref().map(|j| (j.done, j.total)).unwrap_or((0, 0));
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(
                        RichText::new(format!("{} {}/{}", crate::i18n::tr(lang, "Translating with AI…"), done, total))
                            .font(semibold(11.5))
                            .color(t.accent),
                    );
                });
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                let btn1_label = crate::i18n::tr(lang, "Translate Untranslated Only");
                let resp1 = custom_styled_button(
                    ui,
                    btn1_label,
                    StyledButtonStyle {
                        size: [185.0, 26.0],
                        font_size: 11.0,
                        base_color: t.accent_strong,
                        text_color: Color32::WHITE,
                        enabled: !is_translating,
                    },
                    t,
                )
                .on_hover_text(crate::i18n::tr(lang, "Keep existing translations and translate only untranslated items to conserve AI quota"));

                if resp1.clicked() && !is_translating {
                    chosen_replace = Some(false);
                }

                let btn2_label = crate::i18n::tr(lang, "Replace Existing Data");
                let resp2 = custom_styled_button(
                    ui,
                    btn2_label,
                    StyledButtonStyle {
                        size: [165.0, 26.0],
                        font_size: 11.0,
                        base_color: t.caption_close,
                        text_color: t.caption_close_text,
                        enabled: !is_translating,
                    },
                    t,
                )
                .on_hover_text(crate::i18n::tr(lang, "Clear existing translations and re-translate all units from scratch with AI"));

                if resp2.clicked() && !is_translating {
                    chosen_replace = Some(true);
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let cancel_label = crate::i18n::tr(lang, "Cancel");
                    if ui.button(cancel_label).clicked() {
                        if is_translating {
                            if let Some(job) = &state.translate_job {
                                job.cancel();
                            }
                            state.translate_job = None;
                            state.status_message = Some((crate::i18n::tr(lang, "AI translation cancelled").to_string(), false));
                        }
                        close = true;
                    }
                });
            });
        });

    if close {
        state.show_translate_guard_dialog = false;
    }

    if let Some(replace) = chosen_replace {
        start_translate_stage(app, ctx, state, replace);
    }
}
