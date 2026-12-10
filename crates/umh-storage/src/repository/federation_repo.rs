//! SQLite persistence repository for multi-node storage federation (`Subphase 5.2.1`).

#![forbid(unsafe_code)]

use sqlx::Row;
use umh_core::error::UMHError;

use crate::db::SqliteDb;

/// Persisted remote `StorageNode` / peer hub enrolled on a Primary Hub (`federated_nodes`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedFederatedNode {
    /// Remote node canonical device ID.
    pub node_id: String,
    /// Human-readable display name.
    pub node_name: String,
    /// Remote node operating role (`StorageNode`, `Hybrid`, `PrimaryHub`).
    pub node_role: String,
    /// Remote node's 32-byte Ed25519 verifying key in lowercase hex.
    pub public_key_hex: String,
    /// Base HTTP/HTTPS endpoint URL where this node can be queried.
    pub endpoint_url: String,
    /// Lifecycle status (`connected_read_only`, `pending_verification`, `revoked`).
    pub status: String,
    /// JSON array of remote root descriptors exported by this node.
    pub shared_roots_json: String,
    /// Cached JSON payload of the last verified remote catalog snapshot/projection.
    pub last_catalog_json: Option<String>,
    /// Unix epoch seconds when pairing completed.
    pub established_at_sec: i64,
    /// Unix epoch seconds of last successful contact/sync.
    pub last_seen_sec: i64,
    /// Last sync diagnostic error message if offline/degraded.
    pub last_sync_error: Option<String>,
    /// Whether the node was online at last check.
    pub is_online: bool,
}

/// Persisted trusted Primary Hub authorized to read/sync from this node (`federated_trusted_hubs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedTrustedHub {
    /// Inviter Primary Hub canonical device ID.
    pub hub_id: String,
    /// Display name of the Primary Hub.
    pub hub_name: String,
    /// Hub's 32-byte Ed25519 verifying key in lowercase hex.
    pub hub_public_key_hex: String,
    /// Hub's advertised endpoint URL.
    pub hub_endpoint_url: String,
    /// Trust status (`connected_read_only`, `revoked`).
    pub status: String,
    /// JSON array of local root IDs exposed to this Hub (`["*"]` = all read-only).
    pub allowed_root_ids_json: String,
    /// Unix epoch seconds established.
    pub established_at_sec: i64,
    /// Unix epoch seconds of most recent authenticated Hub RPC.
    pub last_sync_sec: i64,
}

/// Repository persisting federated peer nodes and trusted hubs in SQLite.
#[derive(Debug, Clone)]
pub struct FederationRepository {
    db: SqliteDb,
}

impl FederationRepository {
    /// Constructs a new `FederationRepository`.
    #[must_use]
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    /// Inserts or updates an enrolled remote peer node.
    ///
    /// # Errors
    /// Returns `UMHError::Database` on SQLite write failure.
    pub async fn upsert_node(&self, node: &PersistedFederatedNode) -> Result<(), UMHError> {
        sqlx::query(
            r#"
            INSERT INTO federated_nodes (
                node_id, node_name, node_role, public_key_hex, endpoint_url, status,
                shared_roots_json, last_catalog_json, established_at_sec, last_seen_sec,
                last_sync_error, is_online
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(node_id) DO UPDATE SET
                node_name = excluded.node_name,
                node_role = excluded.node_role,
                public_key_hex = excluded.public_key_hex,
                endpoint_url = excluded.endpoint_url,
                status = excluded.status,
                shared_roots_json = excluded.shared_roots_json,
                last_catalog_json = COALESCE(excluded.last_catalog_json, federated_nodes.last_catalog_json),
                last_seen_sec = excluded.last_seen_sec,
                last_sync_error = excluded.last_sync_error,
                is_online = excluded.is_online
            "#,
        )
        .bind(&node.node_id)
        .bind(&node.node_name)
        .bind(&node.node_role)
        .bind(&node.public_key_hex)
        .bind(&node.endpoint_url)
        .bind(&node.status)
        .bind(&node.shared_roots_json)
        .bind(&node.last_catalog_json)
        .bind(node.established_at_sec)
        .bind(node.last_seen_sec)
        .bind(&node.last_sync_error)
        .bind(if node.is_online { 1_i64 } else { 0_i64 })
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to upsert federated_node: {e}")))?;
        Ok(())
    }

    /// Lists all persisted peer nodes ordered by establishment time.
    ///
    /// # Errors
    /// Returns `UMHError::Database` on SQLite read failure.
    pub async fn list_nodes(&self) -> Result<Vec<PersistedFederatedNode>, UMHError> {
        let rows = sqlx::query(
            r#"
            SELECT node_id, node_name, node_role, public_key_hex, endpoint_url, status,
                   shared_roots_json, last_catalog_json, established_at_sec, last_seen_sec,
                   last_sync_error, is_online
            FROM federated_nodes
            ORDER BY established_at_sec ASC
            "#,
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list federated_nodes: {e}")))?;

        Ok(rows
            .into_iter()
            .map(|r| PersistedFederatedNode {
                node_id: r.get(0),
                node_name: r.get(1),
                node_role: r.get(2),
                public_key_hex: r.get(3),
                endpoint_url: r.get(4),
                status: r.get(5),
                shared_roots_json: r.get(6),
                last_catalog_json: r.get(7),
                established_at_sec: r.get(8),
                last_seen_sec: r.get(9),
                last_sync_error: r.get(10),
                is_online: r.get::<i64, _>(11) != 0,
            })
            .collect())
    }

    /// Deletes a persisted federated node cleanly.
    ///
    /// # Errors
    /// Returns `UMHError::Database` on SQLite write failure.
    pub async fn delete_node(&self, node_id: &str) -> Result<bool, UMHError> {
        let res = sqlx::query("DELETE FROM federated_nodes WHERE node_id = ?1")
            .bind(node_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| UMHError::Database(format!("Failed to delete federated_node: {e}")))?;
        Ok(res.rows_affected() > 0)
    }

    /// Inserts or updates a trusted Primary Hub record on this StorageNode.
    ///
    /// # Errors
    /// Returns `UMHError::Database` on SQLite write failure.
    pub async fn upsert_trusted_hub(&self, hub: &PersistedTrustedHub) -> Result<(), UMHError> {
        sqlx::query(
            r#"
            INSERT INTO federated_trusted_hubs (
                hub_id, hub_name, hub_public_key_hex, hub_endpoint_url, status,
                allowed_root_ids_json, established_at_sec, last_sync_sec
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(hub_id) DO UPDATE SET
                hub_name = excluded.hub_name,
                hub_public_key_hex = excluded.hub_public_key_hex,
                hub_endpoint_url = excluded.hub_endpoint_url,
                status = excluded.status,
                allowed_root_ids_json = excluded.allowed_root_ids_json,
                last_sync_sec = excluded.last_sync_sec
            "#,
        )
        .bind(&hub.hub_id)
        .bind(&hub.hub_name)
        .bind(&hub.hub_public_key_hex)
        .bind(&hub.hub_endpoint_url)
        .bind(&hub.status)
        .bind(&hub.allowed_root_ids_json)
        .bind(hub.established_at_sec)
        .bind(hub.last_sync_sec)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to upsert trusted_hub: {e}")))?;
        Ok(())
    }

    /// Lists all trusted Primary Hubs configured on this node.
    ///
    /// # Errors
    /// Returns `UMHError::Database` on SQLite read failure.
    pub async fn list_trusted_hubs(&self) -> Result<Vec<PersistedTrustedHub>, UMHError> {
        let rows = sqlx::query(
            r#"
            SELECT hub_id, hub_name, hub_public_key_hex, hub_endpoint_url, status,
                   allowed_root_ids_json, established_at_sec, last_sync_sec
            FROM federated_trusted_hubs
            ORDER BY established_at_sec ASC
            "#,
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list trusted_hubs: {e}")))?;

        Ok(rows
            .into_iter()
            .map(|r| PersistedTrustedHub {
                hub_id: r.get(0),
                hub_name: r.get(1),
                hub_public_key_hex: r.get(2),
                hub_endpoint_url: r.get(3),
                status: r.get(4),
                allowed_root_ids_json: r.get(5),
                established_at_sec: r.get(6),
                last_sync_sec: r.get(7),
            })
            .collect())
    }

    /// Updates a trusted Hub's status (e.g. `revoked`).
    ///
    /// # Errors
    /// Returns `UMHError::Database` on SQLite write failure.
    pub async fn set_trusted_hub_status(
        &self,
        hub_id: &str,
        status: &str,
    ) -> Result<bool, UMHError> {
        let res = sqlx::query("UPDATE federated_trusted_hubs SET status = ?2 WHERE hub_id = ?1")
            .bind(hub_id)
            .bind(status)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| UMHError::Database(format!("Failed to update trusted_hub: {e}")))?;
        Ok(res.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[tokio::test]
    async fn test_federation_repository_nodes_and_trusted_hubs_lifecycle() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("umh_fed_repo_{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        let db = SqliteDb::open_and_migrate(&dir.join("fed.db"))
            .await
            .unwrap();
        let repo = FederationRepository::new(db.clone());

        let node = PersistedFederatedNode {
            node_id: "node_alpha_001".to_string(),
            node_name: "Basement NAS".to_string(),
            node_role: "StorageNode".to_string(),
            public_key_hex: "aa".repeat(32),
            endpoint_url: "http://127.0.0.1:9001".to_string(),
            status: "connected_read_only".to_string(),
            shared_roots_json: "[]".to_string(),
            last_catalog_json: Some("{\"items\":[]}".to_string()),
            established_at_sec: 1_700_000_000,
            last_seen_sec: 1_700_000_010,
            last_sync_error: None,
            is_online: true,
        };
        repo.upsert_node(&node).await.unwrap();

        let listed = repo.list_nodes().await.unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].node_name, "Basement NAS");
        assert!(listed[0].is_online);

        let hub = PersistedTrustedHub {
            hub_id: "hub_primary_01".to_string(),
            hub_name: "Home Hub".to_string(),
            hub_public_key_hex: "bb".repeat(32),
            hub_endpoint_url: "http://127.0.0.1:8080".to_string(),
            status: "connected_read_only".to_string(),
            allowed_root_ids_json: "[\"*\"]".to_string(),
            established_at_sec: 1_700_000_000,
            last_sync_sec: 1_700_000_020,
        };
        repo.upsert_trusted_hub(&hub).await.unwrap();
        assert_eq!(repo.list_trusted_hubs().await.unwrap().len(), 1);

        assert!(repo
            .set_trusted_hub_status("hub_primary_01", "revoked")
            .await
            .unwrap());
        assert_eq!(repo.list_trusted_hubs().await.unwrap()[0].status, "revoked");

        assert!(repo.delete_node("node_alpha_001").await.unwrap());
        assert!(repo.list_nodes().await.unwrap().is_empty());

        db.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
