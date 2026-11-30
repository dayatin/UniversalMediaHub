//! Error types for the `umh-federation` multi-hub cryptographic federation subsystem (`FR-ADV-004`, `NFR-SEC-003`).

use thiserror::Error;

/// Result alias for federation operations.
pub type FederationResult<T> = Result<T, FederationError>;

/// Comprehensive error enumeration for the federation subsystem.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FederationError {
    /// Mutual cryptographic handshake or pairing failed.
    #[error("Federation pairing failed: {0}")]
    PairingFailed(String),

    /// Ed25519 cryptographic signature verification failed.
    #[error("Cryptographic signature verification failed: {0}")]
    SignatureInvalid(String),

    /// A remote peer attempted a write, delete, or mutation operation (strictly read-only invariant).
    #[error(
        "Read-Only violation: remote federated peers are forbidden from mutating local state: {0}"
    )]
    ReadOnlyViolation(String),

    /// The federation link to the requested peer has been revoked.
    #[error("Federation link to peer '{peer_id}' is revoked: {reason}")]
    PeerRevoked {
        /// Identifier of the revoked peer hub.
        peer_id: String,
        /// Reason for revocation.
        reason: String,
    },

    /// The requested peer hub was not found in the federation registry.
    #[error("Federated peer '{0}' not found")]
    PeerNotFound(String),

    /// The capability token has expired or is invalid.
    #[error("Federation capability token expired or invalid: {0}")]
    TokenExpired(String),

    /// The requested operation exceeds the granted capability scopes.
    #[error("Capability scope unauthorized: {0}")]
    ScopeUnauthorized(String),

    /// The remote peer is currently unreachable or offline.
    #[error("Federated peer '{0}' is unreachable or offline")]
    PeerUnreachable(String),

    /// Audit log tamper detection detected broken BLAKE3 hash chain.
    #[error("Federation audit log integrity compromised at sequence {sequence}: expected {expected}, calculated {actual}")]
    TamperedAuditChain {
        /// Sequence number where tamper was detected.
        sequence: u64,
        /// Expected BLAKE3 hash.
        expected: String,
        /// Actual calculated hash.
        actual: String,
    },

    /// General internal federation error.
    #[error("Internal federation error: {0}")]
    Internal(String),
}
