//! Self-contained user-facing features: previews, property sheets, the
//! command palette's document templates, syntax highlighting and the
//! optional screenshot harness.

#[cfg(not(windows))]
pub(crate) mod desktop_apps;
pub(crate) mod highlight;
pub(crate) mod markdown;
pub(crate) mod media;
pub(crate) mod newfile;
#[cfg(not(windows))]
pub(crate) mod properties;
#[cfg(feature = "screenshot")]
pub(crate) mod screenshot;
#[cfg_attr(not(windows), path = "webview_unix.rs")]
pub(crate) mod webview;
