//! Deferred application command dispatch (`Action` -> effects).

use crate::app::*;

impl App {
    pub(crate) fn apply(&mut self, action: Action) {
        if crate::logging::enabled(crate::logging::Level::Debug) {
            crate::log_debug!("action: {action:?}");
        }
        let ctx = self.ctx.clone();
        let busy_here = {
            let t = &self.tabs[self.active];
            t.is_home() || t.search.is_some()
        };
        match action {
            Action::Navigate(p) => {
                self.address_edit = None;
                self.renaming = None;
                self.images.drop_pending();
                if crate::tab::is_virtual(&p) || p.is_dir() {
                    if p.as_os_str() == crate::tab::GALLERY {
                        self.view_level = 3;
                    }
                    self.tab().navigate(p, true, &ctx);
                } else if p.is_file() {
                    let _ = open::that_detached(&p);
                } else {
                    self.toast(
                        crate::i18n::tf(
                            "Windows \"{}\" öğesini bulamıyor. Adı doğru yazdığınızdan emin olun.",
                            &[&p.display()],
                        ),
                        true,
                    );
                }
            }
            Action::OpenEntry(p, is_dir) => {
                if is_dir {
                    self.renaming = None;
                    self.images.drop_pending();
                    self.tab().navigate(p, true, &ctx);
                } else if let Err(e) = open::that_detached(&p) {
                    self.toast(crate::i18n::tf("Açılamadı: {}", &[&e]), true);
                }
            }
            Action::OpenSelected => {
                let sel: Vec<(PathBuf, bool)> = self
                    .tab()
                    .selected_entries()
                    .iter()
                    .map(|e| (e.path.clone(), e.is_dir))
                    .collect();
                if let [(p, true)] = sel.as_slice() {
                    self.apply(Action::OpenEntry(p.clone(), true));
                } else {
                    for (p, is_dir) in sel.into_iter().take(32) {
                        if is_dir {
                            self.tabs.push(Tab::new(p, &ctx));
                        } else {
                            let _ = open::that_detached(&p);
                        }
                    }
                }
            }
            Action::Up => {
                self.renaming = None;
                self.tab().go_up(&ctx);
            }
            Action::Back => self.tab().go_back(&ctx),
            Action::Forward => self.tab().go_forward(&ctx),
            Action::Refresh => {
                self.subdirs.clear();
                let t = self.tab();
                if t.search.is_none() {
                    t.refresh_free_space(&ctx);
                    t.load(false, &ctx);
                }
                self.refresh_drives();
            }
            Action::NewTab(p) => {
                self.tabs.push(Tab::new(p, &ctx));
                self.active = self.tabs.len() - 1;
            }
            Action::NewWindow => {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe)
                        .arg(&self.tabs[self.active].path)
                        .spawn();
                }
            }
            Action::CloseTab(i) => {
                if self.tabs.len() > 1 {
                    self.tabs[i].cancel_search();
                    self.tabs.remove(i);
                    if self.active >= self.tabs.len() || self.active > i {
                        self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
                    }
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Action::Copy | Action::Cut => {
                let cut = matches!(action, Action::Cut);
                let paths = self.tab().selected_paths();
                if paths.is_empty() {
                    return;
                }
                win::clipboard_set_files(&paths, cut);
                #[cfg(not(windows))]
                self.ctx.copy_text(win::files_as_text(&paths));
                let n = paths.len();
                self.clipboard = Some((paths, cut));
                self.toast(
                    crate::i18n::tf(
                        "{} öğe {} — yapıştırmak için Ctrl+V",
                        &[
                            &n,
                            &if cut {
                                crate::i18n::t("kesildi")
                            } else {
                                crate::i18n::t("kopyalandı")
                            },
                        ],
                    ),
                    false,
                );
            }
            Action::Paste => {
                if busy_here {
                    return;
                }
                let dest = self.tab().path.clone();
                self.apply(Action::PasteInto(dest));
            }
            Action::PickDest { paths, cut } => {
                if !paths.is_empty() {
                    let start = self.tab().path.clone();
                    self.renaming = None;
                    if let Some(dest) = shell::pick_folder(self.hwnd.unwrap_or(0), Some(&start)) {
                        self.start_transfer(paths, dest, cut);
                    }
                }
            }
            Action::PasteInto(dest) => {
                let (files, cut) = match (win::clipboard_get_files(), &self.clipboard) {
                    (Some((os, os_cut)), Some((mine, my_cut))) if &os == mine => {
                        (os, *my_cut || os_cut)
                    }
                    (Some((os, os_cut)), _) => (os, os_cut),
                    (None, Some((mine, my_cut))) if !cfg!(windows) => (mine.clone(), *my_cut),
                    (None, _) => {
                        self.toast(crate::i18n::t("Panoda yapıştırılacak dosya yok"), false);
                        return;
                    }
                };
                self.start_transfer(files, dest, cut);
                if cut {
                    self.clipboard = None;
                }
            }
            Action::DropPaths {
                paths,
                target,
                ctrl,
                shift,
            } => {
                let paths: Vec<PathBuf> = paths
                    .into_iter()
                    .filter(|p| {
                        p.parent() != Some(target.as_path())
                            && *p != target
                            && !target.starts_with(p)
                    })
                    .collect();
                if paths.is_empty() || target.as_os_str().is_empty() {
                    return;
                }
                // Explorer kuralı: aynı sürücüde taşı, farklı sürücüde kopyala; Ctrl kopyala, Shift taşı
                let cut = if ctrl {
                    false
                } else if shift {
                    true
                } else {
                    same_volume(&paths[0], &target)
                };
                self.start_transfer(paths, target, cut);
            }
            Action::Delete { permanent } => {
                if self.tab().is_home() {
                    return;
                }
                let paths = self.tab().selected_paths();
                if paths.is_empty() {
                    return;
                }
                if permanent {
                    self.dialog = Dialog::ConfirmDelete { paths };
                } else {
                    self.push_job(fsutil::spawn_delete(paths, false, ctx), true);
                }
            }
            Action::Rename => {
                if let Some(e) = self.tab().selected_entries().first() {
                    self.renaming = Some(Renaming {
                        path: e.path.clone(),
                        text: e.name.clone(),
                        first: true,
                    });
                }
            }
            Action::NewFolder => self.create_new(0),
            Action::New(i) => self.create_new(i),
            Action::SelectAll => {
                let t = self.tab();
                t.selection = t.view.iter().copied().collect();
            }
            Action::SelectNone => self.tab().selection.clear(),
            Action::InvertSelection => {
                let t = self.tab();
                t.selection = t
                    .view
                    .iter()
                    .copied()
                    .filter(|i| !t.selection.contains(i))
                    .collect();
            }
            Action::CopyPath => {
                let paths = self.tab().selected_paths();
                let text = if paths.is_empty() {
                    self.tab().path.to_string_lossy().into_owned()
                } else {
                    paths
                        .iter()
                        .map(|p| format!("\"{}\"", p.display()))
                        .collect::<Vec<_>>()
                        .join("\r\n")
                };
                ctx.copy_text(text);
                self.toast(crate::i18n::t("Yol panoya kopyalandı"), false);
            }
            Action::Terminal(p) => {
                win::open_terminal(&p);
            }
            Action::RunTerminal { name, args, dir } => {
                if !win::run_terminal(&name, &args, &dir) {
                    self.toast(crate::i18n::tf("{} başlatılamadı", &[&name]), true);
                }
            }
            // Windows'un kendi penceresi: Güvenlik, Uyumluluk, Önceki Sürümler gibi sekmeler orada
            #[cfg(windows)]
            Action::Properties(p) => win::show_properties(&p),
            #[cfg(not(windows))]
            Action::Properties(p) => {
                // Seçili öğelerden biri için istendiyse hepsinin toplamı gösterilir
                let mut paths = self.tab().selected_paths();
                if !paths.contains(&p) {
                    paths = vec![p];
                }
                let entry = self
                    .tab()
                    .entries
                    .iter()
                    .find(|e| paths.len() == 1 && e.path == paths[0])
                    .cloned();
                let tn = match entry {
                    Some(e) => type_name_cached(&mut self.type_names, &e),
                    None => crate::i18n::t(if paths.first().is_some_and(|p| p.is_dir()) {
                        "Dosya klasörü"
                    } else {
                        "Dosya"
                    })
                    .into(),
                };
                match crate::properties::Properties::new(paths, tn, &ctx) {
                    Some(pr) => self.dialog = Dialog::Properties(Box::new(pr)),
                    None => self.toast(crate::i18n::t("Özellikler gösterilemedi"), true),
                }
            }
            Action::OpenWith(p) => win::open_with(&p),
            Action::TogglePalette => self.toggle_palette(),
            Action::ClipboardPaths { paths, cut } => {
                if !paths.is_empty() {
                    win::clipboard_set_files(&paths, cut);
                    #[cfg(not(windows))]
                    self.ctx.copy_text(win::files_as_text(&paths));
                    let n = paths.len();
                    self.clipboard = Some((paths.clone(), cut));
                    self.toast(
                        crate::i18n::tf(
                            "{} {} - yapistirmak icin Ctrl+V",
                            &[
                                &n,
                                &if cut {
                                    crate::i18n::t("kesildi")
                                } else {
                                    crate::i18n::t("kopyalandi")
                                },
                            ],
                        ),
                        false,
                    );
                }
            }
            Action::DeletePaths { paths, permanent } => {
                if self.tab().is_home() {
                    return;
                }
                if paths.is_empty() {
                    return;
                }
                if permanent {
                    self.dialog = Dialog::ConfirmDelete { paths };
                } else {
                    self.push_job(fsutil::spawn_delete(paths, false, ctx), true);
                }
            }
            Action::RenamePath(p) => {
                self.renaming = Some(Renaming {
                    path: p.clone(),
                    text: p
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    first: true,
                });
            }
            Action::CopyPathOf(paths) => {
                let text = if paths.is_empty() {
                    self.tab().path.to_string_lossy().into_owned()
                } else {
                    paths
                        .iter()
                        .map(|p| format!("\"{}\"", p.display()))
                        .collect::<Vec<_>>()
                        .join("\r\n")
                };
                ctx.copy_text(text);
                self.toast(crate::i18n::t("Yol panoya kopyalandi"), false);
            }
            Action::RevealPath(p) => {
                let parent = p.parent().map(|x| x.to_path_buf()).unwrap_or(p.clone());
                let t = self.tab();
                t.navigate(parent, true, &ctx);
                t.select_after_load = Some(p);
            }
            Action::ShellMenu {
                extended,
                background,
            } => {
                // Windows'un gerçek menüsü; açılamazsa uygulama içi tam menüye düşülür.
                let target = if background {
                    MenuTarget::Background {
                        folder: self.tab().path.clone(),
                        in_search: self.tab().search.is_some(),
                    }
                } else {
                    self.menu_target_here()
                };
                if !self.show_native_menu(&ctx, &target, extended) {
                    let pos = ctx.input(|i| i.pointer.latest_pos()).unwrap_or_default();
                    self.open_context_menu(&ctx, target, pos, true);
                }
            }
            Action::OpenMenu { target, pos, full } => {
                self.open_context_menu(&ctx, target, pos, full)
            }
            Action::BatchRename => {
                let mut items = self.tab().selected_paths();
                items.sort_by_key(|p| {
                    p.file_name()
                        .map(|n| n.to_string_lossy().to_lowercase())
                        .unwrap_or_default()
                });
                match items.len() {
                    0 => self.toast(crate::i18n::t("Önce öğe seçin"), false),
                    1 => self.apply(Action::Rename),
                    _ => {
                        self.dialog = Dialog::BatchRename {
                            items,
                            pattern: "{name} ({n})".to_string(),
                            start: 1,
                        }
                    }
                }
            }
            Action::CalcSize => {
                let mut dirs: Vec<PathBuf> = self
                    .tab()
                    .selected_entries()
                    .iter()
                    .filter(|e| e.is_dir)
                    .map(|e| e.path.clone())
                    .collect();
                if dirs.is_empty() {
                    let t = self.tab();
                    dirs = t
                        .view
                        .iter()
                        .map(|&i| &t.entries[i])
                        .filter(|e| e.is_dir)
                        .map(|e| e.path.clone())
                        .collect();
                }
                if !dirs.is_empty() {
                    let sizes = self.dir_sizes.clone();
                    self.push_job(fsutil::spawn_sizes(dirs, sizes, ctx), false);
                }
            }
            Action::AddBookmark(p) => {
                if !p.as_os_str().is_empty() && !self.bookmarks.contains(&p) {
                    self.bookmarks.push(p);
                    self.save_config();
                    self.toast(crate::i18n::t("Hızlı erişime sabitlendi"), false);
                }
            }
            Action::RemoveBookmark(p) => {
                self.bookmarks.retain(|b| b != &p);
                self.save_config();
            }
            Action::StartSearch => {
                self.renaming = None;
                let scope = self.tabs[self.active].scope;
                if scope == SearchScope::Folder {
                    // Yalnızca bu klasör: arka plan motoruna gerek yok, filtre bellekte.
                    self.tabs[self.active].view_dirty = true;
                    return;
                }
                let roots = if scope == SearchScope::ThisPc || self.tab().is_pc() {
                    self.drives
                        .lock()
                        .unwrap()
                        .iter()
                        .map(|d| d.root.clone())
                        .collect()
                } else if self.tab().is_gallery() {
                    // Galeri sanal bir konum; arama Pictures ağacında yapılır
                    dirs::picture_dir().into_iter().collect()
                } else {
                    vec![self.tab().path.clone()]
                };
                self.tabs[self.active].start_search(roots, &ctx);
            }
            Action::ExitSearch => self.tab().exit_search(&ctx),
            Action::SetSearchScope(s) => {
                let running = self.tabs[self.active].search.is_some();
                self.tabs[self.active].scope = s;
                self.tabs[self.active].view_dirty = true;
                if running {
                    if s == SearchScope::Folder {
                        // Sonuç listesinden klasöre dön; sorgu metni kutuda kalır
                        self.tabs[self.active].cancel_search();
                        self.tabs[self.active].load(true, &ctx);
                    } else {
                        let roots = self.search_roots(s);
                        self.tabs[self.active].start_search(roots, &ctx);
                    }
                }
            }
            Action::RemoveChip(i) => {
                let t = self.tab();
                let q = Query::parse(&t.filter);
                if i < q.chips.len() {
                    t.filter = q.without_chip(i);
                    t.view_dirty = true;
                }
            }
            Action::Sort(k) => {
                if self.sort == k {
                    self.asc = !self.asc;
                } else {
                    self.sort = k;
                    self.asc = k == SortKey::Name || k == SortKey::Type;
                }
                self.remember_view();
                self.mark_views_dirty();
            }
            Action::SetView(l) => {
                self.view_level = l.min(VIEW_LEVELS.len() - 1);
                self.tab().scroll_to_cursor = true;
                self.remember_view();
            }
            Action::SetColumn(kind, on) => self.set_column(kind, on),
            Action::SetColumnsScope(scope) => self.set_columns_scope(scope),
            Action::ToggleHidden => {
                self.show_hidden = !self.show_hidden;
                self.subdirs.clear();
                self.remember_view();
                self.mark_views_dirty();
            }
            Action::ToggleExt => {
                self.show_ext = !self.show_ext;
                self.remember_view();
            }
            Action::ToggleRememberViews => {
                self.remember_views = !self.remember_views;
                if self.remember_views {
                    self.remember_view();
                }
                self.save_config();
            }
            Action::ForgetFolderView => self.forget_folder_view(),
            Action::PickBackground => {
                let path = self.tabs[self.active].path.clone();
                let start = path.is_dir().then_some(path);
                if let Some(p) = shell::pick_file(
                    self.hwnd.unwrap_or(0),
                    start.as_deref(),
                    crate::i18n::t("Resim dosyaları"),
                    "*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.webp",
                ) {
                    self.set_background(Some(p));
                }
            }
            Action::ClearBackground => self.set_background(None),
            Action::ToggleHighlight => {
                self.highlight = !self.highlight;
                self.save_config();
            }
            Action::SetQuickLook(v) => {
                self.quick_look = v;
                self.save_config();
            }
            Action::ToggleSplit => {
                if self.split {
                    // Odak ikinci bölmedeyse sekmeleri ana bölmeye taşınır (bkz.
                    // `merge_split_panes`); ters sıra uygulamayı çökertirdi.
                    let (tabs, active) = merge_split_panes(
                        std::mem::take(&mut self.tabs),
                        self.active,
                        std::mem::take(&mut self.pane2),
                        self.pane2_active,
                        self.focus,
                    );
                    self.tabs = tabs;
                    self.active = active;
                    self.focus = 0;
                    self.left_tabs = true;
                    self.pane2.clear();
                    self.pane2_active = 0;
                    self.split = false;
                } else {
                    let path = self.tabs[self.active].path.clone();
                    self.pane2 = vec![Tab::new_lazy(path)];
                    self.pane2_active = 0;
                    self.focus = 0;
                    self.left_tabs = true;
                    self.split = true;
                }
            }
            Action::ToggleDefaultFm => {
                let target = !self.default_fm.unwrap_or_else(win::is_default_file_manager);
                let before =
                    win::set_default_file_manager(target, self.previous_folder_app.as_deref());
                self.previous_folder_app = before;
                self.default_fm = Some(win::is_default_file_manager());
            }
            Action::ToggleBackground => {
                self.background = !self.background;
                // Arka plan bekleme kapanırsa otomatik başlatma da anlamsızlaşır
                if !self.background && self.autostart {
                    win::set_autostart(false);
                    self.autostart = win::autostart();
                }
            }
            Action::ToggleAutostart => {
                win::set_autostart(!self.autostart);
                self.autostart = win::autostart();
            }
            Action::ToggleAutoUpdate => {
                let on = !self.auto_update.load(Relaxed);
                self.auto_update.store(on, Relaxed);
                // Açılınca beklemeden denetle/kur; kullanıcı bir saat beklemesin.
                if on {
                    let _ = self.update_wake.send(());
                }
            }
            Action::SetTheme(v) => {
                if self.theme != v {
                    self.theme = v;
                    self.accent = theme_accent(v);
                    apply_theme(&ctx, self.accent, v);
                }
            }
            Action::SetLanguage(v) => {
                if self.lang != v {
                    self.lang = v;
                    apply_lang(v);
                    // Dile bağlı önbellekler: bilinen klasör adları, sürücü etiketleri, tür adları
                    self.known = known_folders();
                    self.type_names.clear();
                    self.refresh_drives();
                    self.mark_views_dirty();
                }
            }
            Action::Undo => self.do_undo(),
            Action::Peek => match self.quick_look {
                2 => {}
                1 => {
                    let Some(entry) = self.tab().selected_entries().into_iter().next() else {
                        return;
                    };
                    if !win::peek_file(&entry.path) {
                        self.toast(
                            crate::i18n::t("Peek açılamadı - PowerToys kurulu mu?"),
                            true,
                        );
                    }
                }
                _ => self.open_quick_look(),
            },
        }
    }
}
