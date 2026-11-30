//! Integration tests for `umh-sdk` against a live local API server loopback.

#![forbid(unsafe_code)]

use tokio::net::TcpListener;
use umh_api::{build_router, AppState};
use umh_sdk::UmhClient;

#[tokio::test]
async fn test_sdk_health_and_system_endpoints() {
    let state = AppState::test_state();
    let app = build_router(state);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    // Spawn test Axum server
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let client = UmhClient::new(&format!("http://{addr}")).unwrap();

    // 1. Health endpoint
    let health = client.health().await.expect("health succeeds");
    assert_eq!(health.status, "healthy");
    assert!(!health.node_id.is_empty());

    // 2. Liveness probe
    let liveness = client.liveness().await.expect("liveness succeeds");
    assert_eq!(liveness.status, "alive");

    // 3. Readiness probe
    let readiness = client.readiness().await.expect("readiness succeeds");
    assert!(readiness.ready);

    // 4. Prometheus metrics
    let metrics = client.metrics().await.expect("metrics succeeds");
    assert!(metrics.contains("umh_build_info"));
    assert!(metrics.contains("umh_process_uptime_seconds"));

    // 5. System info
    let info = client.system_info().await.expect("system info succeeds");
    assert_eq!(info.name, "Universal Media Hub (UMH)");
    assert_eq!(info.version, env!("CARGO_PKG_VERSION"));

    // 6. Ping probe
    let ping = client.ping().await.expect("ping succeeds");
    assert!(ping.pong);
}
