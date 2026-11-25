//! Platform ports. Each OS-facing service has a Windows implementation and a
//! Unix twin with the same names and signatures; the alias below is the only
//! place that chooses between them.

pub(crate) mod system;
#[cfg_attr(not(windows), path = "shell_unix.rs")]
pub(crate) mod shell;
#[cfg_attr(not(windows), path = "win_unix.rs")]
pub(crate) mod win;
pub(crate) mod wsl;
