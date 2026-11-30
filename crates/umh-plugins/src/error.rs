//! Error types for the UMH WebAssembly plugin sandbox.

use thiserror::Error;

/// Result alias for plugin operations.
pub type PluginResult<T> = Result<T, PluginError>;

/// Comprehensive error enumeration for the plugin subsystem.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PluginError {
    /// Manifest parsing or validation failed.
    #[error("Plugin manifest error: {0}")]
    ManifestError(String),

    /// Binary SHA-256 does not match the manifest's declared hash.
    #[error("Cryptographic hash mismatch: expected {expected}, calculated {actual}")]
    SignatureMismatch {
        /// Expected SHA-256 hex string.
        expected: String,
        /// Actual calculated SHA-256 hex string.
        actual: String,
    },

    /// The plugin attempted an unauthorized operation outside its declared capabilities.
    #[error("Capability security violation: {0}")]
    SecurityViolation(String),

    /// A resource ceiling (memory, CPU fuel, timeout) was exceeded.
    #[error("Resource ceiling exceeded: {0}")]
    ResourceExceeded(String),

    /// WebAssembly execution trap (unreachable, division by zero, out-of-bounds, etc.).
    #[error("WebAssembly execution trap: {0}")]
    Trap(String),

    /// The requested plugin identifier was not found in the registry.
    #[error("Plugin '{0}' not found")]
    PluginNotFound(String),

    /// The plugin is currently disabled by administrative policy.
    #[error("Plugin '{0}' is disabled")]
    PluginDisabled(String),

    /// The plugin has been quarantined due to excessive traps or violations.
    #[error("Plugin '{id}' is quarantined: {reason}")]
    PluginQuarantined {
        /// Identifier of the quarantined plugin.
        id: String,
        /// Detailed reason for quarantine.
        reason: String,
    },

    /// An error occurred during a host ABI function call.
    #[error("Host ABI error: {0}")]
    HostCallError(String),

    /// Serialization or deserialization error during ABI boundary data transfer.
    #[error("Serialization error: {0}")]
    Serialization(String),

    /// General internal error.
    #[error("Internal plugin error: {0}")]
    Internal(String),
}
