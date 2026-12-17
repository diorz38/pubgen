//! BRS cover generation, Indonesian date helpers, map overlay, and AI cover generation triggers.

use designcraft_imagegen as imagegen;

use super::super::{DesignApp, PubgenState, Value, json};
use super::render::{
    ensure_back_cover_at_end, ensure_back_cover_on_left, ensure_back_cover_slot, execute_generate_back_cover, execute_generate_front_cover,
    execute_generate_inside_cover, get_cover_text_vals, replace_existing_covers, resolve_template_path,
};
use super::resolve_cover_image;

const INDONESIAN_MONTH_NAMES: [&str; 12] =
    ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"];

pub fn parse_flexible_date(raw: &str) -> Option<chrono::NaiveDate> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }

    // 1. Try Excel numeric serial date (e.g. "46296", "46296.0", "46266")
    if let Ok(num) = s.parse::<f64>() {
        let days = num.floor() as i64;
        // Excel 1900 date system (accounting for the 1900-02-29 leap-year bug)
        // Days 1..59: 1899-12-31 base. Days >= 60: 1899-12-30 base.
        let base = if days >= 60 {
            chrono::NaiveDate::from_ymd_opt(1899, 12, 30)
        } else if days > 0 {
            chrono::NaiveDate::from_ymd_opt(1899, 12, 31)
        } else {
            None
        };
        if let Some(base_date) = base
            && let Some(date) = base_date.checked_add_signed(chrono::Duration::days(days))
        {
            use chrono::Datelike;
            if (1900..=2100).contains(&date.year()) {
                return Some(date);
            }
        }
    }

    let date_part = s.split_whitespace().next().unwrap_or(s);

    // 2. Try ISO format: "YYYY-MM-DD"
    if let Ok(date) = chrono::NaiveDate::parse_from_str(date_part, "%Y-%m-%d") {
        return Some(date);
    }

    // 3. Try slash formats: "DD/MM/YYYY" or "D/M/YYYY"
    if let Ok(date) = chrono::NaiveDate::parse_from_str(date_part, "%d/%m/%Y") {
        return Some(date);
    }

    // 4. Try dash formats: "DD-MM-YYYY"
    if let Ok(date) = chrono::NaiveDate::parse_from_str(date_part, "%d-%m-%Y") {
        return Some(date);
    }

    None
}

pub fn format_indonesian_date(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    if let Some(date) = parse_flexible_date(s) {
        use chrono::Datelike;
        let day = date.day();
        let month_idx = (date.month().saturating_sub(1)) as usize;
        let month_name = INDONESIAN_MONTH_NAMES.get(month_idx).unwrap_or(&"");
        let year = date.year();
        return format!("{day} {month_name} {year}");
    }
    s.to_string()
}

pub fn format_indonesian_month_year(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    if let Some(date) = parse_flexible_date(s) {
        use chrono::Datelike;
        let month_idx = (date.month().saturating_sub(1)) as usize;
        let month_name = INDONESIAN_MONTH_NAMES.get(month_idx).unwrap_or(&"");
        let year = date.year();
        return format!("{month_name} {year}");
    }

    // If text already contains month name and/or year, e.g. "September 2026" or "October 2026"
    let lower = s.to_lowercase();
    let month_pairs = [
        (&["januari", "january", "jan"][..], "Januari"),
        (&["februari", "february", "feb"][..], "Februari"),
        (&["maret", "march", "mar"][..], "Maret"),
        (&["april", "apr"][..], "April"),
        (&["mei", "may"][..], "Mei"),
        (&["juni", "june", "jun"][..], "Juni"),
        (&["juli", "july", "jul"][..], "Juli"),
        (&["agustus", "august", "aug", "agt"][..], "Agustus"),
        (&["september", "sep"][..], "September"),
        (&["oktober", "october", "okt", "oct"][..], "Oktober"),
        (&["november", "nov"][..], "November"),
        (&["desember", "december", "des", "dec"][..], "Desember"),
    ];

    let mut found_month = None;
    for (aliases, id_name) in month_pairs {
        for alias in aliases {
            if lower.contains(alias) {
                found_month = Some(id_name);
                break;
            }
        }
        if found_month.is_some() {
            break;
        }
    }

    // Look for 4-digit year (1900..=2099)
    let year_re = regex::Regex::new(r"\b(19\d\d|20\d\d)\b").ok();
    let found_year = year_re.as_ref().and_then(|re| re.find(s)).map(|m| m.as_str());

    match (found_month, found_year) {
        (Some(m), Some(y)) => format!("{m} {y}"),
        (Some(m), None) => m.to_string(),
        _ => s.to_string(),
    }
}

pub fn execute_generate_brs_cover(app: &mut DesignApp, st: &PubgenState) -> Result<String, String> {
    execute_generate_brs_front_and_point(app, st)?;
    execute_generate_brs_back_cover(app, st)?;
    Ok("Cover pages generated successfully: Front Cover, Point Page, Back Cover (BPS Berita Resmi Statistik)".to_string())
}

pub fn format_agency_office(s: &str) -> String {
    let s = s.trim();
    if s.contains('\n') {
        return s.to_string();
    }
    for prefix in &["BADAN PUSAT STATISTIK ", "Badan Pusat Statistik ", "BPS "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            let p = prefix.trim();
            return format!("{p}\n{}", rest.trim());
        }
    }
    s.to_string()
}

pub fn execute_generate_brs_front_and_point(app: &mut DesignApp, st: &PubgenState) -> Result<String, String> {
    replace_existing_covers(app, st)?;
    let tpl_path = resolve_template_path("assets/templates/covers/brs/brs.designcraft")
        .ok_or("BRS cover template not found. Install the 'BPS Berita Resmi Statistik (BRS)' add-on from Add-ons & Market.")?;
    let tpl_path_str = tpl_path.to_string_lossy().to_string();

    let cov_opt = st.excel_cover.as_ref();

    let raw_title = cov_opt.map(|c| c.title1.as_str()).filter(|s| !s.trim().is_empty()).unwrap_or(if st.cover_title.trim().is_empty() {
        "Perkembangan Nilai Tukar Petani"
    } else {
        st.cover_title.trim()
    });

    let raw_month = cov_opt
        .map(|c| c.release_month.as_str())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| cov_opt.map(|c| c.release_date.as_str()).filter(|s| !s.trim().is_empty()))
        .unwrap_or("");
    let fmt_month = format_indonesian_month_year(raw_month);

    let title_text = if !fmt_month.is_empty() && !raw_title.to_lowercase().contains(&fmt_month.to_lowercase()) {
        format!("{raw_title} {fmt_month}")
    } else {
        raw_title.to_string()
    };

    let release_no = cov_opt.map(|c| c.release_no.as_str()).unwrap_or("").trim();
    let release_date = cov_opt
        .map(|c| c.release_date.as_str())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| cov_opt.map(|c| c.release_month.as_str()).filter(|s| !s.trim().is_empty()))
        .unwrap_or("")
        .trim();
    let release_info = if !release_no.is_empty() {
        let fmt_date = format_indonesian_date(release_date);
        let prefix = if release_no.to_lowercase().starts_with("no") { "" } else { "No. " };
        if !fmt_date.is_empty() { format!("{prefix}{release_no}, {fmt_date}") } else { format!("{prefix}{release_no}") }
    } else {
        "No. 61/10/32/Th. XXVIII, 1 Oktober 2026".to_string()
    };

    let point_text = cov_opt
        .map(|c| c.point.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Nilai Tukar Petani Jawa Barat September 2026 sebesar 120,54 atau naik 0,99 persen dibandingkan Agustus 2026 (2018 = 100).");

    let raw_agency = if let Some(cov) = cov_opt
        && !cov.pub_office.trim().is_empty()
    {
        cov.pub_office.trim()
    } else if !st.cover_agency_text.trim().is_empty() && st.cover_agency_text.trim() != "BADAN PUSAT STATISTIK\nKABUPATEN KARAWANG" {
        st.cover_agency_text.trim()
    } else if let Some(cov) = cov_opt
        && !cov.agency.trim().is_empty()
    {
        cov.agency.trim()
    } else if let Some(cov) = cov_opt
        && !cov.pic_office.trim().is_empty()
    {
        cov.pic_office.trim()
    } else {
        "BADAN PUSAT STATISTIK\nPROVINSI JAWA BARAT"
    };
    let agency_text = format_agency_office(raw_agency);

    let base_dir = std::path::Path::new(&st.excel_source_path).parent();
    let resolve_img = |p: &str| -> String {
        let p = p.trim();
        if p.is_empty() {
            return String::new();
        }
        if std::path::Path::new(p).is_file() {
            return p.to_string();
        }
        if let Some(parent) = base_dir {
            let candidate = parent.join(p);
            if candidate.is_file() {
                return candidate.to_string_lossy().to_string();
            }
        }
        let sample_cand = std::path::Path::new("plan/pubgen/samples/brs").join(p);
        if sample_cand.is_file() {
            return sample_cand.to_string_lossy().to_string();
        }
        p.to_string()
    };

    let hero_path = resolve_img(cov_opt.map(|c| c.image_hero.as_str()).unwrap_or(""));
    let logo_path = resolve_img(if !st.cover_image_logo.trim().is_empty() {
        st.cover_image_logo.trim()
    } else {
        cov_opt.map(|c| c.logo.as_str()).unwrap_or("assets/862.png")
    });
    let qr_path = resolve_img(cov_opt.map(|c| c.qr_code.as_str()).unwrap_or("qr61.png"));
    let theme1_path = resolve_img(cov_opt.map(|c| c.image_theme1.as_str()).unwrap_or("theme1.png"));

    let points_text = if let Some(cov) = cov_opt
        && !cov.points_body.is_empty()
    {
        cov.points_body.join("\n")
    } else {
        String::new()
    };

    let mut front_text_slots = serde_json::Map::new();
    front_text_slots.insert("agency".into(), json!(agency_text));
    front_text_slots.insert("release_info".into(), json!(release_info));
    front_text_slots.insert("header_title".into(), json!("BERITA\u{2028}RESMI\u{2028}STATISTIK"));
    front_text_slots.insert("point".into(), json!(point_text));
    front_text_slots.insert("title".into(), json!(title_text));

    let mut front_image_slots = serde_json::Map::new();
    if !hero_path.is_empty() {
        front_image_slots.insert("hero".into(), json!(hero_path));
    }
    if !logo_path.is_empty() {
        front_image_slots.insert("logo".into(), json!(logo_path));
    }
    if !qr_path.is_empty() {
        front_image_slots.insert("qr".into(), json!(qr_path));
    }

    let had_single_blank_page = {
        let active = app.session.active();
        active.map(|s| s.doc.page_count() == 1 && s.doc.spreads.first().is_some_and(|sp| sp.items.is_empty())).unwrap_or(false)
    };

    app.run(
        "template.page.apply",
        json!({
            "path": tpl_path_str,
            "spread_index": 0,
            "before": 0,
            "slots": {
                "text": front_text_slots,
                "image": front_image_slots,
            }
        }),
    )
    .map_err(|e| format!("Failed to apply BRS front cover: {e}"))?;

    if had_single_blank_page {
        let _ = app.run("layout.pages.delete", json!({"pages": [1]}));
    }

    let mut point_text_slots = serde_json::Map::new();
    if !points_text.is_empty() {
        point_text_slots.insert("points_body".into(), json!(points_text));
    }
    let mut point_image_slots = serde_json::Map::new();
    if !theme1_path.is_empty() {
        point_image_slots.insert("theme1".into(), json!(theme1_path));
    }

    app.run(
        "template.page.apply",
        json!({
            "path": tpl_path_str,
            "spread_index": 1,
            "after": 0,
            "slots": {
                "text": point_text_slots,
                "image": point_image_slots,
            }
        }),
    )
    .map_err(|e| format!("Failed to apply BRS point page: {e}"))?;

    Ok("Front cover and point page generated (BPS Berita Resmi Statistik)".to_string())
}

pub fn execute_generate_brs_back_cover(app: &mut DesignApp, st: &PubgenState) -> Result<String, String> {
    let tpl_path = resolve_template_path("assets/templates/covers/brs/brs.designcraft")
        .ok_or("BRS cover template not found. Install the 'BPS Berita Resmi Statistik (BRS)' add-on from Add-ons & Market.")?;
    let tpl_path_str = tpl_path.to_string_lossy().to_string();
    let cov_opt = st.excel_cover.as_ref();

    let base_dir = std::path::Path::new(&st.excel_source_path).parent();
    let resolve_img = |p: &str| -> String {
        let p = p.trim();
        if p.is_empty() {
            return String::new();
        }
        if std::path::Path::new(p).is_file() {
            return p.to_string();
        }
        if let Some(parent) = base_dir {
            let candidate = parent.join(p);
            if candidate.is_file() {
                return candidate.to_string_lossy().to_string();
            }
        }
        let sample_cand = std::path::Path::new("plan/pubgen/samples/brs").join(p);
        if sample_cand.is_file() {
            return sample_cand.to_string_lossy().to_string();
        }
        p.to_string()
    };

    let theme2_path = resolve_img(cov_opt.map(|c| c.image_theme2.as_str()).unwrap_or("theme2.png"));
    let pic_photo_path = resolve_img(cov_opt.map(|c| c.pic_photo.as_str()).unwrap_or("yana.jpg"));
    let qr_path = resolve_img(cov_opt.map(|c| c.qr_code.as_str()).unwrap_or("qr61.png"));
    let logo_path = resolve_img(if !st.cover_image_logo.trim().is_empty() {
        st.cover_image_logo.trim()
    } else {
        cov_opt.map(|c| c.logo.as_str()).unwrap_or("assets/862.png")
    });

    let pic_name = cov_opt.map(|c| c.pic_name.as_str()).filter(|s| !s.trim().is_empty()).unwrap_or("Yana Hendriana, S.ST");
    let contact_details = if let Some(cov) = cov_opt {
        let mut lines = Vec::new();
        if !cov.pic_position.trim().is_empty() {
            lines.push(cov.pic_position.trim().to_string());
        }
        if !cov.pic_office.trim().is_empty() {
            lines.push(cov.pic_office.trim().to_string());
        }
        if !cov.pic_phone.trim().is_empty() {
            lines.push(format!("Telp: {}", cov.pic_phone.trim()));
        }
        if !cov.pic_email.trim().is_empty() {
            lines.push(format!("E-mail: {}", cov.pic_email.trim()));
        }
        lines.join("\n")
    } else {
        "Ketua Tim Statistik Harga\nBPS Provinsi Jawa Barat\nTelp: (022) 7272595\nE-mail: yanah@bps.go.id".to_string()
    };
    let office_address = if !st.cover_office_address.trim().is_empty() {
        st.cover_office_address.trim()
    } else if let Some(cov) = cov_opt
        && !cov.office_address.trim().is_empty()
    {
        cov.office_address.trim()
    } else {
        "Jl. dr. Sutomo No. 6-8 Jakarta 10710\nTelp : (021) 3841195, 3842508, 3810291-4, Fax : (021) 3857046\nHomepage : http://www.bps.go.id   E-mail : bpshq@bps.go.id"
    };

    // Reserve the back cover's own page before the template's shapes are copied: with an even page
    // count the appended page would be the right page of the last body spread, and the parity
    // blank page inserted afterwards leaves a shape that bleeds past the cover's left edge behind
    // on it. Reserving first makes the shapes land on their final, lone left page.
    ensure_back_cover_slot(app)?;
    let page_count = app.session.active().map(|s| s.doc.page_count()).unwrap_or(2);
    let mut back_text_slots = serde_json::Map::new();
    back_text_slots.insert("contact_header".into(), json!("Untuk informasi lebih lanjut silakan hubungi:"));
    back_text_slots.insert("pic_name".into(), json!(pic_name));
    back_text_slots.insert("contact_details".into(), json!(contact_details));
    back_text_slots.insert("agency_back".into(), json!("BADAN PUSAT STATISTIK"));
    back_text_slots.insert("office_address".into(), json!(office_address));

    let mut back_image_slots = serde_json::Map::new();
    if !theme2_path.is_empty() {
        back_image_slots.insert("theme2".into(), json!(theme2_path));
    }
    if !pic_photo_path.is_empty() {
        back_image_slots.insert("pic_photo".into(), json!(pic_photo_path));
    }
    if !qr_path.is_empty() {
        back_image_slots.insert("qr_back".into(), json!(qr_path));
    }
    if !logo_path.is_empty() {
        back_image_slots.insert("logo_back".into(), json!(logo_path));
    }

    app.run(
        "template.page.apply",
        json!({
            "path": tpl_path_str,
            "spread_index": 2,
            "after": page_count.saturating_sub(1),
            "slots": {
                "text": back_text_slots,
                "image": back_image_slots,
            }
        }),
    )
    .map_err(|e| format!("Failed to apply BRS back cover: {e}"))?;

    ensure_back_cover_at_end(app);
    ensure_back_cover_on_left(app)?;

    Ok("Back cover generated successfully (BPS Berita Resmi Statistik)".to_string())
}

pub fn execute_generate_cover(app: &mut DesignApp, st: &PubgenState) -> Result<String, String> {
    if st.active_profile().id == "bps_brs" || st.cover_style == 13 {
        return execute_generate_brs_cover(app, st);
    }
    replace_existing_covers(app, st)?;
    let sname = execute_generate_front_cover(app, st)?;
    if st.cover_include_inside_back {
        execute_generate_inside_cover(app)?;
        execute_generate_back_cover(app, st)?;
        ensure_back_cover_at_end(app);
        Ok(format!("Cover pages generated successfully: Front Cover, Inside Cover, Back Cover ({sname})"))
    } else {
        Ok(format!("Cover page generated successfully ({sname})"))
    }
}

/// Dimensions of the first page (or standard A4 default if no document is open).
#[allow(dead_code)]
/// Overlays a stylized vector map on the front cover spread (Spread 0) based on `st.cover_add_map`.
pub fn apply_cover_map_overlay(app: &mut DesignApp, st: &PubgenState) -> Result<(), String> {
    let map = if st.cover_map_stock_idx == 999 && !st.cover_map_custom_path.trim().is_empty() {
        let spec = st.cover_map_custom_path.trim();
        let resolved = super::super::addons::resolve_addon_map(spec).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| spec.to_string());
        super::super::charts::stock_maps::load_cover_geo_map(&resolved)?
    } else {
        let stock_maps = super::super::addons::list_stock_cover_maps_with_addons();
        if let Some(m) = stock_maps.get(st.cover_map_stock_idx) {
            let name = m.path.to_string_lossy();
            let resolved =
                super::super::addons::resolve_addon_map(&name).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| name.into_owned());
            super::super::charts::stock_maps::load_cover_geo_map(&resolved)?
        } else {
            let resolved = super::super::addons::resolve_addon_map("PANGKALAN")
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| "PANGKALAN".to_string());
            super::super::charts::stock_maps::load_cover_geo_map(&resolved)?
        }
    };

    let (pw, ph) = get_cover_page_dimensions(app);

    // Target rectangle for the map on the cover page.
    // Scaled larger and positioned across lower-middle to bottom right (behind textboxes).
    let target_rect = match st.cover_map_style {
        0 => {
            // Watermark / Background silhouette: large coverage
            designcraft_geom::Rect { x0: pw * 0.06, y0: ph * 0.34, x1: pw * 0.82, y1: ph * 0.90 }
        }
        1 => {
            // Accent Hero: prominent size in lower-center / right
            designcraft_geom::Rect { x0: pw * 0.06, y0: ph * 0.34, x1: pw * 0.82, y1: ph * 0.90 }
        }
        _ => {
            // Outlines:
            designcraft_geom::Rect { x0: pw * 0.06, y0: ph * 0.34, x1: pw * 0.82, y1: ph * 0.90 }
        }
    };

    let projected = map.project_features(target_rect);

    let primary = if st.cover_color_primary.trim().is_empty() { "#0072bc" } else { st.cover_color_primary.trim() };
    let accent = if st.cover_color_accent.trim().is_empty() { "#f5ab19" } else { st.cover_color_accent.trim() };
    let dark = if st.cover_color_dark.trim().is_empty() { "#122647" } else { st.cover_color_dark.trim() };

    let mut emitted_ids = Vec::new();

    for pf in &projected {
        let is_hi = map.features.get(pf.feature_idx).map(|f| f.is_highlighted()).unwrap_or(false);

        let (fill, stroke, stroke_weight) = match st.cover_map_style {
            0 => {
                // Watermark / Silhouette:
                if is_hi { (accent, primary, 1.25) } else { ("#F1F5F9", "#CBD5E1", 0.5) }
            }
            1 => {
                // Accent Hero:
                if is_hi { (accent, dark, 1.5) } else { (primary, "#FFFFFF", 0.75) }
            }
            _ => {
                // Outlines only:
                if is_hi { ("[None]", accent, 1.75) } else { ("[None]", "#94A3B8", 0.75) }
            }
        };

        for ring in &pf.polygons {
            if let Ok(id) = super::super::charts::emitter::emit_polygon(&mut app.session, 0, ring, fill, stroke, stroke_weight) {
                emitted_ids.push(id);
            }
        }
    }

    let group_id = if emitted_ids.len() > 1 {
        app.run("object.group", serde_json::json!({"ids": emitted_ids})).ok().and_then(|v| v.get("id").and_then(serde_json::Value::as_u64))
    } else {
        None
    };

    // Ensure the decorative map is positioned behind all textboxes and logo,
    // but in front of background shapes and hero/landscape photo frames.
    let map_item_ids: std::collections::HashSet<u64> = if let Some(gid) = group_id {
        let mut s = std::collections::HashSet::new();
        s.insert(gid);
        s
    } else {
        emitted_ids.into_iter().collect()
    };

    let _ = app.session.edit(|doc, _| {
        let non_empty_stories: std::collections::HashSet<_> =
            doc.stories.iter().filter(|(_, s)| !s.text.trim().is_empty()).map(|(&id, _)| id).collect();

        if let Some(sp) = doc.spreads.first_mut() {
            let sp = std::sync::Arc::make_mut(sp);
            let mut non_map_items = Vec::new();
            let mut map_items = Vec::new();

            for mut it in sp.items.iter().cloned() {
                if map_item_ids.contains(&it.id.0) {
                    std::sync::Arc::make_mut(&mut it).label = "cover:map".to_string();
                    map_items.push(it);
                } else {
                    non_map_items.push(it);
                }
            }

            // Find the last photo/hero/landscape item index among non_map_items.
            let last_photo_idx = non_map_items.iter().rposition(|it| {
                it.label.contains("landscape")
                    || it.label.contains("hero")
                    || it.label.contains("background")
                    || it.name.contains("landscape")
                    || it.name.contains("hero")
                    || it.name.contains("background")
                    || (it.graphic().is_some() && !it.label.contains("logo") && !it.name.contains("logo"))
            });

            // Find the insertion index: strictly after any background/photo items, and before all textboxes / logo.
            let insert_idx = if let Some(photo_idx) = last_photo_idx {
                let after_photo = non_map_items.iter().enumerate().skip(photo_idx + 1).find(|(_, it)| {
                    it.is_text_frame()
                        || it.label.contains("text")
                        || it.name.contains("text")
                        || it.label.contains("logo")
                        || it.name.contains("logo")
                });
                if let Some((idx, _)) = after_photo { idx } else { (photo_idx + 1).min(non_map_items.len()) }
            } else {
                non_map_items
                    .iter()
                    .position(|it| {
                        if it.label.contains("text") || it.name.contains("text") {
                            return true;
                        }
                        if let designcraft_doc::Content::Text(tf) = &it.content {
                            return non_empty_stories.contains(&tf.story);
                        }
                        false
                    })
                    .unwrap_or(non_map_items.len())
            };

            let mut reordered = Vec::with_capacity(non_map_items.len() + map_items.len());
            reordered.extend(non_map_items.drain(..insert_idx));
            reordered.extend(map_items);
            reordered.extend(non_map_items);
            sp.items = reordered.into();
            sp.relayout();
        }
        Ok(serde_json::Value::Null)
    });

    Ok(())
}

/// Directory holding generated cover images; uses `<cwd>/outputs/ai_covers` when writable and
/// outside the application install folder, otherwise falls back to a writable user `PubGen/outputs` folder.
pub(crate) fn ai_cover_output_dir() -> std::path::PathBuf {
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(std::path::Path::to_path_buf));
    if let Ok(cwd) = std::env::current_dir()
        && !exe_dir.as_deref().is_some_and(|ed| cwd.starts_with(ed))
    {
        let dir = cwd.join("outputs").join("ai_covers");
        if std::fs::create_dir_all(&dir).is_ok() {
            return dir;
        }
    }
    for base in super::super::workspace::user_pubgen_outputs_fallback_dirs() {
        let dir = base.join("ai_covers");
        if std::fs::create_dir_all(&dir).is_ok() {
            return dir;
        }
    }
    std::env::temp_dir().join("pgs-outputs").join("ai_covers")
}

/// Resolve generated cover output once so later placement never depends on process CWD.
pub(crate) fn ai_cover_output_path(filename: &str) -> std::path::PathBuf {
    ai_cover_output_dir().join(filename)
}

/// Aspect matching the portrait A4 `100_ai_base.designcraft` front cover.
pub(crate) fn ai_cover_aspect() -> imagegen::Aspect {
    super::super::ai_cover_job::aspect_for_dimensions(595.2755905511812, 841.8897637795277)
}

pub(crate) fn get_cover_page_dimensions(app: &DesignApp) -> (f64, f64) {
    let Some(s) = app.session.active() else { return (595.2755905511812, 841.8897637795277) };
    let Some(sp) = s.doc.spreads.first() else { return (595.2755905511812, 841.8897637795277) };
    let Some(p) = sp.pages.first() else { return (595.2755905511812, 841.8897637795277) };
    (p.width, p.height)
}

/// Apply the AI Base cover template (`100_ai_base.designcraft`) with the generated background image.
pub fn apply_ai_cover_result(app: &mut DesignApp, st: &PubgenState, bg_path: &str) -> Result<String, String> {
    let preset = super::super::ai_cover::preset(st.cover_style).ok_or_else(|| format!("Unsupported AI cover style: {}", st.cover_style))?;
    apply_ai_cover_front(app, st, bg_path)?;

    let sname = format!("AI {}", preset.name);
    if st.cover_include_inside_back {
        execute_generate_inside_cover(app)?;
        execute_generate_back_cover(app, st)?;
        ensure_back_cover_at_end(app);
        Ok(format!("Cover pages generated successfully: Front Cover, Inside Cover, Back Cover ({sname})"))
    } else {
        Ok(format!("Cover page generated successfully ({sname})"))
    }
}

/// Apply only the AI Base front cover page (no inside/back pages).
pub(crate) fn apply_ai_cover_front(app: &mut DesignApp, st: &PubgenState, bg_path: &str) -> Result<String, String> {
    let preset = super::super::ai_cover::preset(st.cover_style).ok_or_else(|| format!("Unsupported AI cover style: {}", st.cover_style))?;
    let palette = preset.palettes.get(st.cover_ai_palette).unwrap_or(&preset.palettes[0]);

    let tpl_path = "assets/templates/covers/100_ai_base.designcraft";
    let tpl_file = resolve_template_path(tpl_path).ok_or_else(|| format!("AI cover template not found: {tpl_path}"))?;
    let tpl_path_str = tpl_file.to_string_lossy().to_string();

    let (title_text, title2_text, year_text, volume_text, cat_text, code_text) = get_cover_text_vals(st);
    let agency_text = if st.cover_agency_text.trim().is_empty() { "BADAN PUSAT STATISTIK\nKABUPATEN KARAWANG" } else { st.cover_agency_text.trim() };
    let logo = resolve_cover_image(if st.cover_image_logo.trim().is_empty() { "outputs/bps_logo.png" } else { st.cover_image_logo.trim() });

    let primary = if st.cover_color_primary.trim().is_empty() { palette.primary } else { st.cover_color_primary.trim() };
    let accent = if st.cover_color_accent.trim().is_empty() { palette.accent } else { st.cover_color_accent.trim() };
    let dark = if st.cover_color_dark.trim().is_empty() { palette.dark } else { st.cover_color_dark.trim() };

    let mut text_slots = serde_json::Map::new();
    text_slots.insert("title".into(), json!(title_text));
    text_slots.insert("title#2".into(), json!(title2_text));

    let title_en_candidate = if !st.cover_title_en.trim().is_empty() {
        st.cover_title_en.trim()
    } else if st.translate_with_ai {
        st.translations.get(title_text.trim()).map(String::as_str).unwrap_or("")
    } else {
        ""
    };
    if st.bilingual_output
        && !title_en_candidate.is_empty()
        && !title2_text.eq_ignore_ascii_case(title_en_candidate)
        && !title2_text.to_lowercase().contains(&title_en_candidate.to_lowercase())
    {
        text_slots.insert("title_en".into(), json!(title_en_candidate));
    }
    text_slots.insert("year".into(), json!(year_text));
    text_slots.insert("volume".into(), json!(volume_text));
    text_slots.insert("catalogue".into(), json!(cat_text));
    text_slots.insert("code".into(), json!(code_text));
    text_slots.insert("agency".into(), json!(agency_text));

    let mut apply_params = json!({
        "path": tpl_path_str,
        "before": 0,
        "slots": {
            "text": text_slots,
            "image": {
                "background": bg_path,
                "logo": logo,
            }
        },
        "palette": {
            "Primary": primary,
            "Accent": accent,
            "Dark": dark,
        }
    });
    if !st.doc_language.trim().is_empty() {
        apply_params["lang"] = json!(st.doc_language.trim());
    }

    // The template apply inserts a page before the seeded blank page. Remember the
    // seed so the leftover blank can be dropped after the apply.
    let had_single_blank_page =
        app.session.active().map(|s| s.doc.page_count() == 1 && s.doc.spreads.first().is_some_and(|sp| sp.items.is_empty())).unwrap_or(false);

    app.run("template.page.apply", apply_params).map_err(|e| format!("Failed to apply AI cover template: {e}"))?;

    crate::canvas::go_to_page(app, 0);

    // Clean up redundant title_en if empty or duplicate
    let _ = app.session.edit(|doc, _| {
        let mut title_en_stories = Vec::new();
        let mut redundant_items = Vec::new();
        if let Some(sp) = doc.spreads.first() {
            for item in &sp.items {
                if item.label.starts_with("#slot:text:title_en") || item.name.starts_with("#slot:text:title_en") {
                    if let designcraft_doc::Content::Text(tf) = &item.content
                        && let Some(story) = doc.story(tf.story)
                    {
                        if story.text.trim().is_empty() || title2_text.eq_ignore_ascii_case(story.text.trim()) {
                            redundant_items.push(item.id);
                        } else {
                            title_en_stories.push(tf.story);
                        }
                    } else {
                        redundant_items.push(item.id);
                    }
                }
            }
        }
        if let Some(sp) = doc.spreads.first_mut() {
            let sp = std::sync::Arc::make_mut(sp);
            if let Some(pg) = sp.pages.first_mut() {
                pg.margins = designcraft_doc::Margins::uniform(0.0);
                pg.local_margins = true;
            }
            for item in &mut sp.items {
                if item.label.starts_with("#slot:image:background") || item.name.starts_with("#slot:image:background") {
                    let it = std::sync::Arc::make_mut(item);
                    it.label = format!("#slot:image:background #ai_preset:{}", preset.name);
                    let bounds = it.inner_bounds();
                    if let designcraft_doc::Content::Graphic(g) = &mut it.content {
                        g.fit_align = 5; // Center-Right: crop right half for Front Cover
                        if let Some(xf) = g.fitted(bounds, designcraft_doc::Fitting::FillProportionally) {
                            g.xf = xf;
                        }
                    }
                }
            }
            if !redundant_items.is_empty() {
                sp.items.retain(|it| !redundant_items.contains(&it.id));
            }
            sp.relayout();
        }
        doc.drop_orphan_frames();
        for sid in title_en_stories {
            if let Some(story) = doc.story_mut(sid) {
                for c in &mut story.chars {
                    c.format.over.font_style = Some("Italic".to_string());
                }
            }
        }
        Ok(())
    });

    // Drop the seeded blank page left behind by the template apply.
    if had_single_blank_page {
        let _ = app.run("layout.pages.delete", json!({ "pages": [1] }));
    }

    Ok(format!("Cover page generated successfully (AI {})", preset.name))
}

/// Trigger cover generation from the UI: style < 100 runs synchronously; style >= 100 spawns CoverJob.
pub fn trigger_generate_cover(app: &mut DesignApp, st: &mut PubgenState, ctx: egui::Context) {
    if super::super::ai_cover::preset_index(st.cover_style).is_none() {
        let res = execute_generate_cover(app, st);
        st.cover_status = Some(match res {
            Ok(msg) => (msg, true),
            Err(err) => (err, false),
        });
        return;
    }

    let Some(preset) = super::super::ai_cover::preset(st.cover_style) else {
        st.cover_status = Some((format!("Unsupported cover style: {}", st.cover_style), false));
        return;
    };

    if !st.excel_batch_covers.is_empty() && st.excel_batch_covers.len() > 1 {
        let aspect = ai_cover_aspect();
        let items: Vec<super::super::ai_cover_job::CoverBatchItem> = st
            .excel_batch_covers
            .iter()
            .map(|c| {
                let style = super::super::excel::cover_style_index(&c.style).unwrap_or(st.cover_style);
                let palette = super::super::ai_cover::preset(style)
                    .and_then(|p| p.palettes.iter().position(|pal| pal.name.eq_ignore_ascii_case(&c.palette)))
                    .unwrap_or(st.cover_ai_palette);
                let title = c.title1.clone();
                let seed = super::super::ai_cover_job::seed_from_title(&title);
                let prompt = if let Some(p) = super::super::ai_cover::preset(style) {
                    let pal = p.palettes.get(palette).unwrap_or(&p.palettes[0]);
                    super::super::ai_cover::build_prompt(p, pal)
                } else {
                    String::new()
                };
                let neg_prompt = imagegen::GenRequest::clean_cover_negative_prompt();
                let req = imagegen::GenRequest::new(prompt, neg_prompt, aspect, 18).with_seed(seed);
                let filename = format!("ai_cover_batch_{}_{}.png", style, seed);
                let output_path = ai_cover_output_path(&filename);
                super::super::ai_cover_job::CoverBatchItem {
                    title,
                    title2: c.title2.clone(),
                    title_en: c.title_en.clone(),
                    year: c.year.clone(),
                    volume: c.volume.clone(),
                    catalogue: c.catalogue.clone(),
                    code: c.code.clone(),
                    agency: c.agency.clone(),
                    logo: c.logo.clone(),
                    cover_style: style,
                    palette_index: palette,
                    req,
                    output_path,
                }
            })
            .collect();
        trigger_generate_cover_batch(app, st, items, ctx);
        return;
    }

    if !imagegen::compiled_in() {
        st.cover_status = Some(("AI Base covers need a build with --features ai-cover-online.".into(), false));
        return;
    }

    if !super::super::ai_cover::AiCoverSetupDialog::key_configured(app) {
        st.cover_status = Some(("AI Base needs a Cloudflare account: click AI Setup\u{2026} above to set up.".into(), false));
        return;
    }

    let palette = preset.palettes.get(st.cover_ai_palette).unwrap_or(&preset.palettes[0]);
    let prompt = super::super::ai_cover::build_prompt(preset, palette);
    let neg_prompt = imagegen::GenRequest::clean_cover_negative_prompt();
    // `100_ai_base.designcraft` is a portrait A4 front cover, not a landscape spread.
    let aspect = ai_cover_aspect();
    let (title_text, _, _, _, _, _) = get_cover_text_vals(st);
    let seed = super::super::ai_cover_job::seed_from_title(title_text);
    let req = imagegen::GenRequest::new(prompt, neg_prompt, aspect, 18).with_seed(seed);

    let Some(creds) = super::super::ai_cover::AiCoverSetupDialog::cover_credentials(&app.session.prefs) else {
        st.cover_status = Some(("The selected cover credential source is not usable — open AI Setup\u{2026} and verify again.".into(), false));
        return;
    };

    let timestamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let filename = format!("ai_cover_{}_{}_{}.png", st.cover_style, st.cover_ai_palette, timestamp);
    let output_path = ai_cover_output_path(&filename);

    let job = super::super::ai_cover_job::CoverJob::spawn_creds(creds, req, output_path, ctx);
    st.cover_job = Some(job);
    st.cover_status = Some(("Generating AI cover\u{2026}".into(), true));
}

/// Apply one completed cover background to a spread in the document.
pub fn apply_ai_cover_batch_item(app: &mut DesignApp, st: &PubgenState, title: &str, bg_path: &str) -> Result<String, String> {
    let preset = super::super::ai_cover::preset(st.cover_style).unwrap_or(&super::super::ai_cover::AI_PRESETS[0]);
    let palette = preset.palettes.get(st.cover_ai_palette).unwrap_or(&preset.palettes[0]);
    let tpl_path = "assets/templates/covers/100_ai_base.designcraft";
    let tpl_file = resolve_template_path(tpl_path).ok_or_else(|| format!("AI cover template not found: {tpl_path}"))?;
    let tpl_path_str = tpl_file.to_string_lossy().to_string();

    let logo = resolve_cover_image(if st.cover_image_logo.trim().is_empty() { "outputs/bps_logo.png" } else { st.cover_image_logo.trim() });
    let agency_text = if st.cover_agency_text.trim().is_empty() { "BADAN PUSAT STATISTIK\nKABUPATEN KARAWANG" } else { st.cover_agency_text.trim() };
    let primary = if st.cover_color_primary.trim().is_empty() { palette.primary } else { st.cover_color_primary.trim() };
    let accent = if st.cover_color_accent.trim().is_empty() { palette.accent } else { st.cover_color_accent.trim() };
    let dark = if st.cover_color_dark.trim().is_empty() { palette.dark } else { st.cover_color_dark.trim() };

    let mut text_slots = serde_json::Map::new();
    text_slots.insert("title".into(), json!(title));
    text_slots.insert("title#2".into(), json!(st.cover_title2));
    text_slots.insert("year".into(), json!(st.cover_year));
    text_slots.insert("volume".into(), json!(st.cover_volume));
    text_slots.insert("catalogue".into(), json!(st.cover_catalogue));
    text_slots.insert("code".into(), json!(st.cover_code_num));
    text_slots.insert("agency".into(), json!(agency_text));

    let mut apply_params = json!({
        "path": tpl_path_str,
        "slots": {
            "text": text_slots,
            "image": {
                "background": bg_path,
                "logo": logo,
            }
        },
        "palette": {
            "Primary": primary,
            "Accent": accent,
            "Dark": dark,
        }
    });
    if !st.doc_language.trim().is_empty() {
        apply_params["lang"] = json!(st.doc_language.trim());
    }

    app.run("template.page.apply", apply_params).map_err(|e| format!("Failed to apply AI cover template: {e}"))?;

    let _ = app.session.edit(|doc, _| {
        if let Some(sp) = doc.spreads.last_mut() {
            let sp = std::sync::Arc::make_mut(sp);
            if let Some(pg) = sp.pages.first_mut() {
                pg.margins = designcraft_doc::Margins::uniform(0.0);
                pg.local_margins = true;
            }
            for item in &mut sp.items {
                if item.label.starts_with("#slot:image:background") || item.name.starts_with("#slot:image:background") {
                    let it = std::sync::Arc::make_mut(item);
                    it.label = format!("#slot:image:background #ai_preset:{}", preset.name);
                    let bounds = it.inner_bounds();
                    if let designcraft_doc::Content::Graphic(g) = &mut it.content {
                        g.fit_align = 5; // Center-Right: crop right half for Front Cover
                        if let Some(xf) = g.fitted(bounds, designcraft_doc::Fitting::FillProportionally) {
                            g.xf = xf;
                        }
                    }
                }
            }
            sp.relayout();
        }
        Ok(())
    });

    Ok(format!("Cover applied for {title}"))
}

/// Trigger a batch of publication covers: checks re-run skip, pre-flight quota, and spawns worker.
pub fn trigger_generate_cover_batch(
    app: &mut DesignApp,
    st: &mut PubgenState,
    items: Vec<super::super::ai_cover_job::CoverBatchItem>,
    ctx: egui::Context,
) {
    if !imagegen::compiled_in() {
        st.cover_status = Some(("AI Base covers need a build with --features ai-cover-online.".into(), false));
        return;
    }
    if !super::super::ai_cover::AiCoverSetupDialog::key_configured(app) {
        st.cover_status = Some(("AI Base needs a Cloudflare account: click AI Setup\u{2026} above to set up.".into(), false));
        return;
    }

    // Filter out already generated covers
    let active_doc = app.session.active().map(|a| a.doc.clone());
    let mut pending_items = Vec::new();
    let mut already_generated = 0usize;

    for item in items {
        let preset_name = super::super::ai_cover::preset(item.cover_style).map(|p| p.name).unwrap_or("");
        if let Some(doc) = &active_doc
            && super::super::ai_cover_job::cover_page_exists(doc, &item.title, preset_name)
        {
            already_generated += 1;
            continue;
        }
        pending_items.push(item);
    }

    if pending_items.is_empty() {
        let msg = format!("All {already_generated} publication cover(s) already exist in document.");
        st.cover_status = Some((msg.clone(), true));
        st.card1_status = Some((msg.clone(), true));
        st.card3_status = Some((msg, true));
        return;
    }

    // Pre-flight quota estimate: if N > MAX_SAFE_FREE_BATCH, ask confirmation
    if let Some(warning) = super::super::ai_cover_job::preflight_quota_warning(pending_items.len()) {
        st.cover_batch_pending = Some(pending_items);
        st.cover_status = Some((warning.clone(), false));
        st.card1_status = Some((warning.clone(), false));
        st.card3_status = Some((warning, false));
        return;
    }

    trigger_generate_cover_batch_confirmed(app, st, pending_items, ctx);
}

/// Execute batch cover job after quota confirmation or when batch fits within safe limits.
pub fn trigger_generate_cover_batch_confirmed(
    app: &mut DesignApp,
    st: &mut PubgenState,
    items: Vec<super::super::ai_cover_job::CoverBatchItem>,
    ctx: egui::Context,
) {
    let Some(creds) = super::super::ai_cover::AiCoverSetupDialog::cover_credentials(&app.session.prefs) else {
        st.cover_status = Some(("The selected cover credential source is not usable — open AI Setup\u{2026} and verify again.".into(), false));
        return;
    };
    let job = super::super::ai_cover_job::CoverJob::spawn_batch_creds(creds, items, ctx);
    st.cover_job = Some(job);
    st.cover_status = Some(("Generating AI covers\u{2026}".into(), true));
}
pub(crate) struct CoverTextStyle<'a> {
    pub color: &'a str,
    pub font_family: &'a str,
    pub font_style: &'a str,
    pub size: f64,
    pub leading: Option<f64>,
    pub tracking: Option<f64>,
    pub align: &'a str,
}

pub(crate) fn add_cover_text_frame(app: &mut DesignApp, spread: usize, rect: [f64; 4], text: &str, style: CoverTextStyle<'_>) -> Result<u64, String> {
    let CoverTextStyle { color, font_family, font_style, size, leading, tracking, align } = style;
    let res = app
        .run(
            "frame.create",
            json!({
                "spread": spread,
                "rect": rect,
                "content": "text",
                "text": text,
                "caret": false,
            }),
        )
        .map_err(|e| format!("frame.create failed for '{text}': {e}"))?;

    let id = res.get("id").and_then(Value::as_u64).ok_or("Missing frame id")?;
    let story = res.get("story").and_then(Value::as_u64);

    let mut char_attrs = json!({
        "fontFamily": font_family,
        "fontStyle": font_style,
        "size": size,
    });
    if let Some(lead) = leading {
        char_attrs["leading"] = json!({"kind": "points", "value": lead});
    }
    if let Some(track) = tracking {
        char_attrs["tracking"] = json!(track);
    }

    if let Some(sid) = story {
        let _ = app.run("text.select", json!({"story": sid, "anchor": 0, "focus": text.len()}));
        let _ = app.run("object.color", json!({"color": color, "text": true}));
        let _ = app.run("type.char", json!({"attrs": char_attrs.clone()}));
        let _ = app.run("type.para", json!({"attrs": {"align": align}}));
    }

    let _ = app.run("selection.set", json!({"ids": [id]}));
    let _ = app.run("object.color", json!({"color": color, "text": true}));
    let _ = app.run("type.char", json!({"attrs": char_attrs}));
    let _ = app.run("type.para", json!({"attrs": {"align": align}}));

    Ok(id)
}
