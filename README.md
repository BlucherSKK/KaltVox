**English** | [Deutsch](README.de.md) | [Русский](README.ru.md)

<p align="center">
  <img src="KaltVox-main-logo.jpeg" alt="KaltVox Music Player" width="320" />
</p>

# KaltVox

**KaltVox** is a fast, local, industrial-styled desktop music player written in Rust with `eframe`/`egui`, `rodio`, `lofty`, and SQLite.

## Features

- **Local library & fast startup**: Scans your music directory (`mp3`, `flac`, `ogg`, `opus`, `wav`, `m4a`, `aac`, `aiff`, `wv`), caches metadata and thumbnails in SQLite (WAL mode), and updates incrementally in the background.
- **Playlists (`.m3u`)**: Create, edit, and delete `.m3u` playlists in your music folder root. Includes `Ctrl`/`Shift` multi-selection and context menus for playlist management and confirmation dialogs.
- **32-band real-FFT spectrum visualizer**: Smoothed at monitor refresh rate from a lock-free PCM ring buffer using a 4096-point Hann-windowed real FFT (`32 Hz`–`16 kHz`) with frequency labels and hover tooltips.
- **Cover art pipeline**: Supports embedded tags and folder cover files (`JPEG`, `PNG`, `GIF`, `BMP`, `TIFF`, `WebP`), square Now Playing view, Catmull-Rom downsampling, and configurable thumbnail size and blur (default blur: **`0.5 px`**).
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
```

## Building from Source

System dependencies on Linux (Debian/Ubuntu):

```bash
sudo apt-get install libasound2-dev pkg-config
```

Build and run:

```bash
cargo build --release --locked
cargo run --release
```

### Development Cargo Features

- `testui` — reads local `example/config.xml` and `example/library.db` instead of your user config directory.
- `test_donat_scan` — displays the scanning ASCII torus animation with simulated progress.
- `test_donat_read_cache` — displays the cache-reading ASCII torus animation with an indeterminate progress bar.

```bash
cargo run --features "testui test_donat_scan"
```

## Configuration

- **Unix (Linux / macOS)**: `~/.config/kaltvox/config.xml` (database: `~/.config/kaltvox/library.db`)
- **Windows**: `%APPDATA%\kaltvox\config.xml` (database: `%APPDATA%\kaltvox\library.db`)

Default thumbnail blur on fresh install is `0.5 px` (`<thumbBlur>0.5</thumbBlur>`). Defaults live in `src/default_config.xml`.

## CI Workflows (Manual Dispatch Only)

Both GitHub Actions workflows run **only** via `workflow_dispatch`:

1. **`Release` (`.github/workflows/release.yml`)**
   - Reads the version from `RELESE.md` and creates/pushes tag `v<version>`.
   - Builds binaries for all 8 targets (`linux-{x86_64,aarch64}-{gnu,musl}`, `windows-{x86_64,aarch64}`, `macos-{arm64,x86_64}`).
   - Publishes the GitHub Release with release notes from `RELESE.md` and `SHA256SUMS.txt`.
   - Generates `PKGBUILD` + `.SRCINFO` and pushes updates to AUR (`kaltvox-bin` and `kaltvox`).
   - Required repository secrets for AUR publishing:
     - `AUR_SSH_PRIVATE_KEY`
     - `AUR_USERNAME`
     - `AUR_EMAIL`
2. **`Nightly QA` (`.github/workflows/qa-nightly.yml`)**
   - Runs `cargo-llvm-cov`, `cargo-fuzz` (`fuzz_config`, `fuzz_m3u`, `fuzz_spectrum`), `ASan/LSan`, `cargo-mutants`, and `Miri`.
   - Aggregates all results into a single self-contained HTML artifact (`qa-report.html`).

## License

Copyright (C) 2026 **BlucherSKK** (`rus.bondarenko2007@gmail.com`).

Licensed under the **GNU General Public License v3.0 or later** — see [LICENSE](LICENSE).
