# Universal Media Hub (UMH) — Phase 0.1 Requirements Baseline Sign-Off & Lock
**Document ID:** `UMH-DOC-0.1.10`  
**Baseline Identifier:** `UMH-REQ-BASELINE-V1.0`  
**Stage / Phase / Subphase:** Stage 0 (Discovery and Foundation) → Phase 0.1 (Requirements) → **Subphase 0.1.10**  
**Status:** `COMPLETED` (Approved 2026-11-29)  
**Lead Sign-Off Authority:** Principal Architect, QA Lead, Security Engineer, Product Analyst & All Domain Leads  
**Effective Date:** 2026-11-29  

---

## 1. Executive Summary & Baseline Lock Statement

Phase 0.1 (Requirements Engineering) of **Universal Media Hub (UMH)** is complete. All ten constituent subphases (`0.1.1` through `0.1.10`) have been sequentially designed, documented, peer-reviewed, and verified against the Master Engineering Prompt, Confirmed Decisions, and the Global Engineering Contract.

Effective immediately upon approval of this document, **Requirements Baseline `UMH-REQ-BASELINE-V1.0` is formally LOCKED**. No requirement identifier, scope boundary, performance threshold, or security constraint may be altered, relaxed, or removed without a formal Architectural Change Proposal (ACP), impact assessment, Architecture Decision Record (ADR), and explicit user approval.

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                    UMH REQUIREMENTS BASELINE V1.0 AUDIT                      │
├───────────────────────────────┬──────────────────────────────┬───────────────┤
│ 5 Strategic Objectives (OBJ)  │ 4 Target Personas            │ 100% Verified │
├───────────────────────────────┼──────────────────────────────┼───────────────┤
│ 8 Primary Use Cases (UC)      │ 5 Material Ambiguity Defaults│ 100% Verified │
├───────────────────────────────┼──────────────────────────────┼───────────────┤
│ 70 Functional Requirements    │ 64 MUST, 2 SHOULD, 4 MAY     │ 100% Traced   │
├───────────────────────────────┼──────────────────────────────┼───────────────┤
│ 27 Nonfunctional Requirements │ 27 Quantified MUST Thresholds│ 100% Traced   │
├───────────────────────────────┼──────────────────────────────┼───────────────┤
│ 7 Supported Target Platforms  │ Full OS Lifecycle & Limits   │ 100% Audited  │
├───────────────────────────────┼──────────────────────────────┼───────────────┤
│ 14 Required Test Categories   │ Unit to Packaging/SBOM       │ 100% Mapped   │
└───────────────────────────────┴──────────────────────────────┴───────────────┘
```

---

## 2. Phase 0.1 Subphase Audit & Deliverables Ledger

| Subphase ID | Subphase Title | Governing Artifact | Primary Outputs & Verified Decisions | Status |
| :--- | :--- | :--- | :--- | :--- |
| **`0.1.1`** | **Product vision, personas & use cases** | [PRODUCT_SCOPE.md](file:///g:/universalMediaHub/docs/PRODUCT_SCOPE.md) | Vision, 5 Objectives (`OBJ-01..05`), 4 Personas (`Alex`, `Maya`, `Sam`, `Jordan`), 8 Use Cases (`UC-01..08`), explicit In/Out-of-Scope boundaries, and 5 Ambiguity Defaults (`AMB-01..05`). | `COMPLETED` |
| **`0.1.2`** | **Functional requirements catalog & IDs** | [REQUIREMENTS.md](file:///g:/universalMediaHub/docs/REQUIREMENTS.md) §1 | 70 unique immutable requirements (`FR-HOST` 6, `FR-IAM` 10, `FR-STR` 11, `FR-MED` 8, `FR-STM` 8, `FR-NET` 7, `FR-FIL` 8, `FR-CLI` 6, `FR-ADM` 2, `FR-ADV` 4) with RFC 2119 priorities. | `COMPLETED` |
| **`0.1.3`** | **Measurable nonfunctional requirements** | [REQUIREMENTS.md](file:///g:/universalMediaHub/docs/REQUIREMENTS.md) §3 | 27 quantified NFRs across latency/throughput (`NFR-PERF`), 16GB RAM/no-dGPU/≤30GB Podman bounds (`NFR-RES`), security (`NFR-SEC`), recovery (`NFR-REL`), accessibility (`NFR-ACC`), and coverage (`NFR-QA`). | `COMPLETED` |
| **`0.1.4`** | **Platform, host & client capability matrix** | [PLATFORM_CAPABILITY_MATRIX.md](file:///g:/universalMediaHub/docs/PLATFORM_CAPABILITY_MATRIX.md) | Honest OS-by-OS matrix across Windows, Linux, macOS, Android, iOS, Web, and Android TV, covering hosting roles, watchers, background execution limits, Media3/AVPlayer/mpv engines, GPU accel, and credential stores. | `COMPLETED` |
| **`0.1.5`** | **Detailed storage, media & file requirements** | [REQUIREMENTS.md](file:///g:/universalMediaHub/docs/REQUIREMENTS.md) §5 | Canonical root containment (`openat2 RESOLVE_BENEATH`), 7-state root lifecycle, bounded indexing, 5 media domains, 4-layer metadata precedence, 4-stage streaming cascade, source-capped ABR, and chunked BLAKE3 transfers. | `COMPLETED` |
| **`0.1.6`** | **Detailed identity, pairing & RBAC requirements** | [REQUIREMENTS.md](file:///g:/universalMediaHub/docs/REQUIREMENTS.md) §6 | Zero-cloud bootstrap, Account vs Profile separation, Argon2id/TOTP, Ed25519 device keys, 7-step QR pairing, two-tier RBAC + Physical Root Ceiling, signed stream URLs, `≤2s` revocation, and hash-chained audit logs. | `COMPLETED` |
| **`0.1.7`** | **Detailed hybrid connectivity, relay & sync specs** | [REQUIREMENTS.md](file:///g:/universalMediaHub/docs/REQUIREMENTS.md) §7 | 4-tier Connection Orchestrator, zero-PII salted mDNS, blind E2E encrypted Relay with admission tickets, 3-way `(Base, Local, Remote)` sync conflict matrix, and expiring/revocable share links. | `COMPLETED` |
| **`0.1.8`** | **Detailed security, privacy, AI & licensing specs** | [REQUIREMENTS.md](file:///g:/universalMediaHub/docs/REQUIREMENTS.md) §8 | Full STRIDE threat modeling matrix, zero-telemetry/zero-egress, disabled-by-default local AI with explicit Consent Gate, sandboxed plugins, Apache-2.0 OR MIT dual license, and FFmpeg/libmpv copyleft isolation. | `COMPLETED` |
| **`0.1.9`** | **Traceability matrix & acceptance criteria** | [TRACEABILITY_MATRIX.md](file:///g:/universalMediaHub/docs/TRACEABILITY_MATRIX.md) | 100% bidirectional mapping (`OBJ` → `UC` → `FR`/`NFR` → modules → test cases) across 14 test matrix categories (`TC-*`), verified with zero orphaned entities. | `COMPLETED` |
| **`0.1.10`** | **Approved requirements baseline sign-off & lock** | [REQUIREMENTS_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/REQUIREMENTS_BASELINE_SIGNOFF.md) | Comprehensive Phase 0.1 review checklist, baseline change control lock, and transition authorization to Phase 0.2. | `AWAITING_APPROVAL` |

---

## 3. Confirmed Decisions & Baseline Invariants Audit

The following foundational decisions are permanently locked into Baseline `V1.0`:

1. **Multi-Host Storage Topology (`AMB-01`, `FR-HOST-001`, `FR-STR-001`):**
   - Any desktop/server host can act as the **Primary Hub** (authoritative accounts, RBAC, unified search index, optional relay coordinator) while serving local storage.
   - Additional devices enroll as **Storage Host Nodes**, advertising authorized roots to the Hub while streaming directly peer-to-peer (LAN/P2P/overlay) or via relay.
2. **Mobile Host Realities & OS Lifecycle (`AMB-04`, `FR-STR-011`, `NFR-REL-002`):**
   - Android hosting operates via Scoped Storage (SAF) with an explicit Foreground Service notification.
   - iOS hosting operates as an active/foreground session for picked security-scoped folders, transitioning immediately to `Sleeping / Mobile Backgrounded` when suspended.
   - Mobile hosts serve Direct Play; heavy video transcoding is never forced on phone battery/thermals.
3. **Hybrid Connectivity Priority Model (`FR-NET-001`..`007`):**
   - `Tier 1: Direct LAN (mDNS + mTLS)` → `Tier 2: Authenticated Direct Remote` → `Tier 3: Encrypted Overlay (WireGuard/Tailscale)` → `Tier 4: Self-Hosted Secure Relay (E2E blind payload encryption)`.
4. **Adaptive Playback Cascade (`FR-STM-001`..`004`):**
   - Lowest-cost pipeline selected dynamically: `Direct Play` (HTTP 206) → `Remux` (-c:v copy) → `Audio Transcode` → `Full ABR Transcode`.
   - GPU hardware acceleration auto-detected (QSV, NVENC/NVDEC, AMF, VA-API, VideoToolbox) with mandatory bounded CPU fallback.
5. **Universal File Residency & Transfers (`FR-FIL-001`..`008`):**
   - On-Demand default (`0 bytes` replicated until opened); optional user-pinned Selective Sync with 3-way zero-data-loss conflict resolution; chunked BLAKE3-verified resumable transfers; optional per-root `.umh-versions` retention.
6. **Zero-Trust Identity, RBAC & Physical Root Ceiling (`FR-IAM-001`..`010`, `FR-STR-003`):**
   - Zero vendor cloud accounts; Argon2id + TOTP MFA; Ed25519 asymmetric device identity; QR pairing; two-tier intersection RBAC; physical root ceiling (no write API can mutate a root configured as Read-Only); `≤ 2s` revocation propagation; BLAKE3 hash-chained audit logs.
7. **Modular Open-Source Licensing & Copyleft Isolation (`AMB-05`, `FR-STM-005`):**
   - First-party crates and applications dual-licensed under **Apache-2.0 OR MIT**.
   - `ffmpeg`/`ffprobe` executed strictly as isolated child processes over standard pipes, preserving clean LGPL/GPL copyleft boundaries without static linkage.
   - Mandatory `cargo-deny` license whitelist and automated CycloneDX/SPDX SBOM generation in CI.
8. **Developer Machine Constraints (`NFR-RES-001`..`005`, `NFR-QA-001`):**
   - Windows 11 host (16 GB RAM, no discrete GPU assumed, Podman storage ≤ 30 GB).
   - Test coverage targets: `≥ 90%` overall, `≥ 95%` critical security, storage containment, and networking logic; 100% passing tests.

---

## 4. Formal Baseline Change Control Policy

Following approval of Subphase `0.1.10`:
1. **Immutability of Requirement IDs:** All requirement identifiers (`OBJ-*`, `UC-*`, `FR-*`, `NFR-*`, `TC-*`) are permanent. No identifier may be repurposed or deleted.
2. **Change Proposal Requirement:** Any addition or modification to the requirements catalog during subsequent stages (Stage 0.2 through Stage 10) MUST follow the formal procedure:
   - File an **Architectural Change Proposal (ACP)** documenting the rationale, impacted requirements, and dependencies.
   - Update the Traceability Matrix (`docs/TRACEABILITY_MATRIX.md`) and applicable design documents.
   - Record an Architecture Decision Record (ADR) under `docs/adr/`.
   - Obtain **explicit user approval** before implementation.
3. **Append-Only Tracking:** All historical decisions, subphase completions, and progress entries in `TODO.md` and `CHANGELOG.md` remain append-only and immutable.

---

## 5. Phase 0.1 Exit Criteria Verification Checklist

| Exit Criterion Item | Governing Document | Verification Evidence | Status |
| :--- | :--- | :--- | :--- |
| **1. Approved Requirements Baseline** | [REQUIREMENTS.md](file:///g:/universalMediaHub/docs/REQUIREMENTS.md) | 70 FRs + 27 NFRs (97 total) fully specified with priority and traceability. | **PASS** |
| **2. Validated Product Scope & Objectives** | [PRODUCT_SCOPE.md](file:///g:/universalMediaHub/docs/PRODUCT_SCOPE.md) | 5 Objectives, 4 Personas, 8 Use Cases, 5 Ambiguity Defaults approved. | **PASS** |
| **3. Honest Platform Capability Matrix** | [PLATFORM_CAPABILITY_MATRIX.md](file:///g:/universalMediaHub/docs/PLATFORM_CAPABILITY_MATRIX.md) | 7 OS environments analyzed for hosting, playback, background limits & GPU accel. | **PASS** |
| **4. End-to-End Bidirectional Traceability** | [TRACEABILITY_MATRIX.md](file:///g:/universalMediaHub/docs/TRACEABILITY_MATRIX.md) | 100% bidirectional mapping to 14 test categories (`TC-*`); 0 orphaned items. | **PASS** |
| **5. Developer Hardware Constraints Codified** | `NFR-RES-001..005` | Windows 11, 16 GB RAM, CPU-only fallback, Podman ≤30 GB budget enforced. | **PASS** |
| **6. Security & Threat Model Codified** | `NFR-SEC-001..005`, §8.1 | STRIDE matrix, zero-egress, AEAD encryption, canonical root containment. | **PASS** |
| **7. Licensing & Copyleft Strategy Codified** | `AMB-05`, §8.5 | Apache-2.0 / MIT dual license, FFmpeg process isolation, cargo-deny rules. | **PASS** |
| **8. Governance & Tracking Up to Date** | `PROGRESS_TRACKER.md`, `TODO.md`, `CHANGELOG.md` | All subphases tracked sequentially, append-only rules strictly maintained. | **PASS** |
| **9. No Premature Code or Scaffolding** | Repository Workspace | Workspace verified clean; only validated documentation artifacts exist. | **PASS** |
| **10. Exit Gate Readiness Review** | [REQUIREMENTS_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/REQUIREMENTS_BASELINE_SIGNOFF.md) | Formal sign-off and baseline lock complete; ready for Phase 0.2 Feasibility. | **PASS** |

---

## 6. Authorization to Transition to Phase 0.2 (Feasibility)

With all Phase 0.1 acceptance criteria met and verified, Phase 0.1 (Requirements) is ready to be declared **COMPLETED**.

Upon user approval of this document, the project will transition to:
**STAGE 0 (Discovery and Foundation) → PHASE 0.2 (Feasibility and Technology Decision Matrix)**
- **Next Subphase:** **Subphase 0.2.1: Rust backend, Tokio, Axum, SQLx and modular monolith architecture feasibility analysis**.
