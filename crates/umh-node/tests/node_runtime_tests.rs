//! Integration tests for standalone `UniversalNodeRuntime` (`umh-node`) (`Subphase 1.1.2`, `GAP-02`).

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use rand::RngCore;
use serde_json::Value;
use std::path::PathBuf;
use tower::ServiceExt;
use umh_identity::AccountRole;
use umh_node::{NodeConfig, NodeRootSpec, UniversalNodeRuntime};
use umh_storage::{StorageAccessMode, StorageClass, StorageRootStatus};

fn unique_temp_dir(label: &str) -> PathBuf {
    let mut suffix = [0u8; 4];
    rand::rngs::OsRng.fill_bytes(&mut suffix);
    std::env::temp_dir().join(format!(
        "umh_node_{label}_{}_{}",
        std::process::id(),
        hex::encode(suffix)
    ))
}

fn issue_owner_token(node: &UniversalNodeRuntime, username: &str) -> String {
    let owner = node
        .state()
        .account_manager
        .create_account(username, "StrongNodePass!123", AccountRole::HostAdmin)
        .expect("create local owner");
    node.state()
        .session_token_manager
        .create_session(&owner.id, None, node.device_id(), owner.role)
        .expect("issue token")
        .access_token
}

#[tokio::test]
async fn standalone_node_persists_identity_and_serves_multi_root_http_api() {
    let base = unique_temp_dir("identity_http");
    let data_dir = base.join("node_data");
    let fixed_dir = base.join("fixed_media");
    std::fs::create_dir_all(&fixed_dir).expect("mkdir fixed_dir");
    std::fs::write(fixed_dir.join("movie.txt"), b"fixed-drive-content").expect("write fixed");

    let cfg = NodeConfig {
        data_dir,
        bind_addr: "127.0.0.1:0".to_string(),
        node_name: "Laptop Mesh Node".to_string(),
        initial_roots: vec![NodeRootSpec {
            name: "Fixed Media".to_string(),
            path: fixed_dir,
            access_mode: StorageAccessMode::ReadWrite,
            storage_class: Some(StorageClass::LocalDisk),
            quota_bytes: None,
            versioning_enabled: false,
        }],
        removable_poll_secs: 5,
        optional_hub_url: None,
    };

    let node1 = UniversalNodeRuntime::boot(cfg.clone())
        .await
        .expect("boot node1");
    let device_id_1 = node1.device_id();
    let fp_1 = node1.visual_fingerprint();
    assert_eq!(device_id_1.len(), 64);
    assert!(fp_1.starts_with("UMH-DEV-"));
    assert!(node1.health_snapshot().standalone_mode);
    assert_eq!(node1.health_snapshot().active_roots, 1);
    drop(node1);

    // Reboot — Ed25519 identity & persisted SQLite roots survive restart identically
    let node2 = UniversalNodeRuntime::boot(cfg).await.expect("boot node2");
    assert_eq!(node2.device_id(), device_id_1);
    assert_eq!(node2.visual_fingerprint(), fp_1);
    assert_eq!(node2.health_snapshot().total_roots, 1);

    let token = issue_owner_token(&node2, "node_owner_1");
    let app = node2.router();
    let ping_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/system/ping")
                .body(Body::empty())
                .expect("build ping"),
        )
        .await
        .expect("exec ping");
    assert_eq!(ping_res.status(), StatusCode::OK);
    let ping_json: Value = serde_json::from_slice(
        &ping_res
            .into_body()
            .collect()
            .await
            .expect("collect ping")
            .to_bytes(),
    )
    .expect("parse ping");
    assert_eq!(ping_json["pong"], true);

    let root = node2.state().storage_manager.list_roots()[0].clone();
    let browse_res = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/files/browse?root_id={}", root.root_id))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("build browse"),
        )
        .await
        .expect("exec browse");
    assert_eq!(browse_res.status(), StatusCode::OK);

    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn standalone_node_handles_removable_drive_unplug_and_replug_without_losing_metadata() {
    let base = unique_temp_dir("removable");
    let data_dir = base.join("node_data");
    let usb_dir = base.join("removable_usb");
    std::fs::create_dir_all(&usb_dir).expect("mkdir usb_dir");
    std::fs::write(usb_dir.join("vacation.jpg"), b"usb-photo-bytes").expect("write usb");

    let cfg = NodeConfig {
        data_dir,
        bind_addr: "127.0.0.1:0".to_string(),
        node_name: "USB Host Node".to_string(),
        initial_roots: vec![NodeRootSpec {
            name: "Removable USB".to_string(),
            path: usb_dir.clone(),
            access_mode: StorageAccessMode::ReadWrite,
            storage_class: Some(StorageClass::RemovableUsb),
            quota_bytes: None,
            versioning_enabled: false,
        }],
        removable_poll_secs: 5,
        optional_hub_url: None,
    };

    let node = UniversalNodeRuntime::boot(cfg).await.expect("boot node");
    let token = issue_owner_token(&node, "node_owner_2");
    let usb_root = node.state().storage_manager.list_roots()[0].clone();
    let app = node.router();

    // Unplug removable drive: transitions to Offline without deleting root metadata
    std::fs::remove_dir_all(&usb_dir).expect("simulate usb unplug");
    let unplug = node.reconcile_roots_once();
    assert_eq!(unplug.offline_roots, 1);
    assert_eq!(unplug.newly_offline, vec![usb_root.root_id.clone()]);
    assert_eq!(
        node.state()
            .storage_manager
            .get_root(&usb_root.root_id)
            .expect("metadata preserved")
            .status,
        StorageRootStatus::Offline
    );

    let browse_offline = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/files/browse?root_id={}", usb_root.root_id))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("build browse offline"),
        )
        .await
        .expect("exec browse offline");
    assert_eq!(browse_offline.status(), StatusCode::SERVICE_UNAVAILABLE);

    // Replug removable drive: automatically restores Active status & serving
    std::fs::create_dir_all(&usb_dir).expect("simulate usb replug");
    std::fs::write(usb_dir.join("vacation.jpg"), b"usb-photo-bytes").expect("restore usb file");
    let replug = node.reconcile_roots_once();
    assert_eq!(replug.active_roots, 1);
    assert_eq!(replug.newly_online, vec![usb_root.root_id.clone()]);

    let dl_res = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!(
                    "/api/v1/files/download?root_id={}&path=/vacation.jpg",
                    usb_root.root_id
                ))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("build download"),
        )
        .await
        .expect("exec download");
    assert_eq!(dl_res.status(), StatusCode::OK);
    let dl_bytes = dl_res
        .into_body()
        .collect()
        .await
        .expect("collect download")
        .to_bytes();
    assert_eq!(&dl_bytes[..], b"usb-photo-bytes");

    let _ = std::fs::remove_dir_all(&base);
}
