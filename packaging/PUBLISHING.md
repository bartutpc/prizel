# Publishing Prizel to Package Managers

This guide covers publishing Prizel to **AUR (`prizel-bin`)**, **Winget**, **Scoop**, **Homebrew Cask**, and **crates.io**, and updating manifests for new releases.

## Updating Manifests for a New Release

After tagging and publishing a new GitHub Release (for example `v1.3.1`):

1. Download `SHA256SUMS.txt` from the release page (or via `gh release download v1.3.1 -p SHA256SUMS.txt`).
2. Run:
   ```bash
   python3 packaging/update-manifests.py --version 1.3.1 --sums /path/to/SHA256SUMS.txt
   ```
   This updates:
   - `packaging/winget/manifests/b/bartutpc/Prizel/<version>/` (3 YAML files, uppercase SHA256)
   - `packaging/aur/prizel-bin/PKGBUILD` (and regenerates `.SRCINFO` if `makepkg` is installed)
   - `packaging/scoop/prizel.json` (when `prizel-windows-x86_64-portable.zip` is present in `SHA256SUMS.txt`)
   - `packaging/homebrew/prizel.rb` (when `Prizel_<version>_universal.dmg` is present in `SHA256SUMS.txt`)

---

## 1. AUR (`prizel-bin`)

First verify locally on Arch / CachyOS that the Ubuntu-built `.deb` binary runs cleanly:

```bash
cd packaging/aur/prizel-bin
makepkg -si
```

Once verified, push to your AUR repository (requires an AUR account and registered SSH key):

```bash
git clone ssh://aur@aur.archlinux.org/prizel-bin.git /tmp/prizel-bin-aur
cp packaging/aur/prizel-bin/PKGBUILD packaging/aur/prizel-bin/.SRCINFO /tmp/prizel-bin-aur/
cd /tmp/prizel-bin-aur
git add PKGBUILD .SRCINFO
git commit -m "prizel-bin 1.2.0-1"
git push
```

## 2. Windows Package Manager (Winget)

Fork [`microsoft/winget-pkgs`](https://github.com/microsoft/winget-pkgs), copy `packaging/winget/manifests/b/bartutpc/Prizel/<version>/` into the fork at `manifests/b/bartutpc/Prizel/<version>/`, and open a Pull Request.

On Windows, you can validate the manifests locally before opening the PR:

```powershell
winget validate --manifest packaging\winget\manifests\b\bartutpc\Prizel\1.2.0
```

## 3. Scoop (Windows Portable)

The official Scoop bucket is live at [`bartutpc/scoop-bucket`](https://github.com/bartutpc/scoop-bucket) (`v1.3.1`). Users install with:

```powershell
scoop bucket add prizel https://github.com/bartutpc/scoop-bucket
scoop install prizel
```

For future releases, after running `packaging/update-manifests.py`, copy the updated `packaging/scoop/prizel.json` to `bucket/prizel.json` in `bartutpc/scoop-bucket`, commit, and push.

## 4. crates.io (`prizel-core` and `prizel-cli`)

Log in once with an API token from [crates.io/settings/tokens](https://crates.io/settings/tokens), then publish core first:

```bash
cargo login
cargo publish -p prizel-core --dry-run
cargo publish -p prizel-cli --dry-run

cargo publish -p prizel-core
cargo publish -p prizel-cli
```

Users can then install the CLI with:

```bash
cargo install prizel-cli
```

## 5. Homebrew Cask (macOS Universal)

The official Homebrew tap is live at [`bartutpc/homebrew-tap`](https://github.com/bartutpc/homebrew-tap) (`v1.3.1`, universal `arm64` + `x86_64` `.dmg`). Users install with:

```bash
brew install --cask bartutpc/tap/prizel
```

For future releases, after running `packaging/update-manifests.py`, copy the updated `packaging/homebrew/prizel.rb` to `Casks/prizel.rb` in `bartutpc/homebrew-tap`, commit, and push.

> **macOS Gatekeeper note:** Without an Apple Developer ID / notarization certificate (\$99/year), the `.dmg` is unsigned. Users may need to run `xattr -cr "/Applications/Prizel.app"` once before first launch.
