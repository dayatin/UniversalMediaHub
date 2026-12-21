//! Integration tests for Ed25519-signed `MetadataEvent` reconciliation, offline conflict-copy
//! preservation, and tombstone deletion propagation (`Subphase 3.1.3`, `FR-META-002`, `FR-META-003`, `GAP-05`).

use umh_crypto::identity::DeviceIdentityKeypair;
use umh_storage::{
    HlcTimestamp, MeshMetadataRepository, MetadataEventOp, MetadataEventPayload,
    MetadataReconciler, ReconcileOutcome, SignedMetadataEvent, SqliteDb,
};

async fn setup_reconciler(name: &str) -> (MeshMetadataRepository, MetadataReconciler) {
    let db = SqliteDb::open_in_memory(name)
        .await
        .expect("open in-memory db");
    db.run_migrations()
        .await
        .expect("run migrations 0001..0011");
    let repo = MeshMetadataRepository::new(db);
    let rec = MetadataReconciler::new(repo.clone());
    (repo, rec)
}

#[tokio::test]
async fn forged_metadata_event_signature_is_rejected_without_mutating_sqlite() {
    let (repo, rec) = setup_reconciler("reconcile_forged").await;
    let node_kp = DeviceIdentityKeypair::generate();

    let mut evt = SignedMetadataEvent::build_signed(
        &node_kp,
        "node_a",
        HlcTimestamp::next_local(1000, "node_a", None),
        "lf_secret_doc",
        MetadataEventOp::Create,
        MetadataEventPayload {
            library_id: "lib_default".to_string(),
            logical_path: "/Docs/secret.pdf".to_string(),
            mime_type: Some("application/pdf".to_string()),
            base_version_clock: 0,
            blake3_hash: Some("11".repeat(32)),
            size_bytes: Some(512),
        },
    )
    .expect("sign event");

    // Tamper with logical_path after signing
    evt.payload.logical_path = "/Docs/hijacked.pdf".to_string();

    let res = rec.apply_signed_event(&evt).await;
    assert!(res.is_err());
    assert!(repo
        .get_logical_file("lf_secret_doc")
        .await
        .expect("query")
        .is_none());
}

#[tokio::test]
async fn partitioned_nodes_preserve_concurrent_edit_conflict_and_propagate_tombstones() {
    let (repo_a, rec_a) = setup_reconciler("reconcile_node_a").await;
    let (repo_b, rec_b) = setup_reconciler("reconcile_node_b").await;

    let kp_a = DeviceIdentityKeypair::generate();
    let kp_b = DeviceIdentityKeypair::generate();

    // 1. Initial shared creation replicated to both Node A and Node B (version_clock = 1)
    let create_evt = SignedMetadataEvent::build_signed(
        &kp_a,
        "node_a",
        HlcTimestamp::next_local(1000, "node_a", None),
        "lf_notes_1",
        MetadataEventOp::Create,
        MetadataEventPayload {
            library_id: "lib_default".to_string(),
            logical_path: "/Notes/plan.md".to_string(),
            mime_type: Some("text/markdown".to_string()),
            base_version_clock: 0,
            blake3_hash: Some("aa".repeat(32)),
            size_bytes: Some(100),
        },
    )
    .expect("create_evt");

    assert_eq!(
        rec_a
            .apply_signed_event(&create_evt)
            .await
            .expect("a create"),
        ReconcileOutcome::Applied
    );
    assert_eq!(
        rec_b
            .apply_signed_event(&create_evt)
            .await
            .expect("b create"),
        ReconcileOutcome::Applied
    );

    // 2. Network partition: Node A and Node B both concurrently edit lf_notes_1 from base_version_clock = 1
    let edit_a = SignedMetadataEvent::build_signed(
        &kp_a,
        "node_a",
        HlcTimestamp::next_local(2000, "node_a", Some(&create_evt.hlc)),
        "lf_notes_1",
        MetadataEventOp::Update,
        MetadataEventPayload {
            library_id: "lib_default".to_string(),
            logical_path: "/Notes/plan.md".to_string(),
            mime_type: Some("text/markdown".to_string()),
            base_version_clock: 1,
            blake3_hash: Some("bb".repeat(32)),
            size_bytes: Some(140),
        },
    )
    .expect("edit_a");

    let edit_b = SignedMetadataEvent::build_signed(
        &kp_b,
        "node_b",
        HlcTimestamp::next_local(2500, "node_b", Some(&create_evt.hlc)),
        "lf_notes_1",
        MetadataEventOp::Update,
        MetadataEventPayload {
            library_id: "lib_default".to_string(),
            logical_path: "/Notes/plan.md".to_string(),
            mime_type: Some("text/markdown".to_string()),
            base_version_clock: 1,
            blake3_hash: Some("cc".repeat(32)),
            size_bytes: Some(180),
        },
    )
    .expect("edit_b");

    // Each node applies its own offline edit locally (version_clock becomes 2)
    assert_eq!(
        rec_a.apply_signed_event(&edit_a).await.expect("a edit"),
        ReconcileOutcome::Applied
    );
    assert_eq!(
        rec_b.apply_signed_event(&edit_b).await.expect("b edit"),
        ReconcileOutcome::Applied
    );

    // 3. Partition heals: Node A receives edit_b; Node B receives edit_a
    let res_a = rec_a
        .apply_signed_event(&edit_b)
        .await
        .expect("a reconcile b");
    match res_a {
        ReconcileOutcome::ConflictPreserved {
            conflict_file_id,
            conflict_path,
        } => {
            assert!(conflict_path.contains(".umh-conflict-node_b-2500.md"));
            assert!(repo_a
                .get_logical_file(&conflict_file_id)
                .await
                .expect("read conflict copy")
                .is_some());
        }
        other => panic!("Expected ConflictPreserved on Node A, got {other:?}"),
    }

    let res_b = rec_b
        .apply_signed_event(&edit_a)
        .await
        .expect("b reconcile a");
    match res_b {
        ReconcileOutcome::ConflictPreserved {
            conflict_file_id,
            conflict_path,
        } => {
            assert!(conflict_path.contains(".umh-conflict-node_a-2000.md"));
            assert!(repo_b
                .get_logical_file(&conflict_file_id)
                .await
                .expect("read conflict copy b")
                .is_some());
        }
        other => panic!("Expected ConflictPreserved on Node B, got {other:?}"),
    }

    // 4. Node A deletes lf_notes_1 -> tombstone propagates to Node B via reconcile_batch
    let del_evt = SignedMetadataEvent::build_signed(
        &kp_a,
        "node_a",
        HlcTimestamp::next_local(3000, "node_a", Some(&edit_b.hlc)),
        "lf_notes_1",
        MetadataEventOp::Delete,
        MetadataEventPayload {
            library_id: "lib_default".to_string(),
            logical_path: "/Notes/plan.md".to_string(),
            mime_type: None,
            base_version_clock: 3,
            blake3_hash: None,
            size_bytes: None,
        },
    )
    .expect("del_evt");

    let summary = rec_b
        .reconcile_batch(&[del_evt.clone(), del_evt])
        .await
        .expect("reconcile tombstone batch");
    assert_eq!(summary.tombstones_applied, 1);
    assert_eq!(summary.already_applied, 1);

    let b_deleted = repo_b
        .get_logical_file("lf_notes_1")
        .await
        .expect("read deleted")
        .expect("tombstone exists");
    assert!(b_deleted.is_tombstone);
    assert_eq!(b_deleted.deleted_at_ms, Some(3000));
}
