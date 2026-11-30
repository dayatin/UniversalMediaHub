//! Repository Query Layer, Domain Models, and WAL Maintenance for Universal Media Hub.
//!
//! Provides type-safe persistence operations for storage roots, virtual filesystem files,
//! content-addressed deduplication blobs, full-text FTS5 search indices, and cryptographic
//! BLAKE3 audit logs.
//!
//! Conforms to `ADR-002`, `ADR-012`, `FR-HOST-002`, `FR-HOST-003`, `FR-STR-001`,
//! `FR-FIL-001..004`, `FR-IAM-010`, `NFR-PERF-001`, and `NFR-REL-001`.

pub mod audit_repo;
pub mod checkpoint;
pub mod file_catalog_repo;
pub mod models;
pub mod search_repo;
pub mod storage_root_repo;

pub use audit_repo::AuditLogRepository;
pub use checkpoint::WalCheckpointManager;
pub use file_catalog_repo::FileCatalogRepository;
pub use models::{
    AuditLogRecord, FileBlobRecord, FileRecord, SearchResultRecord, StorageRootRecord,
};
pub use search_repo::SearchIndexRepository;
pub use storage_root_repo::StorageRootRepository;
