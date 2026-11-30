//! Canonical asynchronous Virtual File System (VFS) trait abstraction.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-STO-001`, `FR-STO-002`, `FR-FIL-001`, `FR-FIL-004`, `ADR-002`).
//!
//! Provides the core `VirtualFileSystem` trait implemented by local filesystem providers,
//! network-mounted NAS shares, optical media readers, and remote enrolled storage hosts.
//! Includes a thread-safe `MemoryVfs` reference implementation for unit testing and ephemeral storage.

use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use umh_core::error::UMHError;

use crate::metadata::{
    StorageCapabilities, StorageRootDescriptor, VfsDirEntry, VfsMetadata, VfsPath,
};
use crate::StorageRootStatus;

/// Asynchronous Virtual File System (VFS) trait representing an enrolled storage volume (`ADR-002`).
///
/// Implementations must enforce root containment: operations must never access or leak
/// host filesystem locations outside the storage root's designated boundary (`ADR-003`).
#[async_trait]
pub trait VirtualFileSystem: Send + Sync {
    /// Returns the storage root descriptor associated with this VFS instance.
    fn root_descriptor(&self) -> &StorageRootDescriptor;

    /// Returns the hardware and protocol capability matrix of this storage provider.
    fn capabilities(&self) -> StorageCapabilities;

    /// Queries metadata for a file or directory at the given virtual path.
    ///
    /// # Errors
    /// Returns `UMHError::NotFound` if the path does not exist, or `UMHError::StorageIo` on I/O failure.
    async fn metadata(&self, path: &VfsPath) -> Result<VfsMetadata, UMHError>;

    /// Lists directory entries within the specified directory virtual path.
    ///
    /// # Errors
    /// Returns `UMHError::NotFound` if the directory does not exist, or `UMHError::StorageIo` on I/O failure.
    async fn read_dir(&self, path: &VfsPath) -> Result<Vec<VfsDirEntry>, UMHError>;

    /// Reads a range of bytes from a regular file (`FR-FIL-001`).
    ///
    /// Crucial for streaming video playback seeking and chunked parallel transfers.
    ///
    /// # Errors
    /// Returns `UMHError::NotFound` if the file does not exist, or `UMHError::StorageIo` if offset is invalid.
    async fn read_range(
        &self,
        path: &VfsPath,
        offset: u64,
        length: usize,
    ) -> Result<Vec<u8>, UMHError>;

    /// Computes the cryptographic BLAKE3-256 hash of the entire file (`FR-FIL-004`).
    ///
    /// # Errors
    /// Returns `UMHError::NotFound` if the file does not exist.
    async fn compute_blake3(&self, path: &VfsPath) -> Result<[u8; 32], UMHError>;

    /// Creates a directory at the specified path.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if the root is read-only locked,
    /// or `UMHError::StorageIo` if parent directories are missing and `recursive` is `false`.
    async fn create_dir(&self, path: &VfsPath, recursive: bool) -> Result<(), UMHError>;

    /// Writes a chunk of data to a file at the specified byte offset.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if root is read-only,
    /// or `UMHError::QuotaExceeded` if size exceeds configured root quota.
    async fn write_chunk(
        &self,
        path: &VfsPath,
        offset: u64,
        data: &[u8],
    ) -> Result<usize, UMHError>;

    /// Atomically renames or moves a file or directory within this storage root.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if root is read-only,
    /// or `UMHError::NotFound` if `from` does not exist.
    async fn rename(&self, from: &VfsPath, to: &VfsPath) -> Result<(), UMHError>;

    /// Copies a file from `from` to `to` within this storage root.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if root is read-only,
    /// or `UMHError::NotFound` if `from` does not exist.
    async fn copy(&self, from: &VfsPath, to: &VfsPath) -> Result<(), UMHError>;

    /// Truncates a file to the specified size in bytes.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if root is read-only,
    /// or `UMHError::NotFound` if the file does not exist.
    async fn truncate(&self, path: &VfsPath, size: u64) -> Result<(), UMHError>;

    /// Deletes a regular file.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if root is read-only,
    /// or `UMHError::NotFound` if the file does not exist.
    async fn delete_file(&self, path: &VfsPath) -> Result<(), UMHError>;

    /// Deletes a directory.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if root is read-only,
    /// `UMHError::NotFound` if directory does not exist, or `UMHError::StorageIo` if non-empty and `recursive` is false.
    async fn delete_dir(&self, path: &VfsPath, recursive: bool) -> Result<(), UMHError>;

    /// Executes an active health probe on the storage medium and updates the lifecycle status.
    ///
    /// # Errors
    /// Returns `UMHError::StorageRootUnavailable` if the medium is disconnected or offline.
    async fn check_health(&mut self) -> Result<StorageRootStatus, UMHError>;
}

/// Node held in memory within `MemoryVfs`.
#[derive(Debug, Clone)]
enum MemoryNode {
    File {
        data: Vec<u8>,
        metadata: VfsMetadata,
    },
    Directory {
        metadata: VfsMetadata,
    },
}

/// Thread-safe in-memory Virtual File System reference implementation.
///
/// Used for automated unit tests, fast integration tests, and ephemeral staging memory roots.
#[derive(Debug, Clone)]
pub struct MemoryVfs {
    descriptor: StorageRootDescriptor,
    capabilities: StorageCapabilities,
    nodes: Arc<RwLock<HashMap<String, MemoryNode>>>,
}

impl MemoryVfs {
    /// Creates a new `MemoryVfs` instance with the given root descriptor and capabilities.
    #[must_use]
    pub fn new(descriptor: StorageRootDescriptor, capabilities: StorageCapabilities) -> Self {
        let mut initial_nodes = HashMap::new();
        // Insert root directory entry
        initial_nodes.insert(
            "/".to_string(),
            MemoryNode::Directory {
                metadata: VfsMetadata::directory(Some(descriptor.created_at_epoch_secs * 1000)),
            },
        );

        Self {
            descriptor,
            capabilities,
            nodes: Arc::new(RwLock::new(initial_nodes)),
        }
    }

    /// Helper to enforce write/mutation permissions before modifying state.
    fn check_write_permission(&self) -> Result<(), UMHError> {
        if !self.descriptor.is_writable() {
            return Err(UMHError::HardwareReadOnlyViolation);
        }
        Ok(())
    }
}

#[async_trait]
impl VirtualFileSystem for MemoryVfs {
    fn root_descriptor(&self) -> &StorageRootDescriptor {
        &self.descriptor
    }

    fn capabilities(&self) -> StorageCapabilities {
        self.capabilities
    }

    async fn metadata(&self, path: &VfsPath) -> Result<VfsMetadata, UMHError> {
        let guard = self.nodes.read().await;
        let node = guard
            .get(path.as_str())
            .ok_or_else(|| UMHError::NotFound(format!("Path not found: {}", path.as_str())))?;

        match node {
            MemoryNode::File { metadata, .. } | MemoryNode::Directory { metadata } => {
                Ok(metadata.clone())
            }
        }
    }

    async fn read_dir(&self, path: &VfsPath) -> Result<Vec<VfsDirEntry>, UMHError> {
        let guard = self.nodes.read().await;
        // Verify path exists and is a directory
        match guard.get(path.as_str()) {
            Some(MemoryNode::Directory { .. }) => {}
            Some(MemoryNode::File { .. }) => {
                return Err(UMHError::StorageIo(format!(
                    "Path is not a directory: {}",
                    path.as_str()
                )));
            }
            None => {
                return Err(UMHError::NotFound(format!(
                    "Directory not found: {}",
                    path.as_str()
                )));
            }
        }

        let prefix = if path.is_root() {
            "/".to_string()
        } else {
            format!("{}/", path.as_str())
        };

        let mut entries = Vec::new();

        for (node_path, node) in guard.iter() {
            if node_path == path.as_str() {
                continue;
            }
            if let Some(remainder) = node_path.strip_prefix(&prefix) {
                // Immediate children only (no slashes in remainder)
                if !remainder.contains('/') {
                    let child_vfs_path = VfsPath::new(node_path)?;
                    let (name, metadata) = match node {
                        MemoryNode::File { metadata, .. } => {
                            (remainder.to_string(), metadata.clone())
                        }
                        MemoryNode::Directory { metadata } => {
                            (remainder.to_string(), metadata.clone())
                        }
                    };
                    entries.push(VfsDirEntry {
                        name,
                        path: child_vfs_path,
                        metadata,
                    });
                }
            }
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
        let guard = self.nodes.read().await;
        let node = guard
            .get(path.as_str())
            .ok_or_else(|| UMHError::NotFound(format!("File not found: {}", path.as_str())))?;

        match node {
            MemoryNode::File { data, .. } => {
                let file_len = data.len() as u64;
                if offset >= file_len {
                    return Ok(Vec::new());
                }
                let start = offset as usize;
                let end = (offset as usize + length).min(data.len());
                Ok(data[start..end].to_vec())
            }
            MemoryNode::Directory { .. } => Err(UMHError::StorageIo(format!(
                "Cannot read bytes from directory: {}",
                path.as_str()
            ))),
        }
    }

    async fn compute_blake3(&self, path: &VfsPath) -> Result<[u8; 32], UMHError> {
        let guard = self.nodes.read().await;
        let node = guard
            .get(path.as_str())
            .ok_or_else(|| UMHError::NotFound(format!("File not found: {}", path.as_str())))?;

        match node {
            MemoryNode::File { data, .. } => Ok(blake3::hash(data).into()),
            MemoryNode::Directory { .. } => Err(UMHError::StorageIo(format!(
                "Cannot compute BLAKE3 hash of directory: {}",
                path.as_str()
            ))),
        }
    }

    async fn create_dir(&self, path: &VfsPath, recursive: bool) -> Result<(), UMHError> {
        self.check_write_permission()?;

        let mut guard = self.nodes.write().await;
        if guard.contains_key(path.as_str()) {
            return Ok(());
        }

        if let Some(parent) = path.parent() {
            if !parent.is_root() && !guard.contains_key(parent.as_str()) {
                if recursive {
                    // Recursive parent creation
                    let mut current = VfsPath::ROOT;
                    for segment in path.as_str().split('/').filter(|s| !s.is_empty()) {
                        current = current.join(segment)?;
                        if !guard.contains_key(current.as_str()) {
                            guard.insert(
                                current.as_str().to_string(),
                                MemoryNode::Directory {
                                    metadata: VfsMetadata::directory(None),
                                },
                            );
                        }
                    }
                    return Ok(());
                }
                return Err(UMHError::NotFound(format!(
                    "Parent directory not found: {}",
                    parent.as_str()
                )));
            }
        }

        guard.insert(
            path.as_str().to_string(),
            MemoryNode::Directory {
                metadata: VfsMetadata::directory(None),
            },
        );
        Ok(())
    }

    async fn write_chunk(
        &self,
        path: &VfsPath,
        offset: u64,
        data: &[u8],
    ) -> Result<usize, UMHError> {
        self.check_write_permission()?;

        let mut guard = self.nodes.write().await;

        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            if !guard.contains_key(parent.as_str()) {
                return Err(UMHError::NotFound(format!(
                    "Parent directory does not exist: {}",
                    parent.as_str()
                )));
            }
        }

        let entry = guard
            .entry(path.as_str().to_string())
            .or_insert_with(|| MemoryNode::File {
                data: Vec::new(),
                metadata: VfsMetadata::file(0, None, false),
            });

        match entry {
            MemoryNode::File {
                data: file_data,
                metadata,
            } => {
                let required_size = (offset as usize) + data.len();

                // Quota check
                if let Some(quota) = self.descriptor.quota_bytes {
                    if required_size as u64 > quota {
                        return Err(UMHError::QuotaExceeded {
                            current_bytes: file_data.len() as u64,
                            max_bytes: quota,
                        });
                    }
                }

                if file_data.len() < (offset as usize) {
                    file_data.resize(offset as usize, 0);
                }

                if file_data.len() < required_size {
                    file_data.resize(required_size, 0);
                }

                file_data[offset as usize..required_size].copy_from_slice(data);
                metadata.size_bytes = file_data.len() as u64;

                // Update computed hash and size
                let digest = blake3::hash(file_data);
                metadata.blake3_hash = Some(digest.to_hex().to_string());

                Ok(data.len())
            }
            MemoryNode::Directory { .. } => Err(UMHError::StorageIo(format!(
                "Cannot write chunk to directory: {}",
                path.as_str()
            ))),
        }
    }

    async fn rename(&self, from: &VfsPath, to: &VfsPath) -> Result<(), UMHError> {
        self.check_write_permission()?;

        let mut guard = self.nodes.write().await;
        let node = guard
            .remove(from.as_str())
            .ok_or_else(|| UMHError::NotFound(format!("Path not found: {}", from.as_str())))?;

        // If from was a directory, move all nested descendants
        let prefix = format!("{}/", from.as_str());
        let mut nested_to_move = Vec::new();

        for k in guard.keys() {
            if k.starts_with(&prefix) {
                nested_to_move.push(k.clone());
            }
        }

        for k in nested_to_move {
            if let Some(child_node) = guard.remove(&k) {
                let suffix = k.strip_prefix(&prefix).unwrap_or("");
                let new_child_path = format!("{}/{}", to.as_str(), suffix);
                guard.insert(new_child_path, child_node);
            }
        }

        guard.insert(to.as_str().to_string(), node);
        Ok(())
    }

    async fn copy(&self, from: &VfsPath, to: &VfsPath) -> Result<(), UMHError> {
        self.check_write_permission()?;

        let mut guard = self.nodes.write().await;
        let node = guard
            .get(from.as_str())
            .ok_or_else(|| UMHError::NotFound(format!("Source path not found: {}", from.as_str())))?
            .clone();

        guard.insert(to.as_str().to_string(), node);
        Ok(())
    }

    async fn truncate(&self, path: &VfsPath, size: u64) -> Result<(), UMHError> {
        self.check_write_permission()?;

        let mut guard = self.nodes.write().await;
        let node = guard
            .get_mut(path.as_str())
            .ok_or_else(|| UMHError::NotFound(format!("File not found: {}", path.as_str())))?;

        match node {
            MemoryNode::File { data, metadata } => {
                data.resize(size as usize, 0);
                metadata.size_bytes = size;
                let digest = blake3::hash(data);
                metadata.blake3_hash = Some(digest.to_hex().to_string());
                Ok(())
            }
            MemoryNode::Directory { .. } => Err(UMHError::StorageIo(format!(
                "Cannot truncate directory: {}",
                path.as_str()
            ))),
        }
    }

    async fn delete_file(&self, path: &VfsPath) -> Result<(), UMHError> {
        self.check_write_permission()?;

        let mut guard = self.nodes.write().await;
        match guard.get(path.as_str()) {
            Some(MemoryNode::File { .. }) => {
                guard.remove(path.as_str());
                Ok(())
            }
            Some(MemoryNode::Directory { .. }) => Err(UMHError::StorageIo(format!(
                "Path is a directory, not a file: {}",
                path.as_str()
            ))),
            None => Err(UMHError::NotFound(format!(
                "File not found: {}",
                path.as_str()
            ))),
        }
    }

    async fn delete_dir(&self, path: &VfsPath, recursive: bool) -> Result<(), UMHError> {
        self.check_write_permission()?;
        if path.is_root() {
            return Err(UMHError::PermissionDenied {
                reason: "Cannot delete storage root directory".into(),
            });
        }

        let mut guard = self.nodes.write().await;
        match guard.get(path.as_str()) {
            Some(MemoryNode::Directory { .. }) => {}
            Some(MemoryNode::File { .. }) => {
                return Err(UMHError::StorageIo(format!(
                    "Path is a file, not a directory: {}",
                    path.as_str()
                )));
            }
            None => {
                return Err(UMHError::NotFound(format!(
                    "Directory not found: {}",
                    path.as_str()
                )));
            }
        }

        let prefix = format!("{}/", path.as_str());
        let children_count = guard.keys().filter(|k| k.starts_with(&prefix)).count();

        if children_count > 0 && !recursive {
            return Err(UMHError::StorageIo(format!(
                "Directory not empty (contains {} items): {}",
                children_count,
                path.as_str()
            )));
        }

        // Remove all nested descendants if recursive
        let to_remove: Vec<String> = guard
            .keys()
            .filter(|k| *k == path.as_str() || k.starts_with(&prefix))
            .cloned()
            .collect();

        for k in to_remove {
            guard.remove(&k);
        }

        Ok(())
    }

    async fn check_health(&mut self) -> Result<StorageRootStatus, UMHError> {
        // In-memory root is always healthy and active unless explicitly revoked
        if self.descriptor.status == StorageRootStatus::Revoked {
            return Ok(StorageRootStatus::Revoked);
        }
        self.descriptor.status = StorageRootStatus::Active;
        Ok(StorageRootStatus::Active)
    }
}
