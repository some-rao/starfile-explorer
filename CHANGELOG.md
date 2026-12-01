# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.8.2] - 2026-12-01

### Fixed

- Update checks now run on launch and whenever the window is reopened, even if
  the persisted hourly timestamp is recent. A check made just before a release
  no longer delays the notice by an hour.
- New versions are reported even when automatic installation is off; enabling
  it wakes the checker immediately. A failed request retries after five
  minutes instead of waiting an hour.
- The update notice is a persistent card with **Download** and **Later**
  buttons instead of a four-second toast, so a check that finishes while the
  window is hidden is still visible on reopen.

### Changed

- The release workflow can Authenticode-sign the application, the portable exe
  and the installer when `WINDOWS_CERT_PFX_BASE64` / `WINDOWS_CERT_PASSWORD`
  are configured. Unsigned builds still trigger SmartScreen; README documents
  the bypass.

[0.8.2]: https://github.com/some-rao/starfile-explorer/releases/tag/v0.8.2

## [0.8.1] - 2026-12-01

### Added

- Smart grouping: a mixed folder shows a **Folders** section and then a
  **Files** section. The toolbar **Group by** menu switches each folder
  between Smart, Date modified, and None.
- Selectable Details columns (Date modified / Type / Size), applied either to
  all folders or only to the current folder.
- Colored Git status dots for tracked files in Details and Grid views.
- Rolling application log at `<config>/starfile.log` (4 MiB rotation),
  controlled by `STARFILE_LOG` and `STARFILE_LOG_FILE`.
- Empty-folder state and WSL breadcrumbs shown as `Linux (Distro)`.

### Changed

- Split the code into `app/`, `models/`, `config/`, `services/`, `platform/`
  and `features/` modules, and moved to Rust edition 2024.
- Folders sort before files for every sort key and direction.
- File sizes use decimal notation (`12.7 MB`).

### Fixed

- A classic Windows 7-style caption strip no longer flashes while navigating
  between folders.
- Native minimize/maximize animations work without a native caption or a
  duplicate set of window buttons; Linux title buttons are fixed too.
- "Show more options" falls back to the in-app menu when the native shell menu
  does not appear; Gallery and clipboard shortcuts behave consistently.
- Translucent surfaces let the custom wallpaper show through.

[0.8.1]: https://github.com/some-rao/starfile-explorer/releases/tag/v0.8.1

## [0.8.0] - 2026-11-02

### Rebranding from Swift Explorer

**Changed**
- Project renamed from "Swift Explorer" to "StarFile Explorer"
- Application ID: `io.github.some_rao.StarFile`
- New branding: blue folder icon with white star
- Updated installer with proper App ID GUID
- Binary name: `StarFile.exe` / `starfile`
- Installer output: `StarFile-Setup.exe`

### Added

- Command palette (Ctrl+Shift+P): search files, run commands, jump to paths
- Split view (Ctrl+Shift+S): browse two folders side by side
- Batch rename with patterns (`{name}`, `{n}`, `{date}`)
- Zip archive support: extract and create from context menu
- Multiple color themes: Catppuccin, Gruvbox, Everforest, Nord, Dracula, Tokyo Night, Rosé Pine, Solarized

### Fixed

- Linux build compatibility with Rust 1.82+
- Window management stub functions for Linux platform
- Icon size compliance for Flatpak (512x512)

### Security

- In-app update verification via SHA-256 checksum

[0.8.0]: https://github.com/some-rao/starfile-explorer/releases/tag/v0.8.0

---

## Previous Versions (from Swift Explorer)

Versions prior to 0.8.0 were released as part of the Swift Explorer project. See the [original changelog](https://github.com/misutesu-desu/swift-explorer/blob/main/CHANGELOG.md) for details.