//! Integration test suite for the atomic file mutation, staging swap, and versioning engine.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-FIL-004`, `FR-FIL-008`, `FR-STO-001`, `AMB-03`).
//!
//! Validates:
//! 1. Chunked upload staging lifecycle and size queries (`.umh-staging`).
//! 2. Pre-commit BLAKE3 cryptographic checksum verification and mismatch rejection.
//! 3. Atomic staging commit creating new files and nested directories.
//! 4. Revision versioning archival (`.umh-versions`), metadata tracking, and listing.
//! 5. Bounded version pruning respecting `max_versions_per_file`.
//! 6. Historical version restoration with automatic pre-restore archival.
//! 7. Stale upload staging garbage collection.
//! 8. Read-only write-lock enforcement blocking mutation initialization.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;
use umh_core::error::UMHError;
use umh_storage::{
    MutationEngine, StorageAccessMode, StorageClass, StorageSandbox, VersioningConfig, VfsPath,
};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(100);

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

fn create_test_mutation_engine(
    id: &str,
    temp_dir: &Path,
    access_mode: StorageAccessMode,
    versioning: VersioningConfig,
) -> MutationEngine {
    let sandbox = StorageSandbox::from_path(
        id,
        &format!("Test Root {id}"),
        temp_dir,
        StorageClass::FastNvme,
        access_mode,
    )
    .expect("Sandbox creation succeeds");

    MutationEngine::new(sandbox, versioning)
}

// ============================================================================
// 1. Staging Session Lifecycle & Chunked Writes
// ============================================================================

#[test]
fn test_staging_lifecycle_and_chunked_writes() {
    let temp_dir = unique_temp_dir("umh_mut_staging");
    let engine = create_test_mutation_engine(
        "root_staging",
        &temp_dir,
        StorageAccessMode::ReadWrite,
        VersioningConfig::disabled(),
    );

    let target_path = VfsPath::new("/uploads/video.mp4").unwrap();
    let session = engine
        .init_staging_session("upload_123", &target_path, None)
        .expect("Session initialization succeeds");

    assert_eq!(session.upload_id(), "upload_123");
    assert_eq!(session.target_vfs_path(), &target_path);

    // 1. Write chunk 1: offset 0, 10 bytes
    let written1 = session.write_chunk(0, b"0123456789").unwrap();
    assert_eq!(written1, 10);
    assert_eq!(session.current_size().unwrap(), 10);

    // 2. Write chunk 2: offset 10, 10 bytes
    let written2 = session.write_chunk(10, b"ABCDEFGHIJ").unwrap();
    assert_eq!(written2, 10);
    assert_eq!(session.current_size().unwrap(), 20);

    // 3. Compute BLAKE3
    let computed_hash = session.compute_blake3().unwrap();
    let expected_hash = blake3::hash(b"0123456789ABCDEFGHIJ");
    assert_eq!(computed_hash, *expected_hash.as_bytes());

    // 4. Discard session removes .part file
    let part_path = session.staging_host_path().to_path_buf();
    assert!(part_path.exists());
    session.discard().unwrap();
    assert!(!part_path.exists());

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// ============================================================================
// 2. Pre-Commit Checksum Verification & Mismatch Rejection
// ============================================================================

#[test]
fn test_staging_checksum_verification_and_mismatch_rejection() {
    let temp_dir = unique_temp_dir("umh_mut_checksum");
    let engine = create_test_mutation_engine(
        "root_chk",
        &temp_dir,
        StorageAccessMode::ReadWrite,
        VersioningConfig::disabled(),
    );

    let target_path = VfsPath::new("/data.bin").unwrap();
    let expected_data = b"Exact valid payload content";
    let expected_hash = *blake3::hash(expected_data).as_bytes();

    // Case A: Correct payload commits cleanly
    let session_good = engine
        .init_staging_session("upload_good", &target_path, Some(expected_hash))
        .unwrap();
    session_good.write_chunk(0, expected_data).unwrap();
    let commit_res = engine.commit_staging_session(session_good);
    assert!(commit_res.is_ok());

    // Case B: Tampered/mismatched payload rejected and automatically discarded
    let session_bad = engine
        .init_staging_session("upload_bad", &target_path, Some(expected_hash))
        .unwrap();
    session_bad
        .write_chunk(0, b"Corrupted tampered bytes")
        .unwrap();
    let staging_part_file = session_bad.staging_host_path().to_path_buf();

    let err = engine.commit_staging_session(session_bad).unwrap_err();
    assert!(matches!(err, UMHError::ChunkChecksumMismatch { .. }));
    // Verify bad staging file was discarded
    assert!(!staging_part_file.exists());

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// ============================================================================
// 3. Atomic Staging Commit & New File Creation
// ============================================================================

#[test]
fn test_atomic_commit_new_file() {
    let temp_dir = unique_temp_dir("umh_mut_commit");
    let engine = create_test_mutation_engine(
        "root_commit",
        &temp_dir,
        StorageAccessMode::ReadWrite,
        VersioningConfig::disabled(),
    );

    let target_path = VfsPath::new("/media/documents/report.pdf").unwrap();
    let session = engine
        .init_staging_session("upload_pdf", &target_path, None)
        .unwrap();

    let pdf_content = b"%PDF-1.4 sample document bytes";
    session.write_chunk(0, pdf_content).unwrap();

    let meta = engine.commit_staging_session(session).unwrap();
    assert_eq!(meta.size_bytes, pdf_content.len() as u64);
    assert_eq!(meta.mime_type.as_deref(), Some("application/pdf"));

    // Verify target file exists on host
    let host_file = engine.sandbox().resolve_vfs_path(&target_path).unwrap();
    assert!(host_file.exists());
    let read_back = std::fs::read(host_file).unwrap();
    assert_eq!(read_back, pdf_content);

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// ============================================================================
// 4. Versioning Archival, Listing & Bounded Retention (`AMB-03`)
// ============================================================================

#[test]
fn test_versioning_retention_and_pruning() {
    let temp_dir = unique_temp_dir("umh_mut_versions");
    let max_versions = 3;
    let engine = create_test_mutation_engine(
        "root_versions",
        &temp_dir,
        StorageAccessMode::ReadWrite,
        VersioningConfig::enabled(max_versions, Some(30)),
    );

    let target_path = VfsPath::new("/notes/changelog.txt").unwrap();

    // 1. Initial creation (Version 1)
    let session_v1 = engine
        .init_staging_session("v1", &target_path, None)
        .unwrap();
    session_v1.write_chunk(0, b"Version 1 Content").unwrap();
    engine.commit_staging_session(session_v1).unwrap();

    // Initially zero historical versions in archive
    assert_eq!(engine.list_versions(&target_path).unwrap().len(), 0);

    // 2. Overwrite with Version 2
    let session_v2 = engine
        .init_staging_session("v2", &target_path, None)
        .unwrap();
    session_v2.write_chunk(0, b"Version 2 Content").unwrap();
    engine.commit_staging_session(session_v2).unwrap();

    // Now 1 version (Version 1) is archived
    let versions_after_v2 = engine.list_versions(&target_path).unwrap();
    assert_eq!(versions_after_v2.len(), 1);
    assert_eq!(
        versions_after_v2[0].size_bytes,
        b"Version 1 Content".len() as u64
    );

    // 3. Overwrite with Version 3, 4, 5
    for (v_id, content) in [
        ("v3", b"Version 3 Content"),
        ("v4", b"Version 4 Content"),
        ("v5", b"Version 5 Content"),
    ] {
        std::thread::sleep(std::time::Duration::from_millis(15));
        let session = engine
            .init_staging_session(v_id, &target_path, None)
            .unwrap();
        session.write_chunk(0, content).unwrap();
        engine.commit_staging_session(session).unwrap();
    }

    // With max_versions = 3, only 3 historical revisions are retained
    let versions = engine.list_versions(&target_path).unwrap();
    assert_eq!(
        versions.len(),
        max_versions,
        "Expected retention bounded to max_versions: {max_versions}"
    );

    // Check sorted descending: newest first
    assert!(versions[0].version_timestamp_ms >= versions[1].version_timestamp_ms);
    assert!(versions[1].version_timestamp_ms >= versions[2].version_timestamp_ms);

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// ============================================================================
// 5. Version Restoration
// ============================================================================

#[test]
fn test_version_restoration() {
    let temp_dir = unique_temp_dir("umh_mut_restore");
    let engine = create_test_mutation_engine(
        "root_restore",
        &temp_dir,
        StorageAccessMode::ReadWrite,
        VersioningConfig::enabled(5, Some(30)),
    );

    let target_path = VfsPath::new("/code/main.rs").unwrap();

    // 1. Commit Version 1
    let session_v1 = engine
        .init_staging_session("upload_v1", &target_path, None)
        .unwrap();
    session_v1.write_chunk(0, b"fn v1() {}").unwrap();
    engine.commit_staging_session(session_v1).unwrap();

    std::thread::sleep(std::time::Duration::from_millis(20));

    // 2. Commit Version 2
    let session_v2 = engine
        .init_staging_session("upload_v2", &target_path, None)
        .unwrap();
    session_v2.write_chunk(0, b"fn v2() {}").unwrap();
    engine.commit_staging_session(session_v2).unwrap();

    // 3. Retrieve Version 1 timestamp
    let history = engine.list_versions(&target_path).unwrap();
    assert_eq!(history.len(), 1);
    let v1_timestamp = history[0].version_timestamp_ms;

    // 4. Restore Version 1
    engine.restore_version(&target_path, v1_timestamp).unwrap();

    // 5. Verify target file contains Version 1 content
    let host_file = engine.sandbox().resolve_vfs_path(&target_path).unwrap();
    let content = std::fs::read(host_file).unwrap();
    assert_eq!(content, b"fn v1() {}");

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// ============================================================================
// 6. Staging Garbage Collection
// ============================================================================

#[test]
fn test_clean_expired_staging_files() {
    let temp_dir = unique_temp_dir("umh_mut_gc");
    let engine = create_test_mutation_engine(
        "root_gc",
        &temp_dir,
        StorageAccessMode::ReadWrite,
        VersioningConfig::disabled(),
    );

    let target_path = VfsPath::new("/abandoned.bin").unwrap();

    // Initialize 2 staging sessions
    let s1 = engine
        .init_staging_session("stale_01", &target_path, None)
        .unwrap();
    s1.write_chunk(0, b"abandoned data 1").unwrap();

    let s2 = engine
        .init_staging_session("stale_02", &target_path, None)
        .unwrap();
    s2.write_chunk(0, b"abandoned data 2").unwrap();

    assert!(s1.staging_host_path().exists());
    assert!(s2.staging_host_path().exists());

    // Run garbage collection with 0 second threshold: both are cleaned
    let cleaned = engine.clean_expired_staging(0).unwrap();
    assert_eq!(cleaned, 2);

    assert!(!s1.staging_host_path().exists());
    assert!(!s2.staging_host_path().exists());

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// ============================================================================
// 7. Read-Only Protection
// ============================================================================

#[test]
fn test_mutation_read_only_protection() {
    let temp_dir = unique_temp_dir("umh_mut_ro");
    let engine = create_test_mutation_engine(
        "root_ro",
        &temp_dir,
        StorageAccessMode::ReadOnly,
        VersioningConfig::disabled(),
    );

    let target_path = VfsPath::new("/forbidden.txt").unwrap();

    // Mutation initialization must fail immediately
    let res = engine.init_staging_session("unauthorized_upload", &target_path, None);
    assert!(matches!(res, Err(UMHError::HardwareReadOnlyViolation)));

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}
