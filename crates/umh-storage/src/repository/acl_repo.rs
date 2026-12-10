//! Granular Per-Root & Per-Library ACL Grant Repository (`Subphase 1.2.2`, `FR-IAM-008`).

use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tracing::debug;
use umh_core::error::UMHError;

use crate::db::SqliteDb;

/// Persisted ACL grant record in SQLite (`root_acl_grants`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct PersistedRootAclRecord {
    /// Deterministic/unique grant ID.
    pub grant_id: String,
    /// Storage root ID targeted by this grant.
    pub root_id: String,
    /// Principal kind (`account` or `role`).
    pub principal_type: String,
    /// Account ID or role name (`guest_user`, `standard_user`, `host_admin`, `super_admin`).
    pub principal_id: String,
    /// Effective permission level (`none`, `read_only`, `read_write`).
    pub permission: String,
    /// Unix epoch seconds created.
    pub created_at: i64,
    /// Unix epoch seconds last modified.
    pub updated_at: i64,
}

/// Repository providing durable SQLite CRUD for `root_acl_grants`.
#[derive(Debug, Clone)]
pub struct RootAclRepository {
    db: SqliteDb,
}

impl RootAclRepository {
    /// Creates a new `RootAclRepository` backed by the provided `SqliteDb`.
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    /// Inserts or updates a per-root ACL grant for `(root_id, principal_type, principal_id)`.
    pub async fn upsert_grant(&self, rec: &PersistedRootAclRecord) -> Result<(), UMHError> {
        debug!(
            root_id = %rec.root_id,
            principal_type = %rec.principal_type,
            principal_id = %rec.principal_id,
            permission = %rec.permission,
            "Persisting storage root ACL grant"
        );
        sqlx::query(
            "INSERT INTO root_acl_grants (\
                grant_id, root_id, principal_type, principal_id, permission, created_at, updated_at\
             ) VALUES (?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(root_id, principal_type, principal_id) DO UPDATE SET \
                permission = excluded.permission, \
                updated_at = excluded.updated_at;",
        )
        .bind(&rec.grant_id)
        .bind(&rec.root_id)
        .bind(&rec.principal_type)
        .bind(&rec.principal_id)
        .bind(&rec.permission)
        .bind(rec.created_at)
        .bind(rec.updated_at)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| {
            UMHError::Database(format!(
                "Failed to upsert ACL grant for root '{}': {e}",
                rec.root_id
            ))
        })?;
        Ok(())
    }

    /// Lists all persisted ACL grants across all storage roots.
    pub async fn list_all(&self) -> Result<Vec<PersistedRootAclRecord>, UMHError> {
        sqlx::query_as::<_, PersistedRootAclRecord>(
            "SELECT grant_id, root_id, principal_type, principal_id, permission, created_at, updated_at \
             FROM root_acl_grants ORDER BY root_id ASC, created_at ASC;",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list ACL grants: {e}")))
    }

    /// Deletes a specific `(root_id, principal_type, principal_id)` grant.
    pub async fn delete_grant(
        &self,
        root_id: &str,
        principal_type: &str,
        principal_id: &str,
    ) -> Result<bool, UMHError> {
        let res = sqlx::query(
            "DELETE FROM root_acl_grants WHERE root_id = ? AND principal_type = ? AND principal_id = ?;",
        )
        .bind(root_id)
        .bind(principal_type)
        .bind(principal_id)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to delete ACL grant: {e}")))?;
        Ok(res.rows_affected() > 0)
    }

    /// Deletes all ACL grants associated with an unmounted/revoked storage root.
    pub async fn delete_grants_for_root(&self, root_id: &str) -> Result<u64, UMHError> {
        let res = sqlx::query("DELETE FROM root_acl_grants WHERE root_id = ?;")
            .bind(root_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| {
                UMHError::Database(format!("Failed to delete ACL grants for '{root_id}': {e}"))
            })?;
        Ok(res.rows_affected())
    }
}
