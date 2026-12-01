//! Persistent settings schema and config-file discovery.
//!
//! `Config` is annotated with `#[serde(default)]`, so new fields can be added
//! without breaking existing files: a config written by an older build loads
//! with the new fields set to their defaults.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::models::sort::SortKey;

/// Which optional Details columns are visible. The Name column is always
/// shown, so it has no flag here.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct ColumnPrefs {
    pub(crate) modified: bool,
    pub(crate) kind: bool,
    pub(crate) size: bool,
}

impl Default for ColumnPrefs {
    fn default() -> Self {
        // Explorer shows Date modified, Type and Size by default.
        Self {
            modified: true,
            kind: true,
            size: true,
        }
    }
}

/// Identifies one toggleable Details column for `Action::SetColumn`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ColumnKind {
    Modified,
    Kind,
    Size,
}

/// A folder's own view. `None` means "this folder did not override the
/// setting", so a folder that only changes sorting does not freeze the view
/// level.
#[derive(Serialize, Deserialize, Clone, Default)]
pub(crate) struct FolderView {
    pub(crate) view_level: Option<usize>,
    pub(crate) sort: Option<SortKey>,
    pub(crate) asc: Option<bool>,
    pub(crate) grouped: Option<bool>,
    pub(crate) show_hidden: Option<bool>,
    pub(crate) show_ext: Option<bool>,
    /// Per-folder column override; only read when `columns_scope` is 1.
    pub(crate) columns: Option<ColumnPrefs>,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Config {
    pub(crate) bookmarks: Vec<PathBuf>,
    pub(crate) tabs: Vec<PathBuf>,
    pub(crate) active: usize,
    pub(crate) show_hidden: bool,
    pub(crate) show_ext: bool,
    pub(crate) sort: SortKey,
    pub(crate) asc: bool,
    pub(crate) view_level: usize,
    pub(crate) theme: u8,
    /// 0 = follow the Windows language, 1 = Turkish, 2 = English.
    pub(crate) lang: u8,
    pub(crate) recent: Vec<PathBuf>,
    pub(crate) tips_dismissed: bool,
    /// Folders grouped by "Date modified" (Downloads is grouped by default in
    /// Explorer). Kept as the authoritative list so older configs keep working;
    /// everything not listed here or in `ungrouped` uses smart grouping.
    pub(crate) grouped: Vec<PathBuf>,
    /// Folders where the user explicitly turned grouping off. Without this an
    /// absent entry would fall back to smart grouping.
    pub(crate) ungrouped: Vec<PathBuf>,
    /// Keep the process hidden after closing the window and reopen instantly
    /// on the next launch (Windows).
    pub(crate) background: bool,
    pub(crate) auto_update: bool,
    /// Last update check, Unix seconds. Avoids request floods when the app is
    /// opened and closed frequently.
    pub(crate) last_update_check: u64,
    /// Application that was the default file manager before we took over
    /// (restored on Linux).
    pub(crate) previous_folder_app: Option<String>,
    /// Remember each folder's own view (layout, sorting, grouping, column
    /// widths).
    pub(crate) remember_views: bool,
    /// Lowercase path -> folder view.
    pub(crate) folder_views: HashMap<String, FolderView>,
    /// Global Details column selection. Also the fallback for folders that do
    /// not override it when `columns_scope` is 1.
    pub(crate) columns: ColumnPrefs,
    /// 0 = the column selection applies to every folder, 1 = each folder keeps
    /// its own selection.
    pub(crate) columns_scope: u8,
    /// Legacy: the Git column was replaced by inline status badges. Kept so
    /// existing config files round-trip without a schema change; no longer read.
    pub(crate) git_column: bool,
    /// Syntax highlighting in code previews.
    pub(crate) highlight: bool,
    /// Space key: 0 = built-in Quick Look, 1 = PowerToys Peek, 2 = off.
    pub(crate) quick_look: u8,
    /// Image painted behind the window instead of acrylic (Outlook-style
    /// background).
    pub(crate) background_image: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            bookmarks: vec![],
            tabs: vec![],
            active: 0,
            show_hidden: false,
            show_ext: true,
            sort: SortKey::Name,
            asc: true,
            view_level: 0,
            theme: 0,
            lang: 0,
            recent: vec![],
            tips_dismissed: false,
            grouped: dirs::download_dir().into_iter().collect(),
            ungrouped: vec![],
            background: true,
            auto_update: true,
            last_update_check: 0,
            previous_folder_app: None,
            remember_views: true,
            folder_views: HashMap::new(),
            columns: ColumnPrefs::default(),
            columns_scope: 0,
            git_column: false,
            highlight: true,
            quick_look: 0,
            background_image: None,
        }
    }
}

pub(crate) fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("StarFile").join("config.json"))
}

/// Inherit settings written under the old name (`%APPDATA%\SwiftExplorer`).
///
/// Copies rather than moves: an old version that is still installed keeps
/// working with its own settings. If the destination directory exists nothing
/// happens, so later changes are not overwritten. Called once before the
/// window opens.
pub fn migrate_legacy_config() {
    let Some(config_dir) = dirs::config_dir() else {
        return;
    };
    let new = config_dir.join("StarFile");
    if new.exists() {
        return;
    }
    let old = config_dir.join("SwiftExplorer");
    let Ok(entries) = std::fs::read_dir(&old) else {
        return;
    };
    if std::fs::create_dir_all(&new).is_err() {
        return;
    }
    for entry in entries.flatten() {
        let src = entry.path();
        if src.is_file() {
            let _ = std::fs::copy(&src, new.join(entry.file_name()));
        }
    }
}

pub(crate) fn load_config() -> Config {
    config_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .or_else(|| legacy_config_path().and_then(|p| std::fs::read_to_string(p).ok()))
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Settings saved under the application's old names (Swift Explorer, Hızlı
/// Gezgin); read if the new file does not exist.
fn legacy_config_path() -> Option<PathBuf> {
    let dir = dirs::config_dir()?;
    ["SwiftExplorer", "HizliGezgin"]
        .iter()
        .map(|name| dir.join(name).join("config.json"))
        .find(|path| path.exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_columns_are_explorer_like() {
        let columns = ColumnPrefs::default();
        assert!(columns.modified);
        assert!(columns.kind);
        assert!(columns.size);
        assert_eq!(Config::default().columns, columns);
        assert_eq!(Config::default().columns_scope, 0);
    }

    #[test]
    fn old_config_without_column_fields_still_loads() {
        // A config written before the columns feature: serde(default) must fill
        // the new fields without touching the old ones.
        let json = r#"{"show_hidden":true,"view_level":2}"#;
        let cfg: Config = serde_json::from_str(json).unwrap();
        assert!(cfg.show_hidden);
        assert_eq!(cfg.view_level, 2);
        assert_eq!(cfg.columns, ColumnPrefs::default());
        assert_eq!(cfg.columns_scope, 0);
    }

    #[test]
    fn folder_view_round_trips_column_override() {
        let fv = FolderView {
            columns: Some(ColumnPrefs {
                modified: false,
                kind: true,
                size: false,
            }),
            ..Default::default()
        };
        let json = serde_json::to_string(&fv).unwrap();
        let back: FolderView = serde_json::from_str(&json).unwrap();
        assert_eq!(
            back.columns,
            Some(ColumnPrefs {
                modified: false,
                kind: true,
                size: false
            })
        );
    }
}
