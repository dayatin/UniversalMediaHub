# Universal Media Hub (UMH) — Production Installation & Setup Guide

**Document ID:** `UMH-DOC-DEPLOY-01`  
**Applicability:** Universal Media Hub v1.0.0+  
**Target Audience:** System Administrators, Self-Hosters, and End Users  

---

## 1. Architecture Overview

Universal Media Hub consists of two core layers:
1. **Host Daemon (`umh-host`):** The self-hosted backend that indexes physical storage roots, manages accounts and device pairing, executes hardware-accelerated transcoding via FFmpeg, and exposes REST and WebSocket APIs.
2. **Client Applications:** Cross-platform native Flutter apps for Windows, macOS, Linux, Android Mobile, Android TV, and iOS, plus a lightweight static Web SPA.

---

## 2. Host Daemon Installation

### Method A: Docker & Podman Compose (Recommended)

1. Clone or download the repository:
   ```bash
   git clone https://github.com/universalMediaHub/universalMediaHub.git
   cd universalMediaHub
   ```

2. Configure environment variables in `.env`:
   ```bash
   cp .env.example .env
   # Edit .env to set your UMH_HOST_DATA_DIR and UMH_HOST_STORAGE_DIR
   ```

3. Launch the stack:
   ```bash
   docker compose up -d
   # or with Podman:
   podman compose up -d
   ```

4. Verify service health:
   ```bash
   curl http://localhost:8080/api/v1/health
   # Response: {"status":"healthy","uptime_seconds":...}
   ```

---

### Method B: Linux Bare Metal & Systemd Service

1. Download the latest Linux release binary:
   ```bash
   curl -LO https://github.com/universalMediaHub/universalMediaHub/releases/latest/download/umh-host-linux-x86_64
   chmod +x umh-host-linux-x86_64
   sudo mv umh-host-linux-x86_64 /usr/local/bin/umh-host
   ```

2. Create an unprivileged user and directories:
   ```bash
   sudo useradd -r -s /bin/false umh
   sudo mkdir -p /var/lib/umh /var/log/umh /etc/umh
   sudo chown -R umh:umh /var/lib/umh /var/log/umh /etc/umh
   ```

3. Install systemd service unit `/etc/systemd/system/umh.service`:
   ```ini
   [Unit]
   Description=Universal Media Hub Primary Host
   After=network.target

   [Service]
   Type=simple
   User=umh
   Group=umh
   WorkingDirectory=/var/lib/umh
   ExecStart=/usr/local/bin/umh-host
   Restart=on-failure
   RestartSec=5s
   Environment="UMH_DATA_DIR=/var/lib/umh"
   Environment="UMH_HTTP_PORT=8080"
   Environment="RUST_LOG=info"
   LimitNOFILE=65536

   [Install]
   WantedBy=multi-user.target
   ```

4. Enable and start:
   ```bash
   sudo systemctl daemon-reload
   sudo systemctl enable --now umh
   sudo systemctl status umh
   ```

---

### Method C: Windows Service or Standalone Daemon

1. Download `umh-backend-windows-x86_64.zip` from the release page.
2. Extract `umh-host.exe` and `umh-relay.exe` to `C:\Program Files\Universal Media Hub\`.
3. Launch `umh-host.exe` directly from PowerShell or register as a service using NSSM:
   ```powershell
   nssm install UniversalMediaHub "C:\Program Files\Universal Media Hub\umh-host.exe"
   nssm start UniversalMediaHub
   ```

---

## 3. Initial Bootstrap & First Administrator Setup

To guarantee absolute operational sovereignty without relying on cloud servers (`ADR-011`):
1. Upon first startup, the host creates an ephemeral bootstrap token located at:
   - Linux: `/data/.umh_bootstrap_token` (permissions `0600`)
   - Windows: `%PROGRAMDATA%\UMH\.umh_bootstrap_token`
2. Open your browser and navigate to `http://localhost:8080`.
3. Enter the bootstrap token displayed in the console logs or token file.
4. Set up the primary administrator account (username, master password).
5. The bootstrap token is automatically deleted after the administrator account is created.

---

## 4. Client Application Installation

| Platform | Format | Installation Instructions |
| :--- | :--- | :--- |
| **Windows** | Setup EXE / MSIX | Run `UMH-Desktop-Windows-x64-Setup.exe` and follow wizard steps. |
| **Linux** | AppImage / DEB | Run `chmod +x UMH-Desktop-Linux.AppImage && ./UMH-Desktop-Linux.AppImage` or `sudo dpkg -i universal-media-hub.deb`. |
| **macOS** | DMG | Open `UMH-Desktop-macOS.dmg` and drag `Universal Media Hub.app` into Applications. |
| **Android Mobile** | APK | Sideload `umh-mobile-arm64.apk` or install via Google Play. |
| **Android TV** | Leanback APK | Sideload `umh-tv-leanback.apk` via ADB (`adb install umh-tv-leanback.apk`) or TV App Store. |
| **Web Browser** | Static SPA | Access directly at `http://<host-ip>:8080` from any modern browser. |
