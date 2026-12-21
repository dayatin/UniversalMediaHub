//! Comprehensive Integration Tests for Database Schema Migrations.
//!
//! Validates `Subphase 1.4.2`:
//! - Automatic execution and idempotency of embedded SQLx migrations.
//! - Existence and integrity of all 13 core domain tables and virtual tables.
//! - Relational foreign key cascading and constraint enforcement.
//! - Content-addressed blob deduplication schema (`file_blobs` -> `files`).
//! - SQLite FTS5 full-text and trigram substring search indices.
//! - Cryptographic BLAKE3 audit log sequence constraints.
//! - Two-tier storage permissions and storage root lifecycle constraints.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use sqlx::Row;
use umh_storage::SqliteDb;

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(100);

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
async fn test_migration_execution_and_idempotency() {
    let temp_dir = unique_temp_dir("umh_mig_idempotent");
    let db_path = temp_dir.join("test_mig.db");

    // 1. Initial migration run via open_and_migrate
    let db = SqliteDb::open_and_migrate(&db_path)
        .await
        .expect("open_and_migrate should succeed");

    // 2. Second migration run should be completely idempotent
    db.run_migrations()
        .await
        .expect("Subsequent migration run must be idempotent and succeed");

    // 3. Verify _sqlx_migrations table has all applied migrations (0001..0011)
    let migration_count: i64 = sqlx::query("SELECT COUNT(*) FROM _sqlx_migrations;")
        .fetch_one(db.read_pool())
        .await
        .unwrap()
        .get(0);

    assert_eq!(migration_count, 11);

    // 4. Pre-flight check after migration must report zero pending and no snapshot needed
    let report = db
        .preflight_check()
        .await
        .expect("preflight_check should succeed");
    assert!(report.integrity_ok);
    assert_eq!(report.current_version, 11);
    assert_eq!(report.target_version, 11);
    assert_eq!(report.pending_migrations, 0);

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_migration_preflight_snapshot_rollback_and_downgrade_guard() {
    let temp_dir = unique_temp_dir("umh_mig_preflight_rollback");
    let db_path = temp_dir.join("preflight.db");

    // 1. Seed a database containing only initial migration v1 and an account row
    let db = SqliteDb::open_file(&db_path).await.unwrap();
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS _sqlx_migrations (
            version BIGINT PRIMARY KEY,
            description TEXT NOT NULL,
            installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
            success BOOLEAN NOT NULL,
            checksum BLOB NOT NULL,
            execution_time BIGINT NOT NULL
        );",
    )
    .execute(db.write_pool())
    .await
    .unwrap();
    sqlx::query("CREATE TABLE accounts (id TEXT PRIMARY KEY, username TEXT NOT NULL);")
        .execute(db.write_pool())
        .await
        .unwrap();
    sqlx::query("INSERT INTO accounts (id, username) VALUES ('acc-1', 'admin');")
        .execute(db.write_pool())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (1, 'initial_schema', 1, X'00', 1);",
    )
    .execute(db.write_pool())
    .await
    .unwrap();

    // 2. Pre-flight detects pending migrations (v2..v11) and creates a VACUUM INTO v1 snapshot
    let report = umh_storage::run_preflight_checks(db.write_pool(), Some(&db_path))
        .await
        .expect("preflight snapshot should succeed");
    assert_eq!(report.current_version, 1);
    assert_eq!(report.target_version, 11);
    assert_eq!(report.pending_migrations, 10);
    let snap_path = report
        .pre_upgrade_snapshot
        .expect("expected pre-upgrade snapshot path");
    assert!(std::path::Path::new(&snap_path).exists());

    // 3. Simulate unsafe downgrade: pretend DB schema version is ahead of binary (v999 > 10)
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (999, 'future_schema', 1, X'00', 1);",
    )
    .execute(db.write_pool())
    .await
    .unwrap();

    let err = db.preflight_check().await.unwrap_err().to_string();
    assert!(err.contains("downgrade"));

    // 4. Verify rollback restore from snapshot recovers clean pre-upgrade state
    db.close().await;
    std::fs::copy(&snap_path, &db_path).expect("rollback copy from snapshot should succeed");
    let restored = SqliteDb::open_file(&db_path).await.unwrap();
    let restored_report = restored.preflight_check().await.unwrap();
    assert_eq!(restored_report.current_version, 1);
    let username: String = sqlx::query("SELECT username FROM accounts WHERE id='acc-1';")
        .fetch_one(restored.read_pool())
        .await
        .unwrap()
        .get(0);
    assert_eq!(username, "admin");
    restored.close().await;

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_core_tables_existence_and_schema() {
    let temp_dir = unique_temp_dir("umh_mig_tables");
    let db_path = temp_dir.join("test_tables.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();

    let expected_tables = vec![
        "accounts",
        "profiles",
        "devices",
        "device_keystores",
        "pairing_challenges",
        "storage_roots",
        "storage_permissions",
        "file_blobs",
        "files",
        "file_search_index",
        "media_fts_index",
        "media_search_meta",
        "media_user_tags",
        "file_trigram_index",
        "media_items",
        "watch_history",
        "audit_logs",
        "auth_sessions",
        "auth_revocations",
        "catalog_entities",
        "scanned_file_mtimes",
        "profile_watch_history",
        "user_favorites",
        "audit_chain_records",
        "root_acl_grants",
        "media_collections",
        "media_collection_items",
        "media_playlists",
        "media_playlist_items",
    ];

    for table in expected_tables {
        let row = sqlx::query(
            "SELECT COUNT(*) FROM sqlite_master WHERE (type='table' OR type='shadow') AND name=?;",
        )
        .bind(table)
        .fetch_one(db.read_pool())
        .await
        .unwrap();

        let count: i64 = row.get(0);
        assert_eq!(count, 1, "Expected table '{table}' to exist in database");
    }

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_accounts_and_profiles_foreign_key_cascade() {
    let temp_dir = unique_temp_dir("umh_mig_fk");
    let db_path = temp_dir.join("test_fk.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();

    // 1. Insert an account
    sqlx::query(
        "INSERT INTO accounts (account_id, username, password_hash, role, is_active, created_at, updated_at) \
         VALUES ('acc_01', 'alex', '$argon2id$v=19$m=19456,t=2,p=1$fakehash', 'SuperAdmin', 1, '2026-11-29T00:00:00Z', '2026-11-29T00:00:00Z');",
    )
    .execute(db.write_pool())
    .await
    .unwrap();

    // 2. Insert two profiles referencing the account
    sqlx::query(
        "INSERT INTO profiles (profile_id, account_id, profile_name, is_kids, created_at) \
         VALUES ('prof_01', 'acc_01', 'Alex Admin', 0, '2026-11-29T00:00:00Z'), \
                ('prof_02', 'acc_01', 'Kids Zone', 1, '2026-11-29T00:00:00Z');",
    )
    .execute(db.write_pool())
    .await
    .unwrap();

    // 3. Foreign key rejection on non-existent account
    let invalid_profile_res = sqlx::query(
        "INSERT INTO profiles (profile_id, account_id, profile_name, is_kids, created_at) \
         VALUES ('prof_99', 'acc_ghost', 'Ghost Profile', 0, '2026-11-29T00:00:00Z');",
    )
    .execute(db.write_pool())
    .await;

    assert!(
        invalid_profile_res.is_err(),
        "Inserting profile with invalid account_id must trigger FOREIGN KEY constraint failure"
    );

    // 4. Delete the account and assert cascading deletion of profiles
    sqlx::query("DELETE FROM accounts WHERE account_id = 'acc_01';")
        .execute(db.write_pool())
        .await
        .unwrap();

    let remaining_profiles: i64 =
        sqlx::query("SELECT COUNT(*) FROM profiles WHERE account_id = 'acc_01';")
            .fetch_one(db.read_pool())
            .await
            .unwrap()
            .get(0);

    assert_eq!(
        remaining_profiles, 0,
        "Cascading delete should have removed all profiles for the deleted account"
    );

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_storage_roots_and_permissions_constraints() {
    let temp_dir = unique_temp_dir("umh_mig_roots");
    let db_path = temp_dir.join("test_roots.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();

    // 1. Insert account
    sqlx::query(
        "INSERT INTO accounts (account_id, username, password_hash, role, is_active, created_at, updated_at) \
         VALUES ('acc_admin', 'admin', 'passhash', 'SuperAdmin', 1, '2026-11-29T00:00:00Z', '2026-11-29T00:00:00Z');",
    )
    .execute(db.write_pool())
    .await
    .unwrap();

    // 2. Insert valid storage root
    sqlx::query(
        "INSERT INTO storage_roots (root_id, name, path, storage_class, access_mode, status, total_bytes, used_bytes, created_at, updated_at) \
         VALUES ('root_01', 'Vault 1', '/srv/media', 'FastNvme', 'ReadWrite', 'Active', 1000000, 500000, '2026-11-29T00:00:00Z', '2026-11-29T00:00:00Z');",
    )
    .execute(db.write_pool())
    .await
    .unwrap();

    // 3. Reject invalid storage status (CHECK constraint)
    let invalid_status_res = sqlx::query(
        "INSERT INTO storage_roots (root_id, name, path, storage_class, access_mode, status, created_at, updated_at) \
         VALUES ('root_02', 'Vault 2', '/srv/media2', 'FastNvme', 'ReadWrite', 'Exploded', '2026-11-29T00:00:00Z', '2026-11-29T00:00:00Z');",
    )
    .execute(db.write_pool())
    .await;

    assert!(
        invalid_status_res.is_err(),
        "Invalid status must violate CHECK constraint"
    );

    // 4. Insert permission and verify uniqueness
    sqlx::query(
        "INSERT INTO storage_permissions (permission_id, account_id, root_id, access_level, created_at) \
         VALUES ('perm_01', 'acc_admin', 'root_01', 'Admin', '2026-11-29T00:00:00Z');",
    )
    .execute(db.write_pool())
    .await
    .unwrap();

    let duplicate_perm_res = sqlx::query(
        "INSERT INTO storage_permissions (permission_id, account_id, root_id, access_level, created_at) \
         VALUES ('perm_02', 'acc_admin', 'root_01', 'Read', '2026-11-29T00:00:00Z');",
    )
    .execute(db.write_pool())
    .await;

    assert!(
        duplicate_perm_res.is_err(),
        "Duplicate (account_id, root_id) permission grant must be rejected by UNIQUE constraint"
    );

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_content_deduplication_schema() {
    let temp_dir = unique_temp_dir("umh_mig_dedup");
    let db_path = temp_dir.join("test_dedup.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();

    // 1. Storage root
    sqlx::query(
        "INSERT INTO storage_roots (root_id, name, path, storage_class, access_mode, status, created_at, updated_at) \
         VALUES ('root_shared', 'Shared', '/shared', 'LocalDisk', 'ReadWrite', 'Active', '2026-11-29T00:00:00Z', '2026-11-29T00:00:00Z');",
    )
    .execute(db.write_pool())
    .await
    .unwrap();

    // 2. Insert single content-addressed blob record
    let sample_bytes = vec![0xABu8; 32];
    let full_bytes = vec![0xCDu8; 32];
    let blob_hex = "abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890";

    sqlx::query(
        "INSERT INTO file_blobs (blob_id, file_size, sample_blake3, full_blake3, first_seen_at) \
         VALUES (?, ?, ?, ?, '2026-11-29T00:00:00Z');",
    )
    .bind(blob_hex)
    .bind(1048576i64)
    .bind(&sample_bytes)
    .bind(&full_bytes)
    .execute(db.write_pool())
    .await
    .unwrap();

    // 3. Insert two file entries pointing to the exact same content blob
    sqlx::query(
        "INSERT INTO files (file_id, storage_root_id, relative_path, filename, blob_id, file_size, mtime, indexed_at) \
         VALUES ('f_01', 'root_shared', 'Movies/Dune/dune.mkv', 'dune.mkv', ?, 1048576, 1700000000, '2026-11-29T00:00:00Z'), \
                ('f_02', 'root_shared', 'Backups/dune_copy.mkv', 'dune_copy.mkv', ?, 1048576, 1700000000, '2026-11-29T00:00:00Z');",
    )
    .bind(blob_hex)
    .bind(blob_hex)
    .execute(db.write_pool())
    .await
    .unwrap();

    // 4. Assert both files share the identical blob
    let shared_count: i64 = sqlx::query("SELECT COUNT(*) FROM files WHERE blob_id = ?;")
        .bind(blob_hex)
        .fetch_one(db.read_pool())
        .await
        .unwrap()
        .get(0);

    assert_eq!(
        shared_count, 2,
        "Both file records must reference the shared deduplication blob"
    );

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_fts5_and_trigram_search_indices() {
    let temp_dir = unique_temp_dir("umh_mig_fts");
    let db_path = temp_dir.join("test_fts.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();

    // 1. Populate FTS5 BM25 search index
    sqlx::query(
        "INSERT INTO file_search_index (file_id, storage_root_id, relative_path, filename, title, artist, album, genre, content_tags) \
         VALUES ('file_dune', 'root_1', 'Sci-Fi/Dune (2021)/dune.mkv', 'dune.mkv', 'Dune Part One', 'Denis Villeneuve', NULL, 'Sci-Fi', 'desert spice sand'), \
                ('file_matrix', 'root_1', 'Sci-Fi/Matrix (1999)/matrix.mkv', 'matrix.mkv', 'The Matrix', 'Wachowskis', NULL, 'Sci-Fi', 'cyberpunk red pill');",
    )
    .execute(db.write_pool())
    .await
    .unwrap();

    // 2. Query FTS5 BM25 index with prefix match
    let search_row = sqlx::query("SELECT file_id, bm25(file_search_index) FROM file_search_index WHERE file_search_index MATCH 'desert*' ORDER BY bm25(file_search_index);")
        .fetch_one(db.read_pool())
        .await
        .unwrap();

    let matched_id: String = search_row.get(0);
    assert_eq!(matched_id, "file_dune");

    // 3. Populate Trigram infix index
    sqlx::query(
        "INSERT INTO file_trigram_index (file_id, filename, title) \
         VALUES ('file_blade', 'bladerunner2049.mkv', 'Blade Runner 2049'), \
                ('file_interstellar', 'interstellar.mkv', 'Interstellar');",
    )
    .execute(db.write_pool())
    .await
    .unwrap();

    // 4. Query Trigram index with substring match ("ade" matching "Blade")
    let trigram_row =
        sqlx::query("SELECT file_id FROM file_trigram_index WHERE file_trigram_index MATCH 'ade';")
            .fetch_one(db.read_pool())
            .await
            .unwrap();

    let matched_trigram_id: String = trigram_row.get(0);
    assert_eq!(matched_trigram_id, "file_blade");

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_blake3_audit_log_sequence_constraints() {
    let temp_dir = unique_temp_dir("umh_mig_audit");
    let db_path = temp_dir.join("test_audit.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();

    let zero_hash = vec![0u8; 32];
    let gen_hash = vec![0x11u8; 32];
    let next_hash = vec![0x22u8; 32];

    // 1. Insert Genesis Record (seq = 0)
    sqlx::query(
        "INSERT INTO audit_logs (log_id, sequence_number, timestamp_ns, event_type, actor_id, details_json, prev_hash, record_hash) \
         VALUES ('log_00', 0, 1000000000, 'SYSTEM_GENESIS', 'system', '{\"msg\":\"genesis\"}', ?, ?);",
    )
    .bind(&zero_hash)
    .bind(&gen_hash)
    .execute(db.write_pool())
    .await
    .unwrap();

    // 2. Insert Block 1 (seq = 1, prev_hash = gen_hash)
    sqlx::query(
        "INSERT INTO audit_logs (log_id, sequence_number, timestamp_ns, event_type, actor_id, details_json, prev_hash, record_hash) \
         VALUES ('log_01', 1, 1000001000, 'DEVICE_ENROLLED', 'admin', '{\"device\":\"phone\"}', ?, ?);",
    )
    .bind(&gen_hash)
    .bind(&next_hash)
    .execute(db.write_pool())
    .await
    .unwrap();

    // 3. Reject duplicate sequence number
    let duplicate_seq_res = sqlx::query(
        "INSERT INTO audit_logs (log_id, sequence_number, timestamp_ns, event_type, actor_id, details_json, prev_hash, record_hash) \
         VALUES ('log_dup', 1, 1000002000, 'ATTACK_FORGERY', 'attacker', '{}', ?, ?);",
    )
    .bind(&gen_hash)
    .bind(&next_hash)
    .execute(db.write_pool())
    .await;

    assert!(
        duplicate_seq_res.is_err(),
        "Duplicate sequence_number must violate UNIQUE constraint"
    );

    // 4. Verify sequence count
    let total_logs: i64 = sqlx::query("SELECT COUNT(*) FROM audit_logs;")
        .fetch_one(db.read_pool())
        .await
        .unwrap()
        .get(0);

    assert_eq!(total_logs, 2);

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}
