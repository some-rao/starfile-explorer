//! Extracted from the original `app.rs`; logic unchanged.

use crate::app::*;

// ---------------------------------------------------------------- tema

pub(crate) fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // Explorer'ın kullandığı arayüz yazı tipi: Windows 11'de Segoe UI Variable (varsayılan
    // örnek "Regular Text"), Windows 10'da Segoe UI. egui'nin kendi Ubuntu-Light'ı aile
    // listesinden çıkarılır; aksi halde Segoe'da olmayan glifler daha ince bir yazı tipiyle
    // çizilip aynı satırda farklı kalınlıklar oluşur.
    let mut text_fonts: Vec<String> = Vec::new();
    #[allow(unused_mut)]
    let mut symbol_fonts: Vec<String> = Vec::new();
    #[cfg(not(windows))]
    if let Some(bytes) = linux_ui_font() {
        fonts.font_data.insert(
            "system_ui".into(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        text_fonts.push("system_ui".into());
    }
    #[cfg(windows)]
    {
        let ui = ["SegUIVar.ttf", "segoeui.ttf"]
            .into_iter()
            .find_map(|file| std::fs::read(format!("C:\\Windows\\Fonts\\{file}")).ok());
        if let Some(bytes) = ui {
            fonts.font_data.insert(
                "system_ui".into(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            text_fonts.push("system_ui".into());
        }
        // Simge ve sembol glifleri için yedek
        if let Ok(bytes) = std::fs::read("C:\\Windows\\Fonts\\seguisym.ttf") {
            fonts.font_data.insert(
                "segoe_sym".into(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            symbol_fonts.push("segoe_sym".into());
        }
    }
    if text_fonts.is_empty() {
        // Sistem yazı tipi okunamadıysa egui'nin varsayılanına düş
        text_fonts.push("Ubuntu-Light".into());
    }
    let mut proportional = text_fonts;
    proportional.push("NotoEmoji-Regular".into());
    proportional.push("emoji-icon-font".into());
    proportional.extend(symbol_fonts);
    fonts
        .families
        .insert(egui::FontFamily::Proportional, proportional);
    // İkonlar: önce egui'nin emoji/ikon fontları, böylece Segoe UI'ın tek renkli glifleri araya girmez
    let mut icons: Vec<String> = vec!["emoji-icon-font".into(), "NotoEmoji-Regular".into()];
    icons.extend(
        fonts.families[&egui::FontFamily::Proportional]
            .iter()
            .cloned(),
    );
    // Explorer'ın kendi glifleri: Windows 11'de Segoe Fluent Icons, Windows 10'da Segoe MDL2 Assets
    let mut fluent = icons.clone();
    #[cfg(not(windows))]
    {
        fonts.font_data.insert(
            FLUENT.into(),
            Arc::new(egui::FontData::from_static(include_bytes!(
                "../../../assets/fluent-icons.ttf"
            ))),
        );
        fluent.insert(0, FLUENT.into());
    }
    #[cfg(windows)]
    for file in ["SegoeIcons.ttf", "segmdl2.ttf"] {
        if let Ok(bytes) = std::fs::read(format!("C:\\Windows\\Fonts\\{file}")) {
            fonts
                .font_data
                .insert(FLUENT.into(), Arc::new(egui::FontData::from_owned(bytes)));
            fluent.insert(0, FLUENT.into());
            break;
        }
    }
    fonts
        .families
        .insert(egui::FontFamily::Name(ICONS.into()), icons);
    fonts
        .families
        .insert(egui::FontFamily::Name(FLUENT.into()), fluent);
    // Kod önizlemesi: Windows 11'in Cascadia Mono'su, yoksa Consolas; hiçbiri yoksa
    // egui'nin gömülü Hack'i kalır. Aile listesinin başına eklenir.
    #[cfg(windows)]
    {
        let mut mono: Vec<String> = Vec::new();
        for (name, file) in [
            ("cascadia_mono", "CascadiaMono.ttf"),
            ("consolas", "consola.ttf"),
        ] {
            if let Ok(bytes) = std::fs::read(format!("C:\\Windows\\Fonts\\{file}")) {
                fonts
                    .font_data
                    .insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
                mono.push(name.into());
                break;
            }
        }
        mono.extend(fonts.families[&egui::FontFamily::Monospace].iter().cloned());
        fonts.families.insert(egui::FontFamily::Monospace, mono);
    }
    ctx.set_fonts(fonts);
}

/// Çince, Japonca ve Korece glifler: dosya adları ve arayüz kutucuk yerine yazıyla görünsün diye
/// sistemin CJK fontları yedek olarak eklenir. Dosyalar 5-20 MB olduğundan arka planda okunur.
pub(crate) fn load_cjk_fonts(ctx: &egui::Context) {
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        for (name, data) in cjk_fonts() {
            let families = [
                egui::FontFamily::Proportional,
                egui::FontFamily::Name(ICONS.into()),
                egui::FontFamily::Name(FLUENT.into()),
            ]
            .into_iter()
            .map(|family| egui::epaint::text::InsertFontFamily {
                family,
                priority: egui::epaint::text::FontPriority::Lowest,
            })
            .collect();
            ctx.add_font(egui::epaint::text::FontInsert::new(name, data, families));
        }
        ctx.request_repaint();
    });
}

/// Microsoft YaHei (Çince ve kana), Hangul için Malgun Gothic. Japonca arayüzde Japon glif
/// biçimleri için önce Yu Gothic; YaHei yine de kalır, çünkü Yu Gothic'te Basitleştirilmiş Çince yok.
#[cfg(windows)]
pub(crate) fn cjk_fonts() -> Vec<(&'static str, egui::FontData)> {
    let read = |file: &str| {
        std::fs::read(format!("C:\\Windows\\Fonts\\{file}"))
            .ok()
            .map(egui::FontData::from_owned)
    };
    // Yu Gothic'in glifleri Segoe UI'ın taban çizgisinin üstünde kalıyor; biraz aşağı alınır
    let ja = (crate::i18n::lang_code() == "ja")
        .then(|| read("YuGothM.ttc"))
        .flatten()
        .map(|d| {
            d.tweak(egui::FontTweak {
                y_offset_factor: 0.3,
                ..Default::default()
            })
        });
    [
        ("cjk_ja", ja),
        ("cjk", read("msyh.ttc")),
        ("hangul", read("malgun.ttf")),
    ]
    .into_iter()
    .filter_map(|(n, d)| Some((n, d?)))
    .collect()
}

/// fontconfig'in Çince (Japonca arayüzde Japonca) için seçtiği font; Noto Sans CJK Korece'yi de kapsar
#[cfg(not(windows))]
pub(crate) fn cjk_fonts() -> Vec<(&'static str, egui::FontData)> {
    let lang = if crate::i18n::lang_code() == "ja" {
        "ja"
    } else {
        "zh-cn"
    };
    let font = || {
        let out = std::process::Command::new("fc-match")
            .args([
                "-f",
                "%{file}\n%{index}",
                &format!("sans-serif:lang={lang}"),
            ])
            .output()
            .ok()?;
        let out = String::from_utf8(out.stdout).ok()?;
        let (path, index) = out.split_once('\n')?;
        let mut data = egui::FontData::from_owned(std::fs::read(path.trim()).ok()?);
        data.index = index.trim().parse().unwrap_or(0);
        Some(data)
    };
    font().map(|d| vec![("cjk", d)]).unwrap_or_default()
}

/// Masaüstünün arayüz fontu: GNOME'un ayarı (ör. Adwaita Sans), yoksa fontconfig'in "sans-serif" seçimi
#[cfg(not(windows))]
pub(crate) fn linux_ui_font() -> Option<Vec<u8>> {
    gnome_font_family()
        .and_then(|f| font_file(&f))
        .or_else(|| font_file("sans-serif"))
}

/// `gsettings` çıktısı "'Adwaita Sans 11'" gibidir: tırnaklar ve sondaki boyut atılır
#[cfg(not(windows))]
pub(crate) fn gnome_font_family() -> Option<String> {
    let out = crate::win::host_command("gsettings")
        .args(["get", "org.gnome.desktop.interface", "font-name"])
        .output()
        .ok()?;
    let s = String::from_utf8(out.stdout).ok()?;
    let s = s.trim().trim_matches('\'');
    let family = s
        .rsplit_once(' ')
        .filter(|(_, size)| size.parse::<f32>().is_ok())
        .map_or(s, |(f, _)| f);
    (!family.is_empty()).then(|| family.to_string())
}

#[cfg(not(windows))]
pub(crate) fn font_file(pattern: &str) -> Option<Vec<u8>> {
    let out = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", pattern])
        .output()
        .ok()?;
    let path = String::from_utf8(out.stdout).ok()?;
    let path = path.trim();
    (path.ends_with(".ttf") || path.ends_with(".otf"))
        .then(|| std::fs::read(path).ok())
        .flatten()
}

/// Explorer'dan ölçülen renkler (Windows 11, koyu/açık)
#[derive(Clone, Copy)]
pub(crate) struct Pal {
    /// Sekme şeridi (başlık çubuğu)
    pub(crate) strip: Color32,
    /// Adres ve arama kutusu
    pub(crate) field: Color32,
    pub(crate) field_stroke: Stroke,
    /// Satırları ayıran yatay çizgiler
    pub(crate) line: Color32,
    /// Uygulama arka planı: kartların durduğu tuval
    pub(crate) canvas: Color32,
    /// Kart yüzeyi: araç çubuğu, kenar çubuğu, içerik
    pub(crate) card: Color32,
    pub(crate) card_stroke: Stroke,
    /// Komut çubuğu, gezinti bölmesi, içerik
    pub(crate) content: Color32,
    pub(crate) hover: Color32,
    /// Gezinti bölmesinde seçili satır
    pub(crate) nav_sel: Color32,
    /// İçerikte seçili öğe
    pub(crate) sel: Color32,
    pub(crate) sel_hover: Color32,
    pub(crate) text: Color32,
    pub(crate) weak: Color32,
    pub(crate) disabled: Color32,
}

/// Pencere yüzeyi gerçek alfa kanalına sahipse (Mica camı için) tuval ve sekme şeridi
/// yarı saydam çizilir. `App::new` GL yüzeyinin alfa bitlerine bakarak ayarlar.
pub(crate) static GLASS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Kullanıcı akrilik yerine bir arka plan resmi seçti mi (bkz. `Config.background_image`).
pub(crate) static WALLPAPER_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Cam efekti etkin mi (bkz. `GLASS`).
pub(crate) fn glass() -> bool {
    GLASS.load(Relaxed)
}

/// Arka plan resmi etkin mi (akrilik yerine).
pub(crate) fn wallpaper_on() -> bool {
    WALLPAPER_ON.load(Relaxed)
}

/// Cam modunda pencere zeminini (sekme şeridi, kartlar arası oluklar, durum
/// çubuğu) tamamen saydam; kart yüzeyleri ise tema renginde **opak** bırakır.
///
/// Tasarım: üç kart (içerik, kenar çubuğu, araç çubuğu) tema renginde durur,
/// arkalarındaki pencere ise akrilik buzlu camdır. Camın görünmesi için zemini
/// boyamamak gerekir; kartlar opak olduğundan metin okunurluğu değişmez.
pub(crate) fn pal(dark: bool) -> Pal {
    let mut p = pal_solid(dark);
    if glass() {
        p.strip = Color32::TRANSPARENT;
        p.canvas = Color32::TRANSPARENT;
    }
    if wallpaper_on() {
        // The wallpaper must read through the chrome: gutters and canvas stay
        // mostly open, cards keep a tint for contrast but are no longer opaque
        // white panels. Text and menus stay fully opaque.
        //
        // Alpha is taken from the *solid* palette: with acrylic on, `strip` and
        // `canvas` above are fully transparent, which would turn into a black
        // veil over the image.
        let solid = pal_solid(dark);
        p.strip = with_alpha(solid.strip, if dark { 100 } else { 112 });
        p.canvas = with_alpha(solid.canvas, if dark { 84 } else { 96 });
        // Cards: white at ~65% still reads as paper on a bright photo, so the
        // light theme is pulled slightly toward the gutter grey to look frosted.
        let card = if dark {
            solid.card
        } else {
            scheme::mix(solid.card, solid.strip, 0.22)
        };
        p.card = with_alpha(card, if dark { 164 } else { 160 });
    }
    p
}

pub(crate) fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Arka plan resmini çözer ve GPU'ya yüklemeden önce makul bir boyuta indirir.
pub(crate) fn load_wallpaper_image(path: &Path) -> Option<egui::ColorImage> {
    let img = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    // 4K'dan büyük resimleri küçült: doku belleği ve yükleme süresi sınırlı kalsın.
    let img = img.thumbnail(3840, 2160);
    let rgba = img.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

/// Kaynağı ekranı tamamen kaplayacak şekilde kırpar (cover).
pub(crate) fn cover_uv(img: Vec2, screen: Vec2) -> Rect {
    let img_aspect = img.x / img.y.max(1.0);
    let screen_aspect = screen.x / screen.y.max(1.0);
    if img_aspect > screen_aspect {
        let w = screen_aspect / img_aspect;
        Rect::from_min_max(
            egui::pos2((1.0 - w) * 0.5, 0.0),
            egui::pos2((1.0 + w) * 0.5, 1.0),
        )
    } else {
        let h = img_aspect / screen_aspect;
        Rect::from_min_max(
            egui::pos2(0.0, (1.0 - h) * 0.5),
            egui::pos2(1.0, (1.0 + h) * 0.5),
        )
    }
}

pub(crate) fn pal_solid(dark: bool) -> Pal {
    if let Some(c) = scheme::active().filter(|c| c.dark == dark) {
        let sel = if dark { 0.28 } else { 0.22 };
        return Pal {
            strip: c.crust,
            field: c.surface,
            field_stroke: if dark {
                Stroke::NONE
            } else {
                Stroke::new(1.0_f32, c.border)
            },
            line: c.border,
            // Kart dili: tuval en koyu (koyu tema) / en açık gri (açık tema),
            // kart yüzeyi onun üstünde durur.
            canvas: c.crust,
            card: if dark {
                scheme::mix(c.base, c.surface, 0.45)
            } else {
                c.base
            },
            card_stroke: if dark {
                Stroke::NONE
            } else {
                Stroke::new(1.0_f32, c.border)
            },
            content: c.base,
            hover: scheme::mix(c.base, c.surface, 0.7),
            nav_sel: scheme::mix(c.surface, c.border, 0.5),
            sel: scheme::mix(c.base, c.accent, sel),
            sel_hover: scheme::mix(c.base, c.accent, sel + 0.08),
            text: c.text,
            weak: c.weak,
            disabled: c.disabled,
        };
    }
    if dark {
        Pal {
            strip: Color32::from_rgb(10, 10, 10),
            field: Color32::from_rgb(44, 44, 44),
            field_stroke: Stroke::NONE,
            line: Color32::from_rgb(58, 58, 58),
            canvas: Color32::from_rgb(10, 10, 10),
            card: Color32::from_rgb(34, 34, 34),
            card_stroke: Stroke::NONE,
            content: Color32::from_rgb(25, 25, 25),
            hover: Color32::from_rgb(45, 45, 45),
            nav_sel: Color32::from_rgb(51, 51, 51),
            sel: Color32::from_rgb(65, 65, 65),
            sel_hover: Color32::from_rgb(77, 77, 77),
            text: Color32::from_rgb(255, 255, 255),
            weak: Color32::from_rgb(200, 200, 200),
            disabled: Color32::from_rgb(109, 109, 109),
        }
    } else {
        Pal {
            strip: Color32::from_rgb(232, 232, 232),
            field: Color32::from_rgb(255, 255, 255),
            field_stroke: Stroke::new(1.0_f32, Color32::from_rgb(229, 229, 229)),
            line: Color32::from_rgb(229, 229, 229),
            canvas: Color32::from_rgb(232, 232, 232),
            card: Color32::from_rgb(255, 255, 255),
            card_stroke: Stroke::new(1.0_f32, Color32::from_rgb(229, 229, 229)),
            content: Color32::from_rgb(255, 255, 255),
            hover: Color32::from_rgb(240, 240, 240),
            nav_sel: Color32::from_rgb(234, 234, 234),
            sel: Color32::from_rgb(204, 232, 255),
            sel_hover: Color32::from_rgb(190, 225, 255),
            // Explorer dosya adlarını tam siyah çizer; egui ClearType kullanmadığı için
            // 26,26,26 gri tonu ince metinde soluk kalıyordu
            text: Color32::BLACK,
            weak: Color32::from_rgb(96, 96, 96),
            disabled: Color32::from_rgb(160, 160, 160),
        }
    }
}

pub(crate) fn pal_of(ui: &egui::Ui) -> Pal {
    pal(ui.visuals().dark_mode)
}

/// Dil ayarını uygular (0 = Windows diline göre, n = `i18n::LANGS` içindeki n-1. dil)
pub(crate) fn apply_lang(lang: u8) {
    // STARFILE_LANG=en|tr|de|… ayarı geçersiz kılar (test ve kısayol için).
    // Eski ad (SWIFT_EXPLORER_LANG) kısayollarda kalmış olabilir, o da okunur.
    let forced = std::env::var("STARFILE_LANG")
        .or_else(|_| std::env::var("SWIFT_EXPLORER_LANG"))
        .ok()
        .and_then(|c| crate::i18n::lang_index(&c));
    crate::i18n::set_lang(match (forced, lang) {
        (Some(i), _) => i,
        (None, 0) => crate::i18n::system_lang(),
        (None, n) => n as usize - 1,
    });
}

/// Şemanın vurgu rengi, yoksa Windows'unki
pub(crate) fn theme_accent(theme: u8) -> Color32 {
    scheme::get(theme)
        .map(|c| c.accent)
        .or_else(shell::accent_color)
        .unwrap_or(Color32::from_rgb(0, 120, 212))
}

pub(crate) fn apply_theme(ctx: &egui::Context, accent: Color32, theme: u8) {
    scheme::set_active(theme);
    ctx.options_mut(|o| {
        o.theme_preference = match (scheme::get(theme), theme) {
            (Some(c), _) if c.dark => egui::ThemePreference::Dark,
            (Some(_), _) | (None, 1) => egui::ThemePreference::Light,
            (None, 2) => egui::ThemePreference::Dark,
            _ => egui::ThemePreference::System,
        };
        // Fare tekerleği bir diş döndüğünde Windows'un "kaç satır kaydırılsın"
        // ayarı kadar ilerlesin (Explorer'daki gibi). egui'nin varsayılanı çark
        // dişi başına yalnızca ~1 satırdır (40 px); 28 pt bir liste satırıdır.
        o.line_scroll_speed = 28.0 * text_factor() * crate::system::wheel_scroll_lines() as f32;
        // Dokunmatik kaydırma (kaydırma çeteceli): sürücü kesirli wheel-line
        // bildirir; 1 "line" ≈ bir satır. Parmağın hızına birebir izler,
        // kalkınca momentum ile süzülür (vendored egui'deki momentum yaması).
        o.touchpad_line_scroll_speed = 28.0 * text_factor();
    });
    for t in [egui::Theme::Dark, egui::Theme::Light] {
        let dark = t == egui::Theme::Dark;
        ctx.style_mut_of(t, |s| {
            s.interaction.selectable_labels = false;
            s.interaction.tooltip_delay = 0.45;
            // Windows'ta "Animasyonlar" kapalıysa anında tepki ver; açıksa yumuşak geçiş
            let anim = crate::system::animations();
            s.animation_time = if anim { 0.12 } else { 0.0 };
            s.scroll_animation = if anim {
                egui::style::ScrollAnimation::duration(0.18)
            } else {
                egui::style::ScrollAnimation::none()
            };
            s.spacing.item_spacing = egui::vec2(6.0, 4.0);
            s.spacing.button_padding = egui::vec2(8.0, 4.0);
            s.spacing.interact_size.y = (26.0 * text_factor()).round();
            s.spacing.menu_margin = egui::Margin::same(6);
            for (style, size) in [
                (egui::TextStyle::Body, 14.0),
                (egui::TextStyle::Button, 14.0),
                (egui::TextStyle::Small, 12.0),
                (egui::TextStyle::Heading, 20.0),
                (egui::TextStyle::Monospace, 13.0),
            ] {
                if let Some(f) = s.text_styles.get_mut(&style) {
                    f.size = text_size(size);
                }
            }
            let v = &mut s.visuals;
            let c = Chrome::of(dark);
            v.panel_fill = c.panel;
            v.window_fill = c.popup;
            v.extreme_bg_color = c.extreme;
            v.faint_bg_color = c.faint;
            v.code_bg_color = c.window;
            v.override_text_color = None;
            v.hyperlink_color = accent;
            let p = pal(dark);
            v.selection.bg_fill = p.sel;
            v.selection.stroke = Stroke::new(1.0_f32, c.text);
            v.window_corner_radius = CornerRadius::same(8);
            v.menu_corner_radius = CornerRadius::same(8);
            v.window_stroke = Stroke::new(1.0_f32, c.popup_stroke);
            v.striped = false;
            let w = &mut v.widgets;
            for wv in [
                &mut w.noninteractive,
                &mut w.inactive,
                &mut w.hovered,
                &mut w.active,
                &mut w.open,
            ] {
                wv.corner_radius = CornerRadius::same(5);
            }
            // Gezinti bölmesinin sağındaki ayraç ve menü ayraçları
            w.noninteractive.bg_stroke = Stroke::new(1.0_f32, c.divider);
            w.inactive.weak_bg_fill = c.button;
            w.inactive.bg_fill = w.inactive.weak_bg_fill;
            w.inactive.bg_stroke = Stroke::new(1.0_f32, c.button_stroke);
            w.hovered.weak_bg_fill = p.hover;
            w.hovered.bg_fill = w.hovered.weak_bg_fill;
            w.hovered.bg_stroke = Stroke::NONE;
            w.active.weak_bg_fill = c.pressed;
            w.active.bg_fill = w.active.weak_bg_fill;
            w.active.bg_stroke = Stroke::NONE;
            w.inactive.fg_stroke.color = c.text;
            w.hovered.fg_stroke.color = c.text;
            w.active.fg_stroke.color = c.text;
            w.noninteractive.fg_stroke.color = c.label;
        });
    }
    // Pencere çerçevesi: yuvarlatılmış köşeler, Mica camı ve temaya uygun kenarlık
    let dark_frame = match (scheme::get(theme), theme) {
        (Some(c), _) => c.dark,
        (None, 1) => false,
        (None, 2) => true,
        _ => ctx.style().visuals.dark_mode,
    };
    let line = pal(dark_frame).line;
    crate::system::apply_backdrop(dark_frame, (line.r(), line.g(), line.b()));
}

/// Ölçek: yerleşim (pencere, kenar boşlukları, simgeler) yalnızca monitör DPI'sına uyar;
/// Windows "Metin boyutu" ayarı (Ayarlar > Erişilebilirlik) yalnızca **yazı boyutuna**
/// uygulanır — Explorer'ın yaptığı da budur. Uygulama içinden yakınlaştırma
/// (Ctrl +, Ctrl -, Ctrl 0) kapalıdır.
pub(crate) fn apply_system_scale(ctx: &egui::Context) {
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.set_zoom_factor(1.0);
    set_ui_metrics(ctx, crate::system::text_scale());
}

/// Sistem metin ölçeği ve o anki cihaz piksel oranı (bkz. `ui_font`).
pub(crate) static UI_TEXT_SCALE: AtomicU32 = AtomicU32::new(0x3F80_0000); // 1.0f32
pub(crate) static UI_PPP: AtomicU32 = AtomicU32::new(0x3F80_0000); // 1.0f32

pub(crate) fn set_ui_metrics(ctx: &egui::Context, scale: f32) {
    UI_TEXT_SCALE.store(scale.to_bits(), Relaxed);
    UI_PPP.store(ctx.pixels_per_point().to_bits(), Relaxed);
}

pub(crate) fn text_scale() -> f32 {
    f32::from_bits(UI_TEXT_SCALE.load(Relaxed))
}

/// Yazı boyutu (nokta): metin ölçeği uygulanır **ve tam cihaz pikseline yuvarlanır**.
///
/// Taban, Windows'un ileti yazı tipidir (`system::message_font_px`): DPI ve
/// "Metin boyutu" ayarı bu metriğe zaten yansımıştır. Explorer ekranda tam bu
/// boyda çizer. Tasarım tabanı 14 px olduğu için fark oransal uygulanır.
///
/// Yuvarlama kritik: 14 punto × 1,39 = 19,4 piksel em boyu yarım piksele düşerse glif
/// gövdeleri iki piksel sütununa yayılır ve bir kelimede yalnızca rastgele bir iki harf
/// keskin kalır. Tam piksel em boyunda gövdeler piksel sütunlarına oturur.
pub(crate) fn text_size(size: f32) -> f32 {
    let ppp = f32::from_bits(UI_PPP.load(Relaxed)).max(0.25);
    let scaled = (size * text_factor()).max(11.0);
    // Yuvarlarken küçültme: en yakın tam piksele oturt
    let px = (scaled * ppp).round().max(1.0);
    px / ppp
}

/// Metnin tasarım tabanına (14 px) göre oranı; kaynak: sistem yazı tipi boyu.
pub(crate) fn text_factor() -> f32 {
    let system_px = crate::system::message_font_px().unwrap_or(12.0 * text_scale());
    (system_px / 14.0).max(0.75)
}

/// Ölçeklenmiş, piksele oturan yazı tipi
pub(crate) fn ui_font(size: f32) -> egui::FontId {
    egui::FontId::proportional(text_size(size))
}

/// Kod renklendirmesi için palet: düz metin, yorum, anahtar sözcük ve tema koyuluğu.
pub(crate) fn code_colors(ui: &egui::Ui, accent: Color32) -> crate::highlight::Colors {
    let p = pal_of(ui);
    crate::highlight::Colors {
        text: p.text,
        weak: p.weak,
        accent,
        dark: ui.visuals().dark_mode,
    }
}

/// Markdown olarak çizilecek uzantılar.
pub(crate) fn is_markdown_ext(ext: &str) -> bool {
    matches!(ext, "md" | "markdown" | "mdown" | "mkd" | "mdx")
}
