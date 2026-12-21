//! Integration tests for `/api/v1/network/diagnostics` and `/api/v1/network/probe`
//! including roaming promotion (`Subphase 2.1.3`, `GAP-03`).

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tower::ServiceExt;
use umh_api::{build_router, ApiServerConfig, AppState};
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_identity::AccountRole;
use umh_networking::TransportCandidate;

#[tokio::test]
async fn network_diagnostics_and_roaming_promotion_probe_end_to_end() {
    let state = AppState::new(
        ApiServerConfig::default(),
        DeviceIdentityKeypair::generate(),
        None,
    );
    let user = state
        .account_manager
        .create_account("net_user", "StrongNetPass!123", AccountRole::StandardUser)
        .expect("create user");
    let token = state
        .session_token_manager
        .create_session(&user.id, None, state.device_id(), user.role)
        .expect("issue token")
        .access_token;

    let app = build_router(state);

    // 1. Initial GET /api/v1/network/diagnostics before any probe
    let init_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/network/diagnostics")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("build diag req"),
        )
        .await
        .expect("exec diag req");
    assert_eq!(init_res.status(), StatusCode::OK);
    let init_json: Value = serde_json::from_slice(
        &init_res
            .into_body()
            .collect()
            .await
            .expect("collect init diag")
            .to_bytes(),
    )
    .expect("parse init diag");
    assert!(init_json["visual_fingerprint"]
        .as_str()
        .unwrap_or("")
        .starts_with("UMH-DEV-"));
    assert!(init_json["last_diagnostics"].is_null());

    // 2. First probe: only BlindRelay listener is reachable -> fallback_used = true
    let relay_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind relay");
    let relay_addr = relay_listener.local_addr().expect("relay addr");
    let relay_task = tokio::spawn(async move {
        let _ = relay_listener.accept().await;
    });

    let probe1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/network/probe")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "candidates": [
                            TransportCandidate::blind_relay(relay_addr.to_string(), Some(relay_addr))
                        ]
                    })
                    .to_string(),
                ))
                .expect("build probe1"),
        )
        .await
        .expect("exec probe1");
    let _ = relay_task.await;
    assert_eq!(probe1.status(), StatusCode::OK);
    let p1_json: Value = serde_json::from_slice(
        &probe1
            .into_body()
            .collect()
            .await
            .expect("collect p1")
            .to_bytes(),
    )
    .expect("parse p1");
    assert_eq!(p1_json["diagnostics"]["active_tier"], "blind_relay");
    assert_eq!(p1_json["diagnostics"]["fallback_used"], true);

    // 3. Roaming Cellular -> Wi-Fi: Direct LAN becomes reachable -> promoted = true
    let lan_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind lan");
    let lan_addr = lan_listener.local_addr().expect("lan addr");
    let lan_task = tokio::spawn(async move {
        let _ = lan_listener.accept().await;
    });

    let probe2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/network/probe")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "roaming_event": "cellular_to_wifi",
                        "candidates": [
                            TransportCandidate::lan(lan_addr)
                        ]
                    })
                    .to_string(),
                ))
                .expect("build probe2"),
        )
        .await
        .expect("exec probe2");
    let _ = lan_task.await;
    assert_eq!(probe2.status(), StatusCode::OK);
    let p2_json: Value = serde_json::from_slice(
        &probe2
            .into_body()
            .collect()
            .await
            .expect("collect p2")
            .to_bytes(),
    )
    .expect("parse p2");
    assert_eq!(p2_json["roaming"]["previous_tier"], "blind_relay");
    assert_eq!(p2_json["roaming"]["new_tier"], "direct_lan");
    assert_eq!(p2_json["roaming"]["promoted"], true);
    assert_eq!(p2_json["roaming"]["degraded"], false);

    // 4. Subsequent GET /api/v1/network/diagnostics reflects updated active_tier
    let final_diag = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/network/diagnostics")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("build final diag"),
        )
        .await
        .expect("exec final diag");
    assert_eq!(final_diag.status(), StatusCode::OK);
    let final_json: Value = serde_json::from_slice(
        &final_diag
            .into_body()
            .collect()
            .await
            .expect("collect final diag")
            .to_bytes(),
    )
    .expect("parse final diag");
    assert_eq!(final_json["last_diagnostics"]["active_tier"], "direct_lan");
}
