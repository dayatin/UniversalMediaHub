//! Cross-Device BLAKE3 Chunk-Delta Folder Synchronization endpoints (`Subphase 5.2.2`).
//!
//! Exposes:
//! - `GET  /api/v1/sync/manifest`: generates per-file and per-chunk BLAKE3 manifests scoped by ACL & VFS sandbox.
//! - `GET  /api/v1/sync/delta`: selectively streams only requested changed chunks for bandwidth-efficient pulls.
//! - `POST /api/v1/sync/delta`: reconstructs modified files from reused slices + inline changed chunks and
//!   preserves `.conflict.<device>.<ts>` copies whenever concurrent modifications diverge.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path as StdPath, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    extract::{Query, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use umh_core::sync::{
    b64_decode, b64_encode, clamp_chunk_size, compute_file_manifest_chunks,
    format_conflict_filename, SyncChunkData, SyncDeltaOp, SyncDeltaPullResponse,
    SyncDeltaUploadRequest, SyncDeltaUploadResponse, SyncFileEntry, SyncManifest,
};
use umh_identity::AccountRole;
use umh_storage::{StorageAccessMode, StorageRootStatus, VfsPath};

use crate::{
    middleware::{
        acl::{require_root_read, require_root_write},
        auth::AuthenticatedSession,
        error::ApiErrorResponse,
    },
    routes::files::resolve_vfs_and_sandbox,
    state::AppState,
};

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Query parameters for `GET /api/v1/sync/manifest`.
#[derive(Debug, Clone, Deserialize)]
pub struct SyncManifestQuery {
    /// Enrolled storage root ID.
    pub root_id: String,
    /// Optional subdirectory prefix inside `root_id` (defaults to `/`).
    pub prefix: Option<String>,
    /// Chunk granularity in bytes (clamped `4 KiB..=1 MiB`, defaults to `64 KiB`).
    pub chunk_size: Option<usize>,
}

/// Query parameters for `GET /api/v1/sync/delta` selective chunk pull.
#[derive(Debug, Clone, Deserialize)]
pub struct SyncPullQuery {
    /// Enrolled storage root ID.
    pub root_id: String,
    /// Relative VFS path of target file.
    pub path: String,
    /// Comma-separated 0-based chunk indices to fetch (e.g. `0,3,7`). Omit for all chunks.
    pub chunks: Option<String>,
    /// Chunk granularity in bytes (defaults to `64 KiB`).
    pub chunk_size: Option<usize>,
}

fn collect_manifest_entries(
    scan_dir: &StdPath,
    vfs_prefix: &str,
    chunk_size: usize,
) -> std::io::Result<Vec<SyncFileEntry>> {
    let mut entries = Vec::new();
    let mut stack = vec![(
        scan_dir.to_path_buf(),
        vfs_prefix.trim_end_matches('/').to_string(),
    )];

    while let Some((dir_path, rel_dir)) = stack.pop() {
        let Ok(read_dir) = std::fs::read_dir(&dir_path) else {
            continue;
        };
        for item in read_dir.flatten() {
            let file_name = item.file_name().to_string_lossy().to_string();
            if file_name == ".umh-versions" || file_name.starts_with(".umh_sync_tmp_") {
                continue;
            }
            let Ok(meta) = item.metadata() else {
                continue;
            };
            let next_rel = if rel_dir.is_empty() || rel_dir == "/" {
                format!("/{file_name}")
            } else {
                format!("{rel_dir}/{file_name}")
            };

            if meta.is_dir() {
                stack.push((item.path(), next_rel));
            } else if meta.is_file() {
                let modified_epoch_ms = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                let (size_bytes, file_blake3, chunks) =
                    compute_file_manifest_chunks(&item.path(), chunk_size)?;
                entries.push(SyncFileEntry {
                    rel_path: next_rel,
                    size_bytes,
                    modified_epoch_ms,
                    file_blake3,
                    chunk_size,
                    chunks,
                });
            }
        }
    }

    entries.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    Ok(entries)
}

/// Handler for `GET /api/v1/sync/manifest`.
pub async fn get_sync_manifest(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Query(query): Query<SyncManifestQuery>,
) -> Result<Json<SyncManifest>, ApiErrorResponse> {
    require_root_read(&state, session.account_id(), session.role(), &query.root_id)?;
    let (_, sandbox, root) = resolve_vfs_and_sandbox(&state, &query.root_id)?;
    let prefix_raw = query.prefix.unwrap_or_else(|| "/".to_string());
    let vfs_prefix = VfsPath::new(&prefix_raw).map_err(ApiErrorResponse::from)?;
    let host_dir = sandbox
        .resolve_vfs_path(&vfs_prefix)
        .map_err(ApiErrorResponse::from)?;
    let chunk_size = clamp_chunk_size(query.chunk_size);
    let prefix_str = vfs_prefix.as_str().to_string();

    let files = tokio::task::spawn_blocking(move || {
        if !host_dir.exists() {
            return Ok(Vec::new());
        }
        if host_dir.is_file() {
            let meta = std::fs::metadata(&host_dir)?;
            let modified_epoch_ms = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            let (size_bytes, file_blake3, chunks) =
                compute_file_manifest_chunks(&host_dir, chunk_size)?;
            return Ok(vec![SyncFileEntry {
                rel_path: prefix_str.clone(),
                size_bytes,
                modified_epoch_ms,
                file_blake3,
                chunk_size,
                chunks,
            }]);
        }
        collect_manifest_entries(&host_dir, &prefix_str, chunk_size)
    })
    .await
    .map_err(|e| ApiErrorResponse::internal_error(format!("Manifest task join failure: {e}")))?
    .map_err(|e| ApiErrorResponse::internal_error(format!("Failed building sync manifest: {e}")))?;

    Ok(Json(SyncManifest {
        root_id: root.root_id,
        root_name: root.name,
        prefix: vfs_prefix.as_str().to_string(),
        chunk_size,
        generated_at_sec: now_secs(),
        access_mode: format!("{:?}", root.access_mode),
        files,
    }))
}

/// Handler for `GET /api/v1/sync/delta` (selective changed chunk download).
pub async fn pull_sync_delta(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Query(query): Query<SyncPullQuery>,
) -> Result<Json<SyncDeltaPullResponse>, ApiErrorResponse> {
    require_root_read(&state, session.account_id(), session.role(), &query.root_id)?;
    let (_, sandbox, _root) = resolve_vfs_and_sandbox(&state, &query.root_id)?;
    let vfs_path = VfsPath::new(&query.path).map_err(ApiErrorResponse::from)?;
    let host_path = sandbox
        .resolve_vfs_path(&vfs_path)
        .map_err(ApiErrorResponse::from)?;
    if !host_path.is_file() {
        return Err(ApiErrorResponse::not_found(format!(
            "Sync target '{}' not found",
            vfs_path.as_str()
        )));
    }

    let wanted: Option<BTreeSet<u32>> = match query.chunks {
        Some(ref spec) if !spec.trim().is_empty() => {
            let mut set = BTreeSet::new();
            for part in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let idx = part.parse::<u32>().map_err(|_| {
                    ApiErrorResponse::bad_request(format!("Invalid chunk index '{part}'"))
                })?;
                set.insert(idx);
            }
            Some(set)
        }
        _ => None,
    };

    let chunk_size = clamp_chunk_size(query.chunk_size);
    let root_id = query.root_id.clone();
    let rel_path = vfs_path.as_str().to_string();

    let resp = tokio::task::spawn_blocking(move || -> std::io::Result<SyncDeltaPullResponse> {
        let (total_size_bytes, file_blake3, metas) =
            compute_file_manifest_chunks(&host_path, chunk_size)?;
        let mut f = File::open(&host_path)?;
        let mut chunks_out = Vec::new();
        let mut bytes_transferred = 0u64;

        for m in metas {
            if let Some(ref set) = wanted {
                if !set.contains(&m.index) {
                    continue;
                }
            }
            let mut buf = vec![0u8; m.len as usize];
            f.seek(SeekFrom::Start(m.offset))?;
            f.read_exact(&mut buf)?;
            bytes_transferred += m.len;
            chunks_out.push(SyncChunkData {
                index: m.index,
                offset: m.offset,
                len: m.len,
                blake3: m.blake3,
                data_base64: b64_encode(&buf),
            });
        }

        Ok(SyncDeltaPullResponse {
            root_id,
            rel_path,
            total_size_bytes,
            file_blake3,
            chunk_size,
            bytes_transferred,
            chunks: chunks_out,
        })
    })
    .await
    .map_err(|e| ApiErrorResponse::internal_error(format!("Delta pull join failure: {e}")))?
    .map_err(|e| ApiErrorResponse::internal_error(format!("Failed reading sync chunks: {e}")))?;

    Ok(Json(resp))
}

fn stream_blake3_file(path: &StdPath) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

/// Handler for `POST /api/v1/sync/delta` (BLAKE3 delta upload with `.conflict` preservation).
pub async fn push_sync_delta(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<SyncDeltaUploadRequest>,
) -> Result<Json<SyncDeltaUploadResponse>, ApiErrorResponse> {
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot upload synced files",
        ));
    }
    if crate::routes::federation::is_federated_root_id(&req.root_id) {
        return Err(ApiErrorResponse::forbidden(
            "FEDERATION_READ_ONLY",
            "Remote federated storage roots are strictly read-only",
        ));
    }

    require_root_write(&state, session.account_id(), session.role(), &req.root_id)?;
    let (_, sandbox, root) = resolve_vfs_and_sandbox(&state, &req.root_id)?;
    if root.access_mode == StorageAccessMode::ReadOnly
        || root.status == StorageRootStatus::ReadOnlyLocked
    {
        return Err(ApiErrorResponse::forbidden(
            "READ_ONLY_VIOLATION",
            "Storage root is read-only",
        ));
    }

    let vfs_path = VfsPath::new(&req.rel_path).map_err(ApiErrorResponse::from)?;
    let target_host_path = sandbox
        .resolve_vfs_path(&vfs_path)
        .map_err(ApiErrorResponse::from)?;

    let device_label = req
        .device_id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| session.account_id().to_string());
    let conflict_rel = format_conflict_filename(vfs_path.as_str(), &device_label, now_secs());
    let conflict_vfs = VfsPath::new(&conflict_rel).map_err(ApiErrorResponse::from)?;
    let conflict_host_path = sandbox
        .resolve_vfs_path(&conflict_vfs)
        .map_err(ApiErrorResponse::from)?;

    let req_clone = req.clone();
    let vfs_str = vfs_path.as_str().to_string();

    let result = tokio::task::spawn_blocking(
        move || -> Result<SyncDeltaUploadResponse, ApiErrorResponse> {
            let existing_hash = if target_host_path.is_file() {
                Some(stream_blake3_file(&target_host_path).map_err(|e| {
                    ApiErrorResponse::internal_error(format!("Failed hashing existing file: {e}"))
                })?)
            } else {
                None
            };

            if let Some(ref cur_hash) = existing_hash {
                if *cur_hash == req_clone.final_blake3 {
                    return Ok(SyncDeltaUploadResponse {
                        status: "unchanged".to_string(),
                        root_id: req_clone.root_id.clone(),
                        rel_path: vfs_str,
                        written_path: req_clone.rel_path,
                        conflict_path: None,
                        bytes_transferred: 0,
                        bytes_reused: req_clone.total_size_bytes,
                        total_size_bytes: req_clone.total_size_bytes,
                        bandwidth_savings_percent: 100.0,
                        file_blake3: cur_hash.clone(),
                    });
                }
            }

            let is_conflict = match (&existing_hash, &req_clone.expected_base_blake3) {
                (Some(cur), Some(expected)) => cur != expected,
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (None, None) => false,
            };

            let dest_path: PathBuf = if is_conflict {
                conflict_host_path.clone()
            } else {
                target_host_path.clone()
            };

            if let Some(parent) = dest_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    ApiErrorResponse::internal_error(format!(
                        "Failed creating parent directories: {e}"
                    ))
                })?;
            }

            let tmp_name = format!(".umh_sync_tmp_{}", hex::encode(rand::random::<[u8; 8]>()));
            let tmp_path = dest_path
                .parent()
                .unwrap_or_else(|| StdPath::new("."))
                .join(tmp_name);

            let mut tmp_file = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&tmp_path)
                .map_err(|e| {
                    ApiErrorResponse::internal_error(format!("Failed opening staging file: {e}"))
                })?;

            let mut src_file = if target_host_path.is_file() {
                File::open(&target_host_path).ok()
            } else {
                None
            };

            let mut out_hasher = blake3::Hasher::new();
            let mut total_written = 0u64;
            let mut bytes_reused = 0u64;
            let mut bytes_transferred = 0u64;

            let build_result: Result<(), ApiErrorResponse> = (|| {
                for op in &req_clone.ops {
                    match op {
                        SyncDeltaOp::ReuseExisting {
                            source_offset,
                            len,
                            blake3,
                        } => {
                            let Some(ref mut sf) = src_file else {
                                return Err(ApiErrorResponse::new(
                                    StatusCode::CONFLICT,
                                    "DELTA_CHUNK_MISMATCH",
                                    "Remote file does not exist for chunk reuse",
                                ));
                            };
                            let len_usize = *len as usize;
                            if len_usize > 2 * 1024 * 1024 {
                                return Err(ApiErrorResponse::bad_request(
                                    "Reuse slice exceeds maximum chunk boundary",
                                ));
                            }
                            let mut slice = vec![0u8; len_usize];
                            sf.seek(SeekFrom::Start(*source_offset)).map_err(|_| {
                                ApiErrorResponse::new(
                                    StatusCode::CONFLICT,
                                    "DELTA_CHUNK_MISMATCH",
                                    "Remote file shorter than delta reuse offset",
                                )
                            })?;
                            if sf.read_exact(&mut slice).is_err() {
                                return Err(ApiErrorResponse::new(
                                    StatusCode::CONFLICT,
                                    "DELTA_CHUNK_MISMATCH",
                                    "Concurrent edit invalidated reused slice",
                                ));
                            }
                            let actual = blake3::hash(&slice).to_hex().to_string();
                            if actual != *blake3 {
                                return Err(ApiErrorResponse::new(
                                    StatusCode::CONFLICT,
                                    "DELTA_CHUNK_MISMATCH",
                                    "Reused chunk digest does not match remote file",
                                ));
                            }
                            tmp_file.write_all(&slice).map_err(|e| {
                                ApiErrorResponse::internal_error(format!(
                                    "Failed writing reused slice: {e}"
                                ))
                            })?;
                            out_hasher.update(&slice);
                            total_written += *len;
                            bytes_reused += *len;
                        }
                        SyncDeltaOp::Inline {
                            len,
                            blake3,
                            data_base64,
                        } => {
                            let decoded = b64_decode(data_base64).map_err(|e| {
                                ApiErrorResponse::bad_request(format!("Invalid chunk base64: {e}"))
                            })?;
                            if decoded.len() as u64 != *len {
                                return Err(ApiErrorResponse::bad_request(
                                    "Inline chunk decoded length mismatch",
                                ));
                            }
                            let actual = blake3::hash(&decoded).to_hex().to_string();
                            if actual != *blake3 {
                                return Err(ApiErrorResponse::bad_request(
                                    "Inline chunk BLAKE3 digest verification failed",
                                ));
                            }
                            tmp_file.write_all(&decoded).map_err(|e| {
                                ApiErrorResponse::internal_error(format!(
                                    "Failed writing inline chunk: {e}"
                                ))
                            })?;
                            out_hasher.update(&decoded);
                            total_written += *len;
                            bytes_transferred += *len;
                        }
                    }
                }
                tmp_file.sync_all().map_err(|e| {
                    ApiErrorResponse::internal_error(format!(
                        "Failed syncing staged delta file: {e}"
                    ))
                })?;
                Ok(())
            })();

            if let Err(e) = build_result {
                drop(tmp_file);
                let _ = std::fs::remove_file(&tmp_path);
                return Err(e);
            }
            drop(tmp_file);
            drop(src_file);

            let computed_final = out_hasher.finalize().to_hex().to_string();
            if total_written != req_clone.total_size_bytes
                || computed_final != req_clone.final_blake3
            {
                let _ = std::fs::remove_file(&tmp_path);
                return Err(ApiErrorResponse::bad_request(
                    "Reconstructed file size or final BLAKE3 checksum did not match request",
                ));
            }

            if dest_path.exists() {
                let _ = std::fs::remove_file(&dest_path);
            }
            std::fs::rename(&tmp_path, &dest_path).map_err(|e| {
                let _ = std::fs::remove_file(&tmp_path);
                ApiErrorResponse::internal_error(format!(
                    "Failed committing delta sync target: {e}"
                ))
            })?;

            let savings = if total_written > 0 {
                ((bytes_reused as f64 / total_written as f64) * 1000.0).round() / 10.0
            } else {
                100.0
            };

            if is_conflict {
                Ok(SyncDeltaUploadResponse {
                    status: "conflict_preserved".to_string(),
                    root_id: req_clone.root_id,
                    rel_path: vfs_str,
                    written_path: conflict_rel.clone(),
                    conflict_path: Some(conflict_rel),
                    bytes_transferred,
                    bytes_reused,
                    total_size_bytes: total_written,
                    bandwidth_savings_percent: savings,
                    file_blake3: computed_final,
                })
            } else {
                Ok(SyncDeltaUploadResponse {
                    status: "synced".to_string(),
                    root_id: req_clone.root_id,
                    rel_path: vfs_str.clone(),
                    written_path: vfs_str,
                    conflict_path: None,
                    bytes_transferred,
                    bytes_reused,
                    total_size_bytes: total_written,
                    bandwidth_savings_percent: savings,
                    file_blake3: computed_final,
                })
            }
        },
    )
    .await
    .map_err(|e| ApiErrorResponse::internal_error(format!("Delta upload task failed: {e}")))??;

    state.storage_analytics_cache.invalidate_root(&req.root_id);

    Ok(Json(result))
}

/// Mounts `/api/v1/sync/manifest` and `/api/v1/sync/delta` routes.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/sync/manifest", get(get_sync_manifest))
        .route("/sync/delta", get(pull_sync_delta).post(push_sync_delta))
}
