//! Overlay drawing: input, rows and footer.

use crate::app::*;
use super::*;

impl crate::app::App {
    pub(crate) fn palette_draw(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let screen = ctx.screen_rect();
        let width = (screen.width() - 48.0)
            .clamp(300.0, 720.0)
            .min((screen.width() - 16.0).max(240.0));
        let max_height = (screen.height() * 0.62)
            .clamp(220.0, 540.0)
            .min((screen.height() - 120.0).max(200.0));
        let input_height = crate::app::text_size(46.0);
        let footer_height = crate::app::text_size(28.0);
        // Input, the two separator lines and the 6 px bottom padding.
        let list_max =
            (max_height - input_height - footer_height - 8.0).max(crate::app::text_size(80.0));

        let mut card_rect = Rect::NOTHING;
        let mut activated: Option<usize> = None;

        // A transparent click catcher: clicks outside the card close the
        // palette, but nothing is dimmed. Overlays must stay as bright as the
        // rest of the app.
        let backdrop = egui::Area::new(egui::Id::new("palette_backdrop"))
            .fixed_pos(screen.min)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let (_, response) = ui.allocate_exact_size(screen.size(), Sense::click());
                response
            });

        egui::Area::new(egui::Id::new("palette_card"))
            .anchor(
                Align2::CENTER_TOP,
                Vec2::new(0.0, (screen.height() * 0.12).max(40.0)),
            )
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_width(width);
                let palette = crate::app::pal(ui.visuals().dark_mode);

                let card = egui::Frame::new()
                    .fill(palette.content)
                    .stroke(Stroke::new(1.0_f32, palette.line))
                    .corner_radius(10.0)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 10],
                        blur: 28,
                        spread: 0,
                        color: Color32::from_black_alpha(if ui.visuals().dark_mode {
                            120
                        } else {
                            46
                        }),
                    })
                    .show(ui, |ui| {
                        ui.set_width(width);
                        // Every row is laid out by hand, so the default gap
                        // between widgets would widen the card and push the
                        // right-aligned meta text against the border.
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        self.palette_input(ui, &palette);
                        palette_separator(ui, &palette);

                        egui::ScrollArea::vertical()
                            .id_salt("palette_list")
                            .max_height(list_max)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                activated = self.palette_rows(ui, &palette);
                            });

                        palette_separator(ui, &palette);
                        self.palette_footer(ui, &palette);
                        ui.add_space(6.0);
                    });
                card_rect = card.response.rect;
            });

        if let Some(index) = activated {
            if let Some(palette) = self.palette.as_mut() {
                palette.cursor = index;
            }
            self.palette_activate(actions);
        }

        if backdrop.inner.clicked() {
            let inside = ctx
                .input(|input| input.pointer.interact_pos())
                .map(|pos| card_rect.contains(pos))
                .unwrap_or(false);
            if !inside {
                self.close_palette();
            }
        }
    }

    pub(crate) fn palette_input(&mut self, ui: &mut egui::Ui, palette: &crate::app::Pal) {
        let (mode_label, hint, chip) = {
            let Some(state) = self.palette.as_ref() else {
                return;
            };
            match &state.mode {
                Mode::Files => {
                    let (prefix, _) = parse_prefix(&state.text);
                    (
                        i18n::t(prefix_label(prefix)).to_string(),
                        i18n::t(prefix_hint(prefix)).to_string(),
                        None,
                    )
                }
                Mode::Actions(entry) => (
                    i18n::t("Komutlar").to_string(),
                    i18n::t("Komut ara").to_string(),
                    Some(entry.name.clone()),
                ),
            }
        };

        let row_height = crate::app::text_size(46.0);
        let control_height = crate::app::text_size(22.0);
        let pill_font = crate::app::ui_font(10.5);
        let pill_width =
            (measure_text(ui, &mode_label, &pill_font) + 20.0).min(ui.available_width() * 0.42);

        ui.add_space((row_height - crate::app::text_size(24.0)) / 2.0);
        ui.horizontal(|ui| {
            ui.add_space(12.0);

            let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            paint_search_icon(ui.painter(), icon_rect, palette.weak);
            ui.add_space(8.0);

            if let Some(name) = chip {
                let chip_font = crate::app::ui_font(12.0);
                let chip_width = (measure_text(ui, &name, &chip_font) + 18.0)
                    .min(ui.available_width() * 0.40)
                    .max(36.0);
                let (chip_rect, _) =
                    ui.allocate_exact_size(Vec2::new(chip_width, control_height), Sense::hover());
                ui.painter().rect(
                    chip_rect,
                    4.0,
                    palette.field,
                    Stroke::new(1.0_f32, palette.line),
                    StrokeKind::Inside,
                );
                let label = elide_text(ui, &name, &chip_font, chip_width - 12.0);
                ui.painter().with_clip_rect(chip_rect).text(
                    chip_rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    chip_font,
                    palette.text,
                );
                ui.add_space(6.0);
                let (chevron_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                paint_chevron_right(ui.painter(), chevron_rect, palette.weak);
                ui.add_space(6.0);
            }

            let text_width = (ui.available_width() - pill_width - 12.0).max(60.0);
            {
                let Some(state) = self.palette.as_mut() else {
                    return;
                };
                ui.add_sized(
                    Vec2::new(text_width, crate::app::text_size(24.0)),
                    egui::TextEdit::singleline(&mut state.text)
                        .id(input_id())
                        .font(crate::app::ui_font(14.0))
                        .text_color(palette.text)
                        .hint_text(
                            RichText::new(hint)
                                .font(crate::app::ui_font(13.0))
                                .color(palette.disabled),
                        )
                        .margin(Margin::ZERO)
                        .frame(false)
                        .desired_width(text_width),
                );
            }

            let (pill_rect, _) =
                ui.allocate_exact_size(Vec2::new(pill_width, control_height), Sense::hover());
            ui.painter().rect(
                pill_rect,
                10.0,
                palette.field,
                Stroke::new(1.0_f32, palette.line),
                StrokeKind::Inside,
            );
            ui.painter().with_clip_rect(pill_rect).text(
                pill_rect.center(),
                Align2::CENTER_CENTER,
                &mode_label,
                pill_font,
                palette.weak,
            );
            ui.add_space(12.0);
        });
        ui.add_space((row_height - crate::app::text_size(24.0)) / 2.0);
    }

    pub(crate) fn palette_rows(&mut self, ui: &mut egui::Ui, palette: &crate::app::Pal) -> Option<usize> {
        let (rows, cursor, scroll_to, show_header, waiting) = {
            let state = self.palette.as_ref()?;
            let (prefix, rest) = parse_prefix(&state.text);
            let files_mode = matches!(state.mode, Mode::Files);
            let mut waiting = false;
            let mut show_header = false;
            if files_mode {
                match prefix {
                    Prefix::Files(scope) => {
                        waiting = matches!(scope, SearchScope::Subfolders | SearchScope::ThisPc)
                            && !rest.trim().is_empty();
                        show_header = scope == SearchScope::Folder && rest.trim().is_empty();
                    }
                    // The `>` / `/` / `@` lists have no "recently modified"
                    // heading; their pill already names them.
                    Prefix::Commands | Prefix::Path | Prefix::Recents => {}
                }
            }
            (
                state.rows.clone(),
                state.cursor,
                state.scroll_to,
                show_header,
                waiting,
            )
        };

        let accent = self.accent;
        let row_height = crate::app::text_size(40.0);

        if show_header && !rows.is_empty() {
            let (rect, _) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), crate::app::text_size(26.0)),
                Sense::hover(),
            );
            ui.painter().text(
                Pos2::new(rect.left() + 18.0, rect.center().y),
                Align2::LEFT_CENTER,
                i18n::t("Son değiştirilenler"),
                crate::app::ui_font(10.5),
                palette.weak,
            );
        }

        if rows.is_empty() {
            let (rect, _) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), crate::app::text_size(88.0)),
                Sense::hover(),
            );
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                if waiting {
                    i18n::t("Taranıyor…")
                } else {
                    i18n::t("Sonuç yok")
                },
                crate::app::ui_font(12.0),
                palette.weak,
            );
            return None;
        }

        let mut activated = None;
        for (index, row) in rows.iter().enumerate() {
            let selected = index == cursor;
            let (outer, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), row_height), Sense::hover());
            let rect = Rect::from_min_max(
                outer.min + Vec2::new(6.0, 1.0),
                outer.max - Vec2::new(6.0, 1.0),
            );
            let response = ui.interact(rect, ui.id().with(("palette_row", index)), Sense::click());

            let fill = if selected {
                if response.hovered() {
                    palette.sel_hover
                } else {
                    palette.sel
                }
            } else if response.hovered() {
                palette.hover
            } else {
                Color32::TRANSPARENT
            };
            if fill != Color32::TRANSPARENT {
                ui.painter().rect_filled(rect, 5.0, fill);
            }

            let icon_rect = Rect::from_min_size(
                Pos2::new(rect.left() + 10.0, rect.center().y - 9.0),
                Vec2::splat(18.0),
            );
            match &row.kind {
                RowKind::Entry(entry) => {
                    let px = crate::app::icon_px(ui.ctx(), 18.0);
                    let key =
                        crate::app::icon_key(&entry.path, entry.is_dir, &entry.ext, px, entry.plain_dir);
                    match self.images.get(&key, &entry.path, px, true) {
                        Img::Ready(texture) => {
                            ui.painter().image(
                                texture.id(),
                                icon_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        _ => crate::app::paint_fallback(ui.painter(), icon_rect, entry.is_dir),
                    }
                }
                RowKind::Command(_) | RowKind::App(_) => {
                    paint_chevron_right(ui.painter(), icon_rect, palette.weak)
                }
                RowKind::Jump(path) => {
                    let px = crate::app::icon_px(ui.ctx(), 18.0);
                    let key = crate::app::icon_key(path, true, "", px, true);
                    match self.images.get(&key, path, px, true) {
                        Img::Ready(texture) => {
                            ui.painter().image(
                                texture.id(),
                                icon_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        _ => crate::app::paint_fallback(ui.painter(), icon_rect, true),
                    }
                }
                RowKind::ShowAll => {
                    paint_search_icon(ui.painter(), icon_rect.shrink(2.0), palette.weak)
                }
            }

            let detail_font = crate::app::ui_font(10.5);
            let meta_width = if row.meta.is_empty() {
                0.0
            } else {
                measure_text(ui, &row.meta, &detail_font) + 14.0
            };
            let reason_width = if !row.enabled && !row.reason.is_empty() {
                measure_text(ui, i18n::t(row.reason), &detail_font) + 14.0
            } else {
                0.0
            };
            let right_reserve = meta_width.max(reason_width) + 8.0;
            let label_x = rect.left() + 40.0;
            let label_top = if row.detail.is_empty() {
                rect.center().y - crate::app::text_size(16.0) / 2.0
            } else {
                rect.top() + 4.0
            };
            let label_clip = Rect::from_min_max(
                Pos2::new(label_x, label_top),
                Pos2::new(rect.right() - right_reserve, rect.bottom() - 2.0),
            );

            let base_color = if row.enabled {
                palette.text
            } else {
                palette.disabled
            };
            let job = label_job(row, base_color, accent);
            let galley = ui.fonts(|fonts| fonts.layout_job(job));
            ui.painter().with_clip_rect(label_clip).galley(
                Pos2::new(label_x, label_top),
                galley,
                base_color,
            );

            if !row.detail.is_empty() {
                ui.painter().with_clip_rect(rect).text(
                    Pos2::new(label_x, rect.top() + 22.0),
                    Align2::LEFT_TOP,
                    &row.detail,
                    detail_font.clone(),
                    palette.weak,
                );
            }

            if !row.meta.is_empty() {
                ui.painter().with_clip_rect(rect).text(
                    Pos2::new(rect.right() - 8.0, label_top),
                    Align2::RIGHT_TOP,
                    &row.meta,
                    detail_font.clone(),
                    palette.weak,
                );
            }
            if !row.enabled && !row.reason.is_empty() {
                ui.painter().with_clip_rect(rect).text(
                    Pos2::new(rect.right() - 8.0, rect.top() + 22.0),
                    Align2::RIGHT_TOP,
                    i18n::t(row.reason),
                    detail_font,
                    palette.disabled,
                );
            }

            if response.clicked() {
                if let Some(state) = self.palette.as_mut() {
                    state.cursor = index;
                    state.scroll_to = None;
                }
            }
            if response.double_clicked() && row.enabled {
                activated = Some(index);
            }
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if scroll_to == Some(index) {
                ui.scroll_to_rect(rect, Some(egui::Align::Center));
            }
        }

        if scroll_to.is_some() {
            if let Some(state) = self.palette.as_mut() {
                state.scroll_to = None;
            }
        }
        activated
    }

    pub(crate) fn palette_footer(&mut self, ui: &mut egui::Ui, palette: &crate::app::Pal) {
        let (hint, status) = {
            let Some(state) = self.palette.as_ref() else {
                return;
            };
            let (prefix, _) = parse_prefix(&state.text);
            let files_mode = matches!(state.mode, Mode::Files);
            let hint = if files_mode {
                i18n::t(prefix_footer(prefix))
            } else {
                i18n::t(prefix_footer(Prefix::Commands))
            };
            let status = if let Some(scan) = &state.scan {
                let scanned = scan.scanned.to_string();
                let found = scan.found_total.to_string();
                let counts = i18n::tf("{} klasör · {} sonuç", &[&scanned, &found]);
                if scan.done {
                    counts
                } else {
                    format!("{} {}", i18n::t("Taranıyor…"), counts)
                }
            } else if files_mode && prefix == Prefix::Files(SearchScope::Folder) {
                format!(
                    "; {}    ;; {}    > {}    / {}    @ {}",
                    i18n::t("Alt klasörler"),
                    i18n::t("Bu bilgisayar"),
                    i18n::t("Explorer komutları"),
                    i18n::t("Yol"),
                    i18n::t("Son kullanılanlar"),
                )
            } else {
                String::new()
            };
            (hint, status)
        };

        let height = crate::app::text_size(28.0);
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        let font = crate::app::ui_font(10.0);

        ui.painter().with_clip_rect(rect).text(
            Pos2::new(rect.left() + 16.0, rect.center().y),
            Align2::LEFT_CENTER,
            hint,
            font.clone(),
            palette.weak,
        );

        if !status.is_empty() {
            let status_width = measure_text(ui, &status, &font);
            let hint_width = measure_text(ui, hint, &font);
            let room = rect.width() - 32.0 - hint_width - 16.0;
            if status_width <= room {
                ui.painter().with_clip_rect(rect).text(
                    Pos2::new(rect.right() - 16.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    &status,
                    font,
                    palette.weak,
                );
            }
        }
    }
}
