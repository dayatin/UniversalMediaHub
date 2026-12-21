//! End-to-end integration tests for native Rust `reqwest` Hub pairing & heartbeat sync
//! (`Subphase 1.1.3`, `GAP-02` — zero `curl` subprocess shelling).

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use rand::RngCore;
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::net::TcpListener;
use tower::ServiceExt;
use umh_api::{build_router, ApiServerConfig, AppState};
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_federation::{unix_now_secs, AgentLocalIndexTracker, AgentWatchedRoot};
use umh_identity::AccountRole;
use umh_node::{enroll_node_with_hub, push_node_heartbeat_and_diff, HubSyncNodeInfo};

fn unique_temp_dir(label: &str) -> PathBuf {
    let mut suffix = [0u8; 4];
    rand::rngs::OsRng.fill_bytes(&mut suffix);
    std::env::temp_dir().join(format!(
        "umh_hub_link_{label}_{}_{}",
        std::process::id(),
        hex::encode(suffix)
    ))
}

#[tokio::test]
async fn native_rust_reqwest_enrolls_node_with_hub_and_pushes_incremental_diffs() {
    let hub_kp = DeviceIdentityKeypair::generate();
    let hub_state = AppState::new(ApiServerConfig::default(), hub_kp, None);
    let admin = hub_state
        .account_manager
        .create_account("hub_admin", "StrongHubPass!123", AccountRole::HostAdmin)
        .expect("create hub admin");
    let admin_token = hub_state
        .session_token_manager
        .create_session(&admin.id, None, hub_state.device_id(), admin.role)
        .expect("issue hub admin token")
        .access_token;

    let hub_router = build_router(hub_state.clone());

    // 1. Mint XXXX-XXXX pairing code on the Primary Hub
    let pair_res = hub_router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/federation/agent/pairing-code")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "ttl_secs": 300 }).to_string()))
                .expect("build pair-code req"),
        )
        .await
        .expect("exec pair-code req");
    assert_eq!(pair_res.status(), StatusCode::CREATED);
    let pair_json: Value = serde_json::from_slice(
        &pair_res
            .into_body()
            .collect()
            .await
            .expect("collect pair-code body")
            .to_bytes(),
    )
    .expect("parse pair-code json");
    let pair_code = pair_json["pair_code"]
        .as_str()
        .expect("pair_code field")
        .to_string();

    // 2. Bind real local TCP listener for the Primary Hub
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind hub listener");
    let addr = listener.local_addr().expect("hub local_addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, hub_router).await;
    });
    let hub_url = format!("http://{addr}");

    // 3. Prepare local watched directory on the umh-node side
    let base = unique_temp_dir("sync");
    let media_dir = base.join("media");
    std::fs::create_dir_all(&media_dir).expect("mkdir media");
    std::fs::write(media_dir.join("clip.mp4"), b"native-rust-http-video-bytes")
        .expect("write clip");

    let watched = vec![AgentWatchedRoot {
        root_id: "root_node_1".to_string(),
        root_name: "Node Media".to_string(),
        local_path: media_dir,
    }];
    let node_kp = DeviceIdentityKeypair::generate();

    // 4. Enroll via native Rust reqwest (zero curl subprocess)
    let binding = enroll_node_with_hub(
        &hub_url,
        &pair_code,
        "Standalone Node",
        Some("http://127.0.0.1:8090".to_string()),
        None,
        &watched,
        &node_kp,
    )
    .await
    .expect("native reqwest enrollment");
    assert_eq!(binding.hub_device_id, hub_state.device_id());
    assert_eq!(binding.mutual_session_key_id.len(), 16);
    assert_ne!(binding.session_token, "");

    // 5. Push initial diff + signed heartbeat
    let mut tracker = AgentLocalIndexTracker::new(node_kp.device_id());
    let started = unix_now_secs();
    let node_info = HubSyncNodeInfo {
        node_name: "Standalone Node",
        advertise_endpoint: Some("http://127.0.0.1:8090".to_string()),
        tailscale_node: None,
        watched_roots: &watched,
    };
    let first = push_node_heartbeat_and_diff(&binding, &node_info, &node_kp, &mut tracker, started)
        .await
        .expect("first sync cycle");
    assert_eq!(first.sequence_no, 1);
    assert_eq!(first.deltas_pushed, 1);
    assert_eq!(first.tracked_files, 1);

    // 6. Second cycle with no filesystem changes sends 0 deltas while refreshing heartbeat
    let second =
        push_node_heartbeat_and_diff(&binding, &node_info, &node_kp, &mut tracker, started)
            .await
            .expect("second sync cycle");
    assert_eq!(second.deltas_pushed, 0);
    assert_eq!(second.tracked_files, 1);

    let _ = std::fs::remove_dir_all(&base);
}
