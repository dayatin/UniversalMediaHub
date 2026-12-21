//! Removable-drive and storage-root lifecycle reconciliation (`FR-STR-007`, `FR-MESH-005`).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{info, warn};
use umh_storage::{StorageRootStatus, StorageStudioManager};

/// Summary of a single root health reconciliation pass across all enrolled local/removable roots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RootReconciliationReport {
    /// Total enrolled roots inspected.
    pub total_roots: usize,
    /// Roots currently online/active.
    pub active_roots: usize,
    /// Roots currently offline/unmounted (metadata preserved).
    pub offline_roots: usize,
    /// Root IDs that transitioned from online -> offline in this pass.
    pub newly_offline: Vec<String>,
    /// Root IDs that transitioned from offline -> active in this pass.
    pub newly_online: Vec<String>,
}

/// Probes every enrolled local/removable storage root via [`StorageStudioManager::probe_root`],
/// transitioning vanished volumes to [`StorageRootStatus::Offline`] without deleting metadata and
/// restoring returned volumes to [`StorageRootStatus::Active`].
#[must_use]
pub fn reconcile_enrolled_roots(manager: &Arc<StorageStudioManager>) -> RootReconciliationReport {
    let existing = manager.list_roots();
    let mut active_roots = 0usize;
    let mut offline_roots = 0usize;
    let mut newly_offline = Vec::new();
    let mut newly_online = Vec::new();

    for root in &existing {
        let prev_status = root.status;
        match manager.probe_root(&root.root_id) {
            Ok(probe) => {
                if probe.status == StorageRootStatus::Offline {
                    offline_roots += 1;
                    if prev_status != StorageRootStatus::Offline {
                        warn!(
                            root_id = %root.root_id,
                            root_name = %root.name,
                            path = %root.canonical_host_path,
                            "Storage root became offline/unmounted; preserving metadata"
                        );
                        newly_offline.push(root.root_id.clone());
                    }
                } else {
                    active_roots += 1;
                    if prev_status == StorageRootStatus::Offline {
                        info!(
                            root_id = %root.root_id,
                            root_name = %root.name,
                            path = %root.canonical_host_path,
                            "Storage root reconnected and restored to Active"
                        );
                        newly_online.push(root.root_id.clone());
                    }
                }
            }
            Err(err) => {
                warn!(
                    root_id = %root.root_id,
                    error = %err,
                    "Failed probing storage root during lifecycle reconciliation"
                );
            }
        }
    }

    RootReconciliationReport {
        total_roots: existing.len(),
        active_roots,
        offline_roots,
        newly_offline,
        newly_online,
    }
}
