//! Main window loop: resize edges and the `eframe::App` implementation.

#[cfg(not(windows))]
use std::time::Instant;

use crate::app::*;

// ================================================================ ana döngü

/// Kenarlıksız pencereyi kenarlarından boyutlandırma (Windows'ta bunu WM_NCHITTEST yapar)
#[cfg(not(windows))]
pub(crate) fn resize_edges(ctx: &egui::Context) {
    use egui::viewport::ResizeDirection as D;
    if ctx.input(|i| {
        i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)
    }) {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let r = ctx.screen_rect();
    let b = 6.0;
    let (l, rt, t, bt) = (
        pos.x < r.left() + b,
        pos.x > r.right() - b,
        pos.y < r.top() + b,
        pos.y > r.bottom() - b,
    );
    let (dir, icon) = match (l, rt, t, bt) {
        (true, _, true, _) => (D::NorthWest, egui::CursorIcon::ResizeNorthWest),
        (_, true, true, _) => (D::NorthEast, egui::CursorIcon::ResizeNorthEast),
        (true, _, _, true) => (D::SouthWest, egui::CursorIcon::ResizeSouthWest),
        (_, true, _, true) => (D::SouthEast, egui::CursorIcon::ResizeSouthEast),
        (true, ..) => (D::West, egui::CursorIcon::ResizeWest),
        (_, true, ..) => (D::East, egui::CursorIcon::ResizeEast),
        (_, _, true, _) => (D::North, egui::CursorIcon::ResizeNorth),
        (.., true) => (D::South, egui::CursorIcon::ResizeSouth),
        _ => return,
    };
    ctx.set_cursor_icon(icon);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
}

impl eframe::App for App {
    /// Akrilik buzlu cam istemci alanının altından görünsün diye arka planı saydam temizle.
    /// Cam kapalıysa tuval rengi (opak) kullanılır.
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        if wallpaper_on() {
            return pal_solid(visuals.dark_mode)
                .canvas
                .to_normalized_gamma_f32();
        }
        if glass() {
            return [0.0, 0.0, 0.0, 0.0];
        }
        pal(visuals.dark_mode).canvas.to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        #[cfg(feature = "screenshot")]
        crate::screenshot::tick(ctx);
        // Linux'ta geçişi pencere yöneticisi yapar; biz yalnızca o süre boyunca
        // gereksiz arka plan işlerini atlayıp egui'yi akıcı tutarız.
        #[cfg(not(windows))]
        let defer_background = Instant::now() < self.window_transition_until;
        #[cfg(windows)]
        let defer_background = false;
        if defer_background {
            ctx.request_repaint();
        }
        #[cfg(not(windows))]
        let _ = frame;
        #[cfg(not(windows))]
        resize_edges(ctx);
        #[cfg(windows)]
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        #[cfg(windows)]
        if self.hwnd.is_none() {
            if let Ok(h) = frame.window_handle() {
                if let RawWindowHandle::Win32(w) = h.as_raw() {
                    let hwnd = w.hwnd.get();
                    self.hwnd = Some(hwnd);
                    crate::system::set_hwnd(hwnd);
                    // Alt sınıf önce: `WM_NCCALCSIZE` işleyicisi başlık stilini
                    // geri almadan hazır olmalı, yoksa bir kare sistem başlığı
                    // görünür.
                    shell::install_subclass(hwnd);
                    let dark = ctx.style().visuals.dark_mode;
                    let line = pal_solid(dark).line;
                    crate::system::apply_backdrop(dark, (line.r(), line.g(), line.b()));
                    // Buzlu cam, hem pencerenin gerçek alfa kanalına hem de akrilik
                    // katmanın kurulabilmesine bağlı; ikisi de yoksa tuval opak kalır.
                    let alpha = crate::system::window_alpha_bits(hwnd);
                    let glass_now = alpha > 0 && crate::system::backdrop_ok();
                    if GLASS.swap(glass_now, Relaxed) != glass_now {
                        ctx.request_repaint();
                    }
                    // eframe pencereyi ilk kareden sonra gösterir; o an DWM henüz
                    // GL yüzeyini almadığından bir kare beyaz parlar. Hazır olana dek gizle.
                    shell::set_cloak(hwnd, true);
                }
            }
        }
        // winit stilleri yeniden yazabilir; DWM'nin animasyon için ihtiyaç
        // duyduğu çerçeve bitlerini her karede ucuzca geri getirir (görünür
        // başlık `WM_NCCALCSIZE` ile gizli kalır).
        if let Some(hwnd) = self.hwnd {
            crate::system::ensure_animation_frame(hwnd);
        }

        // Vurgu rengi, animasyon veya ölçek (DPI / metin boyutu) değiştiyse beklemeden uygula
        let scale_changed = {
            let ppp = ctx.pixels_per_point();
            (ppp - f32::from_bits(UI_PPP.load(Relaxed))).abs() > 0.01
        };
        if crate::system::take_dirty() || scale_changed {
            self.accent = theme_accent(self.theme);
            apply_system_scale(ctx);
            apply_theme(ctx, self.accent, self.theme);
            ctx.request_repaint();
        }

        if let Some(start) = win::take_reopen() {
            self.reopen(start);
        }
        self.poll_update();
        if self.update_installed && ctx.input(|i| i.viewport().close_requested()) {
            // Gizlenmek yerine çık; yeni sürüm arka planda bekleyecek
            if self.resident && self.background {
                crate::update::launch_hidden();
            }
        } else if self.resident && self.background && ctx.input(|i| i.viewport().close_requested())
        {
            if let Some(hwnd) = self.hwnd {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.park(hwnd);
            }
        }

        let mut actions = Vec::new();
        if !defer_background {
            self.images.poll(ctx);
        }
        self.repair_restored_window(ctx);
        self.minimized = ctx.input(|i| i.viewport().minimized == Some(true));
        self.reveal_when_ready(ctx);
        if self.revealed {
            crate::update::confirm_started();
        }

        self.tabs[self.active].ensure_loaded(ctx);
        if let Some(t) = self.pane2.get_mut(self.pane2_active) {
            t.ensure_loaded(ctx);
        }
        if !defer_background {
            self.poll_subdirs();
            self.poll_peek();
        }
        // Her iki bölme de arka plan işlerini sürdürür: odaksız bölmenin yüklemesi,
        // izleyicisi ve araması da burada boşaltılır.
        for t in self.tabs.iter_mut().chain(self.pane2.iter_mut()) {
            t.poll(ctx);
        }
        let (sort, asc, hidden) = (self.sort, self.asc, self.show_hidden);
        for t in self.tabs.iter_mut().chain(self.pane2.iter_mut()) {
            if t.view_dirty {
                // Alanları doğrudan oku: `t` `self.tabs`/`self.pane2` üzerinden
                // ödünç alınmışken `self`in tamamını ödünç alan bir metot çağrılamaz.
                let group = if self.grouped.contains(&t.path) {
                    GroupMode::Date
                } else if self.ungrouped.contains(&t.path) {
                    GroupMode::None
                } else {
                    GroupMode::Smart
                };
                t.rebuild_view(sort, asc, hidden, group);
            }
        }
        // Klasör değiştiyse o klasörün kendi görünümünü uygula (sekme, gezinti,
        // adres çubuğu, geri/ileri — hepsi buradan geçer).
        self.sync_folder_view();
        // Yeni oluşturulan öğe listeye gelince yerinde adlandırmaya geç
        {
            let t = &mut self.tabs[self.active];
            if let Some(p) = t.rename_after_load.clone() {
                if let Some(e) = t.entries.iter().find(|e| e.path == p) {
                    self.renaming = Some(Renaming {
                        path: p,
                        text: e.name.clone(),
                        first: true,
                    });
                    t.rename_after_load = None;
                } else if !t.is_loading() && t.select_after_load.is_none() {
                    t.rename_after_load = None;
                }
            }
        }
        // Son klasörler
        let cur = self.tabs[self.active].path.clone();
        if !crate::tab::is_virtual(&cur) && self.recent.first() != Some(&cur) {
            self.recent.retain(|p| p != &cur);
            self.recent.insert(0, cur);
            self.recent.truncate(30);
        }

        // Biten işler → geri-al kaydı + bildirim
        let mut finished = Vec::new();
        self.jobs.retain(|j| {
            let f = j.finished.load(Relaxed);
            if f {
                finished.push(j.clone());
            }
            !f
        });
        for j in finished {
            let key = Arc::as_ptr(&j) as usize;
            let silent = self.silent_jobs.contains(&key);
            self.silent_jobs.retain(|k| *k != key);
            let pairs = j.pairs.lock().unwrap().clone();
            let pair_count = pairs.len();
            if !silent && !pairs.is_empty() {
                match j.kind {
                    JobKind::Transfer if j.cut => self.undo.push(UndoOp::Moved(pairs)),
                    JobKind::Transfer => self
                        .undo
                        .push(UndoOp::Copied(pairs.into_iter().map(|(_, d)| d).collect())),
                    JobKind::Delete if !j.permanent => self
                        .undo
                        .push(UndoOp::Trashed(pairs.into_iter().map(|(s, _)| s).collect())),
                    _ => {}
                }
            }
            let errs = j.errors.lock().unwrap().clone();
            crate::log_info!(
                "job: finish {:?} '{}' pairs={} errors={} cancelled={}",
                j.kind,
                j.label,
                pair_count,
                errs.len(),
                j.cancel.load(Relaxed)
            );
            if let Some(first) = errs.first() {
                let more = if errs.len() > 1 {
                    crate::i18n::tf(" (+{} hata)", &[&(errs.len() - 1)])
                } else {
                    String::new()
                };
                self.toast(format!("{first}{more}"), true);
            } else if j.cancel.load(Relaxed) {
                self.toast(crate::i18n::tf("İptal edildi: {}", &[&j.label]), false);
            } else if j.kind == JobKind::Delete && !j.permanent {
                self.toast(
                    crate::i18n::tf(
                        "{} öğe geri dönüşüm kutusuna taşındı — geri almak için Ctrl+Z",
                        &[&pair_count],
                    ),
                    false,
                );
            } else if j.kind == JobKind::Restore {
                self.toast(
                    crate::i18n::t("Geri dönüşüm kutusundan geri yüklendi"),
                    false,
                );
            } else if j.kind == JobKind::Transfer && j.started.elapsed() > Duration::from_secs(2) {
                self.toast(
                    crate::i18n::tf("Diske yazıldı, sürücüyü çıkarabilirsiniz: {}", &[&j.label]),
                    false,
                );
            }
        }
        if !self.jobs.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        // Kaydırma sırasında diske yazma pahalı işler ertelensin; hiç durmayan
        // kaydırmalarda kayıt, hareketsizlikte yapılır (save_config UI dişi
        // disk yazımı — kaydırma sırasında 80 ms'lik takılmalar yapar).
        // Kaydırma girişi paneller onu tüketmeden önce okunur: `smooth_scroll_delta`
        // bir ScrollArea tarafından harcandığında sıfırlanıyor.
        let (scroll_motion, coasting) = ctx.input(|i| {
            (
                i.smooth_scroll_delta != egui::Vec2::ZERO || i.raw_scroll_delta != egui::Vec2::ZERO,
                i.pan_velocity().length() > 0.5,
            )
        });
        // Kaydırma sürerken (parmak ya da momentum) kare ritmini garanti et:
        // vsync açıkken ritmi vblank verir; bu zamanlayıcı yalnızca momentum
        // sürerken vblank'lar arasında kare ister.
        if scroll_motion || coasting {
            ctx.request_repaint_after(Duration::from_millis(8));
        }
        if !scroll_motion {
            // Ayarları/sekmeleri değiştiyse arada bir kaydet (çökme veya zorla kapatmada kaybolmasın)
            if self.last_autosave.elapsed() > Duration::from_secs(3) {
                self.last_autosave = Instant::now();
                self.save_config();
            }
            if self.drives_refreshed.elapsed() > Duration::from_secs(20) {
                self.drives_refreshed = Instant::now();
                self.refresh_drives();
            }
        }
        ctx.request_repaint_after(Duration::from_secs(20));

        // Dışarıdan sürüklenip bırakılan dosyalar → bu klasöre kopyala
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            let t = &self.tabs[self.active];
            if !t.is_home() && t.search.is_none() {
                let dest = t.path.clone();
                self.start_transfer(dropped, dest, false);
            }
        }

        self.poll_wallpaper();
        self.handle_keys(ctx, &mut actions);

        // Arka plan resmi varsa panellerden önce pencere zeminine çizilir.
        self.draw_wallpaper(ctx);
        // Düzen: sekme şeridi, araç çubuğu kartı, solda gezinti bölmesi, altta durum çubuğu
        let pl = pal(ctx.style().visuals.dark_mode);
        // Sekme şeridi: üstte TAB_GAP kadar cam boşluk, sekmeler alta yaslı yüzer.
        egui::TopBottomPanel::top("tabs")
            .exact_height(title_h() + TAB_GAP)
            .frame(
                egui::Frame::new()
                    .fill(pl.strip)
                    .inner_margin(egui::Margin {
                        left: 8,
                        right: 0,
                        top: TAB_GAP as i8,
                        bottom: 0,
                    }),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.tab_bar(ui, &mut actions);
            });
        // Araç çubuğu kartı: tuval üzerinde yüzen tek satır.
        egui::TopBottomPanel::top("toolbar")
            .frame(
                egui::Frame::new()
                    .fill(pl.canvas)
                    .inner_margin(egui::Margin {
                        left: 8,
                        right: 8,
                        top: 8,
                        bottom: 0,
                    }),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.toolbar(ui, &mut actions);
            });
        // Durum çubuğu akrilik zeminin parçası: kart değil, tam genişlikte ince bir
        // şerit. Kendi dolgusu yok; arkadaki akrilik olduğu gibi görünür.
        let status_h = (18.0 * text_factor()).round();
        let status_fill = pl.canvas;
        egui::TopBottomPanel::bottom("status")
            .exact_height(status_h)
            .frame(
                egui::Frame::new()
                    .fill(status_fill)
                    .inner_margin(egui::Margin {
                        left: 12,
                        right: 12,
                        top: 0,
                        bottom: 0,
                    }),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.status_bar(ui, &mut actions);
            });
        egui::SidePanel::left("nav_pane")
            .resizable(true)
            .default_width((210.0 * text_factor()).round())
            .width_range((150.0 * text_factor()).round()..=(480.0 * text_factor()).round())
            .frame(
                egui::Frame::new()
                    .fill(pl.canvas)
                    .inner_margin(egui::Margin {
                        left: 8,
                        right: 4,
                        top: 8,
                        bottom: 8,
                    }),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.sidebar_card(ui, &mut actions);
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(pl.canvas)
                    .inner_margin(egui::Margin {
                        left: 4,
                        right: 8,
                        top: 8,
                        bottom: 8,
                    }),
            )
            .show(ctx, |ui| {
                self.content_card(ui, &mut actions);
            });

        self.dialogs(ctx);
        self.overlays(ctx);
        self.quick_look_ui(ctx, &mut actions);
        self.palette_ui(ctx, &mut actions);
        self.drag_overlay(ctx);
        self.draw_context_menu(ctx, &mut actions);

        // Pencereden dışarı sürükleme → Windows'un sürükle-bırak'ı (masaüstü, Explorer, diğer uygulamalar)
        if let Some(p) = DragAndDrop::payload::<DragPaths>(ctx) {
            ctx.request_repaint();
            if let Some(hwnd) = self.hwnd {
                if shell::cursor_outside_window(hwnd) && ctx.input(|i| i.pointer.primary_down()) {
                    let paths = p.0.clone();
                    DragAndDrop::clear_payload(ctx);
                    self.marquee = None;
                    shell::drag_out(&paths);
                    self.inject_release =
                        Some(ctx.input(|i| i.pointer.latest_pos()).unwrap_or_default());
                    ctx.request_repaint();
                }
            }
        }

        for a in actions {
            self.apply(a);
        }

        let t = &self.tabs[self.active];
        let title = format!(
            "{} — StarFile Explorer",
            if t.is_home() {
                self.loc_name(&t.path)
            } else {
                t.path.display().to_string()
            }
        );
        if title != self.last_title {
            crate::log_debug!("window: title -> {title:?}");
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        // Gömülü PDF/ses/video görüntüleyicisi yalnızca Hızlı Önizleme katmanında
        // görünür. Menü/dialog açıkken de gizlenir; alt pencere egui içeriğinin
        // üstünde kalır.
        let want = match (self.quick.is_some(), self.web_want.as_ref()) {
            (true, Some(w)) => Some(w.clone()),
            _ => None,
        };
        let allow = matches!(self.dialog, Dialog::None)
            && self.menu.is_none()
            && self.palette.is_none()
            && !ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        self.web.sync(self.hwnd, want.as_ref(), allow, ctx);
        self.web_want = None;
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        #[cfg(feature = "screenshot")]
        crate::screenshot::input_hook(raw);
        // OLE sürükleme / yerel menü fare bırakma olayını yuttu; egui'ye bildir
        if let Some(pos) = self.inject_release.take() {
            raw.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: raw.modifiers,
            });
            raw.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Secondary,
                pressed: false,
                modifiers: raw.modifiers,
            });
        }
    }

    /// Simge durumundaki (küçültülmüş) pencerenin geometrisi eframe tarafından bozuk
    /// kaydedilir: konum (-32000, -32000), boyut ~160×33 piksel. O anki kaydı atlayıp
    /// son geçerli pencere durumunu geri yazarak bir sonraki açılışın bozulmasını önler.
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if self.minimized {
            if let Some(prev) = &self.good_window {
                storage.set_string("window", prev.clone());
            }
            return;
        }
        if let Some(w) = storage.get_string("window") {
            self.good_window = Some(w);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        for t in self.tabs.iter_mut().chain(self.pane2.iter_mut()) {
            t.cancel_search();
        }
        self.save_config();
    }
}
