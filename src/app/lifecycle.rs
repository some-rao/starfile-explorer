//! Application lifecycle: construction, persistence, window reveal/park,
//! drives, folder views, undo and job hand-off.

use crate::app::*;

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, start: Option<PathBuf>, hidden: bool) -> App {
        let ctx = cc.egui_ctx.clone();
        crate::log_info!("app: creating window (start={start:?}, hidden={hidden})");
        setup_fonts(&ctx);

        let cfg = load_config();
        crate::log_info!(
            "app: config loaded (theme={}, lang={}, view_level={}, sort={:?}, tabs={}, remember_views={}, columns_scope={})",
            cfg.theme,
            cfg.lang,
            cfg.view_level,
            cfg.sort,
            cfg.tabs.len(),
            cfg.remember_views,
            cfg.columns_scope
        );
        let accent = theme_accent(cfg.theme);
        apply_lang(cfg.lang);
        load_cjk_fonts(&ctx);
        apply_system_scale(&ctx);
        apply_theme(&ctx, accent, cfg.theme);
        crate::system::set_ctx(ctx.clone());

        let (paths, active) = startup_tabs(&cfg, start);
        let (subdirs_tx, subdirs_rx) = std::sync::mpsc::channel();
        let resident = win::serve(ctx.clone());
        let auto_update = Arc::new(AtomicBool::new(cfg.auto_update));
        // Aynı anda tek süreç güncellesin: sonraki açılışları karşılayan süreç
        let last_update_check = Arc::new(AtomicU64::new(cfg.last_update_check));
        let (update_rx, update_wake) = spawn_update_checker(
            (resident || !cfg!(windows)).then(|| auto_update.clone()),
            last_update_check.clone(),
            ctx.clone(),
        );
        // Yalnızca etkin sekme hemen yüklenir; diğerleri ilk açıldıklarında
        let tabs = paths
            .into_iter()
            .enumerate()
            .map(|(i, p)| {
                if i == active {
                    Tab::new(p, &ctx)
                } else {
                    Tab::new_lazy(p)
                }
            })
            .collect();

        let (git_tx, git_rx) = std::sync::mpsc::channel();
        let (peek_tx, peek_rx) = std::sync::mpsc::channel();
        let (wallpaper_tx, wallpaper_rx) = std::sync::mpsc::channel();

        let mut app = App {
            tabs,
            active,
            sort: cfg.sort,
            asc: cfg.asc,
            show_hidden: cfg.show_hidden,
            show_ext: cfg.show_ext,
            view_level: cfg.view_level.min(VIEW_LEVELS.len() - 1),
            theme: cfg.theme,
            lang: cfg.lang,
            bookmarks: cfg.bookmarks,
            recent: cfg.recent,
            tips_dismissed: cfg.tips_dismissed,
            grouped: cfg.grouped,
            ungrouped: cfg.ungrouped,
            remember_views: cfg.remember_views,
            folder_views: cfg.folder_views,
            columns: cfg.columns,
            global_columns: cfg.columns,
            columns_scope: cfg.columns_scope.min(1),
            view_key: None,
            git_cache: HashMap::new(),
            git_tx,
            git_rx,
            git_pending: Default::default(),
            highlight: cfg.highlight,
            quick_look: cfg.quick_look,
            wallpaper: None,
            wallpaper_path: cfg.background_image.clone(),
            wallpaper_tx,
            wallpaper_rx,
            quick: None,
            palette: None,
            split: false,
            pane2: Vec::new(),
            pane2_active: 0,
            focus: 0,
            left_tabs: true,
            pane_no: 0,
            background: cfg.background,
            resident,
            autostart: win::autostart(),
            previous_folder_app: cfg.previous_folder_app,
            default_fm: None,
            auto_update,
            update_rx,
            update_wake,
            update_available: None,
            last_update_check,
            update_installed: false,
            start_hidden: hidden,
            known: known_folders(),
            tree_open: Default::default(),
            drives: Arc::new(Mutex::new(vec![])),
            drives_refreshed: Instant::now(),
            clipboard: None,
            jobs: vec![],
            dir_sizes: Arc::new(Mutex::new(HashMap::new())),
            dialog: Dialog::None,
            address_edit: None,
            address_focus: false,
            type_buf: String::new(),
            type_time: Instant::now(),
            toasts: vec![],
            peek: HashMap::new(),
            peek_pending: Default::default(),
            peek_tx: peek_tx.clone(),
            peek_rx,
            web_want: None,
            web: crate::webview::WebView::new(),
            ctrl_v_prev: false,
            last_title: String::new(),
            images: ImageCache::new(&ctx),
            type_names: HashMap::new(),
            hwnd: None,
            renaming: None,
            undo: vec![],
            subdirs: HashMap::new(),
            subdirs_pending: Default::default(),
            subdirs_tx,
            subdirs_rx,
            grid_cols: 1,
            inject_release: None,
            accent,
            zoom_acc: 0.0,
            marquee: None,
            item_rects: vec![],
            grid_scroll: [(0.0, 0.0); 2],
            silent_jobs: vec![],
            menu: None,
            saved_config: String::new(),
            last_autosave: Instant::now(),
            window_transition_until: Instant::now(),
            started: Instant::now(),
            frames: 0,
            revealed: false,
            window_checked: false,
            minimized: false,
            good_window: cc
                .storage
                .and_then(|s| s.get_string("window"))
                .filter(|w| !w.contains("-32000")),
            ctx,
        };
        app.refresh_drives();
        app.watch_drives();
        // Apply the active folder's remembered view (and its column selection)
        // before the first frame, so nothing flashes the global defaults.
        app.sync_folder_view();
        if let Some(p) = app.wallpaper_path.clone() {
            WALLPAPER_ON.store(true, Relaxed);
            app.load_wallpaper(p);
        }
        app
    }

    pub(crate) fn poll_update(&mut self) {
        while let Ok(found) = self.update_rx.try_recv() {
            match found {
                crate::update::Found::Installed(v) => {
                    self.update_installed = true;
                    self.update_available = None;
                    self.toast(
                        crate::i18n::tf(
                            "StarFile Explorer {} yüklendi. Pencereyi kapatınca yeni sürüme geçilir.",
                            &[&v],
                        ),
                        false,
                    );
                }
                crate::update::Found::Available(v, url) => {
                    // Kısa ömürlü bildirim yerine kalıcı kart: pencere gizliyken
                    // gelen bildirim 4 saniyede kaybolmasın.
                    crate::log_info!("update: {v} available at {url}");
                    self.update_available = Some((v, url));
                }
            }
        }
    }

    /// Arka plan resmini iş parçacığında çözer; sonuç `poll_wallpaper` ile dokuya dönüşür.
    pub(crate) fn load_wallpaper(&self, path: PathBuf) {
        let tx = self.wallpaper_tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let img = load_wallpaper_image(&path);
            let _ = tx.send((path, img));
            ctx.request_repaint();
        });
    }

    /// Arka plan yükleyicisinden gelen sonucu dokuya çevirir.
    pub(crate) fn poll_wallpaper(&mut self) {
        while let Ok((path, img)) = self.wallpaper_rx.try_recv() {
            if self.wallpaper_path.as_deref() != Some(path.as_path()) {
                continue;
            }
            match img {
                Some(image) => {
                    self.wallpaper = Some(self.ctx.load_texture(
                        "background_image",
                        image,
                        egui::TextureOptions::LINEAR,
                    ));
                }
                None => {
                    self.wallpaper = None;
                    self.wallpaper_path = None;
                    WALLPAPER_ON.store(false, Relaxed);
                    self.toast(
                        crate::i18n::tf(
                            "Arka plan resmi yüklenemedi: {}",
                            &[&path.display().to_string()],
                        ),
                        true,
                    );
                    self.save_config();
                }
            }
            self.ctx.request_repaint();
        }
    }

    /// Arka plan resmini seçer/kaldırır; ayarı hemen kaydeder.
    pub(crate) fn set_background(&mut self, path: Option<PathBuf>) {
        self.wallpaper = None;
        self.wallpaper_path = path.clone();
        WALLPAPER_ON.store(path.is_some(), Relaxed);
        if let Some(p) = path {
            self.load_wallpaper(p);
        }
        self.save_config();
        self.ctx.request_repaint();
    }

    /// Seçili arka plan resmini pencerenin arkasına, en-boy oranını koruyarak çizer.
    pub(crate) fn draw_wallpaper(&self, ctx: &egui::Context) {
        let Some(tex) = &self.wallpaper else {
            return;
        };
        let screen = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.image(
            tex.id(),
            screen,
            cover_uv(tex.size_vec2(), screen.size()),
            Color32::WHITE,
        );
        // Metin okunurluğu için resmi hafifçe karart.
        let dim = if ctx.style().visuals.dark_mode {
            40
        } else {
            12
        };
        painter.rect_filled(screen, 0.0, Color32::from_black_alpha(dim));
    }

    pub(crate) fn save_config(&mut self) {
        let cfg = Config {
            bookmarks: self.bookmarks.clone(),
            tabs: self.tabs.iter().map(|t| t.path.clone()).collect(),
            active: self.active,
            show_hidden: self.show_hidden,
            show_ext: self.show_ext,
            sort: self.sort,
            asc: self.asc,
            view_level: self.view_level,
            theme: self.theme,
            lang: self.lang,
            recent: self.recent.clone(),
            tips_dismissed: self.tips_dismissed,
            grouped: self.grouped.clone(),
            ungrouped: self.ungrouped.clone(),
            remember_views: self.remember_views,
            folder_views: self.folder_views.clone(),
            columns: self.global_columns,
            columns_scope: self.columns_scope,
            git_column: false, // legacy field, no longer read
            highlight: self.highlight,
            quick_look: self.quick_look,
            background_image: self.wallpaper_path.clone(),
            background: self.background,
            auto_update: self.auto_update.load(Relaxed),
            last_update_check: self.last_update_check.load(Relaxed),
            previous_folder_app: self.previous_folder_app.clone(),
        };
        if let Some(p) = config_path() {
            if let Some(d) = p.parent() {
                if let Err(error) = std::fs::create_dir_all(d) {
                    crate::log_warn!("config: cannot create {:?}: {error}", d);
                }
            }
            match serde_json::to_string_pretty(&cfg) {
                Ok(s) => {
                    if s != self.saved_config {
                        match std::fs::write(&p, &s) {
                            Ok(()) => crate::log_debug!(
                                "config: saved {} bytes to {:?}",
                                s.len(),
                                p
                            ),
                            Err(error) => {
                                crate::log_error!("config: cannot write {:?}: {error}", p)
                            }
                        }
                        self.saved_config = s;
                    }
                }
                Err(error) => crate::log_error!("config: serialize failed: {error}"),
            }
        }
    }

    pub(crate) fn refresh_drives(&self) {
        let store = self.drives.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let d = win::drives();
            *store.lock().unwrap() = d;
            ctx.request_repaint();
        });
    }

    /// USB bellek takılınca listeyi hemen yeniler. 20 saniyelik yenilemeyi beklemesin diye
    /// sürücü maskesine saniyede bir bakar; maske değişmedikçe arayüzü uyandırmaz.
    pub(crate) fn watch_drives(&self) {
        let store = self.drives.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let mut last = win::drive_mask();
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let mask = win::drive_mask();
                if mask != last {
                    last = mask;
                    *store.lock().unwrap() = win::drives();
                    ctx.request_repaint();
                }
            }
        });
    }

    /// Linux'ta pencere eframe'in ilk karesiyle görünür; yalnızca açılış ön
    /// sonuçlarından kullanılmayanları bırakır.
    #[cfg(not(windows))]
    pub(crate) fn reveal_when_ready(&mut self, _ctx: &egui::Context) {
        if !self.revealed {
            self.frames += 1;
            if self.frames >= 2 {
                crate::images::end_prefetch();
                self.revealed = true;
            }
        }
    }

    /// eframe, pencere simge durumundayken (küçültülüp kapatıldığında) bozuk geometri
    /// kaydeder: konum (-32000, -32000), istemci boyutu ~160×33 piksel. Sonraki açılışta
    /// pencere bu yüzden ekranın sol üst köşesinde küçük bir kutu olarak geri gelir.
    /// İlk karede, pencere hâlâ gizliyken makul boyut ve konuma döndür.
    pub(crate) fn repair_restored_window(&mut self, ctx: &egui::Context) {
        if self.window_checked {
            return;
        }
        let (inner, outer, monitor, minimized) = ctx.input(|i| {
            let v = i.viewport();
            (
                v.inner_rect,
                v.outer_rect,
                v.monitor_size,
                v.minimized == Some(true),
            )
        });
        // İlk karede pencere bilgisi henüz gelmemiş olabilir; sonraki karede tekrar dene
        let Some(inner) = inner else { return };
        self.window_checked = true;
        if minimized {
            return;
        }
        let too_small = inner.width() < 600.0 || inner.height() < 380.0;
        let off_screen = outer.is_some_and(|r| r.min.x < -10_000.0 || r.min.y < -10_000.0);
        if !too_small && !off_screen {
            return;
        }
        let Some(monitor) = monitor.filter(|m| m.x >= 640.0 && m.y >= 400.0) else {
            return;
        };
        let size = egui::vec2(1060.0, 640.0).min(monitor * 0.9);
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        let pos = ((monitor - size) * 0.5).max(egui::Vec2::ZERO);
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos.to_pos2()));
    }

    /// Pencereyi içerik hazır olunca tek seferde gösterir: önce boş liste,
    /// sonra tek tek beliren ikonlar yerine. En fazla 350 ms bekler.
    #[cfg(windows)]
    pub(crate) fn reveal_when_ready(&mut self, ctx: &egui::Context) {
        if self.revealed {
            return;
        }
        let Some(hwnd) = self.hwnd else { return };
        self.frames += 1;
        let ready = !self.tabs[self.active].is_loading() && !self.images.busy();
        if self.frames >= 2 && (ready || self.started.elapsed() >= Duration::from_millis(350)) {
            if std::mem::take(&mut self.start_hidden) {
                shell::end_startup_cloak();
                crate::images::end_prefetch();
                self.revealed = true;
                if self.resident {
                    self.park(hwnd);
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                return;
            }
            shell::set_cloak(hwnd, false);
            shell::end_startup_cloak();
            crate::images::end_prefetch();
            self.revealed = true;
        } else {
            ctx.request_repaint();
        }
    }

    pub(crate) fn tab(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    /// Kapatma: pencere gizlenir, süreç sonraki açılışı bekler
    pub(crate) fn park(&mut self, hwnd: isize) {
        self.renaming = None;
        self.save_config();
        win::park(hwnd);
    }

    /// Gizliyken gelen açılış. Klasörle açıldıysa o sekmeye geçer, yoksa yeni sekmede açar.
    pub(crate) fn reopen(&mut self, start: Option<PathBuf>) {
        // Pencere yeni içerik hazır olana dek gizli kalsın, açılıştaki gibi
        self.revealed = false;
        self.frames = 0;
        self.started = Instant::now();
        if let Some(p) = start
            .map(|p| normalize(&p))
            .filter(|p| crate::tab::is_virtual(p) || p.is_dir())
        {
            match self.tabs.iter().position(|t| t.path == p) {
                Some(i) => self.active = i,
                None => self.apply(Action::NewTab(p)),
            }
        }
        self.refresh_drives();
        let _ = self.update_wake.send(());
    }

    pub(crate) fn toast(&mut self, msg: impl Into<String>, error: bool) {
        let msg = msg.into();
        if error {
            crate::log_warn!("toast (error): {msg}");
        } else {
            crate::log_debug!("toast: {msg}");
        }
        self.toasts.push((msg, Instant::now(), error));
    }

    pub(crate) fn mark_views_dirty(&mut self) {
        for t in self.tabs.iter_mut().chain(self.pane2.iter_mut()) {
            t.view_dirty = true;
        }
    }

    /// Klasör anahtarı: Windows'ta büyük/küçük harf duyarsız, sanal konumlar hatırlanmaz.
    pub(crate) fn folder_key(p: &Path) -> Option<String> {
        if crate::tab::is_virtual(p) {
            return None;
        }
        Some(p.to_string_lossy().to_lowercase())
    }

    /// Bu klasörün etkin gruplama modu.
    ///
    /// Gruplama, eski `grouped` listesi gibi klasör başına ve `remember_views`
    /// ayarından bağımsız tutulur: liste yoksa akıllı gruplama varsayılandır,
    /// `ungrouped` açıkça kapatılmış klasörleri tutar.
    pub(crate) fn group_mode_for(&self, path: &Path) -> GroupMode {
        if self.grouped.iter().any(|g| g == path) {
            GroupMode::Date
        } else if self.ungrouped.iter().any(|g| g == path) {
            GroupMode::None
        } else {
            GroupMode::Smart
        }
    }

    /// Gruplama modunu bu klasör için kaydeder.
    pub(crate) fn set_group_mode(&mut self, mode: GroupMode) {
        let path = self.tabs[self.active].path.clone();
        if crate::tab::is_virtual(&path) {
            return;
        }
        self.grouped.retain(|g| g != &path);
        self.ungrouped.retain(|g| g != &path);
        match mode {
            GroupMode::Date => self.grouped.push(path),
            GroupMode::None => self.ungrouped.push(path),
            GroupMode::Smart => {}
        }
        self.mark_views_dirty();
        self.save_config();
    }

    /// Geçerli klasörün görünümünü kaydet (yalnızca kullanıcı bir ayarı değiştirdiğinde
    /// çağrılır; böylece yalnızca gezilen her klasör için kayıt oluşmaz).
    pub(crate) fn remember_view(&mut self) {
        if !self.remember_views {
            return;
        }
        let path = self.tabs[self.active].path.clone();
        let Some(key) = Self::folder_key(&path) else {
            return;
        };
        let fv = FolderView {
            view_level: Some(self.view_level),
            sort: Some(self.sort),
            asc: Some(self.asc),
            // Gruplama `grouped`/`ungrouped` listelerinde tutulur; `FolderView`
            // alanı eski config dosyalarıyla uyumluluk için okunmuyor.
            grouped: None,
            show_hidden: Some(self.show_hidden),
            show_ext: Some(self.show_ext),
            // Sütunlar kapsamdan bağımsız olarak `set_column` ile saklanır;
            // burada var olan klasör seçimini koru.
            columns: self.folder_views.get(&key).and_then(|fv| fv.columns),
        };
        self.folder_views.insert(key, fv);
    }

    /// Sütun seçimini bir klasöre yazar. Kapsamdan bağımsızdır; `remember_views`
    /// kapalıyken de çalışır.
    pub(crate) fn store_folder_columns(&mut self) {
        let path = self.tabs[self.active].path.clone();
        let Some(key) = Self::folder_key(&path) else {
            return;
        };
        let fv = self.folder_views.entry(key).or_default();
        fv.columns = Some(self.columns);
    }

    /// Etkin klasörün sütunlarını kapsama göre uygular: klasör başına kapsamda
    /// klasörün kendi seçimi, yoksa genel seçim; genel kapsamda her zaman genel.
    fn apply_columns_for(&mut self, folder: Option<ColumnPrefs>) {
        let target = if self.columns_scope == 1 {
            folder.unwrap_or(self.global_columns)
        } else {
            self.global_columns
        };
        self.columns = target;
    }

    /// Kullanıcı bir sütunu açıp kapatır.
    pub(crate) fn set_column(&mut self, kind: ColumnKind, on: bool) {
        match kind {
            ColumnKind::Modified => self.columns.modified = on,
            ColumnKind::Kind => self.columns.kind = on,
            ColumnKind::Size => self.columns.size = on,
        }
        if self.columns_scope == 0 {
            self.global_columns = self.columns;
        } else {
            self.store_folder_columns();
        }
        self.save_config();
    }

    /// Sütun seçiminin genel mi klasör başına mı olduğunu değiştirir.
    pub(crate) fn set_columns_scope(&mut self, scope: u8) {
        let scope = scope.min(1);
        if scope == self.columns_scope {
            return;
        }
        self.columns_scope = scope;
        if scope == 0 {
            // Görünür seçimi genel yap; kullanıcı geçişte sürpriz yaşamasın.
            self.global_columns = self.columns;
        } else {
            // Bu klasörün mevcut seçimini kendi geçersiz kılması olarak sakla.
            self.store_folder_columns();
        }
        self.save_config();
    }

    /// Etkin sekmenin klasörü değiştiyse o klasörün kayıtlı görünümünü uygula.
    pub(crate) fn sync_folder_view(&mut self) {
        let key = Self::folder_key(&self.tabs[self.active].path);
        if key == self.view_key {
            return;
        }
        self.view_key = key;
        let path = self.tabs[self.active].path.clone();
        let Some(key) = Self::folder_key(&path) else {
            // Sanal konumların kendi sütun seçimi yoktur; genele dön.
            self.apply_columns_for(None);
            return;
        };
        // Sütunlar `remember_views` ayarından bağımsızdır.
        let folder_columns = self.folder_views.get(&key).and_then(|fv| fv.columns);
        self.apply_columns_for(folder_columns);
        if !self.remember_views {
            return;
        }
        let Some(fv) = self.folder_views.get(&key).cloned() else {
            return;
        };
        if let Some(v) = fv.view_level {
            self.view_level = v.min(VIEW_LEVELS.len() - 1);
        }
        if let Some(v) = fv.sort {
            self.sort = v;
        }
        if let Some(v) = fv.asc {
            self.asc = v;
        }
        if let Some(v) = fv.show_hidden {
            if v != self.show_hidden {
                self.subdirs.clear();
            }
            self.show_hidden = v;
        }
        if let Some(v) = fv.show_ext {
            self.show_ext = v;
        }
        self.mark_views_dirty();
    }

    /// Bu klasörün kayıtlı görünümünü unut ve Explorer varsayılanlarına dön.
    pub(crate) fn forget_folder_view(&mut self) {
        let path = self.tabs[self.active].path.clone();
        let Some(key) = Self::folder_key(&path) else {
            return;
        };
        self.folder_views.remove(&key);
        // Gruplamayı da varsayılana (akıllı) döndür.
        self.grouped.retain(|g| g != &path);
        self.ungrouped.retain(|g| g != &path);
        self.view_level = 0;
        self.sort = SortKey::Name;
        self.asc = true;
        self.columns = self.global_columns;
        self.mark_views_dirty();
        self.save_config();
        self.toast(crate::i18n::t("Bu klasörün görünümü sıfırlandı"), false);
    }

    pub(crate) fn reload_active(&mut self, select: Option<PathBuf>) {
        let ctx = self.ctx.clone();
        let t = self.tab();
        if select.is_some() {
            t.select_after_load = select;
        }
        t.load(false, &ctx);
    }

    /// Arama kökleri: kapsam ve sanal konuma göre (Bu bilgisayar, Galeri).
    pub(crate) fn search_roots(&self, scope: SearchScope) -> Vec<PathBuf> {
        let t = &self.tabs[self.active];
        if scope == SearchScope::ThisPc || t.is_pc() {
            self.drives
                .lock()
                .unwrap()
                .iter()
                .map(|d| d.root.clone())
                .collect()
        } else if t.is_gallery() {
            dirs::picture_dir().into_iter().collect()
        } else {
            vec![t.path.clone()]
        }
    }

    /// Etkin klasörün deposu. Önbellekten döner; bayatsa arka planda tazeler,
    /// böylece `git status` UI'yı asla bloke etmez.
    pub(crate) fn git_snapshot(&mut self, ctx: &egui::Context) -> Option<Arc<crate::git::GitInfo>> {
        while let Ok((path, info)) = self.git_rx.try_recv() {
            self.git_pending.remove(&path);
            crate::log_trace!(
                "git: result for {:?} -> {}",
                path,
                match &info {
                    Some(i) => format!(
                        "branch={} files={} dirty={}",
                        i.branch,
                        i.files.len(),
                        i.dirty
                    ),
                    None => "no repo".to_string(),
                }
            );
            self.git_cache.insert(path, (info, Instant::now()));
        }
        let path = self.tabs[self.active].path.clone();
        if crate::tab::is_virtual(&path) || !path.is_dir() {
            return None;
        }
        let cached = self.git_cache.get(&path).cloned();
        if let Some((info, at)) = &cached {
            if at.elapsed() < Duration::from_secs(5) {
                return info.clone();
            }
        }
        if !self.git_pending.contains(&path) {
            self.git_pending.insert(path.clone());
            crate::log_debug!("git: probing repository at {:?}", path);
            let tx = self.git_tx.clone();
            let p = path.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let info = crate::git::read(&p).map(Arc::new);
                let _ = tx.send((p, info));
                ctx.request_repaint();
            });
        }
        cached.and_then(|(i, _)| i)
    }

    /// Yapıştırma/bırakma: çakışma varsa sor, yoksa başlat.
    pub(crate) fn start_transfer(&mut self, files: Vec<PathBuf>, dest: PathBuf, cut: bool) {
        if dest.as_os_str().is_empty() {
            return;
        }
        let names = fsutil::conflicts(&files, &dest);
        if names.is_empty() {
            let ctx = self.ctx.clone();
            self.push_job(
                fsutil::spawn_transfer(files, dest, cut, Conflict::KeepBoth, ctx),
                true,
            );
        } else {
            self.dialog = Dialog::Conflict {
                files,
                dest,
                cut,
                names,
            };
        }
    }

    pub(crate) fn create_new(&mut self, kind: usize) {
        let t = &self.tabs[self.active];
        if t.is_home() || t.search.is_some() {
            return;
        }
        let dir = t.path.clone();
        let spec = &newfile::KINDS[kind];
        let folder = kind == 0;
        let target = fsutil::unique_destination(&dir, crate::i18n::t(spec.name_key), folder);
        let r = if folder {
            std::fs::create_dir(&target)
        } else {
            use std::io::Write;
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)
                .and_then(|mut f| f.write_all(&(spec.template)()))
                .map(|_| ())
        };
        match r {
            Ok(()) => {
                self.undo.push(UndoOp::Created(target.clone()));
                self.tab().rename_after_load = Some(target.clone());
                self.reload_active(Some(target));
            }
            Err(e) => self.toast(crate::i18n::tf("Oluşturulamadı: {}", &[&e]), true),
        }
    }

    pub(crate) fn commit_rename(&mut self, path: PathBuf, text: String) {
        let text = text.trim().to_string();
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            return;
        };
        if text == name || text.is_empty() {
            return;
        }
        if !valid_name(&text) {
            self.toast(
                crate::i18n::t("Ad şu karakterleri içeremez: \\ / : * ? \" < > |"),
                true,
            );
            return;
        }
        let target = path.with_file_name(&text);
        // Yalnızca büyük/küçük harf farkı Windows'ta da çalışsın diye ayrı kontrol
        if target.exists() && !text.eq_ignore_ascii_case(&name) {
            self.toast(
                crate::i18n::tf("\"{}\" adında bir öğe zaten var", &[&text]),
                true,
            );
            return;
        }
        match std::fs::rename(&path, &target) {
            Ok(()) => {
                self.undo.push(UndoOp::Rename {
                    from: path,
                    to: target.clone(),
                });
                self.reload_active(Some(target));
            }
            Err(e) => self.toast(crate::i18n::tf("Yeniden adlandırılamadı: {}", &[&e]), true),
        }
    }

    /// Toplu yeniden adlandırmayı uygular: tüm kaynaklar önce geçici ada taşınır,
    /// sonra hedef ada; böylece takaslar ve döngüler çakışmaz. Hata olursa geri sarılır.
    pub(crate) fn apply_batch_rename(&mut self, items: &[PathBuf], pattern: &str, start: i64) {
        let plan = match batch_rename_plan(items, pattern, start) {
            Ok(plan) => plan,
            Err(e) => {
                self.toast(e, true);
                return;
            }
        };
        if plan.is_empty() {
            return;
        }
        let tag = format!("starfile-br-{}-", std::process::id());
        let mut temps: Vec<PathBuf> = Vec::new();
        let mut origins: Vec<PathBuf> = Vec::new();
        for (i, (from, _)) in plan.iter().enumerate() {
            let temp = from.with_file_name(format!("{tag}{i}.tmp"));
            if let Err(e) = std::fs::rename(from, &temp) {
                for (t, o) in temps.iter().zip(origins.iter()).rev() {
                    let _ = std::fs::rename(t, o);
                }
                self.toast(crate::i18n::tf("Yeniden adlandırılamadı: {}", &[&e]), true);
                return;
            }
            origins.push(from.clone());
            temps.push(temp);
        }
        let mut pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
        for (i, temp) in temps.iter().enumerate() {
            let to = &plan[i].1;
            if let Err(e) = std::fs::rename(temp, to) {
                // Tamamlananları ve kalan geçici adları eski yerlerine döndür
                for (from, to) in pairs.iter().rev() {
                    let _ = std::fs::rename(to, from);
                }
                for (j, t) in temps.iter().enumerate().skip(i) {
                    let _ = std::fs::rename(t, &origins[j]);
                }
                self.toast(crate::i18n::tf("Yeniden adlandırılamadı: {}", &[&e]), true);
                self.reload_active(None);
                return;
            }
            pairs.push((origins[i].clone(), to.clone()));
        }
        let count = pairs.len();
        self.undo.push(UndoOp::Renamed(pairs));
        self.reload_active(None);
        self.toast(
            crate::i18n::tf("{} öğe yeniden adlandırıldı", &[&count]),
            false,
        );
    }

    pub(crate) fn do_undo(&mut self) {
        let Some(op) = self.undo.pop() else {
            self.toast(crate::i18n::t("Geri alınacak bir işlem yok"), false);
            return;
        };
        let ctx = self.ctx.clone();
        match op {
            UndoOp::Rename { from, to } => match std::fs::rename(&to, &from) {
                Ok(()) => {
                    self.toast(crate::i18n::t("Yeniden adlandırma geri alındı"), false);
                    self.reload_active(Some(from));
                }
                Err(e) => self.toast(crate::i18n::tf("Geri alınamadı: {}", &[&e]), true),
            },
            UndoOp::Renamed(pairs) => {
                // Ters sırada geri al: iki aşamalı adlandırmada çakışma olmaz.
                for (from, to) in pairs.iter().rev() {
                    let _ = std::fs::rename(to, from);
                }
                self.toast(
                    crate::i18n::t("Toplu yeniden adlandırma geri alındı"),
                    false,
                );
                self.reload_active(None);
            }
            UndoOp::Created(p) => {
                self.push_job(fsutil::spawn_delete(vec![p], false, ctx), false);
                self.toast(crate::i18n::t("Oluşturma geri alındı"), false);
            }
            UndoOp::Moved(pairs) => {
                let mut failed: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
                for (src, dst) in pairs {
                    if std::fs::rename(&dst, &src).is_err() {
                        if let Some(parent) = src.parent() {
                            failed.entry(parent.to_path_buf()).or_default().push(dst);
                        }
                    }
                }
                for (parent, files) in failed {
                    self.push_job(
                        fsutil::spawn_transfer(
                            files,
                            parent,
                            true,
                            Conflict::KeepBoth,
                            ctx.clone(),
                        ),
                        false,
                    );
                }
                self.toast(crate::i18n::t("Taşıma geri alındı"), false);
            }
            UndoOp::Copied(dsts) => {
                self.push_job(fsutil::spawn_delete(dsts, false, ctx), false);
                self.toast(
                    crate::i18n::t("Kopyalama geri alındı (kopyalar geri dönüşüm kutusuna)"),
                    false,
                );
            }
            UndoOp::Trashed(paths) => {
                self.push_job(fsutil::spawn_restore(paths, ctx), false);
            }
        }
    }

    /// `undoable`: bittiğinde geri-al yığınına kaydedilsin mi (geri alma işlerinin kendisi kaydedilmez)
    pub(crate) fn push_job(&mut self, job: Arc<Job>, undoable: bool) {
        crate::log_info!(
            "job: start {:?} '{}' (undoable={undoable})",
            job.kind,
            job.label
        );
        if !undoable {
            self.silent_jobs.push(Arc::as_ptr(&job) as usize);
        }
        self.jobs.push(job);
    }
}

/// Kaldırma öncesi: otomatik başlatmayı ve varsayılan dosya gezgini kayıtlarını geri al.
/// Inno Setup `--uninstall-cleanup` ile dosyalar silinmeden önce çağırır.
pub fn uninstall_cleanup() {
    let cfg = load_config();
    if win::is_default_file_manager() {
        win::set_default_file_manager(false, cfg.previous_folder_app.as_deref());
    }
    win::set_autostart(false);
}
