//! Error types for media domain classification, cataloging, and probing.

#![forbid(unsafe_code)]

use thiserror::Error;

/// Result alias for media operations.
pub type Result<T> = std::result::Result<T, MediaError>;

/// Comprehensive error taxonomy for media cataloging and stream processing.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum MediaError {
    /// Invalid or unparseable metadata structure.
    #[error("Invalid metadata: {0}")]
    InvalidMetadata(String),

    /// Media container format or codec is unsupported.
    #[error("Unsupported media format: {0}")]
    UnsupportedFormat(String),

    /// FFprobe / media analyzer output was malformed.
    #[error("Malformed probe output: {0}")]
    MalformedProbeOutput(String),

    /// Media file is corrupt, truncated, or poisoned.
    #[error("Corrupted media file: {0}")]
    CorruptedMedia(String),

    /// Catalog item conflict or duplicate registration issue.
    #[error("Catalog conflict: {0}")]
    CatalogConflict(String),

    /// NFO metadata document is malformed or unparseable.
    #[error("Malformed NFO: {0}")]
    MalformedNfo(String),

    /// FFprobe analyzer timed out on malformed or hung media file (NFR-REL-004).
    #[error("Media probe timed out for {path} after {timeout_secs}s")]
    ProbeTimeout {
        /// File path that timed out.
        path: String,
        /// Timeout duration in seconds.
        timeout_secs: u64,
    },

    /// FFprobe executable binary was not found at configured path.
    #[error("Probe binary not found at '{0}'")]
    ProbeBinaryNotFound(String),

    /// I/O error during media asset processing.
    #[error("I/O error: {0}")]
    Io(String),
}

impl From<std::io::Error> for MediaError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err.to_string())
    }
}
