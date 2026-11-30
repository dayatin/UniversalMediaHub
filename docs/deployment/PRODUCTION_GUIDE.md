# Universal Media Hub (UMH) — Production Deployment & Operational Hardening Guide
**Document ID:** `UMH-GUIDE-PROD-OPS-001`  
**Governed By:** `ADR-001`, `ADR-003`, `ADR-005`, `NFR-SEC-001`, `NFR-PERF-001`, `NFR-REL-002`, `UMH-PROD-OPS-BASELINE-V1.0`  
**Classification:** Technical / Production Operations

---

## 1. Architectural Overview & Deployment Topologies

Universal Media Hub (UMH) is architected for zero-cloud reliance, high resilience, and unprivileged execution. The software distribution consists of two primary compiled binaries:

1. **`umh-host`**: Primary server daemon hosting the REST API, real-time WebSocket hub, storage studio, transcoding engine, local AI vectors, and the embedded pre-compressed SvelteKit 2 SPA.
2. **`umh-relay`**: Standalone Layer 4 blind forwarding relay daemon providing zero-knowledge reverse tunneling for symmetric CGNAT environments.

```
                              +---------------------------+
                              | Client Applications       |
                              | (Web, Desktop, TV, Mobile)|
                              +-------------+-------------+
                                            |
                         HTTPS (Port 443)   |  WSS (/api/v1/ws)
                                            v
               +---------------------------------------------------------+
               | TLS Reverse Proxy (Caddy / Nginx / Traefik)             |
               +----------------------------+----------------------------+
                                            |
                              HTTP (Port 8080) /metrics
                                            v
               +---------------------------------------------------------+
               | UMH Host Daemon (`umh-host`)                            |
               | - Axum REST API & WebSocket Hub                         |
               | - Embedded Web SPA (`rust-embed`)                       |
               | - SQLite Dual-Pool DB (WAL Mode)                        |
               | - FFmpeg Subprocess Media Engine                        |
               | - Storage Governance & Bit-Rot Scrubber                 |
               +----------------------------+----------------------------+
                                            |
                         Outbound Reverse   |  Encrypted Tickets
                         Control Channel    v
               +---------------------------------------------------------+
               | UMH Blind Relay Cluster Pool (`umh-relay`)              |
               | - Zero-Knowledge Forwarding (Bounded 512 KB)            |
               | - Multi-Node Failover & Circuit Breakers                |
               +---------------------------------------------------------+
```

---

## 2. System Hardware Requirements & Resource Budgets

| Resource | Minimum Baseline | Production Recommended | Governing NFR |
| :--- | :--- | :--- | :--- |
| **CPU Architecture** | x86_64 or aarch64 (2 Cores) | x86_64 or aarch64 (4+ Cores) | `NFR-PERF-001` |
| **Host Process RSS** | <= 500 MB | <= 1.5 GB Ceiling | `NFR-RES-001` |
| **Database Pool** | 10 Connections Max | Dual-Pool (5 Read, 1 Write WAL) | `ADR-002` |
| **Transcode Scratch Disk**| 10 GB Free Storage | 50 GB NVMe SSD (4 GB Quota Ceiling)| `NFR-RES-004` |
| **Relay Forwarding Buffer**| 256 KB Per Direction | 512 KB Total Bound Per Stream | `NFR-RES-001` |

---

## 3. Production TLS Reverse Proxy Configurations

Production deployments MUST run behind a hardened reverse proxy with TLS termination. Configurations are provided in [`packaging/reverse-proxy/`](file:///g:/universalMediaHub/packaging/reverse-proxy/):

### Option A: Caddy v2 (Automated TLS & HTTP/3)
Config path: [`packaging/reverse-proxy/Caddyfile`](file:///g:/universalMediaHub/packaging/reverse-proxy/Caddyfile)
- Automatic Let's Encrypt / ZeroSSL TLS certificate issuance and renewal.
- Disables proxy buffering on `/api/v1/streaming/*` (`flush_interval -1`) for real-time video delivery.
- Persistent WebSocket upgrades on `/api/v1/ws`.

```bash
# Run Caddy with production configuration
caddy run --config packaging/reverse-proxy/Caddyfile
```

### Option B: Nginx (High Concurrency & Fine Control)
Config path: [`packaging/reverse-proxy/nginx.conf`](file:///g:/universalMediaHub/packaging/reverse-proxy/nginx.conf)
- HTTP/2 with modern TLS 1.2/1.3 cipher suites.
- Dedicated `upstream umh_upstream` with keepalive connections.
- Strict proxy buffer bypass on streaming endpoints (`proxy_buffering off;`).

```bash
# Test and reload Nginx
sudo nginx -t -c /path/to/packaging/reverse-proxy/nginx.conf
sudo systemctl reload nginx
```

### Option C: Traefik v3 (Cloud-Native & Container Orchestration)
Config paths: [`packaging/reverse-proxy/traefik.yml`](file:///g:/universalMediaHub/packaging/reverse-proxy/traefik.yml), [`packaging/reverse-proxy/traefik-dynamic.yml`](file:///g:/universalMediaHub/packaging/reverse-proxy/traefik-dynamic.yml)
- Automatic entrypoint redirection from HTTP (:80) to HTTPS (:443).
- Dynamic file provider with real-time reload.

---

## 4. Observability, Prometheus Metrics & Health Probes

### Prometheus Metrics Endpoint
Scrape telemetry at `GET /metrics` or `GET /api/v1/metrics`. Conforms strictly to RFC 0001 (text/plain; version=0.0.4).

Key exported metrics:
- `umh_build_info{version="...", node_role="...", node_id="..."} 1`: Process metadata.
- `umh_process_uptime_seconds`: Process uptime.
- `umh_database_connected`: SQLite dual-pool connection status (1 or 0).
- `umh_system_health`: Composite system health (1.0 = Healthy, 0.5 = Degraded, 0.0 = Critical).
- `umh_subsystem_health{component="cpu|memory|database|scratch"}`: Component-level health.
- `umh_active_streaming_sessions` & `umh_active_transcode_sessions`: Concurrency telemetry.
- `umh_scratch_disk_used_bytes` & `umh_scratch_disk_quota_bytes`: Scratch disk budget.
- `umh_cluster_nodes_total` & `umh_cluster_nodes_healthy`: Mesh federation state.
- `umh_storage_governance_total_bytes` & `umh_storage_governance_dedup_ratio`: Storage governance telemetry.

### Kubernetes & Container Health Probes

| Probe Endpoint | HTTP Method | Expected Return | Purpose |
| :--- | :--- | :--- | :--- |
| `/health/liveness` | `GET` | `200 OK` | Process liveness. Container restarted if non-responsive. |
| `/health/readiness` | `GET` | `200 OK` or `503 Unavailable` | Traffic ingress gating. 503 when DB disconnected or critical resource starvation. |
| `/health` | `GET` | `200 OK` | Backward-compatible status probe. |

---

## 5. High-Availability Relay Clustering & Failover Routing

In multi-region or enterprise environments, multiple blind relay nodes can be organized into a `RelayClusterPool`.

### Operational Characteristics:
- **Zero Knowledge (`NFR-SEC-002`):** Relay nodes never possess media decryption keys or identity private keys; they forward raw byte streams.
- **Latency-Weighted Routing:** Traffic is dispatched to the candidate with the lowest round-trip latency, factoring priority weight and capacity.
- **Circuit Breakers:** If a relay node fails 3 consecutive health probes, its state degrades to `Offline`. The pool automatically routes sessions to the next best candidate (`select_failover_relay`).

---

## 6. Backup Maintenance & Disaster Recovery Runbook

Immutable backup bundles (`.umh-bundle`, magic `b"UMHBACK1"`) protect host metadata, database states, and cryptographic identity keypairs.

### Automated Maintenance Scripts:
- **Windows Scheduled Task:** [`scripts/backup_maintenance.ps1`](file:///g:/universalMediaHub/scripts/backup_maintenance.ps1)
- **Linux/macOS Cron or Systemd Timer:** [`scripts/backup_maintenance.sh`](file:///g:/universalMediaHub/scripts/backup_maintenance.sh)

### 3-2-1 Retention Schedule:
- **Daily:** Retain last 7 snapshots.
- **Weekly:** Retain last 4 snapshots.
- **Monthly:** Retain last 12 snapshots.

For disaster recovery procedures, consult the authoritative runbook:  
[`docs/runbooks/DISASTER_RECOVERY.md`](file:///g:/universalMediaHub/docs/runbooks/DISASTER_RECOVERY.md).

---

## 7. Security Hardening Checklist

- [x] **Unprivileged User Execution:** Running under non-root UID 10001 (`umh`) and UID 10002 (`umh-relay`).
- [x] **Subprocess Copyleft Isolation:** FFmpeg executed via anonymous OS pipes; no GPL/LGPL static or dynamic linking (`AMB-05`, `ADR-007`).
- [x] **Production HTTP Headers:** Enforced `Strict-Transport-Security`, `X-Content-Type-Options: nosniff`, `X-Frame-Options: SAMEORIGIN`, and `Referrer-Policy: strict-origin-when-cross-origin`.
- [x] **Zero-PII Logging:** Passwords, private keys, and session secrets redacted via `umh_core::logging::sanitize_token`.
- [x] **Path Traversal Protection:** All storage root and VFS operations bounded to registered roots with path normalization.
- [x] **Bounded Memory Buffers:** Relay buffers capped at 256 KB per direction (512 KB total bound per stream).
