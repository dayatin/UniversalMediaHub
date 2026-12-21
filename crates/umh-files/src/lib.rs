//! `umh-files`: Universal file platform, unified transfer engine, chunked resumable transfers,
//! and versioning for Universal Media Hub.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// Unified Transfer Engine (chunked Range transfers, resume, retry, BLAKE3, throttling & history).
pub mod transfer_engine;

pub use transfer_engine::{
    BandwidthLimiter, EnqueueTransferRequest, RetryPolicy, TransferCheckpoint, TransferError,
    TransferKind, TransferPriority, TransferRecord, TransferState, UnifiedTransferEngine,
};

/// File residency and synchronization state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileResidencyState {
    /// Remote on-demand; zero local bytes cached.
    RemoteOnDemand,
    /// Temporarily cached on local device.
    CachedLocally,
    /// Explicitly pinned for selective offline sync.
    PinnedOffline,
    /// Host node offline or volume unmounted.
    Unavailable,
}
