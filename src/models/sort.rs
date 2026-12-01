//! Sort keys, natural ordering, and Explorer's date grouping.

use std::cmp::Ordering;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::models::entry::Entry;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum SortKey {
    #[default]
    Name,
    Modified,
    Type,
    Size,
}

/// How a folder's list is split into sections.
///
/// `Smart` is the default: folders get their own "Folders" section and files
/// follow under "Files" whenever the folder contains both. A folder with only
/// one kind stays a single plain list, so the headers never add noise.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum GroupMode {
    /// One sorted run, no headers.
    None,
    /// Explorer's date buckets ("Today", "Yesterday", ...).
    Date,
    /// Folders first, then files, with a header per section.
    #[default]
    Smart,
}

/// Natural comparison so `"file2" < "file10"`. Allocation-free: creating a
/// String on every comparison visibly stalled sorting tens of thousands of
/// entries. UTF-8 byte order matches code point order; digits are one byte.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        let (ca, cb) = (a[i], b[j]);
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let digits = |s: &[u8], mut k: usize| {
                while k < s.len() && s[k] == b'0' {
                    k += 1;
                }
                let start = k;
                while k < s.len() && s[k].is_ascii_digit() {
                    k += 1;
                }
                (start, k)
            };
            let (sa, ea) = digits(a, i);
            let (sb, eb) = digits(b, j);
            let o = (ea - sa)
                .cmp(&(eb - sb))
                .then_with(|| a[sa..ea].cmp(&b[sb..eb]));
            if o != Ordering::Equal {
                return o;
            }
            i = ea;
            j = eb;
        } else {
            if ca != cb {
                return ca.cmp(&cb);
            }
            i += 1;
            j += 1;
        }
    }
    (a.len() - i).cmp(&(b.len() - j))
}

pub fn compare(a: &Entry, b: &Entry, key: SortKey, asc: bool) -> Ordering {
    // Folders always come first, whatever the sort key. Sorting by date used to
    // mix folders into the files, which made a normal folder look scattered;
    // `GroupMode::Smart` relies on this ordering to split the list cleanly.
    if a.is_dir != b.is_dir {
        return b.is_dir.cmp(&a.is_dir);
    }
    let name = || natural_cmp(&a.name_lower, &b.name_lower);
    let o = match key {
        SortKey::Name => name(),
        SortKey::Size => a.size.cmp(&b.size).then_with(name),
        SortKey::Modified => a.modified.cmp(&b.modified).then_with(name),
        SortKey::Type => a.ext.cmp(&b.ext).then_with(name),
    };
    if asc {
        o
    } else {
        o.reverse()
    }
}

/// Explorer's "Date modified" group labels, newest to oldest.
pub const DATE_GROUPS: [&str; 8] = [
    "Bugün",
    "Dün",
    "Bu haftanın başlarında",
    "Geçen hafta",
    "Bu ayın başlarında",
    "Geçen ay",
    "Bu yılın başlarında",
    "Uzun zaman önce",
];

/// Index into `DATE_GROUPS`.
pub fn date_group(t: Option<SystemTime>, now: chrono::DateTime<chrono::Local>) -> u8 {
    use chrono::{Datelike, Duration as CDur};
    let Some(t) = t else { return 7 };
    let d = chrono::DateTime::<chrono::Local>::from(t).date_naive();
    let today = now.date_naive();
    if d >= today {
        return 0;
    }
    if d == today - CDur::days(1) {
        return 1;
    }
    let week_start = today - CDur::days(today.weekday().num_days_from_monday() as i64);
    if d >= week_start {
        return 2;
    }
    if d >= week_start - CDur::days(7) {
        return 3;
    }
    let month_start = today.with_day(1).unwrap_or(today);
    if d >= month_start {
        return 4;
    }
    let last_month = month_start - CDur::days(1);
    if d.year() == last_month.year() && d.month() == last_month.month() {
        return 5;
    }
    if d.year() == today.year() {
        return 6;
    }
    7
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn entry(name: &str, is_dir: bool, size: u64, ext: &str) -> Entry {
        let modified = Some(SystemTime::now());
        Entry {
            name: name.to_string(),
            name_lower: name.to_lowercase(),
            path: PathBuf::from(name),
            is_dir,
            size,
            modified,
            created: None,
            hidden: false,
            ext: ext.to_string(),
            plain_dir: is_dir,
            time_label: String::new(),
            empty_dir: false,
        }
    }

    #[test]
    fn folders_stay_first_for_every_sort_key() {
        let folder = entry("zzz-folder", true, 0, "");
        let file = entry("aaa-file", false, 4 * 1024 * 1024, "bin");
        for key in [SortKey::Name, SortKey::Modified, SortKey::Type, SortKey::Size] {
            for asc in [true, false] {
                assert_eq!(
                    compare(&folder, &file, key, asc),
                    Ordering::Less,
                    "folder must lead for {key:?} (asc={asc})"
                );
                assert_eq!(
                    compare(&file, &folder, key, asc),
                    Ordering::Greater,
                    "file must follow for {key:?} (asc={asc})"
                );
            }
        }
    }

    #[test]
    fn smart_grouping_is_the_default() {
        assert_eq!(GroupMode::default(), GroupMode::Smart);
    }
}
