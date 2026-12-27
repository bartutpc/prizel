#!/usr/bin/env python3
"""Update Winget, AUR (prizel-bin), Scoop, and Homebrew Cask manifests from a release SHA256SUMS.txt."""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import shutil
import subprocess
import sys

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
WINGET_ROOT = REPO_ROOT / "packaging" / "winget" / "manifests" / "b" / "bartutpc" / "Prizel"
AUR_DIR = REPO_ROOT / "packaging" / "aur" / "prizel-bin"
SCOOP_PATH = REPO_ROOT / "packaging" / "scoop" / "prizel.json"
HOMEBREW_PATH = REPO_ROOT / "packaging" / "homebrew" / "prizel.rb"
RELEASE_BASE = "https://github.com/bartutpc/prizel/releases/download"


def parse_sums(sums_path: pathlib.Path) -> dict[str, str]:
    sums: dict[str, str] = {}
    for raw_line in sums_path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        if not line:
            continue
        match = re.match(r"^([0-9a-fA-F]{64})\s+\*?(.+)$", line)
        if not match:
            raise ValueError(f"Unrecognized SHA256SUMS line: {raw_line!r}")
        digest, name = match.group(1).lower(), match.group(2).strip()
        sums[name] = digest
    return sums


def find_asset(sums: dict[str, str], predicate, label: str) -> tuple[str, str] | None:
    matches = [(name, digest) for name, digest in sums.items() if predicate(name)]
    if not matches:
        return None
    if len(matches) > 1:
        names = ", ".join(name for name, _ in matches)
        raise ValueError(f"Multiple assets matched {label}: {names}")
    return matches[0]


def sha256_git_blob(tag: str, repo_rel_path: str) -> str:
    proc = subprocess.run(
        ["git", "-C", str(REPO_ROOT), "show", f"{tag}:{repo_rel_path}"],
        check=True,
        capture_output=True,
    )
    import hashlib

    return hashlib.sha256(proc.stdout).hexdigest()


def update_winget(version: str, tag: str, exe_name: str, exe_sha256: str) -> None:
    out_dir = WINGET_ROOT / version
    out_dir.mkdir(parents=True, exist_ok=True)
    url = f"{RELEASE_BASE}/{tag}/{exe_name}"
    sha_upper = exe_sha256.upper()

    (out_dir / "bartutpc.Prizel.yaml").write_text(
        f"""# yaml-language-server: $schema=https://aka.ms/winget-manifest.version.1.6.0.schema.json
PackageIdentifier: bartutpc.Prizel
PackageVersion: {version}
DefaultLocale: en-US
ManifestType: version
ManifestVersion: 1.6.0
""",
        encoding="utf-8",
    )

    (out_dir / "bartutpc.Prizel.installer.yaml").write_text(
        f"""# yaml-language-server: $schema=https://aka.ms/winget-manifest.installer.1.6.0.schema.json
PackageIdentifier: bartutpc.Prizel
PackageVersion: {version}
InstallerType: nullsoft
UpgradeBehavior: install
Installers:
  - Architecture: x64
    InstallerUrl: {url}
    InstallerSha256: {sha_upper}
ManifestType: installer
ManifestVersion: 1.6.0
""",
        encoding="utf-8",
    )

    (out_dir / "bartutpc.Prizel.locale.en-US.yaml").write_text(
        f"""# yaml-language-server: $schema=https://aka.ms/winget-manifest.defaultLocale.1.6.0.schema.json
PackageIdentifier: bartutpc.Prizel
PackageVersion: {version}
PackageLocale: en-US
Publisher: Prizel Contributors
PublisherUrl: https://github.com/bartutpc/prizel
PublisherSupportUrl: https://github.com/bartutpc/prizel/issues
PackageName: Prizel
PackageUrl: https://github.com/bartutpc/prizel
License: MIT
LicenseUrl: https://github.com/bartutpc/prizel/blob/main/LICENSE
ShortDescription: Offline-first native desktop and CLI file converter (56 formats) and local PDF toolkit.
Description: >-
  Prizel is a free, unlimited, 100% offline desktop and CLI alternative to
  CloudConvert and iLovePDF built with Rust, Tauri v2, and React 19. It supports
  56 formats across 9 categories, includes a bounded parallel queue and local
  PDF tools (merge, extract, split, rotate, images-to-PDF), and offers a
  one-click in-app engine installer.
Moniker: prizel
Tags:
  - converter
  - file-converter
  - offline
  - pdf
  - pdf-tools
  - privacy
  - rust
  - tauri
  - ffmpeg
ReleaseNotesUrl: https://github.com/bartutpc/prizel/releases/tag/{tag}
ManifestType: defaultLocale
ManifestVersion: 1.6.0
""",
        encoding="utf-8",
    )
    print(f"Updated Winget manifests in {out_dir}")


def update_aur(
    version: str,
    tag: str,
    deb_name: str,
    deb_sha256: str,
    cli_sha256: str,
) -> None:
    desktop_sha256 = sha256_git_blob(tag, "packaging/linux/prizel-convert.desktop")
    license_sha256 = sha256_git_blob(tag, "LICENSE")
    deb_template = deb_name.replace(version, "${pkgver}")
    pkgbuild_path = AUR_DIR / "PKGBUILD"
    pkgbuild_path.write_text(
        f"""# Maintainer: Prizel Contributors
pkgname=prizel-bin
pkgver={version}
pkgrel=1
pkgdesc='Offline-first native desktop and CLI file converter (56 formats)'
arch=('x86_64')
url='https://github.com/bartutpc/prizel'
license=('MIT')
provides=('prizel')
conflicts=('prizel')
depends=(
  'webkit2gtk-4.1'
  'gtk3'
  'cairo'
  'gdk-pixbuf2'
  'glib2'
  'hicolor-icon-theme'
)
optdepends=(
  'libreoffice-fresh: Office document, spreadsheet, and presentation conversions (DOCX/DOC/ODT/RTF/XLSX/ODS/XLS/PPTX/ODP/PPT)'
  'pandoc-cli: EPUB e-book conversions'
  'poppler: PDF text extraction (pdftotext) and PDF page rendering (pdftoppm)'
  'ffmpeg: Video, audio, GIF, and ASS subtitle conversions'
  'libheif: HEIC/HEIF image decoding (heif-convert)'
  'libavif: AVIF image encoding and decoding (avifenc/avifdec)'
  'unrar: RAR archive extraction'
)
noextract=("prizel-${{pkgver}}-amd64.deb")
source_x86_64=(
  "prizel-${{pkgver}}-amd64.deb::{RELEASE_BASE}/v${{pkgver}}/{deb_template}"
  "prizel-cli-${{pkgver}}::{RELEASE_BASE}/v${{pkgver}}/prizel-linux-x86_64"
  "prizel-convert-${{pkgver}}.desktop::https://raw.githubusercontent.com/bartutpc/prizel/v${{pkgver}}/packaging/linux/prizel-convert.desktop"
  "LICENSE-${{pkgver}}::https://raw.githubusercontent.com/bartutpc/prizel/v${{pkgver}}/LICENSE"
)
sha256sums_x86_64=(
  '{deb_sha256}'
  '{cli_sha256}'
  '{desktop_sha256}'
  '{license_sha256}'
)

package() {{
  local data_tar
  data_tar="$(bsdtar -tf "${{srcdir}}/prizel-${{pkgver}}-amd64.deb" | awk '/^(\\.\\/)?data\\.tar\\./ {{print; exit}}')"
  if [[ -z "${{data_tar}}" ]]; then
    echo "Error: data.tar.* not found inside prizel-${{pkgver}}-amd64.deb" >&2
    return 1
  fi
  bsdtar -O -xf "${{srcdir}}/prizel-${{pkgver}}-amd64.deb" "${{data_tar}}" | bsdtar -C "${{pkgdir}}" -xf -

  install -Dm755 "${{srcdir}}/prizel-cli-${{pkgver}}" "${{pkgdir}}/usr/bin/prizel"
  install -Dm755 "${{srcdir}}/prizel-convert-${{pkgver}}.desktop" "${{pkgdir}}/usr/share/kio/servicemenus/prizel-convert.desktop"
  install -Dm644 "${{srcdir}}/LICENSE-${{pkgver}}" "${{pkgdir}}/usr/share/licenses/${{pkgname}}/LICENSE"
}}
""",
        encoding="utf-8",
    )
    print(f"Updated AUR PKGBUILD at {pkgbuild_path}")

    if shutil.which("makepkg"):
        srcinfo = subprocess.run(
            ["makepkg", "--printsrcinfo"],
            cwd=AUR_DIR,
            check=True,
            capture_output=True,
            text=True,
        ).stdout
        (AUR_DIR / ".SRCINFO").write_text(srcinfo, encoding="utf-8")
        print(f"Regenerated {AUR_DIR / '.SRCINFO'}")
    else:
        print("Skipped .SRCINFO regeneration (makepkg not found)")


def update_scoop(version: str, tag: str, zip_name: str, zip_sha256: str) -> None:
    data = json.loads(SCOOP_PATH.read_text(encoding="utf-8"))
    data["version"] = version
    data["architecture"]["64bit"]["url"] = f"{RELEASE_BASE}/{tag}/{zip_name}"
    data["architecture"]["64bit"]["hash"] = zip_sha256
    SCOOP_PATH.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    print(f"Updated Scoop manifest at {SCOOP_PATH}")


def update_homebrew(version: str, dmg_name: str, dmg_sha256: str) -> None:
    dmg_template = dmg_name.replace(version, "#{version}")
    content = HOMEBREW_PATH.read_text(encoding="utf-8")
    content, n_ver = re.subn(r'^\s*version\s+"[^"]+"', f'  version "{version}"', content, count=1, flags=re.MULTILINE)
    content, n_sha = re.subn(r'^\s*sha256\s+"[^"]+"', f'  sha256 "{dmg_sha256}"', content, count=1, flags=re.MULTILINE)
    content, n_url = re.subn(
        r'^\s*url\s+"[^"]+"',
        f'  url "{RELEASE_BASE}/v#{{version}}/{dmg_template}"',
        content,
        count=1,
        flags=re.MULTILINE,
    )
    if (n_ver, n_sha, n_url) != (1, 1, 1):
        raise ValueError(f"Unexpected Homebrew cask format in {HOMEBREW_PATH}")
    HOMEBREW_PATH.write_text(content, encoding="utf-8")
    print(f"Updated Homebrew Cask at {HOMEBREW_PATH}")


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Update Winget, AUR (prizel-bin), Scoop, and Homebrew Cask manifests from SHA256SUMS.txt."
    )
    parser.add_argument("--version", required=True, help="Release version without leading 'v' (e.g. 1.2.1)")
    parser.add_argument("--sums", required=True, type=pathlib.Path, help="Path to SHA256SUMS.txt")
    parser.add_argument("--tag", default=None, help="Git/release tag (defaults to v<version>)")
    args = parser.parse_args()

    version = args.version.lstrip("v")
    tag = args.tag or f"v{version}"
    sums = parse_sums(args.sums)

    exe = find_asset(
        sums,
        lambda n: n.lower().endswith(".exe") and "setup" in n.lower(),
        "Windows NSIS setup .exe",
    )
    if exe:
        update_winget(version, tag, exe[0], exe[1])
    else:
        print("Warning: No Windows NSIS setup .exe found in SHA256SUMS.txt", file=sys.stderr)

    deb = find_asset(sums, lambda n: n.lower().endswith(".deb"), "Debian/Ubuntu .deb")
    cli = find_asset(sums, lambda n: n == "prizel-linux-x86_64", "Linux CLI binary")
    if deb and cli:
        update_aur(version, tag, deb[0], deb[1], cli[1])
    else:
        print("Warning: Missing .deb or prizel-linux-x86_64 in SHA256SUMS.txt", file=sys.stderr)

    portable_zip = find_asset(
        sums,
        lambda n: n == "prizel-windows-x86_64-portable.zip",
        "Windows portable zip",
    )
    if portable_zip:
        update_scoop(version, tag, portable_zip[0], portable_zip[1])
    else:
        print("Info: prizel-windows-x86_64-portable.zip not found in SHA256SUMS.txt; Scoop manifest unchanged.")

    dmg = find_asset(sums, lambda n: n.lower().endswith(".dmg"), "macOS universal .dmg")
    if dmg:
        update_homebrew(version, dmg[0], dmg[1])
    else:
        print("Info: No macOS .dmg found in SHA256SUMS.txt; Homebrew Cask unchanged.")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
