# v0.1.2

Republish of the 0.1.1 player plus the optional **Neo** interface style. The 0.1.1 GitHub tag was removed after the release failed to publish `kaltvox-style-neo`, while `kaltvox` and `kaltvox-bin` were already updated on the AUR. This version moves the tag forward so all three packages publish together.

## What's New

- **Neo UI style**: Alternative dark interface in `ui-neo/`, bundled with `./scripts/build-ui.sh --neo`. It does not replace the default industrial UI inside the player binary.
- **AUR package `kaltvox-style-neo`**: Installs the Neo bundle to `~/.config/kaltvox/ui.js`. `kaltvox-style-neo --restore` puts the previous UI back. Updating `kaltvox` or `kaltvox-bin` does not overwrite an installed style. The package depends on `kaltvox`, which both `kaltvox` and `kaltvox-bin` provide.

## Fixes

- **Linux release builds**: GNU and musl jobs now install GTK, WebKitGTK 4.1, and glib development files. The 0.1.1 `aarch64` build stopped because `glib-2.0.pc` was missing.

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
- Optional Neo UI style: `kaltvox-style-neo`

## License

Licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`).
Copyright (C) 2026 BlucherSKK (`rus.bondarenko2007@gmail.com`).
