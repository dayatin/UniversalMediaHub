//! Integration test suite for Storage Studio REST API endpoints (`FR-STR-001`, `FR-STR-002`, `FR-STR-005`, `FR-STR-007`, `FR-IAM-008`).

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::Value;
use std::fs;
use tower::ServiceExt;
use umh_api::{build_router, AppState};
use umh_identity::AccountRole;

async fn send_request(
    app: &Router,
    method: &str,
    uri: &str,
    json_body: Option<Value>,
    token: Option<&str>,
) -> (StatusCode, Value) {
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
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let json: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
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
async fn test_storage_root_enrollment_and_rbac() {
    let state = AppState::test_state();
    let admin_token = create_auth_token(&state, "admin_user", AccountRole::SuperAdmin);
    let standard_token = create_auth_token(&state, "standard_user", AccountRole::StandardUser);

    let app = build_router(state);

    let temp_dir = std::env::temp_dir().join(format!("umh_api_storage_{}", std::process::id()));
    let _ = fs::create_dir_all(&temp_dir);

    let enroll_payload = serde_json::json!({
        "name": "Main Media Vault",
        "path": temp_dir.to_string_lossy().to_string(),
        "storage_class": "FastNvme",
        "access_mode": "ReadWrite",
        "quota_bytes": 500000000,
        "versioning_enabled": true
    });

    // 1. Unauthenticated request -> 401 Unauthorized
    let (status, _) = send_request(
        &app,
        "POST",
        "/api/v1/storage/roots",
        Some(enroll_payload.clone()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // 2. Standard user (non-admin) request -> 403 Forbidden (`FR-IAM-008`)
    let (status, err_body) = send_request(
        &app,
        "POST",
        "/api/v1/storage/roots",
        Some(enroll_payload.clone()),
        Some(&standard_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(err_body["error"]["code"], "INSUFFICIENT_PERMISSIONS");

    // 3. Admin request -> 201 Created
    let (status, view) = send_request(
        &app,
        "POST",
        "/api/v1/storage/roots",
        Some(enroll_payload),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(view["name"], "Main Media Vault");
    assert_eq!(view["storage_class"], "FastNvme");
    assert_eq!(view["access_mode"], "ReadWrite");
    assert_eq!(view["status"], "Active");
    assert_eq!(view["quota_bytes"], 500000000);
    assert_eq!(view["versioning_enabled"], true);

    // Cleanup
    let _ = fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_storage_root_containment_and_rejections() {
    let state = AppState::test_state();
    let admin_token = create_auth_token(&state, "admin_containment", AccountRole::SuperAdmin);
    let app = build_router(state);

    // 1. Enrolling non-existent directory -> 404
    let (status, _) = send_request(
        &app,
        "POST",
        "/api/v1/storage/roots",
        Some(serde_json::json!({
            "name": "Nonexistent Directory",
            "path": "C:\\nonexistent_storage_path_12345"
        })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // 2. Enrolling forbidden system path (`FR-STR-001`, `NFR-SEC-001`)
    #[cfg(windows)]
    let forbidden_path = "C:\\Windows";
    #[cfg(not(windows))]
    let forbidden_path = "/etc";

    let (status, _) = send_request(
        &app,
        "POST",
        "/api/v1/storage/roots",
        Some(serde_json::json!({
            "name": "System Root",
            "path": forbidden_path
        })),
        Some(&admin_token),
    )
    .await;
    assert!(status == StatusCode::FORBIDDEN || status == StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_storage_root_list_get_and_telemetry() {
    let state = AppState::test_state();
    let admin_token = create_auth_token(&state, "admin_telemetry", AccountRole::SuperAdmin);
    let app = build_router(state);

    let dir1 = std::env::temp_dir().join(format!("umh_root_list_1_{}", std::process::id()));
    let dir2 = std::env::temp_dir().join(format!("umh_root_list_2_{}", std::process::id()));
    let _ = fs::create_dir_all(&dir1);
    let _ = fs::create_dir_all(&dir2);

    // Enroll Root 1
    let (_, r1) = send_request(
        &app,
        "POST",
        "/api/v1/storage/roots",
        Some(serde_json::json!({
            "name": "Media Vault 1",
            "path": dir1.to_string_lossy().to_string(),
            "quota_bytes": 100000000
        })),
        Some(&admin_token),
    )
    .await;
    let r1_id = r1["root_id"].as_str().unwrap();

    // Enroll Root 2
    let (_, r2) = send_request(
        &app,
        "POST",
        "/api/v1/storage/roots",
        Some(serde_json::json!({
            "name": "Media Vault 2",
            "path": dir2.to_string_lossy().to_string(),
            "access_mode": "ReadOnly",
            "quota_bytes": 200000000
        })),
        Some(&admin_token),
    )
    .await;
    let _r2_id = r2["root_id"].as_str().unwrap();

    // 1. List roots
    let (status, list) = send_request(
        &app,
        "GET",
        "/api/v1/storage/roots",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let roots_arr = list.as_array().unwrap();
    assert_eq!(roots_arr.len(), 2);

    // 2. Get single root by ID
    let (status, fetched) = send_request(
        &app,
        "GET",
        &format!("/api/v1/storage/roots/{r1_id}"),
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched["name"], "Media Vault 1");

    // 3. System-wide telemetry (`FR-STR-002`, `FR-ADM-002`)
    let (status, telem) = send_request(
        &app,
        "GET",
        "/api/v1/storage/telemetry",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(telem["total_roots"], 2);
    assert_eq!(telem["active_roots"], 2);
    assert_eq!(telem["read_only_roots"], 1);
    assert_eq!(telem["total_capacity_bytes"], 300000000);

    // Cleanup
    let _ = fs::remove_dir_all(&dir1);
    let _ = fs::remove_dir_all(&dir2);
}

#[tokio::test]
async fn test_update_and_unmount_root() {
    let state = AppState::test_state();
    let admin_token = create_auth_token(&state, "admin_update", AccountRole::SuperAdmin);
    let app = build_router(state);

    let temp_dir = std::env::temp_dir().join(format!("umh_root_update_{}", std::process::id()));
    let _ = fs::create_dir_all(&temp_dir);

    let (_, enrolled) = send_request(
        &app,
        "POST",
        "/api/v1/storage/roots",
        Some(serde_json::json!({
            "name": "Original Name",
            "path": temp_dir.to_string_lossy().to_string(),
            "access_mode": "ReadWrite"
        })),
        Some(&admin_token),
    )
    .await;
    let root_id = enrolled["root_id"].as_str().unwrap();

    // 1. Update root access_mode to ReadOnly (Physical Root Ceiling: `FR-STR-005`)
    let (status, updated) = send_request(
        &app,
        "PUT",
        &format!("/api/v1/storage/roots/{root_id}"),
        Some(serde_json::json!({
            "name": "Updated Name",
            "access_mode": "ReadOnly",
            "versioning_enabled": true
        })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["name"], "Updated Name");
    assert_eq!(updated["access_mode"], "ReadOnly");
    assert_eq!(updated["versioning_enabled"], true);

    // 2. Probe root
    let (status, probe) = send_request(
        &app,
        "POST",
        &format!("/api/v1/storage/roots/{root_id}/probe"),
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(probe["accessible"], true);
    assert_eq!(probe["status"], "Active");

    // 3. Unmount root
    let (status, unmount_res) = send_request(
        &app,
        "DELETE",
        &format!("/api/v1/storage/roots/{root_id}"),
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unmount_res["unmounted"], true);

    // 4. Verify 404 after unmount
    let (status, _) = send_request(
        &app,
        "GET",
        &format!("/api/v1/storage/roots/{root_id}"),
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Cleanup
    let _ = fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_real_os_disk_capacity_probe_reports_volume_space() {
    let temp_dir = std::env::temp_dir().join("umh_os_disk_cap_test");
    let _ = fs::create_dir_all(&temp_dir);

    let probed = umh_storage::StorageStudioManager::probe_os_disk_capacity(&temp_dir);
    assert!(
        probed.is_some(),
        "Expected real OS disk capacity probe to return volume size on host"
    );
    let (total_bytes, avail_bytes) = probed.unwrap();
    assert!(total_bytes > 0);
    assert!(avail_bytes <= total_bytes);

    let _ = fs::remove_dir_all(&temp_dir);
}
