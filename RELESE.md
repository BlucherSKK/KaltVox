# v0.1.1

Major UI release of **KaltVox** migrating the desktop interface from `eframe`/`egui` to **Tauri v2** with a modular **TypeScript** frontend bundled via **esbuild**, adding **48-language Rust-side localization**, instant placeholder startup with a spinning ASCII torus, album cover loading fixes, and an updated Nightly QA pipeline.

## What's New

- **Tauri v2 & Modular TypeScript UI**: Replaced `eframe`/`egui` with a Tauri v2 desktop shell and a modular TypeScript UI under `ui/src/`. The frontend is bundled via `esbuild` into a single minified `ui.js` placed next to `config.xml` on client installs (or loaded directly from `ui/dist/ui.js` with `--features testui`). Added `./scripts/build-ui.sh` and updated `./run.sh` to build the UI and launch with `testui`.
- **48-Language Rust Localization (`i18n`)**: Added per-language translation modules under `src/i18n/<code>/mod.rs` exposing `(&str, &str)` tuple arrays for 48 major Arch Linux languages. The active language is detected automatically from `LC_ALL`, `LC_MESSAGES`, `LANG`, and `LANGUAGE`, and can be overridden in Settings via a custom industrial-styled dropdown persisted in `config.xml`. Localizes the UI, system tray menu, native dialogs, and backend status messages; replaces the empty-artist fallback label with localized *Unknown* / *«Неизвестен»*.
- **Instant Startup UI (No Monotone Flash)**: Deferred audio sink initialization and moved `redb` cache bootstrapping off the startup path. Initial config is injected into the webview and the window stays hidden until the first full UI frame with the spinning ASCII torus is painted.

## Fixes & QA

- **Missing Album Covers Fixed**: Added album-subfolder sibling-cover fallback in `CoverCache`, bumped `TAG_PARSER_VERSION` to `3`, pooled `/cover` protocol requests with `spawn_blocking`, and fixed frontend image loading races.
- **Nightly QA Updated for New Stack**: Added zero-dependency TypeScript UI tests (`./scripts/test-ui.sh`), Rust `i18n` completeness/placeholder/locale tests, updated `.github/workflows/qa-nightly.yml`, expanded `scripts/lsan.supp`, and refreshed `scripts/generate_qa_report.py` for Tauri v2, TypeScript/`esbuild`, and `redb`.

## Supported Platforms

Pre-built binaries attached to this release:

- Linux `x86_64` (`gnu` and `musl`)
- Linux `aarch64` (`gnu` and `musl` — e.g. Snapdragon X1 / ARM64 laptops)
- Windows `x86_64` and `aarch64` (Windows 11 on ARM / Snapdragon X1)
- macOS `arm64` (Apple Silicon M-series) and `x86_64` (Intel)

Checksums for every archive are provided in `SHA256SUMS.txt`.

## Arch Linux (AUR)

- Pre-built binary package: `kaltvox-bin`
- Build from source package: `kaltvox`
- Optional Neo UI style: `kaltvox-style-neo` (installs `~/.config/kaltvox/ui.js`; `kaltvox-style-neo --restore` brings back the default UI)

## License

Licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`).
Copyright (C) 2026 BlucherSKK (`rus.bondarenko2007@gmail.com`).
