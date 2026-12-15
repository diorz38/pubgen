//! Background translation job runner and page/table targeted in-place translation.

use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde_json::json;

use super::super::{
    PUBGEN_EN_TRANSLATED_LABEL, PUBGEN_EN_UNTRANSLATED_LABEL, PubgenState, detect_delimiter, effective_col, en_body_untranslated,
    file_en_same_as_file, parse_csv_content_with_delim, resolve_catalog_related_file, set_en_frame_label,
};
use super::glossary::{BpsGlossary, alias_en, apply_glossary_corrections, same_words, translatable_cell};
use super::setup_dialog::sorted_terms;
use super::{BackendConfig, backend_config_from_prefs};
use crate::DesignApp;
use designcraft_translate as translate;

// ---------------------------------------------------------------------------
// Background job
// ---------------------------------------------------------------------------

/// Units per worker batch, counted in *segments* (mirrors the provider client's chunk
/// size; small batches keep free-tier per-minute token limits from tripping).
pub(super) const BATCH_UNITS: usize = 32;

/// Characters of source text per request. The bigger-context endpoints (custom OpenAI-compatible,
/// local) take a lot more, and fewer requests also means fewer rate-limit waits; this ceiling is
/// what keeps a long review chapter from producing an answer the provider truncates.
pub(super) const BATCH_CHARS: usize = 8_000;

/// How many unusable units get the individual retry after a run (cost bound, not a quality knob).
pub(super) const MAX_RETRY_UNITS: usize = 40;

/// A unit's request texts: short cells stay whole, long review paragraphs become
/// sentence-bounded segments (the narrative path's `SEGMENT_MAX_WORDS` ceiling). A
/// whole 400-word paragraph in one request trips the provider's token ceiling and
/// kills the job mid-run.
pub(super) fn unit_segments(source: &str) -> Vec<String> {
    let segs = translate::segment(source);
    if segs.is_empty() { vec![source.trim().to_string()] } else { segs }
}

/// Why a unit's English never came back. Reported to the user instead of vanishing: a silently
/// dropped paragraph is what made the R03/R04 review pages look "still Indonesian" for days.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DropReason {
    NoAnswer = 0,
    TooShort = 1,
}

/// Rebuild one unit's English from its segment outputs: every segment must be back with some
/// words in it. Nothing else is a reason to throw the paragraph away — the figures were masked to
/// `[[n]]` placeholders and `restore_outputs` puts the original numbers back, so the model cannot
/// move a statistic and the editor is free to correct the wording by hand.
///
/// `source` is the MASKED request text (what the model was asked to translate).
pub(super) fn assembled_unit(source: &str, parts: &[Option<String>]) -> Result<String, DropReason> {
    let mut joined = String::new();
    for part in parts {
        let Some(t) = part.as_deref().map(str::trim) else {
            return Err(DropReason::NoAnswer);
        };
        if t.is_empty() {
            return Err(DropReason::NoAnswer);
        }
        if !joined.is_empty() {
            joined.push(' ');
        }
        joined.push_str(t);
    }
    if joined.is_empty() {
        return Err(DropReason::NoAnswer);
    }
    if joined.split_whitespace().count() * 2 < source.split_whitespace().count() {
        return Err(DropReason::TooShort); // the model answered with a fragment
    }
    Ok(joined)
}

/// "AI left 18 text(s) untranslated: 3 empty answer(s), 15 too short" — the one line that turns a
/// silent drop into something the user can act on.
pub(super) fn drop_note(dropped: &[(String, DropReason)]) -> String {
    if dropped.is_empty() {
        return String::new();
    }
    let mut counts = [0usize; 2];
    for (_, reason) in dropped {
        counts[*reason as usize] = counts[*reason as usize].saturating_add(1);
    }
    format!(
        "AI left {} text(s) untranslated: {} empty answer(s), {} too short — run Translate with AI again to retry them.",
        dropped.len(),
        counts[DropReason::NoAnswer as usize],
        counts[DropReason::TooShort as usize]
    )
}

/// How the flat segment list is cut into requests: `(start, len)` ranges of at most
/// `BATCH_UNITS` segments and at most `BATCH_CHARS` characters. A single segment longer than the
/// character budget still goes alone — splitting a paragraph mid-sentence translates worse than
/// one large request.
pub(super) fn request_ranges(flat: &[String]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < flat.len() {
        let mut len = 0usize;
        let mut chars = 0usize;
        while i + len < flat.len() && len < BATCH_UNITS {
            let c = flat.get(i + len).map_or(0, |s| s.chars().count());
            if len > 0 && chars.saturating_add(c) > BATCH_CHARS {
                break;
            }
            chars = chars.saturating_add(c);
            len += 1;
        }
        let len = len.max(1);
        out.push((i, len));
        i += len;
    }
    out
}

/// Units whose every segment has come back (progress reporting only).
pub(super) fn complete_units(spans: &[(usize, usize)], done: &[Option<String>]) -> usize {
    spans.iter().filter(|(start, len)| done.get(*start..*start + *len).is_some_and(|window| window.iter().all(Option::is_some))).count()
}

/// One background translation run over the collected units (ID source text → EN).
/// The receiver sits in an Arc<Mutex<_>> so the job can live in the panel's egui
/// temp state (Clone + Send + Sync) and be polled frame by frame.
#[derive(Clone, Debug)]
pub struct TranslateJob {
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) rx: Arc<std::sync::Mutex<std::sync::mpsc::Receiver<JobMsg>>>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) cancel: Arc<AtomicBool>,
    /// Glossary-draft mode: the units are Indonesian terms and the results fill the
    /// glossary's AI English column instead of the page-translation cache.
    pub(super) drafts: bool,
    pub done: usize,
    pub total: usize,
    pub finished: bool,
}

pub(super) enum JobMsg {
    Progress(usize, usize),
    /// Pairs + the note naming what could not be translated (empty when everything landed).
    Done(Vec<(String, String)>, String),
    /// Error message + everything already translated before the failure + the same note.
    Failed(String, Vec<(String, String)>, String),
}

impl TranslateJob {
    /// Spawn the worker for \`units\` (key = Indonesian source text) against the resolved
    /// backend. Native only: on wasm the AI features are off and the header button stays
    /// disabled.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn spawn(config: &BackendConfig, units: Vec<(String, String)>, glossary: Vec<(String, String)>, ctx: egui::Context) -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<JobMsg>();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_thread = cancel.clone();
        let total = units.len();
        let config = config.clone();
        let tx_thread = tx.clone();
        // Batch-by-batch from the worker: whatever finished before a Cancel or an
        // error is kept and reported, so a re-run only translates the rest.
        let spawned = std::thread::Builder::new().name("designcraft-translate".into()).spawn(move || {
            log::info!(
                "ai-translate: starting job provider={} model={} base_url={} units={} glossary={}",
                config.provider,
                config.model,
                config.base_url,
                total,
                glossary.len(),
            );
            let mut done_pairs: Vec<(String, String)> = Vec::new();
            // Every provider (Groq, custom endpoint, local server) speaks the same
            // OpenAI-compatible chat API; only the endpoint differs.
            let mut t = translate::OnlineTranslator::with_endpoint(&config.key, &config.model, &config.base_url);
            let mut err = None;
            // The flat list of segments is what `BATCH_UNITS` slices, so a batch stays
            // small even when its units are whole review paragraphs.
            // `(key, masked source, segments)`: the masked text is what the model was asked to
            // translate, so it is what the answer is checked against here. Comparing the key's
            // real numbers against an answer that still holds `[[0]]` placeholders never matched.
            let plan: Vec<(String, String, Vec<String>)> = units
                .into_iter()
                .map(|(key, source)| {
                    let segs = unit_segments(&source);
                    (key, source, segs)
                })
                .collect();
            let mut spans: Vec<(usize, usize)> = Vec::with_capacity(plan.len());
            let mut flat: Vec<String> = Vec::new();
            for (_, _, segs) in &plan {
                spans.push((flat.len(), segs.len()));
                flat.extend(segs.iter().cloned());
            }
            let mut done: Vec<Option<String>> = vec![None; flat.len()];
            for (base, len) in request_ranges(&flat) {
                if cancel_thread.load(std::sync::atomic::Ordering::Relaxed) {
                    err = Some(translate::TranslateError::Cancelled);
                    break;
                }
                let sources: Vec<String> = flat.get(base..base + len).unwrap_or(&[]).to_vec();
                match t.translate(
                    &sources,
                    translate::Lang::Indonesian,
                    translate::Lang::English,
                    Some(glossary.as_slice()),
                    &cancel_thread,
                    &mut |_, _| {},
                ) {
                    Ok(out) => {
                        log::info!("ai-translate: batch base={base} len={len} ok (returned={})", out.len());
                        for (i, o) in out.into_iter().enumerate() {
                            if let Some(slot) = done.get_mut(base + i) {
                                *slot = Some(o);
                            }
                        }
                        let _ = tx_thread.send(JobMsg::Progress(complete_units(&spans, &done), plan.len()));
                        ctx.request_repaint();
                    }
                    Err(e) => {
                        log::warn!("ai-translate: batch base={base} len={len} error: {e}");
                        // One batch the provider refused must not end the whole run: with 178
                        // texts and a 15-requests-per-minute cap, stopping at 8 of 178 threw away
                        // everything the user had already waited for. Keep the first error for the
                        // report and translate the remaining batches.
                        if matches!(e, translate::TranslateError::Cancelled) {
                            err = Some(e);
                            break;
                        }
                        if err.is_none() {
                            err = Some(e);
                        }
                        continue;
                    }
                }
            }
            let mut dropped: Vec<(String, DropReason)> = Vec::new();
            for ((key, masked, _), (start, len)) in plan.iter().zip(spans.iter()) {
                let parts = done.get(*start..*start + *len).unwrap_or(&[]);
                if parts.len() != *len {
                    continue; // the run stopped inside this unit; a re-run retries it
                }
                match assembled_unit(masked, parts) {
                    Ok(en) => done_pairs.push((key.clone(), en)),
                    Err(reason) => dropped.push((key.clone(), reason)),
                }
            }
            // One individual retry per unusable unit, before the drop is reported: a truncated or
            // fragmentary batch answer usually lands when asked alone. Bounded, so a provider that
            // keeps failing cannot multiply the run.
            if err.is_none() || !dropped.is_empty() {
                let mut still: Vec<(String, DropReason)> = Vec::new();
                let mut retried = 0usize;
                for (key, reason) in std::mem::take(&mut dropped) {
                    let Some((_, masked, segs)) = plan.iter().find(|(k, _, _)| *k == key) else {
                        still.push((key, reason));
                        continue;
                    };
                    if retried >= MAX_RETRY_UNITS {
                        still.push((key, reason));
                        continue;
                    }
                    retried = retried.saturating_add(1);
                    let mut parts: Vec<Option<String>> = Vec::with_capacity(segs.len());
                    for seg in segs {
                        let one = t.translate(
                            std::slice::from_ref(seg),
                            translate::Lang::Indonesian,
                            translate::Lang::English,
                            Some(glossary.as_slice()),
                            &cancel_thread,
                            &mut |_, _| {},
                        );
                        parts.push(one.ok().and_then(|mut o| if o.len() == 1 { o.pop() } else { None }));
                    }
                    match assembled_unit(masked, &parts) {
                        Ok(en) => done_pairs.push((key, en)),
                        Err(r) => still.push((key, r)),
                    }
                }
                dropped = still;
            }
            let note = drop_note(&dropped);
            log::info!(
                "ai-translate: job finished done={} dropped={} err={:?}",
                done_pairs.len(),
                dropped.len(),
                err.as_ref().map(ToString::to_string),
            );
            let outcome = err.map_or(Ok(()), Err);
            let _ = match outcome {
                Ok(()) => tx_thread.send(JobMsg::Done(done_pairs, note)),
                Err(e) => tx_thread.send(JobMsg::Failed(e.to_string(), done_pairs, note)),
            };
            ctx.request_repaint();
        });
        if spawned.is_err() {
            // The worker could not start: surface it as a normal job failure.
            let _ = tx.send(JobMsg::Failed("could not start the translation thread".into(), Vec::new(), String::new()));
        }
        Self { rx: Arc::new(std::sync::Mutex::new(rx)), cancel, drafts: false, done: 0, total, finished: false }
    }

    /// Whether this job was started in glossary-draft mode (filling AI suggestions into terms).
    pub fn is_drafts(&self) -> bool {
        self.drafts
    }

    /// Draft mode: the units are glossary terms (Indonesian → English) and the results
    /// fill the glossary's AI English column, not the page-translation cache.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn spawn_drafts(config: &BackendConfig, units: Vec<(String, String)>, glossary: Vec<(String, String)>, ctx: egui::Context) -> Self {
        let mut job = Self::spawn(config, units, glossary, ctx);
        job.drafts = true;
        job
    }

    #[cfg(target_arch = "wasm32")]
    pub fn spawn(_config: &BackendConfig, _units: Vec<(String, String)>, _glossary: Vec<(String, String)>, _ctx: egui::Context) -> Self {
        Self { drafts: false, done: 0, total: 0, finished: true }
    }

    /// Draft mode on the web build: nothing can run, so report the job as already finished.
    #[cfg(target_arch = "wasm32")]
    pub fn spawn_drafts(_config: &BackendConfig, _units: Vec<(String, String)>, _glossary: Vec<(String, String)>, _ctx: egui::Context) -> Self {
        Self { drafts: true, done: 0, total: 0, finished: true }
    }

    /// Drain progress messages; on Done, store the pairs into \`st.translations\` and
    /// report through the panel status lines. Returns true when the job finished OK.
    pub fn poll(&mut self, st: &mut PubgenState) -> bool {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = st;
            false
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let rx = self.rx.clone();
            let mut finished_ok = false;
            while let Ok(msg) = rx.lock().unwrap_or_else(std::sync::PoisonError::into_inner).try_recv() {
                match msg {
                    JobMsg::Progress(done, total) => {
                        self.done = done;
                        self.total = total;
                        let msg = format!("Translating with AI… {done}/{total}");
                        st.card1_status = Some((msg.clone(), true));
                        st.card3_status = Some((msg.clone(), true));
                        st.header_status = Some((msg, true));
                    }
                    JobMsg::Done(pairs, note) => {
                        if self.drafts {
                            let filled = pairs.iter().filter(|(k, en)| st.glossary.set_ai(k, en)).count();
                            let msg = format!("{filled} AI draft(s) filled from {} term(s) requested.", pairs.len());
                            st.header_status = Some((msg.clone(), true));
                            if let Some(d) = st.ai_dialog.as_mut() {
                                d.terms = sorted_terms(&st.glossary);
                                d.terms_status = Some((msg, true));
                            }
                        } else {
                            for (k, en) in pairs {
                                st.translations.insert(k.clone(), en.clone());
                                st.glossary.set_ai(&k, &en);
                            }
                            if !note.is_empty() {
                                // Never let a drop stay invisible: the caller logs this line.
                                eprintln!("pubgen ai: {note}");
                                st.header_status = Some((note, false));
                            }
                        }
                        self.finished = true;
                        finished_ok = true;
                    }
                    JobMsg::Failed(err, partial, note) => {
                        // Keep whatever finished before the failure/cancel; the caller
                        // clears the slice signature so the next run translates only the
                        // rest.
                        if self.drafts {
                            for (k, en) in partial {
                                st.glossary.set_ai(&k, &en);
                            }
                            if let Some(d) = st.ai_dialog.as_mut() {
                                d.terms = sorted_terms(&st.glossary);
                                d.terms_status = Some((format!("AI drafts stopped: {err} — click Fill AI Drafts again for the rest."), false));
                            }
                        } else {
                            for (k, en) in partial {
                                st.translations.insert(k.clone(), en.clone());
                                st.glossary.set_ai(&k, &en);
                            }
                        }
                        self.finished = true;
                        self.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                        let msg = format!(
                            "AI translation reached {}/{} text(s): {err} — run the same action again to translate the rest. {note}",
                            self.done, self.total
                        );
                        eprintln!("pubgen ai: {msg}");
                        // Both cards can start the job — both must show the failure.
                        st.card1_status = Some((msg.clone(), false));
                        st.card3_status = Some((msg.clone(), false));
                        st.header_status = Some((msg, false));
                    }
                }
            }
            finished_ok
        }
    }

    pub fn cancel(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

// ---------------------------------------------------------------------------
// Collect pass
// ---------------------------------------------------------------------------

/// Walk the same records the generator will generate and gather every Indonesian text,
/// deduped and order-stable: row titles, the cover headline lines (unless
/// \`ai_only_reviews\`), table cells from the rows' CSV files, and RTF narrative
/// paragraphs for rows whose \`file_en\` is blank or names the same file as \`file\`.
/// Returns (source) pairs — the key IS the source text.
pub fn collect_translation_units(st: &PubgenState) -> Vec<(String, String)> {
    let total = st.card1_records.len();
    let (start, end) = if st.card1_range_all {
        (0, total)
    } else {
        let from = st.card1_range_from.clamp(1, total).saturating_sub(1);
        let to = st.card1_range_to.clamp(from + 1, total);
        (from, to)
    };
    let file_col = effective_col(st.card1_file_col, &st.card1_headers, &["file", "filename"], 3);
    let file_en_col = effective_col(st.card1_file_en_col, &st.card1_headers, &["file_en", "fileen"], 6);

    let mut seen: HashMap<String, ()> = HashMap::new();
    let mut out: Vec<(String, String)> = Vec::new();
    let push = |out: &mut Vec<(String, String)>, seen: &mut HashMap<String, ()>, text: &str| {
        let t = text.trim();
        if t.is_empty() || !translatable_cell(t, &st.glossary) || seen.contains_key(t) {
            return;
        }
        seen.insert(t.to_string(), ());
        out.push((t.to_string(), t.to_string()));
    };

    for row in st.card1_records.get(start..end).unwrap_or(&[]) {
        let type_val = row.get(st.card1_type_col.min(2)).map(String::as_str).unwrap_or("").trim();
        let title_val = row.get(st.card1_title_col.min(2)).map(String::as_str).unwrap_or("").trim();
        if st.ai_only_reviews && !super::super::is_ulasan_type(type_val) {
            continue;
        }
        push(&mut out, &mut seen, title_val);
        let file_val = row.get(file_col).map(String::as_str).unwrap_or("").trim();
        let file_en_val = row.get(file_en_col).map(String::as_str).unwrap_or("").trim();
        let lower = file_val.to_ascii_lowercase();
        if lower.ends_with(".rtf") && file_en_same_as_file(file_val, file_en_val) {
            for para in rtf_paragraphs(st, file_val) {
                push(&mut out, &mut seen, &para);
            }
        } else if lower.ends_with(".csv") || (!lower.is_empty() && !lower.ends_with(".rtf")) {
            for cell in table_cells(st, file_val) {
                push(&mut out, &mut seen, &cell);
            }
        }
    }

    if !st.ai_only_reviews {
        push(&mut out, &mut seen, st.cover_title.trim());
        push(&mut out, &mut seen, st.cover_title2.trim());
    }
    out
}

fn rtf_paragraphs(st: &PubgenState, file_val: &str) -> Vec<String> {
    let Some(path) = resolve_catalog_related_file(&st.card1_path, file_val, "rtf") else {
        return Vec::new();
    };
    let Ok(bytes) = std::fs::read(&path) else {
        return Vec::new();
    };
    match designcraft_textimport::import("translate.rtf", &bytes) {
        Ok(imp) => imp.story.text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect(),
        Err(_) => Vec::new(),
    }
}

fn table_cells(st: &PubgenState, file_val: &str) -> Vec<String> {
    let Some(path) = resolve_catalog_related_file(&st.card1_path, file_val, "csv") else {
        return Vec::new();
    };
    let Ok(content) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let delim = detect_delimiter(&content);
    let matrix = parse_csv_content_with_delim(&content, delim);
    matrix.iter().flat_map(|row| row.iter()).filter(|c| translatable_cell(c, &st.glossary)).cloned().collect()
}

// ---------------------------------------------------------------------------
// BPS terminology glossary

/// A detected translatable RXX page: the frames the AI result will be written into.
#[derive(Debug, Clone)]
pub struct PageTarget {
    pub page_idx: usize,
    /// Frame with the italic "Chapter 01 ..." header line (textbox #3).
    pub en_header_fid: u64,
    /// Existing header prefix, e.g. "Chapter 01".
    pub header_prefix: String,
    /// The Indonesian chapter title text (textbox #2, e.g. "Geografi").
    pub id_title: String,
    /// The frame holding that title.
    pub title_fid: u64,
    /// The Indonesian body frame (left column).
    pub id_body_fid: u64,
    /// The English body frame (right column) — its paragraphs are replaced.
    pub en_body_fid: u64,
}

fn frame_text(app: &DesignApp, fid: u64) -> Option<String> {
    let active = app.session.active()?;
    let item = active.doc.item(designcraft_doc::ItemId(fid))?;
    let tf = item.text_frame()?;
    let story = active.doc.story(tf.story)?;
    Some(story.text.clone())
}

/// Detect the selected page as a translatable RXX review page: an EN header line
/// ("Chapter NN ..."), a "BAB NN" line, an Indonesian title line, and two side-by-side
/// body columns. Returns None for anything else.
pub fn detect_page_target(app: &DesignApp, page_idx: usize) -> Option<PageTarget> {
    let active = app.session.active()?;
    let (si, _pi) = active.doc.page_loc(page_idx)?;
    let spread = active.doc.spreads.get(si)?;

    let mut frames: Vec<(u64, f64, f64, String)> = Vec::new(); // id, y0, x0, text
    for it in &spread.items {
        if let Some(tf) = it.text_frame() {
            let text = active.doc.story(tf.story)?.text.clone();
            if !text.trim().is_empty() {
                frames.push((it.id.0, it.bounds().y0, it.bounds().x0, text));
            }
        }
    }

    // EN header: a short line starting with "Chapter".
    let (en_header_fid, en_header_text, en_header_y) = frames
        .iter()
        .find(|(_, _, _, t)| {
            let t = t.trim();
            t.len() < 80 && t.to_lowercase().starts_with("chapter")
        })
        .map(|(id, y, _, t)| (*id, t.trim().to_string(), *y))?;

    // BAB line: a two-word "BAB 01" / "CHAPTER 01" line.
    let bab_fid = frames
        .iter()
        .find(|(id, _, _, t)| {
            *id != en_header_fid && {
                let up = t.trim().to_uppercase();
                (up.starts_with("BAB ") || up.starts_with("CHAPTER ")) && up.split_whitespace().count() == 2
            }
        })
        .map(|(id, _, _, _)| *id)?;

    // ID title: the short line above the EN header that is not the BAB line.
    let (title_fid, id_title) = frames
        .iter()
        .filter(|(id, y, _, t)| *id != en_header_fid && *id != bab_fid && *y < en_header_y && t.trim().len() < 80)
        .max_by_key(|(_, y, _, _)| y.to_bits())
        .map(|(id, _, _, t)| (*id, t.trim().to_string()))?;

    // Body columns: text frames below the header, two side by side. A short review page has a
    // body well under the old 120-character floor, so only the tiny frames (page numbers,
    // folios) are filtered out here.
    let mut bodies: Vec<(u64, f64)> = frames
        .iter()
        .filter(|(id, y, _, t)| {
            *id != en_header_fid && *id != bab_fid && Some(*id) != Some(title_fid) && *y > en_header_y && t.trim().chars().count() > 20
        })
        .map(|(id, _, x, _)| (*id, *x))
        .collect();
    if bodies.len() < 2 {
        return None;
    }
    bodies.sort_by(|a, b| a.1.total_cmp(&b.1));
    let id_body_fid = bodies[0].0;
    let en_body_fid = bodies[bodies.len() - 1].0;

    let header_prefix = {
        let words: Vec<&str> = en_header_text.split_whitespace().collect();
        if words.len() >= 2 && words[0].to_lowercase() == "chapter" {
            format!("{} {}", words[0], words[1])
        } else {
            words.first().map(|w| (*w).to_string()).unwrap_or_default()
        }
    };

    Some(PageTarget { page_idx, en_header_fid, header_prefix, id_title, title_fid, id_body_fid, en_body_fid })
}

/// The page's Indonesian units: the title line plus each body paragraph.
pub fn collect_page_units(app: &DesignApp, target: &PageTarget) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut push = |t: &str| {
        let t = t.trim();
        if !t.is_empty() {
            out.push((t.to_string(), t.to_string()));
        }
    };
    if let Some(t) = frame_text(app, target.title_fid) {
        push(&t);
    }
    if let Some(body) = frame_text(app, target.id_body_fid) {
        for para in body.split('\n') {
            push(para);
        }
    }
    out
}

/// Write the AI results into the page: EN header line and right-column body —
/// paragraph by paragraph, preserving each paragraph's own style (heading2, body, …):
/// the paragraph table of contents is generated from those styles. A paragraph without
/// a translation keeps its Indonesian text.
pub fn apply_page_result(app: &mut DesignApp, st: &PubgenState, target: &PageTarget) -> usize {
    let map = &st.translations;

    // 1. EN header line (single paragraph): "Chapter 01 <translated title>".
    let en_title = map.get(target.id_title.trim()).map(String::as_str).filter(|s| !s.is_empty());
    let mut replaced = 0usize;
    if let Some(en) = en_title {
        replace_frame_text(app, target.en_header_fid, &format!("{} {en}", target.header_prefix));
        replaced += 1;
    }

    // 2. Right-column body: replace paragraph-by-paragraph so every paragraph keeps its
    //    own paragraph style (the paragraph TOC is generated from those styles).
    let body_replaced = replace_frame_paragraphs(app, target.en_body_fid, map, Some(target.id_body_fid));
    replaced += body_replaced;
    if body_replaced > 0 {
        // The English column now holds English, so it no longer owes a translation.
        set_en_frame_label(app, target.en_body_fid, PUBGEN_EN_TRANSLATED_LABEL);
    }
    replaced
}

/// Replace each paragraph of the frame whose trimmed text has a translation, keeping
/// every paragraph's own paragraph style. Returns the number of paragraphs replaced.
/// When a paragraph's own text is not in the memory, `id_fid`'s paragraph at the same
/// index supplies the key: the English column is initially a copy of the Indonesian one,
/// but soft wrapping (`\line`) can split it differently from the Indonesian `\par` runs.
fn replace_frame_paragraphs(app: &mut DesignApp, fid: u64, map: &HashMap<String, String>, id_fid: Option<u64>) -> usize {
    let snapshot = (|| -> Option<(designcraft_doc::StoryId, Vec<(usize, String, String)>)> {
        let active = app.session.active()?;
        let item = active.doc.item(designcraft_doc::ItemId(fid))?;
        let tf = item.text_frame()?;
        let sid = tf.story;
        let story = active.doc.story(sid)?;
        let mut v = Vec::new();
        for (i, r) in story.para_ranges().iter().enumerate() {
            let mut content = story.text.get(r.start..r.end)?.to_string();
            if content.ends_with('\n') {
                content.pop();
            }
            let style = story.paras.get(i).map(|p| p.style.clone()).unwrap_or_default();
            v.push((r.start, content, style));
        }
        Some((sid, v))
    })();
    let Some((sid, paras)) = snapshot else { return 0 };

    // The Indonesian column's paragraphs, by index, as fallback keys.
    let id_paras: Vec<String> =
        id_fid.and_then(|f| frame_text(app, f)).map(|t| t.split('\n').map(|p| p.trim().to_string()).collect()).unwrap_or_default();

    // Apply from the last paragraph backwards so earlier byte offsets stay valid.
    let mut replaced = 0usize;
    for (i, (start, content, _style)) in paras.iter().enumerate().rev() {
        let key = content.trim();
        let en = map
            .get(key)
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .or_else(|| id_paras.get(i).and_then(|k| map.get(k)).map(String::as_str).filter(|s| !s.is_empty()));
        let Some(en) = en else {
            continue;
        };
        let _ = app.run("text.select", json!({"story": sid, "anchor": *start, "focus": start + content.len()}));
        let _ = app.run("text.insert", json!({"text": en}));
        replaced += 1;
    }
    replaced
}

/// Replace the whole story of a frame with text (paragraphs on \n). Single-paragraph
/// frames only — the paragraph style is kept because the frame has one paragraph.
fn replace_frame_text(app: &mut DesignApp, fid: u64, text: &str) {
    let Some(active) = app.session.active() else { return };
    let Some(item) = active.doc.item(designcraft_doc::ItemId(fid)) else { return };
    let Some(tf) = item.text_frame() else { return };
    let sid = tf.story;
    let len = active.doc.story(sid).map(|s| s.text.len()).unwrap_or(0);
    let _ = active;
    if len == 0 {
        return;
    }
    let _ = app.run("text.select", json!({"story": sid, "anchor": 0, "focus": len}));
    let _ = app.run("text.insert", json!({"text": text}));
}

// ---------------------------------------------------------------------------
// Table page-targeted translation (select a generated Table page, translate in place)
// ---------------------------------------------------------------------------

/// A detected translatable Table page: title frame, table frame, and notes/source frame.
#[derive(Debug, Clone)]
pub struct TablePageTarget {
    pub page_idx: usize,
    /// Frame holding the table title (above the table), if any.
    pub title_fid: Option<u64>,
    /// Frame holding the Table.
    pub table_fid: u64,
    /// Story ID of the Table.
    pub table_sid: designcraft_doc::StoryId,
    /// Table ID within that story.
    pub table_id: u64,
    /// Frame holding the notes / sources footnotes (below the table), if any.
    pub notes_fid: Option<u64>,
}

/// Returns true if the text only represents a table kicker ("Tabel", "Table", "Tabel\nTable") or a number ("02.01", "1.1").
pub fn is_pure_kicker_or_num(text: &str) -> bool {
    let t = text.trim();
    let lower = t.to_lowercase();
    let kicker_words = ["tabel", "table"];
    let lines: Vec<&str> = lower.lines().flat_map(|l| l.split(['\u{2028}', '/'])).map(str::trim).filter(|s| !s.is_empty()).collect();
    if !lines.is_empty() && lines.iter().all(|l| kicker_words.contains(l)) {
        return true;
    }
    if t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ' ' | '-' | '(' | ')')) {
        return true;
    }
    let words: Vec<&str> = t.split_whitespace().collect();
    if words.len() == 2
        && kicker_words.contains(&words[0].to_lowercase().as_str())
        && words[1].chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-'))
    {
        return true;
    }
    false
}

/// Detect the selected page as a translatable Table page.
pub fn detect_table_page_target(app: &DesignApp, page_idx: usize) -> Option<TablePageTarget> {
    let active = app.session.active()?;
    let (si, pi) = active.doc.page_loc(page_idx)?;
    let spread = active.doc.spreads.get(si)?;
    let page = spread.pages.get(pi)?;
    let page_bounds = page.bounds();

    let is_on_this_page = |b: designcraft_geom::Rect| -> bool {
        if spread.pages.len() <= 1 {
            return true;
        }
        let mid_x = (b.x0 + b.x1) / 2.0;
        mid_x >= page_bounds.x0 - 5.0 && mid_x <= page_bounds.x1 + 5.0
    };

    // 1. Locate the table item on this page
    let mut table_item = None;
    for it in &spread.items {
        let b = it.bounds();
        if !is_on_this_page(b) {
            continue;
        }
        if let Some(tf) = it.text_frame()
            && let Some(story) = active.doc.story(tf.story)
            && let Some((&tid, _)) = story.tables.iter().next()
        {
            table_item = Some((it.id.0, tf.story, tid, b));
            break;
        }
    }
    let (table_fid, table_sid, table_id, table_bounds) = table_item?;

    // 2. Locate title frame on this page (located above the table)
    let mut title_fid = None;
    let mut best_score = -1.0;
    for it in &spread.items {
        if it.id.0 == table_fid {
            continue;
        }
        let b = it.bounds();
        if !is_on_this_page(b) {
            continue;
        }
        if b.y0 >= table_bounds.y0 {
            continue;
        }
        if let Some(tf) = it.text_frame()
            && let Some(story) = active.doc.story(tf.story)
        {
            let text = story.text.trim();
            if text.is_empty() || is_pure_kicker_or_num(text) {
                continue;
            }
            let lower_lbl = it.label.to_lowercase();
            let mut score = b.width();
            if lower_lbl.contains("title") || lower_lbl.contains("judul") {
                score += 1000.0;
            }
            let dist = (table_bounds.y0 - b.y1).abs();
            score -= (dist / 10.0).min(50.0);
            if score > best_score {
                best_score = score;
                title_fid = Some(it.id.0);
            }
        }
    }

    // 3. Locate notes/source frame on this page (located below the table)
    let mut notes_fid = None;
    for it in &spread.items {
        if it.id.0 == table_fid || Some(it.id.0) == title_fid {
            continue;
        }
        let b = it.bounds();
        if !is_on_this_page(b) {
            continue;
        }
        if b.y0 >= table_bounds.y0 - 5.0
            && let Some(tf) = it.text_frame()
            && let Some(story) = active.doc.story(tf.story)
        {
            let text = story.text.trim();
            let lower = text.to_lowercase();
            let lower_lbl = it.label.to_lowercase();
            if lower.starts_with("sumber")
                || lower.starts_with("source")
                || lower.starts_with("keterangan")
                || lower.starts_with("ket.")
                || lower.starts_with("ket ")
                || lower.starts_with("ket:")
                || lower == "ket"
                || lower.starts_with("catatan")
                || lower.starts_with("note")
                || lower_lbl.contains("note")
                || lower_lbl.contains("footnote")
            {
                notes_fid = Some(it.id.0);
                break;
            }
        }
    }

    Some(TablePageTarget { page_idx, title_fid, table_fid, table_sid, table_id, notes_fid })
}

/// Helper to parse catalog or table title into (clean_title, Option<prefix>).
/// e.g. "Tabel 01.01 Luas Daerah..." -> ("Luas Daerah...", Some("Tabel 01.01"))
pub fn extract_table_title_parts(title: &str) -> (String, Option<String>) {
    let trimmed = title.trim();
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() >= 3 && (words[0].eq_ignore_ascii_case("tabel") || words[0].eq_ignore_ascii_case("table")) {
        let prefix = format!("{} {}", words[0], words[1]);
        if let Some(rest) = trimmed.strip_prefix(&prefix) {
            return (rest.trim().to_string(), Some(prefix));
        }
    }
    (trimmed.to_string(), None)
}

/// Helper to parse a single line from a table note or source textbox into (label, colon, content).
pub fn parse_note_line(line: &str) -> (String, String, String) {
    if line.contains('\t') {
        let parts: Vec<&str> = line.split('\t').collect();
        let label = parts.first().unwrap_or(&"").trim().to_string();
        let colon = parts.get(1).unwrap_or(&":").trim().to_string();
        let content = parts.get(2..).map(|p| p.join("\t")).unwrap_or_default().trim().to_string();
        (label, colon, content)
    } else if let Some((l, c)) = line.split_once(':') {
        (l.trim().to_string(), ":".to_string(), c.trim().to_string())
    } else {
        (line.trim().to_string(), ":".to_string(), String::new())
    }
}

/// Helper to get translated note elements for a given (label, colon, content).
pub fn translate_note_item(
    label: &str,
    colon: &str,
    content: &str,
    map: &HashMap<String, String>,
    glossary: &BpsGlossary,
) -> (String, String, String) {
    let lower = label.to_lowercase();
    let label_en = if let Some(en) = glossary.lookup(label) {
        en.to_string()
    } else if lower.starts_with("keterangan")
        || lower.starts_with("ket.")
        || lower.starts_with("ket ")
        || lower.starts_with("ket:")
        || lower == "ket"
        || lower.starts_with("catatan")
    {
        "Note".to_string()
    } else if lower.starts_with("sumber") {
        "Source".to_string()
    } else {
        map.get(label.trim()).cloned().unwrap_or_else(|| label.to_string())
    };

    let colon_en = colon.to_string();

    let content_trimmed = content.trim();
    let content_en = if content_trimmed == "-" || content_trimmed.is_empty() {
        content.to_string()
    } else if let Some(official) = glossary.lookup(content_trimmed) {
        official.to_string()
    } else if let Some(ai_tr) = map.get(content_trimmed) {
        ai_tr.clone()
    } else if let Some(stripped) = content_trimmed.strip_prefix("N/A : ").or_else(|| content_trimmed.strip_prefix("N/A: ")) {
        let rest = stripped.trim();
        let rest_en = glossary.lookup(rest).map(|s| s.to_string()).or_else(|| map.get(rest).cloned()).unwrap_or_else(|| rest.to_string());
        format!("N/A : {rest_en}")
    } else if let Some(stripped) = content_trimmed.strip_prefix("Badan Pusat Statistik, ") {
        let bps_en = glossary.lookup("Badan Pusat Statistik").unwrap_or("BPS-Statistics Indonesia");
        let rest = stripped.trim();
        let rest_en = glossary.lookup(rest).map(|s| s.to_string()).or_else(|| map.get(rest).cloned()).unwrap_or_else(|| rest.to_string());
        format!("{bps_en}, {rest_en}")
    } else if let Some(stripped) = content_trimmed.strip_prefix("BPS, ") {
        let bps_en = glossary.lookup("Badan Pusat Statistik").unwrap_or("BPS-Statistics Indonesia");
        let rest = stripped.trim();
        let rest_en = glossary.lookup(rest).map(|s| s.to_string()).or_else(|| map.get(rest).cloned()).unwrap_or_else(|| rest.to_string());
        format!("{bps_en}, {rest_en}")
    } else if content_trimmed.contains('/') {
        let parts: Vec<String> = content_trimmed
            .split('/')
            .map(|p| {
                let pt = p.trim();
                glossary.lookup(pt).map(|s| s.to_string()).or_else(|| map.get(pt).cloned()).unwrap_or_else(|| pt.to_string())
            })
            .collect();
        parts.join("/")
    } else {
        content.to_string()
    };

    (label_en, colon_en, content_en)
}

/// Collect translatable units from a table page.
pub fn collect_table_page_units(app: &DesignApp, target: &TablePageTarget, glossary: &BpsGlossary) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut seen: HashMap<String, ()> = HashMap::new();
    let push = |out: &mut Vec<(String, String)>, seen: &mut HashMap<String, ()>, t: &str| {
        let t = t.trim();
        if t.is_empty() || seen.contains_key(t) {
            return;
        }
        seen.insert(t.to_string(), ());
        out.push((t.to_string(), t.to_string()));
    };

    // 1. Title
    if let Some(fid) = target.title_fid
        && let Some(text) = frame_text(app, fid)
    {
        let lines: Vec<&str> = text.split(['\n', '\u{2028}']).map(str::trim).filter(|s| !s.is_empty()).collect();
        if let Some(first) = lines.first() {
            let (clean_title, _) = extract_table_title_parts(first);
            if translatable_cell(&clean_title, glossary) {
                push(&mut out, &mut seen, &clean_title);
            }
            if clean_title != *first && translatable_cell(first, glossary) {
                push(&mut out, &mut seen, first);
            }
        }
    }

    // 2. Table cells
    if let Some(active) = app.session.active()
        && let Some(story) = active.doc.story(target.table_sid)
        && let Some(table) = story.tables.get(&target.table_id)
    {
        let (nr, nc) = (table.nrows(), table.ncols());
        for r in 0..nr {
            for c in 0..nc {
                if let Some(cell) = table.cell(r, c) {
                    let text = cell.text.text.trim();
                    if text.is_empty() || text.contains('\n') || text.contains('\u{2028}') || text.contains(" / ") {
                        continue;
                    }
                    if translatable_cell(text, glossary) {
                        push(&mut out, &mut seen, text);
                    }
                }
            }
        }
    }

    // 3. Notes / footnotes content
    if let Some(fid) = target.notes_fid
        && let Some(text) = frame_text(app, fid)
    {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let (label, _, content) = parse_note_line(line);
            let lower_lbl = label.to_lowercase();
            if lower_lbl.starts_with("source") || lower_lbl.starts_with("note") {
                continue;
            }
            let c_trimmed = content.trim();
            if !c_trimmed.is_empty() && c_trimmed != "-" && translatable_cell(c_trimmed, glossary) {
                push(&mut out, &mut seen, c_trimmed);
            }
        }
    }

    out
}

fn story_is_bold(story: &designcraft_doc::Story) -> bool {
    story.chars.iter().any(|r| r.format.over.font_style.as_deref().is_some_and(|s| s.to_lowercase().contains("bold")))
}

/// Apply AI translation result in place onto a detected Table page:
/// - Title: new line Italic
/// - Table Header, Footer, and Category cells: in same cell new line [italic]
/// - Footnotes / Notes: next row [italic] for each line
pub fn apply_table_page_result(app: &mut DesignApp, st: &PubgenState, target: &TablePageTarget) -> usize {
    let map = &st.translations;
    let mut total_replaced = 0usize;

    // 1. Table Title (New line Italic)
    if let Some(fid) = target.title_fid
        && let Some(text) = frame_text(app, fid)
    {
        let lines: Vec<&str> = text.split(['\n', '\u{2028}']).collect();
        let first_line = lines.first().copied().unwrap_or(text.as_str()).trim();
        let (clean_title, prefix_opt) = extract_table_title_parts(first_line);
        let en_opt = map
            .get(&clean_title)
            .or_else(|| map.get(first_line))
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .filter(|s| !same_words(first_line, s));
        if let Some(en) = en_opt {
            let en_line = match prefix_opt {
                Some(p) => {
                    let p_en = if p.to_lowercase().starts_with("tabel") { p.replacen("Tabel", "Table", 1).replacen("tabel", "Table", 1) } else { p };
                    format!("{p_en} {en}")
                }
                None => en.to_string(),
            };
            let combined = format!("{first_line}\n{en_line}");
            let len = text.len();
            if let Some(active) = app.session.active()
                && let Some(item) = active.doc.item(designcraft_doc::ItemId(fid))
                && let Some(tf) = item.text_frame()
            {
                let sid = tf.story;
                let is_bold = active.doc.story(sid).map(story_is_bold).unwrap_or(false);

                let _ = app.run("text.select", json!({"story": sid.0, "anchor": 0, "focus": len}));
                let _ = app.run("text.insert", json!({"text": combined}));

                // Format line 2 as Italic
                let _ = app.session.edit(|doc, _| {
                    if let Some(story) = doc.story_mut(sid)
                        && let Some(pos) = story.text.find('\n').or_else(|| story.text.find('\u{2028}'))
                    {
                        let start = pos + 1;
                        let end = story.text.len();
                        if start < end {
                            story.format_chars(start..end, |f| {
                                f.over.font_style = Some(if is_bold { "Bold Italic".to_string() } else { "Italic".to_string() });
                            });
                            story.rev += 1;
                        }
                    }
                    Ok(serde_json::Value::Null)
                });

                // Auto-fit title frame height
                if let Some(active) = app.session.active() {
                    let cs = designcraft_compose::compose_story(&active.doc, sid, &Default::default());
                    let h = cs.frames.first().map(|f| f.content_height).unwrap_or(40.0);
                    let fit_h = (h + 4.0).max(24.0);
                    let _ = app.session.edit(|doc, _| {
                        if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid)) {
                            let rect = it.bounds();
                            it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(rect.x0, rect.y0, rect.x1, rect.y0 + fit_h));
                        }
                        Ok(serde_json::Value::Null)
                    });
                }

                total_replaced += 1;
            }
        }
    }

    // 2. Table Cells (in same cell new line [italic])
    let mut replaced_cells = 0usize;
    let _ = app.session.edit(|doc, _| {
        let Some(story) = doc.story_mut(target.table_sid) else {
            return Ok(serde_json::Value::Null);
        };
        let Some(table_arc) = story.tables.get_mut(&target.table_id) else {
            return Ok(serde_json::Value::Null);
        };
        let table = std::sync::Arc::make_mut(table_arc);
        let (nr, nc) = (table.nrows(), table.ncols());
        for r in 0..nr {
            for c in 0..nc {
                let Some(cell) = table.cell_mut(r, c) else {
                    continue;
                };
                let cur = cell.text.text.trim().to_string();
                if cur.is_empty() || cur.contains('\n') || cur.contains('\u{2028}') || cur.contains(" / ") {
                    continue;
                }
                let en_opt = alias_en(&cur, &st.glossary).map(|s| s.to_string()).or_else(|| map.get(&cur).cloned());
                if let Some(en) = en_opt
                    && !en.is_empty()
                    && !same_words(&cur, &en)
                {
                    let is_bold = story_is_bold(&cell.text);
                    let insert_pos = cell.text.len();
                    let en_str = format!("\n{en}");
                    cell.text.insert(insert_pos, &en_str);
                    let en_start = insert_pos + 1;
                    let en_end = cell.text.len();
                    if en_start < en_end {
                        cell.text.format_chars(en_start..en_end, |f| {
                            f.over.font_style = Some(if is_bold { "Bold Italic".to_string() } else { "Italic".to_string() });
                        });
                    }
                    replaced_cells += 1;
                }
            }
        }
        Ok(serde_json::Value::Null)
    });
    total_replaced += replaced_cells;

    // 2b. Auto-fit table frame height and shift notes if necessary
    let mut table_new_y1 = None;
    if let Some(active) = app.session.active() {
        let (si, pi) = active.doc.page_loc(target.page_idx).unwrap_or((0, 0));
        let margin_y1 = active.doc.spreads.get(si).and_then(|s| s.pages.get(pi)).map(|p| p.margin_rect().y1).unwrap_or(800.0);
        let notes_reserve = if target.notes_fid.is_some() { 50.0 } else { 0.0 };
        let max_table_y1 = (margin_y1 - notes_reserve).max(60.0);

        let mut test_doc = (*active.doc).clone();
        if let Some(rect) = test_doc.item(designcraft_doc::ItemId(target.table_fid)).map(|it| it.bounds()) {
            if let Some(it) = test_doc.item_mut(designcraft_doc::ItemId(target.table_fid)) {
                it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(rect.x0, rect.y0, rect.x1, rect.y0 + 10000.0));
            }
            let cs = designcraft_compose::compose_story(&test_doc, target.table_sid, &Default::default());
            let measured_h = cs.frames.first().and_then(|f| f.tables.first().map(|t| t.rect.height()).or(Some(f.content_height)));

            if let Some(th) = measured_h {
                let (inset_top, inset_bottom) = test_doc
                    .item(designcraft_doc::ItemId(target.table_fid))
                    .and_then(|it| it.text_frame())
                    .map(|tf| (tf.options.inset[0], tf.options.inset[2]))
                    .unwrap_or((0.0, 0.0));
                let total_needed = th + inset_top + inset_bottom + 6.0;

                let title_bottom = target.title_fid.and_then(|fid| active.doc.item(designcraft_doc::ItemId(fid))).map(|it| it.bounds().y1);
                let table_y0 = if let Some(tb) = title_bottom { rect.y0.max(tb + 6.0) } else { rect.y0 };

                let fit_h = total_needed.min(max_table_y1 - table_y0).max(40.0);
                let new_y1 = table_y0 + fit_h;
                let _ = app.session.edit(|doc, _| {
                    if let Some(it) = doc.item_mut(designcraft_doc::ItemId(target.table_fid)) {
                        it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(rect.x0, table_y0, rect.x1, new_y1));
                    }
                    Ok(serde_json::Value::Null)
                });
                table_new_y1 = Some(new_y1);
            }
        }
    }

    // 3. Notes and Sources Footnotes Textbox
    let mut notes_updated = false;
    if let Some(fid) = target.notes_fid
        && let Some(text) = frame_text(app, fid)
    {
        let mut lines_out: Vec<(String, bool)> = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let (label, colon, content) = parse_note_line(line);
            let lower_lbl = label.to_lowercase();
            // If it's already an English line that was generated earlier, skip it
            if lower_lbl.starts_with("source") || lower_lbl.starts_with("note") {
                continue;
            }
            let (label_en, colon_en, content_en) = translate_note_item(&label, &colon, &content, map, &st.glossary);
            let has_tab = line.contains('\t');
            let id_line = if has_tab {
                if content.is_empty() { format!("{label}\t{colon}") } else { format!("{label}\t{colon}\t{content}") }
            } else {
                if content.is_empty() { format!("{label} {colon}") } else { format!("{label} {colon} {content}") }
            };
            let en_line = if has_tab {
                if content_en.is_empty() { format!("{label_en}\t{colon_en}") } else { format!("{label_en}\t{colon_en}\t{content_en}") }
            } else {
                if content_en.is_empty() { format!("{label_en} {colon_en}") } else { format!("{label_en} {colon_en} {content_en}") }
            };
            lines_out.push((id_line, false));
            lines_out.push((en_line, true));
        }

        if !lines_out.is_empty()
            && let Some(active) = app.session.active()
            && let Some(item) = active.doc.item(designcraft_doc::ItemId(fid))
            && let Some(tf) = item.text_frame()
        {
            let sid = tf.story;
            let orig_len = text.len();
            let full_text = lines_out.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>().join("\n");

            let _ = app.run("text.select", json!({"story": sid.0, "anchor": 0, "focus": orig_len}));
            let _ = app.run("text.insert", json!({"text": full_text}));

            let _ = app.session.edit(|doc, _| {
                if let Some(story) = doc.story_mut(sid) {
                    let ranges = story.para_ranges();
                    for (idx, (_, is_italic)) in lines_out.iter().enumerate() {
                        if let Some(r) = ranges.get(idx) {
                            story.format_chars(r.start..r.end, |f| {
                                f.over.size = Some(8.5);
                                f.over.font_style = Some(if *is_italic { "Italic".to_string() } else { "Regular".to_string() });
                            });
                        }
                    }
                    story.rev += 1;
                }
                Ok(serde_json::Value::Null)
            });

            // Fit note frame height and reposition below the table
            if let Some(active) = app.session.active() {
                let (si, pi) = active.doc.page_loc(target.page_idx).unwrap_or((0, 0));
                let margin_y1 = active.doc.spreads.get(si).and_then(|s| s.pages.get(pi)).map(|p| p.margin_rect().y1).unwrap_or(800.0);

                let mut test_doc = (*active.doc).clone();
                let old_rect = test_doc.item(designcraft_doc::ItemId(fid)).map(|it| it.bounds()).unwrap_or(designcraft_geom::Rect::ZERO);
                if let Some(it) = test_doc.item_mut(designcraft_doc::ItemId(fid)) {
                    it.path =
                        designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(old_rect.x0, old_rect.y0, old_rect.x1, old_rect.y0 + 2000.0));
                }
                let cs = designcraft_compose::compose_story(&test_doc, sid, &Default::default());
                let h = cs.frames.first().map(|f| f.content_height).unwrap_or(lines_out.len() as f64 * 16.0);
                let fit_h = (h + 6.0).max(lines_out.len() as f64 * 14.0 + 8.0).max(24.0);

                let _ = app.session.edit(|doc, _| {
                    if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid)) {
                        let rect = it.bounds();
                        let target_y0 = if let Some(tbl_y1) = table_new_y1 { (tbl_y1 + 8.0).min(margin_y1 - fit_h) } else { rect.y0 };
                        it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(rect.x0, target_y0, rect.x1, target_y0 + fit_h));
                    }
                    Ok(serde_json::Value::Null)
                });
            }

            notes_updated = true;
            total_replaced += 1;
        }
    }

    // If notes frame exists but was not updated above, ensure it is still pushed below resized table
    if !notes_updated
        && let Some(fid) = target.notes_fid
        && let Some(tbl_y1) = table_new_y1
        && let Some(active) = app.session.active()
    {
        let (si, pi) = active.doc.page_loc(target.page_idx).unwrap_or((0, 0));
        let margin_y1 = active.doc.spreads.get(si).and_then(|s| s.pages.get(pi)).map(|p| p.margin_rect().y1).unwrap_or(800.0);
        let _ = app.session.edit(|doc, _| {
            if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid)) {
                let rect = it.bounds();
                if rect.y0 < tbl_y1 + 6.0 {
                    let fit_h = rect.height().max(24.0);
                    let target_y0 = (tbl_y1 + 8.0).min(margin_y1 - fit_h);
                    it.path = designcraft_geom::shapes::rectangle(designcraft_geom::Rect::new(rect.x0, target_y0, rect.x1, target_y0 + fit_h));
                }
            }
            Ok(serde_json::Value::Null)
        });
    }

    total_replaced
}

/// Translates the currently active/selected page in place using AI or cached translations.
/// Automatically detects whether the page contains an RXX review chapter or an XX_XX data table.
pub fn execute_translate_selected_page(app: &mut DesignApp, st: &mut PubgenState, ctx: egui::Context) {
    let lang = app.ui.language.clone();
    let page_idx = app.session.active().and_then(|s| s.selection.page).or_else(|| crate::canvas::current_page(app));
    let Some(page_idx) = page_idx else {
        log::warn!("ai-translate: execute_translate_selected_page: no active page selected");
        st.header_status = Some((crate::i18n::tr(&lang, "No active page selected.").to_string(), false));
        return;
    };
    let review_target = detect_page_target(app, page_idx);
    let table_target = detect_table_page_target(app, page_idx);
    log::info!("ai-translate: selected page={page_idx} review_target={} table_target={}", review_target.is_some(), table_target.is_some());

    if let Some(target) = table_target {
        let mut units = collect_table_page_units(app, &target, &st.glossary);
        units.retain(|(k, _)| !st.translations.contains_key(k));
        if let Some(config) = backend_config_from_prefs(app) {
            if !units.is_empty() {
                st.ai_table_target = Some(target);
                let terms = st.glossary.prompt_pairs();
                st.translate_job = Some(TranslateJob::spawn(&config, units, terms, ctx));
                st.header_status = Some((crate::i18n::tr(&lang, "Translating table page with AI…").to_string(), true));
            } else {
                apply_table_page_result(app, st, &target);
                st.header_status = Some((crate::i18n::tr(&lang, "Table page translated from cache.").to_string(), true));
            }
        } else if units.is_empty() {
            apply_table_page_result(app, st, &target);
            st.header_status = Some((crate::i18n::tr(&lang, "Table page translated from cache.").to_string(), true));
        } else {
            st.header_status = Some((crate::i18n::tr(&lang, "AI translation: no backend configured — open Setup to configure API key.").to_string(), false));
        }
    } else if let Some(target) = review_target {
        let mut units = collect_page_units(app, &target);
        units.retain(|(k, _)| !st.translations.contains_key(k));
        if let Some(config) = backend_config_from_prefs(app) {
            st.ai_page_target = Some(target.clone());
            let terms = st.glossary.prompt_pairs();
            st.translate_job = Some(TranslateJob::spawn(&config, units, terms, ctx));
            st.header_status = Some((crate::i18n::tr(&lang, "Translating review page with AI…").to_string(), true));
        } else if units.is_empty() {
            apply_page_result(app, st, &target);
            st.header_status = Some((crate::i18n::tr(&lang, "Review page translated from cache.").to_string(), true));
        } else {
            st.header_status = Some((crate::i18n::tr(&lang, "AI translation: no backend configured — open Setup to configure API key.").to_string(), false));
        }
    } else {
        st.header_status = Some((crate::i18n::tr(&lang, "Selected page is not a recognized Review or Table page.").to_string(), false));
    }
}

/// Batch translates all detected table pages within the specified page range `[from..=to_inclusive]` (0-indexed).
pub fn execute_translate_table_range(app: &mut DesignApp, st: &mut PubgenState, from: usize, to_inclusive: usize, ctx: egui::Context) {
    let lang = app.ui.language.clone();
    let mut targets = Vec::new();
    for p in from..=to_inclusive {
        if let Some(t) = detect_table_page_target(app, p) {
            targets.push(t);
        }
    }
    if targets.is_empty() {
        st.header_status = Some((crate::i18n::tr(&lang, "No table pages found in selected range.").to_string(), false));
        return;
    }
    let mut all_units = Vec::new();
    for t in &targets {
        all_units.extend(collect_table_page_units(app, t, &st.glossary));
    }
    all_units.retain(|(k, _)| !st.translations.contains_key(k));
    all_units.sort_by(|a, b| a.0.cmp(&b.0));
    all_units.dedup_by(|a, b| a.0 == b.0);

    if let Some(config) = backend_config_from_prefs(app) {
        if !all_units.is_empty() {
            st.ai_table_targets_batch = targets;
            let terms = st.glossary.prompt_pairs();
            st.translate_job = Some(TranslateJob::spawn(&config, all_units, terms, ctx));
            st.header_status = Some((crate::i18n::tr(&lang, "Translating table pages with AI…").to_string(), true));
        } else {
            let mut count = 0;
            for t in &targets {
                count += apply_table_page_result(app, st, t);
            }
            st.header_status = Some((crate::i18n::tr(&lang, "{count} table item(s) across {pages} page(s) translated from cache.").replace("{count}", &count.to_string()).replace("{pages}", &targets.len().to_string()), true));
        }
    } else if all_units.is_empty() {
        let mut count = 0;
        for t in &targets {
            count += apply_table_page_result(app, st, t);
        }
        st.header_status = Some((crate::i18n::tr(&lang, "{count} table item(s) across {pages} page(s) translated from cache.").replace("{count}", &count.to_string()).replace("{pages}", &targets.len().to_string()), true));
    } else {
        st.header_status = Some((crate::i18n::tr(&lang, "AI translation: no backend configured — open Setup to configure API key.").to_string(), false));
    }
}

/// Every review page whose English column still shows the copied Indonesian body: the frame was
/// labelled by the generator, or the two body columns hold the same text (a copy made before the
/// labels existed).
pub fn collect_untranslated_review_targets(app: &DesignApp) -> Vec<PageTarget> {
    let Some(active) = app.session.active() else { return Vec::new() };
    let mut out = Vec::new();
    for p in 0..active.doc.page_count() {
        let Some(target) = detect_page_target(app, p) else { continue };
        let labeled = active.doc.item(designcraft_doc::ItemId(target.en_body_fid)).is_some_and(|it| it.label == PUBGEN_EN_UNTRANSLATED_LABEL);
        if labeled
            || en_body_untranslated(
                &frame_text(app, target.id_body_fid).unwrap_or_default(),
                &frame_text(app, target.en_body_fid).unwrap_or_default(),
            )
        {
            out.push(target);
        }
    }
    out
}

/// Translate every review page whose English column shows the copied Indonesian body — the action
/// that turns the "copied to keep the layout" state into real English, in one job.
pub fn execute_translate_untranslated_reviews(app: &mut DesignApp, st: &mut PubgenState, ctx: egui::Context) {
    let lang = app.ui.language.clone();
    let targets = collect_untranslated_review_targets(app);
    log::info!("ai-translate: untranslated review targets={}", targets.len());
    if targets.is_empty() {
        st.header_status = Some((crate::i18n::tr(&lang, "No review page is showing untranslated Indonesian.").to_string(), true));
        return;
    }
    let mut all_units = Vec::new();
    for t in &targets {
        all_units.extend(collect_page_units(app, t));
    }
    all_units.retain(|(k, _)| !st.translations.contains_key(k));
    all_units.sort_by(|a, b| a.0.cmp(&b.0));
    all_units.dedup_by(|a, b| a.0 == b.0);

    if !all_units.is_empty() {
        let Some(config) = backend_config_from_prefs(app) else {
            st.header_status = Some((crate::i18n::tr(&lang, "AI translation: no backend configured — open Setup to configure API key.").to_string(), false));
            return;
        };
        let terms = st.glossary.prompt_pairs();
        st.translate_job = Some(TranslateJob::spawn(&config, all_units, terms, ctx));
        st.ai_page_targets_batch = targets;
        st.header_status = Some((crate::i18n::tr(&lang, "Translating review pages with AI...").to_string(), true));
        return;
    }
    let count: usize = targets.iter().map(|t| apply_page_result(app, st, t)).sum();
    st.header_status = Some((crate::i18n::tr(&lang, "{count} item(s) across {pages} review page(s) translated from cache.").replace("{count}", &count.to_string()).replace("{pages}", &targets.len().to_string()), true));
}

/// Applies glossary terms to existing translations on the active review or table page.
pub fn execute_fix_terms(app: &mut DesignApp, st: &mut PubgenState) {
    let lang = app.ui.language.clone();
    let page_idx = app.session.active().and_then(|s| s.selection.page).or_else(|| crate::canvas::current_page(app));
    let Some(page_idx) = page_idx else {
        return;
    };
    let review_target = detect_page_target(app, page_idx);
    let table_target = detect_table_page_target(app, page_idx);
    let (corrected, recheck) = apply_glossary_corrections(&st.glossary, &mut st.translations);
    if let Some(target) = table_target.as_ref() {
        apply_table_page_result(app, st, target);
    } else if let Some(target) = review_target.as_ref() {
        apply_page_result(app, st, target);
    }
    st.header_status = Some(if recheck.is_empty() {
        if corrected == 0 {
            (crate::i18n::tr(&lang, "The glossary already agrees with this page's translations.").to_string(), true)
        } else {
            (crate::i18n::tr(&lang, "Glossary applied: {count} term(s) corrected on the page.").replace("{count}", &corrected.to_string()), true)
        }
    } else {
        (crate::i18n::tr(&lang, "Glossary applied: {count} term(s) corrected; {recheck} text(s) marked for re-translation.").replace("{count}", &corrected.to_string()).replace("{recheck}", &recheck.len().to_string()), true)
    });
}
