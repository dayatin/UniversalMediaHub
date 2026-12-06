//! Storage Studio VFS management endpoints and volume status telemetry (`FR-STR-001`, `FR-STR-002`, `FR-STR-005`, `FR-STR-007`).

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde_json::json;
use umh_storage::{EnrollRootRequest, UpdateRootRequest};

use crate::{
    middleware::{
        auth::{AuthenticatedSession, RequireAdmin},
        error::ApiErrorResponse,
    },
    state::AppState,
};

/// Handler to list all enrolled storage roots: `GET /api/v1/storage/roots` (`FR-STR-001`, `FR-STR-002`).
pub async fn list_roots(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let roots = state.storage_manager.list_roots();
    Ok((StatusCode::OK, Json(roots)).into_response())
}

/// Handler to enroll a new storage root: `POST /api/v1/storage/roots` (`FR-STR-001`, `FR-STR-002`).
///
/// Restricted to administrators (`SuperAdmin` or `HostAdmin`) per `FR-IAM-008`.
pub async fn enroll_root(
    State(state): State<AppState>,
    admin: RequireAdmin,
    Json(payload): Json<EnrollRootRequest>,
) -> Result<Response, ApiErrorResponse> {
    let view = state
        .storage_manager
        .enroll_root(payload, admin.0.device_id())
        .await
        .map_err(ApiErrorResponse::from)?;

    // Automatically index enrolled root incrementally in the background
    let scan_state = state.clone();
    let scan_path = view.canonical_host_path.clone();
    tokio::spawn(async move {
        let _ = crate::routes::media::run_media_scan(&scan_state, Some(&scan_path), false).await;
    });

    Ok((StatusCode::CREATED, Json(view)).into_response())
}

/// Handler to retrieve a single storage root by ID: `GET /api/v1/storage/roots/:id`.
pub async fn get_root(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
    Path(root_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let root = state.storage_manager.get_root(&root_id).ok_or_else(|| {
        ApiErrorResponse::not_found(format!("Storage root '{root_id}' not found"))
    })?;

    Ok((StatusCode::OK, Json(root)).into_response())
}

/// Handler to update storage root configuration: `PUT /api/v1/storage/roots/:id` (`FR-STR-002`, `FR-STR-005`).
///
/// Restricted to administrators (`RequireAdmin`).
pub async fn update_root(
    State(state): State<AppState>,
    _admin: RequireAdmin,
    Path(root_id): Path<String>,
    Json(payload): Json<UpdateRootRequest>,
) -> Result<Response, ApiErrorResponse> {
    let updated = state
        .storage_manager
        .update_root(&root_id, payload)
        .await
        .map_err(ApiErrorResponse::from)?;

    Ok((StatusCode::OK, Json(updated)).into_response())
}

/// Handler to unenroll/unmount a storage root: `DELETE /api/v1/storage/roots/:id` (`FR-STR-001`).
///
/// Restricted to administrators (`RequireAdmin`).
pub async fn unmount_root(
    State(state): State<AppState>,
    _admin: RequireAdmin,
    Path(root_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    state
        .storage_manager
        .unmount_root(&root_id)
        .await
        .map_err(ApiErrorResponse::from)?;

    let res = json!({
        "unmounted": true,
        "root_id": root_id,
        "message": "Storage root unmounted successfully"
    });

    Ok((StatusCode::OK, Json(res)).into_response())
}

/// Handler to probe storage root accessibility and capacity: `POST /api/v1/storage/roots/:id/probe` (`FR-STR-002`, `FR-STR-007`).
pub async fn probe_root(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
    Path(root_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let probe_result = state
        .storage_manager
        .probe_root(&root_id)
        .map_err(ApiErrorResponse::from)?;

    Ok((StatusCode::OK, Json(probe_result)).into_response())
}

/// Handler to retrieve system-wide storage telemetry: `GET /api/v1/storage/telemetry` (`FR-STR-002`, `FR-ADM-002`).
pub async fn get_telemetry(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let summary = state.storage_manager.get_telemetry();
    Ok((StatusCode::OK, Json(summary)).into_response())
}

/// Handler to retrieve storage governance dashboard: `GET /api/v1/storage/governance/dashboard`.
pub async fn get_governance_dashboard(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let roots_count = state.storage_manager.list_roots().len();
    let dashboard = state.storage_governance.get_dashboard_summary(roots_count);
    Ok((StatusCode::OK, Json(dashboard)).into_response())
}

/// Request payload to start a bit-rot scrub session.
#[derive(Debug, serde::Deserialize)]
pub struct ScrubStartRequest {
    /// Target root ID.
    pub root_id: String,
    /// List of relative paths and their expected BLAKE3 checksums.
    pub files: Vec<(String, String)>,
}

/// Handler to start a bit-rot scrub session: `POST /api/v1/storage/governance/scrub/start`.
pub async fn start_scrub(
    State(state): State<AppState>,
    _admin: RequireAdmin,
    Json(payload): Json<ScrubStartRequest>,
) -> Result<Response, ApiErrorResponse> {
    let root = state
        .storage_manager
        .get_root(&payload.root_id)
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Storage root '{}' not found", payload.root_id))
        })?;

    let root_path = std::path::PathBuf::from(&root.canonical_host_path);
    let scrubber = state.storage_governance.scrubber();
    let reports = scrubber.run_scrub_session(&payload.root_id, &root_path, &payload.files);

    Ok((StatusCode::OK, Json(reports)).into_response())
}

/// Handler to query real-time scrub progress: `GET /api/v1/storage/governance/scrub/status`.
pub async fn get_scrub_status(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let progress = state.storage_governance.scrubber().get_progress();
    Ok((StatusCode::OK, Json(progress)).into_response())
}

/// Handler to cancel ongoing scrub session: `POST /api/v1/storage/governance/scrub/cancel`.
pub async fn cancel_scrub(
    State(state): State<AppState>,
    _admin: RequireAdmin,
) -> Result<Response, ApiErrorResponse> {
    state.storage_governance.scrubber().cancel();
    let res = json!({ "cancelled": true, "message": "Scrub session cancellation requested" });
    Ok((StatusCode::OK, Json(res)).into_response())
}

/// Handler to query deduplication statistics: `GET /api/v1/storage/governance/dedup/stats`.
pub async fn get_dedup_stats(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let stats = state.storage_governance.dedup().get_statistics();
    Ok((StatusCode::OK, Json(stats)).into_response())
}

/// Handler to probe volume health and diagnostics: `GET /api/v1/storage/governance/health/:id`.
pub async fn get_volume_health(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
    Path(root_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let root = state.storage_manager.get_root(&root_id).ok_or_else(|| {
        ApiErrorResponse::not_found(format!("Storage root '{root_id}' not found"))
    })?;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let path = std::path::Path::new(&root.canonical_host_path);
    let diag = state.storage_governance.health().probe_volume_health(
        &root_id,
        path,
        root.total_bytes,
        root.available_bytes,
        false,
        None,
        None,
        now,
    );

    Ok((StatusCode::OK, Json(diag)).into_response())
}

/// Request payload to export cold archive.
#[derive(Debug, serde::Deserialize)]
pub struct ArchiveExportRequest {
    /// Origin storage root ID.
    pub root_id: String,
    /// Relative paths of files to archive.
    pub files: Vec<String>,
    /// Target destination archive container file path.
    pub destination_path: String,
    /// Optional description.
    pub description: Option<String>,
}

/// Handler to export cold storage archive: `POST /api/v1/storage/governance/archive/export`.
pub async fn export_archive(
    State(state): State<AppState>,
    _admin: RequireAdmin,
    Json(payload): Json<ArchiveExportRequest>,
) -> Result<Response, ApiErrorResponse> {
    let root = state
        .storage_manager
        .get_root(&payload.root_id)
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Storage root '{}' not found", payload.root_id))
        })?;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let root_path = std::path::Path::new(&root.canonical_host_path);
    let dest_path = std::path::Path::new(&payload.destination_path);
    let desc = payload
        .description
        .unwrap_or_else(|| "Exported Cold Archive".to_string());

    let manifest = state
        .storage_governance
        .export_cold_archive(root_path, &payload.files, dest_path, desc, now)
        .map_err(ApiErrorResponse::from)?;

    Ok((StatusCode::CREATED, Json(manifest)).into_response())
}

/// Request payload to verify archive.
#[derive(Debug, serde::Deserialize)]
pub struct ArchiveVerifyRequest {
    /// Absolute host path to the archive file.
    pub archive_path: String,
}

/// Handler to verify archive integrity: `POST /api/v1/storage/governance/archive/verify`.
pub async fn verify_archive(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
    Json(payload): Json<ArchiveVerifyRequest>,
) -> Result<Response, ApiErrorResponse> {
    let archive_path = std::path::Path::new(&payload.archive_path);
    let manifest = state
        .storage_governance
        .verify_cold_archive(archive_path)
        .map_err(ApiErrorResponse::from)?;

    Ok((StatusCode::OK, Json(manifest)).into_response())
}

/// Builds and returns the Storage Studio sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/storage/roots", get(list_roots).post(enroll_root))
        .route(
            "/storage/roots/{id}",
            get(get_root).put(update_root).delete(unmount_root),
        )
        .route("/storage/roots/{id}/probe", post(probe_root))
        .route("/storage/telemetry", get(get_telemetry))
        .route(
            "/storage/governance/dashboard",
            get(get_governance_dashboard),
        )
        .route("/storage/governance/scrub/start", post(start_scrub))
        .route("/storage/governance/scrub/status", get(get_scrub_status))
        .route("/storage/governance/scrub/cancel", post(cancel_scrub))
        .route("/storage/governance/dedup/stats", get(get_dedup_stats))
        .route("/storage/governance/health/{id}", get(get_volume_health))
        .route("/storage/governance/archive/export", post(export_archive))
        .route("/storage/governance/archive/verify", post(verify_archive))
}
