//! Tab strip.

use crate::app::*;

impl App {
    pub(crate) fn tab_bar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let accent = self.accent;
        let p = pal_of(ui);
        // Başlık çubuğu: boş yerden sürükleyince pencere taşınır, çift tıklayınca büyür/küçülür.
        // Önce kaydedilir ki üstüne gelen sekmeler ve düğmeler tıklamayı alsın.
        // Sürükleme alanı sekmelerin üstündeki cam boşluğu da kapsar.
        let bar = Rect::from_min_max(
            egui::pos2(ui.max_rect().left(), ui.max_rect().top() - TAB_GAP),
            ui.max_rect().max,
        );
        let maximized = self
            .hwnd
            .map(shell::is_maximized)
            .unwrap_or_else(|| ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false)));
        let drag = ui.interact(bar, egui::Id::new("title_drag"), Sense::click_and_drag());
        if drag.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            self.toggle_maximize(maximized);
        }
        let n = self.tabs.len();
        // Explorer'da sekme en fazla ~236 px; sığmazsa daralır
        let tab_w = ((bar.width() - 46.0 * 3.0 - 60.0) / n as f32).clamp(60.0, 236.0);
        let tab_h = title_h() - 2.0;
        // Vurgu rengi açıksa koyu, koyuysa beyaz yazı: etkin sekmede okunabilirlik
        let a = accent.to_array();
        let lum = 0.299 * a[0] as f32 + 0.587 * a[1] as f32 + 0.114 * a[2] as f32;
        let on_accent = if lum > 150.0 {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        ui.with_layout(Layout::left_to_right(Align::Max), |ui| {
            ui.set_min_height(title_h());
            ui.spacing_mut().item_spacing.x = 0.0;
            for i in 0..n {
                let active = i == self.active;
                let (title, path) = {
                    let t = &self.tabs[i];
                    let title = if t.search.is_some() {
                        t.title()
                    } else {
                        self.loc_name(&t.path)
                    };
                    (title, t.path.clone())
                };
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(tab_w, tab_h), Sense::click());
                let painter = ui.painter().clone();
                let radius = CornerRadius {
                    nw: 6,
                    ne: 6,
                    sw: 0,
                    se: 0,
                };
                if active {
                    // Etkin sekme: vurgu dolgusu; üst köşeleri yuvarlak, alta yaslı
                    painter.rect_filled(rect, radius, accent);
                } else if resp.hovered() {
                    painter.rect_filled(rect, radius, p.hover);
                }
                let icon = Rect::from_center_size(
                    egui::pos2(rect.left() + 20.0, rect.center().y),
                    Vec2::splat(16.0),
                );
                if path.as_os_str() == THIS_PC || path.as_os_str().is_empty() || path.is_absolute()
                {
                    draw_icon(
                        &painter,
                        &mut self.images,
                        &Self::loc_icon(&path),
                        true,
                        "",
                        icon,
                    );
                }
                // Kapat düğmesi
                let close_rect = Rect::from_center_size(
                    egui::pos2(rect.right() - 20.0, rect.center().y),
                    egui::vec2(28.0, 24.0),
                );
                let close = ui
                    .interact(close_rect, egui::Id::new(("tab_close", i)), Sense::click())
                    .on_hover_text(crate::i18n::t("Sekmeyi kapat (Ctrl+W)"));
                if close.hovered() {
                    let bg = if active {
                        Color32::from_white_alpha(48)
                    } else {
                        p.nav_sel
                    };
                    painter.rect_filled(close_rect, 4.0, bg);
                }
                let fg = if active { on_accent } else { p.text };
                painter.text(
                    close_rect.center(),
                    Align2::CENTER_CENTER,
                    g::CLOSE,
                    fluent_font(10.0),
                    fg,
                );
                if close.clicked() {
                    actions.push(Action::CloseTab(i));
                }
                let text_w = (close_rect.left() - 4.0) - (icon.right() + 10.0);
                let mut job = egui::text::LayoutJob::simple_singleline(title, ui_font(14.0), fg);
                job.wrap = egui::text::TextWrapping::truncate_at_width(text_w.max(10.0));
                let galley = painter.layout_job(job);
                painter.galley(
                    egui::pos2(icon.right() + 10.0, rect.center().y - galley.size().y / 2.0),
                    galley,
                    fg,
                );

                if resp.clicked() {
                    self.active = i;
                }
                if resp.middle_clicked() {
                    actions.push(Action::CloseTab(i));
                }
                // Sürüklerken sekmenin üzerine gelince o sekmeye geç (Explorer gibi)
                if resp.dnd_hover_payload::<DragPaths>().is_some() && !active {
                    self.active = i;
                }
                if !crate::tab::is_virtual(&path) {
                    drop_target(ui, &resp, &path, accent, actions);
                }
                let tip = if path.as_os_str().is_empty() || path.as_os_str() == THIS_PC {
                    self.loc_name(&path)
                } else {
                    path.display().to_string()
                };
                resp.on_hover_text(tip).context_menu(|ui| {
                    if ui.button(crate::i18n::t("Sekmeyi çoğalt")).clicked() {
                        actions.push(Action::NewTab(path.clone()));
                        ui.close_menu();
                    }
                    if ui.button(crate::i18n::t("Yeni pencerede aç")).clicked() {
                        let _ = std::env::current_exe()
                            .map(|exe| std::process::Command::new(exe).arg(&path).spawn());
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(crate::i18n::t("Sekmeyi kapat")).clicked() {
                        actions.push(Action::CloseTab(i));
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(
                            n > 1,
                            egui::Button::new(crate::i18n::t("Diğer sekmeleri kapat")),
                        )
                        .clicked()
                    {
                        for k in (0..n).rev().filter(|&k| k != i) {
                            actions.push(Action::CloseTab(k));
                        }
                        ui.close_menu();
                    }
                });
            }
            ui.add_space(6.0);
            let plus = ui
                .allocate_ui_with_layout(
                    egui::vec2(40.0, tab_h),
                    Layout::left_to_right(Align::Center),
                    |ui| flat_icon(ui, g::ADD, egui::vec2(40.0, 30.0), 12.0, true),
                )
                .inner;
            if plus
                .on_hover_text(crate::i18n::t("Yeni sekme (Ctrl+T)"))
                .clicked()
            {
                actions.push(Action::NewTab(PathBuf::new()));
            }
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if caption_button(ui, Caption::Close).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
                let (kind, tip) = if maximized {
                    (Caption::Restore, crate::i18n::t("Geri getir"))
                } else {
                    (Caption::Maximize, crate::i18n::t("Ekranı kapla"))
                };
                if caption_button(ui, kind).on_hover_text(tip).clicked() {
                    self.toggle_maximize(maximized);
                }
                if caption_button(ui, Caption::Minimize)
                    .on_hover_text(crate::i18n::t("Simge durumuna küçült"))
                    .clicked()
                {
                    self.minimize();
                }
            });
        });
    }
}
