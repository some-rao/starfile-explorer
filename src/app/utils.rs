//! General app helpers: folder lists, labels, path expansion, type names,
//! split-pane merging, and small formatting utilities.

use crate::app::*;

pub(crate) fn list_subdirs(dir: &Path, show_hidden: bool) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut v: Vec<(String, PathBuf)> = rd
        .flatten()
        .filter_map(|de| {
            let md = de.metadata().ok()?;
            let a = fsutil::attributes(&de.path(), &md);
            let is_dir = a & fsutil::ATTR_DIR != 0;
            let hidden = fsutil::is_hidden_attr(a);
            (is_dir && (show_hidden || !hidden))
                .then(|| (de.file_name().to_string_lossy().to_lowercase(), de.path()))
        })
        .collect();
    v.sort_by(|a, b| fsutil::natural_cmp(&a.0, &b.0));
    v.into_iter().map(|(_, p)| p).collect()
}

pub(crate) fn known_folders() -> Vec<(&'static str, &'static str, PathBuf)> {
    [
        ("🖥", crate::i18n::t("Masaüstü"), dirs::desktop_dir()),
        ("⬇", crate::i18n::t("İndirilenler"), dirs::download_dir()),
        ("📄", crate::i18n::t("Belgeler"), dirs::document_dir()),
        ("🖼", crate::i18n::t("Resimler"), dirs::picture_dir()),
        ("🎵", crate::i18n::t("Müzikler"), dirs::audio_dir()),
        ("🎞", crate::i18n::t("Videolar"), dirs::video_dir()),
    ]
    .into_iter()
    .filter_map(|(i, n, p)| p.map(|p| (i, n, p)))
    .collect()
}

pub(crate) fn path_label(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.to_string_lossy().trim_end_matches('\\').to_string())
}

/// Öğe menüsünün hedefi: tıklanan öğe artı o anki seçim.
pub(crate) fn menu_target_items(t: &Tab, path: &Path, is_dir: bool, in_search: bool) -> MenuTarget {
    let mut paths = t.selected_paths();
    if paths.is_empty() {
        paths.push(path.to_path_buf());
    }
    MenuTarget::Items {
        paths,
        is_dir,
        in_search,
        primary: path.to_path_buf(),
    }
}

/// %ORTAM% değişkenleri, ~ ve kabuk kısayolları (shell:downloads vb.)
pub(crate) fn expand_path(s: &str) -> PathBuf {
    let lower = s.to_lowercase();
    let shortcut = match lower.as_str() {
        "shell:desktop" | "masaüstü" | "desktop" => dirs::desktop_dir(),
        "shell:downloads" | "indirilenler" | "downloads" => dirs::download_dir(),
        "shell:personal" | "belgeler" | "documents" => dirs::document_dir(),
        "shell:my pictures" | "resimler" | "pictures" => dirs::picture_dir(),
        "shell:appdata" => dirs::config_dir(),
        "shell:local appdata" => dirs::data_local_dir(),
        "shell:profile" => dirs::home_dir(),
        "giriş" | "home" | "" => Some(PathBuf::new()),
        _ => None,
    };
    if let Some(p) = shortcut {
        return p;
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('%') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('%') {
            Some(b) => {
                let var = &after[..b];
                out.push_str(&std::env::var(var).unwrap_or_else(|_| format!("%{var}%")));
                rest = &after[b + 1..];
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    if let Some(r) = out.strip_prefix('~') {
        if let Some(h) = dirs::home_dir() {
            return normalize(&PathBuf::from(format!("{}{}", h.display(), r)));
        }
    }
    normalize(Path::new(&out))
}

// ================================================================ dosya görünümleri

pub(crate) fn type_name_cached(map: &mut HashMap<String, String>, e: &Entry) -> String {
    if e.is_dir {
        return crate::i18n::t("Dosya klasörü").into();
    }
    if e.ext.is_empty() {
        return crate::i18n::t("Dosya").into();
    }
    map.entry(e.ext.clone())
        .or_insert_with(|| {
            let n = shell::type_name(&e.ext);
            if n.is_empty() {
                fsutil::kind_label(e)
            } else {
                n
            }
        })
        .clone()
}

/// Önizleme verisini arka planda okur; aynı yol için yeniden okumaz.
/// Bölünmüş görünüm kapanırken hangi sekme kümesinin ana görünüm olarak
/// kalacağını belirler: odaklı bölmenin sekmeleri.
///
/// Sıra önemlidir: ikinci bölmenin sekmeleri **önce** ana kümeye taşınır, sonra
/// ikinci bölme boşaltılır. Ters sıra (önce boşaltma, sonra takas) odak sağda
/// iken `tabs`'ı boş bırakıyor ve sonraki karede dizin taşmasıyla uygulamayı
/// çökertiyordu.
pub(crate) fn merge_split_panes(
    tabs: Vec<Tab>,
    active: usize,
    pane2: Vec<Tab>,
    pane2_active: usize,
    focus: u8,
) -> (Vec<Tab>, usize) {
    let (mut tabs, mut active) = if focus != 0 && !pane2.is_empty() {
        (pane2, pane2_active)
    } else {
        (tabs, active)
    };
    if tabs.is_empty() {
        // Emniyet: hiç sekme kalmadıysa Bu bilgisayar'a dön.
        tabs.push(Tab::new_lazy(std::path::PathBuf::from(THIS_PC)));
        active = 0;
    } else {
        active = active.min(tabs.len() - 1);
    }
    (tabs, active)
}

pub(crate) fn ensure_preview(store: &mut Preview, path: &Path, ctx: &egui::Context) {
    if store.path.as_deref() == Some(path) {
        return;
    }
    store.path = Some(path.to_path_buf());
    *store.data.lock().unwrap() = None;
    let data = store.data.clone();
    let p = path.to_path_buf();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let d = fsutil::read_preview(&p);
        *data.lock().unwrap() = Some((p, d));
        ctx.request_repaint();
    });
}

/// `#RRGGBB` biçiminde renk; gömülü sayfalara (oynatıcı/HTML) aktarılır.
pub(crate) fn hex_color(c: egui::Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

pub(crate) fn fmt_secs(s: f64) -> String {
    let s = s.round() as u64;
    if s < 60 {
        crate::i18n::tf("{} sn", &[&s])
    } else if s < 3600 {
        crate::i18n::tf("{} dk {} sn", &[&(s / 60), &(s % 60)])
    } else {
        crate::i18n::tf("{} sa {} dk", &[&(s / 3600), &((s % 3600) / 60)])
    }
}
