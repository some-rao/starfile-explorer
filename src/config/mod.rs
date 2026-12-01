//! Configuration schema, discovery, and persistence boundaries.

pub mod settings;

pub(crate) use settings::{ColumnKind, ColumnPrefs, Config, FolderView, config_path, load_config};
pub use settings::migrate_legacy_config;
