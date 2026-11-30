//! Comprehensive Integration Tests for Dual-Pool SQLite WAL Connection Engine.
//!
//! Validates `ADR-002`, `FR-HOST-002`, `NFR-PERF-001`, and `NFR-REL-001`:
//! - Segregated Read/Write connection pools.
//! - PRAGMA configurations (`journal_mode=WAL`, `synchronous=NORMAL`, `foreign_keys=ON`, `busy_timeout=5000`).
//! - `PRAGMA query_only=ON` enforcement on `ReadPool` (rejects DDL and DML mutations).
//! - Concurrent multi-reader execution without write starvation.
//! - Boot sanity validation via `quick_check` and `integrity_check`.
//! - WAL checkpointing modes (`PASSIVE`, `TRUNCATE`).
//! - Lock-free online backup via `VACUUM INTO`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sqlx::Row;
use tokio::time::sleep;
use umh_storage::{DbConfig, SqliteDb, WalCheckpointMode};

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(1);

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
async fn test_dual_pool_pragmas_and_wal_mode() {
    let temp_dir = unique_temp_dir("umh_db_pragmas");
    let db_path = temp_dir.join("test_pragmas.db");

    let config = DbConfig::from_file(&db_path)
        .with_max_read_connections(4)
        .with_busy_timeout(Duration::from_millis(5000));

    let db = SqliteDb::connect(config).await.expect("connect failed");

    // 1. Verify WritePool PRAGMAs
    let journal_mode: String = sqlx::query("PRAGMA journal_mode;")
        .fetch_one(db.write_pool())
        .await
        .unwrap()
        .get(0);
    assert_eq!(journal_mode.to_lowercase(), "wal");

    let sync_mode: i32 = sqlx::query("PRAGMA synchronous;")
        .fetch_one(db.write_pool())
        .await
        .unwrap()
        .get(0);
    // SQLite synchronous: 1 = NORMAL
    assert_eq!(sync_mode, 1);

    let foreign_keys: i32 = sqlx::query("PRAGMA foreign_keys;")
        .fetch_one(db.write_pool())
        .await
        .unwrap()
        .get(0);
    assert_eq!(foreign_keys, 1);

    let busy_timeout: i32 = sqlx::query("PRAGMA busy_timeout;")
        .fetch_one(db.write_pool())
        .await
        .unwrap()
        .get(0);
    assert_eq!(busy_timeout, 5000);

    let write_query_only: i32 = sqlx::query("PRAGMA query_only;")
        .fetch_one(db.write_pool())
        .await
        .unwrap()
        .get(0);
    assert_eq!(write_query_only, 0);

    // 2. Verify ReadPool PRAGMA query_only = ON
    let read_query_only: i32 = sqlx::query("PRAGMA query_only;")
        .fetch_one(db.read_pool())
        .await
        .unwrap()
        .get(0);
    assert_eq!(read_query_only, 1);

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_read_pool_query_only_enforcement() {
    let temp_dir = unique_temp_dir("umh_db_query_only");
    let db_path = temp_dir.join("test_query_only.db");

    let db = SqliteDb::open_file(&db_path).await.unwrap();

    // 1. Create table using WritePool (must succeed)
    sqlx::query("CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT NOT NULL);")
        .execute(db.write_pool())
        .await
        .expect("write pool CREATE TABLE should succeed");

    sqlx::query("INSERT INTO users (name) VALUES ('Alice');")
        .execute(db.write_pool())
        .await
        .expect("write pool INSERT should succeed");

    // 2. Attempting an INSERT on ReadPool MUST fail with readonly error
    let read_insert_result = sqlx::query("INSERT INTO users (name) VALUES ('Mallory');")
        .execute(db.read_pool())
        .await;

    assert!(
        read_insert_result.is_err(),
        "ReadPool must reject INSERT statements due to query_only=ON"
    );
    let err_str = read_insert_result.unwrap_err().to_string();
    assert!(
        err_str.contains("readonly") || err_str.contains("read-only"),
        "Error message should mention read-only violation, got: {err_str}"
    );

    // 3. Attempting DDL on ReadPool MUST also fail
    let read_ddl_result = sqlx::query("CREATE TABLE hacked (id INTEGER PRIMARY KEY);")
        .execute(db.read_pool())
        .await;
    assert!(
        read_ddl_result.is_err(),
        "ReadPool must reject CREATE TABLE statements"
    );

    // 4. Reading through ReadPool MUST succeed and see the Alice record
    let row = sqlx::query("SELECT name FROM users WHERE id = 1;")
        .fetch_one(db.read_pool())
        .await
        .expect("ReadPool SELECT should succeed");
    let name: String = row.get(0);
    assert_eq!(name, "Alice");

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_serialized_writer_invariance() {
    let temp_dir = unique_temp_dir("umh_db_writer_size");
    let db_path = temp_dir.join("test_write_pool_size.db");

    let db = SqliteDb::open_file(&db_path).await.unwrap();

    // Verify initial stats
    let stats = db.stats();
    assert_eq!(stats.write_pool_size, 1);
    assert_eq!(stats.write_pool_idle, 1);

    // Acquire the single write connection
    let _conn = db.acquire_write().await.unwrap();
    let stats_held = db.stats();
    assert_eq!(stats_held.write_pool_size, 1);
    assert_eq!(stats_held.write_pool_idle, 0);

    // Attempting to acquire a second write connection concurrently with zero timeout
    // should fail or wait for timeout
    let second_conn_fut = async {
        let res = tokio::time::timeout(Duration::from_millis(100), db.acquire_write()).await;
        res
    };

    let second_res = second_conn_fut.await;
    assert!(
        second_res.is_err(),
        "Acquiring second write connection must block because WritePool size is strictly 1"
    );

    // Release acquired write connection before closing the pool
    drop(_conn);

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_concurrent_readers_and_writers_wal_concurrency() {
    let temp_dir = unique_temp_dir("umh_db_concurrency");
    let db_path = temp_dir.join("test_wal_concurrency.db");

    let config = DbConfig::from_file(&db_path)
        .with_max_read_connections(16)
        .with_busy_timeout(Duration::from_millis(5000));

    let db = SqliteDb::connect(config).await.unwrap();

    // Initialize table
    sqlx::query("CREATE TABLE items (id INTEGER PRIMARY KEY AUTOINCREMENT, val INTEGER NOT NULL);")
        .execute(db.write_pool())
        .await
        .unwrap();

    for i in 0..10 {
        sqlx::query("INSERT INTO items (val) VALUES (?);")
            .bind(i)
            .execute(db.write_pool())
            .await
            .unwrap();
    }

    let running = Arc::new(AtomicBool::new(true));
    let read_counter = Arc::new(AtomicUsize::new(0));

    // Spawn 16 concurrent reader tasks
    let mut reader_handles = Vec::new();
    for _ in 0..16 {
        let db_clone = db.clone();
        let running_clone = running.clone();
        let counter_clone = read_counter.clone();

        let handle = tokio::spawn(async move {
            while running_clone.load(Ordering::Relaxed) {
                let row = sqlx::query("SELECT COUNT(*), SUM(val) FROM items;")
                    .fetch_one(db_clone.read_pool())
                    .await;
                assert!(row.is_ok(), "Concurrent reader must not fail or lock");
                counter_clone.fetch_add(1, Ordering::Relaxed);
                sleep(Duration::from_millis(2)).await;
            }
        });
        reader_handles.push(handle);
    }

    // Simultaneously perform 50 writes across a single writer
    for i in 10..60 {
        sqlx::query("INSERT INTO items (val) VALUES (?);")
            .bind(i)
            .execute(db.write_pool())
            .await
            .expect("Writer should not be blocked by readers in WAL mode");
        sleep(Duration::from_millis(5)).await;
    }

    // Stop readers
    running.store(false, Ordering::Relaxed);
    for h in reader_handles {
        h.await.unwrap();
    }

    let total_reads = read_counter.load(Ordering::SeqCst);
    assert!(
        total_reads > 50,
        "Readers should have executed numerous queries concurrently (got {total_reads})"
    );

    // Verify final count
    let count: i64 = sqlx::query("SELECT COUNT(*) FROM items;")
        .fetch_one(db.read_pool())
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 60);

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_quick_check_and_integrity_check_probes() {
    let temp_dir = unique_temp_dir("umh_db_check");
    let db_path = temp_dir.join("test_integrity.db");

    let db = SqliteDb::open_file(&db_path).await.unwrap();

    // Populate schema
    sqlx::query("CREATE TABLE catalog (id TEXT PRIMARY KEY, title TEXT NOT NULL);")
        .execute(db.write_pool())
        .await
        .unwrap();

    for i in 0..25 {
        sqlx::query("INSERT INTO catalog (id, title) VALUES (?, ?);")
            .bind(format!("id_{i}"))
            .bind(format!("Movie Title {i}"))
            .execute(db.write_pool())
            .await
            .unwrap();
    }

    // Validate quick_check (NFR-REL-001)
    let quick_ok = db.quick_check().await.unwrap();
    assert!(quick_ok, "PRAGMA quick_check must pass on sound database");

    // Validate integrity_check
    let integrity_ok = db.integrity_check().await.unwrap();
    assert!(
        integrity_ok,
        "PRAGMA integrity_check must pass on sound database"
    );

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_wal_checkpoint_modes() {
    let temp_dir = unique_temp_dir("umh_db_ckpt");
    let db_path = temp_dir.join("test_checkpoint.db");

    let db = SqliteDb::open_file(&db_path).await.unwrap();

    // Create schema and populate with data to produce WAL frames
    sqlx::query(
        "CREATE TABLE audit_log (id INTEGER PRIMARY KEY AUTOINCREMENT, event TEXT NOT NULL);",
    )
    .execute(db.write_pool())
    .await
    .unwrap();

    for i in 0..100 {
        sqlx::query("INSERT INTO audit_log (event) VALUES (?);")
            .bind(format!("event_payload_{i}"))
            .execute(db.write_pool())
            .await
            .unwrap();
    }

    // 1. Passive Checkpoint
    let passive_result = db
        .wal_checkpoint(WalCheckpointMode::Passive)
        .await
        .expect("Passive checkpoint should succeed");
    assert_eq!(passive_result.busy, 0);

    // 2. Truncate Checkpoint (flushes and shrinks WAL file)
    let truncate_result = db
        .wal_checkpoint(WalCheckpointMode::Truncate)
        .await
        .expect("Truncate checkpoint should succeed");
    assert_eq!(truncate_result.busy, 0);

    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_lock_free_online_backup_via_vacuum_into() {
    let temp_dir = unique_temp_dir("umh_db_vacuum");
    let source_db_path = temp_dir.join("source.db");
    let backup_db_path = temp_dir.join("backup.db");

    let db = SqliteDb::open_file(&source_db_path).await.unwrap();

    // Create table and insert records
    sqlx::query("CREATE TABLE settings (key TEXT PRIMARY KEY, val TEXT NOT NULL);")
        .execute(db.write_pool())
        .await
        .unwrap();

    sqlx::query("INSERT INTO settings (key, val) VALUES ('server_name', 'UMH-Primary');")
        .execute(db.write_pool())
        .await
        .unwrap();

    // Execute online backup via VACUUM INTO
    db.vacuum_into(&backup_db_path)
        .await
        .expect("Online backup via VACUUM INTO should succeed");

    assert!(backup_db_path.exists(), "Backup DB file must exist on disk");

    // Open the backup database independently and assert content matches
    let backup_db = SqliteDb::open_file(&backup_db_path)
        .await
        .expect("Opening backup database should succeed");

    let val: String = sqlx::query("SELECT val FROM settings WHERE key = 'server_name';")
        .fetch_one(backup_db.read_pool())
        .await
        .unwrap()
        .get(0);

    assert_eq!(val, "UMH-Primary");

    backup_db.close().await;
    db.close().await;
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_in_memory_shared_db() {
    let db = SqliteDb::open_in_memory("shared_test_mem")
        .await
        .expect("open_in_memory should succeed");

    sqlx::query("CREATE TABLE mem_kv (k TEXT PRIMARY KEY, v TEXT NOT NULL);")
        .execute(db.write_pool())
        .await
        .unwrap();

    sqlx::query("INSERT INTO mem_kv (k, v) VALUES ('hello', 'world');")
        .execute(db.write_pool())
        .await
        .unwrap();

    let v: String = sqlx::query("SELECT v FROM mem_kv WHERE k = 'hello';")
        .fetch_one(db.read_pool())
        .await
        .unwrap()
        .get(0);

    assert_eq!(v, "world");

    let stats = db.stats();
    assert_eq!(stats.write_pool_size, 1);

    db.close().await;
}
