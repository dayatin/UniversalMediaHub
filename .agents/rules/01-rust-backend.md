---
trigger: glob
globs: ["crates/**/*.rs", "services/**/*.rs"]
---

# Rust Backend Engineering Rules

1. **No Unchecked Panics in Production Paths:** Never introduce `.unwrap()`, `.expect()`, or indexing panics (`slice[i]`) in library or daemon runtime handlers (`crates/*/src/**`, `services/*/src/**`). Propagate structured errors via `thiserror` / `anyhow` / `ApiErrorResponse`.
2. **SQLite WAL Single-Writer Invariance:** All database writes MUST flow through the serialized writer pool (`WritePool`, max 1 connection); read queries use `ReadPool` (`query_only=ON`). Always protect schema upgrades with `PRAGMA quick_check` / `VACUUM INTO` snapshots.
3. **StorageSandbox Mandatory Containment:** All disk paths inside storage, file transfer, media scanning, photo editing, and share endpoints MUST resolve and validate through `crates/umh-storage/src/containment.rs` (`StorageSandbox`). Enforce `ReadOnly` locks and per-root ACL grants (`None`, `ReadOnly`, `ReadWrite`) uniformly.
4. **Rust 1.100+ Compiler & Clippy Cleanliness:** Prefer `.as_chunks::<N>()` / `.as_chunks_mut::<N>()` over constant-size `.chunks_exact(N)` / `.chunks_exact_mut(N)`. Keep `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` at zero warnings (`#![forbid(unsafe_code)]` preserved).
5. **Subprocess & Resource Safety:** Spawn external tools (`ffmpeg`, `ffprobe`, `tailscale`) strictly via `tokio::process::Command` with explicit argument arrays, bounded timeouts, and process cleanup guards (`Stdio::null()` when non-interactive).
