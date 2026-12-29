[English](README.md) | [Deutsch](README.de.md) | **Русский**

<p align="center">
  <img src="KaltVox-main-logo.jpeg" alt="KaltVox Music Player" width="320" />
</p>

# KaltVox

**KaltVox** — быстрый локальный десктопный музыкальный плеер в индустриальном стиле, написанный на Rust с использованием `eframe`/`egui`, `rodio`, `lofty` и SQLite.

## Возможности

- **Локальная библиотека и быстрый старт**: сканирует указанную папку с музыкой (`mp3`, `flac`, `ogg`, `opus`, `wav`, `m4a`, `aac`, `aiff`, `wv`), кэширует метаданные и миниатюры в SQLite (режим WAL) и обновляет библиотеку инкрементально в фоне.
- **Плейлисты (`.m3u`)**: создание, редактирование и удаление `.m3u`-плейлистов в корне папки с музыкой. Поддерживается множественное выделение (`Ctrl`/`Shift`), контекстные меню и окна подтверждения.
- **32-полосный анализатор спектра (Real-FFT)**: плавное обновление с частотой монитора на базе lock-free PCM ring buffer и 4096-точечного окна Ханна (`32 Hz`–`16 kHz`) с подписями частот и всплывающими подсказками.
- **Обработка обложек**: встроенные теги и обложки из папки (`JPEG`, `PNG`, `GIF`, `BMP`, `TIFF`, `WebP`), квадратное окно «Now Playing», ресэмплинг Catmull-Rom, настраиваемый размер и размытие миниатюр (по умолчанию: **`0.5 px`**).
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
```

## Сборка из исходников

Системные зависимости на Linux (Debian/Ubuntu):

```bash
sudo apt-get install libasound2-dev pkg-config
```

Сборка и запуск:

```bash
cargo build --release --locked
cargo run --release
```

### Cargo-фичи для разработки

- `testui` — использует локальные `example/config.xml` и `example/library.db` вместо пользовательского каталога конфигурации.
- `test_donat_scan` — показывает анимацию сканирования (ASCII-тор) с симуляцией прогресса.
- `test_donat_read_cache` — показывает анимацию чтения кэша с неопределённым прогресс-баром.

```bash
cargo run --features "testui test_donat_scan"
```

## Конфигурация

- **Unix (Linux / macOS)**: `~/.config/kaltvox/config.xml` (база данных: `~/.config/kaltvox/library.db`)
- **Windows**: `%APPDATA%\kaltvox\config.xml` (база данных: `%APPDATA%\kaltvox\library.db`)

Значение размытия миниатюр по умолчанию при установке — `0.5 px` (`<thumbBlur>0.5</thumbBlur>`). Шаблон конфигурации по умолчанию находится в `src/default_config.xml`.

## GitHub Actions воркфлоу (только ручной запуск)

Оба воркфлоу запускаются **исключительно** вручную (`workflow_dispatch`):

1. **`Release` (`.github/workflows/release.yml`)**
   - Читает версию из `RELESE.md` и создаёт/пушит тег `v<version>`.
   - Собирает бинарные файлы под 8 таргетов (`linux-{x86_64,aarch64}-{gnu,musl}`, `windows-{x86_64,aarch64}`, `macos-{arm64,x86_64}`).
   - Публикует GitHub Release с описанием из `RELESE.md` и файлом `SHA256SUMS.txt`.
   - Генерирует `PKGBUILD` + `.SRCINFO` и пушит обновления в AUR (`kaltvox-bin` и `kaltvox`).
   - Необходимые секреты репозитория для публикации в AUR:
     - `AUR_SSH_PRIVATE_KEY`
     - `AUR_USERNAME`
     - `AUR_EMAIL`
2. **`Nightly QA` (`.github/workflows/qa-nightly.yml`)**
   - Запускает `cargo-llvm-cov`, `cargo-fuzz` (`fuzz_config`, `fuzz_m3u`, `fuzz_spectrum`), `ASan/LSan`, `cargo-mutants` и `Miri`.
   - Собирает все результаты в один автономный HTML-отчёт (`qa-report.html`).

## Лицензия

Copyright (C) 2026 **BlucherSKK** (`rus.bondarenko2007@gmail.com`).

Распространяется по лицензии **GNU General Public License v3.0 or later** — см. [LICENSE](LICENSE).
