#[allow(clippy::wildcard_imports)]
use super::*;

/// Apply an ingest report to the workspace state. `glossary_pairs` is the document's glossary
/// (`source`, `target`), supplied by the caller because only the ui-egui boundary can load the
/// bundled/user `BpsGlossary` asset (T8); it is what `glossary.json` is written from.
fn parse_bool_setting(v: &str) -> Option<bool> {
    let lower = v.trim().to_lowercase();
    if matches!(lower.as_str(), "yes" | "true" | "1") {
        Some(true)
    } else if matches!(lower.as_str(), "no" | "false" | "0") {
        Some(false)
    } else {
        v.parse::<bool>().ok()
    }
}

fn hydrate_toc_card(pc: &mut PublicationCard, card: &pubgen_core::PublicationCard, selected_profile: &str) {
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
            pc.toc_layout_style = usize::from(lower == "1" || lower.contains("tablepage") || lower.contains("bps"));
        }
    } else if let Some(val) = pc.settings.get("toc_layout_style").or_else(|| pc.settings.get("layout")) {
        let lower = val.to_lowercase();
        if lower == "1" || lower.contains("tablepage") || lower.contains("bps") {
            pc.toc_layout_style = 1;
        } else if let Ok(n) = val.parse::<usize>() {
            pc.toc_layout_style = n;
        }
    } else if (selected_profile == "bps_dda" || selected_profile.contains("dda")) && (pc.toc_style == "TOC Table" || pc.toc_style == "TOC Chart") {
        pc.toc_layout_style = 1;
    }
    if let Some(hi) = pc.settings.get("toc_hanging_indent").or_else(|| pc.settings.get("hanging_indent")).and_then(|v| parse_bool_setting(v)) {
        pc.toc_hanging_indent = hi;
    }
    if let Some(is) = pc.settings.get("toc_include_self").or_else(|| pc.settings.get("include_self")).and_then(|v| parse_bool_setting(v)) {
        pc.toc_include_self = is;
    }
    if let Some(pb) = pc.settings.get("toc_pair_bilingual").or_else(|| pc.settings.get("pair_bilingual")).and_then(|v| parse_bool_setting(v)) {
        pc.toc_pair_bilingual = pb;
    }
}

fn hydrate_table_card(pc: &mut PublicationCard, report: &pubgen_core::excel::IngestReport) {
    if let Some(s) = pc.settings.get("table_style") {
        pc.table_style = s.clone();
    }
    if let Some(s) = pc.settings.get("table_theme").or_else(|| pc.settings.get("theme")) {
        pc.table_theme = s.clone();
    }
    if let Some(s) = pc.settings.get("table_layout_preset") {
        pc.table_layout_preset = s.clone();
    }

    let matching_csv = report.csv.iter().find(|(path, _)| path == &pc.source || pc.source.ends_with(path));
    let Some((_, csv_bytes)) = matching_csv else { return };
    let Ok(csv_text) = std::str::from_utf8(csv_bytes) else { return };
    let lines: Vec<&str> = csv_text.lines().collect();
    let has_meta_lines = lines.iter().take(6).any(|l| {
        let lower = l.to_lowercase();
        lower.starts_with("title,") || lower.starts_with("title_en,") || lower.starts_with("subtitle,") || lower.starts_with("subtitle_en,")
    });
    if !(has_meta_lines || pc.title.eq_ignore_ascii_case("subtitle") || pc.title.starts_with("Tabel 2 ")) {
        return;
    }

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
            && (trimmed.starts_with("Tabel ") || trimmed.starts_with("\"Tabel ") || trimmed.starts_with("Table ") || trimmed.starts_with("\"Table "))
        {
            table_title_opt = Some(parts[0].trim().trim_matches('"').to_string());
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

fn hydrate_cover_card(
    pc: &mut PublicationCard,
    card: &pubgen_core::PublicationCard,
    state: &OrchestratorWorkspaceState,
    report: &pubgen_core::excel::IngestReport,
) {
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
    let copy_opt = |dst: &mut String, key: &str, fallback: &str| {
        if let Some(v) = pc.settings.get(key) {
            *dst = v.clone();
        } else if !fallback.is_empty() {
            *dst = fallback.to_string();
        }
    };
    copy_opt(&mut pc.cover_year, "year", "");
    copy_opt(&mut pc.cover_map_custom_path, "cover_map_custom_path", "");
    copy_opt(&mut pc.cover_volume, "volume", "");
    copy_opt(&mut pc.cover_catalogue, "catalogue", "");
    copy_opt(&mut pc.cover_code_num, "code", "");
    copy_opt(&mut pc.cover_release_no, "release_no", &state.meta_release_no);
    copy_opt(&mut pc.cover_release_date, "release_date", &state.meta_release_date);
    copy_opt(&mut pc.cover_release_month, "release_month", &state.meta_release_month);
    if let Some(po) = pc.settings.get("pub_office").or_else(|| pc.settings.get("agency")) {
        pc.cover_pub_office = po.clone();
    } else if !state.meta_agency.is_empty() {
        pc.cover_pub_office = state.meta_agency.clone();
    }
    copy_opt(&mut pc.cover_office_address, "office_address", "");
    copy_opt(&mut pc.cover_pic_name, "pic_name", "");
    copy_opt(&mut pc.cover_pic_photo, "pic_photo", "");
    copy_opt(&mut pc.cover_pic_phone, "pic_phone", "");
    copy_opt(&mut pc.cover_pic_email, "pic_email", "");
    copy_opt(&mut pc.cover_theme_preset, "theme", "");
    copy_opt(&mut pc.cover_ai_palette, "palette", "");

    if let Some(am) = pc.settings.get("add_map").and_then(|v| v.parse::<bool>().ok()) {
        pc.cover_add_map = am;
    }
    if let Some(ms) = pc.settings.get("cover_map_style").and_then(|v| v.parse::<u64>().ok()) {
        pc.cover_map_style = ms.min(u8::MAX as u64) as u8;
    }
    if let Some(mi) = pc.settings.get("cover_map_stock_idx").and_then(|v| v.parse::<u64>().ok()) {
        pc.cover_map_stock_idx = mi.min(999) as usize;
    }
    let style_spec = pc
        .settings
        .get("cover_style")
        .or_else(|| pc.settings.get("template"))
        .or_else(|| pc.settings.get("style"))
        .cloned();
    if let Some(tmpl) = style_spec {
        if let Some(idx) = super::cover_sync::resolve_cover_style_idx(&tmpl) {
            pc.cover_style_idx = idx;
            pc.cover_template = super::cover_sync::canonical_cover_template_for_style(idx).map(str::to_string).unwrap_or(tmpl);
        } else {
            pc.cover_template = tmpl;
        }
    } else if state.selected_profile == "bps_dda" || state.selected_profile == "bps_general_report" {
        pc.cover_template = "003_chevron_medallion.designcraft".to_string();
        pc.cover_style_idx = 3;
    }
    if let Some(ib) = pc.settings.get("inside_back").and_then(|v| v.parse::<bool>().ok()) {
        pc.cover_inside_back = ib;
    } else if state.selected_profile == "bps_dda"
        || state.selected_profile == "bps_general_report"
        || pc.settings.contains_key("office_address")
        || pc.settings.contains_key("event_theme")
    {
        pc.cover_inside_back = true;
    }
    pc.source = card.source.clone().unwrap_or_else(|| "csv/COV.csv".into());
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

fn hydrate_chart_card(pc: &mut PublicationCard, card: &pubgen_core::PublicationCard, cache: &std::collections::BTreeMap<String, Vec<u8>>) {
    apply_chart_appearance_settings(pc);
    if let Some(s) = pc.settings.get("chart_image") {
        pc.chart_image = s.clone();
    }
    if let Some(img) = card.settings.get("image").or_else(|| card.settings.get("chart_image")).and_then(|v| v.as_str()) {
        pc.chart_image = img.to_string();
    }
    let set_str = |dst: &mut String, key: &str| {
        if let Some(s) = card.settings.get(key).and_then(|v| v.as_str()) {
            *dst = s.to_string();
        }
    };
    let set_bool = |dst: &mut bool, key: &str| {
        if let Some(b) = card.settings.get(key).and_then(|v| v.as_bool()) {
            *dst = b;
        }
    };
    set_str(&mut pc.chart_category_col, "chart_category_col");
    if let Some(r) = card.settings.get("chart_data_start_row").and_then(|v| v.as_u64()) {
        pc.chart_data_start_row = r as usize;
    }
    if let Some(r) = card.settings.get("chart_data_end_row").and_then(|v| v.as_u64()) {
        pc.chart_data_end_row = r as usize;
    }
    set_str(&mut pc.chart_series_1_col, "chart_series_1_col");
    set_str(&mut pc.chart_series_1_label_id, "chart_series_1_label_id");
    set_str(&mut pc.chart_series_1_label_en, "chart_series_1_label_en");
    set_bool(&mut pc.chart_series_2_enabled, "chart_series_2_enabled");
    set_str(&mut pc.chart_series_2_col, "chart_series_2_col");
    set_str(&mut pc.chart_series_2_label_id, "chart_series_2_label_id");
    set_str(&mut pc.chart_series_2_label_en, "chart_series_2_label_en");
    set_bool(&mut pc.chart_series_3_enabled, "chart_series_3_enabled");
    set_str(&mut pc.chart_series_3_col, "chart_series_3_col");
    set_str(&mut pc.chart_series_3_label_id, "chart_series_3_label_id");
    set_str(&mut pc.chart_series_3_label_en, "chart_series_3_label_en");
    set_str(&mut pc.chart_max_value_override, "chart_max_value_override");
    set_bool(&mut pc.chart_show_value_labels, "chart_show_value_labels");
    set_bool(&mut pc.chart_show_legend, "chart_show_legend");
    set_bool(&mut pc.chart_show_grid, "chart_show_grid");
    set_str(&mut pc.chart_raw_data, "chart_raw_data");

    if (is_sample_chart_data(&pc.chart_raw_data) || pc.chart_raw_data.trim().is_empty())
        && !pc.source.is_empty()
        && pc.source != "Tanpa sumber"
        && pc.source != "Manual"
    {
        let src = pc.source.clone();
        load_chart_data_from_source(pc, &src, cache);
    }
}

fn hydrate_map_and_hf(pc: &mut PublicationCard, card: &pubgen_core::PublicationCard) {
    let set_str = |dst: &mut String, key: &str| {
        if let Some(s) = card.settings.get(key).and_then(|v| v.as_str()) {
            *dst = s.to_string();
        }
    };
    let set_bool = |dst: &mut bool, key: &str| {
        if let Some(b) = card.settings.get(key).and_then(|v| v.as_bool()) {
            *dst = b;
        }
    };
    if pc.kind == CardKind::MapChart {
        set_str(&mut pc.map_stock_name, "map_stock_name");
        set_str(&mut pc.map_custom_geojson, "map_custom_geojson");
        set_str(&mut pc.map_data_csv, "map_data_csv");
        pc.map_is_custom = card.settings.get("map_is_custom").and_then(|v| v.as_bool()).unwrap_or(!pc.map_custom_geojson.is_empty());
        set_str(&mut pc.map_chart_type, "map_chart_type");
        set_str(&mut pc.map_classification, "map_classification");
        set_str(&mut pc.map_color_palette, "map_color_palette");
        set_bool(&mut pc.map_show_labels, "map_show_labels");
        set_bool(&mut pc.map_show_legend, "map_show_legend");
    }
    set_bool(&mut pc.hf_enabled, "hf_enabled");
    set_bool(&mut pc.hf_scope_forward, "hf_scope_forward");
    set_str(&mut pc.hf_style, "hf_style");
    if let Some(sided) = card.settings.get("hf_sided").and_then(|v| v.as_u64()) {
        pc.hf_sided = sided as usize;
    }
    set_str(&mut pc.hf_header_single, "hf_header_single");
    set_str(&mut pc.hf_header_left, "hf_header_left");
    set_str(&mut pc.hf_header_right, "hf_header_right");
    set_str(&mut pc.hf_footer_single, "hf_footer_single");
    set_str(&mut pc.hf_footer_left, "hf_footer_left");
    set_str(&mut pc.hf_footer_right, "hf_footer_right");
    set_bool(&mut pc.hf_header_rule, "hf_header_rule");
    set_bool(&mut pc.hf_footer_rule, "hf_footer_rule");
    if let Some(n) = card.settings.get("hf_header_offset").and_then(|v| v.as_f64()) {
        pc.hf_header_offset = n;
    }
    if let Some(n) = card.settings.get("hf_footer_offset").and_then(|v| v.as_f64()) {
        pc.hf_footer_offset = n;
    }
}

fn hydrate_ingested_card(
    index: usize,
    card: &pubgen_core::PublicationCard,
    state: &OrchestratorWorkspaceState,
    report: &pubgen_core::excel::IngestReport,
) -> PublicationCard {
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
    match pc.kind {
        CardKind::Toc => hydrate_toc_card(&mut pc, card, &state.selected_profile),
        CardKind::Table => hydrate_table_card(&mut pc, report),
        CardKind::Cover => hydrate_cover_card(&mut pc, card, state, report),
        CardKind::Chart => hydrate_chart_card(&mut pc, card, &state.cached_content),
        _ => {}
    }
    if pc.title_en.is_empty() {
        if let Some(ten) = pc.settings.get("title_en").or_else(|| pc.settings.get("title2")) {
            pc.title_en = ten.clone();
        } else if !subtitle.is_empty() {
            pc.title_en = subtitle.to_string();
        }
    }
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
    hydrate_map_and_hf(&mut pc, card);
    pc
}

pub fn apply_ingest_report_to_state(
    state: &mut OrchestratorWorkspaceState,
    source_name: &str,
    report: &pubgen_core::excel::IngestReport,
    glossary_pairs: &[(String, String)],
) {
    apply_ingest_report_to_state_with_lang(state, source_name, report, glossary_pairs, "en");
}

pub fn apply_ingest_report_to_state_with_lang(
    state: &mut OrchestratorWorkspaceState,
    source_name: &str,
    report: &pubgen_core::excel::IngestReport,
    glossary_pairs: &[(String, String)],
    lang: &str,
) {
    state.recent_documents = vec![source_name.to_owned()];
    state.source_file_path = std::path::Path::new(source_name)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|_| source_name.to_owned());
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
        let cards: Vec<PublicationCard> =
            report.metadata.cards.iter().enumerate().map(|(index, card)| hydrate_ingested_card(index, card, state, report)).collect();
        state.cards = cards;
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
    state.execution_log.push(format!("[{now}] {}", crate::i18n::tr(lang, "Loaded Excel file: {name}").replace("{name}", source_name)));
    state.execution_log.push(format!(
        "[{now}] {}",
        crate::i18n::tr(lang, "Extracted {total} content files ({csv} CSV, {text} text, {assets} assets).")
            .replace("{total}", &state.content_files.len().to_string())
            .replace("{csv}", &report.csv.len().to_string())
            .replace("{text}", &report.text.len().to_string())
            .replace("{assets}", &report.assets.len().to_string())
    ));
    state.status_message = Some((crate::i18n::tr(lang, "Workbook {name} loaded").replace("{name}", source_name), true));
    refresh_detected_slots(state);
    state.is_dirty = false;
}
