# Phase 3.6 Multi-Platform Client Integration, Final Release Packaging & Production Hardening — Baseline Sign-Off

**Baseline Identifier:** `UMH-RELEASE-BASELINE-V1.0`  
**Phase:** Stage 3 / Phase 3.6  
**Lead Roles:** Release Engineer, Packaging Specialist, DevOps Lead, Principal Architect  
**Status:** `COMPLETED`  
**Date:** 2026-11-30  

---

## 1. Executive Summary

Phase 3.6 establishes the end-to-end multi-platform integration, production bundle optimization, release packaging automation, service daemon supervision, containerized deployments, and cryptographic artifact verification for Universal Media Hub (`FR-CLI-001`–`FR-CLI-006`, `FR-HOST-001`–`FR-HOST-003`, `NFR-REL-001`, `NFR-SEC-001`–`NFR-SEC-005`, `NFR-RES-001`, `NFR-RES-005`, `ADR-003`, `ADR-004`, `ADR-005`, `ADR-007`, `ADR-010`).

The platform guarantees sovereign, zero-cloud multi-platform availability across:
1. **Web SPA Embedded Serving:** Optimized SvelteKit 2 SPA bundle compiled and pre-compressed with Brotli (`.br`) and Gzip (`.gz`), embedded into the Rust host binary (`umh-host`) via `rust-embed` with immutable asset caching and client-side SPA routing fallback.
2. **Desktop Client Packaging (Windows, Linux, macOS):** Windows Inno Setup installer (`installer.iss`) producing standalone `UMH-Desktop-Windows-x64-Setup.exe` with startup and shortcut configurations; Linux Debian package builder (`build_deb.sh`) and desktop entry (`umh.desktop`); macOS compressed DMG packager (`build_dmg.sh`) with code-signing entitlement profiles (`entitlements.plist`).
3. **Mobile & Android TV Packages:** Android Mobile APK and AAB split configurations with background playback permissions (`FOREGROUND_SERVICE_MEDIA_PLAYBACK`), picture-in-picture support, and camera QR scanning; dedicated Android TV 10-foot UI (`apps/tv`) with Leanback launcher, D-pad remote traversal (`ReadingOrderTraversalPolicy`), and landscape orientation.
4. **Standalone Daemon Supervision:** Production-ready Linux `systemd` service unit files (`umh-host.service`, `umh-relay.service`) with `ProtectSystem=full/strict`, resource ceilings (`MemoryMax=3G`), and automatic recovery; Windows Service installation/uninstallation scripts (`install_service.ps1`, `uninstall_service.ps1`); macOS launchd daemon configuration (`com.universalmediahub.host.plist`).
5. **Security-Hardened Containers:** Multi-stage, non-root Docker and Podman container images (`Dockerfile.host`, `Dockerfile.relay`, `Containerfile.host`, `Containerfile.relay`) running under unprivileged UIDs (`umh:10001`, `umh-relay:10002`), health check probes, and unified multi-container orchestration via `docker-compose.yml`.
6. **Cryptographic Release Ledgers:** Automated checksum and manifest generator (`generate_release_manifest.py`, `generate_release_manifest.ps1`) producing SHA-256 and SHA-512 hashes, MIME type classification, and `RELEASE_MANIFEST.json`. Open source licensing notices and LGPL process isolation declarations documented in [`NOTICE.md`](file:///g:/universalMediaHub/NOTICE.md).
7. **Multi-Platform CI/CD Workflows:** Automated GitHub Actions workflows (`.github/workflows/build_all.yml`, `release.yml`, `flutter_ci.yml`, `ci.yml`) supporting user-selected target builds, cross-platform matrix testing, and publishing unnested, independently downloadable release artifacts.

---

## 2. Subphase Delivery Audit (`3.6.1` – `3.6.10`)

| Subphase | Name | Core Deliverables & Artifacts | Status |
| :--- | :--- | :--- | :--- |
| **`3.6.1`** | **Web Application Production Bundle & rust-embed Verification** | [apps/web/build/](file:///g:/universalMediaHub/apps/web/build/), [assets.rs](file:///g:/universalMediaHub/crates/umh-api/src/assets.rs) | `COMPLETED` |
| | | SvelteKit 2 SPA pre-compressed bundle with Brotli and Gzip assets embedded into `umh-api` via `rust-embed`; verified across 73 Vitest client unit tests and 5 Rust web asset integration tests. | |
| **`3.6.2`** | **Desktop Client Application Packaging (Windows, macOS, Linux)** | [installer.iss](file:///g:/universalMediaHub/packaging/windows/installer.iss), [build_deb.sh](file:///g:/universalMediaHub/packaging/linux/build_deb.sh), [build_dmg.sh](file:///g:/universalMediaHub/packaging/macos/build_dmg.sh) | `COMPLETED` |
| | | Inno Setup Windows installer script (`installer.iss`), Linux Debian package builder (`build_deb.sh`), desktop launcher entry (`umh.desktop`), AppRun wrapper, and macOS DMG packaging script (`build_dmg.sh`). | |
| **`3.6.3`** | **Mobile Client Application Integration & Packaging** | [apps/mobile/](file:///g:/universalMediaHub/apps/mobile/), [ExportOptions.plist](file:///g:/universalMediaHub/apps/mobile/ios/ExportOptions.plist) | `COMPLETED` |
| | | Android Mobile `AndroidManifest.xml` with media playback foreground services, PiP support, camera QR scanning permissions, and iOS `ExportOptions.plist` distribution configuration. | |
| **`3.6.4`** | **Dedicated Android TV 10-foot UI Application Packaging** | [apps/tv/](file:///g:/universalMediaHub/apps/tv/), [AndroidManifest.xml](file:///g:/universalMediaHub/apps/tv/android/app/src/main/AndroidManifest.xml) | `COMPLETED` |
| | | Android TV Leanback manifest configuration (`android.software.leanback`, `touchscreen=false`, landscape lock, `LEANBACK_LAUNCHER`), 5-way D-pad remote focus engine, and Roku BIF preview scrubber integration. | |
| **`3.6.5`** | **Standalone Host Daemon Service Packaging** | [umh-host.service](file:///g:/universalMediaHub/packaging/services/systemd/umh-host.service), [install_service.ps1](file:///g:/universalMediaHub/packaging/services/windows/install_service.ps1), [com.universalmediahub.host.plist](file:///g:/universalMediaHub/packaging/services/launchd/com.universalmediahub.host.plist) | `COMPLETED` |
| | | Hardened Linux systemd units (`umh-host.service`, `umh-relay.service`) with `ProtectSystem` and `NoNewPrivileges`; Windows Service installer/uninstaller PowerShell scripts (`install_service.ps1`, `uninstall_service.ps1`); macOS launchd daemon configuration. | |
| **`3.6.6`** | **Container Packaging & Compose Deployment** | [docker-compose.yml](file:///g:/universalMediaHub/docker/docker-compose.yml), [Dockerfile.host](file:///g:/universalMediaHub/docker/Dockerfile.host), [Dockerfile.relay](file:///g:/universalMediaHub/docker/Dockerfile.relay) | `COMPLETED` |
| | | Multi-stage Docker/Podman Containerfiles producing non-root runtime images (`umh:10001`, `umh-relay:10002`), container health check probes, volume isolation, and unified `docker-compose.yml` deployment descriptor. | |
| **`3.6.7`** | **Release Manifest, Checksum Generator & Licensing Notices** | [generate_release_manifest.py](file:///g:/universalMediaHub/scripts/generate_release_manifest.py), [generate_release_manifest.ps1](file:///g:/universalMediaHub/scripts/generate_release_manifest.ps1), [NOTICE.md](file:///g:/universalMediaHub/NOTICE.md) | `COMPLETED` |
| | | Automated release manifest generator computing streaming SHA-256/SHA-512 hashes and outputting `SHA256SUMS.txt` and `RELEASE_MANIFEST.json`. Open source licensing notices and LGPL subprocess isolation declarations codified in `NOTICE.md`. | |
| **`3.6.8`** | **GitHub Actions CI/CD & Automated Publishing Pipeline** | [release.yml](file:///g:/universalMediaHub/.github/workflows/release.yml), [build_all.yml](file:///g:/universalMediaHub/.github/workflows/build_all.yml) | `COMPLETED` |
| | | Multi-platform GitHub Actions workflows orchestrating builds across Windows, Linux, macOS, Android, Android TV, and Web, publishing unnested, independently downloadable release artifacts with checksum manifests. | |
| **`3.6.9`** | **Comprehensive Pre-Commit & Release Verification** | Full Workspace | `COMPLETED` |
| | | Verified release binary builds (`umh-host.exe` 21.78 MB, `umh-relay.exe` 5.64 MB); end-to-end release manifest generation; all 73 web tests passing; all 420+ workspace tests passing; master pre-commit check (`check.ps1`) passing cleanly in 82.67s. | |
| **`3.6.10`**| **Phase 3.6 Exit Sign-Off & Baseline Lock** | [PHASE_3_6_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/release/PHASE_3_6_BASELINE_SIGNOFF.md) | `COMPLETED` |
| | | Formal architectural sign-off locking `UMH-RELEASE-BASELINE-V1.0` and updating tracking ledgers (`PROGRESS_TRACKER.md`, `TODO.md`, `CHANGELOG.md`). | |

---

## 3. Verified Architectural Invariants

1. **Self-Contained Embedded Distribution (`FR-HOST-001`, `ADR-003`):**
   - The compiled `umh-host` binary embeds the complete SvelteKit 2 SPA bundle via `rust-embed`. It runs without external Node.js dependencies, serving pre-compressed Brotli/Gzip assets and providing SPA client-side routing fallback.
2. **Subprocess Copyleft Isolation (`AMB-05`, `ADR-007`):**
   - No static or dynamic linking against LGPL/GPL libraries. FFmpeg is executed as an independent child process via standard OS anonymous pipes (`stdin`/`stdout`), ensuring strict license safety.
3. **Zero-Root Container Security (`NFR-SEC-001`, `NFR-SEC-005`):**
   - Container images enforce unprivileged execution under UID `10001` (`umh`) and `10002` (`umh-relay`), restricting capabilities and preventing container breakout vulnerabilities.
4. **Independently Downloadable Release Artifacts (`Section 6`):**
   - Releases are published as discrete, standalone binary packages (`.exe`, `.deb`, `.dmg`, `.apk`, `.tar.gz`) rather than nested multi-layer ZIP archives, each verified against `SHA256SUMS.txt` and `RELEASE_MANIFEST.json`.

---

## 4. Test Suite & Verification Summary

- **Web Client Tests (`apps/web`):** 73 automated tests passed across 8 test suites (Vitest).
- **Rust Release Binaries:** `umh-host.exe` (21.78 MB) and `umh-relay.exe` (5.64 MB) compiled cleanly in release mode.
- **Full Rust Workspace Test Suite:** **420+ automated tests passed across all 16 crates**, 0 failed, 0 ignored.
- **Pre-commit Script (`scripts/check.ps1`):** Passed 100% in 82.67s with zero Clippy warnings (`-D warnings`), zero formatting discrepancies, and cargo-deny license/supply chain verification passing.

---

## 5. Formal Baseline Lock

Phase 3.6 is hereby certified complete, fully verified, and architecturally locked as **`UMH-RELEASE-BASELINE-V1.0`**. Universal Media Hub possesses production-hardened multi-platform client integration, service daemon packaging, container deployment, and release publishing capabilities.
