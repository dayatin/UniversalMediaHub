//! Repository Query Layer, Domain Models, and WAL Maintenance for Universal Media Hub.
//!
//! Provides type-safe persistence operations for storage roots, virtual filesystem files,
//! content-addressed deduplication blobs, full-text FTS5 search indices, and cryptographic
//! BLAKE3 audit logs.
//!
//! Conforms to `ADR-002`, `ADR-012`, `FR-HOST-002`, `FR-HOST-003`, `FR-STR-001`,
//! `FR-FIL-001..004`, `FR-IAM-010`, `NFR-PERF-001`, and `NFR-REL-001`.

pub mod acl_repo;
pub mod ai_repo;
pub mod audit_repo;
pub mod catalog_history_repo;
pub mod checkpoint;
pub mod collections_repo;
pub mod federation_repo;
pub mod file_catalog_repo;
pub mod identity_repo;
pub mod models;
pub mod photo_albums_repo;
pub mod search_repo;
pub mod shares_repo;
pub mod storage_root_repo;

pub use acl_repo::{PersistedRootAclRecord, RootAclRepository};
pub use ai_repo::{
    decode_f32_blob, encode_f32_blob, AiFaceDetectionInput, AiIndexStats, AiPhotoTagInput,
    AiSemanticHit, HydratedFaceCluster, LocalAiRepository,
};
pub use audit_repo::AuditLogRepository;
pub use catalog_history_repo::{
    CatalogStateRepository, PersistedAuditChainRecord, PersistedCatalogEntity,
    PersistedFavoriteRecord, PersistedScannedMtime, PersistedWatchHistoryRecord,
};
pub use checkpoint::WalCheckpointManager;
pub use collections_repo::{
    CollectionWithItems, CollectionsPlaylistsRepository, PersistedCollection,
    PersistedCollectionItem, PersistedPlaylist, PersistedPlaylistItem, PlaylistWithItems,
};
pub use federation_repo::{FederationRepository, PersistedFederatedNode, PersistedTrustedHub};
pub use file_catalog_repo::FileCatalogRepository;
pub use identity_repo::{
    IdentityRepository, PersistedAccountRecord, PersistedDeviceRecord, PersistedProfileRecord,
    PersistedRevocationRecord, PersistedSessionRecord,
};
pub use models::{
    AuditLogRecord, FileBlobRecord, FileRecord, SearchResultRecord, StorageRootRecord,
};
pub use photo_albums_repo::{
    PersistedPhotoAlbum, PersistedPhotoAlbumItem, PhotoAlbumWithItems, PhotoAlbumsRepository,
};
pub use search_repo::{
    sanitize_fts5_prefix_query, MediaFtsDocument, MediaFtsHit, MediaSearchFilter,
    MediaSearchRepository, PersistedMediaTag, SearchIndexRepository,
};
pub use shares_repo::{PersistedShareLink, ShareLinksRepository};
pub use storage_root_repo::StorageRootRepository;
