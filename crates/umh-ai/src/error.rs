//! Error types for the `umh-ai` local-first AI and privacy subsystem (`FR-AI-001`, `FR-AI-002`, `NFR-SEC-005`).

use thiserror::Error;

/// Result alias for AI operations.
pub type Result<T> = std::result::Result<T, AiError>;

/// Domain errors encountered in AI processing, privacy consent gating, and egress controls.
#[derive(Debug, Error)]
pub enum AiError {
    /// AI subsystem is disabled by default in accordance with UMH privacy principles.
    #[error("AI subsystem is disabled by default; explicit administrative activation is required (FR-AI-001)")]
    AiDisabled,

    /// External cloud AI provider requires explicit administrative consent and signed audit token.
    #[error("External cloud AI provider requires explicit administrative consent and payload disclosure (FR-AI-002)")]
    ConsentRequired,

    /// External cloud AI consent was revoked or expired; egress is blocked.
    #[error("External cloud AI consent was revoked by administrator; outbound egress blocked (FR-AI-002, NFR-SEC-003)")]
    ConsentRevoked,

    /// Outbound payload contains prohibited sensitive data (tokens, keys, passwords, PII).
    #[error("Outbound payload contains prohibited sensitive data ({field}); egress blocked (NFR-SEC-005)")]
    ProhibitedDataEgress {
        /// Specific sensitive field or pattern detected.
        field: String,
    },

    /// Outbound telemetry and analytics are strictly blocked under the zero-telemetry invariant.
    #[error("Outbound telemetry/analytics egress is strictly prohibited by UMH zero-cloud architecture (NFR-SEC-005)")]
    TelemetryEgressBlocked,

    /// AI inference resource ceiling exceeded (CPU / RAM limit).
    #[error("AI resource limit exceeded: {resource} (used: {current}, max allowed: {limit}) (NFR-RES-001, NFR-RES-003)")]
    ResourceLimitExceeded {
        /// Resource identifier (e.g. "RAM (MB)", "CPU Threads").
        resource: &'static str,
        /// Current resource allocation.
        current: usize,
        /// Maximum permitted threshold.
        limit: usize,
    },

    /// Local AI model file not found or corrupted.
    #[error("Local AI model file not found at path: {path}")]
    ModelNotFound {
        /// Path to missing model file.
        path: String,
    },

    /// Inference execution or model evaluation failed.
    #[error("AI inference execution failed: {reason}")]
    InferenceFailed {
        /// Technical failure description.
        reason: String,
    },

    /// Preempted by active media playback or file streaming.
    #[error(
        "AI background worker preempted by active media playback or file stream (NFR-RES-003)"
    )]
    PreemptedByPlayback,

    /// Invalid model input parameters or malformed data buffer.
    #[error("Invalid model input: {0}")]
    InvalidModelInput(String),

    /// Invalid parameter supplied to AI algorithm or clustering engine.
    #[error("Invalid parameter: {0}")]
    InvalidParameter(String),

    /// Embedding dimension mismatch.
    #[error("Invalid embedding dimension: expected {expected}, got {actual}")]
    InvalidEmbeddingDimension {
        /// Expected dimension size.
        expected: usize,
        /// Actual dimension size provided.
        actual: usize,
    },

    /// Core UMH domain error.
    #[error("Core system error in AI engine: {0}")]
    Core(#[from] umh_core::error::UMHError),
}
