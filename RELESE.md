# v0.1.6

Neo opens while the library cache is still loading. The window shows the Neo background and the spinning donut, then that layer fades out and the interface appears.

## What's New

- **Neo startup**: The window used to stay hidden until the cache read finished, so the library appeared already filled in. Neo now opens at once with the black canvas, the accent glow, and the donut. There is no top bar, sidebar, or track list yet. When the cache is applied, that layer fades to transparent in about half a second and the interface shows through. A folder scan that is still running after the cache keeps the existing scan screen inside the interface.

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
