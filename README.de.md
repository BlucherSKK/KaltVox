[English](README.md) | **Deutsch** | [Русский](README.ru.md)

<p align="center">
  <img src="KaltVox-main-logo.jpeg" alt="KaltVox Music Player" width="320" />
</p>

# KaltVox

**KaltVox** ist ein schneller, lokaler Desktop-Musikplayer im industriellen Stil, entwickelt in Rust mit `eframe`/`egui`, `rodio`, `lofty` und SQLite.

## Funktionen

- **Lokale Bibliothek & schneller Start**: Durchsucht deinen Musikordner (`mp3`, `flac`, `ogg`, `opus`, `wav`, `m4a`, `aac`, `aiff`, `wv`), speichert Metadaten und Vorschaubilder in SQLite (WAL-Modus) und gleicht Änderungen inkrementell im Hintergrund ab.
- **Playlists (`.m3u`)**: Erstelle, bearbeite und lösche `.m3u`-Playlists direkt im Hauptverzeichnis deiner Musiksammlung. Unterstützt Mehrfachauswahl (`Strg`/`Umschalt`) sowie Kontextmenüs mit Bestätigungsdialogen.
- **32-Band Real-FFT-Spektrum-Visualisierer**: Mit der Bildwiederholrate des Monitors geglättet, gespeist aus einem lock-free PCM-Ringpuffer mit 4096-Punkt-Hann-FFT (`32 Hz`–`16 kHz`), Frequenzbeschriftung und Hover-Tooltips.
- **Cover-Pipeline**: Unterstützt eingebettete Tags und Ordner-Cover (`JPEG`, `PNG`, `GIF`, `BMP`, `TIFF`, `WebP`), quadratische „Now Playing“-Ansicht, Catmull-Rom-Skalierung sowie einstellbare Thumbnail-Größe und Unschärfe (Standard: **`0.5 px`**).
- **XML-basiertes Layout & Theme**: Positionen, Größen, Rahmen, Farben und Sitzungs-Standardwerte lassen sich vollständig über XML anpassen.
- **Einstellungs-Overlay**: Zentriertes Einstellungsfenster (50 % × 50 %) mit transaktionalem `Save` / `Cancel`, `Delete DB` und flüssigem Scrollen.
- **App-Icon & Linux-Systemtray**: Eingebettetes Vektor-Icon (`assets/kaltvox.svg`) für Programmfenster, Desktop-Datei (`assets/kaltvox.desktop`) und Linux-Tray (`StatusNotifierItem`) mit Aktionen für Anzeigen / Play-Pause / Zurück / Weiter / Beenden.

## Unterstützte Plattformen & Installation

Fertige Binärdateien findest du unter [GitHub Releases](https://github.com/BlucherSKK/KaltVox/releases):

- **Linux**: `x86_64` (`gnu`, `musl`), `aarch64` (`gnu`, `musl`)
- **Windows**: `x86_64`, `aarch64` (Windows 11 auf ARM / Snapdragon X1)
- **macOS**: `arm64` (Apple Silicon M-Serie), `x86_64` (Intel)

### Arch Linux (AUR)

```bash
# Vorkompilierte Binärdatei
paru -S kaltvox-bin
# oder yay -S kaltvox-bin

# Aus dem Quellcode kompilieren
paru -S kaltvox
# oder yay -S kaltvox
```

## Aus dem Quellcode bauen

Systemabhängigkeiten unter Linux (Debian/Ubuntu):

```bash
sudo apt-get install libasound2-dev pkg-config
```

Kompilieren und starten:

```bash
cargo build --release --locked
cargo run --release
```

### Entwicklungs-Features (Cargo)

- `testui` — nutzt lokale Dateien `example/config.xml` und `example/library.db` statt des Benutzerverzeichnisses.
- `test_donat_scan` — zeigt die Scan-Animation (ASCII-Torus) mit simuliertem Fortschritt.
- `test_donat_read_cache` — zeigt die Cache-Lese-Animation mit unbestimmtem Fortschrittsbalken.

```bash
cargo run --features "testui test_donat_scan"
```

## Konfiguration

- **Unix (Linux / macOS)**: `~/.config/kaltvox/config.xml` (Datenbank: `~/.config/kaltvox/library.db`)
- **Windows**: `%APPDATA%\kaltvox\config.xml` (Datenbank: `%APPDATA%\kaltvox\library.db`)

Die Standard-Unschärfe für Miniaturansichten bei der Erstinstallation beträgt `0.5 px` (`<thumbBlur>0.5</thumbBlur>`). Die Standardvorlage liegt in `src/default_config.xml`.

## CI-Workflows (nur manueller Start)

Beide GitHub-Actions-Workflows werden **ausschließlich** über `workflow_dispatch` gestartet:

1. **`Release` (`.github/workflows/release.yml`)**
   - Liest die Version aus `RELESE.md` und erstellt/pusht den Tag `v<version>`.
   - Baut Binärdateien für alle 8 Targets (`linux-{x86_64,aarch64}-{gnu,musl}`, `windows-{x86_64,aarch64}`, `macos-{arm64,x86_64}`).
   - Veröffentlicht das GitHub-Release mit den Hinweisen aus `RELESE.md` und `SHA256SUMS.txt`.
   - Erzeugt `PKGBUILD` + `.SRCINFO` und pusht Updates ins AUR (`kaltvox-bin` und `kaltvox`).
   - Erforderliche Repository-Secrets für das AUR:
     - `AUR_SSH_PRIVATE_KEY`
     - `AUR_USERNAME`
     - `AUR_EMAIL`
2. **`Nightly QA` (`.github/workflows/qa-nightly.yml`)**
   - Führt `cargo-llvm-cov`, `cargo-fuzz` (`fuzz_config`, `fuzz_m3u`, `fuzz_spectrum`), `ASan/LSan`, `cargo-mutants` und `Miri` aus.
   - Fasst alle Ergebnisse in einer einzigen eigenständigen HTML-Datei (`qa-report.html`) zusammen.

## Lizenz

Copyright (C) 2026 **BlucherSKK** (`rus.bondarenko2007@gmail.com`).

Lizenziert unter der **GNU General Public License v3.0 or later** — siehe [LICENSE](LICENSE).
