# Universal Media Hub (UMH) — Requirements Traceability & Verification Test Matrix
**Document ID:** `UMH-DOC-0.1.9`  
**Stage / Phase / Subphase:** Stage 0 → Phase 0.1 → Subphase 0.1.9  
**Status:** `COMPLETED` (Approved 2026-11-29)  
**Owner:** QA Lead, Requirements/Product Analyst & Principal Architect  
**Last Updated:** 2026-11-29  

---

## 1. Traceability Architecture & Governance

Per the Global Engineering Contract (§4, §6, and §7):
> *"Test real files, devices, permissions, networks and playback. Target ≥90% overall coverage and aim for ≥95% in critical security, authorization, storage and networking logic; 100% of required tests must pass. Coverage alone is not proof of correctness... No completion claims without implementation, integration, tests, documentation and evidence."*

This document establishes the **bidirectional requirements traceability matrix (RTM)** for Universal Media Hub (UMH). It maps every Strategic Objective (`OBJ-01..05`) and Primary Use Case (`UC-01..08`) from [PRODUCT_SCOPE.md](file:///g:/universalMediaHub/docs/PRODUCT_SCOPE.md) to all **70 Functional Requirements (`FR-*`)** and **27 Nonfunctional Requirements (`NFR-*`)** in [REQUIREMENTS.md](file:///g:/universalMediaHub/docs/REQUIREMENTS.md), their designated architectural module/crate, and their corresponding verification test cases across the **14 Required Test Matrix Categories**.

```
[Vision & Personas] ──► [Strategic Objectives OBJ-01..05] ──► [Primary Use Cases UC-01..08]
                                  │                                    │
                                  ▼                                    ▼
                      [Functional Requirements FR-*]       [Nonfunctional Requirements NFR-*]
                                  │                                    │
                                  ▼                                    ▼
                      [Architectural Crates / Apps]        [Verification Test Matrix TC-*]
                                  │                                    │
                                  └──────────────────┬─────────────────┘
                                                     ▼
                                        [Definition of Done & SBOM]
```

---

## 2. Strategic Objectives to Requirements & Use Cases Mapping

| Objective ID | Strategic Objective Title | Primary Use Cases | Functional Requirements (`FR-*`) | Nonfunctional Requirements (`NFR-*`) |
| :--- | :--- | :--- | :--- | :--- |
| **`OBJ-01`** | **Sovereign Multi-Host Storage** | `UC-01`, `UC-02`, `UC-08` | `FR-HOST-001`, `FR-HOST-003`, `FR-HOST-005`, `FR-IAM-001..010`, `FR-STR-001..005`, `FR-STR-007`, `FR-STR-009..011`, `FR-FIL-005`, `FR-FIL-008`, `FR-CLI-002..004`, `FR-CLI-006`, `FR-ADM-001..002`, `FR-ADV-001`, `FR-ADV-003..004` | `NFR-SEC-001..005`, `NFR-REL-001..002`, `NFR-QA-001..002` |
| **`OBJ-02`** | **Adaptive Zero-Friction Playback** | `UC-03`, `UC-04` | `FR-IAM-002`, `FR-IAM-007`, `FR-MED-001..008`, `FR-STM-001..008`, `FR-CLI-001..005`, `FR-ADV-002` | `NFR-PERF-002..004`, `NFR-PERF-007`, `NFR-REL-004`, `NFR-ACC-001..003` |
| **`OBJ-03`** | **Resilient Hybrid Connectivity** | `UC-02`, `UC-06` | `FR-HOST-006`, `FR-IAM-005`, `FR-STR-007`, `FR-NET-001..007`, `FR-ADV-004` | `NFR-PERF-006`, `NFR-SEC-002..003`, `NFR-REL-002..003`, `NFR-QA-001` |
| **`OBJ-04`** | **Unified File & Media Experience** | `UC-03`, `UC-05`, `UC-07` | `FR-HOST-006`, `FR-STR-006`, `FR-MED-002`, `FR-MED-006`, `FR-MED-008`, `FR-FIL-001..008`, `FR-CLI-001..004`, `FR-ADV-002` | `NFR-PERF-001..002`, `NFR-PERF-006`, `NFR-REL-003`, `NFR-ACC-001..003` |
| **`OBJ-05`** | **Resource-Conscious Engineering** | `UC-01`, `UC-03`, `UC-04` | `FR-HOST-002`, `FR-HOST-004`, `FR-HOST-005`, `FR-STR-008`, `FR-STM-001`, `FR-STM-004`, `FR-STM-005`, `FR-STM-007`, `FR-ADM-001..002`, `FR-ADV-001` | `NFR-PERF-004..005`, `NFR-RES-001..005`, `NFR-REL-001`, `NFR-REL-004`, `NFR-QA-001..003` |

---

## 3. Primary Use Cases to Requirements & Test Matrix Mapping

| Use Case ID | Use Case Title | Primary Personas | Functional Requirements (`FR-*`) | Nonfunctional Requirements (`NFR-*`) | Verification Test Categories |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`UC-01`** | **Storage Studio Drive Discovery & Root Authorization** | Alex, Maya | `FR-HOST-001..005`, `FR-STR-001..010`, `FR-ADM-001..002` | `NFR-PERF-005`, `NFR-RES-001..002`, `NFR-SEC-001`, `NFR-REL-001..002` | `TC-FS-*`, `TC-SEC-*`, `TC-API-*`, `TC-UI-*` |
| **`UC-02`** | **Zero-Trust Device Pairing & RBAC Authorization** | Alex, Sam | `FR-HOST-006`, `FR-IAM-001..010`, `FR-NET-002..003`, `FR-CLI-006` | `NFR-SEC-002..004`, `NFR-REL-001`, `NFR-QA-001` | `TC-SEC-*`, `TC-API-*`, `TC-NET-*`, `TC-E2E-*` |
| **`UC-03`** | **Media Library Organization, Metadata & Search** | Alex, Sam | `FR-HOST-005`, `FR-STR-006`, `FR-STR-008`, `FR-MED-001..008`, `FR-ADV-002` | `NFR-PERF-001..002`, `NFR-RES-002..003`, `NFR-REL-004` | `TC-MED-*`, `TC-DB-*`, `TC-PERF-*`, `TC-UI-*` |
| **`UC-04`** | **Adaptive Media Streaming & Cross-Device Resume** | Sam, Alex | `FR-HOST-002`, `FR-IAM-002`, `FR-MED-007`, `FR-STM-001..008`, `FR-CLI-001..005` | `NFR-PERF-003..004`, `NFR-PERF-007`, `NFR-RES-001..004`, `NFR-SEC-003`, `NFR-ACC-001..003` | `TC-STM-*`, `TC-PERF-*`, `TC-PLAT-*`, `TC-E2E-*` |
| **`UC-05`** | **Universal File Explorer, Previews & Resumable Transfers** | Maya, Alex | `FR-STR-003..005`, `FR-FIL-001..006`, `FR-CLI-001..004` | `NFR-PERF-001`, `NFR-PERF-006`, `NFR-SEC-001`, `NFR-REL-003..004`, `NFR-ACC-001` | `TC-FS-*`, `TC-API-*`, `TC-PERF-*`, `TC-UI-*` |
| **`UC-06`** | **Hybrid Connectivity Failover (LAN → Remote → Overlay → Relay)** | Maya, Sam | `FR-HOST-004`, `FR-HOST-006`, `FR-IAM-005`, `FR-NET-001..007`, `FR-FIL-004` | `NFR-PERF-006`, `NFR-SEC-002..003`, `NFR-REL-002..003` | `TC-NET-*`, `TC-REL-*`, `TC-API-*`, `TC-E2E-*` |
| **`UC-07`** | **Selective Sync, Conflict Resolution & Expiring Secure Sharing** | Maya, Jordan | `FR-IAM-008`, `FR-FIL-002`, `FR-FIL-007..008` | `NFR-PERF-006`, `NFR-SEC-003..004`, `NFR-REL-003` | `TC-FS-*`, `TC-SEC-*`, `TC-REL-*`, `TC-E2E-*` |
| **`UC-08`** | **OS-Sanctioned Mobile Storage Hosting Under Lifecycle Limits** | Maya | `FR-HOST-001`, `FR-STR-001`, `FR-STR-007`, `FR-STR-011`, `FR-CLI-002` | `NFR-SEC-001`, `NFR-REL-002`, `NFR-ACC-003` | `TC-PLAT-*`, `TC-FS-*`, `TC-REL-*` |

---

## 4. Master Bidirectional Requirements Traceability Matrix

### 4.1 Functional Requirements (`FR-HOST`, `FR-IAM`, `FR-STR`, `FR-MED`, `FR-STM`, `FR-NET`, `FR-FIL`, `FR-CLI`, `FR-ADM`, `FR-ADV`)

| Req ID | Title & Domain | Priority | Objectives | Use Cases | Architectural Module / Crate | Test Category | Target Verification Test Case(s) |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **`FR-HOST-001`** | Primary Hub & Enrolled Node Roles | `MUST` | `OBJ-01` | `UC-01`, `UC-02`, `UC-08` | `crates/umh-core`, `services/host` | Component / API | `TC-COMP-HOST-01`, `TC-API-HOST-01` |
| **`FR-HOST-002`** | Process Lifecycle & Graceful Shutdown | `MUST` | `OBJ-05` | `UC-01`, `UC-04` | `crates/umh-core`, `services/host` | Unit / Recovery | `TC-UNIT-HOST-02`, `TC-REL-HOST-01` |
| **`FR-HOST-003`** | Validated Configuration & Secret Loading | `MUST` | `OBJ-01` | `UC-01` | `crates/umh-core` | Unit / Security | `TC-UNIT-CONF-01`, `TC-SEC-CONF-01` |
| **`FR-HOST-004`** | Health, Readiness & Capability Endpoints | `MUST` | `OBJ-05` | `UC-01`, `UC-06` | `crates/umh-api` | API Contract | `TC-API-HEALTH-01`, `TC-API-HEALTH-02` |
| **`FR-HOST-005`** | Database Persistence & Migrations | `MUST` | `OBJ-01`, `OBJ-05` | `UC-01`, `UC-03` | `crates/umh-core` (SQLx) | DB / Migration | `TC-DB-MIG-01`, `TC-DB-MIG-02`, `TC-DB-WAL-01` |
| **`FR-HOST-006`** | Versioned HTTP REST & WebSocket API | `MUST` | `OBJ-03`, `OBJ-04` | `UC-02`..`UC-08` | `crates/umh-api` (Axum) | API Contract | `TC-API-REST-01`, `TC-API-WS-01` |
| **`FR-IAM-001`** | Self-Hosted Accounts (Zero Cloud) | `MUST` | `OBJ-01` | `UC-02` | `crates/umh-identity` | Security / Component | `TC-SEC-IAM-01`, `TC-COMP-IAM-01` |
| **`FR-IAM-002`** | Household Profiles & PIN Isolation | `MUST` | `OBJ-02` | `UC-03`, `UC-04` | `crates/umh-identity` | Component / Security | `TC-COMP-PROF-01`, `TC-SEC-PROF-01` |
| **`FR-IAM-003`** | Argon2id Hashing & Offline Recovery | `MUST` | `OBJ-01` | `UC-02` | `crates/umh-identity` | Security / Crypto | `TC-SEC-ARGON2-01`, `TC-SEC-RECOV-01` |
| **`FR-IAM-004`** | Optional RFC 6238 TOTP MFA | `MUST` | `OBJ-01` | `UC-02` | `crates/umh-identity` | Security / Crypto | `TC-SEC-TOTP-01`, `TC-SEC-TOTP-02` |
| **`FR-IAM-005`** | Cryptographic Device Identity (Ed25519) | `MUST` | `OBJ-01`, `OBJ-03` | `UC-02`, `UC-06` | `crates/umh-identity`, `crates/umh-crypto` | Security / Crypto | `TC-SEC-DEVID-01`, `TC-SEC-DEVID-02` |
| **`FR-IAM-006`** | QR & Short-Code Device Pairing | `MUST` | `OBJ-01` | `UC-02` | `crates/umh-identity`, `crates/umh-api` | Security / E2E | `TC-SEC-PAIR-01`, `TC-E2E-PAIR-01` |
| **`FR-IAM-007`** | Capability Registration & Trust Lifecycle | `MUST` | `OBJ-01`, `OBJ-02` | `UC-01`, `UC-02`, `UC-08` | `crates/umh-identity` | Component / API | `TC-COMP-DEV-01`, `TC-API-DEV-01` |
| **`FR-IAM-008`** | Two-Tier RBAC & Root Permissions | `MUST` | `OBJ-01` | `UC-01`, `UC-02`, `UC-05`, `UC-07` | `crates/umh-identity`, `crates/umh-security` | Security / RBAC | `TC-SEC-RBAC-01`, `TC-SEC-RBAC-02` |
| **`FR-IAM-009`** | Session Token Rotation & Instant Revocation | `MUST` | `OBJ-01` | `UC-02`, `UC-04`, `UC-07` | `crates/umh-identity`, `crates/umh-security` | Security / Concurrency | `TC-SEC-SESS-01`, `TC-SEC-REVOK-01` |
| **`FR-IAM-010`** | Tamper-Evident Hash-Chained Audit Log | `MUST` | `OBJ-01` | `UC-01`, `UC-02`, `UC-05`, `UC-07` | `crates/umh-security` | Security / Crypto | `TC-SEC-AUDIT-01`, `TC-SEC-AUDIT-02` |
| **`FR-STR-001`** | Drive, Volume & Removable Discovery | `MUST` | `OBJ-01` | `UC-01`, `UC-08` | `crates/umh-storage` | Filesystem / OS | `TC-FS-DISC-01`, `TC-PLAT-VOL-01` |
| **`FR-STR-002`** | Storage Studio Visual Tree Selector | `MUST` | `OBJ-01` | `UC-01` | `crates/umh-api`, `apps/web` | UI / API Contract | `TC-UI-STR-01`, `TC-API-STR-01` |
| **`FR-STR-003`** | Strict Root Containment & Traversal Defense | `MUST` | `OBJ-01` | `UC-01`, `UC-05` | `crates/umh-storage`, `crates/umh-security` | Filesystem / Security | `TC-SEC-TRAV-01`, `TC-FS-CANON-01` |
| **`FR-STR-004`** | Symlink, Junction & Reparse Escape Reject | `MUST` | `OBJ-01` | `UC-01`, `UC-05` | `crates/umh-storage`, `crates/umh-security` | Filesystem / Security | `TC-SEC-SYMLINK-01`, `TC-FS-REPARSE-01` |
| **`FR-STR-005`** | Per-Root Access Modes & Exclusions | `MUST` | `OBJ-01` | `UC-01`, `UC-05` | `crates/umh-storage` | Component / Unit | `TC-COMP-ROOT-01`, `TC-UNIT-EXCL-01` |
| **`FR-STR-006`** | Storage Profiles & Indexing Policies | `MUST` | `OBJ-01`, `OBJ-04` | `UC-01`, `UC-03` | `crates/umh-storage`, `crates/umh-indexing` | Component / State | `TC-COMP-PROF-01`, `TC-COMP-POL-01` |
| **`FR-STR-007`** | Hot-Plug & Offline Detection | `MUST` | `OBJ-01`, `OBJ-03` | `UC-01`, `UC-03`, `UC-08` | `crates/umh-storage` | Fault-Injection / Rel | `TC-REL-HOTPLUG-01`, `TC-REL-OFFLINE-01` |
| **`FR-STR-008`** | Bounded Incremental Indexing & Watchers | `MUST` | `OBJ-05` | `UC-01`, `UC-03` | `crates/umh-indexing` | Performance / Stress | `TC-PERF-IDX-01`, `TC-COMP-WATCH-01` |
| **`FR-STR-009`** | Storage Health & Root Migration Tool | `MUST` | `OBJ-01` | `UC-01` | `crates/umh-storage` | Component / Migration | `TC-COMP-MIG-01`, `TC-API-HEALTH-03` |
| **`FR-STR-010`** | Network Storage Adapters (SMB/NFS/WebDAV/S3) | `MUST` | `OBJ-01` | `UC-01` | `crates/umh-storage` | Component / Integration | `TC-COMP-ADAPT-01`, `TC-SEC-CRED-01` |
| **`FR-STR-011`** | OS-Sanctioned Mobile Storage Hosting | `MUST` | `OBJ-01` | `UC-08` | `apps/mobile`, `crates/umh-storage` | Cross-Platform / OS | `TC-PLAT-ANDR-01`, `TC-PLAT-IOS-01` |
| **`FR-MED-001`** | Media Stream Identification & Poison Isolation | `MUST` | `OBJ-02` | `UC-03` | `crates/umh-media` | Unit / Resilience | `TC-UNIT-PROBE-01`, `TC-REL-POISON-01` |
| **`FR-MED-002`** | Structured Multi-Source Virtual Libraries | `MUST` | `OBJ-02`, `OBJ-04` | `UC-03` | `crates/umh-media` | Component / DB | `TC-COMP-LIB-01`, `TC-DB-LIB-01` |
| **`FR-MED-003`** | Local Metadata & Artwork Extraction | `MUST` | `OBJ-02` | `UC-03` | `crates/umh-media` | Component / Unit | `TC-UNIT-META-01`, `TC-UNIT-ART-01` |
| **`FR-MED-004`** | Opt-In External Providers & Manual Lock | `SHOULD` | `OBJ-02` | `UC-03` | `crates/umh-media` | Component / Integration | `TC-COMP-EXTMETA-01`, `TC-DB-LOCK-01` |
| **`FR-MED-005`** | Playlists, Collections & Multi-Version Merge | `MUST` | `OBJ-02` | `UC-03`, `UC-04` | `crates/umh-media` | Component / DB | `TC-COMP-PL-01`, `TC-COMP-VERS-01` |
| **`FR-MED-006`** | FTS5 Full-Text Search, Filtering & Sorting | `MUST` | `OBJ-02`, `OBJ-04` | `UC-03` | `crates/umh-media` | DB / Performance | `TC-DB-FTS-01`, `TC-PERF-FTS-01` |
| **`FR-MED-007`** | Per-Profile Watch History & Cross-Device Resume | `MUST` | `OBJ-02` | `UC-03`, `UC-04` | `crates/umh-media`, `crates/umh-api` | E2E / Component | `TC-E2E-RESUME-01`, `TC-COMP-HIST-01` |
| **`FR-MED-008`** | Duplicate & Missing-Metadata Reports | `MUST` | `OBJ-02`, `OBJ-04` | `UC-03` | `crates/umh-media` | Component / Reporting | `TC-COMP-DUP-01`, `TC-COMP-MISS-01` |
| **`FR-STM-001`** | 4-Stage Playback Decision Cascade | `MUST` | `OBJ-02`, `OBJ-05` | `UC-04` | `crates/umh-streaming` | Unit / Component | `TC-UNIT-CASC-01`, `TC-COMP-CASC-01` |
| **`FR-STM-002`** | HLS Delivery & Byte-Range Seeking | `MUST` | `OBJ-02` | `UC-04` | `crates/umh-streaming`, `crates/umh-api` | API / Streaming | `TC-STM-HLS-01`, `TC-STM-RANGE-01` |
| **`FR-STM-003`** | Source-Capped ABR Bitrate Ladder | `SHOULD` | `OBJ-02` | `UC-04` | `crates/umh-streaming` | Streaming / Component | `TC-STM-ABR-01`, `TC-COMP-ABR-01` |
| **`FR-STM-004`** | GPU Accel Detection & Mandatory CPU Fallback | `MUST` | `OBJ-02`, `OBJ-05` | `UC-04` | `crates/umh-streaming` | Hardware / Stress | `TC-PLAT-GPU-01`, `TC-STM-CPUFALL-01` |
| **`FR-STM-005`** | Isolated Child FFmpeg Process Management | `MUST` | `OBJ-01`, `OBJ-05` | `UC-04` | `crates/umh-streaming` | Concurrency / Security | `TC-SEC-PROC-01`, `TC-RES-FFMPEG-01` |
| **`FR-STM-006`** | Multi-Audio & Subtitle Track Pipeline | `MUST` | `OBJ-02` | `UC-04` | `crates/umh-streaming` | Streaming / Unit | `TC-STM-SUBS-01`, `TC-STM-AUDIO-01` |
| **`FR-STM-007`** | Segment Caching & Bounded Buffers | `MUST` | `OBJ-02`, `OBJ-05` | `UC-04` | `crates/umh-streaming` | Performance / Resource | `TC-RES-CACHE-01`, `TC-PERF-BUF-01` |
| **`FR-STM-008`** | Short-Lived Signed Stream URLs | `MUST` | `OBJ-01`, `OBJ-02` | `UC-04` | `crates/umh-api`, `crates/umh-security` | Security / API | `TC-SEC-SIGNURL-01`, `TC-SEC-URLREVOK-01` |
| **`FR-NET-001`** | 4-Tier Connection Priority Orchestrator | `MUST` | `OBJ-03` | `UC-06` | `crates/umh-networking` | Network / Component | `TC-NET-ORCH-01`, `TC-COMP-TIER-01` |
| **`FR-NET-002`** | Privacy-Preserving mDNS Discovery | `MUST` | `OBJ-01`, `OBJ-03` | `UC-02`, `UC-06` | `crates/umh-networking` | Network / Security | `TC-NET-MDNS-01`, `TC-SEC-MDNSPII-01` |
| **`FR-NET-003`** | Mandatory TLS 1.3 & Device Verification | `MUST` | `OBJ-01`, `OBJ-03` | `UC-02`, `UC-06` | `crates/umh-networking`, `crates/umh-security` | Security / Network | `TC-SEC-TLS13-01`, `TC-SEC-MTLS-01` |
| **`FR-NET-004`** | WireGuard-Compatible Overlay Adapter | `MUST` | `OBJ-03` | `UC-06` | `crates/umh-networking` | Network / Integration | `TC-NET-OVERLAY-01`, `TC-NET-TS-01` |
| **`FR-NET-005`** | Self-Hosted End-to-End Encrypted Relay | `MUST` | `OBJ-03` | `UC-06` | `services/relay`, `crates/umh-networking` | Network / Security | `TC-NET-RELAY-01`, `TC-SEC-RELAYE2E-01` |
| **`FR-NET-006`** | Relay Quotas & Rate Limiting | `MUST` | `OBJ-01`, `OBJ-03` | `UC-06` | `services/relay` | Resource / Stress | `TC-RES-RELAY-01`, `TC-SEC-RELAYRATE-01` |
| **`FR-NET-007`** | Network Roaming Failover & Promotion | `MUST` | `OBJ-03` | `UC-04`, `UC-05`, `UC-06` | `crates/umh-networking` | Fault-Injection / Rel | `TC-REL-ROAM-01`, `TC-NET-PROMOTE-01` |
| **`FR-FIL-001`** | Paginated Directory Browsing & Search | `MUST` | `OBJ-04` | `UC-05` | `crates/umh-files`, `crates/umh-api` | API / Performance | `TC-API-FILELIST-01`, `TC-PERF-FILELIST-01` |
| **`FR-FIL-002`** | Explicit File Residency State Badges | `MUST` | `OBJ-04` | `UC-05`, `UC-07` | `crates/umh-files`, `apps/web`, `apps/mobile` | UI / Component | `TC-UI-RESID-01`, `TC-COMP-RESID-01` |
| **`FR-FIL-003`** | Previews & Zero-Unpack Archive Inspection | `MUST` | `OBJ-04` | `UC-05` | `crates/umh-files` | Unit / Security | `TC-UNIT-PREV-01`, `TC-SEC-ZIPBOMB-01` |
| **`FR-FIL-004`** | Chunked Resumable Transfers (BLAKE3) | `MUST` | `OBJ-04` | `UC-05`, `UC-06` | `crates/umh-files`, `crates/umh-api` | API / Concurrency | `TC-API-CHUNK-01`, `TC-PERF-CHUNK-01` |
| **`FR-FIL-005`** | Atomic Mutations & Versioning Retention | `MUST` | `OBJ-01`, `OBJ-04` | `UC-05` | `crates/umh-files` | Filesystem / Integrity | `TC-FS-ATOMIC-01`, `TC-FS-VERS-01` |
| **`FR-FIL-006`** | Cross-Root Duplicate File Detection | `MUST` | `OBJ-04` | `UC-05` | `crates/umh-files` | Component / Unit | `TC-COMP-FILEDUP-01`, `TC-UNIT-FINGER-01` |
| **`FR-FIL-007`** | Selective Sync 3-Way Conflict Resolver | `MUST` | `OBJ-04` | `UC-07` | `crates/umh-files` | Component / State | `TC-COMP-SYNC-01`, `TC-REL-CONFLICT-01` |
| **`FR-FIL-008`** | Expiring, Revocable & Audited Sharing | `MUST` | `OBJ-01`, `OBJ-04` | `UC-07` | `crates/umh-files`, `crates/umh-security` | Security / E2E | `TC-SEC-SHARE-01`, `TC-SEC-DROPBOX-01` |
| **`FR-CLI-001`** | Unified Accessible UI & Full State Coverage | `MUST` | `OBJ-02`, `OBJ-04` | `UC-01`..`UC-08` | `packages/design-system`, `apps/*` | UI / Accessibility | `TC-UI-STATES-01`, `TC-ACC-WCAG-01` |
| **`FR-CLI-002`** | Flutter Mobile Clients (Android / iOS) | `MUST` | `OBJ-01`, `OBJ-02`, `OBJ-04` | `UC-02`..`UC-08` | `apps/mobile` | Cross-Platform / Mobile | `TC-PLAT-ANDR-02`, `TC-PLAT-IOS-02` |
| **`FR-CLI-003`** | Flutter Desktop Clients (Win / Linux / Mac) | `MUST` | `OBJ-01`, `OBJ-02`, `OBJ-04` | `UC-01`..`UC-07` | `apps/desktop` | Cross-Platform / Desktop | `TC-PLAT-WIN-01`, `TC-PLAT-LIN-01`, `TC-PLAT-MAC-01` |
| **`FR-CLI-004`** | SvelteKit Web & Admin Application | `MUST` | `OBJ-01`, `OBJ-02`, `OBJ-04` | `UC-01`..`UC-07` | `apps/web` | UI / Web Security | `TC-UI-WEB-01`, `TC-SEC-CSP-01` |
| **`FR-CLI-005`** | Android TV 10-Foot Client (D-Pad + Media3) | `MUST` | `OBJ-02` | `UC-02`, `UC-04` | `apps/tv` | TV / Accessibility | `TC-TV-DPAD-01`, `TC-TV-MEDIA3-01` |
| **`FR-CLI-006`** | OS-Native Secure Credential Storage | `MUST` | `OBJ-01` | `UC-02` | `crates/umh-crypto`, `apps/*` | Security / OS | `TC-SEC-KEYSTORE-01` |
| **`FR-ADM-001`** | Unified Administration Console | `MUST` | `OBJ-01`, `OBJ-05` | `UC-01`, `UC-02`, `UC-04`, `UC-06` | `apps/web`, `crates/umh-api` | UI / Admin | `TC-UI-ADMIN-01`, `TC-API-ADMIN-01` |
| **`FR-ADM-002`** | Observability, Alerts & Maintenance | `MUST` | `OBJ-01`, `OBJ-05` | `UC-01`, `UC-03` | `crates/umh-core`, `crates/umh-api` | Component / Observability | `TC-COMP-ALERT-01`, `TC-API-MAINT-01` |
| **`FR-ADV-001`** | Optional Local AI & Explicit Consent Gate | `MAY` | `OBJ-01`, `OBJ-05` | `UC-03` | `crates/umh-ai` | Security / AI | `TC-SEC-AICONSENT-01`, `TC-AI-LOCAL-01` |
| **`FR-ADV-002`** | Optional AI Semantic Search & Subtitles | `MAY` | `OBJ-02`, `OBJ-04` | `UC-03`, `UC-04` | `crates/umh-ai` | AI / Integration | `TC-AI-SEARCH-01`, `TC-AI-WHISPER-01` |
| **`FR-ADV-003`** | Capability-Sandboxed Plugin System | `MAY` | `OBJ-01` | `UC-03` | `crates/umh-plugins` | Security / Sandboxing | `TC-SEC-PLUGIN-01`, `TC-COMP-PLUGIN-01` |
| **`FR-ADV-004`** | Read-Only Multi-Hub Federation | `MAY` | `OBJ-01`, `OBJ-03` | `UC-07` | `crates/umh-federation` | Security / Federation | `TC-SEC-FEDER-01`, `TC-COMP-FEDER-01` |

---

### 4.2 Nonfunctional Requirements (`NFR-PERF`, `NFR-RES`, `NFR-SEC`, `NFR-REL`, `NFR-ACC`, `NFR-QA`)

| Req ID | Nonfunctional Metric / Requirement | Priority | Objectives | Target Threshold / Condition | Test Category | Target Verification Test Case(s) |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **`NFR-PERF-001`** | API & Metadata Latency | `MUST` | `OBJ-04`, `OBJ-05` | `p50 ≤ 25 ms`, `p95 ≤ 100 ms` at 50k items | Performance / API | `TC-PERF-API-01` |
| **`NFR-PERF-002`** | FTS5 Search Query Latency | `MUST` | `OBJ-02`, `OBJ-04` | `p95 ≤ 120 ms` across 100k items | Performance / DB | `TC-PERF-FTS-01` |
| **`NFR-PERF-003`** | Direct Play & Remux Startup Latency | `MUST` | `OBJ-02` | `p95 ≤ 1.5s` Direct Play, `≤ 2.5s` Remux | Performance / Streaming | `TC-PERF-STARTUP-01` |
| **`NFR-PERF-004`** | CPU Transcode Startup & Seek Latency | `MUST` | `OBJ-02`, `OBJ-05` | `p95 ≤ 4.0s` start, `≤ 3.0s` seek (≥1.25x real-time) | Performance / Hardware | `TC-PERF-TRANSCODE-01` |
| **`NFR-PERF-005`** | Incremental Indexing Throughput | `MUST` | `OBJ-01`, `OBJ-05` | `≥ 2,000 files/s` walk, `≤ 15s` warm rescan | Performance / Filesystem | `TC-PERF-IDX-01` |
| **`NFR-PERF-006`** | LAN & Relay Transfer Throughput | `MUST` | `OBJ-03`, `OBJ-04` | `≥ 80%` LAN link saturation, `≤ 15%` relay overhead | Performance / Network | `TC-PERF-TRANSFER-01` |
| **`NFR-PERF-007`** | UI Frame Rate & Responsiveness | `MUST` | `OBJ-02` | `≥ 55–60 FPS`, `< 1%` dropped frames, `≤ 50 ms` input | Performance / UI | `TC-PERF-UI-01` |
| **`NFR-RES-001`** | Host RAM Footprint (16 GB Host) | `MUST` | `OBJ-05` | `≤ 80 MB` idle, `≤ 250 MB` active, ceiling `≤ 1.5 GB` | Resource / Telemetry | `TC-RES-RAM-01` |
| **`NFR-RES-002`** | Bounded Queues & Backpressure | `MUST` | `OBJ-05` | `64–1,024` bounded channels; `0` unbounded channels | Concurrency / Code Audit | `TC-RES-QUEUES-01` |
| **`NFR-RES-003`** | Transcode & Background CPU Budget | `MUST` | `OBJ-05` | `≤ 50%` CPU cores for background; max 1–2 CPU transcodes | Resource / Concurrency | `TC-RES-CPU-01` |
| **`NFR-RES-004`** | Ephemeral Cache & Scratch Disk Quotas | `MUST` | `OBJ-05` | `≤ 4 GB` transcode scratch; auto-purge within `≤ 30s` | Resource / Filesystem | `TC-RES-DISK-01` |
| **`NFR-RES-005`** | Podman Developer Storage Budget | `MUST` | `OBJ-05` | Combined container images & caches `≤ 30 GB` | DevOps / Environment | `TC-ENV-PODMAN-01` |
| **`NFR-SEC-001`** | Zero Unauthorized Filesystem Escape | `MUST` | `OBJ-01` | `100%` traversal/symlink attack vectors blocked | Security / Adversarial | `TC-SEC-TRAV-01` |
| **`NFR-SEC-002`** | Cryptographic Algorithm Baseline | `MUST` | `OBJ-01`, `OBJ-03` | TLS 1.3, Argon2id, Ed25519/X25519, AEAD, BLAKE3 | Security / Crypto | `TC-SEC-CRYPTO-01` |
| **`NFR-SEC-003`** | Token, Pairing & Signed URL Lifetimes | `MUST` | `OBJ-01` | Pairing `≤ 5m`, Access `≤ 15m`, Stream `≤ 1h`, Revoke `≤ 2s` | Security / Concurrency | `TC-SEC-TTL-01` |
| **`NFR-SEC-004`** | Rate Limiting & Abuse Prevention | `MUST` | `OBJ-01` | `≤ 5 failed req/min` with bounded memory tables | Security / Stress | `TC-SEC-RATE-01` |
| **`NFR-SEC-005`** | Zero Unconsented External Network Egress | `MUST` | `OBJ-01` | `0` outbound calls with external services disabled | Security / Network | `TC-SEC-EGRESS-01` |
| **`NFR-REL-001`** | Crash & Database Integrity Recovery | `MUST` | `OBJ-01`, `OBJ-05` | Clean restart in `≤ 5s`; `0` corrupted DB rows | Fault-Injection / DB | `TC-REL-CRASH-01` |
| **`NFR-REL-002`** | Hot-Plug & Host Offline Detection | `MUST` | `OBJ-01`, `OBJ-03` | Local `≤ 3s`, Remote `≤ 10s`; non-destructive | Fault-Injection / State | `TC-REL-OFFLINE-01` |
| **`NFR-REL-003`** | Mid-Session Network Tier Failover | `MUST` | `OBJ-03`, `OBJ-04` | Failover `≤ 5s`; `0` duplicate chunk re-transfers | Fault-Injection / Network | `TC-REL-ROAM-01` |
| **`NFR-REL-004`** | Malformed Media & Poison-File Isolation | `MUST` | `OBJ-02`, `OBJ-05` | Timeout `≤ 10s`; `0` process panics | Fault-Injection / Media | `TC-REL-POISON-01` |
| **`NFR-ACC-001`** | WCAG 2.2 AA Accessibility Compliance | `MUST` | `OBJ-02`, `OBJ-04` | Contrast `≥ 4.5:1` / `≥ 3:1`; `100%–200%` text scaling | Accessibility / UI | `TC-ACC-WCAG-01` |
| **`NFR-ACC-002`** | 100% Keyboard & TV D-Pad Operability | `MUST` | `OBJ-02` | `100%` flows operable with keyboard/D-pad remote | Accessibility / TV | `TC-ACC-DPAD-01` |
| **`NFR-ACC-003`** | Complete UI State & Recovery Coverage | `MUST` | `OBJ-02`, `OBJ-04` | `100%` views have loading/empty/error/offline states | UI / Usability | `TC-UI-STATES-01` |
| **`NFR-QA-001`** | Automated Test Coverage Thresholds | `MUST` | Global Contract | `≥ 90%` overall, `≥ 95%` critical security/storage/net | QA / Coverage | `TC-QA-COV-01` |
| **`NFR-QA-002`** | Zero Lint, Static Analysis or High CVEs | `MUST` | Global Contract | `0` warnings/errors across clippy/cargo-deny/analyzers | QA / Static Analysis | `TC-QA-LINT-01` |
| **`NFR-QA-003`** | Standalone Reproducible Artifacts & SBOM | `MUST` | Global Contract | Standalone per-platform builds + CycloneDX/SPDX SBOM | Release / Packaging | `TC-PKG-SBOM-01` |

---

## 5. Required Test Matrix Categories & Acceptance Criteria

The verification of Universal Media Hub spans **14 distinct automated test suites** executing across the project lifecycle:

```
┌────────────────────────────────────────────────────────────────────────┐
│                      UNIVERSAL MEDIA HUB TEST MATRIX                    │
├──────────────────┬──────────────────┬──────────────────┬───────────────┤
│ 1. TC-UNIT-*     │ 2. TC-COMP-*     │ 3. TC-API-*      │ 4. TC-DB-*    │
│ Unit Tests       │ Component Tests  │ Contract / REST  │ SQLx Migr/WAL │
├──────────────────┼──────────────────┼──────────────────┼───────────────┤
│ 5. TC-FS-*       │ 6. TC-SEC-*      │ 7. TC-NET-*      │ 8. TC-STM-*   │
│ Path Containment │ Auth/RBAC Fuzz   │ mDNS/Overlay/Rel │ FFmpeg/HLS/ABR│
├──────────────────┼──────────────────┼──────────────────┼───────────────┤
│ 9. TC-PLAT-*     │ 10. TC-E2E-*     │ 11. TC-ACC-*     │ 12. TC-PERF-* │
│ OS Adapters/D-pad│ Complete Workflw │ WCAG AA / Keybd  │ Criterion/k6  │
├──────────────────┴──────────────────┼──────────────────┴───────────────┤
│ 13. TC-REL-*                        │ 14. TC-PKG-*                     │
│ Fault-Injection / Network Failover  │ Artifacts, SBOM & Clean Install  │
└─────────────────────────────────────┴──────────────────────────────────┘
```

### 5.1 Criteria per Test Category
1. **`TC-UNIT-*` (Unit Testing):** Pure functions, algorithmic parsers (NFO XML, tags, filename tokenizer), crypto primitives (Argon2id, BLAKE3, Ed25519 signatures), URL signature encoders.
2. **`TC-COMP-*` (Component State Testing):** State machines for Storage Roots (7 states), Selective Sync (3-way comparison), Pairing Handshake (7 steps), Playback Decision Cascade (4 stages).
3. **`TC-API-*` (API Contract & Protocol Testing):** Versioned HTTP REST routes, input validation schemas, error format conformity, authenticated WebSocket subscriptions and event broadcast channels.
4. **`TC-DB-*` (Database & Migration Testing):** SQLite WAL mode, schema migrations forward/rollback, FTS5 triggers, backup/restore atomicity, and query plan efficiency.
5. **`TC-FS-*` (Filesystem Containment Testing):** Path canonicalization, `openat2 RESOLVE_BENEATH`, NTFS junction/reparse point rejection, reserved device names (`NUL`, `CON`), atomic staging.
6. **`TC-SEC-*` (Security & Adversarial Testing):** Path-traversal fuzzing (100% rejection per `NFR-SEC-001`), RBAC role boundary enforcement, physical root ceiling, brute-force rate-limiting, and network packet capture verifying zero egress (`NFR-SEC-005`).
7. **`TC-NET-*` (Networking, Discovery & Relay Testing):** mDNS TXT zero-PII salted hashes, mutual TLS 1.3 certificate validation, WireGuard overlay interface routing, and blind encrypted relay forwarding.
8. **`TC-STM-*` (Streaming & FFmpeg Pipeline Testing):** Direct Play HTTP 206 range requests, HLS segment generation, ABR master playlist manifest validity, subtitle track conversions (WebVTT/ASS), and child process lifecycle isolation.
9. **`TC-PLAT-*` (Cross-Platform & Hardware Testing):** Windows Win32 APIs, Linux POSIX APIs, macOS APFS/VideoToolbox, Android SAF/Media3, iOS security-scoped bookmarks/AVPlayer, and Android TV D-pad focus engine.
10. **`TC-E2E-*` (End-to-End Usability Flows):** Complete user journeys: First-Run Bootstrap → Device QR Pairing → Storage Studio Root Pick → Incremental Index → Multi-Device Playback with Resume Marker → Selective Sync Conflict Resolution.
11. **`TC-ACC-*` (Accessibility & UI State Testing):** WCAG 2.2 AA contrast/scaling, keyboard-only traversal without focus traps, TV 5-way D-pad remote operability at 10 feet, and 100% coverage of loading/empty/offline/error states.
12. **`TC-PERF-*` (Performance, Load & Concurrency Testing):** Benchmarks for API latency (`p95 ≤ 100 ms`), FTS5 queries (`p95 ≤ 120 ms`), playback startup (`≤ 1.5s`), indexing walk (`≥ 2,000 files/s`), and 60 FPS UI scrolling.
13. **`TC-REL-*` (Fault-Injection & Chaos Recovery Testing):** Sudden `SIGKILL` crash recovery, local USB unplugging, remote host sleep timeouts, Wi-Fi to cellular roaming failover (`≤ 5s`), and malformed/poison media file quarantine.
14. **`TC-PKG-*` (Packaging, SBOM & Installation Testing):** Independent standalone build verification (Android APK, Windows MSI/EXE, Linux deb/AppImage/tar, macOS DMG, Web container, Android TV APK, Host daemon), CycloneDX/SPDX SBOM generation, license compliance, and clean-machine installation tests.

---

## 6. Verification & Traceability Completeness Audit

| Verification Audit Dimension | Verified Target | Actual Audit Count | Verification Status |
| :--- | :--- | :--- | :--- |
| **Strategic Objectives Traced** | `OBJ-01` through `OBJ-05` (5 total) | 5 Objectives traced to Requirements & Tests | **`100% Complete`** |
| **Primary Use Cases Traced** | `UC-01` through `UC-08` (8 total) | 8 Use Cases mapped to FRs, NFRs & Test Suites | **`100% Complete`** |
| **Functional Requirements Traced** | `FR-HOST`, `FR-IAM`, `FR-STR`, `FR-MED`, `FR-STM`, `FR-NET`, `FR-FIL`, `FR-CLI`, `FR-ADM`, `FR-ADV` | 70 Requirements mapped to Modules & Test Cases | **`100% Complete (70/70)`** |
| **Nonfunctional Requirements Traced** | `NFR-PERF`, `NFR-RES`, `NFR-SEC`, `NFR-REL`, `NFR-ACC`, `NFR-QA` | 27 NFRs mapped to Thresholds & Test Cases | **`100% Complete (27/27)`** |
| **Orphaned Requirements or Tests** | 0 Untraced Requirements / 0 Untraced Test Suites | 0 Orphaned Entities Identified | **`Zero Defect / Zero Orphan`** |
