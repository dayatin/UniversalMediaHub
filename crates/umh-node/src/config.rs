//! Configuration types for the independent Universal Device Node (`umh-node`).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;
use umh_storage::{StorageAccessMode, StorageClass};

/// Declarative initial storage root to enroll automatically on node startup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeRootSpec {
    /// Human-readable display name for this storage root.
    pub name: String,
    /// Local or removable filesystem directory path.
    pub path: PathBuf,
    /// Access policy (`ReadWrite` or `ReadOnly`).
    #[serde(default = "default_access_mode")]
    pub access_mode: StorageAccessMode,
    /// Storage hardware class (`LocalDisk`, `RemovableUsb`, etc.).
    #[serde(default)]
    pub storage_class: Option<StorageClass>,
    /// Optional logical quota ceiling in bytes.
    #[serde(default)]
    pub quota_bytes: Option<u64>,
    /// Whether `.umh-versions` archival is enabled on this root.
    #[serde(default)]
    pub versioning_enabled: bool,
}

fn default_access_mode() -> StorageAccessMode {
    StorageAccessMode::ReadWrite
}

/// Runtime configuration for [`crate::UniversalNodeRuntime`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeConfig {
    /// Local directory holding `node_identity.json` and the authoritative SQLite WAL database (`umh-node.db`).
    pub data_dir: PathBuf,
    /// HTTP/WebSocket bind address (e.g. `127.0.0.1:8090` or `0.0.0.0:8090`).
    pub bind_addr: String,
    /// Human-friendly node name advertised in health and pairing metadata.
    pub node_name: String,
    /// Optional local/removable roots to enroll automatically on startup if not already present.
    #[serde(default)]
    pub initial_roots: Vec<NodeRootSpec>,
    /// Polling interval in seconds for removable-drive / offline-root health reconciliation.
    #[serde(default = "default_poll_secs")]
    pub removable_poll_secs: u64,
    /// Optional Primary Hub URL when operating in Hub-connected mode (`None` = zero-backend standalone mesh node).
    #[serde(default)]
    pub optional_hub_url: Option<String>,
}

fn default_poll_secs() -> u64 {
    15
}

impl Default for NodeConfig {
    fn default() -> Self {
        Self {
            data_dir: PathBuf::from("./umh-node-data"),
            bind_addr: "127.0.0.1:8090".to_string(),
            node_name: "UMH Device Node".to_string(),
            initial_roots: Vec::new(),
            removable_poll_secs: default_poll_secs(),
            optional_hub_url: None,
        }
    }
}

impl NodeConfig {
    /// Returns the path to the node's local SQLite WAL database.
    #[must_use]
    pub fn database_path(&self) -> PathBuf {
        self.data_dir.join("umh-node.db")
    }

    /// Returns the path to the node's persisted cryptographic identity file.
    #[must_use]
    pub fn identity_path(&self) -> PathBuf {
        self.data_dir.join("node_identity.json")
    }

    /// Returns the removable-drive health reconciliation interval (clamped to at least 1 second).
    #[must_use]
    pub fn removable_poll_interval(&self) -> Duration {
        Duration::from_secs(self.removable_poll_secs.max(1))
    }
}
