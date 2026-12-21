//! Distributed Device Mesh 6-entity metadata repository (`Subphase 3.1.2`, `FR-META-001`, `GAP-05`).
//!
//! Strictly separates:
//! 1. [`PhysicalDeviceRecord`]
//! 2. [`StorageNodeRecord`]
//! 3. [`StorageSourceRecord`]
//! 4. [`LogicalLibraryRecord`]
//! 5. [`LogicalFileRecord`] (immutable UUID logical identity — never content-hash-only)
//! 6. [`PhysicalReplicaRecord`] (concrete multi-source byte replica with BLAKE3 integrity)
//! 7. [`PersistedMetadataEvent`] (Ed25519-signed versioned event log)

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use sqlx::Row;
use umh_core::error::UMHError;

use crate::db::SqliteDb;

/// Physical hardware device identity record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicalDeviceRecord {
    /// Canonical cryptographic device ID.
    pub device_id: String,
    /// Ed25519 public key in lowercase hex.
    pub public_key_hex: String,
    /// Optional visual fingerprint (`UMH-DEV-...`).
    pub visual_fingerprint: Option<String>,
    /// OS platform label (`windows`, `linux`, `macos`, `android`, `ios`, `web`).
    pub os_platform: String,
    /// User-facing hardware label.
    pub display_name: String,
    /// JSON capability metadata.
    pub capabilities_json: String,
    /// Whether this device has been revoked.
    pub revoked: bool,
    /// Creation timestamp (epoch ms).
    pub created_at_ms: i64,
    /// Last update timestamp (epoch ms).
    pub updated_at_ms: i64,
}

/// Running `umh-node` or `umh-host` service instance bound to a physical device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageNodeRecord {
    /// Unique storage node ID.
    pub node_id: String,
    /// Owning physical device ID.
    pub device_id: String,
    /// Operating role (`StandaloneNode`, `PrimaryHub`, `StorageAgent`, `Hybrid`).
    pub role: String,
    /// JSON-serialized endpoints map.
    pub endpoints_json: String,
    /// Node lifecycle status (`Online`, `Offline`, `Suspended`, `Revoked`).
    pub status: String,
    /// Last heartbeat timestamp (epoch ms).
    pub last_seen_ms: i64,
    /// Creation timestamp (epoch ms).
    pub created_at_ms: i64,
}

/// Authorized folder, drive, NAS share, or cloud bucket hosted by a storage node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageSourceRecord {
    /// Unique storage source ID.
    pub source_id: String,
    /// Owning storage node ID.
    pub node_id: String,
    /// Optional legacy `storage_roots.root_id` reference.
    pub legacy_root_id: Option<String>,
    /// Backend driver (`local_fs`, `s3`, `cloudflare_r2`, `webdav`, `sftp`, etc.).
    pub backend_kind: String,
    /// Friendly display name.
    pub name: String,
    /// Canonical local path or remote URI.
    pub root_uri: String,
    /// `ReadOnly` or `ReadWrite`.
    pub access_mode: String,
    /// 7-state storage root lifecycle status.
    pub status: String,
    /// Creation timestamp (epoch ms).
    pub created_at_ms: i64,
    /// Last update timestamp (epoch ms).
    pub updated_at_ms: i64,
}

/// Virtual user-facing library spanning one or more storage sources.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogicalLibraryRecord {
    /// Unique logical library ID.
    pub library_id: String,
    /// Display name.
    pub name: String,
    /// Profile (`Movies`, `Series`, `Music`, `Photos`, `PersonalVideos`, `GeneralFiles`, `Mixed`).
    pub profile_type: String,
    /// JSON ACL definition.
    pub acl_json: String,
    /// Creation timestamp (epoch ms).
    pub created_at_ms: i64,
    /// Last update timestamp (epoch ms).
    pub updated_at_ms: i64,
}

/// Immutable logical file identity decoupled from physical replicas and content hashes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogicalFileRecord {
    /// Immutable UUID logical file identity (preserved across edits and renames).
    pub logical_file_id: String,
    /// Owning logical library ID.
    pub library_id: String,
    /// Logical virtual path inside the library.
    pub logical_path: String,
    /// Optional MIME type.
    pub mime_type: Option<String>,
    /// Monotonic logical version counter.
    pub version_clock: i64,
    /// Hybrid logical clock timestamp string for deterministic ordering.
    pub hlc_timestamp: String,
    /// `true` when logically deleted (tombstone propagated across mesh).
    pub is_tombstone: bool,
    /// Deletion timestamp (epoch ms) when `is_tombstone == true`.
    pub deleted_at_ms: Option<i64>,
    /// Creation timestamp (epoch ms).
    pub created_at_ms: i64,
    /// Last update timestamp (epoch ms).
    pub updated_at_ms: i64,
}

/// Concrete physical byte replica of a [`LogicalFileRecord`] residing on a [`StorageSourceRecord`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicalReplicaRecord {
    /// Unique replica ID.
    pub replica_id: String,
    /// Logical file this replica materializes.
    pub logical_file_id: String,
    /// Storage source holding the bytes.
    pub source_id: String,
    /// Relative path inside the storage source.
    pub relative_path: String,
    /// Byte length of this replica.
    pub size_bytes: i64,
    /// BLAKE3-256 hex digest (integrity & dedup attribute, never sole logical identity).
    pub blake3_hash: String,
    /// Filesystem/object modification timestamp (epoch ms).
    pub mtime_ms: i64,
    /// Availability state (`Online`, `Offline`, `Syncing`, `Corrupt`, `Deleted`).
    pub availability: String,
    /// Last integrity/reachability verification timestamp (epoch ms).
    pub last_verified_ms: i64,
}

/// Persisted Ed25519-signed versioned metadata mutation event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedMetadataEvent {
    /// Unique event ID.
    pub event_id: String,
    /// Originating storage node ID.
    pub node_id: String,
    /// Monotonic HLC timestamp string.
    pub hlc_timestamp: String,
    /// Target immutable `logical_file_id`.
    pub logical_file_id: String,
    /// Mutation operation (`Create`, `Update`, `Rename`, `Delete`, `ConflictCopy`, `AclChange`).
    pub op: String,
    /// JSON payload describing the mutation.
    pub payload_json: String,
    /// Hex-encoded Ed25519 signature over canonical event fields.
    pub signature_hex: String,
    /// Creation timestamp (epoch ms).
    pub created_at_ms: i64,
}

/// SQLite WAL repository for the 6-entity distributed mesh metadata schema (`0011+`).
#[derive(Debug, Clone)]
pub struct MeshMetadataRepository {
    db: SqliteDb,
}

impl MeshMetadataRepository {
    /// Creates a new [`MeshMetadataRepository`] bound to `db`.
    #[must_use]
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    /// Inserts or updates a [`PhysicalDeviceRecord`].
    ///
    /// # Errors
    /// Returns [`UMHError::StorageIo`] on SQLite failure.
    pub async fn upsert_physical_device(&self, rec: &PhysicalDeviceRecord) -> Result<(), UMHError> {
        sqlx::query(
            "INSERT INTO physical_devices (device_id, public_key_hex, visual_fingerprint, os_platform, display_name, capabilities_json, revoked, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(device_id) DO UPDATE SET
               public_key_hex = excluded.public_key_hex,
               visual_fingerprint = excluded.visual_fingerprint,
               os_platform = excluded.os_platform,
               display_name = excluded.display_name,
               capabilities_json = excluded.capabilities_json,
               revoked = excluded.revoked,
               updated_at_ms = excluded.updated_at_ms",
        )
        .bind(&rec.device_id)
        .bind(&rec.public_key_hex)
        .bind(&rec.visual_fingerprint)
        .bind(&rec.os_platform)
        .bind(&rec.display_name)
        .bind(&rec.capabilities_json)
        .bind(i64::from(rec.revoked))
        .bind(rec.created_at_ms)
        .bind(rec.updated_at_ms)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed upserting physical_device: {e}")))?;
        Ok(())
    }

    /// Inserts or updates a [`StorageNodeRecord`].
    ///
    /// # Errors
    /// Returns [`UMHError::StorageIo`] on SQLite failure.
    pub async fn upsert_storage_node(&self, rec: &StorageNodeRecord) -> Result<(), UMHError> {
        sqlx::query(
            "INSERT INTO storage_nodes (node_id, device_id, role, endpoints_json, status, last_seen_ms, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(node_id) DO UPDATE SET
               role = excluded.role,
               endpoints_json = excluded.endpoints_json,
               status = excluded.status,
               last_seen_ms = excluded.last_seen_ms",
        )
        .bind(&rec.node_id)
        .bind(&rec.device_id)
        .bind(&rec.role)
        .bind(&rec.endpoints_json)
        .bind(&rec.status)
        .bind(rec.last_seen_ms)
        .bind(rec.created_at_ms)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed upserting storage_node: {e}")))?;
        Ok(())
    }

    /// Inserts or updates a [`StorageSourceRecord`].
    ///
    /// # Errors
    /// Returns [`UMHError::StorageIo`] on SQLite failure.
    pub async fn upsert_storage_source(&self, rec: &StorageSourceRecord) -> Result<(), UMHError> {
        sqlx::query(
            "INSERT INTO storage_sources (source_id, node_id, legacy_root_id, backend_kind, name, root_uri, access_mode, status, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(source_id) DO UPDATE SET
               name = excluded.name,
               root_uri = excluded.root_uri,
               access_mode = excluded.access_mode,
               status = excluded.status,
               updated_at_ms = excluded.updated_at_ms",
        )
        .bind(&rec.source_id)
        .bind(&rec.node_id)
        .bind(&rec.legacy_root_id)
        .bind(&rec.backend_kind)
        .bind(&rec.name)
        .bind(&rec.root_uri)
        .bind(&rec.access_mode)
        .bind(&rec.status)
        .bind(rec.created_at_ms)
        .bind(rec.updated_at_ms)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed upserting storage_source: {e}")))?;
        Ok(())
    }

    /// Inserts or updates a [`LogicalLibraryRecord`].
    ///
    /// # Errors
    /// Returns [`UMHError::StorageIo`] on SQLite failure.
    pub async fn upsert_logical_library(&self, rec: &LogicalLibraryRecord) -> Result<(), UMHError> {
        sqlx::query(
            "INSERT INTO logical_libraries (library_id, name, profile_type, acl_json, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(library_id) DO UPDATE SET
               name = excluded.name,
               profile_type = excluded.profile_type,
               acl_json = excluded.acl_json,
               updated_at_ms = excluded.updated_at_ms",
        )
        .bind(&rec.library_id)
        .bind(&rec.name)
        .bind(&rec.profile_type)
        .bind(&rec.acl_json)
        .bind(rec.created_at_ms)
        .bind(rec.updated_at_ms)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed upserting logical_library: {e}")))?;
        Ok(())
    }

    /// Inserts or updates a [`LogicalFileRecord`].
    ///
    /// # Errors
    /// Returns [`UMHError::StorageIo`] on SQLite failure.
    pub async fn upsert_logical_file(&self, rec: &LogicalFileRecord) -> Result<(), UMHError> {
        sqlx::query(
            "INSERT INTO logical_files (logical_file_id, library_id, logical_path, mime_type, version_clock, hlc_timestamp, is_tombstone, deleted_at_ms, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(logical_file_id) DO UPDATE SET
               logical_path = excluded.logical_path,
               mime_type = excluded.mime_type,
               version_clock = excluded.version_clock,
               hlc_timestamp = excluded.hlc_timestamp,
               is_tombstone = excluded.is_tombstone,
               deleted_at_ms = excluded.deleted_at_ms,
               updated_at_ms = excluded.updated_at_ms",
        )
        .bind(&rec.logical_file_id)
        .bind(&rec.library_id)
        .bind(&rec.logical_path)
        .bind(&rec.mime_type)
        .bind(rec.version_clock)
        .bind(&rec.hlc_timestamp)
        .bind(i64::from(rec.is_tombstone))
        .bind(rec.deleted_at_ms)
        .bind(rec.created_at_ms)
        .bind(rec.updated_at_ms)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed upserting logical_file: {e}")))?;
        Ok(())
    }

    /// Fetches a [`LogicalFileRecord`] by immutable `logical_file_id`.
    ///
    /// # Errors
    /// Returns [`UMHError::StorageIo`] on SQLite failure.
    pub async fn get_logical_file(
        &self,
        logical_file_id: &str,
    ) -> Result<Option<LogicalFileRecord>, UMHError> {
        let row = sqlx::query(
            "SELECT logical_file_id, library_id, logical_path, mime_type, version_clock, hlc_timestamp, is_tombstone, deleted_at_ms, created_at_ms, updated_at_ms
             FROM logical_files WHERE logical_file_id = ?1",
        )
        .bind(logical_file_id)
        .fetch_optional(self.db.read_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed reading logical_file: {e}")))?;

        Ok(row.map(|r| LogicalFileRecord {
            logical_file_id: r.get("logical_file_id"),
            library_id: r.get("library_id"),
            logical_path: r.get("logical_path"),
            mime_type: r.get("mime_type"),
            version_clock: r.get("version_clock"),
            hlc_timestamp: r.get("hlc_timestamp"),
            is_tombstone: r.get::<i64, _>("is_tombstone") != 0,
            deleted_at_ms: r.get("deleted_at_ms"),
            created_at_ms: r.get("created_at_ms"),
            updated_at_ms: r.get("updated_at_ms"),
        }))
    }

    /// Marks a logical file as deleted via a tombstone while preserving its immutable ID and history.
    ///
    /// # Errors
    /// Returns [`UMHError::StorageIo`] on SQLite failure.
    pub async fn mark_logical_file_tombstone(
        &self,
        logical_file_id: &str,
        hlc_timestamp: &str,
        deleted_at_ms: i64,
    ) -> Result<(), UMHError> {
        sqlx::query(
            "UPDATE logical_files
             SET is_tombstone = 1,
                 deleted_at_ms = ?2,
                 hlc_timestamp = ?3,
                 version_clock = version_clock + 1,
                 updated_at_ms = ?2
             WHERE logical_file_id = ?1",
        )
        .bind(logical_file_id)
        .bind(deleted_at_ms)
        .bind(hlc_timestamp)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed marking logical_file tombstone: {e}")))?;
        Ok(())
    }

    /// Inserts or updates a [`PhysicalReplicaRecord`].
    ///
    /// # Errors
    /// Returns [`UMHError::StorageIo`] on SQLite failure.
    pub async fn upsert_physical_replica(
        &self,
        rec: &PhysicalReplicaRecord,
    ) -> Result<(), UMHError> {
        sqlx::query(
            "INSERT INTO physical_replicas (replica_id, logical_file_id, source_id, relative_path, size_bytes, blake3_hash, mtime_ms, availability, last_verified_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(replica_id) DO UPDATE SET
               size_bytes = excluded.size_bytes,
               blake3_hash = excluded.blake3_hash,
               mtime_ms = excluded.mtime_ms,
               availability = excluded.availability,
               last_verified_ms = excluded.last_verified_ms",
        )
        .bind(&rec.replica_id)
        .bind(&rec.logical_file_id)
        .bind(&rec.source_id)
        .bind(&rec.relative_path)
        .bind(rec.size_bytes)
        .bind(&rec.blake3_hash)
        .bind(rec.mtime_ms)
        .bind(&rec.availability)
        .bind(rec.last_verified_ms)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed upserting physical_replica: {e}")))?;
        Ok(())
    }

    /// Lists all [`PhysicalReplicaRecord`]s associated with `logical_file_id`.
    ///
    /// # Errors
    /// Returns [`UMHError::StorageIo`] on SQLite failure.
    pub async fn list_replicas_for_file(
        &self,
        logical_file_id: &str,
    ) -> Result<Vec<PhysicalReplicaRecord>, UMHError> {
        let rows = sqlx::query(
            "SELECT replica_id, logical_file_id, source_id, relative_path, size_bytes, blake3_hash, mtime_ms, availability, last_verified_ms
             FROM physical_replicas WHERE logical_file_id = ?1 ORDER BY availability ASC, replica_id ASC",
        )
        .bind(logical_file_id)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed listing physical_replicas: {e}")))?;

        Ok(rows
            .into_iter()
            .map(|r| PhysicalReplicaRecord {
                replica_id: r.get("replica_id"),
                logical_file_id: r.get("logical_file_id"),
                source_id: r.get("source_id"),
                relative_path: r.get("relative_path"),
                size_bytes: r.get("size_bytes"),
                blake3_hash: r.get("blake3_hash"),
                mtime_ms: r.get("mtime_ms"),
                availability: r.get("availability"),
                last_verified_ms: r.get("last_verified_ms"),
            })
            .collect())
    }

    /// Updates availability (`Online` / `Offline`) for all replicas residing on `source_id`
    /// without deleting logical files (e.g. when a removable USB drive is unplugged).
    ///
    /// # Errors
    /// Returns [`UMHError::StorageIo`] on SQLite failure.
    pub async fn set_source_replicas_availability(
        &self,
        source_id: &str,
        availability: &str,
    ) -> Result<u64, UMHError> {
        let res =
            sqlx::query("UPDATE physical_replicas SET availability = ?2 WHERE source_id = ?1")
                .bind(source_id)
                .bind(availability)
                .execute(self.db.write_pool())
                .await
                .map_err(|e| {
                    UMHError::StorageIo(format!("Failed updating source replica availability: {e}"))
                })?;
        Ok(res.rows_affected())
    }

    /// Appends an Ed25519-signed [`PersistedMetadataEvent`] idempotently (`INSERT OR IGNORE`).
    ///
    /// # Errors
    /// Returns [`UMHError::StorageIo`] on SQLite failure.
    pub async fn append_metadata_event(
        &self,
        evt: &PersistedMetadataEvent,
    ) -> Result<bool, UMHError> {
        let res = sqlx::query(
            "INSERT OR IGNORE INTO metadata_events (event_id, node_id, hlc_timestamp, logical_file_id, op, payload_json, signature_hex, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )
        .bind(&evt.event_id)
        .bind(&evt.node_id)
        .bind(&evt.hlc_timestamp)
        .bind(&evt.logical_file_id)
        .bind(&evt.op)
        .bind(&evt.payload_json)
        .bind(&evt.signature_hex)
        .bind(evt.created_at_ms)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed appending metadata_event: {e}")))?;
        Ok(res.rows_affected() > 0)
    }

    /// Lists persisted metadata events strictly newer than `since_hlc` in deterministic HLC order.
    ///
    /// # Errors
    /// Returns [`UMHError::StorageIo`] on SQLite failure.
    pub async fn list_metadata_events_since(
        &self,
        since_hlc: &str,
        limit: i64,
    ) -> Result<Vec<PersistedMetadataEvent>, UMHError> {
        let rows = sqlx::query(
            "SELECT event_id, node_id, hlc_timestamp, logical_file_id, op, payload_json, signature_hex, created_at_ms
             FROM metadata_events
             WHERE hlc_timestamp > ?1
             ORDER BY hlc_timestamp ASC, event_id ASC
             LIMIT ?2",
        )
        .bind(since_hlc)
        .bind(limit)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::StorageIo(format!("Failed querying metadata_events: {e}")))?;

        Ok(rows
            .into_iter()
            .map(|r| PersistedMetadataEvent {
                event_id: r.get("event_id"),
                node_id: r.get("node_id"),
                hlc_timestamp: r.get("hlc_timestamp"),
                logical_file_id: r.get("logical_file_id"),
                op: r.get("op"),
                payload_json: r.get("payload_json"),
                signature_hex: r.get("signature_hex"),
                created_at_ms: r.get("created_at_ms"),
            })
            .collect())
    }
}
