//! Keyboard shortcuts and modal key routing.

use crate::app::*;

impl App {
    /// Kaydırma pompası durum yönetimi: harekette başlat, 400 ms sessizlikte durdur.
    ///
    pub(crate) fn handle_keys(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        // The command palette is modal. Handle its global keys before any widget
        // is drawn, so Escape keeps working while the palette's text edit owns
        // keyboard focus, and none of the list shortcuts leak through.
        if self.palette.is_some() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.palette_back(ctx);
            }
            if ctx.input_mut(|i| shortcut(i, egui::Modifiers::CTRL, egui::Key::K)) {
                actions.push(Action::TogglePalette);
            }
            return;
        }
        let typing = ctx.wants_keyboard_input();
        let focused = ctx.input(|i| i.focused);
        let home = !self.tabs[self.active].lists_files();

        // Ctrl+V: panoda metin yoksa egui olay üretmez, doğrudan klavyeyi soruyoruz.
        let v = focused && win::ctrl_v_down();
        if v && !self.ctrl_v_prev && !typing && matches!(self.dialog, Dialog::None) {
            actions.push(Action::Paste);
        }
        self.ctrl_v_prev = v;
        // Linux: Ctrl+V pano metniyle birlikte yapıştırma olayı olarak gelir
        #[cfg(not(windows))]
        if !typing && matches!(self.dialog, Dialog::None) {
            let pasted = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let egui::Event::Paste(s) = e {
                        Some(s.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(text) = pasted {
                win::note_paste_text(&text);
                actions.push(Action::Paste);
            }
        }

        if !matches!(self.dialog, Dialog::None) {
            return;
        }

        // Ctrl+tekerlek: görünüm boyutu (Explorer gibi)
        let zoom = ctx.input(|i| i.zoom_delta());
        if zoom != 1.0 {
            self.zoom_acc += zoom.ln();
            if self.zoom_acc.abs() > 0.12 {
                let up = self.zoom_acc > 0.0;
                self.zoom_acc = 0.0;
                let lvl = if up {
                    (self.view_level + 1).min(VIEW_LEVELS.len() - 1)
                } else {
                    self.view_level.saturating_sub(1)
                };
                actions.push(Action::SetView(lvl));
            }
        }

        // Yazarken bile çalışan kısayollar
        ctx.input_mut(|i| {
            if shortcut(i, Modifiers::CTRL, Key::T) {
                actions.push(Action::NewTab(PathBuf::new()));
            }
            if shortcut(i, Modifiers::CTRL, Key::W) {
                actions.push(Action::CloseTab(self.active));
            }
            if shortcut(i, Modifiers::CTRL, Key::N) {
                actions.push(Action::NewWindow);
            }
            if shortcut(i, Modifiers::CTRL, Key::L)
                || shortcut(i, Modifiers::ALT, Key::D)
                || shortcut(i, Modifiers::NONE, Key::F4)
            {
                self.address_edit =
                    Some(self.tabs[self.active].path.to_string_lossy().into_owned());
                self.address_focus = true;
            }
            // Arama kutusu kalktı; arama ve komutlar paletten gelir.
            if shortcut(i, Modifiers::CTRL, Key::K)
                || shortcut(i, Modifiers::CTRL, Key::F)
                || shortcut(i, Modifiers::CTRL, Key::E)
                || shortcut(i, Modifiers::NONE, Key::F3)
            {
                actions.push(Action::TogglePalette);
            }
            if shortcut(i, Modifiers::CTRL | Modifiers::SHIFT, Key::Tab) {
                self.active = (self.active + self.tabs.len() - 1) % self.tabs.len();
            } else if shortcut(i, Modifiers::CTRL, Key::Tab) {
                self.active = (self.active + 1) % self.tabs.len();
            }
            if shortcut(i, Modifiers::NONE, Key::F5) || shortcut(i, Modifiers::CTRL, Key::R) {
                actions.push(Action::Refresh);
            }
            if shortcut(i, Modifiers::NONE, Key::F1) {
                self.dialog = Dialog::Help;
            }
            if shortcut(i, Modifiers::NONE, Key::F11) {
                let fs = i.viewport().fullscreen.unwrap_or(false);
                self.ctx
                    .send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fs));
            }
            if shortcut(i, Modifiers::ALT, Key::ArrowLeft)
                || i.pointer.button_pressed(egui::PointerButton::Extra1)
            {
                actions.push(Action::Back);
            }
            if shortcut(i, Modifiers::ALT, Key::ArrowRight)
                || i.pointer.button_pressed(egui::PointerButton::Extra2)
            {
                actions.push(Action::Forward);
            }
            if shortcut(i, Modifiers::ALT, Key::ArrowUp) {
                actions.push(Action::Up);
            }
            if shortcut(i, Modifiers::CTRL, Key::H) {
                self.show_hidden = !self.show_hidden;
                self.remember_view();
                self.mark_views_dirty();
            }
            // Ctrl+\: bölünmüş görünüm (ikinci bölme aynı klasörde açılır)
            if shortcut(i, Modifiers::CTRL, Key::Backslash) {
                actions.push(Action::ToggleSplit);
            }
            // Ctrl+Shift+1..6: Explorer'daki görünüm kısayolları
            for (k, lvl) in [
                (Key::Num1, 4),
                (Key::Num2, 3),
                (Key::Num3, 2),
                (Key::Num4, 1),
                (Key::Num6, 0),
            ] {
                if shortcut(i, Modifiers::CTRL | Modifiers::SHIFT, k) {
                    actions.push(Action::SetView(lvl));
                }
            }
            for (n, k) in [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
                Key::Num9,
            ]
            .into_iter()
            .enumerate()
            {
                if shortcut(i, Modifiers::CTRL, k) && n < self.tabs.len() {
                    self.active = n;
                }
            }
        });

        if typing || home {
            return;
        }

        let mut text_typed = String::new();
        ctx.input_mut(|i| {
            if shortcut(i, Modifiers::CTRL | Modifiers::SHIFT, Key::N) {
                actions.push(Action::NewFolder);
            }
            if shortcut(i, Modifiers::CTRL, Key::Z) {
                actions.push(Action::Undo);
            }
            if shortcut(i, Modifiers::CTRL, Key::X) {
                actions.push(Action::Cut);
            }
            if shortcut(i, Modifiers::CTRL, Key::C) {
                actions.push(Action::Copy);
            }
            if shortcut(i, Modifiers::CTRL, Key::A) {
                actions.push(Action::SelectAll);
            }
            if shortcut(i, Modifiers::CTRL | Modifiers::SHIFT, Key::C) {
                actions.push(Action::CopyPath);
            }
            if shortcut(i, Modifiers::CTRL, Key::D) {
                let p = self.tabs[self.active].path.clone();
                actions.push(Action::AddBookmark(p));
            }
            if shortcut(i, Modifiers::SHIFT, Key::Delete) {
                actions.push(Action::Delete { permanent: true });
            }
            if shortcut(i, Modifiers::NONE, Key::Delete) {
                actions.push(Action::Delete { permanent: false });
            }
            if shortcut(i, Modifiers::NONE, Key::F2) {
                actions.push(Action::Rename);
            }
            if NATIVE_MENU && shortcut(i, Modifiers::SHIFT, Key::F10) {
                actions.push(Action::ShellMenu {
                    extended: false,
                    background: false,
                });
            }
            if shortcut(i, Modifiers::NONE, Key::Backspace) {
                actions.push(Action::Up);
            }
            if shortcut(i, Modifiers::ALT, Key::Enter) {
                if let Some(e) = self.tabs[self.active].selected_entries().first() {
                    actions.push(Action::Properties(e.path.clone()));
                }
            }
            if shortcut(i, Modifiers::NONE, Key::Enter) {
                actions.push(Action::OpenSelected);
            }
            if shortcut(i, Modifiers::NONE, Key::Escape) {
                let t = &mut self.tabs[self.active];
                if t.search.is_some() {
                    actions.push(Action::ExitSearch);
                } else if !t.filter.is_empty() {
                    t.filter.clear();
                    t.view_dirty = true;
                } else {
                    t.selection.clear();
                }
            }
            for ev in &i.events {
                match ev {
                    egui::Event::Copy => actions.push(Action::Copy),
                    egui::Event::Cut => actions.push(Action::Cut),
                    egui::Event::Text(t) if !i.modifiers.ctrl && !i.modifiers.alt => {
                        text_typed.push_str(t)
                    }
                    _ => {}
                }
            }
        });

        // Ok tuşları: ayrıntılarda satır, simgelerde ızgara
        let grid = self.view_level > 0;
        let cols = if grid {
            self.grid_cols.max(1) as isize
        } else {
            1
        };
        let (n, shift, ctrl, step) = ctx.input(|i| {
            let mut step: Option<isize> = None;
            let page = if grid { cols * 4 } else { 20 };
            if i.key_pressed(Key::ArrowDown) {
                step = Some(cols);
            } else if i.key_pressed(Key::ArrowUp) {
                step = Some(-cols);
            } else if grid && i.key_pressed(Key::ArrowRight) {
                step = Some(1);
            } else if grid && i.key_pressed(Key::ArrowLeft) {
                step = Some(-1);
            } else if i.key_pressed(Key::PageDown) {
                step = Some(page);
            } else if i.key_pressed(Key::PageUp) {
                step = Some(-page);
            } else if i.key_pressed(Key::Home) {
                step = Some(isize::MIN / 2);
            } else if i.key_pressed(Key::End) {
                step = Some(isize::MAX / 2);
            }
            (
                self.tabs[self.active].view.len(),
                i.modifiers.shift,
                i.modifiers.ctrl,
                step,
            )
        });
        if let (Some(step), true) = (step, n > 0) {
            let t = self.tab();
            let cur = t.cursor_row().map(|r| r as isize).unwrap_or(-1);
            let row = if cur < 0 && step > 0 && step < 100_000 {
                0
            } else {
                cur.saturating_add(step).clamp(0, n as isize - 1) as usize
            };
            let idx = t.view[row];
            if shift {
                t.select_range_to(row);
            } else if ctrl {
                t.cursor = Some(idx);
            } else {
                t.select_only(idx);
            }
            t.scroll_to_cursor = true;
        }
        if ctrl {
            ctx.input(|i| {
                if i.key_pressed(Key::Space) {
                    let t = &mut self.tabs[self.active];
                    if let Some(c) = t.cursor {
                        if !t.selection.remove(&c) {
                            t.selection.insert(c);
                        }
                    }
                }
            });
        }
        // Oynatıcı (WebView2) odaktayken Boşluk/Esc egui'ye ulaşmaz; görüntüleyici
        // bu tuşları yakalayıp buraya yazar (bkz. `webview::hook_keys`).
        for k in self.web.take_keys() {
            if matches!(
                k,
                crate::webview::HotKey::Space | crate::webview::HotKey::Escape
            ) && self.quick.is_some()
            {
                self.quick = None;
            }
        }
        // Boşluk: seçili dosyayı PowerToys Peek ile önizle (Ctrl+Boşluk çoklu seçimdir).
        // Önizleme katmanı açıkken Boşluk onu kapatır (aç/kapa).
        if !ctrl
            && !shift
            && matches!(self.dialog, Dialog::None)
            && self.tabs[self.active].lists_files()
        {
            ctx.input(|i| {
                if i.key_pressed(Key::Space) {
                    if self.quick.is_some() {
                        self.quick = None;
                    } else {
                        actions.push(Action::Peek);
                    }
                }
            });
        }

        // Yazarak atla: ada göre ilk eşleşmeye git (aynı harfe tekrar basınca sıradakine)
        let text_typed: String = text_typed.chars().filter(|c| !c.is_control()).collect();
        if !text_typed.is_empty() && text_typed != " " {
            if self.type_time.elapsed() > Duration::from_millis(900) {
                self.type_buf.clear();
            }
            self.type_time = Instant::now();
            self.type_buf.push_str(&text_typed.to_lowercase());
            let buf = self.type_buf.clone();
            let t = self.tab();
            let start = t.cursor_row().unwrap_or(0);
            let n = t.view.len();
            let first = buf.chars().next().unwrap();
            let single_repeat = buf.chars().all(|c| c == first);
            let (needle, from) = if single_repeat {
                (first.to_string(), start + 1)
            } else {
                (buf, start)
            };
            if let Some(row) = (0..n)
                .map(|k| (from + k) % n)
                .find(|&r| t.entries[t.view[r]].name_lower.starts_with(&needle))
            {
                let idx = t.view[row];
                t.select_only(idx);
                t.scroll_to_cursor = true;
            }
        }
    }


}
