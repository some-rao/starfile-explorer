//! Item and application command catalogues.

use crate::app::*;
use super::*;

// ---------------------------------------------------------------- item commands

pub fn item_commands(entry: &Entry) -> Vec<ItemCmd> {
    let mut commands = Vec::new();
    commands.push(ItemCmd::Open);
    if entry.is_dir {
        commands.push(ItemCmd::OpenNewTab);
    } else {
        commands.push(ItemCmd::OpenWith);
    }
    commands.push(ItemCmd::OpenContaining);
    commands.push(ItemCmd::Copy);
    commands.push(ItemCmd::Cut);
    commands.push(ItemCmd::Rename);
    commands.push(ItemCmd::Delete);
    commands.push(ItemCmd::CopyPath);
    commands.push(ItemCmd::Properties);
    commands.push(ItemCmd::Preview);
    commands
}

pub fn cmd_label(command: ItemCmd) -> &'static str {
    match command {
        ItemCmd::Open => "Aç",
        ItemCmd::OpenWith => "Birlikte aç…",
        ItemCmd::OpenContaining => "İçeren klasörü aç",
        ItemCmd::OpenNewTab => "Yeni sekmede aç",
        ItemCmd::Copy => "Kopyala",
        ItemCmd::Cut => "Kes",
        ItemCmd::Rename => "Yeniden adlandır",
        ItemCmd::Delete => "Sil",
        ItemCmd::CopyPath => "Yolu kopyala",
        ItemCmd::Properties => "Özellikler",
        ItemCmd::Preview => "Hızlı Önizleme",
    }
}

/// `Some(reason)` when the command cannot run for this target.
pub(crate) fn command_disabled(command: ItemCmd, entry: &Entry, app: &App) -> Option<&'static str> {
    let virtual_location = crate::tab::is_virtual(&entry.path) || entry.path.as_os_str().is_empty();
    let home = app.tabs[app.active].is_home();
    let root_reason = "Sürücü kökünde kullanılamaz";
    let here_reason = "Burada kullanılamaz";
    match command {
        ItemCmd::Rename | ItemCmd::Cut | ItemCmd::Delete => {
            if virtual_location {
                Some(root_reason)
            } else if home {
                Some(here_reason)
            } else {
                None
            }
        }
        ItemCmd::OpenContaining => {
            if virtual_location || entry.path.parent().is_none() {
                Some(root_reason)
            } else {
                None
            }
        }
        _ => None,
    }
}

// ---------------------------------------------------------------- app commands

/// The `>` command list, grouped the way Explorer's menus are.
pub fn app_commands(known: usize) -> Vec<AppCmd> {
    let mut commands = vec![
        AppCmd::NewTab,
        AppCmd::NewWindow,
        AppCmd::CloseTab,
        AppCmd::NewFolder,
        AppCmd::NewTextDoc,
        AppCmd::Undo,
        AppCmd::Refresh,
        AppCmd::Up,
        AppCmd::SelectAll,
        AppCmd::SelectNone,
        AppCmd::InvertSelection,
        AppCmd::Copy,
        AppCmd::Cut,
        AppCmd::Paste,
    ];
    for level in 0..VIEW_LEVELS.len() {
        commands.push(AppCmd::View(level));
    }
    for key in [
        fsutil::SortKey::Name,
        fsutil::SortKey::Modified,
        fsutil::SortKey::Type,
        fsutil::SortKey::Size,
    ] {
        commands.push(AppCmd::Sort(key));
    }
    commands.extend([
        AppCmd::ToggleHidden,
        AppCmd::ToggleExt,
        AppCmd::ToggleSplit,
        AppCmd::ToggleHighlight,
        AppCmd::PickBackground,
        AppCmd::ClearBackground,
        AppCmd::GoHome,
        AppCmd::GoThisPc,
        AppCmd::GoGallery,
    ]);
    for index in 0..known {
        commands.push(AppCmd::Known(index));
    }
    commands.extend([
        AppCmd::Terminal,
        AppCmd::Properties,
        AppCmd::CopyPath,
        AppCmd::CalcSize,
        AppCmd::BatchRename,
        AppCmd::Peek,
    ]);
    commands
}

pub(crate) fn sort_label(key: fsutil::SortKey) -> &'static str {
    match key {
        fsutil::SortKey::Name => "Ad",
        fsutil::SortKey::Modified => "Değiştirme tarihi",
        fsutil::SortKey::Type => "Tür",
        fsutil::SortKey::Size => "Boyut",
    }
}

pub(crate) fn app_cmd_label(cmd: AppCmd, app: &App) -> String {
    match cmd {
        AppCmd::NewTab => i18n::t("Yeni sekme").into(),
        AppCmd::NewWindow => i18n::t("Yeni pencere").into(),
        AppCmd::CloseTab => i18n::t("Sekmeyi kapat").into(),
        AppCmd::NewFolder => i18n::t("Yeni klasör").into(),
        AppCmd::NewTextDoc => i18n::t("Metin Belgesi").into(),
        AppCmd::Undo => i18n::t("Geri al").into(),
        AppCmd::Refresh => i18n::t("Yenile").into(),
        AppCmd::Up => i18n::t("Üst klasör").into(),
        AppCmd::SelectAll => i18n::t("Tümünü seç").into(),
        AppCmd::SelectNone => i18n::t("Hiçbirini seçme").into(),
        AppCmd::InvertSelection => i18n::t("Seçimi tersine çevir").into(),
        AppCmd::Copy => i18n::t("Kopyala").into(),
        AppCmd::Cut => i18n::t("Kes").into(),
        AppCmd::Paste => i18n::t("Yapıştır").into(),
        AppCmd::View(level) => {
            let level = level.min(VIEW_LEVELS.len() - 1);
            i18n::t(VIEW_LEVELS[level].1).into()
        }
        AppCmd::Sort(key) => i18n::t(sort_label(key)).into(),
        AppCmd::ToggleHidden => i18n::t("Gizli öğeler").into(),
        AppCmd::ToggleExt => i18n::t("Dosya adı uzantıları").into(),
        AppCmd::ToggleSplit => i18n::t("Bölünmüş görünüm").into(),
        AppCmd::ToggleHighlight => i18n::t("Kod vurgulama").into(),
        AppCmd::PickBackground => i18n::t("Arka plan resmi seç…").into(),
        AppCmd::ClearBackground => i18n::t("Arka planı kaldır").into(),
        AppCmd::GoHome => i18n::t("Giriş").into(),
        AppCmd::GoThisPc => i18n::t("Bu bilgisayar").into(),
        AppCmd::GoGallery => i18n::t("Galeri").into(),
        AppCmd::Known(index) => app
            .known
            .get(index)
            .map(|known| known.1.to_string())
            .unwrap_or_default(),
        AppCmd::Terminal => i18n::t("Terminalde aç").into(),
        AppCmd::Properties => i18n::t("Özellikler").into(),
        AppCmd::CopyPath => i18n::t("Yolu kopyala").into(),
        AppCmd::CalcSize => i18n::t("Klasör boyutlarını hesapla").into(),
        AppCmd::BatchRename => i18n::t("Toplu yeniden adlandır…").into(),
        AppCmd::Peek => i18n::t("Hızlı Önizleme").into(),
    }
}

/// `Some(reason)` when the application command cannot run right now.
pub(crate) fn app_cmd_disabled(cmd: AppCmd, app: &App) -> Option<&'static str> {
    let virtual_location = crate::tab::is_virtual(&app.tabs[app.active].path);
    let here_reason = "Burada kullanılamaz";
    match cmd {
        AppCmd::Paste => {
            if virtual_location {
                Some(here_reason)
            } else if app.clipboard.is_none() {
                Some("Pano boş")
            } else {
                None
            }
        }
        AppCmd::Undo => {
            if app.undo.is_empty() {
                Some("Geri alınacak bir işlem yok")
            } else {
                None
            }
        }
        AppCmd::NewFolder
        | AppCmd::NewTextDoc
        | AppCmd::Terminal
        | AppCmd::Properties
        | AppCmd::CopyPath
        | AppCmd::CalcSize
        | AppCmd::BatchRename => {
            if virtual_location {
                Some(here_reason)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// The action an application command maps to. Every variant reuses an existing
/// [`Action`]; the palette only decides which one and for which folder.
pub(crate) fn app_cmd_action(cmd: AppCmd, app: &App) -> Action {
    let current = app.tabs[app.active].path.clone();
    match cmd {
        AppCmd::NewTab => Action::NewTab(PathBuf::new()),
        AppCmd::NewWindow => Action::NewWindow,
        AppCmd::CloseTab => Action::CloseTab(app.active),
        AppCmd::NewFolder => Action::NewFolder,
        AppCmd::NewTextDoc => Action::New(1),
        AppCmd::Undo => Action::Undo,
        AppCmd::Refresh => Action::Refresh,
        AppCmd::Up => Action::Up,
        AppCmd::SelectAll => Action::SelectAll,
        AppCmd::SelectNone => Action::SelectNone,
        AppCmd::InvertSelection => Action::InvertSelection,
        AppCmd::Copy => Action::Copy,
        AppCmd::Cut => Action::Cut,
        AppCmd::Paste => Action::Paste,
        AppCmd::View(level) => Action::SetView(level),
        AppCmd::Sort(key) => Action::Sort(key),
        AppCmd::ToggleHidden => Action::ToggleHidden,
        AppCmd::ToggleExt => Action::ToggleExt,
        AppCmd::ToggleSplit => Action::ToggleSplit,
        AppCmd::ToggleHighlight => Action::ToggleHighlight,
        AppCmd::PickBackground => Action::PickBackground,
        AppCmd::ClearBackground => Action::ClearBackground,
        AppCmd::GoHome => Action::Navigate(PathBuf::new()),
        AppCmd::GoThisPc => Action::Navigate(PathBuf::from(THIS_PC)),
        AppCmd::GoGallery => Action::Navigate(PathBuf::from(crate::tab::GALLERY)),
        AppCmd::Known(index) => Action::Navigate(
            app.known
                .get(index)
                .map(|known| known.2.clone())
                .unwrap_or_default(),
        ),
        AppCmd::Terminal => Action::Terminal(current),
        AppCmd::Properties => Action::Properties(current),
        AppCmd::CopyPath => Action::CopyPath,
        AppCmd::CalcSize => Action::CalcSize,
        AppCmd::BatchRename => Action::BatchRename,
        AppCmd::Peek => Action::Peek,
    }
}

