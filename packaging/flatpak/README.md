# Flathub / Flatpak Packaging Blueprint (Draft)

> **Status:** Design blueprint only — **not yet ready for Flathub submission.**

## Why Direct `pkexec` Does Not Work in Flatpak

On native Linux installs (`.deb`, `.rpm`, `.AppImage`, Arch `PKGBUILD`), Prizel uses `pkexec` to batch-install missing external tools (`ffmpeg`, `libreoffice`, `pandoc`, `poppler`, `libheif`, `libavif`, `unrar`) via the host distro's package manager.

Inside a Flatpak sandbox:
- Host package managers (`apt`, `pacman`, `dnf`, `zypper`) and `pkexec` are unavailable by design.
- Escaping the sandbox with `flatpak-spawn --host` is generally rejected in Flathub reviews unless strictly justified.

## Recommended Two-Stage Flathub Strategy

### Stage 1 — Lean Core + `ffmpeg-full` Runtime Extension
1. Ship `prizel-desktop` and `prizel` built against `org.gnome.Platform` (`webkit2gtk-4.1` compatible runtime branch).
2. Enable the standard `org.freedesktop.Platform.ffmpeg-full` extension mount point so FFmpeg/ffprobe codecs work without bloating the main Flatpak bundle.
3. Keep Prizel's pure-Rust built-ins active out of the box (images, SVG via `resvg`, PDF tools via `lopdf`, data, subtitles, archives).

### Stage 2 — Optional Bundled Modules & Sandbox Detection
1. Detect Flatpak at runtime (`FLATPAK_ID` environment variable) in `engine_installer.rs` / `prizel-core` and switch `InstallMethod` to `ManualOnly` (or show runtime extension guidance instead of `pkexec`).
2. Add optional Flatpak modules / extensions for `poppler`, `libheif`, `libavif`, and `pandoc` (and evaluate whether to bundle `libreoffice` or recommend the native `.deb`/`.rpm`/`PKGBUILD` for full Office conversion).
3. Add validated AppStream metainfo (`com.prizel.app.metainfo.xml`) and build offline from vendored Cargo + npm sources (required by Flathub CI, which has no network access during builds).

See [`com.prizel.app.yml`](com.prizel.app.yml) for the starter blueprint manifest.
