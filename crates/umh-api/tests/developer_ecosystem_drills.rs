//! Developer Ecosystem, Public API, OpenAPI 3.1 & SDK Integration Drills.
//!
//! Governed by: FR-HOST-001, FR-HOST-002, NFR-SEC-001, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

use axum::{
    body::Body,
    http::{header, HeaderMap, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::net::SocketAddr;
use tower::ServiceExt;
use umh_api::{build_router, AppState};
use umh_pdk::types::{NotificationSeverity, ScrapeMediaType};
use umh_plugins::manifest::PluginManifest;
use umh_sdk::client::UmhClient;

async fn send_raw_request(
    app: &Router,
    method: &str,
    uri: &str,
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = res.into_body().collect().await.unwrap().to_bytes().to_vec();

    (status, headers, bytes)
}

#[tokio::test]
async fn drill_1_openapi_spec_endpoint_validation() {
    let state = AppState::test_state();
    let app = build_router(state);

    let (status, headers, bytes) = send_raw_request(&app, "GET", "/api/openapi.json").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap().to_str().unwrap(),
        "application/json; charset=utf-8"
    );

    let spec: Value = serde_json::from_slice(&bytes).expect("Valid JSON OpenAPI spec");
    assert_eq!(spec["openapi"], "3.1.0");
    assert_eq!(spec["info"]["title"], "Universal Media Hub (UMH) REST API");
    assert_eq!(spec["info"]["version"], "0.1.0");

    let paths = spec["paths"].as_object().expect("Paths object");
    assert!(paths.contains_key("/health"));
    assert!(paths.contains_key("/metrics"));
    assert!(paths.contains_key("/api/v1/system/info"));
    assert!(paths.contains_key("/api/v1/auth/login"));
    assert!(paths.contains_key("/api/v1/media/movies"));
    assert!(paths.contains_key("/api/v1/media/series"));
    assert!(paths.contains_key("/api/v1/files/browse"));
    assert!(paths.contains_key("/api/v1/admin/diagnostics/dashboard"));
}

#[tokio::test]
async fn drill_2_interactive_docs_scalar_rendering() {
    let state = AppState::test_state();
    let app = build_router(state);

    // 1. Verify root /docs
    let (status, headers, bytes) = send_raw_request(&app, "GET", "/docs").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap().to_str().unwrap(),
        "text/html; charset=utf-8"
    );

    let html = String::from_utf8(bytes).expect("Valid UTF-8 HTML");
    assert!(html.contains("<title>Universal Media Hub (UMH) API Documentation</title>"));
    assert!(html.contains("@scalar/api-reference"));
    assert!(html.contains("data-url=\"/api/openapi.json\""));

    // 2. Verify alias /api/docs
    let (status2, _, bytes2) = send_raw_request(&app, "GET", "/api/docs").await;
    assert_eq!(status2, StatusCode::OK);
    let html2 = String::from_utf8(bytes2).expect("Valid UTF-8 HTML");
    assert!(html2.contains("@scalar/api-reference"));
}

#[tokio::test]
async fn drill_3_rust_sdk_live_server_interaction() {
    let state = AppState::test_state();
    let app = build_router(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("Bind ephemeral port");
    let addr: SocketAddr = listener.local_addr().expect("Local socket address");

    // Spawn server in background
    tokio::spawn(async move {
        axum::serve(listener, app)
            .await
            .expect("Server runs cleanly");
    });

    let client = UmhClient::new(&format!("http://{addr}")).expect("Construct SDK client");

    // 1. Test ping
    let ping = client.ping().await.expect("Ping succeeds");
    assert!(ping.pong);
    assert!(ping.timestamp_ms > 0);

    // 2. Test health
    let health = client.health().await.expect("Health succeeds");
    assert_eq!(health.status, "healthy");
    assert_eq!(health.version, "0.1.0");

    // 3. Test system info
    let info = client.system_info().await.expect("System info succeeds");
    assert_eq!(info.node_role, "Hybrid");
    assert_eq!(info.version, "0.1.0");
}

#[tokio::test]
async fn drill_4_wasm_pdk_plugin_manifest_and_types() {
    // 1. Verify PDK types serialization
    let pdk_req = umh_pdk::types::ScrapeRequest {
        query: "Inception".to_string(),
        year: Some(2010),
        media_type: ScrapeMediaType::Movie,
        external_ids: std::collections::HashMap::new(),
    };
    let json_bytes = serde_json::to_vec(&pdk_req).expect("PDK req serializes");

    // Deserialize as Host ABI struct from umh_plugins
    let host_req: umh_plugins::abi::ScrapeRequest =
        serde_json::from_slice(&json_bytes).expect("Host ABI deserializes PDK bytes");
    assert_eq!(host_req.query, "Inception");
    assert_eq!(host_req.year, Some(2010));

    // 2. Verify PDK event serialization
    let event = umh_pdk::types::NotificationEvent {
        event_type: "device.paired".to_string(),
        title: "New Device Connected".to_string(),
        message: "Living Room Apple TV paired".to_string(),
        timestamp_sec: 1735000000,
        severity: NotificationSeverity::Info,
        details: std::collections::HashMap::new(),
    };
    let evt_bytes = serde_json::to_vec(&event).expect("Event serializes");
    let host_evt: umh_plugins::abi::NotificationEvent =
        serde_json::from_slice(&evt_bytes).expect("Host ABI deserializes event");
    assert_eq!(host_evt.event_type, "device.paired");
    assert_eq!(host_evt.title, "New Device Connected");

    // 3. Verify sample plugin manifest
    let manifest_str = include_str!("../../../templates/wasm-plugin/plugin.manifest.json");
    let manifest: PluginManifest =
        serde_json::from_str(manifest_str).expect("Sample manifest parses into PluginManifest");
    assert_eq!(manifest.id, "org.example.scraper.sample");
    assert!(manifest.validate().is_ok());
    assert_eq!(manifest.capabilities.len(), 3);
}

#[tokio::test]
async fn drill_5_developer_cli_token_generation_fingerprint() {
    let mut random_bytes = [0xabu8; 32];
    random_bytes[0] = 0x42;
    random_bytes[31] = 0x99;

    let hex_token = hex::encode(random_bytes);
    let token = format!("umh_pat_{hex_token}");
    assert!(token.starts_with("umh_pat_"));
    assert_eq!(token.len(), 8 + 64);

    let fingerprint = hex::encode(Sha256::digest(token.as_bytes()));
    assert_eq!(fingerprint.len(), 64);

    // Verify determinism of fingerprint
    let fingerprint_again = hex::encode(Sha256::digest(token.as_bytes()));
    assert_eq!(fingerprint, fingerprint_again);
}
