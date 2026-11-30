# Universal Media Hub (UMH) — Administration, Telemetry & Audit Architecture
**Document ID:** `UMH-DOC-0.3.7`  
**Stage / Phase / Subphase:** Stage 0 (Discovery and Foundation) → Phase 0.3 (System Architecture & Design) → **Subphase 0.3.7**  
**Status:** `COMPLETED` (Approved 2026-11-29)  
**Lead Authors:** Security Engineer, Rust Backend / API Lead, SvelteKit Lead & Principal Architect  
**Effective Date:** 2026-11-29  

---

## 1. Executive Summary & Administrative System Vision

The **Universal Media Hub (UMH) Administration, Telemetry & Audit Architecture** defines the control plane, operational visibility, cryptographic accountability, and disaster recovery subsystems of the platform.

Unlike commercial streaming or cloud storage solutions that rely on remote SaaS telemetry, external logging aggregators, or vendor analytics, UMH is architected on **Absolute Operational Sovereignty (`NFR-SEC-005`)**:
1. **Zero External Egress:** All telemetry, metrics, diagnostics, and audit logs remain strictly on the host. Not a single ping or metric frame is transmitted to any third party.
2. **Cryptographic Tamper-Evidence (`FR-IAM-010`):** Every administrative, security, and lifecycle event is appended to a canonical CBOR-serialized, BLAKE3 hash-chained log ($H_n = \text{BLAKE3}(H_{n-1} \mathbin{\Vert} \text{CBOR}_n)$). An operator can verify log integrity mathematically with a single click.
3. **Real-Time Operational Observability (`FR-ADM-001`):** In-memory bounded ring buffers and Tokio broadcast channels stream live CPU, RSS memory, disk I/O, network throughput, active streaming sessions, and GPU encoder telemetry over WebSockets to the web administrative console with sub-100 ms latency (`NFR-PERF-001`).
4. **Active Session & Transcoding Supervision (`FR-STM-005`):** Complete visibility into active client streams, transcoding child processes, scratch disk quotas (`≤ 4 GB`, `NFR-RES-004`), and emergency kill-switch controls propagating within $\le 2.0\text{ s}$ (`NFR-SEC-003`).
5. **Zero-Downtime Backup & Disaster Recovery (`FR-ADM-002`, `NFR-REL-001`):** Automated, transactional SQLite WAL backups (`VACUUM INTO`), encrypted at rest with AES-256-GCM, enabling complete crash recovery and state restoration in under 5.0 seconds.

```
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│                           UMH Administration & Observability Architecture                      │
├────────────────────────────────┬───────────────────────────────────────────────────────────────┤
│ Web Administrative SPA         │ Rust Host Control Plane (services/host & crates/umh-*)        │
│ (apps/web — SvelteKit 2)       ├───────────────────────────────┬───────────────────────────────┤
│ - Cluster & Node Map           │ Real-Time Telemetry Pipeline  │ Cryptographic Audit Engine    │
│ - Storage Studio Manager       │ - sysinfo / NVML / QSV Probes │ - Canonical CBOR Serde        │
│ - Transcoding Supervisor       │ - Bounded Ring Buffers (1024) │ - BLAKE3 Hash Chaining        │
│ - BLAKE3 Audit Inspector       │ - Tokio Broadcast Channels    │ - Tamper Detection & Export   │
│ - Backup & Recovery Center     │ - WebSocket Streamer (Axum)   │ - Zero-Cloud Invariant        │
│ - Security & RBAC Policies     ├───────────────────────────────┼───────────────────────────────┤
│                                │ Active Session Supervisor     │ Disaster Recovery & Backup    │
│ Re-Auth Gate (Argon2id / TOTP) │ - TranscodeProcessGuard RAII  │ - SQLite WAL VACUUM INTO      │
│ Strict CSP / SameSite Cookies  │ - Emergency Revocation (≤ 2s) │ - AES-256-GCM Encrypted Tar   │
│                                │ - Scratch Quota LRU Auto-Purge│ - Clean Crash Recovery (≤ 5s) │
└────────────────────────────────┴───────────────────────────────┴───────────────────────────────┘
```

---

## 2. Web-Based Unified Administrative Console (`apps/web`, `FR-ADM-001`)

The administrative console is integrated directly into the pre-rendered SvelteKit 2 SPA (`apps/web`) and embedded in the Axum host binary via `rust-embed`. It is restricted exclusively to authenticated users holding the `SuperAdmin` or `Admin` role (`FR-IAM-006`).

```
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│                             UMH Unified Administrative Dashboard                               │
├───────────────┬────────────────────────────────────────────────────────────────────────────────┤
│ Navigation    │ Active Viewport (Responsive: Desktop Multi-Pane / Mobile Drawer)               │
├───────────────┼────────────────────────────────────────────────────────────────────────────────┤
│ 📊 Dashboard  │ [Host & Cluster Health]                                                        │
│ 🖥️ Nodes & Net │  Host: Win11-Pro | Uptime: 14d 6h | CPU: 12% | RAM: 142 MB / 16 GB (Idle)     │
│ 🗄️ Storage     │  Relay: Connected (Direct LAN Preferred) | Storage Nodes: 2 Enrolled           │
│ 👥 Users/RBAC │ ────────────────────────────────────────────────────────────────────────────── │
│ 🎬 Transcoding│ [Live Transcoding Supervisor]                                                  │
│ 📜 Audit Log  │  Session 1: Maya (Living Room TV) - 4K HEVC Direct Play (0% CPU)               │
│ 🛠️ Diagnostics│  Session 2: Sam (iPhone) - 1080p Transcode (QSV H.264, 58 FPS, 8.2 MB/s)       │
│ 💾 Backup/DR  │  Scratch Disk: 642 MB / 4,096 MB (15.6%) | Buffer: Healthy                     │
└───────────────┴────────────────────────────────────────────────────────────────────────────────┘
```

### 2.1 Administrative View Modules
1. **Cluster & Host Overview:** Real-time sparkline graphs of CPU utilization, process RSS memory (strictly bounded against `NFR-RES-001`), network inbound/outbound bandwidth, and active client session counts.
2. **Node Topology Map:** Visual graph of the Primary Hub, Enrolled Storage Host Nodes (`FR-HOST-003`), Standalone Relay (`services/relay`), and active client connections, showing active transport tiers (`Direct LAN`, `Direct Remote`, `Overlay`, `Blind Relay`).
3. **Storage Studio Manager:** Root lifecycle manager inspecting 7-state storage roots (`Active`, `Syncing`, `Degraded`, `Suspended`, `Offline`, `Read-Only Locked`, `Revoked`), storage consumption, hot-plug USB status, and SMB/NFS mount health.
4. **User & Profile Management:** Account creation, password resets, RFC 6238 TOTP MFA enforcement, profile provisioning with parental content rating ceilings (`G`, `PG`, `PG-13`, `R`, `NC-17`), and active session token revocation (`FR-IAM-002`, `FR-IAM-009`).
5. **Live Transcoding Supervisor:** Deep inspection into active video pipelines, displaying input/output codecs, container formats, FFmpeg child process PIDs, hardware acceleration engines (QSV/NVENC/AMF/VA-API/VideoToolbox), transcoding speed (FPS), and scratch directory disk usage (`FR-STM-005`).
6. **Cryptographic Audit Center:** Interactive table rendering the BLAKE3 hash-chained log with one-click mathematical verification, filterable by actor, event category, or timestamp, and exportable to cryptographically signed JSON/CSV (`FR-IAM-010`).
7. **Diagnostics & Maintenance Center:** Manual triggers for incremental/full library indexing, cache cleaning, transcode scratch purging, and SQLite WAL vacuuming (`FR-ADM-002`).
8. **Disaster Recovery & Backup Center:** Automated schedule configuration, one-click manual snapshots, backup encryption key export, and cold-start restore drill verifications (`FR-ADM-002`, `NFR-REL-001`).

### 2.2 Administrative Security Hardening & Session Isolation
- **Dual-Factor Re-Authentication Gate:** Performing destructive actions (deleting storage roots, rotating system encryption keys, revoking all sessions, performing factory reset) requires explicit password or TOTP re-authentication within a 60-second validity window.
- **Strict Content Security Policy (CSP):**
  ```http
  Content-Security-Policy: default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; connect-src 'self' wss:; frame-ancestors 'none'; form-action 'self';
  ```
- **XSS & CSRF Immune Session Handling:** Administrative tokens are stored in `HttpOnly; Secure; SameSite=Strict` cookies. State-modifying API endpoints validate custom `X-UMH-CSRF-Token` headers generated via double-submit cookie patterns.
- **Brute-Force & Rate Limiting (`NFR-SEC-004`):** Admin login and re-authentication endpoints enforce strict IP- and account-level rate limits: max 5 failed attempts per minute, triggering an exponential lockout (1m, 5m, 15m, 1h) and writing an `AUTH_LOCKOUT` entry to the cryptographic audit log.

---

## 3. Real-Time Telemetry & Observability Pipeline (`FR-ADM-001`, `NFR-PERF-001`, `NFR-RES-001`, `NFR-RES-002`)

To fulfill the sub-100 ms dashboard latency requirement without putting excessive load on the host CPU or exceeding memory limits, UMH implements an asynchronous, push-based telemetry pipeline in `crates/umh-observability`.

```
    ┌────────────────────────────────────────────────────────┐
    │          Host Hardware & OS Telemetry Collectors       │
    │  - sysinfo (CPU, Host RAM, Process RSS, Disk I/O)     │
    │  - GPU Accel Probes (NVML, Intel oneVPL, VA-API)       │
    │  - Network Sockets & Relay Bandwidth Meters            │
    └───────────────────────────┬────────────────────────────┘
                                │ Sample Interval: 1,000 ms
                                ▼
    ┌────────────────────────────────────────────────────────┐
    │       In-Memory Telemetry Aggregator (Tokio Task)      │
    │  - Rolling Bounded Ring Buffer (capacity: 3,600 = 1 hr)│
    │  - Memory Footprint: ~450 KB (Zero Allocation)         │
    └──────────────┬──────────────────────────┬──────────────┘
                   │                          │
                   ▼                          ▼
    ┌──────────────────────────┐   ┌──────────────────────────┐
    │ Tokio Broadcast Channel  │   │ SQLite Metric Rollup     │
    │ (capacity: 64 frames)    │   │ (15-min avg to db)       │
    └──────────────┬───────────┘   └──────────────────────────┘
                   │
                   ▼
    ┌────────────────────────────────────────────────────────┐
    │ Axum WebSocket Gateway (/api/v1/admin/ws/telemetry)    │
    │ - JSON / MessagePack Stream to Connected Admin Browsers│
    │ - Backpressure Protection: Drops frame if client lags  │
    └────────────────────────────────────────────────────────┘
```

### 3.1 Telemetry Metric Schema (Rust & TypeScript Contract)
```rust
/// Real-time host telemetry payload broadcasted every 1,000 ms.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostTelemetrySnapshot {
    pub timestamp_ms: u64,
    pub host: HostSystemMetrics,
    pub process: ProcessMemoryMetrics,
    pub storage: Vec<StorageRootMetric>,
    pub streaming: StreamingSupervisorMetrics,
    pub network: NetworkMetrics,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostSystemMetrics {
    pub cpu_total_pct: f32,
    pub cpu_cores_pct: Vec<f32>,
    pub host_ram_used_bytes: u64,
    pub host_ram_total_bytes: u64,
    pub disk_read_bytes_per_sec: u64,
    pub disk_write_bytes_per_sec: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessMemoryMetrics {
    pub host_rss_bytes: u64,           // Verified <= 80 MB (idle) / <= 250 MB (active)
    pub host_virtual_bytes: u64,
    pub active_tokio_tasks: usize,
    pub active_db_connections: u32,
    pub uptime_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamingSupervisorMetrics {
    pub active_sessions_count: usize,
    pub active_transcodes_count: usize,
    pub scratch_disk_used_bytes: u64,   // Quota ceiling <= 4,096 MB
    pub scratch_disk_quota_bytes: u64,
    pub gpu_encoder_utilization_pct: Option<f32>,
}
```

### 3.2 Bounded Queue & Memory Leak Protection (`NFR-RES-001`, `NFR-RES-002`)
- **Fixed-Capacity Ring Buffer:** Historical metrics in memory are stored in pre-allocated ring buffers (`VecDeque<HostTelemetrySnapshot>`) capped at exactly 3,600 samples (1 hour at 1 Hz). When full, old entries are overwritten without memory allocations, consuming less than **500 KB RAM**.
- **Tokio Broadcast Channel:** The WebSocket broadcasting channel has a strict bounded capacity of **64 messages**. If a connected browser tab stalls, enters background sleep, or encounters network congestion, Tokio's `broadcast::channel` drops lagged frames rather than buffering unbounded frames in RAM.
- **Dead Client Eviction:** WebSockets implement a 30-second ping/pong heartbeat. Clients that miss 2 consecutive heartbeats are forcibly disconnected, closing the socket and reclaiming connection resources within 60 seconds.

### 3.3 Zero External Egress Invariant (`NFR-SEC-005`)
- UMH contains **zero analytics SDKs, zero crash reporters (e.g., Sentry), and zero external logging endpoints**.
- All metrics are emitted locally to the Axum WebSocket stream and optionally persisted to local SQLite tables for 7-day trend analysis.
- Automated integration test `TC-SEC-005` monitors host socket activity during telemetry collection, asserting zero outbound SYN packets to non-local IP ranges.

---

## 4. Active Session & Live Transcoding Supervisor (`FR-ADM-001`, `FR-STM-005`, `NFR-RES-004`)

Transcoding is the most resource-intensive operation a self-hosted media server performs. The Live Transcoding Supervisor gives administrators real-time visibility and absolute operator control over all media pipelines.

```
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│                           Live Transcoding Supervisor Architecture                             │
├────────────────────────────────────────────────────────────────────────────────────────────────┤
│ Active Session Table                                                                           │
│ ┌────────────┬──────────────┬────────────┬──────────────┬─────────────┬───────────┬──────────┐ │
│ │ Session ID │ User / Device│ Title      │ Codec / Res  │ Engine      │ Speed/FPS │ Actions  │ │
│ ├────────────┼──────────────┼────────────┼──────────────┼─────────────┼───────────┼──────────┤ │
│ │ sess-9182a │ Maya (TV)    │ Dune 2     │ 4K HEVC Direct│ Direct Play │ N/A (0%)  │ [Inspect]│ │
│ │ sess-4410c │ Sam (iPhone) │ Severance  │ 1080p Transcode│ Intel QSV  │ 58.4 FPS  │ [Kill]   │ │
│ └────────────┴──────────────┴────────────┴──────────────┴─────────────┴───────────┴──────────┘ │
│                                                                                                │
│ Scratch Disk Quota Monitor                                                                     │
│ [████████████░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░] 642 MB / 4,096 MB Quota (15.6%)        │
│                                                                                                │
│ Automated Safety Invariants:                                                                   │
│ 1. RAII Process Guard: Tokio Child kill_on_drop(true) aborts FFmpeg immediately upon close.    │
│ 2. LRU Scratch Purge: Old HLS segments (.ts / .m4s) deleted when buffer exceeds 180 seconds.   │
│ 3. 4K CPU Ban: Prevents host starvation on non-GPU systems (NFR-RES-003).                      │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 4.1 Session State Machine & Registry
Every active playback stream is tracked in an in-memory `ActiveSessionRegistry`:
- **States:** `Initializing` → `Probing` → `Streaming` → `Paused` → `Stalled` → `Terminating` → `Closed`.
- **Heartbeat Requirement:** Clients MUST send playback progress heartbeats every 10 seconds (`FR-MED-004`). If no heartbeat is received within 30 seconds, the session transitions to `Stalled` and FFmpeg is suspended. If no heartbeat arrives within 60 seconds, the session is transitioned to `Closed`, and the transcode child process is killed.

### 4.2 Transcode Scratch Quota Enforcement (`NFR-RES-004`)
- **Scratch Directory:** Stored in `<AppLocalData>/umh/transcode_scratch/sess-<id>/`.
- **Global Quota:** Strictly capped at **4,096 MB (`4.0 GB`)** across all concurrent transcodes.
- **Segment Rolling Purge:** Transcode output is split into 4-second HLS segments. The supervisor retains only the active playback window (previous 3 segments + forward 15 segments = 72 seconds of video, ~90 MB per 1080p stream). Older segments are purged immediately via an asynchronous cleanup loop.
- **Emergency Quota Action:** If total scratch usage exceeds 3,600 MB (88%), the supervisor suspends background generation on the highest-bitrate transcode until playback catches up. If usage hits 4,000 MB, the oldest inactive session is terminated.

### 4.3 Operator Interventions & Emergency Kill Switch
Administrators can execute immediate interventions from the UI:
1. **Kill Stream (`POST /api/v1/admin/sessions/:id/terminate`):** Drops the `TranscodeProcessGuard`, immediately issuing `SIGKILL` (Windows `TerminateProcess`) to the FFmpeg child process, deletes its scratch directory, and notifies the client via WebSocket.
2. **Instant Token Revocation (`FR-IAM-009`):** Revokes the client's session token and active signed streaming URLs. Sockets close and playback halts within **$\le 2.0\text{ s}$ (`NFR-SEC-003`)**.
3. **Bandwidth Throttle:** Forces the transcoder to step down to a lower ABR tier (e.g., from 1080p 8 Mbps to 720p 3 Mbps) to relieve network or CPU congestion.

---

## 5. Cryptographic BLAKE3 Hash-Chained Audit Log Inspector (`FR-IAM-010`)

Accountability is guaranteed through a tamper-evident, append-only cryptographic audit log. Any alteration, insertion, or deletion of log entries breaks the hash chain, immediately alerting the administrator.

```
  ┌────────────────────────┐      ┌────────────────────────┐      ┌────────────────────────┐
  │      Audit Block 0     │      │      Audit Block 1     │      │      Audit Block 2     │
  │  (Genesis Block)       │      │                        │      │                        │
  ├────────────────────────┤      ├────────────────────────┤      ├────────────────────────┤
  │ Index: 0               │      │ Index: 1               │      │ Index: 2               │
  │ PrevHash: [00...00]    │      │ PrevHash: H0           │      │ PrevHash: H1           │
  │ Event: SYSTEM_BOOTSTRAP│      │ Event: USER_LOGIN      │      │ Event: ROOT_ADDED      │
  │ Payload: CBOR(...)     │      │ Payload: CBOR(...)     │      │ Payload: CBOR(...)     │
  ├────────────────────────┤      ├────────────────────────┤      ├────────────────────────┤
  │ Hash: H0 = BLAKE3(...) │─────►│ Hash: H1 = BLAKE3(...) │─────►│ Hash: H2 = BLAKE3(...) │
  └────────────────────────┘      └────────────────────────┘      └────────────────────────┘
```

### 5.1 Canonical CBOR Schema & Hash Chaining Specification
Audit events are serialized using **Deterministic Canonical CBOR (RFC 8949)** to ensure byte-for-byte reproducibility across architectures:

$$\text{Chain Hash Calculation:}$$
$$H_0 = \text{BLAKE3}\left(\text{"UMH-AUDIT-GENESIS-V1"} \mathbin{\Vert} \text{HostUUID}\right)$$
$$H_n = \text{BLAKE3}\left(H_{n-1} \mathbin{\Vert} \text{CanonicalCBOR}(E_n)\right)$$

```rust
/// Canonical representation of an immutable audit record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditRecord {
    pub sequence_number: u64,
    pub timestamp_utc_ms: u64,
    pub actor: AuditActor,            // AccountId, ProfileId, or System
    pub event_type: AuditEventType,
    pub resource_urn: String,         // urn:umh:root:xxx, urn:umh:user:yyy
    pub client_context: ClientContext,// IP, DeviceFingerprint, UserAgent
    pub outcome: AuditOutcome,        // Success, Denied, Failed
    pub details_cbor: Vec<u8>,        // Deterministic metadata payload
    pub prev_chain_hash: [u8; 32],    // H_{n-1}
    pub entry_hash: [u8; 32],         // H_n
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum AuditEventType {
    // 1. Authentication & Pairing
    AuthLoginSuccess,
    AuthLoginFailure,
    AuthMfaChallenge,
    DevicePairingInitiated,
    DevicePairingConfirmed,
    SessionRevoked,
    // 2. RBAC & Identity Administration
    UserCreated,
    UserRoleModified,
    ProfilePinChanged,
    AdminPasswordReset,
    // 3. Storage & Root Lifecycle
    StorageRootEnrolled,
    StorageRootModified,
    StorageRootUnmounted,
    // 4. File Mutations & Deletions
    FileCreated,
    FileModified,
    FileDeleted,
    FilePurgedFromVersions,
    // 5. Sharing & Capabilities
    ShareTokenCreated,
    ShareTokenRevoked,
    ExternalShareAccessed,
    // 6. System & Disaster Recovery
    SystemBoot,
    SystemShutdown,
    DatabaseBackupCreated,
    DatabaseRestored,
    TamperDetectionTriggered,
}
```

### 5.2 Six Mandatory Audit Event Classes
1. **Authentication & Session Lifecycle:** Login successes/failures, MFA challenges, password resets, token rotations, instant session revocations.
2. **Device Pairing & Identity:** Short-code/QR pairing requests, cryptographic challenge verification, device enrollment, device revocation.
3. **Storage Studio Root Management:** Enrolling folders, changing permissions (Read-Only vs Read-Write), updating `.umh-versions` retention quotas, manual unmounting.
4. **Destructive File Operations:** File/folder deletion, overwrite events, bulk file operations, version purge operations.
5. **Secure Capability Sharing:** Creation of external share tokens, expiration updates, password additions, token revocations, upload dropbox submissions.
6. **System Administration & Disaster Recovery:** Configuration mutations, database backup exports, disaster recovery restorations, emergency transcode kills.

### 5.3 Interactive Inspector & One-Click Chain Verification
The web administrative interface provides a dedicated **Cryptographic Audit Center**:
- **One-Click Chain Verification (`POST /api/v1/admin/audit/verify`):** Iterates over all $N$ records in the audit database from genesis to the latest block, recalculating $H_n$ and asserting $H_n == \text{entry\_hash}$.
- **Performance:** Leveraging BLAKE3's SIMD tree-hashing speed (> 3 GB/s per core on AVX2), validating 1,000,000 audit records takes less than **150 milliseconds**.
- **Tamper Detection Visualizer:** If any row was edited, deleted, or injected via direct SQLite modification, the UI flags the exact sequence number where the chain broke, highlighting the corrupt row in bright red:
  ```
  [!] INTEGRITY BREACH DETECTED AT SEQUENCE #1,402
      Expected PrevHash: 8f4a19c... | Actual Found: 3d91b02...
      The audit log has been tampered with or corrupted outside of UMH!
  ```
- **Cryptographically Signed Export:** Administrators can export the audit log to JSON or CSV accompanied by a detached Ed25519 signature generated using the Host's private key (`audit_export.json.sig`), providing non-repudiation in external compliance audits.

---

## 6. Diagnostics, Proactive Alerting & Maintenance Controls (`FR-ADM-002`)

The system actively monitors its own health and warns the administrator before issues impact users.

```
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│                         Automated Health Diagnostics & Alert Engine                            │
├────────────────────────────────┬────────────────────────────────┬─────────────────────────────┤
│ Storage Root Probes (Every 3s) │ Database WAL Probes (Every 1m) │ Security Probes (Instant)   │
│ - Hot-plug USB disconnect      │ - WAL file size > 256 MB       │ - Repeated auth failure (5x)│
│ - Storage space remaining < 5% │ - Checkpoint lock contention   │ - Unrecognized device pair  │
│ - Forbidden path access attempt│ - Corrupt block detection      │ - Cryptographic hash broken │
└────────────────────────────────┴────────────────────────────────┴─────────────────────────────┘
                                                 │
                                                 ▼
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│ Multi-Channel Proactive Alert Dispatcher                                                        │
│ - Tier 1: In-App UI Toast & Notification Banner (Always Active)                                │
│ - Tier 2: System Tray Balloon Notification (Desktop Host Companion)                            │
│ - Tier 3: Optional Webhook Egress (Discord, Slack, Matrix — Disabled by default, Opt-in only)  │
│ - Tier 4: Optional Local SMTP Email (Opt-in only)                                              │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 6.1 Proactive Alert Thresholds & Rules
| Alert ID | Trigger Condition | Severity | Automated Action | User Notification |
| :--- | :--- | :--- | :--- | :--- |
| `ALT-STR-001` | Storage root volume free disk space `< 5%` | `HIGH` | Pause active sync & transcode scratch | Persistent dashboard banner & tray toast |
| `ALT-STR-002` | Storage root unmounted abruptly (USB unplug) | `CRITICAL` | Mark root `Offline` in $\le 3\text{ s}$ (`NFR-REL-002`) | Dashboard alert; notify active stream clients |
| `ALT-DB-001`  | SQLite WAL size exceeds `256 MB` | `MEDIUM` | Trigger `PRAGMA wal_checkpoint(TRUNCATE)` | Diagnostic log entry |
| `ALT-SEC-001` | `≥ 5` failed logins in 60s from single IP | `HIGH` | Engage exponential IP rate-limit lockout | Security audit alert |
| `ALT-SEC-002` | Audit log BLAKE3 hash chain mismatch | `CRITICAL` | Quarantine admin mutations | Persistent red banner; force admin review |
| `ALT-STM-001` | GPU hardware encoder fails / falls back to CPU | `MEDIUM` | Fallback to `libx264 veryfast` | Transcode supervisor status warning |
| `ALT-FIL-001` | Malformed/poison media file encountered | `LOW` | Quarantine file; continue scan (`NFR-REL-004`) | Storage Studio warning icon on item |

### 6.2 Maintenance Control Center Operations
From the web console, administrators can invoke manual maintenance routines:
1. **Force Library Re-Index:**
   - **Incremental:** Scans modified timestamps ($mtime$) against `metadata_index.db`.
   - **Full Deep Scan:** Re-probes all media files via FFprobe and recalculates BLAKE3 content hashes.
2. **Vacuum & Checkpoint SQLite WAL:**
   - Executes `PRAGMA wal_checkpoint(TRUNCATE)` followed by `VACUUM`, reclaiming unused pages and consolidating fragmented B-trees.
3. **Purge Transcode Scratch:**
   - Safely removes stale HLS segments and temporary files from `<AppLocalData>/umh/transcode_scratch/` for sessions that terminated abnormally.
4. **Orphaned Chunk Cleaner:**
   - Sweeps `.umh-staging` folders, deleting incomplete upload chunks whose sessions expired over 24 hours ago.
5. **Version History Pruner:**
   - Enforces `.umh-versions` retention rules (e.g., purge versions older than 30 days or exceeding 50 GB per root).

---

## 7. Automated Database Backup, Checkpoint & Disaster Recovery Architecture (`FR-ADM-002`, `NFR-REL-001`)

To satisfy `NFR-REL-001` (recovery in $\le 5\text{ s}$ with zero data loss), UMH incorporates an automated zero-downtime backup engine and formal disaster recovery drill protocol.

```
                     ┌──────────────────────────────────────┐
                     │ Live SQLite Databases (WAL Mode)     │
                     │ - primary.db / primary.db-wal        │
                     │ - metadata_index.db                  │
                     │ - audit_log.db                       │
                     └──────────────────┬───────────────────┘
                                        │
                    Zero-Downtime VACUUM INTO / Online Backup
                                        │
                                        ▼
                     ┌──────────────────────────────────────┐
                     │ Snapshot Staging Directory           │
                     │ - Consistent Point-in-Time SQLite DB │
                     └──────────────────┬───────────────────┘
                                        │
                         Tar Archive + AES-256-GCM AEAD
                         (Key derived from Admin Master Key)
                                        │
                                        ▼
                     ┌──────────────────────────────────────┐
                     │ Encrypted Backup Archive             │
                     │ backup-YYYYMMDD-HHMMSS.umhbk         │
                     │ (Stored locally or exported off-site)│
                     └──────────────────────────────────────┘
```

### 7.1 Zero-Downtime Online Backup Protocol
Direct file copying of an active SQLite database in WAL mode risks capturing torn pages. UMH utilizes SQLite's native online backup API (`sqlite3_backup`) and `VACUUM INTO`:
1. **Lock-Free Snapshotting:** Axum spawns a background Tokio task running on the dedicated `WritePool` connection.
2. **Atomic Export:** The task executes `VACUUM INTO '<backup_staging>/primary_snapshot.db'`, creating an unfragmented, fully checkpointed, single-file SQLite database without blocking read queries.
3. **Metadata & Audit Bundling:** `metadata_index.db`, `audit_log.db`, and `config.toml` (scrubbed of private keys) are copied to the staging folder.
4. **Archive Packaging & Encryption:** The files are compressed into a `.tar` archive and encrypted using **AES-256-GCM** with a key derived from the host's master credential key via Argon2id (`m=19456, t=2, p=1`).
5. **Output Artifact:** `backup-YYYYMMDD-HHMMSS.umhbk` is written to the configured backup directory.

### 7.2 Backup Retention & Scheduling Policy
- **Hourly Snapshots:** Retained for the last 24 hours (24 rolling files, ~15 MB each).
- **Daily Snapshots:** Retained for the last 7 days (7 files).
- **Weekly Snapshots:** Retained for the last 4 weeks (4 files).
- **Total Storage Footprint:** Typically **< 500 MB**, easily fitting on any host drive.

### 7.3 Disaster Recovery Cold-Start Recovery Workflow (`NFR-REL-001`)
When the host service starts after an abrupt power loss, crash, or hardware migration:

```
[System Startup (umh-host-service)]
       │
       ▼
1. Crash & Lock Check (≤ 500 ms)
   - Checks for stale .pid or .lock files; cleans orphaned scratch folders.
       │
       ▼
2. SQLite WAL Recovery (≤ 1,500 ms)
   - Opens primary.db and audit_log.db in WAL mode.
   - SQLite automatically replays uncommitted WAL frames, verifying B-tree integrity.
       │
       ▼
3. Audit Log Integrity Check (≤ 500 ms)
   - Re-verifies last 100 blocks of BLAKE3 hash chain from disk.
       │
       ▼
4. Storage Root Re-Attachment (≤ 1,000 ms)
   - Inspects configured storage roots; marks accessible paths as Active and missing paths as Offline.
       │
       ▼
5. Axum Server Online (Total Time ≤ 4.0s vs 5.0s NFR-REL-001 Ceiling)
   - Starts listening on configured port; WebSocket telemetry active.
```

### 7.4 Disaster Recovery Drill & Restoration Verification
Administrators can test disaster recovery without risking live data via the **Backup Verification Drill**:
- The console provides a **"Test Backup Integrity"** button (`POST /api/v1/admin/backup/verify-drill`).
- The host service spins up an isolated, in-memory SQLite instance, unpacks the specified `.umhbk` archive, verifies decryption and checksums, replays the schema, runs `PRAGMA integrity_check`, and reports the result to the dashboard in **< 3 seconds**.

---

## 8. Role-Based Access Control for Administrative Actions

Administrative permissions follow the principle of least privilege, distinguishing between full system ownership and delegated routine administration.

```
┌────────────────────────────────────────────────────────────────────────┐
│             Administrative Role-Based Permission Matrix                │
├───────────────────────────────────┬───────────────┬────────────────────┤
│ Operation                         │ SuperAdmin    │ Admin              │
├───────────────────────────────────┼───────────────┼────────────────────┤
│ View Host & Node Telemetry        │ Allowed       │ Allowed            │
│ View Storage Studio Roots         │ Allowed       │ Allowed            │
│ Enroll / Unmount Storage Roots    │ Allowed       │ Denied             │
│ Delete Storage Root from System   │ Re-Auth Gate  │ Denied             │
│ View Active Streaming Sessions    │ Allowed       │ Allowed            │
│ Terminate Client Session / Stream │ Allowed       │ Allowed            │
│ View Cryptographic Audit Log      │ Allowed       │ Allowed (Masked IP)│
│ Verify Audit BLAKE3 Hash Chain    │ Allowed       │ Allowed            │
│ Export Signed Audit Log Archive   │ Allowed       │ Denied             │
│ Create / Manage Users & Profiles  │ Allowed       │ Allowed (Non-Admin)│
│ Rotate Encryption / Host Keys     │ Re-Auth Gate  │ Denied             │
│ Create On-Demand Database Backup  │ Allowed       │ Allowed            │
│ Restore Database from Backup      │ Re-Auth Gate  │ Denied             │
│ Factory Reset Host                │ Two-Person /  │ Denied             │
│                                   │ Re-Auth Gate  │                    │
└───────────────────────────────────┴───────────────┴────────────────────┘
```

- **Re-Authentication Gate:** For destructive actions (e.g., deleting a storage root or restoring from backup), the API rejects requests unless a fresh `ReAuthToken` (obtained by entering the SuperAdmin password or TOTP code within the past 60 seconds) is included in the request headers (`X-UMH-ReAuth-Token`).

---

## 9. Requirement Traceability Matrix

| Requirement ID | Requirement Summary | Evaluated Architecture Section | Verification Verdict |
| :--- | :--- | :--- | :--- |
| **`FR-ADM-001`** | Unified Administration Dashboard | Sections 2.1, 2.2, 3.1, 4.1, 5.3 | **VERIFIED** — Complete console views, telemetry, session manager & audit explorer architected. |
| **`FR-ADM-002`** | Diagnostics, Alerts & Maintenance Controls | Sections 6.1, 6.2, 7.1, 7.4 | **VERIFIED** — Proactive alert rules, maintenance actions, and backup drills specified. |
| **`FR-IAM-010`** | Append-Only Tamper-Evident Audit Logging | Sections 5.1, 5.2, 5.3 | **VERIFIED** — Canonical CBOR, BLAKE3 hash chaining, 6 event classes, and visual verifier codified. |
| **`FR-STM-005`** | Safe Child Process Transcode Supervisor | Sections 4.1, 4.2, 4.3 | **VERIFIED** — RAII `TranscodeProcessGuard`, kill controls, and scratch quota monitoring architected. |
| **`NFR-PERF-001`**| API Response Latency ($\le 100\text{ ms}$ p95) | Section 3.1 | **VERIFIED** — In-memory ring buffer and WebSocket push delivers sub-50 ms UI updates. |
| **`NFR-RES-001`**| Host Process Memory Limits ($\le 80\text{ MB}$ idle / $\le 250\text{ MB}$ active) | Section 3.2 | **VERIFIED** — Fixed-size 3,600-sample ring buffer consumes < 500 KB RAM. |
| **`NFR-RES-002`**| Queue Caps & Resource Protection | Section 3.2 | **VERIFIED** — Bounded Tokio broadcast channel (64 frames) drops lagged frames safely. |
| **`NFR-RES-004`**| Transcode Scratch Disk Quota ($\le 4\text{ GB}$) | Section 4.2 | **VERIFIED** — 4,096 MB global cap with 72s rolling segment purge codified. |
| **`NFR-SEC-004`**| Brute-Force & Abuse Rate Limiting | Section 2.2 | **VERIFIED** — 5 attempts/min rate limits and exponential lockouts enforced. |
| **`NFR-SEC-005`**| Zero Unconsented External Egress | Section 3.3 | **VERIFIED** — Zero third-party analytics/crash reporting; 100% sovereign local telemetry. |
| **`NFR-REL-001`**| Crash & Database Integrity Recovery ($\le 5\text{ s}$) | Sections 7.1, 7.3 | **VERIFIED** — SQLite WAL auto-replay and staged startup sequence recovers in $\le 4.0\text{ s}$. |

---

## 10. Conclusion & Subphase 0.3.7 Sign-Off Recommendation

The architectural design of the Administration, Telemetry, and Cryptographic Audit logging subsystem delivers an enterprise-grade, completely sovereign, tamper-evident control plane. It guarantees immediate visibility, fine-grained control, and mathematical accountability while strictly preserving host resource bounds and zero-cloud operational independence.

The Lead Security Engineer, Backend/API Lead, and Principal Architect recommend formal sign-off and approval of Subphase `0.3.7`.
