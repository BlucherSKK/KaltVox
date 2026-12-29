# v0.0.2

Feature release of **KaltVox** adding playlist drag-and-drop reordering, an EasyTAG-style metadata editor, vector app icon with Linux system tray support, Ubuntu-based macOS cross-compilation in CI, and a faster library cache, cover pipeline, and spectrum.

## What's New

- **Drag-and-Drop Reordering in Playlists**: Drag a single track or a multi-selection (`Ctrl` / `Shift`) inside a playlist to reorder it. An amber drop indicator marks the insertion slot, the new order is persisted immediately to the `.m3u` file and the `redb` cache, and the active playback queue stays in sync.
- **Track Metadata Editor (EasyTAG-style)**: Added *«Редактировать метаданные»* to track context menus (in both Library and Playlists). Edit title, artist, album artist, album, year, track/total, disc/total, genre, composer, original artist, copyright, and comment; inspect audio format, bitrate, sample rate, channels, duration, and file size; replace or remove embedded cover art (`JPEG`, `PNG`, `GIF`, `BMP`, `TIFF`, `WebP` auto-converted to JPEG). Changes are written directly to the audio file via `lofty`, immediately updated in `redb` and the cover caches.
- **Vector Icon & Linux System Tray**: Added a transparent 5-layer vector icon (`assets/kaltvox.svg`), `.desktop` entry (`assets/kaltvox.desktop`), and Linux `StatusNotifierItem` system tray (`ksni` / `zbus`) with Show, Play/Pause, Previous, Next, and Quit actions.
- **README Logo & CI Improvements**: Added the main KaltVox logo to the English, German, and Russian READMEs. Switched macOS (`arm64` / `x86_64`) release builds to cross-compilation on `ubuntu-24.04` via `cargo-zigbuild` and `MacOSX15.5.sdk`.

## Performance

- **`redb` Library Cache**: Replaced the SQLite (`rusqlite`) cache with an embedded `redb` database (`library.redb`). Track records are compact binary blobs, and cover JPEGs are stored once by content hash, so an album shares a single image. A scan writes batches without fsync and checkpoints when the pass finishes. Tag reads use up to 8 threads. Cover extraction uses up to 6 threads and pulls the visible and playing tracks to the front of the queue.
- **Scroll-Friendly Covers**: Thumbnails are 256 px JPEGs. Identical embedded images are decoded once, and folder-art listings are cached per directory. The UI keeps an LRU of 512 cover payloads and 512 row textures, decodes and blurs row art on 2–4 background threads, and prefetches in the scroll direction. A visible row is promoted ahead of the prefetch queue.
- **`realfft` Spectrum**: Replaced the hand-rolled complex FFT with a 4096-point real FFT. Band edges are cached for the current sample rate, and a frame is skipped when the PCM ring has not moved.
- **Leaner Playback Build**: `rodio` no longer pulls `symphonia-all`; only the formats KaltVox plays are enabled, with `symphonia-simd`. Release builds use thin LTO, one codegen unit, stripped symbols, and `panic = abort`.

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
