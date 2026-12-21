//! Photo Albums CRUD, Streaming Batch ZIP Export, Batch Tag/Delete & Non-Destructive VFS Photo Editor (`Subphase 4.1.2`).

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::path::{Path as FsPath, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    extract::{Multipart, Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use umh_identity::AccountRole;
use umh_media::exif::parse_exif_from_file;
use umh_media::models::Photo;
use umh_storage::{
    clean_canonicalize, paths_match_prefix, probe_hardware_write_protection, FileVersionRecord,
    LocalFileSystemVfs, MutationEngine, PhotoAlbumWithItems, PhotoAlbumsRepository,
    StorageAccessMode, StorageCapabilities, StorageRootDescriptor, StorageRootId,
    StorageRootStatus, StorageSandbox, VersioningConfig, VfsPath, VirtualFileSystem,
};

use crate::{
    middleware::{
        acl::{can_read_file_path, require_root_write, resolve_root_id_for_path},
        auth::AuthenticatedSession,
        error::ApiErrorResponse,
    },
    state::AppState,
};

static OP_SEQ: AtomicU64 = AtomicU64::new(1);

fn epoch_to_iso_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!("{y:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Hydrated photo album returned to frontend clients.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HydratedPhotoAlbum {
    /// Unique album ID (`alb-...`).
    pub id: String,
    /// Owning viewer profile identifier.
    pub profile_id: String,
    /// Display title.
    pub name: String,
    /// Optional notes or description.
    pub description: String,
    /// Optional cover photo ID (filtered by ACL visibility).
    pub cover_photo_id: Option<String>,
    /// Creation timestamp.
    pub created_at: String,
    /// Last updated timestamp.
    pub updated_at: String,
    /// Number of ACL-visible photos inside this album.
    pub photo_count: usize,
    /// Ordered ACL-visible photo entries inside this album.
    pub photos: Vec<Photo>,
}

/// Request payload for creating a photo album (`POST /api/v1/photos/albums`).
#[derive(Debug, Clone, Deserialize)]
pub struct CreatePhotoAlbumRequest {
    /// Album title (`1..=80` chars).
    pub name: String,
    /// Optional description.
    #[serde(default)]
    pub description: String,
    /// Optional initial photo IDs to include.
    #[serde(default)]
    pub photo_ids: Vec<String>,
}

/// Request payload for updating a photo album (`PUT /api/v1/photos/albums/{id}`).
#[derive(Debug, Clone, Deserialize)]
pub struct UpdatePhotoAlbumRequest {
    /// Updated title.
    pub name: Option<String>,
    /// Updated description.
    pub description: Option<String>,
    /// Updated cover photo ID.
    pub cover_photo_id: Option<String>,
}

/// Request payload for adding multiple photos to an album (`POST /api/v1/photos/albums/{id}/items`).
#[derive(Debug, Clone, Deserialize)]
pub struct BatchPhotoIdsRequest {
    /// List of photo IDs (`photo-...`).
    pub photo_ids: Vec<String>,
}

/// Request payload for reordering album photos (`PUT /api/v1/photos/albums/{id}/reorder`).
#[derive(Debug, Clone, Deserialize)]
pub struct ReorderPhotoAlbumRequest {
    /// Ordered photo IDs (`photo-...`).
    pub photo_ids: Vec<String>,
}

/// Request payload for batch streaming ZIP export (`POST /api/v1/photos/batch/download`).
#[derive(Debug, Clone, Deserialize)]
pub struct BatchDownloadPhotosRequest {
    /// Selected photo IDs to package into a streaming `.zip`.
    pub photo_ids: Vec<String>,
    /// Optional archive filename stem.
    pub archive_name: Option<String>,
}

/// Request payload for batch tagging multiple photos (`POST /api/v1/photos/batch/tag`).
#[derive(Debug, Clone, Deserialize)]
pub struct BatchTagPhotosRequest {
    /// Target photo IDs.
    pub photo_ids: Vec<String>,
    /// Tag name to apply.
    pub tag: String,
}

/// Request payload for restoring an archived photo revision (`POST /api/v1/photos/{photo_id}/versions/restore`).
#[derive(Debug, Clone, Deserialize)]
pub struct RestorePhotoVersionRequest {
    /// Exact epoch timestamp in milliseconds of the archived version.
    pub version_timestamp_ms: u64,
}

fn require_albums_repo(state: &AppState) -> Result<PhotoAlbumsRepository, ApiErrorResponse> {
    let db = state.db.as_ref().ok_or_else(|| {
        ApiErrorResponse::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "DB_UNAVAILABLE",
            "Database persistence is required for photo albums",
        )
    })?;
    Ok(PhotoAlbumsRepository::new(db.as_ref().clone()))
}

fn hydrate_album(
    state: &AppState,
    session: &AuthenticatedSession,
    raw: PhotoAlbumWithItems,
) -> HydratedPhotoAlbum {
    let photo_lookup: HashMap<String, Photo> = state
        .media_catalog
        .read()
        .map(|cat| {
            cat.all_photos()
                .into_iter()
                .filter(|p| {
                    can_read_file_path(state, session.account_id(), session.role(), &p.file_id)
                })
                .map(|p| (p.id.clone(), p.clone()))
                .collect()
        })
        .unwrap_or_default();

    let photos: Vec<Photo> = raw
        .items
        .into_iter()
        .filter_map(|item| photo_lookup.get(&item.photo_id).cloned())
        .collect();

    let cover_photo_id = raw
        .album
        .cover_photo_id
        .filter(|cid| photos.iter().any(|p| &p.id == cid))
        .or_else(|| photos.first().map(|p| p.id.clone()));

    HydratedPhotoAlbum {
        id: raw.album.id,
        profile_id: raw.album.profile_id,
        name: raw.album.name,
        description: raw.album.description,
        cover_photo_id,
        created_at: raw.album.created_at,
        updated_at: raw.album.updated_at,
        photo_count: photos.len(),
        photos,
    }
}

fn resolve_authorized_photos(
    state: &AppState,
    session: &AuthenticatedSession,
    photo_ids: &[String],
) -> Result<Vec<Photo>, ApiErrorResponse> {
    if photo_ids.is_empty() {
        return Err(ApiErrorResponse::bad_request(
            "At least one photo_id must be specified",
        ));
    }
    if photo_ids.len() > 5000 {
        return Err(ApiErrorResponse::bad_request(
            "Batch operation supports at most 5,000 photos per request",
        ));
    }

    let catalog = state
        .media_catalog
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let mut seen = HashSet::new();
    let mut resolved = Vec::with_capacity(photo_ids.len());
    for pid in photo_ids {
        if !seen.insert(pid.clone()) {
            continue;
        }
        let photo = catalog.get_photo(pid).ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Photo '{pid}' not found in catalog"))
        })?;
        if !can_read_file_path(state, session.account_id(), session.role(), &photo.file_id) {
            return Err(ApiErrorResponse::forbidden(
                "MEDIA_ACL_DENIED",
                format!("You do not have permission to access photo '{pid}'"),
            ));
        }
        resolved.push(photo.clone());
    }
    Ok(resolved)
}

fn normalize_path_for_prefix(raw: &str) -> PathBuf {
    let p = FsPath::new(raw);
    if let Ok(canon) = clean_canonicalize(p) {
        return canon;
    }
    #[cfg(windows)]
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        return FsPath::new(stripped).to_path_buf();
    }
    p.to_path_buf()
}

struct ResolvedWritablePhoto {
    photo: Photo,
    root_id: String,
    is_readonly: bool,
    sandbox: StorageSandbox,
    vfs: LocalFileSystemVfs,
    vfs_path: VfsPath,
    versioning_enabled: bool,
}

fn resolve_photo_vfs_context(
    state: &AppState,
    session: &AuthenticatedSession,
    photo_id: &str,
) -> Result<ResolvedWritablePhoto, ApiErrorResponse> {
    let photo = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        catalog
            .get_photo(photo_id)
            .cloned()
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Photo '{photo_id}' not found")))?
    };

    if !can_read_file_path(state, session.account_id(), session.role(), &photo.file_id) {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to access photo '{photo_id}'"),
        ));
    }

    let root_id = resolve_root_id_for_path(state, &photo.file_id).ok_or_else(|| {
        ApiErrorResponse::bad_request("Photo does not reside inside an enrolled storage root")
    })?;

    let root = state.storage_manager.get_root(&root_id).ok_or_else(|| {
        ApiErrorResponse::not_found(format!("Storage root '{root_id}' not found"))
    })?;

    if root.status == StorageRootStatus::Offline {
        return Err(ApiErrorResponse::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ROOT_OFFLINE",
            format!("Storage root '{}' is offline", root.name),
        ));
    }

    let root_norm = normalize_path_for_prefix(&root.canonical_host_path);
    let file_norm = normalize_path_for_prefix(&photo.file_id);
    if !paths_match_prefix(&file_norm, &root_norm) {
        return Err(ApiErrorResponse::forbidden(
            "PATH_CONTAINMENT_VIOLATION",
            "Photo escapes storage root sandbox boundary",
        ));
    }
    let rel = file_norm.strip_prefix(&root_norm).map_err(|_| {
        ApiErrorResponse::internal_error("Failed to compute root-relative VFS path")
    })?;
    let rel_slashes = rel
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .collect::<Vec<_>>()
        .join("/");
    let vfs_path = VfsPath::new(&format!("/{rel_slashes}")).map_err(ApiErrorResponse::from)?;

    let descriptor = StorageRootDescriptor {
        id: StorageRootId::new(&root.root_id).map_err(ApiErrorResponse::from)?,
        name: root.name.clone(),
        canonical_host_path: root.canonical_host_path.clone(),
        storage_class: root.storage_class,
        access_mode: root.access_mode,
        status: root.status,
        quota_bytes: root.quota_bytes,
        used_bytes: root.used_bytes,
        available_bytes: root.available_bytes,
        created_at_epoch_secs: root.created_at,
        last_health_check_epoch_secs: root.updated_at,
    };
    let sandbox = StorageSandbox::new(descriptor).map_err(ApiErrorResponse::from)?;
    let vfs = LocalFileSystemVfs::new(sandbox.clone(), StorageCapabilities::standard_local());

    let hw_locked =
        probe_hardware_write_protection(FsPath::new(&root.canonical_host_path)).unwrap_or(false);
    let acl_writable =
        require_root_write(state, session.account_id(), session.role(), &root.root_id).is_ok();
    let is_readonly = session.claims.role == AccountRole::GuestUser
        || root.access_mode == StorageAccessMode::ReadOnly
        || root.status == StorageRootStatus::ReadOnlyLocked
        || hw_locked
        || !acl_writable;

    Ok(ResolvedWritablePhoto {
        photo,
        root_id: root.root_id,
        is_readonly,
        sandbox,
        vfs,
        vfs_path,
        versioning_enabled: root.versioning_enabled,
    })
}

fn assert_writable_context(ctx: &ResolvedWritablePhoto) -> Result<(), ApiErrorResponse> {
    if ctx.is_readonly {
        return Err(ApiErrorResponse::forbidden(
            "READ_ONLY_VIOLATION",
            format!(
                "Storage root '{}' is read-only or write permission is denied for this photo",
                ctx.root_id
            ),
        ));
    }
    Ok(())
}

async fn invalidate_photo_thumb_cache(state: &AppState, photo_id: &str) {
    let thumbs_dir = state.artwork_dir().join("thumbs");
    let safe_id: String = photo_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    for size in [320u32, 1080u32] {
        let _ = tokio::fs::remove_file(thumbs_dir.join(format!("{safe_id}_{size}.webp"))).await;
    }
}

/// Lists all profile-owned photo albums: `GET /api/v1/photos/albums`.
pub async fn list_photo_albums(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let repo = require_albums_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let rows = repo
        .list_albums(profile_id)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    let albums: Vec<HydratedPhotoAlbum> = rows
        .into_iter()
        .map(|r| hydrate_album(&state, &session, r))
        .collect();
    Ok((StatusCode::OK, Json(json!({ "albums": albums }))).into_response())
}

/// Creates a new photo album owned by the active profile: `POST /api/v1/photos/albums`.
pub async fn create_photo_album(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<CreatePhotoAlbumRequest>,
) -> Result<Response, ApiErrorResponse> {
    let name = req.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(ApiErrorResponse::bad_request(
            "Album name must be between 1 and 80 characters",
        ));
    }

    let authorized = if req.photo_ids.is_empty() {
        Vec::new()
    } else {
        resolve_authorized_photos(&state, &session, &req.photo_ids)?
            .into_iter()
            .map(|p| p.id)
            .collect()
    };

    let repo = require_albums_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let created = repo
        .create_album(profile_id, name, req.description.trim(), &authorized)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let hydrated = hydrate_album(&state, &session, created);
    Ok((StatusCode::CREATED, Json(hydrated)).into_response())
}

/// Updates an existing profile-owned album: `PUT /api/v1/photos/albums/{id}`.
pub async fn update_photo_album(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
    Json(req): Json<UpdatePhotoAlbumRequest>,
) -> Result<Response, ApiErrorResponse> {
    if let Some(ref name) = req.name {
        let trimmed = name.trim();
        if trimmed.is_empty() || trimmed.len() > 80 {
            return Err(ApiErrorResponse::bad_request(
                "Album name must be between 1 and 80 characters",
            ));
        }
    }
    let repo = require_albums_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let updated = repo
        .update_album(
            profile_id,
            &id,
            req.name.as_deref().map(str::trim),
            req.description.as_deref().map(str::trim),
            req.cover_photo_id.as_deref(),
        )
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Photo album '{id}' not found")))?;

    Ok((
        StatusCode::OK,
        Json(hydrate_album(&state, &session, updated)),
    )
        .into_response())
}

/// Deletes a profile-owned photo album (never deletes underlying photo files): `DELETE /api/v1/photos/albums/{id}`.
pub async fn delete_photo_album(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let repo = require_albums_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let deleted = repo
        .delete_album(profile_id, &id)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    if !deleted {
        return Err(ApiErrorResponse::not_found(format!(
            "Photo album '{id}' not found"
        )));
    }
    Ok((StatusCode::OK, Json(json!({ "deleted": true, "id": id }))).into_response())
}

/// Adds one or more ACL-authorized photos to an album: `POST /api/v1/photos/albums/{id}/items`.
pub async fn add_photos_to_album(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
    Json(req): Json<BatchPhotoIdsRequest>,
) -> Result<Response, ApiErrorResponse> {
    let resolved: Vec<String> = resolve_authorized_photos(&state, &session, &req.photo_ids)?
        .into_iter()
        .map(|p| p.id)
        .collect();
    let repo = require_albums_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let updated = repo
        .add_photos(profile_id, &id, &resolved)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Photo album '{id}' not found")))?;

    Ok((
        StatusCode::OK,
        Json(hydrate_album(&state, &session, updated)),
    )
        .into_response())
}

/// Removes one photo from an album: `DELETE /api/v1/photos/albums/{id}/items/{photo_id}`.
pub async fn remove_photo_from_album(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path((id, photo_id)): Path<(String, String)>,
) -> Result<Response, ApiErrorResponse> {
    let repo = require_albums_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let updated = repo
        .remove_photo(profile_id, &id, &photo_id)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Photo album '{id}' not found")))?;

    Ok((
        StatusCode::OK,
        Json(hydrate_album(&state, &session, updated)),
    )
        .into_response())
}

/// Reorders photos inside an album: `PUT /api/v1/photos/albums/{id}/reorder`.
pub async fn reorder_photo_album(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
    Json(req): Json<ReorderPhotoAlbumRequest>,
) -> Result<Response, ApiErrorResponse> {
    let repo = require_albums_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let updated = repo
        .reorder_album(profile_id, &id, &req.photo_ids)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Photo album '{id}' not found")))?;

    Ok((
        StatusCode::OK,
        Json(hydrate_album(&state, &session, updated)),
    )
        .into_response())
}

fn sanitize_zip_entry_name(raw_path: &str, used: &mut HashSet<String>) -> String {
    let base = FsPath::new(raw_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("photo.jpg");
    let clean: String = base
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || c == '\0' {
                '_'
            } else {
                c
            }
        })
        .collect();
    if used.insert(clean.to_lowercase()) {
        return clean;
    }
    let stem = FsPath::new(&clean)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("photo");
    let ext = FsPath::new(&clean).extension().and_then(|s| s.to_str());
    for n in 2..=10_000 {
        let candidate = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({n}).{e}"),
            _ => format!("{stem} ({n})"),
        };
        if used.insert(candidate.to_lowercase()) {
            return candidate;
        }
    }
    format!("{}.jpg", OP_SEQ.fetch_add(1, Ordering::Relaxed))
}

/// Streams multiple selected photos as an uncompressed (`STORE`) PKZIP archive in bounded `64 KiB` chunks (`O(1)` memory):
/// `POST /api/v1/photos/batch/download`.
pub async fn batch_download_photos_zip(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<BatchDownloadPhotosRequest>,
) -> Result<Response, ApiErrorResponse> {
    let photos = resolve_authorized_photos(&state, &session, &req.photo_ids)?;
    let mut used_names = HashSet::with_capacity(photos.len());
    let mut entries: Vec<(PathBuf, String)> = Vec::with_capacity(photos.len());

    for photo in photos {
        let p = PathBuf::from(&photo.file_id);
        let meta = tokio::fs::metadata(&p).await.map_err(|_| {
            ApiErrorResponse::not_found(format!("Source file missing for photo '{}'", photo.id))
        })?;
        if meta.len() > u64::from(u32::MAX) {
            return Err(ApiErrorResponse::bad_request(format!(
                "Photo '{}' exceeds 4 GiB ZIP32 entry limit",
                photo.title
            )));
        }
        let zip_name = sanitize_zip_entry_name(&photo.file_id, &mut used_names);
        entries.push((p, zip_name));
    }

    let safe_archive_stem = crate::routes::zip_stream::sanitize_archive_stem(
        req.archive_name.as_deref(),
        "umh-photos-export",
    );
    Ok(crate::routes::zip_stream::stream_zip_archive(
        entries,
        &safe_archive_stem,
    ))
}

/// Applies a tag across multiple selected photos: `POST /api/v1/photos/batch/tag`.
pub async fn batch_tag_photos(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<BatchTagPhotosRequest>,
) -> Result<Response, ApiErrorResponse> {
    let clean_tag = req.tag.trim().to_lowercase();
    if clean_tag.is_empty() || clean_tag.len() > 32 {
        return Err(ApiErrorResponse::bad_request(
            "Tag must be between 1 and 32 characters",
        ));
    }

    let photos = resolve_authorized_photos(&state, &session, &req.photo_ids)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let created_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string();

    {
        let mut map = state
            .user_tags
            .write()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        for photo in &photos {
            let entry = map
                .entry((profile_id.to_string(), photo.id.clone()))
                .or_default();
            if !entry.contains(&clean_tag) {
                entry.push(clean_tag.clone());
                entry.sort();
            }
        }
    }

    for photo in &photos {
        state
            .persist_tag_add(profile_id, &photo.id, &clean_tag, &created_at)
            .await;
    }

    Ok((
        StatusCode::OK,
        Json(json!({ "tagged_count": photos.len(), "tag": clean_tag })),
    )
        .into_response())
}

/// Deletes multiple selected photos from writable roots, strictly rejecting ReadOnly roots:
/// `POST /api/v1/photos/batch/delete`.
pub async fn batch_delete_photos(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<BatchPhotoIdsRequest>,
) -> Result<Response, ApiErrorResponse> {
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot delete photos",
        ));
    }

    let authorized = resolve_authorized_photos(&state, &session, &req.photo_ids)?;
    let mut contexts = Vec::with_capacity(authorized.len());
    for photo in &authorized {
        let ctx = resolve_photo_vfs_context(&state, &session, &photo.id)?;
        assert_writable_context(&ctx)?;
        contexts.push(ctx);
    }

    let mut deleted_ids = Vec::with_capacity(contexts.len());
    for ctx in &contexts {
        ctx.vfs
            .delete_file(&ctx.vfs_path)
            .await
            .map_err(ApiErrorResponse::from)?;
        deleted_ids.push(ctx.photo.id.clone());
    }

    {
        let mut catalog = state
            .media_catalog
            .write()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        for pid in &deleted_ids {
            catalog.remove_photo(pid);
        }
    }

    for pid in &deleted_ids {
        invalidate_photo_thumb_cache(&state, pid).await;
    }

    if let Ok(repo) = require_albums_repo(&state) {
        let _ = repo.purge_deleted_photo_ids(&deleted_ids).await;
    }

    state.persist_catalog_snapshot_and_mtimes().await;

    Ok((
        StatusCode::OK,
        Json(json!({ "deleted_count": deleted_ids.len(), "deleted_ids": deleted_ids })),
    )
        .into_response())
}

/// Lists historical `.umh-versions` snapshots and ReadOnly edit status for a photo:
/// `GET /api/v1/photos/{photo_id}/versions`.
pub async fn list_photo_versions(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(photo_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let ctx = resolve_photo_vfs_context(&state, &session, &photo_id)?;
    let engine = MutationEngine::new(ctx.sandbox, VersioningConfig::enabled(10, Some(90)));
    let versions: Vec<FileVersionRecord> = engine
        .list_versions(&ctx.vfs_path)
        .map_err(ApiErrorResponse::from)?;

    Ok((
        StatusCode::OK,
        Json(json!({
            "photo_id": photo_id,
            "root_id": ctx.root_id,
            "is_readonly": ctx.is_readonly,
            "versioning_enabled": ctx.versioning_enabled,
            "versions": versions
        })),
    )
        .into_response())
}

/// Restores an archived original photo version via VFS versioning:
/// `POST /api/v1/photos/{photo_id}/versions/restore`.
pub async fn restore_photo_version(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(photo_id): Path<String>,
    Json(req): Json<RestorePhotoVersionRequest>,
) -> Result<Response, ApiErrorResponse> {
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot restore photo versions",
        ));
    }

    let ctx = resolve_photo_vfs_context(&state, &session, &photo_id)?;
    assert_writable_context(&ctx)?;

    let engine = MutationEngine::new(ctx.sandbox, VersioningConfig::enabled(10, Some(90)));
    let meta = engine
        .restore_version(&ctx.vfs_path, req.version_timestamp_ms)
        .map_err(ApiErrorResponse::from)?;

    let parsed = parse_exif_from_file(FsPath::new(&ctx.photo.file_id));
    let updated_photo = {
        let mut catalog = state
            .media_catalog
            .write()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        if let Some(existing) = catalog.get_photo(&photo_id).cloned() {
            let mut next = existing;
            if let Some(w) = parsed.width {
                next.width = w.max(1);
            }
            if let Some(h) = parsed.height {
                next.height = h.max(1);
            }
            catalog.insert_photo(next.clone());
            Some(next)
        } else {
            None
        }
    };

    invalidate_photo_thumb_cache(&state, &photo_id).await;
    state.persist_catalog_snapshot_and_mtimes().await;

    let versions = engine
        .list_versions(&ctx.vfs_path)
        .map_err(ApiErrorResponse::from)?;

    Ok((
        StatusCode::OK,
        Json(json!({
            "status": "restored",
            "photo": updated_photo,
            "size_bytes": meta.size_bytes,
            "versions": versions
        })),
    )
        .into_response())
}

fn next_unique_copy_vfs_path(
    sandbox: &StorageSandbox,
    orig: &VfsPath,
    ext: &str,
) -> Result<VfsPath, ApiErrorResponse> {
    let clean_ext = match ext.to_ascii_lowercase().as_str() {
        "png" => "png",
        "webp" => "webp",
        _ => "jpg",
    };
    let parent = orig
        .parent()
        .or_else(|| VfsPath::new("/").ok())
        .unwrap_or_else(|| orig.clone());
    let orig_name = orig.file_name().unwrap_or("photo");
    let stem = FsPath::new(orig_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("photo");
    let clean_stem = stem.strip_suffix(".edited").unwrap_or(stem);

    for idx in 1..=500 {
        let candidate_name = if idx == 1 {
            format!("{clean_stem}.edited.{clean_ext}")
        } else {
            format!("{clean_stem}.edited_{idx}.{clean_ext}")
        };
        let candidate_vfs = parent
            .join(&candidate_name)
            .map_err(ApiErrorResponse::from)?;
        let host_path = sandbox
            .resolve_vfs_path(&candidate_vfs)
            .map_err(ApiErrorResponse::from)?;
        if !host_path.exists() {
            return Ok(candidate_vfs);
        }
    }

    Err(ApiErrorResponse::bad_request(
        "Too many edited copies exist for this photo",
    ))
}

/// Saves non-destructive photo adjustments/crop from the web editor via crash-safe VFS staging & versioning:
/// `POST /api/v1/photos/{photo_id}/edit` (`multipart/form-data` fields: `file`, `mode=copy|version`, `format=jpg|png|webp`).
pub async fn save_photo_edit(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(photo_id): Path<String>,
    mut multipart: Multipart,
) -> Result<Response, ApiErrorResponse> {
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot save edited photos",
        ));
    }

    let ctx = resolve_photo_vfs_context(&state, &session, &photo_id)?;
    assert_writable_context(&ctx)?;

    let mut image_bytes: Option<Vec<u8>> = None;
    let mut mode = "copy".to_string();
    let mut out_ext = "jpg".to_string();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiErrorResponse::bad_request(e.to_string()))?
    {
        match field.name() {
            Some("file") => {
                let data = field
                    .bytes()
                    .await
                    .map_err(|e| ApiErrorResponse::bad_request(e.to_string()))?;
                if !data.is_empty() {
                    image_bytes = Some(data.to_vec());
                }
            }
            Some("mode") => {
                if let Ok(v) = field.text().await {
                    let norm = v.trim().to_ascii_lowercase();
                    if norm == "version" || norm == "copy" {
                        mode = norm;
                    }
                }
            }
            Some("format") => {
                if let Ok(v) = field.text().await {
                    let norm = v.trim().to_ascii_lowercase();
                    if matches!(norm.as_str(), "jpg" | "jpeg" | "png" | "webp") {
                        out_ext = if norm == "jpeg" {
                            "jpg".to_string()
                        } else {
                            norm
                        };
                    }
                }
            }
            _ => {}
        }
    }

    let raw_bytes = image_bytes
        .ok_or_else(|| ApiErrorResponse::bad_request("Multipart field 'file' is required"))?;

    // Guarantee original file is archived cleanly into `.umh-versions` when mode == "version"
    let engine = MutationEngine::new(ctx.sandbox.clone(), VersioningConfig::enabled(10, Some(90)));
    let target_vfs = if mode == "version" {
        ctx.vfs_path.clone()
    } else {
        next_unique_copy_vfs_path(&ctx.sandbox, &ctx.vfs_path, &out_ext)?
    };

    let digest: [u8; 32] = *blake3::hash(&raw_bytes).as_bytes();
    let seq = OP_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let upload_id = format!("edit_{}_{}", nanos & 0xFFFF_FFFF, seq);

    let staging = engine
        .init_staging_session(&upload_id, &target_vfs, Some(digest))
        .map_err(ApiErrorResponse::from)?;
    staging
        .write_chunk(0, &raw_bytes)
        .map_err(ApiErrorResponse::from)?;
    engine
        .commit_staging_session(staging)
        .map_err(ApiErrorResponse::from)?;

    let dest_host_path = ctx
        .sandbox
        .resolve_vfs_path(&target_vfs)
        .map_err(ApiErrorResponse::from)?;
    let parsed_new = parse_exif_from_file(&dest_host_path);

    let saved_photo = if mode == "version" {
        let updated = {
            let mut catalog = state
                .media_catalog
                .write()
                .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
            let mut next = ctx.photo.clone();
            next.width = parsed_new.width.unwrap_or(next.width).max(1);
            next.height = parsed_new.height.unwrap_or(next.height).max(1);
            catalog.insert_photo(next.clone());
            next
        };
        invalidate_photo_thumb_cache(&state, &photo_id).await;
        updated
    } else {
        let dest_str = dest_host_path.to_string_lossy().to_string();
        let hash_hex = blake3::hash(dest_str.as_bytes()).to_hex().to_string();
        let new_id = format!("photo-{}", &hash_hex[..16]);
        let stem = dest_host_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Edited Photo")
            .replace(['.', '_'], " ");
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let new_photo = Photo {
            id: new_id,
            file_id: dest_str,
            title: stem.trim().to_string(),
            date_taken: parsed_new
                .date_taken
                .or_else(|| ctx.photo.date_taken.clone())
                .or_else(|| Some(epoch_to_iso_utc(secs))),
            width: parsed_new.width.unwrap_or(ctx.photo.width).max(1),
            height: parsed_new.height.unwrap_or(ctx.photo.height).max(1),
            orientation: None,
            camera_make: parsed_new
                .camera_make
                .or_else(|| ctx.photo.camera_make.clone()),
            camera_model: parsed_new
                .camera_model
                .or_else(|| ctx.photo.camera_model.clone()),
            lens_model: parsed_new
                .lens_model
                .or_else(|| ctx.photo.lens_model.clone()),
            iso: parsed_new.iso.or(ctx.photo.iso),
            exposure_time_sec: parsed_new.exposure_time_sec.or(ctx.photo.exposure_time_sec),
            f_number: parsed_new.f_number.or(ctx.photo.f_number),
            focal_length_mm: parsed_new.focal_length_mm.or(ctx.photo.focal_length_mm),
            has_gps: ctx.photo.has_gps,
            gps_latitude: parsed_new.gps_latitude.or(ctx.photo.gps_latitude),
            gps_longitude: parsed_new.gps_longitude.or(ctx.photo.gps_longitude),
            gps_altitude_m: parsed_new.gps_altitude_m.or(ctx.photo.gps_altitude_m),
            thumbnail_path: None,
        };
        let mut catalog = state
            .media_catalog
            .write()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        catalog.insert_photo(new_photo.clone());
        new_photo
    };

    state.persist_catalog_snapshot_and_mtimes().await;

    let versions = engine.list_versions(&ctx.vfs_path).unwrap_or_default();

    Ok((
        StatusCode::OK,
        Json(json!({
            "saved_mode": mode,
            "photo": saved_photo,
            "versions": versions
        })),
    )
        .into_response())
}

/// Standard RPC router for photo albums, batch tag/delete, and non-destructive editing (`Subphase 4.1.2`).
pub fn standard_router() -> Router<AppState> {
    Router::new()
        .route(
            "/photos/albums",
            get(list_photo_albums).post(create_photo_album),
        )
        .route(
            "/photos/albums/{id}",
            put(update_photo_album).delete(delete_photo_album),
        )
        .route("/photos/albums/{id}/items", post(add_photos_to_album))
        .route(
            "/photos/albums/{id}/items/{photo_id}",
            axum::routing::delete(remove_photo_from_album),
        )
        .route("/photos/albums/{id}/reorder", put(reorder_photo_album))
        .route("/photos/batch/tag", post(batch_tag_photos))
        .route("/photos/batch/delete", post(batch_delete_photos))
        .route("/photos/{photo_id}/edit", post(save_photo_edit))
        .route("/photos/{photo_id}/versions", get(list_photo_versions))
        .route(
            "/photos/{photo_id}/versions/restore",
            post(restore_photo_version),
        )
}

/// Streaming router outside the short RPC timeout layer for large batch ZIP downloads (`Subphase 4.1.2`).
pub fn streaming_router() -> Router<AppState> {
    Router::new().route("/photos/batch/download", post(batch_download_photos_zip))
}
