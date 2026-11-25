//! Metadata blocks and preview chrome shared by preview views.

use crate::app::*;

/// Metin/Markdown önizlemesi için çerçeveli kaydırma alanı. `salt` her çağrı
/// yerinin kimliğini ayırır (aynı karede iki önizleme çizilirse çakışmasın).
pub(crate) fn text_frame(ui: &mut egui::Ui, max_h: f32, salt: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .corner_radius(6.0)
        .inner_margin(8)
        .show(ui, |ui| {
            egui::ScrollArea::both()
                .id_salt(("pv_scroll", salt))
                .max_height(max_h)
                .auto_shrink([false, true])
                .show(ui, add);
        });
}

/// Önizlenemeyen dosyalar için ayrıntı dökümü (Explorer'ın "Ayrıntılar" sekmesi gibi).
pub(crate) fn metadata_block(ui: &mut egui::Ui, e: &Entry, type_name: &str, id: &egui::Id) {
    let weak = ui.visuals().weak_text_color();
    let value_w = (ui.available_width() - 96.0).max(80.0);
    egui::Grid::new(id.with("meta"))
        .num_columns(2)
        .spacing([10.0, 5.0])
        .max_col_width(value_w)
        .show(ui, |ui| {
            let row = |ui: &mut egui::Ui, k: &str, v: &str| {
                ui.add(egui::Label::new(RichText::new(k).color(weak)).wrap());
                ui.add(egui::Label::new(RichText::new(v)).wrap());
                ui.end_row();
            };
            row(ui, crate::i18n::t("Ad"), &e.name);
            row(ui, crate::i18n::t("Tür"), type_name);
            if !e.is_dir {
                row(ui, crate::i18n::t("Boyut"), &fsutil::format_size(e.size));
            }
            row(ui, crate::i18n::t("Değiştirme tarihi"), &e.time_label);
            let created = fsutil::format_time(e.created);
            if !created.is_empty() {
                row(ui, crate::i18n::t("Olusturma"), &created);
            }
            row(ui, crate::i18n::t("Yol"), &e.path.display().to_string());
        });
}

/// Arka plan okuması sürüyor: dönen gösterge + yeniden çizim isteği.
pub(crate) fn busy(ui: &mut egui::Ui) {
    ui.add_space(8.0);
    ui.spinner();
    // Sonuç geldiğinde iş parçacığı yeniden çizim ister; bu yalnızca emniyet ağı.
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(100));
}
