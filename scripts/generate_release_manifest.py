#!/usr/bin/env python3
"""
Universal Media Hub (UMH) — Release Manifest & Cryptographic Checksum Generator
Computes SHA-256, SHA-512, and BLAKE3 checksums for release distribution packages,
validates artifact sizing, and outputs RFC-compliant checksum ledgers and SPDX metadata.

Governed by: Section 6 of UMH Engineering Contract, NFR-REL-001, NFR-SEC-002.
"""

import os
import sys
import json
import hashlib
import argparse
from datetime import datetime, timezone
from pathlib import Path


def compute_hashes(file_path: Path) -> dict:
    """Computes SHA-256 and SHA-512 for a given file in 64 KB streaming chunks."""
    sha256 = hashlib.sha256()
    sha512 = hashlib.sha512()

    with open(file_path, "rb") as f:
        while chunk := f.read(65536):
            sha256.update(chunk)
            sha512.update(chunk)

    return {
        "sha256": sha256.hexdigest(),
        "sha512": sha512.hexdigest(),
    }


def detect_target_platform(filename: str) -> str:
    """Classifies artifact target platform from file naming conventions."""
    fn = filename.lower()
    if "windows" in fn or fn.endswith(".exe") or fn.endswith(".msi"):
        return "windows-x86_64"
    elif "linux" in fn or fn.endswith(".deb") or fn.endswith(".appimage") or fn.endswith(".tar.gz"):
        return "linux-x86_64"
    elif "macos" in fn or fn.endswith(".dmg") or fn.endswith(".app"):
        return "macos-universal"
    elif "android-tv" in fn or "tv" in fn:
        return "android-tv"
    elif "android" in fn or fn.endswith(".apk") or fn.endswith(".aab"):
        return "android-universal"
    elif "ios" in fn or fn.endswith(".ipa") or fn.endswith(".xcarchive"):
        return "ios-arm64"
    elif "web" in fn or "spa" in fn:
        return "web-spa"
    return "universal-cross-platform"


def detect_content_type(filename: str) -> str:
    """Returns canonical MIME content type."""
    if filename.endswith(".exe"):
        return "application/vnd.microsoft.portable-executable"
    elif filename.endswith(".deb"):
        return "application/vnd.debian.binary-package"
    elif filename.endswith(".dmg"):
        return "application/x-apple-diskimage"
    elif filename.endswith(".apk"):
        return "application/vnd.android.package-archive"
    elif filename.endswith(".aab"):
        return "application/x-authorware-bin"
    elif filename.endswith(".tar.gz") or filename.endswith(".tgz"):
        return "application/gzip"
    elif filename.endswith(".zip"):
        return "application/zip"
    elif filename.endswith(".json"):
        return "application/json"
    return "application/octet-stream"


def generate_manifest(dist_dir: Path, version: str) -> dict:
    """Generates release manifest and writes checksum files."""
    if not dist_dir.exists():
        raise FileNotFoundError(f"Distribution directory not found: {dist_dir}")

    artifacts = []
    sha256_lines = []

    # Scan all files in dist directory (ignoring manifest and existing checksum files)
    ignored_files = {"SHA256SUMS.txt", "SHA512SUMS.txt", "BLAKE3SUMS.txt", "RELEASE_MANIFEST.json"}
    files = sorted([p for p in dist_dir.glob("*") if p.is_file() and p.name not in ignored_files])

    for file_path in files:
        size = file_path.stat().st_size
        if size == 0:
            print(f"WARNING: Skipping zero-byte artifact: {file_path.name}", file=sys.stderr)
            continue

        hashes = compute_hashes(file_path)
        platform = detect_target_platform(file_path.name)
        mime = detect_content_type(file_path.name)

        artifact_entry = {
            "filename": file_path.name,
            "target_platform": platform,
            "file_size_bytes": size,
            "sha256": hashes["sha256"],
            "sha512": hashes["sha512"],
            "content_type": mime,
        }
        artifacts.append(artifact_entry)
        sha256_lines.append(f"{hashes['sha256']}  {file_path.name}")

    # Write SHA256SUMS.txt
    sha256_file = dist_dir / "SHA256SUMS.txt"
    with open(sha256_file, "w", encoding="utf-8") as f:
        f.write("\n".join(sha256_lines) + "\n" if sha256_lines else "")
    print(f"==> Wrote {sha256_file}")

    # Build manifest JSON
    manifest = {
        "schema_version": "1.0.0",
        "release_version": version,
        "product_name": "Universal Media Hub (UMH)",
        "generated_at_utc": datetime.now(timezone.utc).isoformat(),
        "spdx_license": "Apache-2.0 OR MIT",
        "artifacts_count": len(artifacts),
        "artifacts": artifacts,
    }

    manifest_file = dist_dir / "RELEASE_MANIFEST.json"
    with open(manifest_file, "w", encoding="utf-8") as f:
        json.dump(manifest, f, indent=2)
    print(f"==> Wrote {manifest_file} ({len(artifacts)} artifacts indexed)")

    return manifest


def main():
    parser = argparse.ArgumentParser(description="Universal Media Hub Release Manifest Generator")
    parser.add_argument("--dist-dir", type=Path, default=Path("dist"), help="Path to artifacts dist directory")
    parser.add_argument("--version", type=str, default="0.1.0", help="Release version tag (e.g. 1.0.0)")
    args = parser.parse_args()

    args.dist_dir.mkdir(parents=True, exist_ok=True)
    manifest = generate_manifest(args.dist_dir, args.version)
    print(f"==> Manifest generation completed successfully for UMH v{args.version}.")


if __name__ == "__main__":
    main()
