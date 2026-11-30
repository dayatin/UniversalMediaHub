#!/usr/bin/env bash
set -euo pipefail

# macOS DMG packaging script for Universal Media Hub Desktop
VERSION="${1:-1.0.0}"
APP_NAME="Universal Media Hub"
APP_PATH="apps/desktop/build/macos/Build/Products/Release/${APP_NAME}.app"
OUTPUT_DIR="dist/installers"
DMG_PATH="${OUTPUT_DIR}/UMH-Desktop-macOS-${VERSION}.dmg"

mkdir -p "${OUTPUT_DIR}"

echo "==> Packaging ${APP_NAME} into ${DMG_PATH}..."

if command -v create-dmg >/dev/null 2>&1; then
    create-dmg \
        --volname "${APP_NAME}" \
        --window-pos 200 120 \
        --window-size 600 400 \
        --icon-size 100 \
        --icon "${APP_NAME}.app" 175 120 \
        --hide-extension "${APP_NAME}.app" \
        --app-drop-link 425 120 \
        "${DMG_PATH}" \
        "${APP_PATH}"
else
    # Fallback to hdiutil
    echo "==> Using hdiutil to create read-only compressed DMG..."
    TMP_DMG="dist/tmp.dmg"
    hdiutil create -volname "${APP_NAME}" -srcfolder "${APP_PATH}" -ov -format UDRW "${TMP_DMG}"
    hdiutil convert "${TMP_DMG}" -format UDZO -imagekey zlib-level=9 -o "${DMG_PATH}"
    rm -f "${TMP_DMG}"
fi

echo "==> DMG created successfully at ${DMG_PATH}"
