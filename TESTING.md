# Universal Media Hub (UMH v2.0) — Testing & Verification Strategy

## 1. Automated Test Matrix

| Layer | Command | Scope |
| :--- | :--- | :--- |
| **Rust Formatting & Linting** | `cargo fmt --all -- --check` & `cargo clippy --workspace --all-targets -- -D warnings` | Workspace-wide formatting, `#![forbid(unsafe_code)]`, pedantic lints |
| **Rust Backend & Mesh Crates** | `cargo test --workspace` | `umh-node`, `umh-files`, `umh-security`, `umh-streaming`, `umh-networking`, `umh-storage`, `umh-api`, `umh-media`, `umh-ai`, `umh-host`, `umh-relay` |
| **Security Penetration & Containment Drills** | `cargo test -p umh-api --test zero_trust_security_drills --test acl_tests --test cors_pna_tests` & `cargo test -p umh-security` & `cargo test -p umh-storage --test security_containment_regression_tests` | Path traversal, symlink escape, CORS/PNA exact-origin policy, RBAC/ACL isolation, `aud`/`exp`/`jti` replay, Ed25519 key rotation, offline revocation |
| **Supply-Chain Audit** | `cargo deny check` & `cargo audit --ignore RUSTSEC-2026-0620 --ignore RUSTSEC-2026-0459 --ignore RUSTSEC-2023-0071` | Vulnerability advisories, licenses, bans, sources |
| **Performance Benchmarks** | `cargo test -p umh-files --test performance_benchmark_suite --release -- --nocapture --test-threads=1` | BLAKE3 throughput, `UnifiedTransferEngine`, SQLite WAL mesh indexing & lookup, Cloudflare quota headroom |
| **Web SPA & PWA (`apps/web`)** | `npm run check && npm run test && npm run build` | Svelte 5 typecheck, 16 Vitest suites (`141` tests incl. PWA/SW/CORS/Auth/Media/Files), static adapter build |
| **Cloudflare Discovery Worker (`apps/cf-discovery`)** | `npx tsc --noEmit && npm test` | Ed25519 registration/resolve/revoke, D1 schema, Durable Object signaling (binary rejection `415`), daily quota `429` guardrail |
| **Flutter Clients (`packages/client_core`, `apps/mobile`, `apps/desktop`, `apps/tv`)** | `flutter analyze && flutter test` | Shared models/API/BLAKE3/transfer/failover/mesh UI (`92` tests), Mobile (`7`), Desktop (`8`), Android TV D-pad (`5`) |

## 2. CI/CD Per-Target Verification
`.github/workflows/build_all.yml` supports running any individual platform target (`web-spa`, `cf-discovery`, `backend-linux`, `backend-windows`, `backend-macos`, `android-mobile`, `android-tv`, `ios`, `desktop-windows`, `desktop-linux`, `desktop-macos`) and publishes separate standalone platform artifacts with SHA256SUMS.

## 3. Known Platform Verification Boundaries
- Native iOS Swift/Xcode compilation and macOS Desktop builds run on GitHub Actions `macos-latest` runners (not compiled locally on Windows workstations).
- Android Gradle APK builds run on GitHub Actions `ubuntu-latest` runners with Java 17 + Flutter stable.
