//! Error taxonomy for the official Universal Media Hub (UMH) Rust SDK.

#![forbid(unsafe_code)]

use thiserror::Error;

/// Result type alias for UMH SDK operations.
pub type Result<T> = std::result::Result<T, SdkError>;

/// Error taxonomy for the UMH Rust Client SDK.
#[derive(Debug, Error)]
pub enum SdkError {
    /// Network connection or socket I/O error.
    #[error("I/O or socket network failure: {0}")]
    Io(#[from] std::io::Error),

    /// HTTP request processing timed out.
    #[error("Request timed out after {0:?}")]
    Timeout(std::time::Duration),

    /// Invalid or unparseable URL provided to client.
    #[error("Invalid server address or URL: {0}")]
    InvalidUrl(String),

    /// Server returned an HTTP error status code.
    #[error("HTTP error [{status}]: {message}")]
    Http {
        /// HTTP status code returned.
        status: u16,
        /// Response error body or message.
        message: String,
    },

    /// JSON serialization or deserialization failure.
    #[error("Serialization failure: {0}")]
    Serialization(#[from] serde_json::Error),

    /// Authentication token is expired, missing, or rejected.
    #[error("Authentication failure: {0}")]
    Authentication(String),
}
