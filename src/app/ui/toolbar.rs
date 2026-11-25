//! Toolbar card and command row.

use crate::app::*;

impl App {
    /// Tek satır: [geri][ileri][yenile] │ [Yeni][Görünüm][Sırala][Bölünmüş][Daha fazla] │ [yol] [Ctrl+K]
    pub(crate) fn toolbar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let p = pal_of(ui);
        let dark = ui.visuals().dark_mode;
        egui::Frame::new()
            .fill(p.card)
            .stroke(p.card_stroke)
            .corner_radius(R_CARD)
            .shadow(egui::epaint::Shadow {
                offset: [0, 2],
                blur: 14,
                spread: 0,
                color: Color32::from_black_alpha(if dark { 64 } else { 16 }),
            })
            .inner_margin(egui::Margin {
                left: 8,
                right: 8,
                top: 5,
                bottom: 5,
            })
            .show(ui, |ui| {
                self.toolbar_row(ui, actions);
            });
    }

    /// Araç çubuğunun tek satırı: düğmeler, menüler, yol çubuğu, palet açıcı.
    pub(crate) fn toolbar_row(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let p = pal_of(ui);
        let (home, can_back, can_fwd, has_sel, cur, split_on) = {
            let t = &self.tabs[self.active];
            (
                t.is_home(),
                !t.back.is_empty(),
                !t.forward.is_empty(),
                !t.selected_entries().is_empty(),
                t.path.clone(),
                self.split,
            )
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.spacing_mut().button_padding = egui::vec2(9.0, 5.0);
            // Komut düğmeleri düz durur; üzerine gelince yuvarlak bir leke alır.
            {
                let style = ui.style_mut();
                let w = &mut style.visuals.widgets;
                for wv in [
                    &mut w.noninteractive,
                    &mut w.inactive,
                    &mut w.hovered,
                    &mut w.active,
                    &mut w.open,
                ] {
                    wv.bg_stroke = Stroke::NONE;
                    wv.corner_radius = CornerRadius::same(R_CTRL as u8);
                }
                w.noninteractive.bg_fill = Color32::TRANSPARENT;
                w.inactive.bg_fill = Color32::TRANSPARENT;
                w.hovered.bg_fill = p.hover;
                w.active.bg_fill = p.nav_sel;
                w.open.bg_fill = p.nav_sel;
            }

            let size = egui::vec2(32.0, 30.0);
            if flat_icon(ui, g::BACK, size, 16.0, can_back)
                .on_hover_text(crate::i18n::t("Geri (Alt+Sol ok)"))
                .clicked()
            {
                actions.push(Action::Back);
            }
            if flat_icon(ui, g::FORWARD, size, 16.0, can_fwd)
                .on_hover_text(crate::i18n::t("İleri (Alt+Sağ ok)"))
                .clicked()
            {
                actions.push(Action::Forward);
            }
            if flat_icon(ui, g::REFRESH, size, 16.0, true)
                .on_hover_text(crate::i18n::t("Yenile (F5)"))
                .clicked()
            {
                actions.push(Action::Refresh);
            }
            ui.add_space(7.0);

            // Etiketli menü düğmesi (Yeni, Görünüm, Sırala, Bölünmüş)
            let menu_btn = |ui: &mut egui::Ui, glyph: &str, text: &str, enabled: bool| {
                let job = glyph_job(ui, glyph, None, text, true);
                egui::Button::new(job)
                    .min_size(egui::vec2(0.0, 30.0))
                    .sense(if enabled {
                        Sense::click()
                    } else {
                        Sense::hover()
                    })
            };

            // Yeni
            {
                let b = menu_btn(ui, g::NEW, crate::i18n::t("Yeni"), !home);
                egui::menu::menu_custom_button(ui, b, |ui| {
                    for (i, k) in newfile::KINDS.iter().enumerate() {
                        let label = if i == 0 {
                            crate::i18n::t("Klasör          Ctrl+Shift+N")
                        } else {
                            crate::i18n::t(k.label_key)
                        };
                        if ui.button(icon_label(ui, k.emoji, k.tint, label)).clicked() {
                            actions.push(Action::New(i));
                            ui.close_menu();
                        }
                    }
                });
            }

            // Görünüm
            {
                let view_glyph = if self.view_level == 0 {
                    g::LIST
                } else {
                    g::TILES
                };
                let b = menu_btn(ui, view_glyph, crate::i18n::t("Görünüm"), true);
                let view_resp = ui.add(b);
                if view_resp.clicked() {
                    if self.menu.is_some() {
                        // Açık menüyü kapat (tekrar tıklama, sağ tık menü dahil)
                        self.menu = None;
                    } else {
                        let mut acts = Vec::new();
                        let m = self.build_view_menu(view_resp.rect.left_bottom(), &mut acts);
                        self.menu = Some(MenuState {
                            menu: m,
                            actions: acts,
                            target: MenuTarget::Background {
                                folder: cur.clone(),
                                in_search: false,
                            },
                        });
                    }
                }
            }

            // Sırala
            {
                let sort_names = [
                    (SortKey::Name, crate::i18n::t("Ad")),
                    (SortKey::Modified, crate::i18n::t("Değiştirme tarihi")),
                    (SortKey::Type, crate::i18n::t("Tür")),
                    (SortKey::Size, crate::i18n::t("Boyut")),
                ];
                let b = menu_btn(ui, g::SORT, crate::i18n::t("Sırala"), true);
                egui::menu::menu_custom_button(ui, b, |ui| {
                    for (k, n) in sort_names {
                        if ui.radio(self.sort == k, n).clicked() {
                            if self.sort != k {
                                actions.push(Action::Sort(k));
                            }
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    if ui.radio(self.asc, crate::i18n::t("Artan")).clicked() {
                        self.asc = true;
                        self.remember_view();
                        self.mark_views_dirty();
                        ui.close_menu();
                    }
                    if ui.radio(!self.asc, crate::i18n::t("Azalan")).clicked() {
                        self.asc = false;
                        self.remember_view();
                        self.mark_views_dirty();
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.add_enabled_ui(!home, |ui| {
                        ui.menu_button(crate::i18n::t("Grupla"), |ui| {
                            let on = self.grouped.contains(&cur);
                            if ui.radio(on, crate::i18n::t("Değiştirme tarihi")).clicked() {
                                if !on {
                                    self.grouped.push(cur.clone());
                                }
                                self.remember_view();
                                self.mark_views_dirty();
                                ui.close_menu();
                            }
                            if ui.radio(!on, crate::i18n::t("(Yok)")).clicked() {
                                self.grouped.retain(|g| g != &cur);
                                self.remember_view();
                                self.mark_views_dirty();
                                ui.close_menu();
                            }
                        });
                    });
                });
            }

            // Bölünmüş görünüm: menüsüz, tek tıkla aç/kapat. Etkinken seçili görünür.
            {
                let b = menu_btn(ui, g::PANE, crate::i18n::t("Bölünmüş"), true).selected(split_on);
                if ui
                    .add(b)
                    .on_hover_text(crate::i18n::t("Bölünmüş görünüm"))
                    .clicked()
                {
                    actions.push(Action::ToggleSplit);
                }
            }

            // Daha fazla
            {
                let more = egui::Button::new(fl(g::MORE, 16.0)).min_size(egui::vec2(32.0, 30.0));
                egui::menu::menu_custom_button(ui, more, |ui| {
                    ui.add_enabled_ui(!home, |ui| {
                        if ui
                            .button(crate::i18n::t("Tümünü seç            Ctrl+A"))
                            .clicked()
                        {
                            actions.push(Action::SelectAll);
                            ui.close_menu();
                        }
                        if ui
                            .button(crate::i18n::t("Hiçbirini seçme        Esc"))
                            .clicked()
                        {
                            actions.push(Action::SelectNone);
                            ui.close_menu();
                        }
                        if ui.button(crate::i18n::t("Seçimi tersine çevir")).clicked() {
                            actions.push(Action::InvertSelection);
                            ui.close_menu();
                        }
                    });
                    ui.separator();
                    if ui
                        .add_enabled(
                            !self.undo.is_empty(),
                            egui::Button::new(crate::i18n::t("Geri al                   Ctrl+Z")),
                        )
                        .clicked()
                    {
                        actions.push(Action::Undo);
                        ui.close_menu();
                    }
                    ui.add_enabled_ui(!home, |ui| {
                        if ui.button(crate::i18n::t("Terminalde aç")).clicked() {
                            actions.push(Action::Terminal(cur.clone()));
                            ui.close_menu();
                        }
                        ui.separator();
                        ui.add_enabled_ui(has_sel, |ui| {
                            let paths = self.tabs[self.active].selected_paths();
                            if ui.button(crate::i18n::t("Şuraya kopyala…")).clicked() {
                                actions.push(Action::PickDest {
                                    paths: paths.clone(),
                                    cut: false,
                                });
                                ui.close_menu();
                            }
                            if ui.button(crate::i18n::t("Şuraya taşı…")).clicked() {
                                actions.push(Action::PickDest { paths, cut: true });
                                ui.close_menu();
                            }
                        });
                        if ui
                            .button(crate::i18n::t("Klasör boyutlarını hesapla"))
                            .clicked()
                        {
                            actions.push(Action::CalcSize);
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                has_sel,
                                egui::Button::new(crate::i18n::t("Toplu yeniden adlandır…")),
                            )
                            .clicked()
                        {
                            actions.push(Action::BatchRename);
                            ui.close_menu();
                        }
                        if ui
                            .button(crate::i18n::t("Hızlı erişime sabitle   Ctrl+D"))
                            .clicked()
                        {
                            actions.push(Action::AddBookmark(cur.clone()));
                            ui.close_menu();
                        }
                        let open_label = if cfg!(windows) {
                            "Explorer'da aç"
                        } else {
                            "Dosya yöneticisinde aç"
                        };
                        if ui.button(crate::i18n::t(open_label)).clicked() {
                            #[cfg(windows)]
                            let _ = std::process::Command::new("explorer.exe").arg(&cur).spawn();
                            #[cfg(not(windows))]
                            let _ = open::that_detached(&cur);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .button(crate::i18n::t("Özellikler              Alt+Enter"))
                            .clicked()
                        {
                            let target = self.tabs[self.active]
                                .selected_paths()
                                .into_iter()
                                .next()
                                .unwrap_or(cur.clone());
                            actions.push(Action::Properties(target));
                            ui.close_menu();
                        }
                    });
                    if ui
                        .button(crate::i18n::t("Klavye kısayolları      F1"))
                        .clicked()
                    {
                        self.dialog = Dialog::Help;
                        ui.close_menu();
                    }
                });
            }

            // Yol çubuğu: kalan alanı kaplar
            let launcher_w = 116.0;
            let path_w = (ui.available_width() - launcher_w - 8.0).max(140.0);
            ui.allocate_ui_with_layout(
                egui::vec2(path_w, 30.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    self.address_bar(ui, actions);
                },
            );

            // Komut paleti: yol çubuğunun yanındaki normal düğme ("Ctrl + K")
            let launcher = egui::Button::new(glyph_job(ui, g::SEARCH, None, "Ctrl + K", false))
                .min_size(egui::vec2(launcher_w, 30.0));
            if ui
                .add(launcher)
                .on_hover_text(crate::i18n::t("Komut paletini aç (Ctrl+K)"))
                .clicked()
            {
                actions.push(Action::TogglePalette);
            }
        });

        // Etkin arama ve sorgu çipleri (ext:pdf, size:>1mb, -taslak ...): tek tıkla kaldırılır
        let active_query = self.tabs[self.active]
            .search
            .as_ref()
            .map(|search| search.query.clone());
        let chips = Query::parse(&self.tabs[self.active].filter).chips;
        if active_query.is_some() || !chips.is_empty() {
            let p = pal_of(ui);
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.add_space(6.0);
                if let Some(query) = &active_query {
                    let text = RichText::new(format!("🔍 {query}  ✕")).size(text_size(12.0));
                    let btn = egui::Button::new(text)
                        .fill(p.field)
                        .stroke(p.field_stroke)
                        .corner_radius(R_CTRL)
                        .min_size(egui::vec2(0.0, 22.0));
                    if ui
                        .add(btn)
                        .on_hover_text(crate::i18n::t("Temizle (Esc)"))
                        .clicked()
                    {
                        actions.push(Action::ExitSearch);
                    }
                }
                for (i, c) in chips.iter().enumerate() {
                    let text = RichText::new(format!("{}  ✕", c.token)).size(text_size(12.0));
                    let btn = egui::Button::new(text)
                        .fill(p.field)
                        .stroke(p.field_stroke)
                        .corner_radius(R_CTRL)
                        .min_size(egui::vec2(0.0, 20.0));
                    if ui
                        .add(btn)
                        .on_hover_text(crate::i18n::t("Filtreyi kaldır"))
                        .clicked()
                    {
                        actions.push(Action::RemoveChip(i));
                    }
                }
            });
        }
    }
}
