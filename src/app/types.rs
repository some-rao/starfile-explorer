//! Shared application types moved out of the monolithic `app.rs`.
//! No behaviour changes; visibility is widened only to the crate.

use crate::app::*;

#[derive(Clone)]
pub(crate) struct DragPaths(pub(crate) Vec<PathBuf>);

#[derive(Debug)]
pub(crate) enum Action {
    Navigate(PathBuf),
    OpenEntry(PathBuf, bool),
    OpenSelected,
    Up,
    Back,
    Forward,
    Refresh,
    NewTab(PathBuf),
    NewWindow,
    CloseTab(usize),
    Copy,
    Cut,
    Paste,
    PasteInto(PathBuf),
    /// "Şuraya kopyala…"/"Şuraya taşı…": hedef klasör seçildikten sonra transfer başlar
    PickDest {
        paths: Vec<PathBuf>,
        cut: bool,
    },
    Delete {
        permanent: bool,
    },
    Rename,
    NewFolder,
    /// newfile::KINDS dizininden öğe oluştur (0 klasör, 1 metin belgesi, diğerleri belgeler)
    New(usize),
    SelectAll,
    SelectNone,
    InvertSelection,
    CopyPath,
    Terminal(PathBuf),
    RunTerminal {
        name: String,
        args: String,
        dir: PathBuf,
    },
    Properties(PathBuf),
    OpenWith(PathBuf),
    TogglePalette,
    ClipboardPaths {
        paths: Vec<PathBuf>,
        cut: bool,
    },
    DeletePaths {
        paths: Vec<PathBuf>,
        permanent: bool,
    },
    RenamePath(PathBuf),
    CopyPathOf(Vec<PathBuf>),
    RevealPath(PathBuf),
    ShellMenu {
        extended: bool,
        /// Boş alan menüsü (seçim yok sayılır)
        background: bool,
    },
    /// Modern (Win11 tarzı) sağ tık menüsünü aç. `full` ise kabuk menüsünün
    /// tamamı listelenir ("Daha fazla seçenek göster").
    OpenMenu {
        target: MenuTarget,
        pos: Pos2,
        full: bool,
    },
    /// Toplu yeniden adlandırma penceresi
    BatchRename,
    CalcSize,
    AddBookmark(PathBuf),
    RemoveBookmark(PathBuf),
    StartSearch,
    ExitSearch,
    /// Aramanın kapsamını değiştir (çalışan aramayı yeniden başlatır)
    SetSearchScope(SearchScope),
    /// Filtre çipini kaldır
    RemoveChip(usize),
    Sort(SortKey),
    SetView(usize),
    /// Ayrıntılar sütununu aç/kapat (Ad her zaman açık).
    SetColumn(ColumnKind, bool),
    /// Sütun seçimi kapsamı: 0 = tüm klasörler, 1 = klasör başına.
    SetColumnsScope(u8),
    DropPaths {
        paths: Vec<PathBuf>,
        target: PathBuf,
        ctrl: bool,
        shift: bool,
    },
    Undo,
    // Boşluk ile PowerToys Peek önizleme
    Peek,
    ToggleHidden,
    ToggleExt,
    ToggleRememberViews,
    ForgetFolderView,
    ToggleHighlight,
    PickBackground,
    ClearBackground,
    SetQuickLook(u8),
    ToggleSplit,
    ToggleDefaultFm,
    ToggleBackground,
    ToggleAutostart,
    ToggleAutoUpdate,
    SetTheme(u8),
    SetLanguage(u8),
}

pub(crate) enum Dialog {
    None,
    ConfirmDelete {
        paths: Vec<PathBuf>,
    },
    Conflict {
        files: Vec<PathBuf>,
        dest: PathBuf,
        cut: bool,
        names: Vec<String>,
    },
    Help,
    /// Toplu yeniden adlandırma: kalıp + başlangıç numarası, canlı önizlemeli.
    BatchRename {
        items: Vec<PathBuf>,
        pattern: String,
        start: i64,
    },
    #[cfg(not(windows))]
    Properties(Box<crate::properties::Properties>),
}

pub(crate) enum UndoOp {
    Rename {
        from: PathBuf,
        to: PathBuf,
    },
    /// Toplu yeniden adlandırma: (eski, yeni) çiftleri
    Renamed(Vec<(PathBuf, PathBuf)>),
    Created(PathBuf),
    Moved(Vec<(PathBuf, PathBuf)>),
    Copied(Vec<PathBuf>),
    Trashed(Vec<PathBuf>),
}

/// Sağ tık menüsünün hedefi: seçili öğeler ya da klasörün boş alanı.
#[derive(Clone, Debug)]
pub(crate) enum MenuTarget {
    Items {
        paths: Vec<PathBuf>,
        is_dir: bool,
        in_search: bool,
        primary: PathBuf,
    },
    Background {
        folder: PathBuf,
        in_search: bool,
    },
}

/// Açık modern sağ tık menüsü ve ürettiği uygulama komutları.
pub(crate) struct MenuState {
    pub(crate) menu: Menu,
    pub(crate) actions: Vec<Action>,
    pub(crate) target: MenuTarget,
}

pub(crate) struct Renaming {
    pub(crate) path: PathBuf,
    pub(crate) text: String,
    pub(crate) first: bool,
}

pub(crate) struct Preview {
    pub(crate) path: Option<PathBuf>,
    pub(crate) data: Arc<Mutex<Option<(PathBuf, PreviewData)>>>,
}

impl Default for Preview {
    fn default() -> Self {
        Preview {
            path: None,
            data: Arc::new(Mutex::new(None)),
        }
    }
}

/// Yerleşik Hızlı Önizleme katmanı: veri arka planda okunur, katman kapanınca
/// iş parçacığı sonucu yalnızca bellekte kalır (yeni açılışta yeniden okunur).
pub(crate) struct QuickLook {
    pub(crate) entry: Entry,
    pub(crate) store: Preview,
}

impl QuickLook {
    pub(crate) fn new(entry: Entry) -> Self {
        QuickLook {
            entry,
            store: Preview::default(),
        }
    }
}
