[English](README.md) | [Deutsch](README.de.md) | **Русский**

<p align="center">
  <img src="KaltVox-main-logo.jpeg" alt="KaltVox Music Player" width="320" />
</p>

# KaltVox

**KaltVox** — быстрый локальный десктопный музыкальный плеер в индустриальном стиле на **Rust** и **Tauri v2** с модульным UI на **TypeScript** (собирается через **esbuild** в один минифицированный `ui.js`), `rodio`, `lofty` и `redb`.

## Возможности

- **Локальная библиотека и быстрый старт**: сканирует указанную папку с музыкой (`mp3`, `flac`, `ogg`, `opus`, `wav`, `m4a`, `aac`, `aiff`, `wv`) и кэширует метаданные во встроенной базе `redb`. JPEG обложек хранится один раз по хешу содержимого. Повторное сканирование обновляет только изменившиеся файлы в фоне: теги читают до 8 потоков, обложки — до 6, видимые и играющие треки идут первыми.
- **Плейлисты (`.m3u`)**: создание, редактирование и удаление `.m3u`-плейлистов в корне папки с музыкой. Трек или выделение (`Ctrl`/`Shift`) можно перетащить, чтобы изменить порядок. Новый порядок сразу пишется в `.m3u` и в кэш, очередь воспроизведения остаётся согласованной. Остальное управление — через контекстные меню и окна подтверждения.
- **Редактор метаданных**: пункт *«Редактировать метаданные»* в контекстном меню библиотеки и плейлиста меняет название, исполнителя, исполнителя альбома, альбом, год, номера трека и диска, жанр, композитора, оригинального исполнителя, copyright и комментарий. В том же окне видны формат, битрейт, частота, каналы, длительность и размер файла. Обложку можно заменить или удалить. Запись идёт в сам аудиофайл через `lofty`, кэш обновляется сразу.
- **32-полосный анализатор спектра**: плавное обновление с частотой монитора из lock-free PCM ring buffer. Полосы считает 4096-точечное окно Ханна (`realfft`, `32 Hz`–`16 kHz`), с подписями частот и всплывающими подсказками. Границы полос кэшируются для текущей частоты дискретизации, кадр пропускается, если звук не сдвинулся.
- **Обложки**: встроенные картинки и файлы в папке (`JPEG`, `PNG`, `GIF`, `BMP`, `TIFF`, `WebP`), в том числе подпапки `Scans`, `Artwork` и `Covers`. Битый ID3-фрейм и FLAC со случайной последовательностью `ID3` внутри метаданных всё равно отдают картинку. Миниатюры строк — JPEG 256 px; декодирование и размытие идут вне UI-потока, с предзагрузкой по направлению прокрутки. Окно «Now Playing» квадратное. Размер и размытие миниатюр настраиваются (размытие по умолчанию: **`0.5 px`**).
- **XML-конфигурация интерфейса**: настройка расположения панелей, размеров, рамок, цветов и параметров сессии через XML.
- **Оверлей настроек**: окно настроек по центру экрана (50 % × 50 %) с транзакционными `Save` / `Cancel`, кнопкой `Delete DB` и прокруткой.
- **Иконка и системный трей Linux**: встроенная векторная иконка (`assets/kaltvox.svg`) используется в окне приложения, `.desktop`-файле (`assets/kaltvox.desktop`) и в системном трее Linux (`StatusNotifierItem`) с пунктами Показать / Пауза-Воспроизведение / Назад / Далее / Выход.

## Поддерживаемые платформы и установка

Готовые бинарные файлы публикуются на [GitHub Releases](https://github.com/BlucherSKK/KaltVox/releases):

- **Linux**: `x86_64` (`gnu`, `musl`), `aarch64` (`gnu`, `musl`)
- **Windows**: `x86_64`, `aarch64` (Windows 11 на ARM / Snapdragon X1)
- **macOS**: `arm64` (Apple Silicon M-серия), `x86_64` (Intel)

### Arch Linux (AUR)

```bash
# Готовый бинарь
paru -S kaltvox-bin
# или yay -S kaltvox-bin

# Сборка из исходников
paru -S kaltvox
# или yay -S kaltvox

# Опциональный тёмный стиль интерфейса в духе Spotify (подменяет ~/.config/kaltvox/ui.js)
paru -S kaltvox-style-neo
```

## Сборка из исходников

Системные зависимости на Linux (Debian/Ubuntu):

```bash
sudo apt-get install libasound2-dev libwebkit2gtk-4.1-dev libgtk-3-dev pkg-config esbuild
```

Сборка минифицированного UI (`ui/dist/ui.js`) и запуск:

```bash
./scripts/build-ui.sh        # с флагом --check сначала запустит проверку типов tsc
cargo build --release --locked
cargo run --release
```

Для разработки скрипт `./run.sh` собирает модульный TypeScript из `ui/src/` через `esbuild` в минифицированный `ui/dist/ui.js` и запускает приложение с фичей `--features testui` (поддерживает добавление дополнительных фич):

```bash
./run.sh
./run.sh --neo
./run.sh --features test_donat_scan
```

### Cargo-фичи для разработки

- `testui` — использует локальные `example/config.xml`, `example/library.redb` и `ui/dist/ui.js` напрямую с диска вместо пользовательского каталога конфигурации.
- `test_donat_scan` — показывает анимацию сканирования (ASCII-тор) с симуляцией прогресса.
- `test_donat_read_cache` — показывает анимацию чтения кэша с неопределённым прогресс-баром.

```bash
./run.sh --features test_donat_scan
```

## Конфигурация и файл UI (`ui.js`)

- **Unix (Linux / macOS)**: `~/.config/kaltvox/config.xml`, `~/.config/kaltvox/ui.js`, `~/.config/kaltvox/library.redb`
- **Windows**: `%APPDATA%\kaltvox\config.xml`, `%APPDATA%\kaltvox\ui.js`, `%APPDATA%\kaltvox\library.redb`

У клиента минифицированный `ui.js` лежит рядом с `config.xml` и `library.redb` и подгружается напрямую с диска при запуске. При первом запуске (если `ui.js` отсутствует) KaltVox автоматически записывает туда встроенный бандл по умолчанию (удалите файл, чтобы пересоздать его). Исходники интерфейса на TypeScript разбиты по модулям в `ui/src/` (`api.ts`, `state.ts`, `layout.ts`, `styles.ts`, `components/*.ts`).

Отдельный тёмный стиль в духе десктопного Spotify (без сетевых функций и аккаунтов) находится в `ui-neo/` (сборка: `./scripts/build-ui.sh --neo`, запуск: `./run.sh --neo`). В AUR пакет `kaltvox-style-neo` подменяет `~/.config/kaltvox/ui.js` (откат: `kaltvox-style-neo --restore`).

Значение размытия миниатюр по умолчанию при установке — `0.5 px` (`<thumbBlur>0.5</thumbBlur>`). Шаблон конфигурации по умолчанию находится в `src/default_config.xml`.

## GitHub Actions воркфлоу (только ручной запуск)

Оба воркфлоу запускаются **исключительно** вручную (`workflow_dispatch`):

1. **`Release` (`.github/workflows/release.yml`)**
   - Читает версию из `RELESE.md` и создаёт/пушит тег `v<version>`.
   - Собирает бинарные файлы под 8 таргетов (`linux-{x86_64,aarch64}-{gnu,musl}`, `windows-{x86_64,aarch64}`, `macos-{arm64,x86_64}`). macOS `arm64` и `x86_64` кросс-компилируются на `ubuntu-24.04` через `cargo-zigbuild` и `MacOSX15.5.sdk`. Сборки Linux и Windows Zig не используют.
   - Публикует GitHub Release с описанием из `RELESE.md` и файлом `SHA256SUMS.txt`.
   - Генерирует `PKGBUILD` + `.SRCINFO` и пушит обновления в AUR (`kaltvox-bin` и `kaltvox`).
   - Необходимые секреты репозитория для публикации в AUR:
     - `AUR_SSH_PRIVATE_KEY`
     - `AUR_USERNAME`
     - `AUR_EMAIL`
2. **`Nightly QA` (`.github/workflows/qa-nightly.yml`)**
   - Запускает **TypeScript UI QA** (`tsc --noEmit`, минифицированный бандл `esbuild` + `node --check`, `node --test` через `./scripts/test-ui.sh`), `cargo-llvm-cov`, `cargo-fuzz` (`fuzz_config`, `fuzz_m3u`, `fuzz_spectrum`), `ASan/LSan`, `cargo-mutants` (ядро на Rust) и `Miri`.
   - Собирает все результаты в один автономный HTML-отчёт (`qa-report.html`).

## Лицензия

Copyright (C) 2026 **BlucherSKK** (`rus.bondarenko2007@gmail.com`).

Распространяется по лицензии **GNU General Public License v3.0 or later** — см. [LICENSE](LICENSE).
