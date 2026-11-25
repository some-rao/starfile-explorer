//! Virtual and platform-specific location handling.

use std::path::{Path, PathBuf};

/// Explorer's "This PC" virtual location (shell parsing name; also used for
/// its icon).
pub const THIS_PC: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";

/// Windows 11 "Gallery" virtual location; its icon comes from the shell and
/// its content is scanned from the `Pictures` tree.
pub const GALLERY: &str = "::{24AD3AD4-A569-4530-98E1-AB02F9417AA8}";

/// Locations that are not folders: Home (empty path), This PC and Gallery.
pub fn is_virtual(p: &Path) -> bool {
    p.as_os_str().is_empty() || p.as_os_str() == THIS_PC || p.as_os_str() == GALLERY
}

/// Trim trailing "/" and expand a leading "~" to the home directory.
#[cfg(not(windows))]
pub fn normalize(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix('~') {
        if rest.is_empty() || rest.starts_with('/') {
            if let Some(home) = dirs::home_dir() {
                return normalize(&home.join(rest.trim_start_matches('/')));
            }
        }
    }
    let t = s.trim_end_matches('/');
    PathBuf::from(if t.is_empty() && s.starts_with('/') {
        "/"
    } else {
        t
    })
}

/// "C:" → "C:\", fix slashes, trim the trailing separator.
#[cfg(windows)]
pub fn normalize(p: &Path) -> PathBuf {
    let mut s = p.to_string_lossy().replace('/', "\\");
    if s.len() == 2 && s.ends_with(':') {
        s.push('\\');
    }
    while s.len() > 3 && s.ends_with('\\') {
        s.pop();
    }
    PathBuf::from(s)
}
