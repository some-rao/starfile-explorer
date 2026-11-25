//! Row construction and text/paint helpers.

use crate::app::*;
use super::*;

impl Row {
    pub(crate) fn file(entry: &Entry, base: &Path, spans: Vec<(usize, usize)>) -> Row {
        Row {
            kind: RowKind::Entry(entry.clone()),
            label: entry.name.clone(),
            spans,
            detail: detail_for(entry, base),
            meta: meta_for(entry),
            enabled: true,
            reason: "",
        }
    }

    /// A path row (path jump and recent folders): no entry metadata behind it.
    pub(crate) fn jump(path: PathBuf, label: String, detail: String, spans: Vec<(usize, usize)>) -> Row {
        Row {
            kind: RowKind::Jump(path),
            label,
            spans,
            detail,
            meta: String::new(),
            enabled: true,
            reason: "",
        }
    }

    /// An application command row.
    pub(crate) fn app(
        command: AppCmd,
        label: String,
        spans: Vec<(usize, usize)>,
        reason: Option<&'static str>,
    ) -> Row {
        Row {
            kind: RowKind::App(command),
            label,
            spans,
            detail: String::new(),
            meta: String::new(),
            enabled: reason.is_none(),
            reason: reason.unwrap_or(""),
        }
    }
}

/// Adds a path candidate unless it has already been seen.
pub(crate) fn push_unique(
    seen: &mut HashSet<PathBuf>,
    out: &mut Vec<(PathBuf, String, String)>,
    path: PathBuf,
    label: String,
    detail: String,
) {
    if seen.insert(path.clone()) {
        out.push((path, label, detail));
    }
}

/// Scores a path candidate against the filter. The label is matched first; when
/// only the full path matches, the row is kept but stays unhighlighted.
pub(crate) fn match_label(
    label_lower: &str,
    path_lower: &str,
    terms: &[String],
) -> Option<(i32, Vec<(usize, usize)>)> {
    if terms.is_empty() {
        return Some((0, Vec::new()));
    }
    if let Some((value, spans)) = score(label_lower, terms) {
        return Some((value, spans));
    }
    if terms.iter().all(|term| path_lower.contains(term)) {
        return Some((0, Vec::new()));
    }
    None
}

/// Second line: the path relative to the open folder. It is empty when the item
/// is a direct child, because the name is already the label.
pub(crate) fn detail_for(entry: &Entry, base: &Path) -> String {
    // The second line is the containing folder. The item name is already the
    // label, so repeating it here would double every search hit.
    let Some(parent) = entry.path.parent() else {
        return String::new();
    };
    if parent == base {
        return String::new();
    }
    match parent.strip_prefix(base) {
        Ok(relative) if !relative.as_os_str().is_empty() => relative.to_string_lossy().into_owned(),
        _ => parent.to_string_lossy().into_owned(),
    }
}

pub(crate) fn meta_for(entry: &Entry) -> String {
    if entry.time_label.is_empty() {
        if entry.is_dir {
            String::new()
        } else {
            fsutil::format_size(entry.size)
        }
    } else if entry.is_dir {
        entry.time_label.clone()
    } else {
        format!("{} · {}", fsutil::format_size(entry.size), entry.time_label)
    }
}

pub(crate) fn highlighted_entry(app: &App) -> Option<Entry> {
    let palette = app.palette.as_ref()?;
    match &palette.mode {
        Mode::Files => palette
            .rows
            .get(palette.cursor)
            .and_then(|row| match &row.kind {
                RowKind::Entry(entry) => Some(entry.clone()),
                _ => None,
            }),
        Mode::Actions(entry) => Some(entry.clone()),
    }
}

// ---------------------------------------------------------------- text helpers

pub(crate) fn label_job(row: &Row, base: Color32, accent: Color32) -> egui::text::LayoutJob {
    let font = crate::app::ui_font(13.0);
    let mut job = egui::text::LayoutJob::default();
    let mut spans = row.spans.clone();
    spans.retain(|(start, end)| {
        *start < *end
            && *end <= row.label.len()
            && row.label.is_char_boundary(*start)
            && row.label.is_char_boundary(*end)
    });
    spans.sort();
    let mut cursor = 0usize;
    for (start, end) in spans {
        if start < cursor {
            continue;
        }
        if start > cursor {
            job.append(
                &row.label[cursor..start],
                0.0,
                egui::TextFormat {
                    font_id: font.clone(),
                    color: base,
                    ..Default::default()
                },
            );
        }
        job.append(
            &row.label[start..end],
            0.0,
            egui::TextFormat {
                font_id: font.clone(),
                color: accent,
                ..Default::default()
            },
        );
        cursor = end;
    }
    if cursor < row.label.len() {
        job.append(
            &row.label[cursor..],
            0.0,
            egui::TextFormat {
                font_id: font,
                color: base,
                ..Default::default()
            },
        );
    }
    job
}

pub(crate) fn measure_text(ui: &egui::Ui, text: &str, font: &FontId) -> f32 {
    ui.fonts(|fonts| {
        fonts
            .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    })
}

pub(crate) fn elide_text(ui: &egui::Ui, text: &str, font: &FontId, max_width: f32) -> String {
    if measure_text(ui, text, font) <= max_width {
        return text.to_string();
    }
    let ellipsis = "…";
    let ellipsis_width = measure_text(ui, ellipsis, font);
    let mut out = String::new();
    for character in text.chars() {
        let mut probe = out.clone();
        probe.push(character);
        if measure_text(ui, &probe, font) + ellipsis_width > max_width {
            break;
        }
        out.push(character);
    }
    out.push('…');
    out
}

/// Keeps the text edit caret at the start (0) or at the end (`usize::MAX`).
pub(crate) fn set_caret(ctx: &egui::Context, position: usize) {
    let Some(mut state) = egui::text_edit::TextEditState::load(ctx, input_id()) else {
        return;
    };
    let index = if position == usize::MAX {
        state
            .cursor
            .char_range()
            .map(|range| range.primary.index.max(range.secondary.index))
            .unwrap_or(0)
    } else {
        position
    };
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(index),
        )));
    state.store(ctx, input_id());
}

pub(crate) fn caret_at_end(ctx: &egui::Context, id: egui::Id, text: &str) -> bool {
    let Some(state) = egui::text_edit::TextEditState::load(ctx, id) else {
        return true;
    };
    let Some(range) = state.cursor.char_range() else {
        return true;
    };
    range.primary.index >= text.chars().count()
}

pub(crate) fn caret_at_start(ctx: &egui::Context, id: egui::Id) -> bool {
    let Some(state) = egui::text_edit::TextEditState::load(ctx, id) else {
        return true;
    };
    state
        .cursor
        .char_range()
        .map(|range| range.primary.index == 0 && range.secondary.index == 0)
        .unwrap_or(true)
}

// ---------------------------------------------------------------- paint helpers

pub(crate) fn palette_separator(ui: &mut egui::Ui, palette: &crate::app::Pal) {
    let y = ui.cursor().top();
    ui.painter().hline(
        ui.max_rect().x_range(),
        y,
        Stroke::new(1.0_f32, palette.line),
    );
    ui.add_space(1.0);
}

pub(crate) fn paint_search_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let center = rect.center() + Vec2::new(-1.0, -1.0);
    let radius = rect.width() * 0.30;
    let stroke = Stroke::new(1.4_f32, color);
    painter.circle_stroke(center, radius, stroke);
    let start = center + Vec2::splat(radius * 0.72);
    let end = rect.right_bottom() - Vec2::splat(1.0);
    painter.line_segment([start, end], stroke);
}

pub(crate) fn paint_chevron_right(painter: &egui::Painter, rect: Rect, color: Color32) {
    let center = rect.center();
    let stroke = Stroke::new(1.5_f32, color);
    painter.line_segment(
        [
            Pos2::new(center.x - 2.5, center.y - 4.5),
            Pos2::new(center.x + 2.0, center.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x + 2.0, center.y),
            Pos2::new(center.x - 2.5, center.y + 4.5),
        ],
        stroke,
    );
}
