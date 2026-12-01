//! StarFile Explorer — a Windows 11 File Explorer style file manager for
//! Windows and Linux.
//!
//! The binary crate (`src/main.rs`) is only a process bootstrap. All
//! application modules and the `eframe` entry point live here so they can be
//! unit tested and reused independently of the executable wrapper.

pub mod app;
mod config;
mod features;
mod i18n;
mod models;
mod platform;
mod query;
mod scheme;
mod services;
mod tab;
mod utils;

use std::path::PathBuf;

pub(crate) use features::*;
pub(crate) use platform::*;
pub(crate) use services::*;

pub const APP_NAME: &str = "StarFile Explorer";
/// Wayland/X11 window id; must match the `.desktop` file so the desktop
/// environment can associate the window with its launcher entry.
pub const APP_ID: &str = "io.github.some_rao.StarFile";

/// Process entry point: handle single-instance handoff, then run the UI.
pub fn run() -> eframe::Result<()> {
    // First line of defence: a log file exists before anything else runs.
    logging::init();
    crate::log_info!(
        "run: starting (args: {:?})",
        std::env::args().collect::<Vec<_>>()
    );
    diag::install();
    // Inherit settings written under the old (Swift Explorer) name before the
    // window is created.
    config::migrate_legacy_config();
    // Before the window exists: per-monitor DPI and taskbar identity.
    system::apply_dpi_awareness();
    system::set_app_id();

    let arg = std::env::args().nth(1);
    // The uninstaller calls this before removing files so the registry can be
    // cleaned up.
    if arg.as_deref() == Some("--uninstall-cleanup") {
        app::uninstall_cleanup();
        return Ok(());
    }
    let after_update = arg.as_deref() == Some(update::AFTER_UPDATE_ARG);
    let hidden = after_update || arg.as_deref() == Some(win::BACKGROUND_ARG);
    if after_update {
        // Wait until the old version releases the pipe and exits.
        for _ in 0..100 {
            if !win::is_serving() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    // Explorer passes a drive as "%1", which Windows parses as `C:"`.
    let start = arg
        .filter(|_| !hidden)
        .map(|a| PathBuf::from(a.trim_end_matches('"')));
    if hidden && win::is_serving() || !hidden && win::hand_off(start.as_deref()) {
        crate::log_info!("run: handed startup off to an existing instance");
        return Ok(());
    }
    // Count this process only after it has not handed startup off elsewhere.
    update::startup_guard();
    // On first run (no saved window geometry) open maximized.
    let first_run = eframe::storage_dir(APP_NAME).is_none_or(|d| !d.join("app.ron").exists());
    crate::log_info!(
        "run: owning this instance (hidden={hidden}, start={:?}, first_run={first_run})",
        start
    );
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_maximized(first_run)
            // Do not steal focus when started hidden at login.
            .with_active(!hidden)
            .with_title(APP_NAME)
            .with_app_id(APP_ID)
            // No title bar: tabs and window buttons sit at the top like Explorer.
            .with_decorations(false)
            // Request a transparent surface so acrylic can be painted behind
            // the client area. If the driver/GL setup does not support it the
            // window simply stays opaque (harmless).
            .with_transparent(true)
            .with_inner_size([1060.0, 640.0])
            .with_min_inner_size([640.0, 400.0])
            .with_drag_and_drop(true)
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                    .unwrap_or_default(),
            ),
        // vsync on (eframe default): presentation is locked to vblank, frame
        // pacing stays regular and scrolling is smooth. In free-running mode
        // (vsync off) the frame rhythm of touch panning locked to input rate.
        vsync: true,
        ..Default::default()
    };
    #[cfg(windows)]
    shell::begin_startup_cloak();
    app::prefetch_startup(start.clone());
    #[cfg(feature = "screenshot")]
    screenshot::init();
    let result = eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, start, hidden)))),
    );
    match &result {
        Ok(()) => crate::log_info!("run: event loop exited normally"),
        Err(error) => crate::log_error!("run: event loop failed: {error}"),
    }
    result
}
