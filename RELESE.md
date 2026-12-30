# v0.1.5

Discord activity covers load again. The image host from 0.1.4 answered `HEAD` with an empty file, so Discord drew a question mark.

## What's New

- **Track cover in the activity**: The large image is still the current track cover, cropped square and scaled to 512×512. Discord fetches that file itself. KaltVox now uploads the JPEG to envs.sh, which returns a real `Content-Length` and `image/jpeg`. catbox.moe stays as a fallback: its `HEAD` response reports `Content-Length: 0`, and Discord then stores an empty asset and shows a question mark. A track with no cover keeps the application icon. Vesktop or the Discord desktop client must be running, and the machine needs a network connection for the upload.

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
