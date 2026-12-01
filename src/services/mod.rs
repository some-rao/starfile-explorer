//! Application services: filesystem, imaging, menus, updates, git, diagnostics.
//!
//! Each service keeps its original crate-root path through the re-exports in
//! `lib.rs`, so callers do not need to change imports during the move.

pub(crate) mod diag;
pub(crate) mod fsutil;
pub(crate) mod git;
pub(crate) mod images;
pub(crate) mod logging;
pub(crate) mod menu;
pub(crate) mod update;
