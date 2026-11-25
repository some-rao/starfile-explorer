//! Palette state, rows and command enums.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::fsutil::{self, Entry};


// ---------------------------------------------------------------- constants

/// Wait after the last keystroke before starting a folder scan.
pub(crate) const SCAN_DEBOUNCE: Duration = Duration::from_millis(160);
/// How often to repaint while a scan is streaming results.
pub(crate) const SCAN_REPAINT: Duration = Duration::from_millis(100);
/// Results shown in the palette; the rest is one "show all" row.
pub(crate) const MAX_ROWS: usize = 8;
/// Recently modified items shown while the query is empty.
pub(crate) const RECENT_ROWS: usize = 6;
/// Scan hits kept in memory. A broad "this PC" scan can match hundreds of
/// thousands of files; the palette only ever shows a handful, so keeping a
/// bounded sample keeps the per-frame sort and clone cheap. `found_total`
/// still reports the true match count.
pub(crate) const SCAN_KEEP: usize = 2000;

/// `(entry, score, matched byte ranges)`
pub(crate) type Candidate = (Entry, i32, Vec<(usize, usize)>);

pub(crate) fn input_id() -> egui::Id {
    egui::Id::new("palette_input")
}

// ---------------------------------------------------------------- state

#[derive(Clone)]
pub enum Mode {
    Files,
    Actions(Entry),
}

#[derive(Clone)]
pub enum RowKind {
    Entry(Entry),
    Command(ItemCmd),
    /// An application-level command, listed under the `>` prefix.
    App(AppCmd),
    /// A path the palette can navigate to (`/` path jump and `@` recent folders).
    Jump(PathBuf),
    /// Hands the query over to the toolbar search (current folder only).
    ShowAll,
}

#[derive(Clone)]
pub struct Row {
    pub kind: RowKind,
    pub label: String,
    pub spans: Vec<(usize, usize)>,
    pub detail: String,
    pub meta: String,
    pub enabled: bool,
    pub reason: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ItemCmd {
    Open,
    OpenWith,
    OpenContaining,
    OpenNewTab,
    Copy,
    Cut,
    Rename,
    Delete,
    CopyPath,
    Properties,
    Preview,
}

/// An application command listed by the `>` prefix. Every variant maps to an
/// existing [`Action`], so the palette adds no new behaviour of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AppCmd {
    NewTab,
    NewWindow,
    CloseTab,
    NewFolder,
    NewTextDoc,
    Undo,
    Refresh,
    Up,
    SelectAll,
    SelectNone,
    InvertSelection,
    Copy,
    Cut,
    Paste,
    /// View level index into `VIEW_LEVELS`.
    View(usize),
    Sort(fsutil::SortKey),
    ToggleHidden,
    ToggleExt,
    ToggleSplit,
    ToggleHighlight,
    GoHome,
    GoThisPc,
    GoGallery,
    /// Index into `App::known`.
    Known(usize),
    Terminal,
    Properties,
    CopyPath,
    CalcSize,
    Peek,
    /// Akrilik yerine bir arka plan resmi seç
    PickBackground,
    /// Arka plan resmini kaldırıp akriliğe dön
    ClearBackground,
    /// Seçili öğeleri kalıpla topluca yeniden adlandır
    BatchRename,
}

pub struct Scan {
    pub handle: fsutil::SearchHandle,
    pub key: String,
    pub found: Vec<Entry>,
    pub found_total: usize,
    pub scanned: u64,
    pub done: bool,
}

pub struct Palette {
    pub text: String,
    pub last_text: String,
    pub mode: Mode,
    /// Query and highlight restored when leaving `Actions`.
    pub saved_query: String,
    pub saved_cursor: usize,
    pub cursor: usize,
    pub rows: Vec<Row>,
    pub dirty: bool,
    pub scan: Option<Scan>,
    pub last_edit: Instant,
    /// Row that should be scrolled into view after keyboard navigation.
    pub scroll_to: Option<usize>,
}

impl Palette {
    pub fn new() -> Self {
        Palette {
            text: String::new(),
            last_text: String::new(),
            mode: Mode::Files,
            saved_query: String::new(),
            saved_cursor: 0,
            cursor: 0,
            rows: Vec::new(),
            dirty: true,
            scan: None,
            last_edit: Instant::now(),
            scroll_to: None,
        }
    }
}

