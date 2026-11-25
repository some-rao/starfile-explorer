//! Modal dialogs.

use crate::app::*;

impl App {
    pub(crate) fn dialogs(&mut self, ctx: &egui::Context) {
        let mut dialog = std::mem::replace(&mut self.dialog, Dialog::None);
        let mut keep = true;
        match &mut dialog {
            Dialog::None => keep = false,
            Dialog::ConfirmDelete { paths } => {
                let resp = egui::Modal::new(egui::Id::new("confirm")).show(ctx, |ui| {
                    ui.set_width(440.0);
                    ui.heading(crate::i18n::t("Kalıcı olarak silinsin mi?"));
                    ui.add_space(4.0);
                    let what = if paths.len() == 1 {
                        format!("\"{}\"", path_label(&paths[0]))
                    } else {
                        crate::i18n::tf("Bu {} öğe", &[&paths.len()])
                    };
                    ui.label(crate::i18n::tf(
                        "{} geri dönüşüm kutusuna gitmeden silinecek. Bu işlem geri alınamaz.",
                        &[&what],
                    ));
                    for p in paths.iter().take(5) {
                        ui.label(RichText::new(format!("•  {}", path_label(p))).weak());
                    }
                    if paths.len() > 5 {
                        ui.label(
                            RichText::new(crate::i18n::tf(
                                "… ve {} öğe daha",
                                &[&(paths.len() - 5)],
                            ))
                            .weak(),
                        );
                    }
                    ui.add_space(10.0);
                    let mut done = false;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(crate::i18n::t("Vazgeç"))
                                    .min_size(egui::vec2(90.0, 30.0)),
                            )
                            .clicked()
                        {
                            done = true;
                        }
                        let del = ui.add(
                            egui::Button::new(
                                RichText::new(crate::i18n::t("Kalıcı olarak sil"))
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(196, 43, 28))
                            .min_size(egui::vec2(140.0, 30.0)),
                        );
                        if del.clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                            self.push_job(
                                fsutil::spawn_delete(std::mem::take(paths), true, ctx.clone()),
                                false,
                            );
                            done = true;
                        }
                    });
                    done
                });
                if resp.inner || resp.should_close() {
                    keep = false;
                }
            }
            Dialog::Conflict {
                files,
                dest,
                cut,
                names,
            } => {
                let mut choice: Option<Option<Conflict>> = None;
                let resp = egui::Modal::new(egui::Id::new("conflict")).show(ctx, |ui| {
                    ui.set_width(480.0);
                    ui.heading(if *cut {
                        crate::i18n::t("Dosyaları değiştir veya atla")
                    } else {
                        crate::i18n::t("Dosyaları değiştir veya atla")
                    });
                    ui.add_space(4.0);
                    ui.label(crate::i18n::tf(
                        "Hedef \"{}\" klasöründe aynı adlı {} öğe var:",
                        &[&path_label(dest), &names.len()],
                    ));
                    for n in names.iter().take(5) {
                        ui.label(RichText::new(format!("•  {n}")).weak());
                    }
                    if names.len() > 5 {
                        ui.label(
                            RichText::new(crate::i18n::tf(
                                "… ve {} öğe daha",
                                &[&(names.len() - 5)],
                            ))
                            .weak(),
                        );
                    }
                    ui.add_space(10.0);
                    let big = |ui: &mut egui::Ui, icon: &str, title: &str, sub: &str| {
                        ui.add_sized(
                            [ui.available_width(), 46.0],
                            egui::Button::new(icon_label(
                                ui,
                                icon,
                                None,
                                &format!("{title}\n{sub}"),
                            )),
                        )
                        .clicked()
                    };
                    if big(
                        ui,
                        "✔",
                        crate::i18n::t("Hedefteki dosyaları değiştir"),
                        crate::i18n::t(
                            "Klasörler birleştirilir, aynı adlı dosyaların üzerine yazılır",
                        ),
                    ) {
                        choice = Some(Some(Conflict::Replace));
                    }
                    if big(
                        ui,
                        "↷",
                        crate::i18n::t("Bu dosyaları atla"),
                        crate::i18n::t("Aynı adlı öğeler kopyalanmaz"),
                    ) {
                        choice = Some(Some(Conflict::Skip));
                    }
                    if big(
                        ui,
                        "⧉",
                        crate::i18n::t("İkisini de sakla"),
                        crate::i18n::t("Yeni öğeler \"- Kopya\" ekiyle adlandırılır"),
                    ) {
                        choice = Some(Some(Conflict::KeepBoth));
                    }
                    ui.add_space(6.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(crate::i18n::t("İptal")).clicked() {
                            choice = Some(None);
                        }
                    });
                });
                if resp.should_close() {
                    choice = Some(None);
                }
                if let Some(c) = choice {
                    keep = false;
                    if let Some(c) = c {
                        let j = fsutil::spawn_transfer(
                            std::mem::take(files),
                            dest.clone(),
                            *cut,
                            c,
                            ctx.clone(),
                        );
                        self.push_job(j, true);
                    }
                }
            }
            #[cfg(not(windows))]
            Dialog::Properties(pr) => {
                let images = &mut self.images;
                let out = pr.show(ctx, &mut |ui, path, is_dir, ext, size| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
                    draw_icon(ui.painter(), images, path, is_dir, ext, rect);
                });
                if out.close {
                    keep = false;
                }
                if let Some((from, to)) = out.renamed {
                    self.undo.push(UndoOp::Rename {
                        from,
                        to: to.clone(),
                    });
                    self.reload_active(Some(to));
                } else if out.refresh {
                    self.reload_active(None);
                }
                if let Some(e) = out.error {
                    self.toast(e, true);
                }
            }
            Dialog::BatchRename {
                items,
                pattern,
                start,
            } => {
                let plan = batch_rename_plan(items, pattern, *start);
                let mut run = false;
                let mut cancel = false;
                let resp = egui::Modal::new(egui::Id::new("batch_rename")).show(ctx, |ui| {
                    ui.set_width(560.0);
                    ui.heading(crate::i18n::t("Toplu yeniden adlandır"));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(crate::i18n::t("Ad kalıbı"));
                        ui.add(
                            egui::TextEdit::singleline(pattern)
                                .desired_width(280.0)
                                .hint_text("{name}"),
                        );
                        ui.label(crate::i18n::t("Başlangıç numarası"));
                        ui.add(egui::DragValue::new(start).range(0..=999_999));
                    });
                    ui.label(
                        RichText::new(crate::i18n::t(
                            "{name} özgün ad, {n} sıra numarası, {date} tarih",
                        ))
                        .weak()
                        .size(text_size(12.0)),
                    );
                    ui.add_space(8.0);
                    match &plan {
                        Ok(plan) => {
                            ui.label(
                                RichText::new(crate::i18n::tf(
                                    "{} öğe yeniden adlandırılacak",
                                    &[&plan.len()],
                                ))
                                .weak(),
                            );
                            egui::ScrollArea::vertical()
                                .id_salt("batch_rename_preview")
                                .max_height(260.0)
                                .show(ui, |ui| {
                                    for (from, to) in plan.iter().take(200) {
                                        let old = from
                                            .file_name()
                                            .map(|n| n.to_string_lossy().into_owned())
                                            .unwrap_or_default();
                                        let new = to
                                            .file_name()
                                            .map(|n| n.to_string_lossy().into_owned())
                                            .unwrap_or_default();
                                        ui.label(format!("{old}  →  {new}"));
                                    }
                                });
                        }
                        Err(e) => {
                            ui.label(
                                RichText::new(e.clone()).color(Color32::from_rgb(196, 43, 28)),
                            );
                        }
                    }
                    ui.add_space(10.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(crate::i18n::t("Vazgeç")).clicked() {
                            cancel = true;
                        }
                        let ready = plan.as_ref().is_ok_and(|p| !p.is_empty());
                        let ok = ui.add_enabled(
                            ready,
                            egui::Button::new(crate::i18n::t("Yeniden adlandır"))
                                .min_size(egui::vec2(140.0, 30.0)),
                        );
                        if ok.clicked() || (ready && ui.input(|i| i.key_pressed(Key::Enter))) {
                            run = true;
                        }
                    });
                });
                if resp.should_close() || cancel {
                    keep = false;
                }
                if run {
                    self.apply_batch_rename(items, pattern, *start);
                    keep = false;
                }
            }
            Dialog::Help => {
                let resp = egui::Modal::new(egui::Id::new("help")).show(ctx, |ui| {
                    ui.set_width(560.0);
                    ui.heading(crate::i18n::t("Klavye kısayolları"));
                    ui.label(RichText::new(crate::i18n::t("Dosya Gezgini'ndeki kısayolların hepsi aynı; ekstralar ★ ile işaretli.")).weak());
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .id_salt("help_scroll")
                        .max_height(480.0)
                        .show(ui, |ui| {
                        egui::Grid::new("keys").num_columns(2).striped(true).spacing([16.0, 6.0]).show(ui, |ui| {
                            for (k, d) in HELP.iter().filter(|(k, _)| NATIVE_MENU || !k.contains("F10")) {
                                ui.label(RichText::new(crate::i18n::t(k)).monospace().strong());
                                ui.label(crate::i18n::t(d));
                                ui.end_row();
                            }
                        });
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        // Sürüm ve hata bildirmek, güncelleme bakmak için proje sayfası
                        ui.label(RichText::new(format!("{} {}", crate::APP_NAME, env!("CARGO_PKG_VERSION"))).weak());
                        ui.hyperlink_to("GitHub", env!("CARGO_PKG_REPOSITORY"));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.button(crate::i18n::t("Kapat")).clicked()).inner
                    })
                    .inner
                });
                if resp.inner || resp.should_close() {
                    keep = false;
                }
            }
        }
        if keep {
            self.dialog = dialog;
        }
    }
}

// ---------------------------------------------------------------- keyboard help

const HELP: &[(&str, &str)] = &[
    ("Enter / çift tık", "Aç"),
    ("Alt+Sol / Alt+Sağ", "Geri / İleri (farenin yan tuşları da)"),
    ("Alt+Yukarı / Backspace", "Üst klasör"),
    (
        "Ctrl+L / Alt+D / F4",
        "Adres çubuğu (Tab ile otomatik tamamla)",
    ),
    (
        "Ctrl+K / Ctrl+E / Ctrl+F / F3",
        "Komut paleti: dosya ara, komut çalıştır, yol aç ★",
    ),
    (
        "Ctrl+C / Ctrl+X / Ctrl+V",
        "Kopyala / Kes / Yapıştır (Explorer ile karşılıklı)",
    ),
    (
        "Ctrl+Z",
        "Geri al: yeniden adlandırma, taşıma, kopyalama, silme",
    ),
    ("F2", "Yeniden adlandır (yerinde)"),
    ("Del / Shift+Del", "Geri dönüşüm kutusuna / kalıcı sil"),
    ("Ctrl+Shift+N", "Yeni klasör"),
    ("Ctrl+A", "Tümünü seç"),
    ("Shift+ok / Ctrl+Boşluk", "Aralık seç / tek tek seç"),
    ("Harf yazmak", "O harfle başlayan öğeye atla"),
    ("Alt+Enter", "Özellikler"),
    ("Boşluk", "Peek ile önizleme (PowerToys)"),
    ("Ctrl+Shift+1…6", "Çok büyük … ayrıntılar görünümü"),
    ("Ctrl+fare tekerleği", "Simge boyutunu değiştir"),
    ("Ctrl+T / Ctrl+W", "Yeni sekme / sekmeyi kapat"),
    ("Ctrl+Tab / Ctrl+1…9", "Sekmeler arası geçiş"),
    ("Ctrl+N", "Yeni pencere"),
    ("Shift+sağ tık / Shift+F10", "Windows'un tam sağ tık menüsü"),
    ("Orta tık", "Klasörü yeni sekmede aç / sekmeyi kapat ★"),
    (
        "Sürükle-bırak",
        "Aynı sürücü: taşı, farklı sürücü: kopyala (Ctrl: kopyala, Shift: taşı)",
    ),
    ("Ctrl+Shift+C", "Yolu kopyala"),
    ("Ctrl+D", "Hızlı erişime sabitle ★"),
    ("Ctrl+H", "Gizli öğeleri göster/gizle ★"),
    ("F5 / Ctrl+R", "Yenile"),
    ("F11", "Tam ekran"),
    ("Esc", "Aramayı kapat / filtreyi temizle / seçimi kaldır"),
];
