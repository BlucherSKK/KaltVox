# v0.1.3

Settings for accent color and Discord Rich Presence, playlist-cover blur in the Neo style, theme-controlled window corners, and Linux playback that stays on the shared sound server.

## What's New

- **Accent color**: Both interfaces add a swatch picker in Settings. Presets are green, orange, blue, purple, rose, cyan, and gold. The choice is stored in `config.xml` as `accentColor`.
- **Discord Rich Presence**: A Settings checkbox shows the current track in Discord or Vesktop. Paste the Application ID of your own Discord application (17–20 digits from the developer portal). With an empty ID the checkbox does not connect. While a track is playing the status is Listening, with the title, artist, and album. Pause keeps the activity and stops the elapsed clock. Stop, turning the checkbox off, or quitting clears it.
- **Neo playlist covers**: Covers in the Neo sidebar, playlist grid, and playlist header use the same thumbnail blur setting as track covers.
- **Window chrome from the theme**: A UI bundle can declare `@kv.window radius:12px; border:1px solid #4a4a4a`. KaltVox reads that line, publishes `--kv-window-radius`, `--kv-window-border-width`, and `--kv-window-border-color`, and on Linux asks the native window for transparent corners when the radius is above zero. Classic and Neo window sizes are saved separately. `./run.sh --neo` builds and launches the Neo bundle.

## Fixes

- **Shared Linux audio**: Playback opens the PipeWire or PulseAudio device instead of the ALSA `default` or `hw:` device. Opening the hardware device directly can take a USB interface exclusively and silence every other application.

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
