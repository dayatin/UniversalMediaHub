# Universal Media Hub (UMH) — Community Frequently Asked Questions (FAQ)

---

## 1. General Architecture & Philosophy

### Q: What is Universal Media Hub (UMH)?
**A:** UMH is an enterprise-grade, production-hardened, self-hosted personal media streaming and universal remote file-access platform. It combines rich media playback (movies, series, music) with full universal remote file management (Storage Studio), cryptographic zero-trust device pairing, sandboxed WebAssembly extensions, and automated self-healing.

### Q: How does UMH differ from Plex, Emby, or Jellyfin?
**A:**
- **Zero Cloud Dependence:** UMH does not require third-party cloud accounts, external auth servers, or proprietary relay proxies. Your hardware is the only authority.
- **Universal Remote File Access:** In addition to streaming media, UMH provides Storage Studio — complete remote file browsing, chunked resumable transfers, versioning, and cold archiving across multi-disk storage pools.
- **Microkernel & Sandboxed Plugins:** Plugins run in Wasmtime WebAssembly sandboxes with capability manifests and fuel limits, preventing malicious or buggy plugins from compromising your host system.
- **Local-First & Offline Resilience:** Hubs and clients communicate directly on LANs via zero-PII mDNS, remaining 100% operational during internet outages.

---

## 2. Hardware, OS & Deployment

### Q: What operating systems are supported for hosting?
**A:** UMH Host daemons run natively on:
- **Windows:** Windows 10 / 11 (64-bit) as a native executable or Windows Service.
- **Linux:** Debian, Ubuntu, Fedora, Arch, Alpine, etc., as a native binary, systemd service, or rootless Podman/Docker container.
- **macOS:** macOS 13+ (Ventura, Sonoma, Sequoia) on Apple Silicon and Intel.

### Q: What are the minimum hardware requirements?
**A:**
- **Minimum:** 2 CPU cores, 2 GB RAM, 500 MB disk space (for Direct Play and audio streaming).
- **Recommended for Transcoding:** 4+ CPU cores, 8 GB+ RAM, hardware acceleration GPU (Intel QSV, NVIDIA NVENC, Apple VideoToolbox, or AMD AMF), and dedicated NVMe SSD for transcode scratch buffering.

### Q: Can I run UMH in Docker or Podman?
**A:** Yes! Official rootless container definitions and `docker-compose.yml` are provided in [`docker/docker-compose.yml`](file:///g:/universalMediaHub/docker/docker-compose.yml). The containers execute under unprivileged UIDs (`10001:10001` for Host, `10002:10002` for Relay).

---

## 3. Storage, Media & Playback

### Q: Can I configure multiple storage roots across different drives?
**A:** Yes. UMH allows configuring multiple independent Storage Roots across internal NVMe drives, SATA SSDs, external USB enclosures, and network shares (NFS/SMB). Each root operates with isolated containment boundaries and independent health telemetry.

### Q: What happens if an external drive is unplugged while UMH is running?
**A:** UMH handles hot-plug events gracefully. The Storage Root transitions to `Offline` status within 3 seconds. Active streaming sessions reading from other roots continue uninterrupted. When reconnected, UMH automatically detects the volume and restores it to `Mounted` status.

### Q: How does the playback decision cascade work?
**A:** When a client requests playback, UMH evaluates capabilities in 4 sequential stages to minimize server CPU and preserve source quality:
1. **Stage 1 (Direct Play):** Client natively supports container and codecs. File streamed with zero transcoding.
2. **Stage 2 (Direct Stream / Remux):** Audio and video codecs are supported, but container requires remuxing (e.g. MKV $\rightarrow$ MP4/HLS). Minimal CPU (~1-2%).
3. **Stage 3 (Audio Transcode):** Video is supported directly, but audio requires downmixing (e.g. TrueHD 7.1 $\rightarrow$ AAC stereo). Low CPU (~3-5%).
4. **Stage 4 (Full Transcode):** Video codec is unsupported or bitrate exceeds client bandwidth. Transcoded via hardware acceleration ladder or CPU fallback.

---

## 4. Remote Connectivity & Security

### Q: How do I access UMH remotely without exposing my home IP or port forwarding?
**A:** UMH includes a built-in 4-tier hybrid connection orchestrator. If Direct LAN and Direct Remote (UPnP) are unavailable, UMH seamlessly routes traffic through an Encrypted Overlay or your private, self-hosted blind Relay daemon (`umh-relay`). Relay traffic is end-to-end encrypted with zero knowledge.

### Q: How do devices pair with the Hub?
**A:** Devices pair via a cryptographically secure 7-step handshake using QR codes or 8-character human-friendly short codes. All pairing exchanges are signed with Ed25519 keys, bound to device fingerprints, and protected by an automated 3-strike lockout defense.

---

## 5. Extensibility & Plugins

### Q: How do I install plugins?
**A:** WebAssembly plugins consist of a `.wasm` binary and a declarative `plugin.manifest.json`. You can validate, hash, and install plugins using the Developer CLI:
```bash
umh-cli plugin validate --manifest plugin.manifest.json --wasm plugin.wasm
```
Plugins declare explicit capabilities (e.g. `media:read_metadata`, `network:outbound:api.example.com`). Undeclared actions are denied by the host sandbox.
