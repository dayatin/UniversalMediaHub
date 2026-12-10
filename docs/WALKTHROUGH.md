# Universal Media Hub (UMH) — Local & Remote Walkthrough Guide
# Universal Media Hub (UMH) — Comprehensive Project Walkthrough

This hands-on guide walks through running **Universal Media Hub (UMH)** locally, onboarding storage devices across Windows/Linux/Docker/NAS, scanning and streaming videos, managing files remotely, and exposing your hub securely over LAN or the internet.
**Universal Media Hub (UMH)** is a self-hosted, multi-platform adaptive media server and sandboxed remote storage platform written in **Rust** (`umh-host`, `umh-relay`) with an embedded **SvelteKit 2** web UI (`apps/web`), companion **Flutter** apps (`apps/mobile`, `apps/tv`, `apps/desktop`), and **Rust / TypeScript / Python SDKs**.

This walkthrough covers running UMH locally, navigating every workspace feature with live screenshots, onboarding storage across devices, verifying folder/drive isolation, checking current RBAC enforcement, streaming across remote endpoints, and preparing for production deployment.

---

## 1. Starting the Server Locally
## 1. Architecture & Components at a Glance

### Option A: Native Binary (Fastest Local Run)
| Layer | Workspace Path | Responsibility |
| :--- | :--- | :--- |
| **Host Daemon** | `services/host/` (`umh-host`) | Axum HTTP/REST + WebSocket API server, embedded Web SPA, SQLite persistence, FFmpeg ABR transcoding, VFS sandboxing |
| **Blind Relay Daemon** | `services/relay/` (`umh-relay`) | Zero-knowledge Layer-4 relay (`RELAY_CONTROL_PORT=9090`, `RELAY_DATA_PORT=9091`) with bounded 256 KB ring buffers |
| **API & Streaming Core** | `crates/umh-api/`, `crates/umh-streaming/`, `crates/umh-media/` | 4-stage streaming decision matrix, FFprobe catalog indexing, thumbnail generator, WebVTT subtitles, audit logging |
| **Storage Containment** | `crates/umh-storage/` | OS-enforced path jailing (`StorageSandbox`), forbidden system directory denylist, chunked staging, `.umh-versions` snapshots |
| **Identity & Crypto** | `crates/umh-identity/`, `crates/umh-crypto/` | 4-role RBAC (`SuperAdmin`, `HostAdmin`, `StandardUser`, `GuestUser`), Ed25519 QR device pairing, BLAKE3 audit chain |
| **Web Application** | `apps/web/` | Embedded SvelteKit 2 SPA with 17 color themes, `hls.js` player, responsive desktop/mobile layouts, Command Palette (`Ctrl+K`) |
| **Native Apps** | `apps/mobile/`, `apps/tv/`, `apps/desktop/` | Flutter clients for Android mobile, Android TV (Media3), and Windows/Linux desktop (`libmpv`) |
| **Docker & Reverse Proxy** | `docker-compose.yml`, `packaging/reverse-proxy/` | Ready-to-run Compose stack and HTTPS configs for Caddy v2, Nginx, and Traefik v3 |

1. Build the Web SPA (only required if you modified `apps/web`, as `umh-host` embeds `apps/web/build/` at compile time via `rust-embed`):
---

## 2. Launching the Hub & First-Time Setup

### Option A: Run Native Binary (`umh-host`)
1. *(Optional, only if `apps/web` changed)* Build the static SPA embedded by `umh-host`:
   ```powershell
   cd apps/web
   npm install
   npm run build
   cd ../..
   ```
2. Build and launch `umh-host`:
   - **Localhost only:**
     ```powershell
     cargo run --bin umh-host -- -b 127.0.0.1:8080
     ```
   - **LAN + Localhost (required if phones, TVs, or another PC on your Wi-Fi will connect):**
     ```powershell
     cargo run --bin umh-host -- -b 0.0.0.0:8080 --role Hybrid
     ```
3. On startup, `umh-host` generates a single-use **First-Run Setup Bootstrap Token**, prints it in the terminal, and saves it to:
   ```text
   data/setup_token.txt
2. Build and start the daemon:
   ```powershell
   # Bind localhost + all LAN/VPN interfaces in Hybrid mode (Hub + local storage)
   cargo run --release --bin umh-host -- -b 0.0.0.0:8080 -r Hybrid
   ```
4. Open the embedded Web Application in any browser:
   - Local UI: `http://127.0.0.1:8080/`
   - Interactive OpenAPI Explorer (Scalar): `http://127.0.0.1:8080/docs`
   - OpenAPI 3.1 JSON Spec: `http://127.0.0.1:8080/api/openapi.json`
   - Health & Metrics Probes: `http://127.0.0.1:8080/health` and `http://127.0.0.1:8080/metrics`
   - CLI options: `-b <ip:port>` (`UMH_BIND_ADDR`), `-p <port>`, `-r PrimaryHub | StorageNode | Hybrid` (`UMH_ROLE`).
   - Built-in endpoints:
     - Web UI: `http://127.0.0.1:8080/`
     - Scalar OpenAPI Docs: `http://127.0.0.1:8080/docs` and `http://127.0.0.1:8080/api/openapi.json`
     - Health & Metrics: `/health`, `/health/liveness`, `/health/readiness`, and `/metrics`

### Option B: Docker / Podman Compose

```bash
cp .env.example .env
# Edit .env to set UMH_HOST_STORAGE_DIR (e.g., D:/Media or /mnt/media)
# Edit .env to set UMH_HOST_STORAGE_DIR (for example D:/Media or /mnt/media)
docker compose up -d
# or: podman compose up -d
```

This launches both `umh-host` (`8080`) and `umh-relay` (`9090` control / `9091` data) from [docker-compose.yml](file:///g:/universalMediaHub/docker-compose.yml).
### First-Run Admin Bootstrap
On startup without an active admin session, `umh-host` prints a single-use 256-bit **First-Run Setup Bootstrap Token** and writes it to `data/setup_token.txt`.

1. Open `http://127.0.0.1:8080/#media` and click **Sign In** → **"First time setup? Redeem single-use bootstrap token →"** (or open **Storage Studio** → **Enroll Storage Root** to reach the inline token gate).
2. Paste the token from `data/setup_token.txt`, pick a username and password (minimum 8 characters), and submit to create your `SuperAdmin` account. Once redeemed, `data/setup_token.txt` is automatically deleted.

![First-Run Bootstrap Token Gate](screenshots/03_enroll_modal_token_gate.png)

---

## 2. How the Web UI Looks & Navigates
## 3. Media Library, Thumbnails & 17 Themes (`#media`)

The embedded SvelteKit 2 SPA uses URL-hash routing so any tab can be bookmarked or opened directly:
The **Media Library** organizes indexed content across **Movies**, **TV Series**, **Episodes & Videos**, **Music**, and **Photos**, with **Continue Watching**, **Next Up**, search, genre filtering, and **Grid | List** view toggles:

| Tab | Hash URL | Purpose |
| :--- | :--- | :--- |
| **Media Library** | `http://127.0.0.1:8080/#media` | Hero spotlight banner, Continue Watching, Next Up, Movies / TV Series / Music / Photos domain tabs, Search & Genre filter, Library Scanner modal |
| **Storage Studio** | `http://127.0.0.1:8080/#storage` | Interactive OS Onboarding Guide, live capacity & health telemetry gauges, Enroll/Edit/Probe/Unmount storage roots |
| **Remote Files** | `http://127.0.0.1:8080/#files` | Root switcher, breadcrumbs, drag-and-drop chunked resumable upload (`.umh-staging`), HTTP 206 downloads, BLAKE3 checksum metadata, `.umh-versions` rollback, mkdir/rename/delete |
| **Apps & Hub** | `http://127.0.0.1:8080/#platform` | One-click launcher across all features, Desktop/Mobile/TV apps, SDKs/CLI, live node telemetry, architecture map & remote access guide |
| **Admin Console** | `http://127.0.0.1:8080/#admin` | CPU/RSS/Session gauges, Live Transcode Supervisor (concurrency slider & kill switches), BLAKE3 tamper-evident audit log viewer & CSV/JSON export (`SuperAdmin`/`HostAdmin` only) |
| **Pair Device** | Header / Sidebar / `Ctrl+K` | Zero-trust Ed25519 QR & short-code pairing modal and enrolled device revocation |
| **Command Palette** | `Ctrl+K` | Quick navigation & search across all tabs and actions |
- **Automatic Frame Thumbnails:** `GET /api/v1/media/items/{media_id}/thumbnail` extracts and caches JPEG poster/preview frames via FFmpeg for both movies and episodes.
- **Collection Navigation:** Browse grouped series or switch directly to **Episodes & Videos** to see durations, resolutions, and watch progress bars on every item.

### First-Time Administrator Setup & Sign In
1. On a fresh host startup, `umh-host` creates a one-time setup token in `data/setup_token.txt`.
2. Click **Redeem Setup Token** in the hero banner (or go directly to `#storage` and click **Enroll Storage Root**, which includes an inline **First-Time Setup Token | Sign In** gate).
3. Paste the 64-character hex token from `data/setup_token.txt`, choose your username and password (minimum 8 characters), and complete setup.
4. Once redeemed, `data/setup_token.txt` is automatically deleted, you are signed in as `super_admin` (`Sync Active` green indicator appears), and future **Enroll Storage Root** prompts default automatically to **Sign In (Existing Admin)**.
![Media Library with Video Thumbnails and Episodes View (Light Theme)](screenshots/36_ux_thumbnails_and_episodes.png)

### Semantic Color Themes (17 Presets)
Switch themes live from the header dropdown—each preset adapts background contrast, accent borders, badges, and controls across all pages (`Light`, `Dark`, `AMOLED`, `Warm`, `Nord`, `Forest Green`, `Sage Green`, `Purple`, `Lavender`, `Magenta`, `Rose Pink`, `Amber Warm`, `Ocean Teal`, `Crimson`, and more):

| Forest Green + List View Toggle | Magenta Theme |
| :---: | :---: |
| ![Forest Green Theme](screenshots/37_ux_forest_green_list_view.png) | ![Magenta Theme](screenshots/38_ux_magenta_theme.png) |

### Photo Gallery Lightbox
Photos enrolled inside any storage root appear under **Photos** and open in a full-resolution lightbox (`GET /api/v1/media/photos/{photo_id}/file`) with one-click download:

![Photo Lightbox View](screenshots/29_subphase_4_1_1_photo_lightbox.png)

---

## 3. How to Onboard Any Storage Device
## 4. Adaptive Video Player & Multi-Format Streaming

UMH manages disks through **Storage Studio** (`#storage`) backed by a strict physical containment sandbox (`StorageSandbox`). Original files are never modified during indexing, and system root directories (`C:\Windows`, `C:\Program Files`, `/etc`, `/usr`, `/bin`, etc.) are automatically blocked.
Clicking **Play** starts a session via `POST /api/v1/streaming/sessions` and automatically selects the lowest-CPU delivery mode via UMH's **4-stage decision cascade**:

### Via the Web UI
1. Open `http://127.0.0.1:8080/#storage`.
2. Review the built-in **Storage Device Onboarding & Setup Guide** tabs for your environment:
   - **Windows (Local / USB / Mapped)**: Internal drives (`D:\Media`, `E:\Movies`), external USB drives (`F:\`), user folders (`C:\Users\<You>\Videos`), or mapped network drives (`Z:\`).
   - **Linux / Raspberry Pi**: Mounted paths (`/mnt/storage`, `/media/external`). Ensure read/execute permissions (`chmod -R a+rX /mnt/storage`).
   - **Docker & Podman Containers**: Map your host folder in `docker-compose.yml` (`- /path/on/host:/storage`) and enroll `/storage` inside UMH.
   - **NAS / Network SMB & NFS**: Map SMB share to a Windows drive letter (`Z:\`) or mount CIFS/NFS at `/mnt/nas`, then classify as `NetworkShare`.
3. Click **Enroll Storage Root**:
   - Enter a **Volume Display Name** (e.g., `Primary Media Vault`).
   - Enter the **Host Directory Canonical Path** or click one of the quick-fill preset chips (`Docker: /storage`, `Windows: D:\Media`, `USB: F:\`, `Linux: /mnt/storage`, etc.).
   - Choose **Storage Device Classification**: `LocalDisk`, `FastNvme`, `RemovableUsb`, `NetworkShare`, `OpticalMedia`, or `EphemeralScratch`.
   - Choose **Access Permission Mode**: `ReadWrite` (allows uploads, folder creation, renames) or `ReadOnly` (immutable safety lock for archival or USB drives).
   - Optionally set a **Storage Quota Cap (GB)** and toggle **Historical Versioning (`.umh-versions`)**.
4. Click **Enroll Storage Device**. Your volume immediately appears with `Active` status and available disk capacity.
1. **`DirectPlay`:** Native codec & container match (e.g., H.264 + Stereo AAC `.mp4` in browser) → streamed via `GET /api/v1/streaming/direct/{media_id}/{version_id}` with `HTTP 206 Partial Content` byte-range seeking (`0%` CPU).
2. **`DirectStream` (`Remux`):** Video & audio codecs supported, container incompatible (e.g., H.264 + AAC `.mov` in Chromium) → FFmpeg stream-copies video/audio (`-c:v copy -c:a copy`) into HLS.
3. **`AudioTranscode`:** Video compatible, audio incompatible or surround channels exceed client speakers (e.g., 5.1 AAC `.mp4` on stereo browser) → FFmpeg stream-copies video and downmixes audio to stereo AAC.
4. **`FullTranscode`:** Video codec/HDR/resolution/bitrate incompatible (e.g., 10-bit HEVC `.mkv` in Chromium) → GPU-accelerated (`Intel QSV` / `NVENC` / `AMF` / `VideoToolbox` / `VA-API`) or CPU 5-tier ABR HLS ladder (`1080p` down to `240p`). *(4K CPU-only transcoding is blocked to protect host stability.)*

### Via REST API / PowerShell
### In-Player Navigation, Smooth Timeline Seeking & Collection Queue
- **Top-left `← Library` button:** Stops the stream cleanly, saves resume progress, and returns directly to `#media`.
- **Top-right `Collection (N)` drawer & `Next ›` button:** Jump straight to any episode or movie in the library without exiting theater mode.
- **Smooth Scrubber Seeking:** Scrubbing inside the buffered HLS window seeks client-side instantly; scrubbing past it restarts FFmpeg transparently using fast keyframe `-ss` input seeking while keeping your absolute timeline timestamp synchronized.
- **Keyboard Shortcuts:** `Space`/`K` play/pause, `←`/`→` -10s/+10s, `↑`/`↓` volume, `M` mute, `F` fullscreen, `Esc` close.

```powershell
# 1. Authenticate and obtain Bearer token
$login = Invoke-RestMethod -Uri "http://127.0.0.1:8080/api/v1/auth/login" -Method Post `
  -ContentType "application/json" `
  -Body (@{ username = "admin"; password = "AdminPassword123!" } | ConvertTo-Json)
![Video Player Scrubber Seek, Back to Library, and Collection Queue Drawer](screenshots/39_ux_player_seek_and_collection.png)

$headers = @{ Authorization = "Bearer $($login.access_token)" }
### Live Multi-Format Verification (`.mp4` AudioTranscode & `.mov` Remux)
Both `.mp4` movies (`AudioTranscode`) and `.mov` 1080p clips (`Remux`) stream cleanly alongside `.mkv` HEVC series (`FullTranscode`):

# 2. Enroll a local folder, secondary drive, or USB root
Invoke-RestMethod -Uri "http://127.0.0.1:8080/api/v1/storage/roots" -Method Post `
  -Headers $headers -ContentType "application/json" `
  -Body (@{
      name = "Primary Media Vault"
      path = "G:\universalMediaHub\storage"
      storage_class = "LocalDisk"
      access_mode = "ReadWrite"
      versioning_enabled = $true
  } | ConvertTo-Json)
```
| `.mp4` Movie (`AudioTranscode`, 480p) | `.mov` 1080p Video (`Remux`, 1080p) |
| :---: | :---: |
| ![MP4 Movie Playback](screenshots/40_movie_mp4_playing.png) | ![MOV 1080p Playback](screenshots/41_movie_mov_playing.png) |

---

## 4. Scanning & Streaming Videos
## 5. Onboarding Storage & Restricting Folder/Drive Access

### Step 1: Index Your Media
1. Place video files (`.mp4`, `.mkv`, `.mov`, `.avi`, `.webm`) inside any enrolled storage root—using `Title (Year).mp4` naming (e.g., `Cosmic Discovery (2024).mp4`) lets the scanner extract title and release year automatically.
2. Go to **Media Library** (`#media`) and click **Scan** → **Start Library Scan** (or **Scan Library Now**).
3. Close the modal once `Completed` shows your discovered item count. Your movie appears in the **Spotlight** hero banner and grid cards.
Open **Storage Studio** (`#storage`) to view the interactive multi-OS onboarding guide, live disk telemetry, and **Enroll Storage Root** workflow:

### Step 2: Stream in the Browser
1. Click **Play Now** on the spotlight banner or click a movie poster card.
2. UMH creates a streaming session via `POST /api/v1/streaming/sessions`, evaluates the 4-stage playback decision matrix (`DirectPlay`, `DirectStream`, `AudioTranscode`, `FullTranscode`), and launches the full-screen HTML5 player overlay:
   - **DirectPlay** (e.g., H.264/AAC `.mp4` on Chromium/Edge/Firefox): Streams directly via `GET /api/v1/streaming/direct/{media_id}/{version_id}` using **HTTP `206 Partial Content` byte-range requests** so timeline seeking is instant with zero CPU transcode load.
   - **HLS Adaptive Bitrate**: Generates an RFC 8216 master playlist at `GET /api/v1/streaming/hls/{session_id}/master.m3u8` consumed by `hls.js` (or native HLS on Safari/iOS).
3. Keyboard shortcuts inside the player: `Space` / `k` (Play/Pause), `←` / `→` (-10s / +10s), `↑` / `↓` (Volume), `M` (Mute), `F` (Fullscreen), `Esc` (Close & save resume position).
![Storage Studio Manager and Onboarding Guide](screenshots/31_subphase_4_1_2_storage_real_disk.png)

### Quick `curl` / HTTP Byte-Range Verification
```bash
# Verify byte-range streaming (HTTP 206 Partial Content)
curl -I -r 0-1048575 "http://127.0.0.1:8080/api/v1/streaming/direct/<MEDIA_ID>/<VERSION_ID>"
### How to Onboard Storage From Every Source
- **Local Internal / External Drives (Windows, Linux, macOS):** Plug in or locate the folder (e.g., `D:\video`, `F:\USB_Media`, `/mnt/media/shows`), click **+ Enroll Storage Root**, select its classification (`LocalDisk`, `FastNvme`, `RemovableUsb`, etc.) and access mode (`ReadOnly` or `ReadWrite`). Scanning runs automatically on enrollment.
- **Additional Laptops & Desktops:** Run `umh-host -r StorageNode -b 0.0.0.0:8081` on each secondary machine and enroll its local folders there. *(Note: Cross-node single-URL proxying from one hub into remote `StorageNode` filesystems is not yet fully federated; each `StorageNode` serves its enrolled folders from its own host endpoint.)*
- **NAS Devices (SMB / NFS):** Mount the NAS share as an OS drive letter or mountpoint (`Z:\Media` or `/mnt/nas/movies`) on the host machine and enroll that mounted subfolder (`NetworkShare`).
- **Cloud Storage (S3, Google Drive, OneDrive, WebDAV):** Mount the cloud storage locally using `rclone mount`, then enroll a subfolder under that mount. Keep transcode scratch directories on fast local storage.
- **Mobile Devices:** Phones (`apps/mobile`) act as clients rather than storage-host daemons—connect to your Hub and upload photos/videos into a `ReadWrite` root via **Remote Files**.

### How Access Restriction Works (`StorageSandbox`)
Directory boundaries are strictly enforced by [crates/umh-storage/src/containment.rs](file:///g:/universalMediaHub/crates/umh-storage/src/containment.rs):
1. **Directory-Only Roots & System Denylist (`is_forbidden_system_path`):**
   - Whole Windows drive letters (`C:\`, `D:\`) and Unix `/` are rejected.
   - OS directories (`Windows`, `Program Files`, `ProgramData`, `$Recycle.Bin`, `/etc`, `/usr`, `/bin`, `/root`, `/System`, `/Library`, etc.) cannot be enrolled.
   - Single individual files cannot be enrolled directly (`host_path.is_dir()` is required); to expose specific files only, place them inside a dedicated shared folder (e.g., `D:\UMH_Shared`) and enroll only that folder.
2. **Canonical Path Containment (`clean_canonicalize`):**
   - Blocks `..`, `%2e%2e`, null bytes, Windows Alternate Data Streams (`:`), and reserved DOS device names (`CON`, `NUL`, `COM1`, etc.).
   - Resolves symlinks and Windows NTFS junctions to physical paths and rejects anything outside `canonical_root`.
3. **Immutable `ReadOnly` Lock:** Setting `access_mode = ReadOnly` blocks all uploads, folder creation, renames, copies, and deletes (`403 READ_ONLY_VIOLATION`).

### Verifying That Users Cannot Escape Shared Folders
Run the automated containment & file security test suite:
```powershell
cargo test -p umh-storage
cargo test -p umh-api --test files_tests
```
And verify manually against your live host (`http://127.0.0.1:8080`):
1. Try enrolling `C:\` or `C:\Windows` in Storage Studio → rejected (`ForbiddenSystemPath`).
2. Try downloading `../../Windows/System32/drivers/etc/hosts` or `%2e%2e%2f` via `/api/v1/files/download?root_id=<ROOT_ID>&path=...` → rejected (`403 PathTraversalAttempt`).
3. Create an NTFS junction inside an enrolled root (`cmd /c mklink /J D:\video\escape_test C:\Users`) and try opening `escape_test` in **Remote Files** → blocked after canonical resolution. *(Clean up with `cmd /c rmdir D:\video\escape_test`.)*
4. Switch a root to `ReadOnly` and try uploading/deleting in **Remote Files** → rejected (`403 READ_ONLY_VIOLATION`).

---

## 5. Browsing, Uploading & Downloading Remote Files
## 6. Remote Files Explorer (`#files`)

1. Open **Remote Files** (`http://127.0.0.1:8080/#files`).
2. Select any enrolled volume from the **Storage Root** dropdown at the top-right.
3. Click folders to traverse (`Root / movies / Cosmic Discovery (2024)`), switch between **Table** and **Grid** views, or filter by filename.
4. **Actions per file** (for `ReadWrite` roots):
   - **Upload**: Drag and drop files onto the dropzone or click **Upload**. Files are staged chunk-by-chunk inside `.umh-staging` and committed atomically with BLAKE3 integrity checks.
   - **Download**: Direct line-rate HTTP 206 resumable download (`GET /api/v1/files/download?root_id=...&path=...`).
   - **Version History**: Inspect and roll back prior revisions stored in `.umh-versions`.
   - **Metadata / Rename / Delete / New Folder**: Full non-destructive VFS file management protected by path-traversal sandboxing.
**Remote Files** turns any enrolled root into a browser-accessible remote drive supporting folder navigation, filtering, Table/Grid views, drag-and-drop chunked resumable uploads (`.umh-staging`), `.umh-versions` rollback snapshots, `HTTP 206` resumable downloads, and multi-select batch actions:

![Remote Files Explorer with Multi-Select Batch Actions](screenshots/32_subphase_4_1_2_files_batch_bar.png)

---

## 6. Accessing UMH Remotely (Outside Localhost)
## 7. Casting, Mobile Experience & Remote Endpoints

### Option 1: Same Local Network (Wi-Fi / Home LAN)
Use this for phones, tablets, laptops, and TVs on your home network:
1. Bind `umh-host` to all interfaces (`0.0.0.0:8080`) instead of `127.0.0.1:8080`:
   ```powershell
   .\target\release\umh-host.exe -b 0.0.0.0:8080 --role Hybrid
   ```
2. Find your host machine's LAN IPv4 address (e.g., `ipconfig` on Windows or `hostname -I` on Linux — for example `192.168.0.111`).
3. Allow inbound TCP port `8080` in your OS firewall (Windows Defender Firewall / `ufw allow 8080/tcp`).
4. Open `http://<YOUR_LAN_IP>:8080/` from any browser or device on the same network. Because the SPA is served same-origin by `umh-host`, API calls and streaming work automatically without extra CORS rules.
### LAN Casting & Multi-Device Access
Click **Cast** in the header or player to scan the LAN (mDNS / SSDP / DLNA / DIAL / AirPlay) or manually add a Smart TV / receiver IP, then control playback remotely from your phone or laptop:

### Option 2: Zero-Cost Encrypted Mesh VPN (Best Overall Security — WireGuard / Headscale / Tailscale)
If you want private, zero-port-forward remote streaming and large file transfers from phones, laptops, or remote sites **without exposing UMH to the public internet**:
![Cast to TV / Receiver Modal](screenshots/33_subphase_5_1_1_cast_picker.png)

| Stack | Cost & License | Why Choose It | Quick Setup |
| :--- | :--- | :--- | :--- |
| **Raw WireGuard** (`wg-quick` + **DuckDNS** free DDNS) | **100% Free & Open Source** (GPLv2) | Fastest raw throughput, zero third-party control plane, requires forwarding **1 UDP port** (`51820`). | 1. Register a free `<name>.duckdns.org` subdomain.<br>2. Install WireGuard server on host/router + WireGuard mobile/desktop app.<br>3. Connect VPN and open `http://<WG_HOST_IP>:8080`. |
| **Headscale + Tailscale Client** | **100% Free & Open Source** (BSD-3-Clause) | Self-hosted Tailscale coordination server (zero NAT port-forwarding needed via NAT traversal). | Deploy Headscale on a tiny free-tier VPS (Oracle Always Free / Fly.io), run `tailscale up --login-server https://hs.yourdomain.tld`, open `http://<TAILSCALE_IP>:8080`. |
| **Tailscale** (Personal Free Tier) | Free for personal use (open-source client, proprietary SaaS coordinator) | Zero infrastructure to maintain; works behind strict CGNAT in 2 minutes. | Install Tailscale on host + phone, bind `umh-host -b 0.0.0.0:8080`, access `http://<MACHINE>.ts.net:8080` or HTTPS via `tailscale serve --bg 8080`. |
### Responsive Web Shell & Native Clients
Every page adapts down to compact mobile viewports (`375px` bottom navigation dock shown below), and dedicated **Flutter** clients live in `apps/mobile`, `apps/tv`, and `apps/desktop`:

### Option 3: Zero-Cost Public HTTPS URL Without Port Forwarding (CGNAT-Friendly Tunnels)
When you want a public `https://media.yourdomain.com` URL usable by any external browser, remote app, or remote website (even behind ISP CGNAT):
![Mobile Responsive Layout (375px)](screenshots/28_subphase_3_1_1_mobile_375.png)

- **Cloudflare Tunnel (`cloudflared`, Apache-2.0 client + Free tier):**
  ```bash
  # Quick ephemeral HTTPS URL (no domain needed, zero config for instant testing):
  cloudflared tunnel --url http://127.0.0.1:8080
### Zero-Trust Device Pairing
New devices can authenticate either via username/password login or **Pair Device** (`#pairing`), which creates a 5-minute TTL challenge with QR URI + `XXXX-XXXX` code (3-strike lockout) and issues a Hub-signed Ed25519 enrollment ticket upon admin approval.

  # Permanent free HTTPS domain URL (point DNS via Cloudflare free plan):
  cloudflared tunnel route dns <tunnel-name> media.yourdomain.com
  cloudflared tunnel run --url http://127.0.0.1:8080 <tunnel-name>
  ```
  *Security note:* UMH now protects `/api/v1/storage/*`, `/api/v1/media/*`, and `/api/v1/streaming/*` with mandatory JWT/HMAC token authentication (`401 Unauthorized` unauthenticated) and `Content-Security-Policy` headers, so exposing via HTTPS tunnel keeps catalogs and files locked behind your login. *(Be mindful of Cloudflare's free-tier TOS if streaming bulk uncached video at high sustained volume; prefer WireGuard/Headscale/Caddy for heavy video.)*
---

- **Pangolin / `frp` (100% Open Source Self-Hosted Reverse Tunnel on Free VPS):**
  Run open-source **frp** (`frps` on a free-tier Linux VPS + `frpc` on your home host) paired with **Caddy** (`Caddyfile` included in [packaging/reverse-proxy/](file:///g:/universalMediaHub/packaging/reverse-proxy)) for automatic Let's Encrypt HTTPS with zero ISP port forwarding.
## 8. Admin Console & Current RBAC Status (`#admin`)

### Option 4: Direct Public Domain with Open-Source HTTPS Reverse Proxy (DuckDNS + Caddy / Nginx / Traefik)
If your router has a public IPv4/IPv6 address, you can get a completely free HTTPS URL with zero third-party tunnel bottleneck:
1. Create a free hostname at `https://www.duckdns.org` (e.g. `myumh.duckdns.org`) and forward router ports `80` and `443` to your UMH host.
2. Start UMH and **Caddy v2** using [packaging/reverse-proxy/Caddyfile](file:///g:/universalMediaHub/packaging/reverse-proxy/Caddyfile) (Apache-2.0):
   ```bash
   UMH_DOMAIN=myumh.duckdns.org UMH_HOST_ADDR=127.0.0.1:8080 caddy run --config packaging/reverse-proxy/Caddyfile
   ```
   Caddy provisions free Let's Encrypt TLS certificates automatically, flushes adaptive HLS chunks cleanly (`flush_interval -1`), and proxies WebSockets on `/api/v1/ws`. Ready templates for **Nginx** ([nginx.conf](file:///g:/universalMediaHub/packaging/reverse-proxy/nginx.conf)) and **Traefik v3** ([traefik.yml](file:///g:/universalMediaHub/packaging/reverse-proxy/traefik.yml)) are also included.
The **Admin Console** displays real-time host CPU/RAM RSS telemetry, active streaming sessions, hardware acceleration limits, and tamper-evident BLAKE3 audit logs (with chain verification and CSV/JSON export):

### Option 5: Connecting an External Remote Website or Native App (`UMH_CORS_ORIGINS`)
- **Same-origin Web App:** Opening `https://myumh.duckdns.org/` serves the Svelte UI directly from `umh-host`, so zero extra CORS configuration is needed.
- **External Remote Website / Frontend Hosting (e.g., GitHub Pages / Netlify / Vercel calling your host API):** Pass your remote origin in `UMH_CORS_ORIGINS`:
  ```bash
  UMH_CORS_ORIGINS="https://your-remote-frontend.example.com,https://app.example.org" ./umh-host -b 0.0.0.0:8080
  ```
  Then point the remote client's base API URL (`api.setBaseUrl(...)` or SDK `client = new UmhClient("https://myumh.duckdns.org")`) to your HTTPS UMH host URL.
- **Bulk Remote File Transfers:** Use **Remote Files (`#files`)** or `GET /api/v1/files/download?root_id=...&path=...` (supports HTTP 206 byte-range resume & streamed 256 KB chunks) and chunked resumable uploads (`POST /api/v1/files/upload/init` -> `PUT .../chunk/{idx}`). Note that for 100 GB+ automated backups over WAN, **WireGuard + SFTP/rsync** alongside UMH VFS provides line-rate multi-stream resume.
- **Self-Hosted Blind Relay (`umh-relay`)**: [apps/relay/](file:///g:/universalMediaHub/crates/umh-relay) provides a zero-knowledge Ed25519-admitted relay node; outbound tunnel dialing from `umh-host` on boot is pending final wiring, so use Options 2–4 for remote access today.
- **Native Clients & SDKs**: Mobile, Desktop, and TV Flutter clients live in [apps/mobile/](file:///g:/universalMediaHub/apps/mobile), [apps/desktop/](file:///g:/universalMediaHub/apps/desktop), and [apps/tv/](file:///g:/universalMediaHub/apps/tv), plus SDKs in [crates/umh-sdk/](file:///g:/universalMediaHub/crates/umh-sdk), [packages/sdk-ts/](file:///g:/universalMediaHub/packages/sdk-ts), and [packages/sdk-py/](file:///g:/universalMediaHub/packages/sdk-py).
![System Administration Console (Nordic Theme)](screenshots/25_subphase_2_1_2_admin_nord.png)

### Honest Audit of Role-Based Access Control (RBAC) Today
`AccountRole` defines 4 roles in [crates/umh-identity/src/account.rs](file:///g:/universalMediaHub/crates/umh-identity/src/account.rs): `GuestUser (0)`, `StandardUser (1)`, `HostAdmin (2)`, and `SuperAdmin (3)`.

| Area | Current Behavior |
| :--- | :--- |
| **Admin Routes (`storage.rs`, `admin.rs`, `media.rs` scan, `streaming.rs` list/prune)** | **Enforced (`RequireAdmin`):** Only `SuperAdmin` and `HostAdmin` can enroll/edit/unmount roots, trigger scans, change transcode concurrency, kill streams, view audit logs, or restore backups. |
| **Guest Restrictions (`files.rs`, `pairing.rs`)** | **Enforced:** `GuestUser` is explicitly blocked (`403`) from uploading, mkdir, deleting, renaming, copying, restoring versions, or approving/rejecting device pairing. |
| **Session & Upload Ownership (`streaming.rs`, `files.rs`, `auth.rs`)** | **Enforced:** Non-admins can only control/terminate their own streaming sessions, chunked uploads, and auth sessions. |
| **Per-Root ACLs for `StandardUser` (Gap)** | Any non-guest signed-in user can currently browse/upload/delete inside any `ReadWrite` root (per-root ACL filtering is not wired into `files.rs`/`media.rs` yet). *Use `ReadOnly` roots when sharing libraries.* |
| **User Management Endpoint (Gap)** | First-run `bootstrap` creates the initial `SuperAdmin`; an admin REST/UI endpoint to invite/create `StandardUser` or `GuestUser` accounts with separate logins is not yet exposed. |
| **`SuperAdmin` vs. `HostAdmin` (Gap)** | `RequireSuperAdmin` exists in middleware, though current admin routes use `RequireAdmin` (treating `SuperAdmin` and `HostAdmin` identically). |

---

## 7. Current Operational Notes & Architecture Reality Check
## 9. Apps Hub, Remote Access Outside LAN & Production Checklist

1. **Identity & SQLite Persistence (`data/host/`)**: [services/host/src/main.rs](file:///g:/universalMediaHub/services/host/src/main.rs) persists a 32-byte host identity seed in `data/host/identity.seed` (keeping the `UMH-DEV-...` fingerprint and session HMAC key stable across reboots) and connects to SQLite (`data/host/umh.db`) with schema migrations + automatic restoration of enrolled `storage_roots` on startup. *Pending enhancement:* `AccountManager`, `MediaCatalog`, `WatchHistoryManager`, and `AuditChainBuilder` remain in-memory on restart until full repository synchronization is wired.
2. **Real FFmpeg Live Transcoding & Progressive Streaming**: Non-DirectPlay files (such as `.mkv`, HEVC/x265 10-bit, incompatible audio) spawn a managed background `ffmpeg` HLS worker (`TranscodeProcessGuard`) outputting H.264 `yuv420p` + AAC `.ts` segments in ephemeral scratch storage. Progressive `DirectPlay` (`/api/v1/streaming/direct/...`) and file downloads (`/api/v1/files/download`) stream in O(1)-memory `256 KB` chunks with HTTP 206 seeking.
3. **FFprobe Multi-Domain Scanner**: `POST /api/v1/media/scan` runs concurrent `ffprobe` (`MediaProber`) extraction to capture real durations, video/audio codecs, resolutions, HDR flags, and `parse_episode_numbers` TV Series/Season/Episode grouping (alongside Movies, Music tracks, and Photos).
4. **Security Boundaries & Known Audit Items**: All `/api/v1/storage/*`, `/api/v1/media/*`, and `/api/v1/streaming/*` routes require authentication; see [docs/GAP_AND_SECURITY_REPORT.md](file:///g:/universalMediaHub/docs/GAP_AND_SECURITY_REPORT.md) for the complete staged security audit (including open `wasmtime v29.0.1` dependency advisories reported by `cargo deny check`).
Open **Apps & Hub** (`#platform`) to jump to client docs, OpenAPI `/docs`, Prometheus `/metrics`, live node identity fingerprint (`UMH-DEV-...`), and remote setup instructions:

![Apps, Platforms and Architecture Hub](screenshots/10_platform_architecture_hub.png)

### How to Stream Securely Outside Your Home / LAN
1. **Private Mesh VPN (Best Security & Throughput):** Install **Tailscale** or **WireGuard** on the host and your phone/TV/laptop. Connect to `http://<tailscale-or-wg-ip>:8080` with zero router ports opened.
2. **Public HTTPS URL with Reverse Proxy:** Place **Caddy v2**, **Nginx**, or **Traefik v3** (templates in [packaging/reverse-proxy/](file:///g:/universalMediaHub/packaging/reverse-proxy)) in front of `umh-host` for automatic TLS 1.3 certificates, HLS chunk flushing, and WebSocket proxying. If hosting a separate external frontend domain, pass `UMH_CORS_ORIGINS=https://your-frontend.example.com`.
3. **CGNAT / Firewall Traversal:** Deploy `umh-relay` ([services/relay/src/main.rs](file:///g:/universalMediaHub/services/relay/src/main.rs)) on a lightweight VPS (`9090` control / `9091` data) or pair with `cloudflared` / `frp` + Caddy.

### Production Readiness Checklist
Before exposing UMH as a shared multi-user production server:
1. **Complete SQLite State Persistence:** Currently `data/host/umh.db` persists enrolled `storage_roots` (and `data/host/identity.seed` persists the host Ed25519 identity), while `AccountManager`, `BootstrapManager`, `EnrolledDeviceManager`, `MediaCatalog`, and `WatchHistoryManager` reset in memory on process restart ([crates/umh-api/src/state.rs](file:///g:/universalMediaHub/crates/umh-api/src/state.rs)). Persist all identity, catalog, and watch-history tables to SQLite so reboots require zero re-bootstrapping or re-scanning.
2. **Add Admin User Provisioning & Per-Root ACLs:** Expose `/api/v1/admin/users` (under `RequireSuperAdmin`) and enforce per-account root grants (`ReadOnly`, `ReadWrite`, `None`) in `files.rs` and `media.rs`.
3. **Terminate TLS & Restrict CORS:** Always run behind HTTPS reverse proxy or WireGuard/Tailscale and lock `UMH_CORS_ORIGINS`.
4. **Rate Limiting, Quotas & Service Supervision:** Add IP rate-limiting on `/api/v1/auth/*` and `/api/v1/pairing/*`, enforce upload quotas per user, run under `systemd` / Windows Service, scrape `/metrics` + `/health/readiness`, and back up `data/host/` alongside Admin Console snapshots.
