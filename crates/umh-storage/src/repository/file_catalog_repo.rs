//! Virtual Filesystem File Catalog and Content Blob Repository.
//!
//! Provides persistence, queries, and content deduplication lookup for files and blobs.
//! Conforms to `ADR-002`, `FR-FIL-001`, `FR-FIL-003`, and `FR-FIL-004`.

use sqlx::{Sqlite, Transaction};
use tracing::debug;
use umh_core::error::UMHError;

use crate::db::SqliteDb;
use crate::repository::models::{FileBlobRecord, FileRecord};

/// Repository managing files and deduplication blobs in SQLite.
#[derive(Debug, Clone)]
pub struct FileCatalogRepository {
    db: SqliteDb,
}

impl FileCatalogRepository {
    /// Create a new `FileCatalogRepository` with the given database manager.
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    /// Insert or update a content-addressed deduplication blob.
    pub async fn upsert_blob(&self, blob: &FileBlobRecord) -> Result<(), UMHError> {
        debug!(blob_id = %blob.blob_id, size = blob.file_size, "Upserting content blob");
        sqlx::query(
            "INSERT INTO file_blobs (blob_id, file_size, sample_blake3, full_blake3, first_seen_at) \
             VALUES (?, ?, ?, ?, ?) \
             ON CONFLICT(blob_id) DO UPDATE SET file_size = excluded.file_size;",
        )
        .bind(&blob.blob_id)
        .bind(blob.file_size)
        .bind(&blob.sample_blake3)
        .bind(&blob.full_blake3)
        .bind(&blob.first_seen_at)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to upsert blob '{}': {e}", blob.blob_id)))?;

        Ok(())
    }

    /// Retrieve a content blob by its BLAKE3 hash hex.
    pub async fn get_blob_by_id(&self, blob_id: &str) -> Result<Option<FileBlobRecord>, UMHError> {
        let record = sqlx::query_as::<_, FileBlobRecord>(
            "SELECT blob_id, file_size, sample_blake3, full_blake3, first_seen_at \
             FROM file_blobs WHERE blob_id = ?;",
        )
        .bind(blob_id)
        .fetch_optional(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to query blob '{blob_id}': {e}")))?;

        Ok(record)
    }

    /// Query for an existing blob matching file size and Tier-1 32-byte sparse sample hash.
    ///
    /// Implements Tier-1 fast deduplication lookup (`FR-FIL-003`).
    pub async fn find_blob_by_size_and_sample(
        &self,
        file_size: i64,
        sample_blake3: &[u8],
    ) -> Result<Option<FileBlobRecord>, UMHError> {
        let record = sqlx::query_as::<_, FileBlobRecord>(
            "SELECT blob_id, file_size, sample_blake3, full_blake3, first_seen_at \
             FROM file_blobs WHERE file_size = ? AND sample_blake3 = ? LIMIT 1;",
        )
        .bind(file_size)
        .bind(sample_blake3)
        .fetch_optional(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to query blob by size and sample: {e}")))?;

        Ok(record)
    }

    /// Upsert a file record into the catalog on the `WritePool`.
    pub async fn upsert_file(&self, file: &FileRecord) -> Result<(), UMHError> {
        debug!(
            file_id = %file.file_id,
            root_id = %file.storage_root_id,
            rel_path = %file.relative_path,
            "Upserting file record"
        );

        sqlx::query(
            "INSERT INTO files (\
                file_id, storage_root_id, relative_path, filename, blob_id, file_size, mime_type, mtime, is_directory, is_deleted, indexed_at\
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(storage_root_id, relative_path) DO UPDATE SET \
                filename = excluded.filename, \
                blob_id = excluded.blob_id, \
                file_size = excluded.file_size, \
                mime_type = excluded.mime_type, \
                mtime = excluded.mtime, \
                is_directory = excluded.is_directory, \
                is_deleted = excluded.is_deleted, \
                indexed_at = excluded.indexed_at;",
        )
        .bind(&file.file_id)
        .bind(&file.storage_root_id)
        .bind(&file.relative_path)
        .bind(&file.filename)
        .bind(&file.blob_id)
        .bind(file.file_size)
        .bind(&file.mime_type)
        .bind(file.mtime)
        .bind(file.is_directory)
        .bind(file.is_deleted)
        .bind(&file.indexed_at)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to upsert file '{}': {e}", file.file_id)))?;

        Ok(())
    }

    /// Upsert a file record within an active database transaction.
    pub async fn upsert_file_tx(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        file: &FileRecord,
    ) -> Result<(), UMHError> {
        sqlx::query(
            "INSERT INTO files (\
                file_id, storage_root_id, relative_path, filename, blob_id, file_size, mime_type, mtime, is_directory, is_deleted, indexed_at\
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(storage_root_id, relative_path) DO UPDATE SET \
                filename = excluded.filename, \
                blob_id = excluded.blob_id, \
                file_size = excluded.file_size, \
                mime_type = excluded.mime_type, \
                mtime = excluded.mtime, \
                is_directory = excluded.is_directory, \
                is_deleted = excluded.is_deleted, \
                indexed_at = excluded.indexed_at;",
        )
        .bind(&file.file_id)
        .bind(&file.storage_root_id)
        .bind(&file.relative_path)
        .bind(&file.filename)
        .bind(&file.blob_id)
        .bind(file.file_size)
        .bind(&file.mime_type)
        .bind(file.mtime)
        .bind(file.is_directory)
        .bind(file.is_deleted)
        .bind(&file.indexed_at)
        .execute(&mut **tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed to upsert file in transaction '{}': {e}", file.file_id)))?;

        Ok(())
    }

    /// Retrieve a file record by its file ID.
    pub async fn get_file_by_id(&self, file_id: &str) -> Result<Option<FileRecord>, UMHError> {
        let record = sqlx::query_as::<_, FileRecord>(
            "SELECT file_id, storage_root_id, relative_path, filename, blob_id, file_size, mime_type, mtime, is_directory, is_deleted, indexed_at \
             FROM files WHERE file_id = ?;",
        )
        .bind(file_id)
        .fetch_optional(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to query file '{file_id}': {e}")))?;

        Ok(record)
    }

    /// Retrieve an active file record by storage root ID and relative path.
    pub async fn get_file_by_path(
        &self,
        root_id: &str,
        relative_path: &str,
    ) -> Result<Option<FileRecord>, UMHError> {
        let record = sqlx::query_as::<_, FileRecord>(
            "SELECT file_id, storage_root_id, relative_path, filename, blob_id, file_size, mime_type, mtime, is_directory, is_deleted, indexed_at \
             FROM files WHERE storage_root_id = ? AND relative_path = ? AND is_deleted = 0;",
        )
        .bind(root_id)
        .bind(relative_path)
        .fetch_optional(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to query file at '{relative_path}': {e}")))?;

        Ok(record)
    }

    /// List all active files within a storage root.
    pub async fn list_active_files_in_root(
        &self,
        root_id: &str,
    ) -> Result<Vec<FileRecord>, UMHError> {
        let records = sqlx::query_as::<_, FileRecord>(
            "SELECT file_id, storage_root_id, relative_path, filename, blob_id, file_size, mime_type, mtime, is_directory, is_deleted, indexed_at \
             FROM files WHERE storage_root_id = ? AND is_deleted = 0 ORDER BY relative_path ASC;",
        )
        .bind(root_id)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list files for root '{root_id}': {e}")))?;

        Ok(records)
    }

    /// Mark a file as deleted without immediately unlinking historical metadata.
    pub async fn mark_deleted(&self, root_id: &str, relative_path: &str) -> Result<bool, UMHError> {
        let result = sqlx::query(
            "UPDATE files SET is_deleted = 1 WHERE storage_root_id = ? AND relative_path = ?;",
        )
        .bind(root_id)
        .bind(relative_path)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| {
            UMHError::Database(format!(
                "Failed to mark file as deleted '{relative_path}': {e}"
            ))
        })?;

        Ok(result.rows_affected() > 0)
    }

    /// Purge all soft-deleted records from a storage root.
    pub async fn purge_deleted(&self, root_id: &str) -> Result<u64, UMHError> {
        let result = sqlx::query("DELETE FROM files WHERE storage_root_id = ? AND is_deleted = 1;")
            .bind(root_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| {
                UMHError::Database(format!(
                    "Failed to purge deleted files for '{root_id}': {e}"
                ))
            })?;

        Ok(result.rows_affected())
    }

    /// Count total active files in a storage root.
    pub async fn count_active_files(&self, root_id: &str) -> Result<i64, UMHError> {
        let row = sqlx::query("SELECT COUNT(*) FROM files WHERE storage_root_id = ? AND is_deleted = 0 AND is_directory = 0;")
            .bind(root_id)
            .fetch_one(self.db.read_pool())
            .await
            .map_err(|e| UMHError::Database(format!("Failed to count active files for '{root_id}': {e}")))?;

        use sqlx::Row;
        Ok(row.get(0))
    }
}
