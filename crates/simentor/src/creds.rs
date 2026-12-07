//! `9router` shared configuration fetch, local encrypted cache, and read-at-use.
//!
//! 9router handoff §2B & §3: `service-credentials` (`fetch_mine`) returns
//! `{ success: true, config: { proxy_url, api_key, key_version, updated_at } }`.
//! The config is stored encrypted at rest with a 32-byte key kept in the OS
//! vault (Windows Credential Manager / DPAPI), and `api_key` exists in caller
//! memory only at use time.

use std::path::Path;

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use serde_json::Value;

use crate::{Error, Result, auth, client, enroll, vault};

/// The cache file name inside the app settings directory.
pub const CACHE_FILE: &str = "simentor_credentials.json";
/// The vault entry holding the cache's own encryption key (32 random bytes).
pub const CACHE_KEY_ENTRY: &str = "cache_key";
/// Current cache envelope version (version 3 = 9router config).
const CACHE_VERSION: u64 = 3;

/// Shared `9router` configuration fetched for this enrolled device.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct RouterConfig {
    pub proxy_url: String,
    pub api_key: String,
    pub ai_translate_model: String,
    pub ai_cover_image_model: String,
    pub key_version: i64,
    pub updated_at: String,
    pub cached_at: i64,
}

/// Fetch the shared `9router` configuration for this active device and cache it
/// encrypted at rest.
pub fn fetch_and_cache(settings_dir: &Path) -> Result<RouterConfig> {
    let token = auth::access_token()?;
    let device_id = enroll::device_id()?.ok_or_else(|| Error::NotFound("this device is not registered — sign in again".into()))?;
    let reply =
        client::post("/functions/v1/service-credentials", &serde_json::json!({ "action": "fetch_mine", "device_id": device_id }), Some(&token))?;
    let cfg = parse_fetch_reply(&reply)?;
    write_cache(settings_dir, &cfg)?;
    Ok(cfg)
}

/// Parse and validate the `fetch_mine` reply (`config: { proxy_url, api_key, ... }`).
pub fn parse_fetch_reply(reply: &Value) -> Result<RouterConfig> {
    let cfg = reply.get("config").ok_or_else(|| Error::Cache("server reply carried no 9router config".into()))?;
    let get_str = |k: &str| cfg.get(k).and_then(|v| v.as_str()).unwrap_or_default().trim().to_string();
    let proxy_url = get_str("proxy_url").trim_end_matches('/').to_string();
    let api_key = get_str("api_key");
    if proxy_url.is_empty() || (!proxy_url.starts_with("https://") && !is_loopback_http(&proxy_url)) {
        return Err(Error::Cache("9router config has an invalid or missing proxy_url".into()));
    }
    if api_key.is_empty() {
        return Err(Error::Cache("9router config has an empty api_key".into()));
    }
    let ai_translate_model = get_str("ai_translate_model");
    let ai_cover_image_model = get_str("ai_cover_image_model");
    let key_version = cfg.get("key_version").and_then(|v| v.as_i64()).unwrap_or(1);
    let updated_at = get_str("updated_at");
    let cached_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    Ok(RouterConfig { proxy_url, api_key, ai_translate_model, ai_cover_image_model, key_version, updated_at, cached_at })
}

fn is_loopback_http(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else { return false };
    let host = rest.split(['/', ':']).next().unwrap_or_default();
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

/// Cheap existence check for the UI (no decryption per frame).
pub fn has_cached_config(settings_dir: &Path) -> bool {
    settings_dir.join(CACHE_FILE).is_file()
}

/// Read and decrypt the cached `9router` configuration in memory for immediate use.
pub fn router_config(settings_dir: &Path) -> Result<RouterConfig> {
    let cfg = read_cache(settings_dir)?;
    if cfg.proxy_url.trim().is_empty() || cfg.api_key.trim().is_empty() {
        return Err(Error::Cache("cached 9router config is incomplete — fetch again".into()));
    }
    Ok(cfg)
}

// ---------------------------------------------------------------------------
// Cache at rest: AEAD with a key held in the OS vault (handoff §3)
// ---------------------------------------------------------------------------

fn write_cache(settings_dir: &Path, cfg: &RouterConfig) -> Result<()> {
    let doc = serde_json::to_string(cfg).map_err(|e| Error::Cache(e.to_string()))?;
    let sealed = seal_local(doc.as_bytes())?;
    let path = settings_dir.join(CACHE_FILE);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::Cache(e.to_string()))?;
    }
    std::fs::write(&path, sealed.to_string()).map_err(|e| Error::Cache(e.to_string()))?;
    Ok(())
}

fn read_cache(settings_dir: &Path) -> Result<RouterConfig> {
    let text = std::fs::read_to_string(settings_dir.join(CACHE_FILE)).map_err(|e| Error::Cache(e.to_string()))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| Error::Cache(e.to_string()))?;
    if v.get("version").and_then(|n| n.as_u64()) != Some(CACHE_VERSION) {
        return Err(Error::Cache("legacy or incompatible Simentor cache — fetch 9router config again".into()));
    }
    let plain = open_local(&v)?;
    serde_json::from_slice::<RouterConfig>(&plain).map_err(|e| Error::Cache(e.to_string()))
}

/// AEAD envelope: `{"version":3,"nonce":b64,"data":b64}`, key in the vault.
fn seal_local(plain: &[u8]) -> Result<Value> {
    let key = cache_key()?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&key));
    let mut nonce_bytes = [0u8; 12];
    getrandom::fill(&mut nonce_bytes).map_err(|e| Error::Vault(format!("no random source: {e}")))?;
    let data = cipher.encrypt(Nonce::from_slice(&nonce_bytes), plain).map_err(|_| Error::Cache("cannot encrypt the cache".into()))?;
    Ok(serde_json::json!({ "version": CACHE_VERSION, "nonce": crate::crypto_b64(&nonce_bytes), "data": crate::crypto_b64(&data) }))
}

fn open_local(v: &Value) -> Result<Vec<u8>> {
    let field = |k: &str| v.get(k).and_then(|f| f.as_str()).unwrap_or_default().to_string();
    let nonce = decode(&field("nonce"))?;
    let data = decode(&field("data"))?;
    if nonce.len() != 12 {
        return Err(Error::Cache("the cache nonce has the wrong length".into()));
    }
    let key = cache_key()?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&key));
    cipher.decrypt(Nonce::from_slice(&nonce), data.as_slice()).map_err(|_| Error::Cache("cannot decrypt the cache on this device".into()))
}

/// The cache key: 32 random bytes in the vault, created on first use.
fn cache_key() -> Result<[u8; 32]> {
    if let Some(stored) = vault::get(CACHE_KEY_ENTRY)? {
        let raw = decode(&stored)?;
        return raw.try_into().map_err(|_| Error::Vault("the stored cache key has the wrong length".into()));
    }
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|e| Error::Vault(format!("no random source: {e}")))?;
    vault::set(CACHE_KEY_ENTRY, &crate::crypto_b64(&key))?;
    Ok(key)
}

fn decode(text: &str) -> Result<Vec<u8>> {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.decode(text).map_err(|e| Error::Crypto(format!("not valid base64: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("simentor-creds-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn parse_fetch_reply_validates_9router_config() {
        let ok = serde_json::json!({
            "success": true,
            "config": {
                "proxy_url": "https://llm.simentor.id/v1/",
                "api_key": "sk-test-123",
                "ai_translate_model": "gpt-oss-120b",
                "ai_cover_image_model": "@cf/black-forest-labs/flux-1-schnell",
                "key_version": 2,
                "updated_at": "2026-12-04T00:00:00.000Z"
            }
        });
        let cfg = parse_fetch_reply(&ok).unwrap();
        assert_eq!(cfg.proxy_url, "https://llm.simentor.id/v1");
        assert_eq!(cfg.api_key, "sk-test-123");
        assert_eq!(cfg.ai_translate_model, "gpt-oss-120b");
        assert_eq!(cfg.ai_cover_image_model, "@cf/black-forest-labs/flux-1-schnell");
        assert_eq!(cfg.key_version, 2);

        let missing_key = serde_json::json!({"success": true, "config": {"proxy_url": "https://llm.simentor.id/v1", "api_key": ""}});
        assert!(parse_fetch_reply(&missing_key).is_err());

        let plain_http = serde_json::json!({"success": true, "config": {"proxy_url": "http://llm.simentor.id/v1", "api_key": "sk-test"}});
        assert!(parse_fetch_reply(&plain_http).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn cache_is_encrypted_at_rest_and_round_trips() {
        let d = dir("encrypted-9router");
        let cfg = RouterConfig {
            proxy_url: "https://llm.simentor.id/v1".into(),
            api_key: "sk-secret-key".into(),
            ai_translate_model: "gpt-oss-120b".into(),
            ai_cover_image_model: "@cf/black-forest-labs/flux-1-schnell".into(),
            key_version: 3,
            updated_at: "2026-12-04T00:00:00.000Z".into(),
            cached_at: 42,
        };
        write_cache(&d, &cfg).unwrap();
        let raw = std::fs::read_to_string(d.join(CACHE_FILE)).unwrap();
        assert!(!raw.contains("sk-secret-key"), "api_key must not be plaintext: {raw}");
        assert!(!raw.contains("llm.simentor.id"), "proxy_url must not be plaintext: {raw}");
        assert!(has_cached_config(&d));
        assert_eq!(router_config(&d).unwrap(), cfg);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn a_cache_written_with_another_key_does_not_open() {
        let d = dir("other-key-9router");
        let cfg = RouterConfig { proxy_url: "https://llm.simentor.id/v1".into(), api_key: "sk-1".into(), ..Default::default() };
        write_cache(&d, &cfg).unwrap();
        let mut text: Value = serde_json::from_str(&std::fs::read_to_string(d.join(CACHE_FILE)).unwrap()).unwrap();
        text["data"] = serde_json::json!(crate::crypto_b64(&[0u8; 32]));
        std::fs::write(d.join(CACHE_FILE), text.to_string()).unwrap();
        assert!(read_cache(&d).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
