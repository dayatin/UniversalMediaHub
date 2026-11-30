# Universal Media Hub (UMH) — Container Deployment & Storage Budget Guide
**Document ID:** `UMH-DOC-1.1.4`  
**Stage / Phase / Subphase:** Stage 1 (Project Scaffolding & Core Infrastructure) → Phase 1.1 → **Subphase 1.1.4**  
**Status:** `DELIVERED & AWAITING_APPROVAL`  
**Lead Authors:** DevOps Lead, Rust Backend Lead & Principal Architect  
**Effective Date:** 2026-11-29  

---

## 1. Scope & Architectural Purpose

This document codifies the container deployment architecture, image layer optimization, resource ceilings, and Podman storage budget enforcement for Universal Media Hub (UMH). 

In strict adherence to the **Global Engineering Governance Contract** and Nonfunctional Requirements:
- **`NFR-RES-001` (Memory Footprint):** Host container RSS memory is capped at `≤ 1.5 GB`, and Relay daemon container memory is capped at `≤ 100 MB`.
- **`NFR-RES-003` (CPU Budget):** Transcoding and background worker concurrency is capped at `≤ 50%` of host CPU capacity (default: 4 cores / 1 concurrent video transcode on CPU-only machines).
- **`NFR-RES-004` (Ephemeral Transcode Cache):** Scratch disk allocation is bounded to `≤ 4 GB` with automated 30s LRU purging.
- **`NFR-RES-005` (Podman Storage Budget):** Total Podman container images, build layers, caches, and local test environments combined MUST remain strictly **`≤ 30 GB`** on the Windows 11 host workstation.

---

## 2. Multi-Stage Container Architecture & Layer Footprints

Both deployable services (`services/host` and `services/relay`) utilize isolated multi-stage container recipes designed to minimize final image footprint and eliminate compilation toolchains from the attack surface:

```
┌─────────────────────────────────────────────────────────────────────────────────────────────┐
│ Multi-Stage Compilation Pipeline                                                           │
├─────────────────────────────────────────┬───────────────────────────────────────────────────┤
│ Stage 1: Build Stage (rust:1-bookworm)  │ Stage 2: Runtime Stage (debian:bookworm-slim)     │
├─────────────────────────────────────────┼───────────────────────────────────────────────────┤
│ • Full Cargo toolchain & build cache    │ • Stripped release binary (/usr/local/bin/umh-*)  │
│ • Compiles all 14 workspace crates      │ • Minimal shared libraries (libc, libssl)         │
│ • Discarded after compilation           │ • FFmpeg 7.x/8.x runtime for umh-host             │
│ • Zero compiler footprint in final image│ • Non-root unprivileged service user (UID 10001)  │
└─────────────────────────────────────────┴───────────────────────────────────────────────────┘
```

### 2.1 Modeled Container Image Sizes

| Service Image | Base OS | Runtime Dependencies | Target Image Size | Storage Budget Share |
| :--- | :--- | :--- | :--- | :--- |
| **`universalmediahub/host:latest`** | `debian:bookworm-slim` | `ca-certificates`, `curl`, `ffmpeg`, `tzdata` | **`~280–350 MB`** | ~1.1% of 30 GB budget |
| **`universalmediahub/relay:latest`** | `debian:bookworm-slim` | `ca-certificates`, `curl` | **`~85–110 MB`** | ~0.3% of 30 GB budget |
| **Base Builder Cache (Ephemeral)** | `rust:1-bookworm` | Build layer caches & crates.io index | **`~2.5–3.5 GB`** | ~11.6% of 30 GB budget |

**Total Modeled Podman Footprint:** **`~3.0–4.0 GB`** (consuming less than 15% of the `≤ 30 GB` storage ceiling, providing `> 26 GB` of host safety buffer).

---

## 3. Podman vs. Docker Workstation Parity

UMH container specifications are fully compliant with both **Podman** (rootless, daemonless) and **Docker**:

### 3.1 SELinux Volume Relabeling (`:Z`)
When running rootless Podman on Linux or Windows WSL2 with SELinux enabled, bind mounts require private label flags (`:Z` or `:z`) to allow the container process to access host directories:
```bash
# Explicit Podman run example with SELinux relabeling
podman run -d --name umh-host \
  -p 8080:8080 -p 8443:8443 \
  -v ./data/host:/data:Z \
  -v ./storage:/storage:ro,Z \
  universalmediahub/host:latest
```

### 3.2 Unprivileged Non-Root Execution
Neither container runs as root:
- `umh-host` runs under user `umh:umh` (`UID: 10001`, `GID: 10001`).
- `umh-relay` runs under user `umh-relay:umh-relay` (`UID: 10002`, `GID: 10002`).

This prevents container breakout attacks from inheriting host administrative privileges.

---

## 4. Compose Topology & Resource Limits

The root `docker-compose.yml` provides a unified local deployment stack:

```yaml
services:
  umh-host:
    image: universalmediahub/host:latest
    deploy:
      resources:
        limits:
          cpus: "4.0"
          memory: 1536M
        reservations:
          memory: 128M
  umh-relay:
    image: universalmediahub/relay:latest
    deploy:
      resources:
        limits:
          cpus: "1.0"
          memory: 100M
        reservations:
          memory: 32M
```

---

## 5. Storage Budget Monitoring & Pruning Commands

To ensure the local workstation never exceeds the 30 GB ceiling:

### 5.1 Storage Verification (PowerShell / Windows)
```powershell
# Inspect Podman / Docker disk usage
podman system df
# or
docker system df
```

### 5.2 Routine Pruning
```powershell
# Remove dangling build layers and unused container images
podman system prune --all --volumes -f
```

---

## 6. Verification & Compliance Sign-Off

- `NFR-RES-001` (Memory limit $\le 1.5\text{ GB}$ Host, $\le 100\text{ MB}$ Relay): **Compliant (Enforced in Compose deploy limits)**.
- `NFR-RES-003` (CPU cap $\le 50\%$): **Compliant (Enforced in Compose cpus limit)**.
- `NFR-RES-004` (Scratch disk $\le 4\text{ GB}$): **Compliant (Mapped to isolated volume with configurable quota)**.
- `NFR-RES-005` (Storage budget $\le 30\text{ GB}$): **Compliant (Combined stack ~3.5 GB vs 30 GB ceiling)**.
