//! Split panes, details view, and grid view.

use crate::app::*;

impl App {
    /// Bölmelerin sekme kümelerini yer değiştirir. `tabs`/`active` her zaman
    /// odaklı bölmeyi tutar; kenar çubuğu, klavye, durum çubuğu ve `apply` bu
    /// sayede hiçbir yerde "hangi bölme?" sorusu sormaz.
    pub(crate) fn swap_panes(&mut self) {
        std::mem::swap(&mut self.tabs, &mut self.pane2);
        std::mem::swap(&mut self.active, &mut self.pane2_active);
    }

    /// Etkin bölmenin gövdesi (dosya listesi, Bu bilgisayar ya da Giriş sayfası).
    pub(crate) fn pane_body(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let t = &self.tabs[self.active];
        if t.is_gallery() || t.lists_files() {
            self.file_area(ui, actions);
        } else if t.is_pc() {
            self.pc_page(ui, actions);
        } else {
            self.home_page(ui, actions);
        }
    }

    /// İki bölmeli görünüm.
    ///
    /// `self.tabs` her zaman **odaklı** sekme kümesidir; `pane2` diğeridir.
    /// `left_tabs` birincil kümenin hangi tarafta çizildiğini tutar. Odak
    /// değişince iki küme takas edilir ve bayrak da döner; böylece kullanıcının
    /// baktığı içerik aynı tarafta kalır (odak değişimi görsel zıplama yaratmaz).
    pub(crate) fn split_area(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let left_tabs = self.left_tabs;
        let focus = self.focus;
        let mut new_focus: Option<u8> = None;
        let h = ui.available_height();
        let total = ui.available_width();
        let left_w = ((total - 1.0) * 0.5).floor().max(80.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for pane in [0u8, 1] {
                if pane == 1 {
                    let p = pal_of(ui);
                    let (r, _) = ui.allocate_exact_size(egui::vec2(1.0, h), Sense::hover());
                    ui.painter()
                        .vline(r.center().x, r.y_range(), Stroke::new(1.0_f32, p.line));
                }
                let w = if pane == 0 {
                    left_w
                } else {
                    ui.available_width().max(80.0)
                };
                ui.allocate_ui_with_layout(egui::vec2(w, h), Layout::top_down(Align::Min), |ui| {
                    // Bölme kimliği: egui kardeş `Ui`'lere **aynı** `ui.id()` verir
                    // (yalnızca `unique_id` ayrışır). Bu yüzden kaydırma alanı gibi
                    // `ui.id()`'den türeyen her şey iki bölmede çakışır: aynı kaydırma
                    // konumu paylaşılır ve hata ayıklamada kırmızı çerçeve çizilir.
                    // `push_id` bölmenin tüm alt kimliklerini ayırır.
                    ui.push_id(("pane", pane), |ui| {
                        // Çizilen bölmenin numarası: kalan kimlikler de buna göre ayrışır.
                        self.pane_no = pane;
                        // Bu tarafta birincil (odaklı) küme mi çizilecek?
                        let primary = (pane == 0) == left_tabs;
                        if !primary {
                            self.swap_panes();
                        }
                        // Başlık: her bölme hangi klasörde olduğunu gösterir. İki
                        // bölmede de çizilir ki odak değişince içerik kaymasın.
                        let title = {
                            let p = self.tabs[self.active].path.clone();
                            if crate::tab::is_virtual(&p) {
                                self.loc_name(&p)
                            } else {
                                path_label(&p)
                            }
                        };
                        let p = pal_of(ui);
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.add_space(6.0);
                            // Sağ üstteki kapatma düğmesine yer bırak.
                            ui.set_max_width((ui.available_width() - 34.0).max(40.0));
                            ui.add(
                                egui::Label::new(
                                    RichText::new(title)
                                        .size(text_size(12.0))
                                        .color(if primary { p.text } else { p.weak }),
                                )
                                .truncate(),
                            );
                        });
                        ui.separator();
                        let ctx = ui.ctx().clone();
                        self.tabs[self.active].ensure_loaded(&ctx);
                        if primary {
                            self.pane_body(ui, actions);
                        } else {
                            // Odaksız bölmenin eylemleri o bölme öndeyken uygulanır;
                            // böylece her eylem doğru sekmeye gider.
                            let mut local = Vec::new();
                            self.pane_body(ui, &mut local);
                            let acted = !local.is_empty();
                            for a in local {
                                self.apply(a);
                            }
                            self.swap_panes();
                            if acted {
                                new_focus = Some(pane);
                            }
                        }
                        // Sağ bölmenin sağ üst köşesinde kapatma düğmesi. İçerikten
                        // sonra çizilir, bu yüzden üstte kalır. Tıklaması bölmeye odak
                        // vermez: aksi hâlde kapatma sağ bölmenin klasörünü ana görünüme
                        // taşırdı.
                        let close = if pane == 1 {
                            let r = ui.max_rect();
                            Some(egui::Rect::from_min_size(
                                egui::pos2(r.right() - 28.0, r.top() + 4.0),
                                egui::vec2(24.0, 24.0),
                            ))
                        } else {
                            None
                        };
                        let on_close = close.is_some_and(|c| {
                            ui.rect_contains_pointer(c)
                                && ui.input(|i| i.pointer.any_down() || i.pointer.any_click())
                        });
                        if !primary
                            && !on_close
                            && ui.rect_contains_pointer(ui.max_rect())
                            && ui.input(|i| i.pointer.any_click())
                        {
                            new_focus = Some(pane);
                        }
                        if let Some(close) = close {
                            let resp =
                                ui.interact(close, ui.id().with("split_close"), Sense::click());
                            let p = pal_of(ui);
                            if resp.hovered() {
                                ui.painter().circle_filled(
                                    close.center(),
                                    11.0,
                                    if resp.is_pointer_button_down_on() {
                                        p.nav_sel
                                    } else {
                                        p.hover
                                    },
                                );
                            }
                            ui.painter().text(
                                close.center(),
                                Align2::CENTER_CENTER,
                                g::CLOSE,
                                fluent_font(12.0),
                                p.text,
                            );
                            if resp
                                .on_hover_text(crate::i18n::t("Bölünmüş görünümü kapat"))
                                .clicked()
                            {
                                actions.push(Action::ToggleSplit);
                            }
                        }
                    });
                });
            }
        });
        if let Some(p) = new_focus {
            if p != focus {
                // Kümeleri takas et: `tabs` artık tıklanan bölmenin sekmeleri.
                // `left_tabs` de döner, bu yüzden içerik yerinde kalır.
                self.swap_panes();
                self.focus = p;
                self.left_tabs = p == 0;
            }
        }
        self.pane_no = self.focus;
        // Bayrak ile odak tutarlı kalsın (başka yollar da `focus` yazabilir).
        if !self.split {
            self.left_tabs = true;
            self.focus = 0;
        }
    }

    pub(crate) fn file_area(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let accent = self.accent;
        let (in_search, current) = {
            let t = &self.tabs[self.active];
            (t.search.is_some(), t.path.clone())
        };

        // Boş alan: tık seçimi temizler, sürükleme seçim dikdörtgeni çizer, sağ tık klasör menüsü
        // Kimlik bölmeye özeldir: bölünmüş görünümde iki liste aynı kimliği kullanırsa
        // egui çakışma uyarısı çizer (kırmızı çerçeveler).
        let bg = ui.interact(
            ui.max_rect(),
            egui::Id::new(("list_bg", self.pane_no)),
            Sense::click_and_drag(),
        );
        if bg.clicked() {
            self.tab().selection.clear();
        }
        if bg.drag_started() {
            self.marquee = bg.interact_pointer_pos();
            if !ui.input(|i| i.modifiers.ctrl) {
                self.tab().selection.clear();
            }
        }
        if bg.secondary_clicked() {
            let pos = bg.interact_pointer_pos().unwrap_or_default();
            if NATIVE_MENU && ui.input(|i| i.modifiers.shift) {
                actions.push(Action::ShellMenu {
                    extended: true,
                    background: true,
                });
            } else {
                actions.push(Action::OpenMenu {
                    target: MenuTarget::Background {
                        folder: current.clone(),
                        in_search,
                    },
                    pos,
                    full: false,
                });
            }
        }

        // Boş görünüm: sütun başlıkları çizilmez. Gerçek bir klasör boşsa
        // yalnızca ortalanmış mesaj gösterilir; arama/filtre sonuçları da aynı
        // sade düzeni kullanır. Eylemler ve başlıklar bilinçli olarak yok.
        let empty_msg: Option<&str> = {
            let t = &self.tabs[self.active];
            if let Some(err) = &t.error {
                ui.add_space(8.0);
                ui.colored_label(
                    Color32::from_rgb(209, 52, 56),
                    crate::i18n::tf("⚠  Bu klasöre erişilemiyor: {}", &[&err]),
                );
            }
            if t.view.is_empty() && !t.is_loading() {
                if t.error.is_some() {
                    Some("")
                } else if t.search.as_ref().is_some_and(|s| !s.done) {
                    Some(crate::i18n::t("Aranıyor…"))
                } else if t.search.is_some() {
                    Some(crate::i18n::t("Aramanızla eşleşen öğe yok."))
                } else if !t.filter.is_empty() {
                    Some(crate::i18n::t(
                        "Filtreyle eşleşen öğe yok — tüm alt klasörlerde aramak için Enter'a basın.",
                    ))
                } else {
                    Some(crate::i18n::t("Bu klasör boş."))
                }
            } else {
                None
            }
        };

        self.item_rects.clear();
        if let Some(msg) = empty_msg {
            if !msg.is_empty() {
                let rect = ui.available_rect_before_wrap();
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    msg,
                    ui_font(15.0),
                    ui.visuals().weak_text_color(),
                );
            }
        } else if self.view_level == 0 {
            self.details_view(ui, actions);
        } else {
            self.grid_view(ui, actions);
        }

        // Boş alana bırakma: bu klasöre
        if !in_search {
            if let Some(p) = bg.dnd_release_payload::<DragPaths>() {
                let (ctrl, shift) = ui.input(|i| (i.modifiers.ctrl, i.modifiers.shift));
                actions.push(Action::DropPaths {
                    paths: p.0.clone(),
                    target: current.clone(),
                    ctrl,
                    shift,
                });
            }
        }

        // Seçim dikdörtgeni
        if let Some(start) = self.marquee {
            if bg.dragged() {
                if let Some(now) = ui.input(|i| i.pointer.latest_pos()) {
                    let r = Rect::from_two_pos(start, now);
                    ui.painter().rect(
                        r,
                        2.0,
                        accent.gamma_multiply(0.15),
                        Stroke::new(1.0_f32, accent),
                        egui::StrokeKind::Inside,
                    );
                    let hits: Vec<usize> = self
                        .item_rects
                        .iter()
                        .filter(|(_, rr)| rr.intersects(r))
                        .map(|(i, _)| *i)
                        .collect();
                    let t = self.tab();
                    if !ui.input(|i| i.modifiers.ctrl) {
                        t.selection.clear();
                    }
                    t.selection.extend(hits.iter().copied());
                    if let Some(&last) = hits.last() {
                        t.cursor = Some(last);
                    }
                }
            } else {
                self.marquee = None;
            }
        }
    }

    pub(crate) fn details_view(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        // Depo bilgisi (varsa) satır içi rozetlerde kullanılır; arka planda tazelenir.
        let git = self.git_snapshot(ui.ctx());
        let folder_badges = git.as_ref().map(|g| g.folder_badges());
        let App {
            tabs,
            active,
            images,
            renaming,
            type_names,
            show_ext,
            accent,
            clipboard,
            dir_sizes,
            sort,
            asc,
            item_rects,
            remember_views,
            columns,
            pane_no,
            ..
        } = self;
        let (sort, asc, show_ext, accent) = (*sort, *asc, *show_ext, *accent);
        let columns = *columns;
        let pane_no = *pane_no;
        let t = &mut tabs[*active];
        let in_search = t.search.is_some();
        // Klon yerine kilit hizasını kullan: harita her karede yeniden kopyalanmaz.
        let dir_sizes = dir_sizes.lock().unwrap();
        let cut_set: std::collections::HashSet<PathBuf> = match clipboard {
            Some((v, true)) => v.iter().cloned().collect(),
            _ => Default::default(),
        };
        let mut commit: Option<(PathBuf, String)> = None;
        let mut cancel_rename = false;
        let focus_line = pal_of(ui).line;
        let _ = accent;

        let row_h = (28.0 * text_factor()).round();
        // Sağ kenarda metin pencere kenarına yapışmasın: Explorer'da Boyut sütunu
        // ile çerçeve arasında bir boşluk var.
        let avail = ui.available_width();
        // Tarih ve boyut kullanıcı seçimine bağlı; tür ayrıca dar bölmede gizlenir.
        let show_date = columns.modified;
        let show_type = columns.kind && avail > 620.0;
        let show_size = columns.size;
        let table_w = (avail - 12.0).max(240.0);
        ui.set_max_width(table_w);

        // Başlangıç genişlikleri **içerikten** ölçülür: Explorer'da sütun, çoğu
        // değeri kırpmadan gösterecek kadar geniştir. Kullanıcı ayırıcıyı sürükleyince
        // değer egui belleğinde kalır; ayırıcıya çift tıklamak içeriğe sığdırır.
        let gap = 8.0;
        let pad = 18.0;
        let px = |s: &str| {
            ui.fonts(|f| {
                f.layout_no_wrap(s.to_owned(), ui_font(14.0), egui::Color32::BLACK)
                    .size()
                    .x
            })
        };
        // Başlık düğmesi kendi dolgusunu ve (sıralıysa) oku da taşır: sütun en az
        // başlık etiketini kırpmadan gösterecek kadar geniş olmalı.
        let head = |label: &str| px(label) + px("  \u{2B07}") + 16.0;
        let w_loc = (px("Some Folder Name") + pad).clamp(120.0, 240.0);
        let w_date = (px("00.00.0000 00:00").max(head(crate::i18n::t("Değiştirme tarihi"))) + pad)
            .clamp(110.0, (table_w * 0.24).max(130.0));
        let w_size = (px("000.00 MB").max(head(crate::i18n::t("Boyut"))) + pad).clamp(80.0, 170.0);
        let w_type_max = px("Microsoft Edge PDF Document").max(head(crate::i18n::t("Tür"))) + pad;
        let visible_cols = 1
            + show_date as i32
            + show_type as i32
            + show_size as i32
            + in_search as i32;
        let gaps = gap * (visible_cols.saturating_sub(1)) as f32;
        let loc_w = if in_search { w_loc } else { 0.0 };
        // Ad sütunu içeriğe göre ölçülür: en uzun adlar yazı tipiyle ölçülür ve
        // 220–460 px arasında tutulur. Artan yer sağdaki boşluk sütununa gider;
        // böylece Tür/Tarih/Boyut adın hemen yanında başlar (Explorer düzeni).
        let w_name = {
            // Yalnızca en uzun dört ad ölçülür; her karede binlerce adı
            // yazı tipiyle ölçmek kaydırmayı yavaşlatırdı.
            let mut cand: Vec<&str> = Vec::with_capacity(4);
            for &idx in t.view.iter().take(4000) {
                let s = name_without_ext(&t.entries[idx], show_ext);
                let n = s.chars().count();
                if cand.len() < 4 {
                    cand.push(s);
                } else if n > cand[3].chars().count() {
                    cand[3] = s;
                } else {
                    continue;
                }
                cand.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
            }
            let longest = cand.iter().map(|s| px(s)).fold(0.0_f32, f32::max);
            (longest + 34.0 + if git.is_some() { 16.0 } else { 0.0 }).clamp(220.0, 460.0)
        };
        let w_type = w_type_max.clamp(110.0, (table_w * 0.50).max(160.0));
        // Dar bölmede sütunlar taşmasın: önce addan kıs.
        let fixed = (if show_date { w_date } else { 0.0 })
            + (if show_size { w_size } else { 0.0 })
            + (if show_type { w_type } else { 0.0 })
            + loc_w
            + gaps;
        let w_name = w_name.min((table_w - fixed).max(150.0));

        // İlk karede panel genişliği henüz oturmamış olur (yan paneller çizilmemiş);
        // sütun genişlikleri o karede oluşursa çarpık değerler kalıcılaşır. Bu yüzden
        // ilk iki kare ayrı bir anahtar kullanır, gerçek durum oturmuş genişlikle doğar.
        // Sütun kümesi değişince egui_extras'ın kayıtlı genişlikleri başka
        // sütunlara kaymasın: görünür sütun maskesi anahtara girer.
        let col_mask = u8::from(show_date)
            | (u8::from(show_type) << 1)
            | (u8::from(show_size) << 2)
            | (u8::from(in_search) << 3);
        let salt: String = format!(
            "{}:p{}:c{col_mask}",
            if ui.ctx().cumulative_pass_nr() < 3 {
                "details_cols_boot".to_string()
            } else if *remember_views {
                // Her klasör kendi sütun genişliklerini hatırlar: egui_extras durumu bu
                // anahtarın altında tutar (bkz. Config.folder_views). v5: Git sütunu
                // kaldırıldığı için eski sütun düzeni yeniden kullanılmaz.
                match Self::folder_key(&t.path) {
                    Some(k) => format!("details_cols_v5:{k}"),
                    None => "details_cols_v5".to_string(),
                }
            } else {
                "details_cols_v5".to_string()
            },
            pane_no
        );
        // egui_extras, her sütun ayırıcısını tablo boyunca ince bir çizgiyle gösteriyor;
        // Explorer sütun çizgisi çizmez (yalnızca üzerine gelince imleç değişir).
        // Çizgileri tablo süresince kapatıyoruz.
        let saved_style = ui.style().clone();
        {
            let mut style = (*saved_style).clone();
            style.visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;
            style.visuals.widgets.hovered.bg_stroke = Stroke::NONE;
            style.visuals.widgets.active.bg_stroke = Stroke::NONE;
            ui.set_style(style);
        }
        let mut table = TableBuilder::new(ui)
            .id_salt(salt)
            .striped(false)
            // Bütün ayırıcılar sürüklenebilir (Explorer gibi), genişlikler kalıcı.
            .resizable(true)
            .sense(Sense::click_and_drag())
            .drag_to_scroll(false)
            .auto_shrink(false)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(
                Column::initial(w_name)
                    .at_least(150.0)
                    .at_most((table_w * 0.80).max(200.0))
                    .resizable(true)
                    .clip(true),
            );
        if in_search {
            table = table.column(
                Column::initial(w_loc)
                    .at_least(90.0)
                    .at_most((table_w * 0.35).max(140.0))
                    .resizable(true)
                    .clip(true),
            );
        }
        if show_date {
            table = table.column(
                Column::initial(w_date)
                    .at_least(100.0)
                    .at_most((table_w * 0.40).max(140.0))
                    .resizable(true)
                    .clip(true),
            );
        }
        if show_type {
            table = table.column(
                Column::initial(w_type)
                    .at_least(110.0)
                    .at_most((table_w * 0.50).max(160.0))
                    .resizable(true)
                    .clip(true),
            );
        }
        if show_size {
            table = table.column(
                Column::initial(w_size)
                    .at_least(70.0)
                    .at_most((table_w * 0.35).max(120.0))
                    .resizable(true)
                    .clip(true),
            );
        }
        // Sağdaki boşluğu yutan görünmez sütun: satır vurgusu pencere kenarına kadar
        // sürsün ve sütunlar daraldığında fazla yer oraya gitsin.
        table = table.column(Column::remainder().resizable(false));
        // Satırlar: grup başlıkları + öğeler (gruplama yoksa yalnızca öğeler)
        let lines: Vec<Line> = if t.groups.is_empty() {
            (0..t.view.len()).map(Line::Item).collect()
        } else {
            let mut v = Vec::with_capacity(t.view.len() + t.groups.len());
            for (gi, g) in t.groups.iter().enumerate() {
                v.push(Line::Head(gi));
                v.extend((g.start..g.start + g.len).map(Line::Item));
            }
            v
        };
        if t.scroll_to_cursor {
            if let Some(r) = t.cursor_row() {
                if let Some(li) = lines
                    .iter()
                    .position(|l| matches!(l, Line::Item(x) if *x == r))
                {
                    table = table.scroll_to_row(li, None);
                }
            }
            t.scroll_to_cursor = false;
        }
        let mut toggle_group: Option<String> = None;

        let arrow = |k: SortKey| {
            if sort == k {
                if asc {
                    "  ⏶"
                } else {
                    "  ⏷"
                }
            } else {
                ""
            }
        };
        let mut head_cells: Vec<Rect> = Vec::new();
        let _ = table
            .header(28.0, |mut h| {
                let mut head = |h: &mut egui_extras::TableRow,
                                label: &str,
                                key: Option<SortKey>,
                                right: bool| {
                    let (rect, _) = h.col(|ui| {
                        let text = format!("{label}{}", key.map(arrow).unwrap_or(""));
                        let layout = if right {
                            Layout::right_to_left(Align::Center)
                        } else {
                            Layout::left_to_right(Align::Center)
                        };
                        ui.with_layout(layout, |ui| {
                            let r = ui.add(
                                egui::Button::new(
                                    RichText::new(text).color(ui.visuals().weak_text_color()),
                                )
                                .frame(false),
                            );
                            if r.clicked() {
                                if let Some(k) = key {
                                    actions.push(Action::Sort(k));
                                }
                            }
                        });
                    });
                    head_cells.push(rect);
                };
                head(&mut h, crate::i18n::t("Ad"), Some(SortKey::Name), false);
                if in_search {
                    head(&mut h, crate::i18n::t("Klasör"), None, false);
                }
                if show_date {
                    head(
                        &mut h,
                        crate::i18n::t("Değiştirme tarihi"),
                        Some(SortKey::Modified),
                        false,
                    );
                }
                if show_type {
                    head(&mut h, crate::i18n::t("Tür"), Some(SortKey::Type), false);
                }
                if show_size {
                    head(&mut h, crate::i18n::t("Boyut"), Some(SortKey::Size), false);
                }
                // Sağdaki boşluk sütunu
                h.col(|_ui| {});
            })
            .body(|mut body| {
                let weak = body.ui_mut().visuals().weak_text_color();
                let painter = body.ui_mut().painter().clone();
                let heights: Vec<f32> = lines
                    .iter()
                    .map(|l| {
                        if matches!(l, Line::Head(_)) {
                            34.0
                        } else {
                            row_h
                        }
                    })
                    .collect();
                body.heterogeneous_rows(heights.into_iter(), |mut row| {
                    let r = match lines[row.index()] {
                        Line::Head(gi) => {
                            let g = &t.groups[gi];
                            row.col(|ui| {
                                let rect = ui.max_rect().with_max_x(ui.max_rect().left() + 260.0);
                                if group_header(
                                    ui,
                                    rect,
                                    crate::i18n::t(&g.label),
                                    !g.collapsed,
                                    egui::Id::new(("ghead", pane_no, &g.label)),
                                )
                                .clicked()
                                {
                                    toggle_group = Some(g.label.clone());
                                }
                            });
                            return;
                        }
                        Line::Item(r) => r,
                    };
                    let idx = t.view[r];
                    let e = t.entries[idx].clone();
                    let selected = t.selection.contains(&idx);
                    row.set_selected(selected);
                    let dim = e.hidden || cut_set.contains(&e.path);
                    let txt = |s: String| {
                        let rt = RichText::new(s);
                        if dim {
                            rt.color(weak)
                        } else {
                            rt
                        }
                    };
                    row.col(|ui| {
                        ui.add_space(4.0);
                        let resp = paint_icon(
                            ui,
                            images,
                            &e.path,
                            e.is_dir,
                            &e.ext,
                            e.plain_dir,
                            e.empty_dir,
                            18.0,
                            fsutil::icon(&e),
                        );
                        if dim {
                            ui.painter().rect_filled(
                                resp.rect,
                                0.0,
                                ui.visuals().extreme_bg_color.gamma_multiply(0.5),
                            );
                        }
                        ui.add_space(4.0);
                        let badge = if e.is_dir {
                            folder_badges.as_ref().and_then(|m| m.get(&e.path)).copied()
                        } else {
                            git.as_ref().and_then(|g| g.file_badge(&e.path))
                        };
                        if let Some(b) = badge {
                            git_badge(ui, b);
                            ui.add_space(3.0);
                        }
                        match renaming.as_mut().filter(|rn| rn.path == e.path) {
                            Some(rn) => {
                                let out = egui::TextEdit::singleline(&mut rn.text)
                                    .id(egui::Id::new(("inline_rename", pane_no)))
                                    .desired_width(f32::INFINITY)
                                    .show(ui);
                                if rn.first {
                                    out.response.request_focus();
                                    let stem = if e.is_dir {
                                        rn.text.chars().count()
                                    } else {
                                        rn.text
                                            .rfind('.')
                                            .filter(|&d| d > 0)
                                            .map(|d| rn.text[..d].chars().count())
                                            .unwrap_or(rn.text.chars().count())
                                    };
                                    let mut st = out.state.clone();
                                    st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                        egui::text::CCursor::new(0),
                                        egui::text::CCursor::new(stem),
                                    )));
                                    st.store(ui.ctx(), out.response.id);
                                    rn.first = false;
                                } else if out.response.lost_focus() {
                                    if ui.input(|i| i.key_pressed(Key::Escape)) {
                                        cancel_rename = true;
                                    } else {
                                        commit = Some((rn.path.clone(), rn.text.clone()));
                                    }
                                }
                            }
                            None => {
                                ui.add(
                                    egui::Label::new(txt(display_name(&e, show_ext))).truncate(),
                                );
                            }
                        }
                    });
                    if in_search {
                        row.col(|ui| {
                            let loc = e
                                .path
                                .parent()
                                .and_then(|p| p.strip_prefix(&t.path).ok())
                                .map(|p| {
                                    if p.as_os_str().is_empty() {
                                        ".".into()
                                    } else {
                                        p.to_string_lossy().into_owned()
                                    }
                                })
                                .unwrap_or_default();
                            ui.add(egui::Label::new(RichText::new(loc).color(weak)).truncate());
                        });
                    }
                    if show_date {
                        row.col(|ui| {
                            // Tarih, tür ve boyut sol hizalı: değer sütunun sol kenarında,
                            // başlıkla aynı hizada başlar (Explorer'ın sol hizalı düzeni).
                            ui.add_space(4.0);
                            ui.label(RichText::new(e.time_label.as_str()).color(weak));
                        });
                    }
                    if show_type {
                        row.col(|ui| {
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(type_name_cached(type_names, &e)).color(weak),
                                )
                                .truncate(),
                            );
                        });
                    }
                    if show_size {
                        row.col(|ui| {
                            ui.add_space(4.0);
                            let s = if e.is_dir {
                                dir_sizes
                                    .get(&e.path)
                                    .map(|s| fsutil::format_size(*s))
                                    .unwrap_or_default()
                            } else {
                                fsutil::format_size(e.size)
                            };
                            ui.label(RichText::new(s).color(weak));
                        });
                    }
                    // Sağdaki boşluk sütunu
                    row.col(|_ui| {});

                    let resp = row.response();
                    item_rects.push((idx, resp.rect));
                    if t.cursor == Some(idx) && !selected && t.selection.is_empty() {
                        painter.rect_stroke(
                            resp.rect.shrink(1.0),
                            4.0,
                            Stroke::new(1.0_f32, focus_line),
                            egui::StrokeKind::Inside,
                        );
                    }
                    handle_item_click(t, &resp, r, idx, selected, &e, actions);
                    if e.is_dir {
                        drop_target_p(&painter, &resp, &e.path, accent, actions);
                    }
                    if resp.secondary_clicked()
                        && !(NATIVE_MENU && resp.ctx.input(|i| i.modifiers.shift))
                    {
                        let pos = resp.interact_pointer_pos().unwrap_or_default();
                        actions.push(Action::OpenMenu {
                            target: menu_target_items(t, &e.path, e.is_dir, in_search),
                            pos,
                            full: false,
                        });
                    }
                });
            });

        // Sütun ayırıcıları yalnızca başlık satırında: Explorer'da da listenin
        // içinden çizgi geçmez, etiketler arasında kısa bir çizgi görünür.
        for r in head_cells.iter().skip(1) {
            let x = r.left() - 4.0;
            ui.painter().line_segment(
                [
                    egui::pos2(x, r.top() + 6.0),
                    egui::pos2(x, r.bottom() - 6.0),
                ],
                Stroke::new(1.0_f32, focus_line),
            );
        }

        ui.set_style(saved_style);

        // Kilidin hayalet serbest bırakması commit_rename'ın &mut self almasını
        // engeller; tablo çizildi, kilidi şimdi bırak.
        drop(dir_sizes);

        if let Some(label) = toggle_group {
            if !t.collapsed_groups.remove(&label) {
                t.collapsed_groups.insert(label);
            }
            t.view_dirty = true;
        }
        if cancel_rename {
            *renaming = None;
        }
        if let Some((p, text)) = commit {
            *renaming = None;
            self.commit_rename(p, text);
        }
    }

    pub(crate) fn grid_view(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let git = self.git_snapshot(ui.ctx());
        let folder_badges = git.as_ref().map(|g| g.folder_badges());
        let size = VIEW_LEVELS[self.view_level].0 as f32;
        // Explorer ölçüleri: 96 px simgede öğe aralığı ~122 px, ad en fazla 3 satır.
        // Yazı büyüdükçe etiket alanı da büyür; aksi hâlde adlar alt satırdaki grubun üstüne taşar.
        let f = text_factor();
        let tile_w = (size + 22.0 * f).max(80.0 * f);
        let tile_h = size + 76.0 * f;
        let gap = 4.0;
        let avail = ui.available_width() - 8.0;
        let cols = ((avail + gap) / (tile_w + gap)).floor().max(1.0) as usize;
        self.grid_cols = cols;
        let ctx = ui.ctx().clone();
        let px = icon_px(&ctx, size);

        let App {
            tabs,
            active,
            images,
            renaming,
            show_ext,
            accent,
            clipboard,
            item_rects,
            grid_scroll,
            type_names,
            pane_no,
            ..
        } = self;
        let (show_ext, accent) = (*show_ext, *accent);
        let pane_no = *pane_no;
        let t = &mut tabs[*active];
        let in_search = t.search.is_some();
        let n = t.view.len();
        let rows = n.div_ceil(cols);
        let cut_set: std::collections::HashSet<PathBuf> = match clipboard {
            Some((v, true)) => v.iter().cloned().collect(),
            _ => Default::default(),
        };
        let mut commit: Option<(PathBuf, String)> = None;
        let mut cancel_rename = false;

        let pl = pal_of(ui);
        // Satırlar: (y, yükseklik, tür). Gruplama yoksa yalnızca öğe satırları.
        let head_h = 34.0;
        let mut glines: Vec<(f32, f32, GLine)> = Vec::new();
        let mut y = 4.0;
        let push_rows =
            |glines: &mut Vec<(f32, f32, GLine)>, y: &mut f32, start: usize, len: usize| {
                for k in 0..len.div_ceil(cols) {
                    let a = start + k * cols;
                    glines.push((*y, tile_h + gap, GLine::Row(a, (a + cols).min(start + len))));
                    *y += tile_h + gap;
                }
            };
        if t.groups.is_empty() {
            push_rows(&mut glines, &mut y, 0, n);
        } else {
            for (gi, g) in t.groups.iter().enumerate() {
                glines.push((y, head_h, GLine::Head(gi)));
                y += head_h;
                push_rows(&mut glines, &mut y, g.start, g.len);
            }
        }
        let total_h = y + 8.0;
        let _ = rows;

        let mut area = egui::ScrollArea::vertical()
            .id_salt(("grid_scroll", pane_no))
            .auto_shrink(false)
            .drag_to_scroll(false);
        if t.scroll_to_cursor {
            if let Some(r) = t.cursor_row() {
                let top = glines
                    .iter()
                    .find(|(_, _, l)| matches!(l, GLine::Row(a, b) if r >= *a && r < *b))
                    .map(|(y, _, _)| *y)
                    .unwrap_or(0.0);
                let (off, vh) = grid_scroll[pane_no as usize];
                if top < off {
                    area = area.vertical_scroll_offset(top);
                } else if top + tile_h > off + vh && vh > 0.0 {
                    area = area.vertical_scroll_offset(top + tile_h - vh + gap);
                }
            }
            t.scroll_to_cursor = false;
        }
        let mut toggle_group: Option<String> = None;
        let out = area.show_viewport(ui, |ui, viewport| {
            let origin = ui.max_rect().min;
            let width = ui.available_width();
            ui.set_min_height(total_h);
            ui.set_min_width(width);
            let weak = ui.visuals().weak_text_color();
            let text_color = ui.visuals().text_color();
            for (ly, lh, line) in glines.iter() {
                if ly + lh < viewport.min.y || *ly > viewport.max.y {
                    continue;
                }
                let line_rect =
                    Rect::from_min_size(origin + egui::vec2(0.0, *ly), egui::vec2(width, *lh));
                let (row_start, row_end) = match line {
                    GLine::Head(gi) => {
                        let g = &t.groups[*gi];
                        if group_header(
                            ui,
                            line_rect
                                .with_max_x(line_rect.left() + 260.0)
                                .shrink2(egui::vec2(0.0, 3.0)),
                            crate::i18n::t(&g.label),
                            !g.collapsed,
                            egui::Id::new(("ghead", pane_no, &g.label)),
                        )
                        .clicked()
                        {
                            toggle_group = Some(g.label.clone());
                        }
                        continue;
                    }
                    GLine::Row(a, b) => (*a, *b),
                };
                let mut row_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(line_rect)
                        .layout(Layout::left_to_right(Align::Min)),
                );
                let ui = &mut row_ui;
                ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
                {
                    ui.add_space(4.0);
                    for r in row_start..row_end {
                        let idx = t.view[r];
                        let e = t.entries[idx].clone();
                        let selected = t.selection.contains(&idx);
                        let (rect, resp) = ui.allocate_exact_size(
                            egui::vec2(tile_w, tile_h),
                            Sense::click_and_drag(),
                        );
                        item_rects.push((idx, rect));
                        let painter = ui.painter().clone();
                        if selected {
                            painter.rect_filled(
                                rect,
                                R_CTRL,
                                if resp.hovered() { pl.sel_hover } else { pl.sel },
                            );
                        } else if resp.hovered() {
                            painter.rect_filled(rect, R_CTRL, pl.hover);
                        }
                        if t.cursor == Some(idx) && !selected && t.selection.is_empty() {
                            painter.rect_stroke(
                                rect,
                                R_CTRL,
                                Stroke::new(1.0_f32, pl.line),
                                egui::StrokeKind::Inside,
                            );
                        }
                        // Görsel
                        let img_rect = Rect::from_min_size(
                            rect.min + egui::vec2((tile_w - size) / 2.0, 8.0),
                            Vec2::splat(size),
                        );
                        let thumb = !e.is_dir && fsutil::has_thumbnail(&e.ext);
                        let (key, icon_only) = if thumb {
                            (format!("t{px}:{}", e.path.display()), false)
                        } else {
                            (icon_key(&e.path, e.is_dir, &e.ext, px, e.plain_dir), true)
                        };
                        let dim = e.hidden || cut_set.contains(&e.path);
                        let tint = if dim {
                            Color32::from_white_alpha(130)
                        } else {
                            Color32::WHITE
                        };
                        if e.is_dir && e.empty_dir {
                            paint_empty_folder(&painter, img_rect);
                        } else {
                            match images.get(&key, &e.path, px, icon_only) {
                                Img::Ready(tex) => {
                                    let r = fit_rect(tex.size_vec2(), img_rect);
                                    painter.image(
                                        tex.id(),
                                        r,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        tint,
                                    );
                                    if thumb && !icon_only {
                                        painter.rect_stroke(
                                            r,
                                            0.0,
                                            Stroke::new(1.0_f32, Color32::from_black_alpha(40)),
                                            egui::StrokeKind::Outside,
                                        );
                                    }
                                }
                                Img::Failed => paint_fallback(&painter, img_rect, e.is_dir),
                                Img::Pending => {}
                            }
                        }
                        // Ad (en fazla 2 satır, ortalı) ya da yeniden adlandırma kutusu
                        let name_rect = Rect::from_min_max(
                            egui::pos2(rect.left() + 4.0, img_rect.bottom() + 6.0),
                            egui::pos2(rect.right() - 4.0, rect.bottom() - 2.0),
                        );
                        let badge = if e.is_dir {
                            folder_badges.as_ref().and_then(|m| m.get(&e.path)).copied()
                        } else {
                            git.as_ref().and_then(|g| g.file_badge(&e.path))
                        };
                        if let Some(b) = badge {
                            // Nokta simge kutucuğunun sağ üst köşesinde durur; ad
                            // alanının soluna taşımak metni sıkıştırıyordu.
                            paint_git_badge(
                                &painter,
                                egui::pos2(img_rect.right() - 5.0, img_rect.top() + 5.0),
                                b,
                            );
                        }
                        match renaming.as_mut().filter(|rn| rn.path == e.path) {
                            Some(rn) => {
                                let mut child = ui.new_child(
                                    egui::UiBuilder::new()
                                        .max_rect(name_rect.expand2(egui::vec2(18.0, 0.0))),
                                );
                                let out = egui::TextEdit::singleline(&mut rn.text)
                                    .id(egui::Id::new(("inline_rename", pane_no)))
                                    .horizontal_align(Align::Center)
                                    .desired_width(f32::INFINITY)
                                    .show(&mut child);
                                if rn.first {
                                    out.response.request_focus();
                                    let stem = if e.is_dir {
                                        rn.text.chars().count()
                                    } else {
                                        rn.text
                                            .rfind('.')
                                            .filter(|&d| d > 0)
                                            .map(|d| rn.text[..d].chars().count())
                                            .unwrap_or(rn.text.chars().count())
                                    };
                                    let mut st = out.state.clone();
                                    st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                        egui::text::CCursor::new(0),
                                        egui::text::CCursor::new(stem),
                                    )));
                                    st.store(&ctx, out.response.id);
                                    rn.first = false;
                                } else if out.response.lost_focus() {
                                    if ctx.input(|i| i.key_pressed(Key::Escape)) {
                                        cancel_rename = true;
                                    } else {
                                        commit = Some((rn.path.clone(), rn.text.clone()));
                                    }
                                }
                            }
                            None => {
                                let mut job = egui::text::LayoutJob::simple(
                                    display_name(&e, show_ext),
                                    egui::TextStyle::Body.resolve(ui.style()),
                                    if dim { weak } else { text_color },
                                    name_rect.width(),
                                );
                                job.wrap.max_rows = 3;
                                job.wrap.break_anywhere = false;
                                job.halign = Align::Center;
                                let galley = painter.layout_job(job);
                                painter.galley(
                                    egui::pos2(name_rect.center().x, name_rect.top()),
                                    galley,
                                    text_color,
                                );
                            }
                        }

                        handle_item_click(t, &resp, r, idx, selected, &e, actions);
                        if e.is_dir {
                            drop_target_p(&painter, &resp, &e.path, accent, actions);
                        }
                        let tn = type_name_cached(type_names, &e);
                        let resp = resp.on_hover_ui(|ui| {
                            ui.label(RichText::new(&e.name).strong());
                            ui.label(crate::i18n::tf("Tür: {}", &[&tn]));
                            if !e.is_dir {
                                ui.label(crate::i18n::tf(
                                    "Boyut: {}",
                                    &[&fsutil::format_size(e.size)],
                                ));
                            }
                            ui.label(crate::i18n::tf("Değiştirme: {}", &[&e.time_label]));
                        });
                        if resp.secondary_clicked()
                            && !(NATIVE_MENU && resp.ctx.input(|i| i.modifiers.shift))
                        {
                            let pos = resp.interact_pointer_pos().unwrap_or_default();
                            actions.push(Action::OpenMenu {
                                target: menu_target_items(t, &e.path, e.is_dir, in_search),
                                pos,
                                full: false,
                            });
                        }
                    }
                }
            }
        });
        grid_scroll[pane_no as usize] = (out.state.offset.y, out.inner_rect.height());
        if let Some(label) = toggle_group {
            if !t.collapsed_groups.remove(&label) {
                t.collapsed_groups.insert(label);
            }
            t.view_dirty = true;
        }

        if cancel_rename {
            *renaming = None;
        }
        if let Some((p, text)) = commit {
            *renaming = None;
            self.commit_rename(p, text);
        }
    }
}

// ---------------------------------------------------------------- view helpers

fn drop_target_p(
    painter: &egui::Painter,
    resp: &egui::Response,
    target: &Path,
    accent: Color32,
    actions: &mut Vec<Action>,
) -> bool {
    let mut hovering = false;
    if let Some(p) = resp.dnd_hover_payload::<DragPaths>() {
        if !p.0.iter().any(|s| s == target || target.starts_with(s)) {
            painter.rect(
                resp.rect,
                4.0,
                accent.gamma_multiply(0.18),
                Stroke::new(1.5_f32, accent),
                egui::StrokeKind::Inside,
            );
            hovering = true;
        }
    }
    if let Some(p) = resp.dnd_release_payload::<DragPaths>() {
        let (ctrl, shift) = resp.ctx.input(|i| (i.modifiers.ctrl, i.modifiers.shift));
        actions.push(Action::DropPaths {
            paths: p.0.clone(),
            target: target.to_path_buf(),
            ctrl,
            shift,
        });
    }
    hovering
}

/// Ayrıntılar görünümünde bir satır: grup başlığı ya da `view` içindeki öğe
enum Line {
    Head(usize),
    Item(usize),
}

/// Simge görünümünde bir satır: grup başlığı ya da `view[a..b]`
enum GLine {
    Head(usize),
    Row(usize, usize),
}

/// Satır/kutu tıklama mantığı (Explorer ile aynı)
fn handle_item_click(
    t: &mut Tab,
    resp: &egui::Response,
    row: usize,
    idx: usize,
    selected: bool,
    e: &Entry,
    actions: &mut Vec<Action>,
) {
    let (ctrl, shift) = resp.ctx.input(|i| (i.modifiers.ctrl, i.modifiers.shift));
    if resp.clicked() {
        if ctrl {
            if !t.selection.remove(&idx) {
                t.selection.insert(idx);
            }
            t.cursor = Some(idx);
            t.anchor = Some(idx);
        } else if shift {
            t.select_range_to(row);
        } else {
            t.select_only(idx);
        }
    }
    if resp.double_clicked() {
        actions.push(Action::OpenEntry(e.path.clone(), e.is_dir));
    }
    if resp.middle_clicked() && e.is_dir {
        actions.push(Action::NewTab(e.path.clone()));
    }
    if (resp.secondary_clicked() || resp.drag_started()) && !selected {
        t.select_only(idx);
    }
    if resp.drag_started() {
        let paths = t.selected_paths();
        if !paths.is_empty() {
            DragAndDrop::set_payload(&resp.ctx, DragPaths(paths));
        }
    }
    if NATIVE_MENU && resp.secondary_clicked() && shift {
        actions.push(Action::ShellMenu {
            extended: true,
            background: false,
        });
    }
}
