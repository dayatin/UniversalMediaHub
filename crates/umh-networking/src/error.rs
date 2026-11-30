//! Network Error Types for Universal Media Hub (UMH).
//!
//! Provides comprehensive error handling for socket transport, framing,
//! keep-alive heartbeats, and connection state machines.

use thiserror::Error;

/// Result type alias for UMH networking operations.
pub type Result<T> = std::result::Result<T, NetworkError>;

/// Error taxonomy for socket transport and packet framing.
#[derive(Debug, Error)]
pub enum NetworkError {
    /// Underlying I/O error on TCP socket or stream.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Framing or packet encoding/decoding failure.
    #[error("Framing error: {0}")]
    Framing(String),

    /// Packet payload exceeded the maximum allowable ceiling.
    #[error("Payload too large: size {size} bytes exceeds maximum {max_allowed} bytes")]
    PayloadTooLarge {
        /// Actual size attempted.
        size: usize,
        /// Maximum ceiling permitted.
        max_allowed: usize,
    },

    /// Payload checksum verification failed, indicating corruption or tampering.
    #[error("Tampered or corrupted payload: checksum mismatch")]
    TamperedPayload,

    /// Frame header checksum verification failed.
    #[error("Corrupted frame header: checksum mismatch")]
    HeaderChecksumMismatch,

    /// Frame uses an unsupported protocol version.
    #[error("Unsupported protocol version: {0}")]
    UnsupportedVersion(u16),

    /// Frame specifies an unknown message type code.
    #[error("Invalid message type code: {0}")]
    InvalidMessageType(u16),

    /// Connection was closed by the remote peer.
    #[error("Connection closed by peer")]
    ConnectionClosed,

    /// Connection or handshake operation timed out.
    #[error("Connection timed out: {0}")]
    Timeout(String),

    /// Illegal connection state machine transition.
    #[error("Invalid connection state transition: from {from} to {to}")]
    InvalidStateTransition {
        /// Starting state.
        from: String,
        /// Target state.
        to: String,
    },

    /// Keep-alive heartbeat stalled beyond allowed threshold.
    #[error("Heartbeat stalled: {0}")]
    HeartbeatStalled(String),

    /// Transport-level failure.
    #[error("Transport error: {0}")]
    Transport(String),

    /// Local discovery or mDNS protocol error.
    #[error("Discovery error: {0}")]
    Discovery(String),

    /// All connection tiers (LAN, Remote, Overlay, Relay) failed.
    #[error("All connection tiers exhausted")]
    AllTiersExhausted,

    /// Blind relay connection or protocol error.
    #[error("Relay error: {0}")]
    Relay(String),

    /// Relay admission ticket is expired, forged, or invalid.
    #[error("Invalid relay ticket: {0}")]
    InvalidRelayTicket(String),

    /// Relay admission ticket was replayed (ticket ID already used).
    #[error("Relay ticket replayed: ticket nonce has already been consumed")]
    RelayTicketReplayed,

    /// Maximum active relay streams capacity exceeded.
    #[error("Relay stream capacity exceeded")]
    RelayCapacityExceeded,
}

impl From<NetworkError> for umh_core::error::UMHError {
    fn from(err: NetworkError) -> Self {
        match err {
            NetworkError::Io(e) => umh_core::error::UMHError::StorageIo(e.to_string()),
            NetworkError::AllTiersExhausted => umh_core::error::UMHError::AllTiersExhausted,
            NetworkError::Relay(s) => umh_core::error::UMHError::RelayConnectionFailed(s),
            NetworkError::InvalidRelayTicket(s) => umh_core::error::UMHError::InvalidRelayTicket(s),
            NetworkError::RelayTicketReplayed => {
                umh_core::error::UMHError::InvalidRelayTicket("Ticket replayed".into())
            }
            NetworkError::RelayCapacityExceeded => umh_core::error::UMHError::RateLimited {
                retry_after_secs: 30,
            },
            NetworkError::Timeout(s) | NetworkError::HeartbeatStalled(s) => {
                umh_core::error::UMHError::SessionStalled(s)
            }
            NetworkError::TamperedPayload | NetworkError::HeaderChecksumMismatch => {
                umh_core::error::UMHError::ChunkChecksumMismatch {
                    expected: "valid_blake3".into(),
                    actual: "corrupted_checksum".into(),
                }
            }
            other => umh_core::error::UMHError::Internal(other.to_string()),
        }
    }
}
