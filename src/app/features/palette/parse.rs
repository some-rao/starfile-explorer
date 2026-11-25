//! Prefix parsing and scope labels.

use crate::query::SearchScope;


// ---------------------------------------------------------------- parsing

/// What the palette lists, derived from the query's leading symbol. Keeping it
/// in the text means the mode can never drift away from what the user typed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prefix {
    /// File search in a scope. `;` widens it to subfolders and `;;` to this PC.
    Files(SearchScope),
    /// `>` application commands.
    Commands,
    /// `/` path jump.
    Path,
    /// `@` recent folders.
    Recents,
}

/// Splits the leading prefix from the free-text query. `;` / `;;` are only a
/// prefix when alone or followed by a space, so a file named `;notes.txt` can
/// still be searched; `>` / `/` / `@` are immediate prefixes.
pub fn parse_prefix(text: &str) -> (Prefix, &str) {
    if let Some(rest) = text.strip_prefix(";;") {
        if rest.is_empty() || rest.starts_with(char::is_whitespace) {
            return (Prefix::Files(SearchScope::ThisPc), rest.trim_start());
        }
    }
    if let Some(rest) = text.strip_prefix(';') {
        if rest.is_empty() || rest.starts_with(char::is_whitespace) {
            return (Prefix::Files(SearchScope::Subfolders), rest.trim_start());
        }
    }
    if let Some(rest) = text.strip_prefix('>') {
        return (Prefix::Commands, rest.trim_start());
    }
    if let Some(rest) = text.strip_prefix('/') {
        return (Prefix::Path, rest.trim_start());
    }
    if let Some(rest) = text.strip_prefix('@') {
        return (Prefix::Recents, rest.trim_start());
    }
    (Prefix::Files(SearchScope::Folder), text)
}

/// The pill that names what the palette currently lists.
pub(crate) fn prefix_label(prefix: Prefix) -> &'static str {
    match prefix {
        Prefix::Files(SearchScope::Folder) => "Bu klasör",
        Prefix::Files(SearchScope::Subfolders) => "Alt klasörler",
        Prefix::Files(SearchScope::ThisPc) => "Bu bilgisayar",
        Prefix::Commands => "Komutlar",
        Prefix::Path => "Yol",
        Prefix::Recents => "Son kullanılanlar",
    }
}

/// Placeholder shown inside the empty input for the current prefix.
pub(crate) fn prefix_hint(prefix: Prefix) -> &'static str {
    match prefix {
        Prefix::Files(_) => "Dosya veya klasör ara — komutlar için > yaz",
        Prefix::Commands => "Komut ara",
        Prefix::Path => "Yol yaz",
        Prefix::Recents => "Son klasör ara",
    }
}

/// Footer key legend for the current prefix.
pub(crate) fn prefix_footer(prefix: Prefix) -> &'static str {
    match prefix {
        Prefix::Files(_) => "↑↓ taşı   ↵ aç   → komutlar   ← geri   Esc kapat",
        Prefix::Commands => "↑↓ taşı   ↵ çalıştır   Esc kapat",
        Prefix::Path => "↑↓ taşı   ↵ git   Esc kapat",
        Prefix::Recents => "↑↓ taşı   ↵ aç   Esc kapat",
    }
}

pub(crate) fn prefix_for(scope: SearchScope) -> &'static str {
    match scope {
        SearchScope::Folder => "",
        SearchScope::Subfolders => "; ",
        SearchScope::ThisPc => ";; ",
    }
}

pub(crate) fn next_scope(scope: SearchScope) -> SearchScope {
    match scope {
        SearchScope::Folder => SearchScope::Subfolders,
        SearchScope::Subfolders => SearchScope::ThisPc,
        SearchScope::ThisPc => SearchScope::Folder,
    }
}

pub(crate) fn prev_scope(scope: SearchScope) -> SearchScope {
    match scope {
        SearchScope::Folder => SearchScope::ThisPc,
        SearchScope::Subfolders => SearchScope::Folder,
        SearchScope::ThisPc => SearchScope::Subfolders,
    }
}

