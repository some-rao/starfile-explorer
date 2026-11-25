//! Path-jump parsing and expansion.

use crate::app::*;
use super::*;

// ---------------------------------------------------------------- path jump

/// Splits a filter into lowercased whitespace-separated terms.
pub(crate) fn query_terms(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_lowercase).collect()
}

/// Label for a path that has no `Entry` behind it (drives, bookmarks, recents).
pub(crate) fn jump_label(path: &Path) -> String {
    if path.as_os_str().is_empty() {
        return i18n::t("Giriş").into();
    }
    if path.as_os_str() == THIS_PC {
        return i18n::t("Bu bilgisayar").into();
    }
    if path.as_os_str() == crate::tab::GALLERY {
        return i18n::t("Galeri").into();
    }
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| {
            path.to_string_lossy()
                .trim_end_matches(['\\', '/'])
                .to_string()
        })
}

/// Expands a typed path the way Explorer's address bar would: `~` is the home
/// directory, `%VAR%` is an environment variable and a relative path is taken
/// from the open folder. No I/O: whether it exists is decided by the navigation
/// action, which reports a missing path with a toast.
pub(crate) fn resolve_path(input: &str, current: &Path) -> PathBuf {
    let trimmed = input.trim().trim_matches('"').trim();
    if trimmed.is_empty() {
        return current.to_path_buf();
    }
    if let Some(home) = dirs::home_dir() {
        if trimmed == "~" {
            return home;
        }
        if let Some(rest) = trimmed
            .strip_prefix("~/")
            .or_else(|| trimmed.strip_prefix("~\\"))
        {
            return if rest.is_empty() {
                home
            } else {
                home.join(rest)
            };
        }
    }
    let expanded = expand_env(trimmed);
    let path = PathBuf::from(&expanded);
    if path.is_absolute() {
        return path;
    }
    // `C:` on its own is drive-relative; a bare drive letter means its root.
    let bytes = expanded.as_bytes();
    if expanded.len() == 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        return PathBuf::from(format!("{expanded}/"));
    }
    current.join(path)
}

/// Replaces `%NAME%` with the environment variable, leaving unknown or lone
/// `%` characters untouched.
pub(crate) fn expand_env(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) if end > 0 => {
                let name = &after[..end];
                match std::env::var(name) {
                    Ok(value) => out.push_str(&value),
                    Err(_) => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

