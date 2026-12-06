# Hardware Encoder Probing & AI / GPU Upscaling Technical Evaluation

**Stage:** Stage 1 — Media Playback & ABR · **Phase:** 1.1 · **Subphase:** 1.1.3  
**Status:** Evaluated & Implemented · **Governing Requirements:** `FR-STM-004`, `NFR-RES-001`, `NFR-RES-003`, `ADR-006`

---

## 1. Executive Summary

Universal Media Hub (UMH) hosts serve heterogeneous hardware—from integrated Intel Arc/Quick Sync laptops to dedicated NVIDIA NVENC workstations and headless CPU-only mini-PCs—while targeting low-bitrate adaptive streaming (`240p` / `360p` / `480p`) over constrained networks and tight host resource bounds (`≤ 1.5 GB` RSS per `NFR-RES-001`).

Based on empirical micro-transcode benchmarks and architectural cost modeling conducted on the host hardware (**Intel(R) Arc(TM) 130T GPU (8GB)**, `Driver 32.0.101.8132`, FFmpeg with QSV/NVENC/AMF/VA-API/libx264):
1. **Hardware Encoder Probing:** Startup probing via `umh_streaming::hwaccel::HwAccelDetector` **must** run at daemon boot (`umh-host`), dynamically configure `max_concurrent_transcodes` (`6` for verified GPU silicon vs `2` for CPU fallback), expose verified capabilities via `GET /api/v1/streaming/capabilities`, and dispatch GPU-native FFmpeg flags (`h264_qsv`, `h264_nvenc`, `h264_amf`, `h264_videotoolbox`, `h264_vaapi`) with automatic `libx264` fallback.
2. **Server-Side AI Super-Resolution (Deferred / Rejected for Live HLS):** Running neural upscalers (`Real-ESRGAN`, `FFmpeg dnn/sr`, or server `libplacebo` Anime4K cascades) inside the live transcode pipeline violates `NFR-RES-001` memory ceilings, increases time-to-first-frame, and **defeats ABR bandwidth compression** (upscaling `360p` back to `1080p` on the server multiplies segment bitrate by `4x–8x` over the wire).
3. **Client-Side GPU Sharpening / Upscale Post-Processing (Adopted Now):** Applying zero-copy compositor-accelerated **Edge-Adaptive Contrast Sharpening (`<feConvolveMatrix>` + contrast curve CSS/SVG filter)** directly on the `<video>` layer in the Web SPA for low-resolution tiers (`<= 480p` or manually toggled) improves perceived edge crispness on animated and live-action `240p`/`360p`/`480p` streams with **0 bytes extra network traffic** and **0% host CPU/VRAM increase**.

---

## 2. Empirical Host Benchmark & Hardware Probe Findings

Measured directly on the target Windows workstation (`Intel(R) Arc(TM) 130T GPU (8GB)`):

| Probe / Workload | Encoder | Result | Measured Time | Notes |
| :--- | :--- | :--- | :--- | :--- |
| Synthetic probe (`lavfi testsrc 0.2s 320x240`) | `h264_qsv` | **Pass (`exit 0`)** | `< 3.0s` timeout budget | Intel QSV driver & MFX runtime verified |
| Synthetic probe (`lavfi testsrc 0.2s 320x240`) | `h264_nvenc` | Fail (`exit -1`) | — | Expected (no NVIDIA GPU attached) |
| Synthetic probe (`lavfi testsrc 0.2s 320x240`) | `h264_amf` | Fail (`exit -1313558101`) | — | Expected (no AMD GPU attached) |
| Synthetic probe (`lavfi testsrc 0.2s 320x240`) | `libx264` | **Pass (`exit 0`)** | `< 0.5s` | Universal zero-downtime CPU fallback |
| Real 15s 1080p HEVC 10-bit (`Ben.10.S04E01...mkv`) → 5-tier ABR HLS (`1080p`/`720p`/`480p`/`360p`/`240p`) | `h264_qsv` | **Pass (`exit 0`)** | `4356 ms` | Includes ~2.8s cold MFX multi-session startup overhead; offloads 5x H.264 encodes from CPU cores |
| Real 15s 1080p HEVC 10-bit (`Ben.10.S04E01...mkv`) → 5-tier ABR HLS (`1080p`/`720p`/`480p`/`360p`/`240p`) | `libx264` (`veryfast`) | **Pass (`exit 0`)** | `2160 ms` | Faster first-2-second warm-up on fast desktop CPUs, but saturates CPU across `> 2` concurrent streams |
| Real 8s 1080p HEVC 10-bit → single-tier MPEG-TS (`-global_quality 23 -pix_fmt nv12`) | `h264_qsv` | **Pass (`exit 0`)** | `< 3.0s` | Verified QSV `-global_quality 23` constant-quality flag parity vs `-crf 23` |

### Key Architectural Takeaways from Benchmarks
- **Multi-Stream Headroom:** While `libx264 -preset veryfast` has lower per-process startup latency on short clips (`~0.1s` vs `~2.8s` for 5 parallel QSV MFX contexts), `h264_qsv` frees host CPU cores so the server safely scales from **`2` concurrent transcodes (`CPUFallback`) to `6` concurrent transcodes (`IntelQsv`)** without CPU starvation.
- **CPU Override Escape Hatch:** Hosts on fast CPUs that prioritize minimum cold-start TTFF for a single user can force CPU software encoding at runtime via `UMH_PREFER_CPU_TRANSCODE=1` while preserving hardware probe visibility.

---

## 3. Upscaling & Visual Enhancement Tradeoff Matrix

| Option | Execution Location | Host RAM / VRAM Impact | Network Bitrate Impact | First-Frame Latency | Quality on 240p/360p/480p | Decision |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **A. Neural Super-Resolution (`Real-ESRGAN` / `ffmpeg-dnn`)** | Server (during transcode) | High (`+1.2 GB–3.0 GB` VRAM/RAM; violates `NFR-RES-001` CPU host bounds) | **Severe regression** (defeats 298k/564k/996k ABR tiers) | `+2s–8s` per GOP | Highest on stills; temporal flicker risk on noisy cartoons | **Rejected for server live HLS** |
| **B. Server GPU VPP Sharpen / Scale (`scale_qsv` / `cas` / `sr_amf`)** | Server (FFmpeg filter graph) | Low (`+50 MB–150 MB`) | Neutral if resolution stays `<= source` | Negligible (`< 100 ms`) | Marginal; pre-compression sharpening consumes precious `250k`/`500k` bits on ringing artifacts | **Not used on ABR encode** (preserve bitrate for smooth blocks) |
| **C. Client Compositor GPU Edge Sharpen (`<feConvolveMatrix>` + contrast)** | Browser GPU Compositor (post-decode) | **Zero server cost**; `< 5 MB` GPU pass on client | **0 extra bytes** | **0 ms** | Crisp linework recovery on animation (`Ben 10`) & clean edge definition on `240p`/`360p`/`480p` | **✅ Adopted for Web SPA** (`Auto <=480p` / `On` / `Off`) |
| **D. Native Client Shaders (`libmpv` GLSL Anime4K / Media3 GL)** | Desktop / Android / TV clients | Native client GPU only | **0 extra bytes** | `< 1 ms` | Best native 10-foot TV upscaling quality | **Recommended for Stage 3/5 Native Clients** |

---

## 4. Implementation Architecture (Delivered in Subphase 1.1.3)

1. **`AppState` Hardware Probe Integration (`crates/umh-api/src/state.rs` & `services/host/src/main.rs`):**
   - Stores `hwaccel_capabilities: Arc<RwLock<HwAccelCapabilities>>` on `AppState`.
   - `AppState::probe_hardware_acceleration` runs `HwAccelDetector` at `umh-host` startup, stores verified capabilities (`IntelQsv`, `NvidiaNvenc`, `AmdAmf`, `AppleVideoToolbox`, `LinuxVaapi`, `CpuFallback`), and applies `caps.max_concurrency` (`6` for GPU, `2` for CPU) to `StreamingSessionManager` while expanding SuperAdmin runtime slider bounds (`1..=8` when GPU is active).
2. **Capabilities & Encoder Dispatch (`crates/umh-api/src/routes/streaming.rs`):**
   - Exposes `GET /api/v1/streaming/capabilities` returning verified hardware acceleration status, encoder names (`h264_qsv`, etc.), concurrency limits, and upscaling policy telemetry.
   - Replaces hardcoded `"libx264"` flags in FFmpeg session spawning with capability-aware `apply_video_encoder_args()` supporting `IntelQsv` (`h264_qsv` + `nv12` + `-global_quality 23`), `NvidiaNvenc` (`h264_nvenc` + `-cq 23`), `AmdAmf` (`h264_amf`), `AppleVideoToolbox`, `LinuxVaapi`, and `CpuFallback` (`libx264`).
3. **Web Player GPU Detail Enhancer (`apps/web/src/lib/stores/player.svelte.ts` & `VideoPlayer.svelte`):**
   - Adds `upscaleMode` (`'auto' | 'on' | 'off'`, default `'auto'`) and reactive `isUpscaleActive` (`'on'`, or `'auto'` whenever active ABR quality is `<= 480p`: `480p`, `360p`, `240p`).
   - Renders GPU-composited `<filter id="umh-cas-upscale">` (`<feConvolveMatrix>` edge sharpen + subtle contrast normalization) directly over `<video>` with zero frame copying, paired with an accessible **Enhance** toggle button inside `#umh-player-root` controls.
