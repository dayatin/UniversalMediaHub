//! Production Operations, Monitoring, Health Probes & Security Simulation Drills.
//!
//! Governed by: FR-HOST-001, FR-HOST-002, FR-NET-001, NFR-SEC-001, NFR-PERF-001, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

use axum::{
    body::Body,
    http::{header, HeaderMap, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::Value;
use std::time::Duration;
use tower::ServiceExt;
use umh_api::{build_router, AppState, PROMETHEUS_CONTENT_TYPE};
use umh_networking::relay::{
    RelayClusterMember, RelayClusterPool, RelayHealthStatus, RelayRoutingStrategy,
};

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
async fn drill_1_prometheus_metrics_format_and_gauges() {
    let state = AppState::test_state();
    let app = build_router(state);

    // 1. Check root /metrics
    let (status, headers, bytes) = send_raw_request(&app, "GET", "/metrics").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap().to_str().unwrap(),
        PROMETHEUS_CONTENT_TYPE
    );

    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("# HELP umh_build_info"));
    assert!(text.contains("# TYPE umh_build_info gauge"));
    assert!(text.contains("umh_build_info{version=\""));
    assert!(text.contains("umh_process_uptime_seconds"));
    assert!(text.contains("umh_database_connected"));
    assert!(text.contains("umh_system_health"));
    assert!(text.contains("umh_subsystem_health{component=\"cpu\"}"));
    assert!(text.contains("umh_subsystem_health{component=\"memory\"}"));
    assert!(text.contains("umh_cluster_nodes_total"));
    assert!(text.contains("umh_storage_governance_total_bytes"));
    assert!(text.contains("umh_storage_governance_dedup_ratio"));

    // 2. Check /api/v1/metrics
    let (v1_status, v1_headers, v1_bytes) = send_raw_request(&app, "GET", "/api/v1/metrics").await;
    assert_eq!(v1_status, StatusCode::OK);
    assert_eq!(
        v1_headers
            .get(header::CONTENT_TYPE)
            .unwrap()
            .to_str()
            .unwrap(),
        PROMETHEUS_CONTENT_TYPE
    );
    let v1_text = String::from_utf8(v1_bytes).unwrap();
    assert!(v1_text.contains("umh_process_uptime_seconds"));
}

#[tokio::test]
async fn drill_2_liveness_probe_response() {
    let state = AppState::test_state();
    let app = build_router(state.clone());

    // Top-level liveness
    let (status, _, bytes) = send_raw_request(&app, "GET", "/health/liveness").await;
    assert_eq!(status, StatusCode::OK);
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["status"], "alive");
    assert_eq!(body["node_id"], state.device_id());
    assert!(body["timestamp_ms"].as_u64().unwrap() > 0);

    // API v1 nested liveness
    let (v1_status, _, v1_bytes) = send_raw_request(&app, "GET", "/api/v1/health/liveness").await;
    assert_eq!(v1_status, StatusCode::OK);
    let v1_body: Value = serde_json::from_slice(&v1_bytes).unwrap();
    assert_eq!(v1_body["status"], "alive");
}

#[tokio::test]
async fn drill_3_readiness_probe_nominal() {
    let state = AppState::test_state();
    let app = build_router(state.clone());

    // Top-level readiness
    let (status, _, bytes) = send_raw_request(&app, "GET", "/health/readiness").await;
    assert_eq!(status, StatusCode::OK);
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["status"], "ready");
    assert_eq!(body["ready"], true);
    assert_eq!(body["role"], state.node_role().as_str());
    assert_eq!(body["checks"]["scratch_disk"], "healthy");
    assert_eq!(body["checks"]["system"], "healthy");
    assert!(body["failure_reasons"].as_array().unwrap().is_empty());

    // API v1 nested readiness
    let (v1_status, _, v1_bytes) = send_raw_request(&app, "GET", "/api/v1/health/readiness").await;
    assert_eq!(v1_status, StatusCode::OK);
    let v1_body: Value = serde_json::from_slice(&v1_bytes).unwrap();
    assert_eq!(v1_body["ready"], true);
}

#[tokio::test]
async fn drill_4_security_hardening_headers() {
    let state = AppState::test_state();
    let app = build_router(state);

    let endpoints = [
        "/health",
        "/health/liveness",
        "/health/readiness",
        "/metrics",
        "/api/v1/system/ping",
        "/api/v1/system/info",
    ];

    for ep in endpoints {
        let (status, headers, _) = send_raw_request(&app, "GET", ep).await;
        assert_eq!(status, StatusCode::OK, "Failed for endpoint {ep}");

        assert_eq!(
            headers
                .get("x-content-type-options")
                .unwrap()
                .to_str()
                .unwrap(),
            "nosniff",
            "Missing X-Content-Type-Options on {ep}"
        );
        assert_eq!(
            headers.get("x-frame-options").unwrap().to_str().unwrap(),
            "SAMEORIGIN",
            "Missing X-Frame-Options on {ep}"
        );
        assert_eq!(
            headers.get("referrer-policy").unwrap().to_str().unwrap(),
            "strict-origin-when-cross-origin",
            "Missing Referrer-Policy on {ep}"
        );
        assert_eq!(
            headers.get("permissions-policy").unwrap().to_str().unwrap(),
            "geolocation=(), microphone=(), camera=()",
            "Missing Permissions-Policy on {ep}"
        );
        assert!(
            headers
                .get("strict-transport-security")
                .unwrap()
                .to_str()
                .unwrap()
                .contains("max-age=63072000"),
            "Missing HSTS on {ep}"
        );
    }
}

#[test]
fn drill_5_relay_cluster_failover_and_scoring() {
    let mut pool = RelayClusterPool::new(RelayRoutingStrategy::LowestLatency);

    let relay_primary = RelayClusterMember::new(
        "relay-us-east",
        "127.0.0.1:9090".parse().unwrap(),
        "127.0.0.1:9091".parse().unwrap(),
        100,
        1000,
    );
    let mut relay_backup = RelayClusterMember::new(
        "relay-eu-central",
        "127.0.0.1:9092".parse().unwrap(),
        "127.0.0.1:9093".parse().unwrap(),
        50,
        1000,
    );
    relay_backup.last_rtt = Duration::from_millis(35); // 35ms vs 50ms default

    pool.add_relay(relay_primary);
    pool.add_relay(relay_backup);

    assert_eq!(pool.total_count(), 2);
    assert_eq!(pool.routable_count(), 2);

    // Initial best candidate is faster relay-eu-central
    let best = pool.select_best_relay().unwrap();
    assert_eq!(best.relay_id, "relay-eu-central");

    // Failover picks the secondary candidate
    let failover = pool.select_failover_relay("relay-eu-central").unwrap();
    assert_eq!(failover.relay_id, "relay-us-east");

    // Simulate primary relay network drop: 3 failed probes trip circuit breaker
    pool.record_probe("relay-eu-central", Duration::from_millis(1000), false);
    pool.record_probe("relay-eu-central", Duration::from_millis(1000), false);
    pool.record_probe("relay-eu-central", Duration::from_millis(1000), false);

    assert_eq!(pool.routable_count(), 1);
    let active = pool.select_best_relay().unwrap();
    assert_eq!(active.relay_id, "relay-us-east");
    assert_eq!(active.status, RelayHealthStatus::Healthy);
}

#[tokio::test]
async fn drill_6_disaster_recovery_bundle_lifecycle() {
    let state = AppState::test_state();

    // 1. Create a disaster recovery bundle via diagnostics coordinator
    let artifacts = [
        (
            "database/umh.db",
            b"SQLite format 3\0test_database_bytes".as_slice(),
        ),
        (
            "identity/device.key",
            b"test_private_identity_key_32bytes!!".as_slice(),
        ),
    ];

    let bundle_bytes = state
        .diagnostics
        .create_backup(
            "bundle-prod-001",
            &state.device_id(),
            env!("CARGO_PKG_VERSION"),
            &artifacts,
            1_770_000_000_000,
        )
        .expect("Backup creation succeeded");

    // Verify container layout
    assert!(bundle_bytes.len() > 44);
    assert_eq!(&bundle_bytes[0..8], b"UMHBACK1");

    // 2. Verify backup integrity
    let report = state
        .diagnostics
        .verify_backup(&bundle_bytes)
        .expect("Backup verification succeeded");

    assert!(report.is_valid);
    assert_eq!(report.artifacts_found.len(), 2);
    assert_eq!(report.software_version, env!("CARGO_PKG_VERSION"));
}
