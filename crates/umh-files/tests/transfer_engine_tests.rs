//! Integration tests for `UnifiedTransferEngine` (`Subphase 5.1.1`).

use std::time::Duration;
use umh_files::{
    BandwidthLimiter, EnqueueTransferRequest, RetryPolicy, TransferError, TransferKind,
    TransferPriority, TransferState, UnifiedTransferEngine,
};
use umh_storage::{
    OpenDalBackend, OpenDalProviderConfig, StorageAccessMode, StorageBackend, StorageClass,
    StorageRootDescriptor, StorageRootId, StorageRootStatus, VfsPath,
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
async fn unified_transfer_engine_executes_chunked_blake3_verified_transfer_and_records_history() {
    let src = mem_backend("root_src");
    let dst = mem_backend("root_dst");
    let payload: Vec<u8> = (0..25_000u32)
        .map(|i| u8::try_from(i % 251).unwrap_or(0))
        .collect();
    let expected_hash = hex::encode(blake3::hash(&payload).as_bytes());
    src.write_bytes(&VfsPath::new("/Docs/archive.bin").expect("vfs"), &payload)
        .await
        .expect("write src");

    let engine = UnifiedTransferEngine::new(2, None, RetryPolicy::default());
    let rec = engine
        .enqueue(EnqueueTransferRequest {
            id: "tx-1".to_string(),
            kind: TransferKind::Upload,
            source_root_id: "root_src".to_string(),
            source_path: "/Docs/archive.bin".to_string(),
            dest_root_id: "root_dst".to_string(),
            dest_path: "/Mirror/archive.bin".to_string(),
            priority: TransferPriority::High,
            chunk_size_bytes: 4096,
            expected_blake3: Some(expected_hash.clone()),
        })
        .await;
    assert_eq!(rec.state, TransferState::Running);

    let done = engine
        .execute_backend_transfer("tx-1", &src, &dst)
        .await
        .expect("transfer succeeds");
    assert_eq!(done.state, TransferState::Completed);
    assert_eq!(done.transferred_bytes, payload.len() as u64);
    assert_eq!(
        done.checkpoint.verified_blake3.as_deref(),
        Some(expected_hash.as_str())
    );

    let mirrored = dst
        .read_range(
            &VfsPath::new("/Mirror/archive.bin").expect("dst vfs"),
            0,
            payload.len(),
        )
        .await
        .expect("read dst");
    assert_eq!(mirrored, payload);
    assert_eq!(engine.history().await.len(), 1);
}

#[tokio::test]
async fn unified_transfer_engine_rejects_blake3_corruption_and_supports_priority_pause_resume() {
    let src = mem_backend("root_src_2");
    let dst = mem_backend("root_dst_2");
    src.write_bytes(&VfsPath::new("/corrupt.bin").expect("vfs"), b"real-bytes")
        .await
        .expect("write");

    let engine = UnifiedTransferEngine::new(1, None, RetryPolicy::default());
    engine
        .enqueue(EnqueueTransferRequest {
            id: "tx-low".to_string(),
            kind: TransferKind::DeltaSync,
            source_root_id: "root_src_2".to_string(),
            source_path: "/corrupt.bin".to_string(),
            dest_root_id: "root_dst_2".to_string(),
            dest_path: "/out.bin".to_string(),
            priority: TransferPriority::Low,
            chunk_size_bytes: 1024,
            expected_blake3: Some(
                "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
            ),
        })
        .await;

    // Pause blocks execution; resume re-enables it.
    engine.pause("tx-low").await.expect("pause");
    let paused_err = engine
        .execute_backend_transfer("tx-low", &src, &dst)
        .await
        .expect_err("paused should interrupt");
    assert!(matches!(paused_err, TransferError::Interrupted { .. }));

    engine.resume("tx-low").await.expect("resume");
    let hash_err = engine
        .execute_backend_transfer("tx-low", &src, &dst)
        .await
        .expect_err("mismatched hash must fail");
    assert!(matches!(hash_err, TransferError::IntegrityMismatch { .. }));

    let hist = engine.history().await;
    assert_eq!(hist.len(), 1);
    assert_eq!(hist[0].state, TransferState::Failed);
}

#[test]
fn bandwidth_limiter_and_retry_backoff_behave_deterministically() {
    let mut limiter = BandwidthLimiter::new(Some(1000));
    assert_eq!(limiter.consume(1000), Duration::ZERO);
    let wait = limiter.consume(500);
    assert!(wait >= Duration::from_millis(450));

    let policy = RetryPolicy {
        max_attempts: 4,
        base_delay_ms: 100,
        max_delay_ms: 500,
    };
    assert_eq!(policy.backoff_delay_ms(1), 100);
    assert_eq!(policy.backoff_delay_ms(2), 200);
    assert_eq!(policy.backoff_delay_ms(3), 400);
    assert_eq!(policy.backoff_delay_ms(4), 500);
}
