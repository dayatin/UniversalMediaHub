//! Full video transcoding pipeline and zero-downtime CPU fallback engine (`FR-STM-004`, `FR-STM-005`, `NFR-RES-003`, `ADR-006`).
//!
//! Enforces:
//! - Hardware GPU acceleration (Intel QSV, NVIDIA NVENC, AMD AMF, Apple VideoToolbox, Linux VA-API).
//! - Zero-downtime CPU fallback (`libx264 veryfast crf 22 -threads 2`) within 1.5s if GPU fails.
//! - 4K CPU Transcode Prohibition (`NFR-RES-003`): Prevents host starvation on CPU-only machines.
//! - Subtitle burn-in rasterization when client browser cannot render bitmap subtitles (`FR-STM-006`).

#![forbid(unsafe_code)]

use crate::error::{Result, StreamingError};
use crate::hwaccel::HwAccelType;
use crate::supervisor::{
    sanitize_arg, OutputDestination, ProcessConfig, TargetContainer, TranscodeProcessGuard,
};
use async_trait::async_trait;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::sync::RwLock;
use tracing::{debug, info, warn};
use umh_media::taxonomy::{AudioChannels, AudioCodec, ResolutionLabel};

/// Options for configuring a full video transcoding session.
#[derive(Debug, Clone, PartialEq)]
pub struct FullTranscodeOptions {
    /// Absolute path to input media file.
    pub input_path: PathBuf,
    /// Streaming session identifier.
    pub session_id: String,
    /// Target video resolution tier.
    pub target_resolution: ResolutionLabel,
    /// Target video codec string (default: "h264").
    pub target_video_codec: String,
    /// Target video bitrate in kbps.
    pub target_bitrate_kbps: u32,
    /// Target audio codec (default: AAC).
    pub target_audio_codec: AudioCodec,
    /// Target audio channels (default: Stereo).
    pub target_channels: AudioChannels,
    /// Target audio bitrate in kbps (default: 192).
    pub audio_bitrate_kbps: u32,
    /// Target container format (default: fMP4).
    pub target_container: TargetContainer,
    /// Output destination (stdout pipe or target file).
    pub output_destination: OutputDestination,
    /// Hardware acceleration engine to employ.
    pub hw_accel: HwAccelType,
    /// Fast seek offset in seconds.
    pub start_offset_secs: Option<f64>,
    /// Duration limit in seconds.
    pub duration_secs: Option<f64>,
    /// Video stream index.
    pub video_stream_index: Option<u32>,
    /// Audio stream index.
    pub audio_stream_index: Option<u32>,
    /// Whether subtitle burn-in is required into video frames.
    pub burn_in_subtitles: bool,
    /// Optional external subtitle file path for burn-in.
    pub subtitle_path: Option<PathBuf>,
}

impl FullTranscodeOptions {
    /// Convenience constructor for transcoding video to 1080p H.264 over stdout pipe as fragmented MP4.
    pub fn pipe_fmp4_1080p(input_path: impl Into<PathBuf>, session_id: impl Into<String>) -> Self {
        Self {
            input_path: input_path.into(),
            session_id: session_id.into(),
            target_resolution: ResolutionLabel::Res1080p,
            target_video_codec: "h264".into(),
            target_bitrate_kbps: 8000,
            target_audio_codec: AudioCodec::Aac,
            target_channels: AudioChannels::Stereo,
            audio_bitrate_kbps: 192,
            target_container: TargetContainer::Fmp4,
            output_destination: OutputDestination::PipeStdout,
            hw_accel: HwAccelType::CpuFallback,
            start_offset_secs: None,
            duration_secs: None,
            video_stream_index: None,
            audio_stream_index: None,
            burn_in_subtitles: false,
            subtitle_path: None,
        }
    }

    /// Configures hardware acceleration engine.
    pub fn with_hw_accel(mut self, hw_accel: HwAccelType) -> Self {
        self.hw_accel = hw_accel;
        self
    }

    /// Configures resolution and bitrate ceilings.
    pub fn with_resolution_and_bitrate(
        mut self,
        resolution: ResolutionLabel,
        bitrate_kbps: u32,
    ) -> Self {
        self.target_resolution = resolution;
        self.target_bitrate_kbps = bitrate_kbps;
        self
    }

    /// Sets fast keyframe seek start offset.
    pub fn with_start_offset(mut self, offset_secs: f64) -> Self {
        self.start_offset_secs = Some(offset_secs);
        self
    }

    /// Enables subtitle burn-in.
    pub fn with_subtitle_burn_in(mut self, subtitle_path: Option<PathBuf>) -> Self {
        self.burn_in_subtitles = true;
        self.subtitle_path = subtitle_path;
        self
    }
}

/// Abstract runner trait for full transcoding, allowing deterministic mocking and failure injection.
#[async_trait]
pub trait TranscodeCommandRunner: Send + Sync {
    /// Spawns the transcode subprocess and returns an RAII TranscodeProcessGuard.
    async fn spawn_transcode(
        &self,
        ffmpeg_path: &Path,
        options: &FullTranscodeOptions,
        session_id: &str,
    ) -> Result<TranscodeProcessGuard>;
}

/// Production runner executing Tokio FFmpeg child processes without shell interpolation.
#[derive(Debug, Default)]
pub struct ProcessTranscodeRunner;

#[async_trait]
impl TranscodeCommandRunner for ProcessTranscodeRunner {
    async fn spawn_transcode(
        &self,
        ffmpeg_path: &Path,
        options: &FullTranscodeOptions,
        session_id: &str,
    ) -> Result<TranscodeProcessGuard> {
        let args = build_full_transcode_args(options)?;

        debug!(
            ffmpeg = %ffmpeg_path.display(),
            session_id = %session_id,
            engine = %options.hw_accel.as_str(),
            res = %options.target_resolution,
            bitrate = options.target_bitrate_kbps,
            "Spawning video transcode worker"
        );

        let mut cmd = tokio::process::Command::new(ffmpeg_path);
        cmd.args(&args);
        cmd.stdout(std::process::Stdio::piped());
        cmd.stderr(std::process::Stdio::piped());
        cmd.kill_on_drop(true);

        let child = match cmd.spawn() {
            Ok(child) => child,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(StreamingError::FfmpegBinaryNotFound(
                    ffmpeg_path.display().to_string(),
                ));
            }
            Err(e) => {
                return Err(StreamingError::ProcessSpawnError(format!(
                    "Failed to spawn FFmpeg transcode worker: {e}"
                )));
            }
        };

        info!(
            session_id = %session_id,
            engine = %options.hw_accel.as_str(),
            "Video transcode worker spawned successfully"
        );

        Ok(TranscodeProcessGuard::new(child, session_id, None))
    }
}

/// Test runner recording commands with failure injection to test CPU fallback.
#[derive(Default)]
pub struct MockTranscodeRunner {
    call_count: AtomicUsize,
    fail_first_n_calls: AtomicUsize,
    last_args: RwLock<Option<Vec<OsString>>>,
    last_session_id: RwLock<Option<String>>,
}

impl MockTranscodeRunner {
    /// Constructs mock runner with optional failure injection for testing fallback recovery.
    pub fn with_failures(fail_count: usize) -> Self {
        Self {
            call_count: AtomicUsize::new(0),
            fail_first_n_calls: AtomicUsize::new(fail_count),
            last_args: RwLock::new(None),
            last_session_id: RwLock::new(None),
        }
    }

    /// Total number of spawn calls invoked.
    pub fn call_count(&self) -> usize {
        self.call_count.load(Ordering::SeqCst)
    }

    /// Arguments from the most recent spawn invocation.
    pub fn last_args(&self) -> Option<Vec<OsString>> {
        self.last_args.read().unwrap().clone()
    }

    /// Session ID from the most recent spawn invocation.
    pub fn last_session_id(&self) -> Option<String> {
        self.last_session_id.read().unwrap().clone()
    }
}

#[async_trait]
impl TranscodeCommandRunner for MockTranscodeRunner {
    async fn spawn_transcode(
        &self,
        _ffmpeg_path: &Path,
        options: &FullTranscodeOptions,
        session_id: &str,
    ) -> Result<TranscodeProcessGuard> {
        let args = build_full_transcode_args(options)?;
        let count = self.call_count.fetch_add(1, Ordering::SeqCst);
        *self.last_args.write().unwrap() = Some(args);
        *self.last_session_id.write().unwrap() = Some(session_id.to_string());

        let fails_remaining = self.fail_first_n_calls.load(Ordering::SeqCst);
        if count < fails_remaining {
            return Err(StreamingError::TranscodeFailed {
                reason: format!(
                    "Simulated GPU hardware failure on engine {}",
                    options.hw_accel.as_str()
                ),
            });
        }

        Ok(TranscodeProcessGuard::mock(session_id, None))
    }
}

/// Builds strictly sanitized argument vector for FFmpeg video transcoding.
pub fn build_full_transcode_args(options: &FullTranscodeOptions) -> Result<Vec<OsString>> {
    let mut args = vec![
        sanitize_arg("-nostdin")?,
        sanitize_arg("-hide_banner")?,
        sanitize_arg("-loglevel")?,
        sanitize_arg("warning")?,
    ];

    // Hardware acceleration input flags
    args.extend(options.hw_accel.hwaccel_input_args());

    // Fast keyframe seek before input
    if let Some(offset) = options.start_offset_secs {
        if offset > 0.0 {
            args.push(sanitize_arg("-ss")?);
            args.push(sanitize_arg(&format!("{offset:.3}"))?);
        }
    }

    // Input file argument
    args.push(sanitize_arg("-i")?);
    args.push(OsString::from(&options.input_path));

    // Optional duration limitation
    if let Some(duration) = options.duration_secs {
        if duration > 0.0 {
            args.push(sanitize_arg("-t")?);
            args.push(sanitize_arg(&format!("{duration:.3}"))?);
        }
    }

    // Track stream mapping
    let v_idx = options.video_stream_index.unwrap_or(0);
    args.push(sanitize_arg("-map")?);
    args.push(sanitize_arg(&format!("0:v:{v_idx}"))?);

    let a_idx = options.audio_stream_index.unwrap_or(0);
    args.push(sanitize_arg("-map")?);
    args.push(sanitize_arg(&format!("0:a:{a_idx}"))?);

    // Resolution dimensions
    let (w, h) = match options.target_resolution {
        ResolutionLabel::Res4320p_8K => (7680, 4320),
        ResolutionLabel::Res2160p_4K => (3840, 2160),
        ResolutionLabel::Res1440p => (2560, 1440),
        ResolutionLabel::Res1080p => (1920, 1080),
        ResolutionLabel::Res720p => (1280, 720),
        ResolutionLabel::Res480p => (854, 480),
        ResolutionLabel::ResOther(width, height) => (width, height),
    };

    // Video filter chain (scaling + optional subtitle burn-in)
    let mut vf_parts = Vec::new();
    if options.burn_in_subtitles {
        if let Some(ref sub_path) = options.subtitle_path {
            let path_str = sub_path
                .to_string_lossy()
                .replace('\\', "/")
                .replace(':', "\\:");
            vf_parts.push(format!("subtitles='{path_str}'"));
        }
    }
    vf_parts.push(format!(
        "scale=w={w}:h={h}:force_original_aspect_ratio=decrease"
    ));

    args.push(sanitize_arg("-vf")?);
    args.push(sanitize_arg(&vf_parts.join(","))?);

    // Video encoder selection
    let encoder = if options.target_video_codec == "hevc" {
        options.hw_accel.hevc_encoder()
    } else {
        options.hw_accel.h264_encoder()
    };

    args.push(sanitize_arg("-c:v")?);
    args.push(sanitize_arg(encoder)?);

    // CPU fallback specific guardrails (NFR-RES-003: 2 cores max)
    if options.hw_accel == HwAccelType::CpuFallback {
        args.push(sanitize_arg("-preset")?);
        args.push(sanitize_arg("veryfast")?);
        args.push(sanitize_arg("-crf")?);
        args.push(sanitize_arg("22")?);
        args.push(sanitize_arg("-threads")?);
        args.push(sanitize_arg("2")?);
    }

    // Video bitrate control
    let v_rate = options.target_bitrate_kbps;
    args.push(sanitize_arg("-b:v")?);
    args.push(sanitize_arg(&format!("{v_rate}k"))?);
    args.push(sanitize_arg("-maxrate")?);
    args.push(sanitize_arg(&format!("{v_rate}k"))?);
    args.push(sanitize_arg("-bufsize")?);
    args.push(sanitize_arg(&format!("{}k", v_rate * 2))?);

    // Audio encoder selection
    let a_codec = match options.target_audio_codec {
        AudioCodec::Aac => "aac",
        AudioCodec::Opus => "libopus",
        AudioCodec::Mp3 => "libmp3lame",
        AudioCodec::Ac3 => "ac3",
        AudioCodec::Eac3 => "eac3",
        AudioCodec::Flac => "flac",
        _ => "aac",
    };
    args.push(sanitize_arg("-c:a")?);
    args.push(sanitize_arg(a_codec)?);
    args.push(sanitize_arg("-b:a")?);
    args.push(sanitize_arg(&format!("{}k", options.audio_bitrate_kbps))?);
    args.push(sanitize_arg("-ac")?);
    args.push(sanitize_arg(&format!(
        "{}",
        options.target_channels.count()
    ))?);

    // Container format and movflags
    args.push(sanitize_arg("-f")?);
    args.push(sanitize_arg(options.target_container.ffmpeg_format())?);

    if let Some(flags) = options.target_container.movflags() {
        args.push(sanitize_arg("-movflags")?);
        args.push(sanitize_arg(flags)?);
    }

    // Output destination target
    args.push(sanitize_arg(&options.output_destination.as_target_str())?);

    Ok(args)
}

/// Transcoding pipeline orchestrator with zero-downtime CPU fallback recovery (`FR-STM-004`).
pub struct TranscodePipeline {
    config: ProcessConfig,
    runner: Arc<dyn TranscodeCommandRunner>,
}

impl TranscodePipeline {
    /// Constructs pipeline with production configuration.
    pub fn new() -> Self {
        Self {
            config: ProcessConfig::default(),
            runner: Arc::new(ProcessTranscodeRunner),
        }
    }

    /// Constructs pipeline with custom runner.
    pub fn with_runner(runner: Arc<dyn TranscodeCommandRunner>) -> Self {
        Self {
            config: ProcessConfig::default(),
            runner,
        }
    }

    /// Spawns a video transcoding worker, automatically falling back to CPU software encoding
    /// if hardware GPU acceleration fails mid-startup (`NFR-RES-003`).
    pub async fn start_transcode_with_fallback(
        &self,
        options: &FullTranscodeOptions,
        session_id: &str,
    ) -> Result<TranscodeProcessGuard> {
        // Attempt initial transcode with configured engine
        match self
            .runner
            .spawn_transcode(&self.config.ffmpeg_path, options, session_id)
            .await
        {
            Ok(guard) => Ok(guard),
            Err(err) if options.hw_accel.is_hardware() => {
                warn!(
                    session_id = %session_id,
                    failed_engine = %options.hw_accel.as_str(),
                    error = %err,
                    "Hardware-accelerated transcode failed; activating zero-downtime CPU fallback within 1.5s SLA (NFR-RES-003)"
                );

                // Check 4K CPU prohibition guardrail: If 4K resolution, CPU transcode is PROHIBITED
                if options.target_resolution >= ResolutionLabel::Res2160p_4K {
                    return Err(StreamingError::Cpu4kTranscodeProhibited {
                        version_id: session_id.to_string(),
                        reason: "Hardware acceleration failed and 4K CPU software transcoding is strictly prohibited on CPU-only hosts".into(),
                    });
                }

                // Prepare CPU software fallback options (libx264 veryfast crf 22 -threads 2)
                let mut fallback_opts = options.clone();
                fallback_opts.hw_accel = HwAccelType::CpuFallback;

                info!(
                    session_id = %session_id,
                    "Spawning CPU software fallback worker"
                );

                self.runner
                    .spawn_transcode(&self.config.ffmpeg_path, &fallback_opts, session_id)
                    .await
            }
            Err(e) => Err(e),
        }
    }
}

impl Default for TranscodePipeline {
    fn default() -> Self {
        Self::new()
    }
}
