#[allow(clippy::wildcard_imports)]
use super::*;

/// Apply an ingest report to the workspace state. `glossary_pairs` is the document's glossary
/// (`source`, `target`), supplied by the caller because only the ui-egui boundary can load the
/// bundled/user `BpsGlossary` asset (T8); it is what `glossary.json` is written from.
#[allow(clippy::cognitive_complexity)]
pub fn apply_ingest_report_to_state(
    state: &mut OrchestratorWorkspaceState,
    source_name: &str,
    report: &pubgen_core::excel::IngestReport,
    glossary_pairs: &[(String, String)],
) {
    state.recent_documents = vec![source_name.to_owned()];
    state.meta_title = report.metadata.title.clone();
    state.meta_subtitle = report.metadata.title_en.clone().unwrap_or_default();
    // The BPS General Report profile is an explicit user choice for BRS-shaped worksheets, so an
    // import must not silently replace it with the detected BRS profile.
    if state.selected_profile != "bps_general_report" {
        state.selected_profile = report.profile_id.clone();
    }
    state.page_layout_facing = matches!(report.metadata.layout, pubgen_core::PageLayout::Double);
    state.doc_language = match report.metadata.language {
        pubgen_core::Language::Id => "Indonesian",
        pubgen_core::Language::En => "English",
        pubgen_core::Language::IdEn => "Indonesian-English",
    }
    .into();

    // A worksheet import replaces the publication, so the previous document's translation memory
    // must not leak its English onto this one's cards (or be saved into its package). Any
    // translation still in flight belongs to the document that is being replaced.
    state.tm = pubgen_core::TranslationMemory::default();
    state.glossary_pairs.clear();
    state.translate_units.clear();
    state.translate_glossary_pairs.clear();
    state.translate_reused = 0;
    state.translate_job = None;
    // The replaced document's glossary is rebuilt from the caller's pairs; `seed_pubgen_state`
    // and generation then reuse the same official English the package saves.
    state.glossary_pairs.extend(glossary_pairs.iter().filter(|(s, t)| !s.trim().is_empty() && !t.trim().is_empty()).cloned());

    if state.selected_profile == "bps_dda" {
        state.meta_release_no.clear();
        state.meta_release_date.clear();
        state.meta_release_month.clear();
        if let Some(agency) = report
            .metadata
            .extra
            .get("agency")
            .or_else(|| report.metadata.extra.get("pub_office"))
            .or_else(|| report.metadata.extra.get("officename"))
        {
            state.meta_agency = agency.clone();
        }
        state.meta_subtitle = report.metadata.title_en.clone().unwrap_or_default();
    } else {
        if state.selected_profile == "bps_brs" {
            if let Some(no) = report.metadata.extra.get("release_no").or_else(|| report.metadata.extra.get("no")) {
                state.meta_release_no = no.clone();
            }
        } else {
            state.meta_release_no.clear();
        }
        if let Some(date) = report.metadata.extra.get("release_date").or_else(|| report.metadata.extra.get("date")) {
            state.meta_release_date = date.clone();
        }
        if let Some(month) = report.metadata.extra.get("release_month").or_else(|| report.metadata.extra.get("month")) {
            state.meta_release_month = month.clone();
        }
        if let Some(agency) = report
            .metadata
            .extra
            .get("agency")
            .or_else(|| report.metadata.extra.get("pub_office"))
            .or_else(|| report.metadata.extra.get("officename"))
        {
            state.meta_agency = agency.clone();
        }
        if state.meta_subtitle.is_empty() && (!state.meta_release_date.is_empty() || !state.meta_agency.is_empty()) {
            state.meta_subtitle = format!("{} · {}", state.meta_release_date, state.meta_agency);
        }
    }

    // A name that already carries a folder is ready to use; a bare one gets its bucket prefix so it
    // matches the card sources a package wrote before the folders existed. Narrative artifacts keep
    // the historical `md/` bucket name: older packages store them under it and point their card
    // sources at it, so a new prefix would orphan those sources.
    let norm = |prefix: &str, name: &str| {
        let n = name.replace('\\', "/");
        if n.starts_with(prefix) || n.contains('/') { n } else { format!("{prefix}/{n}") }
    };

    // Narratives are RTF; a package written before that change still carries Markdown, whose
    // legacy-converter debris is repaired here so those packages generate clean text.
    let text_entries: Vec<(String, Vec<u8>)> = report
        .text
        .iter()
        .map(|(name, bytes)| {
            if !name.ends_with(".md") {
                return (name.clone(), bytes.clone());
            }
            let raw = String::from_utf8_lossy(bytes);
            let clean = pubgen_core::excel::sanitize_markdown(&raw);
            (name.clone(), if clean == raw { bytes.clone() } else { clean.into_bytes() })
        })
        .collect();

    let norm_text = |name: &str| {
        let n = name.replace('\\', "/");
        if n.starts_with("rtf/") || n.starts_with("md/") || n.contains('/') {
            n
        } else if n.ends_with(".rtf") {
            format!("rtf/{n}")
        } else {
            format!("md/{n}")
        }
    };

    state.content_files = report
        .csv
        .iter()
        .map(|(name, bytes)| ContentItem { path: norm("csv", name), size_bytes: bytes.len() })
        .chain(text_entries.iter().map(|(name, bytes)| ContentItem { path: norm_text(name), size_bytes: bytes.len() }))
        .chain(report.assets.iter().map(|(name, bytes)| ContentItem { path: norm("assets", name), size_bytes: bytes.len() }))
        .collect();

    let cache = std::sync::Arc::make_mut(&mut state.cached_content);
    cache.clear();
    for (name, bytes) in &report.csv {
        cache.insert(norm("csv", name), bytes.clone());
    }
    for (name, bytes) in &text_entries {
        let key = norm_text(name);
        cache.insert(key.clone(), bytes.clone());
        let bare = name.replace('\\', "/");
        if bare != key {
            cache.insert(bare, bytes.clone());
        }
    }
    for (name, bytes) in &report.assets {
        let key = norm("assets", name);
        cache.insert(key.clone(), bytes.clone());
        let bare = name.replace('\\', "/");
        if bare != key {
            cache.insert(bare, bytes.clone());
        }
    }

    if !report.metadata.cards.is_empty() {
        state.cards = report
            .metadata
            .cards
            .iter()
            .enumerate()
            .map(|(index, card)| {
                let subtitle = card.settings.get("title_en").and_then(|v| v.as_str()).unwrap_or("");
                let clean_title = pubgen_core::excel::strip_toc_bookmarks(&card.title);
                let clean_subtitle = pubgen_core::excel::strip_toc_bookmarks(subtitle);
                let mut pc = PublicationCard::new_with(
                    match card.kind {
                        pubgen_core::CardKind::Cover => CardKind::Cover,
                        pubgen_core::CardKind::Toc => CardKind::Toc,
                        pubgen_core::CardKind::Table => CardKind::Table,
                        pubgen_core::CardKind::Chart => CardKind::Chart,
                        pubgen_core::CardKind::MapChart => CardKind::MapChart,
                        pubgen_core::CardKind::Narrative => CardKind::Narrative,
                        pubgen_core::CardKind::Image => CardKind::Image,
                        pubgen_core::CardKind::Divider => CardKind::Divider,
                    },
                    &clean_title,
                    &clean_subtitle,
                    card.source.as_deref().unwrap_or("Tanpa sumber"),
                    index + 1,
                    matches!(card.scope, pubgen_core::CardScope::NewPage),
                );
                pc.chapter_id = card.id.clone();
                if !subtitle.is_empty() {
                    pc.title_en = subtitle.to_string();
                }
                for (k, v) in &card.settings {
                    if let Some(s) = v.as_str() {
                        pc.settings.insert(k.clone(), s.to_string());
                    } else if let Some(b) = v.as_bool() {
                        pc.settings.insert(k.clone(), b.to_string());
                    } else if let Some(u) = v.as_u64() {
                        pc.settings.insert(k.clone(), u.to_string());
                    } else if let Some(n) = v.as_i64() {
                        pc.settings.insert(k.clone(), n.to_string());
                    } else if let Some(f) = v.as_f64() {
                        pc.settings.insert(k.clone(), f.to_string());
                    }
                }
                if pc.kind == CardKind::Toc {
                    if let Some(s) = pc.settings.get("toc_style") {
                        pc.toc_style = s.clone();
                    } else {
                        let t = pc.title.to_lowercase();
                        if t.contains("tabel") || t.contains("table") {
                            pc.toc_style = "TOC Table".into();
                        } else if t.contains("grafik") || t.contains("chart") || t.contains("gambar") || t.contains("figure") {
                            pc.toc_style = "TOC Chart".into();
                        } else {
                            pc.toc_style = "TOC Paragraph".into();
                        }
                    }
                    if let Some(cols) = pc.settings.get("toc_columns").or_else(|| pc.settings.get("column")).or_else(|| pc.settings.get("columns")) {
                        pc.toc_columns = cols.clone();
                    }
                    if let Some(v) = card.settings.get("toc_layout_style").or_else(|| card.settings.get("layout")) {
                        if let Some(u) = v.as_u64() {
                            pc.toc_layout_style = u as usize;
                        } else if let Some(n) = v.as_i64() {
                            pc.toc_layout_style = n as usize;
                        } else if let Some(s) = v.as_str() {
                            let lower = s.to_lowercase();
                            if lower == "1" || lower.contains("tablepage") || lower.contains("bps") {
                                pc.toc_layout_style = 1;
                            } else {
                                pc.toc_layout_style = 0;
                            }
                        }
                    } else if let Some(val) = pc.settings.get("toc_layout_style").or_else(|| pc.settings.get("layout")) {
                        let lower = val.to_lowercase();
                        if lower == "1" || lower.contains("tablepage") || lower.contains("bps") {
                            pc.toc_layout_style = 1;
                        } else if let Ok(n) = val.parse::<usize>() {
                            pc.toc_layout_style = n;
                        }
                    } else if (state.selected_profile == "bps_dda" || state.selected_profile.contains("dda"))
                        && (pc.toc_style == "TOC Table" || pc.toc_style == "TOC Chart")
                    {
                        // Default to TablePage (BPS Catalog) layout for DDA catalog tables and charts
                        pc.toc_layout_style = 1;
                    }
                    if let Some(hi) = pc.settings.get("toc_hanging_indent").or_else(|| pc.settings.get("hanging_indent")).and_then(|v| {
                        let lower = v.trim().to_lowercase();
                        if lower == "yes" || lower == "true" || lower == "1" {
                            Some(true)
                        } else if lower == "no" || lower == "false" || lower == "0" {
                            Some(false)
                        } else {
                            v.parse::<bool>().ok()
                        }
                    }) {
                        pc.toc_hanging_indent = hi;
                    }
                    if let Some(is) = pc.settings.get("toc_include_self").or_else(|| pc.settings.get("include_self")).and_then(|v| {
                        let lower = v.trim().to_lowercase();
                        if lower == "yes" || lower == "true" || lower == "1" {
                            Some(true)
                        } else if lower == "no" || lower == "false" || lower == "0" {
                            Some(false)
                        } else {
                            v.parse::<bool>().ok()
                        }
                    }) {
                        pc.toc_include_self = is;
                    }
                    if let Some(pb) = pc.settings.get("toc_pair_bilingual").or_else(|| pc.settings.get("pair_bilingual")).and_then(|v| {
                        let lower = v.trim().to_lowercase();
                        if lower == "yes" || lower == "true" || lower == "1" {
                            Some(true)
                        } else if lower == "no" || lower == "false" || lower == "0" {
                            Some(false)
                        } else {
                            v.parse::<bool>().ok()
                        }
                    }) {
                        pc.toc_pair_bilingual = pb;
                    }
                }
                if pc.kind == CardKind::Table {
                    if let Some(s) = pc.settings.get("table_style") {
                        pc.table_style = s.clone();
                    }
                    if let Some(s) = pc.settings.get("table_theme").or_else(|| pc.settings.get("theme")) {
                        pc.table_theme = s.clone();
                    }
                    if let Some(s) = pc.settings.get("table_layout_preset") {
                        pc.table_layout_preset = s.clone();
                    }

                    // Self-healing: if pc.title is literally "subtitle" or starts with "Tabel 2 " / chapter name,
                    // or if the card's CSV has metadata rows, extract chapter/section and the real table title.
                    let matching_csv = report.csv.iter().find(|(path, _)| path == &pc.source || pc.source.ends_with(path));
                    if let Some((_, csv_bytes)) = matching_csv
                        && let Ok(csv_text) = std::str::from_utf8(csv_bytes)
                    {
                        let lines: Vec<&str> = csv_text.lines().collect();
                        let has_meta_lines = lines.iter().take(6).any(|l| {
                            let lower = l.to_lowercase();
                            lower.starts_with("title,")
                                || lower.starts_with("title_en,")
                                || lower.starts_with("subtitle,")
                                || lower.starts_with("subtitle_en,")
                        });
                        if has_meta_lines || pc.title.eq_ignore_ascii_case("subtitle") || pc.title.starts_with("Tabel 2 ") {
                            let mut ch_opt = None;
                            let mut ch_en_opt = None;
                            let mut sec_opt = None;
                            let mut sec_en_opt = None;
                            let mut table_title_opt = None;

                            for l in &lines {
                                let trimmed = l.trim();
                                if trimmed.is_empty() {
                                    continue;
                                }
                                let parts: Vec<&str> = trimmed.splitn(3, ',').collect();
                                let key = parts[0].trim().trim_matches('"').to_lowercase();
                                let val = parts.get(1).map(|s| s.trim().trim_matches('"')).unwrap_or("");
                                if key == "title" {
                                    ch_opt = Some(val.to_string());
                                } else if key == "title_en" {
                                    ch_en_opt = Some(val.to_string());
                                } else if key == "subtitle" {
                                    sec_opt = Some(val.to_string());
                                } else if key == "subtitle_en" {
                                    sec_en_opt = Some(val.to_string());
                                } else if table_title_opt.is_none()
                                    && (trimmed.starts_with("Tabel ")
                                        || trimmed.starts_with("\"Tabel ")
                                        || trimmed.starts_with("Table ")
                                        || trimmed.starts_with("\"Table "))
                                {
                                    let unquoted = parts[0].trim().trim_matches('"');
                                    table_title_opt = Some(unquoted.to_string());
                                }
                            }

                            if let Some(ch) = ch_opt {
                                pc.settings.insert("chapter".into(), ch.clone());
                                pc.settings.insert("chapter_title".into(), ch);
                            }
                            if let Some(chen) = ch_en_opt {
                                pc.settings.insert("chapter_en".into(), chen.clone());
                                pc.settings.insert("chapter_title_en".into(), chen);
                            }
                            if let Some(sec) = sec_opt {
                                pc.settings.insert("section".into(), sec.clone());
                                pc.settings.insert("section_title".into(), sec.clone());
                                pc.settings.insert("subtitle".into(), sec);
                            }
                            if let Some(secen) = sec_en_opt {
                                pc.settings.insert("section_en".into(), secen.clone());
                                pc.settings.insert("section_title_en".into(), secen.clone());
                                pc.settings.insert("subtitle_en".into(), secen);
                            }
                            if let Some(tbl_title) = table_title_opt {
                                pc.title = tbl_title;
                            }
                        }
                    }
                }
                if pc.kind == CardKind::Chart {
                    // The sheet's chart appearance (archetype, value format, flags)
                    // travels with the card; its data columns and rows come from the
                    // linked Source CSV.
                    apply_chart_appearance_settings(&mut pc);
                    if let Some(s) = pc.settings.get("chart_image") {
                        pc.chart_image = s.clone();
                    }
                }
                if pc.kind == CardKind::Cover {
                    for (k, v) in &report.metadata.extra {
                        pc.settings.entry(k.clone()).or_insert_with(|| v.clone());
                    }
                    if let Some(t) = pc.settings.get("title").or_else(|| pc.settings.get("title1"))
                        && !t.is_empty()
                    {
                        pc.title = if state.selected_profile == "bps_dda" || state.selected_profile == "bps_general_report" {
                            t.clone()
                        } else {
                            format!("Sampul Rilis: {t}")
                        };
                    }
                    if let Some(t2) = pc.settings.get("title2").filter(|s| !s.trim().is_empty()) {
                        pc.cover_title2 = t2.clone();
                    } else if pc.settings.contains_key("title_en") {
                        pc.cover_title2.clear();
                    }
                    if let Some(ten) = pc.settings.get("title_en").or_else(|| pc.settings.get("title2")) {
                        pc.title_en = ten.clone();
                    }
                    if let Some(yr) = pc.settings.get("year") {
                        pc.cover_year = yr.clone();
                    }
                    if let Some(am) = pc.settings.get("add_map").and_then(|v| v.parse::<bool>().ok()) {
                        pc.cover_add_map = am;
                    }
                    if let Some(ms) = pc.settings.get("cover_map_style").and_then(|v| v.parse::<u64>().ok()) {
                        pc.cover_map_style = ms.min(u8::MAX as u64) as u8;
                    }
                    if let Some(mi) = pc.settings.get("cover_map_stock_idx").and_then(|v| v.parse::<u64>().ok()) {
                        pc.cover_map_stock_idx = mi.min(999) as usize;
                    }
                    if let Some(mp) = pc.settings.get("cover_map_custom_path") {
                        pc.cover_map_custom_path = mp.clone();
                    }
                    if let Some(vol) = pc.settings.get("volume") {
                        pc.cover_volume = vol.clone();
                    }
                    if let Some(cat) = pc.settings.get("catalogue") {
                        pc.cover_catalogue = cat.clone();
                    }
                    if let Some(cd) = pc.settings.get("code") {
                        pc.cover_code_num = cd.clone();
                    }
                    if let Some(rn) = pc.settings.get("release_no") {
                        pc.cover_release_no = rn.clone();
                    } else if !state.meta_release_no.is_empty() {
                        pc.cover_release_no = state.meta_release_no.clone();
                    }
                    if let Some(rd) = pc.settings.get("release_date") {
                        pc.cover_release_date = rd.clone();
                    } else if !state.meta_release_date.is_empty() {
                        pc.cover_release_date = state.meta_release_date.clone();
                    }
                    if let Some(rm) = pc.settings.get("release_month") {
                        pc.cover_release_month = rm.clone();
                    } else if !state.meta_release_month.is_empty() {
                        pc.cover_release_month = state.meta_release_month.clone();
                    }
                    if let Some(po) = pc.settings.get("pub_office").or_else(|| pc.settings.get("agency")) {
                        pc.cover_pub_office = po.clone();
                    } else if !state.meta_agency.is_empty() {
                        pc.cover_pub_office = state.meta_agency.clone();
                    }
                    if let Some(addr) = pc.settings.get("office_address") {
                        pc.cover_office_address = addr.clone();
                    }
                    if let Some(pn) = pc.settings.get("pic_name") {
                        pc.cover_pic_name = pn.clone();
                    }
                    if let Some(pp) = pc.settings.get("pic_photo") {
                        pc.cover_pic_photo = pp.clone();
                    }
                    if let Some(ph) = pc.settings.get("pic_phone") {
                        pc.cover_pic_phone = ph.clone();
                    }
                    if let Some(pe) = pc.settings.get("pic_email") {
                        pc.cover_pic_email = pe.clone();
                    }
                    if let Some(tmpl) = pc.settings.get("template").or_else(|| pc.settings.get("style")) {
                        pc.cover_template = tmpl.clone();
                        if let Some(idx) = crate::dock::pubgen::excel::cover_style_index(tmpl) {
                            pc.cover_style_idx = idx;
                        }
                    } else if state.selected_profile == "bps_dda" || state.selected_profile == "bps_general_report" {
                        pc.cover_template = "003_chevron_medallion.designcraft".to_string();
                        pc.cover_style_idx = 3;
                    }
                    if state.selected_profile == "bps_dda"
                        || state.selected_profile == "bps_general_report"
                        || pc.settings.contains_key("office_address")
                        || pc.settings.contains_key("event_theme")
                    {
                        pc.cover_inside_back = true;
                    }
                    if let Some(th) = pc.settings.get("theme") {
                        pc.cover_theme_preset = th.clone();
                    }
                    if let Some(pal) = pc.settings.get("palette") {
                        pc.cover_ai_palette = pal.clone();
                    }
                    if let Some(src) = &card.source {
                        pc.source = src.clone();
                    } else {
                        pc.source = "csv/COV.csv".into();
                    }
                    if pc.subtitle.is_empty() {
                        pc.subtitle = if !pc.title_en.is_empty() {
                            pc.title_en.clone()
                        } else if !pc.cover_release_date.is_empty() || !pc.cover_pub_office.is_empty() {
                            format!("{} · {}", pc.cover_release_date, pc.cover_pub_office)
                        } else {
                            state.meta_subtitle.clone()
                        };
                    }
                }
                if pc.title_en.is_empty() {
                    if let Some(ten) = pc.settings.get("title_en").or_else(|| pc.settings.get("title2")) {
                        pc.title_en = ten.clone();
                    } else if !subtitle.is_empty() {
                        pc.title_en = subtitle.to_string();
                    }
                }
                // Older packages titled image/chart cards with the key that pointed at the file
                // ("file"), which then showed up as the placed image's title.
                if matches!(pc.kind, CardKind::Image | CardKind::Chart | CardKind::MapChart) {
                    let low = pc.title.trim().to_lowercase();
                    if low.is_empty() || matches!(low.as_str(), "file" | "image" | "berkas" | "gambar" | "map" | "peta" | "geojson") {
                        if pc.kind == CardKind::MapChart {
                            if let Some(t) = pc.settings.get("title").or_else(|| pc.settings.get("judul")) {
                                pc.title = t.clone();
                            } else if let Some(stk) = card.settings.get("map_stock_name").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                                pc.title = format!("Peta Tematik {stk}");
                            } else {
                                pc.title = format!("Peta Tematik {}", pc.chapter_id);
                            }
                        } else {
                            pc.title = format!("Gambar / Infografis {}", pc.chapter_id);
                        }
                    }
                }
                if pc.kind == CardKind::Chart {
                    // Appearance comes from the package; columns and rows always come
                    // from the Source CSV (see `chart_card_rendered_from_source`).
                    apply_chart_appearance_settings(&mut pc);
                    if let Some(img) = card.settings.get("image").or_else(|| card.settings.get("chart_image")).and_then(|v| v.as_str()) {
                        pc.chart_image = img.to_string();
                    }
                    if let Some(c) = card.settings.get("chart_category_col").and_then(|v| v.as_str()) {
                        pc.chart_category_col = c.to_string();
                    }
                    if let Some(r) = card.settings.get("chart_data_start_row").and_then(|v| v.as_u64()) {
                        pc.chart_data_start_row = r as usize;
                    }
                    if let Some(r) = card.settings.get("chart_data_end_row").and_then(|v| v.as_u64()) {
                        pc.chart_data_end_row = r as usize;
                    }
                    if let Some(s) = card.settings.get("chart_series_1_col").and_then(|v| v.as_str()) {
                        pc.chart_series_1_col = s.to_string();
                    }
                    if let Some(s) = card.settings.get("chart_series_1_label_id").and_then(|v| v.as_str()) {
                        pc.chart_series_1_label_id = s.to_string();
                    }
                    if let Some(s) = card.settings.get("chart_series_1_label_en").and_then(|v| v.as_str()) {
                        pc.chart_series_1_label_en = s.to_string();
                    }
                    if let Some(b) = card.settings.get("chart_series_2_enabled").and_then(|v| v.as_bool()) {
                        pc.chart_series_2_enabled = b;
                    }
                    if let Some(s) = card.settings.get("chart_series_2_col").and_then(|v| v.as_str()) {
                        pc.chart_series_2_col = s.to_string();
                    }
                    if let Some(s) = card.settings.get("chart_series_2_label_id").and_then(|v| v.as_str()) {
                        pc.chart_series_2_label_id = s.to_string();
                    }
                    if let Some(s) = card.settings.get("chart_series_2_label_en").and_then(|v| v.as_str()) {
                        pc.chart_series_2_label_en = s.to_string();
                    }
                    if let Some(b) = card.settings.get("chart_series_3_enabled").and_then(|v| v.as_bool()) {
                        pc.chart_series_3_enabled = b;
                    }
                    if let Some(s) = card.settings.get("chart_series_3_col").and_then(|v| v.as_str()) {
                        pc.chart_series_3_col = s.to_string();
                    }
                    if let Some(s) = card.settings.get("chart_series_3_label_id").and_then(|v| v.as_str()) {
                        pc.chart_series_3_label_id = s.to_string();
                    }
                    if let Some(s) = card.settings.get("chart_series_3_label_en").and_then(|v| v.as_str()) {
                        pc.chart_series_3_label_en = s.to_string();
                    }
                    if let Some(s) = card.settings.get("chart_max_value_override").and_then(|v| v.as_str()) {
                        pc.chart_max_value_override = s.to_string();
                    }
                    if let Some(b) = card.settings.get("chart_show_value_labels").and_then(|v| v.as_bool()) {
                        pc.chart_show_value_labels = b;
                    }
                    if let Some(b) = card.settings.get("chart_show_legend").and_then(|v| v.as_bool()) {
                        pc.chart_show_legend = b;
                    }
                    if let Some(b) = card.settings.get("chart_show_grid").and_then(|v| v.as_bool()) {
                        pc.chart_show_grid = b;
                    }
                    if let Some(s) = card.settings.get("chart_raw_data").and_then(|v| v.as_str()) {
                        pc.chart_raw_data = s.to_string();
                    }
                    if (is_sample_chart_data(&pc.chart_raw_data) || pc.chart_raw_data.trim().is_empty())
                        && !pc.source.is_empty()
                        && pc.source != "Tanpa sumber"
                        && pc.source != "Manual"
                    {
                        let src = pc.source.clone();
                        load_chart_data_from_source(&mut pc, &src, cache);
                    }
                }
                if pc.kind == CardKind::MapChart {
                    if let Some(stk) = card.settings.get("map_stock_name").and_then(|v| v.as_str()) {
                        pc.map_stock_name = stk.to_string();
                    }
                    if let Some(cst) = card.settings.get("map_custom_geojson").and_then(|v| v.as_str()) {
                        pc.map_custom_geojson = cst.to_string();
                    }
                    if let Some(csv) = card.settings.get("map_data_csv").and_then(|v| v.as_str()) {
                        pc.map_data_csv = csv.to_string();
                    }
                    if let Some(isc) = card.settings.get("map_is_custom").and_then(|v| v.as_bool()) {
                        pc.map_is_custom = isc;
                    } else {
                        pc.map_is_custom = !pc.map_custom_geojson.is_empty();
                    }
                    if let Some(mt) = card.settings.get("map_chart_type").and_then(|v| v.as_str()) {
                        pc.map_chart_type = mt.to_string();
                    }
                    if let Some(cl) = card.settings.get("map_classification").and_then(|v| v.as_str()) {
                        pc.map_classification = cl.to_string();
                    }
                    if let Some(pal) = card.settings.get("map_color_palette").and_then(|v| v.as_str()) {
                        pc.map_color_palette = pal.to_string();
                    }
                    if let Some(lbl) = card.settings.get("map_show_labels").and_then(|v| v.as_bool()) {
                        pc.map_show_labels = lbl;
                    }
                    if let Some(leg) = card.settings.get("map_show_legend").and_then(|v| v.as_bool()) {
                        pc.map_show_legend = leg;
                    }
                }
                if let Some(hfe) = card.settings.get("hf_enabled").and_then(|v| v.as_bool()) {
                    pc.hf_enabled = hfe;
                }
                if let Some(fwd) = card.settings.get("hf_scope_forward").and_then(|v| v.as_bool()) {
                    pc.hf_scope_forward = fwd;
                }
                if let Some(style) = card.settings.get("hf_style").and_then(|v| v.as_str()) {
                    pc.hf_style = style.to_string();
                }
                if let Some(sided) = card.settings.get("hf_sided").and_then(|v| v.as_u64()) {
                    pc.hf_sided = sided as usize;
                }
                if let Some(s) = card.settings.get("hf_header_single").and_then(|v| v.as_str()) {
                    pc.hf_header_single = s.to_string();
                }
                if let Some(s) = card.settings.get("hf_header_left").and_then(|v| v.as_str()) {
                    pc.hf_header_left = s.to_string();
                }
                if let Some(s) = card.settings.get("hf_header_right").and_then(|v| v.as_str()) {
                    pc.hf_header_right = s.to_string();
                }
                if let Some(s) = card.settings.get("hf_footer_single").and_then(|v| v.as_str()) {
                    pc.hf_footer_single = s.to_string();
                }
                if let Some(s) = card.settings.get("hf_footer_left").and_then(|v| v.as_str()) {
                    pc.hf_footer_left = s.to_string();
                }
                if let Some(s) = card.settings.get("hf_footer_right").and_then(|v| v.as_str()) {
                    pc.hf_footer_right = s.to_string();
                }
                if let Some(b) = card.settings.get("hf_header_rule").and_then(|v| v.as_bool()) {
                    pc.hf_header_rule = b;
                }
                if let Some(b) = card.settings.get("hf_footer_rule").and_then(|v| v.as_bool()) {
                    pc.hf_footer_rule = b;
                }
                if let Some(n) = card.settings.get("hf_header_offset").and_then(|v| v.as_f64()) {
                    pc.hf_header_offset = n;
                }
                if let Some(n) = card.settings.get("hf_footer_offset").and_then(|v| v.as_f64()) {
                    pc.hf_footer_offset = n;
                }
                pc
            })
            .collect();
    }

    let ingested_content =
        pubgen_core::ProjectContent { csv: report.csv.clone(), text: text_entries.clone(), assets: report.assets.clone(), ..Default::default() };
    let mut wb = pubgen_core::Workbook::from_project_content(&report.metadata, &ingested_content);
    for sheet in &mut wb.sheets {
        if let Some(card) = state.cards.iter().find(|c| {
            (!c.chapter_id.is_empty() && c.chapter_id.eq_ignore_ascii_case(&sheet.id))
                || (!c.source.is_empty() && c.source.eq_ignore_ascii_case(&sheet.virtual_source_path()))
        }) {
            if !card.title.trim().is_empty() {
                sheet.title_id = card.title.clone();
            }
            if !card.title_en.trim().is_empty() {
                sheet.title_en = Some(card.title_en.clone());
            }
        }
    }
    state.workbook = wb;
    state.active_workbook_sheet = 0;

    let now = format_now();
    state.execution_log.push(format!("[{now}] Berhasil memuat berkas Excel: {source_name}"));
    state.execution_log.push(format!(
        "[{now}] Diekstrak {} berkas konten ({} CSV, {} Teks, {} Aset).",
        state.content_files.len(),
        report.csv.len(),
        report.text.len(),
        report.assets.len(),
    ));
    state.status_message = Some((format!("Workbook {source_name} berhasil dimuat"), true));
    refresh_detected_slots(state);
    state.is_dirty = false;
}
