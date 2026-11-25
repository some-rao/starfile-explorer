//! Quick Look and inline previews (text, media, folders).

use crate::app::*;
use super::metadata::*;

impl App {
    /// Boşluk: seçili öğeyi (dosya ya da klasör) yerleşik katmanda önizle.
    pub(crate) fn open_quick_look(&mut self) {
        let Some(entry) = self.tab().selected_entries().into_iter().next().cloned() else {
            return;
        };
        self.quick = Some(QuickLook::new(entry));
    }

    /// Yerleşik Hızlı Önizleme katmanı: karartılmış zemin üzerinde, kendi başlık
    /// çubuğu olan yuvarlatılmış bir kart. Başlıkta dosya adı, türü, *Aç*,
    /// *Birlikte aç…* ve kapatma düğmesi bulunur; gövde yalnızca içeriktir.
    pub(crate) fn quick_look_ui(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let Some(mut ql) = self.quick.take() else {
            return;
        };
        // Liste seçimi değiştiyse katman da onu izler (ok tuşlarıyla gezinme).
        let sel = self.tabs[self.active]
            .selected_entries()
            .first()
            .cloned()
            .cloned();
        if let Some(e) = sel {
            if e.path != ql.entry.path {
                self.quick = Some(QuickLook::new(e));
                return;
            }
        }
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let screen = ctx.screen_rect();
        let size = egui::vec2(
            (screen.width() * 0.72).clamp(380.0, 1180.0),
            (screen.height() * 0.78).clamp(280.0, 940.0),
        );
        let title = if crate::tab::is_virtual(&ql.entry.path) {
            self.loc_name(&ql.entry.path)
        } else {
            path_label(&ql.entry.path)
        };
        let tn = type_name_cached(&mut self.type_names, &ql.entry);
        let sub = if ql.entry.is_dir {
            tn
        } else {
            format!("{} · {}", tn, fsutil::format_size(ql.entry.size))
        };

        // Arkadaki perde: uygulamayı karartır, dışına tıklanınca kapanır.
        egui::Area::new(egui::Id::new("ql_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(r, 0.0, Color32::from_black_alpha(40));
                if resp.clicked() {
                    close = true;
                }
            });

        let p = pal(ctx.style().visuals.dark_mode);
        egui::Window::new(title.clone())
            // Yeni kimlik: eski (başlık çubuklu) pencerenin kayıtlı boyutu/konumu
            // devralınmasın.
            .order(egui::Order::Foreground)
            .id(egui::Id::new("quick_look_v2"))
            .title_bar(false)
            .resizable(true)
            .movable(true)
            .collapsible(false)
            .vscroll(false)
            .hscroll(false)
            .constrain_to(screen)
            .default_size(size)
            .default_pos(screen.center() - size * 0.5)
            .frame(
                egui::Frame::new()
                    .fill(p.content)
                    .stroke(Stroke::new(1.0_f32, p.line))
                    .corner_radius(10.0)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 10],
                        blur: 28,
                        spread: 0,
                        color: Color32::from_black_alpha(90),
                    })
                    .inner_margin(egui::Margin::same(0)),
            )
            .show(ctx, |ui| {
                let pw = pal_of(ui);
                let weak = pw.weak;
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 14,
                        right: 10,
                        top: 10,
                        bottom: 10,
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let ipx = icon_px(ctx, 32.0);
                            let ikey = icon_key(
                                &ql.entry.path,
                                ql.entry.is_dir,
                                &ql.entry.ext,
                                ipx,
                                ql.entry.plain_dir,
                            );
                            let (ir, _) =
                                ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::hover());
                            if let Img::Ready(tex) =
                                self.images.get(&ikey, &ql.entry.path, ipx, true)
                            {
                                ui.painter().image(
                                    tex.id(),
                                    fit_rect(tex.size_vec2(), ir),
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            ui.add_space(2.0);
                            ui.vertical(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(title.clone()).size(text_size(13.5)),
                                    )
                                    .truncate(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(sub.clone())
                                            .size(text_size(11.0))
                                            .color(weak),
                                    )
                                    .truncate(),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if flat_icon(ui, g::CLOSE, egui::vec2(28.0, 28.0), 12.0, true)
                                    .on_hover_text(crate::i18n::t("Kapat"))
                                    .clicked()
                                {
                                    close = true;
                                }
                                if !ql.entry.is_dir
                                    && ui
                                        .add(
                                            egui::Button::new(crate::i18n::t("Birlikte aç…"))
                                                .min_size(egui::vec2(0.0, 26.0)),
                                        )
                                        .clicked()
                                {
                                    actions.push(Action::OpenWith(ql.entry.path.clone()));
                                }
                                if ui
                                    .add(
                                        egui::Button::new(crate::i18n::t("Aç"))
                                            .min_size(egui::vec2(0.0, 26.0)),
                                    )
                                    .clicked()
                                {
                                    actions.push(Action::OpenEntry(
                                        ql.entry.path.clone(),
                                        ql.entry.is_dir,
                                    ));
                                }
                            });
                        });
                    });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("ql_body")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        egui::Frame::new()
                            .inner_margin(egui::Margin {
                                left: 14,
                                right: 14,
                                top: 12,
                                bottom: 14,
                            })
                            .show(ui, |ui| {
                                self.preview_body(ui, &ql.entry, &mut ql.store);
                            });
                    });
            });
        if close {
            self.quick = None;
        } else {
            self.quick = Some(ql);
        }
    }

    /// Hızlı Önizleme katmanının gövdesi.
    ///
    /// Klasörler için başlık, öğe sayıları ve içerik listesi; PDF/video/ses/HTML
    /// için gömülü görüntüleyici; Markdown ve düz metin için biçimlendirilmiş
    /// metin; zip/ofis/kurulum gibi ikili dosyalar için meta veri dökümü
    /// gösterilir.
    pub(crate) fn preview_body(&mut self, ui: &mut egui::Ui, e: &Entry, store: &mut Preview) {
        let ctx = ui.ctx().clone();
        let sid = ui.id().with("pv");
        let type_name = type_name_cached(&mut self.type_names, e);
        let media = if e.is_dir {
            None
        } else {
            crate::media::of_ext(&e.ext)
        };
        let thumb = !e.is_dir && fsutil::has_thumbnail(&e.ext);
        // Gömülü görüntüleyici (PDF/ses/video/HTML) hazır olduğunda büyük küçük
        // resim gösterilmez; hazırlanırken yer tutucu olarak gösterilir. HTML
        // için hiç gösterilmez: sayfa başlığın hemen altında başlar.
        let hero = !e.is_dir
            && !matches!(media, Some(crate::media::MediaKind::Html))
            && (media.is_none() || !self.media_ready(media));
        const UV: Rect = Rect {
            min: Pos2 { x: 0.0, y: 0.0 },
            max: Pos2 { x: 1.0, y: 1.0 },
        };

        if hero && thumb {
            // Hızlı Önizleme: başlık pencerenin kendi çubuğunda. Görsel/PDF
            // küçük resmi alanı kaplar; altına dosya ayrıntısı eklenmez.
            let px = icon_px(&ctx, 640.0);
            let key = format!("t{px}:{}", e.path.display());
            let h = (ui.available_height() - 16.0).clamp(240.0, 780.0);
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), h), Sense::hover());
            if let Img::Ready(tex) = self.images.get(&key, &e.path, px, false) {
                let r = fit_rect(tex.size_vec2(), rect);
                ui.painter().image(tex.id(), r, UV, Color32::WHITE);
            }
        }

        if e.is_dir {
            self.folder_preview(ui, e);
            return;
        }
        if let Some(k) = media {
            // HTML: gömülü tarayıcı kullanılamıyorsa ham kaynak metnine düşülür
            // (aşağıdaki metin yolu); diğer türlerde meta veri kartı yeterli.
            if k != crate::media::MediaKind::Html || !self.web.failed() {
                self.media_preview(ui, e, k);
                return;
            }
        }
        // Küçük resmi olan görseller: Hızlı Önizleme'de yalnızca görsel
        // (ayrıntı kartı istenmiyor).
        if thumb {
            return;
        }
        if e.size == 0 {
            metadata_block(ui, e, &type_name, &sid);
            return;
        }
        ensure_preview(store, &e.path, &ctx);
        let data = store.data.lock().unwrap();
        match data.as_ref() {
            Some((p, PreviewData::Text(s))) if p == &e.path => {
                let colors = code_colors(ui, self.accent);
                let is_md = is_markdown_ext(&e.ext);
                let lang = if self.highlight {
                    crate::highlight::Lang::from_path(&e.path)
                } else {
                    None
                };
                let max_h = (ui.available_height() - 12.0).max(240.0);
                text_frame(ui, max_h, "text", |ui| {
                    if is_md {
                        ui.set_width(ui.available_width());
                        crate::markdown::render(
                            ui,
                            s,
                            &crate::markdown::Md {
                                c: colors,
                                size: text_size(14.0),
                            },
                        );
                    } else {
                        let job = crate::highlight::job(lang, s, text_size(12.5), colors);
                        ui.add(egui::Label::new(job).extend());
                    }
                });
            }
            Some((p, PreviewData::Error(err))) if p == &e.path => {
                ui.label(RichText::new(crate::i18n::tf("Önizleme yapılamadı: {}", &[err])).weak());
                ui.add_space(6.0);
                metadata_block(ui, e, &type_name, &sid);
            }
            Some((p, _)) if p == &e.path => {
                metadata_block(ui, e, &type_name, &sid);
            }
            _ => busy(ui),
        }
    }

    /// Gömülü görüntüleyici (WebView2) bu türü gösterebiliyor mu?
    pub(crate) fn media_ready(&self, media: Option<crate::media::MediaKind>) -> bool {
        media.is_some() && self.web.ready()
    }

    /// PDF, video ve ses: gömülü görüntüleyici; hazır değilse küçük resim/meta veri.
    pub(crate) fn media_preview(&mut self, ui: &mut egui::Ui, e: &Entry, kind: crate::media::MediaKind) {
        let accent = hex_color(self.accent);
        // Oynatıcı sayfası, çevresindeki yüzeyle aynı arka planı kullanır; böylece
        // web görünümünün kenarında renk sıçraması olmaz.
        let bg = hex_color(pal_of(ui).content);
        if self.web.ready() {
            // Hızlı Önizleme'de oynatıcı pencereyi doldurur: kart ortada
            // küçük bir ada gibi kalmasın.
            let h = match kind {
                crate::media::MediaKind::Audio => (ui.available_height() - 8.0).clamp(220.0, 900.0),
                // HTML: Hızlı Önizleme'de pencereyi doldurur.
                crate::media::MediaKind::Html => (ui.available_height() - 8.0).max(240.0),
                _ => (ui.available_height() - 8.0).max(200.0),
            };
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), h), Sense::hover());
            self.web_want = Some(crate::webview::Want {
                path: e.path.clone(),
                kind,
                rect,
                dark: ui.visuals().dark_mode,
                accent: accent.clone(),
                bg,
            });
            return;
        }
        // WebView2 henüz hazırlanıyor: alan ayrılır (yerleşim zıplamasın), istek
        // yine gönderilir ki ortam oluşturulsun; altında meta veri gösterilir.
        let weak = ui.visuals().weak_text_color();
        let failed = self.web.failed();
        let h = match kind {
            crate::media::MediaKind::Audio => (ui.available_height() - 8.0).clamp(220.0, 900.0),
            _ => 260.0,
        };
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), Sense::hover());
        if !failed {
            self.web_want = Some(crate::webview::Want {
                path: e.path.clone(),
                kind,
                rect,
                dark: ui.visuals().dark_mode,
                accent: accent.clone(),
                bg,
            });
        }
        ui.add_space(4.0);
        let note = if failed {
            crate::i18n::t("Gömülü görüntüleyici kullanılamıyor")
        } else {
            crate::i18n::t("Önizleme hazırlanıyor…")
        };
        ui.label(RichText::new(note).size(text_size(12.0)).color(weak));
        if !failed {
            // Tamamlanma geri çağrısı da yeniden çizim ister; yine de emniyet için.
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    /// Klasör: başlığın altında öğe sayıları ve içerik listesi.
    pub(crate) fn folder_preview(&mut self, ui: &mut egui::Ui, e: &Entry) {
        let ctx = ui.ctx().clone();
        let weak = ui.visuals().weak_text_color();
        let list = self.children_for(&e.path, &ctx);
        let dirs = list.iter().filter(|c| c.is_dir).count();
        let files = list.len() - dirs;
        if !list.is_empty() {
            ui.label(
                RichText::new(crate::i18n::tf(
                    "{} Dosya, {} Klasör",
                    &[&files.to_string(), &dirs.to_string()],
                ))
                .weak(),
            );
            ui.add_space(2.0);
        }
        ui.label(RichText::new(e.time_label.as_str()).color(weak));
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);
        ui.label(
            RichText::new(crate::i18n::t("Klasör içeriği"))
                .size(text_size(12.0))
                .color(weak),
        );
        ui.add_space(4.0);
        if list.is_empty() {
            // Okuma sürüyorsa boş mesajı gösterme.
            if self.peek_pending.contains(&e.path) {
                busy(ui);
            } else {
                ui.label(RichText::new(crate::i18n::t("Bu klasör boş.")).weak());
            }
            return;
        }
        let max_h = (ui.available_height() - 8.0).max(160.0);
        egui::ScrollArea::vertical()
            .id_salt(ui.id().with("folder_children"))
            .max_height(max_h)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for c in list.iter().take(500) {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        draw_icon(ui.painter(), &mut self.images, &c.path, c.is_dir, &c.ext, r);
                        ui.add_space(2.0);
                        ui.add(egui::Label::new(RichText::new(&c.name)).truncate());
                        if !c.is_dir {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(fsutil::format_size(c.size))
                                        .size(text_size(11.0))
                                        .color(weak),
                                );
                            });
                        }
                    });
                }
            });
    }

    /// Klasör içeriği önbelleği; yoksa arka planda okumayı başlatır.
    pub(crate) fn children_for(&mut self, dir: &Path, ctx: &egui::Context) -> Arc<[Entry]> {
        if let Some(v) = self.peek.get(dir) {
            return v.clone();
        }
        if self.peek_pending.insert(dir.to_path_buf()) {
            let dir = dir.to_path_buf();
            let hidden = self.show_hidden;
            let tx = self.peek_tx.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let v = fsutil::read_children(&dir, hidden, 500);
                let _ = tx.send((dir, v));
                ctx.request_repaint();
            });
        }
        Arc::from([])
    }

    pub(crate) fn poll_peek(&mut self) {
        while let Ok((dir, v)) = self.peek_rx.try_recv() {
            self.peek_pending.remove(&dir);
            self.peek.insert(dir, v.into());
        }
    }
}
