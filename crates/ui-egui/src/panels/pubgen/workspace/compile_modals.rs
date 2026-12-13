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
        state.execution_log.push(format!("[{now}] Menimpa data terjemahan yang ada untuk menerjemahkan ulang dengan AI."));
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
    if misses.is_empty() {
        // Everything resolved locally: no request leaves the machine.
        let now = format_now();
        state.execution_log.push(format!("[{now}] Translated 0 unit(s), reused {}, skipped 0, failed 0.", plan.reused));
        state.status_message =
            Some((format!("Semua data terjemahan sudah lengkap ({} item dari memori) — tidak ada kuota AI yang digunakan.", plan.reused), true));
        state.is_dirty = true;
        crate::dock::pubgen::with_state(ctx, |pubgen_st| {
            crate::dock::pubgen::translate_stage::seed_pubgen_state(pubgen_st, &state.tm);
        });
        return;
    }
    let Some(cfg) = crate::dock::pubgen::ai::backend_config_from_prefs(app) else {
        state.status_message = Some(("Tidak ada penyedia AI yang dikonfigurasi (Pengaturan AI).".into(), false));
        return;
    };
    let pairs = glossary.prompt_pairs();
    let requests = crate::dock::pubgen::translate_stage::masked_requests(&misses, &pairs);
    state.translate_units = misses;
    state.translate_glossary_pairs = pairs.clone();
    state.translate_job = Some(crate::dock::pubgen::ai::TranslateJob::spawn(&cfg, requests, pairs, ctx.clone()));
    state.status_message = Some((format!("Menerjemahkan {} unit dengan AI…", state.translate_units.len()), true));
}

/// Poll the worksheet translation job (T7): restore the masked outputs, reject any
/// unit whose numbers did not survive, write the accepted English onto the cards and
/// into the memory, and report one line in LogEksekusi.
pub(super) fn poll_translate_job(state: &mut OrchestratorWorkspaceState, app: &DesignApp, ctx: &egui::Context) {
    let Some(mut job) = state.translate_job.take() else { return };
    let mut scratch = crate::dock::pubgen::PubgenState::default();
    let _ok = job.poll(&mut scratch);
    if !job.finished {
        state.status_message = Some((format!("Menerjemahkan dengan AI… {}/{}", job.done, job.total), true));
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
    state.status_message = Some((
        format!("Terjemahan selesai: {} unit, {} daur ulang, {} gagal{quota_suffix}", res.translated, state.translate_reused, res.failed.len()),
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
fn stage_path(stage: &std::path::Path, key: &str) -> Option<String> {
    let rel = key.trim();
    (rel != "Tanpa sumber" && !rel.is_empty()).then(|| stage.join(rel.replace('\\', "/")).to_string_lossy().into_owned())
}

fn has_cover_ui_prefix(title: &str) -> bool {
    let trimmed = title.trim();
    ["Sampul Rilis:", "Sampul Publikasi:", "Sampul:", "Cover Release:", "Publication Cover:", "Cover:"]
        .iter()
        .any(|p| trimmed.get(..p.len()).is_some_and(|head| head.eq_ignore_ascii_case(p)))
}

fn strip_cover_prefix(title: &str) -> String {
    let trimmed = title.trim();
    for prefix in [
        "Sampul Rilis:",
        "Sampul Publikasi:",
        "Sampul:",
        "Cover Release:",
        "Publication Cover:",
        "Cover:",
    ] {
        if let Some(rest) = trimmed.get(..prefix.len()).filter(|head| head.eq_ignore_ascii_case(prefix)).and_then(|_| trimmed.get(prefix.len()..)) {
            return rest.trim().to_string();
        }
    }
    trimmed.to_string()
}

fn build_cover_from_card(
    card: &PublicationCard,
    state: &OrchestratorWorkspaceState,
    stage: &std::path::Path,
) -> crate::dock::pubgen::excel::ExcelCoverData {
    let field_or = |primary: &str, key: &str| super::cover_sync::field_or_setting(primary, &card.settings, key);
    let clean_t2 = strip_cover_prefix(&field_or(&card.cover_title2, "title2"));
    let clean_card_en = strip_cover_prefix(&card.title_en);
    let clean_setting_en = card.settings.get("title_en").map(|s| strip_cover_prefix(s)).unwrap_or_default();
    let card_en_polluted = has_cover_ui_prefix(&card.title_en);
    let setting_en_polluted = card.settings.get("title_en").is_some_and(|s| has_cover_ui_prefix(s));
    let title_en = if !clean_card_en.is_empty() && !card_en_polluted {
        clean_card_en
    } else if !clean_setting_en.is_empty() && !setting_en_polluted {
        clean_setting_en
    } else if !clean_t2.is_empty() {
        clean_t2.clone()
    } else if !clean_card_en.is_empty() {
        clean_card_en
    } else {
        clean_setting_en
    };
    let mut cover = crate::dock::pubgen::excel::ExcelCoverData {
        style: field_or(&card.cover_template, "style"),
        title1: if !card.title.trim().is_empty() { strip_cover_prefix(&card.title) } else { state.meta_title.clone() },
        title2: clean_t2,
        title_en,
        title_publication: {
            let raw = card.settings.get("title_publication").or_else(|| card.settings.get("title publication")).cloned().unwrap_or_default();
            if !raw.trim().is_empty() {
                raw
            } else if !card.title.trim().is_empty() {
                strip_cover_prefix(&card.title)
            } else {
                state.meta_title.clone()
            }
        },
        year: field_or(&card.cover_year, "year"),
        volume: field_or(&card.cover_volume, "volume"),
        catalogue: field_or(&card.cover_catalogue, "catalogue"),
        code: field_or(&card.cover_code_num, "code"),
        pub_office: if !card.cover_pub_office.trim().is_empty() { card.cover_pub_office.clone() } else { state.meta_agency.clone() },
        agency: if !card.cover_pub_office.trim().is_empty() { card.cover_pub_office.clone() } else { state.meta_agency.clone() },
        office_address: field_or(&card.cover_office_address, "office_address"),
        table_theme: card.settings.get("table_theme").or_else(|| card.settings.get("theme")).cloned().unwrap_or_default(),
        event_theme: card.settings.get("event_theme").cloned().unwrap_or_default(),
        palette: card.cover_ai_palette.clone(),
        release_no: if state.selected_profile == "bps_brs" {
            if !card.cover_release_no.trim().is_empty() { card.cover_release_no.clone() } else { state.meta_release_no.clone() }
        } else {
            String::new()
        },
        release_date: if !card.cover_release_date.trim().is_empty() { card.cover_release_date.clone() } else { state.meta_release_date.clone() },
        release_month: if !card.cover_release_month.trim().is_empty() { card.cover_release_month.clone() } else { state.meta_release_month.clone() },
        ..Default::default()
    };
    if let Some(h) = card.settings.get("image_hero").or_else(|| card.settings.get("image_1")) {
        cover.image_hero = h.clone();
    }
    if let Some(l) = card.settings.get("image_landscape").or_else(|| card.settings.get("image_lanscape")) {
        cover.image_landscape = l.clone();
    }
    if let Some(lg) = card.settings.get("logo").or_else(|| card.settings.get("office_logo")) {
        cover.logo = lg.clone();
    }
    if !card.cover_pic_name.is_empty() || !card.cover_pic_photo.is_empty() {
        cover.pic_name = card.cover_pic_name.clone();
        cover.pic_photo = stage_path(stage, &card.cover_pic_photo).unwrap_or_else(|| card.cover_pic_photo.clone());
        cover.pic_phone = card.cover_pic_phone.clone();
        cover.pic_email = card.cover_pic_email.clone();
    }
    cover
}

fn build_catalog_row_from_card(card: &PublicationCard, state: &OrchestratorWorkspaceState, stage: &std::path::Path) -> Vec<String> {
    if card.kind == CardKind::Toc {
        return vec![
            "TOC".to_string(),
            String::new(),
            card.title.clone(),
            card.toc_style.clone(),
            card.toc_layout_style.to_string(),
            card.title_en.clone(),
            card.chapter_id.clone(),
            String::new(),
        ];
    }
    let mut file = stage_path(stage, &card.source).unwrap_or_default();
    let typ = match card.kind {
        CardKind::Narrative => {
            let id_upper = card.chapter_id.to_ascii_uppercase();
            let is_rxx = id_upper.starts_with('R') && id_upper.len() > 1 && id_upper[1..].chars().all(|c| c.is_ascii_digit() || c == '_');
            let is_bxx = id_upper.starts_with('B') && id_upper.len() > 1 && id_upper[1..].chars().all(|c| c.is_ascii_digit() || c == '_');
            let is_preface = card.title.to_lowercase().contains("pengantar") || card.title_en.to_lowercase().contains("preface");
            let title_upper = card.title.trim().to_ascii_uppercase();
            let title_starts_bab = title_upper.starts_with("BAB ") || title_upper.starts_with("CHAPTER ");
            if is_rxx || is_bxx || is_preface || title_starts_bab { if file.is_empty() { "Note" } else { "Ulasan" } } else { "Note" }
        }
        CardKind::Table => "Tabel",
        CardKind::Divider => "Divider",
        CardKind::Chart => {
            if let Some(img) = stage_path(stage, &card.chart_image) {
                file = img;
                "Image"
            } else {
                let chart_id = if card.chapter_id.is_empty() { format!("C{:02}_01", card.page) } else { card.chapter_id.clone() };
                file = resolve_chart_catalog_file(card, &chart_id, stage, &state.cached_content);
                "Gambar"
            }
        }
        CardKind::MapChart => {
            file = stage_path(stage, &format!("csv/{}.csv", card.chapter_id))
                .or_else(|| stage_path(stage, &card.map_data_csv))
                .unwrap_or_else(|| card.chapter_id.clone());
            "Peta"
        }
        _ => "Image",
    };
    let number = if card.kind == CardKind::Divider {
        crate::dock::pubgen::excel::extract_first_two_digit_number(&card.title)
            .or_else(|| crate::dock::pubgen::excel::extract_dotted_number(&card.title))
            .or_else(|| {
                let d: String = card.title.chars().filter(|c| c.is_ascii_digit()).collect();
                (!d.is_empty()).then(|| if d.len() == 1 { format!("0{d}") } else { d })
            })
            .unwrap_or_else(|| "01".to_string())
    } else {
        crate::dock::pubgen::excel::extract_dotted_number(&card.title)
            .or_else(|| crate::dock::pubgen::excel::extract_dotted_number(&card.title.replace(',', ".")))
            .or_else(|| {
                let stripped = card.chapter_id.trim_start_matches(|c: char| c.is_alphabetic() || c == '_');
                if !stripped.is_empty() && stripped.contains('_') { Some(stripped.replace('_', ".")) } else { None }
            })
            .or_else(|| card.title.split_whitespace().find(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_digit())).map(str::to_string))
            .unwrap_or_default()
    };
    let template = if card.kind == CardKind::Divider {
        card.settings
            .get("template")
            .or_else(|| card.settings.get("style"))
            .map(|s| crate::dock::pubgen::excel::resolve_divider_template(s))
            .unwrap_or_else(|| "assets/templates/dividers/002_batik_infographic.designcraft".to_string())
    } else {
        card.settings.get("template").cloned().unwrap_or_default()
    };
    let title_en = if !card.title_en.trim().is_empty() { card.title_en.clone() } else { card.settings.get("title_en").cloned().unwrap_or_default() };
    let raw_file_en = card.settings.get("file_en").and_then(|fen| stage_path(stage, fen)).unwrap_or_default();
    let file_en = if crate::dock::pubgen::file_en_same_as_file(&file, &raw_file_en) { String::new() } else { raw_file_en };
    let image1 = ["image1", "image_1", "pict1", "pict_1", "picture1", "photo", "foto"]
        .iter()
        .find_map(|k| card.settings.get(*k))
        .and_then(|im| stage_path(stage, im))
        .unwrap_or_default();
    let image2 = ["image2", "image_2", "pict2", "pict_2", "picture2", "signature", "ttd", "paraf"]
        .iter()
        .find_map(|k| card.settings.get(*k))
        .and_then(|im| stage_path(stage, im))
        .unwrap_or_default();
    let theme = if card.kind == CardKind::Table {
        if !card.table_theme.trim().is_empty() {
            card.table_theme.clone()
        } else {
            card.settings.get("theme").or_else(|| card.settings.get("table_theme")).cloned().unwrap_or_default()
        }
    } else {
        let t = card.settings.get("theme").cloned().unwrap_or_default();
        if t.starts_with('#') || t.starts_with("rgb") || t.starts_with("cmyk") { t } else { String::new() }
    };
    let find_div_field = |en: bool| -> String {
        let ch_num = card.title.split_whitespace().find(|w| w.chars().any(|c| c.is_ascii_digit())).unwrap_or("");
        let d_num: String = ch_num.chars().take_while(|c| c.is_ascii_digit() || *c == '.').take(2).collect();
        if d_num.is_empty() {
            return String::new();
        }
        state
            .cards
            .iter()
            .find(|c| c.kind == CardKind::Divider && c.title.contains(&d_num))
            .map(|c| if en { c.title_en.clone() } else { c.title.clone() })
            .unwrap_or_default()
    };
    let chapter = card.settings.get("chapter").or_else(|| card.settings.get("chapter_title")).cloned().unwrap_or_else(|| find_div_field(false));
    let chapter_en =
        card.settings.get("chapter_en").or_else(|| card.settings.get("chapter_title_en")).cloned().unwrap_or_else(|| find_div_field(true));
    let section = card
        .settings
        .get("section")
        .or_else(|| card.settings.get("section_title"))
        .or_else(|| card.settings.get("subtitle"))
        .cloned()
        .unwrap_or_default();
    let section_en = card
        .settings
        .get("section_en")
        .or_else(|| card.settings.get("section_title_en"))
        .or_else(|| card.settings.get("subtitle_en"))
        .cloned()
        .unwrap_or_default();

    vec![
        typ.to_string(),
        number,
        card.title.clone(),
        file,
        template,
        title_en,
        file_en,
        theme,
        chapter,
        chapter_en,
        section,
        section_en,
        image1,
        image2,
        if card.table_footer { "true".to_string() } else { "false".to_string() },
    ]
}

pub(super) fn generate_from_workspace(app: &mut DesignApp, state: &OrchestratorWorkspaceState) -> Result<String, String> {
    let mut st = crate::dock::pubgen::PubgenState::default();
    st.apply_profile(crate::dock::pubgen::profiles::ProfileManager::get_profile(&state.selected_profile), false);
    st.doc_language = state.doc_language.clone();
    st.glossary = crate::dock::pubgen::ai::BpsGlossary::load(&app.session.prefs.pubgen_glossary_path);

    if state.margin_top_mm > 0 {
        let mut prof = st.active_profile();
        prof.geometry.margins_mm = crate::dock::pubgen::profiles::MarginsMm {
            top: state.margin_top_mm as f64,
            bottom: state.margin_bottom_mm as f64,
            inside: state.margin_left_mm as f64,
            outside: state.margin_right_mm as f64,
        };
        st.profile_custom = Some(prof.clone());
        st.apply_profile(prof, false);
    }

    static STAGE_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = STAGE_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let stage = std::env::temp_dir().join(format!("dc-pubgen-worksheet-{}-{seq}", std::process::id()));
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| format!("worksheet staging dir: {e}"))?;
    for (rel, bytes) in state.cached_content.iter() {
        let p = stage.join(rel.replace('\\', "/"));
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::write(&p, bytes).map_err(|e| format!("staging {rel}: {e}"))?;
    }

    if let Some(card) = state.cards.iter().find(|c| c.kind == CardKind::Cover) {
        st.excel_had_cover = true;
        st.cover_include_inside_back = card.cover_inside_back;
        st.cover_style = card.cover_style_idx;
        if !card.cover_template.trim().is_empty()
            && let Some(idx) = crate::dock::pubgen::excel::cover_style_index(&card.cover_template)
        {
            st.cover_style = idx;
        }
        let cover = build_cover_from_card(card, state, &stage);
        st.excel_cover = Some(cover.clone());
        crate::dock::pubgen::excel::apply_excel_cover(&mut st, &cover, Some(&stage));
        sync_card_to_pubgen_state(card, state, &mut st);
        if state.selected_profile == "bps_general_report" && st.cover_style == 13 {
            st.cover_style = 3;
        }
    }

    let rows: Vec<Vec<String>> =
        state.cards.iter().filter(|c| c.kind != CardKind::Cover).map(|card| build_catalog_row_from_card(card, state, &stage)).collect();
    if rows.is_empty() && !st.excel_had_cover {
        return Err("the worksheet has no publication cards to generate from".into());
    }
    st.card1_headers = vec![
        "type".into(),
        "number".into(),
        "title".into(),
        "file".into(),
        "template".into(),
        "title_en".into(),
        "file_en".into(),
        "theme".into(),
        "chapter".into(),
        "chapter_en".into(),
        "section".into(),
        "section_en".into(),
        "image1".into(),
        "image2".into(),
        "table_footer".into(),
    ];
    st.card1_records = rows;
    st.card1_type_col = 0;
    st.card1_num_col = 1;
    st.card1_title_col = 2;
    st.card1_file_col = 3;
    st.card1_template_col = 4;
    st.card1_title_en_col = 5;
    st.card1_file_en_col = 6;
    st.card1_range_to = st.card1_records.len();

    let catalog_csv_path = stage.join("catalog.csv");
    let mut catalog_content = st.card1_headers.join(",") + "\n";
    for r in &st.card1_records {
        let line: Vec<String> = r.iter().map(|f| crate::dock::pubgen::excel::escape_csv_field(f)).collect();
        catalog_content.push_str(&line.join(","));
        catalog_content.push('\n');
    }
    let _ = std::fs::write(&catalog_csv_path, &catalog_content);
    st.card1_path = catalog_csv_path.to_string_lossy().to_string();

    st.card2_sheet_tables = state.cards.iter().filter(|c| c.kind == CardKind::Table).filter_map(|c| stage_path(&stage, &c.source)).collect();
    st.card2_sheet_idx = 0;
    if let Some(first_table) = st.card2_sheet_tables.first().cloned() {
        st.card2_path = first_table.clone();
        crate::dock::pubgen::csv::load_card2_csv(&mut st, &first_table);
    }

    // Bilingual output is re-derived *here*, at the last point before page generation: every
    // `apply_profile` call and `excel::apply_excel_cover` above resets `bilingual_output` from
    // the profile, and the seed below derives `translate_with_ai` from it. Deriving it earlier
    // left the two flags disagreeing and the paired English never rendered.
    let is_bilingual = state.doc_language.to_lowercase().contains("bilingual")
        || state.doc_language.to_lowercase().contains("dwibahasa")
        || state.doc_language.eq_ignore_ascii_case("indonesian-english")
        || state.doc_language.eq_ignore_ascii_case("indo-english")
        || (state.doc_language.to_lowercase().contains("indonesia") && state.doc_language.to_lowercase().contains("english"));
    if is_bilingual || state.selected_profile == "bps_dda" {
        st.bilingual_output = true;
    } else if state.selected_profile == "bps_brs" || state.selected_profile == "bps_general_report" {
        st.bilingual_output = false;
    }
    // T7: seed the generation cache from the translation memory so a compile reuses
    // every translation; the worksheet's glossary reaches `pair_cells` the same way.
    crate::dock::pubgen::translate_stage::seed_pubgen_state(&mut st, &state.tm);

    let gen_res = crate::dock::pubgen::excel::generate_publication_pages(app, &mut st)?;

    // Generate TOC contents on their pre-allocated placeholder pages in card order
    for card in state.cards.iter().filter(|c| c.kind == CardKind::Toc) {
        let placeholder_loc = app.session.doc().ok().and_then(|d| {
            for sp in &d.doc.spreads {
                for it in &sp.items {
                    if it.label == "pubgen_toc_card"
                        && let Some(pg) = d.doc.page_of_item(it.id)
                    {
                        return Some((it.id, pg));
                    }
                }
            }
            None
        });

        let cur_pages = app.session.doc().map(|d| d.doc.pages().count()).unwrap_or(0);
        let (ph_to_clear, target_page) = if let Some((ph_id, pg)) = placeholder_loc {
            (Some(ph_id), pg)
        } else {
            let p = if card.page > 0 && card.page <= cur_pages { card.page.saturating_sub(1) } else { cur_pages };
            if card.scope_new_page || p >= cur_pages {
                let after_idx = p.saturating_sub(1);
                let _ = app.run("layout.pages.insert", serde_json::json!({ "after": after_idx, "count": 1 }));
            }
            (None, p)
        };

        if let Some(ph_id) = ph_to_clear {
            let _ = app.run("edit.clear", serde_json::json!({ "ids": [ph_id.0] }));
        }

        let toc_kind_idx = match card.toc_style.as_str() {
            "TOC Table" => 1,
            "TOC Chart" => 2,
            "TOC Paragraph" => 3,
            _ => {
                let t = card.title.to_lowercase();
                if t.contains("tabel") || t.contains("table") {
                    1
                } else if t.contains("grafik") || t.contains("chart") || t.contains("gambar") || t.contains("figure") {
                    2
                } else {
                    3
                }
            }
        };

        let mut toc_st = st.clone();
        toc_st.toc_kind = toc_kind_idx;
        toc_st.toc_title = card.title.clone();
        toc_st.toc_layout_style = card.toc_layout_style;
        toc_st.toc_hanging_indent = card.toc_hanging_indent;
        toc_st.toc_include_self = card.toc_include_self;
        toc_st.toc_pair_bilingual = card.toc_pair_bilingual;
        toc_st.bilingual_output = card.toc_pair_bilingual && state.doc_language != "Indonesian";

        let plan = crate::dock::pubgen::toc::TocPlan::from_state(&toc_st);
        let _ = crate::dock::pubgen::toc::generate_toc(app, &toc_st, target_page, &plan, false);
    }

    apply_per_card_header_footer_overrides(app, state, &st);

    // A translation job still in flight has not written any memory entry yet, so the pages above
    // rendered the previous memory and the English column keeps the Indonesian body — which looks
    // exactly like the bug being fixed. Say so instead of letting the user re-report it.
    Ok(if state.translate_job.is_some() {
        format!(
            "{gen_res} AI translation is still running — the English columns use the memory as it was before this run; generate again when it finishes."
        )
    } else {
        gen_res
    })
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
    for card in state.cards.iter().filter(|c| c.hf_enabled && c.kind != CardKind::Cover) {
        let doc_page = app.session.active().map(|a| resolve_card_doc_page(&a.doc, card)).unwrap_or_else(|| card.page.max(1));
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
}

fn start_compile_job(app: &mut DesignApp, ctx: &egui::Context, state: &mut OrchestratorWorkspaceState, publish: bool, lang: &str) {
    let now = format_now();
    let pages_count = state.cards.len();
    state.execution_log.push(format!(
        "[{now}] {}",
        crate::i18n::tr(lang, "Generating {n} publication page structures from the active worksheet…").replace("{n}", &pages_count.to_string())
    ));

    match generate_from_workspace(app, state) {
        Ok(msg) => {
            state.execution_log.push(format!("[{now}] {msg}"));
            let total_doc_pages = app.session.doc().map(|d| d.doc.pages().count()).unwrap_or(0);
            let cover_failed = msg.contains("cover failed");
            state.compile_progress = Some(CompileProgressState {
                is_publish: publish,
                total_pages: total_doc_pages,
                current_page: 0,
                status_text: crate::i18n::tr(lang, "Menyiapkan pratinjau halaman tata letak…").to_string(),
                error_msg: if cover_failed { Some(msg.clone()) } else { None },
                completed: total_doc_pages == 0,
            });
            if cover_failed {
                state.status_message = Some((msg.clone(), false));
            }
            ctx.request_repaint();
        }
        Err(e) => {
            state.execution_log.push(format!("[{now}] Error: {e}"));
            state.status_message = Some((format!("Generate gagal: {e}"), false));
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

    let title = if prog.is_publish {
        crate::i18n::tr(lang, "Mengompilasi & Menerbitkan Publikasi")
    } else {
        crate::i18n::tr(lang, "Menyusun Halaman Publikasi")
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
                if ui.button(crate::i18n::tr(lang, "Tutup")).clicked() {
                    close = true;
                }
            } else if prog.completed {
                ui.label(
                    RichText::new(format!("✓ {}", crate::i18n::tr(lang, "Tata letak siap! Semua halaman dan visual cache selesai diproses.")))
                        .font(semibold(12.0))
                        .color(t.text_strong),
                );
                let count_text = format!("{}/{} {}", prog.total_pages, prog.total_pages, crate::i18n::tr(lang, "halaman"));
                ui.add(egui::ProgressBar::new(1.0).show_percentage().desired_width(ui.available_width()).text(count_text));
                ui.label(
                    RichText::new(crate::i18n::tr(
                        lang,
                        "Seluruh halaman dokumen dan visual cache telah selesai dimuat. Navigasi panel dan kanvas di DesignCraft kini dapat berjalan lancar tanpa freeze.",
                    ))
                    .font(FontId::proportional(11.0))
                    .color(t.text_dim),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("🎨 {}", crate::i18n::tr(lang, "Buka Lembar Kerja DesignCraft")))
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

                    if ui.button(crate::i18n::tr(lang, "Tetap di Orchestrator")).clicked() {
                        close = true;
                    }
                });
            } else {
                ui.label(RichText::new(&prog.status_text).font(semibold(12.0)).color(t.text_strong));

                let fraction = if prog.total_pages > 0 { (prog.current_page as f32 / prog.total_pages as f32).clamp(0.0, 0.99) } else { 0.5 };

                let progress_bar = egui::ProgressBar::new(fraction)
                    .show_percentage()
                    .desired_width(ui.available_width())
                    .text(format!("{}/{} halaman", prog.current_page, prog.total_pages));
                ui.add(progress_bar);

                ui.label(
                    RichText::new(crate::i18n::tr(lang, "Membuat cache visual dan komposisi halaman agar navigasi panel lancar..."))
                        .font(FontId::proportional(11.0))
                        .color(t.text_dim),
                );

                if prog.current_page < prog.total_pages {
                    let page_idx = prog.current_page;
                    let _ = crate::panels::pages::prewarm_page_thumbnail(app, ctx, page_idx);
                    prog.current_page += 1;
                    prog.status_text = format!(
                        "{} ({}/{})",
                        crate::i18n::tr(lang, "Membuat cache visual halaman…"),
                        prog.current_page,
                        prog.total_pages
                    );
                    ctx.request_repaint();
                } else {
                    // All pages pre-warmed!
                    if prog.is_publish {
                        let pdf_path = format!("outputs/{}.pdf", sanitize_file_stem(&state.meta_title));
                        match app.run("file.exportPdf", serde_json::json!({ "path": pdf_path })) {
                            Ok(_) => {
                                let now = format_now();
                                state
                                    .execution_log
                                    .push(format!("[{now}] {}", crate::i18n::tr(lang, "Exported release PDF: {path}").replace("{path}", &pdf_path)));
                                state.last_output_pdf = Some(pdf_path);
                                state.status_message = Some(("Kompilasi & Publikasi PDF Berhasil".into(), true));
                                prog.completed = true;
                            }
                            Err(e) => {
                                prog.error_msg = Some(format!("Ekspor PDF gagal: {e}"));
                            }
                        }
                    } else {
                        state.status_message = Some(("Dokumen berhasil digenerate dan visual cache siap".into(), true));
                        prog.completed = true;
                    }
                    ctx.request_repaint();
                }
            }
        },
    );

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

/// File-stem-safe version of a title for the output PDF name.
fn sanitize_file_stem(title: &str) -> String {
    let stem: String = title.trim().chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ' ' { c } else { ' ' }).collect();
    let stem = stem.split_whitespace().collect::<Vec<_>>().join("_");
    if stem.is_empty() { "publikasi".into() } else { stem }
}

/// Renders the Re-compilation Safety Guard Dialog (3-way modal: Overwrite / Save v2 / Cancel).
pub(super) fn render_guard_dialog(app: &mut DesignApp, ctx: &egui::Context, state: &mut OrchestratorWorkspaceState, t: &Tokens, lang: &str) {
    if !state.show_guard_dialog {
        return;
    }

    let mut close = false;
    let mut chosen_action = None;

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
                if ui
                    .add_sized(
                        [175.0, 26.0],
                        egui::Button::new(
                            RichText::new(crate::i18n::tr(lang, "Save as New Version (v2)")).font(semibold(11.0)).color(Color32::WHITE),
                        )
                        .fill(t.accent_strong),
                    )
                    .on_hover_text(crate::i18n::tr(lang, "Keep the old layout and compile into a new (_v2) file"))
                    .clicked()
                {
                    chosen_action = Some(1); // New version
                    close = true;
                }

                if ui
                    .add_sized(
                        [165.0, 26.0],
                        egui::Button::new(RichText::new(crate::i18n::tr(lang, "Overwrite Layout")).font(semibold(11.0)).color(t.caption_close_text))
                            .fill(t.caption_close),
                    )
                    .on_hover_text(crate::i18n::tr(lang, "Replace the active document with a fresh compile from the source data"))
                    .clicked()
                {
                    chosen_action = Some(2); // Overwrite
                    close = true;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(crate::i18n::tr(lang, "Cancel")).clicked() {
                        close = true;
                    }
                });
            });
        },
    );

    if close {
        state.show_guard_dialog = false;
    }

    if let Some(act) = chosen_action {
        let is_publish = state.guard_is_publish;
        let now = format_now();
        let stem = sanitize_file_stem(&state.meta_title);
        if act == 1 {
            // Save the current manual layout as v2, then regenerate fresh pages in a new document.
            let v2 = format!("outputs/{stem}_v2.designcraft");
            state.execution_log.push(format!("[{now}] {}", crate::i18n::tr(lang, "Saving old layout to: {path}").replace("{path}", &v2)));
            let _ = app.run("file.saveAs", serde_json::json!({ "path": v2 }));
            let _ = app.run("file.new", serde_json::json!({}));
            start_compile_job(app, ctx, state, is_publish, lang);
        } else if act == 2 {
            state.execution_log.push(format!("[{now}] Menimpa tata letak aktif dengan hasil generate segar dari worksheet..."));
            let _ = app.run("file.new", serde_json::json!({}));
            start_compile_job(app, ctx, state, is_publish, lang);
        }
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
                        RichText::new(format!("{}… {}/{}", crate::i18n::tr(lang, "Menerjemahkan dengan AI"), done, total))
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
                    let cancel_label = if is_translating {
                        crate::i18n::tr(lang, "Batal")
                    } else {
                        crate::i18n::tr(lang, "Cancel")
                    };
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
