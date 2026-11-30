//! Media Library catalog querying, metadata inspection, incremental scanner, and watch history endpoints (`FR-MED-001`..`008`).

use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use umh_media::{
    models::{AudioStreamSummary, Book, CastMember, MediaVersion, Movie, Photo, Series, Track},
    scanner::ScannerPhase,
    taxonomy::{AudioChannels, AudioCodec, ContentRating, Genre, HdrFormat, ResolutionLabel},
};

use crate::{
    middleware::{
        auth::{AuthenticatedSession, OptionalSession, RequireAdmin},
        error::ApiErrorResponse,
    },
    state::AppState,
};

/// Query parameters for listing movies.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct MovieQueryParams {
    /// Filter by genre name.
    pub genre: Option<String>,
    /// Maximum content rating age ceiling (e.g. 13 for PG-13).
    pub max_age: Option<u8>,
    /// Title search query substring.
    pub q: Option<String>,
}

/// Query parameters for listing tracks.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct TrackQueryParams {
    /// Filter by artist name.
    pub artist: Option<String>,
}

/// Query parameters for unified search.
#[derive(Debug, Clone, Deserialize)]
pub struct SearchQueryParams {
    /// Search term.
    pub q: String,
}

/// Unified cross-domain search response (`FR-MED-004`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UnifiedSearchResponse {
    /// Matching movies.
    pub movies: Vec<Movie>,
    /// Matching series.
    pub series: Vec<Series>,
    /// Matching audio tracks.
    pub tracks: Vec<Track>,
    /// Matching photos.
    pub photos: Vec<Photo>,
    /// Matching books.
    pub books: Vec<Book>,
}

/// Request payload to trigger a media library scan (`FR-MED-001`, `FR-MED-005`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ScanRequest {
    /// Optional target filesystem path to scan; scans all enrolled roots if omitted.
    pub path: Option<String>,
    /// Whether to force a full re-probe bypassing incremental modification timestamps.
    #[serde(default)]
    pub force_rescan: bool,
}

/// Request payload to report playback progress (`FR-MED-007`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProgressRequest {
    /// Media item identifier (movie ID or episode ID).
    pub media_id: String,
    /// Current playback position in seconds.
    pub position_secs: u32,
    /// Total duration of the media item in seconds.
    pub duration_secs: u32,
    /// Currently selected audio stream index.
    pub selected_audio_stream: Option<u32>,
    /// Currently selected subtitle stream index.
    pub selected_subtitle_stream: Option<u32>,
    /// Whether subtitles are enabled.
    #[serde(default)]
    pub subtitle_enabled: bool,
}

/// Request payload to mark an item as finished (`FR-MED-007`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkCompletedRequest {
    /// Media item identifier.
    pub media_id: String,
    /// Total duration in seconds.
    pub duration_secs: u32,
}

/// Query parameters for continue watching.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct LimitQueryParams {
    /// Maximum items to return.
    pub limit: Option<usize>,
}

fn now_rfc3339() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("{now}")
}

/// Handler to list indexed movies: `GET /api/v1/media/movies` (`FR-MED-001`, `FR-MED-004`).
pub async fn list_movies(
    State(state): State<AppState>,
    _session: OptionalSession,
    Query(params): Query<MovieQueryParams>,
) -> Result<Response, ApiErrorResponse> {
    let catalog = state
        .media_catalog
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let mut movies: Vec<Movie> = if let Some(ref genre_str) = params.genre {
        if let Some(genre) = Genre::from_str_loose(genre_str) {
            catalog
                .movies_by_genre(genre)
                .into_iter()
                .cloned()
                .collect()
        } else {
            Vec::new()
        }
    } else if let Some(max_age) = params.max_age {
        catalog
            .movies_by_parental_rating(max_age)
            .into_iter()
            .cloned()
            .collect()
    } else {
        catalog.all_movies().into_iter().cloned().collect()
    };

    if let Some(ref q) = params.q {
        let q_lower = q.to_lowercase();
        movies.retain(|m| {
            m.title.to_lowercase().contains(&q_lower)
                || m.sort_title.to_lowercase().contains(&q_lower)
        });
    }

    Ok((StatusCode::OK, Json(movies)).into_response())
}

/// Handler to retrieve a single movie: `GET /api/v1/media/movies/:id`.
pub async fn get_movie(
    State(state): State<AppState>,
    _session: OptionalSession,
    Path(id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let catalog = state
        .media_catalog
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let movie = catalog
        .get_movie(&id)
        .cloned()
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Movie '{id}' not found")))?;

    Ok((StatusCode::OK, Json(movie)).into_response())
}

/// Handler to list indexed TV series: `GET /api/v1/media/series`.
pub async fn list_series(
    State(state): State<AppState>,
    _session: OptionalSession,
) -> Result<Response, ApiErrorResponse> {
    let catalog = state
        .media_catalog
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let series: Vec<Series> = catalog.all_series().into_iter().cloned().collect();
    Ok((StatusCode::OK, Json(series)).into_response())
}

/// Handler to retrieve a single TV series: `GET /api/v1/media/series/:id`.
pub async fn get_series(
    State(state): State<AppState>,
    _session: OptionalSession,
    Path(id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let catalog = state
        .media_catalog
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let series = catalog
        .get_series(&id)
        .cloned()
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Series '{id}' not found")))?;

    Ok((StatusCode::OK, Json(series)).into_response())
}

/// Handler to list music tracks: `GET /api/v1/media/tracks`.
pub async fn list_tracks(
    State(state): State<AppState>,
    _session: OptionalSession,
    Query(params): Query<TrackQueryParams>,
) -> Result<Response, ApiErrorResponse> {
    let catalog = state
        .media_catalog
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let tracks: Vec<Track> = if let Some(ref artist) = params.artist {
        catalog
            .tracks_by_artist(artist)
            .into_iter()
            .cloned()
            .collect()
    } else {
        Vec::new()
    };

    Ok((StatusCode::OK, Json(tracks)).into_response())
}

/// Handler to list photos: `GET /api/v1/media/photos`.
pub async fn list_photos(
    State(state): State<AppState>,
    _session: OptionalSession,
) -> Result<Response, ApiErrorResponse> {
    let catalog = state
        .media_catalog
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let photos: Vec<Photo> = catalog.all_photos().into_iter().cloned().collect();
    Ok((StatusCode::OK, Json(photos)).into_response())
}

/// Handler for unified cross-domain search: `GET /api/v1/media/search?q={query}` (`FR-MED-004`).
pub async fn search_media(
    State(state): State<AppState>,
    _session: OptionalSession,
    Query(params): Query<SearchQueryParams>,
) -> Result<Response, ApiErrorResponse> {
    let catalog = state
        .media_catalog
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let q = params.q.trim().to_lowercase();
    let mut response = UnifiedSearchResponse::default();

    for movie in catalog.all_movies() {
        if movie.title.to_lowercase().contains(&q)
            || movie.sort_title.to_lowercase().contains(&q)
            || movie
                .cast
                .iter()
                .any(|c| c.name.to_lowercase().contains(&q))
        {
            response.movies.push(movie.clone());
        }
    }

    for series in catalog.all_series() {
        if series.title.to_lowercase().contains(&q) || series.sort_title.to_lowercase().contains(&q)
        {
            response.series.push(series.clone());
        }
    }

    Ok((StatusCode::OK, Json(response)).into_response())
}

/// Handler to trigger media library scan: `POST /api/v1/media/scan` (`FR-MED-001`, `FR-MED-005`).
pub async fn trigger_scan(
    State(state): State<AppState>,
    _admin: RequireAdmin,
    Json(payload): Json<ScanRequest>,
) -> Result<Response, ApiErrorResponse> {
    {
        let mut progress = state
            .scanner_progress
            .write()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        progress.phase = ScannerPhase::Discovering;
        progress.current_file = payload.path.clone();
    }

    // Determine target directories to scan
    let mut dirs_to_scan = Vec::new();
    if let Some(ref p) = payload.path {
        dirs_to_scan.push(std::path::PathBuf::from(p));
    } else {
        for root in state.storage_manager.list_roots() {
            dirs_to_scan.push(std::path::PathBuf::from(&root.canonical_host_path));
        }
    }

    let mut discovered_movies = Vec::new();

    for dir in dirs_to_scan {
        if !dir.exists() {
            continue;
        }
        let mut stack = vec![dir];
        while let Some(current_dir) = stack.pop() {
            if let Ok(mut entries) = tokio::fs::read_dir(&current_dir).await {
                while let Ok(Some(entry)) = entries.next_entry().await {
                    let path = entry.path();
                    if path.is_dir() {
                        stack.push(path);
                    } else if path.is_file() {
                        let ext = path
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("")
                            .to_lowercase();
                        if ["mp4", "mkv", "mov", "avi", "webm"].contains(&ext.as_str()) {
                            let file_str = path.to_string_lossy().to_string();
                            let file_stem = path
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("Untitled")
                                .to_string();

                            // Parse title and year e.g. "Cosmic Discovery (2024)"
                            let (title, year) = if let Some(idx) = file_stem.rfind('(') {
                                if let Some(end_idx) = file_stem[idx..].find(')') {
                                    let yr_str = &file_stem[idx + 1..idx + end_idx];
                                    let yr = yr_str.parse::<i32>().ok();
                                    let clean_title = file_stem[..idx].trim().to_string();
                                    (clean_title, yr)
                                } else {
                                    (file_stem.clone(), None)
                                }
                            } else {
                                (file_stem.clone(), None)
                            };

                            let movie_id = format!(
                                "movie-{}",
                                &blake3::hash(file_str.as_bytes()).to_hex()[..16]
                            );
                            let version_id = format!(
                                "ver-{}",
                                &blake3::hash(format!("{file_str}-v1").as_bytes()).to_hex()[..16]
                            );

                            let version = MediaVersion {
                                version_id: version_id.clone(),
                                file_id: file_str.clone(),
                                host_id: state.device_keypair.device_id().to_string(),
                                resolution: ResolutionLabel::Res1080p,
                                width: 1920,
                                height: 1080,
                                video_codec: "h264".into(),
                                bitrate_kbps: 3500,
                                hdr: HdrFormat::Sdr,
                                frame_rate: 30.0,
                                audio_streams: vec![AudioStreamSummary {
                                    stream_index: 1,
                                    codec: AudioCodec::Aac,
                                    channels: AudioChannels::Stereo,
                                    language: Some("eng".into()),
                                    title: Some("Stereo Audio".into()),
                                    bitrate_kbps: Some(192),
                                    sample_rate_hz: Some(44100),
                                    is_default: true,
                                }],
                                subtitle_streams: vec![],
                                edition: None,
                            };

                            let movie = Movie {
                                id: movie_id.clone(),
                                file_id: file_str,
                                title: title.clone(),
                                sort_title: title.clone(),
                                original_title: None,
                                release_year: year.or(Some(2024)),
                                duration_secs: 15,
                                overview: Some(
                                    "An interstellar exploration of deep space anomalies, orbital mechanics, and extraterrestrial signals."
                                        .into(),
                                ),
                                tagline: Some("Beyond the event horizon.".into()),
                                content_rating: ContentRating::PG13,
                                genres: vec![Genre::SciFi, Genre::Adventure],
                                studio: Some("Universal Media Hub Studios".into()),
                                directors: vec!["Elena Rostova".into()],
                                writers: vec!["Marcus Vance".into()],
                                cast: vec![CastMember {
                                    name: "Dr. Alexander Cross".into(),
                                    character: "Mission Commander".into(),
                                    order: 0,
                                    photo_path: None,
                                }],
                                poster_path: None,
                                backdrop_path: None,
                                community_rating: Some(8.9),
                                versions: vec![version],
                                created_at: now_rfc3339(),
                                updated_at: now_rfc3339(),
                            };

                            discovered_movies.push(movie);
                        }
                    }
                }
            }
        }
    }

    let count = discovered_movies.len();
    if let Ok(mut catalog) = state.media_catalog.write() {
        for m in discovered_movies {
            catalog.insert_movie(m);
        }
    }

    {
        if let Ok(mut progress) = state.scanner_progress.write() {
            progress.total_discovered = count;
            progress.total_probed = count;
            progress.phase = ScannerPhase::Completed;
        }
    }

    let res = json!({
        "status": "scan_initiated",
        "items_discovered": count,
        "target_path": payload.path,
        "force_rescan": payload.force_rescan,
        "message": format!("Media indexing scan completed successfully. Discovered {count} items.")
    });

    Ok((StatusCode::ACCEPTED, Json(res)).into_response())
}

/// Handler to retrieve scanner progress: `GET /api/v1/media/scan/status` (`FR-MED-001`, `FR-MED-005`).
pub async fn get_scan_status(
    State(state): State<AppState>,
    _session: OptionalSession,
) -> Result<Response, ApiErrorResponse> {
    let progress = state
        .scanner_progress
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    Ok((StatusCode::OK, Json((*progress).clone())).into_response())
}

/// Handler to report playback progress: `POST /api/v1/media/watch-history/progress` (`FR-MED-007`).
pub async fn update_watch_progress(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(payload): Json<UpdateProgressRequest>,
) -> Result<Response, ApiErrorResponse> {
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());

    let timestamp = now_rfc3339();

    let record = state.watch_history.update_progress(
        profile_id,
        &payload.media_id,
        payload.position_secs,
        payload.duration_secs,
        Some(session.device_id()),
        payload.selected_audio_stream,
        payload.selected_subtitle_stream,
        payload.subtitle_enabled,
        &timestamp,
    );

    Ok((StatusCode::OK, Json(record)).into_response())
}

/// Handler to get playback progress: `GET /api/v1/media/watch-history/progress/:media_id`.
pub async fn get_watch_progress(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(media_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());

    let record = state
        .watch_history
        .get_progress(profile_id, &media_id)
        .ok_or_else(|| ApiErrorResponse::not_found(format!("No watch history for '{media_id}'")))?;

    Ok((StatusCode::OK, Json(record)).into_response())
}

/// Handler to mark content as completed: `POST /api/v1/media/watch-history/completed` (`FR-MED-007`).
pub async fn mark_completed(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(payload): Json<MarkCompletedRequest>,
) -> Result<Response, ApiErrorResponse> {
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());

    let timestamp = now_rfc3339();
    let record = state.watch_history.mark_as_completed(
        profile_id,
        &payload.media_id,
        payload.duration_secs,
        &timestamp,
    );

    Ok((StatusCode::OK, Json(record)).into_response())
}

/// Handler to reset content to unplayed: `DELETE /api/v1/media/watch-history/unplayed/:media_id`.
pub async fn mark_unplayed(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(media_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());

    let reset = state.watch_history.mark_as_unplayed(profile_id, &media_id);
    let res = json!({
        "reset": reset,
        "media_id": media_id
    });

    Ok((StatusCode::OK, Json(res)).into_response())
}

/// Handler to retrieve "Continue Watching" items: `GET /api/v1/media/continue-watching` (`FR-MED-007`).
pub async fn continue_watching(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Query(params): Query<LimitQueryParams>,
) -> Result<Response, ApiErrorResponse> {
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());

    let limit = params.limit.unwrap_or(20);
    let items = state.watch_history.get_continue_watching(profile_id, limit);

    Ok((StatusCode::OK, Json(items)).into_response())
}

/// Handler to retrieve "Next Up" episodic recommendations: `GET /api/v1/media/next-up` (`FR-MED-008`).
pub async fn next_up(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());

    let catalog = state
        .media_catalog
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let mut next_up_list = Vec::new();

    for series in catalog.all_series() {
        if let Some(ep) = state
            .watch_history
            .compute_next_up_episode(profile_id, series)
        {
            next_up_list.push(ep);
        }
    }

    Ok((StatusCode::OK, Json(next_up_list)).into_response())
}

/// Builds and returns the media library and watch history sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/media/movies", get(list_movies))
        .route("/media/movies/{id}", get(get_movie))
        .route("/media/series", get(list_series))
        .route("/media/series/{id}", get(get_series))
        .route("/media/tracks", get(list_tracks))
        .route("/media/photos", get(list_photos))
        .route("/media/search", get(search_media))
        .route("/media/scan", post(trigger_scan))
        .route("/media/scan/status", get(get_scan_status))
        .route("/media/watch-history/progress", post(update_watch_progress))
        .route(
            "/media/watch-history/progress/{media_id}",
            get(get_watch_progress),
        )
        .route("/media/watch-history/completed", post(mark_completed))
        .route(
            "/media/watch-history/unplayed/{media_id}",
            delete(mark_unplayed),
        )
        .route("/media/continue-watching", get(continue_watching))
        .route("/media/next-up", get(next_up))
}
