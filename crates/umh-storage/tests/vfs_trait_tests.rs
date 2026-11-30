//! Integration test suite for the canonical Virtual File System (VFS) abstraction.
//!
//! Validates:
//! 1. Storage root descriptor validation and 7-state lifecycle permissions.
//! 2. Canonical virtual path normalization and directory traversal defenses.
//! 3. Asynchronous VFS trait operations (directory listing, chunked writes, range reads, BLAKE3 computation).
//! 4. Atomic file rename, copy, and truncation semantics.
//! 5. Hard quota enforcement and read-only write protection.

use umh_core::error::UMHError;
use umh_storage::{
    MemoryVfs, StorageAccessMode, StorageCapabilities, StorageClass, StorageRootDescriptor,
    StorageRootId, StorageRootStatus, VfsFileType, VfsPath, VirtualFileSystem,
};

fn create_test_root_descriptor(
    id: &str,
    access_mode: StorageAccessMode,
    quota_bytes: Option<u64>,
) -> StorageRootDescriptor {
    StorageRootDescriptor {
        id: StorageRootId::new(id).expect("Valid test ID"),
        name: format!("Test Storage Root {id}"),
        canonical_host_path: format!("/mnt/storage/{id}"),
        storage_class: StorageClass::FastNvme,
        access_mode,
        status: StorageRootStatus::Active,
        quota_bytes,
        used_bytes: 0,
        available_bytes: 1_000_000_000,
        created_at_epoch_secs: 1_700_000_000,
        last_health_check_epoch_secs: 1_700_000_000,
    }
}

// ============================================================================
// 1. Root Descriptors & Lifecycle Permission Tests
// ============================================================================

#[test]
fn test_storage_root_descriptor_lifecycle_permissions() {
    let mut desc = create_test_root_descriptor("root_main", StorageAccessMode::ReadWrite, None);

    // Active + ReadWrite: readable and writable
    assert!(desc.is_readable());
    assert!(desc.is_writable());

    // Syncing: readable, not writable
    desc.status = StorageRootStatus::Syncing;
    assert!(desc.is_readable());
    assert!(!desc.is_writable());

    // ReadOnlyLocked: readable, not writable
    desc.status = StorageRootStatus::ReadOnlyLocked;
    assert!(desc.is_readable());
    assert!(!desc.is_writable());

    // Offline / Degraded / Suspended / Revoked: not writable
    desc.status = StorageRootStatus::Offline;
    assert!(!desc.is_readable());
    assert!(!desc.is_writable());

    desc.status = StorageRootStatus::Suspended;
    assert!(!desc.is_readable());
    assert!(!desc.is_writable());

    desc.status = StorageRootStatus::Revoked;
    assert!(!desc.is_readable());
    assert!(!desc.is_writable());

    // Configured ReadOnly access mode: never writable even if status is Active
    desc.status = StorageRootStatus::Active;
    desc.access_mode = StorageAccessMode::ReadOnly;
    assert!(desc.is_readable());
    assert!(!desc.is_writable());
}

// ============================================================================
// 2. Virtual Path Normalization & Traversal Defense Tests
// ============================================================================

#[test]
fn test_vfs_path_invariants_and_containment() {
    // 1. Normalization
    let p = VfsPath::new("///media//movies///action/matrix.mkv").unwrap();
    assert_eq!(p.as_str(), "/media/movies/action/matrix.mkv");
    assert_eq!(p.file_name(), Some("matrix.mkv"));

    // 2. Parent navigation
    let p_parent = p.parent().unwrap();
    assert_eq!(p_parent.as_str(), "/media/movies/action");
    let p_grand = p_parent.parent().unwrap();
    assert_eq!(p_grand.as_str(), "/media/movies");
    let p_great = p_grand.parent().unwrap();
    assert_eq!(p_great.as_str(), "/media");
    let p_root = p_great.parent().unwrap();
    assert_eq!(p_root.as_str(), "/");
    assert!(p_root.is_root());
    assert_eq!(p_root.parent(), None);
    assert_eq!(p_root.file_name(), None);

    // 3. Traversal attack prevention
    let traversal_vectors = [
        "../etc/passwd",
        "/media/../../etc/shadow",
        "movies/./../../root",
        "..",
        "/..",
        "C:\\Windows\\System32",
        "D:\\Data",
        "media/\0nullbyte",
    ];

    for vec in traversal_vectors {
        let res = VfsPath::new(vec);
        assert!(
            matches!(res, Err(UMHError::PathTraversalAttempt { .. })),
            "Expected traversal rejection for vector: {vec}"
        );
    }
}

// ============================================================================
// 3. Asynchronous VFS Operations (MemoryVfs)
// ============================================================================

#[tokio::test]
async fn test_vfs_directory_creation_and_listing() {
    let desc = create_test_root_descriptor("root_mem_01", StorageAccessMode::ReadWrite, None);
    let vfs = MemoryVfs::new(desc, StorageCapabilities::standard_local());

    // 1. Initially root directory exists and is empty
    let root_path = VfsPath::new("/").unwrap();
    let root_meta = vfs.metadata(&root_path).await.unwrap();
    assert_eq!(root_meta.file_type, VfsFileType::Directory);

    let entries = vfs.read_dir(&root_path).await.unwrap();
    assert!(entries.is_empty());

    // 2. Non-recursive create fails if parent doesn't exist
    let nested_path = VfsPath::new("/media/movies/scifi").unwrap();
    assert!(vfs.create_dir(&nested_path, false).await.is_err());

    // 3. Recursive create succeeds
    vfs.create_dir(&nested_path, true).await.unwrap();
    let meta_scifi = vfs.metadata(&nested_path).await.unwrap();
    assert_eq!(meta_scifi.file_type, VfsFileType::Directory);

    // 4. Create another sibling directory
    let docs_path = VfsPath::new("/documents").unwrap();
    vfs.create_dir(&docs_path, false).await.unwrap();

    // 5. Read root directory returns immediate children only: "documents" and "media"
    let root_children = vfs.read_dir(&root_path).await.unwrap();
    assert_eq!(root_children.len(), 2);
    assert_eq!(root_children[0].name, "documents");
    assert_eq!(root_children[1].name, "media");
}

#[tokio::test]
async fn test_vfs_chunked_writes_range_reads_and_blake3() {
    let desc = create_test_root_descriptor("root_mem_02", StorageAccessMode::ReadWrite, None);
    let vfs = MemoryVfs::new(desc, StorageCapabilities::standard_local());

    let file_path = VfsPath::new("/sample.txt").unwrap();

    // 1. Write first chunk (offset 0, 10 bytes)
    let chunk1 = b"Hello, ";
    let written1 = vfs.write_chunk(&file_path, 0, chunk1).await.unwrap();
    assert_eq!(written1, 7);

    // 2. Write second chunk (offset 7, 7 bytes)
    let chunk2 = b"Universal Media Hub!";
    let written2 = vfs.write_chunk(&file_path, 7, chunk2).await.unwrap();
    assert_eq!(written2, 20);

    // 3. Total size is 27 bytes
    let meta = vfs.metadata(&file_path).await.unwrap();
    assert_eq!(meta.size_bytes, 27);
    assert_eq!(meta.file_type, VfsFileType::File);

    // 4. Streaming range reads
    // Read entire file
    let full = vfs.read_range(&file_path, 0, 100).await.unwrap();
    assert_eq!(full, b"Hello, Universal Media Hub!");

    // Read range [7..16] ("Universal")
    let range = vfs.read_range(&file_path, 7, 9).await.unwrap();
    assert_eq!(range, b"Universal");

    // Read past EOF returns empty vector
    let past_eof = vfs.read_range(&file_path, 100, 10).await.unwrap();
    assert!(past_eof.is_empty());

    // 5. BLAKE3 hash computation
    let expected_hash = blake3::hash(b"Hello, Universal Media Hub!");
    let computed_hash = vfs.compute_blake3(&file_path).await.unwrap();
    assert_eq!(computed_hash, *expected_hash.as_bytes());

    // Cached hash in metadata matches
    let meta_after = vfs.metadata(&file_path).await.unwrap();
    assert_eq!(
        meta_after.blake3_hash.as_deref(),
        Some(expected_hash.to_hex().as_str())
    );
}

#[tokio::test]
async fn test_vfs_atomic_rename_copy_truncate_and_delete() {
    let desc = create_test_root_descriptor("root_mem_03", StorageAccessMode::ReadWrite, None);
    let vfs = MemoryVfs::new(desc, StorageCapabilities::standard_local());

    let original = VfsPath::new("/file_a.bin").unwrap();
    vfs.write_chunk(&original, 0, &[1, 2, 3, 4, 5, 6, 7, 8])
        .await
        .unwrap();

    // 1. Copy
    let copied = VfsPath::new("/file_copy.bin").unwrap();
    vfs.copy(&original, &copied).await.unwrap();
    assert_eq!(
        vfs.read_range(&copied, 0, 8).await.unwrap(),
        vec![1, 2, 3, 4, 5, 6, 7, 8]
    );

    // 2. Truncate
    vfs.truncate(&copied, 4).await.unwrap();
    assert_eq!(vfs.metadata(&copied).await.unwrap().size_bytes, 4);
    assert_eq!(
        vfs.read_range(&copied, 0, 8).await.unwrap(),
        vec![1, 2, 3, 4]
    );

    // 3. Rename
    let renamed = VfsPath::new("/file_renamed.bin").unwrap();
    vfs.rename(&original, &renamed).await.unwrap();
    assert!(vfs.metadata(&original).await.is_err());
    assert!(vfs.metadata(&renamed).await.is_ok());

    // 4. Delete file
    vfs.delete_file(&renamed).await.unwrap();
    assert!(vfs.metadata(&renamed).await.is_err());

    // 5. Delete directory non-empty check
    let dir = VfsPath::new("/folder").unwrap();
    vfs.create_dir(&dir, false).await.unwrap();
    let inside = VfsPath::new("/folder/child.txt").unwrap();
    vfs.write_chunk(&inside, 0, b"data").await.unwrap();

    // Non-recursive delete fails
    assert!(vfs.delete_dir(&dir, false).await.is_err());
    // Recursive delete succeeds
    assert!(vfs.delete_dir(&dir, true).await.is_ok());
    assert!(vfs.metadata(&dir).await.is_err());
}

// ============================================================================
// 4. Quota Enforcement & Read-Only Write Protection Tests
// ============================================================================

#[tokio::test]
async fn test_vfs_quota_enforcement() {
    let quota_limit = 100; // 100 bytes max
    let desc = create_test_root_descriptor(
        "root_quota",
        StorageAccessMode::ReadWrite,
        Some(quota_limit),
    );
    let vfs = MemoryVfs::new(desc, StorageCapabilities::standard_local());

    let file = VfsPath::new("/test_quota.dat").unwrap();

    // Writing 50 bytes succeeds
    let data_50 = vec![0xaa; 50];
    assert!(vfs.write_chunk(&file, 0, &data_50).await.is_ok());

    // Writing beyond quota (offset 50 + 60 bytes = 110 bytes > 100 quota)
    let data_60 = vec![0xbb; 60];
    let err = vfs.write_chunk(&file, 50, &data_60).await.unwrap_err();
    assert!(matches!(err, UMHError::QuotaExceeded { .. }));
}

#[tokio::test]
async fn test_vfs_readonly_write_protection() {
    // Root configured as ReadOnly
    let desc = create_test_root_descriptor("root_ro", StorageAccessMode::ReadOnly, None);
    let vfs = MemoryVfs::new(desc, StorageCapabilities::read_only_hardware());

    let file = VfsPath::new("/readonly.txt").unwrap();

    // All mutations MUST fail with HardwareReadOnlyViolation
    assert!(matches!(
        vfs.write_chunk(&file, 0, b"unauthorized").await,
        Err(UMHError::HardwareReadOnlyViolation)
    ));

    assert!(matches!(
        vfs.create_dir(&VfsPath::new("/newdir").unwrap(), false)
            .await,
        Err(UMHError::HardwareReadOnlyViolation)
    ));

    assert!(matches!(
        vfs.delete_file(&file).await,
        Err(UMHError::HardwareReadOnlyViolation)
    ));

    assert!(matches!(
        vfs.truncate(&file, 0).await,
        Err(UMHError::HardwareReadOnlyViolation)
    ));
}
