//! Cold-storage archiving, compressed bundle export, and container restoration (`FR-STR-001`, `FR-FIL-001`).

use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};

use serde::{Deserialize, Serialize};
use tracing::info;
use umh_core::error::UMHError;

/// 8-byte magic header identifying Universal Media Hub archive containers.
pub const ARCHIVE_MAGIC: &[u8; 8] = b"UMHARCH1";

/// Manifest entry describing an individual file contained within the archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveFileEntry {
    /// Relative path within original root.
    pub relative_path: String,
    /// Size in bytes.
    pub size_bytes: u64,
    /// BLAKE3 checksum of content in hexadecimal.
    pub content_hash_blake3: String,
    /// Byte offset within archive payload section.
    pub payload_offset: u64,
}

/// Metadata header and cryptographic manifest embedded in `.umh-archive` containers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveManifest {
    /// Unique archive identifier.
    pub archive_id: String,
    /// Container format version (currently 1).
    pub version: u32,
    /// Label or description.
    pub description: String,
    /// Total files contained.
    pub total_files: usize,
    /// Total uncompressed payload bytes.
    pub total_payload_bytes: u64,
    /// Manifest creation timestamp in Unix seconds.
    pub created_at_sec: u64,
    /// Index of all archived file entries.
    pub entries: Vec<ArchiveFileEntry>,
}

/// Packager and extractor for `.umh-archive` cold storage containers.
pub struct ArchivePackager;

impl ArchivePackager {
    /// Bundles a set of files from a storage root into an archive container.
    ///
    /// Container layout:
    /// - 8 bytes: Magic `b"UMHARCH1"`
    /// - 8 bytes: Manifest JSON length in bytes (u64 little endian)
    /// - N bytes: Manifest JSON string
    /// - M bytes: Sequential file payloads
    /// - 32 bytes: BLAKE3 checksum over all preceding bytes
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` on file creation or write failure.
    pub fn create_archive(
        root_dir: &Path,
        files_to_archive: &[String], // relative paths
        destination_path: &Path,
        description: impl Into<String>,
        now_sec: u64,
    ) -> Result<ArchiveManifest, UMHError> {
        let mut entries = Vec::with_capacity(files_to_archive.len());
        let mut total_payload_bytes = 0u64;
        let mut current_offset = 0u64;

        // Phase 1: Pre-scan files and compute offsets and hashes
        for rel_path in files_to_archive {
            let host_file = root_dir.join(rel_path);
            let metadata = fs::metadata(&host_file).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed to stat file for archive {}: {e}",
                    host_file.display()
                ))
            })?;
            let size = metadata.len();

            let file_bytes = fs::read(&host_file).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed reading file for archive {}: {e}",
                    host_file.display()
                ))
            })?;
            let hash = hex::encode(blake3::hash(&file_bytes).as_bytes());

            entries.push(ArchiveFileEntry {
                relative_path: rel_path.clone(),
                size_bytes: size,
                content_hash_blake3: hash,
                payload_offset: current_offset,
            });

            current_offset += size;
            total_payload_bytes += size;
        }

        let archive_id = hex::encode(
            blake3::hash(format!("{}:{now_sec}", destination_path.display()).as_bytes()).as_bytes(),
        );

        let manifest = ArchiveManifest {
            archive_id,
            version: 1,
            description: description.into(),
            total_files: entries.len(),
            total_payload_bytes,
            created_at_sec: now_sec,
            entries,
        };

        // Phase 2: Serialize container
        let manifest_json = serde_json::to_string(&manifest).map_err(|e| {
            UMHError::StorageIo(format!("Failed to serialize archive manifest: {e}"))
        })?;
        let manifest_bytes = manifest_json.as_bytes();
        let manifest_len = manifest_bytes.len() as u64;

        let mut out_file = File::create(destination_path).map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed creating archive output file {}: {e}",
                destination_path.display()
            ))
        })?;

        let mut container_hasher = blake3::Hasher::new();

        // Write Magic
        out_file
            .write_all(ARCHIVE_MAGIC)
            .map_err(|e| UMHError::StorageIo(e.to_string()))?;
        container_hasher.update(ARCHIVE_MAGIC);

        // Write Manifest Length
        let len_bytes = manifest_len.to_le_bytes();
        out_file
            .write_all(&len_bytes)
            .map_err(|e| UMHError::StorageIo(e.to_string()))?;
        container_hasher.update(&len_bytes);

        // Write Manifest JSON
        out_file
            .write_all(manifest_bytes)
            .map_err(|e| UMHError::StorageIo(e.to_string()))?;
        container_hasher.update(manifest_bytes);

        // Write Sequential Payloads
        for entry in &manifest.entries {
            let host_file = root_dir.join(&entry.relative_path);
            let file_bytes = fs::read(&host_file).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed reading file payload {}: {e}",
                    host_file.display()
                ))
            })?;
            out_file
                .write_all(&file_bytes)
                .map_err(|e| UMHError::StorageIo(e.to_string()))?;
            container_hasher.update(&file_bytes);
        }

        // Write Trailing BLAKE3 Checksum (32 bytes)
        let checksum = container_hasher.finalize();
        out_file
            .write_all(checksum.as_bytes())
            .map_err(|e| UMHError::StorageIo(e.to_string()))?;
        out_file
            .flush()
            .map_err(|e| UMHError::StorageIo(e.to_string()))?;

        info!(
            archive = %destination_path.display(),
            files = manifest.total_files,
            bytes = manifest.total_payload_bytes,
            "COLD STORAGE ARCHIVE CONTAINER CREATED"
        );

        Ok(manifest)
    }

    /// Verifies the cryptographic integrity of an archive container.
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` on format corruption or checksum mismatch.
    pub fn verify_archive(archive_path: &Path) -> Result<ArchiveManifest, UMHError> {
        let mut file = File::open(archive_path).map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed to open archive {}: {e}",
                archive_path.display()
            ))
        })?;

        let total_file_size = file
            .metadata()
            .map_err(|e| UMHError::StorageIo(e.to_string()))?
            .len();
        if total_file_size < 8 + 8 + 32 {
            return Err(UMHError::StorageIo(
                "Archive file is truncated or corrupt".into(),
            ));
        }

        // 1. Verify Magic
        let mut magic = [0u8; 8];
        file.read_exact(&mut magic)
            .map_err(|e| UMHError::StorageIo(e.to_string()))?;
        if &magic != ARCHIVE_MAGIC {
            return Err(UMHError::StorageIo("Invalid archive magic header".into()));
        }

        // 2. Read Manifest Length
        let mut len_bytes = [0u8; 8];
        file.read_exact(&mut len_bytes)
            .map_err(|e| UMHError::StorageIo(e.to_string()))?;
        let manifest_len = u64::from_le_bytes(len_bytes) as usize;

        // 3. Read and parse Manifest
        let mut manifest_bytes = vec![0u8; manifest_len];
        file.read_exact(&mut manifest_bytes)
            .map_err(|e| UMHError::StorageIo(e.to_string()))?;
        let manifest: ArchiveManifest = serde_json::from_slice(&manifest_bytes)
            .map_err(|e| UMHError::StorageIo(format!("Malformed archive manifest: {e}")))?;

        // 4. Verify trailing BLAKE3 checksum
        let payload_start = 8 + 8 + manifest_len as u64;
        let expected_payload_bytes = manifest.total_payload_bytes;
        let expected_total_size = payload_start + expected_payload_bytes + 32;

        if total_file_size != expected_total_size {
            return Err(UMHError::StorageIo(format!(
                "Archive size mismatch: expected {expected_total_size}, actual {total_file_size}"
            )));
        }

        // Stream and verify overall container hash
        file.seek(SeekFrom::Start(0))
            .map_err(|e| UMHError::StorageIo(e.to_string()))?;
        let bytes_to_hash = total_file_size - 32;
        let mut hasher = blake3::Hasher::new();
        let mut buffer = [0u8; 64 * 1024];
        let mut remaining = bytes_to_hash;

        while remaining > 0 {
            let to_read = (buffer.len() as u64).min(remaining) as usize;
            file.read_exact(&mut buffer[..to_read])
                .map_err(|e| UMHError::StorageIo(e.to_string()))?;
            hasher.update(&buffer[..to_read]);
            remaining -= to_read as u64;
        }

        let mut declared_checksum = [0u8; 32];
        file.read_exact(&mut declared_checksum)
            .map_err(|e| UMHError::StorageIo(e.to_string()))?;

        if hasher.finalize().as_bytes() != &declared_checksum {
            return Err(UMHError::StorageIo(
                "Archive container checksum verification failed".into(),
            ));
        }

        Ok(manifest)
    }

    /// Extracts all files from an archive container to a target restoration root directory.
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` on extraction failure or file checksum mismatch.
    pub fn extract_archive(
        archive_path: &Path,
        target_restore_dir: &Path,
    ) -> Result<usize, UMHError> {
        let manifest = Self::verify_archive(archive_path)?;
        let mut file = File::open(archive_path).map_err(|e| UMHError::StorageIo(e.to_string()))?;

        let manifest_json_len = serde_json::to_string(&manifest)
            .map(|s| s.len() as u64)
            .unwrap_or(0);
        let payload_base = 8 + 8 + manifest_json_len;

        for entry in &manifest.entries {
            // Prevent path traversal
            if entry.relative_path.contains("..")
                || entry.relative_path.starts_with('/')
                || entry.relative_path.starts_with('\\')
            {
                return Err(UMHError::StorageIo(format!(
                    "Path traversal in archive entry: {}",
                    entry.relative_path
                )));
            }

            let dest_file = target_restore_dir.join(&entry.relative_path);
            if let Some(parent) = dest_file.parent() {
                fs::create_dir_all(parent).map_err(|e| UMHError::StorageIo(e.to_string()))?;
            }

            file.seek(SeekFrom::Start(payload_base + entry.payload_offset))
                .map_err(|e| UMHError::StorageIo(e.to_string()))?;
            let mut payload = vec![0u8; entry.size_bytes as usize];
            file.read_exact(&mut payload)
                .map_err(|e| UMHError::StorageIo(e.to_string()))?;

            // Verify individual file checksum
            let hash = hex::encode(blake3::hash(&payload).as_bytes());
            if !hash.eq_ignore_ascii_case(&entry.content_hash_blake3) {
                return Err(UMHError::StorageIo(format!(
                    "File integrity checksum mismatch while extracting {}: expected {}, actual {}",
                    entry.relative_path, entry.content_hash_blake3, hash
                )));
            }

            fs::write(&dest_file, &payload).map_err(|e| UMHError::StorageIo(e.to_string()))?;
        }

        info!(
            archive = %archive_path.display(),
            target = %target_restore_dir.display(),
            files = manifest.total_files,
            "ARCHIVE SUCCESSFULLY RESTORED"
        );

        Ok(manifest.total_files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_archive_creation_verification_and_restoration() {
        let temp_dir =
            std::env::temp_dir().join(format!("umh_test_archive_{}", std::process::id()));
        let source_dir = temp_dir.join("source_root");
        let restore_dir = temp_dir.join("restore_root");
        let archive_path = temp_dir.join("cold_backup_2026.umh-archive");
        let _ = fs::create_dir_all(&source_dir);
        let _ = fs::create_dir_all(&restore_dir);

        // Create sample files
        let f1_data = b"Universal Media Hub Document 1 Data";
        let f2_data = b"Universal Media Hub Image Binary Payload 2 Data";

        fs::write(source_dir.join("notes.txt"), f1_data).unwrap();
        fs::write(source_dir.join("banner.bin"), f2_data).unwrap();

        let files = vec!["notes.txt".to_string(), "banner.bin".to_string()];

        // 1. Create Archive
        let manifest = ArchivePackager::create_archive(
            &source_dir,
            &files,
            &archive_path,
            "Test Cold Archive Bundle",
            1_700_000_000,
        )
        .unwrap();

        assert_eq!(manifest.total_files, 2);
        assert_eq!(
            manifest.total_payload_bytes,
            (f1_data.len() + f2_data.len()) as u64
        );

        // 2. Verify Archive
        let verified_manifest = ArchivePackager::verify_archive(&archive_path).unwrap();
        assert_eq!(verified_manifest.archive_id, manifest.archive_id);

        // 3. Extract Archive
        let extracted_count =
            ArchivePackager::extract_archive(&archive_path, &restore_dir).unwrap();
        assert_eq!(extracted_count, 2);

        // 4. Verify extracted files match original payloads
        assert_eq!(fs::read(restore_dir.join("notes.txt")).unwrap(), f1_data);
        assert_eq!(fs::read(restore_dir.join("banner.bin")).unwrap(), f2_data);

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
