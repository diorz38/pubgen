//! Shared test helpers for the pubgen domain files.

/// Path of a small synthetic image used by the page-from-image tests.
#[cfg(test)]
pub(crate) fn sample_image_path() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/app-icon/designcraft-1024.png").to_string()
}
