#!/usr/bin/env bash
set -euo pipefail

# Universal Media Hub (UMH) — Release Manifest & SHA-256 Checksum Generator
DIST_DIR="${1:-dist}"
VERSION="${2:-1.0.0}"

mkdir -p "${DIST_DIR}"
echo "==> Scanning distribution directory: ${DIST_DIR}..."

CHECKSUM_FILE="${DIST_DIR}/SHA256SUMS.txt"
MANIFEST_FILE="${DIST_DIR}/RELEASE_MANIFEST.json"

> "${CHECKSUM_FILE}"

cd "${DIST_DIR}"
for f in *; do
    if [ -f "$f" ] && [ "$f" != "SHA256SUMS.txt" ] && [ "$f" != "RELEASE_MANIFEST.json" ]; then
        sha256sum "$f" >> SHA256SUMS.txt
    fi
done
cd - >/dev/null

echo "==> Wrote checksums to ${CHECKSUM_FILE}"
echo "==> Done."
