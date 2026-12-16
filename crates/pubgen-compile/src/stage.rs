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

impl StagedProject {
    /// Writes every content entry of `project` into a fresh temporary directory.
    pub fn stage(project: &OpenedProject) -> Result<StagedProject, io::Error> {
        let dir = tempfile::TempDir::new()?;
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

    /// The staged path for a container-relative name.
    ///
    /// Absolute paths, drive prefixes, `..` and `.` components are dropped, so a hostile name can
    /// never escape the staging directory.
    pub fn path(&self, rel: &str) -> PathBuf {
        let mut out = self.dir.path().to_path_buf();
        for part in Path::new(rel).components() {
            if let Component::Normal(part) = part {
                out.push(part);
            }
        }
        out
    }

    fn write(&self, rel: &str, bytes: &[u8]) -> Result<(), io::Error> {
        let path = self.path(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, bytes)
    }
}
