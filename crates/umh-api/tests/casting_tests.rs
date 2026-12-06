//! Integration test suite for LAN Cast Discovery, Playback Handover & Remote Control endpoints (`FR-NET-003`, `FR-CAST-001`, `FR-CAST-002`).

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use umh_api::{build_router, ws::WsEventPayload, AppState};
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
        .create_session(&acc.id, None, "test_cast_device", role)
        .expect("session created");

    pair.access_token
}

#[tokio::test]
async fn cast_endpoints_require_authentication_and_support_manual_lifecycle() {
    let state = AppState::test_state();
    let app = build_router(state.clone());

    // 1. Unauthenticated requests must be rejected
    let (status, _) = send_request(&app, "GET", "/api/v1/cast/targets", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let token = create_auth_token(&state, "cast_tester", AccountRole::SuperAdmin);

    // 2. Empty list initially
    let (status, list_body) =
        send_request(&app, "GET", "/api/v1/cast/targets", None, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list_body.as_array().unwrap().len(), 0);

    // 3. Invalid manual target fails cleanly with 400
    let (status, _) = send_request(
        &app,
        "POST",
        "/api/v1/cast/targets",
        Some(json!({
            "name": "   ",
            "host": "192.168.1.90",
            "protocol": "chromecast"
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // 4. Register manual Android TV target
    let (status, created) = send_request(
        &app,
        "POST",
        "/api/v1/cast/targets",
        Some(json!({
            "name": "Living Room Google TV",
            "host": "192.168.1.90",
            "port": 8009,
            "protocol": "android_tv",
            "model": "Google TV Streamer 4K"
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["name"], "Living Room Google TV");
    assert_eq!(created["protocol"], "android_tv");
    assert_eq!(created["port"], 8009);
    assert_eq!(created["discovery_source"], "manual");
    let target_id = created["id"].as_str().unwrap().to_string();

    // 5. Bounded LAN scan preserves manual targets and reports scanned protocols
    let (status, scan_res) = send_request(
        &app,
        "POST",
        "/api/v1/cast/discover",
        Some(json!({ "timeout_ms": 150 })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let protocols = scan_res["scanned_protocols"].as_array().unwrap();
    assert!(protocols.iter().any(|p| p == "ssdp_mediarenderer"));
    assert!(protocols.iter().any(|p| p == "mdns_chromecast"));
    assert!(scan_res["targets"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["id"] == target_id));

    // 6. Delete manual target and confirm 404 on second delete
    let (status, del_res) = send_request(
        &app,
        "DELETE",
        &format!("/api/v1/cast/targets/{target_id}"),
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(del_res["removed"], true);

    let (status, _) = send_request(
        &app,
        "DELETE",
        &format!("/api/v1/cast/targets/{target_id}"),
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn cast_playback_handover_control_and_ws_sync_lifecycle() {
    let state = AppState::test_state();
    let app = build_router(state.clone());
    let token = create_auth_token(&state, "cast_controller", AccountRole::SuperAdmin);

    let mut ws_rx = state.ws_hub.subscribe_events();

    // 1. Register a manual target
    let (status, target) = send_request(
        &app,
        "POST",
        "/api/v1/cast/targets",
        Some(json!({
            "name": "Theater Google TV",
            "host": "192.168.1.91",
            "port": 6466,
            "protocol": "android_tv",
            "model": "Google TV 4K"
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let target_id = target["id"].as_str().unwrap().to_string();

    // 2. Handover playback at 125.5 seconds
    let (status, session) = send_request(
        &app,
        "POST",
        "/api/v1/cast/handover",
        Some(json!({
            "target_id": target_id,
            "media_id": "ben10_ep1",
            "version_id": "v_1080p",
            "title": "Ben 10 — Episode 1",
            "subtitle": "Season 4 • Episode 1",
            "position_secs": 125.5,
            "duration_secs": 1350.0,
            "host_base_url": "http://192.168.1.50:8080",
            "auto_play": true
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let cast_session_id = session["cast_session_id"].as_str().unwrap().to_string();
    assert_eq!(session["playback_state"], "Playing");
    assert_eq!(session["position_secs"], 125.5);
    assert!(session["stream_url"]
        .as_str()
        .unwrap()
        .contains("http://192.168.1.50:8080/api/v1/streaming/direct/ben10_ep1/v_1080p?token="));

    // Verify WebSocket broadcast event was emitted on cast:<target_id>
    let handover_evt = ws_rx.recv().await.expect("WS handover broadcast");
    assert_eq!(handover_evt.topic, format!("cast:{target_id}"));
    match handover_evt.payload {
        WsEventPayload::CastSessionState(p) => {
            assert_eq!(p.cast_session_id, cast_session_id);
            assert_eq!(p.playback_state, "Playing");
        }
        other => panic!("Unexpected WS event: {other:?}"),
    }

    // 3. Pause + Seek + Volume control commands
    let (status, paused) = send_request(
        &app,
        "POST",
        &format!("/api/v1/cast/sessions/{cast_session_id}/control"),
        Some(json!({ "command": "toggle_play_pause" })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(paused["playback_state"], "Paused");

    let (status, seeked) = send_request(
        &app,
        "POST",
        &format!("/api/v1/cast/sessions/{cast_session_id}/control"),
        Some(json!({ "command": "seek", "position_secs": 420.0 })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(seeked["position_secs"], 420.0);

    let (status, vol) = send_request(
        &app,
        "POST",
        &format!("/api/v1/cast/sessions/{cast_session_id}/control"),
        Some(json!({ "command": "set_volume", "volume": 0.65 })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(vol["volume"], 0.65);

    // 4. List active sessions shows 1 active session
    let (status, active_list) =
        send_request(&app, "GET", "/api/v1/cast/sessions", None, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(active_list.as_array().unwrap().len(), 1);

    // 5. Stop remote cast session & verify cleanup
    let (status, stopped) = send_request(
        &app,
        "DELETE",
        &format!("/api/v1/cast/sessions/{cast_session_id}"),
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stopped["playback_state"], "Stopped");

    let (status, after_stop) =
        send_request(&app, "GET", "/api/v1/cast/sessions", None, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(after_stop.as_array().unwrap().is_empty());
}
