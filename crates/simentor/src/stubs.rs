//! Same-signature stubs for builds without the `online` feature (and for wasm):
//! every entry point reports "unavailable", so callers can code one path and
//! never silently fall back to another provider.

use crate::{Error, Result};

pub mod auth {
    use super::{Error, Result};

    pub fn eligible(_email: &str, _confirmed: bool) -> bool {
        false
    }
    pub fn login(_email: &str, _password: &str) -> Result<String> {
        Err(Error::Unavailable)
    }
    pub fn access_token() -> Result<String> {
        Err(Error::Unavailable)
    }
    pub fn logout() -> Result<()> {
        Err(Error::Unavailable)
    }
    pub fn signed_in() -> bool {
        false
    }
}

pub mod enroll {
    use super::{Error, Result};

    /// Placeholder keypair type: never constructible without the online feature.
    #[derive(Clone)]
    pub struct DeviceKeypair {
        pub _no_online_feature: (),
    }

    #[derive(Clone, Debug, Default)]
    pub struct Registration {
        pub device_id: String,
        pub reused: bool,
        pub active_device_count: Option<i64>,
        pub max_active_devices: Option<i64>,
    }

    #[derive(Clone, Debug, Default)]
    pub struct Device {
        pub id: String,
        pub device_label: String,
        pub revoked_at: Option<String>,
    }

    impl Device {
        pub fn active(&self) -> bool {
            false
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct DeviceList {
        pub devices: Vec<Device>,
        pub active_device_count: Option<i64>,
        pub max_active_devices: Option<i64>,
    }

    pub fn device_fingerprint() -> Result<String> {
        Err(Error::Unavailable)
    }
    pub fn keypair() -> Result<DeviceKeypair> {
        Err(Error::Unavailable)
    }
    pub fn register(_device_label: &str, _app_version: &str) -> Result<Registration> {
        Err(Error::Unavailable)
    }
    pub fn list_mine() -> Result<DeviceList> {
        Err(Error::Unavailable)
    }
    pub fn device_id() -> Result<Option<String>> {
        Ok(None)
    }
    pub fn unregister(_device_id: Option<&str>) -> Result<()> {
        Err(Error::Unavailable)
    }
}

pub mod creds {
    use super::{Error, Result};
    use std::path::Path;

    pub const CACHE_FILE: &str = "simentor_credentials.json";

    /// Placeholder 9router config: never populated without the online feature.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct RouterConfig {
        pub proxy_url: String,
        pub api_key: String,
        pub ai_translate_model: String,
        pub ai_cover_image_model: String,
        pub key_version: i64,
        pub updated_at: String,
        pub cached_at: i64,
    }

    pub fn fetch_and_cache(_settings_dir: &Path) -> Result<RouterConfig> {
        Err(Error::Unavailable)
    }
    pub fn has_cached_config(_settings_dir: &Path) -> bool {
        false
    }
    pub fn router_config(_settings_dir: &Path) -> Result<RouterConfig> {
        Err(Error::Unavailable)
    }
}
