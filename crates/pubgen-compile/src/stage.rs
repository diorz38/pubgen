//! Stage an opened `.pubgen` container onto disk.
//!
//! The engine commands name real file paths, so the container content has to exist as files before
//! the executor can place it. Entries are written under the folders the container prefixes imply
//! (`csv/`, `text/`, `assets/`, `narratives/`, `tables/`, `charts/`, `fragments/`) so a card's
//! relative `source` string resolves as-is. Legacy packages keep their markdown under `md/`, so the
//! text entries are mirrored there too.

use pubgen_core::OpenedProject;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

/// Container content written to a temporary directory.
#[derive(Debug)]
pub struct StagedProject {
    dir: tempfile::TempDir,
}

/// Candidate base directories for staging temporary project files.
///
/// Inside Microsoft Store (MSIX) packages, `std::env::temp_dir()` can point to a virtualized
/// package temp folder that does not yet exist on disk or cannot be created directly (`os error 3`).
/// Trying `create_dir_all` on each candidate and falling back to writable app/user directories keeps
/// staging working in both MSIX and headless runs.
fn temp_base_candidates() -> Vec<PathBuf> {
    let mut out = vec![std::env::temp_dir()];
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        out.push(PathBuf::from(local).join("PubGen").join("tmp"));
    }
    if let Some(cfg) = designcraft_engine::profile::config_dir() {
        out.push(cfg.join("tmp"));
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        out.push(PathBuf::from(home).join("Documents").join("PubGen").join(".tmp"));
    }
    out
}

fn create_temp_dir_from_candidates(candidates: &[PathBuf]) -> Result<tempfile::TempDir, io::Error> {
    let mut last_err: Option<io::Error> = None;
    for base in candidates {
        if base.as_os_str().is_empty() {
            continue;
        }
        if let Err(err) = fs::create_dir_all(base) {
            last_err = Some(io::Error::new(err.kind(), format!("{}: {err}", base.display())));
            continue;
        }
        match tempfile::Builder::new().prefix("pgs-").tempdir_in(base) {
            Ok(dir) => return Ok(dir),
            Err(err) => {
                last_err = Some(io::Error::new(err.kind(), format!("{}: {err}", base.display())));
            }
        }
    }
    Err(last_err.unwrap_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no writable staging temp directory")))
}

/// Creates a staging/temporary directory, ensuring its parent directory exists and falling back to
/// writable user directories when `std::env::temp_dir()` is unavailable (such as under Store MSIX).
pub(crate) fn create_staging_temp_dir() -> Result<tempfile::TempDir, io::Error> {
    create_temp_dir_from_candidates(&temp_base_candidates())
}

impl StagedProject {
    /// Writes every content entry of `project` into a fresh temporary directory.
    pub fn stage(project: &OpenedProject) -> Result<StagedProject, io::Error> {
        let dir = create_staging_temp_dir()?;
        let staged = StagedProject { dir };
        let content = &project.content;
        for (name, bytes) in &content.csv {
            let bare = name.strip_prefix("csv/").unwrap_or(name);
            staged.write(&format!("csv/{bare}"), bytes)?;
            if bare != name {
                staged.write(&format!("csv/{name}"), bytes)?;
            }
        }
        for (name, bytes) in &content.text {
            staged.write(&format!("text/{name}"), bytes)?;
            // Legacy packages name the same entry `md/<stem>.md` in `card.source`.
            staged.write(&format!("md/{name}"), bytes)?;
            // The prefix is stripped from the stored name, so an entry filed under an inner folder
            // (`rtf/A02.rtf`) keeps that folder in `card.source`; mirror the bare name for it.
            staged.write(name, bytes)?;
        }
        for (name, bytes) in &content.assets {
            let bare = name.strip_prefix("assets/").unwrap_or(name);
            staged.write(&format!("assets/{bare}"), bytes)?;
            if bare != name {
                staged.write(&format!("assets/{name}"), bytes)?;
            }
        }
        for (name, bytes) in &content.narratives {
            let bare = name.strip_prefix("narratives/").unwrap_or(name);
            staged.write(&format!("narratives/{bare}"), bytes)?;
        }
        for (name, bytes) in &content.tables {
            let bare = name.strip_prefix("tables/").unwrap_or(name);
            staged.write(&format!("tables/{bare}"), bytes)?;
        }
        for (name, bytes) in &content.charts {
            let bare = name.strip_prefix("charts/").unwrap_or(name);
            staged.write(&format!("charts/{bare}"), bytes)?;
        }
        for (name, bytes) in &content.fragments {
            let bare = name.strip_prefix("fragments/").unwrap_or(name);
            staged.write(&format!("fragments/{bare}"), bytes)?;
        }
        for (name, bytes) in &content.addon_templates {
            let bare = name.strip_prefix("addon_templates/").unwrap_or(name);
            staged.write(&format!("addon_templates/{bare}"), bytes)?;
        }
        if let Some(workbook) = &content.workbook {
            let bytes = serde_json::to_vec_pretty(workbook).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            staged.write("workbook.json", &bytes)?;
        }
        if let Some(template) = &content.template {
            staged.write("template.designcraft", template)?;
        }
        Ok(staged)
    }

    /// Stages the container at `container` and returns the directory holding its content.
    pub fn stage_path(container: &Path) -> Result<StagedProject, String> {
        let opened = pubgen_core::open_pubgen(container).map_err(|e| e.to_string())?;
        StagedProject::stage(&opened).map_err(|e| e.to_string())
    }

    /// The temporary directory holding the staged content.
    pub fn dir(&self) -> &Path {
        self.dir.path()
    }

    /// Lists staged add-on cover templates (`addon_templates/covers/*.designcraft`) sorted by stem.
    pub fn list_addon_cover_templates(&self) -> Vec<(String, PathBuf)> {
        self.list_staged_templates("covers")
    }

    /// Lists staged add-on divider templates (`addon_templates/dividers/*.designcraft`) sorted by stem.
    pub fn list_addon_divider_templates(&self) -> Vec<(String, PathBuf)> {
        self.list_staged_templates("dividers")
    }

    /// Lists staged add-on front-matter templates (`addon_templates/front_matter/*.designcraft`) sorted by stem.
    pub fn list_addon_front_matter_templates(&self) -> Vec<(String, PathBuf)> {
        self.list_staged_templates("front_matter")
    }

    fn list_staged_templates(&self, subdir: &str) -> Vec<(String, PathBuf)> {
        let dir = self.path(&format!("addon_templates/{subdir}"));
        let Ok(entries) = fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("designcraft"))
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            {
                out.push((stem.to_string(), path));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// Resolves a relative template path (`covers/...`, `dividers/...`, or `assets/templates/...`)
    /// inside staged `addon_templates/`.
    pub fn resolve_addon_template(&self, rel: &str) -> Option<PathBuf> {
        let normalized = rel.trim().replace('\\', "/");
        let stripped = normalized.strip_prefix("assets/templates/").unwrap_or(&normalized);
        let candidate = self.path(&format!("addon_templates/{stripped}"));
        if candidate.is_file() {
            return Some(candidate);
        }
        if !stripped.ends_with(".designcraft") {
            let with_ext = self.path(&format!("addon_templates/{stripped}.designcraft"));
            if with_ext.is_file() {
                return Some(with_ext);
            }
        }
        None
    }

    /// The staged path for a container-relative name.
    ///
    /// Absolute paths, drive prefixes, `..` and `.` components are dropped, so a hostile name can
    /// never escape the staging directory.
    pub fn path(&self, rel: &str) -> PathBuf {
        let mut out = self.dir.path().to_path_buf();
        let normalized = rel.replace('\\', "/");
        for part in Path::new(&normalized).components() {
            if let Component::Normal(part) = part {
                // Skip embedded Windows drive tokens (e.g. `C:` after `assets/C:/...`) which are illegal directory names.
                if part.to_str().is_some_and(|s| s.contains(':')) {
                    continue;
                }
                out.push(part);
            }
        }
        out
    }

    fn write(&self, rel: &str, bytes: &[u8]) -> Result<(), io::Error> {
        let path = self.path(rel);
        if path == self.dir.path() {
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", parent.display())))?;
        }
        fs::write(&path, bytes).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_temp_dir_from_candidates_creates_nested_base_and_skips_unusable_path() {
        let root = tempfile::tempdir().expect("outer tempdir");
        let blocker_file = root.path().join("not-a-dir");
        fs::write(&blocker_file, b"x").expect("write blocker");

        let blocked_candidate = blocker_file.join("nested").join("temp");
        let missing_nested_candidate = root.path().join("msix-pkg").join("LocalCache").join("Temp");
        assert!(!missing_nested_candidate.exists());

        let created = create_temp_dir_from_candidates(&[blocked_candidate, missing_nested_candidate.clone()])
            .expect("falls back past unusable path and creates missing base dir");
        assert!(created.path().starts_with(&missing_nested_candidate));
        assert!(created.path().is_dir());
    }

    #[test]
    fn stage_handles_drive_letter_asset_keys_without_invalid_path_errors() {
        let mut project = OpenedProject {
            manifest: pubgen_core::workspace::ProjectManifest {
                format_version: pubgen_core::workspace::PUBGEN_FORMAT_VERSION,
                name: "drive-key".into(),
                template: false,
                slots: Vec::new(),
                catalog: None,
            },
            metadata: pubgen_core::PublicationMetadata {
                profile_id: "bps_dda".into(),
                layout: pubgen_core::workspace::PageLayout::Double,
                language: pubgen_core::workspace::Language::Id,
                title: "Test".into(),
                title_en: None,
                cards: Vec::new(),
                extra: Default::default(),
            },
            glossary: Default::default(),
            tm: Default::default(),
            content: Default::default(),
        };
        project.content.assets.push((r"C:\Users\demo\hero.png".into(), b"PNG".to_vec()));
        let staged = StagedProject::stage(&project).expect("stage succeeds with drive-letter key");
        assert!(staged.path("assets/Users/demo/hero.png").is_file());
    }
}
