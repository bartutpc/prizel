# Prizel

Offline-first native desktop and CLI file converter built with **Rust**, **Tauri v2**, **React 19**, **TypeScript**, and **Tailwind CSS v4**.

[Türkçe Özet](#türkçe-özet)

![Prizel desktop interface](assets/screenshot.png)

## Features

- **100% local & offline conversions:** Files never leave your machine. Pure-Rust SVG rendering (`resvg`) works out of the box with zero external setup.
- **One-click in-app engine installer:** Install missing tools without touching the terminal — SHA256-verified portable downloads on Windows, single-prompt Polkit (`pkexec`) batch installs on Linux, and just-in-time install banners directly in the Convert queue.
- **56 formats across 9 categories** powered by **11 engines** (pure-Rust built-ins plus optional system tools).
- **Bounded parallel queue:** Up to 8 concurrent jobs (LibreOffice and FFmpeg capped at 2 each) with per-job cancellation, real FFmpeg progress, and atomic conflict handling (`rename`, `overwrite`, `skip`).
- **Built-in PDF tools:** Merge PDFs, extract page ranges, split every page into separate files, rotate pages (90°/180°/270°, all or range), and combine images into a single PDF (pure Rust via `lopdf`).
- **Recursive folders & media controls:** Drop nested folders with structure preservation, downscale-only image resizing, metadata stripping, same-format JPG/PNG/MP4 processing (source-overwrite protected), video 1080p/720p/480p downscaling, and audio muting.
- **5-language UI:** Turkish (`tr`), English (`en`), Spanish (`es`), German (`de`), and Simplified Chinese (`zh-CN`) with automatic locale detection.
- **Desktop integration:** Single-instance window focusing, CLI file-argument queueing (`file://` URI & space-safe), and KDE Plasma 6 Dolphin right-click menu (*Convert with Prizel*).
- **Conversion history & themes:** Persistent history (max 200 entries) with quick re-queue, size diff badges, image thumbnails, and Dark/Light/System themes.
- **Mobile-ready core:** `prizel-core` compiles without external CLI dependencies via `--no-default-features`.

### Built-in PDF Tools

![Prizel PDF Tools interface](assets/screenshot-pdf-tools.png)

## Supported Formats & Engines

| Category | Count | Formats | Engine(s) |
| --- | ---: | --- | --- |
| Documents & E-Books | 9 | `pdf`, `docx`, `doc`, `odt`, `rtf`, `md`, `html`, `txt`, `epub` | Built-in Rust (`md`/`html`/`txt`/`pdf`), LibreOffice, Pandoc, `pdftotext`, `pdftoppm` |
| Spreadsheets | 3 | `xlsx`, `ods`, `xls` | LibreOffice |
| Presentations | 3 | `pptx`, `odp`, `ppt` | LibreOffice |
| Images & Vector | 9 | `png`, `jpg`, `webp`, `bmp`, `tiff`, `ico`, `svg`, `heic`, `avif` | Built-in Rust (`png`/`jpg`/`webp`/`bmp`/`tiff`/`ico`/`svg`), `heif-convert`, `avifdec`/`avifenc` |
| Video | 9 | `mp4`, `mkv`, `webm`, `mov`, `avi`, `flv`, `wmv`, `ts`, `gif` | FFmpeg / ffprobe |
| Audio | 9 | `mp3`, `wav`, `flac`, `ogg`, `m4a`, `opus`, `aac`, `aiff`, `wma` | FFmpeg / ffprobe |
| Data | 6 | `json`, `yaml`, `toml`, `csv`, `tsv`, `xml` | Built-in Rust |
| Subtitles | 3 | `srt`, `vtt`, `ass` | Built-in Rust (`srt` ↔ `vtt`), FFmpeg (`ass`) |
| Archive | 5 | `zip`, `tar.gz`, `tar`, `7z`, `rar` | Built-in Rust (`zip`/`tar.gz`/`tar`/`7z`), `unrar` (extract) |

## CLI Usage

```bash
# List detected engines and versions
prizel engines

# List all 56 supported formats grouped by category
prizel formats

# Convert files
prizel convert photo.png --to webp --out ./output --quality 90
prizel convert report.docx notes.md --to pdf
prizel convert video.mkv --to mp4 --video-quality high
```

## Downloads (Windows / Debian / Ubuntu / AppImage)

Prebuilt installers and CLI binaries are built via GitHub Actions and published on the [Releases page](https://github.com/bartutpc/prizel/releases):

- **Windows (x64):** NSIS Setup (`.exe`)
- **Debian / Ubuntu (x64):** `.deb` package
- **Portable Linux (x64):** `.AppImage` + standalone `prizel-linux-x86_64` CLI

Checksums for every release are provided in `SHA256SUMS.txt`.

## Installation (CachyOS / Arch Linux)

### Option 1: Native Arch package (`PKGBUILD`)

```bash
./packaging/arch/build-pkg.sh
sudo pacman -U ./packaging/arch/prizel-1.2.0-1-*.pkg.tar.zst
```

All external conversion tools (`libreoffice-fresh`, `pandoc-cli`, `poppler`, `ffmpeg`, `libheif`, `libavif`, `unrar`) are listed as `optdepends` — Prizel runs with its built-in Rust engines even if none of them are installed.

### Option 2: User-local install (no `sudo`)

After building release binaries:

```bash
cargo build --release -p prizel-desktop -p prizel-cli
./packaging/linux/install-user-desktop.sh
```

This installs binaries to `~/.local/bin/`, hicolor icons, the application launcher, and the KDE Plasma 6 Dolphin ServiceMenu (`~/.local/share/kio/servicemenus/prizel-convert.desktop`). Remove anytime with:

```bash
./packaging/linux/install-user-desktop.sh --uninstall
```

## Development

```bash
# Frontend
cd apps/desktop
npm install
npm run typecheck && npm run build

# Rust core tests & checks
cargo test -p prizel-core
cargo check -p prizel-core --no-default-features   # pure-Rust / mobile-ready check
cargo clippy --workspace --all-targets -- -D warnings

# Run desktop app in dev mode
cd apps/desktop
npm run tauri dev
```

Legacy settings and history from `~/.config/com.morpho.app/` are migrated once automatically on first launch to `~/.config/com.prizel.app/` without deleting the old folder.

## License

[MIT](LICENSE)

---

## Türkçe Özet

**Prizel**, dosyalarını internet bağlantısı olmadan tamamen kendi bilgisayarında dönüştürmen için **Rust + Tauri v2 + React** ile geliştirilmiş yerel bir masaüstü ve terminal (CLI) uygulamasıdır.

### Öne Çıkanlar
- **Uygulama içi tek tıkla motor yöneticisi:** Windows'ta SHA256 doğrulamalı taşınabilir indirme (ve LibreOffice/WinRAR için sessiz `winget`), Linux'ta tek şifre penceresiyle toplu `pkexec` kurulumu, kuyrukta ihtiyaç anında kurulum bildirimi ve yerleşik saf Rust SVG (`resvg`) desteği.
- **56 format / 9 kategori / 11 motor:** Belgeler, tablolar, sunumlar, görseller (SVG/HEIC/AVIF dahil), video, ses, veri (JSON/YAML/TOML/CSV/TSV/XML), altyazı ve arşiv (ZIP/TAR.GZ/TAR/7Z/RAR).
- **Paralel kuyruk & PDF araçları:** Aynı anda 8 işe kadar paralel dönüştürme, tekil iptal, gerçek FFmpeg ilerleme çubuğu; PDF birleştirme, sayfa aralığı çıkarma, tek tek bölme, kayıpsız döndürme (90°/180°/270°) ve görselleri tek PDF yapma.
- **Klasör & medya işleme:** Rekürsif klasör bırakma (yapı koruma), sadece küçülten görsel boyutlandırma, metadata temizliği, aynı format JPG/PNG/MP4 işleme (kaynak korumalı), video 1080p/720p/480p düşürme ve ses kapatma.
- **5 dil desteği:** Türkçe, İngilizce, İspanyolca, Almanca ve Basitleştirilmiş Çince (otomatik sistem dili algılama).
- **KDE Plasma 6 / Dolphin entegrasyonu:** Dosyalara sağ tıklayıp **Prizel ile Dönüştür** seçerek tek veya çoklu dosyayı açık Prizel penceresinin kuyruğuna doğrudan ekleyebilirsin (Single-Instance).
- **Otomatik geçiş:** Eski `com.morpho.app` ayarları ve geçmişi ilk açılışta silinmeden `~/.config/com.prizel.app/` altına bir kez kopyalanır.

### Kurulum ve Kullanım
- **Windows (`.exe`), Debian/Ubuntu (`.deb`) ve `.AppImage`:** [GitHub Releases](https://github.com/bartutpc/prizel/releases) sayfasından indirebilirsin (`SHA256SUMS.txt` dahil).
- **Arch/CachyOS paket:** `./packaging/arch/build-pkg.sh && sudo pacman -U ./packaging/arch/prizel-1.2.0-1-*.pkg.tar.zst`
- **Sudo'suz kullanıcı kurulumu:** `cargo build --release -p prizel-desktop -p prizel-cli && ./packaging/linux/install-user-desktop.sh`
- **CLI örnekleri:** `prizel engines`, `prizel formats`, `prizel convert dosya.png --to webp`

*Not: Gerçek ikili `.rar` ve eski `.doc/.xls/.ppt` dosyaları yerel üretici araç olmadığı için yalnızca kod/imza seviyesinde doğrulanmıştır.*
