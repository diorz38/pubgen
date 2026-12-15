//! AI provider setup dialog, Simentor login/model picker, and terminology editor UI.

use std::sync::atomic::AtomicBool;

use egui::{Color32, RichText};
use serde_json::{Value, json};

use super::super::PubgenState;
use super::glossary::{BpsGlossary, GlossaryTerm, glossary_save_error, merge_terms, terms_from_csv};
use super::translate_job::TranslateJob;
use super::{
    DIALOG_TAB_SETUP, DIALOG_TAB_TERMINOLOGY, PROVIDER_CUSTOM, PROVIDER_GROQ, PROVIDER_LOCAL, PROVIDER_OFFLINE, PROVIDER_SIMENTOR,
    backend_config_from_prefs, get_groq_credentials, router_v1_url, simentor_translate_model,
};
use crate::DesignApp;
use designcraft_simentor as simentor;
use designcraft_translate as translate;

// ---------------------------------------------------------------------------
// Setup dialog
// ---------------------------------------------------------------------------

/// The "Translate with AI" setup modal owned by the panel.
#[derive(Clone, Debug)]
pub struct AiSetupDialog {
    pub provider: usize,
    pub groq_key: String,
    pub groq_model: String,
    pub groq_models: Vec<String>,
    pub groq_models_error: Option<String>,
    pub custom_base_url: String,
    pub custom_key: String,
    pub custom_model: String,
    pub custom_models: Vec<String>,
    pub custom_models_error: Option<String>,
    pub local_base_url: String,
    pub local_model: String,
    pub local_models: Vec<String>,
    pub local_models_error: Option<String>,
    pub mem: Option<translate::system::MemoryInfo>,
    pub cores: usize,
    pub error: Option<String>,
    /// Simentor Managed (docs/plans/2026-11-23-supabase-managed-ai.md): sign-in,
    /// device enrollment and credential fetch, shared with the cover setup dialog.
    pub(crate) simentor: SimentorFields,
    /// Whether a cached managed Groq credential decrypts on this device. Refreshed
    /// when the dialog opens and after each fetch; never per frame.
    pub simentor_ready: bool,
    /// Set by a successful Use AI: the dialog closes and stays closed.
    pub close_requested: bool,
    pub tab: usize,
    /// Editable vocabulary rows (Indonesian / AI draft / official), seeded from the
    /// resolved glossary, most-collected first.
    pub terms: Vec<GlossaryTerm>,
    pub terms_filter: String,
    pub terms_status: Option<(String, bool)>,
}

impl AiSetupDialog {
    /// Prefill from the live glossary (collection and AI drafts live there) and the
    /// persisted preferences; probe the hardware synchronously (a few microseconds — no
    /// thread needed).
    pub fn open(app: &DesignApp, st: &PubgenState) -> Self {
        let prefs = &app.session.prefs;
        let (env_groq_key, env_groq_model) = get_groq_credentials(prefs);
        let groq_key = if prefs.translation_groq_api_key.trim().is_empty() { env_groq_key } else { prefs.translation_groq_api_key.clone() };
        let groq_model = if prefs.translation_groq_model.trim().is_empty() { env_groq_model } else { prefs.translation_groq_model.clone() };
        let provider = match prefs.translation_provider.as_str() {
            "groq" => PROVIDER_GROQ,
            "custom" => PROVIDER_CUSTOM,
            "local" => PROVIDER_LOCAL,
            "simentor" => PROVIDER_SIMENTOR,
            _ => {
                if !groq_key.is_empty() {
                    PROVIDER_GROQ
                } else {
                    PROVIDER_OFFLINE
                }
            }
        };
        let simentor_ready = simentor_cache_dir().is_some_and(|d| simentor::creds::has_cached_config(&d));
        Self {
            provider,
            groq_key,
            groq_model,
            groq_models: Vec::new(),
            groq_models_error: None,
            custom_base_url: prefs.translation_custom_base_url.clone(),
            custom_key: prefs.translation_custom_api_key.clone(),
            custom_model: prefs.translation_custom_model.clone(),
            custom_models: Vec::new(),
            custom_models_error: None,
            local_base_url: if prefs.translation_local_base_url.trim().is_empty() {
                "http://localhost:11434/v1".to_string()
            } else {
                prefs.translation_local_base_url.clone()
            },
            local_model: prefs.translation_local_model.clone(),
            local_models: Vec::new(),
            local_models_error: None,
            mem: translate::system::memory_info(),
            cores: translate::system::cpu_cores(),
            error: None,
            simentor: SimentorFields::open(prefs),
            simentor_ready,
            close_requested: false,
            tab: DIALOG_TAB_SETUP,
            terms: sorted_terms(&st.glossary),
            terms_filter: String::new(),
            terms_status: None,
        }
    }

    /// Fetch the Groq model list synchronously (bounded by the client's 30 s timeout).
    pub fn refresh_models(&mut self) {
        self.groq_models_error = None;
        let t = translate::OnlineTranslator::new(&self.groq_key, &self.groq_model);
        match t.list_models() {
            Ok(models) => {
                // Keep translation-capable models only (drop audio/safety/tts helpers),
                // preselect llama-3.3 when the account has it, else the first capable.
                let capable: Vec<String> = models.into_iter().filter(|m| translation_capable(m)).collect();
                if self.groq_model.is_empty() || !capable.iter().any(|m| m == &self.groq_model) {
                    self.groq_model = capable.iter().find(|m| m.contains("llama-3.3")).or_else(|| capable.first()).cloned().unwrap_or_default();
                }
                self.groq_models = capable;
            }
            Err(e) => {
                // Never echo the key: TranslateError strings name the endpoint problem only.
                self.groq_models_error = Some(e.to_string());
            }
        }
    }

    /// The model list of a custom OpenAI-compatible endpoint (base URL + optional key).
    pub fn refresh_custom_models(&mut self) {
        self.custom_models_error = None;
        let base = self.custom_base_url.trim().trim_end_matches('/');
        let t = translate::OnlineTranslator::with_endpoint(self.custom_key.trim(), &self.custom_model, base);
        match t.list_models() {
            Ok(models) => {
                let capable: Vec<String> = models.into_iter().filter(|m| translation_capable(m)).collect();
                if self.custom_model.is_empty() || !capable.iter().any(|m| m == &self.custom_model) {
                    self.custom_model = capable.first().cloned().unwrap_or_default();
                }
                self.custom_models = capable;
            }
            Err(e) => self.custom_models_error = Some(e.to_string()),
        }
    }

    /// The model list of the local server (Ollama / LM Studio / llama.cpp): no key.
    pub fn refresh_local_models(&mut self) {
        self.local_models_error = None;
        let base = self.local_base_url.trim().trim_end_matches('/');
        let t = translate::OnlineTranslator::with_endpoint("", &self.local_model, base);
        match t.list_models() {
            Ok(models) => {
                let capable: Vec<String> = models.into_iter().filter(|m| translation_capable(m)).collect();
                if self.local_model.is_empty() || !capable.iter().any(|m| m == &self.local_model) {
                    self.local_model = capable.first().cloned().unwrap_or_default();
                }
                self.local_models = capable;
            }
            Err(e) => self.local_models_error = Some(e.to_string()),
        }
    }

    /// Prove the setup against the provider with one tiny real request (validates the
    /// key AND the model id), then persist through prefs.set and arm the panel.
    /// Returns false (with self.error set) when the check fails — the dialog stays
    /// open so the user can fix the setup.
    pub fn verify_and_accept_groq(&mut self, app: &mut DesignApp, st: &mut PubgenState) -> bool {
        self.error = None;
        let mut t = translate::OnlineTranslator::new(self.groq_key.trim(), self.groq_model.trim());
        self.verify_and_accept_with(
            app,
            st,
            &mut t,
            json!({
                "translationProvider": "groq",
                "translationGroqApiKey": self.groq_key.trim(),
                "translationGroqModel": self.groq_model.trim(),
            }),
            "fix the key or model",
        )
    }

    /// Same live check against the custom OpenAI-compatible endpoint, then persist the
    /// three custom fields.
    pub fn verify_and_accept_custom(&mut self, app: &mut DesignApp, st: &mut PubgenState) -> bool {
        self.error = None;
        let base = self.custom_base_url.trim().trim_end_matches('/');
        let mut t = translate::OnlineTranslator::with_endpoint(self.custom_key.trim(), self.custom_model.trim(), base);
        self.verify_and_accept_with(
            app,
            st,
            &mut t,
            json!({
                "translationProvider": "custom",
                "translationCustomBaseUrl": base,
                "translationCustomApiKey": self.custom_key.trim(),
                "translationCustomModel": self.custom_model.trim(),
            }),
            "fix the base URL, key or model",
        )
    }

    /// Same live check against the local server (no key), then persist the two local fields.
    pub fn verify_and_accept_local(&mut self, app: &mut DesignApp, st: &mut PubgenState) -> bool {
        self.error = None;
        let base = self.local_base_url.trim().trim_end_matches('/');
        let mut t = translate::OnlineTranslator::with_endpoint("", self.local_model.trim(), base);
        self.verify_and_accept_with(
            app,
            st,
            &mut t,
            json!({
                "translationProvider": "local",
                "translationLocalBaseUrl": base,
                "translationLocalModel": self.local_model.trim(),
            }),
            "fix the base URL or model (is the server running?)",
        )
    }

    /// Simentor Managed: decrypt the cached `9router` config, prove it with
    /// the same tiny live request, then persist the provider choice — the key
    /// itself stays encrypted at rest, never in Prefs.
    pub fn verify_and_accept_simentor(&mut self, app: &mut DesignApp, st: &mut PubgenState) -> bool {
        self.error = None;
        let Some(dir) = simentor_cache_dir() else {
            self.error = Some("The app settings folder is unavailable.".into());
            return false;
        };
        let cfg = match simentor::creds::router_config(&dir) {
            Ok(c) => c,
            Err(e) => {
                self.error = Some(format!("Simentor: {e}"));
                return false;
            }
        };
        let model = simentor_translate_model(&cfg);
        let base_url = router_v1_url(&cfg.proxy_url);
        let mut t = translate::OnlineTranslator::with_endpoint(&cfg.api_key, &model, &base_url);
        let email = app.session.prefs.simentor_email.trim().to_string();
        self.verify_and_accept_with(
            app,
            st,
            &mut t,
            json!({
                "translationProvider": "simentor",
                "translationGroqModel": model,
                "simentorEmail": email,
            }),
            "sign in, enroll this device, and fetch 9router config first",
        )
    }

    /// The shared accept path of every online provider: one tiny live request, then the
    /// prefs write and the armed flag. `hint` names what to fix in the error line.
    fn verify_and_accept_with(
        &mut self,
        app: &mut DesignApp,
        st: &mut PubgenState,
        t: &mut translate::OnlineTranslator,
        prefs: Value,
        hint: &str,
    ) -> bool {
        let cancel = AtomicBool::new(false);
        match t.translate(&["tes".into()], translate::Lang::Indonesian, translate::Lang::English, None, &cancel, &mut |_, _tot| {}) {
            Ok(_) => {
                let _ = app.run("prefs.set", prefs);
                st.ai_setup_done = true;
                self.close_requested = true;
                true
            }
            Err(e) => {
                self.error = Some(format!("Setup check failed: {e} — {hint} and try again."));
                false
            }
        }
    }
}

/// Groq accounts list non-translation endpoints too (speech-to-text, TTS, safety
/// classifiers). Hide anything that cannot run a chat translation.
pub(super) fn translation_capable(id: &str) -> bool {
    let l = id.to_lowercase();
    !["whisper", "guard", "orpheus", "tts", "embed", "moderation", "distil"].iter().any(|x| l.contains(x))
}

/// The app settings folder that holds the Simentor ciphertext cache
/// (`profile::config_dir`, beside `prefs.json`). `None` also when the managed
/// client is a stub — callers treat that as "not configured".
pub(crate) fn simentor_cache_dir() -> Option<std::path::PathBuf> {
    if !simentor::online_available() {
        return None;
    }
    designcraft_engine::profile::config_dir()
}

/// Sign-in / device-enrollment / fetch fields shared by the translation and cover
/// setup dialogs (docs/plans/2026-11-23-supabase-managed-ai.md).
#[derive(Clone, Debug)]
pub(crate) struct SimentorFields {
    pub email: String,
    pub password: String,
    pub device_label: String,
    /// `(message, ok)` from the last Simentor action.
    pub status: Option<(String, bool)>,
    /// `(active, max)` device slots, from the last register/list_mine reply.
    pub slots: Option<(i64, i64)>,
    /// This Windows account's registered device id, when one is stored.
    pub device_id: Option<String>,
}

impl SimentorFields {
    pub fn open(prefs: &designcraft_engine::Prefs) -> Self {
        let host = std::env::var("COMPUTERNAME").ok().filter(|h| !h.trim().is_empty()).unwrap_or_else(|| "PC".into());
        Self {
            email: prefs.simentor_email.clone(),
            password: String::new(),
            device_label: format!("Pubgen · {host}"),
            status: None,
            slots: None,
            device_id: simentor::enroll::device_id().ok().flatten(),
        }
    }

    /// The account/enroll/fetch rows, the credential list and the permanent
    /// revocation caveat (handoff §8). Network actions run on click, like the
    /// Groq/Cloudflare verify buttons (bounded 15 s timeouts).
    pub fn section(&mut self, app: &mut DesignApp, wants: &str, ui: &mut egui::Ui) {
        let signed_in = simentor::auth::signed_in();
        ui.horizontal(|ui| {
            ui.label("Email:");
            ui.add(egui::TextEdit::singleline(&mut self.email).hint_text("nama@bps.go.id").desired_width(180.0));
        });
        ui.horizontal(|ui| {
            ui.label("Password:");
            ui.add(egui::TextEdit::singleline(&mut self.password).password(true).desired_width(180.0));
        });
        let who = app.session.prefs.simentor_email.trim().to_string();
        ui.label(RichText::new(if signed_in { format!("Signed in as {who}") } else { "Not signed in.".into() }).size(10.0));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("Device:");
            ui.add(egui::TextEdit::singleline(&mut self.device_label).desired_width(180.0));
        });
        if let Some(id) = &self.device_id {
            let slots = self.slots.map(|(a, m)| format!(" · slot {a}/{m}")).unwrap_or_default();
            ui.label(RichText::new(format!("Registered device {}{slots}", short_id(id))).size(9.5));
        }
        ui.horizontal(|ui| {
            let can_login = !self.email.trim().is_empty() && !self.password.is_empty();
            if ui.add_enabled(can_login, egui::Button::new("Sign in & enroll device")).clicked() {
                self.run_login(app);
            }
            if ui.add_enabled(signed_in, egui::Button::new("Fetch 9router config")).clicked() {
                self.status = Some(simentor_fetch());
            }
            if ui.add_enabled(signed_in, egui::Button::new("Sign out")).clicked() {
                // Handoff §7: the session goes; the device key and cache stay so
                // already-downloaded credentials keep working offline.
                self.status = Some((
                    match simentor::auth::logout() {
                        Ok(()) => "Signed out. Cached credentials stay on this device; new fetches need a new sign-in.".to_string(),
                        Err(e) => format!("Sign-out problem: {e}"),
                    },
                    true,
                ));
            }
            if ui.add_enabled(signed_in && self.device_id.is_some(), egui::Button::new("Unregister device")).clicked() {
                self.status = Some(match simentor::enroll::unregister(None) {
                    Ok(()) => {
                        self.device_id = None;
                        (
                            "Device unregistered: one slot is free and future downloads stop. Keys already downloaded stay usable until the provider key is rotated."
                                .to_string(),
                            true,
                        )
                    }
                    Err(e) => (format!("Unregister failed: {e}"), false),
                });
            }
        });
        if let Some((msg, ok)) = &self.status {
            let color = if *ok { Color32::from_rgb(120, 200, 120) } else { Color32::from_rgb(220, 80, 80) };
            ui.add(egui::Label::new(RichText::new(msg).size(10.0).color(color)).wrap());
        }
        self.credential_list(wants, ui);
        // Handoff §8.7: permanent, not only in a modal.
        ui.add(egui::Label::new(
            RichText::new(
                "Revoking a device, credential or Simentor account blocks future downloads only: a credential already downloaded stays usable until the provider key is rotated.",
            )
            .size(9.5)
            .color(Color32::from_rgb(200, 150, 80)),
        ).wrap());
    }

    /// Auto-enrol after login (handoff §8.2), then surface slot usage or the
    /// exact `409` text.
    fn run_login(&mut self, app: &mut DesignApp) {
        self.status = Some(match simentor::auth::login(&self.email, &self.password) {
            Ok(email) => {
                let _ = app.run("prefs.set", json!({ "simentorEmail": email }));
                self.after_login()
            }
            Err(e) => (login_error_text(&e), false),
        });
        self.password.clear();
    }

    fn after_login(&mut self) -> (String, bool) {
        match simentor::enroll::device_id().ok().flatten() {
            Some(id) => {
                self.device_id = Some(id);
                match simentor::enroll::list_mine() {
                    Ok(list) => {
                        self.slots = Some((list.active_device_count.unwrap_or(0), list.max_active_devices.unwrap_or(2)));
                        ("Signed in. Click Fetch 9router config.".into(), true)
                    }
                    Err(e) => (format!("Signed in, but the device list failed: {e}"), false),
                }
            }
            None => match simentor::enroll::register(&self.device_label, env!("CARGO_PKG_VERSION")) {
                Ok(reg) => {
                    self.device_id = Some(reg.device_id);
                    self.slots = Some((reg.active_device_count.unwrap_or(1), reg.max_active_devices.unwrap_or(2)));
                    ("Signed in and device enrolled. Click Fetch 9router config.".into(), true)
                }
                Err(e) => (login_error_text(&e), false),
            },
        }
    }

    /// Cached `9router` config status (no decryption per frame).
    fn credential_list(&mut self, wants: &str, ui: &mut egui::Ui) {
        let Some(dir) = simentor_cache_dir() else { return };
        if !simentor::creds::has_cached_config(&dir) {
            ui.label(
                RichText::new(format!("No 9router config cached yet for {wants} — sign in, enroll this device, then click Fetch 9router config."))
                    .size(9.5),
            );
            return;
        }
        ui.add_space(4.0);
        ui.label(RichText::new(format!("9router config cached locally (encrypted) for {wants}.")).size(9.5));
    }
}

/// The message for a status code (handoff §4.3): what the user can do next.
fn login_error_text(e: &simentor::Error) -> String {
    match e {
        simentor::Error::DeviceLimit => "Maksimal 2 perangkat aktif. Cabut perangkat lama di Simentor/Desktop Credential Manager.".to_string(),
        simentor::Error::NotConfigured => {
            "Simentor is not configured: put appsettings.json (SupabaseUrl, PublishableKey) beside the executable.".to_string()
        }
        simentor::Error::Unavailable => "This build has no Simentor support.".to_string(),
        other => format!("Simentor: {other}"),
    }
}

fn short_id(id: &str) -> String {
    id.chars().take(8).collect()
}

/// Fetch and cache the shared `9router` config for this device.
pub(super) fn simentor_fetch() -> (String, bool) {
    let Some(dir) = simentor_cache_dir() else { return ("Simentor is unavailable in this build.".into(), false) };
    match simentor::creds::fetch_and_cache(&dir) {
        Ok(cfg) => (format!("9router config cached (v{}, {}).", cfg.key_version, cfg.proxy_url), true),
        Err(e) => (format!("Fetch failed: {e}"), false),
    }
}

fn groq_pane(app: &mut DesignApp, st: &mut PubgenState, dialog: &mut AiSetupDialog, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label("API key:");
        let key_edit = egui::TextEdit::singleline(&mut dialog.groq_key).password(true).hint_text("gsk_…").desired_width(220.0);
        ui.add(key_edit);
        if ui.button("Refresh models").clicked() {
            dialog.refresh_models();
        }
    });
    ui.hyperlink_to("Get a free key", "https://console.groq.com/keys");
    ui.label(RichText::new("Key is stored locally in DesignCraft settings.").size(10.0));

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label("Model:");
        if dialog.groq_models.is_empty() {
            ui.add(egui::TextEdit::singleline(&mut dialog.groq_model).hint_text("e.g. openai/gpt-oss-20b").desired_width(220.0));
        } else {
            crate::widgets::ComboBox::from_id_salt("pubgen_ai_groq_model")
                .selected_text(if dialog.groq_model.is_empty() { "Pick a model" } else { dialog.groq_model.as_str() })
                .width(280.0)
                .show_ui(ui, |ui| {
                    for m in &dialog.groq_models {
                        ui.selectable_value(&mut dialog.groq_model, m.clone(), m);
                    }
                });
        }
    });
    if let Some(err) = &dialog.groq_models_error {
        ui.label(RichText::new(err).size(10.0).color(Color32::from_rgb(220, 120, 60)));
    }
    ui.add_space(4.0);
    // Honest lines (plan §3.1.0).
    ui.label(RichText::new("Catalog text is sent to Groq's cloud.").size(10.0));
    ui.label(RichText::new("Free-tier limits: big jobs run slower, not blocked.").size(10.0));

    ui.add_space(6.0);
    let can_use = !dialog.groq_key.trim().is_empty() && !dialog.groq_model.trim().is_empty();
    // The click runs one tiny live request against Groq (a second, at most) and either
    // arms AI or shows the provider error in the dialog.
    if ui.add_enabled(can_use, egui::Button::new("Use AI")).clicked() {
        dialog.verify_and_accept_groq(app, st);
    }
    if let Some(err) = &dialog.error {
        ui.add_space(4.0);
        ui.label(RichText::new(err).size(10.5).color(Color32::from_rgb(220, 80, 80)));
    }
}

/// Simentor Managed pane: the shared sign-in/enroll/fetch rows, then the same
/// live "Use AI" proof with the `9router` config (`gpt-oss-120b`).
fn simentor_pane(app: &mut DesignApp, st: &mut PubgenState, dialog: &mut AiSetupDialog, ui: &mut egui::Ui) {
    if !simentor::online_available() {
        ui.label(RichText::new("This build has no Simentor support (compile with --features ai-translate-online).").size(10.0));
        return;
    }
    dialog.simentor.section(app, "9router AI Translate", ui);
    // A successful fetch may have just cached the config: re-check cheaply.
    if dialog.simentor.status.as_ref().is_some_and(|(_, ok)| *ok)
        && let Some(dir) = simentor_cache_dir()
    {
        dialog.simentor_ready = simentor::creds::has_cached_config(&dir);
    }
    ui.add_space(6.0);
    ui.label(RichText::new("Model AI Translate & Image Cover ditentukan oleh konfigurasi 9router dari Simentor.").size(10.0));
    if ui.add_enabled(dialog.simentor_ready, egui::Button::new("Use AI")).clicked() {
        dialog.verify_and_accept_simentor(app, st);
    }
    if !dialog.simentor_ready {
        ui.label(RichText::new("Sign in, enroll this device, and click Fetch 9router config first.").size(9.5));
    }
    if let Some(err) = &dialog.error {
        ui.add_space(4.0);
        ui.label(RichText::new(err).size(10.5).color(Color32::from_rgb(220, 80, 80)));
    }
}

/// A custom OpenAI-compatible endpoint: base URL (scheme required, never guessed),
/// optional key, model — mirrored from `groq_pane` with the endpoint field added.
fn custom_pane(app: &mut DesignApp, st: &mut PubgenState, dialog: &mut AiSetupDialog, ui: &mut egui::Ui) {
    let presets = super::super::addons::addon_ai_presets();
    if !presets.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Add-on presets:").size(10.0));
            for preset in &presets {
                if ui.small_button(&preset.label).clicked() {
                    dialog.custom_base_url = preset.base_url.clone();
                    if let Some(ref model) = preset.default_model {
                        dialog.custom_model = model.clone();
                    }
                    dialog.custom_models.clear();
                    dialog.custom_models_error = None;
                }
            }
        });
        ui.add_space(4.0);
    }
    ui.horizontal(|ui| {
        ui.label("Base URL:");
        ui.add(egui::TextEdit::singleline(&mut dialog.custom_base_url).hint_text("https://api.example.com/v1").desired_width(220.0))
            .accessible_name("Custom API base URL");
    });
    ui.label(RichText::new("Any OpenAI-compatible chat endpoint. The http:// or https:// scheme is required — it is never guessed.").size(10.0));
    ui.horizontal(|ui| {
        ui.label("API key:");
        ui.add(egui::TextEdit::singleline(&mut dialog.custom_key).password(true).hint_text("sk-… (empty if none)").desired_width(220.0));
        if ui.button("Refresh models").clicked() {
            dialog.refresh_custom_models();
        }
    });
    ui.label(RichText::new("Key is stored locally in DesignCraft settings.").size(10.0));

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label("Model:");
        if dialog.custom_models.is_empty() {
            ui.add(egui::TextEdit::singleline(&mut dialog.custom_model).hint_text("e.g. gpt-4o-mini").desired_width(220.0));
        } else {
            crate::widgets::ComboBox::from_id_salt("pubgen_ai_custom_model")
                .selected_text(if dialog.custom_model.is_empty() { "Pick a model" } else { dialog.custom_model.as_str() })
                .width(280.0)
                .show_ui(ui, |ui| {
                    for m in &dialog.custom_models {
                        ui.selectable_value(&mut dialog.custom_model, m.clone(), m);
                    }
                });
        }
    });
    if let Some(err) = &dialog.custom_models_error {
        ui.label(RichText::new(err).size(10.0).color(Color32::from_rgb(220, 120, 60)));
    }
    ui.add_space(4.0);
    ui.label(RichText::new("Catalog text is sent to this endpoint's server.").size(10.0));

    ui.add_space(6.0);
    let base = dialog.custom_base_url.trim();
    let scheme_ok = base.starts_with("http://") || base.starts_with("https://");
    let can_use = scheme_ok && !dialog.custom_model.trim().is_empty();
    if ui.add_enabled(can_use, egui::Button::new("Use AI")).clicked() {
        dialog.verify_and_accept_custom(app, st);
    }
    if let Some(err) = &dialog.error {
        ui.add_space(4.0);
        ui.label(RichText::new(err).size(10.5).color(Color32::from_rgb(220, 80, 80)));
    }
}

/// A local OpenAI-compatible server — Ollama (default), LM Studio, llama.cpp: base URL
/// and model only, no key.
fn local_pane(app: &mut DesignApp, st: &mut PubgenState, dialog: &mut AiSetupDialog, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label("Base URL:");
        ui.add(egui::TextEdit::singleline(&mut dialog.local_base_url).hint_text("http://localhost:11434/v1").desired_width(220.0))
            .accessible_name("Local AI base URL");
        if ui.button("Refresh models").clicked() {
            dialog.refresh_local_models();
        }
    });
    ui.label(RichText::new("Works with Ollama (default), LM Studio, llama.cpp — any local OpenAI-compatible /v1 endpoint. No API key needed; text never leaves this computer.").size(10.0));

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label("Model:");
        if dialog.local_models.is_empty() {
            ui.add(egui::TextEdit::singleline(&mut dialog.local_model).hint_text("e.g. qwen2.5:7b (ollama pull …)").desired_width(220.0));
        } else {
            crate::widgets::ComboBox::from_id_salt("pubgen_ai_local_model")
                .selected_text(if dialog.local_model.is_empty() { "Pick a model" } else { dialog.local_model.as_str() })
                .width(280.0)
                .show_ui(ui, |ui| {
                    for m in &dialog.local_models {
                        ui.selectable_value(&mut dialog.local_model, m.clone(), m);
                    }
                });
        }
    });
    if let Some(err) = &dialog.local_models_error {
        ui.label(RichText::new(err).size(10.0).color(Color32::from_rgb(220, 120, 60)));
    }

    ui.add_space(6.0);
    let base = dialog.local_base_url.trim();
    let scheme_ok = base.starts_with("http://") || base.starts_with("https://");
    let can_use = scheme_ok && !dialog.local_model.trim().is_empty();
    if ui.add_enabled(can_use, egui::Button::new("Use AI")).clicked() {
        dialog.verify_and_accept_local(app, st);
    }
    if let Some(err) = &dialog.error {
        ui.add_space(4.0);
        ui.label(RichText::new(err).size(10.5).color(Color32::from_rgb(220, 80, 80)));
    }
}

fn offline_pane(_app: &mut DesignApp, _st: &mut PubgenState, dialog: &mut AiSetupDialog, ui: &mut egui::Ui) {
    // Honest heading (Task 6): the NLLB offline path is a stub in every build, so this
    // pane is informational only — pick Groq, a custom endpoint, or a local server.
    ui.label(RichText::new("Local model (NLLB) — not available in this build").strong());
    match dialog.mem {
        Some(mem) => {
            ui.label(format!("RAM      {:.1} GB available of {:.1} GB", mem.available as f64 / 1e9, mem.total as f64 / 1e9));
            ui.label(format!("CPU      {} logical cores", dialog.cores));
            ui.label("GPU      none detected (CPU inference)");
        }
        None => {
            ui.label("Hardware check unavailable.");
        }
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new("The offline model cannot run in this build. Use Groq, a custom OpenAI-compatible API, or a local server (Ollama).")
            .size(10.5)
            .color(Color32::from_rgb(220, 120, 60)),
    );

    for opt in translate::models::MODEL_OPTIONS {
        ui.add_space(2.0);
        ui.label(format!("{} · {:.1} GB download · {:.1} GB peak", opt.label, opt.approx_bytes as f64 / 1e9, opt.peak_ram_bytes as f64 / 1e9));
        let fit = dialog.mem.map(|mem| translate::models::fit(opt, &mem));
        if let (Some(fit), Some(mem)) = (fit, dialog.mem) {
            let est = translate::models::estimate_speed(opt, dialog.cores);
            let badge = match fit {
                translate::models::Fit::Fits => "fits",
                translate::models::Fit::Tight => "tight",
                translate::models::Fit::TooSmall => "needs more RAM",
            };
            ui.label(
                RichText::new(format!(
                    "Est. {:.1} tokens/s — about {:.0} s per paragraph, {:.0} s per page   [{}]",
                    est.tokens_per_sec, est.per_paragraph_secs, est.per_page_secs, badge
                ))
                .size(10.0),
            );
            let _ = mem;
        }
        ui.label(RichText::new("Licence: CC-BY-NC-4.0 (non-commercial)").size(10.0));
    }
}

/// BPS terminology editor: search, edit the three columns (Indonesian / AI draft /
/// official), add or remove rows, reset to the bundled asset and save the vocabulary as
/// the user's glossary (`prefs.pubgen_glossary_path`).
fn terminology_pane(app: &mut DesignApp, st: &mut PubgenState, dialog: &mut AiSetupDialog, ui: &mut egui::Ui) {
    ui.label(
        RichText::new(
            "Official terminology memory. Matching is case-insensitive and whole-cell only: \
             \"Luas Wilayah\" is replaced, \"Luas Wilayah (km²)\" still goes to the model. \
             Official English is what pages use; the AI column is kept for review.",
        )
        .size(10.0),
    );
    ui.horizontal(|ui| {
        ui.label("Search:");
        ui.add(egui::TextEdit::singleline(&mut dialog.terms_filter).hint_text("Indonesian or English").desired_width(180.0))
            .accessible_name("Search terminology");
        if ui
            .button("Add term")
            .on_hover_text("Add a row: fill the Indonesian term and the official English — the AI column stays empty for manually added terms.")
            .clicked()
        {
            dialog.terms.push(GlossaryTerm::default());
            dialog.terms_status = None;
        }
        if ui
            .button("Collect Vocabulary")
            .on_hover_text("Walk every generated page and add its Indonesian words and phrases to this list with blank English: table headers, titles, note and source lines, and non-generic prose phrases.")
            .clicked()
        {
            let added = super::super::vocab::collect_document(app, st);
            st.glossary.terms.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.id.to_lowercase().cmp(&b.id.to_lowercase())));
            dialog.terms = st.glossary.terms.clone();
            dialog.terms_status = Some((
                if added == 0 { "No new terms — the vocabulary already covers the document.".to_string() } else { format!("Collected {added} new term(s) with blank English.") },
                true,
            ));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if ui
            .button("Fill AI Drafts")
            .on_hover_text("Ask the AI for an English draft for every term whose AI and Official columns are empty (up to 200 per click). Your Official column stays under your control — drafts are review evidence only.")
            .clicked()
            && let Some((msg, ok)) = fill_blank_drafts(app, st, ui.ctx().clone())
        {
            dialog.terms_status = Some((msg, ok));
        }
        ui.checkbox(&mut st.auto_fill_ai_drafts, "Auto")
            .on_hover_text("On: after every collection run (generate, insert table, Excel import), blank terms are sent for an AI draft automatically.");
    });
    let needle = dialog.terms_filter.trim().to_lowercase();
    let mut remove: Option<usize> = None;
    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
        egui::Grid::new("pubgen_terminology_grid").num_columns(6).striped(true).show(ui, |ui| {
            ui.label(RichText::new("Indonesian").size(10.0).strong());
            ui.label(RichText::new("AI English").size(10.0).strong());
            ui.label(RichText::new("Official English").size(10.0).strong());
            ui.label(RichText::new("Keep").size(10.0).strong()).on_hover_text(
                "Tick to never translate this term: it is masked out of the AI request, a whole cell keeps the term as it is, and the prompt lists it under \"never translate\". Save keeps the tick.",
            );
            ui.label(RichText::new("Seen").size(10.0).strong());
            ui.label("");
            ui.end_row();
            for (idx, term) in dialog.terms.iter_mut().enumerate() {
                let hay = format!("{} {} {}", term.id, term.ai, term.official).to_lowercase();
                if !needle.is_empty() && !hay.contains(&needle) {
                    continue;
                }
                ui.add_sized([150.0, 22.0], egui::TextEdit::singleline(&mut term.id)).accessible_name(format!("Term {} Indonesian", idx + 1));
                ui.add_sized([130.0, 22.0], egui::TextEdit::singleline(&mut term.ai)).accessible_name(format!("Term {} AI English", idx + 1));
                ui.add_sized([150.0, 22.0], egui::TextEdit::singleline(&mut term.official))
                    .accessible_name(format!("Term {} Official English", idx + 1));
                ui.checkbox(&mut term.keep, "").accessible_name(format!("Term {} keep as is", idx + 1));
                ui.label(RichText::new(if term.count > 0 { term.count.to_string() } else { String::new() }).size(10.0).weak());
                if ui.small_button("Remove").clicked() {
                    remove = Some(idx);
                }
                ui.end_row();
            }
        });
    });
    if let Some(idx) = remove {
        if idx < dialog.terms.len() {
            dialog.terms.remove(idx);
        }
        dialog.terms_status = None;
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        #[cfg(not(target_arch = "wasm32"))]
        if ui
            .button("Import CSV…")
            .on_hover_text("Load a two-column glossary sheet (Indonesian, English); the English becomes the official column, Save writes them to the JSON.")
            .clicked()
        {
            let ctx = ui.ctx().clone();
            let _ = app.ask_open("glossary", crate::app::file_dialogs::Bound::App, move |_app, path| {
                super::super::with_state(&ctx, |st| {
                    if let Some(dialog) = &mut st.ai_dialog {
                        match std::fs::read_to_string(&path) {
                            Ok(content) => {
                                let imported = terms_from_csv(&content);
                                if imported.is_empty() {
                                    dialog.terms_status = Some((format!("No terms found in {path} — expected two columns: Indonesian, English."), false));
                                } else {
                                    let count = imported.len();
                                    let (added, updated) = merge_terms(&mut dialog.terms, imported);
                                    let msg = if added + updated == 0 {
                                        format!("The sheet's {count} term(s) already match the list.")
                                    } else {
                                        format!("Imported {added} new term(s) and set {updated} official translation(s) of {count} — Save to keep them.")
                                    };
                                    dialog.terms_status = Some((msg, true));
                                }
                            }
                            Err(err) => dialog.terms_status = Some((format!("Could not read {path}: {err}"), false)),
                        }
                    }
                });
                Ok(serde_json::Value::Null)
            });
        }
        if ui
            .button("Reset to bundled")
            .on_hover_text("Go back to the bundled glossary: official English is refilled from the asset (AI drafts and collected terms are kept); clears the custom path saved in preferences.")
            .clicked()
        {
            // Clearing the path is what makes the bundled terms win again: the preference
            // outranks the asset whenever it is non-empty.
            let _ = app.run("prefs.set", json!({"pubgenGlossaryPath": ""}));
            let bundled = BpsGlossary::load("");
            for t in &mut st.glossary.terms {
                t.official.clear();
            }
            for (id, official) in bundled.prompt_pairs() {
                st.glossary.set_official(&id, &official);
            }
            st.glossary_loaded = true;
            dialog.terms = st.glossary.terms.clone();
            dialog.terms_status =
                Some((format!("Bundled terms restored ({} official term(s)); AI drafts and collected terms are kept.", bundled.terms.len()), true));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if ui.button("Save…").clicked() {
            // Content without an Indonesian term, or an empty list, never reaches the file.
            match glossary_save_error(&dialog.terms) {
                Some(err) => dialog.terms_status = Some((err, false)),
                None => {
                    st.glossary.terms = dialog.terms.clone();
                    let ctx = ui.ctx().clone();
                    let _ = app.ask_save("bps_glossary.json", crate::app::file_dialogs::Bound::App, move |app, path| {
                        super::super::with_state(&ctx, |st| {
                            match st.glossary.save(std::path::Path::new(&path)) {
                                Ok(()) => {
                                    let _ = app.run("prefs.set", json!({"pubgenGlossaryPath": path}));
                                    st.glossary_loaded = true;
                                    if let Some(dialog) = &mut st.ai_dialog {
                                        dialog.terms_status = Some((format!("Saved {} term(s) to {path}.", st.glossary.terms.len()), true));
                                    }
                                }
                                Err(err) => {
                                    if let Some(dialog) = &mut st.ai_dialog {
                                        dialog.terms_status = Some((format!("Could not save: {err}"), false));
                                    }
                                }
                            }
                        });
                        Ok(serde_json::Value::Null)
                    });
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        ui.label(RichText::new("Importing and saving terminology need the desktop app.").size(10.0));
    });
    if let Some((msg, ok)) = &dialog.terms_status {
        let color = if *ok { Color32::from_rgb(120, 200, 120) } else { Color32::from_rgb(220, 80, 80) };
        ui.label(RichText::new(msg).size(10.0).color(color));
    }
}

/// The glossary terms sorted for the editor: most-seen first, then alphabetical.
pub(super) fn sorted_terms(g: &BpsGlossary) -> Vec<GlossaryTerm> {
    let mut terms = g.terms.clone();
    terms.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.id.to_lowercase().cmp(&b.id.to_lowercase())));
    terms
}

/// Spawn the AI-draft job for the glossary's blank terms (AI and Official empty), up to
/// 200 per call. Returns the status text to show and whether a job was actually started;
/// `None` means a translation job is already running (the status lines already say so).
pub fn fill_blank_drafts(app: &DesignApp, st: &mut PubgenState, ctx: egui::Context) -> Option<(String, bool)> {
    if st.translate_job.as_ref().is_some_and(|j| !j.finished) {
        return None;
    }
    let Some(config) = backend_config_from_prefs(app) else {
        return Some(("Configure the AI provider first: click 'AI Translator' to set one up.".into(), false));
    };
    let blanks: Vec<String> = st
        .glossary
        .terms
        .iter()
        .filter(|t| t.official.trim().is_empty() && t.ai.trim().is_empty() && !t.id.trim().is_empty())
        .map(|t| t.id.clone())
        .collect();
    if blanks.is_empty() {
        return Some(("No blank terms — every term already has an AI draft or an official English.".into(), true));
    }
    let units: Vec<(String, String)> = blanks.iter().take(200).cloned().map(|id| (id.clone(), id)).collect();
    let requested = units.len();
    let remaining = blanks.len().saturating_sub(200);
    let more = if remaining > 0 { format!(" ({remaining} more after this)") } else { String::new() };
    let msg = format!("Requesting AI drafts for {requested} term(s){more}…");
    st.translate_job = Some(TranslateJob::spawn_drafts(&config, units, st.glossary.prompt_pairs(), ctx));
    st.header_status = Some((msg.clone(), true));
    Some((msg, true))
}

/// Render the modal, when open. Called from the panel's `show`.
pub fn dialog_ui(app: &mut DesignApp, st: &mut PubgenState, ui: &mut egui::Ui) {
    let Some(mut dialog) = st.ai_dialog.take() else { return };
    let mut open = true;
    let mut closed_by_x = false;
    super::super::dialogs::dialog_window(
        ui.ctx(),
        "Translate with AI — setup",
        crate::i18n::is_rtl(&app.ui.language),
        false,
        &mut open,
        460.0,
        |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut dialog.tab, DIALOG_TAB_SETUP, "Setup");
                ui.selectable_value(&mut dialog.tab, DIALOG_TAB_TERMINOLOGY, "Terminology");
            });
            ui.separator();

            if dialog.tab == DIALOG_TAB_TERMINOLOGY {
                terminology_pane(app, st, &mut dialog, ui);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Close").clicked() {
                        closed_by_x = true;
                    }
                });
                // Keep the live in-memory glossary updated with dialog edits immediately
                st.glossary.terms = dialog.terms.clone();
                return;
            }

            ui.horizontal(|ui| {
                ui.radio_value(&mut dialog.provider, PROVIDER_GROQ, "Online — Groq (free account)");
                ui.radio_value(&mut dialog.provider, PROVIDER_CUSTOM, "Custom API (OpenAI-compatible)");
            });
            ui.horizontal(|ui| {
                ui.radio_value(&mut dialog.provider, PROVIDER_LOCAL, "Local AI (Ollama, LM Studio…)");
                ui.radio_value(&mut dialog.provider, PROVIDER_SIMENTOR, "Simentor Managed (@bps.go.id)");
            });
            ui.horizontal(|ui| {
                ui.radio_value(&mut dialog.provider, PROVIDER_OFFLINE, "Offline on this computer");
            });
            ui.separator();

            // Exhaustive dispatch: a new provider can never silently fall into the offline pane.
            match dialog.provider {
                PROVIDER_GROQ => groq_pane(app, st, &mut dialog, ui),
                PROVIDER_CUSTOM => custom_pane(app, st, &mut dialog, ui),
                PROVIDER_LOCAL => local_pane(app, st, &mut dialog, ui),
                PROVIDER_SIMENTOR => simentor_pane(app, st, &mut dialog, ui),
                _ => offline_pane(app, st, &mut dialog, ui),
            }

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Close").clicked() {
                    closed_by_x = true;
                }
            });
        },
    );
    open &= !closed_by_x;
    if dialog.close_requested || !open {
        st.ai_dialog = None;
    } else {
        st.ai_dialog = Some(dialog);
    }
}
