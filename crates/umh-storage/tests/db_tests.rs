//! Database Concurrency Stress Testing, WAL Recovery & Rollback Resilience Suite.
//!
//! Validates `Subphase 1.4.4`:
//! - High-concurrency stress testing: 16 concurrent reader workers executing queries
//!   while a continuous batch writer mutates records with zero deadlocks or SQLITE_BUSY.
//! - Sub-second crash recovery and uncheckpointed WAL replay asserting zero data loss (`NFR-REL-001`).
//! - Poison transaction handling and rollback resilience.
//! - Large batch ingestion and search index consistency.
//! - WAL checkpointing under concurrent reader contention.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tokio::task::JoinSet;
use umh_storage::db::WalCheckpointMode;
use umh_storage::repository::{
    AuditLogRecord, AuditLogRepository, FileBlobRecord, FileCatalogRepository, FileRecord,
    SearchIndexRepository, StorageRootRecord, StorageRootRepository,
};
use umh_storage::SqliteDb;

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(500);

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

/// Helper to create a dummy 32-byte sample hash.
fn dummy_sample_hash(seed: u8) -> Vec<u8> {
    let mut h = [seed; 32];
    h[0] = 0xAA;
    h[31] = seed;
    h.to_vec()
}

/// Helper to generate a dummy 64-char BLAKE3 hex string.
fn dummy_blake3_hex(seed: usize) -> String {
    format!("{:064x}", seed)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn test_concurrent_readers_and_writer_stress() {
    let temp_dir = unique_temp_dir("umh_stress_concurrency");
    let db_path = temp_dir.join("stress_concurrency.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
    let root_repo = StorageRootRepository::new(db.clone());
    let file_repo = FileCatalogRepository::new(db.clone());
    let search_repo = SearchIndexRepository::new(db.clone());
    let audit_repo = AuditLogRepository::new(db.clone());

    // 1. Seed baseline storage root and initial files
    let root_id = "root_stress_main";
    let base_root = StorageRootRecord {
        root_id: root_id.to_string(),
        name: "Stress Test Root".to_string(),
        path: "/mnt/stress_pool".to_string(),
        storage_class: "FastNvme".to_string(),
        access_mode: "ReadWrite".to_string(),
        status: "Active".to_string(),
        total_bytes: Some(1_000_000_000_000),
        used_bytes: Some(10_000_000),
        created_at: "2026-11-29T12:00:00Z".to_string(),
        updated_at: "2026-11-29T12:00:00Z".to_string(),
    };
    root_repo.create(&base_root).await.unwrap();

    // Seed 20 baseline files
    for i in 0..20 {
        let blob_hex = dummy_blake3_hex(i);
        let blob = FileBlobRecord {
            blob_id: blob_hex.clone(),
            file_size: (i as i64 + 1) * 1024,
            sample_blake3: dummy_sample_hash(i as u8),
            full_blake3: dummy_sample_hash(i as u8),
            first_seen_at: "2026-11-29T12:00:00Z".to_string(),
        };
        file_repo.upsert_blob(&blob).await.unwrap();

        let file_id = format!("init_file_{i}");
        let filename = format!("media_track_{i:03}.flac");
        let rel_path = format!("Music/Lossless/{filename}");
        let file = FileRecord {
            file_id: file_id.clone(),
            storage_root_id: root_id.to_string(),
            relative_path: rel_path.clone(),
            filename: filename.clone(),
            blob_id: Some(blob_hex),
            file_size: (i as i64 + 1) * 1024,
            mime_type: Some("audio/flac".to_string()),
            mtime: 1700000000 + i as i64,
            is_directory: 0,
            is_deleted: 0,
            indexed_at: "2026-11-29T12:00:00Z".to_string(),
        };
        file_repo.upsert_file(&file).await.unwrap();

        search_repo
            .index_file(
                &file_id,
                root_id,
                &rel_path,
                &filename,
                Some(&format!("Track Title {i}")),
                Some("Antigravity Artist"),
                Some("Stress Test Album"),
                Some("Electronic"),
                Some("audio, lossless, 24bit"),
            )
            .await
            .unwrap();
    }

    // Seed genesis audit log
    let zero_hash = vec![0u8; 32];
    let gen_hash = vec![0x01u8; 32];
    audit_repo
        .append(&AuditLogRecord {
            log_id: "log_gen_stress".to_string(),
            sequence_number: 0,
            timestamp_ns: 1000000000,
            event_type: "SYSTEM_INIT".to_string(),
            actor_id: "system".to_string(),
            target_id: None,
            details_json: "{}".to_string(),
            prev_hash: zero_hash,
            record_hash: gen_hash,
        })
        .await
        .unwrap();

    let running = Arc::new(AtomicBool::new(true));
    let read_query_count = Arc::new(AtomicUsize::new(0));
    let write_op_count = Arc::new(AtomicUsize::new(0));

    let mut join_set = JoinSet::new();

    // 2. Launch 16 concurrent reader workers
    const NUM_READERS: usize = 16;
    for reader_id in 0..NUM_READERS {
        let db_cloned = db.clone();
        let running_cloned = running.clone();
        let counter_cloned = read_query_count.clone();

        join_set.spawn(async move {
            let r_root_repo = StorageRootRepository::new(db_cloned.clone());
            let r_file_repo = FileCatalogRepository::new(db_cloned.clone());
            let r_search_repo = SearchIndexRepository::new(db_cloned.clone());
            let r_audit_repo = AuditLogRepository::new(db_cloned.clone());

            let mut query_cycle = 0usize;

            while running_cloned.load(Ordering::Relaxed) || query_cycle < 25 {
                match query_cycle % 5 {
                    0 => {
                        // Query 1: Root by ID and all roots
                        let root = r_root_repo.get_by_id(root_id).await.unwrap();
                        assert!(root.is_some(), "Reader {reader_id} root query must succeed");
                        let all_roots = r_root_repo.list_all().await.unwrap();
                        assert!(!all_roots.is_empty());
                    }
                    1 => {
                        // Query 2: File by path & file count
                        let file = r_file_repo
                            .get_file_by_path(root_id, "Music/Lossless/media_track_000.flac")
                            .await
                            .unwrap();
                        assert!(file.is_some(), "Reader {reader_id} file query must succeed");
                        let count = r_file_repo.count_active_files(root_id).await.unwrap();
                        assert!(count >= 20);
                    }
                    2 => {
                        // Query 3: BM25 ranked search
                        let hits = r_search_repo.search_bm25("Electronic", 10).await.unwrap();
                        assert!(
                            !hits.is_empty(),
                            "Reader {reader_id} BM25 query must find hits"
                        );
                    }
                    3 => {
                        // Query 4: Trigram search
                        let trigram_hits = r_search_repo
                            .search_trigram("media_track", 10)
                            .await
                            .unwrap();
                        assert!(
                            !trigram_hits.is_empty(),
                            "Reader {reader_id} trigram query must find hits"
                        );
                    }
                    _ => {
                        // Query 5: Audit chain latest sequence
                        let latest_seq = r_audit_repo.get_latest_sequence().await.unwrap();
                        assert!(latest_seq.is_some());
                    }
                }

                counter_cloned.fetch_add(1, Ordering::Relaxed);
                query_cycle += 1;
                tokio::task::yield_now().await;
            }

            query_cycle
        });
    }

    // 3. Launch concurrent writer worker
    let db_writer = db.clone();
    let running_writer = running.clone();
    let write_counter = write_op_count.clone();

    join_set.spawn(async move {
        let w_root_repo = StorageRootRepository::new(db_writer.clone());
        let w_file_repo = FileCatalogRepository::new(db_writer.clone());
        let w_search_repo = SearchIndexRepository::new(db_writer.clone());
        let w_audit_repo = AuditLogRepository::new(db_writer.clone());

        for step in 100..160 {
            // Write 1: Upsert new blob and file
            let blob_hex = dummy_blake3_hex(step);
            let blob = FileBlobRecord {
                blob_id: blob_hex.clone(),
                file_size: (step as i64) * 2048,
                sample_blake3: dummy_sample_hash((step % 250) as u8),
                full_blake3: dummy_sample_hash((step % 250) as u8),
                first_seen_at: "2026-11-29T12:05:00Z".to_string(),
            };
            w_file_repo.upsert_blob(&blob).await.unwrap();

            let file_id = format!("stress_file_{step}");
            let filename = format!("dynamic_stream_{step}.mp4");
            let rel_path = format!("Videos/Clips/{filename}");
            let file = FileRecord {
                file_id: file_id.clone(),
                storage_root_id: root_id.to_string(),
                relative_path: rel_path.clone(),
                filename: filename.clone(),
                blob_id: Some(blob_hex),
                file_size: (step as i64) * 2048,
                mime_type: Some("video/mp4".to_string()),
                mtime: 1700000000 + step as i64,
                is_directory: 0,
                is_deleted: 0,
                indexed_at: "2026-11-29T12:05:00Z".to_string(),
            };
            w_file_repo.upsert_file(&file).await.unwrap();

            // Index in search
            w_search_repo
                .index_file(
                    &file_id,
                    root_id,
                    &rel_path,
                    &filename,
                    Some(&format!("Stream Video {step}")),
                    None,
                    None,
                    Some("Video"),
                    Some("h264, 1080p, test"),
                )
                .await
                .unwrap();

            // Write 2: Append audit log with valid chaining
            let latest_seq = w_audit_repo.get_latest_sequence().await.unwrap().unwrap();
            let latest_rec = w_audit_repo
                .get_by_sequence(latest_seq)
                .await
                .unwrap()
                .unwrap();
            let next_seq = latest_seq + 1;
            let mut record_hash = [0u8; 32];
            record_hash[0] = (next_seq % 255) as u8;
            record_hash[31] = 0xFF;

            w_audit_repo
                .append(&AuditLogRecord {
                    log_id: format!("log_stress_{next_seq}"),
                    sequence_number: next_seq,
                    timestamp_ns: 1000000000 + next_seq * 1000,
                    event_type: "FILE_MUTATION_WRITE".to_string(),
                    actor_id: "worker".to_string(),
                    target_id: Some(file_id),
                    details_json: format!("{{\"step\":{step}}}"),
                    prev_hash: latest_rec.record_hash,
                    record_hash: record_hash.to_vec(),
                })
                .await
                .unwrap();

            // Write 3: Update storage root usage
            w_root_repo
                .update_usage(
                    root_id,
                    Some(1_000_000_000_000),
                    Some(10_000_000 + (step as i64) * 2048),
                    "2026-11-29T12:05:00Z",
                )
                .await
                .unwrap();

            // Periodic non-blocking passive WAL checkpoint
            if step % 15 == 0 {
                let _ = db_writer.wal_checkpoint(WalCheckpointMode::Passive).await;
            }

            write_counter.fetch_add(1, Ordering::Relaxed);
            tokio::time::sleep(Duration::from_millis(1)).await;
        }

        // Signal readers to finish their remaining cycles
        running_writer.store(false, Ordering::Relaxed);
        999usize
    });

    // 4. Await all tasks and verify zero failures
    let mut total_tasks = 0;
    while let Some(res) = join_set.join_next().await {
        let count = res.expect("Task must not panic");
        assert!(count > 0);
        total_tasks += 1;
    }
    assert_eq!(total_tasks, NUM_READERS + 1);

    let total_reads = read_query_count.load(Ordering::Relaxed);
    let total_writes = write_op_count.load(Ordering::Relaxed);

    println!(
        "[STRESS COMPLETE] Executed {total_reads} concurrent read queries and {total_writes} write transactions across 16 readers + 1 writer with ZERO contention or SQLITE_BUSY errors."
    );

    assert!(
        total_reads >= 400,
        "Expected at least 400 total read queries across 16 workers, got {total_reads}"
    );
    assert_eq!(total_writes, 60);

    // 5. Post-stress health and integrity verification: checkpoint WAL and probe
    db.wal_checkpoint(WalCheckpointMode::Truncate)
        .await
        .unwrap();
    assert!(db.quick_check().await.unwrap());
    assert!(db.integrity_check().await.unwrap());

    // 6. Verify audit chain cryptographic continuity post-stress
    let is_valid = audit_repo.verify_chain_integrity().await.unwrap();
    assert!(
        is_valid,
        "Audit log hash chain must remain mathematically unbroken"
    );

    db.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn test_wal_crash_recovery_and_zero_data_loss() {
    let temp_dir = unique_temp_dir("umh_crash_recovery");
    let db_path = temp_dir.join("crash_recovery.db");

    // Phase 1: Initialize, migrate, and write batches without truncating WAL
    const NUM_RECORDS: usize = 50;
    {
        let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
        let root_repo = StorageRootRepository::new(db.clone());
        let file_repo = FileCatalogRepository::new(db.clone());
        let audit_repo = AuditLogRepository::new(db.clone());

        let root_rec = StorageRootRecord {
            root_id: "root_recovery".to_string(),
            name: "Crash Recovery Volume".to_string(),
            path: "/mnt/recovery".to_string(),
            storage_class: "FastNvme".to_string(),
            access_mode: "ReadWrite".to_string(),
            status: "Active".to_string(),
            total_bytes: Some(500_000_000_000),
            used_bytes: Some(50_000_000),
            created_at: "2026-11-29T12:00:00Z".to_string(),
            updated_at: "2026-11-29T12:00:00Z".to_string(),
        };
        root_repo.create(&root_rec).await.unwrap();

        let zero_hash = vec![0u8; 32];
        let gen_hash = vec![0x10u8; 32];
        audit_repo
            .append(&AuditLogRecord {
                log_id: "log_rec_gen".to_string(),
                sequence_number: 0,
                timestamp_ns: 1000000000,
                event_type: "GENESIS".to_string(),
                actor_id: "system".to_string(),
                target_id: None,
                details_json: "{}".to_string(),
                prev_hash: zero_hash,
                record_hash: gen_hash.clone(),
            })
            .await
            .unwrap();

        let mut prev_hash = gen_hash;

        for i in 1..=NUM_RECORDS {
            let blob_hex = dummy_blake3_hex(i);
            let blob = FileBlobRecord {
                blob_id: blob_hex.clone(),
                file_size: (i as i64) * 4096,
                sample_blake3: dummy_sample_hash(i as u8),
                full_blake3: dummy_sample_hash(i as u8),
                first_seen_at: "2026-11-29T12:00:00Z".to_string(),
            };
            file_repo.upsert_blob(&blob).await.unwrap();

            let file_rec = FileRecord {
                file_id: format!("rec_file_{i}"),
                storage_root_id: "root_recovery".to_string(),
                relative_path: format!("Documents/Report_{i:03}.pdf"),
                filename: format!("Report_{i:03}.pdf"),
                blob_id: Some(blob_hex),
                file_size: (i as i64) * 4096,
                mime_type: Some("application/pdf".to_string()),
                mtime: 1700000000 + i as i64,
                is_directory: 0,
                is_deleted: 0,
                indexed_at: "2026-11-29T12:00:00Z".to_string(),
            };
            file_repo.upsert_file(&file_rec).await.unwrap();

            let mut rec_hash = [0u8; 32];
            rec_hash[0] = (i % 255) as u8;
            rec_hash[31] = 0xAA;
            let rec_hash_vec = rec_hash.to_vec();

            audit_repo
                .append(&AuditLogRecord {
                    log_id: format!("log_rec_{i}"),
                    sequence_number: i as i64,
                    timestamp_ns: 1000000000 + (i as i64) * 1000,
                    event_type: "FILE_MUTATION_WRITE".to_string(),
                    actor_id: "system".to_string(),
                    target_id: Some(format!("rec_file_{i}")),
                    details_json: format!("{{\"index\":{i}}}"),
                    prev_hash,
                    record_hash: rec_hash_vec.clone(),
                })
                .await
                .unwrap();

            prev_hash = rec_hash_vec;
        }

        // Simulate abrupt process drop without calling TRUNCATE checkpoint
        // Dropping the `db` instance leaves the `-wal` and `-shm` files on disk with uncheckpointed frames.
        drop(root_repo);
        drop(file_repo);
        drop(audit_repo);
        drop(db);
    }

    // Verify WAL file presence on disk
    let wal_path = temp_dir.join("crash_recovery.db-wal");
    if wal_path.exists() {
        let wal_len = std::fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0);
        println!("[WAL SIMULATED CRASH] -wal file exists with length {wal_len} bytes");
    }

    // Phase 2: Reopen database and measure sub-second crash recovery
    let start_recovery = Instant::now();
    let recovered_db = SqliteDb::open_file(&db_path)
        .await
        .expect("Database must open and automatically recover uncheckpointed WAL frames");
    let recovery_time = start_recovery.elapsed();

    println!(
        "[WAL RECOVERY PASS] Database reopened and replayed WAL in {:>8.2} ms (SLA < 5,000 ms per NFR-REL-001)",
        recovery_time.as_secs_f64() * 1000.0
    );

    // Verify recovery latency satisfies sub-5s SLA (target sub-second < 1,000 ms)
    assert!(
        recovery_time < Duration::from_millis(1000),
        "WAL crash recovery latency exceeded 1000ms SLA"
    );

    // Phase 3: Verify zero corruption via quick_check and deep integrity_check
    assert!(
        recovered_db.quick_check().await.unwrap(),
        "quick_check must report healthy state"
    );
    assert!(
        recovered_db.integrity_check().await.unwrap(),
        "integrity_check must report zero corruption"
    );

    // Phase 4: Verify zero data loss across all records
    let r_root_repo = StorageRootRepository::new(recovered_db.clone());
    let r_file_repo = FileCatalogRepository::new(recovered_db.clone());
    let r_audit_repo = AuditLogRepository::new(recovered_db.clone());

    let root = r_root_repo
        .get_by_id("root_recovery")
        .await
        .unwrap()
        .expect("Root must survive crash");
    assert_eq!(root.name, "Crash Recovery Volume");

    let active_count = r_file_repo
        .count_active_files("root_recovery")
        .await
        .unwrap();
    assert_eq!(
        active_count, NUM_RECORDS as i64,
        "All 50 files must be fully recovered"
    );

    // Spot-check first, middle, and last files
    for idx in [1, 25, 50] {
        let f = r_file_repo
            .get_file_by_id(&format!("rec_file_{idx}"))
            .await
            .unwrap()
            .expect("File record must be intact");
        assert_eq!(f.filename, format!("Report_{idx:03}.pdf"));
        assert_eq!(f.file_size, (idx as i64) * 4096);
    }

    // Verify continuous audit log integrity
    let is_valid = r_audit_repo.verify_chain_integrity().await.unwrap();
    assert!(
        is_valid,
        "Recovered audit hash-chain must be intact and unbroken"
    );

    let latest_seq = r_audit_repo.get_latest_sequence().await.unwrap().unwrap();
    assert_eq!(latest_seq, NUM_RECORDS as i64);

    // Phase 5: Verify post-recovery writes and reads work seamlessly
    let new_file = FileRecord {
        file_id: "post_recovery_file".to_string(),
        storage_root_id: "root_recovery".to_string(),
        relative_path: "Documents/PostRecovery.txt".to_string(),
        filename: "PostRecovery.txt".to_string(),
        blob_id: None,
        file_size: 100,
        mime_type: Some("text/plain".to_string()),
        mtime: 1700009999,
        is_directory: 0,
        is_deleted: 0,
        indexed_at: "2026-11-29T12:30:00Z".to_string(),
    };
    r_file_repo.upsert_file(&new_file).await.unwrap();

    let fetched = r_file_repo
        .get_file_by_id("post_recovery_file")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fetched.filename, "PostRecovery.txt");

    recovered_db.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn test_poison_transaction_and_rollback_resilience() {
    let temp_dir = unique_temp_dir("umh_poison_rollback");
    let db_path = temp_dir.join("poison_rollback.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
    let root_repo = StorageRootRepository::new(db.clone());
    let file_repo = FileCatalogRepository::new(db.clone());

    // 1. Establish baseline valid storage root
    let root = StorageRootRecord {
        root_id: "root_resilience".to_string(),
        name: "Resilience Root".to_string(),
        path: "/mnt/resilience".to_string(),
        storage_class: "LocalDisk".to_string(),
        access_mode: "ReadWrite".to_string(),
        status: "Active".to_string(),
        total_bytes: Some(100_000_000),
        used_bytes: Some(0),
        created_at: "2026-11-29T12:00:00Z".to_string(),
        updated_at: "2026-11-29T12:00:00Z".to_string(),
    };
    root_repo.create(&root).await.unwrap();

    // 2. Begin transaction, insert valid row, inject poison, and rollback
    {
        let mut tx = db.begin_write().await.unwrap();

        // Valid mutation inside transaction
        let valid_file = FileRecord {
            file_id: "tx_pre_poison_file".to_string(),
            storage_root_id: "root_resilience".to_string(),
            relative_path: "Temp/PrePoison.txt".to_string(),
            filename: "PrePoison.txt".to_string(),
            blob_id: None,
            file_size: 50,
            mime_type: Some("text/plain".to_string()),
            mtime: 1700000000,
            is_directory: 0,
            is_deleted: 0,
            indexed_at: "2026-11-29T12:00:00Z".to_string(),
        };
        file_repo
            .upsert_file_tx(&mut tx, &valid_file)
            .await
            .expect("Valid row should stage in transaction");

        // Inject poison: deliberate constraint violation (inserting duplicate root_id into storage_roots)
        let poison_query = sqlx::query(
            "INSERT INTO storage_roots (root_id, name, path, storage_class, access_mode, status, created_at, updated_at) \
             VALUES ('root_resilience', 'Duplicate Root', '/mnt/dup', 'LocalDisk', 'ReadWrite', 'Active', '2026-11-29T12:00:00Z', '2026-11-29T12:00:00Z');",
        )
        .execute(&mut *tx)
        .await;

        assert!(
            poison_query.is_err(),
            "Expected PRIMARY KEY unique constraint violation"
        );

        // Explicitly rollback transaction
        tx.rollback()
            .await
            .expect("Transaction rollback must succeed cleanly");
    }

    // 3. Verify neither poisoned nor pre-poison row exists
    let pre_poison_check = file_repo
        .get_file_by_id("tx_pre_poison_file")
        .await
        .unwrap();
    assert!(
        pre_poison_check.is_none(),
        "Pre-poison staged row must not be visible after rollback"
    );

    // 4. Verify writer connection is healthy and ready for new transaction
    {
        let mut tx2 = db.begin_write().await.unwrap();

        let healthy_file = FileRecord {
            file_id: "tx_healthy_file".to_string(),
            storage_root_id: "root_resilience".to_string(),
            relative_path: "Temp/Healthy.txt".to_string(),
            filename: "Healthy.txt".to_string(),
            blob_id: None,
            file_size: 150,
            mime_type: Some("text/plain".to_string()),
            mtime: 1700000001,
            is_directory: 0,
            is_deleted: 0,
            indexed_at: "2026-11-29T12:00:00Z".to_string(),
        };
        file_repo
            .upsert_file_tx(&mut tx2, &healthy_file)
            .await
            .unwrap();

        tx2.commit()
            .await
            .expect("Subsequent transaction commit must succeed");
    }

    // 5. Verify healthy row was persisted
    let healthy_check = file_repo.get_file_by_id("tx_healthy_file").await.unwrap();
    assert!(
        healthy_check.is_some(),
        "Healthy transaction row must be persisted"
    );

    // 6. Verify database integrity
    assert!(db.quick_check().await.unwrap());
    assert!(db.integrity_check().await.unwrap());

    db.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn test_large_batch_commit_and_search_index_consistency() {
    let temp_dir = unique_temp_dir("umh_batch_consistency");
    let db_path = temp_dir.join("batch_consistency.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
    let root_repo = StorageRootRepository::new(db.clone());
    let file_repo = FileCatalogRepository::new(db.clone());
    let search_repo = SearchIndexRepository::new(db.clone());

    let root_id = "root_batch_test";
    let root = StorageRootRecord {
        root_id: root_id.to_string(),
        name: "Batch Volume".to_string(),
        path: "/mnt/batch".to_string(),
        storage_class: "FastNvme".to_string(),
        access_mode: "ReadWrite".to_string(),
        status: "Active".to_string(),
        total_bytes: Some(1_000_000_000_000),
        used_bytes: Some(0),
        created_at: "2026-11-29T12:00:00Z".to_string(),
        updated_at: "2026-11-29T12:00:00Z".to_string(),
    };
    root_repo.create(&root).await.unwrap();

    const BATCH_SIZE: usize = 150;

    // Transactional batch insertion
    {
        let mut tx = db.begin_write().await.unwrap();
        for i in 0..BATCH_SIZE {
            let file = FileRecord {
                file_id: format!("batch_file_{i:04}"),
                storage_root_id: root_id.to_string(),
                relative_path: format!("Photos/Summer2026/DSC_{i:04}.jpg"),
                filename: format!("DSC_{i:04}.jpg"),
                blob_id: None,
                file_size: 4_500_000 + (i as i64),
                mime_type: Some("image/jpeg".to_string()),
                mtime: 1710000000 + (i as i64),
                is_directory: 0,
                is_deleted: 0,
                indexed_at: "2026-11-29T12:00:00Z".to_string(),
            };
            file_repo.upsert_file_tx(&mut tx, &file).await.unwrap();
        }
        tx.commit().await.unwrap();
    }

    // Verify catalog count
    let active_count = file_repo.count_active_files(root_id).await.unwrap();
    assert_eq!(active_count, BATCH_SIZE as i64);

    // Index all files in search index
    for i in 0..BATCH_SIZE {
        let file_id = format!("batch_file_{i:04}");
        let filename = format!("DSC_{i:04}.jpg");
        let rel_path = format!("Photos/Summer2026/{filename}");
        let tags = if i % 2 == 0 {
            "vacation, beach, sunny"
        } else {
            "mountain, hiking, nature"
        };
        search_repo
            .index_file(
                &file_id,
                root_id,
                &rel_path,
                &filename,
                Some(&format!("Photo {i}")),
                None,
                None,
                Some("Photography"),
                Some(tags),
            )
            .await
            .unwrap();
    }

    // Verify BM25 search
    let beach_hits = search_repo.search_bm25("beach", 100).await.unwrap();
    assert_eq!(beach_hits.len(), 75); // Exactly half of 150

    let hiking_hits = search_repo.search_bm25("hiking", 100).await.unwrap();
    assert_eq!(hiking_hits.len(), 75); // Exactly half of 150

    // Verify Trigram search
    let dsc_hits = search_repo.search_trigram("DSC_00", 50).await.unwrap();
    assert!(!dsc_hits.is_empty());

    // Test soft deletion and unindexing
    file_repo
        .mark_deleted(root_id, "Photos/Summer2026/DSC_0000.jpg")
        .await
        .unwrap();
    search_repo.remove_file("batch_file_0000").await.unwrap();

    let count_after_delete = file_repo.count_active_files(root_id).await.unwrap();
    assert_eq!(count_after_delete, (BATCH_SIZE - 1) as i64);

    let check_unindexed = search_repo.search_bm25("DSC_0000", 10).await.unwrap();
    assert!(check_unindexed.is_empty());

    assert!(db.quick_check().await.unwrap());
    assert!(db.integrity_check().await.unwrap());

    db.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn test_wal_checkpoint_under_active_reader_contention() {
    let temp_dir = unique_temp_dir("umh_wal_checkpoint");
    let db_path = temp_dir.join("wal_checkpoint.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
    let root_repo = StorageRootRepository::new(db.clone());
    let file_repo = FileCatalogRepository::new(db.clone());

    let root = StorageRootRecord {
        root_id: "root_chk".to_string(),
        name: "Checkpoint Volume".to_string(),
        path: "/mnt/chk".to_string(),
        storage_class: "FastNvme".to_string(),
        access_mode: "ReadWrite".to_string(),
        status: "Active".to_string(),
        total_bytes: Some(100_000_000),
        used_bytes: Some(0),
        created_at: "2026-11-29T12:00:00Z".to_string(),
        updated_at: "2026-11-29T12:00:00Z".to_string(),
    };
    root_repo.create(&root).await.unwrap();

    // Write several files to generate WAL pages
    for i in 0..30 {
        let file = FileRecord {
            file_id: format!("chk_file_{i}"),
            storage_root_id: "root_chk".to_string(),
            relative_path: format!("Logs/Log_{i}.txt"),
            filename: format!("Log_{i}.txt"),
            blob_id: None,
            file_size: 1024,
            mime_type: Some("text/plain".to_string()),
            mtime: 1700000000 + i as i64,
            is_directory: 0,
            is_deleted: 0,
            indexed_at: "2026-11-29T12:00:00Z".to_string(),
        };
        file_repo.upsert_file(&file).await.unwrap();
    }

    // Acquire an active read connection to simulate a long-running reader
    let read_conn = db.acquire_read().await.unwrap();

    // Passive checkpoint: non-blocking, succeeds even if busy with reader
    let passive_res = db.wal_checkpoint(WalCheckpointMode::Passive).await.unwrap();
    println!(
        "[CHECKPOINT PASSIVE] busy: {}, log_pages: {}, checkpointed: {}",
        passive_res.busy, passive_res.log_pages, passive_res.checkpointed_pages
    );

    // Release reader connection
    drop(read_conn);

    // Truncate checkpoint: reclaims disk space completely
    let truncate_res = db
        .wal_checkpoint(WalCheckpointMode::Truncate)
        .await
        .unwrap();
    assert_eq!(
        truncate_res.busy, 0,
        "Truncate checkpoint must not report busy after reader released"
    );
    println!(
        "[CHECKPOINT TRUNCATE] busy: {}, log_pages: {}, checkpointed: {}",
        truncate_res.busy, truncate_res.log_pages, truncate_res.checkpointed_pages
    );

    db.close().await;
}
