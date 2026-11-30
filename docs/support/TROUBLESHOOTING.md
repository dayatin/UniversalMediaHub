# Universal Media Hub (UMH) — Troubleshooting Manual & Problem Remediation Guide

This handbook details root causes, diagnostic procedures, and immediate remediation steps for common operational issues encountered during installation, administration, storage configuration, streaming, and remote connectivity.

---

## 1. Quick Diagnostic Triage

Before deep troubleshooting, check the primary operational health endpoints:

```bash
# 1. Check basic daemon connectivity
curl -s http://localhost:8080/health

# 2. Check full system readiness (database, memory, storage)
curl -s http://localhost:8080/health/readiness

# 3. Inspect self-healing watchdog and diagnostic dashboard
curl -s http://localhost:8080/api/v1/admin/diagnostics/dashboard \
  -H "Authorization: Bearer $UMH_API_TOKEN"
```

---

## 2. Common Issues & Remediations

### 2.1 Host Daemon Fails to Start (`Address already in use` / `EADDRINUSE`)
- **Symptoms:** `umh-host` crashes on startup with: `Failed to bind to 127.0.0.1:8080: Address already in use`.
- **Root Cause:** Another process or a previous instance of `umh-host` is holding port 8080.
- **Remediation:**
  - Find the occupying process:
    - *Windows (PowerShell):*
      ```powershell
      Get-NetTCPConnection -LocalPort 8080 | Select-Object OwningProcess
      ```
    - *Linux / macOS:*
      ```bash
      lsof -i :8080
      ```
  - Terminate the orphaned process or bind UMH to an alternate port:
    ```bash
    umh-host --bind 127.0.0.1:8081
    # or set environment variable
    export UMH_BIND_ADDR="127.0.0.1:8081"
    ```

---

### 2.2 Storage Root Discovery & Permission Errors
- **Symptoms:** Storage Root status is `Error`, `Offline`, or files are not indexed.
- **Root Causes:**
  1. *Permission Denied:* The user running `umh-host` lacks read permissions on the target directory.
  2. *Security Traversal Guard:* Path resolution points to a forbidden system root (`C:\Windows`, `/etc`, `/sys`, `/proc`).
  3. *Unmounted Disk:* An external drive or network share unmounted unexpectedly.
- **Remediation:**
  - Verify directory permissions: Ensure read access is granted to the service user.
  - Check path configuration: Ensure the path is canonical and does not point to forbidden operating system directories.
  - Re-trigger storage scan:
    ```bash
    curl -X POST http://localhost:8080/api/v1/storage/roots/{id}/scan \
      -H "Authorization: Bearer $UMH_API_TOKEN"
    ```

---

### 2.3 Streaming Playback Buffering & High CPU Load
- **Symptoms:** Video player exhibits recurring buffering; CPU utilization approaches 100%.
- **Root Causes:**
  1. *4K Software Transcoding on CPU:* Attempting to transcode high-bitrate 4K HEVC without GPU hardware acceleration.
  2. *Scratch Disk Exhaustion:* The transcode staging disk is full.
  3. *Subtitles Burning In:* Complex bitmap subtitles (PGS / VobSub) forcing complete video re-encoding.
- **Remediation:**
  - Switch subtitle track to text WebVTT or SRT to enable **Direct Stream** / **Remux** without video re-encoding.
  - Verify GPU acceleration: Check whether VA-API, NVENC, QSV, or VideoToolbox is available in `umh-host` logs.
  - Allocate a dedicated scratch directory with at least 10 GB free space:
    ```bash
    export UMH_TRANSCODE_DIR="/mnt/fast-nvme/transcode"
    ```

---

### 2.4 Remote Connectivity & Relay Failover Failures
- **Symptoms:** Mobile or desktop client cannot connect when outside the home network.
- **Root Causes:**
  1. *Carrier-Grade NAT (CGNAT):* ISP blocks inbound connections; UPnP/PCP mapping fails.
  2. *Relay Connection Dropped:* The primary self-hosted relay daemon is unreachable.
- **Remediation:**
  - UMH automatically executes the 4-tier connection cascade:
    `Direct LAN` $\rightarrow$ `Direct Remote` $\rightarrow$ `Encrypted Overlay` $\rightarrow$ `Self-Hosted Relay`.
  - Check Relay status: Ensure `umh-relay` daemon is running and reachable on its public URL.
  - Verify TLS certificate: Ensure the reverse proxy serving the relay has a valid certificate (Caddy / Nginx).
  - Use high-availability relay clustering (`RelayClusterPool`) with redundant relay endpoints.

---

### 2.5 Device Pairing Rejection / 3-Strike Lockout
- **Symptoms:** QR code or short-code pairing fails with `Invalid short-code` or `Pairing locked out`.
- **Root Causes:**
  1. *Expired Challenge:* The pairing short-code exceeded its 5-minute time-to-live (`TTL = 300s`).
  2. *Brute-Force Lockout Defense:* Three incorrect short-code attempts triggered an automatic 15-minute security lockout (`MAX_PAIRING_FAILED_ATTEMPTS = 3`).
- **Remediation:**
  - Wait for the 15-minute security lockout to elapse, or generate a fresh challenge from an authenticated administrator session:
    ```bash
    curl -X POST http://localhost:8080/api/v1/pairing/initiate \
      -H "Authorization: Bearer $UMH_API_TOKEN"
    ```

---

### 2.6 SQLite Database WAL Lockup
- **Symptoms:** API endpoints return HTTP 503 or `Database busy / locked` errors.
- **Root Cause:** A long-running write transaction or sudden process termination left uncommitted WAL locks.
- **Remediation:**
  - UMH's automated self-healing watchdog daemon automatically detects and recovers DB stalls.
  - Manually trigger an immediate watchdog sweep:
    ```bash
    curl -X POST http://localhost:8080/api/v1/admin/diagnostics/watchdog/run \
      -H "Authorization: Bearer $UMH_API_TOKEN"
    ```

---

### 2.7 WebAssembly Plugin Quarantined
- **Symptoms:** A plugin stopped executing; API reports plugin status as `Quarantined`.
- **Root Cause:** The plugin crashed, trapped, exceeded its fuel quota (5,000,000 units), or breached memory limits 3 consecutive times.
- **Remediation:**
  - Inspect plugin trap logs via CLI:
    ```bash
    umh-cli plugin inspect --id org.example.scraper.sample
    ```
  - Clear quarantine after fixing the underlying bug:
    ```bash
    curl -X POST http://localhost:8080/api/v1/plugins/{id}/unquarantine \
      -H "Authorization: Bearer $UMH_API_TOKEN" \
      -H "Content-Type: application/json" \
      -d '{"force": true}'
    ```
