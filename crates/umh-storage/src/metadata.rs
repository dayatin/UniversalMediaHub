//! Unified cross-platform Virtual File System (VFS) metadata models.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-STO-001`, `FR-STO-002`, `FR-FIL-001`, `FR-FIL-004`).
//!
//! Provides canonical representations for storage root descriptors, 7-state lifecycle status,
//! normalized virtual paths, file types, and detailed file metadata across heterogeneous storage tiers.

use serde::{Deserialize, Serialize};
use std::fmt;
use umh_core::error::UMHError;

use crate::StorageRootStatus;

/// Unique identifier for an enrolled storage root (e.g. `"root_nvme_01"`, `"root_usb_backup"`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StorageRootId(String);

impl StorageRootId {
    /// Creates a new `StorageRootId` after validating format rules.
    ///
    /// # Errors
    /// Returns `UMHError::Config` if the ID is empty, exceeds 64 characters,
    /// or contains characters other than `a-z`, `A-Z`, `0-9`, `_`, or `-`.
    pub fn new(id: impl Into<String>) -> Result<Self, UMHError> {
        let s = id.into();
        if s.is_empty() {
            return Err(UMHError::Config("StorageRootId cannot be empty".into()));
        }
        if s.len() > 64 {
            return Err(UMHError::Config(
                "StorageRootId exceeds maximum length of 64 characters".into(),
            ));
        }
        for ch in s.chars() {
            if !ch.is_ascii_alphanumeric() && ch != '_' && ch != '-' {
                return Err(UMHError::Config(format!(
                    "StorageRootId contains forbidden character '{ch}' (allowed: a-z, 0-9, _, -)"
                )));
            }
        }
        Ok(Self(s))
    }

    /// Returns the raw string slice of the root identifier.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for StorageRootId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl AsRef<str> for StorageRootId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Physical or logical storage tier classification (`FR-STO-001`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StorageClass {
    /// High-speed local solid-state drive (primary scratch, metadata, database, thumbnails).
    FastNvme,
    /// Standard local spinning-disk or bulk SATA SSD (general media library).
    LocalDisk,
    /// Removable USB external drive or SD card (hot-unplug prone lifecycle).
    RemovableUsb,
    /// Network-attached storage mounted via SMB, NFS, or WebDAV.
    NetworkShare,
    /// Optical media (CD, DVD, Blu-ray disc) operating in write-once read-many mode.
    OpticalMedia,
    /// Ephemeral scratch directory (transcoding segments, active downloads).
    EphemeralScratch,
}

impl fmt::Display for StorageClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FastNvme => write!(f, "FastNVMe"),
            Self::LocalDisk => write!(f, "LocalDisk"),
            Self::RemovableUsb => write!(f, "RemovableUSB"),
            Self::NetworkShare => write!(f, "NetworkShare"),
            Self::OpticalMedia => write!(f, "OpticalMedia"),
            Self::EphemeralScratch => write!(f, "EphemeralScratch"),
        }
    }
}

/// Access permission mode configured on the storage root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StorageAccessMode {
    /// Strictly read-only root. All mutation operations (write, delete, rename, truncate) are rejected.
    ReadOnly,
    /// Read-write enabled root. Mutations permitted subject to RBAC authorization.
    ReadWrite,
}

impl fmt::Display for StorageAccessMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadOnly => write!(f, "ReadOnly"),
            Self::ReadWrite => write!(f, "ReadWrite"),
        }
    }
}

/// Canonical metadata descriptor for an enrolled storage root (`FR-STO-001`, `FR-STO-002`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageRootDescriptor {
    /// Unique root identifier.
    pub id: StorageRootId,
    /// Friendly display name (e.g. "4TB Movies Vault", "SanDisk 128GB USB").
    pub name: String,
    /// Canonical host directory path where the root is mounted on the hosting OS.
    pub canonical_host_path: String,
    /// Physical storage classification.
    pub storage_class: StorageClass,
    /// Configured access permissions.
    pub access_mode: StorageAccessMode,
    /// Current seven-state lifecycle status.
    pub status: StorageRootStatus,
    /// Maximum storage quota allocated in bytes (if constrained).
    pub quota_bytes: Option<u64>,
    /// Current used storage in bytes.
    pub used_bytes: u64,
    /// Remaining available free storage in bytes.
    pub available_bytes: u64,
    /// Creation timestamp in epoch seconds.
    pub created_at_epoch_secs: u64,
    /// Timestamp of most recent health check.
    pub last_health_check_epoch_secs: u64,
}

impl StorageRootDescriptor {
    /// Returns `true` if the root is in a state that permits read operations.
    #[must_use]
    pub fn is_readable(&self) -> bool {
        matches!(
            self.status,
            StorageRootStatus::Active
                | StorageRootStatus::ReadOnlyLocked
                | StorageRootStatus::Syncing
        )
    }

    /// Returns `true` if the root permits write/mutation operations.
    #[must_use]
    pub fn is_writable(&self) -> bool {
        self.access_mode == StorageAccessMode::ReadWrite
            && matches!(self.status, StorageRootStatus::Active)
    }
}

/// File classification type within the virtual filesystem hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VfsFileType {
    /// Regular file holding byte content.
    File,
    /// Directory holding other files or subdirectories.
    Directory,
    /// Symbolic link pointing to another path.
    Symlink,
}

impl fmt::Display for VfsFileType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File => write!(f, "File"),
            Self::Directory => write!(f, "Directory"),
            Self::Symlink => write!(f, "Symlink"),
        }
    }
}

/// Unified cross-platform file metadata representation (`FR-FIL-001`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VfsMetadata {
    /// Classification (File, Directory, Symlink).
    pub file_type: VfsFileType,
    /// Total file size in bytes (0 for directories).
    pub size_bytes: u64,
    /// Creation time in UTC milliseconds (if supported by underlying host filesystem).
    pub created_at_utc_ms: Option<u64>,
    /// Last modification time in UTC milliseconds.
    pub modified_at_utc_ms: Option<u64>,
    /// Last access time in UTC milliseconds (if supported).
    pub accessed_at_utc_ms: Option<u64>,
    /// Whether the file is marked read-only on the host filesystem.
    pub is_readonly: bool,
    /// Guessed or probed MIME type (e.g. `"video/mp4"`, `"application/pdf"`).
    pub mime_type: Option<String>,
    /// BLAKE3-256 cryptographic content digest hex (if precomputed or cached).
    pub blake3_hash: Option<String>,
}

impl VfsMetadata {
    /// Constructs metadata representing a directory.
    #[must_use]
    pub fn directory(modified_at_utc_ms: Option<u64>) -> Self {
        Self {
            file_type: VfsFileType::Directory,
            size_bytes: 0,
            created_at_utc_ms: modified_at_utc_ms,
            modified_at_utc_ms,
            accessed_at_utc_ms: modified_at_utc_ms,
            is_readonly: false,
            mime_type: None,
            blake3_hash: None,
        }
    }

    /// Constructs metadata representing a regular file.
    #[must_use]
    pub fn file(size_bytes: u64, modified_at_utc_ms: Option<u64>, is_readonly: bool) -> Self {
        Self {
            file_type: VfsFileType::File,
            size_bytes,
            created_at_utc_ms: modified_at_utc_ms,
            modified_at_utc_ms,
            accessed_at_utc_ms: modified_at_utc_ms,
            is_readonly,
            mime_type: None,
            blake3_hash: None,
        }
    }
}

/// Canonicalized virtual filesystem path within a storage root.
///
/// Invariants enforced:
/// - Always begins with a leading slash `/`
/// - Path separators are normalized strictly to forward slashes `/`
/// - Redundant consecutive slashes are collapsed (e.g. `//` -> `/`)
/// - Relative path traversal segments (`.` and `..`) are strictly forbidden and rejected
/// - Null bytes (`\0`) are strictly forbidden
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct VfsPath(String);

impl VfsPath {
    /// The root path `/`.
    pub const ROOT: Self = Self(String::new());

    /// Parses and validates a raw path string into a canonical `VfsPath`.
    ///
    /// # Errors
    /// Returns `UMHError::PathTraversalAttempt` if the path contains `..`, `.`,
    /// or directory traversal patterns escaping root containment (`ADR-003`).
    pub fn new(raw_path: &str) -> Result<Self, UMHError> {
        if raw_path.contains('\0') {
            return Err(UMHError::PathTraversalAttempt {
                attempted_path: raw_path.to_string(),
            });
        }

        // Normalize Windows backslashes to POSIX forward slashes
        let normalized = raw_path.replace('\\', "/");

        let mut segments = Vec::new();
        for part in normalized.split('/') {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed == "." {
                continue;
            }
            if trimmed == ".." {
                return Err(UMHError::PathTraversalAttempt {
                    attempted_path: raw_path.to_string(),
                });
            }
            // Disallow drive letters (e.g. "C:") embedded inside virtual paths
            if trimmed.len() == 2 && trimmed.ends_with(':') {
                return Err(UMHError::PathTraversalAttempt {
                    attempted_path: raw_path.to_string(),
                });
            }
            segments.push(trimmed);
        }

        if segments.is_empty() {
            Ok(Self("/".to_string()))
        } else {
            let combined = format!("/{}", segments.join("/"));
            Ok(Self(combined))
        }
    }

    /// Returns the normalized virtual path as a string slice (e.g. `"/movies/action/film.mp4"`).
    #[must_use]
    pub fn as_str(&self) -> &str {
        if self.0.is_empty() {
            "/"
        } else {
            &self.0
        }
    }

    /// Returns `true` if this path represents the root `/`.
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.as_str() == "/"
    }

    /// Returns the file or directory name component of this path (if not root).
    #[must_use]
    pub fn file_name(&self) -> Option<&str> {
        if self.is_root() {
            None
        } else {
            self.as_str().rsplit('/').next()
        }
    }

    /// Returns the parent directory path, or `None` if already at root `/`.
    #[must_use]
    pub fn parent(&self) -> Option<Self> {
        if self.is_root() {
            None
        } else {
            let s = self.as_str();
            let idx = s.rfind('/')?;
            if idx == 0 {
                Some(Self::new("/").unwrap_or_else(|_| Self("/".to_string())))
            } else {
                Some(Self(s[..idx].to_string()))
            }
        }
    }

    /// Appends a subpath segment to this path, validating containment.
    ///
    /// # Errors
    /// Returns `UMHError::PathTraversalAttempt` if the segment contains invalid traversal tokens.
    pub fn join(&self, segment: &str) -> Result<Self, UMHError> {
        let child = Self::new(segment)?;
        if self.is_root() {
            Ok(child)
        } else {
            let combined = format!("{}{}", self.as_str(), child.as_str());
            Self::new(&combined)
        }
    }
}

impl fmt::Display for VfsPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl AsRef<str> for VfsPath {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// Directory entry representing a child item discovered during directory enumeration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VfsDirEntry {
    /// Item name within the directory (e.g. `"matrix.mkv"`, `"Subtitles"`).
    pub name: String,
    /// Canonical virtual path of the item.
    pub path: VfsPath,
    /// Metadata associated with the item.
    pub metadata: VfsMetadata,
}

/// Storage capability matrix exposed by a VFS provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StorageCapabilities {
    /// Supports efficient HTTP range reads for video streaming without full file buffering.
    pub supports_streaming_reads: bool,
    /// Supports atomic file renames/swaps on the same storage volume.
    pub supports_atomic_rename: bool,
    /// Supports snapshot or delta file versioning retention.
    pub supports_versioning: bool,
    /// Supports symlinks within root containment boundaries.
    pub supports_symlinks: bool,
    /// Storage medium is located across a network link (e.g. SMB/NFS share).
    pub is_network_remote: bool,
    /// Physical hardware write-lock present (e.g. SD card write-protect switch, WORM disc).
    pub is_hardware_write_protected: bool,
}

impl StorageCapabilities {
    /// Default standard local filesystem capabilities.
    #[must_use]
    pub fn standard_local() -> Self {
        Self {
            supports_streaming_reads: true,
            supports_atomic_rename: true,
            supports_versioning: true,
            supports_symlinks: true,
            is_network_remote: false,
            is_hardware_write_protected: false,
        }
    }

    /// Read-only hardware capability matrix.
    #[must_use]
    pub fn read_only_hardware() -> Self {
        Self {
            supports_streaming_reads: true,
            supports_atomic_rename: false,
            supports_versioning: false,
            supports_symlinks: false,
            is_network_remote: false,
            is_hardware_write_protected: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_storage_root_id_validation() {
        assert!(StorageRootId::new("nvme_drive_01").is_ok());
        assert!(StorageRootId::new("media-vault-2026").is_ok());

        assert!(StorageRootId::new("").is_err());
        assert!(StorageRootId::new("root with spaces").is_err());
        assert!(StorageRootId::new("root/with/slashes").is_err());
        assert!(StorageRootId::new("root!symbols?").is_err());
    }

    #[test]
    fn test_vfs_path_normalization() {
        let p1 = VfsPath::new("/movies/sci-fi/dune.mkv").expect("Valid path");
        assert_eq!(p1.as_str(), "/movies/sci-fi/dune.mkv");
        assert_eq!(p1.file_name(), Some("dune.mkv"));

        let parent = p1.parent().expect("Has parent");
        assert_eq!(parent.as_str(), "/movies/sci-fi");
        let grand = parent.parent().expect("Has grandparent");
        assert_eq!(grand.as_str(), "/movies");
        let root = grand.parent().expect("Has root");
        assert_eq!(root.as_str(), "/");
        assert_eq!(root.parent(), None);

        // Windows slashes normalization
        let win_path =
            VfsPath::new("media\\shows\\ep1.mp4").expect("Normalizes Windows separators");
        assert_eq!(win_path.as_str(), "/media/shows/ep1.mp4");

        // Consecutive slash collapsing
        let double_slashes = VfsPath::new("///media///photos///").expect("Collapses slashes");
        assert_eq!(double_slashes.as_str(), "/media/photos");
    }

    #[test]
    fn test_vfs_path_traversal_rejection() {
        assert!(VfsPath::new("../etc/passwd").is_err());
        assert!(VfsPath::new("/media/../../secret").is_err());
        assert!(VfsPath::new("movies/./../root").is_err());
        assert!(VfsPath::new("C:\\Windows\\System32").is_err());
        assert!(VfsPath::new("/media/\0poison").is_err());
    }

    #[test]
    fn test_vfs_path_join() {
        let base = VfsPath::new("/media").unwrap();
        let joined = base.join("music/rock/song.flac").unwrap();
        assert_eq!(joined.as_str(), "/media/music/rock/song.flac");

        assert!(base.join("../escape").is_err());
    }
}
