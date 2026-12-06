# Universal Media Hub (UMH) — Local & Remote Walkthrough Guide

This hands-on guide walks through running **Universal Media Hub (UMH)** locally, onboarding storage devices across Windows/Linux/Docker/NAS, scanning and streaming videos, managing files remotely, and exposing your hub securely over LAN or the internet.

---

## 1. Starting the Server Locally

### Option A: Native Binary (Fastest Local Run)

1. Build the Web SPA (only required if you modified `apps/web`, as `umh-host` embeds `apps/web/build/` at compile time via `rust-embed`):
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
   ```
4. Open the embedded Web Application in any browser:
   - Local UI: `http://127.0.0.1:8080/`
   - Interactive OpenAPI Explorer (Scalar): `http://127.0.0.1:8080/docs`
   - OpenAPI 3.1 JSON Spec: `http://127.0.0.1:8080/api/openapi.json`
   - Health & Metrics Probes: `http://127.0.0.1:8080/health` and `http://127.0.0.1:8080/metrics`

### Option B: Docker / Podman Compose

```bash
cp .env.example .env
# Edit .env to set UMH_HOST_STORAGE_DIR (e.g., D:/Media or /mnt/media)
docker compose up -d
# or: podman compose up -d
```

This launches both `umh-host` (`8080`) and `umh-relay` (`9090` control / `9091` data) from [docker-compose.yml](file:///g:/universalMediaHub/docker-compose.yml).

---

## 2. How the Web UI Looks & Navigates

The embedded SvelteKit 2 SPA uses URL-hash routing so any tab can be bookmarked or opened directly:

| Tab | Hash URL | Purpose |
| :--- | :--- | :--- |
| **Media Library** | `http://127.0.0.1:8080/#media` | Hero spotlight banner, Continue Watching, Next Up, Movies / TV Series / Music / Photos domain tabs, Search & Genre filter, Library Scanner modal |
| **Storage Studio** | `http://127.0.0.1:8080/#storage` | Interactive OS Onboarding Guide, live capacity & health telemetry gauges, Enroll/Edit/Probe/Unmount storage roots |
| **Remote Files** | `http://127.0.0.1:8080/#files` | Root switcher, breadcrumbs, drag-and-drop chunked resumable upload (`.umh-staging`), HTTP 206 downloads, BLAKE3 checksum metadata, `.umh-versions` rollback, mkdir/rename/delete |
| **Apps & Hub** | `http://127.0.0.1:8080/#platform` | One-click launcher across all features, Desktop/Mobile/TV apps, SDKs/CLI, live node telemetry, architecture map & remote access guide |
| **Admin Console** | `http://127.0.0.1:8080/#admin` | CPU/RSS/Session gauges, Live Transcode Supervisor (concurrency slider & kill switches), BLAKE3 tamper-evident audit log viewer & CSV/JSON export (`SuperAdmin`/`HostAdmin` only) |
| **Pair Device** | Header / Sidebar / `Ctrl+K` | Zero-trust Ed25519 QR & short-code pairing modal and enrolled device revocation |
| **Command Palette** | `Ctrl+K` | Quick navigation & search across all tabs and actions |

### First-Time Administrator Setup & Sign In
1. On a fresh host startup, `umh-host` creates a one-time setup token in `data/setup_token.txt`.
2. Click **Redeem Setup Token** in the hero banner (or go directly to `#storage` and click **Enroll Storage Root**, which includes an inline **First-Time Setup Token | Sign In** gate).
3. Paste the 64-character hex token from `data/setup_token.txt`, choose your username and password (minimum 8 characters), and complete setup.
4. Once redeemed, `data/setup_token.txt` is automatically deleted, you are signed in as `super_admin` (`Sync Active` green indicator appears), and future **Enroll Storage Root** prompts default automatically to **Sign In (Existing Admin)**.

---

## 3. How to Onboard Any Storage Device

UMH manages disks through **Storage Studio** (`#storage`) backed by a strict physical containment sandbox (`StorageSandbox`). Original files are never modified during indexing, and system root directories (`C:\Windows`, `C:\Program Files`, `/etc`, `/usr`, `/bin`, etc.) are automatically blocked.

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

### Via REST API / PowerShell

```powershell
# 1. Authenticate and obtain Bearer token
$login = Invoke-RestMethod -Uri "http://127.0.0.1:8080/api/v1/auth/login" -Method Post `
  -ContentType "application/json" `
  -Body (@{ username = "admin"; password = "AdminPassword123!" } | ConvertTo-Json)

$headers = @{ Authorization = "Bearer $($login.access_token)" }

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

---

## 4. Scanning & Streaming Videos

### Step 1: Index Your Media
1. Place video files (`.mp4`, `.mkv`, `.mov`, `.avi`, `.webm`) inside any enrolled storage root—using `Title (Year).mp4` naming (e.g., `Cosmic Discovery (2024).mp4`) lets the scanner extract title and release year automatically.
2. Go to **Media Library** (`#media`) and click **Scan** → **Start Library Scan** (or **Scan Library Now**).
3. Close the modal once `Completed` shows your discovered item count. Your movie appears in the **Spotlight** hero banner and grid cards.

### Step 2: Stream in the Browser
1. Click **Play Now** on the spotlight banner or click a movie poster card.
2. UMH creates a streaming session via `POST /api/v1/streaming/sessions`, evaluates the 4-stage playback decision matrix (`DirectPlay`, `DirectStream`, `AudioTranscode`, `FullTranscode`), and launches the full-screen HTML5 player overlay:
   - **DirectPlay** (e.g., H.264/AAC `.mp4` on Chromium/Edge/Firefox): Streams directly via `GET /api/v1/streaming/direct/{media_id}/{version_id}` using **HTTP `206 Partial Content` byte-range requests** so timeline seeking is instant with zero CPU transcode load.
   - **HLS Adaptive Bitrate**: Generates an RFC 8216 master playlist at `GET /api/v1/streaming/hls/{session_id}/master.m3u8` consumed by `hls.js` (or native HLS on Safari/iOS).
3. Keyboard shortcuts inside the player: `Space` / `k` (Play/Pause), `←` / `→` (-10s / +10s), `↑` / `↓` (Volume), `M` (Mute), `F` (Fullscreen), `Esc` (Close & save resume position).

### Quick `curl` / HTTP Byte-Range Verification
```bash
# Verify byte-range streaming (HTTP 206 Partial Content)
curl -I -r 0-1048575 "http://127.0.0.1:8080/api/v1/streaming/direct/<MEDIA_ID>/<VERSION_ID>"
```

---

## 5. Browsing, Uploading & Downloading Remote Files

1. Open **Remote Files** (`http://127.0.0.1:8080/#files`).
2. Select any enrolled volume from the **Storage Root** dropdown at the top-right.
3. Click folders to traverse (`Root / movies / Cosmic Discovery (2024)`), switch between **Table** and **Grid** views, or filter by filename.
4. **Actions per file** (for `ReadWrite` roots):
   - **Upload**: Drag and drop files onto the dropzone or click **Upload**. Files are staged chunk-by-chunk inside `.umh-staging` and committed atomically with BLAKE3 integrity checks.
   - **Download**: Direct line-rate HTTP 206 resumable download (`GET /api/v1/files/download?root_id=...&path=...`).
   - **Version History**: Inspect and roll back prior revisions stored in `.umh-versions`.
   - **Metadata / Rename / Delete / New Folder**: Full non-destructive VFS file management protected by path-traversal sandboxing.

---

## 6. Accessing UMH Remotely (Outside Localhost)

### Option 1: Same Local Network (Wi-Fi / Home LAN)
Use this for phones, tablets, laptops, and TVs on your home network:
1. Bind `umh-host` to all interfaces (`0.0.0.0:8080`) instead of `127.0.0.1:8080`:
   ```powershell
   .\target\release\umh-host.exe -b 0.0.0.0:8080 --role Hybrid
   ```
2. Find your host machine's LAN IPv4 address (e.g., `ipconfig` on Windows or `hostname -I` on Linux — for example `192.168.0.111`).
3. Allow inbound TCP port `8080` in your OS firewall (Windows Defender Firewall / `ufw allow 8080/tcp`).
4. Open `http://<YOUR_LAN_IP>:8080/` from any browser or device on the same network. Because the SPA is served same-origin by `umh-host`, API calls and streaming work automatically without extra CORS rules.

### Option 2: Zero-Cost Encrypted Mesh VPN (Best Overall Security — WireGuard / Headscale / Tailscale)
If you want private, zero-port-forward remote streaming and large file transfers from phones, laptops, or remote sites **without exposing UMH to the public internet**:

| Stack | Cost & License | Why Choose It | Quick Setup |
| :--- | :--- | :--- | :--- |
| **Raw WireGuard** (`wg-quick` + **DuckDNS** free DDNS) | **100% Free & Open Source** (GPLv2) | Fastest raw throughput, zero third-party control plane, requires forwarding **1 UDP port** (`51820`). | 1. Register a free `<name>.duckdns.org` subdomain.<br>2. Install WireGuard server on host/router + WireGuard mobile/desktop app.<br>3. Connect VPN and open `http://<WG_HOST_IP>:8080`. |
| **Headscale + Tailscale Client** | **100% Free & Open Source** (BSD-3-Clause) | Self-hosted Tailscale coordination server (zero NAT port-forwarding needed via NAT traversal). | Deploy Headscale on a tiny free-tier VPS (Oracle Always Free / Fly.io), run `tailscale up --login-server https://hs.yourdomain.tld`, open `http://<TAILSCALE_IP>:8080`. |
| **Tailscale** (Personal Free Tier) | Free for personal use (open-source client, proprietary SaaS coordinator) | Zero infrastructure to maintain; works behind strict CGNAT in 2 minutes. | Install Tailscale on host + phone, bind `umh-host -b 0.0.0.0:8080`, access `http://<MACHINE>.ts.net:8080` or HTTPS via `tailscale serve --bg 8080`. |

### Option 3: Zero-Cost Public HTTPS URL Without Port Forwarding (CGNAT-Friendly Tunnels)
When you want a public `https://media.yourdomain.com` URL usable by any external browser, remote app, or remote website (even behind ISP CGNAT):

- **Cloudflare Tunnel (`cloudflared`, Apache-2.0 client + Free tier):**
  ```bash
  # Quick ephemeral HTTPS URL (no domain needed, zero config for instant testing):
  cloudflared tunnel --url http://127.0.0.1:8080

  # Permanent free HTTPS domain URL (point DNS via Cloudflare free plan):
  cloudflared tunnel route dns <tunnel-name> media.yourdomain.com
  cloudflared tunnel run --url http://127.0.0.1:8080 <tunnel-name>
  ```
  *Security note:* UMH now protects `/api/v1/storage/*`, `/api/v1/media/*`, and `/api/v1/streaming/*` with mandatory JWT/HMAC token authentication (`401 Unauthorized` unauthenticated) and `Content-Security-Policy` headers, so exposing via HTTPS tunnel keeps catalogs and files locked behind your login. *(Be mindful of Cloudflare's free-tier TOS if streaming bulk uncached video at high sustained volume; prefer WireGuard/Headscale/Caddy for heavy video.)*

- **Pangolin / `frp` (100% Open Source Self-Hosted Reverse Tunnel on Free VPS):**
  Run open-source **frp** (`frps` on a free-tier Linux VPS + `frpc` on your home host) paired with **Caddy** (`Caddyfile` included in [packaging/reverse-proxy/](file:///g:/universalMediaHub/packaging/reverse-proxy)) for automatic Let's Encrypt HTTPS with zero ISP port forwarding.

### Option 4: Direct Public Domain with Open-Source HTTPS Reverse Proxy (DuckDNS + Caddy / Nginx / Traefik)
If your router has a public IPv4/IPv6 address, you can get a completely free HTTPS URL with zero third-party tunnel bottleneck:
1. Create a free hostname at `https://www.duckdns.org` (e.g. `myumh.duckdns.org`) and forward router ports `80` and `443` to your UMH host.
2. Start UMH and **Caddy v2** using [packaging/reverse-proxy/Caddyfile](file:///g:/universalMediaHub/packaging/reverse-proxy/Caddyfile) (Apache-2.0):
   ```bash
   UMH_DOMAIN=myumh.duckdns.org UMH_HOST_ADDR=127.0.0.1:8080 caddy run --config packaging/reverse-proxy/Caddyfile
   ```
   Caddy provisions free Let's Encrypt TLS certificates automatically, flushes adaptive HLS chunks cleanly (`flush_interval -1`), and proxies WebSockets on `/api/v1/ws`. Ready templates for **Nginx** ([nginx.conf](file:///g:/universalMediaHub/packaging/reverse-proxy/nginx.conf)) and **Traefik v3** ([traefik.yml](file:///g:/universalMediaHub/packaging/reverse-proxy/traefik.yml)) are also included.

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

---

## 7. Current Operational Notes & Architecture Reality Check

1. **Identity & SQLite Persistence (`data/host/`)**: [services/host/src/main.rs](file:///g:/universalMediaHub/services/host/src/main.rs) persists a 32-byte host identity seed in `data/host/identity.seed` (keeping the `UMH-DEV-...` fingerprint and session HMAC key stable across reboots) and connects to SQLite (`data/host/umh.db`) with schema migrations + automatic restoration of enrolled `storage_roots` on startup. *Pending enhancement:* `AccountManager`, `MediaCatalog`, `WatchHistoryManager`, and `AuditChainBuilder` remain in-memory on restart until full repository synchronization is wired.
2. **Real FFmpeg Live Transcoding & Progressive Streaming**: Non-DirectPlay files (such as `.mkv`, HEVC/x265 10-bit, incompatible audio) spawn a managed background `ffmpeg` HLS worker (`TranscodeProcessGuard`) outputting H.264 `yuv420p` + AAC `.ts` segments in ephemeral scratch storage. Progressive `DirectPlay` (`/api/v1/streaming/direct/...`) and file downloads (`/api/v1/files/download`) stream in O(1)-memory `256 KB` chunks with HTTP 206 seeking.
3. **FFprobe Multi-Domain Scanner**: `POST /api/v1/media/scan` runs concurrent `ffprobe` (`MediaProber`) extraction to capture real durations, video/audio codecs, resolutions, HDR flags, and `parse_episode_numbers` TV Series/Season/Episode grouping (alongside Movies, Music tracks, and Photos).
4. **Security Boundaries & Known Audit Items**: All `/api/v1/storage/*`, `/api/v1/media/*`, and `/api/v1/streaming/*` routes require authentication; see [docs/GAP_AND_SECURITY_REPORT.md](file:///g:/universalMediaHub/docs/GAP_AND_SECURITY_REPORT.md) for the complete staged security audit (including open `wasmtime v29.0.1` dependency advisories reported by `cargo deny check`).
