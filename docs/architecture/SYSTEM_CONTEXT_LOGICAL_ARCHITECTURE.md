# Universal Media Hub (UMH) — System Context, Logical Architecture & Crate Boundaries
**Document ID:** `UMH-DOC-0.3.1`  
**Stage / Phase / Subphase:** Stage 0 (Discovery and Foundation) → Phase 0.3 (System Architecture & Design) → **Subphase 0.3.1**  
**Status:** `COMPLETED` (Approved by User 2026-11-29)  
**Lead Authors:** Principal Architect, Rust Backend Lead, Security Engineer & DevOps Lead  
**Effective Date:** 2026-11-29  

---

## 1. Executive Summary & Architectural Scope

This document defines the formal system context, container topology, logical service boundaries, modular monolith crate architecture, and public interface contracts for Universal Media Hub (UMH). 

Following the definitive conclusions of **Phase 0.2 Feasibility**, UMH is structured as a **modular monolith** consisting of:
- **Two Deployable Services (`services/*`):**
  1. `services/host`: The core UMH Primary Hub and Enrolled Storage Node executable (Axum HTTP/WS, Tokio runtime, SQLite WAL / PostgreSQL, background indexing, transcoding supervisor).
  2. `services/relay`: The lightweight, zero-knowledge, reverse-tunneled blind forwarding relay daemon.
- **Four Client Applications (`apps/*`):**
  1. `apps/web`: SvelteKit 2 / Svelte 5 static SPA embedded directly into `services/host` via `rust-embed`.
  2. `apps/mobile`: Flutter mobile app (Android and iOS).
  3. `apps/desktop`: Flutter desktop app (Windows, Linux, macOS).
  4. `apps/tv`: Flutter TV app optimized for 5-way D-pad remote navigation (`AMB-02`).
- **Fourteen Domain Crates (`crates/*`):** Strictly layered, acyclic Rust domain crates encapsulating discrete responsibilities with clean trait boundaries.

---

## 2. C4 Model — Level 1: System Context

The System Context diagram illustrates the actors interacting with Universal Media Hub and external boundaries.

```mermaid
graph TD
    subgraph Users ["Users & Client Actors"]
        Admin["Administrator (Alex)<br>Full System Control & Root Management"]
        PowerUser["Power User (Maya)<br>Media Streaming & Universal File Sync"]
        Kid["Profile User (Sam)<br>Restricted PIN & Content Rating Ceiling"]
        Guest["Guest User (Jordan)<br>Ephemeral LAN Access Only"]
        ShareUser["External Recipient<br>Expiring Share Link Access"]
    end

    subgraph UMH_System ["Universal Media Hub Platform Boundary"]
        UMH["Universal Media Hub (UMH)<br>Self-Hosted Media Streaming & Universal Remote File Access"]
    end

    subgraph External_Entities ["External Environments & Systems"]
        StorageHosts["Enrolled Storage Host Nodes<br>(Secondary PCs, NAS, Android, iOS)"]
        RelayNode["Self-Hosted Blind Relay<br>(Cloud VPS / Reverse Tunnel Bridge)"]
        LocalFS["Host Operating System Storage<br>(NTFS, ext4, APFS, ZFS, Btrfs)"]
        ExtMetadata["Optional Metadata Providers<br>(TMDB, TVDB, MusicBrainz - Opt-in with Consent Gate)"]
        OverlayNet["Mesh Overlay Networks<br>(WireGuard, Tailscale, Headscale)"]
    end

    Admin -->|HTTPS / WSS (Web / App)| UMH
    PowerUser -->|Direct LAN / Remote TLS| UMH
    Kid -->|PIN Auth & Filtered Streams| UMH
    Guest -->|Read-Only LAN Media| UMH
    ShareUser -->|Expiring HTTPS Capability Token| UMH

    UMH <-->|E2E Encrypted Sync & Streaming| StorageHosts
    UMH <-->|Reverse Tunnel Data Pipes| RelayNode
    UMH <-->|POSIX / Win32 openat2 Containment| LocalFS
    UMH -.->|Outbound Consent-Gated Metadata| ExtMetadata
    UMH <-->|Direct Overlay P2P| OverlayNet
```

---

## 3. C4 Model — Level 2: Container Architecture

The Container diagram illustrates the deployable executables, applications, databases, and communication protocols.

```mermaid
graph TD
    subgraph Client_Containers ["Client Applications (apps/*)"]
        WebApp["Web Client (apps/web)<br>[SvelteKit 2 / Svelte 5 SPA]<br>Embedded in Host Binary via rust-embed"]
        FlutterClient["Universal Client (apps/*)<br>[Flutter 3.24+ / Dart 3.5+]<br>Mobile / Desktop / Android TV (apps/tv)"]
    end

    subgraph Core_Services ["Backend Services (services/*)"]
        HostService["UMH Host Service (services/host)<br>[Rust / Tokio / Axum 0.8x]<br>Primary Hub & Storage Host Node Engine"]
        RelayService["UMH Blind Relay (services/relay)<br>[Rust / Tokio Standalone Daemon]<br>Reverse Tunnel Forwarder (Zero-Knowledge)"]
    end

    subgraph Storage_Containers ["Data & Persistence Stores"]
        SqliteDB[("Metadata Catalog & Search<br>[SQLite 3 WAL Mode / SQLx]<br>Dual Pool: ReadPool (16) + WritePool (1)<br>FTS5 + Trigram Index")]
        FileStorage[("Managed Storage Roots<br>[Local / Enrolled Filesystem]<br>Media Files, .umh-staging, .umh-versions")]
        TranscodeScratch[("Ephemeral Transcode Cache<br>[Host Temp Storage]<br>Capped at <= 4 GB with 30s LRU Purge")]
    end

    WebApp -->|HTTPS / WSS Loopback / LAN| HostService
    FlutterClient -->|Tier 1: Direct LAN (mDNS)| HostService
    FlutterClient -->|Tier 2: Direct Remote (UPnP/PCP)| HostService
    FlutterClient -->|Tier 3: Encrypted Overlay| HostService
    FlutterClient -->|Tier 4: E2E Inner TLS 1.3 / Noise_IK| RelayService

    HostService <-->|Outbound Persistent Control TLS| RelayService
    HostService -->|SQLx Async Dual-Pool Pool| SqliteDB
    HostService -->|Direct Async I/O (AsyncStorageEngine)| FileStorage
    HostService -->|Spawns FFmpeg Child Process (RAII Guard)| TranscodeScratch
```

---

## 4. Logical Component Architecture & Distributed Data Flows

### 4.1 Flow A: Direct LAN Media Playback (Direct Play)
```
[Client (apps/tv)] ────► 1. GET /api/v1/media/:id/stream ────► [Host Service (services/host)]
                          (Signed Streaming URL with <= 1h TTL)         │
                                                                        ▼
                                                         2. Validate RBAC & Rating Ceiling
                                                                        │
                                                                        ▼
                                                         3. Check Codec Matrix: Direct Play!
                                                                        │
                                                                        ▼
[Client (Media3)] ◄──── 4. HTTP 206 Partial Content ◄──────── 4. Async File Stream Chunk
                          (Zero Transcoding / Line Rate)          (AsyncStorageEngine)
```

### 4.2 Flow B: Remote Transcoded Streaming via Blind Relay
```
[Client (Mobile)]                                   [Blind Relay (services/relay)]                [Host Service (services/host)]
       │                                                          │                                              │
       │ 1. GET /api/v1/media/:id/hls/master.m3u8 ───────────────►│                                              │
       │    (Presents Hub-Signed Ed25519 Admission Ticket)        │                                              │
       │                                                          │──► 2. Forward Request via Tunnel ───────────►│
       │                                                          │                                              │
       │                                                          │                                  3. Playback Decision:
       │                                                          │                                     Client codec lacks HEVC;
       │                                                          │                                     Spawn FFmpeg HLS Transcode
       │                                                          │                                              │
       │                                                          │                                  4. Write HLS Segments
       │                                                          │                                     (scratch <= 4 GB)
       │                                                          │                                              │
       │◄═════════════════ 5. Inner E2E Encrypted HLS Chunks ═════╬══════════════════════════════════════════════╝
       │   Relay blindly forwards opaque bytes across 256 KB ring buffers. Relay cannot decrypt video.
```

### 4.3 Flow C: Chunked Resumable File Upload (`.umh-staging` Protocol)
```
[Client (Web / Mobile)] ────────► 1. POST /api/v1/files/upload/init ────────► [Host Service (services/host)]
                                   (file_size, expected_blake3, target_path)          │
                                                                                      ▼
                                                                       2. Allocate UploadId in DB
                                                                          Create .umh-staging/{upload_id}.part
                                                                                      │
[Client] ◄────────────────────── 3. Return UploadId & ChunkSize (4MB/16MB) ───────────┘
   │
   ├──► 4. PUT /api/v1/files/upload/:id/chunk?offset=0 (4MB data) ──────────► Writes chunk at offset
   ├──► 5. PUT /api/v1/files/upload/:id/chunk?offset=4MB (4MB data) ────────► Writes chunk at offset
   │
   └──► 6. POST /api/v1/files/upload/:id/commit ─────────────────────────────► [Host Service]
                                                                                      │
                                                                       7. Verify BLAKE3 Full Stream Hash
                                                                          Archive existing target to .umh-versions
                                                                          Atomic rename .part -> final target
                                                                                      ▼
[Client] ◄────────────────────── 8. 201 Created (FileMetadata + BLAKE3) ──────────────┘
```

### 4.4 Flow D: 2-Phase Bounded Incremental Indexing & Deduplication
```
   [OS Watcher / Directory Walk]
                 │
                 ▼
   ┌───────────────────────────┐
   │ Phase 1: Metadata Crawler │ ──► Stat() file, size, mtime, inode
   └─────────────┬─────────────┘
                 │
                 ▼ (Bounded Tokio Channel: capacity = 512)
   ┌───────────────────────────┐
   │ Fast Metadata Ingest Actor│ ──► Upsert `files` table (dirty flag = true)
   └─────────────┬─────────────┘
                 │
                 ▼ (Bounded Tokio Channel: capacity = 64)
   ┌───────────────────────────┐
   │ Phase 2: Content Worker   │ ──► Compute 192 KB Sparse Sample Hash (64KB head+mid+tail)
   └─────────────┬─────────────┘      If duplicate sample exists: Compute Full BLAKE3
                 │                    Extract FFprobe media tracks (10s timeout guard)
                 ▼
   ┌───────────────────────────┐
   │ Database Commit & FTS Sync│ ──► Link blob_id, upsert `file_search_index` (FTS5 + Trigram)
   └───────────────────────────┘
```

---

## 5. Modular Monolith Workspace Topology (14 Domain Crates)

The backend is organized as a Cargo workspace with 14 modular domain crates (`crates/*`) and 2 service binaries (`services/*`). Each crate possesses an explicit single responsibility.

```
universalMediaHub/
├── Cargo.toml                    # Root workspace manifest with strict dependency versions
├── deny.toml                     # cargo-deny license & supply chain security rules
├── services/
│   ├── host/                     # UMH Primary Hub & Storage Node binary
│   └── relay/                    # UMH Standalone Blind Relay daemon
├── crates/
│   ├── umh-core/                 # Shared domain types, errors, config, telemetry
│   ├── umh-crypto/               # BLAKE3, Argon2id, Ed25519/X25519, AEAD, zeroize
│   ├── umh-identity/             # Accounts, Profiles, Argon2id PINs, TOTP MFA, sessions
│   ├── umh-security/             # Two-Tier RBAC, signed URLs, permission evaluator
│   ├── umh-storage/              # AsyncStorageEngine, openat2/Win32 path containment
│   ├── umh-indexing/             # 2-phase crawler, SQLite WAL dual-pool, Postgres parity
│   ├── umh-media/                # Media classification, metadata parsers, watch history
│   ├── umh-streaming/            # 4-stage decision cascade, HLS generator, FFmpeg supervisor
│   ├── umh-networking/           # 4-tier orchestrator, Happy Eyeballs, Zero-PII mDNS
│   ├── umh-files/                # Virtual filesystem, chunked upload/sync, .umh-versions
│   ├── umh-api/                  # Axum REST & WebSocket routes, SvelteKit asset embed
│   ├── umh-ai/                   # Disabled-by-default local AI abstraction & consent gate
│   ├── umh-plugins/              # Sandboxed WebAssembly (Wasmtime) runtime & manifests
│   └── umh-federation/           # Multi-hub federation, mutual Ed25519 auth, read-only sync
└── apps/
    ├── web/                      # SvelteKit 2 / Svelte 5 runes SPA
    ├── mobile/                   # Flutter Android / iOS client
    ├── desktop/                  # Flutter Windows / Linux / macOS client
    └── tv/                       # Flutter Android TV D-pad client (apps/tv)
```

### 5.1 Detailed Crate Specifications
| Crate Name | Architectural Responsibility & Scope | Key Public Types & Traits | Dependencies |
| :--- | :--- | :--- | :--- |
| **`umh-core`** | Fundamental types, error taxonomy (`UMHError`), configuration structs, and tracing telemetry. | `AppConfig`, `UMHError`, `Result<T>`, `DeviceId`, `RelativePath` | `serde`, `thiserror`, `tracing` |
| **`umh-crypto`** | Cryptographic primitives: BLAKE3 content hashing, Argon2id password hashing, Ed25519 signatures, X25519 DH, ChaCha20-Poly1305 AEAD, secure memory wiping. | `Blake3Hash`, `DeviceKeypair`, `AeadCipher`, `PasswordHasher` | `blake3`, `argon2`, `ed25519-dalek`, `x25519-dalek`, `chacha20poly1305`, `zeroize` |
| **`umh-identity`** | Account vs Profile lifecycle, Argon2id PIN verification, RFC 6238 TOTP MFA, bootstrap single-use tokens, session issuance. | `Account`, `Profile`, `PinHash`, `TotpSecret`, `SessionToken` | `umh-core`, `umh-crypto`, `uuid`, `chrono` |
| **`umh-security`** | Two-Tier RBAC engine (`Global Role` $\cap$ `Storage Root Grant` $\cap$ `Profile Policy`), signed streaming URL generation/verification, instant token revocation. | `RbacEvaluator`, `Role`, `Permission`, `SignedStreamUrl`, `RevocationList` | `umh-core`, `umh-crypto`, `umh-identity` |
| **`umh-storage`** | OS filesystem containment (`openat2 RESOLVE_BENEATH`, Win32 `GetFinalPathNameByHandleW`), Alternate Data Stream rejection, native change watchers. | `AsyncStorageEngine`, `StorageRoot`, `StorageRootStatus`, `DirEntry` | `umh-core`, `tokio`, `notify`, `async-trait` |
| **`umh-indexing`** | Bounded 2-phase directory indexing (512 / 64 queue limits), SQLite WAL dual-pool (`ReadPool` 16, `WritePool` 1), SQLx migrations, PostgreSQL parity. | `DatabasePool`, `MetadataCrawler`, `IndexTaskQueue`, `FileRecord` | `umh-core`, `umh-storage`, `sqlx`, `tokio` |
| **`umh-media`** | Media domain classification (Movies, Series, Music, Photos), sidecar metadata matching (.nfo, cover art), ID3/EXIF extraction, watch history tracker. | `MediaItem`, `MediaType`, `MediaMetadata`, `WatchHistoryTracker` | `umh-core`, `umh-indexing`, `chrono` |
| **`umh-streaming`** | Deterministic 4-stage playback decision cascade (`Direct Play` → `Remux` → `Audio Transcode` → `Full Transcode`), HLS segmenter, FFmpeg supervisor with RAII guards. | `StreamingEngine`, `PlaybackPlan`, `TranscodeSupervisor`, `HlsManifest` | `umh-core`, `umh-media`, `tokio` |
| **`umh-networking`**| 4-Tier Connection Orchestrator (LAN → Direct → Overlay → Relay), Happy Eyeballs prober, Zero-PII mDNS (`_umh._tcp.local.`), UPnP/PCP/NAT-PMP port leases. | `ConnectionOrchestrator`, `ConnectionTier`, `MdnsDiscovery`, `NatTraverser` | `umh-core`, `umh-crypto`, `tokio`, `mdns-sd`, `igd-next` |
| **`umh-files`** | Universal Virtual Filesystem (VFS) namespace, chunked resumable upload/download protocol, `.umh-staging`, `.umh-versions` retention, archive explorer. | `VirtualFileSystem`, `ChunkedTransferEngine`, `VersionManager` | `umh-core`, `umh-storage`, `umh-indexing` |
| **`umh-api`** | Axum HTTP/REST API endpoints, WebSocket real-time telemetry hub, SvelteKit static asset serving (`rust-embed`), OpenAPI 3.1 documentation. | `ApiServer`, `WebSocketHub`, `AppState`, `RouteHandlers` | `umh-core`, `umh-*` (all domain crates), `axum`, `tower-http`, `rust-embed` |
| **`umh-ai`** | Disabled-by-default local-first AI abstraction trait, unskippable Consent Gate, local ONNX/Whisper/CLIP execution interface. | `AIProvider`, `ConsentGate`, `TranscriptionResult`, `EmbeddingVector` | `umh-core`, `async-trait` |
| **`umh-plugins`** | Sandboxed WebAssembly plugin execution environment (`wasmtime`), capability manifest validator, permission boundary enforcement. | `WasmPluginHost`, `PluginManifest`, `PluginCapability` | `umh-core`, `wasmtime` |
| **`umh-federation`**| Read-only multi-hub federation protocol, mutual Ed25519 node authentication, remote catalog caching and search delegation. | `FederationManager`, `FederatedHub`, `RemoteCatalogCache` | `umh-core`, `umh-crypto`, `umh-networking` |

---

## 6. Layered Workspace Dependency Rules & Acyclic Graph

To enforce clean architectural decoupling, maintain testability, and prevent cyclic dependency compilation failures, the workspace is partitioned into **5 strict hierarchical layers**.

```mermaid
graph TD
    subgraph Layer4 ["Layer 4: Deployable Services & API"]
        HostService["services/host"]
        RelayService["services/relay"]
        UmhApi["crates/umh-api"]
    end

    subgraph Layer3 ["Layer 3: Application Features & Orchestration"]
        Streaming["crates/umh-streaming"]
        Files["crates/umh-files"]
        Plugins["crates/umh-plugins"]
        Federation["crates/umh-federation"]
    end

    subgraph Layer2 ["Layer 2: Domain Data, Media & Networking"]
        Indexing["crates/umh-indexing"]
        Media["crates/umh-media"]
        Networking["crates/umh-networking"]
        Ai["crates/umh-ai"]
    end

    subgraph Layer1 ["Layer 1: Security, Identity & Storage Engines"]
        Identity["crates/umh-identity"]
        Security["crates/umh-security"]
        Storage["crates/umh-storage"]
    end

    subgraph Layer0 ["Layer 0: Fundamental Core & Cryptography"]
        Core["crates/umh-core"]
        Crypto["crates/umh-crypto"]
    end

    HostService --> UmhApi
    HostService --> RelayService
    UmhApi --> Streaming
    UmhApi --> Files
    UmhApi --> Plugins
    UmhApi --> Federation

    Streaming --> Media
    Streaming --> Storage
    Files --> Indexing
    Files --> Storage
    Federation --> Networking

    Indexing --> Storage
    Media --> Indexing
    Networking --> Security

    Security --> Identity
    Identity --> Crypto
    Storage --> Core

    Crypto --> Core
    Identity --> Core
    Security --> Core
```

### 6.1 Architectural Invariants & Rules
1. **Strictly Acyclic:** Cyclic dependencies between crates are strictly forbidden and enforced by CI compiler passes.
2. **Downward-Only Dependencies:** Crates in higher layers may depend on crates in lower layers. Lower-layer crates **must never depend on higher-layer crates**.
3. **Core Independence:** `umh-core` and `umh-crypto` depend on zero other internal crates. They contain pure, reusable primitives.
4. **Service Isolation:** `services/relay` depends ONLY on `umh-core` and `umh-crypto`. It has zero dependencies on `umh-storage`, `umh-media`, `umh-indexing`, or `umh-streaming`, maintaining its lightweight footprint (< 15 MB RSS).

---

## 7. Public Interface Contracts & Error Handling Architecture

### 7.1 Unified Error Taxonomy (`umh-core`)
All crates standardize on the `UMHError` enum, enabling structured error propagation with HTTP status mapping and audit logging:

```rust
#[derive(Debug, thiserror::Error)]
pub enum UMHError {
    #[error("Storage I/O error: {0}")]
    Storage(#[from] StorageError),

    #[error("Security or RBAC violation: {0}")]
    Security(#[from] SecurityError),

    #[error("Authentication error: {0}")]
    Auth(#[from] AuthError),

    #[error("Database error: {0}")]
    Database(#[from] DatabaseError),

    #[error("Media processing or FFmpeg error: {0}")]
    Media(#[from] MediaError),

    #[error("Network orchestration error: {0}")]
    Network(#[from] NetworkError),

    #[error("Configuration error: {0}")]
    Config(String),
}
```

### 7.2 Primary Domain Trait Contracts
To facilitate mocking in unit tests and allow alternate implementations, all core subsystems are accessed via traits:
- `AsyncStorageEngine`: Defined in `umh-storage` for OS-agnostic contained file access.
- `SearchIndexEngine`: Defined in `umh-indexing` for FTS5 / Tantivy search abstraction.
- `TranscodeSupervisor`: Defined in `umh-streaming` for FFmpeg process lifecycle management.
- `ConnectionOrchestrator`: Defined in `umh-networking` for 4-tier parallel Happy Eyeballs connectivity.
- `RbacEvaluator`: Defined in `umh-security` for intersection permission evaluations.

---

## 8. Requirement Traceability Matrix

| Requirement ID | Requirement Scope | Crate / Service Mapping | Architectural Verification |
| :--- | :--- | :--- | :--- |
| **`FR-HOST-001`**| Zero-Cloud Self-Hosted Primary Hub Architecture | `services/host`, `crates/umh-api` | Sections 2, 3, 5 |
| **`FR-HOST-002`**| Persistent Metadata & State Database | `crates/umh-indexing` (SQLite WAL / Postgres) | Sections 3, 5.1 |
| **`FR-HOST-003`**| Unified Metadata Schema & Relational Modeling | `crates/umh-indexing` | Section 5.1 |
| **`FR-IAM-001..010`**| Identity, Pairing, Two-Tier RBAC, Audit Logging | `crates/umh-identity`, `crates/umh-security` | Sections 4.1, 5.1 |
| **`FR-STR-001..011`**| Storage Roots, Containment, 2-Phase Indexing | `crates/umh-storage`, `crates/umh-indexing` | Sections 4.4, 5.1 |
| **`FR-MED-001..008`**| Media Library, Metadata Parsing, Watch History | `crates/umh-media` | Sections 4.1, 5.1 |
| **`FR-STM-001..008`**| 4-Stage Decision Cascade, FFmpeg, HLS Streaming | `crates/umh-streaming` | Sections 4.1, 4.2, 5.1 |
| **`FR-NET-001..007`**| 4-Tier Networking, Zero-PII mDNS, Blind Relay | `crates/umh-networking`, `services/relay` | Sections 4.2, 5.1 |
| **`FR-FIL-001..008`**| Universal VFS, Chunked Staging, Deduplication | `crates/umh-files`, `crates/umh-indexing` | Sections 4.3, 4.4, 5.1 |
| **`FR-ADV-001..004`**| AI Consent Gate, Sandboxed Plugins, Dual License | `crates/umh-ai`, `crates/umh-plugins` | Section 5.1 |
| **`NFR-PERF-001..007`**| Latency, Throughput & 60 FPS Budgets | Whole Architecture | Sections 3, 4, 5 |
| **`NFR-RES-001..005`**| Memory, CPU, Transcode Scratch, Podman Budgets | Whole Architecture | Sections 3, 5.1, 6.1 |
| **`NFR-SEC-001..005`**| Path Containment, E2E Crypto, STRIDE Compliance | `crates/umh-security`, `crates/umh-crypto` | Sections 2, 4.2, 5.1 |
| **`NFR-REL-001..004`**| Crash Recovery, Failover <=5s, Poison Isolation | `crates/umh-indexing`, `crates/umh-networking` | Sections 4.2, 4.4 |
| **`AMB-01..05`** | Resolved Ambiguity Defaults | Whole Architecture | Sections 2, 3, 5, 6 |

---

## 9. Conclusion & Subphase 0.3.1 Sign-Off Recommendation

The system context, container topology, logical service boundaries, 14-crate modular monolith workspace, and acyclic dependency rules establish a clean, robust, and mathematically bounded architectural foundation for Universal Media Hub.

The Principal Architect and Lead Engineers recommend formal sign-off and approval of Subphase `0.3.1`.
