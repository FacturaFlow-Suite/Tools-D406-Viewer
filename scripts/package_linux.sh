#!/usr/bin/env bash
set -euo pipefail

# Packages D406-Viewer for Linux (.tar.gz with binary, .desktop entry, hicolor icons, and install.sh).
# Usage: ./scripts/package_linux.sh [binary_path] [arch_label]

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
BINARY_PATH="${1:-${ROOT_DIR}/target/release/D406-Viewer}"
ARCH_LABEL="${2:-amd64}"

DIST_DIR="${ROOT_DIR}/dist"
STAGE_NAME="D406-Viewer-linux-${ARCH_LABEL}"
STAGE_DIR="${DIST_DIR}/${STAGE_NAME}"
TAR_OUT="${DIST_DIR}/${STAGE_NAME}.tar.gz"

if [ ! -f "${BINARY_PATH}" ]; then
  echo "Eroare: binarul nu a fost găsit la ${BINARY_PATH}" >&2
  exit 1
fi

rm -rf "${STAGE_DIR}" "${TAR_OUT}"
mkdir -p "${STAGE_DIR}/bin" "${STAGE_DIR}/share/applications" "${STAGE_DIR}/share/icons/hicolor/scalable/apps"

cp "${BINARY_PATH}" "${STAGE_DIR}/bin/D406-Viewer"
chmod +x "${STAGE_DIR}/bin/D406-Viewer"
cp "${ROOT_DIR}/packaging/linux/d406-viewer.desktop" "${STAGE_DIR}/share/applications/d406-viewer.desktop"
cp "${ROOT_DIR}/assets/appicons/svg/d406-viewer.svg" "${STAGE_DIR}/share/icons/hicolor/scalable/apps/d406-viewer.svg"

for sz in 16 24 32 48 64 128 256 512; do
  if [ -f "${ROOT_DIR}/assets/appicons/png/${sz}x${sz}.png" ]; then
    mkdir -p "${STAGE_DIR}/share/icons/hicolor/${sz}x${sz}/apps"
    cp "${ROOT_DIR}/assets/appicons/png/${sz}x${sz}.png" "${STAGE_DIR}/share/icons/hicolor/${sz}x${sz}/apps/d406-viewer.png"
  fi
done

cp "${ROOT_DIR}/LICENSE" "${ROOT_DIR}/TERMS.md" "${ROOT_DIR}/README.md" "${STAGE_DIR}/"

cat > "${STAGE_DIR}/install.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
PREFIX="${1:-$HOME/.local}"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
install -Dm755 "${SCRIPT_DIR}/bin/D406-Viewer" "${PREFIX}/bin/D406-Viewer"
install -Dm644 "${SCRIPT_DIR}/share/applications/d406-viewer.desktop" "${PREFIX}/share/applications/d406-viewer.desktop"
cp -r "${SCRIPT_DIR}/share/icons/"* "${PREFIX}/share/icons/"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${PREFIX}/share/applications" || true
echo "FacturaFlow D406-Viewer instalat în ${PREFIX}"
EOF
chmod +x "${STAGE_DIR}/install.sh"

tar -C "${DIST_DIR}" -czf "${TAR_OUT}" "${STAGE_NAME}"
rm -rf "${STAGE_DIR}"
echo "Creat pachet Linux: ${TAR_OUT}"
