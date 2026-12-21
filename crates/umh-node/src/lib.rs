//! Universal Media Hub (UMH) — Lightweight Independent Universal Device Node (`umh-node`).
//!
//! Provides zero-backend standalone device hosting:
//! - Persistent Ed25519 + X25519 cryptographic identity ([`NodeIdentityStore`])
//! - Authoritative local SQLite WAL metadata store
//! - Multi-root local/removable storage enrollment with `StorageSandbox` & `StorageBackend`
//! - Removable-drive online/offline lifecycle reconciliation ([`reconcile_enrolled_roots`])
//! - Standalone HTTP/WebSocket API server ([`UniversalNodeRuntime`])

#![forbid(unsafe_code)]

pub mod config;
pub mod hub_link;
pub mod identity;
pub mod indexer;
pub mod lifecycle;
pub mod runtime;

pub use config::{NodeConfig, NodeRootSpec};
pub use hub_link::{
    enroll_node_with_hub, post_json_to_hub, push_node_heartbeat_and_diff, HubPairingBinding,
    HubSyncNodeInfo, HubSyncReport,
};
pub use identity::NodeIdentityStore;
pub use indexer::{IndexRootReport, MultiRootIndexer};
pub use lifecycle::{reconcile_enrolled_roots, RootReconciliationReport};
pub use runtime::{NodeHealthSnapshot, UniversalNodeRuntime};
