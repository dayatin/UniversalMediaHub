//! Storage Root Repository.
//!
//! Provides type-safe persistence operations for storage root descriptors, status lifecycle
//! updates, and disk quota monitoring.
//!
//! Conforms to `ADR-002`, `FR-STR-001`, and `FR-STR-002`.

use tracing::{debug, info};
use umh_core::error::UMHError;

use crate::db::SqliteDb;
use crate::repository::models::StorageRootRecord;
use crate::StorageRootStatus;

/// Repository for managing storage roots in SQLite.
#[derive(Debug, Clone)]
pub struct StorageRootRepository {
    db: SqliteDb,
}

impl StorageRootRepository {
    /// Create a new `StorageRootRepository` using the given database manager.
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    /// Insert a new storage root record into the catalog.
    pub async fn create(&self, root: &StorageRootRecord) -> Result<(), UMHError> {
        debug!(root_id = %root.root_id, name = %root.name, path = %root.path, "Inserting storage root");
        sqlx::query(
            "INSERT INTO storage_roots (\
                root_id, name, path, storage_class, access_mode, status, total_bytes, used_bytes, created_at, updated_at\
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?);",
        )
        .bind(&root.root_id)
        .bind(&root.name)
        .bind(&root.path)
        .bind(&root.storage_class)
        .bind(&root.access_mode)
        .bind(&root.status)
        .bind(root.total_bytes)
        .bind(root.used_bytes)
        .bind(&root.created_at)
        .bind(&root.updated_at)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to insert storage root '{}': {e}", root.root_id)))?;

        info!(root_id = %root.root_id, "Storage root registered successfully");
        Ok(())
    }

    /// Retrieve a storage root record by its UUID.
    pub async fn get_by_id(&self, root_id: &str) -> Result<Option<StorageRootRecord>, UMHError> {
        let record = sqlx::query_as::<_, StorageRootRecord>(
            "SELECT root_id, name, path, storage_class, access_mode, status, total_bytes, used_bytes, created_at, updated_at \
             FROM storage_roots WHERE root_id = ?;",
        )
        .bind(root_id)
        .fetch_optional(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to query storage root '{root_id}': {e}")))?;

        Ok(record)
    }

    /// Retrieve a storage root record by its local filesystem path.
    pub async fn get_by_path(&self, path: &str) -> Result<Option<StorageRootRecord>, UMHError> {
        let record = sqlx::query_as::<_, StorageRootRecord>(
            "SELECT root_id, name, path, storage_class, access_mode, status, total_bytes, used_bytes, created_at, updated_at \
             FROM storage_roots WHERE path = ?;",
        )
        .bind(path)
        .fetch_optional(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to query storage root by path '{path}': {e}")))?;

        Ok(record)
    }

    /// List all registered storage roots ordered by creation timestamp.
    pub async fn list_all(&self) -> Result<Vec<StorageRootRecord>, UMHError> {
        let records = sqlx::query_as::<_, StorageRootRecord>(
            "SELECT root_id, name, path, storage_class, access_mode, status, total_bytes, used_bytes, created_at, updated_at \
             FROM storage_roots ORDER BY created_at ASC;",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list storage roots: {e}")))?;

        Ok(records)
    }

    /// Update the 7-state lifecycle status of a storage root (`FR-STR-002`).
    pub async fn update_status(
        &self,
        root_id: &str,
        status: StorageRootStatus,
        updated_at: &str,
    ) -> Result<bool, UMHError> {
        let status_str = format!("{status:?}");
        debug!(root_id = %root_id, new_status = %status_str, "Updating storage root status");

        let result =
            sqlx::query("UPDATE storage_roots SET status = ?, updated_at = ? WHERE root_id = ?;")
                .bind(&status_str)
                .bind(updated_at)
                .bind(root_id)
                .execute(self.db.write_pool())
                .await
                .map_err(|e| {
                    UMHError::Database(format!("Failed to update status for '{root_id}': {e}"))
                })?;

        Ok(result.rows_affected() > 0)
    }

    /// Update capacity and allocated storage usage for a storage root.
    pub async fn update_usage(
        &self,
        root_id: &str,
        total_bytes: Option<i64>,
        used_bytes: Option<i64>,
        updated_at: &str,
    ) -> Result<bool, UMHError> {
        let result = sqlx::query(
            "UPDATE storage_roots SET total_bytes = ?, used_bytes = ?, updated_at = ? WHERE root_id = ?;",
        )
        .bind(total_bytes)
        .bind(used_bytes)
        .bind(updated_at)
        .bind(root_id)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to update usage for '{root_id}': {e}")))?;

        Ok(result.rows_affected() > 0)
    }

    /// Delete a storage root and all associated cascade permissions/files.
    pub async fn delete(&self, root_id: &str) -> Result<bool, UMHError> {
        info!(root_id = %root_id, "Deleting storage root from catalog");
        let result = sqlx::query("DELETE FROM storage_roots WHERE root_id = ?;")
            .bind(root_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| {
                UMHError::Database(format!("Failed to delete storage root '{root_id}': {e}"))
            })?;

        Ok(result.rows_affected() > 0)
    }
}
