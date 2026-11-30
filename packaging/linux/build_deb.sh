#!/usr/bin/env bash
set -euo pipefail

# Debian package builder for Universal Media Hub Desktop
VERSION="${1:-1.0.0}"
ARCH="${2:-amd64}"
PKG_NAME="universal-media-hub"
BUILD_DIR="dist/deb/${PKG_NAME}_${VERSION}_${ARCH}"

echo "==> Creating Debian package directory structure..."
rm -rf "${BUILD_DIR}"
mkdir -p "${BUILD_DIR}/DEBIAN"
mkdir -p "${BUILD_DIR}/usr/bin"
mkdir -p "${BUILD_DIR}/usr/lib/${PKG_NAME}"
mkdir -p "${BUILD_DIR}/usr/share/applications"
mkdir -p "${BUILD_DIR}/usr/share/icons/hicolor/256x256/apps"

# Generate control file
cat <<EOF > "${BUILD_DIR}/DEBIAN/control"
Package: ${PKG_NAME}
Version: ${VERSION}
Section: video
Priority: optional
Architecture: ${ARCH}
Depends: libc6 (>= 2.31), libgtk-3-0, libmpv1 | libmpv2
Maintainer: Universal Media Hub Project <dev@universalmediahub.io>
Description: Universal Media Hub Desktop Client
 Personal media streaming and universal remote file access platform.
 Connects to self-hosted Hub hosts via direct LAN, remote NAT, overlay mesh,
 or blind zero-knowledge relays.
EOF

# Copy desktop launcher
cp packaging/linux/umh.desktop "${BUILD_DIR}/usr/share/applications/universal-media-hub.desktop"

# Symlink launcher
cat <<'EOF' > "${BUILD_DIR}/usr/bin/universal-media-hub"
#!/bin/bash
exec /usr/lib/universal-media-hub/universal_media_hub "$@"
EOF
chmod +x "${BUILD_DIR}/usr/bin/universal-media-hub"

echo "==> Package skeleton created at ${BUILD_DIR}"
echo "==> Run: dpkg-deb --build --root-owner-group ${BUILD_DIR} dist/${PKG_NAME}_${VERSION}_${ARCH}.deb"
