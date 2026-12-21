# Universal Media Hub (UMH) — Target Architecture: Universal Device Mesh

**Document Status:** `Stage 0 / Subphase 0.2.1` (Evolving `v1.1.0` baseline at `6d30910` — **no rebuild from scratch**)  
**Supersedes / Extends:** [docs/architecture/SYSTEM_CONTEXT_LOGICAL_ARCHITECTURE.md](file:///g:/universalMediaHub/docs/architecture/SYSTEM_CONTEXT_LOGICAL_ARCHITECTURE.md) and modular `docs/architecture/*.md` specs.  
**Traceability:** Addresses [GAP_REGISTER.md](file:///g:/universalMediaHub/GAP_REGISTER.md) (`GAP-01`..`GAP-11`) and [REQUIREMENTS.md](file:///g:/universalMediaHub/REQUIREMENTS.md).

---

## 1. Architectural Philosophy: Preserve & Evolve

UMH `v1.1.0` already delivers a strong single-host/federated Rust backend (`17` crates, `umh-host`, `umh-relay`), a SvelteKit 2 web client, three Flutter clients (`mobile`, `desktop`, `tv`) sharing `packages/client_core`, and a Cloudflare Pages + KV discovery layer.

The **Universal Device Mesh** evolution transforms UMH from a **Primary-Hub-centric** architecture into a **zero-backend-capable, peer-first device mesh** where:
1. **Every authorized device can operate independently** as a lightweight `umh-node` (or connect to an optional `umh-host` / NAS hub).
2. **Direct peer connectivity comes first** (LAN → Overlay → WebRTC ICE/STUN/TURN → `umh-relay` E2EE fallback).
3. **Cloud coordination never forces cloud media storage** or silent media upload; Cloudflare Workers/KV/D1/DO handle only signaling, pairing, discovery, presence, and lightweight metadata—**never** generic TURN or bulk video streaming.
4. **Logical file identity is decoupled from physical storage replicas and content hashes**, enabling offline-first operation, multi-source failover, tombstones, and deterministic conflict resolution.
5. **Existing `v1.1.0` deployments remain 100% backward-compatible** via additive SQLite migrations (`0011+`) and preserved `/api/v1/*` contracts.

---

## 2. High-Level System Topology

```mermaid
flowchart TB
    subgraph Clients["Cross-Platform Clients (Web/PWA, Desktop, Mobile, TV)"]
        WEB["apps/web (SvelteKit 2 + PWA)"]
        FLUT["Flutter Apps (Windows/macOS/Linux/Android/iOS/TV) + packages/client_core"]
    end

    subgraph ControlPlane["Optional Hubless Cloud Coordination (Cloudflare Free/Quota-Aware)"]
        CF_PAGES["Cloudflare Pages (Static Web/PWA SPA)"]
        CF_WORK["apps/cf-discovery (Workers + KV + D1 + Durable Objects)<br/>Pairing • Signaling • Presence • Lightweight Metadata<br/>(ZERO bulk media bytes, NOT a TURN/media relay)"]
    end

    subgraph DataPlane["Direct-First Connectivity Fabric & Storage Mesh"]
        NODE_A["umh-node (Laptop / PC / Mac)<br/>Local SQLite WAL + StorageSandbox + OpenDAL"]
        NODE_B["umh-node (Android / iOS — OS-scoped foreground/scheduled)"]
        HUB["Optional umh-host (Home Server / NAS / Docker)<br/>Full Transcoding + Unified Index + Legacy Compatibility"]
        RELAY["Self-Hosted umh-relay (E2EE Noise/X25519 Blind Tunnel)<br/>+ Optional External/Self-Hosted STUN/TURN"]
    end

    Clients <-->|"HTTPS / WSS (Control Only)"| CF_WORK
    WEB -.->|"Served Static SPA"| CF_PAGES
    Clients <-->|"1. LAN / mDNS<br/>2. Tailscale / WireGuard<br/>3. WebRTC DataChannel/Media<br/>4. umh-relay E2EE"| NODE_A
    Clients <-->|"Direct / Overlay / WebRTC / Relay"| NODE_B
    Clients <-->|"Direct / Overlay / WebRTC / Relay"| HUB
    NODE_A <-->|"Signed Event Sync & Direct Byte-Range"| HUB
    NODE_A -.->|"NAT Fallback Only"| RELAY
    NODE_B -.->|"NAT Fallback Only"| RELAY
```

---

## 3. Five Core Architectural Pillars

### Pillar 1 — Universal Device Node (`umh-node`) + Optional `umh-host`
- **Problem Solved (`GAP-01`, `GAP-02`):** Today `StorageAgent` lives inside `services/host/src/agent.rs`, requires a Primary Hub, and shells out to `curl`; `OpenDalBackend` is not wired into file/media routes.
- **Target Design:**
  - Introduce a dedicated lightweight **`crates/umh-node`** library crate and **`services/node`** (`umh-node`) binary that reuses `umh-identity`, `umh-crypto`, `umh-security`, `umh-storage`, `umh-indexing`, `umh-networking`, and `umh-api` (subset router) without pulling in heavyweight Hub-only components unless enabled.
  - **Modes of Operation:**
    1. **Standalone Mesh Node (Zero-Backend Default):** Boots locally with its own Ed25519/X25519 `NodeIdentity`, local SQLite WAL metadata store, `StorageSandbox` + unified `StorageBackend` (`LocalFs` + `OpenDalBackend` for S3/R2/B2/WebDAV/SFTP/SMB), local HTTP/WebSocket API, and peer pairing—no central server required.
    2. **Hub-Connected Node (Optional `umh-host` Compatibility):** Pairs to an optional `umh-host` using native Rust `reqwest` (eliminating `Command::new("curl")`), pushing signed incremental metadata events and serving direct peer byte-range streams via scoped Ed25519 capability tokens.
  - **Unified Storage Wiring (`GAP-01`):** Refactor `resolve_vfs_and_sandbox` in `crates/umh-api/src/routes/files.rs` (and media/streaming readers) to dispatch through `Arc<dyn StorageBackend>` (`LocalFs` guarded by `StorageSandbox` for local roots; `OpenDalBackend` with decrypted SQLite credentials for remote/cloud/NAS roots).
  - **Lifecycle & Removable Media:** Detect drive mount/unmount events across Windows/Linux/macOS, transition roots to `Offline` without purging metadata, and auto-resume indexing on reconnect.

### Pillar 2 — Unified Connectivity Fabric (`crates/umh-networking` + `packages/client_core`)
- **Problem Solved (`GAP-03`):** Zero WebRTC/ICE/STUN/TURN support today; no unified Happy-Eyeballs transport selector or roaming/diagnostics engine.
- **Target Design:**
  - Introduce a unified `TransportManager` trait & orchestrator implementing deterministic priority with parallel candidate probing:
    1. **Tier 1 — Direct LAN:** mDNS/DNS-SD (`_umh._tcp.local`) + SSDP/DLNA discovery, private IPv4/IPv6 direct TLS/HTTP3/HTTP2.
    2. **Tier 2 — Overlay Networks:** Tailscale (`tailscale serve` HTTPS / MagicDNS), WireGuard, Headscale (preserving existing `tailscale_serve` automation).
    3. **Tier 3 — Direct P2P / WebRTC:** ICE candidate gathering via configurable external or self-hosted **STUN/TURN** servers (e.g., `coturn` / Cloudflare Calls TURN where explicitly configured by the user). **Architectural Invariant:** Cloudflare Workers are HTTP/WebSocket edge scripts—they are **NOT** generic UDP/TCP TURN or media relays.
    4. **Tier 4 — Self-Hosted `umh-relay` E2EE Fallback:** Blind Noise/X25519 end-to-end encrypted relay tunnel when symmetric NAT / restrictive corporate firewalls block direct & WebRTC paths.
  - **Roaming & Diagnostics:** Network-change observer (Wi-Fi ↔ Cellular ↔ VPN) triggers seamless session re-binding and transfer resume; structured diagnostics API (`/api/v1/network/diagnostics`) reports active tier, RTT, NAT type, ICE state, and fallback reason.

### Pillar 3 — Hubless Cloud Coordination & Quota-Aware Architecture (`apps/cf-discovery`)
- **Problem Solved (`GAP-04`):** `apps/cf-discovery` is currently KV-only static hub-code resolution without signaling, presence, or quota/cost guardrails.
- **Target Design:**
  - Evolve `apps/cf-discovery` into a **zero-knowledge mesh coordination plane** using Cloudflare primitives strictly within their strengths:
    - **Cloudflare Pages:** Hosts static `apps/web` PWA (max 25 MiB/asset; unlimited static requests on Free Tier).
    - **Cloudflare Workers:** Stateless REST/auth verification of signed Ed25519 requests (Free Tier: 100,000 requests/day, 10 ms CPU/req).
    - **Cloudflare KV:** Short-TTL (`<= 10m`) pairing codes and read-heavy endpoint discovery manifests (Free Tier: 100k reads/day, 1k writes/day, 1 GB storage).
    - **Cloudflare D1 (SQLite at Edge):** Lightweight mesh registry, device public keys, revoked device IDs, and signed metadata event cursors—**never** file contents (Free Tier: 5M rows read/day, 100k rows written/day, 5 GB storage).
    - **Cloudflare Durable Objects (Opt-In / Paid-Aware):** Real-time WebRTC SDP/ICE signaling rooms and ephemeral peer presence heartbeats. **Explicit Quota/Cost Honesty:** Durable Objects WebSockets have free-tier limits (and paid overages on Workers Paid plan). UMH MUST **never** promise unlimited free cloud coordination; `apps/cf-discovery` tracks daily quota budgets, applies client-side exponential backoff, and **gracefully degrades** to direct LAN / Tailscale / self-hosted `umh-relay` / manual endpoint entry whenever cloud coordination is disabled, unreachable, or quota-throttled.
  - **Zero Silent Media Upload:** Original media bytes stay on user-authorized storage nodes by default. Cloudflare R2 offload (optional, `<= 10 GB` Free Tier) remains strictly opt-in for thumbnails/posters and encrypted `UMHENCB1` database backups.

### Pillar 4 — Distributed Storage & Authoritative Metadata Model (`crates/umh-storage` + `crates/umh-core`)
- **Problem Solved (`GAP-05`):** Current SQLite schema (`0001`–`0010`) conflates local paths/content hashes with file identity and lacks signed versioned metadata events, tombstones, and multi-replica tracking.
- **Target Design (Additive Migrations `0011+`):**
  - Strictly separate six domain entities:
    1. **`physical_device`**: Hardware host (`device_id`, Ed25519 public key, OS class, capabilities).
    2. **`storage_node`**: Running `umh-node` or `umh-host` instance (`node_id`, `device_id`, role, endpoints, status).
    3. **`storage_source`**: An authorized folder, local/removable drive, NAS share, or cloud bucket (`source_id`, `node_id`, backend type, root path/URI, access mode, online state).
    4. **`logical_library`**: Virtual user-facing collection (`library_id`, profile type: Movies/TV/Music/Photos/Files/Mixed, ACLs).
    5. **`logical_file`**: Immutable logical identity (`logical_file_id` UUIDv7, `library_id`, logical virtual path, MIME type, current version vector / Lamport clock, `is_tombstone`, `deleted_at`). **Invariant:** Content hash (`blake3_hash`) is an integrity/dedup attribute—**never** the sole logical file identity (two distinct files with identical content have distinct `logical_file_id`s; an edited file preserves its `logical_file_id` across versions).
    6. **`physical_replica`**: Concrete byte location of a `logical_file` on a `storage_source` (`replica_id`, `logical_file_id`, `source_id`, relative path, byte size, `blake3_hash`, `mtime`, availability state, last verified timestamp).
  - **Signed Versioned Metadata Events:** Every create/rename/edit/delete/ACL change emits a compact, Ed25519-signed `MetadataEvent` (`event_id`, `node_id`, `hlc_timestamp`, `logical_file_id`, `op`, `payload`, `signature`).
  - **Offline Reconciliation, Tombstones & Conflicts:** Nodes append events locally while offline and exchange event deltas on reconnect. Concurrent mutations to the same `logical_file_id` preserve both versions via deterministic conflict copies (`.umh-conflict-<node>-<ts>`) rather than silent data loss; deletes propagate via signed tombstones with configurable GC retention.

### Pillar 5 — Unified Media & Transfer Engine (`crates/umh-streaming` + `crates/umh-files` + `packages/client_core`)
- **Problem Solved (`GAP-07`):** Separate upload, download, and delta sync subsystems without unified scheduling/throttling/history; streaming lacks multi-replica source failover.
- **Target Design:**
  - **Unified Transfer Engine:** Single queue & scheduler managing uploads, downloads, camera backups, and BLAKE3 folder sync with:
    - Chunked HTTP Range / resumable sessions + per-chunk BLAKE3 integrity verification.
    - Configurable concurrency limits, priority lanes (interactive streaming/download > foreground upload > background sync), and bandwidth caps.
    - Persistent transfer history, pause/resume/cancel, exponential retry with jitter, and roaming recovery.
  - **Distributed Media Streaming & Failover:**
    - Preserve and optimize the 4-stage pipeline (`Direct Play` → `CMAF/fMP4 Remux` → `Audio Transcode` → `ABR Video Transcode` with GPU auto-probe & CPU fallback).
    - **Multi-Source Replica Failover:** When a `logical_file` has multiple online `physical_replica`s (e.g., Desktop + NAS), the playback resolver ranks replicas by transport tier/RTT/capability and seamlessly fails over to a healthy replica if the active node sleeps or disconnects.
    - Separate control-plane signaling (metadata, playback decision, watch-progress sync) from data-plane media-byte delivery.

---

## 4. Platform Capability & Honesty Boundaries

UMH explicitly documents and enforces OS constraints instead of claiming false parity:

| Platform | Client UX | Local Storage Node Hosting | Background Operation | Hardware / OS Constraints |
| :--- | :--- | :--- | :--- | :--- |
| **Windows 10/11** | Full Flutter Desktop + Web/PWA | Full `umh-node` / `umh-host` (drives, folders, USB, SMB) | Full background service (Windows Service / Tray / HKCU Run) | Firewall rule elevation optional; NVENC/QSV/AMF supported |
| **Linux (x64/ARM64)** | Full Flutter Desktop + Web/PWA | Full `umh-node` / `umh-host` (mounts, USB, NFS/SMB) | Full background daemon (`systemd` / Docker) | VA-API/NVENC/QSV supported |
| **macOS (Apple Silicon/Intel)** | Full Flutter Desktop + Web/PWA | Full `umh-node` / `umh-host` (user-granted folders, external volumes) | LaunchAgent background daemon | TCC Full Disk Access / folder prompts required; VideoToolbox supported |
| **Android (Mobile/Tablet)** | Full Flutter Mobile | Scoped Storage / SAF folder hosting + camera backup | **OS-bounded:** Foreground Service notification for active hosting; `WorkManager` periodic/constrained camera backup | Doze/OEM battery savers may suspend idle hosting; UI surfaces real node state |
| **iOS / iPadOS** | Full Flutter Mobile | Document Picker security-scoped bookmarks (active/foreground) + photo backup | **Strictly OS-bounded:** No unrestricted 24/7 background server; `BGAppRefreshTask` / `BGProcessingTask` opportunistic sync only | Explicitly disclosed in UI & docs; never claims 24/7 iOS hosting |
| **Android TV** | Full 10-foot D-pad Flutter TV | Client-first (optional read-only USB/local media access where permitted) | Playback-focused; not a primary background storage server | Strict D-pad focus rules, overscan-safe cinema layout |
| **Web / PWA** | Full SvelteKit 2 + Service Worker | Consumer & remote manager + File System Access API (where browser supports) | Browser tab / PWA offline cache only (no background server) | Browser codec/CORS/PNA rules apply |

---

## 5. Security, Backward Compatibility & Migration Strategy

1. **Zero-Trust Security Invariants (Carried Forward & Hardened in Stage 7):**
   - Exact-origin CORS allowlisting (zero wildcard `*.pages.dev` + PNA).
   - `StorageSandbox` canonical path containment + symlink/junction escape rejection on every local I/O path.
   - Short-lived Ed25519 capability tokens with strict `aud`, `exp`, `jti` replay protection, and instant revocation propagation.
   - Eliminate all unjustified production `.unwrap()`/`.expect()` calls (`GAP-09`: `69` / `22` baseline).
2. **Additive Database Compatibility:**
   - Existing `v1.1.0` SQLite databases (`migrations/0001`–`0010`) upgrade seamlessly via additive migrations (`0011+`) creating `physical_devices`, `storage_nodes`, `storage_sources`, `logical_files`, `physical_replicas`, `metadata_events`, and `transfer_jobs`.
   - Existing `storage_roots` and `media_items` rows are automatically backfilled into `storage_sources`, `logical_files` (assigning deterministic UUIDs), and `physical_replicas` with automatic pre-migration SQLite backup.
3. **API & Client Compatibility:**
   - All existing `/api/v1/*` endpoints remain functional for existing `umh-host` and `v1.1.0` clients; new mesh capabilities are exposed under additive `/api/v1/mesh/*`, `/api/v1/transfers/*`, and `/api/v1/network/*` namespaces.
   - Release pipeline (`Stage 9`) splits monolithic `build_all.yml` into selectable per-target workflows publishing standalone platform artifacts (never nested ZIPs).
