//! Reproducible performance & Cloudflare quota benchmark harness (`Subphase 8.1.1`, `GAP-10`).
//!
//! Run in release mode to capture real hardware measurements:
//! `cargo test -p umh-files --test performance_benchmark_suite --release -- --nocapture`

use std::time::Instant;
use umh_files::{
    EnqueueTransferRequest, RetryPolicy, TransferKind, TransferPriority, UnifiedTransferEngine,
};
use umh_storage::{
    LogicalFileRecord, LogicalLibraryRecord, MeshMetadataRepository, OpenDalBackend,
    OpenDalProviderConfig, PhysicalDeviceRecord, PhysicalReplicaRecord, SqliteDb,
    StorageAccessMode, StorageBackend, StorageClass, StorageNodeRecord, StorageRootDescriptor,
    StorageRootId, StorageRootStatus, StorageSourceRecord, VfsPath,
};

fn mem_backend(id: &str) -> OpenDalBackend {
    let desc = StorageRootDescriptor {
        id: StorageRootId::new(id).expect("root id"),
        name: id.to_string(),
        canonical_host_path: format!("memory://{id}"),
        storage_class: StorageClass::NetworkShare,
        access_mode: StorageAccessMode::ReadWrite,
        status: StorageRootStatus::Active,
        quota_bytes: None,
        used_bytes: 0,
        available_bytes: 0,
        created_at_epoch_secs: 0,
        last_health_check_epoch_secs: 0,
    };
    OpenDalBackend::from_config(&OpenDalProviderConfig::Memory { root: "/".into() }, desc)
        .expect("memory backend")
}

#[tokio::test]
#[allow(clippy::cast_precision_loss)]
async fn bench_blake3_and_unified_transfer_throughput() {
    let size_bytes = 16 * 1024 * 1024usize;
    let payload = vec![0x5Au8; size_bytes];
    let t0 = Instant::now();
    let digest = hex::encode(blake3::hash(&payload).as_bytes());
    let blake3_secs = t0.elapsed().as_secs_f64().max(1e-6);
    let blake3_mb_s = (size_bytes as f64 / (1024.0 * 1024.0)) / blake3_secs;

    let tx_size = 8 * 1024 * 1024usize;
    let tx_payload = vec![0xA5u8; tx_size];
    let tx_hash = hex::encode(blake3::hash(&tx_payload).as_bytes());
    let src = mem_backend("bench_src");
    let dst = mem_backend("bench_dst");
    src.write_bytes(&VfsPath::new("/bench/media.bin").expect("vfs"), &tx_payload)
        .await
        .expect("seed src");

    let engine = UnifiedTransferEngine::new(4, None, RetryPolicy::default());
    engine
        .enqueue(EnqueueTransferRequest {
            id: "bench-tx-1".to_string(),
            kind: TransferKind::Upload,
            source_root_id: "bench_src".to_string(),
            source_path: "/bench/media.bin".to_string(),
            dest_root_id: "bench_dst".to_string(),
            dest_path: "/bench/media.bin".to_string(),
            priority: TransferPriority::High,
            chunk_size_bytes: 256 * 1024,
            expected_blake3: Some(tx_hash),
        })
        .await;

    let t1 = Instant::now();
    let done = engine
        .execute_backend_transfer("bench-tx-1", &src, &dst)
        .await
        .expect("transfer");
    let tx_secs = t1.elapsed().as_secs_f64().max(1e-6);
    let tx_mb_s = (tx_size as f64 / (1024.0 * 1024.0)) / tx_secs;

    assert_eq!(done.transferred_bytes, tx_size as u64);
    println!(
        "BENCH_BLAKE3_16MIB: {blake3_mb_s:.1} MiB/s ({:.2} ms, digest={}...)",
        blake3_secs * 1000.0,
        &digest[..12]
    );
    println!(
        "BENCH_TRANSFER_8MIB_256K_CHUNKS: {tx_mb_s:.1} MiB/s ({:.2} ms)",
        tx_secs * 1000.0
    );
}

async fn seed_bench_topology(repo: &MeshMetadataRepository) {
    repo.upsert_physical_device(&PhysicalDeviceRecord {
        device_id: "dev_bench".to_string(),
        public_key_hex: "aa".repeat(32),
        visual_fingerprint: Some("UMH-DEV-BENCH".to_string()),
        os_platform: "windows".to_string(),
        display_name: "Bench Node".to_string(),
        capabilities_json: "{}".to_string(),
        revoked: false,
        created_at_ms: 1_000,
        updated_at_ms: 1_000,
    })
    .await
    .expect("device");
    repo.upsert_storage_node(&StorageNodeRecord {
        node_id: "node_bench".to_string(),
        device_id: "dev_bench".to_string(),
        role: "StandaloneNode".to_string(),
        endpoints_json: "{}".to_string(),
        status: "Online".to_string(),
        last_seen_ms: 1_000,
        created_at_ms: 1_000,
    })
    .await
    .expect("node");
    repo.upsert_storage_source(&StorageSourceRecord {
        source_id: "src_bench".to_string(),
        node_id: "node_bench".to_string(),
        legacy_root_id: None,
        backend_kind: "local_fs".to_string(),
        name: "Bench Source".to_string(),
        root_uri: "/bench".to_string(),
        access_mode: "ReadWrite".to_string(),
        status: "Active".to_string(),
        created_at_ms: 1_000,
        updated_at_ms: 1_000,
    })
    .await
    .expect("source");
    repo.upsert_logical_library(&LogicalLibraryRecord {
        library_id: "lib_bench".to_string(),
        name: "Bench Library".to_string(),
        profile_type: "Mixed".to_string(),
        acl_json: "{}".to_string(),
        created_at_ms: 1_000,
        updated_at_ms: 1_000,
    })
    .await
    .expect("library");
}

#[tokio::test]
#[allow(clippy::cast_precision_loss)]
async fn bench_sqlite_wal_mesh_metadata_indexing_and_lookup() {
    let db = SqliteDb::open_in_memory("bench_811").await.expect("sqlite");
    db.run_migrations().await.expect("migrations");
    let repo = MeshMetadataRepository::new(db);
    seed_bench_topology(&repo).await;

    let count = 500usize;
    let t_insert = Instant::now();
    for i in 0..count {
        let lf_id = format!("lf_{i:06}");
        repo.upsert_logical_file(&LogicalFileRecord {
            logical_file_id: lf_id.clone(),
            library_id: "lib_bench".to_string(),
            logical_path: format!("/Media/Item_{i:06}.mkv"),
            mime_type: Some("video/x-matroska".to_string()),
            version_clock: 1,
            hlc_timestamp: format!("0000001000-{i:04}-node_bench"),
            is_tombstone: false,
            deleted_at_ms: None,
            created_at_ms: 1_700_000_000_000,
            updated_at_ms: 1_700_000_000_000 + i64::try_from(i).unwrap_or(0),
        })
        .await
        .expect("logical file");
        repo.upsert_physical_replica(&PhysicalReplicaRecord {
            replica_id: format!("rep_{i:06}"),
            logical_file_id: lf_id,
            source_id: "src_bench".to_string(),
            relative_path: format!("/Media/Item_{i:06}.mkv"),
            blake3_hash: "ab".repeat(32),
            size_bytes: 1_048_576,
            mtime_ms: 1_700_000_000_000,
            availability: "Online".to_string(),
            last_verified_ms: 1_700_000_000_000,
        })
        .await
        .expect("replica");
    }
    let insert_ms = t_insert.elapsed().as_secs_f64() * 1000.0;
    let items_per_sec = count as f64 / (insert_ms / 1000.0).max(1e-6);

    let t_query = Instant::now();
    for i in 0..100usize {
        let replicas = repo
            .list_replicas_for_file(&format!("lf_{i:06}"))
            .await
            .expect("list");
        assert_eq!(replicas.len(), 1);
    }
    let query_avg_us = (t_query.elapsed().as_secs_f64() * 1_000_000.0) / 100.0;

    println!(
        "BENCH_SQLITE_MESH_500_FILES_REPLICAS: {items_per_sec:.0} files/sec ({insert_ms:.2} ms total)"
    );
    println!("BENCH_SQLITE_REPLICA_LOOKUP_AVG: {query_avg_us:.1} us/query (100 queries)");
}

#[test]
fn bench_cloudflare_free_tier_quota_headroom_model() {
    let devices = 10u64;
    let daily_worker_requests = devices * (288 + 144) + 200;
    let free_tier_limit = 100_000u64;
    let utilization_pct = (daily_worker_requests * 100) / free_tier_limit;

    assert!(
        daily_worker_requests < free_tier_limit / 10,
        "10-device household should stay well under 10% of Cloudflare Workers Free Tier"
    );
    println!(
        "BENCH_CF_QUOTA_10_DEVICES: {daily_worker_requests} req/day ({utilization_pct}% of 100,000 free-tier daily cap)"
    );
}
