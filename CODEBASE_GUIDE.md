# Universal Media Hub (UMH) — Codebase Guide & Multi-Agent Governance Map

**Document Status:** `Stage 0 / Subphase 0.2.1` (Verified against `v1.1.0` baseline `6d30910`)  
**Purpose:** Fast orientation for engineers and Antigravity specialized agents, defining module ownership, interface contracts, and worktree/boundary rules to prevent conflicting changes.

---

## 1. Repository Layout & Component Inventory

### A. Rust Workspace (`Cargo.toml` — `17` Library Crates + `2` Services; `581` locked packages)
| Path | Crate / Binary | Primary Responsibility | Evolution Role (Stages 1–9) |
| :--- | :--- | :--- | :--- |
| `crates/umh-core` | `umh-core` | Domain models, error types, sync conflict & BLAKE3 primitives | Add 6-entity mesh models, `MetadataEvent`, HLC/version vectors (Stage 3) |
| `crates/umh-crypto` | `umh-crypto` | Argon2id, ChaCha20-Poly1305, Noise/X25519, `UMHENCB1` backups | Key rotation, event signing, token replay hardening (Stage 7) |
| `crates/umh-identity` | `umh-identity` | Ed25519 device identity, pairing codes, fingerprint (`UMH-DEV-...`) | Standalone `umh-node` identity & offline revocation lists (Stages 1, 7) |
| `crates/umh-security` | `umh-security` | 4-role RBAC, per-root ACLs, tamper-evident audit logging | Scoped capability tokens (`aud`/`exp`/`jti`), offline ACL sync (Stage 7) |
| `crates/umh-storage` | `umh-storage` | `StorageSandbox`, `StorageBackend`, `OpenDalBackend`, SQLite WAL (`0001`–`0010`) | Wire `StorageBackend` across all routes; additive migrations `0011+`; removable media lifecycle (Stages 1, 3, 4) |
| `crates/umh-indexing` | `umh-indexing` | Incremental scanner, FTS5 indexing, watchers | Multi-root incremental indexing, removable-drive pause/resume, benchmarks (Stages 1, 4, 8) |
| `crates/umh-media` | `umh-media` | Media probing, metadata/EXIF/artwork, R2 thumbnail cache, watch history | Multi-replica media resolution, panic-free watch history (Stages 5, 7) |
| `crates/umh-streaming` | `umh-streaming` | 4-stage pipeline, CMAF/fMP4 HLS, FFmpeg GPU auto-probe, trickplay | Multi-source failover, ABR tuning, eliminate `.unwrap()`/`.expect()` (Stages 5, 7, 8) |
| `crates/umh-files` | `umh-files` | Resumable uploads/downloads, HTTP Range, previews, shares | Unified Transfer Engine queue/scheduler/throttling/history (Stage 5) |
| `crates/umh-networking` | `umh-networking` | mDNS, Tailscale/overlay helpers, discovery heartbeat | Unified `TransportManager`, WebRTC ICE/STUN/TURN, roaming & diagnostics (Stage 2) |
| `crates/umh-federation` | `umh-federation` | Peer enrollment, remote catalog sync, signed capability tokens | Signed metadata event gossip & hubless peer sync (Stages 1, 3) |
| `crates/umh-api` | `umh-api` | Axum HTTP REST (`/api/v1/*`), WebSocket, exact-origin CORS/PNA | Wire `StorageBackend` in `routes/files.rs`, add `/api/v1/mesh/*`, `/api/v1/transfers/*`, `/api/v1/network/*` (Stages 1–5) |
| `crates/umh-ai` | `umh-ai` | Opt-in local-first AI search & privacy controls | Remove production `.unwrap()` calls (Stage 7) |
| `crates/umh-plugins` | `umh-plugins` | Wasmtime sandboxed plugin host | Supply-chain & security verification (Stage 7) |
| `crates/umh-pdk` / `umh-sdk` | `umh-pdk`, `umh-sdk` | Plugin Development Kit & Rust SDK | Maintain backward compatibility |
| `crates/umh-cli` | `umh-cli` | Admin/recovery CLI | Node pairing & diagnostics subcommands (Stages 1, 2) |
| *(New in Stage 1)* | `crates/umh-node` + `services/node` | Lightweight standalone Universal Device Node (`umh-node`) | Zero-backend local onboarding, multi-root hosting, optional hub pairing (Stage 1) |
| `services/host` | `umh-host` | Optional Primary Hub / NAS daemon (embeds `apps/web/build`) | Preserve full backward compatibility; remove `curl` subprocess in `agent.rs` (Stage 1) |
| `services/relay` | `umh-relay` | Self-hosted Noise/X25519 E2EE blind relay | Integrate cleanly as Tier-4 fallback in `TransportManager` (Stage 2) |

### B. Applications & Shared Packages
| Path | Stack | Responsibility |
| :--- | :--- | :--- |
| `apps/web` | SvelteKit 2 + TypeScript + Tailwind `3.4.17` + Vitest | Web & PWA client (embedded in `umh-host` & deployed to Cloudflare Pages) |
| `apps/cf-discovery` | TypeScript Cloudflare Worker + Wrangler v4 + Vitest | Zero-knowledge control plane (Workers + KV + D1 + opt-in Durable Objects) |
| `packages/client_core` | Dart / Flutter shared core | Shared API client, transport selector, transfer queue, offline SQLite cache, BLAKE3 sync |
| `apps/mobile` | Flutter (Android + iOS) | Mobile client + OS-sanctioned camera backup (`WorkManager`/`BGProcessingTask`) & SAF/Document Picker hosting |
| `apps/desktop` | Flutter (Windows + Linux + macOS) | Desktop client + native file picker + `Directory.watch` sync + local `umh-node` bridge |
| `apps/tv` | Flutter (Android TV) | 10-foot D-pad cinema client |
| `packages/sdk-ts`, `packages/sdk-py`, `templates/wasm-plugin` | TS / Python / Rust-Wasm | External SDKs & plugin starter |

---

## 2. Multi-Agent Ownership & Interface Contracts

When using Antigravity skills (`.agents/skills/*`), each domain owns specific paths and must respect cross-layer interface contracts. **Parallel editing subagents MUST use isolated Git worktrees (`git worktree`).**

| Agent / Skill | Owned Paths | Interface Contract |
| :--- | :--- | :--- |
| **`rust-systems-agent`** | `crates/umh-{core,storage,indexing,media,streaming,files,networking,federation,node}/**`, `services/**` | Exposes typed Rust traits (`StorageBackend`, `TransportManager`, `TransferScheduler`, `MetadataEventLog`) and additive `/api/v1/*` JSON/WS schemas; zero unjustified `.unwrap()`/`.expect()`. |
| **`cloudflare-edge-agent`** | `apps/cf-discovery/**`, `.github/workflows/deploy_cloudflare.yml` | Owns Workers/KV/D1/DO signaling, pairing, presence, and quota guardrails. **Hard Rule:** Zero bulk media bytes or generic TURN proxying through Workers. |
| **`cinema-ui-agent`** | `apps/web/**` | Consumes `/api/v1/*` & `apps/cf-discovery` contracts; owns PWA manifest/SW, Device Mesh dashboard, Transfer Center, and Vitest/Playwright verification. |
| **`flutter-multiplatform-agent`** | `packages/client_core/**`, `apps/{mobile,desktop,tv}/**` | All shared networking, sync, and transfer logic MUST live in `packages/client_core`. Platform shells implement native OS hooks (`MediaStore`, `PHAsset`, `SAF`, `Directory.watch`, D-pad focus). |
| **`security-auditor-agent`** | `crates/umh-{crypto,identity,security}/**`, `SECURITY.md`, `deny.toml`, `.github/workflows/*security*.yml` | Audits CORS/PNA allowlists, `StorageSandbox` containment, token `aud`/`exp`/`jti` replay protection, key rotation, `cargo audit`, and `cargo deny`. |
| **`subphase-gatekeeper`** | `PROJECT_STATUS.md`, `TODO.md`, `CHANGELOG.md`, `GAP_REGISTER.md`, `.github/workflows/**` | Enforces single-subphase lock, verification gates, append-only logs, and user approval pauses. |

---

## 3. Standard Verification Commands

- **Rust:** `cargo fmt --all -- --check` ; `cargo clippy --workspace --all-targets -- -D warnings` ; `cargo test --workspace` ; `cargo deny check` ; `cargo audit` (use `CARGO_BUILD_JOBS=2` on constrained disks).
- **Web SPA (`apps/web`):** `npm run check` ; `npm run test` ; `npm run build`.
- **Cloudflare Worker (`apps/cf-discovery`):** `npm test` ; `npx tsc --noEmit`.
- **Flutter (`packages/client_core`, `apps/{mobile,desktop,tv}`):** `flutter analyze` ; `flutter test` (SDK at `C:\flutter\bin` on this Windows host).
