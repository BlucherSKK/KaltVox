# v0.1.4

Discord Rich Presence uses a built-in application and shows the current track cover instead of the application icon.

## What's New

- **Discord Rich Presence**: The Settings checkbox is enough. KaltVox no longer asks for an Application ID; `1587790769245257742` is built in. An empty or saved `discordClientId` in `config.xml` is ignored and dropped on the next save. While a track is playing the status is Listening, with the title, artist, and album. Pause keeps the activity and stops the elapsed clock. Stop, turning the checkbox off, or quitting clears it.
- **Track cover in the activity**: The large image is the current track cover, cropped square and scaled to 512×512. Discord can only load a public image, so KaltVox uploads that JPEG to catbox.moe once per cover and puts the returned URL in the activity. A track with no cover keeps the application icon. Vesktop or the Discord desktop client must be running, and the machine needs a network connection for the upload.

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
