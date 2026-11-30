# Universal Media Hub (UMH) — Platform, Storage Host & Client Capability Matrix
**Document ID:** `UMH-DOC-0.1.4`  
**Stage / Phase / Subphase:** Stage 0 → Phase 0.1 → Subphase 0.1.4  
**Status:** `COMPLETED` (Approved 2026-11-29)  
**Owner:** Principal Architect, Mobile/Desktop/Web/TV Leads, Storage Lead & Media/Streaming Lead  
**Last Updated:** 2026-11-29  

---

## 1. Purpose & Engineering Honesty Mandate

Per the Global Engineering Contract (§2 and §4):
> *"Respect OS-specific filesystem, permissions, lifecycle, background execution and playback restrictions. Never assume unrestricted mobile hosting, a discrete GPU, or identical features on every OS. Document limitations and alternatives."*

This document establishes the authoritative **Platform, Storage Host, and Client Capability Matrix** across all seven supported target environments:
1. **Windows** (Windows 10 21H2+ / Windows 11 x86_64 & ARM64 — *Primary Developer & Reference Baseline*)
2. **Linux** (Ubuntu 22.04+/Debian 12+/Fedora 39+/Arch, glibc/musl x86_64 & aarch64)
3. **macOS** (macOS 13 Ventura+ on Apple Silicon M-series & Intel x86_64)
4. **Android Mobile / Tablet** (Android 10 / API 29+ ARM64 & x86_64)
5. **iOS / iPadOS** (iOS 16+ ARM64)
6. **Web / Admin Browser Client** (Chromium/Chrome/Edge, Firefox, Safari on desktop & mobile browsers)
7. **Android TV / Google TV** (Android TV 10 / API 29+ ARMv7/ARM64/x86_64, 10-foot D-pad UX)

---

## 2. Master Role & Deployment Matrix

| Capability / Role | Windows (10/11) | Linux | macOS (13+) | Android (API 29+) | iOS / iPadOS (16+) | Web Browser (SvelteKit) | Android TV (API 29+) |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Primary Hub Role (`FR-HOST-001`)**<br>*(Authoritative Identity, RBAC, Unified Catalog, Optional Relay)* | **Full Support**<br>(Standalone daemon / Windows Service / Desktop bundled) | **Full Support**<br>(Standalone systemd daemon / Podman container / Desktop bundled) | **Full Support**<br>(LaunchAgent daemon / Desktop bundled) | **Not Recommended / Scoped Out**<br>(OS background kills prevent 24/7 authoritative Hub duty; enrolls as Storage Node + Client) | **Not Supported as Primary Hub**<br>(iOS background execution prevents daemon hosting; enrolls as Foreground Storage Node + Client) | **N/A** (Client & Admin UI serving from a Primary Hub) | **Not Supported as Primary Hub**<br>(Low-power TV appliance; enrolls as Media Client + Optional USB Read-Only Node) |
| **Enrolled Storage Host Node (`FR-HOST-001`, `FR-STR-001`)** | **Full 24/7 Support**<br>(Fixed drives, USB removable, SMB/NFS/WebDAV/S3) | **Full 24/7 Support**<br>(Fixed mounts, udev USB, SMB/NFS/WebDAV/S3) | **Full 24/7 Support**<br>(APFS/HFS+/ExFAT volumes, USB/Thunderbolt, SMB/NFS/WebDAV/S3) | **Scoped Mobile Host**<br>(SAF / scoped folders via Foreground Service notification + Wi-Fi/battery rules) | **Foreground Session Host**<br>(Security-scoped bookmark folders served while app is open/active; explicit `Sleeping` state when suspended) | **N/A**<br>(Browser sandbox cannot host persistent background filesystems; supports uploads/downloads) | **Optional Attached-USB Read-Only Host**<br>(Can expose explicitly authorized USB media while TV is awake; disabled by default) |
| **Self-Hosted Relay Service (`FR-NET-005`)** | **Full Support** | **Full Support** *(Primary recommended VPS/container target)* | **Full Support** | **Not Supported** | **Not Supported** | **N/A** | **Not Supported** |
| **Full Media & File Client (`FR-CLI-001..005`)** | **Full Support**<br>(Flutter Desktop + Web) | **Full Support**<br>(Flutter Desktop + Web) | **Full Support**<br>(Flutter Desktop + Web) | **Full Support**<br>(Flutter Mobile) | **Full Support**<br>(Flutter Mobile) | **Full Support**<br>(SvelteKit Web App) | **Media & Library Client**<br>(10-foot D-pad UI; full streaming; no complex multi-window file authoring) |
| **Storage Studio & Admin Console (`FR-STR-002`, `FR-ADM-001`)** | **Full Support**<br>(Native Flutter Desktop & SvelteKit Web) | **Full Support**<br>(Native Flutter Desktop & SvelteKit Web) | **Full Support**<br>(Native Flutter Desktop & SvelteKit Web) | **Full Support**<br>(Manage mobile roots & remote hosts) | **Full Support**<br>(Manage picked folders & remote hosts) | **Full Support**<br>(Primary Admin & Storage Studio interface) | **Read-Only Status & Pairing**<br>(Admin tasks delegated to Web/Mobile/Desktop via QR link) |

---

## 3. Storage, Filesystem & OS Lifecycle Capability Matrix

| Storage & OS Dimension | Windows | Linux | macOS | Android | iOS / iPadOS | Web Browser | Android TV |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Volume & Drive Discovery API (`FR-STR-001`)** | Win32 `GetLogicalDrives`, `GetVolumeInformationW`, WMI / SetupAPI removable flags | `/proc/mounts`, `sysfs` (`/sys/block`), `statvfs`, `udev` removable/USB attributes | `NSFileManager` / `DiskArbitration` / `statfs` (`/Volumes/*`) | Android Storage Access Framework (SAF `ACTION_OPEN_DOCUMENT_TREE`), `StorageManager` volumes | `UIDocumentPickerViewController` (folder picking) + Security-Scoped Bookmarks & `PHPhotoLibrary` (opt-in) | Remote API views of enrolled host drives (no local raw disk enumeration) | SAF / `StorageManager` for attached USB thumb/hard drives |
| **Filesystem Watchers (`FR-STR-008`)** | `ReadDirectoryChangesW` (via `notify` crate) + incremental scan fallback | `inotify` / `fanotify` (via `notify` crate) + bounded watch descriptor limits | `FSEvents` (via `notify` crate) | `FileObserver` on direct paths where permitted; periodic/on-resume delta scan for SAF trees | Periodic / on-app-foreground delta scan of security-scoped bookmark trees | WebSocket push events from Host watchers | Periodic / on-mount scan for attached USB |
| **Path & Symlink Containment (`FR-STR-003/004`)** | Canonicalization (`std::fs::canonicalize` / Win32 final path), block `\\?\` escapes, NTFS junctions, reparse points & reserved names (`CON`, `NUL`, `AUX`) | `openat2` (`RESOLVE_BENEATH` / `RESOLVE_NO_SYMLINKS` on Linux 5.6+) + canonical root prefix verification | Canonical path resolution + `O_NOFOLLOW` / `realpath` boundary verification | SAF URI tree containment (`DocumentFile` hierarchy validation; cannot traverse above granted tree URI) | Security-scoped URL containment (`startAccessingSecurityScopedResource` + canonical subpath check) | Server-enforced on every API call | SAF / canonical path verification |
| **Background Execution & Power Constraints (`FR-HOST-002`, `FR-STR-011`)** | Runs as background Windows Service or tray daemon; supports Wake-on-LAN / prevent-idle-sleep while streaming | Runs as `systemd` service or user daemon; `systemd-inhibit` optional during active transcode/stream | Runs as `LaunchAgent`; `IOPMAssertionCreateWithName` prevents sleep during active stream/transfer | Requires persistent **Foreground Service Notification** (`connectedDevice` / `mediaPlayback` / `dataSync` types) + optional battery optimization exemption prompt | **Strict OS Limit:** `BGProcessingTask` gives only minutes; hosting is **Foreground / Active-Session Only** (optional keep-screen-awake toggle during large transfers) | Tab lifecycle bound; background uploads use resumable chunks (`FR-FIL-004`) | App active while watching; enters standby with TV HDMI-CEC power off |
| **Network Storage Adapters (`FR-STR-010`)** | Native OS mounts (`\\server\share`) + built-in UMH user-space adapters (SMB/NFS/WebDAV/S3) | Kernel mounts (`cifs`/`nfs`) + built-in UMH user-space adapters (SMB/NFS/WebDAV/S3) | OS mounts (`/Volumes`) + built-in UMH user-space adapters (SMB/NFS/WebDAV/S3) | Consumes network storage via Primary Hub / Desktop Host (or direct WebDAV/S3 in client) | Consumes network storage via Primary Hub / Desktop Host (or direct WebDAV/S3 in client) | Configured & browsed via Host APIs | Consumes via Primary Hub / Desktop Host |

---

## 4. Playback Engines, Codecs & Hardware Transcoding Matrix

### 4.1 Client Playback Engine & Direct Play Support (`FR-STM-001`, `FR-CLI-002..005`)

| Platform | Primary Playback Engine | Native Direct Play Containers & Video Codecs | Native Audio & Passthrough | Subtitle Rendering Capabilities | When Host Remux / Transcode is Triggered |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Android Mobile & Tablet** | **AndroidX Media3 (ExoPlayer)** | `MP4`, `MKV`, `WebM`, `TS`, `HLS (fMP4/TS)`; H.264/AVC, H.265/HEVC, VP9, AV1 (device hardware dependent) | AAC, MP3, Opus, FLAC, Vorbis, AC-3/E-AC-3 (device/HDMI dependent) | Native WebVTT, SRT, TTML; client-side ASS/SSA renderer or host burn-in option | Unsupported high-bit-depth/profile codec on older SoCs, or low WAN bandwidth requiring ABR bit-rate reduction. |
| **iOS & iPadOS** | **Apple AVPlayer** (with optional `media_kit`/libmpv fallback evaluated in `0.2.4`) | `MP4`, `MOV`, `M4V`, `HLS (fMP4/TS)`; H.264/AVC, H.265/HEVC (hardware HDR10/Dolby Vision on supported devices) | AAC, ALAC, MP3, FLAC, AC-3/E-AC-3 | Native WebVTT / HLS text tracks; SRT converted on-the-fly to WebVTT by host (`FR-STM-006`) | **MKV/AVI containers** (require fast zero-video-copy **Remux** to HLS `fMP4` if H.264/HEVC, or transcode if VP9/AV1 on unsupported iOS hardware). |
| **Windows, Linux & macOS Desktop** | **libmpv (`media_kit`)** or justified native desktop engine (validated in `0.2.4`) | **Near-Universal Direct Play:** `MKV`, `MP4`, `AVI`, `MOV`, `WebM`, `FLAC`, `OGG`; H.264, HEVC, VP9, AV1, MPEG-2, VC-1 | AAC, FLAC, Opus, MP3, AC-3, E-AC-3, DTS, TrueHD (with optional WASAPI/ALSA/CoreAudio HDMI passthrough) | Full native SRT, WebVTT, **ASS/SSA (full styling/fonts)**, and PGS/VobSub bitmap rendering | Almost never on LAN (Direct Play preferred); HLS ABR transcode used only on constrained WAN/Relay bandwidth. |
| **Web Browser (SvelteKit)** | **HTML5 `<video>` + `hls.js`** (MSE) / Native Safari HLS | `MP4`, `WebM`, `HLS (fMP4/TS)`; H.264/AVC universally; HEVC/VP9/AV1 checked dynamically via `MediaCapabilities` / `canPlayType` | AAC, MP3, Opus, FLAC (stereo browser output) | Native WebVTT (`<track>`) + custom JS overlay for styled subtitles; host converts SRT → WebVTT | **MKV containers** or multi-channel AC-3/DTS audio incompatible with browser MSE trigger **Remux** or **Audio Transcode** (`FR-STM-001`). |
| **Android TV** | **AndroidX Media3 (ExoPlayer for TV)** | `MP4`, `MKV`, `WebM`, `TS`, `HLS`; H.264, HEVC (4K HDR10/HLG/Dolby Vision hardware decode), VP9, AV1 | AAC, PCM, AC-3, E-AC-3, DTS, TrueHD (HDMI eARC/ARC audio passthrough supported via Media3 `AudioCapabilities`) | Native Media3 `SubtitleView` (SRT, WebVTT, TTML, CEA-608/708) + host burn-in option for complex image/ASS subs | Only when TV SoC lacks a specific codec (e.g., 10-bit AVC / Hi10p or legacy DivX) or over bandwidth-constrained remote links. |

---

### 4.2 Host Hardware Acceleration & Mandatory CPU Fallback Matrix (`FR-STM-004`, `NFR-RES-003`)

| Host OS | Supported GPU Acceleration APIs (Probed at Startup) | Mandatory CPU Fallback (Always Available) | Host Transcoding Capability Policy |
| :--- | :--- | :--- | :--- |
| **Windows (10/11)** | 1. **Intel QSV** (`h264_qsv`, `hevc_qsv`)<br>2. **NVIDIA NVENC/NVDEC** (`h264_nvenc`, `hevc_nvenc`)<br>3. **AMD AMF** (`h264_amf`, `hevc_amf`)<br>4. **D3D11VA / DXVA2** hardware decode | **`libx264` / `libx265` / `aac`** (bounded threads & concurrency limits per `NFR-RES-003`) | Full video/audio transcode, remux, and Direct Play supported. *Reference developer baseline assumes CPU fallback works with zero discrete GPU.* |
| **Linux** | 1. **VA-API** (`h264_vaapi`, `hevc_vaapi` for Intel/AMD)<br>2. **Intel QSV** (via `libvpl`/`libmfx`)<br>3. **NVIDIA NVENC/NVDEC** | **`libx264` / `libx265` / `aac`** | Full video/audio transcode, remux, and Direct Play supported (including `/dev/dri` passthrough in Podman containers). |
| **macOS** | **Apple VideoToolbox** (`h264_videotoolbox`, `hevc_videotoolbox`) | **`libx264` / `libx265` / `aac`** | Full hardware-accelerated video/audio transcode on Apple Silicon & Intel Macs, plus CPU fallback. |
| **Android (Mobile Host)** | **Direct Play & Lightweight Remux/Audio Only** *(Video transcoding on mobile battery/thermals is disabled by default)* | Optional lightweight audio/subtitle conversion only | When an Android phone hosts a file (`UC-08`), it serves **Direct Play** (HTTP `206` range stream). If a remote client requires heavy video transcoding, the Primary Hub can optionally proxy-transcode the stream if online, or the client requests Direct Play. |
| **iOS (Foreground Host)** | **Direct Play Only** | None (iOS App Store & thermal/memory limits prohibit bundling background `ffmpeg` video transcoders) | Serves **Direct Play** (`206 Partial Content`) for authorized files while active. |

---

## 5. Networking, Discovery & Security Credential Matrix

| Capability | Windows | Linux | macOS | Android | iOS / iPadOS | Web Browser | Android TV |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Tier 1: Local LAN mDNS/DNS-SD (`FR-NET-002`)** | Built-in UDP multicast mDNS (`mdns-sd` Rust crate) + Windows firewall rule prompt | Built-in UDP multicast mDNS (`mdns-sd` / Avahi compatible) | Built-in Bonjour / `NSNetService` / `mdns-sd` | Android `NsdManager` / `MulticastLock` | iOS `NWBrowser` / Bonjour (`NSLocalNetworkUsageDescription` permission prompt) | Discovers via connected Hub API (browsers cannot send raw UDP mDNS packets directly) | Android `NsdManager` + QR/Short-Code Pairing (`FR-IAM-006`) |
| **Tier 2: Direct Remote TLS 1.3 (`FR-NET-003`)** | Full Support (`rustls`) | Full Support (`rustls`) | Full Support (`rustls`) | Full Support | Full Support | Full Support (Browser HTTPS/WSS) | Full Support |
| **Tier 3: Encrypted Overlay (`FR-NET-004`)** | Detects WireGuard / Tailscale virtual adapters & routes directly | Detects `wg0` / `tailscale0` interfaces & routes directly | Detects `utun*` WireGuard / Tailscale interfaces | Uses OS-level WireGuard / Tailscale VPN tunnel transparently | Uses iOS NetworkExtension VPN (WireGuard / Tailscale app) transparently | Transparently uses client OS WireGuard/Tailscale routing | Uses Android TV WireGuard / Tailscale VPN app if installed, or falls back to Tier 4 Relay |
| **Tier 4: Self-Hosted Secure Relay (`FR-NET-005`)** | Full Host & Client Support | Full Host & Client Support | Full Host & Client Support | Full Client & Mobile Host Support | Full Client & Foreground Host Support | Full Client Support (WebSocket/HTTPS Relay transport) | Full Client Support |
| **Secure Credential Storage (`FR-CLI-006`)** | Windows Credential Manager / DPAPI | Secret Service API (`libsecret` / GNOME Keyring / KWallet) + AEAD encrypted fallback keystore | macOS Keychain Services | Android Keystore (`EncryptedSharedPreferences` / hardware-backed keys) | iOS Keychain (`kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`) | `HttpOnly`, `Secure`, `SameSite=Strict` session cookies + WebCrypto in-memory tokens | Android Keystore |

---

## 6. Documented Platform Limitations & Mitigations Summary

To prevent false marketing claims or unexpected runtime failures, the following OS-imposed limitations and UMH architectural mitigations are locked into the baseline:

1. **iOS Background Hosting Restriction (`AMB-04`, `FR-STR-011`):**
   - *OS Limitation:* iOS suspends apps shortly after backgrounding and forbids long-running listening sockets in the background.
   - *UMH Mitigation:* iOS devices act as full clients at all times and as **Foreground / Active-Session Storage Hosts** while the app is open on screen (with an optional "Keep Awake While Sharing" toggle). When backgrounded, the iOS host sends an immediate WebSocket goodbye packet (or times out within `≤ 10s` per `NFR-REL-002`) so other devices display `iOS Host Sleeping (Open UMH on iPhone to access)` instead of broken links.
2. **Android Background Execution & Scoped Storage (`FR-STR-011`):**
   - *OS Limitation:* Android 10+ enforces Scoped Storage (SAF) and terminates background services without a visible user notification.
   - *UMH Mitigation:* When Android folder hosting is enabled, UMH runs an explicit Android **Foreground Service** with a persistent notification (`"UMH Storage Host Active — Tap to Pause/Stop"`), uses SAF `takePersistableUriPermission` for authorized folder trees, and respects user toggles for *"Host on Wi-Fi Only"* and *"Pause Hosting Below 20% Battery"*.
3. **Mobile Host Video Transcoding Thermal/Battery Constraint:**
   - *OS Limitation:* Software video transcoding on a phone rapidly drains battery and triggers thermal throttling.
   - *UMH Mitigation:* Mobile hosts serve files via **Direct Play** (`206` byte-range streaming). If a client requires transcoding of a file stored on a mobile host, the Primary Desktop/Server Hub can stream and transcode on behalf of the mobile node if reachable, or the client uses a universal software decoder (e.g., Desktop `libmpv` / Android `Media3`).
4. **Web Browser Filesystem & Codec Sandbox (`FR-CLI-004`, `FR-STM-001`):**
   - *Browser Limitation:* Web browsers cannot act as background storage hosts, cannot send raw mDNS packets, and lack native MKV/DTS/TrueHD decoding in standard HTML5 `<video>`.
   - *UMH Mitigation:* The SvelteKit Web App acts as a full client and **Storage Studio** controller (browsing and configuring drives on enrolled hosts via the Host API) and relies on the host's low-CPU **Direct Stream / Remux** (`MKV` → `HLS fMP4`) or **Audio Transcode** when playing non-browser-native containers.
5. **Windows 11 Developer Host Without Discrete GPU (`NFR-RES-001..005`):**
   - *Hardware Constraint:* Development and baseline hosting run on a Windows 11 system with 16 GB RAM, ≤30 GB Podman storage budget, and no discrete GPU assumed.
   - *UMH Mitigation:* Prioritizes **Direct Play** and **Remux** first (`FR-STM-001`), detects integrated Intel QSV / AMD AMF if present (`FR-STM-004`), and enforces bounded software CPU fallback (`libx264` fast presets, capped thread/job concurrency per `NFR-RES-003`).
