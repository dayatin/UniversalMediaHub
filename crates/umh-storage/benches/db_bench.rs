//! Database Performance Benchmark Suite for Universal Media Hub.
//!
//! Evaluates throughput and latency for:
//! 1. Transactional batch file ingestion throughput.
//! 2. Single-row primary key and path-based lookup latency.
//! 3. SQLite FTS5 BM25 full-text search latency (`NFR-PERF-001` sub-50ms SLA).
//! 4. SQLite FTS5 trigram substring search latency.
//! 5. Continuous BLAKE3 audit log hash-chain verification latency.
//! 6. Highly concurrent multi-worker read scaling.

use std::hint::black_box;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tokio::task::JoinSet;
use umh_storage::repository::{
    AuditLogRecord, AuditLogRepository, FileCatalogRepository, FileRecord, SearchIndexRepository,
    StorageRootRecord, StorageRootRepository,
};
use umh_storage::SqliteDb;

static BENCH_COUNTER: AtomicUsize = AtomicUsize::new(1000);

fn unique_bench_dir(prefix: &str) -> PathBuf {
    let count = BENCH_COUNTER.fetch_add(1, Ordering::Relaxed);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}_{now}_{count}"));
    std::fs::create_dir_all(&dir).expect("Failed to create temporary bench directory");
    dir
}

struct DbBenchmarkResult {
    operation: &'static str,
    iterations: u64,
    mean_latency_ns: f64,
    ops_per_sec: f64,
}

impl DbBenchmarkResult {
    fn new(operation: &'static str, iterations: u64, total_duration: Duration) -> Self {
        let mean_latency_ns = total_duration.as_nanos() as f64 / iterations as f64;
        let total_secs = total_duration.as_secs_f64();
        let ops_per_sec = if total_secs > 0.0 {
            iterations as f64 / total_secs
        } else {
            0.0
        };

        Self {
            operation,
            iterations,
            mean_latency_ns,
            ops_per_sec,
        }
    }

    fn print(&self) {
        let latency_str = if self.mean_latency_ns < 1000.0 {
            format!("{:>8.2} ns", self.mean_latency_ns)
        } else if self.mean_latency_ns < 1_000_000.0 {
            format!("{:>8.2} µs", self.mean_latency_ns / 1000.0)
        } else {
            format!("{:>8.2} ms", self.mean_latency_ns / 1_000_000.0)
        };

        let throughput_str = if self.ops_per_sec >= 1_000_000.0 {
            format!("{:>8.2} M ops/s", self.ops_per_sec / 1_000_000.0)
        } else if self.ops_per_sec >= 1_000.0 {
            format!("{:>8.2} k ops/s", self.ops_per_sec / 1_000.0)
        } else {
            format!("{:>8.2} ops/s", self.ops_per_sec)
        };

        println!(
            "| {:<50} | {:>8} | {} | {} |",
            self.operation, self.iterations, latency_str, throughput_str
        );
    }
}

fn print_separator() {
    println!("+----------------------------------------------------+----------+-------------+---------------+");
}

fn print_header() {
    print_separator();
    println!(
        "| {:<50} | {:>8} | {:>11} | {:>13} |",
        "Database Operation", "Iters", "Mean Latency", "Throughput"
    );
    print_separator();
}

#[tokio::main]
async fn main() {
    println!("\n=========================================================================================");
    println!(" Universal Media Hub (UMH) -- SQLite WAL & Repository Performance Benchmark Suite");
    println!(" Conforming to ADR-002, NFR-PERF-001, NFR-REL-001");
    println!("=========================================================================================\n");

    let temp_dir = unique_bench_dir("umh_db_benchmarks");
    let db_path = temp_dir.join("db_bench.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
    let root_repo = StorageRootRepository::new(db.clone());
    let file_repo = FileCatalogRepository::new(db.clone());
    let search_repo = SearchIndexRepository::new(db.clone());
    let audit_repo = AuditLogRepository::new(db.clone());

    let mut results = Vec::new();

    // 1. Storage Root Seeding
    let root_id = "root_bench";
    let root_record = StorageRootRecord {
        root_id: root_id.to_string(),
        name: "Benchmark SSD Root".to_string(),
        path: "/mnt/fast_nvme".to_string(),
        storage_class: "FastNvme".to_string(),
        access_mode: "ReadWrite".to_string(),
        status: "Active".to_string(),
        total_bytes: Some(2_000_000_000_000),
        used_bytes: Some(0),
        created_at: "2026-11-29T12:00:00Z".to_string(),
        updated_at: "2026-11-29T12:00:00Z".to_string(),
    };
    root_repo.create(&root_record).await.unwrap();

    // 2. Benchmark Batch File Ingestion Throughput
    println!(">>> Benchmarking Batch File Ingestion Throughput...");
    const TOTAL_BATCH_FILES: usize = 1000;
    const BATCH_CHUNK_SIZE: usize = 100;
    let mut total_insert_time = Duration::ZERO;

    for chunk in 0..(TOTAL_BATCH_FILES / BATCH_CHUNK_SIZE) {
        let start = Instant::now();
        let mut tx = db.begin_write().await.unwrap();

        for i in 0..BATCH_CHUNK_SIZE {
            let idx = chunk * BATCH_CHUNK_SIZE + i;
            let file_id = format!("bench_file_{idx:05}");
            let filename = format!("track_{idx:05}.flac");
            let rel_path = format!("Music/Collection/{filename}");

            let file_rec = FileRecord {
                file_id,
                storage_root_id: root_id.to_string(),
                relative_path: rel_path,
                filename,
                blob_id: None,
                file_size: (idx as i64 + 1) * 2048,
                mime_type: Some("audio/flac".to_string()),
                mtime: 1700000000 + idx as i64,
                is_directory: 0,
                is_deleted: 0,
                indexed_at: "2026-11-29T12:00:00Z".to_string(),
            };
            file_repo.upsert_file_tx(&mut tx, &file_rec).await.unwrap();
        }

        tx.commit().await.unwrap();
        total_insert_time += start.elapsed();
    }

    results.push(DbBenchmarkResult::new(
        "Transactional Batch Ingestion (100 rows/tx)",
        TOTAL_BATCH_FILES as u64,
        total_insert_time,
    ));

    // 3. Populate Search Index for Search Benchmarks
    for idx in 0..TOTAL_BATCH_FILES {
        let file_id = format!("bench_file_{idx:05}");
        let filename = format!("track_{idx:05}.flac");
        let rel_path = format!("Music/Collection/{filename}");
        let genre = if idx % 3 == 0 {
            "Electronic"
        } else if idx % 3 == 1 {
            "Ambient"
        } else {
            "Classical"
        };
        let title = format!("Symphony Part {idx}");
        let tags = format!("lossless, audio, studio, take_{idx}");

        search_repo
            .index_file(
                &file_id,
                root_id,
                &rel_path,
                &filename,
                Some(&title),
                Some("Antigravity Orchestra"),
                Some("Deep Space Suite"),
                Some(genre),
                Some(&tags),
            )
            .await
            .unwrap();
    }

    // 4. Benchmark Single-Row Primary Key Lookup Latency
    println!(">>> Benchmarking Single-Row Primary Key Lookups...");
    const READ_ITERS: usize = 200;
    let start_pk = Instant::now();
    for i in 0..READ_ITERS {
        let query_id = format!("bench_file_{:05}", (i * 3) % TOTAL_BATCH_FILES);
        let rec = file_repo.get_file_by_id(&query_id).await.unwrap();
        black_box(rec);
    }
    results.push(DbBenchmarkResult::new(
        "Single-Row Primary Key Lookup (file_id)",
        READ_ITERS as u64,
        start_pk.elapsed(),
    ));

    // 5. Benchmark Path-Based Lookup Latency
    println!(">>> Benchmarking Path-Based File Lookups...");
    let start_path = Instant::now();
    for i in 0..READ_ITERS {
        let query_path = format!(
            "Music/Collection/track_{:05}.flac",
            (i * 3) % TOTAL_BATCH_FILES
        );
        let rec = file_repo
            .get_file_by_path(root_id, &query_path)
            .await
            .unwrap();
        black_box(rec);
    }
    results.push(DbBenchmarkResult::new(
        "Path-Based Lookup (root_id + relative_path)",
        READ_ITERS as u64,
        start_path.elapsed(),
    ));

    // 6. Benchmark FTS5 BM25 Full-Text Search Latency (NFR-PERF-001 SLA Gate: < 50ms)
    println!(">>> Benchmarking FTS5 BM25 Full-Text Search Latency...");
    const SEARCH_ITERS: usize = 100;
    let queries = ["Electronic", "Ambient", "Classical", "lossless", "Symphony"];
    let start_bm25 = Instant::now();
    for i in 0..SEARCH_ITERS {
        let q = queries[i % queries.len()];
        let hits = search_repo.search_bm25(q, 20).await.unwrap();
        black_box(hits);
    }
    let bm25_result = DbBenchmarkResult::new(
        "FTS5 BM25 Ranked Search (1,000 files index)",
        SEARCH_ITERS as u64,
        start_bm25.elapsed(),
    );
    results.push(bm25_result);

    // 7. Benchmark FTS5 Trigram Substring Search Latency
    println!(">>> Benchmarking FTS5 Trigram Infix Substring Search...");
    let trigrams = ["track_00", "track_05", "Space", "Part 1"];
    let start_trigram = Instant::now();
    for i in 0..SEARCH_ITERS {
        let q = trigrams[i % trigrams.len()];
        let hits = search_repo.search_trigram(q, 20).await.unwrap();
        black_box(hits);
    }
    results.push(DbBenchmarkResult::new(
        "FTS5 Trigram Substring Search",
        SEARCH_ITERS as u64,
        start_trigram.elapsed(),
    ));

    // 8. Benchmark Audit Log Cryptographic Chain Verification Latency
    println!(">>> Benchmarking Cryptographic Audit Chain Verification...");
    const AUDIT_RECORDS: usize = 100;
    let zero_hash = vec![0u8; 32];
    let gen_hash = vec![0x10u8; 32];
    audit_repo
        .append(&AuditLogRecord {
            log_id: "bench_log_0000".to_string(),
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

    let mut prev_hash = gen_hash;
    for seq in 1..AUDIT_RECORDS {
        let mut rec_hash = [0u8; 32];
        rec_hash[0] = (seq % 255) as u8;
        rec_hash[31] = 0xBB;
        let rec_hash_vec = rec_hash.to_vec();

        let payload = format!("Audit record {seq}");
        audit_repo
            .append(&AuditLogRecord {
                log_id: format!("bench_log_{seq:04}"),
                sequence_number: seq as i64,
                timestamp_ns: 1000000000 + (seq as i64) * 1000,
                event_type: "MUTATION".to_string(),
                actor_id: "bench".to_string(),
                target_id: None,
                details_json: payload,
                prev_hash,
                record_hash: rec_hash_vec.clone(),
            })
            .await
            .unwrap();

        prev_hash = rec_hash_vec;
    }

    let start_audit = Instant::now();
    let is_valid = audit_repo.verify_chain_integrity().await.unwrap();
    assert!(is_valid);
    results.push(DbBenchmarkResult::new(
        "BLAKE3 Continuous Audit Chain Verify (100 records)",
        1,
        start_audit.elapsed(),
    ));

    // 9. Benchmark Concurrent Reader Scaling (16 Concurrent Workers)
    println!(">>> Benchmarking Concurrent Reader Scaling (16 workers)...");
    let concurrent_readers = 16;
    let queries_per_worker = 25;
    let total_concurrent_queries = concurrent_readers * queries_per_worker;

    let start_scaling = Instant::now();
    let mut join_set = JoinSet::new();

    for worker_id in 0..concurrent_readers {
        let f_repo = FileCatalogRepository::new(db.clone());
        join_set.spawn(async move {
            let mut count = 0;
            for q in 0..queries_per_worker {
                let id = format!(
                    "bench_file_{:05}",
                    (worker_id * queries_per_worker + q) % TOTAL_BATCH_FILES
                );
                let rec = f_repo.get_file_by_id(&id).await.unwrap();
                black_box(rec);
                count += 1;
            }
            count
        });
    }

    while let Some(res) = join_set.join_next().await {
        let c = res.unwrap();
        assert_eq!(c, queries_per_worker);
    }
    results.push(DbBenchmarkResult::new(
        "Concurrent Read Scaling (16 parallel workers)",
        total_concurrent_queries as u64,
        start_scaling.elapsed(),
    ));

    // Print Results Table
    println!("\n=== Database Performance Results Summary ===");
    print_header();
    for res in &results {
        res.print();
    }
    print_separator();

    // 10. Enforce SLA Gates
    for res in &results {
        if res.operation == "FTS5 BM25 Ranked Search (1,000 files index)" {
            let mean_latency_ms = res.mean_latency_ns / 1_000_000.0;
            println!(
                "\n[SLA CHECK: NFR-PERF-001] FTS5 BM25 Mean Latency: {:.3} ms (Threshold: < 50.0 ms)",
                mean_latency_ms
            );
            assert!(
                mean_latency_ms < 50.0,
                "FTS5 BM25 search latency must satisfy NFR-PERF-001 (< 50ms), got {:.3} ms",
                mean_latency_ms
            );
        }
    }

    println!("[PASS] All database performance benchmarks and latency SLA gates satisfied successfully!\n");

    db.close().await;
}
