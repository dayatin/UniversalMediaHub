# Universal Media Hub (UMH) — Storage Studio & Universal Remote File Access Architecture
**Document ID:** `UMH-DOC-0.3.2`  
**Stage / Phase / Subphase:** Stage 0 (Discovery and Foundation) → Phase 0.3 (System Architecture & Design) → **Subphase 0.3.2**  
**Status:** `COMPLETED` (Approved by User 2026-11-29)  
**Lead Authors:** Storage Lead, Rust Backend Lead, Security Engineer & Principal Architect  
**Effective Date:** 2026-11-29  

---

## 1. Executive Summary & Architectural Mission

This document defines the comprehensive architecture of **Storage Studio** and the **Universal Remote File Access** engine within Universal Media Hub (UMH). 

Storage Studio fulfills a dual architectural mission:
1. **Administrative Storage Engine:** Provides cross-platform discovery, registration, isolation, hot-plug lifecycle tracking, and bounded incremental indexing for local physical drives, enrolled remote storage nodes, and networked storage backends (SMB, NFS, WebDAV, S3).
2. **Universal Remote File Access Platform:** Exposes a unified, aggregated virtual filesystem (VFS) across distributed storage hosts, enabling secure remote browsing, HTTP 206 chunked streaming, resumable BLAKE3-verified transfers, virtual archive inspection, and opt-in version retention.

```
   ┌────────────────────────────────────────────────────────────────────────┐
   │                          Storage Studio VFS                            │
   │               /virtual/{node_id}/{storage_root_alias}/                 │
   └───────────────────────────────────┬────────────────────────────────────┘
                                       │
     ┌──────────────────┬──────────────┴───────┬──────────────────┬─────────┐
     ▼                  ▼                      ▼                  ▼         ▼
┌──────────┐     ┌─────────────┐        ┌─────────────┐      ┌────────┐ ┌──────┐
│ Windows  │     │    Linux    │        │    macOS    │      │Android │ │ iOS  │
│NTFS / ADS│     │   openat2   │        │ FSEvents /  │      │SAF Tree│ │Active│
│Junctions │     │RESOLVE_BTH  │        │APFS Clones  │      │Fg Svc  │ │(AMB04│
└──────────┘     └─────────────┘        └─────────────┘      └────────┘ └──────┘
     │                  │                      │                  │         │
     └──────────────────┴──────────────┬───────┴──────────────────┴─────────┘
                                       │
                                       ▼
                       ┌───────────────────────────────┐
                       │ Network Storage Integrations  │
                       │ (SMB 2/3, NFSv4, WebDAV, S3)  │
                       └───────────────────────────────┘
```

---

## 2. Universal Virtual Filesystem (VFS) Namespace Architecture (`FR-FIL-001`, `FR-STR-003`)

### 2.1 Global Virtual Path Hierarchy
To provide seamless remote access regardless of whether storage is physically hosted on a local Windows PC, a remote Linux NAS, or an enrolled Android phone, Storage Studio aggregates all resources into a single virtual namespace:

$$\text{Canonical Virtual Path} = \texttt{/virtual/\{node\_fingerprint\}/\{root\_alias\}/\{relative\_path\}}$$

- `node_fingerprint`: 16-character hexadecimal visual hash of the Storage Host Node (`BLAKE3(Node_Public_Key)[0..8]`).
- `root_alias`: User-defined alphanumeric alias for the storage root (e.g., `media-vault`, `family-photos`, `downloads`).
- `relative_path`: Normalized UTF-8 Unix-style relative path (`/` delimited) strictly confined beneath the root.

### 2.2 Multi-OS Path Normalizer & Path Sanitization
The `umh-storage` crate enforces strict path normalization across heterogeneous operating systems:

```
Raw OS Path Candidates:
  Windows:  D:\Media\Movies\Dune (2021)\movie.mkv
  Windows:  \\?\Volume{uuid}\Shared\Photos
  Linux:    /mnt/storage/nas_share/music/album/
  Android:  content://com.android.externalstorage.documents/tree/primary%3AMedia

                             │
                             ▼
            [Multi-OS Path Normalization Engine]
                             │
                             ▼
Canonical Relative Path: Movies/Dune (2021)/movie.mkv
```

### 2.3 Strict Security Path Traversal Validation (`NFR-SEC-001`)
Every requested path undergoes rigorous syntactic and semantic validation before reaching the operating system kernel:
1. **Forbidden Character Rejection:** Paths containing null bytes (`\0`), control characters, or Windows Alternate Data Stream colons (`:`) are rejected immediately with `StorageError::InvalidPath`.
2. **Directory Traversal Defense:** Paths containing parent directory traversal tokens (`..`), leading slashes, or redundant slashes (`//`) are rejected.
3. **Canonical Boundary Assertion:** The target path is resolved against the canonical root descriptor; if the canonical path does not strictly start with the root prefix, access is aborted.

---

## 3. Storage Root Lifecycle & Hot-Plug State Machine (`FR-STR-004`)

Physical storage devices (external USB drives, removable SD cards, unmounted NAS exports) and enrolled mobile nodes connect and disconnect dynamically. UMH models this through a deterministic **7-State Lifecycle Machine**.

```mermaid
stateDiagram-v2
    [*] --> OFFLINE_PLANNED: Registered / Configured
    OFFLINE_PLANNED --> SCANNING: Mount / Connection Detected
    OFFLINE_UNPLANNED --> RECONNECTING: Hot-Plug / Interface Event
    RECONNECTING --> SCANNING: Health Check & UUID Match Passed
    RECONNECTING --> OFFLINE_UNPLANNED: Reconnection Timeout (>10s)

    SCANNING --> ONLINE: Metadata Audit Clean
    SCANNING --> DEGRADED: Watcher Buffer Overflow / Permissions Warning
    DEGRADED --> ONLINE: Incremental Reconciliation Complete

    ONLINE --> OFFLINE_PLANNED: User Eject / Safe Unmount
    ONLINE --> OFFLINE_UNPLANNED: Unexpected Disconnect / I/O Failure
    ONLINE --> DEGRADED: High Read Latency / Bad Sectors

    OFFLINE_PLANNED --> REMOVED: User Delete Storage Root
    OFFLINE_UNPLANNED --> REMOVED: User Purge Metadata
```

### 3.1 Non-Destructive Offline Invariant
- **Rule:** When a storage root transitions to `OFFLINE_UNPLANNED` (e.g., external drive unplugged or mobile node enters suspend), **UMH NEVER purges indexed metadata, thumbnails, or watch history**.
- **User Experience:** Media cards remain visible in client apps with an honest `Offline` badge. Attempting playback displays an informative prompt: *"Storage Root [Vault-USB] is disconnected. Please reconnect the drive to resume playback."*
- **Instant Re-Online:** Upon re-insertion, UMH matches the filesystem volume UUID (`volume_serial` on Windows, filesystem UUID on Linux/macOS) in < 100 ms and transitions directly to `ONLINE` without performing a slow full library crawl.

---

## 4. Kernel-Level Containment & Security Engine (`FR-STR-002`, `NFR-SEC-001`)

```
   [User Request: /virtual/node1/vault/secret.txt]
                         │
                         ▼
   ┌───────────────────────────────────────────┐
   │ 1. Forbidden System Paths Denylist Check  │
   │    Rejects C:\Windows, /etc, /sys, /var   │
   └─────────────────────┬─────────────────────┘
                         │
                         ▼
   ┌───────────────────────────────────────────┐
   │ 2. Canonical Target Path Evaluation       │
   │    - Windows: GetFinalPathNameByHandleW   │
   │    - Linux: openat2(RESOLVE_BENEATH)      │
   └─────────────────────┬─────────────────────┘
                         │
       ┌─────────────────┴─────────────────┐
       ▼ Escapes Boundary                  ▼ Confined Beneath Root
 ┌───────────┐                       ┌───────────┐
 │  REJECT   │                       │  APPROVE  │
 │(Audit Log)│                       │(Stream I/O│
 └───────────┘                       └───────────┘
```

### 4.1 Platform-Specific Kernel Containment
1. **Linux 5.6+ Kernel Containment (`openat2`):**
   ```rust
   let how = open_how {
       flags: (libc::O_RDONLY | libc::O_CLOEXEC) as u64,
       mode: 0,
       resolve: (libc::RESOLVE_BENEATH | libc::RESOLVE_NO_MAGICLINKS) as u64,
   };
   ```
   - Prevents Time-Of-Check to Time-Of-Use (`TOCTOU`) race conditions where directory components are swapped for symlinks during resolution.
2. **Windows Win32 Canonicalization (`GetFinalPathNameByHandleW`):**
   - Resolves all NTFS directory junctions (`IO_REPARSE_TAG_MOUNT_POINT`) and symlinks.
   - Asserts that the canonical DOS device path (`\\?\D:\Vault\...`) strictly preserves the storage root boundary.
3. **NTFS Alternate Data Stream (ADS) Guard:**
   - Any path segment containing a colon (`:`) outside of the initial drive letter (e.g., `video.mp4:hidden.exe` or `image.jpg::$DATA`) is rejected with `StorageError::AlternateDataStreamRejected`.

### 4.2 Forbidden System Paths Denylist
To protect host stability, UMH refuses registration of any storage root containing or overlapping core system directories:
- **Windows:** `C:\Windows`, `C:\Program Files`, `C:\ProgramData`, `C:\Users\Default`, `C:\$Recycle.Bin`.
- **Linux:** `/`, `/bin`, `/boot`, `/dev`, `/etc`, `/lib`, `/proc`, `/root`, `/sys`, `/usr`, `/var/run`.
- **macOS:** `/System`, `/Library`, `/bin`, `/sbin`, `/usr`, `/private`, `/.Spotlight-V100`.

---

## 5. Unified Network Storage Protocol Integration (`FR-STR-006`)

In addition to physical disks, Storage Studio connects to network-attached storage via a unified async driver architecture.

```
                  ┌────────────────────────────────────────┐
                  │        AsyncStorageEngine Trait        │
                  └───────────────────┬────────────────────┘
                                      │
       ┌──────────────────┬───────────┴──────────┬──────────────────┐
       ▼                  ▼                      ▼                  ▼
┌──────────────┐   ┌──────────────┐       ┌──────────────┐   ┌──────────────┐
│  Local POSIX │   │   SMB 2/3    │       │    NFS v4    │   │ S3 Compatible│
│ / Win32 VFS  │   │  (async-smb) │       │ (libnfs-rs)  │   │  (rust-s3)   │
└──────────────┘   └──────────────┘       └──────────────┘   └──────────────┘
```

### 5.1 Protocol Capabilities & Characteristics
| Storage Backend | Transport Security | Auth Mechanisms | Performance Profile | Use Case |
| :--- | :--- | :--- | :--- | :--- |
| **Local Physical Disk** | Local OS ACLs | POSIX / NTFS Permissions | Line-Rate NVMe/SATA (> 500 MB/s) | Primary fast library |
| **SMB 2/3** | SMB Encryption (AES-128-GCM)| NTLMv2 / Kerberos | High-speed LAN (100–120 MB/s) | Synology, QNAP, Windows Share |
| **NFS v4** | RPCSEC_GSS (Kerberos) | AUTH_SYS / Kerberos | Low overhead, high concurrent IOPS| TrueNAS, Linux Home Server |
| **WebDAV** | HTTPS (TLS 1.3) | Basic / Digest / Bearer Token | Moderate latency (50–80 MB/s) | Nextcloud, remote seedboxes |
| **S3 Compatible** | HTTPS (TLS 1.3) | AWS SigV4 (Access/Secret Key) | High latency, high parallelism | MinIO, Backblaze B2, Wasabi |

### 5.2 Network Storage Credential Security
- All network share credentials (passwords, Kerberos tickets, S3 secret keys) are stored in the database **encrypted at rest** using `ChaCha20-Poly1305` AEAD.
- Encryption keys are derived via Argon2id from the host device's hardware-bound master secret (`FR-CLI-006`). Plaintext credentials never appear in logs or unauthenticated API responses.

---

## 6. Chunked Resumable File Transfer Protocol (`FR-FIL-004`, `FR-FIL-005`)

To ensure rock-solid file upload and download stability across unreliable WAN connections and mobile cellular handoffs, Storage Studio implements an atomic chunked resumable protocol.

```
                              [Client Transfer Orchestrator]
                                             │
                       1. POST /api/v1/files/upload/init
                          (file_size, expected_blake3, target_path)
                                             │
                                             ▼
                       2. Server returns UploadId & ChunkSize
                          (Allocates .umh-staging/{upload_id}.part)
                                             │
                   ┌─────────────────────────┴─────────────────────────┐
                   ▼                                                   ▼
       3. Upload Chunk (Offset 0)                          4. Upload Chunk (Offset 4MB)
          PUT .../chunk?offset=0                              PUT .../chunk?offset=4194304
          (Verified with chunk BLAKE3)                        (Verified with chunk BLAKE3)
                   │                                                   │
                   └─────────────────────────┬─────────────────────────┘
                                             │
                       5. POST /api/v1/files/upload/commit
                          (Verifies cumulative BLAKE3 full stream hash)
                                             │
                                             ▼
                       6. Atomic Rename to Final Target
                          (Archives prior version to .umh-versions)
```

### 6.1 Chunk Sizing & Staging Isolation
- **LAN Transfers:** Adaptive chunk size of `16 MB` maximizing throughput across gigabit local networks.
- **WAN / Cellular Transfers:** Adaptive chunk size of `4 MB` minimizing retransmission penalty upon packet drops.
- **Staging Directory (`.umh-staging`):** In-progress uploads are written directly to `.umh-staging/{upload_id}.part` inside the target storage root. Staged files are hidden from the active file catalog and search index until formally committed.

### 6.2 Atomic Commit & Conflict Detection
When all chunks are uploaded, the client calls `/commit`:
1. **Cryptographic Verification:** Server verifies that `BLAKE3(.part) == expected_blake3`. If mismatched, commit is rejected.
2. **Conflict Resolution:** If the target destination was modified during upload:
   - Server follows the active conflict policy (default: `Keep Both`, generating `file.conflict-<device>-<timestamp>.ext`).
3. **Atomic Move:** Uses atomic OS rename (`rename()` on POSIX, `SetFileInformationByHandle` with `FILE_RENAME_FLAG_REPLACE_IF_EXISTS` on Windows) to place the file into its final path in 0 ms.

### 6.3 Multi-Tier File Residency States (`FR-FIL-005`)
Files indexed by Storage Studio exist in one of three clear residency states:
- `REMOTE_ON_DEMAND`: Metadata and thumbnail are indexed locally; file contents reside on the remote storage node and stream on demand.
- `CACHED_EPHEMERAL`: Recently accessed remote file chunk cached locally in `.umh-cache/`; subject to LRU eviction under disk pressure.
- `SYNCED_PINNED`: Fully replicated and continuously kept in sync between local and remote storage nodes via the 3-way sync engine (`FR-FIL-008`).

---

## 7. Storage Versioning & Retention Architecture (`FR-FIL-007`, `AMB-03`)

In accordance with approved default `AMB-03`, versioning is **opt-in per storage root** and strictly bounded to prevent silent disk exhaustion.

```
   [Target File: Documents/Budget.xlsx] (Overwritten or Deleted)
                          │
                          ▼
   ┌───────────────────────────────────────────────┐
   │ Check Storage Root Versioning Policy          │
   └──────────────────────┬────────────────────────┘
                          │
             ┌────────────┴────────────┐
             ▼ Opt-In Enabled          ▼ Disabled
   ┌───────────────────────┐     ┌───────────────────────┐
   │ Move Existing File to │     │ Overwrite / Delete    │
   │ .umh-versions/        │     │ File Immediately      │
   └──────────┬────────────┘     └───────────────────────┘
              │
              ▼
   Canonical Version Path:
   .umh-versions/Documents/Budget.xlsx.v20261129-104500.xlsx
```

### 7.1 APFS Copy-on-Write Acceleration (`clonefile`)
- On macOS APFS volumes, moving a 10 GB file into `.umh-versions/` executes via `clonefile()` / `fclonefileat()`.
- **Result:** Version snapshot creation is instantaneous (0 ms) and consumes **0 bytes of additional disk space** until mutated blocks diverge.

### 7.2 Bounded Retention & Automated Pruning
- **Retention Limits:**
  - `max_versions_per_file`: Default 5 versions.
  - `max_version_age_days`: Default 30 days.
  - `max_version_storage_percent`: Capped at 10% of total storage root capacity.
- **LRU Auto-Purge:** A nightly background task inspects `.umh-versions/`, removing versions exceeding retention caps starting with the oldest.

---

## 8. Virtual Archive Browsing & Extraction Guards (`FR-FIL-006`)

Storage Studio enables instant exploration of compressed archives (`.zip`, `.tar`, `.tar.gz`, `.tar.zst`, `.7z`) directly within the virtual filesystem without decompressing them to disk.

```
Virtual Directory Path:
  /virtual/node1/downloads/photos.zip/2026/beach.jpg
                               │
                               ▼
        ┌──────────────────────────────────────────────┐
        │  In-Memory Central Directory Index Parser    │
        │  (Reads ZIP EOCD / TAR headers on the fly)   │
        └──────────────────────┬───────────────────────┘
                               │
               ┌───────────────┴───────────────┐
               ▼ Passes Security Limits        ▼ Exceeds Safety Guard
        ┌─────────────┐                 ┌─────────────┐
        │ Stream File │                 │ REJECT WITH │
        │ Content     │                 │ ZIP_BOMB_ERR│
        └─────────────┘                 └─────────────┘
```

### 8.1 Zero-Unpack Streaming
- Reads the archive's central directory header into memory (`< 500 KB`).
- Client requests for individual archive entries (e.g., viewing an image inside a zip) stream the compressed chunk and decompress it on the fly directly to the HTTP response stream.

### 8.2 Security Guardrails against Archive Attacks (`NFR-SEC-001`)
1. **Zip-Bomb Protection:**
   - Enforces a maximum decompression ratio ceiling of **100:1**. Any file attempting a ratio greater than 100:1 aborts extraction.
   - Total uncompressed file size ceiling capped at `10 GB`.
2. **Path Traversal Defense:**
   - Archive entries with filenames containing `../`, leading slashes, or drive letters (`C:`) are automatically sanitized or skipped, preventing directory escape attacks.
3. **Recursive Archive Depth:**
   - Nested archives (a zip inside a zip) are limited to a maximum depth of **3 levels**.

---

## 9. Cross-Platform Storage Node Integration (`FR-STR-011`, `AMB-01`, `AMB-04`)

Storage Studio manages heterogeneous storage hosts through platform-specific node adapters:

| Operating System | Enrollment Mechanism | Filesystem Access API | Change Watcher API | Background Hosting Behavior |
| :--- | :--- | :--- | :--- | :--- |
| **Windows 10/11** | Windows Service (`services/host`) | Win32 `\\?\` Extended Paths | `ReadDirectoryChangesW` (IOCP) | Continuous 24/7 background service |
| **Linux (Server/PC)**| Systemd Unit (`umh-host.service`) | POSIX `openat2(RESOLVE_BENEATH)` | `inotify` (with overflow rescan)| Continuous 24/7 background daemon |
| **macOS (Desktop)** | LaunchDaemon / LaunchAgent | POSIX + APFS `clonefile` | `FSEvents` (1.0s coalesced) | System-wide daemon with App Nap guards |
| **Android (Mobile)**| SAF Tree URI Enrollment | DocumentContract bulk queries | Scheduled snapshot polling | Foreground Service (`dataSync` + notification) |
| **iOS (Mobile)** | Security-Scoped Bookmarks | Container VFS + `UIDocumentPicker`| Manual sync / view refresh | **Active Foreground Only (`AMB-04`)**; broadcasts `Suspended` on minimize |

---

## 10. Requirement Traceability Matrix

| Requirement ID | Requirement Summary | Evaluated Architecture Section | Verification Verdict |
| :--- | :--- | :--- | :--- |
| **`FR-STR-001`** | Storage Root Registration & Discovery | Sections 2.1, 3.1 | **VERIFIED** — Global virtual paths & UUID tracking. |
| **`FR-STR-002`** | Filesystem Path Containment & Escape Prevention | Sections 2.3, 4.1, 4.2 | **VERIFIED** — `openat2` and Win32 canonicalization. |
| **`FR-STR-003`** | Multi-OS Path Normalization | Section 2.2 | **VERIFIED** — Unified relative path normalizer. |
| **`FR-STR-004`** | Storage Root Lifecycle & Hot-Plug Monitoring | Section 3.1 | **VERIFIED** — 7-state non-destructive lifecycle. |
| **`FR-STR-006`** | Unified Network Storage Integration (SMB, NFS, S3) | Sections 5.1, 5.2 | **VERIFIED** — Async drivers & AEAD credentials at rest. |
| **`FR-STR-011`** | Cross-Platform Storage Node Enrollment | Section 9.1 | **VERIFIED** — Windows, Linux, macOS, Android, iOS mapped. |
| **`FR-FIL-001`** | Universal VFS Namespace & Unified Index | Section 2.1 | **VERIFIED** — Aggregated `/virtual/...` hierarchy. |
| **`FR-FIL-004`** | Chunked Resumable Upload & Staging Protocol | Sections 6.1, 6.2 | **VERIFIED** — Adaptive 4MB/16MB chunks with `.umh-staging`. |
| **`FR-FIL-005`** | Multi-Tier File Residency States | Section 6.3 | **VERIFIED** — On-demand, cached, and pinned states. |
| **`FR-FIL-006`** | Virtual Archive Browsing & Zip-Bomb Guards | Sections 8.1, 8.2 | **VERIFIED** — Zero-unpack streaming with 100:1 ratio guard. |
| **`FR-FIL-007`** | Storage Versioning & Retention (`.umh-versions`) | Sections 7.1, 7.2 | **VERIFIED** — APFS clonefile + bounded LRU pruning. |
| **`NFR-SEC-001`** | 100% Filesystem Path Traversal Prevention | Section 4.1 | **VERIFIED** — Zero-trust kernel containment. |
| **`AMB-03`**     | Opt-In Versioning per Root | Section 7.1 | **VERIFIED** — Confirmed default implemented. |
| **`AMB-04`**     | iOS Active Session Hosting & Suspension Broadcast | Section 9.1 | **VERIFIED** — Transparent hub notification verified. |

---

## 11. Conclusion & Subphase 0.3.2 Sign-Off Recommendation

The architectural design of Storage Studio and the Universal Remote File Access platform delivers complete cross-platform storage abstraction, rock-solid security containment, robust hot-plug lifecycle tracking, and high-performance chunked resumable transfers.

The Lead Storage and Security Engineers recommend formal sign-off and approval of Subphase `0.3.2`.
