# Universal Media Hub (UMH v2.0) — Quick Onboarding Guide

## Option A: Zero-Backend Standalone Device Node (`umh-node`)
Run `umh-node` on any Windows, Linux, or macOS computer to share local folders, USB drives, or OpenDAL cloud/NAS roots without setting up a central server:

```powershell
# Build or download standalone umh-node binary
cargo run --release --bin umh-node
```
1. On first boot, `umh-node` generates a persistent Ed25519/X25519 device identity (`UMH-DEV-...`) and local SQLite WAL metadata store.
2. Open the local Web UI (`http://127.0.0.1:8080`) or connect from Mobile/Desktop/TV using the displayed QR code or short pairing code.
3. Verify the host's cryptographic fingerprint (`UMH-DEV-...`) on first connection.

## Option B: Full Self-Hosted Hub + Tailscale HTTPS + Cloudflare Pages PWA (Free Tier)
1. **Windows Automated Setup:**
   ```powershell
   .\packaging\services\windows\setup-windows.ps1 -WaitForTailscale -CloudflarePagesUrl https://umh-<your-handle>.pages.dev
   ```
   This configures `tailscale serve --bg 8080` for a permanent `https://<node>.<tailnet>.ts.net` HTTPS domain at \$0 and registers auto-start.
2. **Linux / NAS Docker (`PUID`/`PGID` + Hardware Transcode):**
   ```bash
   docker compose -f docker-compose.nas.yml up -d
   ```
3. **Cloudflare Pages + Optional Discovery Worker (`apps/cf-discovery`):**
   - Push to `main`/`master` with `CLOUDFLARE_API_TOKEN` & `CLOUDFLARE_ACCOUNT_ID` secrets set in GitHub Actions to auto-deploy `apps/web` to Cloudflare Pages.
   - Optionally deploy `apps/cf-discovery` (`wrangler deploy`) with KV/D1 for short-code discovery and WebRTC signaling within Free-Tier quotas (see [apps/cf-discovery/QUOTAS_AND_DEGRADATION.md](apps/cf-discovery/QUOTAS_AND_DEGRADATION.md)).

## Option C: Connecting Mobile, Desktop & Android TV Clients
1. Download the standalone artifact for your platform from GitHub Releases (Windows `.zip`, Linux `.tar.gz`, macOS `.tar.gz`, Android Mobile `.apk`, Android TV `.apk`, or unsigned iOS `.tar.gz`).
2. Launch the app—it auto-discovers your configured hub endpoint via `/umh-config.json` or lets you scan a QR code / enter your Tailscale or LAN URL.
3. Confirm the `UMH-DEV-...` fingerprint and sign in.
