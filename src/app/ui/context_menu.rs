//! Modern and native context menus.

use crate::app::*;

impl App {
    /// Etkin sekmenin seçimine göre menü hedefi: seçili öğeler ya da klasörün boş alanı.
    pub(crate) fn menu_target_here(&mut self) -> MenuTarget {
        let t = self.tab();
        let in_search = t.search.is_some();
        let mut paths = t.selected_paths();
        if paths.is_empty() && !t.is_home() {
            paths = vec![t.path.clone()];
        }
        let primary = paths.first().cloned();
        match primary {
            Some(primary) => {
                let is_dir = primary.is_dir();
                MenuTarget::Items {
                    paths,
                    is_dir,
                    in_search,
                    primary,
                }
            }
            None => MenuTarget::Background {
                folder: t.path.clone(),
                in_search,
            },
        }
    }

    /// Windows'un gerçek kabuk menüsünü imleçte açar. Menü hiç görünmediyse
    /// `false` döner; çağıran uygulama içi menüye düşer. `TrackPopupMenuEx`
    /// sahibi pencere ön planda değilken anında kapanabildiği için bu gerekli.
    pub(crate) fn show_native_menu(
        &mut self,
        ctx: &egui::Context,
        target: &MenuTarget,
        extended: bool,
    ) -> bool {
        let Some(hwnd) = self.hwnd else {
            return false;
        };
        let (paths, background) = match target {
            MenuTarget::Items { paths, .. } => {
                let mut paths = paths.clone();
                if paths.is_empty() && !self.tab().is_home() {
                    paths = vec![self.tab().path.clone()];
                }
                (paths, None)
            }
            MenuTarget::Background { folder, .. } => (vec![], Some(folder.clone())),
        };
        let started = Instant::now();
        let res = if let Some(folder) = background {
            shell::background_context_menu(hwnd, &folder, extended)
        } else {
            shell::context_menu(hwnd, &paths, extended)
        };
        let failed = matches!(&res, MenuResult::None);
        if let MenuResult::Rename = res {
            self.apply(Action::Rename);
        }
        // Menü kendi mesaj döngüsünü çalıştırdı; egui'deki basılı fare durumunu sıfırla.
        self.inject_release = ctx.input(|i| i.pointer.latest_pos());
        ctx.request_repaint();
        // Birkaç milisaniyede dönen menü hiç görünmemiştir (sahip ön planda
        // değil, bekleyen fare bırakması). O durumda uygulama içi menü açılır.
        !(failed && started.elapsed() < Duration::from_millis(150))
    }

    /// Modern (Windows 11 tarzı) sağ tık menüsünü kurar: uygulama komutları + gerçek
    /// kabuk komutları (terminal, arşiv, birlikte aç…) + "Daha fazla seçenek".
    /// `full` true ise kabuk menüsünün tamamı (filtresiz) ve "Daha fazla seçenek"
    /// satırı olmadan çizilir.
    pub(crate) fn open_context_menu(
        &mut self,
        ctx: &egui::Context,
        target: MenuTarget,
        pos: Pos2,
        full: bool,
    ) {
        let mut m = Menu::new(pos);
        let mut acts: Vec<Action> = Vec::new();
        let mut shell_paths: Vec<PathBuf> = Vec::new();
        match target.clone() {
            MenuTarget::Items {
                paths,
                is_dir,
                in_search,
                primary,
            } => {
                shell_paths = paths;
                let open_icon = if is_dir { g::FOLDER } else { g::DOCUMENT };
                app_node(
                    &mut acts,
                    &mut m,
                    "Aç",
                    open_icon,
                    Action::OpenSelected,
                    |n| n.shortcut("Enter"),
                );
                if is_dir {
                    app_node(
                        &mut acts,
                        &mut m,
                        "Yeni sekmede aç",
                        g::NEW_TAB,
                        Action::NewTab(primary.clone()),
                        |n| n,
                    );
                    app_node(
                        &mut acts,
                        &mut m,
                        "Terminalde aç",
                        g::TERMINAL,
                        Action::Terminal(primary.clone()),
                        |n| n,
                    );
                } else {
                    app_node(
                        &mut acts,
                        &mut m,
                        "Birlikte aç…",
                        g::OPEN_WITH,
                        Action::OpenWith(primary.clone()),
                        |n| n,
                    );
                }
                if in_search {
                    if let Some(parent) = primary.parent() {
                        app_node(
                            &mut acts,
                            &mut m,
                            "Dosya konumunu aç",
                            g::SHOW,
                            Action::NewTab(parent.to_path_buf()),
                            |n| n,
                        );
                    }
                }
                if is_dir {
                    app_node(
                        &mut acts,
                        &mut m,
                        "Boyutu hesapla",
                        g::CALC_SIZE,
                        Action::CalcSize,
                        |n| n.sep_before(),
                    );
                    app_node(
                        &mut acts,
                        &mut m,
                        "Hızlı erişime sabitle",
                        g::PIN,
                        Action::AddBookmark(primary.clone()),
                        |n| n,
                    );
                }
                let sel_paths = self.tabs[self.active].selected_paths();
                let sel_count = sel_paths.len();
                app_node(
                    &mut acts,
                    &mut m,
                    "Şuraya kopyala…",
                    g::COPY,
                    Action::PickDest {
                        paths: sel_paths.clone(),
                        cut: false,
                    },
                    |n| n.sep_before(),
                );
                app_node(
                    &mut acts,
                    &mut m,
                    "Şuraya taşı…",
                    g::CUT,
                    Action::PickDest {
                        paths: sel_paths,
                        cut: true,
                    },
                    |n| n,
                );
                // Toplu yeniden adlandırma yalnızca iki ve daha fazla öğede anlamlı
                app_node(
                    &mut acts,
                    &mut m,
                    "Toplu yeniden adlandır…",
                    g::RENAME,
                    Action::BatchRename,
                    move |n| {
                        let n = n.sep_before();
                        if sel_count >= 2 {
                            n
                        } else {
                            n.disabled()
                        }
                    },
                );
                m.quick = vec![
                    quick(&mut acts, Action::Cut, g::CUT, "Kes (Ctrl+X)", true),
                    quick(&mut acts, Action::Copy, g::COPY, "Kopyala (Ctrl+C)", true),
                    quick(
                        &mut acts,
                        Action::Rename,
                        g::RENAME,
                        "Yeniden adlandır (F2)",
                        true,
                    ),
                    quick(
                        &mut acts,
                        Action::Delete { permanent: false },
                        g::DELETE,
                        "Sil                               Del",
                        true,
                    ),
                ];
            }
            MenuTarget::Background { folder, in_search } => {
                let mut view = Node::new(crate::i18n::t("Görünüm")).with_icon(g::VIEW);
                for (i, (_, n)) in VIEW_LEVELS.iter().enumerate() {
                    let id = acts.len() as u32;
                    acts.push(Action::SetView(i));
                    view.children.push(
                        Node::new(crate::i18n::t(n))
                            .with_cmd(Cmd::App(id))
                            .checked(i == self.view_level),
                    );
                }
                m.nodes.push(view);
                let cur_sort = self.sort;
                let mut sort = Node::new(crate::i18n::t("Sırala")).with_icon(g::SORT);
                for (k, n) in [
                    (SortKey::Name, crate::i18n::t("Ad")),
                    (SortKey::Modified, crate::i18n::t("Değiştirme tarihi")),
                    (SortKey::Type, crate::i18n::t("Tür")),
                    (SortKey::Size, crate::i18n::t("Boyut")),
                ] {
                    let id = acts.len() as u32;
                    acts.push(Action::Sort(k));
                    sort.children
                        .push(Node::new(n).with_cmd(Cmd::App(id)).checked(cur_sort == k));
                }
                m.nodes.push(sort);
                app_node(
                    &mut acts,
                    &mut m,
                    "Yenile (F5)",
                    g::REFRESH,
                    Action::Refresh,
                    |n| n,
                );
                if !in_search {
                    let has_clip = self.clipboard.is_some();
                    app_node(
                        &mut acts,
                        &mut m,
                        "Yapıştır (Ctrl+V)",
                        g::PASTE,
                        Action::Paste,
                        move |n| {
                            let n = n.sep_before();
                            if has_clip {
                                n
                            } else {
                                n.disabled()
                            }
                        },
                    );
                    if !self.undo.is_empty() {
                        app_node(
                            &mut acts,
                            &mut m,
                            "Geri al                   Ctrl+Z",
                            g::UNDO,
                            Action::Undo,
                            |n| n,
                        );
                    }
                    let mut new = Node::new(crate::i18n::t("Yeni"))
                        .with_icon(g::ADD)
                        .sep_before();
                    for (i, k) in newfile::KINDS.iter().enumerate() {
                        let id = acts.len() as u32;
                        acts.push(Action::New(i));
                        let mut row = Node::new(crate::i18n::t(k.label_key))
                            .with_colored_icon(k.emoji, k.tint)
                            .with_cmd(Cmd::App(id));
                        if i == 0 {
                            row = row.shortcut("Ctrl+Shift+N");
                        }
                        new.children.push(row);
                    }
                    m.nodes.push(new);
                    app_node(
                        &mut acts,
                        &mut m,
                        "Terminalde aç",
                        g::TERMINAL,
                        Action::Terminal(folder.clone()),
                        |n| n,
                    );
                }
            }
        }
        let mut has_more_options = false;
        if cfg!(windows) {
            // Galeri sanal bir görünüm: kabuk menüsünü önden okumak ağır uzantılar
            // yüzünden arayüzü dondurabiliyor. Kabuk seçenekleri "Daha fazla
            // seçenek göster" / Shift+F10 ile isteğe bağlı açılır.
            let gallery = self.tab().is_gallery();
            if gallery {
                has_more_options = !full;
            } else if !shell_paths.is_empty() {
                // Kabuk komutları (arşiv, üçüncü taraf, birlikte aç…) uygulama komutlarından sonra
                has_more_options = self.push_shell_nodes(ctx, &mut m, &shell_paths, None, full);
            } else if let MenuTarget::Background { folder, .. } = &target {
                // Boş alanda kabuk satırları egui menüsüne gömülmez; klasik menüde
                // ek seçenek varsa "Daha fazla seçenek göster" sunulur.
                if let Some(hwnd) = self.hwnd {
                    has_more_options =
                        crate::shell::ShellMenu::build(hwnd, &[], Some(folder.as_path()), false)
                            .is_some_and(|sm| !sm.is_empty());
                }
            }
        }
        if let MenuTarget::Items { primary, .. } = &target {
            app_node(
                &mut acts,
                &mut m,
                "Yol olarak kopyala   Ctrl+Shift+C",
                g::COPY_PATH,
                Action::CopyPath,
                |n| n.sep_before(),
            );
            app_node(
                &mut acts,
                &mut m,
                "Özellikler",
                g::PROPERTIES,
                Action::Properties(primary.clone()),
                |n| n.shortcut("Alt+Enter"),
            );
        }
        if cfg!(windows) && !full && has_more_options {
            // Son satır: Explorer'ın klasik menüsünü açar
            let (label, _) = menu::parts("Daha fazla seçenek göster  Shift+F10");
            m.nodes.push(
                Node::new(label)
                    .with_icon(g::MORE)
                    .with_cmd(Cmd::More)
                    .sep_before(),
            );
        }
        self.menu = Some(MenuState {
            menu: m,
            actions: acts,
            target,
        });
    }

    /// Komut çubuğu Görünüm düğmesinin menüsü: Explorer düzeninde satırlar, çizilmiş
    /// şema ikonları ve Göster/Tema/Dil alt menüleri. Komutlar `acts` içinde
    /// Cmd::App kimliğiyle saklanır; menü kapanınca apply ile yürütülür.
    pub(crate) fn build_view_menu(&self, pos: Pos2, acts: &mut Vec<Action>) -> Menu {
        let mut m = Menu::new(pos);
        // (görünüm düzeyi, şema ikonu, kısayol) — Explorer sırası
        for (lvl, mock, sc) in [
            (4usize, 0usize, "Ctrl+Shift+1"),
            (3, 1, "Ctrl+Shift+2"),
            (2, 2, "Ctrl+Shift+3"),
            (1, 3, "Ctrl+Shift+4"),
            (0, 5, "Ctrl+Shift+6"),
        ] {
            let (_, n) = VIEW_LEVELS[lvl];
            let id = acts.len() as u32;
            acts.push(Action::SetView(lvl));
            m.nodes.push(
                Node::new(crate::i18n::t(n))
                    .with_mock(mock)
                    .with_cmd(Cmd::App(id))
                    .shortcut(sc)
                    .checked(self.view_level == lvl),
            );
        }
        // Göster alt menüsü: gizlilik ve uygulama ayarları
        let mut show = Node::new(crate::i18n::t("Göster"));
        let (label, sc) = menu::parts("Gizli öğeler (Ctrl+H)");
        let id = acts.len() as u32;
        acts.push(Action::ToggleHidden);
        let mut row = Node::new(label).with_cmd(Cmd::App(id));
        if let Some(s) = sc {
            row = row.shortcut(&s);
        }
        row.checked = self.show_hidden;
        show.children.push(row);
        let id = acts.len() as u32;
        acts.push(Action::ToggleExt);
        show.children.push(
            Node::new(crate::i18n::t("Dosya adı uzantıları"))
                .with_cmd(Cmd::App(id))
                .checked(self.show_ext),
        );
        let id = acts.len() as u32;
        acts.push(Action::ToggleRememberViews);
        let mut row = Node::new(crate::i18n::t("Her klasörün görünümünü hatırla"))
            .with_cmd(Cmd::App(id))
            .checked(self.remember_views);
        row.sep = true;
        show.children.push(row);
        let id = acts.len() as u32;
        acts.push(Action::ForgetFolderView);
        let mut row = Node::new(crate::i18n::t("Klasör görünümünü sıfırla")).with_cmd(Cmd::App(id));
        row.enabled = !crate::tab::is_virtual(&self.tabs[self.active].path);
        show.children.push(row);
        let id = acts.len() as u32;
        acts.push(Action::ToggleHighlight);
        show.children.push(
            Node::new(crate::i18n::t("Kod vurgulama"))
                .with_cmd(Cmd::App(id))
                .checked(self.highlight),
        );
        let id = acts.len() as u32;
        acts.push(Action::ToggleSplit);
        show.children.push(
            Node::new(crate::i18n::t("Bölünmüş görünüm"))
                .with_cmd(Cmd::App(id))
                .checked(self.split),
        );
        for (i, (v, label)) in [
            (0u8, "Yerleşik Hızlı Önizleme"),
            (1, "PowerToys Peek"),
            (2, "Kapalı"),
        ]
        .into_iter()
        .enumerate()
        {
            let id = acts.len() as u32;
            acts.push(Action::SetQuickLook(v));
            let mut node = Node::new(crate::i18n::t(label))
                .with_cmd(Cmd::App(id))
                .checked(self.quick_look == v);
            if i == 0 {
                node = node.sep_before();
            }
            show.children.push(node);
        }
        let id = acts.len() as u32;
        acts.push(Action::ToggleDefaultFm);
        let mut row = Node::new(crate::i18n::t("Varsayılan dosya gezgini olarak kullan"))
            .with_cmd(Cmd::App(id));
        row.checked = self.default_fm.unwrap_or_else(win::is_default_file_manager);
        row.sep = true;
        show.children.push(row);
        if cfg!(windows) {
            let id = acts.len() as u32;
            acts.push(Action::ToggleBackground);
            show.children.push(
                Node::new(crate::i18n::t("Anında açılış için arka planda bekle"))
                    .with_cmd(Cmd::App(id))
                    .checked(self.background),
            );
            let id = acts.len() as u32;
            acts.push(Action::ToggleAutostart);
            let mut row = Node::new(crate::i18n::t("Oturum açılınca arka planda başlat"))
                .with_cmd(Cmd::App(id));
            row.checked = self.autostart;
            row.enabled = self.background;
            show.children.push(row);
        }
        if crate::update::enabled() {
            let id = acts.len() as u32;
            acts.push(Action::ToggleAutoUpdate);
            let mut row =
                Node::new(crate::i18n::t("Güncellemeleri otomatik yükle")).with_cmd(Cmd::App(id));
            row.checked = self.auto_update.load(Relaxed);
            show.children.push(row);
        }
        m.nodes.push(show);
        // Sütunlar alt menüsü: Ad her zaman açık; diğerleri seçilebilir.
        let mut cols = Node::new(crate::i18n::t("Sütunlar"));
        cols.children.push(
            Node::new(crate::i18n::t("Ad"))
                .checked(true)
                .disabled(),
        );
        for (kind, label, on) in [
            (ColumnKind::Modified, "Değiştirme tarihi", self.columns.modified),
            (ColumnKind::Kind, "Tür", self.columns.kind),
            (ColumnKind::Size, "Boyut", self.columns.size),
        ] {
            let id = acts.len() as u32;
            acts.push(Action::SetColumn(kind, !on));
            cols.children.push(
                Node::new(crate::i18n::t(label))
                    .with_cmd(Cmd::App(id))
                    .checked(on),
            );
        }
        // Kapsam: genel ya da klasör başına.
        let id = acts.len() as u32;
        acts.push(Action::SetColumnsScope(0));
        cols.children.push(
            Node::new(crate::i18n::t("Tüm klasörlerde geçerli"))
                .with_cmd(Cmd::App(id))
                .checked(self.columns_scope == 0)
                .sep_before(),
        );
        let id = acts.len() as u32;
        acts.push(Action::SetColumnsScope(1));
        cols.children.push(
            Node::new(crate::i18n::t("Yalnızca bu klasörde"))
                .with_cmd(Cmd::App(id))
                .checked(self.columns_scope == 1),
        );
        m.nodes.push(cols);
        // Arka plan alt menüsü: akrilik (varsayılan) ya da seçilen resim
        let mut bg = Node::new(crate::i18n::t("Arka plan"));
        let id = acts.len() as u32;
        acts.push(Action::ClearBackground);
        bg.children.push(
            Node::new(crate::i18n::t("Akrilik (varsayılan)"))
                .with_cmd(Cmd::App(id))
                .checked(self.wallpaper_path.is_none()),
        );
        let id = acts.len() as u32;
        acts.push(Action::PickBackground);
        bg.children
            .push(Node::new(crate::i18n::t("Arka plan resmi seç…")).with_cmd(Cmd::App(id)));
        let id = acts.len() as u32;
        acts.push(Action::ClearBackground);
        let mut row = Node::new(crate::i18n::t("Arka planı kaldır")).with_cmd(Cmd::App(id));
        row.enabled = self.wallpaper_path.is_some();
        bg.children.push(row);
        m.nodes.push(bg);
        // Tema alt menüsü: Sistem/Açık/Koyu + renk şemaları (radyo noktalı)
        let mut theme = Node::new(crate::i18n::t("Tema")).sep_before();
        for (v, key) in [(0u8, "Sistem"), (1, "Açık"), (2, "Koyu")] {
            let id = acts.len() as u32;
            acts.push(Action::SetTheme(v));
            theme.children.push(
                Node::new(crate::i18n::t(key))
                    .with_cmd(Cmd::App(id))
                    .checked(self.theme == v),
            );
        }
        for (i, c) in scheme::SCHEMES.iter().enumerate() {
            let v = i as u8 + scheme::FIRST;
            let id = acts.len() as u32;
            acts.push(Action::SetTheme(v));
            let mut row = Node::new(c.name).with_cmd(Cmd::App(id));
            row.checked = self.theme == v;
            row.sep = i == 0;
            theme.children.push(row);
        }
        m.nodes.push(theme);
        // Dil alt menüsü: Sistem + tanımlı diller (radyo noktalı)
        let mut lang = Node::new(crate::i18n::t("Dil"));
        let id = acts.len() as u32;
        acts.push(Action::SetLanguage(0));
        lang.children.push(
            Node::new(crate::i18n::t("Sistem"))
                .with_cmd(Cmd::App(id))
                .checked(self.lang == 0),
        );
        for (i, (_, name)) in crate::i18n::LANGS.iter().enumerate() {
            let v = i as u8 + 1;
            let id = acts.len() as u32;
            acts.push(Action::SetLanguage(v));
            lang.children.push(
                Node::new(*name)
                    .with_cmd(Cmd::App(id))
                    .checked(self.lang == v),
            );
        }
        m.nodes.push(lang);
        m
    }

    /// Gerçek kabuk menüsünü okuyup menüye ekler. `full` false ise yalnızca
    /// Windows 11'in modern menüsünde görünen satırlar alınır; true ise klasik
    /// menünün tamamı ("Daha fazla seçenek göster") listelenir.
    ///
    /// Dönen değer: `!full` modunda, gösterilenlerin dışında gizlenen kabuk
    /// seçeneği var mı (yani "Daha fazla seçenek" anlamlı mı).
    pub(crate) fn push_shell_nodes(
        &mut self,
        ctx: &egui::Context,
        m: &mut Menu,
        paths: &[PathBuf],
        background: Option<&Path>,
        full: bool,
    ) -> bool {
        let Some(hwnd) = self.hwnd else { return false };
        let Some(sm) = crate::shell::ShellMenu::build(hwnd, paths, background, false) else {
            return false;
        };
        if sm.is_empty() {
            return false;
        }
        let mut pending_sep = true;
        let mut has_more = false;
        for item in sm.items.iter() {
            if item.separator {
                pending_sep = true;
                continue;
            }
            // Klasik kabuk komutları (7-Zip, "Open with …", sürücü araçları) Windows 11'in
            // modern menüsünde görünmez; yalnızca "Daha fazla seçenek"te listelenir.
            if !full && !modern_shell_item(&item.label) {
                has_more = true;
                continue;
            }
            let mut n = menu::shell_node(item, ctx, &item.id.to_string());
            n.cmd = Some(Cmd::Shell(item.id));
            if pending_sep {
                n.sep = true;
                pending_sep = false;
            }
            m.nodes.push(n);
        }
        m.shell = Some(sm);
        !full && has_more
    }

    /// Açık menüyü çizer ve seçilen komutu çalıştırır.
    pub(crate) fn draw_context_menu(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        if !matches!(self.dialog, Dialog::None) {
            self.menu = None;
            return;
        }
        let Some(state) = self.menu.as_mut() else {
            return;
        };
        let outcome = menu::show(ctx, &mut state.menu);
        match outcome {
            None => {}
            Some(menu::Outcome::Close) => self.menu = None,
            Some(menu::Outcome::Command(Cmd::App(i))) => {
                if let Some(mut st) = self.menu.take() {
                    if (i as usize) < st.actions.len() {
                        let a = st.actions.remove(i as usize);
                        actions.push(a);
                    }
                }
            }
            Some(menu::Outcome::Command(Cmd::Shell(id))) => {
                if let Some(st) = self.menu.take() {
                    if let Some(sm) = st.menu.shell {
                        if let MenuResult::Rename = sm.invoke(id) {
                            actions.push(Action::Rename);
                        }
                        self.inject_release = ctx.input(|i| i.pointer.latest_pos());
                    }
                }
            }
            Some(menu::Outcome::Command(Cmd::More)) => {
                if let Some(st) = self.menu.take() {
                    let pos = ctx.input(|i| i.pointer.latest_pos()).unwrap_or(st.menu.pos);
                    // Önce Windows'un klasik menüsü; hiç açılmazsa aynı satırlar
                    // uygulama içi menüde (filtresiz) gösterilir.
                    if !self.show_native_menu(ctx, &st.target, false) {
                        actions.push(Action::OpenMenu {
                            target: st.target,
                            pos,
                            full: true,
                        });
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- menu helpers

/// Windows 11'in modern sağ tık menüsünde görünen kabuk komutları. Klasik menüde
/// kalanlar (arşiv araçları, "Open with …" vb.) yalnızca "Daha fazla seçenek"te çıkar.
fn modern_shell_item(label: &str) -> bool {
    const MODERN: &[&str] = &[
        "set as desktop background",
        "rotate right",
        "rotate left",
        "cast to device",
        "give access to",
        "edit",
        "compress to zip file",
        "always keep on this device",
        "free up space",
        "scan with microsoft defender",
        "add to favorites",
        "masaüstü arka planı olarak ayarla",
        "sağa döndür",
        "sola döndür",
        "cihaza yayınla",
        "erişim ver",
        "düzenle",
        "sıkıştırılmış (zip) klasör oluştur",
        "her zaman bu cihazda tut",
        "yer aç",
        "microsoft defender ile tara",
        "sık kullanılanlara ekle",
    ];
    let l = label.trim().trim_end_matches(['.', '…']).to_lowercase();
    MODERN.iter().any(|m| l == *m)
}

/// Menüye uygulama komutu ekler; komut `MenuState.actions` içinde saklanır.
/// Etiket ve varsa kısayol i18n anahtarından ayrılır.
fn app_node(
    acts: &mut Vec<Action>,
    m: &mut Menu,
    key: &str,
    glyph: &'static str,
    action: Action,
    build: impl FnOnce(Node) -> Node,
) {
    let (label, shortcut) = menu::parts(key);
    let id = acts.len() as u32;
    acts.push(action);
    let mut node = Node::new(label).with_icon(glyph).with_cmd(Cmd::App(id));
    if let Some(sc) = shortcut {
        node.shortcut = Some(sc);
    }
    m.nodes.push(build(node));
}

/// Üstteki simge düğmesi (komutu `actions` içinde saklar).
fn quick(
    acts: &mut Vec<Action>,
    action: Action,
    glyph: &'static str,
    key: &str,
    enabled: bool,
) -> Quick {
    let (label, _) = menu::parts(key);
    let id = acts.len() as u32;
    acts.push(action);
    Quick {
        cmd: Cmd::App(id),
        glyph,
        label,
        enabled,
    }
}
