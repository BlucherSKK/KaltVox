[English](README.md) | **Deutsch** | [Русский](README.ru.md)

<p align="center">
  <img src="KaltVox-main-logo.jpeg" alt="KaltVox Music Player" width="320" />
</p>

# KaltVox

**KaltVox** ist ein schneller, lokaler Desktop-Musikplayer im industriellen Stil, entwickelt in **Rust** mit **Tauri v2**, einem modularen **TypeScript-UI** (per **esbuild** in eine einzelne minifizierte `ui.js` gebündelt), `rodio`, `lofty` und `redb`.

## Funktionen

- **Lokale Bibliothek & schneller Start**: Durchsucht deinen Musikordner (`mp3`, `flac`, `ogg`, `opus`, `wav`, `m4a`, `aac`, `aiff`, `wv`) und speichert Metadaten in einer eingebetteten `redb`-Datenbank. Cover-JPEGs werden einmal pro Inhalts-Hash abgelegt. Ein erneuter Scan aktualisiert nur geänderte Dateien im Hintergrund: Tags lesen bis zu 8 Threads, Cover bis zu 6, sichtbare und laufende Titel kommen zuerst.
- **Playlists (`.m3u`)**: Erstelle, bearbeite und lösche `.m3u`-Playlists direkt im Hauptverzeichnis deiner Musiksammlung. Ziehe einen Titel oder eine `Strg`/`Umschalt`-Auswahl, um die Reihenfolge zu ändern. Die neue Ordnung landet sofort in der `.m3u` und im Cache, die Wiedergabeliste bleibt synchron. Den Rest erledigen Kontextmenüs und Bestätigungsdialoge.
- **Metadaten-Editor**: *«Редактировать метаданные»* im Kontextmenü von Bibliothek und Playlist bearbeitet Titel, Interpret, Album-Interpret, Album, Jahr, Titel- und Disc-Nummern, Genre, Komponist, Originalinterpret, Copyright und Kommentar. Dasselbe Fenster zeigt Format, Bitrate, Samplerate, Kanäle, Dauer und Dateigröße. Cover lassen sich ersetzen oder entfernen. Geschrieben wird über `lofty` direkt in die Audiodatei, der Cache wird sofort aktualisiert.
- **32-Band-Spektrum**: Mit der Bildwiederholrate des Monitors geglättet, gespeist aus einem lock-free PCM-Ringpuffer. Die Bänder kommen aus einer 4096-Punkt-Hann-FFT (`realfft`, `32 Hz`–`16 kHz`), mit Frequenzbeschriftung und Hover-Tooltips. Bandgrenzen werden für die aktuelle Samplerate gecacht, ein Frame entfällt, wenn sich das Audiosignal nicht bewegt hat.
- **Cover**: Eingebettete Bilder und Ordnerdateien (`JPEG`, `PNG`, `GIF`, `BMP`, `TIFF`, `WebP`), einschließlich der Unterordner `Scans`, `Artwork` und `Covers`. Ein defekter ID3-Frame und eine FLAC-Datei mit einer zufälligen `ID3`-Bytefolge in den Metadaten liefern ihr Bild trotzdem. Zeilen-Thumbnails sind 256-px-JPEGs, Dekodierung und Weichzeichnen laufen abseits des UI-Threads, mit Vorabruf in Scrollrichtung. Die „Now Playing“-Ansicht ist quadratisch. Thumbnail-Größe und Unschärfe sind einstellbar (Standard-Unschärfe: **`0.5 px`**).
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

# Optionaler dunkler UI-Stil im Spotify-Look (ersetzt ~/.config/kaltvox/ui.js)
paru -S kaltvox-style-neo
```

## Aus dem Quellcode bauen

Systemabhängigkeiten unter Linux (Debian/Ubuntu):

```bash
sudo apt-get install libasound2-dev libwebkit2gtk-4.1-dev libgtk-3-dev pkg-config esbuild
```

Minifiziertes UI (`ui/dist/ui.js`) bauen und starten:

```bash
./scripts/build-ui.sh        # mit --check wird zuvor tsc ausgeführt
cargo build --release --locked
cargo run --release
```

Für die Entwicklung baut `./run.sh` das modulare TypeScript-Frontend unter `ui/src/` mit `esbuild` zu `ui/dist/ui.js` und startet die Anwendung mit `--features testui` (weitere `--features`-Angaben werden übernommen):

```bash
./run.sh
./run.sh --neo
./run.sh --features test_donat_scan
```

### Entwicklungs-Features (Cargo)

- `testui` — lädt lokale Dateien `example/config.xml`, `example/library.redb` und `ui/dist/ui.js` direkt von der Festplatte statt aus dem Benutzerverzeichnis.
- `test_donat_scan` — zeigt die Scan-Animation (ASCII-Torus) mit simuliertem Fortschritt.
- `test_donat_read_cache` — zeigt die Cache-Lese-Animation mit unbestimmtem Fortschrittsbalken.

```bash
./run.sh --features test_donat_scan
```

## Konfiguration & UI-Bundle (`ui.js`)

- **Unix (Linux / macOS)**: `~/.config/kaltvox/config.xml`, `~/.config/kaltvox/ui.js`, `~/.config/kaltvox/library.redb`
- **Windows**: `%APPDATA%\kaltvox\config.xml`, `%APPDATA%\kaltvox\ui.js`, `%APPDATA%\kaltvox\library.redb`

Bei Client-Builds liegt die minifizierte `ui.js` direkt neben `config.xml` und `library.redb` und wird zur Laufzeit geladen. Fehlt `ui.js` beim ersten Start, schreibt KaltVox automatisch das eingebettete Standard-Bundle dorthin (löschen, um es neu zu erzeugen). Die TypeScript-Quellen sind sauber auf Module unter `ui/src/` verteilt (`api.ts`, `state.ts`, `layout.ts`, `styles.ts`, `components/*.ts`).

Ein alternativer dunkler UI-Stil im Spotify-Stil liegt in `ui-neo/` (Build: `./scripts/build-ui.sh --neo`, Start: `./run.sh --neo`). Unter Arch Linux installiert `kaltvox-style-neo` ihn nach `~/.config/kaltvox/ui.js` (Rückgängig: `kaltvox-style-neo --restore`).

Die Standard-Unschärfe für Miniaturansichten bei der Erstinstallation beträgt `0.5 px` (`<thumbBlur>0.5</thumbBlur>`). Die Standardvorlage liegt in `src/default_config.xml`.

## CI-Workflows (nur manueller Start)

Beide GitHub-Actions-Workflows werden **ausschließlich** über `workflow_dispatch` gestartet:

1. **`Release` (`.github/workflows/release.yml`)**
   - Liest die Version aus `RELESE.md` und erstellt/pusht den Tag `v<version>`.
   - Baut Binärdateien für alle 8 Targets (`linux-{x86_64,aarch64}-{gnu,musl}`, `windows-{x86_64,aarch64}`, `macos-{arm64,x86_64}`). macOS `arm64` und `x86_64` werden auf `ubuntu-24.04` mit `cargo-zigbuild` und `MacOSX15.5.sdk` cross-kompiliert. Linux- und Windows-Builds nutzen Zig nicht.
   - Veröffentlicht das GitHub-Release mit den Hinweisen aus `RELESE.md` und `SHA256SUMS.txt`.
   - Erzeugt `PKGBUILD` + `.SRCINFO` und pusht Updates ins AUR (`kaltvox-bin` und `kaltvox`).
   - Erforderliche Repository-Secrets für das AUR:
     - `AUR_SSH_PRIVATE_KEY`
     - `AUR_USERNAME`
     - `AUR_EMAIL`
2. **`Nightly QA` (`.github/workflows/qa-nightly.yml`)**
   - Führt **TypeScript-UI-QA** (`tsc --noEmit`, minifiziertes `esbuild`-Bundle + `node --check`, `node --test` über `./scripts/test-ui.sh`), `cargo-llvm-cov`, `cargo-fuzz` (`fuzz_config`, `fuzz_m3u`, `fuzz_spectrum`), `ASan/LSan`, `cargo-mutants` (Rust-Kernmodule) und `Miri` aus.
   - Fasst alle Ergebnisse in einer einzigen eigenständigen HTML-Datei (`qa-report.html`) zusammen.

## Lizenz

Copyright (C) 2026 **BlucherSKK** (`rus.bondarenko2007@gmail.com`).

Lizenziert unter der **GNU General Public License v3.0 or later** — siehe [LICENSE](LICENSE).
