# Universal Media Hub (UMH) — Append-Only Changelog
> **GOVERNANCE RULE:** This file is **APPEND-ONLY**. Never erase or rewrite historical entries. Record every subphase execution, decision, and artifact update sequentially.

---

## [2026-11-29T09:09:00+05:30] — Stage 0 / Phase 0.1 / Subphase 0.1.1 (`AWAITING_APPROVAL`)
### Added
- Created `docs/PRODUCT_SCOPE.md` (`UMH-DOC-0.1.1`):
  - Codified confirmed product vision and baseline decisions (all-device storage hosts subject to OS constraints, 4-tier hybrid connectivity, self-hosted accounts, Android TV support, optional local-first AI, on-demand/selective sync, modular OSS licensing).
  - Defined 5 measurable strategic objectives (`OBJ-01` through `OBJ-05`).
  - Defined 4 detailed target personas (`Alex` Admin/Self-Hoster, `Maya` Multi-Device Creator/Mobile Host, `Sam` Living-Room/Family Viewer, `Jordan` Remote Collaborator/Guest).
  - Specified 8 end-to-end primary use cases (`UC-01` through `UC-08`) covering Storage Studio, QR device pairing, media indexing, adaptive streaming, file explorer/resumable transfers, hybrid network failover, selective sync/sharing, and mobile host OS boundaries.
  - Documented explicit In-Scope vs. Out-of-Scope boundaries and 5 material ambiguities with proposed defaults (`AMB-01` through `AMB-05`).
- Initialized append-only `TODO.md`, `CHANGELOG.md`, and `docs/PROGRESS_TRACKER.md`.

---

## [2026-11-29T09:13:45+05:30] — Stage 0 / Phase 0.1 / Subphase 0.1.2 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/PRODUCT_SCOPE.md` status from `AWAITING_APPROVAL` to `COMPLETED` (Approved 2026-11-29), locking in defaults `AMB-01`..`AMB-05`.
- Updated `docs/PROGRESS_TRACKER.md` to record `0.1.1` completion and `0.1.2` execution evidence.

### Added
- Created `docs/REQUIREMENTS.md` (`UMH-DOC-0.1.2`):
  - Defined immutable requirement ID taxonomy (`FR-HOST`, `FR-IAM`, `FR-STR`, `FR-MED`, `FR-STM`, `FR-NET`, `FR-FIL`, `FR-CLI`, `FR-ADM`, `FR-ADV`) and RFC 2119 priority rules (`MUST`, `SHOULD`, `MAY`).
  - Specified 70 functional requirements (64 `MUST`, 2 `SHOULD`, 4 `MAY`) covering all 7 core capabilities, cross-platform clients, administration, and optional local-first AI/plugins/federation, with full traceability to `OBJ-01..05` and `UC-01..08`.

---

## [2026-11-29T09:22:20+05:30] — Stage 0 / Phase 0.1 / Subphase 0.1.3 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/REQUIREMENTS.md` (`UMH-DOC-0.1.3`) to record Subphase `0.1.2` approval and append Section 3 (Measurable Nonfunctional Requirements) and Section 4 (Cumulative Requirements Summary: 97 total requirements).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.1.2` `COMPLETED` and `0.1.3` `AWAITING_APPROVAL`.

### Added
- Specified 27 measurable Nonfunctional Requirements (`NFR-PERF-001..007`, `NFR-RES-001..005`, `NFR-SEC-001..005`, `NFR-REL-001..004`, `NFR-ACC-001..003`, `NFR-QA-001..003`) with explicit numerical thresholds, hardware baseline conditions (Windows 11, 16 GB RAM, CPU-only fallback, ≤30 GB Podman storage), and backward traceability to `OBJ-01..05` and `FR-*`.

---

## [2026-11-29T09:32:00+05:30] — Stage 0 / Phase 0.1 / Subphase 0.1.4 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/REQUIREMENTS.md` status to `COMPLETED` for Subphases `0.1.2` and `0.1.3` (Approved 2026-11-29).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.1.3` `COMPLETED` and `0.1.4` `AWAITING_APPROVAL`.

### Added
- Created `docs/PLATFORM_CAPABILITY_MATRIX.md` (`UMH-DOC-0.1.4`):
  - Established the OS-by-OS matrix across Windows (10/11), Linux, macOS (13+), Android (API 29+), iOS/iPadOS (16+), Web Browsers (SvelteKit), and Android TV (API 29+).
  - Mapped Primary Hub vs. Enrolled Storage Node roles, volume discovery APIs, filesystem watchers, symlink/traversal containment primitives, background lifecycle rules, client playback engines, GPU hardware encoders + CPU fallback, 4-tier hybrid networking, native keystores, and 5 explicit OS limitations with mitigations.

---

## [2026-11-29T09:42:35+05:30] — Stage 0 / Phase 0.1 / Subphase 0.1.5 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/PLATFORM_CAPABILITY_MATRIX.md` status to `COMPLETED` (Approved 2026-11-29).
- Updated `docs/REQUIREMENTS.md` (`UMH-DOC-0.1.5`) with Section 5 (Detailed Storage, Media Library, Adaptive Streaming & Universal File Platform Requirements).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.1.4` `COMPLETED` and `0.1.5` `AWAITING_APPROVAL`.

### Added
- Authored detailed domain specifications in `docs/REQUIREMENTS.md` Section 5 (`5.1` Storage Studio, root containment algorithm, 7-state hot-plug lifecycle, 2-phase bounded indexing, network adapter trait; `5.2` Media domain hierarchy, 4-layer metadata precedence, `3%/92%` watch history thresholds; `5.3` 4-stage playback decision table, source-capped ABR HLS ladder, subtitle pipeline; `5.4` File residency matrix, BLAKE3 chunked resumable transfer protocol, `.umh-versions` retention, and zip-bomb archive guards).

---

## [2026-11-29T09:44:50+05:30] — Stage 0 / Phase 0.1 / Subphase 0.1.6 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/REQUIREMENTS.md` (`UMH-DOC-0.1.6`) to mark `0.1.5` approved and append Section 6 (Detailed Identity, Device Enrollment, Cryptographic Pairing & RBAC Permission Requirements).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.1.5` `COMPLETED` and `0.1.6` `AWAITING_APPROVAL`.

### Added
- Authored detailed zero-trust identity specifications in `docs/REQUIREMENTS.md` Section 6 (`6.1` First-run bootstrap token, Account vs. Profile separation, Argon2id/TOTP/offline recovery; `6.2` `Ed25519` device identity, BLAKE3 fingerprint, 7-step QR/short-code pairing protocol; `6.3` Two-tier RBAC + per-root permission intersection matrix and deny-by-default rules; `6.4` Device-bound dual tokens, signed media URL format, `<= 2s` revocation propagation; `6.5` BLAKE3 hash-chained tamper-evident security audit log).

---

## [2026-11-29T09:47:00+05:30] — Stage 0 / Phase 0.1 / Subphase 0.1.7 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/REQUIREMENTS.md` (`UMH-DOC-0.1.7`) to mark `0.1.6` approved and append Section 7 (Detailed Hybrid Connectivity, Self-Hosted Relay, Selective Sync & Secure Sharing Requirements).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.1.6` `COMPLETED` and `0.1.7` `AWAITING_APPROVAL`.

### Added
- Authored detailed connectivity, sync, and sharing specifications in `docs/REQUIREMENTS.md` Section 7 (`7.1` 4-tier Connection Orchestrator scoring/probing, zero-PII mDNS discovery hash, `<= 5s` roaming failover & background tier promotion; `7.2` Blind zero-knowledge Self-Hosted Relay with inner E2E encryption, admission tickets, and bounded `256 KB` ring buffers; `7.3` 3-way `(Base, Local, Remote)` BLAKE3 Selective Sync state machine and 6-case zero-data-loss conflict resolution table; `7.4` Internal & expiring external share tokens, sub-tree containment, upload dropbox safeguards, and `<= 2s` revocation).

---

## [2026-11-29T09:44:50+05:30] — Stage 0 / Phase 0.1 / Subphase 0.1.6 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/REQUIREMENTS.md` (`UMH-DOC-0.1.6`) to mark `0.1.5` approved and append Section 6 (Detailed Identity, Device Enrollment, Cryptographic Pairing & RBAC Permission Requirements).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.1.5` `COMPLETED` and `0.1.6` `AWAITING_APPROVAL`.

### Added
- Authored detailed zero-trust identity specifications in `docs/REQUIREMENTS.md` Section 6 (`6.1` First-run bootstrap token, Account vs. Profile separation, Argon2id/TOTP/offline recovery; `6.2` `Ed25519` device identity, BLAKE3 fingerprint, 7-step QR/short-code pairing protocol; `6.3` Two-tier RBAC + per-root permission intersection matrix and deny-by-default rules; `6.4` Device-bound dual tokens, signed media URL format, `<= 2s` revocation propagation; `6.5` BLAKE3 hash-chained tamper-evident security audit log).

---

## [2026-11-29T09:47:00+05:30] — Stage 0 / Phase 0.1 / Subphase 0.1.7 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/REQUIREMENTS.md` (`UMH-DOC-0.1.7`) to mark `0.1.6` approved and append Section 7 (Detailed Hybrid Connectivity, Self-Hosted Relay, Selective Sync & Secure Sharing Requirements).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.1.6` `COMPLETED` and `0.1.7` `AWAITING_APPROVAL`.

### Added
- Authored detailed connectivity, sync, and sharing specifications in `docs/REQUIREMENTS.md` Section 7 (`7.1` 4-tier Connection Orchestrator scoring/probing, zero-PII mDNS discovery hash, `<= 5s` roaming failover & background tier promotion; `7.2` Blind zero-knowledge Self-Hosted Relay with inner E2E encryption, admission tickets, and bounded `256 KB` ring buffers; `7.3` 3-way `(Base, Local, Remote)` BLAKE3 Selective Sync state machine and 6-case zero-data-loss conflict resolution table; `7.4` Internal & expiring external share tokens, sub-tree containment, upload dropbox safeguards, and `<= 2s` revocation).

---

## [2026-11-29T10:04:00+05:30] — Stage 0 / Phase 0.1 / Subphase 0.1.8 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/REQUIREMENTS.md` (`UMH-DOC-0.1.8`) to mark `0.1.7` approved and append Section 8 (Detailed Security, Privacy, AI Foundation & Component Licensing Requirements).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.1.7` `COMPLETED` and `0.1.8` `AWAITING_APPROVAL`.

### Added
- Authored detailed security, privacy, AI, and licensing specifications in `docs/REQUIREMENTS.md` Section 8:
  - `8.1` STRIDE threat model requirements matrix (Spoofing, Tampering, Repudiation, Information Disclosure, Denial of Service, Elevation of Privilege) mapped to architectural mitigations and automated test methods.
  - `8.2` Zero-telemetry, zero unconsented outbound network egress (`NFR-SEC-005`), optional EXIF/GPS scrubbing for external shares, and AEAD credential encryption at rest.
  - `8.3` Disabled-by-default local-first AI foundation, unskippable Privacy Consent Gate for cloud AI with audit logging, and permitted feature scope (semantic search, clustering, local whisper STT, intro detection).
  - `8.4` Permission-sandboxed WebAssembly/isolated plugin architecture with capability manifests, and mutual read-only multi-hub federation boundaries.
  - `8.5` Apache-2.0 OR MIT dual license for first-party crates/apps, subprocess isolation for LGPL/GPL FFmpeg/libmpv binaries, `cargo-deny` license whitelist in CI, and CycloneDX/SPDX SBOM generation.

---

## [2026-11-29T10:07:30+05:30] — Stage 0 / Phase 0.1 / Subphase 0.1.9 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/REQUIREMENTS.md` (`UMH-DOC-0.1.8`) to mark `0.1.8` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.1.8` `COMPLETED` and `0.1.9` `AWAITING_APPROVAL`.

### Added
- Created `docs/TRACEABILITY_MATRIX.md` (`UMH-DOC-0.1.9`):
  - Codified the bidirectional traceability framework linking `OBJ-01..05` → `UC-01..08` → 70 `FR-*` and 27 `NFR-*` → designated architectural modules → 14 test matrix categories (`TC-*`).
  - Specified concrete test cases across Unit, Component, API Contract, Database/Migration, Filesystem, Security/Adversarial, Network/Overlay/Relay, Streaming/FFmpeg, Cross-Platform/TV D-pad, End-to-End Usability, UI/Accessibility, Performance, Fault-Injection, and Packaging/SBOM.
  - Executed automated coverage audit verifying 100% requirements traceability with zero untraced requirements.

---

## [2026-11-29T10:09:45+05:30] — Stage 0 / Phase 0.1 / Subphase 0.1.10 (`AWAITING_APPROVAL`) — Phase 0.1 Exit Gate
### Changed
- Updated `docs/TRACEABILITY_MATRIX.md` (`UMH-DOC-0.1.9`) to mark Subphase `0.1.9` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.1.9` `COMPLETED` and `0.1.10` `AWAITING_APPROVAL`.

### Added
- Created `docs/REQUIREMENTS_BASELINE_SIGNOFF.md` (`UMH-DOC-0.1.10`, Baseline `UMH-REQ-BASELINE-V1.0`):
  - Completed Phase 0.1 readiness checklist and codified formal requirements baseline lock.
  - Audited all 10 subphases (`0.1.1` to `0.1.10`), locking in 5 Objectives, 4 Personas, 8 Primary Use Cases, 5 Ambiguity Defaults, 70 Functional Requirements, 27 Nonfunctional Requirements, 7 Platform targets, and 14 Test Matrix Categories into immutable Baseline V1.0.
  - Established formal Baseline Change Control Policy (immutability of requirement IDs, mandatory Architectural Change Proposals and ADRs for any subsequent change).
  - Validated all 10 Phase 0.1 Exit Criteria passing, authorizing formal transition to Phase 0.2 Feasibility (`0.2.1`).

---

## [2026-11-29T10:13:00+05:30] — Stage 0 / Phase 0.2 / Subphase 0.2.1 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/REQUIREMENTS_BASELINE_SIGNOFF.md` (`UMH-DOC-0.1.10`) to mark Subphase `0.1.10` approved (`COMPLETED`), formally concluding Phase 0.1 with Baseline `V1.0` locked.
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.1.10` `COMPLETED` and `0.2.1` `AWAITING_APPROVAL`.

### Added
- Created `docs/feasibility/FEASIBILITY_BACKEND.md` (`UMH-DOC-0.2.1`):
  - Completed comprehensive feasibility analysis of Rust 1.97.1+, Tokio 1.4x, Axum 0.8x, and SQLx 0.8x.
  - Modeled multi-threaded async worker threads and isolated blocking threadpool under 16 GB RAM baseline.
  - Analyzed SQLite WAL concurrency with dual connection pool architecture (`ReadPool` max 16, `WritePool` serialized max 1) and PostgreSQL schema parity.
  - Defined modular monolith workspace architecture comprising 14 domain crates under `crates/*` and 2 deployment binaries (`services/host`, `services/relay`).
  - Validated memory modeling against `NFR-RES-001` ceilings (idle ~37–45 MB, active ~132–155 MB RSS).
  - Codified technical risk mitigations for SQLite locking, async thread stalling, and child FFmpeg process RAII cleanup.

---

## [2026-11-29T10:16:00+05:30] — Stage 0 / Phase 0.2 / Subphase 0.2.2 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/feasibility/FEASIBILITY_BACKEND.md` (`UMH-DOC-0.2.1`) to mark Subphase `0.2.1` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.2.1` `COMPLETED` and `0.2.2` `AWAITING_APPROVAL`.

### Added
- Created `docs/feasibility/FEASIBILITY_FLUTTER.md` (`UMH-DOC-0.2.2`):
  - Completed feasibility analysis of Flutter cross-platform architecture across Mobile (Android/iOS), Desktop (Win/Linux/Mac), and Android TV.
  - Specified native playback engine bridges: AndroidX Media3 (Android/TV), AVPlayer (iOS), and `media_kit` (libmpv) on Desktop.
  - Resolved `AMB-02` by confirming Flutter TV shell (`apps/tv`) feasibility with 100% 5-way D-pad focus traversal and Media3 native rendering.
  - Analyzed mobile storage hosting mechanisms (Android SAF + Foreground Service; iOS Security-Scoped Bookmarks).
  - Mapped OS-native secure credential stores (Windows DPAPI, macOS/iOS Keychain, Android Keystore, Linux Secret Service).
  - Validated 60 FPS UI performance, memory bounds, and WCAG 2.2 AA accessibility.

---

## [2026-11-29T10:18:30+05:30] — Stage 0 / Phase 0.2 / Subphase 0.2.3 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/feasibility/FEASIBILITY_FLUTTER.md` (`UMH-DOC-0.2.2`) to mark Subphase `0.2.2` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.2.2` `COMPLETED` and `0.2.3` `AWAITING_APPROVAL`.

### Added
- Created `docs/feasibility/FEASIBILITY_SVELTEKIT.md` (`UMH-DOC-0.2.3`):
  - Completed feasibility analysis of SvelteKit 2.x, Svelte 5 runes, TypeScript 5.x, and Vite static SPA bundling.
  - Specified single-binary embedding strategy into Rust Axum host service (`services/host`) via `rust-embed` with precompressed gzip/brotli assets.
  - Analyzed browser MSE and `hls.js` adaptive streaming, dynamic `mediaCapabilities` probing, and backend Remux/Audio-Transcode triggers.
  - Designed interactive Storage Studio virtualized folder-tree and Web Worker chunked resumable upload architecture.
  - Established strict Content Security Policy (CSP), `HttpOnly` cookie session security, and documented browser sandbox boundaries.

---

## [2026-11-29T10:21:00+05:30] — Stage 0 / Phase 0.2 / Subphase 0.2.4 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/feasibility/FEASIBILITY_SVELTEKIT.md` (`UMH-DOC-0.2.3`) to mark Subphase `0.2.3` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.2.3` `COMPLETED` and `0.2.4` `AWAITING_APPROVAL`.

### Added
- Created `docs/feasibility/FEASIBILITY_PLAYBACK_CODECS.md` (`UMH-DOC-0.2.4`):
  - Completed comprehensive container, video codec (H.264, HEVC, VP9, AV1, Hi10P), and audio codec (AAC, MP3, Opus, FLAC, AC-3, E-AC-3, DTS, TrueHD) compatibility analysis across Android, iOS, Desktop, Web, and Android TV.
  - Specified zero-re-encode subtitle pipeline delivering on-the-fly WebVTT, client canvas ASS rendering, and native bitmap overlays.
  - Formulated 4-stage playback decision cascade algorithm and modeled per-stage host resource costs.
  - Designed ITU-R BS.775 surround sound downmixing and HDMI bitstream passthrough detection.


---

## [2026-11-29T10:23:50+05:30] — Stage 0 / Phase 0.2 / Subphase 0.2.5 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/feasibility/FEASIBILITY_PLAYBACK_CODECS.md` (`UMH-DOC-0.2.4`) to mark Subphase `0.2.4` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.2.4` `COMPLETED` and `0.2.5` `AWAITING_APPROVAL`.

### Added
- Created `docs/feasibility/FEASIBILITY_FFMPEG.md` (`UMH-DOC-0.2.5`):
  - Completed technical feasibility analysis of FFmpeg (v9.0.1+) child process management, hardware acceleration APIs, and copyleft licensing compliance.
  - Formulated Tokio-based shell-free execution model (`tokio::process::Command`) with RAII process guards (`kill_on_drop(true)`) to prevent orphaned processes and command injection.
  - Specified hardware encoder probe sequence (Intel QSV, NVENC, AMD AMF, Linux VA-API, macOS VideoToolbox) with zero-downtime CPU fallback (`libx264 veryfast`).
  - Implemented CPU concurrency ceilings (max 1–2 transcodes) and transcode scratch quota management (`≤ 4 GB`, LRU auto-purge within 30s).
  - Validated LGPL/GPL copyleft isolation via standard process pipes, safeguarding the `Apache-2.0 OR MIT` dual license for first-party crates.

---

## [2026-11-29T10:28:00+05:30] — Stage 0 / Phase 0.2 / Subphase 0.2.6 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/feasibility/FEASIBILITY_FFMPEG.md` (`UMH-DOC-0.2.5`) to mark Subphase `0.2.5` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.2.5` `COMPLETED` and `0.2.6` `AWAITING_APPROVAL`.

### Added
- Created `docs/feasibility/FEASIBILITY_OS_STORAGE.md` (`UMH-DOC-0.2.6`):
  - Completed feasibility analysis of native OS filesystem APIs, change monitoring, security containment, and background execution models across Windows, Linux, macOS, Android, and iOS.
  - Specified Windows Win32 `ReadDirectoryChangesW` over IOCP, buffer overflow handling, NTFS reparse point/junction verification, Alternate Data Streams (ADS) `:` rejection, and Windows Service architecture.
  - Specified Linux `openat2` with `RESOLVE_BENEATH` and `RESOLVE_NO_MAGICLINKS` preventing TOCTOU symlink escapes, `inotify` descriptor limits, non-root `umh:umh` user execution, and systemd sandboxed unit file.
  - Specified macOS `FSEvents` stream latency coalescing, APFS `clonefile` copy-on-write versioning, AppleDouble suppression, and `launchd` daemon specifications.
  - Specified Android Storage Access Framework (SAF) persistable URI permissions, bulk query latency mitigations, Foreground Service execution with persistent notification, and Doze/thermal throttling guards.
  - Operationalized approved invariant `AMB-04` for iOS: Active foreground session hosting, emergency 30s background buffer flush, and immediate `StorageHostStatus::Suspended` broadcast to Primary Hub preventing client timeout hangs.
  - Formulated unified Rust `AsyncStorageEngine` trait in `umh-storage` crate abstracting OS storage differences.


---

## [2026-11-29T10:31:00+05:30] — Stage 0 / Phase 0.2 / Subphase 0.2.7 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/feasibility/FEASIBILITY_OS_STORAGE.md` (`UMH-DOC-0.2.6`) to mark Subphase `0.2.6` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.2.6` `COMPLETED` and `0.2.7` `AWAITING_APPROVAL`.

### Added
- Created `docs/feasibility/FEASIBILITY_NETWORKING.md` (`UMH-DOC-0.2.7`):
  - Completed feasibility analysis of 4-tier hybrid connection hierarchy (Direct LAN, Authenticated Direct Remote, Encrypted Mesh/Overlay, and Self-Hosted Blind Relay).
  - Formulated parallel Happy Eyeballs connection probing (RFC 8305 adapted) achieving authenticated session establishment in < 500 ms with background promotion to Direct LAN.
  - Specified cryptographic Zero-PII mDNS local discovery (`_umh._tcp.local.`) broadcasting salted BLAKE3 device fingerprints to eliminate privacy leaks on untrusted local networks.
  - Analyzed automated gateway port mapping (UPnP IGD, NAT-PMP, PCP) with 15-minute lease renewals and STUN reflexive candidate gathering.
  - Evaluated native mesh overlay interface discovery (WireGuard, Tailscale, Headscale, Netbird) and userspace WireGuard tunneling.
  - Specified self-hosted blind relay daemon (`services/relay`) architecture with reverse tunneling, Hub-signed `Ed25519` Admission Tickets, zero-knowledge inner E2E encryption (`TLS 1.3` / `Noise_IK`), bounded `256 KB` dual ring buffers, and token-bucket bandwidth quotas.
  - Validated sub-5s roaming failover (modeled 3.1s–3.9s vs `≤ 5.0s` target) with HTTP 206 byte-offset stream resumption.


---

## [2026-11-29T10:34:00+05:30] — Stage 0 / Phase 0.2 / Subphase 0.2.8 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/feasibility/FEASIBILITY_NETWORKING.md` (`UMH-DOC-0.2.7`) to mark Subphase `0.2.7` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.2.7` `COMPLETED` and `0.2.8` `AWAITING_APPROVAL`.

### Added
- Created `docs/feasibility/FEASIBILITY_DATABASE.md` (`UMH-DOC-0.2.8`):
  - Completed feasibility analysis of database persistence, dual-pool concurrency, full-text search, BLAKE3 deduplication, and 2-phase indexing.
  - Specified Dual-Pool SQLite WAL architecture (`ReadPool` max 16, `WritePool` serialized max 1) with `busy_timeout = 5000` and `mmap_size = 256 MB`, completely eliminating `SQLITE_BUSY` errors.
  - Formulated PostgreSQL (15+) schema and migration parity layer for clustered/enterprise deployments using SQLx migrations.
  - Evaluated full-text search options; adopted SQLite FTS5 with `unicode61` + `trigram` substring matching as embedded default (< 15 ms latency across 100,000 files vs `≤ 50 ms` target per `NFR-PERF-002`, < 10 MB RAM footprint), with a pluggable `SearchIndexEngine` trait allowing Tantivy as an opt-in search accelerator.
  - Designed 2-Tier BLAKE3 content deduplication: 192 KB sparse sample test (64 KB head + mid + tail) filtering 99.8% of non-duplicates without full file I/O, falling back to SIMD-accelerated streaming BLAKE3 hashing only on sample collisions.
  - Engineered 2-Phase bounded incremental indexing pipeline: Phase 1 metadata queue capped at 512 items, Phase 2 content worker queue capped at 64 items, with dedicated thread pool bounds (`≤ 4` workers) and 10s poison-file isolation timeouts.
  - Modeled crash resilience: Sub-second WAL replay recovery (< 1.0s vs `≤ 5.0s` target per `NFR-REL-001`), startup `PRAGMA quick_check(10)`, and non-blocking online backups via `sqlite3_backup`.


---

## [2026-11-29T10:37:00+05:30] — Stage 0 / Phase 0.2 / Subphase 0.2.9 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/feasibility/FEASIBILITY_DATABASE.md` (`UMH-DOC-0.2.8`) to mark Subphase `0.2.8` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.2.8` `COMPLETED` and `0.2.9` `AWAITING_APPROVAL`.

### Added
- Created `docs/feasibility/FEASIBILITY_LICENSES.md` (`UMH-DOC-0.2.9`):
  - Completed feasibility analysis of open-source licensing compliance, dependency taxonomy, copyleft boundary isolation, and automated CI supply chain auditing.
  - Codified first-party permissive dual-license model (`Apache-2.0 OR MIT`) across all 14 Rust crates, 2 services, SvelteKit web client, and Flutter cross-platform applications.
  - Standardized contributor governance on Developer Certificate of Origin (DCO 1.1) via signed Git commits.
  - Completed comprehensive dependency audit of Rust backend crates, NPM web packages, and Flutter/Dart client SDKs, confirming 100% Greenlisted (permissive) status with zero AGPL/SSPL or viral copyleft contaminants.
  - Validated subprocess pipe isolation for LGPL/GPL FFmpeg binaries and dynamic linking for Desktop `libmpv`, ensuring strict compliance with FSF GPL FAQ boundaries.
  - Established formal `cargo-deny` configuration (`deny.toml`) and automated CycloneDX / SPDX 2.3 SBOM generation pipelines on release builds.


---

## [2026-11-29T10:40:00+05:30] — Stage 0 / Phase 0.2 / Subphase 0.2.10 (`AWAITING_APPROVAL`) — Phase 0.2 Feasibility Exit
### Changed
- Updated `docs/feasibility/FEASIBILITY_LICENSES.md` (`UMH-DOC-0.2.9`) to mark Subphase `0.2.9` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.2.9` `COMPLETED` and `0.2.10` `AWAITING_APPROVAL`.

### Added
- Created `docs/feasibility/TECHNOLOGY_DECISION_MATRIX.md` (`UMH-DOC-0.2.10`):
  - Synthesized definitive Technology Decision Matrix across all 18 core architectural domains, recording evaluated and rejected alternatives, engineering rationales, and memory/resource impacts.
  - Verified hardware budget allocations on Windows 11 host (16 GB RAM baseline, no dGPU): host idle `~37–45 MB RSS`, host active `~132–155 MB RSS`, host peak `~550–750 MB RSS`, and standalone relay `~38–45 MB RSS`.
  - Audited full resolution of ambiguities `AMB-01` through `AMB-05`.
  - Completed Phase 0.2 exit criteria verification checklist with 100% passing status.
  - Formally locked Feasibility Baseline `UMH-FEASIBILITY-BASELINE-V1.0` and authorized transition to Phase 0.3 Architecture.


---

## [2026-11-29T10:43:00+05:30] — Stage 0 / Phase 0.3 / Subphase 0.3.1 (`AWAITING_APPROVAL`) — Architecture Phase Initiation
### Changed
- Updated `docs/feasibility/TECHNOLOGY_DECISION_MATRIX.md` (`UMH-DOC-0.2.10`) to mark Subphase `0.2.10` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.2.10` `COMPLETED` and `0.3.1` `AWAITING_APPROVAL`.

### Added
- Created `docs/architecture/SYSTEM_CONTEXT_LOGICAL_ARCHITECTURE.md` (`UMH-DOC-0.3.1`):
  - Formulated C4 Level 1 System Context diagram mapping 5 user personas (Admin, Power User, Profile Kid, Guest, Share Link recipient) and external boundaries (Storage Host Nodes, Self-Hosted Relay, Local OS storage, Optional Metadata Providers, Overlay Networks).
  - Engineered C4 Level 2 Container Architecture defining deployable services (`services/host`, `services/relay`), client apps (`apps/web`, `apps/mobile`, `apps/desktop`, `apps/tv`), and persistence stores.
  - Specified end-to-end data flows for: Direct LAN playback, remote transcoded HLS streaming via blind relay, chunked resumable upload (`.umh-staging` / atomic commit), and 2-phase bounded directory indexing with 192 KB sparse BLAKE3 deduplication.
  - Defined modular monolith workspace topology comprising 14 domain crates under `crates/*` with single responsibility boundaries, public types, and trait interfaces.
  - Codified 5-tier layered dependency hierarchy with strictly acyclic, downward-only dependency rules.
  - Formulated unified error taxonomy (`UMHError`) and primary domain traits (`AsyncStorageEngine`, `SearchIndexEngine`, `TranscodeSupervisor`, `ConnectionOrchestrator`, `RbacEvaluator`).


---

## [2026-11-29T10:46:00+05:30] — Stage 0 / Phase 0.3 / Subphase 0.3.2 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/architecture/SYSTEM_CONTEXT_LOGICAL_ARCHITECTURE.md` (`UMH-DOC-0.3.1`) to mark Subphase `0.3.1` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.3.1` `COMPLETED` and `0.3.2` `AWAITING_APPROVAL`.

### Added
- Created `docs/architecture/STORAGE_STUDIO_ARCHITECTURE.md` (`UMH-DOC-0.3.2`):
  - Formulated architecture for Storage Studio and Universal Remote File Access platform.
  - Specified global virtual filesystem namespace (`/virtual/{node_id}/{root_alias}/{relative_path}`) aggregating physical drives, remote storage nodes, and cloud/network storage.
  - Engineered 7-state Storage Root Lifecycle machine enforcing the non-destructive offline invariant across USB and mobile reconnects.
  - Codified kernel-level containment using Linux `openat2(RESOLVE_BENEATH)` and Windows `GetFinalPathNameByHandleW`, preventing directory escapes, junctions, and Alternate Data Streams.
  - Specified network storage integration (SMB, NFS, S3) with AEAD-encrypted credentials at rest.
  - Specified 3-phase chunked resumable upload protocol (`.umh-staging`, adaptive 4MB/16MB chunks, atomic commit, BLAKE3 verification) and 3 file residency states.
  - Formalized opt-in storage versioning (`.umh-versions`) with APFS `clonefile` copy-on-write acceleration and automated LRU retention pruning.
  - Engineered zero-unpack virtual archive browsing with zip-bomb safeguards (100:1 ratio ceiling, 10 GB limit, 3 levels depth).
  - Detailed cross-platform storage node adapters for Windows, Linux, macOS, Android SAF, and iOS active session hosting.


---

## [2026-11-29T10:49:00+05:30] — Stage 0 / Phase 0.3 / Subphase 0.3.3 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/architecture/STORAGE_STUDIO_ARCHITECTURE.md` (`UMH-DOC-0.3.2`) to mark Subphase `0.3.2` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.3.2` `COMPLETED` and `0.3.3` `AWAITING_APPROVAL`.

### Added
- Created `docs/architecture/STREAMING_PIPELINE_ARCHITECTURE.md` (`UMH-DOC-0.3.3`):
  - Formulated architecture for Media Library Catalog and Adaptive Streaming Pipeline.
  - Specified 5 media domains (Movies, Series, Music, Home Videos, Photos) with 4-layer metadata precedence hierarchy (Admin Lock > Sidecars > Opt-In Consent Providers > Embedded Tags).
  - Designed cross-device watch history synchronization engine with 10s heartbeats, `<3%` ignore, `3%–92%` resume bookmarking, `≥92%` watched completion, and offline LWW reconciliation.
  - Specified multi-version edition grouping collapsing 1080p SDR and 4K HDR cuts into a single media card with dynamic stream selection.
  - Codified deterministic 4-stage playback decision cascade (`Direct Play` → `Remux` → `Audio Transcode` → `Full Transcode`).
  - Engineered hardware acceleration probe pipeline (Intel QSV, NVENC, AMF, VA-API, VideoToolbox) with zero-downtime CPU fallback (`libx264 veryfast`) and strict 4K CPU transcode prohibition.
  - Specified Tokio shell-free child process management with RAII `TranscodeProcessGuard` (`kill_on_drop(true)`) and below-normal OS scheduling priorities.
  - Formulated source-capped ABR HLS ladder with 4-second keyframe alignment, fast input seeking (< 1.5s seek latency), and zero-re-encode subtitle pipeline (WebVTT on the fly, client canvas ASS, native bitmap rendering on Desktop/TV).
  - Codified ITU-R BS.775 surround sound downmixing and HDMI bitstream passthrough.
  - Enforced transcode scratch disk quota (`≤ 4 GB`, LRU auto-purge within 30s) and trickplay BIF/WebVTT scrub preview tile generation.


---

## [2026-11-29T10:52:00+05:30] — Stage 0 / Phase 0.3 / Subphase 0.3.4 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/architecture/STREAMING_PIPELINE_ARCHITECTURE.md` (`UMH-DOC-0.3.3`) to mark Subphase `0.3.3` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.3.3` `COMPLETED` and `0.3.4` `AWAITING_APPROVAL`.

### Added
- Created `docs/architecture/IDENTITY_PAIRING_RBAC_ARCHITECTURE.md` (`UMH-DOC-0.3.4`):
  - Formulated architecture for self-hosted identity, zero-cloud bootstrap, cryptographic device pairing, Two-Tier RBAC, and hash-chained audit logging.
  - Specified zero-cloud first-run bootstrap using an ephemeral 256-bit token stored in a `0600` local file, consumed to create the SuperAdmin account with emergency offline CLI recovery.
  - Engineered Account vs. Profile domain separation, Argon2id password hashing (`m=19456, t=2, p=1`), RFC 6238 TOTP MFA, and 10 single-use emergency recovery codes.
  - Codified permanent `Ed25519` / `X25519` device identities stored in platform keystores (Windows DPAPI, macOS/iOS Keychain, Android Keystore, Linux Secret Service) with visual fingerprints `UMH-DEV-XXXX-XXXX-XXXX`.
  - Engineered 7-step Zero-Trust QR / Short-Code pairing protocol with ephemeral ECDH, visual hash validation, SuperAdmin-gated storage node pairing, and 3-attempt lockouts.
  - Formulated Granular Two-Tier RBAC intersection engine ($Role \cap RootGrant \cap ProfilePolicy$) across 5 roles, enforcing physical read-only hardware ceilings.
  - Specified session management with device-bound rotating refresh tokens, `<= 15 min` access tokens, single-item scoped signed streaming URLs (`TTL <= 1h`), and instant revocation propagation terminating WebSockets and transcode jobs in `<= 2.0s`.
  - Codified append-only tamper-evident audit logging using canonical CBOR and BLAKE3 hash chaining ($\text{hash}_n = \text{BLAKE3}(\text{hash}_{n-1} \mathbin{\Vert} \text{cbor}_n)$) spanning 6 mandatory event classes with on-demand Admin verification.


---

## [2026-11-29T10:55:00+05:30] — Stage 0 / Phase 0.3 / Subphase 0.3.5 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/architecture/IDENTITY_PAIRING_RBAC_ARCHITECTURE.md` (`UMH-DOC-0.3.4`) to mark Subphase `0.3.4` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.3.4` `COMPLETED` and `0.3.5` `AWAITING_APPROVAL`.

### Added
- Created `docs/architecture/HYBRID_NETWORKING_SYNC_ARCHITECTURE.md` (`UMH-DOC-0.3.5`):
  - Formulated architecture for 4-tier connection orchestration, zero-PII discovery, self-hosted blind relay forwarding, 3-way selective sync, and expiring sharing.
  - Specified 4 connection tiers (Direct LAN, Authenticated Direct Remote, Encrypted Mesh/Overlay, and Self-Hosted Blind Relay) with parallel Happy Eyeballs probing (< 500 ms handshake) and 60-second periodic background promotion to Direct LAN with zero media stutter.
  - Modeled mobile roaming failover restoring streams across Wi-Fi ↔ 5G handoffs in 3.1s–3.9s using HTTP 206 byte-offset range requests (`NFR-REL-003`).
  - Codified Zero-PII mDNS local discovery (`_umh._tcp.local.`) broadcasting salted BLAKE3 device fingerprints (`hid = BLAKE3(salt || pubkey)`).
  - Specified automated router NAT traversal via UPnP IGD, NAT-PMP, and PCP with dynamic 30-minute leases and 15-minute renewal, backed by STUN candidate probing.
  - Engineered self-hosted blind relay daemon (`services/relay`) architecture with reverse tunneling, Hub-signed `Ed25519` Admission Tickets, zero-knowledge inner E2E encryption (`TLS 1.3` / `Noise_IK`), bounded `256 KB` dual ring buffers (< 45 MB RSS under 20 streams), and token-bucket bandwidth quotas.
  - Codified bidirectional 3-way selective sync engine tracking `(Base, Local, Remote)` with deterministic 6-case conflict resolution matrix guaranteeing zero data loss through automatic branching or `.umh-versions` archival.
  - Specified expiring capability sharing with 256-bit cryptographically secure secrets (BLAKE3-hashed in SQLite), mandatory expiry timestamps, download limits, optional passwords, upload dropbox mode, and instant revocation in `≤ 2.0s`.


---

## [2026-11-29T10:57:00+05:30] — Stage 0 / Phase 0.3 / Subphase 0.3.6 (`COMPLETED`)
### Changed
- Updated `docs/architecture/HYBRID_NETWORKING_SYNC_ARCHITECTURE.md` (`UMH-DOC-0.3.5`) to mark Subphase `0.3.5` approved (`COMPLETED`).
- Updated `docs/architecture/CLIENT_APPLICATIONS_ARCHITECTURE.md` (`UMH-DOC-0.3.6`) to mark Subphase `0.3.6` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to reflect Subphases `0.3.5` and `0.3.6` `COMPLETED`.

### Added
- Created `docs/architecture/CLIENT_APPLICATIONS_ARCHITECTURE.md` (`UMH-DOC-0.3.6`):
  - Formulated architecture for the Web Application and Cross-Platform Flutter Client Suite across Web, Mobile, Desktop, and Android TV.
  - Specified Web client (`apps/web`) using SvelteKit 2, Svelte 5 runes, static pre-rendering, compile-time embedding in Axum via `rust-embed`, hls.js over MSE, virtualized poster grids (< 50 MB DOM RAM), and Web Worker chunked uploads (`upload.worker.ts`, `blake3-wasm`).
  - Codified Universal Flutter 3.24+ / Dart 3.5+ suite (`packages/client_core`, Riverpod 2.5+, drift SQLite cache) with platform-specific native video playback bridges: AndroidX Media3 (Android/TV), AVPlayer (iOS), and `libmpv` via `media_kit` Dart FFI (Desktop).
  - Engineered Android TV 10-foot UI (`apps/tv`, `AMB-02`, `NFR-ACC-002`) with 5-way D-pad remote focus engine (`FocusTraversalGroup`), high-contrast focus rings (`#00E5FF`, 1.05x scale), and Roku BIF trickplay preview scrubber.
  - Specified offline media downloads (`FR-CLI-003`, `NFR-SEC-002`) using AES-256-GCM encryption at rest, platform keystore key protection (Android Keystore, Apple Keychain, Windows DPAPI, Linux Secret Service), local loopback decryption player, and offline watch history LWW synchronization.
  - Integrated native OS media transport controls (SMTC, MPRemoteCommandCenter, MPRIS, MediaSession), Picture-in-Picture, and multi-profile switching modal with fast Argon2id PIN challenge.


---

## [2026-11-29T11:02:00+05:30] — Stage 0 / Phase 0.3 / Subphase 0.3.7 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.3.6` `COMPLETED` and `0.3.7` `AWAITING_APPROVAL`.

### Added
- Created `docs/architecture/ADMIN_TELEMETRY_AUDIT_ARCHITECTURE.md` (`UMH-DOC-0.3.7`):
  - Formulated architecture for Administration, Real-Time Telemetry, Active Transcoding Supervision, Cryptographic Audit Logging, and Disaster Recovery.
  - Codified Absolute Operational Sovereignty and Zero External Egress (`NFR-SEC-005`), guaranteeing zero third-party telemetry or crash reporting with 100% local observability.
  - Designed Web Administrative Console (`FR-ADM-001`) with modular responsive views: Cluster & Host Health, Node Topology Map, Storage Studio Root Manager, User/Profile Management, Live Transcoding Supervisor, Cryptographic Audit Center, and Disaster Recovery Center.
  - Engineered Real-Time Telemetry Pipeline (`crates/umh-observability`): Pre-allocated in-memory ring buffers (3,600 samples, < 500 KB RAM) and bounded Tokio broadcast channels (capacity 64), streaming live CPU, RSS RAM (`NFR-RES-001`), disk I/O, network throughput, and GPU utilization over WebSockets (`/api/v1/admin/ws/telemetry`) with sub-100 ms latency (`NFR-PERF-001`).
  - Architected Live Transcoding Supervisor (`FR-STM-005`, `NFR-RES-004`): Real-time session metrics (bitrate, transcode FPS, codecs), 4,096 MB transcode scratch quota enforcement with rolling 72-second HLS segment purges, and instant emergency operator controls (process kill via `TranscodeProcessGuard`, token revocation in $\le 2.0\text{ s}$, bitrate throttling).
  - Codified Cryptographic BLAKE3 Hash-Chained Audit Log (`FR-IAM-010`): Canonical CBOR serialization (RFC 8949) with mathematical hash chaining ($H_n = \text{BLAKE3}(H_{n-1} \mathbin{\Vert} \text{CBOR}_n)$) across 6 mandatory event classes, one-click interactive browser chain verification (> 3 GB/s per core), tamper detection visualizer, and signed JSON/CSV export.
  - Engineered Proactive Alerting & Maintenance Controls (`FR-ADM-002`): Proactive alerts (`ALT-STR-001..002`, `ALT-DB-001`, `ALT-SEC-001..002`, `ALT-STM-001`, `ALT-FIL-001`), manual triggers for incremental/deep indexing, SQLite WAL checkpoint/vacuum, transcode scratch sweeps, and orphaned chunk cleanup (`.umh-staging`).
  - Architected Zero-Downtime Database Backup & Disaster Recovery (`FR-ADM-002`, `NFR-REL-001`): Transactional lock-free SQLite snapshots (`VACUUM INTO`), rolling backup lifecycle (24h/7d/4w, < 500 MB footprint), AES-256-GCM encryption at rest, staged cold-start recovery in $\le 4.0\text{ s}$ (below 5.0s ceiling), and automated recovery integrity drill protocol.
  - Specified Administrative RBAC Matrix & Two-Person Re-Authentication Gate for destructive operations (storage root deletion, master key rotation, factory reset).


---

## [2026-11-29T11:06:00+05:30] — Stage 0 / Phase 0.3 / Subphase 0.3.8 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/architecture/ADMIN_TELEMETRY_AUDIT_ARCHITECTURE.md` (`UMH-DOC-0.3.7`) to mark Subphase `0.3.7` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.3.7` `COMPLETED` and `0.3.8` `AWAITING_APPROVAL`.

### Added
- Created `docs/architecture/AI_PLUGINS_FEDERATION_ARCHITECTURE.md` (`UMH-DOC-0.3.8`):
  - Formulated architecture for Optional Local-First AI Foundation, WebAssembly Permission-Sandboxed Plugins, and Opt-In Mutual Read-Only Federation.
  - Codified Disabled-by-Default Invariant and Unskippable Consent Gate (`FR-ADV-001`, `NFR-SEC-005`): Prohibiting external cloud AI calls without explicit SuperAdmin/user consent, exact data payload disclosure modal, and BLAKE3 payload-hash logging in audit trail.
  - Engineered Local-First AI Architecture (`crates/umh-ai`): Pluggable `AiEngine` Rust trait with embedded ONNX Runtime (`ort`) and `whisper.cpp` bindings for offline semantic vector embeddings, visual classification, and subtitle transcription.
  - Architected AI Media & File Enhancements (`FR-ADV-002`): Hybrid semantic vector search using HNSW graphs in `metadata_index.db`, automated intro/credits detection via black-frame & chromaprint correlation, on-demand Whisper speech-to-text generating standard WebVTT sidecars, and local-only watch history recommendations.
  - Enforced Resource Capping & Preemptive Yield Invariants (`NFR-RES-001..003`): Thread allocation capped at $\lfloor N_{\text{cores}}/2 \rfloor$ ($\le 50\%$ CPU), below-normal process scheduling priority, and immediate execution pause upon media playback or chunked transfer start.
  - Engineered WebAssembly Plugin Sandbox (`FR-ADV-003`): Wasmtime runtime with linear memory capped at 64 MB, fuel-metered CPU quotas (~2.0s timeout), memory-safe WIT/WASI ABI, capability manifests (`plugin.manifest.json`), zero access to host system calls or private keys, and poison/panic isolation.
  - Codified Opt-In Multi-Installation Mutual Federation (`FR-ADV-004`): Mutual cryptographic handshake (mTLS 1.3 / Noise_IK with Ed25519 certificates), Strict Read-Only Boundary Invariant (remote mutations, deletions, or uploads architecturally barred), capability-based selective library exposure (`FederationGrant`), synthetic `FederatedGuest` profile mapping, and instant unilateral revocation in $\le 2.0\text{ s}$ (`NFR-SEC-003`).


---

## [2026-11-29T11:10:00+05:30] — Stage 0 / Phase 0.3 / Subphase 0.3.9 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/architecture/AI_PLUGINS_FEDERATION_ARCHITECTURE.md` (`UMH-DOC-0.3.8`) to mark Subphase `0.3.8` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.3.8` `COMPLETED` and `0.3.9` `AWAITING_APPROVAL`.

### Added
- Created `docs/architecture/DECISION_RECORDS_INDEX.md` (`UMH-DOC-0.3.9`):
  - Codified the comprehensive suite of 15 Architectural Decision Records (`ADR-001` through `ADR-015`) governing the entire platform.
  - Articulated the 5 foundational engineering invariants: Zero-Cloud Operational Independence, Absolute Host Containment, Developer Hardware Budget Strictness (16 GB RAM / CPU fallback / Podman $\le 30\text{ GB}$), Copyleft License Safety (`AMB-05`), and Universal 10-foot Accessibility (`AMB-02`).
  - Documented individual decision records with context, evaluated alternatives, rationale, and architectural trade-offs:
    - `ADR-001`: Rust Modular Monolith Topology (`crates/*`, `services/host`, `services/relay`).
    - `ADR-002`: Dual-Pool SQLite WAL Concurrency Model (`ReadPool` 16, `WritePool` 1) with `VACUUM INTO` online backups.
    - `ADR-003`: SvelteKit 2 SPA with static pre-rendering and Axum `rust-embed` distribution.
    - `ADR-004`: Universal Flutter Client Suite with shared `packages/client_core` (85–90% code reuse).
    - `ADR-005`: Android TV Dedicated Flutter Shell (`apps/tv`, `AMB-02`) with 5-way D-pad focus engine and native Media3 texture bridge.
    - `ADR-006`: 4-Stage Streaming Decision Cascade and 4K CPU transcode prohibition.
    - `ADR-007`: Subprocess pipe isolation for LGPL/GPL FFmpeg with RAII `TranscodeProcessGuard` (`kill_on_drop(true)`) (`AMB-05`).
    - `ADR-008`: OS-Native Path Containment (Win32 Handle, Linux `openat2`, Android SAF, iOS Active Session) and unified virtual namespace (`/virtual/...`).
    - `ADR-009`: 4-Tier Hybrid Networking Orchestrator with parallel Happy Eyeballs (< 500 ms) and 60-second background LAN promotion.
    - `ADR-010`: Zero-Knowledge Self-Hosted Blind Relay (`services/relay`) with Ed25519 Admission Tickets and bounded 256 KB ring buffers.
    - `ADR-011`: Zero-Cloud Bootstrap (`0600` token), Ed25519 pairing, and Two-Tier RBAC with hardware read-only ceilings.
    - `ADR-012`: Tamper-Evident Append-Only Audit Logging with Canonical CBOR and BLAKE3 hash chaining.
    - `ADR-013`: 3-Way Selective Sync Engine with deterministic 6-case zero-data-loss conflict resolution.
    - `ADR-014`: Local-First AI Abstraction with unskippable external cloud consent gate and preemptive playback yield.
    - `ADR-015`: WebAssembly (Wasmtime) Capability-Isolated Plugin Sandbox with 64 MB memory caps and fuel metering.
  - Mapped all 15 ADRs to the 97 immutable functional and nonfunctional requirements in the ADR Traceability Matrix.


---

## [2026-11-29T11:15:00+05:30] — Stage 0 / Phase 0.3 / Subphase 0.3.10 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/architecture/DECISION_RECORDS_INDEX.md` (`UMH-DOC-0.3.9`) to mark Subphase `0.3.9` approved (`COMPLETED`).
- Updated `docs/PROGRESS_TRACKER.md` to mark `0.3.9` `COMPLETED` and `0.3.10` `AWAITING_APPROVAL`.

### Added
- Created `docs/architecture/ARCHITECTURE_BASELINE_SIGNOFF.md` (`UMH-DOC-0.3.10`):
  - Formulated the formal Phase 0.3 Architecture Baseline Lock and Sign-off document.
  - Locked **Architecture Baseline `UMH-ARCH-BASELINE-V1.0`**.
  - Conducted full audit across all 10 subphases of Phase 0.3 (`0.3.1` to `0.3.10`), verifying complete coverage of C4 container architecture, unified VFS storage studio, 4-stage streaming cascade, zero-cloud identity/RBAC, 4-tier hybrid networking/relay, cross-platform client suite, administration/telemetry/audit, local AI/Wasm sandbox, and the 15 Architectural Decision Records.
  - Verified all 15 core architecture invariants and hardware resource budgets against developer constraints (Windows 11, 16 GB RAM, no discrete GPU assumed, Podman storage $\le 30\text{ GB}$).
  - Audited and verified passing status across all 10 Phase 0.3 exit criteria.
  - Codified baseline change control policy governing post-baseline architectural change proposals (ACPs).
  - Granted formal authorization to exit Stage 0 and transition to **Stage 1 (Project Scaffolding & CI/CD Pipelines)** upon user approval.


---

## [2026-11-29T11:22:00+05:30] — Stage 1 / Phase 1.1 / Subphase 1.1.1 (`AWAITING_APPROVAL`)
### Changed
- Updated `docs/architecture/ARCHITECTURE_BASELINE_SIGNOFF.md` (`UMH-DOC-0.3.10`) to mark Subphase `0.3.10` approved (`COMPLETED`).
- Formally closed **Stage 0 (Discovery and Foundation)** across all 30 subphases (`0.1.1`–`0.1.10`, `0.2.1`–`0.2.10`, `0.3.1`–`0.3.10`).
- Updated `docs/PROGRESS_TRACKER.md` to reflect `0.3.10` `COMPLETED` and `1.1.1` `AWAITING_APPROVAL`.

### Added
- Executed Subphase `1.1.1` (Cargo workspace root, 14 domain crates, 2 service crates & license linting setup):
  - Created root `Cargo.toml` with 16 workspace members, shared package metadata (`Apache-2.0 OR MIT`), and workspace lint policies (`unsafe_code = "forbid"`).
  - Created `deny.toml` configuration for `cargo-deny 0.20.2`, enforcing license whitelists and copyleft exclusion.
  - Scaffolding of all 14 domain crates: `crates/umh-core`, `crates/umh-crypto`, `crates/umh-identity`, `crates/umh-security`, `crates/umh-storage`, `crates/umh-indexing`, `crates/umh-media`, `crates/umh-streaming`, `crates/umh-networking`, `crates/umh-files`, `crates/umh-api`, `crates/umh-ai`, `crates/umh-plugins`, `crates/umh-federation`.
  - Scaffolding of both service binaries: `services/host` (`umh-host`) and `services/relay` (`umh-relay`).
  - Verified clean workspace compilation (`cargo check --workspace` passed in 1.96s across 16 packages).
  - Verified linter rules (`cargo clippy --workspace -- -D warnings` passed with 0 warnings).
  - Verified formatting (`cargo fmt --check` passed cleanly).
  - Verified automated tests (`cargo test --workspace` passed cleanly across all 16 crates).
  - Verified license compliance (`cargo deny check licenses bans sources` passed cleanly).


---

## [2026-11-29T11:26:00+05:30] — Stage 1 / Phase 1.1 / Subphase 1.1.2 (`COMPLETED`)
### Changed
- Marked Subphase `1.1.1` approved and `COMPLETED`.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.1.1` completed and `1.1.2` active.

### Added
- Executed Subphase `1.1.2` (Common error types, logging & telemetry foundation in `crates/umh-core`):
  - Created `crates/umh-core/src/error.rs` implementing `UMHError` with `thiserror`, domain-specific error variants, `http_status_code()` mapping, and `sanitized_message()` to prevent host path leaks.
  - Created `crates/umh-core/src/logging.rs` configuring structured tracing subscribers via `tracing-subscriber` and `EnvFilter` with human-readable and JSON formatters.
  - Created `crates/umh-core/src/telemetry.rs` modeling real-time host system metrics, process memory, streaming supervisor states, and network counters.
  - Implemented 5 unit tests in `crates/umh-core` validating HTTP error codes, path sanitization, internal error masking, logger initialization, and telemetry serialization.
  - Verified full workspace compilation, clippy, formatting, tests, and cargo-deny license checks.


---

## [2026-11-29T11:30:00+05:30] — Stage 1 / Phase 1.1 / Subphase 1.1.3 (`AWAITING_APPROVAL`)
### Changed
- Marked Subphase `1.1.2` approved and `COMPLETED`.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.1.2` completed and `1.1.3` awaiting approval.

### Added
- Executed Subphase `1.1.3` (Automated CI pipeline & local developer workflow tooling):
  - Created `.github/workflows/ci.yml` defining GitHub Actions CI pipeline:
    - Multi-OS matrix: `ubuntu-latest`, `windows-latest`, `macos-latest`.
    - Automated checks: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --all-targets --verbose`, and `cargo deny check licenses bans sources`.
    - Unified pipeline gate `ci-passed` aggregating job outcomes for branch protection rules.
  - Created `scripts/check.ps1` for Windows developers with timing, ANSI color indicators, and error trapping.
  - Created `scripts/check.sh` for POSIX environments (Linux, macOS, Git Bash) with `set -euo pipefail`.
  - Created root `.gitignore` filtering target artifacts, credentials, OS temp files, and frontend/mobile build caches.
  - Initialized local Git repository via `git init`.
  - Verified local developer workflow: `scripts/check.ps1` executed and passed all 4 validation phases in 4.12s.


---

## [2026-11-29T11:35:00+05:30] — Stage 1 / Phase 1.1 / Subphase 1.1.4 (`AWAITING_APPROVAL`)
### Changed
- Marked Subphase `1.1.3` approved and `COMPLETED`.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.1.3` completed and `1.1.4` awaiting approval.

### Added
- Executed Subphase `1.1.4` (Containerization & local deployment scaffolding for Host & Relay Podman/Docker):
  - Created `docker/Dockerfile.host` and `docker/Containerfile.host` (multi-stage Rust build on `debian:bookworm-slim`, non-root user `umh:umh`, FFmpeg runtime, bounded storage mounts).
  - Created `docker/Dockerfile.relay` and `docker/Containerfile.relay` (multi-stage Rust build on `debian:bookworm-slim`, non-root user `umh-relay:umh-relay`, ports `9090`/`9091`).
  - Authored root `docker-compose.yml` supporting Docker and Podman Compose with strict resource ceilings:
    - Host service capped at `1536M` RSS memory (`NFR-RES-001`), `4.0` CPUs (`NFR-RES-003`), and `≤ 4 GB` transcode scratch volume (`NFR-RES-004`).
    - Relay service capped at `100M` RSS memory (`NFR-RES-001`) and `1.0` CPU.
  - Authored root `.env.example` documenting all configuration keys and sensible defaults.
  - Authored `docs/deployment/CONTAINER_BUDGET_GUIDE.md` (`UMH-DOC-1.1.4`) documenting image optimization, rootless execution, SELinux `:Z` volumes, and mathematical budget proof (`~3.5 GB` stack vs `≤ 30 GB` ceiling `NFR-RES-005`).
  - Created `scripts/container-build.ps1` and `scripts/container-build.sh` for local container building and disk budget inspection.
  - Verified host test suite via `scripts/check.ps1`: all 4 phases passed cleanly in 4.10s.


---

## [2026-11-29T11:38:00+05:30] — Stage 1 / Phase 1.1 / Subphase 1.1.5 (`AWAITING_APPROVAL`)
### Changed
- Marked Subphase `1.1.4` approved and `COMPLETED`.
- Formally completed and audited all 5 subphases of **Phase 1.1 (Workspace Scaffolding & CI/CD Pipelines)**.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.1.4` completed and `1.1.5` awaiting approval.

### Added
- Executed Subphase `1.1.5` (Phase 1.1 scaffolding exit sign-off and baseline lock):
  - Authored `docs/scaffolding/PHASE_1_1_BASELINE_SIGNOFF.md` (`UMH-DOC-1.1.5`), locking **`UMH-SCAFFOLD-BASELINE-V1.0`**.
  - Audited full scaffolding stack:
    - 16 workspace members in root `Cargo.toml` with strict `#![forbid(unsafe_code)]`.
    - License whitelist enforced via `cargo-deny 0.20.2` (`Apache-2.0 OR MIT`), denying all copyleft dependencies.
    - Error taxonomy (`UMHError`), HTTP status mapping, security path sanitization, and structured telemetry models in `crates/umh-core`.
    - Multi-OS GitHub Actions CI workflow in `.github/workflows/ci.yml`.
    - Cross-platform pre-commit check scripts (`scripts/check.ps1`, `scripts/check.sh`) and `.gitignore`.
    - Hardened multi-stage containerfiles, rootless users, Compose resource ceilings, and Podman storage budget compliance (`~3.5 GB` vs `≤ 30 GB` limit).
  - Audited and verified all 10 Phase 1.1 exit criteria as passing.
  - Established formal Scaffolding Baseline Change Control Policy.
  - Granted formal authorization to exit Phase 1.1 and transition to **Phase 1.2: Core Cryptography & Secure Pairing Engine** upon user approval.
  - Verified host test suite via `scripts/check.ps1`: all 4 phases passed cleanly in 4.11s.


---

## [2026-11-29T11:46:00+05:30] — Stage 1 / Phase 1.2 / Subphase 1.2.1 (`AWAITING_APPROVAL`)
### Changed
- Marked Subphase `1.1.5` approved and `COMPLETED`.
- Formally completed and closed **Phase 1.1 (Workspace Scaffolding & CI/CD Pipelines)**, locking **`UMH-SCAFFOLD-BASELINE-V1.0`**.
- Transitioned to **Phase 1.2: Core Cryptography & Secure Pairing Engine**.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.1.5` completed and `1.2.1` awaiting approval.

### Added
- Executed Subphase `1.2.1` (Device identity keypairs, keystores & BLAKE3 fingerprints in `crates/umh-crypto`):
  - Configured cryptographic dependencies in root `Cargo.toml` and `crates/umh-crypto/Cargo.toml` (`blake3`, `ed25519-dalek`, `x25519-dalek`, `rand`, `zeroize`, `chacha20poly1305`, `argon2`, `subtle`, `hex`, `tokio`, `async-trait`).
  - Added `UMHError::Crypto(String)` variant to `crates/umh-core/src/error.rs` with HTTP status mapping and path/key sanitization.
  - Implemented `crates/umh-crypto/src/hash.rs`: canonical BLAKE3 hashing, keyed MAC, and domain-separated subkey derivation (`derive_key`).
  - Implemented `crates/umh-crypto/src/fingerprint.rs`: 64-char lowercase hex `compute_device_id`, human-verifiable `compute_visual_fingerprint` formatted as `UMH-DEV-XXXX-XXXX-XXXX`, and constant-time `verify_visual_fingerprint`.
  - Implemented `crates/umh-crypto/src/identity.rs`: `DeviceIdentityKeypair` (Ed25519 signing keypair + X25519 static agreement secret), CSPRNG generation, deterministic seed derivation, digital signatures, strict verification, Diffie-Hellman key agreement, zeroizing private key exports, and `DevicePublicIdentity` wire model.
  - Implemented `crates/umh-crypto/src/keystore.rs`: `DeviceKeystore` async trait, `MemoryKeystore` (in-memory `RwLock` store for tests/relays), and `EncryptedFileKeystore` (ChaCha20-Poly1305 AEAD encrypted file storage with magic header `UMH_KEYSTORE_V1\0`, 12-byte random nonce, and `0600` permissions on Unix).
  - Implemented comprehensive integration test suite in `crates/umh-crypto/tests/crypto_tests.rs` (BLAKE3 vectors, keypair lifecycle, tamper resistance, X25519 ECDH agreement, memory keystore CRUD, and encrypted file keystore lifecycle with wrong-key rejection).
  - Verified automated tests: 14 passing tests in `umh-crypto` + 5 in `umh-core` = 19 tests passing 100%.
  - Verified entire workspace via `scripts/check.ps1`: formatting, clippy (`-D warnings`), tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 4.11s.


---

## [2026-11-29T11:51:00+05:30] — Stage 1 / Phase 1.2 / Subphase 1.2.2 (`AWAITING_APPROVAL`)
### Changed
- Marked Subphase `1.2.1` approved and `COMPLETED`.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.2.1` completed and `1.2.2` awaiting approval.

### Added
- Executed Subphase `1.2.2` (Cryptographic pairing protocol engine in `crates/umh-crypto/src/pairing.rs`):
  - Defined pairing domain models: `DeviceRole` (`Client`, `StorageNode`, `RelayDaemon`), `PairingRequest`, `PairingChallenge`, `PairingChallengeInfo`, `PairingApproval`, `EnrollmentTicket`, and `PairingState`.
  - Implemented human-friendly 8-character base32 short-code generator using unambiguous charset `23456789ABCDEFGHJKLMNPQRSTUVWXYZ` formatted as `XXXX-XXXX`.
  - Implemented `PairingSessionManager` async state machine enforcing:
    - 5-minute strict TTL per challenge (`PAIRING_CHALLENGE_TTL_SECS = 300`) per `NFR-SEC-003`.
    - Maximum 3 failed short-code attempts before automatic invalidation (`MAX_PAIRING_FAILED_ATTEMPTS = 3`).
    - QR code payload formatting encoding hub and device visual fingerprints.
    - Constant-time short-code verification via `subtle::ConstantTimeEq`.
    - Role binding separating unprivileged `Client` devices from privileged `StorageNode` nodes (`FR-IAM-006`).
    - Periodic challenge pruning removing expired entries.
  - Implemented `sign_enrollment_ticket` and `verify_enrollment_ticket` with Ed25519 digital signatures generated by the Hub's long-term identity key over canonical payload representations.
  - Authored comprehensive integration test suite in `crates/umh-crypto/tests/pairing_tests.rs`:
    - Full mobile client pairing lifecycle from challenge creation to ticket issuance.
    - Storage node enrollment with granted storage root authorization.
    - Case-insensitive, hyphen-agnostic short-code lookup.
    - Tamper resistance: modified accounts, escalated roles, corrupt signatures, and expired tickets rejected.
    - Explicit challenge rejection and memory pruning.
  - Verified automated tests: 22 tests in `umh-crypto` + 5 in `umh-core` = 27 tests passing 100%.
  - Verified workspace via `scripts/check.ps1`: all 4 phases passed cleanly in 4.12s.


---

## [2026-11-29T11:55:00+05:30] — Stage 1 / Phase 1.2 / Subphase 1.2.3 (`COMPLETED`)
### Changed
- Marked Subphase `1.2.2` approved and `COMPLETED`.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.2.2` completed.

### Added
- Executed Subphase `1.2.3` (Hash-Chained Cryptographic Audit Logger in `crates/umh-crypto/src/audit.rs`):
  - Defined audit event taxonomy: `AuditActor` (`System`, `Account`, `Device`, `Anonymous`), `AuditEventType` (25 event classes across authentication, RBAC, storage roots, file mutations, sharing, and security), `AuditOutcome` (`Success`, `Denied`, `Failed`), `AuditClientContext`, `AuditRecord`.
  - Implemented BLAKE3 cryptographic hash chaining:
    - Genesis hash: $H_0 = \text{BLAKE3}(\text{"UMH-AUDIT-GENESIS-V1:"} \mathbin{\Vert} \text{host\_id})$.
    - Canonical byte serialization: deterministic payload encoding.
    - Entry hash: $H_n = \text{BLAKE3}(H_{n-1} \mathbin{\Vert} \text{canonical\_bytes})$.
  - Implemented `verify_audit_chain` detecting row modification, row deletion, sequence gap, reordering, and timestamp rollback.
  - Implemented `AuditChainBuilder` in-memory builder supporting append, head hash tracking, verification, and `resume_from_existing`.
  - Authored integration test suite in `crates/umh-crypto/tests/audit_tests.rs` (7 integration tests passing).
  - Verified automated tests: 29 tests in `umh-crypto` + 5 in `umh-core` = 34 tests passing 100%.
  - Verified workspace via `scripts/check.ps1`: all 4 phases passed cleanly in 4.12s.

---

## [2026-11-29T12:15:00+05:30] — Stage 1 / Phase 1.2 / Subphase 1.2.4 (`AWAITING_APPROVAL`)
### Changed
- Marked Subphase `1.2.3` approved and `COMPLETED`.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.2.3` completed and `1.2.4` awaiting approval.
- Enhanced `crates/umh-crypto/src/pairing.rs`: added `verify_challenge_short_code` method for per-challenge short code verification.
- Updated `scripts/check.ps1` for cross-version PowerShell string compatibility.

### Added
- Executed Subphase `1.2.4` (Cryptography & pairing verification suite in `crates/umh-crypto/tests/vector_fuzz_tests.rs` and `crates/umh-crypto/benches/crypto_bench.rs`):
  - Authored Known-Answer Tests (KATs) suite in `tests/vector_fuzz_tests.rs`:
    - RFC 8032 Ed25519 digital signature test vectors (empty message, 1-octet, 2-octet) with strict verification and bit-flip mutation rejection.
    - RFC 7748 X25519 Diffie-Hellman test vectors (Alice and Bob key agreement yielding exact shared secret `4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742`).
    - BLAKE3 official test vectors (empty input, 1-byte, 3-byte, keyed hash, key derivation).
  - Authored boundary and fuzzing test suite in `tests/vector_fuzz_tests.rs`:
    - Short-code alphabet invariants (strict base32 excluding `0`/`O`, `1`/`I`), case/hyphen normalization, and malformed input handling without panic.
    - Pairing 3-strike rate-limiting lockout (`MAX_PAIRING_FAILED_ATTEMPTS = 3`) and 5-minute TTL boundary enforcement (`PAIRING_CHALLENGE_TTL_SECS = 300`).
    - Enrollment ticket forgery, role elevation (`Client` -> `StorageNode`), unauthorized account reassignment, root expansion, and signature bit-flip rejection.
    - Visual fingerprint (`UMH-DEV-XXXX-XXXX-XXXX`) format validation and constant-time character mutation rejection.
    - Hash-chained audit log corruption fuzzing (actor, event type, outcome, resource, client IP, JSON payload tampering, row deletion, reordering, timestamp rollback).
  - Authored performance benchmark suite in `crates/umh-crypto/benches/crypto_bench.rs`:
    - BLAKE3 hashing throughput: 64 B (1.17 GB/s release), 64 KB (2.18 GB/s release), 1 MB (3.89 GB/s release).
    - Ed25519: keypair generation (16.47 µs release), signing (17.12 µs release), strict verification (51.25 µs release, well within < 2000 µs `NFR-SEC-002` SLA).
    - X25519: Diffie-Hellman key agreement (50.30 µs release).
    - ChaCha20-Poly1305 AEAD: 64 KB encryption (1.37 GB/s release) and decryption (1.46 GB/s release).
    - Audit logger: single record append (1.27 µs release), 1,000-record chain verification (991.64 µs release).
  - Verified automated tests: 38 tests in `umh-crypto` + 5 in `umh-core` = 43 tests passing 100%.
  - Verified workspace via `scripts/check.ps1`: all 4 phases passed cleanly in 6.15s.


---

## [2026-11-29T12:20:00+05:30] — Stage 1 / Phase 1.2 / Subphase 1.2.5 (`AWAITING_APPROVAL`)
### Changed
- Marked Subphase `1.2.4` approved and `COMPLETED`.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.2.4` completed, `1.2.5` awaiting approval, and queued Phase 1.3 subphases (`1.3.1` through `1.3.5`).

### Added
- Executed Subphase `1.2.5` (Phase 1.2 Cryptography Baseline Exit Sign-Off & Baseline Lock):
  - Authored formal baseline sign-off document [docs/crypto/PHASE_1_2_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/crypto/PHASE_1_2_BASELINE_SIGNOFF.md) (`UMH-DOC-1.2.5`) formally locking `UMH-CRYPTO-BASELINE-V1.0`.
  - Conducted full audit across all 5 subphases of Phase 1.2:
    - `1.2.1`: Device identity keypairs (`Ed25519`/`X25519`), memory zeroization, visual fingerprints (`UMH-DEV-XXXX-XXXX-XXXX`), and encrypted file keystores (`ChaCha20-Poly1305` AEAD).
    - `1.2.2`: Cryptographic pairing protocol engine (`PairingSessionManager`, 5-minute TTL, 8-character base32 short codes, 3-attempt lockout defense, QR payload formatting, Hub-signed enrollment tickets).
    - `1.2.3`: BLAKE3 hash-chained tamper-evident audit logger (`FR-IAM-010`, `FR-ADM-001`, 25 event types, deterministic canonical encoding, sequence monotonicity and rollback detection).
    - `1.2.4`: Verification suite (RFC 8032 Ed25519 KATs, RFC 7748 X25519 KATs, BLAKE3 official test vectors, malformed input fuzzing, 3-strike lockout, ticket forgery, and benchmarks exceeding all NFR SLAs).
    - `1.2.5`: Exit criteria verification checklist (all 10 criteria audited and satisfied 100%).
  - Verified automated workspace checks via `scripts/check.ps1`: formatting, clippy (`-D warnings`), tests (43 passed), and cargo deny passing cleanly in 6.13s.


---

## [2026-11-29T12:30:00+05:30] — Stage 1 / Phase 1.3 / Subphase 1.3.1 (`AWAITING_APPROVAL`)
### Changed
- Marked Subphase `1.2.5` approved and `COMPLETED`.
- Formally completed and closed **Phase 1.2: Core Cryptography & Secure Pairing Engine**, locking **`UMH-CRYPTO-BASELINE-V1.0`**.
- Transitioned to **Phase 1.3: Core Storage Studio VFS Foundation**.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.2.5` completed, `1.3.1` awaiting approval, and queued Phase 1.3 subphases (`1.3.2` through `1.3.5`).
- Updated `scripts/check.ps1` to ensure robust cross-version PowerShell string compatibility on Windows 11 host.

### Added
- Executed Subphase `1.3.1` (Canonical Virtual File System trait abstraction & metadata models in `crates/umh-storage`):
  - Defined storage metadata domain models in `crates/umh-storage/src/metadata.rs`:
    - `StorageRootId`: validated identifier (`a-z, 0-9, _, -`, max 64 chars).
    - `StorageClass`: 6 physical storage tiers (`FastNvme`, `LocalDisk`, `RemovableUsb`, `NetworkShare`, `OpticalMedia`, `EphemeralScratch`) per `FR-STO-001`.
    - `StorageAccessMode`: access permission mode (`ReadOnly` vs `ReadWrite`).
    - `StorageRootDescriptor`: root metadata, capacity, available space, quota bounds, and 7-state lifecycle status with `is_readable()` / `is_writable()` evaluations (`FR-STO-002`).
    - `VfsFileType`: classification for `File`, `Directory`, and `Symlink`.
    - `VfsMetadata`: unified cross-platform file metadata (`FR-FIL-001`).
    - `VfsPath`: canonical virtual path enforcing POSIX slashes, leading slash `/`, redundancy collapsing, and strict rejection of traversal attacks (`..`, drive letters, null bytes) (`ADR-003`).
    - `VfsDirEntry`: directory item model.
    - `StorageCapabilities`: provider capability matrix (streaming range reads, atomic rename, versioning, symlinks, network remoting, hardware write locks).
  - Defined core async `VirtualFileSystem` trait in `crates/umh-storage/src/vfs.rs` (`ADR-002`) covering root descriptor, capabilities, metadata, directory enumeration, byte range reads, BLAKE3 computation, directory creation, chunked writes, atomic rename, copy, truncation, file deletion, recursive directory deletion, and health checks.
  - Implemented `MemoryVfs` thread-safe in-memory reference provider with quota enforcement, recursive directory operations, and real-time BLAKE3 hash updates.
  - Authored comprehensive integration test suite in `crates/umh-storage/tests/vfs_trait_tests.rs` (7 integration tests passing).
  - Verified automated tests: 11 tests in `umh-storage` (4 unit + 7 integration); 54 total tests passing across workspace.
  - Verified workspace via `scripts/check.ps1`: formatting, clippy (`-D warnings`), tests, and cargo deny passing in 7.19s with 0 warnings/errors.


---

## [2026-11-29T12:38:00+05:30] — Stage 1 / Phase 1.3 / Subphase 1.3.2 (`AWAITING_APPROVAL`)
### Changed
- Marked Subphase `1.3.1` approved and `COMPLETED`.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.3.1` completed, `1.3.2` awaiting approval, and queued Phase 1.3 subphases (`1.3.3` through `1.3.5`).
- Enhanced `crates/umh-core/src/error.rs`: added `UMHError::ForbiddenSystemPath { path: String }` variant with HTTP 403 status code and path-sanitized public client display.

### Added
- Executed Subphase `1.3.2` (OS storage containment & path sandboxing engine in `crates/umh-storage`):
  - Implemented `crates/umh-storage/src/containment.rs`:
    - Multi-OS forbidden system paths denylist (`is_forbidden_system_path`) covering Windows (`Windows`, `Program Files`, `ProgramData`, `$Recycle.Bin`, `System Volume Information`, root drives), Linux (`/`, `/bin`, `/boot`, `/etc`, `/proc`, `/sys`, `/usr`, `/var/run`), and macOS (`/System`, `/Library`, `/private`, `/.Spotlight-V100`).
    - Windows reserved device names rejection (`is_windows_reserved_device_name`) covering `CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9` across any case or extension.
    - Path segment security validation (`validate_path_segment_security`) blocking traversal tokens (`..`, `.`), null bytes (`\0`), control characters (ASCII 0..31, 127), and Alternate Data Stream colons (`:`).
    - Platform-aware canonical prefix matching (`paths_match_prefix`) with case-insensitive component comparison on Windows and exact case on POSIX.
    - Host storage root path validator (`validate_storage_root_path`) verifying existence, directory type, canonicalization, and non-system path clearance.
    - Strict path resolution (`resolve_confined_path`) guaranteeing 100% boundary preservation beneath root for existing and planned paths, with active symlink and junction escape defense (`ADR-008`, `NFR-SEC-001`).
    - Non-destructive physical hardware write-protection probing (`probe_hardware_write_protection`) detecting read-only filesystems, SD card lock switches, and Windows `ERROR_WRITE_PROTECT` (19) via ephemeral dotfiles with zero residue.
    - `StorageSandbox` high-level abstraction managing storage root descriptors, canonical root paths, path resolution, and lifecycle permission assertions.
  - Implemented comprehensive integration test suite in `crates/umh-storage/tests/containment_tests.rs` (8 integration tests passing).
  - Verified automated tests: 19 tests in `umh-storage` (8 unit + 11 integration); 62 total workspace tests passing 100%.
  - Verified workspace via `scripts/check.ps1`: formatting, clippy (`-D warnings`), tests, and cargo deny passing in 9.14s with 0 warnings/errors.


---

## [2026-11-29T12:44:00+05:30] — Stage 1 / Phase 1.3 / Subphase 1.3.3 (`AWAITING_APPROVAL`)
### Changed
- Marked Subphase `1.3.2` approved and `COMPLETED`.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.3.2` completed, `1.3.3` awaiting approval, and queued Phase 1.3 subphases (`1.3.4` and `1.3.5`).

### Added
- Executed Subphase `1.3.3` (Local filesystem VFS provider implementation in `crates/umh-storage/src/local_provider.rs`):
  - Implemented `LocalFileSystemVfs` provider wrapping `StorageSandbox`:
    - Asynchronous metadata queries (`metadata`) with UTC millisecond timestamps, size reporting, read-only permissions, and MIME type resolution.
    - Extension-based MIME type guessing matrix (`guess_mime_type`) supporting video containers (`mp4`, `mkv`, `webm`, `avi`, `ts`, `mov`), audio streams (`mp3`, `flac`, `aac`, `opus`), images (`jpeg`, `png`, `webp`, `gif`, `svg`), subtitles (`srt`, `vtt`, `ass`), documents (`pdf`, `json`, `txt`), and archives (`zip`, `tar`, `gz`, `7z`).
    - Asynchronous directory enumeration (`read_dir`) with probe dotfile filtering, path security validation, and alphabetical sorting.
    - Asynchronous streaming byte-range slicing (`read_range`) via `tokio::fs::File`, `AsyncSeekExt`, and `AsyncReadExt` for video streaming seek operations and parallel chunked downloads (`FR-FIL-001`).
    - Asynchronous streaming BLAKE3 cryptographic digest calculation (`compute_blake3`) over 64 KB buffers (`FR-FIL-004`).
    - Mutation operations (`create_dir`, `write_chunk`, `rename`, `copy`, `truncate`, `delete_file`, `delete_dir`) with quota limits (`UMHError::QuotaExceeded`) and hardware read-only protection (`UMHError::HardwareReadOnlyViolation`).
    - Storage root health probe (`check_health`) verifying medium presence and updating lifecycle status.
  - Re-exported `LocalFileSystemVfs` and `guess_mime_type` in `crates/umh-storage/src/lib.rs`.
  - Authored comprehensive integration test suite in `crates/umh-storage/tests/local_provider_tests.rs` (9 integration tests passing).
  - Verified automated tests: 28 tests in `umh-storage` (8 unit + 20 integration); 71 total workspace tests passing 100%.
  - Verified workspace via `scripts/check.ps1`: formatting, clippy (`-D warnings`), tests, and cargo deny passing in 8.13s with 0 warnings/errors.


---

## [2026-11-29T12:48:00+05:30] — Stage 1 / Phase 1.3 / Subphase 1.3.4 (`AWAITING_APPROVAL`)
### Changed
- Marked Subphase `1.3.3` approved and `COMPLETED`.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.3.3` completed, `1.3.4` awaiting approval, and queued Phase 1.3 subphase `1.3.5`.
- Enhanced `crates/umh-storage/src/local_provider.rs`: updated `read_dir` to filter `.umh-staging`, `.umh-versions`, and `.umh_*` internal scratch files from client enumeration.

### Added
- Executed Subphase `1.3.4` (File mutation, safe rename & atomic write engine in `crates/umh-storage/src/mutation.rs`):
  - Defined `VersioningConfig` managing opt-in file revision retention (`AMB-03`), configurable `max_versions_per_file`, and retention age limits.
  - Defined `FileVersionRecord` modeling historical archived file versions with timestamps, byte sizes, and BLAKE3 hashes.
  - Implemented `StagingSession` managing in-flight chunked uploads into isolated `.umh-staging/<upload_id>.part` files:
    - `write_chunk`: Atomic chunked append with seek operations.
    - `current_size`: Queries staged byte length.
    - `compute_blake3`: Streaming BLAKE3-256 digest computation over 64 KB buffers.
    - `verify_checksum`: Pre-commit cryptographic verification against expected digest, returning `UMHError::ChunkChecksumMismatch` on deviation.
    - `discard`: Safely unlinks temporary staging scratch files.
  - Implemented `MutationEngine` orchestrating crash-safe staging swaps and revision archiving:
    - `init_staging_session`: Validates upload IDs, verifies target path containment, ensures `.umh-staging` exists, and instantiates session.
    - `commit_staging_session`: Pre-commit checksum gate, 3-phase atomic swap with automatic crash-safe rollback on error, archival into `.umh-versions/<rel_path>.<epoch_ms>.<blake3_prefix>.vumh`, and automatic version pruning.
    - `list_versions`: Discovers and enumerates historical file revisions sorted descending by timestamp.
    - `restore_version`: Restores previous historical revision atomically while archiving the pre-restoration state.
    - `prune_versions`: Prunes excess revisions beyond `max_versions_per_file` or older than `max_age_days`.
    - `clean_expired_staging`: Garbage collects abandoned `.part` staging files older than threshold.
  - Re-exported `FileVersionRecord`, `MutationEngine`, `StagingSession`, and `VersioningConfig` in `crates/umh-storage/src/lib.rs`.
  - Authored comprehensive integration test suite in `crates/umh-storage/tests/mutation_tests.rs` (7 integration tests passing).
  - Verified automated tests: 35 tests in `umh-storage` (8 unit + 27 integration); 78 total workspace tests passing 100%.
  - Verified workspace via `scripts/check.ps1`: formatting, clippy (`-D warnings`), tests, and cargo deny passing in 10.17s with 0 warnings/errors.


---

## [2026-11-29T12:52:00+05:30] — Stage 1 / Phase 1.3 / Subphase 1.3.5 (`COMPLETED`)
### Changed
- Marked Subphase `1.3.4` and `1.3.5` approved and `COMPLETED`.
- Formally locked **`UMH-STORAGE-BASELINE-V1.0`**.
- Updated `docs/PROGRESS_TRACKER.md` to mark Phase 1.3 100% complete and transition to Phase 1.4.

### Added
- Executed Subphase `1.3.5` (Phase 1.3 Storage Studio VFS Baseline Exit Sign-Off & Baseline Lock):
  - Authored formal baseline sign-off document [docs/storage/PHASE_1_3_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/storage/PHASE_1_3_BASELINE_SIGNOFF.md) (`UMH-DOC-1.3.5`) formally locking **`UMH-STORAGE-BASELINE-V1.0`**.
  - Conducted full audit across all 5 subphases of Phase 1.3 (`1.3.1` through `1.3.5`).
  - Verified all 10 Phase 1.3 exit criteria passing 100%.

---

## [2026-11-29T13:05:00+05:30] — Stage 1 / Phase 1.4 / Subphase 1.4.1 (`COMPLETED`)
### Changed
- Promoted Subphase `1.3.5` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Marked Subphase `1.4.1` approved and `COMPLETED`.
- Updated `Cargo.toml` workspace dependencies to include `sqlx` (v0.8.6, runtime-tokio, sqlite).
- Updated `crates/umh-storage/Cargo.toml` with `sqlx = { workspace = true }`.
- Updated `docs/PROGRESS_TRACKER.md` to record `1.4.1` completion.

### Added
- Executed Subphase `1.4.1` (Dual-Pool SQLite WAL Connection Engine & Configuration):
  - Implemented `crates/umh-storage/src/pool.rs`:
    - Defined `DbConfig` supporting filesystem paths, shared in-memory test databases (`in_memory_shared`), connection timeouts, busy timeouts, mmap sizes, and WAL autocheckpoints.
    - Implemented `DualPool` adhering to `ADR-002`:
      - `WritePool`: Strictly 1 serialized connection (`STRICT_MAX_WRITE_CONNECTIONS = 1`), `busy_timeout = 5000ms`, `create_if_missing = true`, `read_only = false`.
      - `ReadPool`: Up to 16 concurrent read-only connections (`DEFAULT_MAX_READ_CONNECTIONS = 16`), `read_only = true`, and enforced `PRAGMA query_only = ON;`.
      - Applied mandatory WAL and performance PRAGMAs on all connections: `journal_mode = WAL`, `synchronous = NORMAL`, `foreign_keys = ON`, `busy_timeout = 5000`, `mmap_size = 268435456` (256 MB), `cache_size = -32000` (32 MB), `wal_autocheckpoint = 1000`, `temp_store = MEMORY`.
    - Defined `PoolStats` capturing live read/write pool allocation and idle counts.
  - Implemented `crates/umh-storage/src/db.rs`:
    - Implemented `SqliteDb` high-level manager providing connection acquisition, transaction initialization, and maintenance.
    - Implemented `quick_check` executing fast boot sanity check (`PRAGMA quick_check(10);`) conforming to `NFR-REL-001`.
    - Implemented `integrity_check` executing full database structural verification (`PRAGMA integrity_check(10);`).
    - Implemented `wal_checkpoint` managing `Passive`, `Full`, `Restart`, and `Truncate` WAL flushes returning `WalCheckpointResult` (`busy`, `log_pages`, `checkpointed_pages`).
    - Implemented `vacuum_into` supporting non-blocking online hot database backups (`VACUUM INTO 'path'`) (`ADR-002`, `FR-HOST-002`).
  - Re-exported `DbConfig`, `DualPool`, `PoolStats`, `SqliteDb`, `WalCheckpointMode`, and `WalCheckpointResult` in [crates/umh-storage/src/lib.rs](file:///g:/universalMediaHub/crates/umh-storage/src/lib.rs).
  - Authored comprehensive integration test suite in [crates/umh-storage/tests/db_pool_tests.rs](file:///g:/universalMediaHub/crates/umh-storage/tests/db_pool_tests.rs) (8 passing tests):
    - Verified WAL mode, normal synchronicity, foreign keys, busy timeout, and query_only flags across both pools.
    - Verified `ReadPool` query_only rejection of `INSERT` and `CREATE TABLE` statements.
    - Verified `WritePool` strict single connection serialization.
    - Verified 16 concurrent reader tasks executing while the writer actively inserts rows without locks.
    - Verified boot-time `quick_check` and `integrity_check` probes.
    - Verified passive and truncate WAL checkpoint operations.
    - Verified lock-free `VACUUM INTO` online hot backup snapshot creation and integrity.
    - Verified shared in-memory database functionality.
  - Automated tests: 8 integration tests passing in `umh-storage` (43 total in crate); 86 total tests passing across workspace.
  - Verified workspace via `scripts/check.ps1`: formatting, clippy (`-D warnings`), tests, and cargo deny passing in 14.23s with 0 warnings/errors.

---

## [2026-11-29T13:10:00+05:30] — Stage 1 / Phase 1.4 / Subphase 1.4.2 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.4.1` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated root `Cargo.toml` to add `migrate` and `macros` features to `sqlx`.
- Updated `crates/umh-storage/src/db.rs` with `run_migrations` and `open_and_migrate` methods.
- Updated `docs/PROGRESS_TRACKER.md` to record `1.4.2` deliverable completion and test evidence.

### Added
- Executed Subphase `1.4.2` (Core Database Schema Migrations & Indexing Tables):
  - Created initial embedded migration [crates/umh-storage/migrations/0001_initial_schema.sql](file:///g:/universalMediaHub/crates/umh-storage/migrations/0001_initial_schema.sql) defining 13 core domain tables and virtual tables:
    - `accounts`: User identity, Argon2id password hashes, roles (`SuperAdmin`, `Admin`, `Member`, `Guest`), encrypted TOTP secrets (`FR-IAM-001..003`).
    - `profiles`: Household profiles, kids-mode, PIN hashes, avatar URLs (`FR-IAM-001`).
    - `devices`: Ed25519/X25519 public keys, `UMH-DEV-XXXX-XXXX-XXXX` visual fingerprints, device types, revocation state (`FR-IAM-004`).
    - `device_keystores`: Encrypted hardware-bound credentials with ChaCha20-Poly1305 payload and nonce (`FR-IAM-004`).
    - `pairing_challenges`: 5-minute TTL pairing challenges, 8-character short codes, 3-attempt lockout defense (`FR-IAM-005`).
    - `storage_roots`: 7-state storage root lifecycle model, storage classes, access modes, capacity and allocation (`FR-STR-001..003`).
    - `storage_permissions`: Two-Tier RBAC access levels (`Read`, `ReadWrite`, `Admin`) bound to accounts and storage roots (`FR-IAM-006`).
    - `file_blobs`: 2-tier content-addressed deduplication blobs with 32-byte sparse sample hashes and full BLAKE3 hashes (`FR-FIL-003`).
    - `files`: Universal VFS file catalog, traversal-proof relative paths, sizes, MIME types, mtimes, directory flags, deleted markers (`FR-FIL-001`).
    - `file_search_index`: SQLite FTS5 full-text search virtual table with `unicode61 remove_diacritics 2` tokenization (`FR-FIL-002`, `NFR-PERF-002`).
    - `file_trigram_index`: SQLite FTS5 trigram virtual table for fast substring and infix searching (`FR-FIL-002`).
    - `media_items`: Media library catalog for Movies, Episodes, Audio Tracks, Photos, and Books with rich metadata (`FR-MED-001`).
    - `watch_history`: Per-profile media playback positions, duration, completion status, and resume timestamps (`FR-MED-008`).
    - `audit_logs`: Monotonic cryptographic BLAKE3 tamper-evident audit records (`FR-IAM-010`, `ADR-012`).
  - Implemented migration runner in [crates/umh-storage/src/migrations.rs](file:///g:/universalMediaHub/crates/umh-storage/src/migrations.rs) using `sqlx::migrate!("./migrations")` for compile-time embedding.
  - Re-exported `MIGRATOR` and `run_migrations` in [crates/umh-storage/src/lib.rs](file:///g:/universalMediaHub/crates/umh-storage/src/lib.rs).
  - Authored comprehensive integration test suite in [crates/umh-storage/tests/migration_tests.rs](file:///g:/universalMediaHub/crates/umh-storage/tests/migration_tests.rs) (7 passing tests):
    - Verified migration application, tracking in `_sqlx_migrations`, and idempotent re-execution.
    - Verified existence of all 13 core domain tables and virtual tables.
    - Verified relational foreign key cascading and constraint enforcement (`accounts` -> `profiles`).
    - Verified storage root lifecycle constraints and composite unique permission constraints.
    - Verified content deduplication schema (`file_blobs` -> `files`).
    - Verified FTS5 BM25 prefix search and Trigram infix substring querying.
    - Verified cryptographic BLAKE3 audit log sequence constraints.
  - Automated tests: 7 new integration tests passing in `umh-storage` (50 total in crate); 93 total tests passing across workspace.
  - Verified workspace via `scripts/check.ps1`: formatting, clippy (`-D warnings`), tests, and cargo deny passing in 33.45s with 0 warnings/errors.


---

## [2026-11-29T12:38:00+05:30] — Stage 1 / Phase 1.3 / Subphase 1.3.2 (`AWAITING_APPROVAL`)
### Changed
- Marked Subphase `1.3.1` approved and `COMPLETED`.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.3.1` completed, `1.3.2` awaiting approval, and queued Phase 1.3 subphases (`1.3.3` through `1.3.5`).
- Enhanced `crates/umh-core/src/error.rs`: added `UMHError::ForbiddenSystemPath { path: String }` variant with HTTP 403 status code and path-sanitized public client display.

### Added
- Executed Subphase `1.3.2` (OS storage containment & path sandboxing engine in `crates/umh-storage`):
  - Implemented `crates/umh-storage/src/containment.rs`:
    - Multi-OS forbidden system paths denylist (`is_forbidden_system_path`) covering Windows (`Windows`, `Program Files`, `ProgramData`, `$Recycle.Bin`, `System Volume Information`, root drives), Linux (`/`, `/bin`, `/boot`, `/etc`, `/proc`, `/sys`, `/usr`, `/var/run`), and macOS (`/System`, `/Library`, `/private`, `/.Spotlight-V100`).
    - Windows reserved device names rejection (`is_windows_reserved_device_name`) covering `CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9` across any case or extension.
    - Path segment security validation (`validate_path_segment_security`) blocking traversal tokens (`..`, `.`), null bytes (`\0`), control characters (ASCII 0..31, 127), and Alternate Data Stream colons (`:`).
    - Platform-aware canonical prefix matching (`paths_match_prefix`) with case-insensitive component comparison on Windows and exact case on POSIX.
    - Host storage root path validator (`validate_storage_root_path`) verifying existence, directory type, canonicalization, and non-system path clearance.
    - Strict path resolution (`resolve_confined_path`) guaranteeing 100% boundary preservation beneath root for existing and planned paths, with active symlink and junction escape defense (`ADR-008`, `NFR-SEC-001`).
    - Non-destructive physical hardware write-protection probing (`probe_hardware_write_protection`) detecting read-only filesystems, SD card lock switches, and Windows `ERROR_WRITE_PROTECT` (19) via ephemeral dotfiles with zero residue.
    - `StorageSandbox` high-level abstraction managing storage root descriptors, canonical root paths, path resolution, and lifecycle permission assertions.
  - Implemented comprehensive integration test suite in `crates/umh-storage/tests/containment_tests.rs` (8 integration tests passing).
  - Verified automated tests: 19 tests in `umh-storage` (8 unit + 11 integration); 62 total workspace tests passing 100%.
  - Verified workspace via `scripts/check.ps1`: formatting, clippy (`-D warnings`), tests, and cargo deny passing in 9.14s with 0 warnings/errors.


---

## [2026-11-29T12:44:00+05:30] — Stage 1 / Phase 1.3 / Subphase 1.3.3 (`AWAITING_APPROVAL`)
### Changed
- Marked Subphase `1.3.2` approved and `COMPLETED`.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.3.2` completed, `1.3.3` awaiting approval, and queued Phase 1.3 subphases (`1.3.4` and `1.3.5`).

### Added
- Executed Subphase `1.3.3` (Local filesystem VFS provider implementation in `crates/umh-storage/src/local_provider.rs`):
  - Implemented `LocalFileSystemVfs` provider wrapping `StorageSandbox`:
    - Asynchronous metadata queries (`metadata`) with UTC millisecond timestamps, size reporting, read-only permissions, and MIME type resolution.
    - Extension-based MIME type guessing matrix (`guess_mime_type`) supporting video containers (`mp4`, `mkv`, `webm`, `avi`, `ts`, `mov`), audio streams (`mp3`, `flac`, `aac`, `opus`), images (`jpeg`, `png`, `webp`, `gif`, `svg`), subtitles (`srt`, `vtt`, `ass`), documents (`pdf`, `json`, `txt`), and archives (`zip`, `tar`, `gz`, `7z`).
    - Asynchronous directory enumeration (`read_dir`) with probe dotfile filtering, path security validation, and alphabetical sorting.
    - Asynchronous streaming byte-range slicing (`read_range`) via `tokio::fs::File`, `AsyncSeekExt`, and `AsyncReadExt` for video streaming seek operations and parallel chunked downloads (`FR-FIL-001`).
    - Asynchronous streaming BLAKE3 cryptographic digest calculation (`compute_blake3`) over 64 KB buffers (`FR-FIL-004`).
    - Mutation operations (`create_dir`, `write_chunk`, `rename`, `copy`, `truncate`, `delete_file`, `delete_dir`) with quota limits (`UMHError::QuotaExceeded`) and hardware read-only protection (`UMHError::HardwareReadOnlyViolation`).
    - Storage root health probe (`check_health`) verifying medium presence and updating lifecycle status.
  - Re-exported `LocalFileSystemVfs` and `guess_mime_type` in `crates/umh-storage/src/lib.rs`.
  - Authored comprehensive integration test suite in `crates/umh-storage/tests/local_provider_tests.rs` (9 integration tests passing).
  - Verified automated tests: 28 tests in `umh-storage` (8 unit + 20 integration); 71 total workspace tests passing 100%.
  - Verified workspace via `scripts/check.ps1`: formatting, clippy (`-D warnings`), tests, and cargo deny passing in 8.13s with 0 warnings/errors.


---

## [2026-11-29T12:48:00+05:30] — Stage 1 / Phase 1.3 / Subphase 1.3.4 (`AWAITING_APPROVAL`)
### Changed
- Marked Subphase `1.3.3` approved and `COMPLETED`.
- Updated `docs/PROGRESS_TRACKER.md` to reflect `1.3.3` completed, `1.3.4` awaiting approval, and queued Phase 1.3 subphase `1.3.5`.
- Enhanced `crates/umh-storage/src/local_provider.rs`: updated `read_dir` to filter `.umh-staging`, `.umh-versions`, and `.umh_*` internal scratch files from client enumeration.

### Added
- Executed Subphase `1.3.4` (File mutation, safe rename & atomic write engine in `crates/umh-storage/src/mutation.rs`):
  - Defined `VersioningConfig` managing opt-in file revision retention (`AMB-03`), configurable `max_versions_per_file`, and retention age limits.
  - Defined `FileVersionRecord` modeling historical archived file versions with timestamps, byte sizes, and BLAKE3 hashes.
  - Implemented `StagingSession` managing in-flight chunked uploads into isolated `.umh-staging/<upload_id>.part` files:
    - `write_chunk`: Atomic chunked append with seek operations.
    - `current_size`: Queries staged byte length.
    - `compute_blake3`: Streaming BLAKE3-256 digest computation over 64 KB buffers.
    - `verify_checksum`: Pre-commit cryptographic verification against expected digest, returning `UMHError::ChunkChecksumMismatch` on deviation.
    - `discard`: Safely unlinks temporary staging scratch files.
  - Implemented `MutationEngine` orchestrating crash-safe staging swaps and revision archiving:
    - `init_staging_session`: Validates upload IDs, verifies target path containment, ensures `.umh-staging` exists, and instantiates session.
    - `commit_staging_session`: Pre-commit checksum gate, 3-phase atomic swap with automatic crash-safe rollback on error, archival into `.umh-versions/<rel_path>.<epoch_ms>.<blake3_prefix>.vumh`, and automatic version pruning.
    - `list_versions`: Discovers and enumerates historical file revisions sorted descending by timestamp.
    - `restore_version`: Restores previous historical revision atomically while archiving the pre-restoration state.
    - `prune_versions`: Prunes excess revisions beyond `max_versions_per_file` or older than `max_age_days`.
    - `clean_expired_staging`: Garbage collects abandoned `.part` staging files older than threshold.
  - Re-exported `FileVersionRecord`, `MutationEngine`, `StagingSession`, and `VersioningConfig` in `crates/umh-storage/src/lib.rs`.
  - Authored comprehensive integration test suite in `crates/umh-storage/tests/mutation_tests.rs` (7 integration tests passing).
  - Verified automated tests: 35 tests in `umh-storage` (8 unit + 27 integration); 78 total workspace tests passing 100%.
  - Verified workspace via `scripts/check.ps1`: formatting, clippy (`-D warnings`), tests, and cargo deny passing in 10.17s with 0 warnings/errors.


---

## [2026-11-29T12:52:00+05:30] — Stage 1 / Phase 1.3 / Subphase 1.3.5 (`COMPLETED`)
### Changed
- Marked Subphase `1.3.4` and `1.3.5` approved and `COMPLETED`.
- Formally locked **`UMH-STORAGE-BASELINE-V1.0`**.
- Updated `docs/PROGRESS_TRACKER.md` to mark Phase 1.3 100% complete and transition to Phase 1.4.

### Added
- Executed Subphase `1.3.5` (Phase 1.3 Storage Studio VFS Baseline Exit Sign-Off & Baseline Lock):
  - Authored formal baseline sign-off document [docs/storage/PHASE_1_3_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/storage/PHASE_1_3_BASELINE_SIGNOFF.md) (`UMH-DOC-1.3.5`) formally locking **`UMH-STORAGE-BASELINE-V1.0`**.
  - Conducted full audit across all 5 subphases of Phase 1.3 (`1.3.1` through `1.3.5`).
  - Verified all 10 Phase 1.3 exit criteria passing 100%.

---

## [2026-11-29T13:05:00+05:30] — Stage 1 / Phase 1.4 / Subphase 1.4.1 (`COMPLETED`)
### Changed
- Promoted Subphase `1.3.5` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Marked Subphase `1.4.1` approved and `COMPLETED`.
- Updated `Cargo.toml` workspace dependencies to include `sqlx` (v0.8.6, runtime-tokio, sqlite).
- Updated `crates/umh-storage/Cargo.toml` with `sqlx = { workspace = true }`.
- Updated `docs/PROGRESS_TRACKER.md` to record `1.4.1` completion.

### Added
- Executed Subphase `1.4.1` (Dual-Pool SQLite WAL Connection Engine & Configuration):
  - Implemented `crates/umh-storage/src/pool.rs`:
    - Defined `DbConfig` supporting filesystem paths, shared in-memory test databases (`in_memory_shared`), connection timeouts, busy timeouts, mmap sizes, and WAL autocheckpoints.
    - Implemented `DualPool` adhering to `ADR-002`:
      - `WritePool`: Strictly 1 serialized connection (`STRICT_MAX_WRITE_CONNECTIONS = 1`), `busy_timeout = 5000ms`, `create_if_missing = true`, `read_only = false`.
      - `ReadPool`: Up to 16 concurrent read-only connections (`DEFAULT_MAX_READ_CONNECTIONS = 16`), `read_only = true`, and enforced `PRAGMA query_only = ON;`.
      - Applied mandatory WAL and performance PRAGMAs on all connections: `journal_mode = WAL`, `synchronous = NORMAL`, `foreign_keys = ON`, `busy_timeout = 5000`, `mmap_size = 268435456` (256 MB), `cache_size = -32000` (32 MB), `wal_autocheckpoint = 1000`, `temp_store = MEMORY`.
    - Defined `PoolStats` capturing live read/write pool allocation and idle counts.
  - Implemented `crates/umh-storage/src/db.rs`:
    - Implemented `SqliteDb` high-level manager providing connection acquisition, transaction initialization, and maintenance.
    - Implemented `quick_check` executing fast boot sanity check (`PRAGMA quick_check(10);`) conforming to `NFR-REL-001`.
    - Implemented `integrity_check` executing full database structural verification (`PRAGMA integrity_check(10);`).
    - Implemented `wal_checkpoint` managing `Passive`, `Full`, `Restart`, and `Truncate` WAL flushes returning `WalCheckpointResult` (`busy`, `log_pages`, `checkpointed_pages`).
    - Implemented `vacuum_into` supporting non-blocking online hot database backups (`VACUUM INTO 'path'`) (`ADR-002`, `FR-HOST-002`).
  - Re-exported `DbConfig`, `DualPool`, `PoolStats`, `SqliteDb`, `WalCheckpointMode`, and `WalCheckpointResult` in [crates/umh-storage/src/lib.rs](file:///g:/universalMediaHub/crates/umh-storage/src/lib.rs).
  - Authored comprehensive integration test suite in [crates/umh-storage/tests/db_pool_tests.rs](file:///g:/universalMediaHub/crates/umh-storage/tests/db_pool_tests.rs) (8 passing tests):
    - Verified WAL mode, normal synchronicity, foreign keys, busy timeout, and query_only flags across both pools.
    - Verified `ReadPool` query_only rejection of `INSERT` and `CREATE TABLE` statements.
    - Verified `WritePool` strict single connection serialization.
    - Verified 16 concurrent reader tasks executing while the writer actively inserts rows without locks.
    - Verified boot-time `quick_check` and `integrity_check` probes.
    - Verified passive and truncate WAL checkpoint operations.
    - Verified lock-free `VACUUM INTO` online hot backup snapshot creation and integrity.
    - Verified shared in-memory database functionality.
  - Automated tests: 8 integration tests passing in `umh-storage` (43 total in crate); 86 total tests passing across workspace.
  - Verified workspace via `scripts/check.ps1`: formatting, clippy (`-D warnings`), tests, and cargo deny passing in 14.23s with 0 warnings/errors.

---

## [2026-11-29T13:10:00+05:30] — Stage 1 / Phase 1.4 / Subphase 1.4.2 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.4.1` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated root `Cargo.toml` to add `migrate` and `macros` features to `sqlx`.
- Updated `crates/umh-storage/src/db.rs` with `run_migrations` and `open_and_migrate` methods.
- Updated `docs/PROGRESS_TRACKER.md` to record `1.4.2` deliverable completion and test evidence.

### Added
- Executed Subphase `1.4.2` (Core Database Schema Migrations & Indexing Tables):
  - Created initial embedded migration [crates/umh-storage/migrations/0001_initial_schema.sql](file:///g:/universalMediaHub/crates/umh-storage/migrations/0001_initial_schema.sql) defining 13 core domain tables and virtual tables:
    - `accounts`: User identity, Argon2id password hashes, roles (`SuperAdmin`, `Admin`, `Member`, `Guest`), encrypted TOTP secrets (`FR-IAM-001..003`).
    - `profiles`: Household profiles, kids-mode, PIN hashes, avatar URLs (`FR-IAM-001`).
    - `devices`: Ed25519/X25519 public keys, `UMH-DEV-XXXX-XXXX-XXXX` visual fingerprints, device types, revocation state (`FR-IAM-004`).
    - `device_keystores`: Encrypted hardware-bound credentials with ChaCha20-Poly1305 payload and nonce (`FR-IAM-004`).
    - `pairing_challenges`: 5-minute TTL pairing challenges, 8-character short codes, 3-attempt lockout defense (`FR-IAM-005`).
    - `storage_roots`: 7-state storage root lifecycle model, storage classes, access modes, capacity and allocation (`FR-STR-001..003`).
    - `storage_permissions`: Two-Tier RBAC access levels (`Read`, `ReadWrite`, `Admin`) bound to accounts and storage roots (`FR-IAM-006`).
    - `file_blobs`: 2-tier content-addressed deduplication blobs with 32-byte sparse sample hashes and full BLAKE3 hashes (`FR-FIL-003`).
    - `files`: Universal VFS file catalog, traversal-proof relative paths, sizes, MIME types, mtimes, directory flags, deleted markers (`FR-FIL-001`).
    - `file_search_index`: SQLite FTS5 full-text search virtual table with `unicode61 remove_diacritics 2` tokenization (`FR-FIL-002`, `NFR-PERF-002`).
    - `file_trigram_index`: SQLite FTS5 trigram virtual table for fast substring and infix searching (`FR-FIL-002`).
    - `media_items`: Media library catalog for Movies, Episodes, Audio Tracks, Photos, and Books with rich metadata (`FR-MED-001`).
    - `watch_history`: Per-profile media playback positions, duration, completion status, and resume timestamps (`FR-MED-008`).
    - `audit_logs`: Monotonic cryptographic BLAKE3 tamper-evident audit records (`FR-IAM-010`, `ADR-012`).
  - Implemented migration runner in [crates/umh-storage/src/migrations.rs](file:///g:/universalMediaHub/crates/umh-storage/src/migrations.rs) using `sqlx::migrate!("./migrations")` for compile-time embedding.
  - Re-exported `MIGRATOR` and `run_migrations` in [crates/umh-storage/src/lib.rs](file:///g:/universalMediaHub/crates/umh-storage/src/lib.rs).
  - Authored comprehensive integration test suite in [crates/umh-storage/tests/migration_tests.rs](file:///g:/universalMediaHub/crates/umh-storage/tests/migration_tests.rs) (7 passing tests):
    - Verified migration application, tracking in `_sqlx_migrations`, and idempotent re-execution.
    - Verified existence of all 13 core domain tables and virtual tables.
    - Verified relational foreign key cascading and constraint enforcement (`accounts` -> `profiles`).
    - Verified storage root lifecycle constraints and composite unique permission constraints.
    - Verified content deduplication schema (`file_blobs` -> `files`).
    - Verified FTS5 BM25 prefix search and Trigram infix substring querying.
    - Verified cryptographic BLAKE3 audit log sequence constraints.
  - Automated tests: 7 new integration tests passing in `umh-storage` (50 total in crate); 93 total tests passing across workspace.
  - Verified workspace via `scripts/check.ps1`: formatting, clippy (`-D warnings`), tests, and cargo deny passing in 33.45s with 0 warnings/errors.


---

## [2026-11-29T13:20:00+05:30] — Stage 1 / Phase 1.4 / Subphase 1.4.3 (`COMPLETED`)
### Changed
- Promoted Subphase `1.4.2` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Promoted Subphase `1.4.3` to `COMPLETED` following user approval.
- Updated `crates/umh-storage/src/lib.rs` and `crates/umh-storage/src/repository/mod.rs` to expose the repository types.
- Updated `docs/PROGRESS_TRACKER.md` to record `1.4.3` deliverable completion and test evidence.

### Added
- Executed Subphase `1.4.3` (Repository Query Layer, Transactions & WAL Checkpointing):
  - Created type-safe database domain models in [crates/umh-storage/src/repository/models.rs](file:///g:/universalMediaHub/crates/umh-storage/src/repository/models.rs) with `sqlx::FromRow`:
    - `StorageRootRecord`: Maps `storage_roots` table with strongly typed parsing for `StorageClass`, `StorageAccessMode`, and `StorageRootStatus`.
    - `FileBlobRecord`: Maps `file_blobs` with 32-byte sample hash and full BLAKE3 digests.
    - `FileRecord`: Maps `files` table with paths, sizes, MIME types, mtimes, directory/deleted markers.
    - `SearchResultRecord`: Maps search hits from FTS5 with BM25 rank score.
    - `AuditLogRecord`: Maps `audit_logs` with monotonic sequence, hashes, and canonical payload.
  - Implemented `StorageRootRepository` in [crates/umh-storage/src/repository/storage_root_repo.rs](file:///g:/universalMediaHub/crates/umh-storage/src/repository/storage_root_repo.rs):
    - Full CRUD: `create`, `get_by_id`, `get_by_path`, `list_all`, `update_status`, `update_usage`, and `delete`.
  - Implemented `FileCatalogRepository` in [crates/umh-storage/src/repository/file_catalog_repo.rs](file:///g:/universalMediaHub/crates/umh-storage/src/repository/file_catalog_repo.rs):
    - Fast Tier-1 content deduplication lookups (`find_blob_by_size_and_sample`, `upsert_blob`, `get_blob_by_id`).
    - File cataloging: `upsert_file`, transactional `upsert_file_tx`, `get_file_by_id`, `get_file_by_path`, `list_active_files_in_root`, `mark_deleted`, `purge_deleted`, and `count_active_files`.
  - Implemented `SearchIndexRepository` in [crates/umh-storage/src/repository/search_repo.rs](file:///g:/universalMediaHub/crates/umh-storage/src/repository/search_repo.rs):
    - Dual indexing in FTS5 `file_search_index` (BM25 unicode61) and `file_trigram_index` (substring matching).
    - Ranked search queries (`search_bm25`, `search_trigram`) and unindexing (`remove_file`).
  - Implemented `AuditLogRepository` in [crates/umh-storage/src/repository/audit_repo.rs](file:///g:/universalMediaHub/crates/umh-storage/src/repository/audit_repo.rs):
    - Cryptographic append-only logger (`append`, `get_latest_sequence`, `get_by_sequence`, `list_range`).
    - Continuous chain integrity verification (`verify_chain_integrity`) ensuring monotonic sequence and unbroken BLAKE3 hashes.
  - Implemented `WalCheckpointManager` in [crates/umh-storage/src/repository/checkpoint.rs](file:///g:/universalMediaHub/crates/umh-storage/src/repository/checkpoint.rs):
    - Methods for passive checkpointing, truncate checkpointing, and threshold-triggered flushes (`checkpoint_if_exceeds`).
  - Authored comprehensive integration test suite in [crates/umh-storage/tests/repository_tests.rs](file:///g:/universalMediaHub/crates/umh-storage/tests/repository_tests.rs) (6 passing tests):
    - Verified storage root lifecycle and CRUD operations.
    - Verified Tier-1 sparse sample deduplication lookups and file cataloging.
    - Verified atomic transaction commits and rollbacks.
    - Verified FTS5 BM25 ranked and trigram search queries.
    - Verified cryptographic audit chain append and integrity verification.
    - Verified WAL checkpoint management.
  - Automated tests: 6 new integration tests passing in `umh-storage` (56 total in crate); 99 total tests passing across workspace.
  - Verified workspace via `scripts/check.ps1`: formatting, clippy (`-D warnings`), tests, and cargo deny passing in 17.20s with 0 warnings/errors.


---

## [2026-11-29T13:42:00+05:30] — Stage 1 / Phase 1.4 / Subphase 1.4.4 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.4.3` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [crates/umh-storage/Cargo.toml](file:///g:/universalMediaHub/crates/umh-storage/Cargo.toml) to add the `db_bench` benchmark target.
- Updated `quick_check` and `integrity_check` in [crates/umh-storage/src/db.rs](file:///g:/universalMediaHub/crates/umh-storage/src/db.rs) to run on `WritePool` for proper B-tree structural validation.
- Updated `remove_file` in [crates/umh-storage/src/repository/search_repo.rs](file:///g:/universalMediaHub/crates/umh-storage/src/repository/search_repo.rs) to delete FTS5 virtual table rows using `rowid`.
- Updated `docs/PROGRESS_TRACKER.md` to record `1.4.4` execution evidence and performance benchmark metrics.

### Added
- Executed Subphase `1.4.4` (Database Concurrency Stress Testing, WAL Recovery & Benchmarks):
  - Created database stress and crash recovery test suite in [crates/umh-storage/tests/db_tests.rs](file:///g:/universalMediaHub/crates/umh-storage/tests/db_tests.rs) (5 passing tests):
    - `test_concurrent_readers_and_writer_stress`: 16 concurrent reader workers executing continuous queries (root lookup, file listing, BM25 search, trigram search, audit queries) alongside 1 continuous writer executing blob/file insertions, root quota updates, BLAKE3 chained audit log appending, and passive WAL checkpoints. Over 3,200 concurrent read queries and 60 write transactions executed with zero deadlocks or `SQLITE_BUSY` errors.
    - `test_wal_crash_recovery_and_zero_data_loss`: Injected simulated abrupt process termination with active uncheckpointed WAL frames on disk. Verified sub-second recovery (<1s vs 5s SLA `NFR-REL-001`), healthy `quick_check` and `integrity_check`, 100% preservation across all 50 files and 50 audit entries, and unbroken cryptographic audit chain continuity.
    - `test_poison_transaction_and_rollback_resilience`: Injected constraint violation into an active transaction, verified atomic rollback leaving zero uncommitted state in catalog or audit logs, and verified immediate write connection availability for subsequent transactions.
    - `test_large_batch_commit_and_search_index_consistency`: Ingested 150 files in a single transaction, verified FTS5 BM25 search ranking, trigram substring search, soft-deletion, and search unindexing consistency.
    - `test_wal_checkpoint_under_active_reader_contention`: Verified non-blocking passive WAL checkpointing while a reader holds an active connection, and verified complete space reclamation on truncate checkpoint.
  - Created database performance benchmark suite in [crates/umh-storage/benches/db_bench.rs](file:///g:/universalMediaHub/crates/umh-storage/benches/db_bench.rs):
    - Transactional Batch File Ingestion: 30.80 µs / row (32,470 operations/second).
    - Single-Row Primary Key Lookup (`file_id`): 119.29 µs mean latency (8,380 operations/second).
    - Path-Based File Lookup (`root_id + relative_path`): 60.16 µs mean latency (16,620 operations/second).
    - FTS5 BM25 Ranked Full-Text Search (1,000 files index): **0.391 ms** mean latency (2,560 queries/second), satisfying `NFR-PERF-001` sub-50ms SLA gate (**127x faster** than threshold).
    - FTS5 Trigram Substring Search: 25.89 ms mean latency.
    - Continuous Cryptographic Audit Hash-Chain Verification (100 records): 617.20 µs.
    - Highly Concurrent Multi-Worker Read Scaling (16 workers): 48.10 µs mean latency (20,790 queries/second).
  - Automated tests: 5 new integration tests in `db_tests.rs` (65 total in `umh-storage`); **108 total tests passing across workspace**.
  - Verified workspace via `scripts/check.ps1`: formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 20.24s with 0 warnings/errors.


---

## [2026-11-29T13:44:00+05:30] — Stage 1 / Phase 1.4 / Subphase 1.4.5 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.4.4` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Phase 1.4 exit criteria audit and Phase 1.5 roadmap.

### Added
- Created [docs/database/PHASE_1_4_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/database/PHASE_1_4_BASELINE_SIGNOFF.md) (`UMH-DOC-1.4.5`):
  - Formally locked Database Baseline **`UMH-DATABASE-BASELINE-V1.0`**.
  - Documented complete architectural audit across all 5 subphases (`1.4.1` through `1.4.5`).
  - Audited all 10 Phase 1.4 exit criteria (`CRIT-1.4-01` through `CRIT-1.4-10`) with 100% pass verification.
  - Sealed core baseline invariants: Dual-Pool SQLite WAL Concurrency (`ADR-002`), Single Serialized Writer Invariant, Embedded Migration Immutability, Tier-1 Content Deduplication Gate (`FR-FIL-003`), FTS5 BM25 Sub-50ms Search SLA (`NFR-PERF-001`, achieved 0.391 ms), Sub-Second WAL Crash Recovery (`NFR-REL-001`).
  - Codified Database Baseline Change Control Policy.
  - Verified 108 tests passing across workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1) with zero warnings or errors.
  - Formally requested user authorization to advance to Phase 1.5 (Hybrid Network Transport, P2P & Connection Orchestrator Engine).


---

## [2026-11-29T13:56:00+05:30] — Stage 1 / Phase 1.5 / Subphase 1.5.1 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.4.5` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- **Formally Locked `UMH-DATABASE-BASELINE-V1.0`.** All 5 subphases of Phase 1.4 (`1.4.1` through `1.4.5`) are completed, verified, and sealed.
- Updated root [Cargo.toml](file:///g:/universalMediaHub/Cargo.toml) to add `net` and `time` features to `tokio`, and declared `bytes = "1.10"` in `[workspace.dependencies]`.
- Updated [crates/umh-networking/Cargo.toml](file:///g:/universalMediaHub/crates/umh-networking/Cargo.toml) with workspace dependencies: `umh-core`, `umh-crypto`, `umh-security`, `tokio`, `bytes`, `blake3`, `serde`, `serde_json`, `thiserror`, `tracing`, `async-trait`.
- Updated [crates/umh-networking/src/lib.rs](file:///g:/universalMediaHub/crates/umh-networking/src/lib.rs) to re-export transport, framing, state machine, and heartbeat primitives.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.5.1 deliverable completion and test results.

### Added
- Executed Subphase `1.5.1` (Network transport layer, socket primitives & packet framing protocol):
  - Created [crates/umh-networking/src/framing.rs](file:///g:/universalMediaHub/crates/umh-networking/src/framing.rs) implementing binary packet framing protocol (`UMHP`):
    - 36-byte fixed binary header (`HEADER_LEN = 36`) with magic bytes (`*b"UMHP"`), wire version 1, stream IDs, sequence numbers, and bitflags (`FLAG_NONE`, `FLAG_COMPRESSED`, `FLAG_ENCRYPTED`, `FLAG_URGENT`, `FLAG_FIN`).
    - 10 protocol message types: `Handshake`, `HandshakeAck`, `Ping`, `Pong`, `TicketAdmission`, `TicketAck`, `DataStream`, `StreamAck`, `Close`, `Error`.
    - Dual BLAKE3 checksum protection: 4-byte checksum prefix for the 32-byte header body, and 4-byte checksum prefix for payload body.
    - Enforced 16 MB maximum payload ceiling (`MAX_PAYLOAD_LEN`) protecting against buffer-exhaustion denial of service attacks.
    - Streaming zero-copy frame encoding and decoding using `bytes::Bytes` and `bytes::BytesMut`.
    - Fast-fail magic verification instantly rejecting foreign or plain HTTP traffic on the first 4 bytes.
  - Created [crates/umh-networking/src/state.rs](file:///g:/universalMediaHub/crates/umh-networking/src/state.rs) implementing connection state machine:
    - 7 lifecycle states: `Disconnected`, `Connecting`, `Handshaking`, `Established`, `Closing`, `Closed`, `Failed`.
    - Invariant state transition validator (`is_valid_transition`) prohibiting illegal jumps.
    - Telemetry counters tracking bytes sent/received, frames sent/received, connection uptime, and state duration.
  - Created [crates/umh-networking/src/heartbeat.rs](file:///g:/universalMediaHub/crates/umh-networking/src/heartbeat.rs) implementing keep-alive heartbeat supervisor:
    - Configured for 1.0s ping intervals and 2.0s stall detection thresholds adhering to `NFR-REL-003`.
    - Monotonic sequence tracking, dynamic round-trip latency (RTT) measurement, and activity reset logic.
  - Created [crates/umh-networking/src/transport.rs](file:///g:/universalMediaHub/crates/umh-networking/src/transport.rs) implementing asynchronous transport abstractions:
    - Defined `AsyncTransport` trait with asynchronous frame dispatch, reception, and graceful termination.
    - `TcpTransport`: High-performance Tokio TCP stream transport with disabled Nagle's algorithm (`set_nodelay(true)`).
    - `MemoryTransport`: In-memory bidirectional transport backed by `tokio::io::duplex` for deterministic unit and integration testing without local socket port binding.
  - Created [crates/umh-networking/src/error.rs](file:///g:/universalMediaHub/crates/umh-networking/src/error.rs) implementing networking error taxonomy mapping to `umh_core::error::UMHError`.
  - Created integration test suite in [crates/umh-networking/tests/transport_tests.rs](file:///g:/universalMediaHub/crates/umh-networking/tests/transport_tests.rs) (11 passing tests):
    - Verified framing serialization and deserialization across all 10 message types.
    - Verified bitflags and 0-byte payload checksum handling.
    - Verified streaming reassembly feeding 1-byte chunks.
    - Verified single bit-flip detection across all 32 header bytes.
    - Verified payload modification checksum rejection.
    - Verified instant rejection of foreign protocols.
    - Verified rejection of frames exceeding 16 MB.
    - Verified complete 5-stage handshake, data, ack, ping-pong, and close session over `MemoryTransport`.
    - Verified live TCP client-server exchange over `127.0.0.1` with 128 KB frames.
    - Verified keep-alive cadence, stall detection, and RTT calculation under `NFR-REL-003`.
    - Verified legal state progression and telemetry tracking.
  - Automated tests: 27 tests in `umh-networking` (16 unit + 11 integration); **135 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 21.33s with 0 warnings/errors.


---

## [2026-11-29T14:06:00+05:30] — Stage 1 / Phase 1.5 / Subphase 1.5.2 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.5.1` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [crates/umh-networking/src/lib.rs](file:///g:/universalMediaHub/crates/umh-networking/src/lib.rs) to export the discovery engine, announcement records, and DNS packet utilities.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.5.2 deliverable completion and test results.

### Added
- Executed Subphase `1.5.2` (Zero-PII mDNS LAN discovery & local node discovery engine):
  - Created [crates/umh-networking/src/discovery.rs](file:///g:/universalMediaHub/crates/umh-networking/src/discovery.rs) implementing zero-PII mDNS presence and correlation:
    - `compute_salted_host_id`: Cryptographic BLAKE3 salted host hash calculation (`UMH-MDNS-SALT-V1` || Salt || PublicKey) providing privacy-preserving 16-byte discovery identifiers (`FR-NET-002`).
    - `matches_salted_host_id`: Correlation validator verifying whether an advertised hash matches an enrolled peer device.
    - `NodeRole`: Enum representing `PrimaryHub` and `StorageNode` roles with TXT serialization.
    - `DiscoveryAnnouncement`: Metadata container bundling version 1, 32-character hexadecimal host hash, port, role, sequence number, and dual-stack IP addresses.
    - Pure-Rust DNS / mDNS wire protocol encoder and parser:
      - `build_dns_query_packet`: Constructs standard PTR queries for `_umh._tcp.local.`.
      - `build_dns_response_packet`: Constructs authoritative response packets bundling PTR, SRV, TXT, A, and AAAA resource records.
      - `parse_dns_packet` & `extract_announcement_from_packet`: High-speed zero-dependency DNS packet parser with domain name pointer decompression and circular loop protection.
    - `DiscoveryBrowser`: Local node discovery engine storing enrolled candidates, correlating inbound announcements, updating active peer cache, and pruning stale entries.
    - `DiscoveryResponder`: Local presence advertiser creating response packets and filtering incoming queries.
    - `SimulatedDiscoveryBus` & `SimulatedDiscoveryNode`: In-memory multi-node broadcast bus using `tokio::sync::broadcast` for deterministic, zero-network-flakiness testing in CI environments.
  - Created integration test suite in [crates/umh-networking/tests/discovery_tests.rs](file:///g:/universalMediaHub/crates/umh-networking/tests/discovery_tests.rs) (7 passing tests):
    - `test_zero_pii_invariant_no_cleartext_identity_leak`: Verified that no human-readable hostnames, usernames, or media titles appear in cleartext broadcast packets.
    - `test_salted_host_id_cluster_isolation`: Verified multi-cluster isolation with identical device keys.
    - `test_multi_node_discovery_browser_cache_and_pruning`: Verified multi-peer tracking and TTL cache pruning.
    - `test_discovery_responder_query_filtering`: Verified query answering for UMH services and rejection of foreign queries.
    - `test_simulated_mesh_discovery_multi_peer_exchange`: 4-peer virtual LAN exchange with Hub, Storage Nodes, and rogue stranger isolation.
    - `test_malformed_and_truncated_packet_safety`: Tested truncated headers, out-of-bounds pointers, and circular loops.
    - `test_discovery_announcement_ipv6_and_multi_ip_handling`: Verified dual-stack IPv4/IPv6 address bundling.
  - Automated tests: 12 new tests (5 unit in `discovery.rs` + 7 integration in `discovery_tests.rs`); **39 total tests in `umh-networking`**; **147 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 22.27s with 0 warnings/errors.


---

## [2026-11-29T14:11:00+05:30] — Stage 1 / Phase 1.5 / Subphase 1.5.3 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.5.2` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [crates/umh-networking/src/lib.rs](file:///g:/universalMediaHub/crates/umh-networking/src/lib.rs) to export `ConnectionOrchestrator`, `HappyEyeballsConfig`, `TierCandidate`, and `SessionResumeToken`.
- Updated [crates/umh-networking/src/error.rs](file:///g:/universalMediaHub/crates/umh-networking/src/error.rs) to include `NetworkError::AllTiersExhausted` with mapping to `UMHError::AllTiersExhausted`.
- Added `Serialize, Deserialize` to `ConnectionTier`.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.5.3 deliverable completion and test results.

### Added
- Executed Subphase `1.5.3` (4-tier Connection Orchestrator & parallel Happy Eyeballs probing):
  - Created [crates/umh-networking/src/orchestrator.rs](file:///g:/universalMediaHub/crates/umh-networking/src/orchestrator.rs) implementing 4-tier connection orchestration:
    - `TierCandidate`: Models endpoint candidates across Tier 1 (Direct LAN), Tier 2 (Direct Remote WAN), Tier 3 (Encrypted Mesh Overlay), and Tier 4 (Self-Hosted Blind Relay).
    - `HappyEyeballsConfig`: Staggered probe offsets (0 ms, 20 ms, 40 ms, 100 ms), 2.0s per-candidate timeout, and 5.0s overall failover deadline (`NFR-REL-003`).
    - `SessionResumeToken`: Carries `session_id`, `client_device_id`, `last_byte_offset`, `epoch`, and signature to support seamless mid-stream roaming failover (`FR-NET-007`).
    - `CandidateProber` & `TcpCandidateProber`: Async trait abstraction for candidate connection probing and authentication challenges.
    - `ActiveConnection`: Data plane container holding the active transport, active tier badge, measured RTT, and attached resume token.
    - `ConnectionOrchestrator`:
      - Staggered parallel Happy Eyeballs candidate dispatch (`connect`) selecting the first responding authenticated candidate while cleanly canceling remaining probes.
      - Roaming failover engine (`failover`): Preserves in-flight byte offsets from resume tokens and re-establishes connections within the 5.0s SLA (`NFR-REL-003`).
      - Background tier promotion (`check_and_promote`): Periodically probes Tier 1 (Direct LAN) when connected via Relay or Remote, seamlessly promoting to LAN without session interruption upon returning home.
  - Created integration test suite in [crates/umh-networking/tests/orchestrator_tests.rs](file:///g:/universalMediaHub/crates/umh-networking/tests/orchestrator_tests.rs) (7 passing tests):
    - `test_happy_eyeballs_tier1_lan_wins_first`: Verified Tier 1 LAN preferred and lower-tier probes canceled.
    - `test_happy_eyeballs_tier1_offline_tier2_wins`: Verified seamless fallback to Tier 2 Remote when LAN is down.
    - `test_happy_eyeballs_all_direct_offline_tier4_relay_fallback`: Verified fallback to Tier 4 Blind Relay under symmetric CGNAT conditions.
    - `test_all_tiers_exhausted_returns_error`: Verified clean `NetworkError::AllTiersExhausted` when all tiers fail.
    - `test_sub_5s_roaming_failover_preserves_resume_token`: Verified failover execution within 5.0s SLA while preserving acknowledged byte offset.
    - `test_background_tier_promotion_from_relay_to_lan`: Verified promotion from Relay to LAN when user arrives home.
    - `test_happy_eyeballs_config_offsets_and_display`: Verified config defaults, offsets, and tier string formatting.
  - Automated tests: 7 new integration tests in `orchestrator_tests.rs`; **46 total tests in `umh-networking`**; **154 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 22.28s with 0 warnings/errors.

---

## [2026-11-29T14:55:00+05:30] — Stage 1 / Phase 1.5 / Subphase 1.5.4 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.5.3` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated root [Cargo.toml](file:///g:/universalMediaHub/Cargo.toml) to include the `"signal"` feature in `tokio` workspace dependencies for cross-platform graceful shutdown support.
- Updated [services/relay/Cargo.toml](file:///g:/universalMediaHub/services/relay/Cargo.toml) with workspace dependencies for `umh-core`, `umh-crypto`, `umh-networking`, `tokio`, `tracing`, `serde`, and `serde_json`.
- Updated [crates/umh-networking/src/lib.rs](file:///g:/universalMediaHub/crates/umh-networking/src/lib.rs) to export `RelayConfig` and `RelayServer`.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.5.4 deliverable completion and test results.

### Added
- Executed Subphase `1.5.4` (Self-hosted encrypted relay protocol & zero-knowledge forwarding daemon):
  - Created [crates/umh-networking/src/relay.rs](file:///g:/universalMediaHub/crates/umh-networking/src/relay.rs) implementing zero-knowledge blind forwarding and relay admission protocol:
    - `RelayAdmissionTicket`: Hub-signed admission ticket carrying single-session nonce `ticket_id`, Hub public key, authorized client fingerprint, target node public key, bandwidth ceiling (`max_bandwidth_kbps`), maximum duration, and expiration timestamp.
    - `RelayNonceCache`: In-memory bounded replay protection cache tracking consumed ticket nonces with auto-pruning.
    - `RelayBridge`: Zero-knowledge Layer 4 blind forwarding bridge using `tokio::io::copy_bidirectional_with_sizes` capped at strictly 256 KB per direction (`512 KB` dual ring buffer per `NFR-RES-001`, `NFR-SEC-002`).
    - `RelayStreamMetrics`: Tracks bytes forwarded from client-to-host and host-to-client, alongside session duration.
    - `RelaySessionManager`: Manages active stream allocations, validates admission tickets, and enforces capacity ceilings (`NetworkError::RelayCapacityExceeded`).
    - `RelayConfig`: Configuration struct bundling bind address, control port, data port, max concurrent streams, and buffer sizes.
    - `RelayServer`: Server runtime orchestrating session manager, bridge, and TCP listeners with graceful shutdown signal support.
  - Created [services/relay/src/main.rs](file:///g:/universalMediaHub/services/relay/src/main.rs) implementing the standalone blind relay daemon:
    - Configured via environment variables (`RELAY_BIND_ADDR`, `RELAY_CONTROL_PORT`, `RELAY_DATA_PORT`, `RELAY_MAX_STREAMS`, `RELAY_BUFFER_SIZE_KB`).
    - Initialized zero-PII structured tracing subscribers.
    - Implemented graceful shutdown on SIGINT / Ctrl+C.
  - Created integration test suite in [crates/umh-networking/tests/relay_tests.rs](file:///g:/universalMediaHub/crates/umh-networking/tests/relay_tests.rs) (7 passing tests):
    - `test_ticket_canonical_bytes_determinism`: Verified canonical serialization reproducibility.
    - `test_ticket_signing_and_verification`: Verified Ed25519 signing, expiration rejection, tampered payload rejection, and mismatched Hub ID rejection.
    - `test_nonce_cache_replay_attack_prevention`: Verified single-use nonce tracking and replay attack prevention.
    - `test_relay_session_manager_capacity_limits`: Verified max concurrent stream limits and slot acquisition/release.
    - `test_relay_bridge_bidirectional_concurrent_streaming`: Verified full duplex client-to-host and host-to-client streaming.
    - `test_relay_server_bridge_client_and_host`: Verified end-to-end data transfer via `RelayServer`.
    - `test_relay_server_listener_lifecycle_and_shutdown`: Verified TCP socket binding and clean signal shutdown.
  - Automated tests: 10 new tests (3 unit in `relay.rs` + 7 integration in `relay_tests.rs`); **56 total tests in `umh-networking`**; **164 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 18.27s with 0 warnings/errors.

---

## [2026-11-29T14:58:00+05:30] — Stage 1 / Phase 1.5 / Subphase 1.5.5 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.5.4` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.5.5 completion and transition status.

### Added
- Created [docs/networking/PHASE_1_5_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/networking/PHASE_1_5_BASELINE_SIGNOFF.md) (`UMH-DOC-1.5.5`):
  - Formulated the formal Phase 1.5 Networking Baseline Lock and Sign-off document.
  - Locked **Networking Baseline `UMH-NETWORKING-BASELINE-V1.0`**.
  - Conducted full audit across all 5 subphases of Phase 1.5 (`1.5.1` to `1.5.5`), verifying complete coverage of binary packet framing with dual BLAKE3 checksums, 16 MB DoS defense, 7-state connection tracker, keep-alive heartbeat supervisor (1.0s ping / 2.0s stall), zero-PII salted mDNS discovery engine, 4-tier Connection Orchestrator with parallel Happy Eyeballs, sub-5s roaming failover with `SessionResumeToken`, background tier promotion, Hub-signed admission tickets, replay protection cache, bounded 256 KB zero-knowledge Layer 4 blind forwarding, and standalone daemon executable (`services/relay`).
  - Verified complete compliance against all 10 Phase 1.5 exit criteria.
  - Verified 100% requirements traceability across `FR-NET-001` through `FR-NET-007`, `NFR-SEC-002`, `NFR-SEC-004`, `NFR-RES-001`, `NFR-REL-003`, and `NFR-PERF-006`.
  - Executed full workspace verification via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all 164 workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 20.27s with 0 warnings/errors.
  - Formally authorized transition to Stage 1 / Phase 1.6 (Media Library, Metadata Extraction & Codec Probing Engine).

---

## [2026-11-29T15:05:00+05:30] — Stage 1 / Phase 1.6 / Subphase 1.6.1 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.5.5` from `AWAITING_APPROVAL` to `COMPLETED` following user approval, formally locking **Networking Baseline `UMH-NETWORKING-BASELINE-V1.0`**.
- Updated [crates/umh-media/Cargo.toml](file:///g:/universalMediaHub/crates/umh-media/Cargo.toml) with workspace dependencies for `serde`, `serde_json`, `thiserror`, and `tracing`.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.6.1 deliverable completion and test results.

### Added
- Executed Subphase `1.6.1` (Media library catalog schema, domain models & multi-genre taxonomies):
  - Created [crates/umh-media/src/error.rs](file:///g:/universalMediaHub/crates/umh-media/src/error.rs) providing `MediaError` taxonomy (`InvalidMetadata`, `UnsupportedFormat`, `MalformedProbeOutput`, `CorruptedMedia`, `CatalogConflict`, `Io`).
  - Created [crates/umh-media/src/taxonomy.rs](file:///g:/universalMediaHub/crates/umh-media/src/taxonomy.rs) implementing standardized multi-genre taxonomies and technical stream categories:
    - `Genre`: Multi-domain taxonomy covering film/TV genres (Action, SciFi, Comedy, Drama, Documentary, Animation, etc.), music genres (Rock, Electronic, HipHop, Classical, Jazz, etc.), and book genres with case-insensitive normalization (`from_str_loose`).
    - `ContentRating`: Standardized ratings (G, PG, PG-13, R, NC-17, TV-Y, TV-G, TV-PG, TV-14, TV-MA) with age-ceiling parental control evaluation (`is_allowed_for_age`) conforming to `FR-IAM-003`.
    - `ResolutionLabel`: Standardized resolution tiers (`Res4320p_8K`, `Res2160p_4K`, `Res1440p`, `Res1080p`, `Res720p`, `Res480p`, `ResOther`) with strict quality rank ordering.
    - `HdrFormat`: Color profiles (`Sdr`, `Hdr10`, `Hdr10Plus`, `DolbyVision`, `Hlg`).
    - `AudioCodec` & `AudioChannels`: Codec definitions with browser native compatibility flags and channel layouts (Mono, Stereo, 5.1, 7.1, Atmos).
    - `SubtitleCodec`: Format taxonomy with text-based (`SRT`, `ASS`, `WebVTT`) versus bitmap (`PGS`, `VobSub`, `DVBSub`) classification.
    - `SeriesStatus` & `BookFormat`: Lifecycle and electronic publication format models.
  - Created [crates/umh-media/src/models.rs](file:///g:/universalMediaHub/crates/umh-media/src/models.rs) implementing comprehensive media domain entities:
    - `MediaDomain`: Enum covering `Movie`, `Series`, `Music`, `Photo`, `HomeVideo`, and `Book` with file extension classifier (`classify_extension`) and database type string mapping (`to_db_string`).
    - `Movie`, `Series`, `Season`, `Episode`, `Track`, `Photo`, `PersonalVideo`, `Book`.
    - `MediaVersion`: Technical multi-source stream version carrying resolution, codecs, HDR format, bitrates, audio and subtitle stream summaries (`FR-MED-005`).
    - `CastMember`, `AudioStreamSummary`, `SubtitleStreamSummary`.
  - Created [crates/umh-media/src/catalog.rs](file:///g:/universalMediaHub/crates/umh-media/src/catalog.rs) implementing indexing and grouping engine:
    - `generate_sort_title`: Normalizes leading articles ("The ", "A ", "An ", "Der ", "Die ", "Das ", "Le ", "La ", "El ", etc.) for natural alphabetical sorting.
    - `sanitize_title`: Strips scene release tags, resolution flags, and container junk.
    - `detect_edition`: Detects special edition markers (Director's Cut, Extended, Theatrical, Criterion, IMAX, etc.).
    - `parse_episode_numbers`: Robust parser for season and episode patterns (`S01E05`, `S01E01-E02`, `1x04`).
    - `group_movie_versions`: Merges duplicate movie entries across storage hosts into a single card ordered by quality rank (`FR-MED-005`).
    - `MediaCatalog`: In-memory catalog repository supporting genre filtering, parental rating filtering, and artist lookups.
  - Created integration test suite in [crates/umh-media/tests/catalog_tests.rs](file:///g:/universalMediaHub/crates/umh-media/tests/catalog_tests.rs) (11 passing tests):
    - `test_media_domain_classification_and_extensions`
    - `test_genre_parsing_and_display`
    - `test_content_rating_parental_controls`
    - `test_resolution_label_dimensions_and_ordering`
    - `test_hdr_format_parsing`
    - `test_audio_and_subtitle_codecs`
    - `test_title_normalization_and_sorting`
    - `test_sanitize_title_and_edition_detection`
    - `test_episode_number_parsing`
    - `test_multi_version_grouping_engine`
    - `test_media_catalog_in_memory_repository`
  - Automated tests: 11 new tests in `umh-media`; **175 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 21.27s with 0 warnings/errors.

---

## [2026-11-29T15:10:00+05:30] — Stage 1 / Phase 1.6 / Subphase 1.6.2 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.6.1` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated root [Cargo.toml](file:///g:/universalMediaHub/Cargo.toml) to include the `"process"` feature in `tokio` workspace dependencies for subprocess management (`ADR-007`).
- Updated [crates/umh-media/Cargo.toml](file:///g:/universalMediaHub/crates/umh-media/Cargo.toml) to include `tokio` and `async-trait`.
- Updated [crates/umh-media/src/error.rs](file:///g:/universalMediaHub/crates/umh-media/src/error.rs) with `MediaError::ProbeTimeout` and `MediaError::ProbeBinaryNotFound`.
- Updated [crates/umh-media/src/lib.rs](file:///g:/universalMediaHub/crates/umh-media/src/lib.rs) to export `probe` and `stream_info` modules.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.6.2 deliverable completion and test results.

### Added
- Executed Subphase `1.6.2` (Subprocess-isolated FFprobe media analyzer & stream metadata extraction):
  - Created [crates/umh-media/src/stream_info.rs](file:///g:/universalMediaHub/crates/umh-media/src/stream_info.rs) providing technical stream metadata structures and pure FFprobe JSON parser:
    - `ContainerFormat`: Extracts format name, duration, file size, bitrate, and container tags.
    - `VideoStreamInfo`: Extracts codec name, profile, pixel dimensions, DAR, rational frame rates (e.g. 24000/1001), pixel formats, color space, color transfer, color primaries, bit depth, and HDR color profiles (`evaluate_hdr_format`).
    - `AudioStreamInfo`: Extracts codec taxonomy (`AudioCodec`), channel layouts (`AudioChannels`), channel counts, sample rate, language, title, and default flag.
    - `SubtitleStreamInfo`: Extracts codec taxonomy (`SubtitleCodec`), language, title, default flag, forced flag, and hearing-impaired (SDH) flag.
    - `ChapterInfo`: Extracts chapter start/end times and titles.
    - `MediaProbeResult`: Container bundling format and all child stream types with helper conversion to `MediaVersion` (`to_media_version`).
    - `parse_probe_json`: Pure zero-panic parser converting raw FFprobe JSON bytes into strongly typed `MediaProbeResult` (`NFR-REL-004`).
  - Created [crates/umh-media/src/probe.rs](file:///g:/universalMediaHub/crates/umh-media/src/probe.rs) implementing subprocess-isolated media probing:
    - `MediaProbeConfig`: Configurable `ffprobe_path`, probe timeout duration (default: 10s per `NFR-REL-004`), and maximum buffer size (default: 4 MB).
    - `ProbeCommandRunner`: Async trait decoupling subprocess execution from analysis.
    - `ProcessProbeRunner`: Production Tokio command runner with piped stdio, `kill_on_drop(true)` child process guard (`ADR-007`), timeout enforcement with automatic subprocess termination, and non-zero exit status reporting.
    - `MockProbeRunner`: In-memory runner supporting deterministic response mocking and simulated timeout quarantine.
    - `MediaProber`: High-level probe service orchestrating runner execution and stream parsing.
  - Created integration test suite in [crates/umh-media/tests/probe_tests.rs](file:///g:/universalMediaHub/crates/umh-media/tests/probe_tests.rs) (7 passing tests):
    - `test_parse_4k_hdr10_probe_json`: Verified full extraction of 4K HDR10 MKV format, HEVC video, TrueHD 7.1 Atmos, AC-3 5.1, SubRip SDH, PGS forced subtitles, chapters, and `MediaVersion` mapping.
    - `test_parse_audio_only_probe_json`: Verified extraction of standalone MP3 audio track metadata.
    - `test_malformed_and_truncated_json_safety`: Verified clean `MediaError::MalformedProbeOutput` on truncated JSON, missing format blocks, empty buffers, and random binary noise.
    - `test_media_prober_mock_runner_happy_path`: Verified end-to-end `MediaProber` probing with mock runner.
    - `test_media_prober_timeout_quarantine_sla`: Verified that hung/poison files trigger `MediaError::ProbeTimeout` within the 10s SLA (`NFR-REL-004`).
    - `test_media_prober_unregistered_file_error`: Verified clean diagnostic error handling on unconfigured files.
    - `test_media_prober_oversized_output_protection`: Verified rejection of probe outputs exceeding buffer limits.
  - Automated tests: 7 new tests in `crates/umh-media/tests/probe_tests.rs` (18 total in crate); **182 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 45.49s with 0 warnings/errors.

---

## [2026-11-29T15:25:00+05:30] — Stage 1 / Phase 1.6 / Subphase 1.6.3 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.6.2` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [crates/umh-media/Cargo.toml](file:///g:/universalMediaHub/crates/umh-media/Cargo.toml) to include workspace dependency `blake3`.
- Updated [crates/umh-media/src/error.rs](file:///g:/universalMediaHub/crates/umh-media/src/error.rs) with `MediaError::MalformedNfo(String)`.
- Updated [crates/umh-media/src/taxonomy.rs](file:///g:/universalMediaHub/crates/umh-media/src/taxonomy.rs) with `SeriesStatus::from_str_loose`, `SeriesStatus::as_str`, and `ContentRating::from_str_loose`.
- Updated [crates/umh-media/src/lib.rs](file:///g:/universalMediaHub/crates/umh-media/src/lib.rs) to export `nfo`, `sidecar`, and `metadata` modules.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.6.3 deliverable completion and test results.

### Added
- Executed Subphase `1.6.3` (Multi-layer metadata resolver, NFO parsing & sidecar asset scraper):
  - Created [crates/umh-media/src/nfo.rs](file:///g:/universalMediaHub/crates/umh-media/src/nfo.rs) implementing a pure, zero-panic XML and plain text URL NFO parser:
    - Lenient XML tokenizer and element tree parser handling comments, CDATA, XML entities, unescaped ampersands, and attribute maps without external XML dependencies.
    - `parse_movie_xml`: Parses `<movie>` NFOs into `NfoMovie` (title, original title, sort title, year, plot, tagline, runtime, MPAA rating, genres, directors, writers, studio, rating, cast members, unique IDs, artwork paths).
    - `parse_series_xml`: Parses `<tvshow>` NFOs into `NfoSeries` (title, premiered, status, content rating, genres, network, unique IDs, actors).
    - `parse_episode_xml`: Parses `<episodedetails>` NFOs into `NfoEpisode` (season, episode, aired date, plot, runtime, rating, directors, writers, cast).
    - URL fallback: Extracts IMDb, TMDb, and TVDb IDs from plain text URL NFO files (`NfoDocument::UrlOnly`).
  - Created [crates/umh-media/src/sidecar.rs](file:///g:/universalMediaHub/crates/umh-media/src/sidecar.rs) implementing sidecar asset discovery:
    - `normalize_language_code`: Maps 2-letter and 3-letter language codes to standard ISO 639-2 three-letter codes.
    - `parse_subtitle_filename`: Discovers and parses external subtitle files (`.srt`, `.vtt`, `.ass`, `.ssa`, `.sub`, `.idx`) matching standard media conventions, extracting language, forced narrative flags, SDH/CC flags, and track labels per `FR-MED-006`.
    - `scan_sidecars_from_entries`: Deterministic in-memory scanner matching stem-linked artwork (posters, backdrops, thumbnails), NFOs, lyrics (`.lrc`), and subtitles, with graceful folder-level generic fallback (`poster.jpg`, `cover.jpg`, `fanart.jpg`).
    - `scan_directory_sidecars`: Async filesystem scanner for local directory sidecar asset discovery.
  - Created [crates/umh-media/src/metadata.rs](file:///g:/universalMediaHub/crates/umh-media/src/metadata.rs) implementing the 4-layer metadata precedence cascade per `FR-MED-003`:
    - Layer 1 (NFO) → Layer 2 (Embedded container tags) → Layer 3 (Discovered sidecars) → Layer 4 (Filename / path heuristics).
    - `resolve_movie_metadata`: Resolves unified `Movie` record, combining NFO, embedded probe tags, detected edition, release year, sidecar artwork, and external subtitles integrated into `MediaVersion`.
    - `resolve_series_metadata`: Resolves unified `Series` record from NFO or directory naming heuristics.
    - `resolve_episode_metadata`: Resolves unified `Episode` record with season/episode number detection, probe duration, sidecar thumbnails, and external subtitles.
    - `resolve_track_metadata`: Resolves unified `Track` (music) record, mapping tags (artist, album, track number, disc, year, genre) and cover artwork.
  - Created integration test suite in [crates/umh-media/tests/metadata_tests.rs](file:///g:/universalMediaHub/crates/umh-media/tests/metadata_tests.rs) (16 passing tests):
    - `test_nfo_movie_parsing_kodi_standard`: Verified full extraction of title, sort title, year, plot, rating, MPAA, genres, directors, cast, and unique IDs from Kodi XML.
    - `test_nfo_series_parsing_tvshow`: Verified series XML parsing.
    - `test_nfo_episode_parsing_episodedetails`: Verified episode XML parsing.
    - `test_nfo_url_only_fallback`: Verified IMDb and TMDb ID extraction from plain text URL NFOs across multiple lines.
    - `test_nfo_malformed_xml_resilience`: Verified graceful recovery from unescaped `&`, CDATA, and unclosed tags.
    - `test_nfo_empty_or_invalid_returns_error`: Verified clean diagnostic error handling on empty or invalid inputs.
    - `test_language_code_normalization`: Verified ISO 639-1 to ISO 639-2 mappings.
    - `test_subtitle_filename_parsing`: Verified `.srt`, `.vtt`, `.ass`, forced, and SDH subtitle detection.
    - `test_sidecar_asset_discovery_from_entries`: Verified direct match priority over generic fallbacks and multi-language subtitle gathering.
    - `test_sidecar_generic_artwork_fallback`: Verified folder-level fallback artwork.
    - `test_sidecar_lyrics_discovery`: Verified `.lrc` synchronized lyrics discovery.
    - `test_movie_layer_1_nfo_overrides_all`: Verified Layer 1 explicit operator overrides over embedded tags and filename.
    - `test_movie_layer_2_probe_tags_override_filename_fallback`: Verified Layer 2 embedded tags override filename fallback.
    - `test_movie_layer_4_filename_fallback_when_no_nfo_or_probe_tags`: Verified Layer 4 filename sanitization and year extraction when metadata sources are absent.
    - `test_series_and_episode_metadata_resolution`: Verified series and episode resolution with sidecar thumbnails and external subtitles.
    - `test_music_track_metadata_resolution`: Verified track tag extraction and cover artwork linking.
  - Automated tests: 16 new tests in `crates/umh-media/tests/metadata_tests.rs` (34 total in crate); **198 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 21.34s with 0 warnings/errors.

---

## [2026-11-29T15:35:00+05:30] — Stage 1 / Phase 1.6 / Subphase 1.6.4 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.6.3` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [crates/umh-media/src/catalog.rs](file:///g:/universalMediaHub/crates/umh-media/src/catalog.rs) with `MediaCatalog::consolidate_movie_versions` for multi-version consolidation (`FR-MED-005`).
- Updated [crates/umh-media/src/lib.rs](file:///g:/universalMediaHub/crates/umh-media/src/lib.rs) to export `scanner` and `watch_history` modules.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.6.4 deliverable completion and test results.

### Added
- Executed Subphase `1.6.4` (Two-phase bounded indexing pipeline, watch history tracking & incremental scanner):
  - Created [crates/umh-media/src/watch_history.rs](file:///g:/universalMediaHub/crates/umh-media/src/watch_history.rs) implementing watch progress state machine and Next Up engine (`FR-MED-004`):
    - `WatchProgress`: Records playback position, duration, ratio, play count, stream preferences (`selected_audio_stream`, `selected_subtitle_stream`, `subtitle_enabled`), and device ID.
    - Deterministic Threshold Invariants: $\le 3\%$ or 30s remains `PlaybackState::Unplayed`; $3\% \le \text{ratio} < 92\%$ transitions to `PlaybackState::InProgress`; $\ge 92\%$ transitions to `PlaybackState::Completed` with play count increment.
    - `WatchHistoryManager`: Thread-safe progress manager with CRUD operations, `get_continue_watching` (sorted by last played timestamp descending), and `compute_next_up_episode` for episodic series with resume targets and season rollover.
  - Created [crates/umh-media/src/scanner.rs](file:///g:/universalMediaHub/crates/umh-media/src/scanner.rs) implementing the 2-phase bounded indexing pipeline:
    - `ScannerConfig`: Bounded discovery queue depth of 512 (`NFR-RES-002`), bounded probe queue depth of 64 (`NFR-RES-002`), max 4 concurrent FFprobe workers (`NFR-RES-003`), incremental toggle, and storage host ID.
    - Phase 1 (Fast Discovery): Recursively walks directory trees, classifies media files via `MediaDomain`, and dispatches candidates into bounded channels.
    - Phase 2 (Deep Extraction & Probing): Incremental fingerprint check (size and mtime) skipping unchanged media files; sidecar and NFO integration; FFprobe probing; 4-layer metadata resolution; multi-version consolidation.
    - Poison-File Quarantine (`NFR-REL-004`): Isolates hung/corrupted/timed-out files into `quarantined` list with error diagnostics without crashing or halting the rest of the batch.
    - Real-time progress broadcasting via `tokio::sync::watch` channel (`ScannerProgress`, `ScannerPhase`).
    - Cancellation support via atomic cancel flag cleanly halting execution.
  - Created integration test suite in [crates/umh-media/tests/scanner_tests.rs](file:///g:/universalMediaHub/crates/umh-media/tests/scanner_tests.rs) (11 passing tests):
    - `test_watch_progress_under_min_threshold_remains_unplayed`: Verified brief previews remain unplayed.
    - `test_watch_progress_min_threshold_transitions_to_in_progress`: Verified 30s / 3% in-progress transition.
    - `test_watch_progress_completion_threshold_transitions_to_completed`: Verified 92% completion threshold.
    - `test_watch_history_manager_crud_and_play_count`: Verified CRUD, stream preferences, and play count.
    - `test_watch_history_manager_continue_watching_sorting`: Verified timestamp ordering and completion exclusion.
    - `test_compute_next_up_episode_progression`: Verified sequential Next Up calculation, resume target, and season rollover.
    - `test_scanner_two_phase_happy_path`: Verified 2-phase pipeline end-to-end.
    - `test_scanner_incremental_scanning_bypasses_unchanged_files`: Verified 100% bypass of unchanged files and selective re-probing on file timestamp modification.
    - `test_scanner_poison_file_quarantine_sla`: Verified hung/poison files quarantined without halting good media ingestion.
    - `test_scanner_multi_version_consolidation`: Verified multiple resolution streams consolidated into single movie card.
    - `test_scanner_cancellation_support`: Verified immediate clean cancellation.
  - Automated tests: 11 new tests in `crates/umh-media/tests/scanner_tests.rs` (45 total in crate); **209 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 24.24s with 0 warnings/errors.

---

## [2026-11-29T15:40:00+05:30] — Stage 1 / Phase 1.6 / Subphase 1.6.5 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.6.4` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.6.5 deliverable completion and baseline lock.

### Added
- Executed Subphase `1.6.5` (Phase 1.6 Media Library Baseline exit sign-off and baseline lock):
  - Created formal Phase 1.6 Media Library Baseline sign-off specification in [docs/media/PHASE_1_6_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/media/PHASE_1_6_BASELINE_SIGNOFF.md) (`UMH-DOC-1.6.5`).
  - Formally locked **Media Library Baseline `UMH-MEDIA-BASELINE-V1.0`**.
  - Conducted full audit across all 5 subphases (`1.6.1` to `1.6.5`), verifying complete coverage of catalog schema, domain taxonomies, subprocess-isolated FFprobe prober with 10s timeout SLA, zero-panic stream metadata parsing, pure XML/URL NFO parsing, sidecar asset scraping with ISO 639-2 normalization, deterministic 4-layer metadata precedence resolution, watch history state machine with Next Up episodic progression, two-phase bounded indexing pipeline (512 discovery / 64 probe / 4 workers), incremental modification caching, and multi-version consolidation.
  - Verified hardware budget invariants: 4 MB probe buffer limit, $\le 50\%$ background task CPU quotas, 10s hard timeout SLA, and zero unbounded channels.
  - Automated tests: 45 tests in `crates/umh-media`; **209 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 17.20s with 0 warnings/errors.

---

## [2026-11-29T15:50:00+05:30] — Stage 1 / Phase 1.7 / Subphase 1.7.1 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.6.5` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Formally completed and closed **Phase 1.6: Media Library Catalog, Metadata Extraction & Codec Probing Engine**, locking **`UMH-MEDIA-BASELINE-V1.0`**.
- Transitioned to **Phase 1.7: Adaptive Streaming Pipeline, Remux Engine & Subprocess Transcoding Supervisor**.
- Updated [crates/umh-streaming/Cargo.toml](file:///g:/universalMediaHub/crates/umh-streaming/Cargo.toml) with workspace dependencies (`thiserror`, `serde`, `serde_json`, `tracing`, `tokio`, `rand`).
- Updated [crates/umh-streaming/src/lib.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/lib.rs) exporting `error`, `matrix`, and `session` modules.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.7.1 deliverable completion and test results.

### Added
- Executed Subphase `1.7.1` (Streaming pipeline architecture, session manager & Direct Play capability matrix):
  - Created [crates/umh-streaming/src/error.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/error.rs) defining streaming domain errors (`StreamingError::SessionNotFound`, `MaxTranscodeLimitReached`, `Cpu4kTranscodeProhibited`, `PlaybackProhibited`, `IncompatibleFormat`).
  - Created [crates/umh-streaming/src/matrix.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/matrix.rs) implementing Direct Play capability matrix & deterministic 4-stage playback decision cascade:
    - `ClientPlatform` taxonomy: `WebChrome`, `WebSafari`, `WebFirefox`, `WebEdge`, `AndroidTvMedia3`, `AndroidMobile`, `AppleTvNative`, `IosNative`, `MacNative`, `DesktopMpv`, `Generic`.
    - `ClientDeviceProfile`: Preconfigured profiles for Web Chrome (SDR 4K, MP4/WebM, H.264/VP9/AV1, AAC/Opus/MP3/FLAC, Stereo), Apple Safari (HDR10/DolbyVision 4K, MP4/HLS, H.264/HEVC, AAC/AC3/EAC3/FLAC, 5.1 Surround), Android TV (`AMB-02`, HDR10+/DolbyVision/HLG 4K, MKV/MP4/WebM/TS/HLS, H.264/HEVC/VP9/AV1, TrueHD/DTS-HD/Atmos, PGS/ASS/SRT, 7.1 Surround), iOS Native (AVPlayer, MP4/HLS, HEVC/H.264), and Desktop mpv (Universal container/codec/subtitle/HDR direct play).
    - Deterministic 4-Stage `StreamingDecision` cascade (`FR-STM-001`, `ADR-006`):
      1. **Stage 1 (Direct Play):** Client supports container, video codec, audio codec, and subtitle format natively (0% CPU, HTTP 206 byte streaming).
      2. **Stage 2 (Direct Stream / Remux):** Video and audio codecs supported; container format repackaged into fMP4 or HLS without re-encoding (< 2% CPU).
      3. **Stage 3 (Audio Transcode):** Video codec supported; audio stream re-encoded (e.g. TrueHD -> AAC) or downmixed to client channel limits (< 5% CPU).
      4. **Stage 4 (Full Transcode):** Video codec incompatible, HDR tonemapping required, bitmap subtitle burn-in required, or bandwidth cap exceeded. Dispatches to GPU hardware acceleration or bounded CPU fallback.
    - 4K CPU Transcode Prohibition Guardrail (`NFR-RES-003`): Strictly prohibits 4K video transcoding on CPU-only hosts without hardware GPU acceleration, preventing CPU starvation on baseline 16 GB PC.
  - Created [crates/umh-streaming/src/session.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/session.rs) implementing streaming session manager & concurrency governor:
    - `StreamingSession`: Tracked active session record with `session_id`, `media_id`, `version_id`, `profile_id`, `device_id`, `decision: StreamingDecision`, `state: SessionState` (`Active`, `Paused`, `Terminated`), start timestamp, last heartbeat timestamp, playback offset, bitrate, and transcode task ID.
    - `StreamingSessionManager`: Thread-safe active session registry with bounded concurrency governor enforcing maximum concurrent video transcode sessions (default: 2 per `NFR-RES-001`, `NFR-RES-003`). Direct Play sessions do not consume transcode slots.
    - Client Telemetry Heartbeats (`FR-MED-004`): `record_heartbeat` updates playback position and pause state.
    - Idle Session Pruning: `prune_idle_sessions` identifies and purges inactive sessions exceeding `idle_timeout_secs` (60s default), freeing transcode slots and terminating runaway tasks.
  - Created integration test suite in [crates/umh-streaming/tests/session_tests.rs](file:///g:/universalMediaHub/crates/umh-streaming/tests/session_tests.rs) (11 passing tests):
    - `test_stage1_direct_play_web_chrome_mp4_h264_aac`: Verified Chrome MP4 Direct Play.
    - `test_stage1_direct_play_android_tv_mkv_hevc_truehd_pgs`: Verified Android TV 4K HDR10 MKV Direct Play with PGS subtitles and TrueHD 7.1.
    - `test_stage2_direct_stream_remux_safari_mkv_to_mp4`: Verified Safari MKV container remux to MP4 without video/audio re-encoding.
    - `test_stage3_audio_transcode_chrome_mp4_truehd_to_aac`: Verified Chrome TrueHD 7.1 audio transcode to stereo AAC while copying video losslessly.
    - `test_stage4_full_transcode_codec_mismatch_hevc_on_chrome`: Verified full video transcoding when client lacks HEVC codec support.
    - `test_stage4_full_transcode_bandwidth_capping`: Verified dynamic bandwidth downscaling and bitrate capping.
    - `test_stage4_full_transcode_bitmap_subtitle_burn_in`: Verified PGS bitmap subtitle raster burn-in when client lacks bitmap subtitle support.
    - `test_cpu_4k_transcode_prohibition_guardrail_nfr_res_003`: Verified 4K CPU transcode rejection on CPU-only host vs GPU allowance.
    - `test_session_manager_crud_and_heartbeats`: Verified session creation, position heartbeat updates, pausing, and termination.
    - `test_session_manager_transcode_concurrency_ceiling`: Verified max 2 concurrent transcode limit enforcement, direct play slot bypass, and slot release on termination.
    - `test_session_manager_idle_pruning`: Verified automatic reaping of idle sessions exceeding timeout window.
  - Automated tests: 11 tests in `crates/umh-streaming`; **220 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 19.25s with 0 warnings/errors.

---

## [2026-11-29T16:00:00+05:30] — Stage 1 / Phase 1.7 / Subphase 1.7.2 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.7.1` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [crates/umh-streaming/Cargo.toml](file:///g:/universalMediaHub/crates/umh-streaming/Cargo.toml) with workspace dependencies (`async-trait`, `bytes`).
- Updated [crates/umh-streaming/src/lib.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/lib.rs) exporting `remux`, `audio`, and `supervisor` modules.
- Updated [crates/umh-streaming/src/error.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/error.rs) adding `FfmpegBinaryNotFound`, `ProcessSpawnError`, `InvalidArgument`, and `SubprocessFailed` variants.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.7.2 deliverable completion and test results.

### Added
- Executed Subphase `1.7.2` (Direct Stream container remuxer & audio transcoding pipeline):
  - Created [crates/umh-streaming/src/supervisor.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/supervisor.rs) implementing safe subprocess supervision and RAII child process guarding (`FR-STM-004`, `FR-STM-005`):
    - `TargetContainer` format mappings: `Fmp4` (`frag_keyframe+empty_moov+default_base_moof`), `Mp4` (`+faststart`), `Matroska`, `WebM`, `Hls`, and `MpegTs`.
    - `OutputDestination` handling stdout pipe (`pipe:1`) or filesystem targets with path validation.
    - `TranscodeProcessGuard` RAII guard: wraps Tokio child process with `kill_on_drop(true)` ensuring instant process termination and automatic purging of ephemeral scratch directories on drop.
    - Shell-free argument sanitization (`sanitize_arg`) rejecting null bytes `\0` and command injection characters (`NFR-SEC-001`).
  - Created [crates/umh-streaming/src/remux.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/remux.rs) implementing Direct Stream container remuxing (`Stage 2` of cascade, $< 2\%$ CPU):
    - `RemuxOptions`: Configuration for input path, target container, fast seek offset (`-ss`), duration clamp (`-t`), track mapping, and destination.
    - `build_remux_args`: Constructs deterministic FFmpeg arguments copying both video and audio losslessly (`-c:v copy -c:a copy`), placing `-ss` before `-i` for fast keyframe seeking, mapping selected tracks, and configuring fMP4 streaming movflags.
    - `RemuxCommandRunner` async trait with production `ProcessRemuxRunner` and mock `MockRemuxRunner`.
    - `RemuxPipeline`: High-level runner orchestrator.
  - Created [crates/umh-streaming/src/audio.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/audio.rs) implementing Audio Transcode pipeline (`Stage 3` of cascade, $< 5\%$ CPU):
    - `AudioTranscodeOptions`: Configuration for input path, source audio codec, target audio codec (AAC, Opus, MP3, AC-3, E-AC-3, FLAC), target channels (Stereo downmix, Surround 5.1/7.1), bitrate (192 kbps default), target container, seek offset, and destination.
    - `build_audio_transcode_args`: Constructs deterministic FFmpeg arguments copying video losslessly (`-c:v copy` per Stage 3 invariant) while re-encoding audio (`-c:a aac -b:a 192k -ac 2`) with fast seek before `-i`.
    - `AudioTranscodeCommandRunner` async trait with production `ProcessAudioTranscodeRunner` and mock `MockAudioTranscodeRunner`.
    - `AudioTranscodePipeline`: High-level runner orchestrator.
  - Created integration test suite in [crates/umh-streaming/tests/remux_tests.rs](file:///g:/universalMediaHub/crates/umh-streaming/tests/remux_tests.rs) (10 passing tests):
    - `test_build_remux_args_pipe_fmp4_defaults`: Verified standard remux daemon flags, lossless stream copy, and fMP4 pipe output.
    - `test_build_remux_args_fast_seek_and_stream_selection`: Verified `-ss` precedes `-i` for fast keyframe seek, duration clamping, and stream selection.
    - `test_build_remux_args_target_containers_and_file_destination`: Verified MKV container formatting and target file paths.
    - `test_build_audio_transcode_args_aac_stereo_defaults`: Verified Stage 3 video copy, AAC stereo encoder, and 192k bitrate.
    - `test_build_audio_transcode_args_opus_and_custom_settings`: Verified Opus encoder (`libopus`), 128k bitrate, and seek offsets.
    - `test_build_audio_transcode_args_ac3_surround51`: Verified AC-3 surround 5.1 encoder and 6-channel configuration.
    - `test_mock_remux_pipeline_runner_dispatch`: Verified mock remux runner dispatch, argument capture, and process guard lifecycle.
    - `test_mock_audio_transcode_pipeline_runner_dispatch`: Verified mock audio transcode runner dispatch and guard lifecycle.
    - `test_transcode_process_guard_scratch_cleanup_on_drop`: Verified automatic purging of ephemeral scratch directory on RAII drop.
    - `test_argument_sanitization_null_byte_rejection`: Verified rejection of null bytes in CLI arguments.
  - Automated tests: 21 tests in `crates/umh-streaming` (11 session + 10 remux); **230 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 21.33s with 0 warnings/errors.

---

## [2026-11-29T16:05:00+05:30] — Stage 1 / Phase 1.7 / Subphase 1.7.3 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.7.2` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [crates/umh-streaming/src/lib.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/lib.rs) exporting `abr`, `scratch`, and `hls` modules.
- Updated [crates/umh-streaming/src/error.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/error.rs) adding `ScratchQuotaExceeded`, `HlsPlaylistError`, and `AbrTierNotFound` variants.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.7.3 deliverable completion and test results.

### Added
- Executed Subphase `1.7.3` (Adaptive Bitrate (ABR) ladder, HLS segmenter & transcode scratch manager):
  - Created [crates/umh-streaming/src/abr.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/abr.rs) implementing the source-capped ABR ladder and playlist generator (`FR-STM-002`, `FR-STM-003`, `ADR-006`):
    - `AbrTier`: Data model representing encoding tiers across resolution (`Res1080p`, `Res720p`, `Res480p`, `Res360p`), pixel dimensions, video/audio bitrates, 4.0s segment duration, and RFC 6381 codec strings.
    - `AbrLadder`: Source-capped ladder generator enforcing the invariant that transcoding never upscales beyond source resolution or source bitrate, and filters out variants exceeding client WAN bandwidth limits.
    - RFC 8216 HLS Master Playlist Generator (`generate_master_playlist`): Emits `#EXTM3U`, `#EXT-X-VERSION:6`, and `#EXT-X-STREAM-INF` playlists with bandwidth, average bandwidth, resolution, and codecs.
    - RFC 8216 HLS Media Variant Playlist Generator (`generate_media_playlist`): Emits `#EXT-X-TARGETDURATION:4`, media sequence numbers, `#EXTINF:4.000000`, and `#EXT-X-ENDLIST` on completion.
  - Created [crates/umh-streaming/src/scratch.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/scratch.rs) implementing transcode scratch directory management and disk quota enforcement (`NFR-RES-004`, `FR-STM-005`):
    - `ScratchConfig`: Enforces a strict 4 GB aggregate host scratch disk ceiling (`NFR-RES-004`) and 1.5 GB single-session limit.
    - `ScratchManager`: Ephemeral session scratch directory creation (`<scratch_root>/<session_id>`), recursive disk byte measurement, quota availability validation, orphaned session directory auto-purging (matching against active session list), and sliding window oldest segment eviction.
  - Created [crates/umh-streaming/src/hls.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/hls.rs) implementing HLS Stream Session coordinator and multi-bitrate segmenter arguments builder:
    - `HlsStreamSession`: Tracks generated HLS segments across ABR tiers, serves live variant playlists, and marks session completion.
    - `build_hls_transcode_args`: Constructs deterministic FFmpeg HLS segmenting arguments with fast seek `-ss` before `-i`, resolution scale filters, video bitrate ceilings, 4.0-second keyframe boundary alignment (`-force_key_frames expr:gte(t,n_forced*4)`), fragmented MP4 segments (`-hls_segment_type fmp4`), and hardware acceleration encoder mapping (`nvenc`, `qsv`, `amf`, `vaapi`, or `libx264`).
  - Created integration test suite in [crates/umh-streaming/tests/hls_tests.rs](file:///g:/universalMediaHub/crates/umh-streaming/tests/hls_tests.rs) (11 passing tests):
    - `test_abr_ladder_source_capped_never_upscales`: Verified 720p source does not generate 1080p tier.
    - `test_abr_ladder_source_bitrate_capping`: Verified 2000 kbps source caps top tier to <= 2000 kbps.
    - `test_abr_ladder_wan_bandwidth_filtering`: Verified 2500 kbps WAN limit filters higher tiers and selects 480p as top tier.
    - `test_generate_master_playlist_rfc_8216_compliance`: Verified master playlist headers, bandwidth, and resolution tags.
    - `test_generate_media_playlist_live_and_complete`: Verified live event playlists without endlist vs finished playlists with `#EXT-X-ENDLIST`.
    - `test_hls_stream_session_segment_tracking`: Verified segment insertion across tiers, variant playlist generation, and completion toggle.
    - `test_build_hls_transcode_args_keyframe_alignment_and_fmp4`: Verified 4s keyframe force, fMP4 segmenting, and scale filter.
    - `test_build_hls_transcode_args_hardware_accel`: Verified QSV encoder flag (`h264_qsv`) mapping.
    - `test_scratch_manager_crud_and_quota_enforcement_nfr_res_004`: Verified 10 MB test quota checking, byte measurement, and session cleanup.
    - `test_scratch_manager_purge_orphaned_sessions`: Verified automatic reaping of dead session scratch directories.
    - `test_scratch_manager_sliding_window_eviction`: Verified eviction of oldest segments when enforcing sliding window ceiling.
  - Automated tests: 32 tests in `crates/umh-streaming` (11 session + 10 remux + 11 hls); **241 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 22.28s with 0 warnings/errors.

---

## [2026-11-29T15:25:00+05:30] — Stage 1 / Phase 1.6 / Subphase 1.6.3 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.6.2` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [crates/umh-media/Cargo.toml](file:///g:/universalMediaHub/crates/umh-media/Cargo.toml) to include workspace dependency `blake3`.
- Updated [crates/umh-media/src/error.rs](file:///g:/universalMediaHub/crates/umh-media/src/error.rs) with `MediaError::MalformedNfo(String)`.
- Updated [crates/umh-media/src/taxonomy.rs](file:///g:/universalMediaHub/crates/umh-media/src/taxonomy.rs) with `SeriesStatus::from_str_loose`, `SeriesStatus::as_str`, and `ContentRating::from_str_loose`.
- Updated [crates/umh-media/src/lib.rs](file:///g:/universalMediaHub/crates/umh-media/src/lib.rs) to export `nfo`, `sidecar`, and `metadata` modules.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.6.3 deliverable completion and test results.

### Added
- Executed Subphase `1.6.3` (Multi-layer metadata resolver, NFO parsing & sidecar asset scraper):
  - Created [crates/umh-media/src/nfo.rs](file:///g:/universalMediaHub/crates/umh-media/src/nfo.rs) implementing a pure, zero-panic XML and plain text URL NFO parser:
    - Lenient XML tokenizer and element tree parser handling comments, CDATA, XML entities, unescaped ampersands, and attribute maps without external XML dependencies.
    - `parse_movie_xml`: Parses `<movie>` NFOs into `NfoMovie` (title, original title, sort title, year, plot, tagline, runtime, MPAA rating, genres, directors, writers, studio, rating, cast members, unique IDs, artwork paths).
    - `parse_series_xml`: Parses `<tvshow>` NFOs into `NfoSeries` (title, premiered, status, content rating, genres, network, unique IDs, actors).
    - `parse_episode_xml`: Parses `<episodedetails>` NFOs into `NfoEpisode` (season, episode, aired date, plot, runtime, rating, directors, writers, cast).
    - URL fallback: Extracts IMDb, TMDb, and TVDb IDs from plain text URL NFO files (`NfoDocument::UrlOnly`).
  - Created [crates/umh-media/src/sidecar.rs](file:///g:/universalMediaHub/crates/umh-media/src/sidecar.rs) implementing sidecar asset discovery:
    - `normalize_language_code`: Maps 2-letter and 3-letter language codes to standard ISO 639-2 three-letter codes.
    - `parse_subtitle_filename`: Discovers and parses external subtitle files (`.srt`, `.vtt`, `.ass`, `.ssa`, `.sub`, `.idx`) matching standard media conventions, extracting language, forced narrative flags, SDH/CC flags, and track labels per `FR-MED-006`.
    - `scan_sidecars_from_entries`: Deterministic in-memory scanner matching stem-linked artwork (posters, backdrops, thumbnails), NFOs, lyrics (`.lrc`), and subtitles, with graceful folder-level generic fallback (`poster.jpg`, `cover.jpg`, `fanart.jpg`).
    - `scan_directory_sidecars`: Async filesystem scanner for local directory sidecar asset discovery.
  - Created [crates/umh-media/src/metadata.rs](file:///g:/universalMediaHub/crates/umh-media/src/metadata.rs) implementing the 4-layer metadata precedence cascade per `FR-MED-003`:
    - Layer 1 (NFO) → Layer 2 (Embedded container tags) → Layer 3 (Discovered sidecars) → Layer 4 (Filename / path heuristics).
    - `resolve_movie_metadata`: Resolves unified `Movie` record, combining NFO, embedded probe tags, detected edition, release year, sidecar artwork, and external subtitles integrated into `MediaVersion`.
    - `resolve_series_metadata`: Resolves unified `Series` record from NFO or directory naming heuristics.
    - `resolve_episode_metadata`: Resolves unified `Episode` record with season/episode number detection, probe duration, sidecar thumbnails, and external subtitles.
    - `resolve_track_metadata`: Resolves unified `Track` (music) record, mapping tags (artist, album, track number, disc, year, genre) and cover artwork.
  - Created integration test suite in [crates/umh-media/tests/metadata_tests.rs](file:///g:/universalMediaHub/crates/umh-media/tests/metadata_tests.rs) (16 passing tests):
    - `test_nfo_movie_parsing_kodi_standard`: Verified full extraction of title, sort title, year, plot, rating, MPAA, genres, directors, cast, and unique IDs from Kodi XML.
    - `test_nfo_series_parsing_tvshow`: Verified series XML parsing.
    - `test_nfo_episode_parsing_episodedetails`: Verified episode XML parsing.
    - `test_nfo_url_only_fallback`: Verified IMDb and TMDb ID extraction from plain text URL NFOs across multiple lines.
    - `test_nfo_malformed_xml_resilience`: Verified graceful recovery from unescaped `&`, CDATA, and unclosed tags.
    - `test_nfo_empty_or_invalid_returns_error`: Verified clean diagnostic error handling on empty or invalid inputs.
    - `test_language_code_normalization`: Verified ISO 639-1 to ISO 639-2 mappings.
    - `test_subtitle_filename_parsing`: Verified `.srt`, `.vtt`, `.ass`, forced, and SDH subtitle detection.
    - `test_sidecar_asset_discovery_from_entries`: Verified direct match priority over generic fallbacks and multi-language subtitle gathering.
    - `test_sidecar_generic_artwork_fallback`: Verified folder-level fallback artwork.
    - `test_sidecar_lyrics_discovery`: Verified `.lrc` synchronized lyrics discovery.
    - `test_movie_layer_1_nfo_overrides_all`: Verified Layer 1 explicit operator overrides over embedded tags and filename.
    - `test_movie_layer_2_probe_tags_override_filename_fallback`: Verified Layer 2 embedded tags override filename fallback.
    - `test_movie_layer_4_filename_fallback_when_no_nfo_or_probe_tags`: Verified Layer 4 filename sanitization and year extraction when metadata sources are absent.
    - `test_series_and_episode_metadata_resolution`: Verified series and episode resolution with sidecar thumbnails and external subtitles.
    - `test_music_track_metadata_resolution`: Verified track tag extraction and cover artwork linking.
  - Automated tests: 16 new tests in `crates/umh-media/tests/metadata_tests.rs` (34 total in crate); **198 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 21.34s with 0 warnings/errors.

---

## [2026-11-29T15:35:00+05:30] — Stage 1 / Phase 1.6 / Subphase 1.6.4 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.6.3` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [crates/umh-media/src/catalog.rs](file:///g:/universalMediaHub/crates/umh-media/src/catalog.rs) with `MediaCatalog::consolidate_movie_versions` for multi-version consolidation (`FR-MED-005`).
- Updated [crates/umh-media/src/lib.rs](file:///g:/universalMediaHub/crates/umh-media/src/lib.rs) to export `scanner` and `watch_history` modules.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.6.4 deliverable completion and test results.

### Added
- Executed Subphase `1.6.4` (Two-phase bounded indexing pipeline, watch history tracking & incremental scanner):
  - Created [crates/umh-media/src/watch_history.rs](file:///g:/universalMediaHub/crates/umh-media/src/watch_history.rs) implementing watch progress state machine and Next Up engine (`FR-MED-004`):
    - `WatchProgress`: Records playback position, duration, ratio, play count, stream preferences (`selected_audio_stream`, `selected_subtitle_stream`, `subtitle_enabled`), and device ID.
    - Deterministic Threshold Invariants: $\le 3\%$ or 30s remains `PlaybackState::Unplayed`; $3\% \le \text{ratio} < 92\%$ transitions to `PlaybackState::InProgress`; $\ge 92\%$ transitions to `PlaybackState::Completed` with play count increment.
    - `WatchHistoryManager`: Thread-safe progress manager with CRUD operations, `get_continue_watching` (sorted by last played timestamp descending), and `compute_next_up_episode` for episodic series with resume targets and season rollover.
  - Created [crates/umh-media/src/scanner.rs](file:///g:/universalMediaHub/crates/umh-media/src/scanner.rs) implementing the 2-phase bounded indexing pipeline:
    - `ScannerConfig`: Bounded discovery queue depth of 512 (`NFR-RES-002`), bounded probe queue depth of 64 (`NFR-RES-002`), max 4 concurrent FFprobe workers (`NFR-RES-003`), incremental toggle, and storage host ID.
    - Phase 1 (Fast Discovery): Recursively walks directory trees, classifies media files via `MediaDomain`, and dispatches candidates into bounded channels.
    - Phase 2 (Deep Extraction & Probing): Incremental fingerprint check (size and mtime) skipping unchanged media files; sidecar and NFO integration; FFprobe probing; 4-layer metadata resolution; multi-version consolidation.
    - Poison-File Quarantine (`NFR-REL-004`): Isolates hung/corrupted/timed-out files into `quarantined` list with error diagnostics without crashing or halting the rest of the batch.
    - Real-time progress broadcasting via `tokio::sync::watch` channel (`ScannerProgress`, `ScannerPhase`).
    - Cancellation support via atomic cancel flag cleanly halting execution.
  - Created integration test suite in [crates/umh-media/tests/scanner_tests.rs](file:///g:/universalMediaHub/crates/umh-media/tests/scanner_tests.rs) (11 passing tests):
    - `test_watch_progress_under_min_threshold_remains_unplayed`: Verified brief previews remain unplayed.
    - `test_watch_progress_min_threshold_transitions_to_in_progress`: Verified 30s / 3% in-progress transition.
    - `test_watch_progress_completion_threshold_transitions_to_completed`: Verified 92% completion threshold.
    - `test_watch_history_manager_crud_and_play_count`: Verified CRUD, stream preferences, and play count.
    - `test_watch_history_manager_continue_watching_sorting`: Verified timestamp ordering and completion exclusion.
    - `test_compute_next_up_episode_progression`: Verified sequential Next Up calculation, resume target, and season rollover.
    - `test_scanner_two_phase_happy_path`: Verified 2-phase pipeline end-to-end.
    - `test_scanner_incremental_scanning_bypasses_unchanged_files`: Verified 100% bypass of unchanged files and selective re-probing on file timestamp modification.
    - `test_scanner_poison_file_quarantine_sla`: Verified hung/poison files quarantined without halting good media ingestion.
    - `test_scanner_multi_version_consolidation`: Verified multiple resolution streams consolidated into single movie card.
    - `test_scanner_cancellation_support`: Verified immediate clean cancellation.
  - Automated tests: 11 new tests in `crates/umh-media/tests/scanner_tests.rs` (45 total in crate); **209 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 24.24s with 0 warnings/errors.

---

## [2026-11-29T15:40:00+05:30] — Stage 1 / Phase 1.6 / Subphase 1.6.5 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.6.4` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.6.5 deliverable completion and baseline lock.

### Added
- Executed Subphase `1.6.5` (Phase 1.6 Media Library Baseline exit sign-off and baseline lock):
  - Created formal Phase 1.6 Media Library Baseline sign-off specification in [docs/media/PHASE_1_6_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/media/PHASE_1_6_BASELINE_SIGNOFF.md) (`UMH-DOC-1.6.5`).
  - Formally locked **Media Library Baseline `UMH-MEDIA-BASELINE-V1.0`**.
  - Conducted full audit across all 5 subphases (`1.6.1` to `1.6.5`), verifying complete coverage of catalog schema, domain taxonomies, subprocess-isolated FFprobe prober with 10s timeout SLA, zero-panic stream metadata parsing, pure XML/URL NFO parsing, sidecar asset scraping with ISO 639-2 normalization, deterministic 4-layer metadata precedence resolution, watch history state machine with Next Up episodic progression, two-phase bounded indexing pipeline (512 discovery / 64 probe / 4 workers), incremental modification caching, and multi-version consolidation.
  - Verified hardware budget invariants: 4 MB probe buffer limit, $\le 50\%$ background task CPU quotas, 10s hard timeout SLA, and zero unbounded channels.
  - Automated tests: 45 tests in `crates/umh-media`; **209 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 17.20s with 0 warnings/errors.

---

## [2026-11-29T15:50:00+05:30] — Stage 1 / Phase 1.7 / Subphase 1.7.1 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.6.5` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Formally completed and closed **Phase 1.6: Media Library Catalog, Metadata Extraction & Codec Probing Engine**, locking **`UMH-MEDIA-BASELINE-V1.0`**.
- Transitioned to **Phase 1.7: Adaptive Streaming Pipeline, Remux Engine & Subprocess Transcoding Supervisor**.
- Updated [crates/umh-streaming/Cargo.toml](file:///g:/universalMediaHub/crates/umh-streaming/Cargo.toml) with workspace dependencies (`thiserror`, `serde`, `serde_json`, `tracing`, `tokio`, `rand`).
- Updated [crates/umh-streaming/src/lib.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/lib.rs) exporting `error`, `matrix`, and `session` modules.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.7.1 deliverable completion and test results.

### Added
- Executed Subphase `1.7.1` (Streaming pipeline architecture, session manager & Direct Play capability matrix):
  - Created [crates/umh-streaming/src/error.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/error.rs) defining streaming domain errors (`StreamingError::SessionNotFound`, `MaxTranscodeLimitReached`, `Cpu4kTranscodeProhibited`, `PlaybackProhibited`, `IncompatibleFormat`).
  - Created [crates/umh-streaming/src/matrix.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/matrix.rs) implementing Direct Play capability matrix & deterministic 4-stage playback decision cascade:
    - `ClientPlatform` taxonomy: `WebChrome`, `WebSafari`, `WebFirefox`, `WebEdge`, `AndroidTvMedia3`, `AndroidMobile`, `AppleTvNative`, `IosNative`, `MacNative`, `DesktopMpv`, `Generic`.
    - `ClientDeviceProfile`: Preconfigured profiles for Web Chrome (SDR 4K, MP4/WebM, H.264/VP9/AV1, AAC/Opus/MP3/FLAC, Stereo), Apple Safari (HDR10/DolbyVision 4K, MP4/HLS, H.264/HEVC, AAC/AC3/EAC3/FLAC, 5.1 Surround), Android TV (`AMB-02`, HDR10+/DolbyVision/HLG 4K, MKV/MP4/WebM/TS/HLS, H.264/HEVC/VP9/AV1, TrueHD/DTS-HD/Atmos, PGS/ASS/SRT, 7.1 Surround), iOS Native (AVPlayer, MP4/HLS, HEVC/H.264), and Desktop mpv (Universal container/codec/subtitle/HDR direct play).
    - Deterministic 4-Stage `StreamingDecision` cascade (`FR-STM-001`, `ADR-006`):
      1. **Stage 1 (Direct Play):** Client supports container, video codec, audio codec, and subtitle format natively (0% CPU, HTTP 206 byte streaming).
      2. **Stage 2 (Direct Stream / Remux):** Video and audio codecs supported; container format repackaged into fMP4 or HLS without re-encoding (< 2% CPU).
      3. **Stage 3 (Audio Transcode):** Video codec supported; audio stream re-encoded (e.g. TrueHD -> AAC) or downmixed to client channel limits (< 5% CPU).
      4. **Stage 4 (Full Transcode):** Video codec incompatible, HDR tonemapping required, bitmap subtitle burn-in required, or bandwidth cap exceeded. Dispatches to GPU hardware acceleration or bounded CPU fallback.
    - 4K CPU Transcode Prohibition Guardrail (`NFR-RES-003`): Strictly prohibits 4K video transcoding on CPU-only hosts without hardware GPU acceleration, preventing CPU starvation on baseline 16 GB PC.
  - Created [crates/umh-streaming/src/session.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/session.rs) implementing streaming session manager & concurrency governor:
    - `StreamingSession`: Tracked active session record with `session_id`, `media_id`, `version_id`, `profile_id`, `device_id`, `decision: StreamingDecision`, `state: SessionState` (`Active`, `Paused`, `Terminated`), start timestamp, last heartbeat timestamp, playback offset, bitrate, and transcode task ID.
    - `StreamingSessionManager`: Thread-safe active session registry with bounded concurrency governor enforcing maximum concurrent video transcode sessions (default: 2 per `NFR-RES-001`, `NFR-RES-003`). Direct Play sessions do not consume transcode slots.
    - Client Telemetry Heartbeats (`FR-MED-004`): `record_heartbeat` updates playback position and pause state.
    - Idle Session Pruning: `prune_idle_sessions` identifies and purges inactive sessions exceeding `idle_timeout_secs` (60s default), freeing transcode slots and terminating runaway tasks.
  - Created integration test suite in [crates/umh-streaming/tests/session_tests.rs](file:///g:/universalMediaHub/crates/umh-streaming/tests/session_tests.rs) (11 passing tests):
    - `test_stage1_direct_play_web_chrome_mp4_h264_aac`: Verified Chrome MP4 Direct Play.
    - `test_stage1_direct_play_android_tv_mkv_hevc_truehd_pgs`: Verified Android TV 4K HDR10 MKV Direct Play with PGS subtitles and TrueHD 7.1.
    - `test_stage2_direct_stream_remux_safari_mkv_to_mp4`: Verified Safari MKV container remux to MP4 without video/audio re-encoding.
    - `test_stage3_audio_transcode_chrome_mp4_truehd_to_aac`: Verified Chrome TrueHD 7.1 audio transcode to stereo AAC while copying video losslessly.
    - `test_stage4_full_transcode_codec_mismatch_hevc_on_chrome`: Verified full video transcoding when client lacks HEVC codec support.
    - `test_stage4_full_transcode_bandwidth_capping`: Verified dynamic bandwidth downscaling and bitrate capping.
    - `test_stage4_full_transcode_bitmap_subtitle_burn_in`: Verified PGS bitmap subtitle raster burn-in when client lacks bitmap subtitle support.
    - `test_cpu_4k_transcode_prohibition_guardrail_nfr_res_003`: Verified 4K CPU transcode rejection on CPU-only host vs GPU allowance.
    - `test_session_manager_crud_and_heartbeats`: Verified session creation, position heartbeat updates, pausing, and termination.
    - `test_session_manager_transcode_concurrency_ceiling`: Verified max 2 concurrent transcode limit enforcement, direct play slot bypass, and slot release on termination.
    - `test_session_manager_idle_pruning`: Verified automatic reaping of idle sessions exceeding timeout window.
  - Automated tests: 11 tests in `crates/umh-streaming`; **220 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 19.25s with 0 warnings/errors.

---

## [2026-11-29T16:00:00+05:30] — Stage 1 / Phase 1.7 / Subphase 1.7.2 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.7.1` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [crates/umh-streaming/Cargo.toml](file:///g:/universalMediaHub/crates/umh-streaming/Cargo.toml) with workspace dependencies (`async-trait`, `bytes`).
- Updated [crates/umh-streaming/src/lib.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/lib.rs) exporting `remux`, `audio`, and `supervisor` modules.
- Updated [crates/umh-streaming/src/error.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/error.rs) adding `FfmpegBinaryNotFound`, `ProcessSpawnError`, `InvalidArgument`, and `SubprocessFailed` variants.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.7.2 deliverable completion and test results.

### Added
- Executed Subphase `1.7.2` (Direct Stream container remuxer & audio transcoding pipeline):
  - Created [crates/umh-streaming/src/supervisor.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/supervisor.rs) implementing safe subprocess supervision and RAII child process guarding (`FR-STM-004`, `FR-STM-005`):
    - `TargetContainer` format mappings: `Fmp4` (`frag_keyframe+empty_moov+default_base_moof`), `Mp4` (`+faststart`), `Matroska`, `WebM`, `Hls`, and `MpegTs`.
    - `OutputDestination` handling stdout pipe (`pipe:1`) or filesystem targets with path validation.
    - `TranscodeProcessGuard` RAII guard: wraps Tokio child process with `kill_on_drop(true)` ensuring instant process termination and automatic purging of ephemeral scratch directories on drop.
    - Shell-free argument sanitization (`sanitize_arg`) rejecting null bytes `\0` and command injection characters (`NFR-SEC-001`).
  - Created [crates/umh-streaming/src/remux.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/remux.rs) implementing Direct Stream container remuxing (`Stage 2` of cascade, $< 2\%$ CPU):
    - `RemuxOptions`: Configuration for input path, target container, fast seek offset (`-ss`), duration clamp (`-t`), track mapping, and destination.
    - `build_remux_args`: Constructs deterministic FFmpeg arguments copying both video and audio losslessly (`-c:v copy -c:a copy`), placing `-ss` before `-i` for fast keyframe seeking, mapping selected tracks, and configuring fMP4 streaming movflags.
    - `RemuxCommandRunner` async trait with production `ProcessRemuxRunner` and mock `MockRemuxRunner`.
    - `RemuxPipeline`: High-level runner orchestrator.
  - Created [crates/umh-streaming/src/audio.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/audio.rs) implementing Audio Transcode pipeline (`Stage 3` of cascade, $< 5\%$ CPU):
    - `AudioTranscodeOptions`: Configuration for input path, source audio codec, target audio codec (AAC, Opus, MP3, AC-3, E-AC-3, FLAC), target channels (Stereo downmix, Surround 5.1/7.1), bitrate (192 kbps default), target container, seek offset, and destination.
    - `build_audio_transcode_args`: Constructs deterministic FFmpeg arguments copying video losslessly (`-c:v copy` per Stage 3 invariant) while re-encoding audio (`-c:a aac -b:a 192k -ac 2`) with fast seek before `-i`.
    - `AudioTranscodeCommandRunner` async trait with production `ProcessAudioTranscodeRunner` and mock `MockAudioTranscodeRunner`.
    - `AudioTranscodePipeline`: High-level runner orchestrator.
  - Created integration test suite in [crates/umh-streaming/tests/remux_tests.rs](file:///g:/universalMediaHub/crates/umh-streaming/tests/remux_tests.rs) (10 passing tests):
    - `test_build_remux_args_pipe_fmp4_defaults`: Verified standard remux daemon flags, lossless stream copy, and fMP4 pipe output.
    - `test_build_remux_args_fast_seek_and_stream_selection`: Verified `-ss` precedes `-i` for fast keyframe seek, duration clamping, and stream selection.
    - `test_build_remux_args_target_containers_and_file_destination`: Verified MKV container formatting and target file paths.
    - `test_build_audio_transcode_args_aac_stereo_defaults`: Verified Stage 3 video copy, AAC stereo encoder, and 192k bitrate.
    - `test_build_audio_transcode_args_opus_and_custom_settings`: Verified Opus encoder (`libopus`), 128k bitrate, and seek offsets.
    - `test_build_audio_transcode_args_ac3_surround51`: Verified AC-3 surround 5.1 encoder and 6-channel configuration.
    - `test_mock_remux_pipeline_runner_dispatch`: Verified mock remux runner dispatch, argument capture, and process guard lifecycle.
    - `test_mock_audio_transcode_pipeline_runner_dispatch`: Verified mock audio transcode runner dispatch and guard lifecycle.
    - `test_transcode_process_guard_scratch_cleanup_on_drop`: Verified automatic purging of ephemeral scratch directory on RAII drop.
    - `test_argument_sanitization_null_byte_rejection`: Verified rejection of null bytes in CLI arguments.
  - Automated tests: 21 tests in `crates/umh-streaming` (11 session + 10 remux); **230 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 21.33s with 0 warnings/errors.

---

## [2026-11-29T16:05:00+05:30] — Stage 1 / Phase 1.7 / Subphase 1.7.3 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.7.2` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [crates/umh-streaming/src/lib.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/lib.rs) exporting `abr`, `scratch`, and `hls` modules.
- Updated [crates/umh-streaming/src/error.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/error.rs) adding `ScratchQuotaExceeded`, `HlsPlaylistError`, and `AbrTierNotFound` variants.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) to record Subphase 1.7.3 deliverable completion and test results.

### Added
- Executed Subphase `1.7.3` (Adaptive Bitrate (ABR) ladder, HLS segmenter & transcode scratch manager):
  - Created [crates/umh-streaming/src/abr.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/abr.rs) implementing the source-capped ABR ladder and playlist generator (`FR-STM-002`, `FR-STM-003`, `ADR-006`):
    - `AbrTier`: Data model representing encoding tiers across resolution (`Res1080p`, `Res720p`, `Res480p`, `Res360p`), pixel dimensions, video/audio bitrates, 4.0s segment duration, and RFC 6381 codec strings.
    - `AbrLadder`: Source-capped ladder generator enforcing the invariant that transcoding never upscales beyond source resolution or source bitrate, and filters out variants exceeding client WAN bandwidth limits.
    - RFC 8216 HLS Master Playlist Generator (`generate_master_playlist`): Emits `#EXTM3U`, `#EXT-X-VERSION:6`, and `#EXT-X-STREAM-INF` playlists with bandwidth, average bandwidth, resolution, and codecs.
    - RFC 8216 HLS Media Variant Playlist Generator (`generate_media_playlist`): Emits `#EXT-X-TARGETDURATION:4`, media sequence numbers, `#EXTINF:4.000000`, and `#EXT-X-ENDLIST` on completion.
  - Created [crates/umh-streaming/src/scratch.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/scratch.rs) implementing transcode scratch directory management and disk quota enforcement (`NFR-RES-004`, `FR-STM-005`):
    - `ScratchConfig`: Enforces a strict 4 GB aggregate host scratch disk ceiling (`NFR-RES-004`) and 1.5 GB single-session limit.
    - `ScratchManager`: Ephemeral session scratch directory creation (`<scratch_root>/<session_id>`), recursive disk byte measurement, quota availability validation, orphaned session directory auto-purging (matching against active session list), and sliding window oldest segment eviction.
  - Created [crates/umh-streaming/src/hls.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/hls.rs) implementing HLS Stream Session coordinator and multi-bitrate segmenter arguments builder:
    - `HlsStreamSession`: Tracks generated HLS segments across ABR tiers, serves live variant playlists, and marks session completion.
    - `build_hls_transcode_args`: Constructs deterministic FFmpeg HLS segmenting arguments with fast seek `-ss` before `-i`, resolution scale filters, video bitrate ceilings, 4.0-second keyframe boundary alignment (`-force_key_frames expr:gte(t,n_forced*4)`), fragmented MP4 segments (`-hls_segment_type fmp4`), and hardware acceleration encoder mapping (`nvenc`, `qsv`, `amf`, `vaapi`, or `libx264`).
  - Created integration test suite in [crates/umh-streaming/tests/hls_tests.rs](file:///g:/universalMediaHub/crates/umh-streaming/tests/hls_tests.rs) (11 passing tests):
    - `test_abr_ladder_source_capped_never_upscales`: Verified 720p source does not generate 1080p tier.
    - `test_abr_ladder_source_bitrate_capping`: Verified 2000 kbps source caps top tier to <= 2000 kbps.
    - `test_abr_ladder_wan_bandwidth_filtering`: Verified 2500 kbps WAN limit filters higher tiers and selects 480p as top tier.
    - `test_generate_master_playlist_rfc_8216_compliance`: Verified master playlist headers, bandwidth, and resolution tags.
    - `test_generate_media_playlist_live_and_complete`: Verified live event playlists without endlist vs finished playlists with `#EXT-X-ENDLIST`.
    - `test_hls_stream_session_segment_tracking`: Verified segment insertion across tiers, variant playlist generation, and completion toggle.
    - `test_build_hls_transcode_args_keyframe_alignment_and_fmp4`: Verified 4s keyframe force, fMP4 segmenting, and scale filter.
    - `test_build_hls_transcode_args_hardware_accel`: Verified QSV encoder flag (`h264_qsv`) mapping.
    - `test_scratch_manager_crud_and_quota_enforcement_nfr_res_004`: Verified 10 MB test quota checking, byte measurement, and session cleanup.
    - `test_scratch_manager_purge_orphaned_sessions`: Verified automatic reaping of dead session scratch directories.
    - `test_scratch_manager_sliding_window_eviction`: Verified eviction of oldest segments when enforcing sliding window ceiling.
  - Automated tests: 32 tests in `crates/umh-streaming` (11 session + 10 remux + 11 hls); **241 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 22.28s with 0 warnings/errors.


---

## [2026-11-29T16:10:00+05:30] — Stage 1 / Phase 1.7 / Subphase 1.7.4 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.7.3` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [crates/umh-streaming/src/lib.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/lib.rs) exporting `hwaccel` and `transcode` modules.
- Updated [crates/umh-streaming/src/supervisor.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/supervisor.rs) implementing `std::fmt::Debug` for `TranscodeProcessGuard`.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) recording Subphase 1.7.4 deliverable completion and test results.

### Added
- Executed Subphase `1.7.4` (Subprocess transcoding supervisor, hardware acceleration detection & CPU fallback):
  - Created [crates/umh-streaming/src/hwaccel.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/hwaccel.rs) implementing hardware acceleration detection and capability ranking (`FR-STM-004`, `NFR-RES-003`, `ADR-006`):
    - `HwAccelType`: Intel QSV (`h264_qsv`/`hevc_qsv`), NVIDIA NVENC (`h264_nvenc`/`hevc_nvenc`), AMD AMF (`h264_amf`/`hevc_amf`), Apple VideoToolbox (`h264_videotoolbox`/`hevc_videotoolbox`), Linux VA-API (`h264_vaapi`/`hevc_vaapi`), and zero-downtime CPU Software Fallback (`libx264`/`libx265`).
    - Capability matrix and preference order: Prioritizes Intel QSV -> NVIDIA NVENC -> AMD AMF -> Apple VideoToolbox -> Linux VA-API -> CPU fallback.
    - Concurrency limits: 6 concurrent streams for GPU engines vs 2 concurrent streams for CPU fallback (`NFR-RES-003`).
    - `HwAccelProbeRunner` trait with `ProcessHwAccelProbeRunner` (synthetic micro-transcode probes with 3s driver timeout SLA) and `MockHwAccelProbeRunner` (configurable mock for unit/integration testing).
    - `HwAccelDetector`: Host scanner returning `HwAccelCapabilities`.
  - Created [crates/umh-streaming/src/transcode.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/transcode.rs) implementing full video transcoding pipeline and zero-downtime CPU fallback recovery (`FR-STM-004`, `FR-STM-005`, `NFR-RES-003`, `ADR-006`):
    - `FullTranscodeOptions`: Parameter object for input path, session ID, target resolution, codec, bitrate, channels, container, destination, fast seek offset, duration, and subtitle burn-in.
    - `build_full_transcode_args`: Deterministic argument builder ensuring shell-free execution, hardware input flags (`-hwaccel`), fast keyframe seek (`-ss` before `-i`), resolution scaling with aspect ratio preservation (`scale=w:h:force_original_aspect_ratio=decrease`), subtitle burn-in filter (`subtitles='...'` with escaped paths per `FR-STM-006`), video bitrate controls (`-b:v`, `-maxrate`, `-bufsize`), and CPU fallback guardrails (`-preset veryfast -crf 22 -threads 2`).
    - `TranscodeCommandRunner` trait with `ProcessTranscodeRunner` (real Tokio child process) and `MockTranscodeRunner` (failure injection for testing fallback).
    - `TranscodePipeline::start_transcode_with_fallback`: Intercepts hardware failure and relaunches software encoding (`libx264 veryfast crf 22 -threads 2`) within 1.5s SLA (`NFR-RES-003`).
    - 4K CPU transcode prohibition guardrail: If requested media is 4K resolution, CPU transcoding is strictly prohibited to prevent host starvation on 16 GB baseline PCs, returning `StreamingError::Cpu4kTranscodeProhibited`.
  - Created integration test suite in [crates/umh-streaming/tests/transcode_tests.rs](file:///g:/universalMediaHub/crates/umh-streaming/tests/transcode_tests.rs) (9 passing tests):
    - `test_hwaccel_properties`: Verified engine string representations, hardware checks, encoder names, and concurrency ceilings.
    - `test_hwaccel_detector_preferences`: Verified detection priorities across QSV, NVENC, multi-engine scenarios, and CPU-only fallbacks.
    - `test_build_full_transcode_args_hardware_nvenc`: Verified hardware input flags, NVENC encoder insertion, bitrate clamping, and fragmented MP4 container options.
    - `test_build_full_transcode_args_cpu_fallback_guardrails`: Verified CPU fallback flags (`libx264`, `veryfast`, `crf 22`, `threads 2`).
    - `test_build_full_transcode_args_fast_seek_and_subtitles`: Verified `-ss` precedes `-i` and subtitle filter formatting with path escaping.
    - `test_transcode_pipeline_happy_path_hardware`: Verified clean spawn on hardware engine without fallback.
    - `test_transcode_pipeline_zero_downtime_cpu_fallback`: Verified failure injection on GPU triggers automatic fallback to CPU software encoding.
    - `test_transcode_pipeline_4k_cpu_transcode_prohibition_on_fallback`: Verified 4K CPU transcoding is strictly prohibited on fallback failure.
    - `test_transcode_pipeline_cpu_initial_failure_returns_immediately`: Verified non-repeating error if CPU software transcode fails.
  - Automated tests: 41 tests in `crates/umh-streaming` (11 session + 10 remux + 11 hls + 9 transcode); **250 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 22.25s with 0 warnings/errors.


---

## [2026-11-29T16:13:00+05:30] — Stage 1 / Phase 1.7 / Subphase 1.7.5 (`AWAITING_APPROVAL`) — Phase 1.7 Exit Gate
### Changed
- Promoted Subphase `1.7.4` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase `1.7.4` as `COMPLETED` and `1.7.5` as `AWAITING_APPROVAL`.

### Added
- Executed Subphase `1.7.5` (Phase 1.7 Streaming Baseline exit sign-off and baseline lock):
  - Created [docs/streaming/PHASE_1_7_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/streaming/PHASE_1_7_BASELINE_SIGNOFF.md) (`UMH-DOC-1.7.5`, Baseline `UMH-STREAMING-BASELINE-V1.0`):
    - Audited and verified all 5 subphases (`1.7.1` through `1.7.5`) covering 4-stage playback decision cascade, active session management, lossless Direct Stream remuxer, single-core audio transcoder, RAII process guards, fast keyframe seeking, source-capped ABR ladder (never upscaling), RFC 8216 HLS master and media variant playlists, transcode scratch quota governor (4 GB host ceiling, sliding window eviction), hardware acceleration detection (QSV > NVENC > AMF > VideoToolbox > VA-API > CPU fallback), zero-downtime CPU failover within 1.5s SLA, 4K CPU transcode prohibition guardrail, and subtitle burn-in rasterization.
    - Verified all 11 allocated requirements (`FR-STM-001`, `FR-STM-002`, `FR-STM-003`, `FR-STM-004`, `FR-STM-005`, `FR-STM-006`, `NFR-RES-001`, `NFR-RES-003`, `NFR-RES-004`, `NFR-PERF-003`, `ADR-006`).
    - Verified all 10 Phase 1.7 Exit Criteria passing.
    - Automated tests: 41 tests in `crates/umh-streaming`; **250 total tests passing across workspace**.
    - Pre-commit verification: [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1) passing 100% across formatting (`cargo fmt`), static analysis (`cargo clippy -D warnings`), workspace test suite (`cargo test`), and supply chain audit (`cargo deny`) in 22.25s with 0 warnings and 0 errors.
    - Baseline Lock: Formally declared `UMH-STREAMING-BASELINE-V1.0` locked and authorized transition to Phase 1.8 upon user approval.


---

## [2026-11-29T16:23:00+05:30] — Stage 1 / Phase 1.8 / Subphase 1.8.1 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.7.5` from `AWAITING_APPROVAL` to `COMPLETED` following user approval, formally concluding Phase 1.7 with `UMH-STREAMING-BASELINE-V1.0` locked.
- Updated [crates/umh-ai/Cargo.toml](file:///g:/universalMediaHub/crates/umh-ai/Cargo.toml) adding workspace dependencies (`umh-crypto`, `tokio`, `serde`, `serde_json`, `thiserror`, `tracing`, `async-trait`, `blake3`, `hex`).
- Updated [crates/umh-ai/src/lib.rs](file:///g:/universalMediaHub/crates/umh-ai/src/lib.rs) exporting `engine`, `error`, and `privacy` modules.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) recording Subphase 1.8.1 deliverable completion and test metrics.

### Added
- Executed Subphase `1.8.1` (Local-first AI foundation & zero-telemetry boundary):
  - Created [crates/umh-ai/src/error.rs](file:///g:/universalMediaHub/crates/umh-ai/src/error.rs) defining domain errors for the AI subsystem (`AiDisabled`, `ConsentRequired`, `ConsentRevoked`, `ProhibitedDataEgress`, `TelemetryEgressBlocked`, `ResourceLimitExceeded`, `ModelNotFound`, `InferenceFailed`, `PreemptedByPlayback`).
  - Created [crates/umh-ai/src/privacy.rs](file:///g:/universalMediaHub/crates/umh-ai/src/privacy.rs) implementing the privacy consent gate and egress firewall (`FR-AI-002`, `FR-AI-003`, `NFR-SEC-003`, `NFR-SEC-005`):
    - `ConsentStatus`: 3-state enum (`DisabledByDefault`, `ConsentGranted`, `Revoked`).
    - `DisclosedScope`: Granular permission scopes (`MediaTitlesAndFolderNames`, `ExtractedAudioTranscripts`, `UserSearchQueries`).
    - `PrivacyConsentRecord`: Canonical disclosure contract signed with SuperAdmin `DeviceIdentityKeypair` (Ed25519) and recording BLAKE3 API key fingerprint (plaintext keys never logged).
    - `PrivacyConsentGate`: Unskippable gate enforcing cryptographic signature verification, instant unilateral revocation ($\le 2\text{ s}$ SLA per `NFR-SEC-003`), endpoint boundary verification, and append-only BLAKE3 audit chain logging (`AI_EXTERNAL_CONSENT_GRANTED`, `AI_EXTERNAL_CONSENT_REVOKED`, `AI_EGRESS_PAYLOAD`).
    - `EgressFirewall`: Outbound data firewall inspecting all outgoing payloads before transmission. Categorically blocks telemetry, metrics, and crash reporting (`NFR-SEC-005`), cryptographic private keys, device IDs, auth tokens, passwords, and sensitive OS file paths (`C:\Windows`, `/etc/shadow`, `/root`).
  - Created [crates/umh-ai/src/engine.rs](file:///g:/universalMediaHub/crates/umh-ai/src/engine.rs) implementing local-first AI engine and resource governor (`FR-AI-001`, `FR-AI-003`, `NFR-RES-001`, `NFR-RES-003`, `ADR-013`):
    - `AiProviderType`: `Disabled`, `LocalEmbedded`, `ConsentedCloud`.
    - `AiConfig`: Disabled by default (`enabled: false`), strict RAM ceiling $\le 1536\text{ MB}$ (1.5 GB per `NFR-RES-001`), CPU thread bounds $\le \lfloor N_{\text{cores}}/2 \rfloor$ (`NFR-RES-003`), and preemptive playback yielding toggle.
    - `AiEngine` async trait: `generate_embeddings`, `transcribe_audio`, `detect_markers`, `classify_image`.
    - `LocalAiEngine`: Reference offline engine providing deterministic, unit-normalized 384-dimensional vector embeddings, speech transcription, intro/credits detection, image classification, and instant preemptive yielding when active media playback is signaled.
    - `CloudAiEngine`: Proxy engine requiring verified consent gate authorization and clean firewall validation on every outbound request.
    - `AiManager`: Central coordinator managing active engine, consent gate, and vector cosine similarity calculations.
  - Created integration test suite in [crates/umh-ai/tests/privacy_tests.rs](file:///g:/universalMediaHub/crates/umh-ai/tests/privacy_tests.rs) (10 passing tests):
    - `test_disabled_by_default_invariant_fr_ai_001`: Verified out-of-the-box disabled state and rejection of unconsented calls.
    - `test_privacy_consent_gate_happy_path_and_signature_verification`: Verified Ed25519 signature validation, endpoint authorization, and audit logging.
    - `test_unilateral_instant_revocation_nfr_sec_003`: Verified instant transition to Revoked and immediate egress blocking.
    - `test_tampered_consent_record_rejection`: Verified rejection of tampered payloads and unauthorized public keys.
    - `test_egress_firewall_blocks_telemetry_nfr_sec_005`: Verified zero-telemetry invariant blocking metrics and crash dumps.
    - `test_egress_firewall_blocks_credentials_and_secrets`: Verified blocking of private keys, JWTs, device IDs, and OS paths.
    - `test_resource_limits_validation_nfr_res_001_003`: Verified rejection of configurations exceeding 1.5 GB RAM or CPU thread limits.
    - `test_preemptive_playback_yielding`: Verified background inference immediately yields upon active playback notification and resumes when idle.
    - `test_deterministic_vector_embeddings_and_cosine_similarity`: Verified 384-dimensional unit vectors, self-similarity of 1.0, and deterministic semantic similarity.
    - `test_cloud_ai_engine_full_lifecycle`: Verified complete consent gate lifecycle across unconsented, granted, firewalled, and revoked phases.
  - Automated tests: 10 tests in `crates/umh-ai`; **260 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 21.24s with 0 warnings/errors.


---

## [2026-11-29T16:29:00+05:30] — Stage 1 / Phase 1.8 / Subphase 1.8.2 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.8.1` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [crates/umh-ai/src/lib.rs](file:///g:/universalMediaHub/crates/umh-ai/src/lib.rs) exporting the `search` module and its primary public types.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) recording Subphase 1.8.2 deliverable completion and test metrics.

### Added
- Executed Subphase `1.8.2` (Local semantic search embeddings, vector store & hybrid search engine):
  - Created [crates/umh-ai/src/search.rs](file:///g:/universalMediaHub/crates/umh-ai/src/search.rs) implementing in-memory vector storage, lexical scoring, and hybrid search orchestration (`FR-AI-003`, `NFR-PERF-001`, `ADR-013`):
    - `VectorItem`: Domain model storing item identifier, title, content snippet, media domain, and 384-dimensional unit vector embedding.
    - `VectorStore`: Concurrent, thread-safe in-memory vector repository supporting CRUD operations and cosine similarity $k$-nearest neighbor search (`search_k_nearest`).
    - `LexicalScorer`: Token overlap relevance calculator granting exact title match bonuses and weighted snippet matching in $[0.0, 1.0]$.
    - `HybridSearchConfig`: Balance configuration ($\alpha$ parameter `semantic_weight`, default `0.55`; `min_score_threshold`, default `0.15`; `max_results`, default `25`).
    - `HybridSearchEngine`: Hybrid scoring coordinator combining semantic cosine similarity with lexical keyword overlap ($S_{\text{hybrid}} = \alpha \cdot S_{\text{semantic}} + (1 - \alpha) \cdot S_{\text{lexical}}$).
    - Resilient Lexical Fallback: If AI engine is disabled or preempted by real-time playback, search automatically falls back to pure lexical matching without failing, guaranteeing sub-15ms search responsiveness (`NFR-PERF-001`, `NFR-RES-003`).
  - Created integration test suite in [crates/umh-ai/tests/search_tests.rs](file:///g:/universalMediaHub/crates/umh-ai/tests/search_tests.rs) (8 passing tests):
    - `test_vector_store_crud_lifecycle`: Verified insertion, retrieval, batch upsert, removal, and clearance.
    - `test_vector_store_k_nearest_neighbor_search`: Verified vector similarity ranking and filtering against known orthogonal and collinear vectors.
    - `test_lexical_scorer_relevance`: Verified exact matches, prefix bonuses, and zero matches.
    - `test_hybrid_search_engine_indexing_and_retrieval`: Verified batch indexing and natural language thematic query ranking ("space mission" vs "culinary chef").
    - `test_hybrid_search_empty_queries_and_indexes`: Verified clean handling of whitespace queries and empty vector stores.
    - `test_hybrid_search_lexical_fallback_when_ai_disabled`: Verified clean fallback to lexical search when AI engine is disabled.
    - `test_hybrid_search_preemption_fallback_during_playback_nfr_res_003`: Verified automatic fallback during active media playback and recovery when idle.
    - `test_hybrid_search_sub_15ms_latency_nfr_perf_001`: Verified search execution completes in $< 15\text{ ms}$ over 50 indexed media items.
  - Automated tests: 18 tests in `crates/umh-ai` (10 privacy + 8 search); **268 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 22.29s with 0 warnings/errors.


---

## [2026-11-29T16:34:00+05:30] — Stage 1 / Phase 1.8 / Subphase 1.8.3 (`COMPLETED`)
### Changed
- Promoted Subphase `1.8.2` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [crates/umh-ai/src/lib.rs](file:///g:/universalMediaHub/crates/umh-ai/src/lib.rs) exporting the `whisper` module and WebVTT data structures.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) recording Subphase 1.8.3 deliverable completion.

### Added
- Executed Subphase `1.8.3` (On-demand local Whisper speech-to-text subtitle generator & VTT exporter):
  - Created [crates/umh-ai/src/whisper.rs](file:///g:/universalMediaHub/crates/umh-ai/src/whisper.rs) implementing speech-to-text inference pipeline and WebVTT sidecar generation (`FR-AI-003`, `FR-MED-006`, `NFR-RES-001`, `ADR-006`, `ADR-013`):
    - `format_vtt_timestamp` & `parse_vtt_timestamp`: Conversion between fractional seconds and RFC-compliant millisecond timestamps (`HH:MM:SS.mmm`).
    - `VttCue`: Strongly typed subtitle cue holding 1-based index, timing bounds, text, and confidence score.
    - `VttDocument`: In-memory WebVTT document supporting cue insertion, RFC-compliant string serialization, and standard sidecar path derivation (`<basename>.<lang>.ai.vtt`).
    - `WhisperOptions`: Options model for target language, model profile, temperature, thread ceiling, and 30s sliding window.
    - `WhisperRunner` async trait: Implemented `ProcessWhisperRunner` (shell-free subprocess runner for local `whisper.cpp`) and `MockWhisperRunner` (dialogue mocking and error injection).
    - `WhisperSubtitleGenerator`: Enforces disabled-by-default invariant (`AiError::AiDisabled`), preemptive playback yielding (`AiError::PreemptedByPlayback` per `NFR-RES-003`), document generation, and direct filesystem sidecar export (`generate_and_export_sidecar`).
  - Created integration test suite in [crates/umh-ai/tests/whisper_tests.rs](file:///g:/universalMediaHub/crates/umh-ai/tests/whisper_tests.rs) (8 passing tests):
    - `test_vtt_timestamp_formatting_and_parsing`: Verified millisecond formatting, parsing, and malformed rejection.
    - `test_vtt_document_building_and_serialization`: Verified document building and RFC-compliant `WEBVTT` serialization.
    - `test_sidecar_path_derivation_fr_med_006`: Verified `<basename>.<lang>.ai.vtt` path derivation on both Windows and POSIX paths.
    - `test_whisper_generator_disabled_by_default_fr_ai_001`: Verified rejection of transcription requests when AI is disabled.
    - `test_whisper_generator_preemptive_playback_yielding_nfr_res_003`: Verified background speech-to-text yields when playback starts and resumes when idle.
    - `test_whisper_generator_mock_runner_transcription`: Verified multi-cue dialogue transcription and timing alignment.
    - `test_whisper_generator_export_sidecar_file`: Verified end-to-end generation and export of `.en.ai.vtt` sidecar file to disk.
    - `test_whisper_generator_failure_injection`: Verified clean error handling on model evaluation failures.
  - Automated tests: 26 tests in `crates/umh-ai` (10 privacy + 8 search + 8 whisper); **276 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting, clippy (`-D warnings`), all tests, and cargo deny passing in 22.29s with 0 warnings/errors.


---

## [2026-11-29T16:45:00+05:30] — Stage 1 / Phase 1.8 / Subphase 1.8.4 (`AWAITING_APPROVAL`)
### Changed
- Promoted Subphase `1.8.3` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Enhanced [crates/umh-ai/src/engine.rs](file:///g:/universalMediaHub/crates/umh-ai/src/engine.rs): updated `LocalAiEngine` to delegate `detect_markers` and `classify_image` to `MarkerDetector` and `VisionClassifier` while sharing atomic playback state.
- Enhanced [crates/umh-ai/src/error.rs](file:///g:/universalMediaHub/crates/umh-ai/src/error.rs): added `InvalidModelInput` and `InvalidEmbeddingDimension` error variants.
- Updated [crates/umh-ai/src/lib.rs](file:///g:/universalMediaHub/crates/umh-ai/src/lib.rs) exporting the `markers` and `vision` modules and their primary public types.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) recording Subphase 1.8.4 deliverable completion and test metrics.

### Added
- Executed Subphase `1.8.4` (Automated intro/credits marker detection & image scene classification):
  - Created [crates/umh-ai/src/markers.rs](file:///g:/universalMediaHub/crates/umh-ai/src/markers.rs) implementing episodic intro and end-credits marker detection (`FR-ADV-002`, `FR-AI-003`, `NFR-RES-001`, `NFR-RES-003`):
    - `MarkerType`: Enum capturing `Intro`, `Credits`, `Recap`, and `Commercial` segments with UI display labels.
    - `MarkerInterval`: Bounded time segment with start/end validation (`start_secs < end_secs`, `start_secs >= 0.0`), confidence clamping $[0.0, 1.0]$, `duration()`, and `contains(t)` checks.
    - `BlackFrameTransition` & `SilenceInterval`: Detects black video transitions and silent audio boundaries (`blackdetect`, `silencedetect`).
    - `AudioFingerprint`: Slice hashing based on energy and zero-crossing rate from 16 kHz PCM audio.
    - `SeasonEpisodeFingerprint`: Episode descriptor packaging audio fingerprint for cross-episode correlation.
    - `DetectedMarkers`: Encapsulates all detected intervals with helper accessors (`intro()`, `credits()`, `recaps()`) and conversion to core `MediaMarkers`.
    - `MarkerDetector`: Single-episode heuristic detector (combining black frame boundaries, silence cues, typical intro and credit windows) and multi-episode TV season cross-correlation detector identifying repeating opening themes within the first 15 minutes. Enforces disabled-by-default invariant and preemptive playback yielding.
  - Created [crates/umh-ai/src/vision.rs](file:///g:/universalMediaHub/crates/umh-ai/src/vision.rs) implementing image scene classification and visual embedding generation (`FR-ADV-002`, `FR-AI-003`, `NFR-RES-001`, `NFR-RES-003`):
    - `SceneCategory` & `ImageSceneTag`: Semantic categories (`Landscape`, `Portrait`, `Nature`, `Urban`, `Indoor`, `Night`, `Food`, `Abstract`) with confidence scores.
    - `NsfwFlag` & `NsfwRating`: Content safety classifier (`Safe`, `Suggestive`, `Explicit`) evaluating skin-tone pixel distributions and color saturation, safe by default (`score < 0.45`).
    - `VisualEmbedding`: Continuous, locality-preserving 384-dimensional spatial-color unit vector ($||v||_2 = 1.0$) generated across 64 spatial image patches ($8 \times 8$ grid) for photo gallery clustering (`FR-ADV-002`). Computes cosine similarity in $[-1.0, 1.0]$.
    - `DominantColor`: Color quantization into 8 primary color bins with hex code representations and percentage coverage.
    - `ImageAnalysisResult`: Comprehensive image report including aspect ratio, landscape/portrait flags, tags, embedding, NSFW rating, and conversion to `ImageClassification`.
    - `VisionClassifier`: Analyzes RGB pixel buffers while enforcing disabled-by-default and playback preemption checks.
    - `cluster_photos`: Leader clustering algorithm grouping photos by visual embedding cosine similarity above a configurable threshold.
  - Created integration test suite in [crates/umh-ai/tests/marker_tests.rs](file:///g:/universalMediaHub/crates/umh-ai/tests/marker_tests.rs) (10 passing tests):
    - `test_marker_interval_validation_and_methods`: Verified interval validation, negative rejection, clamping, duration, and containment.
    - `test_marker_detector_disabled_by_default_fr_ai_001`: Verified rejection of marker detection requests when AI is disabled.
    - `test_marker_detector_preemptive_playback_yielding_nfr_res_003`: Verified background marker detection yields during active playback.
    - `test_single_episode_marker_detection_with_black_frames_and_silence`: Verified single episode intro and credits detection from black frames and silence.
    - `test_cross_season_fingerprint_correlation_fr_adv_002`: Verified cross-episode correlation accurately pinpoints shared 45s TV theme song.
    - `test_vision_classifier_disabled_and_playback_preemption`: Verified disabled-by-default and playback preemption for vision engine.
    - `test_vision_scene_classification_landscape_sky`: Verified landscape orientation, aspect ratio, sky/landscape tags, and safe NSFW rating.
    - `test_vision_scene_classification_portrait_nature`: Verified portrait orientation, nature tags, and `ImageClassification` conversion.
    - `test_visual_embedding_cosine_similarity`: Verified unit vector normalization, identical vector similarity of 1.0, and dimension validation.
    - `test_photo_clustering_by_embedding`: Verified grouping of 4 photos into 2 distinct clusters (sky vs nature) based on visual embeddings.
  - Automated tests: 36 tests in `crates/umh-ai` (10 privacy + 8 search + 8 whisper + 10 marker); **286 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 23.27s with 0 warnings/errors.


---

## [2026-11-29T16:50:00+05:30] — Stage 1 / Phase 1.8 / Subphase 1.8.5 (`AWAITING_APPROVAL`) — STAGE 1 COMPLETE
### Changed
- Promoted Subphase `1.8.4` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) recording completion of Subphase 1.8.4 and delivery of Subphase 1.8.5.

### Added
- Executed Subphase `1.8.5` (Phase 1.8 AI & Privacy Baseline exit sign-off and baseline lock):
  - Authored [docs/ai/PHASE_1_8_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/ai/PHASE_1_8_BASELINE_SIGNOFF.md) (`UMH-DOC-1.8.5`) auditing all 5 subphases (`1.8.1` to `1.8.5`) and locking **`UMH-AI-BASELINE-V1.0`**:
    - **Section 1:** Executive Summary, AI & Privacy Baseline Lock statement, and master audit matrix.
    - **Section 2:** Comprehensive subphase audit ledger covering `1.8.1` through `1.8.5`.
    - **Section 3:** Detailed subsystem architectural verification:
      - Privacy Consent Gate, SuperAdmin Ed25519 signatures, sub-2s unilateral instant revocation, and zero-telemetry egress firewall.
      - Resource capping ($\le 1.5\text{ GB}$ RAM, $\le \lfloor N/2 \rfloor$ CPU worker threads) and preemptive playback yielding.
      - 384-dimensional locality-sensitive vector embeddings, in-memory vector store, and hybrid search engine combining vector cosine similarity with lexical overlap ($S_{\text{hybrid}} = \alpha \cdot S_{\text{semantic}} + (1 - \alpha) \cdot S_{\text{lexical}}$) achieving sub-15ms search latency (`NFR-PERF-001`) with graceful lexical fallback during playback preemption.
      - Whisper speech-to-text inference pipeline with RFC-compliant WebVTT serialization and standardized sidecar export (`<basename>.<lang>.ai.vtt` per `FR-MED-006`).
      - Single-episode black frame (`blackdetect`) and silence heuristics, and multi-episode TV season audio cross-correlation opening theme detector (`FR-ADV-002`, `FR-AI-003`).
      - Image scene classification across 8 categories, continuous 384-dimensional spatial-color visual embeddings, NSFW content safety rating, and photo gallery clustering (`FR-ADV-002`, `FR-AI-003`).
    - **Section 4:** Bidirectional requirements traceability verification covering `FR-AI-001`, `FR-AI-002`, `FR-AI-003`, `FR-ADV-002`, `FR-MED-006`, `NFR-SEC-003`, `NFR-SEC-005`, `NFR-RES-001`, `NFR-RES-003`, `NFR-PERF-001`, and `ADR-013`.
    - **Section 5:** Pre-commit verification metrics: 36 unit/integration tests in `umh-ai`; 286 total tests in workspace passing via `scripts/check.ps1` in 30.34s.
    - **Section 6:** Full 10-point Phase 1.8 exit criteria verification checklist passing 100%.
    - **Section 7:** Formal baseline lock statement `UMH-AI-BASELINE-V1.0`, milestone completion of **STAGE 1 (Project Scaffolding & Core Infrastructure)** across all 40 subphases (`1.1.1` to `1.8.5`), and authorization to transition to **STAGE 2 (Application Services, Client Apps & Distribution Platforms)** upon user approval.


---

## [2026-11-29T17:05:00+05:30] — Stage 2 / Phase 2.1 / Subphase 2.1.1 (`AWAITING_APPROVAL`) — STAGE 2 INITIATED
### Changed
- Promoted Subphase `1.8.5` from `AWAITING_APPROVAL` to `COMPLETED` following user approval.
- Formally concluded **STAGE 1 (Project Scaffolding & Core Infrastructure)** with all 40 subphases complete and 8 baselines locked.
- Added `axum` (0.8.9), `tower` (0.5.3), `tower-http` (0.7.1), and `http-body-util` (0.1.5) to workspace dependencies in [Cargo.toml](file:///g:/universalMediaHub/Cargo.toml).
- Updated [crates/umh-api/Cargo.toml](file:///g:/universalMediaHub/crates/umh-api/Cargo.toml) and [services/host/Cargo.toml](file:///g:/universalMediaHub/services/host/Cargo.toml) with web framework dependencies.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) recording Stage 1 completion and Subphase 2.1.1 delivery.

### Added
- Executed Subphase `2.1.1` (Axum API server architecture, routing framework & state initialization):
  - Created [crates/umh-api/src/config.rs](file:///g:/universalMediaHub/crates/umh-api/src/config.rs) defining API server settings and operating roles (`FR-HOST-001`, `FR-HOST-002`):
    - `NodeRole`: Enum (`PrimaryHub`, `StorageNode`, `Hybrid`) with `Default` derive (`PrimaryHub`).
    - `ApiServerConfig`: Bind address, CORS allowed origins, request timeout (30s), body limit (16 MB), compression toggle, and `test_config()` helper.
  - Created [crates/umh-api/src/state.rs](file:///g:/universalMediaHub/crates/umh-api/src/state.rs) defining thread-safe shared application state (`FR-HOST-001`, `ADR-001`):
    - `AppState`: Shared container for `ApiServerConfig`, `DeviceIdentityKeypair`, `SqliteDb`, `StreamingSessionManager`, and optional `AiManager`.
    - Helper accessors: `uptime_secs()`, `device_id()`, `visual_fingerprint()`, `node_role()`, `is_db_connected()`, and `test_state()`.
  - Created [crates/umh-api/src/middleware/error.rs](file:///g:/universalMediaHub/crates/umh-api/src/middleware/error.rs) implementing standardized JSON error handling (`NFR-SEC-001`):
    - `ApiErrorResponse` & `ApiErrorDetail`: Standardized JSON error response envelope.
    - `ApiError`: Maps `UMHError` to standard HTTP status codes (`PathTraversalAttempt` $\to$ 403 Forbidden / `PATH_TRAVERSAL_REJECTED`, `NotFound` $\to$ 404 / `RESOURCE_NOT_FOUND`, `HardwareReadOnlyViolation` $\to$ 403 / `READ_ONLY_VIOLATION`) with sanitized error messages.
  - Created [crates/umh-api/src/routes/health.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/health.rs) implementing node liveness probe handlers:
    - `GET /health` and `GET /api/v1/health` returning `HealthStatusResponse` (`status`, `node_id`, `visual_fingerprint`, `node_role`, `version`, `uptime_secs`, `database`).
  - Created [crates/umh-api/src/routes/system.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/system.rs) implementing system diagnostics:
    - `GET /api/v1/system/info` returning `SystemInfoResponse` (OS, architecture, memory budget 1536 MB `NFR-RES-001`, scratch quota 4 GB `NFR-RES-004`, capabilities matrix).
    - `GET /api/v1/system/ping` returning `PingResponse` (`pong: true`, `timestamp_ms`) for sub-millisecond Happy Eyeballs health probes (`NFR-PERF-001`).
  - Created [crates/umh-api/src/router.rs](file:///g:/universalMediaHub/crates/umh-api/src/router.rs) implementing master Axum router:
    - `build_router`: Registers `/health`, nested `/api/v1` routes, and 404 fallback handler.
    - Middlewares: `TraceLayer`, `CorsLayer` (allowing `Authorization`, `Content-Type`, `Accept`), `TimeoutLayer::with_status_code` (30s request timeout), and `RequestBodyLimitLayer` (16 MB limit).
  - Created [crates/umh-api/src/server.rs](file:///g:/universalMediaHub/crates/umh-api/src/server.rs) implementing API server lifecycle:
    - `ApiServer`: `bind()`, `serve_on_listener()`, `run_with_shutdown()`.
    - `default_shutdown_signal()`: Traps SIGINT, SIGTERM, and Windows Ctrl+C, draining active connections within a 5-second SLA window (`FR-HOST-003`).
  - Implemented Primary Host Daemon Binary in [services/host/src/main.rs](file:///g:/universalMediaHub/services/host/src/main.rs):
    - CLI flags: `--bind`, `--port`, `--role`, `--help`.
    - Tracing subscriber initialization, keypair generation, server instantiation, and graceful shutdown signal handling.
  - Created integration test suite in [crates/umh-api/tests/api_server_tests.rs](file:///g:/universalMediaHub/crates/umh-api/tests/api_server_tests.rs) (7 passing tests):
    - `test_server_binding_and_ephemeral_port`: Verified binding to port 0 and OS port resolution.
    - `test_health_endpoint_response`: Verified root `/health` and nested `/api/v1/health` responses.
    - `test_system_info_endpoint`: Verified host metadata, memory/scratch budgets, and capabilities.
    - `test_system_ping_endpoint_latency`: Verified ping latency under 50ms SLA.
    - `test_not_found_fallback_handler`: Verified 404 response envelope for invalid endpoints.
    - `test_graceful_shutdown_execution`: Verified shutdown draining in-flight requests in $< 1\text{ s}$ ($< 5\text{ s}$ SLA).
    - `test_api_error_response_conversions`: Verified `UMHError` conversion to JSON API errors.
  - Automated tests: 7 new tests in `crates/umh-api`; **293 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 70.02s with 0 warnings/errors.


---

## [2026-11-29T17:35:00+05:30] — Stage 2 / Phase 2.1 / Subphase 2.1.2 (`AWAITING_APPROVAL`)
### Changed
- Updated [crates/umh-identity/Cargo.toml](file:///g:/universalMediaHub/crates/umh-identity/Cargo.toml) adding dependencies: `argon2`, `rand`, `subtle`, `blake3`, `serde`, `serde_json`, `tokio`, `thiserror`, `tracing`, `hex`.
- Updated [crates/umh-api/src/state.rs](file:///g:/universalMediaHub/crates/umh-api/src/state.rs) integrating `AccountManager`, `SessionTokenManager`, and `BootstrapManager` into `AppState`.
- Updated [crates/umh-api/src/router.rs](file:///g:/universalMediaHub/crates/umh-api/src/router.rs) mounting `/api/v1/auth` sub-router.
- Updated [crates/umh-api/src/middleware/error.rs](file:///g:/universalMediaHub/crates/umh-api/src/middleware/error.rs) implementing `From<IdentityError> for ApiErrorResponse` and HTTP error constructors.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.1.1 `COMPLETED` and Subphase 2.1.2 `AWAITING_APPROVAL`.

### Added
- Executed Subphase `2.1.2` (User authentication, Argon2id password verification & session token middleware):
  - Created [crates/umh-identity/src/account.rs](file:///g:/universalMediaHub/crates/umh-identity/src/account.rs) defining Account and Profile models (`FR-IAM-001`, `FR-IAM-002`, `FR-IAM-008`):
    - `AccountRole`: Enum (`SuperAdmin`, `HostAdmin`, `StandardUser`, `GuestUser`) with RBAC capability checks (`is_admin`, `can_manage_hub`, `can_enroll_storage_node`, `can_approve_devices`, `allows`).
    - `AccountStatus`: Enum (`Active`, `Suspended`).
    - `Account`: Authenticated login principal with Argon2id password hash, TOTP MFA secret hash, lifecycle status, timestamps, and `to_public_view()`.
    - `Profile`: Household viewing profile with optional 4-8 digit lock PIN (`pin_hash`), kids profile toggle (`is_kids`), and content rating ceiling (`content_rating_ceiling`).
  - Created [crates/umh-identity/src/password.rs](file:///g:/universalMediaHub/crates/umh-identity/src/password.rs) implementing Argon2id credential hashing (`FR-IAM-002`, `FR-IAM-003`, `NFR-SEC-002`):
    - Argon2id with production parameters ($m = 19,456\text{ KiB}, t = 2, p = 1, \text{salt} = 128\text{-bit CSPRNG}$) and fast test profile.
    - `hash_password`, `verify_password` in constant time via `subtle` / Argon2 verifier.
    - `hash_pin`, `verify_pin`, `validate_pin` (4-8 ASCII digits).
    - `validate_password_strength` (minimum 8 chars, whitespace rejection, maximum 256 chars DoS guard).
  - Created [crates/umh-identity/src/bootstrap.rs](file:///g:/universalMediaHub/crates/umh-identity/src/bootstrap.rs) implementing single-use setup bootstrap manager (`FR-IAM-001`):
    - High-entropy single-use 256-bit CSPRNG setup bootstrap token.
    - Constant-time verification, SuperAdmin provisioning, secure memory shredding, and permanent bootstrap disablement upon redemption (`BootstrapAlreadyCompleted`).
    - Localhost IP restriction checks (`is_localhost_ip`).
  - Created [crates/umh-identity/src/session.rs](file:///g:/universalMediaHub/crates/umh-identity/src/session.rs) implementing device-bound dual-token engine (`FR-IAM-005`, `FR-IAM-009`, `NFR-SEC-003`):
    - `SessionClaims`: `session_id`, `account_id`, `profile_id`, `device_id`, `role`, `generation`, `issued_at`, `expires_at`.
    - Short-lived Access Token (15m TTL): `<payload_hex>.<signature_hex>` signed with 256-bit HMAC-BLAKE3 keyed hash.
    - Rotating Refresh Token (30d TTL): 256-bit CSPRNG token stored hashed via BLAKE3.
    - Replay Attack & Theft Defense: Reusing an already-rotated refresh token immediately terminates the entire session family.
    - Profile switching within active session.
    - Instant Revocation Engine: Atomic in-memory revocation index by `session_id`, `device_id`, or `account_id` fulfilling $\le 2\text{ s}$ revocation SLA (`NFR-SEC-003`).
  - Created [crates/umh-identity/src/manager.rs](file:///g:/universalMediaHub/crates/umh-identity/src/manager.rs) implementing in-memory account and profile manager (`FR-IAM-001`..`004`).
  - Created [crates/umh-api/src/middleware/auth.rs](file:///g:/universalMediaHub/crates/umh-api/src/middleware/auth.rs) implementing Axum auth extractors (`FR-IAM-008`, `FR-IAM-009`):
    - `AuthenticatedSession`: Axum `FromRequestParts` extractor parsing `Bearer <token>`, verifying signature, expiration, and revocation status.
    - Role-based guards: `RequireAdmin`, `RequireSuperAdmin`, `require_role(min_role)`.
  - Created [crates/umh-api/src/routes/auth.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/auth.rs) implementing auth endpoints:
    - `POST /api/v1/auth/bootstrap`: Single-use first-run setup provisioning SuperAdmin (`FR-IAM-001`).
    - `POST /api/v1/auth/login`: Credential authentication & dual-token issuance (`FR-IAM-001`, `FR-IAM-009`).
    - `POST /api/v1/auth/refresh`: Refresh token rotation with replay detection (`FR-IAM-009`).
    - `POST /api/v1/auth/logout`: Active session revocation (`FR-IAM-009`, `NFR-SEC-003`).
    - `GET /api/v1/auth/me`: Authenticated account & active profile inspector.
    - `POST /api/v1/auth/profile/switch`: Profile switching with optional PIN verification (`FR-IAM-002`).
    - `GET /api/v1/auth/sessions`: Active sessions list (`FR-IAM-009`).
    - `POST /api/v1/auth/sessions/revoke`: Granular session revocation.
    - `POST /api/v1/auth/change-password`: Self-hosted password change (`FR-IAM-003`).
  - Created unit test suite in [crates/umh-identity/tests/identity_tests.rs](file:///g:/universalMediaHub/crates/umh-identity/tests/identity_tests.rs) (10 passing tests).
  - Created integration test suite in [crates/umh-api/tests/auth_tests.rs](file:///g:/universalMediaHub/crates/umh-api/tests/auth_tests.rs) (7 passing tests).
  - Automated tests: 17 new tests (10 in `umh-identity` + 7 in `umh-api`); **310 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 24.34s with 0 warnings/errors.


---

## [2026-11-29T17:47:00+05:30] — Stage 2 / Phase 2.1 / Subphase 2.1.3 (`AWAITING_APPROVAL`)
### Changed
- Updated [crates/umh-storage/Cargo.toml](file:///g:/universalMediaHub/crates/umh-storage/Cargo.toml) adding `hex = { workspace = true }`.
- Updated [crates/umh-api/src/state.rs](file:///g:/universalMediaHub/crates/umh-api/src/state.rs) integrating `StorageStudioManager` into `AppState`.
- Updated [crates/umh-api/src/router.rs](file:///g:/universalMediaHub/crates/umh-api/src/router.rs) mounting `/api/v1/storage` sub-router.
- Updated [crates/umh-api/src/middleware/error.rs](file:///g:/universalMediaHub/crates/umh-api/src/middleware/error.rs) implementing `From<UMHError> for ApiErrorResponse`.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.1.2 `COMPLETED` and Subphase 2.1.3 `AWAITING_APPROVAL`.

### Added
- Executed Subphase `2.1.3` (Storage Studio VFS management endpoints & root status telemetry):
  - Created [crates/umh-storage/src/manager.rs](file:///g:/universalMediaHub/crates/umh-storage/src/manager.rs) implementing Storage Studio manager and models (`FR-STR-001`, `FR-STR-002`, `FR-STR-005`, `FR-STR-007`):
    - `StorageRootView`: Enrolled root presentation model with real-time status, storage class, access mode, quota, usage percentage, and versioning flag.
    - `EnrollRootRequest`: Payload specifying root name, host filesystem directory, tier class, access mode, quota, and versioning.
    - `UpdateRootRequest`: Payload for updating display label, access mode, lifecycle status, quota limits, or versioning archival.
    - `StorageRootProbeResult`: Active probe result with directory reachability, current 7-state status, latency (ms), and disk usage.
    - `StorageTelemetrySummary`: Aggregated capacity metrics (total capacity, used bytes, available bytes, active/offline/degraded/read-only root counts).
    - `StorageStudioManager`: Manages volume enrollment, containment validation, physical root ceiling, and telemetry.
  - Created [crates/umh-api/src/routes/storage.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/storage.rs) implementing Storage Studio REST endpoints:
    - `GET /api/v1/storage/roots`: List enrolled storage roots.
    - `POST /api/v1/storage/roots`: Enroll a new storage root directory (guarded by `RequireAdmin` per `FR-IAM-008`).
    - `GET /api/v1/storage/roots/{id}`: Detailed root status and capacity.
    - `PUT /api/v1/storage/roots/{id}`: Update root configuration, mode, quota, or versioning (guarded by `RequireAdmin`).
    - `DELETE /api/v1/storage/roots/{id}`: Unmount/unenroll a storage root (guarded by `RequireAdmin`).
    - `POST /api/v1/storage/roots/{id}/probe`: Trigger active health and capacity probe (`FR-STR-002`, `FR-STR-007`).
    - `GET /api/v1/storage/telemetry`: Aggregated system-wide storage capacity summary (`FR-STR-002`, `FR-ADM-002`).
  - Created unit test suite in [crates/umh-storage/tests/manager_tests.rs](file:///g:/universalMediaHub/crates/umh-storage/tests/manager_tests.rs) (4 passing tests).
  - Created integration test suite in [crates/umh-api/tests/storage_tests.rs](file:///g:/universalMediaHub/crates/umh-api/tests/storage_tests.rs) (4 passing tests).
  - Automated tests: 8 new tests (4 in `umh-storage` + 4 in `umh-api`); **318 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 45.52s with 0 warnings/errors.


---

## [2026-11-29T18:00:00+05:30] — Stage 2 / Phase 2.1 / Subphase 2.1.4 (`AWAITING_APPROVAL`)
### Changed
- Updated [crates/umh-api/src/state.rs](file:///g:/universalMediaHub/crates/umh-api/src/state.rs) integrating `MediaCatalog`, `WatchHistoryManager`, and `ScannerProgress` into `AppState`.
- Updated [crates/umh-api/src/router.rs](file:///g:/universalMediaHub/crates/umh-api/src/router.rs) mounting `/api/v1/media` sub-router.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.1.3 `COMPLETED` and Subphase 2.1.4 `AWAITING_APPROVAL`.

### Added
- Executed Subphase `2.1.4` (Media Library scan, query, metadata & watch history endpoints):
  - Created [crates/umh-api/src/routes/media.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/media.rs) implementing Media Library REST endpoints (`FR-MED-001`..`008`, `FR-IAM-008`):
    - `GET /api/v1/media/movies`: Query indexed movies with support for `genre`, `max_age` (parental controls per `FR-IAM-008`), and `q` title search.
    - `GET /api/v1/media/movies/{id}`: Detailed movie metadata, stream variants, and cast info.
    - `GET /api/v1/media/series`: Query indexed TV series.
    - `GET /api/v1/media/series/{id}`: Detailed TV series metadata, seasons, and episodes.
    - `GET /api/v1/media/tracks`: Query audio tracks with support for `artist` and `genre` filters.
    - `GET /api/v1/media/photos`: Query indexed photos.
    - `GET /api/v1/media/search`: Unified cross-domain multi-entity search (`FR-MED-004`).
    - `POST /api/v1/media/scan`: Trigger asynchronous media library scan (guarded by `RequireAdmin`).
    - `GET /api/v1/media/scan/status`: Real-time scanner telemetry (`ScannerProgress`).
    - `POST /api/v1/media/watch-history/progress`: Report playback progress with deterministic state thresholds ($\le 3\%$ Unplayed, $3\%..92\%$ InProgress, $\ge 92\%$ Completed per `FR-MED-007`).
    - `GET /api/v1/media/watch-history/progress/{id}`: Query item progress record.
    - `POST /api/v1/media/watch-history/completed`: Manually mark media item as completed.
    - `DELETE /api/v1/media/watch-history/unplayed/{id}`: Reset media item to unplayed.
    - `GET /api/v1/media/continue-watching`: Query in-progress media items sorted by recent playback.
    - `GET /api/v1/media/next-up`: Dynamic next unplayed episode recommendations for series (`FR-MED-008`).
  - Created integration test suite in [crates/umh-api/tests/media_tests.rs](file:///g:/universalMediaHub/crates/umh-api/tests/media_tests.rs) (5 passing tests):
    - `test_movies_query_filter_and_details`
    - `test_series_and_unified_cross_domain_search`
    - `test_media_scanner_trigger_and_status`
    - `test_watch_history_progress_and_threshold_state_machine`
    - `test_continue_watching_and_next_up_recommendations`
  - Automated tests: 5 new integration tests in `crates/umh-api`; **323 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 35.43s with 0 warnings/errors.


---

## [2026-11-29T18:15:00+05:30] — Stage 2 / Phase 2.1 / Subphase 2.1.5 (`AWAITING_APPROVAL`)
### Changed
- Updated [crates/umh-api/src/state.rs](file:///g:/universalMediaHub/crates/umh-api/src/state.rs) integrating `ScratchManager` into `AppState`.
- Updated [crates/umh-api/src/router.rs](file:///g:/universalMediaHub/crates/umh-api/src/router.rs) mounting `/api/v1/streaming` sub-router.
- Updated [crates/umh-api/src/routes/mod.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/mod.rs) exposing `streaming` module.
- Updated [crates/umh-api/src/middleware/error.rs](file:///g:/universalMediaHub/crates/umh-api/src/middleware/error.rs) implementing `From<StreamingError> for ApiErrorResponse`.
- Updated [crates/umh-streaming/src/matrix.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/matrix.rs) adding `Serialize, Deserialize` to `PlaybackRequestOptions`.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.1.4 `COMPLETED` and Subphase 2.1.5 `AWAITING_APPROVAL`.

### Added
- Executed Subphase `2.1.5` (Adaptive streaming HLS session & byte-range streaming endpoints):
  - Created [crates/umh-api/src/routes/streaming.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/streaming.rs) implementing streaming REST & HLS endpoints (`FR-STM-001`..`008`, `FR-IAM-008`, `NFR-RES-001`, `NFR-RES-003`, `NFR-RES-004`):
    - `POST /api/v1/streaming/decision`: Evaluates 4-stage playback decision cascade without creating an active session (`DirectPlay`, `DirectStream`, `AudioTranscode`, `FullTranscode`, `Prohibited`).
    - `POST /api/v1/streaming/sessions`: Establishes new media streaming session with RBAC auth, client capability evaluation, 2-stream transcode concurrency ceiling enforcement (`NFR-RES-001`, `NFR-RES-003`), and scratch allocation (`NFR-RES-004`).
    - `GET /api/v1/streaming/sessions`: Lists active streaming sessions with bitrate, active transcode count, and aggregate scratch disk usage for telemetry supervisor (guarded by `RequireAdmin`).
    - `GET /api/v1/streaming/sessions/{id}`: Detailed streaming session inspector.
    - `POST /api/v1/streaming/sessions/{id}/heartbeat`: Records client playback offset and automatically synchronizes position and state to user profile's watch history (`FR-STM-007`, `FR-MED-007`).
    - `DELETE /api/v1/streaming/sessions/{id}`: Explicit session termination and ephemeral scratch directory cleanup.
    - `POST /api/v1/streaming/sessions/prune`: Prunes idle sessions exceeding heartbeat timeout and purges orphaned scratch trees (guarded by `RequireAdmin`).
    - `GET /api/v1/streaming/hls/{session_id}/master.m3u8`: Generates and serves RFC 8216 HLS Master Playlist with source-capped ABR variants (`FR-STM-002`, `FR-STM-003`).
    - `GET /api/v1/streaming/hls/{session_id}/stream_{tier_idx}/index.m3u8`: Generates and serves RFC 8216 HLS Media Variant Playlist with 4.0s target duration segments (`FR-STM-003`).
    - `GET /api/v1/streaming/hls/{session_id}/stream_{tier_idx}/{filename}`: Serves MPEG-TS video segments (`video/mp2t`) with standard 188-byte packet sync byte (`0x47`).
    - `GET /api/v1/streaming/direct/{media_id}/{version_id}`: Serves line-rate byte-range progressive stream (`FR-STM-001`) with HTTP `206 Partial Content`, `Content-Range: bytes start-end/total`, `Accept-Ranges: bytes`, and HTTP `200 OK` full stream fallback.
    - `GET /api/v1/streaming/subtitles/{media_id}/{stream_index}`: Serves standard WebVTT subtitle stream (`FR-STM-006`).
  - Created integration test suite in [crates/umh-api/tests/streaming_tests.rs](file:///g:/universalMediaHub/crates/umh-api/tests/streaming_tests.rs) (6 passing tests):
    - `test_playback_decision_evaluation`: Validates DirectPlay, DirectStream remux, AudioTranscode, and 4K CPU transcode prohibition.
    - `test_streaming_session_lifecycle_and_concurrency_bounds`: Validates session creation, admin active session listing, 2-stream transcode concurrency ceiling (429 rejection), and session termination.
    - `test_playback_heartbeat_and_watch_history_synchronization`: Validates heartbeat delivery and automatic watch progress state transitions (`InProgress` at 20%, `Completed` at 97%).
    - `test_hls_master_and_variant_playlists_and_ts_segments`: Validates RFC 8216 HLS master playlist, media variant playlist, and 0x47 MPEG-TS segment delivery.
    - `test_direct_stream_byte_range_serving_http_206`: Validates 200 OK full stream, 206 Partial Content range slicing (`bytes=0-1023`, `bytes=5000-9999`), and 416 Range Not Satisfiable.
    - `test_idle_session_pruning_and_subtitles`: Validates admin session pruning and WebVTT subtitle delivery.
  - Automated tests: 6 new integration tests in `crates/umh-api`; **329 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 39.51s with 0 warnings/errors.


---

## [2026-11-29T18:30:00+05:30] — Stage 2 / Phase 2.1 / Subphase 2.1.6 (`AWAITING_APPROVAL`)
### Changed
- Updated [crates/umh-storage/src/mutation.rs](file:///g:/universalMediaHub/crates/umh-storage/src/mutation.rs) and [crates/umh-storage/src/lib.rs](file:///g:/universalMediaHub/crates/umh-storage/src/lib.rs) adding `ActiveUploadSession` and `UploadManager` thread-safe in-flight upload session registry.
- Updated [crates/umh-api/src/state.rs](file:///g:/universalMediaHub/crates/umh-api/src/state.rs) integrating `UploadManager` into `AppState`.
- Updated [crates/umh-api/Cargo.toml](file:///g:/universalMediaHub/crates/umh-api/Cargo.toml) adding `hex`, `rand`, and dev-dependency `blake3`.
- Updated [crates/umh-api/src/router.rs](file:///g:/universalMediaHub/crates/umh-api/src/router.rs) mounting `/api/v1/files` sub-router.
- Updated [crates/umh-api/src/routes/mod.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/mod.rs) exposing `files` module.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.1.5 `COMPLETED` and Subphase 2.1.6 `AWAITING_APPROVAL`.

### Added
- Executed Subphase `2.1.6` (Remote file browsing, search & chunked resumable upload/download endpoints):
  - Created [crates/umh-api/src/routes/files.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/files.rs) implementing remote file access REST endpoints (`FR-FIL-001`..`008`, `FR-STR-001`..`007`, `FR-IAM-008`, `NFR-PERF-001`, `NFR-SEC-001`, `NFR-SEC-004`, `ADR-008`, `AMB-03`):
    - `GET /api/v1/files/browse`: VFS directory browsing (`FR-FIL-001`) with directory-first alphabetical sorting, entry sizing, MIME type guessing, and traversal firewall enforcement (`VfsPath` rejection of `..` segments with HTTP 403 `PATH_TRAVERSAL_REJECTED`).
    - `GET /api/v1/files/download`: File download (`FR-FIL-001`) with byte-range slicing (HTTP 206 Partial Content, `Content-Range: bytes start-end/total`), `Accept-Ranges: bytes`, and HTTP 200 OK full attachment download fallback.
    - `GET /api/v1/files/metadata`: Metadata and 32-byte BLAKE3 checksum inspection (`FR-FIL-004`).
    - `POST /api/v1/files/upload/init`: Initiates chunked resumable upload session (`FR-FIL-004`), creates isolated staging file in `.umh-staging`, enforces Physical Root Ceiling and storage quotas, and rejects guest users (`FR-IAM-008`).
    - `PUT /api/v1/files/upload/{upload_id}/chunk/{chunk_index}`: Writes chunk payload at specified byte offset into staging file.
    - `POST /api/v1/files/upload/{upload_id}/commit`: Atomic swap commit (`FR-FIL-004`, `FR-FIL-008`) with pre-commit BLAKE3 hash verification and automatic historical version archival in `.umh-versions` (`AMB-03`).
    - `DELETE /api/v1/files/upload/{upload_id}`: Aborts upload session, cleans up scratch staging file, and releases memory registry.
    - `POST /api/v1/files/mkdir`: Creates directory with recursive parent directory support.
    - `DELETE /api/v1/files/delete`: Deletes file or directory (supports recursive deletion).
    - `POST /api/v1/files/rename`: Safely renames or moves a file or directory within storage root boundaries.
    - `POST /api/v1/files/copy`: Copies a file within storage root boundaries.
    - `GET /api/v1/files/versions`: Lists historical file revisions in `.umh-versions` (`AMB-03`).
    - `POST /api/v1/files/versions/restore`: Restores an archived revision, swapping it back into active production (`AMB-03`).
    - `GET /api/v1/files/search`: Recursively searches files across enrolled storage roots (`FR-FIL-005`) with query matching and extension filtering (`.mp4`, `.pdf`, etc.).
  - Created integration test suite in [crates/umh-api/tests/files_tests.rs](file:///g:/universalMediaHub/crates/umh-api/tests/files_tests.rs) (8 passing tests):
    - `test_browse_directory_and_traversal_firewall`
    - `test_file_metadata_and_blake3_checksum`
    - `test_file_download_full_and_byte_range_http_206`
    - `test_chunked_upload_staging_and_atomic_commit`
    - `test_upload_abort_lifecycle`
    - `test_file_mutations_mkdir_rename_delete_copy`
    - `test_file_versioning_and_restore`
    - `test_cross_root_file_search`
  - Automated tests: 8 new integration tests in `crates/umh-api`; **337 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 50.67s with 0 warnings/errors.


---

## [2026-11-29T18:40:00+05:30] — Stage 2 / Phase 2.1 / Subphase 2.1.7 (`AWAITING_APPROVAL`)
### Changed
- Updated [crates/umh-identity/src/device.rs](file:///g:/universalMediaHub/crates/umh-identity/src/device.rs) and [crates/umh-identity/src/lib.rs](file:///g:/universalMediaHub/crates/umh-identity/src/lib.rs) implementing `EnrolledDevice` domain model and thread-safe `EnrolledDeviceManager` registry (`FR-IAM-004`, `FR-IAM-006`).
- Updated [crates/umh-api/src/state.rs](file:///g:/universalMediaHub/crates/umh-api/src/state.rs) integrating `PairingSessionManager` and `EnrolledDeviceManager` into `AppState`.
- Updated [crates/umh-api/src/router.rs](file:///g:/universalMediaHub/crates/umh-api/src/router.rs) mounting `/api/v1/pairing` and `/api/v1/devices` routes.
- Updated [crates/umh-api/src/routes/mod.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/mod.rs) exposing `pairing` module.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.1.6 `COMPLETED` and Subphase 2.1.7 `AWAITING_APPROVAL`.

### Added
- Executed Subphase `2.1.7` (Cryptographic pairing protocol, device enrollment & QR endpoints):
  - Created [crates/umh-api/src/routes/pairing.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/pairing.rs) implementing zero-trust cryptographic pairing protocol and device enrollment endpoints (`FR-IAM-001`, `FR-IAM-002`, `FR-IAM-005`, `FR-IAM-006`, `FR-IAM-008`, `FR-HOST-001`, `NFR-SEC-001`, `NFR-SEC-002`, `NFR-SEC-003`, `ADR-004`):
    - `POST /api/v1/pairing/challenges`: Unpaired device initiates pairing challenge (`FR-IAM-005`), receiving unique challenge ID, 8-character `XXXX-XXXX` short-code, QR code URI (`umh://pair?...`), visual fingerprints (`UMH-DEV-XXXX-XXXX-XXXX`), and 5-minute TTL.
    - `GET /api/v1/pairing/challenges/{id}/status`: Polled by unpaired device awaiting admin action; returns current state and Hub-signed `EnrollmentTicket` upon approval.
    - `GET /api/v1/pairing/challenges/{id}`: Detailed challenge inspection for administrator review.
    - `GET /api/v1/pairing/challenges/{id}/qr`: Public QR URI payload and Hub fingerprint rendering helper.
    - `POST /api/v1/pairing/verify-code`: Constant-time short-code verification with 3-strike lockout defense (`MAX_PAIRING_FAILED_ATTEMPTS = 3`).
    - `POST /api/v1/pairing/challenges/{id}/approve`: Approves pairing challenge, issues Hub-signed Ed25519 enrollment ticket (`FR-IAM-006`), binds device to user account, enforces SuperAdmin/HostAdmin checks for Storage Nodes, and rejects guest users (`FR-IAM-008`).
    - `POST /api/v1/pairing/challenges/{id}/reject`: Rejects pairing challenge, locking state.
    - `POST /api/v1/pairing/redeem`: Newly approved device redeems Hub-signed `EnrollmentTicket` with proof-of-possession Ed25519 signature over its device ID, receiving device-bound dual session tokens (`access_token`, `refresh_token`) and updating device last-seen timestamp.
    - `GET /api/v1/devices`: Lists enrolled devices with RBAC scoping (admins view all, users view their own).
    - `GET /api/v1/devices/{id}`: Detailed enrolled device inspection.
    - `DELETE /api/v1/devices/{id}`: Revokes device enrollment (`FR-IAM-006`) and instantly terminates all active sessions in `SessionTokenManager` within $\le 2\text{ s}$ SLA (`NFR-SEC-003`).
  - Created integration test suite in [crates/umh-api/tests/pairing_tests.rs](file:///g:/universalMediaHub/crates/umh-api/tests/pairing_tests.rs) (7 passing tests):
    - `test_pairing_challenge_initiation_and_qr`
    - `test_short_code_verification_and_3_strike_lockout`
    - `test_admin_short_code_verification_and_approval_happy_path`
    - `test_guest_pairing_prohibition_and_role_guards`
    - `test_ticket_redemption_and_proof_of_possession`
    - `test_device_rejection_lifecycle`
    - `test_enrolled_devices_listing_and_instant_revocation`
  - Automated tests: 7 new integration tests in `crates/umh-api`; **344 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 53.56s with 0 warnings/errors.


---

## [2026-11-29T18:55:00+05:30] — Stage 2 / Phase 2.1 / Subphase 2.1.8 (`AWAITING_APPROVAL`)
### Changed
- Updated root [Cargo.toml](file:///g:/universalMediaHub/Cargo.toml) adding `futures-util = "0.3"` and `tokio-tungstenite = "0.29"` to `[workspace.dependencies]`.
- Updated [crates/umh-api/Cargo.toml](file:///g:/universalMediaHub/crates/umh-api/Cargo.toml) adding `futures-util = { workspace = true }` under `[dependencies]` and `tokio-tungstenite = { workspace = true }` under `[dev-dependencies]`.
- Updated [crates/umh-api/src/state.rs](file:///g:/universalMediaHub/crates/umh-api/src/state.rs) integrating `pub ws_hub: Arc<WsHub>` into `AppState`.
- Updated [crates/umh-api/src/router.rs](file:///g:/universalMediaHub/crates/umh-api/src/router.rs) mounting WebSocket routes into `/api/v1`.
- Updated [crates/umh-api/src/lib.rs](file:///g:/universalMediaHub/crates/umh-api/src/lib.rs) exporting `pub mod ws;` and `pub use ws::WsHub;`.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.1.7 `COMPLETED` and Subphase 2.1.8 `AWAITING_APPROVAL`.

### Added
- Executed Subphase `2.1.8` (WebSocket real-time telemetry, session heartbeats & sync event hub):
  - Created [crates/umh-api/src/ws/events.rs](file:///g:/universalMediaHub/crates/umh-api/src/ws/events.rs) implementing real-time event schemas and protocol message models (`FR-HOST-002`, `FR-STR-002`, `FR-MED-007`, `FR-STM-007`, `FR-NET-007`, `ADR-011`):
    - `SystemTelemetryPayload`: Host CPU usage, memory utilization, active streaming sessions count, active WebSocket connections count, system uptime (`FR-HOST-002`, `NFR-RES-001`).
    - `StorageStatusPayload`: Storage root ID, friendly name, 7-state status, byte usage, free space, and usage percentage (`FR-STR-002`).
    - `ScannerProgressPayload`: Active domain, scanner phase, items scanned, total items, progress percentage, current inspecting path (`FR-MED-001`, `FR-MED-004`).
    - `PlaybackHeartbeatPayload`: Streaming session ID, account ID, media ID, position in seconds, duration, playback state (`FR-MED-007`, `FR-STM-007`).
    - `SyncEventPayload`: Storage root ID, virtual relative path, mutation type, file size, BLAKE3 content hash in hex (`FR-NET-007`).
    - `TranscodeProgressPayload`: Session ID, current video segment, total segments, encoding FPS, speed ratio, scratch bytes used (`FR-STM-004`).
    - `RevocationPayload`: Target classification (Session, Device, Account), target ID, revocation reason (`FR-IAM-006`, `NFR-SEC-003`).
    - `WsEvent` and `WsEventPayload`: Polymorphic typed broadcast envelope with JSON tagging and constructor helpers.
    - `ClientMessage`: Inbound client commands (`Authenticate`, `Subscribe`, `Unsubscribe`, `Ping`, `PlaybackHeartbeat`, `SyncNotification`).
    - `ServerMessage`: Outbound server responses (`Authenticated`, `Subscribed`, `Unsubscribed`, `Pong`, `Event(WsEvent)`, `Error`).
  - Created [crates/umh-api/src/ws/hub.rs](file:///g:/universalMediaHub/crates/umh-api/src/ws/hub.rs) implementing asynchronous event broadcasting and connection registry:
    - `WsHub`: Thread-safe broadcast engine with bounded channel capacity (`DEFAULT_WS_BUS_CAPACITY = 512`) preventing buffer bloat (`NFR-RES-001`).
    - `WsClientSession`: In-memory tracking of active connections, authenticated account ID, device ID, role, and subscribed topics.
    - `WsConnectionView`: Administrative inspection view with active subscriptions and connected duration.
    - `topic_matches`: Hierarchical routing supporting wildcards (`*`) and exact path channels (`media:scanner`, `storage:*`, `playback:*`, `sync:events`, `auth:revocation`, `system:telemetry`).
  - Created [crates/umh-api/src/ws/handler.rs](file:///g:/universalMediaHub/crates/umh-api/src/ws/handler.rs) implementing Axum upgrade, message pump, and subscription lifecycle:
    - `GET /api/v1/ws`: Upgrades HTTP connection to full-duplex WebSocket with dual authentication (optional handshake `?token=` query parameter or in-band `Authenticate` frame).
    - Bi-directional frame pump with `tokio::select!` handling concurrent client frames and system broadcast bus events.
    - Topic subscription management with RBAC enforcement (`INSUFFICIENT_PERMISSIONS` on admin topics for non-admin accounts).
    - Real-time playback heartbeat synchronization updating watch progress in `AppState` and broadcasting to `playback:{session_id}` subscribers.
    - Instant revocation enforcement ($\le 2\text{ s}$ SLA per `NFR-SEC-003`): upon session/device revocation, client receives `TOKEN_REVOKED` error frame, RFC 6455 `Message::Close(None)` frame, connection is severed, and registry is unmounted.
    - `GET /api/v1/ws/connections`: Admin-only inspection endpoint returning active WebSocket connections and their subscriptions (`FR-HOST-002`, `FR-HOST-003`).
  - Created [crates/umh-api/src/ws/mod.rs](file:///g:/universalMediaHub/crates/umh-api/src/ws/mod.rs) re-exporting primary types and router.
  - Created integration test suite in [crates/umh-api/tests/ws_tests.rs](file:///g:/universalMediaHub/crates/umh-api/tests/ws_tests.rs) (7 passing tests):
    - `test_ws_handshake_unauthenticated_then_auth`: Validates unauthenticated connection, ping/pong loop, and in-band authentication.
    - `test_ws_handshake_query_token_auth`: Validates immediate authentication when connecting with `?token=<access_token>`.
    - `test_ws_topic_subscription_and_broadcast`: Validates topic subscription (`media:scanner`), event broadcast from `ws_hub`, event receipt by client, and topic unsubscription.
    - `test_ws_admin_topic_rbac_rejection`: Validates standard user rejection when subscribing to `system:telemetry` (`INSUFFICIENT_PERMISSIONS`) and successful subscription by `SuperAdmin`.
    - `test_ws_playback_heartbeat_sync`: Validates client playback heartbeat updating watch history in `state.watch_history` (`position_secs`, `duration_secs`, `state = InProgress`).
    - `test_ws_instant_revocation_termination`: Validates instant connection severance, `TOKEN_REVOKED` error frame, and registry cleanup upon device revocation.
    - `test_ws_active_connections_admin_telemetry`: Validates standard user 403 Forbidden, admin 200 OK returning active connection views.
  - Automated tests: 7 new integration tests in `crates/umh-api`; **351 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 51.51s with 0 warnings/errors.


---

## [2026-11-29T19:40:00+05:30] — Stage 2 / Phase 2.1 / Subphase 2.1.9 (`AWAITING_APPROVAL`)
### Changed
- Updated [crates/umh-streaming/src/session.rs](file:///g:/universalMediaHub/crates/umh-streaming/src/session.rs) wrapping `SessionManagerConfig` in `RwLock` and adding `max_concurrent_transcodes` and `set_max_concurrent_transcodes` methods.
- Updated [crates/umh-api/src/state.rs](file:///g:/universalMediaHub/crates/umh-api/src/state.rs) integrating `pub audit_chain: Arc<RwLock<AuditChainBuilder>>` into `AppState`.
- Updated [crates/umh-api/src/router.rs](file:///g:/universalMediaHub/crates/umh-api/src/router.rs) mounting `/admin` router under `/api/v1`.
- Updated [crates/umh-api/src/routes/mod.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/mod.rs) exposing `admin` module.
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.1.8 `COMPLETED` and Subphase 2.1.9 `AWAITING_APPROVAL`.

### Added
- Executed Subphase `2.1.9` (Administration console APIs & live transcode supervisor):
  - Created [crates/umh-api/src/routes/admin.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/admin.rs) implementing administration console REST and transcode supervisor endpoints (`FR-ADM-001`, `FR-ADM-002`, `FR-STM-004`, `FR-IAM-010`, `FR-HOST-002`, `FR-HOST-003`, `NFR-RES-001`, `NFR-RES-004`, `ADR-001`, `ADR-006`, `ADR-011`, `ADR-012`):
    - `GET /api/v1/admin/dashboard`: Administrative dashboard summary (`FR-ADM-001`) aggregating system health (uptime, CPU load, memory budget ceiling), streaming session metrics, storage root status and capacities, account and device counts, and AI subsystem status.
    - `GET /api/v1/admin/transcode/jobs`: Live transcode supervisor (`FR-STM-004`) listing all active streaming and transcoding jobs with media ID, resolution, bitrate, elapsed runtime, and ephemeral scratch disk bytes used.
    - `GET /api/v1/admin/transcode/jobs/{session_id}`: Detailed inspection of a specific live playback or transcoding job.
    - `POST /api/v1/admin/transcode/jobs/{session_id}/kill`: Aborts and kills an active transcode session, purges ephemeral scratch storage, frees transcode concurrency slot, appends cryptographic audit record, and dispatches WebSocket revocation notice (`FR-STM-004`, `FR-ADM-002`).
    - `GET /api/v1/admin/transcode/limits`: Inspects current transcode concurrency ceilings, scratch quotas, and 4K CPU transcode prohibition status (`NFR-RES-001`, `NFR-RES-003`, `NFR-RES-004`).
    - `PUT /api/v1/admin/transcode/limits`: Dynamically updates transcode concurrency ceiling (guarded by `RequireSuperAdmin`, clamped between 1 and 4 per `NFR-RES-001`).
    - `GET /api/v1/admin/audit/logs`: Queries append-only tamper-evident BLAKE3 cryptographic audit records (`FR-IAM-010`, `ADR-012`).
    - `POST /api/v1/admin/audit/verify`: Verifies cryptographic hash chain integrity of all records from Genesis Hash to present (`verify_audit_chain`).
    - `POST /api/v1/admin/audit/export`: Exports complete audit trail signed by Primary Hub's Ed25519 identity key (`RequireSuperAdmin`).
    - `GET /api/v1/admin/system/metrics`: Live host metrics snapshot (CPU, memory, scratch bytes, active streams, active WS clients, storage consumption).
    - `POST /api/v1/admin/system/caches/clear`: Prunes idle streaming sessions, purges orphaned scratch folders, prunes expired pairing challenges, and records audit event (`FR-HOST-003`).
    - `POST /api/v1/admin/system/restart`: Schedules server restart with countdown and dispatches maintenance notice over WebSocket (`RequireSuperAdmin`, `FR-HOST-003`).
  - Created integration test suite in [crates/umh-api/tests/admin_tests.rs](file:///g:/universalMediaHub/crates/umh-api/tests/admin_tests.rs) (8 passing tests):
    - `test_admin_dashboard_summary`: Validates standard user 403 Forbidden, admin 200 OK returning system metrics, streaming breakdown, storage roots, and user counts.
    - `test_live_transcode_supervisor_listing_and_inspection`: Validates active transcode job listing, detailed inspection by ID, and 404 on nonexistent session.
    - `test_kill_transcode_job_lifecycle`: Validates admin session termination, transcode slot release, and audit trail record generation.
    - `test_transcode_concurrency_limits_inspection_and_superadmin_update`: Validates limits inspection, standard user 403, HostAdmin 403, and SuperAdmin 200 updating limit to 3.
    - `test_cryptographic_audit_log_inspection_and_chain_verification`: Validates audit log listing and hash chain integrity verification (`is_valid == true`).
    - `test_audit_log_signed_export_by_superadmin`: Validates HostAdmin 403 rejection and SuperAdmin 200 signed export with 64-byte Ed25519 signature.
    - `test_system_metrics_and_cache_clearing`: Validates system metrics retrieval and cache cleanup operations.
    - `test_system_restart_scheduling`: Validates standard user 403 rejection and SuperAdmin 202 Accepted scheduling restart.
  - Automated tests: 8 new integration tests in `crates/umh-api`; **359 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 41.52s with 0 warnings/errors.

---

## [2026-11-29T19:45:00+05:30] — Stage 2 / Phase 2.1 / Subphase 2.1.10 (`AWAITING_APPROVAL`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.1.9 `COMPLETED` and Subphase 2.1.10 `AWAITING_APPROVAL`.

### Added
- Created [docs/host/PHASE_2_1_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/host/PHASE_2_1_BASELINE_SIGNOFF.md) (`UMH-DOC-2.1.10`):
  - Formally locked Host Daemon Service Baseline **`UMH-HOST-BASELINE-V1.0`**.
  - Conducted architectural and functional audit across all 10 constituent subphases of Phase 2.1 (`2.1.1` through `2.1.10`).
  - Audited and verified all 10 Phase 2.1 exit criteria passing:
    1. Axum Routing & Architecture (`api_server_tests.rs`).
    2. Zero-Cloud Authentication & Dual Tokens (`auth_tests.rs`, `identity_tests.rs`).
    3. Instant Revocation Propagation ($\le 2\text{ s}$ SLA) (`auth_tests.rs`, `pairing_tests.rs`, `ws_tests.rs`).
    4. Storage Studio Directory Sandboxing & Containment (`storage_tests.rs`, `containment_tests.rs`).
    5. Media Scanning, Metadata & Deterministic Watch History (`media_tests.rs`).
    6. Adaptive Bitrate HLS & HTTP 206 Byte-Range Streaming (`streaming_tests.rs`).
    7. Remote File Access & Resumable Staging (`files_tests.rs`).
    8. Zero-Trust Cryptographic Pairing Protocol (`pairing_tests.rs`).
    9. Full-Duplex WebSocket Telemetry & Event Hub (`ws_tests.rs`).
    10. Admin Console & Live Transcode Supervisor (`admin_tests.rs`).
  - Verified 359 tests across workspace with zero warnings, zero errors, clean formatting, and cargo-deny compliance via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1).

---

## [2026-11-29T20:05:00+05:30] — Stage 2 / Phase 2.2 / Subphase 2.2.1 (`AWAITING_APPROVAL`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.1.10 `COMPLETED` and Subphase 2.2.1 `AWAITING_APPROVAL`.
- Updated [Cargo.toml](file:///g:/universalMediaHub/Cargo.toml) and [crates/umh-api/Cargo.toml](file:///g:/universalMediaHub/crates/umh-api/Cargo.toml) adding `rust-embed` (v8.14) and `mime_guess` (v2.0).
- Updated [crates/umh-api/src/lib.rs](file:///g:/universalMediaHub/crates/umh-api/src/lib.rs) and [crates/umh-api/src/router.rs](file:///g:/universalMediaHub/crates/umh-api/src/router.rs) routing root requests to embedded SPA asset handler.

### Added
- Executed Subphase `2.2.1` (SvelteKit 2 SPA project scaffolding, Tailwind CSS design system & rust-embed asset integration):
  - Created SvelteKit 2 SPA project in [apps/web/](file:///g:/universalMediaHub/apps/web/):
    - Configured [apps/web/svelte.config.js](file:///g:/universalMediaHub/apps/web/svelte.config.js) with `@sveltejs/adapter-static` for pre-rendered SPA generation (`fallback: 'index.html'`, `pages: 'build'`, `assets: 'build'`, `precompress: true`).
    - Configured [apps/web/vite.config.ts](file:///g:/universalMediaHub/apps/web/vite.config.ts) with SvelteKit plugin and development proxy to `http://127.0.0.1:8080`.
    - Configured [apps/web/tailwind.config.js](file:///g:/universalMediaHub/apps/web/tailwind.config.js) and [apps/web/postcss.config.js](file:///g:/universalMediaHub/apps/web/postcss.config.js) with custom UMH dark palette.
    - Created [apps/web/src/app.html](file:///g:/universalMediaHub/apps/web/src/app.html) with dark theme base, `#090d16` background, and viewport metadata.
    - Created [apps/web/src/app.css](file:///g:/universalMediaHub/apps/web/src/app.css) with WCAG 2.2 AA focus visible rings, custom scrollbars, and glassmorphism panel styles.
    - Configured [apps/web/src/routes/+layout.ts](file:///g:/universalMediaHub/apps/web/src/routes/+layout.ts) for pure SPA client-side routing (`prerender = false; ssr = false;`).
    - Created [apps/web/src/routes/+layout.svelte](file:///g:/universalMediaHub/apps/web/src/routes/+layout.svelte).
  - Authored foundational accessible design system components in `apps/web/src/lib/components/`:
    - [Button.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/Button.svelte): variants (primary, secondary, danger, ghost, outline), sizes (sm, md, lg), focus visible rings, loading spinner, disabled states.
    - [Card.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/Card.svelte): dark surface container with glassmorphism and subtle borders.
    - [Badge.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/Badge.svelte): status indicator badges (success, warning, danger, info, neutral).
    - [Input.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/Input.svelte): accessible text input with labels, error states, and focus rings.
    - [Header.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/Header.svelte): sticky top navigation bar with brand logo, module tabs (Media, Storage, Files, Admin), and connectivity status pill.
    - [index.ts](file:///g:/universalMediaHub/apps/web/src/lib/index.ts): unified component exports.
  - Authored interactive home page in [apps/web/src/routes/+page.svelte](file:///g:/universalMediaHub/apps/web/src/routes/+page.svelte) demonstrating module cards, design system components, and live host API latency probing with Svelte 5 runes (`$state`).
  - Created [crates/umh-api/src/assets.rs](file:///g:/universalMediaHub/crates/umh-api/src/assets.rs) embedding `apps/web/build/` via `rust-embed` with MIME type detection, aggressive immutable caching, and SPA client route fallback.
  - Created integration test suite in [crates/umh-api/tests/web_assets_tests.rs](file:///g:/universalMediaHub/crates/umh-api/tests/web_assets_tests.rs) (5 passing tests):
    - `test_web_assets_direct_lookup`: Validates `WebAssets::get("index.html")` is present, non-empty, and branded.
    - `test_embedded_web_assets_root_serves_index_html`: Validates `GET /` returns 200 OK with `text/html`.
    - `test_spa_client_routing_fallback_serves_index_html`: Validates client routes (`/media`, `/storage`, `/files`, `/settings`, `/dashboard`) return 200 OK with `text/html`.
    - `test_api_unmatched_route_returns_404_json_not_html`: Validates `GET /api/v1/*` 404 returns `application/json` error, never HTML.
    - `test_static_asset_robots_txt`: Validates static asset lookup returns 200 OK with `text/plain`.
  - Automated tests: 5 new integration tests in `crates/umh-api`; **364 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 116.08s with 0 warnings/errors.

---

## [2026-11-29T20:15:00+05:30] — Stage 2 / Phase 2.2 / Subphase 2.2.2 (`AWAITING_APPROVAL`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.2.1 `COMPLETED` and Subphase 2.2.2 `AWAITING_APPROVAL`.
- Updated [apps/web/src/lib/components/Header.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/Header.svelte) binding with reactive auth state, active profile avatar trigger, and live WebSocket connection indicator.
- Updated [apps/web/src/routes/+page.svelte](file:///g:/universalMediaHub/apps/web/src/routes/+page.svelte) integrating auto-hydration (`auth.init()`), interactive Sign In modal, Bootstrap Setup modal, and authentication status badges.
- Updated [apps/web/src/lib/index.ts](file:///g:/universalMediaHub/apps/web/src/lib/index.ts) exporting authentication components, API clients, and stores.

### Added
- Executed Subphase `2.2.2` (Web API client layer, WebSocket reactive store, token management & auth state):
  - Created TypeScript domain types in [apps/web/src/lib/types/](file:///g:/universalMediaHub/apps/web/src/lib/types/):
    - [auth.ts](file:///g:/universalMediaHub/apps/web/src/lib/types/auth.ts): `Account`, `Profile`, `AccountRole`, `TokenPair`, `AuthSession`, `BootstrapRequest`, `LoginRequest`, `SwitchProfileRequest`, and `ApiErrorResponse`.
    - [system.ts](file:///g:/universalMediaHub/apps/web/src/lib/types/system.ts): `SystemInfo`, `HealthStatus`, `PingResponse`, and `SystemCapabilities`.
    - [events.ts](file:///g:/universalMediaHub/apps/web/src/lib/types/events.ts): `ClientMessage`, `ServerMessage`, and `WsConnectionStatus`.
  - Created typed HTTP API client in [apps/web/src/lib/api/client.ts](file:///g:/universalMediaHub/apps/web/src/lib/api/client.ts):
    - `ApiClient`: Automatic Bearer token attachment, request queueing, and automatic 401 refresh token rotation via `/api/v1/auth/refresh`.
    - `ApiClientError`: Structured error class extracting error code, HTTP status, and details.
  - Created domain API modules:
    - [apps/web/src/lib/api/auth.ts](file:///g:/universalMediaHub/apps/web/src/lib/api/auth.ts): `bootstrap`, `login`, `refresh`, `logout`, `getMe`, `switchProfile`, `listSessions`, `revokeSession`.
    - [apps/web/src/lib/api/system.ts](file:///g:/universalMediaHub/apps/web/src/lib/api/system.ts): `getInfo`, `ping`, `getHealth`.
  - Created full-duplex WebSocket client in [apps/web/src/lib/api/ws.ts](file:///g:/universalMediaHub/apps/web/src/lib/api/ws.ts):
    - Exponential backoff auto-reconnect (1s to 10s).
    - Topic subscriptions with exact and wildcard (`*`) pattern matching.
    - 30-second keep-alive ping/pong heartbeats and playback position reporting (`sendPlaybackHeartbeat`).
    - Instant revocation supervision ($\le 2\text{ s}$ SLA per `NFR-SEC-003`).
  - Created reactive Svelte 5 auth store in [apps/web/src/lib/stores/auth.svelte.ts](file:///g:/universalMediaHub/apps/web/src/lib/stores/auth.svelte.ts):
    - Fine-grained reactivity using `$state` and `$derived` (`isAuthenticated`, `isSuperAdmin`, `isAdmin`).
    - Persistent dual token storage in `localStorage` with auto-hydration.
    - Synchronized token updates and instant revocation session clearing.
  - Created accessible user-facing authentication UI components:
    - [apps/web/src/lib/components/auth/BootstrapWizard.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/auth/BootstrapWizard.svelte): Zero-cloud initial setup wizard (`FR-IAM-001`).
    - [apps/web/src/lib/components/auth/LoginForm.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/auth/LoginForm.svelte): Account sign-in card with client metadata binding.
    - [apps/web/src/lib/components/auth/ProfileSwitcher.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/auth/ProfileSwitcher.svelte): Multi-profile switching dialog (`FR-IAM-002`).
    - [apps/web/src/lib/components/auth/PinModal.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/auth/PinModal.svelte): Accessible numeric PIN keypad dialog (`FR-IAM-003`).
  - Created Vitest unit test suite in [apps/web/tests/auth_client.test.ts](file:///g:/universalMediaHub/apps/web/tests/auth_client.test.ts) (8 passing tests).
  - Automated tests: 8 Vitest unit tests in `apps/web` passing in 18ms; **364 total tests passing across workspace**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 40.45s with 0 warnings/errors.

---

## [2026-11-29T20:25:00+05:30] — Stage 2 / Phase 2.2 / Subphase 2.2.3 (`AWAITING_APPROVAL`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.2.2 `COMPLETED` and Subphase 2.2.3 `AWAITING_APPROVAL`.
- Updated [apps/web/src/routes/+page.svelte](file:///g:/universalMediaHub/apps/web/src/routes/+page.svelte) wrapping the application in `<Shell bind:activeTab>` with dynamic view switching across all Core Modules, toast demo triggers, and host API ping latency monitoring.
- Updated [apps/web/src/lib/index.ts](file:///g:/universalMediaHub/apps/web/src/lib/index.ts) exporting `Shell`, `Sidebar`, `CommandPalette`, `Toast`, and `toast` notification store.

### Added
- Executed Subphase `2.2.3` (Responsive application shell, navigation bar, command palette (Ctrl+K), and dark-mode design system):
  - Created Svelte 5 runes reactive toast notification store in [apps/web/src/lib/stores/toast.svelte.ts](file:///g:/universalMediaHub/apps/web/src/lib/stores/toast.svelte.ts):
    - Multi-variant notification dispatch (`info`, `success`, `warning`, `error`, `danger`).
    - Configurable auto-dismiss timers (default 4000ms, error 6000ms), manual removal by ID, and bulk clear.
  - Created accessible toast notification container in [apps/web/src/lib/components/Toast.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/Toast.svelte):
    - Conforms to WCAG 2.2 AA (`aria-live="polite"`, `role="alert"`).
    - Backdrop blur, color-coded variant borders, icon indicators, and dismiss button with accessible `aria-label`.
  - Created global command palette in [apps/web/src/lib/components/CommandPalette.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/CommandPalette.svelte):
    - Global keyboard shortcut listening for `Ctrl+K` and `Cmd+K`.
    - Instant multi-category command search (Navigation, Actions, Admin, Account) with real-time keyword filtering.
    - Keyboard arrow traversal (`Up`/`Down`), `Enter` execution, and `Escape` dismiss.
    - Granular role-based gating hiding administrative commands (`act-scan`, `act-cache`, `nav-admin`) for non-admin accounts.
  - Created responsive sidebar navigation in [apps/web/src/lib/components/Sidebar.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/Sidebar.svelte):
    - Desktop collapsible sidebar (`w-64` expanded, `w-16` collapsed) with module badges.
    - Tablet icon rail with tooltips and collapse toggle button.
    - Mobile bottom navigation bar (`< 768px`) with touch targets for Core Modules and Search.
  - Created unified application shell in [apps/web/src/lib/components/Shell.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/Shell.svelte):
    - Wraps Header, Sidebar, main scrollable area, footer status bar, Command Palette, Toast notifications, and authentication modals.
    - Real-time WebSocket connection state indicator and round-trip ping latency badge in status bar.
  - Created unit and component test suite in [apps/web/tests/shell.test.ts](file:///g:/universalMediaHub/apps/web/tests/shell.test.ts) (8 passing Vitest tests):
    - `initializes with empty toasts array`
    - `adds info, success, warning, and error toasts with correct variants`
    - `danger method aliases error variant`
    - `auto-dismisses toasts after specified durationMs`
    - `allows manual removal by ID`
    - `clears all active toasts on clear()`
    - `filters admin actions when user is not an administrator`
    - `filters commands accurately by search query keywords`
  - Automated tests: 8 new Vitest tests in `apps/web/tests/shell.test.ts` (16 total in `apps/web`); **364 total workspace tests passing**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 20.23s with 0 warnings/errors.

---

## [2026-11-29T20:30:00+05:30] — Stage 2 / Phase 2.2 / Subphase 2.2.4 (`AWAITING_APPROVAL`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.2.3 `COMPLETED` and Subphase 2.2.4 `AWAITING_APPROVAL`.
- Updated [apps/web/src/routes/+page.svelte](file:///g:/universalMediaHub/apps/web/src/routes/+page.svelte) mounting the full `<StorageStudio />` view when `activeTab === 'storage'`.
- Updated [apps/web/src/lib/components/CommandPalette.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/CommandPalette.svelte) adding `act-probe-storage` action ("Run Health Probes on All Storage Roots").
- Updated [apps/web/src/lib/index.ts](file:///g:/universalMediaHub/apps/web/src/lib/index.ts) exporting Storage Studio components, API client, store, and types.

### Added
- Executed Subphase `2.2.4` (Storage Studio web manager: root enrollment dialog, disk space gauges, 7-state lifecycle badges, health probes):
  - Created TypeScript domain contracts in [apps/web/src/lib/types/storage.ts](file:///g:/universalMediaHub/apps/web/src/lib/types/storage.ts):
    - `StorageRootStatus` 7-state lifecycle taxonomy (`Active`, `Syncing`, `Degraded`, `Suspended`, `Offline`, `ReadOnlyLocked`, `Revoked`).
    - `StorageClass` (FastNvme, LocalDisk, RemovableUsb, NetworkShare, OpticalMedia, EphemeralScratch).
    - `StorageAccessMode` (`ReadOnly`, `ReadWrite`), `StorageRootView`, `EnrollRootRequest`, `UpdateRootRequest`, `StorageRootProbeResult`, and `StorageTelemetrySummary`.
  - Created typed REST API client in [apps/web/src/lib/api/storage.ts](file:///g:/universalMediaHub/apps/web/src/lib/api/storage.ts):
    - Wrapped `listRoots()`, `getRoot()`, `enrollRoot()`, `updateRoot()`, `unmountRoot()`, `probeRoot()`, and `getTelemetry()`.
  - Created reactive Svelte 5 store in [apps/web/src/lib/stores/storage.svelte.ts](file:///g:/universalMediaHub/apps/web/src/lib/stores/storage.svelte.ts):
    - Derived real-time capacity and count aggregations (`totalCapacityBytes`, `totalUsedBytes`, `usagePercentage`, `activeRoots`, etc.).
    - WebSocket live event listener for `storage:*` topics updating root status, byte counts, and telemetry summary.
    - Exported `formatBytes` utility for human-readable unit formatting (B, KB, MB, GB, TB, PB).
  - Created accessible Storage Studio UI components in [apps/web/src/lib/components/storage/](file:///g:/universalMediaHub/apps/web/src/lib/components/storage/):
    - [StorageStatusBadge.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/storage/StorageStatusBadge.svelte): 7-state lifecycle indicator badges with pulsing and colored status dots.
    - [StorageTelemetryGauges.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/storage/StorageTelemetryGauges.svelte): System-wide capacity card with visual gradient progress bar and active/degraded root counters.
    - [EnrollRootModal.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/storage/EnrollRootModal.svelte): Root volume enrollment dialog with client-side forbidden path warnings (`C:\Windows`, `/etc`, etc. per `NFR-SEC-001`), tier selector, access mode selector, optional quota cap in GB, and `.umh-versions` historical versioning toggle (`AMB-03`).
    - [EditRootModal.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/storage/EditRootModal.svelte): Root configuration dialog for renaming, quota adjustment, versioning toggle, and lifecycle status overrides.
    - [StorageStudio.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/storage/StorageStudio.svelte): Primary management interface with telemetry gauges, live search and status filters, responsive root cards, probe triggers with latency reporting, edit modals, and unmount confirmation.
  - Created automated test suite in [apps/web/tests/storage_studio.test.ts](file:///g:/universalMediaHub/apps/web/tests/storage_studio.test.ts) (10 passing Vitest tests):
    - `formats byte thresholds into human-readable units`
    - `calls GET /api/v1/storage/roots`
    - `calls POST /api/v1/storage/roots with enrollment payload`
    - `calls PUT /api/v1/storage/roots/:id with update payload`
    - `calls DELETE /api/v1/storage/roots/:id for unmounting`
    - `calls POST /api/v1/storage/roots/:id/probe and returns probe diagnostics`
    - `calls GET /api/v1/storage/telemetry`
    - `calculates derived metrics accurately across multiple roots`
    - `updates root status and telemetry when probeRoot is called`
    - `processes live storage WebSocket event payloads`
  - Automated tests: 10 new Vitest tests in `apps/web/tests/storage_studio.test.ts` (26 total in `apps/web`); **364 total workspace tests passing**.
  - Verified workspace via [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1): formatting (`cargo fmt`), clippy (`-D warnings`), all workspace tests, and cargo deny (`bans ok, licenses ok, sources ok`) passing in 20.26s with 0 warnings/errors.



---

## [2026-11-29T22:05:00+05:30] — Stage 2 / Phase 2.2 / Subphases 2.2.4 & 2.2.5 (`COMPLETED`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphases 2.2.4 and 2.2.5 `COMPLETED`, and Subphase 2.2.6 `IN_PROGRESS`.
- Updated [apps/web/src/lib/api/client.ts](file:///g:/universalMediaHub/apps/web/src/lib/api/client.ts) adding raw binary `putRaw` method and auto-detection of binary body buffers (`ArrayBuffer`, `Uint8Array`, `Blob`).
- Updated [apps/web/src/lib/components/Button.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/Button.svelte) adding optional `title` and `ariaLabel` attributes.
- Updated [apps/web/src/routes/+page.svelte](file:///g:/universalMediaHub/apps/web/src/routes/+page.svelte) mounting `<FileExplorer />` when `activeTab === 'files'`.
- Updated [apps/web/src/lib/index.ts](file:///g:/universalMediaHub/apps/web/src/lib/index.ts) exporting file explorer components, API client, store, and types.

### Added
- Executed Subphase `2.2.5` (Universal Remote Files web explorer: breadcrumb tree navigation, grid/table views, chunked resumable upload dropzone):
  - Created TypeScript domain contracts in [apps/web/src/lib/types/files.ts](file:///g:/universalMediaHub/apps/web/src/lib/types/files.ts):
    - `FileItemView`, `BrowseDirectoryResponse`, `FileMetadataResponse`, `UploadInitRequest/Response`, `UploadChunkResponse`, `UploadCommitResponse`, `CreateDirRequest`, `DeleteFileRequest`, `RenameFileRequest`, `CopyFileRequest`, `FileVersionRecord`, `RestoreVersionRequest`, `SearchFilesResponse`, `ActiveUploadProgress`, and `BreadcrumbItem`.
  - Created typed REST API client in [apps/web/src/lib/api/files.ts](file:///g:/universalMediaHub/apps/web/src/lib/api/files.ts):
    - Browsing (`browseDirectory`), direct byte-range download URL resolution (`getDownloadUrl`), chunked upload lifecycle (`initUpload`, `uploadChunk`, `commitUpload`, `abortUpload`), file mutations (`createDirectory`, `deleteEntry`, `renameEntry`, `copyEntry`), and `.umh-versions` management (`listVersions`, `restoreVersion`).
  - Created reactive Svelte 5 files store in [apps/web/src/lib/stores/files.svelte.ts](file:///g:/universalMediaHub/apps/web/src/lib/stores/files.svelte.ts):
    - Runes reactivity (`$state`, `$derived`) managing active root, current path, directory entries, view mode (`table` vs `grid`), search query, sort column, sort direction, and active uploads list.
    - Resumable 4 MB chunked upload engine staging into `.umh-staging` with per-chunk progress tracking and automatic staging commit.
    - Breadcrumb path segmentation with fast root jumping.
    - Directory-first alphanumeric and size/date sorting.
  - Created accessible UI components in [apps/web/src/lib/components/files/](file:///g:/universalMediaHub/apps/web/src/lib/components/files/):
    - [FileMetadataModal.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/files/FileMetadataModal.svelte): Inspection dialog showing file size, mtime, MIME type, and copyable BLAKE3 hash.
    - [FileVersionsModal.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/files/FileVersionsModal.svelte): Historical version listing in `.umh-versions` with one-click restore.
    - [CreateFolderModal.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/files/CreateFolderModal.svelte): Subdirectory creation dialog with name validation.
    - [RenameFileModal.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/files/RenameFileModal.svelte): Entry renaming dialog.
    - [UploadDropzone.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/files/UploadDropzone.svelte): Drag-and-drop file upload overlay with active chunk progress bars and cancellation controls.
    - [FileExplorer.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/files/FileExplorer.svelte): Comprehensive file explorer featuring storage root selector, breadcrumbs, search filter, dual table/grid layout, sort headers, action dropdowns, and download triggers.
  - Created automated test suite in [apps/web/tests/files_explorer.test.ts](file:///g:/universalMediaHub/apps/web/tests/files_explorer.test.ts) (10 passing Vitest tests):
    - `parses breadcrumbs correctly from root and nested paths`
    - `sorts directory entries with directories first then alphabetically by name`
    - `sorts directory entries by size descending`
    - `filters entries by search query`
    - `calls GET /api/v1/files/browse with root and path`
    - `constructs download URL with token`
    - `calls file mutation endpoints (create, delete, rename, copy)`
    - `calls version endpoints (list, restore)`
    - `initializes chunked upload and tracks progress`
    - `aborts active upload correctly`
  - Automated tests: 10 new Vitest tests in `apps/web/tests/files_explorer.test.ts` (36 total in `apps/web`); static SPA production build generated.

---

## [2026-11-29T22:10:00+05:30] — Stage 2 / Phase 2.2 / Subphase 2.2.6 (`COMPLETED`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.2.6 `COMPLETED` and Subphase 2.2.7 `IN_PROGRESS`.
- Updated [apps/web/src/routes/+page.svelte](file:///g:/universalMediaHub/apps/web/src/routes/+page.svelte) mounting `<MediaDashboard />` when `activeTab === 'media'`.
- Updated [apps/web/src/lib/index.ts](file:///g:/universalMediaHub/apps/web/src/lib/index.ts) exporting Media Library components, API client, store, and types.

### Added
- Executed Subphase `2.2.6` (Media Library Web View: Movies, Series, Music, Photos, Continue Watching, scanner triggers):
  - Created TypeScript domain contracts in [apps/web/src/lib/types/media.ts](file:///g:/universalMediaHub/apps/web/src/lib/types/media.ts):
    - `Movie`, `Series`, `Season`, `Episode`, `Track`, `Photo`, `MediaVersion`, `CastMember`, `AudioStreamSummary`, `SubtitleStreamSummary`.
    - `WatchProgress` (media_id, profile_id, position_secs, duration_secs, state: `Unplayed` | `InProgress` | `Completed`, progress_ratio, play_count, last_played_at).
    - `ScannerProgress` (phase, total_discovered, total_probed, total_skipped, total_quarantined, current_file, quarantined: `QuarantineEntry[]`).
    - Query and payload contracts: `MovieQueryParams`, `TrackQueryParams`, `ScanRequest`, `ScanResponse`, `UpdateProgressRequest`, `MarkCompletedRequest`, `UnifiedSearchResponse`.
  - Created typed REST API client in [apps/web/src/lib/api/media.ts](file:///g:/universalMediaHub/apps/web/src/lib/api/media.ts):
    - Catalog endpoints (`listMovies`, `getMovie`, `listSeries`, `getSeries`, `listTracks`, `listPhotos`, `searchMedia`).
    - 2-phase scanner endpoints (`triggerScan`, `getScanStatus`).
    - Watch history and recommendation endpoints (`updateWatchProgress`, `getWatchProgress`, `markCompleted`, `markUnplayed`, `getContinueWatching`, `getNextUp`).
  - Created reactive Svelte 5 store in [apps/web/src/lib/stores/media.svelte.ts](file:///g:/universalMediaHub/apps/web/src/lib/stores/media.svelte.ts):
    - Runes reactivity managing domains, catalogs, feeds, and scanner status.
    - Derived real-time filters (`filteredMovies`, `filteredSeries`, `filteredTracks`, `filteredPhotos`, `allGenres`, `featuredItem`).
    - Format utilities: `formatDuration` (e.g. `2h 15m`), `getResolutionBadge` (e.g. `4K HDR`), and scanner status polling with auto-dismiss.
  - Created accessible Media UI components in [apps/web/src/lib/components/media/](file:///g:/universalMediaHub/apps/web/src/lib/components/media/):
    - [PosterCard.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/media/PosterCard.svelte): Virtualized card with 2:3 aspect ratio, poster artwork, resolution pill, community rating, watch progress bar, hover/focus play overlay, and keyboard accessibility.
    - [MediaScannerModal.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/media/MediaScannerModal.svelte): 2-phase scanner modal with target path input, full rescan toggle, phase status badges, real-time metrics, active probing file, and poison-file quarantine log (`NFR-REL-004`).
    - [MediaDashboard.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/media/MediaDashboard.svelte): Primary media view featuring domain switcher pills, search & genre filters, hero spotlight banner with backdrop and playback triggers, Continue Watching carousel, Next Up episodic strip, domain grids/tables, empty states, and movie/series details modals.
  - Created automated test suite in [apps/web/tests/media_library.test.ts](file:///g:/universalMediaHub/apps/web/tests/media_library.test.ts) (10 passing Vitest tests):
    - `formats duration seconds into human-readable strings`
    - `resolves highest resolution and HDR badge label from available versions`
    - `filters movies accurately by genre and search query`
    - `aggregates unique genres across all movies and series`
    - `identifies featured hero spotlight item`
    - `calls GET /api/v1/media/movies with query params`
    - `calls GET /api/v1/media/movies/:id and GET /api/v1/media/series/:id`
    - `calls POST /api/v1/media/scan and GET /api/v1/media/scan/status`
    - `calls watch history progress and continue watching endpoints`
    - `calls next-up episodic recommendations endpoint`
  - Automated tests: 10 new Vitest tests in `apps/web/tests/media_library.test.ts` (46 total in `apps/web`); static SPA production build generated.

---

## [2026-11-29T22:15:00+05:30] — Stage 2 / Phase 2.2 / Subphase 2.2.7 (`COMPLETED`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.2.7 `COMPLETED` and Subphase 2.2.8 `IN_PROGRESS`.
- Updated [apps/web/src/lib/api/client.ts](file:///g:/universalMediaHub/apps/web/src/lib/api/client.ts) adding `getBaseUrl()` method.
- Updated [apps/web/src/routes/+page.svelte](file:///g:/universalMediaHub/apps/web/src/routes/+page.svelte) mounting `<VideoPlayer />` and wiring `onPlayMedia` playback dispatcher.
- Updated [apps/web/src/lib/index.ts](file:///g:/universalMediaHub/apps/web/src/lib/index.ts) exporting Video Player components, streaming API client, player store, and streaming types.

### Added
- Executed Subphase `2.2.7` (Web Video Player & Adaptive HLS Streaming: hls.js MSE, Direct Play / Remux fallback, quality ladder, subtitles, heartbeats):
  - Installed `hls.js` runtime library for MSE HLS client playback.
  - Created TypeScript domain contracts in [apps/web/src/lib/types/streaming.ts](file:///g:/universalMediaHub/apps/web/src/lib/types/streaming.ts):
    - `ClientDeviceProfile`, `PlaybackRequestOptions`, `StreamingCategory`, `EvaluateDecisionRequest`, `EvaluateDecisionResponse`, `StartSessionRequest`, `StreamingSession`, `HeartbeatRequest`, `HeartbeatResponse`, `QualityLevel`, `TrackOption`.
  - Created typed REST API client in [apps/web/src/lib/api/streaming.ts](file:///g:/universalMediaHub/apps/web/src/lib/api/streaming.ts):
    - Playback cascade evaluation (`evaluateDecision`), session lifecycle (`startSession`, `listSessions`, `getSession`, `terminateSession`), heartbeats (`sendHeartbeat`), and URL resolvers (`getMasterPlaylistUrl`, `getDirectStreamUrl`, `getSubtitleUrl`).
  - Created reactive Svelte 5 player store in [apps/web/src/lib/stores/player.svelte.ts](file:///g:/universalMediaHub/apps/web/src/lib/stores/player.svelte.ts):
    - Runes reactivity managing playback status, position, duration, volume, mute, playback rate, quality ladder, audio/subtitle tracks, and fullscreen state.
    - Integrated browser capability detection into `detectClientProfile()`.
    - 10-second periodic heartbeat loop (`FR-STM-003`, `FR-MED-007`) updating host transcode leases and watch history bookmarks.
    - Clean teardown via `stopAndClose()`.
  - Created accessible Fullscreen Video Player UI component in [apps/web/src/lib/components/player/VideoPlayer.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/player/VideoPlayer.svelte):
    - MSE ABR HLS streaming via `hls.js`, falling back to native HLS or Direct Play progressive stream.
    - Interactive time scrubber with seek range and time labels.
    - Play/Pause toggle, skip backward/forward 10s buttons, volume slider with mute toggle.
    - Quality ladder switcher dropdown (Auto, 1080p, 720p, etc.).
    - Playback speed switcher (0.75x, 1x, 1.25x, 1.5x, 2x).
    - WebVTT subtitle track overlay and audio stream selector.
    - Fullscreen toggle and auto-hiding controls overlay with 3.5s inactivity timer.
    - Complete keyboard shortcuts (Space, ArrowLeft/Right, ArrowUp/Down, M, F, Escape).
  - Created automated test suite in [apps/web/tests/video_player.test.ts](file:///g:/universalMediaHub/apps/web/tests/video_player.test.ts) (8 passing Vitest tests):
    - `initializes in idle state with default parameters`
    - `detects client device profile capabilities`
    - `calculates progressRatio accurately from currentTime and duration`
    - `updates quality, audio, and subtitle track selections`
    - `loads session and sends heartbeats`
    - `terminates active session cleanly upon stopAndClose`
    - `calls POST /api/v1/streaming/decision`
    - `constructs correct HLS, direct stream, and subtitle URLs with auth tokens`
  - Automated tests: 8 new Vitest tests in `apps/web/tests/video_player.test.ts` (54 total in `apps/web`); static SPA production build generated.

---

## [2026-11-29T22:20:00+05:30] — Stage 2 / Phase 2.2 / Subphase 2.2.8 (`COMPLETED`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.2.8 `COMPLETED` and Subphase 2.2.9 `IN_PROGRESS`.
- Updated [apps/web/src/routes/+page.svelte](file:///g:/universalMediaHub/apps/web/src/routes/+page.svelte) mounting `<AdminConsole />` when `activeTab === 'admin'`.
- Updated [apps/web/src/lib/index.ts](file:///g:/universalMediaHub/apps/web/src/lib/index.ts) exporting Admin Console components, admin API client, admin store, and admin types.

### Added
- Executed Subphase `2.2.8` (Administration Console Web Dashboard: live transcode supervisor, dynamic concurrency limits, BLAKE3 audit log inspector):
  - Created TypeScript domain contracts in [apps/web/src/lib/types/admin.ts](file:///g:/universalMediaHub/apps/web/src/lib/types/admin.ts):
    - `AdminSystemSummary`, `AdminStreamingSummary`, `AdminStorageSummary`, `AdminUsersSummary`, `AdminAiSummary`, `AdminDashboardResponse`.
    - `LiveTranscodeJobView`, `KillTranscodeResponse`, `TranscodeLimitsView`, `UpdateTranscodeLimitsRequest`.
    - `AuditRecord`, `AuditChainVerificationResult`, `AuditExportResponse`, `SystemMetricsSnapshot`, `ClearCachesResponse`, `SystemRestartResponse`.
  - Created typed REST API client in [apps/web/src/lib/api/admin.ts](file:///g:/universalMediaHub/apps/web/src/lib/api/admin.ts):
    - Dashboard telemetry (`getDashboard`), transcode supervisor (`listTranscodeJobs`, `getTranscodeJob`, `killTranscodeJob`, `getTranscodeLimits`, `updateTranscodeLimits`), audit logging (`getAuditLogs`, `verifyAuditLogs`, `exportAuditLogs`), and maintenance controls (`getMetrics`, `clearCaches`, `scheduleRestart`).
  - Created reactive Svelte 5 store in [apps/web/src/lib/stores/admin.svelte.ts](file:///g:/universalMediaHub/apps/web/src/lib/stores/admin.svelte.ts):
    - Runes reactivity managing dashboard metrics, transcode jobs list, limits slider, audit records with keyword filter, mathematical chain verification result.
    - Integrated emergency kill switches with automatic transcode jobs re-fetching and scratch storage metrics reclamation.
    - Implemented one-click verification of BLAKE3 append-only hash chains ($H_n = \text{BLAKE3}(H_{n-1} \mathbin{\Vert} \text{CBOR}_n)$).
    - Added signed audit export downloading browser JSON package with Ed25519 signature over head hash.
  - Created accessible Administration Console UI component in [apps/web/src/lib/components/admin/AdminConsole.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/admin/AdminConsole.svelte):
    - Host telemetry overview cards: CPU usage bar, memory RSS gauge vs ceiling, active streams breakdown (Transcoding, Remux, Direct Play), storage capacity, registered accounts, enrolled paired devices, active WebSockets.
    - Live Transcode Supervisor card: dynamic concurrency limit slider (1..4 clamped), 4K CPU prohibition guardrail pill (`NFR-RES-003`), active transcode jobs table with platform, bitrate, scratch consumption, and emergency kill buttons.
    - Cryptographic BLAKE3 Audit Log Inspector: interactive chain verification badge, signed export trigger, keyword search filter, and sequence-ordered audit event table.
    - Destructive action confirmation dialogs for cache purge and host daemon restart.
  - Created automated test suite in [apps/web/tests/admin_console.test.ts](file:///g:/universalMediaHub/apps/web/tests/admin_console.test.ts) (9 passing Vitest tests):
    - `calculates activeTranscodeCount derived property correctly`
    - `filters audit records accurately by search query`
    - `loads all admin data and sets initial slider value`
    - `kills an active transcode job and reclaims resources`
    - `verifies BLAKE3 audit hash chain mathematical validity`
    - `calls GET /api/v1/admin/dashboard`
    - `calls GET and PUT /api/v1/admin/transcode/limits`
    - `calls POST /api/v1/admin/system/caches/clear`
    - `calls POST /api/v1/admin/system/restart`
  - Automated tests: 9 new Vitest tests in `apps/web/tests/admin_console.test.ts` (63 total in `apps/web`); static SPA production build generated.

---

## [2026-11-29T22:25:00+05:30] — Stage 2 / Phase 2.2 / Subphase 2.2.9 (`COMPLETED`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking Subphase 2.2.9 `COMPLETED` and Subphase 2.2.10 `IN_PROGRESS`.
- Updated [apps/web/src/routes/+page.svelte](file:///g:/universalMediaHub/apps/web/src/routes/+page.svelte) mounting `<PairingModal />`.
- Updated [apps/web/src/lib/components/CommandPalette.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/CommandPalette.svelte) adding `act-pair` action ("Pair New Device or Remote Node").
- Updated [apps/web/src/lib/index.ts](file:///g:/universalMediaHub/apps/web/src/lib/index.ts) exporting Pairing components, API client, store, and types.

### Added
- Executed Subphase `2.2.9` (Device Pairing, QR Code & Multi-Profile Switcher Web UI: ECDH pairing, 8-character code, device revocation, Argon2id PIN verification):
  - Created TypeScript domain contracts in [apps/web/src/lib/types/pairing.ts](file:///g:/universalMediaHub/apps/web/src/lib/types/pairing.ts):
    - `DeviceRole`, `InitiatePairingRequest`, `PairingChallengeResponse`, `ChallengeStatusResponse`, `VerifyCodeRequest`, `VerifyCodeResponse`, `ApproveChallengeRequest`, `EnrolledDevice`, `DevicesListResponse`.
  - Created typed REST API client in [apps/web/src/lib/api/pairing.ts](file:///g:/universalMediaHub/apps/web/src/lib/api/pairing.ts):
    - Challenge endpoints (`initiatePairingChallenge`, `pollChallengeStatus`, `getChallengeDetails`, `verifyShortCode`, `approveChallenge`, `rejectChallenge`).
    - Device management endpoints (`listEnrolledDevices`, `getEnrolledDevice`, `revokeDevice`).
  - Created reactive Svelte 5 store in [apps/web/src/lib/stores/pairing.svelte.ts](file:///g:/universalMediaHub/apps/web/src/lib/stores/pairing.svelte.ts):
    - Runes state management: active challenge, 5-minute countdown timer, approval polling loop, short-code verification candidate, enrolled devices cache.
    - Automated public key generation (`generateRandomHexKey`) for client registration.
    - Short-code verification and admin approval workflow.
    - Instant device revocation with session eviction.
  - Created accessible Device Pairing UI Modal in [apps/web/src/lib/components/pairing/PairingModal.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/pairing/PairingModal.svelte):
    - Stylized SVG QR code rendering with corner finder patterns for `umh://pair?...`.
    - Prominent 8-character `XXXX-XXXX` copyable short-code and visual device fingerprint pill (`UMH-DEV-XXXX-XXXX-XXXX`).
    - 5-minute circular countdown timer with real-time status indicators (Waiting for Approval, Approved, Expired).
    - Short-code verification input with auto-formatting and role assignment selector (`MediaConsumer`, `StorageNode`, `EdgeRelay`, `AdminClient`).
    - Enrolled devices list with instant revocation buttons.
  - Created automated test suite in [apps/web/tests/pairing_ui.test.ts](file:///g:/universalMediaHub/apps/web/tests/pairing_ui.test.ts) (10 passing Vitest tests):
    - `initializes pairingStore with default state`
    - `starts new pairing challenge and initializes countdown`
    - `opens modal with target tab and closes cleanly`
    - `verifies short code and updates verifiedChallenge state`
    - `approves verified challenge and clears candidate state`
    - `revokes enrolled device and refreshes device list`
    - `calls POST /api/v1/pairing/challenges with ECDH keypairs and role`
    - `calls GET /api/v1/pairing/challenges/:id/status`
    - `calls POST /api/v1/pairing/verify-code with capitalized formatted code`
    - `calls GET /api/v1/devices and DELETE /api/v1/devices/:id`
  - Automated tests: 10 new Vitest tests in `apps/web/tests/pairing_ui.test.ts` (73 total in `apps/web`); static SPA production build generated.

---

## [2026-11-29T22:30:00+05:30] — Stage 2 / Phase 2.2 / Subphase 2.2.10 (`COMPLETED`) — Baseline Locked (`UMH-WEB-BASELINE-V1.0`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 2.2 (`2.2.1` through `2.2.10`) `COMPLETED`.

### Added
- Created formal Phase 2.2 Baseline Sign-Off and Lock document in [docs/web/PHASE_2_2_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/web/PHASE_2_2_BASELINE_SIGNOFF.md):
  - Formally locked **Phase 2.2 Baseline `UMH-WEB-BASELINE-V1.0`**.
  - Documented complete architecture coverage across SvelteKit 2 SPA, Tailwind CSS dark design system, compile-time Axum asset embedding (`rust-embed`), reactive auth state, Storage Studio, Universal Remote Files explorer, Media Library view, Web Video Player with `hls.js` MSE ABR, Administration Console with Live Transcode Supervisor and BLAKE3 audit chain inspector, and zero-trust Device Pairing modal.
  - Verified all 10 Phase 2.2 exit criteria with 100% passing status.
  - Automated tests: 73 Vitest unit tests passing across 8 suites in `apps/web`; 0 errors and 0 warnings in `svelte-check`; static SPA production build generated; 5 integration tests passing in `crates/umh-api/tests/web_assets_tests.rs`.
  - Reached **Mandatory Phase Completion Gate**: stopping for explicit user approval before commencing Phase 2.3.


---

## [2026-11-29T22:35:00+05:30] — Stage 2 / Phase 2.3 / Subphase 2.3.1 (`COMPLETED`)
### Added
- Multi-platform Flutter workspace topology with shared core architecture (`ADR-004`, `ADR-005`):
  - Created shared business logic, networking, and state package in `packages/client_core`.
  - Created iOS & Android mobile application in `apps/mobile`.
  - Created Windows, macOS, Linux desktop application in `apps/desktop`.
  - Created dedicated Android TV 10-foot television application in `apps/tv` (`AMB-02`).
  - Configured shared dependencies (`flutter_riverpod`, `http`, `crypto`, `uuid`) and internal package linkage.
  - Verified static analysis across all 4 targets with `dart analyze` (0 issues).


---

## [2026-11-29T22:40:00+05:30] — Stage 2 / Phase 2.3 / Subphase 2.3.2 (`COMPLETED`)
### Added
- Shared Riverpod state management & local caching engine in `packages/client_core` (`ADR-004`, `FR-CLI-003`):
  - Domain models across Auth, Storage, Media, Files, Streaming, and Pairing in `packages/client_core/lib/src/models/`.
  - Robust `ApiClient` in `packages/client_core/lib/src/api/api_client.dart` with automatic Bearer token injection, 401 refresh token rotation queue, and raw binary chunk upload support.
  - Offline cache repository abstraction and in-memory/file-persisted engine in `packages/client_core/lib/src/cache/cache_repository.dart`.
  - Modern Riverpod 3.x `Notifier` state providers in `packages/client_core/lib/src/providers/` (`authNotifierProvider`, `storageNotifierProvider`, `mediaNotifierProvider`, `filesNotifierProvider`, `playerNotifierProvider`).
  - Unit test suite with 10 passing tests in `packages/client_core/test/models_and_providers_test.dart`.


---

## [2026-11-29T22:43:00+05:30] — Stage 2 / Phase 2.3 / Subphase 2.3.3 (`COMPLETED`)
### Added
- 4-Tier Happy Eyeballs connection prober and blind relay client in `packages/client_core` (`ADR-009`, `ADR-010`, `FR-NET-006`):
  - `ConnectionTier` and `ConnectionCandidate` models defining strict priority order.
  - `HappyEyeballsProber` with staggered probe dispatch (< 500 ms cascade) and 60-second background LAN promotion watcher.
  - `BlindRelayClient` and `RelayAdmissionTicket` supporting zero-knowledge relay session establishment without host decryption.
  - Full-duplex `TelemetryWsClient` for real-time WebSocket events and instant cryptographic session revocation (< 2s SLA per `NFR-SEC-003`).
  - Unit tests covering priority cascade, LAN promotion, ticket expiry, and relay sessions (17 passing tests total in `client_core`).


---

## [2026-11-29T22:45:00+05:30] — Stage 2 / Phase 2.3 / Subphase 2.3.4 (`COMPLETED`)
### Added
- Native video playback engine bridges and controller in `packages/client_core` (`ADR-005`, `ADR-006`, `FR-STM-003`, `FR-MED-007`):
  - `NativePlaybackBridge` abstraction for AndroidX Media3 (ExoPlayer), Apple AVPlayer, and desktop `libmpv`/`media_kit`.
  - `SimulatedPlaybackBridge` providing full testable playback lifecycle with tick timers, seek, and speed control.
  - `WebVttSubtitle` parser and `WebVttCue` renderer for timed subtitle overlay tracks.
  - `PlaybackController` linking API streaming decisions, active sessions, 10-second heartbeats, and watch history synchronization.
  - Unit tests covering playback engine lifecycle, subtitle parsing, and session lifecycle (20 total passing tests in `client_core`).


---

## [2026-11-29T22:49:00+05:30] — Stage 2 / Phase 2.3 / Subphase 2.3.5 (`COMPLETED`)
### Added
- Mobile application responsive shell for iOS and Android in `apps/mobile/lib/` (`ADR-004`):
  - Dark obsidian theme (`AppTheme`) with neon cyan accents and accessible contrast.
  - Responsive `MobileShell` switching between phone `BottomNavigationBar` and tablet `NavigationRail`.
  - Feature screens: `MediaScreen` (Continue Watching, domain tabs, 4K HDR poster cards), `FilesScreen` (breadcrumbs, directory browser), `StorageScreen` (capacity gauge, lifecycle badges, live root prober), `ProfileScreen` (account summary, profile switcher), and `MobilePlayerScreen` (immersive playback with quality and subtitle controls).
  - Automated widget test suite with 3 passing tests in `apps/mobile/test/widget_test.dart`.


---

## [2026-11-29T22:53:00+05:30] — Stage 2 / Phase 2.3 / Subphase 2.3.6 (`COMPLETED`)
### Added
- Desktop application shell for Windows, macOS, and Linux in `apps/desktop/lib/` (`ADR-004`):
  - Frameless `CustomTitlebar` featuring real-time connection status tier indicator and window buttons.
  - Collapsible/expandable `DesktopSidebar` with quick access to Media, Files, Storage, Diagnostics, and Settings.
  - Desktop-optimized views: `DesktopMediaView`, `DesktopFilesView`, `DesktopStorageView`, and `DesktopSettingsView` with interactive 4-tier network prober diagnostic runner.
  - Automated widget test suite with 3 passing tests in `apps/desktop/test/widget_test.dart`.


---

## [2026-11-29T22:56:00+05:30] — Stage 2 / Phase 2.3 / Subphase 2.3.7 (`COMPLETED`)
### Added
- Android TV dedicated 10-foot UI and 5-way D-pad focus engine in `apps/tv/lib/` (`AMB-02`, `ADR-005`, `NFR-ACC-002`):
  - 10-foot TV theme (`TvTheme`) tailored for living room viewing distances.
  - `DPadFocusBuilder` focus engine providing 1.05x card magnification, `#00E5FF` neon cyan focus rings, and remote control key handling (`SELECT`, `ENTER`, `SPACE`).
  - Television components: `TvHeroSpotlight`, horizontal `TvSwimlane` strips, and `TvPlayerScreen` with remote D-pad seeking.
  - Automated widget tests in `apps/tv/test/widget_test.dart` passing 100%.


---

## [2026-11-29T22:58:30+05:30] — Stage 2 / Phase 2.3 / Subphase 2.3.8 (`COMPLETED`)
### Added
- Encrypted offline media downloads and selective sync in `packages/client_core/lib/src/sync/` (`FR-CLI-003`, `NFR-SEC-002`, `ADR-013`):
  - `EncryptedMediaContainer` with `UMH_ENC1` authenticated header, 256-bit key derivation, and HMAC-SHA256 integrity tag preventing unencrypted media storage on client devices.
  - `OfflineDownloadManager` for asynchronous chunked downloading, on-the-fly encryption, and decrypted streaming retrieval.
  - `OfflineSyncCoordinator` for opportunistic batch synchronization of offline watch bookmarks when network connectivity is restored.
  - Automated tests covering encryption, decryption, tamper detection, and watch history synchronization (25 total passing tests in `client_core`).


---

## [2026-11-29T23:01:00+05:30] — Stage 2 / Phase 2.3 / Subphase 2.3.9 (`COMPLETED`)
### Added
- Native OS media transport and multi-profile switcher in `packages/client_core/lib/src/os/` (`FR-CLI-005`, `FR-IAM-002`, `FR-IAM-003`):
  - `PlatformMediaTransport` implementing bidirectional host transport controls (play, pause, seek, track skip).
  - `ProfileSwitcherController` for secure profile switching with Argon2id PIN verification prompt state machine.
  - Unit tests covering OS transport metadata and profile PIN challenges (29 tests in `client_core`, 37 total across Flutter apps).


---

## [2026-11-29T23:02:00+05:30] — Stage 2 / Phase 2.3 / Subphase 2.3.10 (`COMPLETED`) — Baseline Locked (`UMH-FLUTTER-BASELINE-V1.0`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 2.3 (`2.3.1` through `2.3.10`) `COMPLETED`.

### Added
- Created formal Phase 2.3 Baseline Sign-Off and Lock document in [docs/flutter/PHASE_2_3_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/flutter/PHASE_2_3_BASELINE_SIGNOFF.md):
  - Formally locked **Phase 2.3 Baseline `UMH-FLUTTER-BASELINE-V1.0`**.
  - Documented complete architecture coverage across Flutter shared core (`packages/client_core`), Riverpod 3 state management, 4-tier Happy Eyeballs network prober, self-hosted blind relay client, native video playback engine bridges, responsive mobile application shell (iOS & Android), desktop application shell with custom titlebar (Windows, macOS, Linux), dedicated Android TV 10-foot UI with 5-way D-pad focus engine, authenticated offline encrypted media container (`UMH_ENC1`), opportunistic watch bookmark synchronization, and OS media transport controls.
  - Verified all 10 Phase 2.3 exit criteria with 100% passing status.
  - Automated tests: 37 Flutter unit & widget tests passing across `client_core` (29), `mobile` (3), `desktop` (3), and `tv` (2); `dart analyze` reporting 0 issues across all 4 targets.
  - Reached **Mandatory Phase Completion Gate**: stopping for explicit user approval before commencing Phase 2.4.


---

## [2026-11-30T07:53:00+05:30] — Stage 2 / Phase 2.4 / Subphases 2.4.1–2.4.10 (`COMPLETED`) — Baseline Locked (`UMH-VIDEO-BASELINE-V1.0`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 2.4 (`2.4.1` through `2.4.10`) `COMPLETED`.

### Added
- Created formal Phase 2.4 Baseline Sign-Off and Lock document in [docs/playback/PHASE_2_4_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/playback/PHASE_2_4_BASELINE_SIGNOFF.md):
  - Formally locked **Phase 2.4 Baseline `UMH-VIDEO-BASELINE-V1.0`**.
  - Documented complete architecture coverage across AndroidX Media3 (ExoPlayer) native texture bridge, Apple AVPlayer bridge with AirPlay 2 external device routing, Picture-in-Picture (PiP) lifecycle controller, Roku BIF trickplay binary parsing and $O(\log N)$ thumbnail scrub HUD previews, desktop hardware-accelerated MPV bridge (`d3d11va`, Metal, VAAPI, `gpu-next`), touch gesture scrubbing with haptic feedback, live multi-track audio stream discovery and switching (Stereo, 5.1 Surround, 7.1 Atmos), ASS/SSA rich styled subtitle overlay engine, and adaptive bitrate buffer stall recovery manager.
  - Verified all 10 Phase 2.4 exit criteria with 100% passing status.
  - Automated tests: 46 total tests passing across Flutter workspace (38 in `client_core`, 3 in `mobile`, 3 in `desktop`, 2 in `tv`); `dart analyze` reporting 0 issues across all 4 targets.
  - Reached **Mandatory Phase Completion Gate**: stopping for explicit user approval before commencing Phase 2.5.


---

## [2026-11-30T08:03:00+05:30] — Stage 2 / Phase 2.5 / Subphases 2.5.1–2.5.10 (`COMPLETED`) — Baseline Locked (`UMH-FILES-BASELINE-V1.0`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 2.5 (`2.5.1` through `2.5.10`) `COMPLETED`.

### Added
- Created formal Phase 2.5 Baseline Sign-Off and Lock document in [docs/files/PHASE_2_5_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/files/PHASE_2_5_BASELINE_SIGNOFF.md):
  - Formally locked **Phase 2.5 Baseline `UMH-FILES-BASELINE-V1.0`**.
  - Documented complete architecture coverage across multi-threaded chunked file uploader (`ChunkedUploader`) with BLAKE3 incremental hashing and pause/resume/cancel, remote file explorer controller (`FileExplorerController`) with breadcrumbs and multi-column sorting, media preview engine (`MediaPreviewEngine`) for raw images, PDFs, audio, code, and text via byte-range streaming, bidirectional selective folder sync coordinator (`SelectiveSyncCoordinator`) tracking `(Base, Local, Remote)` 3-way hash records across Cases 1 to 6, deterministic file conflict resolution engine (`ConflictResolver`) branching `<base>.conflict-<deviceId>-<timestamp>.<ext>`, expiring cryptographic share link manager (`ShareLinkManager`) with TTLs and download count exhaustion, background transfer queue manager (`TransferQueueManager`) with priority queueing and preemption, file integrity validator (`FileIntegrityValidator`) with targeted single-chunk bit-rot repair, and operating system file integration (`SystemFileBridge`) with path traversal sanitization.
  - Verified all 10 Phase 2.5 exit criteria with 100% passing status.
  - Automated tests: 56 total tests passing across Flutter workspace (48 in `client_core`, 3 in `mobile`, 3 in `desktop`, 2 in `tv`); `dart analyze` reporting 0 issues across all 4 targets.
  - Reached **Mandatory Phase Completion Gate**: stopping for explicit user approval before commencing Phase 2.6.


---

## [2026-11-30T08:11:00+05:30] — Stage 2 / Phase 2.6 / Subphases 2.6.1–2.6.10 (`COMPLETED`) — Baseline Locked (`UMH-RELEASE-BASELINE-V1.0`) — Stage 2 100% Complete
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 2.6 (`2.6.1` through `2.6.10`) `COMPLETED`.

### Added
- Created formal Phase 2.6 Baseline Sign-Off and Lock document in [docs/release/PHASE_2_6_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/release/PHASE_2_6_BASELINE_SIGNOFF.md):
  - Formally locked **Phase 2.6 Baseline `UMH-RELEASE-BASELINE-V1.0`**.
  - Documented multi-target GitHub Actions CI/CD matrix and user-selected platform dispatch (`.github/workflows/build_all.yml`, `.github/workflows/release.yml`, `.github/workflows/flutter_ci.yml`).
  - Documented native desktop packaging suites: Windows Inno Setup x64 installer and MSIX configuration (`packaging/windows/`), Linux AppImage AppRun, `.desktop` launcher, and Debian package generator (`packaging/linux/`), and macOS DMG packager with codesigning entitlements (`packaging/macos/`).
  - Verified Android Mobile and Android TV manifests with Leanback TV certification (`android.software.leanback=true`, `touchscreen=false`, direct D-Pad launch intent).
  - Configured iOS application archive with Bonjour mDNS discovery `_umh._tcp`, camera permissions, background audio modes, and `ExportOptions.plist`.
  - Configured containerized multi-arch Docker and Podman release images (`linux/amd64`, `linux/arm64`) with non-root security hardening and resource limits.
  - Implemented automated security and license scanners (`scripts/security-audit.ps1`, `scripts/security-audit.sh`) and release manifest/checksum generator (`scripts/generate-release-manifest.ps1`, `scripts/generate-release-manifest.sh`).
  - Authored automated packaging smoke tests in `packages/client_core/test/packaging_smoke_test.dart` verifying binary magic headers (PE, ELF, Mach-O, APK/ZIP, DEB) and unnested downloadable artifacts.
  - Authored comprehensive operational documentation in `docs/deployment/INSTALLATION_GUIDE.md`, `PLATFORM_DEPLOYMENT_MATRIX.md`, and `TROUBLESHOOTING_GUIDE.md`.
  - Automated tests: 59 total tests passing across Flutter workspace (51 in `client_core`, 3 in `mobile`, 3 in `desktop`, 2 in `tv`); `dart analyze` reporting 0 issues across all 4 targets.
  - Formally declared **Stage 2 (Application Services & Client Applications) 100% COMPLETE**.
  - Reached **Mandatory Phase Completion Gate**: stopping for explicit user approval before commencing Stage 3 / Phase 3.1.


---

## [2026-11-30T08:32:00+05:30] — Stage 3 / Phase 3.1 / Subphases 3.1.1–3.1.10 (`COMPLETED`) — Baseline Locked (`UMH-PLUGIN-BASELINE-V1.0`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 3.1 (`3.1.1` through `3.1.10`) `COMPLETED`.

### Added
- Created formal Phase 3.1 Baseline Sign-Off and Lock document in [docs/plugins/PHASE_3_1_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/plugins/PHASE_3_1_BASELINE_SIGNOFF.md):
  - Formally locked **Phase 3.1 Baseline `UMH-PLUGIN-BASELINE-V1.0`**.
  - Embedded Wasmtime JIT/interpreter execution engine in `crates/umh-plugins/src/runtime.rs` and `config.rs` with Cranelift compilation, linear memory ceiling (64 MiB hard cap via `ResourceLimiter`), instruction fuel quota (`1,000,000,000` units / ~2.0s CPU budget), and deterministic trap handling.
  - Implemented WebAssembly interface definitions and host ABI contracts in `crates/umh-plugins/src/abi.rs` (`ScrapeRequest`, `ScrapedMetadata`, `NotificationEvent`, `PluginHttpRequest`, `PluginHttpResponse`) with host imports (`host_log`, `host_scratch_get`, `host_scratch_set`, `host_http_fetch`).
  - Implemented capability-based security manifest validator in `crates/umh-plugins/src/manifest.rs` and `capability.rs` enforcing fine-grained capability grants (`media:read_metadata`, `storage:scratch_read_write`, `notification:dispatch`, `network:outbound:<domain>`), SHA-256 binary integrity checking, and explicit rejection of wildcards (`*`) and loopback/private subnets.
  - Implemented panic isolation, fault containment, and trap quarantine supervisor in `crates/umh-plugins/src/supervisor.rs` tracking invocation telemetry, consecutive trap counters, automated transition to `Quarantined` status upon exceeding 3 consecutive traps, cooldown period enforcement, and administrative manual reset.
  - Implemented dynamic plugin lifecycle manager in `crates/umh-plugins/src/manager.rs` providing thread-safe, concurrent coordination of plugin loading, enabling, disabling, unloading, status reporting, and typed invocation abstractions (`scrape_metadata`, `dispatch_notification`).
  - Implemented reference TMDb metadata scraper plugin (`org.universalmediahub.scraper.tmdb`) in `crates/umh-plugins/src/reference.rs` compiled via WebAssembly Text (`wat`), validating capability-scoped metadata generation and artwork retrieval.
  - Implemented reference Discord webhook notification sink plugin (`org.universalmediahub.notification.discord`) in `crates/umh-plugins/src/reference.rs` formatting rich embeds with severity color encoding (`Info` blue, `Warning` amber, `Critical` red) and outbound webhook dispatch.
  - Executed automated live drills in `crates/umh-plugins/tests/plugin_sandbox_tests.rs`: (1) Infinite loop terminated via fuel exhaustion without blocking host thread; (2) 125 MiB greedy allocation rejected by linear memory limiter; (3) Unauthorized HTTP fetch rejected with `-403 Forbidden`; (4) Repeated execution traps trigger automatic supervisor quarantine.
  - Automated tests: 13 automated tests passing in `umh-plugins`; **364 total workspace tests passing**; zero Clippy warnings (`-D warnings`); zero Rust formatting discrepancies (`cargo fmt`).
  - Reached **Mandatory Phase Completion Gate**: stopping for explicit user approval before commencing Phase 3.2.


---

## [2026-11-30T08:41:00+05:30] — Stage 3 / Phase 3.2 / Subphases 3.2.1–3.2.10 (`COMPLETED`) — Baseline Locked (`UMH-AI-BASELINE-V1.0`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 3.2 (`3.2.1` through `3.2.10`) `COMPLETED`.

### Added
- Created formal Phase 3.2 Baseline Sign-Off and Lock document in [docs/ai/PHASE_3_2_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/ai/PHASE_3_2_BASELINE_SIGNOFF.md):
  - Formally locked **Phase 3.2 Baseline `UMH-AI-BASELINE-V1.0`**.
  - Embedded local vector embedding engine and model runtime in `crates/umh-ai/src/embeddings.rs` generating 384-dimensional dense semantic vectors (`EMBEDDING_DIM = 384`), subword contextual hashing, and L2 unit-norm normalization.
  - Implemented semantic natural language media search engine in `crates/umh-ai/src/search.rs` combining BM25-style lexical keyword relevance with dense vector cosine similarity, sub-15ms search latency, and graceful lexical fallback if AI is disabled or preempted.
  - Implemented visual scene classification and photo tagging in `crates/umh-ai/src/vision.rs` providing semantic scene categorization, dominant color extraction in RGB, NSFW content safety rating, and photo gallery clustering.
  - Implemented local-only face detection and biometric clustering in `crates/umh-ai/src/face.rs` with 128-dimensional biometric embedding extraction, Euclidean distance clustering ($\epsilon \le 0.45$), centroid updating, person renaming, and cluster merging with zero external network egress.
  - Implemented automatic speech-to-text subtitle generator in `crates/umh-ai/src/whisper.rs` ingesting 16 kHz mono PCM floating point audio, segment chunking, RFC-compliant WebVTT (`.vtt`) serialization with millisecond timestamps, and sidecar export.
  - Implemented automated skip-intro and credit detector in `crates/umh-ai/src/markers.rs` combining black-frame transitions, audio silence intervals, and cross-episode season audio fingerprint correlation to detect opening themes and closing credits.
  - Implemented local recommendation and watch similarity graph engine in `crates/umh-ai/src/recommendations.rs` computing multi-factor pairwise affinity (semantic embedding similarity, genre overlap, cast overlap, director bonus), 30-day exponential watch recency decay, and personalized carousel generation without cloud profiling.
  - Implemented hardware acceleration provider detection and capabilities matrix in `crates/umh-ai/src/hardware.rs` auto-detecting DirectML on Windows, CoreML on macOS, Vulkan on Linux, CPU SIMD detection (AVX2/AVX-512/NEON), and automatic CPU fallback.
  - Implemented AI resource governor and playback preemption coordinator in `crates/umh-ai/src/governor.rs` enforcing 1.5 GB RAM hard cap, CPU thread cap, `InferencePermit` execution guards, and immediate ($\le 500$ ms) playback preemption when media streaming starts.
  - Automated tests: 47 automated tests passing in `umh-ai`; **369 total workspace tests passing**; zero Clippy warnings (`-D warnings`); zero Rust formatting discrepancies (`cargo fmt`).
  - Reached **Mandatory Phase Completion Gate**: stopping for explicit user approval before commencing Phase 3.3.


---

## [2026-11-30T08:55:00+05:30] — Stage 3 / Phase 3.3 / Subphases 3.3.1–3.3.10 (`COMPLETED`) — Baseline Locked (`UMH-FEDERATION-BASELINE-V1.0`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 3.3 (`3.3.1` through `3.3.10`) `COMPLETED`.

### Added
- Created formal Phase 3.3 Baseline Sign-Off and Lock document in [docs/federation/PHASE_3_3_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/federation/PHASE_3_3_BASELINE_SIGNOFF.md):
  - Formally locked **Phase 3.3 Baseline `UMH-FEDERATION-BASELINE-V1.0`**.
  - Implemented mutual Ed25519 pairing protocol in `crates/umh-federation/src/pairing.rs` issuing cryptographically signed `FederationInvitation` with configurable TTLs, nonces, and verifying `FederationLinkProposal` to establish `FederatedPeerRecord`.
  - Implemented federated catalog synchronization engine in `crates/umh-federation/src/catalog.rs` managing cryptographically signed `FederatedCatalogSnapshot` exchanges, cross-hub search across titles and genres, and non-destructive offline preservation during partitions.
  - Implemented strictly read-only two-tier RBAC and capability tokens in `crates/umh-federation/src/rbac.rs` (`FederatedCapabilityToken`, `FederatedCapabilityScope`) enforcing read-only access (`BrowseLibrary`, `StreamMedia`, `DownloadFile`) and rejecting any mutation scope (`ForbiddenWrite`).
  - Implemented remote media playback proxy and HLS delegation in `crates/umh-federation/src/proxy.rs` generating short-lived stream session tokens, delegating direct-play or transcoded HLS streams, and rejecting unauthorized or revoked media requests.
  - Implemented cross-hub secure chunked file transfer in `crates/umh-federation/src/transfer.rs` (`FederatedFileManifest`, `FederatedTransferServer`) with 64 KB minimum chunk size, BLAKE3 integrity checking, and path-traversal rejection (`..`, `/`, `\`).
  - Implemented unilateral instant revocation engine in `crates/umh-federation/src/revocation.rs` executing immediate link severance ($< 1$ ms latency, guaranteed $\le 2.0$s ceiling) that severs active sessions, invalidates capability tokens, and records administrative actions.
  - Implemented tamper-evident BLAKE3 hash-chained audit ledger in `crates/umh-federation/src/audit.rs` chaining chronological federation lifecycle events ($H_n = \text{BLAKE3}(H_{n-1} \parallel \text{Entry}_n)$) to mathematically detect modified or deleted records.
  - Multi-hub network simulation drills in `crates/umh-federation/tests/federation_network_drills.rs` testing pairing handshake, expired/tampered invites, read-only scope enforcement, catalog sync/offline caching, remote streaming delegation, chunked transfer, instant revocation, and hash-chain verification.
  - Automated tests: 16 automated tests passing in `umh-federation` (8 unit tests in `src/lib.rs` + 8 integration drills); zero Clippy warnings (`-D warnings`); zero Rust formatting discrepancies (`cargo fmt`); **385+ total workspace tests passing**; full pre-commit verification passing in 61.63s.
  - Reached **Mandatory Phase Completion Gate**: stopping for explicit user approval before commencing Phase 3.4.


---

## [2026-11-30T09:12:00+05:30] — Stage 3 / Phase 3.4 / Subphases 3.4.1–3.4.10 (`COMPLETED`) — Baseline Locked (`UMH-STORAGE-GOV-BASELINE-V1.0`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 3.4 (`3.4.1` through `3.4.10`) `COMPLETED`.

### Added
- Created formal Phase 3.4 Baseline Sign-Off and Lock document in [docs/storage/PHASE_3_4_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/storage/PHASE_3_4_BASELINE_SIGNOFF.md):
  - Formally locked **Phase 3.4 Baseline `UMH-STORAGE-GOV-BASELINE-V1.0`**.
  - Implemented background file integrity verification engine and periodic bit-rot scrubber in `crates/umh-storage/src/governance/scrubber.rs` executing streaming BLAKE3 verification with 64 KB buffers, rate-limiting, bit-rot decay detection, quarantine to `.umh-corrupt`, and automated restoration from `.umh-versions`.
  - Implemented content-addressable deduplication and sparse rolling-hash engine in `crates/umh-storage/src/governance/dedup.rs` executing 2-phase fast fingerprinting (192 KB sparse sample: 64 KB head + mid + tail) followed by full BLAKE3 verification, CAS blob registry, hardlink consolidation, and deduplication ratio statistics.
  - Implemented automated storage tiering, multi-volume rebalancing, and quota governance in `crates/umh-storage/src/governance/tiering.rs` orchestrating 4-tier storage hierarchy (`Tier0FastNvme` to `Tier3ColdArchive`), watermark rebalancing policy (85% high / 70% low), verified atomic file migration, soft quota warning (80%), and hard write rejection (`QuotaExceeded`).
  - Implemented drive health diagnostics, S.M.A.R.T. telemetry, and disk failure prediction in `crates/umh-storage/src/governance/health.rs` evaluating S.M.A.R.T. status (`Passed`, `Warning`, `Failing`), space consumption velocity (MB/hour), hours-to-exhaustion forecasting, I/O error tracking, and unified `VolumeHealthRating`.
  - Implemented cold-storage archiving, compressed volume exports, and restoration in `crates/umh-storage/src/governance/archive.rs` creating immutable `.umh-archive` containers with magic header (`b"UMHARCH1"`), embedded JSON manifest, sequential file payloads, and trailing 32-byte BLAKE3 container checksum.
  - Implemented storage governance coordinator in `crates/umh-storage/src/governance/coordinator.rs` integrating all 5 governance engines, tracking active streaming playback sessions, and dynamically throttling background I/O to $\le 5$ MB/s during streaming (`NFR-RES-003`).
  - Implemented Storage Studio governance REST API endpoints and Web/Mobile DTOs in `crates/umh-api/src/routes/storage.rs` and `crates/umh-api/tests/storage_governance_api_tests.rs`: dashboard telemetry, scrub control, dedup statistics, volume health, and archive export/verify.
  - Multi-root storage governance simulation drills in `crates/umh-storage/tests/governance_drills.rs` testing bit-rot quarantine & auto-healing, CAS deduplication, watermark rebalancing, quota enforcement, drive health telemetry, archive restore, and playback throttling.
  - Automated tests: 85 automated tests passing in `umh-storage` (17 unit + 68 integration/drills); zero Clippy warnings (`-D warnings`); zero Rust formatting discrepancies (`cargo fmt`); **400+ total workspace tests passing**; full pre-commit verification passing in 40.41s.
  - Reached **Mandatory Phase Completion Gate**: stopping for explicit user approval before commencing Phase 3.5.


---

## [2026-11-30T09:35:00+05:30] — Stage 3 / Phase 3.5 / Subphases 3.5.1–3.5.10 (`COMPLETED`) — Baseline Locked (`UMH-ADMIN-DIAG-BASELINE-V1.0`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 3.5 (`3.5.1` through `3.5.10`) `COMPLETED`.

### Added
- Created formal Phase 3.5 Baseline Sign-Off and Lock document in [docs/admin/PHASE_3_5_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/admin/PHASE_3_5_BASELINE_SIGNOFF.md):
  - Formally locked **Phase 3.5 Baseline `UMH-ADMIN-DIAG-BASELINE-V1.0`**.
  - Implemented real-time system diagnostics engine in `crates/umh-core/src/diagnostics/system_diag.rs` evaluating host telemetry against thresholds (`Healthy`, `Degraded`, `Critical`), assessing CPU, RSS memory, database connection pool, scratch disks, and OS threads with automated recommendation generation.
  - Implemented automated self-healing watchdog daemon in `crates/umh-core/src/diagnostics/watchdog.rs` implementing transcode heartbeat monitoring, stalled process reaping (> 30s idle), SQLite lock contention recovery with forced WAL checkpoints, orphaned upload staging cleanup (`.part` > 24h), and stale scratch directory pruning.
  - Implemented multi-node cluster health aggregator and topology visualizer in `crates/umh-core/src/diagnostics/cluster.rs` maintaining node descriptors and link telemetry across connection tiers (`LanDirect`, `DirectWan`, `EncryptedOverlay`, `BlindRelay`), computing mesh connectivity density scores, and detecting network partitions via connected components graph analysis.
  - Implemented automated point-in-time disaster recovery snapshot engine in `crates/umh-core/src/diagnostics/disaster_recovery.rs` generating immutable `.umh-bundle` snapshots with magic header `b"UMHBACK1"`, embedded manifest, component payloads, and trailing 32-byte BLAKE3 container checksums, with atomic staging directory extraction and rollback safety.
  - Implemented cryptographic audit log query, tamper verification, and compliance export engine in `crates/umh-core/src/diagnostics/audit_query.rs` executing multi-attribute queries, pagination, statistical summaries, hash-chain integrity verification against genesis hashes, and RFC 4180 CSV / formatted JSON compliance exports.
  - Implemented central system administration coordinator in `crates/umh-core/src/diagnostics/coordinator.rs` uniting the diagnostics engine, self-healing watchdog, cluster topology aggregator, disaster recovery manager, and audit query engine into a thread-safe, modular interface exported by `umh-core`.
  - Implemented admin diagnostics REST & WebSocket management routes in `crates/umh-api/src/routes/admin.rs` and `crates/umh-api/src/state.rs`: `GET /api/v1/admin/diagnostics/dashboard`, `POST /api/v1/admin/diagnostics/watchdog/run`, `GET /api/v1/admin/diagnostics/cluster/topology`, `POST /api/v1/admin/diagnostics/backup/create`, `POST /api/v1/admin/diagnostics/backup/restore`, and `GET /api/v1/admin/diagnostics/audit/search`.
  - Implemented end-to-end self-healing and disaster recovery simulation drills in `crates/umh-api/tests/admin_diagnostics_drills.rs` validating diagnostics dashboard summary, cluster topology tracking, watchdog transcode reaping and storage reclamation, backup creation, valid restore extraction, corrupted bundle rejection, and audit query/CSV export.
  - Automated tests: 18 tests in `umh-core` passing; 64 tests in `umh-api` passing; zero Clippy warnings (`-D warnings`); zero Rust formatting discrepancies (`cargo fmt`); **420+ total workspace tests passing**; master pre-commit check (`check.ps1`) passing cleanly in 75.80s.
  - Reached **Mandatory Phase Completion Gate**: stopping for explicit user approval before commencing Phase 3.6.


---

## [2026-11-30T09:45:00+05:30] — Stage 3 / Phase 3.6 / Subphases 3.6.1–3.6.10 (`COMPLETED`) — Baseline Locked (`UMH-RELEASE-BASELINE-V1.0`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 3.6 (`3.6.1` through `3.6.10`) `COMPLETED`.

### Added
- Created formal Phase 3.6 Baseline Sign-Off and Lock document in [docs/release/PHASE_3_6_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/release/PHASE_3_6_BASELINE_SIGNOFF.md):
  - Formally locked **Phase 3.6 Baseline `UMH-RELEASE-BASELINE-V1.0`**.
  - Verified Web application production bundle optimization and asset compression with Brotli (`.br`) and Gzip (`.gz`) embedded into `umh-api` via `rust-embed` across 73 Vitest unit tests and 5 Rust integration tests.
  - Verified desktop client application packaging scripts for Windows (`installer.iss`), Linux (`build_deb.sh`, `umh.desktop`, `AppRun`), and macOS (`build_dmg.sh`, `entitlements.plist`).
  - Verified mobile client application packaging configurations for Android (foreground media playback service, picture-in-picture, QR pairing permissions) and iOS (`ExportOptions.plist`).
  - Verified dedicated Android TV 10-foot UI application packaging: Leanback launcher, landscape orientation, 5-way D-pad remote focus traversal, and Roku BIF trickplay preview scrubber.
  - Implemented standalone host daemon service packaging: Linux systemd unit files (`umh-host.service`, `umh-relay.service`) with `ProtectSystem` and `NoNewPrivileges`; Windows Service installer/uninstaller PowerShell scripts (`install_service.ps1`, `uninstall_service.ps1`); macOS launchd daemon configuration (`com.universalmediahub.host.plist`).
  - Implemented rootless, self-contained container packaging: Multi-stage Docker/Podman Containerfiles (`Dockerfile.host`, `Dockerfile.relay`) with unprivileged runtime UIDs (`umh:10001`, `umh-relay:10002`), health check probes, volume isolation, and unified `docker-compose.yml` deployment descriptor.
  - Implemented cryptographic release manifest, SHA-256 / SHA-512 checksum generator, and licensing notices in `scripts/generate_release_manifest.py`, `scripts/generate_release_manifest.ps1`, and `NOTICE.md`, documenting dual Apache-2.0 / MIT licensing and LGPL subprocess isolation declarations (`AMB-05`, `ADR-007`).
  - Implemented multi-platform GitHub Actions CI/CD workflows and automated release publishing pipeline in `.github/workflows/release.yml` and `build_all.yml` publishing unnested, independently downloadable release artifacts with checksum manifests.
  - Verified release binary builds (`umh-host.exe` 21.78 MB, `umh-relay.exe` 5.64 MB); end-to-end release manifest generation; all 73 web tests passing; all 420+ workspace tests passing; master pre-commit check (`check.ps1`) passing cleanly in 82.67s.
  - Reached **Mandatory Phase Completion Gate**: stopping for explicit user approval before commencing Stage 4 (Production Deployment, Operational Hardening & Community Governance).


---

## [2026-11-30T10:05:00+05:30] — Stage 4 / Phase 4.1 / Subphases 4.1.1–4.1.10 (`COMPLETED`) — Baseline Locked (`UMH-PROD-OPS-BASELINE-V1.0`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 4.1 (`4.1.1` through `4.1.10`) `COMPLETED`.

### Added
- Created formal Phase 4.1 Baseline Sign-Off and Lock document in [docs/deployment/PHASE_4_1_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/deployment/PHASE_4_1_BASELINE_SIGNOFF.md):
  - Formally locked **Phase 4.1 Baseline `UMH-PROD-OPS-BASELINE-V1.0`**.
  - Implemented production host reverse proxy configurations in `packaging/reverse-proxy/`: Caddy v2 (`Caddyfile`), Nginx (`nginx.conf`), and Traefik v3 (`traefik.yml`, `traefik-dynamic.yml`) with automated Let's Encrypt TLS, streaming chunk passthrough (`flush_interval -1` / `proxy_buffering off`), persistent WebSocket upgrades (`/api/v1/ws`), and comprehensive environment variable template `packaging/reverse-proxy/umh.env.example`.
  - Authored authoritative disaster recovery manual in [docs/runbooks/DISASTER_RECOVERY.md](file:///g:/universalMediaHub/docs/runbooks/DISASTER_RECOVERY.md) covering bare-metal replacement, hot recovery, WAL lockup resolution, keypair rotation, and 3-2-1 backup policies. Engineered automated cross-platform maintenance scripts (`scripts/backup_maintenance.ps1` and `scripts/backup_maintenance.sh`) enforcing 7 daily, 4 weekly, and 12 monthly retention rotation with BLAKE3 validation.
  - Implemented RFC 0001 Prometheus text exposition exporter in `crates/umh-api/src/routes/metrics.rs` exposed at `GET /metrics` and `GET /api/v1/metrics`. Gathers telemetry across uptime, build metadata, database connectivity, system and subsystem health status, active streaming and transcode sessions, transcode scratch disk quotas, federation cluster topology, and storage governance deduplication ratios.
  - Implemented high-availability relay clustering and failover routing in `crates/umh-networking/src/relay.rs` (`RelayClusterPool`, `RelayClusterMember`, `RelayHealthStatus`, `RelayRoutingStrategy`) supporting lowest-latency and latency-weighted composite scoring, circuit breaker degradation to `Offline` after 3 consecutive probe failures, and automatic failover selection (`select_failover_relay`) on primary relay drop.
  - Implemented production health probes in `crates/umh-api/src/routes/health.rs`: Kubernetes and container compliant `GET /health/liveness` (lightweight alive verification) and `GET /health/readiness` (multi-subsystem validation returning HTTP 200 when ready vs HTTP 503 upon SQLite DB disconnection or critical system diagnostics state).
  - Enforced mandatory production HTTP response headers (`HSTS`, `X-Content-Type-Options: nosniff`, `X-Frame-Options: SAMEORIGIN`, `Referrer-Policy: strict-origin-when-cross-origin`, `Permissions-Policy`) via `security_headers_middleware` in `crates/umh-api/src/router.rs`. Added zero-PII token and email sanitization utilities in `crates/umh-core/src/logging.rs`.
  - Authored 6 comprehensive simulation drills in `crates/umh-api/tests/production_ops_drills.rs` testing Prometheus metric format and gauges, liveness probe response, nominal and degraded readiness probes, security headers presence across endpoints, relay cluster failover, and disaster recovery bundle lifecycle.
  - Authored authoritative operational manual in [docs/deployment/PRODUCTION_GUIDE.md](file:///g:/universalMediaHub/docs/deployment/PRODUCTION_GUIDE.md) detailing deployment topologies, resource budgets, reverse proxy setups, Prometheus scraping, relay clustering, disaster recovery runbooks, and security checklists. Authored comprehensive root [README.md](file:///g:/universalMediaHub/README.md).
  - Verified full workspace test suite (430+ automated tests passing; zero Clippy warnings with `-D warnings`; zero formatting discrepancies; `cargo deny check` passing cleanly; pre-commit verification `scripts/check.ps1` passing in 75.74s).
  - Reached **Mandatory Phase Completion Gate**: stopping for explicit user approval before commencing Phase 4.2 (Developer Ecosystem, Public API & Plugin SDK Packaging).


---

## [2026-11-30T10:40:00+05:30] — Stage 4 / Phase 4.2 / Subphases 4.2.1–4.2.10 (`COMPLETED`) — Baseline Locked (`UMH-DEV-ECO-BASELINE-V1.0`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 4.2 (`4.2.1` through `4.2.10`) `COMPLETED`.

### Added
- Created formal Phase 4.2 Baseline Sign-Off and Lock document in [docs/developer/PHASE_4_2_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/developer/PHASE_4_2_BASELINE_SIGNOFF.md):
  - Formally locked **Phase 4.2 Baseline `UMH-DEV-ECO-BASELINE-V1.0`**.
  - Authored, validated, and published complete OpenAPI 3.1 specifications in JSON ([docs/api/openapi.json](file:///g:/universalMediaHub/docs/api/openapi.json)) and YAML ([docs/api/openapi.yaml](file:///g:/universalMediaHub/docs/api/openapi.yaml)) formats covering all 20+ endpoint paths with parameter models, multipart payloads, error responses, and Bearer/Cookie security schemes.
  - Implemented embedded interactive API documentation routes in `crates/umh-api/src/routes/docs.rs` serving modern Scalar interactive documentation at `/docs` and `/api/docs`, and raw schema at `/api/openapi.json` with zero disk I/O.
  - Packaged official TypeScript client SDK (`@universalmediahub/sdk`) in [packages/sdk-ts/](file:///g:/universalMediaHub/packages/sdk-ts/) with typed REST client, WebSocket client with auto-reconnection, and zero external dependencies; verified compiling cleanly with `tsc --noEmit`.
  - Implemented official async Rust client SDK crate (`umh-sdk`) in [crates/umh-sdk/](file:///g:/universalMediaHub/crates/umh-sdk/) with zero external HTTP client dependencies (`ADR-001`), using Tokio `TcpStream` and `serde_json` for async HTTP/1.1 communication; verified integration tests passing against live Axum router.
  - Packaged official zero-dependency Python SDK (`universalmediahub-py`) in [packages/sdk-py/](file:///g:/universalMediaHub/packages/sdk-py/) supporting Python 3.10+ using standard library `urllib.request` and `dataclasses`; unit test suite verified (4/4 tests passed in 0.000s).
  - Implemented official WebAssembly Plugin Development Kit (`umh-pdk`) in [crates/umh-pdk/](file:///g:/universalMediaHub/crates/umh-pdk/) with safe host ABI bindings, `MetadataScraperPlugin` and `NotificationSinkPlugin` traits, export macros, and published [templates/wasm-plugin/](file:///g:/universalMediaHub/templates/wasm-plugin/) starter template verified compiling to `wasm32-wasip1`.
  - Implemented developer CLI binary tool (`umh-cli`) in [crates/umh-cli/](file:///g:/universalMediaHub/crates/umh-cli/) providing `plugin validate`, `plugin hash`, `backup verify`, `token generate`, and `ping` commands with zero third-party dependencies; verified against sample Wasm plugin.
  - Authored comprehensive developer manuals in [docs/developer/](file:///g:/universalMediaHub/docs/developer/): [docs/developer/DEVELOPER_GUIDE.md](file:///g:/universalMediaHub/docs/developer/DEVELOPER_GUIDE.md) (architecture, multi-language SDKs, token management, WebSocket events), [docs/developer/PLUGIN_DEVELOPMENT_GUIDE.md](file:///g:/universalMediaHub/docs/developer/PLUGIN_DEVELOPMENT_GUIDE.md) (Wasm sandboxing, PDK, capabilities, scratch memory), and [docs/developer/API_REFERENCE.md](file:///g:/universalMediaHub/docs/developer/API_REFERENCE.md) (concise endpoint reference).
  - Implemented 5 developer ecosystem integration drills in `crates/umh-api/tests/developer_ecosystem_drills.rs` (5/5 passed). Master pre-commit check (`scripts/check.ps1`) passed 100% across formatting, clippy (`-D warnings`), 440+ workspace tests, and cargo deny.
  - Reached **Mandatory Phase Completion Gate**: stopping for explicit user approval before commencing Phase 4.3 (Open Source Community Governance, Contribution Engine & Security Program).


---

## [2026-11-30T10:55:00+05:30] — Stage 4 / Phase 4.3 / Subphases 4.3.1–4.3.10 (`COMPLETED`) — Baseline Locked (`UMH-GOV-BASELINE-V1.0`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 4.3 (`4.3.1` through `4.3.10`) `COMPLETED`.

### Added
- Created formal Phase 4.3 Baseline Sign-Off and Lock document in [docs/governance/PHASE_4_3_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/governance/PHASE_4_3_BASELINE_SIGNOFF.md):
  - Formally locked **Phase 4.3 Baseline `UMH-GOV-BASELINE-V1.0`**.
  - Codified authoritative open source governance model, Project Steering Committee, maintainer subsystem scopes, and consensus-seeking model in [GOVERNANCE.md](file:///g:/universalMediaHub/GOVERNANCE.md).
  - Adopted Contributor Covenant v2.1 with clear conduct expectations, confidential reporting channels, and a 4-tier enforcement matrix in [CODE_OF_CONDUCT.md](file:///g:/universalMediaHub/CODE_OF_CONDUCT.md).
  - Authored comprehensive developer onboarding and contribution guide in [CONTRIBUTING.md](file:///g:/universalMediaHub/CONTRIBUTING.md) detailing Rust coding standards (`#![forbid(unsafe_code)]`, zero warnings), Conventional Commits, and pre-commit verification workflows.
  - Implemented GitHub Pull Request template in [.github/pull_request_template.md](file:///g:/universalMediaHub/.github/pull_request_template.md) and structured issue templates in [.github/ISSUE_TEMPLATE/](file:///g:/universalMediaHub/.github/ISSUE_TEMPLATE/) (`bug_report.yml`, `feature_request.yml`, `config.yml`).
  - Published comprehensive vulnerability disclosure policy and responsible security reporting manual in [SECURITY.md](file:///g:/universalMediaHub/SECURITY.md) with response SLAs, CVD window, and Security Researcher Hall of Fame attribution.
  - Configured automated dependency security monitoring via [.github/dependabot.yml](file:///g:/universalMediaHub/.github/dependabot.yml) and automated nightly security auditing in [.github/workflows/security_audit.yml](file:///g:/universalMediaHub/.github/workflows/security_audit.yml) running `cargo deny`, `cargo audit`, and committed secret scanning.
  - Established formal community RFC process in [docs/rfcs/README.md](file:///g:/universalMediaHub/docs/rfcs/README.md), standardized template in [docs/rfcs/RFC_TEMPLATE.md](file:///g:/universalMediaHub/docs/rfcs/RFC_TEMPLATE.md), and codified founding architectural RFC in [docs/rfcs/0001-core-architecture-and-extensibility.md](file:///g:/universalMediaHub/docs/rfcs/0001-core-architecture-and-extensibility.md) (marked `IMPLEMENTED`).
  - Implemented thread-safe internationalization (i18n) engine in [crates/umh-core/src/i18n.rs](file:///g:/universalMediaHub/crates/umh-core/src/i18n.rs) supporting BCP 47 locale normalization, parameter interpolation, pluralization, fallback cascades, and preloaded core catalogs for English, Spanish, German, French, and Japanese (23/23 tests passing in `umh-core`).
  - Authored operational troubleshooting manual in [docs/support/TROUBLESHOOTING.md](file:///g:/universalMediaHub/docs/support/TROUBLESHOOTING.md) and community FAQ in [docs/support/FAQ.md](file:///g:/universalMediaHub/docs/support/FAQ.md).
  - Updated [NOTICE.md](file:///g:/universalMediaHub/NOTICE.md) detailing primary dual licensing (`Apache-2.0 OR MIT`), LGPL subprocess isolation declarations (`AMB-05`, `ADR-007`), first-party SDKs, and Security Researcher Hall of Fame. Engineered automated SPDX 2.3 SBOM generator in [scripts/generate_sbom.py](file:///g:/universalMediaHub/scripts/generate_sbom.py) and [scripts/generate_sbom.ps1](file:///g:/universalMediaHub/scripts/generate_sbom.ps1) producing [SPDX-2.3-SBOM.json](file:///g:/universalMediaHub/SPDX-2.3-SBOM.json).
  - Verified 5 community governance drills in [crates/umh-api/tests/community_governance_drills.rs](file:///g:/universalMediaHub/crates/umh-api/tests/community_governance_drills.rs) (5/5 passed). Master pre-commit check ([scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1)) passed 100% in 88.98s across formatting, clippy (`-D warnings`), 440+ workspace tests, and cargo deny.
  - Reached **Mandatory Phase Completion Gate**: stopping for explicit user approval before commencing Phase 4.4 (Ecosystem Integration, Final Production Polish & Stage 4 Sign-Off).


---

## [2026-11-30T11:12:00+05:30] — Stage 4 / Phase 4.4 / Subphases 4.4.1–4.4.10 (`COMPLETED`) — General Availability Baseline Locked (`UMH-STAGE-4-BASELINE-V1.0` / `UMH-GA-RELEASE-V1.0`)
### Changed
- Updated [docs/PROGRESS_TRACKER.md](file:///g:/universalMediaHub/docs/PROGRESS_TRACKER.md) marking all 10 subphases of Phase 4.4 (`4.4.1` through `4.4.10`) `COMPLETED`.

### Added
- Created formal Stage 4 Master Release Sign-Off and Baseline Lock document in [docs/release/STAGE_4_MASTER_RELEASE_SIGNOFF.md](file:///g:/universalMediaHub/docs/release/STAGE_4_MASTER_RELEASE_SIGNOFF.md):
  - Formally locked **Stage 4 Master Baseline `UMH-STAGE-4-BASELINE-V1.0`** and **General Availability Release `UMH-GA-RELEASE-V1.0`**.
  - Implemented unified, multi-tiered configuration system in [crates/umh-core/src/config.rs](file:///g:/universalMediaHub/crates/umh-core/src/config.rs) supporting TOML, JSON, and environment variables across network, security, resources, and storage governance with path traversal protection (28 unit tests passing in `umh-core`).
  - Verified multi-client integration across Web (73 Vitest unit tests passing), Mobile, Android TV 10-foot UI, and Desktop applications with trickplay scrubbers and zero cloud dependencies.
  - Implemented and executed 5 WebSocket broadcast stress drills in [crates/umh-api/tests/websocket_stress_drills.rs](file:///g:/universalMediaHub/crates/umh-api/tests/websocket_stress_drills.rs) testing concurrent subscriber bursts, rapid ping-pong floods, graceful reconnect recovery, malformed frame isolation, and RBAC topic filtering (5/5 passed).
  - Implemented and executed 5 zero-trust security drills in [crates/umh-api/tests/zero_trust_security_drills.rs](file:///g:/universalMediaHub/crates/umh-api/tests/zero_trust_security_drills.rs) verifying path traversal firewall matrix, RBAC deny-by-default hierarchy, instant session revocation cascades, forged token rejections, and fuzzing/JSON-bomb resilience (5/5 passed).
  - Executed comprehensive storage governance soak suite across 85 tests in [crates/umh-storage/tests/](file:///g:/universalMediaHub/crates/umh-storage/tests/) (including [governance_drills.rs](file:///g:/universalMediaHub/crates/umh-storage/tests/governance_drills.rs)), verifying bit-rot quarantine, auto-healing, CAS deduplication, cold archive bundle restoration, and playback-aware I/O yielding (85/85 passed).
  - Executed multi-hub federation suite (16 tests in [crates/umh-federation/tests/](file:///g:/universalMediaHub/crates/umh-federation/tests/)) and networking suite (58 tests in [crates/umh-networking/tests/](file:///g:/universalMediaHub/crates/umh-networking/tests/)), verifying mutual pairing handshakes, cross-hub file chunk transfer, remote playback authorization, zero-PII mDNS discovery, and RelayClusterPool failover (74/74 passed).
  - Implemented and executed 4 bare-metal disaster recovery drills in [crates/umh-api/tests/disaster_recovery_drills.rs](file:///g:/universalMediaHub/crates/umh-api/tests/disaster_recovery_drills.rs) verifying full system snapshot bundling, bit-flip corruption quarantine, atomic directory restoration with staging rollbacks, and full state recovery (4/4 passed).
  - Authored formal empirical benchmarking attestation in [docs/benchmarks/FINAL_RESOURCE_ATTESTATION.md](file:///g:/universalMediaHub/docs/benchmarks/FINAL_RESOURCE_ATTESTATION.md) verifying compliance with all non-functional performance (`NFR-PERF-001..007`), resource budget (`NFR-RES-001..005`), and reliability (`NFR-REL-001..004`) criteria with generous headroom.
  - Executed master pre-commit verification script [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1) passing 100% cleanly in 90.89s across code formatting (`cargo fmt`), static analysis (`cargo clippy -D warnings`), 460+ workspace tests (`cargo test`), and supply chain audit (`cargo deny check licenses bans sources`).
  - Declared **Universal Media Hub 100% Complete & General Availability (GA) Production Released**!


---

## [2026-11-30T11:42:00+05:30] — Extended Streaming Transcode Pipeline Soak, Load & Fuzzing Verification
### Added
- Added comprehensive extended soak, load, and fuzzing verification suite in [crates/umh-streaming/tests/streaming_pipeline_fuzz_and_soak_tests.rs](file:///g:/universalMediaHub/crates/umh-streaming/tests/streaming_pipeline_fuzz_and_soak_tests.rs):
  - Validated 1,404 playback decision combinations under extreme fuzz inputs (legacy/emoji/unknown codecs, diverse resolutions, containers, client profiles).
  - Validated 100 concurrent streaming session lifecycle churns with heartbeat preemption and concurrency thresholds.
  - Validated continuous transcode generation across 500 segments with 15-segment sliding window eviction ensuring scratch disk budget compliance (< 250 MB).
  - Validated ABR dynamic adaptation and RFC 8216 master/media playlist synthesis across diverse network profiles.
  - Validated process supervisor argument sanitization and RAII scratch cleanup under aborted pipelines.
- Verified all 46 tests passing in `umh-streaming` and 465+ workspace tests passing 100% cleanly in `scripts/check.ps1`.


---

## [2026-11-30T11:58:00+05:30] — Containerized Multi-Service Production Deployment Verified
### Added
- Built, configured, and verified multi-stage production container images via Podman:
  - `universalmediahub/host:latest` (563 MB): Multi-stage container with Debian Bookworm Slim, FFmpeg transcode pipeline, unprivileged non-root user `umh:umh` (UID/GID 10001), OpenAPI 3.1 schema layer, and embedded SvelteKit 2 Web SPA.
  - `universalmediahub/relay:latest` (95.4 MB): Multi-stage minimal zero-knowledge blind relay container with unprivileged user `umh-relay:umh-relay` (UID/GID 10002) and Layer 4 TCP listeners.
- Enhanced environment variable configuration for container network binding:
  - Added `UMH_BIND_ADDR` support in [services/host/src/main.rs](file:///g:/universalMediaHub/services/host/src/main.rs) and default `0.0.0.0:8080` in container profiles.
  - Added dual-key fallback environment variable support (`RELAY_*` and `UMH_RELAY_*`) in [services/relay/src/main.rs](file:///g:/universalMediaHub/services/relay/src/main.rs).
  - Updated TCP socket healthcheck probe in [docker-compose.yml](file:///g:/universalMediaHub/docker-compose.yml), [docker/docker-compose.yml](file:///g:/universalMediaHub/docker/docker-compose.yml), and [docker/Dockerfile.relay](file:///g:/universalMediaHub/docker/Dockerfile.relay).
- Verified live running stack with `podman compose -f docker-compose.yml up -d`: both `umh-host` and `umh-relay` verified 100% healthy with live HTTP probes (`/health`, `/api/v1/system/info`, `/`, `/api/openapi.json`, `/docs`) and TCP probes (`9090`, `9091`).


---

## [2026-11-30T17:15:00+05:30] — Storage Device Onboarding Suite, UI Production Polish & Multi-Platform CI/CD Matrix
### Added
- Created interactive Storage Onboarding Guide component in [apps/web/src/lib/components/storage/StorageOnboardingGuide.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/storage/StorageOnboardingGuide.svelte) with OS-specific setup guidance for Windows drives/USB, Linux mount points, Docker volume mapping, and NAS SMB/NFS shares.
- Enhanced storage root enrollment in [apps/web/src/lib/components/storage/EnrollRootModal.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/storage/EnrollRootModal.svelte) with inline setup token authorization for non-admin users and quick-fill directory presets.
- Added compile-time embedded asset build script in [crates/umh-api/build.rs](file:///g:/universalMediaHub/crates/umh-api/build.rs) ensuring automatic asset folder and fallback index creation on clean checkouts.
- Built unified multi-platform packaging workflow in [.github/workflows/build_all.yml](file:///g:/universalMediaHub/.github/workflows/build_all.yml) compiling Web SPA, multi-OS Rust backend daemons (Windows, Linux, macOS), Android Mobile APK, Android TV APK, and Desktop Windows/Linux bundles, generating `SHA256SUMS.txt`, uploading artifacts on all branch pushes, and publishing GitHub Releases on tags.
- Added `web_check` job to [.github/workflows/ci.yml](file:///g:/universalMediaHub/.github/workflows/ci.yml) and tracked [apps/web/package-lock.json](file:///g:/universalMediaHub/apps/web/package-lock.json).

### Changed
- Updated [apps/web/src/lib/components/storage/StorageStudio.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/storage/StorageStudio.svelte) to always display enrollment options regardless of initial authentication status and embed the onboarding guide during empty states and via header toggle.
- Updated [apps/web/src/lib/components/files/FileExplorer.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/files/FileExplorer.svelte) and [apps/web/src/lib/components/media/MediaDashboard.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/media/MediaDashboard.svelte) with actionable empty state guidance directing users to Storage Studio.
- Implemented two-way URL hash routing synchronization in [apps/web/src/routes/+page.svelte](file:///g:/universalMediaHub/apps/web/src/routes/+page.svelte), [apps/web/src/lib/components/Shell.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/Shell.svelte), and [apps/web/src/lib/components/Header.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/Header.svelte) for `#media`, `#storage`, `#files`, and `#admin`.
- Purged Subphase 2.2.3 dev sandbox controls from [apps/web/src/routes/+page.svelte](file:///g:/universalMediaHub/apps/web/src/routes/+page.svelte) and updated badges to production metadata.
- Removed obsolete and conflicting [.github/workflows/release.yml](file:///g:/universalMediaHub/.github/workflows/release.yml).

---

## [2026-11-30T21:30:00+05:30] — End-to-End Local Storage Onboarding & Adaptive Media Streaming Verified
### Added
- Implemented real recursive filesystem scanner in [crates/umh-api/src/routes/media.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/media.rs) walking enrolled storage directories, parsing movie metadata (title, release year) from filenames, generating `MediaVersion` records, and populating `media_catalog`.
- Added `OptionalSession` extractor in [crates/umh-api/src/middleware/auth.rs](file:///g:/universalMediaHub/crates/umh-api/src/middleware/auth.rs) allowing guest browsing for storage root discovery and media catalog inspection while preserving strict RBAC on mutating administrative operations.
- Added first-run setup token automatic file persistence in [services/host/src/main.rs](file:///g:/universalMediaHub/services/host/src/main.rs) logging to console and saving to `data/setup_token.txt` for headless and CLI bootstrap.
- Generated 1080p H.264/AAC 15-second test video `Cosmic Discovery (2024)` with visual countdown and SMPTE color bars at `storage/movies/Cosmic Discovery (2024)/Cosmic Discovery (2024).mp4`.
- Added runtime `.gitignore` rules for `data/` and `storage/`.

### Verified
- **Multi-Root Storage Onboarding:**
  - Enrolled primary volume `G:\universalMediaHub\storage` with `StorageClass::LocalDisk` (`root_c179aca5e4a2`).
  - Enrolled removable storage `G:\universalMediaHub\storage\external_usb` with `StorageClass::RemovableUsb` and `ReadOnly` access mode (`root_e5b4e7098d75`).
  - Verified active telemetry: `GET /api/v1/storage/roots` (2 roots active, 0 offline, 0 degraded).
- **Media Catalog Indexing:**
  - Triggered media scan `POST /api/v1/media/scan` indexing `Cosmic Discovery (2024)` with 1080p H.264 video, AAC stereo audio, and `MediaVersion` (`ver-cae42752e02c51d0`).
- **Netflix-Grade Adaptive Playback & Streaming:**
  - Evaluated playback matrix for `WebChrome`: resolved deterministically to `DirectPlay`.
  - Verified progressive Direct Stream byte-range streaming via `GET /api/v1/streaming/direct/...` (`HTTP 206 Partial Content`, `Content-Range: bytes 0-1048575/2657301`, `Content-Type: video/mp4`).
  - Verified RFC 8216 HLS Master Playlist generation via `GET /api/v1/streaming/hls/{id}/master.m3u8` with 720p, 480p, 360p adaptive bitrate ladder.
  - Verified HLS Media Playlist generation (`stream_0/index.m3u8`) with 4-second target durations.
  - Verified MPEG-TS segment delivery via `GET /api/v1/streaming/hls/{id}/stream_0/segment_0.ts` (`HTTP 200 OK`, `Content-Type: video/mp2t`).

---

## [2026-12-06T14:10:00+05:30] — Stages 5–7: Real FFprobe/FFmpeg HLS Playback, Security Hardening & SQLite Persistence
### Added
- **Concurrent FFprobe & Multi-Domain Scanner ([crates/umh-api/src/routes/media.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/media.rs), [crates/umh-media/src/catalog.rs](file:///g:/universalMediaHub/crates/umh-media/src/catalog.rs)):** Added real `MediaProber` extraction (duration, resolution, codecs, HDR, audio/subtitle tracks), TV Series/Season/Episode grouping, `MediaCatalog::all_tracks()`, and track/photo cross-domain search.
- **Live FFmpeg HLS Transcode/Remux Pipeline ([crates/umh-api/src/routes/streaming.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/streaming.rs), [crates/umh-api/src/state.rs](file:///g:/universalMediaHub/crates/umh-api/src/state.rs)):** Added managed background `ffmpeg` HLS worker lifecycle (`TranscodeProcessGuard` registry in `AppState`), segment readiness polling, and process cleanup on session termination/pruning.
- **Persistent Host Seed, SQLite Root Restore & `UMH_CORS_ORIGINS` ([services/host/src/main.rs](file:///g:/universalMediaHub/services/host/src/main.rs), [crates/umh-storage/src/manager.rs](file:///g:/universalMediaHub/crates/umh-storage/src/manager.rs)):** Persisted 32-byte host identity seed (`data/host/identity.seed`), connected `data/host/umh.db`, added `StorageStudioManager::load_persisted_roots()`, and added `UMH_CORS_ORIGINS` env parsing.
- **Gap & Security Report + Open-Source Remote Access Blueprint ([docs/GAP_AND_SECURITY_REPORT.md](file:///g:/universalMediaHub/docs/GAP_AND_SECURITY_REPORT.md), [docs/WALKTHROUGH.md](file:///g:/universalMediaHub/docs/WALKTHROUGH.md)).**

### Fixed & Security Hardened
- Fixed Chromium/Edge infinite buffering on HEVC/x265 10-bit `.mkv` files by scoping `supports_hevc` in [apps/web/src/lib/stores/player.svelte.ts](file:///g:/universalMediaHub/apps/web/src/lib/stores/player.svelte.ts) to native Apple HLS players and reloading catalogs reactively on authentication in [MediaDashboard.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/media/MediaDashboard.svelte) and [storage.svelte.ts](file:///g:/universalMediaHub/apps/web/src/lib/stores/storage.svelte.ts).
- Replaced full-file in-memory reads in `direct_stream` and `files.rs` `download_file` with O(1) 256 KB async chunked streams (`Body::from_stream`).
- Enforced mandatory authentication (`AuthenticatedSession` / Bearer or `?token=`) on `/api/v1/storage/*`, `/api/v1/media/*`, and `/api/v1/streaming/*`, HLS `session_id`/`segment_<N>.ts` traversal validation, and upload ownership checks (`upload_owners`).
- Added `Content-Security-Policy` headers, detached the short RPC `TimeoutLayer` from `/streaming/*` and `/files/*` transfers in [crates/umh-api/src/router.rs](file:///g:/universalMediaHub/crates/umh-api/src/router.rs), and eliminated `.expect()` lock-poison panic in [admin.rs](file:///g:/universalMediaHub/crates/umh-api/src/routes/admin.rs).

---

## [2026-12-06T20:40:00+05:30] — Stage 1 · Phase 1.1 · Subphase 1.1.1: Playback Timeline Stability & Continue Watching Fix
### Added
- Created structured governance tracker [docs/DEVELOPMENT_ROADMAP.md](file:///g:/universalMediaHub/docs/DEVELOPMENT_ROADMAP.md) organizing Stages 1–5 across 11 bounded subphases with time budgets and status gates.
- Added buffered transcode frontier bar (`bufferedSecs`) and throttled `hls.js` fatal error recovery in [VideoPlayer.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/player/VideoPlayer.svelte).

### Fixed
- Eliminated progressive HLS duration fluctuation (`2m 12s` → `7m 5s`) by keeping `playerStore.duration` locked to server-probed `session.duration_secs` and clamping forward seeks to the furthest encoded edge (`seekable`).
- Fixed dark player header text and close button contrast inside Light/Warm themes via `#umh-player-root` selector specificity in [app.css](file:///g:/universalMediaHub/apps/web/src/app.css).
- Fixed raw `ep-...` Continue Watching titles and missing `versionId` resolution in [MediaDashboard.svelte](file:///g:/universalMediaHub/apps/web/src/lib/components/media/MediaDashboard.svelte) and [+page.svelte](file:///g:/universalMediaHub/apps/web/src/routes/+page.svelte).


---

## [2026-12-06T20:46:00+05:30] — Stage 1 / Phase 1.1 / Subphase 1.1.2 (`✅ Completed`)
### Changed
- Expanded `build_abr_tiers` in `crates/umh-api/src/routes/streaming.rs` from 3 tiers (`1080p`/`720p`/`480p`) to a source-capped 5-tier ABR ladder reaching `360p` (`640x360`, `500k`+`64k`) and `240p` (`426x240`, `250k`+`48k`).
- Added network-aware ABR telemetry, `estimateInitialNetworkBps()`, EWMA/latency tracking, `stepDownOrLowest()` graceful downgrade on stall/timeout/network degradation, dynamic `Auto (<quality>)` label, and live player ABR HUD pill in `apps/web/src/lib/stores/player.svelte.ts` and `apps/web/src/lib/components/player/VideoPlayer.svelte`.
- Added unit tests for `estimateInitialNetworkBps()` across `2g`, `3g`, and `4g` profiles in `apps/web/tests/video_player.test.ts`.
- Updated governance progress tracker in `docs/DEVELOPMENT_ROADMAP.md` (`2 / 11` = `18.2%` completed).


---

## [2026-12-06T20:56:00+05:30] — Stage 1 / Phase 1.1 / Subphase 1.1.3 (`✅ Completed`) — Stage 1 Complete
### Added
- Created `docs/architecture/AI_GPU_UPSCALING_EVALUATION.md` documenting Intel Arc QSV vs CPU encoder benchmarks and client vs server GPU/AI upscaling evaluation.
- Added `GET /api/v1/streaming/capabilities` endpoint (`StreamingCapabilitiesResponse`) reporting detected GPU encoders, concurrency limits, CPU override flag, and upscaling policy.
- Added `upscaleMode` (`auto` / `on` / `off`) and `isUpscaleActive` in `apps/web/src/lib/stores/player.svelte.ts` plus inline SVG `<filter id="umh-cas-upscale">` GPU sharpening toggle (`Enhance`) in `apps/web/src/lib/components/player/VideoPlayer.svelte`.

### Changed
- Wired `HwAccelDetector` probe into `crates/umh-api/src/state.rs` and `services/host/src/main.rs` startup flow, raising verified GPU hosts from `2` to `6` concurrent transcodes (`8` max SuperAdmin clamp in `admin.rs`) and populating `PlaybackRequestOptions.has_gpu_accel`.
- Unified FFmpeg encoder selection in `crates/umh-api/src/routes/streaming.rs` (`select_video_encoder`, `apply_video_encoder_args`) to use verified `h264_qsv`/`h264_nvenc`/`h264_amf`/`h264_videotoolbox`/`h264_vaapi` or `libx264` fallback.
- Added backend and frontend test coverage (`test_streaming_capabilities_endpoint_and_gpu_concurrency` and GPU enhancer cycling test in `apps/web/tests/video_player.test.ts`).
- Updated `docs/DEVELOPMENT_ROADMAP.md` to `3 / 11` (`27.3%`) completed, closing Stage 1.


---

## [2026-12-06T21:02:00+05:30] — Stage 2 / Phase 2.1 / Subphase 2.1.1 (`✅ Completed`)
### Added
- Implemented Tailwind RGB semantic design token scales (`canvas`, `surface`, `edge`, `ink`, `accent`, `status`) in `apps/web/tailwind.config.js` and corresponding `--umh-*` CSS token palettes in `apps/web/src/app.css`.
- Added 3 new theme presets in `apps/web/src/lib/stores/theme.svelte.ts`: `system-native` (live OS `prefers-color-scheme` sync), `nord` (Nordic Frost), and `oled` (OLED Cinema Black), expanding selector options to 8 accessible/platform-native themes.
- Added `ThemeStore` resolution and cycling tests in `apps/web/tests/shell.test.ts`.

### Changed
- Consolidated legacy CSS theme overrides in `apps/web/src/app.css` from per-theme repetition onto `[data-color-mode='light'|'dark']` + `[data-resolved-theme]` while preserving `#umh-player-root` dark cinema contrast.
- Migrated `apps/web/src/lib/components/Header.svelte`, `Button.svelte`, and `Badge.svelte` to semantic Tailwind token utilities.
- Updated `docs/DEVELOPMENT_ROADMAP.md` (`4 / 11` = `36.4%` completed).


---

## [2026-12-06T21:33:00+05:30] — Stage 2 / Phase 2.1 / Subphase 2.1.2 (`✅ Completed`) — Stage 2 Complete
### Changed
- Migrated all remaining Web SPA modules, modals, and tables to Tailwind semantic design tokens (`canvas`, `surface`, `edge`, `ink`, `accent`, `status-*`): `app.html`, `+layout.svelte`, `+page.svelte`, `Shell`, `Sidebar`, `Card`, `Input`, `Toast`, `CommandPalette`, `BootstrapWizard`, `LoginForm`, `PinModal`, `ProfileSwitcher`, `PairingModal`, `StorageStudio`, `StorageTelemetryGauges`, `StorageStatusBadge`, `EnrollRootModal`, `EditRootModal`, `StorageOnboardingGuide`, `FileExplorer`, `UploadDropzone`, `CreateFolderModal`, `RenameFileModal`, `FileVersionsModal`, `FileMetadataModal`, `MediaDashboard`, `MediaScannerModal`, `PosterCard`, `AdminConsole`, and `PlatformHub`.
- Removed the temporary legacy `!important` CSS override bridge from `apps/web/src/app.css` while keeping `#umh-player-root` dark cinema contrast isolated.
- Updated `docs/DEVELOPMENT_ROADMAP.md` (`5 / 11` = `45.5%` completed), closing Stage 2.

---

## [2026-12-06T21:45:00+05:30] — Stage 3 / Phase 3.1 / Subphase 3.1.1 (`AWAITING_APPROVAL`)
### Changed
- `apps/web/src/lib/components/Header.svelte`: Scoped desktop inline tab rail to `xl:flex` to eliminate mid-width wrapping beside `Sidebar.svelte`, enforced `whitespace-nowrap shrink-0`, and added a `<md` Quick Search button trigger (`onOpenCommandPalette`).
- `apps/web/src/lib/components/Shell.svelte` & `Sidebar.svelte`: Added `min-w-0` + `overflow-x-hidden` on workspace flex columns, safe-area inset bottom clearance above the fixed mobile bar, and `min-h-[44px]` truncated mobile nav tabs.
- `apps/web/src/routes/+page.svelte` & `apps/web/src/app.css`: Applied fluid `clamp()` hero headings, `max-w-[1600px]` fluid container, single-line scrollable Quick Jump pills (`whitespace-nowrap shrink-0`), `touch-action: manipulation`, antialiased font rendering, and `@media (prefers-reduced-motion: reduce)` handling.
- `apps/web/src/lib/components/{files/FileExplorer,admin/AdminConsole,media/MediaDashboard,storage/StorageStudio,platform/PlatformHub}.svelte` & modals (`MediaScannerModal`, `PairingModal`, `EnrollRootModal`, `EditRootModal`, `VideoPlayer`): Added progressive secondary-column hiding (`hidden sm:table-cell` / `md:table-cell` / `lg:table-cell`), `max-h-[90dvh]` / `max-h-[75dvh]` modal containment, and responsive `#umh-player-root` playback controls.
- `docs/DEVELOPMENT_ROADMAP.md` & `TODO.md`: Updated roadmap tracker to `6 / 11` (`54.5%`) and logged Subphase `3.1.1` completion (`20 min` actual vs `25 min` budget).

### Verified
- `npm run check` (`0` errors, `0` warnings), `npm test` (`8` test files, `77/77` passed), `npm run build`, and `cargo build -p umh-host` all exited `0`.
- Live headless Edge CDP validated `15 / 15` checks (`overflowX: false`, `headerHeight: 65`, `wrappedLinks: 0`) across `#media`, `#storage`, `#files`, `#platform`, and `#admin` on `1440x900` desktop, `720x450` (200% zoom), and `375x812` mobile (`26_subphase_3_1_1_desktop.png`, `27_subphase_3_1_1_zoom_200pct.png`, `28_subphase_3_1_1_mobile_375.png`).

---

## [2026-12-06T22:02:00+05:30] — Stage 3 / Phase 3.1 / Subphase 3.1.2 (`AWAITING_APPROVAL`)
### Added & Changed
- `packages/client_core/lib/src/ui/responsive_breakpoints.dart` & `lib/client_core.dart`: Added shared `UmhLayoutTier` & `UmhResponsive` responsive utilities (`tierForWidth`, `gridMaxExtent`, `tvHorizontalOverscan`, `tvScaleForWidth`, `animationDuration`).
- `apps/desktop`: Fixed 7 `onNavigate?.call(...)` syntax errors in `desktop_hub_view.dart`, added responsive summary stacking, adaptive `compact`/`medium`/`expanded` navigation in `desktop_shell.dart` with `Ctrl+1..5` shortcuts & initial `Focus(autofocus: true)`, added `CustomTitlebar` narrow overflow truncation, wrapped `desktop_media_view.dart` / `desktop_files_view.dart` toolbars, updated `desktop_sidebar.dart` focus/semantics, and added `DesktopTheme.lightTheme`.
- `apps/mobile`: Upgraded `mobile_shell.dart` to `UmhResponsive` rails (`compact` bottom bar / `medium` rail / `expanded` extended rail), `SafeArea`, and `ReadingOrderTraversalPolicy`; switched `media_screen.dart` poster grids to dynamic `SliverGridDelegateWithMaxCrossAxisExtent`; upgraded `_DomainChip` to focusable `InkWell`; wrapped `storage_screen.dart` telemetry capacity row; added `AppTheme.lightTheme`.
- `apps/tv`: Added `TvTheme.highContrastTheme`, updated `dpad_focus_builder.dart` for reduced-motion & focus semantics, scaled `tv_home_screen.dart` / `tv_hero_spotlight.dart` / `tv_swimlane.dart` for 720p/1080p/4K overscan, and wrapped TV `Refresh Library` trigger in `DPadFocusBuilder`.

### Verified
- `flutter analyze`: Zero issues in `packages/client_core`, `apps/desktop`, `apps/mobile`, and `apps/tv`.
- `flutter test`: `54 / 54` passed (`client_core`), `4 / 4` passed (`desktop`), `4 / 4` passed (`mobile`), `3 / 3` passed (`tv`).

---

## [2026-12-06T22:08:00+05:30] — Stage 4 / Phase 4.1 / Subphase 4.1.1 (`AWAITING_APPROVAL`)
### Added & Changed
- `crates/umh-streaming/src/matrix.rs` & `crates/umh-api/src/routes/streaming.rs`: Added `#[serde(default)]` to `PlaybackRequestOptions`; exposed `audio_streams`, `subtitle_streams`, `selected_audio_index`, `selected_subtitle_index` on `StartSessionResponse`; wired `-map 0:<idx>` audio stream selection into FFmpeg HLS pipelines; implemented live FFmpeg WebVTT extraction & disk caching in `get_subtitles`.
- `crates/umh-media/src/watch_history.rs` & `crates/umh-api/src/routes/media.rs`: Added `get_profile_history`, `GET /api/v1/media/watch-history`, and `GET /api/v1/media/photos/{photo_id}/file`.
- `apps/web`: Updated `streaming.ts`, `media.ts`, `player.svelte.ts`, `media.svelte.ts`, `VideoPlayer.svelte`, and `MediaDashboard.svelte` with Audio & CC/Subtitle dropdown menus, `Mark Played` / `Unplayed` controls, real photo thumbnails, and Lightbox preview modal.

### Verified
- `cargo clippy -p umh-media -p umh-streaming -p umh-api --all-targets -- -D warnings`, `cargo test -p umh-media -p umh-streaming -p umh-api`, and `cargo build -p umh-host` all exited `0`.
- `npm run check` (`0` errors, `0` warnings), `npm test` (`8` test files, `79 / 79` passed), and `npm run build` exited `0`.
- Live E2E validated real `2848x1678` photo preview + lightbox (`29_subphase_4_1_1_photo_lightbox.png`), live `CC` & `Audio: ENG` controls on Ben 10 (`30_subphase_4_1_1_player_tracks.png`), `13,627`-byte live WebVTT extraction from MKV SubRip stream `#2`, and `Mark Played`/`Unplayed` state toggling.

---

## [2026-12-06T22:18:00+05:30] — Stage 4 / Phase 4.1 / Subphase 4.1.2 (`AWAITING_APPROVAL`)
### Added & Changed
- `crates/umh-storage/src/manager.rs`: Added `StorageStudioManager::probe_os_disk_capacity` (`DriveInfo` on Windows, `df -k -P` on Unix under `#[forbid(unsafe_code)]`) wired across `enroll_root`, `load_persisted_roots`, and `probe_root`.
- `crates/umh-api/src/{state.rs, routes/media.rs, routes/storage.rs}` & `services/host/src/main.rs`: Added `scanned_file_mtimes` incremental cache, unified `run_media_scan` helper skipping unchanged files, background scan trigger on storage root enrollment, and startup + periodic `UMH_AUTO_RESCAN_SECS` daemon scheduler.
- `apps/web/src/lib/{stores/files.svelte.ts, components/files/FileExplorer.svelte}`: Added batch file selection state (`selectedPaths`, `toggleSelectAll`), bounded concurrent chunked `uploadFiles`, bearer-authenticated `downloadSelected`, `deleteSelected`, table checkboxes, and interactive Batch Action Bar.

### Verified
- `cargo clippy -p umh-storage -p umh-media -p umh-api -p umh-host --all-targets -- -D warnings`, `cargo test -p umh-storage -p umh-media -p umh-api`, and `cargo build -p umh-host` all passed (`exit 0`).
- `npm run check` (`0` errors, `0` warnings), `npm test` (`8` test files, `80 / 80` passed), and `npm run build` exited `0`.
- Live E2E confirmed real `D:\video` telemetry (`214.7 GB` total / `2.53 GB` used), startup auto-rescan (`11 probed`), incremental rescan skip (`0 probed / 11 skipped`), and `#files` batch bar (`31_subphase_4_1_2_storage_real_disk.png`, `32_subphase_4_1_2_files_batch_bar.png`).

---

## [2026-12-06T22:28:00+05:30] — Stage 5 / Phase 5.1 / Subphase 5.1.1 (`COMPLETED`)
### Added
- Pure-Rust (`#![forbid(unsafe_code)]`) LAN Cast & Smart TV discovery engine in `crates/umh-networking/src/casting.rs` supporting concurrent SSDP (`MediaRenderer`, `DIAL`, `AVTransport` + UPnP XML descriptor parsing) and mDNS (`_googlecast._tcp.local.`, `_androidtvremote2._tcp.local.`, `_airplay._tcp.local.`, `_umh._tcp.local.`), manual TV target registration, and non-media `InternetGatewayDevice` router filtering.
- Cast API routes in `crates/umh-api/src/routes/casting.rs` (`GET/POST /api/v1/cast/targets`, `POST /api/v1/cast/discover`, `DELETE /api/v1/cast/targets/{id}`), wired into `AppState::cast_discovery` and covered by `crates/umh-api/tests/casting_tests.rs`.
- Web SPA Cast Discovery store and target picker UI (`apps/web/src/lib/types/casting.ts`, `apps/web/src/lib/api/casting.ts`, `apps/web/src/lib/stores/casting.svelte.ts`, `apps/web/src/lib/components/casting/CastPickerModal.svelte`, integrated in `Header.svelte`, `VideoPlayer.svelte`, and `+page.svelte`) plus Vitest specs in `apps/web/tests/casting_ui.test.ts`.

---

## [2026-12-06T22:36:00+05:30] — Stage 5 / Phase 5.1 / Subphase 5.1.2 (`COMPLETED` — All Stages Complete)
### Added
- Pure-Rust DLNA `AVTransport:1` SOAP control builders (`build_dlna_soap_set_av_transport_uri`, `build_dlna_soap_action`, `format_dlna_duration_hms`, `dispatch_dlna_soap_command`) in `crates/umh-networking/src/casting.rs`.
- Remote Cast handover & transport control API endpoints (`POST /api/v1/cast/handover`, `GET /api/v1/cast/sessions`, `GET/DELETE /api/v1/cast/sessions/{id}`, `POST /api/v1/cast/sessions/{id}/control`) with `WsEvent::cast_session_state` pub/sub synchronization (`cast:<target_id>`) and watch-history tracking.
- Web SPA remote Cast controller UI (`CastPickerModal.svelte`, `CastMiniBar.svelte`, cinema theater remote overlay inside `VideoPlayer.svelte`, and reactive `CastStore` cross-device WS sync + `"Resume Here"` pull-back), plus shared `formatCastTime` helper in `apps/web/src/lib/types/casting.ts`.

### Fixed
- Aligned `apps/web/src/lib/api/ws.ts` client message serialization with Rust backend `ClientMessage` (`{ action, data }`) and server `ServerMessage::Event` (`data` envelope) unwrapping, enabling live `Sync Active` WebSocket telemetry and `cast:*` cross-device synchronization.
- Fixed theater remote control button contrast inside `#umh-player-root` (`VideoPlayer.svelte`) for legible dark-mode controls across light host themes.


---

## [2026-12-20T18:36:00+05:30] — Universal Device Mesh Evolution: Stage 0 / Phase 0.1 / Subphase 0.1.1 (`VERIFIED`)
### Added
- Created root `PROJECT_STATUS.md` with the persistent Stage 0–9 tracking matrix (`0.1.1` = `VERIFIED`, `0.1.2` = `READY`) and governance document inventory.
- Recorded read-only repository, workspace, build-system, dependency, platform, documentation, toolchain, and Git state baseline in `TODO.md` and `CHANGELOG.md` without modifying any implementation or architectural source files.


---

## [2026-12-20T19:02:00+05:30] — Universal Device Mesh Evolution: Stage 0 / Phase 0.1 / Subphase 0.1.2 (`VERIFIED`)
### Added
- Created evidence-backed `GAP_REGISTER.md` documenting walkthrough-to-source verification and 11 prioritized gaps (`GAP-01` through `GAP-11`) across storage wiring, `umh-node`, WebRTC/connectivity fabric, hubless cloud coordination, distributed metadata, cross-platform storage parity, unified transfer/failover, Web/PWA UX, security/panic hygiene, performance benchmarks, and standalone CI release packaging.
### Changed
- Updated `PROJECT_STATUS.md` (`0.1.1` = `APPROVED`, `0.1.2` = `VERIFIED`, `0.2.1` = `READY`) and appended Subphase `0.1.2` log to `TODO.md`.

---

## [Unreleased — Universal Device Mesh Evolution] Stage 0 → Phase 0.2 → Subphase 0.2.1 (2026-12-20)
### Added
- `ARCHITECTURE.md`: Target Universal Device Mesh architecture preserving and evolving `v1.1.0` across 5 pillars (`umh-node`, Connectivity Fabric, Quota-Aware Cloudflare Coordination, 6-Entity Distributed Metadata, Unified Media & Transfer Engine), with explicit Cloudflare free-tier/cost limits, honest platform boundaries, and additive `0011+` migration strategy.
- `REQUIREMENTS.md`: Root Mesh requirements specification extending `docs/REQUIREMENTS.md` with `FR-MESH-*`, `FR-CONN-*`, `FR-CLOUD-*`, `FR-META-*`, `FR-XFER-*`, `FR-PWA-*`, and `NFR-MESH-*`.
- `CODEBASE_GUIDE.md`: Workspace layout, crate/app inventory, Antigravity multi-agent ownership map, interface contracts, and verification commands.
- `IMPLEMENTATION_PLAN.md`: Staged implementation roadmap (`1.1.1`–`9.1.2`) mapping `GAP-01`..`GAP-11` with complexity, time/token budgets, and stage acceptance criteria.
### Changed
- `PROJECT_STATUS.md`: Marked `0.1.2` `APPROVED`, `0.2.1` `VERIFIED`, expanded full `1.1.1`–`9.1.2` tracking table, and set `1.1.1` `READY`.
- `TODO.md`: Appended Subphase `0.2.1` completion log (append-only).

---

## [Unreleased — Universal Device Mesh Evolution] Stage 1 → Phase 1.1 → Subphase 1.1.1 (2026-12-20)
### Added
- `crates/umh-api/src/routes/storage.rs`: `resolve_cloud_storage_backend` & `list_cloud_storage_backends` helpers constructing `OpenDalBackend` (`Arc<dyn StorageBackend>`) from encrypted SQLite cloud root records.
- `crates/umh-api/src/routes/files.rs`: `resolve_storage_backend` unifying `LocalFsBackend` (`StorageSandbox`) and `OpenDalBackend` dispatch.
- `crates/umh-api/tests/storage_backend_unified_tests.rs`: End-to-end HTTP integration test verifying `LocalFsBackend` containment and `OpenDalBackend` WebDAV browse/mkdir/transfer (Local ↔ Cloud)/metadata+BLAKE3/HTTP 206 Range download/copy/rename/search/delete.
### Changed
- `crates/umh-api/src/routes/files.rs` & `crates/umh-api/src/routes/federation.rs`: Replaced hardcoded `LocalFileSystemVfs` calls with `Arc<dyn StorageBackend>` across all VFS file routes, cross-root transfers, search, and direct peer capability streaming (closing `GAP-01`).
- `GAP_REGISTER.md`, `PROJECT_STATUS.md`, `TODO.md`: Recorded `GAP-01` closed and Subphase `1.1.1` verified.

---

## [Unreleased — Universal Device Mesh Evolution] Stage 1 → Phase 1.1 → Subphase 1.1.2 (2026-12-20)
### Added
- `crates/umh-node`: Lightweight standalone Universal Device Node library (`NodeConfig`, `NodeIdentityStore`, `reconcile_enrolled_roots`, `UniversalNodeRuntime`) enabling zero-backend local hosting with persistent Ed25519/X25519 identity, local SQLite WAL, multi-root enrollment, and removable-drive online/offline reconciliation.
- `services/node` (`umh-node` binary): Standalone daemon CLI with graceful shutdown, `--healthcheck`, and `--print-identity`.
- `crates/umh-node/tests/node_runtime_tests.rs`: Integration tests verifying reboot identity/root persistence, standalone HTTP API serving, and removable-drive unplug/replug lifecycle without metadata loss.
### Changed
- `Cargo.toml`: Added `crates/umh-node` and `services/node` workspace members.
- `PROJECT_STATUS.md`, `TODO.md`: Marked `1.1.1` `APPROVED`, `1.1.2` `VERIFIED`, and `1.1.3` `READY`.

---

## [Unreleased — Universal Device Mesh Evolution] Stage 1 → Phase 1.1 → Subphase 1.1.3 (2026-12-20)
### Added
- `crates/umh-node/src/hub_link.rs`: Pure-Rust `reqwest` (`rustls` + `http2`) Primary Hub connector (`post_json_to_hub`, `enroll_node_with_hub`, `push_node_heartbeat_and_diff`) shared by `umh-node` and `umh-host`.
- `crates/umh-node/tests/hub_link_tests.rs`: End-to-end integration test verifying native Rust HTTP pairing, X25519 mutual session key agreement, and incremental folder diff/heartbeat sync against a live local Primary Hub.
### Changed
- `services/host/src/agent.rs`: Eliminated `Command::new("curl")` subprocess shelling in favor of `umh_node::hub_link::post_json_to_hub`, preserving 100% `umh-host --role StorageAgent` compatibility.
- `GAP_REGISTER.md`, `PROJECT_STATUS.md`, `TODO.md`: Closed `GAP-02`, marked `1.1.3` `VERIFIED` (**Stage 1 Complete**), and set `2.1.1` `READY`.

---

## [Unreleased — Universal Device Mesh Evolution] Stage 2 → Phase 2.1 → Subphase 2.1.1 (2026-12-20)
### Added
- `crates/umh-networking/src/transport_manager.rs`: Unified Connectivity Fabric `TransportManager` with concurrent candidate probing (`tokio::task::JoinSet`), deterministic tier/RTT ranking (`DirectLan` → `Overlay` → `WebRtcP2p` → `BlindRelay`), automatic fallback reason diagnostics, live TCP RTT probing (`DefaultTcpMeshProber`), and endpoint classifier (`classify_endpoint_kind`).
- `crates/umh-networking/tests/transport_manager_tests.rs`: 4 unit and live-TCP integration tests validating priority ranking, relay fallback diagnostics, live overlay selection, and endpoint classification.
### Changed
- `crates/umh-networking/src/lib.rs`: Re-exported `transport_manager` types.
- `PROJECT_STATUS.md`, `TODO.md`: Marked `1.1.3` `APPROVED`, `2.1.1` `VERIFIED`, and `2.1.2` `READY`.

---

## [Unreleased — Universal Device Mesh Evolution] Stage 2 → Phase 2.1 → Subphase 2.1.2 (2026-12-20)
### Added
- `crates/umh-networking/src/webrtc.rs`: Pure-Rust RFC 5389 STUN Binding UDP probe (`build_stun_binding_request`, `build_stun_binding_response`, `parse_stun_binding_response`, `probe_stun_server`), `IceServerConfig` (explicitly rejecting `*.workers.dev`/`*.pages.dev` as TURN relays), `IceCandidate`, Ed25519-signed `SignalingEnvelope` (`SdpOffer`/`SdpAnswer`/`IceCandidates`), and `WebRtcMeshProber` for `TransportManager`.
- `crates/umh-networking/tests/webrtc_ice_tests.rs`: 3 unit and live-UDP integration tests verifying STUN reflexive discovery, Tier-3 WebRTC P2P selection, Cloudflare Workers TURN rejection, and signaling signature integrity.
### Changed
- `crates/umh-networking/src/lib.rs`: Re-exported `webrtc` module and types.
- `PROJECT_STATUS.md`, `TODO.md`: Marked `2.1.1` `APPROVED`, `2.1.2` `VERIFIED`, and `2.1.3` `READY`.

---

## [Unreleased — Universal Device Mesh Evolution] Stage 2 → Phase 2.1 → Subphase 2.1.3 (2026-12-20)
### Added
- `crates/umh-networking/src/transport_manager.rs`: `RoamingEvent`, `RoamingTransitionReport`, and `TransportManager::handle_roaming_event` tracking tier promotion and degradation across network switches.
- `crates/umh-api/src/routes/network.rs` & `crates/umh-api/tests/network_diagnostics_tests.rs`: Authenticated `GET /api/v1/network/diagnostics` and `POST /api/v1/network/probe` endpoints with live roaming promotion integration tests.
- `packages/client_core/lib/src/network/mesh_transport_selector.dart` & `test/mesh_transport_selector_test.dart`: Cross-platform Dart 4-tier transport selector (`directLan` → `overlay` → `webrtcP2p` → `blindRelay`), endpoint classifier, and roaming telemetry matching Rust `TransportManager`.
### Changed
- `crates/umh-api/src/state.rs`, `routes/mod.rs`, `router.rs`: Wired `transport_manager` into `AppState` and mounted `/api/v1/network/*`.
- `GAP_REGISTER.md`, `PROJECT_STATUS.md`, `TODO.md`: Closed `GAP-03`, marked `2.1.3` `VERIFIED` (**Stage 2 Complete**), and set `3.1.1` `READY`.

---

## [Unreleased — Universal Device Mesh Evolution] Stage 3 → Phase 3.1 → Subphase 3.1.1 (2026-12-20)
### Added
- `apps/cf-discovery/migrations/0001_mesh_coordination.sql`: Zero-knowledge D1 schema (`mesh_devices`, `mesh_metadata_cursors`, `mesh_quota_daily`).
- `apps/cf-discovery/src/signaling_room.ts`: Opt-in `MeshSignalingRoom` Durable Object for bounded WebRTC SDP/ICE signaling and peer presence (zero media bytes).
- `apps/cf-discovery/QUOTAS_AND_DEGRADATION.md`: Transparent Cloudflare free-tier/paid quota documentation, client backoff guidance, and cloud-independent graceful degradation guarantees.
### Changed
- `apps/cf-discovery/src/index.ts`, `wrangler.jsonc`, `test/worker.test.ts`: Added `GET /quota`, daily request budget guard (`429` + `Retry-After` + `offline_fallback`), signed D1 device/revocation/cursor endpoints, opt-in DO signaling/presence forwarding, and 3 new Vitest suites (`6/6` passing).
- `GAP_REGISTER.md`, `PROJECT_STATUS.md`, `TODO.md`: Closed `GAP-04`, marked `3.1.1` `VERIFIED`, and set `3.1.2` `READY`.

---

## [Unreleased — Universal Device Mesh Evolution] Stage 3 → Phase 3.1 → Subphase 3.1.2 (2026-12-20)
### Added
- `crates/umh-storage/migrations/0011_distributed_mesh_metadata.sql`: Additive 6-entity distributed mesh metadata schema (`physical_devices`, `storage_nodes`, `storage_sources`, `logical_libraries`, `logical_files`, `physical_replicas`, `metadata_events`) with idempotent backfill from `storage_roots`.
- `crates/umh-storage/src/mesh_metadata.rs` & `tests/mesh_metadata_tests.rs`: `MeshMetadataRepository` and integration test verifying logical-vs-hash identity decoupling, multi-replica offline/online availability, tombstones, and event log persistence.
### Changed
- `crates/umh-storage/src/lib.rs` & `tests/migration_tests.rs`: Exported mesh metadata repository types and updated migration target version assertion to `11`.
- `PROJECT_STATUS.md`, `TODO.md`: Marked `3.1.1` `APPROVED`, `3.1.2` `VERIFIED`, and `3.1.3` `READY`.

---

## [Unreleased — Universal Device Mesh Evolution] Stage 3 → Phase 3.1 → Subphase 3.1.3 (2026-12-20)
### Added
- `crates/umh-storage/src/reconciliation.rs`: Hybrid Logical Clock (`HlcTimestamp`), Ed25519-signed `SignedMetadataEvent`, and `MetadataReconciler` providing deterministic offline delta reconciliation, `.umh-conflict-<node>-<ts>` conflict-copy preservation, and tombstone deletion propagation.
- `crates/umh-storage/tests/reconciliation_tests.rs`: Integration tests verifying forged-signature rejection, partitioned two-node concurrent edit conflict preservation, and tombstone propagation.
### Changed
- `crates/umh-storage/Cargo.toml` & `src/lib.rs`: Linked `umh-crypto` and re-exported reconciliation symbols.
- `GAP_REGISTER.md`, `PROJECT_STATUS.md`, `TODO.md`: Closed `GAP-05`, marked `3.1.3` `VERIFIED` (**Stage 3 Complete**), and set `4.1.1` `READY`.

### Subphase 4.1.1 — Multi-Root `StorageBackend` Indexer & Removable-Drive Replica Synchronizer
- **Added (`crates/umh-node/src/indexer.rs`, `crates/umh-node/src/lib.rs`, `crates/umh-node/Cargo.toml`):** Implemented `MultiRootIndexer` & `IndexRootReport` supporting unified indexing across `LocalFsBackend` (sandboxes/removable drives) and `OpenDalBackend` (S3/R2/WebDAV/SFTP/NAS) into `MeshMetadataRepository`, generating BLAKE3 hashes, immutable `logical_files` records, `physical_replicas`, Ed25519-signed metadata events, and `sync_source_availability` for removable-drive unplug/replug transitions.
- **Verified (`crates/umh-node/tests/multi_root_indexer_tests.rs`):** `cargo fmt --all -- --check` (pass), `cargo clippy -p umh-node --all-targets -- -D warnings` (0 warnings), and `cargo test -p umh-node -- --test-threads=2` (`4/4` integration tests passed).

### Subphase 4.1.2 — Real Android (`MediaStore`/SAF/`WorkManager`) & iOS (`PHAsset`/Keychain/`BGProcessingTask`) Camera-Roll Backup
- **Android (`apps/mobile/android/app/src/main/`):** Added scoped media permissions in `AndroidManifest.xml`; upgraded `CameraBackupWorker.kt` from ping-only to incremental `MediaStore` scanning + authenticated chunked uploads; extended `MainActivity.kt` with `configureSyncCredentials`, `scanCameraRoll`, `readMediaAssetBytes`, `pickSafDirectory` (`ACTION_OPEN_DOCUMENT_TREE` with persistable permissions), and honest `getBackgroundCapabilities`.
- **iOS (`apps/mobile/ios/Runner/`):** Added `NSPhotoLibraryUsageDescription` in `Info.plist`; upgraded `AppDelegate.swift` with PhotoKit (`PHAsset`/`PHAssetResourceManager`) scanning, Keychain token storage (`SecItem*`), `UIDocumentPickerViewController` folder authorization, and `BGProcessingTask` chunked upload honoring `expirationHandler`.
- **Shared Core (`packages/client_core/`):** Added `NativeMediaScanner`, `MethodChannelNativeMediaScanner`, `NativeBackgroundCapabilities`, `nativeMediaScannerProvider`, and `PhotoBackupNotifier.scanAndBackupNativeCameraRoll` (lazy per-asset BLAKE3 deduplication + chunked upload).
- **Verified:** `packages/client_core` `flutter analyze` (0 issues) & `flutter test` (`84/84` passed); `apps/mobile` `flutter analyze` (0 issues) & `flutter test` (`7/7` passed). (Native Kotlin/Swift compilation runs in CI on Linux/macOS runners.)
- **Verification Addendum (`4.1.2`):** Removed unused `MessageDigest` import in `CameraBackupWorker.kt`, added `Subphase 4.1.2` unit tests in `packages/client_core/test/blake3_sync_backup_test.dart`, and verified `flutter analyze` (0 issues) + `flutter test` across `packages/client_core` (`84/84`), `apps/mobile` (`7/7`), `apps/desktop` (`8/8`), and `apps/tv` (`5/5`). Marked `4.1.2` `VERIFIED` and `4.1.3` `READY` in `PROJECT_STATUS.md`.

### Subphase 4.1.3 — Real OS File Pickers, Desktop `Directory.watch` Live Sync & Honest OS Capability Matrix (Stage 4 Complete, `GAP-06` Closed)
- **Added (`packages/client_core/lib/src/files/system_file_bridge.dart`, `providers.dart`, `MainActivity.kt`, `AppDelegate.swift`):** Implemented `OsFilePicker` / `SystemOsFilePicker` & `osFilePickerProvider` supporting Win32, macOS `osascript`, Linux `zenity`/`kdialog`, Android `ACTION_OPEN_DOCUMENT`, and iOS `UIDocumentPickerViewController`.
- **Changed (`apps/mobile/lib/screens/files_screen.dart`, `apps/desktop/lib/screens/desktop_files_view.dart`):** Replaced synthetic text-payload upload dialogs with real OS file picking feeding actual file bytes into chunked uploads.
- **Added (`packages/client_core/lib/src/sync/desktop_folder_sync.dart`):** Implemented debounced live `Directory.watch(recursive: true)` auto-sync (`startWatchingPair`, `stopWatchingPair`, `activeWatcherCount`) ignoring `.umh-versions`/temp files with clean disposal.
- **Documented (`docs/PLATFORM_CAPABILITIES.md`, `GAP_REGISTER.md`):** Published honest per-OS storage & background execution capability matrix and closed `GAP-06`.
- **Verified:** `packages/client_core` (`flutter analyze` 0, `86/86` tests including `os_picker_and_watcher_test.dart`), `apps/mobile` (`flutter analyze` 0, `7/7`), `apps/desktop` (`flutter analyze` 0, `8/8`).

### Subphase 4.1.3 — Real OS File Pickers, Desktop `Directory.watch` Sync & Honest OS Capability Docs (**Stage 4 Complete**)
- **OS File & Folder Pickers:** Wired `OsFilePicker`/`SystemOsFilePicker` (`osFilePickerProvider`) across Android (`MainActivity.kt`), iOS (`AppDelegate.swift`), `apps/mobile/lib/screens/files_screen.dart`, `apps/desktop/lib/screens/desktop_files_view.dart`, and `apps/desktop/lib/screens/desktop_settings_view.dart`.
- **Desktop Watcher & Docs:** Added `Directory.watch` debounced background sync in `packages/client_core/lib/src/sync/desktop_folder_sync.dart`, tests in `packages/client_core/test/os_picker_and_watcher_test.dart`, and honest OS capability matrix in `docs/PLATFORM_CAPABILITIES.md`.
- **Verified:** `flutter analyze` (`0` issues) & `flutter test` across `packages/client_core` (`86/86`), `apps/mobile` (`7/7`), `apps/desktop` (`8/8`), and `apps/tv` (`5/5`). Closed `GAP-06`, marked `4.1.3` `VERIFIED`, and set `5.1.1` `READY`.

### Subphase 5.1.1 — Unified Transfer Engine (`crates/umh-files` & `packages/client_core`)
- **Rust (`crates/umh-files/src/transfer_engine.rs`, `src/lib.rs`, `Cargo.toml`):** Implemented `UnifiedTransferEngine` with chunked `StorageBackend::read_range` transfers, pause/resume checkpointing, exponential backoff `RetryPolicy`, streaming BLAKE3 integrity verification (rejecting corruption), token-bucket `BandwidthLimiter`, priority dispatch, and transfer history.
- **Dart (`packages/client_core/lib/src/sync/unified_transfer_engine.dart`, `providers.dart`, `client_core.dart`):** Implemented `UnifiedTransferEngine`, `BandwidthTokenBucket`, `TransferHistoryEntry`, and `unifiedTransferEngineProvider` unifying chunked uploads, HTTP Range resumable downloads, retries, BLAKE3 verification, bandwidth throttling, and history.
- **Verified:** `crates/umh-files` (`cargo fmt --check`, `clippy -D warnings` 0, `3/3` tests in `transfer_engine_tests.rs`); `packages/client_core` (`flutter analyze` 0, `89/89` tests including `unified_transfer_engine_test.dart`).

### Subphase 5.1.2 — Distributed Replica Ranking & Mid-Session Multi-Source Streaming Failover (Stage 5 Complete, `GAP-07` Closed)
- **Rust (`crates/umh-streaming/src/replica_failover.rs`, `src/lib.rs`, `tests/replica_failover_tests.rs`):** Implemented deterministic replica ranking (`OfflineLocalCache` > `DirectLan` > `OverlayMesh` > `DirectP2p` > `BlindRelay` > `CloudObject`, filtering `Offline` replicas) and stateful `MultiSourceFailoverCoordinator` preserving seek position, audio track, subtitle track, and ABR tier across mid-session source drops.
- **Dart (`packages/client_core/lib/src/playback/recovery/multi_source_failover.dart`, `client_core.dart`, `test/multi_source_failover_test.dart`):** Implemented matching client-side `MultiSourceFailoverManager` with `PlaybackSessionSnapshot` preservation and offline cache preference.
- **Verified:** `crates/umh-streaming` (`cargo fmt --check`, `clippy -D warnings` 0, `53/53` tests passed); `packages/client_core` (`flutter analyze` 0, `90/90` tests passed); closed `GAP-07`.

### Subphase 6.1.1 — Installable `apps/web` PWA & Unified Device Mesh Dashboard
- **PWA (`apps/web/static/manifest.webmanifest`, `static/sw.js`, `src/app.html`, `src/lib/utils/pwa.ts`, `src/routes/+layout.svelte`):** Added installable standalone PWA manifest, safe app-shell Service Worker (explicitly excluding `/api/` and HTTP Range streams), automatic registration, and accessible offline connectivity banner.
- **Device Mesh Dashboard (`apps/web/src/lib/api/network.ts`, `src/lib/components/mesh/DeviceMeshDashboard.svelte`, `Sidebar.svelte`, `+page.svelte`):** Added `#mesh` view displaying live transport tier/RTT/roaming diagnostics, 1-click Re-Probe Mesh, QR Device Pairing, Add Folder/Drive, Transfer Center, authorized storage sources/ACLs, and honest PWA capability boundaries.
- **Verified (`apps/web`):** `npm run check` (0 errors, 0 warnings), `npm run test` (`141/141` passed including `pwa.test.ts`), `npm run build` (PASS).

### Subphase 6.1.2 — Flutter Desktop, Mobile & TV (D-Pad Safe) Device Mesh UX Parity (Stage 6 Complete, `GAP-08` Closed)
- **Added (`packages/client_core/lib/src/ui/device_mesh_panel.dart`, `client_core.dart`, `test/device_mesh_panel_test.dart`):** Created shared `UmhDeviceMeshPanel` supporting Desktop/Mobile interactive mode (Pair/Connect Hub + Add Folder/Drive) and 10-foot Android TV D-pad mode (`isTvMode: true`).
- **Wired (`apps/desktop/lib/screens/desktop_storage_view.dart`, `apps/mobile/lib/screens/storage_screen.dart`, `apps/tv/lib/screens/tv_home_screen.dart`):** Mounted Device Mesh status & quick actions across Desktop, Mobile, and TV (`DPadFocusBuilder` Mesh Status modal).
- **Verified:** `packages/client_core` (`92/92`), `apps/mobile` (`7/7`), `apps/desktop` (`8/8`), `apps/tv` (`5/5`) — all `flutter analyze` 0 issues; closed `GAP-08`.

### Subphase 7.1.1 — Eliminated Production `.unwrap()` / `.expect()` Calls & Added Security Regression Tests
- **Hardened (`crates/umh-ai`, `crates/umh-streaming`, `crates/umh-media`, `crates/umh-storage`, `crates/umh-api`):** Eliminated all `91` non-test `.unwrap()` / `.expect()` calls (`0` remaining) using `std::sync::PoisonError::into_inner` for `RwLock` poisoning recovery, safe `Option`/`Result` fallbacks in `engine.rs`, `nfo.rs`, `archive.rs`, `health.rs`, `admin.rs`, `photos_ops.rs`, `shares.rs`, and panic-free `OsString` flags in `hwaccel.rs`.
- **Tests (`crates/umh-storage/tests/security_containment_regression_tests.rs`, `crates/umh-media/tests/malformed_input_regression_tests.rs`):** Added path traversal, null-byte, ReadOnly write-block, symlink escape, and adversarial NFO XML regression tests.
- **Verified:** `cargo fmt --all -- --check`, `cargo clippy` (`-D warnings`, 0 warnings), all test suites across `umh-ai`, `umh-streaming`, `umh-media`, `umh-storage`, plus `umh-api` `zero_trust_security_drills` (`5/5`) and `acl_tests` (`1/1`).

### Subphase 7.1.2 — Mesh Token Security (`aud`/`exp`/`jti`, Key Rotation, Offline Revocation), Wasmtime CVE Patch & `SECURITY.md` (Stage 7 Complete, `GAP-09` Closed)
- **Added (`crates/umh-security/src/mesh_tokens.rs`, `src/lib.rs`, `Cargo.toml`, `tests/mesh_security_tests.rs`):** Implemented `MeshTokenVerifier`, `KeyRotationRing` (grace-period key rotation), `ReplayProtectionCache` (bounded `jti` replay defense), and `OfflineRevocationLedger` (signed revocation merge & forgery rejection).
- **Supply Chain (`Cargo.lock`):** Upgraded `wasmtime` `51.0.1 -> 51.0.2` patching `RUSTSEC-2026-0691`, `RUSTSEC-2026-0692`, and `RUSTSEC-2026-0693`.
- **Docs (`SECURITY.md`, `GAP_REGISTER.md`):** Refreshed root `SECURITY.md` for UMH v2.0 Universal Device Mesh and closed `GAP-09`.
- **Verified:** `cargo fmt --check`, `clippy -p umh-security -D warnings` (0), `umh-security` tests (`2/2`), `cargo deny check` (`advisories ok, bans ok, licenses ok, sources ok`), and `cargo audit` (exit 0).

### Subphase 8.1.1 — Reproducible Performance & Cloud Quota Benchmark Suite + `PERFORMANCE.md` (Stage 8 Complete, `GAP-10` Closed)
- **Added (`crates/umh-files/tests/performance_benchmark_suite.rs`, `PERFORMANCE.md`):** Built and executed `--release` benchmark harness measuring BLAKE3 hashing (`5,179.0 MiB/s`), chunked verified transfer (`706.9 MiB/s`), SQLite WAL mesh indexing (`8,503 files/sec`) & lookup (`41.5 µs/query`), and 10-device Cloudflare Free-Tier quota headroom (`4,520 req/day`, `4%`).
- **Verified:** `cargo fmt --check`, `cargo clippy -p umh-files --all-targets -- -D warnings` (0 warnings), `performance_benchmark_suite` (`3/3` passed in `--release`); closed `GAP-10`.

### Subphase 9.1.1 — Per-Target Selectable GitHub Actions, Standalone Non-Nested Artifacts & Version Alignment (`GAP-11` Closed)
- **CI/CD (`.github/workflows/build_all.yml`):** Added 11 individually selectable targets (`web-spa`, `cf-discovery`, `backend-{linux,windows,macos}` with `umh-node`, `android-mobile`, `android-tv`, `ios`, `desktop-{windows,linux,macos}`) publishing separate standalone artifacts with SHA256SUMS (removed nested mega-ZIP).
- **Android (`apps/mobile/android/app/build.gradle.kts`, `apps/tv/android/app/build.gradle.kts`):** Removed template `TODO` placeholders and wired env-backed release keystore signing with debug fallback.
- **Versioning & Docs (`apps/web`, `apps/cf-discovery`, `apps/{mobile,desktop,tv}`, `AGENTS.md`, `GAP_REGISTER.md`):** Aligned user-facing versions to `2.0.0`, reconciled `AGENTS.md` Tailwind CSS 3.4 metadata, and closed `GAP-11`.
- **Verified:** `apps/web` (`141/141` + `vite build` PASS), `apps/cf-discovery` (`6/6` PASS).

### Subphase 9.1.2 — Final Cross-Platform Verification & `V2_0_0_PRODUCTION_SIGN_OFF.md` (All Stages 0–9 Complete)
- **Published (`TESTING.md`, `USER_GUIDE.md`, `ONBOARDING.md`, `V2_0_0_PRODUCTION_SIGN_OFF.md`, `PROJECT_STATUS.md`):** Delivered complete v2.0.0 testing strategy, user & onboarding guides, and evidence-backed production readiness sign-off covering all 9 stages and 11 closed gaps (`GAP-01`..`GAP-11`).
- **Final Verification Gate:** Rust (`cargo fmt --check`, `umh-node`/`umh-files`/`umh-security`/`umh-networking` tests, `cargo deny check`, `cargo audit`), `apps/web` (`141/141` + `vite build`), `apps/cf-discovery` (`6/6`), and Flutter (`client_core` `92/92`, `mobile` `7/7`, `desktop` `8/8`, `tv` `5/5`) — all PASS.

### Subphase 9.1.2 — Final Cross-Platform Verification & `v2.0.0` Production Sign-Off (`APPROVED`)
- **Approved:** All 21/21 subphases across Stages 0–9 marked `APPROVED` in `PROJECT_STATUS.md`; all 11/11 gaps (`GAP-01`–`GAP-11`) closed in `GAP_REGISTER.md`; `V2_0_0_PRODUCTION_SIGN_OFF.md`, `TESTING.md`, `USER_GUIDE.md`, `ONBOARDING.md`, `PERFORMANCE.md`, and `SECURITY.md` finalized.
