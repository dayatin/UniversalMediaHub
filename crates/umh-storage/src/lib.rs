//! `umh-storage`: Filesystem storage engine, VFS abstraction, and containment for Universal Media Hub.
//!
//! Provides the core `VirtualFileSystem` trait, unified cross-platform file metadata,
//! storage root descriptors, 7-state storage root lifecycle model, and containment enforcement.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-STO-001`, `FR-STO-002`, `FR-FIL-001`, `FR-FIL-004`).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use serde::{Deserialize, Serialize};

pub mod backend;
pub mod containment;
pub mod db;
pub mod governance;
pub mod local_provider;
pub mod manager;
pub mod mesh_metadata;
pub mod metadata;
pub mod migrations;
pub mod mutation;
pub mod pool;
pub mod reconciliation;
pub mod repository;
pub mod vfs;

/// Seven-state storage root lifecycle states (`FR-STO-002`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StorageRootStatus {
    /// Active, mounted, and fully accessible for reads and authorized writes.
    Active,
    /// Currently undergoing metadata indexing, checksum generation, or active sync.
    Syncing,
    /// Experiencing filesystem warnings, slow I/O, or high error rates.
    Degraded,
    /// Background hosting suspended (e.g. mobile app backgrounded, battery saving).
    Suspended,
    /// Storage drive unmounted, unplugged (removable USB), or network share unreachable.
    Offline,
    /// Physical hardware write-protection detected (SD card lock switch, WORM optical disc).
    ReadOnlyLocked,
    /// Storage root enrollment revoked by administrator.
    Revoked,
}

// Re-export primary types for clean downstream consumption
pub use backend::{
    LocalFsBackend, OpenDalBackend, OpenDalProviderConfig, StorageBackend, StorageBackendKind,
};
pub use containment::{
    clean_canonicalize, is_forbidden_system_path, is_windows_reserved_device_name,
    paths_match_prefix, probe_hardware_write_protection, resolve_confined_path,
    validate_path_segment_security, validate_storage_root_path, StorageSandbox,
};
pub use db::{SqliteDb, WalCheckpointMode, WalCheckpointResult};
pub use local_provider::{guess_mime_type, LocalFileSystemVfs};
pub use manager::{
    EnrollRootRequest, OsDiskVolumeStats, StorageRootProbeResult, StorageRootView,
    StorageStudioManager, StorageTelemetrySummary, UpdateRootRequest,
};
pub use mesh_metadata::{
    LogicalFileRecord, LogicalLibraryRecord, MeshMetadataRepository, PersistedMetadataEvent,
    PhysicalDeviceRecord, PhysicalReplicaRecord, StorageNodeRecord, StorageSourceRecord,
};
pub use metadata::{
    StorageAccessMode, StorageCapabilities, StorageClass, StorageRootDescriptor, StorageRootId,
    VfsDirEntry, VfsFileType, VfsMetadata, VfsPath,
};
pub use migrations::{
    inspect_migration_preflight, run_migrations, run_preflight_checks, MigrationPreflightReport,
    MIGRATOR,
};
pub use mutation::{
    ActiveUploadSession, FileVersionRecord, MutationEngine, StagingSession, UploadManager,
    VersioningConfig,
};
pub use pool::{DbConfig, DualPool, PoolStats};
pub use reconciliation::{
    BatchReconcileSummary, HlcTimestamp, MetadataEventOp, MetadataEventPayload, MetadataReconciler,
    ReconcileOutcome, SignedMetadataEvent,
};
pub use repository::{
    decode_f32_blob, encode_f32_blob, AiFaceDetectionInput, AiIndexStats, AiPhotoTagInput,
    AiSemanticHit, AuditLogRecord, AuditLogRepository, CatalogStateRepository, CollectionWithItems,
    CollectionsPlaylistsRepository, FederationRepository, FileBlobRecord, FileCatalogRepository,
    FileRecord, HydratedFaceCluster, IdentityRepository, LocalAiRepository, MediaFtsDocument,
    MediaFtsHit, MediaSearchFilter, MediaSearchRepository, PersistedAccountRecord,
    PersistedAuditChainRecord, PersistedCatalogEntity, PersistedCollection,
    PersistedCollectionItem, PersistedDeviceRecord, PersistedFavoriteRecord,
    PersistedFederatedNode, PersistedMediaTag, PersistedPhotoAlbum, PersistedPhotoAlbumItem,
    PersistedPlaylist, PersistedPlaylistItem, PersistedProfileRecord, PersistedRevocationRecord,
    PersistedRootAclRecord, PersistedScannedMtime, PersistedSessionRecord, PersistedShareLink,
    PersistedTrustedHub, PersistedWatchHistoryRecord, PhotoAlbumWithItems, PhotoAlbumsRepository,
    PlaylistWithItems, RootAclRepository, SearchIndexRepository, SearchResultRecord,
    ShareLinksRepository, StorageRootRecord, StorageRootRepository, WalCheckpointManager,
};
pub use vfs::{MemoryVfs, VirtualFileSystem};
