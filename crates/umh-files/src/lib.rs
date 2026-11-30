//! `umh-files`: Universal file platform, chunked resumable transfers, and versioning for Universal Media Hub.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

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
