//! Repository for user-scoped Photo Albums (`Subphase 4.1.2`).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashMap;
use umh_core::error::UMHError;

use crate::db::SqliteDb;

/// Persisted photo album container owned by a viewer profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow)]
pub struct PersistedPhotoAlbum {
    /// Unique album identifier (`alb-...`).
    pub id: String,
    /// Owning viewer profile or account identifier.
    pub profile_id: String,
    /// Display album title.
    pub name: String,
    /// Optional description or travel notes.
    pub description: String,
    /// Optional photo ID supplying the cover preview thumbnail.
    pub cover_photo_id: Option<String>,
    /// Unix-epoch seconds creation timestamp string.
    pub created_at: String,
    /// Unix-epoch seconds update timestamp string.
    pub updated_at: String,
}

/// Persisted photo membership inside an album.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow)]
pub struct PersistedPhotoAlbumItem {
    /// Parent album identifier.
    pub album_id: String,
    /// Referenced photo ID (`photo-...`).
    pub photo_id: String,
    /// Zero-based ordering position.
    pub position: i64,
    /// Timestamp when added to the album.
    pub added_at: String,
}

/// Hydrated album paired with its ordered photo entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhotoAlbumWithItems {
    /// Album metadata.
    pub album: PersistedPhotoAlbum,
    /// Ordered album photo references.
    pub items: Vec<PersistedPhotoAlbumItem>,
}

/// SQLite persistence layer for profile-scoped photo albums.
#[derive(Debug, Clone)]
pub struct PhotoAlbumsRepository {
    db: SqliteDb,
}

fn now_epoch_str() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    secs.to_string()
}

fn new_album_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let hash = blake3::hash(format!("album:{nanos}").as_bytes())
        .to_hex()
        .to_string();
    format!("alb-{}", &hash[..12])
}

impl PhotoAlbumsRepository {
    /// Creates a repository backed by the shared SQLite pool.
    #[must_use]
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    /// Lists all photo albums owned by `profile_id`, newest updated first.
    pub async fn list_albums(
        &self,
        profile_id: &str,
    ) -> Result<Vec<PhotoAlbumWithItems>, UMHError> {
        let albums: Vec<PersistedPhotoAlbum> = sqlx::query_as(
            "SELECT id, profile_id, name, description, cover_photo_id, created_at, updated_at \
             FROM photo_albums WHERE profile_id = ? ORDER BY updated_at DESC, created_at DESC",
        )
        .bind(profile_id)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?;

        if albums.is_empty() {
            return Ok(Vec::new());
        }

        let all_items: Vec<PersistedPhotoAlbumItem> = sqlx::query_as(
            "SELECT i.album_id, i.photo_id, i.position, i.added_at \
             FROM photo_album_items i \
             INNER JOIN photo_albums a ON a.id = i.album_id \
             WHERE a.profile_id = ? \
             ORDER BY i.position ASC",
        )
        .bind(profile_id)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?;

        let mut grouped: HashMap<String, Vec<PersistedPhotoAlbumItem>> = HashMap::new();
        for item in all_items {
            grouped.entry(item.album_id.clone()).or_default().push(item);
        }

        Ok(albums
            .into_iter()
            .map(|album| {
                let items = grouped.remove(&album.id).unwrap_or_default();
                PhotoAlbumWithItems { album, items }
            })
            .collect())
    }

    /// Loads one album owned by `profile_id`.
    pub async fn get_album(
        &self,
        profile_id: &str,
        album_id: &str,
    ) -> Result<Option<PhotoAlbumWithItems>, UMHError> {
        let album: Option<PersistedPhotoAlbum> = sqlx::query_as(
            "SELECT id, profile_id, name, description, cover_photo_id, created_at, updated_at \
             FROM photo_albums WHERE id = ? AND profile_id = ?",
        )
        .bind(album_id)
        .bind(profile_id)
        .fetch_optional(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?;

        let Some(album) = album else {
            return Ok(None);
        };

        let items: Vec<PersistedPhotoAlbumItem> = sqlx::query_as(
            "SELECT album_id, photo_id, position, added_at \
             FROM photo_album_items WHERE album_id = ? ORDER BY position ASC",
        )
        .bind(&album.id)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?;

        Ok(Some(PhotoAlbumWithItems { album, items }))
    }

    /// Creates a new photo album and optionally populates initial photo IDs.
    pub async fn create_album(
        &self,
        profile_id: &str,
        name: &str,
        description: &str,
        initial_photo_ids: &[String],
    ) -> Result<PhotoAlbumWithItems, UMHError> {
        let id = new_album_id();
        let now = now_epoch_str();
        let cover = initial_photo_ids.first().cloned();

        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        sqlx::query(
            "INSERT INTO photo_albums (id, profile_id, name, description, cover_photo_id, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(profile_id)
        .bind(name)
        .bind(description)
        .bind(&cover)
        .bind(&now)
        .bind(&now)
        .execute(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?;

        for (idx, photo_id) in initial_photo_ids.iter().enumerate() {
            sqlx::query(
                "INSERT OR IGNORE INTO photo_album_items (album_id, photo_id, position, added_at) \
                 VALUES (?, ?, ?, ?)",
            )
            .bind(&id)
            .bind(photo_id)
            .bind(idx as i64)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;
        }

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        self.get_album(profile_id, &id)
            .await?
            .ok_or_else(|| UMHError::Database("Created photo album missing after commit".into()))
    }

    /// Updates album name, description, or cover photo ID if owned by `profile_id`.
    pub async fn update_album(
        &self,
        profile_id: &str,
        album_id: &str,
        name: Option<&str>,
        description: Option<&str>,
        cover_photo_id: Option<&str>,
    ) -> Result<Option<PhotoAlbumWithItems>, UMHError> {
        let Some(existing) = self.get_album(profile_id, album_id).await? else {
            return Ok(None);
        };
        let next_name = name.unwrap_or(&existing.album.name);
        let next_desc = description.unwrap_or(&existing.album.description);
        let next_cover = cover_photo_id
            .map(ToString::to_string)
            .or(existing.album.cover_photo_id);
        let now = now_epoch_str();

        sqlx::query(
            "UPDATE photo_albums SET name = ?, description = ?, cover_photo_id = ?, updated_at = ? \
             WHERE id = ? AND profile_id = ?",
        )
        .bind(next_name)
        .bind(next_desc)
        .bind(&next_cover)
        .bind(&now)
        .bind(album_id)
        .bind(profile_id)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?;

        self.get_album(profile_id, album_id).await
    }

    /// Deletes a profile-owned photo album cleanly (cascades items).
    pub async fn delete_album(&self, profile_id: &str, album_id: &str) -> Result<bool, UMHError> {
        let res = sqlx::query("DELETE FROM photo_albums WHERE id = ? AND profile_id = ?")
            .bind(album_id)
            .bind(profile_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;
        Ok(res.rows_affected() > 0)
    }

    /// Batch-adds photo IDs to an album owned by `profile_id`, setting cover photo if unset.
    pub async fn add_photos(
        &self,
        profile_id: &str,
        album_id: &str,
        photo_ids: &[String],
    ) -> Result<Option<PhotoAlbumWithItems>, UMHError> {
        let Some(existing) = self.get_album(profile_id, album_id).await? else {
            return Ok(None);
        };
        if photo_ids.is_empty() {
            return Ok(Some(existing));
        }

        let max_pos: i64 = sqlx::query(
            "SELECT COALESCE(MAX(position), -1) AS max_pos FROM photo_album_items WHERE album_id = ?",
        )
        .bind(album_id)
        .fetch_one(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?
        .get("max_pos");

        let now = now_epoch_str();
        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        for (offset, photo_id) in photo_ids.iter().enumerate() {
            sqlx::query(
                "INSERT OR IGNORE INTO photo_album_items (album_id, photo_id, position, added_at) \
                 VALUES (?, ?, ?, ?)",
            )
            .bind(album_id)
            .bind(photo_id)
            .bind(max_pos + 1 + offset as i64)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;
        }

        let next_cover = existing
            .album
            .cover_photo_id
            .or_else(|| photo_ids.first().cloned());

        sqlx::query(
            "UPDATE photo_albums SET cover_photo_id = ?, updated_at = ? WHERE id = ? AND profile_id = ?",
        )
        .bind(&next_cover)
        .bind(&now)
        .bind(album_id)
        .bind(profile_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        self.get_album(profile_id, album_id).await
    }

    /// Removes one photo from an album owned by `profile_id`.
    pub async fn remove_photo(
        &self,
        profile_id: &str,
        album_id: &str,
        photo_id: &str,
    ) -> Result<Option<PhotoAlbumWithItems>, UMHError> {
        let Some(existing) = self.get_album(profile_id, album_id).await? else {
            return Ok(None);
        };
        let now = now_epoch_str();

        sqlx::query("DELETE FROM photo_album_items WHERE album_id = ? AND photo_id = ?")
            .bind(album_id)
            .bind(photo_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        if existing.album.cover_photo_id.as_deref() == Some(photo_id) {
            let next_cover = existing
                .items
                .iter()
                .find(|i| i.photo_id != photo_id)
                .map(|i| i.photo_id.clone());
            sqlx::query(
                "UPDATE photo_albums SET cover_photo_id = ?, updated_at = ? WHERE id = ? AND profile_id = ?",
            )
            .bind(&next_cover)
            .bind(&now)
            .bind(album_id)
            .bind(profile_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;
        }

        self.get_album(profile_id, album_id).await
    }

    /// Reorders photo IDs inside an album owned by `profile_id`.
    pub async fn reorder_album(
        &self,
        profile_id: &str,
        album_id: &str,
        ordered_photo_ids: &[String],
    ) -> Result<Option<PhotoAlbumWithItems>, UMHError> {
        if self.get_album(profile_id, album_id).await?.is_none() {
            return Ok(None);
        }

        let now = now_epoch_str();
        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        for (idx, photo_id) in ordered_photo_ids.iter().enumerate() {
            sqlx::query(
                "UPDATE photo_album_items SET position = ? WHERE album_id = ? AND photo_id = ?",
            )
            .bind(idx as i64)
            .bind(album_id)
            .bind(photo_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;
        }

        sqlx::query("UPDATE photo_albums SET updated_at = ? WHERE id = ? AND profile_id = ?")
            .bind(&now)
            .bind(album_id)
            .bind(profile_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        self.get_album(profile_id, album_id).await
    }

    /// Removes references to permanently deleted photos across all albums.
    pub async fn purge_deleted_photo_ids(&self, photo_ids: &[String]) -> Result<(), UMHError> {
        for photo_id in photo_ids {
            sqlx::query("DELETE FROM photo_album_items WHERE photo_id = ?")
                .bind(photo_id)
                .execute(self.db.write_pool())
                .await
                .map_err(|e| UMHError::Database(e.to_string()))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_photo_albums_crud_reorder_and_profile_isolation() {
        let dir = std::env::temp_dir().join("umh_photo_albums_repo_unit");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = SqliteDb::open_and_migrate(&dir.join("test.db"))
            .await
            .unwrap();
        let repo = PhotoAlbumsRepository::new(db);

        let a1 = repo
            .create_album(
                "prof-alice",
                "Japan 2025",
                "Tokyo & Kyoto shots",
                &["photo-1".into(), "photo-2".into()],
            )
            .await
            .unwrap();
        assert_eq!(a1.album.cover_photo_id.as_deref(), Some("photo-1"));
        assert_eq!(a1.items.len(), 2);

        // Profile isolation
        assert!(repo.list_albums("prof-bob").await.unwrap().is_empty());
        assert!(repo
            .get_album("prof-bob", &a1.album.id)
            .await
            .unwrap()
            .is_none());

        // Batch add + reorder + remove cover
        let a1 = repo
            .add_photos("prof-alice", &a1.album.id, &["photo-3".into()])
            .await
            .unwrap()
            .unwrap();
        assert_eq!(a1.items.len(), 3);

        let a1 = repo
            .reorder_album(
                "prof-alice",
                &a1.album.id,
                &["photo-3".into(), "photo-2".into(), "photo-1".into()],
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(a1.items[0].photo_id, "photo-3");

        let a1 = repo
            .remove_photo("prof-alice", &a1.album.id, "photo-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(a1.items.len(), 2);
        assert_ne!(a1.album.cover_photo_id.as_deref(), Some("photo-1"));

        assert!(repo.delete_album("prof-alice", &a1.album.id).await.unwrap());
        assert!(repo.list_albums("prof-alice").await.unwrap().is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
