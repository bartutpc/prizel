#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"

PKGVER="$(awk -F= '/^pkgver=/{print $2; exit}' "${SCRIPT_DIR}/PKGBUILD")"
if [[ -z "${PKGVER}" ]]; then
  echo "Error: could not read pkgver from ${SCRIPT_DIR}/PKGBUILD" >&2
  exit 1
fi

WORKDIR="$(mktemp -d)"
cleanup() {
  rm -rf "${WORKDIR}"
}
trap cleanup EXIT

git -C "${REPO_ROOT}" archive \
  --format=tar.gz \
  --prefix="prizel-${PKGVER}/" \
  -o "${WORKDIR}/prizel-${PKGVER}.tar.gz" \
  HEAD

cp "${SCRIPT_DIR}/PKGBUILD" "${WORKDIR}/PKGBUILD"

(
  cd "${WORKDIR}"
  makepkg -f
)

cp -f "${WORKDIR}"/*.pkg.tar.zst "${SCRIPT_DIR}/"
echo "Built package(s) in ${SCRIPT_DIR}:"
ls -lh "${SCRIPT_DIR}"/*.pkg.tar.zst
