//! Comprehensive Error Taxonomy for Universal Media Hub (UMH).
//!
//! Governed by: ADR-001, SYSTEM_CONTEXT_LOGICAL_ARCHITECTURE.md, UMH-ARCH-BASELINE-V1.0
//!
//! Maps domain errors cleanly across all 14 domain crates, provides standard HTTP status codes,
//! and enforces sanitization to prevent sensitive host paths or credentials from leaking.

use thiserror::Error;

/// Standard Result type alias for Universal Media Hub operations.
pub type Result<T> = std::result::Result<T, UMHError>;

/// Comprehensive error taxonomy spanning all UMH domains.
#[derive(Debug, Error)]
pub enum UMHError {
    // -------------------------------------------------------------------------
    // Configuration Errors
    // -------------------------------------------------------------------------
    /// Configuration parameter is missing or invalid.
    #[error("Configuration error: {0}")]
    Config(String),

    // -------------------------------------------------------------------------
    // Authentication & Identity Errors
    // -------------------------------------------------------------------------
    /// Credentials supplied were invalid.
    #[error("Invalid username or password")]
    InvalidCredentials,

    /// Session access or refresh token has expired.
    #[error("Authentication token has expired")]
    TokenExpired,

    /// Session token has been explicitly revoked.
    #[error("Session has been revoked")]
    TokenRevoked,

    /// Multi-factor authentication challenge required.
    #[error("Multi-factor authentication (TOTP) verification required")]
    MfaRequired,

    /// Rate limit exceeded on authentication or pairing endpoints.
    #[error("Rate limit exceeded. Retry after {retry_after_secs} seconds")]
    RateLimited {
        /// Number of seconds the client must wait before retrying.
        retry_after_secs: u64,
    },

    // -------------------------------------------------------------------------
    // Security & Authorization Errors
    // -------------------------------------------------------------------------
    /// RBAC evaluation denied access to the requested resource.
    #[error("Access denied: {reason}")]
    PermissionDenied {
        /// Explanation for access denial.
        reason: String,
    },

    /// Signed media streaming or download URL is invalid or expired.
    #[error("Signed streaming URL is invalid, tampered, or expired")]
    InvalidSignedUrl,

    /// Attempted write mutation on a physically locked or hardware read-only root.
    #[error("Mutation rejected: Storage root is hardware write-protected or read-only locked")]
    HardwareReadOnlyViolation,

    /// Cryptographic operation, key generation, or signature verification failed.
    #[error("Cryptographic error: {0}")]
    Crypto(String),

    // -------------------------------------------------------------------------
    // Storage & Containment Errors
    // -------------------------------------------------------------------------
    /// Adversarial path traversal or symlink escape attempt detected.
    #[error(
        "Security violation: Path traversal or root boundary escape detected: {attempted_path}"
    )]
    PathTraversalAttempt {
        /// The suspicious path that triggered the containment alert.
        attempted_path: String,
    },

    /// Attempted registration or access to a forbidden operating system directory.
    #[error("Security violation: Storage path overlaps forbidden system path: {path}")]
    ForbiddenSystemPath {
        /// The forbidden system path that was rejected.
        path: String,
    },

    /// Specified storage root ID is unknown.
    #[error("Storage root '{0}' was not found in catalog")]
    StorageRootNotFound(String),

    /// Storage root is currently offline, unplugged, or suspended.
    #[error("Storage root '{root_id}' is unavailable (status: {status})")]
    StorageRootUnavailable {
        /// Root ID.
        root_id: String,
        /// Current lifecycle status string.
        status: String,
    },

    /// Lower-level I/O error occurred during file operations.
    #[error("Storage I/O failure: {0}")]
    StorageIo(String),

    /// Storage quota for versioning or uploads exceeded.
    #[error("Storage quota exceeded (used {current_bytes} bytes of {max_bytes} bytes quota)")]
    QuotaExceeded {
        /// Current usage in bytes.
        current_bytes: u64,
        /// Maximum quota ceiling in bytes.
        max_bytes: u64,
    },

    // -------------------------------------------------------------------------
    // Indexing & Database Errors
    // -------------------------------------------------------------------------
    /// File metadata or structure is malformed or corrupted.
    #[error("Corrupt file metadata for '{path}': {reason}")]
    CorruptFile {
        /// Relative path to corrupted file.
        path: String,
        /// Diagnostic reason.
        reason: String,
    },

    /// Media probing timed out on a poison or malformed file.
    #[error("Probing timeout: Poison or truncated file isolated at '{path}'")]
    PoisonFileTimeout {
        /// Path to isolated file.
        path: String,
    },

    /// Database query, connection pool, or migration failure.
    #[error("Database error: {0}")]
    Database(String),

    // -------------------------------------------------------------------------
    // Media & Playback Errors
    // -------------------------------------------------------------------------
    /// Video or audio format is unsupported by server and client.
    #[error("Unsupported media format: Codec '{codec}' in container '{container}'")]
    UnsupportedCodec {
        /// Video or audio codec name.
        codec: String,
        /// Container format (e.g. mkv, avi, mp4).
        container: String,
    },

    /// Probing media tracks via FFprobe failed.
    #[error("Media track probing failed for '{path}': {error}")]
    ProbingFailed {
        /// Target file path.
        path: String,
        /// FFprobe error message.
        error: String,
    },

    // -------------------------------------------------------------------------
    // Streaming Pipeline Errors
    // -------------------------------------------------------------------------
    /// FFmpeg transcoding process failed.
    #[error("Video transcoding process failure: {0}")]
    TranscodeFailed(String),

    /// 4K transcoding on CPU-only host is strictly prohibited to preserve host headroom.
    #[error("4K CPU transcoding prohibited (ADR-006): Hardware GPU encoder required or downscale source")]
    Cpu4kTranscodeProhibited,

    /// Transcode scratch buffer quota exceeded.
    #[error("Transcode scratch quota exceeded (used {current_mb} MB of {limit_mb} MB limit)")]
    ScratchQuotaExceeded {
        /// Current scratch usage in megabytes.
        current_mb: u64,
        /// Configured limit in megabytes.
        limit_mb: u64,
    },

    /// Streaming session stalled due to missed client heartbeats.
    #[error("Streaming session '{0}' stalled and timed out")]
    SessionStalled(String),

    // -------------------------------------------------------------------------
    // Hybrid Networking & Relay Errors
    // -------------------------------------------------------------------------
    /// All 4 connection tiers (LAN, Direct, Overlay, Relay) failed.
    #[error("Network connection failure: All 4 connection tiers exhausted")]
    AllTiersExhausted,

    /// Connection to self-hosted blind relay failed.
    #[error("Blind relay connection failed: {0}")]
    RelayConnectionFailed(String),

    /// Relay admission ticket is expired, forged, or invalid.
    #[error("Invalid blind relay admission ticket: {0}")]
    InvalidRelayTicket(String),

    /// Router NAT traversal (UPnP/PCP/NAT-PMP) failed.
    #[error("Router NAT traversal port lease failed: {0}")]
    NatTraversalFailed(String),

    // -------------------------------------------------------------------------
    // File Platform & Transfer Errors
    // -------------------------------------------------------------------------
    /// Upload chunk or whole-file BLAKE3 hash does not match expected checksum.
    #[error(
        "Integrity check failed: BLAKE3 hash mismatch (expected {expected}, computed {actual})"
    )]
    ChunkChecksumMismatch {
        /// Expected hex hash string.
        expected: String,
        /// Computed hex hash string.
        actual: String,
    },

    /// Chunked upload session has expired or was not initialized.
    #[error("Upload session '{0}' has expired or is invalid")]
    UploadSessionExpired(String),

    /// File synchronization conflict detected during 3-way sync.
    #[error("Sync conflict detected on '{path}' ({conflict_type})")]
    ConflictDetected {
        /// Conflicting file path.
        path: String,
        /// Conflict classification string.
        conflict_type: String,
    },

    // -------------------------------------------------------------------------
    // AI Foundation Errors
    // -------------------------------------------------------------------------
    /// Cloud AI invoked without explicit SuperAdmin and user consent.
    #[error("AI action blocked: Explicit opt-in consent gate has not been granted (FR-ADV-001)")]
    AiConsentNotGranted,

    /// Local or remote AI inference timed out.
    #[error("AI inference timed out")]
    AiInferenceTimeout,

    /// Loading local ONNX or Whisper model failed.
    #[error("Failed to load local AI model: {0}")]
    AiModelLoadFailed(String),

    // -------------------------------------------------------------------------
    // WebAssembly Plugin Sandbox Errors
    // -------------------------------------------------------------------------
    /// Plugin crashed or triggered a WebAssembly trap.
    #[error("Wasm plugin trap: {0}")]
    PluginTrap(String),

    /// Plugin exceeded the 64 MB linear memory quota.
    #[error("Plugin memory quota exceeded (requested {requested_mb} MB, limit {limit_mb} MB)")]
    PluginMemoryQuotaExceeded {
        /// Requested allocation in megabytes.
        requested_mb: u64,
        /// Hard quota in megabytes.
        limit_mb: u64,
    },

    /// Plugin exhausted its cooperative CPU fuel allocation (~2.0s).
    #[error("Plugin CPU fuel exhausted (~2.0s timeout reached)")]
    PluginFuelExhausted,

    /// Plugin attempted to access a capability not declared in its manifest.
    #[error("Plugin capability denied: '{0}' is not granted in plugin manifest")]
    PluginCapabilityDenied(String),

    // -------------------------------------------------------------------------
    // Federation Errors
    // -------------------------------------------------------------------------
    /// Remote federated hub is unreachable.
    #[error("Federated peer '{0}' is unreachable")]
    FederationPeerUnreachable(String),

    /// Cryptographic handshake with federated peer failed.
    #[error("Federation handshake failed: {0}")]
    FederationHandshakeFailed(String),

    /// Remote federated peer attempted write mutation (strictly read-only invariant).
    #[error("Mutation rejected: Federated links are strictly read-only (FR-ADV-004)")]
    FederationRemoteWriteRejected,

    /// Federation trust link was revoked by local or remote administrator.
    #[error("Federation link has been revoked")]
    FederationLinkRevoked,

    // -------------------------------------------------------------------------
    // Generic Resource & Internal Errors
    // -------------------------------------------------------------------------
    /// Requested resource was not found.
    #[error("Resource not found: {0}")]
    NotFound(String),

    /// Catch-all internal server or unclassified error.
    #[error("Internal system error: {0}")]
    Internal(String),
}

impl UMHError {
    /// Maps the domain error to a standard HTTP status code.
    pub fn http_status_code(&self) -> u16 {
        match self {
            // 400 Bad Request
            Self::Config(_)
            | Self::CorruptFile { .. }
            | Self::UnsupportedCodec { .. }
            | Self::Crypto(_) => 400,

            // 401 Unauthorized
            Self::InvalidCredentials
            | Self::TokenExpired
            | Self::TokenRevoked
            | Self::InvalidRelayTicket(_) => 401,

            // 403 Forbidden
            Self::PermissionDenied { .. }
            | Self::PathTraversalAttempt { .. }
            | Self::ForbiddenSystemPath { .. }
            | Self::HardwareReadOnlyViolation
            | Self::InvalidSignedUrl
            | Self::AiConsentNotGranted
            | Self::PluginCapabilityDenied(_)
            | Self::FederationRemoteWriteRejected
            | Self::FederationLinkRevoked => 403,

            // 404 Not Found
            Self::NotFound(_) | Self::StorageRootNotFound(_) => 404,

            // 409 Conflict
            Self::ConflictDetected { .. } => 409,

            // 412 Precondition Failed
            Self::MfaRequired => 412,

            // 413 Payload Too Large / Quota Exceeded
            Self::QuotaExceeded { .. }
            | Self::ScratchQuotaExceeded { .. }
            | Self::PluginMemoryQuotaExceeded { .. } => 413,

            // 422 Unprocessable Entity
            Self::ChunkChecksumMismatch { .. } => 422,

            // 429 Too Many Requests
            Self::RateLimited { .. } => 429,

            // 503 Service Unavailable / Stalled
            Self::StorageRootUnavailable { .. }
            | Self::AllTiersExhausted
            | Self::RelayConnectionFailed(_)
            | Self::SessionStalled(_)
            | Self::FederationPeerUnreachable(_) => 503,

            // 504 Gateway Timeout
            Self::PoisonFileTimeout { .. }
            | Self::AiInferenceTimeout
            | Self::PluginFuelExhausted => 504,

            // 500 Internal Server Error
            Self::StorageIo(_)
            | Self::Database(_)
            | Self::ProbingFailed { .. }
            | Self::TranscodeFailed(_)
            | Self::Cpu4kTranscodeProhibited
            | Self::NatTraversalFailed(_)
            | Self::UploadSessionExpired(_)
            | Self::AiModelLoadFailed(_)
            | Self::PluginTrap(_)
            | Self::FederationHandshakeFailed(_)
            | Self::Internal(_) => 500,
        }
    }

    /// Returns a sanitized error message safe for display to untrusted external clients.
    ///
    /// Prevents leaking real host directory paths, internal hostnames, or cryptographic internals.
    pub fn sanitized_message(&self) -> String {
        match self {
            Self::PathTraversalAttempt { .. } => {
                "Access denied: Invalid file path specified.".to_string()
            }
            Self::ForbiddenSystemPath { .. } => {
                "Access denied: Storage root location is prohibited by system security policy."
                    .to_string()
            }
            Self::Crypto(_) => "A cryptographic verification error occurred.".to_string(),
            Self::StorageIo(_) | Self::Database(_) | Self::Internal(_) => {
                "An internal storage error occurred. Please contact the administrator.".to_string()
            }
            Self::CorruptFile { .. } => "The requested file is corrupt or unreadable.".to_string(),
            Self::PoisonFileTimeout { .. } => {
                "Media analysis timed out on the target file.".to_string()
            }
            Self::ProbingFailed { .. } => "Media metadata extraction failed.".to_string(),
            Self::StorageRootNotFound(_) => {
                "The requested storage root is not registered.".to_string()
            }
            _ => self.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_http_status_mapping() {
        assert_eq!(UMHError::InvalidCredentials.http_status_code(), 401);
        assert_eq!(UMHError::TokenExpired.http_status_code(), 401);
        assert_eq!(
            UMHError::PermissionDenied {
                reason: "Denied".into()
            }
            .http_status_code(),
            403
        );
        assert_eq!(
            UMHError::PathTraversalAttempt {
                attempted_path: "../etc/passwd".into()
            }
            .http_status_code(),
            403
        );
        assert_eq!(
            UMHError::ForbiddenSystemPath {
                path: "C:\\Windows".into()
            }
            .http_status_code(),
            403
        );
        assert_eq!(UMHError::NotFound("item".into()).http_status_code(), 404);
        assert_eq!(
            UMHError::ConflictDetected {
                path: "doc.txt".into(),
                conflict_type: "concurrent_edit".into()
            }
            .http_status_code(),
            409
        );
        assert_eq!(
            UMHError::RateLimited {
                retry_after_secs: 60
            }
            .http_status_code(),
            429
        );
        assert_eq!(UMHError::AllTiersExhausted.http_status_code(), 503);
        assert_eq!(UMHError::PluginFuelExhausted.http_status_code(), 504);
        assert_eq!(UMHError::Internal("crash".into()).http_status_code(), 500);
    }

    #[test]
    fn test_path_traversal_sanitization() {
        let err = UMHError::PathTraversalAttempt {
            attempted_path: "C:\\Windows\\System32\\cmd.exe".into(),
        };
        // Raw display includes the attempted path for server logs
        assert!(err.to_string().contains("C:\\Windows\\System32"));
        // Sanitized display strips out host path details for external API clients
        assert!(!err.sanitized_message().contains("C:\\Windows\\System32"));
        assert_eq!(
            err.sanitized_message(),
            "Access denied: Invalid file path specified."
        );
    }

    #[test]
    fn test_internal_error_sanitization() {
        let err = UMHError::Database("disk I/O error at sector 0x8192a".into());
        assert!(!err.sanitized_message().contains("0x8192a"));
        assert_eq!(
            err.sanitized_message(),
            "An internal storage error occurred. Please contact the administrator."
        );
    }
}
