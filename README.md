<div align="center">
  <img src="assets/prizel.svg" alt="Prizel logo" width="72" />
  <h1>Prizel</h1>
  <p><strong>Free, unlimited, 100% offline desktop &amp; CLI alternative to CloudConvert and iLovePDF.</strong></p>
  <p>Built with Rust, Tauri v2, React 19, TypeScript, and Tailwind CSS v4 — your files never leave your machine.</p>

  <p>
    <a href="https://github.com/bartutpc/prizel/releases/latest">
      <img src="https://img.shields.io/github/v/release/bartutpc/prizel?style=flat-square&label=release" alt="Latest release" />
    </a>
    <a href="https://crates.io/crates/prizel-cli">
      <img src="https://img.shields.io/crates/v/prizel-cli?style=flat-square&label=crates.io" alt="crates.io version" />
    </a>
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square" alt="MIT license" />
    </a>
    <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-informational?style=flat-square" alt="Platforms: Windows, macOS, and Linux" />
    <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri%20v2-orange?style=flat-square" alt="Built with Rust and Tauri v2" />
  </p>

  <p>
    <a href="#downloads">Downloads</a> ·
    <a href="#why-prizel">Why Prizel?</a> ·
    <a href="#features">Features</a> ·
    <a href="#supported-formats--engines">Supported Formats</a> ·
    <a href="#cli-usage">CLI</a> ·
    <a href="#türkçe-özet">Türkçe Özet</a>
  </p>
</div>

![Prizel offline file converter and local PDF tools demo](assets/demo.gif)

## Why Prizel?

| | Online Converters (iLovePDF, CloudConvert, etc.) | Raw CLI Tools (FFmpeg, Pandoc, LibreOffice) | Prizel |
| --- | --- | --- | --- |
| **Privacy** | Files uploaded to third-party servers | 100% local | **100% local & offline** |
| **File size & daily limits** | Capped on free tiers | Unlimited | **Unlimited** |
| **Ads & sign-ups** | Often required / ad-supported | None | **None (open source, MIT)** |
| **Engine setup** | N/A | Manual terminal installs & flags | **Built-in Rust + one-click in-app installer** |
| **Batch queue & folders** | Often limited or paid | Requires shell scripting | **Bounded parallel queue (up to 8 jobs) & recursive folders** |
| **Built-in PDF tools** | Uploaded to the cloud | Separate tools & commands | **Local merge, extract, split, rotate, images-to-PDF** |
| **Footprint / architecture** | Browser tab | Terminal only | **Native Rust + Tauri v2 (no Electron)** |

## Downloads

Prebuilt installers and CLI binaries are built via GitHub Actions and published on the [Releases page](https://github.com/bartutpc/prizel/releases):

- **Windows (x64):** NSIS Setup (`.exe`), portable `.zip` ([Scoop bucket](https://github.com/bartutpc/scoop-bucket)), and standalone `prizel-windows-x86_64.exe` CLI
- **macOS (Universal — Apple Silicon & Intel):** `.dmg` bundle ([Homebrew tap](https://github.com/bartutpc/homebrew-tap)) + standalone `prizel-macos-universal` CLI
- **Debian / Ubuntu (x64):** `.deb` package
- **Fedora / openSUSE (x64):** `.rpm` package
- **Portable Linux (x64):** `.AppImage` + standalone `prizel-linux-x86_64` CLI
- **CLI via Cargo (all platforms):** `cargo install prizel-cli` ([crates.io](https://crates.io/crates/prizel-cli))
- **Arch / CachyOS:** Build locally with the included [`PKGBUILD`](#option-1-native-arch-package-pkgbuild)

### Package Managers

```bash
# Windows (Scoop)
scoop bucket add prizel https://github.com/bartutpc/scoop-bucket
scoop install prizel

# macOS (Homebrew)
brew install --cask bartutpc/tap/prizel

# CLI on all platforms (crates.io)
cargo install prizel-cli
```

Checksums for every release are provided in `SHA256SUMS.txt`.

> **Windows SmartScreen note:** The `.exe` installer is currently unsigned because Prizel does not yet have an open-source code-signing certificate, so Windows SmartScreen may show an "Unknown publisher" warning. You can verify the download against `SHA256SUMS.txt` or build from source.
>
> **macOS Gatekeeper note:** The universal `.dmg` is currently unsigned (no Apple Developer notarization certificate yet). If Gatekeeper blocks first launch, run `xattr -cr "/Applications/Prizel.app"` once.
>
> **Windows Explorer context menu note:** The NSIS installer registers *"Convert with Prizel"* for files (`HKCU` for per-user installs, `HKLM` for machine installs). On Windows 11, classic entries appear under *"Show more options"* (`Shift+F10`).

## Features

- **100% local & offline conversions:** Files never leave your machine. Pure-Rust SVG rendering (`resvg`) works out of the box with zero external setup.
- **One-click in-app engine installer:** Install missing tools without touching the terminal — SHA256-verified portable downloads on Windows, single-prompt Polkit (`pkexec`) batch installs on Linux, and just-in-time install banners directly in the Convert queue.
- **56 formats across 9 categories** powered by **11 engines** (pure-Rust built-ins plus optional system tools).
- **Bounded parallel queue:** Up to 8 concurrent jobs (LibreOffice and FFmpeg capped at 2 each) with per-job cancellation, real FFmpeg progress, and atomic conflict handling (`rename`, `overwrite`, `skip`).
- **Built-in PDF tools:** Merge PDFs, extract page ranges, split every page into separate files, rotate pages (90°/180°/270°, all or range), and combine images into a single PDF (pure Rust via `lopdf`).
- **Recursive folders & media controls:** Drop nested folders with structure preservation, downscale-only image resizing, metadata stripping, same-format JPG/PNG/MP4 processing (source-overwrite protected), video 1080p/720p/480p downscaling, and audio muting.
- **5-language UI:** Turkish (`tr`), English (`en`), Spanish (`es`), German (`de`), and Simplified Chinese (`zh-CN`) with automatic locale detection.
- **Manual update check:** Check GitHub Releases on demand from **Settings → About** — zero background network requests or telemetry.
- **Desktop integration:** Single-instance window focusing, CLI file-argument queueing (`file://` URI & space-safe), and right-click context menus (*Convert with Prizel*) for Windows Explorer (NSIS installer), KDE Plasma 6 Dolphin, GNOME Files (Nautilus), and XFCE Thunar via `install-user-desktop.sh`.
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
# Install CLI from crates.io (optional)
cargo install prizel-cli

# List detected engines and versions
prizel engines

# List all 56 supported formats grouped by category
prizel formats

# Convert files
prizel convert photo.png --to webp --out ./output --quality 90
prizel convert report.docx notes.md --to pdf
prizel convert video.mkv --to mp4 --video-quality high
```

## Installation (CachyOS / Arch Linux)

### Option 1: Native Arch package (`PKGBUILD`)

```bash
./packaging/arch/build-pkg.sh
sudo pacman -U ./packaging/arch/prizel-1.3.1-1-*.pkg.tar.zst
```

All external conversion tools (`libreoffice-fresh`, `pandoc-cli`, `poppler`, `ffmpeg`, `libheif`, `libavif`, `unrar`) are listed as `optdepends` — Prizel runs with its built-in Rust engines even if none of them are installed.

### Option 2: User-local install (no `sudo`)

After building release binaries:

```bash
cargo build --release -p prizel-desktop -p prizel-cli
./packaging/linux/install-user-desktop.sh
```

This installs binaries to `~/.local/bin/`, hicolor icons, the application launcher, the KDE Plasma 6 Dolphin ServiceMenu (`~/.local/share/kio/servicemenus/prizel-convert.desktop`), and — when installed — the GNOME Files (Nautilus) script and XFCE Thunar custom action (`uca.xml`). Remove anytime with:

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

## Contributing & Security

- Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) for setup instructions, checks, and conventions.
- Found a vulnerability or have a question about our offline security model? See [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE)

---

## Türkçe Özet

**Prizel**, CloudConvert ve iLovePDF gibi çevrimiçi araçlara **ücretsiz, sınırsız, reklamsız ve %100 çevrimdışı** bir masaüstü ve terminal (CLI) alternatifidir. **Rust + Tauri v2 + React 19** ile geliştirilmiştir; dosyaların bilgisayarından hiç çıkmaz.

### Öne Çıkanlar
- **Uygulama içi tek tıkla motor yöneticisi:** Windows'ta SHA256 doğrulamalı taşınabilir indirme (ve LibreOffice/WinRAR için sessiz `winget`), Linux'ta tek şifre penceresiyle toplu `pkexec` kurulumu, kuyrukta ihtiyaç anında kurulum bildirimi ve yerleşik saf Rust SVG (`resvg`) desteği.
- **56 format / 9 kategori / 11 motor:** Belgeler, tablolar, sunumlar, görseller (SVG/HEIC/AVIF dahil), video, ses, veri (JSON/YAML/TOML/CSV/TSV/XML), altyazı ve arşiv (ZIP/TAR.GZ/TAR/7Z/RAR).
- **Paralel kuyruk & PDF araçları:** Aynı anda 8 işe kadar paralel dönüştürme, tekil iptal, gerçek FFmpeg ilerleme çubuğu; PDF birleştirme, sayfa aralığı çıkarma, tek tek bölme, kayıpsız döndürme (90°/180°/270°) ve görselleri tek PDF yapma.
- **Klasör & medya işleme:** Rekürsif klasör bırakma (yapı koruma), sadece küçülten görsel boyutlandırma, metadata temizliği, aynı format JPG/PNG/MP4 işleme (kaynak korumalı), video 1080p/720p/480p düşürme ve ses kapatma.
- **5 dil desteği:** Türkçe, İngilizce, İspanyolca, Almanca ve Basitleştirilmiş Çince (otomatik sistem dili algılama).
- **Manuel güncelleme kontrolü:** **Ayarlar → Hakkında** altından isteğe bağlı GitHub Releases kontrolü — arka planda ağ isteği veya telemetri yok.
- **Dosya yöneticisi sağ tık entegrasyonu:** Windows Explorer (NSIS kurulum; Windows 11'de *"Diğer seçenekleri göster"* / `Shift+F10` altında), KDE Plasma 6 Dolphin, GNOME Files (Nautilus) ve XFCE Thunar (`install-user-desktop.sh`) için **Prizel ile Dönüştür** menüsü (Single-Instance).

### Kurulum ve Kullanım
- **Windows (`.exe`, portable `.zip`, CLI), macOS Universal (`.dmg`, CLI), Debian/Ubuntu (`.deb`), Fedora/openSUSE (`.rpm`) ve `.AppImage`:** [GitHub Releases](https://github.com/bartutpc/prizel/releases) sayfasından indirebilirsin (`SHA256SUMS.txt` dahil). Windows `.exe` SmartScreen uyarısı gösterebilir; macOS `.dmg` imzasız olduğu için ilk açılışta `xattr -cr "/Applications/Prizel.app"` gerekebilir.
- **CLI (`crates.io`):** `cargo install prizel-cli`
- **Arch/CachyOS paket:** `./packaging/arch/build-pkg.sh && sudo pacman -U ./packaging/arch/prizel-1.3.1-1-*.pkg.tar.zst`
- **Sudo'suz kullanıcı kurulumu:** `cargo build --release -p prizel-desktop -p prizel-cli && ./packaging/linux/install-user-desktop.sh`
- **CLI örnekleri:** `prizel engines`, `prizel formats`, `prizel convert dosya.png --to webp`

*Not: Gerçek ikili `.rar` ve eski `.doc/.xls/.ppt` dosyaları yerel üretici araç olmadığı için yalnızca kod/imza seviyesinde doğrulanmıştır.*
