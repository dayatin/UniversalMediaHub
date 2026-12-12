//! `umh-federation`: Multi-hub mutual cryptographic federation for Universal Media Hub (`FR-ADV-004`).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod agent_sync;
pub mod audit;
pub mod catalog;
pub mod error;
pub mod manager;
pub mod pairing;
pub mod proxy;
pub mod rbac;
pub mod revocation;
pub mod transfer;

use serde::{Deserialize, Serialize};

pub use agent_sync::{
    compute_agent_index_digest, unix_now_secs, AgentHeartbeatMessage, AgentHubIndexMirror,
    AgentIndexDiffBatch, AgentIndexDiffEntry, AgentIndexDiffKind, AgentLocalIndexTracker,
    AgentStorageFileEntry, AgentWatchedRoot,
};
pub use audit::{FederationAuditEntry, FederationAuditEventType, FederationAuditLedger};
pub use catalog::{
    CatalogSyncEngine, FederatedCatalogSnapshot, FederatedFileEntry, FederatedLibraryMetadata,
    FederatedMediaItem,
};
pub use error::{FederationError, FederationResult};
pub use manager::FederationManager;
pub use pairing::{
    FederatedPeerRecord, FederationInvitation, FederationLinkProposal, PairingCoordinator,
};
pub use proxy::{FederatedPlaybackProxy, FederatedStreamDescriptor, RemotePlaybackRequest};
pub use rbac::{FederatedCapabilityScope, FederatedCapabilityToken};
pub use revocation::{FederationRevocationEngine, RevocationRecord};
pub use transfer::{FederatedFileChunk, FederatedFileManifest, FederatedTransferServer};

/// Federated peer connection status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FederationPeerStatus {
    /// Invitation pending handshake confirmation.
    PendingVerification,
    /// Established active mutual link (Read-Only).
    ConnectedReadOnly,
    /// Revoked unilaterally by administrator.
    Revoked,
}
