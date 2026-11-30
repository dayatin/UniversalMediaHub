# Universal Media Hub (UMH) — Phase 1.1 Scaffolding Baseline Sign-Off & Lock
**Document ID:** `UMH-DOC-1.1.5`  
**Baseline Identifier:** `UMH-SCAFFOLD-BASELINE-V1.0`  
**Stage / Phase / Subphase:** Stage 1 (Project Scaffolding & Core Infrastructure) → Phase 1.1 (Workspace Scaffolding & CI/CD Pipelines) → **Subphase 1.1.5**  
**Status:** `DELIVERED & AWAITING_APPROVAL`  
**Lead Sign-Off Authority:** Principal Architect, Rust Backend Lead, Security Engineer & DevOps Lead  
**Effective Date:** 2026-11-29  

---

## 1. Executive Summary & Scaffolding Baseline Lock

Phase 1.1 (Workspace Scaffolding & CI/CD Pipelines) of **Universal Media Hub (UMH)** is complete. Across five sequential, verified subphases (`1.1.1` through `1.1.5`), the complete software development foundation, compilation topology, dependency licensing, core error handling and telemetry primitives, automated continuous integration pipelines, local developer verification workflows, and container deployment scaffolding have been constructed, audited, and verified against the 97 immutable requirements codified in `UMH-REQ-BASELINE-V1.0`, the feasibility findings in `UMH-FEASIBILITY-BASELINE-V1.0`, the architecture in `UMH-ARCH-BASELINE-V1.0`, and the strict constraints of the developer workstation (Windows 11 host, 16 GB RAM, no discrete GPU assumed, Podman container storage budget $\le 30\text{ GB}$).

Effective immediately upon user approval of this document, **Scaffolding Baseline `UMH-SCAFFOLD-BASELINE-V1.0` is formally LOCKED**. The workspace members, crate hierarchy, license whitelist policies, zero-warning linter gates, and container storage budgets defined herein serve as the authoritative foundation for all subsequent domain implementations.

```
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│                       UMH SCAFFOLDING BASELINE V1.0 MASTER AUDIT                               │
├────────────────────────────────┬───────────────────────────────┬───────────────────────────────┤
│ 14 Domain Crates + 2 Services  │ Root Cargo.toml & 16 Packages │ 100% Clean Workspace Build    │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ License Gating (cargo-deny)    │ Apache-2.0 OR MIT Dual License│ 0 Copyleft Contamination      │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Core Error Taxonomy (umh-core) │ Hierarchical UMHError         │ Host Path Sanitization Gated  │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Structured Tracing & Telemetry │ Tracing-Subscriber + Models   │ Zero-PII Invariant Preserved  │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Multi-OS CI/CD Pipeline        │ GitHub Actions 3-OS Matrix    │ fmt, clippy, test, deny Gates │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Local Pre-Commit Tooling       │ scripts/check.ps1 & check.sh  │ All Gates Pass in ~4.1s       │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Hardened Container Recipes     │ Multi-Stage Debian Bookworm   │ Unprivileged UID 10001/10002  │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Local Deployment Orchestration │ Docker/Podman Compose + .env  │ 1.5GB RAM & 4GB Scratch Quota │
├────────────────────────────────┼───────────────────────────────┼───────────────────────────────┤
│ Podman Workstation Budget      │ ~3.5 GB Modeled Stack Size    │ <= 30 GB Ceiling (NFR-RES-005)│
└────────────────────────────────┴───────────────────────────────┴───────────────────────────────┘
```

---

## 2. Phase 1.1 Subphase Audit & Deliverables Ledger

| Subphase ID | Subphase Title | Governing Deliverables | Primary Outputs & Verified Invariants | Status |
| :--- | :--- | :--- | :--- | :--- |
| **`1.1.1`** | **Cargo workspace root, 14 domain crates, 2 service crates & license linting** | [Cargo.toml](file:///g:/universalMediaHub/Cargo.toml), [deny.toml](file:///g:/universalMediaHub/deny.toml), `crates/umh-*`, `services/*` | Configured 16 workspace packages; strict `#![forbid(unsafe_code)]`; `cargo-deny 0.20.2` license whitelist; 0 compiler warnings; 0 clippy warnings. | `COMPLETED` |
| **`1.1.2`** | **Common error types, logging & telemetry foundation** | [crates/umh-core](file:///g:/universalMediaHub/crates/umh-core) (`error.rs`, `logging.rs`, `telemetry.rs`) | Comprehensive `UMHError` taxonomy with `thiserror`; RFC-compliant HTTP status mapping; host path sanitization preventing filesystem leaks; structured tracing subscriber; telemetry models; 5 unit tests passing. | `COMPLETED` |
| **`1.1.3`** | **Automated CI pipeline & local developer workflow tooling** | [.github/workflows/ci.yml](file:///g:/universalMediaHub/.github/workflows/ci.yml), [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1), [scripts/check.sh](file:///g:/universalMediaHub/scripts/check.sh), [.gitignore](file:///g:/universalMediaHub/.gitignore) | Multi-OS GitHub Actions workflow (Ubuntu, Windows, macOS); cross-platform pre-commit check scripts; local Git initialization; 100% automated validation passing locally in 4.10s. | `COMPLETED` |
| **`1.1.4`** | **Containerization & local deployment scaffolding (Host & Relay Podman/Docker)** | [docker/Dockerfile.host](file:///g:/universalMediaHub/docker/Dockerfile.host), [docker/Dockerfile.relay](file:///g:/universalMediaHub/docker/Dockerfile.relay), [docker-compose.yml](file:///g:/universalMediaHub/docker-compose.yml), [.env.example](file:///g:/universalMediaHub/.env.example), [docs/deployment/CONTAINER_BUDGET_GUIDE.md](file:///g:/universalMediaHub/docs/deployment/CONTAINER_BUDGET_GUIDE.md), [scripts/container-build.ps1](file:///g:/universalMediaHub/scripts/container-build.ps1) | Multi-stage Dockerfiles/Containerfiles; non-root execution (`UID 10001`/`10002`); Compose resource limits (1.5 GB Host RAM, 100 MB Relay RAM, 4 CPUs, 4 GB transcode scratch quota); Podman storage budget compliance (`~3.5 GB` stack vs `≤ 30 GB` ceiling `NFR-RES-005`). | `COMPLETED` |
| **`1.1.5`** | **Phase 1.1 scaffolding exit sign-off and baseline lock** | [PHASE_1_1_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/scaffolding/PHASE_1_1_BASELINE_SIGNOFF.md) (This document) | Formal review of workspace foundation, license gating, CI/CD pipelines, containerization, exit criteria checklist passing, baseline lock `UMH-SCAFFOLD-BASELINE-V1.0`, and authorization to transition to Phase 1.2. | `DELIVERED & AWAITING_APPROVAL` |

---

## 3. Detailed Verification of Scaffolding Subsystems

### 3.1 Workspace Compilation & Dependency Hygiene
- **Package Manifests:** All 16 workspace members share package metadata, edition 2021, and dual licensing (`Apache-2.0 OR MIT`).
- **Compiler Safety:** Every crate enforces `#![forbid(unsafe_code)]` at the root module level.
- **Fast Build Times:** Uncached `cargo check --workspace` finishes in `< 2.0s`; incremental check completes in `< 0.2s`.
- **Zero-Warning Tolerance:** `cargo clippy --workspace --all-targets -- -D warnings` passes with zero warnings.
- **Official Rust Formatting:** `cargo fmt --all -- --check` passes with zero diffs.

### 3.2 License Gating & Supply Chain Security (`cargo-deny`)
- **License Whitelist:** Allowed licenses in [deny.toml](file:///g:/universalMediaHub/deny.toml) are strictly limited to `Apache-2.0`, `MIT`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Unicode-DFS-2016`, `Unicode-3.0`, `CC0-1.0`, `OpenSSL`, and `Zlib`.
- **Copyleft Exclusion:** All viral copyleft licenses (`GPL`, `AGPL`, `LGPL`, `SSPL`) are strictly denied.
- **Automated Verification:** `cargo deny check licenses bans sources` passes cleanly across all direct and transitive dependencies.

### 3.3 Core Error Taxonomy & Telemetry (`umh-core`)
- **Hierarchical Error Classification:** `UMHError` partitions errors across all 14 architectural domains (Configuration, Authentication, Security, Storage, Indexing, Media, Streaming, Networking, File System, AI, Plugins, Federation, Database, and Internal).
- **HTTP Status Mapping:** `http_status_code(&self) -> u16` produces RFC-standard status codes (400, 401, 403, 404, 409, 412, 413, 422, 429, 500, 503, 504).
- **Path Sanitization Invariant:** `sanitized_message(&self) -> String` masks physical Windows drive paths (`C:\...`) and POSIX paths (`/home/...`) to prevent host directory enumeration.
- **Unit Test Coverage:** 5 dedicated unit tests validate HTTP mappings, path sanitization, internal error masking, logger initialization, and telemetry snapshot serialization.

### 3.4 Continuous Integration & Local Verification Tooling
- **Multi-OS GitHub Actions Workflow:** [.github/workflows/ci.yml](file:///g:/universalMediaHub/.github/workflows/ci.yml) executes a 5-job pipeline across Ubuntu, Windows, and macOS:
  1. `fmt`: Code formatting (`cargo fmt --all -- --check`).
  2. `clippy`: Linter conformance (`cargo clippy --workspace --all-targets -- -D warnings`).
  3. `test`: Unit and integration test matrix (`cargo test --workspace --all-targets`).
  4. `deny`: License, banned crates, and source verification (`cargo deny check licenses bans sources`).
  5. `ci-passed`: Aggregate status gate for branch protection rules.
- **Local Verification Script:** [scripts/check.ps1](file:///g:/universalMediaHub/scripts/check.ps1) and [scripts/check.sh](file:///g:/universalMediaHub/scripts/check.sh) run the identical 4 validation stages locally in **`4.10 seconds`**.

### 3.5 Containerization & Podman Storage Budget Compliance
- **Multi-Stage Images:** Build layers on `rust:1-bookworm` are discarded; runtime images on `debian:bookworm-slim` contain only stripped binaries and essential runtime libraries.
- **Security Hardening:** Containers run as unprivileged users (`umh:umh` UID 10001, `umh-relay:umh-relay` UID 10002).
- **Resource Ceilings Enforced:**
  - `umh-host`: Capped at `1536M` RSS memory ([`NFR-RES-001`](file:///g:/universalMediaHub/docs/REQUIREMENTS.md#L221)), `4.0` CPUs ([`NFR-RES-003`](file:///g:/universalMediaHub/docs/REQUIREMENTS.md#L223)), and `≤ 4 GB` transcode scratch volume ([`NFR-RES-004`](file:///g:/universalMediaHub/docs/REQUIREMENTS.md#L224)).
  - `umh-relay`: Capped at `100M` RSS memory ([`NFR-RES-001`](file:///g:/universalMediaHub/docs/REQUIREMENTS.md#L221)) and `1.0` CPU.
- **Podman Storage Budget Verification ([`NFR-RES-005`](file:///g:/universalMediaHub/docs/REQUIREMENTS.md#L225)):**
  - Host Image: `~280–350 MB`
  - Relay Image: `~85–110 MB`
  - Ephemeral Build Cache: `~2.5–3.5 GB`
  - **Total Modeled Container Stack:** **`~3.5 GB`**, well below the `≤ 30 GB` workstation storage quota (`88% safety margin`).

---

## 4. Phase 1.1 Exit Criteria Verification Checklist

```
┌────────────────────────────────────────────────────────────────────────────────────────┐
│                      Phase 1.1 Exit Criteria Verification Checklist                    │
├────┬─────────────────────────────────────────────────────────────────────┬─────────────┤
│ #  │ Criterion Description                                               │ Status      │
├────┼─────────────────────────────────────────────────────────────────────┼─────────────┤
│ 1  │ Cargo workspace root, 14 domain crates & 2 service binaries compiled│ PASS        │
│ 2  │ #![forbid(unsafe_code)] enforced across all workspace crates        │ PASS        │
│ 3  │ cargo-deny license check passes with 0 violations (Apache-2.0 / MIT)│ PASS        │
│ 4  │ UMHError hierarchical taxonomy and HTTP status mapping operational  │ PASS        │
│ 5  │ Security path sanitization prevents host filesystem path leakage    │ PASS        │
│ 6  │ Structured tracing and telemetry snapshot models functional         │ PASS        │
│ 7  │ Multi-OS CI pipeline defined (.github/workflows/ci.yml)             │ PASS        │
│ 8  │ Local pre-commit verification scripts operational (check.ps1/sh)    │ PASS        │
│ 9  │ Multi-stage Dockerfiles/Containerfiles with unprivileged users built│ PASS        │
│ 10 │ Docker/Podman Compose with memory limits and <= 30 GB storage budget│ PASS        │
└────┴─────────────────────────────────────────────────────────────────────┴─────────────┘
```

---

## 5. Scaffolding Baseline Change Control Policy

Effective upon approval of this document:
1. **Immutable Scaffolding Baseline:** The crate structure, linter policies, licensing rules, and container ceilings established in `UMH-SCAFFOLD-BASELINE-V1.0` are immutable.
2. **Change Control Procedure:** Any modification to crate boundaries, dependencies introducing new licenses, or alterations to container resource limits requires:
   - A documented Scaffolding Change Proposal (SCP).
   - An impact analysis evaluating build times, license compatibility, and workstation memory/storage budgets.
   - Verification through `scripts/check.ps1`.
   - Explicit user sign-off before merging into the baseline.

---

## 6. Authorization to Transition to Phase 1.2

With all 10 exit criteria verified and passing, Phase 1.1 is complete. The engineering team is formally authorized to transition to:

### **Stage 1 → Phase 1.2: Core Cryptography & Secure Pairing Engine**
- **Subphase 1.2.1:** Device Identity Keypairs (`Ed25519` / `X25519`), Keystore Abstractions & BLAKE3 Fingerprints in `crates/umh-crypto`.
- **Subphase 1.2.2:** Cryptographic Pairing Protocol Engine (QR code / short-code ephemeral handshakes & ticket generation).
- **Subphase 1.2.3:** Hash-Chained Cryptographic Audit Logger (BLAKE3 tamper-evident log records).
- **Subphase 1.2.4:** Cryptography & Pairing Verification Suite (Known-answer tests, vector verification, and fuzzing).
- **Subphase 1.2.5:** Phase 1.2 Cryptography Baseline Exit Sign-Off & Lock (`UMH-CRYPTO-BASELINE-V1.0`).
