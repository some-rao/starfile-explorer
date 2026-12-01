//! Extracted from the original `app.rs`; logic unchanged.

use crate::app::*;

/// Windows'un kendi sağ tık menüsü ve OLE sürükle-bırak yalnızca Windows'ta
pub(crate) const NATIVE_MENU: bool = cfg!(windows);

/// Shell ayrıştırma adları: ikonları doğrudan Windows'tan alınır
pub(crate) const HOME_SHELL: &str = "::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}";
pub(crate) const NETWORK_SHELL: &str = "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}";

pub(crate) fn fluent_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(FLUENT.into()))
}

pub(crate) fn fl(glyph: &str, size: f32) -> RichText {
    RichText::new(glyph).font(fluent_font(size))
}

/// Explorer tarzı düz ikon düğmesi: yalnızca üzerine gelince zemin
pub(crate) fn flat_icon(
    ui: &mut egui::Ui,
    glyph: &str,
    size: Vec2,
    glyph_size: f32,
    enabled: bool,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let p = pal_of(ui);
    if enabled && (resp.hovered() || resp.is_pointer_button_down_on()) {
        let bg = if resp.is_pointer_button_down_on() {
            p.nav_sel
        } else {
            p.hover
        };
        ui.painter().rect_filled(rect, R_CTRL, bg);
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        fluent_font(glyph_size),
        if enabled { p.text } else { p.disabled },
    );
    resp
}

/// İkon glifi + metin (+ isteğe bağlı aşağı ok) tek satırda
pub(crate) fn glyph_job(
    ui: &egui::Ui,
    glyph: &str,
    glyph_color: Option<Color32>,
    text: &str,
    chevron: bool,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let style = ui.style();
    let mut i = fl(glyph, 16.0);
    if let Some(c) = glyph_color {
        i = i.color(c);
    }
    i.append_to(&mut job, style, egui::FontSelection::Default, Align::Center);
    RichText::new(format!("  {text}")).append_to(
        &mut job,
        style,
        egui::FontSelection::Default,
        Align::Center,
    );
    if chevron {
        RichText::new("  ").append_to(&mut job, style, egui::FontSelection::Default, Align::Center);
        fl(g::CHEVRON_DOWN, 8.0).append_to(
            &mut job,
            style,
            egui::FontSelection::Default,
            Align::Center,
        );
    }
    job
}

/// Sistem ikonunu verilen dikdörtgene çizer (alan ayırmadan)
pub(crate) fn draw_icon(
    painter: &egui::Painter,
    images: &mut ImageCache,
    path: &Path,
    is_dir: bool,
    ext: &str,
    rect: Rect,
) {
    let px = icon_px(painter.ctx(), rect.width());
    let key = icon_key(path, is_dir, ext, px, false);
    match images.get(&key, path, px, true) {
        Img::Ready(tex) => {
            painter.image(
                tex.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        Img::Failed => paint_fallback(painter, rect, is_dir),
        Img::Pending => {}
    }
}

/// Explorer grup başlığı: "⌄ Dün". Tıklanınca açılır/kapanır.
pub(crate) fn group_header(
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    open: bool,
    id: egui::Id,
) -> egui::Response {
    let resp = ui.interact(rect, id, Sense::click());
    let p = pal_of(ui);
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect.shrink2(egui::vec2(2.0, 2.0)), 4.0, p.hover);
    }
    let c = egui::pos2(rect.left() + 13.0, rect.center().y);
    ui.painter().text(
        c,
        Align2::CENTER_CENTER,
        if open {
            g::CHEVRON_DOWN
        } else {
            g::CHEVRON_RIGHT
        },
        fluent_font(8.0),
        p.text,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 26.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        ui_font(14.0),
        p.text,
    );
    resp
}

/// Türkçe binlik ayracı: 1172 → "1.172"
pub(crate) fn fmt_count(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

pub(crate) fn icon_rt(s: &str) -> RichText {
    RichText::new(s).family(egui::FontFamily::Name(ICONS.into()))
}

/// İkon + metin, ikonu ikon fontuyla
pub(crate) fn icon_label(
    ui: &egui::Ui,
    icon: &str,
    color: Option<Color32>,
    text: &str,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let style = ui.style();
    let mut i = icon_rt(&format!("{icon}  "));
    if let Some(c) = color {
        i = i.color(c);
    }
    i.append_to(&mut job, style, egui::FontSelection::Default, Align::Center);
    RichText::new(text).append_to(&mut job, style, egui::FontSelection::Default, Align::Center);
    job
}

pub(crate) fn is_digit_key(k: Key) -> bool {
    matches!(
        k,
        Key::Num0
            | Key::Num1
            | Key::Num2
            | Key::Num3
            | Key::Num4
            | Key::Num5
            | Key::Num6
            | Key::Num7
            | Key::Num8
            | Key::Num9
    )
}

/// Değiştirici tuşları birebir eşleyen kısayol. Rakamlar fiziksel tuşa göre eşlenir (Türkçe Q'da Shift+2 = ').
pub(crate) fn shortcut(i: &mut egui::InputState, mods: Modifiers, key: Key) -> bool {
    let mut hit = false;
    i.events.retain(|ev| match ev {
        egui::Event::Key {
            key: k,
            physical_key,
            pressed: true,
            modifiers,
            ..
        } if (*k == key || (is_digit_key(key) && *physical_key == Some(key)))
            && modifiers.ctrl == mods.ctrl
            && modifiers.shift == mods.shift
            && modifiers.alt == mods.alt =>
        {
            hit = true;
            false
        }
        _ => true,
    });
    hit
}

pub(crate) fn per_path_icon(ext: &str) -> bool {
    matches!(
        ext,
        "exe"
            | "lnk"
            | "ico"
            | "url"
            | "cur"
            | "ani"
            | "msc"
            | "cpl"
            | "scr"
            | "appref-ms"
            | "website"
    )
}

/// Küçük ikon için önbellek anahtarı + kaynak yol
pub(crate) fn icon_key(path: &Path, is_dir: bool, ext: &str, px: i32, plain_dir: bool) -> String {
    if plain_dir {
        format!("i{px}:<klasör>")
    } else if is_dir || ext.is_empty() || per_path_icon(ext) {
        format!("i{px}:{}", path.display())
    } else {
        format!("i{px}:.{ext}")
    }
}

pub(crate) fn icon_px(ctx: &egui::Context, logical: f32) -> i32 {
    px_bucket(logical * ctx.pixels_per_point())
}

/// İstenen fiziksel boyutu karşılayan en küçük standart ikon boyutu
pub(crate) fn px_bucket(physical: f32) -> i32 {
    let want = physical.ceil() as i32;
    [16, 24, 32, 48, 64, 96, 128, 256, 512]
        .into_iter()
        .find(|&b| b >= want)
        .unwrap_or(512)
}

/// Shell ikonu alınamazsa çizilen sade klasör/dosya simgesi
pub(crate) fn paint_fallback(painter: &egui::Painter, rect: Rect, is_dir: bool) {
    let r = rect.shrink(rect.width() * 0.08);
    if is_dir {
        let tab = Rect::from_min_size(
            r.left_top() + egui::vec2(0.0, r.height() * 0.12),
            egui::vec2(r.width() * 0.42, r.height() * 0.2),
        );
        painter.rect_filled(tab, 2.0, Color32::from_rgb(214, 160, 40));
        let body = Rect::from_min_max(
            r.left_top() + egui::vec2(0.0, r.height() * 0.24),
            r.right_bottom() - egui::vec2(0.0, r.height() * 0.08),
        );
        painter.rect_filled(body, 2.5, Color32::from_rgb(240, 190, 70));
    } else {
        let page = Rect::from_center_size(r.center(), egui::vec2(r.width() * 0.72, r.height()));
        painter.rect(
            page,
            2.0,
            Color32::from_gray(245),
            Stroke::new(1.0_f32, Color32::from_gray(150)),
            egui::StrokeKind::Inside,
        );
        for k in 1..4 {
            let y = page.top() + page.height() * (0.25 + 0.18 * k as f32);
            painter.line_segment(
                [
                    egui::pos2(page.left() + page.width() * 0.2, y),
                    egui::pos2(page.right() - page.width() * 0.2, y),
                ],
                Stroke::new(1.0_f32, Color32::from_gray(170)),
            );
        }
    }
}

/// Boş klasör simgesi: normal sarı klasörden ayırt edilsin diye mavi-gri.
pub(crate) fn paint_empty_folder(painter: &egui::Painter, rect: Rect) {
    let r = rect.shrink(rect.width() * 0.08);
    let tab = Rect::from_min_size(
        r.left_top() + egui::vec2(0.0, r.height() * 0.12),
        egui::vec2(r.width() * 0.42, r.height() * 0.2),
    );
    painter.rect_filled(tab, 2.0, Color32::from_rgb(128, 146, 170));
    let body = Rect::from_min_max(
        r.left_top() + egui::vec2(0.0, r.height() * 0.24),
        r.right_bottom() - egui::vec2(0.0, r.height() * 0.08),
    );
    painter.rect_filled(body, 2.5, Color32::from_rgb(163, 180, 203));
    // İçi boş: ortada kısa bir çizgi, dolu klasörlerden ayrımı güçlendirir.
    painter.line_segment(
        [
            egui::pos2(body.left() + body.width() * 0.28, body.center().y),
            egui::pos2(body.right() - body.width() * 0.28, body.center().y),
        ],
        Stroke::new(
            (rect.width() * 0.05).max(1.0),
            Color32::from_rgb(120, 138, 162),
        ),
    );
}

/// Ekrana sistem ikonunu ya da (yüklenemezse) sade bir yedek simge çizer.
pub(crate) fn paint_icon(
    ui: &mut egui::Ui,
    images: &mut ImageCache,
    path: &Path,
    is_dir: bool,
    ext: &str,
    plain_dir: bool,
    empty_dir: bool,
    size: f32,
    fallback: &str,
) -> egui::Response {
    let px = icon_px(ui.ctx(), size);
    let key = icon_key(path, is_dir, ext, px, plain_dir);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if is_dir && empty_dir {
        paint_empty_folder(ui.painter(), rect);
        return resp;
    }
    match images.get(&key, path, px, true) {
        Img::Ready(tex) => {
            ui.painter().image(
                tex.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        Img::Failed => {
            let _ = fallback;
            paint_fallback(ui.painter(), rect, is_dir);
        }
        Img::Pending => {}
    }
    resp
}

pub(crate) fn fit_rect(tex: Vec2, b: Rect) -> Rect {
    let s = (b.width() / tex.x.max(1.0)).min(b.height() / tex.y.max(1.0));
    Rect::from_center_size(b.center(), tex * s)
}

/// Satır içi Git durum noktası: değişen dosyalar için renkli bir daire.
pub(crate) fn git_badge(ui: &mut egui::Ui, badge: crate::git::GitBadge) {
    let side = 12.0 * text_factor();
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    paint_git_badge(ui.painter(), rect.center(), badge);
}

/// Durum noktasının rengi: değişti sarı, eklendi yeşil, yeniden adlandırıldı
/// mavi, çakışma kırmızı.
pub(crate) fn git_badge_color(badge: crate::git::GitBadge) -> Color32 {
    use crate::git::GitBadge;
    match badge {
        GitBadge::Modified => Color32::from_rgb(230, 168, 60),
        GitBadge::Added => Color32::from_rgb(63, 185, 80),
        GitBadge::Renamed => Color32::from_rgb(88, 166, 255),
        GitBadge::Conflict => Color32::from_rgb(248, 81, 73),
    }
}

/// Simge görünümünde nokta doğrudan `Painter` ile çizilir; `center` noktanın
/// merkezidir, böylece hem liste hem kutucuk düzeninde aynı boyutta durur.
pub(crate) fn paint_git_badge(
    painter: &egui::Painter,
    center: egui::Pos2,
    badge: crate::git::GitBadge,
) {
    let r = 4.2 * text_factor();
    painter.circle_filled(center, r, git_badge_color(badge));
}

pub(crate) fn display_name(e: &Entry, show_ext: bool) -> String {
    name_without_ext(e, show_ext).to_string()
}

/// `display_name`in ödünç alan sürümü: sütun ölçümü her satır için String ayırmasın.
pub(crate) fn name_without_ext(e: &Entry, show_ext: bool) -> &str {
    if show_ext || e.is_dir || e.ext.is_empty() {
        &e.name
    } else {
        &e.name[..e.name.len() - e.ext.len() - 1]
    }
}

pub(crate) fn valid_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty() && !n.chars().any(|c| "\\/:*?\"<>|".contains(c)) && n != "." && n != ".."
}

/// Toplu yeniden adlandırma kalıbı: `{name}` özgün ad, `{n}` sıra numarası,
/// `{date}` değiştirme tarihi (YYYY-AA-GG). Uzantı korunur.
///
/// Tek geçişte değiştirilir: özgün adın içinde `{n}` geçse bile yeniden
/// yorumlanmaz. `{date}` kalıpta yoksa dosya sistemi hiç okunmaz.
pub(crate) fn expand_pattern(pattern: &str, stem: &str, n: i64, path: &Path) -> String {
    let date = if pattern.contains("{date}") {
        std::fs::metadata(path)
            .and_then(|m| m.modified())
            .map(|t| {
                chrono::DateTime::<chrono::Local>::from(t)
                    .format("%Y-%m-%d")
                    .to_string()
            })
            .unwrap_or_default()
    } else {
        String::new()
    };
    let number = n.to_string();
    let mut out = String::with_capacity(pattern.len() + stem.len());
    let mut rest = pattern;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if let Some(t) = tail.strip_prefix("{name}") {
            out.push_str(stem);
            rest = t;
        } else if let Some(t) = tail.strip_prefix("{n}") {
            out.push_str(&number);
            rest = t;
        } else if let Some(t) = tail.strip_prefix("{date}") {
            out.push_str(&date);
            rest = t;
        } else {
            out.push('{');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

/// Windows'ta yol karşılaştırması büyük/küçük harfe duyarsızdır; yalnızca
/// harf değiştiren yeniden adlandırma çakışma sayılmasın.
pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    {
        a.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.as_os_str().to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

/// Toplu yeniden adlandırma planı: (eski yol, yeni yol). Adlar doğrulanır ve
/// çakışmalar (hem seçim içinde hem klasörde) hata olarak döner.
pub(crate) fn batch_rename_plan(
    items: &[PathBuf],
    pattern: &str,
    start: i64,
) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    if pattern.trim().is_empty() {
        return Err(crate::i18n::t("Ad kalıbı boş olamaz").into());
    }
    let mut seen: Vec<String> = Vec::new();
    let mut plan: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (i, path) in items.iter().enumerate() {
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().into_owned())
            .filter(|e| !e.is_empty());
        let mut new_name = expand_pattern(pattern, &stem, start + i as i64, path);
        if let Some(ext) = ext {
            new_name.push('.');
            new_name.push_str(&ext);
        }
        if !valid_name(&new_name) {
            return Err(crate::i18n::tf("Geçersiz ad: {}", &[&new_name]));
        }
        let key = new_name.to_lowercase();
        if seen.contains(&key) {
            return Err(crate::i18n::tf("Yeni adlar çakışıyor: {}", &[&new_name]));
        }
        seen.push(key);
        let target = path.with_file_name(&new_name);
        if target.as_path() == path.as_path() {
            continue;
        }
        // Klasörde kalan (seçime dahil olmayan) bir öğeyle çakışma
        if target.exists() && !items.iter().any(|p| same_path(p, &target)) {
            return Err(crate::i18n::tf("Yeni adlar çakışıyor: {}", &[&new_name]));
        }
        plan.push((path.clone(), target));
    }
    Ok(plan)
}

#[cfg(not(windows))]
pub(crate) fn same_volume(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let dev = |p: &Path| {
        p.ancestors()
            .find_map(|x| std::fs::metadata(x).ok())
            .map(|m| m.dev())
    };
    dev(a) == dev(b)
}

#[cfg(windows)]
pub(crate) fn same_volume(a: &Path, b: &Path) -> bool {
    let root = |p: &Path| {
        p.components()
            .next()
            .map(|c| c.as_os_str().to_string_lossy().to_uppercase())
    };
    root(a) == root(b)
}

pub(crate) fn short(s: &str, max: usize) -> String {
    if s.chars().count() > max {
        s.chars().take(max - 1).collect::<String>() + "…"
    } else {
        s.to_string()
    }
}

/// Bir yanıtı sürükle-bırak hedefi yapar: üzerine gelince vurgular, bırakınca eylem üretir.
pub(crate) fn drop_target(
    ui: &egui::Ui,
    resp: &egui::Response,
    target: &Path,
    accent: Color32,
    actions: &mut Vec<Action>,
) {
    if let Some(p) = resp.dnd_hover_payload::<DragPaths>() {
        if !p.0.iter().any(|s| s == target || target.starts_with(s)) {
            ui.painter().rect_stroke(
                resp.rect.expand(1.0),
                4.0,
                Stroke::new(2.0_f32, accent),
                egui::StrokeKind::Inside,
            );
        }
    }
    if let Some(p) = resp.dnd_release_payload::<DragPaths>() {
        let (ctrl, shift) = ui.input(|i| (i.modifiers.ctrl, i.modifiers.shift));
        actions.push(Action::DropPaths {
            paths: p.0.clone(),
            target: target.to_path_buf(),
            ctrl,
            shift,
        });
    }
}
