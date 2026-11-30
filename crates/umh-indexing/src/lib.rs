//! `umh-indexing`: File crawler and search indexing for Universal Media Hub.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// File metadata entry in catalog.
#[derive(Debug, Clone)]
pub struct FileRecord {
    /// Unique internal record ID.
    pub id: i64,
    /// Storage root ID.
    pub root_id: String,
    /// Relative path within root.
    pub relative_path: String,
    /// File size in bytes.
    pub size_bytes: u64,
}
