//! Independent Universal Device Node runtime (`UniversalNodeRuntime`) (`FR-MESH-001`, `FR-MESH-002`).

#![forbid(unsafe_code)]

use axum::Router;
use serde::{Deserialize, Serialize};
use std::future::Future;
use tracing::{info, warn};
use umh_api::{build_router, ApiServer, ApiServerConfig, AppState, NodeRole};
use umh_core::error::UMHError;
use umh_storage::{db::SqliteDb, EnrollRootRequest, StorageRootStatus, StorageRootView};

use crate::config::{NodeConfig, NodeRootSpec};
use crate::identity::NodeIdentityStore;
use crate::lifecycle::{reconcile_enrolled_roots, RootReconciliationReport};

/// Point-in-time health and capability snapshot of a running [`UniversalNodeRuntime`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeHealthSnapshot {
    /// Cryptographic device identity (64-char BLAKE3 hex digest of Ed25519 public key).
    pub device_id: String,
    /// Human-verifiable pairing fingerprint (`UMH-DEV-XXXX-XXXX-XXXX`).
    pub visual_fingerprint: String,
    /// Human-readable node label.
    pub node_name: String,
    /// `true` when operating independently without a central Primary Hub.
    pub standalone_mode: bool,
    /// Optional Primary Hub URL when Hub-connected.
    pub optional_hub_url: Option<String>,
    /// Total enrolled storage roots.
    pub total_roots: usize,
    /// Online/active storage roots.
    pub active_roots: usize,
    /// Offline/unmounted storage roots (metadata preserved).
    pub offline_roots: usize,
}

/// Lightweight, self-contained Universal Device Node runtime.
///
/// Boots locally with zero mandatory central server:
/// - Persists an Ed25519/X25519 device identity in `data_dir/node_identity.json`
/// - Opens an authoritative local SQLite WAL database in `data_dir/umh-node.db`
/// - Reloads previously enrolled storage roots and enrolls any new configured local roots
/// - Reconciles removable-drive online/offline transitions without losing metadata
/// - Exposes the full `/api/v1/*` HTTP/WebSocket router backed by unified `StorageBackend`
pub struct UniversalNodeRuntime {
    config: NodeConfig,
    state: AppState,
}

impl UniversalNodeRuntime {
    /// Boots a standalone [`UniversalNodeRuntime`] from [`NodeConfig`].
    ///
    /// # Errors
    /// Returns [`UMHError`] if `data_dir`, cryptographic identity, SQLite WAL migrations,
    /// or persisted root loading fails.
    pub async fn boot(config: NodeConfig) -> Result<Self, UMHError> {
        std::fs::create_dir_all(&config.data_dir).map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed creating node data_dir '{}': {e}",
                config.data_dir.display()
            ))
        })?;

        let keypair = NodeIdentityStore::load_or_create(&config.identity_path())?;
        let device_id = keypair.device_id();

        let db = SqliteDb::open_and_migrate(config.database_path()).await?;

        let api_cfg = ApiServerConfig {
            bind_addr: config.bind_addr.clone(),
            node_role: NodeRole::StorageNode,
            ..ApiServerConfig::default()
        };
        let state = AppState::new(api_cfg, keypair, Some(db));

        let restored = state
            .storage_manager
            .load_persisted_roots(&device_id)
            .await?;

        let mut runtime = Self { config, state };

        // Enroll any declarative startup roots not yet registered (idempotent by canonical path).
        let startup_roots = runtime.config.initial_roots.clone();
        for spec in startup_roots {
            if let Err(err) = runtime.enroll_local_root_if_missing(&spec).await {
                warn!(
                    root_name = %spec.name,
                    path = %spec.path.display(),
                    error = %err,
                    "Skipped startup storage root enrollment"
                );
            }
        }

        let report = runtime.reconcile_roots_once();
        info!(
            device_id = %device_id,
            node_name = %runtime.config.node_name,
            standalone = runtime.config.optional_hub_url.is_none(),
            restored_roots = restored,
            total_roots = report.total_roots,
            active_roots = report.active_roots,
            offline_roots = report.offline_roots,
            "Universal Device Node (umh-node) booted"
        );

        Ok(runtime)
    }

    /// Returns this node's stable cryptographic device identifier (64-char BLAKE3 hex digest).
    #[must_use]
    pub fn device_id(&self) -> String {
        self.state.device_id()
    }

    /// Returns this node's human-verifiable pairing fingerprint (`UMH-DEV-XXXX-XXXX-XXXX`).
    #[must_use]
    pub fn visual_fingerprint(&self) -> String {
        self.state.device_keypair.visual_fingerprint()
    }

    /// Returns the active [`NodeConfig`].
    #[must_use]
    pub fn config(&self) -> &NodeConfig {
        &self.config
    }

    /// Returns a reference to the underlying [`AppState`].
    #[must_use]
    pub fn state(&self) -> &AppState {
        &self.state
    }

    /// Builds the Axum HTTP/WebSocket [`Router`] serving this node's local API.
    pub fn router(&self) -> Router {
        build_router(self.state.clone())
    }

    /// Enrolls a local/removable directory as an authorized storage root enforced by `StorageSandbox`.
    ///
    /// # Errors
    /// Returns [`UMHError`] if the directory fails `StorageSandbox` validation or persistence.
    pub async fn enroll_local_root(
        &self,
        spec: &NodeRootSpec,
    ) -> Result<StorageRootView, UMHError> {
        let host_id = self.device_id();
        self.state
            .storage_manager
            .enroll_root(
                EnrollRootRequest {
                    name: spec.name.clone(),
                    path: spec.path.to_string_lossy().to_string(),
                    storage_class: spec.storage_class,
                    access_mode: Some(spec.access_mode),
                    quota_bytes: spec.quota_bytes,
                    versioning_enabled: Some(spec.versioning_enabled),
                },
                &host_id,
            )
            .await
    }

    async fn enroll_local_root_if_missing(
        &mut self,
        spec: &NodeRootSpec,
    ) -> Result<Option<StorageRootView>, UMHError> {
        let canonical = std::fs::canonicalize(&spec.path)
            .unwrap_or_else(|_| spec.path.clone())
            .to_string_lossy()
            .to_string();
        let already = self
            .state
            .storage_manager
            .list_roots()
            .into_iter()
            .any(|r| r.canonical_host_path == canonical);
        if already {
            return Ok(None);
        }
        let view = self.enroll_local_root(spec).await?;
        Ok(Some(view))
    }

    /// Runs a single synchronous removable-drive / offline-root reconciliation pass across all roots.
    #[must_use]
    pub fn reconcile_roots_once(&self) -> RootReconciliationReport {
        reconcile_enrolled_roots(&self.state.storage_manager)
    }

    /// Returns a point-in-time [`NodeHealthSnapshot`].
    #[must_use]
    pub fn health_snapshot(&self) -> NodeHealthSnapshot {
        let roots = self.state.storage_manager.list_roots();
        let offline = roots
            .iter()
            .filter(|r| r.status == StorageRootStatus::Offline)
            .count();
        let active = roots.len().saturating_sub(offline);
        NodeHealthSnapshot {
            device_id: self.device_id(),
            visual_fingerprint: self.visual_fingerprint(),
            node_name: self.config.node_name.clone(),
            standalone_mode: self.config.optional_hub_url.is_none(),
            optional_hub_url: self.config.optional_hub_url.clone(),
            total_roots: roots.len(),
            active_roots: active,
            offline_roots: offline,
        }
    }

    /// Starts the background removable-drive health monitor and serves the HTTP/WS API until `shutdown` completes.
    ///
    /// # Errors
    /// Returns [`UMHError`] if binding the TCP listener or serving fails.
    pub async fn serve<F>(self, shutdown: F) -> Result<(), UMHError>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let manager = self.state.storage_manager.clone();
        let poll_interval = self.config.removable_poll_interval();
        let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel::<()>();

        let monitor_handle = tokio::spawn(async move {
            let mut ticker = tokio::time::interval(poll_interval);
            ticker.tick().await;
            loop {
                tokio::select! {
                    _ = ticker.tick() => {
                        let _ = reconcile_enrolled_roots(&manager);
                    }
                    _ = &mut stop_rx => {
                        break;
                    }
                }
            }
        });

        let server = ApiServer::new(self.state);
        let serve_res = server.run_with_shutdown(shutdown).await;
        let _ = stop_tx.send(());
        let _ = monitor_handle.await;

        serve_res.map_err(|e| UMHError::Internal(format!("umh-node HTTP server error: {e}")))
    }
}
