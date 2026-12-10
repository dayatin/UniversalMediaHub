//! Local filesystem Virtual File System (`LocalFileSystemVfs`) provider.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-STO-001`, `FR-STO-002`, `FR-FIL-001`, `FR-FIL-004`, `ADR-008`).
//!
//! Provides the primary production storage provider for local host filesystems,
//! integrating the `StorageSandbox` OS containment boundary, asynchronous streaming reads,
//! chunked resumable writes, atomic file mutations, real-time BLAKE3 calculation,
//! and non-destructive hardware health probes.

use async_trait::async_trait;
use std::io::SeekFrom;
use std::path::Path;
use std::time::SystemTime;
use tokio::fs::{self, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tracing::{debug, warn};
use umh_core::error::UMHError;

use crate::containment::StorageSandbox;
use crate::metadata::{
    StorageCapabilities, StorageRootDescriptor, VfsDirEntry, VfsFileType, VfsMetadata, VfsPath,
};
use crate::vfs::VirtualFileSystem;
use crate::StorageRootStatus;

/// Chunk buffer size used for streaming BLAKE3 hashing (64 KB).
const HASH_BUFFER_SIZE: usize = 64 * 1024;

/// Guesses the MIME type from a file name extension.
#[must_use]
pub fn guess_mime_type(file_name: &str) -> Option<String> {
    let ext = file_name.rsplit('.').next()?.to_lowercase();
    let mime = match ext.as_str() {
        // Video containers & codecs
        "mp4" | "m4v" => "video/mp4",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "avi" => "video/x-msvideo",
        "mov" => "video/quicktime",
        "wmv" => "video/x-ms-wmv",
        "flv" => "video/x-flv",
        "ts" => "video/mp2t",
        "mpg" | "mpeg" => "video/mpeg",

        // Audio formats
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "ogg" | "oga" => "audio/ogg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "opus" => "audio/opus",
        "wma" => "audio/x-ms-wma",

        // Image formats
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "heic" | "heif" => "image/heic",

        // Subtitles & metadata
        "srt" => "application/x-subrip",
        "vtt" => "text/vtt",
        "ass" | "ssa" => "text/x-ssa",
        "sub" => "text/plain",
        "nfo" => "text/plain",

        // Documents, Code & Archives
        "pdf" => "application/pdf",
        "txt" | "log" | "ini" | "conf" | "env" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "json" => "application/json",
        "xml" => "application/xml",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "css" | "scss" => "text/css",
        "js" | "mjs" | "cjs" | "jsx" => "application/javascript",
        "tsx" => "application/typescript",
        "rs" => "text/x-rust",
        "py" => "text/x-python",
        "go" => "text/x-go",
        "svelte" => "text/plain",
        "yaml" | "yml" => "application/yaml",
        "toml" => "application/toml",
        "sql" => "application/sql",
        "sh" | "ps1" | "bat" => "text/plain",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "zip" => "application/zip",
        "tar" => "application/x-tar",
        "gz" => "application/gzip",
        "7z" => "application/x-7z-compressed",

        _ => return None,
    };
    Some(mime.to_string())
}

/// Converts a `SystemTime` to UTC epoch milliseconds.
fn system_time_to_utc_ms(st: SystemTime) -> Option<u64> {
    st.duration_since(SystemTime::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as u64)
}

/// Asynchronous Local Filesystem Virtual File System Provider.
///
/// Wraps a verified `StorageSandbox` enforcing OS containment, path sanitization,
/// and symlink/junction escape prevention.
#[derive(Debug, Clone)]
pub struct LocalFileSystemVfs {
    sandbox: StorageSandbox,
    capabilities: StorageCapabilities,
}

impl LocalFileSystemVfs {
    /// Creates a new `LocalFileSystemVfs` instance wrapping an existing `StorageSandbox`.
    #[must_use]
    pub fn new(sandbox: StorageSandbox, capabilities: StorageCapabilities) -> Self {
        Self {
            sandbox,
            capabilities,
        }
    }

    /// Convenience constructor creating a `LocalFileSystemVfs` from an enrolled `StorageRootDescriptor`.
    ///
    /// # Errors
    /// Returns `UMHError` if path validation or host containment fails.
    pub fn from_descriptor(
        descriptor: StorageRootDescriptor,
        capabilities: StorageCapabilities,
    ) -> Result<Self, UMHError> {
        let sandbox = StorageSandbox::new(descriptor)?;
        Ok(Self {
            sandbox,
            capabilities,
        })
    }

    /// Returns the verified canonical host filesystem path.
    #[must_use]
    pub fn canonical_host_path(&self) -> &Path {
        self.sandbox.canonical_root()
    }

    /// Helper to convert `std::io::Error` into `UMHError`.
    fn map_io_error(err: std::io::Error, path: &VfsPath, context: &str) -> UMHError {
        match err.kind() {
            std::io::ErrorKind::NotFound => UMHError::NotFound(path.as_str().to_string()),
            std::io::ErrorKind::PermissionDenied => UMHError::PermissionDenied {
                reason: format!("{context} on {}: Permission denied", path.as_str()),
            },
            _ => UMHError::StorageIo(format!("{context} on {}: {err}", path.as_str())),
        }
    }
}

#[async_trait]
impl VirtualFileSystem for LocalFileSystemVfs {
    fn root_descriptor(&self) -> &StorageRootDescriptor {
        self.sandbox.root_descriptor()
    }

    fn capabilities(&self) -> StorageCapabilities {
        self.capabilities
    }

    async fn metadata(&self, path: &VfsPath) -> Result<VfsMetadata, UMHError> {
        self.sandbox.assert_readable()?;
        let host_path = self.sandbox.resolve_vfs_path(path)?;

        let meta = fs::symlink_metadata(&host_path)
            .await
            .map_err(|err| Self::map_io_error(err, path, "Querying metadata"))?;

        let file_type = if meta.is_dir() {
            VfsFileType::Directory
        } else if meta.is_symlink() {
            VfsFileType::Symlink
        } else {
            VfsFileType::File
        };

        let size_bytes = if meta.is_dir() { 0 } else { meta.len() };
        let modified_at_utc_ms = meta.modified().ok().and_then(system_time_to_utc_ms);
        let created_at_utc_ms = meta.created().ok().and_then(system_time_to_utc_ms);
        let accessed_at_utc_ms = meta.accessed().ok().and_then(system_time_to_utc_ms);
        let is_readonly = meta.permissions().readonly();
        let mime_type = path.file_name().and_then(guess_mime_type);

        Ok(VfsMetadata {
            file_type,
            size_bytes,
            created_at_utc_ms,
            modified_at_utc_ms,
            accessed_at_utc_ms,
            is_readonly,
            mime_type,
            blake3_hash: None,
        })
    }

    async fn read_dir(&self, path: &VfsPath) -> Result<Vec<VfsDirEntry>, UMHError> {
        self.sandbox.assert_readable()?;
        let host_path = self.sandbox.resolve_vfs_path(path)?;

        if !host_path.is_dir() {
            return Err(UMHError::StorageIo(format!(
                "Path is not a directory: {}",
                path.as_str()
            )));
        }

        let mut read_dir = fs::read_dir(&host_path)
            .await
            .map_err(|err| Self::map_io_error(err, path, "Reading directory"))?;

        let mut entries = Vec::new();

        while let Some(entry) = read_dir
            .next_entry()
            .await
            .map_err(|err| Self::map_io_error(err, path, "Reading directory entry"))?
        {
            let name_os = entry.file_name();
            let name = name_os.to_string_lossy().to_string();

            // Skip internal probe, staging, versioning, or scratch files
            if name.starts_with(".umh_") || name == ".umh-staging" || name == ".umh-versions" {
                continue;
            }

            let child_vfs_path = match path.join(&name) {
                Ok(p) => p,
                Err(_) => {
                    // Skip entries with invalid traversal or special characters
                    warn!(name = %name, "Skipping directory entry with unsafe filename");
                    continue;
                }
            };

            let meta = match entry.metadata().await {
                Ok(m) => m,
                Err(err) => {
                    warn!(name = %name, error = %err, "Failed to read entry metadata; skipping");
                    continue;
                }
            };

            let file_type = if meta.is_dir() {
                VfsFileType::Directory
            } else if meta.is_symlink() {
                VfsFileType::Symlink
            } else {
                VfsFileType::File
            };

            let size_bytes = if meta.is_dir() { 0 } else { meta.len() };
            let modified_at_utc_ms = meta.modified().ok().and_then(system_time_to_utc_ms);
            let created_at_utc_ms = meta.created().ok().and_then(system_time_to_utc_ms);
            let accessed_at_utc_ms = meta.accessed().ok().and_then(system_time_to_utc_ms);
            let is_readonly = meta.permissions().readonly();
            let mime_type = guess_mime_type(&name);

            entries.push(VfsDirEntry {
                name,
                path: child_vfs_path,
                metadata: VfsMetadata {
                    file_type,
                    size_bytes,
                    created_at_utc_ms,
                    modified_at_utc_ms,
                    accessed_at_utc_ms,
                    is_readonly,
                    mime_type,
                    blake3_hash: None,
                },
            });
        }

        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    }

    async fn read_range(
        &self,
        path: &VfsPath,
        offset: u64,
        length: usize,
    ) -> Result<Vec<u8>, UMHError> {
        self.sandbox.assert_readable()?;
        let host_path = self.sandbox.resolve_vfs_path(path)?;

        let mut file = fs::File::open(&host_path)
            .await
            .map_err(|err| Self::map_io_error(err, path, "Opening file for range read"))?;

        let file_len = file
            .metadata()
            .await
            .map_err(|err| Self::map_io_error(err, path, "Querying file size"))?
            .len();

        if offset >= file_len {
            return Ok(Vec::new());
        }

        file.seek(SeekFrom::Start(offset))
            .await
            .map_err(|err| Self::map_io_error(err, path, "Seeking byte offset"))?;

        let bytes_to_read = length.min((file_len - offset) as usize);
        let mut buffer = vec![0u8; bytes_to_read];

        file.read_exact(&mut buffer)
            .await
            .map_err(|err| Self::map_io_error(err, path, "Reading byte range"))?;

        Ok(buffer)
    }

    async fn compute_blake3(&self, path: &VfsPath) -> Result<[u8; 32], UMHError> {
        self.sandbox.assert_readable()?;
        let host_path = self.sandbox.resolve_vfs_path(path)?;

        let mut file = fs::File::open(&host_path)
            .await
            .map_err(|err| Self::map_io_error(err, path, "Opening file for BLAKE3 hash"))?;

        let mut hasher = blake3::Hasher::new();
        let mut buffer = vec![0u8; HASH_BUFFER_SIZE];

        loop {
            let bytes_read = file
                .read(&mut buffer)
                .await
                .map_err(|err| Self::map_io_error(err, path, "Streaming file for BLAKE3 hash"))?;

            if bytes_read == 0 {
                break;
            }
            hasher.update(&buffer[..bytes_read]);
        }

        let digest = hasher.finalize();
        Ok(digest.into())
    }

    async fn create_dir(&self, path: &VfsPath, recursive: bool) -> Result<(), UMHError> {
        self.sandbox.assert_writable()?;
        let host_path = self.sandbox.resolve_vfs_path(path)?;

        if recursive {
            fs::create_dir_all(&host_path)
                .await
                .map_err(|err| Self::map_io_error(err, path, "Creating directory recursively"))?;
        } else {
            fs::create_dir(&host_path)
                .await
                .map_err(|err| Self::map_io_error(err, path, "Creating directory"))?;
        }

        Ok(())
    }

    async fn write_chunk(
        &self,
        path: &VfsPath,
        offset: u64,
        data: &[u8],
    ) -> Result<usize, UMHError> {
        self.sandbox.assert_writable()?;
        let host_path = self.sandbox.resolve_vfs_path(path)?;

        // Enforce quota limits
        let required_size = offset + (data.len() as u64);
        if let Some(quota) = self.sandbox.root_descriptor().quota_bytes {
            if required_size > quota {
                return Err(UMHError::QuotaExceeded {
                    current_bytes: offset,
                    max_bytes: quota,
                });
            }
        }

        // Ensure parent directory exists
        if let Some(parent) = host_path.parent() {
            if !parent.exists() {
                fs::create_dir_all(parent).await.map_err(|err| {
                    UMHError::StorageIo(format!(
                        "Failed to create parent directories for {}: {err}",
                        path.as_str()
                    ))
                })?;
            }
        }

        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&host_path)
            .await
            .map_err(|err| Self::map_io_error(err, path, "Opening file for chunked write"))?;

        file.seek(SeekFrom::Start(offset))
            .await
            .map_err(|err| Self::map_io_error(err, path, "Seeking chunk offset"))?;

        file.write_all(data)
            .await
            .map_err(|err| Self::map_io_error(err, path, "Writing chunk bytes"))?;

        file.flush()
            .await
            .map_err(|err| Self::map_io_error(err, path, "Flushing chunk bytes"))?;

        Ok(data.len())
    }

    async fn rename(&self, from: &VfsPath, to: &VfsPath) -> Result<(), UMHError> {
        self.sandbox.assert_writable()?;
        let host_from = self.sandbox.resolve_vfs_path(from)?;
        let host_to = self.sandbox.resolve_vfs_path(to)?;

        fs::rename(&host_from, &host_to).await.map_err(|err| {
            UMHError::StorageIo(format!(
                "Failed to rename {} to {}: {err}",
                from.as_str(),
                to.as_str()
            ))
        })?;

        Ok(())
    }

    async fn copy(&self, from: &VfsPath, to: &VfsPath) -> Result<(), UMHError> {
        self.sandbox.assert_writable()?;
        let host_from = self.sandbox.resolve_vfs_path(from)?;
        let host_to = self.sandbox.resolve_vfs_path(to)?;

        fs::copy(&host_from, &host_to).await.map_err(|err| {
            UMHError::StorageIo(format!(
                "Failed to copy {} to {}: {err}",
                from.as_str(),
                to.as_str()
            ))
        })?;

        Ok(())
    }

    async fn truncate(&self, path: &VfsPath, size: u64) -> Result<(), UMHError> {
        self.sandbox.assert_writable()?;
        let host_path = self.sandbox.resolve_vfs_path(path)?;

        let file = OpenOptions::new()
            .write(true)
            .open(&host_path)
            .await
            .map_err(|err| Self::map_io_error(err, path, "Opening file for truncation"))?;

        file.set_len(size)
            .await
            .map_err(|err| Self::map_io_error(err, path, "Truncating file"))?;

        Ok(())
    }

    async fn delete_file(&self, path: &VfsPath) -> Result<(), UMHError> {
        self.sandbox.assert_writable()?;
        let host_path = self.sandbox.resolve_vfs_path(path)?;

        let meta = fs::symlink_metadata(&host_path)
            .await
            .map_err(|err| Self::map_io_error(err, path, "Checking file before deletion"))?;

        if meta.is_dir() {
            return Err(UMHError::StorageIo(format!(
                "Path is a directory, not a regular file: {}",
                path.as_str()
            )));
        }

        fs::remove_file(&host_path)
            .await
            .map_err(|err| Self::map_io_error(err, path, "Deleting file"))?;

        Ok(())
    }

    async fn delete_dir(&self, path: &VfsPath, recursive: bool) -> Result<(), UMHError> {
        self.sandbox.assert_writable()?;
        if path.is_root() {
            return Err(UMHError::PermissionDenied {
                reason: "Cannot delete the storage root directory itself".into(),
            });
        }

        let host_path = self.sandbox.resolve_vfs_path(path)?;

        if recursive {
            fs::remove_dir_all(&host_path)
                .await
                .map_err(|err| Self::map_io_error(err, path, "Deleting directory recursively"))?;
        } else {
            fs::remove_dir(&host_path)
                .await
                .map_err(|err| Self::map_io_error(err, path, "Deleting empty directory"))?;
        }

        Ok(())
    }

    async fn check_health(&mut self) -> Result<StorageRootStatus, UMHError> {
        let canonical_root = self.sandbox.canonical_root();
        if !canonical_root.exists() {
            debug!(
                root = %canonical_root.display(),
                "Storage root path no longer exists; marking status Offline"
            );
            self.sandbox.root_descriptor_mut().status = StorageRootStatus::Offline;
            return Ok(StorageRootStatus::Offline);
        }

        // Active hardware write-protection probe
        let new_status = self.sandbox.probe_write_protection()?;
        Ok(new_status)
    }
}
