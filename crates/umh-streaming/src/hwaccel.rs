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
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, info};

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
}

/// Production probe runner executing lightweight synthetic FFmpeg micro-transcodes.
#[derive(Debug, Default)]
pub struct ProcessHwAccelProbeRunner;

#[async_trait]
impl HwAccelProbeRunner for ProcessHwAccelProbeRunner {
    async fn test_encoder(&self, ffmpeg_path: &Path, encoder_name: &str) -> bool {
        debug!(encoder = %encoder_name, "Probing hardware encoder availability");

        let mut cmd = tokio::process::Command::new(ffmpeg_path);
        cmd.args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "quiet",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=0.2:size=320x240:rate=30",
            "-c:v",
            encoder_name,
            "-f",
            "null",
            "-",
        ]);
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
        info!("Scanning host for hardware-accelerated video encoders...");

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

        // CPU fallback is always appended as ultimate zero-downtime safety net
        available.push(HwAccelType::CpuFallback);

        let preferred = *available.first().unwrap_or(&HwAccelType::CpuFallback);
        let has_gpu_acceleration = preferred.is_hardware();
        let max_concurrency = preferred.recommended_concurrency_ceiling();

        info!(
            preferred = preferred.as_str(),
            has_gpu = has_gpu_acceleration,
            max_concurrency = max_concurrency,
            "Hardware acceleration scan completed"
        );

        HwAccelCapabilities {
            preferred,
            available_engines: available,
            has_gpu_acceleration,
            max_concurrency,
        }
    }
}

impl Default for HwAccelDetector {
    fn default() -> Self {
        Self::new()
    }
}
