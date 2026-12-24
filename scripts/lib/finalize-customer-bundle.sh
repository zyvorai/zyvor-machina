#!/usr/bin/env bash
# Copyright 2026 Zyvor AI Labs · https://zyvor.dev
# SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

# Finalize customer tarball: license pack and path verification.
# Usage: finalize-customer-bundle.sh <stage> <build-dir> <product> [version]
set -euo pipefail

STAGE="${1:?stage directory}"
BUILD_DIR="${2:?build directory}"
PRODUCT="${3:?product name}"
VERSION="${4:-${V9S_PACKAGE_VERSION:-latest}}"
LIB="${BUILD_DIR}/scripts/lib"

# License pack: LICENSE (hard-fail if missing) and the legal reference docs. A customer bundle must
# never be produced without a LICENSE.
mkdir -p "${STAGE}/legal"
for lic in LICENSE LICENSE.txt; do
  [[ -f "${BUILD_DIR}/${lic}" ]] && cp "${BUILD_DIR}/${lic}" "${STAGE}/${lic}"
done
if [[ ! -f "${STAGE}/LICENSE" && ! -f "${STAGE}/LICENSE.txt" ]]; then
  echo "ERROR: no LICENSE or LICENSE.txt in ${BUILD_DIR} — cannot produce a customer bundle without a LICENSE" >&2
  exit 1
fi
if [[ -d "${BUILD_DIR}/legal" ]]; then
  cp -R "${BUILD_DIR}/legal/." "${STAGE}/legal/"
fi

for tool in verify-bundle-script-paths.sh; do
  [[ -x "${LIB}/${tool}" ]] || { echo "ERROR: missing ${LIB}/${tool}" >&2; exit 1; }
done

chmod +x "${LIB}/verify-bundle-script-paths.sh"
"${LIB}/verify-bundle-script-paths.sh" "${STAGE}"
