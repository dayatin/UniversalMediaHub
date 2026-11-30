//! Streaming error types for Universal Media Hub (`FR-STM-001`, `NFR-RES-003`).

#![forbid(unsafe_code)]

use thiserror::Error;

/// Streaming pipeline error enum.
#[derive(Debug, Error)]
pub enum StreamingError {
    /// Active streaming session was not found.
    #[error("Streaming session '{0}' was not found")]
    SessionNotFound(String),

    /// Host transcode concurrency limit exceeded.
    #[error("Maximum transcode concurrency exceeded (active: {current}, max: {max})")]
    MaxTranscodeLimitReached {
        /// Current active transcode sessions.
        current: usize,
        /// Maximum allowable concurrent transcodes.
        max: usize,
    },

    /// Streaming session already exists.
    #[error("Streaming session '{0}' already exists")]
    SessionAlreadyExists(String),

    /// Streaming session has already been terminated.
    #[error("Streaming session '{0}' has already terminated")]
    SessionTerminated(String),

    /// 4K transcoding is strictly prohibited on CPU-only hosts.
    #[error("4K CPU transcoding prohibited for version '{version_id}': {reason}")]
    Cpu4kTranscodeProhibited {
        /// Media version ID requesting transcoding.
        version_id: String,
        /// Detailed prohibition reason and mitigation advice.
        reason: String,
    },

    /// Playback request prohibited due to policy or capability constraint.
    #[error("Playback prohibited: {reason}")]
    PlaybackProhibited {
        /// Prohibition explanation.
        reason: String,
    },

    /// Incompatible media container or stream combination.
    #[error("Incompatible media stream format: {reason}")]
    IncompatibleFormat {
        /// Failure details.
        reason: String,
    },

    /// FFmpeg executable binary was not found.
    #[error("FFmpeg binary not found at '{0}'")]
    FfmpegBinaryNotFound(String),

    /// Process spawn error.
    #[error("Failed to spawn streaming process: {0}")]
    ProcessSpawnError(String),

    /// Invalid argument supplied to streaming pipeline.
    #[error("Invalid streaming argument: {0}")]
    InvalidArgument(String),

    /// Subprocess exited with failure status.
    #[error("Streaming subprocess exited with code {code:?}: {stderr}")]
    SubprocessFailed {
        /// Process exit status code if available.
        code: Option<i32>,
        /// Stderr capture or diagnostic message.
        stderr: String,
    },

    /// Scratch disk storage quota exceeded.
    #[error(
        "Transcode scratch quota exceeded (used: {current_bytes} bytes, max: {max_bytes} bytes)"
    )]
    ScratchQuotaExceeded {
        /// Current scratch disk bytes used.
        current_bytes: u64,
        /// Maximum scratch bytes ceiling.
        max_bytes: u64,
    },

    /// HLS playlist generation or parsing failure.
    #[error("HLS playlist error: {0}")]
    HlsPlaylistError(String),

    /// ABR ladder tier not found.
    #[error("ABR tier index {0} not found in ladder")]
    AbrTierNotFound(usize),

    /// Hardware acceleration detection or probe error.
    #[error("Hardware acceleration error: {0}")]
    HardwareAccelError(String),

    /// Video transcode execution failure.
    #[error("Transcoding failed: {reason}")]
    TranscodeFailed {
        /// Diagnostic failure description.
        reason: String,
    },

    /// Standard I/O error.
    #[error("I/O error in streaming pipeline: {0}")]
    Io(#[from] std::io::Error),

    /// Core subsystem error.
    #[error("Core error: {0}")]
    Core(#[from] umh_core::error::UMHError),

    /// Media catalog/metadata error.
    #[error("Media error: {0}")]
    Media(#[from] umh_media::MediaError),

    /// Internal streaming pipeline failure.
    #[error("Internal streaming error: {0}")]
    Internal(String),
}

/// Convenience result alias for streaming operations.
pub type Result<T> = std::result::Result<T, StreamingError>;
