//! Subprocess execution supervisor, RAII process guards, and container formats (`FR-STM-004`, `FR-STM-005`, `NFR-RES-001`, `ADR-006`).
//!
//! Enforces:
//! - Shell-free child execution (zero shell interpolation, strictly sanitized OsString arguments).
//! - RAII child process guarding (`TranscodeProcessGuard` with `kill_on_drop(true)`).
//! - Automatic ephemeral scratch directory purges when client disconnects, pauses, or seeks.

#![forbid(unsafe_code)]

use crate::error::{Result, StreamingError};
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use tracing::{debug, info, warn};

/// Target media container format for remuxing or transcoding streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TargetContainer {
    /// Fragmented MP4 stream optimized for chunked HTTP / MSE streaming.
    Fmp4,
    /// Progressive MP4 with faststart moov atom header.
    Mp4,
    /// Matroska container (.mkv).
    Matroska,
    /// WebM container (.webm).
    WebM,
    /// HTTP Live Streaming playlist (.m3u8).
    Hls,
    /// MPEG-TS transport stream (.ts).
    MpegTs,
}

impl TargetContainer {
    /// Resolves target container from file extension string.
    pub fn from_extension(ext: &str) -> Self {
        let clean = ext.trim().trim_start_matches('.').to_lowercase();
        match clean.as_str() {
            "fmp4" => Self::Fmp4,
            "mp4" | "m4v" | "mov" => Self::Mp4,
            "mkv" => Self::Matroska,
            "webm" => Self::WebM,
            "hls" | "m3u8" => Self::Hls,
            "ts" => Self::MpegTs,
            _ => Self::Fmp4,
        }
    }

    /// FFmpeg format identifier flag (`-f`).
    pub fn ffmpeg_format(&self) -> &'static str {
        match self {
            Self::Fmp4 | Self::Mp4 => "mp4",
            Self::Matroska => "matroska",
            Self::WebM => "webm",
            Self::Hls => "hls",
            Self::MpegTs => "mpegts",
        }
    }

    /// FFmpeg movflags required for MP4 container flavors.
    pub fn movflags(&self) -> Option<&'static str> {
        match self {
            Self::Fmp4 => Some("frag_keyframe+empty_moov+default_base_moof"),
            Self::Mp4 => Some("+faststart"),
            _ => None,
        }
    }

    /// MIME content type string.
    pub fn mime_type(&self) -> &'static str {
        match self {
            Self::Fmp4 | Self::Mp4 => "video/mp4",
            Self::Matroska => "video/x-matroska",
            Self::WebM => "video/webm",
            Self::Hls => "application/vnd.apple.mpegurl",
            Self::MpegTs => "video/mp2t",
        }
    }
}

/// Output destination for FFmpeg remux / transcode workers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputDestination {
    /// Stream directly over stdout pipe (`pipe:1`).
    PipeStdout,
    /// Write to an output file.
    File(PathBuf),
    /// Write to an HLS output directory.
    Directory(PathBuf),
}

impl OutputDestination {
    /// Formats destination string for FFmpeg CLI argument.
    pub fn as_target_str(&self) -> String {
        match self {
            Self::PipeStdout => "pipe:1".into(),
            Self::File(p) => p.display().to_string(),
            Self::Directory(p) => p.join("index.m3u8").display().to_string(),
        }
    }
}

/// Configuration settings for the FFmpeg subprocess supervisor.
#[derive(Debug, Clone)]
pub struct ProcessConfig {
    /// Path to FFmpeg executable binary.
    pub ffmpeg_path: PathBuf,
}

impl Default for ProcessConfig {
    fn default() -> Self {
        let ffmpeg_path = std::env::var("UMH_FFMPEG_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("ffmpeg"));
        Self { ffmpeg_path }
    }
}

/// RAII Process Guard ensuring FFmpeg workers and ephemeral scratch files are
/// killed and cleaned up immediately when dropped (`FR-STM-005`).
pub struct TranscodeProcessGuard {
    child: Option<tokio::process::Child>,
    session_id: String,
    scratch_dir: Option<PathBuf>,
    killed: bool,
}

impl std::fmt::Debug for TranscodeProcessGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TranscodeProcessGuard")
            .field("session_id", &self.session_id)
            .field("scratch_dir", &self.scratch_dir)
            .field("killed", &self.killed)
            .field("has_child", &self.child.is_some())
            .finish()
    }
}

impl TranscodeProcessGuard {
    /// Constructs a new process guard wrapping an active Tokio child process.
    pub fn new(
        child: tokio::process::Child,
        session_id: impl Into<String>,
        scratch_dir: Option<PathBuf>,
    ) -> Self {
        Self {
            child: Some(child),
            session_id: session_id.into(),
            scratch_dir,
            killed: false,
        }
    }

    /// Constructs a mock process guard for unit testing without spawning actual OS processes.
    pub fn mock(session_id: impl Into<String>, scratch_dir: Option<PathBuf>) -> Self {
        Self {
            child: None,
            session_id: session_id.into(),
            scratch_dir,
            killed: false,
        }
    }

    /// Associated streaming session identifier.
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Ephemeral scratch directory path if configured.
    pub fn scratch_dir(&self) -> Option<&Path> {
        self.scratch_dir.as_deref()
    }

    /// Takes the child's standard output stream for pipe consumption.
    pub fn take_stdout(&mut self) -> Option<tokio::process::ChildStdout> {
        self.child.as_mut().and_then(|c| c.stdout.take())
    }

    /// Takes the child's standard error stream for diagnostic capture.
    pub fn take_stderr(&mut self) -> Option<tokio::process::ChildStderr> {
        self.child.as_mut().and_then(|c| c.stderr.take())
    }

    /// Evaluates if the underlying process is currently running.
    pub fn is_running(&mut self) -> bool {
        if self.killed {
            return false;
        }
        if let Some(ref mut child) = self.child {
            matches!(child.try_wait(), Ok(None))
        } else {
            false
        }
    }

    /// Polls non-blocking exit status of the supervised child process if it has exited.
    pub fn try_wait(&mut self) -> Option<std::process::ExitStatus> {
        if self.killed {
            return None;
        }
        self.child
            .as_mut()
            .and_then(|c| c.try_wait().ok().flatten())
    }

    /// Detaches scratch directory ownership so dropping this guard will not purge active scratch files.
    pub fn detach_scratch(&mut self) {
        self.scratch_dir = None;
    }

    /// Explicitly kills the child process and removes scratch resources.
    pub fn kill(&mut self) -> Result<()> {
        if self.killed {
            return Ok(());
        }
        self.killed = true;

        if let Some(mut child) = self.child.take() {
            debug!(session_id = %self.session_id, "Explicitly killing transcode child process");
            let _ = child.start_kill();
        }

        if let Some(ref dir) = self.scratch_dir {
            if dir.exists() {
                debug!(dir = %dir.display(), "Purging ephemeral transcode scratch directory");
                let _ = std::fs::remove_dir_all(dir);
            }
        }

        info!(session_id = %self.session_id, "Transcode supervisor cleanup finished");
        Ok(())
    }
}

impl Drop for TranscodeProcessGuard {
    fn drop(&mut self) {
        if !self.killed {
            self.killed = true;
            if let Some(mut child) = self.child.take() {
                let _ = child.start_kill();
            }
            if let Some(ref dir) = self.scratch_dir {
                if dir.exists() {
                    let _ = std::fs::remove_dir_all(dir);
                }
            }
            warn!(
                session_id = %self.session_id,
                "TranscodeProcessGuard dropped; child process terminated and scratch purged (RAII guard)"
            );
        }
    }
}

/// Validates that an argument does not contain null bytes or illegal characters.
pub fn sanitize_arg(arg: &str) -> Result<OsString> {
    if arg.contains('\0') {
        return Err(StreamingError::InvalidArgument(
            "Null byte detected in streaming argument".into(),
        ));
    }
    Ok(OsString::from(arg))
}
