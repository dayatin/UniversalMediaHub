//! Strongly-Typed Repository Domain Models for Universal Media Hub.
//!
//! Maps database tables and queries directly to Rust types without data loss.
//! Conforms to `ADR-002`, `FR-HOST-002`, `FR-HOST-003`, `FR-STR-001`, `FR-FIL-001`, and `FR-IAM-010`.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::metadata::{StorageAccessMode, StorageClass};
use crate::StorageRootStatus;

/// Stored representation of a storage root in the catalog (`storage_roots`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct StorageRootRecord {
    /// Canonical storage root identifier (UUID).
    pub root_id: String,
    /// User-friendly label (e.g. "Primary Media NVMe").
    pub name: String,
    /// Confined local filesystem path.
    pub path: String,
    /// Storage medium tier (`FastNvme`, `LocalHdd`, etc.).
    pub storage_class: String,
    /// Read-Write or Read-Only mode.
    pub access_mode: String,
    /// 7-state lifecycle status (`Active`, `Syncing`, `Offline`, etc.).
    pub status: String,
    /// Total storage capacity in bytes, if available.
    pub total_bytes: Option<i64>,
    /// Consumed storage in bytes, if available.
    pub used_bytes: Option<i64>,
    /// Creation timestamp (RFC 3339).
    pub created_at: String,
    /// Last update timestamp (RFC 3339).
    pub updated_at: String,
}

impl StorageRootRecord {
    /// Parse `storage_class` string into domain `StorageClass`.
    pub fn parsed_storage_class(&self) -> Option<StorageClass> {
        match self.storage_class.as_str() {
            "FastNvme" => Some(StorageClass::FastNvme),
            "LocalDisk" => Some(StorageClass::LocalDisk),
            "RemovableUsb" => Some(StorageClass::RemovableUsb),
            "NetworkShare" => Some(StorageClass::NetworkShare),
            "OpticalMedia" => Some(StorageClass::OpticalMedia),
            "EphemeralScratch" => Some(StorageClass::EphemeralScratch),
            _ => None,
        }
    }

    /// Parse `access_mode` string into domain `StorageAccessMode`.
    pub fn parsed_access_mode(&self) -> Option<StorageAccessMode> {
        match self.access_mode.as_str() {
            "ReadWrite" => Some(StorageAccessMode::ReadWrite),
            "ReadOnly" => Some(StorageAccessMode::ReadOnly),
            _ => None,
        }
    }

    /// Parse `status` string into domain `StorageRootStatus`.
    pub fn parsed_status(&self) -> Option<StorageRootStatus> {
        match self.status.as_str() {
            "Active" => Some(StorageRootStatus::Active),
            "Syncing" => Some(StorageRootStatus::Syncing),
            "Degraded" => Some(StorageRootStatus::Degraded),
            "Suspended" => Some(StorageRootStatus::Suspended),
            "Offline" => Some(StorageRootStatus::Offline),
            "ReadOnlyLocked" => Some(StorageRootStatus::ReadOnlyLocked),
            "Revoked" => Some(StorageRootStatus::Revoked),
            _ => None,
        }
    }
}

/// Stored representation of a content-addressed deduplication blob (`file_blobs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct FileBlobRecord {
    /// Full BLAKE3 content hash in 64-character lowercase hexadecimal format.
    pub blob_id: String,
    /// Total byte size of the content.
    pub file_size: i64,
    /// Tier-1 sparse sample BLAKE3 digest (32 bytes).
    pub sample_blake3: Vec<u8>,
    /// Tier-2 full streaming BLAKE3 digest (32 bytes).
    pub full_blake3: Vec<u8>,
    /// Timestamp when first ingested into the hub (RFC 3339).
    pub first_seen_at: String,
}

/// Stored representation of a file in the virtual filesystem catalog (`files`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct FileRecord {
    /// Unique file identifier (UUID).
    pub file_id: String,
    /// Storage root containing this file.
    pub storage_root_id: String,
    /// Traversal-proof normalized relative path within the root.
    pub relative_path: String,
    /// Isolated filename (base name).
    pub filename: String,
    /// Optional foreign key to content blob for deduplication.
    pub blob_id: Option<String>,
    /// File size in bytes.
    pub file_size: i64,
    /// Resolved MIME type string.
    pub mime_type: Option<String>,
    /// Modification timestamp in UNIX epoch milliseconds.
    pub mtime: i64,
    /// 1 if directory, 0 if regular file.
    pub is_directory: i64,
    /// 1 if deleted, 0 if active.
    pub is_deleted: i64,
    /// Timestamp when indexed (RFC 3339).
    pub indexed_at: String,
}

/// Stored search match result returned from FTS5 or Trigram queries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromRow)]
pub struct SearchResultRecord {
    /// Target file identifier.
    pub file_id: String,
    /// Target storage root identifier.
    pub storage_root_id: String,
    /// Relative path within storage root.
    pub relative_path: String,
    /// Base filename.
    pub filename: String,
    /// Media title, if available.
    pub title: Option<String>,
    /// BM25 ranking score (lower values denote higher relevance).
    pub rank: f64,
}

/// Cryptographic tamper-evident audit record (`audit_logs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct AuditLogRecord {
    /// Unique log record identifier (UUID).
    pub log_id: String,
    /// Monotonically increasing sequence number (0 = genesis).
    pub sequence_number: i64,
    /// High-precision UTC timestamp in nanoseconds.
    pub timestamp_ns: i64,
    /// Canonical event type identifier (e.g. "AUTH_LOGIN", "FILE_MUTATION").
    pub event_type: String,
    /// Account ID or device ID initiating the action.
    pub actor_id: String,
    /// Resource ID affected, if applicable.
    pub target_id: Option<String>,
    /// Deterministic canonical JSON payload.
    pub details_json: String,
    /// 32-byte BLAKE3 hash of the previous record in the chain.
    pub prev_hash: Vec<u8>,
    /// 32-byte BLAKE3 hash of this record.
    pub record_hash: Vec<u8>,
}
