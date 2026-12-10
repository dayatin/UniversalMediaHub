# Universal Media Hub (`v1.0.0`) — Comprehensive User Guide

Universal Media Hub (UMH) is a self-hosted personal media streaming platform, encrypted remote file manager, photo gallery, and federated storage ecosystem. You run your own Hub (`umh-host`) directly on Windows, macOS, Linux, Docker, NAS devices, or Kubernetes, and connect securely from any web browser, Desktop app, Mobile app, Smart TV, or CLI client.

---

## 1. First-Run Setup, Login & Credentials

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
2. Fill in:
   - **Name:** Friendly label (e.g., `Movies`, `Family Photos`, `NAS Vault`).
   - **Host Path:** Canonical local or mounted filesystem path (e.g., `D:\video`, `/mnt/nas/media`, `/storage`).
   - **Storage Class:** `FastNvme`, `LocalDisk`, `RemovableUsb`, `NetworkShare`, `OpticalMedia`, or `EphemeralScratch`.
   - **Access Mode:** `ReadWrite` or `ReadOnly`.
   - **Quota (Optional):** Soft/hard byte budget for uploads and versioning.
3. Click **Enroll Root**. UMH validates host containment rules, persists the root into SQLite, and starts scanning automatically.

### Onboarding Multiple Distributed Devices (`Federation & Relay`)
To combine storage from laptops, desktops, home NAS boxes, and remote VPS servers under one unified library:
1. Run UMH on the secondary device as a `StorageNode`:
   ```bash
   umh-host --role StorageNode --name "LaptopDrive" \
     --endpoint "http://<LAPTOP-IP>:8080" \
     --pair-token "my-cluster-secret" \
     --bind 0.0.0.0:8080
   ```
2. On your **Primary Hub** (`Storage Studio → Federation`), click **Pair Remote Node** and paste the node's endpoint and pair token (mutual Ed25519 key verification).
3. Remote folders and media immediately appear with remote badges inside **Media Library** and **Remote Files**, streaming via zero-copy HTTP `206` byte-range proxy with automatic offline detection.
4. For laptops/hosts behind CGNAT/firewalls with no open router ports, deploy `umh-relay` on a public server and launch `umh-host --relay umh-relay://<VPS-IP>:9090` to establish an automatic X25519 + ChaCha20-Poly1305 encrypted outbound tunnel.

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

## 7. Native Desktop, Mobile, Android TV & CLI Clients

- **Single Persistent Domain (No IP/Port Edits Across Networks):**
  - Enter your constant domain once (e.g. `https://media.yourdomain.com` via Cloudflare Tunnel/Reverse Proxy, or your Tailscale MagicDNS HTTPS URL `https://your-pc.tailnet.ts.net`). All native apps save it locally in SQLite so switching between Home Wi-Fi, remote Wi-Fi, and 4G/5G works automatically without re-entering IP addresses or ports:
    - **Mobile / Tablet (`apps/mobile`):** Tap the top **Hub: ... Connect** bar or open **Profile → Hub Server Domain**, enter your domain, tap **Save & Test Domain** or **Save Domain & Sign In**.
    - **Android TV (`apps/tv`):** Press D-pad **Select** on the **Server & Sign In** button in the top header bar.
    - **Desktop (`apps/desktop`):** Open **Settings → Server Endpoint & Prober**, enter your domain, and click **Save Domain** (or **Sign In / Switch Hub**).
  - *Compile-time default override:* Bake your domain directly into custom builds with:
    `flutter build apk --release --dart-define=UMH_DEFAULT_SERVER_URL=https://media.yourdomain.com`
- **Device Pairing (`Pair Device`):** Generate a 6-character pairing code / QR payload from the Web UI and connect from:
  - **Desktop App (`apps/desktop`):** Windows/Linux/macOS app with custom titlebar, system tray minimize/restore, keyboard shortcuts (`Ctrl+1..5`, `Ctrl+B`, `F11`), `media_kit` hardware decoding, and Drift encrypted offline downloads.
  - **Mobile App (`apps/mobile`):** Swipe gestures (brightness/volume/seek/double-tap), PiP on Android/iOS, camera-roll photo auto-backup toggle, and Airplane-Mode offline playback with queued progress sync.
  - **Android TV App (`apps/tv`):** 10-foot leanback D-pad UI, Spotlight hero banner, and hardware media key transport controls.
- **Developer & Folder Sync CLI (`umh-cli`):**
  ```bash
  # Check server connectivity
  umh-cli ping --url http://127.0.0.1:8080

  # Bidirectional BLAKE3 chunk-delta folder sync (creates .conflict copies safely on conflicts)
  umh-cli sync --url http://127.0.0.1:8080 --token "<JWT>" --root "<ROOT_ID>" --dir ./MySyncFolder
  ```

---

## 8. Admin Console, Monitoring & Backups

Open **Admin Console**:
- **Users & Roles:** Create accounts, change roles, suspend access, or reset passwords (`SuperAdmin`).
- **Live Transcodes & Caches:** Inspect active FFmpeg sessions, kill stalled jobs, adjust max concurrent transcodes, or purge LRU caches.
- **Tamper-Evident Audit Chain:** Filter and export cryptographic BLAKE3 hash-chained audit events (`CSV`/`JSON`).
- **Encrypted Backups (`UMHENCB1`):** Create and verify Argon2id + ChaCha20-Poly1305 snapshots containing `umh.db`, `identity.seed`, and `config.json` from the Admin API/UI or CLI (`umh-host --backup-now` / `--restore`). See [DEPLOYMENT_OBSERVABILITY_BACKUPS.md](file:///g:/universalMediaHub/docs/DEPLOYMENT_OBSERVABILITY_BACKUPS.md).
