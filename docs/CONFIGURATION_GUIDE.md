# Universal Media Hub (`v1.0.0`) — Complete Configuration Guide

This reference documents every CLI flag, environment variable, default value, and deployment topology configuration supported by `umh-host`, `umh-relay`, `umh-cli`, Docker Compose, and the Kubernetes Helm chart.

---

## 1. `umh-host` CLI Flags

Run `umh-host --help` for built-in usage output.

| Flag | Environment Fallback | Default | Purpose |
| :--- | :--- | :--- | :--- |
| `-b`, `--bind <ADDR>` | `UMH_BIND_ADDR` / `BIND_ADDR` | `127.0.0.1:8080` | Socket address and port for HTTP/REST, WebSocket, HLS, and embedded Web SPA. Use `0.0.0.0:8080` for LAN/Docker access. |
| `-p`, `--port <PORT>` | `UMH_HTTP_PORT` (`0.0.0.0:<PORT>`) | `8080` | Shortcut binding `127.0.0.1:<PORT>`. |
| `-r`, `--role <ROLE>` | `UMH_ROLE` | `PrimaryHub` | Node operating mode: `PrimaryHub`, `StorageNode`, or `Hybrid`. |
| `--name <NAME>` | `UMH_NODE_NAME` | `<Role> (<short_id>)` | Friendly node display name advertised to federation peers. |
| `--endpoint <URL>` | `UMH_PUBLIC_URL` / `UMH_ADVERTISE_URL` | `http://127.0.0.1:<port>` | Public or LAN base URL advertised during federation pairing/invites. |
| `--pair-token <TOKEN>` | `UMH_FEDERATION_PAIR_TOKEN` | Unset | Static secret authorizing federation hub pairing for a `StorageNode`. |
| `--relay <URL>` | `UMH_RELAY_URL` | Unset | Control endpoint for automatic outbound encrypted tunnel dialer (`umh-relay://host:9090`). |
| `--relay-data <ADDR>` | `UMH_RELAY_DATA_ADDR` | `<relay_host>:9091` | Explicit override for the blind relay data plane port. |
| `--healthcheck` | — | `false` | Probes `GET /health/readiness` locally and exits `0` (`HTTP 200`) or `1`. Used in Docker/K8s probes. |
| `--migrate-check` | — | `false` | Runs `PRAGMA quick_check(10)`, blocks unsafe schema downgrades, captures an automatic `VACUUM INTO '<db>.pre-upgrade-v<N>.bak'` snapshot if pending migrations exist, prints JSON report, and exits `0`/`1`. |
| `--backup-now` | — | `false` | Creates a passphrase-encrypted `UMHENCB1` archive (`umh.db` via `VACUUM INTO`, `identity.seed`, `config.json`), verifies decryption + BLAKE3 hashes, and exits `0`. |
| `--backup-out <DIR>` | `UMH_BACKUP_DIR` | `<UMH_DATA_DIR>/backups` | Destination directory for `--backup-now`. |
| `--restore <FILE>` | — | Unset | Decrypts an `UMHENCB1` archive, validates inner BLAKE3 hashes + SQLite `PRAGMA quick_check`, and atomically restores into `UMH_DATA_DIR`. |
| `--backup-passphrase <PASS>` | `UMH_BACKUP_PASSPHRASE` | Unset | Mandatory AEAD passphrase for `--backup-now` and `--restore`. |

---

## 2. `umh-host` Environment Variables Reference

### A. Server, Networking & CORS
| Variable | Default | Description |
| :--- | :--- | :--- |
| `UMH_BIND_ADDR` / `BIND_ADDR` | `127.0.0.1:8080` | Bind IP and port. Set `0.0.0.0:8080` to accept connections across LAN or containers. |
| `UMH_HTTP_PORT` | Unset | If `UMH_BIND_ADDR` is unset, binds `0.0.0.0:<UMH_HTTP_PORT>`. |
| `UMH_ROLE` | `PrimaryHub` | Accepted values: `PrimaryHub` (`primary`, `hub`), `StorageNode` (`storage`, `node`), `Hybrid`. |
| `UMH_CORS_ORIGINS` | `localhost:5173,localhost:8080` | Comma-separated additional browser origins permitted by CORS middleware (e.g., `https://media.example.com`). |
| `UMH_PUBLIC_URL` / `UMH_ADVERTISE_URL` | Auto-derived from bind | Base URL advertised in federation invitations & pairing metadata. |
| `UMH_NODE_NAME` | `<Role> (<short_id>)` | Human-friendly federation display name. |

### B. Persistence, Database & Paths
| Variable | Default | Description |
| :--- | :--- | :--- |
| `UMH_DATA_DIR` | `data/host` | Directory holding `umh.db`, `umh.db-wal`, `identity.seed`, `remote_access.json`, `setup_token.txt` (when `UMH_DATA_DIR` is set), and `backups/`. |
| `UMH_ARTWORK_DIR` | `data/artwork` | Disk cache directory storing extracted poster/fanart and downloaded metadata artwork. |
| `UMH_SCRATCH_ROOT` | System temp / `.umh-scratch` | Root directory for ephemeral HLS segments, trickplay JPEG frames, and bounded segment cache. |
| `UMH_TRANSCODE_CACHE_MB` | `256` (capped `<= 512`) | Maximum disk size in MiB for the bounded LRU HLS transcode segment cache (`X-UMH-Segment-Cache`). |
| `UMH_AUTO_RESCAN_SECS` | `300` | Periodic interval in seconds to incrementally re-scan all enrolled storage roots (`0` disables background rescan). |
| `UMH_DATABASE_URL` / `DATABASE_URL` | `sqlite://<UMH_DATA_DIR>/umh.db` | Core config database URI (note: current `sqlx` driver compiles against SQLite; Kubernetes Postgres topology uses this variable for external DSN wiring). |

### C. Media Probing, FFmpeg Transcoding & Hardware Acceleration
| Variable | Default | Description |
| :--- | :--- | :--- |
| `UMH_FFMPEG_PATH` | `ffmpeg` | Custom path to FFmpeg binary (executed strictly via isolated child subprocesses). |
| `UMH_FFPROBE_PATH` | `ffprobe` | Custom path to FFprobe binary for stream analysis. |
| `UMH_PREFER_CPU_TRANSCODE` | `false` | Forces `libx264` software encoding even if Intel QSV, VA-API, NVENC, AMF, or VideoToolbox GPUs are detected. |
| `UMH_ENABLE_SERVER_UPSCALE` | `false` | Enables opt-in server-side scaling filters during full transcode when **Server HQ** is toggled in the player (`true`/`1`). |
| `UMH_SERVER_UPSCALE_MODE` | `lanczos` | Upscaling filter algorithm when `UMH_ENABLE_SERVER_UPSCALE=1` (`lanczos` or `libplacebo`). |

### D. Optional Metadata Enrichment & Privacy-First Local AI
| Variable | Default | Description |
| :--- | :--- | :--- |
| `UMH_TMDB_API_KEY` | Unset (Offline Mode) | Opt-in TMDb API v3 key for remote movie/series poster and metadata enrichment when local `.nfo`/sidecar artwork is absent. |
| `UMH_TMDB_BASE_URL` | `https://api.themoviedb.org/3` | Override API base URL for TMDb queries (useful for mirrors/testing). |
| `UMH_TMDB_IMAGE_BASE_URL` | `https://image.tmdb.org/t/p` | Override image CDN URL for TMDb posters/backdrops. |
| `UMH_ENABLE_LOCAL_AI` | `false` (`0 MB` AI RAM) | Enables offline local face clustering, object tagging, and semantic photo search (`1`/`true`/`yes`). |
| `UMH_AI_MODEL_DIR` | `data/models` | Directory containing local `.onnx` vision/embedding models (zero outbound AI telemetry). |
| `UMH_AI_MAX_MEMORY_MB` | Engine default (clamped `64`–`1536`) | Soft RAM ceiling enforced by `AiResourceGovernor`. |
| `UMH_AI_THREADS` | Clamped `1`–`50%` of CPU cores | Worker thread cap for background local AI indexing (yields automatically during active video playback). |

### E. Multi-Node Federation & Blind Relay
| Variable | Default | Description |
| :--- | :--- | :--- |
| `UMH_FEDERATION_PAIR_TOKEN` | Unset | Enrollment token authorizing Primary Hubs to pair with this `StorageNode`. |
| `UMH_FEDERATION_SYNC_SECS` | `30` | Poll interval in seconds on `PrimaryHub`/`Hybrid` nodes to refresh remote node catalogs and online status (`0` disables). |
| `UMH_RELAY_URL` | Unset | Control endpoint (e.g. `umh-relay://relay.example.com:9090`) to spawn the automatic encrypted outbound relay dialer. |
| `UMH_RELAY_DATA_ADDR` | `<relay_host>:9091` | Explicit host:port for relay data plane tunnel forwarding. |

### F. Automated Encrypted Backups (`UMHENCB1`)
| Variable | Default | Description |
| :--- | :--- | :--- |
| `UMH_BACKUP_ENABLED` | `false` | Enables background scheduled Argon2id + ChaCha20-Poly1305 encrypted backups (`1`/`true`/`yes`). |
| `UMH_BACKUP_PASSPHRASE` | Unset | Mandatory encryption passphrase. **Scheduled backups refuse to run unencrypted if unset.** |
| `UMH_BACKUP_PASSPHRASE_FILE` | Unset | Alternative file path containing the backup passphrase (recommended in Docker/K8s Secrets). |
| `UMH_BACKUP_INTERVAL_HOURS` | `24` | Backup frequency in hours. |
| `UMH_BACKUP_INTERVAL_SECS` | `86400` (`min 60`) | Explicit interval override in seconds (takes precedence over `UMH_BACKUP_INTERVAL_HOURS`). |
| `UMH_BACKUP_RETENTION_COUNT` | `7` (`min 1`) | Number of rolling `.umh-backup.enc` archives kept on disk; oldest verified snapshots are pruned after each new snapshot passes decryption check. |
| `UMH_BACKUP_DIR` | `<UMH_DATA_DIR>/backups` | Target directory storing `.umh-backup.enc` files. |

### G. Logging & OpenTelemetry (`OTLP/HTTP`)
| Variable | Default | Description |
| :--- | :--- | :--- |
| `RUST_LOG` | `info,umh=debug` | Standard `tracing_subscriber::EnvFilter` directive string (e.g., `info,umh_host=debug,umh_streaming=info`). |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | Unset (Disabled) | Enables non-blocking background OTLP/HTTP JSON trace span export (`POST <endpoint>/v1/traces`). Example: `http://otel-collector:4318`. |
| `OTEL_SERVICE_NAME` | `umh-host` | OpenTelemetry `service.name` resource attribute attached to exported spans. |
| `OTEL_EXPORTER_OTLP_HEADERS` | Unset | Comma-separated HTTP headers (`key=value,key2=value2`) sent with OTLP trace batches. |

---

## 3. Remote Access, Visual Onboarding & Client App Configuration

### A. Canonical Domain Persistence (`remote_access.json` vs `UMH_PUBLIC_URL`)
UMH resolves its advertised canonical Hub URL in strict precedence order:
1. **`UMH_PUBLIC_URL`** environment variable (if set and non-empty),
2. **`<UMH_DATA_DIR>/remote_access.json`** (`public_url` persisted atomically via **Apps & Hub → Remote Access & Single-Domain Setup** or `PUT /api/v1/admin/remote-access`),
3. Derived bind address (`http://127.0.0.1:<port>`).

This resolved canonical URL is embedded automatically inside generated Quick-Connect links (`umh://connect?url=...&code=...`), pairing QR payloads, and federation invites.

### B. Visual Onboarding & Remote Access API Endpoints
| Endpoint | Auth | Purpose |
| :--- | :--- | :--- |
| `GET /api/v1/storage/browse-host?path=...` | `RequireAdmin` | Lists host drives, quick media folders, and safe child subdirectories for the Web UI folder picker (`is_forbidden` marks OS-restricted system roots). |
| `GET /api/v1/system/remote-access` | `RequireAdmin` | Inspects `bind_addr`, local Wi-Fi IPv4 LAN URL, live Tailscale CLI state (`MagicDNS`, `CertDomains`, `tailscale serve`), and step-by-step setup hints. |
| `PUT /api/v1/admin/remote-access` | `RequireSuperAdmin` | Normalizes bare domains (defaults non-local hosts to `https://`), saves `<UMH_DATA_DIR>/remote_access.json`, updates federation advertise URL, and records an audit event. |
| `POST /api/v1/admin/remote-access/apply-tailscale` | `RequireSuperAdmin` | Executes `tailscale serve --bg <port>` on the host (returns exact Administrator CLI command if host elevation is required). |
| `POST /api/v1/pairing/quick-connect` | Authenticated (non-Guest) | Issues a 5-minute single-use `XXXX-XXXX` code and `umh://connect?url=...&code=...` onboarding URI for scannable QR / copy-paste linking. |
| `POST /api/v1/pairing/quick-connect/claim` | Public (rate-limited) | Redeems a single-use `XXXX-XXXX` code from Mobile, Tablet, Android TV, or Desktop, enrolling the device and returning a `TokenPair`. |

### C. Native Flutter App Configuration (`apps/mobile`, `apps/tv`, `apps/desktop`)
- **Runtime Persistence (`packages/client_core`):** Entering a domain in **Hub Domain & Sign In** (or Desktop **Settings**) normalizes bare hostnames (`media.yourdomain.com` → `https://media.yourdomain.com`; LAN/localhost/CGNAT IPs → `http://...`), persists the URL in local SQLite (`umh_server_url`), updates `ApiClient` live without clearing active tokens, and restores it before auth/media initialization on every launch.
- **Quick-Connect Deep-Link URI:** Clients accept `umh://connect?url=<ENCODED_HUB_URL>&code=<XXXX-XXXX>` directly inside the **Hub Domain & Sign In** dialog to configure both domain and authentication in one step.
- **Compile-Time Default Override:** Pass `--dart-define=UMH_DEFAULT_SERVER_URL=<URL>` and optional Cloudflare manifest URL `--dart-define=UMH_DISCOVERY_CONFIG_URL=https://<project>.pages.dev/umh-config.json` when building custom APKs/desktop binaries (`.github/workflows/build_all.yml` injects `vars.UMH_DEFAULT_SERVER_URL` automatically and defaults `UMH_DISCOVERY_CONFIG_URL` to `https://umh-<owner>.pages.dev/umh-config.json`):
  ```bash
  flutter build apk --release \
    --dart-define=UMH_DEFAULT_SERVER_URL=https://api.yourdomain.com \
    --dart-define=UMH_DISCOVERY_CONFIG_URL=https://umh-<owner>.pages.dev/umh-config.json
  ```

### E. GitHub Actions → Cloudflare Free-Tier Deployment & Discovery Worker (`.github/workflows/deploy_cloudflare.yml`)
Deploy the UMH Web SPA automatically from GitHub to **Cloudflare Pages Free Tier** (`unlimited bandwidth` / free SSL) paired with **Tailscale HTTPS (`tailscale serve --bg 8080`)**, LAN Wi-Fi, or self-hosted **`umh-relay` E2EE** for bulk media bytes (plus optional **Cloudflare Workers + KV** zero-knowledge discovery in `apps/cf-discovery` and **Cloudflare R2 Free 10 GB** thumbnails/backups):

> [!WARNING]
> **Cloudflare Terms of Service & Bulk Video Streaming Warning:**
> **NEVER** proxy heavy bulk video files or high-bitrate media streaming bytes through public **Cloudflare Tunnel (`cloudflared`)** hostnames (doing so violates Cloudflare's non-HTML/video CDN policy and risks account suspension). Use Cloudflare Free Tier **strictly** for the static Web SPA (`Cloudflare Pages`), lightweight zero-knowledge Hub code resolution (`apps/cf-discovery` Workers + KV), and bounded thumbnails/encrypted DB backups (`Cloudflare R2 <= 10 GB`). Keep all bulk video/audio streaming bytes on **Tailscale HTTPS (`tailscale serve`)**, **Home Wi-Fi/LAN**, **WireGuard**, or self-hosted **`umh-relay` E2EE**.

1. Add GitHub Repository Secrets: `CLOUDFLARE_API_TOKEN` (**Account → Cloudflare Pages → Edit**, plus **Workers KV Storage → Edit** & **Workers Scripts → Edit** if deploying `apps/cf-discovery`) and `CLOUDFLARE_ACCOUNT_ID`.
2. Add GitHub Repository Variables:
   - `UMH_DEFAULT_SERVER_URL` (e.g., `https://<node>.<tailnet>.ts.net`)
   - Optional: `CLOUDFLARE_PAGES_PROJECT` (default: `umh-<github_owner>`), `UMH_DISCOVERY_CONFIG_URL`, and `CLOUDFLARE_DISCOVERY_KV_ID` (enables automatic deployment of `apps/cf-discovery`).
3. **Zero-Knowledge Discovery Worker (`UMH_DISCOVERY_WORKER_URL`):** Set `UMH_DISCOVERY_WORKER_URL=https://umh-discovery.<subdomain>.workers.dev` (plus optional `UMH_DISCOVERY_CODE=XXXX-XXXX` and `UMH_DISCOVERY_HEARTBEAT_SECS=3600`) on `umh-host` so the host periodically publishes its signed Ed25519 public key + Tailscale/LAN/Relay endpoints. Web clients resolve short Hub codes via the Worker (`GET /resolve/:code`) before falling back to `/umh-config.json`.
4. **Explicit Origin CORS Allowlist (No Wildcards):** On your home Hub backend, wildcard `*.pages.dev` origins are blocked. Explicitly add your exact Pages domain (e.g. `https://umh-dayatin.pages.dev`) via `UMH_ALLOWED_WEB_ORIGINS` or `<UMH_DATA_DIR>/remote_access.json` (**Apps & Hub → Remote Access & Single-Domain Setup**).

### D. Windows & Tailscale Host Checklist
- Run [setup-windows.ps1](../packaging/services/windows/setup-windows.ps1) (add `-WaitForTailscale` on first setup to open `https://login.tailscale.com/admin/dns` and wait until HTTPS Certificates are enabled, and optionally `-CloudflarePagesUrl https://umh-<owner>.pages.dev`):
  1. Sets user-level `UMH_BIND_ADDR=0.0.0.0:8080` and registers automatic sign-in startup in `HKCU:\Software\Microsoft\Windows\CurrentVersion\Run\UniversalMediaHub` (no Administrator prompt needed),
  2. When run as **Administrator**, also sets machine-wide `UMH_BIND_ADDR`, opens Windows Firewall inbound TCP port `8080`, and with `-InstallService` installs a Windows Service via [install_service.ps1](../packaging/services/windows/install_service.ps1),
  3. Enables `tailscale serve --bg 8080` automatically when **HTTPS Certificates** are active (and `umh-host` re-applies it automatically on boot unless `UMH_AUTO_TAILSCALE=0`).
- Disable automatic host sleep in **Windows Settings → System → Power & battery** when streaming remotely while away.

---

## 4. `umh-relay` & `umh-cli` Configuration

### `umh-relay` (Zero-Knowledge Blind Relay Daemon)
Both `RELAY_*` and `UMH_RELAY_*` variable prefixes are accepted:
| Variable | Default | Description |
| :--- | :--- | :--- |
| `RELAY_BIND_ADDR` | `0.0.0.0` | Listen interface IP for blind forwarding sockets. |
| `RELAY_CONTROL_PORT` | `9090` | TCP port accepting authenticated host tunnel registrations & control channels. |
| `RELAY_DATA_PORT` | `9091` | TCP port forwarding opaque AEAD-encrypted client streams (`256 KB` bounded dual ring buffers). |
| `RELAY_MAX_STREAMS` | `100` | Maximum concurrent blind relay circuits permitted. |
| `RELAY_BUFFER_SIZE_KB` | `256` | Per-direction ring buffer size in KiB (`512 KiB` total per active stream). |
| `LOG_FORMAT` | `plain` | Set `json` for structured JSON log emission on stdout. |
| `--healthcheck` (flag) | — | Verifies `127.0.0.1:<RELAY_CONTROL_PORT>` TCP reachability and exits `0`/`1`. |

### `umh-cli` (Developer & Sync CLI)
| Variable / Flag | Default | Description |
| :--- | :--- | :--- |
| `UMH_URL` / `--url` | `http://127.0.0.1:8080` | Target Hub base HTTP URL (or relay-tunneled URL). |
| `UMH_API_TOKEN` / `--token` | Unset | Bearer JWT token for `sync` and authenticated commands. |
| `COMPUTERNAME` / `HOSTNAME` | `umh-cli` | Local device identifier reported during `sync` manifests. |

---

## 5. Production Hosting Recipes & Templates

- **Environment Template:** Copy [umh.env.example](file:///g:/universalMediaHub/packaging/reverse-proxy/umh.env.example) to `.env` and lock down file permissions (`chmod 600 .env`).
- **Docker Compose Profiles:**
  - Base hardened stack (non-root UID `10001` / `65532`, `read_only` rootfs, healthchecks): [docker-compose.yml](file:///g:/universalMediaHub/docker-compose.yml)
  - Intel QSV `/dev/dri` & NVIDIA NVENC GPU transcoding: [docker-compose.gpu.yml](file:///g:/universalMediaHub/docker-compose.gpu.yml)
  - Cloudflare Zero-Trust Tunnel + Caddy HTTPS: [docker-compose.cloudflare.yml](file:///g:/universalMediaHub/docker-compose.cloudflare.yml)
  - Prometheus + 12 Alerts + 4 Grafana Dashboards: [docker-compose.observability.yml](file:///g:/universalMediaHub/docker-compose.observability.yml)
  - Step-by-step Docker & NAS (Synology / TrueNAS / Unraid) setup: [DEPLOYMENT_DOCKER_NAS_CLOUDFLARE.md](file:///g:/universalMediaHub/docs/DEPLOYMENT_DOCKER_NAS_CLOUDFLARE.md)
- **Kubernetes Helm v2 Chart:**
  - Strict `values.schema.json` enforces single-writer safety (`replicas: 1`) for `sqlite` & `litestream` S3 WAL replication and unlocks horizontal `Deployment` + `HPA` + `PDB` under `postgres` mode: [deploy/helm/umh/values.yaml](file:///g:/universalMediaHub/deploy/helm/umh/values.yaml) & [DEPLOYMENT_KUBERNETES_HA.md](file:///g:/universalMediaHub/docs/DEPLOYMENT_KUBERNETES_HA.md).
- **Reverse Proxies & OS Services:**
  - Turnkey configs for Caddy, Nginx, Traefik: [packaging/reverse-proxy/](file:///g:/universalMediaHub/packaging/reverse-proxy/Caddyfile)
  - Windows One-Click Automated Setup (`setup-windows.ps1`), Windows Service (`install_service.ps1`), Linux `systemd` (`umh-host.service`, `umh-relay.service`), and macOS `launchd` plists: [packaging/services/](file:///g:/universalMediaHub/packaging/services/windows/setup-windows.ps1)
- **Telemetry & Backups Runbook:** [DEPLOYMENT_OBSERVABILITY_BACKUPS.md](file:///g:/universalMediaHub/docs/DEPLOYMENT_OBSERVABILITY_BACKUPS.md)
