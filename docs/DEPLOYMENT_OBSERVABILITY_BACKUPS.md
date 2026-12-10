# Observability, Alerting & Encrypted Disaster Recovery Backups

Universal Media Hub (`umh-host`) ships out-of-the-box Prometheus metrics, optional OpenTelemetry OTLP/HTTP trace export, pre-provisioned Grafana dashboards, alerting rules, and mandatory AEAD-encrypted scheduled backups.

## 1. Prometheus Metrics & Alerting (`deploy/observability/`)

- **Endpoints:** `GET /metrics` and `GET /api/v1/metrics` (`text/plain; version=0.0.4; charset=utf-8`).
- **Exported Metric Families:**
  - **Host & Health:** `umh_build_info`, `umh_process_uptime_seconds`, `umh_database_connected`, `umh_system_health`, `umh_subsystem_health{component=...}`, `umh_process_cpu_percent`, `umh_process_memory_rss_bytes`, `umh_active_tokio_tasks`.
  - **Streaming, Segment Cache & GPU:** `umh_active_streaming_sessions`, `umh_active_transcode_sessions`, `umh_scratch_disk_used_bytes`, `umh_scratch_disk_quota_bytes`, `umh_transcode_segment_cache_bytes`, `umh_transcode_segment_cache_capacity_bytes`, `umh_transcode_segment_cache_hits_total`, `umh_transcode_segment_cache_misses_total`, `umh_gpu_transcode_fallbacks_total`, `umh_ai_preemptions_total`.
  - **Storage VFS & Federation:** `umh_storage_roots_total`, `umh_storage_roots_online`, `umh_media_catalog_items_total`, `umh_storage_governance_total_bytes`, `umh_storage_governance_scanned_bytes`, `umh_storage_governance_dedup_ratio`, `umh_storage_governance_corruptions_detected_total`, `umh_cluster_nodes_total`, `umh_cluster_nodes_healthy`, `umh_cluster_links_total`, `umh_cluster_mesh_density_score`.
  - **HTTP Security, Audit & Backups:** `umh_http_requests_total{status="2xx|4xx|5xx"}`, `umh_auth_failures_total`, `umh_rate_limit_rejections_total`, `umh_acl_denials_total`, `umh_audit_chain_events_total`, `umh_backup_runs_total`, `umh_backup_failures_total`, `umh_backup_last_success_timestamp_seconds`, `umh_backup_last_size_bytes`, `umh_otlp_batches_exported_total`.

### Quickstart via Docker Compose
```bash
docker compose -f docker-compose.yml -f docker-compose.observability.yml up -d
```
- **Grafana:** `http://127.0.0.1:3000` (auto-provisions 4 dashboards under folder **Universal Media Hub**: Host/Backups Overview, Streaming/GPU, Storage/VFS, Auth/Security/Audit).
- **Prometheus:** `http://127.0.0.1:9092` with 12 alerting rules loaded from [deploy/observability/prometheus/alerts.yml](../deploy/observability/prometheus/alerts.yml).
- **Kubernetes Helm:** Set `--set monitoring.serviceMonitor.enabled=true --set monitoring.prometheusRule.enabled=true` to deploy [ServiceMonitor](../deploy/helm/umh/templates/servicemonitor.yaml) and [PrometheusRule](../deploy/helm/umh/templates/prometheusrule.yaml).

---

## 2. Optional OTLP/HTTP Tracing (`OTEL_EXPORTER_OTLP_ENDPOINT`)

Set `OTEL_EXPORTER_OTLP_ENDPOINT` on `umh-host` to enable background non-blocking OTLP/HTTP JSON span delivery (`/v1/traces`):

```bash
export OTEL_EXPORTER_OTLP_ENDPOINT="http://otel-collector:4318"
export OTEL_SERVICE_NAME="umh-host-prod"
export OTEL_EXPORTER_OTLP_HEADERS="authorization=Bearer your-collector-token"
```

All span fields containing sensitive names (`token`, `password`, `passphrase`, `secret`, `authorization`, `seed`, `cookie`, `email`) are automatically redacted before leaving the process.

---

## 3. Scheduled Encrypted Backups & Bare-Metal Restore

Every encrypted backup archive uses format `UMHENCB1`:
- **KDF:** Argon2id v19 (`m=19456 KiB`, `t=2`, `p=1`) with unique 16-byte random salt.
- **Cipher:** ChaCha20-Poly1305 AEAD authenticating both ciphertext and the 49-byte header (`UMHENCB1`, KDF parameters, salt, nonce).
- **Contents:** Atomic lock-free SQLite `VACUUM INTO` snapshot of `umh.db`, 32-byte `identity.seed`, serialized host `config.json`, and `device_identity.json`, verified by immediate test decryption and per-artifact BLAKE3 hashes before finalizing.

### Scheduled Daemon Variables
```bash
UMH_BACKUP_ENABLED=true
UMH_BACKUP_PASSPHRASE="strong-offline-recovery-passphrase" # or UMH_BACKUP_PASSPHRASE_FILE=/run/secrets/backup_key
UMH_BACKUP_INTERVAL_HOURS=24
UMH_BACKUP_RETENTION_COUNT=7
UMH_BACKUP_DIR=/data/backups
```

> [!WARNING]
> If `UMH_BACKUP_ENABLED=true` is set without `UMH_BACKUP_PASSPHRASE` or `UMH_BACKUP_PASSPHRASE_FILE`, `umh-host` refuses to create unencrypted scheduled exports so `identity.seed` is never exposed on backup storage.

### Manual CLI Snapshot & Bare-Metal Restore
```bash
# Create & verify an encrypted snapshot on demand
umh-host --backup-now --backup-passphrase "$UMH_BACKUP_PASSPHRASE"

# Restore onto a wiped or replacement host directory (runs PRAGMA quick_check first)
umh-host --restore /data/backups/umh_backup_....umh-backup.enc --backup-passphrase "$UMH_BACKUP_PASSPHRASE"
```

### SuperAdmin REST API Endpoints
- `POST /api/v1/admin/diagnostics/backup/encrypted/create`
- `GET /api/v1/admin/diagnostics/backup/encrypted/list`
- `POST /api/v1/admin/diagnostics/backup/encrypted/restore`
