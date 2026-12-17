//! The Simentor project endpoint the handoff §2 defines: `appsettings.json` beside
//! the executable,
//!
//! ```json
//! { "SupabaseUrl": "https://<ref>.supabase.co", "PublishableKey": "sb_publishable_..." }
//! ```
//!
//! with a developer fallback to `SIMENTOR_URL` / `SIMENTOR_ANON_KEY` (process env,
//! then `.env`) so a source checkout runs without shipping a config file. Only the
//! publishable/anon key is ever read: the desktop never holds a `service_role` key.
//! HTTPS is required; plain HTTP is accepted for loopback only (local stacks).

use crate::{Error, Result};

/// The config file name, beside the executable (and the working directory).
pub const SETTINGS_FILE: &str = "appsettings.json";

/// The configured project URL (no trailing slash) and publishable key.
///
/// Priority: runtime `appsettings.json` (beside exe or CWD) -> runtime env / `.env` ->
/// compile-time embedded config baked in by `build.rs` (for Store/MSIX builds).
pub fn endpoints() -> Result<(String, String)> {
    resolve_endpoints(from_settings_files(), from_env(), from_embedded())
}

fn resolve_endpoints(file_cfg: Option<(String, String)>, env_cfg: (String, String), embedded_cfg: (String, String)) -> Result<(String, String)> {
    let (mut url, mut key) = file_cfg.unwrap_or_default();
    if url.is_empty() || key.is_empty() {
        let (env_url, env_key) = env_cfg;
        url = if url.is_empty() { env_url } else { url };
        key = if key.is_empty() { env_key } else { key };
    }
    if url.is_empty() || key.is_empty() {
        let (emb_url, emb_key) = embedded_cfg;
        url = if url.is_empty() { emb_url } else { url };
        key = if key.is_empty() { emb_key } else { key };
    }
    if url.is_empty() || key.is_empty() {
        return Err(Error::NotConfigured);
    }
    while url.ends_with('/') {
        url.pop();
    }
    if !url.starts_with("https://") && !is_loopback_http(&url) {
        return Err(Error::NotConfigured);
    }
    Ok((url, key))
}

fn from_embedded() -> (String, String) {
    let url = option_env!("SIMENTOR_EMBED_URL").unwrap_or_default().trim().to_string();
    let key = option_env!("SIMENTOR_EMBED_KEY").unwrap_or_default().trim().to_string();
    (url, key)
}

/// `appsettings.json` from the executable's folder, then the working directory.
fn from_settings_files() -> Option<(String, String)> {
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        dirs.push(dir.to_path_buf());
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd);
    }
    dirs.into_iter().find_map(|dir| {
        let text = std::fs::read_to_string(dir.join(SETTINGS_FILE)).ok()?;
        parse_settings(&text)
    })
}

/// `SupabaseUrl` + `PublishableKey`, also accepting the snake_case spellings and the
/// legacy `AnonKey` name. Both must be non-empty or the file is no configuration.
pub fn parse_settings(text: &str) -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let field =
        |names: &[&str]| names.iter().find_map(|n| v.get(n).and_then(|f| f.as_str())).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let url = field(&["SupabaseUrl", "supabaseUrl", "supabase_url", "Url"])?;
    let key = field(&["PublishableKey", "publishableKey", "publishable_key", "AnonKey", "anonKey"])?;
    Some((url, key))
}

fn from_env() -> (String, String) {
    let mut url = std::env::var("SIMENTOR_URL").unwrap_or_default();
    let mut key = std::env::var("SIMENTOR_ANON_KEY").unwrap_or_default();
    if url.is_empty() {
        url = std::env::var("VITE_SUPABASE_URL").unwrap_or_default();
    }
    if url.is_empty() {
        url = std::env::var("SUPABASE_URL").unwrap_or_default();
    }
    if key.is_empty() {
        key = std::env::var("VITE_SUPABASE_ANON_KEY").unwrap_or_default();
    }
    if key.is_empty() {
        key = std::env::var("SUPABASE_ANON_KEY").unwrap_or_default();
    }
    if (url.is_empty() || key.is_empty())
        && let Ok(content) = std::fs::read_to_string(".env")
    {
        let mut vite_url = String::new();
        let mut vite_key = String::new();
        let mut supa_url = String::new();
        let mut supa_key = String::new();
        for line in content.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim();
                let v = v.trim().trim_matches('"').trim_matches('\'').trim();
                if url.is_empty() && k.eq_ignore_ascii_case("SIMENTOR_URL") {
                    url = v.to_string();
                } else if key.is_empty() && k.eq_ignore_ascii_case("SIMENTOR_ANON_KEY") {
                    key = v.to_string();
                } else if vite_url.is_empty() && k.eq_ignore_ascii_case("VITE_SUPABASE_URL") {
                    vite_url = v.to_string();
                } else if vite_key.is_empty() && k.eq_ignore_ascii_case("VITE_SUPABASE_ANON_KEY") {
                    vite_key = v.to_string();
                } else if supa_url.is_empty() && k.eq_ignore_ascii_case("SUPABASE_URL") {
                    supa_url = v.to_string();
                } else if supa_key.is_empty() && k.eq_ignore_ascii_case("SUPABASE_ANON_KEY") {
                    supa_key = v.to_string();
                }
            }
        }
        if url.is_empty() {
            url = if vite_url.is_empty() { supa_url } else { vite_url };
        }
        if key.is_empty() {
            key = if vite_key.is_empty() { supa_key } else { vite_key };
        }
    }
    (url.trim().to_string(), key.trim().to_string())
}

fn is_loopback_http(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else { return false };
    let host = rest.split(['/', ':']).next().unwrap_or_default();
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_file_accepts_the_documented_and_legacy_names() {
        let (u, k) = parse_settings(r#"{"SupabaseUrl":"https://abc.supabase.co","PublishableKey":"sb_publishable_x"}"#).unwrap();
        assert_eq!(u, "https://abc.supabase.co");
        assert_eq!(k, "sb_publishable_x");
        assert!(parse_settings(r#"{"supabase_url":"https://abc.supabase.co","anonKey":"anon"}"#).is_some());
        // Half a configuration is no configuration: it must not silently pass.
        assert!(parse_settings(r#"{"SupabaseUrl":"https://abc.supabase.co"}"#).is_none());
        assert!(parse_settings(r#"{"SupabaseUrl":"","PublishableKey":"k"}"#).is_none());
        assert!(parse_settings("not json").is_none());
    }

    #[test]
    fn https_is_required_except_on_loopback() {
        assert!(is_loopback_http("http://localhost:54321"));
        assert!(is_loopback_http("http://127.0.0.1:54321"));
        assert!(!is_loopback_http("http://abc.supabase.co"), "plain HTTP off loopback is refused");
        assert!(!is_loopback_http("https://abc.supabase.co"));
    }

    #[test]
    fn missing_configuration_is_an_error_not_a_guess() {
        // Only probed when this checkout has no config of its own.
        if endpoints().is_ok() {
            return;
        }
        assert!(matches!(endpoints(), Err(Error::NotConfigured)));
    }

    #[test]
    fn resolve_endpoints_falls_back_to_embedded_and_prefers_runtime_overrides() {
        let embedded = ("https://embedded.supabase.co/".to_string(), "sb_publishable_emb".to_string());
        let (u, k) = resolve_endpoints(None, (String::new(), String::new()), embedded.clone()).unwrap();
        assert_eq!(u, "https://embedded.supabase.co");
        assert_eq!(k, "sb_publishable_emb");

        let env = ("https://env.supabase.co".to_string(), "sb_publishable_env".to_string());
        let (u, k) = resolve_endpoints(None, env.clone(), embedded.clone()).unwrap();
        assert_eq!(u, "https://env.supabase.co");
        assert_eq!(k, "sb_publishable_env");

        let file = Some(("https://file.supabase.co".to_string(), "sb_publishable_file".to_string()));
        let (u, k) = resolve_endpoints(file, env, embedded).unwrap();
        assert_eq!(u, "https://file.supabase.co");
        assert_eq!(k, "sb_publishable_file");

        assert!(matches!(
            resolve_endpoints(None, (String::new(), String::new()), (String::new(), "only_key".into())),
            Err(Error::NotConfigured)
        ));
    }
}
