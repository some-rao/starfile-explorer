//! Extracted from the original `app.rs`; logic unchanged.

use crate::app::*;

/// egui'nin kendi çizdiği yüzeyler: menüler, düğmeler, metin kutuları
pub(crate) struct Chrome {
    pub(crate) panel: Color32,
    pub(crate) window: Color32,
    pub(crate) popup: Color32,
    pub(crate) popup_stroke: Color32,
    pub(crate) extreme: Color32,
    pub(crate) faint: Color32,
    pub(crate) divider: Color32,
    pub(crate) button: Color32,
    pub(crate) button_stroke: Color32,
    pub(crate) pressed: Color32,
    pub(crate) text: Color32,
    pub(crate) label: Color32,
}

impl Chrome {
    pub(crate) fn of(dark: bool) -> Chrome {
        if let Some(c) = scheme::active().filter(|c| c.dark == dark) {
            let field = if dark { c.surface } else { c.base };
            return Chrome {
                panel: c.mantle,
                window: c.base,
                popup: field,
                popup_stroke: c.border,
                extreme: field,
                faint: scheme::mix(c.base, c.mantle, 0.5),
                divider: scheme::mix(c.mantle, c.border, 0.6),
                button: if dark {
                    c.surface
                } else {
                    scheme::mix(c.base, c.surface, 0.3)
                },
                button_stroke: c.border,
                pressed: c.border,
                text: c.text,
                label: c.text,
            };
        }
        if dark {
            Chrome {
                panel: Color32::from_rgb(32, 32, 32),
                window: Color32::from_rgb(25, 25, 25),
                popup: Color32::from_rgb(44, 44, 44),
                popup_stroke: Color32::from_gray(60),
                extreme: Color32::from_rgb(44, 44, 44),
                faint: Color32::from_rgb(29, 29, 29),
                divider: Color32::from_gray(48),
                button: Color32::from_gray(45),
                button_stroke: Color32::from_gray(58),
                pressed: Color32::from_gray(66),
                text: Color32::from_rgb(240, 240, 240),
                label: Color32::from_gray(225),
            }
        } else {
            Chrome {
                panel: Color32::from_rgb(243, 243, 243),
                window: Color32::WHITE,
                popup: Color32::WHITE,
                popup_stroke: Color32::from_gray(215),
                extreme: Color32::WHITE,
                faint: Color32::from_rgb(250, 250, 250),
                divider: Color32::from_gray(229),
                button: Color32::from_gray(251),
                button_stroke: Color32::from_gray(222),
                pressed: Color32::from_gray(222),
                text: Color32::BLACK,
                // egui varsayılan metin rengi (ui.label) buradan gelir
                label: Color32::BLACK,
            }
        }
    }
}

/// Sekmelerin durduğu, pencere başlık çubuğu yerine geçen şeridin yüksekliği.
/// Metin büyüdükçe şerit de büyür; aksi hâlde sekme yazısı kırpılır.
pub(crate) fn title_h() -> f32 {
    (34.0 * text_factor()).round()
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Caption {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// Windows 11 pencere düğmesi (46 px genişlik, kapatta kırmızı vurgu)
pub(crate) fn caption_button(ui: &mut egui::Ui, kind: Caption) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(46.0, title_h() - 4.0), Sense::click());
    let dark = ui.visuals().dark_mode;
    let mut fg = pal_of(ui).text;
    if resp.hovered() || resp.is_pointer_button_down_on() {
        let bg = if kind == Caption::Close {
            fg = Color32::WHITE;
            if resp.is_pointer_button_down_on() {
                Color32::from_rgb(148, 22, 16)
            } else {
                Color32::from_rgb(196, 43, 28)
            }
        } else if resp.is_pointer_button_down_on() {
            if dark {
                Color32::from_white_alpha(14)
            } else {
                Color32::from_black_alpha(10)
            }
        } else if dark {
            Color32::from_white_alpha(20)
        } else {
            Color32::from_black_alpha(15)
        };
        ui.painter().rect_filled(rect, 0.0, bg);
    }
    let glyph = match kind {
        Caption::Minimize => g::MIN,
        Caption::Maximize => g::MAX,
        Caption::Restore => g::RESTORE,
        Caption::Close => g::CLOSE,
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        fluent_font(10.0),
        fg,
    );
    resp
}

/// Segoe Fluent Icons glif kodları (Explorer'ın kullandıkları)
#[cfg(windows)]
pub(crate) mod g {
    pub const BACK: &str = "\u{E72B}";
    pub const FORWARD: &str = "\u{E72A}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const CHEVRON_RIGHT: &str = "\u{E76C}";
    pub const CHEVRON_DOWN: &str = "\u{E70D}";
    pub const PC: &str = "\u{E7F4}";
    pub const SEARCH: &str = "\u{E721}";
    pub const NEW: &str = "\u{ECC8}";
    pub const CUT: &str = "\u{E8C6}";
    pub const COPY: &str = "\u{E8C8}";
    pub const PASTE: &str = "\u{E77F}";
    pub const RENAME: &str = "\u{E8AC}";
    pub const DELETE: &str = "\u{E74D}";
    pub const SORT: &str = "\u{E8CB}";
    pub const LIST: &str = "\u{E8FD}";
    pub const TILES: &str = "\u{ECA5}";
    pub const MORE: &str = "\u{E712}";
    pub const PANE: &str = "\u{E89F}";
    pub const PIN: &str = "\u{E718}";
    pub const ADD: &str = "\u{E710}";
    pub const MIN: &str = "\u{E921}";
    pub const MAX: &str = "\u{E922}";
    pub const RESTORE: &str = "\u{E923}";
    pub const CLOSE: &str = "\u{E8BB}";
    pub const ICONS_VIEW: &str = "\u{E739}";
    pub const OPEN_WITH: &str = "\u{E7AC}";
    pub const NEW_TAB: &str = "\u{E8A7}";
    pub const SHOW: &str = "\u{E8B7}";
    pub const COPY_PATH: &str = "\u{E71B}";
    pub const PROPERTIES: &str = "\u{E713}";
    pub const VIEW: &str = "\u{E890}";
    pub const UNDO: &str = "\u{E7A7}";
    pub const FOLDER: &str = "\u{E8F4}";
    pub const DOCUMENT: &str = "\u{E8A5}";
    pub const TERMINAL: &str = "\u{E756}";
    pub const CALC_SIZE: &str = "\u{E8EF}";
}

/// Fluent UI System Icons glif kodları (assets/fluent-icons.ttf, MIT)
#[cfg(not(windows))]
pub(crate) mod g {
    pub const BACK: &str = "\u{F15B}";
    pub const FORWARD: &str = "\u{F181}";
    pub const REFRESH: &str = "\u{F13D}";
    pub const CHEVRON_RIGHT: &str = "\u{F2AF}";
    pub const CHEVRON_DOWN: &str = "\u{F2A2}";
    pub const PC: &str = "\u{F359}";
    pub const SEARCH: &str = "\u{F68F}";
    pub const NEW: &str = "\u{F10C}";
    pub const CUT: &str = "\u{F33A}";
    pub const COPY: &str = "\u{F32B}";
    pub const PASTE: &str = "\u{F2D5}";
    pub const RENAME: &str = "\u{F669}";
    pub const DELETE: &str = "\u{F34C}";
    pub const SORT: &str = "\u{F18A}";
    pub const LIST: &str = "\u{ECD9}";
    pub const TILES: &str = "\u{F8CB}";
    pub const MORE: &str = "\u{E824}";
    pub const PANE: &str = "\u{E8BD}";
    pub const PIN: &str = "\u{F601}";
    pub const ADD: &str = "\u{F109}";
    pub const MIN: &str = "\u{EBD0}";
    pub const MAX: &str = "\u{E7EB}";
    pub const RESTORE: &str = "\u{EB96}";
    pub const CLOSE: &str = "\u{F369}";
    pub const ICONS_VIEW: &str = "\u{F462}";
    pub const OPEN_WITH: &str = "\u{F8CB}";
    pub const NEW_TAB: &str = "\u{F109}";
    pub const SHOW: &str = "\u{F68F}";
    pub const COPY_PATH: &str = "\u{F4E4}";
    pub const PROPERTIES: &str = "\u{E824}";
    pub const VIEW: &str = "\u{F462}";
    pub const UNDO: &str = "\u{F15B}";
    pub const FOLDER: &str = "\u{F10C}";
    pub const DOCUMENT: &str = "\u{ECD9}";
    pub const TERMINAL: &str = "\u{E8BD}";
    pub const CALC_SIZE: &str = "\u{F18A}";
}
