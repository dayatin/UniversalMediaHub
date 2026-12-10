//! Durable SQLite Repository for Media Catalog Entities, Scanner MTimes,
//! Watch History, Favorites, and BLAKE3 Audit Chain Records (`Subphase 1.1.2`).

use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use umh_core::error::UMHError;

use crate::db::SqliteDb;

/// Persisted domain entity row in `catalog_entities`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct PersistedCatalogEntity {
    /// Unique domain identifier (`movie-...`, `series-...`, `track-...`, `photo-...`).
    pub entity_id: String,
    /// Domain label (`Movie`, `Series`, `Track`, `Photo`, `PersonalVideo`, `Book`).
    pub domain: String,
    /// Human-readable title.
    pub title: String,
    /// Sort-normalized title.
    pub sort_title: String,
    /// Complete losslessly serialized domain JSON payload.
    pub payload_json: String,
    /// Epoch seconds when updated.
    pub updated_at: i64,
}

/// Persisted incremental scanner file mtime entry (`scanned_file_mtimes`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct PersistedScannedMtime {
    /// Physical canonical host file path.
    pub file_path: String,
    /// Modification timestamp in seconds since UNIX epoch.
    pub mtime_secs: i64,
}

/// Persisted playback watch progress row (`profile_watch_history`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromRow)]
pub struct PersistedWatchHistoryRecord {
    /// Viewer profile ID (or account ID fallback).
    pub profile_id: String,
    /// Target movie or episode ID.
    pub media_id: String,
    /// Playback position in seconds.
    pub position_secs: i64,
    /// Total duration in seconds.
    pub duration_secs: i64,
    /// Playback state (`Unplayed`, `InProgress`, `Completed`).
    pub state: String,
    /// Progress ratio `0.0..=1.0`.
    pub progress_ratio: f64,
    /// Cumulative play count.
    pub play_count: i64,
    /// Timestamp of most recent playback event.
    pub last_played_at: String,
    /// Enrolled device ID, if known.
    pub device_id: Option<String>,
    /// Selected audio stream index.
    pub selected_audio_stream: Option<i64>,
    /// Selected subtitle stream index.
    pub selected_subtitle_stream: Option<i64>,
    /// Subtitle enabled flag (`0` or `1`).
    pub subtitle_enabled: i64,
}

/// Persisted user favorite row (`user_favorites`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct PersistedFavoriteRecord {
    /// Viewer profile ID.
    pub profile_id: String,
    /// Favorited media item ID.
    pub media_id: String,
    /// Timestamp when added.
    pub added_at: String,
}

/// Persisted cryptographic audit chain row (`audit_chain_records`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct PersistedAuditChainRecord {
    /// Monotonic 0-based sequence number.
    pub sequence_number: i64,
    /// UTC timestamp in milliseconds.
    pub timestamp_utc_ms: i64,
    /// Debug/display event type name.
    pub event_type: String,
    /// Resource URN string.
    pub resource_urn: String,
    /// 32-byte previous chain hash.
    pub prev_chain_hash: Vec<u8>,
    /// 32-byte entry hash.
    pub entry_hash: Vec<u8>,
    /// Full JSON-serialized `AuditRecord` for lossless chain verification across restarts.
    pub record_json: String,
}

/// Repository persisting catalog, mtimes, watch history, favorites, and audit chain state.
#[derive(Debug, Clone)]
pub struct CatalogStateRepository {
    db: SqliteDb,
}

impl CatalogStateRepository {
    /// Creates a new `CatalogStateRepository` backed by the provided `SqliteDb`.
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    /// Atomically upserts a batch of catalog entities inside a single write transaction.
    pub async fn upsert_catalog_entities(
        &self,
        entities: &[PersistedCatalogEntity],
    ) -> Result<(), UMHError> {
        if entities.is_empty() {
            return Ok(());
        }
        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(format!("Failed to begin catalog tx: {e}")))?;

        for ent in entities {
            sqlx::query(
                "INSERT INTO catalog_entities (entity_id, domain, title, sort_title, payload_json, updated_at) \
                 VALUES (?, ?, ?, ?, ?, ?) \
                 ON CONFLICT(entity_id) DO UPDATE SET \
                    domain = excluded.domain, \
                    title = excluded.title, \
                    sort_title = excluded.sort_title, \
                    payload_json = excluded.payload_json, \
                    updated_at = excluded.updated_at;",
            )
            .bind(&ent.entity_id)
            .bind(&ent.domain)
            .bind(&ent.title)
            .bind(&ent.sort_title)
            .bind(&ent.payload_json)
            .bind(ent.updated_at)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                UMHError::Database(format!(
                    "Failed to upsert catalog entity '{}': {e}",
                    ent.entity_id
                ))
            })?;
        }

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(format!("Failed to commit catalog tx: {e}")))?;
        Ok(())
    }

    /// Lists all persisted catalog entities.
    pub async fn list_catalog_entities(&self) -> Result<Vec<PersistedCatalogEntity>, UMHError> {
        sqlx::query_as::<_, PersistedCatalogEntity>(
            "SELECT entity_id, domain, title, sort_title, payload_json, updated_at \
             FROM catalog_entities ORDER BY sort_title ASC;",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list catalog entities: {e}")))
    }

    /// Atomically upserts incremental scanner modification timestamps.
    pub async fn upsert_scanned_mtimes(
        &self,
        entries: &[(String, i64)],
        updated_at: i64,
    ) -> Result<(), UMHError> {
        if entries.is_empty() {
            return Ok(());
        }
        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(format!("Failed to begin mtime tx: {e}")))?;

        for (file_path, mtime_secs) in entries {
            sqlx::query(
                "INSERT INTO scanned_file_mtimes (file_path, mtime_secs, updated_at) \
                 VALUES (?, ?, ?) \
                 ON CONFLICT(file_path) DO UPDATE SET \
                    mtime_secs = excluded.mtime_secs, \
                    updated_at = excluded.updated_at;",
            )
            .bind(file_path)
            .bind(*mtime_secs)
            .bind(updated_at)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                UMHError::Database(format!("Failed to upsert mtime for '{file_path}': {e}"))
            })?;
        }

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(format!("Failed to commit mtime tx: {e}")))?;
        Ok(())
    }

    /// Lists all persisted scanner file mtimes.
    pub async fn list_scanned_mtimes(&self) -> Result<Vec<PersistedScannedMtime>, UMHError> {
        sqlx::query_as::<_, PersistedScannedMtime>(
            "SELECT file_path, mtime_secs FROM scanned_file_mtimes;",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list scanned mtimes: {e}")))
    }

    /// Upserts a playback watch progress entry.
    pub async fn upsert_watch_progress(
        &self,
        rec: &PersistedWatchHistoryRecord,
    ) -> Result<(), UMHError> {
        sqlx::query(
            "INSERT INTO profile_watch_history (\
                profile_id, media_id, position_secs, duration_secs, state, progress_ratio, play_count, last_played_at, device_id, selected_audio_stream, selected_subtitle_stream, subtitle_enabled\
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(profile_id, media_id) DO UPDATE SET \
                position_secs = excluded.position_secs, \
                duration_secs = excluded.duration_secs, \
                state = excluded.state, \
                progress_ratio = excluded.progress_ratio, \
                play_count = excluded.play_count, \
                last_played_at = excluded.last_played_at, \
                device_id = excluded.device_id, \
                selected_audio_stream = excluded.selected_audio_stream, \
                selected_subtitle_stream = excluded.selected_subtitle_stream, \
                subtitle_enabled = excluded.subtitle_enabled;",
        )
        .bind(&rec.profile_id)
        .bind(&rec.media_id)
        .bind(rec.position_secs)
        .bind(rec.duration_secs)
        .bind(&rec.state)
        .bind(rec.progress_ratio)
        .bind(rec.play_count)
        .bind(&rec.last_played_at)
        .bind(&rec.device_id)
        .bind(rec.selected_audio_stream)
        .bind(rec.selected_subtitle_stream)
        .bind(rec.subtitle_enabled)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| {
            UMHError::Database(format!(
                "Failed to upsert watch history ({}, {}): {e}",
                rec.profile_id, rec.media_id
            ))
        })?;
        Ok(())
    }

    /// Deletes a watch progress entry (used by `mark_unplayed`).
    pub async fn delete_watch_progress(
        &self,
        profile_id: &str,
        media_id: &str,
    ) -> Result<bool, UMHError> {
        let res =
            sqlx::query("DELETE FROM profile_watch_history WHERE profile_id = ? AND media_id = ?;")
                .bind(profile_id)
                .bind(media_id)
                .execute(self.db.write_pool())
                .await
                .map_err(|e| {
                    UMHError::Database(format!(
                        "Failed to delete watch history ({profile_id}, {media_id}): {e}"
                    ))
                })?;
        Ok(res.rows_affected() > 0)
    }

    /// Lists all persisted watch progress entries across profiles.
    pub async fn list_watch_history(&self) -> Result<Vec<PersistedWatchHistoryRecord>, UMHError> {
        sqlx::query_as::<_, PersistedWatchHistoryRecord>(
            "SELECT profile_id, media_id, position_secs, duration_secs, state, progress_ratio, play_count, last_played_at, device_id, selected_audio_stream, selected_subtitle_stream, subtitle_enabled \
             FROM profile_watch_history ORDER BY last_played_at DESC;",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list watch history: {e}")))
    }

    /// Adds or updates a favorite item for a profile.
    pub async fn add_favorite(
        &self,
        profile_id: &str,
        media_id: &str,
        added_at: &str,
    ) -> Result<(), UMHError> {
        sqlx::query(
            "INSERT INTO user_favorites (profile_id, media_id, added_at) VALUES (?, ?, ?) \
             ON CONFLICT(profile_id, media_id) DO UPDATE SET added_at = excluded.added_at;",
        )
        .bind(profile_id)
        .bind(media_id)
        .bind(added_at)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| {
            UMHError::Database(format!(
                "Failed to add favorite ({profile_id}, {media_id}): {e}"
            ))
        })?;
        Ok(())
    }

    /// Removes a favorite item for a profile.
    pub async fn remove_favorite(
        &self,
        profile_id: &str,
        media_id: &str,
    ) -> Result<bool, UMHError> {
        let res = sqlx::query("DELETE FROM user_favorites WHERE profile_id = ? AND media_id = ?;")
            .bind(profile_id)
            .bind(media_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| {
                UMHError::Database(format!(
                    "Failed to remove favorite ({profile_id}, {media_id}): {e}"
                ))
            })?;
        Ok(res.rows_affected() > 0)
    }

    /// Lists all persisted favorites.
    pub async fn list_favorites(&self) -> Result<Vec<PersistedFavoriteRecord>, UMHError> {
        sqlx::query_as::<_, PersistedFavoriteRecord>(
            "SELECT profile_id, media_id, added_at FROM user_favorites ORDER BY added_at DESC;",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list favorites: {e}")))
    }

    /// Appends a single lossless cryptographic `AuditRecord` payload.
    pub async fn append_audit_record(
        &self,
        rec: &PersistedAuditChainRecord,
    ) -> Result<(), UMHError> {
        sqlx::query(
            "INSERT INTO audit_chain_records (\
                sequence_number, timestamp_utc_ms, event_type, resource_urn, prev_chain_hash, entry_hash, record_json\
             ) VALUES (?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(sequence_number) DO NOTHING;",
        )
        .bind(rec.sequence_number)
        .bind(rec.timestamp_utc_ms)
        .bind(&rec.event_type)
        .bind(&rec.resource_urn)
        .bind(&rec.prev_chain_hash)
        .bind(&rec.entry_hash)
        .bind(&rec.record_json)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| {
            UMHError::Database(format!(
                "Failed to persist audit chain record #{}: {e}",
                rec.sequence_number
            ))
        })?;
        Ok(())
    }

    /// Lists all persisted cryptographic audit records in strict sequence order.
    pub async fn list_audit_records(&self) -> Result<Vec<PersistedAuditChainRecord>, UMHError> {
        sqlx::query_as::<_, PersistedAuditChainRecord>(
            "SELECT sequence_number, timestamp_utc_ms, event_type, resource_urn, prev_chain_hash, entry_hash, record_json \
             FROM audit_chain_records ORDER BY sequence_number ASC;",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list audit chain records: {e}")))
    }
}
