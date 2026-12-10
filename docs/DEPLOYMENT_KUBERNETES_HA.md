# Kubernetes Deployment, HA Database & Zero-Downtime Upgrades

Universal Media Hub (`umh`) ships a Helm v2 chart at [deploy/helm/umh/](../deploy/helm/umh/Chart.yaml) designed for secure, non-root Kubernetes operation with strict schema guardrails preventing split-brain database corruption.

## 1. Persistence Topologies (`database.mode`)

The chart enforces database topology invariants in [`values.schema.json`](../deploy/helm/umh/values.schema.json):

| Mode | Workload Kind | `host.replicas` | Autoscaling (`HPA`) | Intended Use Case |
| :--- | :--- | :--- | :--- | :--- |
| **`sqlite`** (default) | `StatefulSet` | **Locked to `1`** | Forbidden (`false`) | Single-node or homelab clusters using a `ReadWriteOnce` PVC. |
| **`litestream`** | `StatefulSet` + sidecar | **Locked to `1`** | Forbidden (`false`) | Single-writer SQLite with continuous WAL replication to S3 / Cloudflare R2 / MinIO and automatic crash recovery. |
| **`postgres`** | `Deployment` + `PDB` | **`>= 1`** | Allowed (`true`/`false`) | Multi-replica horizontal scaling behind `ReadWriteMany` media storage and an external PostgreSQL HA cluster. |

> [!IMPORTANT]
> Attempting `helm install` or `helm upgrade` with `database.mode=sqlite` or `database.mode=litestream` while setting `host.replicas > 1` or `host.autoscaling.enabled=true` is rejected immediately by `values.schema.json` before any cluster objects are modified.
> Also note: the current Rust workspace (`crates/umh-storage`) compiles `sqlx` with the `sqlite` driver (`run_preflight_checks`, `SqliteDb::open_and_migrate`); **`litestream`** is the active zero-SPOF SQLite HA path today, while the `postgres` Helm topology and `UMH_DATABASE_URL` wiring provide the Kubernetes multi-replica contract.

---

## 2. Quickstart Installations

### A. Single-Writer SQLite (Default)
```bash
helm upgrade --install umh ./deploy/helm/umh \
  --namespace umh --create-namespace \
  --set storage.media.size=500Gi \
  --set ingress.enabled=true \
  --set ingress.hosts[0].host=media.example.com
```

### B. Zero-SPOF SQLite + Litestream S3/R2 Continuous Replication
1. Create a Secret with S3-compatible credentials:
   ```bash
   kubectl -n umh create secret generic umh-litestream-s3 \
     --from-literal=LITESTREAM_ACCESS_KEY_ID="YOUR_KEY" \
     --from-literal=LITESTREAM_SECRET_ACCESS_KEY="YOUR_SECRET"
   ```
2. Install with Litestream enabled:
   ```bash
   helm upgrade --install umh ./deploy/helm/umh \
     --namespace umh --create-namespace \
     --set database.mode=litestream \
     --set database.litestream.replicaUrl="s3://my-umh-backups/prod/umh.db" \
     --set database.litestream.existingSecret="umh-litestream-s3" \
     --set database.litestream.endpoint="https://s3.us-east-1.amazonaws.com"
   ```
On pod startup with an empty `/data` PVC, the `litestream-restore` `initContainer` automatically downloads the latest replica snapshot + WAL segments before `umh-host` starts. While running, the `litestream` sidecar streams WAL frames every `5s` (configurable via `database.litestream.syncInterval`).

### C. External PostgreSQL Topology (Multi-Replica Layout)
```bash
kubectl -n umh create secret generic umh-postgres-dsn \
  --from-literal=UMH_DATABASE_URL="postgresql://umh:strongpass@postgres-rw.db.svc:5432/umh"

helm upgrade --install umh ./deploy/helm/umh \
  --namespace umh --create-namespace \
  --set database.mode=postgres \
  --set database.postgres.existingSecret=umh-postgres-dsn \
  --set host.replicas=3 \
  --set host.autoscaling.enabled=true \
  --set storage.media.accessModes[0]=ReadWriteMany
```

---

## 3. Zero-Downtime Upgrades & Automated Migration Pre-Flight

Every `umh-host` upgrade runs a two-stage schema safety check using `umh-host --migrate-check` backed by `umh_storage::migrations::run_preflight_checks`:

1. **Pre-Upgrade Hook (`helm.sh/hook: pre-upgrade`)** (`templates/pre-upgrade-job.yaml`):
   - Executes `/usr/local/bin/umh-host --migrate-check`.
   - Runs `PRAGMA quick_check(10)` to verify SQLite B-tree/index integrity.
   - Inspects `_sqlx_migrations` and compares `current_version` against the binary's embedded `target_version`.
   - **Downgrade Guard:** Aborts non-zero if `current_version > target_version` (preventing older container images from corrupting newer schemas).
   - **Automatic Pre-Upgrade Snapshot:** When pending migrations exist on an already-initialized database (`current_version > 0`), captures an atomic online backup via `VACUUM INTO '<data_dir>/umh.db.pre-upgrade-v<N>.bak'`.
   - **ReadWriteOnce CSI Note:** `pre-upgrade-job.yaml` requests pod co-location (`preferredDuringSchedulingIgnoredDuringExecution`) with the running `umh-host` pod so same-node RWO attachments work cleanly. If your storage CSI strictly blocks multi-pod attachment on the same node, set `--set preUpgradeHook.enabled=false` — the `migrate-preflight` `initContainer` inside the replacement Pod will still run `--migrate-check` after the old Pod detaches the PVC.

2. **Traffic Cutover & Probes**:
   - `startupProbe` + `livenessProbe` poll `GET /health/liveness`.
   - `readinessProbe` polls `GET /health/readiness` (`HTTP 200` only after DB readiness and storage initialization).
   - In `postgres` mode, `RollingUpdate` sets `maxUnavailable: 0` and `maxSurge: 1` alongside a `PodDisruptionBudget` (`minAvailable: 1`).

### Rollback Procedure
- **Chart rollback:** `helm -n umh rollback umh <REVISION>`
- **Database state rollback (SQLite):** Scale `host` down to `0`, restore `/data/umh.db` from `/data/umh.db.pre-upgrade-v<N>.bak` (created automatically by `--migrate-check`), and scale `host` back to `1`. In `litestream` mode, use `litestream restore -timestamp <RFC3339> -o /data/umh.db`.

---

## 4. Security, Networking & Observability

- **Hardened Non-Root Pods:** `umh-host` runs as UID/GID `10001` and `umh-relay` as UID/GID `65532` with `readOnlyRootFilesystem: true`, `allowPrivilegeEscalation: false`, `capabilities.drop: ["ALL"]`, and `RuntimeDefault` seccomp profiles.
- **NetworkPolicy (`networkPolicy.enabled=true`):** Restricts ingress to `umh-host` (`8080`/`8443`) to in-namespace traffic or configured ingress controller namespaces, and permits only DNS (`53`), intra-namespace traffic, optional HTTPS egress (`443`), and Postgres (`5432` when enabled).
- **Prometheus Monitoring (`monitoring.serviceMonitor.enabled=true`):** Exposes `/metrics` via CoreOS `ServiceMonitor`.
- **Hardware Transcoding (`host.gpu.enabled=true`):** Mounts `/dev/dri` with supplemental `video`/`render` GIDs `[44, 107]` for Intel/AMD VA-API acceleration.
