//! Unit tests for Pubgen AI translation, glossary, and setup dialog.

use super::super::{PubgenState, execute_insert_table_matrix, file_en_same_as_file};
use super::translate_job::{
    BATCH_CHARS, BATCH_UNITS, DropReason, assembled_unit, drop_note, is_pure_kicker_or_num, parse_note_line, request_ranges, unit_segments,
};
#[allow(clippy::wildcard_imports)]
use super::*;
use crate::DesignApp;
use designcraft_translate as translate;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

#[cfg(test)]
mod unit_tests {
    #[allow(clippy::wildcard_imports)]
    use super::*;

    fn glossary() -> BpsGlossary {
        BpsGlossary::load("")
    }

    #[test]
    fn requests_group_units_up_to_the_batch_budget() {
        let short: Vec<String> = (0..40).map(|i| format!("para {i}")).collect();
        let ranges = request_ranges(&short);
        assert_eq!(ranges.iter().map(|(_, len)| len).sum::<usize>(), 40, "every segment is sent once");
        assert!(ranges.iter().all(|(_, len)| *len <= BATCH_UNITS));

        // Long paragraphs stop on the character budget before the count budget (3 x 3000 > 8000).
        let long: Vec<String> = (0..12).map(|_| "kata ".repeat(600)).collect();
        let ranges = request_ranges(&long);
        assert_eq!(ranges.first().map(|(_, len)| *len), Some(2));

        // One segment bigger than the whole budget still travels alone rather than be split.
        let one = vec!["x".repeat(BATCH_CHARS + 1)];
        assert_eq!(request_ranges(&one), vec![(0, 1)]);
    }

    #[test]
    fn a_keep_term_stays_itself_in_a_cell_and_inside_a_paragraph() {
        let mut g = BpsGlossary::default();
        g.set_official("Kecamatan", "Subdistrict");
        assert!(g.set_keep("Citeureup", true));
        assert_eq!(g.kept_terms(), vec!["Citeureup".to_string()]);

        // A whole cell resolves to the term itself, and the pair told to the model is an identity.
        assert_eq!(g.lookup("citeureup"), Some("Citeureup"));
        assert_eq!(g.lookup("Kecamatan"), Some("Subdistrict"));
        assert!(g.prompt_pairs().contains(&("Citeureup".to_string(), "Citeureup".to_string())));

        // Inside a paragraph it is masked out, so the model never sees it and the answer keeps it.
        let pairs = g.prompt_pairs();
        let source = "Desa Citeureup dan Kecamatan Citeureup";
        let masked = translate::mask(source, &pairs);
        assert!(!masked.text.contains("Citeureup"), "the term must not reach the model: {}", masked.text);
        let restored = translate::unmask_tolerant("Citeureup village and Citeureup subdistrict were mapped.", &masked);
        assert!(restored.contains("Citeureup"), "{restored}");

        // Clearing the mark brings the term back into the request.
        assert!(g.set_keep("Citeureup", false));
        assert!(!g.prompt_pairs().iter().any(|(id, en)| id == "Citeureup" && en == "Citeureup"));
        assert_eq!(g.lookup("Citeureup"), None, "no official English means nothing is applied");
    }

    #[test]
    fn translate_job_drafts_flag_prevents_unwanted_re_generation() {
        let job_normal = TranslateJob {
            #[cfg(not(target_arch = "wasm32"))]
            rx: Arc::new(std::sync::Mutex::new(std::sync::mpsc::channel().1)),
            #[cfg(not(target_arch = "wasm32"))]
            cancel: Arc::new(AtomicBool::new(false)),
            drafts: false,
            done: 0,
            total: 0,
            finished: true,
        };
        assert!(!job_normal.is_drafts());

        let job_drafts = TranslateJob {
            #[cfg(not(target_arch = "wasm32"))]
            rx: Arc::new(std::sync::Mutex::new(std::sync::mpsc::channel().1)),
            #[cfg(not(target_arch = "wasm32"))]
            cancel: Arc::new(AtomicBool::new(false)),
            drafts: true,
            done: 0,
            total: 0,
            finished: true,
        };
        assert!(job_drafts.is_drafts(), "job in drafts mode must return is_drafts = true");
    }

    #[test]
    fn file_en_same_as_file_treats_empty_or_repeated_name_as_absent() {
        assert!(file_en_same_as_file("rtf/R03.rtf", ""));
        assert!(file_en_same_as_file("rtf/R03.rtf", "rtf/R03.rtf"));
        assert!(file_en_same_as_file("rtf/R03.rtf", "rtf\\R03.rtf"));
        assert!(file_en_same_as_file("rtf/R03.rtf", "R03.rtf"), "a bare name matches the same file in a folder");
        assert!(file_en_same_as_file("R03.rtf", "r03.RTF"), "case-insensitive");
        assert!(!file_en_same_as_file("rtf/R03.rtf", "en/R03.rtf"), "same name in another folder is a real EN file");
        assert!(!file_en_same_as_file("rtf/R03.rtf", "rtf/R03_en.rtf"));
    }

    #[test]
    fn unit_segments_split_long_paragraphs_and_keep_short_cells_whole() {
        assert_eq!(unit_segments("Produksi Padi 2024"), vec!["Produksi Padi 2024"]);
        let long_text = "Kalimat uji nomor satu. ".repeat(40).trim().to_string();
        let segs = unit_segments(&long_text);
        assert!(segs.len() > 1, "a 160-word paragraph must split, got {}", segs.len());
        assert!(segs.iter().all(|s| s.split_whitespace().count() <= 150));
    }

    #[test]
    fn assembled_unit_rejects_only_an_empty_or_fragmentary_answer() {
        let src = "Terdapat 50 SD dan 14 SMA di wilayah ini.";
        let ok = assembled_unit(src, &[Some("There are 50 SD and 14 SMA in this area.".to_string())]);
        assert_eq!(ok.ok().as_deref(), Some("There are 50 SD and 14 SMA in this area."));
        let two = assembled_unit("Satu. Dua.", &[Some("One.".to_string()), Some("Two.".to_string())]);
        assert_eq!(two.ok().as_deref(), Some("One. Two."));
        assert_eq!(assembled_unit(src, &[None]), Err(DropReason::NoAnswer), "a missing segment rejects the unit");
        assert_eq!(assembled_unit(src, &[Some(String::new())]), Err(DropReason::NoAnswer), "an empty answer rejects the unit");
        // The number census used to reject this and every R03/R04 body paragraph with it. The
        // figures are restored from the mask tokens, so the paragraph itself must survive.
        let changed = "There are 60 SD and 14 SMA in this area.";
        assert_eq!(assembled_unit(src, &[Some(changed.to_string())]).ok().as_deref(), Some(changed));
        let long_src = "kalimat uji ".repeat(60);
        assert_eq!(assembled_unit(&long_src, &[Some("short reply".to_string())]), Err(DropReason::TooShort), "a fragment answer rejects");
        // A reordered sentence keeps every number, so it is accepted and the reorder is not a drop.
        let reordered = "There are 14 SMA and 50 SD in this area.";
        assert_eq!(assembled_unit(src, &[Some(reordered.to_string())]).ok().as_deref(), Some(reordered));
    }

    #[test]
    fn a_masked_answer_reaches_the_memory_and_its_figures_come_back_from_the_source() {
        // What the worker sees: `[[0]]`/`[[1]]` where the numbers were, and the answer still holds
        // those placeholders. This is the R03/R04 case: every numbered paragraph used to be
        // dropped because the real numbers were compared against placeholder indices.
        let masked = "Pada tahun [[0]], jumlah penduduk [[1]] jiwa.";
        let en = "In [[0]], the population was [[1]] people.";
        assert_eq!(assembled_unit(masked, &[Some(en.to_string())]).ok().as_deref(), Some(en));
        // Restoring that answer puts the original figures back, so the editor never has to fix a
        // translated statistic by hand.
        let masked_source = translate::mask::mask("Pada tahun 2020, jumlah penduduk 1.234 jiwa.", &[]);
        assert_eq!(translate::mask::unmask_tolerant(en, &masked_source), "In 2020, the population was 1.234 people.");
    }

    #[test]
    fn drop_note_names_every_reason_instead_of_swallowing_the_unit() {
        assert_eq!(drop_note(&[]), "", "a clean run says nothing");
        let dropped = vec![("a".to_string(), DropReason::NoAnswer), ("b".to_string(), DropReason::TooShort), ("c".to_string(), DropReason::TooShort)];
        let note = drop_note(&dropped);
        assert!(note.contains("3 text(s)"), "{note}");
        assert!(note.contains("1 empty"), "{note}");
        assert!(note.contains("2 too short"), "{note}");
    }

    #[test]
    fn collect_includes_rtf_paragraphs_when_file_en_names_the_same_file() {
        let dir = std::env::temp_dir();
        let id_name = format!("dc-pubgen-collect-{}.rtf", std::process::id());
        let id_path = dir.join(&id_name);
        write_plain_rtf("Ulasan\nParagraf uji untuk koleksi.", &id_path).expect("write rtf");
        let catalog = dir.join(format!("dc-pubgen-collect-{}.csv", std::process::id()));
        std::fs::write(&catalog, "type,number,title,file\n").expect("write csv");
        let st = PubgenState {
            card1_path: catalog.to_string_lossy().to_string(),
            card1_records: vec![vec![
                "Ulasan".into(),
                "03".into(),
                "Profil Wilayah".into(),
                id_name.clone(),
                String::new(),
                String::new(),
                id_name.clone(),
            ]],
            card1_headers: vec![
                "type".into(),
                "number".into(),
                "title".into(),
                "file".into(),
                "template".into(),
                "title_en".into(),
                "file_en".into(),
            ],
            card1_range_all: true,
            ..Default::default()
        };
        let units = collect_translation_units(&st);
        let texts: Vec<&str> = units.iter().map(|(k, _)| k.as_str()).collect();
        assert!(texts.contains(&"Paragraf uji untuk koleksi."), "paragraphs collected despite file_en naming the same file: {texts:?}");
        let _ = std::fs::remove_file(&id_path);
        let _ = std::fs::remove_file(&catalog);
    }

    #[test]
    fn quota_popup_always_reports_something_after_a_groq_operation() {
        let mut st = PubgenState::default();
        push_groq_quota_popup(&mut st, "groq");
        let lines = st.ai_quota_popup.expect("popup queued");
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].starts_with("Groq AI: "), "{lines:?}");
    }

    #[test]
    fn the_backend_debug_never_prints_the_key() {
        let cfg = BackendConfig {
            provider: "groq".into(),
            key: "gsk_secret_value".into(),
            model: "llama-3.3-70b-versatile".into(),
            base_url: "https://api.groq.com/openai/v1".into(),
        };
        let shown = format!("{cfg:?}");
        assert!(!shown.contains("gsk_secret_value"), "a Debug line must never carry the key: {shown}");
        assert!(shown.contains("<redacted>"), "{shown}");
        assert!(shown.contains("groq") && shown.contains("llama-3.3-70b-versatile"), "the rest stays readable: {shown}");

        let unkeyed = BackendConfig { key: String::new(), ..cfg };
        let shown = format!("{unkeyed:?}");
        assert!(!shown.contains("<redacted>"), "an absent key prints as empty, not redacted: {shown}");
    }

    #[cfg(feature = "ai-translate-online")]
    #[test]
    fn backend_config_resolves_each_provider() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.session.prefs.translation_provider = "custom".into();
        app.session.prefs.translation_custom_base_url = "https://api.example.com/v1/".into();
        app.session.prefs.translation_custom_api_key = "k".into();
        app.session.prefs.translation_custom_model = "gpt-4o-mini".into();
        let cfg = backend_config_from_prefs(&app).expect("custom configured");
        assert_eq!(cfg.provider, "custom");
        assert_eq!(cfg.base_url, "https://api.example.com/v1", "trailing slash trimmed");
        assert_eq!(cfg.model, "gpt-4o-mini");

        app.session.prefs.translation_provider = "local".into();
        app.session.prefs.translation_local_model = "qwen2.5:7b".into();
        let cfg = backend_config_from_prefs(&app).expect("local configured");
        assert_eq!(cfg.provider, "local");
        assert_eq!(cfg.base_url, "http://localhost:11434/v1");
        assert!(cfg.key.is_empty(), "a local server needs no key");
    }

    #[test]
    fn an_unconfigured_provider_yields_none() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.session.prefs.translation_provider = "groq".into();
        app.session.prefs.translation_groq_api_key = "  ".into();
        assert!(backend_config_from_prefs(&app).is_none());
        app.session.prefs.translation_provider = "custom".into();
        assert!(backend_config_from_prefs(&app).is_none(), "no base URL");
    }

    #[test]
    fn a_custom_endpoint_requires_a_scheme() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.session.prefs.translation_provider = "custom".into();
        app.session.prefs.translation_custom_base_url = "api.example.com/v1".into();
        app.session.prefs.translation_custom_model = "m".into();
        assert!(backend_config_from_prefs(&app).is_none(), "must not guess a scheme");
    }

    #[test]
    fn the_legacy_offline_provider_is_not_silently_groq() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.session.prefs.translation_provider = "offline".into();
        // NLLB is a stub; it must not resolve to a working backend.
        assert!(backend_config_from_prefs(&app).is_none());
    }

    #[test]
    fn numeric_and_short_cells_are_never_sent_to_the_model() {
        let g = glossary();
        assert!(!translatable_cell("", &g));
        assert!(!translatable_cell("  ", &g));
        assert!(!translatable_cell("50000", &g));
        assert!(!translatable_cell("3.14", &g));
        assert!(!translatable_cell("1,234.56", &g));
        assert!(!translatable_cell("-12", &g));
        assert!(!translatable_cell("45%", &g));
        assert!(!translatable_cell("Rp1.234", &g));
        assert!(!translatable_cell("2024", &g));
        assert!(!translatable_cell("No", &g));
        assert!(!translatable_cell("AB", &g));
        assert!(translatable_cell("Kecamatan Karawang Timur", &g));
        assert!(translatable_cell("Luas Sawah Irigasi", &g));
        assert!(!translatable_cell("Luas Wilayah", &g), "a whole-cell glossary term is aliased, not machine-translated");
    }

    #[test]
    fn summary_aliases_map_to_english_deterministically() {
        let g = glossary();
        assert_eq!(alias_en("Jumlah", &g), Some("Total"));
        assert_eq!(alias_en("tahun", &g), Some("Year"));
        assert_eq!(alias_en("Kecamatan", &g), Some("Subdistrict"));
        assert_eq!(alias_en("Kabupaten Karawang", &g), None);
    }

    #[test]
    fn bundled_glossary_covers_every_roadmap_term() {
        let g = glossary();
        let expected = [
            ("Kecamatan", "Subdistrict"),
            ("Kabupaten", "Regency"),
            ("Desa", "Village"),
            ("Kelurahan", "Urban Village"),
            ("Luas Wilayah", "Total Area"),
            ("Kepadatan Penduduk", "Population Density"),
            ("Jenis Kelamin", "Sex"),
            ("Laki-laki", "Male"),
            ("Perempuan", "Female"),
            ("PDRB", "GRDP"),
            ("Laju Pertumbuhan", "Growth Rate"),
            ("Tahun", "Year"),
            ("Sumber", "Source"),
            ("Catatan", "Note"),
            ("Keterangan", "Note"),
        ];
        for (id, en) in expected {
            assert_eq!(alias_en(id, &g), Some(en), "{id}");
        }
    }

    #[test]
    fn bundled_glossary_keeps_the_legacy_spellings_with_their_english() {
        // The parity gate: every spelling the pre-glossary hardcoded map resolved must still
        // resolve, to the same English it did then — not merely to something.
        let g = glossary();
        for (id, en) in [
            ("jumlah", "Total"),
            ("total", "Total"),
            ("tahun", "Year"),
            ("kabupaten", "Regency"),
            ("kecamatan", "Subdistrict"),
            ("kec", "Subdistrict"),
            ("provinsi", "Province"),
            ("propinsi", "Province"),
            ("keterangan", "Note"),
            ("ket.", "Note"),
            ("ket", "Note"),
            ("catatan", "Note"),
            ("sumber", "Source"),
            ("no", "No"),
        ] {
            assert_eq!(alias_en(id, &g), Some(en), "legacy spelling {id}");
        }
    }

    #[test]
    fn saving_is_refused_for_a_termless_row_or_an_empty_list() {
        let empty = Some("The glossary is empty — add at least one term before saving.".to_string());
        let term = |id: &str, ai: &str, official: &str| GlossaryTerm {
            id: id.into(),
            ai: ai.into(),
            official: official.into(),
            count: 0,
            ..Default::default()
        };
        assert_eq!(glossary_save_error(&[term("Kecamatan", "", "Subdistrict")]), None);
        assert_eq!(glossary_save_error(&[]), empty);
        assert_eq!(glossary_save_error(&[term("", "", "")]), empty);
        assert_eq!(glossary_save_error(&[term("", "", "Subdistrict")]), Some("Row 1: add the Indonesian term, or remove the row.".to_string()));
        // A collected term with no English yet is a valid row: it awaits translation.
        assert_eq!(glossary_save_error(&[term("Desa", "", "")]), None);
        // A spare blank row among good ones is not an error.
        let terms = vec![term("Desa", "", "Village"), term("", "", "")];
        assert_eq!(glossary_save_error(&terms), None);
    }

    #[test]
    fn lookup_is_case_insensitive_on_the_whole_cell() {
        let g = glossary();
        assert_eq!(alias_en("KECAMATAN", &g), Some("Subdistrict"));
        assert_eq!(alias_en("  Jumlah \t", &g), Some("Total"));
        assert_eq!(alias_en("kEcAmAtAn", &g), Some("Subdistrict"));
        assert_eq!(alias_en("Kecamatan Karawang", &g), None);
        assert_eq!(alias_en("Jumlah Penduduk", &g), None);
        assert_eq!(alias_en("Total Luas", &g), None);
        assert_eq!(alias_en("Luas Wilayah", &g), Some("Total Area"));
        assert_eq!(alias_en("Luas Wilayah (km²)", &g), None, "multi-word entries match the whole cell only");
    }

    #[test]
    fn user_glossary_overrides_the_bundled_terms() {
        let path = std::env::temp_dir().join(format!("dc-glossary-{}.json", std::process::id()));
        std::fs::write(&path, r#"{"exact_mappings":{"Wilayah":"Territory","Jumlah":"Sum"}}"#).expect("write");
        let g = BpsGlossary::load(&path.to_string_lossy());
        let _ = std::fs::remove_file(&path);
        assert_eq!(alias_en("Wilayah", &g), Some("Territory"));
        assert_eq!(alias_en("Jumlah", &g), Some("Sum"), "user override wins");
        assert_eq!(alias_en("Sumber", &g), None, "bundled terms are replaced, not merged");
    }

    #[test]
    fn glossary_corrections_fix_whole_cells_and_flag_wrong_prose() {
        let g = BpsGlossary::from_pairs(&[("kecamatan".to_string(), "Subdistrict".to_string()), ("jumlah".to_string(), "Total".to_string())]);
        let mut t = HashMap::new();
        // A whole-cell source is corrected outright: the AI or an older glossary wrote this.
        t.insert("Kecamatan".to_string(), "District".to_string());
        // Prose whose translation lost the official term is marked for re-translation.
        t.insert("Jumlah penduduk menurut kecamatan".to_string(), "Total population by district".to_string());
        // A kept Indonesian proper noun is left alone.
        t.insert("Kecamatan Karawang Timur".to_string(), "Kecamatan Karawang Timur".to_string());
        // Already-official text is untouched.
        t.insert("Jumlah penduduk".to_string(), "Total population".to_string());
        let (corrected, recheck) = apply_glossary_corrections(&g, &mut t);
        assert_eq!((corrected, recheck.len()), (1, 1));
        assert_eq!(t.get("Kecamatan").map(String::as_str), Some("Subdistrict"));
        assert!(t.contains_key("Kecamatan Karawang Timur"), "a kept proper noun stays");
        assert!(t.contains_key("Jumlah penduduk"), "already-official text stays");
        assert!(!t.contains_key("Jumlah penduduk menurut kecamatan"), "wrong prose is dropped for a glossary-aware re-run");
    }

    #[test]
    fn glossary_corrections_handle_multi_word_terms_and_agreeing_translations() {
        let g = BpsGlossary::from_pairs(&[("luas wilayah".to_string(), "Total Area".to_string())]);
        // The term fires as a whole phrase, the official English is missing: re-check.
        let mut t = HashMap::new();
        t.insert("Luas Wilayah (km\u{b2})".to_string(), "Region Size (km\u{b2})".to_string());
        let (corrected, recheck) = apply_glossary_corrections(&g, &mut t);
        assert_eq!((corrected, recheck.len()), (0, 1));
        assert_eq!(recheck, vec!["Luas Wilayah (km\u{b2})".to_string()]);
        assert!(!t.contains_key("Luas Wilayah (km\u{b2})"));
        // Term present (case-insensitively) and the official English already there: no-op.
        let mut t = HashMap::new();
        t.insert("luas wilayah".to_string(), "Total Area".to_string());
        let (corrected, recheck) = apply_glossary_corrections(&g, &mut t);
        assert_eq!((corrected, recheck.len()), (0, 0));
        assert_eq!(t.get("luas wilayah").map(String::as_str), Some("Total Area"));
    }

    #[test]
    fn malformed_or_missing_user_glossary_falls_back_to_the_bundled_terms() {
        let path = std::env::temp_dir().join(format!("dc-glossary-bad-{}.json", std::process::id()));
        std::fs::write(&path, "{ not json").expect("write");
        let g = BpsGlossary::load(&path.to_string_lossy());
        let _ = std::fs::remove_file(&path);
        assert_eq!(alias_en("Jumlah", &g), Some("Total"), "malformed user file falls back to the bundled asset");

        let missing = std::env::temp_dir().join(format!("dc-glossary-missing-{}.json", std::process::id()));
        let g = BpsGlossary::load(&missing.to_string_lossy());
        assert_eq!(alias_en("Jumlah", &g), Some("Total"), "missing user file falls back to the bundled asset");
    }

    #[test]
    fn saved_glossary_round_trips_through_the_loader() {
        let path = std::env::temp_dir().join(format!("dc-glossary-saved-{}.json", std::process::id()));
        let mut glossary = BpsGlossary::from_pairs(&[("Kustom".to_string(), "Custom".to_string())]);
        glossary.collect("Warungbambu");
        glossary.set_ai("Warungbambu", "Warungbambu (AI draft)");
        glossary.save(&path).expect("save");
        let loaded = BpsGlossary::load(&path.to_string_lossy());
        let _ = std::fs::remove_file(&path);
        assert_eq!(alias_en("KUSTOM", &loaded), Some("Custom"));
        assert_eq!(loaded.terms.len(), 2);
        let collected = loaded.terms.iter().find(|t| t.matches("Warungbambu")).expect("collected term kept");
        assert_eq!(collected.ai, "Warungbambu (AI draft)", "the AI draft survives the round trip");
        assert_eq!(collected.official, "", "an unofficial term is never applied");
        assert_eq!(alias_en("Warungbambu", &loaded), None);
    }

    #[test]
    fn prompt_pairs_are_sorted_for_a_stable_system_prompt() {
        let g = BpsGlossary::load("");
        let pairs = g.prompt_pairs();
        assert!(!pairs.is_empty());
        let mut sorted = pairs.clone();
        sorted.sort();
        assert_eq!(pairs, sorted);
    }

    #[test]
    fn pair_cells_keeps_the_shape_and_pairs_translatable_cells() {
        let g = glossary();
        let translations = HashMap::from([("Luas Sawah Irigasi".to_string(), "Irrigated Rice Field Area".to_string())]);
        let matrix = vec![vec!["No".into(), "Luas Sawah Irigasi".into(), "50000".into()], vec!["Jumlah".into(), "".into(), "2024".into()]];
        let paired = pair_cells(&matrix, &translations, &g);
        assert_eq!(paired.len(), matrix.len());
        assert_eq!(paired[0].len(), matrix[0].len());
        assert_eq!(paired[0][0], "No");
        assert_eq!(paired[0][2], "50000");
        assert_eq!(paired[1][0], "Jumlah\u{2028}Total");
        assert_eq!(paired[1][1], "");
        assert_eq!(paired[1][2], "2024");
        let cell = &paired[0][1];
        assert_eq!(cell.matches('\u{2028}').count(), 1, "{cell}");
        assert_eq!(cell.replace('\u{2028}', " "), "Luas Sawah Irigasi Irrigated Rice Field Area");
    }

    #[test]
    fn a_cell_whose_english_is_the_same_words_stays_one_line() {
        let g = glossary();
        let translations = HashMap::from([
            ("Total".to_string(), "total".to_string()),
            ("Kecamatan Citeureup".to_string(), "Kecamatan Citeureup .".to_string()),
            ("Jumlah Penduduk".to_string(), "Population".to_string()),
        ]);
        let matrix = vec![
            vec!["Total".into(), "Kecamatan Citeureup".into(), "Jumlah Penduduk".into()],
            vec!["Posyandu".into(), "Dokter".into(), "Bidan".into()],
        ];
        let paired = pair_cells(&matrix, &translations, &g);
        assert_eq!(paired[0][0], "Total", "same word in both languages is not a pair");
        assert_eq!(paired[0][1], "Kecamatan Citeureup", "only the punctuation differed");
        assert_eq!(paired[0][2], "Jumlah Penduduk\u{2028}Population");
        assert_eq!(paired[1][0], "Posyandu", "no translation means the cell is untouched");

        assert!(same_words("Total", "total"));
        assert!(same_words("Luas / Total Area", "Luas / Total Area."));
        assert!(!same_words("Jumlah", "Total"));
    }

    #[test]
    fn test_is_pure_kicker_or_num() {
        assert!(is_pure_kicker_or_num("Tabel"));
        assert!(is_pure_kicker_or_num("Tabel\nTable"));
        assert!(is_pure_kicker_or_num("02.01"));
        assert!(is_pure_kicker_or_num("Table 02.01"));
        assert!(!is_pure_kicker_or_num("Jumlah Penduduk Menurut Desa/Kelurahan"));
        assert!(!is_pure_kicker_or_num("Tabel 02.01 Jumlah Penduduk"));
    }

    #[test]
    fn test_extract_table_title_parts() {
        let (title, prefix) = extract_table_title_parts("Tabel 01.01 Luas Daerah Menurut Desa/Kelurahan di Kecamatan  Karawang Timur, 2025");
        assert_eq!(prefix, Some("Tabel 01.01".to_string()));
        assert_eq!(title, "Luas Daerah Menurut Desa/Kelurahan di Kecamatan  Karawang Timur, 2025");

        let (title2, prefix2) = extract_table_title_parts("Banyaknya Penduduk");
        assert_eq!(prefix2, None);
        assert_eq!(title2, "Banyaknya Penduduk");
    }

    #[test]
    fn test_parse_and_translate_note_items() {
        let (l1, c1, cnt1) = parse_note_line("Keterangan\t:\t-");
        assert_eq!(l1, "Keterangan");
        assert_eq!(c1, ":");
        assert_eq!(cnt1, "-");

        let (l2, c2, cnt2) = parse_note_line("Sumber : BPS Kabupaten Karawang/Dinas terkait");
        assert_eq!(l2, "Sumber");
        assert_eq!(c2, ":");
        assert_eq!(cnt2, "BPS Kabupaten Karawang/Dinas terkait");

        let mut map = HashMap::new();
        map.insert("BPS Kabupaten Karawang/Dinas terkait".into(), "Statistics of Karawang Regency Office/Relevant Agency".into());

        let g = glossary();
        let (en_l1, en_c1, en_cnt1) = translate_note_item(&l1, &c1, &cnt1, &map, &g);
        assert_eq!(en_l1, "Note");
        assert_eq!(en_c1, ":");
        assert_eq!(en_cnt1, "-");

        let (en_l2, en_c2, en_cnt2) = translate_note_item(&l2, &c2, &cnt2, &map, &g);
        assert_eq!(en_l2, "Source");
        assert_eq!(en_c2, ":");
        assert_eq!(en_cnt2, "Statistics of Karawang Regency Office/Relevant Agency");

        // Verify that glossary lookup overrides fallback map translation for note content
        let mut custom_g = glossary();
        custom_g.terms.push(GlossaryTerm {
            id: "BPS Kabupaten Karawang".into(),
            ai: String::new(),
            official: "Central Statistics Agency Of Karawang Regency".into(),
            count: 1,
            ..Default::default()
        });
        let mut ai_map = HashMap::new();
        ai_map.insert("BPS Kabupaten Karawang".into(), "BPS Karawang Regency".into());
        let (en_l3, en_c3, en_cnt3) = translate_note_item("Sumber", ":", "BPS Kabupaten Karawang", &ai_map, &custom_g);
        assert_eq!(en_l3, "Source");
        assert_eq!(en_c3, ":");
        assert_eq!(en_cnt3, "Central Statistics Agency Of Karawang Regency");
    }

    #[test]
    fn pair_cells_leaves_untranslated_cells_untouched() {
        let matrix = vec![vec!["Kecamatan Karawang Timur".into()]];
        let paired = pair_cells(&matrix, &HashMap::new(), &glossary());
        assert_eq!(paired[0][0], "Kecamatan Karawang Timur");
    }

    #[test]
    fn write_plain_rtf_escapes_braces_and_newlines() {
        let path = std::env::temp_dir().join(format!("dc-ai-test-{}.rtf", std::process::id()));
        write_plain_rtf("a{b}c\\d\ne", &path).expect("write");
        let content = std::fs::read_to_string(&path).expect("read");
        assert!(content.starts_with("{\\rtf1"), "{content}");
        assert!(content.contains("a\\{b\\}c\\\\d"), "{content}");
        assert!(content.contains("\\par"), "{content}");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn collect_translation_units_dedupes_and_skips_numbers() {
        let st = PubgenState {
            card1_records: vec![
                vec!["Tabel".into(), "01.01".into(), "Produksi Padi".into(), "".into()],
                vec!["Tabel".into(), "01.02".into(), "Produksi Padi".into(), "".into()],
            ],
            card1_headers: vec!["type".into(), "number".into(), "title".into(), "file".into()],
            card1_range_all: true,
            cover_title: "KECAMATAN KARAWANG TIMUR".into(),
            cover_title2: "DALAM ANGKA".into(),
            ..Default::default()
        };
        let units = collect_translation_units(&st);
        let texts: Vec<&str> = units.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(texts.len(), texts.iter().collect::<std::collections::HashSet<_>>().len(), "deduped: {texts:?}");
        assert!(texts.contains(&"Produksi Padi"), "{texts:?}");
        assert!(texts.contains(&"KECAMATAN KARAWANG TIMUR"), "{texts:?}");
        assert!(!texts.iter().any(|t| t.chars().next().is_some_and(|c| c.is_ascii_digit())), "{texts:?}");
    }

    #[test]
    fn glossary_sheet_rows_skip_the_header_and_incomplete_rows() {
        let csv = "Indonesian,English\nKecamatan,Subdistrict\n\nDesa,\nJumlah,Total\n";
        let terms = terms_from_csv(csv);
        assert_eq!(terms, vec![("Kecamatan".to_string(), "Subdistrict".to_string()), ("Jumlah".to_string(), "Total".to_string())]);
    }

    #[test]
    fn glossary_sheet_accepts_tabs_and_only_drops_a_real_header() {
        let tsv = "Istilah\tTerjemahan\nKecamatan\tSubdistrict\nEnglish, Notes\tKeterangan\n";
        let terms = terms_from_csv(tsv);
        assert_eq!(terms, vec![("Kecamatan".to_string(), "Subdistrict".to_string()), ("English, Notes".to_string(), "Keterangan".to_string())]);
        let no_header = terms_from_csv("Kabupaten,Regency\nDesa,Village\n");
        assert_eq!(no_header.len(), 2);
    }

    #[test]
    fn merge_terms_overrides_by_case_insensitive_key_and_appends_the_rest() {
        let mut target = vec![GlossaryTerm::new("Jumlah"), GlossaryTerm::new("Desa")];
        target[0].official = "Total".to_string();
        target[1].official = "Village".to_string();
        let imported = vec![
            ("jumlah".to_string(), "Sum".to_string()),
            ("desa".to_string(), "Village".to_string()),
            ("Wilayah".to_string(), "Territory".to_string()),
        ];
        let (added, updated) = merge_terms(&mut target, imported);
        assert_eq!((added, updated), (1, 1));
        assert_eq!(target.len(), 3);
        assert_eq!(target[0].official, "Sum", "the imported English wins on the existing term");
        assert_eq!(target[2].id, "Wilayah");
        assert_eq!(target[2].official, "Territory");
    }

    #[test]
    fn merge_terms_counts_nothing_when_the_sheet_matches() {
        let mut target = vec![GlossaryTerm::new("Kecamatan")];
        target[0].official = "Subdistrict".to_string();
        let (added, updated) = merge_terms(&mut target, vec![("Kecamatan".to_string(), "Subdistrict".to_string())]);
        assert_eq!((added, updated), (0, 0));
        assert_eq!(target.len(), 1);
    }

    #[test]
    fn example_glossary_sheet_imports_into_the_editor() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/pubgen-glossary.example.csv");
        let content = std::fs::read_to_string(path).expect("the example sheet ships with the docs");
        let imported = terms_from_csv(&content);
        assert_eq!(imported.len(), 23, "{imported:?}");
        let mut target = vec![];
        let (added, updated) = merge_terms(&mut target, imported);
        assert_eq!((added, updated), (23, 0));
        let glossary = BpsGlossary { terms: target };
        let path = std::env::temp_dir().join(format!("dc-glossary-example-{}.json", std::process::id()));
        glossary.save(&path).expect("save");
        let g = BpsGlossary::load(&path.to_string_lossy());
        let _ = std::fs::remove_file(&path);
        assert_eq!(alias_en("Keterangan", &g), Some("Note"));
        assert_eq!(alias_en("kec", &g), Some("Subdistrict"));
    }
}

#[cfg(test)]
pub(crate) mod flow_tests {
    use super::super as ai;
    #[allow(clippy::wildcard_imports)]
    use super::*;

    #[test]
    fn test_table_page_ai_translation_end_to_end() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();

        // 1. Create Title frame on page 0
        let res_title = app
            .run(
                "frame.create",
                json!({
                    "spread": 0,
                    "rect": [36.0, 36.0, 400.0, 60.0],
                    "content": "text",
                    "text": "Tabel 01.01 Luas Daerah Menurut Desa/Kelurahan di Kecamatan  Karawang Timur, 2025",
                    "caret": false
                }),
            )
            .unwrap();
        let _title_fid = res_title["id"].as_u64().unwrap();

        // 2. Insert table with note rows on page 0
        let matrix = vec![
            vec!["Desa/Kelurahan".into(), "Luas (km2)".into(), "Persentase".into()],
            vec!["Warungbambu".into(), "1.65".into(), "21.32".into()],
            vec!["Jumlah".into(), "1.65".into(), "21.32".into()],
            vec!["Keterangan".into(), ":".into(), "-".into()],
            vec!["Sumber".into(), ":".into(), "BPS Kabupaten Karawang/Dinas terkait".into()],
        ];
        let st = PubgenState { card2_placement: 1, card2_first_row_header: true, card2_table_footer: true, ..Default::default() };
        let ins_res = execute_insert_table_matrix(&mut app, &st, Some(&matrix), Some(0));
        assert!(ins_res.is_ok(), "Table insert should succeed: {ins_res:?}");

        // 3. Detect table page target
        let target_opt = ai::detect_table_page_target(&app, 0);
        assert!(target_opt.is_some(), "Should detect TablePageTarget on page 0");
        let target = target_opt.unwrap();
        assert!(target.title_fid.is_some(), "Must detect title frame");
        assert!(target.notes_fid.is_some(), "Must detect notes frame");

        // 4. Collect units
        let units = ai::collect_table_page_units(&app, &target, &st.glossary);
        let texts: Vec<&str> = units.iter().map(|(k, _)| k.as_str()).collect();
        assert!(
            texts.contains(&"Luas Daerah Menurut Desa/Kelurahan di Kecamatan  Karawang Timur, 2025"),
            "Units must contain clean title: {texts:?}"
        );
        assert!(texts.contains(&"Desa/Kelurahan"), "Units must contain header cell: {texts:?}");
        assert!(texts.contains(&"Luas (km2)"), "Units must contain header cell: {texts:?}");
        assert!(texts.contains(&"Warungbambu"), "Units must contain data label: {texts:?}");
        assert!(texts.contains(&"BPS Kabupaten Karawang/Dinas terkait"), "Units must contain source text: {texts:?}");
        // Numbers and '-' must NEVER be collected
        assert!(!texts.contains(&"1.65"), "Must not contain numbers");
        assert!(!texts.contains(&"21.32"), "Must not contain numbers");
        assert!(!texts.contains(&"-"), "Must not contain dash");

        // 5. Populate translations map
        let mut translate_st = PubgenState::default();
        translate_st.translations.insert(
            "Luas Daerah Menurut Desa/Kelurahan di Kecamatan  Karawang Timur, 2025".into(),
            "Area by Village/Urban Village in Karawang Timur Subdistrict, 2025".into(),
        );
        translate_st.translations.insert("Desa/Kelurahan".into(), "Village/Urban Village".into());
        translate_st.translations.insert("Luas (km2)".into(), "Area (sq km)".into());
        translate_st.translations.insert("Persentase".into(), "Percentage".into());
        translate_st.translations.insert("Warungbambu".into(), "Warungbambu".into());
        translate_st
            .translations
            .insert("BPS Kabupaten Karawang/Dinas terkait".into(), "Statistics of Karawang Regency Office/Relevant Agency".into());

        // 6. Apply table page result
        let replaced = ai::apply_table_page_result(&mut app, &translate_st, &target);
        assert!(replaced > 0, "Must replace items: {replaced}");

        // 7. Verify Title: Line 1 Regular, Line 2 Italic
        let doc = &app.session.active().unwrap().doc;
        let title_it = doc.item(designcraft_doc::ItemId(target.title_fid.unwrap())).unwrap();
        let title_story = doc.story(title_it.text_frame().unwrap().story).unwrap();
        assert!(title_story.text.contains("Tabel 01.01 Luas Daerah"));
        assert!(title_story.text.contains("Table 01.01 Area by Village/Urban Village"));
        let title_lines: Vec<&str> = title_story.text.lines().collect();
        assert_eq!(title_lines.len(), 2, "Title must have 2 lines");
        let line2_pos = title_lines[0].len() + 1;
        assert_eq!(title_story.format_after(line2_pos).over.font_style.as_deref(), Some("Italic"));

        // 8. Verify Table cells: in same cell new line [italic]
        let table_story = doc.story(target.table_sid).unwrap();
        let table = table_story.tables.get(&target.table_id).unwrap();
        let header_cell = table.cell(0, 0).unwrap();
        assert!(header_cell.text.text.contains("Desa/Kelurahan\nVillage/Urban Village"));
        let en_pos = "Desa/Kelurahan\n".len();
        assert_eq!(header_cell.text.format_after(en_pos).over.font_style.as_deref(), Some("Italic"));

        let col_num_cell = table.cell(1, 0).unwrap();
        assert_eq!(col_num_cell.text.text.trim(), "(1)", "Column numbers row must be untouched");

        let jumlah_cell = table.cell(3, 0).unwrap();
        assert!(jumlah_cell.text.text.contains("Jumlah\nTotal"));
        let total_pos = "Jumlah\n".len();
        assert_eq!(jumlah_cell.text.format_after(total_pos).over.font_style.as_deref(), Some("Italic"));

        let num_cell = table.cell(2, 1).unwrap();
        assert_eq!(num_cell.text.text.trim(), "1.65", "Numeric cell must remain untouched");

        // 9. Verify Notes:
        // Keterangan : -
        // [italic]Note: -
        // Sumber: BPS Kabupaten Karawang/Dinas terkait
        // [italic]Source : Statistics of Karawang Regency Office/Relevant Agency
        let note_it = doc.item(designcraft_doc::ItemId(target.notes_fid.unwrap())).unwrap();
        let note_story = doc.story(note_it.text_frame().unwrap().story).unwrap();
        let note_lines: Vec<&str> = note_story.text.lines().collect();
        assert_eq!(note_lines.len(), 4, "Must have 4 note lines: {note_lines:?}");
        assert!(note_lines[0].starts_with("Keterangan"));
        assert!(note_lines[1].starts_with("Note"));
        assert!(note_lines[2].starts_with("Sumber"));
        assert!(note_lines[3].starts_with("Source"));

        let note_ranges = note_story.para_ranges();
        assert_ne!(note_story.format_after(note_ranges[0].start).over.font_style.as_deref(), Some("Italic"));
        assert_eq!(note_story.format_after(note_ranges[1].start).over.font_style.as_deref(), Some("Italic"));
        assert_ne!(note_story.format_after(note_ranges[2].start).over.font_style.as_deref(), Some("Italic"));
        assert_eq!(note_story.format_after(note_ranges[3].start).over.font_style.as_deref(), Some("Italic"));
    }
}
