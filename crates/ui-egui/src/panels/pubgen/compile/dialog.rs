//! New Project dialog UI, Compile card UI, and compile report formatting helpers.

use std::path::{Path, PathBuf};

use egui::{RichText, Ui};
use serde_json::Value;

use super::super::{PubgenState, rebuild_all_tocs};
use super::job::{CompileJob, CompileReport};
use super::project_io::save_project;
use super::{
    BuildSpec, ChapterSpec, CompilePlan, CoverSpec, DocumentSpec, FrontMatterSpec, GenerateSettings, HeaderFooterSpec, OutputSpec, PaginationSpec,
    ProjectManifest, TocSpec, require_writable_parent, resolve_against,
};
use crate::DesignApp;
use crate::theme::Tokens;
use crate::widgets::{FIELD_H, outline_button, section};

pub(crate) const COVER_STYLES: &[&str] = &[
    "Wave Curves",
    "Geometric & Medallion",
    "Folded Origami",
    "Chevron & Medallion",
    "Honeycomb Hexagon",
    "Corporate Headline",
    "Diagonal Arrow",
    "Modern Horizon",
    "Business Report",
    "Urban Angle",
    "Tri-Color Bands",
    "Prism Diamonds",
    "Quarter Stack",
    "BPS Berita Resmi Statistik (BRS)",
    "Azure Facets",
    "Amber Slash",
    "Hex Frame",
    "Orbital Rings",
    "Angled Mosaic",
    "Navy Crown",
];

pub(crate) use super::super::covers::COVER_THEMES;

fn cover_style_label(style: usize) -> String {
    if let Some(name) = super::super::ai_cover::style_name(style) {
        format!("AI {name} (online)")
    } else {
        COVER_STYLES.get(style).copied().unwrap_or("Wave Curves").to_string()
    }
}

pub(super) fn deduce_chapter_title(stem: &str, num: u32) -> String {
    let lower = stem.to_lowercase();
    let bps_standard = [
        "Geografi",
        "Iklim",
        "Pemerintahan",
        "Kependudukan",
        "Sosial",
        "Pertanian",
        "Industri & Energi",
        "Pariwisata",
        "Transportasi & Komunikasi",
        "Keuangan",
        "Pengeluaran Penduduk",
        "Perdagangan",
    ];
    if (1..=12).contains(&num) {
        let idx = (num - 1) as usize;
        if (lower.contains(&format!("bab_0{num}")) || lower.contains(&format!("bab_{num}")) || lower.contains(&format!("bab {num}")))
            && let Some(t) = bps_standard.get(idx)
        {
            return t.to_string();
        }
    }
    stem.replace(['_', '-'], " ").trim().to_string()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NewProjectTab {
    Files,
    Cover,
    TocAndLayout,
}

#[derive(Clone, Debug)]
pub(crate) struct NewProjectDialog {
    pub tab: NewProjectTab,
    pub manifest_save_path: String,
    pub publication_title: String,
    pub bilingual: bool,
    pub output_document: String,
    pub export_pdf: bool,
    pub output_pdf: String,
    pub chapters: Vec<ChapterSpec>,
    pub new_chapter_num: u32,
    pub new_chapter_title: String,
    pub new_chapter_path: String,
    pub front_matter_workbook: String,
    pub cover_source: String,
    pub cover_style: usize,
    pub cover_theme_preset: usize,
    pub cover_include_inside: bool,
    pub cover_include_back: bool,
    pub toc_placement: String,
    pub toc_contents: bool,
    pub toc_tables: bool,
    pub toc_charts: bool,
    pub toc_title_bilingual: bool,
    pub toc_hanging_indent: bool,
    pub pagination_front_format: String,
    pub pagination_body_format: String,
    pub pagination_restart_body: bool,
    pub header_footer_preset: String,
    pub error_message: Option<String>,
}

impl Default for NewProjectDialog {
    fn default() -> Self {
        Self {
            tab: NewProjectTab::Files,
            manifest_save_path: String::new(),
            publication_title: String::new(),
            bilingual: true,
            output_document: String::new(),
            export_pdf: true,
            output_pdf: String::new(),
            chapters: Vec::new(),
            new_chapter_num: 1,
            new_chapter_title: String::new(),
            new_chapter_path: String::new(),
            front_matter_workbook: String::new(),
            cover_source: String::new(),
            cover_style: 11,                                                  // Prism Diamonds
            cover_theme_preset: super::super::covers::THEME_VIBRANT_TRICOLOR, // Vibrant Tri-Color
            cover_include_inside: true,
            cover_include_back: true,
            toc_placement: "afterFrontMatter".into(),
            toc_contents: true,
            toc_tables: true,
            toc_charts: true,
            toc_title_bilingual: true,
            toc_hanging_indent: true,
            pagination_front_format: "lowerRoman".into(),
            pagination_body_format: "arabic".into(),
            pagination_restart_body: true,
            header_footer_preset: "book".into(),
            error_message: None,
        }
    }
}

impl NewProjectDialog {
    pub(crate) fn build_manifest(&self) -> Result<(PathBuf, ProjectManifest), String> {
        let manifest_path_str = self.manifest_save_path.trim();
        if manifest_path_str.is_empty() {
            return Err("Please specify a path to save pubgen_project.json".into());
        }
        let save_path = PathBuf::from(manifest_path_str);
        if save_path.extension().and_then(std::ffi::OsStr::to_str).map(|e| e.to_ascii_lowercase()) != Some("json".into()) {
            return Err(format!("{}: manifest file must have a .json extension", save_path.display()));
        }
        if self.chapters.is_empty() {
            return Err("Please add at least one chapter workbook (.xlsx)".into());
        }
        for (i, ch) in self.chapters.iter().enumerate() {
            if ch.path.trim().is_empty() {
                return Err(format!("Chapter {} has an empty path", i + 1));
            }
        }

        let manifest_dir = save_path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));

        let rel = |raw: &str| relative_to_proj(manifest_dir, raw);

        let title = self.publication_title.trim().to_string();

        let output_doc = if self.output_document.trim().is_empty() { String::new() } else { rel(&self.output_document) };

        let output_pdf = if !self.export_pdf || self.output_pdf.trim().is_empty() { String::new() } else { rel(&self.output_pdf) };

        let chapters =
            self.chapters.iter().map(|c| ChapterSpec { chapter: c.chapter, path: rel(&c.path), title: c.title.trim().to_string() }).collect();

        let mut lists = Vec::new();
        if self.toc_contents {
            lists.push("contents".into());
        }
        if self.toc_tables {
            lists.push("tables".into());
        }
        if self.toc_charts {
            lists.push("charts".into());
        }

        let manifest = ProjectManifest {
            version: 1,
            publication_title: title,
            bilingual: self.bilingual,
            profile: None,
            output: OutputSpec { document: output_doc, pdf: output_pdf },
            document: DocumentSpec::default(),
            cover: CoverSpec {
                source: rel(&self.cover_source),
                style: self.cover_style,
                theme_preset: self.cover_theme_preset,
                include_inside: self.cover_include_inside,
                include_back: self.cover_include_back,
            },
            front_matter: FrontMatterSpec { workbook: rel(&self.front_matter_workbook) },
            chapters,
            pagination: PaginationSpec {
                front_matter_format: self.pagination_front_format.clone(),
                body_format: self.pagination_body_format.clone(),
                restart_at_body: self.pagination_restart_body,
            },
            toc: TocSpec {
                placement: self.toc_placement.clone(),
                lists,
                title_bilingual: self.toc_title_bilingual,
                hanging_indent: self.toc_hanging_indent,
            },
            header_footer: HeaderFooterSpec { preset: self.header_footer_preset.clone(), scope: "body".into() },
            build: BuildSpec { keep_intermediate: true, export_pdf: self.export_pdf },
            profile_data: None,
            generate_settings: None,
            page_plan: Vec::new(),
        };

        Ok((save_path, manifest))
    }

    /// The dialog's own save, used by tests; the UI path writes the version 2 recipe instead.
    #[cfg(test)]
    pub(crate) fn save_manifest(&self) -> Result<PathBuf, String> {
        let (save_path, manifest) = self.build_manifest()?;
        write_manifest(&save_path, &manifest)?;
        Ok(save_path)
    }
}

/// The manifest file, optionally creating its folder and the output folders it names.
pub(super) fn write_manifest(save_path: &Path, manifest: &ProjectManifest) -> Result<(), String> {
    if let Some(parent) = save_path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            std::fs::create_dir_all(parent).map_err(|e| format!("create folder {}: {e}", parent.display()))?;
        }
        for out in [&manifest.output.document, &manifest.output.pdf] {
            if out.trim().is_empty() {
                continue;
            }
            let doc_path = resolve_against(parent, out);
            if let Some(doc_parent) = doc_path.parent()
                && !doc_parent.as_os_str().is_empty()
                && !doc_parent.exists()
            {
                let _ = std::fs::create_dir_all(doc_parent);
            }
        }
    }
    let json_str = serde_json::to_string_pretty(manifest).map_err(|e| format!("serialize manifest: {e}"))?;
    std::fs::write(save_path, json_str).map_err(|e| format!("write {}: {e}", save_path.display()))
}

/// A path as the manifest stores it: relative to the manifest's folder, forward slashes.
pub(super) fn relative_to_proj(dir: &Path, raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    let target = Path::new(s);
    if let Ok(r) = target.strip_prefix(dir) { r.to_string_lossy().replace('\\', "/") } else { s.replace('\\', "/") }
}

/// A new-project dialog that inherits the active profile's language mode: a BPS BRS panel is
/// single-language, so it must not create a bilingual manifest by default.
pub(super) fn new_project_dialog_for(st: &PubgenState) -> NewProjectDialog {
    let default_hf = if let Some(ref hf) = st.active_profile().structure.header_footer_preset { hf.clone() } else { "book".into() };
    NewProjectDialog { bilingual: st.bilingual_output, header_footer_preset: default_hf, ..Default::default() }
}

/// The Publication card at the top of the Pubgen panel.
pub(crate) fn compile_card_ui(app: &mut DesignApp, ui: &mut Ui, st: &mut PubgenState, t: &Tokens) {
    let lang = app.ui.language.clone();
    section(ui, crate::i18n::tr(&lang, "Publication Compiler"), true);

    let remembered = app.session.prefs.pubgen_project_path.trim().to_string();
    ui.horizontal(|ui| {
        let label = ui.label(RichText::new(crate::i18n::tr(&lang, "Manifest:")).size(11.0).color(t.text));
        let width = (ui.available_width() - 110.0).clamp(60.0, 200.0);
        let mut edited = st.compile_manifest_path.clone();
        let resp = ui
            .add_sized(
                [width, FIELD_H],
                egui::TextEdit::singleline(&mut edited).hint_text(if remembered.is_empty() { "pubgen_project.json" } else { &remembered }),
            )
            .labelled_by(label.id);
        if resp.changed() {
            st.compile_manifest_path = edited;
            st.compile_checked.clear();
            st.compile_summary.clear();
        }
        if outline_button(ui, crate::i18n::tr(&lang, "Open…"), 50.0).clicked() {
            let ctx = ui.ctx().clone();
            let _ = app.ask_open("pubgenProject", crate::app::file_dialogs::Bound::App, move |_app, path| {
                super::super::with_state(&ctx, |st| {
                    st.compile_manifest_path = path;
                    st.compile_checked.clear();
                    st.compile_summary.clear();
                });
                Ok(serde_json::Value::Null)
            });
        }
        if outline_button(ui, crate::i18n::tr(&lang, "New…"), 46.0).clicked() {
            st.compile_new_dialog = Some(Box::new(new_project_dialog_for(st)));
        }
        if outline_button(ui, crate::i18n::tr(&lang, "Save"), 44.0)
            .on_hover_text(crate::i18n::tr(
                &lang,
                "Write this publication project to its pubgen_project.json (the panel's language mode, cover style and profile included)",
            ))
            .clicked()
        {
            let _ = save_project(app, &Value::Null);
        }
    });

    let path = if st.compile_manifest_path.trim().is_empty() { remembered } else { st.compile_manifest_path.trim().to_string() };
    if !path.is_empty() && st.compile_checked != path {
        st.compile_summary = match CompilePlan::load(Path::new(&path)) {
            Ok(plan) => plan.summary_line(),
            Err(e) => e,
        };
        st.compile_checked = path.clone();
    }
    if !st.compile_summary.is_empty() {
        ui.add(egui::Label::new(RichText::new(&st.compile_summary).size(10.0).color(t.text_dim)).wrap());
    }

    if path.is_empty() {
        ui.add_space(2.0);
        ui.vertical_centered(|ui| {
            if ui
                .button(RichText::new(crate::i18n::tr(&lang, "Create New Project Manifest…")).size(11.0).color(t.accent))
                .on_hover_text(crate::i18n::tr(&lang, "Open the project builder form to create a new pubgen_project.json"))
                .clicked()
            {
                st.compile_new_dialog = Some(Box::new(new_project_dialog_for(st)));
            }
        });
        ui.add_space(2.0);
    }

    let running = st.compile_job.is_some();
    let has_doc = app.session.active().is_some();
    ui.horizontal(|ui| {
        let compile = ui.add_enabled(!running && !path.is_empty(), egui::Button::new(crate::i18n::tr(&lang, "Compile")));
        if compile.clicked() {
            start_compile(app, &path, st);
        }
        if running
            && ui.button(crate::i18n::tr(&lang, "Cancel")).clicked()
            && let Some(job) = &st.compile_job
        {
            job.cancel();
        }
        if !running
            && has_doc
            && ui
                .button(crate::i18n::tr(&lang, "Rebuild TOC"))
                .on_hover_text(crate::i18n::tr(&lang, "Rebuild all tables of contents in the active document without recompiling chapters"))
                .clicked()
        {
            match rebuild_all_tocs(app, st) {
                Ok(msg) if !msg.is_empty() => st.compile_status = Some((msg, true)),
                Ok(_) => {
                    st.compile_status =
                        Some((crate::i18n::tr(&lang, "No Table of Contents found to rebuild in the active document").to_string(), false))
                }
                Err(e) => st.compile_status = Some((e, false)),
            }
        }
    });

    if let Some(job) = &st.compile_job {
        let (done, total) = job.progress();
        let fraction = if total == 0 { 0.0 } else { done as f32 / total as f32 };
        ui.add(egui::ProgressBar::new(fraction).text(format!("{done} / {total}")));
        if let Some(step) = job.current_step() {
            ui.add(egui::Label::new(RichText::new(step).size(10.0).color(t.text_dim)).wrap());
        }
    }

    if let Some((msg, ok)) = &st.compile_status {
        let color = if *ok { egui::Color32::from_rgb(80, 200, 120) } else { egui::Color32::from_rgb(220, 80, 80) };
        ui.add(egui::Label::new(RichText::new(msg).size(10.5).color(color)).wrap());
    }

    // Shared Cloudflare free-tier remaining (from the Supabase tracker) — shown in
    // the compile/download card as well, per the quota-notification requirement.
    if let Some(n) = st.cover_quota_covers {
        ui.add(egui::Label::new(
            RichText::new(format!("Cloudflare AI: ~{n} covers left today")).font(egui::FontId::proportional(11.0)).color(t.text_dim),
        ));
    }

    // Modal dialog to create a new pubgen_project.json
    compile_new_project_dialog_ui(app, ui, st, t);
}

fn render_new_project_files_tab(app: &mut DesignApp, ui: &mut Ui, dialog: &mut NewProjectDialog, t: &Tokens, lang: &str) {
    ui.label(RichText::new(crate::i18n::tr(lang, "Publication Details:")).strong().size(12.0).color(t.text));
    ui.horizontal(|ui| {
        ui.label(RichText::new("Title:").size(11.0).color(t.text));
        let w = (ui.available_width() - 10.0).max(180.0);
        let resp = ui
            .add_sized([w, FIELD_H], egui::TextEdit::singleline(&mut dialog.publication_title).hint_text("e.g. Kabupaten Karawang Dalam Angka 2026"));
        if resp.changed() && dialog.output_document.is_empty() && !dialog.publication_title.trim().is_empty() {
            let stem: String = dialog.publication_title.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
            dialog.output_document = format!("build/{stem}.designcraft");
            if dialog.export_pdf {
                dialog.output_pdf = format!("build/{stem}.pdf");
            }
        }
    });

    ui.checkbox(&mut dialog.bilingual, crate::i18n::tr(lang, "Bilingual Publication (Indonesian / English)"));

    ui.add_space(4.0);
    ui.label(RichText::new(crate::i18n::tr(lang, "Manifest Save Path:")).strong().size(12.0).color(t.text));
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 75.0).max(120.0);
        ui.add_sized(
            [w, FIELD_H],
            egui::TextEdit::singleline(&mut dialog.manifest_save_path).hint_text("e.g. C:/Projects/Karawang/pubgen_project.json"),
        );
        if outline_button(ui, crate::i18n::tr(lang, "Browse…"), 64.0).clicked() {
            let ctx = ui.ctx().clone();
            let _ = app.ask_save("pubgen_project.json", crate::app::file_dialogs::Bound::App, move |_app, picked| {
                super::super::with_state(&ctx, |st| {
                    if let Some(dialog) = &mut st.compile_new_dialog {
                        dialog.manifest_save_path = picked;
                    }
                });
                Ok(serde_json::Value::Null)
            });
        }
    });
    ui.label(RichText::new("All chapter and output paths will be saved relative to this manifest folder.").size(10.0).color(t.text_dim));

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("Chapters ({})", dialog.chapters.len())).strong().size(12.0).color(t.text));
        if outline_button(ui, crate::i18n::tr(lang, "+ Add Workbook…"), 130.0).clicked() {
            let ctx = ui.ctx().clone();
            let _ = app.ask_open("dataMerge", crate::app::file_dialogs::Bound::App, move |_app, path| {
                super::super::with_state(&ctx, |st| {
                    if let Some(dialog) = &mut st.compile_new_dialog {
                        let p = PathBuf::from(&path);
                        let num = (dialog.chapters.len() + 1) as u32;
                        let stem = p.file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("Chapter");
                        let title = deduce_chapter_title(stem, num);
                        dialog.chapters.push(ChapterSpec { chapter: num, path, title });
                        if dialog.manifest_save_path.is_empty()
                            && let Some(parent) = p.parent()
                        {
                            dialog.manifest_save_path = parent.join("pubgen_project.json").to_string_lossy().to_string();
                        }
                    }
                });
                Ok(serde_json::Value::Null)
            });
        }
    });

    // Manual quick-add row
    ui.horizontal(|ui| {
        ui.label(RichText::new("Quick add:").size(10.5).color(t.text_dim));
        ui.add_sized([35.0, FIELD_H], egui::DragValue::new(&mut dialog.new_chapter_num).prefix("#"));
        ui.add_sized([90.0, FIELD_H], egui::TextEdit::singleline(&mut dialog.new_chapter_title).hint_text("Title"));
        let w = (ui.available_width() - 60.0).max(80.0);
        ui.add_sized([w, FIELD_H], egui::TextEdit::singleline(&mut dialog.new_chapter_path).hint_text("Path to .xlsx"));
        if ui.button(crate::i18n::tr(lang, "Add")).clicked() && !dialog.new_chapter_path.trim().is_empty() {
            let num = dialog.new_chapter_num;
            let title =
                if dialog.new_chapter_title.trim().is_empty() { format!("Chapter {num}") } else { dialog.new_chapter_title.trim().to_string() };
            dialog.chapters.push(ChapterSpec { chapter: num, path: dialog.new_chapter_path.trim().to_string(), title });
            dialog.new_chapter_num = dialog.new_chapter_num.saturating_add(1);
            dialog.new_chapter_title.clear();
            dialog.new_chapter_path.clear();
        }
    });

    if dialog.chapters.is_empty() {
        ui.label(
            RichText::new(crate::i18n::tr(lang, "No chapters added yet. Click '+ Add Workbook…' to select chapter files."))
                .size(10.5)
                .color(t.text_dim),
        );
    } else {
        let mut to_remove = None;
        let mut to_move_up = None;
        let mut to_move_down = None;
        let len = dialog.chapters.len();

        for (idx, ch) in dialog.chapters.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("#{}:", ch.chapter)).strong().color(t.text));
                ui.add_sized([100.0, FIELD_H], egui::TextEdit::singleline(&mut ch.title).hint_text("Title"));
                let w = (ui.available_width() - 85.0).max(80.0);
                ui.add_sized([w, FIELD_H], egui::TextEdit::singleline(&mut ch.path).hint_text("Path"));
                if idx > 0 && ui.button("▲").on_hover_text("Move up").clicked() {
                    to_move_up = Some(idx);
                }
                if idx + 1 < len && ui.button("▼").on_hover_text("Move down").clicked() {
                    to_move_down = Some(idx);
                }
                if ui.button("✕").on_hover_text("Remove").clicked() {
                    to_remove = Some(idx);
                }
            });
        }

        if let Some(idx) = to_remove {
            dialog.chapters.remove(idx);
            for (i, c) in dialog.chapters.iter_mut().enumerate() {
                c.chapter = (i + 1) as u32;
            }
        }
        if let Some(idx) = to_move_up {
            dialog.chapters.swap(idx, idx - 1);
            for (i, c) in dialog.chapters.iter_mut().enumerate() {
                c.chapter = (i + 1) as u32;
            }
        }
        if let Some(idx) = to_move_down {
            dialog.chapters.swap(idx, idx + 1);
            for (i, c) in dialog.chapters.iter_mut().enumerate() {
                c.chapter = (i + 1) as u32;
            }
        }
    }

    ui.add_space(6.0);
    ui.label(RichText::new(crate::i18n::tr(lang, "Front Matter Workbook (Optional):")).strong().size(11.5).color(t.text));
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 75.0).max(120.0);
        ui.add_sized([w, FIELD_H], egui::TextEdit::singleline(&mut dialog.front_matter_workbook).hint_text("e.g. workbooks/00_Front_Matter.xlsx"));
        if outline_button(ui, crate::i18n::tr(lang, "Browse…"), 64.0).clicked() {
            let ctx = ui.ctx().clone();
            let _ = app.ask_open("dataMerge", crate::app::file_dialogs::Bound::App, move |_app, path| {
                super::super::with_state(&ctx, |st| {
                    if let Some(dialog) = &mut st.compile_new_dialog {
                        dialog.front_matter_workbook = path;
                    }
                });
                Ok(serde_json::Value::Null)
            });
        }
    });
    ui.label(
        RichText::new("If empty, leading narrative rows (G/Note/Ulasan) of Chapter 1 are emitted as front matter.").size(10.0).color(t.text_dim),
    );

    ui.add_space(6.0);
    ui.label(RichText::new(crate::i18n::tr(lang, "Output Files:")).strong().size(11.5).color(t.text));
    ui.horizontal(|ui| {
        ui.label(RichText::new("Document:").size(11.0).color(t.text));
        let w = (ui.available_width() - 10.0).max(140.0);
        ui.add_sized([w, FIELD_H], egui::TextEdit::singleline(&mut dialog.output_document).hint_text("Optional (default: beside manifest)"));
    });
    ui.checkbox(&mut dialog.export_pdf, crate::i18n::tr(lang, "Export PDF alongside document"));
    if dialog.export_pdf {
        ui.horizontal(|ui| {
            ui.label(RichText::new("PDF Path:").size(11.0).color(t.text));
            let w = (ui.available_width() - 10.0).max(140.0);
            ui.add_sized([w, FIELD_H], egui::TextEdit::singleline(&mut dialog.output_pdf).hint_text("Optional (default: beside document)"));
        });
    }
}

fn render_new_project_cover_tab(app: &mut DesignApp, ui: &mut Ui, dialog: &mut NewProjectDialog, t: &Tokens, lang: &str) {
    ui.label(RichText::new(crate::i18n::tr(lang, "Cover Template & Theme:")).strong().size(12.0).color(t.text));

    // Cover Style
    ui.horizontal(|ui| {
        ui.label(RichText::new("Cover style:").size(11.0).color(t.text));
        let cur_name = cover_style_label(dialog.cover_style);
        let combo_w = (ui.available_width() - 10.0).clamp(120.0, 240.0);
        let prev_style = dialog.cover_style;
        crate::widgets::ComboBox::from_id_salt("new_proj_cover_style").selected_text(cur_name).width(combo_w).show_ui(ui, |ui| {
            for (idx, name) in COVER_STYLES.iter().enumerate() {
                if idx == 13 && !super::super::addons::is_addon_installed("bps_brs") {
                    continue;
                }
                ui.selectable_value(&mut dialog.cover_style, idx, *name);
            }
            ui.separator();
            for (sid, name) in super::super::ai_cover::all_ai_preset_entries() {
                ui.selectable_value(&mut dialog.cover_style, sid, format!("AI {name} (online)"));
            }
        });
        if dialog.cover_style != prev_style {
            dialog.cover_theme_preset = super::super::covers::default_theme_for_cover_style(dialog.cover_style);
        }
    });

    // Cover Theme
    ui.horizontal(|ui| {
        ui.label(RichText::new("Color theme:").size(11.0).color(t.text));
        let themes = super::super::covers::all_cover_theme_labels();
        let cur_theme = themes.get(dialog.cover_theme_preset).map(String::as_str).unwrap_or(COVER_THEMES[0]);
        let combo_w = (ui.available_width() - 10.0).clamp(120.0, 240.0);
        crate::widgets::ComboBox::from_id_salt("new_proj_cover_theme").selected_text(cur_theme).width(combo_w).show_ui(ui, |ui| {
            for (idx, name) in themes.iter().enumerate() {
                ui.selectable_value(&mut dialog.cover_theme_preset, idx, name);
            }
        });
    });

    ui.add_space(4.0);
    ui.checkbox(&mut dialog.cover_include_inside, crate::i18n::tr(lang, "Include Inside Cover (Halaman Judul)"));
    ui.checkbox(&mut dialog.cover_include_back, crate::i18n::tr(lang, "Include Back Cover"));

    ui.add_space(6.0);
    ui.label(RichText::new(crate::i18n::tr(lang, "Cover Source Workbook (Optional):")).strong().size(11.5).color(t.text));
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 75.0).max(120.0);
        ui.add_sized([w, FIELD_H], egui::TextEdit::singleline(&mut dialog.cover_source).hint_text("e.g. workbooks/BAB_01_2025.xlsx"));
        if outline_button(ui, crate::i18n::tr(lang, "Browse…"), 64.0).clicked() {
            let ctx = ui.ctx().clone();
            let _ = app.ask_open("dataMerge", crate::app::file_dialogs::Bound::App, move |_app, path| {
                super::super::with_state(&ctx, |st| {
                    if let Some(dialog) = &mut st.compile_new_dialog {
                        dialog.cover_source = path;
                    }
                });
                Ok(serde_json::Value::Null)
            });
        }
    });
    ui.label(
        RichText::new("Workbook carrying the COVER sheet. If empty, the first chapter workbook with a COVER sheet supplies values.")
            .size(10.0)
            .color(t.text_dim),
    );
}

fn render_new_project_toc_tab(ui: &mut Ui, dialog: &mut NewProjectDialog, t: &Tokens, lang: &str) {
    ui.label(RichText::new(crate::i18n::tr(lang, "Table of Contents Lists:")).strong().size(12.0).color(t.text));
    ui.checkbox(&mut dialog.toc_contents, crate::i18n::tr(lang, "Daftar Isi (Contents — Chapters & Narratives)"));
    ui.checkbox(&mut dialog.toc_tables, crate::i18n::tr(lang, "Daftar Tabel (List of Tables)"));
    ui.checkbox(&mut dialog.toc_charts, crate::i18n::tr(lang, "Daftar Grafik (List of Charts)"));

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Placement:").size(11.0).color(t.text));
        ui.radio_value(&mut dialog.toc_placement, "afterFrontMatter".into(), crate::i18n::tr(lang, "After Front Matter"));
        ui.radio_value(&mut dialog.toc_placement, "end".into(), crate::i18n::tr(lang, "At End of Document"));
    });

    ui.checkbox(&mut dialog.toc_title_bilingual, crate::i18n::tr(lang, "Bilingual TOC Titles (e.g. Daftar Isi / Contents)"));
    ui.checkbox(&mut dialog.toc_hanging_indent, crate::i18n::tr(lang, "Indent wrapped TOC entries (hanging indent)"));

    ui.separator();
    ui.label(RichText::new(crate::i18n::tr(lang, "Page Numbering & Sections:")).strong().size(12.0).color(t.text));

    const NUMBERING_STYLES: &[(&str, &str)] = &[
        ("lowerRoman", "Lower Roman (i, ii, iii)"),
        ("arabic", "Arabic (1, 2, 3)"),
        ("upperRoman", "Upper Roman (I, II, III)"),
        ("lowerLetters", "Lower Letters (a, b, c)"),
        ("upperLetters", "Upper Letters (A, B, C)"),
    ];

    ui.horizontal(|ui| {
        ui.label(RichText::new("Front matter format:").size(11.0).color(t.text));
        let cur = NUMBERING_STYLES.iter().find(|(k, _)| *k == dialog.pagination_front_format).map(|(_, l)| *l).unwrap_or("Lower Roman");
        crate::widgets::ComboBox::from_id_salt("new_proj_fm_fmt").selected_text(cur).width(160.0).show_ui(ui, |ui| {
            for (val, label) in NUMBERING_STYLES {
                ui.selectable_value(&mut dialog.pagination_front_format, (*val).into(), *label);
            }
        });
    });

    ui.horizontal(|ui| {
        ui.label(RichText::new("Body format:").size(11.0).color(t.text));
        let cur = NUMBERING_STYLES.iter().find(|(k, _)| *k == dialog.pagination_body_format).map(|(_, l)| *l).unwrap_or("Arabic");
        crate::widgets::ComboBox::from_id_salt("new_proj_body_fmt").selected_text(cur).width(160.0).show_ui(ui, |ui| {
            for (val, label) in NUMBERING_STYLES {
                ui.selectable_value(&mut dialog.pagination_body_format, (*val).into(), *label);
            }
        });
    });

    ui.checkbox(&mut dialog.pagination_restart_body, crate::i18n::tr(lang, "Restart numbering at arabic 1 on Chapter 1"));

    ui.separator();
    ui.label(RichText::new(crate::i18n::tr(lang, "Running Headers & Footers:")).strong().size(12.0).color(t.text));
    ui.horizontal(|ui| {
        ui.label(RichText::new("Preset:").size(11.0).color(t.text));
        let mut presets = vec!["hf-dda", "book", "standard", "minimal", "hf-bps-general"];
        if super::super::addons::is_addon_installed("bps_brs") {
            presets.insert(4, "hf-brs");
        }
        crate::widgets::ComboBox::from_id_salt("new_proj_hf_preset").selected_text(&dialog.header_footer_preset).width(120.0).show_ui(ui, |ui| {
            for p in presets {
                ui.selectable_value(&mut dialog.header_footer_preset, p.into(), p);
            }
        });
    });
    ui.label(
        RichText::new("Running headers propagate each chapter's title across its body pages and skip covers/front matter.")
            .size(10.0)
            .color(t.text_dim),
    );
}

pub(crate) fn compile_new_project_dialog_ui(app: &mut DesignApp, ui: &mut Ui, st: &mut PubgenState, t: &Tokens) {
    let Some(mut dialog) = st.compile_new_dialog.take() else { return };
    let mut open = true;
    let mut close = false;
    let mut save_and_compile = false;
    let mut save_and_open = false;

    let lang = app.ui.language.clone();

    let mut close_btn = false;
    super::super::dialogs::dialog_window(
        ui.ctx(),
        crate::i18n::tr(&lang, "New Publication Project (pubgen_project.json)"),
        crate::i18n::is_rtl(&lang),
        true,
        &mut open,
        580.0,
        |ui| {
            // Tabs
            ui.horizontal(|ui| {
                ui.selectable_value(&mut dialog.tab, NewProjectTab::Files, crate::i18n::tr(&lang, "1. Files & Chapters"));
                ui.selectable_value(&mut dialog.tab, NewProjectTab::Cover, crate::i18n::tr(&lang, "2. Cover Style"));
                ui.selectable_value(&mut dialog.tab, NewProjectTab::TocAndLayout, crate::i18n::tr(&lang, "3. TOC & Layout"));
            });
            ui.separator();

            egui::ScrollArea::vertical().max_height(480.0).show(ui, |ui| match dialog.tab {
                NewProjectTab::Files => render_new_project_files_tab(app, ui, &mut dialog, t, &lang),
                NewProjectTab::Cover => render_new_project_cover_tab(app, ui, &mut dialog, t, &lang),
                NewProjectTab::TocAndLayout => render_new_project_toc_tab(ui, &mut dialog, t, &lang),
            });

            ui.separator();
            if let Some(err) = &dialog.error_message {
                ui.label(RichText::new(err).size(11.0).color(egui::Color32::from_rgb(220, 80, 80)));
            }

            ui.horizontal(|ui| {
                if ui.button(crate::i18n::tr(&lang, "Cancel")).clicked() {
                    close_btn = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(RichText::new(crate::i18n::tr(&lang, "Save & Compile Now")).color(t.accent)).clicked() {
                        save_and_compile = true;
                    }
                    if ui.button(crate::i18n::tr(&lang, "Save Project Manifest")).clicked() {
                        save_and_open = true;
                    }
                });
            });
        },
    );
    if close_btn {
        close = true;
    }

    if save_and_open || save_and_compile {
        let glossary = app.session.prefs.pubgen_glossary_path.clone();
        let saved = dialog.build_manifest().and_then(|(saved_path, mut manifest)| {
            manifest.version = 2;
            manifest.profile_data = Some(st.active_profile());
            manifest.generate_settings = Some(GenerateSettings::from_state(st, &glossary));
            write_manifest(&saved_path, &manifest).map(|()| saved_path)
        });
        match saved {
            Ok(saved_path) => {
                let path_str = saved_path.to_string_lossy().to_string();
                st.compile_manifest_path = path_str.clone();
                st.compile_checked.clear();
                st.compile_summary.clear();
                st.bilingual_output = dialog.bilingual;
                let _ = remember_manifest(app, &path_str);
                if save_and_compile {
                    start_compile(app, &path_str, st);
                } else {
                    st.compile_status = Some(("Project manifest saved. Ready to compile.".into(), true));
                }
                close = true;
            }
            Err(e) => {
                dialog.error_message = Some(e);
            }
        }
    }

    if open && !close {
        st.compile_new_dialog = Some(dialog);
    }
}

pub(super) fn start_compile(app: &mut DesignApp, path: &str, st: &mut PubgenState) {
    match CompilePlan::load(Path::new(path)) {
        Ok(plan) => {
            let summary = plan.summary_line();
            if let Err(e) = ensure_output_not_open(app, &plan).and_then(|()| remember_manifest(app, path)) {
                st.compile_status = Some((e, false));
                return;
            }
            st.compile_manifest_path = path.to_string();
            st.compile_checked = path.to_string();
            st.compile_summary = summary;
            st.bilingual_output = plan.manifest.bilingual;
            st.compile_status = Some(("Compiling...".into(), true));
            st.compile_job = Some(Box::new(CompileJob::new(plan)));
        }
        Err(e) => st.compile_status = Some((e, false)),
    }
}

pub(super) fn pdf_override(plan: &CompilePlan, path: &str) -> Result<PathBuf, String> {
    let resolved = resolve_against(plan.dir(), path);
    if resolved.extension().and_then(std::ffi::OsStr::to_str).is_none() {
        return Err(format!("pdf: {} needs a .pdf extension", resolved.display()));
    }
    require_writable_parent(&resolved, "pdf")?;
    Ok(resolved)
}

pub(super) fn remember_manifest(app: &mut DesignApp, path: &str) -> Result<(), String> {
    let stored = std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path)).to_string_lossy().to_string();
    app.run("prefs.set", serde_json::json!({"pubgenProjectPath": stored})).map(|_| ()).map_err(|e| format!("prefs: {e}"))
}

/// Refuse to build over a document that is open in another tab: saving would replace the file on
/// disk while the open copy keeps editing the old state.
pub(super) fn ensure_output_not_open(app: &DesignApp, plan: &CompilePlan) -> Result<(), String> {
    let output = canonical_or(&plan.output_document);
    if app.session.documents().iter().filter_map(|d| d.path.as_deref()).any(|p| canonical_or(Path::new(p)) == output) {
        return Err(format!(
            "{} is open in a tab; close it before compiling so the build cannot overwrite unsaved edits",
            plan.output_document.display()
        ));
    }
    Ok(())
}

pub(super) fn canonical_or(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

pub(super) fn report_json(report: &CompileReport) -> Value {
    serde_json::json!({
        "document": report.document,
        "pdf": report.pdf,
        "pages": report.pages,
        "chapters": report
            .chapters
            .iter()
            .map(|c| serde_json::json!({
                "chapter": c.chapter,
                "workbook": c.workbook,
                "pages": c.pages,
                "tables": c.tables,
                "charts": c.charts,
            }))
            .collect::<Vec<_>>(),
        "warnings": report.warnings,
        "elapsedMs": report.elapsed_ms,
    })
}

pub(super) fn format_report(report: &CompileReport) -> String {
    let mut line = format!(
        "Compiled {} page(s) from {} chapter(s) into {} in {:.1}s",
        report.pages,
        report.chapters.len(),
        report.document,
        report.elapsed_ms as f64 / 1000.0
    );
    if let Some(pdf) = &report.pdf {
        line.push_str(&format!(" — PDF {pdf}"));
    }
    if !report.warnings.is_empty() {
        line.push_str(&format!(". Warnings: {}", report.warnings.join("; ")));
    }
    line
}
