# Universal Media Hub (UMH) — Staged Implementation Plan (Stages 1–9)

**Document Status:** `Stage 0 / Subphase 0.2.1`  
**Governance:** Execute **strictly ONE subphase per turn**, validate against acceptance criteria, update [PROJECT_STATUS.md](file:///g:/universalMediaHub/PROJECT_STATUS.md) + append-only [TODO.md](file:///g:/universalMediaHub/TODO.md) & [CHANGELOG.md](file:///g:/universalMediaHub/CHANGELOG.md), and **STOP** for explicit user approval.  
**Traceability:** Every verified gap (`GAP-01`..`GAP-11`) in [GAP_REGISTER.md](file:///g:/universalMediaHub/GAP_REGISTER.md) is mapped to a concrete subphase below.

---

## Stage 1 — Universal Device Node (`umh-node`) & Unified Storage Wiring
**Stage 1 Acceptance Criteria:** Standalone `umh-node` boots with zero backend, generates Ed25519 identity, enrolls multiple local/removable/OpenDAL roots, indexes locally, pairs optionally with `umh-host` without `curl`, and serves files/streams through unified `StorageBackend` with full `StorageSandbox` enforcement.

| Subphase | Deliverable | Gaps Closed | Skill | Complexity / Confidence | Expected (Max) Time & Tokens |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`1.1.1`** | Refactor `crates/umh-api/src/routes/files.rs` (all 15 `resolve_vfs_and_sandbox` callers) & media readers to dispatch through unified `StorageBackend` (`LocalFs` + `OpenDalBackend`) with integration tests | `GAP-01` | `rust-systems-agent` | Medium-High / High | 6h / 30k (Max: 10h / 48k) |
| **`1.1.2`** | Create standalone `crates/umh-node` library & `services/node` (`umh-node`) binary: independent Ed25519 identity, local SQLite WAL, multi-root enrollment, removable-drive offline detection, and zero-backend local HTTP/WS API | `GAP-02` | `rust-systems-agent` | Complex / High | 10h / 45k (Max: 16h / 70k) |
| **`1.1.3`** | Replace `Command::new("curl")` in `services/host/src/agent.rs` with native Rust `reqwest`, unify `umh-node` optional `umh-host` pairing/heartbeat, and verify backward compatibility with existing `umh-host` | `GAP-02` | `rust-systems-agent` | Medium / High | 5h / 25k (Max: 8h / 40k) |

---

## Stage 2 — Unified Connectivity Fabric
**Stage 2 Acceptance Criteria:** `TransportManager` probes and selects LAN → Overlay → WebRTC ICE/STUN/TURN → `umh-relay` E2EE automatically, recovers from network roaming, and exposes structured connectivity diagnostics across Rust and `packages/client_core`.

| Subphase | Deliverable | Gaps Closed | Skill | Complexity / Confidence | Expected (Max) Time & Tokens |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`2.1.1`** | Implement unified `TransportManager` abstraction in `crates/umh-networking` unifying LAN (mDNS/SSDP), Tailscale/WireGuard overlay detection, and `umh-relay` Tier-4 E2EE fallback with Happy-Eyeballs candidate ranking | `GAP-03` | `rust-systems-agent` | Complex / High | 10h / 45k (Max: 16h / 70k) |
| **`2.1.2`** | Implement WebRTC ICE/STUN/TURN signaling & DataChannel transport (`crates/umh-networking` + configurable external/self-hosted STUN/TURN; explicit non-Worker TURN boundary) with automated NAT-traversal unit/integration tests | `GAP-03` | `rust-systems-agent` | Complex / Medium-High | 12h / 55k (Max: 20h / 85k) |
| **`2.1.3`** | Add roaming reconnection handler, `/api/v1/network/diagnostics` endpoint, and `packages/client_core` transport selector parity tests | `GAP-03` | `rust-systems-agent` + `flutter-multiplatform-agent` | Medium / High | 6h / 30k (Max: 10h / 48k) |

---

## Stage 3 — Hubless Cloud Coordination & Distributed Metadata
**Stage 3 Acceptance Criteria:** `apps/cf-discovery` provides quota-aware pairing, WebRTC signaling, presence, and lightweight metadata cursor sync (zero media bytes); SQLite migrations `0011+` separate all 6 domain entities with signed `MetadataEvent` reconciliation, tombstones, and conflict preservation; full offline/cloud-independent operation verified.

| Subphase | Deliverable | Gaps Closed | Skill | Complexity / Confidence | Expected (Max) Time & Tokens |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`3.1.1`** | Evolve `apps/cf-discovery` with D1 schema (device keys, revocations, metadata cursors), opt-in Durable Objects WebRTC signaling/presence rooms, quota budget tracking, backoff, and explicit free-tier/pricing/degradation docs | `GAP-04` | `cloudflare-edge-agent` | Complex / High | 10h / 45k (Max: 16h / 70k) |
| **`3.1.2`** | Add additive SQLite migrations `0011+` (`physical_devices`, `storage_nodes`, `storage_sources`, `logical_libraries`, UUIDv7 `logical_files`, `physical_replicas`, `metadata_events`) with automatic backfill from `0001`–`0010` and rollback-safe backup | `GAP-05` | `rust-systems-agent` | Complex / High | 10h / 45k (Max: 16h / 70k) |
| **`3.1.3`** | Implement Ed25519-signed `MetadataEvent` log, offline delta reconciliation, tombstone deletion propagation, and deterministic conflict-copy preservation with multi-node partition/reconnect tests | `GAP-05` | `rust-systems-agent` | Complex / High | 12h / 50k (Max: 18h / 75k) |

---

## Stage 4 — Cross-Platform Storage Parity & Honest Platform Boundaries
**Stage 4 Acceptance Criteria:** Windows/Linux/macOS nodes achieve full multi-root + removable-drive + NAS parity; Android (`MediaStore`/`WorkManager`/SAF) and iOS (`PHAsset`/`BGProcessingTask`/Document Picker) perform real scanning & uploads within documented OS limits; Desktop gains native file picker and `Directory.watch` folder sync.

| Subphase | Deliverable | Gaps Closed | Skill | Complexity / Confidence | Expected (Max) Time & Tokens |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`4.1.1`** | Windows/Linux/macOS `umh-node` volume watcher, removable-drive mount/unmount lifecycle, and NAS/SMB/WebDAV/S3 multi-root indexing verification | `GAP-02`, `GAP-05` | `rust-systems-agent` | Medium-High / High | 8h / 35k (Max: 12h / 55k) |
| **`4.1.2`** | Implement real Android (`CameraBackupWorker.kt` `MediaStore` + SAF + foreground service) & iOS (`AppDelegate.swift` `PHAsset` + `BGProcessingTask` + Document Picker) scanning and incremental BLAKE3 upload hooks | `GAP-06` | `flutter-multiplatform-agent` | Complex / Medium-High | 12h / 50k (Max: 18h / 80k) |
| **`4.1.3`** | Wire real OS file pickers (`file_selector`/native) into `apps/mobile` & `apps/desktop`, add `Directory.watch` background sync scheduler for Desktop, and document honest OS capability matrix in `ONBOARDING.md` / `USER_GUIDE.md` | `GAP-06` | `flutter-multiplatform-agent` | Medium / High | 7h / 32k (Max: 11h / 50k) |

---

## Stage 5 — Unified Media & Transfer Engine
**Stage 5 Acceptance Criteria:** Single transfer queue manages uploads, downloads, camera backups, and BLAKE3 sync with resume/priority/throttling/history; CMAF/FFmpeg streaming supports multi-replica source ranking and live failover when a node drops offline.

| Subphase | Deliverable | Gaps Closed | Skill | Complexity / Confidence | Expected (Max) Time & Tokens |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`5.1.1`** | Build Unified Transfer Engine (`crates/umh-files` + `packages/client_core`) with chunked HTTP Range, resume, BLAKE3 chunk verification, priority lanes, concurrency/bandwidth caps, and persistent history API (`/api/v1/transfers/*`) | `GAP-07` | `rust-systems-agent` + `flutter-multiplatform-agent` | Complex / High | 12h / 50k (Max: 18h / 78k) |
| **`5.1.2`** | Add distributed replica ranking & automatic multi-source streaming failover in `crates/umh-streaming` + `crates/umh-media`, plus CMAF/fMP4 ABR, subtitle/audio switching, and offline playback validation | `GAP-07` | `rust-systems-agent` | Complex / High | 10h / 45k (Max: 16h / 70k) |

---

## Stage 6 — Unified Cross-Platform UX & Installable PWA
**Stage 6 Acceptance Criteria:** `apps/web` is a valid installable PWA; Web, Desktop, Mobile, and TV share a consistent Device Mesh dashboard (QR pairing, Add Folder/Drive, granular permissions, connectivity diagnostics, Transfer Center, offline indicators).

| Subphase | Deliverable | Gaps Closed | Skill | Complexity / Confidence | Expected (Max) Time & Tokens |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`6.1.1`** | Make `apps/web` an installable PWA (`manifest.webmanifest`, service worker, offline shell/cache) and build the unified Device Mesh Dashboard (QR pairing, Add Folder/Drive, permissions, connectivity status, Transfer Center) | `GAP-08` | `cinema-ui-agent` | Complex / High | 10h / 45k (Max: 16h / 70k) |
| **`6.1.2`** | Bring `apps/desktop`, `apps/mobile`, and `apps/tv` (10-foot D-pad safe) to UX parity for Device Mesh dashboard, QR pairing, connectivity diagnostics, Transfer Center, and offline indicators | `GAP-08` | `flutter-multiplatform-agent` | Complex / High | 12h / 50k (Max: 18h / 75k) |

---

## Stage 7 — Security, Panic-Free Hardening & Reliability
**Stage 7 Acceptance Criteria:** Zero unjustified production `.unwrap()`/`.expect()` calls; capability tokens enforce `aud`/`exp`/`jti` replay protection + key rotation + offline revocation propagation; root `SECURITY.md` updated with full mesh threat model; `cargo audit` & `cargo deny` green.

| Subphase | Deliverable | Gaps Closed | Skill | Complexity / Confidence | Expected (Max) Time & Tokens |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`7.1.1`** | Eliminate unjustified production `.unwrap()` (`69`) and `.expect()` (`22`) calls across `umh-ai`, `umh-streaming`, `umh-media`, `umh-storage`, and `umh-api`; add regression tests for malformed media/path traversal/symlink escape | `GAP-09` | `rust-systems-agent` + `security-auditor-agent` | Medium-High / High | 8h / 38k (Max: 14h / 60k) |
| **`7.1.2`** | Implement token `aud`/`exp`/`jti` replay cache, Ed25519 key rotation, offline revocation propagation, update root `SECURITY.md` (mesh threat model, pen-test checklist, DR/backup runbook), and verify `cargo audit`/`cargo deny` | `GAP-09` | `security-auditor-agent` | Complex / High | 9h / 42k (Max: 15h / 65k) |

---

## Stage 8 — Performance, Scalability & Cloud Quota Benchmarks
**Stage 8 Acceptance Criteria:** Reproducible benchmark suite measures CPU, RAM, indexing throughput, SQLite query latency, streaming startup, transfer throughput, and Cloudflare Worker/KV/D1 quota burn; results and optimizations documented in `PERFORMANCE.md`.

| Subphase | Deliverable | Gaps Closed | Skill | Complexity / Confidence | Expected (Max) Time & Tokens |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`8.1.1`** | Create reproducible benchmark harness (large-library indexing, concurrent sessions, transfer/BLAKE3 throughput, SQLite WAL contention, cloud quota simulator), optimize bottlenecks, and publish `PERFORMANCE.md` | `GAP-10` | `rust-systems-agent` + `cloudflare-edge-agent` | Complex / High | 10h / 45k (Max: 16h / 70k) |

---

## Stage 9 — Production CI/CD, Standalone Artifacts & Release Sign-Off
**Stage 9 Acceptance Criteria:** Granular GitHub Actions workflow supports per-app/target selection (Linux/Windows/macOS/Web/Worker/Android/iOS/TV); separate standalone artifacts published (zero nested ZIPs); all versions aligned; template `TODO`s removed; `TESTING.md`, `USER_GUIDE.md`, `ONBOARDING.md`, and final evidence-backed production sign-off completed.

| Subphase | Deliverable | Gaps Closed | Skill | Complexity / Confidence | Expected (Max) Time & Tokens |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`9.1.1`** | Refactor `.github/workflows/build_all.yml` into selectable per-target builds (adding macOS & iOS where supported), publish separate standalone platform artifacts (never nested ZIPs), remove Android template `TODO`s, and align workspace/app versions & `AGENTS.md` Tailwind metadata | `GAP-11` | `subphase-gatekeeper` | Medium-High / High | 7h / 32k (Max: 12h / 52k) |
| **`9.1.2`** | Execute full regression/E2E/security/performance verification matrix, publish `TESTING.md`, update `USER_GUIDE.md` & `ONBOARDING.md`, and deliver evidence-backed `V2_0_0_PRODUCTION_SIGN_OFF.md` | All | `subphase-gatekeeper` | Medium-High / High | 8h / 36k (Max: 14h / 58k) |
