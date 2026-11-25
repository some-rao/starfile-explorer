//! Compatibility re-export. The query model now lives in `models::query` so
//! the file-system service can depend on it without a module cycle.

pub use crate::models::query::*;
