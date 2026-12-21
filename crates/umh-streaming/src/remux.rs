//! Direct Stream container remuxer pipeline (`FR-STM-001`, `FR-STM-005`, `ADR-006`).
//!
//! When client natively supports video and audio codecs but cannot parse the container
//! (e.g., Safari requesting an MKV container containing H.264 + AAC), UMH losslessly
//! repackages the streams into fragmented MP4 (fMP4) or HLS without re-encoding.
//!
//! Execution efficiency: $< 2\%$ host CPU utilization.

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

/// Options for configuring a container remuxing session.
#[derive(Debug, Clone, PartialEq)]
pub struct RemuxOptions {
    /// Absolute path to input media file.
    pub input_path: PathBuf,
    /// Target container format (e.g. fMP4, MP4, WebM, Matroska).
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

impl RemuxOptions {
    /// Convenience constructor for streaming a media file over stdout pipe as fragmented MP4.
    pub fn pipe_fmp4(input_path: impl Into<PathBuf>) -> Self {
        Self {
            input_path: input_path.into(),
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

    /// Sets specific audio stream index.
    pub fn with_audio_stream(mut self, index: u32) -> Self {
        self.audio_stream_index = Some(index);
        self
    }
}

/// Abstract runner trait for container remuxing, allowing deterministic mocking in test environments.
#[async_trait]
pub trait RemuxCommandRunner: Send + Sync {
    /// Spawns the remux subprocess and returns an RAII TranscodeProcessGuard.
    async fn spawn_remux(
        &self,
        ffmpeg_path: &Path,
        options: &RemuxOptions,
        session_id: &str,
    ) -> Result<TranscodeProcessGuard>;
}

/// Production runner executing Tokio FFmpeg child processes without shell interpolation.
#[derive(Debug, Default)]
pub struct ProcessRemuxRunner;

#[async_trait]
impl RemuxCommandRunner for ProcessRemuxRunner {
    async fn spawn_remux(
        &self,
        ffmpeg_path: &Path,
        options: &RemuxOptions,
        session_id: &str,
    ) -> Result<TranscodeProcessGuard> {
        let args = build_remux_args(options)?;

        debug!(
            ffmpeg = %ffmpeg_path.display(),
            session_id = %session_id,
            input = %options.input_path.display(),
            "Spawning container remux worker"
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
                    "Failed to spawn FFmpeg remux worker: {e}"
                )));
            }
        };

        info!(
            session_id = %session_id,
            target = %options.target_container.ffmpeg_format(),
            "Direct Stream remux worker spawned successfully"
        );

        Ok(TranscodeProcessGuard::new(child, session_id, None))
    }
}

/// Test runner recording commands and returning mock process guards for deterministic verification.
#[derive(Default)]
pub struct MockRemuxRunner {
    call_count: AtomicUsize,
    last_args: RwLock<Option<Vec<OsString>>>,
    last_session_id: RwLock<Option<String>>,
}

impl MockRemuxRunner {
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
impl RemuxCommandRunner for MockRemuxRunner {
    async fn spawn_remux(
        &self,
        _ffmpeg_path: &Path,
        options: &RemuxOptions,
        session_id: &str,
    ) -> Result<TranscodeProcessGuard> {
        let args = build_remux_args(options)?;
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

/// Builds strictly sanitized argument vector for FFmpeg container remuxing.
pub fn build_remux_args(options: &RemuxOptions) -> Result<Vec<OsString>> {
    // Standard flags for headless daemon execution
    let mut args = vec![
        sanitize_arg("-nostdin")?,
        sanitize_arg("-hide_banner")?,
        sanitize_arg("-loglevel")?,
        sanitize_arg("warning")?,
    ];

    // Fast keyframe seek before input file (zero-cost container seek)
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

    // Lossless stream copy flags (Stage 2 Remux Invariant: 0% re-encoding)
    args.push(sanitize_arg("-c:v")?);
    args.push(sanitize_arg("copy")?);
    args.push(sanitize_arg("-c:a")?);
    args.push(sanitize_arg("copy")?);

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

/// Remux pipeline orchestrator managing runner dispatch and configuration.
pub struct RemuxPipeline {
    config: ProcessConfig,
    runner: Arc<dyn RemuxCommandRunner>,
}

impl RemuxPipeline {
    /// Constructs remux pipeline with standard production configuration.
    pub fn new() -> Self {
        Self {
            config: ProcessConfig::default(),
            runner: Arc::new(ProcessRemuxRunner),
        }
    }

    /// Constructs remux pipeline with custom runner (e.g. `MockRemuxRunner`).
    pub fn with_runner(runner: Arc<dyn RemuxCommandRunner>) -> Self {
        Self {
            config: ProcessConfig::default(),
            runner,
        }
    }

    /// Spawns a remux worker process for the given options and session ID.
    pub async fn start_remux(
        &self,
        options: &RemuxOptions,
        session_id: &str,
    ) -> Result<TranscodeProcessGuard> {
        self.runner
            .spawn_remux(&self.config.ffmpeg_path, options, session_id)
            .await
    }
}

impl Default for RemuxPipeline {
    fn default() -> Self {
        Self::new()
    }
}
