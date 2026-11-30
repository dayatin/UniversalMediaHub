//! Comprehensive Integration Tests for Repository Query Layer, Transactions & WAL Checkpointing.
//!
//! Validates `Subphase 1.4.3`:
//! - `StorageRootRepository` CRUD and 7-state lifecycle transitions.
//! - `FileCatalogRepository` content deduplication lookups and file cataloging.
//! - Atomic transactions (`begin_write`, `commit`, `rollback`).
//! - `SearchIndexRepository` BM25 ranked full-text and trigram substring search.
//! - `AuditLogRepository` hash-chain appending and continuous integrity verification.
//! - `WalCheckpointManager` maintenance and proactive page threshold checks.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use umh_storage::repository::{
    AuditLogRecord, AuditLogRepository, FileBlobRecord, FileCatalogRepository, FileRecord,
    SearchIndexRepository, StorageRootRecord, StorageRootRepository, WalCheckpointManager,
};
use umh_storage::{SqliteDb, StorageRootStatus};

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(200);

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let count = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}_{now}_{count}"));
    std::fs::create_dir_all(&dir).expect("Failed to create temporary test directory");
    dir
}

#[tokio::test]
async fn test_storage_root_repository_crud() {
    let temp_dir = unique_temp_dir("umh_repo_root");
    let db_path = temp_dir.join("test_roots.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
    let repo = StorageRootRepository::new(db.clone());

    let root_rec = StorageRootRecord {
        root_id: "root_alpha".to_string(),
        name: "Alpha NVMe Storage".to_string(),
        path: "/mnt/nvme_alpha".to_string(),
        storage_class: "FastNvme".to_string(),
        access_mode: "ReadWrite".to_string(),
        status: "Active".to_string(),
        total_bytes: Some(2_000_000_000_000),
        used_bytes: Some(500_000_000_000),
        created_at: "2026-11-29T12:00:00Z".to_string(),
        updated_at: "2026-11-29T12:00:00Z".to_string(),
    };

    // 1. Create root
    repo.create(&root_rec).await.expect("create should succeed");

    // 2. Query by ID
    let fetched = repo
        .get_by_id("root_alpha")
        .await
        .unwrap()
        .expect("root must exist");
    assert_eq!(fetched.name, "Alpha NVMe Storage");
    assert_eq!(fetched.parsed_status(), Some(StorageRootStatus::Active));

    // 3. Query by path
    let by_path = repo
        .get_by_path("/mnt/nvme_alpha")
        .await
        .unwrap()
        .expect("root must exist by path");
    assert_eq!(by_path.root_id, "root_alpha");

    // 4. Update status to Degraded
    let updated = repo
        .update_status(
            "root_alpha",
            StorageRootStatus::Degraded,
            "2026-11-29T12:30:00Z",
        )
        .await
        .unwrap();
    assert!(updated);

    let fetched_degraded = repo.get_by_id("root_alpha").await.unwrap().unwrap();
    assert_eq!(
        fetched_degraded.parsed_status(),
        Some(StorageRootStatus::Degraded)
    );

    // 5. Update usage
    let usage_updated = repo
        .update_usage(
            "root_alpha",
            Some(2_000_000_000_000),
            Some(600_000_000_000),
            "2026-11-29T12:45:00Z",
        )
        .await
        .unwrap();
    assert!(usage_updated);

    let fetched_usage = repo.get_by_id("root_alpha").await.unwrap().unwrap();
    assert_eq!(fetched_usage.used_bytes, Some(600_000_000_000));

    // 6. List all
    let all = repo.list_all().await.unwrap();
    assert_eq!(all.len(), 1);

    // 7. Delete root
    let deleted = repo.delete("root_alpha").await.unwrap();
    assert!(deleted);

    let missing = repo.get_by_id("root_alpha").await.unwrap();
    assert!(missing.is_none());

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_file_catalog_repository_and_deduplication() {
    let temp_dir = unique_temp_dir("umh_repo_catalog");
    let db_path = temp_dir.join("test_catalog.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
    let root_repo = StorageRootRepository::new(db.clone());
    let file_repo = FileCatalogRepository::new(db.clone());

    // 1. Create root
    root_repo
        .create(&StorageRootRecord {
            root_id: "root_media".to_string(),
            name: "Media Root".to_string(),
            path: "/media".to_string(),
            storage_class: "LocalDisk".to_string(),
            access_mode: "ReadWrite".to_string(),
            status: "Active".to_string(),
            total_bytes: None,
            used_bytes: None,
            created_at: "2026-11-29T12:00:00Z".to_string(),
            updated_at: "2026-11-29T12:00:00Z".to_string(),
        })
        .await
        .unwrap();

    // 2. Insert content blob
    let sample = vec![0x12u8; 32];
    let full = vec![0x34u8; 32];
    let blob_id = "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef";

    file_repo
        .upsert_blob(&FileBlobRecord {
            blob_id: blob_id.to_string(),
            file_size: 4096,
            sample_blake3: sample.clone(),
            full_blake3: full.clone(),
            first_seen_at: "2026-11-29T12:00:00Z".to_string(),
        })
        .await
        .unwrap();

    // 3. Fast Tier-1 deduplication lookup
    let matched_blob = file_repo
        .find_blob_by_size_and_sample(4096, &sample)
        .await
        .unwrap()
        .expect("blob must match size and sample hash");
    assert_eq!(matched_blob.blob_id, blob_id);

    // 4. Non-matching sample returns None
    let non_matching = file_repo
        .find_blob_by_size_and_sample(4096, &[0xFFu8; 32])
        .await
        .unwrap();
    assert!(non_matching.is_none());

    // 5. Upsert two files sharing the same content blob
    let file_1 = FileRecord {
        file_id: "file_01".to_string(),
        storage_root_id: "root_media".to_string(),
        relative_path: "Documents/Manual.pdf".to_string(),
        filename: "Manual.pdf".to_string(),
        blob_id: Some(blob_id.to_string()),
        file_size: 4096,
        mime_type: Some("application/pdf".to_string()),
        mtime: 1700000000,
        is_directory: 0,
        is_deleted: 0,
        indexed_at: "2026-11-29T12:00:00Z".to_string(),
    };

    let file_2 = FileRecord {
        file_id: "file_02".to_string(),
        storage_root_id: "root_media".to_string(),
        relative_path: "Backups/Manual_Backup.pdf".to_string(),
        filename: "Manual_Backup.pdf".to_string(),
        blob_id: Some(blob_id.to_string()),
        file_size: 4096,
        mime_type: Some("application/pdf".to_string()),
        mtime: 1700000000,
        is_directory: 0,
        is_deleted: 0,
        indexed_at: "2026-11-29T12:00:00Z".to_string(),
    };

    file_repo.upsert_file(&file_1).await.unwrap();
    file_repo.upsert_file(&file_2).await.unwrap();

    // 6. Query by relative path
    let fetched_file = file_repo
        .get_file_by_path("root_media", "Documents/Manual.pdf")
        .await
        .unwrap()
        .expect("file must exist");
    assert_eq!(fetched_file.file_id, "file_01");

    // 7. Active count
    let count = file_repo.count_active_files("root_media").await.unwrap();
    assert_eq!(count, 2);

    // 8. Soft delete file_1
    let deleted = file_repo
        .mark_deleted("root_media", "Documents/Manual.pdf")
        .await
        .unwrap();
    assert!(deleted);

    let count_after_delete = file_repo.count_active_files("root_media").await.unwrap();
    assert_eq!(count_after_delete, 1);

    // 9. Purge deleted
    let purged = file_repo.purge_deleted("root_media").await.unwrap();
    assert_eq!(purged, 1);

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_atomic_transaction_commit_and_rollback() {
    let temp_dir = unique_temp_dir("umh_repo_tx");
    let db_path = temp_dir.join("test_tx.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
    let root_repo = StorageRootRepository::new(db.clone());
    let file_repo = FileCatalogRepository::new(db.clone());

    root_repo
        .create(&StorageRootRecord {
            root_id: "root_tx".to_string(),
            name: "TX Root".to_string(),
            path: "/tx".to_string(),
            storage_class: "FastNvme".to_string(),
            access_mode: "ReadWrite".to_string(),
            status: "Active".to_string(),
            total_bytes: None,
            used_bytes: None,
            created_at: "2026-11-29T12:00:00Z".to_string(),
            updated_at: "2026-11-29T12:00:00Z".to_string(),
        })
        .await
        .unwrap();

    // 1. Transaction Commit Test
    let mut tx = db.begin_write().await.unwrap();
    for i in 0..10 {
        let f = FileRecord {
            file_id: format!("f_commit_{i}"),
            storage_root_id: "root_tx".to_string(),
            relative_path: format!("batch_{i}.txt"),
            filename: format!("batch_{i}.txt"),
            blob_id: None,
            file_size: 100,
            mime_type: Some("text/plain".to_string()),
            mtime: 1700000000,
            is_directory: 0,
            is_deleted: 0,
            indexed_at: "2026-11-29T12:00:00Z".to_string(),
        };
        file_repo.upsert_file_tx(&mut tx, &f).await.unwrap();
    }
    tx.commit().await.unwrap();

    let committed_count = file_repo.count_active_files("root_tx").await.unwrap();
    assert_eq!(committed_count, 10);

    // 2. Transaction Rollback Test
    let mut tx_fail = db.begin_write().await.unwrap();
    for i in 10..20 {
        let f = FileRecord {
            file_id: format!("f_rollback_{i}"),
            storage_root_id: "root_tx".to_string(),
            relative_path: format!("abort_{i}.txt"),
            filename: format!("abort_{i}.txt"),
            blob_id: None,
            file_size: 100,
            mime_type: Some("text/plain".to_string()),
            mtime: 1700000000,
            is_directory: 0,
            is_deleted: 0,
            indexed_at: "2026-11-29T12:00:00Z".to_string(),
        };
        file_repo.upsert_file_tx(&mut tx_fail, &f).await.unwrap();
    }
    tx_fail.rollback().await.unwrap();

    // Active count must remain strictly 10 (rolled back records not saved)
    let after_rollback_count = file_repo.count_active_files("root_tx").await.unwrap();
    assert_eq!(after_rollback_count, 10);

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_search_index_repository() {
    let temp_dir = unique_temp_dir("umh_repo_search");
    let db_path = temp_dir.join("test_search.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
    let search_repo = SearchIndexRepository::new(db.clone());

    // 1. Index 3 distinct items
    search_repo
        .index_file(
            "file_oppy",
            "root_01",
            "Movies/Oppenheimer (2023)/oppy.mkv",
            "oppy.mkv",
            Some("Oppenheimer"),
            Some("Christopher Nolan"),
            None,
            Some("Historical Drama"),
            Some("atomic bomb physics los alamos"),
        )
        .await
        .unwrap();

    search_repo
        .index_file(
            "file_inter",
            "root_01",
            "Movies/Interstellar (2014)/inter.mkv",
            "inter.mkv",
            Some("Interstellar"),
            Some("Christopher Nolan"),
            None,
            Some("Sci-Fi"),
            Some("black hole wormhole relativity space"),
        )
        .await
        .unwrap();

    search_repo
        .index_file(
            "file_barbie",
            "root_01",
            "Movies/Barbie (2023)/barbie.mkv",
            "barbie.mkv",
            Some("Barbie"),
            Some("Greta Gerwig"),
            None,
            Some("Comedy"),
            Some("doll pink dreamhouse ken"),
        )
        .await
        .unwrap();

    // 2. BM25 Search by keyword in tags
    let space_results = search_repo.search_bm25("wormhole*", 5).await.unwrap();
    assert_eq!(space_results.len(), 1);
    assert_eq!(space_results[0].file_id, "file_inter");

    // 3. BM25 Search by director/artist
    let nolan_results = search_repo.search_bm25("Nolan", 5).await.unwrap();
    assert_eq!(nolan_results.len(), 2);

    // 4. Trigram Infix Substring Search ("penh" in "Oppenheimer")
    let trigram_results = search_repo.search_trigram("penh", 5).await.unwrap();
    assert_eq!(trigram_results.len(), 1);
    assert_eq!(trigram_results[0].file_id, "file_oppy");

    // 5. Remove entry
    search_repo.remove_file("file_barbie").await.unwrap();
    let barbie_results = search_repo.search_bm25("Barbie", 5).await.unwrap();
    assert!(barbie_results.is_empty());

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_audit_log_repository_and_integrity_verification() {
    let temp_dir = unique_temp_dir("umh_repo_audit");
    let db_path = temp_dir.join("test_audit.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
    let audit_repo = AuditLogRepository::new(db.clone());

    // Initially empty chain is valid
    assert!(audit_repo.verify_chain_integrity().await.unwrap());

    // 1. Genesis Block
    let zero_hash = vec![0u8; 32];
    let gen_hash = vec![0x10u8; 32];
    audit_repo
        .append(&AuditLogRecord {
            log_id: "log_gen".to_string(),
            sequence_number: 0,
            timestamp_ns: 1000000000,
            event_type: "SYSTEM_GENESIS".to_string(),
            actor_id: "system".to_string(),
            target_id: None,
            details_json: "{}".to_string(),
            prev_hash: zero_hash,
            record_hash: gen_hash.clone(),
        })
        .await
        .unwrap();

    // 2. Block 1
    let block1_hash = vec![0x20u8; 32];
    audit_repo
        .append(&AuditLogRecord {
            log_id: "log_01".to_string(),
            sequence_number: 1,
            timestamp_ns: 1000001000,
            event_type: "ADMIN_LOGIN".to_string(),
            actor_id: "alex".to_string(),
            target_id: None,
            details_json: "{\"ip\":\"127.0.0.1\"}".to_string(),
            prev_hash: gen_hash,
            record_hash: block1_hash.clone(),
        })
        .await
        .unwrap();

    // 3. Block 2
    let block2_hash = vec![0x30u8; 32];
    audit_repo
        .append(&AuditLogRecord {
            log_id: "log_02".to_string(),
            sequence_number: 2,
            timestamp_ns: 1000002000,
            event_type: "ROOT_REGISTERED".to_string(),
            actor_id: "alex".to_string(),
            target_id: Some("root_alpha".to_string()),
            details_json: "{\"path\":\"/mnt/nvme\"}".to_string(),
            prev_hash: block1_hash,
            record_hash: block2_hash.clone(),
        })
        .await
        .unwrap();

    // Verify continuous valid chain
    assert!(audit_repo.verify_chain_integrity().await.unwrap());

    // 4. Sequence inspection
    let max_seq = audit_repo.get_latest_sequence().await.unwrap();
    assert_eq!(max_seq, Some(2));

    let rec_1 = audit_repo
        .get_by_sequence(1)
        .await
        .unwrap()
        .expect("record must exist");
    assert_eq!(rec_1.event_type, "ADMIN_LOGIN");

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_wal_checkpoint_manager() {
    let temp_dir = unique_temp_dir("umh_repo_ckpt");
    let db_path = temp_dir.join("test_ckpt.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
    let ckpt_mgr = WalCheckpointManager::new(db.clone());

    // Passive checkpoint
    let passive = ckpt_mgr.checkpoint_passive().await.unwrap();
    assert_eq!(passive.busy, 0);

    // Truncate checkpoint
    let truncate = ckpt_mgr.checkpoint_truncate().await.unwrap();
    assert_eq!(truncate.busy, 0);

    // Conditional threshold checkpoint (trigger if >= 0 pages)
    let conditional = ckpt_mgr.checkpoint_if_exceeds(0).await.unwrap();
    assert!(conditional.is_some());
    assert_eq!(conditional.unwrap().busy, 0);

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}
