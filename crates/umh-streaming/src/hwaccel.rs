//! Hardware acceleration detection pipeline and GPU/CPU capability matrix (`FR-STM-004`, `NFR-RES-003`, `ADR-006`).
//!
//! Detects and ranks hardware acceleration engines:
//! Intel QSV -> NVIDIA NVENC -> AMD AMF -> Apple VideoToolbox -> Linux VA-API -> Zero-Downtime CPU Fallback.
//!
//! Concurrency limits per Section 5 of Streaming Architecture:
//! - GPU Hardware: 4-8 concurrent streams.
//! - CPU Fallback: 1-2 concurrent streams (4K transcoding strictly prohibited).

#![forbid(unsafe_code)]

use crate::supervisor::sanitize_arg;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::{debug, info};

/// Default Linux VA-API DRM render node used when `UMH_VAAPI_DEVICE` is unset.
pub const DEFAULT_VAAPI_DEVICE: &str = "/dev/dri/renderD128";

/// Resolves the Linux VA-API render device from `UMH_VAAPI_DEVICE` or defaults to [`DEFAULT_VAAPI_DEVICE`].
pub fn resolved_vaapi_device() -> String {
    std::env::var("UMH_VAAPI_DEVICE")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty() && !v.contains('\0'))
        .unwrap_or_else(|| DEFAULT_VAAPI_DEVICE.to_string())
}

/// Resolves the FFmpeg binary path from `UMH_FFMPEG_PATH` or defaults to `"ffmpeg"`.
pub fn resolved_ffmpeg_path(override_path: Option<&Path>) -> PathBuf {
    if let Some(path) = override_path {
        return path.to_path_buf();
    }
    std::env::var("UMH_FFMPEG_PATH")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty() && !v.contains('\0'))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("ffmpeg"))
}

/// Supported HDR to SDR tone-mapping curves applied during SDR transcoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ToneMappingAlgorithm {
    /// Hable filmic curve (balanced highlight roll-off, default).
    #[default]
    Hable,
    /// Mobius smooth transition curve preserving shadow/midtone contrast.
    Mobius,
    /// Reinhard global luminance compression curve.
    Reinhard,
    /// ITU-R BT.2390 EETF perception-based roll-off curve.
    Bt2390,
    /// Hard clip at target peak luminance.
    Clip,
}

impl ToneMappingAlgorithm {
    /// Returns the FFmpeg `tonemap` filter algorithm name.
    pub fn as_ffmpeg_str(&self) -> &'static str {
        match self {
            Self::Hable => "hable",
            Self::Mobius => "mobius",
            Self::Reinhard => "reinhard",
            Self::Bt2390 => "bt2390",
            Self::Clip => "clip",
        }
    }
}

/// Supported hardware acceleration and software encoding engines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HwAccelType {
    /// Intel Quick Sync Video (QSV).
    IntelQsv,
    /// NVIDIA NVENC.
    NvidiaNvenc,
    /// AMD Advanced Media Framework (AMF).
    AmdAmf,
    /// Apple VideoToolbox (macOS/iOS).
    AppleVideoToolbox,
    /// Linux Video Acceleration API (VA-API).
    LinuxVaapi,
    /// Zero-downtime CPU software fallback (libx264/libx265, veryfast, crf 22).
    CpuFallback,
}

impl HwAccelType {
    /// UI and logging display label.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::IntelQsv => "Intel QSV",
            Self::NvidiaNvenc => "NVIDIA NVENC",
            Self::AmdAmf => "AMD AMF",
            Self::AppleVideoToolbox => "Apple VideoToolbox",
            Self::LinuxVaapi => "Linux VA-API",
            Self::CpuFallback => "CPU Software Fallback",
        }
    }

    /// Whether this engine utilizes dedicated GPU silicon rather than host CPU.
    pub fn is_hardware(&self) -> bool {
        !matches!(self, Self::CpuFallback)
    }

    /// FFmpeg H.264 video encoder flag (`-c:v`).
    pub fn h264_encoder(&self) -> &'static str {
        match self {
            Self::IntelQsv => "h264_qsv",
            Self::NvidiaNvenc => "h264_nvenc",
            Self::AmdAmf => "h264_amf",
            Self::AppleVideoToolbox => "h264_videotoolbox",
            Self::LinuxVaapi => "h264_vaapi",
            Self::CpuFallback => "libx264",
        }
    }

    /// FFmpeg HEVC / H.265 video encoder flag (`-c:v`).
    pub fn hevc_encoder(&self) -> &'static str {
        match self {
            Self::IntelQsv => "hevc_qsv",
            Self::NvidiaNvenc => "hevc_nvenc",
            Self::AmdAmf => "hevc_amf",
            Self::AppleVideoToolbox => "hevc_videotoolbox",
            Self::LinuxVaapi => "hevc_vaapi",
            Self::CpuFallback => "libx265",
        }
    }

    /// Maximum safe concurrent transcoding sessions recommended for this engine.
    pub fn recommended_concurrency_ceiling(&self) -> usize {
        match self {
            Self::CpuFallback => 2, // Bounded to 1-2 streams to prevent CPU starvation (NFR-RES-003)
            _ => 6,                 // GPU acceleration supports 4-8 concurrent streams
        }
    }

    /// Global hardware acceleration flags to insert before input (`-hwaccel`).
    pub fn hwaccel_input_args(&self) -> Vec<OsString> {
        match self {
            Self::IntelQsv => vec![
                sanitize_arg("-hwaccel").unwrap(),
                sanitize_arg("qsv").unwrap(),
            ],
            Self::NvidiaNvenc => vec![
                sanitize_arg("-hwaccel").unwrap(),
                sanitize_arg("cuda").unwrap(),
            ],
            Self::AppleVideoToolbox => vec![
                sanitize_arg("-hwaccel").unwrap(),
                sanitize_arg("videotoolbox").unwrap(),
            ],
            Self::LinuxVaapi => vec![
                sanitize_arg("-hwaccel").unwrap(),
                sanitize_arg("vaapi").unwrap(),
            ],
            Self::AmdAmf | Self::CpuFallback => vec![],
        }
    }
}

/// Discovered hardware acceleration capabilities of the host system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HwAccelCapabilities {
    /// Preferred hardware acceleration engine (or CPU fallback).
    pub preferred: HwAccelType,
    /// All discovered functional acceleration engines in preference order.
    pub available_engines: Vec<HwAccelType>,
    /// Whether host possesses any working GPU hardware acceleration.
    pub has_gpu_acceleration: bool,
    /// Maximum recommended concurrent transcode streams.
    pub max_concurrency: usize,
}

impl HwAccelCapabilities {
    /// Constructs default CPU-only capability set.
    pub fn cpu_only() -> Self {
        Self {
            preferred: HwAccelType::CpuFallback,
            available_engines: vec![HwAccelType::CpuFallback],
            has_gpu_acceleration: false,
            max_concurrency: 2,
        }
    }
}

/// Abstract runner trait for probing hardware acceleration encoders.
#[async_trait]
pub trait HwAccelProbeRunner: Send + Sync {
    /// Executes a synthetic micro-transcode against the target encoder, returning whether it succeeded.
    async fn test_encoder(&self, ffmpeg_path: &Path, encoder_name: &str) -> bool;

    /// Checks whether the FFmpeg build includes HDR->SDR `zscale`/`tonemap` filters.
    async fn supports_tonemap(&self, ffmpeg_path: &Path) -> bool {
        let _ = ffmpeg_path;
        true
    }
}

/// Production probe runner executing lightweight synthetic FFmpeg micro-transcodes.
#[derive(Debug, Default)]
pub struct ProcessHwAccelProbeRunner;

#[async_trait]
impl HwAccelProbeRunner for ProcessHwAccelProbeRunner {
    async fn test_encoder(&self, ffmpeg_path: &Path, encoder_name: &str) -> bool {
        debug!(encoder = %encoder_name, "Probing hardware encoder availability");

        let is_vaapi = encoder_name.ends_with("_vaapi");
        let vaapi_device = resolved_vaapi_device();
        if is_vaapi && !tokio::fs::try_exists(&vaapi_device).await.unwrap_or(false) {
            return false;
        }

        let mut cmd = tokio::process::Command::new(ffmpeg_path);
        cmd.args(["-nostdin", "-hide_banner", "-loglevel", "quiet"]);
        if is_vaapi {
            cmd.args(["-vaapi_device", &vaapi_device]);
        }
        cmd.args([
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=0.2:size=320x240:rate=30",
        ]);
        if is_vaapi {
            cmd.args(["-vf", "format=nv12,hwupload"]);
        }
        cmd.args(["-c:v", encoder_name, "-f", "null", "-"]);
        cmd.stdout(std::process::Stdio::null());
        cmd.stderr(std::process::Stdio::null());
        cmd.kill_on_drop(true);

        let child = match cmd.spawn() {
            Ok(c) => c,
            Err(_) => return false,
        };

        // Enforce 3-second probe timeout to prevent hanging on misconfigured drivers
        match tokio::time::timeout(Duration::from_secs(3), child.wait_with_output()).await {
            Ok(Ok(output)) => output.status.success(),
            _ => false,
        }
    }

    async fn supports_tonemap(&self, ffmpeg_path: &Path) -> bool {
        let mut cmd = tokio::process::Command::new(ffmpeg_path);
        cmd.args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "quiet",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=64x64:d=0.1",
            "-vf",
            "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p",
            "-f",
            "null",
            "-",
        ]);
        cmd.stdout(std::process::Stdio::null());
        cmd.stderr(std::process::Stdio::null());
        cmd.kill_on_drop(true);

        let Ok(child) = cmd.spawn() else {
            return false;
        };
        match tokio::time::timeout(Duration::from_secs(3), child.wait_with_output()).await {
            Ok(Ok(output)) => output.status.success(),
            _ => false,
        }
    }
}

/// Test probe runner simulating hardware encoder availability without invoking real binaries.
pub struct MockHwAccelProbeRunner {
    available_encoders: HashSet<String>,
}

impl MockHwAccelProbeRunner {
    /// Constructs a mock runner with an explicit set of working encoder names.
    pub fn new(working_encoders: &[&str]) -> Self {
        let mut available_encoders = HashSet::new();
        for enc in working_encoders {
            available_encoders.insert(enc.to_string());
        }
        Self { available_encoders }
    }

    /// Mock simulating an environment with NVIDIA NVENC available.
    pub fn with_nvenc() -> Self {
        Self::new(&["h264_nvenc", "hevc_nvenc", "libx264"])
    }

    /// Mock simulating an environment with Intel QSV available.
    pub fn with_qsv() -> Self {
        Self::new(&["h264_qsv", "hevc_qsv", "libx264"])
    }

    /// Mock simulating a CPU-only environment (no GPU hardware acceleration).
    pub fn cpu_only() -> Self {
        Self::new(&["libx264", "libx265"])
    }
}

#[async_trait]
impl HwAccelProbeRunner for MockHwAccelProbeRunner {
    async fn test_encoder(&self, _ffmpeg_path: &Path, encoder_name: &str) -> bool {
        self.available_encoders.contains(encoder_name)
    }
}

/// Structured startup GPU & HDR tone-mapping diagnostics produced at host boot (`Subphase 4.2.2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupGpuProbeReport {
    /// Discovered GPU & fallback capabilities.
    pub capabilities: HwAccelCapabilities,
    /// Whether `zscale` + `tonemap` HDR->SDR filter chain is functional.
    pub tonemap_supported: bool,
    /// FFmpeg binary path probed during startup.
    pub ffmpeg_path: PathBuf,
    /// Configured Linux VA-API render device path.
    pub vaapi_device: String,
    /// Total probe elapsed duration in milliseconds.
    pub probe_duration_ms: u64,
}

impl StartupGpuProbeReport {
    /// Human-readable one-line summary suitable for startup telemetry logs.
    pub fn boot_summary(&self) -> String {
        format!(
            "engine={} h264={} gpu={} max_concurrent={} hdr_tonemap={} duration_ms={}",
            self.capabilities.preferred.as_str(),
            self.capabilities.preferred.h264_encoder(),
            self.capabilities.has_gpu_acceleration,
            self.capabilities.max_concurrency,
            self.tonemap_supported,
            self.probe_duration_ms
        )
    }
}

/// Detector scanning host system for functional hardware acceleration encoders.
pub struct HwAccelDetector {
    runner: Arc<dyn HwAccelProbeRunner>,
}

impl HwAccelDetector {
    /// Constructs detector with production subprocess probe runner.
    pub fn new() -> Self {
        Self {
            runner: Arc::new(ProcessHwAccelProbeRunner),
        }
    }

    /// Constructs detector with custom runner (e.g. `MockHwAccelProbeRunner`).
    pub fn with_runner(runner: Arc<dyn HwAccelProbeRunner>) -> Self {
        Self { runner }
    }

    /// Probes hardware acceleration encoders in priority order and returns capabilities.
    pub async fn detect(&self, ffmpeg_path: &Path) -> HwAccelCapabilities {
        self.probe_startup(ffmpeg_path).await.capabilities
    }

    /// Runs full startup GPU + HDR tone-mapping auto-probe (`Subphase 4.2.2`).
    pub async fn probe_startup(&self, ffmpeg_path: &Path) -> StartupGpuProbeReport {
        let started = Instant::now();
        info!(
            ffmpeg = %ffmpeg_path.display(),
            "Scanning host for hardware-accelerated video encoders..."
        );

        // Preference order per Section 5 of Streaming Architecture
        let candidates = [
            HwAccelType::IntelQsv,
            HwAccelType::NvidiaNvenc,
            HwAccelType::AmdAmf,
            HwAccelType::AppleVideoToolbox,
            HwAccelType::LinuxVaapi,
        ];

        let mut available = Vec::new();

        for candidate in candidates {
            let encoder = candidate.h264_encoder();
            if self.runner.test_encoder(ffmpeg_path, encoder).await {
                info!(
                    engine = candidate.as_str(),
                    encoder = encoder,
                    "Hardware-accelerated encoder detected and verified"
                );
                available.push(candidate);
            }
        }

        // CPU fallback (libx264) is always appended as ultimate zero-downtime safety net
        available.push(HwAccelType::CpuFallback);

        let preferred = *available.first().unwrap_or(&HwAccelType::CpuFallback);
        let has_gpu_acceleration = preferred.is_hardware();
        let max_concurrency = preferred.recommended_concurrency_ceiling();
        let tonemap_supported = self.runner.supports_tonemap(ffmpeg_path).await;
        let probe_duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

        let capabilities = HwAccelCapabilities {
            preferred,
            available_engines: available,
            has_gpu_acceleration,
            max_concurrency,
        };

        let report = StartupGpuProbeReport {
            capabilities,
            tonemap_supported,
            ffmpeg_path: ffmpeg_path.to_path_buf(),
            vaapi_device: resolved_vaapi_device(),
            probe_duration_ms,
        };

        info!(summary = %report.boot_summary(), "Hardware acceleration startup scan completed");
        report
    }

    /// Resolves `UMH_FFMPEG_PATH` (or default `"ffmpeg"`) and executes the boot probe.
    pub async fn probe_for_boot(ffmpeg_override: Option<&Path>) -> StartupGpuProbeReport {
        let resolved = resolved_ffmpeg_path(ffmpeg_override);
        Self::new().probe_startup(&resolved).await
    }
}

impl Default for HwAccelDetector {
    fn default() -> Self {
        Self::new()
    }
}
