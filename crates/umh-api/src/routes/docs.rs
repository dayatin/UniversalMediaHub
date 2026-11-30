//! Interactive API documentation explorer and OpenAPI 3.1 schema serving (`FR-ADM-001`, `ADR-001`).
//!
//! Provides:
//! - `GET /api/openapi.json`: Static OpenAPI 3.1 specification.
//! - `GET /docs`: Interactive API reference viewer powered by Scalar.

#![forbid(unsafe_code)]

use crate::state::AppState;
use axum::http::header::CONTENT_TYPE;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse};
use axum::routing::get;
use axum::Router;

/// Raw OpenAPI 3.1 specification JSON embedded at compile time.
pub const OPENAPI_JSON: &str = include_str!("../../../../docs/api/openapi.json");

/// Standalone HTML page rendering the interactive API explorer.
pub const SCALAR_DOCS_HTML: &str = r#"<!doctype html>
<html lang="en">
  <head>
    <title>Universal Media Hub (UMH) API Documentation</title>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <meta name="description" content="Interactive API documentation for Universal Media Hub." />
    <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
    <style>
      body {
        margin: 0;
        padding: 0;
        background-color: #0b0f19;
        font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif;
      }
      #fallback {
        color: #94a3b8;
        padding: 40px;
        text-align: center;
      }
      a {
        color: #38bdf8;
        text-decoration: none;
      }
    </style>
  </head>
  <body>
    <noscript>
      <div id="fallback">
        <h2>Universal Media Hub API Reference</h2>
        <p>JavaScript is required to render the interactive API explorer.</p>
        <p>You can download the raw OpenAPI specification: <a href="/api/openapi.json">/api/openapi.json</a></p>
      </div>
    </noscript>
    <script
      id="api-reference"
      data-url="/api/openapi.json"
      data-configuration='{"theme":"purple","layout":"modern","hideModels":false}'
      src="https://cdn.jsdelivr.net/npm/@scalar/api-reference"></script>
  </body>
</html>
"#;

/// Handler serving OpenAPI 3.1 JSON specification.
pub async fn openapi_spec_handler() -> impl IntoResponse {
    (
        StatusCode::OK,
        [(CONTENT_TYPE, "application/json; charset=utf-8")],
        OPENAPI_JSON,
    )
}

/// Handler serving the interactive API documentation page.
pub async fn docs_page_handler() -> impl IntoResponse {
    Html(SCALAR_DOCS_HTML)
}

/// Builds the documentation routes.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/docs", get(docs_page_handler))
        .route("/api/docs", get(docs_page_handler))
        .route("/api/openapi.json", get(openapi_spec_handler))
}
