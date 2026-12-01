//! Arayüz: Windows 11 Dosya Gezgini düzeni — sekmeler, araç çubuğu kartı,
//! gezinti bölmesi (ağaç), Giriş sayfası, ayrıntılar/simge görünümleri,
//! Hızlı Önizleme katmanı ve komut paleti.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{
    Align, Align2, Color32, CornerRadius, DragAndDrop, Key, Layout, Modifiers, Pos2, Rect,
    RichText, Sense, Stroke, Vec2,
};
use egui_extras::{Column, TableBuilder};

use crate::config::{ColumnKind, ColumnPrefs, Config, FolderView, config_path, load_config};
use crate::fsutil::{self, Conflict, Entry, GroupMode, Job, JobKind, PreviewData, SortKey};
use crate::menu::{self, Cmd, Menu, Node, Quick};
use crate::newfile;
use crate::query::{Query, SearchScope};
use crate::scheme;
use crate::shell::{self, ImageCache, Img, MenuResult};
use crate::tab::{normalize, Tab, THIS_PC};
use crate::win::{self, DriveInfo};

mod commands;
mod features;
mod keys;
mod lifecycle;
mod navigation;
mod startup;
mod types;
mod ui;
mod utils;
mod window;

#[cfg(test)]
mod scroll_patch_tests;

pub(crate) use features::palette;
pub(crate) use lifecycle::uninstall_cleanup;
pub(crate) use startup::*;
pub(crate) use types::*;
pub(crate) use utils::*;
pub(crate) use ui::*;

/// Kart köşe yarıçapı — palet, menü ve hızlı önizleme ile aynı dil
pub(crate) const R_CARD: f32 = 10.0;
/// İç denetimler: düğmeler, alanlar, seçili satırlar
pub(crate) const R_CTRL: f32 = 6.0;
/// Sekme şeridinin üstünde bırakılan cam boşluk: sekmeler bu boşluğun altında
/// yüzen "hap" kartlar gibi durur.
const TAB_GAP: f32 = 6.0;

/// Görünüm seviyeleri: 0 = Ayrıntılar, diğerleri simge boyutu (mantıksal piksel)
const VIEW_LEVELS: [(u32, &str); 5] = [
    (0, "Ayrıntılar"),
    (32, "Küçük simgeler"),
    (48, "Orta simgeler"),
    (96, "Büyük simgeler"),
    (256, "Çok büyük simgeler"),
];

const ICONS: &str = "icons";
const FLUENT: &str = "fluent";
const UPDATE_INTERVAL: u64 = 3600;

pub struct App {
    tabs: Vec<Tab>,
    active: usize,
    sort: SortKey,
    asc: bool,
    show_hidden: bool,
    show_ext: bool,
    view_level: usize,
    theme: u8,
    lang: u8,
    bookmarks: Vec<PathBuf>,
    recent: Vec<PathBuf>,
    tips_dismissed: bool,
    /// Date-grouped folders (legacy list; `ungrouped` stores explicit "off").
    grouped: Vec<PathBuf>,
    /// Folders where grouping was explicitly turned off.
    ungrouped: Vec<PathBuf>,
    /// Her klasörün kendi görünümü (bkz. `FolderView`)
    remember_views: bool,
    folder_views: HashMap<String, FolderView>,
    /// Etkin Ayrıntılar sütun seçimi (Ad her zaman açık).
    columns: ColumnPrefs,
    /// Tüm klasörler için geçerli sütunlar; kapsam klasör başına olduğunda
    /// klasörün kendi seçimi yoksa buna dönülür.
    global_columns: ColumnPrefs,
    /// 0 = sütun seçimi tüm klasörlerde geçerli, 1 = klasör başına.
    columns_scope: u8,
    /// Görünümü en son uygulanan klasörün anahtarı; sekme/klasör değişimini yakalar
    view_key: Option<String>,
    /// Klasör -> (depo bilgisi, alınma zamanı); 5 sn TTL
    git_cache: HashMap<PathBuf, (Option<Arc<crate::git::GitInfo>>, Instant)>,
    git_tx: std::sync::mpsc::Sender<(PathBuf, Option<Arc<crate::git::GitInfo>>)>,
    git_rx: std::sync::mpsc::Receiver<(PathBuf, Option<Arc<crate::git::GitInfo>>)>,
    git_pending: std::collections::HashSet<PathBuf>,
    /// Kod önizlemesinde sözdizimi renklendirmesi
    highlight: bool,
    /// Boşluk tuşu: 0 = yerleşik Hızlı Önizleme, 1 = PowerToys Peek, 2 = kapalı
    quick_look: u8,
    /// Arka plan resmi (akrilik yerine); doku hazır olana kadar `None`
    wallpaper: Option<egui::TextureHandle>,
    wallpaper_path: Option<PathBuf>,
    wallpaper_tx: std::sync::mpsc::Sender<(PathBuf, Option<egui::ColorImage>)>,
    wallpaper_rx: std::sync::mpsc::Receiver<(PathBuf, Option<egui::ColorImage>)>,
    /// Açık Hızlı Önizleme katmanı (Boşluk)
    quick: Option<QuickLook>,
    /// Ctrl+K komut paleti
    palette: Option<palette::Palette>,
    /// Bölünmüş görünüm açık mı
    split: bool,
    /// İkinci bölmenin sekmeleri (odak dışındayken)
    pane2: Vec<Tab>,
    pane2_active: usize,
    /// Odaklı bölme: 0 sol, 1 sağ. `self.tabs` her zaman odaklı kümedir.
    focus: u8,
    /// Birincil sekme kümesi (`tabs`) solda mı çiziliyor? Odak değişince
    /// kümeler takas edilir ve bu bayrak da döner; böylece kullanıcının
    /// baktığı içerik yerinde kalır (odak değişimi görsel zıplama yaratmaz).
    left_tabs: bool,
    /// Şu an çizilen bölme (0 sol, 1 sağ). Bölünmüş görünümde iki bölme de aynı
    /// pencere öğelerini kullandığından, egui kimliklerinin çakışmaması için
    /// kimliklere bu numara eklenir (bkz. `split_area`).
    pane_no: u8,
    background: bool,
    /// Sonraki açılışları bu süreç karşılıyor; kapanınca gizlenip bekleyebilir
    resident: bool,
    autostart: bool,
    previous_folder_app: Option<String>,
    /// Varsayılan dosya yöneticisi mi; menü ilk açılınca sorulur (Linux'ta bir süreç çalıştırır)
    default_fm: Option<bool>,
    /// Arka plandaki denetleyici okur; kapatılınca bir sonraki denetim atlanır
    auto_update: Arc<AtomicBool>,
    update_rx: std::sync::mpsc::Receiver<crate::update::Found>,
    /// Güncelleme denetleyicisini uyandırır
    update_wake: std::sync::mpsc::Sender<()>,
    /// Yeni sürüm hazır ama kurulmadı: (sürüm, sürüm sayfası). Kalıcı kart
    /// olarak gösterilir; pencere gizliyken gelen bildirim kaybolmasın.
    update_available: Option<(String, String)>,
    last_update_check: Arc<AtomicU64>,
    /// Yeni sürüm kuruldu: pencere kapanınca gizlenmek yerine yeni sürüm başlatılır
    update_installed: bool,
    /// Oturum açılışında başladı: pencere hiç gösterilmeden beklemeye geçer
    #[cfg_attr(not(windows), allow(dead_code))]
    start_hidden: bool,
    /// Bilinen klasörler (Masaüstü, İndirilenler…) — açılışta bir kez
    known: Vec<(&'static str, &'static str, PathBuf)>,
    /// Gezinti bölmesinde açık düğümler
    tree_open: std::collections::HashSet<PathBuf>,
    drives: Arc<Mutex<Vec<DriveInfo>>>,
    drives_refreshed: Instant,
    clipboard: Option<(Vec<PathBuf>, bool)>,
    jobs: Vec<Arc<Job>>,
    dir_sizes: Arc<Mutex<HashMap<PathBuf, u64>>>,
    dialog: Dialog,
    address_edit: Option<String>,
    address_focus: bool,
    type_buf: String,
    type_time: Instant,
    toasts: Vec<(String, Instant, bool)>,
    /// Önizlemede seçili klasörün içeriği (arka planda okunur)
    peek: HashMap<PathBuf, Arc<[Entry]>>,
    peek_pending: std::collections::HashSet<PathBuf>,
    peek_tx: std::sync::mpsc::Sender<(PathBuf, Vec<Entry>)>,
    peek_rx: std::sync::mpsc::Receiver<(PathBuf, Vec<Entry>)>,
    /// Bu karede gömülü görüntüleyicinin (WebView2) kaplaması istenen alan
    web_want: Option<crate::webview::Want>,
    web: crate::webview::WebView,
    ctrl_v_prev: bool,
    last_title: String,
    images: ImageCache,
    type_names: HashMap<String, String>,
    hwnd: Option<isize>,
    renaming: Option<Renaming>,
    undo: Vec<UndoOp>,
    /// Alt klasör listeleri (gezinti ağacı, adres çubuğu). Arka planda okunur; paylaşımlı
    /// tutulur ki her karede kopyalanmasın.
    subdirs: HashMap<PathBuf, Arc<[PathBuf]>>,
    subdirs_pending: std::collections::HashSet<PathBuf>,
    subdirs_tx: std::sync::mpsc::Sender<(PathBuf, bool, Vec<PathBuf>)>,
    subdirs_rx: std::sync::mpsc::Receiver<(PathBuf, bool, Vec<PathBuf>)>,
    grid_cols: usize,
    inject_release: Option<Pos2>,
    accent: Color32,
    zoom_acc: f32,
    marquee: Option<Pos2>,
    item_rects: Vec<(usize, Rect)>,
    /// Bölme başına son kaydırma konumu `(offset, görünür yükseklik)`. İki bölme
    /// aynı alanı paylaşırsa biri kaydırılınca öteki de kayar.
    grid_scroll: [(f32, f32); 2],
    silent_jobs: Vec<usize>,
    /// Açık modern sağ tık menüsü
    menu: Option<MenuState>,
    saved_config: String,
    last_autosave: Instant,
    /// Linux'ta pencere yöneticisinin geçişi sürerken gereksiz arka plan işlerini ertele.
    #[cfg_attr(windows, allow(dead_code))]
    window_transition_until: Instant,
    /// Açılış: pencere ilk içerik (liste + ikonlar) hazır olana dek gizli
    #[cfg_attr(not(windows), allow(dead_code))]
    started: Instant,
    frames: u32,
    revealed: bool,
    /// Açılışta eframe'in geri yüklediği pencere geometrisi denetlendi mi (bkz. `repair_restored_window`)
    window_checked: bool,
    /// Pencere simge durumunda mı (bkz. `App::save`)
    minimized: bool,
    /// Simge durumunda kaydedilmesin diye saklanan son geçerli eframe pencere durumu
    good_window: Option<String>,
    ctx: egui::Context,
}
