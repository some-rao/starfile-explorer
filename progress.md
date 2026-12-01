# Progress

Living task board. Update it after every task: mark what actually landed, note
verification commands and their result, and move unfinished work to "Next".
Architectural choices go to [`decision.md`](decision.md).

## Release — v0.8.2 (2026-12-01)

- [x] Committed the update-notice and SmartScreen fixes.
- [x] Bumped the crate and Windows installer to `0.8.2`; added the `0.8.2`
      changelog and AppStream entries and updated the build examples.
- [x] Fast-forwarded `main` and pushed tag `v0.8.2`; the release workflow
      publishes the installer, portable exe, Linux builds, flatpak and
      `latest.json`.
- Note: the signing secrets are not configured, so this build is still
  unsigned and SmartScreen will keep warning on the installer.

| Command | Result |
|---|---|
| `cargo check --offline` (Linux) | pass |
| `cargo test --offline` (Linux) | pass — 66 lib tests, 1 ignored |
| Windows toolchain `cargo check --offline` | pass |

## Update notice + SmartScreen follow-up (2026-12-01)

- [x] Launch and window-reopen checks bypass the persisted hourly stamp, so a
      release published just after a check is seen on the next open.
- [x] The checker reports versions even when auto-update is off; enabling the
      option wakes the checker. Failed requests retry after 5 minutes.
- [x] `Found::Available` is a persistent overlay card with **Download** /
      **Later**, so a hidden-window check no longer expires unseen.
- [x] CI can sign the app, portable exe and installer from
      `WINDOWS_CERT_PFX_BASE64` + `WINDOWS_CERT_PASSWORD`; README/CONTRIBUTING
      document the unsigned SmartScreen path.
- [x] Added the three i18n keys to all eight tables and updated the update-flow
      docs.
- [ ] SmartScreen itself requires a trusted code-signing certificate and
      reputation; it cannot be removed from the code.

| Command | Result |
|---|---|
| `cargo check --offline` (Linux) | pass — only the 8 pre-existing `system.rs` warnings |
| `cargo test --offline` (Linux) | pass — 66 lib tests, 1 ignored |
| Windows toolchain `cargo check --offline` | pass |

## Release — v0.8.1 (2026-12-01)

- [x] Bumped the crate to `0.8.1` (`Cargo.toml`, `Cargo.lock`).
- [x] Installer default and build examples use `0.8.1`
      (`packaging/windows/starfile.iss`, `CONTRIBUTING.md`, `README.tr.md`).
- [x] Added the `0.8.1` changelog section and AppStream releases for `0.8.0`
      (was missing) and `0.8.1`.
- [x] Updated the crate version in `docs/dev/architecture.md`.
- [x] `main` fast-forwarded to the release commit and the stale `v0.8.1` tag
      (previously at `0020cbe`) force-moved to it; pushing the tag triggers the
      release workflow.

| Command | Result |
|---|---|
| `cargo check --offline` (Linux) | pass |

## Current task — caption flash and smart grouping (2026-12-01)

- [x] Native caption flash: `WM_NCCALCSIZE` returns 0 for `wParam == FALSE` as
      well, and `WM_NCPAINT`/`WM_NCACTIVATE` are suppressed. Title changes during
      folder navigation can no longer paint the classic caption/buttons.
- [x] Folders always sort before files, for every sort key and direction.
- [x] `GroupMode { None, Date, Smart }`; smart grouping is the default and
      splits a mixed list into **Klasörler** / **Dosyalar** sections.
- [x] Per-folder grouping choice via the **Grupla** menu; `Config.ungrouped`
      records explicit "off" while `Config.grouped` keeps legacy date buckets
      (Downloads default). Smart grouping works during search too.
- [x] Added the three new keys to all eight i18n tables.
- [x] Unit tests for folder-first ordering (all keys/directions) and the smart
      default.
- [x] Screenshot harness (Linux, mixed folder) confirms the **Folders** /
      **Files** sections render in Details view.
- [x] Updated `decision.md`, `docs/dev/low-level-design.md`,
      `docs/dev/architecture.md`, `docs/dev/workflows.md`.
- [ ] Manual Windows check: navigate from the sidebar and pane, confirm no
      caption strip; check smart/date/none grouping and collapse.
- [ ] `cargo clippy` unavailable in this image (component not installed).

| Command | Result |
|---|---|
| `cargo check --offline` (Linux) | pass — only the 8 pre-existing `system.rs` dead-code warnings |
| `cargo check --offline --features screenshot` (Linux) | pass |
| `cargo test --offline` (Linux) | pass — 66 lib tests, 1 ignored |
| Windows toolchain `cargo check --offline` | pass |

## Completed — Git dots, decimal sizes, selectable columns, logging (2026-12-01)

- [x] Git badges are colored dots (modified/added/renamed/conflict) drawn inline
      in Details and at the top-right of Grid tiles. Untracked (`?`) and ignored
      (`!`) files no longer get a badge.
- [x] `format_size` uses a decimal point and space (`12.7 MB`) while keeping
      1024-based units.
- [x] `ColumnPrefs` + `columns_scope` in `Config`; per-folder overrides in
      `FolderView.columns`. Name is always shown; Date/Type/Size toggle.
- [x] View dropdown gains a **Sütunlar** submenu with the three toggles and an
      "all folders / this folder only" scope pair. The scope works even when
      `remember_views` is off.
- [x] New `services/logging.rs`: rolling file log, `STARFILE_LOG` level,
      `STARFILE_LOG_FILE` override, panic integration, crate-root macros.
      Instrumented startup, actions, navigation, listing, search, Git, jobs,
      config, toasts and panics.
- [x] Added unit tests: size formatting, config defaults/legacy load,
      `FolderView` round-trip, tracked-only folder badges, log level parsing.
- [x] Updated `decision.md`, `docs/dev/low-level-design.md`,
      `docs/dev/architecture.md`.
- [ ] Manual desktop check: dot contrast, column menu, log contents.
- [ ] `cargo clippy` unavailable in this image (component not installed).

| Command | Result |
|---|---|
| `cargo check --offline` (Linux) | pass — only the 8 pre-existing `system.rs` dead-code warnings |
| `cargo check --offline --features screenshot` (Linux) | pass |
| `cargo test --offline` (Linux) | pass — 64 lib tests, 1 ignored |
| Windows toolchain `cargo check --offline` | pass |

## Completed — empty folders and WSL-aware breadcrumb (2026-11-28)

- [x] Empty folders now skip the table and show only `Bu klasör boş.` centred;
      no column headers, no action buttons.
- [x] `Entry.empty_dir` is probed during the background listing; empty folders
      use a muted blue-grey folder glyph in Details and Grid views.
- [x] Breadcrumb: WSL UNC roots render as `Linux (Distro)` (penguin badge),
      middle segments collapse into `…`, and the trailing chevron is gone.
- [x] Added unit tests for WSL parsing and empty-directory detection.
- [x] Updated `docs/dev/low-level-design.md`, `decision.md`.
- [ ] Manual desktop check: narrow window collapsing and icon contrast.

| Command | Result |
|---|---|
| `cargo check --offline` (Linux) | pass — only the 8 pre-existing `system.rs` dead-code warnings |
| `cargo check --offline --features screenshot` (Linux) | pass |
| `cargo test --offline` (Linux) | pass — 58 lib tests, 1 ignored |
| Windows toolchain `cargo check --offline` | pass |

Note: this WSL image's `cc` on `PATH` is a broken shim (`/home/jatin/bin/cc`);
tests link with `PATH=/usr/bin:/bin:$HOME/.cargo/bin:$PATH`.

## Completed — inline Git status badges (2026-11-25)

- [x] Removed the Git column, header, width budget, toggle action, context-menu
      item and palette command. `Config.git_column` is kept as a legacy field.
- [x] `git status` now includes `--ignored=matching`; `GitInfo` exposes per-file
      badges and precomputed folder badges with priority modified > untracked >
      ignored.
- [x] Rounded `M` / `?` / `!` badges drawn next to names in Details and Grid
      views.
- [x] Added unit tests for ignored parsing and folder aggregation.
- [x] Verified on both toolchains and updated docs (`architecture.md`,
      `low-level-design.md`, `features-plan.md`).

| Command | Result |
|---|---|
| `cargo check --offline` (Linux) | pass — 8 pre-existing `system.rs` dead-code warnings |
| `cargo test --offline` (Linux) | pass — 55 lib tests, 1 ignored |
| Windows toolchain `cargo check --offline` | pass |

## Completed — Mesa/EGL warnings on WSL (2026-11-25)

- [x] Diagnosed as Mesa GL-context probing in WSLg (no DRM render node), not an
      application error. Zink fails and Mesa falls back to llvmpipe.
- [x] Decided not to force software rendering from inside the app; documented
      the launch-time override and the alternative (GPU passthrough).
- [ ] User to confirm the app still renders correctly; warnings are expected
      without `/dev/dri` and can be silenced with the documented env vars.

| Command | Result |
|---|---|
| Rust code changes | none — environment-only issue |
| `cargo check --offline` / `cargo test --offline` | unchanged from previous task: pass |

## Completed — Linux transition smoothness (2026-11-25)

- [x] Confirmed Windows: strip gone, animation smooth (user verified).
- [x] Kept Linux buttons on `ViewportCommand`; WM owns the actual animation.
- [x] Added a 260 ms transition window: keep egui repainting and defer image,
      subdir and peek polling so the UI thread does not add jank.
- [x] Recorded the decision, including why no client-side size tween is used.
- [ ] WSL manual: confirm buttons still work and the transition feels better.

| Command | Result |
|---|---|
| `cargo check --offline` (Linux) | pass |
| `cargo test --offline` (Linux) | pass — 53 lib tests, 1 ignored |
| Windows toolchain `cargo check --offline` | pass |

## Completed — native caption strip on Windows (2026-11-25)

- [x] Identified the cause: `DWMNCRP_ENABLED` paints NC content into the
      extended frame, so a blue strip and dead native buttons appear even with
      `WM_NCCALCSIZE -> 0`.
- [x] Restored `DWMNCRP_DISABLED` while keeping the animation style flags and
      `ShowWindow` transitions; recorded the superseding decision.
- [ ] Windows manual: strip/buttons gone, animation still present, acrylic intact.
- [ ] Compile checks on both toolchains.

| Command | Result |
|---|---|
| `cargo check --offline` (Linux) | pass — 8 pre-existing `system.rs` dead-code warnings |
| Windows toolchain `cargo check --offline` | pass |

## Completed — Linux/WSL title buttons (2026-11-25)

- [x] Found the real cause: both handlers returned early because `hwnd` is
      `None` on Linux, so no viewport command was ever sent.
- [x] `App::minimize` and `App::toggle_maximize` now use
      `ViewportCommand::Minimized` / `Maximized` on non-Windows while keeping
      the Windows `ShowWindow` path unchanged.
- [x] Recorded the platform split (and why Linux animation is WM-owned) in
      `decision.md`.
- [ ] Verify on WSL: minimize, maximize, restore, double-click title bar.
- [ ] Verify Windows animation path still compiles and behaves as before.

### Verification log

| Command | Result |
|---|---|
| `cargo check --offline` (Linux) | pass — 8 pre-existing `system.rs` dead-code warnings |
| `cargo test --offline` (Linux) | pass — 53 lib tests, 1 ignored |
| Windows toolchain `cargo check --offline` | pass |
| WSL manual: buttons/double-click minimize + maximize/restore | pending — needs desktop check |

## Completed — smooth window transitions on Windows (2026-11-25)

- [x] Reproduced cause from the source: caption styles stripped every frame,
      `DWMNCRP_DISABLED`, `WM_SYSCOMMAND` used for state changes.
- [x] Recorded the chosen approach in `decision.md`.
- [x] Restored animation-friendly styles in `platform/system.rs` and switched
      the DWM rendering policy to `DWMNCRP_ENABLED` (later reverted — see the
      current task above).
- [x] Switched `platform/shell.rs` to `ShowWindow(SW_MINIMIZE / SW_MAXIMIZE /
      SW_RESTORE)`; kept the egui `Minimized(true)` viewport command in sync.
- [x] Renamed the per-frame style guard to `ensure_animation_frame` and updated
      its callers; refreshed the stale comments in `navigation.rs`, `window.rs`
      and `system.rs`.
- [x] Fixed edition-2024 fallout exposed only by the Windows check: missing
      `mut` in `ui/theme.rs` and explicit `unsafe {}` blocks inside the
      Windows-only `unsafe fn` bodies.
- [x] Updated `AGENTS.md` with the required decision/progress/docs working log,
      plus `docs/dev/architecture.md` and `docs/dev/low-level-design.md` with
      the new window behaviour and current directory layout.

### Verification log

| Command | Result |
|---|---|
| `cargo check --offline` (Linux) | pass — 8 pre-existing `system.rs` dead-code warnings |
| `cargo check --offline --features screenshot` (Linux) | pass |
| `cargo test --offline` (Linux) | pass — 53 lib tests, 1 ignored |
| `cargo check --offline` (Windows toolchain, via `/mnt/c/.../cargo.exe`) | pass |
| `cargo check --offline --features screenshot` (Windows toolchain) | pass |
| Windows manual: minimize/maximize animation, no duplicate caption, acrylic, snapping | **pending — needs a human at the Windows desktop** |

### Next

- Run the Windows build and visually confirm the animation, that no second
  caption/button set appears, that acrylic and rounded corners still render,
  and that Win+arrow snapping works. If DWM draws the native caption despite
  `WM_NCCALCSIZE -> 0`, fall back to `DWMWA_CAPTION_COLOR` matching the app's
  strip colour and record that in `decision.md`.

## Completed earlier — feature-oriented restructure

- `app.rs` split into `src/app/` (203-line root plus UI, lifecycle, commands,
  keys, navigation, palette and preview modules).
- Pure models/settings/locations moved to `src/models/`, `src/config/`,
  `src/utils/`.
- Services moved to `src/services/`, platform twins to `src/platform/`,
  self-contained features to `src/features/`. Crate-root re-exports preserve
  all old import paths.
- Edition 2024 / MSRV 1.85; 53 lib tests pass, 1 ignored.
- Windows target was later verified with the host's Windows Cargo (see above);
  only visual/manual Windows checks remain pending.
