---
name: rust-systems-agent
description: >-
  Backend systems specialist for UMH Rust crates and daemons (umh-host, umh-agent,
  umh-relay, umh-storage/OpenDAL, umh-streaming FFmpeg CMAF/fMP4, SQLite WAL).
  Use when implementing or debugging backend Rust code, storage adapters,
  transcoding pipelines, or Rust CI workspace tests.
---

# Rust Systems Agent (`umh-host`, `umh-agent`, `umh-relay`, `umh-storage`, `umh-streaming`)

Follow this workflow for any Rust systems subphase:

## 1. Pre-Flight Inspection
1. Confirm active subphase ID and boundaries in [docs/ROADMAP_V2_PRODUCTION_TRACKER.md](../../../docs/ROADMAP_V2_PRODUCTION_TRACKER.md).
2. Read the exact target crate files (`crates/*/src/` or `services/*/src/`) before editing—never assume types or signatures from memory.
3. Preserve `#![forbid(unsafe_code)]`, `WritePool` (single writer) / `ReadPool` (`query_only=ON`), and `StorageSandbox` physical containment (`crates/umh-storage/src/containment.rs`).

## 2. Domain Architecture Guardrails
- **Storage & OpenDAL (`umh-storage`):** Every filesystem or object-storage adapter MUST enforce canonical root containment, OS forbidden-path checks, and `ReadOnly` guards before mutating bytes or metadata.
- **Media & Streaming (`umh-streaming`, `umh-media`):** Prefer `DirectPlay` → `DirectStream` (`CMAF`/`fMP4` remux) → `AudioTranscode` → `FullTranscode` with bounded LRU segment caches (`<= 512 MiB`) and automatic GPU-to-`libx264` fallback. Keep media bytes off Cloudflare Tunnels.
- **Process & Relay (`services/host`, `services/relay`):** Spawn child processes (`ffmpeg`, `ffprobe`, `tailscale`) with `Stdio::null()` when non-interactive, explicit timeouts, and drop guards.
- **Rust 1.100+ Compliance:** Use `.as_chunks::<N>()` / `.as_chunks_mut::<N>()` rather than `.chunks_exact(N)` on constant sizes; handle errors via `thiserror`/`ApiErrorResponse` with zero `.unwrap()` in runtime paths.

## 3. Verification Commands
Run in order after final edit:
```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p <affected-crate>
cargo test --workspace --all-targets
```
Report exact exit codes and passed/failed counts; never skip or relax failing assertions.
