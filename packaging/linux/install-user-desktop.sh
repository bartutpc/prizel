#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"

USER_BIN_DIR="${HOME}/.local/bin"
USER_APP_DIR="${HOME}/.local/share/applications"
USER_SERVICE_DIR="${HOME}/.local/share/kio/servicemenus"
USER_ICON_DIR="${HOME}/.local/share/icons/hicolor"
USER_NAUTILUS_DIR="${HOME}/.local/share/nautilus"
USER_NAUTILUS_SCRIPTS_DIR="${USER_NAUTILUS_DIR}/scripts"
USER_NAUTILUS_SCRIPT="${USER_NAUTILUS_SCRIPTS_DIR}/Convert with Prizel"
USER_THUNAR_CONFIG_DIR="${HOME}/.config/Thunar"
USER_THUNAR_UCA="${USER_THUNAR_CONFIG_DIR}/uca.xml"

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

Installs (or removes) Prizel launcher entry, hicolor icons, and file-manager
right-click menus under ~/.local and ~/.config without sudo:
  - KDE Plasma 6 Dolphin (ServiceMenu)
  - GNOME Files / Nautilus (script, when Nautilus is present)
  - XFCE Thunar (custom action in uca.xml, when Thunar is present)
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

update_thunar_uca() {
  local action_mode="$1"
  local target_bin="${2:-}"
  python3 - "${USER_THUNAR_UCA}" "${action_mode}" "${target_bin}" <<'PY'
import os
import pathlib
import sys
import xml.etree.ElementTree as ET

uca_path = pathlib.Path(sys.argv[1])
mode = sys.argv[2]
target_bin = sys.argv[3]
action_id = "prizel-convert-action"

if uca_path.exists():
    tree = ET.parse(uca_path)
    root = tree.getroot()
elif mode == "uninstall":
    sys.exit(0)
else:
    root = ET.Element("actions")
    tree = ET.ElementTree(root)

existing = [
    el
    for el in list(root.findall("action"))
    if (el.findtext("unique-id") or "").strip() == action_id
]
for el in existing:
    root.remove(el)

if mode == "install":
    escaped_bin = target_bin.replace("\\", "\\\\").replace('"', '\\"')
    action = ET.SubElement(root, "action")
    ET.SubElement(action, "icon").text = "prizel"
    ET.SubElement(action, "name").text = "Convert with Prizel"
    ET.SubElement(action, "submenu").text = ""
    ET.SubElement(action, "unique-id").text = action_id
    ET.SubElement(action, "command").text = f'"{escaped_bin}" %F'
    ET.SubElement(action, "description").text = "Open selected files in Prizel"
    ET.SubElement(action, "range").text = "*"
    ET.SubElement(action, "patterns").text = "*"
    for tag in ("audio-files", "image-files", "other-files", "text-files", "video-files"):
        ET.SubElement(action, tag)

uca_path.parent.mkdir(parents=True, exist_ok=True)
if hasattr(ET, "indent"):
    ET.indent(tree, space="  ")
tmp_path = uca_path.with_name(uca_path.name + ".tmp")
tree.write(tmp_path, encoding="utf-8", xml_declaration=True)
os.replace(tmp_path, uca_path)
PY
}

install_nautilus_script() {
  local target_bin="$1"
  mkdir -p "${USER_NAUTILUS_SCRIPTS_DIR}"
  if command -v python3 >/dev/null 2>&1; then
    python3 - "${SCRIPT_DIR}/prizel-nautilus-script.sh" "${USER_NAUTILUS_SCRIPT}" "${target_bin}" <<'PY'
import pathlib
import shlex
import sys

src = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
dst = pathlib.Path(sys.argv[2])
target_bin = sys.argv[3]
needle = 'PRIZEL_BIN="prizel-desktop"'
if needle not in src:
    raise SystemExit(f"Template placeholder not found: {needle}")
dst.write_text(src.replace(needle, f"PRIZEL_BIN={shlex.quote(target_bin)}", 1), encoding="utf-8")
PY
  else
    local safe_bin
    safe_bin="$(printf '%s' "${target_bin}" | sed 's/[&|\\]/\\&/g')"
    sed "s|^PRIZEL_BIN=\"prizel-desktop\"$|PRIZEL_BIN=\"${safe_bin}\"|" \
      "${SCRIPT_DIR}/prizel-nautilus-script.sh" > "${USER_NAUTILUS_SCRIPT}"
  fi
  chmod 755 "${USER_NAUTILUS_SCRIPT}"
}

if [[ "${MODE}" == "uninstall" ]]; then
  rm -f "${USER_APP_DIR}/prizel.desktop"
  rm -f "${USER_SERVICE_DIR}/prizel-convert.desktop"
  rm -f "${USER_NAUTILUS_SCRIPT}"
  if [[ -f "${USER_THUNAR_UCA}" ]] && command -v python3 >/dev/null 2>&1; then
    update_thunar_uca uninstall
  fi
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

INSTALLED_MENUS="KDE Plasma 6 Dolphin"

if command -v nautilus >/dev/null 2>&1 || [[ -d "${USER_NAUTILUS_DIR}" ]]; then
  install_nautilus_script "${TARGET_BIN}"
  INSTALLED_MENUS="${INSTALLED_MENUS}, GNOME Files (Nautilus)"
fi

if (command -v thunar >/dev/null 2>&1 || [[ -f "${USER_THUNAR_UCA}" ]]) && command -v python3 >/dev/null 2>&1; then
  update_thunar_uca install "${TARGET_BIN}"
  INSTALLED_MENUS="${INSTALLED_MENUS}, XFCE Thunar"
fi

refresh_caches

echo "Installed Prizel desktop entry, icons, and context menus: ${INSTALLED_MENUS}."
echo "Executable: ${TARGET_BIN}"
echo "If Dolphin is already open, reopen or press F5 to see 'Convert with Prizel' / 'Prizel ile Dönüştür'."
