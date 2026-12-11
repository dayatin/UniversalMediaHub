//! Master router assembly, route registration, and middleware configuration (`FR-HOST-001`, `NFR-SEC-001`).

#![forbid(unsafe_code)]

use crate::middleware::error::ApiErrorResponse;
use crate::routes::{
    admin, ai, auth, casting, collections, docs, federation, files, health, media, metrics,
    pairing, photos_ops, relay, remote_access, shares, storage, streaming, sync, system,
};
use crate::state::AppState;
use axum::http::{header, Method};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use std::time::Duration;
use tower_http::cors::{Any, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

/// Master fallback handler for unmatched endpoints (404 Not Found).
async fn not_found_handler() -> impl IntoResponse {
    ApiErrorResponse::not_found("Requested API endpoint not found")
}

/// Appends `Access-Control-Allow-Private-Network: true` on permitted CORS preflights
/// so Chromium browsers on public HTTPS origins (e.g. Cloudflare Pages) can reach
/// Tailscale (`100.64.0.0/10`) or LAN (`192.168.x.x` / `127.0.0.1`) Hub endpoints.
async fn private_network_access_middleware(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let wants_private_network = req
        .headers()
        .get("access-control-request-private-network")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("true"));

    let mut response = next.run(req).await;
    if wants_private_network
        && response
            .headers()
            .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
    {
        response.headers_mut().insert(
            header::HeaderName::from_static("access-control-allow-private-network"),
            header::HeaderValue::from_static("true"),
        );
    }
    response
}

/// Injects enterprise security hardening response headers across all HTTP endpoints (`NFR-SEC-001`).
async fn security_headers_middleware(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let mut response = next.run(req).await;
    let headers = response.headers_mut();

    headers.insert(
        header::HeaderName::from_static("x-content-type-options"),
        header::HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::HeaderName::from_static("x-frame-options"),
        header::HeaderValue::from_static("SAMEORIGIN"),
    );
    headers.insert(
        header::HeaderName::from_static("referrer-policy"),
        header::HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        header::HeaderValue::from_static("geolocation=(), microphone=(), camera=()"),
    );
    headers.insert(
        header::HeaderName::from_static("strict-transport-security"),
        header::HeaderValue::from_static("max-age=63072000; includeSubDomains; preload"),
    );
    headers.insert(
        header::HeaderName::from_static("content-security-policy"),
        header::HeaderValue::from_static(
            "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; frame-src 'self' blob:; object-src 'self' blob:; connect-src 'self' ws: wss: http: https:; font-src 'self' data:; frame-ancestors 'self'; base-uri 'self'",
        ),
    );

    response
}

/// Builds and configures the master Axum application router with all routes and middlewares.
pub fn build_router(state: AppState) -> Router {
    // 1. Configure CORS (supports runtime Cloudflare Pages & custom web origins + Range media playback)
    let dynamic_origins = state.allowed_web_origins.clone();
    let wildcard_star = state
        .config
        .cors_allowed_origins
        .iter()
        .any(|origin| origin == "*");

    let cors = if wildcard_star {
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers([
                header::AUTHORIZATION,
                header::CONTENT_TYPE,
                header::ACCEPT,
                header::RANGE,
            ])
            .expose_headers([
                header::CONTENT_RANGE,
                header::ACCEPT_RANGES,
                header::CONTENT_LENGTH,
            ])
    } else {
        CorsLayer::new()
            .allow_origin(tower_http::cors::AllowOrigin::predicate(
                move |origin, _parts| {
                    let Ok(origin_str) = origin.to_str() else {
                        return false;
                    };
                    let guard = dynamic_origins.read().unwrap_or_else(|p| p.into_inner());
                    remote_access::is_web_origin_permitted(origin_str, &guard)
                },
            ))
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers([
                header::AUTHORIZATION,
                header::CONTENT_TYPE,
                header::ACCEPT,
                header::RANGE,
            ])
            .expose_headers([
                header::CONTENT_RANGE,
                header::ACCEPT_RANGES,
                header::CONTENT_LENGTH,
            ])
            .allow_credentials(true)
    };

    // 2. Build API v1 sub-router
    // Streaming and large file transfer routes are kept free of the short RPC timeout layer
    // so multi-gigabyte downloads and feature-length streams are not aborted mid-playback.
    let timeout_layer = TimeoutLayer::with_status_code(
        axum::http::StatusCode::REQUEST_TIMEOUT,
        Duration::from_secs(state.config.request_timeout_secs),
    );

    let standard_api = Router::new()
        .merge(health::router())
        .merge(system::router())
        .merge(auth::router())
        .merge(storage::router())
        .merge(media::router())
        .merge(collections::router())
        .merge(photos_ops::standard_router())
        .merge(shares::standard_router())
        .merge(federation::standard_router())
        .merge(relay::router())
        .merge(remote_access::router())
        .merge(ai::router())
        .merge(pairing::router())
        .merge(casting::router())
        .merge(metrics::router())
        .nest(
            "/admin",
            admin::router().merge(remote_access::admin_router()),
        )
        .layer(timeout_layer);

    let api_v1 = Router::new()
        .merge(standard_api)
        .merge(streaming::router())
        .merge(files::router())
        .merge(sync::router())
        .merge(photos_ops::streaming_router())
        .merge(shares::streaming_router())
        .merge(federation::streaming_router())
        .merge(crate::ws::router())
        .fallback(not_found_handler);

    // 3. Assemble root router
    Router::new()
        // Top-level health and observability probes (for load balancers & prometheus scrapers)
        .route("/health", get(health::health_handler))
        .route("/health/liveness", get(health::liveness_handler))
        .route("/health/readiness", get(health::readiness_handler))
        .route("/metrics", get(metrics::metrics_handler))
        .route("/s/{token}/download", get(shares::download_public_share))
        .merge(docs::router())
        .nest("/api/v1", api_v1)
        .fallback(crate::assets::static_asset_handler)
        // Middlewares applied from inside out (later `.layer(...)` wraps earlier ones)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::telemetry::http_telemetry_middleware,
        ))
        .layer(axum::middleware::from_fn(security_headers_middleware))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .layer(axum::middleware::from_fn(private_network_access_middleware))
        .layer(RequestBodyLimitLayer::new(
            state.config.max_request_body_bytes,
        ))
        .with_state(state)
}
