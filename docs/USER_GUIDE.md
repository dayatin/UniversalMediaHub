# Universal Media Hub (`v1.0.0`) — Comprehensive User Guide

Universal Media Hub (UMH) is a self-hosted personal media streaming platform, encrypted remote file manager, photo gallery, and federated storage ecosystem. You run your own Hub (`umh-host`) directly on Windows, macOS, Linux, Docker, NAS devices, or Kubernetes, and connect securely from any web browser, Desktop app, Mobile app, Smart TV, or CLI client.

---

## 1. First-Run Setup, Login & Credentials

### Quick Start (Local Host or Windows 1-Click Launcher)
- **Windows Automated Setup (Recommended):** Open PowerShell as Administrator and run [setup-windows.ps1](../packaging/services/windows/setup-windows.ps1) to automatically set `UMH_BIND_ADDR=0.0.0.0:8080`, add the Windows Firewall rule for port `8080`, enable `tailscale serve` HTTPS (when Tailscale HTTPS Certificates are active), start `umh-host`, and open the Web Setup UI.
- **Manual Launch (Windows / Linux / macOS):** Start `umh-host -b 0.0.0.0:8080` (for LAN/Tailscale access) or `umh-host` (localhost only).

### Initial Setup Bootstrap (`First Launch Only`)
When `umh-host` starts against an empty database:
1. It generates a single-use **256-bit Setup Bootstrap Token** and:
   - Prints it to the terminal logs (`First-Run Setup Bootstrap Token: ...`), and
   - Writes it to `data/setup_token.txt` (or `<UMH_DATA_DIR>/setup_token.txt` if `UMH_DATA_DIR` is set).
2. Open the Web UI at `http://127.0.0.1:8080`.
3. Open the **Bootstrap Setup Wizard** (or send `POST /api/v1/auth/bootstrap`) and enter:
   - **Bootstrap Token:** Copy the token from `setup_token.txt` or logs.
   - **Username:** Your initial `SuperAdmin` account name (e.g., `admin`).
   - **Password:** Any non-whitespace password between **8 and 256 characters** (hashed via Argon2id).
4. Once completed, the bootstrap endpoint automatically locks itself permanently and removes `setup_token.txt`.

### Signing In & Household Profiles
- Click **Sign In** in the top header and enter your `Username` and `Password`.
- **Household Profiles:** Each account can hold isolated profiles (for personal watch history, favorites, collections, playlists, and photo albums) optionally secured by a **4–8 digit PIN**. Use the top-right profile menu to switch profiles.
- **Session Persistence:** Sessions store JWT + refresh rotation tokens in SQLite (`auth_sessions`) so restarts keep valid sessions alive while revoking compromised sessions immediately.

### Forgot Password / Fresh Reset
UMH never stores plaintext passwords. If you forgot your `SuperAdmin` password on a single-user server:
- **Reset via another `SuperAdmin`:** Any other `SuperAdmin` can open **Admin Console → Users & Roles → Reset Password**.
- **Fresh database setup:** Stop `umh-host`, rename or delete `<UMH_DATA_DIR>/umh.db*` (`data/host/umh.db*`), and restart `umh-host` to generate a new `setup_token.txt` (or use `UMH_DATA_DIR=data/fresh` on a different port without touching existing data).

---

## 2. User Roles & Access Control (RBAC & Per-Root ACLs)

UMH enforces strict Role-Based Access Control plus **Per-Storage-Root Access Control Lists (ACLs)**:

| Role | What They Can Do | What They Cannot Do |
| :--- | :--- | :--- |
| **`SuperAdmin`** | Full control: enroll/delete storage, configure Root ACLs, manage all users & roles, export audit logs, manage share settings, create/restore encrypted backups. | Cannot delete self or demote the last active `SuperAdmin`. |
| **`HostAdmin`** | Enroll storage roots, trigger scans, clear caches, view system metrics/transcodes. | Cannot create/delete/reset users or modify Root ACLs (`403 Forbidden`). |
| **`StandardUser`** | Browse media, stream, create personal collections/playlists/tags/albums, browse/upload/download files inside permitted `ReadWrite` roots, create share links. | Cannot enroll storage roots, access Admin Console, or mutate `ReadOnly` roots. |
| **`GuestUser`** | Read-only access exclusively to storage roots explicitly granted to them. | Cannot modify files, create shares, or browse ungranted roots. |

### Per-Root ACLs (`None` / `ReadOnly` / `ReadWrite`)
In **Storage Studio**, click the **ACL Shield** on any storage root to assign `None`, `ReadOnly`, or `ReadWrite` per account:
- Setting `None` completely hides that folder's media items, search hits, photo gallery entries, and files from that user.
- Setting `ReadOnly` (at either the Storage Root level or User ACL level) allows streaming and downloads while blocking deletes, renames, uploads, mkdir, move-out, or destructive edits (`403 Forbidden`).
- Physical sandbox containment blocks `../`, encoded `%2e%2e`, null bytes, Windows reserved device names (`CON`/`NUL`/`PRN`), and symlink/junction escapes outside enrolled roots.

---

## 3. Onboarding Storage (`Storage Studio`)

1. Open **Storage Studio** in the left navigation rail and click **+ Enroll Storage Root**.
2. Use the built-in **Visual Host Drive & Folder Browser** (under **Browse Folders**) to click any local drive, USB disk, or user Media folder (`Videos`, `Pictures`, `Music`) and tap **Select** / **Use This Folder**—no manual path typing required. Or enter:
   - **Name:** Friendly label (e.g., `Movies`, `Family Photos`, `NAS Vault`).
   - **Host Path:** Canonical local or mounted filesystem path (e.g., `D:\video`, `/mnt/nas/media`, `/storage`).
   - **Storage Class:** `FastNvme`, `LocalDisk`, `RemovableUsb`, `NetworkShare`, `OpticalMedia`, or `EphemeralScratch`.
   - **Access Mode:** `ReadWrite` or `ReadOnly`.
   - **Quota (Optional):** Soft/hard byte budget for uploads and versioning.
3. Click **Enroll Root**. UMH validates host containment rules, persists the root into SQLite, and starts scanning automatically.

### Onboarding Multiple Distributed Devices (`Federation, Mobile Upload & Relay`)
Clients (**Phone, Tablet, TV, Browser, Desktop**) always connect only to your **Primary Hub**. Additional storage devices connect into that Primary Hub so all libraries appear together:
1. **External USB Drives / Extra Local Disks:** Plug into the Primary Hub PC and click **+ Enroll Storage Root → Browse Folders**.
2. **NAS (`SMB` / `NFS`):** Mount the network share on the Hub PC (e.g., Windows `Z:\Media` or Linux `/mnt/nas`) and enroll it in **Storage Studio**.
3. **Another Laptop / Desktop (`StorageNode`):** Run UMH on the secondary machine as a `StorageNode` (over LAN IP, Tailscale hostname, or `umh-relay`):
   ```bash
   umh-host --role StorageNode --name "LaptopDrive" \
     --endpoint "http://<LAPTOP-LAN-OR-TAILSCALE-IP>:8080" \
     --pair-token "my-cluster-secret" \
     --bind 0.0.0.0:8080
   ```
   Then open **Storage Studio → Federation → Pair Remote Node** on your Primary Hub and paste the endpoint + pair token (mutual Ed25519 verification). Your Primary Hub automatically proxies byte-range (`HTTP 206`) media streams and remote files from that laptop under your **same Primary Hub domain**—no reverse proxy is needed on the storage laptop.
4. **Remote Nodes Behind CGNAT / Firewalls:** Deploy `umh-relay` on a public server and launch `umh-host --relay umh-relay://<VPS-IP>:9090` to open an automatic `X25519 + ChaCha20-Poly1305` outbound tunnel.
5. **Phones & Tablets Contributing Photos:** Mobile devices do not run background server daemons; enable **Background Photo Auto-Backup** in the Mobile App (**Profile**) or upload files via **Files** so they sync securely into your Hub storage.
6. **Cloud Storage (Cloudflare R2 Free 10 GB / S3 / Google Drive / OneDrive / WebDAV):** Mount cloud buckets via `rclone mount` or WebDAV onto the Hub host (`Z:\Cloud` on Windows or `/mnt/cloud` on Linux), then click **Browse Folders** in **Storage Studio → + Enroll Storage Root** and pick `NetworkShare`. See **Cloud Storage (R2 / S3 / Drive)** inside the Storage Onboarding Guide.

---

## 4. Media Library & Cinema Player

- **Domain Tabs:** Switch smoothly across **Home**, **Movies**, **TV Series**, **Episodes**, **Lists** (Collections & Playlists), **Music**, and **Photos**.
- **Search & Multi-Facet Filtering:** Use **Search** (`Ctrl+K` globally or catalog search powered by SQLite FTS5) and filter simultaneously by **Genre**, **Year**, **Quality (4K/1080p/720p/480p)**, **Codec**, and custom **User Tags**.
- **Rich Metadata & Sidecars:** Drop `.nfo` / `tvshow.nfo` metadata, sidecar artwork (`poster.jpg`, `fanart.jpg`), and `.vtt` / `.srt` subtitles next to media files — UMH indexes and caches them locally. Opt-in TMDb enrichment is available via `UMH_TMDB_API_KEY`.
- **4-Stage Playback Engine:**
  - Automatically picks **Direct Play** (0% CPU) → **Direct Stream Remux** → **Audio Transcode** → **Hardware/CPU Full Transcode** (supporting `.mp4`, `.mkv`, `.mov`, HEVC/AV1, multi-audio, and WebVTT subtitles).
  - Supports **Trickplay scrubbing thumbnails**, **Picture-in-Picture (`P`)**, **Live Subtitle Offset & Font Styling**, **Player Skins (`Cinema`, `Minimal`, `Theater`)**, **Playback Speed**, **Auto-Next Queue**, **Cast Picker**, and optional **`Server HQ` upscaling** (`UMH_ENABLE_SERVER_UPSCALE=1`).
- **Themes & Accessibility:** Pick from **17 WCAG AA themes** (`Light`, `Midnight`, `OLED`, `Amber Warm`, `Forest`, `Magenta`, `Amethyst`, `Crimson`, etc.) in the top header dropdown, with keyboard navigation and `prefers-reduced-motion` support.

---

## 5. Photo Gallery, Map, Editor & Privacy-First AI

Inside **Media Library → Photos**:
- **Timeline View:** Windowed virtual scroll handling thousands of photos cleanly with date scrubber jump navigation and EXIF metadata drawers (`ISO`, aperture, camera model, shutter, GPS).
- **Map View:** Interactive Mercator cluster map built from embedded EXIF GPS coordinates with thumbnail popups.
- **Albums & Slideshow:** Create per-profile photo albums, run full-screen interval slideshows, and perform batch tagging, read-only-guarded deletion, or streaming **Batch ZIP Download**.
- **Non-Destructive Photo Editor:** Rotate, flip, crop, adjust brightness/contrast/saturation/grayscale/sepia, save as a versioned copy or overwrite while preserving original `.umh-versions` snapshots for 1-click restore.
- **People & Local AI Search (Opt-In):** Enable `UMH_ENABLE_LOCAL_AI=1` for 100% offline face clustering (rename people), object tagging, and semantic search (`"beach"`, `"mountain"`) governed by RAM/CPU limits and automatic playback preemption. Consumes **0 MB AI RAM** when disabled.

---

## 6. Remote File Manager, Versioning & Expiring Shares

Open **Remote Files**:
- **Dual-Pane Explorer:** Compare two roots/folders side by side, drag files between panes (`Move` or `Copy`), upload large files via resumable chunked transfers, create folders, rename, and delete.
- **Inline Preview:** View PDFs, Markdown, source code, JSON, images, audio, and video inline without downloading.
- **Storage Analytics:** Inspect real OS physical drive capacity deduplicated across roots on the same physical disk plus BLAKE3 exact-content duplicate reports.
- **Version History (`.umh-versions`):** Inspect previous file revisions side-by-side and restore any version in one click.
- **Public Share Links (`/s/{token}`):** Generate expiring, optionally Argon2id password-locked, download-capped share URLs for any permitted file or folder with brute-force `429` protection and instant revocation (`410 GONE`).

---

## 7. Connecting Mobile, Tablet, Android TV, Desktop & CLI (One Constant Domain)

### Why Use One Domain Name Everywhere?
Instead of updating changing LAN IPs or ports every time you move between Home Wi-Fi, another Wi-Fi network, and 4G/5G mobile data, put **one ingress domain** in front of your **Primary Hub** and save it once inside each app.

Choose **one** of these remote-access methods on your Primary Hub PC:

1. **Tailscale MagicDNS HTTPS (Free, Private, Zero Router Port Forwarding — Recommended):**
   - Install **Tailscale** on your Primary Hub PC, phone, tablet, Android TV, and laptop (all signed into the same Tailscale account).
   - Open [Tailscale DNS Settings](https://login.tailscale.com/admin/dns), confirm **MagicDNS** is on, and click **Enable HTTPS** under **HTTPS Certificates**.
   - On your Primary Hub PC, open **Apps & Hub → Remote Access & Single-Domain Setup → Enable Tailscale HTTPS** (or run `tailscale serve --bg 8080` in an Administrator terminal).
   - Your constant domain `https://<pc-name>.<tailnet>.ts.net` (port `443`, no `:8080` needed) now routes directly to local `umh-host:8080` on every network while Tailscale is connected.
2. **WireGuard / Self-Hosted Reverse Proxy or E2EE `umh-relay` (Direct Domain / CGNAT):**
   - If you control a public IP/domain with ports `80`/`443` open, use the included [Caddyfile](../packaging/reverse-proxy/Caddyfile) (`docker-compose.cloudflare.yml --profile caddy`), or run `umh-relay` for zero-knowledge E2EE forwarding.
   - *(Optionally pair with the `apps/cf-discovery` Worker + `UMH_DISCOVERY_WORKER_URL` so devices resolve your short Hub code directly to your Tailscale/LAN/Relay endpoints.)*

> [!WARNING]
> **Do NOT proxy bulk video streams through public Cloudflare Tunnel (`cloudflared`) hostnames:** Streaming high-bitrate movies or TV series over public Cloudflare Tunnel URLs violates Cloudflare's non-HTML/video CDN Terms of Service. Keep video/media streaming traffic on **Tailscale HTTPS (`tailscale serve`)**, **Home Wi-Fi/LAN**, **WireGuard**, or self-hosted **`umh-relay` E2EE** — use Cloudflare Pages/Workers strictly for the static SPA UI and zero-knowledge discovery!

### Visual Setup & One-Step Quick-Connect (`QR` / `XXXX-XXXX` / `umh://connect`)
1. Open the Hub Web UI → **Apps & Hub** → **Remote Access & Single-Domain Setup**.
2. Click your detected **Tailscale** or **Home Wi-Fi** endpoint (or type `https://media.yourdomain.com`) and click **Save Canonical Domain**. UMH saves it across restarts and embeds it into every QR code.
3. Click **Show Quick-Connect QR & Code** (or **Pair Device** in the top header) to generate:
   - A real scannable **QR code**,
   - An **8-character single-use Quick-Connect code** (`XXXX-XXXX`, valid 5 minutes), and
   - A **`umh://connect?url=...&code=...` onboarding link**.
4. Open the **UMH app** on Phone, Tablet, Android TV, or Desktop:
   - **Phone / Tablet (`apps/mobile`):** Tap the top **Hub: ... Connect** bar or open **Profile → Hub Domain (`Edit` / `Sign In`)**.
   - **Android TV (`apps/tv`):** Press D-pad **Select** on **Server & Sign In** in the top header bar.
   - **Desktop (`apps/desktop`):** Open **Settings → Server Endpoint & Prober** or click **Sign In / Switch Hub**.
5. Choose **Quick Pair Code** and enter the 8-character code (or paste the `umh://connect?...` link), or sign in with **Password**. The app persists the domain locally in SQLite across all future launches.

*Compile-time custom build override (optional):*
```bash
flutter build apk --release --dart-define=UMH_DEFAULT_SERVER_URL=https://media.yourdomain.com
```

### Native Client Highlights
- **Desktop App (`apps/desktop`):** Windows/Linux/macOS app with custom titlebar, system tray minimize/restore, keyboard shortcuts (`Ctrl+1..5`, `Ctrl+B`, `F11`), `media_kit` hardware decoding, and Drift encrypted offline downloads.
- **Mobile & Tablet App (`apps/mobile`):** Responsive phone/tablet rail, swipe gestures (brightness/volume/seek/double-tap), PiP on Android/iOS, Camera Roll auto-backup, and Airplane-Mode offline playback with queued progress sync.
- **Android TV App (`apps/tv`):** 10-foot leanback D-pad UI, Spotlight hero banner, D-pad **Server & Sign In** header action, and hardware media key transport controls.
- **Developer & Folder Sync CLI (`umh-cli`):**
  ```bash
  # Check server connectivity
  umh-cli ping --url https://media.yourdomain.com

  # Bidirectional BLAKE3 chunk-delta folder sync (creates .conflict copies safely on conflicts)
  umh-cli sync --url https://media.yourdomain.com --token "<JWT>" --root "<ROOT_ID>" --dir ./MySyncFolder
  ```

---

## 8. Admin Console, Monitoring & Backups

Open **Admin Console**:
- **Users & Roles:** Create accounts, change roles, suspend access, or reset passwords (`SuperAdmin`).
- **Live Transcodes & Caches:** Inspect active FFmpeg sessions, kill stalled jobs, adjust max concurrent transcodes, or purge LRU caches.
- **Tamper-Evident Audit Chain:** Filter and export cryptographic BLAKE3 hash-chained audit events (`CSV`/`JSON`).
- **Encrypted Backups (`UMHENCB1`):** Create and verify Argon2id + ChaCha20-Poly1305 snapshots containing `umh.db`, `identity.seed`, and `config.json` from the Admin API/UI or CLI (`umh-host --backup-now` / `--restore`). See [DEPLOYMENT_OBSERVABILITY_BACKUPS.md](file:///g:/universalMediaHub/docs/DEPLOYMENT_OBSERVABILITY_BACKUPS.md).
