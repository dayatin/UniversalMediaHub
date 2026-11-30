# Universal Media Hub (UMH) — Production Disaster Recovery Runbook
**Document ID:** `UMH-RUNBOOK-DR-001`  
**Governed By:** `ADR-003`, `FR-HOST-001`, `NFR-REL-002`, `NFR-SEC-001`, `UMH-ADMIN-DIAG-BASELINE-V1.0`  
**Classification:** Confidential / Operational Engineering

---

## 1. Executive Summary & Recovery Objectives

Universal Media Hub (UMH) relies on atomic, cryptographically verified `.umh-bundle` containers (`b"UMHBACK1"`) to guarantee catastrophic disaster recovery. This runbook details step-by-step procedures to recover from hardware failure, catastrophic storage loss, database corruption, or security compromise.

| Metric | Target | Description |
| :--- | :--- | :--- |
| **Recovery Point Objective (RPO)** | **< 24 Hours** | Maximum acceptable data loss window for metadata and user states. |
| **Recovery Time Objective (RTO)** | **< 15 Minutes** | Time required to provision new hardware/container and resume playback. |
| **Integrity Assurance** | **BLAKE3 (256-bit)** | Cryptographic verification of every payload before extraction. |
| **Atomicity** | **Staging Extraction** | Zero partial file writes during restoration; atomic rename on commit. |

---

## 2. Container Format Architecture (`.umh-bundle`)

Every backup bundle produced by the `DisasterRecoveryManager` adheres to the immutable binary layout:

```text
+-----------------------+-----------------------------------------------------------+
| Byte Offset           | Payload Component                                         |
+-----------------------+-----------------------------------------------------------+
| 0 .. 7 (8 bytes)      | Magic Header: b"UMHBACK1"                                 |
| 8 .. 11 (4 bytes)     | Big-Endian uint32: Manifest JSON Length (N)               |
| 12 .. 12+N            | UTF-8 JSON Manifest (BackupManifest metadata)             |
| 12+N .. End-32        | Sequential Artifact Payloads (Database, Keys, Config)     |
| End-32 .. End         | 32-Byte Trailing BLAKE3 Cryptographic Checksum             |
+-----------------------+-----------------------------------------------------------+
```

### Verification Invariant
Extraction will **strictly abort** with error `IntegrityCheckFailed` if the BLAKE3 hash over bytes `0 .. End-32` does not match the trailing 32 bytes.

---

## 3. Disaster Scenarios & Recovery Procedures

### Scenario A: Bare-Metal or Total Node Failure (Cold Recovery)

**Trigger:** Complete hardware failure, motherboard destruction, host OS corruption, or container host deletion.

#### Step 1: Provision Clean Operating Environment
1. Deploy a new target host or virtual machine with supported OS (Ubuntu 22.04 LTS+, Debian 12+, Windows Server 2022+, or macOS 14+).
2. Install runtime prerequisites:
   - Linux: `curl`, `ca-certificates`, `ffmpeg` (recommended).
   - Windows: PowerShell 7+, FFmpeg.
3. Fetch the latest `umh-host` release binary from the secure repository or local package archive.

#### Step 2: Retrieve the Latest Verified `.umh-bundle`
Locate the most recent verified backup file (e.g. `umh_backup_20261130_030000.umh-bundle`) from offsite storage, NAS, or secondary backup disk.

#### Step 3: Execute Restoration
Execute restoration using the administrative CLI or disaster recovery endpoint:
```bash
# Verify and extract the bundle into target UMH data directory
umh-host --restore-bundle /path/to/umh_backup_20261130_030000.umh-bundle \
         --target-dir /var/lib/umh/data \
         --dry-run=false
```
*Note:* The restoration engine first extracts artifacts into an isolated staging subdirectory (`.staging_<uuid>`) and atomically promotes them to `/var/lib/umh/data` only after full BLAKE3 verification.

#### Step 4: Re-attach Storage Roots
Ensure media storage mount points (e.g. `/mnt/storage/movies`) match the paths stored in `storage_roots`. If drive letters or mount points have changed, update `UMH_STORAGE_ROOTS` in `/etc/umh/umh.env`.

#### Step 5: Start Service and Validate
```bash
# Start systemd daemon
sudo systemctl start umh-host

# Verify liveness & readiness probes
curl -f http://127.0.0.1:8080/health/liveness
curl -f http://127.0.0.1:8080/health/readiness
```

---

### Scenario B: Database Corruption or SQLite WAL Lockup

**Trigger:** Sudden power loss leading to unrecoverable SQLite journal corruption or `SQLITE_CORRUPT` error.

#### Step 1: Isolate the Daemon
```bash
sudo systemctl stop umh-host
```

#### Step 2: Archive Corrupted State for Post-Mortem
```bash
sudo mkdir -p /var/lib/umh/quarantine
sudo mv /var/lib/umh/data/umh.db* /var/lib/umh/quarantine/
```

#### Step 3: Extract Database from Clean Backup
```bash
# Restore only the database artifact from the latest backup bundle
umh-host --restore-bundle /var/lib/umh/backups/latest.umh-bundle \
         --target-dir /var/lib/umh/data \
         --artifacts-only database
```

#### Step 4: Run WAL Checkpoint & Integrity Check
```bash
sqlite3 /var/lib/umh/data/umh.db "PRAGMA integrity_check;"
sqlite3 /var/lib/umh/data/umh.db "PRAGMA wal_checkpoint(TRUNCATE);"
```

#### Step 5: Restart Daemon
```bash
sudo systemctl start umh-host
```

---

### Scenario C: Device Identity Key Compromise & Keypair Rotation

**Trigger:** Compromise of the server private key (`device.key`), unauthorized access to the host disk, or scheduled organizational key rotation.

#### Step 1: Generate New Device Identity Keypair
```bash
# Generate a new Ed25519 device keypair with visual fingerprint
umh-host --generate-identity --key-path /var/lib/umh/identity/device_new.key
```

#### Step 2: Revoke Prior Federated Authorizations
1. Log into the Primary Hub administrative portal.
2. In **Federation & Device Security**, select the previous device ID and execute **Revoke Device**.
3. All existing client session tokens (`SessionResumeToken`) and relay admission tickets signed by the old key will immediately be rejected by the cluster.

#### Step 3: Swap Keypair and Restart
```bash
sudo mv /var/lib/umh/identity/device_new.key /var/lib/umh/identity/device.key
sudo chmod 600 /var/lib/umh/identity/device.key
sudo systemctl restart umh-host
```

#### Step 4: Re-pair Client Applications
Clients must scan the updated QR code or input the new visual fingerprint (`UMH-DEV-XXXX-XXXX-XXXX`) to re-establish authenticated sessions.

---

## 4. 3-2-1 Retention Policy & Automated Maintenance

Production deployments MUST implement the 3-2-1 backup rule:
- **3 Copies:** 1 primary live copy, 1 local backup copy, 1 offsite/cloud copy.
- **2 Media Types:** Local NVMe/SSD array and remote NAS / S3 / ZFS pool.
- **1 Offsite Copy:** Geographically separate storage (isolated from ransomware blast radius).

### Retention Schedule
- **Daily Backups:** Retain last **7 daily** snapshots.
- **Weekly Backups:** Retain last **4 weekly** snapshots (captured every Sunday 03:00 UTC).
- **Monthly Backups:** Retain last **12 monthly** snapshots.

Maintenance scripts (`scripts/backup_maintenance.ps1` and `scripts/backup_maintenance.sh`) automatically enforce this retention lifecycle and prune obsolete bundles.

---

## 5. Verification Checklist & Audit Trail

| Verification Item | Standard | Pass Criteria |
| :--- | :--- | :--- |
| **Magic Header** | `b"UMHBACK1"` | Bytes 0..7 must match exactly. |
| **BLAKE3 Checksum** | 32 Bytes | End-32 bytes must match computed hash of payload. |
| **Manifest Parsing** | JSON Schema | Valid `BackupManifest` with `node_id`, `version`, `artifacts`. |
| **Atomic Promotion** | Directory Rename | Files must never be written directly to live data directory. |
| **Log Sanitization** | Zero PII | No keys, tokens, or plaintext passwords in audit trail. |
