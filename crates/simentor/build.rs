//! Embeds Simentor's non-secret Supabase project endpoint (`SupabaseUrl` and
//! `PublishableKey`) into the binary at build time when configured via env vars
//! (`SIMENTOR_URL` / `SIMENTOR_ANON_KEY`, or `VITE_SUPABASE_*`), a local
//! `appsettings.json`, or a workspace `.env`.
//!
//! Runtime `appsettings.json` and env vars still override these embedded values.

use std::path::{Path, PathBuf};

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn parse_settings_json(text: &str) -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let field =
        |names: &[&str]| names.iter().find_map(|n| v.get(n).and_then(|f| f.as_str())).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let url = field(&["SupabaseUrl", "supabaseUrl", "supabase_url", "Url"])?;
    let key = field(&["PublishableKey", "publishableKey", "publishable_key", "AnonKey", "anonKey"])?;
    Some((url, key))
}

fn parse_dotenv(text: &str) -> (String, String) {
    let mut url = String::new();
    let mut key = String::new();
    let mut vite_url = String::new();
    let mut vite_key = String::new();
    let mut supa_url = String::new();
    let mut supa_key = String::new();
    for line in text.lines() {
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
    (url, key)
}

fn is_valid_endpoint_url(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let host = rest.split(['/', ':']).next().unwrap_or_default();
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

fn resolve_from_files(root: &Path) -> Option<(String, String)> {
    for rel in ["packaging/windows/appsettings.json", "appsettings.json"] {
        let path = root.join(rel);
        println!("cargo:rerun-if-changed={}", path.display());
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Some((u, k)) = parse_settings_json(&text)
        {
            return Some((u, k));
        }
    }
    let dotenv = root.join(".env");
    println!("cargo:rerun-if-changed={}", dotenv.display());
    if let Ok(text) = std::fs::read_to_string(&dotenv) {
        let (u, k) = parse_dotenv(&text);
        if !u.is_empty() && !k.is_empty() {
            return Some((u, k));
        }
    }
    None
}

fn main() {
    for var in ["SIMENTOR_URL", "SIMENTOR_ANON_KEY", "VITE_SUPABASE_URL", "VITE_SUPABASE_ANON_KEY", "SUPABASE_URL", "SUPABASE_ANON_KEY"] {
        println!("cargo:rerun-if-env-changed={var}");
    }

    let manifest_dir = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let root = manifest_dir.join("../..");

    let mut url = non_empty_env("SIMENTOR_URL")
        .or_else(|| non_empty_env("VITE_SUPABASE_URL"))
        .or_else(|| non_empty_env("SUPABASE_URL"))
        .unwrap_or_default();
    let mut key = non_empty_env("SIMENTOR_ANON_KEY")
        .or_else(|| non_empty_env("VITE_SUPABASE_ANON_KEY"))
        .or_else(|| non_empty_env("SUPABASE_ANON_KEY"))
        .unwrap_or_default();

    if (url.is_empty() || key.is_empty())
        && let Some((f_url, f_key)) = resolve_from_files(&root)
    {
        if url.is_empty() {
            url = f_url;
        }
        if key.is_empty() {
            key = f_key;
        }
    }

    while url.ends_with('/') {
        url.pop();
    }

    if !url.is_empty() && !key.is_empty() && is_valid_endpoint_url(&url) {
        println!("cargo:rustc-env=SIMENTOR_EMBED_URL={url}");
        println!("cargo:rustc-env=SIMENTOR_EMBED_KEY={key}");
    }
}
