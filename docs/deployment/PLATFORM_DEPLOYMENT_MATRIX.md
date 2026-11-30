# Universal Media Hub (UMH) — Platform Deployment & Compatibility Matrix

**Document ID:** `UMH-DOC-DEPLOY-02`  
**Milestone:** Stage 2 / Phase 2.6 Completion  
**Version:** 1.0.0  

---

## 1. Supported Operating Systems & Runtimes

| Target | Architecture | Min OS Version | Runtime Engine | Packaging Format | Hardware Acceleration |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Windows Desktop** | `x86_64` | Windows 10 (1809+) | Flutter Desktop / Win32 | Inno Setup EXE, MSIX | D3D11VA, NVENC, QSV, AMF |
| **Linux Desktop** | `x86_64`, `aarch64` | Ubuntu 20.04+, Debian 11+, Fedora 36+ | Flutter Desktop / GTK 3 | AppImage, DEB | VA-API, VDPAU, NVENC |
| **macOS Desktop** | `x86_64`, `arm64` (Universal) | macOS 11.0 Big Sur+ | Flutter Desktop / Cocoa | DMG, .app | VideoToolbox, Metal |
| **Android Mobile** | `arm64-v8a`, `armeabi-v7a`, `x86_64` | Android 8.0 (API 26+) | Flutter Mobile / SurfaceTexture | APK, AAB | Media3 / ExoPlayer Surface |
| **Android TV** | `arm64-v8a`, `armeabi-v7a` | Android TV 9.0 (API 28+) | Flutter TV / 5-Way D-Pad | Leanback APK | Media3 / ExoPlayer Surface |
| **iOS / iPadOS** | `arm64` | iOS 15.0+ | Flutter iOS / Metal | IPA, Archive | AVPlayer, VideoToolbox |
| **Host Daemon** | `x86_64`, `aarch64` | Linux 5.10+, Win 10+, macOS 12+ | Rust Native Binary | ELF, PE, Mach-O, OCI Image | Subprocess FFmpeg HWAccels |
| **Web Client** | `Wasm` / `ES2022` | Chrome 100+, Safari 15+, Firefox 100+, Edge 100+ | SvelteKit 2 SPA | Static HTML/JS/CSS | MSE / WebGL / H.264 / AV1 |

---

## 2. Default Network Ports & Firewalls

| Port | Protocol | Component | Purpose | Firewall Scope |
| :--- | :--- | :--- | :--- | :--- |
| **8080** | TCP / HTTP | `umh-host` | REST API, Web SPA, WebSocket Telemetry | LAN & Reverse Proxy |
| **8443** | TCP / HTTPS | `umh-host` | Direct TLS Remote Streaming & Admin | WAN / UPnP Port Forward |
| **5353** | UDP | `mDNS` | Local Subnet Peer Discovery (`_umh._tcp`) | Local Subnet (LAN) Only |
| **9090** | TCP / TLS | `services/relay` | Standalone Blind Relay Control Channel | Relay Host (Public VPS) |
| **9091** | TCP / Raw | `services/relay` | Standalone Blind Relay E2E Data Pipe | Relay Host (Public VPS) |

---

## 3. Storage & Resource Ceilings Enforced

| Parameter | Host Daemon Limit | Client Apps Limit | Regulatory Reference |
| :--- | :--- | :--- | :--- |
| **Idle Memory (RSS)** | $\le 80\text{ MB}$ | $\le 120\text{ MB}$ | `NFR-RES-001` |
| **Active Memory (RSS)** | $\le 250\text{ MB}$ (1 transcode), $\le 1.5\text{ GB}$ ceiling | $\le 350\text{ MB}$ (4K playback) | `NFR-RES-001` |
| **Background CPU Usage** | $\le 50\%$ aggregate cores | $\le 5\%$ during background sync | `NFR-RES-003` |
| **Transcode Scratch Quota** | $\le 4,096\text{ MB}$ host aggregate | $\le 500\text{ MB}$ local cache | `NFR-RES-004` |
| **Max Concurrent Transcodes** | 2 concurrent sessions | N/A | `NFR-RES-001`, `ADR-006` |
| **4K CPU Transcoding** | Strictly prohibited on CPU-only hosts | N/A | `ADR-006` |
