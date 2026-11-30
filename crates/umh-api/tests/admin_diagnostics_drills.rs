//! Comprehensive simulation drills for Phase 3.5 Admin Diagnostics, Self-Healing Watchdog,
//! Cluster Topology, Disaster Recovery, and Audit Querying (`FR-ADM-001`, `FR-HOST-002`, `FR-HOST-003`).

#![forbid(unsafe_code)]

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;
use umh_api::{build_router, AppState};
use umh_core::diagnostics::{
    ClusterLink, ClusterNodeDescriptor, ConnectionTier, NodeHealthState, NodeRole,
};
use umh_crypto::audit::{AuditActor, AuditClientContext, AuditEventType, AuditOutcome};
use umh_identity::AccountRole;

async fn send_request(
    app: &Router,
    method: &str,
    uri: &str,
    json_body: Option<Value>,
    token: Option<&str>,
) -> (StatusCode, Value, Option<String>) {
    let mut builder = Request::builder().method(method).uri(uri);

    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }

    let body = if let Some(b) = json_body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Body::from(serde_json::to_vec(&b).unwrap())
    } else {
        Body::empty()
    };

    let req = builder.body(body).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let content_type = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let bytes = res.into_body().collect().await.unwrap().to_bytes();

    let json: Value = if content_type.as_deref().unwrap_or("").contains("csv") {
        Value::String(String::from_utf8_lossy(&bytes).to_string())
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };

    (status, json, content_type)
}

fn create_auth_token(state: &AppState, username: &str, role: AccountRole) -> String {
    let acc = state
        .account_manager
        .create_account(username, "SuperSecurePass123!", role)
        .expect("account created");

    let pair = state
        .session_token_manager
        .create_session(&acc.id, None, "dev_test_device", role)
        .expect("session created");

    pair.access_token
}

#[tokio::test]
async fn test_admin_diagnostics_dashboard_endpoint() {
    let state = AppState::test_state();
    let app = build_router(state.clone());
    let token = create_auth_token(&state, "admin_diag", AccountRole::HostAdmin);

    let (status, body, _) = send_request(
        &app,
        "GET",
        "/api/v1/admin/diagnostics/dashboard",
        None,
        Some(&token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["system"]["overall_status"], "Healthy");
    assert!(body["system"]["components"].is_array());
    assert_eq!(body["cluster"]["local_node_id"], state.device_id());
    assert!(body["storage_governance"].is_object());
}

#[tokio::test]
async fn test_admin_cluster_topology_endpoint() {
    let state = AppState::test_state();
    let app = build_router(state.clone());
    let token = create_auth_token(&state, "admin_topo", AccountRole::HostAdmin);

    // Enroll peer nodes in cluster aggregator
    state
        .diagnostics
        .register_cluster_node(ClusterNodeDescriptor {
            node_id: "peer_nas_1".to_string(),
            display_name: "Backup NAS".to_string(),
            role: NodeRole::StorageNode,
            public_key_hex: "deadbeef".to_string(),
            ip_addresses: vec!["192.168.1.100".to_string()],
            version: "0.1.0".to_string(),
            last_seen_epoch_ms: 1700000000000,
            heartbeat_interval_ms: 5000,
            state: NodeHealthState::Online,
            active_transfers: 0,
            storage_used_bytes: 1_000_000,
            storage_total_bytes: 5_000_000,
        });

    state.diagnostics.record_cluster_link(ClusterLink {
        from_node_id: state.device_id(),
        to_node_id: "peer_nas_1".to_string(),
        tier: ConnectionTier::LanDirect,
        latency_ms: 1.2,
        jitter_ms: 0.1,
        packet_loss_pct: 0.0,
        bandwidth_estimate_mbps: 1000.0,
        is_encrypted: true,
    });

    let (status, body, _) = send_request(
        &app,
        "GET",
        "/api/v1/admin/diagnostics/cluster/topology",
        None,
        Some(&token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert!(!body["nodes"].as_array().unwrap().is_empty());
    assert_eq!(body["links"].as_array().unwrap().len(), 1);
    assert_eq!(body["average_latency_ms"], 1.2);
}

#[tokio::test]
async fn test_watchdog_manual_sweep_endpoint_with_interventions() {
    let state = AppState::test_state();
    let app = build_router(state.clone());
    let token = create_auth_token(&state, "super_watchdog", AccountRole::SuperAdmin);

    // Record a stalled transcode session (> 30s timeout)
    state
        .diagnostics
        .record_transcode_heartbeat("sess_stalled_101", 1000, 50 * 1024 * 1024);

    let (status, body, _) = send_request(
        &app,
        "POST",
        "/api/v1/admin/diagnostics/watchdog/run",
        Some(serde_json::json!({
            "sweep_label": "drill_test_sweep"
        })),
        Some(&token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "Intervened");
    assert_eq!(body["interventions"].as_array().unwrap().len(), 1);
    assert_eq!(body["total_bytes_reclaimed"], 50 * 1024 * 1024);
}

#[tokio::test]
async fn test_disaster_recovery_backup_and_restore_cycle() {
    let state = AppState::test_state();
    let app = build_router(state.clone());
    let token = create_auth_token(&state, "super_dr", AccountRole::SuperAdmin);

    // 1. Create disaster recovery backup
    let (status_create, body_create, _) = send_request(
        &app,
        "POST",
        "/api/v1/admin/diagnostics/backup/create",
        Some(serde_json::json!({
            "notes": "Pre-upgrade automated drill snapshot"
        })),
        Some(&token),
    )
    .await;

    assert_eq!(status_create, StatusCode::OK);
    let bundle_hex = body_create["bundle_hex"].as_str().unwrap().to_string();
    assert!(!bundle_hex.is_empty());
    assert_eq!(body_create["artifacts"].as_array().unwrap().len(), 3);

    // 2. Restore/Verify valid backup bundle
    let (status_restore, body_restore, _) = send_request(
        &app,
        "POST",
        "/api/v1/admin/diagnostics/backup/restore",
        Some(serde_json::json!({
            "bundle_hex": bundle_hex,
            "dry_run": true
        })),
        Some(&token),
    )
    .await;

    assert_eq!(status_restore, StatusCode::OK);
    assert_eq!(body_restore["is_valid"], true);
    assert_eq!(body_restore["artifacts_found"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn test_disaster_recovery_corrupted_bundle_rejected() {
    let state = AppState::test_state();
    let app = build_router(state.clone());
    let token = create_auth_token(&state, "super_dr_corrupt", AccountRole::SuperAdmin);

    // 1. Create valid backup
    let (_, body_create, _) = send_request(
        &app,
        "POST",
        "/api/v1/admin/diagnostics/backup/create",
        Some(serde_json::json!({})),
        Some(&token),
    )
    .await;

    let valid_hex = body_create["bundle_hex"].as_str().unwrap().to_string();

    // 2. Corrupt trailing bytes in hex
    let mut corrupt_hex = valid_hex;
    let len = corrupt_hex.len();
    corrupt_hex.replace_range(len - 4..len, "ffff");

    // 3. Attempt restore with corrupted bundle
    let (status, body, _) = send_request(
        &app,
        "POST",
        "/api/v1/admin/diagnostics/backup/restore",
        Some(serde_json::json!({
            "bundle_hex": corrupt_hex
        })),
        Some(&token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["is_valid"], false);
    assert!(body["failure_reason"]
        .as_str()
        .unwrap()
        .contains("checksum mismatch"));
}

#[tokio::test]
async fn test_audit_search_json_and_csv_export() {
    let state = AppState::test_state();
    let app = build_router(state.clone());
    let token = create_auth_token(&state, "admin_audit", AccountRole::HostAdmin);

    // Append sample records to audit chain
    {
        let mut lock = state.audit_chain.write().unwrap();
        lock.append(
            1700000000000,
            AuditActor::Account {
                account_id: "test_acc".to_string(),
                profile_id: None,
            },
            AuditEventType::AuthLoginSuccess,
            "urn:umh:auth:login",
            AuditClientContext {
                client_ip: "127.0.0.1".to_string(),
                device_fingerprint: None,
                connection_tier: "LanDirect".to_string(),
            },
            AuditOutcome::Success,
            "{\"source\":\"web\"}",
        );
        lock.append(
            1700000001000,
            AuditActor::System,
            AuditEventType::StorageRootEnrolled,
            "urn:umh:storage:root:1",
            AuditClientContext {
                client_ip: "127.0.0.1".to_string(),
                device_fingerprint: None,
                connection_tier: "Loopback".to_string(),
            },
            AuditOutcome::Success,
            "{\"path\":\"/mnt/media\"}",
        );
    }

    // 1. JSON search query
    let (status_json, body_json, content_type_json) = send_request(
        &app,
        "GET",
        "/api/v1/admin/diagnostics/audit/search?event_type=AuthLoginSuccess",
        None,
        Some(&token),
    )
    .await;

    assert_eq!(status_json, StatusCode::OK);
    assert!(content_type_json.unwrap().contains("application/json"));
    assert_eq!(body_json["total_matching"], 1);
    assert_eq!(body_json["records"][0]["event_type"], "AuthLoginSuccess");

    // 2. CSV compliance export
    let (status_csv, body_csv, content_type_csv) = send_request(
        &app,
        "GET",
        "/api/v1/admin/diagnostics/audit/search?format=csv",
        None,
        Some(&token),
    )
    .await;

    assert_eq!(status_csv, StatusCode::OK);
    assert!(content_type_csv.unwrap().contains("text/csv"));
    let csv_text = body_csv.as_str().unwrap();
    assert!(csv_text.starts_with("sequence_number,timestamp_utc_ms"));
    assert!(csv_text.contains("AuthLoginSuccess"));
    assert!(csv_text.contains("StorageRootEnrolled"));
}
