//! Navigation sidebar, Home page, and This PC page.

use crate::app::*;

impl App {

    pub(crate) fn nav_row(
        &mut self,
        ui: &mut egui::Ui,
        depth: usize,
        expand: Option<bool>,
        icon: &Path,
        label: &str,
        selected: bool,
        pinned: bool,
    ) -> (egui::Response, bool) {
        let p = pal_of(ui);
        // Satır yüksekliği yazı boyutundan türer: 19 px metinde 34 px (Explorer'la aynı
        // ferahlık), 12 px metinde 26 px. Sabit 24 px metni sıkıştırıyordu.
        let row_h = text_size(14.0) + 15.0;
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), Sense::click());
        let painter = ui.painter().clone();
        let bg = rect.shrink2(egui::vec2(3.0, 0.0));
        if selected {
            painter.rect_filled(bg, R_CTRL, p.nav_sel);
        } else if resp.hovered() {
            painter.rect_filled(bg, R_CTRL, p.hover);
        }
        let x0 = rect.left() + 16.0 * depth as f32;
        let mut toggled = false;
        if let Some(open) = expand {
            let cr = Rect::from_center_size(
                egui::pos2(x0 + 13.0, rect.center().y),
                egui::vec2(18.0, 24.0),
            );
            let r = ui.interact(cr, ui.id().with(("nav_tog", icon, depth)), Sense::click());
            toggled = r.clicked();
            let c = if r.hovered() { p.text } else { p.weak };
            painter.text(
                cr.center(),
                Align2::CENTER_CENTER,
                if open {
                    g::CHEVRON_DOWN
                } else {
                    g::CHEVRON_RIGHT
                },
                fluent_font(9.0),
                c,
            );
        }
        let icon_rect =
            Rect::from_center_size(egui::pos2(x0 + 34.0, rect.center().y), Vec2::splat(16.0));
        draw_icon(&painter, &mut self.images, icon, true, "", icon_rect);
        let right = if pinned {
            rect.right() - 24.0
        } else {
            rect.right() - 6.0
        };
        let mut job =
            egui::text::LayoutJob::simple_singleline(label.to_string(), ui_font(14.0), p.text);
        job.wrap = egui::text::TextWrapping::truncate_at_width((right - (x0 + 46.0)).max(10.0));
        let galley = painter.layout_job(job);
        painter.galley(
            egui::pos2(x0 + 46.0, rect.center().y - galley.size().y / 2.0),
            galley,
            p.text,
        );
        if pinned {
            painter.text(
                egui::pos2(rect.right() - 14.0, rect.center().y),
                Align2::CENTER_CENTER,
                g::PIN,
                fluent_font(12.0),
                p.weak,
            );
        }
        (resp, toggled)
    }

    pub(crate) fn tree_node(
        &mut self,
        ui: &mut egui::Ui,
        depth: usize,
        path: &Path,
        label: &str,
        actions: &mut Vec<Action>,
    ) {
        let current = self.tabs[self.active].path.clone();
        let accent = self.accent;
        let open = self.tree_open.contains(path);
        let (r, toggled) = self.nav_row(ui, depth, Some(open), path, label, current == path, false);
        if toggled || r.double_clicked() {
            if open {
                self.tree_open.remove(path);
            } else {
                self.tree_open.insert(path.to_path_buf());
            }
        }
        if r.clicked() {
            actions.push(Action::Navigate(path.to_path_buf()));
        }
        if r.middle_clicked() {
            actions.push(Action::NewTab(path.to_path_buf()));
        }
        drop_target(ui, &r, path, accent, actions);
        let p = path.to_path_buf();
        r.on_hover_text(path.display().to_string())
            .context_menu(|ui| {
                if ui.button(crate::i18n::t("Aç")).clicked() {
                    actions.push(Action::Navigate(p.clone()));
                    ui.close_menu();
                }
                if ui.button(crate::i18n::t("Yeni sekmede aç")).clicked() {
                    actions.push(Action::NewTab(p.clone()));
                    ui.close_menu();
                }
                if ui.button(crate::i18n::t("Hızlı erişime sabitle")).clicked() {
                    actions.push(Action::AddBookmark(p.clone()));
                    ui.close_menu();
                }
                if ui.button(crate::i18n::t("Özellikler")).clicked() {
                    actions.push(Action::Properties(p.clone()));
                    ui.close_menu();
                }
            });
        if open {
            let children = self.subdirs_cached(path);
            for c in children.iter().take(2000) {
                let l = path_label(c);
                self.tree_node(ui, depth + 1, c, &l, actions);
            }
        }
    }

    /// Kart yüzeyi: yuvarlatılmış, temaya göre kenarlıklı yüzey.
    pub(crate) fn card_surface(ui: &egui::Ui, rect: Rect) {
        let p = pal_of(ui);
        ui.painter().rect_filled(rect, R_CARD, p.card);
        if !ui.visuals().dark_mode {
            ui.painter()
                .rect_stroke(rect, R_CARD, p.card_stroke, egui::StrokeKind::Inside);
        }
    }

    /// Kenar çubuğu kartı: hızlı erişim ve klasör ağacı yuvarlatılmış bir yüzeyde.
    pub(crate) fn sidebar_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let rect = ui.available_rect_before_wrap();
        Self::card_surface(ui, rect);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink(4.0))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        self.sidebar(&mut child, actions);
    }

    /// İçerik kartı: dosya listesi (veya ana sayfa) yuvarlatılmış bir yüzeyde.
    pub(crate) fn content_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let rect = ui.available_rect_before_wrap();
        Self::card_surface(ui, rect);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink(4.0))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        if self.split {
            self.split_area(&mut child, actions);
        } else {
            self.pane_body(&mut child, actions);
        }
    }

    pub(crate) fn sidebar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let accent = self.accent;
        let current = self.tabs[self.active].path.clone();
        let line = pal_of(ui).line;
        let separator = |ui: &mut egui::Ui| {
            let (r, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), (18.0 * text_factor()).round()),
                Sense::hover(),
            );
            ui.painter().hline(
                r.left() + 12.0..=r.right() - 12.0,
                r.center().y,
                Stroke::new(1.0_f32, line),
            );
        };
        egui::ScrollArea::vertical()
            .id_salt("nav_scroll")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = (2.0 * text_factor()).round();
                ui.add_space(6.0 * text_factor());
                let (r, _) = self.nav_row(
                    ui,
                    0,
                    None,
                    Path::new(HOME_SHELL),
                    crate::i18n::t("Giriş"),
                    current.as_os_str().is_empty(),
                    false,
                );
                if r.clicked() {
                    actions.push(Action::Navigate(PathBuf::new()));
                }
                let gallery = PathBuf::from(crate::tab::GALLERY);
                let (r, _) = self.nav_row(
                    ui,
                    0,
                    None,
                    &gallery,
                    crate::i18n::t("Galeri"),
                    current == gallery,
                    false,
                );
                if r.clicked() {
                    actions.push(Action::Navigate(gallery.clone()));
                }
                if r.middle_clicked() {
                    actions.push(Action::NewTab(gallery.clone()));
                }
                separator(ui);

                // Hızlı erişim: sabitlenmiş klasörler (iğneli) + sık kullanılanlar
                let mut items: Vec<(PathBuf, String, bool)> = self
                    .known
                    .iter()
                    .map(|(_, n, p)| (p.clone(), n.to_string(), true))
                    .collect();
                for b in &self.bookmarks {
                    items.push((b.clone(), path_label(b), true));
                }
                let frequent: Vec<PathBuf> = self
                    .recent
                    .iter()
                    .filter(|p| {
                        !crate::tab::is_virtual(p)
                            && p.parent().is_some()
                            && !items.iter().any(|(q, _, _)| q == *p)
                            && Some(*p) != dirs::home_dir().as_ref()
                    })
                    .take(4)
                    .cloned()
                    .collect();
                items.extend(frequent.into_iter().map(|p| {
                    let n = path_label(&p);
                    (p, n, false)
                }));
                let pinned_bookmarks = self.bookmarks.clone();
                for (p, name, pinned) in items {
                    let (r, _) = self.nav_row(ui, 0, None, &p, &name, current == p, pinned);
                    if r.clicked() {
                        actions.push(Action::Navigate(p.clone()));
                    }
                    if r.middle_clicked() {
                        actions.push(Action::NewTab(p.clone()));
                    }
                    drop_target(ui, &r, &p, accent, actions);
                    let is_bookmark = pinned_bookmarks.contains(&p);
                    r.on_hover_text(p.display().to_string()).context_menu(|ui| {
                        if ui.button(crate::i18n::t("Yeni sekmede aç")).clicked() {
                            actions.push(Action::NewTab(p.clone()));
                            ui.close_menu();
                        }
                        if is_bookmark {
                            if ui
                                .button(crate::i18n::t("Hızlı erişimden kaldır"))
                                .clicked()
                            {
                                actions.push(Action::RemoveBookmark(p.clone()));
                                ui.close_menu();
                            }
                        } else if !pinned {
                            if ui.button(crate::i18n::t("Hızlı erişime sabitle")).clicked() {
                                actions.push(Action::AddBookmark(p.clone()));
                                ui.close_menu();
                            }
                        }
                        if ui.button(crate::i18n::t("Özellikler")).clicked() {
                            actions.push(Action::Properties(p.clone()));
                            ui.close_menu();
                        }
                    });
                }
                separator(ui);

                let pc = PathBuf::from(THIS_PC);
                let open = self.tree_open.contains(&pc);
                let (r, toggled) = self.nav_row(
                    ui,
                    0,
                    Some(open),
                    &pc,
                    crate::i18n::t("Bu bilgisayar"),
                    current == pc,
                    false,
                );
                if toggled || r.double_clicked() {
                    if open {
                        self.tree_open.remove(&pc);
                    } else {
                        self.tree_open.insert(pc.clone());
                    }
                }
                if r.clicked() {
                    actions.push(Action::Navigate(pc.clone()));
                }
                if open {
                    let drives = self.drives.lock().unwrap().clone();
                    for d in drives {
                        self.tree_node(ui, 1, &d.root, &d.label, actions);
                    }
                }
                if cfg!(windows) {
                    let (r, toggled) = self.nav_row(
                        ui,
                        0,
                        Some(false),
                        Path::new(NETWORK_SHELL),
                        crate::i18n::t("Ağ"),
                        false,
                        false,
                    );
                    if r.clicked() || toggled {
                        let _ = std::process::Command::new("explorer.exe")
                            .arg(format!("shell:{NETWORK_SHELL}"))
                            .spawn();
                    }
                    r.on_hover_text(crate::i18n::t("Ağ, Windows Dosya Gezgini'nde açılır"));
                }
                // Windows 11'deki "Linux" düğümü: kurulu WSL dağıtımları
                if cfg!(windows) {
                    let linux = crate::wsl::distros();
                    if !linux.is_empty() {
                        separator(ui);
                        let key = Path::new(r"\\wsl.localhost");
                        let open = self.tree_open.contains(key);
                        let (r, toggled) = self.nav_row(
                            ui,
                            0,
                            Some(open),
                            &linux[0].root,
                            crate::i18n::t("Linux"),
                            false,
                            false,
                        );
                        if toggled || r.clicked() {
                            if open {
                                self.tree_open.remove(key);
                            } else {
                                self.tree_open.insert(key.to_path_buf());
                            }
                        }
                        r.on_hover_text(key.display().to_string());
                        if open {
                            for d in &linux {
                                let (r, _) = self.nav_row(
                                    ui,
                                    1,
                                    None,
                                    &d.root,
                                    &d.name,
                                    current == d.root,
                                    false,
                                );
                                if r.clicked() {
                                    actions.push(Action::Navigate(d.root.clone()));
                                }
                                if r.middle_clicked() {
                                    actions.push(Action::NewTab(d.root.clone()));
                                }
                                r.on_hover_text(d.root.display().to_string());
                            }
                        }
                    }
                }
                ui.add_space(8.0);
            });
    }

    /// Açılıp kapanabilen grup başlığı (Giriş/Bu bilgisayar sayfaları için)
    pub(crate) fn page_group(&mut self, ui: &mut egui::Ui, key: &str, label: &str) -> bool {
        // Kimlik bölmeye özeldir (bkz. `split_area`): iki bölme de Giriş sayfasındaysa
        // aynı kimlik çakışır ve egui kırmızı uyarı çizer.
        let id = egui::Id::new(("page_group", self.pane_no, key));
        let open = !ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 28.0), Sense::hover());
        if group_header(
            ui,
            rect.with_max_x(rect.left() + 260.0),
            label,
            open,
            id.with("h"),
        )
        .clicked()
        {
            ui.ctx().data_mut(|d| d.insert_temp(id, open));
        }
        open
    }

    pub(crate) fn home_page(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let accent = self.accent;
        let p = pal_of(ui);
        egui::ScrollArea::vertical()
            .id_salt(("home_scroll", self.pane_no))
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add_space(6.0);
                if self.page_group(ui, "quick", crate::i18n::t("Hızlı erişim")) {
                    let mut tiles: Vec<(PathBuf, String, bool)> = self
                        .known
                        .iter()
                        .map(|(_, n, p)| (p.clone(), n.to_string(), false))
                        .collect();
                    tiles.extend(
                        self.bookmarks
                            .iter()
                            .map(|b| (b.clone(), path_label(b), true)),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                        ui.add_space(10.0);
                        for (path, name, pinned) in tiles {
                            let (rect, resp) =
                                ui.allocate_exact_size(egui::vec2(250.0, 62.0), Sense::click());
                            if resp.hovered() {
                                ui.painter().rect_filled(rect, R_CTRL, p.hover);
                            }
                            let icon = Rect::from_min_size(
                                rect.left_top() + egui::vec2(8.0, 7.0),
                                Vec2::splat(48.0),
                            );
                            draw_icon(ui.painter(), &mut self.images, &path, true, "", icon);
                            let x = icon.right() + 10.0;
                            ui.painter().text(
                                egui::pos2(x, rect.center().y - 9.0),
                                Align2::LEFT_CENTER,
                                short(&name, 26),
                                ui_font(14.0),
                                p.text,
                            );
                            let sub = if pinned {
                                crate::i18n::t("Sabitlendi").to_string()
                            } else {
                                crate::i18n::t("Bu bilgisayar").to_string()
                            };
                            ui.painter().text(
                                egui::pos2(x, rect.center().y + 10.0),
                                Align2::LEFT_CENTER,
                                sub,
                                ui_font(12.0),
                                p.weak,
                            );
                            if resp.clicked() || resp.double_clicked() {
                                actions.push(Action::Navigate(path.clone()));
                            }
                            if resp.middle_clicked() {
                                actions.push(Action::NewTab(path.clone()));
                            }
                            drop_target(ui, &resp, &path, accent, actions);
                            resp.on_hover_text(path.display().to_string())
                                .context_menu(|ui| {
                                    if ui.button(crate::i18n::t("Yeni sekmede aç")).clicked() {
                                        actions.push(Action::NewTab(path.clone()));
                                        ui.close_menu();
                                    }
                                    if pinned
                                        && ui
                                            .button(crate::i18n::t("Hızlı erişimden kaldır"))
                                            .clicked()
                                    {
                                        actions.push(Action::RemoveBookmark(path.clone()));
                                        ui.close_menu();
                                    }
                                });
                        }
                    });
                    ui.add_space(10.0);
                }

                let recent: Vec<PathBuf> = self
                    .recent
                    .iter()
                    .filter(|p| !crate::tab::is_virtual(p))
                    .take(20)
                    .cloned()
                    .collect();
                if !recent.is_empty() && self.page_group(ui, "recent", crate::i18n::t("Son")) {
                    for path in &recent {
                        let (rect, r) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 30.0),
                            Sense::click(),
                        );
                        if r.hovered() {
                            ui.painter().rect_filled(
                                rect.shrink2(egui::vec2(4.0, 0.0)),
                                4.0,
                                p.hover,
                            );
                        }
                        let icon = Rect::from_center_size(
                            egui::pos2(rect.left() + 30.0, rect.center().y),
                            Vec2::splat(20.0),
                        );
                        draw_icon(ui.painter(), &mut self.images, path, true, "", icon);
                        ui.painter().text(
                            egui::pos2(rect.left() + 50.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            self.loc_name(path),
                            ui_font(14.0),
                            p.text,
                        );
                        let parent = path
                            .parent()
                            .map(|x| x.display().to_string())
                            .unwrap_or_default();
                        ui.painter().text(
                            egui::pos2(
                                rect.left() + 50.0 + (rect.width() * 0.4).max(260.0),
                                rect.center().y,
                            ),
                            Align2::LEFT_CENTER,
                            parent,
                            ui_font(14.0),
                            p.weak,
                        );
                        if r.clicked() || r.double_clicked() {
                            actions.push(Action::Navigate(path.clone()));
                        }
                        if r.middle_clicked() {
                            actions.push(Action::NewTab(path.clone()));
                        }
                        let pp = path.clone();
                        r.context_menu(|ui| {
                            if ui.button(crate::i18n::t("Yeni sekmede aç")).clicked() {
                                actions.push(Action::NewTab(pp.clone()));
                                ui.close_menu();
                            }
                            if ui.button(crate::i18n::t("Son listesini temizle")).clicked() {
                                self.recent.clear();
                                ui.close_menu();
                            }
                        });
                    }
                }
                ui.add_space(20.0);
            });
    }

    /// "Bu bilgisayar": Cihazlar ve sürücüler
    pub(crate) fn pc_page(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let accent = self.accent;
        let p = pal_of(ui);
        egui::ScrollArea::vertical()
            .id_salt(("pc_scroll", self.pane_no))
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add_space(6.0);
                if self.page_group(ui, "drives", crate::i18n::t("Cihazlar ve sürücüler")) {
                    // Yazarken sürücüleri süz; Enter tüm sürücülerde arar
                    let q = Query::parse(&self.tabs[self.active].filter);
                    let pat = q.name_pattern().clone();
                    let drives: Vec<DriveInfo> = self
                        .drives
                        .lock()
                        .unwrap()
                        .iter()
                        .filter(|d| pat.matches(&d.label.to_lowercase()))
                        .cloned()
                        .collect();
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                        ui.add_space(10.0);
                        for d in drives {
                            let (rect, resp) =
                                ui.allocate_exact_size(egui::vec2(262.0, 54.0), Sense::click());
                            let sel = self.tabs[self.active].cursor_path.as_ref() == Some(&d.root);
                            if sel {
                                ui.painter().rect_filled(rect, R_CTRL, p.sel);
                            } else if resp.hovered() {
                                ui.painter().rect_filled(rect, R_CTRL, p.hover);
                            }
                            let icon = Rect::from_min_size(
                                rect.left_top() + egui::vec2(4.0, 3.0),
                                Vec2::splat(48.0),
                            );
                            draw_icon(ui.painter(), &mut self.images, &d.root, true, "", icon);
                            let x = icon.right() + 8.0;
                            ui.painter().text(
                                egui::pos2(x, rect.top() + 11.0),
                                Align2::LEFT_CENTER,
                                &d.label,
                                ui_font(13.0),
                                p.text,
                            );
                            if d.total > 0 {
                                let used = 1.0 - d.free as f32 / d.total as f32;
                                let bar = Rect::from_min_size(
                                    egui::pos2(x, rect.top() + 21.0),
                                    egui::vec2(190.0, 14.0),
                                );
                                let track = if ui.visuals().dark_mode {
                                    Color32::from_rgb(230, 230, 230)
                                } else {
                                    Color32::from_rgb(230, 230, 230)
                                };
                                ui.painter().rect_filled(bar, 0.0, track);
                                // Explorer: %90 dolu olunca kırmızı
                                let fill = if used > 0.9 {
                                    Color32::from_rgb(196, 43, 28)
                                } else {
                                    accent
                                };
                                ui.painter().rect_filled(
                                    Rect::from_min_size(
                                        bar.min,
                                        egui::vec2(
                                            bar.width() * used.clamp(0.0, 1.0),
                                            bar.height(),
                                        ),
                                    ),
                                    0.0,
                                    fill,
                                );
                                ui.painter().rect_stroke(
                                    bar,
                                    0.0,
                                    Stroke::new(1.0_f32, Color32::from_rgb(188, 188, 188)),
                                    egui::StrokeKind::Inside,
                                );
                                let info = crate::i18n::tf(
                                    "{} boş, {} toplam",
                                    &[&fsutil::format_size(d.free), &fsutil::format_size(d.total)],
                                );
                                ui.painter().text(
                                    egui::pos2(x, rect.top() + 45.0),
                                    Align2::LEFT_CENTER,
                                    info,
                                    ui_font(13.0),
                                    p.weak,
                                );
                            }
                            if resp.clicked() {
                                self.tabs[self.active].cursor_path = Some(d.root.clone());
                            }
                            if resp.double_clicked() {
                                actions.push(Action::Navigate(d.root.clone()));
                            }
                            if resp.middle_clicked() {
                                actions.push(Action::NewTab(d.root.clone()));
                            }
                            drop_target(ui, &resp, &d.root, accent, actions);
                            let root = d.root.clone();
                            resp.context_menu(|ui| {
                                if ui.button(crate::i18n::t("Aç")).clicked() {
                                    actions.push(Action::Navigate(root.clone()));
                                    ui.close_menu();
                                }
                                if ui.button(crate::i18n::t("Yeni sekmede aç")).clicked() {
                                    actions.push(Action::NewTab(root.clone()));
                                    ui.close_menu();
                                }
                                if ui.button(crate::i18n::t("Özellikler")).clicked() {
                                    actions.push(Action::Properties(root.clone()));
                                    ui.close_menu();
                                }
                            });
                        }
                    });
                }
                ui.add_space(20.0);
            });
    }

}
