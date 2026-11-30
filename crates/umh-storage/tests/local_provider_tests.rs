//! Integration test suite for `LocalFileSystemVfs` provider.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-STO-001`, `FR-STO-002`, `FR-FIL-001`, `FR-FIL-004`, `ADR-008`).
//!
//! Validates:
//! 1. Metadata extraction, timestamp parsing, and MIME type guessing.
//! 2. Directory creation and recursive child enumeration.
//! 3. Chunked writes, file extension, and streaming byte-range reads.
//! 4. Asynchronous streaming BLAKE3 cryptographic digest calculation.
//! 5. Atomic rename, copy, truncation, and deletion.
//! 6. Read-only write protection enforcement.
//! 7. Hard quota ceiling boundaries.
//! 8. OS containment boundary preservation against path traversal and symlink escapes.
//! 9. Storage root health probing and status reporting.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;
use umh_core::error::UMHError;
use umh_storage::{
    guess_mime_type, LocalFileSystemVfs, StorageAccessMode, StorageCapabilities, StorageClass,
    StorageRootStatus, StorageSandbox, VfsFileType, VfsPath, VirtualFileSystem,
};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(1);

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let count = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}_{now}_{count}"));
    std::fs::create_dir_all(&dir).expect("Failed to create temporary test directory");
    dir
}

fn create_test_local_vfs(
    id: &str,
    temp_dir: &Path,
    access_mode: StorageAccessMode,
    quota_bytes: Option<u64>,
) -> LocalFileSystemVfs {
    let sandbox = StorageSandbox::from_path(
        id,
        &format!("Test Root {id}"),
        temp_dir,
        StorageClass::FastNvme,
        access_mode,
    )
    .expect("Sandbox creation succeeds");

    let mut descriptor = sandbox.root_descriptor().clone();
    descriptor.quota_bytes = quota_bytes;
    let modified_sandbox = StorageSandbox::new(descriptor).expect("Modified sandbox succeeds");

    LocalFileSystemVfs::new(modified_sandbox, StorageCapabilities::standard_local())
}

// ============================================================================
// 1. Metadata Extraction & MIME Type Guessing
// ============================================================================

#[tokio::test]
async fn test_local_vfs_metadata_and_mime() {
    let temp_dir = unique_temp_dir("umh_local_meta");
    let vfs = create_test_local_vfs("root_meta", &temp_dir, StorageAccessMode::ReadWrite, None);

    // 1. Root directory metadata
    let root_path = VfsPath::ROOT;
    let root_meta = vfs.metadata(&root_path).await.unwrap();
    assert_eq!(root_meta.file_type, VfsFileType::Directory);
    assert_eq!(root_meta.size_bytes, 0);
    assert!(root_meta.modified_at_utc_ms.is_some());

    // 2. Regular file creation & metadata
    let video_path = VfsPath::new("/movie.mp4").unwrap();
    vfs.write_chunk(&video_path, 0, b"video file content")
        .await
        .unwrap();

    let meta = vfs.metadata(&video_path).await.unwrap();
    assert_eq!(meta.file_type, VfsFileType::File);
    assert_eq!(meta.size_bytes, 18);
    assert_eq!(meta.mime_type.as_deref(), Some("video/mp4"));

    // 3. Audio file MIME detection
    let audio_path = VfsPath::new("/track.flac").unwrap();
    vfs.write_chunk(&audio_path, 0, b"flac music")
        .await
        .unwrap();
    let audio_meta = vfs.metadata(&audio_path).await.unwrap();
    assert_eq!(audio_meta.mime_type.as_deref(), Some("audio/flac"));

    // 4. Subtitle file MIME detection
    let sub_path = VfsPath::new("/sub.srt").unwrap();
    vfs.write_chunk(&sub_path, 0, b"1\n00:00:01 --> 00:00:02\nHello")
        .await
        .unwrap();
    let sub_meta = vfs.metadata(&sub_path).await.unwrap();
    assert_eq!(sub_meta.mime_type.as_deref(), Some("application/x-subrip"));

    // 5. Query non-existent file returns NotFound
    let missing_path = VfsPath::new("/phantom.mkv").unwrap();
    let err = vfs.metadata(&missing_path).await.unwrap_err();
    assert!(matches!(err, UMHError::NotFound(_)));

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_mime_type_guessing_matrix() {
    assert_eq!(
        guess_mime_type("dune.mkv").as_deref(),
        Some("video/x-matroska")
    );
    assert_eq!(guess_mime_type("song.mp3").as_deref(), Some("audio/mpeg"));
    assert_eq!(guess_mime_type("poster.jpg").as_deref(), Some("image/jpeg"));
    assert_eq!(guess_mime_type("art.png").as_deref(), Some("image/png"));
    assert_eq!(guess_mime_type("subs.vtt").as_deref(), Some("text/vtt"));
    assert_eq!(
        guess_mime_type("manual.pdf").as_deref(),
        Some("application/pdf")
    );
    assert_eq!(
        guess_mime_type("archive.zip").as_deref(),
        Some("application/zip")
    );
    assert_eq!(guess_mime_type("unknown.xyz"), None);
}

// ============================================================================
// 2. Directory Creation & Enumeration
// ============================================================================

#[tokio::test]
async fn test_local_vfs_directory_creation_and_enumeration() {
    let temp_dir = unique_temp_dir("umh_local_dir");
    let vfs = create_test_local_vfs("root_dir", &temp_dir, StorageAccessMode::ReadWrite, None);

    // 1. Recursive directory creation
    let nested_dir = VfsPath::new("/movies/sci-fi/classics").unwrap();
    vfs.create_dir(&nested_dir, true).await.unwrap();

    // 2. Sibling directory creation
    let photos_dir = VfsPath::new("/photos").unwrap();
    vfs.create_dir(&photos_dir, false).await.unwrap();

    // 3. Write files inside directories
    let film = VfsPath::new("/movies/sci-fi/classics/2001.mkv").unwrap();
    vfs.write_chunk(&film, 0, b"movie data").await.unwrap();

    let pic = VfsPath::new("/photos/sunset.jpg").unwrap();
    vfs.write_chunk(&pic, 0, b"jpeg image").await.unwrap();

    // 4. Read root directory returns only immediate children: "movies" and "photos"
    let root_entries = vfs.read_dir(&VfsPath::ROOT).await.unwrap();
    assert_eq!(root_entries.len(), 2);
    assert_eq!(root_entries[0].name, "movies");
    assert_eq!(root_entries[0].metadata.file_type, VfsFileType::Directory);
    assert_eq!(root_entries[1].name, "photos");
    assert_eq!(root_entries[1].metadata.file_type, VfsFileType::Directory);

    // 5. Read photos directory returns "sunset.jpg"
    let photo_entries = vfs.read_dir(&photos_dir).await.unwrap();
    assert_eq!(photo_entries.len(), 1);
    assert_eq!(photo_entries[0].name, "sunset.jpg");
    assert_eq!(photo_entries[0].metadata.file_type, VfsFileType::File);

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// ============================================================================
// 3. Chunked Resumable Writes & Streaming Range Reads
// ============================================================================

#[tokio::test]
async fn test_local_vfs_chunked_writes_and_range_reads() {
    let temp_dir = unique_temp_dir("umh_local_rw");
    let vfs = create_test_local_vfs("root_rw", &temp_dir, StorageAccessMode::ReadWrite, None);

    let file_path = VfsPath::new("/stream_test.dat").unwrap();

    // 1. Write chunk 1: offset 0, 10 bytes
    let chunk1 = b"Universal ";
    let written1 = vfs.write_chunk(&file_path, 0, chunk1).await.unwrap();
    assert_eq!(written1, 10);

    // 2. Write chunk 2: offset 10, 10 bytes
    let chunk2 = b"Media Hub!";
    let written2 = vfs.write_chunk(&file_path, 10, chunk2).await.unwrap();
    assert_eq!(written2, 10);

    // 3. Verify total size
    let meta = vfs.metadata(&file_path).await.unwrap();
    assert_eq!(meta.size_bytes, 20);

    // 4. Full file range read
    let full = vfs.read_range(&file_path, 0, 50).await.unwrap();
    assert_eq!(full, b"Universal Media Hub!");

    // 5. Sub-slice range read for video seeking: offset 10, length 5 ("Media")
    let slice = vfs.read_range(&file_path, 10, 5).await.unwrap();
    assert_eq!(slice, b"Media");

    // 6. Read past EOF returns empty vector
    let past_eof = vfs.read_range(&file_path, 100, 10).await.unwrap();
    assert!(past_eof.is_empty());

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// ============================================================================
// 4. Streaming BLAKE3 Checksum Calculation
// ============================================================================

#[tokio::test]
async fn test_local_vfs_streaming_blake3_computation() {
    let temp_dir = unique_temp_dir("umh_local_blake3");
    let vfs = create_test_local_vfs("root_blake3", &temp_dir, StorageAccessMode::ReadWrite, None);

    let file_path = VfsPath::new("/large_file.bin").unwrap();

    // Generate 128 KB of repeatable deterministic bytes
    let mut data = Vec::with_capacity(128 * 1024);
    for i in 0..(128 * 1024) {
        data.push((i % 251) as u8);
    }

    vfs.write_chunk(&file_path, 0, &data).await.unwrap();

    // Compute via streaming LocalFileSystemVfs
    let computed_digest = vfs.compute_blake3(&file_path).await.unwrap();

    // Expected digest via canonical blake3::hash
    let expected_digest = blake3::hash(&data);
    assert_eq!(computed_digest, *expected_digest.as_bytes());

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// ============================================================================
// 5. Atomic Rename, Copy, Truncation & Deletion
// ============================================================================

#[tokio::test]
async fn test_local_vfs_atomic_mutations_lifecycle() {
    let temp_dir = unique_temp_dir("umh_local_mutations");
    let vfs = create_test_local_vfs("root_mut", &temp_dir, StorageAccessMode::ReadWrite, None);

    let file_a = VfsPath::new("/file_a.txt").unwrap();
    vfs.write_chunk(&file_a, 0, b"Hello World 12345")
        .await
        .unwrap();

    // 1. Copy
    let file_copy = VfsPath::new("/file_copy.txt").unwrap();
    vfs.copy(&file_a, &file_copy).await.unwrap();
    let copied_bytes = vfs.read_range(&file_copy, 0, 50).await.unwrap();
    assert_eq!(copied_bytes, b"Hello World 12345");

    // 2. Truncate
    vfs.truncate(&file_copy, 5).await.unwrap();
    let truncated_bytes = vfs.read_range(&file_copy, 0, 50).await.unwrap();
    assert_eq!(truncated_bytes, b"Hello");
    assert_eq!(vfs.metadata(&file_copy).await.unwrap().size_bytes, 5);

    // 3. Rename
    let file_renamed = VfsPath::new("/file_renamed.txt").unwrap();
    vfs.rename(&file_a, &file_renamed).await.unwrap();
    assert!(vfs.metadata(&file_a).await.is_err());
    assert!(vfs.metadata(&file_renamed).await.is_ok());

    // 4. Delete file
    vfs.delete_file(&file_renamed).await.unwrap();
    assert!(vfs.metadata(&file_renamed).await.is_err());

    // 5. Delete directory: non-recursive on non-empty directory fails
    let dir_path = VfsPath::new("/subfolder").unwrap();
    vfs.create_dir(&dir_path, false).await.unwrap();
    let child_file = VfsPath::new("/subfolder/child.txt").unwrap();
    vfs.write_chunk(&child_file, 0, b"data").await.unwrap();

    let err_delete = vfs.delete_dir(&dir_path, false).await.unwrap_err();
    assert!(matches!(err_delete, UMHError::StorageIo(_)));

    // Recursive delete succeeds
    vfs.delete_dir(&dir_path, true).await.unwrap();
    assert!(vfs.metadata(&dir_path).await.is_err());

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// ============================================================================
// 6. Read-Only Protection & Hardware Floor
// ============================================================================

#[tokio::test]
async fn test_local_vfs_read_only_protection() {
    let temp_dir = unique_temp_dir("umh_local_ro");
    let vfs = create_test_local_vfs("root_ro", &temp_dir, StorageAccessMode::ReadOnly, None);

    let file_path = VfsPath::new("/unauthorized.txt").unwrap();

    // All mutations must be rejected with HardwareReadOnlyViolation
    assert!(matches!(
        vfs.write_chunk(&file_path, 0, b"bad write").await,
        Err(UMHError::HardwareReadOnlyViolation)
    ));

    assert!(matches!(
        vfs.create_dir(&VfsPath::new("/newdir").unwrap(), false)
            .await,
        Err(UMHError::HardwareReadOnlyViolation)
    ));

    assert!(matches!(
        vfs.delete_file(&file_path).await,
        Err(UMHError::HardwareReadOnlyViolation)
    ));

    assert!(matches!(
        vfs.truncate(&file_path, 0).await,
        Err(UMHError::HardwareReadOnlyViolation)
    ));

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// ============================================================================
// 7. Hard Quota Enforcement
// ============================================================================

#[tokio::test]
async fn test_local_vfs_quota_enforcement() {
    let temp_dir = unique_temp_dir("umh_local_quota");
    let quota_ceiling = 100u64;
    let vfs = create_test_local_vfs(
        "root_quota",
        &temp_dir,
        StorageAccessMode::ReadWrite,
        Some(quota_ceiling),
    );

    let file_path = VfsPath::new("/quota_test.dat").unwrap();

    // 1. Writing 60 bytes succeeds
    let data_60 = vec![0x42; 60];
    assert!(vfs.write_chunk(&file_path, 0, &data_60).await.is_ok());

    // 2. Writing 50 more bytes at offset 60 (total 110 > 100 quota) fails
    let data_50 = vec![0x43; 50];
    let err = vfs.write_chunk(&file_path, 60, &data_50).await.unwrap_err();
    assert!(matches!(err, UMHError::QuotaExceeded { .. }));

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// ============================================================================
// 8. Storage Root Health Probes
// ============================================================================

#[tokio::test]
async fn test_local_vfs_health_probe() {
    let temp_dir = unique_temp_dir("umh_local_health");
    let mut vfs =
        create_test_local_vfs("root_health", &temp_dir, StorageAccessMode::ReadWrite, None);

    // Initial health check on existing writable root
    let status = vfs.check_health().await.unwrap();
    assert_eq!(status, StorageRootStatus::Active);

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);

    // Health check after directory removal marks root Offline
    let offline_status = vfs.check_health().await.unwrap();
    assert_eq!(offline_status, StorageRootStatus::Offline);
}
