//! System diagnostic information and fast latency ping handlers (`FR-HOST-001`, `FR-NET-001`, `NFR-PERF-001`).

#![forbid(unsafe_code)]

use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

/// High-level platform capabilities report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemCapabilities {
    /// Whether Direct Play is enabled.
    pub direct_play: bool,
    /// Whether RFC 8216 HLS streaming is available.
    pub hls_streaming: bool,
    /// Whether Universal Storage Studio VFS is initialized.
    pub storage_studio: bool,
    /// Whether local-first AI subsystem is active.
    pub local_ai: bool,
    /// Whether encrypted relay forwarding daemon is enabled.
    pub relay_forwarding: bool,
}

fn default_release_version() -> String {
    std::env::var("UMH_RELEASE_VERSION")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "1.0.0".to_string())
}

/// Comprehensive system diagnostic report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemInfoResponse {
    /// Product name label.
    pub name: String,
    /// Semantic crate version (`CARGO_PKG_VERSION`).
    pub version: String,
    /// Product release version displayed by clients (`UMH_RELEASE_VERSION` or `"1.0.0"`).
    #[serde(default = "default_release_version")]
    pub release_version: String,
    /// Target operating system.
    pub os: String,
    /// Target CPU architecture.
    pub arch: String,
    /// Node role (`PrimaryHub`, `StorageNode`, `Hybrid`).
    pub node_role: String,
    /// Host RAM budget ceiling in MB.
    pub max_memory_mb: usize,
    /// Transcode scratch disk quota ceiling in GB.
    pub max_scratch_gb: usize,
    /// Process uptime in seconds.
    pub uptime_secs: u64,
    /// Platform capabilities summary.
    pub capabilities: SystemCapabilities,
}

/// Ping response for Happy Eyeballs network probing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PingResponse {
    /// True if server is responsive.
    pub pong: bool,
    /// Current UTC timestamp in milliseconds.
    pub timestamp_ms: u64,
}

/// Handler for `/api/v1/system/info`.
pub async fn system_info_handler(State(state): State<AppState>) -> impl IntoResponse {
    let capabilities = SystemCapabilities {
        direct_play: true,
        hls_streaming: true,
        storage_studio: true,
        local_ai: state.ai_manager.is_some(),
        relay_forwarding: false,
    };

    let response = SystemInfoResponse {
        name: "Universal Media Hub (UMH)".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        release_version: default_release_version(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        node_role: state.node_role().as_str().to_string(),
        max_memory_mb: 1536, // 1.5 GB per NFR-RES-001
        max_scratch_gb: 4,   // 4 GB per NFR-RES-004
        uptime_secs: state.uptime_secs(),
        capabilities,
    };

    (StatusCode::OK, Json(response))
}

/// Handler for `/api/v1/system/ping`.
pub async fn ping_handler() -> impl IntoResponse {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;

    (
        StatusCode::OK,
        Json(PingResponse {
            pong: true,
            timestamp_ms: now,
        }),
    )
}

/// Builds the system routes sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/system/info", get(system_info_handler))
        .route("/system/ping", get(ping_handler))
}
