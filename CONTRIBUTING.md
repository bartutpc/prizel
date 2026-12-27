# Contributing to Prizel

Thank you for contributing to Prizel! Pull requests for bug fixes, new offline formats, packaging improvements, and translations are welcome.

## Prerequisites

- **Rust** (stable toolchain via `rustup`)
- **Node.js 24+** and `npm`
- **Linux desktop build dependencies** (Debian/Ubuntu):
  ```bash
  sudo apt-get install -y \
    libwebkit2gtk-4.1-dev \
    libgtk-3-dev \
    libayatana-appindicator3-dev \
    librsvg2-dev \
    patchelf
  ```

## Development Setup

```bash
# Install frontend dependencies
npm --prefix apps/desktop ci

# Run the desktop app in dev mode
npm --prefix apps/desktop run tauri dev

# Run CLI commands directly
cargo run -p prizel-cli -- engines
cargo run -p prizel-cli -- formats
```

## Required Checks Before Opening a PR

Run all four checks locally and include any relevant notes in your PR description:

```bash
npm --prefix apps/desktop run typecheck && npm --prefix apps/desktop run build
cargo test -p prizel-core
cargo check -p prizel-core --no-default-features
cargo clippy --workspace --all-targets -- -D warnings
```

## Project Conventions

- **Pure-Rust core (`prizel-core`):** Must always compile cleanly with `--no-default-features` and zero warnings (no external CLI dependencies required when disabled).
- **Custom Select component:** Never use native `<select>` elements in the desktop UI due to dark-theme contrast issues on Linux WebKitGTK. Always use `apps/desktop/src/components/Select.tsx`.
- **Translations (i18n):** Any new user-facing string must be added in all 5 supported languages: `tr`, `en`, `es`, `de`, and `zh-CN`.
- **Privacy in screenshots:** Make sure screenshots attached to PRs or docs never reveal local usernames or personal directory paths.
- **Desktop-only dependencies:** Guard desktop-only crates (such as `tauri-plugin-single-instance`) with `#[cfg(desktop)]` / `cfg(not(any(target_os = "android", target_os = "ios")))`.

## Reporting Bugs or Suggesting Formats

Use the issue templates in `.github/ISSUE_TEMPLATE/`:
- [Bug Report](https://github.com/bartutpc/prizel/issues/new?template=bug_report.yml)
- [Format or Feature Request](https://github.com/bartutpc/prizel/issues/new?template=format_request.yml)
