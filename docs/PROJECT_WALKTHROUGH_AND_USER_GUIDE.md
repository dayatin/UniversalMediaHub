# Universal Media Hub (UMH v2.0.0) — Complete Project Walkthrough & User Guide

> **One Guide, Everything Covered:** Architecture walkthrough, zero-overhead quick start, step-by-step remote/distributed storage onboarding for **every device & OS** (Windows, Linux, macOS, laptops, desktops, NAS, USB drives, cloud buckets, Android, iOS, Android TV), and practical instructions to **stream, access, sync, and transfer** videos, audio/music, photos, documents, and files effortlessly.

**Release Context:** Reflects **UMH `v2.0.0`** (evolved incrementally from `v1.1.0`, all Stages 0–9 and `GAP-01`–`GAP-11` complete per [V2_0_0_PRODUCTION_SIGN_OFF.md](../V2_0_0_PRODUCTION_SIGN_OFF.md) and [V1_1_0_PRODUCTION_SIGN_OFF.md](./V1_1_0_PRODUCTION_SIGN_OFF.md)).  
**Related Quick Docs:** [README.md](../README.md) · [ONBOARDING.md](../ONBOARDING.md) · [CONFIGURATION_GUIDE.md](./CONFIGURATION_GUIDE.md) · [PLATFORM_CAPABILITIES.md](./PLATFORM_CAPABILITIES.md)

---

## Table of Contents

1. [What Universal Media Hub Is (The 60-Second Mental Model)](#1-what-universal-media-hub-is-the-60-second-mental-model)
2. [Architecture & Repository Walkthrough](#2-architecture--repository-walkthrough)
3. [Zero-Overhead Quick Start (Choose Your Setup Path)](#3-zero-overhead-quick-start-choose-your-setup-path)
4. [First-Run Setup, Accounts, Profiles & Security](#4-first-run-setup-accounts-profiles--security)
5. [Onboarding Remote & Distributed Storage (Every Device & OS)](#5-onboarding-remote--distributed-storage-every-device--os)
   - [5.1 Quick Decision Matrix](#51-quick-decision-matrix)
   - [5.2 Windows PC / Laptop](#52-windows-pc--laptop)
   - [5.3 Linux Desktop / Laptop / Server / Raspberry Pi](#53-linux-desktop--laptop--server--raspberry-pi)
   - [5.4 macOS (Apple Silicon / Intel)](#54-macos-apple-silicon--intel)
   - [5.5 External USB / Thunderbolt Drives](#55-external-usb--thunderbolt-drives)
   - [5.6 NAS Devices (Synology, TrueNAS, Unraid, SMB/NFS)](#56-nas-devices-synology-truenas-unraid-smbnfs)
   - [5.7 Native Cloud & Remote Buckets (R2, S3, B2, WebDAV, SFTP)](#57-native-cloud--remote-buckets-r2-s3-b2-webdav-sftp)
   - [5.8 Android Phones & Tablets](#58-android-phones--tablets)
   - [5.9 iOS & iPadOS (iPhone & iPad)](#59-ios--ipados-iphone--ipad)
   - [5.10 Android TV / Google TV](#510-android-tv--google-tv)
   - [5.11 Devices Behind CGNAT / Strict Firewalls](#511-devices-behind-cgnat--strict-firewalls)
   - [5.12 Honest OS Capability & Limitation Matrix](#512-honest-os-capability--limitation-matrix)
6. [Easy Low-Overhead Networking (One Domain Everywhere)](#6-easy-low-overhead-networking-one-domain-everywhere)
   - [6.1 4-Tier Connectivity Fabric (`TransportManager`)](#61-4-tier-connectivity-fabric-transportmanager)
   - [6.2 Recommended Zero-Cost Setup: Tailscale HTTPS](#62-recommended-zero-cost-setup-tailscale-https)
   - [6.3 Cloudflare Free-Tier Control Plane & ToS Rules](#63-cloudflare-free-tier-control-plane--tos-rules)
   - [6.4 One-Step Pairing (`QR`, `XXXX-XXXX`, `umh://connect`)](#64-one-step-pairing-qr-xxxx-xxxx-umhconnect)
7. [Accessing, Streaming, Transferring & Syncing Every Content Type](#7-accessing-streaming-transferring--syncing-every-content-type)
   - [7.1 Videos (Movies, TV Series, Episodes, Home Videos)](#71-videos-movies-tv-series-episodes-home-videos)
   - [7.2 Audio & Music](#72-audio--music)
   - [7.3 Photos & Image Libraries (+ Optional Offline AI)](#73-photos--image-libraries--optional-offline-ai)
   - [7.4 Files, Documents & Expiring Share Links](#74-files-documents--expiring-share-links)
   - [7.5 Continuous Multi-Device Folder Sync](#75-continuous-multi-device-folder-sync)
8. [Web/PWA & Native App Workspace Walkthrough](#8-webpwa--native-app-workspace-walkthrough)
9. [Backups, Monitoring, Administration & Maintenance](#9-backups-monitoring-administration--maintenance)
10. [CLI & Environment Variable Cheat Sheet](#10-cli--environment-variable-cheat-sheet)
11. [Troubleshooting & FAQ](#11-troubleshooting--faq)

---

## 1. What Universal Media Hub Is (The 60-Second Mental Model)

Universal Media Hub (**UMH**) turns your existing **PCs, laptops, NAS/servers, external USB drives, phones, tablets, and optional cloud buckets** into a single **personal, zero-trust media & file mesh** — without paying for cloud storage subscriptions, giving up privacy, or fighting router port forwarding.

Think of UMH as **four clean building blocks**:

| Building Block | Binary / App | What It Does | When You Need It |
| :--- | :--- | :--- | :--- |
| **Standalone Device Node** | `umh-node` (`services/node`) | Lightweight, zero-backend node you run on any Windows/Linux/macOS computer. Gives that machine its own Ed25519/X25519 identity (`UMH-DEV-...`), local SQLite WAL catalog, removable-drive tracking, and optional Hub link. | Simplest way to turn any PC/laptop into an independent storage node with **zero central server**. |
| **Primary Hub / StorageNode / StorageAgent** | `umh-host` (`services/host`) | Full Axum HTTP/WS server with embedded SvelteKit Web SPA (`rust-embed`), FFmpeg CMAF transcoding, multi-user RBAC, Storage Studio, Photo AI, and federation. Supports roles: `PrimaryHub`, `Hybrid`, `StorageNode`, and `StorageAgent`. | Your main always-on "brain" (PC, NAS, home server) **or** a remote storage agent paired into it. |
| **Zero-Knowledge Blind Relay** | `umh-relay` (`services/relay`) | Tiny standalone Layer-4 TCP forwarder (`9090` control / `9091` data) with bounded 256 KB dual ring buffers (512 KB/stream). Sees **zero plaintext** — only opaque AEAD-encrypted streams. | Only if two devices sit behind strict symmetric CGNAT/firewalls and neither Tailscale nor direct P2P can punch through. |
| **Client Apps & Edge Control Plane** | `apps/web`, `apps/mobile`, `apps/desktop`, `apps/tv`, `umh-cli`, `apps/cf-discovery` | Watch, listen, browse photos, transfer files, sync folders, and manage your mesh from any browser/PWA, phone, tablet, laptop, TV, or terminal. `apps/cf-discovery` is an **optional** Cloudflare Worker for short-code lookup and WebRTC signaling. | Wherever you want to consume, back up, or manage your content. |

**Core Design Guarantees:**
- **Your media bytes stay on your devices.** Cloudflare Pages hosts only the static UI shell (`apps/web/build`), and `apps/cf-discovery` handles only tiny signed endpoint records / signaling — **never bulk video streams**.
- **Direct-first speed.** Devices automatically try `DirectLan` → `Overlay (Tailscale/WireGuard)` → `WebRtcP2p` → `BlindRelay (E2EE umh-relay)`.
- **Zero-trust by default.** Every device has an Ed25519/X25519 cryptographic identity (`UMH-DEV-...`), every local folder is jailed by `StorageSandbox`, passwords use Argon2id, and cloud secrets are encrypted at rest in SQLite.
- **No FUSE / `rclone` hacks needed for cloud.** S3, Cloudflare R2, Backblaze B2, WebDAV, and SFTP mount natively inside Rust via Apache OpenDAL.

---

## 2. Architecture & Repository Walkthrough

```mermaid
flowchart TB
    subgraph Clients["Client Devices (Connect via 1 Constant Domain or Mesh)"]
        WEB["Web SPA / PWA (apps/web)"]
        MOB["Android & iOS (apps/mobile)"]
        DSK["Win / Linux / macOS (apps/desktop)"]
        TV["Android TV (apps/tv)"]
        CLI["Developer & Sync CLI (umh-cli)"]
    end

    subgraph Edge["Optional Control Plane (Zero Media Bytes)"]
        CFP["Cloudflare Pages (Static PWA)"]
        CFW["cf-discovery Worker (KV / D1 / Opt-In DO)"]
    end

    subgraph DataPlane["Encrypted Media & File Data Plane"]
        LAN["Tier 1: Direct LAN / Wi-Fi"]
        OVL["Tier 2: Tailscale HTTPS / WireGuard"]
        P2P["Tier 3: WebRTC P2P"]
        RLY["Tier 4: Self-Hosted umh-relay (E2EE)"]
    end

    subgraph StorageMesh["Distributed Storage Nodes & Backends"]
        HUB["umh-host (PrimaryHub / Hybrid + FFmpeg CMAF)"]
        AGENT["umh-host (--role StorageAgent) / StorageNode"]
        NODE["umh-node (Standalone Device Node)"]
        CLOUD["OpenDAL (R2 / S3 / B2 / WebDAV / SFTP)"]
    end

    Clients -. "UI & Short-Code Discovery" .-> Edge
    Clients ==> LAN & OVL & P2P & RLY
    LAN & OVL & P2P & RLY ==> HUB & AGENT & NODE
    HUB <-->|"Mutual Auth + Capability Tokens"| AGENT
    HUB & NODE <-->|"Native OpenDAL (No FUSE)"| CLOUD
    HUB & NODE <-->|"Optional R2 Thumbnails & UMHENCB1 Backups"| CLOUD
```

### Complete Workspace Directory Map

| Path | Role & Key Capabilities |
| :--- | :--- |
| **`services/host/`** (`umh-host`) | Main Hub & Agent daemon: Axum REST/WebSocket gateway, embedded SPA, FFmpeg subprocess orchestrator, `StorageAgent` pairing & sync ([main.rs](../services/host/src/main.rs), [agent.rs](../services/host/src/agent.rs)), scheduled `UMHENCB1` backups, optional R2 push, optional `cf-discovery` heartbeat. |
| **`services/node/`** (`umh-node`) | Standalone Universal Device Node binary ([main.rs](../services/node/src/main.rs)) with `--data-dir`, `--bind`, `--name`, `--root`, `--poll-secs`, `--hub-url`, `--healthcheck`, `--print-identity`. |
| **`services/relay/`** (`umh-relay`) | Zero-knowledge Layer-4 blind TCP relay daemon (`9090` control / `9091` data) with bounded ring buffers and replay protection. |
| **`crates/umh-api/`** | HTTP `/api/v1` router, exact-origin CORS + Chromium PNA middleware, WebSockets, Scalar OpenAPI UI (`/docs`), Prometheus (`/metrics`), health probes (`/health/liveness`, `/health/readiness`), and 26 route modules (storage, media, streaming, files, shares, photos, AI, federation, pairing, remote_access, network, sync, admin, casting, etc.). |
| **`crates/umh-storage/`** | Unified `StorageBackend` trait ([backend.rs](../crates/umh-storage/src/backend.rs)): `LocalFsBackend` jailed by `StorageSandbox` (`containment.rs`) + `OpenDalBackend` (S3, R2, B2, WebDAV, SFTP, Fs, Memory). SQLite WAL dual-pool DB (`0011_distributed_mesh_metadata.sql` separates `physical_devices`, `storage_nodes`, `storage_sources`, `logical_libraries`, `logical_files`, `physical_replicas`). |
| **`crates/umh-streaming/`** | 4-stage playback matrix (`DirectPlay` → `DirectStream` CMAF/fMP4 → `AudioTranscode` → `FullTranscode`), GPU auto-probe (`NVENC`/`QSV`/`VA-API`/`VideoToolbox` + `libx264` fallback), and `replica_failover.rs` mid-session multi-source failover. |
| **`crates/umh-media/`** | FFprobe analyzer, `.nfo`/sidecar/TMDb metadata, EXIF extraction, FTS5 catalog, scan-time WebVTT trickplay sprites (`trickplay.rs`), optional R2 thumbnail/poster cache (`r2_cache.rs`). |
| **`crates/umh-files/`** | `UnifiedTransferEngine` (`transfer_engine.rs`) with chunked HTTP `Range` resume, exponential backoff retries, streaming BLAKE3 verification, priority scheduling, and token-bucket bandwidth throttling. |
| **`crates/umh-identity/`**, **`umh-security/`**, **`umh-crypto/`** | Argon2id auth, 4-role RBAC, per-root ACLs, `MeshTokenVerifier`, `KeyRotationRing`, `OfflineRevocationLedger`, BLAKE3 audit chain, encrypted cloud secrets (`cloud_secrets.rs`), `UMHENCB1` backups & R2 push (`r2_backup.rs`). |
| **`crates/umh-networking/`**, **`umh-federation/`** | mDNS/SSDP/DLNA casting, `cf_discovery.rs`, 4-tier `transport_manager.rs`, RFC 5389 STUN, WebRTC signaling (`webrtc.rs`), blind relay dialer (`relay.rs`), mutual-auth `umh-agent` sync, and Ed25519 capability tokens. |
| **`crates/umh-node/`** | Core runtime library behind `umh-node`: persistent Ed25519/X25519 identity, removable-drive `Offline`/`Active` reconciliation, optional `reqwest` Hub link. |
| **`crates/umh-ai/`**, **`umh-plugins/`**, **`umh-pdk/`**, **`umh-core/`**, **`umh-indexing/`** | Opt-in offline `.onnx` AI (`0 MB` RAM when disabled), `wasmtime` plugin sandbox, `MultiRootIndexer`, BLAKE3 sync primitives, OTLP tracing. |
| **`crates/umh-cli/`**, **`crates/umh-sdk/`**, **`packages/sdk-ts/`**, **`packages/sdk-py/`** | Official CLI (`ping`, `sync`, `plugin`, `backup verify`, `token generate`) and typed Rust/TypeScript/Python SDKs. |
| **`apps/web/`** | SvelteKit 2 + Tailwind CSS 3.4 installable PWA (`manifest.webmanifest` + safe app-shell `sw.js` that never caches `/api/` or Range streams). 17 WCAG AA themes (Midnight default), `#media`, `#mesh`, `#storage`, `#files`, `#platform`, `#admin`. |
| **`apps/cf-discovery/`** | TypeScript Cloudflare Worker (`POST /register`, `GET /resolve/:code`, `DELETE /revoke`), KV + D1 schema, opt-in `MeshSignalingRoom` Durable Object (`415` rejects binary media), `DAILY_REQUEST_BUDGET` `429` guardrail ([QUOTAS_AND_DEGRADATION.md](../apps/cf-discovery/QUOTAS_AND_DEGRADATION.md)). |
| **`packages/client_core/`** | Shared Dart/Flutter engine: API client, `ServerConnectionNotifier`, `MeshTransportSelector`, `UnifiedTransferEngine`, `multi_source_failover.dart`, pure-Dart `Blake3Hasher`, `DesktopFolderSyncNotifier`, `UmhPhotoTimelineSliver`, `UmhAudioMiniPlayerBar`, `UmhDeviceMeshPanel`, encrypted offline downloads. |
| **`apps/mobile/`**, **`apps/desktop/`**, **`apps/tv/`** | Native Flutter apps for Android/iOS (phone + tablet), Windows/Linux/macOS desktop, and 10-foot D-pad Android TV / Google TV. |
| **`docker/`**, **`docker-compose*.yml`**, **`deploy/`**, **`packaging/`** | NAS `PUID`/`PGID` Dockerfiles with `jellyfin-ffmpeg7` + VA-API/QSV drivers, GPU/Cloudflare/Observability Compose overlays, Helm v2 chart (SQLite/Litestream/PostgreSQL HA + 12 Prometheus alerts), reverse proxies, OS services, and 1-line `packaging/agent/` scripts. |

---

## 3. Zero-Overhead Quick Start (Choose Your Setup Path)

Pick the **single** path that best matches how you want to start. You can always add more devices later!

### Path A: Fastest Start — Standalone Device Node (`umh-node`, Zero Central Server)
Best if you just want to share folders on a laptop or desktop right now without configuring a full server:

```powershell
# Build from source (or download standalone umh-node binary from GitHub Releases)
cargo run --release --bin umh-node -- --name "My Laptop" --root "D:\Media" --bind 0.0.0.0:8090
```
- On Linux/macOS:
  ```bash
  cargo run --release --bin umh-node -- --name "My MacBook" --root "$HOME/Media" --bind 0.0.0.0:8090
  ```
- Print this node's cryptographic device ID (`UMH-DEV-...`):
  ```bash
  umh-node --print-identity --data-dir ./umh-node-data
  ```
- `umh-node` generates a persistent Ed25519/X25519 identity and local SQLite WAL catalog automatically. Unplugging a USB `--root` marks its replicas `Offline` without losing metadata; plugging it back in restores them to `Active`.

### Path B: Recommended Home Hub on Windows (`umh-host` + Tailscale HTTPS)
Best if your main PC holds your movies/photos and you want **automatic startup + free permanent HTTPS (`https://<pc>.<tailnet>.ts.net`)** with zero router port forwarding:

```powershell
# Standard user (sets UMH_BIND_ADDR=0.0.0.0:8080, HKCU auto-start, Tailscale HTTPS serve):
.\packaging\services\windows\setup-windows.ps1 -WaitForTailscale -CloudflarePagesUrl https://umh-<your-handle>.pages.dev

# Optional — run in Administrator PowerShell to add Firewall rule + install as Windows Service:
.\packaging\services\windows\setup-windows.ps1 -InstallService
```

Or run `umh-host` manually (Windows, Linux, or macOS):
```bash
# Build both daemons
cargo build --release --bin umh-host --bin umh-relay

# Run Primary Hub + local storage (Hybrid) reachable on LAN/Tailscale
./target/release/umh-host --bind 0.0.0.0:8080 --role Hybrid
```
Open `http://127.0.0.1:8080` (Web UI), `http://127.0.0.1:8080/docs` (Scalar OpenAPI docs), or `http://127.0.0.1:8080/health/readiness`.

### Path C: Linux / NAS Docker Compose (Synology, TrueNAS, Unraid, Mini-PC)
```bash
cp packaging/reverse-proxy/umh.env.example .env
mkdir -p data/host storage
docker compose up -d
```
With **NAS `PUID`/`PGID` remap + `jellyfin-ffmpeg7` hardware transcoding (Intel QSV / VA-API)**:
```bash
PUID=1026 PGID=100 docker compose -f docker-compose.yml -f docker-compose.nas.yml -f docker-compose.gpu.yml up -d
```
*(Add `-f docker-compose.observability.yml` for Prometheus + Grafana dashboards, or `--profile nvidia` on `docker-compose.gpu.yml` for NVIDIA NVENC. See [DEPLOYMENT_DOCKER_NAS_CLOUDFLARE.md](./DEPLOYMENT_DOCKER_NAS_CLOUDFLARE.md).)*

### Path D: Kubernetes Helm v2 (Single-Node SQLite, Litestream S3 WAL, or PostgreSQL HA)
Helm chart lives at `deploy/helm/umh/` with strict `values.schema.json` preventing split-brain SQLite writes (`replicas: 1` for SQLite/Litestream; HPA/PDB scaling enabled for PostgreSQL HA) and 12 verified Prometheus alert rules. See [DEPLOYMENT_KUBERNETES_HA.md](./DEPLOYMENT_KUBERNETES_HA.md).

---

## 4. First-Run Setup, Accounts, Profiles & Security

### 4.1 First-Run Bootstrap Token (`SuperAdmin` Creation)
When `umh-host` starts with an empty database:
1. It generates a single-use **256-bit Setup Bootstrap Token**, prints it to logs, and writes it to `data/setup_token.txt` (or `<UMH_DATA_DIR>/setup_token.txt` if `UMH_DATA_DIR` is set).
2. Open the Web UI → **Initial Host Setup Wizard** (or **Bootstrap Setup**).
3. Paste the **Bootstrap Token**, pick a `SuperAdmin` **Username**, and set a **Password** (8–256 characters, hashed with Argon2id).
4. Once redeemed, `setup_token.txt` is automatically deleted and bootstrap locks permanently.

### 4.2 Household Profiles & Sessions
- Create separate **household profiles** under one account (personal watch history, Continue Watching, favorites, playlists, collections, photo albums), optionally protected by a **4–8 digit PIN**.
- Sessions use JWT + refresh rotation stored in SQLite (`auth_sessions`) so server restarts preserve valid logins while allowing instant revocation.

### 4.3 Roles (RBAC) & Per-Storage-Root ACLs

| Role | Can Do | Cannot Do |
| :--- | :--- | :--- |
| **`SuperAdmin`** | Full control: users, roles, Root ACLs, remote access/CORS, local/cloud/agent roots, encrypted backups, audit exports. | Cannot delete self or demote the last active `SuperAdmin`. |
| **`HostAdmin`** | Enroll storage roots, trigger scans, clear caches, inspect telemetry & active transcodes. | Cannot manage users/roles or edit Root ACLs (`403 Forbidden`). |
| **`StandardUser`** | Stream media, create playlists/collections/albums, upload/download/edit in granted `ReadWrite` roots, create share links. | Cannot enroll storage roots or access Admin Console. |
| **`GuestUser`** | Read-only streaming & download strictly on explicitly granted roots. | Cannot upload, delete, create shares, pair devices, or see ungranted roots. |

- **Per-Root ACL Shield (`Storage Studio`):** Assign `None`, `ReadOnly`, or `ReadWrite` per user on every root. `None` completely hides the folder's media, photos, search hits, and files. `ReadOnly` blocks deletes, renames, uploads, mkdir, move-out, and photo overwrites (`403`).
- **`StorageSandbox` Physical Containment:** Blocks OS system directories (`C:\Windows`, `/etc`, `/usr`, `/System`), whole root drives (`C:\`, `/`), traversal (`../`, `%2e%2e`), null bytes, NTFS Alternate Data Streams (`:`), reserved DOS names (`CON`/`NUL`/`PRN`), and symlink/junction escapes.
- **Anti-Phishing `?hub=` Trust Gate:** Opening a Web link with `?hub=<URL>` probes `/api/v1/system/ping`, displays the target's cryptographic fingerprint (`UMH-DEV-...`), and requires explicit confirmation before saving to `localStorage`.
- **Exact-Origin CORS + PNA:** Wildcard `*.pages.dev` / `*.workers.dev` origins are rejected. Only explicitly allowlisted exact origins (`UMH_ALLOWED_WEB_ORIGINS` or `<UMH_DATA_DIR>/remote_access.json`) get CORS and `Access-Control-Allow-Private-Network: true`.

---

## 5. Onboarding Remote & Distributed Storage (Every Device & OS)

> **Golden Rule:** Clients (Phone, Tablet, TV, Browser, Desktop) connect to your **Primary Hub** (or directly to a standalone **`umh-node`**). Whenever you add a new storage device, you **don't** reconfigure every client app — the Hub/Mesh indexes it and streams bytes directly from whichever device holds the file!

### 5.1 Quick Decision Matrix

| Your Device | Best Way to Onboard It | How Fast? | 24/7 Server? |
| :--- | :--- | :---: | :---: |
| **Main Windows/Linux PC or NAS** | `umh-host --role Hybrid` (or Docker `docker-compose.nas.yml`) | ~2 min | Yes |
| **Extra Laptop / Desktop (Windows)** | 1-Click PowerShell `StorageAgent` Wizard (`#storage`) **or** `umh-node` | ~30 sec | While awake |
| **Extra Laptop / Desktop / Pi (Linux)** | 1-Line Bash `StorageAgent` Wizard (`#storage`) **or** Docker **or** `umh-node` | ~30 sec | Yes |
| **MacBook / Mac Mini (macOS)** | 1-Line Bash `StorageAgent` Wizard **or** `umh-node` (`launchd`) | ~1 min | While awake |
| **External USB / Thunderbolt Drive** | Plug into Hub/Node → **Storage Studio → + Enroll Storage Root → Browse Folders** | ~10 sec | Yes (if attached) |
| **Synology / TrueNAS / Unraid NAS** | Run Docker (`PUID`/`PGID`), **or** mount SMB/NFS, **or** add via OpenDAL WebDAV/SFTP | ~2 min | Yes |
| **Cloudflare R2 / S3 / B2 / WebDAV / SFTP** | **Storage Studio → Add Cloud Bucket** (native Apache OpenDAL, **no FUSE/`rclone`**) | ~1 min | Yes (cloud) |
| **Android Phone / Tablet** | Install `apps/mobile` → enable **Camera Auto-Backup** (`WorkManager`) + SAF upload | ~1 min | No (OS throttles) |
| **iPhone / iPad (iOS / iPadOS)** | Install `apps/mobile` → enable **Camera Auto-Backup** (`BGProcessingTask`) + Files upload | ~1 min | No (OS discretionary) |
| **Android TV / Google TV** | Install `apps/tv` → **Server & Sign In** (playback client only) | ~30 sec | No |

---

### 5.2 Windows PC / Laptop

You have **three zero-friction options** depending on whether this Windows machine is a **contributor to your existing Primary Hub** or **standalone**:

#### Option 1 (Fastest — 30 seconds): 1-Click `StorageAgent` Wizard
1. On your **Primary Hub Web UI**, open **Storage Studio (`#storage`)** → click **Add Remote Device**.
2. Enter an optional node name (e.g., `GamingLaptop`) and folder path (e.g., `D:\Media`). Optionally toggle **Tailscale mTLS**.
3. The Hub generates a **5-minute single-use `XXXX-XXXX` pairing code**, a QR code (`umh://agent-enroll?...`), and a **ready-to-copy PowerShell command**:
   ```powershell
   irm https://raw.githubusercontent.com/dayatin/UniversalMediaHub/master/packaging/agent/install-umh-agent.ps1 -OutFile $env:TEMP\install-umh-agent.ps1; & $env:TEMP\install-umh-agent.ps1 -HubUrl 'https://<hub>.<tailnet>.ts.net' -PairCode 'ABCD-EFGH' -WatchDir 'D:\Media' -NodeName 'GamingLaptop'
   ```
4. Paste into PowerShell on the Windows laptop. [install-umh-agent.ps1](../packaging/agent/install-umh-agent.ps1) automatically:
   - Finds local `umh-host.exe` (or falls back to launching the `ghcr.io/dayatin/umh-host:latest` Docker container if Docker is installed),
   - Exchanges `ABCD-EFGH` for mutual **Noise/X25519** (or `--tailscale-mtls`) credentials,
   - Starts watching `D:\Media` on port `8091`, and pushes incremental file diffs to your Primary Hub!
5. Clients immediately stream those files directly from the laptop via short-lived (`<= 15m`) **Ed25519 capability tokens** (falling back blindly through `umh-relay` if behind symmetric NAT).

#### Option 2: Direct CLI (`StorageAgent` or `StorageNode`)
```powershell
# Lightweight StorageAgent (pairs with 5-minute code from Storage Studio):
umh-host -r StorageAgent --hub https://<hub>.<tailnet>.ts.net --pair-code XXXX-XXXX --watch D:\Media --name "Laptop-Win"

# Or classic static-token StorageNode:
umh-host --role StorageNode --name "LaptopDrive" `
  --endpoint "http://<LAPTOP-LAN-OR-TAILSCALE-IP>:8080" `
  --pair-token "my-cluster-secret" --bind 0.0.0.0:8080
```
*(For classic `StorageNode`, pair inside **Storage Studio → Federation → Pair Remote Node**.)*

#### Option 3: Standalone `umh-node` (No Primary Hub Needed)
```powershell
umh-node --name "WorkLaptop" --root "D:\Photos" --root "E:\Videos" --bind 0.0.0.0:8090
```
*Windows Note:* Allow inbound TCP port `8080`/`8090`/`8091` in Windows Firewall for LAN traffic, or connect via Tailscale so no firewall tweaks are needed.

---

### 5.3 Linux Desktop / Laptop / Server / Raspberry Pi

#### Option 1 (Fastest): 1-Line Bash `StorageAgent`
Generate your 5-minute pairing code in **Storage Studio → Add Remote Device**, then run on the Linux machine:
```bash
curl -fsSL https://raw.githubusercontent.com/dayatin/UniversalMediaHub/master/packaging/agent/install-umh-agent.sh \
  | bash -s -- --hub 'https://<hub>.<tailnet>.ts.net' --code 'ABCD-EFGH' --watch "$HOME/Media" --name 'LinuxBox'
```
Add `--tailscale-mtls` if both machines are on Tailscale. If `umh-host` isn't on `PATH`, [install-umh-agent.sh](../packaging/agent/install-umh-agent.sh) automatically launches `ghcr.io/dayatin/umh-host:latest` via Docker!

#### Option 2: Direct Docker `StorageAgent`
```bash
docker run -d --name umh-agent --restart unless-stopped \
  -p 8091:8091 -v '/srv/media:/media:ro' \
  -e UMH_ROLE=StorageAgent \
  -e UMH_HUB_URL='https://<hub>.<tailnet>.ts.net' \
  -e UMH_AGENT_PAIR_CODE='ABCD-EFGH' \
  -e UMH_AGENT_WATCH_DIRS=/media \
  ghcr.io/dayatin/umh-host:latest
```

#### Option 3: Always-On `systemd` Service or Standalone `umh-node`
- Use unit templates in `packaging/services/systemd/` (`umh-host.service`, `umh-relay.service`).
- Or run standalone `umh-node --name "Pi-Server" --root /mnt/usb --bind 0.0.0.0:8090`.
- On Linux desktop (`apps/desktop`), native file/folder pickers use `zenity`/`kdialog` and live folder sync uses `Directory.watch`.

---

### 5.4 macOS (Apple Silicon / Intel)

1. Run the same 1-line Bash script as Linux from Terminal:
   ```bash
   curl -fsSL https://raw.githubusercontent.com/dayatin/UniversalMediaHub/master/packaging/agent/install-umh-agent.sh \
     | bash -s -- --hub 'https://<hub>.<tailnet>.ts.net' --code 'ABCD-EFGH' --watch "$HOME/Movies" --name 'MacBook'
   ```
2. Or run standalone `umh-node --name "MacMini" --root "$HOME/Media" --bind 0.0.0.0:8090`.
3. For automatic background launch on login, use [com.universalmediahub.host.plist](../packaging/services/launchd/com.universalmediahub.host.plist).
4. **Honest macOS Note:** Desktop file pickers use native `osascript`. On laptops, macOS App Nap / lid-close sleep pauses serving unless configured to stay awake (great for Mac Mini / plugged-in Macs).

---

### 5.5 External USB / Thunderbolt Drives

1. Plug the drive into your **Primary Hub** or any **`umh-node` / `StorageAgent`** machine.
2. Open **Storage Studio (`#storage`) → + Enroll Storage Root → Browse Folders**.
3. Pick the drive folder visually (no manual typing required), choose **Storage Class** (`RemovableUsb`), **Access Mode** (`ReadWrite` or `ReadOnly`), and optional **Quota**.
4. **Unplug-Safe Metadata:** If you unplug a USB drive later, `umh-node` / UMH marks its replicas **`Offline`** instead of wiping your watch history, tags, or catalog entries. Plugging it back in restores them to **`Active`** automatically!

---

### 5.6 NAS Devices (Synology, TrueNAS, Unraid, SMB/NFS)

Pick whichever fits your NAS best:
1. **Run UMH Directly on the NAS (Best Performance + Local GPU Transcoding):**
   - **Synology DSM 7.2+ (Container Manager):** Check your user UID/GID via `id <user>`, set `PUID`/`PGID` (and `VIDEO_GID`/`RENDER_GID` for Intel `/dev/dri`), deploy `docker-compose.yml` + `docker-compose.nas.yml` + `docker-compose.gpu.yml`.
   - **TrueNAS SCALE:** Create ZFS datasets (`tank/apps/umh-data`, `tank/media`), deploy via Apps/Custom YAML/Dockge, pass `/dev/dri` for QSV.
   - **Unraid 6.12+/7.x:** Use Compose Manager with `PUID=99`, `PGID=100` (`nobody:users`), map `/mnt/user/appdata/umh` → `/data` and `/mnt/user/media` → `/storage`, add Intel GPU TOP for QuickSync.
2. **Mount SMB / NFS on Your Hub PC:** Mount `Z:\Media` (Windows) or `/mnt/nas` (Linux), then click **Storage Studio → + Enroll Storage Root → Browse Folders** and set Storage Class to `NetworkShare`.
3. **Zero-Mount WebDAV or SFTP (OpenDAL):** Connect directly to Synology WebDAV, Nextcloud, or SSH/SFTP using **Add Cloud Bucket** below — no OS mount required!

---

### 5.7 Native Cloud & Remote Buckets (R2, S3, B2, WebDAV, SFTP)

UMH integrates **Apache OpenDAL** (`crates/umh-storage/src/backend.rs`), so you **do not need `rclone`, WinFsp, or OS FUSE mounts** to attach cloud or remote NAS storage:

1. Open **Storage Studio (`#storage`)** → click **Add Cloud Bucket** (`AddCloudBucketModal.svelte`).
2. Choose your provider:
   - **Cloudflare R2** (`account_id`, `bucket`, `access_key_id`, `secret_access_key`, optional `root` prefix — `$0` egress, 10 GB Free Tier)
   - **Amazon S3 / S3-Compatible (MinIO, Ceph RGW, Wasabi)** (`bucket`, `region`, optional `endpoint`, keys, prefix)
   - **Backblaze B2** (`bucket`, `application_key_id`, `application_key`, optional `bucket_id` / S3 `endpoint` / `region`)
   - **WebDAV** (`endpoint` e.g. `https://nas.local/remote.php/dav/files/user`, optional `username` & `password`, prefix)
   - **SFTP** (supported in Rust `OpenDalProviderConfig::Sftp`: `endpoint`, `user`, `key_path`, `known_hosts_strategy`, `root`)
3. Set **Access Mode** (`ReadOnly` or `ReadWrite`), run the built-in **live connectivity probe**, and save.
4. **Security:** All cloud credentials are **encrypted at rest in SQLite** using the host cryptographic identity seed (`crates/umh-crypto/src/cloud_secrets.rs`) and redacted from logs/Debug output.

---

### 5.8 Android Phones & Tablets

> **Honest OS Boundary:** Mobile OSes throttle background daemons aggressively, so Android phones/tablets act as **clients + scoped backup contributors** — not 24/7 always-on storage servers.

1. Install the standalone **Android Mobile APK** (`apps/mobile`) from GitHub Releases.
2. Connect via **Hub Bar → Quick Pair Code (`XXXX-XXXX`)**, paste a `umh://connect?...` link, scan a QR code, or enter your Tailscale/LAN URL.
3. Confirm the `UMH-DEV-...` fingerprint and sign in.
4. **To Contribute Photos & Videos Automatically:**
   - Open **Profile → Camera Auto-Backup**.
   - Select your album/folder (uses scoped `MediaStore` / Android SAF `ACTION_OPEN_DOCUMENT_TREE`).
   - Background uploads run via Android **`WorkManager`** (`CameraBackupWorker.kt`) with Wi-Fi / battery constraints and **BLAKE3 deduplication** against `/api/v1/sync/manifest` (never re-uploads duplicates!).
   - *OS note:* Android enforces a **15-minute minimum periodic interval** and Doze/OEM battery optimizations.
5. **To Upload Any File or Document Manually:** Open **Files** → tap **Upload** → uses real `ACTION_OPEN_DOCUMENT` picker with chunked resumable HTTP uploads.
6. **To Carry Media Offline:** Save videos/audio to encrypted local offline storage (`ChaCha20-Poly1305`) for Airplane-Mode playback; watch progress syncs automatically on reconnect.

---

### 5.9 iOS & iPadOS (iPhone & iPad)

> **Honest OS Boundary:** iOS strictly forbids always-on background TCP/HTTP server daemons, so iPhones/iPads act as **clients + discretionary backup contributors**.

1. Install `apps/mobile` (note: GitHub Releases ships unsigned `--no-codesign` `.tar.gz` unless your Apple signing certificates are configured in repository secrets).
2. Connect using **QR / `XXXX-XXXX` / `umh://connect`** or your Tailscale/LAN URL and verify the `UMH-DEV-...` fingerprint.
3. **Automatic Photo & Video Backup:** Enable in **Profile → Camera Auto-Backup**. Uses Apple **PhotoKit** (`PHAsset` / `PHAssetResourceManager`), Keychain-stored tokens, BLAKE3 deduplication, and **`BGProcessingTask`** (`com.umh.mobile.cameraBackup`) with graceful `expirationHandler`.
   - *OS note:* Apple schedules `BGProcessingTask` strictly at its own discretion based on battery, charging, and thermal state. For immediate large backups, keep the app open in foreground on Wi-Fi.
4. **Documents & Arbitrary Files:** Uses `UIDocumentPickerViewController` (security-scoped bookmarks) to upload/download directly to any authorized `ReadWrite` root.

---

### 5.10 Android TV / Google TV

1. Install the standalone **Android TV APK** (`apps/tv`) from GitHub Releases.
2. Launch the 10-foot Leanback UI (overscan-safe, full D-pad focus rings).
3. Press D-pad **Select** on **Server & Sign In** in the top header bar.
4. Enter your Hub domain or **Quick-Connect code (`XXXX-XXXX`)** — the TV stores it persistently across reboots.
5. Browse Hero Spotlight, Movies, TV Series swimlanes, and check Mesh status inside the TV panel. *(Storage root enrollment is done on Web/Desktop/Mobile.)*

---

### 5.11 Devices Behind CGNAT / Strict Firewalls

If a remote laptop, office PC, or friend's server has no public IP and cannot be reached directly:
1. **Easiest (Recommended):** Install **Tailscale** on both devices (free for personal use, zero port forwarding, automatic NAT traversal).
2. **Self-Hosted Zero-Knowledge Relay (`umh-relay`):** Run `umh-relay` on any inexpensive VPS or public server:
   ```bash
   # On public VPS (control port 9090, data port 9091):
   ./umh-relay
   ```
   Then start your remote `umh-host` pointing at it:
   ```bash
   umh-host --role Hybrid --relay umh-relay://<VPS-IP>:9090 --bind 0.0.0.0:8080
   ```
   `umh-host` dials *outbound* automatically and establishes an `X25519 + ChaCha20-Poly1305` E2EE tunnel. `umh-relay` sees zero plaintext and uses strictly bounded memory (`256 KB` ring buffer per direction, `512 KB` total per active stream).

---

### 5.12 Honest OS Capability & Limitation Matrix

| Platform | Always-On Node (`umh-node`/`umh-host`) | File / Folder Pickers | Background Sync / Backup | Removable Drives & OpenDAL | Key OS Limits |
| :--- | :---: | :--- | :--- | :---: | :--- |
| **Windows 10/11** | Full (Service / Tray) | Win32 dialogs + `Directory.watch` | Unrestricted daemon + live watch | Full | Open Firewall rule for LAN (or use Tailscale) |
| **Linux (x64/ARM64)** | Full (`systemd` / Docker) | `zenity` / `kdialog` + `Directory.watch` | Unrestricted daemon + live watch | Full | Headless servers use CLI without GUI pickers |
| **macOS** | Full (`launchd` / CLI) | `osascript` + `Directory.watch` | Unrestricted while awake | Full | Lid-close sleep / App Nap pauses serving |
| **Android** | No (client + backup) | `MediaStore` / SAF | `WorkManager` (Wi-Fi/battery) | Streams remote + offline cache | 15-min minimum periodic interval; Doze throttling |
| **iOS / iPadOS** | No (client + backup) | `PHAsset` / `UIDocumentPicker` | `BGProcessingTask` (Keychain) | Streams remote + offline cache | Strictly discretionary OS scheduling |
| **Android TV** | No (10-foot client) | Remote browsing only | N/A | Streams remote | D-pad playback UI; enroll storage elsewhere |
| **Web / PWA** | No (browser sandbox) | `<input type="file">` / FSA | Foreground + app-shell SW | Streams & transfers | Browser cannot bind TCP/UDP server sockets |

---

## 6. Easy Low-Overhead Networking (One Domain Everywhere)

### 6.1 4-Tier Connectivity Fabric (`TransportManager`)
Every time a client talks to a Hub or Device Node, Rust (`crates/umh-networking/src/transport_manager.rs`) and Dart (`packages/client_core/lib/src/network/mesh_transport_selector.dart`) automatically select the fastest working encrypted path and survive roaming (e.g., walking from Home Wi-Fi out onto 5G):

```mermaid
flowchart LR
    T1["Tier 1: DirectLan (mDNS / LAN IP, lowest RTT)"] -->|"Not on same Wi-Fi"| T2["Tier 2: Overlay (Tailscale HTTPS / WireGuard)"]
    T2 -->|"No overlay"| T3["Tier 3: WebRtcP2p (STUN + Signed SDP/ICE)"]
    T3 -->|"Symmetric CGNAT"| T4["Tier 4: BlindRelay (Self-Hosted E2EE umh-relay)"]
```

Inspect active tier, RTT, and re-probe endpoints anytime in **Device Mesh (`#mesh`)**, `/api/v1/network/diagnostics`, or `/api/v1/network/probe`.

### 6.2 Recommended Zero-Cost Setup: Tailscale HTTPS
1. Install **Tailscale** on your Primary Hub PC, phone, tablet, laptop, and TV (all signed into one Tailscale account).
2. In [Tailscale DNS Settings](https://login.tailscale.com/admin/dns), ensure **MagicDNS** is on and click **Enable HTTPS** under **HTTPS Certificates**.
3. On your Primary Hub PC, open **Apps & Hub (`#platform`) → Remote Access & Single-Domain Setup → Enable Tailscale HTTPS** (or run `tailscale serve --bg 8080` in an Administrator terminal).
4. Your permanent HTTPS address `https://<pc-name>.<tailnet>.ts.net` (port `443`, no `:8080`) works identically on **Home Wi-Fi, office Wi-Fi, and 4G/5G mobile data**.

### 6.3 Cloudflare Free-Tier Control Plane & ToS Rules

> [!WARNING]
> **Critical Cloudflare Terms of Service Rule:** **NEVER** proxy bulk video or high-bitrate media streaming bytes through public **Cloudflare Tunnel (`cloudflared`)** hostnames. Doing so violates Cloudflare's non-HTML/video CDN Terms of Service and risks account suspension. Keep bulk media streams on **Tailscale HTTPS**, **LAN Wi-Fi**, **WireGuard**, or self-hosted **`umh-relay` E2EE**.

| Cloudflare Service | Allowed UMH Role | Free-Tier Limits (Subject to Change) |
| :--- | :--- | :--- |
| **Pages** | Static `apps/web/build` PWA + `/umh-config.json` | Unlimited static requests; max `25 MiB` per asset |
| **Workers (`apps/cf-discovery`)** | Zero-knowledge Ed25519 discovery & pairing (`POST /register`, `GET /resolve/:code`, `DELETE /revoke`) | `100,000` req/day (`DAILY_REQUEST_BUDGET` defaults to `80,000` with `429` + `offline_fallback`) |
| **KV** | Short-TTL hub codes & endpoint manifests | `100k` reads/day, `1k` writes/day, `1 GB` (keep heartbeats infrequent, e.g., 30–60 min) |
| **D1** | Optional device pubkey registry, revocations, metadata cursors | `5M` rows read/day, `100k` rows written/day, `5 GB` |
| **Durable Objects (Opt-In)** | WebRTC SDP/ICE signaling (`MeshSignalingRoom`; rejects binary media with `415`) | Limited free SQLite DO allowance; omit binding if unused |
| **R2 (Opt-In)** | Thumbnail/poster/trickplay cache (`UMH_R2_*`) & encrypted `UMHENCB1` backups (`UMH_R2_BACKUP_*`) | `10 GB`/month, `1M` Class A / `10M` Class B ops, `$0` egress |

**If Cloudflare is disabled, down, or returns `429`:** UMH automatically backs off (`5s → 15s → 60s → 300s`) and keeps running over LAN, Tailscale, WireGuard, or `umh-relay` with **zero downtime**.

**Enabling Auto-Discovery on `umh-host`:**
```bash
export UMH_DISCOVERY_WORKER_URL="https://umh-discovery.<subdomain>.workers.dev"
export UMH_DISCOVERY_CODE="MYHUB-01"          # optional custom code
export UMH_DISCOVERY_HEARTBEAT_SECS="3600"    # stay well below 1k KV writes/day
export UMH_ALLOWED_WEB_ORIGINS="https://umh-<your-handle>.pages.dev"
```

### 6.4 One-Step Pairing (`QR`, `XXXX-XXXX`, `umh://connect`)
1. Open the Hub Web UI → **Apps & Hub (`#platform`) → Remote Access & Single-Domain Setup**.
2. Pick your detected **Tailscale** or **Home Wi-Fi** URL (or type `https://media.yourdomain.com`) and click **Save Canonical Domain** (persists in `<UMH_DATA_DIR>/remote_access.json`).
3. Click **Show Quick-Connect QR & Code** (or **Pair Device** in the header) to generate:
   - A scannable **QR code**,
   - A 5-minute single-use **`XXXX-XXXX` code**, and
   - A **`umh://connect?url=...&code=...`** deep-link URI.
4. Open **Mobile**, **Tablet**, **Desktop**, or **Android TV** → enter the code (or paste the URI) once. It saves the Hub domain permanently in local SQLite!
*(For custom Flutter release builds, bake in defaults with `--dart-define=UMH_DEFAULT_SERVER_URL=https://... --dart-define=UMH_DISCOVERY_CONFIG_URL=https://.../umh-config.json`.)*

---

## 7. Accessing, Streaming, Transferring & Syncing Every Content Type

### 7.1 Videos (Movies, TV Series, Episodes, Home Videos)
- **Where:** **Media Library (`#media`)** → **Home**, **Movies**, **TV Series**, **Episodes**, **Lists**.
- **4-Stage Adaptive Playback Engine:** Automatically picks the lowest-CPU path using server startup GPU probing + browser `WebCodecs`/`MediaCapabilities` probe:
  1. **Direct Play** (`0%` CPU — sends original file as-is)
  2. **Direct Stream Remux** (`< 2%` CPU — CMAF/`fMP4` container remux, native HEVC/AV1 support)
  3. **Audio Transcode** (`< 5%` CPU — copies video untouched, transcodes incompatible audio)
  4. **Full Transcode** (Hardware `NVENC`/`QSV`/`VA-API`/`VideoToolbox` or `libx264` fallback + HDR→SDR tone mapping)
- **Rich Playback Extras:**
  - Scan-time **WebVTT trickplay hover thumbnails** while scrubbing
  - Multi-audio track switching, `.vtt`/`.srt` subtitles with live offset/font styling
  - Picture-in-Picture (`P`), Playback Speed, Auto-Next Queue, Collection drawer, Player Skins (`Cinema`, `Minimal`, `Theater`), Cast Picker (DLNA/SSDP)
  - Optional **`Server HQ` upscaling** (`UMH_ENABLE_SERVER_UPSCALE=1`, `lanczos` or `libplacebo`)
  - **`< 1s` WebSocket watch-progress sync** across browser, mobile, and TV
  - **Mid-session multi-source replica failover:** If one node holding a replicated movie goes offline mid-playback, UMH switches transparently to another online replica while preserving seek position, audio track, subtitles, and ABR tier!
- **Metadata & Artwork:** Drop `.nfo` / `tvshow.nfo`, `poster.jpg`, `fanart.jpg`, and `.srt`/`.vtt` next to files for offline indexing. Optional TMDb enrichment via `UMH_TMDB_API_KEY`.

### 7.2 Audio & Music
- **Where:** **Media Library (`#media`) → Music** on Web; shared Music player on Mobile & Desktop.
- **Persistent Mini-Player:** Playback continues uninterrupted in the docked bottom **Audio Mini-Player** (`AudioMiniPlayer.svelte` on Web / `UmhAudioMiniPlayerBar` on Flutter) as you switch between `#media`, `#files`, `#storage`, and `#mesh`.
- **Playlists & Albums:** Organize tracks into personal per-profile playlists and collections.

### 7.3 Photos & Image Libraries (+ Optional Offline AI)
- **Where:** **Media Library (`#media`) → Photos** (Web) and shared `UmhPhotoTimelineSliver` (Mobile & Desktop).
- **Capabilities:**
  - Virtualized timeline handling thousands of photos with fast date scrubber
  - Full EXIF metadata drawer (camera model, ISO, aperture, shutter, GPS)
  - Interactive **Mercator GPS cluster map** with thumbnail popups
  - Per-profile **Albums**, full-screen **Slideshow**, batch tagging, and streaming **Batch ZIP Download**
  - **Non-Destructive Photo Editor:** Rotate, flip, crop, brightness, contrast, saturation, grayscale, sepia — original copies stay safe in `.umh-versions` for 1-click restore
- **Optional 100% Offline Local AI (`UMH_ENABLE_LOCAL_AI=1`, default OFF):**
  - Uses local `.onnx` models (`UMH_AI_MODEL_DIR`) for **face clustering (rename people)**, object tagging, and semantic search (`"beach"`, `"sunset"`).
  - Governed by `AiResourceGovernor` (RAM/CPU caps + automatic preemption during active video playback). Consumes **`0 MB` AI RAM** when disabled.

### 7.4 Files, Documents & Expiring Share Links
- **Where:** **Remote Files (`#files`)** on Web; **Files** tab on Mobile & Desktop.
- **Dual-Pane Explorer:** Open two storage roots/folders side by side — drag & drop to `Copy` or `Move`, create folders, rename, delete, or inspect physical disk usage & **BLAKE3 exact-content duplicate reports**.
- **Inline Previews (Zero Download Needed):** Open **PDFs, Markdown, source code, JSON, images, audio, and video** directly inside the browser viewer.
- **Bulletproof Resumable Transfers (`UnifiedTransferEngine`):**
  - Chunked HTTP `Range` upload & download with **pause/resume**
  - Automatic exponential backoff retries on flaky Wi-Fi/cellular
  - Streaming **BLAKE3 integrity verification**
  - Transfer priority scheduling, token-bucket bandwidth throttling, and transfer history
- **Version History (`.umh-versions`):** Inspect previous revisions side by side and restore any older version in one click.
- **Expiring Public Share Links (`/s/{token}`):** Generate shareable URLs for any permitted file or folder with:
  - Expiration timer
  - Optional Argon2id password lock
  - Download count limit
  - Brute-force `429` rate limiting & instant revocation (`410 GONE`)

### 7.5 Continuous Multi-Device Folder Sync

#### Desktop Live Folder Sync (Zero Overhead)
On Windows, Linux, or macOS inside `apps/desktop`, pair any local folder with a UMH storage root. `DesktopFolderSyncNotifier` uses OS **`Directory.watch`** to detect changes in real time, deduplicates via pure-Dart **`Blake3Hasher`**, uploads only changed chunks, preserves `.umh-versions` snapshots, and keeps `.conflict-<device>-<ts>` divergence copies safely (never silently overwrites your work!).

#### CLI / Scripted Folder Sync (`umh-cli sync`)
Great for servers, cron jobs, laptops, or headless backups:
```bash
# Check connectivity
umh-cli ping --url https://<hub>.<tailnet>.ts.net

# Bidirectional BLAKE3 chunk-delta sync (shows bandwidth saved!)
umh-cli sync \
  --url https://<hub>.<tailnet>.ts.net \
  --token "<JWT>" \
  --root-name "Documents" \
  --dir ./MyDocs \
  --direction bidirectional

# Dry-run preview (or use --direction push / pull)
umh-cli sync --url https://<hub>.<tailnet>.ts.net --token "<JWT>" --root "<ROOT_ID>" --dir ./MyDocs --dry-run

# Sync over E2EE blind relay (symmetric CGNAT)
umh-cli sync --url http://127.0.0.1:8080 --token "<JWT>" --root "<ROOT_ID>" --dir ./MyDocs \
  --relay <VPS-IP>:9091 --ticket-file ./relay_ticket.json
```

---

## 8. Web/PWA & Native App Workspace Walkthrough

Install the **Web PWA** straight from your browser address bar (**Install App**) on desktop or mobile — its Service Worker caches only the static app shell (never `/api/` or video `Range` streams) and shows an offline status banner when disconnected.

| Sidebar Tab | Hash | What You Do Here |
| :--- | :--- | :--- |
| **Media Library** | `#media` | Midnight cinema default (17 WCAG AA themes), Hero spotlight, Continue Watching, Movies / TV Series / Episodes / Lists / Music / Photos, unified **`Ctrl+K`** FTS5 search, persistent Audio Mini-Player. |
| **Device Mesh** | `#mesh` | `DeviceMeshDashboard`: view connected devices/replicas, active transport tier & RTT, re-probe endpoints, pair new devices, check Transfer Center. |
| **Storage Studio** | `#storage` | Physical disk telemetry gauges, visual Host Folder Browser, collapsible Setup Guide drawer, **Add Cloud Bucket** (OpenDAL), **Add Remote Device** (`StorageAgent` QR + 1-line scripts), Root ACL Shield, Federation. |
| **Remote Files** | `#files` | Dual-pane explorer, chunked upload/download, inline doc/PDF/code/media previews, `.umh-versions` rollback, `/s/{token}` expiring share links, dedup & disk analytics. |
| **Apps & Hub** | `#platform` | Node health & `UMH-DEV-...` fingerprint, **Remote Access & Single-Domain Setup** (Tailscale/LAN/CORS wizard), QR pairing, OpenAPI `/docs` & `/metrics`. |
| **Admin Console** | `#admin` | Users & Roles (`SuperAdmin`), CPU/RAM telemetry, live FFmpeg transcode supervisor, BLAKE3 hash-chained audit log explorer/verifier/exporter (`CSV`/`JSON`), `UMHENCB1` encrypted backups. |

*(Native apps mirror this layout: Desktop adds system tray + `Ctrl+1..5`, `Ctrl+B`, `F11`; Mobile uses bottom nav/tablet rail + swipe gestures + PiP; Android TV uses 10-foot D-pad lanes.)*

---

## 9. Backups, Monitoring, Administration & Maintenance

### Encrypted Disaster Recovery (`UMHENCB1`)
UMH backs up `umh.db` (via atomic `VACUUM INTO`), `identity.seed`, and `config.json` into Argon2id + ChaCha20-Poly1305 encrypted `.umh-backup.enc` archives protected by BLAKE3 checksums:

```bash
# Pre-upgrade safety check + automatic snapshot before schema migration
umh-host --migrate-check

# Create a verified encrypted backup right now (optionally pushes to Cloudflare R2 if UMH_R2_* is set)
umh-host --backup-now --backup-passphrase "<STRONG-SECRET>" --backup-out ./backups

# Verify a backup bundle hash
umh-cli backup verify --bundle ./backups/umh_backup_XXXX.umh-backup.enc

# Restore atomically into UMH_DATA_DIR
umh-host --restore ./backups/umh_backup_XXXX.umh-backup.enc --backup-passphrase "<STRONG-SECRET>"
```
Enable scheduled daily backups automatically with `UMH_BACKUP_ENABLED=1`, `UMH_BACKUP_PASSPHRASE` (or `UMH_BACKUP_PASSPHRASE_FILE`), `UMH_BACKUP_INTERVAL_HOURS=24`, and `UMH_BACKUP_RETENTION_COUNT=7`. Add `UMH_R2_BUCKET`, `UMH_R2_ACCOUNT_ID`, `UMH_R2_ACCESS_KEY_ID`, `UMH_R2_SECRET_ACCESS_KEY` to mirror backups to Cloudflare R2's 10 GB Free Tier with automatic retention pruning.

### Health, Metrics & Observability
- **Probes:** `/health`, `/health/liveness`, `/health/readiness`, `/api/v1/system/ping`
- **Prometheus Metrics:** `/metrics` (paired with 12 verified alert rules & 4 Grafana dashboards in `deploy/observability/`)
- **OpenTelemetry (`OTLP/HTTP`):** Set `OTEL_EXPORTER_OTLP_ENDPOINT=http://otel-collector:4318` (+ optional `OTEL_SERVICE_NAME`, `OTEL_EXPORTER_OTLP_HEADERS`)
- **Tamper-Evident Audit Chain:** View, verify, and export (`CSV`/`JSON`) from **Admin Console**

---

## 10. CLI & Environment Variable Cheat Sheet

### Core Binaries
| Binary | Essential Flags |
| :--- | :--- |
| **`umh-host`** | `-b/--bind <ADDR>`, `-p/--port <PORT>`, `-r/--role <PrimaryHub\|Hybrid\|StorageNode\|StorageAgent>`, `--hub <URL>`, `--pair-code <XXXX-XXXX>`, `--watch <DIR>` (repeatable), `--heartbeat-secs <N>`, `--tailscale-mtls`, `--name <NAME>`, `--endpoint <URL>`, `--pair-token <TOK>`, `--relay <umh-relay://host:9090>`, `--relay-data <ADDR>`, `--healthcheck`, `--migrate-check`, `--backup-now`, `--backup-out <DIR>`, `--restore <FILE>`, `--backup-passphrase <PASS>` |
| **`umh-node`** | `--data-dir <DIR>`, `--bind <ADDR>`, `--name <NAME>`, `--root <DIR>` (repeatable), `--poll-secs <N>`, `--hub-url <URL>`, `--healthcheck`, `--print-identity` |
| **`umh-relay`** | Env vars: `RELAY_BIND_ADDR` (`0.0.0.0`), `RELAY_CONTROL_PORT` (`9090`), `RELAY_DATA_PORT` (`9091`), `RELAY_MAX_STREAMS` (`100`), `RELAY_BUFFER_SIZE_KB` (`256`), `LOG_FORMAT` (`plain`/`json`); Flag: `--healthcheck` |
| **`umh-cli`** | `ping --url <URL>` · `sync --url <URL> --token <JWT> --root/--root-name <ID/NAME> --dir <PATH> [--direction push\|pull\|bidirectional] [--dry-run] [--relay <ADDR> --ticket-file <JSON>]` · `plugin validate/hash` · `backup verify --bundle <FILE>` · `token generate --name <LABEL>` |

### Most Important Environment Variables
| Category | Key Variables |
| :--- | :--- |
| **Server & CORS** | `UMH_BIND_ADDR`, `UMH_ROLE`, `UMH_DATA_DIR`, `UMH_PUBLIC_URL`, `UMH_ALLOWED_WEB_ORIGINS`, `UMH_CORS_ORIGINS`, `UMH_AUTO_TAILSCALE` (`0` disables) |
| **Media & GPU** | `UMH_FFMPEG_PATH`, `UMH_FFPROBE_PATH`, `UMH_PREFER_CPU_TRANSCODE`, `UMH_TRANSCODE_CACHE_MB`, `UMH_AUTO_RESCAN_SECS` (`300`), `UMH_ENABLE_SERVER_UPSCALE`, `UMH_SERVER_UPSCALE_MODE` |
| **Metadata & AI** | `UMH_TMDB_API_KEY`, `UMH_ENABLE_LOCAL_AI` (`0` = 0 MB RAM), `UMH_AI_MODEL_DIR`, `UMH_AI_MAX_MEMORY_MB`, `UMH_AI_THREADS` |
| **StorageAgent & Relay** | `UMH_HUB_URL`, `UMH_AGENT_PAIR_CODE`, `UMH_AGENT_WATCH_DIRS`, `UMH_AGENT_HEARTBEAT_SECS`, `UMH_AGENT_TAILSCALE_MTLS`, `UMH_FEDERATION_PAIR_TOKEN`, `UMH_FEDERATION_SYNC_SECS`, `UMH_RELAY_URL`, `UMH_RELAY_DATA_ADDR` |
| **Cloudflare Discovery & R2** | `UMH_DISCOVERY_WORKER_URL`, `UMH_DISCOVERY_CODE`, `UMH_DISCOVERY_HEARTBEAT_SECS`, `UMH_R2_BUCKET`, `UMH_R2_ACCOUNT_ID` / `UMH_R2_ENDPOINT`, `UMH_R2_ACCESS_KEY_ID`, `UMH_R2_SECRET_ACCESS_KEY`, `UMH_R2_PUBLIC_BASE_URL`, `UMH_R2_MAX_BYTES`, `UMH_R2_BACKUP_ENABLED`, `UMH_R2_BACKUP_PREFIX`, `UMH_R2_BACKUP_RETENTION_COUNT`, `UMH_R2_BACKUP_MAX_TOTAL_BYTES` |
| **Backups & Tracing** | `UMH_BACKUP_ENABLED`, `UMH_BACKUP_PASSPHRASE` / `UMH_BACKUP_PASSPHRASE_FILE`, `UMH_BACKUP_INTERVAL_HOURS`, `UMH_BACKUP_RETENTION_COUNT`, `OTEL_EXPORTER_OTLP_ENDPOINT`, `RUST_LOG` |

*(For full defaults and notes, see [CONFIGURATION_GUIDE.md](./CONFIGURATION_GUIDE.md).)*

---

## 11. Troubleshooting & FAQ

- **Browser blocks connection from Cloudflare Pages (`CORS` / Private Network Access error):**
  Add your **exact** Pages URL (no wildcards like `*.pages.dev`) to `UMH_ALLOWED_WEB_ORIGINS` or `<UMH_DATA_DIR>/remote_access.json` (**Apps & Hub → Remote Access**) and restart/save. Also confirm the `UMH-DEV-...` trust modal was accepted.
- **Tailscale HTTPS isn't working:**
  Confirm both **MagicDNS** and **HTTPS Certificates** are enabled in Tailscale Admin DNS, then run `tailscale serve --bg 8080` in an elevated terminal on the Hub PC.
- **Video buffers or refuses to play over Cloudflare Tunnel:**
  Don't proxy video streams through `cloudflared` (also violates Cloudflare ToS). Switch clients to your `https://<pc>.<tailnet>.ts.net` Tailscale HTTPS URL, LAN IP, or `umh-relay`.
- **USB drive disconnected and files look "missing":**
  That's intentional safety behavior: replicas are marked **`Offline`**, preserving metadata and watch history. Plug the drive back in and wait for the next poll (`--poll-secs`, default 15s) to return to **`Active`**.
- **Cloudflare discovery returns `429 Too Many Requests`:**
  The Worker hit its `DAILY_REQUEST_BUDGET` (default `80,000`/day). Clients automatically back off and keep working directly via LAN, Tailscale, WireGuard, or `umh-relay`.
- **Android / iOS Camera Auto-Backup didn't run immediately:**
  Android `WorkManager` waits for a minimum **15-minute** window + Wi-Fi/battery conditions; iOS `BGProcessingTask` runs only when iOS chooses. Open the app on Wi-Fi to trigger foreground catch-up immediately.
- **Forgot `SuperAdmin` password:**
  Ask another `SuperAdmin` to reset it in **Admin Console → Users & Roles**, **or** on a single-user server stop `umh-host`, move/remove `<UMH_DATA_DIR>/umh.db*`, and restart to generate a fresh `setup_token.txt`.
- **Where are API docs and interactive tests?**
  Visit `/docs` (Scalar OpenAPI) and `/api/openapi.json` on any running `umh-host`.

---

### Further Reading
- [CONFIGURATION_GUIDE.md](./CONFIGURATION_GUIDE.md) — Full flag & env var reference
- [PLATFORM_CAPABILITIES.md](./PLATFORM_CAPABILITIES.md) — Honest per-OS storage & background limits
- [DEPLOYMENT_DOCKER_NAS_CLOUDFLARE.md](./DEPLOYMENT_DOCKER_NAS_CLOUDFLARE.md) — Docker, Synology, TrueNAS, Unraid, GPU
- [DEPLOYMENT_KUBERNETES_HA.md](./DEPLOYMENT_KUBERNETES_HA.md) — Helm v2 & PostgreSQL HA
- [DEPLOYMENT_OBSERVABILITY_BACKUPS.md](./DEPLOYMENT_OBSERVABILITY_BACKUPS.md) — Prometheus, Grafana, OTLP, `UMHENCB1` backups
- [apps/cf-discovery/QUOTAS_AND_DEGRADATION.md](../apps/cf-discovery/QUOTAS_AND_DEGRADATION.md) — Cloudflare quota guardrails
- [V2_0_0_PRODUCTION_SIGN_OFF.md](../V2_0_0_PRODUCTION_SIGN_OFF.md) — Current `v2.0.0` verification report
