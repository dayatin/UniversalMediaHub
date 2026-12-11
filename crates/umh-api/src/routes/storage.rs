//! Storage Studio VFS management endpoints and volume status telemetry (`FR-STR-001`, `FR-STR-002`, `FR-STR-005`, `FR-STR-007`).

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path as StdPath, PathBuf};
use umh_crypto::audit::{AuditEventType, AuditOutcome};
use umh_storage::{EnrollRootRequest, UpdateRootRequest};

use crate::{
    middleware::{
        acl::{can_read_root, require_root_read, AclPermission, AclPrincipalType, RootAclGrant},
        auth::{AuthenticatedSession, RequireAdmin, RequireSuperAdmin},
        error::ApiErrorResponse,
    },
    routes::admin::record_admin_audit_persisted,
    state::AppState,
};

/// Handler to list all enrolled storage roots: `GET /api/v1/storage/roots` (`FR-STR-001`, `FR-STR-002`).
pub async fn list_roots(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let mut roots: Vec<_> = state
        .storage_manager
        .list_roots()
        .into_iter()
        .filter(|r| can_read_root(&state, session.account_id(), session.role(), &r.root_id))
        .collect();

    if let Ok(proj) = state.federated_catalog.read() {
        for r in &proj.virtual_roots {
            if can_read_root(&state, session.account_id(), session.role(), &r.root_id) {
                roots.push(r.clone());
            }
        }
    }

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
    state.storage_analytics_cache.invalidate_all();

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
    session: AuthenticatedSession,
    Path(root_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    if crate::routes::federation::is_federated_root_id(&root_id) {
        let found = state
            .federated_catalog
            .read()
            .ok()
            .and_then(|proj| {
                proj.virtual_roots
                    .iter()
                    .find(|r| r.root_id == root_id)
                    .cloned()
            })
            .ok_or_else(|| {
                ApiErrorResponse::not_found(format!("Federated storage root '{root_id}' not found"))
            })?;
        require_root_read(&state, session.account_id(), session.role(), &root_id)?;
        return Ok((StatusCode::OK, Json(found)).into_response());
    }
    let root = state.storage_manager.get_root(&root_id).ok_or_else(|| {
        ApiErrorResponse::not_found(format!("Storage root '{root_id}' not found"))
    })?;
    require_root_read(&state, session.account_id(), session.role(), &root_id)?;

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
    state.storage_analytics_cache.invalidate_root(&root_id);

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
    state.storage_analytics_cache.invalidate_all();
    state.root_acls.delete_for_root(&root_id);
    state.persist_root_acl_purge(&root_id).await;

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
    session: AuthenticatedSession,
    Path(root_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    require_root_read(&state, session.account_id(), session.role(), &root_id)?;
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
    session: AuthenticatedSession,
    Path(root_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let root = state.storage_manager.get_root(&root_id).ok_or_else(|| {
        ApiErrorResponse::not_found(format!("Storage root '{root_id}' not found"))
    })?;
    require_root_read(&state, session.account_id(), session.role(), &root_id)?;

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

/// Request payload to create or update an ACL grant on a storage root (`RequireSuperAdmin`).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct UpsertRootAclRequest {
    /// Principal kind (`account` or `role`).
    pub principal_type: AclPrincipalType,
    /// Account ID or role slug (`guest_user`, `standard_user`, `host_admin`, `super_admin`).
    pub principal_id: String,
    /// Permission level (`none`, `read_only`, `read_write`).
    pub permission: AclPermission,
}

fn ensure_root_exists(state: &AppState, root_id: &str) -> Result<(), ApiErrorResponse> {
    let exists_locally = state.storage_manager.get_root(root_id).is_some();
    let exists_federated = state
        .federated_catalog
        .read()
        .map(|guard| guard.root_lookup.contains_key(root_id))
        .unwrap_or(false);
    if !exists_locally && !exists_federated {
        return Err(ApiErrorResponse::not_found(format!(
            "Storage root '{root_id}' not found"
        )));
    }
    Ok(())
}

/// Lists all ACL grants for a storage root (`GET /api/v1/storage/roots/{id}/acl`).
pub async fn list_root_acls(
    State(state): State<AppState>,
    _super_admin: RequireSuperAdmin,
    Path(root_id): Path<String>,
) -> Result<Json<Vec<RootAclGrant>>, ApiErrorResponse> {
    ensure_root_exists(&state, &root_id)?;
    Ok(Json(state.root_acls.list_for_root(&root_id)))
}

/// Upserts an ACL grant for a principal on a storage root (`PUT /api/v1/storage/roots/{id}/acl`).
pub async fn upsert_root_acl(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
    Path(root_id): Path<String>,
    Json(payload): Json<UpsertRootAclRequest>,
) -> Result<Json<RootAclGrant>, ApiErrorResponse> {
    ensure_root_exists(&state, &root_id)?;
    if payload.principal_id.trim().is_empty() {
        return Err(ApiErrorResponse::bad_request(
            "principal_id cannot be empty",
        ));
    }

    let grant = state.root_acls.upsert_grant(
        &root_id,
        payload.principal_type,
        &payload.principal_id,
        payload.permission,
    );
    state.persist_root_acl_grant(&grant).await;

    record_admin_audit_persisted(
        &state,
        &super_admin.0,
        AuditEventType::StorageRootModified,
        &format!("urn:umh:storage:root:{root_id}:acl"),
        AuditOutcome::Success,
        &format!(
            "{{\"principal_type\":\"{}\",\"principal_id\":\"{}\",\"permission\":\"{}\"}}",
            grant.principal_type.as_str(),
            grant.principal_id,
            grant.permission.as_str()
        ),
    )
    .await;

    Ok(Json(grant))
}

/// Deletes an ACL grant from a storage root (`DELETE /api/v1/storage/roots/{id}/acl/{principal_type}/{principal_id}`).
pub async fn delete_root_acl(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
    Path((root_id, principal_type_raw, principal_id)): Path<(String, String, String)>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    ensure_root_exists(&state, &root_id)?;
    let principal_type = AclPrincipalType::parse_str(&principal_type_raw).ok_or_else(|| {
        ApiErrorResponse::bad_request("principal_type must be 'account' or 'role'")
    })?;

    let removed = state
        .root_acls
        .delete_grant(&root_id, principal_type, &principal_id);
    state
        .persist_root_acl_delete(&root_id, principal_type, &principal_id)
        .await;

    record_admin_audit_persisted(
        &state,
        &super_admin.0,
        AuditEventType::StorageRootModified,
        &format!("urn:umh:storage:root:{root_id}:acl"),
        AuditOutcome::Success,
        &format!(
            "{{\"deleted\":{removed},\"principal_type\":\"{}\",\"principal_id\":\"{}\"}}",
            principal_type.as_str(),
            principal_id
        ),
    )
    .await;

    Ok(Json(json!({
        "root_id": root_id,
        "deleted": removed,
    })))
}

/// Query parameter for `GET /api/v1/storage/browse-host`.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct BrowseHostQuery {
    /// Optional host directory path; when omitted returns OS drives and quick library folders.
    pub path: Option<String>,
}

/// Single browsable host drive or subdirectory entry returned by `/api/v1/storage/browse-host`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostBrowseEntry {
    /// Display name (e.g., `D:\`, `Movies`, `Videos`).
    pub name: String,
    /// Full host path string.
    pub path: String,
    /// True when entry represents a top-level drive or quick location.
    pub is_drive_root: bool,
    /// True when OS containment rules disallow enrolling this exact directory as a storage root.
    pub is_forbidden: bool,
}

/// Response payload returned by `GET /api/v1/storage/browse-host`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostBrowseResponse {
    /// Current canonical directory being listed, or `None` when listing OS drives/shortcuts.
    pub current_path: Option<String>,
    /// Parent directory path when inside a subdirectory, or `None` at drive root / drives view.
    pub parent_path: Option<String>,
    /// True when `current_path` is safe and eligible to enroll directly as a Storage Root.
    pub can_enroll_current: bool,
    /// Child directories or top-level drives/shortcuts.
    pub entries: Vec<HostBrowseEntry>,
}

fn build_host_root_shortcuts() -> Vec<HostBrowseEntry> {
    let mut entries = Vec::new();
    let mut push_if_dir = |label: String, candidate: PathBuf, is_drive: bool| {
        if !candidate.is_dir() {
            return;
        }
        let canon = umh_storage::containment::clean_canonicalize(&candidate).unwrap_or(candidate);
        let is_forbidden = umh_storage::containment::is_forbidden_system_path(&canon);
        let path_str = canon.to_string_lossy().into_owned();
        if !entries
            .iter()
            .any(|e: &HostBrowseEntry| e.path.eq_ignore_ascii_case(&path_str))
        {
            entries.push(HostBrowseEntry {
                name: label,
                path: path_str,
                is_drive_root: is_drive,
                is_forbidden,
            });
        }
    };

    #[cfg(windows)]
    {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let base = PathBuf::from(profile);
            for folder in ["Videos", "Pictures", "Music", "Documents", "Downloads"] {
                let p = base.join(folder);
                push_if_dir(format!("User {folder}"), p, true);
            }
        }
        for letter in b'A'..=b'Z' {
            let ch = letter as char;
            let root = PathBuf::from(format!("{ch}:\\"));
            push_if_dir(format!("Local Drive ({ch}:\\)"), root, true);
        }
    }

    #[cfg(not(windows))]
    {
        if let Ok(home) = std::env::var("HOME") {
            let base = PathBuf::from(home);
            for folder in [
                "Videos",
                "Movies",
                "Pictures",
                "Music",
                "Documents",
                "Downloads",
            ] {
                push_if_dir(format!("Home {folder}"), base.join(folder), true);
            }
            push_if_dir("Home Folder".to_string(), base, true);
        }
        for candidate in ["/storage", "/mnt", "/media", "/Volumes", "/"] {
            push_if_dir(
                format!("Mount ({candidate})"),
                PathBuf::from(candidate),
                true,
            );
        }
    }

    entries
}

/// Lists safe OS drives, user shortcuts, or child directories on the host (`SuperAdmin` / `HostAdmin` only).
pub async fn browse_host_directories(
    _admin: RequireAdmin,
    Query(query): Query<BrowseHostQuery>,
) -> Result<Json<HostBrowseResponse>, ApiErrorResponse> {
    let requested = query.path.unwrap_or_default();
    let trimmed = requested.trim();
    if trimmed.is_empty() {
        return Ok(Json(HostBrowseResponse {
            current_path: None,
            parent_path: None,
            can_enroll_current: false,
            entries: build_host_root_shortcuts(),
        }));
    }

    let raw_path = StdPath::new(trimmed);
    let canonical = umh_storage::containment::clean_canonicalize(raw_path).map_err(|_| {
        ApiErrorResponse::not_found(format!("Host directory '{trimmed}' does not exist"))
    })?;
    if !canonical.is_dir() {
        return Err(ApiErrorResponse::bad_request(format!(
            "'{trimmed}' is not a directory"
        )));
    }

    let mut entries = Vec::new();
    let read_dir = std::fs::read_dir(&canonical).map_err(|e| {
        ApiErrorResponse::bad_request(format!("Cannot read directory '{trimmed}': {e}"))
    })?;

    for item in read_dir.flatten() {
        let Ok(file_type) = item.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let name = item.file_name().to_string_lossy().into_owned();
        if name.starts_with('.')
            || name.starts_with('$')
            || name.eq_ignore_ascii_case("System Volume Information")
            || name.eq_ignore_ascii_case("Recovery")
        {
            continue;
        }
        let entry_path = umh_storage::containment::clean_canonicalize(&item.path())
            .unwrap_or_else(|_| item.path());
        let is_forbidden = umh_storage::containment::is_forbidden_system_path(&entry_path);
        entries.push(HostBrowseEntry {
            name,
            path: entry_path.to_string_lossy().into_owned(),
            is_drive_root: false,
            is_forbidden,
        });
        if entries.len() >= 300 {
            break;
        }
    }

    entries.sort_by_key(|a| a.name.to_lowercase());

    let can_enroll_current = !umh_storage::containment::is_forbidden_system_path(&canonical);
    let parent_path = canonical.parent().map(|p| p.to_string_lossy().into_owned());

    Ok(Json(HostBrowseResponse {
        current_path: Some(canonical.to_string_lossy().into_owned()),
        parent_path,
        can_enroll_current,
        entries,
    }))
}

/// Builds and returns the Storage Studio sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/storage/browse-host", get(browse_host_directories))
        .route("/storage/roots", get(list_roots).post(enroll_root))
        .route(
            "/storage/roots/{id}",
            get(get_root).put(update_root).delete(unmount_root),
        )
        .route(
            "/storage/roots/{id}/acl",
            get(list_root_acls).put(upsert_root_acl),
        )
        .route(
            "/storage/roots/{id}/acl/{principal_type}/{principal_id}",
            axum::routing::delete(delete_root_acl),
        )
        .route("/storage/roots/{id}/probe", post(probe_root))
        .route("/storage/telemetry", get(get_telemetry))
        .route(
            "/storage/analytics",
            get(crate::routes::analytics::get_storage_analytics),
        )
        .route(
            "/storage/analytics/refresh",
            post(crate::routes::analytics::refresh_storage_analytics),
        )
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
