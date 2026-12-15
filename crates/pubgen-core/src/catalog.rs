//! Explicit catalog column mapping (roadmap M3, W3.1/W3.4/W3.5).
//!
//! A publication catalog is a sheet whose first row names its columns. The legacy GUI resolved
//! each column from an alias list plus a fixed fallback index (and the sentinel 999 when a
//! column was absent), so a renamed or reordered sheet silently read the wrong column. This module
//! makes the mapping data: a role names the sheet's header text, and a header the mapping does not
//! resolve is an error rather than a guess.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// The code every [CatalogError] carries.
pub const CATALOG_MISSING_COLUMN: &str = "catalog.missingColumn";

/// A catalog column's meaning. Serialized snake_case, the manifest key for [CatalogMapping].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalogRole {
    Kind,
    Number,
    Title,
    File,
    Template,
    TitleEn,
    FileEn,
    Note,
    Theme,
    Section,
    SectionEn,
    TableFooter,
}

impl CatalogRole {
    /// Every role, in a stable order.
    pub const ALL: [CatalogRole; 12] = [
        CatalogRole::Kind,
        CatalogRole::Number,
        CatalogRole::Title,
        CatalogRole::File,
        CatalogRole::Template,
        CatalogRole::TitleEn,
        CatalogRole::FileEn,
        CatalogRole::Note,
        CatalogRole::Theme,
        CatalogRole::Section,
        CatalogRole::SectionEn,
        CatalogRole::TableFooter,
    ];

    /// The roles every catalog carries; the legacy header row had a column for each of them, and a
    /// sheet without all of them cannot be resolved. Roles left out (theme, section, section_en,
    /// table_footer) are optional and only resolve when the mapping names them.
    pub const REQUIRED: [CatalogRole; 8] = [
        CatalogRole::Kind,
        CatalogRole::Number,
        CatalogRole::Title,
        CatalogRole::File,
        CatalogRole::Template,
        CatalogRole::TitleEn,
        CatalogRole::FileEn,
        CatalogRole::Note,
    ];

    /// The manifest key and diagnostic name of this role.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            CatalogRole::Kind => "kind",
            CatalogRole::Number => "number",
            CatalogRole::Title => "title",
            CatalogRole::File => "file",
            CatalogRole::Template => "template",
            CatalogRole::TitleEn => "title_en",
            CatalogRole::FileEn => "file_en",
            CatalogRole::Note => "note",
            CatalogRole::Theme => "theme",
            CatalogRole::Section => "section",
            CatalogRole::SectionEn => "section_en",
            CatalogRole::TableFooter => "table_footer",
        }
    }
}

impl fmt::Display for CatalogRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A role did not resolve to a column of the named sheet.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{sheet}: catalog column for role '{role}' is not in the sheet headers (code {code})")]
pub struct CatalogError {
    pub code: &'static str,
    pub sheet: String,
    pub role: CatalogRole,
}

/// Which role a sheet's header text belongs to. Stored in .pubgen; never an index, so the
/// mapping survives a reordered, renamed or extended sheet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CatalogMapping {
    columns: BTreeMap<CatalogRole, String>,
}

impl CatalogMapping {
    #[must_use]
    pub fn new() -> Self {
        Self { columns: BTreeMap::new() }
    }

    /// Name the header text that carries the role.
    pub fn set(&mut self, role: CatalogRole, header: impl Into<String>) {
        self.columns.insert(role, header.into());
    }

    /// Drop a role, so the mapping is exactly the roles the caller means to state.
    pub fn clear(&mut self, role: CatalogRole) {
        self.columns.remove(&role);
    }

    #[must_use]
    pub fn get(&self, role: CatalogRole) -> Option<&str> {
        self.columns.get(&role).map(String::as_str)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.columns.is_empty()
    }

    /// The number of roles the mapping names.
    #[must_use]
    pub fn len(&self) -> usize {
        self.columns.len()
    }

    /// Resolve every role this mapping names against the headers, by exact text first and then by
    /// normalised text. A role that is unnamed, or named with a header the sheet lacks, is a
    /// [CatalogError] — never an index fallback.
    pub fn resolve(&self, sheet: &str, headers: &[String]) -> Result<CatalogColumns, CatalogError> {
        let mut resolved = CatalogColumns::default();
        for role in CatalogRole::REQUIRED {
            if !self.columns.contains_key(&role) {
                return Err(CatalogError { code: CATALOG_MISSING_COLUMN, sheet: sheet.to_owned(), role });
            }
        }
        for (role, header) in &self.columns {
            let found =
                find_header(headers, header).ok_or_else(|| CatalogError { code: CATALOG_MISSING_COLUMN, sheet: sheet.to_owned(), role: *role })?;
            resolved.roles.insert(*role, found);
        }
        Ok(resolved)
    }

    /// Migration aid: derive the roles the legacy GUI used to guess from alias headers, and return
    /// the roles it could not derive as warnings. Roles with no legacy alias (kind, number, title)
    /// are never derived here.
    #[must_use]
    pub fn from_headers(headers: &[String]) -> (Self, Vec<String>) {
        let mut mapping = Self::new();
        let mut warnings = Vec::new();
        for role in CatalogRole::ALL {
            let aliases = legacy_aliases(role);
            if aliases.is_empty() {
                continue;
            }
            match headers.iter().find(|header| alias_match(header, aliases)) {
                Some(header) => mapping.set(role, header.clone()),
                None => warnings.push(format!("catalog column not derived for role '{role}'; set it explicitly")),
            }
        }
        (mapping, warnings)
    }
}

/// Where each mapped role sits in one sheet's header row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogColumns {
    roles: BTreeMap<CatalogRole, usize>,
}

impl CatalogColumns {
    /// The column of the role, when the mapping resolved it.
    #[must_use]
    pub fn index(&self, role: CatalogRole) -> Option<usize> {
        self.roles.get(&role).copied()
    }

    /// The column of the role, or a [CatalogError] naming the sheet — the checked form callers
    /// that cannot do without the column should use.
    pub fn require(&self, role: CatalogRole, sheet: &str) -> Result<usize, CatalogError> {
        self.index(role).ok_or_else(|| CatalogError { code: CATALOG_MISSING_COLUMN, sheet: sheet.to_owned(), role })
    }

    /// The column of every [CatalogRole::REQUIRED] role, in the order the role list names them.
    pub fn require_all(&self, sheet: &str) -> Result<Vec<usize>, CatalogError> {
        CatalogRole::REQUIRED.iter().map(|role| self.require(*role, sheet)).collect()
    }
}

/// The header text of the wanted column: exact match first, then a separator-insensitive
/// comparison, so title_en matches Title En.
fn find_header(headers: &[String], wanted: &str) -> Option<usize> {
    if let Some(index) = headers.iter().position(|header| header == wanted) {
        return Some(index);
    }
    let wanted = normalize(wanted);
    if wanted.is_empty() {
        return None;
    }
    headers.iter().position(|header| normalize(header) == wanted)
}

/// Lowercase, then make every run of spaces, underscores and dashes one underscore:
/// " Title En ", "title-en" and "TITLE_EN" all become "title_en".
fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut separator = false;
    for ch in text.trim().chars() {
        if matches!(ch, ' ' | '_' | '-') {
            separator = !out.is_empty();
        } else {
            if separator {
                out.push('_');
                separator = false;
            }
            out.extend(ch.to_lowercase());
        }
    }
    out
}

/// The header aliases the legacy GUI matched for this role; empty for roles it never guessed.
fn legacy_aliases(role: CatalogRole) -> &'static [&'static str] {
    match role {
        CatalogRole::File => &["file", "filename"],
        CatalogRole::Template => &["template"],
        CatalogRole::TitleEn => &["title_en", "titleen"],
        CatalogRole::FileEn => &["file_en", "fileen"],
        CatalogRole::Note => &["note", "catatan", "sumber"],
        CatalogRole::Theme => &["theme", "themes", "table_theme", "tabletheme", "color", "colortheme", "warna"],
        CatalogRole::Section => &["section", "subtitle", "subbab", "subjudul"],
        CatalogRole::SectionEn => &["section_en", "sectionen", "subtitle_en", "subtitleen", "subbaben", "subjudulen"],
        CatalogRole::TableFooter => &["table_footer", "tablefooter", "apply_table_footer", "footer"],
        CatalogRole::Kind | CatalogRole::Number | CatalogRole::Title => &[],
    }
}

fn alias_match(header: &str, aliases: &[&str]) -> bool {
    let normalized = normalize(header);
    !normalized.is_empty() && aliases.iter().any(|alias| normalize(alias) == normalized)
}
