# Universal Media Hub (UMH) — Architectural Decision Records (ADRs) Master Index
**Document ID:** `UMH-DOC-0.3.9`  
**Stage / Phase / Subphase:** Stage 0 (Discovery and Foundation) → Phase 0.3 (System Architecture & Design) → **Subphase 0.3.9**  
**Status:** `COMPLETED` (Approved 2026-11-29)  
**Lead Authors:** Principal Architect, Rust Backend Lead, Security Engineer, Media Lead & Frontend Lead  
**Effective Date:** 2026-11-29  

---

## 1. Executive Summary & ADR Governance

This document establishes the **Architectural Decision Records (ADR) Master Index** for the Universal Media Hub (UMH) platform. It codifies the 15 foundational engineering decisions that govern the entire system architecture, software topography, data persistence, streaming pipelines, security models, networking, client suite, and extension boundaries.

### 1.1 Decision Invariants & Guiding Architectural Principles
1. **Zero-Cloud Operational Independence:** Every core capability operates completely self-hosted with zero mandatory external internet dependencies or third-party cloud accounts.
2. **Absolute Host Containment & Security:** Physical host security is paramount; directory traversal, symlink escapes, and unauthenticated network egress are prevented by structural invariants.
3. **Hardware Budget Strictness:** Tailored for a single standard desktop host (16 GB RAM, CPU-only fallback, Podman $\le 30\text{ GB}$ storage), host idle memory MUST remain $\le 80\text{ MB}$ RSS and active $\le 250\text{ MB}$ RSS (`NFR-RES-001`).
4. **Copyleft & Open-Source License Safety (`AMB-05`):** Permissive dual-licensing (`Apache-2.0 OR MIT`) for first-party crates/apps, with strict process boundary isolation for copyleft multimedia dependencies (FFmpeg / libmpv).
5. **Universal Accessibility & Ergonomics:** Unified user experience across Web, Mobile, Desktop, and 10-foot Android TV with 100% 5-way D-pad remote compliance (`AMB-02`, `NFR-ACC-002`).

---

## 2. ADR Master Summary Table

| ADR ID | Decision Title | Status | Scope / Domain | Key Choice | Requirement Traceability |
| :--- | :--- | :--- | :--- | :--- | :--- |
| [**`ADR-001`**](#adr-001-rust-modular-monolith-architecture) | Rust Modular Monolith Topology | `ACCEPTED` | Backend Architecture | 14 domain crates + 2 deployable service binaries | `FR-HOST-001..006`, `NFR-RES-001` |
| [**`ADR-002`**](#adr-002-dual-pool-sqlite-wal-concurrency-model) | Dual-Pool SQLite WAL Concurrency Model | `ACCEPTED` | Database & Storage | Separate `ReadPool` (16) & `WritePool` (1) with WAL mode | `FR-HOST-002`, `NFR-PERF-001`, `NFR-REL-001` |
| [**`ADR-003`**](#adr-003-sveltekit-2-spa-with-axum-rust-embed) | SvelteKit 2 SPA with Axum `rust-embed` | `ACCEPTED` | Web Client & Admin | Pre-rendered static SPA embedded into Rust Axum binary | `FR-CLI-001`, `FR-CLI-004`, `FR-ADM-001` |
| [**`ADR-004`**](#adr-004-universal-flutter-client-suite) | Universal Flutter Client Suite | `ACCEPTED` | Cross-Platform Apps | Flutter 3.24+ with shared `packages/client_core` (85-90%) | `FR-CLI-001..003`, `FR-CLI-006` |
| [**`ADR-005`**](#adr-005-android-tv-dedicated-flutter-shell) | Android TV 10-Foot UI & D-Pad Engine | `ACCEPTED` | Android TV Client | Dedicated Flutter TV shell (`apps/tv`) + Media3 texture bridge | `AMB-02`, `FR-CLI-005`, `NFR-ACC-002` |
| [**`ADR-006`**](#adr-006-4-stage-streaming-cascade--4k-cpu-ban) | 4-Stage Streaming Cascade & 4K CPU Ban | `ACCEPTED` | Media Streaming | Direct Play → Remux → Audio Transcode → Full Transcode | `FR-STM-001..004`, `NFR-RES-003` |
| [**`ADR-007`**](#adr-007-subprocess-isolation-for-ffmpeg) | Subprocess Isolation for FFmpeg & RAII Guard | `ACCEPTED` | Media / Licensing | Child process pipes (`tokio::process`) with RAII guard | `AMB-05`, `FR-STM-005`, `NFR-QA-002` |
| [**`ADR-008`**](#adr-008-os-native-path-containment--unified-vfs) | OS-Native Path Containment & Unified VFS | `ACCEPTED` | Storage Security | Win32 Handle / Linux `openat2` / SAF with virtual `/virtual/...` | `FR-STR-001..004`, `NFR-SEC-001` |
| [**`ADR-009`**](#adr-009-4-tier-hybrid-networking-orchestrator) | 4-Tier Hybrid Networking Orchestrator | `ACCEPTED` | Hybrid Networking | Parallel Happy Eyeballs (<500ms) with 60s LAN promotion | `FR-NET-001`, `FR-NET-006`, `NFR-REL-003` |
| [**`ADR-010`**](#adr-010-zero-knowledge-self-hosted-blind-relay) | Zero-Knowledge Self-Hosted Blind Relay | `ACCEPTED` | Remote Connectivity | Reverse tunnel daemon (`services/relay`) + Ed25519 tickets | `FR-NET-005`, `FR-NET-007`, `NFR-RES-001` |
| [**`ADR-011`**](#adr-011-zero-cloud-bootstrap-ed25519-pairing--rbac) | Zero-Cloud Bootstrap, Pairing & RBAC | `ACCEPTED` | Identity & Security | Single-use 0600 token, Ed25519 pairing, 2-Tier RBAC | `FR-IAM-001..007`, `NFR-SEC-002..004` |
| [**`ADR-012`**](#adr-012-blake3-hash-chained-audit-logging) | BLAKE3 Hash-Chained Audit Logging | `ACCEPTED` | Observability & Audit | Deterministic Canonical CBOR + BLAKE3 hash chaining | `FR-IAM-010`, `FR-ADM-001` |
| [**`ADR-013`**](#adr-013-3-way-selective-sync-engine) | 3-Way Selective Sync Engine | `ACCEPTED` | Remote File Access | `(Base, Local, Remote)` journal + 6-case conflict matrix | `FR-FIL-005`, `FR-FIL-007..008`, `AMB-03` |
| [**`ADR-014`**](#adr-014-local-first-ai-with-unskippable-consent-gate) | Local-First AI & Unskippable Consent Gate | `ACCEPTED` | Advanced Features | Disabled by default, local ONNX/whisper, cloud consent modal | `FR-ADV-001..002`, `NFR-SEC-005` |
| [**`ADR-015`**](#adr-015-wasmtime-permission-sandboxed-plugins) | WebAssembly (Wasmtime) Plugin Sandbox | `ACCEPTED` | Extensibility | Isolated Wasm sandboxes, 64MB memory, fuel metering | `FR-ADV-003`, `NFR-SEC-001` |

---

## 3. Individual Architectural Decision Records

### ADR-001: Rust Modular Monolith Architecture
- **Status:** `ACCEPTED`
- **Context:** UMH requires extreme memory efficiency ($\le 80\text{ MB}$ idle RSS), crash resilience, and cross-platform native compilation (Windows, Linux, macOS). We evaluated Microservices, a Single Undifferentiated Monolith, and a Modular Monolith.
- **Decision:** Adopt a **Modular Monolith in Rust 1.97.1+** structured as a Cargo workspace with 14 cohesive domain crates (`crates/umh-*`) and two deployable services: `services/host` (Primary Hub & Storage Host) and `services/relay` (Blind Relay Daemon).
- **Consequences:** Eliminates network serialization overhead between internal domains; guarantees compile-time type safety; satisfies memory bounds; allows selective compilation for lightweight nodes.
- **Traceability:** `FR-HOST-001..006`, `NFR-RES-001`, `NFR-QA-001`.

### ADR-002: Dual-Pool SQLite WAL Concurrency Model
- **Status:** `ACCEPTED`
- **Context:** Self-hosters require zero-setup, single-file database persistence without database server administration, but media streaming and remote file browsing demand high concurrent read throughput without write starvation or `SQLITE_BUSY` errors.
- **Decision:** Configure SQLite in **Write-Ahead Logging (WAL) mode** using SQLx with two segregated connection pools:
  1. `ReadPool`: Up to 16 concurrent read-only connections with `query_only = ON`.
  2. `WritePool`: Strictly 1 serialized read-write connection with `busy_timeout = 5000ms`.
  Architecturally preserve compatibility for external PostgreSQL via SQLx compile-time query verification.
- **Consequences:** Eliminates database write lock contention; supports lock-free online backups via `VACUUM INTO`; guarantees clean WAL recovery in $\le 5.0\text{ s}$ (`NFR-REL-001`).
- **Traceability:** `FR-HOST-002`, `NFR-PERF-001`, `NFR-REL-001`.

### ADR-003: SvelteKit 2 SPA with Axum `rust-embed`
- **Status:** `ACCEPTED`
- **Context:** The web application and administrative dashboard must run out-of-the-box on the host server without requiring a Node.js runtime, external web server (Nginx/Caddy), or complex reverse proxy setup.
- **Decision:** Build `apps/web` with **SvelteKit 2, Svelte 5 (Runes), and TypeScript**, pre-rendered as a static Single Page Application via `@sveltejs/adapter-static`. Assets are embedded into the Axum host binary at compile time via `rust-embed` and served directly from memory with Brotli/Gzip compression and ETag caching.
- **Consequences:** Achieves single-binary zero-dependency host distribution; zero Node.js vulnerability surface; sub-50 ms initial page loads; strictly immune to SSR memory leaks.
- **Traceability:** `FR-CLI-001`, `FR-CLI-004`, `FR-ADM-001`, `NFR-PERF-007`.

### ADR-004: Universal Flutter Client Suite
- **Status:** `ACCEPTED`
- **Context:** Supporting 6 client platforms (Android, iOS, Windows, macOS, Linux, Android TV) with separate native codebases (Kotlin, Swift, C#, Objective-C) would cause feature divergence, inconsistent bug states, and unsustainable maintenance overhead.
- **Decision:** Implement the universal client suite in **Flutter 3.24+ / Dart 3.5+** sharing 85–90% of business logic, models, networking, and state management in `packages/client_core` (Riverpod 2.5+, drift SQLite cache), with platform-specific native video player engine bridges.
- **Consequences:** High code reuse; consistent UI styling across platforms; native GPU-accelerated rendering; platform-native keystore credential security.
- **Traceability:** `FR-CLI-001..003`, `FR-CLI-006`.

### ADR-005: Android TV Dedicated Flutter Shell (`AMB-02`)
- **Status:** `ACCEPTED`
- **Context:** Mobile touch UI patterns fail completely on television screens viewed at 10-foot distances with 5-way D-pad remote controls (`AMB-02`, `NFR-ACC-002`).
- **Decision:** Create a dedicated Flutter shell (`apps/tv`) incorporating a custom **Directional Focus Engine** (`FocusTraversalGroup`, `ReadingOrderTraversalPolicy`), visual focus indicator (`#00E5FF` high-contrast border, 1.05x scale), native AndroidX Media3 texture bridge, and Roku BIF preview scrubber. Touch and mouse pointer tracking are explicitly disabled.
- **Consequences:** 100% remote control operability; zero focus traps; TV-optimized navigation matching premium commercial streaming services.
- **Traceability:** `AMB-02`, `FR-CLI-005`, `NFR-ACC-002`.

### ADR-006: 4-Stage Streaming Cascade & 4K CPU Transcode Ban
- **Status:** `ACCEPTED`
- **Context:** Video transcoding consumes immense host CPU/GPU resources. Transcoding 4K HEVC on a CPU-only host saturates 100% of CPU cores, causing buffer stutter, host unresponsiveness, and audio sync drift (`NFR-RES-003`).
- **Decision:** Implement a deterministic **4-stage decision cascade**:
  $$\text{Direct Play} \longrightarrow \text{Direct Stream (Remux)} \longrightarrow \text{Audio Transcode} \longrightarrow \text{Full Video Transcode}$$
  Enforce a strict architectural ban: **4K video transcoding on CPU is prohibited**. If a client cannot Direct Play 4K and hardware GPU acceleration is unavailable, UMH serves an alternate 1080p source or requires client downscaling.
- **Consequences:** Host CPU utilization remains bounded; eliminates CPU exhaustion on 16 GB baseline developer machines; preserves battery and thermal headroom.
- **Traceability:** `FR-STM-001..004`, `NFR-RES-003`, `NFR-PERF-002..004`.

### ADR-007: Subprocess Isolation for FFmpeg & RAII Guard (`AMB-05`)
- **Status:** `ACCEPTED`
- **Context:** FFmpeg is licensed under LGPL-2.1+ / GPL-2.0+ (when using x264/x265). Linking FFmpeg statically or dynamically as a C library risks copyleft viral contamination of UMH's permissive dual-licensed codebase (`AMB-05`), while C library crashes (SIGSEGV) bring down the entire host process.
- **Decision:** Isolate FFmpeg strictly as an external child process executed via standard OS pipes (`tokio::process::Command`). Enclose every child process in an RAII `TranscodeProcessGuard` with `kill_on_drop(true)`.
- **Consequences:** Total license copyleft isolation; crash containment (a corrupted video packet aborts only the child process, never panics the Rust host); guaranteed orphan process reclamation upon client disconnect or server restart.
- **Traceability:** `AMB-05`, `FR-STM-005`, `NFR-QA-002`, `NFR-REL-004`.

### ADR-008: OS-Native Path Containment & Unified VFS
- **Status:** `ACCEPTED`
- **Context:** Remote file access introduces critical security risks: relative traversal (`../../`), null bytes, Windows device paths (`\\?\`, `CON`, `NUL`), NTFS junctions, symlink race conditions, and Android SAF tree URI restrictions (`NFR-SEC-001`).
- **Decision:** Implement the `AsyncStorageEngine` trait with OS-specific canonical resolution:
  - Windows: `GetFinalPathNameByHandleW` to resolve physical device targets, rejecting UNC escapes and NTFS junctions targeting external drives.
  - Linux: `openat2` with `RESOLVE_BENEATH` flag preventing kernel-level escapes.
  - Android: Storage Access Framework (SAF) DocumentFile tree URIs with ContentResolver streaming.
  - iOS: Active-session hosting using Security-Scoped Bookmarks (`AMB-04`).
  Expose all authorized roots through a unified virtual namespace (`/virtual/<root_id>/...`).
- **Consequences:** 100% path escape prevention (`NFR-SEC-001`); multi-OS path normalizer ensures uniform client behavior; eliminates host-specific filesystem leakages.
- **Traceability:** `FR-STR-001..004`, `NFR-SEC-001`.

### ADR-009: 4-Tier Hybrid Networking Orchestrator
- **Status:** `ACCEPTED`
- **Context:** Users access UMH across diverse network topologies: home Wi-Fi, remote public networks behind symmetric NATs, cellular data, or encrypted overlays. Manual network mode switching destroys user experience.
- **Decision:** Implement a **4-tier connection hierarchy**:
  $$\text{Tier 1: Direct LAN} \longrightarrow \text{Tier 2: Authenticated Direct Remote} \longrightarrow \text{Tier 3: Encrypted Overlay} \longrightarrow \text{Tier 4: Blind Relay}$$
  Execute parallel staggered **Happy Eyeballs** probing (0ms LAN, 20ms Remote, 40ms Overlay, 100ms Relay), connecting within $< 500\text{ ms}$. Run a 60-second background promotion prober that seamlessly transitions active sockets back to Direct LAN when returning home with zero media interruption.
- **Consequences:** Seamless roaming across Wi-Fi and 5G; sub-5-second failover recovery (`NFR-REL-003`); optimal bandwidth utilization without user configuration.
- **Traceability:** `FR-NET-001`, `FR-NET-006`, `NFR-PERF-006`, `NFR-REL-003`.

### ADR-010: Zero-Knowledge Self-Hosted Blind Relay
- **Status:** `ACCEPTED`
- **Context:** When both client and host are behind restrictive symmetric NATs or CGNAT, direct P2P connections fail. Relying on commercial TURN servers compromises user privacy and costs money.
- **Decision:** Implement a standalone, self-hostable relay daemon (`services/relay`) utilizing reverse TCP/TLS tunneling. The Primary Hub connects outbound to the relay. Forwarding is governed by Hub-signed `Ed25519` Admission Tickets. Payloads are encrypted end-to-end between client and host (TLS 1.3 / Noise); the relay forwards blind bytes via dual `256 KB` ring buffers without possessing decryption keys.
- **Consequences:** Zero-knowledge privacy; relay operator cannot inspect media, files, or credentials; memory footprint stays $< 45\text{ MB}$ RSS under 20 concurrent streams (`NFR-RES-001`).
- **Traceability:** `FR-NET-005`, `FR-NET-007`, `NFR-RES-001`, `NFR-SEC-002`.

### ADR-011: Zero-Cloud Bootstrap, Ed25519 Pairing & Two-Tier RBAC
- **Status:** `ACCEPTED`
- **Context:** Media servers traditionally require insecure default passwords (e.g., `admin:admin`) or centralized cloud registration. Device pairing must not leak long-lived credentials.
- **Decision:** Implement **Zero-Cloud Bootstrap**: First run generates a cryptographically secure 256-bit token in a local `0600` file (`bootstrap_token.txt`) consumed to create the SuperAdmin account. Devices generate permanent `Ed25519` keypairs in OS keystores and pair via 7-step ephemeral ECDH QR/short-code exchange. Authorization enforces a **Two-Tier RBAC model**:
  $$\text{Effective Permission} = \text{Role} \cap \text{StorageRootGrant} \cap \text{ProfilePolicy} \cap \text{HardwareFloor}$$
- **Consequences:** Zero default password vulnerabilities; hardware read-only switches cannot be overridden by software; instant session revocation propagation in $\le 2.0\text{ s}$ (`NFR-SEC-003`).
- **Traceability:** `FR-IAM-001..007`, `NFR-SEC-002..004`.

### ADR-012: BLAKE3 Hash-Chained Audit Logging
- **Status:** `ACCEPTED`
- **Context:** Security audits and administrative tracking must be mathematically tamper-evident. If a database is modified directly via SQLite utilities or compromised by an attacker, alterations must be instantly detectable.
- **Decision:** Author an append-only cryptographic audit log serialized using **Deterministic Canonical CBOR (RFC 8949)** with **BLAKE3 hash chaining**:
  $$H_0 = \text{BLAKE3}\left(\text{"UMH-AUDIT-GENESIS-V1"} \mathbin{\Vert} \text{HostUUID}\right)$$
  $$H_n = \text{BLAKE3}\left(H_{n-1} \mathbin{\Vert} \text{CanonicalCBOR}(E_n)\right)$$
- **Consequences:** One-click cryptographic verification of 1,000,000 audit records in $< 150\text{ ms}$; immediate visual pinpointing of broken chain links; cryptographically signed exports with detached Ed25519 host signatures.
- **Traceability:** `FR-IAM-010`, `FR-ADM-001`.

### ADR-013: 3-Way Selective Sync Engine
- **Status:** `ACCEPTED`
- **Context:** Universal remote file access requires selective offline caching on mobile/desktop without forcing involuntary full-disk replication or risking data loss during offline conflict states.
- **Decision:** Architect a bidirectional 3-way synchronization engine tracking `(Base, Local, Remote)` states in a local SQLite `sync_journal.db`. Resolve conflicts via a deterministic 6-case matrix: non-conflicting edits merge cleanly; concurrent conflicting edits automatically fork copies (`file.conflict-YYYYMMDD.ext`) or archive previous revisions into `.umh-versions` without data loss (`AMB-03`).
- **Consequences:** Zero silent overwrites; predictable conflict resolution; bounded version retention quotas prevent disk exhaustion.
- **Traceability:** `FR-FIL-005`, `FR-FIL-007..008`, `AMB-03`.

### ADR-014: Local-First AI & Unskippable Consent Gate
- **Status:** `ACCEPTED`
- **Context:** Advanced AI enhancements (semantic search, subtitle transcription, scene classification) must not leak private personal media to third-party cloud AI vendors or starve host streaming resources.
- **Decision:** 
  1. All AI features are **disabled by default**.
  2. Local-first architecture: Inference runs on the host using embedded **ONNX Runtime** and **`whisper.cpp`** offline models.
  3. External cloud AI (OpenAI, Anthropic, Gemini) is barred behind an **Unskippable Consent Gate** displaying itemized data disclosure and requiring SuperAdmin authentication.
  4. AI background workers are capped at $\le 50\%$ CPU (`NFR-RES-003`) and preemptively yield immediately when media playback begins.
- **Consequences:** Absolute privacy by default; zero unconsented external network egress (`NFR-SEC-005`); prevents CPU starvation during real-time media streaming.
- **Traceability:** `FR-ADV-001..002`, `NFR-SEC-005`, `NFR-RES-001..003`.

### ADR-015: WebAssembly (Wasmtime) Plugin Sandbox
- **Status:** `ACCEPTED`
- **Context:** Third-party extensions (e.g., custom metadata scrapers, notification dispatchers) must be supported without allowing native code execution, memory leaks, or access to private host credentials.
- **Decision:** Execute plugins exclusively inside **WebAssembly (Wasmtime)** sandboxes. Enforce:
  - Linear memory hard-capped at **`64 MB`** per instance.
  - Cooperative CPU **fuel metering** aborting execution after ~2.0 seconds.
  - Strict capability manifests (`plugin.manifest.json`) declaring required permissions; access to raw filesystem paths, environment variables, and host cryptographic keys is strictly barred.
- **Consequences:** Untrusted community plugins cannot access host secrets or crash the host server; trapped exceptions are safely quarantined; guarantees system stability.
- **Traceability:** `FR-ADV-003`, `NFR-SEC-001`, `NFR-RES-001`.

---

## 4. Architectural Traceability Matrix Across All ADRs

| Requirement ID | Relevant ADRs | Compliance Verification Method |
| :--- | :--- | :--- |
| **`FR-HOST-001..006`** | ADR-001, ADR-002 | Automated crate boundary checks & dual-pool WAL integration tests |
| **`FR-IAM-001..010`** | ADR-011, ADR-012 | Zero-cloud bootstrap tests, Ed25519 pairing drills, CBOR audit verifier |
| **`FR-STR-001..011`** | ADR-008, ADR-013 | Traversal test suite (UNC, junctions, symlinks), 7-state lifecycle tests |
| **`FR-MED-001..008`** | ADR-006, ADR-014 | Metadata precedence tests, BIF thumbnail scrubber tests, Whisper STT |
| **`FR-STM-001..008`** | ADR-006, ADR-007 | Decision cascade unit tests, 4K CPU ban asserts, RAII guard drop tests |
| **`FR-NET-001..007`** | ADR-009, ADR-010 | Happy Eyeballs latency benchmarks, Blind relay ticket validation tests |
| **`FR-FIL-001..008`** | ADR-008, ADR-013 | Chunked upload tests, 3-way sync conflict tests, `.umh-versions` quota tests |
| **`FR-CLI-001..006`** | ADR-003, ADR-004, ADR-005 | SvelteKit static build checks, Flutter Riverpod tests, TV D-pad focus tests |
| **`FR-ADM-001..002`** | ADR-002, ADR-003, ADR-012 | Admin console telemetry tests, online backup drills, audit verifier |
| **`FR-ADV-001..004`** | ADR-014, ADR-015 | Consent gate egress checks, Wasm memory quota tests, federation mTLS tests |
| **`NFR-PERF-001..007`** | ADR-001..003, ADR-006, ADR-009 | Sub-100ms API benchmarks, sub-1.5s playback startup, 60 FPS UI tests |
| **`NFR-RES-001..005`** | ADR-001, ADR-006, ADR-010, ADR-014 | RSS memory monitoring ($\le 80\text{ MB}$ idle / $\le 250\text{ MB}$ active), CPU caps |
| **`NFR-SEC-001..005`** | ADR-008, ADR-010, ADR-011, ADR-014 | 100% path escape defense, TLS 1.3/Argon2id/Ed25519 baseline, 0 egress |
| **`NFR-REL-001..004`** | ADR-002, ADR-007, ADR-009 | $\le 5\text{ s}$ WAL recovery, child process cleanup, 5s network failover |
| **`NFR-ACC-001..003`** | ADR-003, ADR-004, ADR-005 | WCAG 2.2 AA contrast tests, 100% 5-way D-pad remote operability |
| **`NFR-QA-001..003`** | ADR-001, ADR-007 | $\ge 90\%$/$\ge 95\%$ test coverage, `deny.toml` license checks, standalone SBOM |

---

## 5. Conclusion & Subphase 0.3.9 Sign-Off Recommendation

The **Architectural Decision Records Master Index (`UMH-DOC-0.3.9`)** unifies, rationalizes, and formally locks the 15 architectural decisions governing the Universal Media Hub. Each ADR provides a clear rationale, evaluates discarded alternatives, quantifies trade-offs, and maps directly to the immutable requirements baseline.

The Principal Architect and Engineering Leads recommend formal sign-off and approval of Subphase `0.3.9`.
