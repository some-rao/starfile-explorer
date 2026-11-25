//! Subdirectory cache, location names/icons, and window controls.

#[cfg(not(windows))]
use std::time::{Duration, Instant};

use crate::app::*;

impl App {
    pub(crate) fn subdirs_cached(&mut self, dir: &Path) -> Arc<[PathBuf]> {
        if let Some(v) = self.subdirs.get(dir) {
            return v.clone();
        }
        if self.subdirs_pending.insert(dir.to_path_buf()) {
            let (dir, hidden, tx, ctx) = (
                dir.to_path_buf(),
                self.show_hidden,
                self.subdirs_tx.clone(),
                self.ctx.clone(),
            );
            std::thread::spawn(move || {
                let v = list_subdirs(&dir, hidden);
                let _ = tx.send((dir, hidden, v));
                ctx.request_repaint();
            });
        }
        Arc::from([])
    }

    pub(crate) fn poll_subdirs(&mut self) {
        while let Ok((dir, hidden, v)) = self.subdirs_rx.try_recv() {
            self.subdirs_pending.remove(&dir);
            // Gizli öğe ayarı bu arada değiştiyse sonuç eskidir; bir sonraki istekte yeniden okunur
            if hidden == self.show_hidden {
                self.subdirs.insert(dir, v.into());
            }
        }
    }

    /// Explorer'ın gösterdiği ad: Giriş, Bu bilgisayar, sürücü etiketi, bilinen klasör adı ya da klasör adı
    pub(crate) fn loc_name(&self, p: &Path) -> String {
        if p.as_os_str().is_empty() {
            return crate::i18n::t("Giriş").into();
        }
        if p.as_os_str() == THIS_PC {
            return crate::i18n::t("Bu bilgisayar").into();
        }
        if p.as_os_str() == crate::tab::GALLERY {
            return crate::i18n::t("Galeri").into();
        }
        if p.parent().is_none() {
            if let Some(d) = self.drives.lock().unwrap().iter().find(|d| d.root == p) {
                return d.label.clone();
            }
        }
        if let Some((_, n, _)) = self.known.iter().find(|(_, _, k)| k == p) {
            return n.to_string();
        }
        path_label(p)
    }

    /// Konumun ikonu için Shell yolu (Giriş/Bu bilgisayar dahil)
    pub(crate) fn loc_icon(p: &Path) -> PathBuf {
        if p.as_os_str().is_empty() {
            PathBuf::from(HOME_SHELL)
        } else {
            p.to_path_buf()
        }
    }

    /// Pencereyi büyütür/geri getirir.
    ///
    /// Windows'ta `ShowWindow` kullanılır; DWM animasyonu görünmez çerçeve
    /// stilleri sayesinde çalışır (bkz. `shell::toggle_maximize`). Diğer
    /// platformlarda `hwnd` yoktur, bu yüzden durum egui/winit üzerinden
    /// değiştirilir; animasyonu pencere yöneticisi belirler.
    pub(crate) fn toggle_maximize(&mut self, maximized: bool) {
        #[cfg(windows)]
        if let Some(hwnd) = self.hwnd {
            shell::toggle_maximize(hwnd, maximized);
            return;
        }
        self.mark_window_transition();
        self.ctx
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }

    /// Pencereyi görev çubuğuna küçültür.
    pub(crate) fn minimize(&mut self) {
        #[cfg(windows)]
        if let Some(hwnd) = self.hwnd {
            shell::minimize_window(hwnd);
        }
        // Her platformda egui'ye de bildirilir: `App::update` simge durumunu
        // buradan okuyup pencere geometrisini kaydeder. Windows'ta winit'in
        // yapacağı ikinci `SW_MINIMIZE` etkisizdir; Linux'ta tek yol budur.
        self.mark_window_transition();
        self.ctx
            .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }

    /// Pencere yöneticisinin geçişi boyunca arayüzü akıcı tutar: egui'yi
    /// yeniden çizdirir ve ikon/klasör arka planlarını bir süre erteler.
    #[cfg(not(windows))]
    fn mark_window_transition(&mut self) {
        self.window_transition_until = Instant::now() + Duration::from_millis(260);
        self.ctx.request_repaint();
    }

    #[cfg(windows)]
    fn mark_window_transition(&mut self) {
        let _ = self;
    }

}
