//! Integration tests for embedded SvelteKit web assets and SPA routing (`FR-HOST-001`, `FR-CLI-004`, `NFR-PERF-007`).

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;
use umh_api::{build_router, AppState, WebAssets};

#[tokio::test]
async fn test_web_assets_direct_lookup() {
    let index_file = WebAssets::get("index.html");
    assert!(
        index_file.is_some(),
        "index.html must be present in embedded WebAssets"
    );
    let file = index_file.unwrap();
    assert!(
        !file.data.is_empty(),
        "index.html must have non-empty content"
    );
    let html_str = String::from_utf8_lossy(&file.data);
    assert!(
        html_str.contains("Universal Media Hub"),
        "index.html must contain Universal Media Hub branding"
    );
}

#[tokio::test]
async fn test_embedded_web_assets_root_serves_index_html() {
    let state = AppState::test_state();
    let app = build_router(state);

    let req = Request::builder()
        .uri("/")
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let content_type = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    assert!(
        content_type.starts_with("text/html"),
        "Root must serve text/html, got: {}",
        content_type
    );

    let body = res.into_body().collect().await.unwrap().to_bytes();
    let html_str = String::from_utf8_lossy(&body);
    assert!(html_str.contains("Universal Media Hub"));
}

#[tokio::test]
async fn test_spa_client_routing_fallback_serves_index_html() {
    let state = AppState::test_state();

    let client_routes = ["/media", "/storage", "/files", "/settings", "/dashboard"];

    for route in client_routes {
        let app = build_router(state.clone());
        let req = Request::builder()
            .uri(route)
            .method("GET")
            .body(Body::empty())
            .unwrap();

        let res = app.oneshot(req).await.unwrap();
        assert_eq!(
            res.status(),
            StatusCode::OK,
            "Client route {} must return 200 OK for SPA",
            route
        );

        let content_type = res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        assert!(
            content_type.starts_with("text/html"),
            "Client route {} must serve text/html",
            route
        );

        let body = res.into_body().collect().await.unwrap().to_bytes();
        let html_str = String::from_utf8_lossy(&body);
        assert!(
            html_str.contains("Universal Media Hub"),
            "Client route {} must serve the SvelteKit index.html",
            route
        );
    }
}

#[tokio::test]
async fn test_api_unmatched_route_returns_404_json_not_html() {
    let state = AppState::test_state();
    let app = build_router(state);

    let req = Request::builder()
        .uri("/api/v1/nonexistent_action_endpoint")
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    let content_type = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    assert!(
        content_type.starts_with("application/json"),
        "API 404 must return application/json, got: {}",
        content_type
    );

    let body = res.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["error"]["code"], "NOT_FOUND");
}

#[tokio::test]
async fn test_static_asset_robots_txt() {
    let state = AppState::test_state();
    let app = build_router(state);

    let req = Request::builder()
        .uri("/robots.txt")
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let content_type = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    assert!(
        content_type.starts_with("text/plain"),
        "robots.txt must return text/plain, got: {}",
        content_type
    );
}
