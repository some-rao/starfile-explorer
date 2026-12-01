//! Breadcrumb and address bar.

use crate::app::*;

/// `\\wsl.localhost\<distro>\...` veya `\\wsl$\<distro>\...` yolunu kök ve
/// parçalara ayırır. Bu yollar "Bu bilgisayar"ın altında değildir; kırıntıda
/// `Linux (Ubuntu) > home > jatin` olarak gösterilir.
fn wsl_parts(path: &Path) -> Option<(PathBuf, String, Vec<String>)> {
    let s = path.to_string_lossy().replace('/', "\\");
    let trimmed = s.trim_start_matches('\\');
    let (prefix, rest) = if let Some(r) = trimmed.strip_prefix("wsl.localhost\\") {
        ("wsl.localhost", r)
    } else if let Some(r) = trimmed.strip_prefix("wsl$\\") {
        ("wsl$", r)
    } else {
        return None;
    };
    let mut it = rest.split('\\').filter(|p| !p.is_empty());
    let distro = it.next()?.to_string();
    let root = PathBuf::from(format!("\\\\{prefix}\\{distro}"));
    Some((root, distro, it.map(str::to_string).collect()))
}

/// Sığmayan orta kırıntıları gizler; ilk ve son her zaman görünür kalır.
/// Dönen değer 1. indeksten başlayarak gizlenecek parça sayısıdır.
fn hidden_middle(widths: &[f32], avail: f32, chev_w: f32, ell_w: f32) -> usize {
    let n = widths.len();
    if n <= 2 {
        return 0;
    }
    let width_with = |hidden_len: usize| -> f32 {
        let tail = n.saturating_sub(1 + hidden_len);
        let vis = 1 + usize::from(hidden_len > 0) + tail;
        let labels: f32 = widths[0] + (1 + hidden_len..n).map(|i| widths[i]).sum::<f32>();
        labels + if hidden_len > 0 { ell_w } else { 0.0 } + chev_w * vis.saturating_sub(1) as f32
    };
    let mut hidden_len = 0;
    while 1 + hidden_len < n - 1 && width_with(hidden_len) > avail {
        hidden_len += 1;
    }
    hidden_len
}

impl App {
    /// Adres çubuğundaki parçalar: (gidilecek yer, görünen ad). Explorer gibi bilinen klasörler
    /// ("İndirilenler") doğrudan, diğerleri "Bu bilgisayar > C: > …" olarak gösterilir.
    pub(crate) fn crumbs(&self, path: &Path) -> Vec<(PathBuf, String)> {
        if crate::tab::is_virtual(path) {
            return vec![(path.to_path_buf(), self.loc_name(path))];
        }
        // WSL UNC yolları "Bu bilgisayar"ın altında değildir: ham `\\wsl.localhost\Ubuntu`
        // yerine `Linux (Ubuntu) > home > …` gösterilir.
        if let Some((root, distro, parts)) = wsl_parts(path) {
            let mut out = vec![(root.clone(), format!("Linux ({distro})"))];
            let mut cur = root;
            for part in parts {
                cur = cur.join(&part);
                out.push((cur.clone(), part));
            }
            return out;
        }
        let home = dirs::home_dir();
        let base = self
            .known
            .iter()
            .filter(|(_, _, k)| Some(k) != home.as_ref() && path.starts_with(k))
            .max_by_key(|(_, _, k)| k.as_os_str().len())
            .map(|(_, _, k)| k.clone());
        let mut out = Vec::new();
        let mut cur = Some(path);
        while let Some(c) = cur {
            out.push((c.to_path_buf(), self.loc_name(c)));
            if Some(c) == base.as_deref() {
                break;
            }
            cur = c.parent();
        }
        if base.is_none() {
            out.push((
                PathBuf::from(THIS_PC),
                crate::i18n::t("Bu bilgisayar").into(),
            ));
        }
        out.reverse();
        out
    }

    /// Bir parçanın yanındaki ok menüsünde gösterilecek alt öğeler
    pub(crate) fn crumb_children(&mut self, p: &Path) -> Vec<(PathBuf, String)> {
        if p.as_os_str().is_empty() {
            let mut v = vec![(
                PathBuf::from(THIS_PC),
                crate::i18n::t("Bu bilgisayar").to_string(),
            )];
            v.extend(
                self.known
                    .iter()
                    .map(|(_, n, k)| (k.clone(), n.to_string())),
            );
            return v;
        }
        if p.as_os_str() == THIS_PC {
            return self
                .drives
                .lock()
                .unwrap()
                .iter()
                .map(|d| (d.root.clone(), d.label.clone()))
                .collect();
        }
        self.subdirs_cached(p)
            .iter()
            .map(|s| (s.clone(), path_label(s)))
            .collect()
    }

    pub(crate) fn address_bar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let accent = self.accent;
        let p = pal_of(ui);
        let frame = egui::Frame::new()
            .fill(p.field)
            .stroke(p.field_stroke)
            .corner_radius(R_CTRL)
            .inner_margin(egui::Margin::symmetric(6, 0));

        if self.address_edit.is_some() {
            let mut navigate_to: Option<PathBuf> = None;
            let mut entered: Option<String> = None;
            let mut close = false;
            let out = frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(32.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let text = self.address_edit.as_mut().unwrap();
                    let out = egui::TextEdit::singleline(text)
                        .frame(false)
                        .desired_width(f32::INFINITY)
                        .id(egui::Id::new("address"))
                        .show(ui);
                    if self.address_focus {
                        out.response.request_focus();
                        let mut st = out.state.clone();
                        let n = text.chars().count();
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(n),
                        )));
                        st.store(ui.ctx(), out.response.id);
                        self.address_focus = false;
                    }
                    if out.response.lost_focus() {
                        if ui.input(|i| i.key_pressed(Key::Enter)) {
                            entered = Some(text.trim().trim_matches('"').to_string());
                        }
                        close = true;
                    }
                    out.response
                })
                .inner
            });
            let field = out.inner;
            if let Some(s) = entered {
                // "cmd", "powershell", "terminal"…: aynı adda bir alt klasör yoksa o klasörde terminal aç
                let dir = if self.tab().is_home() {
                    dirs::home_dir().unwrap_or_default()
                } else {
                    self.tab().path.clone()
                };
                let (name, args) = s
                    .split_once(char::is_whitespace)
                    .map_or((s.as_str(), ""), |(n, a)| (n, a.trim()));
                if win::is_terminal(name) && !dir.join(&s).is_dir() {
                    actions.push(Action::RunTerminal {
                        name: name.to_string(),
                        args: args.to_string(),
                        dir,
                    });
                } else {
                    navigate_to = Some(expand_path(&s));
                }
            }

            // Otomatik tamamlama: yazılan yolun alt klasörleri
            let text = self.address_edit.clone().unwrap_or_default();
            let (dir, prefix) = if text.ends_with('\\') || text.ends_with('/') {
                (PathBuf::from(&text), String::new())
            } else {
                let p = PathBuf::from(&text);
                (
                    p.parent().map(Path::to_path_buf).unwrap_or_default(),
                    p.file_name()
                        .map(|n| n.to_string_lossy().to_lowercase())
                        .unwrap_or_default(),
                )
            };
            // Klasör değilse arka plandaki okuma boş liste döner; burada diske sorulmaz, ağ yolunda takılmasın
            if field.has_focus() && !dir.as_os_str().is_empty() {
                let subs = self.subdirs_cached(&dir);
                let matches: Vec<PathBuf> = subs
                    .iter()
                    .filter(|p| path_label(p).to_lowercase().starts_with(&prefix))
                    .take(12)
                    .cloned()
                    .collect();
                if !matches.is_empty()
                    && !(matches.len() == 1 && path_label(&matches[0]).to_lowercase() == prefix)
                {
                    if ui.input_mut(|i| shortcut(i, Modifiers::NONE, Key::Tab)) {
                        let full = format!("{}{}", matches[0].display(), std::path::MAIN_SEPARATOR);
                        self.address_edit = Some(full.clone());
                        if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), field.id) {
                            let n = full.chars().count();
                            st.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                                egui::text::CCursor::new(n),
                            )));
                            st.store(ui.ctx(), field.id);
                        }
                        field.request_focus();
                    }
                    egui::Area::new(egui::Id::new("addr_suggest"))
                        .fixed_pos(field.rect.left_bottom() + egui::vec2(-6.0, 6.0))
                        .order(egui::Order::Foreground)
                        .show(ui.ctx(), |ui| {
                            egui::Frame::popup(ui.style()).show(ui, |ui| {
                                ui.set_min_width(field.rect.width().min(500.0));
                                for m in &matches {
                                    let r = ui.add(
                                        egui::Button::new(icon_label(
                                            ui,
                                            "📁",
                                            Some(Color32::from_rgb(232, 184, 74)),
                                            &m.display().to_string(),
                                        ))
                                        .frame(false),
                                    );
                                    if r.is_pointer_button_down_on() || r.clicked() {
                                        navigate_to = Some(m.clone());
                                        close = true;
                                    }
                                }
                                ui.label(
                                    RichText::new(crate::i18n::t("Tab: tamamla · Enter: git"))
                                        .small()
                                        .weak(),
                                );
                            });
                        });
                }
            }
            if let Some(p) = navigate_to {
                actions.push(Action::Navigate(p));
            }
            if close {
                self.address_edit = None;
            }
            return;
        }

        // Kırıntılar: WSL kökü "Bu bilgisayar" yerine Linux rozetiyle gösterilir.
        // Sığmayan orta parçalar "…" menüsüne toplanır; son parçadan sonra ok yoktur.
        let path = self.tabs[self.active].path.clone();
        let crumbs = self.crumbs(&path);
        let wsl_root = wsl_parts(&path).map(|(root, _, _)| root);
        let mut open_menu: Option<(PathBuf, Pos2)> = None;
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(32.0);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(4.0);
                if let Some(root) = &wsl_root {
                    if ui
                        .add(egui::Button::new(RichText::new("🐧")).frame(false))
                        .on_hover_text(root.to_string_lossy())
                        .clicked()
                    {
                        actions.push(Action::Navigate(root.clone()));
                    }
                } else if flat_icon(ui, g::PC, egui::vec2(30.0, 26.0), 16.0, true)
                    .on_hover_text(crate::i18n::t("Bu bilgisayar"))
                    .clicked()
                {
                    actions.push(Action::Navigate(PathBuf::from(THIS_PC)));
                }

                let font = ui_font(14.0);
                let widths: Vec<f32> = crumbs
                    .iter()
                    .map(|(_, label)| {
                        ui.fonts(|f| {
                            f.layout_no_wrap(label.clone(), font.clone(), Color32::WHITE)
                                .size()
                                .x
                        }) + 16.0
                    })
                    .collect();
                let chev_w = 22.0;
                let ell_w = 30.0;
                let avail = ui.available_width() - 12.0;
                let n = crumbs.len();

                // Görünen öğeler: ilk, (varsa) "…", kuyruk. Genişlik hesabı
                // ayırıcı okları da katar; sığana kadar ortadan gizlenir.
                let hidden_len = hidden_middle(&widths, avail, chev_w, ell_w);
                let hidden_end = 1 + hidden_len;

                if n > 0 {
                    let mut shown: Vec<Option<usize>> = vec![Some(0)];
                    if hidden_len > 0 {
                        shown.push(None);
                    }
                    shown.extend((hidden_end..n).map(Some));

                    // Bir önceki parça: araya çizilen ok onun alt klasörlerini açar.
                    let mut prev: Option<usize> = None;
                    for item in shown {
                        if let Some(pi) = prev {
                            let r = flat_icon(
                                ui,
                                g::CHEVRON_RIGHT,
                                egui::vec2(chev_w, 26.0),
                                10.0,
                                true,
                            );
                            if r.clicked() {
                                open_menu =
                                    Some((crumbs[pi].0.clone(), r.rect.left_bottom()));
                            }
                        }
                        match item {
                            None => {
                                let mut navigate: Option<PathBuf> = None;
                                ui.menu_button(RichText::new(" … "), |ui| {
                                    for (c, label) in crumbs.iter().take(hidden_end).skip(1) {
                                        if ui.button(label).clicked() {
                                            navigate = Some(c.clone());
                                            ui.close_menu();
                                        }
                                    }
                                });
                                if let Some(c) = navigate {
                                    actions.push(Action::Navigate(c));
                                }
                                prev = Some(hidden_end - 1);
                            }
                            Some(i) => {
                                let (c, label) = &crumbs[i];
                                let galley = ui.fonts(|f| {
                                    f.layout_no_wrap(label.clone(), font.clone(), p.text)
                                });
                                let (rect, r) = ui.allocate_exact_size(
                                    egui::vec2(galley.size().x + 16.0, 26.0),
                                    Sense::click(),
                                );
                                if r.hovered() {
                                    ui.painter().rect_filled(rect, R_CTRL, p.hover);
                                }
                                ui.painter().galley(
                                    rect.center() - galley.size() / 2.0,
                                    galley,
                                    p.text,
                                );
                                if r.clicked() {
                                    actions.push(Action::Navigate(c.clone()));
                                }
                                if r.middle_clicked() {
                                    actions.push(Action::NewTab(c.clone()));
                                }
                                if !crate::tab::is_virtual(c) {
                                    drop_target(ui, &r, c, accent, actions);
                                }
                                prev = Some(i);
                            }
                        }
                    }
                }
                let rest =
                    ui.allocate_response(egui::vec2(ui.available_width(), 26.0), Sense::click());
                if rest.clicked() {
                    self.address_edit = Some(if crate::tab::is_virtual(&path) {
                        String::new()
                    } else {
                        path.to_string_lossy().into_owned()
                    });
                    self.address_focus = true;
                }
                rest.on_hover_text(crate::i18n::t("Yolu yazmak için tıklayın (Ctrl+L)"));
            });
        });

        // Ok menüsü: alt klasörler
        let menu_id = egui::Id::new("crumb_menu");
        let menu_just_opened = open_menu.is_some();
        if let Some((target, pos)) = open_menu {
            ui.ctx().data_mut(|d| d.insert_temp(menu_id, (target, pos)));
        }
        if let Some((target, pos)) = ui.ctx().data(|d| d.get_temp::<(PathBuf, Pos2)>(menu_id)) {
            let items = self.crumb_children(&target);
            let mut close = false;
            let area = egui::Area::new(menu_id)
                .fixed_pos(pos + egui::vec2(0.0, 4.0))
                .order(egui::Order::Foreground)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_min_width(200.0);
                        egui::ScrollArea::vertical()
                            .id_salt("addr_suggest_scroll")
                            .max_height(420.0)
                            .show(ui, |ui| {
                                for (s, label) in items.iter().take(500) {
                                    let r = ui
                                        .horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            paint_icon(
                                                ui,
                                                &mut self.images,
                                                &Self::loc_icon(s),
                                                true,
                                                "",
                                                false,
                                                false,
                                                16.0,
                                                "📁",
                                            );
                                            ui.add(egui::Button::new(label.as_str()).frame(false))
                                        })
                                        .inner;
                                    if r.clicked() {
                                        actions.push(Action::Navigate(s.clone()));
                                        close = true;
                                    }
                                }
                                if items.is_empty() {
                                    ui.label(
                                        RichText::new(crate::i18n::t("Alt klasör yok")).weak(),
                                    );
                                }
                            });
                    });
                });
            let clicked_outside = ui.input(|i| i.pointer.any_pressed())
                && !area.response.contains_pointer()
                && !menu_just_opened;
            if close || clicked_outside || ui.input(|i| i.key_pressed(Key::Escape)) {
                ui.ctx().data_mut(|d| d.remove::<(PathBuf, Pos2)>(menu_id));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wsl_unc_paths_are_split_into_root_and_segments() {
        let (root, distro, parts) =
            wsl_parts(Path::new("\\\\wsl.localhost\\Ubuntu\\home\\jatin")).unwrap();
        assert_eq!(distro, "Ubuntu");
        assert_eq!(parts, vec!["home", "jatin"]);
        assert_eq!(root.to_string_lossy(), "\\\\wsl.localhost\\Ubuntu");

        let (_, distro, parts) = wsl_parts(Path::new("\\\\wsl$\\Debian\\etc")).unwrap();
        assert_eq!(distro, "Debian");
        assert_eq!(parts, vec!["etc"]);

        assert!(wsl_parts(Path::new("C:\\Users\\jatin")).is_none());
    }

    #[test]
    fn breadcrumb_hides_only_middle_segments() {
        let w = [80.0, 60.0, 60.0, 60.0];
        // Geniş alan: hiçbir şey gizlenmez.
        assert_eq!(hidden_middle(&w, 10_000.0, 22.0, 30.0), 0);
        // Orta sığmıyor ama ilk + "…" + son sığıyor.
        assert_eq!(hidden_middle(&w, 310.0, 22.0, 30.0), 1);
        // Çok dar: en fazla n-2 orta parça gizlenir; son parça asla gizlenmez.
        assert_eq!(hidden_middle(&w, 0.0, 22.0, 30.0), 2);
        // İki parçada gizlenecek orta yok.
        assert_eq!(hidden_middle(&w[..2], 0.0, 22.0, 30.0), 0);
    }
}
