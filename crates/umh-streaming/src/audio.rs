//! Audio Transcode pipeline (`FR-STM-001`, `FR-STM-005`, `ADR-006`).
//!
//! When the client natively supports the video codec (e.g., 4K HEVC) but cannot parse
//! the audio track (e.g., 7.1 TrueHD or DTS-HD on a browser stereo setup), UMH copies
//! the video stream losslessly (`-c:v copy`) and re-encodes/downmixes the audio track
//! to stereo AAC or Opus (`< 5%` host CPU, single core).

#![forbid(unsafe_code)]

use crate::error::{Result, StreamingError};
use crate::supervisor::{
    sanitize_arg, OutputDestination, ProcessConfig, TargetContainer, TranscodeProcessGuard,
};
use async_trait::async_trait;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::sync::RwLock;
use tracing::{debug, info};
use umh_media::taxonomy::{AudioChannels, AudioCodec};

/// Default audio transcode bitrate for stereo AAC (192 kbps).
pub const DEFAULT_AUDIO_TRANSCODE_BITRATE_KBPS: u32 = 192;

/// Options for configuring an audio transcoding session.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioTranscodeOptions {
    /// Absolute path to input media file.
    pub input_path: PathBuf,
    /// Source audio codec identified in container.
    pub source_audio_codec: AudioCodec,
    /// Target audio codec to encode into (default: AAC).
    pub target_audio_codec: AudioCodec,
    /// Target audio channel count / layout (e.g. Stereo 2.0).
    pub target_channels: AudioChannels,
    /// Target audio bitrate in kbps.
    pub audio_bitrate_kbps: u32,
    /// Target container format (e.g. fMP4, MP4, HLS).
    pub target_container: TargetContainer,
    /// Fast keyframe seek start position in seconds.
    pub start_offset_secs: Option<f64>,
    /// Optional playback duration clamp in seconds.
    pub duration_secs: Option<f64>,
    /// Specific video track index to map (default: 0).
    pub video_stream_index: Option<u32>,
    /// Specific audio track index to map (default: 0).
    pub audio_stream_index: Option<u32>,
    /// Output destination (stdout pipe or target file).
    pub output_destination: OutputDestination,
}

impl AudioTranscodeOptions {
    /// Convenience constructor for transcoding audio to stereo AAC over stdout pipe as fragmented MP4.
    pub fn pipe_aac_stereo(input_path: impl Into<PathBuf>, source_codec: AudioCodec) -> Self {
        Self {
            input_path: input_path.into(),
            source_audio_codec: source_codec,
            target_audio_codec: AudioCodec::Aac,
            target_channels: AudioChannels::Stereo,
            audio_bitrate_kbps: DEFAULT_AUDIO_TRANSCODE_BITRATE_KBPS,
            target_container: TargetContainer::Fmp4,
            start_offset_secs: None,
            duration_secs: None,
            video_stream_index: None,
            audio_stream_index: None,
            output_destination: OutputDestination::PipeStdout,
        }
    }

    /// Sets fast keyframe seek start offset.
    pub fn with_start_offset(mut self, offset_secs: f64) -> Self {
        self.start_offset_secs = Some(offset_secs);
        self
    }

    /// Sets playback duration limit.
    pub fn with_duration(mut self, duration_secs: f64) -> Self {
        self.duration_secs = Some(duration_secs);
        self
    }

    /// Sets target audio codec.
    pub fn with_target_codec(mut self, codec: AudioCodec) -> Self {
        self.target_audio_codec = codec;
        self
    }

    /// Sets target audio channel layout.
    pub fn with_channels(mut self, channels: AudioChannels) -> Self {
        self.target_channels = channels;
        self
    }

    /// Sets target audio bitrate in kbps.
    pub fn with_bitrate(mut self, kbps: u32) -> Self {
        self.audio_bitrate_kbps = kbps;
        self
    }
}

/// Abstract runner trait for audio transcoding, allowing deterministic mocking in test environments.
#[async_trait]
pub trait AudioTranscodeCommandRunner: Send + Sync {
    /// Spawns the audio transcode subprocess and returns an RAII TranscodeProcessGuard.
    async fn spawn_audio_transcode(
        &self,
        ffmpeg_path: &Path,
        options: &AudioTranscodeOptions,
        session_id: &str,
    ) -> Result<TranscodeProcessGuard>;
}

/// Production runner executing Tokio FFmpeg child processes without shell interpolation.
#[derive(Debug, Default)]
pub struct ProcessAudioTranscodeRunner;

#[async_trait]
impl AudioTranscodeCommandRunner for ProcessAudioTranscodeRunner {
    async fn spawn_audio_transcode(
        &self,
        ffmpeg_path: &Path,
        options: &AudioTranscodeOptions,
        session_id: &str,
    ) -> Result<TranscodeProcessGuard> {
        let args = build_audio_transcode_args(options)?;

        debug!(
            ffmpeg = %ffmpeg_path.display(),
            session_id = %session_id,
            source_codec = %options.source_audio_codec,
            target_codec = %options.target_audio_codec,
            channels = %options.target_channels,
            "Spawning audio transcode worker"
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
                    "Failed to spawn FFmpeg audio transcode worker: {e}"
                )));
            }
        };

        info!(
            session_id = %session_id,
            codec = %options.target_audio_codec,
            channels = %options.target_channels,
            "Audio transcode worker spawned successfully"
        );

        Ok(TranscodeProcessGuard::new(child, session_id, None))
    }
}

/// Test runner recording commands and returning mock process guards for deterministic verification.
#[derive(Default)]
pub struct MockAudioTranscodeRunner {
    call_count: AtomicUsize,
    last_args: RwLock<Option<Vec<OsString>>>,
    last_session_id: RwLock<Option<String>>,
}

impl MockAudioTranscodeRunner {
    /// Total number of spawn calls invoked.
    pub fn call_count(&self) -> usize {
        self.call_count.load(Ordering::SeqCst)
    }

    /// Arguments from the most recent spawn invocation.
    pub fn last_args(&self) -> Option<Vec<OsString>> {
        self.last_args
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Session ID from the most recent spawn invocation.
    pub fn last_session_id(&self) -> Option<String> {
        self.last_session_id
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

#[async_trait]
impl AudioTranscodeCommandRunner for MockAudioTranscodeRunner {
    async fn spawn_audio_transcode(
        &self,
        _ffmpeg_path: &Path,
        options: &AudioTranscodeOptions,
        session_id: &str,
    ) -> Result<TranscodeProcessGuard> {
        let args = build_audio_transcode_args(options)?;
        self.call_count.fetch_add(1, Ordering::SeqCst);
        *self
            .last_args
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(args);
        *self
            .last_session_id
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(session_id.to_string());

        Ok(TranscodeProcessGuard::mock(session_id, None))
    }
}

/// Builds strictly sanitized argument vector for FFmpeg audio transcoding.
pub fn build_audio_transcode_args(options: &AudioTranscodeOptions) -> Result<Vec<OsString>> {
    // Standard flags for headless daemon execution
    let mut args = vec![
        sanitize_arg("-nostdin")?,
        sanitize_arg("-hide_banner")?,
        sanitize_arg("-loglevel")?,
        sanitize_arg("warning")?,
    ];

    // Fast keyframe seek before input file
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

    // Stage 3 Invariant: Video stream is copied WITHOUT re-encoding
    args.push(sanitize_arg("-c:v")?);
    args.push(sanitize_arg("copy")?);

    // Audio encoder selection
    let encoder_flag = match options.target_audio_codec {
        AudioCodec::Aac => "aac",
        AudioCodec::Opus => "libopus",
        AudioCodec::Mp3 => "libmp3lame",
        AudioCodec::Ac3 => "ac3",
        AudioCodec::Eac3 => "eac3",
        AudioCodec::Flac => "flac",
        _ => "aac",
    };
    args.push(sanitize_arg("-c:a")?);
    args.push(sanitize_arg(encoder_flag)?);

    // Target audio bitrate
    args.push(sanitize_arg("-b:a")?);
    args.push(sanitize_arg(&format!("{}k", options.audio_bitrate_kbps))?);

    // Audio channel downmixing / configuration
    args.push(sanitize_arg("-ac")?);
    args.push(sanitize_arg(&format!(
        "{}",
        options.target_channels.count()
    ))?);

    // Target container format flag
    args.push(sanitize_arg("-f")?);
    args.push(sanitize_arg(options.target_container.ffmpeg_format())?);

    // Movflags for fragmented MP4 streaming or progressive faststart
    if let Some(flags) = options.target_container.movflags() {
        args.push(sanitize_arg("-movflags")?);
        args.push(sanitize_arg(flags)?);
    }

    // Output destination target
    args.push(sanitize_arg(&options.output_destination.as_target_str())?);

    Ok(args)
}

/// Audio transcode pipeline orchestrator managing runner dispatch and configuration.
pub struct AudioTranscodePipeline {
    config: ProcessConfig,
    runner: Arc<dyn AudioTranscodeCommandRunner>,
}

impl AudioTranscodePipeline {
    /// Constructs audio transcode pipeline with standard production configuration.
    pub fn new() -> Self {
        Self {
            config: ProcessConfig::default(),
            runner: Arc::new(ProcessAudioTranscodeRunner),
        }
    }

    /// Constructs audio transcode pipeline with custom runner (e.g. `MockAudioTranscodeRunner`).
    pub fn with_runner(runner: Arc<dyn AudioTranscodeCommandRunner>) -> Self {
        Self {
            config: ProcessConfig::default(),
            runner,
        }
    }

    /// Spawns an audio transcode worker process for the given options and session ID.
    pub async fn start_audio_transcode(
        &self,
        options: &AudioTranscodeOptions,
        session_id: &str,
    ) -> Result<TranscodeProcessGuard> {
        self.runner
            .spawn_audio_transcode(&self.config.ffmpeg_path, options, session_id)
            .await
    }
}

impl Default for AudioTranscodePipeline {
    fn default() -> Self {
        Self::new()
    }
}
