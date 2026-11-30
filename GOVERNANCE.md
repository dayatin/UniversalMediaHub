# Universal Media Hub (UMH) — Open Source Governance Model

The Universal Media Hub (UMH) project is dedicated to building an enterprise-grade, production-hardened, self-hosted personal media streaming and universal remote file-access platform.

This document describes how the project is governed, how leadership decisions are made, how roles and responsibilities are delegated, and how architectural baselines are established and preserved.

---

## 1. Foundational Core Invariants

The project operates under four inviolable technical invariants that cannot be altered or superseded without unanimous approval by the Project Steering Committee:

1. **Zero-Trust Security & Zero Default Host Privilege:** All components, plugins, federation links, and remote clients are authenticated, authorized, and sandboxed with least privilege.
2. **Absolute User Data Sovereignty:** UMH is self-hosted. User data, credentials, encryption keys, and telemetry never leave the user's infrastructure without explicit, unskippable, audited consent.
3. **Local-First & Offline Resilience:** Hubs and clients must remain fully functional on local area networks (LANs) without requiring active internet connectivity or third-party cloud intermediaries.
4. **Zero-Mocking & Verifiable Production Code:** No mock implementations, fake interfaces, dead controls, or hardcoded sample datasets are permitted in production paths.

---

## 2. Leadership Structure & Roles

### 2.1 Project Steering Committee (PSC)
The Project Steering Committee oversees overall strategic roadmap alignment, architectural governance, project licensing, and final dispute resolution.
- **Responsibilities:**
  - Approving formal Architectural Decision Records (ADRs) and project-wide RFCs.
  - Ensuring adherence to core project invariants and nonfunctional requirements.
  - Resolving cross-subsystem deadlocks and maintaining baseline integrity.
  - Appointing and retiring subsystem maintainers.

### 2.2 Subsystem Maintainers (Area Leads)
Maintainers are trusted technical leaders responsible for specific crates and subsystems:

| Subsystem Domain | Primary Repositories / Crates | Scope of Authority |
|---|---|---|
| **Core, Crypto & Security** | `crates/umh-core`, `umh-crypto`, `umh-security`, `umh-identity` | Cryptographic primitives, device pairing, RBAC, audit logging, zeroization |
| **Storage & Governance** | `crates/umh-storage`, `umh-files`, `umh-indexing` | Storage roots, bit-rot scrubber, deduplication, tiering, chunked transfers |
| **Media & Streaming** | `crates/umh-media`, `umh-streaming` | Playback cascade, FFmpeg supervisor, HLS transcode, audio downmixing |
| **Networking & Federation** | `crates/umh-networking`, `umh-federation`, `services/relay` | 4-tier orchestrator, relay cluster pool, bilateral federation, mDNS |
| **API & Developer SDKs** | `crates/umh-api`, `umh-sdk`, `umh-pdk`, `packages/*`, `crates/umh-cli` | Axum routes, OpenAPI 3.1, TypeScript/Python SDKs, Wasm PDK, CLI |
| **Client Applications** | `apps/web`, `apps/desktop`, `apps/mobile`, `apps/tv` | SvelteKit web client, Flutter native bridges, Android TV Leanback D-pad |

- **Responsibilities:**
  - Reviewing and approving pull requests within their subsystem.
  - Enforcing zero-warning linter policies (`clippy -D warnings`, `cargo fmt`, `tsc --noEmit`).
  - Maintaining subsystem test coverage at $\ge 90\%$ overall and $\ge 95\%$ on critical security/storage paths.
  - Triage and remediation of subsystem bugs and performance regressions.

### 2.3 Contributors
Contributors are community members who submit pull requests, author documentation, report issues, design features, or translate interface catalogs.
- Contributors earn maintainer nomination through sustained, high-quality technical contributions, rigorous review participation, and adherence to the Code of Conduct.

---

## 3. Decision-Making & RFC Process

The project adheres to a **Consensus-Seeking Model**:

```
┌────────────────────────────────────────────────────────┐
│                   Proposal or PR                       │
└──────────────────────────┬─────────────────────────────┘
                           │
             Is it a major architectural change,         
             protocol update, or public API break?       
            /                                    \
          YES                                     NO
          /                                        \
┌───────────────────────┐              ┌────────────────────────┐
│ Formal RFC Submission │              │ Standard Pull Request  │
│ - docs/rfcs/XXXX      │              │ - 1 Maintainer Review  │
│ - 14-day comment period│              │ - Passing CI Gates     │
└──────────┬────────────┘              └───────────┬────────────┘
           │                                       │
     Consensus Reached                       Merge Approved
     (or 2/3 PSC Vote)                             │
           │                                       ▼
     Merge & Implement                   Integrated to Main
```

### 3.1 Standard PRs (Lazy Consensus)
- Routine bug fixes, internal refactorings, test additions, and documentation improvements require **one Maintainer approval** and **100% green CI gates** (`scripts/check.ps1`).
- If no objections are raised within 48 hours, the PR is merged under lazy consensus.

### 3.2 Formal RFCs (Request for Comments)
A formal RFC (following [`docs/rfcs/RFC_TEMPLATE.md`](file:///g:/universalMediaHub/docs/rfcs/RFC_TEMPLATE.md)) is mandatory for:
- Introducing a new workspace crate or service daemon.
- Modifying cryptographic protocols, wire formats, or pairing state machines.
- Altering the WebAssembly PDK host ABI or capability permission matrix.
- Breaking public REST API contracts or OpenAPI 3.1 schemas.
- Adding third-party external dependencies (must comply with `deny.toml`).

---

## 4. Release Engineering & Baseline Locks

All releases adhere strictly to **Semantic Versioning 2.0.0** (`MAJOR.MINOR.PATCH`):
- **MAJOR:** Incompatible public API or wire-protocol modifications approved via PSC RFC.
- **MINOR:** Backward-compatible functionality additions, performance enhancements, or new client platforms.
- **PATCH:** Backward-compatible bug fixes, security remediations, and documentation updates.

### Baseline Lock Invariant
No phase or major milestone is considered complete without a formal signed-off baseline artifact (e.g., `UMH-PROD-OPS-BASELINE-V1.0`, `UMH-DEV-ECO-BASELINE-V1.0`, `UMH-GOV-BASELINE-V1.0`). Baseline locks codify that:
1. Every subphase deliverable is verified against test evidence.
2. Automated pre-commit verification (`scripts/check.ps1`) passes with zero warnings or test failures.
3. Ledgers (`TODO.md`, `CHANGELOG.md`, `PROGRESS_TRACKER.md`) are updated with immutable append-only history.

---

## 5. Amendments to this Governance Model

Amendments to this document require a formal RFC approved by a **two-thirds majority** of the Project Steering Committee.
