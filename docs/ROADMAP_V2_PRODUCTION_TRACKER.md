# Universal Media Hub (UMH) — V2 Production Roadmap Completion Tracker

**Engineering Contract:** [AGENTS.md](../AGENTS.md)  
**Gatekeeper Skill:** `/subphase-gatekeeper` ([SKILL.md](../.agents/skills/subphase-gatekeeper/SKILL.md))  
**Status Legend:** `⬜ NOT STARTED` | `🔄 IN PROGRESS` | `🚫 BLOCKED` | `✅ DONE`

> **Governance Rule:** Only **one** subphase may execute per turn. Before modifying application files, present a brief 5-line implementation plan. After validating all invariants and updating this table to `✅ DONE`, **STOP** and await explicit user confirmation (`PROCEED TO X.Y.Z`).

---

## 1. Master Completion Matrix (Stages 1–5, Subphases `1.1.1`–`5.2.2`)

| ID | Stage / Phase / Subphase | Assigned Skill | Est. Time | Token Budget | Status | Verification Proof | Commit SHA |
| :--- | :--- | :--- | :---: | :---: | :--- | :--- | :--- |
| **Stage 1** | **CI Green, Security Hardening & Release Hygiene** | — | — | — | `✅ DONE` | `1.1.1`–`1.2.2` complete | `4a59e80` |
| Phase 1.1 | CI Pipeline & Supply Chain Recovery | — | — | — | `✅ DONE` | `1.1.1`–`1.1.3` complete | `904e0f6` |
| `1.1.1` | Fix Clean-Runner Workspace Tests | `rust-systems-agent` | 40 mins | 55k (M) | `✅ DONE` | `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --all-targets`: 565 passed, 0 failed (81 suites) on Windows & Linux (`rust:1-bookworm`) | `207f287` |
| `1.1.2` | Fix Security Audit, `cargo deny` & SBOM Generation | `security-auditor-agent` | 35 mins | 45k (M) | `✅ DONE` | `cargo deny check` (advisories/bans/licenses/sources ok, 0 yanked), `cargo audit --deny warnings --ignore RUSTSEC-2026-0620 --ignore RUSTSEC-2026-0459 --ignore RUSTSEC-2023-0071` ok, `cargo clippy` ok, 11/11 security/ACL drills ok, CycloneDX 1.5 JSON SBOMs + Linux secret-scan verified in Podman | `9ec5a16` |
| `1.1.3` | Version & Deployment Mode Hygiene | `cinema-ui-agent` | 15 mins | 20k (S) | `✅ DONE` | `apps/web`: `npm run check` (0 errors, 0 warnings), `npm run test` (13 files, 119 passed), `npm run build` ok; Rust: `cargo fmt --check`, `cargo clippy -- -D warnings`, `api_server_tests` (7/7), `developer_ecosystem_drills` (5/5), `web_assets_tests` (5/5) | `904e0f6` |
| Phase 1.2 | Split-Origin CORS/PNA & Hub-Binding Security | — | — | — | `✅ DONE` | `1.2.1`–`1.2.2` complete | `4a59e80` |
| `1.2.1` | Eliminate Wildcard `*.pages.dev` CORS + PNA | `security-auditor-agent` | 35 mins | 45k (M) | `✅ DONE` | `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p umh-api`: 142 passed, 0 failed (28 suites) incl. `evil_pages_dev_preflight_is_rejected_without_cors_or_pna_headers` and `automation_onboarding_tests` | `a4404ce` |
| `1.2.2` | Anti-Phishing `?hub=` Confirmation & Token Hardening | `cinema-ui-agent` + `security-auditor-agent` | 35 mins | 45k (M) | `✅ DONE` | `apps/web`: `npm run check` (0 errors, 0 warnings), `npm run test` (13 files, 121 passed incl. 4 tests in `client.test.ts`), `npm run build` ok; `cargo fmt --check` ok | `4a59e80` |
| **Stage 2** | **Cloudflare Free-Tier Control Plane & R2 Offload** | — | — | — | `✅ DONE` | `2.1.1`–`2.2.2` complete | `f16a93e` |
| Phase 2.1 | Zero-Knowledge Hub Discovery Worker (Cloudflare Workers + KV) | — | — | — | `✅ DONE` | `2.1.1`–`2.1.2` complete | `24a1d3e` |
| `2.1.1` | Scaffold `apps/cf-discovery` Worker & Wrangler Config | `cloudflare-edge-agent` | 50 mins | 70k (L) | `✅ DONE` | `apps/cf-discovery`: `npm run check` (`tsc --noEmit`), `npm run test` (3/3 Ed25519 + KV tests passed), `npx wrangler deploy --dry-run` (15.31 KiB / gzip 4.08 KiB) ok | `1b5a037` |
| `2.1.2` | Integrate Host Auto-Registration & Client Resolution | `rust-systems-agent` + `cloudflare-edge-agent` | 55 mins | 75k (L) | `✅ DONE` | `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p umh-networking -p umh-host` (69/69 ok); `apps/web`: `npm run check`, `npm run test` (123/123 ok), `npm run build` ok (`packages/client_core` outside 2.1.2 Allowed Paths noted) | `24a1d3e` |
| Phase 2.2 | Cloudflare R2 Free-Tier Offload (10 GB / $0 Egress) | — | — | — | `✅ DONE` | `2.2.1`–`2.2.2` complete | `f16a93e` |
| `2.2.1` | R2 Thumbnail, Poster & Trickplay Cache Offload | `cloudflare-edge-agent` + `rust-systems-agent` | 60 mins | 80k (L) | `✅ DONE` | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`: 574 passed, 0 failed, 0 ignored (incl. 3 `umh-media::r2_cache` SigV4/quota tests & 2 `umh-api::routes::media` R2 CDN/redirect tests) | `c4df558` |
| `2.2.2` | Automated Encrypted `UMHENCB1` Backup Push to R2 | `rust-systems-agent` | 45 mins | 65k (M) | `✅ DONE` | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`: 578 passed, 0 failed, 0 ignored (incl. 3 `umh-crypto::r2_backup` SigV4/UMHENCB1/prune tests & 1 `umh-host` backup+R2 push test) | `f16a93e` |
| **Stage 3** | **Distributed Storage (`umh-agent`) & Native Cloud (OpenDAL)** | — | — | — | `✅ DONE` | `Phases 3.1 & 3.2 complete` | `d3dfaa5` |
| Phase 3.1 | Lightweight `umh-agent` Storage Node Mode | — | — | — | `✅ DONE` | `3.1.1`–`3.1.3` complete | `fefe076` |
| `3.1.1` | `umh-agent` Enrollment & Mutual-Auth Heartbeat | `rust-systems-agent` | 80 mins | 115k (XL) | `✅ DONE` | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`: 583 passed, 0 failed, 0 ignored (incl. 3 `umh-identity::agent` XXXX-XXXX/X25519/mTLS tests, 1 `umh-federation::agent_sync` incremental diff test, & 1 `umh-host::agent` mock-Hub integration test) | `72d9ad7` |
| `3.1.2` | Direct Peer Byte-Range Streaming & Signed Capability Tokens | `rust-systems-agent` + `security-auditor-agent` | 75 mins | 110k (L) | `✅ DONE` | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`: 587 passed, 0 failed, 0 ignored (incl. 2 `umh-federation::peer_capability` tests, `umh-api::routes::federation::peer_stream_tests`, & `umh-relay` blind NAT E2EE 206 test) | `41110f2` |
| `3.1.3` | 1-Click Agent Onboarding Wizard & Scripts | `cinema-ui-agent` | 45 mins | 60k (M) | `✅ DONE` | `apps/web`: `npm run check` (`svelte-check` 0 errors, 0 warnings), `npm run test` (14 files, 126 passed incl. 3 tests in `agentWizardUtils.test.ts`), `npm run build` ok; PowerShell parser & `bash -n` syntax ok on `packaging/agent/*` | `fefe076` |
| Phase 3.2 | Native Cloud & NAS Storage via Apache OpenDAL | — | — | — | `✅ DONE` | `3.2.1–3.2.2 complete` | `d3dfaa5` |
| `3.2.1` | Integrate `opendal` Storage Backend Trait | `rust-systems-agent` | 75 mins | 105k (L) | `✅ DONE` | `cargo fmt --all -- --check` ok; `cargo clippy --workspace --all-targets -- -D warnings` ok; `cargo test --workspace` 590 passed / 0 failed (97 suites); `cargo deny check` ok | `8425573` |
| `3.2.2` | Encrypted Cloud Root Credentials & Storage Studio UI | `security-auditor-agent` + `cinema-ui-agent` | 50 mins | 70k (L) | `✅ DONE` | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`: 596 passed / 0 failed (97 suites incl. 4 `umh-crypto::cloud_secrets` & 2 `umh-api::cloud_root_tests`); `cargo deny check` ok; `apps/web`: `svelte-check` 0 errors/warnings, Vitest 15 files / 129 passed (incl. 3 `cloudRootUtils.test.ts`), `vite build` ok | `d3dfaa5` |
| **Stage 4** | **Cinema UI/UX Modernization & High-Performance Streaming** | — | — | — | `✅ DONE` | `Stage 4 complete (Phases 4.1–4.2)` | `8241936` |
| Phase 4.1 | Netflix/Plex-Grade Cinema UI Overhaul (`apps/web`) | — | — | — | `✅ DONE` | `4.1.1–4.1.2 complete` | `2d3d564` |
| `4.1.1` | Dark/OLED Default Theme, Header Cleanup & Single Search | `cinema-ui-agent` | 45 mins | 60k (M) | `✅ DONE` | `apps/web`: `npm run check` (`svelte-check` 0 errors, 0 warnings), `npm run test` (15 files, 132 passed incl. 3 new `4.1.1` Midnight/Ctrl+K/landing tests in `shell.test.ts`), `npm run build` ok | `a47487c` |
| `4.1.2` | Storage Studio Progressive Disclosure & Persistent Audio Mini-Player | `cinema-ui-agent` | 50 mins | 70k (L) | `✅ DONE` | `apps/web`: `npm run check` (`svelte-check` 0 errors, 0 warnings), `npm run test` (15 files, 136 passed incl. `storage_studio.test.ts` drawer test & 3 `audioStore`/`AudioMiniPlayer` tests in `video_player.test.ts`), `npm run build` ok | `2d3d564` |
| Phase 4.2 | CMAF/fMP4 Streaming, Hardware Probe & Trickplay | — | — | — | `✅ DONE` | `4.2.1–4.2.3 complete` | `8241936` |
| `4.2.1` | Upgrade HLS Engine to CMAF (fMP4) + Client WebCodecs Probe | `rust-systems-agent` + `cinema-ui-agent` | 65 mins | 95k (L) | `✅ DONE` | `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace` (97 suites, 598/598 passed, 0 failed, 0 ignored; incl. 49 `umh-streaming` tests); `apps/web`: `svelte-check` 0 errors/0 warnings, `vitest run` 15/15 files (137/137 tests), `vite build` exit 0 | `ea876e6` |
| `4.2.2` | Startup GPU Auto-Probe & Scan-Time Trickplay Sprites | `rust-systems-agent` | 60 mins | 85k (L) | `✅ DONE` | `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test -p umh-streaming -p umh-media` & `cargo test --workspace` (98 suites, 604/604 passed, 0 failed, 0 ignored) | `390da68` |
| `4.2.3` | Real-Time WebSocket Watch-Progress Sync | `rust-systems-agent` + `cinema-ui-agent` | 50 mins | 75k (L) | `✅ DONE` | `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace` (98 suites, 605/605 passed, 0 failed, 0 ignored; incl. 8/8 `ws_tests` & 2/2 `casting_tests`); `apps/web`: `svelte-check` 0 errors/0 warnings, `vitest run` 15/15 files (138/138 tests), `vite build` exit 0 | `8241936` |
| **Stage 5** | **Flutter Parity, Multi-Device Sync & v1.1 Production Release** | — | — | — | `✅ DONE` | `5.1.1`–`5.2.2` complete (`V1_1_0_PRODUCTION_SIGN_OFF.md`) | `e04ffb6` |
| Phase 5.1 | Flutter Feature Parity & Multi-Device Sync | — | — | — | `✅ DONE` | `5.1.1–5.1.2 complete` | `8e73361` |
| `5.1.1` | Shared `client_core` Photos, Music & Interactive File Transfers | `flutter-multiplatform-agent` | 85 mins | 125k (XL) | `✅ DONE` | `packages/client_core`: `flutter analyze` (0 issues), `flutter test` (76/76 passed); `apps/mobile`: `flutter analyze` (0 issues), `flutter test` (7/7 passed); `apps/desktop`: `flutter analyze` (0 issues), `flutter test` (8/8 passed); `apps/tv`: `flutter analyze` (0 issues), `flutter test` (5/5 passed) | `1806b0e` |
| `5.1.2` | Mobile Camera Auto-Backup & BLAKE3 Folder Sync | `flutter-multiplatform-agent` | 85 mins | 125k (XL) | `✅ DONE` | `packages/client_core`: `flutter analyze` (0 issues), `flutter test` (79/79 passed incl. BLAKE3 vectors, WorkManager/BGTaskScheduler dedup, & `.umh-versions` disk sync); `apps/mobile`: `flutter analyze` (0 issues), `flutter test` (7/7 passed); `apps/desktop`: `flutter analyze` (0 issues), `flutter test` (8/8 passed); `apps/tv`: `flutter analyze` (0 issues), `flutter test` (5/5 passed) | `8e73361` |
| Phase 5.2 | Container Hardening & v1.1 Production Sign-Off | — | — | — | `✅ DONE` | `5.2.1–5.2.2 complete` | `e04ffb6` |
| `5.2.1` | NAS-Ready Docker (`PUID`/`PGID`), Jellyfin-FFmpeg & Helm Hardening | `rust-systems-agent` + `security-auditor-agent` | 65 mins | 95k (L) | `✅ DONE` | `helm lint` (`sqlite`, `litestream+gpu+prometheusRule`, `postgres+ingress` — 0 failed) & `helm template` in `alpine/helm:3.16.3` (12 verified Prometheus alerts matching `metrics.rs`); `debian:bookworm-slim` Podman verify: `jellyfin-ffmpeg7` 7.1.4-Jellyfin + `intel-media-va-driver` + `mesa-va-drivers` + `PUID=1026 PGID=100` `gosu` remap ok; `jsonschema` + PyYAML + `sh -n` + `cargo fmt` + `cargo deny check` ok | `406ec3a` |
| `5.2.2` | End-to-End Verification & `V1_1_0_PRODUCTION_SIGN_OFF.md` | `subphase-gatekeeper` | 60 mins | 80k (L) | `✅ DONE` | Rust: `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test --workspace` (605/605 across 98 suites), `cargo deny check`, `cargo audit` (with documented non-actionable ignores); Web: `svelte-check` (0 err/warn), `vitest` (138/138), `vite build`; Worker: `tsc` + `vitest` (3/3) + `wrangler deploy --dry-run`; Flutter: `client_core` (79/79), `mobile` (7/7), `desktop` (8/8), `tv` (5/5); Helm lint (3 profiles ok); live `umh-host` Edge E2E (0 console/page/5xx errors, 3 screenshots) + `V1_1_0_PRODUCTION_SIGN_OFF.md` | `e04ffb6` |

---

## 2. Subphase Deliverables & Allowed Paths Specification

### Stage 1: CI Green, Security Hardening & Release Hygiene
*Completes all P0 release blockers so the baseline repository is secure, auditable, and green across all GitHub runners.*

- **Subphase 1.1.1 — Fix Clean-Runner Workspace Tests** | Skill: `rust-systems-agent` | `40 mins / 55k tokens (M)`
  - **Deliverables:** Diagnose and fix failing `cargo test --workspace` tests on clean Linux/Windows/macOS runners (temp dir isolation, embedded asset fallbacks, port-binding races). Verify 100% pass locally and in CI workflow config.
  - **Allowed Paths:** `crates/**`, `services/**`, `.github/workflows/ci*.yml`
- **Subphase 1.1.2 — Fix Security Audit, `cargo deny` & SBOM Generation** | Skill: `security-auditor-agent` | `35 mins / 45k tokens (M)`
  - **Deliverables:** Resolve all `cargo audit` advisories and secret-scan false positives/leaks; enforce `deny.toml` policy; add CycloneDX SBOM generation to release builds.
  - **Allowed Paths:** `Cargo.toml`, `Cargo.lock`, `deny.toml`, `.github/workflows/*security*.yml`
- **Subphase 1.1.3 — Version & Deployment Mode Hygiene** | Skill: `cinema-ui-agent` | `15 mins / 20k tokens (S)`
  - **Deliverables:** Sync UI version badge dynamically from package/API metadata (fixing `v0.1.0` vs `v1.0.0`); dynamically display `Cloudflare Pages Edge SPA` vs `Single-Binary Embedded SPA` in footer based on runtime origin.
  - **Allowed Paths:** `apps/web/**`, `crates/umh-api/src/routes/system.rs`
- **Subphase 1.2.1 — Eliminate Wildcard `*.pages.dev` CORS + PNA** | Skill: `security-auditor-agent` | `35 mins / 45k tokens (M)`
  - **Deliverables:** Remove hardcoded `https://*.pages.dev` and `https://*.workers.dev` wildcards from `crates/umh-api/src/router.rs`; enforce strict exact-origin allowlist from `remote_access.json` + env var `UMH_ALLOWED_WEB_ORIGINS`; add unit tests proving `https://evil.pages.dev` is rejected with no PNA header.
  - **Allowed Paths:** `crates/umh-api/src/router.rs`, `crates/umh-api/src/routes/remote_access.rs`, `tests/**`
- **Subphase 1.2.2 — Anti-Phishing `?hub=` Confirmation & Token Hardening** | Skill: `cinema-ui-agent` + `security-auditor-agent` | `35 mins / 45k tokens (M)`
  - **Deliverables:** Intercept `?hub=<URL>` query overrides in `apps/web/src/lib/api/client.ts`; probe `/api/v1/system/ping` to fetch node fingerprint (`UMH-DEV-...`) and require explicit user confirmation modal before saving to `localStorage`; add Vitest unit tests.
  - **Allowed Paths:** `apps/web/src/lib/api/**`, `apps/web/src/lib/components/auth/**`

### Stage 2: Cloudflare Free-Tier Control Plane & R2 Offload
*Maximizes Cloudflare's $0 tier (Pages + Workers + KV/D1 + R2) while removing Cloudflare Tunnel video ToS risks.*

- **Subphase 2.1.1 — Scaffold `apps/cf-discovery` Worker & Wrangler Config** | Skill: `cloudflare-edge-agent` | `50 mins / 70k tokens (L)`
  - **Deliverables:** Build a minimal TypeScript Cloudflare Worker (`POST /register`, `GET /resolve/:code`, `DELETE /revoke`) backed by Cloudflare KV (free tier: 100k req/day). Hub registers its signed Ed25519 public key + Tailscale/LAN/Relay endpoints; zero media bytes ever touch the Worker.
  - **Allowed Paths:** `apps/cf-discovery/**`, `.github/workflows/deploy_cloudflare.yml`
- **Subphase 2.1.2 — Integrate Host Auto-Registration & Client Resolution** | Skill: `rust-systems-agent` + `cloudflare-edge-agent` | `55 mins / 75k tokens (L)`
  - **Deliverables:** Add opt-in `UMH_DISCOVERY_WORKER_URL` heartbeat in `umh-host`; update `apps/web` and `packages/client_core` discovery cascade to resolve short hub codes via the Worker before falling back to `/umh-config.json`. Update docs to explicitly warn against proxying video over public Cloudflare Tunnel hostnames.
  - **Allowed Paths:** `crates/umh-networking/**`, `services/host/**`, `apps/web/src/lib/api/**`, `docs/**`
- **Subphase 2.2.1 — R2 Thumbnail, Poster & Trickplay Cache Offload** | Skill: `cloudflare-edge-agent` + `rust-systems-agent` | `60 mins / 80k tokens (L)`
  - **Deliverables:** Add optional S3-compatible R2 asset mirror in `crates/umh-media` for generated posters, photo thumbnails, and trickplay sprites with signed/public CDN URLs so Web/Mobile library browsing is instant even on slow home uplinks.
  - **Allowed Paths:** `crates/umh-media/**`, `crates/umh-api/src/routes/media.rs`
- **Subphase 2.2.2 — Automated Encrypted `UMHENCB1` Backup Push to R2** | Skill: `rust-systems-agent` | `45 mins / 65k tokens (M)`
  - **Deliverables:** Extend `umh-host --backup-now` and scheduled backup task to upload Argon2id+ChaCha20-Poly1305 encrypted SQLite snapshots to R2 with configurable retention pruning (staying well within 10 GB free tier).
  - **Allowed Paths:** `crates/umh-crypto/**`, `services/host/**`

### Stage 3: Distributed Storage (`umh-agent`) & Native Cloud (OpenDAL)
*Transforms UMH from single-host + read-only federation into a true multi-device, heterogeneous distributed storage platform.*

- **Subphase 3.1.1 — `umh-agent` Enrollment & Mutual-Auth Heartbeat** | Skill: `rust-systems-agent` | `80 mins / 115k tokens (XL)`
  - **Deliverables:** Add `--role StorageAgent` mode to `umh-host` (or dedicated `umh-agent` bin) that pairs to a Primary Hub via `XXXX-XXXX` code, establishes Noise/X25519 or Tailscale mTLS identity, and pushes incremental local folder index diffs to the Primary Hub.
  - **Allowed Paths:** `services/host/**`, `crates/umh-federation/**`, `crates/umh-identity/**`
- **Subphase 3.1.2 — Direct Peer Byte-Range Streaming & Signed Capability Tokens** | Skill: `rust-systems-agent` + `security-auditor-agent` | `75 mins / 110k tokens (L)`
  - **Deliverables:** Primary Hub issues short-lived Ed25519 capability tokens (`exp <= 15m`, scoped to file hash + user ACL) so clients stream media/files directly from the `umh-agent` holding the bytes (with `umh-relay` blind fallback if behind symmetric NAT).
  - **Allowed Paths:** `crates/umh-api/**`, `crates/umh-federation/**`, `services/relay/**`
- **Subphase 3.1.3 — 1-Click Agent Onboarding Wizard & Scripts** | Skill: `cinema-ui-agent` | `45 mins / 60k tokens (M)`
  - **Deliverables:** Add "Add Remote Device" flow in Storage Studio generating a QR code + 1-line copyable PowerShell / Bash / Docker install command pre-populated with the 5-minute pairing code.
  - **Allowed Paths:** `apps/web/src/lib/components/storage/**`, `packaging/**`
- **Subphase 3.2.1 — Integrate `opendal` Storage Backend Trait** | Skill: `rust-systems-agent` | `75 mins / 105k tokens (L)`
  - **Deliverables:** Refactor `crates/umh-storage` behind an async `StorageBackend` trait supporting `LocalFs` (jailed by `StorageSandbox`) and `OpenDalBackend` (S3, Cloudflare R2, Backblaze B2, WebDAV, SFTP) without requiring OS FUSE/`rclone` mounts.
  - **Allowed Paths:** `crates/umh-storage/**`, `Cargo.toml`
- **Subphase 3.2.2 — Encrypted Cloud Root Credentials & Storage Studio UI** | Skill: `security-auditor-agent` + `cinema-ui-agent` | `50 mins / 70k tokens (L)`
  - **Deliverables:** Encrypt cloud storage credentials at rest in SQLite using the host identity seed; add native "Add Cloud Bucket (R2/S3/B2/WebDAV)" form in Storage Studio with live connectivity probe.
  - **Allowed Paths:** `crates/umh-crypto/**`, `crates/umh-api/src/routes/storage.rs`, `apps/web/src/lib/components/storage/**`

### Stage 4: Cinema UI/UX Modernization & High-Performance Streaming
*Upgrades the UI from an admin dashboard to a Netflix/Plex-caliber experience and modernizes the video pipeline.*

- **Subphase 4.1.1 — Dark/OLED Default Theme, Header Cleanup & Single Search** | Skill: `cinema-ui-agent` | `45 mins / 60k tokens (M)`
  - **Deliverables:** Set Midnight/OLED as default theme; eliminate the 3 redundant search bars in favor of one unified `Ctrl+K` command/search bar + contextual filter pills; streamline unauthenticated landing into a clean full-screen Connect/Sign-In view.
  - **Allowed Paths:** `apps/web/src/lib/components/layout/**`, `apps/web/src/routes/**`
- **Subphase 4.1.2 — Storage Studio Progressive Disclosure & Persistent Audio Mini-Player** | Skill: `cinema-ui-agent` | `50 mins / 70k tokens (L)`
  - **Deliverables:** Move the verbose Storage Device Onboarding & Setup Guide into a collapsible slide-over drawer so connected nodes/drives are immediately visible; add a persistent bottom audio mini-player bar that survives route switches across `#media`, `#files`, and `#storage`.
  - **Allowed Paths:** `apps/web/src/lib/components/storage/**`, `apps/web/src/lib/components/player/**`, `apps/web/src/lib/stores/**`
- **Subphase 4.2.1 — Upgrade HLS Engine to CMAF (`fMP4`) + Client WebCodecs Probe** | Skill: `rust-systems-agent` + `cinema-ui-agent` | `65 mins / 95k tokens (L)`
  - **Deliverables:** Switch `crates/umh-streaming` HLS muxer from MPEG-TS to `fMP4`/CMAF for native HEVC/AV1 DirectStream; add browser MediaCapabilities/WebCodecs probe in `apps/web` so the 4-stage engine avoids unnecessary transcodes.
  - **Allowed Paths:** `crates/umh-streaming/**`, `apps/web/src/lib/components/player/**`
- **Subphase 4.2.2 — Startup GPU Auto-Probe & Scan-Time Trickplay Sprites** | Skill: `rust-systems-agent` | `60 mins / 85k tokens (L)`
  - **Deliverables:** Auto-detect NVENC/QSV/VA-API/VideoToolbox at `umh-host` boot with graceful `libx264` fallback and HDR->SDR tone-mapping flags; generate WebVTT trickplay sprite sheets asynchronously during library scans.
  - **Allowed Paths:** `crates/umh-streaming/**`, `crates/umh-media/**`
- **Subphase 4.2.3 — Real-Time WebSocket Watch-Progress Sync** | Skill: `rust-systems-agent` + `cinema-ui-agent` | `50 mins / 75k tokens (L)`
  - **Deliverables:** Broadcast playback state deltas over WebSocket per user profile so "Continue Watching" updates in `<1s` across browser, TV, and mobile sessions.
  - **Allowed Paths:** `crates/umh-api/src/ws/**`, `apps/web/src/lib/stores/**`

### Stage 5: Flutter Parity, Multi-Device Sync & v1.1 Production Release
*Brings native Mobile, TV, and Desktop apps to parity, adds mobile camera backup & BLAKE3 sync, and hardens containers.*

- **Subphase 5.1.1 — Shared `client_core` Photos, Music & Interactive File Transfers** | Skill: `flutter-multiplatform-agent` | `85 mins / 125k tokens (XL)`
  - **Deliverables:** Expose Photo Gallery/Timeline, Music audio player, chunked file upload/download with resume, and expiring share link creation in `packages/client_core`, wired into `apps/mobile` and `apps/desktop`.
  - **Allowed Paths:** `packages/client_core/**`, `apps/mobile/**`, `apps/desktop/**`
- **Subphase 5.1.2 — Mobile Camera Auto-Backup & BLAKE3 Folder Sync** | Skill: `flutter-multiplatform-agent` | `85 mins / 125k tokens (XL)`
  - **Deliverables:** Implement background camera-roll incremental upload (Android WorkManager / iOS BGTaskScheduler) with BLAKE3 deduplication + conflict-safe `.umh-versions` desktop folder sync.
  - **Allowed Paths:** `packages/client_core/**`, `apps/mobile/**`, `apps/desktop/**`
- **Subphase 5.2.1 — NAS-Ready Docker (`PUID`/`PGID`), Jellyfin-FFmpeg & Helm Hardening** | Skill: `rust-systems-agent` + `security-auditor-agent` | `65 mins / 95k tokens (L)`
  - **Deliverables:** Update `docker/` multi-stage Dockerfiles to bundle Jellyfin-FFmpeg + VAAPI/QSV drivers, support `PUID`/`PGID` for Synology/TrueNAS/Unraid, and verify Helm chart + Prometheus/Grafana alerts.
  - **Allowed Paths:** `docker/**`, `docker-compose*.yml`, `deploy/helm/**`
- **Subphase 5.2.2 — End-to-End Verification & `V1_1_0_PRODUCTION_SIGN_OFF.md`** | Skill: `subphase-gatekeeper` | `60 mins / 80k tokens (L)`
  - **Deliverables:** Run full cross-platform CI matrix (Rust, Web, Flutter, Docker, Helm, Cloudflare Pages/Worker, `cargo audit`), capture updated UI screenshots, and generate the signed-off production readiness scorecard.
  - **Allowed Paths:** `docs/**`, `.github/workflows/**`
