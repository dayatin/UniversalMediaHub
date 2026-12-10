//! Repository for user-scoped Media Collections and ordered Playlists (`Subphase 3.2.2`).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashMap;
use umh_core::error::UMHError;

use crate::db::SqliteDb;

/// Persisted collection container owned by a viewer profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow)]
pub struct PersistedCollection {
    /// Unique collection identifier (`col-...`).
    pub id: String,
    /// Owning viewer profile identifier.
    pub profile_id: String,
    /// Display collection title.
    pub name: String,
    /// Optional collection synopsis or notes.
    pub description: String,
    /// Optional media item ID supplying cover poster artwork.
    pub poster_media_id: Option<String>,
    /// Whether visible outside owning profile (`0` = private by default).
    pub is_shared: bool,
    /// RFC 3339 creation timestamp.
    pub created_at: String,
    /// RFC 3339 last-modified timestamp.
    pub updated_at: String,
}

/// Persisted item membership inside a collection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow)]
pub struct PersistedCollectionItem {
    /// Parent collection ID.
    pub collection_id: String,
    /// Referenced media entity ID.
    pub media_id: String,
    /// Entity kind hint (`movie`, `series`, `track`, `photo`).
    pub media_kind: String,
    /// Zero-based display order index.
    pub position: i64,
    /// RFC 3339 addition timestamp.
    pub added_at: String,
}

/// Persisted custom ordered media playlist (video & music).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow)]
pub struct PersistedPlaylist {
    /// Unique playlist identifier (`pl-...`).
    pub id: String,
    /// Owning viewer profile identifier.
    pub profile_id: String,
    /// Display playlist name.
    pub name: String,
    /// Optional playlist description.
    pub description: String,
    /// Target domain hint (`video`, `music`, `mixed`).
    pub media_domain: String,
    /// RFC 3339 creation timestamp.
    pub created_at: String,
    /// RFC 3339 last-modified timestamp.
    pub updated_at: String,
}

/// Persisted ordered entry inside a custom playlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow)]
pub struct PersistedPlaylistItem {
    /// Unique entry identifier (`pli-...`) enabling duplicate tracks or exact reordering.
    pub id: String,
    /// Parent playlist ID.
    pub playlist_id: String,
    /// Referenced media entity ID (`movie-*`, `ep-*`, `track-*`).
    pub media_id: String,
    /// Entity kind hint (`movie`, `episode`, `track`).
    pub media_kind: String,
    /// Zero-based queue playback position.
    pub position: i64,
    /// RFC 3339 addition timestamp.
    pub added_at: String,
}

/// Hydrated collection paired with its ordered item list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectionWithItems {
    /// Collection metadata.
    pub collection: PersistedCollection,
    /// Ordered collection items.
    pub items: Vec<PersistedCollectionItem>,
}

/// Hydrated playlist paired with its ordered queue entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistWithItems {
    /// Playlist metadata.
    pub playlist: PersistedPlaylist,
    /// Ordered playlist queue entries.
    pub items: Vec<PersistedPlaylistItem>,
}

/// Profile-scoped SQLite persistence for collections and custom playlists (`Subphase 3.2.2`).
#[derive(Debug, Clone)]
pub struct CollectionsPlaylistsRepository {
    db: SqliteDb,
}

impl CollectionsPlaylistsRepository {
    /// Constructs a new repository backed by `SqliteDb`.
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    /// Lists all collections owned by `profile_id` with ordered items.
    pub async fn list_collections(
        &self,
        profile_id: &str,
    ) -> Result<Vec<CollectionWithItems>, UMHError> {
        let cols: Vec<PersistedCollection> = sqlx::query_as(
            "SELECT id, profile_id, name, description, poster_media_id, is_shared, created_at, updated_at \
             FROM media_collections \
             WHERE profile_id = ? \
             ORDER BY updated_at DESC, created_at DESC;",
        )
        .bind(profile_id)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed listing collections: {e}")))?;

        let items: Vec<PersistedCollectionItem> = sqlx::query_as(
            "SELECT ci.collection_id, ci.media_id, ci.media_kind, ci.position, ci.added_at \
             FROM media_collection_items ci \
             JOIN media_collections c ON c.id = ci.collection_id \
             WHERE c.profile_id = ? \
             ORDER BY ci.collection_id, ci.position ASC;",
        )
        .bind(profile_id)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed listing collection items: {e}")))?;

        let mut by_col: HashMap<String, Vec<PersistedCollectionItem>> = HashMap::new();
        for item in items {
            by_col
                .entry(item.collection_id.clone())
                .or_default()
                .push(item);
        }

        Ok(cols
            .into_iter()
            .map(|collection| {
                let list = by_col.remove(&collection.id).unwrap_or_default();
                CollectionWithItems {
                    collection,
                    items: list,
                }
            })
            .collect())
    }

    /// Creates a new profile-owned collection.
    pub async fn create_collection(
        &self,
        col: &PersistedCollection,
    ) -> Result<CollectionWithItems, UMHError> {
        sqlx::query(
            "INSERT INTO media_collections \
             (id, profile_id, name, description, poster_media_id, is_shared, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?);",
        )
        .bind(&col.id)
        .bind(&col.profile_id)
        .bind(&col.name)
        .bind(&col.description)
        .bind(&col.poster_media_id)
        .bind(col.is_shared)
        .bind(&col.created_at)
        .bind(&col.updated_at)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed creating collection: {e}")))?;

        Ok(CollectionWithItems {
            collection: col.clone(),
            items: Vec::new(),
        })
    }

    /// Updates name/description of a profile-owned collection; returns `false` if not owned/found.
    pub async fn update_collection(
        &self,
        profile_id: &str,
        collection_id: &str,
        name: Option<&str>,
        description: Option<&str>,
        updated_at: &str,
    ) -> Result<bool, UMHError> {
        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(format!("Failed starting tx: {e}")))?;

        let existing: Option<(String, String)> = sqlx::query_as(
            "SELECT name, description FROM media_collections WHERE id = ? AND profile_id = ?;",
        )
        .bind(collection_id)
        .bind(profile_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed querying collection: {e}")))?;

        let Some((cur_name, cur_desc)) = existing else {
            return Ok(false);
        };

        let next_name = name.unwrap_or(&cur_name);
        let next_desc = description.unwrap_or(&cur_desc);

        sqlx::query(
            "UPDATE media_collections SET name = ?, description = ?, updated_at = ? \
             WHERE id = ? AND profile_id = ?;",
        )
        .bind(next_name)
        .bind(next_desc)
        .bind(updated_at)
        .bind(collection_id)
        .bind(profile_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed updating collection: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(format!("Failed committing collection update: {e}")))?;
        Ok(true)
    }

    /// Deletes a collection owned by `profile_id`; returns `true` if deleted.
    pub async fn delete_collection(
        &self,
        profile_id: &str,
        collection_id: &str,
    ) -> Result<bool, UMHError> {
        let res = sqlx::query("DELETE FROM media_collections WHERE id = ? AND profile_id = ?;")
            .bind(collection_id)
            .bind(profile_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| UMHError::Database(format!("Failed deleting collection: {e}")))?;
        Ok(res.rows_affected() > 0)
    }

    /// Adds a media item to a profile-owned collection (idempotent on `media_id`).
    pub async fn add_collection_item(
        &self,
        profile_id: &str,
        collection_id: &str,
        media_id: &str,
        media_kind: &str,
        timestamp: &str,
    ) -> Result<bool, UMHError> {
        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(format!("Failed starting tx: {e}")))?;

        let owned: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM media_collections WHERE id = ? AND profile_id = ?;",
        )
        .bind(collection_id)
        .bind(profile_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed verifying collection owner: {e}")))?;

        if owned == 0 {
            return Ok(false);
        }

        let next_pos: i64 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM media_collection_items WHERE collection_id = ?;",
        )
        .bind(collection_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed computing collection position: {e}")))?;

        sqlx::query(
            "INSERT INTO media_collection_items (collection_id, media_id, media_kind, position, added_at) \
             VALUES (?, ?, ?, ?, ?) \
             ON CONFLICT(collection_id, media_id) DO NOTHING;",
        )
        .bind(collection_id)
        .bind(media_id)
        .bind(media_kind)
        .bind(next_pos)
        .bind(timestamp)
        .execute(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed inserting collection item: {e}")))?;

        sqlx::query(
            "UPDATE media_collections SET updated_at = ?, poster_media_id = COALESCE(poster_media_id, ?) WHERE id = ?;",
        )
        .bind(timestamp)
        .bind(media_id)
        .bind(collection_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed touching collection timestamp: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(format!("Failed committing collection add: {e}")))?;
        Ok(true)
    }

    /// Removes a media item from a profile-owned collection.
    pub async fn remove_collection_item(
        &self,
        profile_id: &str,
        collection_id: &str,
        media_id: &str,
        updated_at: &str,
    ) -> Result<bool, UMHError> {
        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(format!("Failed starting tx: {e}")))?;

        let owned: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM media_collections WHERE id = ? AND profile_id = ?;",
        )
        .bind(collection_id)
        .bind(profile_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed verifying owner: {e}")))?;

        if owned == 0 {
            return Ok(false);
        }

        let res = sqlx::query(
            "DELETE FROM media_collection_items WHERE collection_id = ? AND media_id = ?;",
        )
        .bind(collection_id)
        .bind(media_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed deleting collection item: {e}")))?;

        if res.rows_affected() > 0 {
            sqlx::query("UPDATE media_collections SET updated_at = ? WHERE id = ?;")
                .bind(updated_at)
                .bind(collection_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| UMHError::Database(format!("Failed touching collection: {e}")))?;
        }

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(format!("Failed committing remove: {e}")))?;
        Ok(res.rows_affected() > 0)
    }

    /// Reorders items within a profile-owned collection according to `ordered_media_ids`.
    pub async fn reorder_collection_items(
        &self,
        profile_id: &str,
        collection_id: &str,
        ordered_media_ids: &[String],
        updated_at: &str,
    ) -> Result<bool, UMHError> {
        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(format!("Failed starting tx: {e}")))?;

        let owned: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM media_collections WHERE id = ? AND profile_id = ?;",
        )
        .bind(collection_id)
        .bind(profile_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed checking ownership: {e}")))?;

        if owned == 0 {
            return Ok(false);
        }

        for (idx, mid) in ordered_media_ids.iter().enumerate() {
            sqlx::query(
                "UPDATE media_collection_items SET position = ? WHERE collection_id = ? AND media_id = ?;",
            )
            .bind(idx as i64)
            .bind(collection_id)
            .bind(mid)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(format!("Failed reordering collection item: {e}")))?;
        }

        sqlx::query("UPDATE media_collections SET updated_at = ? WHERE id = ?;")
            .bind(updated_at)
            .bind(collection_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(format!("Failed touching collection: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(format!("Failed committing reorder: {e}")))?;
        Ok(true)
    }

    /// Lists all playlists owned by `profile_id` with ordered items.
    pub async fn list_playlists(
        &self,
        profile_id: &str,
    ) -> Result<Vec<PlaylistWithItems>, UMHError> {
        let lists: Vec<PersistedPlaylist> = sqlx::query_as(
            "SELECT id, profile_id, name, description, media_domain, created_at, updated_at \
             FROM media_playlists \
             WHERE profile_id = ? \
             ORDER BY updated_at DESC, created_at DESC;",
        )
        .bind(profile_id)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed listing playlists: {e}")))?;

        let items: Vec<PersistedPlaylistItem> = sqlx::query_as(
            "SELECT pi.id, pi.playlist_id, pi.media_id, pi.media_kind, pi.position, pi.added_at \
             FROM media_playlist_items pi \
             JOIN media_playlists p ON p.id = pi.playlist_id \
             WHERE p.profile_id = ? \
             ORDER BY pi.playlist_id, pi.position ASC;",
        )
        .bind(profile_id)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed listing playlist items: {e}")))?;

        let mut by_pl: HashMap<String, Vec<PersistedPlaylistItem>> = HashMap::new();
        for item in items {
            by_pl
                .entry(item.playlist_id.clone())
                .or_default()
                .push(item);
        }

        Ok(lists
            .into_iter()
            .map(|playlist| {
                let entries = by_pl.remove(&playlist.id).unwrap_or_default();
                PlaylistWithItems {
                    playlist,
                    items: entries,
                }
            })
            .collect())
    }

    /// Creates a new profile-owned playlist.
    pub async fn create_playlist(
        &self,
        pl: &PersistedPlaylist,
    ) -> Result<PlaylistWithItems, UMHError> {
        sqlx::query(
            "INSERT INTO media_playlists \
             (id, profile_id, name, description, media_domain, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?);",
        )
        .bind(&pl.id)
        .bind(&pl.profile_id)
        .bind(&pl.name)
        .bind(&pl.description)
        .bind(&pl.media_domain)
        .bind(&pl.created_at)
        .bind(&pl.updated_at)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed creating playlist: {e}")))?;

        Ok(PlaylistWithItems {
            playlist: pl.clone(),
            items: Vec::new(),
        })
    }

    /// Updates metadata for a profile-owned playlist.
    pub async fn update_playlist(
        &self,
        profile_id: &str,
        playlist_id: &str,
        name: Option<&str>,
        description: Option<&str>,
        updated_at: &str,
    ) -> Result<bool, UMHError> {
        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(format!("Failed starting tx: {e}")))?;

        let existing: Option<(String, String)> = sqlx::query_as(
            "SELECT name, description FROM media_playlists WHERE id = ? AND profile_id = ?;",
        )
        .bind(playlist_id)
        .bind(profile_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed querying playlist: {e}")))?;

        let Some((cur_name, cur_desc)) = existing else {
            return Ok(false);
        };

        let next_name = name.unwrap_or(&cur_name);
        let next_desc = description.unwrap_or(&cur_desc);

        sqlx::query(
            "UPDATE media_playlists SET name = ?, description = ?, updated_at = ? \
             WHERE id = ? AND profile_id = ?;",
        )
        .bind(next_name)
        .bind(next_desc)
        .bind(updated_at)
        .bind(playlist_id)
        .bind(profile_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed updating playlist: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(format!("Failed committing playlist update: {e}")))?;
        Ok(true)
    }

    /// Deletes a playlist owned by `profile_id`; returns `true` if deleted.
    pub async fn delete_playlist(
        &self,
        profile_id: &str,
        playlist_id: &str,
    ) -> Result<bool, UMHError> {
        let res = sqlx::query("DELETE FROM media_playlists WHERE id = ? AND profile_id = ?;")
            .bind(playlist_id)
            .bind(profile_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| UMHError::Database(format!("Failed deleting playlist: {e}")))?;
        Ok(res.rows_affected() > 0)
    }

    /// Appends an ordered item to a profile-owned playlist and returns the created entry.
    pub async fn add_playlist_item(
        &self,
        profile_id: &str,
        playlist_id: &str,
        item_id: &str,
        media_id: &str,
        media_kind: &str,
        timestamp: &str,
    ) -> Result<Option<PersistedPlaylistItem>, UMHError> {
        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(format!("Failed starting tx: {e}")))?;

        let owned: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM media_playlists WHERE id = ? AND profile_id = ?;",
        )
        .bind(playlist_id)
        .bind(profile_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed verifying playlist owner: {e}")))?;

        if owned == 0 {
            return Ok(None);
        }

        let next_pos: i64 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM media_playlist_items WHERE playlist_id = ?;",
        )
        .bind(playlist_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed computing playlist position: {e}")))?;

        sqlx::query(
            "INSERT INTO media_playlist_items (id, playlist_id, media_id, media_kind, position, added_at) \
             VALUES (?, ?, ?, ?, ?, ?);",
        )
        .bind(item_id)
        .bind(playlist_id)
        .bind(media_id)
        .bind(media_kind)
        .bind(next_pos)
        .bind(timestamp)
        .execute(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed inserting playlist item: {e}")))?;

        sqlx::query("UPDATE media_playlists SET updated_at = ? WHERE id = ?;")
            .bind(timestamp)
            .bind(playlist_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(format!("Failed touching playlist: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(format!("Failed committing playlist item add: {e}")))?;

        Ok(Some(PersistedPlaylistItem {
            id: item_id.to_string(),
            playlist_id: playlist_id.to_string(),
            media_id: media_id.to_string(),
            media_kind: media_kind.to_string(),
            position: next_pos,
            added_at: timestamp.to_string(),
        }))
    }

    /// Removes a playlist entry by entry `id` or `media_id`, re-normalizing remaining positions.
    pub async fn remove_playlist_item(
        &self,
        profile_id: &str,
        playlist_id: &str,
        item_or_media_id: &str,
        updated_at: &str,
    ) -> Result<bool, UMHError> {
        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(format!("Failed starting tx: {e}")))?;

        let owned: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM media_playlists WHERE id = ? AND profile_id = ?;",
        )
        .bind(playlist_id)
        .bind(profile_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed verifying playlist owner: {e}")))?;

        if owned == 0 {
            return Ok(false);
        }

        let res = sqlx::query(
            "DELETE FROM media_playlist_items WHERE playlist_id = ? AND (id = ? OR media_id = ?);",
        )
        .bind(playlist_id)
        .bind(item_or_media_id)
        .bind(item_or_media_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed removing playlist item: {e}")))?;

        if res.rows_affected() > 0 {
            let remaining: Vec<String> = sqlx::query_scalar(
                "SELECT id FROM media_playlist_items WHERE playlist_id = ? ORDER BY position ASC;",
            )
            .bind(playlist_id)
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(format!("Failed loading remaining items: {e}")))?;

            for (idx, rid) in remaining.iter().enumerate() {
                sqlx::query("UPDATE media_playlist_items SET position = ? WHERE id = ?;")
                    .bind(idx as i64)
                    .bind(rid)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| {
                        UMHError::Database(format!("Failed reindexing playlist item: {e}"))
                    })?;
            }

            sqlx::query("UPDATE media_playlists SET updated_at = ? WHERE id = ?;")
                .bind(updated_at)
                .bind(playlist_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| UMHError::Database(format!("Failed touching playlist: {e}")))?;
        }

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(format!("Failed committing playlist remove: {e}")))?;
        Ok(res.rows_affected() > 0)
    }

    /// Reorders entries in a profile-owned playlist by `ordered_item_ids` (matching entry `id` or `media_id`).
    pub async fn reorder_playlist_items(
        &self,
        profile_id: &str,
        playlist_id: &str,
        ordered_item_ids: &[String],
        updated_at: &str,
    ) -> Result<bool, UMHError> {
        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(format!("Failed starting tx: {e}")))?;

        let owned: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM media_playlists WHERE id = ? AND profile_id = ?;",
        )
        .bind(playlist_id)
        .bind(profile_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed verifying playlist owner: {e}")))?;

        if owned == 0 {
            return Ok(false);
        }

        let current_rows = sqlx::query(
            "SELECT id, media_id FROM media_playlist_items WHERE playlist_id = ? ORDER BY position ASC;",
        )
        .bind(playlist_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed loading playlist items: {e}")))?;

        let mut remaining_ids: Vec<(String, String)> = current_rows
            .into_iter()
            .map(|r| (r.get::<String, _>(0), r.get::<String, _>(1)))
            .collect();

        let mut final_order: Vec<String> = Vec::with_capacity(remaining_ids.len());
        for wanted in ordered_item_ids {
            if let Some(pos) = remaining_ids
                .iter()
                .position(|(eid, mid)| eid == wanted || mid == wanted)
            {
                let (eid, _) = remaining_ids.remove(pos);
                final_order.push(eid);
            }
        }
        for (eid, _) in remaining_ids {
            final_order.push(eid);
        }

        for (idx, eid) in final_order.iter().enumerate() {
            sqlx::query("UPDATE media_playlist_items SET position = ? WHERE id = ?;")
                .bind(idx as i64)
                .bind(eid)
                .execute(&mut *tx)
                .await
                .map_err(|e| UMHError::Database(format!("Failed reordering playlist item: {e}")))?;
        }

        sqlx::query("UPDATE media_playlists SET updated_at = ? WHERE id = ?;")
            .bind(updated_at)
            .bind(playlist_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(format!("Failed touching playlist: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(format!("Failed committing playlist reorder: {e}")))?;
        Ok(true)
    }

    /// Removes stale playlist entry IDs from a profile-owned playlist and re-indexes remaining items.
    pub async fn remove_playlist_entries_batch(
        &self,
        profile_id: &str,
        playlist_id: &str,
        entry_ids: &[String],
        updated_at: &str,
    ) -> Result<usize, UMHError> {
        if entry_ids.is_empty() {
            return Ok(0);
        }
        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(format!("Failed starting tx: {e}")))?;

        let owned: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM media_playlists WHERE id = ? AND profile_id = ?;",
        )
        .bind(playlist_id)
        .bind(profile_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed verifying playlist owner: {e}")))?;

        if owned == 0 {
            return Ok(0);
        }

        let mut deleted = 0usize;
        for eid in entry_ids {
            let res =
                sqlx::query("DELETE FROM media_playlist_items WHERE playlist_id = ? AND id = ?;")
                    .bind(playlist_id)
                    .bind(eid)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| UMHError::Database(format!("Failed pruning stale entry: {e}")))?;
            deleted += res.rows_affected() as usize;
        }

        let remaining: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM media_playlist_items WHERE playlist_id = ? ORDER BY position ASC;",
        )
        .bind(playlist_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(format!("Failed loading remaining items: {e}")))?;

        for (idx, rid) in remaining.iter().enumerate() {
            sqlx::query("UPDATE media_playlist_items SET position = ? WHERE id = ?;")
                .bind(idx as i64)
                .bind(rid)
                .execute(&mut *tx)
                .await
                .map_err(|e| UMHError::Database(format!("Failed reindexing entry: {e}")))?;
        }

        if deleted > 0 {
            sqlx::query("UPDATE media_playlists SET updated_at = ? WHERE id = ?;")
                .bind(updated_at)
                .bind(playlist_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| UMHError::Database(format!("Failed touching playlist: {e}")))?;
        }

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(format!("Failed committing cleanup: {e}")))?;
        Ok(deleted)
    }
}
