//! AI translation for Pubgen:
//! the setup dialog, the background translate job, the glossary/pairing helpers,
//! and page-targeted in-place translation of generated RXX / table pages.

mod glossary;
mod setup_dialog;
#[cfg(test)]
mod tests;
mod translate_job;

pub(crate) use glossary::push_groq_quota_popup;
pub use glossary::{
    BpsGlossary, GlossaryTerm, alias_en, apply_glossary_corrections, en_text, glossary_save_error, groq_quota_suffix, merge_terms, pair_cells,
    same_words, slice_signature, terms_from_csv, translatable_cell, translated_body_rtf, write_plain_rtf,
};
pub use setup_dialog::{AiSetupDialog, dialog_ui, fill_blank_drafts};
pub(crate) use setup_dialog::{SimentorFields, simentor_cache_dir};
pub use translate_job::{
    PageTarget, TablePageTarget, TranslateJob, apply_page_result, apply_table_page_result, collect_page_units, collect_table_page_units,
    collect_translation_units, collect_untranslated_review_targets, detect_page_target, detect_table_page_target, execute_fix_terms,
    execute_translate_selected_page, execute_translate_table_range, execute_translate_untranslated_reviews, extract_table_title_parts,
    translate_note_item,
};

use egui::RichText;

use super::PubgenState;
use crate::DesignApp;
use designcraft_simentor as simentor;
use designcraft_translate as translate;

pub const PROVIDER_OFFLINE: usize = 0;
pub const PROVIDER_GROQ: usize = 1;
pub const PROVIDER_CUSTOM: usize = 2;
pub const PROVIDER_LOCAL: usize = 3;
pub const PROVIDER_SIMENTOR: usize = 4;

/// Default fallback model routed through Simentor's `9router` proxy when the
/// server reply does not specify `ai_translate_model`.
pub const SIMENTOR_TRANSLATE_MODEL: &str = "gpt-oss-120b";

/// Resolve the AI translate model from `9router` config (falling back to [`SIMENTOR_TRANSLATE_MODEL`]).
pub(super) fn simentor_translate_model(cfg: &simentor::creds::RouterConfig) -> String {
    let m = cfg.ai_translate_model.trim();
    if m.is_empty() { SIMENTOR_TRANSLATE_MODEL.to_string() } else { m.to_string() }
}

/// Normalize a `9router` `proxy_url` into an OpenAI-compatible `/v1` base URL.
pub(super) fn router_v1_url(proxy_url: &str) -> String {
    let trimmed = proxy_url.trim().trim_end_matches('/');
    if trimmed.ends_with("/v1") { trimmed.to_string() } else { format!("{trimmed}/v1") }
}

/// The user-facing name of a provider id ("groq"/"custom"/"local"/"simentor"): status lines and
/// the quota popup say which backend actually ran.
pub(crate) fn provider_label(provider: &str) -> &'static str {
    match provider {
        "groq" => "Groq",
        "custom" => "Custom API",
        "local" => "Local AI",
        "simentor" => "Simentor",
        _ => "AI",
    }
}

pub(crate) const DIALOG_TAB_SETUP: usize = 0;
pub(crate) const DIALOG_TAB_TERMINOLOGY: usize = 1;

// ---------------------------------------------------------------------------

/// The backend the panel should use right now: the provider id, its credentials and
/// the endpoint every provider speaks (OpenAI-compatible chat completions). Owned by
/// the job, so it derives `Clone`.
#[derive(Clone)]
pub struct BackendConfig {
    pub provider: String,
    pub key: String,
    pub model: String,
    pub base_url: String,
}

impl std::fmt::Debug for BackendConfig {
    /// Redacted on purpose: a derived `Debug` would print the API key, and one future log
    /// line (`{:?}`) must not be able to leak it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let key = if self.key.is_empty() { "" } else { "<redacted>" };
        f.debug_struct("BackendConfig")
            .field("provider", &self.provider)
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .field("key", &key)
            .finish()
    }
}

/// Helper to read Groq credentials from engine Prefs, falling back to process env
/// or a local `.env` file (same pattern as Cloudflare in `ai_cover.rs`).
pub fn get_groq_credentials(prefs: &designcraft_engine::Prefs) -> (String, String) {
    let mut key = prefs.translation_groq_api_key.trim().to_string();
    let mut model = prefs.translation_groq_model.trim().to_string();

    if key.is_empty()
        && let Ok(v) = std::env::var("GROQ_API_KEY").or_else(|_| std::env::var("GROQ_KEY"))
    {
        key = v.trim().to_string();
    }
    if model.is_empty()
        && let Ok(v) = std::env::var("GROQ_MODEL")
    {
        model = v.trim().to_string();
    }

    if (key.is_empty() || model.is_empty())
        && let Ok(content) = std::fs::read_to_string(".env")
    {
        for line in content.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim();
                let v = v.trim().trim_matches('"').trim_matches('\'').trim();
                if key.is_empty() && (k.eq_ignore_ascii_case("GROQ_API_KEY") || k.eq_ignore_ascii_case("GROQ_KEY")) {
                    key = v.to_string();
                } else if model.is_empty() && k.eq_ignore_ascii_case("GROQ_MODEL") {
                    model = v.to_string();
                }
            }
        }
    }

    if model.is_empty() {
        model = "llama-3.3-70b-versatile".to_string();
    }
    (key, model)
}

/// The backend the panel should use right now from the persisted prefs. `None` when
/// the selected provider is not configured; never falls back to a different provider.
pub fn backend_config_from_prefs(app: &DesignApp) -> Option<BackendConfig> {
    let p = &app.session.prefs;
    let (env_groq_key, env_groq_model) = get_groq_credentials(p);
    let selected_provider = match p.translation_provider.as_str() {
        "groq" => "groq",
        "custom" => "custom",
        "local" => "local",
        "simentor" => "simentor",
        _ => {
            if !env_groq_key.is_empty() {
                "groq"
            } else {
                p.translation_provider.as_str()
            }
        }
    };
    let cfg = match selected_provider {
        "groq" => BackendConfig {
            provider: "groq".into(),
            key: if !p.translation_groq_api_key.trim().is_empty() { p.translation_groq_api_key.trim().to_string() } else { env_groq_key },
            model: if !p.translation_groq_model.trim().is_empty() { p.translation_groq_model.trim().to_string() } else { env_groq_model },
            base_url: "https://api.groq.com/openai/v1".into(),
        },
        "custom" => BackendConfig {
            provider: "custom".into(),
            key: p.translation_custom_api_key.trim().to_string(),
            model: p.translation_custom_model.trim().to_string(),
            base_url: p.translation_custom_base_url.trim().trim_end_matches('/').to_string(),
        },
        "local" => BackendConfig {
            provider: "local".into(),
            key: String::new(),
            model: p.translation_local_model.trim().to_string(),
            base_url: if p.translation_local_base_url.trim().is_empty() {
                "http://localhost:11434/v1".to_string()
            } else {
                p.translation_local_base_url.trim().trim_end_matches('/').to_string()
            },
        },
        "simentor" => {
            let (key, model, base_url) = match simentor_cache_dir() {
                Some(dir) => match simentor::creds::router_config(&dir) {
                    Ok(cfg) => (cfg.api_key.clone(), simentor_translate_model(&cfg), router_v1_url(&cfg.proxy_url)),
                    Err(e) => {
                        log::warn!("ai-translate: simentor router_config failed: {e}");
                        (String::new(), String::new(), String::new())
                    }
                },
                None => {
                    log::warn!("ai-translate: simentor_cache_dir unavailable");
                    (String::new(), String::new(), String::new())
                }
            };
            BackendConfig { provider: "simentor".into(), key, model, base_url }
        }
        // NLLB is a stub; resolving it would promise a backend that cannot run.
        _ => return None,
    };
    // Simentor Managed: the key is decrypted from the per-device ciphertext cache
    // right here, at job-spawn time, and never persisted. Unconfigured (no cache,
    // wrong device, stub build) resolves to None — never a fallback to Groq.
    if cfg.provider == "simentor" && cfg.key.is_empty() {
        log::warn!("ai-translate: simentor backend rejected (empty key)");
        return None;
    }
    if cfg.model.is_empty() || cfg.base_url.is_empty() {
        log::warn!(
            "ai-translate: backend rejected (provider={} model_empty={} base_url_empty={})",
            cfg.provider,
            cfg.model.is_empty(),
            cfg.base_url.is_empty()
        );
        return None;
    }
    if !cfg.base_url.starts_with("http://") && !cfg.base_url.starts_with("https://") {
        return None;
    }
    if cfg.provider == "groq" && cfg.key.is_empty() {
        return None;
    }
    if !translate::online_available() {
        return None;
    }
    Some(cfg)
}

/// Compact status row (armed state): provider, Configure…, progress, Cancel.
pub fn header_status_row(app: &DesignApp, st: &mut PubgenState, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    ui.horizontal(|ui| {
        let provider = provider_label(&app.session.prefs.translation_provider);
        ui.add(egui::Label::new(RichText::new(crate::i18n::tr(&lang, "Translate with AI ({provider}) — ready").replace("{provider}", provider)).size(10.5)).wrap());
        if let Some(job) = &st.translate_job
            && !job.finished
        {
            if job.total > 0 {
                let frac = job.done as f32 / job.total.max(1) as f32;
                ui.add(egui::ProgressBar::new(frac).show_percentage().desired_width(120.0));
            }
            if crate::widgets::action_button(ui, crate::i18n::tr(&lang, "Cancel"), "", 0.0, 24.0, false, true).clicked() {
                job.cancel();
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Page-targeted translation (select a generated RXX page, translate in place)
// ---------------------------------------------------------------------------
