# Universal Media Hub (UMH) — Docker, GPU, NAS & Cloudflare Deployment Guide

This guide covers turnkey containerized production deployments of UMH across Docker / Podman Compose, Intel QSV & NVIDIA GPU hardware transcoding, Synology DSM, TrueNAS SCALE, Unraid, Caddy HTTPS, and Cloudflare Zero-Trust Tunnels.

---

## 1. Quickstart (Standard Non-Root Stack)

1. Copy the environment template and create persistent directories owned by the unprivileged `umh` UID/GID (`10001:10001`):

```bash
cp packaging/reverse-proxy/umh.env.example .env
mkdir -p data/host storage
sudo chown -R 10001:10001 data/host storage
```

2. Launch both `umh-host` (UID `10001`) and `umh-relay` (Distroless UID `65532`):

```bash
docker compose up -d
```

3. Verify readiness (`/health/readiness` returns `"ready":true`):

```bash
curl -s http://127.0.0.1:8080/health/readiness
```

On first boot without an existing admin account, inspect `data/host/setup_token.txt` (or `docker logs umh-host`) for your single-use setup bootstrap token.

---

## 2. Hardware GPU Transcoding (`docker-compose.gpu.yml`)

### Intel QSV / VA-API (`/dev/dri`)

Rootless containers (`USER 10001`) must belong to the host's `video` and `render` device groups to access `/dev/dri/renderD128`:

```bash
getent group video render
# Example output: video:x:44:  /  render:x:109:
```

Set `VIDEO_GID` and `RENDER_GID` in `.env` (defaults: `44` and `109`), then boot:

```bash
docker compose -f docker-compose.yml -f docker-compose.gpu.yml up -d
```

### NVIDIA NVENC (Container Toolkit)

Ensure `nvidia-container-toolkit` is configured on the Docker daemon, then start the dedicated GPU service profile:

```bash
docker compose -f docker-compose.yml -f docker-compose.gpu.yml --profile nvidia up -d umh-host-nvidia umh-relay
```

---

## 3. Remote HTTPS & Zero-Port Cloudflare Tunnel (`docker-compose.cloudflare.yml`)

### Option A: Cloudflare Tunnel (Zero Open Firewall Ports)

1. In Cloudflare Zero Trust → **Networks → Tunnels**, create a tunnel pointing public hostname `https://media.example.com` to `http://umh-host:8080`.
2. Export your tunnel token in `.env` (`CLOUDFLARE_TUNNEL_TOKEN=...`) and run:

```bash
docker compose -f docker-compose.yml -f docker-compose.cloudflare.yml --profile cloudflare up -d
```

*Tip: Enable WebSockets under your Cloudflare domain's Network tab so `/api/v1/ws` real-time sync operates continuously.*

### Option B: Self-Hosted Caddy v2 Automatic TLS (HTTP/2 + HTTP/3 QUIC)

Set `UMH_DOMAIN=media.example.com` in `.env` with ports `80` and `443` forwarded to your host:

```bash
docker compose -f docker-compose.yml -f docker-compose.cloudflare.yml --profile caddy up -d
```

---

## 4. NAS Platform Deployment Guides

### Synology DSM 7.2+ (Container Manager)

1. Open **File Station** and create `/docker/umh/data` and map your media shared folder (e.g., `/volume1/video`).
2. Assign read/write permission for `/docker/umh/data` to your target Synology user/group UID/GID (check via SSH `id <username>`), then set `UMH_UID` and `UMH_GID` in `.env` to match.
3. Open **Container Manager → Project → Create**, select the UMH `docker-compose.yml` + `docker-compose.gpu.yml` (on Intel Celeron/Xeon Synology models with `/dev/dri`).
4. Optional DSM Reverse Proxy: Control Panel → **Login Portal → Advanced → Reverse Proxy** → enable custom headers **WebSocket** (`Upgrade` + `Connection`) targeting `http://127.0.0.1:8080`.

### TrueNAS SCALE (Dragonfish / Electric Eel)

1. Create two ZFS datasets: `tank/apps/umh-data` (owner `10001:10001` or custom `UMH_UID`/`UMH_GID`) and `tank/media` (enable **SMB/NFS** or **ACL passthrough** cleanly).
2. Under **Apps → Discover Apps → Custom App (YAML / Dockge / Portainer)** paste `docker-compose.yml`, pointing:
   - `UMH_HOST_DATA_DIR=/mnt/tank/apps/umh-data`
   - `UMH_HOST_STORAGE_DIR=/mnt/tank/media`
3. Under **GPU Resources**, pass `/dev/dri` (`group_add` with TrueNAS `render` GID `107` or `109`) for QSV hardware transcoding.

### Unraid 6.12+ / 7.x

1. Install **Compose Manager** from Community Applications and create a new stack pointing at `docker-compose.yml` + `docker-compose.gpu.yml`.
2. Map `/mnt/user/appdata/umh` → `/data` and `/mnt/user/media` → `/storage`, setting `UMH_UID=99` and `UMH_GID=100` (`nobody:users`) for native Unraid array permissions.
3. For Intel QSV / QuickSync on Unraid, install the **Intel GPU TOP** plugin and pass `--device=/dev/dri` (or use `docker-compose.gpu.yml`).
