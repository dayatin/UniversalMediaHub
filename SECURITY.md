# Security Architecture & Policy — Universal Media Hub (UMH v2.0)

## 1. Zero-Trust Security Invariants
1. **Explicit Origin CORS & Private Network Access (PNA):** Wildcard origins (`*`, `*.pages.dev`, `*.workers.dev`) are **never** paired with `Access-Control-Allow-Private-Network: true`. Only normalized, explicitly allowlisted origins pass preflight (`crates/umh-api/src/router.rs`).
2. **Physical Storage Containment (`StorageSandbox`):** Every local filesystem read/write/delete/rename passes through `crates/umh-storage/src/containment.rs` enforcing canonical path resolution, traversal & null-byte rejection, symlink-escape prevention, OS system-path denylist checks, and `ReadOnly` enforcement.
3. **Cryptographic Host Fingerprint Pinning:** Every remote Hub/node switch (`?hub=`, discovery manifest, manual URL override) probes `/api/v1/system/ping` and requires explicit user verification of the host's `UMH-DEV-...` Ed25519 fingerprint before persisting.
4. **Scoped Capability Tokens, Replay Protection & Key Rotation (`crates/umh-security`):**
   - Signed Ed25519 tokens enforce strict `aud` (target node/service), `exp` (expiration), `scopes`, and `jti` replay protection via `ReplayProtectionCache`.
   - `KeyRotationRing` supports zero-downtime Ed25519 key rotation with bounded grace windows for retired keys.
   - `OfflineRevocationLedger` propagates signed revocations across disconnected nodes and rejects forged revocations.
5. **Cloud Control-Plane vs. Data-Plane Separation:**
   - Cloudflare Pages (`apps/web`) and `apps/cf-discovery` (Workers/KV/D1/DO) coordinate identity, pairing, signaling, and lightweight metadata only.
   - Bulk media bytes stay on LAN, Tailscale/WireGuard, Direct P2P, or self-hosted E2EE `umh-relay` (Noise/X25519). Cloudflare Workers never proxy bulk video or generic TURN traffic.
6. **Panic-Free Production Rust Paths:** Production code paths in `umh-ai`, `umh-streaming`, `umh-media`, `umh-storage`, `umh-api`, `umh-files`, `umh-security`, and `umh-node` avoid unjustified `.unwrap()` / `.expect()`, recovering gracefully from `RwLock` poisoning and malformed media/NFO inputs.

## 2. Penetration-Testing & Verification Checklist
- [x] **Path Traversal & Symlink Escape:** Verified by `crates/umh-storage/tests/security_containment_regression_tests.rs` and `crates/umh-api/tests/zero_trust_security_drills.rs`.
- [x] **RBAC & Per-Root ACL Isolation:** Verified by `crates/umh-api/tests/acl_tests.rs` across `GuestUser`, `StandardUser`, `HostAdmin`, and `SuperAdmin`.
- [x] **Token Forgery, Audience Confusion, Replay & Offline Revocation:** Verified by `crates/umh-security/tests/mesh_security_tests.rs` and `zero_trust_security_drills.rs`.
- [x] **CORS/PNA Rejection of Unlisted `*.pages.dev` Origins:** Verified by `crates/umh-api/tests/cors_pna_tests.rs`.
- [x] **Malformed Media / Adversarial XML Fuzz Resilience:** Verified by `crates/umh-media/tests/malformed_input_regression_tests.rs`.
- [x] **Supply Chain & Dependency Policy:** Enforced via `deny.toml`, `cargo deny check`, and `cargo audit` in `.github/workflows/security_audit.yml`.

## 3. Encrypted Backup & Disaster Recovery Runbook (`UMHENCB1`)
1. **Creation:** Run `umh-host --backup-now` (or scheduled R2 backup task) to export an Argon2id + ChaCha20-Poly1305 (`UMHENCB1`) encrypted SQLite snapshot.
2. **Storage:** Store encrypted archives locally or in Cloudflare R2 (10 GB Free Tier, zero egress). Plaintext SQLite databases and Ed25519 private keys are never uploaded unencrypted.
3. **Recovery:** Restore the encrypted snapshot on a replacement host with the recovery passphrase, verify the restored `UMH-DEV-...` identity fingerprint, re-attach local/OpenDAL roots, and issue signed revocations via `OfflineRevocationLedger` for any lost/compromised device.

## 4. Reporting Vulnerabilities
Please report security vulnerabilities privately via GitHub Security Advisories (`Security -> Advisories -> Report a vulnerability`) rather than opening public issues.
