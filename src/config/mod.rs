//! Configuration schema, discovery, and persistence boundaries.

pub mod settings;

pub(crate) use settings::{config_path, load_config, Config, FolderView};
pub use settings::migrate_legacy_config;
