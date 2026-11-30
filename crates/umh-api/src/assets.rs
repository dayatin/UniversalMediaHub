//! Embedded static web asset serving for the SvelteKit SPA (`FR-HOST-001`, `FR-CLI-004`).

#![forbid(unsafe_code)]

use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

/// Embedded static assets from the pre-rendered SvelteKit SPA build.
#[derive(RustEmbed)]
#[folder = "../../apps/web/build/"]
pub struct WebAssets;

/// Fallback HTML response when the embedded asset folder is empty or index.html is missing.
const FALLBACK_HTML: &str = r#"<!doctype html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <title>Universal Media Hub</title>
    <style>
        body { background: #090d16; color: #f3f4f6; font-family: sans-serif; display: flex; align-items: center; justify-content: center; height: 100vh; margin: 0; }
        .box { text-align: center; border: 1px solid #1f293d; padding: 2rem; border-radius: 1rem; background: #111827; }
        h1 { margin-bottom: 0.5rem; color: #3b82f6; }
    </style>
</head>
<body>
    <div class="box">
        <h1>Universal Media Hub (UMH)</h1>
        <p>Host API Daemon is active. Web SPA assets are loading.</p>
    </div>
</body>
</html>"#;

/// Serves an embedded static asset or falls back to SPA `index.html`.
pub async fn static_asset_handler(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');

    // 1. If path points to API, return 404 JSON instead of index.html
    if path.starts_with("api/") || path.starts_with("health") {
        let err_json = serde_json::json!({
            "error": {
                "code": "NOT_FOUND",
                "message": "Requested API endpoint not found",
                "details": null
            }
        });
        return (
            StatusCode::NOT_FOUND,
            [(header::CONTENT_TYPE, "application/json")],
            err_json.to_string(),
        )
            .into_response();
    }

    // 2. Normalize root or empty path to "index.html"
    let file_path = if path.is_empty() { "index.html" } else { path };

    // 3. Try to fetch direct asset from embedded bundle
    if let Some(file) = WebAssets::get(file_path) {
        return build_asset_response(file_path, &file.data);
    }

    // 4. If path has no file extension (e.g. /media, /storage, /files, /admin), SPA routing applies: serve index.html
    let is_spa_route = !file_path.contains('.') || file_path.ends_with(".html");
    if is_spa_route {
        if let Some(index) = WebAssets::get("index.html") {
            return build_asset_response("index.html", &index.data);
        }
        // Fallback placeholder if build directory was empty
        return (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            FALLBACK_HTML,
        )
            .into_response();
    }

    // 5. Missing static asset with extension (e.g. 404 image/script)
    (StatusCode::NOT_FOUND, "Static asset not found").into_response()
}

/// Constructs a static HTTP response with appropriate MIME type and caching headers.
fn build_asset_response(path: &str, data: &[u8]) -> Response {
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let mut headers = HeaderMap::new();

    if let Ok(val) = HeaderValue::from_str(mime.as_ref()) {
        headers.insert(header::CONTENT_TYPE, val);
    }

    // Aggressive immutable caching for hashed chunks; revalidate for HTML
    if path.starts_with("_app/immutable/") {
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
    } else {
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=0, must-revalidate"),
        );
    }

    (StatusCode::OK, headers, data.to_vec()).into_response()
}
