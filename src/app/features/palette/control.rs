//! Palette lifecycle, scanning and key routing.

use crate::app::*;
use super::*;

impl crate::app::App {
    pub fn open_palette(&mut self) {
        crate::diag::log("palette: open");
        self.quick = None;
        self.menu = None;
        self.palette = Some(Palette::new());
        self.ctx.request_repaint();
    }

    pub fn close_palette(&mut self) {
        crate::diag::log("palette: close");
        if let Some(palette) = self.palette.as_mut() {
            if let Some(scan) = &palette.scan {
                scan.handle.cancel.store(true, Ordering::Relaxed);
            }
        }
        self.palette = None;
        self.ctx.request_repaint();
    }

    pub fn toggle_palette(&mut self) {
        if self.palette.is_some() {
            self.close_palette();
        } else if matches!(self.dialog, Dialog::None) {
            self.open_palette();
        }
    }

    /// `Esc` and `←` step back one level; at the top level they close.
    pub fn palette_back(&mut self, ctx: &egui::Context) {
        let mut close = false;
        {
            let Some(palette) = self.palette.as_mut() else {
                return;
            };
            match &palette.mode {
                Mode::Actions(entry) => {
                    crate::diag::log(format!("palette: back from actions for {:?}", entry.path));
                    palette.mode = Mode::Files;
                    palette.text = palette.saved_query.clone();
                    palette.last_text = palette.text.clone();
                    palette.cursor = palette.saved_cursor;
                    palette.dirty = true;
                    palette.scroll_to = Some(palette.cursor);
                }
                Mode::Files => {
                    crate::diag::log("palette: back from results (close)");
                    close = true;
                }
            }
        }
        if close {
            self.close_palette();
        } else {
            set_caret(ctx, usize::MAX);
        }
    }

    // ------------------------------------------------------------ lifecycle

    pub(crate) fn palette_ui(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        if self.palette.is_none() {
            return;
        }

        // Keep the query focused even after a row click moved focus away.
        if !ctx.memory(|memory| memory.has_focus(input_id())) {
            ctx.memory_mut(|memory| memory.request_focus(input_id()));
        }

        self.palette_note_edit();
        self.palette_poll_scan(ctx);
        self.palette_start_scan(ctx);
        self.palette_keys(ctx, actions);

        if self.palette.is_none() {
            return;
        }
        if self.palette.as_ref().map(|p| p.dirty).unwrap_or(false) {
            self.palette_rebuild();
        }
        self.palette_draw(ctx, actions);
    }

    pub(crate) fn palette_note_edit(&mut self) {
        let changed = self
            .palette
            .as_ref()
            .map(|p| p.text != p.last_text)
            .unwrap_or(false);
        if !changed {
            return;
        }
        // Arama sürerken palet sorgusu sonuçları canlı daraltır; eskiden bunu
        // araç çubuğundaki arama kutusu yapardı.
        let query = match self.palette.as_ref() {
            Some(palette) => match parse_prefix(&palette.text) {
                (Prefix::Files(_), rest) => rest.trim().to_string(),
                _ => String::new(),
            },
            None => String::new(),
        };
        if self.tabs[self.active].search.is_some() {
            let tab = &mut self.tabs[self.active];
            if tab.filter != query {
                tab.filter = query;
                tab.view_dirty = true;
            }
        }
        let Some(palette) = self.palette.as_mut() else {
            return;
        };
        if let Some(scan) = &palette.scan {
            scan.handle.cancel.store(true, Ordering::Relaxed);
        }
        palette.scan = None;
        palette.last_text = palette.text.clone();
        palette.last_edit = Instant::now();
        palette.dirty = true;
    }

    pub(crate) fn palette_poll_scan(&mut self, ctx: &egui::Context) {
        let mut dirty = false;
        let scanning;
        {
            let Some(palette) = self.palette.as_mut() else {
                return;
            };
            if let Some(scan) = &mut palette.scan {
                while let Ok(message) = scan.handle.rx.try_recv() {
                    match message {
                        fsutil::SearchMsg::Batch(entries) => {
                            scan.found_total += entries.len();
                            if scan.found.len() < SCAN_KEEP {
                                let room = SCAN_KEEP - scan.found.len();
                                scan.found.extend(entries.into_iter().take(room));
                            }
                            dirty = true;
                        }
                        fsutil::SearchMsg::Done => {
                            scan.done = true;
                            dirty = true;
                        }
                    }
                }
                scan.scanned = scan.handle.scanned.load(Ordering::Relaxed);
            }
            if dirty {
                palette.dirty = true;
            }
            scanning = palette.scan.as_ref().map(|s| !s.done).unwrap_or(false);
        }
        if scanning {
            ctx.request_repaint_after(SCAN_REPAINT);
        }
    }

    pub(crate) fn palette_cancel_scan(&mut self) {
        let Some(palette) = self.palette.as_mut() else {
            return;
        };
        if let Some(scan) = &palette.scan {
            scan.handle.cancel.store(true, Ordering::Relaxed);
        }
        if palette.scan.take().is_some() {
            palette.dirty = true;
        }
    }

    pub(crate) fn palette_start_scan(&mut self, ctx: &egui::Context) {
        let (scope, rest) = {
            let Some(palette) = self.palette.as_ref() else {
                return;
            };
            match palette.mode {
                Mode::Files => match parse_prefix(&palette.text) {
                    (Prefix::Files(scope), rest) => (Some(scope), rest.trim().to_string()),
                    _ => (None, String::new()),
                },
                Mode::Actions(_) => (None, String::new()),
            }
        };

        let scope = match scope {
            Some(SearchScope::Subfolders) => SearchScope::Subfolders,
            Some(SearchScope::ThisPc) => SearchScope::ThisPc,
            _ => {
                self.palette_cancel_scan();
                return;
            }
        };

        if rest.is_empty() {
            self.palette_cancel_scan();
            return;
        }

        let key = format!("{scope:?}|{rest}");
        let elapsed;
        let (needs_start, running_wrong) = {
            let Some(palette) = self.palette.as_ref() else {
                return;
            };
            elapsed = palette.last_edit.elapsed();
            match &palette.scan {
                None => (true, false),
                Some(scan) if scan.key != key => (scan.done, !scan.done),
                Some(_) => (false, false),
            }
        };

        if running_wrong {
            let Some(palette) = self.palette.as_mut() else {
                return;
            };
            if let Some(scan) = palette.scan.take() {
                scan.handle.cancel.store(true, Ordering::Relaxed);
            }
            palette.dirty = true;
        }

        if !needs_start {
            return;
        }
        if elapsed < SCAN_DEBOUNCE {
            ctx.request_repaint_after(SCAN_DEBOUNCE - elapsed);
            return;
        }

        let roots = match scope {
            SearchScope::Subfolders => vec![self.tabs[self.active].path.clone()],
            SearchScope::ThisPc => {
                let drives = self.drives.lock().unwrap();
                drives.iter().map(|drive| drive.root.clone()).collect()
            }
            SearchScope::Folder => return,
        };
        let query = Query::parse(&rest);
        let handle = fsutil::spawn_search(roots, query, ctx.clone());

        let Some(palette) = self.palette.as_mut() else {
            return;
        };
        palette.scan = Some(Scan {
            handle,
            key,
            found: Vec::new(),
            found_total: 0,
            scanned: 0,
            done: false,
        });
        palette.dirty = true;
    }

    // ------------------------------------------------------------ keys

    pub(crate) fn palette_keys(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let (files_mode, text, empty, drillable) = {
            let Some(palette) = self.palette.as_ref() else {
                return;
            };
            (
                matches!(palette.mode, Mode::Files),
                palette.text.clone(),
                palette.text.is_empty(),
                // `→` only drills when there is an entry row to drill into, so
                // the key is left to the text edit in the `>` / `/` / `@` lists.
                palette
                    .rows
                    .get(palette.cursor)
                    .map(|row| matches!(row.kind, RowKind::Entry(_)))
                    .unwrap_or(false),
            )
        };

        let mut up = false;
        let mut down = false;
        let mut page_up = false;
        let mut page_down = false;
        let mut enter = false;
        let mut reveal = false;
        let mut peek = false;
        let mut drill = false;
        let mut back = false;
        let mut cycle: Option<bool> = None;

        // Read the caret position before taking the input lock: loading the
        // text-edit state goes through `Context::data_mut`, which takes the
        // same context lock as `input_mut` and would deadlock the UI thread.
        let caret_end = caret_at_end(ctx, input_id(), &text);
        let caret_start = caret_at_start(ctx, input_id());

        ctx.input_mut(|input| {
            up = input.consume_key(Modifiers::NONE, Key::ArrowUp);
            down = input.consume_key(Modifiers::NONE, Key::ArrowDown);
            page_up = input.consume_key(Modifiers::NONE, Key::PageUp);
            page_down = input.consume_key(Modifiers::NONE, Key::PageDown);

            if input.key_pressed(Key::Enter) {
                if input.modifiers.ctrl {
                    reveal = true;
                    input.consume_key(Modifiers::CTRL, Key::Enter);
                } else if input.modifiers == Modifiers::NONE {
                    enter = true;
                    input.consume_key(Modifiers::NONE, Key::Enter);
                }
            }
            if input.modifiers.ctrl && input.key_pressed(Key::Space) {
                peek = true;
                input.consume_key(Modifiers::CTRL, Key::Space);
            }

            // Tab / Shift+Tab cycle the search scope. Consume it so the text
            // edit never loses focus.
            if input.consume_key(Modifiers::NONE, Key::Tab) {
                cycle = Some(false);
            } else if input.consume_key(Modifiers::SHIFT, Key::Tab) {
                cycle = Some(true);
            }

            let plain = !input.modifiers.ctrl && !input.modifiers.alt && !input.modifiers.shift;
            if plain {
                if files_mode {
                    // `→` drills into the item commands only when the caret is
                    // already at the end of the query and an entry is selected;
                    // otherwise the text edit gets the key and moves the caret.
                    if drillable && caret_end && input.consume_key(Modifiers::NONE, Key::ArrowRight)
                    {
                        drill = true;
                    }
                } else {
                    if input.key_pressed(Key::ArrowLeft)
                        && caret_start
                        && input.consume_key(Modifiers::NONE, Key::ArrowLeft)
                    {
                        back = true;
                    }
                    if empty && input.consume_key(Modifiers::NONE, Key::Backspace) {
                        back = true;
                    }
                }
            }
        });

        if drill || back || cycle.is_some() || enter || reveal || peek {
            crate::diag::log(format!(
                "palette: keys drill={drill} back={back} cycle={cycle:?} enter={enter} reveal={reveal} peek={peek}"
            ));
        }

        if back {
            self.palette_back(ctx);
            return;
        }
        if drill {
            self.palette_drill(ctx);
            return;
        }
        if let Some(backwards) = cycle {
            self.palette_cycle_scope(ctx, backwards);
            return;
        }

        if let Some(palette) = self.palette.as_mut() {
            let count = palette.rows.len();
            if count > 0 {
                let mut cursor = palette.cursor.min(count - 1);
                if up {
                    cursor = cursor.saturating_sub(1);
                }
                if down {
                    cursor = (cursor + 1).min(count - 1);
                }
                if page_up {
                    cursor = cursor.saturating_sub(8);
                }
                if page_down {
                    cursor = (cursor + 8).min(count - 1);
                }
                if cursor != palette.cursor {
                    palette.cursor = cursor;
                    palette.scroll_to = Some(cursor);
                }
            }
        }

        if enter {
            self.palette_activate(actions);
        } else if reveal {
            self.palette_reveal(actions);
        } else if peek {
            self.palette_peek();
        }
    }

    pub(crate) fn palette_cycle_scope(&mut self, ctx: &egui::Context, backwards: bool) {
        let (scope, rest) = {
            let Some(palette) = self.palette.as_ref() else {
                return;
            };
            if !matches!(palette.mode, Mode::Files) {
                return;
            }
            // Scope cycling only applies to the file-search prefix; the `>` / `/`
            // / `@` modes have no scope to cycle.
            match parse_prefix(&palette.text) {
                (Prefix::Files(scope), rest) => (scope, rest.to_string()),
                _ => return,
            }
        };
        let scope = if backwards {
            prev_scope(scope)
        } else {
            next_scope(scope)
        };
        let text = format!("{}{}", prefix_for(scope), rest);

        let Some(palette) = self.palette.as_mut() else {
            return;
        };
        if let Some(scan) = &palette.scan {
            scan.handle.cancel.store(true, Ordering::Relaxed);
        }
        palette.scan = None;
        palette.text = text.clone();
        palette.last_text = text;
        palette.cursor = 0;
        palette.last_edit = Instant::now();
        palette.dirty = true;
        set_caret(ctx, usize::MAX);
    }

    pub(crate) fn palette_drill(&mut self, ctx: &egui::Context) {
        let target = {
            let Some(palette) = self.palette.as_ref() else {
                return;
            };
            palette
                .rows
                .get(palette.cursor)
                .and_then(|row| match &row.kind {
                    RowKind::Entry(entry) => Some(entry.clone()),
                    _ => None,
                })
        };
        let Some(entry) = target else {
            return;
        };
        let Some(palette) = self.palette.as_mut() else {
            return;
        };
        crate::diag::log(format!(
            "palette: drill into {:?} (cursor {})",
            entry.path, palette.cursor
        ));
        palette.saved_query = palette.text.clone();
        palette.saved_cursor = palette.cursor;
        palette.mode = Mode::Actions(entry);
        palette.text.clear();
        palette.last_text.clear();
        palette.cursor = 0;
        palette.dirty = true;
        if let Some(scan) = &palette.scan {
            scan.handle.cancel.store(true, Ordering::Relaxed);
        }
        palette.scan = None;
        set_caret(ctx, 0);
    }

    pub(crate) fn palette_reveal(&mut self, actions: &mut Vec<Action>) {
        if let Some(entry) = highlighted_entry(self) {
            self.close_palette();
            actions.push(Action::RevealPath(entry.path));
        }
    }

    pub(crate) fn palette_peek(&mut self) {
        if let Some(entry) = highlighted_entry(self) {
            self.palette = None;
            self.quick = Some(QuickLook::new(entry));
            self.ctx.request_repaint();
        }
    }

    pub(crate) fn palette_activate(&mut self, actions: &mut Vec<Action>) {
        let (mode, row) = {
            let Some(palette) = self.palette.as_ref() else {
                return;
            };
            let Some(row) = palette.rows.get(palette.cursor) else {
                return;
            };
            if !row.enabled {
                return;
            }
            (palette.mode.clone(), row.clone())
        };

        crate::diag::log(format!(
            "palette: activate {:?} ({})",
            row.label,
            if matches!(mode, Mode::Files) {
                "results"
            } else {
                "commands"
            }
        ));

        match mode {
            Mode::Files => match row.kind {
                RowKind::Entry(entry) => {
                    self.close_palette();
                    actions.push(Action::OpenEntry(entry.path, entry.is_dir));
                }
                RowKind::Jump(path) => {
                    self.close_palette();
                    actions.push(Action::Navigate(path));
                }
                RowKind::App(cmd) => {
                    let action = app_cmd_action(cmd, self);
                    self.close_palette();
                    actions.push(action);
                }
                RowKind::ShowAll => {
                    let (prefix, filter) = {
                        let Some(palette) = self.palette.as_ref() else {
                            return;
                        };
                        let (prefix, rest) = parse_prefix(&palette.text);
                        (prefix, rest.trim().to_string())
                    };
                    // Kapsam palet ön ekinden gelir: `;` alt klasörler, `;;` bu bilgisayar.
                    let scope = match prefix {
                        Prefix::Files(SearchScope::Subfolders) => SearchScope::Subfolders,
                        Prefix::Files(SearchScope::ThisPc) => SearchScope::ThisPc,
                        _ => SearchScope::Folder,
                    };
                    let tab = &mut self.tabs[self.active];
                    tab.filter = filter;
                    tab.view_dirty = true;
                    self.close_palette();
                    actions.push(Action::SetSearchScope(scope));
                    actions.push(Action::StartSearch);
                }
                RowKind::Command(_) => {}
            },
            Mode::Actions(target) => {
                let RowKind::Command(command) = row.kind else {
                    return;
                };
                self.close_palette();
                match command {
                    ItemCmd::Open => {
                        actions.push(Action::OpenEntry(target.path, target.is_dir));
                    }
                    ItemCmd::OpenWith => actions.push(Action::OpenWith(target.path)),
                    ItemCmd::OpenContaining => actions.push(Action::RevealPath(target.path)),
                    ItemCmd::OpenNewTab => actions.push(Action::NewTab(target.path)),
                    ItemCmd::Copy => actions.push(Action::ClipboardPaths {
                        paths: vec![target.path],
                        cut: false,
                    }),
                    ItemCmd::Cut => actions.push(Action::ClipboardPaths {
                        paths: vec![target.path],
                        cut: true,
                    }),
                    ItemCmd::Rename => actions.push(Action::RenamePath(target.path)),
                    ItemCmd::Delete => actions.push(Action::DeletePaths {
                        paths: vec![target.path],
                        permanent: false,
                    }),
                    ItemCmd::CopyPath => actions.push(Action::CopyPathOf(vec![target.path])),
                    ItemCmd::Properties => actions.push(Action::Properties(target.path)),
                    ItemCmd::Preview => {
                        self.quick = Some(QuickLook::new(target));
                    }
                }
            }
        }
    }
}
