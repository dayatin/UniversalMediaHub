//! Integration tests for additive migration `0011_distributed_mesh_metadata.sql` and
//! `MeshMetadataRepository` (`Subphase 3.1.2`, `FR-META-001`, `GAP-05`).

use umh_storage::{
    LogicalFileRecord, LogicalLibraryRecord, MeshMetadataRepository, PersistedMetadataEvent,
    PhysicalDeviceRecord, PhysicalReplicaRecord, SqliteDb, StorageNodeRecord, StorageSourceRecord,
};

#[tokio::test]
async fn six_entity_schema_separates_logical_file_identity_from_content_hash_and_tracks_multi_replicas(
) {
    let db = SqliteDb::open_in_memory("mesh_meta_312")
        .await
        .expect("open in-memory db");
    db.run_migrations()
        .await
        .expect("run migrations 0001..0011");

    let repo = MeshMetadataRepository::new(db);

    // 1. Register physical device, storage node, two storage sources (Desktop + USB), and logical library
    repo.upsert_physical_device(&PhysicalDeviceRecord {
        device_id: "dev_laptop".to_string(),
        public_key_hex: "aa".repeat(32),
        visual_fingerprint: Some("UMH-DEV-AAAA-BBBB-CCCC".to_string()),
        os_platform: "windows".to_string(),
        display_name: "Workstation".to_string(),
        capabilities_json: "{}".to_string(),
        revoked: false,
        created_at_ms: 1000,
        updated_at_ms: 1000,
    })
    .await
    .expect("upsert device");

    repo.upsert_storage_node(&StorageNodeRecord {
        node_id: "node_laptop".to_string(),
        device_id: "dev_laptop".to_string(),
        role: "StandaloneNode".to_string(),
        endpoints_json: "{}".to_string(),
        status: "Online".to_string(),
        last_seen_ms: 1000,
        created_at_ms: 1000,
    })
    .await
    .expect("upsert node");

    for (src_id, name, uri) in [
        ("src_nvme", "Internal NVMe", "G:/Media"),
        ("src_usb", "External USB", "E:/Backup"),
    ] {
        repo.upsert_storage_source(&StorageSourceRecord {
            source_id: src_id.to_string(),
            node_id: "node_laptop".to_string(),
            legacy_root_id: None,
            backend_kind: "local_fs".to_string(),
            name: name.to_string(),
            root_uri: uri.to_string(),
            access_mode: "ReadWrite".to_string(),
            status: "Active".to_string(),
            created_at_ms: 1000,
            updated_at_ms: 1000,
        })
        .await
        .expect("upsert source");
    }

    repo.upsert_logical_library(&LogicalLibraryRecord {
        library_id: "lib_movies".to_string(),
        name: "Movies".to_string(),
        profile_type: "Movies".to_string(),
        acl_json: "{}".to_string(),
        created_at_ms: 1000,
        updated_at_ms: 1000,
    })
    .await
    .expect("upsert library");

    // 2. Two distinct logical files with the EXACT SAME BLAKE3 hash must retain distinct logical_file_ids
    let identical_hash = "de".repeat(32);
    for (fid, path) in [
        ("lf_uuid_0001", "/Movies/Original.mkv"),
        ("lf_uuid_0002", "/Movies/DirectorsCut_Copy.mkv"),
    ] {
        repo.upsert_logical_file(&LogicalFileRecord {
            logical_file_id: fid.to_string(),
            library_id: "lib_movies".to_string(),
            logical_path: path.to_string(),
            mime_type: Some("video/x-matroska".to_string()),
            version_clock: 1,
            hlc_timestamp: "0000001000-0001-node_laptop".to_string(),
            is_tombstone: false,
            deleted_at_ms: None,
            created_at_ms: 1000,
            updated_at_ms: 1000,
        })
        .await
        .expect("upsert logical file");
    }

    // Materialize two physical replicas for lf_uuid_0001 (NVMe + USB) and one for lf_uuid_0002 with same hash
    repo.upsert_physical_replica(&PhysicalReplicaRecord {
        replica_id: "rep_1_nvme".to_string(),
        logical_file_id: "lf_uuid_0001".to_string(),
        source_id: "src_nvme".to_string(),
        relative_path: "/Original.mkv".to_string(),
        size_bytes: 1_048_576,
        blake3_hash: identical_hash.clone(),
        mtime_ms: 1000,
        availability: "Online".to_string(),
        last_verified_ms: 1000,
    })
    .await
    .expect("upsert rep_1_nvme");

    repo.upsert_physical_replica(&PhysicalReplicaRecord {
        replica_id: "rep_1_usb".to_string(),
        logical_file_id: "lf_uuid_0001".to_string(),
        source_id: "src_usb".to_string(),
        relative_path: "/Original.mkv".to_string(),
        size_bytes: 1_048_576,
        blake3_hash: identical_hash.clone(),
        mtime_ms: 1000,
        availability: "Online".to_string(),
        last_verified_ms: 1000,
    })
    .await
    .expect("upsert rep_1_usb");

    repo.upsert_physical_replica(&PhysicalReplicaRecord {
        replica_id: "rep_2_nvme".to_string(),
        logical_file_id: "lf_uuid_0002".to_string(),
        source_id: "src_nvme".to_string(),
        relative_path: "/DirectorsCut_Copy.mkv".to_string(),
        size_bytes: 1_048_576,
        blake3_hash: identical_hash,
        mtime_ms: 1000,
        availability: "Online".to_string(),
        last_verified_ms: 1000,
    })
    .await
    .expect("upsert rep_2_nvme");

    // 3. Unplugging USB marks src_usb replicas Offline while src_nvme replica stays Online
    let affected = repo
        .set_source_replicas_availability("src_usb", "Offline")
        .await
        .expect("mark usb offline");
    assert_eq!(affected, 1);

    let reps = repo
        .list_replicas_for_file("lf_uuid_0001")
        .await
        .expect("list replicas");
    assert_eq!(reps.len(), 2);
    assert_eq!(
        reps.iter().filter(|r| r.availability == "Online").count(),
        1
    );
    assert_eq!(
        reps.iter().filter(|r| r.availability == "Offline").count(),
        1
    );

    // 4. Tombstone deletion preserves logical_file_id & bumps version_clock
    repo.mark_logical_file_tombstone("lf_uuid_0002", "0000002000-0001-node_laptop", 2000)
        .await
        .expect("mark tombstone");
    let deleted = repo
        .get_logical_file("lf_uuid_0002")
        .await
        .expect("get tombstone")
        .expect("exists");
    assert!(deleted.is_tombstone);
    assert_eq!(deleted.deleted_at_ms, Some(2000));
    assert_eq!(deleted.version_clock, 2);

    // 5. Append & query signed metadata event log idempotently
    let evt = PersistedMetadataEvent {
        event_id: "evt_001".to_string(),
        node_id: "node_laptop".to_string(),
        hlc_timestamp: "0000002000-0001-node_laptop".to_string(),
        logical_file_id: "lf_uuid_0002".to_string(),
        op: "Delete".to_string(),
        payload_json: "{\"reason\":\"user_delete\"}".to_string(),
        signature_hex: "ff".repeat(64),
        created_at_ms: 2000,
    };
    assert!(repo.append_metadata_event(&evt).await.expect("append evt"));
    assert!(!repo.append_metadata_event(&evt).await.expect("idempotent"));
    let log = repo
        .list_metadata_events_since("0000001000-0000", 10)
        .await
        .expect("query events");
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].event_id, "evt_001");
}
