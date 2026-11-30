# RFC 0001: Universal Media Hub Core Architecture & Extensibility Model

- **RFC Number:** 0001
- **Author(s):** Universal Media Hub Architecture Team
- **Status:** IMPLEMENTED
- **Created Date:** 2026-11-29
- **Target Release:** v0.1.0
- **Subsystem Impact:** Entire Workspace (`crates/*`, `services/*`, `apps/*`)

---

## 1. Summary

This foundational RFC defines the overarching modular architecture, security model, and extensibility boundaries of the Universal Media Hub (UMH) platform. It codifies a 14-crate domain-driven microkernel in Rust, zero-trust cryptographic device pairing, a 4-tier hybrid connectivity model, and a WebAssembly-based plugin runtime powered by Wasmtime.

---

## 2. Motivation

Traditional self-hosted media servers suffer from monolithic architectures, uncontrolled external cloud dependencies, uncontained plugin systems that run arbitrary native code with host privileges, and fragile remote connectivity requiring port forwarding or third-party proprietary relays.

UMH solves these challenges through:
1. Complete offline and LAN independence.
2. Sandboxed WebAssembly extensions with capability manifests and fuel metering.
3. Cryptographically enforced zero-trust pairing and access control.
4. Robust 4-tier hybrid connectivity with automated failover and self-hosted blind relays.

---

## 3. Detailed Architectural Design

### 3.1 Domain-Driven Modular Topology
The backend is split into decoupled, acyclic crates:
- `umh-core`: Fundamental primitives, error taxonomy, structured logging, and diagnostics.
- `umh-crypto`: Device identity keypairs (Ed25519/X25519), QR pairing, and BLAKE3 hash-chained audit logging.
- `umh-identity`: Accounts, profiles, and Two-Tier RBAC.
- `umh-security`: Encryption at rest and session security.
- `umh-storage`: Storage root isolation, bit-rot scrubber, CAS deduplication, and tiered quota management.
- `umh-indexing`: Two-phase bounded filesystem indexing and full-text search.
- `umh-media`: Media domains, probe extraction, and watch history tracking.
- `umh-streaming`: 4-stage playback decision cascade (Direct Play -> Remux -> Audio Transcode -> Full Transcode) and FFmpeg supervisor.
- `umh-networking`: 4-tier connection orchestrator, mDNS discovery, and blind relay client.
- `umh-files`: Chunked resumable file transfers and versioning.
- `umh-plugins`: Wasmtime-based sandboxed plugin execution engine.
- `umh-federation`: Bilateral read-only multi-hub federation.
- `umh-api`: Axum HTTP/REST API endpoints, WebSocket hub, and asset serving.
- `umh-sdk`: Zero-dependency async Rust client SDK.
- `umh-pdk`: WebAssembly Plugin Development Kit.

### 3.2 4-Tier Hybrid Connectivity Orchestrator
```
[Client]
   │
   ├─► 1. Direct LAN (mDNS Discovery, <5ms)
   │     └─► If unreachable:
   ├─► 2. Direct Remote (UPnP / Port Forward / Public IP, <50ms)
   │     └─► If unreachable:
   ├─► 3. Encrypted Overlay (WireGuard / Tailscale, <80ms)
   │     └─► If unreachable:
   └─► 4. Blind Self-Hosted Relay (E2E Encrypted WebSockets, <150ms)
```

### 3.3 Sandboxed Wasm Plugin Extensibility
Plugins execute in Wasmtime environments with zero host privilege by default. Every plugin declares required capabilities in `plugin.manifest.json`:
- `media:read_metadata`
- `network:outbound:<domain>`
- `storage:scratch_read_write`
- `notification:dispatch`

Runaway plugins are bounded by linear memory quotas (64 MiB) and execution fuel (5,000,000 units), with automatic circuit breaker quarantine upon traps.

---

## 4. Security & Privacy Invariants

- **Memory Safety:** `#![forbid(unsafe_code)]` enforced across all Rust crates.
- **Data Sovereignty:** Zero telemetry egress; user data stays on user hardware.
- **Auditability:** Every administrative, storage, and auth event is cryptographically recorded in a BLAKE3 hash-chained audit log.

---

## 5. Implementation Status

This RFC represents the foundational baseline and is **100% IMPLEMENTED** across Stage 0, Stage 1, Stage 2, Stage 3, and Stage 4.
