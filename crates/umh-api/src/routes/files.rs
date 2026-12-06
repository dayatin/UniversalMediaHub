//! Universal Remote File Access & Storage Studio VFS endpoints (`FR-FIL-001`..`008`, `FR-STR-001`..`007`, `FR-IAM-008`).
//!
//! Provides:
//! - VFS directory browsing (`GET /api/v1/files/browse`).
//! - File download with byte-range slicing (`GET /api/v1/files/download`) supporting HTTP 206 Partial Content.
//! - File metadata and BLAKE3 checksum inspection (`GET /api/v1/files/metadata`).
//! - Chunked resumable upload staging (`POST /api/v1/files/upload/init`, `PUT /api/v1/files/upload/{id}/chunk/{idx}`, `POST /api/v1/files/upload/{id}/commit`, `DELETE /api/v1/files/upload/{id}`).
//! - Crash-safe atomic directory mutation (`POST /api/v1/files/mkdir`, `DELETE /api/v1/files/delete`, `POST /api/v1/files/rename`, `POST /api/v1/files/copy`).
//! - File versioning retention and historical restoration (`GET /api/v1/files/versions`, `POST /api/v1/files/versions/restore`) (`AMB-03`).
//! - Cross-root file searching (`GET /api/v1/files/search`).

#![forbid(unsafe_code)]

use axum::{
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use futures_util::stream;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path as StdPath;
use tracing::{debug, info};
use umh_identity::AccountRole;
use umh_storage::{
    guess_mime_type, ActiveUploadSession, FileVersionRecord, LocalFileSystemVfs, MutationEngine,
    StorageAccessMode, StorageCapabilities, StorageRootDescriptor, StorageRootId,
    StorageRootStatus, StorageRootView, StorageSandbox, VersioningConfig, VfsFileType, VfsPath,
    VirtualFileSystem,
};

use crate::{
    middleware::{auth::AuthenticatedSession, error::ApiErrorResponse},
    state::AppState,
};

/// Router constructing all file browsing, transfer, and mutation endpoints.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/files/browse", get(browse_directory))
        .route("/files/download", get(download_file))
        .route("/files/metadata", get(get_file_metadata))
        .route("/files/upload/init", post(init_upload))
        .route(
            "/files/upload/{upload_id}/chunk/{chunk_index}",
            put(upload_chunk),
        )
        .route("/files/upload/{upload_id}/commit", post(commit_upload))
        .route("/files/upload/{upload_id}", delete(abort_upload))
        .route("/files/mkdir", post(create_directory))
        .route("/files/delete", delete(delete_entry))
        .route("/files/rename", post(rename_entry))
        .route("/files/copy", post(copy_entry))
        .route("/files/versions", get(list_file_versions))
        .route("/files/versions/restore", post(restore_file_version))
        .route("/files/search", get(search_files))
}

/// Helper resolving an enrolled storage root, local VFS provider, and containment sandbox.
fn resolve_vfs_and_sandbox(
    state: &AppState,
    root_id: &str,
) -> Result<(LocalFileSystemVfs, StorageSandbox, StorageRootView), ApiErrorResponse> {
    let root = state.storage_manager.get_root(root_id).ok_or_else(|| {
        ApiErrorResponse::not_found(format!("Storage root '{root_id}' not found"))
    })?;

    if root.status == StorageRootStatus::Offline {
        return Err(ApiErrorResponse::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ROOT_OFFLINE",
            format!("Storage root '{}' is offline", root.name),
        ));
    }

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
    let caps = StorageCapabilities::standard_local();
    let vfs = LocalFileSystemVfs::new(sandbox.clone(), caps);

    Ok((vfs, sandbox, root))
}

/// Helper constructing a mutation engine for a verified storage root.
fn resolve_mutation_engine(sandbox: StorageSandbox, root: &StorageRootView) -> MutationEngine {
    MutationEngine::new(
        sandbox,
        VersioningConfig {
            enabled: root.versioning_enabled,
            max_versions_per_file: 5,
            max_age_days: Some(30),
        },
    )
}

/// Query parameters for directory browsing (`FR-FIL-001`).
#[derive(Debug, Clone, Deserialize)]
pub struct BrowseQueryParams {
    /// Storage root ID to browse.
    pub root_id: String,
    /// Relative virtual directory path (defaults to root "/").
    pub path: Option<String>,
}

/// Representation of an individual file or directory item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileItemView {
    /// File or directory name.
    pub name: String,
    /// Canonical relative virtual path.
    pub path: String,
    /// "file" or "directory".
    pub file_type: String,
    /// Size in bytes (0 for directories).
    pub size_bytes: u64,
    /// Last modified epoch timestamp in seconds.
    pub modified_epoch_secs: u64,
    /// Inferred MIME type.
    pub mime_type: Option<String>,
    /// Whether this file or root is read-only locked.
    pub is_readonly: bool,
}

/// Response payload for directory browsing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowseDirectoryResponse {
    /// Storage root identifier.
    pub root_id: String,
    /// Current virtual directory path.
    pub current_path: String,
    /// Parent virtual path if not root.
    pub parent_path: Option<String>,
    /// Sorted directory entries.
    pub entries: Vec<FileItemView>,
    /// Total count of entries in this directory.
    pub total_count: usize,
}

/// Browses a directory in an enrolled storage root (`FR-FIL-001`).
pub async fn browse_directory(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
    Query(query): Query<BrowseQueryParams>,
) -> Result<Json<BrowseDirectoryResponse>, ApiErrorResponse> {
    let (vfs, _, root) = resolve_vfs_and_sandbox(&state, &query.root_id)?;

    let raw_path = query.path.as_deref().unwrap_or("/");
    let vfs_path = VfsPath::new(raw_path).map_err(ApiErrorResponse::from)?;

    let entries = vfs
        .read_dir(&vfs_path)
        .await
        .map_err(ApiErrorResponse::from)?;

    let mut items: Vec<FileItemView> = entries
        .into_iter()
        .map(|e| {
            let file_type = if e.metadata.file_type == VfsFileType::Directory {
                "directory".to_string()
            } else {
                "file".to_string()
            };

            let mime = if e.metadata.file_type == VfsFileType::Directory {
                None
            } else {
                guess_mime_type(&e.name)
            };

            FileItemView {
                name: e.name,
                path: e.path.as_str().to_string(),
                file_type,
                size_bytes: e.metadata.size_bytes,
                modified_epoch_secs: e.metadata.modified_at_utc_ms.unwrap_or(0) / 1000,
                mime_type: mime,
                is_readonly: e.metadata.is_readonly
                    || root.access_mode == StorageAccessMode::ReadOnly,
            }
        })
        .collect();

    // Sort: directories first, then alphabetical by name
    items.sort_by(
        |a, b| match (a.file_type == "directory", b.file_type == "directory") {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        },
    );

    let parent_path = vfs_path.parent().map(|p| p.as_str().to_string());

    Ok(Json(BrowseDirectoryResponse {
        root_id: query.root_id,
        current_path: vfs_path.as_str().to_string(),
        parent_path,
        total_count: items.len(),
        entries: items,
    }))
}

/// Query parameters for downloading a file (`FR-FIL-001`).
#[derive(Debug, Clone, Deserialize)]
pub struct DownloadQueryParams {
    /// Storage root ID.
    pub root_id: String,
    /// Relative virtual file path.
    pub path: String,
}

/// Streams a bounded byte range from a VFS file in 256 KB chunks to prevent OOM on large files.
fn stream_vfs_range(vfs: LocalFileSystemVfs, vfs_path: VfsPath, start: u64, length: u64) -> Body {
    const CHUNK_SIZE: usize = 256 * 1024;
    let byte_stream = stream::try_unfold(
        (vfs, vfs_path, start, length),
        |(vfs, path, offset, remaining)| async move {
            if remaining == 0 {
                return Ok::<_, std::io::Error>(None);
            }
            let to_read = remaining.min(CHUNK_SIZE as u64) as usize;
            let bytes = vfs
                .read_range(&path, offset, to_read)
                .await
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            if bytes.is_empty() {
                return Ok(None);
            }
            let n = bytes.len() as u64;
            Ok(Some((
                Bytes::from(bytes),
                (vfs, path, offset + n, remaining.saturating_sub(n)),
            )))
        },
    );
    Body::from_stream(byte_stream)
}

/// Verifies that the authenticated caller owns the specified upload session or holds Admin privileges.
fn ensure_upload_owner(
    state: &AppState,
    upload_id: &str,
    session: &AuthenticatedSession,
) -> Result<(), ApiErrorResponse> {
    if session.is_admin() {
        return Ok(());
    }
    if let Ok(owners) = state.upload_owners.read() {
        if let Some(owner_id) = owners.get(upload_id) {
            if owner_id != session.account_id() {
                return Err(ApiErrorResponse::forbidden(
                    "UPLOAD_OWNERSHIP_REQUIRED",
                    "Upload session belongs to another account",
                ));
            }
        }
    }
    Ok(())
}

/// Downloads a file with byte-range slicing (`FR-FIL-001`) supporting HTTP 206 Partial Content.
pub async fn download_file(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
    headers: HeaderMap,
    Query(query): Query<DownloadQueryParams>,
) -> Result<Response, ApiErrorResponse> {
    let (vfs, _, _) = resolve_vfs_and_sandbox(&state, &query.root_id)?;
    let vfs_path = VfsPath::new(&query.path).map_err(ApiErrorResponse::from)?;

    let meta = vfs
        .metadata(&vfs_path)
        .await
        .map_err(ApiErrorResponse::from)?;
    if meta.file_type == VfsFileType::Directory {
        return Err(ApiErrorResponse::bad_request(
            "Cannot download a directory directly; specify a file path",
        ));
    }

    let total_size = meta.size_bytes;
    let filename = vfs_path.file_name().unwrap_or("file").to_string();
    let mime = guess_mime_type(&filename).unwrap_or_else(|| "application/octet-stream".to_string());

    let range_header = headers.get(header::RANGE).and_then(|v| v.to_str().ok());

    if let Some(range_str) = range_header {
        if let Some(spec) = range_str.strip_prefix("bytes=") {
            let parts: Vec<&str> = spec.split('-').collect();
            if parts.len() == 2 {
                let start: u64 = parts[0].parse().unwrap_or(0);
                let end: u64 = if parts[1].is_empty() {
                    total_size.saturating_sub(1)
                } else {
                    parts[1]
                        .parse()
                        .unwrap_or(total_size.saturating_sub(1))
                        .min(total_size.saturating_sub(1))
                };

                if start <= end && start < total_size {
                    let length = end - start + 1;
                    let body = stream_vfs_range(vfs, vfs_path, start, length);

                    return Ok((
                        StatusCode::PARTIAL_CONTENT,
                        [
                            (header::CONTENT_TYPE, &mime[..]),
                            (header::ACCEPT_RANGES, "bytes"),
                            (
                                header::CONTENT_RANGE,
                                &format!("bytes {start}-{end}/{total_size}")[..],
                            ),
                            (header::CONTENT_LENGTH, &length.to_string()[..]),
                        ],
                        body,
                    )
                        .into_response());
                } else {
                    return Ok((
                        StatusCode::RANGE_NOT_SATISFIABLE,
                        [
                            (header::ACCEPT_RANGES, "bytes"),
                            (header::CONTENT_RANGE, &format!("bytes */{total_size}")[..]),
                        ],
                        Body::empty(),
                    )
                        .into_response());
                }
            }
        }
    }

    // Full 200 OK streamed download
    let body = stream_vfs_range(vfs, vfs_path, 0, total_size);

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, &mime[..]),
            (header::ACCEPT_RANGES, "bytes"),
            (header::CONTENT_LENGTH, &total_size.to_string()[..]),
            (
                header::CONTENT_DISPOSITION,
                &format!("attachment; filename=\"{filename}\"")[..],
            ),
        ],
        body,
    )
        .into_response())
}

/// Query parameters for inspecting file metadata and checksum.
#[derive(Debug, Clone, Deserialize)]
pub struct MetadataQueryParams {
    /// Storage root ID.
    pub root_id: String,
    /// Relative virtual path.
    pub path: String,
}

/// Response payload containing detailed file metadata and BLAKE3 hash.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMetadataResponse {
    /// Storage root ID.
    pub root_id: String,
    /// Relative virtual path.
    pub path: String,
    /// Inferred file name.
    pub name: String,
    /// File type: "file" or "directory".
    pub file_type: String,
    /// File size in bytes.
    pub size_bytes: u64,
    /// Last modified epoch timestamp in seconds.
    pub modified_epoch_secs: u64,
    /// BLAKE3 hex digest (computed for regular files).
    pub blake3_hex: Option<String>,
    /// Inferred MIME type.
    pub mime_type: Option<String>,
    /// Read-only status.
    pub is_readonly: bool,
}

/// Queries metadata and BLAKE3 checksum for a file or directory (`FR-FIL-004`).
pub async fn get_file_metadata(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
    Query(query): Query<MetadataQueryParams>,
) -> Result<Json<FileMetadataResponse>, ApiErrorResponse> {
    let (vfs, _, root) = resolve_vfs_and_sandbox(&state, &query.root_id)?;
    let vfs_path = VfsPath::new(&query.path).map_err(ApiErrorResponse::from)?;

    let meta = vfs
        .metadata(&vfs_path)
        .await
        .map_err(ApiErrorResponse::from)?;
    let filename = vfs_path.file_name().unwrap_or("file").to_string();

    let (file_type, blake3_hex) = if meta.file_type == VfsFileType::Directory {
        ("directory".to_string(), None)
    } else {
        let hash = vfs.compute_blake3(&vfs_path).await.ok().map(hex::encode);
        ("file".to_string(), hash)
    };

    let mime = guess_mime_type(&filename);

    Ok(Json(FileMetadataResponse {
        root_id: query.root_id,
        path: vfs_path.as_str().to_string(),
        name: filename,
        file_type,
        size_bytes: meta.size_bytes,
        modified_epoch_secs: meta.modified_at_utc_ms.unwrap_or(0) / 1000,
        blake3_hex,
        mime_type: mime,
        is_readonly: meta.is_readonly || root.access_mode == StorageAccessMode::ReadOnly,
    }))
}

/// Request payload to initiate a chunked upload session (`FR-FIL-004`).
#[derive(Debug, Clone, Deserialize)]
pub struct UploadInitRequest {
    /// Target storage root ID.
    pub root_id: String,
    /// Destination virtual path beneath root.
    pub path: String,
    /// Total expected file size in bytes.
    pub total_size_bytes: u64,
    /// Optional expected BLAKE3 hex digest for integrity verification.
    pub expected_blake3: Option<String>,
    /// Preferred chunk size in bytes (defaults to 4 MB).
    pub chunk_size_bytes: Option<usize>,
}

/// Response payload following upload initialization.
#[derive(Debug, Clone, Serialize)]
pub struct UploadInitResponse {
    /// Unique upload identifier.
    pub upload_id: String,
    /// Target storage root ID.
    pub root_id: String,
    /// Destination virtual path.
    pub path: String,
    /// Recommended chunk size in bytes.
    pub chunk_size_bytes: usize,
    /// Total expected file size.
    pub total_size_bytes: u64,
}

/// Initiates an isolated chunked upload session (`FR-FIL-004`).
pub async fn init_upload(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<UploadInitRequest>,
) -> Result<(StatusCode, Json<UploadInitResponse>), ApiErrorResponse> {
    // Guest users cannot initiate file uploads
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_UPLOAD_PROHIBITED",
            "Guest accounts do not have upload privileges",
        ));
    }

    let (_, sandbox, root) = resolve_vfs_and_sandbox(&state, &req.root_id)?;

    // Physical Root Ceiling check
    if root.access_mode == StorageAccessMode::ReadOnly
        || root.status == StorageRootStatus::ReadOnlyLocked
    {
        return Err(ApiErrorResponse::forbidden(
            "READ_ONLY_VIOLATION",
            format!("Storage root '{}' is configured as read-only", root.name),
        ));
    }

    // Quota check
    if let Some(quota) = root.quota_bytes {
        if root.used_bytes + req.total_size_bytes > quota {
            return Err(ApiErrorResponse::forbidden(
                "STORAGE_QUOTA_EXCEEDED",
                format!(
                    "Upload of {} bytes would exceed root quota of {} bytes",
                    req.total_size_bytes, quota
                ),
            ));
        }
    }

    let vfs_path = VfsPath::new(&req.path).map_err(ApiErrorResponse::from)?;
    let mutation = resolve_mutation_engine(sandbox, &root);

    let parsed_expected_hash = if let Some(ref hex_str) = req.expected_blake3 {
        let bytes = hex::decode(hex_str.trim()).map_err(|e| {
            ApiErrorResponse::bad_request(format!("Invalid BLAKE3 hex string: {e}"))
        })?;
        if bytes.len() != 32 {
            return Err(ApiErrorResponse::bad_request(
                "BLAKE3 digest must be exactly 32 bytes (64 hex characters)",
            ));
        }
        let mut arr = [0u8; 32];
        arr.copy_from_slice(&bytes[..32]);
        Some(arr)
    } else {
        None
    };

    let upload_id = format!("upl_{:016x}", rand::random::<u64>());
    let staging = mutation
        .init_staging_session(&upload_id, &vfs_path, parsed_expected_hash)
        .map_err(ApiErrorResponse::from)?;

    let chunk_size = req
        .chunk_size_bytes
        .unwrap_or(4 * 1024 * 1024)
        .clamp(64 * 1024, 16 * 1024 * 1024);

    let active = ActiveUploadSession {
        upload_id: upload_id.clone(),
        root_id: req.root_id.clone(),
        target_vfs_path: vfs_path.clone(),
        expected_total_size: req.total_size_bytes,
        chunk_size_bytes: chunk_size,
        staging_session: staging,
        mutation_engine: mutation,
    };

    state.upload_manager.insert(active);
    if let Ok(mut owners) = state.upload_owners.write() {
        owners.insert(upload_id.clone(), session.account_id().to_string());
    }

    info!(
        upload_id = %upload_id,
        root_id = %req.root_id,
        path = %vfs_path.as_str(),
        total_size = req.total_size_bytes,
        "Initialized chunked upload staging session"
    );

    Ok((
        StatusCode::CREATED,
        Json(UploadInitResponse {
            upload_id,
            root_id: req.root_id,
            path: vfs_path.as_str().to_string(),
            chunk_size_bytes: chunk_size,
            total_size_bytes: req.total_size_bytes,
        }),
    ))
}

/// Query parameters for appending a chunk.
#[derive(Debug, Clone, Deserialize)]
pub struct ChunkQueryParams {
    /// Byte offset where this chunk begins.
    pub offset: u64,
}

/// Response payload following chunk append.
#[derive(Debug, Clone, Serialize)]
pub struct UploadChunkResponse {
    /// Upload session ID.
    pub upload_id: String,
    /// Chunk index.
    pub chunk_index: usize,
    /// Bytes written in this chunk.
    pub bytes_written: usize,
    /// Current total bytes staged.
    pub current_total_bytes: u64,
}

/// Appends a byte chunk to an in-flight upload session (`FR-FIL-004`).
pub async fn upload_chunk(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path((upload_id, chunk_index)): Path<(String, usize)>,
    Query(query): Query<ChunkQueryParams>,
    body: Bytes,
) -> Result<Json<UploadChunkResponse>, ApiErrorResponse> {
    ensure_upload_owner(&state, &upload_id, &session)?;

    let active = state.upload_manager.get(&upload_id).ok_or_else(|| {
        ApiErrorResponse::not_found(format!("Upload session '{upload_id}' not found"))
    })?;

    let bytes_written = active
        .staging_session
        .write_chunk(query.offset, &body)
        .map_err(ApiErrorResponse::from)?;

    let current_size = active
        .staging_session
        .current_size()
        .map_err(ApiErrorResponse::from)?;

    debug!(
        upload_id = %upload_id,
        chunk_index = chunk_index,
        offset = query.offset,
        bytes = bytes_written,
        staged_size = current_size,
        "Appended chunk to staging file"
    );

    Ok(Json(UploadChunkResponse {
        upload_id,
        chunk_index,
        bytes_written,
        current_total_bytes: current_size,
    }))
}

/// Response payload following atomic commit of an upload session.
#[derive(Debug, Clone, Serialize)]
pub struct UploadCommitResponse {
    /// Destination virtual path.
    pub path: String,
    /// Total committed file size in bytes.
    pub size_bytes: u64,
    /// Verified BLAKE3 hex digest.
    pub blake3_hex: Option<String>,
    /// Last modified epoch timestamp in seconds.
    pub modified_epoch_secs: u64,
}

/// Atomically commits a completed chunked upload to its target destination (`FR-FIL-004`, `FR-FIL-008`).
pub async fn commit_upload(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(upload_id): Path<String>,
) -> Result<Json<UploadCommitResponse>, ApiErrorResponse> {
    ensure_upload_owner(&state, &upload_id, &session)?;

    let active = state.upload_manager.remove(&upload_id).ok_or_else(|| {
        ApiErrorResponse::not_found(format!("Upload session '{upload_id}' not found"))
    })?;
    if let Ok(mut owners) = state.upload_owners.write() {
        owners.remove(&upload_id);
    }

    let current_size = active
        .staging_session
        .current_size()
        .map_err(ApiErrorResponse::from)?;

    if active.expected_total_size > 0 && current_size < active.expected_total_size {
        return Err(ApiErrorResponse::bad_request(format!(
            "Uploaded bytes ({current_size}) is less than expected total size ({})",
            active.expected_total_size
        )));
    }

    let target_path_str = active.target_vfs_path.as_str().to_string();
    let meta = active
        .mutation_engine
        .commit_staging_session(active.staging_session)
        .map_err(ApiErrorResponse::from)?;

    info!(
        upload_id = %upload_id,
        path = %target_path_str,
        size_bytes = meta.size_bytes,
        "Committed staging upload atomically"
    );

    Ok(Json(UploadCommitResponse {
        path: target_path_str,
        size_bytes: meta.size_bytes,
        blake3_hex: meta.blake3_hash,
        modified_epoch_secs: meta.modified_at_utc_ms.unwrap_or(0) / 1000,
    }))
}

/// Aborts and cleans up an in-flight upload session (`FR-FIL-004`).
pub async fn abort_upload(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(upload_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    ensure_upload_owner(&state, &upload_id, &session)?;

    let active = state.upload_manager.remove(&upload_id).ok_or_else(|| {
        ApiErrorResponse::not_found(format!("Upload session '{upload_id}' not found"))
    })?;
    if let Ok(mut owners) = state.upload_owners.write() {
        owners.remove(&upload_id);
    }

    let _ = active.staging_session.discard();

    info!(upload_id = %upload_id, "Aborted upload staging session");

    Ok(Json(json!({
        "status": "aborted",
        "upload_id": upload_id,
    })))
}

/// Request payload to create a new directory.
#[derive(Debug, Clone, Deserialize)]
pub struct CreateDirRequest {
    /// Target storage root ID.
    pub root_id: String,
    /// Destination directory virtual path.
    pub path: String,
    /// Whether to recursively create parent directories (default true).
    pub recursive: Option<bool>,
}

/// Creates a new directory beneath a storage root.
pub async fn create_directory(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<CreateDirRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiErrorResponse> {
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot create directories",
        ));
    }

    let (vfs, _, root) = resolve_vfs_and_sandbox(&state, &req.root_id)?;
    if root.access_mode == StorageAccessMode::ReadOnly
        || root.status == StorageRootStatus::ReadOnlyLocked
    {
        return Err(ApiErrorResponse::forbidden(
            "READ_ONLY_VIOLATION",
            "Storage root is read-only",
        ));
    }

    let vfs_path = VfsPath::new(&req.path).map_err(ApiErrorResponse::from)?;
    vfs.create_dir(&vfs_path, req.recursive.unwrap_or(true))
        .await
        .map_err(ApiErrorResponse::from)?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "status": "created",
            "path": vfs_path.as_str(),
        })),
    ))
}

/// Request payload to delete a file or directory.
#[derive(Debug, Clone, Deserialize)]
pub struct DeleteFileRequest {
    /// Target storage root ID.
    pub root_id: String,
    /// Target virtual path.
    pub path: String,
    /// Whether to recursively delete if directory.
    pub recursive: Option<bool>,
}

/// Deletes a file or directory beneath a storage root.
pub async fn delete_entry(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<DeleteFileRequest>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot delete files",
        ));
    }

    let (vfs, _, root) = resolve_vfs_and_sandbox(&state, &req.root_id)?;
    if root.access_mode == StorageAccessMode::ReadOnly
        || root.status == StorageRootStatus::ReadOnlyLocked
    {
        return Err(ApiErrorResponse::forbidden(
            "READ_ONLY_VIOLATION",
            "Storage root is read-only",
        ));
    }

    let vfs_path = VfsPath::new(&req.path).map_err(ApiErrorResponse::from)?;
    let meta = vfs
        .metadata(&vfs_path)
        .await
        .map_err(ApiErrorResponse::from)?;

    if meta.file_type == VfsFileType::Directory {
        vfs.delete_dir(&vfs_path, req.recursive.unwrap_or(false))
            .await
            .map_err(ApiErrorResponse::from)?;
    } else {
        vfs.delete_file(&vfs_path)
            .await
            .map_err(ApiErrorResponse::from)?;
    }

    Ok(Json(json!({
        "status": "deleted",
        "path": vfs_path.as_str(),
    })))
}

/// Request payload to rename or move an entry.
#[derive(Debug, Clone, Deserialize)]
pub struct RenameFileRequest {
    /// Target storage root ID.
    pub root_id: String,
    /// Source virtual path.
    pub from_path: String,
    /// Destination virtual path.
    pub to_path: String,
}

/// Safely renames or moves a file or directory within storage root boundaries (`FR-FIL-004`).
pub async fn rename_entry(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<RenameFileRequest>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot rename files",
        ));
    }

    let (vfs, _, root) = resolve_vfs_and_sandbox(&state, &req.root_id)?;
    if root.access_mode == StorageAccessMode::ReadOnly
        || root.status == StorageRootStatus::ReadOnlyLocked
    {
        return Err(ApiErrorResponse::forbidden(
            "READ_ONLY_VIOLATION",
            "Storage root is read-only",
        ));
    }

    let from_vfs = VfsPath::new(&req.from_path).map_err(ApiErrorResponse::from)?;
    let to_vfs = VfsPath::new(&req.to_path).map_err(ApiErrorResponse::from)?;

    vfs.rename(&from_vfs, &to_vfs)
        .await
        .map_err(ApiErrorResponse::from)?;

    Ok(Json(json!({
        "status": "renamed",
        "from": from_vfs.as_str(),
        "to": to_vfs.as_str(),
    })))
}

/// Request payload to copy an entry.
#[derive(Debug, Clone, Deserialize)]
pub struct CopyFileRequest {
    /// Target storage root ID.
    pub root_id: String,
    /// Source virtual path.
    pub from_path: String,
    /// Destination virtual path.
    pub to_path: String,
}

/// Copies a file within storage root boundaries.
pub async fn copy_entry(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<CopyFileRequest>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot copy files",
        ));
    }

    let (vfs, _, root) = resolve_vfs_and_sandbox(&state, &req.root_id)?;
    if root.access_mode == StorageAccessMode::ReadOnly
        || root.status == StorageRootStatus::ReadOnlyLocked
    {
        return Err(ApiErrorResponse::forbidden(
            "READ_ONLY_VIOLATION",
            "Storage root is read-only",
        ));
    }

    let from_vfs = VfsPath::new(&req.from_path).map_err(ApiErrorResponse::from)?;
    let to_vfs = VfsPath::new(&req.to_path).map_err(ApiErrorResponse::from)?;

    vfs.copy(&from_vfs, &to_vfs)
        .await
        .map_err(ApiErrorResponse::from)?;

    Ok(Json(json!({
        "status": "copied",
        "from": from_vfs.as_str(),
        "to": to_vfs.as_str(),
    })))
}

/// Query parameters for listing historical versions.
#[derive(Debug, Clone, Deserialize)]
pub struct VersionsQueryParams {
    /// Storage root ID.
    pub root_id: String,
    /// Target virtual file path.
    pub path: String,
}

/// Lists historical archived revisions of a file (`AMB-03`).
pub async fn list_file_versions(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
    Query(query): Query<VersionsQueryParams>,
) -> Result<Json<Vec<FileVersionRecord>>, ApiErrorResponse> {
    let (_, sandbox, root) = resolve_vfs_and_sandbox(&state, &query.root_id)?;
    let vfs_path = VfsPath::new(&query.path).map_err(ApiErrorResponse::from)?;
    let mutation = resolve_mutation_engine(sandbox, &root);

    let versions = mutation
        .list_versions(&vfs_path)
        .map_err(ApiErrorResponse::from)?;
    Ok(Json(versions))
}

/// Request payload to restore a historical version.
#[derive(Debug, Clone, Deserialize)]
pub struct RestoreVersionRequest {
    /// Storage root ID.
    pub root_id: String,
    /// Target virtual file path.
    pub path: String,
    /// Exact epoch timestamp in milliseconds identifying the historical version.
    pub version_timestamp_ms: u64,
}

/// Restores an archived revision, swapping it back into active production (`AMB-03`).
pub async fn restore_file_version(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<RestoreVersionRequest>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot restore versions",
        ));
    }

    let (_, sandbox, root) = resolve_vfs_and_sandbox(&state, &req.root_id)?;
    if root.access_mode == StorageAccessMode::ReadOnly
        || root.status == StorageRootStatus::ReadOnlyLocked
    {
        return Err(ApiErrorResponse::forbidden(
            "READ_ONLY_VIOLATION",
            "Storage root is read-only",
        ));
    }

    let vfs_path = VfsPath::new(&req.path).map_err(ApiErrorResponse::from)?;
    let mutation = resolve_mutation_engine(sandbox, &root);

    let meta = mutation
        .restore_version(&vfs_path, req.version_timestamp_ms)
        .map_err(ApiErrorResponse::from)?;

    Ok(Json(json!({
        "status": "restored",
        "path": vfs_path.as_str(),
        "size_bytes": meta.size_bytes,
        "version_timestamp_ms": req.version_timestamp_ms,
    })))
}

/// Query parameters for searching files across storage roots (`FR-FIL-005`).
#[derive(Debug, Clone, Deserialize)]
pub struct SearchFilesQueryParams {
    /// Search query string matching filename.
    pub q: String,
    /// Optional specific storage root ID to confine search to.
    pub root_id: Option<String>,
    /// Optional file extension filter (e.g. "mp4", "pdf", "docx").
    pub extension: Option<String>,
    /// Maximum matches to return (defaults to 100).
    pub limit: Option<usize>,
}

/// Response payload for file search.
#[derive(Debug, Clone, Serialize)]
pub struct SearchFilesResponse {
    /// Search term.
    pub query: String,
    /// Total matching entries found.
    pub total_matches: usize,
    /// Matched file items.
    pub matches: Vec<FileItemView>,
}

/// Recursively searches files across directory trees beneath storage roots (`FR-FIL-005`).
pub async fn search_files(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
    Query(query): Query<SearchFilesQueryParams>,
) -> Result<Json<SearchFilesResponse>, ApiErrorResponse> {
    let q_lower = query.q.trim().to_lowercase();
    let ext_lower = query
        .extension
        .as_ref()
        .map(|e| e.trim_start_matches('.').to_lowercase());
    let limit = query.limit.unwrap_or(100).min(500);

    let roots_to_search: Vec<StorageRootView> = if let Some(ref rid) = query.root_id {
        if let Some(r) = state.storage_manager.get_root(rid) {
            vec![r]
        } else {
            return Err(ApiErrorResponse::not_found(format!(
                "Storage root '{rid}' not found"
            )));
        }
    } else {
        state.storage_manager.list_roots()
    };

    let mut matches = Vec::new();

    for root in roots_to_search {
        if root.status == StorageRootStatus::Offline {
            continue;
        }

        let canonical_dir = StdPath::new(&root.canonical_host_path);
        let mut dirs_to_visit = vec![canonical_dir.to_path_buf()];

        while let Some(current_dir) = dirs_to_visit.pop() {
            if matches.len() >= limit {
                break;
            }

            let read_dir = match std::fs::read_dir(&current_dir) {
                Ok(rd) => rd,
                Err(_) => continue,
            };

            for entry in read_dir.flatten() {
                if matches.len() >= limit {
                    break;
                }

                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') || name == ".umh-staging" || name == ".umh-versions" {
                    continue;
                }

                let path = entry.path();
                let is_dir = path.is_dir();

                if is_dir {
                    dirs_to_visit.push(path.clone());
                }

                let name_lower = name.to_lowercase();
                let matches_q = q_lower.is_empty() || name_lower.contains(&q_lower);
                let matches_ext = match &ext_lower {
                    Some(ext) => name_lower.ends_with(&format!(".{ext}")),
                    None => true,
                };

                if matches_q && matches_ext {
                    let rel_path = path
                        .strip_prefix(canonical_dir)
                        .map(|p| format!("/{}", p.to_string_lossy().replace('\\', "/")))
                        .unwrap_or_else(|_| format!("/{name}"));

                    let meta = entry.metadata().ok();
                    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                    let mtime = meta
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);

                    let mime = if is_dir { None } else { guess_mime_type(&name) };

                    matches.push(FileItemView {
                        name,
                        path: rel_path,
                        file_type: if is_dir {
                            "directory".to_string()
                        } else {
                            "file".to_string()
                        },
                        size_bytes: size,
                        modified_epoch_secs: mtime,
                        mime_type: mime,
                        is_readonly: root.access_mode == StorageAccessMode::ReadOnly,
                    });
                }
            }
        }
    }

    Ok(Json(SearchFilesResponse {
        query: query.q,
        total_matches: matches.len(),
        matches,
    }))
}
