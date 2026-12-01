# Decision log

Short architectural decisions that are easy to lose in chat. Keep the newest
entry at the top; once a decision is superseded, mark it as such rather than
rewriting history.

## 2026-12-01 (follow-up 3) — v0.8.2 release

The update-notice and signing support changes are published as 0.8.2. The
version is bumped in `Cargo.toml`/`Cargo.lock`, the Windows installer default,
the changelog and the AppStream metainfo; `main` is fast-forwarded and tag
`v0.8.2` is pushed, which triggers the release workflow. The repository has no
signing secrets, so this release is still unsigned and SmartScreen will warn
until a certificate is configured.

## 2026-12-01 — Make update notices visible and support release signing

### Context

Installing the 0.8.1 release showed the SmartScreen "Windows protected your PC"
dialog, and the installed 0.8.0 build never announced 0.8.1.

SmartScreen is code-signing reputation, not something Rust can change. The
checker also had three real gaps:

- the persisted `last_update_check` also gated the launch check and the
  reopen wake, so a check made shortly before the release blocked the next one
  for an hour;
- with auto-update off the checker did not run at all;
- `Found::Available` was a 4-second toast, so a check that finished while the
  window was parked could expire before the user reopened it.

### Decision

- Launch and window-reopen checks bypass the hourly stamp; only the hourly
  loop uses `last_update_check`.
- The checker always runs in the resident process; `check(install_now)` decides
  whether to swap the exe. Turning auto-update on wakes the checker.
- A failed request retries after 5 minutes instead of consuming the hourly slot.
- `Found::Available` fills `App.update_available` and renders a persistent
  card (version + Download/Later) in the overlay area, not a toast.
- CI signs `starfile.exe`, the portable `StarFile.exe` and the installer when
  `WINDOWS_CERT_PFX_BASE64` / `WINDOWS_CERT_PASSWORD` secrets exist. Without a
  certificate the build stays unsigned and README documents the bypass.

### Consequences

- Update notices survive the window being hidden and appear even when
  auto-install is off.
- SmartScreen can only disappear with a trusted OV/EV certificate plus
  reputation; no code change can remove it.
- Three i18n keys were added to all eight tables: `Yeni sürüm hazır: {}`,
  `İndir`, `Daha sonra`.

### Verification

- `cargo check` (Linux), `cargo test` (66 pass, 1 ignored) and the Windows
  toolchain `cargo check` all pass.

## 2026-12-01 (follow-up) — v0.8.1 tag and main

The user approved publishing, which supersedes the "do not move the tag"
bullet in the entry below. `main` was fast-forwarded to the release commit and
the stale `v0.8.1` tag (previously `0020cbe`, older than `v0.8.0`) was
force-moved to it. Pushing the tag lets `.github/workflows/build.yml` produce
the installer, portable executables, Linux builds, flatpak and `latest.json`
for the release.

## 2026-12-01 — Release v0.8.1

### Context

The caption-flash fix and smart grouping are user-visible changes, so the
`refactor/app-restructure` branch is published as 0.8.1 instead of being folded
into 0.8.0.

### Decision

- Bump the crate to `0.8.1` in `Cargo.toml`/`Cargo.lock`. The version shown in
  the shortcuts dialog, logs, HTTP user agent and update check comes from
  `CARGO_PKG_VERSION`, so no source changes are needed.
- Keep the Windows installer default in sync (`starfile.iss`
  `#define AppVersion "0.8.1"`). The release workflow overrides it from the
  tag, but a local ISCC build must produce `StarFile-Setup-0.8.1.exe`.
- Add the AppStream release entries (0.8.0 was missing) because the version
  lives in three places: `Cargo.toml`, the git tag and the metainfo file.
- Do **not** move the existing `v0.8.1` tag: it points at `0020cbe`, which is
  older than `v0.8.0` and has no GitHub release. Retagging changes what the
  release workflow builds, so it stays a separate, explicit step.

### Consequences

- No runtime behaviour changes; `cargo check` still passes.
- Until the tag is moved (or a fresh tag is cut from `main`), there is no
  GitHub release for 0.8.1 and the in-app updater still points at 0.8.0.

### Verification

- `cargo check --offline` (Linux): pass.

## 2026-12-01 — Suppress the native caption flash and group folders smartly

### Context

Two user reports came together:

1. Clicking any folder (sidebar or pane) briefly showed a classic Windows-7
   style header with the folder path and minimize/maximize/close buttons.
2. Folders and files looked scattered, especially after sorting by date: a
   folder could sit between two files with no visual separation.

The window is deliberately borderless but keeps
`WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX`
so DWM can animate minimize/maximize. `WM_NCCALCSIZE -> 0` hides the visible
caption, but the handler only ran for `wParam == TRUE`. Navigation changes the
window title through `ViewportCommand::Title` (winit calls `SetWindowTextW`);
USER32 then recalculates or paints non-client content, and the default handler
was allowed to run for the unhandled cases. That is the strip the user saw.

Separately, `compare` intentionally mixed folders with files for
`SortKey::Modified` (comment: "Like Explorer"), so date sorting put folders
between files. Grouping was only available as per-folder date buckets.

### Decision

- **No native non-client painting, ever.** `WM_NCCALCSIZE` now returns 0 for
  both `wParam` values (the maximized work-area clamp still runs for `TRUE`).
  `WM_NCPAINT` and `WM_NCACTIVATE` are acknowledged without delegating to
  `DefSubclassProc`, so a title change or activation cannot paint the classic
  caption/buttons into a frame region for a frame. The invisible animation
  styles stay unchanged.
- **Folders first for every sort key.** `compare` always orders directories
  before files, including for `Modified`, before applying the chosen sort and
  direction. Descending reverses items *inside* each kind, not the kind order.
- **Smart grouping is the default.** `GroupMode { None, Date, Smart }` in
  `models/sort.rs`; `Smart` splits the already sorted list into a "Klasörler"
  and a "Dosyalar" section, but only when both kinds are present. A folder
  with only files or only folders stays a plain list, so headers never add
  noise. The group labels are Turkish keys translated at render time and double
  as the collapse-state keys, like `DATE_GROUPS`.
- **Per-folder mode without a schema break.** `Config.grouped` remains the
  authoritative date-grouped list (Downloads by default). New
  `Config.ungrouped` records folders where grouping was explicitly turned off.
  Anything in neither list uses smart grouping. Both lists are independent of
  `remember_views`, matching the old grouping behaviour; `FolderView.grouped`
  is kept only so old config files still deserialize.
- The toolbar **Grupla** submenu now offers `Akıllı (klasörler ve dosyalar)`,
  `Değiştirme tarihi`, and `(Yok)` per folder. Selecting one writes the
  corresponding list and rebuilds all views.
- `prefetch_startup` mirrors the new rules (date sort only for `Date`; smart
  needs no extra pass because `compare` already puts folders first).

### Consequences

- Existing configs load unchanged. A folder that was never explicitly
  ungrouped becomes smart-grouped after the upgrade; Downloads keeps its date
  buckets. Old `FolderView.grouped` values are no longer read.
- Grid, details and search results share the same folder-first ordering. Smart
  grouping also applies to search results; date buckets remain suppressed
  while searching.
- Three new i18n keys were added to all eight tables: the smart option and the
  two section headers.

### Verification

- Unit tests: folders lead for all four sort keys in both directions; smart is
  the default mode.
- `cargo check`, `cargo test` (66 pass, 1 ignored), screenshot-feature check,
  and the Windows toolchain check (which compiles the Win32 handler).
- Manual Windows check still required for the flash: open/close folders from
  the sidebar and pane and confirm no caption strip appears.

## 2026-12-01 — Git dots, decimal sizes, selectable columns, application log

### Context

Three UI complaints and a debuggability request landed together:

1. The letter badges (`M`/`?`/`!`) looked heavy in both list and tile views, and
   every untracked file in a repository showed a `?` badge even though it was
   not a meaningful change.
2. Sizes rendered as `12,7 MB` (comma decimal), which reads as a thousands
   separator to many users.
3. The Details columns (Date modified / Type / Size) were fixed. Users wanted
   to choose which columns appear and whether that choice is global or per
   folder.
4. Desktop releases have no console; debugging required a persistent log.

### Decision

- **Git badge → dot.** `GitBadge` is now `Modified`, `Added`, `Renamed`,
  `Conflict`; `badge_for` returns `None` for `?` and `!`, so only tracked
  changes are surfaced. The dot is painted inline before the name in Details
  and at the top-right of the icon tile in Grid, with fixed colors
  (amber/green/blue/red) and `4.2 * text_factor()` radius. Folder badges keep
  bubbling up with priority conflict > modified > renamed > added.
- **Sizes.** `format_size` keeps 1024-based units but formats with a `.`
  decimal point and a space before the unit (`12.7 MB`).
- **Columns.** `ColumnPrefs { modified, kind, size }` defaults to all-on; Name
  is always rendered and Type still auto-hides below 620 px. `Config.columns`
  is the global set and `Config.columns_scope` (0 global, 1 per folder) selects
  how it is applied. `FolderView.columns` stores per-folder overrides. Column
  state is independent of `remember_views`, so per-folder columns work even
  when view remembering is off. The View dropdown gains a **Sütunlar** submenu
  with Name (fixed), the three toggles, and the scope pair.
- **Logging.** New `services/logging.rs`: append-only file in the config dir,
  4 MiB rotation to `.1`, level from `STARFILE_LOG` (default `info`), path
  override `STARFILE_LOG_FILE`, `try_lock` writes so the panic hook cannot
  deadlock, and crate-root macros. `logging::init()` is the first call in
  `run()`. Panic messages are duplicated into the rolling log from
  `diag::install`. Instrumentation covers startup/hand-off, `App::new`, config
  saves, every action (Debug), navigation, listing, search, Git probes, jobs and
  toasts.

### Consequences

- Old configs load unchanged (`Config` has `#[serde(default)]`); new fields
  fall back to Explorer-like defaults.
- The Git status map still records `?`/`!` (used for `dirty`), but they never
  produce a badge.
- Two new i18n keys were added to all eight tables: `Sütunlar`,
  `Tüm klasörlerde geçerli`, `Yalnızca bu klasörde`.
- Logging is best-effort: under mutex contention a line may be dropped rather
  than blocking the UI.

### Verification

- Unit tests: size formatting, default/legacy config, `FolderView` round-trip,
  tracked-only folder badges, logging level parsing.
- `cargo check`, `cargo test` (64 pass, 1 ignored), `--features screenshot`
  check, and the Windows toolchain check.
- Manual: open a repo with untracked files (no dots), toggle columns in View →
  Sütunlar, switch the scope and navigate between folders, then inspect
  `%APPDATA%\StarFile\starfile.log` (or `STARFILE_LOG_FILE`).

## 2026-11-28 — Empty folders and a WSL-aware breadcrumb

### Context

The empty-folder message was drawn at a fixed offset *before* the table, so it
appeared above the column headers in small grey text. With zero items the
headers were pure clutter, and the previous iteration's action buttons were
unwanted. Empty folders also looked identical to populated ones in the list.
The breadcrumb rendered `This PC > \\wsl.localhost\Ubuntu` (WSL is not a child
of This PC), showed the raw UNC segment, had no middle-segment collapsing, and
left a chevron after the last segment.

### Decision

- When a folder has no visible entries, skip the details/grid table entirely
  and paint only `Bu klasör boş.` centred in the content area. No column
  headers, no action buttons, no icon. Search/filter "no matches" messages use
  the same centred layout; an unreadable folder shows only its error line.
- Probe directory emptiness once while building each `Entry`
  (`Entry::empty_dir`). Empty folders get a muted blue-grey folder glyph with a
  short centre line instead of the platform shell icon, in both Details and
  Grid views. The probe runs in the existing background listing thread; it
  costs one `read_dir` per folder (including search hits), which is acceptable
  for local folders and avoids per-frame checks.
- Detect `\\wsl.localhost\<distro>` and `\\wsl$\<distro>` paths and render the
  root as `Linux (Distro)` with a penguin badge, never under This PC.
- Collapse overflowing **middle** breadcrumb segments into a `…` menu while
  keeping the first and last visible. Draw separators only *between* items, so
  there is no trailing chevron; each separator opens the children menu of the
  segment before it.
- No new i18n keys: the empty message already existed and the WSL label is
  generated from the distro name.

### Consequences

- `Entry` gained a field; test fixtures were updated.
- The breadcrumb no longer offers a menu on the leading This PC icon; the
  separator after the first crumb covers that case.

### Verification

- Unit tests: WSL UNC parsing, empty-directory detection (temp directory), and
  middle-segment collapsing (first/last never hidden).
- `cargo test` on Linux; Windows toolchain `cargo check`.
- Manual: open an empty folder (centred message, no headers), inspect empty vs
  populated folder icons, and narrow the window to confirm `…` collapsing.

## 2026-11-25 — Replace the Git column with inline status badges

### Context

The Details view has a `Git` column, but it is empty for most rows because only
files with a porcelain status get a letter. The branch name is shown on the
repo-root row, which is rarely the row the user is looking at. The toggle lives
in the context menu and command palette.

### Decision

- Remove the column, its header, its width bookkeeping, the `ToggleGitColumn`
  action, and the palette/context-menu entries. Keep the legacy `git_column`
  field in `Config` so saved settings remain compatible, but stop reading it.
- Show a small rounded letter badge immediately next to the name in both
  Details and Grid views: `M` amber (modified/added/renamed/deleted/conflict),
  `?` green (untracked), `!` dimmed (ignored).
- Parse ignored entries with `git status --porcelain=v2 --ignored=matching`
  (`! <path>` records); previously ignored files were invisible.
- Precompute directory badges once per `GitInfo` snapshot by walking each
  status path's ancestors up to the repo root, with priority
  `modified > untracked > ignored`. Folder rows therefore bubble up changes
  from any descendant without per-row scans.
- Do not add a new i18n key: the badge letters are symbolic and avoid touching
  all seven language tables.

### Verification

- Unit tests for ignored parsing and folder aggregation.
- `cargo check` / `cargo test` on both toolchains; confirm no stale column
  references remain.

## 2026-11-25 (follow-up 4) — Mesa/EGL warnings on WSL

### Context

Launching on WSL prints `libEGL warning: failed to get driver name for fd -1`,
`MESA-LOADER: failed to retrieve device information`, `MESA: error: ZINK: failed
to choose pdev` and `egl: failed to create dri2 screen`.

### Diagnosis

These come from Mesa while eframe/glutin creates the OpenGL context. WSLg
usually has no DRM render node (`/dev/dri/renderD*`), so Mesa's loader has no
device (`fd -1`), tries the Vulkan/Zink path and fails, then falls back to
software `llvmpipe`. They are environment warnings, not application errors —
the app still runs.

### Decision

- No code change. Do not set `LIBGL_ALWAYS_SOFTWARE` / `GALLIUM_DRIVER` from
  inside the process: that would force software rendering on real Linux
  desktops with a working DRI device, and `set_var` is unsafe in edition 2024.
- Launch with the override only when needed, e.g.
  `LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe cargo run`, or enable GPU
  passthrough for WSLg. Document this as a troubleshooting note.

## 2026-11-25 (follow-up 3) — Linux transition smoothness

### Context

Windows is now correct (no native strip, smooth DWM animation). On WSL the
buttons work but the maximize/minimize transition feels less smooth. On Linux
the actual window animation is owned by the X11/Wayland window manager
(WSLg/Weston often has little or none), so the app cannot force Explorer's
animation. What it *can* do is avoid making the stutter worse.

### Decision

- Keep routing the buttons through `ViewportCommand` on non-Windows.
- Record a short 260 ms transition window when a button is pressed. During it,
  request continuous repaints and defer optional background polling
  (image cache, subdirectory cache, peek scanner) so the UI thread stays free
  while the WM resizes the window. Core tab state and view rebuilding are not
  deferred, to avoid showing stale content.
- Do **not** fake the transition with `SetWindowSize` tweens: that re-lays out
  egui and rebuilds the GL swap chain every step, which is the flicker we
  deliberately avoided on Windows.

### Verification

- Linux/WSL: buttons still work; the transition should feel less janky.
- Windows: unchanged (the transition hook is a no-op there).
- Compile checks on both toolchains and the test suite.

## 2026-11-25 (follow-up 2) — Native caption strip returned

### Context

With `DWMNCRP_ENABLED`, Windows reported working minimize/maximize animation
but also drew a blue native title strip with an extra, non-functional set of
window buttons at the top right. This is the same regression seen earlier in
development.

### Cause

`DWMWA_NCRENDERING_POLICY = DWMNCRP_ENABLED` tells DWM to paint non-client
content into the frame extended by `DwmExtendFrameIntoClientArea(-1)`. The
`WM_NCCALCSIZE -> 0` handler removes the *standard* frame, but it does not stop
DWM from painting that extended NC area. The earlier assumption that the
enabled policy was required for animation was wrong: animation comes from the
window style bits (`WS_CAPTION` etc.), not from NC rendering.

### Decision (supersedes the `DWMNCRP_ENABLED` bullet above)

- Keep the animation-friendly style flags and `ShowWindow` transitions.
- Restore `DWMWA_NCRENDERING_POLICY = DWMNCRP_DISABLED` so DWM does not paint a
  caption or buttons into the extended frame. Acrylic still works because the
  extended frame itself is intact.
- Verify on Windows that the strip and native buttons are gone **and** that
  minimize/maximize still animate. If an OS build ties animation to NC
  rendering, prefer no strip over a decorative one and record the trade-off.

## 2026-11-25 (follow-up) — Title buttons on Linux/WSL

### Context

After the Windows animation change, the minimize and maximize buttons were
reported dead on WSL. They were not a regression: `App::minimize` and
`App::toggle_maximize` both started with `let Some(hwnd) = self.hwnd else {
return; }`, and `hwnd` is only populated on Windows. On Linux the buttons did
nothing at all.

### Decision

- Keep the Windows path exactly as chosen above (`ShowWindow` + invisible frame
  styles).
- On non-Windows, drive the buttons through `ViewportCommand::Minimized(true)`
  and `ViewportCommand::Maximized(!maximized)` instead. `winit` maps these to
  the X11/Wayland window-manager protocols.
- Do **not** try to reproduce Explorer's animation on Linux with client-side
  geometry tweens. The compositor/window manager owns window transitions there;
  faking them would fight the WM and reintroduce the flicker we avoided on
  Windows. Smoothness on Linux is whatever the user's WM provides (GNOME/KDE
  animate; tiling WMs may not).

### Verification

- Linux/WSL: buttons must minimize and maximize/restore; icon must flip between
  maximize and restore.
- Windows: unchanged animation behaviour must still hold.
- Compile checks on both toolchains plus the existing test suite.

## 2026-11-25 — Restore Windows minimize/maximize animations

### Context

The custom title bar lives on a borderless `eframe`/`winit` window
(`with_decorations(false)`). Minimize and maximize snap instantly instead of
playing Explorer's DWM transition. The old code already named the cause in a
comment: `system::strip_caption` removed `WS_CAPTION | WS_SYSMENU` on every
frame and `apply_backdrop` set `DWMWA_NCRENDERING_POLICY = DWMNCRP_DISABLED`.
DWM treats that as a fully custom surface and skips the minimize/maximize
animation. `shell::toggle_maximize` also used `WM_SYSCOMMAND` directly, which
bypasses the normal `ShowWindow` path.

### Options considered

1. **Draw the animation ourselves** (`SetWindowPos` frames / DWM cloak + layered
   alpha). Rejected: every geometry step re-lays out egui and re-creates the GL
   swap chain, producing the exact tearing/flicker the old comment warns about;
   layered alpha also fights the acrylic backdrop.
2. **Replace the custom title bar with the native one.** Rejected: it would
   undo the Explorer-style tabs, toolbar and window buttons that are the
   product's defining look.
3. **Keep the custom title bar but give DWM a frame it recognises.** Chosen.
   Win32 custom-frame guidance is explicit: `WS_CAPTION` enables the minimize
   animation, `WS_THICKFRAME`/`WS_SYSMENU`/`WS_MINIMIZEBOX`/`WS_MAXIMIZEBOX`
   enable resize, Aero Snap and restore. `WM_NCCALCSIZE -> 0` then removes the
   visible caption and system buttons while the extended frame keeps the
   acrylic backdrop and rounded corners.

### Decision

- Add `WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX |
  WS_MAXIMIZEBOX` to the window style and re-assert it every frame, because
  `winit` can restore its own flags. Rename `system::ensure_no_caption` to
  `system::ensure_animation_frame` to reflect the new job.
- Set `DWMWA_NCRENDERING_POLICY` to `DWMNCRP_ENABLED` instead of
  `DWMNCRP_DISABLED`; keep `DwmExtendFrameIntoClientArea(-1)` for the glass.
  **(Superseded by the 2026-11-25 follow-up 2 entry above — this drew the blue
  native caption strip.)**
- Keep `WM_NCCALCSIZE` returning 0, including the maximized work-area clamp,
  so no duplicate system title bar or button pair is drawn.
- Drive state changes with `ShowWindow(SW_MINIMIZE / SW_MAXIMIZE / SW_RESTORE)`
  in `shell::minimize_window` and `shell::toggle_maximize`.
- Keep sending `ViewportCommand::Minimized(true)` from `App::minimize` so egui's
  own viewport state and the save/park logic stay in sync.

### Consequences

- The window still looks borderless and custom-drawn; the native frame exists
  only as an invisible hit-test/animation substrate.
- Win+arrow snapping and taskbar restore should start working as a side effect.
- Behaviour on Windows 10 remains best-effort: unsupported DWM attributes are
  ignored, while the style flags and `ShowWindow` are available everywhere.

### Verification

- `cargo check --offline`, `cargo check --offline --features screenshot`,
  `cargo test --offline` on Linux (Windows-only code is compile-gated there).
- Windows native check via the Windows toolchain: `cargo check --offline` and
  `cargo check --offline --features screenshot` pass. This also caught two
  edition-2024 issues in Windows-only code that Linux could not see: a missing
  `mut` in `theme.rs` and unsafe operations inside `unsafe fn` bodies in
  `platform/shell.rs` / `platform/system.rs`; both were fixed.
- On Windows: minimize/restore and maximize/restore must animate, no second
  caption bar or button set may appear, acrylic and rounded corners must
  survive, and Win+arrow snapping must be checked by hand (not verifiable from
  this shell).
