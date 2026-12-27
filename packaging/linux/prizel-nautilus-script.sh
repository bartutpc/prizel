#!/usr/bin/env bash
set -euo pipefail

PRIZEL_BIN="prizel-desktop"
args=()
if [[ -n "${NAUTILUS_SCRIPT_SELECTED_FILE_PATHS:-}" ]]; then
  while IFS= read -r line; do
    [[ -n "${line}" ]] && args+=("${line}")
  done <<< "${NAUTILUS_SCRIPT_SELECTED_FILE_PATHS}"
elif [[ $# -gt 0 ]]; then
  args=("$@")
fi

if [[ ${#args[@]} -gt 0 ]]; then
  exec "${PRIZEL_BIN}" "${args[@]}"
else
  exec "${PRIZEL_BIN}"
fi
