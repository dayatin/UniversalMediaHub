//! Integration test suite for Storage Governance REST API endpoints (`FR-STR-001`, `FR-STR-005`, `FR-STR-007`).

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::Value;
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
async fn test_governance_dashboard_and_dedup_stats_endpoints() {
    let state = AppState::test_state();
    let app = build_router(state.clone());
    let token = create_auth_token(&state, "admin_user", AccountRole::SuperAdmin);

    // 1. GET /api/v1/storage/governance/dashboard
    let (status, body) = send_request(
        &app,
        "GET",
        "/api/v1/storage/governance/dashboard",
        None,
        Some(&token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["active_playback_sessions"], 0);
    assert_eq!(body["is_throttled"], false);
    assert!(body["scrub_progress"].is_object());
    assert!(body["dedup_statistics"].is_object());

    // 2. GET /api/v1/storage/governance/dedup/stats
    let (d_status, d_body) = send_request(
        &app,
        "GET",
        "/api/v1/storage/governance/dedup/stats",
        None,
        Some(&token),
    )
    .await;

    assert_eq!(d_status, StatusCode::OK);
    assert_eq!(d_body["total_scanned_files"], 0);
    assert_eq!(d_body["unique_blobs"], 0);
    assert_eq!(d_body["bytes_saved"], 0);

    // 3. GET /api/v1/storage/governance/scrub/status
    let (s_status, s_body) = send_request(
        &app,
        "GET",
        "/api/v1/storage/governance/scrub/status",
        None,
        Some(&token),
    )
    .await;

    assert_eq!(s_status, StatusCode::OK);
    assert_eq!(s_body["is_running"], false);

    // 4. POST /api/v1/storage/governance/scrub/cancel
    let (c_status, c_body) = send_request(
        &app,
        "POST",
        "/api/v1/storage/governance/scrub/cancel",
        None,
        Some(&token),
    )
    .await;

    assert_eq!(c_status, StatusCode::OK);
    assert_eq!(c_body["cancelled"], true);
}
