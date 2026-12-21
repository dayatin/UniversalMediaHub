# Universal Media Hub (UMH) — Requirements Specification (Universal Device Mesh Evolution)

**Document Status:** `Stage 0 / Subphase 0.2.1`  
**Baseline Preserved:** All existing `v1.1.0` requirements in [docs/REQUIREMENTS.md](file:///g:/universalMediaHub/docs/REQUIREMENTS.md) (`FR-HOST-*`, `FR-IAM-*`, `FR-STR-*`, `FR-MED-*`, `FR-STM-*`, `FR-NET-*`, `FR-FIL-*`, `FR-CLI-*`, `FR-ADM-*`, `FR-ADV-*`, `NFR-*`) remain active and binding unless explicitly superseded by a stronger security or architectural requirement below.  
**Traceability:** Maps directly to [GAP_REGISTER.md](file:///g:/universalMediaHub/GAP_REGISTER.md) (`GAP-01`..`GAP-11`), [ARCHITECTURE.md](file:///g:/universalMediaHub/ARCHITECTURE.md), and [IMPLEMENTATION_PLAN.md](file:///g:/universalMediaHub/IMPLEMENTATION_PLAN.md).

---

## 1. Universal Device Node Requirements (`FR-MESH`)

| Req ID | Priority | Title | Specification | Gap / Stage |
| :--- | :--- | :--- | :--- | :--- |
| **`FR-MESH-001`** | `MUST` | **Independent `umh-node` Runtime** | UMH MUST provide a lightweight standalone `umh-node` crate/binary capable of running locally on Windows, macOS, and Linux with zero mandatory central hub or external cloud backend. | `GAP-02` / Stage 1 |
| **`FR-MESH-002`** | `MUST` | **Zero-Backend Local Onboarding** | A first-time user MUST be able to install/launch UMH on a single device, authorize one or more local folders/drives, and immediately browse, play, and share/pair with another device via QR/short-code without configuring a dedicated server. | `GAP-02` / Stage 1, 6 |
| **`FR-MESH-003`** | `MUST` | **Optional `umh-host` Hub Compatibility** | Existing `umh-host` deployments MUST remain fully supported; `umh-node` instances MUST optionally pair with a `umh-host` using native Rust HTTP/WebSocket (no `curl` subprocess shelling). | `GAP-02` / Stage 1 |
| **`FR-MESH-004`** | `MUST` | **Unified StorageBackend Dispatch** | All file listing, download, upload, preview, and streaming routes MUST dispatch through `StorageBackend` so both `LocalFs` (guarded by `StorageSandbox`) and `OpenDalBackend` (S3, R2, B2, WebDAV, SFTP, SMB) work identically end-to-end. | `GAP-01` / Stage 1 |
| **`FR-MESH-005`** | `MUST` | **Removable Drive & Offline Source Lifecycle** | Nodes MUST detect removable drive connect/disconnect and network share unavailability, marking affected sources/replicas `Offline` without deleting logical metadata, and auto-reconciling upon return. | `GAP-02`, `GAP-05` / Stage 1, 4 |

---

## 2. Connectivity Fabric Requirements (`FR-CONN`)

| Req ID | Priority | Title | Specification | Gap / Stage |
| :--- | :--- | :--- | :--- | :--- |
| **`FR-CONN-001`** | `MUST` | **Unified Transport Abstraction & Auto-Selection** | Clients and nodes MUST connect through a unified `TransportManager` prioritizing: `1. Direct LAN` → `2. Overlay (Tailscale/WireGuard/Headscale)` → `3. Direct P2P / WebRTC (ICE/STUN/TURN)` → `4. Self-Hosted umh-relay (E2EE)`. | `GAP-03` / Stage 2 |
| **`FR-CONN-002`** | `MUST` | **WebRTC ICE/STUN/TURN Support** | UMH MUST implement standards-based ICE/STUN/TURN negotiation using configurable external or self-hosted STUN/TURN servers. Cloudflare Workers MUST NOT be used or represented as generic TURN or media relays. | `GAP-03` / Stage 2 |
| **`FR-CONN-003`** | `MUST` | **Seamless Roaming & Recovery** | Active control sessions and resumable transfers MUST detect network interface changes (Wi-Fi ↔ Cellular ↔ VPN), re-negotiate the best transport tier, and resume without data corruption. | `GAP-03` / Stage 2 |
| **`FR-CONN-004`** | `MUST` | **Connectivity Diagnostics** | UMH MUST expose an authenticated diagnostics endpoint and UI panel displaying active transport tier, measured RTT, NAT/ICE candidate state, overlay status, and relay fallback reason. | `GAP-03` / Stage 2, 6 |

---

## 3. Hubless Cloud Coordination Requirements (`FR-CLOUD`)

| Req ID | Priority | Title | Specification | Gap / Stage |
| :--- | :--- | :--- | :--- | :--- |
| **`FR-CLOUD-001`** | `MUST` | **Zero-Knowledge Coordination Plane** | `apps/cf-discovery` MUST evolve to support signed device identity registration, short-code/QR pairing, WebRTC SDP/ICE signaling, peer presence, and lightweight metadata cursor sync using Cloudflare Workers, KV, D1, and (opt-in) Durable Objects. | `GAP-04` / Stage 3 |
| **`FR-CLOUD-002`** | `MUST` | **No Silent Cloud Media Upload** | Original user media and files MUST NEVER be silently uploaded to cloud storage. Any cloud offload (e.g., R2 thumbnails or encrypted `UMHENCB1` backups) MUST be explicitly opt-in and user-configured. | `GAP-04` / Stage 3 |
| **`FR-CLOUD-003`** | `MUST` | **Quota Transparency & Graceful Degradation** | UMH MUST document Cloudflare free-tier quotas, limits, and paid boundaries, enforce client backoff/rate budgets, and continue operating cleanly offline or over LAN/Tailscale/`umh-relay` when cloud coordination is unavailable or quota-limited. | `GAP-04` / Stage 3, 8 |

---

## 4. Distributed Storage & Metadata Requirements (`FR-META`)

| Req ID | Priority | Title | Specification | Gap / Stage |
| :--- | :--- | :--- | :--- | :--- |
| **`FR-META-001`** | `MUST` | **Six-Entity Domain Separation** | The metadata schema MUST explicitly distinguish `physical_device`, `storage_node`, `storage_source`, `logical_library`, immutable `logical_file` (UUIDv7), and `physical_replica`. Content hashes (`blake3_hash`) MUST NOT serve as the sole logical file identity. | `GAP-05` / Stage 3 |
| **`FR-META-002`** | `MUST` | **Local Authoritative Metadata & Signed Events** | Each node MUST maintain a local authoritative SQLite WAL store and emit Ed25519-signed, versioned `MetadataEvent` records for creates, updates, renames, deletes, and ACL changes. | `GAP-05` / Stage 3 |
| **`FR-META-003`** | `MUST` | **Offline Reconciliation, Tombstones & Conflict Preservation** | Reconnecting nodes MUST reconcile event logs deterministically, propagate deletions via signed tombstones, and preserve concurrent edit conflicts as inspectable conflict copies without silent overwrite. | `GAP-05` / Stage 3 |

---

## 5. Cross-Platform Storage, Media & Unified Transfer Requirements (`FR-XFER`, `FR-PWA`)

| Req ID | Priority | Title | Specification | Gap / Stage |
| :--- | :--- | :--- | :--- | :--- |
| **`FR-XFER-001`** | `MUST` | **Unified Transfer Engine** | Uploads, downloads, camera backups, and BLAKE3 folder sync MUST share one unified transfer scheduler supporting chunked HTTP Range, resume, per-chunk BLAKE3 verification, retries, concurrency limits, priority lanes, bandwidth throttling, and persistent history. | `GAP-07` / Stage 5 |
| **`FR-XFER-002`** | `MUST` | **Multi-Source Media Failover** | Media playback MUST select the optimal online `physical_replica` for a `logical_file` and fail over cleanly to an alternate online replica if the active source becomes unavailable. | `GAP-07` / Stage 5 |
| **`FR-XFER-003`** | `MUST` | **Real Mobile & Desktop Storage Integration** | Android (`MediaStore`/`WorkManager`/SAF), iOS (`PHAsset`/`BGProcessingTask`/Document Picker), and Desktop (`Directory.watch` + native OS file pickers) MUST perform real scanning, picking, and incremental BLAKE3 uploads within honest OS lifecycle limits. | `GAP-06` / Stage 4 |
| **`FR-PWA-001`** | `MUST` | **Installable Web PWA & Device Mesh UX** | `apps/web` MUST provide a valid Web App Manifest, Service Worker for offline shell/asset caching, and a unified Device Mesh dashboard (QR pairing, Add Folder/Drive, permissions, connectivity status, transfer center) consistent across Web, Desktop, Mobile, and TV. | `GAP-08` / Stage 6 |

---

## 6. Non-Functional, Security, Performance & Release Requirements (`NFR-MESH`)

| Req ID | Priority | Title | Specification | Gap / Stage |
| :--- | :--- | :--- | :--- | :--- |
| **`NFR-MESH-001`** | `MUST` | **Production Panic & Security Hygiene** | Eliminate unjustified production `.unwrap()`/`.expect()` calls across Rust crates (`69`/`22` baseline); enforce token `aud`/`exp`/`jti` replay protection, key rotation, revocation propagation, and updated root `SECURITY.md`. | `GAP-09` / Stage 7 |
| **`NFR-MESH-002`** | `MUST` | **Automated Coverage Target** | Maintain ≥90% meaningful automated test coverage for new/critical mesh, storage, transfer, and security logic, with zero fake/mock/placeholder production handlers. | All Stages |
| **`NFR-MESH-003`** | `MUST` | **Reproducible Performance Benchmarks** | Provide reproducible CPU, RAM, storage indexing, streaming, sync, transfer, and cloud-quota benchmark scripts and results recorded in `PERFORMANCE.md`. | `GAP-10` / Stage 8 |
| **`NFR-MESH-004`** | `MUST` | **Granular CI & Standalone Release Artifacts** | GitHub Actions MUST allow selecting individual app/target builds (including macOS & iOS where runners support), eliminate template `TODO`s, align release versions, and publish **separate standalone platform artifacts** (never nested ZIPs). | `GAP-11` / Stage 9 |
