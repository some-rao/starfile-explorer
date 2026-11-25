//! Shared UI layer: theme, egui chrome overrides, and small widgets.

pub(crate) mod address_bar;
pub(crate) mod chrome;
pub(crate) mod dialogs;
pub(crate) mod file_pane;
pub(crate) mod overlays;
pub(crate) mod status_bar;
pub(crate) mod context_menu;
pub(crate) mod sidebar;
pub(crate) mod tab_bar;
pub(crate) mod toolbar;
pub(crate) mod theme;
pub(crate) mod widgets;

pub(crate) use chrome::*;
pub(crate) use theme::*;
pub(crate) use widgets::*;
