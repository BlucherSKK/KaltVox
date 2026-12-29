# v0.0.1

First public release of **KaltVox** — a fast, local, industrial-styled desktop music player built with Rust and `eframe`/`egui`.

## Highlights

- **Local Music Library & SQLite Cache**: Scans your chosen folder for audio files (`mp3`, `flac`, `ogg`, `opus`, `wav`, `m4a`, `aac`, `aiff`, `wv`), caches metadata and thumbnails in SQLite with WAL mode, and applies incremental diffs in the background.
- **Playlists (`.m3u`)**: Create, edit, and delete `.m3u` playlists directly in the music folder root. Supports multi-selection (`Ctrl` / `Shift`) and context menus for adding/removing tracks and deleting playlists with confirmation.
- **32-Band Real-FFT Spectrum Visualizer**: Monitor-refresh-rate smoothed visualizer backed by a lock-free PCM ring buffer and 4096-point Hann-windowed real FFT with frequency labels (`32 Hz`–`16 kHz`) and hover tooltips.
- **Cover Art & Thumbnail Pipeline**: Embedded and folder cover art (`JPEG`, `PNG`, `GIF`, `BMP`, `TIFF`, `WebP`) with square Now Playing view, Catmull-Rom downsampling, and configurable thumbnail size and blur (default blur: `0.5 px`).
- **XML-Driven Layout**: Customize panel geometry, colors, borders, padding, and session defaults via XML (`~/.config/kaltvox/config.xml` on Unix or `%APPDATA%\kaltvox\config.xml` on Windows).
- **Settings Overlay**: Centered half-window settings overlay with transactional `Save` / `Cancel`, `Delete DB`, and smooth scrolling.
- **Scan Animation**: Centered, aspect-corrected ASCII torus loading screen with bottom-anchored progress bar.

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

## License

Licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`).
Copyright (C) 2026 BlucherSKK (`rus.bondarenko2007@gmail.com`).
