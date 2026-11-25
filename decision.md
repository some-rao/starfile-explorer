# Decision log

Short architectural decisions that are easy to lose in chat. Keep the newest
entry at the top; once a decision is superseded, mark it as such rather than
rewriting history.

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
