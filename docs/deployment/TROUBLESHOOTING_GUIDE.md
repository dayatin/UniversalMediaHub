# Universal Media Hub (UMH) — Operations & Troubleshooting Guide

**Document ID:** `UMH-DOC-DEPLOY-03`  
**Milestone:** Stage 2 / Phase 2.6 Completion  
**Version:** 1.0.0  

---

## 1. Connection & Networking Diagnostics

### Issue 1: Client Cannot Discover Host on Local Network (Tier 1 LAN Failover)
- **Symptoms:** App displays `Tier 4 (Blind Relay)` or `Tier 2 (Remote)` instead of `Tier 1 (Direct LAN)` while on the same Wi-Fi router.
- **Root Cause:**
  - Client device is on a guest Wi-Fi network with client isolation enabled.
  - Multicast DNS (mDNS UDP port 5353) is blocked by host firewall or router AP isolation.
- **Resolution:**
  1. Confirm both host and client share the same IP subnet (e.g. `192.168.1.0/24`).
  2. Verify firewall rules allow incoming UDP on port 5353 and TCP on port 8080:
     - Windows: `New-NetFirewallRule -DisplayName "UMH mDNS" -Direction Inbound -Protocol UDP -LocalPort 5353 -Action Allow`
     - Linux (UFW): `sudo ufw allow 5353/udp && sudo ufw allow 8080/tcp`
  3. In Desktop or Mobile Settings, run the interactive **Happy Eyeballs Prober Diagnostic Runner** to inspect candidate latencies in real time.

---

### Issue 2: Direct Remote Connection Fails Behind Symmetric NAT / CGNAT
- **Symptoms:** Port mapping (UPnP/PCP) fails; direct WAN IP is unreachable.
- **Resolution:**
  1. UMH automatically falls back to **Tier 4 (Self-Hosted Blind Relay)**. No manual router configuration is needed if a relay node is configured.
  2. If running your own VPS relay, ensure ports 9090 and 9091 are open to public traffic.

---

## 2. Transcoding & Hardware Acceleration Diagnostics

### Issue 3: "4K CPU Transcode Prohibited" Error During Remote Playback
- **Symptoms:** Video playback fails with error code `CPU_4K_TRANSCODE_PROHIBITED`.
- **Root Cause:**
  - In strict compliance with `NFR-RES-003` and `ADR-006`, UMH prohibits real-time software CPU transcoding of 4K video streams on hosts without dedicated GPU hardware acceleration. This protects the host system from thermal throttling and thread starvation.
- **Resolution:**
  1. Use Direct Play on a client device that natively supports the 4K codec (HEVC/AV1/VP9).
  2. Or enable hardware acceleration on the host (NVIDIA NVENC, Intel QuickSync, AMD AMF, or VAAPI).
  3. Pre-transcode the 4K source to an optimized 1080p edition for remote bandwidth-constrained viewing.

---

### Issue 4: Transcode Scratch Disk Full Alert (`ALT-STM-001`)
- **Symptoms:** Active playback stalls with `ScratchQuotaExceeded`.
- **Root Cause:**
  - Aggregate transcode scratch space exceeded the 4,096 MB disk ceiling (`NFR-RES-004`).
- **Resolution:**
  1. UMH automatically purges segments older than 72 seconds.
  2. To manually flush orphaned transcode cache files:
     - Navigate to **Admin Portal -> Maintenance -> Flush Transcode Cache**.
     - Or restart the daemon: `docker compose restart umh-host`.

---

## 3. Storage & VFS Containment Diagnostics

### Issue 5: Storage Root Shows "Read-Only Locked"
- **Symptoms:** Cannot upload files, create directories, or edit files in a storage root.
- **Root Cause:**
  - Storage root was added with `ReadOnly` access mode or disk free space fell below the emergency 5% threshold (`ALT-STR-001`).
- **Resolution:**
  1. Inspect root status in **Admin Console -> Storage Studio**.
  2. Free up physical disk space on the host drive to release the read-only lock.
