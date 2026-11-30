# Universal Media Hub (UMH) — Master Requirements Specification
**Document ID:** `UMH-DOC-0.1.8`  
**Stage / Phase / Subphase:** Stage 0 → Phase 0.1 → Subphase 0.1.8 (Sections 1–8: Functional, NFRs, Storage/Media/File, Identity/RBAC, Connectivity/Relay/Sync & Security/Privacy/AI/Licensing Specs)  
**Status:** `COMPLETED` (Subphases `0.1.2`–`0.1.8` Approved 2026-11-29)  
**Owner:** Security Engineer, Release/Licensing Lead, Requirements/Product Analyst & Principal Architect  
**Last Updated:** 2026-11-29  

---

## 0. Requirements Governance & ID Taxonomy

All requirements in Universal Media Hub (UMH) are assigned **immutable, unique identifiers** that trace directly backward to Strategic Objectives (`OBJ-01..05`) and Primary Use Cases (`UC-01..08`) in [PRODUCT_SCOPE.md](file:///g:/universalMediaHub/docs/PRODUCT_SCOPE.md), and forward to Architecture, Implementation Modules, and the Verification Test Matrix.

### 0.1 Requirement Priority Levels (RFC 2119)
- **`MUST` (P0 — Core Baseline):** Mandatory for production release of the corresponding stage; system is non-compliant without real implementation and passing tests.
- **`SHOULD` (P1 — High-Value Production Capability):** Required unless an explicit architectural ADR documents an OS restriction or approved trade-off.
- **`MAY` (P2 — Optional / Advanced Opt-In):** Implemented in Stage 8 (or configurable opt-in) and disabled by default where appropriate (e.g., local-first AI, external AI with consent, federation, external expiring links).

### 0.2 Functional Requirement Domain Prefixes
| Prefix | Domain / Core Capability | Primary Stage Mapping |
| :--- | :--- | :--- |
| **`FR-HOST-*`** | Core Host Lifecycle, Hub/Node Coordination & Observability | Stage 1, Stage 8 |
| **`FR-IAM-*`** | Identity, Accounts, Cryptographic Device Pairing, RBAC & Audit | Stage 1 |
| **`FR-STR-*`** | Storage Studio, Root Security, Indexing, Watchers & Network Adapters | Stage 2 |
| **`FR-MED-*`** | Media Identification, Unified Libraries, Metadata, Search & Watch History | Stage 3 |
| **`FR-STM-*`** | Adaptive Streaming Pipeline, FFmpeg/GPU Transcoding, Tracks & URL Security | Stage 4 |
| **`FR-NET-*`** | Hybrid Networking (LAN, Direct Remote, Overlay, Self-Hosted Relay) | Stage 5 |
| **`FR-FIL-*`** | Universal File Platform, Previews, Resumable Transfers, Sync & Sharing | Stage 6 |
| **`FR-CLI-*`** | Cross-Platform Clients (Flutter Mobile/Desktop, SvelteKit Web, Android TV) | Stage 7 |
| **`FR-ADM-*`** | Administration Console, Diagnostics, Alerts & Maintenance | Stage 8 |
| **`FR-ADV-*`** | Optional Advanced Features (Local-First AI, Sandboxed Plugins, Federation) | Stage 8 |

---

## 1. Functional Requirements Catalog (Subphase 0.1.2)

### 1.1 Core Host & Hub/Node Coordination (`FR-HOST`)

| Req ID | Priority | Requirement Title | Functional Specification | Traceability (`OBJ` / `UC`) |
| :--- | :--- | :--- | :--- | :--- |
| **`FR-HOST-001`** | `MUST` | **Primary Hub & Enrolled Storage Node Roles** | The host software MUST support running either as a **Primary Hub** (hosting authoritative identity, RBAC, device registry, unified search catalog, and local storage roots) or as an **Enrolled Storage Host Node** (registering local authorized storage roots with a Primary Hub while serving files/streams directly or via relay). (`AMB-01`) | `OBJ-01`, `UC-01`, `UC-02` |
| **`FR-HOST-002`** | `MUST` | **Cross-Platform Process Lifecycle & Graceful Shutdown** | The host service MUST support clean startup, configuration validation, signal handling (`SIGINT`/`SIGTERM`/Windows Service control events), in-flight transfer/transcode draining, child-process (`ffmpeg`) termination, and clean SQLite/PostgreSQL connection closure on shutdown or restart. | `OBJ-05`, `UC-01`, `UC-04` |
| **`FR-HOST-003`** | `MUST` | **Validated Configuration & Secret Loading** | The host MUST load configuration from environment variables and a validated configuration file (TOML/YAML/JSON), failing fast on startup with actionable diagnostics if required secrets, ports, or TLS materials are malformed. | `OBJ-01`, `UC-01` |
| **`FR-HOST-004`** | `MUST` | **Health, Readiness & Capability Endpoints** | The host MUST expose authenticated and minimal unauthenticated health/liveness/readiness probes reporting service status, database connectivity, active storage root states, and hardware acceleration availability. | `OBJ-05`, `UC-01`, `UC-06` |
| **`FR-HOST-005`** | `MUST` | **Database Persistence & Safe Migrations** | The host MUST support SQLite (with WAL mode and FTS5 enabled by default) and optional PostgreSQL via SQLx, executing versioned, transactional schema migrations on startup with automatic pre-migration backup and rollback/recovery tooling. | `OBJ-01`, `OBJ-05`, `UC-01`, `UC-03` |
| **`FR-HOST-006`** | `MUST` | **Versioned HTTP REST & WebSocket Event API** | The host MUST provide a versioned (`/api/v1/...`) HTTP API for synchronous operations and an authenticated WebSocket event channel for real-time notifications (host online/offline, indexing progress, playback sync, transfer status, pairing approval). | `OBJ-03`, `OBJ-04`, `UC-02`..`UC-08` |

---

### 1.2 Identity, Accounts, Device Pairing & RBAC (`FR-IAM`)

| Req ID | Priority | Requirement Title | Functional Specification | Traceability (`OBJ` / `UC`) |
| :--- | :--- | :--- | :--- | :--- |
| **`FR-IAM-001`** | `MUST` | **Self-Hosted Accounts Without Cloud Dependency** | The system MUST provide 100% self-hosted user account creation, authentication, and management with zero mandatory external cloud or vendor accounts. | `OBJ-01`, `UC-02` |
| **`FR-IAM-002`** | `MUST` | **Household User Profiles & Isolation** | Each account (or household deployment) MUST support multiple user profiles (e.g., Admin, Standard, Kid/Restricted) with isolated watch history, resume markers, favorites, and content/root access permissions, plus optional PIN protection per profile. | `OBJ-02`, `UC-03`, `UC-04` |
| **`FR-IAM-003`** | `MUST` | **Memory-Hard Password Hashing & Account Recovery** | Passwords MUST be hashed using Argon2id with secure per-credential random salts. The system MUST provide self-hosted administrator recovery and offline CLI/recovery-code reset flows without external email dependency. | `OBJ-01`, `UC-02` |
| **`FR-IAM-004`** | `MUST` | **Optional Multi-Factor Authentication (MFA)** | Users and administrators MUST be able to enable TOTP (RFC 6238) MFA with single-use backup recovery codes. Administrators MUST be able to require MFA for administrative roles. | `OBJ-01`, `UC-02` |
| **`FR-IAM-005`** | `MUST` | **Cryptographic Device Identity** | Every enrolled host and client device MUST generate and persist a unique asymmetric cryptographic keypair (Ed25519 / X25519 or ECDSA P-256) used to bind device enrollment, session tokens, and peer-to-peer authentication. | `OBJ-01`, `OBJ-03`, `UC-02`, `UC-06` |
| **`FR-IAM-006`** | `MUST` | **QR Code & Short-Code Device Pairing** | New clients (especially Android TV and mobile) and storage hosts MUST support pairing via a time-limited, single-use cryptographic challenge rendered as both a QR code and a human-typable short alphanumeric code, requiring explicit approval from an authenticated authorized device. | `OBJ-01`, `UC-02` |
| **`FR-IAM-007`** | `MUST` | **Device Capability Registration & Trust Lifecycle** | During enrollment and connection, each device MUST register its role (`Client`, `Storage Host`, or `Both`), OS platform, hardware capabilities (codecs, screen class), and network endpoints. Administrators MUST be able to inspect, pause, rotate keys for, or permanently revoke any device. | `OBJ-01`, `OBJ-02`, `UC-01`, `UC-02`, `UC-08` |
| **`FR-IAM-008`** | `MUST` | **Fine-Grained Role-Based Access Control (RBAC)** | The system MUST enforce RBAC across roles (`SuperAdmin`, `HostAdmin`, `StandardUser`, `GuestUser`, `ShareTokenRecipient`) AND per-Storage-Root permission grants (`None`, `Read-Only`, `Read-Write`, `Admin`). | `OBJ-01`, `UC-01`, `UC-02`, `UC-05`, `UC-07` |
| **`FR-IAM-009`** | `MUST` | **Session Management & Instant Revocation** | Users and administrators MUST be able to view all active sessions (with device name, IP/transport tier, last active timestamp) and revoke individual sessions or devices with immediate invalidation of refresh tokens, active WebSockets, and signed streaming/download URLs. | `OBJ-01`, `UC-02`, `UC-04`, `UC-07` |
| **`FR-IAM-010`** | `MUST` | **Tamper-Evident Security Audit Log** | All authentication attempts, pairing requests/approvals, RBAC changes, root authorizations, write/delete file operations, share creations/accesses, and revocations MUST be recorded in a structured, queryable audit log. | `OBJ-01`, `UC-01`, `UC-02`, `UC-05`, `UC-07` |

---

### 1.3 Storage Studio & Universal Storage Engine (`FR-STR`)

| Req ID | Priority | Requirement Title | Functional Specification | Traceability (`OBJ` / `UC`) |
| :--- | :--- | :--- | :--- | :--- |
| **`FR-STR-001`** | `MUST` | **Local Drive, Volume & Removable Media Discovery** | Storage Hosts MUST discover local fixed drives, mounted partitions, and removable USB/SD volumes, reporting filesystem type, mount point/drive letter, total capacity, free space, and read/write mount status across Windows, Linux, macOS, and permitted Android/iOS storage APIs. | `OBJ-01`, `UC-01`, `UC-08` |
| **`FR-STR-002`** | `MUST` | **Storage Studio Visual Folder Tree & Multi-Selection** | Storage Studio MUST allow authorized host owners to visually browse a host's directory hierarchy and multi-select specific folders or drives to enroll as **Authorized Storage Roots** without typing raw filesystem paths manually. | `OBJ-01`, `UC-01` |
| **`FR-STR-003`** | `MUST` | **Strict Root Containment & Path Traversal Prevention** | The storage engine MUST canonicalize all paths and strictly enforce that no read, write, list, preview, or stream operation ever resolves outside an explicitly authorized Storage Root. Any `..`, null-byte, UNC trick, or unapproved path access MUST be rejected and audit-logged. | `OBJ-01`, `UC-01`, `UC-05` |
| **`FR-STR-004`** | `MUST` | **Symlink, Junction & Mount-Point Escape Protection** | By default, the storage engine MUST refuse to follow symbolic links, Windows directory junctions, or bind mounts that resolve outside the containing Authorized Storage Root. | `OBJ-01`, `UC-01`, `UC-05` |
| **`FR-STR-005`** | `MUST` | **Per-Root Access Mode & Exclusion Rules** | Each Storage Root MUST be independently configurable as `Read-Only` or `Read-Write`, with customizable glob/pattern exclusion rules (defaulting to excluding system/hidden metadata such as `.git`, `$RECYCLE.BIN`, `System Volume Information`, `.DS_Store`, `.umh-versions`). | `OBJ-01`, `UC-01`, `UC-05` |
| **`FR-STR-006`** | `MUST` | **Storage Profiles & Indexing Policies** | Each Storage Root MUST support assigning a Storage Profile (`Movies & TV`, `Music`, `Photos`, `Personal Videos`, `General Files`, or `Mixed`) and an indexing policy (`Real-Time Watcher + Periodic Scan`, `Periodic Scan Only`, or `Manual/On-Demand Scan`). | `OBJ-01`, `OBJ-04`, `UC-01`, `UC-03` |
| **`FR-STR-007`** | `MUST` | **Hot-Plug, Removable Media & Offline Host Detection** | The storage engine MUST detect when a removable drive is unplugged or a remote/mobile storage host goes offline/sleeps, immediately marking affected roots and items as `Offline / Unavailable` (rather than deleting their library metadata or hanging I/O requests) and restoring availability automatically upon reconnection. | `OBJ-01`, `OBJ-03`, `UC-01`, `UC-03`, `UC-08` |
| **`FR-STR-008`** | `MUST` | **Bounded Incremental Indexing & Filesystem Watchers** | Indexing MUST run incrementally using bounded work queues (tracking file size, `mtime`, and fast content hashes/fingerprints) and native OS filesystem watchers where supported, so unchanged files are not re-probed and host CPU/RAM remain responsive. | `OBJ-05`, `UC-01`, `UC-03` |
| **`FR-STR-009`** | `MUST` | **Storage Health, Capacity Monitoring & Root Migration** | The system MUST monitor root capacity and I/O health, warn on low disk space, and provide a **Root Migration Tool** allowing an administrator to relocate an authorized root to a new drive/path while preserving media metadata, watch history, playlists, and share bindings. | `OBJ-01`, `UC-01` |
| **`FR-STR-010`** | `MUST` | **Network & Object Storage Adapters** | The storage engine MUST provide a pluggable Storage Provider interface supporting local filesystems plus network/remote adapters for **SMB/CIFS**, **NFS**, **WebDAV**, and **S3-compatible Object Storage**, storing adapter credentials encrypted at rest. | `OBJ-01`, `UC-01` |
| **`FR-STR-011`** | `MUST` | **OS-Sanctioned Mobile Storage Hosting** | On Android (via Storage Access Framework / scoped permissions and foreground service notifications) and iOS (via Document Picker security-scoped bookmarks in active/foreground sessions), UMH MUST enable authorized folder hosting while explicitly surfacing OS background/lifecycle state to clients. (`AMB-04`) | `OBJ-01`, `UC-08` |

---

### 1.4 Media Library, Metadata, Discovery & Watch History (`FR-MED`)

| Req ID | Priority | Requirement Title | Functional Specification | Traceability (`OBJ` / `UC`) |
| :--- | :--- | :--- | :--- | :--- |
| **`FR-MED-001`** | `MUST` | **Media Probing & Technical Stream Identification** | For files in media-enabled roots, the media engine MUST probe container format, duration, bitrate, video streams (codec, profile, resolution, frame rate, HDR/color space), audio streams (codec, channels, sample rate, language, title), embedded subtitles, and chapter markers. Malformed or corrupt files MUST be isolated and logged without crashing the scanner. | `OBJ-02`, `UC-03` |
| **`FR-MED-002`** | `MUST` | **Structured Multi-Source Media Libraries** | The system MUST organize indexed media into virtual libraries across one or multiple storage hosts for **Movies**, **Series (Show → Season → Episode)**, **Personal Videos**, **Music (Artist → Album → Track)**, and **Photos/Albums**, without duplicating underlying media files. | `OBJ-02`, `OBJ-04`, `UC-03` |
| **`FR-MED-003`** | `MUST` | **Local Metadata & Artwork Extraction** | By default, the metadata pipeline MUST extract local metadata (filename parsing for Title/Year/Season/Episode, embedded ID3/Vorbis/MP4 tags, EXIF/date metadata for photos, local `.nfo` files, sidecar posters/fanart, and auto-generated video frame thumbnails). | `OBJ-02`, `UC-03` |
| **`FR-MED-004`** | `SHOULD` | **Opt-In External Metadata Providers & Manual Override** | Administrators MUST be able to optionally enable external metadata/artwork providers (with local caching) and manually edit, lock, or rematch any item's title, sort title, release year, overview, genres, people, and artwork. | `OBJ-02`, `UC-03` |
| **`FR-MED-005`** | `MUST` | **Playlists, Collections & Multi-Version Grouping** | Users MUST be able to create personal or shared audio/video playlists and curated collections. Identical movies/episodes present across multiple resolutions or hosts MUST support grouping into a single library entry with version/host selection at playback time. | `OBJ-02`, `UC-03`, `UC-04` |
| **`FR-MED-006`** | `MUST` | **Fast Full-Text Search (FTS5), Filtering & Sorting** | Users MUST be able to search across titles, episodes, artists, albums, cast/crew, tags, and filenames using SQLite FTS5, and filter/sort by media type, genre, release year, resolution, codec, watched status, and storage host online state. | `OBJ-02`, `OBJ-04`, `UC-03` |
| **`FR-MED-007`** | `MUST` | **Per-Profile Watch History, Progress & Cross-Device Resume** | Playback clients MUST report playback heartbeats so the system tracks exact playback offset, percentage watched, play count, and completion state per user profile, enabling instant **Continue Watching / Resume** across all enrolled client devices. | `OBJ-02`, `UC-03`, `UC-04` |
| **`FR-MED-008`** | `MUST` | **Duplicate & Missing-Metadata Reporting** | The library engine MUST generate actionable reports identifying duplicate media items (by content hash or normalized media identity) and items with missing/unmatched metadata or broken streams. | `OBJ-02`, `OBJ-04`, `UC-03` |

---

### 1.5 Adaptive Streaming & Media Pipeline (`FR-STM`)

| Req ID | Priority | Requirement Title | Functional Specification | Traceability (`OBJ` / `UC`) |
| :--- | :--- | :--- | :--- | :--- |
| **`FR-STM-001`** | `MUST` | **4-Stage Capability Negotiation & Playback Decision Cascade** | Before starting playback, the client and host MUST negotiate capabilities and automatically select the lowest-cost compatible pipeline in strict order: `1. Direct Play` (byte-range stream) → `2. Direct Stream / Remux` (container repackage without video re-encode) → `3. Audio Transcode Only` → `4. Full Video + Audio Adaptive Transcode`. | `OBJ-02`, `OBJ-05`, `UC-04` |
| **`FR-STM-002`** | `MUST` | **HLS Adaptive Delivery & Byte-Range Seeking** | The streaming engine MUST support HTTP byte-range requests (`206 Partial Content`) for Direct Play and HLS (`fMP4` / `MPEG-TS` segments with master and media playlists) for remuxed/transcoded streams, supporting accurate random time-offset seeking without transcoding from 00:00:00. | `OBJ-02`, `UC-04` |
| **`FR-STM-003`** | `SHOULD` | **Adaptive Bitrate (ABR) Ladder & Dynamic Switching** | For transcoded HLS sessions, the host MUST generate an appropriate bitrate/resolution ladder capped at the source media's resolution/bitrate, allowing clients to switch variants dynamically based on measured network throughput, buffer health, and device constraints. | `OBJ-02`, `UC-04` |
| **`FR-STM-004`** | `MUST` | **Hardware Acceleration Detection with Mandatory CPU Fallback** | The transcoding engine MUST probe and utilize available GPU hardware encoders/decoders (**Intel QSV**, **NVIDIA NVENC/NVDEC**, **AMD AMF**, **Linux VA-API**, **macOS VideoToolbox**) when functional, and MUST automatically fall back to software CPU encoding (`libx264`/`libx265`/`aac`) if no discrete/integrated GPU encoder is present or if hardware initialization fails. | `OBJ-02`, `OBJ-05`, `UC-04` |
| **`FR-STM-005`** | `MUST` | **Isolated FFmpeg Process Management & Resource Limits** | All `ffmpeg`/`ffprobe` invocations MUST run as isolated, argument-escaped child processes (never shell-interpolated strings) with configurable concurrency limits, thread/CPU throttling, temporary segment directory quotas, and automatic process reaping on client disconnect or session idle timeout. (`AMB-05`) | `OBJ-01`, `OBJ-05`, `UC-04` |
| **`FR-STM-006`** | `MUST` | **Multi-Audio & Subtitle Track Discovery, Conversion & Sync** | The streaming pipeline MUST discover embedded and external sidecar subtitle files (`.srt`, `.vtt`, `.ass`/`.ssa`), serve WebVTT/SRT for client overlay rendering (or burn-in only when explicitly requested/required), and allow mid-stream switching of audio and subtitle tracks with user language preferences. | `OBJ-02`, `UC-04` |
| **`FR-STM-007`** | `MUST` | **Segment Caching, Read-Ahead & Bounded Buffers** | The host streaming pipeline MUST implement bounded read-ahead buffers and ephemeral transcode segment caching so short backward seeks or network hiccups do not respawn redundant FFmpeg jobs, while strictly enforcing disk/memory cache bounds. | `OBJ-02`, `OBJ-05`, `UC-04` |
| **`FR-STM-008`** | `MUST` | **Short-Lived Cryptographically Signed Stream URLs** | Native media players (Media3, AVPlayer, libmpv, browser `<video>`) MUST fetch media and HLS segments via short-lived, cryptographically signed URLs bound to the active session, media item ID, and authorized root, supporting instant revocation and cross-session isolation. | `OBJ-01`, `OBJ-02`, `UC-04` |

---

### 1.6 Hybrid Networking, Overlay & Self-Hosted Relay (`FR-NET`)

| Req ID | Priority | Requirement Title | Functional Specification | Traceability (`OBJ` / `UC`) |
| :--- | :--- | :--- | :--- | :--- |
| **`FR-NET-001`** | `MUST` | **4-Tier Connection Priority Orchestrator** | Every client-to-host connection MUST evaluate and prioritize transport paths in order: `1. Direct LAN` → `2. Authenticated Direct Remote` → `3. Encrypted Overlay (WireGuard-compatible / optional Tailscale)` → `4. Self-Hosted Secure Relay`, automatically selecting the highest-performing verified path. | `OBJ-03`, `UC-06` |
| **`FR-NET-002`** | `MUST` | **Privacy-Preserving mDNS/DNS-SD Local Discovery** | Hosts on a local network MUST optionally advertise presence via mDNS/DNS-SD using opaque cryptographic host identifiers (never leaking private usernames or folder names in unauthenticated broadcast packets) and verify peer identity over TLS 1.3 before exchanging catalog or file data. | `OBJ-01`, `OBJ-03`, `UC-02`, `UC-06` |
| **`FR-NET-003`** | `MUST` | **Mandatory TLS 1.3 & Cryptographic Peer Verification** | All network communication across LAN, Direct Remote, Overlay, and Relay MUST use TLS 1.3 (or noise/WireGuard cryptographic framing) bound to enrolled device identity keys, preventing man-in-the-middle spoofing even on untrusted LANs or relays. | `OBJ-01`, `OBJ-03`, `UC-02`, `UC-06` |
| **`FR-NET-004`** | `MUST` | **WireGuard-Compatible Encrypted Overlay Adapter** | The networking module MUST provide a clean overlay integration adapter supporting existing WireGuard networks and optional Tailscale interfaces, detecting overlay virtual IPs and preferring them over public relays when direct LAN is unavailable. | `OBJ-03`, `UC-06` |
| **`FR-NET-005`** | `MUST` | **Self-Hosted Encrypted Relay Service** | UMH MUST provide a self-hostable Relay service (`services/relay`) that forwards end-to-end encrypted traffic between authenticated UMH hosts and clients behind restrictive NAT/CGNAT without requiring router port forwarding and without the relay decrypting payload content if end-to-end device session keys are used. | `OBJ-03`, `UC-06` |
| **`FR-NET-006`** | `MUST` | **Relay Authentication, Bandwidth Quotas & Rate Limiting** | The self-hosted relay MUST require cryptographic enrollment/token authentication and enforce configurable per-device/per-session concurrent stream limits, bandwidth quotas, and connection rate limits to prevent abuse. | `OBJ-01`, `OBJ-03`, `UC-06` |
| **`FR-NET-007`** | `MUST` | **Seamless Network Transition & Mid-Session Failover** | When a client roams (e.g., Wi-Fi to cellular) or a direct link drops, the connection orchestrator MUST transparently switch transport tiers and resume in-flight HLS playback or chunked file transfers from the last confirmed byte/segment offset, while exposing active connection tier and latency in the UI. | `OBJ-03`, `UC-04`, `UC-05`, `UC-06` |

---

### 1.7 Universal File Platform, Previews, Sync & Sharing (`FR-FIL`)

| Req ID | Priority | Requirement Title | Functional Specification | Traceability (`OBJ` / `UC`) |
| :--- | :--- | :--- | :--- | :--- |
| **`FR-FIL-001`** | `MUST` | **Paginated Directory Listing, Sorting & Cross-Host Search** | The file platform MUST support fast paginated directory browsing, breadcrumb navigation, sorting (name, size, modified date, type), filtering, saved views, favorites, recent files, and cross-host file search across all authorized roots. | `OBJ-04`, `UC-05` |
| **`FR-FIL-002`** | `MUST` | **Explicit File Residency & Host State Indicators** | Every file and folder in the UI and API MUST clearly distinguish its state: `Remote (On-Demand)`, `Cached Locally`, `Synchronized (Pinned Offline)`, or `Unavailable (Host Offline / Drive Unplugged)`. | `OBJ-04`, `UC-05`, `UC-07` |
| **`FR-FIL-003`** | `MUST` | **Rich In-App File Previews & Non-Destructive Archive Inspection** | Users MUST be able to preview images (with fast server/client thumbnails), text/Markdown/source code, PDFs, audio, and video, and inspect the internal file tree of archives (`.zip`, `.tar`, `.tar.gz`) with selective single-file extraction without downloading or unpacking the entire archive first. | `OBJ-04`, `UC-05` |
| **`FR-FIL-004`** | `MUST` | **Chunked, Checksum-Verified Resumable Uploads & Downloads** | File uploads and downloads MUST support chunked streaming with per-chunk and whole-file cryptographic integrity verification (BLAKE3 or SHA-256), real-time progress reporting, pause/resume across session restarts or network switches, cancellation with temp-file cleanup, and multi-file download packaging. | `OBJ-04`, `UC-05`, `UC-06` |
| **`FR-FIL-005`** | `MUST` | **Safe Atomic File Mutations & Optional Per-Root Versioning** | On `Read-Write` roots, users with write permission MUST be able to create folders, rename, move, copy, and delete files. Writes MUST use atomic temporary-file staging; deletes and overwrites MUST respect optional per-root trash and bounded file versioning (`.umh-versions` keeping last *N* versions / *X* days within quota). (`AMB-03`) | `OBJ-01`, `OBJ-04`, `UC-05` |
| **`FR-FIL-006`** | `MUST` | **Cross-Root & Within-Root Duplicate File Detection** | The file platform MUST identify exact duplicate files across or within authorized roots using size pre-filtering followed by content hashing (BLAKE3/SHA-256), presenting storage reclamation reports without ever auto-deleting user files without explicit confirmation. | `OBJ-04`, `UC-05` |
| **`FR-FIL-007`** | `MUST` | **On-Demand Caching & Selective Synchronization Engine** | Synchronization MUST default to **On-Demand** (zero involuntary disk replication). Users MUST be able to mark specific folders or files for **Selective Sync**, maintaining offline copies with hash-verified delta checks and explicit conflict resolution (`Keep Both with Timestamp Suffix`, `Prefer Local`, `Prefer Remote`). | `OBJ-04`, `UC-07` |
| **`FR-FIL-008`** | `MUST` | **Expiring, Revocable & Audited Secure Sharing** | Authorized users MUST be able to share files, folders, or media collections either with internal UMH users/profiles or via optional expiring external share tokens enforced by: expiration timestamp, optional password (Argon2id), max download/stream count, permission scope (`View/Stream Only`, `Download`, or `Upload-Only Dropbox`), instant revocation, and full access audit logging. | `OBJ-01`, `OBJ-04`, `UC-07` |

---

### 1.8 Cross-Platform Client Applications & UI/UX (`FR-CLI`)

| Req ID | Priority | Requirement Title | Functional Specification | Traceability (`OBJ` / `UC`) |
| :--- | :--- | :--- | :--- | :--- |
| **`FR-CLI-001`** | `MUST` | **Unified Futuristic, Accessible Design System & State Coverage** | All clients (Flutter Mobile/Desktop, SvelteKit Web, Android TV) MUST implement a consistent, modern, minimal, high-contrast design system with dark/light/TV-optimized themes, full keyboard/screen-reader accessibility, and complete UI states (`Loading/Skeleton`, `Empty`, `Error with Retry`, `Host Offline/Sleeping`, `Permission Denied`, `Recovery`). | `OBJ-02`, `OBJ-04`, `UC-01`..`UC-08` |
| **`FR-CLI-002`** | `MUST` | **Flutter Mobile Clients (Android & iOS)** | The Flutter mobile app MUST support Android and iOS with native platform playback integration (AndroidX Media3 on Android, AVPlayer on iOS), QR scanner for pairing, media browsing, file explorer, background audio/download management within OS rules, selective offline sync, and permitted mobile folder hosting (`FR-STR-011`). | `OBJ-01`, `OBJ-02`, `OBJ-04`, `UC-02`..`UC-08` |
| **`FR-CLI-003`** | `MUST` | **Flutter Desktop Clients (Windows, Linux, macOS)** | The Flutter desktop app MUST run natively on Windows, Linux, and macOS, supporting full client media playback (via libmpv/media_kit or validated native engine), local file drag-and-drop uploads/downloads, selective sync folder binding, and integrated local Host Service / Storage Studio management. | `OBJ-01`, `OBJ-02`, `OBJ-04`, `UC-01`..`UC-07` |
| **`FR-CLI-004`** | `MUST` | **SvelteKit Web & Administration Client** | The SvelteKit/TypeScript web application MUST provide zero-install browser access to the Media Library, adaptive HTML5/hls.js playback, Universal File Explorer, interactive **Storage Studio** folder-tree selector, and the full System Administration Console with strict CSP/XSS/CSRF protections. | `OBJ-01`, `OBJ-02`, `OBJ-04`, `UC-01`..`UC-07` |
| **`FR-CLI-005`** | `MUST` | **Android TV 10-Foot Client** | The Android TV application MUST provide a dedicated 10-foot interface operable 100% via D-pad remote control (with unmistakable focus rings, zero mouse/touch dependencies), QR/short-code pairing sign-in, profile switcher, library browsing, and native **AndroidX Media3** playback with audio/subtitle track selection and cross-device resume. (`AMB-02`) | `OBJ-02`, `UC-02`, `UC-04` |
| **`FR-CLI-006`** | `MUST` | **Secure Client Credential Storage** | All native and web clients MUST store session tokens and device cryptographic keys in platform-secure storage (Windows DPAPI/Credential Manager, macOS/iOS Keychain, Android Keystore, Linux Secret Service/encrypted keystore, or `HttpOnly`/`Secure`/`SameSite=Strict` web session bindings) and wipe them cleanly on sign-out or revocation. | `OBJ-01`, `UC-02` |

---

### 1.9 Administration, Observability & Optional Advanced Features (`FR-ADM` / `FR-ADV`)

| Req ID | Priority | Requirement Title | Functional Specification | Traceability (`OBJ` / `UC`) |
| :--- | :--- | :--- | :--- | :--- |
| **`FR-ADM-001`** | `MUST` | **Unified Administration Dashboard** | Administrators MUST have a comprehensive management interface covering host health, CPU/RAM/disk metrics, enrolled users/profiles, paired devices, authorized storage roots, active streaming/transcoding sessions, relay/network status, and exportable security audit reports. | `OBJ-01`, `OBJ-05`, `UC-01`, `UC-02`, `UC-04`, `UC-06` |
| **`FR-ADM-002`** | `MUST` | **Diagnostics, Alerts & Maintenance Controls** | The system MUST surface proactive alerts (drive offline, low disk space, repeated auth failures, database backup status, FFmpeg hardware accel fallback) and provide manual triggers for incremental/full re-index, cache cleanup, and database backup/restore verification. | `OBJ-01`, `OBJ-05`, `UC-01`, `UC-03` |
| **`FR-ADV-001`** | `MAY` | **Optional Local-First AI Foundation & Explicit Consent Gate** | All AI capabilities MUST be disabled by default and architected around a local-first provider abstraction. Any external AI provider integration MUST remain impossible to invoke without explicit, revocable administrator/user opt-in consent, strict data-scope disclosure, and audit logging. | `OBJ-01`, `OBJ-05`, `UC-03` |
| **`FR-ADV-002`** | `MAY` | **Optional AI Media & File Enhancements** | When explicitly enabled and within host resource caps, the AI module MAY provide natural-language semantic search, automatic photo/video categorization, scene/intro detection, local speech-to-text subtitle generation (e.g., Whisper-compatible local inference), and local watch-history recommendations. | `OBJ-02`, `OBJ-04`, `UC-03`, `UC-04` |
| **`FR-ADV-003`** | `MAY` | **Permission-Sandboxed Plugin System** | The platform MAY support optional plugins running behind explicit capability-scoped trust boundaries (declaring required permissions such as metadata-fetch-only or read-only root access, isolated from raw host credentials and disabled by default). | `OBJ-01`, `UC-03` |
| **`FR-ADV-004`** | `MAY` | **Opt-In Multi-Installation Federation** | Two independent self-hosted UMH Primary Hubs MAY optionally establish a mutual cryptographic federation trust link to share explicitly selected read-only libraries or folders across installations, with independent policy enforcement and instant unilateral revocation. | `OBJ-01`, `OBJ-03`, `UC-07` |

---

## 2. Summary of Functional Requirements Coverage (Subphase 0.1.2)

| Domain Prefix | Category | Count | Priorities Included |
| :--- | :--- | :--- | :--- |
| **`FR-HOST`** | Core Host & Hub/Node Coordination (`001`..`006`) | 6 | 6 `MUST` |
| **`FR-IAM`** | Identity, Accounts, Pairing, RBAC & Audit (`001`..`010`) | 10 | 10 `MUST` |
| **`FR-STR`** | Storage Studio, Security, Indexing & Adapters (`001`..`011`) | 11 | 11 `MUST` |
| **`FR-MED`** | Media Library, Metadata, Search & History (`001`..`008`) | 8 | 7 `MUST`, 1 `SHOULD` |
| **`FR-STM`** | Adaptive Streaming, FFmpeg, GPU/CPU & URLs (`001`..`008`) | 8 | 7 `MUST`, 1 `SHOULD` |
| **`FR-NET`** | Hybrid Networking, Overlay & Secure Relay (`001`..`007`) | 7 | 7 `MUST` |
| **`FR-FIL`** | Universal File Platform, Previews, Sync & Sharing (`001`..`008`) | 8 | 8 `MUST` |
| **`FR-CLI`** | Cross-Platform Clients (Mobile, Desktop, Web, TV) (`001`..`006`) | 6 | 6 `MUST` |
| **`FR-ADM` / `FR-ADV`** | Administration, Observability & Optional AI/Plugins/Federation | 6 | 2 `MUST`, 4 `MAY` |
| **TOTAL** | **All 7 Core Capabilities + Host/Clients/Admin** | **70** | **64 `MUST`, 2 `SHOULD`, 4 `MAY`** |

---

## 3. Measurable Nonfunctional Requirements Catalog (Subphase 0.1.3)

All Nonfunctional Requirements (`NFR-*`) define **quantified, testable engineering thresholds** and measurement conditions. In accordance with the Global Engineering Contract, UMH never promises "zero buffering" or unbounded concurrency; every target below is measured under reproducible benchmark conditions on the baseline developer hardware (**Windows 11, 16 GB RAM, CPU-only / no discrete GPU assumed, Podman container storage ≤30 GB**).

### 3.1 Nonfunctional Requirement Domain Prefixes
| Prefix | Domain | Primary Verification Method |
| :--- | :--- | :--- |
| **`NFR-PERF-*`** | Performance, Latency & Indexing/Streaming Throughput | Automated criterion/k6/Playwright benchmarks & media pipeline probes |
| **`NFR-RES-*`** | Resource Bounds (RAM, CPU, Disk Cache & Container Footprint) | Process telemetry monitor, bounded-queue stress tests & Podman storage check |
| **`NFR-SEC-*`** | Security, Cryptography, Isolation & Rate Limits | SAST/DAST, traversal/symlink fuzzing, auth/token expiry & abuse tests |
| **`NFR-REL-*`** | Reliability, Fault Recovery, Offline Resilience & Data Integrity | Fault-injection, crash/restart, power-loss DB recovery & network switch tests |
| **`NFR-ACC-*`** | Usability, Accessibility, 10-Foot TV Ergonomics & Responsiveness | WCAG 2.2 AA automated/manual audits, keyboard/D-pad traversal tests |
| **`NFR-QA-*`** | Test Coverage, Code Quality, Build Reproducibility & Maintainability | Coverage instrumentation (`cargo-llvm-cov`/Flutter/Vitest), CI linters & SBOM checks |

---

### 3.2 Performance, Latency & Throughput (`NFR-PERF`)

| Req ID | Priority | Metric / Requirement Title | Quantified Target & Measurement Condition | Traceability (`OBJ` / `FR`) |
| :--- | :--- | :--- | :--- | :--- |
| **`NFR-PERF-001`** | `MUST` | **Core API & Metadata Query Latency** | Under local LAN conditions with a catalog of 50,000 indexed media/file items in SQLite (WAL mode), authenticated metadata/listing API endpoints (`/api/v1/...`) MUST achieve **`p50 ≤ 25 ms`** and **`p95 ≤ 100 ms`** server processing time. | `OBJ-04`, `OBJ-05`, `FR-HOST-006`, `FR-FIL-001` |
| **`NFR-PERF-002`** | `MUST` | **Full-Text Search (FTS5) Query Latency** | SQLite FTS5 cross-library and cross-host search queries across 100,000 indexed items MUST return the first page of ranked results (50 items) within **`p95 ≤ 120 ms`** on SSD-backed SQLite storage. | `OBJ-02`, `OBJ-04`, `FR-MED-006`, `FR-FIL-001` |
| **`NFR-PERF-003`** | `MUST` | **Direct Play & Remux Startup Latency** | On Direct LAN (≥100 Mbps, <10 ms RTT), time from user pressing **Play** to first rendered frame (`Time-To-First-Frame`) MUST be **`p95 ≤ 1.5 seconds`** for **Direct Play** (HTTP `206` range stream) and **`p95 ≤ 2.5 seconds`** for **Direct Stream / Remux** (container repackaging without video re-encode). | `OBJ-02`, `FR-STM-001`, `FR-STM-002` |
| **`NFR-PERF-004`** | `MUST` | **CPU & GPU Transcode Startup & Seek Latency** | On baseline CPU-only hardware (no discrete GPU) for a 1080p H.264 10 Mbps source, full HLS adaptive transcoding MUST produce the initial playable segment within **`p95 ≤ 4.0 seconds`** of startup and resume playback within **`p95 ≤ 3.0 seconds`** after an arbitrary random time-offset seek (`≥ 1.25x` real-time encoding speed at 1080p on a modern 4-core/8-thread CPU, or automatic resolution step-down to 720p if CPU headroom falls below `1.1x` real-time). | `OBJ-02`, `OBJ-05`, `FR-STM-002`..`004` |
| **`NFR-PERF-005`** | `MUST` | **Incremental Indexing & Discovery Throughput** | Initial filesystem tree walk and fast metadata indexing (path, size, `mtime`) MUST process **`≥ 2,000 files/second`** on local NVMe/SSD storage, and warm incremental rescans of 100,000 unchanged files MUST complete in **`≤ 15 seconds`** while keeping background CPU utilization bounded. | `OBJ-01`, `OBJ-05`, `FR-STR-008` |
| **`NFR-PERF-006`** | `MUST` | **LAN & Relay File Transfer Throughput** | Resumable chunked file transfers over Direct LAN MUST sustain **`≥ 80%`** of available physical link bandwidth (or storage I/O ceiling, whichever is lower), and encrypted Self-Hosted Relay transfers MUST add **`≤ 15%`** throughput overhead compared to raw TLS TCP over the same WAN path. | `OBJ-03`, `OBJ-04`, `FR-NET-005`, `FR-FIL-004` |
| **`NFR-PERF-007`** | `MUST` | **UI Frame Rate & Interaction Responsiveness** | Client interfaces (Flutter Mobile/Desktop, SvelteKit Web, Android TV) MUST maintain **`≥ 55–60 FPS`** (`≤ 16.6 ms` frame budget, `< 1%` dropped frames) during grid scrolling of 1,000+ poster/thumbnail cards and provide visual focus/click feedback within **`≤ 50 ms`**. | `OBJ-02`, `FR-CLI-001`..`005` |

---

### 3.3 Hardware & Resource Bounds (`NFR-RES`) — *16 GB RAM / No-dGPU Baseline*

| Req ID | Priority | Metric / Requirement Title | Quantified Target & Measurement Condition | Traceability (`OBJ` / `FR`) |
| :--- | :--- | :--- | :--- | :--- |
| **`NFR-RES-001`** | `MUST` | **Host Service Idle & Active Memory Footprint** | The Rust Host Service (`services/host`) MUST consume **`≤ 80 MB RSS`** when idle with an initialized SQLite database, **`≤ 250 MB RSS`** during active concurrent indexing + 4 Direct Play streams, and never exceed a configurable hard memory ceiling (default **`≤ 1.5 GB RSS`** including child `ffmpeg` processes on a 16 GB host). | `OBJ-05`, `FR-HOST-002`, `FR-STR-008`, `FR-STM-005` |
| **`NFR-RES-002`** | `MUST` | **Bounded Queues & Backpressure Enforcement** | Every asynchronous pipeline (filesystem scanner, `ffprobe` media identifier, thumbnail generator, chunked transfer receiver, WebSocket broadcaster, transcode job scheduler) MUST use fixed-capacity bounded queues (configurable, default **`64–1,024` items** per queue) with explicit backpressure—zero unbounded in-memory channels (`mpsc::unbounded_channel` is forbidden in production paths). | `OBJ-05`, `FR-STR-008`, `FR-STM-007` |
| **`NFR-RES-003`** | `MUST` | **Transcoding & Background CPU Budget** | Background indexing and thumbnail generation MUST be capped by default at **`≤ 50%` of logical CPU cores** (or lower OS process priority/niceness) so foreground OS responsiveness and active media streaming never starve on a shared Windows 11 workstation. Concurrent software video transcodes on a CPU-only host MUST default to a configurable limit of **`1–2` active video transcodes** with clear queue/fallback feedback. | `OBJ-05`, `FR-STM-004`, `FR-STM-005` |
| **`NFR-RES-004`** | `MUST` | **Ephemeral Transcode & Cache Disk Quotas** | Ephemeral HLS transcode segments and server-side preview/thumbnail caches MUST enforce strict configurable disk quotas (default **`≤ 4 GB`** for transcode scratch space, automatic LRU eviction, and immediate segment purge within **`≤ 30 seconds`** of session termination). | `OBJ-05`, `FR-STM-005`, `FR-STM-007` |
| **`NFR-RES-005`** | `MUST` | **Podman & Developer Environment Storage Budget** | All Podman container images, build caches, and local test environments combined MUST remain strictly **`≤ 30 GB`** of disk usage on the Windows 11 developer host, and parallel build/test workflows MUST run comfortably within **16 GB system RAM** without swap thrashing. | `OBJ-05` (Global Contract §4) |

---

### 3.4 Security, Cryptography & Privacy (`NFR-SEC`)

| Req ID | Priority | Metric / Requirement Title | Quantified Target & Measurement Condition | Traceability (`OBJ` / `FR`) |
| :--- | :--- | :--- | :--- | :--- |
| **`NFR-SEC-001`** | `MUST` | **Zero Unauthorized Filesystem Escape** | **`100%`** of automated and adversarial path-traversal, relative-path (`..`), null-byte, case-folding, Windows UNC/device-namespace (`\\?\`, `CON`, `NUL`), symlink, directory-junction, and hardlink escape test vectors MUST be blocked prior to file open/stat with HTTP `403`/`404` and a security audit entry. | `OBJ-01`, `FR-STR-003`, `FR-STR-004` |
| **`NFR-SEC-002`** | `MUST` | **Cryptographic Algorithm Baseline** | The platform MUST enforce modern cryptographic primitives: **TLS 1.3** (TLS 1.0/1.1/1.2 disabled by default for internal peer links), **Argon2id** (`m ≥ 19 MiB, t ≥ 2, p = 1`) for password hashing, **Ed25519 / X25519** (or P-256) for device identity, **AEAD (ChaCha20-Poly1305 or AES-256-GCM)** for encrypted storage credentials and relay payloads, and **BLAKE3 or HMAC-SHA256** for signed URLs and chunk verification. | `OBJ-01`, `OBJ-03`, `FR-IAM-003`, `FR-IAM-005`, `FR-NET-003` |
| **`NFR-SEC-003`** | `MUST` | **Token, Pairing & Signed URL Lifetimes** | Short-code / QR pairing challenges MUST expire in **`≤ 5 minutes`** (single-use); interactive access tokens MUST expire in **`≤ 15 minutes`** (with rotatable refresh tokens bound to device cryptographic identity); signed media streaming/download URLs MUST be scoped to single item/session and expire in **`≤ 1 hour`** (or immediately upon session revocation within **`≤ 2 seconds`** propagation). | `OBJ-01`, `FR-IAM-006`, `FR-IAM-009`, `FR-STM-008` |
| **`NFR-SEC-004`** | `MUST` | **Brute-Force & Abuse Rate Limiting** | Authentication, pairing code verification, and external share-token endpoints MUST enforce IP and device rate limiting (default **`≤ 5 failed attempts per minute`** with exponential backoff / temporary lockout) while remaining resilient against memory-exhaustion DoS via bounded rate-limiter tables. | `OBJ-01`, `FR-IAM-003`, `FR-IAM-006`, `FR-FIL-008` |
| **`NFR-SEC-005`** | `MUST` | **Zero Unconsented External Network Egress** | With default settings (external metadata providers off, external AI off, federation off), a running UMH installation MUST make **`0` uninitiated outbound connections** to third-party internet servers (verified via network packet capture in integration tests). | `OBJ-01`, `FR-IAM-001`, `FR-MED-004`, `FR-ADV-001` |

---

### 3.5 Reliability, Availability & Fault Recovery (`NFR-REL`)

| Req ID | Priority | Metric / Requirement Title | Quantified Target & Measurement Condition | Traceability (`OBJ` / `FR`) |
| :--- | :--- | :--- | :--- | :--- |
| **`NFR-REL-001`** | `MUST` | **Unplanned Crash & Database Integrity Recovery** | Following an abrupt process termination (`SIGKILL` / power loss simulation) during active indexing or file writing, the Host Service MUST restart cleanly within **`≤ 5 seconds`**, recover SQLite WAL / PostgreSQL transactional consistency with **`0` corrupt database rows**, and clean up orphaned temporary upload/transcode files automatically. | `OBJ-01`, `OBJ-05`, `FR-HOST-002`, `FR-HOST-005`, `FR-FIL-005` |
| **`NFR-REL-002`** | `MUST` | **Hot-Plug & Host Offline Detection Latency** | When a removable USB drive is disconnected or an enrolled storage host drops offline, the system MUST detect the state change within **`≤ 3 seconds`** for local removable volumes and **`≤ 10 seconds`** for remote hosts (via heartbeat timeout), failing in-flight I/O gracefully without crashing or hanging client UI threads. | `OBJ-01`, `OBJ-03`, `FR-STR-007` |
| **`NFR-REL-003`** | `MUST` | **Network Tier Failover & Transfer Resumption** | During an active network transition (e.g., Direct LAN drop forcing fallback to Overlay or Self-Hosted Relay), the Connection Orchestrator MUST complete failover within **`≤ 5 seconds`** and resume chunked file transfers or HLS segment fetching from the last verified chunk/segment with **`0` duplicate re-transfer of already committed chunks**. | `OBJ-03`, `OBJ-04`, `FR-NET-007`, `FR-FIL-004` |
| **`NFR-REL-004`** | `MUST` | **Malformed Media & Poison-File Isolation** | A truncated, corrupt, or maliciously crafted media/archive file MUST never panic the Rust host process (`unwrap()`/`expect()` forbidden on untrusted inputs); probing failure on any single file MUST time out within **`≤ 10 seconds`**, quarantine the file entry with diagnostic status, and allow indexing of remaining files to continue uninterrupted. | `OBJ-02`, `OBJ-05`, `FR-MED-001`, `FR-FIL-003` |

---

### 3.6 Accessibility, Usability & Cross-Platform Ergonomics (`NFR-ACC`)

| Req ID | Priority | Metric / Requirement Title | Quantified Target & Measurement Condition | Traceability (`OBJ` / `FR`) |
| :--- | :--- | :--- | :--- | :--- |
| **`NFR-ACC-001`** | `MUST` | **WCAG 2.2 Level AA Accessibility Compliance** | Web, Desktop, Mobile, and TV interfaces MUST satisfy **WCAG 2.2 Level AA** standards: text contrast ratio **`≥ 4.5:1`** (normal text) and **`≥ 3:1`** (large text / UI controls / focus indicators), semantic ARIA/accessibility labels on **`100%`** of interactive controls, and support for OS dynamic font scaling (`100%–200%`) and `prefers-reduced-motion`. | `OBJ-02`, `OBJ-04`, `FR-CLI-001` |
| **`NFR-ACC-002`** | `MUST` | **100% Keyboard & Android TV D-Pad Operability** | Every user flow on Web/Desktop MUST be operable via keyboard alone with visible focus rings and zero focus traps. On Android TV, **`100%`** of screens, dialogs, player controls, subtitle pickers, and pairing flows MUST be operable using only a 5-way D-pad (`Up`, `Down`, `Left`, `Right`, `Select/Center`) plus `Back` and `Play/Pause`, viewable at a 10-foot (3-meter) distance. | `OBJ-02`, `FR-CLI-001`, `FR-CLI-005` |
| **`NFR-ACC-003`** | `MUST` | **Complete UI State & Recovery Coverage** | **`100%`** of data-driven views and interactive actions across all clients MUST implement explicit, tested states for: `Loading`, `Empty`, `Populated`, `Offline / Host Sleeping`, `Permission Denied`, and `Actionable Error with Retry/Recovery`—zero dead buttons, silent failures, or infinite spinners. | `OBJ-02`, `OBJ-04`, `FR-CLI-001` |

---

### 3.7 Quality, Testing, Maintainability & Compliance (`NFR-QA`)

| Req ID | Priority | Metric / Requirement Title | Quantified Target & Measurement Condition | Traceability (`OBJ` / `FR`) |
| :--- | :--- | :--- | :--- | :--- |
| **`NFR-QA-001`** | `MUST` | **Verified Automated Test Coverage Thresholds** | Automated unit, integration, and E2E test suites MUST achieve **`≥ 90%` overall line/branch code coverage** across the workspace, and **`≥ 95%` coverage** in critical security, authentication, RBAC authorization, storage root containment, path resolution, and networking/relay modules, with **`100%`** of required tests passing. | Global Contract §4, `FR-STR-003`, `FR-IAM-008`, `FR-NET-003` |
| **`NFR-QA-002`** | `MUST` | **Zero Lint, Formatting, Static Analysis or High/Critical CVE Warnings** | All code merged or released MUST pass `cargo fmt --check`, `cargo clippy -- -D warnings`, `flutter analyze`, `eslint`/`svelte-check`, and dependency vulnerability/license scans (`cargo-audit`, `cargo-deny`, npm/pub audit) with **`0` compiler warnings** and **`0` unmitigated Critical/High vulnerabilities**. | Global Contract §4, `AMB-05` |
| **`NFR-QA-003`** | `MUST` | **Standalone Reproducible Artifacts & Provenance** | Every release build MUST produce standalone, directly installable/runnable per-platform artifacts (no nested multi-platform mega-ZIPs), accompanied by a machine-readable **CycloneDX / SPDX SBOM**, **SHA-256 checksum manifest**, license attribution bundle, and clean-environment launch verification evidence. | Global Contract §4, §8 |

---

## 4. Summary of Requirements Catalog (Subphases 0.1.2 – 0.1.3)

| Section | Category | Requirement IDs | Total Count |
| :--- | :--- | :--- | :--- |
| **Section 1 (0.1.2)** | Functional Requirements (`FR-HOST`, `FR-IAM`, `FR-STR`, `FR-MED`, `FR-STM`, `FR-NET`, `FR-FIL`, `FR-CLI`, `FR-ADM`, `FR-ADV`) | `70` unique IDs (`64 MUST`, `2 SHOULD`, `4 MAY`) | **70** |
| **Section 3 (0.1.3)** | Measurable Nonfunctional Requirements (`NFR-PERF-001..007`, `NFR-RES-001..005`, `NFR-SEC-001..005`, `NFR-REL-001..004`, `NFR-ACC-001..003`, `NFR-QA-001..003`) | `27` unique IDs (`27 MUST`) | **27** |
| **CUMULATIVE TOTAL** | **Functional + Nonfunctional Baseline** | **`97` Immutable Requirements** | **97** |

---

## 5. Detailed Storage, Media Library, Adaptive Streaming & Universal File Platform Requirements (Subphase 0.1.5)

This section expands the high-level functional (`FR-STR-*`, `FR-MED-*`, `FR-STM-*`, `FR-FIL-*`) and nonfunctional (`NFR-*`) requirements into rigorous domain specifications, state lifecycles, data rules, and edge-case behaviors required for Stage 2, Stage 3, Stage 4, and Stage 6 engineering.

---

### 5.1 Storage Studio & Universal Storage Engine Detailed Specification (`FR-STR-001`..`011`)

#### 5.1.1 Storage Root Authorization & Path Resolution Invariants
1. **No Implicit Full-Disk Exposure:** Installing or starting a UMH Storage Host MUST expose **zero** directories by default. Every exposed directory or volume MUST be explicitly selected and confirmed by an authenticated Host Administrator via **Storage Studio** (`FR-STR-002`).
2. **Forbidden System Paths Denylist:** Storage Studio MUST prevent users from authorizing critical OS root or virtual/device directories in `Read-Write` mode (and block security-sensitive paths entirely), including:
   - **Windows:** `C:\Windows`, `C:\Program Files`, `C:\Program Files (x86)`, `C:\ProgramData`, `System Volume Information`, `$RECYCLE.BIN`, and UMH's own database/keystore directory.
   - **Linux:** `/proc`, `/sys`, `/dev`, `/etc`, `/boot`, `/run`, `/var/run`, `/root`, and the UMH service state directory.
   - **macOS:** `/System`, `/Library`, `/private`, `/dev`, `/etc`, and `~/Library/Keychains`.
3. **Canonical Root Containment Algorithm (`FR-STR-003`, `FR-STR-004`, `NFR-SEC-001`):**
   - When an Authorized Storage Root `R` is registered, the host resolves and persists its canonical physical path `Canon(R)` along with its volume/filesystem identifier (`VolumeSerialNumber` on Windows, `st_dev` / UUID on Unix, SAF tree URI on Android, Security-Scoped Bookmark data on iOS).
   - For every incoming relative request path `P` under root `R`:
     1. Reject immediately if `P` contains null bytes (`\0`), raw `..` segments after lexical normalization, Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9`), or alternate data stream syntax (`file.txt:ads`).
     2. On Linux (kernel 5.6+), open files relative to the root directory file descriptor using `openat2` with `RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS`.
     3. On Windows, macOS, and fallback POSIX paths, inspect each path component for reparse points / NTFS junctions / symbolic links (`FILE_ATTRIBUTE_REPARSE_POINT` / `lstat` `S_IFLNK`), reject symlinks unless an explicit admin-enabled "Allow Intra-Root Symlinks Only" policy is active, and verify that the final resolved handle's canonical path strictly starts with `Canon(R)` before any read/write bytes are transferred.

#### 5.1.2 Storage Root Lifecycle & Hot-Plug State Machine (`FR-STR-007`, `FR-STR-009`, `NFR-REL-002`)
Every Authorized Storage Root MUST maintain an explicit deterministic state machine:

```
[CONFIGURED / INITIALIZING]
       │
       ▼ (Volume mounted & path verified)
   [ONLINE_IDLE] ◄──────────────────────────────────────┐
       │                                                │
       ├──► [ONLINE_INDEXING] (Incremental/Watcher scan)─┘
       │
       ├──► [DEGRADED_LOW_SPACE / IO_WARN] (<5% or <2 GB free, or high I/O latency)
       │
       ├──► [OFFLINE_UNPLUGGED] (Removable USB/SD ejected or network mount unreachable)
       │
       ├──► [OFFLINE_HOST_SLEEPING] (Enrolled laptop/mobile host suspended or disconnected)
       │
       ├──► [MIGRATING] (Read-only lock while Root Migration Tool relocates path/volume)
       │
       └──► [REVOKED / DISABLED] (Admin revoked root; active streams/transfers terminated)
```

- **Crucial Non-Destructive Offline Rule:** When a root transitions to `OFFLINE_UNPLUGGED` or `OFFLINE_HOST_SLEEPING`, the indexer MUST **never** purge its files or media metadata from the catalog. Instead, items remain browseable in the library and file explorer with an explicit `Offline (Drive Unplugged / Host Sleeping)` badge (`FR-FIL-002`), and transition back to `ONLINE_IDLE` automatically within `≤ 3 seconds` of local drive reconnection or `≤ 10 seconds` of remote host heartbeat restoration (`NFR-REL-002`).

#### 5.1.3 Bounded Incremental Indexing & Watcher Pipeline (`FR-STR-008`, `NFR-PERF-005`, `NFR-RES-002`)
1. **Two-Phase Indexing Pipeline:**
   - **Phase A (Fast Stat & Tree Walk — Bounded Queue capacity `512`):** Traverses non-excluded directories, recording `(root_id, relative_path, size_bytes, mtime_unix_ns, inode_or_file_id)`. If `(size_bytes, mtime_unix_ns)` matches the existing database record, the file is skipped immediately without opening or hashing (`NFR-PERF-005`).
   - **Phase B (Deep Content & Media Probe — Bounded Queue capacity `64`):** New or modified files are enqueued by priority (`Interactive User Folder Browse` > `Recently Added Media` > `Background Bulk Scan`):
     - Computes fast content fingerprint: **Partial BLAKE3** (first 64 KB + middle 64 KB + last 64 KB + file size) for fast rename/move/duplicate correlation, followed by full **BLAKE3** hashing on background idle or duplicate confirmation (`FR-FIL-006`).
     - Invokes `ffprobe` / tag extraction / thumbnail generation for media files depending on the root's **Storage Profile** (`FR-STR-006`).
2. **Rename & Move Detection Without Metadata Loss:** If a file disappears from path `A` and appears at path `B` within the same root (or during a root scan) with an identical `(size_bytes, fast_blake3_fingerprint)`, the indexer MUST update the existing file/media record's path in-place so watch history, playlists, collections, and custom metadata are preserved.

#### 5.1.4 Network & Object Storage Adapter Requirements (`FR-STR-010`)
- All network adapters (**SMB/CIFS v2/v3**, **NFS v3/v4**, **WebDAV over HTTPS**, **S3-Compatible Object Storage**) MUST implement a unified Rust trait (`StorageBackend`) providing: `stat`, `list_dir_stream`, `open_read_range(offset, len)`, `atomic_write_stream`, `rename`, `delete`, and `health_check`.
- Adapter credentials (SMB passwords, S3 secret keys, WebDAV tokens) MUST be encrypted at rest using **AEAD (ChaCha20-Poly1305 or AES-256-GCM)** keyed from the host's master secret store (`NFR-SEC-002`) and never returned in plaintext via API responses or logs.

---

### 5.2 Media Library, Metadata & Watch History Detailed Specification (`FR-MED-001`..`008`)

#### 5.2.1 Supported Media Classification & Virtual Hierarchy
| Media Domain | Entity Hierarchy | Supported File Extensions / Containers (Probed via Magic Bytes + `ffprobe`) | Grouping & Multi-Source Rules |
| :--- | :--- | :--- | :--- |
| **Movies** | `Collection (Optional)` → `Movie` → `MediaVersion(s)` → `MediaFile(s)` | `.mkv`, `.mp4`, `.m4v`, `.mov`, `.avi`, `.webm`, `.ts`, `.m2ts` | Multiple resolutions/editions (e.g., `4K HDR` on Desktop Host A + `1080p SDR` on Laptop Host B) merge under one `Movie` card with a version/host selector (`FR-MED-005`). |
| **Series / TV** | `Series` → `Season` (including `Season 0 / Specials`) → `Episode` → `MediaVersion(s)` | `.mkv`, `.mp4`, `.m4v`, `.mov`, `.avi`, `.webm`, `.ts` | Supports standard `S01E01`, multi-episode files (`S01E01-E02`), date-based episodes (`2026-11-29`), and absolute anime numbering. |
| **Personal Videos** | `Folder / Album` → `PersonalVideo` | `.mp4`, `.mov`, `.mkv`, `.webm`, `.avi`, `.3gp` | Preserves folder hierarchy, recording timestamp (EXIF/QuickTime creation date), GPS tags (if local-only), and camera metadata without forcing movie database matching. |
| **Music & Audio** | `Artist / Album Artist` → `Album` (`Disc #`) → `Track` | `.flac`, `.mp3`, `.m4a` (AAC/ALAC), `.ogg`, `.opus`, `.wav`, `.aiff`, `.wv` | Reads ID3v2.3/2.4, Vorbis Comments, MP4 atoms; supports multi-disc albums, compilation albums (`Various Artists`), embedded cover art, sidecar `cover.jpg`, and synchronized lyrics (`.lrc`). |
| **Photos** | `Timeline / Folder / Album` → `PhotoItem` | `.jpg`/`.jpeg`, `.png`, `.webp`, `.heic`/`.heif`, `.avif`, `.gif`, `.tiff`, raw formats (`.cr2`, `.cr3`, `.nef`, `.arw`, `.dng`) | Extracts EXIF orientation, capture date, camera/lens model, dimensions; generates multi-tier cached WebP/JPEG thumbnails (`256px`, `1024px`, `2048px`). |

#### 5.2.2 Metadata Precedence & Non-Destructive Override Rules (`FR-MED-003`, `FR-MED-004`)
Metadata fields (Title, Sort Title, Year, Overview, Genres, Cast/Crew, Rating, Poster, Backdrop) MUST resolve according to a strict 4-layer precedence hierarchy (highest to lowest):
1. **Layer 1 (Highest): User Manual Edit & Locked Fields** — Stored in the UMH database with per-field lock flags (`is_title_locked`, `is_poster_locked`, etc.). Re-indexing or metadata refreshes MUST never overwrite locked fields.
2. **Layer 2: Local Sidecar Files** — Kodi/Plex/Jellyfin-compatible `.nfo` XML files and local artwork (`poster.jpg`, `fanart.jpg`, `season01-poster.jpg`, `<filename>-thumb.jpg`) co-located in the media folder.
3. **Layer 3: Opt-In External Metadata Providers** — Cached responses from administrator-enabled external metadata APIs (`FR-MED-004`, disabled or opt-in per library to honor `NFR-SEC-005`).
4. **Layer 4 (Fallback): Local Embedded Tags & Filename Parser** — Embedded container tags (MP4/MKV/ID3/EXIF) and deterministic regex/token filename parsing (`Title (Year) [Resolution]`).

#### 5.2.3 Watch Progress, Completion Thresholds & Cross-Device Resume (`FR-MED-007`)
1. **Heartbeat Cadence:** Active playback clients report progress (`position_ms`, `playback_state`, `audio_track_id`, `subtitle_track_id`, `session_id`) every **10 seconds** during playback and immediately on `Pause`, `Seek`, `Stop`, or `Track Change`.
2. **Resume & Completion Thresholds:**
   - **Unwatched / Ignore Short Preview:** Playback stopped at `< 3%` of total duration (or `< 60 seconds` for items longer than 20 minutes) does not create a resume marker unless the user explicitly clicks "Save Position".
   - **In-Progress (Resume Active):** Playback between `3%` and `92%` marks the item `In Progress` and places it in the profile's **Continue Watching / Up Next** row across all devices.
   - **Completed (Watched):** Playback reaching `≥ 92%` (typical end-credits start) automatically marks the item `Watched`, increments `play_count`, clears the partial resume offset, and (for Series) cues the next episode in **Up Next**.
3. **Conflict Resolution for Offline Watch Progress:** If a user watches a selectively synced file offline on a mobile device (`FR-FIL-007`) and reconnects later, playback history syncs using `(profile_id, media_item_id, client_timestamp_utc)` with Last-Writer-Wins for resume position and additive union for play counts.

---

### 5.3 Adaptive Streaming & Media Pipeline Detailed Specification (`FR-STM-001`..`008`)

#### 5.3.1 Deterministic 4-Stage Playback Decision Cascade (`FR-STM-001`)
When a client requests playback of `MediaFile`, it submits a `ClientPlaybackCapabilities` payload (supported containers, video codecs + max profile/level/bit-depth/resolution, audio codecs + max channels, subtitle formats, and current connection tier/estimated bandwidth). The Host Streaming Engine evaluates in strict order:

| Stage | Pipeline Mode | Condition for Selection | Delivery Protocol | Host CPU / GPU Cost |
| :--- | :--- | :--- | :--- | :--- |
| **Stage 1** | **Direct Play** | Client natively supports source container + video codec/profile/resolution + selected audio codec, AND measured/configured link bandwidth ≥ `1.25 × source_bitrate`. | HTTP/HTTPS `GET` with `206 Partial Content` byte-range streaming (`Accept-Ranges: bytes`). | **Near Zero** (pure async disk/adapter read + TLS socket send). |
| **Stage 2** | **Direct Stream (Remux)** | Client natively supports source **video codec** and **audio codec**, and bandwidth ≥ `1.25 × source_bitrate`, BUT does not support the source container (e.g., `.mkv` on Safari/iOS/Web MSE) or requires HLS segmentation. | **HLS (`fMP4` or `MPEG-TS`)** via `ffmpeg -c:v copy -c:a copy`. | **Very Low** (container demux/mux only; `< 5%` single CPU core). |
| **Stage 3** | **Audio Transcode (Video Copy)** | Client natively supports source **video codec** and bandwidth is sufficient, BUT does not support the source audio codec or channel layout (e.g., `MKV` with `H.264` + `TrueHD 7.1` / `DTS` played on Web Browser or stereo mobile). | **HLS (`fMP4` / `MPEG-TS`)** via `ffmpeg -c:v copy -c:a aac -ac 2` (or `eac3` 5.1 where supported). | **Low** (audio encode only; `< 10–15%` single CPU core). |
| **Stage 4** | **Full Adaptive Video + Audio Transcode** | Client does not support the video codec/bit-depth (e.g., `HEVC 10-bit` or `AV1` on legacy hardware), OR link bandwidth < source bitrate, OR user requests burn-in of complex bitmap/ASS subtitles on a player without native rendering. | **Multi-Variant ABR HLS** via GPU hardware encoder (`QSV`/`NVENC`/`AMF`/`VA-API`/`VideoToolbox`) or bounded CPU fallback (`libx264`). | **Moderate (GPU) to High (CPU)** — strictly governed by `NFR-RES-003` concurrency and CPU caps. |

#### 5.3.2 Default Adaptive Bitrate (ABR) Ladder & Source Capping (`FR-STM-003`, `NFR-PERF-004`)
- The host MUST never upscale a transcode above the source media's native resolution or bitrate.
- When Stage 4 (Full Transcode) is active, the host exposes an HLS Master Playlist (`master.m3u8`) containing only tiers `≤ source_resolution`:
  - **4K Tier (2160p):** `15–25 Mbps` (only when GPU hardware encoder is available AND source is 4K; disabled on CPU-only fallback to prevent thermal/CPU starvation per `NFR-PERF-004`).
  - **1080p High:** `8.0 Mbps` (H.264 High@L4.1, AAC 192 kbps)
  - **1080p Standard:** `4.5 Mbps` (H.264 High@L4.0, AAC 160 kbps)
  - **720p Standard:** `2.5 Mbps` (H.264 Main@L3.1, AAC 128 kbps)
  - **480p Low Bandwidth / Relay Saver:** `1.2 Mbps` (H.264 Main@L3.0, AAC 128 kbps)
  - **360p Emergency Fallback:** `600 kbps` (H.264 Baseline/Main, AAC 96 kbps)
- **HLS Segment Duration & Seeking (`FR-STM-002`):** Segments default to **`4 seconds`** (keyframe-aligned `-g` / `-force_key_frames`). When a client seeks to time `T` outside cached segments, the host kills or repositions the active `ffmpeg` worker using fast input seeking (`ffmpeg -ss <T> -i <input> ... -output_ts_offset <T>`) so playback resumes within `≤ 3.0 seconds` (`NFR-PERF-004`).

#### 5.3.3 Subtitle & Multi-Audio Pipeline (`FR-STM-006`)
1. **Text Subtitles (`.srt`, `.vtt`, embedded `subrip`/`webvtt`):** Extracted or converted on the fly to **WebVTT** and **SRT** endpoints so all clients can toggle subtitles instantaneously without restarting video playback or burning CPU on video re-encoding.
2. **Styled Subtitles (`.ass` / `.ssa`):** Served natively as raw `.ass` to Desktop (`libmpv`) and capable Android (`Media3`/custom overlay) clients; converted to WebVTT (preserving basic positioning/italics) or optionally burned into the video stream on clients lacking ASS renderers.
3. **Bitmap Subtitles (`PGS` / `DVD VobSub`):** Direct-played on Desktop (`libmpv`) and Android TV (`Media3`); triggers video transcode burn-in (`overlay` filter) only when selected on Web/iOS players that cannot render bitmap subtitle streams natively.

---

### 5.4 Universal File Platform, Transfers, Sync & Sharing Detailed Specification (`FR-FIL-001`..`008`)

#### 5.4.1 File Residency State Matrix (`FR-FIL-002`, `FR-FIL-007`)
Every file entry presented to a client has two orthogonal state dimensions: **Host Availability** and **Local Client Residency**:

| Residency State | Visual Badge / Icon | Local Disk Usage on Client | Behavior on Open / Play | Behavior When Host Goes Offline |
| :--- | :--- | :--- | :--- | :--- |
| **`REMOTE_ON_DEMAND`** *(Default)* | Cloud / Remote Host Node badge | `0 bytes` (metadata cached only) | Streams directly over HTTP `206` / HLS or fetches preview on demand. | Transitions to `UNAVAILABLE_HOST_OFFLINE`; metadata remains visible; open action shows clear offline host prompt. |
| **`CACHED_EPHEMERAL`** | Cached badge | Uses bounded LRU client cache quota | Opens instantly from local cache after quick `etag`/`blake3` freshness check if host is online. | Opens from local cache in read-only mode if cache entry is complete. |
| **`SYNCED_PINNED`** *(Selective Sync)* | Solid Pin / Checkmark badge | Full file size stored in user's Selective Sync folder | Opens at native local disk speed (`0 ms` network latency). | Remains **100% accessible offline** (`Read-Only` or `Read-Write` depending on root permission). Local edits queue for conflict-checked sync on reconnect. |

#### 5.4.2 Chunked Resumable Transfer Protocol (`FR-FIL-004`, `NFR-PERF-006`, `NFR-REL-003`)
1. **Session Initialization:** Client initiates an upload or multi-file download via `POST /api/v1/transfers/sessions`, specifying target root, relative path, total byte size, modified timestamp, preferred chunk size (adaptive: **`4 MB`** default on WAN/Relay, **`16 MB`** on Direct LAN), and expected whole-file **BLAKE3** hash (if known upfront).
2. **Chunk Upload & Verification:**
   - Each chunk `i` is uploaded via `PATCH /api/v1/transfers/sessions/{transfer_id}/chunks/{i}` with `Content-Range` and `X-Chunk-Blake3` headers.
   - The host verifies the chunk's BLAKE3 digest in memory before writing to an isolated staging file (`<root>/.umh-staging/<transfer_id>.part`).
   - If a network drop or tier failover occurs (`NFR-REL-003`), the client queries `GET /api/v1/transfers/sessions/{transfer_id}` to retrieve the bitmap/offset of committed chunks and resumes from the first uncommitted chunk.
3. **Atomic Commit & Versioning (`FR-FIL-005`, `AMB-03`):**
   - Once all chunks are verified and the final whole-file BLAKE3 digest matches, the host atomically renames the `.part` file to the target path.
   - If the target file already exists on a root with **Optional File Versioning** enabled (`AMB-03`), the previous file is atomically moved to `<root>/.umh-versions/<relative_path>/<timestamp_utc>_<short_hash>.<ext>` before the new file is committed, pruning old versions that exceed the root's retention count (`default: 5 versions`), age (`default: 30 days`), or quota (`default: 10% of root capacity`).

#### 5.4.3 Safe Archive Inspection & Preview Guardrails (`FR-FIL-003`, `NFR-REL-004`)
- **Zero-Unpack Archive Browsing:** When a user clicks a `.zip` or `.tar` archive, the host reads the central directory / tar headers in a bounded streaming reader (capped at `≤ 50,000` entries and `≤ 32 MB` directory metadata RAM) without extracting payload files to disk.
- **Zip-Bomb & Traversal Protection:** Single-file extraction or preview from an archive MUST reject entries containing `..` / absolute paths and abort immediately if decompressed byte output exceeds a configurable compression ratio guard (`default: > 100:1` and `> 1 GB` uncompressed preview size).

---

## 6. Detailed Identity, Device Enrollment, Cryptographic Pairing & RBAC Permission Requirements (Subphase 0.1.6)

This section specifies the zero-trust identity architecture, account/profile hierarchy, asymmetric device key lifecycle, QR/short-code cryptographic pairing protocol, RBAC + per-Storage-Root permission evaluation engine, session token rotation/revocation, and tamper-evident audit logging required for Stage 1 (`FR-IAM-001`..`010`, `NFR-SEC-001`..`005`).

---

### 6.1 Self-Hosted Identity Hierarchy & Bootstrap Security (`FR-IAM-001`..`004`)

#### 6.1.1 Zero-Cloud Bootstrap & First-Run Setup
1. **No Default Credentials:** UMH MUST never ship with hardcoded default administrator usernames or passwords (`admin/admin` is strictly forbidden).
2. **Cryptographic First-Run Bootstrap Token:** On first startup with an uninitialized identity database, the Primary Hub generates a high-entropy single-use **First-Run Setup Token** (256-bit random token printed to local stdout/service log and written to a `0600` owner-only local bootstrap file) valid only via `localhost` (or explicit setup token submission) to create the initial `SuperAdmin` account. Once the initial `SuperAdmin` account is created, the bootstrap file is securely shredded and the bootstrap endpoint permanently disables itself.

#### 6.1.2 Account vs. Household Profile Separation (`FR-IAM-001`, `FR-IAM-002`)
UMH separates **Authenticated Accounts** (security principals with credentials, MFA, and device bindings) from **User Profiles** (household viewing/browsing contexts under an account or installation):

| Entity | Purpose & Scope | Security & Isolation Properties |
| :--- | :--- | :--- |
| **`Account`** | Primary login principal (`SuperAdmin`, `HostAdmin`, `StandardUser`, `GuestUser`). Authenticates via username/password + optional TOTP MFA (`FR-IAM-004`). | Owns cryptographic sessions, enrolled client/host devices, and maximum RBAC ceiling. |
| **`Profile`** | Individual household viewer context (e.g., `Alex (Admin)`, `Sam`, `Kids Living Room`) bound to an Account. | Maintains isolated watch history, resume positions (`FR-MED-007`), playlists, favorites, content rating restrictions (e.g., `PG-13` ceiling for Kids profiles), and an optional **4–8 digit Profile PIN** hashed with Argon2id to prevent children or guests from switching into an Adult/Admin profile on a shared Android TV. |

#### 6.1.3 Credential Hashing, MFA & Self-Hosted Recovery (`FR-IAM-003`, `FR-IAM-004`, `NFR-SEC-002`)
1. **Argon2id Parameters:** All account passwords, profile PINs, and password-protected share tokens MUST be hashed with **Argon2id** (`version = 0x13`, memory `m ≥ 19,456 KiB`, iterations `t ≥ 2`, parallelism `p = 1`, `128-bit` CSPRNG salt, `256-bit` output tag).
2. **Optional TOTP MFA (`FR-IAM-004`):**
   - Compliant with **RFC 6238** (`HMAC-SHA1`/`SHA256`, 6 digits, 30-second step, `±1` step clock-drift tolerance, replay cache blocking reuse of any TOTP code within its validity window).
   - Enrollment generates **10 single-use 80-bit alphanumeric Recovery Codes** (displayed once to the user and stored hashed via Argon2id).
3. **Offline CLI & Admin Account Recovery (`FR-IAM-003`):**
   - If a sole `SuperAdmin` loses both password and MFA device, recovery requires local OS shell/administrator access on the Primary Hub machine via `umh-host admin recover --generate-one-time-reset`, which writes an audited recovery event and issues a 5-minute local reset token without requiring external email or cloud servers.

---

### 6.2 Cryptographic Device Identity & QR / Short-Code Pairing Protocol (`FR-IAM-005`..`007`)

#### 6.2.1 Device Cryptographic Keypair & Fingerprint
1. Every UMH Host and Client generates a long-term **`Ed25519`** signing keypair (and derives or pairs an **`X25519`** key-agreement keypair) inside its platform-secure keystore (`FR-CLI-006`) on first launch.
2. The device's immutable **`DeviceId`** is derived from the **BLAKE3-256** digest of its public key, formatted with a human-verifiable visual fingerprint (e.g., `UMH-DEV-7F3A-9C12-E4B8`) displayed during pairing to prevent MITM substitution.

#### 6.2.2 Zero-Trust QR & Short-Code Pairing Handshake (`FR-IAM-006`, `NFR-SEC-003`)
To pair a new client (such as an Android TV or mobile phone) or a new Enrolled Storage Host Node without typing complex passwords on a TV remote:

```
[New Device (TV / Host Node)]                   [Primary Hub]                   [Approving Admin/User Device]
             │                                        │                                       │
  1. Generate Ed25519 Keypair (Pub_D, Priv_D)         │                                       │
  2. POST /api/v1/auth/pair/request ─────────────────►│                                       │
     { Pub_D, device_name, role, capabilities, nonce }│                                       │
             │                                        ├── 3. Issue Challenge (TTL <= 5 min)   │
             │◄───────────────────────────────────────┤   { pair_id, short_code: "K9M4-X7P2", │
  4. Render QR Code + Short Code + Visual Fingerprint │     qr_payload, hub_fingerprint }     │
             │                                        │                                       │
             │                                        │◄── 5. Scan QR or Enter Short Code ────┤
             │                                        │    Verify Device Fingerprint & Role   │
             │                                        │    POST /api/v1/auth/pair/approve     │
             │                                        │    { pair_id, assigned_account,       │
             │                                        │      assigned_role, root_grants }     │
             │                                        │                                       │
             │◄── 6. WebSocket / Long-Poll Push ──────┤                                       │
             │    { Hub_Cert, Device_Enrollment_Cert, │                                       │
             │      Initial_Refresh_Token (bound to   │                                       │
             │      Pub_D), Signature_Hub }           │                                       │
             │                                        │                                       │
  7. Verify Signature_Hub & Persist Credentials       │                                       │
```

- **Security Invariants of Pairing:**
  - Pairing challenges expire strictly in **`≤ 5 minutes`** (`NFR-SEC-003`), allow at most **3 failed short-code verification attempts** before automatic invalidation, and are rate-limited (`≤ 5 requests/minute/IP` per `NFR-SEC-004`).
  - A device requesting enrollment as a **`Storage Host Node`** (`FR-HOST-001`) MUST be approved explicitly by a `SuperAdmin` or `HostAdmin`, never by a `StandardUser` or `GuestUser`.

---

### 6.3 Two-Tier RBAC & Per-Root Permission Evaluation Engine (`FR-IAM-008`)

Access control in UMH is evaluated using a **Two-Tier Intersection Model**: **Global Account Role** $\cap$ **Storage-Root / Library Grant** $\cap$ **Profile Policy**.

#### 6.3.1 Global Account Roles Matrix
| Capability / Action | `SuperAdmin` | `HostAdmin` | `StandardUser` | `GuestUser` | `ShareTokenRecipient` |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Manage Hub settings, users, global RBAC, federation & plugins | **YES** | No | No | No | No |
| Enroll a Storage Host Node & configure Storage Studio roots on owned hosts | **YES** | **YES** *(Own Hosts)* | **Optional** *(Only if explicitly granted `CanEnrollMobileOrPersonalHost`)* | No | No |
| Approve new client device pairing (TV/Mobile/Desktop) | **YES** *(Any Account)* | **YES** *(Own Account)* | **YES** *(Own Account)* | No | No |
| Browse & stream from explicitly granted Media Libraries / Roots | **YES** | **YES** | **YES** | **YES** *(Granted only)* | **Scoped to Token target only** |
| Read / Download files in granted Storage Roots | **YES** | **YES** | **YES** *(If Root Grant ≥ `Read-Only`)* | **YES** *(If Root Grant ≥ `Read-Only`)* | **YES** *(If Token scope includes `Download`)* |
| Upload / Rename / Move / Delete files in granted Storage Roots | **YES** *(If Root is `Read-Write`)* | **YES** *(If Root is `Read-Write`)* | **YES** *(If Root is `Read-Write` AND User Grant ≥ `Read-Write`)* | No | **Upload-Only** *(Only if Token scope is `Upload-Only Dropbox`)* |
| Create internal shares or expiring external share links (`FR-FIL-008`) | **YES** | **YES** | **Configurable per User** (`can_create_shares`) | No | No |
| View & export global security audit logs (`FR-IAM-010`) | **YES** | **Own Hosts Only** | **Own Sessions Only** | No | No |

#### 6.3.2 Deterministic Permission Evaluation Rule (Deny-by-Default)
Every API request, WebSocket subscription, media stream start, and file operation MUST pass a single centralized policy evaluator (`AuthorizationEngine::authorize(Principal, Device, Action, Resource)`) where:
1. **Default Deny:** If no explicit grant exists linking `(Account, Profile)` to `TargetStorageRoot` (or `TargetLibrary`), access is **DENIED (`403 Forbidden`)**.
2. **Physical Root Ceiling:** A user's effective permission on a Storage Root can **never exceed** the Storage Root's configured access mode (`FR-STR-005`). If a Storage Root is configured in Storage Studio as `Read-Only`, even a `SuperAdmin` cannot write, rename, or delete files through the file platform APIs until the root configuration is explicitly changed to `Read-Write` (which emits a high-priority audit log entry).
3. **Device Trust Check:** If the requesting `DeviceId` is in `PAUSED`, `REVOKED`, or `KEY_ROTATION_REQUIRED` status, access is immediately **DENIED (`401 Unauthorized`)** regardless of token validity.

---

### 6.4 Session Management, Token Binding & Instant Revocation (`FR-IAM-009`, `FR-STM-008`, `NFR-SEC-003`)

1. **Device-Bound Dual-Token Architecture:**
   - **Short-Lived Access Token (`TTL ≤ 15 minutes`):** Stateless or cached signed token (`EdDSA` / `HMAC-SHA256`) containing `(session_id, account_id, profile_id, device_id, role, generation_counter, exp)`.
   - **Rotating Refresh Token (`TTL configurable, default 30 days`):** Stored hashed in the database and cryptographically bound to the device's `Ed25519` keypair (requiring a device-key signature proof on token refresh so a stolen refresh token cannot be replayed from an un-enrolled machine).Reuse of an already-rotated refresh token triggers automatic revocation of the entire session family.
2. **Signed Media Streaming & File Download URLs (`FR-STM-008`):**
   - Native media players (`Media3`, `AVPlayer`, `libmpv`, `<video>`) that cannot attach custom HTTP `Authorization` headers on every HLS segment request use short-lived signed URLs:
     `/stream/v1/{media_id}/segment_{n}.m4s?sid={session_id}&did={device_id}&exp={unix_ts}&sig={BLAKE3_MAC}`
   - Signed URLs expire in **`≤ 1 hour`** (`NFR-SEC-003`), are scoped strictly to a single `(session_id, device_id, media_id_or_file_id)`, and cannot be used to enumerate other files.
3. **Instant Revocation Propagation (`≤ 2 seconds`):**
   - The host maintains an in-memory atomic revocation cache (`RevokedSessions` & `RevokedDevices` indexed by `session_id`, `device_id`, and `account_id`).
   - When an user or administrator revokes a session, device, storage root grant, or share token, the Primary Hub updates its local revocation table immediately and broadcasts a high-priority signed `SECURITY_REVOCATION` control message over persistent control channels to all online Enrolled Storage Host Nodes and Relays.
   - Within **`≤ 2 seconds`** (`NFR-SEC-003`), any active WebSocket is closed, any active `ffmpeg` transcode job for that session is terminated (`FR-STM-005`), and any subsequent HTTP byte-range or HLS segment fetch using a previously signed URL is rejected with `401/403`.

---

### 6.5 Tamper-Evident Security Audit Logging (`FR-IAM-010`)

1. **Mandatory Audited Event Classes:**
   - `AUTH_*`: Login success/failure, logout, password change, MFA enroll/verify/disable, recovery code usage, rate-limit lockout.
   - `DEVICE_*`: Pairing request, pairing approval/rejection, capability update, key rotation, device pause/revocation.
   - `RBAC_*`: Account creation/deletion, role change, profile PIN lock/unlock, per-root permission grant/revocation.
   - `STORAGE_*`: Storage Root enrollment, `Read-Only`/`Read-Write` mode change, root revocation, root migration, low-space/offline transitions.
   - `FILE_MUTATION_*`: File upload, rename, move, delete, version restore, archive extraction.
   - `SHARE_*`: Internal/external share token creation, access attempt (success/failure/password failure/expired), manual revocation.
2. **Cryptographic Hash Chaining (Tamper Evidence):**
   - Every audit log record `k` stores `(event_id, timestamp_utc, actor_account_id, actor_device_id, source_ip_or_tier, event_type, target_resource, outcome, metadata_json, prev_hash, entry_hash)` where:
     `entry_hash = BLAKE3(prev_hash || canonical_record_bytes)`
   - The Administration Console (`FR-ADM-001`) includes a one-click **"Verify Audit Chain Integrity"** check that validates the unbroken hash chain from Genesis record `0` to the latest entry, alerting immediately if any historical audit row was modified or deleted in SQLite/PostgreSQL.

---

## 7. Detailed Hybrid Connectivity, Self-Hosted Relay, Selective Sync & Secure Sharing Requirements (Subphase 0.1.7)

This section specifies the 4-tier hybrid connectivity orchestrator, privacy-preserving mDNS discovery, WireGuard/Tailscale encrypted overlay integration, self-hosted end-to-end encrypted relay service, selective synchronization state machine and conflict resolver, and expiring/revocable share token enforcement required for Stage 5 and Stage 6 (`FR-NET-001`..`007`, `FR-FIL-007`..`008`, `NFR-PERF-006`, `NFR-REL-003`).

---

### 7.1 Four-Tier Hybrid Connection Orchestrator (`FR-NET-001`..`004`, `FR-NET-007`)

#### 7.1.1 Transport Tier Hierarchy, Probing & Scoring
Every UMH Client and Enrolled Storage Host Node runs a **Connection Orchestrator** that maintains candidate endpoints for each target peer (`Primary Hub` or `Storage Host Node`) and evaluates them in parallel using bounded connection probes (**Happy Eyeballs / parallel tiered health checks** with `1.5s` per-tier timeout budget):

| Priority Tier | Transport Mode | Endpoint Discovery Source | Security & Verification Mechanism | Promotion / Failover Rule |
| :--- | :--- | :--- | :--- | :--- |
| **Tier 1 (Highest)** | **Direct LAN** | mDNS/DNS-SD (`_umh._tcp.local.`) + Hub-advertised RFC 1918 / IPv6 Link-Local / ULA subnet addresses. | Mutual TLS 1.3 (`mTLS`) pinned to peer's enrolled `Ed25519` device certificate (`FR-NET-003`). | Selected whenever verified RTT `< 30 ms` and peer certificate matches expected `DeviceId`. |
| **Tier 2** | **Authenticated Direct Remote** | Administrator-configured or dynamic WAN IP/hostname registered with the Primary Hub. | Mutual TLS 1.3 (`mTLS`) + device certificate pinning (plus optional public CA/ACME cert for Web Browser clients). | Selected when Tier 1 is unreachable and direct TLS 1.3 handshake succeeds within `≤ 1.5 seconds`. |
| **Tier 3** | **Encrypted Overlay** | Local network interface inspection detecting WireGuard (`wg*`, `utun*`) or Tailscale (`100.64.0.0/10` CGNAT / `fd7a:115c:a1e0::/48`) virtual IPs advertised by the peer (`FR-NET-004`). | OS/Overlay WireGuard encryption **PLUS** application-layer UMH TLS 1.3 device-certificate verification (defense in depth). | Preferred over Tier 4 Relay whenever direct LAN/WAN fails or when admin locks host to "Overlay & LAN Only". |
| **Tier 4 (Fallback)** | **Self-Hosted Secure Relay** | One or more self-hosted UMH Relay URLs (`wss://relay.example.com/v1/tunnel` or raw TLS TCP relay port) distributed by the Primary Hub (`FR-NET-005`). | End-to-end inner **TLS 1.3 / Noise_IK (`X25519` + `ChaCha20-Poly1305`)** session terminated between Client and Host Node *inside* the authenticated Relay tunnel. | Used automatically when Tiers 1–3 are blocked by symmetric NAT, CGNAT, or strict enterprise/hotel firewalls. |

#### 7.1.2 Privacy-Preserving mDNS/DNS-SD Advertisement (`FR-NET-002`)
1. When local discovery is enabled (default on trusted home LANs, configurable toggle per network profile), a UMH Host broadcasts an mDNS service record under `_umh._tcp.local.` containing **only**:
   - `v=1` (protocol version)
   - `hid=<16-byte truncated BLAKE3(Installation_Salt || Device_Public_Key)>` (opaque Rotating/Salted Host Discovery Hash)
   - `port=<listening_tls_port>`
   - `role=<hub|node>`
2. **Zero PII Leak Invariant:** mDNS TXT records MUST **never** broadcast human-readable hostnames, user account names, media library titles, or folder paths in cleartext UDP multicast packets. Only clients already enrolled in the same UMH installation possess the `Installation_Salt` and peer public keys required to recognize which `hid` corresponds to their authorized host.

#### 7.1.3 Mid-Session Roaming & Non-Disruptive Tier Promotion/Failover (`FR-NET-007`, `NFR-REL-003`)
- **Fast Failover (`≤ 5 seconds`):** If the active transport socket experiences a TCP reset, TLS EOF, or missed heartbeat (`3 seconds` idle ping + `2 seconds` pong deadline), the Connection Orchestrator switches to the highest-ranked standby tier within **`≤ 5 seconds`** (`NFR-REL-003`).
- **Background Tier Promotion:** When a client is currently connected via **Tier 4 (Relay)** and enters the home Wi-Fi network, the orchestrator detects the host's **Tier 1 (Direct LAN)** availability in the background, validates the mTLS handshake on Tier 1, and seamlessly shifts subsequent HLS segment requests (`FR-STM-002`) and chunked transfer requests (`FR-FIL-004`) to Tier 1 before closing the Tier 4 relay stream.
- **Explicit UI Transparency:** All client applications MUST display a live, non-intrusive **Connection Tier Badge** (`Direct LAN`, `Direct Remote`, `Encrypted Overlay`, `Secure Relay`, or `Offline`) with measured RTT and throughput in the player/transfer diagnostics drawer (`FR-NET-007`).

---

### 7.2 Self-Hosted Encrypted Relay Architecture & Quotas (`FR-NET-005`, `FR-NET-006`, `NFR-PERF-006`)

1. **Zero-Knowledge / Blind Relay Forwarding:**
   - The Self-Hosted Relay (`services/relay`) authenticates connecting Hosts and Clients using short-lived **Relay Admission Tickets** signed by the Primary Hub's `Ed25519` key (`(hub_id, device_id, allowed_target_device_id, max_kbps, exp, sig)`).
   - Once the Relay pairs an incoming Client stream with the target Host Node's persistent outbound control channel, the Client and Host Node perform an **end-to-end cryptographic handshake** directly with each other through the relayed byte pipe.
   - **Security Guarantee:** Even if the Self-Hosted Relay runs on an untrusted cloud VPS, the relay daemon only sees outer encrypted frames and routing tickets; it **cannot decrypt** user media streams, file transfers, API payloads, or credentials.
2. **Relay Abuse Prevention, Quotas & Backpressure (`FR-NET-006`):**
   - Configurable limits enforced per `DeviceId`, per `Account`, and globally on the relay:
     - `max_concurrent_relayed_streams_per_device` (default: `4`)
     - `max_relay_bandwidth_mbps_per_session` (default: `25 Mbps`, automatically signaling the Host Streaming Engine to cap ABR HLS variants below the relay quota per `FR-STM-003`)
     - `max_monthly_or_daily_relay_transfer_gb` (optional soft/hard quota for VPS bandwidth protection)
   - Uses bounded per-tunnel ring buffers (`default: 256 KB` per multiplexed stream) so a slow client cannot exhaust relay RAM (`NFR-RES-002`).

---

### 7.3 On-Demand Caching & Selective Synchronization Engine (`FR-FIL-002`, `FR-FIL-007`)

#### 7.3.1 On-Demand Default & Selective Sync Lifecycle
By default, all files in UMH remain `REMOTE_ON_DEMAND` (`0 bytes` replicated until opened). When a user pins a folder or file for **Selective Sync (`SYNCED_PINNED`)**, the client sync engine tracks a local SQLite sync state journal (`sync_journal.db`) with four deterministic values per file:
- `remote_blake3`: Hash recorded on the Storage Host at last successful sync.
- `base_blake3`: Common ancestor hash when both client and host were last identical.
- `local_blake3`: Current hash of the file on the client's local disk.
- `sync_state`: `IN_SYNC`, `DOWNLOADING_DELTA`, `UPLOADING_LOCAL_EDIT`, `CONFLICT_DETECTED`, or `PAUSED_OFFLINE`.

#### 7.3.2 Deterministic 3-Way Sync & Conflict Resolution Matrix (`FR-FIL-007`)
Upon reconnection or watcher notification, the Selective Sync Engine compares `(base_blake3, local_blake3, remote_blake3)` for every pinned item:

| Case | Condition (`Base` vs `Local` vs `Remote`) | Meaning | Automated / User-Guided Action |
| :--- | :--- | :--- | :--- |
| **1. Unchanged** | `Local == Base` AND `Remote == Base` | Neither side changed | **No-op** (`IN_SYNC`). |
| **2. Remote Updated** | `Local == Base` AND `Remote != Base` | File updated on Storage Host only | **Fast-Forward Download:** Fetch updated file via chunked resumable transfer (`FR-FIL-004`), verify `Remote` BLAKE3, atomically replace local file, set `Base = Local = Remote`. |
| **3. Local Updated** | `Local != Base` AND `Remote == Base` | File edited offline on Client only (on a `Read-Write` root) | **Fast-Forward Upload:** Upload new version to Host via atomic staging (preserving prior version in `.umh-versions` if enabled per `FR-FIL-005`), set `Base = Local = Remote`. (If root is `Read-Only`, local edit is preserved as a separate local copy and remote original is restored). |
| **4. Convergent Edit** | `Local != Base` AND `Remote != Base` AND `Local == Remote` | Both sides made identical change | **Converge:** Update `Base = Local = Remote` without transferring bytes. |
| **5. True Conflict** | `Local != Base` AND `Remote != Base` AND `Local != Remote` | Both sides modified differently while disconnected | **Zero-Data-Loss Conflict Resolution (`FR-FIL-007`):** Never silently overwrite either version. Apply user/policy default (`Safe Default: Keep Both`):<br>• Save local edit as `<filename>.conflict-<device_name>-<YYYYMMDD-HHMMSS>.<ext>` and sync both;<br>• Or let user choose `Prefer Local` / `Prefer Remote` in the Sync Conflicts UI drawer while archiving the losing copy into `.umh-versions`. |
| **6. Delete vs. Edit** | Deleted on one side, modified (`!= Base`) on the other | Asymmetric delete/edit conflict | **Preserve Modified File:** The modified file always wins over a deletion; user is notified in the Sync Activity log. |

---

### 7.4 Expiring, Revocable & Audited Secure Sharing (`FR-FIL-008`, `NFR-SEC-003`, `NFR-SEC-004`)

#### 7.4.1 Share Types & Cryptographic Token Structure
UMH supports two distinct sharing modes, both managed from a unified **Shares Manager** UI:
1. **Internal User / Profile Share:** Grants an existing UMH Account or Profile scoped access (`View/Stream Only`, `Read/Download`, or `Read-Write`) to a specific folder, file, playlist, or collection without exposing the entire parent Storage Root.
2. **Optional External Expiring Share Link (Disabled by default globally until enabled by `SuperAdmin`/`HostAdmin`):**
   - Generates a high-entropy capability URL (`/s/{share_public_id}#<optional_client_key>`) backed by a server-side `ShareRecord`:
     - `share_id`: UUIDv7 / 128-bit random identifier
     - `url_token_hash`: `BLAKE3(256-bit random capability secret)` (the raw token secret is never stored in plaintext in the database)
     - `target_host_id`, `target_root_id`, `target_relative_path` (strictly sub-path contained within the target folder/file)
     - `scope`: `STREAM_VIEW_ONLY` | `READ_DOWNLOAD` | `UPLOAD_DROPBOX_ONLY`
     - `expires_at_utc`: Mandatory expiration timestamp (configurable ceiling, default `7 days`, max `90 days` unless admin-exempted)
     - `max_access_or_download_count`: Optional integer cap (`1..N`, e.g., single-use download link)
     - `password_hash`: Optional `Argon2id` password hash (`NFR-SEC-002`)
     - `rate_limit_tier`: Strict IP/token rate limiting (`≤ 5 failed password attempts/minute` per `NFR-SEC-004`, automatic temporary lockout after 10 failures)

#### 7.4.2 Share Security & Instant Revocation Invariants
- **Strict Sub-Tree Isolation:** A share token scoped to `/Projects/ClientA` MUST never allow accessing `/Projects/ClientB` or parent directory metadata. All relative paths requested under a share token are evaluated relative to `/Projects/ClientA` as a virtual sub-root using the same canonical containment checks as `FR-STR-003`.
- **Upload-Only Dropbox Safety (`UPLOAD_DROPBOX_ONLY`):** Recipients of an upload dropbox link can upload files into the designated sub-folder (subject to maximum file count and byte quota limits configured on the share) but **cannot list, read, overwrite, or download** existing files in that folder, and uploaded files are never marked executable.
- **Instant Revocation & Audit (`≤ 2 seconds`):** Clicking **Revoke Share** immediately invalidates `share_id` across the Hub, Host Node, and Relay revocation caches (`Section 6.4`), terminates any in-progress download or stream using that share token within `≤ 2 seconds`, and appends a `SHARE_REVOKED` entry to the tamper-evident audit log (`Section 6.5`).

---

## 8. Detailed Security, Privacy, AI Foundation & Component Licensing Requirements (Subphase 0.1.8)

This section establishes the formal STRIDE threat model requirements baseline, privacy and data sovereignty policies, local-first AI and external consent boundaries, sandboxed plugin and federation trust constraints, and per-component open-source licensing compliance rules (`FR-ADV-001`..`004`, `NFR-SEC-001`..`005`, `NFR-QA-002`, `AMB-05`).

---

### 8.1 STRIDE Threat Modeling Baseline Requirements

The UMH system architecture, APIs, storage engine, and network transports MUST implement explicit, testable defenses against all six categories of the **STRIDE** threat model:

| STRIDE Threat Category | Specific Attack Vector / Risk in UMH | Mandatory Architectural Mitigation | Automated Test & Verification Method |
| :--- | :--- | :--- | :--- |
| **S — Spoofing Identity** | Malicious device masquerading as an authorized client or storage host; spoofed mDNS peer announcements on local LAN. | Mutual TLS 1.3 (`mTLS`) with device certificate pinning (`FR-NET-003`); long-term asymmetric `Ed25519` keypair per device (`FR-IAM-005`); cryptographic QR/short-code challenge-response pairing (`FR-IAM-006`); salted discovery hashes (`FR-NET-002`). | Automated mTLS client spoofing test; forged device certificate rejection test suite. |
| **T — Tampering with Data** | In-transit modification of media streams/file chunks; malicious tampering with historical audit logs or database state; corrupted file chunk uploads. | End-to-end AEAD encryption (ChaCha20-Poly1305 / AES-256-GCM); per-chunk and whole-file BLAKE3 integrity verification (`FR-FIL-004`); cryptographic BLAKE3 hash-chaining of security audit logs (`FR-IAM-010`); atomic staging writes (`.umh-staging`). | Fuzzed chunk hash injection test; bit-flip transfer abort test; broken audit chain detection test. |
| **R — Repudiation** | An actor denies uploading, modifying, deleting, sharing, or revoking a file, user, or device. | Non-repudiable audit log containing `(actor_account_id, actor_device_id, source_tier, timestamp_utc, BLAKE3_hash)` chained immutably (`FR-IAM-010`); device-bound cryptographic token signatures on sensitive actions. | Audit coverage assertions verifying every mutating API produces an unbroken chain record. |
| **I — Information Disclosure** | Directory traversal/symlink escape exposing host system files; cleartext credential leakage; private media/metadata leaked via mDNS or unauthenticated probes. | Canonical path containment algorithm (`FR-STR-003`); `openat2 RESOLVE_BENEATH` and symlink/junction rejection (`FR-STR-004`); AEAD encryption at rest for remote storage credentials (`FR-STR-010`); zero-PII salted mDNS discovery (`FR-NET-002`); short-lived signed URLs (`FR-STM-008`). | Adversarial path traversal fuzzing (`100%` pass per `NFR-SEC-001`); Wireshark/pcap packet inspection verifying zero unencrypted PII. |
| **D — Denial of Service** | Resource exhaustion via runaway transcoding jobs; unbounded in-memory queues; zip-bomb decompressive explosion; auth endpoint brute force; disk saturation. | Bounded queues with explicit backpressure (`NFR-RES-002`); process concurrency/CPU limits for `ffmpeg` (`NFR-RES-003`); zip-bomb expansion ratio and absolute byte guards (`FR-FIL-003`); IP/device rate limiters with bounded memory (`NFR-SEC-004`); ephemeral transcode disk quotas with auto-purge (`NFR-RES-004`). | Load testing under concurrency ceiling; zip-bomb rejection test; rate-limiter lockout stress test. |
| **E — Elevation of Privilege** | Standard user or guest accessing unauthorized storage roots; client bypassing profile restrictions; remote attacker escaping file sandbox into host shell. | Two-tier RBAC + Physical Root Ceiling (`FR-IAM-008`); profile PIN enforcement (`FR-IAM-002`); shell-free child process management (argument-escaped vectors only, zero shell string execution per `FR-STM-005`); non-executable upload permissions (`FR-FIL-008`). | Privilege escalation matrix test across all 5 roles; command-injection fuzzing on file operations and FFmpeg runners. |

---

### 8.2 Privacy, Data Protection & Sovereignty Invariants (`NFR-SEC-005`)

1. **Zero Mandatory External Phone-Home:**
   - Universal Media Hub MUST remain 100% operable on a fully air-gapped local area network without internet access.
   - The platform MUST NEVER transmit usage telemetry, crash reports, filenames, media titles, IP addresses, or user identifiers to the developers, cloud vendors, or any third party.
   - Per `NFR-SEC-005`, an unconfigured default installation with external metadata and external AI turned off MUST make **zero outbound internet connections** (verified via automated packet capture assertions in integration test suites).
2. **Media Metadata Privacy & EXIF Scrubbing:**
   - When generating external expiring share links (`FR-FIL-008`) for photos or personal videos, the user MUST be provided with a default-checked option: **"Scrub Sensitive Geolocation & Camera Identifiers (GPS EXIF / Device Serial Numbers)"** before the media is served to external recipients.
   - System error logs and diagnostic exports MUST automatically mask sensitive strings (passwords, tokens, secret keys, session IDs) matching credential regex patterns before writing to disk.
3. **Storage of Credentials at Rest:**
   - All network storage credentials (SMB passwords, S3 secret access keys, WebDAV basic auth tokens) and external API keys MUST be encrypted at rest using **AEAD (ChaCha20-Poly1305 or AES-256-GCM)** with a master key derived from the host's platform keystore (`FR-CLI-006`) or an administrator-supplied master keyfile.

---

### 8.3 Optional Local-First AI Foundation & Explicit Consent Gates (`FR-ADV-001`, `FR-ADV-002`)

1. **Disabled-by-Default Policy:**
   - All AI capabilities MUST be strictly **disabled by default**. Installation or startup of UMH MUST NEVER initiate model downloads, local inference workers, or remote AI requests without deliberate administrator activation.
2. **Local-First Provider Abstraction (`FR-ADV-001`):**
   - The AI architecture MUST expose a pluggable, isolated engine interface (`AiInferenceEngine`) supporting modular backends (e.g., local ONNX Runtime, Candle, GGML/whisper.cpp, or local headless sidecars).
   - Local AI models MUST execute with strict resource governance:
     - Worker processes MUST run at idle/low OS scheduling priority.
     - Total RAM and VRAM consumption MUST be constrained by configurable administrator caps (default **`≤ 1.5 GB RAM`** to honor the 16 GB developer host constraint `NFR-RES-001`).
     - Local model weights MUST be stored in a dedicated subfolder within UMH application data and verified via SHA-256 checksums prior to loading.
3. **Mandatory Explicit Consent Gate for External AI Services (`FR-ADV-001`):**
   - If an administrator chooses to configure an optional external AI service (e.g., cloud LLM for advanced metadata enrichment or cloud speech-to-text):
     - The UI MUST display an explicit, unskippable **Privacy Consent Gate Dialog** detailing the exact data elements to be transmitted (e.g., audio chunk, video frame, filename, text query), the destination endpoint, and data retention policies.
     - Activation requires entering the administrator password/PIN.
     - An immutable `CONSENT_GRANTED_EXTERNAL_AI` entry MUST be recorded in the security audit log (`FR-IAM-010`).
     - Consent MAY be revoked at any time with a single click, instantly terminating active cloud AI requests and purging cached external tokens.
   - **No Training on User Data Invariant:** UMH integrations with external AI providers MUST enforce zero-data-retention and zero-model-training API agreements.
4. **Permitted AI Feature Scope (`FR-ADV-002`):**
   - When enabled, AI features are limited to assistive indexing tasks:
     - **Natural-Language Search:** Semantic embeddings for photo descriptions, scene tags, and file content.
     - **Automated Categorization:** Local object/face clustering for personal photo albums (stored 100% locally on the host).
     - **Scene & Intro Detection:** Black-frame, audio silence, and recurring intro credit fingerprinting.
     - **Local Speech-to-Text Subtitles:** Automatic generation of `.vtt` subtitles using local quantized whisper models.
     - **Local Recommendations:** Collaborative filtering or content-based recommendations computed entirely from the local SQLite watch history without external profiling.

---

### 8.4 Sandboxed Plugin System & Federation Trust Boundaries (`FR-ADV-003`, `FR-ADV-004`)

1. **Permission-Sandboxed Plugin Architecture (`FR-ADV-003`):**
   - Third-party plugins (metadata scrapers, custom transcoding wrappers, notification dispatchers) MUST execute in an isolated environment (such as a WebAssembly sandbox or an isolated unprivileged child process communicating via structured JSON IPC).
   - Plugins MUST declare a static **Permission Manifest** defining requested capabilities:
     - `storage:read_only:<root_id>`
     - `media:metadata_read`
     - `network:outbound:<domain_pattern>` (denied by default; requires explicit admin approval)
   - Plugins MUST NOT have access to raw host credentials, master encryption keys, other plugins' data, or arbitrary host filesystem paths outside their sandboxed scratch directory.
2. **Multi-Hub Federation Trust Boundaries (`FR-ADV-004`):**
   - When two independent UMH Primary Hubs establish federation:
     - Federation peering MUST require mutual administrator approval via cryptographic public key exchange.
     - Peering is strictly **read-only**: a remote federated hub can discover and stream explicitly shared media libraries, but can NEVER write, mutate, delete, or reconfigure storage roots or accounts on the peer hub.
     - Either administrator MUST be able to sever the federation link unilaterally, instantly revoking remote access tokens within `≤ 2 seconds`.

---

### 8.5 Per-Component Open-Source Licensing & Compliance Baseline (`AMB-05`, `NFR-QA-002`, `NFR-QA-003`)

1. **First-Party Code Licensing:**
   - All first-party Universal Media Hub source code authored in this project—including the Rust backend crates (`crates/*`), services (`services/*`), SvelteKit web client (`apps/web/*`), Flutter client applications (`apps/mobile/*`, `apps/desktop/*`, `apps/tv/*`), and shared contracts (`packages/*`)—MUST be released under a permissive dual-license:
     **Apache License, Version 2.0 OR MIT License** (`Apache-2.0 OR MIT`).
   - Every first-party source file MUST contain standard SPDX license identifier headers (`SPDX-License-Identifier: Apache-2.0 OR MIT`).
2. **Multimedia Binaries & Copyleft Isolation Strategy (`AMB-05`):**
   - **FFmpeg & libav* Libraries:**
     - `ffmpeg` and `ffprobe` MUST be executed strictly as **independent external child processes** (`FR-STM-005`) communicating over standard process pipes (`stdin`/`stdout`/`stderr`), avoiding static linkage into the main UMH host binary.
     - This process boundary preserves clean compliance with the **GNU Lesser General Public License (LGPL v2.1+)** or **GNU General Public License (GPL v2/v3)** depending on whether GPL-licensed codec filters (such as `libx264` or `libx265`) are compiled into the FFmpeg binary.
     - Distribution packages bundling FFmpeg binaries MUST include full license text, build configuration scripts, and source download links in compliance with LGPL/GPL distribution obligations.
   - **Desktop Playback Engine (libmpv / media_kit):**
     - When using `libmpv` on desktop platforms, it MUST be dynamically linked across the stable C ABI boundary (`mpv.dll` / `libmpv.so` / `libmpv.dylib`) or isolated as a dedicated rendering process, strictly adhering to LGPL v2.1+ dynamic linking requirements.
3. **Automated CI License Governance & Dependency Screening (`NFR-QA-002`):**
   - Every build in CI MUST execute automated license scanners:
     - **Rust:** `cargo-deny check licenses` enforcing an approved permissive whitelist (`MIT`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `CC0-1.0`, `Zlib`, `Unlicense`). Any dependency introducing `AGPL`, `GPL`, or unapproved copyleft into first-party Rust crates MUST fail the build immediately.
     - **Web & Clients:** `license-checker` (npm) and `flutter pub` dependency audit validating all transitive client libraries.
   - Every release artifact MUST generate a machine-readable **Software Bill of Materials (SBOM)** in CycloneDX and SPDX formats (`NFR-QA-003`), accompanied by an aggregated `NOTICES.txt` third-party attribution document.





