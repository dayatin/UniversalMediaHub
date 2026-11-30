# Universal Media Hub (UMH) — Product Scope & Vision
**Document ID:** `UMH-DOC-0.1.1`  
**Stage / Phase / Subphase:** Stage 0 → Phase 0.1 → Subphase 0.1.1  
**Status:** `COMPLETED` (Approved 2026-11-29)  
**Owner:** Principal Architect & Requirements/Product Analyst  
**Last Updated:** 2026-11-29  

---

## 1. Executive Summary & Product Vision

**Universal Media Hub (UMH)** is a self-hosted, cross-platform personal media streaming and universal remote file-access platform. It empowers individuals, households, and self-hosting communities to enroll their own devices (desktops, laptops, servers, and mobile devices subject to OS constraints) as storage hosts, visually select and authorize drives or folders via **Storage Studio**, and seamlessly browse, stream, preview, transfer, and selectively synchronize content across all their client devices—including mobile, desktop, web, and Android TV.

Unlike traditional single-server media centers that require dedicated NAS hardware, manual config files, or vendor cloud accounts, or cloud storage platforms that enforce central cloud sync and third-party custody, UMH combines **Netflix-grade adaptive media playback** with a **distributed, zero-trust, host-authorized universal file system** under complete user sovereignty.

### 1.1 Confirmed Baseline Decisions
| Domain | Confirmed Baseline Decision |
| :--- | :--- |
| **Storage Hosts** | All supported devices (Windows, Linux, macOS, Android, iOS) can enroll as storage hosts, strictly respecting OS filesystem, background execution, and battery/permission constraints. |
| **Connectivity** | Hybrid priority model: `1. Direct LAN` → `2. Authenticated Direct Remote` → `3. Encrypted Overlay (WireGuard-compatible / Tailscale)` → `4. Self-Hosted Secure Relay Fallback`. No mandatory port forwarding or public storage exposure. |
| **Accounts & Identity** | 100% self-hosted accounts, device cryptographic identity, QR/short-code pairing, and RBAC. Zero mandatory vendor or cloud accounts. |
| **Television Target** | Android TV (10-foot UI with full D-pad navigation and AndroidX Media3 playback). |
| **Artificial Intelligence** | Optional, disabled or local-first by default. External AI providers require explicit, revocable, opt-in user consent with clear privacy boundaries. |
| **Synchronization** | On-demand remote access and streaming by default; optional user-configured selective synchronization and local caching. |
| **Licensing** | Modular open-source licensing: compatible OSS licenses selected per component, with strict tracking of FFmpeg/codec and third-party obligations. |
| **Developer Environment** | Windows 11 host (16 GB RAM, no discrete GPU assumed, Podman preferred with ≤30 GB container budget). |

---

## 2. Strategic Product Objectives

| Objective ID | Objective Title | Description | Success Metric / Target |
| :--- | :--- | :--- | :--- |
| **OBJ-01** | **Sovereign Multi-Host Storage** | Enable any authorized device to safely expose selected folders/drives without full-disk exposure or mandatory central cloud replication. | 100% of file/media operations strictly constrained to explicitly authorized roots with zero path-traversal or symlink escape vectors. |
| **OBJ-02** | **Adaptive Zero-Friction Playback** | Deliver responsive media playback across mobile, desktop, web, and Android TV using intelligent pipeline selection (`Direct Play` → `Remux` → `Audio Transcode` → `Full Transcode`). | Automatic hardware acceleration detection (QSV, NVENC, AMF, VA-API, VideoToolbox) with 100% reliable CPU fallback; accurate cross-device resume and subtitle/audio track switching. |
| **OBJ-03** | **Resilient Hybrid Connectivity** | Connect clients and storage hosts across LAN and WAN without requiring router port-forwarding expertise. | Seamless automatic failover across LAN, direct remote, encrypted overlay, and self-hosted relay with end-to-end authenticated encryption. |
| **OBJ-04** | **Unified File & Media Experience** | Bridge the gap between structured media libraries (Movies, Series, Music, Photos) and arbitrary file management (previews, resumable transfers, archives, selective sync, expiring shares). | Users can both watch a 4K movie on Android TV and download/preview a multi-gigabyte archive or document from the same enrolled host ecosystem. |
| **OBJ-05** | **Resource-Conscious Engineering** | Operate reliably on consumer hardware (including a 16 GB RAM Windows 11 machine without a discrete GPU). | Bounded queues for indexing and transcoding, configurable concurrency limits, incremental scanning, and zero runaway memory/CPU exhaustion. |

---

## 3. Target User Personas

### 3.1 Persona 1: Alex — The Sovereign Self-Hoster & Household Admin
- **Profile:** Technically capable power user running a Windows 11 desktop/workstation, a Linux mini-PC, and an external USB RAID enclosure.
- **Goals:** Wants a single platform to serve family movies/series to the living room Android TV, stream FLAC music to a phone while commuting, and access work documents/project archives stored on the desktop without paying for cloud storage or exposing SMB shares to the public internet.
- **Pain Points:** Traditional media servers don't handle arbitrary files/folders well and assume a single static server; cloud sync tools duplicate data across every machine and lack Netflix-like streaming.
- **UMH Role:** `Administrator` / `Storage Host Owner`. Manages user accounts, approves device enrollments via QR code, configures Storage Studio roots and read/write permissions, and monitors host health/audit logs.

### 3.2 Persona 2: Maya — The Multi-Device Creator & Mobile Host
- **Profile:** Photographer and videographer using a macOS laptop, an Android phone, and a Windows desktop with external SSDs.
- **Goals:** Wants to visually pick project folders on her laptop and external drives via Storage Studio, browse raw photos/videos from her tablet, transfer large video cuts with resumable uploads/downloads, and generate temporary expiring share links for clients. Occasionally shares a specific media folder directly from her Android phone while on the same LAN.
- **Pain Points:** Hot-plugging external drives breaks rigid server paths; mobile OS restrictions terminate background servers unexpectedly without clear UI status; browser uploads fail on multi-GB files.
- **UMH Role:** `Power User` / `Multi-Host Operator`. Relies on removable drive hot-plug/offline detection, resumable transfers, duplicate detection, and clear remote vs. cached vs. synced indicators.

### 3.3 Persona 3: Sam — The Living-Room & Family Viewer
- **Profile:** Household member using an Android TV in the living room and an iOS phone while traveling.
- **Goals:** Turn on the TV, pick a personal profile, resume the exact episode watched halfway on the phone earlier, switch audio/subtitle languages effortlessly with a TV remote, and view family photo albums.
- **Pain Points:** Complex IP/port entry on TV remotes; playback stuttering when bandwidth drops; confusing UI when a host desktop goes to sleep.
- **UMH Role:** `Standard User / Household Profile`. Uses QR-code TV pairing, 10-foot D-pad interface, profile-isolated watch history, and clear host online/offline indicators.

### 3.4 Persona 4: Jordan — The Privacy-First Remote Collaborator / Guest
- **Profile:** Extended family member or trusted collaborator invited to access specific media collections or shared file folders remotely.
- **Goals:** Stream an authorized collection or download a shared project archive over WAN without installing complex VPN configurations if a relay or overlay is already provisioned.
- **Pain Points:** Broken links, opaque permission errors, or slow/unresumable downloads over unstable networks.
- **UMH Role:** `Restricted User` or `External Share Recipient`. Accesses strictly scoped roots or expiring/revocable share tokens with enforced rate limits and audit trails.

---

## 4. Primary Use Cases

### UC-01: Host Enrollment, Drive Discovery & Storage Studio Configuration
- **Actors:** Administrator / Host Owner (Alex, Maya)
- **Preconditions:** UMH Host service/app is running on a supported device; user is authenticated as Administrator or authorized Host Owner.
- **Trigger:** User opens **Storage Studio** on Web, Desktop, or Mobile to expose local or attached storage.
- **Primary Flow:**
  1. UMH discovers mounted local drives, partitions, removable USB media, and configured network adapters (SMB/NFS/WebDAV/S3-compatible).
  2. User navigates a visual folder tree and multi-selects specific directories to authorize as **Storage Roots**.
  3. For each root, the user assigns a Storage Profile (`Media Library`, `General Files`, `Mixed`, `Backup/Sync`), access mode (`Read-Only` or `Read-Write`), exclusion rules (e.g., `.git`, system folders, temp files), and indexing/watcher policies.
  4. UMH validates path canonicalization, rejects unauthorized system roots, persists the root security boundary, and starts a bounded, incremental background index scan.
- **Postconditions:** Authorized roots are online, monitored for health/capacity/hot-plug events, and indexed for authorized users.

### UC-02: Zero-Trust Device Pairing & RBAC Authorization
- **Actors:** Administrator (Alex), New Client Device / Android TV (Sam)
- **Preconditions:** Coordinator/Host identity service is initialized.
- **Trigger:** User launches UMH on a new Android TV, mobile phone, or desktop client.
- **Primary Flow:**
  1. New device generates an asymmetric cryptographic device keypair and displays a time-limited QR code and alphanumeric pairing code (or discovers local hosts via mDNS/DNS-SD).
  2. Administrator scans the QR code or enters the short code from an already-authenticated session and reviews the device's declared capabilities and fingerprint.
  3. Administrator approves the device, assigns it to a user account/profile and RBAC role, and scopes its permitted storage hosts/roots.
  4. Host issues short-lived session credentials bound to the device's cryptographic identity and logs the enrollment in the append-only security audit log.
- **Postconditions:** Client device can establish authenticated TLS 1.3 connections to authorized hosts and synchronize profile state.

### UC-03: Unified Media Library Discovery, Organization & Metadata Enrichment
- **Actors:** Standard User / Admin (Alex, Sam)
- **Preconditions:** At least one Storage Root with media files is indexed.
- **Trigger:** Incremental scanner or filesystem watcher detects new or modified media files.
- **Primary Flow:**
  1. Media identification engine probes container, video/audio codecs, resolution, bitrate, duration, embedded subtitles, chapters, and tags.
  2. Library service classifies content into Movies, Series/Seasons/Episodes, Personal Videos, Music (Artists/Albums/Tracks), or Photos, aggregating items across multiple storage hosts without duplicating files.
  3. Metadata pipeline extracts embedded artwork/thumbnails and optionally queries external metadata providers (only if enabled) or applies user manual overrides.
  4. Users search via SQLite FTS5, filter by genre/year/resolution/host availability, and browse collections across all clients.
- **Postconditions:** Media library displays rich metadata, artwork, availability state (Host Online vs. Offline/Removable Unplugged), and duplicate reports.

### UC-04: Adaptive Media Streaming & Cross-Device Resume (Desktop, Mobile, Web, Android TV)
- **Actors:** Viewer (Sam, Alex)
- **Preconditions:** User selects an available media item on any client (e.g., Android TV via Media3, Web via HLS, Desktop via native engine, iOS via AVPlayer).
- **Trigger:** User presses **Play** or **Resume**.
- **Primary Flow:**
  1. Client sends its playback capability profile (supported containers, video/audio codecs, HDR/SDR, max resolution, current network tier) to the hosting device.
  2. Streaming engine negotiates the optimal pipeline:
     - **Direct Play** if container and codecs are natively supported.
     - **Direct Stream / Remux** if codecs are compatible but container must be repackaged (e.g., MKV to fMP4/HLS).
     - **Audio Transcode** if video is compatible but audio requires downmixing/conversion.
     - **Full Adaptive Transcode (HLS)** using detected GPU acceleration (QSV/NVENC/AMF/VA-API/VideoToolbox) or bounded CPU fallback when bandwidth or codec constraints require it.
  3. Host issues short-lived signed streaming URLs; client buffers segments, supports byte-range seeking, and allows instant audio/subtitle track switching (including WebVTT/SRT/ASS conversion).
  4. Client periodically reports playback progress; watch history and resume markers sync across devices per user profile.
- **Postconditions:** Media plays smoothly within host resource limits; playback position is saved for instant cross-device resume.

### UC-05: Universal File Browser, Rich Previews & Resumable Transfers
- **Actors:** Power User / Standard User (Maya, Alex)
- **Preconditions:** User has `Read-Only` or `Read-Write` permission on an authorized Storage Root.
- **Trigger:** User opens the **File Explorer** view on Web, Desktop, or Mobile.
- **Primary Flow:**
  1. User browses directories across enrolled hosts, seeing explicit state badges (`Remote`, `Cached`, `Synchronized`, `Host Offline`) and file metadata.
  2. User previews images (via fast thumbnailing/libvips where suitable), documents (PDF/text/markdown/code), audio, video, and archive contents (ZIP/TAR inspection without full extraction).
  3. User initiates an upload or download of a large file or folder.
  4. Transfer engine performs chunked, checksum-verified, resumable transfers with real-time progress, pause/cancel controls, and automatic retry across network interruptions.
  5. For `Read-Write` roots, user performs safe file operations (rename, move, copy, delete with trash/confirmation safeguards) that strictly verify root containment and reject symlink escapes.
- **Postconditions:** File transfers and mutations complete atomically with integrity verification and audit logging.

### UC-06: Hybrid Connectivity Routing & Graceful Failover (LAN → Direct Remote → Overlay → Relay)
- **Actors:** Mobile/Laptop Client (Maya, Sam) moving between home Wi-Fi and cellular/remote networks.
- **Preconditions:** Client and Host are enrolled in the same UMH trust domain.
- **Trigger:** Client initiates a connection or experiences a network transition (e.g., leaving home Wi-Fi for 5G).
- **Primary Flow:**
  1. Connection Orchestrator probes available transport paths in priority order:
     - **Tier 1 (Direct LAN):** mDNS/DNS-SD discovery + direct mutual-TLS / authenticated TLS 1.3 over local subnet.
     - **Tier 2 (Authenticated Direct Remote):** Direct WAN endpoint if reachable.
     - **Tier 3 (Encrypted Overlay):** WireGuard-compatible tunnel or optional Tailscale integration.
     - **Tier 4 (Self-Hosted Secure Relay):** Encrypted multiplexed stream through an authorized UMH Relay service with quota and rate enforcement.
  2. When a network transition occurs during browsing, file transfer, or streaming, the orchestrator renegotiates the highest-priority reachable path, resumes chunked transfers or HLS segment fetching from the last verified offset, and surfaces current connection tier/latency in the UI.
- **Postconditions:** User session continues without manual reconfiguration or unencrypted fallback.

### UC-07: On-Demand Caching, Selective Sync & Expiring Secure Sharing
- **Actors:** Power User (Maya), External Recipient (Jordan)
- **Preconditions:** User has authorized access to a file or folder.
- **Trigger:** User marks a folder for **Selective Sync** for offline travel, or creates an **Expiring Share Link**.
- **Primary Flow:**
  1. **Selective Sync:** Client downloads selected files into local managed storage, tracks content hashes/modification versions, makes them available offline, and detects/resolves conflicts (`Keep Both`, `Prefer Local`, `Prefer Remote`) when reconnected.
  2. **Secure Sharing:** User generates a cryptographically signed share token scoped to a specific file/folder with configurable constraints (expiration timestamp, max downloads, optional password, read-only vs. upload dropbox, internal user vs. external link).
  3. Owner or Admin can revoke the share token at any time with immediate effect; every access attempt is recorded in the audit log.
- **Postconditions:** Offline files remain synchronized and verifiable; shared links enforce strict time/count/scope limits.

### UC-08: Mobile Host Enrollment Under OS Constraints
- **Actors:** Mobile User (Maya)
- **Preconditions:** UMH app installed on Android or iOS.
- **Trigger:** User enables "Share Folder from This Device" on a mobile device.
- **Primary Flow:**
  1. App uses OS-sanctioned storage APIs (Android Storage Access Framework / scoped permissions; iOS Document Picker / security-scoped bookmarks) to authorize specific folders.
  2. App clearly informs the user of mobile OS lifecycle realities (e.g., foreground service notification on Android, background suspension limits on iOS, battery/Wi-Fi-only policies).
  3. While active, the mobile host advertises its online status and serves authorized files/media; when suspended by the OS or disconnected from Wi-Fi, remote clients immediately see the host transition to `Sleeping / Mobile Backgrounded` rather than hanging indefinitely.
- **Postconditions:** Mobile hosting works reliably within genuine OS boundaries without false promises of 24/7 background daemon execution.

---

## 5. Explicit In-Scope vs. Out-of-Scope Boundaries

| Capability Area | In-Scope (Production Platform) | Out-of-Scope / Separately Scoped |
| :--- | :--- | :--- |
| **Core Hosting & Accounts** | Self-hosted coordinator/host service (Rust/Tokio/Axum/SQLx), SQLite (default) + optional PostgreSQL, self-hosted accounts, RBAC, MFA, QR pairing, audit logs. | Mandatory vendor cloud accounts, multi-tenant public SaaS billing/subscriptions. |
| **Storage & Files** | Local drives, removable media, SMB/NFS/WebDAV/S3-compatible adapters, Storage Studio visual picker, incremental indexing, watchers, resumable upload/download, previews, archives, duplicate detection, selective sync, expiring shares. | Block-level disk cloning, kernel-mode custom filesystems, raw database cluster replication. |
| **Media & Streaming** | Movies, Series, Personal Videos, Music, Photos; Direct Play, Remux, Audio/Video Transcode (HLS, evaluated DASH); GPU detection + CPU fallback; subtitles, multi-audio, chapters, watch history/resume. | DRM-protected commercial streaming services (Widevine/FairPlay licensing servers), live TV tuner hardware capture, live camera/screen broadcasting (scoped separately from core VOD/file platform). |
| **Networking** | Direct LAN (mDNS), Direct Remote, WireGuard-compatible overlay / optional Tailscale, self-hosted encrypted Relay fallback. | Unauthenticated public FTP/HTTP directory listing, mandatory UPnP router reconfiguration without user consent. |
| **Clients** | Flutter (Android, iOS, Windows, Linux, macOS), SvelteKit (Web/Admin), Android TV (10-foot D-pad UI). | Legacy smart TV proprietary OSes (Tizen/webOS native apps), gaming consoles, Apple Watch/WearOS. |
| **AI & Advanced** | Optional, disabled-by-default local-first AI (search, categorization, scenes, subtitles, recommendations), sandboxed plugins, opt-in federation. | Mandatory cloud LLM calls, unconsented telemetry or background training on user media. |

---

## 6. Material Ambiguities & Proposed Sensible Defaults

To ensure zero architectural drift before Subphase 0.1.2 (Functional Requirements), the following ambiguities in the baseline specification have been identified and resolved with sensible defaults for your review:

| ID | Ambiguity / Architectural Question | Proposed Sensible Default | Impact if Approved |
| :--- | :--- | :--- | :--- |
| **AMB-01** | **Multi-Host Topologies (Primary Coordinator vs. Peer Hosts):** When a user enrolls multiple devices as storage hosts (e.g., Desktop + Laptop + Mobile), how do they coordinate identity and catalog discovery? | **Primary Host (Hub) + Enrolled Storage Nodes Topology:** Any desktop/server host can act as the **Primary Hub** (hosting the authoritative identity/RBAC database, unified search catalog, and optional relay coordinator) while also serving its own storage. Additional devices enroll into that Hub as **Storage Hosts + Clients**, syncing their authorized root indexes to the Hub while streaming media/files *directly* peer-to-peer (or via relay) to requesting clients. | Simplifies self-hosted account management (one place to log in and pair devices) while preserving true distributed multi-device storage and direct P2P/LAN streaming. |
| **AMB-02** | **Android TV Client Stack:** Should Android TV be built via the shared Flutter codebase with custom D-pad focus + platform views for Media3, or as a dedicated native Kotlin/Jetpack Compose for TV module sharing Rust/API contracts? | **Evaluate in Phase 0.2 (Feasibility), with Requirement Neutrality in 0.1:** In Phase 0.1, define Android TV requirements around 10-foot D-pad UX and native **AndroidX Media3** playback compliance. In Phase 0.2.2/0.2.4, benchmark Flutter TV + Media3 MethodChannel/PlatformView vs. Native Kotlin/Media3 shell so the choice is evidence-backed. | Prevents premature lock-in while guaranteeing native Media3 playback and 100% D-pad accessibility on Android TV. |
| **AMB-03** | **File Versioning Scope:** Core capability #4 mentions "optional versioning and selective sync." What versioning strategy fits personal/household storage without bloating disks? | **Opt-In Per-Root Trash & Lightweight File Versioning:** Disabled by default for huge media libraries (Movies/TV); configurable per `Read-Write` document/project root with a bounded retention policy (e.g., keep last *N* versions or *X* days, max % of root quota, stored in a hidden `.umh-versions` metadata folder). | Protects user documents during selective sync and remote edits without accidentally doubling the disk usage of 50 GB 4K movie files. |
| **AMB-04** | **iOS Hosting Boundaries:** iOS strictly restricts background execution and raw filesystem access. How should iOS "storage host" enrollment be scoped? | **Foreground / On-Demand Sandbox & Security-Scoped Bookmark Hosting on iOS:** iOS devices can enroll as full clients and *foreground/active-session* storage hosts for explicitly picked folders/media while the app is open and active on LAN/overlay, with explicit UI signaling when iOS suspends the app. | Honors the global contract ("Never assume unrestricted mobile hosting; document limitations and alternatives") while still letting iOS users share files/media when active. |
| **AMB-05** | **License Strategy per Component:** "Individually select compatible open-source licenses for components." | **Permissive Core (Apache-2.0 / MIT dual-license) with Strict Process Isolation for LGPL/GPL Media Binaries (FFmpeg/libmpv):** Keep all first-party UMH Rust crates, SvelteKit web app, and Flutter client packages under **Apache-2.0 OR MIT**, invoke `ffmpeg`/`ffprobe` as isolated external child processes (preserving LGPL/GPL compliance), and verify every dependency via `cargo-deny` / license scanners in Stage 0.2.9 and 10.4. | Maximizes commercial and open-source compatibility while cleanly isolating multimedia codec/library copyleft obligations. |
