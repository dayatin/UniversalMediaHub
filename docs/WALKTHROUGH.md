# Universal Media Hub (UMH) — Comprehensive Project Walkthrough (`v1.1.0`)

**Universal Media Hub (UMH)** is an open-source, self-hosted, multi-platform adaptive media platform, photo gallery, distributed file manager, and encrypted storage hub built in **Rust** (`umh-host`, `umh-relay`, `umh-cli`), **SvelteKit 2** (`apps/web`), **TypeScript / Cloudflare Workers** (`apps/cf-discovery`), and **Flutter** (`apps/mobile`, `apps/tv`, `apps/desktop` sharing `packages/client_core`).

> **Milestone & Release State:** All **17 V2 Production Roadmap Subphases (`1.1.1`–`5.2.2`) across Stages 1–5** are complete and signed off in [V1_1_0_PRODUCTION_SIGN_OFF.md](./V1_1_0_PRODUCTION_SIGN_OFF.md) (building upon the [v1.0.0 baseline](./V1_0_0_RELEASE_SIGN_OFF.md)). See [ROADMAP_V2_PRODUCTION_TRACKER.md](./ROADMAP_V2_PRODUCTION_TRACKER.md) for per-subphase verification proofs and commits.

---

## Table of Contents

1. [Architecture & Workspace Overview](#1-architecture--workspace-overview)
2. [V2 (`v1.1.0`) Highlights & Enhancements](#2-v2-v110-highlights--enhancements)
3. [Running UMH & First-Time Setup (`umh-host`)](#3-running-umh--first-time-setup-umh-host)
4. [Authentication, Multi-User RBAC & Storage Containment](#4-authentication-multi-user-rbac--storage-containment)
5. [Web Workspace Walkthrough (`#media`, `#storage`, `#files`, `#platform`, `#admin`)](#5-web-workspace-walkthrough)
6. [CMAF Streaming Engine, Photo Timeline & Local AI](#6-cmaf-streaming-engine-photo-timeline--local-ai)
7. [Cloudflare Free-Tier Control Plane, Tailscale HTTPS & Cross-Platform Clients](#7-cloudflare-free-tier-control-plane-tailscale-https--cross-platform-clients)
8. [NAS Docker, Kubernetes Helm, Backups & Verification Matrix](#8-nas-docker-kubernetes-helm-backups--verification-matrix)

---

## 1. Architecture & Workspace Overview

UMH is organized as a Rust workspace of **17 crates** and **2 service daemons**, paired with a SvelteKit Web SPA, a Cloudflare Discovery Worker, native Flutter applications, and typed CLI/SDK tooling:

| Layer | Workspace Paths | Core Responsibilities |
| :--- | :--- | :--- |
| **Host & Relay Daemons** | `services/host/` (`umh-host`), `services/relay/` (`umh-relay`) | Axum HTTP/REST + WebSocket server, embedded SPA (`rust-embed`), SQLite WAL persistence, FFmpeg ABR orchestration, `StorageAgent` peer mode, zero-knowledge Layer-4 blind relay (`9090`/`9091`) |
| **API Gateway & Streaming** | `crates/umh-api/`, `crates/umh-streaming/`, `crates/umh-media/` | `/api/v1` router, exact-origin CORS + Chromium PNA middleware, 4-stage CMAF (`fMP4`) playback engine, GPU auto-probe, FFprobe indexing, scan-time WebVTT trickplay sprites, optional R2 asset mirror |
| **Storage, Files & Search** | `crates/umh-storage/`, `crates/umh-files/`, `crates/umh-indexing/`, `crates/umh-core/` | `StorageSandbox` OS containment, `StorageBackend` + `OpenDalBackend` (S3, Cloudflare R2, Backblaze B2, WebDAV, SFTP), SQLite dual-pool WAL + FTS5/trigram search, `.umh-staging`, `.umh-versions`, BLAKE3 delta sync |
| **Identity, Security & Crypto** | `crates/umh-identity/`, `crates/umh-security/`, `crates/umh-crypto/` | Argon2id password hashing, 4-role RBAC, per-root ACLs (`None`/`ReadOnly`/`ReadWrite`), sliding-window rate limits, Ed25519 QR/short-code pairing, BLAKE3 audit chain, `UMHENCB1` backups |
| **Networking, Federation, AI & Plugins** | `crates/umh-networking/`, `crates/umh-federation/`, `crates/umh-ai/`, `crates/umh-plugins/`, `crates/umh-pdk/` | LAN discovery/casting (mDNS/SSDP/DLNA), `cf-discovery` registration, mutual-auth `umh-agent` federation & Ed25519 capability streaming, opt-in `.onnx` AI (`0 MB` AI RAM when off), `wasmtime` plugins |
| **CLI & SDKs** | `crates/umh-cli/`, `crates/umh-sdk/`, `packages/sdk-ts/`, `packages/sdk-py/`, `templates/wasm-plugin/` | `umh-cli` (`ping`, `sync`), typed Rust/TypeScript/Python SDKs, Scalar OpenAPI docs (`/docs`), Wasm plugin template |
| **Web SPA & Edge Worker** | `apps/web/`, `apps/cf-discovery/` | SvelteKit 2 + Tailwind cinema UI (17 WCAG AA themes, Midnight default), zero-knowledge Cloudflare Workers + KV short-code discovery (`100k req/day` free tier) |
| **Native Flutter Clients** | `packages/client_core/`, `apps/mobile/`, `apps/tv/`, `apps/desktop/` | Shared `client_core` (API, `ServerConnectionNotifier`, `media_kit`, Drift SQLite cache, RFC 8439 encrypted downloads, pure-Dart `Blake3Hasher`, delta sync) driving Android Mobile, Android TV, and Desktop |
| **Deployment & Packaging** | `docker/`, `docker-compose*.yml`, `deploy/helm/umh/`, `deploy/observability/`, `packaging/` | NAS `PUID`/`PGID` Dockerfiles with `jellyfin-ffmpeg7` + VA-API/QSV drivers, Compose overlays (`nas`, `gpu`, `cloudflare`, `observability`), Helm v2 chart, Windows/Linux/macOS installers |

---

## 2. V2 (`v1.1.0`) Highlights & Enhancements

### Stage 1 — CI Hygiene, Split-Origin Security & Anti-Phishing
- **Supply Chain & Multi-OS CI:** Workspace tests pass cleanly across runners alongside `cargo fmt`, `cargo clippy -- -D warnings`, `cargo deny check`, `cargo audit`, and CycloneDX 1.5 JSON SBOM generation in [.github/workflows/security_audit.yml](../.github/workflows/security_audit.yml).
- **Dynamic Version & Mode Badges:** UI badges sync dynamically from runtime metadata and label **`Cloudflare Pages Edge SPA`** vs **`Single-Binary Embedded SPA`** by origin.
- **Exact-Origin CORS + PNA ([crates/umh-api/src/router.rs](../crates/umh-api/src/router.rs)):** Eliminated wildcard `*.pages.dev` and `*.workers.dev` patterns; only explicitly allowlisted exact origins (`remote_access.json` / `UMH_ALLOWED_WEB_ORIGINS`) receive `Access-Control-Allow-Origin` and Chromium `Access-Control-Allow-Private-Network: true`.
- **Anti-Phishing `?hub=` Trust Gate ([HubTrustModal.svelte](../apps/web/src/lib/components/auth/HubTrustModal.svelte)):** `?hub=<URL>` query overrides probe `/api/v1/system/ping`, display the target node's cryptographic fingerprint (`UMH-DEV-...`), and require explicit confirmation before saving to `localStorage`.

### Stage 2 — Cloudflare Free-Tier Control Plane & R2 Offload
- **Zero-Knowledge Discovery Worker ([apps/cf-discovery/src/index.ts](../apps/cf-discovery/src/index.ts)):** `POST /register`, `GET /resolve/:code`, and `DELETE /revoke` backed by Cloudflare KV store only Ed25519 public keys, visual fingerprints, and Tailscale/LAN/Relay URLs; `umh-host` supports opt-in heartbeats via `UMH_DISCOVERY_WORKER_URL`, and Web/Flutter clients resolve short hub codes before falling back to `/umh-config.json`.
- **Cloudflare R2 Offload (`<= 10 GB` Free Tier, `$0` Egress):**
  - [crates/umh-media/src/r2_cache.rs](../crates/umh-media/src/r2_cache.rs) optionally mirrors posters, photo thumbnails, and trickplay sprites to S3-compatible R2 CDN URLs.
  - `umh-host --backup-now` and scheduled backup tasks push Argon2id + ChaCha20-Poly1305 encrypted `UMHENCB1` snapshots to R2 with configurable retention pruning.
  - **Terms of Service Guardrail:** Bulk video bytes never traverse public Cloudflare Tunnels—streaming stays on Tailscale HTTPS, LAN, WireGuard, or `umh-relay`.

### Stage 3 — Distributed `umh-agent` Nodes & Native Cloud (`OpenDAL`)
- **`umh-agent` Enrollment & Direct Peer Streaming ([services/host/src/main.rs](../services/host/src/main.rs), [services/host/src/agent.rs](../services/host/src/agent.rs)):**
  ```powershell
  umh-host -r StorageAgent --hub https://daya.tail393c57.ts.net --pair-code XXXX-XXXX --watch D:\Media
  ```
  Pairs to a Primary Hub with mutual Noise/X25519 or Tailscale mTLS (`--tailscale-mtls`), pushes incremental folder diffs, and streams files directly to clients using short-lived (`<= 15m`) Ed25519 capability tokens—falling back blindly through `umh-relay` behind symmetric NAT.
- **1-Click Agent Onboarding Wizard ([RemoteAgentWizardModal.svelte](../apps/web/src/lib/components/storage/RemoteAgentWizardModal.svelte), [packaging/agent/](../packaging/agent/install-umh-agent.ps1)):** Generates a QR code and copyable PowerShell / Bash / Docker commands pre-populated with a 5-minute pairing code.
- **Native Cloud & NAS Storage via Apache OpenDAL ([crates/umh-storage/src/backend.rs](../crates/umh-storage/src/backend.rs)):** `StorageBackend` + `OpenDalBackend` connect directly to **Amazon S3**, **Cloudflare R2**, **Backblaze B2**, **WebDAV**, and **SFTP** with encrypted credentials stored at rest in SQLite and a native **Add Cloud Bucket** form ([AddCloudBucketModal.svelte](../apps/web/src/lib/components/storage/AddCloudBucketModal.svelte)) in Storage Studio.

### Stage 4 — Cinema UI/UX Modernization & High-Performance Streaming
- **Midnight Default & Unified `Ctrl+K` Search ([Shell.svelte](../apps/web/src/lib/components/Shell.svelte), [Header.svelte](../apps/web/src/lib/components/Header.svelte)):** Midnight is the default theme (17 WCAG AA themes available), redundant search bars were consolidated into one `Ctrl+K` command/search bar + contextual filter pills, and unauthenticated visitors see a clean full-screen Sign-In / Bootstrap view.
- **Storage Studio Progressive Disclosure & Persistent Audio Mini-Player:** The Storage Onboarding Guide lives inside a collapsible slide-over drawer ([StorageOnboardingGuide.svelte](../apps/web/src/lib/components/storage/StorageOnboardingGuide.svelte)) so drives/nodes are immediately visible; [AudioMiniPlayer.svelte](../apps/web/src/lib/components/player/AudioMiniPlayer.svelte) docks persistently across all Web routes.
- **CMAF (`fMP4`), WebCodecs Probe, Startup GPU Probe, Trickplay & WS Watch Sync:**
  - `umh-streaming` muxes HLS streams using CMAF (`fMP4`) for native HEVC/AV1 `DirectStream`, paired with client `MediaCapabilities` / `WebCodecs` probing ([webCodecsProbe.ts](../apps/web/src/lib/components/player/webCodecsProbe.ts)).
  - Startup GPU probing detects `NVENC`, `QSV`, `VA-API`, and `VideoToolbox` with graceful `libx264` + HDR→SDR tone-mapping fallback.
  - Library scans generate WebVTT trickplay sprite sheets asynchronously, and per-profile WebSocket watch-progress deltas keep **Continue Watching** synchronized in `<1s` across browser, mobile, and TV sessions.

### Stage 5 — Flutter Feature Parity, Camera Auto-Backup, BLAKE3 Sync & NAS/Helm Hardening
- **Mobile & Desktop Feature Parity (`packages/client_core`, `apps/mobile`, `apps/desktop`):** Shared Photo Timeline + EXIF viewer (`UmhPhotoTimelineSliver`), Music player + persistent `UmhAudioMiniPlayerBar`, chunked uploads, `ResumableDownloader` HTTP `Range` transfers with pause/resume, and `/api/v1/shares` expiring share management.
- **Incremental Camera Auto-Backup & BLAKE3 Folder Sync:** Pure-Dart `Blake3Hasher` ([blake3.dart](../packages/client_core/lib/src/sync/blake3.dart)) deduplicates mobile camera rolls against Hub `/api/v1/sync/manifest` wired to native Android `WorkManager` ([CameraBackupWorker.kt](../apps/mobile/android/app/src/main/kotlin/com/umh/mobile/mobile/CameraBackupWorker.kt)) and iOS `BGTaskScheduler` ([AppDelegate.swift](../apps/mobile/ios/Runner/AppDelegate.swift)). On Desktop, `DesktopFolderSyncNotifier` ([desktop_folder_sync.dart](../packages/client_core/lib/src/sync/desktop_folder_sync.dart)) performs recursive BLAKE3 chunk-delta sync with `.umh-versions` snapshots and `.conflict-<device>-<ts>` divergence preservation.
- **NAS Docker (`PUID`/`PGID`), Jellyfin-FFmpeg7 & Helm Hardening:** [Dockerfile.host](../docker/Dockerfile.host) and [Containerfile.host](../docker/Containerfile.host) bundle `jellyfin-ffmpeg7` (`7.1.4-Jellyfin`) + VA-API/Intel QSV/OpenCL drivers and [docker-entrypoint.sh](../docker/docker-entrypoint.sh); [deploy/helm/umh/](../deploy/helm/umh/values.yaml) adds `/tmp` `emptyDir` backing for `readOnlyRootFilesystem: true`, chart `version`/`appVersion` `1.1.0`, and all 12 verified Prometheus alert rules.

---

## 3. Running UMH & First-Time Setup (`umh-host`)

### Option A: Windows Automated Setup (Recommended on Windows)
```powershell
# Standard user (HKCU logon auto-start + Tailscale HTTPS serve + starts umh-host):
.\packaging\services\windows\setup-windows.ps1 -WaitForTailscale -CloudflarePagesUrl https://umh-dayatin.pages.dev

# Administrator PowerShell (adds Windows Firewall rule + optional Windows Service):
.\packaging\services\windows\setup-windows.ps1 -InstallService
```

### Option B: Run Native Rust Binary Directly
```powershell
# Localhost + Wi-Fi + Tailscale ready (Hybrid = Primary Hub + Local Storage)
cargo run --release --bin umh-host -- -b 0.0.0.0:8080 --role Hybrid
```
Built-in endpoints on port `8080`:
- **Embedded Web UI:** `http://127.0.0.1:8080/`
- **Interactive API Docs (Scalar) & OpenAPI JSON:** `http://127.0.0.1:8080/docs`, `/api/openapi.json`
- **Health & Prometheus Metrics:** `/health`, `/health/liveness`, `/health/readiness`, `/metrics`, `/api/v1/system/ping`

### Option C: Docker / NAS Compose
```bash
cp packaging/reverse-proxy/umh.env.example .env
docker compose up -d

# Synology / TrueNAS / Unraid PUID/PGID remap + Intel QSV / VA-API GPU:
PUID=1026 PGID=100 docker compose -f docker-compose.yml -f docker-compose.nas.yml -f docker-compose.gpu.yml up -d
```
Additional overlays: [docker-compose.cloudflare.yml](../docker-compose.cloudflare.yml) (`cloudflared` / `caddy`) and [docker-compose.observability.yml](../docker-compose.observability.yml) (Prometheus + Grafana).

### First-Run Bootstrap Token (`SuperAdmin` Creation)
1. When `umh-host` boots with an empty `umh.db`, it logs a 256-bit **First-Run Setup Bootstrap Token** and writes `setup_token.txt` into `<UMH_DATA_DIR>` (default `data/`).
2. Open the Web UI → **Initial Host Setup Wizard** (or **Enroll Storage Root** in Storage Studio) → paste the token, choose your `SuperAdmin` username, profile name, and password (`8–256` chars, Argon2id-hashed).
3. Once redeemed, `setup_token.txt` is automatically deleted and first-run bootstrap locks permanently.

![First-Run Bootstrap Token Gate](screenshots/03_enroll_modal_token_gate.png)

---

## 4. Authentication, Multi-User RBAC & Storage Containment

UMH persists accounts, household profiles, JWT/refresh rotation sessions (`auth_sessions`), enrolled devices, root ACLs, encrypted cloud bucket credentials, and the BLAKE3 audit chain in SQLite WAL (`data/host/umh.db`) alongside the host cryptographic identity seed (`data/host/identity.seed`).

| Role | Hub Admin & Users | Storage Roots & Scans | Media, Photos, Files & Shares |
| :--- | :--- | :--- | :--- |
| **`SuperAdmin`** (`super_admin`) | Create/suspend/delete users, reset passwords, assign roles, set Root ACLs, configure Remote Access/CORS, trigger encrypted backups | Enroll local/cloud/federated roots, edit, probe, unmount, trigger scans | Full access across all enrolled roots |
| **`HostAdmin`** (`host_admin`) | View Admin telemetry/metrics/transcodes (`403` on user/ACL management) | Enroll/manage owned storage nodes, run scans | Access per root permissions & pairings |
| **`StandardUser`** (`standard_user`) | Self-service profile switching, password change, device approval | Read/browse granted roots (`403` on admin/enroll) | Stream media, personal lists/albums, mutate `ReadWrite` granted roots, create share links |
| **`GuestUser`** (`guest_user`) | Minimal access | Strictly limited to explicitly granted roots | Read-only streaming/download on granted roots (`403` on mutations, shares, pairing) |

### Physical Path Jailing (`StorageSandbox`)
Every storage root passes through [crates/umh-storage/src/containment.rs](../crates/umh-storage/src/containment.rs):
- Blocks whole root drives (`C:\`, `/`), OS system directories (`Windows`, `Program Files`, `/etc`, `/usr`, `/bin`, `/System`), and single-file roots.
- Canonicalizes symlinks and NTFS junctions, rejecting `..`, `%2e%2e`, null bytes, Windows Alternate Data Streams (`:`), and reserved DOS filenames.
- Per-user root ACLs (`None`, `ReadOnly`, `ReadWrite`) hide ungranted roots across Media, Search, Photos, and Files, enforcing `403` on writes to `ReadOnly` roots.

---

## 5. Web Workspace Walkthrough

The SvelteKit SPA synchronizes active views with URL hashes:

| Workspace Tab | Hash | Highlights |
| :--- | :--- | :--- |
| **Media Library** | `#media` | Midnight Cinema default, Hero spotlight, real-time WS Continue Watching & Next Up, Movies / TV Series / Episodes / Lists / Music / Photos tabs, unified `Ctrl+K` FTS5 search, persistent Audio Mini-Player, Grid/List toggle |
| **Storage Studio** | `#storage` | Live physical disk telemetry gauges, visual Host Folder Browser, collapsible Setup Guide drawer, native OpenDAL Cloud Bucket modal, 1-click Remote `StorageAgent` QR/script wizard, Root ACL editor, Federation controls |
| **Remote Files** | `#files` | Dual-pane explorer, chunked upload (`.umh-staging`), HTTP `206` download, inline previews (PDF/Markdown/code/media), `.umh-versions` side-by-side rollback, expiring password/limit-locked `/s/{token}` shares, storage & dedup analytics |
| **Apps & Hub** | `#platform` | Node health/fingerprint (`UMH-DEV-...`), **Remote Access & Single-Domain Setup** (Tailscale/LAN/CORS wizard + 1-click Cloudflare `?hub=` link), QR pairing, OpenAPI `/docs` & `/metrics` |
| **Admin Console** | `#admin` | **Users & Roles** (`SuperAdmin`), CPU/RAM/session telemetry, Live Transcode Supervisor, BLAKE3 audit log explorer + chain verifier + CSV/JSON export, `UMHENCB1` backup & restore |

### Updated `v1.1.0` & Showcase Captures

| `v1.1.0` Midnight Media Hub (`Ctrl+K` & Embedded Mode) | `v1.1.0` Storage Studio Collapsible Setup Guide | `v1.1.0` Remote Files Explorer |
| :---: | :---: | :---: |
| ![v1.1.0 Midnight Media Hub](screenshots/42_v1_1_0_midnight_media.png) | ![v1.1.0 Storage Studio Drawer](screenshots/43_v1_1_0_storage_studio.png) | ![v1.1.0 Remote Files Explorer](screenshots/44_v1_1_0_files_explorer.png) |

| Thumbnails & Episodes View | Storage Studio (Real OS Disk) | Remote Files Batch Actions |
| :---: | :---: | :---: |
| ![Video Thumbnails and Episodes](screenshots/36_ux_thumbnails_and_episodes.png) | ![Storage Studio](screenshots/31_subphase_4_1_2_storage_real_disk.png) | ![Remote Files Batch Actions](screenshots/32_subphase_4_1_2_files_batch_bar.png) |

| Apps & Architecture Hub | Admin Console (Nord Theme) | Mobile Layout (`375px`) |
| :---: | :---: | :---: |
| ![Apps & Architecture Hub](screenshots/10_platform_architecture_hub.png) | ![Admin Console](screenshots/25_subphase_2_1_2_admin_nord.png) | ![Mobile 375px](screenshots/28_subphase_3_1_1_mobile_375.png) |

---

## 6. CMAF Streaming Engine, Photo Timeline & Local AI

### 4-Stage CMAF (`fMP4`) Video Engine (`crates/umh-streaming`)
Clicking **Play** (`POST /api/v1/streaming/sessions`) combines client `WebCodecs`/`MediaCapabilities` telemetry with server GPU capabilities to choose `DirectPlay` → `DirectStream` (CMAF `fMP4` remux for HEVC/AV1) → `AudioTranscode` → `FullTranscode` (`NVENC`/`QSV`/`VA-API`/`VideoToolbox` or `libx264` + HDR→SDR tone-mapping fallback and bounded LRU segment cache):
- Supports `.mp4`, `.mkv`, `.mov`, `.avi`, `.webm`, multi-audio tracks, WebVTT/SRT subtitles with live style/offset controls, scan-time WebVTT trickplay sprite previews, PiP (`P`), **Collection** drawer, **Next** queue, and `<1s` WebSocket watch-progress sync.

| Player Scrubber & Collection Drawer | `.mp4` (`AudioTranscode`) | `.mov` (`DirectStream` Remux) |
| :---: | :---: | :---: |
| ![Player Seek and Collection](screenshots/39_ux_player_seek_and_collection.png) | ![MP4 Playing](screenshots/40_movie_mp4_playing.png) | ![MOV Playing](screenshots/41_movie_mov_playing.png) |

### Photo Gallery, Map, Non-Destructive Editor & Opt-In AI
- **Timeline, EXIF & Map:** Virtualized timeline with date scrubber, EXIF drawers, Mercator GPS cluster map, lightbox viewer, per-profile albums, slideshow mode, and streaming Batch ZIP export.
- **Non-Destructive Photo Editor:** Rotate, flip, crop, brightness/contrast/saturation/grayscale/sepia with `.umh-versions` originals retained for 1-click rollback.
- **Local AI (`UMH_ENABLE_LOCAL_AI=1`, default `false`):** Runs `.onnx` models locally via `AiResourceGovernor` (RAM/CPU caps + automatic preemption during video playback) for face clustering and semantic search—consuming **`0 MB` AI RAM** when disabled.

![Photo Lightbox View](screenshots/29_subphase_4_1_1_photo_lightbox.png)

---

## 7. Cloudflare Free-Tier Control Plane, Tailscale HTTPS & Cross-Platform Clients

### Split Control/Data Architecture
- **Cloudflare Pages (`https://umh-dayatin.pages.dev`):** Serves static SPA assets and `/umh-config.json` globally at `$0`.
- **Cloudflare Workers + KV (`apps/cf-discovery`):** Resolves short Hub codes (`XXXX-XXXX`) using Ed25519-signed endpoint records (`0` media bytes).
- **Cloudflare R2 (`<= 10 GB` Free Tier):** Optional CDN cache for posters/thumbnails/trickplay sprites and encrypted `UMHENCB1` backups.
- **Direct Media Data Plane:** Bulk media streams stay on **Tailscale HTTPS** (`tailscale serve --bg 8080`, e.g. `https://<node>.<tailnet>.ts.net`), **LAN Wi-Fi**, **WireGuard/Headscale**, or self-hosted **`umh-relay`** E2EE tunnels (`umh-host --relay umh-relay://<VPS-IP>:9090`).

### Client Capability Matrix (`v1.1.0`)

| Client | Path | Discovery & Security | Features Available |
| :--- | :--- | :--- | :--- |
| **Web SPA** | `apps/web` | `?hub=` (`UMH-DEV-...` trust modal), `localStorage`, same-origin, `/umh-config.json`, Discovery Worker | Full suite: Movies/Series/Music/Photos, CMAF Player, Photo Map/Editor/AI, Dual-Pane Files & Transfers, Expiring Shares, Storage Studio (OpenDAL + Agents), Admin Console |
| **Desktop (Win/Linux)** | `apps/desktop` | `ServerConnectionNotifier` (`umh://connect` + `UMH-DEV-...`), custom tray & shortcuts (`Ctrl+1..5`, `Ctrl+B`, `F11`) | `media_kit` playback, Movies/Series/Music/Photos, persistent `UmhAudioMiniPlayerBar`, Remote Files (chunked upload, resumable download, share links), **BLAKE3 Folder Sync** (`.umh-versions` + `.conflict`) |
| **Mobile (Android/iOS)** | `apps/mobile` | `ServerConnectionNotifier` (`umh://connect` + `UMH-DEV-...`), phone bottom nav / tablet rail | PiP video player, Music + persistent mini-player, Photo Timeline, resumable downloads & expiring share links, encrypted offline downloads (`ChaCha20-Poly1305`), **Camera Auto-Backup** (BLAKE3 dedup + `WorkManager` / `BGTaskScheduler`) |
| **Android TV** | `apps/tv` | D-pad `showServerConnectDialog` (`umh://connect` / domain override) | 10-foot overscan-safe Leanback UI (`FocusTraversalGroup`, visible focus rings), Hero Spotlight, Movies & Series swimlanes, `TvPlayerScreen` |
| **CLI & SDKs** | `crates/umh-cli`, `packages/sdk-ts`, `packages/sdk-py`, `crates/umh-sdk` | `--url` + `--token` | `umh-cli ping`, bidirectional BLAKE3 chunk-delta folder `sync`, typed REST/WS SDK clients |

---

## 8. NAS Docker, Kubernetes Helm, Backups & Verification Matrix

- **Automated Database Safety & Encrypted Backups (`UMHENCB1`):**
  - `umh-host --migrate-check` runs `PRAGMA quick_check(10)` and snapshots `umh.db.pre-upgrade-v<N>.bak` prior to schema migrations.
  - `umh-host --backup-now --backup-passphrase "<SECRET>"` (or scheduled `UMH_BACKUP_ENABLED=1`) writes Argon2id + ChaCha20-Poly1305 archives restorable via `--restore` and optionally mirrored/pruned on Cloudflare R2.
- **NAS Docker & Kubernetes Helm:**
  - `docker/Dockerfile.host` & `docker/Containerfile.host` bundle `jellyfin-ffmpeg7` + VA-API/QSV drivers and remap UID/GID via `PUID`/`PGID` + `gosu` ([docker-compose.nas.yml](../docker-compose.nas.yml)).
  - Helm v2 ([deploy/helm/umh/](../deploy/helm/umh/values.yaml)) enforces single-writer safety (`replicas: 1`) under SQLite/Litestream, scales stateless Pods via HPA/PDB under PostgreSQL, mounts memory `/tmp` `emptyDir`s for `readOnlyRootFilesystem: true`, and exposes 12 verified Prometheus alert rules alongside 4 Grafana dashboards ([deploy/observability/](../deploy/observability/prometheus/alerts.yml)).

### Verified Release Ledger (`v1.1.0`)
Full command outputs are recorded in [V1_1_0_PRODUCTION_SIGN_OFF.md](./V1_1_0_PRODUCTION_SIGN_OFF.md):
- **Rust (`cargo fmt`, `cargo clippy -- -D warnings`, `cargo test --workspace`, `cargo deny check`, `cargo audit`):** **605 / 605 tests passed across 98 suites** (`0` failed, `0` ignored).
- **Web & Worker (`apps/web`, `apps/cf-discovery`):** `svelte-check` (`0` errors/warnings), **138 / 138** Web Vitest tests, `vite build`; **3 / 3** Worker Vitest tests, `tsc --noEmit`, `wrangler deploy --dry-run`.
- **Flutter (`packages/client_core`, `apps/mobile`, `apps/desktop`, `apps/tv`):** `0` analyzer issues across all 4 packages; **79 / 79** (`client_core`), **7 / 7** (`mobile`), **8 / 8** (`desktop`), and **5 / 5** (`tv`) tests passed.
- **Containers, Helm & Live E2E:** `helm lint --strict` passed across `sqlite`, `litestream + gpu + monitoring`, and `postgres` HA profiles; Podman Debian Bookworm verified `jellyfin-ffmpeg7`, VA-API drivers, and `PUID=1026 PGID=100` remap; live `umh-host.exe` Edge E2E returned `HTTP 200` health/metrics/ping probes with **0 console errors, 0 page errors, and 0 HTTP 5xx responses**.

### Related Documentation
- [USER_GUIDE.md](./USER_GUIDE.md) — End-user guide for setup, streaming, photos, files, and pairing
- [CONFIGURATION_GUIDE.md](./CONFIGURATION_GUIDE.md) — Complete CLI flags, env vars, Tailscale, Cloudflare, and proxy options
- [DEPLOYMENT_DOCKER_NAS_CLOUDFLARE.md](./DEPLOYMENT_DOCKER_NAS_CLOUDFLARE.md) — Docker, NAS (`PUID`/`PGID`), GPU, and Cloudflare setups
- [DEPLOYMENT_KUBERNETES_HA.md](./DEPLOYMENT_KUBERNETES_HA.md) — Helm v2 deployment and SQLite/Litestream/PostgreSQL HA modes
- [V1_1_0_PRODUCTION_SIGN_OFF.md](./V1_1_0_PRODUCTION_SIGN_OFF.md) — Signed-off `v1.1.0` production scorecard (`9.7 / 10`)
