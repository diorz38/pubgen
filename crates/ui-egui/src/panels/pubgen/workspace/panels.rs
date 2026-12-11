#[allow(clippy::wildcard_imports)]
use super::*;

// ============================================================================
// PANEL KIRI: "Sumber & Konten"
// ============================================================================

pub(super) fn render_left_panel(app: &mut DesignApp, ui: &mut Ui, state: &mut OrchestratorWorkspaceState, t: &Tokens, lang: &str) {
    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);

    if !state.content_files.is_empty() {
        let source_label = state.recent_documents.first().map(String::as_str).unwrap_or("Workspace source");
        ui.label(RichText::new(format!("Source: {source_label}")).font(FontId::proportional(11.0)).color(t.text_dim));
        ui.label(RichText::new(format!("{} embedded content file(s)", state.content_files.len())).font(FontId::proportional(11.0)).color(t.text_dim));
    }

    // Header row
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::i18n::tr(lang, "Sources & Content")).font(semibold(12.0)).color(t.text_strong));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // Home button
            let home_btn = crate::icons::button(ui, "home", 22.0, false, crate::i18n::tr(lang, "Home"));
            if home_btn.clicked() {
                state.view = OrchestratorView::Home;
            }

            // Save button
            let save_btn = crate::icons::button(ui, "preset-save", 22.0, false, crate::i18n::tr(lang, "Save"));
            if save_btn.clicked() {
                let now = format_now();
                let recent = state.recent_documents.first().cloned().unwrap_or_default();
                let remembered = app.session.prefs.pubgen_project_path.trim().to_string();
                let target = if recent.ends_with(".pubgen") && std::path::Path::new(&recent).exists() {
                    recent
                } else if remembered.ends_with(".pubgen") && std::path::Path::new(&remembered).exists() {
                    remembered
                } else {
                    String::new()
                };

                if !target.is_empty() {
                    match crate::dock::pubgen::compile::save_pubgen_package_to(app, std::path::Path::new(&target)) {
                        Ok(_) => {
                            state.is_dirty = false;
                            state.execution_log.push(format!("[{now}] {}", crate::i18n::tr(lang, "Paket publikasi (.pubgen) berhasil disimpan.")));
                            state.status_message = Some((format!("Disimpan ke {target}"), true));
                        }
                        Err(e) => {
                            state.status_message = Some((format!("Gagal menyimpan: {e}"), false));
                        }
                    }
                } else {
                    let _ = app.run("pubgen.savePackageAs", serde_json::json!({}));
                }
            }
        });
    });

    // Baris Tombol Impor
    ui.horizontal(|ui| {
        let btn_w = ((ui.available_width() - 8.0) / 3.0).max(70.0);

        if ui
            .add_sized(
                [btn_w, 22.0],
                egui::Button::new(
                    RichText::new(format!("+ {}", crate::i18n::tr(lang, "Import Source"))).font(FontId::proportional(11.0)).color(t.text),
                )
                .corner_radius(CornerRadius::same(t.radius)),
            )
            .on_hover_text(crate::i18n::tr(lang, "Import Source"))
            .clicked()
        {
            let lang = lang.to_string();
            let ctx = ui.ctx().clone();
            let _ = app.ask_open("dataMerge", crate::app::file_dialogs::Bound::App, move |app, path| {
                let p = std::path::Path::new(&path);
                let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                if ext == "xlsx" || ext == "xlsm" {
                    if let Ok(report) = pubgen_core::excel::ingest_workbook(p) {
                        let mut st = get_state(&ctx);
                        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or(&path);
                        let pairs = crate::dock::pubgen::ai::BpsGlossary::load(&app.session.prefs.pubgen_glossary_path).prompt_pairs();
                        apply_ingest_report_to_state(&mut st, name, &report, &pairs);
                        crate::dock::pubgen::with_state(&ctx, |pubgen_st| {
                            if let Some(cov_card) = st.cards.iter().find(|c| c.kind == CardKind::Cover) {
                                sync_card_to_pubgen_state(cov_card, &st, pubgen_st);
                            }
                        });
                        set_state(&ctx, st);
                        ctx.request_repaint();
                    }
                } else if ext == "md" || ext == "csv" || ext == "rtf" {
                    let mut st = get_state(&ctx);
                    if let Ok(bytes) = std::fs::read(p) {
                        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                        let target_path = if ext == "csv" {
                            format!("csv/{name}")
                        } else if ext == "md" {
                            // A Markdown narrative from a package that predates the RTF format.
                            format!("md/{name}")
                        } else {
                            format!("rtf/{name}")
                        };
                        st.content_files.retain(|f| f.path != target_path);
                        st.content_files.push(ContentItem { path: target_path.clone(), size_bytes: bytes.len() });
                        std::sync::Arc::make_mut(&mut st.cached_content).insert(target_path.clone(), bytes.clone());
                        let now = format_now();
                        st.execution_log.push(format!(
                            "[{now}] {}",
                            crate::i18n::tr(&lang, "Source file added: {path} ({n} bytes)")
                                .replace("{path}", &target_path)
                                .replace("{n}", &bytes.len().to_string())
                        ));
                        set_state(&ctx, st);
                        ctx.request_repaint();
                    }
                }
                Ok(serde_json::Value::Null)
            });
        }

        if ui
            .add_sized(
                [btn_w, 22.0],
                egui::Button::new(RichText::new(crate::i18n::tr(lang, "Import Excel")).font(FontId::proportional(11.0)).color(t.text))
                    .corner_radius(CornerRadius::same(t.radius)),
            )
            .on_hover_text(crate::i18n::tr(lang, "Import Excel"))
            .clicked()
        {
            let ctx = ui.ctx().clone();
            let _ = app.ask_open("dataMerge", crate::app::file_dialogs::Bound::App, move |app, path| {
                let p = std::path::Path::new(&path);
                if let Ok(report) = pubgen_core::excel::ingest_workbook(p) {
                    let mut st = get_state(&ctx);
                    let name = p.file_name().and_then(|s| s.to_str()).unwrap_or(&path);
                    let pairs = crate::dock::pubgen::ai::BpsGlossary::load(&app.session.prefs.pubgen_glossary_path).prompt_pairs();
                    apply_ingest_report_to_state(&mut st, name, &report, &pairs);
                    crate::dock::pubgen::with_state(&ctx, |pubgen_st| {
                        if let Some(cov_card) = st.cards.iter().find(|c| c.kind == CardKind::Cover) {
                            sync_card_to_pubgen_state(cov_card, &st, pubgen_st);
                        }
                    });
                    set_state(&ctx, st);
                    ctx.request_repaint();
                }
                Ok(serde_json::Value::Null)
            });
        }

        if ui
            .add_sized(
                [btn_w, 22.0],
                egui::Button::new(RichText::new(crate::i18n::tr(lang, "Import Metadata")).font(FontId::proportional(11.0)).color(t.text))
                    .corner_radius(CornerRadius::same(t.radius)),
            )
            .on_hover_text(crate::i18n::tr(lang, "Import Metadata"))
            .clicked()
        {
            state.metadata_open = true;
            let now = format_now();
            state.execution_log.push(format!("[{now}] Metadata editor dibuka."));
        }
    });

    ui.separator();

    // Scroll area for content tree & document settings
    ScrollArea::vertical().id_salt("pubgen_sumber_konten_scroll").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 6.0);

        // Section 1: Pengaturan Umum Publikasi
        let profile_label = if state.selected_profile == "bps_dda" {
            crate::i18n::tr(lang, "General Settings (DDA BPS Profile)")
        } else if state.selected_profile == "bps_general_report" {
            crate::i18n::tr(lang, "General Settings (BPS General Report Profile)")
        } else {
            crate::i18n::tr(lang, "General Settings (BRS BPS Profile)")
        };
        ui.label(RichText::new(profile_label).font(semibold(12.0)).color(t.text_strong));

        egui::Frame::NONE
            .fill(t.panel_darker)
            .stroke(Stroke::new(1.0, t.field_border))
            .corner_radius(CornerRadius::same(t.radius))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 5.0);

                // 1. Tata Letak Halaman
                let facing_label = crate::i18n::tr(lang, "Double Page (Facing)");
                let single_label = crate::i18n::tr(lang, "Single Page (Non-Facing)");
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::i18n::tr(lang, "Page Layout:")).font(FontId::proportional(11.0)).color(t.text_dim));
                    let combo_w = (ui.available_width() - 4.0).max(120.0);
                    crate::widgets::ComboBox::from_id_salt("meta_page_layout_combo")
                        .selected_text(
                            RichText::new(if state.page_layout_facing { facing_label } else { single_label }).font(FontId::proportional(11.0)),
                        )
                        .width(combo_w)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut state.page_layout_facing, true, facing_label);
                            ui.selectable_value(&mut state.page_layout_facing, false, single_label);
                        });
                });

                // 2. Bahasa Dokumen
                let indonesian_label = crate::i18n::tr(lang, "Indonesian");
                let english_label = crate::i18n::tr(lang, "English");
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::i18n::tr(lang, "Document Language:")).font(FontId::proportional(11.0)).color(t.text_dim));
                    let combo_w = (ui.available_width() - 4.0).max(120.0);
                    crate::widgets::ComboBox::from_id_salt("meta_doc_lang_combo")
                        .selected_text(RichText::new(crate::i18n::tr(lang, &state.doc_language)).font(FontId::proportional(11.0)))
                        .width(combo_w)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut state.doc_language, "Indonesian".into(), indonesian_label);
                            ui.selectable_value(&mut state.doc_language, "English".into(), english_label);
                            ui.selectable_value(&mut state.doc_language, "Indonesian-English".into(), "Indonesian-English / Indonesia-Inggris");
                        });
                });

                // 3. Ukuran Kertas
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::i18n::tr(lang, "Paper Size:")).font(FontId::proportional(11.0)).color(t.text_dim));
                    let combo_w = (ui.available_width() - 4.0).max(120.0);
                    crate::widgets::ComboBox::from_id_salt("meta_paper_size_combo")
                        .selected_text(RichText::new(&state.paper_size).font(FontId::proportional(11.0)))
                        .width(combo_w)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut state.paper_size, "A4 (210 x 297 mm)".into(), "A4 (210 x 297 mm)");
                            ui.selectable_value(&mut state.paper_size, "Letter (8.5 x 11 in)".into(), "Letter (8.5 x 11 in)");
                            ui.selectable_value(&mut state.paper_size, "B5 (182 x 257 mm)".into(), "B5 (182 x 257 mm)");
                        });
                });

                // 4. Margin (mm) with +/- steppers
                ui.add_space(2.0);
                ui.label(RichText::new(crate::i18n::tr(lang, "Margins (mm):")).font(FontId::proportional(11.0)).color(t.text_dim));

                let col_w = (ui.available_width() / 2.0).max(85.0);
                // Row 1: T and R
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(vec2(col_w, 22.0), Layout::left_to_right(Align::Center), |ui| {
                        render_margin_stepper(ui, "T", &mut state.margin_top_mm, t, lang);
                    });
                    ui.allocate_ui_with_layout(vec2(col_w, 22.0), Layout::left_to_right(Align::Center), |ui| {
                        render_margin_stepper(ui, "R", &mut state.margin_right_mm, t, lang);
                    });
                });

                // Row 2: B and L
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(vec2(col_w, 22.0), Layout::left_to_right(Align::Center), |ui| {
                        render_margin_stepper(ui, "B", &mut state.margin_bottom_mm, t, lang);
                    });
                    ui.allocate_ui_with_layout(vec2(col_w, 22.0), Layout::left_to_right(Align::Center), |ui| {
                        render_margin_stepper(ui, "L", &mut state.margin_left_mm, t, lang);
                    });
                });
            });

        ui.separator();

        // Section 2: Collapsible Pengaturan Dokumen (Metadata Form - Image 4)
        let meta_hdr = ui.selectable_label(
            false,
            RichText::new(format!("{} {}", if state.metadata_open { "▼" } else { "▶" }, crate::i18n::tr(lang, "Document Settings")))
                .font(semibold(12.0))
                .color(t.text_strong),
        );
        if meta_hdr.clicked() {
            state.metadata_open = !state.metadata_open;
        }

        if state.metadata_open {
            egui::Frame::NONE
                .fill(t.panel_darker)
                .stroke(Stroke::new(1.0, t.field_border))
                .corner_radius(CornerRadius::same(t.radius))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(3.0, 4.0);

                    ui.label(RichText::new(crate::i18n::tr(lang, "Publication Title")).font(FontId::proportional(11.0)).color(t.text_dim));
                    ui.add_sized([ui.available_width(), 22.0], egui::TextEdit::singleline(&mut state.meta_title));

                    ui.label(RichText::new(crate::i18n::tr(lang, "Subtitle")).font(FontId::proportional(11.0)).color(t.text_dim));
                    ui.add_sized([ui.available_width(), 22.0], egui::TextEdit::singleline(&mut state.meta_subtitle));

                    ui.label(RichText::new(crate::i18n::tr(lang, "Release / Catalogue No.")).font(FontId::proportional(11.0)).color(t.text_dim));
                    ui.add_sized([ui.available_width(), 22.0], egui::TextEdit::singleline(&mut state.meta_release_no));

                    ui.label(RichText::new(crate::i18n::tr(lang, "Release Date")).font(FontId::proportional(11.0)).color(t.text_dim));
                    ui.add_sized([ui.available_width(), 22.0], egui::TextEdit::singleline(&mut state.meta_release_date));

                    ui.label(RichText::new(crate::i18n::tr(lang, "Release Month")).font(FontId::proportional(11.0)).color(t.text_dim));
                    ui.add_sized([ui.available_width(), 22.0], egui::TextEdit::singleline(&mut state.meta_release_month));

                    ui.label(RichText::new(crate::i18n::tr(lang, "Publishing Agency")).font(FontId::proportional(11.0)).color(t.text_dim));
                    ui.add_sized([ui.available_width(), 22.0], egui::TextEdit::singleline(&mut state.meta_agency));
                });
        }

        ui.separator();

        // Section 3: Collapsible Pohon Konten
        let tree_title = format!("{} ({})", crate::i18n::tr(lang, "Content Tree"), state.content_files.len());
        let tree_header = ui.selectable_label(
            false,
            RichText::new(format!("{} {}", if state.tree_open { "▼" } else { "▶" }, tree_title)).font(semibold(11.5)).color(t.text_strong),
        );
        if tree_header.clicked() {
            state.tree_open = !state.tree_open;
        }

        if state.tree_open {
            ui.indent("tree_indent", |ui| {
                ui.spacing_mut().item_spacing = vec2(2.0, 3.0);

                let csv_files: Vec<_> = state.content_files.iter().filter(|f| f.path.starts_with("csv/") || f.path.ends_with(".csv")).collect();
                let text_files: Vec<_> = state
                    .content_files
                    .iter()
                    .filter(|f| f.path.starts_with("rtf/") || f.path.starts_with("md/") || f.path.ends_with(".rtf") || f.path.ends_with(".md"))
                    .collect();

                // Group 1: CSV
                let csv_hdr = ui.selectable_label(
                    false,
                    RichText::new(format!(
                        "{} {} ({})",
                        if state.csv_group_open { "▼" } else { "▶" },
                        crate::i18n::tr(lang, "Data Tables (CSV)"),
                        csv_files.len()
                    ))
                    .font(semibold(11.0))
                    .color(t.text),
                );
                if csv_hdr.clicked() {
                    state.csv_group_open = !state.csv_group_open;
                }

                if state.csv_group_open {
                    ui.indent("csv_indent", |ui| {
                        for item in csv_files {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("• {}", item.path)).font(FontId::proportional(11.0)).color(t.text));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(format!("{} B", item.size_bytes)).font(FontId::proportional(11.0)).color(t.text_dim));
                                });
                            });
                        }
                    });
                }

                // Group 2: narrative text (RTF; Markdown in older packages)
                let md_hdr = ui.selectable_label(
                    false,
                    RichText::new(format!(
                        "{} {} ({})",
                        if state.md_group_open { "▼" } else { "▶" },
                        crate::i18n::tr(lang, "Narrative (RTF)"),
                        text_files.len()
                    ))
                    .font(semibold(11.0))
                    .color(t.text),
                );
                if md_hdr.clicked() {
                    state.md_group_open = !state.md_group_open;
                }

                if state.md_group_open {
                    ui.indent("md_indent", |ui| {
                        for item in text_files {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("• {}", item.path)).font(FontId::proportional(11.0)).color(t.text));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(format!("{} B", item.size_bytes)).font(FontId::proportional(11.0)).color(t.text_dim));
                                });
                            });
                        }
                    });
                }
            });
        }
    });
}

fn render_margin_stepper(ui: &mut Ui, label: &str, val: &mut u32, t: &Tokens, lang: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(3.0, 0.0);
        ui.label(RichText::new(format!("{label}: {val}mm")).font(FontId::proportional(11.0)).color(t.text));
        let btn_size = vec2(17.0, 18.0);
        let btn_fill = t.accent_strong;
        let minus = ui.add_sized(
            btn_size,
            egui::Button::new(RichText::new("-").font(semibold(11.0)).color(Color32::WHITE))
                .fill(btn_fill)
                .corner_radius(CornerRadius::same(t.radius)),
        );
        minus
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::tr(lang, "Decrease {label}").replace("{label}", label)));
        if minus.clicked() {
            *val = val.saturating_sub(1).max(5);
        }
        let plus = ui.add_sized(
            btn_size,
            egui::Button::new(RichText::new("+").font(semibold(11.0)).color(Color32::WHITE))
                .fill(btn_fill)
                .corner_radius(CornerRadius::same(t.radius)),
        );
        plus.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::tr(lang, "Increase {label}").replace("{label}", label)));
        if plus.clicked() {
            *val = val.saturating_add(1).min(60);
        }
    });
}

// ============================================================================
// AREA TENGAH: "Eksekusi & Verifikasi"
// ============================================================================

pub(super) fn render_center_panel(app: &mut DesignApp, ui: &mut Ui, state: &mut OrchestratorWorkspaceState, t: &Tokens, lang: &str) {
    ui.spacing_mut().item_spacing = vec2(6.0, 8.0);

    // Section title & QA Preflight Row (clean, compact, no huge header/footer preview block)
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::i18n::tr(lang, "Execution & Verification")).font(semibold(12.0)).color(t.text_strong));
        ui.add_space(16.0);
        ui.label(RichText::new(crate::i18n::tr(lang, "QA Preflight Checklist")).font(semibold(11.0)).color(t.text_strong));

        if ui
            .add(
                egui::Button::new(RichText::new(crate::i18n::tr(lang, "Run QA Audit")).font(FontId::proportional(11.0)).color(t.text))
                    .corner_radius(CornerRadius::same(t.radius)),
            )
            .on_hover_text(crate::i18n::tr(lang, "Run QA Audit"))
            .clicked()
        {
            let now = format_now();
            let issues = run_workspace_qa_audit(state);
            state.last_qa_clean = issues.is_empty();
            if issues.is_empty() {
                state
                    .execution_log
                    .push(format!("[{now}] {}", crate::i18n::tr(lang, "QA audit finished: 0 errors, 0 warnings. Print standard passed.")));
                state.status_message = Some((crate::i18n::tr(lang, "QA audit passed (0 issues)").to_string(), true));
            } else {
                let count = issues.len();
                state.execution_log.push(format!("[{now}] QA audit found {count} issue(s):"));
                for issue in issues.iter().take(10) {
                    state.execution_log.push(format!("  • {issue}"));
                }
                if count > 10 {
                    state.execution_log.push(format!("  … and {} more issue(s).", count - 10));
                }
                state.status_message = Some((format!("QA audit found {count} issue(s) — see Execution Log"), false));
            }
        }

        if let Some(pdf) = state.last_output_pdf.clone()
            && ui
                .add(
                    egui::Button::new(RichText::new(crate::i18n::tr(lang, "View Latest PDF")).font(FontId::proportional(11.0)).color(t.accent))
                        .corner_radius(CornerRadius::same(t.radius)),
                )
                .on_hover_text(crate::i18n::tr(lang, "Open {path}").replace("{path}", &pdf))
                .clicked()
        {
            let now = format_now();
            match open_local_pdf(&pdf) {
                Ok(()) => {
                    state.execution_log.push(format!("[{now}] {}", crate::i18n::tr(lang, "Opening release file: {path}").replace("{path}", &pdf)));
                    state.status_message = Some((crate::i18n::tr(lang, "Opened PDF file").to_string(), true));
                }
                Err(err) => {
                    state.execution_log.push(format!("[{now}] {err}"));
                    state.status_message = Some((err, false));
                }
            }
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if state.last_qa_clean {
                ui.label(RichText::new(format!("● {}", crate::i18n::tr(lang, "Clean (QA Fit 100%)"))).font(semibold(11.0)).color(t.success));
            } else {
                ui.label(RichText::new(format!("● {}", crate::i18n::tr(lang, "Issues Detected"))).font(semibold(11.0)).color(t.danger));
            }
        });
    });

    // 3. Tab Selector Bar
    ui.horizontal(|ui| {
        let is_tab1 = state.center_tab == OrchestratorTab::StrukturHalaman;
        let is_tab2 = state.center_tab == OrchestratorTab::VisualLivePreview;
        let is_tab3 = state.center_tab == OrchestratorTab::LogEksekusi;

        let tab1_title = crate::i18n::tr(lang, "Page Structure");
        let tab2_title = crate::i18n::tr(lang, "Visual Live Preview");
        let tab3_title = crate::i18n::tr(lang, "Execution Log");

        if tab_button(ui, tab1_title, is_tab1, t).clicked() {
            state.center_tab = OrchestratorTab::StrukturHalaman;
        }
        if tab_button(ui, tab2_title, is_tab2, t).clicked() {
            state.center_tab = OrchestratorTab::VisualLivePreview;
        }
        if tab_button(ui, tab3_title, is_tab3, t).clicked() {
            state.center_tab = OrchestratorTab::LogEksekusi;
        }
    });

    ui.separator();

    // 4. Tab Content Area
    match state.center_tab {
        OrchestratorTab::StrukturHalaman => {
            let count_str = state.cards.len().to_string();
            let content_list_label = crate::i18n::tr(lang, "Publication Content List ({count} items)").replace("{count}", &count_str);
            ui.label(RichText::new(content_list_label).font(semibold(11.5)).color(t.text_dim));

            render_card_grid(app, ui, state, t, lang);
        }
        OrchestratorTab::VisualLivePreview => {
            render_visual_live_preview(app, ui, state, t, lang);
        }
        OrchestratorTab::LogEksekusi => {
            render_log_eksekusi(app, ui, state, t);
        }
    }
}

fn tab_button(ui: &mut Ui, label: &str, active: bool, t: &Tokens) -> Response {
    let font = FontId::proportional(DOCK_TAB_LABEL);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, if active { t.text_strong } else { t.text_dim });
    let size = vec2(galley.size().x + DOCK_TAB_PAD * 2.0, DOCK_TAB_H);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, active, label));

    if active {
        ui.painter().rect_filled(rect, CornerRadius::ZERO, t.panel);
        ui.painter().line_segment([rect.left_top(), rect.left_bottom()], Stroke::new(1.0, t.border));
        ui.painter().line_segment([rect.right_top(), rect.right_bottom()], Stroke::new(1.0, t.border));
    } else {
        ui.painter().rect_filled(rect, CornerRadius::ZERO, t.tab_strip);
        if resp.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::ZERO, t.hover);
        }
        ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, t.border));
    }

    ui.painter().galley(pos2(rect.min.x + DOCK_TAB_PAD, rect.center().y - galley.size().y / 2.0), galley, Color32::PLACEHOLDER);

    resp
}

// ============================================================================
// GRID KARTU PUBLIKASI (FACING SPREADS / SINGLE PAGE RESPONSIVE)
// ============================================================================

fn paint_card_thumbnail(painter: &egui::Painter, rect: Rect, kind: CardKind, t: &Tokens) {
    match kind {
        CardKind::Cover => {
            // Crimson swatch
            painter.rect(
                rect,
                CornerRadius::same(2),
                Color32::from_rgb(139, 30, 45),
                Stroke::new(1.0, Color32::from_rgb(180, 40, 60)),
                StrokeKind::Inside,
            );
            painter.rect_filled(Rect::from_min_size(rect.min + vec2(4.0, 6.0), vec2(28.0, 6.0)), CornerRadius::same(1), Color32::WHITE);
            painter.rect_filled(
                Rect::from_min_size(rect.min + vec2(4.0, 16.0), vec2(20.0, 3.0)),
                CornerRadius::same(1),
                Color32::from_rgba_premultiplied(255, 255, 255, 160),
            );
        }
        CardKind::Narrative => {
            // Teal icon with text lines
            painter.rect(rect, CornerRadius::same(2), t.panel_darker, Stroke::new(1.0, Color32::from_rgb(13, 148, 136)), StrokeKind::Inside);
            for line in 0..4 {
                let y = rect.min.y + 10.0 + (line as f32 * 8.0);
                let w = if line == 3 { 16.0 } else { 24.0 };
                painter.rect_filled(
                    Rect::from_min_size(egui::pos2(rect.min.x + 6.0, y), vec2(w, 2.5)),
                    CornerRadius::same(1),
                    Color32::from_rgb(45, 212, 191),
                );
            }
        }
        CardKind::Chart => {
            // Blue bar chart
            painter.rect(rect, CornerRadius::same(2), t.panel_darker, Stroke::new(1.0, Color32::from_rgb(37, 99, 235)), StrokeKind::Inside);
            let bars = [(8.0, 18.0), (16.0, 30.0), (24.0, 24.0)];
            for (bx, bh) in bars {
                painter.rect_filled(
                    Rect::from_min_size(egui::pos2(rect.min.x + bx, rect.max.y - 6.0 - bh), vec2(5.0, bh)),
                    CornerRadius::same(1),
                    Color32::from_rgb(96, 165, 250),
                );
            }
        }
        CardKind::Table => {
            // Orange table grid
            painter.rect(rect, CornerRadius::same(2), t.panel_darker, Stroke::new(1.0, Color32::from_rgb(234, 88, 12)), StrokeKind::Inside);
            painter.rect_filled(
                Rect::from_min_size(rect.min + vec2(4.0, 6.0), vec2(28.0, 5.0)),
                CornerRadius::same(1),
                Color32::from_rgb(251, 146, 60),
            );
            for row in 0..3 {
                let y = rect.min.y + 14.0 + (row as f32 * 8.0);
                painter.line_segment([egui::pos2(rect.min.x + 4.0, y), egui::pos2(rect.max.x - 4.0, y)], Stroke::new(1.0, t.field_border));
            }
        }
        CardKind::Image => {
            // Purple image / illustration thumbnail
            painter.rect(rect, CornerRadius::same(2), t.panel_darker, Stroke::new(1.0, Color32::from_rgb(147, 51, 234)), StrokeKind::Inside);
            painter.circle_filled(rect.min + vec2(10.0, 14.0), 4.0, Color32::from_rgb(192, 132, 252));
            let p1 = [rect.min + vec2(6.0, 44.0), rect.min + vec2(18.0, 24.0), rect.min + vec2(28.0, 44.0)];
            painter.add(egui::Shape::convex_polygon(p1.to_vec(), Color32::from_rgb(168, 85, 247), Stroke::NONE));
            let p2 = [rect.min + vec2(20.0, 44.0), rect.min + vec2(28.0, 32.0), rect.min + vec2(34.0, 44.0)];
            painter.add(egui::Shape::convex_polygon(p2.to_vec(), Color32::from_rgb(147, 51, 234), Stroke::NONE));
        }
        CardKind::MapChart => {
            // Emerald/Teal Map chart thumbnail with geographic polygon contours
            painter.rect(rect, CornerRadius::same(2), t.panel_darker, Stroke::new(1.0, Color32::from_rgb(16, 185, 129)), StrokeKind::Inside);
            let p1 = [rect.min + vec2(6.0, 16.0), rect.min + vec2(18.0, 10.0), rect.min + vec2(22.0, 22.0), rect.min + vec2(10.0, 26.0)];
            painter.add(egui::Shape::convex_polygon(p1.to_vec(), Color32::from_rgb(52, 211, 153), Stroke::NONE));
            let p2 = [rect.min + vec2(20.0, 20.0), rect.min + vec2(30.0, 14.0), rect.min + vec2(34.0, 32.0), rect.min + vec2(18.0, 34.0)];
            painter.add(egui::Shape::convex_polygon(p2.to_vec(), Color32::from_rgb(16, 185, 129), Stroke::NONE));
            let p3 = [rect.min + vec2(8.0, 30.0), rect.min + vec2(16.0, 28.0), rect.min + vec2(24.0, 42.0), rect.min + vec2(10.0, 44.0)];
            painter.add(egui::Shape::convex_polygon(p3.to_vec(), Color32::from_rgb(5, 150, 105), Stroke::NONE));
            painter.circle_filled(rect.min + vec2(24.0, 24.0), 2.5, Color32::from_rgb(251, 191, 36));
        }
        CardKind::Toc => {
            // Indigo TOC thumbnail with dot leaders
            painter.rect(rect, CornerRadius::same(2), t.panel_darker, Stroke::new(1.0, Color32::from_rgb(99, 102, 241)), StrokeKind::Inside);
            for line in 0..4 {
                let y = rect.min.y + 10.0 + (line as f32 * 8.0);
                painter.rect_filled(
                    Rect::from_min_size(egui::pos2(rect.min.x + 6.0, y), vec2(14.0, 2.0)),
                    CornerRadius::same(1),
                    Color32::from_rgb(165, 180, 252),
                );
                painter.line_segment(
                    [egui::pos2(rect.min.x + 22.0, y + 1.0), egui::pos2(rect.min.x + 28.0, y + 1.0)],
                    Stroke::new(1.0, Color32::from_rgb(129, 140, 248)),
                );
                painter.rect_filled(
                    Rect::from_min_size(egui::pos2(rect.min.x + 30.0, y), vec2(4.0, 2.0)),
                    CornerRadius::same(1),
                    Color32::from_rgb(199, 210, 254),
                );
            }
        }
        CardKind::Divider => {
            // Gold/Amber divider spread thumbnail
            painter.rect(rect, CornerRadius::same(2), t.panel_darker, Stroke::new(1.0, Color32::from_rgb(217, 119, 6)), StrokeKind::Inside);
            painter.rect_filled(
                Rect::from_min_size(rect.min + vec2(4.0, 18.0), vec2(28.0, 8.0)),
                CornerRadius::same(1),
                Color32::from_rgb(245, 158, 11),
            );
            painter.rect_filled(
                Rect::from_min_size(rect.min + vec2(8.0, 30.0), vec2(20.0, 3.0)),
                CornerRadius::same(1),
                Color32::from_rgb(251, 191, 36),
            );
        }
    }
}

pub(super) fn card_grid_total_rows(card_count: usize, facing: bool, col_count: usize) -> usize {
    if card_count == 0 {
        return 0;
    }
    if facing { 1 + card_count.saturating_sub(1).div_ceil(2) } else { card_count.div_ceil(col_count.max(1)) }
}

pub(super) fn card_grid_page_rows(total_rows: usize, page: usize) -> (usize, usize) {
    let start = page.saturating_mul(CARD_PAGE_ROWS);
    (start, (start + CARD_PAGE_ROWS).min(total_rows))
}

fn render_card_pagination(ui: &mut Ui, state: &mut OrchestratorWorkspaceState, total_pages: usize, lang: &str) {
    if total_pages <= 1 {
        return;
    }
    let mut page_input = state.card_page + 1;
    ui.horizontal(|ui| {
        if ui.button(crate::i18n::tr(lang, "Previous")).clicked() {
            state.card_page = state.card_page.saturating_sub(1);
        }
        ui.label(crate::i18n::tr(lang, "Page"));
        let response = ui.add(egui::DragValue::new(&mut page_input).range(1..=total_pages));
        if response.changed() {
            state.card_page = page_input.saturating_sub(1).min(total_pages - 1);
        }
        ui.label(format!("of {total_pages}"));
        if ui.button(crate::i18n::tr(lang, "Next")).clicked() {
            state.card_page = (state.card_page + 1).min(total_pages - 1);
        }
    });
}

pub(super) fn render_card_grid(_app: &mut DesignApp, ui: &mut Ui, state: &mut OrchestratorWorkspaceState, t: &Tokens, lang: &str) {
    let avail_w = ui.available_width();
    let gap = 8.0f32;
    let mut clicked_edit_idx = None;
    let visible_window = ui.clip_rect().expand2(vec2(0.0, 100.0));
    let cover_quota = crate::dock::pubgen::with_state(ui.ctx(), |st| st.cover_quota_covers);
    let editing_idx = state.editing_card_idx;
    let col_count = if state.page_layout_facing || avail_w > 520.0 { 2 } else { 1 };
    let total_rows = card_grid_total_rows(state.cards.len(), state.page_layout_facing, col_count);
    let total_pages = total_rows.div_ceil(CARD_PAGE_ROWS).max(1);
    state.card_page = state.card_page.min(total_pages - 1);
    let (start_row, end_row) = card_grid_page_rows(total_rows, state.card_page);

    if state.page_layout_facing {
        // FACING PAGES SPREADS LAYOUT (InDesign parity - Image #3)
        // Row 1: Page 1 (Cover / Sampul) alone on left with empty right slot (matching trailing last card)
        // Subsequent rows: Pairs of Left Page (Verso, spine right) and Right Page (Recto, spine left)
        let col_w = ((avail_w - gap) / 2.0).max(120.0);
        let det_w = card_details_width(col_w);

        for row_idx in start_row..end_row {
            let pair = if row_idx == 0 {
                state.cards.first().map(std::slice::from_ref).unwrap_or_default()
            } else {
                let body_idx = 1 + (row_idx - 1) * 2;
                state.cards.get(body_idx..).map(|cards| &cards[..cards.len().min(2)]).unwrap_or_default()
            };
            if pair.is_empty() {
                continue;
            }
            let row_h = card_row_height(ui.painter(), pair, det_w, lang, cover_quota.is_some());
            let row_rect = Rect::from_min_size(ui.cursor().min, vec2(avail_w, row_h));
            if !visible_window.intersects(row_rect) {
                ui.allocate_exact_size(vec2(avail_w, row_h), Sense::hover());
                ui.add_space(gap);
                continue;
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                let actual_idx_left = if row_idx == 0 { 0 } else { 1 + (row_idx - 1) * 2 };
                let is_single_trailing = pair.len() == 1;
                if let Some(idx) = render_facing_card(
                    ui,
                    &FacingCardCtx {
                        idx: actual_idx_left,
                        card: &pair[0],
                        card_w: col_w,
                        card_h: row_h,
                        is_verso: !is_single_trailing,
                        is_editing: editing_idx == Some(actual_idx_left),
                        cover_quota,
                        lang,
                    },
                    t,
                ) {
                    clicked_edit_idx = Some(idx);
                }

                if pair.len() > 1 {
                    let actual_idx_right = actual_idx_left + 1;
                    // Right page (Recto: thumbnail on left facing spine, text left-aligned)
                    if let Some(idx) = render_facing_card(
                        ui,
                        &FacingCardCtx {
                            idx: actual_idx_right,
                            card: &pair[1],
                            card_w: col_w,
                            card_h: row_h,
                            is_verso: false,
                            is_editing: editing_idx == Some(actual_idx_right),
                            cover_quota,
                            lang,
                        },
                        t,
                    ) {
                        clicked_edit_idx = Some(idx);
                    }
                } else {
                    // Empty slot on right for trailing single page
                    ui.allocate_exact_size(vec2(col_w, row_h), Sense::hover());
                }
            });
            ui.add_space(gap);
        }
    } else {
        // SINGLE PAGE GRID LAYOUT (2 Columns standard)
        let card_w = ((avail_w - (col_count as f32 - 1.0) * gap) / (col_count as f32)).max(120.0);
        let det_w = card_details_width(card_w);
        for row_idx in start_row..end_row {
            let start_idx = row_idx * col_count;
            let chunk = state.cards.get(start_idx..).map(|cards| &cards[..cards.len().min(col_count)]).unwrap_or_default();
            if chunk.is_empty() {
                continue;
            }
            let row_h = card_row_height(ui.painter(), chunk, det_w, lang, cover_quota.is_some());
            let row_rect = Rect::from_min_size(ui.cursor().min, vec2(avail_w, row_h));
            if !visible_window.intersects(row_rect) {
                ui.allocate_exact_size(vec2(avail_w, row_h), Sense::hover());
                ui.add_space(gap);
                continue;
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                for (col_idx, card) in chunk.iter().enumerate() {
                    let actual_idx = start_idx + col_idx;
                    if let Some(idx) = render_facing_card(
                        ui,
                        &FacingCardCtx {
                            idx: actual_idx,
                            card,
                            card_w,
                            card_h: row_h,
                            is_verso: false,
                            is_editing: editing_idx == Some(actual_idx),
                            cover_quota,
                            lang,
                        },
                        t,
                    ) {
                        clicked_edit_idx = Some(idx);
                    }
                }
                if chunk.len() < col_count {
                    for _ in chunk.len()..col_count {
                        ui.allocate_exact_size(vec2(card_w, row_h), Sense::hover());
                    }
                }
            });
            ui.add_space(gap);
        }
    }

    render_card_pagination(ui, state, total_pages, lang);

    // Bottom Action Bar from Image #3:
    // Tambah Kartu: [Paragraf v] [+ Tambah Halaman Baru] [+ Tambah Objek Baru]
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);
    render_card_action_bar(ui, state, t, lang);

    if let Some(idx) = clicked_edit_idx {
        state.editing_card_idx = Some(idx);
    }
}

/// Horizontal text width inside a page card, beside the 34px thumbnail
/// (10px padding each side + 8px gutter; see `render_facing_card`).
pub(super) fn card_details_width(card_w: f32) -> f32 {
    (card_w - 62.0).max(40.0)
}

/// Height a page card needs so every text line stays visible: pill row +
/// wrapped title + wrapped source + footer, with the card's inner padding.
/// Rows rendered with `Ui::horizontal` are never shorter than the style's
/// `interact_size.y` (18 px by default), so the same minimum applies here —
/// assuming text height alone under-measured and clipped card footers.
pub(super) fn measured_card_height(painter: &egui::Painter, card: &PublicationCard, details_w: f32, lang: &str, has_cover_quota: bool) -> f32 {
    let show_quota = card.kind == CardKind::Cover && has_cover_quota;
    let src_display = format_card_source_display(&card.source, lang);
    let cache_id = egui::Id::unique(("card_h", card.page, card.kind as u8, show_quota, &card.title, &src_display, lang, details_w.round() as i32));
    if let Some(h) = painter.ctx().data(|d| d.get_temp::<f32>(cache_id)) {
        return h;
    }
    // Only metrics matter here (nothing is painted): PLACEHOLDER keeps the layout independent of the
    // theme's text colour.
    let title = painter.layout(card.title.clone(), semibold(12.0), Color32::PLACEHOLDER, details_w);
    let src = format!("{}: {src_display}", crate::i18n::tr(lang, "Source"));
    let source = painter.layout(src, FontId::proportional(11.0), Color32::PLACEHOLDER, details_w);
    let row_min = painter.ctx().global_style().spacing.interact_size.y;
    const LINE_GAP: f32 = 2.0;
    const PAD_Y: f32 = 12.0; // 6px top + 6px bottom inner padding
    let rows = [row_min, title.size().y.max(row_min), source.size().y.max(row_min), row_min];
    let mut h = PAD_Y + LINE_GAP * (rows.len() - 1) as f32 + rows.iter().sum::<f32>();
    if show_quota {
        h += row_min + LINE_GAP;
    }
    painter.ctx().data_mut(|d| d.insert_temp(cache_id, h));
    h
}

/// Uniform row height: the tallest card in the row, never below the legacy 84px.
pub(super) fn card_row_height(painter: &egui::Painter, cards: &[PublicationCard], details_w: f32, lang: &str, has_cover_quota: bool) -> f32 {
    cards.iter().map(|c| measured_card_height(painter, c, details_w, lang, has_cover_quota)).fold(84.0, f32::max)
}

struct FacingCardCtx<'a> {
    idx: usize,
    card: &'a PublicationCard,
    card_w: f32,
    card_h: f32,
    is_verso: bool,
    is_editing: bool,
    cover_quota: Option<u64>,
    lang: &'a str,
}

fn render_facing_card(ui: &mut Ui, ctx: &FacingCardCtx<'_>, t: &Tokens) -> Option<usize> {
    let FacingCardCtx { idx, card, card_w, card_h, is_verso, is_editing, cover_quota, lang } = *ctx;
    let mut clicked_edit = false;

    ui.push_id(idx, |ui| {
        let (card_rect, card_resp) = ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
        card_resp.widget_info(|| {
            let label = format!("{} — {} ({})", card.title, crate::i18n::tr(lang, "Edit card"), card.page);
            egui::WidgetInfo::labeled(egui::Role::Button, true, label)
        });
        if card_resp.clicked() {
            clicked_edit = true;
        }

        if !ui.is_rect_visible(card_rect) {
            return;
        }

        let is_hovered = card_resp.hovered();
        let bg = if is_editing || is_hovered { t.hover } else { t.panel };
        let border_c = if is_editing || is_hovered { t.accent } else { t.field_border };
        let border_w = if is_editing { 1.5 } else { 1.0 };
        let card_clip = card_rect.intersect(ui.clip_rect());
        let painter = ui.painter().with_clip_rect(card_clip);
        painter.rect_filled(card_rect, 4.0, bg);
        painter.rect_stroke(card_rect, 4.0, Stroke::new(border_w, border_c), egui::StrokeKind::Inside);

        let inner_rect = card_rect.shrink2(vec2(10.0, 6.0));
        let thumb_w = 34.0f32;
        let thumb_h = 48.0f32;
        let thumb_size = vec2(thumb_w, thumb_h);
        let thumb_y = inner_rect.min.y + ((inner_rect.height() - thumb_h) / 2.0).max(0.0);

        let (thumb_rect, details_rect) = if is_verso {
            // Verso (Left Page): thumbnail on the right facing spine, details on the left.
            let thumb_r = Rect::from_min_size(pos2(inner_rect.max.x - thumb_w, thumb_y), thumb_size);
            let det_r = Rect::from_min_max(inner_rect.min, pos2(inner_rect.max.x - thumb_w - 8.0, inner_rect.max.y));
            (thumb_r, det_r)
        } else {
            // Recto (Right Page): thumbnail on the left facing spine, details on the right.
            let thumb_r = Rect::from_min_size(pos2(inner_rect.min.x, thumb_y), thumb_size);
            let det_r = Rect::from_min_max(pos2(inner_rect.min.x + thumb_w + 8.0, inner_rect.min.y), inner_rect.max);
            (thumb_r, det_r)
        };

        paint_card_thumbnail(&painter, thumb_rect, card.kind, t);

        let details_clip = details_rect.intersect(ui.clip_rect());
        if !details_clip.is_positive() {
            return;
        }

        let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(details_rect).layout(Layout::top_down(Align::Min)));
        child_ui.set_clip_rect(details_clip);
        child_ui.spacing_mut().item_spacing = vec2(0.0, 2.0);

        // Line 1: Tags
        child_ui.horizontal(|ui| {
            render_tag_pill(ui, crate::i18n::tr(lang, &card.tag1), t);
            render_tag_pill(ui, crate::i18n::tr(lang, &card.tag2), t);
        });

        // Line 2: Title
        child_ui.add(egui::Label::new(RichText::new(&card.title).font(semibold(12.0)).color(t.text_strong)));

        // Line 3: Source (compact basename; full path on hover; warning tint when unbound on data cards)
        let unbound = is_unbound_source(&card.source);
        let src_display = format_card_source_display(&card.source, lang);
        let src_color = if unbound && card.kind.expects_source() { t.danger } else { t.text_dim };
        let src_label = format!("{}: {src_display}", crate::i18n::tr(lang, "Source"));
        let src_resp = child_ui.add(egui::Label::new(RichText::new(src_label).font(FontId::proportional(11.0)).color(src_color)));
        if !unbound && card.source.trim() != src_display {
            src_resp.on_hover_text(&card.source);
        }

        // Line 4: Footer (page number, optional chapter id, and hover/active edit cue)
        child_ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} {}", crate::i18n::tr(lang, "Pg."), card.page)).font(semibold(11.0)).color(t.text_dim));
            if !card.chapter_id.trim().is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(format!("· {}", card.chapter_id.trim())).font(FontId::proportional(11.0)).color(t.text_dim));
            }
            if is_hovered || is_editing {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("✎ {}", crate::i18n::tr(lang, if is_editing { "Editing" } else { "Edit" })))
                        .font(FontId::proportional(11.0))
                        .color(t.accent),
                );
            }
        });

        // Cover Cloudflare AI quota indicator
        if card.kind == CardKind::Cover
            && let Some(n) = cover_quota
        {
            let quota_text = crate::i18n::tr(lang, "Cloudflare AI: ~{n} covers left today").replace("{n}", &n.to_string());
            child_ui.label(RichText::new(quota_text).font(FontId::proportional(11.0)).color(t.text_dim));
        }
    });

    if clicked_edit { Some(idx) } else { None }
}

fn render_card_action_bar(ui: &mut Ui, state: &mut OrchestratorWorkspaceState, t: &Tokens, lang: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 0.0);

        ui.label(RichText::new(crate::i18n::tr(lang, "Add Card:")).font(semibold(11.0)).color(t.text_dim));

        let kind_label = state.new_card_kind.label(lang);

        crate::widgets::ComboBox::from_id_salt("add_card_kind_combo")
            .selected_text(RichText::new(kind_label).font(FontId::proportional(11.0)))
            .width(110.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.new_card_kind, CardKind::Narrative, crate::i18n::tr(lang, "Paragraph"));
                ui.selectable_value(&mut state.new_card_kind, CardKind::Chart, crate::i18n::tr(lang, "Chart"));
                ui.selectable_value(&mut state.new_card_kind, CardKind::MapChart, crate::i18n::tr(lang, "Map Chart"));
                ui.selectable_value(&mut state.new_card_kind, CardKind::Table, crate::i18n::tr(lang, "Table"));
                ui.selectable_value(&mut state.new_card_kind, CardKind::Image, crate::i18n::tr(lang, "Image"));
                ui.selectable_value(&mut state.new_card_kind, CardKind::Toc, crate::i18n::tr(lang, "Table of Contents"));
                ui.selectable_value(&mut state.new_card_kind, CardKind::Divider, crate::i18n::tr(lang, "Divider"));
            });

        let btn_fill = t.accent_strong;
        if ui
            .add(
                egui::Button::new(RichText::new(format!("+ {}", crate::i18n::tr(lang, "Add New Page"))).font(semibold(11.0)).color(Color32::WHITE))
                    .fill(btn_fill)
                    .corner_radius(CornerRadius::same(t.radius)),
            )
            .on_hover_text(crate::i18n::tr(lang, "Add New Page"))
            .clicked()
        {
            let next_page = state.cards.last().map(|c| c.page + 1).unwrap_or(1);
            let kind_name = state.new_card_kind.label(lang);
            let pg_lbl = crate::i18n::tr(lang, "Pg.");
            state.cards.push(PublicationCard::new_with(
                state.new_card_kind,
                &format!("{kind_name} ({pg_lbl} {next_page})"),
                crate::i18n::tr(lang, "New content draft"),
                "Manual",
                next_page,
                true,
            ));
            let col_count = if state.page_layout_facing || ui.available_width() > 520.0 { 2 } else { 1 };
            let total_rows = card_grid_total_rows(state.cards.len(), state.page_layout_facing, col_count);
            let total_pages = total_rows.div_ceil(CARD_PAGE_ROWS).max(1);
            state.card_page = total_pages.saturating_sub(1);
            state.is_dirty = true;
            let now = format_now();
            state.execution_log.push(format!("[{now}] Kartu halaman baru ditambahkan (Hal {next_page})."));
        }

        if ui
            .add(
                egui::Button::new(RichText::new(format!("+ {}", crate::i18n::tr(lang, "Add New Object"))).font(semibold(11.0)).color(Color32::WHITE))
                    .fill(btn_fill)
                    .corner_radius(CornerRadius::same(t.radius)),
            )
            .on_hover_text(crate::i18n::tr(lang, "Add New Object"))
            .clicked()
        {
            let curr_page = state.cards.last().map(|c| c.page).unwrap_or(1);
            let kind_name = state.new_card_kind.label(lang);
            let pg_lbl = crate::i18n::tr(lang, "Pg.");
            state.cards.push(PublicationCard::new_with(
                state.new_card_kind,
                &format!("{kind_name} ({pg_lbl} {curr_page})"),
                crate::i18n::tr(lang, "New object on page"),
                "Manual",
                curr_page,
                false,
            ));
            let col_count = if state.page_layout_facing || ui.available_width() > 520.0 { 2 } else { 1 };
            let total_rows = card_grid_total_rows(state.cards.len(), state.page_layout_facing, col_count);
            let total_pages = total_rows.div_ceil(CARD_PAGE_ROWS).max(1);
            state.card_page = total_pages.saturating_sub(1);
            state.is_dirty = true;
            let now = format_now();
            state.execution_log.push(format!("[{now}] Objek baru ditambahkan pada Hal {curr_page}."));
        }
    });
}

pub(super) fn render_tag_pill(ui: &mut Ui, label: &str, t: &Tokens) {
    let font = FontId::proportional(11.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, t.text);
    let size = vec2(galley.size().x + 8.0, 16.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label));

    ui.painter().rect(rect, CornerRadius::same(2), t.well, Stroke::new(1.0, t.field_border), StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, Color32::PLACEHOLDER);
}

// ============================================================================
// VISUAL LIVE PREVIEW TAB & LOG EKSEKUSI TAB
// ============================================================================

fn render_visual_live_preview(_app: &mut DesignApp, ui: &mut Ui, state: &mut OrchestratorWorkspaceState, t: &Tokens, lang: &str) {
    ScrollArea::vertical().id_salt("pubgen_center_preview_scroll").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::i18n::tr(lang, "Page Layout Preview (Live Spread Document)")).font(semibold(11.5)).color(t.text_strong));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(crate::i18n::tr(lang, "Total: {n} pages").replace("{n}", &state.cards.len().to_string()))
                        .font(FontId::proportional(11.0))
                        .color(t.text_dim),
                );
            });
        });

        // Document Canvas simulation
        let canvas_w = ui.available_width().min(680.0);
        let canvas_h = (canvas_w * 1.414).min(520.0);
        let (rect, _) = ui.allocate_exact_size(vec2(canvas_w, canvas_h), Sense::hover());

        // Outer drop shadow
        ui.painter().rect_filled(rect.translate(vec2(4.0, 4.0)), CornerRadius::same(2), Color32::from_black_alpha(80));

        // A4 Document white page
        ui.painter().rect_filled(rect, CornerRadius::same(2), Color32::WHITE);

        // Magenta margins outline
        let margin_inset = 24.0f32;
        let margin_rect = Rect::from_min_max(rect.min + vec2(margin_inset, margin_inset), rect.max - vec2(margin_inset, margin_inset));
        ui.painter().rect_stroke(margin_rect, CornerRadius::same(0), Stroke::new(1.0, Color32::from_rgb(236, 72, 153)), StrokeKind::Inside);

        // Mockup content on page
        // 1. Running header line
        ui.painter().line_segment(
            [margin_rect.left_top() + vec2(0.0, 18.0), margin_rect.right_top() + vec2(0.0, 18.0)],
            Stroke::new(1.0, Color32::from_rgb(200, 200, 200)),
        );
        ui.painter().text(
            margin_rect.left_top() + vec2(2.0, 8.0),
            Align2::LEFT_CENTER,
            &state.meta_release_no,
            FontId::proportional(11.0),
            Color32::from_rgb(80, 80, 80),
        );

        // 2. Mock Headline
        ui.painter().text(
            margin_rect.left_top() + vec2(0.0, 40.0),
            Align2::LEFT_CENTER,
            &state.meta_title,
            FontId::proportional(16.0),
            Color32::from_rgb(20, 20, 20),
        );

        // 3. Mock 2-column text boxes
        let col_gap = 16.0f32;
        let col_w = (margin_rect.width() - col_gap) / 2.0;

        for (ci, cx) in [margin_rect.left(), margin_rect.left() + col_w + col_gap].iter().enumerate() {
            for line in 0..12 {
                let y = margin_rect.top() + 70.0 + (line as f32 * 12.0);
                let w = if line == 11 { col_w * 0.6 } else { col_w };
                ui.painter().rect_filled(
                    Rect::from_min_size(egui::pos2(*cx, y), vec2(w, 4.0)),
                    CornerRadius::same(1),
                    Color32::from_rgb(180, 185, 195),
                );
            }

            // If column 2, draw mini chart
            if ci == 1 {
                let chart_rect = Rect::from_min_size(egui::pos2(*cx, margin_rect.top() + 230.0), vec2(col_w, 100.0));
                ui.painter().rect_stroke(chart_rect, CornerRadius::same(2), Stroke::new(1.0, Color32::from_rgb(210, 210, 210)), StrokeKind::Inside);
                ui.painter().text(
                    chart_rect.center(),
                    Align2::CENTER_CENTER,
                    "Grafik Statistik Komparatif",
                    FontId::proportional(11.0),
                    Color32::from_rgb(100, 100, 100),
                );
            }
        }
    });
}

fn render_log_eksekusi(_app: &mut DesignApp, ui: &mut Ui, state: &mut OrchestratorWorkspaceState, t: &Tokens) {
    ScrollArea::vertical().id_salt("pubgen_center_logs_scroll").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 2.0);

        egui::Frame::NONE
            .fill(t.panel_darker)
            .stroke(Stroke::new(1.0, t.field_border))
            .corner_radius(CornerRadius::same(t.radius))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                for line in &state.execution_log {
                    ui.label(RichText::new(line).font(FontId::monospace(10.5)).color(
                        if line.contains("Audit QA") || line.contains("QA audit") || line.contains("berhasil") || line.contains("finished") {
                            t.success
                        } else if line.contains("Error") {
                            t.danger
                        } else {
                            t.text
                        },
                    ));
                }
            });
    });
}

/// Helper to sanitize an ID or title into snake_case slot suffix
fn clean_slot_id(id: &str) -> String {
    let mut clean_id = id.trim();
    for ext in [".csv", ".rtf", ".png", ".jpg", ".jpeg", ".md", ".txt"] {
        if clean_id.to_lowercase().ends_with(ext) {
            clean_id = &clean_id[..clean_id.len() - ext.len()];
        }
    }
    if let Some(pos) = clean_id.rfind('/') {
        clean_id = &clean_id[pos + 1..];
    }
    if let Some(pos) = clean_id.rfind('\\') {
        clean_id = &clean_id[pos + 1..];
    }
    let mut s = String::new();
    let mut last_dash = false;
    for c in clean_id.chars() {
        if c.is_alphanumeric() {
            s.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !s.is_empty() {
            s.push('_');
            last_dash = true;
        }
    }
    let trimmed = s.trim_end_matches('_');
    if trimmed.is_empty() { "item".to_string() } else { trimmed.to_string() }
}

/// Dynamically detect all translation rule units / slots from the publication cards,
/// staged content, and metadata based on the active publication profile rules.
#[allow(clippy::cognitive_complexity)]
pub fn detect_translation_rule_units(state: &OrchestratorWorkspaceState) -> Vec<SlotItem> {
    let mut out: Vec<SlotItem> = Vec::new();
    let mut seen_texts = std::collections::BTreeSet::new();
    let prof = state.selected_profile.as_str();

    // Collect canonical units from the core draft
    let draft = worksheet_draft(state);
    let collected_units = pubgen_core::translation_units::collect_units(&draft);

    let role_budget = |role: pubgen_core::translation_units::UnitRole| -> Option<usize> {
        match prof {
            "bps_brs" => match role {
                pubgen_core::translation_units::UnitRole::CoverTitle => Some(60),
                pubgen_core::translation_units::UnitRole::NarrativeTitle => Some(80),
                pubgen_core::translation_units::UnitRole::NarrativeBody => Some(280),
                pubgen_core::translation_units::UnitRole::TableTitle => Some(150),
                pubgen_core::translation_units::UnitRole::TableHeader => Some(40),
                pubgen_core::translation_units::UnitRole::TableRowLabel => Some(50),
                pubgen_core::translation_units::UnitRole::TableNote => Some(150),
                pubgen_core::translation_units::UnitRole::ChartTitle => Some(100),
                pubgen_core::translation_units::UnitRole::ChartSeries => Some(35),
                pubgen_core::translation_units::UnitRole::ImageCaption => Some(120),
                _ => Some(100),
            },
            "bps_dda" => match role {
                pubgen_core::translation_units::UnitRole::CoverTitle => Some(100),
                pubgen_core::translation_units::UnitRole::DividerTitle => Some(60),
                pubgen_core::translation_units::UnitRole::TocTitle => Some(40),
                pubgen_core::translation_units::UnitRole::NarrativeTitle => Some(100),
                pubgen_core::translation_units::UnitRole::NarrativeBody => Some(350),
                pubgen_core::translation_units::UnitRole::TableTitle => Some(160),
                pubgen_core::translation_units::UnitRole::TableHeader => Some(40),
                pubgen_core::translation_units::UnitRole::TableRowLabel => Some(50),
                pubgen_core::translation_units::UnitRole::TableNote => Some(150),
                pubgen_core::translation_units::UnitRole::ChartTitle => Some(100),
                pubgen_core::translation_units::UnitRole::ChartSeries => Some(35),
                pubgen_core::translation_units::UnitRole::MapTitle => Some(80),
                pubgen_core::translation_units::UnitRole::ImageCaption => Some(120),
                pubgen_core::translation_units::UnitRole::HeaderFooter => Some(80),
                _ => Some(100),
            },
            "corporate_annual" => match role {
                pubgen_core::translation_units::UnitRole::CoverTitle => Some(80),
                pubgen_core::translation_units::UnitRole::DividerTitle => Some(60),
                pubgen_core::translation_units::UnitRole::NarrativeTitle => Some(90),
                pubgen_core::translation_units::UnitRole::NarrativeBody => Some(400),
                pubgen_core::translation_units::UnitRole::TableTitle => Some(150),
                pubgen_core::translation_units::UnitRole::TableHeader => Some(40),
                pubgen_core::translation_units::UnitRole::TableRowLabel => Some(50),
                pubgen_core::translation_units::UnitRole::TableNote => Some(150),
                pubgen_core::translation_units::UnitRole::ChartTitle => Some(100),
                pubgen_core::translation_units::UnitRole::ChartSeries => Some(40),
                pubgen_core::translation_units::UnitRole::ImageCaption => Some(120),
                _ => Some(100),
            },
            "academic_monograph" => match role {
                pubgen_core::translation_units::UnitRole::CoverTitle => Some(120),
                pubgen_core::translation_units::UnitRole::DividerTitle => Some(60),
                pubgen_core::translation_units::UnitRole::NarrativeTitle => Some(80),
                pubgen_core::translation_units::UnitRole::NarrativeBody => Some(500),
                pubgen_core::translation_units::UnitRole::TableTitle => Some(150),
                pubgen_core::translation_units::UnitRole::TableHeader => Some(40),
                pubgen_core::translation_units::UnitRole::TableRowLabel => Some(50),
                pubgen_core::translation_units::UnitRole::TableNote => Some(150),
                pubgen_core::translation_units::UnitRole::ChartTitle => Some(100),
                pubgen_core::translation_units::UnitRole::ImageCaption => Some(120),
                _ => Some(100),
            },
            _ => match role {
                pubgen_core::translation_units::UnitRole::CoverTitle => Some(80),
                pubgen_core::translation_units::UnitRole::TableTitle => Some(150),
                pubgen_core::translation_units::UnitRole::TableNote => Some(150),
                pubgen_core::translation_units::UnitRole::NarrativeBody => Some(300),
                _ => Some(100),
            },
        }
    };

    if prof == "bps_brs" {
        // 1. Cover Headline
        let headline = if !state.meta_title.trim().is_empty() {
            state.meta_title.clone()
        } else if let Some(cov) = state.cards.iter().find(|c| c.kind == CardKind::Cover) {
            cov.title.clone()
        } else {
            "Perkembangan Nilai Tukar Petani Jawa Barat".to_string()
        };
        seen_texts.insert(headline.clone());
        out.push(SlotItem { name: "cover_headline".into(), budget: Some(60), text: headline });

        // 2. Executive Summary / Ringkasan Eksekutif
        let summary_text = if let Some(u) = collected_units.iter().find(|u| {
            u.role == pubgen_core::translation_units::UnitRole::NarrativeBody
                && (u.card_id.to_lowercase().contains("point") || u.text.contains("NTP"))
        }) {
            u.text.clone()
        } else if let Some(card) = state.cards.iter().find(|c| {
            c.kind == CardKind::Narrative
                && (c.chapter_id.to_lowercase().contains("point")
                    || c.source.to_lowercase().contains("point")
                    || c.title.to_lowercase().contains("ringkasan"))
        }) {
            if let Some(pos) = card.title.find(':') {
                let rest = card.title[pos + 1..].trim();
                if rest.contains("NTP") {
                    rest.to_string()
                } else {
                    "NTP Jawa Barat pada Oktober 2026 sebesar 112,45 atau naik 0,65 persen dibanding bulan sebelumnya.".to_string()
                }
            } else {
                "NTP Jawa Barat pada Oktober 2026 sebesar 112,45 atau naik 0,65 persen dibanding bulan sebelumnya.".to_string()
            }
        } else {
            "NTP Jawa Barat pada Oktober 2026 sebesar 112,45 atau naik 0,65 persen dibanding bulan sebelumnya.".to_string()
        };
        seen_texts.insert(summary_text.clone());
        out.push(SlotItem { name: "ringkasan_eksekutif".into(), budget: Some(280), text: summary_text });

        // 3. Table Footnote / Catatan Kaki Tabel
        let note_text = if let Some(u) = collected_units.iter().find(|u| u.role == pubgen_core::translation_units::UnitRole::TableNote) {
            u.text.clone()
        } else {
            "Sumber: Badan Pusat Statistik Provinsi Jawa Barat, Sensus Pertanian 2026.".to_string()
        };
        seen_texts.insert(note_text.clone());
        out.push(SlotItem { name: "catatan_kaki_tabel".into(), budget: Some(150), text: note_text });

        // 4. All other translation rule units from cards
        for (card_idx, card) in state.cards.iter().enumerate() {
            let card_core_id = if card.chapter_id.is_empty() { format!("card_{}", card_idx + 1) } else { card.chapter_id.clone() };
            let cid = clean_slot_id(&card.chapter_id);
            match card.kind {
                CardKind::Cover => {}
                CardKind::Narrative => {
                    let is_point = card.chapter_id.to_lowercase().contains("point")
                        || card.source.to_lowercase().contains("point")
                        || card.title.to_lowercase().contains("ringkasan");
                    if !is_point {
                        if seen_texts.insert(card.title.clone()) {
                            out.push(SlotItem {
                                name: format!("ulasan_{cid}_judul"),
                                budget: role_budget(pubgen_core::translation_units::UnitRole::NarrativeTitle),
                                text: card.title.clone(),
                            });
                        }
                        let body = collected_units
                            .iter()
                            .find(|u| {
                                (u.card_id == card_core_id || u.card_id == card.chapter_id)
                                    && u.role == pubgen_core::translation_units::UnitRole::NarrativeBody
                            })
                            .map(|u| u.text.clone())
                            .filter(|t| !t.trim().is_empty())
                            .unwrap_or_else(|| card.subtitle.clone());
                        if !body.trim().is_empty() && seen_texts.insert(body.clone()) {
                            out.push(SlotItem {
                                name: format!("ulasan_{cid}_narasi"),
                                budget: role_budget(pubgen_core::translation_units::UnitRole::NarrativeBody),
                                text: body,
                            });
                        }
                    }
                }
                CardKind::Table => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem {
                            name: format!("judul_tabel_{cid}"),
                            budget: role_budget(pubgen_core::translation_units::UnitRole::TableTitle),
                            text: card.title.clone(),
                        });
                    }
                    if let Some(note) = collected_units.iter().find(|u| {
                        (u.card_id == card_core_id || u.card_id == card.chapter_id) && u.role == pubgen_core::translation_units::UnitRole::TableNote
                    }) && seen_texts.insert(note.text.clone())
                    {
                        out.push(SlotItem {
                            name: format!("catatan_kaki_{cid}"),
                            budget: role_budget(pubgen_core::translation_units::UnitRole::TableNote),
                            text: note.text.clone(),
                        });
                    }
                    for (h_idx, h) in collected_units
                        .iter()
                        .filter(|u| {
                            (u.card_id == card_core_id || u.card_id == card.chapter_id)
                                && u.role == pubgen_core::translation_units::UnitRole::TableHeader
                        })
                        .enumerate()
                    {
                        if seen_texts.insert(h.text.clone()) {
                            out.push(SlotItem {
                                name: format!("header_tabel_{cid}_{h_idx}"),
                                budget: role_budget(pubgen_core::translation_units::UnitRole::TableHeader),
                                text: h.text.clone(),
                            });
                        }
                    }
                    for (r_idx, r) in collected_units
                        .iter()
                        .filter(|u| {
                            (u.card_id == card_core_id || u.card_id == card.chapter_id)
                                && u.role == pubgen_core::translation_units::UnitRole::TableRowLabel
                        })
                        .enumerate()
                    {
                        if seen_texts.insert(r.text.clone()) {
                            out.push(SlotItem {
                                name: format!("label_baris_{cid}_{r_idx}"),
                                budget: role_budget(pubgen_core::translation_units::UnitRole::TableRowLabel),
                                text: r.text.clone(),
                            });
                        }
                    }
                }
                CardKind::Chart => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem {
                            name: format!("judul_grafik_{cid}"),
                            budget: role_budget(pubgen_core::translation_units::UnitRole::ChartTitle),
                            text: card.title.clone(),
                        });
                    }
                    for (s_idx, s) in collected_units
                        .iter()
                        .filter(|u| {
                            (u.card_id == card_core_id || u.card_id == card.chapter_id)
                                && u.role == pubgen_core::translation_units::UnitRole::ChartSeries
                        })
                        .enumerate()
                    {
                        if seen_texts.insert(s.text.clone()) {
                            out.push(SlotItem {
                                name: format!("seri_grafik_{cid}_{s_idx}"),
                                budget: role_budget(pubgen_core::translation_units::UnitRole::ChartSeries),
                                text: s.text.clone(),
                            });
                        }
                    }
                }
                CardKind::Image => {
                    let cap = card.settings.get("caption").cloned().unwrap_or_else(|| card.title.clone());
                    if seen_texts.insert(cap.clone()) {
                        out.push(SlotItem {
                            name: format!("keterangan_gambar_{cid}"),
                            budget: role_budget(pubgen_core::translation_units::UnitRole::ImageCaption),
                            text: cap,
                        });
                    }
                }
                _ => {}
            }
        }
    } else if prof == "bps_dda" {
        // DDA (Daerah Dalam Angka) Nomenclature & Structure
        let cover_title = if !state.meta_title.trim().is_empty() { state.meta_title.clone() } else { "KABUPATEN DALAM ANGKA 2026".to_string() };
        seen_texts.insert(cover_title.clone());
        out.push(SlotItem { name: "cover_title".into(), budget: Some(100), text: cover_title });

        if !state.meta_subtitle.trim().is_empty() && seen_texts.insert(state.meta_subtitle.clone()) {
            out.push(SlotItem { name: "cover_title_en".into(), budget: Some(100), text: state.meta_subtitle.clone() });
        }
        if !state.meta_agency.trim().is_empty() && seen_texts.insert(state.meta_agency.clone()) {
            out.push(SlotItem { name: "cover_agency".into(), budget: Some(80), text: state.meta_agency.clone() });
        }

        for (card_idx, card) in state.cards.iter().enumerate() {
            let card_core_id = if card.chapter_id.is_empty() { format!("card_{}", card_idx + 1) } else { card.chapter_id.clone() };
            let cid = clean_slot_id(&card.chapter_id);
            match card.kind {
                CardKind::Cover => {}
                CardKind::Divider => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem {
                            name: format!("pembatas_bab_{cid}"),
                            budget: role_budget(pubgen_core::translation_units::UnitRole::DividerTitle),
                            text: card.title.clone(),
                        });
                    }
                    if !card.title_en.trim().is_empty() && seen_texts.insert(card.title_en.clone()) {
                        out.push(SlotItem {
                            name: format!("pembatas_bab_en_{cid}"),
                            budget: role_budget(pubgen_core::translation_units::UnitRole::DividerTitle),
                            text: card.title_en.clone(),
                        });
                    }
                }
                CardKind::Toc => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem {
                            name: "daftar_isi".into(),
                            budget: role_budget(pubgen_core::translation_units::UnitRole::TocTitle),
                            text: card.title.clone(),
                        });
                    }
                }
                CardKind::Narrative => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem {
                            name: format!("ulasan_bab_{cid}"),
                            budget: role_budget(pubgen_core::translation_units::UnitRole::NarrativeTitle),
                            text: card.title.clone(),
                        });
                    }
                    let body = collected_units
                        .iter()
                        .find(|u| {
                            (u.card_id == card_core_id || u.card_id == card.chapter_id)
                                && u.role == pubgen_core::translation_units::UnitRole::NarrativeBody
                        })
                        .map(|u| u.text.clone())
                        .filter(|t| !t.trim().is_empty())
                        .unwrap_or_else(|| card.subtitle.clone());
                    if !body.trim().is_empty() && seen_texts.insert(body.clone()) {
                        out.push(SlotItem {
                            name: format!("narasi_bab_{cid}"),
                            budget: role_budget(pubgen_core::translation_units::UnitRole::NarrativeBody),
                            text: body,
                        });
                    }
                }
                CardKind::Table => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem {
                            name: format!("judul_tabel_{cid}"),
                            budget: role_budget(pubgen_core::translation_units::UnitRole::TableTitle),
                            text: card.title.clone(),
                        });
                    }
                    let note = collected_units
                        .iter()
                        .find(|u| {
                            (u.card_id == card_core_id || u.card_id == card.chapter_id)
                                && u.role == pubgen_core::translation_units::UnitRole::TableNote
                        })
                        .map(|u| u.text.clone())
                        .unwrap_or_else(|| "Sumber / Source: BPS".to_string());
                    if seen_texts.insert(note.clone()) {
                        out.push(SlotItem {
                            name: format!("sumber_catatan_{cid}"),
                            budget: role_budget(pubgen_core::translation_units::UnitRole::TableNote),
                            text: note,
                        });
                    }
                    for (h_idx, h) in collected_units
                        .iter()
                        .filter(|u| {
                            (u.card_id == card_core_id || u.card_id == card.chapter_id)
                                && u.role == pubgen_core::translation_units::UnitRole::TableHeader
                        })
                        .enumerate()
                    {
                        if seen_texts.insert(h.text.clone()) {
                            out.push(SlotItem {
                                name: format!("header_kolom_{cid}_{h_idx}"),
                                budget: role_budget(pubgen_core::translation_units::UnitRole::TableHeader),
                                text: h.text.clone(),
                            });
                        }
                    }
                    for (r_idx, r) in collected_units
                        .iter()
                        .filter(|u| {
                            (u.card_id == card_core_id || u.card_id == card.chapter_id)
                                && u.role == pubgen_core::translation_units::UnitRole::TableRowLabel
                        })
                        .enumerate()
                    {
                        if seen_texts.insert(r.text.clone()) {
                            out.push(SlotItem {
                                name: format!("label_baris_{cid}_{r_idx}"),
                                budget: role_budget(pubgen_core::translation_units::UnitRole::TableRowLabel),
                                text: r.text.clone(),
                            });
                        }
                    }
                }
                CardKind::Chart => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem {
                            name: format!("judul_grafik_{cid}"),
                            budget: role_budget(pubgen_core::translation_units::UnitRole::ChartTitle),
                            text: card.title.clone(),
                        });
                    }
                    for (s_idx, s) in collected_units
                        .iter()
                        .filter(|u| {
                            (u.card_id == card_core_id || u.card_id == card.chapter_id)
                                && u.role == pubgen_core::translation_units::UnitRole::ChartSeries
                        })
                        .enumerate()
                    {
                        if seen_texts.insert(s.text.clone()) {
                            out.push(SlotItem {
                                name: format!("label_seri_{cid}_{s_idx}"),
                                budget: role_budget(pubgen_core::translation_units::UnitRole::ChartSeries),
                                text: s.text.clone(),
                            });
                        }
                    }
                }
                CardKind::MapChart => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem {
                            name: format!("judul_peta_{cid}"),
                            budget: role_budget(pubgen_core::translation_units::UnitRole::MapTitle),
                            text: card.title.clone(),
                        });
                    }
                }
                CardKind::Image => {
                    let cap = card.settings.get("caption").cloned().unwrap_or_else(|| card.title.clone());
                    if seen_texts.insert(cap.clone()) {
                        out.push(SlotItem {
                            name: format!("keterangan_gambar_{cid}"),
                            budget: role_budget(pubgen_core::translation_units::UnitRole::ImageCaption),
                            text: cap,
                        });
                    }
                }
            }
        }
    } else if prof == "corporate_annual" {
        // Corporate Annual Report Nomenclature
        let title = if !state.meta_title.trim().is_empty() { state.meta_title.clone() } else { "Annual Report 2026".to_string() };
        seen_texts.insert(title.clone());
        out.push(SlotItem { name: "cover_title".into(), budget: Some(80), text: title });

        let agency = if !state.meta_agency.trim().is_empty() { state.meta_agency.clone() } else { "Company Name Inc.".to_string() };
        seen_texts.insert(agency.clone());
        out.push(SlotItem { name: "cover_agency".into(), budget: Some(80), text: agency });

        for card in &state.cards {
            let cid = clean_slot_id(&card.chapter_id);
            match card.kind {
                CardKind::Cover => {}
                CardKind::Divider => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem { name: format!("section_divider_{cid}"), budget: Some(60), text: card.title.clone() });
                    }
                }
                CardKind::Narrative => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem { name: format!("executive_heading_{cid}"), budget: Some(90), text: card.title.clone() });
                    }
                    let body = if !card.subtitle.trim().is_empty() { card.subtitle.clone() } else { card.title.clone() };
                    if seen_texts.insert(body.clone()) {
                        out.push(SlotItem { name: format!("executive_summary_{cid}"), budget: Some(400), text: body });
                    }
                }
                CardKind::Table => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem { name: format!("financial_table_{cid}"), budget: Some(150), text: card.title.clone() });
                    }
                    out.push(SlotItem {
                        name: format!("table_footnote_{cid}"),
                        budget: Some(150),
                        text: "Note: Consolidated financial statements in thousands USD".into(),
                    });
                }
                CardKind::Chart => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem { name: format!("financial_chart_{cid}"), budget: Some(100), text: card.title.clone() });
                    }
                }
                CardKind::Image if seen_texts.insert(card.title.clone()) => {
                    out.push(SlotItem { name: format!("figure_caption_{cid}"), budget: Some(120), text: card.title.clone() });
                }
                _ => {}
            }
        }
    } else if prof == "academic_monograph" {
        // Academic Monograph Nomenclature
        let title = if !state.meta_title.trim().is_empty() { state.meta_title.clone() } else { "Research Monograph".to_string() };
        seen_texts.insert(title.clone());
        out.push(SlotItem { name: "monograph_title".into(), budget: Some(120), text: title });

        let agency = if !state.meta_agency.trim().is_empty() { state.meta_agency.clone() } else { "University Press / Institution".to_string() };
        seen_texts.insert(agency.clone());
        out.push(SlotItem { name: "cover_agency".into(), budget: Some(80), text: agency });

        for card in &state.cards {
            let cid = clean_slot_id(&card.chapter_id);
            match card.kind {
                CardKind::Cover => {}
                CardKind::Divider => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem { name: format!("chapter_divider_{cid}"), budget: Some(60), text: card.title.clone() });
                    }
                }
                CardKind::Narrative => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem { name: format!("chapter_title_{cid}"), budget: Some(80), text: card.title.clone() });
                    }
                    let body = if !card.subtitle.trim().is_empty() { card.subtitle.clone() } else { card.title.clone() };
                    if seen_texts.insert(body.clone()) {
                        out.push(SlotItem { name: format!("narrative_body_{cid}"), budget: Some(500), text: body });
                    }
                }
                CardKind::Table => {
                    if seen_texts.insert(card.title.clone()) {
                        out.push(SlotItem { name: format!("academic_table_{cid}"), budget: Some(150), text: card.title.clone() });
                    }
                }
                CardKind::Chart | CardKind::Image if seen_texts.insert(card.title.clone()) => {
                    out.push(SlotItem { name: format!("figure_caption_{cid}"), budget: Some(100), text: card.title.clone() });
                }
                _ => {}
            }
        }
    } else {
        // Fallback for any other / custom profile
        for unit in &collected_units {
            if seen_texts.insert(unit.text.clone()) {
                let name = format!("{}_{}", unit.role.as_str(), clean_slot_id(&unit.card_id));
                let budget = role_budget(unit.role);
                out.push(SlotItem { name, budget, text: unit.text.clone() });
            }
        }
    }

    // Include any additional uncollected units from collected_units that were missed
    for unit in collected_units {
        if seen_texts.insert(unit.text.clone()) {
            let name = format!("{}_{}", unit.role.as_str(), clean_slot_id(&unit.card_id));
            let budget = role_budget(unit.role);
            out.push(SlotItem { name, budget, text: unit.text });
        }
    }

    out
}

pub fn refresh_detected_slots(state: &mut OrchestratorWorkspaceState) {
    state.slots = detect_translation_rule_units(state);
}

// ============================================================================
// PANEL KANAN: "Profil, Slot & Eksekusi"
// ============================================================================

pub(super) fn render_right_panel(app: &mut DesignApp, ui: &mut Ui, state: &mut OrchestratorWorkspaceState, t: &Tokens, lang: &str) {
    ui.spacing_mut().item_spacing = vec2(6.0, 8.0);

    // Section title
    ui.label(RichText::new(crate::i18n::tr(lang, "Profile & Execution")).font(semibold(12.0)).color(t.text_strong));

    // 1. Profil Publikasi Box
    egui::Frame::NONE
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.field_border))
        .corner_radius(CornerRadius::same(t.radius))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);

            ui.label(RichText::new(crate::i18n::tr(lang, "Publication Profile:")).font(semibold(11.0)).color(t.text_strong));

            // Combo selection
            let current_label = match state.selected_profile.as_str() {
                "bps_brs" => "BPS Berita Resmi Statistik (BRS)",
                "bps_dda" => "BPS Daerah Dalam Angka (DDA)",
                "bps_general_report" => "BPS General Report",
                "corporate_annual" => "Corporate Annual Report",
                "academic_monograph" => "Academic Monograph",
                _ => {
                    if state.selected_profile.contains("brs") {
                        "BPS Berita Resmi Statistik (BRS)"
                    } else {
                        "BPS Daerah Dalam Angka (DDA)"
                    }
                }
            };

            crate::widgets::ComboBox::from_id_salt("profile_select_combo")
                .selected_text(RichText::new(current_label).font(FontId::proportional(11.0)))
                .width(ui.available_width() - 8.0)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(state.selected_profile == "bps_brs", "BPS Berita Resmi Statistik (BRS)").clicked()
                        && state.selected_profile != "bps_brs"
                    {
                        state.selected_profile = "bps_brs".into();
                        refresh_detected_slots(state);
                    }
                    if ui.selectable_label(state.selected_profile == "bps_dda", "BPS Daerah Dalam Angka (DDA)").clicked()
                        && state.selected_profile != "bps_dda"
                    {
                        state.selected_profile = "bps_dda".into();
                        refresh_detected_slots(state);
                    }
                    if ui.selectable_label(state.selected_profile == "bps_general_report", "BPS General Report").clicked()
                        && state.selected_profile != "bps_general_report"
                    {
                        state.selected_profile = "bps_general_report".into();
                        refresh_detected_slots(state);
                    }
                    if ui.selectable_label(state.selected_profile == "corporate_annual", "Corporate Annual Report").clicked()
                        && state.selected_profile != "corporate_annual"
                    {
                        state.selected_profile = "corporate_annual".into();
                        refresh_detected_slots(state);
                    }
                    if ui.selectable_label(state.selected_profile == "academic_monograph", "Academic Monograph").clicked()
                        && state.selected_profile != "academic_monograph"
                    {
                        state.selected_profile = "academic_monograph".into();
                        refresh_detected_slots(state);
                    }
                });

            let profile_margins = match state.selected_profile.as_str() {
                "bps_brs" => "Margins: T:18.0 B:18.0 L:20.0 R:20.0 mm | Spreads: Ya",
                "bps_dda" => "Margins: T:20.2 B:20.0 L:19.0 R:15.0 mm | Spreads: Ya",
                "bps_general_report" => "Margins: T:18.0 B:18.0 L:20.0 R:20.0 mm | Spreads: Ya",
                "corporate_annual" => "Margins: T:25.0 B:25.0 L:20.0 R:20.0 mm | Spreads: Ya",
                "academic_monograph" => "Margins: T:22.0 B:22.0 L:25.0 R:20.0 mm | Spreads: Ya",
                _ => "Margins: T:20.2 B:20.0 L:19.0 R:15.0 mm | Spreads: Ya",
            };
            ui.label(RichText::new(profile_margins).font(FontId::proportional(11.0)).color(t.text_dim));
        });

    // 2. Action Buttons: Translate, Generate & Generate and Publish
    let btn_h = 28.0f32;

    // Translate Worksheet (T7): TM/glossary hits resolve locally, only misses are sent.
    let translate_enabled = crate::dock::pubgen::ai::backend_config_from_prefs(app).is_some() && !state.cards.is_empty();
    if let Some(job) = &state.translate_job {
        ui.ctx().request_repaint();
        let done = job.done;
        let total = job.total;
        let frac = if total > 0 { (done as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
        let pct = (frac * 100.0) as usize;

        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), btn_h), Sense::click());
        let p = ui.painter();

        // Base button background
        p.rect_filled(rect, CornerRadius::same(t.radius), t.panel_darker);

        // Progress fill (at least 8% if total > 0 so progress is immediately visible)
        let fill_w = if total > 0 { (rect.width() * frac).max(rect.width() * 0.08).min(rect.width()) } else { rect.width() * 0.25 };
        let progress_rect = Rect::from_min_size(rect.min, vec2(fill_w, rect.height()));
        p.rect_filled(progress_rect, CornerRadius::same(t.radius), Color32::from_rgb(26, 92, 138));

        // Animated running color / shimmer effect
        let time = ui.input(|i| i.time);
        let cycle = (time * 1.2).fract() as f32;
        let band_w = 70.0f32;
        let band_center_x = rect.min.x - band_w + (rect.width() + band_w * 2.0) * cycle;
        let band_min_x = (band_center_x - band_w * 0.5).clamp(rect.min.x, rect.max.x);
        let band_max_x = (band_center_x + band_w * 0.5).clamp(rect.min.x, rect.max.x);
        if band_max_x > band_min_x {
            let shimmer_rect = Rect::from_min_max(pos2(band_min_x, rect.min.y), pos2(band_max_x, rect.max.y));
            p.rect_filled(shimmer_rect, CornerRadius::same(t.radius), Color32::from_rgba_unmultiplied(255, 255, 255, 40));
        }

        // Outline stroke
        p.rect_stroke(rect, CornerRadius::same(t.radius), Stroke::new(1.0, t.accent), StrokeKind::Inside);

        // Label with done/total and percent
        let label = format!("Menerjemahkan dengan AI… {done}/{total} ({pct}%)");
        let galley = p.layout_no_wrap(label, semibold(11.5), Color32::WHITE);
        let text_pos = pos2(rect.center().x - galley.size().x / 2.0, rect.center().y - galley.size().y / 2.0);
        p.galley(text_pos, galley, Color32::WHITE);

        let resp = resp.on_hover_text(crate::i18n::tr(lang, "Translating with AI… Click to cancel"));
        if resp.clicked() {
            if let Some(job) = &state.translate_job {
                job.cancel();
            }
            state.translate_job = None;
            state.status_message = Some((crate::i18n::tr(lang, "AI translation cancelled").to_string(), false));
        }
    } else {
        let translate_label = crate::i18n::tr(lang, "Translate with AI").to_string();
        let translate_resp = ui
            .add_sized(
                [ui.available_width(), btn_h],
                egui::Button::new(RichText::new(translate_label).font(semibold(11.5)).color(if translate_enabled {
                    t.text_strong
                } else {
                    t.text_dim
                }))
                .fill(t.panel_darker)
                .corner_radius(CornerRadius::same(t.radius)),
            )
            .on_hover_text(crate::i18n::tr(
                lang,
                "Translate the worksheet's titles, headers and notes into English (memory and glossary hits need no request)",
            ));
        if !translate_enabled {
            translate_resp.clone().on_hover_text(crate::i18n::tr(lang, "Configure an AI provider first, and add at least one card"));
        }
        if translate_resp.clicked() {
            let existing = crate::dock::pubgen::with_state(ui.ctx(), |st| count_existing_translations(state, Some(st)));
            if existing > 0 {
                state.show_translate_guard_dialog = true;
            } else {
                start_translate_stage(app, ui.ctx(), state, false);
            }
        }
    }
    // Groq rate limit quota display (mirrors 0.8.4 PubGen header counter)
    if let Some(n) = designcraft_translate::remaining_requests() {
        ui.label(RichText::new(format!("Groq: ~{n} requests left today")).font(FontId::proportional(11.0)).color(t.text_dim));
    }
    // The job itself is polled once per frame in `show`, whichever tab is open.

    // Generate Button (Deep Cyan)
    let is_generating = state.compile_progress.is_some() || state.show_guard_dialog;
    let generate_enabled = !is_generating && !state.cards.is_empty();

    let gen_label = if is_generating {
        format!("⏳ {}", crate::i18n::tr(lang, "Generating..."))
    } else {
        crate::i18n::tr(lang, "Generate Publication").to_string()
    };
    let gen_color = Color32::from_rgb(14, 116, 144);
    let gen_tip = if is_generating {
        crate::i18n::tr(lang, "Penyusunan halaman sedang berjalan...")
    } else if state.cards.is_empty() {
        crate::i18n::tr(lang, "Tambahkan minimal satu kartu konten untuk mengompilasi")
    } else {
        crate::i18n::tr(lang, "Generate Publication")
    };
    let gen_resp = custom_styled_button(
        ui,
        &gen_label,
        super::compile_modals::StyledButtonStyle {
            size: [ui.available_width(), btn_h],
            font_size: 12.0,
            base_color: gen_color,
            text_color: Color32::WHITE,
            enabled: generate_enabled,
        },
        t,
    )
    .on_hover_text(gen_tip);
    if gen_resp.clicked() {
        let doc_has_pages = app.session.doc().map(|d| d.doc.pages().next().is_some()).unwrap_or(false);
        if doc_has_pages {
            state.show_guard_dialog = true;
            state.guard_is_publish = false;
        } else {
            execute_compile(app, ui.ctx(), state, false, lang);
        }
    }

    // Generate & Publish Button (Emerald Green)
    let pub_label = if is_generating {
        format!("⏳ {}", crate::i18n::tr(lang, "Publishing..."))
    } else {
        crate::i18n::tr(lang, "Generate & Publish PDF").to_string()
    };
    let pub_color = Color32::from_rgb(16, 149, 93);
    let pub_tip = if is_generating {
        crate::i18n::tr(lang, "Penyusunan dan penerbitan PDF sedang berjalan...")
    } else if state.cards.is_empty() {
        crate::i18n::tr(lang, "Tambahkan minimal satu kartu konten untuk mengompilasi")
    } else {
        crate::i18n::tr(lang, "Generate & Publish PDF")
    };
    let pub_resp = custom_styled_button(
        ui,
        &pub_label,
        super::compile_modals::StyledButtonStyle {
            size: [ui.available_width(), btn_h],
            font_size: 12.0,
            base_color: pub_color,
            text_color: Color32::WHITE,
            enabled: generate_enabled,
        },
        t,
    )
    .on_hover_text(pub_tip);
    if pub_resp.clicked() {
        let doc_has_pages = app.session.doc().map(|d| d.doc.pages().next().is_some()).unwrap_or(false);
        if doc_has_pages {
            state.show_guard_dialog = true;
            state.guard_is_publish = true;
        } else {
            execute_compile(app, ui.ctx(), state, true, lang);
        }
    }

    ui.separator();

    // 3. Status Mesin Tata Letak
    egui::Frame::NONE
        .fill(t.panel_darker)
        .stroke(Stroke::new(1.0, t.field_border))
        .corner_radius(CornerRadius::same(t.radius))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.label(RichText::new(crate::i18n::tr(lang, "Layout Engine")).font(semibold(11.0)).color(t.text_dim));
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::i18n::tr(lang, "● Integrated (DesignCraft Native OK)")).font(semibold(11.0)).color(t.success));
            });
        });

    ui.separator();

    // 4. Slot Terdeteksi (Slot character budget & fit)
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{} ({})", crate::i18n::tr(lang, "Detected Slots"), state.slots.len())).font(semibold(11.5)).color(t.text_strong),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("⟳").on_hover_text(crate::i18n::tr(lang, "Refresh detected translation rule units")).clicked() {
                refresh_detected_slots(state);
            }
        });
    });

    if state.slots.is_empty() && !state.cards.is_empty() {
        refresh_detected_slots(state);
    }

    ScrollArea::vertical().id_salt("pubgen_right_slots_scroll").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 6.0);

        if state.slots.is_empty() {
            ui.label(
                RichText::new(crate::i18n::tr(lang, "No slots detected yet. Open a .designcraft template first."))
                    .font(FontId::proportional(11.0))
                    .color(t.text_dim),
            );
        } else {
            for (idx, slot) in state.slots.iter().enumerate() {
                ui.push_id((idx, &slot.name), |ui| {
                    egui::Frame::NONE
                        .fill(t.panel_darker)
                        .stroke(Stroke::new(1.0, t.field_border))
                        .corner_radius(CornerRadius::same(t.radius))
                        .inner_margin(Margin::same(6))
                        .show(ui, |ui| {
                            let row_w = ui.available_width();
                            ui.allocate_ui_with_layout(vec2(row_w, 18.0), Layout::left_to_right(Align::Center), |ui| {
                                ui.label(RichText::new(&slot.name).font(semibold(11.0)).color(t.text_strong));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let char_count = slot.text.chars().count();
                                    if let Some(budget) = slot.budget {
                                        let is_ok = char_count <= budget;
                                        ui.label(RichText::new(if is_ok { "● OK" } else { "● Over" }).font(semibold(11.0)).color(if is_ok {
                                            t.success
                                        } else {
                                            t.danger
                                        }));
                                        ui.label(RichText::new(format!("{char_count}/{budget}")).font(FontId::proportional(11.0)).color(t.text_dim));
                                    } else {
                                        ui.label(RichText::new(format!("{char_count} chars")).font(FontId::proportional(11.0)).color(t.text_dim));
                                    }
                                });
                            });

                            let preview: String = slot.text.chars().take(40).collect();
                            ui.label(RichText::new(format!("{preview}…")).font(FontId::proportional(11.0)).color(t.text_dim));
                        });
                });
            }
        }
    });
}
