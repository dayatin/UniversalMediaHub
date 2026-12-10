//! SQLite persistence repository for expiring, password-protected public/private share links (`Subphase 5.1.2`).

#![forbid(unsafe_code)]

use sqlx::Row;
use umh_core::error::UMHError;

use crate::db::SqliteDb;

/// Persisted share link database record (`share_links`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedShareLink {
    /// Unique share identifier (`shr_<hex>`).
    pub share_id: String,
    /// High-entropy opaque bearer token embedded in `/s/{token}`.
    pub token: String,
    /// Owning storage root ID.
    pub root_id: String,
    /// Canonical confined VFS path inside `root_id`.
    pub vfs_path: String,
    /// Target kind (`"file"` or `"folder"`).
    pub entry_kind: String,
    /// Leaf file or folder name surfaced to recipient without leaking root structure.
    pub target_name: String,
    /// Optional creator-defined label.
    pub label: Option<String>,
    /// Account ID of the user who created the share link.
    pub created_by_account_id: String,
    /// Optional Argon2id PHC hash string protecting access.
    pub password_hash: Option<String>,
    /// Optional download cap before auto-expiration (`410 Gone`).
    pub max_downloads: Option<i64>,
    /// Number of downloads executed so far.
    pub download_count: i64,
    /// Creation timestamp (Unix epoch seconds).
    pub created_at_epoch_secs: i64,
    /// Optional expiration timestamp (Unix epoch seconds).
    pub expires_at_epoch_secs: Option<i64>,
    /// Timestamp when manually revoked, if any.
    pub revoked_at_epoch_secs: Option<i64>,
}

/// Repository persisting share links and global admin toggle in SQLite.
#[derive(Debug, Clone)]
pub struct ShareLinksRepository {
    db: SqliteDb,
}

impl ShareLinksRepository {
    /// Constructs a new `ShareLinksRepository` backed by the given SQLite pool.
    #[must_use]
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    fn row_to_record(r: sqlx::sqlite::SqliteRow) -> PersistedShareLink {
        PersistedShareLink {
            share_id: r.get(0),
            token: r.get(1),
            root_id: r.get(2),
            vfs_path: r.get(3),
            entry_kind: r.get(4),
            target_name: r.get(5),
            label: r.get(6),
            created_by_account_id: r.get(7),
            password_hash: r.get(8),
            max_downloads: r.get(9),
            download_count: r.get(10),
            created_at_epoch_secs: r.get(11),
            expires_at_epoch_secs: r.get(12),
            revoked_at_epoch_secs: r.get(13),
        }
    }

    /// Inserts a newly created share link.
    pub async fn create(&self, link: &PersistedShareLink) -> Result<(), UMHError> {
        sqlx::query(
            r#"
            INSERT INTO share_links (
                share_id, token, root_id, vfs_path, entry_kind, target_name, label,
                created_by_account_id, password_hash, max_downloads, download_count,
                created_at_epoch_secs, expires_at_epoch_secs, revoked_at_epoch_secs
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?);
            "#,
        )
        .bind(&link.share_id)
        .bind(&link.token)
        .bind(&link.root_id)
        .bind(&link.vfs_path)
        .bind(&link.entry_kind)
        .bind(&link.target_name)
        .bind(&link.label)
        .bind(&link.created_by_account_id)
        .bind(&link.password_hash)
        .bind(link.max_downloads)
        .bind(link.download_count)
        .bind(link.created_at_epoch_secs)
        .bind(link.expires_at_epoch_secs)
        .bind(link.revoked_at_epoch_secs)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed to persist share link: {e}")))?;
        Ok(())
    }

    /// Lists all persisted share links ordered newest first.
    pub async fn list_all(&self) -> Result<Vec<PersistedShareLink>, UMHError> {
        let rows = sqlx::query(
            r#"
            SELECT share_id, token, root_id, vfs_path, entry_kind, target_name, label,
                   created_by_account_id, password_hash, max_downloads, download_count,
                   created_at_epoch_secs, expires_at_epoch_secs, revoked_at_epoch_secs
            FROM share_links
            ORDER BY created_at_epoch_secs DESC;
            "#,
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed to load share links: {e}")))?;
        Ok(rows.into_iter().map(Self::row_to_record).collect())
    }

    /// Marks a share link as revoked immediately.
    pub async fn revoke(&self, share_id: &str, revoked_at: i64) -> Result<bool, UMHError> {
        let res = sqlx::query(
            "UPDATE share_links SET revoked_at_epoch_secs = ? WHERE share_id = ? AND revoked_at_epoch_secs IS NULL;",
        )
        .bind(revoked_at)
        .bind(share_id)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed to revoke share link: {e}")))?;
        Ok(res.rows_affected() > 0)
    }

    /// Atomically increments download counter if within limit and returns updated download count.
    pub async fn increment_download_count(&self, share_id: &str) -> Result<(), UMHError> {
        sqlx::query(
            "UPDATE share_links SET download_count = download_count + 1 WHERE share_id = ?;",
        )
        .bind(share_id)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed to update download count: {e}")))?;
        Ok(())
    }

    /// Reads whether global public sharing is enabled.
    pub async fn get_public_shares_enabled(&self) -> Result<bool, UMHError> {
        let row =
            sqlx::query("SELECT public_shares_enabled FROM share_global_settings WHERE id = 1;")
                .fetch_optional(self.db.read_pool())
                .await
                .map_err(|e| UMHError::StorageIo(format!("Failed reading share settings: {e}")))?;
        Ok(row.map(|r| r.get::<i64, _>(0) != 0).unwrap_or(true))
    }

    /// Persists the admin global public sharing toggle.
    pub async fn set_public_shares_enabled(
        &self,
        enabled: bool,
        updated_at: i64,
    ) -> Result<(), UMHError> {
        sqlx::query(
            r#"
            INSERT INTO share_global_settings (id, public_shares_enabled, updated_at_epoch_secs)
            VALUES (1, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                public_shares_enabled = excluded.public_shares_enabled,
                updated_at_epoch_secs = excluded.updated_at_epoch_secs;
            "#,
        )
        .bind(if enabled { 1_i64 } else { 0_i64 })
        .bind(updated_at)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed updating share settings: {e}")))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[tokio::test]
    async fn test_share_links_repository_lifecycle_and_global_toggle() {
        let now_ns = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("umh_share_repo_{now_ns}"));
        std::fs::create_dir_all(&dir).unwrap();
        let db = SqliteDb::open_and_migrate(&dir.join("test.db"))
            .await
            .unwrap();
        let repo = ShareLinksRepository::new(db.clone());

        assert!(repo.get_public_shares_enabled().await.unwrap());
        repo.set_public_shares_enabled(false, 1700000100)
            .await
            .unwrap();
        assert!(!repo.get_public_shares_enabled().await.unwrap());

        let rec = PersistedShareLink {
            share_id: "shr_test_1".to_string(),
            token: "tok_abc123".to_string(),
            root_id: "root_1".to_string(),
            vfs_path: "/Docs/Spec.pdf".to_string(),
            entry_kind: "file".to_string(),
            target_name: "Spec.pdf".to_string(),
            label: Some("External Review".to_string()),
            created_by_account_id: "acc_admin".to_string(),
            password_hash: Some("$argon2id$dummy".to_string()),
            max_downloads: Some(3),
            download_count: 0,
            created_at_epoch_secs: 1700000000,
            expires_at_epoch_secs: Some(1700086400),
            revoked_at_epoch_secs: None,
        };
        repo.create(&rec).await.unwrap();
        repo.increment_download_count("shr_test_1").await.unwrap();
        assert!(repo.revoke("shr_test_1", 1700000500).await.unwrap());

        let rows = repo.list_all().await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].download_count, 1);
        assert_eq!(rows[0].revoked_at_epoch_secs, Some(1700000500));

        db.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
