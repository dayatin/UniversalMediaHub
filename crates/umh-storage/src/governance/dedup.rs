//! Content-addressable deduplication and 2-phase sparse sampling engine (`FR-FIL-001`, `FR-FIL-004`, `NFR-RES-001`).

use std::{
    collections::HashMap,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};

use serde::{Deserialize, Serialize};
use tracing::info;
use umh_core::error::UMHError;

/// 64 KB sparse sample segment size.
pub const SAMPLE_SEGMENT_SIZE: usize = 64 * 1024;
/// Total sparse sample size across head, mid, and tail (192 KB).
pub const TOTAL_SPARSE_SAMPLE_SIZE: usize = SAMPLE_SEGMENT_SIZE * 3;

/// Action applied to resolve a detected duplicate file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DedupAction {
    /// Consolidated into a filesystem hardlink sharing the exact physical disk blocks.
    HardlinkConsolidated {
        /// Target primary path.
        primary_path: String,
    },
    /// Logically linked in catalog as a CAS reference (cross-volume or hardlink unsupported).
    VirtualCasReferenced {
        /// Primary blob ID.
        blob_id: String,
    },
    /// No deduplication performed; unique content.
    Unique,
}

/// Metadata entry representing a content-addressable blob in storage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentBlobRecord {
    /// Unique BLAKE3 hash acting as the content address.
    pub blob_id: String,
    /// Size of the payload in bytes.
    pub size_bytes: u64,
    /// Canonical primary file path storing this blob.
    pub primary_host_path: String,
    /// Number of file instances referencing this identical content.
    pub reference_count: u32,
    /// Unix timestamp when this blob was first indexed.
    pub first_seen_at: u64,
}

/// Deduplication candidate discovered during scanning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateCandidate {
    /// Relative path of duplicate file.
    pub relative_path: String,
    /// Absolute host path.
    pub host_path: String,
    /// File size in bytes.
    pub size_bytes: u64,
    /// 192 KB sparse sample hash.
    pub sparse_sample_hash: String,
    /// Full BLAKE3 content hash.
    pub full_blake3_hash: String,
    /// Primary file that already contains this identical content.
    pub matching_primary_path: String,
}

/// Overall deduplication statistics across scanned roots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DedupStatistics {
    /// Total files analyzed.
    pub total_scanned_files: usize,
    /// Unique content blobs identified.
    pub unique_blobs: usize,
    /// Total duplicate files detected.
    pub duplicate_files_count: usize,
    /// Total duplicate clusters (groups with >= 2 identical files).
    pub duplicate_clusters_count: usize,
    /// Total bytes occupied by scanned files.
    pub total_scanned_bytes: u64,
    /// Total physical bytes saved by deduplication.
    pub bytes_saved: u64,
    /// Deduplication space-efficiency ratio (e.g. 1.25x).
    pub dedup_ratio: f64,
}

/// Configuration for the deduplication engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DedupConfig {
    /// Minimum file size eligible for deduplication (default: 64 KB).
    pub min_file_size_bytes: u64,
    /// Attempt physical hardlink consolidation on same filesystem.
    pub enable_hardlink_consolidation: bool,
}

impl Default for DedupConfig {
    fn default() -> Self {
        Self {
            min_file_size_bytes: 64 * 1024,
            enable_hardlink_consolidation: true,
        }
    }
}

/// 2-Phase Content-Addressable Deduplication Engine.
pub struct DeduplicationEngine {
    config: DedupConfig,
    /// Sparse sample index: sparse_hash -> (full_path, size)
    sparse_index: Arc<RwLock<HashMap<String, (PathBuf, u64)>>>,
    /// Full BLAKE3 CAS blob registry: full_hash -> ContentBlobRecord
    blob_registry: Arc<RwLock<HashMap<String, ContentBlobRecord>>>,
}

impl DeduplicationEngine {
    /// Constructs a new deduplication engine.
    #[must_use]
    pub fn new(config: DedupConfig) -> Self {
        Self {
            config,
            sparse_index: Arc::new(RwLock::new(HashMap::new())),
            blob_registry: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Computes the fast 192 KB sparse sample hash of a file.
    ///
    /// Reads:
    /// - Head: First 64 KB (offset 0)
    /// - Mid: Middle 64 KB (offset `size / 2 - 32 KB`)
    /// - Tail: Last 64 KB (offset `size - 64 KB`)
    ///
    /// For files $\le 192\text{ KB}$, reads the entire file directly.
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` on read failure.
    pub fn compute_sparse_sample_hash(file_path: &Path) -> Result<(String, u64), UMHError> {
        let mut file = File::open(file_path).map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed to open file for sparse sampling {}: {e}",
                file_path.display()
            ))
        })?;

        let metadata = file.metadata().map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed to query metadata for {}: {e}",
                file_path.display()
            ))
        })?;
        let size = metadata.len();

        let mut hasher = blake3::Hasher::new();

        if size <= TOTAL_SPARSE_SAMPLE_SIZE as u64 {
            let mut buf = Vec::with_capacity(size as usize);
            file.read_to_end(&mut buf).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed reading full sample {}: {e}",
                    file_path.display()
                ))
            })?;
            hasher.update(&buf);
        } else {
            // Head segment: 64 KB
            let mut head_buf = vec![0u8; SAMPLE_SEGMENT_SIZE];
            file.read_exact(&mut head_buf).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed reading head segment {}: {e}",
                    file_path.display()
                ))
            })?;
            hasher.update(&head_buf);

            // Mid segment: 64 KB
            let mid_offset = (size / 2).saturating_sub((SAMPLE_SEGMENT_SIZE / 2) as u64);
            file.seek(SeekFrom::Start(mid_offset)).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed seeking to mid segment {}: {e}",
                    file_path.display()
                ))
            })?;
            let mut mid_buf = vec![0u8; SAMPLE_SEGMENT_SIZE];
            file.read_exact(&mut mid_buf).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed reading mid segment {}: {e}",
                    file_path.display()
                ))
            })?;
            hasher.update(&mid_buf);

            // Tail segment: 64 KB
            let tail_offset = size.saturating_sub(SAMPLE_SEGMENT_SIZE as u64);
            file.seek(SeekFrom::Start(tail_offset)).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed seeking to tail segment {}: {e}",
                    file_path.display()
                ))
            })?;
            let mut tail_buf = vec![0u8; SAMPLE_SEGMENT_SIZE];
            file.read_exact(&mut tail_buf).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed reading tail segment {}: {e}",
                    file_path.display()
                ))
            })?;
            hasher.update(&tail_buf);
        }

        let sparse_hash = hex::encode(hasher.finalize().as_bytes());
        Ok((sparse_hash, size))
    }

    /// Computes full streaming BLAKE3 hash for confirmation.
    pub fn compute_full_blake3_hash(file_path: &Path) -> Result<String, UMHError> {
        let mut file = File::open(file_path).map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed to open file for full hash {}: {e}",
                file_path.display()
            ))
        })?;

        let mut hasher = blake3::Hasher::new();
        let mut buffer = [0u8; 64 * 1024];

        loop {
            let n = file.read(&mut buffer).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed reading file for full hash {}: {e}",
                    file_path.display()
                ))
            })?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
        }

        Ok(hex::encode(hasher.finalize().as_bytes()))
    }

    /// Ingests a file path into the 2-phase deduplication engine.
    ///
    /// Returns `DedupAction` describing whether file is unique or duplicate.
    pub fn process_file(&self, file_path: &Path, now_sec: u64) -> Result<DedupAction, UMHError> {
        let (sparse_hash, size) = Self::compute_sparse_sample_hash(file_path)?;

        if size < self.config.min_file_size_bytes {
            return Ok(DedupAction::Unique);
        }

        // Phase 1: Check sparse sample index
        let candidate_match = {
            let sparse = self
                .sparse_index
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            sparse.get(&sparse_hash).cloned()
        };

        if let Some((existing_path, existing_size)) = candidate_match {
            if existing_size == size && existing_path != file_path {
                // Phase 2: Sparse sample matched! Compute full BLAKE3 on both to verify identity
                let full_hash_new = Self::compute_full_blake3_hash(file_path)?;
                let full_hash_existing = Self::compute_full_blake3_hash(&existing_path)?;

                if full_hash_new == full_hash_existing {
                    info!(
                        duplicate = %file_path.display(),
                        primary = %existing_path.display(),
                        size_bytes = size,
                        "IDENTICAL DUPLICATE CONTENT CONFIRMED"
                    );

                    // Update CAS blob registry reference count
                    {
                        let mut registry = self
                            .blob_registry
                            .write()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        if let Some(record) = registry.get_mut(&full_hash_new) {
                            record.reference_count += 1;
                        } else {
                            registry.insert(
                                full_hash_new.clone(),
                                ContentBlobRecord {
                                    blob_id: full_hash_new.clone(),
                                    size_bytes: size,
                                    primary_host_path: existing_path.to_string_lossy().to_string(),
                                    reference_count: 2,
                                    first_seen_at: now_sec,
                                },
                            );
                        }
                    }

                    // Attempt physical hardlink consolidation if enabled
                    if self.config.enable_hardlink_consolidation {
                        if let Ok(()) = self.consolidate_hardlink(&existing_path, file_path) {
                            return Ok(DedupAction::HardlinkConsolidated {
                                primary_path: existing_path.to_string_lossy().to_string(),
                            });
                        }
                    }

                    return Ok(DedupAction::VirtualCasReferenced {
                        blob_id: full_hash_new,
                    });
                }
            }
        }

        // Unique file: register in sparse index and blob registry
        {
            let mut sparse = self
                .sparse_index
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            sparse.insert(sparse_hash, (file_path.to_path_buf(), size));
        }

        let full_hash = Self::compute_full_blake3_hash(file_path)?;
        {
            let mut registry = self
                .blob_registry
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            registry
                .entry(full_hash.clone())
                .or_insert_with(|| ContentBlobRecord {
                    blob_id: full_hash,
                    size_bytes: size,
                    primary_host_path: file_path.to_string_lossy().to_string(),
                    reference_count: 1,
                    first_seen_at: now_sec,
                });
        }

        Ok(DedupAction::Unique)
    }

    /// Consolidates duplicate file into hardlink pointing to primary file.
    fn consolidate_hardlink(&self, primary: &Path, duplicate: &Path) -> Result<(), UMHError> {
        let temp_dup = duplicate.with_extension("umh_dedup_tmp");
        fs::rename(duplicate, &temp_dup).map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed to rename duplicate for hardlink consolidation: {e}"
            ))
        })?;

        if let Err(e) = fs::hard_link(primary, duplicate) {
            // Rollback rename on failure
            let _ = fs::rename(&temp_dup, duplicate);
            return Err(UMHError::StorageIo(format!(
                "Failed to create hardlink: {e}"
            )));
        }

        // Remove temporary duplicate
        let _ = fs::remove_file(temp_dup);
        Ok(())
    }

    /// Computes overall deduplication statistics across the registry.
    #[must_use]
    pub fn get_statistics(&self) -> DedupStatistics {
        let registry = self
            .blob_registry
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut total_scanned_files = 0;
        let mut duplicate_files_count = 0;
        let mut duplicate_clusters_count = 0;
        let mut total_scanned_bytes = 0u64;
        let mut bytes_saved = 0u64;

        for record in registry.values() {
            total_scanned_files += record.reference_count as usize;
            total_scanned_bytes += record.size_bytes * (record.reference_count as u64);

            if record.reference_count > 1 {
                let dup_instances = (record.reference_count - 1) as u64;
                duplicate_files_count += dup_instances as usize;
                duplicate_clusters_count += 1;
                bytes_saved += record.size_bytes * dup_instances;
            }
        }

        let unique_blobs = registry.len();
        let physical_bytes = total_scanned_bytes.saturating_sub(bytes_saved);
        let dedup_ratio = if physical_bytes > 0 {
            total_scanned_bytes as f64 / physical_bytes as f64
        } else {
            1.0
        };

        DedupStatistics {
            total_scanned_files,
            unique_blobs,
            duplicate_files_count,
            duplicate_clusters_count,
            total_scanned_bytes,
            bytes_saved,
            dedup_ratio,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_sparse_sampling_and_deduplication_flow() {
        let temp_dir = std::env::temp_dir().join(format!("umh_test_dedup_{}", std::process::id()));
        let _ = fs::create_dir_all(&temp_dir);

        // Create 256 KB primary file
        let primary_path = temp_dir.join("primary_movie.mkv");
        let mut payload = vec![0x33u8; 256 * 1024];
        payload[0..10].copy_from_slice(b"MKV_HEADER");
        payload[128 * 1024..128 * 1024 + 10].copy_from_slice(b"MKV_MIDDLE");
        payload[256 * 1024 - 10..].copy_from_slice(b"MKV_FOOTER");

        let mut f1 = File::create(&primary_path).unwrap();
        f1.write_all(&payload).unwrap();
        drop(f1);

        // Create identical copy
        let duplicate_path = temp_dir.join("duplicate_movie_copy.mkv");
        let mut f2 = File::create(&duplicate_path).unwrap();
        f2.write_all(&payload).unwrap();
        drop(f2);

        let engine = DeduplicationEngine::new(DedupConfig {
            min_file_size_bytes: 64 * 1024,
            enable_hardlink_consolidation: true,
        });

        // 1. Ingest primary file -> Unique
        let action1 = engine.process_file(&primary_path, 1000).unwrap();
        assert_eq!(action1, DedupAction::Unique);

        // 2. Ingest duplicate file -> HardlinkConsolidated (or VirtualCasReferenced)
        let action2 = engine.process_file(&duplicate_path, 1010).unwrap();
        assert!(matches!(
            action2,
            DedupAction::HardlinkConsolidated { .. } | DedupAction::VirtualCasReferenced { .. }
        ));

        // 3. Verify statistics
        let stats = engine.get_statistics();
        assert_eq!(stats.total_scanned_files, 2);
        assert_eq!(stats.unique_blobs, 1);
        assert_eq!(stats.duplicate_files_count, 1);
        assert_eq!(stats.duplicate_clusters_count, 1);
        assert_eq!(stats.bytes_saved, 256 * 1024);
        assert!(stats.dedup_ratio > 1.0);

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
