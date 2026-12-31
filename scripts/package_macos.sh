#!/usr/bin/env bash
set -euo pipefail

# Packages D406-Viewer into a native macOS .app bundle and .dmg disk image.
# Usage: ./scripts/package_macos.sh [binary_path] [arch_label] [version]

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
BINARY_PATH="${1:-${ROOT_DIR}/target/release/D406-Viewer}"
ARCH_LABEL="${2:-$(uname -m)}"
VERSION="${3:-1.0.0}"
VERSION_CLEAN="${VERSION#v}"

APP_NAME="D406-Viewer.app"
DIST_DIR="${ROOT_DIR}/dist"
APP_DIR="${DIST_DIR}/${APP_NAME}"
DMG_STAGE="${DIST_DIR}/dmg-stage"
DMG_OUT="${DIST_DIR}/D406-Viewer-darwin-${ARCH_LABEL}.dmg"

if [ ! -f "${BINARY_PATH}" ]; then
  echo "Eroare: binarul nu a fost găsit la ${BINARY_PATH}" >&2
  exit 1
fi

rm -rf "${APP_DIR}" "${DMG_STAGE}" "${DMG_OUT}"
mkdir -p "${APP_DIR}/Contents/MacOS" "${APP_DIR}/Contents/Resources"

cp "${BINARY_PATH}" "${APP_DIR}/Contents/MacOS/D406-Viewer"
chmod +x "${APP_DIR}/Contents/MacOS/D406-Viewer"
cp "${ROOT_DIR}/assets/appicons/icon.icns" "${APP_DIR}/Contents/Resources/icon.icns"
sed "s/__VERSION__/${VERSION_CLEAN}/g" "${ROOT_DIR}/packaging/macos/Info.plist" > "${APP_DIR}/Contents/Info.plist"
printf 'APPL????' > "${APP_DIR}/Contents/PkgInfo"

# Ad-hoc code signature so macOS accepts the local bundle cleanly
if command -v codesign >/dev/null 2>&1; then
  codesign --force --deep --sign - "${APP_DIR}" || true
fi

# Create .dmg with Applications drag-to-install link
mkdir -p "${DMG_STAGE}"
cp -R "${APP_DIR}" "${DMG_STAGE}/"
ln -s /Applications "${DMG_STAGE}/Applications"
cp "${ROOT_DIR}/LICENSE" "${ROOT_DIR}/TERMS.md" "${ROOT_DIR}/README.md" "${DMG_STAGE}/"

if command -v hdiutil >/dev/null 2>&1; then
  hdiutil create \
    -volname "FacturaFlow D406-Viewer" \
    -srcfolder "${DMG_STAGE}" \
    -ov \
    -format UDZO \
    "${DMG_OUT}"
  rm -rf "${DMG_STAGE}"
  echo "Creat pachet macOS:"
  echo "  App: ${APP_DIR}"
  echo "  DMG: ${DMG_OUT}"
else
  echo "Creat pachet macOS: ${APP_DIR} (hdiutil indisponibil pentru .dmg)"
fi
