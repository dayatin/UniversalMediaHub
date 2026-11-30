//! File mutation, safe rename, atomic write, and versioning retention engine.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-FIL-004`, `FR-FIL-008`, `FR-STO-001`, `AMB-03`).
//!
//! Provides:
//! 1. Isolated chunked upload staging (`.umh-staging/<upload_id>.part`).
//! 2. Pre-commit BLAKE3 cryptographic integrity verification.
//! 3. Crash-safe atomic staging swap with automatic rollback on error.
//! 4. Optional bounded file revision versioning (`.umh-versions/<rel_path>.<ts>.<hash>.vumh`).
//! 5. Historical version restoration and automatic retention pruning.
//! 6. Stale upload staging garbage collection.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime};
use tracing::{debug, warn};
use umh_core::error::UMHError;

use crate::containment::StorageSandbox;
use crate::local_provider::guess_mime_type;
use crate::metadata::{VfsFileType, VfsMetadata, VfsPath};

static MUTATION_COUNTER: AtomicU64 = AtomicU64::new(1);
const HASH_BUFFER_SIZE: usize = 64 * 1024;

/// Configuration governing file versioning retention (`AMB-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersioningConfig {
    /// Whether versioning retention is active on this storage root.
    pub enabled: bool,
    /// Maximum historical revisions retained per file before pruning oldest (e.g. 5).
    pub max_versions_per_file: usize,
    /// Maximum age in days before historical revisions are eligible for cleanup (e.g. 30 days).
    pub max_age_days: Option<u32>,
}

impl Default for VersioningConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_versions_per_file: 5,
            max_age_days: Some(30),
        }
    }
}

impl VersioningConfig {
    /// Creates a disabled versioning configuration.
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            max_versions_per_file: 0,
            max_age_days: None,
        }
    }

    /// Creates an enabled versioning configuration with custom retention limits.
    #[must_use]
    pub fn enabled(max_versions_per_file: usize, max_age_days: Option<u32>) -> Self {
        Self {
            enabled: true,
            max_versions_per_file,
            max_age_days,
        }
    }
}

/// Metadata record representing an archived historical version of a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileVersionRecord {
    /// The target VFS path this revision was archived from.
    pub target_vfs_path: VfsPath,
    /// Epoch timestamp in milliseconds when this revision was archived.
    pub version_timestamp_ms: u64,
    /// Name of the archive file in `.umh-versions`.
    pub archived_filename: String,
    /// File size in bytes.
    pub size_bytes: u64,
    /// BLAKE3 hex digest of the archived content.
    pub blake3_hash: String,
}

/// In-flight chunked upload staging session writing to `.umh-staging/<upload_id>.part`.
#[derive(Debug, Clone)]
pub struct StagingSession {
    upload_id: String,
    target_vfs_path: VfsPath,
    staging_host_path: PathBuf,
    expected_blake3: Option<[u8; 32]>,
    created_at_epoch_secs: u64,
}

impl StagingSession {
    /// Returns the unique upload identifier.
    #[must_use]
    pub fn upload_id(&self) -> &str {
        &self.upload_id
    }

    /// Returns the planned target virtual path.
    #[must_use]
    pub fn target_vfs_path(&self) -> &VfsPath {
        &self.target_vfs_path
    }

    /// Returns the path to the physical staging file on disk.
    #[must_use]
    pub fn staging_host_path(&self) -> &Path {
        &self.staging_host_path
    }

    /// Returns the creation epoch timestamp.
    #[must_use]
    pub fn created_at_epoch_secs(&self) -> u64 {
        self.created_at_epoch_secs
    }

    /// Writes a chunk of data to the staging file at the given byte offset.
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` on disk write failure.
    pub fn write_chunk(&self, offset: u64, data: &[u8]) -> Result<usize, UMHError> {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&self.staging_host_path)
            .map_err(|err| {
                UMHError::StorageIo(format!(
                    "Failed to open staging file {}: {err}",
                    self.staging_host_path.display()
                ))
            })?;

        file.seek(SeekFrom::Start(offset)).map_err(|err| {
            UMHError::StorageIo(format!(
                "Failed to seek in staging file {}: {err}",
                self.staging_host_path.display()
            ))
        })?;

        file.write_all(data).map_err(|err| {
            UMHError::StorageIo(format!(
                "Failed to write chunk to staging file {}: {err}",
                self.staging_host_path.display()
            ))
        })?;

        file.flush().map_err(|err| {
            UMHError::StorageIo(format!(
                "Failed to flush staging file {}: {err}",
                self.staging_host_path.display()
            ))
        })?;

        Ok(data.len())
    }

    /// Queries the current size of the staged file in bytes.
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` on query failure.
    pub fn current_size(&self) -> Result<u64, UMHError> {
        if !self.staging_host_path.exists() {
            return Ok(0);
        }
        let meta = fs::metadata(&self.staging_host_path).map_err(|err| {
            UMHError::StorageIo(format!(
                "Failed to read staging metadata {}: {err}",
                self.staging_host_path.display()
            ))
        })?;
        Ok(meta.len())
    }

    /// Computes the cryptographic BLAKE3-256 digest of the entire staged file.
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` on read failure.
    pub fn compute_blake3(&self) -> Result<[u8; 32], UMHError> {
        let mut file = File::open(&self.staging_host_path).map_err(|err| {
            UMHError::StorageIo(format!(
                "Failed to open staging file for BLAKE3 hash {}: {err}",
                self.staging_host_path.display()
            ))
        })?;

        let mut hasher = blake3::Hasher::new();
        let mut buffer = vec![0u8; HASH_BUFFER_SIZE];

        loop {
            let bytes_read = file.read(&mut buffer).map_err(|err| {
                UMHError::StorageIo(format!(
                    "Failed to read staging file during hash computation {}: {err}",
                    self.staging_host_path.display()
                ))
            })?;
            if bytes_read == 0 {
                break;
            }
            hasher.update(&buffer[..bytes_read]);
        }

        let digest = hasher.finalize();
        Ok(digest.into())
    }

    /// Verifies the staging file against the session's expected BLAKE3 digest (if configured).
    ///
    /// # Errors
    /// Returns `UMHError::ChunkChecksumMismatch` if the computed hash does not match expected.
    pub fn verify_checksum(&self) -> Result<(), UMHError> {
        if let Some(expected) = self.expected_blake3 {
            let actual = self.compute_blake3()?;
            if actual != expected {
                let exp_hex = blake3::Hash::from(expected).to_hex().to_string();
                let act_hex = blake3::Hash::from(actual).to_hex().to_string();
                warn!(
                    upload_id = %self.upload_id,
                    expected = %exp_hex,
                    actual = %act_hex,
                    "Pre-commit checksum mismatch on staged upload"
                );
                return Err(UMHError::ChunkChecksumMismatch {
                    expected: exp_hex,
                    actual: act_hex,
                });
            }
        }
        Ok(())
    }

    /// Discards the staging file and cleans up scratch resources.
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` if removal fails.
    pub fn discard(self) -> Result<(), UMHError> {
        if self.staging_host_path.exists() {
            fs::remove_file(&self.staging_host_path).map_err(|err| {
                UMHError::StorageIo(format!(
                    "Failed to delete staging file {}: {err}",
                    self.staging_host_path.display()
                ))
            })?;
            debug!(path = %self.staging_host_path.display(), "Staging file discarded");
        }
        Ok(())
    }
}

/// Atomic file mutation, crash-safe swap, and versioning retention engine.
#[derive(Debug, Clone)]
pub struct MutationEngine {
    sandbox: StorageSandbox,
    versioning: VersioningConfig,
}

impl MutationEngine {
    /// Creates a new `MutationEngine` wrapping a verified `StorageSandbox` and `VersioningConfig`.
    #[must_use]
    pub fn new(sandbox: StorageSandbox, versioning: VersioningConfig) -> Self {
        Self {
            sandbox,
            versioning,
        }
    }

    /// Returns a reference to the underlying storage sandbox.
    #[must_use]
    pub fn sandbox(&self) -> &StorageSandbox {
        &self.sandbox
    }

    /// Returns a reference to the active versioning configuration.
    #[must_use]
    pub fn versioning(&self) -> &VersioningConfig {
        &self.versioning
    }

    /// Returns the absolute host path to the internal `.umh-staging` scratch directory.
    #[must_use]
    pub fn staging_dir(&self) -> PathBuf {
        self.sandbox.canonical_root().join(".umh-staging")
    }

    /// Returns the absolute host path to the internal `.umh-versions` repository directory.
    #[must_use]
    pub fn versions_dir(&self) -> PathBuf {
        self.sandbox.canonical_root().join(".umh-versions")
    }

    /// Initializes an isolated staging session for an in-flight chunked upload.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if the root is not writable,
    /// `UMHError::Config` if `upload_id` is invalid, or `UMHError::StorageIo` on filesystem error.
    pub fn init_staging_session(
        &self,
        upload_id: &str,
        target_vfs_path: &VfsPath,
        expected_blake3: Option<[u8; 32]>,
    ) -> Result<StagingSession, UMHError> {
        self.sandbox.assert_writable()?;

        // Validate upload_id: alphanumeric, '_', '-'
        if upload_id.is_empty() || upload_id.len() > 64 {
            return Err(UMHError::Config(
                "Upload ID must be between 1 and 64 characters".into(),
            ));
        }
        for ch in upload_id.chars() {
            if !ch.is_ascii_alphanumeric() && ch != '_' && ch != '-' {
                return Err(UMHError::Config(format!(
                    "Upload ID contains forbidden character '{ch}' (allowed: a-z, 0-9, _, -)"
                )));
            }
        }

        // Validate target path containment beneath root
        let _ = self.sandbox.resolve_vfs_path(target_vfs_path)?;

        let staging_dir = self.staging_dir();
        if !staging_dir.exists() {
            fs::create_dir_all(&staging_dir).map_err(|err| {
                UMHError::StorageIo(format!(
                    "Failed to create staging directory {}: {err}",
                    staging_dir.display()
                ))
            })?;
        }

        let staging_host_path = staging_dir.join(format!("{upload_id}.part"));

        let created_at_epoch_secs = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        Ok(StagingSession {
            upload_id: upload_id.to_string(),
            target_vfs_path: target_vfs_path.clone(),
            staging_host_path,
            expected_blake3,
            created_at_epoch_secs,
        })
    }

    /// Atomically commits a completed staging session to its final target path.
    ///
    /// Implements:
    /// 1. Pre-commit BLAKE3 cryptographic verification.
    /// 2. Versioning archival if target already exists and versioning is enabled (`AMB-03`).
    /// 3. Ephemeral crash-safe backup and rollback on swap error (`FR-FIL-008`).
    /// 4. Automatic version pruning respecting `max_versions_per_file`.
    ///
    /// # Errors
    /// Returns `UMHError::ChunkChecksumMismatch` if checksum verification fails,
    /// or `UMHError::StorageIo` on filesystem failure.
    pub fn commit_staging_session(&self, session: StagingSession) -> Result<VfsMetadata, UMHError> {
        self.sandbox.assert_writable()?;

        if !session.staging_host_path.exists() {
            return Err(UMHError::NotFound(format!(
                "Staging file does not exist: {}",
                session.staging_host_path.display()
            )));
        }

        // 1. Verify cryptographic checksum before touching destination
        if let Err(err) = session.verify_checksum() {
            let _ = session.discard();
            return Err(err);
        }

        let target_host_path = self.sandbox.resolve_vfs_path(&session.target_vfs_path)?;

        // Ensure parent directory of target exists
        if let Some(parent) = target_host_path.parent() {
            if !parent.exists() {
                fs::create_dir_all(parent).map_err(|err| {
                    UMHError::StorageIo(format!(
                        "Failed to create target parent directories for {}: {err}",
                        target_host_path.display()
                    ))
                })?;
            }
        }

        // 2. Target replacement & versioning archival logic
        let target_existed = target_host_path.exists();
        let mut archived_version_path: Option<PathBuf> = None;
        let mut rollback_backup_path: Option<PathBuf> = None;

        if target_existed {
            if self.versioning.enabled {
                // Archive previous file into .umh-versions
                let version_path =
                    self.archive_file_version(&target_host_path, &session.target_vfs_path)?;
                archived_version_path = Some(version_path);
            } else {
                // Create temporary rollback backup
                let count = MUTATION_COUNTER.fetch_add(1, Ordering::Relaxed);
                let backup_path = target_host_path.with_extension(format!("umh_bak_{count}.tmp"));
                fs::rename(&target_host_path, &backup_path).map_err(|err| {
                    UMHError::StorageIo(format!(
                        "Failed to move existing target to backup {}: {err}",
                        backup_path.display()
                    ))
                })?;
                rollback_backup_path = Some(backup_path);
            }
        }

        // 3. Move staging file into place
        if let Err(err) = fs::rename(&session.staging_host_path, &target_host_path) {
            warn!(
                target = %target_host_path.display(),
                error = %err,
                "Atomic staging swap failed; initiating rollback"
            );

            // Rollback from backup or version archive
            if let Some(backup) = rollback_backup_path {
                let _ = fs::rename(&backup, &target_host_path);
            } else if let Some(version) = archived_version_path {
                let _ = fs::rename(&version, &target_host_path);
            }

            return Err(UMHError::StorageIo(format!(
                "Failed to commit staging file to {}: {err}",
                target_host_path.display()
            )));
        }

        // 4. Success: remove ephemeral rollback backup if created
        if let Some(backup) = rollback_backup_path {
            let _ = fs::remove_file(&backup);
        }

        // 5. Prune historical versions if versioning is active
        if self.versioning.enabled {
            let _ = self.prune_versions(&session.target_vfs_path);
        }

        // 6. Query and return committed metadata
        let meta = fs::metadata(&target_host_path).map_err(|err| {
            UMHError::StorageIo(format!(
                "Failed to read committed metadata {}: {err}",
                target_host_path.display()
            ))
        })?;

        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|st| st.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64);

        let created_ms = meta
            .created()
            .ok()
            .and_then(|st| st.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64);

        let mime_type = session
            .target_vfs_path
            .file_name()
            .and_then(guess_mime_type);

        Ok(VfsMetadata {
            file_type: VfsFileType::File,
            size_bytes: meta.len(),
            created_at_utc_ms: created_ms,
            modified_at_utc_ms: modified_ms,
            accessed_at_utc_ms: modified_ms,
            is_readonly: meta.permissions().readonly(),
            mime_type,
            blake3_hash: session
                .expected_blake3
                .map(|h| blake3::Hash::from(h).to_hex().to_string()),
        })
    }

    /// Internal helper: archives an existing target file into `.umh-versions`.
    fn archive_file_version(
        &self,
        target_host_path: &Path,
        target_vfs_path: &VfsPath,
    ) -> Result<PathBuf, UMHError> {
        let versions_dir = self.versions_dir();
        let rel_parent = target_vfs_path
            .parent()
            .map(|p| p.as_str().trim_start_matches('/').to_string())
            .unwrap_or_default();

        let version_subfolder = if rel_parent.is_empty() {
            versions_dir
        } else {
            versions_dir.join(rel_parent)
        };

        if !version_subfolder.exists() {
            fs::create_dir_all(&version_subfolder).map_err(|err| {
                UMHError::StorageIo(format!(
                    "Failed to create version subfolder {}: {err}",
                    version_subfolder.display()
                ))
            })?;
        }

        // Compute current file's BLAKE3 digest for historical tracking
        let mut file = File::open(target_host_path).map_err(|err| {
            UMHError::StorageIo(format!(
                "Failed to open target for versioning hash {}: {err}",
                target_host_path.display()
            ))
        })?;
        let mut hasher = blake3::Hasher::new();
        let mut buf = vec![0u8; HASH_BUFFER_SIZE];
        loop {
            let n = file.read(&mut buf).map_err(|err| {
                UMHError::StorageIo(format!("Failed to read target during versioning: {err}"))
            })?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let digest_prefix = &hasher.finalize().to_hex()[..8];

        let now_ms = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();

        let filename = target_vfs_path.file_name().unwrap_or("file");
        let version_filename = format!("{filename}.{now_ms}.{digest_prefix}.vumh");
        let version_dest = version_subfolder.join(version_filename);

        fs::rename(target_host_path, &version_dest).map_err(|err| {
            UMHError::StorageIo(format!(
                "Failed to move existing target to version archive {}: {err}",
                version_dest.display()
            ))
        })?;

        debug!(
            from = %target_host_path.display(),
            to = %version_dest.display(),
            "Archived historical revision"
        );

        Ok(version_dest)
    }

    /// Lists all historical revisions recorded for a virtual file path.
    ///
    /// Sorted descending by timestamp (newest revision first).
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` on filesystem enumeration failure.
    pub fn list_versions(
        &self,
        target_vfs_path: &VfsPath,
    ) -> Result<Vec<FileVersionRecord>, UMHError> {
        let versions_dir = self.versions_dir();
        let rel_parent = target_vfs_path
            .parent()
            .map(|p| p.as_str().trim_start_matches('/').to_string())
            .unwrap_or_default();

        let version_subfolder = if rel_parent.is_empty() {
            versions_dir
        } else {
            versions_dir.join(rel_parent)
        };

        if !version_subfolder.exists() {
            return Ok(Vec::new());
        }

        let filename = target_vfs_path.file_name().unwrap_or("");
        let prefix = format!("{filename}.");
        let suffix = ".vumh";

        let mut records = Vec::new();

        let read_dir = fs::read_dir(&version_subfolder).map_err(|err| {
            UMHError::StorageIo(format!(
                "Failed to read version directory {}: {err}",
                version_subfolder.display()
            ))
        })?;

        for entry in read_dir.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with(&prefix) && name.ends_with(suffix) {
                // Format: <filename>.<timestamp_ms>.<blake3_prefix>.vumh
                let remainder = name[prefix.len()..name.len() - suffix.len()].to_string();
                let mut parts = remainder.split('.');
                if let (Some(ts_str), Some(hash_prefix)) = (parts.next(), parts.next()) {
                    if let Ok(ts_ms) = ts_str.parse::<u64>() {
                        let meta = entry.metadata().map_err(|err| {
                            UMHError::StorageIo(format!("Failed to read version metadata: {err}"))
                        })?;

                        records.push(FileVersionRecord {
                            target_vfs_path: target_vfs_path.clone(),
                            version_timestamp_ms: ts_ms,
                            archived_filename: name,
                            size_bytes: meta.len(),
                            blake3_hash: hash_prefix.to_string(),
                        });
                    }
                }
            }
        }

        records.sort_by_key(|b| std::cmp::Reverse(b.version_timestamp_ms));
        Ok(records)
    }

    /// Prunes excess or expired historical versions for a given file.
    ///
    /// Respects `max_versions_per_file` and `max_age_days`.
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` on file deletion error.
    pub fn prune_versions(&self, target_vfs_path: &VfsPath) -> Result<usize, UMHError> {
        let mut versions = self.list_versions(target_vfs_path)?;
        if versions.is_empty() {
            return Ok(0);
        }

        let versions_dir = self.versions_dir();
        let rel_parent = target_vfs_path
            .parent()
            .map(|p| p.as_str().trim_start_matches('/').to_string())
            .unwrap_or_default();

        let version_subfolder = if rel_parent.is_empty() {
            versions_dir
        } else {
            versions_dir.join(rel_parent)
        };

        let now_ms = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        let mut pruned_count = 0;

        // 1. Prune by max age days
        if let Some(days) = self.versioning.max_age_days {
            let max_age_ms = (days as u64) * 86_400 * 1000;
            versions.retain(|v| {
                if now_ms.saturating_sub(v.version_timestamp_ms) > max_age_ms {
                    let path = version_subfolder.join(&v.archived_filename);
                    let _ = fs::remove_file(path);
                    pruned_count += 1;
                    false
                } else {
                    true
                }
            });
        }

        // 2. Prune by max versions count (versions is sorted newest to oldest)
        if versions.len() > self.versioning.max_versions_per_file {
            let excess = versions.split_off(self.versioning.max_versions_per_file);
            for v in excess {
                let path = version_subfolder.join(&v.archived_filename);
                if fs::remove_file(&path).is_ok() {
                    pruned_count += 1;
                }
            }
        }

        Ok(pruned_count)
    }

    /// Restores a historical version, replacing the current file while archiving the current state.
    ///
    /// # Errors
    /// Returns `UMHError::NotFound` if the specified version timestamp does not exist,
    /// or `UMHError::StorageIo` on filesystem failure.
    pub fn restore_version(
        &self,
        target_vfs_path: &VfsPath,
        version_timestamp_ms: u64,
    ) -> Result<VfsMetadata, UMHError> {
        self.sandbox.assert_writable()?;

        let versions = self.list_versions(target_vfs_path)?;
        let target_record = versions
            .into_iter()
            .find(|v| v.version_timestamp_ms == version_timestamp_ms)
            .ok_or_else(|| {
                UMHError::NotFound(format!(
                    "Version timestamp {version_timestamp_ms} not found for {}",
                    target_vfs_path.as_str()
                ))
            })?;

        let versions_dir = self.versions_dir();
        let rel_parent = target_vfs_path
            .parent()
            .map(|p| p.as_str().trim_start_matches('/').to_string())
            .unwrap_or_default();

        let version_subfolder = if rel_parent.is_empty() {
            versions_dir
        } else {
            versions_dir.join(rel_parent)
        };

        let version_file_path = version_subfolder.join(&target_record.archived_filename);
        let target_host_path = self.sandbox.resolve_vfs_path(target_vfs_path)?;

        // If target exists, archive current file as a new revision before restoring
        if target_host_path.exists() && self.versioning.enabled {
            let _ = self.archive_file_version(&target_host_path, target_vfs_path)?;
        }

        // Copy historical version to target location
        fs::copy(&version_file_path, &target_host_path).map_err(|err| {
            UMHError::StorageIo(format!(
                "Failed to restore version to {}: {err}",
                target_host_path.display()
            ))
        })?;

        let meta = fs::metadata(&target_host_path).map_err(|err| {
            UMHError::StorageIo(format!("Failed to read restored metadata: {err}"))
        })?;

        Ok(VfsMetadata {
            file_type: VfsFileType::File,
            size_bytes: meta.len(),
            created_at_utc_ms: Some(version_timestamp_ms),
            modified_at_utc_ms: Some(version_timestamp_ms),
            accessed_at_utc_ms: Some(version_timestamp_ms),
            is_readonly: meta.permissions().readonly(),
            mime_type: target_vfs_path.file_name().and_then(guess_mime_type),
            blake3_hash: Some(target_record.blake3_hash),
        })
    }

    /// Garbage collects stale `.part` files in `.umh-staging` older than `max_age_secs`.
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` on enumeration error.
    pub fn clean_expired_staging(&self, max_age_secs: u64) -> Result<usize, UMHError> {
        let staging_dir = self.staging_dir();
        if !staging_dir.exists() {
            return Ok(0);
        }

        let threshold = SystemTime::now()
            .checked_sub(Duration::from_secs(max_age_secs))
            .unwrap_or(SystemTime::UNIX_EPOCH);

        let mut cleaned_count = 0;
        let read_dir = fs::read_dir(&staging_dir).map_err(|err| {
            UMHError::StorageIo(format!(
                "Failed to read staging directory {}: {err}",
                staging_dir.display()
            ))
        })?;

        for entry in read_dir.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".part") {
                if let Ok(meta) = entry.metadata() {
                    if let Ok(modified) = meta.modified() {
                        if modified < threshold && fs::remove_file(entry.path()).is_ok() {
                            cleaned_count += 1;
                        }
                    }
                }
            }
        }

        Ok(cleaned_count)
    }
}

/// Metadata and state for an active in-flight chunked upload session.
#[derive(Debug, Clone)]
pub struct ActiveUploadSession {
    /// Unique upload session ID.
    pub upload_id: String,
    /// Target storage root ID.
    pub root_id: String,
    /// Destination virtual path.
    pub target_vfs_path: VfsPath,
    /// Expected total size in bytes.
    pub expected_total_size: u64,
    /// Chunk size in bytes.
    pub chunk_size_bytes: usize,
    /// Associated staging session writing to `.umh-staging`.
    pub staging_session: StagingSession,
    /// Mutation engine associated with the target root.
    pub mutation_engine: MutationEngine,
}

/// Thread-safe registry tracking in-flight chunked upload sessions (`FR-FIL-004`).
#[derive(Debug, Clone, Default)]
pub struct UploadManager {
    sessions: Arc<RwLock<HashMap<String, ActiveUploadSession>>>,
}

impl UploadManager {
    /// Constructs a new empty `UploadManager`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a newly initialized staging session.
    pub fn insert(&self, session: ActiveUploadSession) {
        if let Ok(mut lock) = self.sessions.write() {
            lock.insert(session.upload_id.clone(), session);
        }
    }

    /// Retrieves an active upload session by ID.
    #[must_use]
    pub fn get(&self, upload_id: &str) -> Option<ActiveUploadSession> {
        self.sessions
            .read()
            .ok()
            .and_then(|lock| lock.get(upload_id).cloned())
    }

    /// Removes and returns an active upload session.
    pub fn remove(&self, upload_id: &str) -> Option<ActiveUploadSession> {
        self.sessions
            .write()
            .ok()
            .and_then(|mut lock| lock.remove(upload_id))
    }

    /// Returns the number of currently tracked active upload sessions.
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.sessions.read().map(|l| l.len()).unwrap_or(0)
    }
}
