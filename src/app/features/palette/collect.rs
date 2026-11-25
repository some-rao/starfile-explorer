//! Row collection: files, commands, paths, recents.

use crate::app::*;
use super::*;

impl crate::app::App {
    pub(crate) fn palette_rebuild(&mut self) {
        let (mode, text) = {
            let Some(palette) = self.palette.as_ref() else {
                return;
            };
            (palette.mode.clone(), palette.text.clone())
        };
        let base = self.tabs[self.active].path.clone();
        let show_hidden = self.show_hidden;

        let rows: Vec<Row> = match mode {
            Mode::Files => match parse_prefix(&text) {
                (Prefix::Files(scope), rest) => {
                    self.collect_file_rows(scope, rest.trim(), &base, show_hidden)
                }
                (Prefix::Commands, rest) => self.collect_command_rows(rest),
                (Prefix::Path, rest) => self.collect_path_rows(rest, &base, show_hidden),
                (Prefix::Recents, rest) => self.collect_recent_rows(rest),
            },
            Mode::Actions(target) => {
                let mut rows = Vec::new();
                let filter = text.to_lowercase();
                for command in item_commands(&target) {
                    let label = i18n::t(cmd_label(command)).to_string();
                    if !filter.is_empty() && !label.to_lowercase().contains(&filter) {
                        continue;
                    }
                    let reason = command_disabled(command, &target, self);
                    rows.push(Row {
                        kind: RowKind::Command(command),
                        label,
                        spans: Vec::new(),
                        detail: String::new(),
                        meta: String::new(),
                        enabled: reason.is_none(),
                        reason: reason.unwrap_or(""),
                    });
                }
                rows
            }
        };

        let Some(palette) = self.palette.as_mut() else {
            return;
        };
        palette.rows = rows;
        if palette.cursor >= palette.rows.len() {
            palette.cursor = palette.rows.len().saturating_sub(1);
        }
        palette.dirty = false;
        crate::diag::log(format!(
            "palette: rebuilt {} rows ({})",
            palette.rows.len(),
            if matches!(palette.mode, Mode::Files) {
                "results"
            } else {
                "commands"
            }
        ));
    }

    /// Entries from the open folder (or the running scan for a wider scope).
    /// With an empty filter the six most recently modified entries are listed.
    pub(crate) fn collect_file_rows(
        &self,
        scope: SearchScope,
        rest: &str,
        base: &Path,
        show_hidden: bool,
    ) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        if rest.is_empty() {
            let mut recent: Vec<&Entry> = self.tabs[self.active]
                .entries
                .iter()
                .filter(|entry| show_hidden || !entry.hidden)
                .collect();
            recent.sort_by_key(|entry| std::cmp::Reverse(entry.modified));
            for entry in recent.into_iter().take(RECENT_ROWS) {
                rows.push(Row::file(entry, base, Vec::new()));
            }
            return rows;
        }

        let query = Query::parse(rest);
        let now = chrono::Local::now();
        let source: Vec<Entry> = match scope {
            SearchScope::Folder => self.tabs[self.active].entries.clone(),
            SearchScope::Subfolders | SearchScope::ThisPc => self
                .palette
                .as_ref()
                .and_then(|palette| palette.scan.as_ref())
                .map(|scan| scan.found.clone())
                .unwrap_or_default(),
        };

        // Glob terms are already enforced by `Query`; scoring them would fail
        // because `*` and `?` are not in the name.
        let terms: Vec<String> = query
            .free_terms()
            .iter()
            .filter(|term| !term.contains('*') && !term.contains('?'))
            .cloned()
            .collect();

        let mut candidates: Vec<Candidate> = Vec::new();
        for entry in source {
            if !show_hidden && entry.hidden {
                continue;
            }
            if !query.matches(&entry, now) {
                continue;
            }
            let (mut value, spans) = score(&entry.name_lower, &terms).unwrap_or((0, Vec::new()));
            if entry.is_dir {
                value += 60;
            }
            candidates.push((entry, value, spans));
        }
        candidates.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| b.0.is_dir.cmp(&a.0.is_dir))
                .then_with(|| fsutil::natural_cmp(&a.0.name_lower, &b.0.name_lower))
        });

        let total = candidates.len();
        for (entry, _, spans) in candidates.into_iter().take(MAX_ROWS) {
            rows.push(Row::file(&entry, base, spans));
        }
        // "Tüm sonuçları göster" satırı: sonuçları sekmenin tamamında gösterir
        // (kapsam palet ön ekinden gelir).
        if total > MAX_ROWS {
            rows.push(Row {
                kind: RowKind::ShowAll,
                label: i18n::tf("Tüm sonuçları göster ({})", &[&total.to_string()]),
                spans: Vec::new(),
                detail: String::new(),
                meta: String::new(),
                enabled: true,
                reason: "",
            });
        }
        rows
    }

    /// Application commands, fuzzy-filtered by the text after `>`.
    pub(crate) fn collect_command_rows(&self, rest: &str) -> Vec<Row> {
        let terms = query_terms(rest);
        let mut rows = Vec::new();
        for command in app_commands(self.known.len()) {
            let label = app_cmd_label(command, self);
            let Some((_, spans)) = score(&label.to_lowercase(), &terms) else {
                continue;
            };
            let reason = app_cmd_disabled(command, self);
            rows.push(Row::app(command, label, spans, reason));
        }
        rows
    }

    /// Path-jump targets for the `/` prefix: the typed path itself first, then
    /// matching drives, known folders, subfolders, bookmarks and recents.
    pub(crate) fn collect_path_rows(&self, rest: &str, current: &Path, show_hidden: bool) -> Vec<Row> {
        let terms = query_terms(rest);
        let mut rows: Vec<Row> = Vec::new();

        // What the user is spelling is always the first row, even before it
        // matches anything else in the list.
        let typed = if rest.trim().is_empty() {
            None
        } else {
            Some(resolve_path(rest, current))
        };
        if let Some(path) = &typed {
            rows.push(Row::jump(
                path.clone(),
                jump_label(path),
                path.to_string_lossy().into_owned(),
                Vec::new(),
            ));
        }

        let mut seen: HashSet<PathBuf> = HashSet::new();
        if let Some(path) = &typed {
            seen.insert(path.clone());
        }
        let mut candidates: Vec<(PathBuf, String, String)> = Vec::new();

        let drives: Vec<(PathBuf, String)> = self
            .drives
            .lock()
            .unwrap()
            .iter()
            .map(|drive| (drive.root.clone(), drive.label.clone()))
            .collect();
        for (root, label) in drives {
            push_unique(
                &mut seen,
                &mut candidates,
                root.clone(),
                jump_label(&root),
                label,
            );
        }
        for (_, name, path) in &self.known {
            push_unique(
                &mut seen,
                &mut candidates,
                path.clone(),
                name.to_string(),
                path.to_string_lossy().into_owned(),
            );
        }
        // Subfolders only help while a filter is being typed; listing all of
        // them for an empty query would drown the quick places above.
        if !rest.trim().is_empty() {
            for entry in self.tabs[self.active].entries.iter() {
                if !entry.is_dir || (!show_hidden && entry.hidden) {
                    continue;
                }
                push_unique(
                    &mut seen,
                    &mut candidates,
                    entry.path.clone(),
                    entry.name.clone(),
                    String::new(),
                );
            }
        }
        for path in self.bookmarks.iter().chain(self.recent.iter()) {
            push_unique(
                &mut seen,
                &mut candidates,
                path.clone(),
                jump_label(path),
                path.to_string_lossy().into_owned(),
            );
        }

        let mut matched: Vec<(i32, Row)> = Vec::new();
        for (path, label, detail) in candidates {
            let label_lower = label.to_lowercase();
            let path_lower = path.to_string_lossy().to_lowercase();
            let Some((value, spans)) = match_label(&label_lower, &path_lower, &terms) else {
                continue;
            };
            matched.push((value, Row::jump(path, label, detail, spans)));
        }
        matched.sort_by(|a, b| {
            b.0.cmp(&a.0).then_with(|| {
                fsutil::natural_cmp(&a.1.label.to_lowercase(), &b.1.label.to_lowercase())
            })
        });
        for (_, row) in matched
            .into_iter()
            .take(MAX_ROWS.saturating_sub(rows.len()))
        {
            rows.push(row);
        }
        rows.truncate(MAX_ROWS);
        rows
    }

    /// Recent folders (`@`), most recent first, filtered by text.
    pub(crate) fn collect_recent_rows(&self, rest: &str) -> Vec<Row> {
        let terms = query_terms(rest);
        let mut seen: HashSet<PathBuf> = HashSet::new();
        let mut candidates: Vec<(PathBuf, String, String)> = Vec::new();
        for path in self.recent.iter().chain(self.bookmarks.iter()) {
            push_unique(
                &mut seen,
                &mut candidates,
                path.clone(),
                jump_label(path),
                path.to_string_lossy().into_owned(),
            );
        }

        let mut matched: Vec<(i32, Row)> = Vec::new();
        for (path, label, detail) in candidates {
            let label_lower = label.to_lowercase();
            let path_lower = path.to_string_lossy().to_lowercase();
            let Some((value, spans)) = match_label(&label_lower, &path_lower, &terms) else {
                continue;
            };
            matched.push((value, Row::jump(path, label, detail, spans)));
        }
        // Stable sort: equal scores keep the recency order.
        matched.sort_by_key(|(value, _)| std::cmp::Reverse(*value));
        matched
            .into_iter()
            .take(MAX_ROWS)
            .map(|(_, row)| row)
            .collect()
    }
}
