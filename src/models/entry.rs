//! File system entry model shared by the explorer, search, and preview features.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::utils::format_time;

pub(crate) const ATTR_READONLY: u32 = 0x1;
pub(crate) const ATTR_HIDDEN: u32 = 0x2;
pub(crate) const ATTR_SYSTEM: u32 = 0x4;
pub const ATTR_DIR: u32 = 0x10;
pub(crate) const ATTR_REPARSE: u32 = 0x400;

/// Windows file attributes. Other systems produce the same bits: names that
/// start with a dot are hidden and symbolic links count as reparse points.
#[cfg(windows)]
pub fn attributes(_path: &Path, md: &fs::Metadata) -> u32 {
    use std::os::windows::fs::MetadataExt;
    md.file_attributes()
}

#[cfg(not(windows))]
pub fn attributes(path: &Path, md: &fs::Metadata) -> u32 {
    let mut a = 0;
    if md.file_type().is_symlink() {
        a |= ATTR_REPARSE;
        if fs::metadata(path).is_ok_and(|m| m.is_dir()) {
            a |= ATTR_DIR;
        }
    } else if md.is_dir() {
        a |= ATTR_DIR;
    }
    if path
        .file_name()
        .is_some_and(|n| n.as_encoded_bytes().first() == Some(&b'.'))
    {
        a |= ATTR_HIDDEN;
    }
    a
}

/// Hidden or system file.
pub fn is_hidden_attr(a: u32) -> bool {
    a & (ATTR_HIDDEN | ATTR_SYSTEM) != 0
}

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub name_lower: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub created: Option<SystemTime>,
    pub hidden: bool,
    pub ext: String,
    /// Ordinary folder: its icon is the standard folder icon, so all such
    /// folders share one icon. Windows only applies a folder-specific icon
    /// (desktop.ini) when the readonly or system attribute is set; reparse
    /// points are kept separate too.
    pub plain_dir: bool,
    /// Pre-formatted modification time ("day.month.year hour:minute"). Avoids
    /// repeating the chrono conversion for every list row on every frame.
    pub time_label: String,
    /// Folder with no entries at all. Used to draw a distinct, muted folder
    /// icon so empty folders are recognisable without opening them.
    pub empty_dir: bool,
}

impl Entry {
    pub fn from_metadata(path: PathBuf, md: &fs::Metadata) -> Entry {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        let attrs = attributes(&path, md);
        let is_dir = attrs & ATTR_DIR != 0;
        let ext = if is_dir {
            String::new()
        } else {
            path.extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        };
        let empty_dir = is_dir && dir_is_empty(&path);
        Entry {
            name_lower: name.to_lowercase(),
            name,
            path,
            is_dir,
            size: if is_dir { 0 } else { md.len() },
            modified: md.modified().ok(),
            created: md.created().ok(),
            hidden: is_hidden_attr(attrs),
            ext,
            plain_dir: cfg!(windows)
                && is_dir
                && attrs & (ATTR_READONLY | ATTR_SYSTEM | ATTR_REPARSE) == 0,
            time_label: format_time(md.modified().ok()),
            empty_dir,
        }
    }
}

/// `read_dir` bir öğe döndürmezse klasör boştur. Okunamayan klasörler (izin
/// yok, bağlantı koptu) "boş" sayılmaz; normal ikonlarıyla kalırlar.
fn dir_is_empty(path: &Path) -> bool {
    fs::read_dir(path).is_ok_and(|mut rd| rd.next().is_none())
}

pub fn kind_label(e: &Entry) -> String {
    if e.is_dir {
        crate::i18n::t("Klasör").into()
    } else if e.ext.is_empty() {
        crate::i18n::t("Dosya").into()
    } else {
        crate::i18n::tf("{} dosyası", &[&e.ext.to_uppercase()])
    }
}

pub fn is_image(ext: &str) -> bool {
    matches!(
        ext,
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "ico" | "svg"
    )
}

pub fn icon(e: &Entry) -> &'static str {
    if e.is_dir {
        return "📁";
    }
    match e.ext.as_str() {
        x if is_image(x) => "🖼",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "wma" | "opus" => "🎵",
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "flv" | "m4v" => "🎞",
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "bz2" | "zst" | "cab" | "iso" => "📦",
        "exe" | "msi" | "bat" | "cmd" | "ps1" | "dll" | "sys" | "com" => "⚙",
        "pdf" => "📕",
        "doc" | "docx" | "odt" | "rtf" | "xls" | "xlsx" | "csv" | "ppt" | "pptx" => "📊",
        "lnk" | "url" => "🔗",
        "txt" | "md" | "log" | "ini" | "cfg" | "json" | "toml" | "yaml" | "yml" | "xml"
        | "html" | "css" | "js" | "ts" | "rs" | "py" | "c" | "cpp" | "h" | "cs" | "java" | "go"
        | "lua" | "sh" => "📝",
        _ => "📄",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn empty_dir_flag_tracks_directory_contents() {
        static N: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "starfile-empty-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let md = fs::metadata(&root).unwrap();

        let e = Entry::from_metadata(root.clone(), &md);
        assert!(e.is_dir);
        assert!(e.empty_dir);

        fs::write(root.join("a.txt"), b"x").unwrap();
        let e = Entry::from_metadata(root.clone(), &md);
        assert!(!e.empty_dir);

        let _ = fs::remove_dir_all(&root);
    }
}
