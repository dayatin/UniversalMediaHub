# Universal Media Hub (UMH v2.0) — Performance, Scalability & Cloud Quota Benchmarks

## 1. Reproducible Benchmark Harness
All measurements below were collected directly on a Windows x86_64 workstation running the reproducible `--release` Rust benchmark suite:

```powershell
cargo test -p umh-files --test performance_benchmark_suite --release -- --nocapture --test-threads=1
```

Source: [crates/umh-files/tests/performance_benchmark_suite.rs](crates/umh-files/tests/performance_benchmark_suite.rs)

---

## 2. Observed `--release` Measurements

| Benchmark | Workload | Observed Result | Latency / Budget |
| :--- | :--- | :--- | :--- |
| **BLAKE3 Integrity Hashing** | 16 MiB contiguous buffer | **5,179.0 MiB/s** | 3.09 ms |
| **Unified Transfer Engine** | 8 MiB chunked `read_range` (256 KiB chunks) + streaming BLAKE3 verification (`OpenDalBackend` Memory) | **706.9 MiB/s** | 11.32 ms |
| **SQLite WAL Mesh Metadata Indexing** | 500 `logical_files` + 500 `physical_replicas` upserts (`MeshMetadataRepository`, migration `0011`) | **8,503 files/sec** | 58.80 ms total |
| **SQLite Replica Lookup** | 100 indexed `list_replicas_for_file` queries | **41.5 µs / query** | ~24,096 queries/sec |
| **Cloudflare Free-Tier Household Model** | 10 active mesh devices (5m heartbeat + 10m cursor poll + 200 pairing/signaling bursts) | **4,520 req/day** | **4%** of 100,000 req/day Workers Free Tier |

---

## 3. Architecture Performance & Constrained-Device Controls
- **Zero-Transcode Direct Play First:** 4-stage streaming matrix (`crates/umh-streaming`) + CMAF/fMP4 + WebCodecs probe avoids CPU transcoding whenever the client natively decodes HEVC/AV1/H.264.
- **CPU 4K Transcode Prohibition & GPU Auto-Probe:** Startup GPU probe (`NVENC`, `QSV`, `VA-API`, `VideoToolbox`) automatically prevents runaway 4K software transcoding on low-power NAS/SBC hosts (`NFR-RES-003`).
- **Memory-Bounded Mobile Camera Backup:** `PhotoBackupNotifier.scanAndBackupNativeCameraRoll` reads and hashes one `MediaStore`/`PHAsset` item at a time rather than loading the entire camera roll into RAM, and respects `MAX_SINGLE_ASSET_BYTES` and WorkManager / `BGProcessingTask` battery & Wi-Fi constraints.
- **Token-Bucket Bandwidth Throttling:** `BandwidthLimiter` (Rust) and `BandwidthTokenBucket` (Dart) prevent background delta syncs or bulk uploads from saturating home uplinks or starving live video streams.
- **Cloud Quota Guardrail & Graceful Degradation:** `apps/cf-discovery` tracks daily D1/KV/Worker quota usage and returns `429 Too Many Requests` with `Retry-After` and `offline_fallback` before exhausting Free-Tier allowances, falling back seamlessly to LAN mDNS, Tailscale MagicDNS, or local `/umh-config.json`.
