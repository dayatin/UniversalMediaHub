//! Profile-scoped Media Collections, Custom Ordered Playlists & Personalized Recommendations (`Subphase 3.2.2`).

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use umh_media::watch_history::PlaybackState;
use umh_storage::{PersistedCollection, PersistedPlaylist};

static ID_SEQ: AtomicU64 = AtomicU64::new(1);

fn next_id(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seq = ID_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{:x}-{seq}", nanos & 0xFFFF_FFFF_FFFF)
}

use crate::{
    middleware::{
        acl::{can_read_file_path, can_read_media_id},
        auth::AuthenticatedSession,
        error::ApiErrorResponse,
    },
    state::AppState,
};

fn now_rfc3339() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!(
        "2026-12-10T{:02}:{:02}:{:02}Z",
        (secs / 3600) % 24,
        (secs / 60) % 60,
        secs % 60
    )
}

/// Resolved media summary returned inside collections, playlists, and recommendations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrichedListEntry {
    /// Playlist entry row ID when inside a playlist, or `media_id` for collections.
    pub item_id: String,
    /// Catalog media entity identifier (`movie-*`, `ep-*`, `series-*`, `track-*`, `photo-*`).
    pub media_id: String,
    /// Entity kind (`movie`, `series`, `episode`, `track`, `photo`).
    pub kind: String,
    /// Display title (or placeholder when stale/missing).
    pub title: String,
    /// Subtitle (release year, season/episode, or artist/album).
    pub subtitle: String,
    /// Preferred streamable version ID if available.
    pub version_id: Option<String>,
    /// Duration in seconds.
    pub duration_secs: u32,
    /// Zero-based position inside the container.
    pub position: i64,
    /// `true` if present in catalog and permitted by user's ACLs; `false` if deleted/unavailable.
    pub available: bool,
    /// Added timestamp.
    pub added_at: String,
}

/// Hydrated collection API response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionResponse {
    /// Collection metadata.
    #[serde(flatten)]
    pub collection: PersistedCollection,
    /// Ordered, catalog-enriched items.
    pub items: Vec<EnrichedListEntry>,
    /// Total count of items (including stale missing entries).
    pub item_count: usize,
    /// Count of unavailable/stale entries needing cleanup.
    pub stale_count: usize,
}

/// Hydrated playlist API response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistResponse {
    /// Playlist metadata.
    #[serde(flatten)]
    pub playlist: PersistedPlaylist,
    /// Ordered, catalog-enriched queue entries.
    pub items: Vec<EnrichedListEntry>,
    /// Total item count.
    pub item_count: usize,
    /// Count of stale/unavailable entries.
    pub stale_count: usize,
}

/// Request payload to create a collection or playlist.
#[derive(Debug, Clone, Deserialize)]
pub struct CreateListRequest {
    /// Display name (1..=80 chars).
    pub name: String,
    /// Optional description.
    #[serde(default)]
    pub description: String,
    /// Optional domain hint for playlists (`video`, `music`, `mixed`).
    #[serde(default)]
    pub media_domain: Option<String>,
}

/// Request payload to update a collection or playlist.
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateListRequest {
    /// Updated name.
    pub name: Option<String>,
    /// Updated description.
    pub description: Option<String>,
}

/// Request payload to add an item to a collection or playlist.
#[derive(Debug, Clone, Deserialize)]
pub struct AddListItemRequest {
    /// Media entity ID.
    pub media_id: String,
    /// Optional kind hint (`movie`, `series`, `episode`, `track`, `photo`).
    pub media_kind: Option<String>,
}

/// Request payload to reorder items inside a collection.
#[derive(Debug, Clone, Deserialize)]
pub struct ReorderCollectionRequest {
    /// Ordered media IDs.
    pub media_ids: Vec<String>,
}

/// Request payload to reorder entries inside a playlist.
#[derive(Debug, Clone, Deserialize)]
pub struct ReorderPlaylistRequest {
    /// Ordered playlist entry IDs (or `media_id`s).
    pub item_ids: Vec<String>,
}

/// Query parameters for recommendations endpoint.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct RecommendationsQuery {
    /// Optional max item count (default `16`).
    pub limit: Option<usize>,
}

/// Personalized home recommendation item (`Because you watched...`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecommendationCard {
    /// Movie or series entity ID.
    pub id: String,
    /// `"movie"` or `"series"`.
    pub kind: String,
    /// Display title.
    pub title: String,
    /// Display subtitle (year or seasons count).
    pub subtitle: String,
    /// Assigned display genres.
    pub genres: Vec<String>,
    /// Community rating if available.
    pub community_rating: Option<f32>,
    /// Poster path hint (`data/artwork` fallback in UI).
    pub poster_path: Option<String>,
    /// Primary playable media ID (movie ID or first episode ID).
    pub play_media_id: String,
    /// Primary playable version ID if available.
    pub play_version_id: Option<String>,
    /// Duration in seconds.
    pub duration_secs: u32,
    /// Matching explanation string (`Because you watched...`).
    pub match_reason: String,
}

fn enrich_entry(
    state: &AppState,
    session: &AuthenticatedSession,
    item_id: &str,
    media_id: &str,
    kind_hint: &str,
    position: i64,
    added_at: &str,
) -> EnrichedListEntry {
    let acl_enforced = state.root_acls.is_enforced();
    let catalog_guard = match state.media_catalog.read() {
        Ok(g) => g,
        Err(_) => {
            return EnrichedListEntry {
                item_id: item_id.to_string(),
                media_id: media_id.to_string(),
                kind: kind_hint.to_string(),
                title: media_id.to_string(),
                subtitle: "Catalog locked".to_string(),
                version_id: None,
                duration_secs: 0,
                position,
                available: false,
                added_at: added_at.to_string(),
            }
        }
    };

    if let Some(m) = catalog_guard.get_movie(media_id) {
        let allowed =
            !acl_enforced || can_read_media_id(state, session.account_id(), session.role(), &m.id);
        if allowed {
            return EnrichedListEntry {
                item_id: item_id.to_string(),
                media_id: m.id.clone(),
                kind: "movie".to_string(),
                title: m.title.clone(),
                subtitle: m
                    .release_year
                    .map(|y| format!("{y} • Movie"))
                    .unwrap_or_else(|| "Movie".to_string()),
                version_id: m.versions.first().map(|v| v.version_id.clone()),
                duration_secs: m.duration_secs,
                position,
                available: true,
                added_at: added_at.to_string(),
            };
        }
    }

    if let Some(s) = catalog_guard.get_series(media_id) {
        let allowed =
            !acl_enforced || can_read_media_id(state, session.account_id(), session.role(), &s.id);
        if allowed {
            let first_ep = s.seasons.first().and_then(|sec| sec.episodes.first());
            return EnrichedListEntry {
                item_id: item_id.to_string(),
                media_id: first_ep
                    .map(|e| e.id.clone())
                    .unwrap_or_else(|| s.id.clone()),
                kind: "series".to_string(),
                title: s.title.clone(),
                subtitle: format!("{} Season(s)", s.seasons.len()),
                version_id: first_ep.and_then(|e| e.versions.first().map(|v| v.version_id.clone())),
                duration_secs: first_ep.map(|e| e.duration_secs).unwrap_or(0),
                position,
                available: true,
                added_at: added_at.to_string(),
            };
        }
    }

    for s in catalog_guard.all_series() {
        for sec in &s.seasons {
            if let Some(ep) = sec.episodes.iter().find(|e| e.id == media_id) {
                let allowed = !acl_enforced
                    || can_read_media_id(state, session.account_id(), session.role(), &ep.id);
                if allowed {
                    return EnrichedListEntry {
                        item_id: item_id.to_string(),
                        media_id: ep.id.clone(),
                        kind: "episode".to_string(),
                        title: format!("{} — {}", s.title, ep.title),
                        subtitle: format!("S{} • E{}", ep.season_number, ep.episode_number),
                        version_id: ep.versions.first().map(|v| v.version_id.clone()),
                        duration_secs: ep.duration_secs,
                        position,
                        available: true,
                        added_at: added_at.to_string(),
                    };
                }
            }
        }
    }

    if let Some(t) = catalog_guard
        .all_tracks()
        .into_iter()
        .find(|t| t.id == media_id)
    {
        let allowed = !acl_enforced
            || can_read_file_path(state, session.account_id(), session.role(), &t.file_id);
        if allowed {
            return EnrichedListEntry {
                item_id: item_id.to_string(),
                media_id: t.id.clone(),
                kind: "track".to_string(),
                title: t.title.clone(),
                subtitle: format!("{} • {}", t.artist, t.album),
                version_id: None,
                duration_secs: t.duration_secs,
                position,
                available: true,
                added_at: added_at.to_string(),
            };
        }
    }

    if let Some(p) = catalog_guard
        .all_photos()
        .into_iter()
        .find(|p| p.id == media_id)
    {
        let allowed = !acl_enforced
            || can_read_file_path(state, session.account_id(), session.role(), &p.file_id);
        if allowed {
            return EnrichedListEntry {
                item_id: item_id.to_string(),
                media_id: p.id.clone(),
                kind: "photo".to_string(),
                title: p.title.clone(),
                subtitle: "Photo".to_string(),
                version_id: None,
                duration_secs: 0,
                position,
                available: true,
                added_at: added_at.to_string(),
            };
        }
    }

    EnrichedListEntry {
        item_id: item_id.to_string(),
        media_id: media_id.to_string(),
        kind: kind_hint.to_string(),
        title: format!("Missing Media ({media_id})"),
        subtitle: "Source file removed or restricted".to_string(),
        version_id: None,
        duration_secs: 0,
        position,
        available: false,
        added_at: added_at.to_string(),
    }
}

fn require_repo(
    state: &AppState,
) -> Result<umh_storage::CollectionsPlaylistsRepository, ApiErrorResponse> {
    state.collections_repo().ok_or_else(|| {
        ApiErrorResponse::internal_error("Database persistence required for collections/playlists")
    })
}

async fn load_hydrated_collections(
    state: &AppState,
    session: &AuthenticatedSession,
) -> Result<Vec<CollectionResponse>, ApiErrorResponse> {
    let repo = require_repo(state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let rows = repo
        .list_collections(profile_id)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let items: Vec<EnrichedListEntry> = row
                .items
                .iter()
                .map(|i| {
                    enrich_entry(
                        state,
                        session,
                        &i.media_id,
                        &i.media_id,
                        &i.media_kind,
                        i.position,
                        &i.added_at,
                    )
                })
                .collect();
            let stale_count = items.iter().filter(|i| !i.available).count();
            let item_count = items.len();
            CollectionResponse {
                collection: row.collection,
                items,
                item_count,
                stale_count,
            }
        })
        .collect())
}

async fn load_hydrated_playlists(
    state: &AppState,
    session: &AuthenticatedSession,
) -> Result<Vec<PlaylistResponse>, ApiErrorResponse> {
    let repo = require_repo(state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let rows = repo
        .list_playlists(profile_id)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let items: Vec<EnrichedListEntry> = row
                .items
                .iter()
                .map(|i| {
                    enrich_entry(
                        state,
                        session,
                        &i.id,
                        &i.media_id,
                        &i.media_kind,
                        i.position,
                        &i.added_at,
                    )
                })
                .collect();
            let stale_count = items.iter().filter(|i| !i.available).count();
            let item_count = items.len();
            PlaylistResponse {
                playlist: row.playlist,
                items,
                item_count,
                stale_count,
            }
        })
        .collect())
}

/// Lists all collections owned by the active profile: `GET /api/v1/collections`.
pub async fn list_collections(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let collections = load_hydrated_collections(&state, &session).await?;
    Ok((StatusCode::OK, Json(json!({ "collections": collections }))).into_response())
}

/// Creates a collection owned by the active profile: `POST /api/v1/collections`.
pub async fn create_collection(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<CreateListRequest>,
) -> Result<Response, ApiErrorResponse> {
    let name = req.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(ApiErrorResponse::bad_request(
            "Collection name must be 1..=80 characters",
        ));
    }
    let repo = require_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let now = now_rfc3339();
    let col = PersistedCollection {
        id: next_id("col"),
        profile_id: profile_id.to_string(),
        name: name.to_string(),
        description: req.description.trim().to_string(),
        poster_media_id: None,
        is_shared: false,
        created_at: now.clone(),
        updated_at: now,
    };
    let created = repo
        .create_collection(&col)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    let res = CollectionResponse {
        collection: created.collection,
        items: Vec::new(),
        item_count: 0,
        stale_count: 0,
    };
    Ok((StatusCode::CREATED, Json(res)).into_response())
}

/// Updates collection name or description: `PUT /api/v1/collections/{id}`.
pub async fn update_collection(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
    Json(req): Json<UpdateListRequest>,
) -> Result<Response, ApiErrorResponse> {
    let repo = require_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    if let Some(ref n) = req.name {
        if n.trim().is_empty() || n.trim().len() > 80 {
            return Err(ApiErrorResponse::bad_request(
                "Collection name must be 1..=80 characters",
            ));
        }
    }
    let ok = repo
        .update_collection(
            profile_id,
            &id,
            req.name.as_deref().map(str::trim),
            req.description.as_deref().map(str::trim),
            &now_rfc3339(),
        )
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    if !ok {
        return Err(ApiErrorResponse::not_found(format!(
            "Collection '{id}' not found"
        )));
    }
    let collections = load_hydrated_collections(&state, &session).await?;
    let target = collections
        .into_iter()
        .find(|c| c.collection.id == id)
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Collection '{id}' not found")))?;
    Ok((StatusCode::OK, Json(target)).into_response())
}

/// Deletes a profile-owned collection: `DELETE /api/v1/collections/{id}`.
pub async fn delete_collection(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let repo = require_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let deleted = repo
        .delete_collection(profile_id, &id)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    if !deleted {
        return Err(ApiErrorResponse::not_found(format!(
            "Collection '{id}' not found"
        )));
    }
    Ok((StatusCode::OK, Json(json!({ "deleted": true, "id": id }))).into_response())
}

/// Adds a media item to a profile-owned collection: `POST /api/v1/collections/{id}/items`.
pub async fn add_collection_item(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
    Json(req): Json<AddListItemRequest>,
) -> Result<Response, ApiErrorResponse> {
    if state.root_acls.is_enforced()
        && !can_read_media_id(&state, session.account_id(), session.role(), &req.media_id)
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to access '{}'", req.media_id),
        ));
    }
    let repo = require_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let kind = req.media_kind.as_deref().unwrap_or("movie");
    let added = repo
        .add_collection_item(profile_id, &id, &req.media_id, kind, &now_rfc3339())
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    if !added {
        return Err(ApiErrorResponse::not_found(format!(
            "Collection '{id}' not found"
        )));
    }
    let collections = load_hydrated_collections(&state, &session).await?;
    let target = collections
        .into_iter()
        .find(|c| c.collection.id == id)
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Collection '{id}' not found")))?;
    Ok((StatusCode::OK, Json(target)).into_response())
}

/// Removes a media item from a collection: `DELETE /api/v1/collections/{id}/items/{media_id}`.
pub async fn remove_collection_item(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path((id, media_id)): Path<(String, String)>,
) -> Result<Response, ApiErrorResponse> {
    let repo = require_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let removed = repo
        .remove_collection_item(profile_id, &id, &media_id, &now_rfc3339())
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    if !removed {
        return Err(ApiErrorResponse::not_found(format!(
            "Item '{media_id}' not found in collection '{id}'"
        )));
    }
    let collections = load_hydrated_collections(&state, &session).await?;
    let target = collections
        .into_iter()
        .find(|c| c.collection.id == id)
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Collection '{id}' not found")))?;
    Ok((StatusCode::OK, Json(target)).into_response())
}

/// Reorders items inside a collection: `PUT /api/v1/collections/{id}/reorder`.
pub async fn reorder_collection(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
    Json(req): Json<ReorderCollectionRequest>,
) -> Result<Response, ApiErrorResponse> {
    let repo = require_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let ok = repo
        .reorder_collection_items(profile_id, &id, &req.media_ids, &now_rfc3339())
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    if !ok {
        return Err(ApiErrorResponse::not_found(format!(
            "Collection '{id}' not found"
        )));
    }
    let collections = load_hydrated_collections(&state, &session).await?;
    let target = collections
        .into_iter()
        .find(|c| c.collection.id == id)
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Collection '{id}' not found")))?;
    Ok((StatusCode::OK, Json(target)).into_response())
}

/// Lists all ordered playlists owned by the active profile: `GET /api/v1/playlists`.
pub async fn list_playlists(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let playlists = load_hydrated_playlists(&state, &session).await?;
    Ok((StatusCode::OK, Json(json!({ "playlists": playlists }))).into_response())
}

/// Creates a custom ordered playlist owned by the active profile: `POST /api/v1/playlists`.
pub async fn create_playlist(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<CreateListRequest>,
) -> Result<Response, ApiErrorResponse> {
    let name = req.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(ApiErrorResponse::bad_request(
            "Playlist name must be 1..=80 characters",
        ));
    }
    let repo = require_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let now = now_rfc3339();
    let domain = req
        .media_domain
        .as_deref()
        .map(str::trim)
        .filter(|s| matches!(*s, "video" | "music" | "mixed"))
        .unwrap_or("mixed")
        .to_string();
    let pl = PersistedPlaylist {
        id: next_id("pl"),
        profile_id: profile_id.to_string(),
        name: name.to_string(),
        description: req.description.trim().to_string(),
        media_domain: domain,
        created_at: now.clone(),
        updated_at: now,
    };
    let created = repo
        .create_playlist(&pl)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    let res = PlaylistResponse {
        playlist: created.playlist,
        items: Vec::new(),
        item_count: 0,
        stale_count: 0,
    };
    Ok((StatusCode::CREATED, Json(res)).into_response())
}

/// Updates playlist name or description: `PUT /api/v1/playlists/{id}`.
pub async fn update_playlist(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
    Json(req): Json<UpdateListRequest>,
) -> Result<Response, ApiErrorResponse> {
    let repo = require_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    if let Some(ref n) = req.name {
        if n.trim().is_empty() || n.trim().len() > 80 {
            return Err(ApiErrorResponse::bad_request(
                "Playlist name must be 1..=80 characters",
            ));
        }
    }
    let ok = repo
        .update_playlist(
            profile_id,
            &id,
            req.name.as_deref().map(str::trim),
            req.description.as_deref().map(str::trim),
            &now_rfc3339(),
        )
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    if !ok {
        return Err(ApiErrorResponse::not_found(format!(
            "Playlist '{id}' not found"
        )));
    }
    let playlists = load_hydrated_playlists(&state, &session).await?;
    let target = playlists
        .into_iter()
        .find(|p| p.playlist.id == id)
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Playlist '{id}' not found")))?;
    Ok((StatusCode::OK, Json(target)).into_response())
}

/// Deletes a profile-owned playlist: `DELETE /api/v1/playlists/{id}`.
pub async fn delete_playlist(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let repo = require_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let deleted = repo
        .delete_playlist(profile_id, &id)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    if !deleted {
        return Err(ApiErrorResponse::not_found(format!(
            "Playlist '{id}' not found"
        )));
    }
    Ok((StatusCode::OK, Json(json!({ "deleted": true, "id": id }))).into_response())
}

/// Appends an item to a profile-owned playlist: `POST /api/v1/playlists/{id}/items`.
pub async fn add_playlist_item(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
    Json(req): Json<AddListItemRequest>,
) -> Result<Response, ApiErrorResponse> {
    if state.root_acls.is_enforced()
        && !can_read_media_id(&state, session.account_id(), session.role(), &req.media_id)
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to access '{}'", req.media_id),
        ));
    }
    let repo = require_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let kind = req.media_kind.as_deref().unwrap_or("movie");
    let item_id = next_id("pli");
    let created = repo
        .add_playlist_item(
            profile_id,
            &id,
            &item_id,
            &req.media_id,
            kind,
            &now_rfc3339(),
        )
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    if created.is_none() {
        return Err(ApiErrorResponse::not_found(format!(
            "Playlist '{id}' not found"
        )));
    }
    let playlists = load_hydrated_playlists(&state, &session).await?;
    let target = playlists
        .into_iter()
        .find(|p| p.playlist.id == id)
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Playlist '{id}' not found")))?;
    Ok((StatusCode::OK, Json(target)).into_response())
}

/// Removes an item (by `item_id` or `media_id`) from a playlist: `DELETE /api/v1/playlists/{id}/items/{item_id}`.
pub async fn remove_playlist_item(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path((id, item_id)): Path<(String, String)>,
) -> Result<Response, ApiErrorResponse> {
    let repo = require_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let removed = repo
        .remove_playlist_item(profile_id, &id, &item_id, &now_rfc3339())
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    if !removed {
        return Err(ApiErrorResponse::not_found(format!(
            "Playlist entry '{item_id}' not found in '{id}'"
        )));
    }
    let playlists = load_hydrated_playlists(&state, &session).await?;
    let target = playlists
        .into_iter()
        .find(|p| p.playlist.id == id)
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Playlist '{id}' not found")))?;
    Ok((StatusCode::OK, Json(target)).into_response())
}

/// Reorders entries in a custom playlist: `PUT /api/v1/playlists/{id}/reorder`.
pub async fn reorder_playlist(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
    Json(req): Json<ReorderPlaylistRequest>,
) -> Result<Response, ApiErrorResponse> {
    let repo = require_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let ok = repo
        .reorder_playlist_items(profile_id, &id, &req.item_ids, &now_rfc3339())
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    if !ok {
        return Err(ApiErrorResponse::not_found(format!(
            "Playlist '{id}' not found"
        )));
    }
    let playlists = load_hydrated_playlists(&state, &session).await?;
    let target = playlists
        .into_iter()
        .find(|p| p.playlist.id == id)
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Playlist '{id}' not found")))?;
    Ok((StatusCode::OK, Json(target)).into_response())
}

/// Prunes missing/unavailable stale entries from a playlist: `POST /api/v1/playlists/{id}/cleanup`.
pub async fn cleanup_stale_playlist_items(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let playlists = load_hydrated_playlists(&state, &session).await?;
    let target = playlists
        .into_iter()
        .find(|p| p.playlist.id == id)
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Playlist '{id}' not found")))?;

    let stale_ids: Vec<String> = target
        .items
        .iter()
        .filter(|i| !i.available)
        .map(|i| i.item_id.clone())
        .collect();

    let repo = require_repo(&state)?;
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let removed_count = repo
        .remove_playlist_entries_batch(profile_id, &id, &stale_ids, &now_rfc3339())
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let refreshed = load_hydrated_playlists(&state, &session)
        .await?
        .into_iter()
        .find(|p| p.playlist.id == id)
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Playlist '{id}' not found")))?;

    Ok((
        StatusCode::OK,
        Json(json!({
            "playlist_id": id,
            "removed_count": removed_count,
            "playlist": refreshed
        })),
    )
        .into_response())
}

/// Returns personalized `"Because you watched..."` home recommendations based on profile history,
/// favorites, and genre affinities: `GET /api/v1/media/recommendations` & `/api/v1/recommendations`.
pub async fn get_recommendations(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Query(params): Query<RecommendationsQuery>,
) -> Result<Response, ApiErrorResponse> {
    let limit = params.limit.unwrap_or(16).clamp(1, 50);
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let acl_enforced = state.root_acls.is_enforced();

    let history = state.watch_history.get_profile_history(profile_id);
    let fav_ids: HashSet<String> = state
        .favorites
        .read()
        .map(|f| {
            f.iter()
                .filter(|((pid, _), _)| pid == profile_id)
                .map(|((_, mid), _)| mid.clone())
                .collect()
        })
        .unwrap_or_default();

    let catalog = state
        .media_catalog
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let mut genre_weights: HashMap<String, f32> = HashMap::new();
    let mut completed_ids: HashSet<String> = HashSet::new();
    let mut seed_ids: HashSet<String> = HashSet::new();
    let mut seed_title: Option<String> = None;

    for wp in &history {
        if wp.state == PlaybackState::Completed {
            completed_ids.insert(wp.media_id.clone());
        }
        let weight = if wp.state == PlaybackState::Completed {
            4.0
        } else {
            2.5
        };

        if let Some(m) = catalog.get_movie(&wp.media_id) {
            seed_ids.insert(m.id.clone());
            if seed_title.is_none() {
                seed_title = Some(m.title.clone());
            }
            for g in &m.genres {
                *genre_weights
                    .entry(g.display_name().to_string())
                    .or_insert(0.0) += weight;
            }
        } else {
            for s in catalog.all_series() {
                if s.id == wp.media_id
                    || s.seasons
                        .iter()
                        .any(|sec| sec.episodes.iter().any(|e| e.id == wp.media_id))
                {
                    seed_ids.insert(s.id.clone());
                    if seed_title.is_none() {
                        seed_title = Some(s.title.clone());
                    }
                    for g in &s.genres {
                        *genre_weights
                            .entry(g.display_name().to_string())
                            .or_insert(0.0) += weight;
                    }
                    break;
                }
            }
        }
    }

    for fid in &fav_ids {
        seed_ids.insert(fid.clone());
        if let Some(m) = catalog.get_movie(fid) {
            if seed_title.is_none() {
                seed_title = Some(m.title.clone());
            }
            for g in &m.genres {
                *genre_weights
                    .entry(g.display_name().to_string())
                    .or_insert(0.0) += 4.0;
            }
        } else if let Some(s) = catalog.get_series(fid) {
            if seed_title.is_none() {
                seed_title = Some(s.title.clone());
            }
            for g in &s.genres {
                *genre_weights
                    .entry(g.display_name().to_string())
                    .or_insert(0.0) += 4.0;
            }
        }
    }

    let mut ranked: Vec<(f32, RecommendationCard)> = Vec::new();
    let base_reason = seed_title
        .as_ref()
        .map(|t| format!("Because you watched {t}"))
        .unwrap_or_else(|| "Top picks across your library".to_string());

    for m in catalog.all_movies() {
        if acl_enforced && !can_read_media_id(&state, session.account_id(), session.role(), &m.id) {
            continue;
        }
        if completed_ids.contains(&m.id) || (seed_ids.len() > 1 && seed_ids.contains(&m.id)) {
            continue;
        }
        let g_names: Vec<String> = m
            .genres
            .iter()
            .map(|g| g.display_name().to_string())
            .collect();
        let genre_score: f32 = g_names.iter().filter_map(|gn| genre_weights.get(gn)).sum();
        let score = if genre_score > 0.0 {
            100.0 + genre_score * 10.0
        } else {
            0.0
        } + m.community_rating.unwrap_or(5.0);
        let matched_genre = g_names
            .iter()
            .filter(|gn| genre_weights.contains_key(*gn))
            .cloned()
            .collect::<Vec<_>>();
        let card_reason = if !matched_genre.is_empty() {
            if let Some(ref st) = seed_title {
                format!("Because you watched {st} · {}", matched_genre.join(" & "))
            } else {
                format!("Matches your {} taste", matched_genre.join(" & "))
            }
        } else {
            base_reason.clone()
        };

        ranked.push((
            score,
            RecommendationCard {
                id: m.id.clone(),
                kind: "movie".to_string(),
                title: m.title.clone(),
                subtitle: m
                    .release_year
                    .map(|y| format!("{y} • Movie"))
                    .unwrap_or_else(|| "Movie".to_string()),
                genres: g_names,
                community_rating: m.community_rating,
                poster_path: m.poster_path.clone(),
                play_media_id: m.id.clone(),
                play_version_id: m.versions.first().map(|v| v.version_id.clone()),
                duration_secs: m.duration_secs,
                match_reason: card_reason,
            },
        ));
    }

    for s in catalog.all_series() {
        if acl_enforced && !can_read_media_id(&state, session.account_id(), session.role(), &s.id) {
            continue;
        }
        if seed_ids.len() > 1 && seed_ids.contains(&s.id) {
            continue;
        }
        let first_ep = s.seasons.first().and_then(|sec| sec.episodes.first());
        let g_names: Vec<String> = s
            .genres
            .iter()
            .map(|g| g.display_name().to_string())
            .collect();
        let genre_score: f32 = g_names.iter().filter_map(|gn| genre_weights.get(gn)).sum();
        let score = if genre_score > 0.0 {
            100.0 + genre_score * 10.0
        } else {
            0.0
        } + s.community_rating.unwrap_or(5.0);
        let matched_genre = g_names
            .iter()
            .filter(|gn| genre_weights.contains_key(*gn))
            .cloned()
            .collect::<Vec<_>>();
        let card_reason = if !matched_genre.is_empty() {
            if let Some(ref st) = seed_title {
                format!("Because you watched {st} · {}", matched_genre.join(" & "))
            } else {
                format!("Matches your {} taste", matched_genre.join(" & "))
            }
        } else {
            base_reason.clone()
        };

        ranked.push((
            score,
            RecommendationCard {
                id: s.id.clone(),
                kind: "series".to_string(),
                title: s.title.clone(),
                subtitle: format!("{} Season(s)", s.seasons.len()),
                genres: g_names,
                community_rating: s.community_rating,
                poster_path: s.poster_path.clone(),
                play_media_id: first_ep
                    .map(|e| e.id.clone())
                    .unwrap_or_else(|| s.id.clone()),
                play_version_id: first_ep
                    .and_then(|e| e.versions.first().map(|v| v.version_id.clone())),
                duration_secs: first_ep.map(|e| e.duration_secs).unwrap_or(0),
                match_reason: card_reason,
            },
        ));
    }

    ranked.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let items: Vec<RecommendationCard> = ranked.into_iter().take(limit).map(|(_, c)| c).collect();

    let mut sorted_genres: Vec<(String, f32)> = genre_weights.into_iter().collect();
    sorted_genres.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let top_genres: Vec<String> = sorted_genres.into_iter().take(5).map(|(g, _)| g).collect();

    Ok((
        StatusCode::OK,
        Json(json!({
            "seed_title": seed_title,
            "top_genres": top_genres,
            "reason": base_reason,
            "items": items
        })),
    )
        .into_response())
}

/// Builds and returns the collections, playlists, and recommendations router (`Subphase 3.2.2`).
pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/collections",
            get(list_collections).post(create_collection),
        )
        .route(
            "/collections/{id}",
            put(update_collection).delete(delete_collection),
        )
        .route("/collections/{id}/items", post(add_collection_item))
        .route("/collections/{id}/reorder", put(reorder_collection))
        .route(
            "/collections/{id}/items/{media_id}",
            axum::routing::delete(remove_collection_item),
        )
        .route("/playlists", get(list_playlists).post(create_playlist))
        .route(
            "/playlists/{id}",
            put(update_playlist).delete(delete_playlist),
        )
        .route("/playlists/{id}/items", post(add_playlist_item))
        .route("/playlists/{id}/reorder", put(reorder_playlist))
        .route(
            "/playlists/{id}/cleanup",
            post(cleanup_stale_playlist_items),
        )
        .route(
            "/playlists/{id}/items/{item_id}",
            axum::routing::delete(remove_playlist_item),
        )
        .route("/recommendations", get(get_recommendations))
        .route("/media/recommendations", get(get_recommendations))
}
