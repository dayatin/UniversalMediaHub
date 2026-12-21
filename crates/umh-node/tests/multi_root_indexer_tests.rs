//! Integration tests for `MultiRootIndexer` across `LocalFsBackend` and `OpenDalBackend`
//! plus removable-drive replica availability lifecycle (`Subphase 4.1.1`).

use rand::RngCore;
use std::path::PathBuf;
use std::sync::Arc;
use umh_node::{IndexRootReport, MultiRootIndexer, NodeConfig, UniversalNodeRuntime};
use umh_storage::{
    LocalFsBackend, MeshMetadataRepository, OpenDalBackend, OpenDalProviderConfig,
    StorageAccessMode, StorageBackend, StorageCapabilities, StorageClass, StorageRootDescriptor,
    StorageRootId, StorageRootStatus, StorageSandbox, VfsPath,
};

fn unique_temp_dir(label: &str) -> PathBuf {
    let mut suffix = [0u8; 4];
    rand::rngs::OsRng.fill_bytes(&mut suffix);
    std::env::temp_dir().join(format!(
        "umh_indexer_{label}_{}_{}",
        std::process::id(),
        hex::encode(suffix)
    ))
}

fn make_descriptor(
    id: &str,
    name: &str,
    path: String,
    class: StorageClass,
) -> StorageRootDescriptor {
    StorageRootDescriptor {
        id: StorageRootId::new(id).expect("root id"),
        name: name.to_string(),
        canonical_host_path: path,
        storage_class: class,
        access_mode: StorageAccessMode::ReadWrite,
        status: StorageRootStatus::Active,
        quota_bytes: None,
        used_bytes: 0,
        available_bytes: 0,
        created_at_epoch_secs: 0,
        last_health_check_epoch_secs: 0,
    }
}

async fn setup_node_and_indexer(
    base: &std::path::Path,
) -> (
    UniversalNodeRuntime,
    MeshMetadataRepository,
    MultiRootIndexer,
) {
    let node = UniversalNodeRuntime::boot(NodeConfig {
        data_dir: base.join("node_data"),
        bind_addr: "127.0.0.1:0".to_string(),
        node_name: "Multi-Root Node".to_string(),
        initial_roots: Vec::new(),
        removable_poll_secs: 10,
        optional_hub_url: None,
    })
    .await
    .expect("boot node");

    let db = node
        .state()
        .db
        .as_ref()
        .expect("sqlite db")
        .as_ref()
        .clone();
    let repo = MeshMetadataRepository::new(db);
    let indexer = MultiRootIndexer::new(
        repo.clone(),
        Arc::clone(&node.state().device_keypair),
        node.device_id(),
        "Multi-Root Node",
    );
    (node, repo, indexer)
}

#[tokio::test]
async fn multi_root_indexer_scans_local_fs_and_opendal_and_tracks_removable_replica_availability() {
    let base = unique_temp_dir("multi");
    let local_dir = base.join("usb_drive");
    std::fs::create_dir_all(local_dir.join("Trips")).expect("mkdir usb Trips");
    let photo_bytes = b"removable-usb-photo-bytes-001";
    std::fs::write(local_dir.join("Trips").join("beach.jpg"), photo_bytes).expect("write beach");

    let (_node, repo, indexer) = setup_node_and_indexer(&base).await;

    // 1. Index LocalFsBackend (Removable USB)
    let local_desc = make_descriptor(
        "root_usb_1",
        "USB Drive",
        local_dir.to_string_lossy().to_string(),
        StorageClass::RemovableUsb,
    );
    let local_backend = LocalFsBackend::new(
        StorageSandbox::new(local_desc).expect("sandbox"),
        StorageCapabilities::standard_local(),
    );
    let local_report: IndexRootReport = indexer
        .index_backend_root("src_usb_1", "lib_default", &local_backend)
        .await
        .expect("index local");
    assert_eq!(local_report.files_indexed, 1);
    assert_eq!(local_report.bytes_indexed, photo_bytes.len() as u64);

    // 2. Index OpenDalBackend (Cloud/NAS Memory operator with same logical file -> 2nd replica)
    let cloud_desc = make_descriptor(
        "root_cloud_1",
        "Cloud Mirror",
        "memory://mirror".to_string(),
        StorageClass::NetworkShare,
    );
    let cloud_backend = OpenDalBackend::from_config(
        &OpenDalProviderConfig::Memory { root: "/".into() },
        cloud_desc,
    )
    .expect("opendal memory");
    cloud_backend
        .write_bytes(
            &VfsPath::new("/Trips/beach.jpg").expect("path"),
            photo_bytes,
        )
        .await
        .expect("write cloud file");
    let cloud_report = indexer
        .index_backend_root("src_cloud_1", "lib_default", &cloud_backend)
        .await
        .expect("index cloud");
    assert_eq!(cloud_report.files_indexed, 1);

    // 3. Verify 2 Online physical_replicas with matching BLAKE3
    let lfid = format!(
        "lf_{}",
        &hex::encode(blake3::hash(b"lib_default:/Trips/beach.jpg").as_bytes())[..24]
    );
    let replicas = repo.list_replicas_for_file(&lfid).await.expect("list");
    assert_eq!(replicas.len(), 2);
    assert!(replicas.iter().all(|r| r.availability == "Online"));
    assert_eq!(
        replicas[0].blake3_hash,
        hex::encode(blake3::hash(photo_bytes).as_bytes())
    );

    // 4. Unplug USB -> Offline while Cloud Mirror stays Online; Replug -> Online
    assert_eq!(
        indexer
            .sync_source_availability("src_usb_1", false)
            .await
            .expect("off"),
        1
    );
    let after_off = repo.list_replicas_for_file(&lfid).await.expect("after off");
    assert_eq!(
        after_off
            .iter()
            .filter(|r| r.availability == "Online")
            .count(),
        1
    );
    assert_eq!(
        after_off
            .iter()
            .filter(|r| r.availability == "Offline")
            .count(),
        1
    );

    assert_eq!(
        indexer
            .sync_source_availability("src_usb_1", true)
            .await
            .expect("on"),
        1
    );
    let restored = repo.list_replicas_for_file(&lfid).await.expect("restored");
    assert!(restored.iter().all(|r| r.availability == "Online"));

    let _ = std::fs::remove_dir_all(&base);
}
