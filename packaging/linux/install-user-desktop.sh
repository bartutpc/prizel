#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"

USER_BIN_DIR="${HOME}/.local/bin"
USER_APP_DIR="${HOME}/.local/share/applications"
USER_SERVICE_DIR="${HOME}/.local/share/kio/servicemenus"
USER_ICON_DIR="${HOME}/.local/share/icons/hicolor"

MODE="install"
BIN_OVERRIDE=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --uninstall)
      MODE="uninstall"
      shift
      ;;
    --bin)
      if [[ $# -lt 2 ]]; then
        echo "Error: --bin requires a path argument" >&2
        exit 1
      fi
      BIN_OVERRIDE="$2"
      shift 2
      ;;
    -h|--help)
      cat <<'EOF'
Usage: install-user-desktop.sh [--bin <path-to-prizel-desktop>] [--uninstall]

Installs (or removes) Prizel launcher entry, KDE Plasma 6 Dolphin right-click
menu, and hicolor icons under ~/.local/share without sudo.
EOF
      exit 0
      ;;
    *)
      echo "Error: unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

refresh_caches() {
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "${USER_APP_DIR}" >/dev/null 2>&1 || true
  fi
  if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "${USER_ICON_DIR}" >/dev/null 2>&1 || true
  fi
  if command -v kbuildsycoca6 >/dev/null 2>&1; then
    kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
  fi
}

if [[ "${MODE}" == "uninstall" ]]; then
  rm -f "${USER_APP_DIR}/prizel.desktop"
  rm -f "${USER_SERVICE_DIR}/prizel-convert.desktop"
  rm -f "${USER_ICON_DIR}/scalable/apps/prizel.svg"
  rm -f "${USER_ICON_DIR}/32x32/apps/prizel.png"
  rm -f "${USER_ICON_DIR}/128x128/apps/prizel.png"
  rm -f "${USER_ICON_DIR}/256x256/apps/prizel.png"
  rm -f "${USER_ICON_DIR}/512x512/apps/prizel.png"
  rm -f "${USER_BIN_DIR}/prizel-desktop"
  rm -f "${USER_BIN_DIR}/prizel"
  refresh_caches
  echo "Prizel user desktop integration removed."
  exit 0
fi

if [[ -n "${BIN_OVERRIDE}" ]]; then
  if [[ ! -x "${BIN_OVERRIDE}" ]]; then
    echo "Error: specified binary is not executable: ${BIN_OVERRIDE}" >&2
    exit 1
  fi
  TARGET_BIN="$(realpath "${BIN_OVERRIDE}")"
else
  SRC_DESKTOP="${REPO_ROOT}/target/release/prizel-desktop"
  SRC_CLI="${REPO_ROOT}/target/release/prizel"
  if [[ ! -x "${SRC_DESKTOP}" ]]; then
    echo "Error: release binary not found at ${SRC_DESKTOP}" >&2
    echo "Build it first with: cargo build --release -p prizel-desktop -p prizel-cli" >&2
    exit 1
  fi
  mkdir -p "${USER_BIN_DIR}"
  install -Dm755 "${SRC_DESKTOP}" "${USER_BIN_DIR}/prizel-desktop"
  if [[ -x "${SRC_CLI}" ]]; then
    install -Dm755 "${SRC_CLI}" "${USER_BIN_DIR}/prizel"
  fi
  TARGET_BIN="${USER_BIN_DIR}/prizel-desktop"
fi

mkdir -p "${USER_APP_DIR}" "${USER_SERVICE_DIR}"
mkdir -p \
  "${USER_ICON_DIR}/scalable/apps" \
  "${USER_ICON_DIR}/32x32/apps" \
  "${USER_ICON_DIR}/128x128/apps" \
  "${USER_ICON_DIR}/256x256/apps" \
  "${USER_ICON_DIR}/512x512/apps"

install -Dm644 "${REPO_ROOT}/assets/prizel.svg" "${USER_ICON_DIR}/scalable/apps/prizel.svg"
install -Dm644 "${REPO_ROOT}/apps/desktop/src-tauri/icons/32x32.png" "${USER_ICON_DIR}/32x32/apps/prizel.png"
install -Dm644 "${REPO_ROOT}/apps/desktop/src-tauri/icons/128x128.png" "${USER_ICON_DIR}/128x128/apps/prizel.png"
install -Dm644 "${REPO_ROOT}/apps/desktop/src-tauri/icons/128x128@2x.png" "${USER_ICON_DIR}/256x256/apps/prizel.png"
install -Dm644 "${REPO_ROOT}/apps/desktop/src-tauri/icons/icon.png" "${USER_ICON_DIR}/512x512/apps/prizel.png"

# Escape replacement special characters for sed and quote path if it contains spaces
SAFE_BIN="$(printf '%s' "${TARGET_BIN}" | sed 's/[&|\\]/\\&/g')"
if [[ "${TARGET_BIN}" == *" "* ]]; then
  EXEC_LINE="Exec=\"${SAFE_BIN}\" %F"
else
  EXEC_LINE="Exec=${SAFE_BIN} %F"
fi

sed "s|^Exec=prizel-desktop %F$|${EXEC_LINE}|" "${SCRIPT_DIR}/prizel.desktop" \
  > "${USER_APP_DIR}/prizel.desktop"
chmod 644 "${USER_APP_DIR}/prizel.desktop"

sed "s|^Exec=prizel-desktop %F$|${EXEC_LINE}|" "${SCRIPT_DIR}/prizel-convert.desktop" \
  > "${USER_SERVICE_DIR}/prizel-convert.desktop"
chmod 755 "${USER_SERVICE_DIR}/prizel-convert.desktop"

refresh_caches

echo "Installed Prizel desktop entry, icons, and Dolphin context menu."
echo "Executable: ${TARGET_BIN}"
echo "If Dolphin is already open, reopen or press F5 to see 'Convert with Prizel' / 'Prizel ile Dönüştür'."
