//! Integration tests for Axum API server architecture, routing framework, and state (`FR-HOST-001`, `FR-HOST-003`, `NFR-PERF-001`).

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use std::time::Duration;
use tokio::sync::oneshot;
use tower::ServiceExt;
use umh_api::{
    build_router, ApiError, ApiErrorResponse, ApiServer, AppState, HealthStatusResponse,
    PingResponse, SystemInfoResponse,
};
use umh_core::error::UMHError;

#[tokio::test]
async fn test_server_binding_and_ephemeral_port() {
    let state = AppState::test_state();
    let server = ApiServer::new(state);

    let (listener, local_addr) = server.bind().await.unwrap();
    assert_ne!(local_addr.port(), 0);
    assert_eq!(local_addr.ip().to_string(), "127.0.0.1");

    // Close listener cleanly
    drop(listener);
}

#[tokio::test]
async fn test_health_endpoint_response() {
    let state = AppState::test_state();
    let app = build_router(state);

    // Test root /health
    let req = Request::builder()
        .uri("/health")
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let body = res.into_body().collect().await.unwrap().to_bytes();
    let health: HealthStatusResponse = serde_json::from_slice(&body).unwrap();
    assert_eq!(health.status, "healthy");
    assert_eq!(health.node_role, "Hybrid");
    assert!(health.visual_fingerprint.starts_with("UMH-DEV-"));
    assert_eq!(health.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(health.database, "disconnected"); // In-memory test state without DB

    // Test nested /api/v1/health
    let req_v1 = Request::builder()
        .uri("/api/v1/health")
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res_v1 = app.oneshot(req_v1).await.unwrap();
    assert_eq!(res_v1.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_system_info_endpoint() {
    let state = AppState::test_state();
    let app = build_router(state);

    let req = Request::builder()
        .uri("/api/v1/system/info")
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let body = res.into_body().collect().await.unwrap().to_bytes();
    let info: SystemInfoResponse = serde_json::from_slice(&body).unwrap();
    assert_eq!(info.name, "Universal Media Hub (UMH)");
    assert_eq!(info.node_role, "Hybrid");
    assert_eq!(info.max_memory_mb, 1536); // NFR-RES-001
    assert_eq!(info.max_scratch_gb, 4); // NFR-RES-004
    assert!(info.capabilities.direct_play);
    assert!(info.capabilities.hls_streaming);
    assert!(info.capabilities.storage_studio);
}

#[tokio::test]
async fn test_system_ping_endpoint_latency() {
    let state = AppState::test_state();
    let app = build_router(state);

    let start = std::time::Instant::now();
    let req = Request::builder()
        .uri("/api/v1/system/ping")
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    let elapsed = start.elapsed();

    assert_eq!(res.status(), StatusCode::OK);
    assert!(
        elapsed < Duration::from_millis(50),
        "Ping took {:?}, exceeding 50ms SLA",
        elapsed
    );

    let body = res.into_body().collect().await.unwrap().to_bytes();
    let ping: PingResponse = serde_json::from_slice(&body).unwrap();
    assert!(ping.pong);
    assert!(ping.timestamp_ms > 0);
}

#[tokio::test]
async fn test_not_found_fallback_handler() {
    let state = AppState::test_state();
    let app = build_router(state);

    let req = Request::builder()
        .uri("/api/v1/invalid/unknown/route")
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    let body = res.into_body().collect().await.unwrap().to_bytes();
    let err: ApiErrorResponse = serde_json::from_slice(&body).unwrap();
    assert_eq!(err.error.code, "NOT_FOUND");
    assert_eq!(err.error.status, 404);
}

#[tokio::test]
async fn test_graceful_shutdown_execution() {
    let state = AppState::test_state();
    let server = ApiServer::new(state);

    let (listener, local_addr) = server.bind().await.unwrap();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    // Spawn server in background
    let server_task = tokio::spawn(async move {
        server
            .serve_on_listener(listener, async {
                shutdown_rx.await.ok();
            })
            .await
    });

    // Verify server accepts connections
    let stream = tokio::net::TcpStream::connect(local_addr).await;
    assert!(stream.is_ok());

    // Send shutdown signal
    let start_shutdown = std::time::Instant::now();
    shutdown_tx.send(()).unwrap();

    // Await server shutdown completion
    let result = server_task.await.unwrap();
    let elapsed = start_shutdown.elapsed();

    assert!(result.is_ok());
    assert!(
        elapsed < Duration::from_secs(5),
        "Graceful shutdown took {:?}, exceeding 5s SLA",
        elapsed
    );
}

#[tokio::test]
async fn test_api_error_response_conversions() {
    use axum::response::IntoResponse;

    // Path traversal error mapping -> 403 Forbidden per NFR-SEC-001
    let traversal = UMHError::PathTraversalAttempt {
        attempted_path: "/etc/passwd".to_string(),
    };
    let api_err = ApiError::from(traversal);
    let res = api_err.into_response();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // Not found error mapping
    let not_found = UMHError::NotFound("Movie not found".to_string());
    let res2 = ApiError::from(not_found).into_response();
    assert_eq!(res2.status(), StatusCode::NOT_FOUND);

    // Read only error mapping
    let ro = UMHError::HardwareReadOnlyViolation;
    let res3 = ApiError::from(ro).into_response();
    assert_eq!(res3.status(), StatusCode::FORBIDDEN);
}
