//! Storage Studio VFS management endpoints and volume status telemetry (`FR-STR-001`, `FR-STR-002`, `FR-STR-005`, `FR-STR-007`).

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path as StdPath, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use umh_crypto::audit::{AuditEventType, AuditOutcome};
use umh_crypto::cloud_secrets::{
    decrypt_cloud_credentials, encrypt_cloud_credentials, CloudProviderKind, CloudRootCredentials,
};
use umh_storage::{
    metadata::{StorageAccessMode, StorageClass, StorageRootDescriptor, StorageRootId},
    CollectionsPlaylistsRepository, EnrollRootRequest, OpenDalBackend, OpenDalProviderConfig,
    PersistedCollection, StorageBackend, StorageRootStatus, StorageRootView, UpdateRootRequest,
};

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
        .route(
            "/storage/cloud-roots",
            get(list_cloud_roots).post(create_cloud_root),
        )
        .route("/storage/cloud-roots/probe", post(probe_cloud_config))
        .route(
            "/storage/cloud-roots/{id}",
            axum::routing::delete(delete_cloud_root),
        )
        .route("/storage/cloud-roots/{id}/probe", post(probe_cloud_root))
}

const CLOUD_ROOT_PARTITION: &str = "__umh_cloud_storage_roots_v1__";
const CLOUD_PROBE_TIMEOUT: Duration = Duration::from_secs(10);

fn now_epoch_secs() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    )
    .unwrap_or(0)
}

fn cloud_seed_from_state(state: &AppState) -> [u8; 32] {
    let (signing_priv, _) = state.device_keypair.export_private_keys();
    *signing_priv
}

fn require_cloud_repo(
    state: &AppState,
) -> Result<CollectionsPlaylistsRepository, ApiErrorResponse> {
    let db = state.db.as_ref().ok_or_else(|| {
        ApiErrorResponse::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "DATABASE_UNAVAILABLE",
            "Cloud storage roots require an initialized persistent SQLite database",
        )
    })?;
    Ok(CollectionsPlaylistsRepository::new(db.as_ref().clone()))
}

fn to_opendal_config(creds: &CloudRootCredentials) -> OpenDalProviderConfig {
    match creds {
        CloudRootCredentials::CloudflareR2 {
            account_id,
            bucket,
            access_key_id,
            secret_access_key,
            endpoint_override,
            root,
        } => OpenDalProviderConfig::CloudflareR2 {
            account_id: account_id.clone(),
            bucket: bucket.clone(),
            access_key_id: access_key_id.clone(),
            secret_access_key: secret_access_key.clone(),
            endpoint_override: endpoint_override.clone(),
            root: root.clone(),
        },
        CloudRootCredentials::S3 {
            bucket,
            region,
            endpoint,
            access_key_id,
            secret_access_key,
            root,
        } => OpenDalProviderConfig::S3 {
            bucket: bucket.clone(),
            region: region.clone(),
            endpoint: endpoint.clone(),
            access_key_id: access_key_id.clone(),
            secret_access_key: secret_access_key.clone(),
            root: root.clone(),
        },
        CloudRootCredentials::BackblazeB2 {
            bucket,
            application_key_id,
            application_key,
            bucket_id,
            endpoint,
            region,
            root,
        } => OpenDalProviderConfig::BackblazeB2 {
            bucket: bucket.clone(),
            application_key_id: application_key_id.clone(),
            application_key: application_key.clone(),
            bucket_id: bucket_id.clone(),
            endpoint: endpoint.clone(),
            region: region.clone(),
            root: root.clone(),
        },
        CloudRootCredentials::WebDav {
            endpoint,
            username,
            password,
            root,
        } => OpenDalProviderConfig::WebDav {
            endpoint: endpoint.clone(),
            username: username.clone(),
            password: password.clone(),
            root: root.clone(),
        },
        CloudRootCredentials::Sftp {
            endpoint,
            user,
            key_path,
            known_hosts_strategy,
            root,
        } => OpenDalProviderConfig::Sftp {
            endpoint: endpoint.clone(),
            user: user.clone(),
            key_path: key_path.clone(),
            known_hosts_strategy: known_hosts_strategy.clone(),
            root: root.clone(),
        },
    }
}

/// Persisted JSON envelope inside SQLite `catalog_entities.payload_json` for a cloud root.
/// Credentials are stored strictly as AEAD ciphertext (`UMH_CLOUD_SEC_V1:...`).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedCloudRootRecord {
    root_id: String,
    name: String,
    provider: CloudProviderKind,
    target_summary: String,
    root_prefix: String,
    credential_hint: String,
    access_mode: StorageAccessMode,
    status: StorageRootStatus,
    created_at_epoch_secs: i64,
    last_probed_at_epoch_secs: Option<i64>,
    last_probe_latency_ms: Option<u64>,
    last_probe_message: Option<String>,
    encrypted_credentials: String,
}

impl PersistedCloudRootRecord {
    fn to_view(&self) -> CloudStorageRootView {
        CloudStorageRootView {
            root_id: self.root_id.clone(),
            name: self.name.clone(),
            provider: self.provider,
            target_summary: self.target_summary.clone(),
            root_prefix: self.root_prefix.clone(),
            credential_hint: self.credential_hint.clone(),
            access_mode: self.access_mode,
            status: self.status,
            created_at_epoch_secs: self.created_at_epoch_secs,
            last_probed_at_epoch_secs: self.last_probed_at_epoch_secs,
            last_probe_latency_ms: self.last_probe_latency_ms,
            last_probe_message: self.last_probe_message.clone(),
            encrypted_at_rest: self
                .encrypted_credentials
                .starts_with(umh_crypto::CLOUD_SECRET_ENVELOPE_PREFIX),
        }
    }
}

/// Non-secret public view of an encrypted cloud storage root returned over HTTP (`Subphase 3.2.2`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudStorageRootView {
    /// Stable storage root identifier (e.g. `cloud_a1b2c3d4e5f60708`).
    pub root_id: String,
    /// Human-readable display label (e.g. "R2 Cinema Archive").
    pub name: String,
    /// Backing OpenDAL cloud provider kind.
    pub provider: CloudProviderKind,
    /// Non-secret target summary (`r2://bucket`, `s3://bucket`, endpoint URL).
    pub target_summary: String,
    /// Subdirectory/prefix inside bucket or DAV root.
    pub root_prefix: String,
    /// Masked key or user hint (never includes plaintext secrets).
    pub credential_hint: String,
    /// Access permissions configured (`ReadWrite` or `ReadOnly`).
    pub access_mode: StorageAccessMode,
    /// Current 7-state lifecycle health status.
    pub status: StorageRootStatus,
    /// Unix epoch timestamp when enrolled.
    pub created_at_epoch_secs: i64,
    /// Unix epoch timestamp of latest live probe, if any.
    pub last_probed_at_epoch_secs: Option<i64>,
    /// Round-trip latency in milliseconds for the latest probe.
    pub last_probe_latency_ms: Option<u64>,
    /// Sanitized diagnostic message from the latest probe.
    pub last_probe_message: Option<String>,
    /// Confirms encrypted envelope format persisted in SQLite.
    pub encrypted_at_rest: bool,
}

/// Request payload to enroll and encrypt a new OpenDAL cloud storage root (`POST /api/v1/storage/cloud-roots`).
#[derive(Debug, Clone, Deserialize)]
pub struct CreateCloudRootRequest {
    /// Display name for the cloud storage bucket or share.
    pub name: String,
    /// Access permissions (`ReadWrite` default, or `ReadOnly`).
    #[serde(default = "default_cloud_access_mode")]
    pub access_mode: StorageAccessMode,
    /// Whether to execute an initial live connectivity probe before saving (default `true`).
    #[serde(default = "default_true")]
    pub probe_before_save: bool,
    /// Provider credentials payload encrypted immediately with the host identity seed.
    pub credentials: CloudRootCredentials,
}

/// Request payload to live-probe cloud credentials without persisting them (`POST /api/v1/storage/cloud-roots/probe`).
#[derive(Debug, Clone, Deserialize)]
pub struct ProbeCloudConfigRequest {
    /// Optional label shown in diagnostics.
    pub name: Option<String>,
    /// Access permissions to test (`ReadWrite` or `ReadOnly`).
    #[serde(default = "default_cloud_access_mode")]
    pub access_mode: StorageAccessMode,
    /// Provider configuration and credentials to probe.
    pub credentials: CloudRootCredentials,
}

/// Live connectivity probe response returned to Storage Studio UI (`Subphase 3.2.2`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudProbeResult {
    /// `true` when OpenDAL `operator.check()` succeeded within the timeout.
    pub reachable: bool,
    /// Provider driver classification.
    pub provider: CloudProviderKind,
    /// Non-secret target summary (`r2://bucket`, etc.).
    pub target_summary: String,
    /// Resulting lifecycle status (`Active` or `Offline`).
    pub status: StorageRootStatus,
    /// Elapsed probe latency in milliseconds.
    pub latency_ms: u64,
    /// Indicates whether OpenDAL reports streaming byte-range read support.
    pub supports_streaming_reads: bool,
    /// Human-readable sanitized diagnostic summary.
    pub message: String,
}

fn default_cloud_access_mode() -> StorageAccessMode {
    StorageAccessMode::ReadWrite
}

fn default_true() -> bool {
    true
}

async fn run_opendal_probe(
    root_id: &str,
    root_name: &str,
    access_mode: StorageAccessMode,
    creds: &CloudRootCredentials,
) -> Result<CloudProbeResult, ApiErrorResponse> {
    creds.validate().map_err(ApiErrorResponse::from)?;

    let rid = StorageRootId::new(root_id)
        .or_else(|_| StorageRootId::new("cloud_probe_tmp"))
        .map_err(ApiErrorResponse::from)?;
    let now_u64 = u64::try_from(now_epoch_secs().max(0)).unwrap_or(0);
    let descriptor = StorageRootDescriptor {
        id: rid,
        name: if root_name.trim().is_empty() {
            creds.target_summary()
        } else {
            root_name.trim().to_string()
        },
        canonical_host_path: creds.target_summary(),
        storage_class: StorageClass::NetworkShare,
        access_mode,
        status: StorageRootStatus::Syncing,
        quota_bytes: None,
        used_bytes: 0,
        available_bytes: 0,
        created_at_epoch_secs: now_u64,
        last_health_check_epoch_secs: now_u64,
    };

    let opendal_cfg = to_opendal_config(creds);
    let backend =
        OpenDalBackend::from_config(&opendal_cfg, descriptor).map_err(ApiErrorResponse::from)?;
    let caps = backend.capabilities();

    let started = Instant::now();
    let probe_outcome = tokio::time::timeout(CLOUD_PROBE_TIMEOUT, backend.probe()).await;
    let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

    match probe_outcome {
        Ok(Ok(status)) => Ok(CloudProbeResult {
            reachable: matches!(status, StorageRootStatus::Active),
            provider: creds.provider(),
            target_summary: creds.target_summary(),
            status,
            latency_ms,
            supports_streaming_reads: caps.supports_streaming_reads,
            message: format!(
                "Connected to {} via OpenDAL ({} ms)",
                creds.target_summary(),
                latency_ms
            ),
        }),
        Ok(Err(err)) => Ok(CloudProbeResult {
            reachable: false,
            provider: creds.provider(),
            target_summary: creds.target_summary(),
            status: StorageRootStatus::Offline,
            latency_ms,
            supports_streaming_reads: caps.supports_streaming_reads,
            message: format!("Probe failed: {err}"),
        }),
        Err(_) => Ok(CloudProbeResult {
            reachable: false,
            provider: creds.provider(),
            target_summary: creds.target_summary(),
            status: StorageRootStatus::Offline,
            latency_ms,
            supports_streaming_reads: caps.supports_streaming_reads,
            message: format!(
                "Connectivity probe timed out after {}s for {}",
                CLOUD_PROBE_TIMEOUT.as_secs(),
                creds.target_summary()
            ),
        }),
    }
}

/// Lists all encrypted cloud storage roots without exposing any secret credentials:
/// `GET /api/v1/storage/cloud-roots`.
pub async fn list_cloud_roots(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
) -> Result<Json<Vec<CloudStorageRootView>>, ApiErrorResponse> {
    let Some(ref db) = state.db else {
        return Ok(Json(Vec::new()));
    };
    let repo = CollectionsPlaylistsRepository::new(db.as_ref().clone());
    let rows = repo
        .list_collections(CLOUD_ROOT_PARTITION)
        .await
        .map_err(ApiErrorResponse::from)?;

    let mut views = Vec::new();
    for item in rows {
        if let Ok(rec) =
            serde_json::from_str::<PersistedCloudRootRecord>(&item.collection.description)
        {
            views.push(rec.to_view());
        }
    }
    Ok(Json(views))
}

/// Live connectivity probe for an unsaved cloud bucket/share configuration (`RequireAdmin`):
/// `POST /api/v1/storage/cloud-roots/probe`.
pub async fn probe_cloud_config(
    State(_state): State<AppState>,
    _admin: RequireAdmin,
    Json(payload): Json<ProbeCloudConfigRequest>,
) -> Result<Json<CloudProbeResult>, ApiErrorResponse> {
    let res = run_opendal_probe(
        "cloud_probe_preview",
        payload.name.as_deref().unwrap_or("Cloud Bucket Probe"),
        payload.access_mode,
        &payload.credentials,
    )
    .await?;
    Ok(Json(res))
}

/// Encrypts cloud root credentials using the host identity seed and persists them in SQLite:
/// `POST /api/v1/storage/cloud-roots` (`RequireAdmin`).
pub async fn create_cloud_root(
    State(state): State<AppState>,
    admin: RequireAdmin,
    Json(payload): Json<CreateCloudRootRequest>,
) -> Result<(StatusCode, Json<CloudStorageRootView>), ApiErrorResponse> {
    let display_name = payload.name.trim().to_string();
    if display_name.is_empty() {
        return Err(ApiErrorResponse::bad_request(
            "Cloud storage root display name cannot be empty",
        ));
    }
    payload
        .credentials
        .validate()
        .map_err(ApiErrorResponse::from)?;

    let repo = require_cloud_repo(&state)?;

    let mut id_bytes = [0u8; 8];
    rand::rngs::OsRng.fill_bytes(&mut id_bytes);
    let root_id = format!("cloud_{}", hex::encode(id_bytes));
    let now_i64 = now_epoch_secs();

    let (status, last_probed, latency_ms, probe_msg) = if payload.probe_before_save {
        let probe = run_opendal_probe(
            &root_id,
            &display_name,
            payload.access_mode,
            &payload.credentials,
        )
        .await?;
        (
            probe.status,
            Some(now_i64),
            Some(probe.latency_ms),
            Some(probe.message),
        )
    } else {
        (StorageRootStatus::Active, None, None, None)
    };

    let seed = cloud_seed_from_state(&state);
    let encrypted_credentials = encrypt_cloud_credentials(&seed, &root_id, &payload.credentials)
        .map_err(ApiErrorResponse::from)?;

    let record = PersistedCloudRootRecord {
        root_id: root_id.clone(),
        name: display_name.clone(),
        provider: payload.credentials.provider(),
        target_summary: payload.credentials.target_summary(),
        root_prefix: payload.credentials.root_prefix(),
        credential_hint: payload.credentials.credential_hint(),
        access_mode: payload.access_mode,
        status,
        created_at_epoch_secs: now_i64,
        last_probed_at_epoch_secs: last_probed,
        last_probe_latency_ms: latency_ms,
        last_probe_message: probe_msg,
        encrypted_credentials,
    };

    let payload_json = serde_json::to_string(&record).map_err(|e| {
        ApiErrorResponse::internal_error(format!("Failed serializing encrypted cloud root: {e}"))
    })?;

    let now_ts = now_i64.to_string();
    repo.create_collection(&PersistedCollection {
        id: root_id.clone(),
        profile_id: CLOUD_ROOT_PARTITION.to_string(),
        name: display_name,
        description: payload_json,
        poster_media_id: None,
        is_shared: false,
        created_at: now_ts.clone(),
        updated_at: now_ts,
    })
    .await
    .map_err(ApiErrorResponse::from)?;

    record_admin_audit_persisted(
        &state,
        &admin.0,
        AuditEventType::StorageRootEnrolled,
        &format!("urn:umh:storage:cloud-root:{root_id}"),
        AuditOutcome::Success,
        &json!({
            "provider": record.provider,
            "target": record.target_summary,
            "encrypted_at_rest": true
        })
        .to_string(),
    )
    .await;

    Ok((StatusCode::CREATED, Json(record.to_view())))
}

/// Decrypts persisted credentials and runs a live OpenDAL health probe for a saved cloud root:
/// `POST /api/v1/storage/cloud-roots/{id}/probe` (`RequireAdmin`).
pub async fn probe_cloud_root(
    State(state): State<AppState>,
    _admin: RequireAdmin,
    Path(root_id): Path<String>,
) -> Result<Json<CloudProbeResult>, ApiErrorResponse> {
    let repo = require_cloud_repo(&state)?;
    let rows = repo
        .list_collections(CLOUD_ROOT_PARTITION)
        .await
        .map_err(ApiErrorResponse::from)?;
    let col = rows
        .into_iter()
        .find(|item| item.collection.id == root_id)
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Cloud root '{root_id}' not found")))?;

    let mut rec: PersistedCloudRootRecord = serde_json::from_str(&col.collection.description)
        .map_err(|e| {
            ApiErrorResponse::internal_error(format!(
                "Corrupt cloud storage record '{root_id}': {e}"
            ))
        })?;

    let seed = cloud_seed_from_state(&state);
    let creds = decrypt_cloud_credentials(&seed, &root_id, &rec.encrypted_credentials)
        .map_err(ApiErrorResponse::from)?;

    let probe = run_opendal_probe(&root_id, &rec.name, rec.access_mode, &creds).await?;

    let now_i64 = now_epoch_secs();
    rec.status = probe.status;
    rec.last_probed_at_epoch_secs = Some(now_i64);
    rec.last_probe_latency_ms = Some(probe.latency_ms);
    rec.last_probe_message = Some(probe.message.clone());

    let updated_json = serde_json::to_string(&rec).map_err(|e| {
        ApiErrorResponse::internal_error(format!("Failed serializing probed cloud root: {e}"))
    })?;
    repo.update_collection(
        CLOUD_ROOT_PARTITION,
        &root_id,
        None,
        Some(&updated_json),
        &now_i64.to_string(),
    )
    .await
    .map_err(ApiErrorResponse::from)?;

    Ok(Json(probe))
}

/// Removes an enrolled cloud root and deletes its encrypted credential row in SQLite:
/// `DELETE /api/v1/storage/cloud-roots/{id}` (`RequireAdmin`).
pub async fn delete_cloud_root(
    State(state): State<AppState>,
    admin: RequireAdmin,
    Path(root_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let repo = require_cloud_repo(&state)?;
    let deleted = repo
        .delete_collection(CLOUD_ROOT_PARTITION, &root_id)
        .await
        .map_err(ApiErrorResponse::from)?;
    if !deleted {
        return Err(ApiErrorResponse::not_found(format!(
            "Cloud root '{root_id}' not found"
        )));
    }

    record_admin_audit_persisted(
        &state,
        &admin.0,
        AuditEventType::StorageRootRevoked,
        &format!("urn:umh:storage:cloud-root:{root_id}"),
        AuditOutcome::Success,
        "{}",
    )
    .await;

    Ok(Json(json!({
        "deleted": true,
        "root_id": root_id,
        "message": "Cloud storage root removed and encrypted credentials shredded"
    })))
}

fn build_cloud_root_descriptor_and_view(
    state: &AppState,
    rec: &PersistedCloudRootRecord,
) -> Result<(StorageRootDescriptor, StorageRootView), ApiErrorResponse> {
    let rid = StorageRootId::new(&rec.root_id).map_err(ApiErrorResponse::from)?;
    let created_u64 = u64::try_from(rec.created_at_epoch_secs.max(0)).unwrap_or(0);
    let updated_u64 = u64::try_from(
        rec.last_probed_at_epoch_secs
            .unwrap_or(rec.created_at_epoch_secs)
            .max(0),
    )
    .unwrap_or(created_u64);

    let descriptor = StorageRootDescriptor {
        id: rid,
        name: rec.name.clone(),
        canonical_host_path: rec.target_summary.clone(),
        storage_class: StorageClass::NetworkShare,
        access_mode: rec.access_mode,
        status: rec.status,
        quota_bytes: None,
        used_bytes: 0,
        available_bytes: 0,
        created_at_epoch_secs: created_u64,
        last_health_check_epoch_secs: updated_u64,
    };

    let view = StorageRootView {
        root_id: rec.root_id.clone(),
        name: rec.name.clone(),
        host_device_id: state.device_id(),
        canonical_host_path: rec.target_summary.clone(),
        storage_class: StorageClass::NetworkShare,
        access_mode: rec.access_mode,
        status: rec.status,
        quota_bytes: None,
        used_bytes: 0,
        available_bytes: 0,
        total_bytes: 0,
        usage_percentage: 0.0,
        physical_volume_key: None,
        physical_total_bytes: 0,
        physical_used_bytes: 0,
        physical_available_bytes: 0,
        versioning_enabled: false,
        node_id: None,
        node_name: None,
        is_remote: false,
        created_at: created_u64,
        updated_at: updated_u64,
    };

    Ok((descriptor, view))
}

/// Resolves an enrolled encrypted cloud storage root from SQLite into an active
/// [`OpenDalBackend`] (`Arc<dyn StorageBackend>`) and [`StorageRootView`].
pub(crate) async fn resolve_cloud_storage_backend(
    state: &AppState,
    root_id: &str,
) -> Result<Option<(std::sync::Arc<dyn StorageBackend>, StorageRootView)>, ApiErrorResponse> {
    let Some(ref db) = state.db else {
        return Ok(None);
    };
    let repo = CollectionsPlaylistsRepository::new(db.as_ref().clone());
    let rows = repo
        .list_collections(CLOUD_ROOT_PARTITION)
        .await
        .map_err(ApiErrorResponse::from)?;
    let Some(col) = rows.into_iter().find(|item| item.collection.id == root_id) else {
        return Ok(None);
    };

    let rec: PersistedCloudRootRecord =
        serde_json::from_str(&col.collection.description).map_err(|e| {
            ApiErrorResponse::internal_error(format!(
                "Corrupt cloud storage record '{root_id}': {e}"
            ))
        })?;

    if rec.status == StorageRootStatus::Offline {
        return Err(ApiErrorResponse::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ROOT_OFFLINE",
            format!("Storage root '{}' is offline", rec.name),
        ));
    }

    let seed = cloud_seed_from_state(state);
    let creds = decrypt_cloud_credentials(&seed, root_id, &rec.encrypted_credentials)
        .map_err(ApiErrorResponse::from)?;
    let (descriptor, view) = build_cloud_root_descriptor_and_view(state, &rec)?;
    let opendal_cfg = to_opendal_config(&creds);
    let backend =
        OpenDalBackend::from_config(&opendal_cfg, descriptor).map_err(ApiErrorResponse::from)?;

    Ok(Some((std::sync::Arc::new(backend), view)))
}

/// Lists all online encrypted cloud storage roots as unified [`StorageBackend`] instances
/// for cross-root operations such as file search.
pub(crate) async fn list_cloud_storage_backends(
    state: &AppState,
) -> Result<Vec<(std::sync::Arc<dyn StorageBackend>, StorageRootView)>, ApiErrorResponse> {
    let Some(ref db) = state.db else {
        return Ok(Vec::new());
    };
    let repo = CollectionsPlaylistsRepository::new(db.as_ref().clone());
    let rows = repo
        .list_collections(CLOUD_ROOT_PARTITION)
        .await
        .map_err(ApiErrorResponse::from)?;
    let seed = cloud_seed_from_state(state);

    let mut out = Vec::new();
    for col in rows {
        let Ok(rec) = serde_json::from_str::<PersistedCloudRootRecord>(&col.collection.description)
        else {
            continue;
        };
        if rec.status == StorageRootStatus::Offline {
            continue;
        }
        let Ok(creds) = decrypt_cloud_credentials(&seed, &rec.root_id, &rec.encrypted_credentials)
        else {
            continue;
        };
        let Ok((descriptor, view)) = build_cloud_root_descriptor_and_view(state, &rec) else {
            continue;
        };
        let opendal_cfg = to_opendal_config(&creds);
        if let Ok(backend) = OpenDalBackend::from_config(&opendal_cfg, descriptor) {
            out.push((
                std::sync::Arc::new(backend) as std::sync::Arc<dyn StorageBackend>,
                view,
            ));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod cloud_root_tests {
    use super::*;
    use axum::{
        body::Body,
        http::{header, Request},
        routing::any,
    };
    use http_body_util::BodyExt;
    use tokio::net::TcpListener;
    use tower::ServiceExt;
    use umh_crypto::identity::DeviceIdentityKeypair;
    use umh_identity::AccountRole;
    use umh_storage::db::SqliteDb;

    use crate::ApiServerConfig;

    async fn spawn_mock_webdav() -> String {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock webdav");
        let addr = listener.local_addr().expect("local addr");
        let dav_app = axum::Router::new().fallback(any(|req: Request<Body>| async move {
            let auth = req
                .headers()
                .get(header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            if auth.is_empty() {
                return (StatusCode::UNAUTHORIZED, "missing auth").into_response();
            }
            if req.method().as_str() == "PROPFIND" {
                let body = r#"<?xml version="1.0" encoding="utf-8"?>
<D:multistatus xmlns:D="DAV:">
  <D:response>
    <D:href>/</D:href>
    <D:propstat>
      <D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop>
      <D:status>HTTP/1.1 200 OK</D:status>
    </D:propstat>
  </D:response>
</D:multistatus>"#;
                return (
                    StatusCode::MULTI_STATUS,
                    [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
                    body,
                )
                    .into_response();
            }
            (StatusCode::OK, "ok").into_response()
        }));
        tokio::spawn(async move {
            let _ = axum::serve(listener, dav_app).await;
        });
        format!("http://{addr}")
    }

    async fn build_state_and_token(db_name: &str, role: AccountRole) -> (AppState, String) {
        let mut suffix = [0u8; 4];
        rand::rngs::OsRng.fill_bytes(&mut suffix);
        let dir = std::env::temp_dir().join(format!(
            "umh_{db_name}_{}_{}",
            std::process::id(),
            hex::encode(suffix)
        ));
        std::fs::create_dir_all(&dir).expect("mkdir tmp db");
        let db = SqliteDb::open_and_migrate(dir.join("umh.db"))
            .await
            .expect("sqlite open_and_migrate");
        let keypair = DeviceIdentityKeypair::generate();
        let state = AppState::new(ApiServerConfig::default(), keypair, Some(db));

        let acc = state
            .account_manager
            .create_account(
                match role {
                    AccountRole::HostAdmin | AccountRole::SuperAdmin => "cloud_admin",
                    _ => "cloud_user",
                },
                "StrongCloudPass!123",
                role,
            )
            .expect("create account");
        let pair = state
            .session_token_manager
            .create_session(&acc.id, None, "dev_cloud_1", acc.role)
            .expect("issue token");
        (state, pair.access_token)
    }

    #[tokio::test]
    async fn cloud_roots_encrypt_persist_list_probe_and_delete_roundtrip() {
        let dav_url = spawn_mock_webdav().await;
        let (state, admin_token) =
            build_state_and_token("cloud_roots_roundtrip_db", AccountRole::HostAdmin).await;
        let app = router().with_state(state.clone());

        // 1. Live probe before save
        let probe_body = json!({
            "name": "Home Synology DAV",
            "access_mode": "ReadWrite",
            "credentials": {
                "provider": "web_dav",
                "endpoint": dav_url,
                "username": "media_user",
                "password": "super-secret-dav-password-999",
                "root": "/"
            }
        });
        let probe_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/storage/cloud-roots/probe")
                    .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(probe_body.to_string()))
                    .expect("req"),
            )
            .await
            .expect("probe resp");
        assert_eq!(probe_res.status(), StatusCode::OK);
        let probe_bytes = probe_res
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        let probe_json: CloudProbeResult =
            serde_json::from_slice(&probe_bytes).expect("parse probe result");
        assert!(
            probe_json.reachable,
            "expected reachable WebDAV probe: {probe_json:?}"
        );
        assert_eq!(probe_json.status, StorageRootStatus::Active);

        // 2. Enroll & encrypt into SQLite
        let create_body = json!({
            "name": "Home Synology DAV",
            "access_mode": "ReadWrite",
            "probe_before_save": true,
            "credentials": {
                "provider": "web_dav",
                "endpoint": dav_url,
                "username": "media_user",
                "password": "super-secret-dav-password-999",
                "root": "/"
            }
        });
        let create_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/storage/cloud-roots")
                    .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(create_body.to_string()))
                    .expect("req"),
            )
            .await
            .expect("create resp");
        let create_status = create_res.status();
        let create_bytes = create_res
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        let raw_http_json = String::from_utf8_lossy(&create_bytes);
        assert_eq!(
            create_status,
            StatusCode::CREATED,
            "create_cloud_root failed: {raw_http_json}"
        );
        assert!(!raw_http_json.contains("super-secret-dav-password-999"));
        let created: CloudStorageRootView =
            serde_json::from_slice(&create_bytes).expect("parse view");
        assert!(created.encrypted_at_rest);
        assert_eq!(created.provider, CloudProviderKind::WebDav);
        assert_eq!(created.status, StorageRootStatus::Active);

        // 3. Verify SQLite row stores ciphertext envelope and zero plaintext password
        let repo =
            CollectionsPlaylistsRepository::new(state.db.as_ref().expect("db").as_ref().clone());
        let rows = repo
            .list_collections(CLOUD_ROOT_PARTITION)
            .await
            .expect("list sql");
        let saved_row = rows
            .iter()
            .find(|r| r.collection.id == created.root_id)
            .expect("saved row in sqlite");
        assert!(saved_row
            .collection
            .description
            .contains(umh_crypto::CLOUD_SECRET_ENVELOPE_PREFIX));
        assert!(!saved_row
            .collection
            .description
            .contains("super-secret-dav-password-999"));

        // 4. Probe saved cloud root by ID (decrypts SQLite envelope under host seed)
        let saved_probe_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/storage/cloud-roots/{}/probe", created.root_id))
                    .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("saved probe resp");
        assert_eq!(saved_probe_res.status(), StatusCode::OK);

        // 5. Delete & shred encrypted credentials in SQLite
        let del_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/storage/cloud-roots/{}", created.root_id))
                    .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("del resp");
        assert_eq!(del_res.status(), StatusCode::OK);

        let list_res = app
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/storage/cloud-roots")
                    .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("list resp");
        assert_eq!(list_res.status(), StatusCode::OK);
        let list_bytes = list_res
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        let listed: Vec<CloudStorageRootView> = serde_json::from_slice(&list_bytes).expect("vec");
        assert!(listed.is_empty());
    }

    #[tokio::test]
    async fn cloud_root_admin_rbac_rejects_standard_user() {
        let (state, user_token) =
            build_state_and_token("cloud_roots_rbac_db", AccountRole::StandardUser).await;
        let app = router().with_state(state);
        let res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/storage/cloud-roots/probe")
                    .header(header::AUTHORIZATION, format!("Bearer {user_token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"access_mode":"ReadWrite","credentials":{"provider":"web_dav","endpoint":"https://dav.example.com","root":"/"}}"#,
                    ))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
    }
}
