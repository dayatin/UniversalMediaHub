//! Privacy-First Local AI Endpoints: ONNX Photo Indexing, Semantic Search & People Face Clustering (`Subphase 4.2.1`).
//!
//! Strictly local: zero external telemetry, gated behind `UMH_ENABLE_LOCAL_AI=1` (0 MB RAM when disabled),
//! bounded by `AiResourceGovernor` (`<= 1.5 GB` RAM, `<= cores/2` threads, automatic playback yielding),
//! and isolated per user via storage root ACL filtering.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::path::Path as FsPath;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use umh_ai::{index_photo_from_path, LocalEmbeddingRuntime};
use umh_identity::AccountRole;
use umh_media::models::Photo;
use umh_storage::{AiFaceDetectionInput, AiIndexStats, AiPhotoTagInput, LocalAiRepository};

use crate::{
    middleware::{acl::can_read_file_path, auth::AuthenticatedSession, error::ApiErrorResponse},
    state::{AiWorkerStatus, AppState},
};

/// Request payload for `POST /api/v1/ai/index`.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct TriggerAiIndexRequest {
    /// Re-index already-processed photos if `true`.
    #[serde(default)]
    pub force: bool,
    /// Optional explicit subset of photo IDs to index.
    #[serde(default)]
    pub photo_ids: Vec<String>,
    /// Wait synchronously for indexing completion (`true` for deterministic automation/tests).
    #[serde(default)]
    pub sync: bool,
}

/// Query parameters for `GET /api/v1/ai/search`.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct AiSearchQuery {
    /// Natural-language, object (`"beach"`, `"dog"`, `"sunset"`), or person name query.
    #[serde(default)]
    pub q: String,
    /// Maximum hits to return (default `25`, max `100`).
    pub limit: Option<usize>,
}

/// Request payload for naming or renaming a face cluster (`PUT /api/v1/photos/people/{person_id}`).
#[derive(Debug, Clone, Deserialize)]
pub struct RenamePersonRequest {
    /// Human-readable name (e.g., `"Alex"`).
    pub name: String,
}

/// Request payload for merging two person clusters (`POST /api/v1/photos/people/merge`).
#[derive(Debug, Clone, Deserialize)]
pub struct MergePeopleRequest {
    /// Source cluster ID whose faces move into `target_person_id`.
    pub source_person_id: String,
    /// Surviving destination person cluster ID.
    pub target_person_id: String,
}

/// Hydrated semantic AI search hit returned to clients.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HydratedAiSearchHit {
    /// Photo entity matched by semantic vector / object tags / person names.
    pub photo: Photo,
    /// Combined relevance score.
    pub score: f32,
    /// Pure vector similarity component.
    pub semantic_score: f32,
    /// Auto-discovered local scene/object tags.
    pub tags: Vec<String>,
    /// Matched person cluster names depicted in this photo.
    pub matched_people: Vec<String>,
    /// Provenance engine label (`onnx+vision` or `local-vision`).
    pub engine_mode: String,
}

fn require_ai_repo(state: &AppState) -> Result<LocalAiRepository, ApiErrorResponse> {
    let db = state.db.as_ref().ok_or_else(|| {
        ApiErrorResponse::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "DB_UNAVAILABLE",
            "Database persistence is required for local AI index",
        )
    })?;
    Ok(LocalAiRepository::new(db.as_ref().clone()))
}

fn require_ai_enabled(state: &AppState) -> Result<&umh_ai::AiConfig, ApiErrorResponse> {
    match &state.ai_manager {
        Some(mgr) if mgr.config().enabled => Ok(mgr.config()),
        _ => Err(ApiErrorResponse::new(
            StatusCode::FORBIDDEN,
            "AI_DISABLED",
            "Local AI is disabled by default (0 MB overhead). Set UMH_ENABLE_LOCAL_AI=1 to activate offline face & object indexing.",
        )),
    }
}

fn collect_acl_visible_photos(
    state: &AppState,
    account_id: &str,
    role: AccountRole,
) -> (Vec<Photo>, HashSet<String>) {
    let photos: Vec<Photo> = state
        .media_catalog
        .read()
        .map(|cat| {
            cat.all_photos()
                .into_iter()
                .filter(|p| can_read_file_path(state, account_id, role, &p.file_id))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let id_set: HashSet<String> = photos.iter().map(|p| p.id.clone()).collect();
    (photos, id_set)
}

/// Executes bounded local AI indexing across candidate photos while honoring playback preemption.
pub async fn run_local_ai_indexing(
    state: &AppState,
    target_photos: Vec<Photo>,
    force: bool,
) -> Result<AiWorkerStatus, ApiErrorResponse> {
    let cfg = require_ai_enabled(state)?.clone();
    let repo = require_ai_repo(state)?;

    if let Ok(mut w) = state.ai_worker_status.write() {
        w.is_indexing = true;
        w.queue_depth = target_photos.len();
        w.processed_photos = 0;
        w.skipped_photos = 0;
        w.preempted_count = 0;
        w.last_error = None;
    }

    let mut processed = 0usize;
    let mut skipped = 0usize;
    let mut preempted = 0usize;
    let mut last_engine = String::from("local-vision");
    let mut last_err: Option<String> = None;

    for (idx, photo) in target_photos.iter().enumerate() {
        if let Ok(mut w) = state.ai_worker_status.write() {
            w.queue_depth = target_photos.len().saturating_sub(idx);
        }

        if !force && repo.is_photo_indexed(&photo.id).await.unwrap_or(false) {
            skipped += 1;
            continue;
        }

        if state.ai_governor.should_yield() {
            let _ = state.ai_governor.acquire_inference_permit();
            preempted += 1;
            continue;
        }

        let caption_hint = format!(
            "{} {} {}",
            photo.title,
            photo.camera_make.as_deref().unwrap_or(""),
            photo.camera_model.as_deref().unwrap_or("")
        );

        match index_photo_from_path(
            &photo.id,
            &caption_hint,
            FsPath::new(&photo.file_id),
            &cfg,
            &state.ai_governor,
        )
        .await
        {
            Ok(extraction) => {
                last_engine = extraction.engine_mode.clone();
                let tag_inputs: Vec<AiPhotoTagInput> = extraction
                    .tags
                    .into_iter()
                    .map(|t| AiPhotoTagInput {
                        label: t.label,
                        category: t.category.as_str().to_string(),
                        confidence: t.confidence,
                    })
                    .collect();
                let face_inputs: Vec<AiFaceDetectionInput> = extraction
                    .faces
                    .into_iter()
                    .map(|f| AiFaceDetectionInput {
                        face_id: f.face_id,
                        bbox_json: serde_json::to_string(&f.bounding_box)
                            .unwrap_or_else(|_| "{}".to_string()),
                        embedding: f.embedding,
                        confidence: f.confidence,
                    })
                    .collect();

                if let Err(e) = repo
                    .upsert_photo_ai(
                        &photo.id,
                        &extraction.caption,
                        &extraction.semantic_embedding,
                        &extraction.engine_mode,
                        &tag_inputs,
                        &face_inputs,
                    )
                    .await
                {
                    last_err = Some(e.to_string());
                } else {
                    processed += 1;
                }
            }
            Err(umh_ai::AiError::PreemptedByPlayback) => {
                preempted += 1;
            }
            Err(e) => {
                last_err = Some(e.to_string());
            }
        }

        tokio::task::yield_now().await;
    }

    let snapshot = AiWorkerStatus {
        is_indexing: false,
        queue_depth: 0,
        processed_photos: processed,
        skipped_photos: skipped,
        preempted_count: preempted,
        last_engine_mode: last_engine,
        last_error: last_err,
    };

    if let Ok(mut w) = state.ai_worker_status.write() {
        *w = snapshot.clone();
    }
    Ok(snapshot)
}

/// Reports local AI activation status, ONNX model detection, resource governor telemetry, and index counts:
/// `GET /api/v1/ai/status`.
pub async fn get_ai_status(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let stats = if let Ok(repo) = require_ai_repo(&state) {
        repo.stats().await.unwrap_or_default()
    } else {
        AiIndexStats::default()
    };

    let worker = state
        .ai_worker_status
        .read()
        .map(|w| w.clone())
        .unwrap_or_default();

    let Some(mgr) = &state.ai_manager else {
        return Ok((
            StatusCode::OK,
            Json(json!({
                "enabled": false,
                "provider": "Disabled",
                "zero_outbound_network": true,
                "estimated_ai_ram_mb": 0.0,
                "onnx_models_detected": [],
                "governor": state.ai_governor.metrics(),
                "worker": worker,
                "stats": stats,
            })),
        )
            .into_response());
    };

    let cfg = mgr.config();
    let mut models_found = Vec::new();
    for fname in ["vision_scene.onnx", "face_embed.onnx", "text_embed.onnx"] {
        if cfg.model_directory.join(fname).exists() {
            models_found.push(fname);
        }
    }

    let est_mb = if !cfg.enabled {
        0.0
    } else {
        ((stats.estimated_ram_bytes as f64 / (1024.0 * 1024.0))
            + if models_found.is_empty() { 4.0 } else { 18.0 })
        .min(cfg.max_memory_mb as f64)
    };

    Ok((
        StatusCode::OK,
        Json(json!({
            "enabled": cfg.enabled,
            "provider": cfg.provider_type.as_str(),
            "model_directory": cfg.model_directory.to_string_lossy(),
            "onnx_models_detected": models_found,
            "zero_outbound_network": true,
            "estimated_ai_ram_mb": (est_mb * 10.0).round() / 10.0,
            "governor": state.ai_governor.metrics(),
            "worker": worker,
            "stats": stats,
        })),
    )
        .into_response())
}

/// Triggers privacy-first local AI photo indexing across catalog photos:
/// `POST /api/v1/ai/index`.
pub async fn trigger_ai_index(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    body: Option<Json<TriggerAiIndexRequest>>,
) -> Result<Response, ApiErrorResponse> {
    let _cfg = require_ai_enabled(&state)?;
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot trigger AI indexing",
        ));
    }

    let req = body.map(|b| b.0).unwrap_or_default();
    let (mut photos, _) = collect_acl_visible_photos(&state, session.account_id(), session.role());
    if !req.photo_ids.is_empty() {
        let want: HashSet<&str> = req.photo_ids.iter().map(String::as_str).collect();
        photos.retain(|p| want.contains(p.id.as_str()));
    }
    let queued_count = photos.len();

    if req.sync {
        let worker = run_local_ai_indexing(&state, photos, req.force).await?;
        return Ok((
            StatusCode::OK,
            Json(json!({
                "status": "completed",
                "queued_count": queued_count,
                "worker": worker,
            })),
        )
            .into_response());
    }

    let bg_state = state.clone();
    tokio::spawn(async move {
        let _ = run_local_ai_indexing(&bg_state, photos, req.force).await;
    });

    Ok((
        StatusCode::ACCEPTED,
        Json(json!({
            "status": "accepted",
            "queued_count": queued_count,
            "message": "Local offline AI indexing queued under CPU/RAM governor controls"
        })),
    )
        .into_response())
}

/// Executes hybrid semantic vector + object tag + named person photo search:
/// `GET /api/v1/ai/search?q=beach&limit=25`.
pub async fn semantic_ai_search(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Query(query): Query<AiSearchQuery>,
) -> Result<Response, ApiErrorResponse> {
    let _cfg = require_ai_enabled(&state)?;
    let repo = require_ai_repo(&state)?;
    let q = query.q.trim();
    if q.is_empty() {
        return Ok((
            StatusCode::OK,
            Json(json!({
                "query": "",
                "total": 0,
                "hits": []
            })),
        )
            .into_response());
    }

    let (visible_photos, allowed_ids) =
        collect_acl_visible_photos(&state, session.account_id(), session.role());
    let photo_lookup: HashMap<String, Photo> = visible_photos
        .into_iter()
        .map(|p| (p.id.clone(), p))
        .collect();

    let query_vec = LocalEmbeddingRuntime::new().encode_text(q).vector;
    let limit = query.limit.unwrap_or(25).clamp(1, 100);
    let raw_hits = repo
        .search_semantic(&query_vec, q, Some(&allowed_ids), limit)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let hits: Vec<HydratedAiSearchHit> = raw_hits
        .into_iter()
        .filter_map(|h| {
            photo_lookup
                .get(&h.photo_id)
                .cloned()
                .map(|photo| HydratedAiSearchHit {
                    photo,
                    score: h.score,
                    semantic_score: h.semantic_score,
                    tags: h.tags,
                    matched_people: h.matched_people,
                    engine_mode: h.engine_mode,
                })
        })
        .collect();

    Ok((
        StatusCode::OK,
        Json(json!({
            "query": q,
            "total": hits.len(),
            "hits": hits
        })),
    )
        .into_response())
}

/// Lists discovered biometric person face clusters visible to the caller's storage ACLs:
/// `GET /api/v1/photos/people`.
pub async fn list_people_clusters(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let enabled = state
        .ai_manager
        .as_ref()
        .is_some_and(|m| m.config().enabled);
    let Ok(repo) = require_ai_repo(&state) else {
        return Ok((
            StatusCode::OK,
            Json(json!({ "enabled": enabled, "people": [] })),
        )
            .into_response());
    };

    let (_, allowed_ids) = collect_acl_visible_photos(&state, session.account_id(), session.role());
    let people = repo
        .list_face_clusters(Some(&allowed_ids))
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    Ok((
        StatusCode::OK,
        Json(json!({
            "enabled": enabled,
            "total_people": people.len(),
            "people": people
        })),
    )
        .into_response())
}

/// Returns a single person's ACL-visible photos: `GET /api/v1/photos/people/{person_id}`.
pub async fn get_person_photos(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(person_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let repo = require_ai_repo(&state)?;
    let (visible_photos, allowed_ids) =
        collect_acl_visible_photos(&state, session.account_id(), session.role());
    let clusters = repo
        .list_face_clusters(Some(&allowed_ids))
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let person = clusters
        .into_iter()
        .find(|c| c.person_id == person_id)
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Person '{person_id}' not found")))?;

    let photo_set: HashSet<&str> = person.photo_ids.iter().map(String::as_str).collect();
    let photos: Vec<Photo> = visible_photos
        .into_iter()
        .filter(|p| photo_set.contains(p.id.as_str()))
        .collect();

    Ok((
        StatusCode::OK,
        Json(json!({
            "person": person,
            "photos": photos
        })),
    )
        .into_response())
}

/// Assigns or updates a human name on a face cluster: `PUT /api/v1/photos/people/{person_id}`.
pub async fn rename_person_cluster(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(person_id): Path<String>,
    Json(req): Json<RenamePersonRequest>,
) -> Result<Response, ApiErrorResponse> {
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot name person clusters",
        ));
    }
    let clean = req.name.trim();
    if clean.is_empty() || clean.len() > 64 {
        return Err(ApiErrorResponse::bad_request(
            "Person name must be between 1 and 64 characters",
        ));
    }

    let repo = require_ai_repo(&state)?;
    let (_, allowed_ids) = collect_acl_visible_photos(&state, session.account_id(), session.role());
    let visible = repo
        .list_face_clusters(Some(&allowed_ids))
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    if !visible.iter().any(|c| c.person_id == person_id) {
        return Err(ApiErrorResponse::not_found(format!(
            "Person '{person_id}' not found"
        )));
    }

    repo.rename_person_cluster(&person_id, clean)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    Ok((
        StatusCode::OK,
        Json(json!({ "person_id": person_id, "name": clean })),
    )
        .into_response())
}

/// Merges `source_person_id` into `target_person_id`: `POST /api/v1/photos/people/merge`.
pub async fn merge_people_clusters(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<MergePeopleRequest>,
) -> Result<Response, ApiErrorResponse> {
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot merge person clusters",
        ));
    }

    let repo = require_ai_repo(&state)?;
    let (_, allowed_ids) = collect_acl_visible_photos(&state, session.account_id(), session.role());
    let visible = repo
        .list_face_clusters(Some(&allowed_ids))
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    let has_src = visible.iter().any(|c| c.person_id == req.source_person_id);
    let has_tgt = visible.iter().any(|c| c.person_id == req.target_person_id);
    if !has_src || !has_tgt {
        return Err(ApiErrorResponse::not_found(
            "Both source and target person clusters must exist and be visible",
        ));
    }

    repo.merge_person_clusters(&req.source_person_id, &req.target_person_id)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    Ok((
        StatusCode::OK,
        Json(json!({
            "merged": true,
            "source_person_id": req.source_person_id,
            "target_person_id": req.target_person_id
        })),
    )
        .into_response())
}

/// Router exposing local AI status/indexing/search and face cluster endpoints (`Subphase 4.2.1`).
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/ai/status", get(get_ai_status))
        .route("/ai/index", post(trigger_ai_index))
        .route("/ai/search", get(semantic_ai_search))
        .route("/photos/people", get(list_people_clusters))
        .route("/photos/people/merge", post(merge_people_clusters))
        .route(
            "/photos/people/{person_id}",
            get(get_person_photos).put(rename_person_cluster),
        )
}
