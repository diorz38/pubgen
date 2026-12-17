use pubgen_core::addon_authoring::{
    AddonCheckReport, AddonKind, AddonPackReport, ScaffoldOptions, check_addon, default_publication_blueprint, pack_addon, scaffold_addon,
    write_starter_cover_template, write_starter_divider_template, write_starter_inside_cover_template,
};
use pubgen_core::addons::{
    ADDON_SCHEMA_VERSION, AddonAiCoverPreset, AddonBlueprint, AddonManifest, AddonProfileExtensions, AddonThemePreset, AiAuthType,
    AiProviderKind, AiProviderPreset, AiProvidersFile, BlueprintCardSpec, HeaderFooterSpec, PageNumberingSpec, ParagraphLayoutSpec, SlotSpec,
    load_addon_dir,
};
use pubgen_core::profiles::{ProfileSector, PubgenProfile};
use pubgen_core::workspace::{GlossaryEntry, Language};
use regex::Regex;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MakerTab {
    #[default]
    PackageInfo,
    PageStructure,
    TemplatesAssets,
    ContentGlossary,
    PreviewExport,
}

impl MakerTab {
    pub fn label(self) -> &'static str {
        match self {
            Self::PackageInfo => "1. Package Info",
            Self::PageStructure => "2. Page & Structure",
            Self::TemplatesAssets => "3. Templates & Themes",
            Self::ContentGlossary => "4. Content & Glossary",
            Self::PreviewExport => "5. Preview & Export",
        }
    }
}

#[derive(Clone, Debug)]
pub struct RenderedPageFrame {
    pub page_num: usize,
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct PreviewBuildResult {
    pub report: pubgen_core::CompileReport,
    pub pdf_path: Option<PathBuf>,
    pub pages: Vec<RenderedPageFrame>,
    pub language: Language,
}

pub struct AddonDraft {
    pub work_dir: Option<PathBuf>,
    pub kind: AddonKind,
    pub manifest: AddonManifest,
    pub has_profile: bool,
    pub profile: PubgenProfile,
    pub extensions: AddonProfileExtensions,
    pub blueprint: AddonBlueprint,
    pub blank_markers_csv: String,
    pub source_labels_csv: String,
    pub note_labels_csv: String,
    pub routing_cover_csv: String,
    pub routing_divider_csv: String,
    pub routing_narrative_csv: String,
    pub routing_table_csv: String,
    pub routing_chart_csv: String,
    pub routing_graphic_csv: String,
    pub themes: Vec<AddonThemePreset>,
    pub glossary_entries: Vec<GlossaryEntry>,
    pub ai_providers: Vec<AiProviderPreset>,
    pub ai_cover_presets: Vec<AddonAiCoverPreset>,
    pub cover_templates: Vec<(String, PathBuf)>,
    pub divider_templates: Vec<(String, PathBuf)>,
    pub front_templates: Vec<(String, PathBuf)>,
    pub map_files: Vec<(String, PathBuf, usize)>,
    pub slot_map: BTreeMap<String, String>,
    pub test_sheet_name: String,
    pub preview_language: Language,
    pub custom_sample_path: Option<PathBuf>,
    pub market_base_url: String,
    pub check_report: Option<AddonCheckReport>,
    pub preview_result: Option<PreviewBuildResult>,
    pub pack_report: Option<AddonPackReport>,
    pub registry_json_buf: String,
    pub current_page_idx: usize,
    pub page_textures: Vec<egui::TextureHandle>,
    pub show_new_modal: bool,
    pub new_kind: AddonKind,
    pub new_id: String,
    pub new_name: String,
    pub new_author: String,
    pub active_tab: MakerTab,
    pub status_message: String,
    pub last_error: Option<String>,
    pub dirty: bool,
    pub was_editing_in_dc: bool,
}

impl Default for AddonDraft {
    fn default() -> Self {
        let mut profile = PubgenProfile {
            id: "instansi_laporan".into(),
            name: "Laporan Instansi".into(),
            description: "Custom publication profile built inside PubGen Studio.".into(),
            sector: ProfileSector::Custom,
            ..Default::default()
        };
        profile.geometry.page_size = "A4".into();
        profile.geometry.facing_pages = true;
        profile.table_styling.horizontal_rules_only = true;
        profile.table_styling.alternating_row_fills = false;
        profile.table_styling.default_theme_palette = "corporate_navy".into();
        profile.typography.heading_font = "Lato".into();
        profile.typography.body_font = "Lato".into();
        profile.typography.title_font = "Lato".into();

        let manifest = AddonManifest {
            schema_version: ADDON_SCHEMA_VERSION,
            id: profile.id.clone(),
            name: profile.name.clone(),
            version: "1.0.0".into(),
            min_pgs_version: Some("0.11.0".into()),
            description: profile.description.clone(),
            author: Some("Author".into()),
            note: "Custom Publication add-on".into(),
            provides: vec!["Publication".into()],
            profile: Some("profile.json".into()),
            templates_dir: Some("templates".into()),
            themes: Some("themes.json".into()),
            glossary: Some("glossary.json".into()),
            thumbs_dir: Some("previews".into()),
            maps_dir: None,
            ai_providers: None,
            ai_cover_presets: None,
            samples_dir: None,
            blueprint: Some("blueprint.json".into()),
        };

        let extensions = AddonProfileExtensions {
            header_footer: Some(HeaderFooterSpec {
                style: "custom".into(),
                double_sided: true,
                header_single: "{title}".into(),
                header_left: "{title}".into(),
                header_right: "{title_en}".into(),
                footer_single: "{page}".into(),
                footer_left: "{title}".into(),
                footer_right: "{year} | {page}".into(),
                header_rule: true,
                footer_rule: true,
                top_accent_bar: false,
                font_family: Some("Lato".into()),
                font_size_pt: Some(8.5),
                folio_outside_inner_margin: false,
                blank_before_markers: vec!["Bab 1".into(), "Pendahuluan".into()],
            }),
            page_numbering: Some(PageNumberingSpec {
                front_matter_style: Some("lowerRoman".into()),
                front_matter_start: Some(1),
                body_style: Some("arabic".into()),
                body_start: Some(1),
                section_marker_template: None,
                exclude_back_cover: true,
            }),
            paragraph_layout: Some(ParagraphLayoutSpec {
                columns: 1,
                bilingual_paired_columns: true,
                heading_font: Some("Lato".into()),
                heading_size_pt: Some(16.0),
                body_font: Some("Lato".into()),
                body_size_pt: Some(10.0),
                table_font_size_pt: Some(8.5),
                table_gap_below_title_pt: Some(6.0),
                space_after_pt: Some(4.0),
                tight_wrap_images: true,
                anchor_signature: false,
            }),
            slots: vec![
                SlotSpec { name: "title".into(), budget: Some(120), required: true },
                SlotSpec { name: "agency".into(), budget: Some(80), required: true },
                SlotSpec { name: "year".into(), budget: Some(16), required: true },
                SlotSpec { name: "hero".into(), budget: None, required: false },
                SlotSpec { name: "logo".into(), budget: None, required: false },
            ],
        };

        let themes = vec![AddonThemePreset {
            name: "Corporate Navy".into(),
            primary: "#003B73".into(),
            accent: "#F59E0B".into(),
            dark: "#0F172A".into(),
        }];

        let mut draft = Self {
            work_dir: None,
            kind: AddonKind::Publication,
            manifest,
            has_profile: true,
            profile,
            extensions,
            blueprint: default_publication_blueprint(),
            blank_markers_csv: "Bab 1, Pendahuluan".into(),
            source_labels_csv: String::new(),
            note_labels_csv: String::new(),
            routing_cover_csv: String::new(),
            routing_divider_csv: String::new(),
            routing_narrative_csv: String::new(),
            routing_table_csv: String::new(),
            routing_chart_csv: String::new(),
            routing_graphic_csv: String::new(),
            themes,
            glossary_entries: vec![GlossaryEntry { source: "Penduduk".into(), target: "Population".into() }],
            ai_providers: Vec::new(),
            ai_cover_presets: Vec::new(),
            cover_templates: Vec::new(),
            divider_templates: Vec::new(),
            front_templates: Vec::new(),
            map_files: Vec::new(),
            slot_map: BTreeMap::new(),
            test_sheet_name: "1.1.1".into(),
            preview_language: Language::IdEn,
            custom_sample_path: None,
            market_base_url: "https://raw.githubusercontent.com/storytold/pgs-addons-market/main".into(),
            check_report: None,
            preview_result: None,
            pack_report: None,
            registry_json_buf: String::new(),
            current_page_idx: 0,
            page_textures: Vec::new(),
            show_new_modal: false,
            new_kind: AddonKind::Publication,
            new_id: "instansi_laporan".into(),
            new_name: "Laporan Instansi".into(),
            new_author: "Author".into(),
            active_tab: MakerTab::PackageInfo,
            status_message: "Unsaved draft — use New Add-on or Open Folder to save and compile.".into(),
            last_error: None,
            dirty: false,
            was_editing_in_dc: false,
        };
        draft.sync_csv_fields_from_structs();
        draft
    }
}

impl AddonDraft {
    pub fn sync_csv_fields_from_structs(&mut self) {
        self.blank_markers_csv = self.extensions.header_footer.as_ref().map(|h| h.blank_before_markers.join(", ")).unwrap_or_default();
        self.source_labels_csv = self.profile.nomenclature.source_labels.join(", ");
        self.note_labels_csv = self.profile.nomenclature.note_labels.join(", ");
        self.routing_cover_csv = self.profile.sheet_routing.cover_patterns.join(", ");
        self.routing_divider_csv = self.profile.sheet_routing.divider_patterns.join(", ");
        self.routing_narrative_csv = self.profile.sheet_routing.narrative_patterns.join(", ");
        self.routing_table_csv = self.profile.sheet_routing.table_patterns.join(", ");
        self.routing_chart_csv = self.profile.sheet_routing.chart_patterns.join(", ");
        self.routing_graphic_csv = self.profile.sheet_routing.graphic_patterns.join(", ");
    }

    pub fn sync_structs_from_csv_fields(&mut self) {
        if let Some(ref mut hf) = self.extensions.header_footer {
            hf.blank_before_markers = split_csv(&self.blank_markers_csv);
        }
        self.profile.nomenclature.source_labels = split_csv(&self.source_labels_csv);
        self.profile.nomenclature.note_labels = split_csv(&self.note_labels_csv);
        self.profile.sheet_routing.cover_patterns = split_csv(&self.routing_cover_csv);
        self.profile.sheet_routing.divider_patterns = split_csv(&self.routing_divider_csv);
        self.profile.sheet_routing.narrative_patterns = split_csv(&self.routing_narrative_csv);
        self.profile.sheet_routing.table_patterns = split_csv(&self.routing_table_csv);
        self.profile.sheet_routing.chart_patterns = split_csv(&self.routing_chart_csv);
        self.profile.sheet_routing.graphic_patterns = split_csv(&self.routing_graphic_csv);
        self.profile.id = self.manifest.id.clone();
        self.profile.name = self.manifest.name.clone();
        self.profile.description = self.manifest.description.clone();
    }

    pub fn scaffold_into_dir(&mut self, parent_dir: &Path, kind: AddonKind, id: &str, name: &str, author: &str) {
        self.last_error = None;
        let opts = ScaffoldOptions {
            id: id.trim().to_string(),
            name: name.trim().to_string(),
            author: author.trim().to_string(),
            note: format!("Custom {} add-on", kind.label()),
            description: format!("{} add-on built inside PubGen Studio.", kind.label()),
            kind,
            out_dir: parent_dir.to_path_buf(),
        };
        match scaffold_addon(&opts) {
            Ok(dir) => {
                self.load_from_dir(&dir);
                self.status_message = format!("Scaffolded `{}` at {}", kind.label(), dir.display());
            }
            Err(err) => {
                self.last_error = Some(err);
            }
        }
    }

    pub fn load_from_dir(&mut self, dir: &Path) {
        self.last_error = None;
        match load_addon_dir(dir, true) {
            Ok(installed) => {
                self.work_dir = Some(dir.to_path_buf());
                self.manifest = installed.manifest.clone();
                self.kind = infer_kind(&self.manifest);
                self.has_profile = installed.profile.is_some();
                self.profile = installed.profile.clone().unwrap_or_default();
                self.extensions = installed.extensions.clone();
                self.blueprint = installed.blueprint.clone().unwrap_or_else(|| {
                    if self.has_profile { default_publication_blueprint() } else { AddonBlueprint::default() }
                });
                if self.extensions.header_footer.is_none() && self.has_profile {
                    self.extensions.header_footer = Some(HeaderFooterSpec::default());
                }
                if self.extensions.page_numbering.is_none() && self.has_profile {
                    self.extensions.page_numbering = Some(PageNumberingSpec::default());
                }
                if self.extensions.paragraph_layout.is_none() && self.has_profile {
                    self.extensions.paragraph_layout = Some(ParagraphLayoutSpec::default());
                }
                self.themes = installed.themes.clone();
                self.ai_providers = installed.ai_providers.clone();
                self.ai_cover_presets = installed.ai_cover_presets.clone();
                self.cover_templates = installed.list_cover_templates();
                self.divider_templates = installed.list_divider_templates();
                self.front_templates = installed.list_front_matter_templates();
                self.glossary_entries = installed.glossary_path().and_then(|p| read_glossary_file(&p)).unwrap_or_default();
                self.map_files = collect_map_files(installed.maps_dir_path().as_deref());
                self.slot_map = load_slot_map(&dir.join("templates/slot_map.json"));
                self.sync_csv_fields_from_structs();
                self.check_report = check_addon(dir).ok();
                self.preview_result = None;
                self.page_textures.clear();
                self.pack_report = None;
                self.registry_json_buf.clear();
                self.dirty = false;
                self.status_message = format!("Loaded add-on `{}` from {}", self.manifest.id, dir.display());
            }
            Err(err) => {
                self.last_error = Some(format!("Open failed: {err}"));
            }
        }
    }

    pub fn save_to_work_dir(&mut self) -> Result<PathBuf, String> {
        let Some(dir) = self.work_dir.clone() else {
            return Err("No working folder selected yet — choose Save or New Add-on first.".into());
        };
        self.save_to_dir(&dir)?;
        Ok(dir)
    }

    pub fn save_to_dir(&mut self, dir: &Path) -> Result<(), String> {
        self.sync_structs_from_csv_fields();
        self.profile.sanitize();
        fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;

        let manifest_json = serde_json::to_string_pretty(&self.manifest).map_err(|e| e.to_string())?;
        fs::write(dir.join("addon.json"), manifest_json).map_err(|e| format!("write addon.json: {e}"))?;

        if self.has_profile {
            let prof_rel = self.manifest.profile.as_deref().unwrap_or("profile.json");
            let prof_json = serde_json::to_string_pretty(&self.profile).map_err(|e| e.to_string())?;
            fs::write(dir.join(prof_rel), prof_json).map_err(|e| format!("write {prof_rel}: {e}"))?;

            let ext_json = serde_json::to_string_pretty(&self.extensions).map_err(|e| e.to_string())?;
            fs::write(dir.join("extensions.json"), ext_json).map_err(|e| format!("write extensions.json: {e}"))?;

            let bp_rel = self.manifest.blueprint.as_deref().unwrap_or("blueprint.json");
            let bp_json = serde_json::to_string_pretty(&self.blueprint).map_err(|e| e.to_string())?;
            fs::write(dir.join(bp_rel), bp_json).map_err(|e| format!("write {bp_rel}: {e}"))?;
        }

        if let Some(ref themes_rel) = self.manifest.themes {
            let payload = serde_json::json!({ "themes": self.themes });
            let json = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
            fs::write(dir.join(themes_rel), json).map_err(|e| format!("write {themes_rel}: {e}"))?;
        }

        if let Some(ref glossary_rel) = self.manifest.glossary {
            write_glossary_file(&dir.join(glossary_rel), glossary_rel, &self.glossary_entries)?;
        }

        if let Some(ref providers_rel) = self.manifest.ai_providers {
            let file = AiProvidersFile { providers: self.ai_providers.clone() };
            let json = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
            fs::write(dir.join(providers_rel), json).map_err(|e| format!("write {providers_rel}: {e}"))?;
        }

        if let Some(ref presets_rel) = self.manifest.ai_cover_presets {
            let json = serde_json::to_string_pretty(&self.ai_cover_presets).map_err(|e| e.to_string())?;
            fs::write(dir.join(presets_rel), json).map_err(|e| format!("write {presets_rel}: {e}"))?;
        }

        if !self.slot_map.is_empty() && self.manifest.templates_dir.is_some() {
            let tpl_dir = dir.join(self.manifest.templates_dir.as_deref().unwrap_or("templates"));
            fs::create_dir_all(&tpl_dir).map_err(|e| e.to_string())?;
            let slot_json = serde_json::to_string_pretty(&self.slot_map).map_err(|e| e.to_string())?;
            fs::write(tpl_dir.join("slot_map.json"), slot_json).map_err(|e| format!("write slot_map.json: {e}"))?;
        }

        self.work_dir = Some(dir.to_path_buf());
        self.dirty = false;
        self.refresh_asset_lists(dir);
        self.status_message = format!("Saved to {}", dir.display());
        Ok(())
    }

    pub fn refresh_asset_lists(&mut self, dir: &Path) {
        if let Ok(installed) = load_addon_dir(dir, true) {
            self.cover_templates = installed.list_cover_templates();
            self.divider_templates = installed.list_divider_templates();
            self.front_templates = installed.list_front_matter_templates();
            self.map_files = collect_map_files(installed.maps_dir_path().as_deref());
        }
    }

    pub fn run_validate(&mut self) {
        self.last_error = None;
        match self.save_to_work_dir() {
            Ok(dir) => match check_addon(&dir) {
                Ok(report) => {
                    self.status_message = if report.valid {
                        format!("Validation passed ({} check(s))", report.checks_passed.len())
                    } else {
                        format!("Validation found {} issue(s)", report.issues.len())
                    };
                    self.check_report = Some(report);
                }
                Err(e) => self.last_error = Some(e),
            },
            Err(e) => self.last_error = Some(e),
        }
    }

    pub fn run_pack(&mut self, out_dir: &Path) {
        self.last_error = None;
        match self.save_to_work_dir() {
            Ok(dir) => {
                let base = self.market_base_url.trim();
                let base_opt = (!base.is_empty()).then_some(base);
                match pack_addon(&dir, out_dir, base_opt) {
                    Ok(report) => {
                        self.status_message = format!("Exported {} ({} bytes)", report.archive_path.display(), report.size_bytes);
                        self.registry_json_buf = serde_json::to_string_pretty(&report.registry_entry).unwrap_or_default();
                        self.pack_report = Some(report);
                    }
                    Err(e) => self.last_error = Some(e),
                }
            }
            Err(e) => self.last_error = Some(e),
        }
    }

    pub fn generate_starter_cover_in_dir(&mut self) {
        self.last_error = None;
        let Ok(dir) = self.save_to_work_dir().map_err(|e| self.last_error = Some(e)) else {
            return;
        };
        if self.manifest.templates_dir.is_none() {
            self.manifest.templates_dir = Some("templates".into());
        }
        let covers_dir = dir.join(self.manifest.templates_dir.as_deref().unwrap_or("templates")).join("covers");
        let dest = covers_dir.join("000_cover.designcraft");
        let author = self.manifest.author.as_deref().unwrap_or("PGS Author");
        match write_starter_cover_template(&dest, &self.manifest.name, author) {
            Ok(()) => {
                self.refresh_asset_lists(&dir);
                self.dirty = true;
                self.status_message = format!("Created starter template at {}", dest.display());
            }
            Err(e) => self.last_error = Some(e),
        }
    }

    pub fn generate_starter_divider_in_dir(&mut self) {
        self.last_error = None;
        let Ok(dir) = self.save_to_work_dir().map_err(|e| self.last_error = Some(e)) else {
            return;
        };
        if self.manifest.templates_dir.is_none() {
            self.manifest.templates_dir = Some("templates".into());
        }
        let div_dir = dir.join(self.manifest.templates_dir.as_deref().unwrap_or("templates")).join("dividers");
        let dest = div_dir.join("001_divider.designcraft");
        match write_starter_divider_template(&dest, &self.profile.nomenclature.chapter_prefix) {
            Ok(()) => {
                self.refresh_asset_lists(&dir);
                self.dirty = true;
                self.status_message = format!("Created starter divider at {}", dest.display());
            }
            Err(e) => self.last_error = Some(e),
        }
    }

    pub fn generate_starter_inside_cover_in_dir(&mut self) {
        self.last_error = None;
        let Ok(dir) = self.save_to_work_dir().map_err(|e| self.last_error = Some(e)) else {
            return;
        };
        if self.manifest.templates_dir.is_none() {
            self.manifest.templates_dir = Some("templates".into());
        }
        let fm_dir = dir.join(self.manifest.templates_dir.as_deref().unwrap_or("templates")).join("front_matter");
        let dest = fm_dir.join("inside_cover.designcraft");
        let author = self.manifest.author.as_deref().unwrap_or("PGS Author");
        match write_starter_inside_cover_template(&dest, &self.manifest.name, author) {
            Ok(()) => {
                self.refresh_asset_lists(&dir);
                self.dirty = true;
                self.status_message = format!("Created starter inside cover at {}", dest.display());
            }
            Err(e) => self.last_error = Some(e),
        }
    }

    pub fn import_cover_template(&mut self, src: &Path) {
        self.import_template_into(src, "covers");
    }

    pub fn import_divider_template(&mut self, src: &Path) {
        self.import_template_into(src, "dividers");
    }

    pub fn import_front_matter_template(&mut self, src: &Path) {
        self.import_template_into(src, "front_matter");
    }

    fn import_template_into(&mut self, src: &Path, subdir: &str) {
        self.last_error = None;
        let Ok(dir) = self.save_to_work_dir().map_err(|e| self.last_error = Some(e)) else {
            return;
        };
        if self.manifest.templates_dir.is_none() {
            self.manifest.templates_dir = Some("templates".into());
        }
        let target_dir = dir.join(self.manifest.templates_dir.as_deref().unwrap_or("templates")).join(subdir);
        if let Err(e) = fs::create_dir_all(&target_dir) {
            self.last_error = Some(e.to_string());
            return;
        }
        let Some(fname) = src.file_name() else {
            self.last_error = Some("Invalid template filename".into());
            return;
        };
        let dest = target_dir.join(fname);
        if let Err(e) = fs::copy(src, &dest) {
            self.last_error = Some(format!("copy template: {e}"));
            return;
        }
        self.refresh_asset_lists(&dir);
        self.dirty = true;
        self.status_message = format!("Imported {subdir} template {}", dest.display());
    }

    pub fn import_geojson_map(&mut self, src: &Path) {
        self.last_error = None;
        let Ok(dir) = self.save_to_work_dir().map_err(|e| self.last_error = Some(e)) else {
            return;
        };
        if self.manifest.maps_dir.is_none() {
            self.manifest.maps_dir = Some("maps".into());
        }
        let maps_dir = dir.join(self.manifest.maps_dir.as_deref().unwrap_or("maps"));
        if let Err(e) = fs::create_dir_all(&maps_dir) {
            self.last_error = Some(e.to_string());
            return;
        }
        let Some(fname) = src.file_name() else {
            self.last_error = Some("Invalid GeoJSON filename".into());
            return;
        };
        let dest = maps_dir.join(fname);
        if let Err(e) = fs::copy(src, &dest) {
            self.last_error = Some(format!("copy map: {e}"));
            return;
        }
        self.refresh_asset_lists(&dir);
        self.dirty = true;
        self.status_message = format!("Imported map {}", dest.display());
    }

    pub fn test_sheet_routing(&self) -> Result<&'static str, String> {
        let name = self.test_sheet_name.trim();
        let groups = [
            ("Cover", &self.routing_cover_csv),
            ("Divider", &self.routing_divider_csv),
            ("Narrative", &self.routing_narrative_csv),
            ("Table", &self.routing_table_csv),
            ("Chart", &self.routing_chart_csv),
            ("Graphic / Infographic", &self.routing_graphic_csv),
        ];
        for (label, raw) in groups {
            for pat in split_csv(raw) {
                let re = Regex::new(&pat).map_err(|e| format!("{label} regex `{pat}` invalid: {e}"))?;
                if re.is_match(name) {
                    return Ok(label);
                }
            }
        }
        Ok("Unmatched (ignored or manual)")
    }

    pub fn add_default_blueprint_card(&mut self) {
        let next = self.blueprint.cards.len() + 1;
        self.blueprint.cards.push(BlueprintCardSpec {
            id: format!("R{next:02}"),
            kind: "narrative".into(),
            title: format!("Bagian {next}"),
            new_page: Some(true),
            settings: BTreeMap::new(),
        });
        if self.manifest.blueprint.is_none() {
            self.manifest.blueprint = Some("blueprint.json".into());
        }
        self.dirty = true;
    }

    pub fn add_default_ai_provider(&mut self) {
        self.ai_providers.push(AiProviderPreset {
            id: format!("preset_{}", self.ai_providers.len() + 1),
            label: "Local Ollama / OpenAI Compatible".into(),
            kind: AiProviderKind::OpenaiCompatible,
            base_url: "http://localhost:11434/v1".into(),
            default_model: Some("qwen2.5:14b".into()),
            auth_type: AiAuthType::None,
        });
        if self.manifest.ai_providers.is_none() {
            self.manifest.ai_providers = Some("ai_providers.json".into());
        }
        self.dirty = true;
    }

    pub fn add_default_cover_preset(&mut self) {
        self.ai_cover_presets.push(AddonAiCoverPreset {
            name: "Editorial Clean".into(),
            style_words: "editorial statistical report clean geometric cover".into(),
            description: "Minimal geometric vectors suitable for institutional annual reports.".into(),
        });
        if self.manifest.ai_cover_presets.is_none() {
            self.manifest.ai_cover_presets = Some("ai_cover_presets.json".into());
        }
        self.dirty = true;
    }
}

fn infer_kind(m: &AddonManifest) -> AddonKind {
    m.provides.first().and_then(|s| AddonKind::parse(s)).unwrap_or_else(|| {
        if m.profile.is_some() {
            AddonKind::Publication
        } else if m.maps_dir.is_some() {
            AddonKind::Maps
        } else if m.templates_dir.is_some() {
            AddonKind::Covers
        } else if m.themes.is_some() {
            AddonKind::Themes
        } else if m.glossary.is_some() {
            AddonKind::Glossary
        } else {
            AddonKind::Ai
        }
    })
}

fn split_csv(raw: &str) -> Vec<String> {
    raw.split(',').map(str::trim).filter(|s| !s.is_empty()).map(ToString::to_string).collect()
}

fn escape_csv_cell(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn write_glossary_file(path: &Path, rel: &str, entries: &[GlossaryEntry]) -> Result<(), String> {
    if rel.to_ascii_lowercase().ends_with(".json") {
        let mut map = BTreeMap::new();
        for entry in entries {
            if !entry.source.trim().is_empty() && !entry.target.trim().is_empty() {
                map.insert(entry.source.trim().to_string(), entry.target.trim().to_string());
            }
        }
        let json = serde_json::to_string_pretty(&map).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| format!("write {rel}: {e}"))?;
    } else {
        let mut csv = String::from("id,en\n");
        for entry in entries {
            if !entry.source.trim().is_empty() && !entry.target.trim().is_empty() {
                csv.push_str(&escape_csv_cell(entry.source.trim()));
                csv.push(',');
                csv.push_str(&escape_csv_cell(entry.target.trim()));
                csv.push('\n');
            }
        }
        fs::write(path, csv).map_err(|e| format!("write {rel}: {e}"))?;
    }
    Ok(())
}

fn read_glossary_file(path: &Path) -> Option<Vec<GlossaryEntry>> {
    let raw = fs::read_to_string(path).ok()?;
    if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("json")) {
        if let Ok(map) = serde_json::from_str::<BTreeMap<String, String>>(&raw) {
            return Some(
                map.into_iter()
                    .filter(|(k, _)| !k.trim().is_empty())
                    .map(|(source, target)| GlossaryEntry { source, target })
                    .collect(),
            );
        }
        if let Ok(list) = serde_json::from_str::<Vec<GlossaryEntry>>(&raw) {
            return Some(list);
        }
    }
    let mut out = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || (idx == 0 && trimmed.eq_ignore_ascii_case("id,en")) {
            continue;
        }
        let mut parts = trimmed.splitn(2, ',');
        let src = parts.next().unwrap_or("").trim().trim_matches('"');
        let tgt = parts.next().unwrap_or("").trim().trim_matches('"');
        if !src.is_empty() {
            out.push(GlossaryEntry { source: src.to_string(), target: tgt.to_string() });
        }
    }
    Some(out)
}

fn collect_map_files(maps_dir: Option<&Path>) -> Vec<(String, PathBuf, usize)> {
    let Some(dir) = maps_dir else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("geojson") || e.eq_ignore_ascii_case("json")) {
            let count = fs::read(&p)
                .ok()
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                .and_then(|v| v.get("features").and_then(|f| f.as_array()).map(Vec::len))
                .unwrap_or(0);
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("map.geojson").to_string();
            out.push((name, p, count));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn load_slot_map(path: &Path) -> BTreeMap<String, String> {
    fs::read_to_string(path).ok().and_then(|raw| serde_json::from_str::<BTreeMap<String, String>>(&raw).ok()).unwrap_or_default()
}
