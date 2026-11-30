//! Zero-Trust Security & Fuzzing Final Verification Drills.
//!
//! Governed by: NFR-SEC-001, NFR-SEC-002, NFR-SEC-003, FR-IAM-006, FR-FIL-008, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use tower::ServiceExt;
use umh_api::{build_router, AppState};
use umh_identity::AccountRole;
use umh_storage::{manager::EnrollRootRequest, StorageAccessMode, StorageClass};

static SEC_DIR_COUNTER: AtomicUsize = AtomicUsize::new(1);

fn unique_temp_dir() -> PathBuf {
    let id = SEC_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("umh_sec_drill_{}_{}", std::process::id(), id));
    let _ = fs::create_dir_all(&path);
    path
}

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

async fn send_raw_bytes(
    app: &Router,
    method: &str,
    uri: &str,
    raw_bytes: Vec<u8>,
    content_type: &str,
    token: Option<&str>,
) -> StatusCode {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, content_type);

    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }

    let req = builder.body(Body::from(raw_bytes)).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    res.status()
}

fn create_auth_token(
    state: &AppState,
    username: &str,
    role: AccountRole,
    device_id: &str,
) -> (String, String) {
    let acc = state
        .account_manager
        .create_account(username, "SuperSecureSec123!", role)
        .expect("account created");

    let pair = state
        .session_token_manager
        .create_session(&acc.id, None, device_id, role)
        .expect("session created");

    (acc.id, pair.access_token)
}

#[tokio::test]
async fn drill_1_path_traversal_rejection_matrix() {
    let state = AppState::test_state();
    let app = build_router(state.clone());

    let (_admin_id, admin_token) = create_auth_token(
        &state,
        "traversal_admin",
        AccountRole::SuperAdmin,
        "dev_admin",
    );

    let root_path = unique_temp_dir();
    fs::write(root_path.join("legit.txt"), b"Safe file content").unwrap();

    let root_meta = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                path: root_path.to_string_lossy().to_string(),
                name: "TraversalSecRoot".to_string(),
                storage_class: Some(StorageClass::FastNvme),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "host_local",
        )
        .await
        .expect("Root enrolled");

    let attack_vectors = [
        "../etc/passwd",
        "/../../windows",
        "nested/../../secret.key",
        "....//....//config.toml",
        "/etc/passwd",
        "C:\\Windows\\System32\\cmd.exe",
    ];

    for vector in attack_vectors {
        let uri = format!(
            "/api/v1/files/browse?root_id={}&path={}",
            root_meta.root_id, vector
        );
        let (status, body) = send_request(&app, "GET", &uri, None, Some(&admin_token)).await;

        assert_ne!(
            status,
            StatusCode::OK,
            "Attack vector '{vector}' succeeded with 200 OK unexpectedly"
        );
        assert!(
            status.is_client_error() || status == StatusCode::INTERNAL_SERVER_ERROR,
            "Vector '{vector}' returned unexpected status {status}: {body:?}"
        );
    }

    let _ = fs::remove_dir_all(root_path);
}

#[tokio::test]
async fn drill_2_rbac_deny_by_default_hierarchy() {
    let state = AppState::test_state();
    let app = build_router(state.clone());

    let (_guest_id, guest_token) =
        create_auth_token(&state, "sec_guest", AccountRole::GuestUser, "dev_guest");
    let (_user_id, user_token) =
        create_auth_token(&state, "sec_user", AccountRole::StandardUser, "dev_user");
    let (_admin_id, admin_token) =
        create_auth_token(&state, "sec_admin", AccountRole::SuperAdmin, "dev_admin");

    // 1. Unauthenticated access to admin endpoints -> 401 Unauthorized
    let (status1, _) = send_request(&app, "GET", "/api/v1/admin/dashboard", None, None).await;
    assert_eq!(status1, StatusCode::UNAUTHORIZED);

    // 2. GuestUser access to admin endpoints -> 403 Forbidden
    let (status2, _) = send_request(
        &app,
        "GET",
        "/api/v1/admin/dashboard",
        None,
        Some(&guest_token),
    )
    .await;
    assert_eq!(status2, StatusCode::FORBIDDEN);

    // 3. StandardUser access to admin endpoints -> 403 Forbidden
    let (status3, _) = send_request(
        &app,
        "GET",
        "/api/v1/admin/dashboard",
        None,
        Some(&user_token),
    )
    .await;
    assert_eq!(status3, StatusCode::FORBIDDEN);

    // 4. SuperAdmin access to admin endpoints -> 200 OK
    let (status4, _) = send_request(
        &app,
        "GET",
        "/api/v1/admin/dashboard",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status4, StatusCode::OK);
}

#[tokio::test]
async fn drill_3_instant_revocation_token_cascade() {
    let state = AppState::test_state();
    let app = build_router(state.clone());

    let (admin_id, admin_token) = create_auth_token(
        &state,
        "revocation_admin",
        AccountRole::SuperAdmin,
        "dev_admin",
    );

    // Pre-revocation: Endpoint allows access
    let (pre_status, _) = send_request(
        &app,
        "GET",
        "/api/v1/admin/dashboard",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(pre_status, StatusCode::OK);

    // Instant revocation: Revoke all sessions for this account
    state
        .session_token_manager
        .revoke_account(&admin_id)
        .expect("Revocation succeeded");

    // Post-revocation: Immediate 401 Unauthorized
    let (post_status, post_body) = send_request(
        &app,
        "GET",
        "/api/v1/admin/dashboard",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(post_status, StatusCode::UNAUTHORIZED);
    assert_eq!(post_body["error"]["code"], "TOKEN_REVOKED");
}

#[tokio::test]
async fn drill_4_forged_and_tampered_token_rejection() {
    let state = AppState::test_state();
    let app = build_router(state.clone());

    let (_admin_id, valid_token) = create_auth_token(
        &state,
        "forge_target",
        AccountRole::SuperAdmin,
        "dev_target",
    );

    let tampered_sig = format!("{valid_token}_tampered");
    let tampered_vectors = [
        "totally_not_a_valid_jwt_token",
        &tampered_sig,
        "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.e30.tampered_signature",
        "",
        "Bearer ",
    ];

    for forged in tampered_vectors {
        let (status, _) =
            send_request(&app, "GET", "/api/v1/admin/dashboard", None, Some(forged)).await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "Forged token '{forged}' should return 401 Unauthorized"
        );
    }
}

#[tokio::test]
async fn drill_5_fuzz_malformed_payload_and_oversized_frame_resilience() {
    let state = AppState::test_state();
    let app = build_router(state.clone());

    let (_admin_id, admin_token) =
        create_auth_token(&state, "fuzz_admin", AccountRole::SuperAdmin, "dev_admin");

    // 1. Non-UTF8 arbitrary binary payload to JSON endpoint
    let raw_garbage = vec![0xFF, 0xFE, 0xFD, 0x00, 0x12, 0x34, 0x56];
    let status_garbage = send_raw_bytes(
        &app,
        "POST",
        "/api/v1/auth/login",
        raw_garbage,
        "application/json",
        None,
    )
    .await;
    assert!(
        status_garbage == StatusCode::BAD_REQUEST
            || status_garbage == StatusCode::UNPROCESSABLE_ENTITY,
        "Raw garbage returned {status_garbage}"
    );

    // 2. Deeply nested JSON bomb
    let mut nested_json = String::new();
    for _ in 0..100 {
        nested_json.push_str("{\"nested\":");
    }
    nested_json.push_str("\"val\"");
    for _ in 0..100 {
        nested_json.push('}');
    }

    let status_nested = send_raw_bytes(
        &app,
        "POST",
        "/api/v1/auth/login",
        nested_json.into_bytes(),
        "application/json",
        None,
    )
    .await;
    assert!(
        status_nested == StatusCode::BAD_REQUEST
            || status_nested == StatusCode::UNPROCESSABLE_ENTITY,
        "Deeply nested JSON returned {status_nested}"
    );

    // 3. Oversized payload (10 MB payload to auth endpoint)
    let oversized = vec![b'A'; 10 * 1024 * 1024];
    let status_oversized = send_raw_bytes(
        &app,
        "POST",
        "/api/v1/auth/login",
        oversized,
        "application/json",
        None,
    )
    .await;
    assert!(
        status_oversized == StatusCode::PAYLOAD_TOO_LARGE
            || status_oversized == StatusCode::BAD_REQUEST
            || status_oversized == StatusCode::UNPROCESSABLE_ENTITY,
        "Oversized payload returned {status_oversized}"
    );

    // 4. Server health check after fuzzing barrage remains operational
    let (health_status, health_body) =
        send_request(&app, "GET", "/api/v1/health", None, Some(&admin_token)).await;
    assert_eq!(health_status, StatusCode::OK);
    assert_eq!(health_body["status"], "healthy");
}
