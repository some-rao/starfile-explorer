//! Status bar.

use crate::app::*;

impl App {
    pub(crate) fn status_bar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let p = pal_of(ui);
        // Git rozeti: depo bilgisi arka planda tazelenir (5 sn TTL)
        let git = self.git_snapshot(ui.ctx());
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            // Sol taraf parça parça toplanır; ayraçlar yalnızca iki parçanın
            // arasına girer, böylece sonda sarkan bir "|" kalmaz.
            enum Seg {
                Text(String, bool),
                Spinner,
            }
            let mut segs: Vec<Seg> = Vec::new();
            {
                let t = &self.tabs[self.active];
                let count = if t.lists_files() {
                    t.view.len()
                } else if t.is_pc() {
                    self.drives.lock().unwrap().len()
                } else {
                    0
                };
                if t.lists_files() || t.is_pc() {
                    segs.push(Seg::Text(
                        crate::i18n::tf("{} öğe", &[&fmt_count(count)]),
                        false,
                    ));
                }
                if t.lists_files() {
                    if !t.filter.is_empty() && t.search.is_none() {
                        segs.push(Seg::Text(
                            crate::i18n::tf(
                                "(filtre: {} / {})",
                                &[&t.view.len(), &t.entries.len()],
                            ),
                            true,
                        ));
                    }
                    let sel = t.view.iter().filter(|i| t.selection.contains(i)).count();
                    if sel > 0 {
                        let size: u64 = t
                            .view
                            .iter()
                            .filter(|i| t.selection.contains(i))
                            .map(|&i| t.entries[i].size)
                            .sum();
                        segs.push(Seg::Text(
                            if size > 0 {
                                crate::i18n::tf(
                                    "{} öğe seçildi  {}",
                                    &[&sel, &fsutil::format_size(size)],
                                )
                            } else {
                                crate::i18n::tf("{} öğe seçildi", &[&sel])
                            },
                            false,
                        ));
                    }
                    if let Some(srch) = &t.search {
                        let scope = match t.scope {
                            SearchScope::Folder => crate::i18n::t("Bu klasör"),
                            SearchScope::Subfolders => crate::i18n::t("Alt klasörler dahil"),
                            SearchScope::ThisPc => crate::i18n::t("Bu bilgisayar"),
                        };
                        segs.push(Seg::Text(scope.to_string(), true));
                        let scanned = srch.handle.scanned.load(Relaxed);
                        if srch.done {
                            segs.push(Seg::Text(
                                crate::i18n::tf(
                                    "Arama tamamlandı · {} klasör · {} sn",
                                    &[&scanned, &format!("{:.2}", srch.elapsed.as_secs_f32())],
                                ),
                                true,
                            ));
                        } else {
                            segs.push(Seg::Spinner);
                            segs.push(Seg::Text(
                                crate::i18n::tf("Aranıyor… {} klasör tarandı", &[&scanned]),
                                true,
                            ));
                        }
                    } else if t.is_loading() {
                        segs.push(Seg::Spinner);
                    }
                }
            }
            for (i, s) in segs.iter().enumerate() {
                if i > 0 {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(1.0, 12.0), Sense::hover());
                    ui.painter()
                        .vline(r.center().x, r.y_range(), Stroke::new(1.0_f32, p.line));
                }
                match s {
                    Seg::Text(txt, weak) => {
                        // Durum çubuğu Explorer'da olduğu gibi gövde metninden
                        // bir kademe küçüktür; ince şeride sığması da buna bağlı.
                        let mut rt = RichText::new(txt.as_str()).size(text_size(12.0));
                        if *weak {
                            rt = rt.color(p.weak);
                        }
                        ui.label(rt);
                    }
                    Seg::Spinner => {
                        ui.spinner();
                    }
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.add_space(4.0);
                let grid = self.view_level > 0;
                let toggle = |ui: &mut egui::Ui, glyph: &str, on: bool| {
                    let (rect, r) = ui.allocate_exact_size(egui::vec2(26.0, 16.0), Sense::click());
                    if on {
                        ui.painter().rect(
                            rect,
                            R_CTRL,
                            p.nav_sel,
                            Stroke::new(1.0_f32, p.line),
                            egui::StrokeKind::Inside,
                        );
                    } else if r.hovered() {
                        ui.painter().rect_filled(rect, R_CTRL, p.hover);
                    }
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        glyph,
                        fluent_font(12.0),
                        p.text,
                    );
                    r
                };
                if toggle(ui, g::ICONS_VIEW, grid)
                    .on_hover_text(crate::i18n::t("Büyük simgeler (Ctrl+Shift+2)"))
                    .clicked()
                {
                    actions.push(Action::SetView(if grid { self.view_level } else { 3 }));
                }
                if toggle(ui, g::LIST, !grid)
                    .on_hover_text(crate::i18n::t("Ayrıntılar (Ctrl+Shift+6)"))
                    .clicked()
                {
                    actions.push(Action::SetView(0));
                }
                // Git rozeti: dal, kirli işaretçi, ileri/geri
                if let Some(g) = &git {
                    let mut label = format!(" {} ", g.branch);
                    if g.dirty {
                        label.push('●');
                    }
                    if g.ahead > 0 {
                        label.push_str(&format!(" ↑{}", g.ahead));
                    }
                    if g.behind > 0 {
                        label.push_str(&format!(" ↓{}", g.behind));
                    }
                    let resp = ui.add(
                        egui::Button::new(RichText::new(label).size(text_size(12.0)).color(p.weak))
                            .frame(false),
                    );
                    if resp.clicked() {
                        ui.ctx().copy_text(g.branch.clone());
                    }
                    resp.on_hover_text(g.root.display().to_string());
                }
            });
        });
    }
}
