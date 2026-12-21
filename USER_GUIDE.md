# Universal Media Hub (UMH v2.0) — User Guide

## 1. What UMH v2.0 Does
Universal Media Hub turns your computers, laptops, NAS/servers, phones, tablets, and optional cloud buckets into a **personal, zero-trust Universal Device Mesh** for streaming video/audio, browsing photos, transferring files, and synchronizing folders across **Web/PWA, Windows, macOS, Linux, Android, iOS, and Android TV**.

- **Zero-Backend Local Onboarding:** Run standalone `umh-node` on any Windows/Linux/macOS machine with no central server required—or connect to an existing `umh-host` Hub/NAS.
- **Direct-First Connectivity:** Automatically selects `DirectLan` → `Overlay (Tailscale/WireGuard)` → `WebRtcP2p` → `BlindRelay (E2EE umh-relay)`.
- **Local Media Bytes by Default:** Cloudflare Pages and `apps/cf-discovery` coordinate identity, pairing, and signaling only—your videos, photos, and files stay on your own devices.

## 2. Everyday Workflows
- **Install the Web PWA:** Open your hosted URL (e.g. `https://umh-<owner>.pages.dev`) or local node URL and click **Install App** in your browser address bar. Offline app shell support is automatic.
- **Device Mesh Dashboard (`#mesh` on Web, Storage Studio on Desktop/Mobile, Mesh Status on TV):** Inspect active transport tier/RTT, re-probe endpoints, pair new devices via QR/short code, add local folders/USB drives, or open the Transfer Center.
- **Add Local, Removable, or Cloud Storage:**
  - *Local Folders & Removable USB Drives:* Enroll in Storage Studio. Unplugging a USB drive marks its replicas `Offline` without losing metadata; replugging restores `Active`/`Online`.
  - *Cloud & NAS Buckets (S3, Cloudflare R2, Backblaze B2, WebDAV, SFTP):* Enroll natively via Apache OpenDAL without OS FUSE/rclone mounts.
- **File Transfers & Folder Sync:**
  - *Mobile & Desktop Uploads:* Click Upload to pick real files via your OS file picker; transfers use chunked resumable uploads with BLAKE3 verification and automatic retries.
  - *Desktop Live Folder Sync:* Enable live `Directory.watch` on paired folders to push BLAKE3 deltas automatically while preserving `.umh-versions` snapshots and conflict copies.
  - *Mobile Camera Auto-Backup:* Enable in Mobile Profile to incrementally back up `MediaStore` (Android WorkManager) / `PHAsset` (iOS `BGProcessingTask`) photos with BLAKE3 deduplication.
- **Adaptive Cinema Streaming:** Plays Direct Play / CMAF fMP4 / hardware-accelerated streams with automatic mid-session multi-source replica failover preserving seek position, audio tracks, and subtitles.

## 3. Honest Platform Capabilities
See [docs/PLATFORM_CAPABILITIES.md](docs/PLATFORM_CAPABILITIES.md) for the full per-OS capability matrix, including Android WorkManager (15-min minimum interval, Doze) and iOS `BGProcessingTask` (discretionary OS scheduling) boundaries.
