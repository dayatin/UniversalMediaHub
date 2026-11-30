# Phase 3.1 WebAssembly Plugin Sandbox, Extensibility & Third-Party Integrations — Baseline Sign-Off

**Baseline Identifier:** `UMH-PLUGIN-BASELINE-V1.0`  
**Phase:** Stage 3 / Phase 3.1  
**Lead Roles:** Extensibility Lead, Systems Security Architect, Principal Architect  
**Status:** `COMPLETED`  
**Date:** 2026-11-30  

---

## 1. Executive Summary

Phase 3.1 establishes the production-grade, capability-sandboxed WebAssembly extensibility subsystem for Universal Media Hub (`FR-ADV-003`, `ADR-015`). The subsystem executes third-party and custom extensions—such as media metadata scrapers and external notification dispatchers—within strict hardware-enforced and runtime-enforced security boundaries. 

Backed by the `wasmtime` JIT/interpreter execution engine (`crates/umh-plugins`), the platform isolates memory, limits CPU execution fuel, intercepts forbidden host operations, monitors instance health via an automated supervisor, and quarantines misbehaving plugins without risking host daemon stability or privacy.

---

## 2. Subphase Delivery Audit (`3.1.1` – `3.1.10`)

| Subphase | Name | Core Deliverables & Artifacts | Status |
| :--- | :--- | :--- | :--- |
| **`3.1.1`** | **Wasmtime Runtime Embedding & Resource Capping** | [runtime.rs](file:///g:/universalMediaHub/crates/umh-plugins/src/runtime.rs), [config.rs](file:///g:/universalMediaHub/crates/umh-plugins/src/config.rs) | `COMPLETED` |
| | | Embedded Wasmtime engine with Cranelift compilation, linear memory ceiling (64 MiB hard cap via `ResourceLimiter`), instruction fuel quota (`1,000,000,000` units / ~2.0s CPU budget), and deterministic trap handling. | |
| **`3.1.2`** | **WebAssembly Interface Definitions & Host ABI** | [abi.rs](file:///g:/universalMediaHub/crates/umh-plugins/src/abi.rs) | `COMPLETED` |
| | | Defined data transfer structures (`ScrapeRequest`, `ScrapedMetadata`, `NotificationEvent`, `PluginHttpRequest`, `PluginHttpResponse`) and sandboxed host imports (`host_log`, `host_scratch_get`, `host_scratch_set`, `host_http_fetch`). | |
| **`3.1.3`** | **Capability-Based Security Manifest Validator** | [manifest.rs](file:///g:/universalMediaHub/crates/umh-plugins/src/manifest.rs), [capability.rs](file:///g:/universalMediaHub/crates/umh-plugins/src/capability.rs) | `COMPLETED` |
| | | Declarative JSON manifest schema (`plugin.manifest.json`), SHA-256 binary integrity checking, fine-grained capability grants (`media:read_metadata`, `storage:scratch_read_write`, `notification:dispatch`, `network:outbound:<domain>`), explicit rejection of wildcards (`*`) and loopback/private subnets. | |
| **`3.1.4`** | **Panic Isolation & Quarantine Supervisor** | [supervisor.rs](file:///g:/universalMediaHub/crates/umh-plugins/src/supervisor.rs) | `COMPLETED` |
| | | Engineered `PluginSupervisor` tracking per-plugin invocation history, consecutive trap counters, automated transition to `Quarantined` on threshold breach (3 consecutive traps), cooldown period enforcement, and administrative manual reset. | |
| **`3.1.5`** | **Dynamic Plugin Lifecycle Manager** | [manager.rs](file:///g:/universalMediaHub/crates/umh-plugins/src/manager.rs) | `COMPLETED` |
| | | Thread-safe `PluginManager` coordinating concurrent plugin loading, enabling, disabling, unloading, status reporting, and typed invocation abstractions (`scrape_metadata`, `dispatch_notification`). | |
| **`3.1.6`** | **Reference Metadata Scraper Plugin** | [reference.rs](file:///g:/universalMediaHub/crates/umh-plugins/src/reference.rs) | `COMPLETED` |
| | | Built reference TMDb metadata scraper (`org.universalmediahub.scraper.tmdb`) compiled via WebAssembly Text (`wat`), validating capability-scoped metadata generation and artwork retrieval. | |
| **`3.1.7`** | **Reference Notification Sink Plugin** | [reference.rs](file:///g:/universalMediaHub/crates/umh-plugins/src/reference.rs) | `COMPLETED` |
| | | Built reference Discord notification sink (`org.universalmediahub.notification.discord`) with embed formatting, severity color encoding (`Info` blue, `Warning` amber, `Critical` red), and outbound HTTP submission. | |
| **`3.1.8`** | **Security Violation & Resource Exhaustion Drills** | [plugin_sandbox_tests.rs](file:///g:/universalMediaHub/crates/umh-plugins/tests/plugin_sandbox_tests.rs) | `COMPLETED` |
| | | Executed automated live drills: (1) Infinite loop terminated via fuel exhaustion without blocking host thread; (2) 125 MiB greedy allocation rejected by linear memory limiter; (3) Unauthorized HTTP fetch rejected with `-403 Forbidden`; (4) Repeated execution traps trigger automatic supervisor quarantine. | |
| **`3.1.9`** | **Comprehensive Unit & Integration Test Suite** | [plugin_sandbox_tests.rs](file:///g:/universalMediaHub/crates/umh-plugins/tests/plugin_sandbox_tests.rs), [lib.rs](file:///g:/universalMediaHub/crates/umh-plugins/src/lib.rs) | `COMPLETED` |
| | | 13 automated tests passing in `umh-plugins`; **364 total workspace tests passing**; zero Clippy warnings (`-D warnings`); zero Rust formatting discrepancies (`cargo fmt`). | |
| **`3.1.10`**| **Phase 3.1 Exit Sign-Off & Baseline Lock** | [PHASE_3_1_BASELINE_SIGNOFF.md](file:///g:/universalMediaHub/docs/plugins/PHASE_3_1_BASELINE_SIGNOFF.md) | `COMPLETED` |
| | | Formal architectural sign-off locking `UMH-PLUGIN-BASELINE-V1.0` and updating system ledgers (`PROGRESS_TRACKER.md`, `TODO.md`, `CHANGELOG.md`). | |

---

## 3. Verified Architectural Invariants

1. **Deterministic Resource Bounds (`NFR-RES-001`, `ADR-015`):**
   - Wasm linear memory is constrained to 64 MiB maximum (`max_linear_memory_bytes = 67,108,864`). Growth attempts beyond the ceiling are trapped by `ResourceLimiter::memory_growing`.
   - CPU execution is metered via instruction fuel. Tight loops or non-terminating algorithms are halted after consuming their allocated budget (`fuel_limit = 1,000,000,000`), returning `PluginError::ResourceExceeded`.
2. **Deny-by-Default Capability Scoping (`FR-ADV-003`, `NFR-SEC-001`):**
   - Outbound network requests check the host domain against explicit grants in the capability set.
   - Wildcard network access (`*`), loopback targets (`127.0.0.1`, `localhost`), and RFC 1918 private subnets are rejected at the manifest validation stage.
   - Storage roots outside declared root IDs are strictly inaccessible.
3. **Fault Containment & Poison Recovery (`NFR-REL-001`):**
   - WebAssembly traps (`Trap::OutOfFuel`, `TrapCode::MemoryOutOfBounds`, `TrapCode::UnreachableCodeReached`) are converted to typed `PluginError` variants, preventing host daemon panics.
   - The `PluginSupervisor` accounts for failures. Exceeding 3 consecutive traps triggers instant transition to `PluginStatus::Quarantined`, blocking subsequent executions before sandbox initialization.
4. **Supply Chain & Licensing Assurance:**
   - Multi-ecosystem security audit passes 100% across Rust, SvelteKit Web SPA, and Flutter client suite (`cargo deny check licenses bans sources`).
   - Clean Apache-2.0 / MIT license compliance.

---

## 4. Test Suite Summary

- **`umh-plugins` Unit & Integration Tests:** 13 passed, 0 failed, 0 ignored.
- **Full Rust Workspace Test Suite:** 364 passed, 0 failed, 0 ignored.
- **Pre-commit Script (`scripts/check.ps1`):** Passed 100% in 54.60s.

---

## 5. Formal Baseline Lock

Phase 3.1 is hereby formally declared **100% COMPLETE**. Baseline **`UMH-PLUGIN-BASELINE-V1.0`** is **LOCKED**.

Under Section 1 and Section 7 of the UMH Autonomous Development Mandate, execution pauses at this Mandatory Phase Completion Gate to request explicit user authorization before commencing **Phase 3.2: Local-First AI, Vector Indexing & Intelligent Media Discovery**.
