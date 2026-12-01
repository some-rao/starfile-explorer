use crate::app::*;
use super::*;
use std::path::PathBuf;
use std::time::SystemTime;

fn entry(path: &str, is_dir: bool) -> Entry {
    let path = PathBuf::from(path);
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    Entry {
        name_lower: name.to_lowercase(),
        name,
        path,
        is_dir,
        size: 0,
        modified: Some(SystemTime::now()),
        created: None,
        hidden: false,
        ext: String::new(),
        plain_dir: is_dir,
        time_label: String::new(),
        empty_dir: false,
    }
}

#[test]
fn prefix_cases() {
    use Prefix::Files;
    assert_eq!(parse_prefix("rapor"), (Files(SearchScope::Folder), "rapor"));
    assert_eq!(
        parse_prefix("; rapor"),
        (Files(SearchScope::Subfolders), "rapor")
    );
    assert_eq!(parse_prefix(";"), (Files(SearchScope::Subfolders), ""));
    assert_eq!(
        parse_prefix(";; rapor"),
        (Files(SearchScope::ThisPc), "rapor")
    );
    assert_eq!(parse_prefix(";;"), (Files(SearchScope::ThisPc), ""));
    // A file name that starts with a semicolon is not a scope prefix.
    assert_eq!(
        parse_prefix(";important.txt"),
        (Files(SearchScope::Folder), ";important.txt")
    );
}

#[test]
fn symbol_prefixes_are_immediate() {
    assert_eq!(parse_prefix("> yeni"), (Prefix::Commands, "yeni"));
    assert_eq!(parse_prefix(">yeni"), (Prefix::Commands, "yeni"));
    assert_eq!(parse_prefix("/c/"), (Prefix::Path, "c/"));
    assert_eq!(parse_prefix("@"), (Prefix::Recents, ""));
    assert_eq!(parse_prefix("@ projeler"), (Prefix::Recents, "projeler"));
}

#[test]
fn resolve_expands_home_and_environment() {
    let current = Path::new("C:/work");
    // Relative paths hang off the open folder.
    assert_eq!(resolve_path("sub", current), PathBuf::from("C:/work/sub"));
    // An absolute path is taken as-is. Drive-letter paths are only
    // absolute on Windows; on Unix they are ordinary relative names.
    #[cfg(windows)]
    assert_eq!(
        resolve_path("C:/Windows", current),
        PathBuf::from("C:/Windows")
    );
    #[cfg(not(windows))]
    assert_eq!(
        resolve_path("/usr/share", current),
        PathBuf::from("/usr/share")
    );
    // Unknown variables and lone percents stay literal.
    assert_eq!(expand_env("100%"), "100%");
    assert_eq!(expand_env("%NO_SUCH_VAR_XYZ%"), "%NO_SUCH_VAR_XYZ%");
    if let Some(home) = dirs::home_dir() {
        assert_eq!(resolve_path("~", current), home);
        assert_eq!(resolve_path("~/docs", current), home.join("docs"));
    }
}

#[test]
fn app_commands_have_no_duplicates() {
    let commands = app_commands(4);
    for (index, command) in commands.iter().enumerate() {
        assert!(
            !commands[..index].contains(command),
            "{command:?} listed twice"
        );
    }
    assert!(commands.contains(&AppCmd::Peek));
    assert!(commands.contains(&AppCmd::Paste));
    assert!(commands.contains(&AppCmd::Known(3)));
}

#[test]
fn scope_cycle_is_reversible() {
    let mut scope = SearchScope::Folder;
    for _ in 0..3 {
        scope = next_scope(scope);
    }
    assert_eq!(scope, SearchScope::Folder);
    assert_eq!(
        next_scope(prev_scope(SearchScope::ThisPc)),
        SearchScope::ThisPc
    );
}

#[test]
fn score_prefers_prefix_and_marks_it() {
    let terms = vec!["rep".to_string()];
    let (value, spans) = score("report.md", &terms).unwrap();
    assert!(value >= 800);
    assert_eq!(spans, vec![(0, 3)]);
    assert!(score("unrelated.txt", &terms).is_none());
}

#[test]
fn score_merges_contiguous_subsequence_hits() {
    let terms = vec!["rpt".to_string()];
    let (value, spans) = score("report", &terms).unwrap();
    assert_eq!(value, 200);
    assert_eq!(spans, vec![(0, 1), (2, 3), (5, 6)]);
}

#[test]
fn details_show_the_containing_folder_only() {
    let base = Path::new("C:/root");
    let direct = entry("C:/root/a.txt", false);
    assert_eq!(detail_for(&direct, base), "");
    let nested = entry("C:/root/sub/a.txt", false);
    assert_eq!(detail_for(&nested, base), "sub");
    // A hit from a wider scan shows its full parent folder.
    let outside = entry("C:/other/a.txt", false);
    assert_eq!(
        detail_for(&outside, base),
        outside.path.parent().unwrap().to_string_lossy()
    );
}

#[test]
fn command_list_matches_item_kind() {
    let file = entry("C:/root/a.txt", false);
    let commands = item_commands(&file);
    assert!(commands.contains(&ItemCmd::OpenWith));
    assert!(!commands.contains(&ItemCmd::OpenNewTab));

    let folder = entry("C:/root/sub", true);
    let commands = item_commands(&folder);
    assert!(commands.contains(&ItemCmd::OpenNewTab));
    assert!(!commands.contains(&ItemCmd::OpenWith));
}

#[test]
fn every_command_has_a_label() {
    let folder = entry("C:/root/sub", true);
    for command in item_commands(&folder) {
        assert!(!cmd_label(command).is_empty());
    }
}
