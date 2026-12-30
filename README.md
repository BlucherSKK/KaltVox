**English** | [Deutsch](README.de.md) | [Русский](README.ru.md)

<p align="center">
  <img src="KaltVox-main-logo.jpeg" alt="KaltVox Music Player" width="320" />
</p>

# KaltVox

**KaltVox** is a fast, local, industrial-styled desktop music player built with **Rust**, **Tauri v2**, a modular **TypeScript UI** bundled via **esbuild** into a single minified `ui.js`, `rodio`, `lofty`, and `redb`.

## Features

- **Local library & fast startup**: Scans your music directory (`mp3`, `flac`, `ogg`, `opus`, `wav`, `m4a`, `aac`, `aiff`, `wv`) and caches metadata in an embedded `redb` database. Cover JPEGs are stored once by content hash. A rescan updates only changed files in the background: tag reads use up to 8 threads, cover extraction uses up to 6, and the visible or playing tracks go first.
- **Playlists (`.m3u`)**: Create, edit, and delete `.m3u` playlists in your music folder root. Drag a track or a `Ctrl`/`Shift` selection to reorder it. The new order is written to the `.m3u` and the cache, and the playing queue stays in sync. Context menus and confirmation dialogs cover the rest of playlist management.
- **Track metadata editor**: *«Редактировать метаданные»* in the Library and Playlist context menus edits title, artist, album artist, album, year, track and disc numbers, genre, composer, original artist, copyright, and comment. The dialog also shows format, bitrate, sample rate, channels, duration, and file size. Cover art can be replaced or removed. Writes go to the audio file through `lofty` and refresh the cache immediately.
- **32-band spectrum visualizer**: Smoothed at the monitor refresh rate from a lock-free PCM ring buffer. A 4096-point Hann-windowed real FFT (`realfft`, `32 Hz`–`16 kHz`) supplies the bands, with frequency labels and hover tooltips. Band edges are cached for the current sample rate, and a frame is skipped when the audio has not moved.
- **Cover art**: Embedded pictures and folder images (`JPEG`, `PNG`, `GIF`, `BMP`, `TIFF`, `WebP`), including `Scans`, `Artwork`, and `Covers` subfolders. Broken ID3 frames and FLAC files with a stray `ID3` byte sequence still yield their pictures. Row thumbnails are 256 px JPEGs, decoded and blurred off the UI thread, with prefetch in the scroll direction. The Now Playing view is square. Thumbnail size and blur are configurable (default blur: **`0.5 px`**).
- **XML-driven layout & theming**: Customize panel anchors, sizes, borders, colors, and session defaults via XML.
- **Settings overlay**: Centered half-window settings dialog with transactional `Save` / `Cancel`, `Delete DB`, and smooth scrolling.
- **App icon & Linux system tray**: Embedded vector icon (`assets/kaltvox.svg`) used for the application window, desktop entry (`assets/kaltvox.desktop`), and Linux `StatusNotifierItem` tray with Show / Play-Pause / Previous / Next / Quit actions.

## Supported Platforms & Installation

Pre-built binaries are published on [GitHub Releases](https://github.com/BlucherSKK/KaltVox/releases):

- **Linux**: `x86_64` (`gnu`, `musl`), `aarch64` (`gnu`, `musl`)
- **Windows**: `x86_64`, `aarch64` (Windows 11 on ARM / Snapdragon X1)
- **macOS**: `arm64` (Apple Silicon M-series), `x86_64` (Intel)

### Arch Linux (AUR)

```bash
# Pre-built binary
paru -S kaltvox-bin
# or yay -S kaltvox-bin

# Build from source
paru -S kaltvox
# or yay -S kaltvox

# Optional dark Spotify-inspired UI style (replaces ~/.config/kaltvox/ui.js)
paru -S kaltvox-style-neo
```

## Building from Source

System dependencies on Linux (Debian/Ubuntu):

```bash
sudo apt-get install libasound2-dev libwebkit2gtk-4.1-dev libgtk-3-dev pkg-config esbuild
```

Build the minified UI bundle (`ui/dist/ui.js`) and run:

```bash
./scripts/build-ui.sh        # add --check to run tsc type-checking first
cargo build --release --locked
cargo run --release
```

For local UI development, `./run.sh` automatically compiles the modular TypeScript frontend in `ui/src/` with `esbuild` into a single minified `ui/dist/ui.js` and launches KaltVox with `--features testui` (merging any extra `--features` flags you pass):

```bash
./run.sh
./run.sh --neo
./run.sh --features test_donat_scan
```

### Development Cargo Features

- `testui` — loads local `example/config.xml`, `example/library.redb`, and `ui/dist/ui.js` directly from disk instead of your user config directory.
- `test_donat_scan` — displays the scanning ASCII torus animation with simulated progress.
- `test_donat_read_cache` — displays the cache-reading ASCII torus animation with an indeterminate progress bar.

```bash
./run.sh --features test_donat_scan
```

## Configuration & Custom UI Bundle

- **Unix (Linux / macOS)**: `~/.config/kaltvox/config.xml`, `~/.config/kaltvox/ui.js`, `~/.config/kaltvox/library.redb`
- **Windows**: `%APPDATA%\kaltvox\config.xml`, `%APPDATA%\kaltvox\ui.js`, `%APPDATA%\kaltvox\library.redb`

On client builds, the minified `ui.js` bundle sits right next to `config.xml` and `library.redb` and is loaded from disk at runtime. If `ui.js` is missing on first run, KaltVox automatically writes the embedded default bundle there (delete `ui.js` to regenerate the default). The TypeScript sources are split into focused modules under `ui/src/` (`api.ts`, `state.ts`, `layout.ts`, `styles.ts`, `components/*.ts`).

An alternative dark, Spotify-inspired local UI style lives in `ui-neo/` (built with `./scripts/build-ui.sh --neo` and launched via `./run.sh --neo`). On Arch Linux, `kaltvox-style-neo` installs it into `~/.config/kaltvox/ui.js` (with `kaltvox-style-neo --restore` to revert).

Default thumbnail blur on fresh install is `0.5 px` (`<thumbBlur>0.5</thumbBlur>`). Defaults live in `src/default_config.xml`.

## CI Workflows (Manual Dispatch Only)

Both GitHub Actions workflows run **only** via `workflow_dispatch`:

1. **`Release` (`.github/workflows/release.yml`)**
   - Reads the version from `RELESE.md` and creates/pushes tag `v<version>`.
   - Builds binaries for all 8 targets (`linux-{x86_64,aarch64}-{gnu,musl}`, `windows-{x86_64,aarch64}`, `macos-{arm64,x86_64}`). macOS `arm64` and `x86_64` are cross-compiled on `ubuntu-24.04` with `cargo-zigbuild` and `MacOSX15.5.sdk`. Linux and Windows builds do not use Zig.
   - Publishes the GitHub Release with release notes from `RELESE.md` and `SHA256SUMS.txt`.
   - Generates `PKGBUILD` + `.SRCINFO` and pushes updates to AUR (`kaltvox-bin` and `kaltvox`).
   - Required repository secrets for AUR publishing:
     - `AUR_SSH_PRIVATE_KEY`
     - `AUR_USERNAME`
     - `AUR_EMAIL`
2. **`Nightly QA` (`.github/workflows/qa-nightly.yml`)**
   - Runs **TypeScript UI QA** (`tsc --noEmit`, minified `esbuild` bundle + `node --check`, `node --test` via `./scripts/test-ui.sh`), `cargo-llvm-cov`, `cargo-fuzz` (`fuzz_config`, `fuzz_m3u`, `fuzz_spectrum`), `ASan/LSan`, `cargo-mutants` (core Rust modules), and `Miri`.
   - Aggregates all results into a single self-contained HTML artifact (`qa-report.html`).

## License

Copyright (C) 2026 **BlucherSKK** (`rus.bondarenko2007@gmail.com`).

Licensed under the **GNU General Public License v3.0 or later** — see [LICENSE](LICENSE).
