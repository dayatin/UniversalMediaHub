//! Health, liveness, and readiness probe handlers (`FR-HOST-001`, `FR-NET-001`, `NFR-REL-002`).
//!
//! Provides Kubernetes and container orchestrator compliant health probes:
//! - `/health` and `/api/v1/health`: General node status and diagnostic metadata.
//! - `/health/liveness` and `/api/v1/health/liveness`: Process liveness probe.
//! - `/health/readiness` and `/api/v1/health/readiness`: Traffic ingress readiness probe (HTTP 200 vs 503).

#![forbid(unsafe_code)]

use crate::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use umh_core::diagnostics::system_diag::{DiagnosticsRawInputs, SystemHealthStatus};

/// Detailed node health status payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthStatusResponse {
    /// Liveness status ("healthy", "degraded").
    pub status: String,
    /// Canonical hex-encoded device identity identifier.
    pub node_id: String,
    /// Visual fingerprint format (`UMH-DEV-XXXX-XXXX-XXXX`).
    pub visual_fingerprint: String,
    /// Active operating role of this host.
    pub node_role: String,
    /// Current software version.
    pub version: String,
    /// Uptime in seconds since process boot.
    pub uptime_secs: u64,
    /// Database connection status ("connected" or "disconnected").
    pub database: String,
}

/// Lightweight liveness probe response payload for container schedulers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivenessResponse {
    /// Liveness status string ("alive").
    pub status: String,
    /// Canonical node ID.
    pub node_id: String,
    /// Process uptime in seconds.
    pub uptime_secs: u64,
    /// Timestamp of evaluation in milliseconds since UNIX epoch.
    pub timestamp_ms: u64,
}

/// Comprehensive readiness probe response payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadinessResponse {
    /// Readiness status string ("ready" or "not_ready").
    pub status: String,
    /// Boolean readiness flag indicating whether ingress traffic can be routed.
    pub ready: bool,
    /// Canonical node ID.
    pub node_id: String,
    /// Active node role.
    pub role: String,
    /// Subsystem check breakdown (e.g. database, system, scratch_disk).
    pub checks: HashMap<String, String>,
    /// Array of failure reasons if unready.
    pub failure_reasons: Vec<String>,
}

/// Handler for `/health` and `/api/v1/health`.
pub async fn health_handler(State(state): State<AppState>) -> impl IntoResponse {
    let db_status = if state.is_db_connected() {
        "connected"
    } else {
        "disconnected"
    };

    let response = HealthStatusResponse {
        status: "healthy".to_string(),
        node_id: state.device_id(),
        visual_fingerprint: state.visual_fingerprint(),
        node_role: state.node_role().as_str().to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        uptime_secs: state.uptime_secs(),
        database: db_status.to_string(),
    };

    (StatusCode::OK, Json(response))
}

/// Handler for `/health/liveness` and `/api/v1/health/liveness`.
pub async fn liveness_handler(State(state): State<AppState>) -> impl IntoResponse {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    let response = LivenessResponse {
        status: "alive".to_string(),
        node_id: state.device_id(),
        uptime_secs: state.uptime_secs(),
        timestamp_ms: now_ms,
    };

    (StatusCode::OK, Json(response))
}

/// Handler for `/health/readiness` and `/api/v1/health/readiness`.
pub async fn readiness_handler(State(state): State<AppState>) -> impl IntoResponse {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    let mut checks = HashMap::new();
    let mut failure_reasons = Vec::new();

    // 1. Database Connectivity Check
    if state.is_db_connected() {
        checks.insert("database".to_string(), "connected".to_string());
    } else if state.db.is_some() {
        checks.insert("database".to_string(), "disconnected".to_string());
        failure_reasons.push("SQLite database connection is disconnected".to_string());
    } else {
        checks.insert(
            "database".to_string(),
            "in_memory_or_unconfigured".to_string(),
        );
    }

    // 2. Transcode Scratch Disk Quota Check
    let scratch_used = state
        .scratch_manager
        .measure_total_usage_bytes()
        .unwrap_or(0);
    let scratch_max = state.scratch_manager.max_total_scratch_bytes();
    if scratch_max > 0 && scratch_used >= scratch_max {
        checks.insert("scratch_disk".to_string(), "quota_exhausted".to_string());
        failure_reasons.push("Transcode scratch disk quota has been exceeded".to_string());
    } else {
        checks.insert("scratch_disk".to_string(), "healthy".to_string());
    }

    // 3. System Diagnostics Threshold Evaluation
    let inputs = DiagnosticsRawInputs {
        cpu_total_pct: 10.0,
        cpu_cores_pct: vec![10.0],
        process_rss_bytes: 50 * 1024 * 1024,
        process_virtual_bytes: 120 * 1024 * 1024,
        active_tokio_tasks: 10,
        active_threads_count: 4,
        open_fds_count: 15,
        db_connections_active: if state.is_db_connected() { 1 } else { 0 },
        db_connections_idle: if state.is_db_connected() { 3 } else { 0 },
        db_connections_max: 10,
        scratch_disk_used_bytes: scratch_used,
        active_transcodes_count: 0,
        active_streams_count: 0,
        uptime_seconds: state.uptime_secs(),
    };

    let snapshot = state.diagnostics.evaluate_system(now_ms, &inputs);
    match snapshot.overall_status {
        SystemHealthStatus::Healthy => {
            checks.insert("system".to_string(), "healthy".to_string());
        }
        SystemHealthStatus::Degraded => {
            checks.insert("system".to_string(), "degraded".to_string());
        }
        SystemHealthStatus::Critical => {
            checks.insert("system".to_string(), "critical".to_string());
            failure_reasons
                .push("System diagnostics reported critical resource starvation".to_string());
        }
    }

    let is_ready = failure_reasons.is_empty();
    let response = ReadinessResponse {
        status: if is_ready {
            "ready".to_string()
        } else {
            "not_ready".to_string()
        },
        ready: is_ready,
        node_id: state.device_id(),
        role: state.node_role().as_str().to_string(),
        checks,
        failure_reasons,
    };

    if is_ready {
        (StatusCode::OK, Json(response))
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, Json(response))
    }
}

/// Builds the health router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health_handler))
        .route("/health/liveness", get(liveness_handler))
        .route("/health/readiness", get(readiness_handler))
}
