//! AI provider setup dialog, Simentor login/model picker, and terminology editor UI.

use std::sync::atomic::AtomicBool;

use egui::RichText;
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
        let lang = app.ui.language.clone();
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
            crate::i18n::tr(&lang, "fix the key or model"),
        )
    }

    /// Same live check against the custom OpenAI-compatible endpoint, then persist the
    /// three custom fields.
    pub fn verify_and_accept_custom(&mut self, app: &mut DesignApp, st: &mut PubgenState) -> bool {
        self.error = None;
        let lang = app.ui.language.clone();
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
            crate::i18n::tr(&lang, "fix the base URL, key or model"),
        )
    }

    /// Same live check against the local server (no key), then persist the two local fields.
    pub fn verify_and_accept_local(&mut self, app: &mut DesignApp, st: &mut PubgenState) -> bool {
        self.error = None;
        let lang = app.ui.language.clone();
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
            crate::i18n::tr(&lang, "fix the base URL or model (is the server running?)"),
        )
    }

    /// Simentor Managed: decrypt the cached `9router` config, prove it with
    /// the same tiny live request, then persist the provider choice — the key
    /// itself stays encrypted at rest, never in Prefs.
    pub fn verify_and_accept_simentor(&mut self, app: &mut DesignApp, st: &mut PubgenState) -> bool {
        self.error = None;
        let lang = app.ui.language.clone();
        let Some(dir) = simentor_cache_dir() else {
            self.error = Some(crate::i18n::tr(&lang, "The app settings folder is unavailable.").to_string());
            return false;
        };
        let cfg = match simentor::creds::router_config(&dir) {
            Ok(c) => c,
            Err(e) => {
                self.error = Some(crate::i18n::tr(&lang, "Simentor: {e}").replace("{e}", &e.to_string()));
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
            crate::i18n::tr(&lang, "sign in, enroll this device, and fetch 9router config first"),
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
                let lang = app.ui.language.clone();
                self.error = Some(
                    crate::i18n::tr(&lang, "Setup check failed: {e} — {hint} and try again.")
                        .replace("{e}", &e.to_string())
                        .replace("{hint}", hint),
                );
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
        let lang = app.ui.language.clone();
        let signed_in = simentor::auth::signed_in();
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr(&lang, "Email:"));
            ui.add(egui::TextEdit::singleline(&mut self.email).hint_text("nama@bps.go.id").desired_width(180.0));
        });
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr(&lang, "Password:"));
            ui.add(egui::TextEdit::singleline(&mut self.password).password(true).desired_width(180.0));
        });
        let who = app.session.prefs.simentor_email.trim().to_string();
        let signed_in_line = if signed_in {
            crate::i18n::tr(&lang, "Signed in as {who}").replace("{who}", &who)
        } else {
            crate::i18n::tr(&lang, "Not signed in.").to_string()
        };
        ui.label(RichText::new(signed_in_line).size(10.0));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr(&lang, "Device:"));
            ui.add(egui::TextEdit::singleline(&mut self.device_label).desired_width(180.0));
        });
        if let Some(id) = &self.device_id {
            let slots = self
                .slots
                .map(|(a, m)| crate::i18n::tr(&lang, " · slot {a}/{m}").replace("{a}", &a.to_string()).replace("{m}", &m.to_string()))
                .unwrap_or_default();
            let line = crate::i18n::tr(&lang, "Registered device {id}{slots}").replace("{id}", &short_id(id)).replace("{slots}", &slots);
            ui.label(RichText::new(line).size(9.5));
        }
        ui.horizontal(|ui| {
            let can_login = !self.email.trim().is_empty() && !self.password.is_empty();
            if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Sign in & enroll device"), "", 0.0, 24.0, true, can_login).clicked() {
                self.run_login(app);
            }
            if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Fetch 9router config"), "", 0.0, 24.0, false, signed_in).clicked() {
                self.status = Some(simentor_fetch(&lang));
            }
            if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Sign out"), "", 0.0, 24.0, false, signed_in).clicked() {
                // Handoff §7: the session goes; the device key and cache stay so
                // already-downloaded credentials keep working offline.
                self.status = Some((
                    match simentor::auth::logout() {
                        Ok(()) => {
                            crate::i18n::tr(&lang, "Signed out. Cached credentials stay on this device; new fetches need a new sign-in.").to_string()
                        }
                        Err(e) => crate::i18n::tr(&lang, "Sign-out problem: {e}").replace("{e}", &e.to_string()),
                    },
                    true,
                ));
            }
            if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Unregister device"), "", 0.0, 24.0, false, signed_in && self.device_id.is_some()).clicked() {
                self.status = Some(match simentor::enroll::unregister(None) {
                    Ok(()) => {
                        self.device_id = None;
                        (
                            crate::i18n::tr(&lang, "Device unregistered: one slot is free and future downloads stop. Keys already downloaded stay usable until the provider key is rotated.")
                                .to_string(),
                            true,
                        )
                    }
                    Err(e) => (crate::i18n::tr(&lang, "Unregister failed: {e}").replace("{e}", &e.to_string()), false),
                });
            }
        });
        if let Some((msg, ok)) = &self.status {
            let color = if *ok { crate::theme::Tokens::get(ui.ctx()).success } else { crate::theme::Tokens::get(ui.ctx()).danger };
            ui.add(egui::Label::new(RichText::new(msg).size(10.0).color(color)).wrap());
        }
        self.credential_list(&lang, wants, ui);
        // Handoff §8.7: permanent, not only in a modal.
        ui.add(egui::Label::new(
            RichText::new(crate::i18n::tr(
                &lang,
                "Revoking a device, credential or Simentor account blocks future downloads only: a credential already downloaded stays usable until the provider key is rotated.",
            ))
            .size(9.5)
            .color(crate::theme::Tokens::get(ui.ctx()).warning),
        ).wrap());
    }

    /// Auto-enrol after login (handoff §8.2), then surface slot usage or the
    /// exact `409` text.
    fn run_login(&mut self, app: &mut DesignApp) {
        let lang = app.ui.language.clone();
        self.status = Some(match simentor::auth::login(&self.email, &self.password) {
            Ok(email) => {
                let _ = app.run("prefs.set", json!({ "simentorEmail": email }));
                self.after_login(&lang)
            }
            Err(e) => (login_error_text(&e, &lang), false),
        });
        self.password.clear();
    }

    fn after_login(&mut self, lang: &str) -> (String, bool) {
        match simentor::enroll::device_id().ok().flatten() {
            Some(id) => {
                self.device_id = Some(id);
                match simentor::enroll::list_mine() {
                    Ok(list) => {
                        self.slots = Some((list.active_device_count.unwrap_or(0), list.max_active_devices.unwrap_or(2)));
                        (crate::i18n::tr(lang, "Signed in. Click Fetch 9router config.").to_string(), true)
                    }
                    Err(e) => (
                        crate::i18n::tr(lang, "Signed in, but the device list failed: {e}").replace("{e}", &e.to_string()),
                        false,
                    ),
                }
            }
            None => match simentor::enroll::register(&self.device_label, env!("CARGO_PKG_VERSION")) {
                Ok(reg) => {
                    self.device_id = Some(reg.device_id);
                    self.slots = Some((reg.active_device_count.unwrap_or(1), reg.max_active_devices.unwrap_or(2)));
                    (crate::i18n::tr(lang, "Signed in and device enrolled. Click Fetch 9router config.").to_string(), true)
                }
                Err(e) => (login_error_text(&e, lang), false),
            },
        }
    }

    /// Cached `9router` config status (no decryption per frame).
    fn credential_list(&mut self, lang: &str, wants: &str, ui: &mut egui::Ui) {
        let Some(dir) = simentor_cache_dir() else { return };
        if !simentor::creds::has_cached_config(&dir) {
            ui.label(
                RichText::new(crate::i18n::tr(
                    lang,
                    "No 9router config cached yet for {wants} — sign in, enroll this device, then click Fetch 9router config.",
                )
                .replace("{wants}", wants))
                .size(9.5),
            );
            return;
        }
        ui.add_space(4.0);
        ui.label(RichText::new(crate::i18n::tr(lang, "9router config cached locally (encrypted) for {wants}.").replace("{wants}", wants)).size(9.5));
    }
}

/// The message for a status code (handoff §4.3): what the user can do next.
fn login_error_text(e: &simentor::Error, lang: &str) -> String {
    match e {
        simentor::Error::DeviceLimit => {
            crate::i18n::tr(lang, "At most 2 active devices. Revoke an old device in Simentor/Desktop Credential Manager.").to_string()
        }
        simentor::Error::NotConfigured => {
            crate::i18n::tr(lang, "Simentor is not configured: put appsettings.json (SupabaseUrl, PublishableKey) beside the executable.").to_string()
        }
        simentor::Error::Unavailable => crate::i18n::tr(lang, "This build has no Simentor support.").to_string(),
        other => crate::i18n::tr(lang, "Simentor: {e}").replace("{e}", &other.to_string()),
    }
}

fn short_id(id: &str) -> String {
    id.chars().take(8).collect()
}

/// Fetch and cache the shared `9router` config for this device.
pub(super) fn simentor_fetch(lang: &str) -> (String, bool) {
    let Some(dir) = simentor_cache_dir() else {
        return (crate::i18n::tr(lang, "Simentor is unavailable in this build.").to_string(), false);
    };
    match simentor::creds::fetch_and_cache(&dir) {
        Ok(cfg) => (
            crate::i18n::tr(lang, "9router config cached (v{version}, {url}).")
                .replace("{version}", &cfg.key_version.to_string())
                .replace("{url}", &cfg.proxy_url),
            true,
        ),
        Err(e) => (crate::i18n::tr(lang, "Fetch failed: {e}").replace("{e}", &e.to_string()), false),
    }
}

fn groq_pane(app: &mut DesignApp, st: &mut PubgenState, dialog: &mut AiSetupDialog, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr(&lang, "API key:"));
        let key_edit = egui::TextEdit::singleline(&mut dialog.groq_key).password(true).hint_text("gsk_…").desired_width(220.0);
        ui.add(key_edit);
        if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Refresh models"), "", 0.0, 24.0, false, true).clicked() {
            dialog.refresh_models();
        }
    });
    ui.hyperlink_to(crate::i18n::tr(&lang, "Get a free key"), "https://console.groq.com/keys");
    ui.label(RichText::new(crate::i18n::tr(&lang, "Key is stored locally in DesignCraft settings.")).size(10.0));

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr(&lang, "Model:"));
        if dialog.groq_models.is_empty() {
            ui.add(egui::TextEdit::singleline(&mut dialog.groq_model).hint_text("e.g. openai/gpt-oss-20b").desired_width(220.0));
        } else {
            crate::widgets::ComboBox::from_id_salt("pubgen_ai_groq_model")
                .selected_text(if dialog.groq_model.is_empty() { crate::i18n::tr(&lang, "Pick a model") } else { dialog.groq_model.as_str() })
                .width(280.0)
                .show_ui(ui, |ui| {
                    for m in &dialog.groq_models {
                        ui.selectable_value(&mut dialog.groq_model, m.clone(), m);
                    }
                });
        }
    });
    if let Some(err) = &dialog.groq_models_error {
        ui.label(RichText::new(err).size(10.0).color(crate::theme::Tokens::get(ui.ctx()).warning));
    }
    ui.add_space(4.0);
    // Honest lines (plan §3.1.0).
    ui.label(RichText::new(crate::i18n::tr(&lang, "Catalog text is sent to Groq's cloud.")).size(10.0));
    ui.label(RichText::new(crate::i18n::tr(&lang, "Free-tier limits: big jobs run slower, not blocked.")).size(10.0));

    ui.add_space(6.0);
    let can_use = !dialog.groq_key.trim().is_empty() && !dialog.groq_model.trim().is_empty();
    // The click runs one tiny live request against Groq (a second, at most) and either
    // arms AI or shows the provider error in the dialog.
    if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Use AI"), "", 0.0, 24.0, true, can_use).clicked() {
        dialog.verify_and_accept_groq(app, st);
    }
    if let Some(err) = &dialog.error {
        ui.add_space(4.0);
        ui.label(RichText::new(err).size(10.5).color(crate::theme::Tokens::get(ui.ctx()).danger));
    }
}

/// Simentor Managed pane: the shared sign-in/enroll/fetch rows, then the same
/// live "Use AI" proof with the `9router` config (`gpt-oss-120b`).
fn simentor_pane(app: &mut DesignApp, st: &mut PubgenState, dialog: &mut AiSetupDialog, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    if !simentor::online_available() {
        ui.label(RichText::new(crate::i18n::tr(&lang, "This build has no Simentor support (compile with --features ai-translate-online).")).size(10.0));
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
    ui.label(RichText::new(crate::i18n::tr(&lang, "AI Translate and Image Cover models are chosen by the 9router configuration from Simentor.")).size(10.0));
    if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Use AI"), "", 0.0, 24.0, true, dialog.simentor_ready).clicked() {
        dialog.verify_and_accept_simentor(app, st);
    }
    if !dialog.simentor_ready {
        ui.label(RichText::new(crate::i18n::tr(&lang, "Sign in, enroll this device, and click Fetch 9router config first.")).size(9.5));
    }
    if let Some(err) = &dialog.error {
        ui.add_space(4.0);
        ui.label(RichText::new(err).size(10.5).color(crate::theme::Tokens::get(ui.ctx()).danger));
    }
}

/// A custom OpenAI-compatible endpoint: base URL (scheme required, never guessed),
/// optional key, model — mirrored from `groq_pane` with the endpoint field added.
fn custom_pane(app: &mut DesignApp, st: &mut PubgenState, dialog: &mut AiSetupDialog, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    let presets = super::super::addons::addon_ai_presets();
    if !presets.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(crate::i18n::tr(&lang, "Add-on presets:")).size(10.0));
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
        ui.label(crate::i18n::tr(&lang, "Base URL:"));
        ui.add(egui::TextEdit::singleline(&mut dialog.custom_base_url).hint_text("https://api.example.com/v1").desired_width(220.0))
            .accessible_name(crate::i18n::tr(&lang, "Custom API base URL"));
    });
    ui.label(RichText::new(crate::i18n::tr(&lang, "Any OpenAI-compatible chat endpoint. The http:// or https:// scheme is required — it is never guessed.")).size(10.0));
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr(&lang, "API key:"));
        ui.add(egui::TextEdit::singleline(&mut dialog.custom_key).password(true).hint_text(crate::i18n::tr(&lang, "sk-… (empty if none)")).desired_width(220.0));
        if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Refresh models"), "", 0.0, 24.0, false, true).clicked() {
            dialog.refresh_custom_models();
        }
    });
    ui.label(RichText::new(crate::i18n::tr(&lang, "Key is stored locally in DesignCraft settings.")).size(10.0));

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr(&lang, "Model:"));
        if dialog.custom_models.is_empty() {
            ui.add(egui::TextEdit::singleline(&mut dialog.custom_model).hint_text("e.g. gpt-4o-mini").desired_width(220.0));
        } else {
            crate::widgets::ComboBox::from_id_salt("pubgen_ai_custom_model")
                .selected_text(if dialog.custom_model.is_empty() { crate::i18n::tr(&lang, "Pick a model") } else { dialog.custom_model.as_str() })
                .width(280.0)
                .show_ui(ui, |ui| {
                    for m in &dialog.custom_models {
                        ui.selectable_value(&mut dialog.custom_model, m.clone(), m);
                    }
                });
        }
    });
    if let Some(err) = &dialog.custom_models_error {
        ui.label(RichText::new(err).size(10.0).color(crate::theme::Tokens::get(ui.ctx()).warning));
    }
    ui.add_space(4.0);
    ui.label(RichText::new(crate::i18n::tr(&lang, "Catalog text is sent to this endpoint's server.")).size(10.0));

    ui.add_space(6.0);
    let base = dialog.custom_base_url.trim();
    let scheme_ok = base.starts_with("http://") || base.starts_with("https://");
    let can_use = scheme_ok && !dialog.custom_model.trim().is_empty();
    if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Use AI"), "", 0.0, 24.0, true, can_use).clicked() {
        dialog.verify_and_accept_custom(app, st);
    }
    if let Some(err) = &dialog.error {
        ui.add_space(4.0);
        ui.label(RichText::new(err).size(10.5).color(crate::theme::Tokens::get(ui.ctx()).danger));
    }
}

/// A local OpenAI-compatible server — Ollama (default), LM Studio, llama.cpp: base URL
/// and model only, no key.
fn local_pane(app: &mut DesignApp, st: &mut PubgenState, dialog: &mut AiSetupDialog, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr(&lang, "Base URL:"));
        ui.add(egui::TextEdit::singleline(&mut dialog.local_base_url).hint_text("http://localhost:11434/v1").desired_width(220.0))
            .accessible_name(crate::i18n::tr(&lang, "Local AI base URL"));
        if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Refresh models"), "", 0.0, 24.0, false, true).clicked() {
            dialog.refresh_local_models();
        }
    });
    ui.label(RichText::new(crate::i18n::tr(&lang, "Works with Ollama (default), LM Studio, llama.cpp — any local OpenAI-compatible /v1 endpoint. No API key needed; text never leaves this computer.")).size(10.0));

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr(&lang, "Model:"));
        if dialog.local_models.is_empty() {
            ui.add(egui::TextEdit::singleline(&mut dialog.local_model).hint_text(crate::i18n::tr(&lang, "e.g. qwen2.5:7b (ollama pull …)")).desired_width(220.0));
        } else {
            crate::widgets::ComboBox::from_id_salt("pubgen_ai_local_model")
                .selected_text(if dialog.local_model.is_empty() { crate::i18n::tr(&lang, "Pick a model") } else { dialog.local_model.as_str() })
                .width(280.0)
                .show_ui(ui, |ui| {
                    for m in &dialog.local_models {
                        ui.selectable_value(&mut dialog.local_model, m.clone(), m);
                    }
                });
        }
    });
    if let Some(err) = &dialog.local_models_error {
        ui.label(RichText::new(err).size(10.0).color(crate::theme::Tokens::get(ui.ctx()).warning));
    }

    ui.add_space(6.0);
    let base = dialog.local_base_url.trim();
    let scheme_ok = base.starts_with("http://") || base.starts_with("https://");
    let can_use = scheme_ok && !dialog.local_model.trim().is_empty();
    if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Use AI"), "", 0.0, 24.0, true, can_use).clicked() {
        dialog.verify_and_accept_local(app, st);
    }
    if let Some(err) = &dialog.error {
        ui.add_space(4.0);
        ui.label(RichText::new(err).size(10.5).color(crate::theme::Tokens::get(ui.ctx()).danger));
    }
}

fn offline_pane(app: &mut DesignApp, _st: &mut PubgenState, dialog: &mut AiSetupDialog, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    // Honest heading (Task 6): the NLLB offline path is a stub in every build, so this
    // pane is informational only — pick Groq, a custom endpoint, or a local server.
    ui.label(RichText::new(crate::i18n::tr(&lang, "Local model (NLLB) — not available in this build")).strong());
    match dialog.mem {
        Some(mem) => {
            ui.label(
                crate::i18n::tr(&lang, "RAM      {avail} GB available of {total} GB")
                    .replace("{avail}", &format!("{:.1}", mem.available as f64 / 1e9))
                    .replace("{total}", &format!("{:.1}", mem.total as f64 / 1e9)),
            );
            ui.label(crate::i18n::tr(&lang, "CPU      {n} logical cores").replace("{n}", &dialog.cores.to_string()));
            ui.label(crate::i18n::tr(&lang, "GPU      none detected (CPU inference)"));
        }
        None => {
            ui.label(crate::i18n::tr(&lang, "Hardware check unavailable."));
        }
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new(crate::i18n::tr(&lang, "The offline model cannot run in this build. Use Groq, a custom OpenAI-compatible API, or a local server (Ollama)."))
            .size(10.5)
            .color(crate::theme::Tokens::get(ui.ctx()).warning),
    );

    for opt in translate::models::MODEL_OPTIONS {
        ui.add_space(2.0);
        ui.label(
            crate::i18n::tr(&lang, "{model} · {download} GB download · {peak} GB peak")
                .replace("{model}", opt.label)
                .replace("{download}", &format!("{:.1}", opt.approx_bytes as f64 / 1e9))
                .replace("{peak}", &format!("{:.1}", opt.peak_ram_bytes as f64 / 1e9)),
        );
        let fit = dialog.mem.map(|mem| translate::models::fit(opt, &mem));
        if let (Some(fit), Some(mem)) = (fit, dialog.mem) {
            let est = translate::models::estimate_speed(opt, dialog.cores);
            let badge = match fit {
                translate::models::Fit::Fits => crate::i18n::tr(&lang, "fits"),
                translate::models::Fit::Tight => crate::i18n::tr(&lang, "tight"),
                translate::models::Fit::TooSmall => crate::i18n::tr(&lang, "needs more RAM"),
            };
            ui.label(
                RichText::new(
                    crate::i18n::tr(&lang, "Est. {tps} tokens/s — about {para} s per paragraph, {page} s per page   [{fit}]")
                        .replace("{tps}", &format!("{:.1}", est.tokens_per_sec))
                        .replace("{para}", &format!("{:.0}", est.per_paragraph_secs))
                        .replace("{page}", &format!("{:.0}", est.per_page_secs))
                        .replace("{fit}", badge),
                )
                .size(10.0),
            );
            let _ = mem;
        }
        ui.label(RichText::new(crate::i18n::tr(&lang, "Licence: CC-BY-NC-4.0 (non-commercial)")).size(10.0));
    }
}

/// BPS terminology editor: search, edit the three columns (Indonesian / AI draft /
/// official), add or remove rows, reset to the bundled asset and save the vocabulary as
/// the user's glossary (`prefs.pubgen_glossary_path`).
fn terminology_pane(app: &mut DesignApp, st: &mut PubgenState, dialog: &mut AiSetupDialog, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    ui.label(
        RichText::new(crate::i18n::tr(
            &lang,
            "Official terminology memory. Matching is case-insensitive and whole-cell only: \
             \"Luas Wilayah\" is replaced, \"Luas Wilayah (km²)\" still goes to the model. \
             Official English is what pages use; the AI column is kept for review.",
        ))
        .size(10.0),
    );
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr(&lang, "Search:"));
        ui.add(egui::TextEdit::singleline(&mut dialog.terms_filter).hint_text(crate::i18n::tr(&lang, "Indonesian or English")).desired_width(180.0))
            .accessible_name(crate::i18n::tr(&lang, "Search terminology"));
        if ui
            .button(crate::i18n::tr(&lang, "Add term"))
            .on_hover_text(crate::i18n::tr(&lang, "Add a row: fill the Indonesian term and the official English — the AI column stays empty for manually added terms."))
            .clicked()
        {
            dialog.terms.push(GlossaryTerm::default());
            dialog.terms_status = None;
        }
        if ui
            .button(crate::i18n::tr(&lang, "Collect Vocabulary"))
            .on_hover_text(crate::i18n::tr(&lang, "Walk every generated page and add its Indonesian words and phrases to this list with blank English: table headers, titles, note and source lines, and non-generic prose phrases."))
            .clicked()
        {
            let added = super::super::vocab::collect_document(app, st);
            st.glossary.terms.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.id.to_lowercase().cmp(&b.id.to_lowercase())));
            dialog.terms = st.glossary.terms.clone();
            dialog.terms_status = Some((
                if added == 0 {
                    crate::i18n::tr(&lang, "No new terms — the vocabulary already covers the document.").to_string()
                } else {
                    crate::i18n::tr(&lang, "Collected {count} new term(s) with blank English.").replace("{count}", &added.to_string())
                },
                true,
            ));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if ui
            .button(crate::i18n::tr(&lang, "Fill AI Drafts"))
            .on_hover_text(crate::i18n::tr(&lang, "Ask the AI for an English draft for every term whose AI and Official columns are empty (up to 200 per click). Your Official column stays under your control — drafts are review evidence only."))
            .clicked()
            && let Some((msg, ok)) = fill_blank_drafts(app, st, ui.ctx().clone())
        {
            dialog.terms_status = Some((msg, ok));
        }
        ui.checkbox(&mut st.auto_fill_ai_drafts, crate::i18n::tr(&lang, "Auto"))
            .on_hover_text(crate::i18n::tr(&lang, "On: after every collection run (generate, insert table, Excel import), blank terms are sent for an AI draft automatically."));
    });
    let needle = dialog.terms_filter.trim().to_lowercase();
    let mut remove: Option<usize> = None;
    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
        egui::Grid::new("pubgen_terminology_grid").num_columns(6).striped(true).show(ui, |ui| {
            ui.label(RichText::new(crate::i18n::tr(&lang, "Indonesian")).size(10.0).strong());
            ui.label(RichText::new(crate::i18n::tr(&lang, "AI English")).size(10.0).strong());
            ui.label(RichText::new(crate::i18n::tr(&lang, "Official English")).size(10.0).strong());
            ui.label(RichText::new(crate::i18n::tr(&lang, "Keep")).size(10.0).strong()).on_hover_text(
                crate::i18n::tr(&lang, "Tick to never translate this term: it is masked out of the AI request, a whole cell keeps the term as it is, and the prompt lists it under \"never translate\". Save keeps the tick."),
            );
            ui.label(RichText::new(crate::i18n::tr(&lang, "Seen")).size(10.0).strong());
            ui.label("");
            ui.end_row();
            for (idx, term) in dialog.terms.iter_mut().enumerate() {
                let hay = format!("{} {} {}", term.id, term.ai, term.official).to_lowercase();
                if !needle.is_empty() && !hay.contains(&needle) {
                    continue;
                }
                ui.add_sized([150.0, 22.0], egui::TextEdit::singleline(&mut term.id))
                    .accessible_name(crate::i18n::tr(&lang, "Term {n} Indonesian").replace("{n}", &(idx + 1).to_string()));
                ui.add_sized([130.0, 22.0], egui::TextEdit::singleline(&mut term.ai))
                    .accessible_name(crate::i18n::tr(&lang, "Term {n} AI English").replace("{n}", &(idx + 1).to_string()));
                ui.add_sized([150.0, 22.0], egui::TextEdit::singleline(&mut term.official))
                    .accessible_name(crate::i18n::tr(&lang, "Term {n} Official English").replace("{n}", &(idx + 1).to_string()));
                ui.checkbox(&mut term.keep, "").accessible_name(crate::i18n::tr(&lang, "Term {n} keep as is").replace("{n}", &(idx + 1).to_string()));
                ui.label(RichText::new(if term.count > 0 { term.count.to_string() } else { String::new() }).size(10.0).weak());
                if ui.small_button(crate::i18n::tr(&lang, "Remove")).clicked() {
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
            .button(crate::i18n::tr(&lang, "Import CSV…"))
            .on_hover_text(crate::i18n::tr(&lang, "Load a two-column glossary sheet (Indonesian, English); the English becomes the official column, Save writes them to the JSON."))
            .clicked()
        {
            let ctx = ui.ctx().clone();
            let lang_import = lang.clone();
            let _ = app.ask_open("glossary", crate::app::file_dialogs::Bound::App, move |_app, path| {
                super::super::with_state(&ctx, |st| {
                    if let Some(dialog) = &mut st.ai_dialog {
                        match std::fs::read_to_string(&path) {
                            Ok(content) => {
                                let imported = terms_from_csv(&content);
                                if imported.is_empty() {
                                    dialog.terms_status = Some((
                                        crate::i18n::tr(&lang_import, "No terms found in {path} — expected two columns: Indonesian, English.").replace("{path}", &path),
                                        false,
                                    ));
                                } else {
                                    let count = imported.len();
                                    let (added, updated) = merge_terms(&mut dialog.terms, imported);
                                    let msg = if added + updated == 0 {
                                        crate::i18n::tr(&lang_import, "The sheet's {count} term(s) already match the list.").replace("{count}", &count.to_string())
                                    } else {
                                        crate::i18n::tr(&lang_import, "Imported {added} new term(s) and set {updated} official translation(s) of {count} — Save to keep them.")
                                            .replace("{added}", &added.to_string())
                                            .replace("{updated}", &updated.to_string())
                                            .replace("{count}", &count.to_string())
                                    };
                                    dialog.terms_status = Some((msg, true));
                                }
                            }
                            Err(err) => dialog.terms_status = Some((
                                crate::i18n::tr(&lang_import, "Could not read {path}: {err}").replace("{path}", &path).replace("{err}", &err.to_string()),
                                false,
                            )),
                        }
                    }
                });
                Ok(serde_json::Value::Null)
            });
        }
        if ui
            .button(crate::i18n::tr(&lang, "Reset to bundled"))
            .on_hover_text(crate::i18n::tr(&lang, "Go back to the bundled glossary: official English is refilled from the asset (AI drafts and collected terms are kept); clears the custom path saved in preferences."))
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
            dialog.terms_status = Some((
                crate::i18n::tr(&lang, "Bundled terms restored ({count} official term(s)); AI drafts and collected terms are kept.")
                    .replace("{count}", &bundled.terms.len().to_string()),
                true,
            ));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Save…"), "", 0.0, 24.0, true, true).clicked() {
            // Content without an Indonesian term, or an empty list, never reaches the file.
            match glossary_save_error(&dialog.terms) {
                Some(err) => dialog.terms_status = Some((err, false)),
                None => {
                    st.glossary.terms = dialog.terms.clone();
                    let ctx = ui.ctx().clone();
                    let lang_save = lang.clone();
                    let _ = app.ask_save("bps_glossary.json", crate::app::file_dialogs::Bound::App, move |app, path| {
                        super::super::with_state(&ctx, |st| {
                            match st.glossary.save(std::path::Path::new(&path)) {
                                Ok(()) => {
                                    let _ = app.run("prefs.set", json!({"pubgenGlossaryPath": path}));
                                    st.glossary_loaded = true;
                                    if let Some(dialog) = &mut st.ai_dialog {
                                        dialog.terms_status = Some((
                                            crate::i18n::tr(&lang_save, "Saved {count} term(s) to {path}.")
                                                .replace("{count}", &st.glossary.terms.len().to_string())
                                                .replace("{path}", &path),
                                            true,
                                        ));
                                    }
                                }
                                Err(err) => {
                                    if let Some(dialog) = &mut st.ai_dialog {
                                        dialog.terms_status = Some((
                                            crate::i18n::tr(&lang_save, "Could not save: {err}").replace("{err}", &err.to_string()),
                                            false,
                                        ));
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
        ui.label(RichText::new(crate::i18n::tr(&lang, "Importing and saving terminology need the desktop app.")).size(10.0));
    });
    if let Some((msg, ok)) = &dialog.terms_status {
        let color = if *ok { crate::theme::Tokens::get(ui.ctx()).success } else { crate::theme::Tokens::get(ui.ctx()).danger };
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
    let lang = app.ui.language.clone();
    let Some(config) = backend_config_from_prefs(app) else {
        return Some((crate::i18n::tr(&lang, "Configure the AI provider first: click 'AI Translator' to set one up.").to_string(), false));
    };
    let blanks: Vec<String> = st
        .glossary
        .terms
        .iter()
        .filter(|t| t.official.trim().is_empty() && t.ai.trim().is_empty() && !t.id.trim().is_empty())
        .map(|t| t.id.clone())
        .collect();
    if blanks.is_empty() {
        return Some((crate::i18n::tr(&lang, "No blank terms — every term already has an AI draft or an official English.").to_string(), true));
    }
    let units: Vec<(String, String)> = blanks.iter().take(200).cloned().map(|id| (id.clone(), id)).collect();
    let requested = units.len();
    let remaining = blanks.len().saturating_sub(200);
    let more = if remaining > 0 {
        crate::i18n::tr(&lang, " ({count} more after this)").replace("{count}", &remaining.to_string())
    } else {
        String::new()
    };
    let msg = crate::i18n::tr(&lang, "Requesting AI drafts for {count} term(s){more}…")
        .replace("{count}", &requested.to_string())
        .replace("{more}", &more);
    st.translate_job = Some(TranslateJob::spawn_drafts(&config, units, st.glossary.prompt_pairs(), ctx));
    st.header_status = Some((msg.clone(), true));
    Some((msg, true))
}

/// Render the modal, when open. Called from the panel's `show`.
pub fn dialog_ui(app: &mut DesignApp, st: &mut PubgenState, ui: &mut egui::Ui) {
    let Some(mut dialog) = st.ai_dialog.take() else { return };
    let lang = app.ui.language.clone();
    let mut open = true;
    let mut closed_by_x = false;
    super::super::dialogs::dialog_window(
        ui.ctx(),
        crate::i18n::tr(&lang, "Translate with AI — setup"),
        crate::i18n::is_rtl(&app.ui.language),
        false,
        &mut open,
        460.0,
        |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut dialog.tab, DIALOG_TAB_SETUP, crate::i18n::tr(&lang, "Setup"));
                ui.selectable_value(&mut dialog.tab, DIALOG_TAB_TERMINOLOGY, crate::i18n::tr(&lang, "Terminology"));
            });
            ui.separator();

            if dialog.tab == DIALOG_TAB_TERMINOLOGY {
                terminology_pane(app, st, &mut dialog, ui);
                ui.separator();
                ui.horizontal(|ui| {
                    if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Close"), "", 0.0, 24.0, false, true).clicked() {
                        closed_by_x = true;
                    }
                });
                // Keep the live in-memory glossary updated with dialog edits immediately
                st.glossary.terms = dialog.terms.clone();
                return;
            }

            ui.horizontal(|ui| {
                ui.radio_value(&mut dialog.provider, PROVIDER_GROQ, crate::i18n::tr(&lang, "Online — Groq (free account)"));
                ui.radio_value(&mut dialog.provider, PROVIDER_CUSTOM, crate::i18n::tr(&lang, "Custom API (OpenAI-compatible)"));
            });
            ui.horizontal(|ui| {
                ui.radio_value(&mut dialog.provider, PROVIDER_LOCAL, crate::i18n::tr(&lang, "Local AI (Ollama, LM Studio…)"));
                ui.radio_value(&mut dialog.provider, PROVIDER_SIMENTOR, crate::i18n::tr(&lang, "Simentor Managed (@bps.go.id)"));
            });
            ui.horizontal(|ui| {
                ui.radio_value(&mut dialog.provider, PROVIDER_OFFLINE, crate::i18n::tr(&lang, "Offline on this computer"));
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
                if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Close"), "", 0.0, 24.0, false, true).clicked() {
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
