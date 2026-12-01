//! Application-wide file logging.
//!
//! A desktop app launched from Explorer has no console, so the only way to
//! debug a user report is a log file. This module writes one line per event to
//! `%APPDATA%\StarFile\starfile.log` (or the platform config dir), rotating at
//! [`MAX_BYTES`] so it cannot grow without bound.
//!
//! Configuration comes from the environment, so no UI is needed and a user can
//! enable verbose logging without rebuilding:
//!
//! - `STARFILE_LOG` — `off`, `error`, `warn`, `info` (default), `debug`, `trace`.
//! - `STARFILE_LOG_FILE` — absolute path to write to instead of the default.
//!
//! Writes never panic and never block: if the mutex is held (for example while
//! a panic hook runs) the message is dropped rather than deadlocking. Logging
//! is a debugging aid, not a correctness requirement.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Rotate the log once it passes this size (one previous file is kept).
pub const MAX_BYTES: u64 = 4 * 1024 * 1024;

/// Severity ordered from most to least important. `Off` disables everything.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    Off = 0,
    Error = 1,
    Warn = 2,
    Info = 3,
    Debug = 4,
    Trace = 5,
}

impl Level {
    fn label(self) -> &'static str {
        match self {
            Level::Off => "OFF",
            Level::Error => "ERROR",
            Level::Warn => "WARN",
            Level::Info => "INFO",
            Level::Debug => "DEBUG",
            Level::Trace => "TRACE",
        }
    }

    fn parse(text: &str) -> Option<Level> {
        match text.trim().to_ascii_lowercase().as_str() {
            "off" | "none" | "0" => Some(Level::Off),
            "error" | "err" => Some(Level::Error),
            "warn" | "warning" => Some(Level::Warn),
            "info" => Some(Level::Info),
            "debug" => Some(Level::Debug),
            "trace" => Some(Level::Trace),
            _ => None,
        }
    }
}

struct Logger {
    file: Option<File>,
    path: PathBuf,
    level: Level,
    written: u64,
}

static LOGGER: OnceLock<Mutex<Logger>> = OnceLock::new();

/// Default log location: the same config directory as `config.json`.
pub fn default_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("StarFile").join("starfile.log"))
}

/// Resolved log path, honouring `STARFILE_LOG_FILE`.
pub fn path() -> PathBuf {
    std::env::var_os("STARFILE_LOG_FILE")
        .map(PathBuf::from)
        .or_else(default_path)
        .unwrap_or_else(|| std::env::temp_dir().join("starfile.log"))
}

fn open(path: &Path) -> Option<File> {
    OpenOptions::new().create(true).append(true).open(path).ok()
}

/// Installs the process-wide logger. Safe to call more than once; only the
/// first call has an effect. Call as the very first thing in `run()` so
/// startup and panic messages are captured.
pub fn init() {
    let level = std::env::var("STARFILE_LOG")
        .ok()
        .and_then(|value| Level::parse(&value))
        .unwrap_or(Level::Info);
    let path = path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let written = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let file = open(&path);
    let logger = Logger {
        file,
        path,
        level,
        written,
    };
    if LOGGER.set(Mutex::new(logger)).is_err() {
        return;
    }
    write(
        Level::Info,
        format_args!(
            "===== starfile {} ({}) logging started, level={} =====",
            env!("CARGO_PKG_VERSION"),
            if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            },
            level.label(),
        ),
    );
}

/// Whether a message at `level` would be written. Lets callers skip building
/// expensive arguments (for example listing thousands of paths).
pub fn enabled(level: Level) -> bool {
    LOGGER
        .get()
        .and_then(|m| m.try_lock().ok())
        .is_some_and(|logger| logger.level >= level && logger.level != Level::Off)
}

/// Writes one formatted line at `level`. `try_lock` keeps this safe to call
/// from a panic hook.
pub fn write(level: Level, args: std::fmt::Arguments<'_>) {
    let Some(logger) = LOGGER.get() else {
        return;
    };
    let Ok(mut logger) = logger.try_lock() else {
        return;
    };
    if logger.level == Level::Off || level > logger.level {
        return;
    }
    let Some(file) = logger.file.as_mut() else {
        return;
    };
    let now = chrono::Local::now();
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("?");
    let line = format!(
        "{} {:<5} [{}] {}\n",
        now.format("%Y-%m-%d %H:%M:%S%.3f"),
        level.label(),
        name,
        args,
    );
    if file.write_all(line.as_bytes()).is_err() {
        return;
    }
    let _ = file.flush();
    logger.written += line.len() as u64;
    if logger.written > MAX_BYTES {
        logger.rotate();
    }
}

impl Logger {
    /// Moves the current file aside to `<name>.1` and starts a fresh one.
    fn rotate(&mut self) {
        self.file = None;
        let mut rotated = self.path.clone().into_os_string();
        rotated.push(".1");
        let _ = fs::rename(&self.path, PathBuf::from(rotated));
        self.file = open(&self.path);
        self.written = 0;
    }
}

/// `ERROR` line, used for recoverable failures and panics.
#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => {
        $crate::logging::write($crate::logging::Level::Error, format_args!($($arg)*))
    };
}

/// `WARN` line for degraded behaviour the user may notice.
#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => {
        $crate::logging::write($crate::logging::Level::Warn, format_args!($($arg)*))
    };
}

/// `INFO` line for lifecycle and user-visible milestones.
#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => {
        $crate::logging::write($crate::logging::Level::Info, format_args!($($arg)*))
    };
}

/// `DEBUG` line for flow tracing (actions, navigation, jobs).
#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => {
        $crate::logging::write($crate::logging::Level::Debug, format_args!($($arg)*))
    };
}

/// `TRACE` line for very chatty per-item detail.
#[macro_export]
macro_rules! log_trace {
    ($($arg:tt)*) => {
        $crate::logging::write($crate::logging::Level::Trace, format_args!($($arg)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_parser_accepts_aliases() {
        assert_eq!(Level::parse("info"), Some(Level::Info));
        assert_eq!(Level::parse("WARN"), Some(Level::Warn));
        assert_eq!(Level::parse(" warning "), Some(Level::Warn));
        assert_eq!(Level::parse("off"), Some(Level::Off));
        assert_eq!(Level::parse("verbose"), None);
    }

    #[test]
    fn levels_order_from_quiet_to_loud() {
        assert!(Level::Off < Level::Error);
        assert!(Level::Error < Level::Warn);
        assert!(Level::Warn < Level::Info);
        assert!(Level::Info < Level::Debug);
        assert!(Level::Debug < Level::Trace);
    }
}
